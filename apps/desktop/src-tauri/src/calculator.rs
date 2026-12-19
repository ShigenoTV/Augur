//! Calculatrice en jeu : une fenêtre d'overlay à elle (demande de Max du 19/12/2026).
//!
//! Elle s'ouvre et se ferme par son raccourci (Réglages, Alt+C par défaut) ou par le bouton de
//! l'overlay, reste ouverte tant que le joueur ne la ferme pas, et garde la place où il l'a
//! glissée. Comme l'overlay, elle ne prend pas le focus au jeu : les touches à l'écran se
//! cliquent sans quitter le jeu. Pour taper au clavier, le joueur clique sur l'affichage :
//! la fenêtre prend alors le focus, et le rend au jeu dès qu'il clique ailleurs, appuie sur
//! Échap ou ferme la calculatrice.
//!
//! Le raccourci est une seule action par appui (ouvrir ou fermer), et n'est pris qu'avec le
//! jeu au premier plan ou la calculatrice ouverte.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};

use crate::contracts::AppError;
use crate::game::Game;
use crate::overlay::native;
use crate::placement::{self, Rect};
use crate::settings::SettingsStore;

pub const LABEL: &str = "calculator";
/// Calculatrice affichée (`true`) ou masquée (`false`).
pub const EVENT_VISIBLE: &str = "augur://calculator-visible";
/// Saisie au clavier active (`true`) ou rendue au jeu (`false`).
pub const EVENT_KEYBOARD: &str = "augur://calculator-keyboard";

#[derive(Default)]
pub struct CalculatorCtl {
    visible: AtomicBool,
    keyboard: AtomicBool,
    /// Fenêtre au premier plan avant la saisie au clavier (le jeu), rendue ensuite.
    before: Mutex<Option<isize>>,
    /// Raccourci actuellement pris.
    key: Mutex<Option<Shortcut>>,
    key_warned: AtomicBool,
}

impl CalculatorCtl {
    pub fn is_visible(&self) -> bool {
        self.visible.load(Ordering::Acquire)
    }
}

fn window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(LABEL)
}

/// Réglages natifs de la fenêtre, une fois au démarrage.
pub fn prepare(app: &AppHandle) -> tauri::Result<()> {
    if let Some(win) = window(app) {
        win.set_ignore_cursor_events(false)?;
        native::make_non_activating(&win);
    }
    Ok(())
}

fn monitor_rect(m: &tauri::Monitor) -> Rect {
    Rect {
        x: m.position().x as f64,
        y: m.position().y as f64,
        width: m.size().width as f64,
        height: m.size().height as f64,
    }
}

/// Ouvre la calculatrice si elle est fermée, la ferme sinon.
pub fn toggle(app: &AppHandle) {
    if app.state::<CalculatorCtl>().is_visible() {
        hide(app);
    } else {
        show(app);
    }
}

/// Affiche la calculatrice à sa dernière place (ramenée dans son écran), sinon près du curseur.
pub fn show(app: &AppHandle) {
    let Some(win) = window(app) else { return };
    let ctl = app.state::<CalculatorCtl>();
    let size = win
        .outer_size()
        .map(|s| (s.width as f64, s.height as f64))
        .unwrap_or((260.0, 400.0));
    let saved = app
        .try_state::<SettingsStore>()
        .and_then(|s| s.get().overlay.calculator_position)
        .and_then(|(x, y)| {
            let m = win.monitor_from_point(x as f64, y as f64).ok().flatten()?;
            Some(placement::keep_inside(
                (x as f64, y as f64),
                size,
                monitor_rect(&m),
            ))
        });
    let pos = saved.or_else(|| {
        let cursor = app.cursor_position().ok()?;
        let m = win
            .monitor_from_point(cursor.x, cursor.y)
            .ok()
            .flatten()
            .or_else(|| win.current_monitor().ok().flatten())?;
        Some(placement::place_panel(
            (cursor.x, cursor.y),
            size,
            monitor_rect(&m),
        ))
    });
    native::show_without_focus(&win, pos.map(|(x, y)| (x.round() as i32, y.round() as i32)));
    if !ctl.visible.swap(true, Ordering::AcqRel) {
        let _ = app.emit_to(LABEL, EVENT_VISIBLE, true);
    }
    sync_key(app);
}

/// Ferme la calculatrice : sa place est retenue, le clavier rendu au jeu.
pub fn hide(app: &AppHandle) {
    let ctl = app.state::<CalculatorCtl>();
    set_keyboard(app, false);
    let was_visible = ctl.visible.swap(false, Ordering::AcqRel);
    if let Some(win) = window(app) {
        if was_visible
            && let Ok(p) = win.outer_position()
            && p.x > -16000
            && p.y > -16000
        {
            save_position(app, (p.x, p.y));
        }
        native::hide_quiet(&win);
    }
    if was_visible {
        let _ = app.emit_to(LABEL, EVENT_VISIBLE, false);
    }
    sync_key(app);
}

fn save_position(app: &AppHandle, pos: (i32, i32)) {
    let Some(store) = app.try_state::<SettingsStore>() else {
        return;
    };
    if store.get().overlay.calculator_position == Some(pos) {
        return;
    }
    if let Err(err) = store.update(app, |s| s.overlay.calculator_position = Some(pos)) {
        log::warn!("place de la calculatrice non enregistrée : {err}");
    }
}

/// Saisie au clavier : la fenêtre prend le focus (clic du joueur sur l'affichage), ou le rend
/// à la fenêtre d'avant (le jeu). Renvoie l'état obtenu.
pub fn set_keyboard(app: &AppHandle, on: bool) -> bool {
    let ctl = app.state::<CalculatorCtl>();
    let Some(win) = window(app) else { return false };
    let on = on && ctl.is_visible();
    if ctl.keyboard.swap(on, Ordering::AcqRel) == on {
        return on;
    }
    let mut before = ctl.before.lock().unwrap_or_else(|e| e.into_inner());
    if on {
        *before = native::take_focus(&win);
    } else {
        native::give_focus_back(&win, before.take());
    }
    drop(before);
    let _ = app.emit_to(LABEL, EVENT_KEYBOARD, on);
    on
}

/// Ajuste la fenêtre à la calculatrice rendue (pixels CSS), comme l'overlay.
pub fn fit(app: &AppHandle, width: f64, height: f64) {
    let Some(win) = window(app) else { return };
    let scale = win.scale_factor().unwrap_or(1.0);
    let screen = win
        .current_monitor()
        .ok()
        .flatten()
        .map(|m| monitor_rect(&m));
    let fitted = placement::fit_size((width, height), scale, screen.map(|s| s.height));
    let _ = win.set_size(tauri::PhysicalSize::new(fitted.width, fitted.height));
}

/// Raccourci de la calculatrice choisi dans Réglages (vide : aucun).
fn wanted_key(app: &AppHandle) -> Option<Shortcut> {
    let texte = app.state::<SettingsStore>().get().shortcuts.calculator;
    let texte = texte.trim();
    if texte.is_empty() {
        return None;
    }
    crate::shortcuts::parse(texte)
        .ok()
        // Touche déjà prise par une commande de chat (réglages d'avant) : la commande gagne.
        .filter(|s| !crate::chat_commands::uses_key(app, s.id))
}

/// Prend le raccourci quand le jeu est au premier plan ou la calculatrice ouverte, et le rend
/// sinon (la touche reste libre dans les autres applis).
pub fn sync_key(app: &AppHandle) {
    let ctl = app.state::<CalculatorCtl>();
    let wanted = (ctl.is_visible() || crate::game_window::game_is_foreground())
        .then(|| wanted_key(app))
        .flatten();
    let mut held = ctl.key.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(s) = *held
        && wanted.is_none_or(|w| w.id != s.id)
    {
        let _ = app.global_shortcut().unregister(s);
        *held = None;
    }
    if let (Some(w), None) = (wanted, *held) {
        match app.global_shortcut().register(w) {
            Ok(()) => {
                *held = Some(w);
                ctl.key_warned.store(false, Ordering::Relaxed);
            }
            Err(err) => {
                if !ctl.key_warned.swap(true, Ordering::Relaxed) {
                    log::warn!("raccourci de la calculatrice {w:?} indisponible : {err}");
                }
            }
        }
    }
}

/// Raccourci pressé : vrai s'il est celui de la calculatrice (ouverte ou fermée, une fois).
pub fn handle(app: &AppHandle, id: u32) -> bool {
    let held = *app
        .state::<CalculatorCtl>()
        .key
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if held.is_none_or(|s| s.id != id) {
        return false;
    }
    toggle(app);
    true
}

/// Cours d'une devise, dans l'unité de base de la réponse.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalculatorRate {
    pub id: String,
    pub name: String,
    pub value: f64,
}

/// Cours des devises de la ligue des Réglages, pour la calculatrice.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalculatorRates {
    pub game: Game,
    pub league: String,
    /// Unité des valeurs : « exalted » (PoE 2) ou « chaos » (PoE 1).
    pub base: String,
    pub rates: Vec<CalculatorRate>,
}

/// PoE 2 : échange de devises officiel (poe.ninja en secours) ; PoE 1 : poe.ninja.
/// `refresh` (bouton « actualiser ») : la page poe.ninja gardée en mémoire est retéléchargée ;
/// l'échange officiel prend de lui-même la dernière heure publiée.
pub async fn rates(app: &AppHandle, refresh: bool) -> Result<CalculatorRates, AppError> {
    let settings = app.state::<SettingsStore>().get();
    let game = settings.game;
    let league = settings.league_for(game).to_string();
    let devises = poe2_core::poe1::ninja::Page::Echange("Currency");
    if refresh {
        match game {
            Game::Poe2 => app
                .state::<crate::poe2_price::Poe2Ninja>()
                .oublier(&league, "Currency"),
            Game::Poe1 => app
                .state::<crate::poe1_items::Poe1Ninja>()
                .oublier(&league, devises),
        }
    }
    let (page, base) = match game {
        Game::Poe2 => (crate::poe2_price::page_devises(app).await?, "exalted"),
        Game::Poe1 => {
            let client = crate::forge_prices::client(&app.package_info().version.to_string())?;
            let page = app
                .state::<crate::poe1_items::Poe1Ninja>()
                .page(&client, &league, devises)
                .await?;
            (page, "chaos")
        }
    };
    let rates = poe2_core::calculatrice::cours_en(&page, base)
        .into_iter()
        .map(|c| CalculatorRate {
            id: c.id,
            name: c.nom,
            value: c.valeur,
        })
        .collect::<Vec<_>>();
    if rates.is_empty() {
        return Err(crate::contracts::app_error(
            crate::contracts::ErrorCode::Unsupported,
            format!("Pas de cours des devises en {league} pour l'instant."),
        ));
    }
    Ok(CalculatorRates {
        game,
        league,
        base: base.into(),
        rates,
    })
}
