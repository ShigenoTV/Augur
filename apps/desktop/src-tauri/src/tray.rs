//! Icône de la zone de notification : ouvrir Augur, session de mesures,
//! mises à jour, quitter.

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Wry};

use crate::settings::{Language, SettingsStore};

/// Libellés du menu, dans la langue de l'interface.
struct Labels {
    open: &'static str,
    measure_start: &'static str,
    measure_stop: &'static str,
    measuring: &'static str,
    update: &'static str,
    quit: &'static str,
}

fn labels(language: Language) -> Labels {
    match language {
        Language::Fr => Labels {
            open: "Ouvrir Augur",
            measure_start: "Démarrer une session de mesures",
            measure_stop: "Arrêter et exporter les mesures",
            measuring: "Augur · mesures en cours",
            update: "Rechercher des mises à jour",
            quit: "Quitter",
        },
        Language::En => Labels {
            open: "Open Augur",
            measure_start: "Start a measuring session",
            measure_stop: "Stop and export measurements",
            measuring: "Augur · measuring",
            update: "Check for updates",
            quit: "Quit",
        },
    }
}

fn current_language(app: &AppHandle) -> Language {
    app.try_state::<SettingsStore>()
        .map(|s| s.get().language)
        .unwrap_or_default()
}

/// Entrées du menu dont le libellé suit la langue ou l'état des mesures.
struct TrayItems {
    open: MenuItem<Wry>,
    measure: MenuItem<Wry>,
    update: MenuItem<Wry>,
    quit: MenuItem<Wry>,
    measuring: std::sync::atomic::AtomicBool,
}

fn refresh(app: &AppHandle, language: Language) {
    let l = labels(language);
    let Some(items) = app.try_state::<TrayItems>() else {
        return;
    };
    let active = items.measuring.load(std::sync::atomic::Ordering::Relaxed);
    let _ = items.open.set_text(l.open);
    let _ = items.measure.set_text(if active {
        l.measure_stop
    } else {
        l.measure_start
    });
    let _ = items.update.set_text(l.update);
    let _ = items.quit.set_text(l.quit);
    if let Some(tray) = app.tray_by_id("augur") {
        let _ = tray.set_tooltip(Some(if active { l.measuring } else { "Augur" }));
    }
}

pub fn set_measure_active(app: &AppHandle, active: bool) {
    if let Some(items) = app.try_state::<TrayItems>() {
        items
            .measuring
            .store(active, std::sync::atomic::Ordering::Relaxed);
    }
    refresh(app, current_language(app));
}

/// Langue changée dans Réglages : le menu suit tout de suite.
pub fn set_language(app: &AppHandle, language: Language) {
    refresh(app, language);
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let l = labels(current_language(app));
    let open = MenuItem::with_id(app, "open", l.open, true, None::<&str>)?;
    let measure = MenuItem::with_id(app, "measure", l.measure_start, true, None::<&str>)?;
    let update = MenuItem::with_id(app, "update", l.update, true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", l.quit, true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &measure, &update, &quit])?;
    app.manage(TrayItems {
        open,
        measure,
        update,
        quit,
        measuring: std::sync::atomic::AtomicBool::new(false),
    });

    let mut builder = TrayIconBuilder::with_id("augur")
        .tooltip("Augur")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => crate::show_main_window(app),
            "measure" => crate::measures::toggle(app),
            "update" => {
                // La fenêtre principale affiche le résultat (bandeau ou « à jour »).
                crate::show_main_window(app);
                let _ = app.emit_to(
                    crate::MAIN_WINDOW,
                    crate::updates::EVENT_CHECK_REQUESTED,
                    (),
                );
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                crate::show_main_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}
