<#
.SYNOPSIS
  Test de démarrage d'Augur : installe la version construite, la lance et
  vérifie qu'elle tient debout.

.DESCRIPTION
  Garde-fou contre un crash au lancement comme celui de la v0.1.36
  (« state() called before manage() », corrigé en v0.1.37) : les tests
  unitaires passaient, mais l'application s'arrêtait dès son ouverture.

  Étapes :
    1. installe l'installeur NSIS en silencieux (/S, installation utilisateur) ;
    2. lance l'exécutable installé ;
    3. pendant -Seconds secondes, échoue si le processus s'arrête ou si
       augur.log contient une ligne ERREUR (une panne y est écrite par le
       panic hook avant l'arrêt) ;
    4. exige la ligne « démarrage d'Augur vX.Y.Z » dans augur.log, preuve
       que le setup a tourné et que le journal est branché ;
    5. ferme Augur ;
    6. démarrage automatique : réglage « au lancement du jeu » écrit dans
       settings.json, lancement avec --autostart comme Windows le fait, puis
       vérifie la veille dans augur.log, la fenêtre principale cachée et la
       valeur Augur de la clé Run ; réglages et clé Run remis comme avant.

  Seules les lignes ajoutées au journal pendant le test sont lues : rien
  n'est supprimé, le script peut aussi être lancé sur un PC de développement.

.PARAMETER Installer
  Chemin de l'installeur NSIS (*-setup.exe).

.PARAMETER Version
  Version attendue dans le journal (ex. 0.1.38). Facultative.

.PARAMETER Seconds
  Durée pendant laquelle Augur doit rester vivant à chaque lancement (20 s).

.PARAMETER Runs
  Nombre de lancements successifs (1 par défaut).

.PARAMETER MaxStartupMs
  Seuil du chrono de démarrage (ligne « chrono : démarrage N ms » de
  augur.log) : au-delà, une alerte dans la CI (5000 ms par défaut).
#>
param(
  [Parameter(Mandatory = $true)]
  [string] $Installer,
  [string] $Version = '',
  [int] $Seconds = 20,
  [int] $Runs = 1,
  [int] $MaxStartupMs = 5000
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$identifier = 'com.shigenotv.augur'
# app_log_dir() de Tauri sous Windows : %LOCALAPPDATA%\<identifier>\logs
$logFile = Join-Path $env:LOCALAPPDATA "$identifier\logs\augur.log"

function Fail([string] $message) {
  Write-Host "::error::Test de démarrage : $message"
  exit 1
}

function Get-NewLogLines([long] $offset) {
  if (-not (Test-Path -LiteralPath $logFile)) { return @() }
  # Augur garde augur.log ouvert en écriture : lecture en partage ReadWrite.
  $stream = [System.IO.File]::Open($logFile, 'Open', 'Read', 'ReadWrite, Delete')
  try {
    $bytes = New-Object byte[] $stream.Length
    $read = 0
    while ($read -lt $bytes.Length) {
      $n = $stream.Read($bytes, $read, $bytes.Length - $read)
      if ($n -le 0) { break }
      $read += $n
    }
  } finally { $stream.Dispose() }
  if ($bytes.Length -le $offset) { return @() }
  $text = [System.Text.Encoding]::UTF8.GetString($bytes, [int] $offset, $bytes.Length - [int] $offset)
  return @($text -split "`r?`n" | Where-Object { $_ })
}

# Fenêtres visibles d'un processus (titre et classe), pour vérifier que le
# démarrage automatique ne montre rien et dire quoi s'il montre quelque chose.
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
public static class AugurWindows {
  delegate bool EnumProc(IntPtr hwnd, IntPtr lParam);
  [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc cb, IntPtr lParam);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr hwnd, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr hwnd, StringBuilder s, int n);
  public static string[] Visible(int pid) {
    var found = new List<string>();
    EnumWindows((h, l) => {
      uint p; GetWindowThreadProcessId(h, out p);
      if (p == (uint)pid && IsWindowVisible(h)) {
        var t = new StringBuilder(256); GetWindowText(h, t, 256);
        var c = new StringBuilder(256); GetClassName(h, c, 256);
        found.Add("« " + t + " » (" + c + ")");
      }
      return true;
    }, IntPtr.Zero);
    return found.ToArray();
  }
}
'@

function Find-InstalledExe {
  # L'installeur NSIS de Tauri déclare l'exécutable dans DisplayIcon.
  $keys = Get-ChildItem 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall' -ErrorAction SilentlyContinue
  foreach ($key in $keys) {
    $props = Get-ItemProperty $key.PSPath
    if ($props.PSObject.Properties['DisplayName'] -and $props.DisplayName -eq 'Augur' -and $props.PSObject.Properties['DisplayIcon']) {
      $exe = $props.DisplayIcon.Trim('"') -replace ',\d+$', ''
      if (Test-Path -LiteralPath $exe) { return $exe }
    }
  }
  # Repli : dossier d'installation par défaut (installMode currentUser).
  $dir = Join-Path $env:LOCALAPPDATA 'Augur'
  $found = Get-ChildItem -LiteralPath $dir -Filter *.exe -ErrorAction SilentlyContinue |
    Where-Object Name -notmatch '^uninstall'
  if ($found) { return @($found)[0].FullName }
  return $null
}

if (-not (Test-Path -LiteralPath $Installer)) { Fail "installeur introuvable : $Installer" }

# 1. Installation silencieuse
Write-Host "Installation de $Installer"
$setup = Start-Process -FilePath $Installer -ArgumentList '/S' -Wait -PassThru
if ($setup.ExitCode -ne 0) { Fail "l'installeur a échoué (code $($setup.ExitCode))" }
$exe = Find-InstalledExe
if (-not $exe) { Fail "exécutable d'Augur introuvable après l'installation" }
Write-Host "Exécutable installé : $exe"

function Test-Launch([int] $run, [string[]] $arguments = @(), [string[]] $expected = @(), [switch] $Hidden) {
  # 2. Lancement
  $offset = if (Test-Path -LiteralPath $logFile) { (Get-Item -LiteralPath $logFile).Length } else { 0 }
  $app = if ($arguments.Count -gt 0) {
    Start-Process -FilePath $exe -ArgumentList $arguments -PassThru
  } else {
    Start-Process -FilePath $exe -PassThru
  }
  Write-Host "Lancement $run/$Runs : Augur lancé (PID $($app.Id)), observation pendant $Seconds s"

  # 3. Observation
  $failure = $null
  $deadline = (Get-Date).AddSeconds($Seconds)
  while ((Get-Date) -lt $deadline) {
    Start-Sleep -Milliseconds 250
    if ($app.HasExited) {
      $failure = "Augur s'est arrêté au lancement $run (code $($app.ExitCode))"
      break
    }
    if (Get-NewLogLines $offset | Where-Object { $_ -match ' ERREUR ' }) {
      $failure = "erreur écrite dans augur.log au lancement $run"
      break
    }
  }

  $lines = Get-NewLogLines $offset
  Write-Host "--- augur.log (lancement $run) ---"
  $lines | ForEach-Object { Write-Host $_ }
  Write-Host "----------------------------------"
  $lines | Where-Object { $_ -match ' ALERTE ' } | ForEach-Object { Write-Host "::warning::augur.log : $_" }

  # 4. Preuve que le setup a tourné
  if (-not $failure) {
    $attendu = if ($Version) { "Augur v$Version" } else { 'Augur v' }
    if (-not ($lines | Where-Object { $_ -match ' info ' -and $_.Contains($attendu) })) {
      $failure = "ligne de démarrage « $attendu » absente de augur.log ($logFile)"
    }
  }
  # 4 bis. Chrono de démarrage (idée n°15 du 29/12) : affiché, alerte au-delà du seuil.
  $chrono = $lines | Where-Object { $_ -match 'chrono : démarrage (\d+) ms' } | Select-Object -Last 1
  if ($chrono -and $chrono -match 'chrono : démarrage (\d+) ms') {
    $ms = [int] $Matches[1]
    Write-Host "Démarrage au lancement ${run} : $ms ms (seuil $MaxStartupMs ms)"
    if ($ms -gt $MaxStartupMs) {
      Write-Host "::warning::Démarrage lent au lancement ${run} : $ms ms (seuil $MaxStartupMs ms)"
    }
  } elseif (-not $failure) {
    Write-Host "::warning::chrono de démarrage absent de augur.log au lancement $run"
  }
  if (-not $failure) {
    foreach ($e in $expected) {
      if (-not ($lines | Where-Object { $_.Contains($e) })) {
        $failure = "ligne « $e » absente de augur.log au lancement $run"
        break
      }
    }
  }
  if (-not $failure -and $Hidden) {
    $visibles = @([AugurWindows]::Visible($app.Id))
    $visibles | ForEach-Object { Write-Host "Fenêtre visible : $_" }
    if ($visibles | Where-Object { $_ -like '« Augur » *' }) {
      $failure = "fenêtre principale visible au démarrage automatique (lancement $run)"
    }
  } elseif (-not $failure) {
    $app.Refresh()
    if ($app.MainWindowHandle -eq 0) {
      Write-Host '::warning::Aucune fenêtre principale détectée (session sans bureau ?), le processus reste vivant.'
    }
  }

  # 5. Fermeture (Augur et ses processus WebView2)
  if (-not $app.HasExited) {
    & taskkill.exe /PID $app.Id /T /F | Out-Null
    $app.WaitForExit(10000) | Out-Null
  }
  return $failure
}

# Limite connue : une course de vitesse comme celle de la v0.1.36 (une page
# plus rapide que le setup) dépend de la machine et ne se reproduit pas sur
# le runner ; ce cas est couvert par le test fenetres_creees_apres_l_etat.
for ($run = 1; $run -le $Runs; $run++) {
  $failure = Test-Launch $run
  if ($failure) { Fail $failure }
}
# 6. Démarrage automatique (Réglages > Démarrage automatique > Au lancement du jeu)
$settingsFile = Join-Path $env:APPDATA "$identifier\settings.json"
$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$savedSettings = if (Test-Path -LiteralPath $settingsFile) { [System.IO.File]::ReadAllBytes($settingsFile) } else { $null }
$savedRun = (Get-ItemProperty -Path $runKey -Name 'Augur' -ErrorAction SilentlyContinue)
$failure = $null
try {
  New-Item -ItemType Directory -Force -Path (Split-Path $settingsFile) | Out-Null
  [System.IO.File]::WriteAllText($settingsFile, '{"autostart":"game"}', (New-Object System.Text.UTF8Encoding $false))
  $failure = Test-Launch ($Runs + 1) @('--autostart') @(
    "démarrage automatique : Augur en veille jusqu'au lancement du jeu",
    'démarrage automatique : fenêtre principale réduite'
  ) -Hidden
  if (-not $failure) {
    $runValue = (Get-ItemProperty -Path $runKey -Name 'Augur' -ErrorAction SilentlyContinue)
    if (-not $runValue) {
      $failure = 'valeur Augur absente de la clé Run après le démarrage automatique'
    } elseif (-not $runValue.Augur.EndsWith(' --autostart') -or -not (Test-Path -LiteralPath ($runValue.Augur -replace ' --autostart$', '').Trim('"'))) {
      $failure = "valeur Augur de la clé Run inattendue : $($runValue.Augur)"
    } else {
      Write-Host "Clé Run : $($runValue.Augur)"
    }
  }
} finally {
  if ($null -ne $savedSettings) { [System.IO.File]::WriteAllBytes($settingsFile, $savedSettings) } else { Remove-Item -LiteralPath $settingsFile -ErrorAction SilentlyContinue }
  if ($savedRun) { Set-ItemProperty -Path $runKey -Name 'Augur' -Value $savedRun.Augur } else { Remove-ItemProperty -Path $runKey -Name 'Augur' -ErrorAction SilentlyContinue }
}
if ($failure) { Fail $failure }

Write-Host "Test de démarrage réussi : $Runs lancements + 1 démarrage automatique, Augur est resté vivant $Seconds s à chaque fois, sans erreur."
