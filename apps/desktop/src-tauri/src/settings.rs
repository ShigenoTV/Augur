//! Réglages locaux de l'application (`settings.json` dans le dossier de
//! configuration Augur). Aucune donnée sensible : les jetons OAuth iront dans
//! le Gestionnaire d'identification Windows (SECURITY.md).

use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::game::Game;

/// Ligue poe.ninja utilisée quand le joueur n'en a pas choisi.
pub const DEFAULT_LEAGUE: &str = "Conquerors of Wraeclast";
/// Ligue PoE 1 par défaut : Standard ne disparaît pas à la fin d'une ligue temporaire.
pub const DEFAULT_LEAGUE_POE1: &str = "Standard";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Canal bêta des mises à jour (option « Rejoindre la bêta »).
    pub beta_channel: bool,
    /// Chemin de `Client.txt` choisi par le joueur (prioritaire sur la détection).
    pub client_log_path: Option<String>,
    /// Ligue poe.ninja des prix de la Forge (`None` : [`DEFAULT_LEAGUE`]).
    pub league: Option<String>,
    /// Raccourcis de l'overlay, modifiables (voir `shortcuts.rs`).
    pub shortcuts: ShortcutSettings,
    /// Budget de la recherche d'upgrades (`None` : sans limite).
    pub upgrade_budget: Option<u32>,
    /// Devise du budget PoE 2 : « exalt » (par défaut), « chaos » ou « divine ».
    pub upgrade_budget_currency: Option<String>,
    /// Alt+U cherche l'objet du personnage cible pour l'emplacement (quand la
    /// cible en a un), au lieu d'un objet meilleur que celui porté.
    pub upgrade_search_target: bool,
    /// Jeu actif (sélecteur « POE 1 / POE 2 »). Les champs ci-dessus sans
    /// préfixe sont ceux de PoE 2, pour relire les anciens fichiers à l'identique.
    pub game: Game,
    /// Réglages propres à PoE 1.
    pub poe1: GameSettings,
    /// Affichage de l'overlay : version compacte, taille, épinglage.
    pub overlay: OverlaySettings,
    /// Langue de l'interface (les noms de mods et d'objets restent en anglais).
    pub language: Language,
    /// Cote trade de PoE 2 (Ctrl+D par défaut, comme Exiled Exchange 2).
    pub price_check: PriceCheckSettings,
    /// Commandes de chat sur une touche (`chat_commands.rs`), communes aux deux jeux.
    pub chat_commands: Vec<ChatCommand>,
    /// Contrôle des Waystones (PoE 2) : mods surlignés par profil.
    pub waystones: WaystoneSettings,
    /// Contrôle des cartes (PoE 1) : mêmes marques et profils que les Waystones,
    /// gardés à part (les mods des cartes de PoE 1 ne sont pas ceux de PoE 2).
    pub maps: WaystoneSettings,
    /// Démarrage automatique : coupé, avec Windows, ou au lancement du jeu.
    pub autostart: crate::autostart::AutoStart,
}

/// Nombre de profils du contrôle des Waystones.
pub const WAYSTONE_PROFILES: usize = 3;
/// Mods marqués au plus par profil.
pub const WAYSTONE_RULES_MAX: usize = 500;

/// Marque d'un mod de Waystone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WaystoneDecision {
    /// À éviter absolument (rouge).
    Danger,
    /// Gênant (orange).
    Warning,
    /// Voulu (vert).
    Desirable,
}

/// Contrôle des Waystones : profil actif et, par profil, la marque de chaque mod
/// (texte du mod, chiffres remplacés par « # », en minuscules).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WaystoneSettings {
    pub profile: u8,
    pub profiles: Vec<std::collections::BTreeMap<String, WaystoneDecision>>,
}

impl Default for WaystoneSettings {
    fn default() -> Self {
        Self {
            profile: 0,
            profiles: vec![Default::default(); WAYSTONE_PROFILES],
        }
    }
}

impl WaystoneSettings {
    /// Remet un réglage abîmé dans les bornes (3 profils, profil actif valide).
    pub fn borner(mut self) -> Self {
        self.profiles
            .resize_with(WAYSTONE_PROFILES, Default::default);
        if usize::from(self.profile) >= WAYSTONE_PROFILES {
            self.profile = 0;
        }
        for rules in &mut self.profiles {
            rules.retain(|k, _| !k.trim().is_empty() && k.chars().count() <= 300);
            while rules.len() > WAYSTONE_RULES_MAX {
                let last = rules.keys().next_back().cloned();
                if let Some(k) = last {
                    rules.remove(&k);
                }
            }
        }
        self
    }
}

/// Une commande de chat envoyée au jeu par une touche (« /hideout » sur F5…).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ChatCommand {
    /// Texte tapé dans le chat. `@last` au début ou à la fin : dernier joueur en message privé.
    pub text: String,
    /// Raccourci (« F5 », « Ctrl+F2 ») ; vide = aucun.
    pub hotkey: String,
    /// Envoyer le message (Entrée) ; sinon le texte reste dans le chat, à compléter.
    pub send: bool,
}

impl Default for ChatCommand {
    fn default() -> Self {
        Self {
            text: String::new(),
            hotkey: String::new(),
            send: true,
        }
    }
}

/// Commandes proposées au premier lancement, comme Exiled Exchange 2, mais sans
/// aucune touche : rien n'est pris au jeu tant que le joueur n'en choisit pas.
pub fn chat_commands_par_defaut() -> Vec<ChatCommand> {
    [
        "/hideout",
        "/exit",
        "@last ty",
        "/invite @last",
        "/tradewith @last",
        "/hideout @last",
    ]
    .into_iter()
    .map(|text| ChatCommand {
        text: text.into(),
        ..Default::default()
    })
    .collect()
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            beta_channel: false,
            client_log_path: None,
            league: None,
            shortcuts: ShortcutSettings::default(),
            upgrade_budget: None,
            upgrade_budget_currency: None,
            upgrade_search_target: false,
            game: Game::default(),
            poe1: GameSettings::default(),
            overlay: OverlaySettings::default(),
            language: Language::default(),
            price_check: PriceCheckSettings::default(),
            chat_commands: chat_commands_par_defaut(),
            waystones: WaystoneSettings::default(),
            maps: WaystoneSettings::default(),
            autostart: Default::default(),
        }
    }
}

/// Marge par défaut des mods cherchés par la cote Alt+D : −20 %, soit 80 % de leur valeur.
pub const PRICE_CHECK_MARGIN_DEFAULT: u8 = 20;
/// Marge maximale (au-delà, la recherche ne compare plus grand-chose).
pub const PRICE_CHECK_MARGIN_MAX: u8 = 50;

/// Devise des prix de la cote Alt+D, jusqu'à une divine (au-delà : en divines).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PriceCurrency {
    #[default]
    Exalted,
    Chaos,
}

/// Vendeurs cherchés par la cote Alt+D, comme le menu du site de trade PoE 2.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PriceSellers {
    /// « Instant Buyout and In Person ».
    #[default]
    Both,
    /// « Instant Buyout » seul (coffre de marchand, achat immédiat).
    Instant,
    /// Vendeurs en ligne, échange en personne seul (le choix d'avant le 15/12/2026).
    InPerson,
}

impl PriceSellers {
    /// Valeur `query.status.option` du site de trade.
    pub fn status(self) -> &'static str {
        match self {
            Self::Both => "available",
            Self::Instant => "securable",
            Self::InPerson => "online",
        }
    }
}

/// Réglages de la cote trade Alt+D (PoE 2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PriceCheckSettings {
    /// Ligue privée (« My League (PL12345) ») : remplace la ligue souhaitée pour la cote seulement
    /// (les cours poe.ninja restent ceux de la ligue souhaitée).
    pub private_league: Option<String>,
    /// Nom de compte du joueur (« Nom#1234 » ou « Nom ») : ses annonces sont écartées du prix.
    pub account_name: Option<String>,
    /// Les mods sont cherchés à (100 − marge) % de leur valeur ; 0 = valeur exacte.
    pub stat_margin: u8,
    pub currency: PriceCurrency,
    /// Vendeurs cherchés : Instant Buyout, en personne, ou les deux.
    pub sellers: PriceSellers,
}

impl Default for PriceCheckSettings {
    fn default() -> Self {
        Self {
            private_league: None,
            account_name: None,
            stat_margin: PRICE_CHECK_MARGIN_DEFAULT,
            currency: PriceCurrency::Exalted,
            sellers: PriceSellers::Both,
        }
    }
}

impl PriceCheckSettings {
    /// Part de la valeur des mods demandée au site de trade (0,8 par défaut, 1 = valeur exacte).
    pub fn part(&self) -> f64 {
        1.0 - f64::from(self.stat_margin.min(PRICE_CHECK_MARGIN_MAX)) / 100.0
    }

    /// Ligue de la cote : la ligue privée si le joueur en a donné une, sinon `league`.
    pub fn league<'a>(&'a self, league: &'a str) -> &'a str {
        non_vide(&self.private_league).unwrap_or(league)
    }

    /// Nom de compte, s'il est renseigné.
    pub fn account(&self) -> Option<&str> {
        non_vide(&self.account_name)
    }
}

/// Langue de l'interface d'Augur. Le français reste la langue par défaut :
/// un fichier de réglages d'avant ce réglage se relit à l'identique.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Fr,
    En,
}

/// Événement émis quand le joueur change la langue (charge : [`Language`]).
pub const EVENT_LANGUAGE: &str = "augur://language-changed";

/// Taille de l'overlay, en pour cent (bornes du curseur de Réglages).
pub const OVERLAY_SCALE_MIN: u16 = 80;
pub const OVERLAY_SCALE_MAX: u16 = 150;

/// Affichage de l'overlay, commun aux deux jeux.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct OverlaySettings {
    /// Version compacte : verdict, gain principal, prix et alertes seulement.
    pub compact: bool,
    /// Taille en pour cent (100 = taille d'origine).
    pub scale: u16,
    /// Épinglé : l'overlay ne se ferme plus quand le curseur s'éloigne et
    /// reste à la place choisie (fermeture par Échap ou le bouton).
    pub pinned: bool,
    /// Dernière place de l'overlay épinglé (coin haut gauche, pixels physiques).
    pub pinned_position: Option<(i32, i32)>,
    /// Bandeau Atlas Ledger en haut de l'écran pendant une session (activé
    /// par défaut : il n'apparaît que si le joueur lance une session).
    pub ledger_banner: bool,
    /// Dernière place de la calculatrice (coin haut gauche, pixels physiques).
    pub calculator_position: Option<(i32, i32)>,
}

impl Default for OverlaySettings {
    fn default() -> Self {
        Self {
            compact: false,
            scale: 100,
            pinned: false,
            pinned_position: None,
            ledger_banner: true,
            calculator_position: None,
        }
    }
}

/// Réglages qui dépendent du jeu (pour PoE 1 ; ceux de PoE 2 sont à la racine).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GameSettings {
    pub client_log_path: Option<String>,
    pub league: Option<String>,
    /// Budget de la recherche d'upgrades (`None` : sans limite).
    pub upgrade_budget: Option<u32>,
    /// Devise du budget : « chaos » (par défaut) ou « divine ».
    pub upgrade_budget_currency: Option<String>,
}

fn non_vide(s: &Option<String>) -> Option<&str> {
    s.as_deref().map(str::trim).filter(|l| !l.is_empty())
}

impl Settings {
    /// Budget de la recherche d'upgrades PoE 2 au format du site de trade
    /// (montant, devise « exalted », « chaos » ou « divine »).
    pub fn budget_recherche(&self) -> Option<(u32, &'static str)> {
        let max = self.upgrade_budget.filter(|b| *b > 0)?;
        let devise = match self.upgrade_budget_currency.as_deref() {
            Some("chaos") => "chaos",
            Some("divine") => "divine",
            _ => "exalted",
        };
        Some((max, devise))
    }

    /// Ligue effective : celle du joueur, sinon la ligue par défaut.
    pub fn league(&self) -> &str {
        non_vide(&self.league).unwrap_or(DEFAULT_LEAGUE)
    }

    /// Ligue effective d'un jeu.
    pub fn league_for(&self, game: Game) -> &str {
        match game {
            Game::Poe2 => self.league(),
            Game::Poe1 => non_vide(&self.poe1.league).unwrap_or(DEFAULT_LEAGUE_POE1),
        }
    }

    /// Chemin de `Client.txt` choisi par le joueur pour un jeu.
    pub fn client_log_path_for(&self, game: Game) -> Option<&str> {
        match game {
            Game::Poe2 => self.client_log_path.as_deref(),
            Game::Poe1 => self.poe1.client_log_path.as_deref(),
        }
    }

    /// Change le chemin de `Client.txt` d'un jeu.
    pub fn set_client_log_path_for(&mut self, game: Game, path: Option<String>) {
        match game {
            Game::Poe2 => self.client_log_path = path,
            Game::Poe1 => self.poe1.client_log_path = path,
        }
    }

    /// Change la ligue d'un jeu.
    pub fn set_league_for(&mut self, game: Game, league: Option<String>) {
        match game {
            Game::Poe2 => self.league = league,
            Game::Poe1 => self.poe1.league = league,
        }
    }
}

/// Raccourcis de l'overlay, au format « Alt+U », « Ctrl+Shift+F2 », « Escape ».
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ShortcutSettings {
    pub close_overlay: String,
    pub upgrade_search: String,
    /// Cote trade de l'unique ou du rare affiché.
    pub price_check: String,
    /// Ouvre ou ferme la calculatrice (vide : aucun raccourci).
    pub calculator: String,
    /// Version des raccourcis par défaut du fichier : 0 = d'avant le 18/12/2026, où la
    /// cote était sur Alt+D (passée sur Ctrl+D à la demande de Max, voir `migrer`).
    #[serde(default)]
    pub version: u8,
}

/// Version actuelle des raccourcis par défaut.
pub const SHORTCUTS_VERSION: u8 = 1;

impl ShortcutSettings {
    /// Ancien fichier : la cote encore sur l'ancien défaut (Alt+D) passe sur Ctrl+D.
    /// Un raccourci choisi par le joueur est gardé.
    pub fn migrer(&mut self) {
        if self.version < 1 && self.price_check.trim().eq_ignore_ascii_case("Alt+D") {
            self.price_check = "Ctrl+D".into();
        }
        self.version = SHORTCUTS_VERSION;
    }
}

impl Default for ShortcutSettings {
    fn default() -> Self {
        Self {
            close_overlay: "Escape".into(),
            upgrade_search: "Alt+U".into(),
            price_check: "Ctrl+D".into(),
            calculator: "Alt+C".into(),
            version: SHORTCUTS_VERSION,
        }
    }
}

#[derive(Default)]
pub struct SettingsStore {
    current: Mutex<Settings>,
}

fn file(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|d| d.join("settings.json"))
}

impl SettingsStore {
    pub fn load(app: &AppHandle) -> Self {
        let mut settings: Settings = file(app)
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        settings.shortcuts.migrer();
        Self {
            current: Mutex::new(settings),
        }
    }

    pub fn get(&self) -> Settings {
        self.current
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn update(
        &self,
        app: &AppHandle,
        change: impl FnOnce(&mut Settings),
    ) -> std::io::Result<Settings> {
        let mut guard = self.current.lock().unwrap_or_else(|e| e.into_inner());
        change(&mut guard);
        if let Some(path) = file(app) {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            let json = serde_json::to_vec_pretty(&*guard).map_err(std::io::Error::other)?;
            std::fs::write(path, json)?;
        }
        Ok(guard.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cote_alt_d_par_defaut_et_reglee() {
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s.price_check.part(), 0.8);
        assert_eq!(s.price_check.league("Rise"), "Rise");
        assert_eq!(s.price_check.account(), None);
        let s: Settings = serde_json::from_str(
            r#"{"priceCheck":{"privateLeague":"My League (PL1)","accountName":" Moi#1 ","statMargin":0,"currency":"chaos"}}"#,
        )
        .unwrap();
        assert_eq!(s.price_check.part(), 1.0);
        assert_eq!(s.price_check.league("Rise"), "My League (PL1)");
        assert_eq!(s.price_check.account(), Some("Moi#1"));
        assert_eq!(s.price_check.currency, PriceCurrency::Chaos);
        // Réglages d'avant le choix des vendeurs : les deux.
        assert_eq!(s.price_check.sellers, PriceSellers::Both);
        let s: Settings = serde_json::from_str(r#"{"priceCheck":{"sellers":"instant"}}"#).unwrap();
        assert_eq!(s.price_check.sellers.status(), "securable");
        assert_eq!(PriceSellers::InPerson.status(), "online");
        assert_eq!(PriceSellers::Both.status(), "available");
        // Marge hors bornes : ramenée à 50 %.
        let p = PriceCheckSettings {
            stat_margin: 90,
            ..Default::default()
        };
        assert_eq!(p.part(), 0.5);
    }

    #[test]
    fn cote_passe_de_alt_d_a_ctrl_d() {
        // Fichier d'avant le 18/12/2026, cote sur l'ancien défaut : Ctrl+D.
        let mut s: Settings =
            serde_json::from_str(r#"{"shortcuts":{"priceCheck":"Alt+D"}}"#).unwrap();
        assert_eq!(s.shortcuts.version, 0);
        s.shortcuts.migrer();
        assert_eq!(s.shortcuts.price_check, "Ctrl+D");
        // Raccourci choisi par le joueur : gardé.
        let mut s: Settings =
            serde_json::from_str(r#"{"shortcuts":{"priceCheck":"Alt+F2"}}"#).unwrap();
        s.shortcuts.migrer();
        assert_eq!(s.shortcuts.price_check, "Alt+F2");
        // Alt+D choisi après la migration : gardé.
        let mut s: Settings =
            serde_json::from_str(r#"{"shortcuts":{"priceCheck":"Alt+D","version":1}}"#).unwrap();
        s.shortcuts.migrer();
        assert_eq!(s.shortcuts.price_check, "Alt+D");
        // Fichier vide : Ctrl+D.
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s.shortcuts.price_check, "Ctrl+D");
    }

    #[test]
    fn commandes_de_chat_sans_touche_par_defaut() {
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s.chat_commands.len(), 6);
        assert_eq!(s.chat_commands[0].text, "/hideout");
        assert!(
            s.chat_commands
                .iter()
                .all(|c| c.hotkey.is_empty() && c.send)
        );
        let s: Settings =
            serde_json::from_str(r#"{"chatCommands":[{"text":"/kingsmarch","hotkey":"F6"}]}"#)
                .unwrap();
        assert_eq!(s.chat_commands.len(), 1);
        assert!(s.chat_commands[0].send);
        let s: Settings = serde_json::from_str(r#"{"chatCommands":[]}"#).unwrap();
        assert!(s.chat_commands.is_empty());
    }

    #[test]
    fn waystones_trois_profils_bornes() {
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s.waystones.profiles.len(), WAYSTONE_PROFILES);
        let s: Settings = serde_json::from_str(
            r#"{"waystones":{"profile":7,"profiles":[{"area has patches of ignited ground":"danger","  ":"warning"}]}}"#,
        )
        .unwrap();
        let w = s.waystones.borner();
        assert_eq!(w.profile, 0);
        assert_eq!(w.profiles.len(), WAYSTONE_PROFILES);
        assert_eq!(w.profiles[0].len(), 1);
        assert_eq!(
            w.profiles[0].get("area has patches of ignited ground"),
            Some(&WaystoneDecision::Danger)
        );
    }

    #[test]
    fn cartes_poe1_a_part_des_waystones() {
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s.maps.profiles.len(), WAYSTONE_PROFILES);
        let s: Settings = serde_json::from_str(
            r#"{"maps":{"profile":1,"profiles":[{},{"monsters reflect #% of elemental damage":"danger"}]}}"#,
        )
        .unwrap();
        let m = s.maps.borner();
        assert_eq!(m.profile, 1);
        assert_eq!(
            m.profiles[1].get("monsters reflect #% of elemental damage"),
            Some(&WaystoneDecision::Danger)
        );
        assert!(s.waystones.profiles.iter().all(|p| p.is_empty()));
    }

    #[test]
    fn langue_francaise_par_defaut() {
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s.language, Language::Fr);
        let s: Settings = serde_json::from_str(r#"{"language":"en"}"#).unwrap();
        assert_eq!(s.language, Language::En);
        let json = serde_json::to_value(&s).unwrap();
        assert_eq!(json["language"], "en");
    }

    #[test]
    fn relit_un_fichier_partiel() {
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s, Settings::default());
        let s: Settings = serde_json::from_str(r#"{"betaChannel":true,"inconnu":1}"#).unwrap();
        assert!(s.beta_channel);
        assert_eq!(s.league(), DEFAULT_LEAGUE);
        assert_eq!(s.shortcuts, ShortcutSettings::default());
    }

    #[test]
    fn ancien_fichier_sans_calculatrice() {
        let s: Settings = serde_json::from_str(
            r#"{"shortcuts":{"closeOverlay":"Escape","upgradeSearch":"Alt+U","priceCheck":"Ctrl+D","version":1},"overlay":{"pinned":true}}"#,
        )
        .unwrap();
        assert_eq!(s.shortcuts.calculator, "Alt+C");
        assert_eq!(s.overlay.calculator_position, None);
    }

    #[test]
    fn bandeau_ledger_actif_par_defaut() {
        // Fichier d'une version sans bandeau : activé.
        let s: Settings = serde_json::from_str(r#"{"overlay":{"compact":true}}"#).unwrap();
        assert!(s.overlay.ledger_banner);
        assert!(s.overlay.compact);
        let s: Settings = serde_json::from_str(r#"{"overlay":{"ledgerBanner":false}}"#).unwrap();
        assert!(!s.overlay.ledger_banner);
    }

    #[test]
    fn ligue_choisie_ou_par_defaut() {
        let mut s = Settings::default();
        assert_eq!(s.league(), "Conquerors of Wraeclast");
        s.league = Some("  ".into());
        assert_eq!(s.league(), "Conquerors of Wraeclast");
        s.league = Some(" Standard ".into());
        assert_eq!(s.league(), "Standard");
        let s: Settings =
            serde_json::from_str(r#"{"shortcuts":{"upgradeSearch":"Ctrl+F5"}}"#).unwrap();
        assert_eq!(s.shortcuts.close_overlay, "Escape");
        assert_eq!(s.shortcuts.upgrade_search, "Ctrl+F5");
    }

    #[test]
    fn reglages_par_jeu() {
        // Ancien fichier : PoE 2, mêmes valeurs qu'avant.
        let mut s: Settings =
            serde_json::from_str(r#"{"clientLogPath":"D:/jeu","league":"Standard"}"#).unwrap();
        assert_eq!(s.game, Game::Poe2);
        assert_eq!(s.client_log_path_for(Game::Poe2), Some("D:/jeu"));
        assert_eq!(s.client_log_path_for(Game::Poe1), None);
        assert_eq!(s.league_for(Game::Poe1), DEFAULT_LEAGUE_POE1);
        s.set_league_for(Game::Poe1, Some("Covens".into()));
        s.set_client_log_path_for(Game::Poe1, Some("C:/poe1".into()));
        assert_eq!(s.league_for(Game::Poe1), "Covens");
        assert_eq!(s.league_for(Game::Poe2), "Standard");
        assert_eq!(s.client_log_path.as_deref(), Some("D:/jeu"));
        let relu: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(relu, s);
    }

    #[test]
    fn overlay_par_defaut_et_place_epinglee() {
        // Ancien fichier sans bloc overlay : affichage d'origine.
        let s: Settings = serde_json::from_str(r#"{"league":"Standard"}"#).unwrap();
        assert_eq!(s.overlay, OverlaySettings::default());
        assert_eq!(s.overlay.scale, 100);
        assert!(!s.overlay.compact && !s.overlay.pinned);
        let s: Settings =
            serde_json::from_str(r#"{"overlay":{"scale":400,"pinnedPosition":[10,-20]}}"#).unwrap();
        assert_eq!(
            s.overlay.scale, 400,
            "bornée à l'affichage (overlay/main.tsx)"
        );
        assert_eq!(s.overlay.pinned_position, Some((10, -20)));
        assert!(!s.overlay.pinned);
        let relu: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(relu, s);
    }

    #[test]
    fn budget_recherche_poe2_dans_sa_devise() {
        // Ancien fichier sans devise : exalts.
        let s: Settings = serde_json::from_str(r#"{"upgradeBudget":40}"#).unwrap();
        assert_eq!(s.budget_recherche(), Some((40, "exalted")));
        let s: Settings =
            serde_json::from_str(r#"{"upgradeBudget":3,"upgradeBudgetCurrency":"divine"}"#)
                .unwrap();
        assert_eq!(s.budget_recherche(), Some((3, "divine")));
        let s: Settings =
            serde_json::from_str(r#"{"upgradeBudget":80,"upgradeBudgetCurrency":"chaos"}"#)
                .unwrap();
        assert_eq!(s.budget_recherche(), Some((80, "chaos")));
        let s: Settings =
            serde_json::from_str(r#"{"upgradeBudget":0,"upgradeBudgetCurrency":"divine"}"#)
                .unwrap();
        assert_eq!(s.budget_recherche(), None);
    }
}
