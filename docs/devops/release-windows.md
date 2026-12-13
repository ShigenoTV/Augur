# Build, signature et release Windows

Ce document décrit la chaîne qui va du code à l'installation chez un joueur, et ce qu'il
reste à configurer. Tout est prêt dans le dépôt ; il manque uniquement des comptes et
des secrets, listés plus bas.

## Vue d'ensemble

```
PR ──► CI ─┬─ « Prêt à fusionner » (~10 min) : Rust (fmt, clippy, tests), front, outillage
           └─ « Build Windows » (~8 min, en parallèle, indicatif) : installeur + test de démarrage
       └─► fusion sur main dès que « Prêt à fusionner » est vert

Actions > Release > Run workflow (sur main)              ← un seul bouton
  1. numéro de version (dernière publiée + 1), commit « Version X.Y.Z » + tag vX.Y.Z
  2. en parallèle : CI « Prêt à fusionner » verte sur main
                    build Windows signé (clés updater) + test de démarrage BLOQUANT
                    → release GitHub en brouillon (installeurs, .sig, latest.json, SHA256SUMS)
  3. publication en stable (environnement production) + vérification de latest.json
     └─ les applications installées se mettent à jour
  4. après coup : version reportée sur main par une PR fusionnée automatiquement
```

Deux principes : **rien n'atteint les joueurs sans CI verte, build signé et test de
démarrage réussi**, et **une version publiée ne se réécrit jamais** (on incrémente).

## CI : ce qu'on attend avant de fusionner

| Job | Durée | Bloque la fusion ? |
|---|---|---|
| Rust (fmt, clippy, tests) | ~8 min | oui, via « Prêt à fusionner » |
| Front (typage, Vitest) | ~1 min | oui, via « Prêt à fusionner » |
| Outillage de release et de données | ~1 min | oui, via « Prêt à fusionner » |
| **Prêt à fusionner** | — | **le contrôle à attendre** |
| Build Windows (non signé) + test de démarrage | ~8 min | non (indicatif) : le même test est bloquant dans « Release » |
| Simulation PoB PoE 2 (`simulation-pob2.yml`) | ~15-30 min | non ; ne tourne que si le moteur de calcul change |

Les tests Rust tournent dans le profil Cargo `ci` (`Cargo.toml`) : code optimisé, mais
assertions de debug et contrôles de dépassement gardés. Les tests Monte Carlo de la Forge
passaient ~55 min compilés sans optimisation ; ~2 min dans ce profil, sans retirer un seul test.

Si GitHub n'envoie pas l'événement `pull_request` (c'est arrivé), lancer la CI à la main :
Actions > CI > Run workflow, branche de la PR
(`gh api -X POST repos/ShigenoTV/Augur/actions/workflows/ci.yml/dispatches -f ref=<branche>`).

## Workflows

| Fichier | Déclencheur | Rôle |
|---|---|---|
| `.github/workflows/ci.yml` | PR, push sur `main`, manuel | Contrôle rapide « Prêt à fusionner » + build Windows indicatif. |
| `.github/workflows/release.yml` | manuel (**le bouton**) | Version, tag, build signé, test de démarrage, publication stable, latest.json, report sur main. |
| `.github/workflows/release-windows.yml` | appelé par `release.yml` ; secours : tag ou manuel | Build, artefacts de mise à jour signés, test de démarrage, release GitHub en brouillon. |
| `.github/workflows/promote-release.yml` | appelé par `release.yml` ; secours : manuel | Publication d'une release brouillon, avec garde-fous (pas de retour en arrière, latest.json vérifié). |
| `.github/workflows/simulation-pob2.yml` | PR touchant le moteur, manuel | Banc PoB PoE 2 contre le moteur d'Augur. |
| `.github/workflows/mise-a-jour-donnees.yml` | manuel | Régénère les données de jeu (RePoE, arbre PoB, Forge) et rend un rapport des différences. |

L'audit des dépendances (CVE) est dans `audit-securite.yml` (PR sécurité), pas ici.

## Numéro de version

- Calculé par `scripts/release/version.mjs` (testé dans la CI) : version saisie au
  lancement si elle est donnée (elle doit dépasser la dernière publiée) ; sinon la version
  déjà montée par une PR si elle dépasse la dernière publiée ; sinon dernière publiée + 1
  sur le dernier chiffre (0.1.58 → 0.1.59). Pour un saut (ex. 0.2.0), saisir la version.
- Elle est écrite dans les quatre fichiers qui la portent : `apps/desktop/src-tauri/tauri.conf.json`,
  `apps/desktop/package.json`, `apps/desktop/src-tauri/Cargo.toml` et l'entrée
  `augur-desktop` de `Cargo.lock`. Plus de PR de version à fusionner avant la release.
- Le commit « Version X.Y.Z » est posé sur le dernier commit de main et porte le tag ;
  la release construit ce tag. La protection de main interdit au workflow d'y pousser
  directement : la version y est reportée **après** la publication par une PR que le
  workflow ouvre et fusionne lui-même. Si GitHub refuse (réglage « Allow GitHub Actions to
  create and approve pull requests » désactivé dans Settings > Actions > General), le run
  l'indique en avertissement ; rien n'est cassé, la release suivante repart du dernier tag publié.
- Seules les versions `X.Y.Z` passent : pas de canal bêta (décision de Max du 19/11/2026).
- L'updater Tauri n'installe qu'une version **supérieure** à celle en place.

## Configuration attendue dans l'application (thread front/desktop)

Dans `apps/desktop/src-tauri/tauri.conf.json` :

```json
{
  "bundle": { "createUpdaterArtifacts": true },
  "plugins": {
    "updater": {
      "pubkey": "<CLÉ PUBLIQUE minisign générée par Max>",
      "endpoints": ["https://updates.<domaine>/channels/stable/latest.json"],
      "windows": { "installMode": "passive" }
    }
  }
}
```

La CI force `createUpdaterArtifacts` et
injecte la commande de signature, l'application n'a donc rien d'autre à prévoir.

## Test de démarrage (bloquant)

Après le build, `scripts/release/smoke-test-windows.ps1` installe l'installeur NSIS en
silencieux, lance Augur et vérifie pendant 20 s que le processus reste vivant, qu'aucune
ligne `ERREUR` (dont les pannes) n'apparaît dans `augur.log` et que la ligne
« démarrage d'Augur vX.Y.Z » y est écrite. En cas d'échec, la release s'arrête avant la
création de la release GitHub : aucun installeur n'est publié. Le même test tourne dans la
CI (job « Build Windows ») sur chaque PR, à titre indicatif : il ne bloque pas la fusion,
mais il bloque toujours la publication. Né du crash au lancement de la v0.1.36.

## Hébergement des mises à jour (GitHub Releases)

Les mises à jour sont servies par les releases GitHub du dépôt (public) :

- la release attache les installeurs, leurs `.sig` et `latest.json` à la release brouillon ;
- l'application interroge `https://github.com/ShigenoTV/Augur/releases/latest/download/latest.json` ;
- « Promouvoir une release » (canal `stable`) publie la release brouillon, ce qui la
  rend « latest » et donc visible des applications installées.

Limite : pas de canal bêta. L'hébergement sur CDN (Cloudflare R2) prévu au départ a été
retiré le 19/11/2026 (voir [docs/archive.md](../archive.md)) ; le récupérer demanderait
de restaurer les étapes R2 des workflows et une version de l'application avec le nouvel endpoint.

## Signature Authenticode : pas de certificat (décision du 2026-10-31)

Max a décidé de **ne pas acheter de certificat de signature de code vérifié**. Le
pipeline publie donc des installeurs **non signés Authenticode** (mode par défaut
`AUGUR_SIGNING_MODE=none`, un avertissement est affiché dans le run).

Ce qui reste signé, gratuitement, avec nos propres clés :

- **les mises à jour** (clé minisign de l'updater Tauri) : une application installée
  n'accepte qu'une mise à jour signée par le studio ;
- l'intégrité des installeurs est publiée dans `SHA256SUMS.txt` sur chaque release.

Conséquences à connaître :

- À l'installation, Windows SmartScreen affiche « Windows a protégé votre ordinateur » ;
  le joueur doit cliquer sur **Informations complémentaires > Exécuter quand même**.
  Prévoir ce geste dans le guide d'installation des testeurs. Les mises à jour
  automatiques suivantes ne déclenchent pas cet écran.
- La Definition of Done du sprint 1 « installation sans alerte SmartScreen » n'est pas
  atteignable sans certificat et doit être amendée.
- Les antivirus signalent plus souvent les binaires non signés : soumettre chaque
  version à Microsoft Defender (gratuit, lien plus bas) avant de la promouvoir.

Si la décision change, le pipeline sait déjà signer : `AUGUR_SIGNING_MODE=azure`
(Azure Artifact Signing) ou `signtool` (certificat sur HSM cloud), avec les secrets
listés ci-dessous. Rien d'autre à modifier.

## Configuration GitHub (Settings du dépôt)

**Environnements** (Settings > Environments) :

- `release` : clé de l'updater (et secrets Authenticode si un jour utilisés). Restreindre aux tags `v*`.
- `production` : **Required reviewers = Max**. Protège la promotion des versions.

**Secrets**

| Nom | Environnement | Contenu |
|---|---|---|
| `TAURI_SIGNING_PRIVATE_KEY` | release | Clé privée minisign de l'updater. |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | release | Son mot de passe. |
| `AZURE_TENANT_ID`, `AZURE_CLIENT_ID`, `AZURE_CLIENT_SECRET` | release (optionnel) | Principal de service autorisé à signer (rôle *Trusted Signing Certificate Profile Signer*, renommé « Artifact Signing » selon la date). |
| `AUGUR_SIGNING_THUMBPRINT` | release (optionnel) | Empreinte du certificat (mode `signtool` seulement). |

**Variables**

| Nom | Exemple |
|---|---|
| `AUGUR_SIGNING_MODE` | `none` (défaut) ; `azure` ou `signtool` si un certificat est pris plus tard |
| `AZURE_SIGNING_ENDPOINT` | `https://weu.codesigning.azure.net` |
| `AZURE_SIGNING_ACCOUNT`, `AZURE_SIGNING_PROFILE` | noms choisis dans Azure |

## Générer les clés (sur le poste de Max, jamais dans un chat ni un dépôt)

```sh
# Clé de l'updater (minisign) : la publique va dans tauri.conf.json
pnpm --dir apps/desktop tauri signer generate -w ~/.tauri/augur-updater.key
```

Conserver une copie hors ligne de la clé privée (gestionnaire de mots de passe +
sauvegarde chiffrée). **Perdre la clé de l'updater oblige chaque joueur à réinstaller
l'application à la main.**

## Publier une version

1. Actions > **Release** > Run workflow, branche `main` (champ « Version » vide en temps
   normal). En ligne de commande :
   `gh api -X POST repos/ShigenoTV/Augur/actions/workflows/release.yml/dispatches -f ref=main`
   (ou `-f inputs[version]=0.2.0`).
2. C'est tout : le run s'arrête avant toute publication si la CI de main est rouge, si
   le build ou la signature échoue, ou si le test de démarrage échoue. ~15 min au total.
3. Un échec d'infrastructure (HTTP 500 de GitHub à l'envoi des fichiers…) se règle par
   « Re-run failed jobs » ; un nouveau lancement reprend aussi le tag non publié.
4. Installeurs non signés Authenticode : soumettre si besoin les installeurs à Microsoft
   Defender (https://www.microsoft.com/wdsi/filesubmission).

Deux lancements simultanés ne publient pas deux fois : le second attend la fin du premier
(groupe de concurrence `release`), puis calcule la version suivante.

## Retour arrière

Les versions publiées restent sur GitHub Releases. Pour revenir en arrière, publier une version
corrective **supérieure** (ex. 0.3.1 qui reprend le code de 0.3.0) : l'updater refuse
les versions inférieures, et le workflow de promotion aussi. Pour une fonctionnalité
cassée par un patch du jeu, utiliser le kill switch distant plutôt qu'une release.
