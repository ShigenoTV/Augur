//! Raccourcis globaux. Règle GGG : une pression de touche ne déclenche
//! jamais plus d'une action. Touches envoyées au jeu : le Ctrl+C de la cote seule
//! (un par appui de Ctrl+D, voir `quick_price`) et les commandes de chat choisies
//! par le joueur (une commande par appui, voir `chat_commands`).
//!
//! Échap et Alt+U ne sont enregistrés que pendant l'affichage de l'overlay, pour
//! ne pas confisquer ces touches au jeu. Le raccourci de cote (Ctrl+D) l'est aussi
//! quand le jeu est au premier plan : il copie et cote l'objet survolé sans
//! Ctrl+C préalable. Ctrl+C et Ctrl+Alt+C passent par le presse-papier du jeu et
//! ne sont pas modifiables.

use std::sync::Mutex;
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

use crate::overlay;
use crate::settings::{SettingsStore, ShortcutSettings};

pub const EVENT_UPGRADE_SEARCH: &str = "augur://upgrade-search-requested";
pub const EVENT_PRICE_CHECK: &str = "augur://price-check-requested";

/// Combinaisons du jeu ou de Windows qu'Augur ne doit pas prendre.
const RESERVED: &[&str] = &[
    "Ctrl+C",
    "Ctrl+Alt+C",
    "Ctrl+V",
    "Ctrl+X",
    "Alt+F4",
    "Alt+Tab",
];

/// Lit et vérifie un raccourci saisi dans Réglages.
pub fn parse(text: &str) -> Result<Shortcut, String> {
    let text = text.trim();
    let shortcut: Shortcut = text
        .parse()
        .map_err(|_| format!("Raccourci illisible\u{a0}: « {text} »."))?;
    let mods = shortcut.mods;
    if mods.contains(Modifiers::SUPER) {
        return Err("La touche Windows est réservée au système.".into());
    }
    let reserved = RESERVED
        .iter()
        .filter_map(|r| r.parse::<Shortcut>().ok())
        .any(|r| r.id == shortcut.id);
    if reserved {
        return Err(format!(
            "« {text} » est déjà utilisé par le jeu ou par Windows."
        ));
    }
    let free_key = matches!(
        shortcut.key,
        Code::Escape
            | Code::F1
            | Code::F2
            | Code::F3
            | Code::F4
            | Code::F5
            | Code::F6
            | Code::F7
            | Code::F8
            | Code::F9
            | Code::F10
            | Code::F11
            | Code::F12
    );
    if !free_key && !mods.intersects(Modifiers::CONTROL | Modifiers::ALT) {
        return Err(format!(
            "« {text} » seul serait pris au jeu pendant l'affichage de l'overlay\u{a0}: ajoute Ctrl ou Alt (Échap et F1 à F12 peuvent rester seuls)."
        ));
    }
    if matches!(
        shortcut.key,
        Code::ControlLeft
            | Code::ControlRight
            | Code::AltLeft
            | Code::AltRight
            | Code::ShiftLeft
            | Code::ShiftRight
    ) {
        return Err("Il manque la touche principale.".into());
    }
    Ok(shortcut)
}

/// Vérifie les raccourcis de l'overlay.
pub fn validate(s: &ShortcutSettings) -> Result<(), String> {
    let close = parse(&s.close_overlay)?;
    let upgrade = parse(&s.upgrade_search)?;
    let price = parse(&s.price_check)?;
    if close.id == upgrade.id || close.id == price.id || upgrade.id == price.id {
        return Err("Les raccourcis doivent être différents.".into());
    }
    // Calculatrice : facultative (vide = aucun raccourci).
    let calculator = s.calculator.trim();
    if !calculator.is_empty() {
        let c = parse(calculator)?;
        if [close.id, upgrade.id, price.id].contains(&c.id) {
            return Err("Les raccourcis doivent être différents.".into());
        }
    }
    Ok(())
}

/// Raccourcis en vigueur : fermer, chercher mieux, coter (valeurs par défaut si le fichier de
/// réglages est abîmé).
fn current(app: &AppHandle) -> [Shortcut; 3] {
    let mut s = app.state::<SettingsStore>().get().shortcuts;
    if validate(&s).is_err() {
        s = ShortcutSettings::default();
    }
    let def = ShortcutSettings::default();
    let lire = |v: &str, d: &str| parse(v).unwrap_or_else(|_| parse(d).unwrap());
    [
        lire(&s.close_overlay, &def.close_overlay),
        lire(&s.upgrade_search, &def.upgrade_search),
        lire(&s.price_check, &def.price_check),
    ]
}

/// Plugin avec le gestionnaire unique de tous les raccourcis d'Augur.
pub fn plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, shortcut, event| {
            if event.state() != ShortcutState::Pressed {
                return;
            }
            let [close, upgrade, price] = current(app);
            if crate::chat_commands::handle(app, shortcut.id) {
                // Une seule action : la commande de chat liée à cette touche, une fois.
            } else if crate::calculator::handle(app, shortcut.id) {
                // Une seule action : ouvrir ou fermer la calculatrice.
            } else if shortcut.id == close.id {
                overlay::hide(app);
                // Échap pris par l'overlay : la calculatrice rend aussi le clavier au jeu.
                crate::calculator::set_keyboard(app, false);
            } else if shortcut.id == upgrade.id {
                // Une seule action : demander à l'interface de préparer la
                // recherche. La requête de trade part ensuite du client, une fois.
                let _ = app.emit_to(overlay::LABEL, EVENT_UPGRADE_SEARCH, ());
            } else if shortcut.id == price.id {
                // Une seule action : un Ctrl+C puis la cote de l'objet copié, ou la cote de
                // l'objet déjà affiché, une fois par appui.
                crate::quick_price::requested(app);
            }
        })
        .build()
}

pub fn register_overlay(app: &AppHandle) {
    let [close, upgrade, _] = current(app);
    for s in [close, upgrade] {
        if let Err(err) = app.global_shortcut().register(s) {
            log::warn!("raccourci {s:?} indisponible : {err}");
        }
    }
    sync_price_key(app);
}

pub fn unregister_overlay(app: &AppHandle) {
    let [close, upgrade, _] = current(app);
    for s in [close, upgrade] {
        let _ = app.global_shortcut().unregister(s);
    }
    sync_price_key(app);
}

/// Raccourci de cote actuellement pris (au jeu ou pendant l'overlay).
#[derive(Default)]
pub struct PriceKey(Mutex<Option<Shortcut>>, std::sync::atomic::AtomicBool);

const PRICE_KEY_POLL: Duration = Duration::from_millis(150);

/// Prend le raccourci de cote quand le jeu est au premier plan ou l'overlay affiché,
/// et le rend dès que ni l'un ni l'autre (Ctrl+D reste libre dans les autres applis).
pub fn sync_price_key(app: &AppHandle) {
    let wanted =
        crate::game_window::game_is_foreground() || app.state::<overlay::OverlayCtl>().is_visible();
    let price = current(app)[2];
    let state = app.state::<PriceKey>();
    let mut held = state.0.lock().unwrap_or_else(|e| e.into_inner());
    // Raccourci changé dans Réglages ou plus voulu : l'ancien est rendu.
    if let Some(s) = *held
        && (!wanted || s.id != price.id)
    {
        let _ = app.global_shortcut().unregister(s);
        *held = None;
    }
    if wanted && held.is_none() {
        match app.global_shortcut().register(price) {
            Ok(()) => {
                *held = Some(price);
                state.1.store(false, std::sync::atomic::Ordering::Relaxed);
            }
            // Pris par une autre appli : signalé une fois, pas à chaque passage.
            Err(err) => {
                if !state.1.swap(true, std::sync::atomic::Ordering::Relaxed) {
                    log::warn!("raccourci {price:?} indisponible : {err}");
                }
            }
        }
    }
}

/// Suit la fenêtre au premier plan pour prendre ou rendre le raccourci de cote.
pub fn spawn_price_key_guard(app: AppHandle) {
    let spawned = std::thread::Builder::new()
        .name("augur-price-key".into())
        .spawn(move || {
            loop {
                std::thread::sleep(PRICE_KEY_POLL);
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || {
                    sync_price_key(&handle);
                    crate::chat_commands::sync(&handle);
                    crate::calculator::sync_key(&handle);
                });
            }
        });
    if let Err(err) = spawned {
        log::error!("raccourci de cote non suivi : {err}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(close: &str, upgrade: &str) -> ShortcutSettings {
        ShortcutSettings {
            close_overlay: close.into(),
            upgrade_search: upgrade.into(),
            price_check: "Ctrl+D".into(),
            calculator: "Alt+C".into(),
            version: crate::settings::SHORTCUTS_VERSION,
        }
    }

    #[test]
    fn valeurs_par_defaut_valides() {
        assert!(validate(&ShortcutSettings::default()).is_ok());
        assert_eq!(parse("Escape").unwrap().key, Code::Escape);
        let u = parse("Alt+U").unwrap();
        assert_eq!((u.mods, u.key), (Modifiers::ALT, Code::KeyU));
    }

    #[test]
    fn accepte_les_combinaisons_courantes() {
        assert!(parse("Ctrl+Shift+U").is_ok());
        assert!(parse("F5").is_ok());
        assert!(parse("Alt+Digit1").is_ok());
        assert!(validate(&set("F2", "Ctrl+Alt+U")).is_ok());
    }

    #[test]
    fn refuse_les_touches_du_jeu_et_les_touches_seules() {
        assert!(parse("Ctrl+C").is_err());
        assert!(parse("Ctrl+Alt+C").is_err());
        assert!(parse("Alt+F4").is_err());
        assert!(parse("U").is_err());
        assert!(parse("Shift+U").is_err());
        assert!(parse("Super+U").is_err());
        assert!(parse("").is_err());
        assert!(parse("Alt+").is_err());
    }

    #[test]
    fn calculatrice_facultative_et_distincte() {
        let mut s = ShortcutSettings::default();
        assert_eq!(s.calculator, "Alt+C");
        s.calculator = String::new();
        assert!(validate(&s).is_ok(), "aucun raccourci de calculatrice");
        s.calculator = "Alt+U".into();
        assert!(
            validate(&s).is_err(),
            "même touche que la recherche d'upgrades"
        );
        s.calculator = "C".into();
        assert!(validate(&s).is_err(), "lettre seule");
        s.calculator = "F7".into();
        assert!(validate(&s).is_ok());
    }

    #[test]
    fn refuse_deux_raccourcis_identiques() {
        assert!(validate(&set("Alt+U", "alt+KeyU")).is_err());
        assert!(validate(&set("Escape", "Ctrl+D")).is_err());
    }
}
