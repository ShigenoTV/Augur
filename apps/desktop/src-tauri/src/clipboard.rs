//! Surveillance du presse-papier : quand le joueur fait Ctrl+C sur un objet
//! dans le jeu, le texte de l'objet arrive dans le presse-papier. Augur le
//! lit. Exceptions : le Ctrl+C unique de la cote seule (`quick_price`) et les
//! commandes de chat (`chat_commands`), qui passent par le presse-papier puis le
//! remettent ; ces écritures d'Augur ne sont pas lues comme un objet copié.

use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};

use crate::contracts::events;
use crate::measures::{self, MeasureState};
use crate::{AppState, game_window, item_text, overlay};

const POLL: Duration = Duration::from_millis(60);
/// Pendant l'attente de l'objet copié par la touche de cote : lecture du compteur du
/// presse-papier (rien d'autre) toutes les 10 ms, la cote part ~25 ms plus tôt en moyenne.
const POLL_COTE: Duration = Duration::from_millis(10);
/// Événement propre à l'appli (hors contrat) : charge `AppError`, émis quand
/// le texte copié ressemble à un objet mais que le parseur le refuse.
pub const EVENT_ITEM_UNRECOGNIZED: &str = "augur://item-unrecognized";

/// Jeton qui change à chaque modification du presse-papier.
#[cfg(windows)]
fn change_token(_clipboard: &mut Option<arboard::Clipboard>) -> u64 {
    // SAFETY : lecture d'un compteur système, sans effet de bord.
    u64::from(unsafe { windows::Win32::System::DataExchange::GetClipboardSequenceNumber() })
}

#[cfg(not(windows))]
fn change_token(clipboard: &mut Option<arboard::Clipboard>) -> u64 {
    use std::hash::{Hash, Hasher};
    let text = clipboard
        .as_mut()
        .and_then(|c| c.get_text().ok())
        .unwrap_or_default();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    h.finish()
}

/// Fil de surveillance, pour le réveiller dès un appui sur la touche de cote.
static WATCHER: std::sync::OnceLock<std::thread::Thread> = std::sync::OnceLock::new();

/// Réveille la surveillance (touche de cote pressée) : elle passe tout de suite au rythme
/// de 10 ms au lieu de finir son attente de 60 ms.
pub fn wake_watcher() {
    if let Some(t) = WATCHER.get() {
        t.unpark();
    }
}

pub fn spawn_watcher(app: AppHandle) {
    let spawned = std::thread::Builder::new()
        .name("augur-clipboard".into())
        .spawn(move || {
            let _ = WATCHER.set(std::thread::current());
            let mut clipboard = arboard::Clipboard::new().ok();
            let mut last = change_token(&mut clipboard);
            loop {
                let attente = if app
                    .state::<crate::quick_price::PendingPriceCheck>()
                    .is_armed()
                {
                    POLL_COTE
                } else {
                    POLL
                };
                std::thread::park_timeout(attente);
                let token = change_token(&mut clipboard);
                if token == last {
                    continue;
                }
                last = token;
                if crate::chat_commands::clipboard_is_ours() {
                    continue;
                }
                // Pendant une session de mesures, les codes Path of Building
                // copiés depuis PoB (jeu pas au premier plan) sont aussi gardés.
                let measuring = app.state::<MeasureState>().is_active();
                let in_game = game_window::game_is_foreground();
                if !in_game && !measuring {
                    continue;
                }
                if clipboard.is_none() {
                    clipboard = arboard::Clipboard::new().ok();
                }
                let Some(text) = clipboard.as_mut().and_then(|c| c.get_text().ok()) else {
                    continue;
                };
                if measuring && measures::looks_like_pob_code(&text) {
                    measures::record_pob_code(&app, &text);
                    continue;
                }
                if !in_game || !item_text::looks_like_item(&text) {
                    continue;
                }
                crate::chrono::copie_reperee();
                // Contrat : `augur://item-copied` porte l'objet déjà parsé.
                let parsed = item_text::parse(&text);
                // Les sessions de mesures servent le moteur de PoE 2.
                let measuring = measuring && crate::game::active() == crate::game::Game::Poe2;
                if measuring {
                    let result = parsed.clone().map_err(|e| e.message.clone());
                    measures::record_item(&app, &text, &result);
                }
                // Copie lancée par la touche de cote (Ctrl+D) : cote seule, sans Copilot ni Forge.
                let quick = app.state::<crate::quick_price::PendingPriceCheck>().take();
                let item = match parsed {
                    Ok(item) => item,
                    Err(err) => {
                        log::warn!("objet copié illisible : {}", err.message);
                        // L'overlay affiche l'état « objet non reconnu » avec la raison.
                        let _ = app.emit_to(overlay::LABEL, EVENT_ITEM_UNRECOGNIZED, err);
                        let handle = app.clone();
                        let _ = app.run_on_main_thread(move || overlay::show_near_cursor(&handle));
                        continue;
                    }
                };
                let state = app.state::<AppState>();
                if quick
                    && state.last_text().as_deref() == Some(text.as_str())
                    && app.state::<overlay::OverlayCtl>().is_visible()
                {
                    // Même objet que celui affiché : cote avec les mods choisis, sans tout recharger.
                    let _ = app.emit_to(overlay::LABEL, crate::shortcuts::EVENT_PRICE_CHECK, ());
                    continue;
                }
                state.set_last_text(text);
                if quick {
                    let _ = app.emit_to("main", events::ITEM_COPIED, item.clone());
                    let _ = app.emit_to(
                        overlay::LABEL,
                        crate::quick_price::EVENT_ITEM_PRICE_CHECK,
                        item,
                    );
                    let handle = app.clone();
                    let _ = app.run_on_main_thread(move || overlay::show_near_cursor(&handle));
                    continue;
                }
                // La fenêtre principale garde le dernier objet analysé (page Copilot).
                let _ = app.emit_to("main", events::ITEM_COPIED, item.clone());
                let _ = app.emit_to(overlay::LABEL, events::ITEM_COPIED, item);
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || overlay::show_near_cursor(&handle));
            }
        });
    if let Err(err) = spawned {
        log::error!("impossible de surveiller le presse-papier : {err}");
    }
}
