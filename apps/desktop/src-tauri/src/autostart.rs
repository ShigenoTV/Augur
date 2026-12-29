//! Démarrage automatique d'Augur (Réglages) : avec Windows, réduit dans la
//! zone de notification, ou « au lancement du jeu ».
//!
//! Windows ne sait pas lancer une application quand un autre programme démarre
//! sans droits administrateur. Le mode « au lancement du jeu » démarre donc
//! Augur avec Windows lui aussi, mais en veille : icône de notification
//! seulement, Path of Building n'est pas démarré. Augur sort de veille quand
//! une fenêtre du jeu apparaît (titre et classe de la fenêtre, comme
//! `game_window.rs`, jamais la mémoire du jeu).
//!
//! Le lancement passe par la valeur `Augur` de
//! `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` (même place que le
//! Gestionnaire des tâches, onglet « Démarrage »), avec l'argument
//! [`ARG_AUTOSTART`]. La valeur est réécrite à chaque lancement : une mise à
//! jour qui déplacerait l'exécutable reste suivie. La désinstallation l'efface
//! (`windows/hooks.nsh`).

// Hors Windows, une partie de ce module ne sert qu'aux tests.
#![cfg_attr(not(windows), allow(dead_code))]

use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::AppHandle;

/// Argument ajouté à la commande de démarrage : Augur sait qu'il a été lancé
/// par Windows et non par le joueur.
pub const ARG_AUTOSTART: &str = "--autostart";

/// Nom de la valeur dans la clé `Run`.
pub const RUN_VALUE: &str = "Augur";

/// Intervalle de surveillance de la fenêtre du jeu en veille.
const VEILLE_INTERVALLE: Duration = Duration::from_secs(5);

/// Démarrage automatique choisi dans Réglages.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AutoStart {
    /// Augur ne démarre que quand le joueur le lance (par défaut).
    #[default]
    Off,
    /// Avec Windows, réduit dans la zone de notification, prêt tout de suite.
    Windows,
    /// Avec Windows en veille ; Augur se prépare quand le jeu démarre.
    Game,
}

/// Commande écrite dans la clé `Run` pour un exécutable.
pub fn commande(exe: &Path) -> String {
    format!("\"{}\" {ARG_AUTOSTART}", exe.display())
}

/// Vrai si les arguments sont ceux d'un lancement par Windows.
pub fn lance_par_windows<I: IntoIterator<Item = S>, S: AsRef<str>>(args: I) -> bool {
    args.into_iter().any(|a| a.as_ref() == ARG_AUTOSTART)
}

/// Comment se comporte ce lancement, selon le réglage et les arguments.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lancement {
    /// Fenêtre principale cachée : seule l'icône de notification apparaît.
    pub fenetre_cachee: bool,
    /// Path of Building attend que le jeu démarre (mode veille).
    pub veille: bool,
}

pub fn lancement(reglage: AutoStart, par_windows: bool) -> Lancement {
    // Une ancienne valeur `Run` d'un réglage depuis coupé ne doit plus rien
    // cacher : le joueur ne verrait pas qu'Augur a démarré. Elle est effacée
    // juste après par `synchroniser`.
    let auto = par_windows && reglage != AutoStart::Off;
    Lancement {
        fenetre_cachee: auto,
        veille: auto && reglage == AutoStart::Game,
    }
}

/// Écrit ou efface la valeur `Run` selon le réglage.
pub fn appliquer(reglage: AutoStart) -> std::io::Result<()> {
    match reglage {
        AutoStart::Off => registre::effacer(),
        AutoStart::Windows | AutoStart::Game => {
            let exe = std::env::current_exe()?;
            registre::ecrire(&commande(&exe))
        }
    }
}

/// Au lancement : remet la valeur `Run` d'accord avec le réglage (chemin de
/// l'exécutable à jour, valeur effacée si le réglage est coupé).
pub fn synchroniser(reglage: AutoStart) {
    if let Err(e) = appliquer(reglage) {
        log::warn!("démarrage automatique non mis à jour dans Windows : {e}");
    }
}

/// Mode veille : attend qu'une fenêtre du jeu existe (au premier plan ou non),
/// puis appelle `reveil` une fois.
pub fn attendre_le_jeu(app: AppHandle, reveil: impl FnOnce(&AppHandle) + Send + 'static) {
    let _ = std::thread::Builder::new()
        .name("augur-veille".into())
        .spawn(move || {
            loop {
                if let Some(jeu) = fenetres::jeu_ouvert() {
                    log::info!("{} détecté : Augur sort de veille", jeu.window_title());
                    reveil(&app);
                    return;
                }
                std::thread::sleep(VEILLE_INTERVALLE);
            }
        });
}

#[cfg(windows)]
mod registre {
    use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, WIN32_ERROR};
    use windows::Win32::System::Registry::{
        HKEY_CURRENT_USER, REG_SZ, RegDeleteKeyValueW, RegSetKeyValueW,
    };
    use windows::core::{HSTRING, w};

    const RUN: windows::core::PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");

    fn erreur(code: WIN32_ERROR) -> std::io::Error {
        std::io::Error::from_raw_os_error(code.0 as i32)
    }

    pub fn ecrire(commande: &str) -> std::io::Result<()> {
        let nom = HSTRING::from(super::RUN_VALUE);
        let mut texte: Vec<u16> = commande.encode_utf16().collect();
        texte.push(0);
        // SAFETY : clé et nom en UTF-16 terminés par zéro ; données REG_SZ
        // locales dont la taille en octets (zéro final compris) est passée à l'API.
        let status = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN,
                &nom,
                REG_SZ.0,
                Some(texte.as_ptr().cast()),
                (texte.len() * 2) as u32,
            )
        };
        if status.is_err() {
            return Err(erreur(status));
        }
        Ok(())
    }

    pub fn effacer() -> std::io::Result<()> {
        let nom = HSTRING::from(super::RUN_VALUE);
        // SAFETY : clé et nom en UTF-16 terminés par zéro.
        let status = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, &nom) };
        if status.is_err() && status != ERROR_FILE_NOT_FOUND {
            return Err(erreur(status));
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod registre {
    pub fn ecrire(_commande: &str) -> std::io::Result<()> {
        Ok(())
    }

    pub fn effacer() -> std::io::Result<()> {
        Ok(())
    }
}

#[cfg(windows)]
mod fenetres {
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetWindowTextW};
    use windows::core::{HSTRING, PCWSTR};

    use crate::game::Game;

    /// Jeu dont une fenêtre de la classe du client existe, s'il y en a un.
    pub fn jeu_ouvert() -> Option<Game> {
        let classe = HSTRING::from(crate::game_window::GAME_CLASS);
        let mut apres = None;
        // SAFETY : énumération en lecture seule des fenêtres de premier niveau
        // de la classe du client ; tampon local de taille fixe pour le titre.
        unsafe {
            while let Ok(hwnd) = FindWindowExW(None, apres, &classe, PCWSTR::null()) {
                let mut titre = [0u16; 256];
                let n = GetWindowTextW(hwnd, &mut titre).max(0) as usize;
                let titre = String::from_utf16_lossy(&titre[..n]);
                if let Some(jeu) =
                    crate::game_window::game_of_window(&titre, crate::game_window::GAME_CLASS)
                {
                    return Some(jeu);
                }
                apres = Some(hwnd);
            }
        }
        None
    }
}

#[cfg(not(windows))]
mod fenetres {
    use crate::game::Game;

    /// Hors Windows (développement uniquement) : `AUGUR_ASSUME_GAME=0` simule un jeu fermé.
    pub fn jeu_ouvert() -> Option<Game> {
        std::env::var("AUGUR_ASSUME_GAME")
            .map(|v| v != "0")
            .unwrap_or(true)
            .then(crate::game::active)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desactive_par_defaut_et_relu() {
        let s: crate::settings::Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s.autostart, AutoStart::Off);
        let s: crate::settings::Settings = serde_json::from_str(r#"{"autostart":"game"}"#).unwrap();
        assert_eq!(s.autostart, AutoStart::Game);
        let json = serde_json::to_value(AutoStart::Windows).unwrap();
        assert_eq!(json, "windows");
    }

    #[test]
    fn commande_entre_guillemets_avec_argument() {
        let exe = Path::new(r"C:\Users\Moi\AppData\Local\Augur\augur-desktop.exe");
        assert_eq!(commande(exe), format!("\"{}\" --autostart", exe.display()));
        assert!(lance_par_windows(["augur.exe", "--autostart"]));
        assert!(!lance_par_windows(["augur.exe"]));
        assert!(!lance_par_windows(["augur.exe", "--autostart=1"]));
    }

    #[test]
    fn lancement_selon_reglage() {
        // Lancé par le joueur : fenêtre visible, Path of Building tout de suite.
        for r in [AutoStart::Off, AutoStart::Windows, AutoStart::Game] {
            assert_eq!(
                lancement(r, false),
                Lancement {
                    fenetre_cachee: false,
                    veille: false
                }
            );
        }
        // Avec Windows : réduit, prêt.
        assert_eq!(
            lancement(AutoStart::Windows, true),
            Lancement {
                fenetre_cachee: true,
                veille: false
            }
        );
        // Au lancement du jeu : réduit et en veille.
        assert_eq!(
            lancement(AutoStart::Game, true),
            Lancement {
                fenetre_cachee: true,
                veille: true
            }
        );
        // Ancienne valeur Run d'un réglage coupé : rien de caché.
        assert_eq!(
            lancement(AutoStart::Off, true),
            Lancement {
                fenetre_cachee: false,
                veille: false
            }
        );
    }
}
