//! Application Windows Augur : coquille Tauri 2 de l'overlay en jeu
//! (Upgrade Copilot) et de la fenêtre principale.
//!
//! Sources d'entrée, toutes tolérées par GGG : presse-papier (Ctrl+C fait
//! par le joueur), raccourcis globaux (une action par pression, aucune
//! touche envoyée au jeu), fichier `Client.txt`, titre de la fenêtre au
//! premier plan. Aucune lecture mémoire, aucune modification des fichiers
//! du jeu, jamais de `POESESSID`.

use std::sync::Mutex;

use tauri::{AppHandle, Manager, WindowEvent};

#[cfg(test)]
mod acl_tests;
mod autostart;
mod bug_report;
mod calculator;
mod character;
mod chat_commands;
mod chrono;
mod client_log;
mod clipboard;
mod commands;
pub mod contracts;
mod diag_log;
mod evaluation;
mod forge;
mod forge_poe1;
mod forge_prices;
mod game;
mod game_window;
mod gap;
pub mod item_text;
mod ledger;
mod ledger_banner;
pub mod ledger_store;
mod log_locator;
pub mod measures;
mod overlay;
pub mod placement;
mod poe1_calc;
mod poe1_items;
mod poe2_calc;
mod poe2_exchange;
mod poe2_price;
mod quick_price;
mod secret;
mod settings;
mod shortcuts;
mod time;
mod trade_price;
mod tray;
mod updates;
mod upgrade_search;

pub const MAIN_WINDOW: &str = "main";

/// État partagé de l'application.
#[derive(Default)]
pub struct AppState {
    last_text: Mutex<Option<String>>,
}

impl AppState {
    pub fn set_last_text(&self, text: String) {
        *self.last_text.lock().unwrap_or_else(|e| e.into_inner()) = Some(text);
    }

    pub fn last_text(&self) -> Option<String> {
        self.last_text
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
}

pub fn show_main_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window(MAIN_WINDOW) {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
    }
}

/// Crée les fenêtres déclarées dans tauri.conf.json (toutes en `"create": false`).
/// `principale_cachee` : démarrage automatique, seule l'icône de notification apparaît.
fn creer_fenetres(app: &AppHandle, principale_cachee: bool) -> tauri::Result<()> {
    for config in &app.config().app.windows {
        let mut builder = tauri::WebviewWindowBuilder::from_config(app, config)?;
        let cachee = principale_cachee && config.label == MAIN_WINDOW;
        if cachee {
            builder = builder.visible(false);
        }
        let win = builder.build()?;
        if cachee {
            // Au cas où WebView2 la montrerait à la fin de son chargement.
            let _ = win.hide();
        }
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    chrono::debut_processus();
    diag_log::init();
    tauri::Builder::default()
        // En premier : une seconde instance réveille la première au lieu de démarrer.
        // Un second lancement par Windows (démarrage automatique) ne montre rien.
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if !autostart::lance_par_windows(&args) {
                show_main_window(app)
            }
        }))
        .plugin(shortcuts::plugin())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(AppState::default())
        .manage(overlay::OverlayCtl::default())
        .manage(calculator::CalculatorCtl::default())
        .manage(shortcuts::PriceKey::default())
        .manage(chat_commands::ChatKeys::default())
        .manage(quick_price::PendingPriceCheck::default())
        .manage(ledger_banner::BannerCtl::default())
        .manage(updates::PendingUpdate::default())
        .manage(client_log::ClientLogState::default())
        .manage(client_log::XpState::default())
        .manage(measures::MeasureState::default())
        .manage(poe1_items::Poe1Ninja::default())
        .manage(poe2_price::Poe2Ninja::default())
        .manage(poe2_exchange::Poe2Exchange::default())
        .manage(trade_price::TradeBudget::default())
        .manage(poe1_calc::Poe1Calc::default())
        .manage(poe2_calc::Poe2Calc::default())
        .invoke_handler(tauri::generate_handler![
            commands::parse_clipboard_item,
            commands::get_overlay_state,
            commands::hide_overlay,
            commands::fit_overlay,
            commands::set_overlay_display,
            commands::set_overlay_pinned,
            commands::toggle_calculator,
            commands::hide_calculator,
            commands::fit_calculator,
            commands::set_calculator_keyboard,
            commands::get_calculator_rates,
            commands::set_ledger_banner,
            commands::set_autostart,
            commands::get_language,
            commands::set_language,
            commands::open_main_window,
            commands::check_for_update,
            commands::install_update,
            commands::get_settings,
            commands::set_game,
            commands::get_poe1_item_info,
            commands::evaluate_poe1_item,
            commands::open_poe1_upgrade_search,
            commands::open_poe1_trade_search,
            commands::get_leagues,
            commands::set_league,
            commands::set_price_check,
            commands::set_upgrade_budget,
            commands::open_upgrade_search,
            commands::set_shortcuts,
            commands::set_chat_commands,
            commands::set_waystone_check,
            commands::set_update_channel,
            commands::get_client_log_status,
            commands::get_xp_status,
            commands::set_xp_level,
            commands::set_client_log_path,
            commands::get_measure_status,
            commands::start_measure_session,
            commands::stop_measure_session,
            commands::add_measure_note,
            commands::copy_measure_export,
            commands::get_ledger_status,
            commands::start_ledger_session,
            commands::stop_ledger_session,
            commands::set_ledger_strategy,
            commands::list_ledger_sessions,
            commands::get_ledger_session,
            commands::delete_ledger_session,
            commands::get_character,
            commands::evaluate_item,
            commands::estimate_price,
            commands::trade_price_check,
            commands::get_item_editable,
            commands::get_possible_uniques,
            commands::identify_unique,
            commands::open_trade_listings,
            commands::copy_whisper,
            commands::import_pob_code,
            commands::set_main_skill,
            commands::clear_character,
            commands::get_target,
            commands::import_target_code,
            commands::clear_target,
            commands::get_gap,
            commands::get_gap_levers,
            commands::propose_craft,
            commands::propose_craft_copied,
            commands::follow_proposed_craft,
            commands::generate_craft,
            commands::open_base_trade,
            commands::plan_build_craft,
            commands::get_build_craft_progress,
            commands::cancel_build_craft,
            commands::split_gear_budget,
            commands::split_gear_budget_poe1,
            commands::open_slot_upgrade_search_poe1,
            commands::generate_craft_poe1,
            commands::plan_build_craft_poe1,
            commands::open_base_trade_poe1,
            commands::get_craft_slots,
            commands::open_slot_upgrade_search,
            commands::rank_reforge_mods,
            commands::get_target_progress,
            commands::open_target_search,
            commands::set_upgrade_search_target,
            commands::get_forge_prices,
            commands::set_forge_prices,
            commands::reset_forge_prices,
            commands::refresh_forge_prices,
            commands::get_forge_bases,
            commands::get_forge_poe1_bases,
            commands::get_forge_poe1_affixes,
            commands::plan_forge_poe1,
            commands::get_forge_poe1_advice,
            commands::get_forge_poe1_history,
            commands::delete_forge_poe1_history_entry,
            commands::follow_forge_poe1_entry,
            commands::open_forge_poe1_buy_search,
            commands::analyze_forge_poe1_item,
            commands::get_forge_poe1_prices,
            commands::propose_craft_poe1,
            commands::propose_craft_copied_poe1,
            commands::follow_proposed_craft_poe1,
            commands::get_forge_affixes,
            commands::analyze_forge_item,
            commands::open_forge_buy_search,
            commands::get_forge_catalogue,
            commands::plan_forge_craft,
            commands::get_forge_advice,
            commands::get_forge_tracking,
            commands::stop_forge_tracking,
            commands::get_forge_history,
            commands::delete_forge_history_entry,
            commands::get_diagnostic,
            commands::copy_diagnostic,
            commands::open_bug_report,
            commands::open_idea,
            commands::overlay_ready,
        ])
        .setup(|app| {
            let handle = app.handle();
            if let Ok(dir) = handle.path().app_log_dir() {
                diag_log::attach_file(&dir);
            }
            log::info!("démarrage d'Augur v{}", handle.package_info().version);
            app.manage(settings::SettingsStore::load(handle));
            // Avant le Ledger et le suivi de Client.txt, qui dépendent du jeu actif.
            let reglages = handle.state::<settings::SettingsStore>().get();
            game::set_active(reglages.game);
            app.manage(character::CharacterState::load(handle));
            let lancement = autostart::lancement(
                reglages.autostart,
                autostart::lance_par_windows(std::env::args()),
            );
            autostart::synchroniser(reglages.autostart);
            // Path of Building met quelques secondes à démarrer : prêt avant le premier Ctrl+C.
            // En veille (démarrage « au lancement du jeu ») : seulement quand le jeu s'ouvre.
            let prechauffer = |h: &AppHandle| match game::active() {
                game::Game::Poe1 => poe1_calc::prechauffer(h),
                game::Game::Poe2 => poe2_calc::prechauffer(h),
            };
            if lancement.veille {
                log::info!("démarrage automatique : Augur en veille jusqu'au lancement du jeu");
                autostart::attendre_le_jeu(handle.clone(), prechauffer);
            } else {
                prechauffer(handle);
            }
            if lancement.fenetre_cachee {
                log::info!("démarrage automatique : fenêtre principale réduite dans la zone de notification");
            }
            app.manage(ledger::LedgerState::open(handle));
            app.manage(forge_prices::ForgePrices::load(handle));
            app.manage(forge::ForgePlanner::load(handle));
            app.manage(forge_poe1::ForgePoe1State::load(handle));
            // Fenêtres créées ici, une fois tout l'état géré : une page qui
            // appelle une commande dès son chargement ne doit jamais tomber sur
            // un état absent (`state() called before manage()`, crash de la
            // v0.1.36). D'où `"create": false` dans tauri.conf.json.
            creer_fenetres(handle, lancement.fenetre_cachee)?;
            // plan suivi avant la fermeture : recalculé en arrière-plan, aux prix du moment
            let h = handle.clone();
            tauri::async_runtime::spawn(async move {
                let prix = h.state::<forge_prices::ForgePrices>().get();
                h.state::<forge::ForgePlanner>().restaurer(&h, prix).await;
            });
            overlay::prepare(handle)?;
            ledger_banner::prepare(handle)?;
            calculator::prepare(handle)?;
            tray::create(handle)?;
            clipboard::spawn_watcher(handle.clone());
            shortcuts::spawn_price_key_guard(handle.clone());
            client_log::spawn(handle.clone());
            // Coffres PoE 1 retirés (13/12/2026) : la session POESESSID
            // enregistrée par une version précédente est effacée de Windows.
            secret::effacer();
            updates::spawn_periodic_check(handle.clone());
            chrono::noter(chrono::DEMARRAGE, chrono::debut_processus().elapsed());
            Ok(())
        })
        .on_window_event(|window, event| {
            // Fermer la fenêtre principale la cache : l'overlay continue de tourner.
            if window.label() == MAIN_WINDOW
                && let WindowEvent::CloseRequested { api, .. } = event
            {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .run(tauri::generate_context!())
        .expect("erreur au lancement d'Augur");
}
