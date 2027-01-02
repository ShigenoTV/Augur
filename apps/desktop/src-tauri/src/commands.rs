//! Commandes Tauri exposées à l'interface. Chaque commande est soumise aux
//! permissions déclarées dans `build.rs` et `capabilities/`.

use tauri::{AppHandle, Emitter, Manager, State};

use crate::contracts::{AppError, CONTRACT_VERSION, OverlayState, ParsedItem, app_error};
use crate::{AppState, game_window, item_text, overlay};

#[tauri::command]
pub fn parse_clipboard_item(text: String) -> Result<ParsedItem, AppError> {
    item_text::parse(&text)
}

#[tauri::command]
pub fn get_overlay_state(
    app: AppHandle,
    state: State<'_, AppState>,
    character: State<'_, crate::character::CharacterState>,
) -> OverlayState {
    let last_item = state.last_text().and_then(|t| item_text::parse(&t).ok());
    OverlayState {
        contract_version: CONTRACT_VERSION,
        app_version: app.package_info().version.to_string(),
        game_focused: game_window::game_is_foreground(),
        character: character.summary(),
        last_item,
        // Version du jeu des données embarquées (RePoE), vide si elles ne se chargent pas.
        data_patch: poe2_core::forge::atelier::donnees()
            .ok()
            .map(|d| d.repoe_version.clone())
            .filter(|v| !v.is_empty()),
        data_patch_poe1: poe2_core::poe1::forge::donnees()
            .ok()
            .map(|d| d.repoe_version.clone())
            .filter(|v| !v.is_empty()),
    }
}

#[tauri::command]
pub fn hide_overlay(app: AppHandle) {
    overlay::hide(&app);
}

#[tauri::command]
pub fn fit_overlay(app: AppHandle, width: f64, height: f64) -> bool {
    overlay::fit(&app, width, height)
}

/// Ouvre ou ferme la calculatrice (bouton de l'overlay).
#[tauri::command]
pub fn toggle_calculator(app: AppHandle) {
    crate::calculator::toggle(&app);
}

#[tauri::command]
pub fn hide_calculator(app: AppHandle) {
    crate::calculator::hide(&app);
}

#[tauri::command]
pub fn fit_calculator(app: AppHandle, width: f64, height: f64) {
    crate::calculator::fit(&app, width, height);
}

/// Saisie au clavier dans la calculatrice (`true`) ou focus rendu au jeu (`false`).
#[tauri::command]
pub fn set_calculator_keyboard(app: AppHandle, on: bool) -> bool {
    crate::calculator::set_keyboard(&app, on)
}

/// Cours des devises de la ligue des Réglages, pour la calculatrice.
#[tauri::command]
pub async fn get_calculator_rates(
    app: AppHandle,
    refresh: Option<bool>,
) -> Result<crate::calculator::CalculatorRates, AppError> {
    crate::calculator::rates(&app, refresh.unwrap_or(false)).await
}

/// Version compacte et taille de l'overlay (Réglages).
#[tauri::command]
pub fn set_overlay_display(
    app: AppHandle,
    store: State<'_, crate::settings::SettingsStore>,
    compact: bool,
    scale: u16,
) -> Result<crate::settings::Settings, AppError> {
    let scale = scale.clamp(
        crate::settings::OVERLAY_SCALE_MIN,
        crate::settings::OVERLAY_SCALE_MAX,
    );
    let settings = store
        .update(&app, |s| {
            s.overlay.compact = compact;
            s.overlay.scale = scale;
        })
        .map_err(|e| {
            app_error(
                crate::contracts::ErrorCode::Internal,
                format!("Réglage non enregistré ({e})."),
            )
        })?;
    overlay::emit_settings(&app, &settings);
    Ok(settings)
}

/// Épingle ou libère l'overlay (Réglages ou bouton de l'overlay).
#[tauri::command]
pub fn set_overlay_pinned(
    app: AppHandle,
    pinned: bool,
) -> Result<crate::settings::Settings, AppError> {
    overlay::set_pinned(&app, pinned).map_err(|e| {
        app_error(
            crate::contracts::ErrorCode::Internal,
            format!("Réglage non enregistré ({e})."),
        )
    })
}

/// Active ou coupe le bandeau Atlas Ledger en jeu (Réglages).
#[tauri::command]
pub fn set_ledger_banner(
    app: AppHandle,
    enabled: bool,
) -> Result<crate::settings::Settings, AppError> {
    crate::ledger_banner::set_enabled(&app, enabled).map_err(|e| {
        app_error(
            crate::contracts::ErrorCode::Internal,
            format!("Réglage non enregistré ({e})."),
        )
    })
}

/// Démarrage automatique (Réglages) : la clé `Run` de Windows est écrite ou
/// effacée d'abord, le réglage n'est enregistré que si Windows l'a accepté.
#[tauri::command]
pub fn set_autostart(
    app: AppHandle,
    store: State<'_, crate::settings::SettingsStore>,
    mode: crate::autostart::AutoStart,
) -> Result<crate::settings::Settings, AppError> {
    crate::autostart::appliquer(mode).map_err(|e| {
        app_error(
            crate::contracts::ErrorCode::Internal,
            format!("Windows a refusé le démarrage automatique ({e})."),
        )
    })?;
    log::info!("démarrage automatique : {mode:?}");
    store.update(&app, |s| s.autostart = mode).map_err(|e| {
        app_error(
            crate::contracts::ErrorCode::Internal,
            format!("Réglage non enregistré ({e})."),
        )
    })
}

/// Langue de l'interface, lue par chaque fenêtre à son ouverture.
#[tauri::command]
pub fn get_language(store: State<'_, crate::settings::SettingsStore>) -> crate::settings::Language {
    store.get().language
}

/// Change la langue de l'interface (Réglages) : toutes les fenêtres et le
/// menu de l'icône de notification suivent tout de suite.
#[tauri::command]
pub fn set_language(
    app: AppHandle,
    store: State<'_, crate::settings::SettingsStore>,
    language: crate::settings::Language,
) -> Result<crate::settings::Settings, AppError> {
    let settings = store.update(&app, |s| s.language = language).map_err(|e| {
        app_error(
            crate::contracts::ErrorCode::Internal,
            format!("Réglage non enregistré ({e})."),
        )
    })?;
    let _ = app.emit(crate::settings::EVENT_LANGUAGE, language);
    crate::tray::set_language(&app, language);
    Ok(settings)
}

#[tauri::command]
pub fn open_main_window(app: AppHandle) {
    crate::show_main_window(&app);
}

#[tauri::command]
pub async fn check_for_update(
    app: AppHandle,
) -> Result<Option<crate::updates::UpdateInfo>, AppError> {
    crate::updates::check(&app).await
}

#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), AppError> {
    crate::updates::install(&app).await
}

#[tauri::command]
pub fn get_settings(store: State<'_, crate::settings::SettingsStore>) -> crate::settings::Settings {
    store.get()
}

#[tauri::command]
pub fn set_update_channel(
    app: AppHandle,
    store: State<'_, crate::settings::SettingsStore>,
    beta: bool,
) -> Result<crate::settings::Settings, AppError> {
    store.update(&app, |s| s.beta_channel = beta).map_err(|e| {
        app_error(
            crate::contracts::ErrorCode::Internal,
            format!("Réglage non enregistré ({e})."),
        )
    })
}

/// Ligues proposées par poe.ninja, pour la liste de Réglages.
#[tauri::command]
pub async fn get_leagues(app: AppHandle) -> Result<Vec<String>, AppError> {
    crate::forge_prices::leagues(
        &app.package_info().version.to_string(),
        crate::game::active(),
    )
    .await
}

/// Change le jeu actif (sélecteur « POE 1 / POE 2 »). Refusé pendant une
/// session Atlas Ledger. Le suivi de `Client.txt` passe de lui-même au
/// journal du nouveau jeu.
#[tauri::command]
pub fn set_game(
    app: AppHandle,
    store: State<'_, crate::settings::SettingsStore>,
    ledger: State<'_, crate::ledger::LedgerState>,
    game: crate::game::Game,
) -> Result<crate::settings::Settings, AppError> {
    if store.get().game == game && crate::game::active() == game {
        return Ok(store.get());
    }
    ledger
        .switch_game(&app, game)
        .map_err(|m| app_error(crate::contracts::ErrorCode::Internal, m))?;
    let settings = store.update(&app, |s| s.game = game).map_err(|e| {
        app_error(
            crate::contracts::ErrorCode::Internal,
            format!("Réglage non enregistré ({e})."),
        )
    })?;
    crate::game::set_active(game);
    log::info!("jeu actif : {}", game.label());
    match game {
        crate::game::Game::Poe1 => crate::poe1_calc::prechauffer(&app),
        crate::game::Game::Poe2 => crate::poe2_calc::prechauffer(&app),
    }
    let _ = app.emit(crate::game::EVENT_CHANGED, game);
    Ok(settings)
}

/// PoE 1 : objet copié en dernier et sa cote poe.ninja (overlay).
#[tauri::command]
pub async fn get_poe1_item_info(
    app: AppHandle,
) -> Result<crate::poe1_items::Poe1ItemInfo, AppError> {
    crate::poe1_items::info(&app).await
}

/// PoE 1 : ouvre la recherche de l'objet copié sur le site de trade (Alt+U).
/// PoE 1 : l'objet copié comparé à celui porté (Path of Building embarqué).
#[tauri::command]
pub async fn evaluate_poe1_item(
    app: AppHandle,
) -> Result<crate::poe1_calc::Poe1Evaluation, AppError> {
    tauri::async_runtime::spawn_blocking(move || crate::poe1_calc::evaluer(&app))
        .await
        .map_err(|e| {
            crate::contracts::app_error(crate::contracts::ErrorCode::Internal, e.to_string())
        })?
}

#[tauri::command]
pub fn open_poe1_trade_search(app: AppHandle) -> Result<String, AppError> {
    crate::poe1_items::open_trade(&app)
}

/// PoE 1, Alt+U : recherche de trade pondérée par Path of Building pour
/// l'emplacement de l'objet copié (sinon, la recherche de l'objet lui-même).
#[tauri::command]
pub async fn open_poe1_upgrade_search(
    app: AppHandle,
) -> Result<crate::upgrade_search::UpgradeSearch, AppError> {
    tauri::async_runtime::spawn_blocking(move || crate::poe1_calc::rechercher_upgrade(&app))
        .await
        .map_err(|e| {
            crate::contracts::app_error(crate::contracts::ErrorCode::Internal, e.to_string())
        })?
}

/// Ligue poe.ninja du jeu actif. `None` ou vide : ligue par défaut.
#[tauri::command]
pub fn set_league(
    app: AppHandle,
    store: State<'_, crate::settings::SettingsStore>,
    league: Option<String>,
) -> Result<crate::settings::Settings, AppError> {
    let league = league
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty());
    let game = crate::game::active();
    store
        .update(&app, |s| s.set_league_for(game, league))
        .map_err(|e| {
            app_error(
                crate::contracts::ErrorCode::Internal,
                format!("Réglage non enregistré ({e})."),
            )
        })
}

/// Réglages de la cote trade Alt+D (PoE 2) : ligue privée, nom de compte, marge des mods, devise.
#[tauri::command]
pub fn set_price_check(
    app: AppHandle,
    store: State<'_, crate::settings::SettingsStore>,
    price_check: crate::settings::PriceCheckSettings,
) -> Result<crate::settings::Settings, AppError> {
    let propre = |v: Option<String>| {
        v.map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty() && l.chars().count() <= 100)
    };
    let price_check = crate::settings::PriceCheckSettings {
        private_league: propre(price_check.private_league),
        account_name: propre(price_check.account_name),
        stat_margin: price_check
            .stat_margin
            .min(crate::settings::PRICE_CHECK_MARGIN_MAX),
        currency: price_check.currency,
        sellers: price_check.sellers,
    };
    store
        .update(&app, |s| s.price_check = price_check)
        .map_err(|e| {
            app_error(
                crate::contracts::ErrorCode::Internal,
                format!("Réglage non enregistré ({e})."),
            )
        })
}

/// Budget de la recherche d'upgrades du jeu actif. `None` ou 0 : sans limite.
/// PoE 2 : en exalts, chaos ou divines. PoE 1 : en chaos ou en divines (`currency`).
#[tauri::command]
pub fn set_upgrade_budget(
    app: AppHandle,
    store: State<'_, crate::settings::SettingsStore>,
    budget: Option<u32>,
    currency: Option<String>,
) -> Result<crate::settings::Settings, AppError> {
    let budget = budget.filter(|b| *b > 0);
    let devise = currency.filter(|c| c == "chaos" || c == "divine");
    store
        .update(&app, |s| match crate::game::active() {
            crate::game::Game::Poe2 => {
                s.upgrade_budget = budget;
                // L'exalt est la devise par défaut : rien à garder.
                s.upgrade_budget_currency = devise;
            }
            crate::game::Game::Poe1 => {
                s.poe1.upgrade_budget = budget;
                s.poe1.upgrade_budget_currency = devise;
            }
        })
        .map_err(|e| {
            app_error(
                crate::contracts::ErrorCode::Internal,
                format!("Réglage non enregistré ({e})."),
            )
        })
}

/// Recherche d'upgrades (Alt+U) : ouvre dans le navigateur une recherche de
/// trade pondérée pour l'emplacement de l'objet copié. Aucune requête n'est
/// envoyée par Augur.
#[tauri::command]
pub fn open_upgrade_search(
    character: State<'_, crate::character::CharacterState>,
    store: State<'_, crate::settings::SettingsStore>,
    item: ParsedItem,
) -> Result<crate::upgrade_search::UpgradeSearch, AppError> {
    let settings = store.get();
    let preparer = |b: Option<&poe2_core::pob::BuildPob>| {
        crate::upgrade_search::preparer(
            b,
            &item.item_class,
            settings.league(),
            settings.budget_recherche(),
        )
    };
    let recherche = character
        .with_build(|b| preparer(Some(b)))
        .unwrap_or_else(|| preparer(None))?;
    crate::upgrade_search::ouvrir(&recherche.url)?;
    Ok(recherche)
}

/// Raccourcis de l'overlay. Si l'overlay est affiché, les anciennes touches
/// sont libérées et les nouvelles prises tout de suite.
#[tauri::command]
pub fn set_shortcuts(
    app: AppHandle,
    store: State<'_, crate::settings::SettingsStore>,
    shortcuts: crate::settings::ShortcutSettings,
) -> Result<crate::settings::Settings, AppError> {
    let shortcuts = crate::settings::ShortcutSettings {
        close_overlay: shortcuts.close_overlay.trim().to_string(),
        upgrade_search: shortcuts.upgrade_search.trim().to_string(),
        price_check: shortcuts.price_check.trim().to_string(),
        calculator: shortcuts.calculator.trim().to_string(),
        version: crate::settings::SHORTCUTS_VERSION,
    };
    crate::shortcuts::validate(&shortcuts)
        .map_err(|m| app_error(crate::contracts::ErrorCode::Internal, m))?;
    // Une touche déjà prise par une commande de chat est refusée.
    crate::chat_commands::validate(&store.get().chat_commands, &shortcuts)
        .and_then(|()| {
            crate::chat_commands::validate_calculator(&store.get().chat_commands, &shortcuts)
        })
        .map_err(|m| app_error(crate::contracts::ErrorCode::Internal, m))?;
    let visible = app.state::<overlay::OverlayCtl>().is_visible();
    if visible {
        crate::shortcuts::unregister_overlay(&app);
    }
    let result = store.update(&app, |s| s.shortcuts = shortcuts);
    if visible {
        crate::shortcuts::register_overlay(&app);
    }
    result.map_err(|e| {
        app_error(
            crate::contracts::ErrorCode::Internal,
            format!("Réglage non enregistré ({e})."),
        )
    })
}

/// Commandes de chat sur une touche (Réglages). Les touches sont prises au jeu au
/// prochain passage du suivi (jeu au premier plan).
#[tauri::command]
pub fn set_chat_commands(
    app: AppHandle,
    store: State<'_, crate::settings::SettingsStore>,
    commands: Vec<crate::settings::ChatCommand>,
) -> Result<crate::settings::Settings, AppError> {
    let commands: Vec<_> = commands
        .into_iter()
        .map(|c| crate::settings::ChatCommand {
            text: c.text.trim().to_string(),
            hotkey: c.hotkey.trim().to_string(),
            send: c.send,
        })
        .collect();
    crate::chat_commands::validate(&commands, &store.get().shortcuts)
        .and_then(|()| crate::chat_commands::validate_calculator(&commands, &store.get().shortcuts))
        .map_err(|m| app_error(crate::contracts::ErrorCode::Internal, m))?;
    let settings = store
        .update(&app, |s| s.chat_commands = commands)
        .map_err(|e| {
            app_error(
                crate::contracts::ErrorCode::Internal,
                format!("Réglage non enregistré ({e})."),
            )
        })?;
    crate::chat_commands::sync(&app);
    Ok(settings)
}

/// Contrôle des Waystones (PoE 2) ou des cartes (PoE 1, `game` = poe1) :
/// profil actif et mods marqués.
#[tauri::command]
pub fn set_waystone_check(
    app: AppHandle,
    store: State<'_, crate::settings::SettingsStore>,
    waystones: crate::settings::WaystoneSettings,
    game: Option<crate::game::Game>,
) -> Result<crate::settings::Settings, AppError> {
    let waystones = waystones.borner();
    store
        .update(&app, |s| match game {
            Some(crate::game::Game::Poe1) => s.maps = waystones,
            _ => s.waystones = waystones,
        })
        .map_err(|e| {
            app_error(
                crate::contracts::ErrorCode::Internal,
                format!("Réglage non enregistré ({e})."),
            )
        })
}

/// Suivi d'XP : niveau du personnage et de la zone, multiplicateur.
#[tauri::command]
pub fn get_xp_status(
    state: State<'_, crate::client_log::XpState>,
) -> poe2_core::ledger::xp::SuiviXp {
    state.get()
}

/// Niveau du personnage réglé à la main (avant le premier « is now level » lu).
#[tauri::command]
pub fn set_xp_level(
    app: AppHandle,
    state: State<'_, crate::client_log::XpState>,
    level: u32,
) -> poe2_core::ledger::xp::SuiviXp {
    let level = level.clamp(1, 100);
    state.update(&app, |x, f| x.personnage(f, level));
    state.get()
}

#[tauri::command]
pub fn get_client_log_status(
    state: State<'_, crate::client_log::ClientLogState>,
) -> crate::client_log::ClientLogStatus {
    state.get()
}

/// Enregistre le chemin de `Client.txt` choisi par le joueur (fichier, dossier
/// `logs` ou dossier du jeu). `None` revient à la détection automatique.
#[tauri::command]
pub fn set_client_log_path(
    app: AppHandle,
    store: State<'_, crate::settings::SettingsStore>,
    path: Option<String>,
) -> Result<crate::settings::Settings, AppError> {
    let path = path.filter(|p| !p.trim().is_empty());
    if let Some(p) = &path {
        let file = crate::log_locator::normalize_user_path(p);
        if !file.is_file() {
            return Err(app_error(
                crate::contracts::ErrorCode::Internal,
                format!(
                    "Aucun fichier Client.txt à cet endroit\u{a0}: {}",
                    file.display()
                ),
            ));
        }
    }
    store
        .update(&app, |s| {
            s.set_client_log_path_for(crate::game::active(), path)
        })
        .map_err(|e| {
            app_error(
                crate::contracts::ErrorCode::Internal,
                format!("Réglage non enregistré ({e})."),
            )
        })
}

#[tauri::command]
pub fn get_measure_status(
    state: State<'_, crate::measures::MeasureState>,
) -> crate::measures::MeasureStatus {
    state.status()
}

#[tauri::command]
pub fn start_measure_session(app: AppHandle) -> crate::measures::MeasureStatus {
    crate::measures::start(&app)
}

/// Arrête la session et écrit `augur-mesures-<date>.json` et `.md`.
#[tauri::command]
pub fn stop_measure_session(app: AppHandle) -> Result<crate::measures::MeasureStatus, AppError> {
    crate::measures::stop(&app).map_err(|e| {
        app_error(
            crate::contracts::ErrorCode::Internal,
            format!("Export des mesures impossible ({e})."),
        )
    })
}

#[tauri::command]
pub fn add_measure_note(app: AppHandle, text: String) -> crate::measures::MeasureStatus {
    crate::measures::add_note(&app, &text);
    app.state::<crate::measures::MeasureState>().status()
}

/// Copie le JSON de la dernière session terminée dans le presse-papier, sur
/// demande explicite du joueur (bouton de la fenêtre principale).
#[tauri::command]
pub fn copy_measure_export(
    state: State<'_, crate::measures::MeasureState>,
) -> Result<(), AppError> {
    let Some(json) = state.finished_json() else {
        return Err(app_error(
            crate::contracts::ErrorCode::Internal,
            "Aucune session terminée à copier.",
        ));
    };
    arboard::Clipboard::new()
        .and_then(|mut c| c.set_text(json))
        .map_err(|e| {
            app_error(
                crate::contracts::ErrorCode::Internal,
                format!("Presse-papier indisponible ({e})."),
            )
        })
}

fn internal(message: String) -> AppError {
    app_error(crate::contracts::ErrorCode::Internal, message)
}

#[tauri::command]
pub fn get_ledger_status(
    state: State<'_, crate::ledger::LedgerState>,
) -> crate::ledger::LedgerStatus {
    state.status()
}

/// Démarre une session Atlas Ledger (sans effet si une session est en cours).
#[tauri::command]
pub fn start_ledger_session(app: AppHandle) -> crate::ledger::LedgerStatus {
    crate::ledger::start(&app)
}

/// Arrête la session et l'enregistre dans l'historique local.
#[tauri::command]
pub fn stop_ledger_session(app: AppHandle) -> Result<crate::ledger::LedgerStatus, AppError> {
    crate::ledger::stop(&app).map_err(internal)
}

/// Étiquette la session en cours (`id` nul) ou une session de l'historique.
#[tauri::command]
pub fn set_ledger_strategy(
    app: AppHandle,
    id: Option<i64>,
    strategy: crate::ledger_store::Strategy,
) -> Result<crate::ledger::LedgerStatus, AppError> {
    crate::ledger::set_strategy(&app, id, strategy).map_err(internal)
}

#[tauri::command]
pub fn list_ledger_sessions(
    app: AppHandle,
    limit: u32,
) -> Result<Vec<crate::ledger_store::SessionRow>, AppError> {
    crate::ledger::history(&app, limit).map_err(internal)
}

#[tauri::command]
pub fn get_ledger_session(
    app: AppHandle,
    id: i64,
) -> Result<crate::ledger_store::StoredSession, AppError> {
    crate::ledger::session(&app, id).map_err(internal)
}

#[tauri::command]
pub fn delete_ledger_session(app: AppHandle, id: i64) -> Result<(), AppError> {
    crate::ledger::delete(&app, id).map_err(internal)
}

#[tauri::command]
pub fn get_character(
    state: State<'_, crate::character::CharacterState>,
) -> Option<crate::character::CharacterInfo> {
    state.info()
}

/// Importe le personnage d'un code d'export Path of Building PoE 2 collé par
/// le joueur (rien n'est téléchargé : un lien pobb.in est refusé avec un message).
#[tauri::command]
pub fn import_pob_code(
    app: AppHandle,
    code: String,
) -> Result<crate::character::CharacterInfo, AppError> {
    let info = crate::character::import(&app, &code).map_err(internal)?;
    match crate::game::active() {
        crate::game::Game::Poe1 => crate::poe1_calc::prechauffer(&app),
        crate::game::Game::Poe2 => crate::poe2_calc::prechauffer(&app),
    }
    Ok(info)
}

/// Choisit la compétence dont l'overlay compare le DPS (PoE 2). Sans groupe :
/// retour au choix automatique (compétence principale du build).
#[tauri::command]
pub fn set_main_skill(
    app: AppHandle,
    group: Option<usize>,
    index: Option<usize>,
) -> Result<crate::character::CharacterInfo, AppError> {
    let choix = group.map(|g| (g, index.unwrap_or(0)));
    let info = crate::character::set_main_skill(&app, choix).map_err(internal)?;
    crate::poe2_calc::prechauffer(&app);
    Ok(info)
}

#[tauri::command]
pub fn clear_character(app: AppHandle) -> Result<(), AppError> {
    crate::character::clear(&app).map_err(internal)
}

/// Personnage cible (build visé) du jeu actif.
#[tauri::command]
pub fn get_target(
    state: State<'_, crate::character::CharacterState>,
) -> Option<crate::character::CharacterInfo> {
    state.info_role(crate::character::Role::Cible)
}

/// Importe le personnage cible d'un code d'export Path of Building, comme
/// `import_pob_code`. Il ne sert qu'à l'écart : l'overlay compare toujours
/// au personnage actuel.
#[tauri::command]
pub fn import_target_code(
    app: AppHandle,
    code: String,
) -> Result<crate::character::CharacterInfo, AppError> {
    crate::character::import_role(&app, &code, crate::character::Role::Cible).map_err(internal)
}

#[tauri::command]
pub fn clear_target(app: AppHandle) -> Result<(), AppError> {
    crate::character::clear_role(&app, crate::character::Role::Cible).map_err(internal)
}

/// Écart entre le personnage actuel et la cible du jeu actif (`None` s'il
/// manque l'un des deux).
#[tauri::command]
pub fn get_gap(
    state: State<'_, crate::character::CharacterState>,
) -> Option<crate::gap::GapReport> {
    let game = crate::game::active();
    state.with_pair(game, |a, c| crate::gap::report(game, a, c))
}

/// Pistes de la carte « Écart » : chaque objet, support et passif de la cible
/// essayé seul sur le personnage actuel, et ce qu'il fait gagner à chaque ligne
/// (DPS, EHP, vie, bouclier d'énergie, résistances). PoE 2 : moteur d'Augur ;
/// PoE 1 : Path of Building embarqué (objets seulement). Hors du fil de l'interface.
#[tauri::command]
pub async fn get_gap_levers(app: AppHandle) -> Result<Option<crate::gap::GapLevers>, AppError> {
    let game = crate::game::active();
    tauri::async_runtime::spawn_blocking(move || {
        let etat = app.state::<crate::character::CharacterState>();
        match game {
            crate::game::Game::Poe2 => etat.with_pair(game, crate::gap::levers_poe2),
            crate::game::Game::Poe1 => {
                let essais = etat.with_pair(game, crate::gap::items_to_try_poe1)?;
                let gains = essais
                    .into_iter()
                    .filter_map(|(slot, texte, item, mods)| {
                        match crate::poe1_calc::essayer(&app, &texte, &slot) {
                            Ok((avant, apres)) => {
                                Some((slot, item, mods, crate::gap::gains_poe1(&avant, &apres)))
                            }
                            Err(e) => {
                                log::warn!("piste {slot} non calculée par PoB : {e}");
                                None
                            }
                        }
                    })
                    .collect();
                Some(crate::gap::levers_poe1(gains))
            }
        }
    })
    .await
    .map_err(|e| {
        app_error(
            crate::contracts::ErrorCode::Internal,
            format!("Calcul interrompu ({e})."),
        )
    })
}

/// Quel mod reforger : pour chaque rare porté par le personnage importé du jeu
/// actif, ses mods explicites du moins coûteux au plus coûteux à perdre (DPS et
/// EHP recalculés sans chacun). PoE 2 : moteur d'Augur ; PoE 1 : Path of
/// Building embarqué. Hors du fil de l'interface (quelques secondes en PoE 1).
#[tauri::command]
pub async fn rank_reforge_mods(
    app: AppHandle,
) -> Result<Vec<poe2_core::forge::reforge::ObjetAReforger>, AppError> {
    let game = crate::game::active();
    tauri::async_runtime::spawn_blocking(move || match game {
        crate::game::Game::Poe2 => app
            .state::<crate::character::CharacterState>()
            .with_build(poe2_core::forge::reforge::classer_tout)
            .ok_or_else(|| {
                app_error(
                    crate::contracts::ErrorCode::NoCharacter,
                    "Importe ton personnage dans Copilot.",
                )
            }),
        crate::game::Game::Poe1 => crate::poe1_calc::reforge(&app),
    })
    .await
    .map_err(|e| {
        app_error(
            crate::contracts::ErrorCode::Internal,
            format!("Calcul interrompu ({e})."),
        )
    })?
}

/// Craft proposé selon budget (PoE 2) : depuis l'objet porté à `slot` vers
/// l'objet de la cible, avec `budget` Exalted. Calcul de quelques secondes
/// (un plan Forge par candidat, en parallèle), hors du fil de l'interface.
#[tauri::command]
pub async fn propose_craft(
    state: State<'_, crate::character::CharacterState>,
    prices: State<'_, crate::forge_prices::ForgePrices>,
    slot: String,
    budget: f64,
    target: Option<bool>,
) -> Result<poe2_core::forge::proposition::Proposition, AppError> {
    if crate::game::active() != crate::game::Game::Poe2 {
        return Err(app_error(
            crate::contracts::ErrorCode::Unsupported,
            "Le craft proposé n'existe que pour PoE 2 pour l'instant.",
        ));
    }
    if !(budget.is_finite() && budget > 0.0) {
        return Err(app_error(
            crate::contracts::ErrorCode::Unsupported,
            "Indique un budget en Exalted.",
        ));
    }
    // Sans cible (lot 2) : les mods de la base qui rapportent le plus au personnage actuel.
    let (actuel, cible) = if target.unwrap_or(true) {
        state
            .with_pair(crate::game::Game::Poe2, |a, c| (a.clone(), Some(c.clone())))
            .ok_or_else(|| {
                app_error(
                    crate::contracts::ErrorCode::NoCharacter,
                    "Importe ton personnage actuel et un personnage cible dans Copilot.",
                )
            })?
    } else {
        state.with_build(|a| (a.clone(), None)).ok_or_else(|| {
            app_error(
                crate::contracts::ErrorCode::NoCharacter,
                "Importe ton personnage dans Copilot.",
            )
        })?
    };
    let table = prices.get();
    let res = tauri::async_runtime::spawn_blocking(move || {
        let annuler = std::sync::atomic::AtomicBool::new(false);
        match &cible {
            Some(c) => {
                poe2_core::forge::proposition::proposer(&actuel, c, &slot, budget, &table, &annuler)
            }
            None => poe2_core::forge::proposition::proposer_sans_cible(
                &actuel, &slot, budget, &table, &annuler,
            ),
        }
    })
    .await
    .map_err(|e| {
        app_error(
            crate::contracts::ErrorCode::Internal,
            format!("Calcul interrompu ({e})."),
        )
    })?;
    res.map_err(|e| {
        let code = match e {
            poe2_core::forge::proposition::ErreurProposition::Atelier(_) => {
                crate::contracts::ErrorCode::Internal
            }
            _ => crate::contracts::ErrorCode::Unsupported,
        };
        app_error(code, e.to_string())
    })
}

/// Overlay (PoE 2) : craft proposé selon budget depuis l'objet copié en dernier (Ctrl+Alt+C), vers
/// l'objet de la cible pour son emplacement, avec `budget` Exalted.
#[tauri::command]
pub async fn propose_craft_copied(
    app: AppHandle,
    state: State<'_, crate::character::CharacterState>,
    prices: State<'_, crate::forge_prices::ForgePrices>,
    budget: f64,
) -> Result<poe2_core::forge::proposition::Proposition, AppError> {
    let game = crate::game::Game::Poe2;
    if crate::game::active() != game {
        return Err(app_error(
            crate::contracts::ErrorCode::Unsupported,
            "Passe Augur en mode POE 2 pour ce craft proposé.",
        ));
    }
    if !(budget.is_finite() && budget > 0.0) {
        return Err(app_error(
            crate::contracts::ErrorCode::Unsupported,
            "Indique un budget en Exalted.",
        ));
    }
    let texte = app.state::<crate::AppState>().last_text().ok_or_else(|| {
        app_error(
            crate::contracts::ErrorCode::Unsupported,
            "Copie d'abord l'objet en jeu (Ctrl+Alt+C).",
        )
    })?;
    let (actuel, cible) = state
        .with_pair(game, |a, c| (a.clone(), c.clone()))
        .ok_or_else(|| {
            app_error(
                crate::contracts::ErrorCode::NoCharacter,
                "Importe ton personnage actuel et un personnage cible dans Copilot.",
            )
        })?;
    let slot = crate::gap::progress(Some(&actuel), &cible, &texte)
        .map(|p| p.slot)
        .ok_or_else(|| {
            app_error(
                crate::contracts::ErrorCode::Unsupported,
                "Ta cible n'a pas d'objet pour cet emplacement.",
            )
        })?;
    let table = prices.get();
    let res = tauri::async_runtime::spawn_blocking(move || {
        poe2_core::forge::proposition::proposer_copie(
            &actuel,
            &texte,
            &cible,
            &slot,
            budget,
            &table,
            &std::sync::atomic::AtomicBool::new(false),
        )
    })
    .await
    .map_err(|e| {
        app_error(
            crate::contracts::ErrorCode::Internal,
            format!("Calcul interrompu ({e})."),
        )
    })?;
    res.map_err(|e| {
        let code = match e {
            poe2_core::forge::proposition::ErreurProposition::Atelier(_) => {
                crate::contracts::ErrorCode::Internal
            }
            _ => crate::contracts::ErrorCode::Unsupported,
        };
        app_error(code, e.to_string())
    })
}

/// Overlay (PoE 2) : « Suivre » un craft proposé : le plan devient le plan suivi de la Forge, et la
/// copie suivante de l'objet (Ctrl+Alt+C) donne l'étape conseillée.
#[tauri::command]
pub async fn follow_proposed_craft(
    app: AppHandle,
    planner: State<'_, crate::forge::ForgePlanner>,
    prices: State<'_, crate::forge_prices::ForgePrices>,
    demande: poe2_core::forge::atelier::DemandePlan,
) -> Result<(), AppError> {
    planner
        .plan(&app, demande, prices.get(), false)
        .await
        .map(|_| ())
}

/// Craft généré depuis la cible (PoE 2) : l'objet de la cible à `slot` en entier, depuis une base
/// neuve (celle de la cible, ou `base_id` de la même classe) ou depuis le dernier objet copié
/// (`from_copied`), avec `budget` Exalted. Le personnage actuel, s'il est importé, sert au gain.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn generate_craft(
    app: AppHandle,
    state: State<'_, crate::character::CharacterState>,
    prices: State<'_, crate::forge_prices::ForgePrices>,
    slot: String,
    budget: f64,
    ilvl: Option<u32>,
    base_id: Option<String>,
    from_copied: bool,
) -> Result<poe2_core::forge::generation::Generation, AppError> {
    use poe2_core::forge::generation::{Depart, ErreurGeneration, generer};
    if crate::game::active() != crate::game::Game::Poe2 {
        return Err(app_error(
            crate::contracts::ErrorCode::Unsupported,
            "Le craft généré n'existe que pour PoE 2 pour l'instant.",
        ));
    }
    if !(budget.is_finite() && budget > 0.0) {
        return Err(app_error(
            crate::contracts::ErrorCode::Unsupported,
            "Indique un budget en Exalted.",
        ));
    }
    let depart = if from_copied {
        let texte = app
            .state::<crate::AppState>()
            .last_text()
            .filter(|t| !t.trim().is_empty())
            .ok_or_else(|| {
                app_error(
                    crate::contracts::ErrorCode::Unsupported,
                    "Copie d'abord ton objet de départ en jeu (Ctrl+Alt+C).",
                )
            })?;
        Depart::Objet(texte)
    } else {
        base_id.map_or(Depart::BaseCible, Depart::Base)
    };
    let (actuel, cible) = state
        .with_target(crate::game::Game::Poe2, |a, c| (a.cloned(), c.clone()))
        .ok_or_else(|| {
            app_error(
                crate::contracts::ErrorCode::NoCharacter,
                "Importe un personnage cible dans Copilot.",
            )
        })?;
    let table = prices.get();
    let res = tauri::async_runtime::spawn_blocking(move || {
        generer(
            actuel.as_ref(),
            &cible,
            &slot,
            budget,
            ilvl,
            &depart,
            &table,
            &std::sync::atomic::AtomicBool::new(false),
        )
    })
    .await
    .map_err(|e| {
        app_error(
            crate::contracts::ErrorCode::Internal,
            format!("Calcul interrompu ({e})."),
        )
    })?;
    res.map_err(|e| {
        let code = match e {
            ErreurGeneration::Atelier(_) => crate::contracts::ErrorCode::Internal,
            _ => crate::contracts::ErrorCode::Unsupported,
        };
        app_error(code, e.to_string())
    })
}

/// Ouvre le site de trade sur une base neuve (objets normaux, niveau d'objet `ilvl` ou plus, sans dépasser
/// le niveau qui garde le même pool de mods, `chasses_min` châsses d'Augment au moins si donné), dans la
/// ligue des Réglages. Renvoie l'adresse ouverte.
#[tauri::command]
pub fn open_base_trade(
    store: State<'_, crate::settings::SettingsStore>,
    base_id: String,
    ilvl: u32,
    chasses_min: Option<u32>,
) -> Result<String, AppError> {
    let base = poe2_core::forge::atelier::bases()
        .map_err(crate::forge::error)?
        .into_iter()
        .find(|b| b.id == base_id)
        .ok_or_else(|| {
            app_error(
                crate::contracts::ErrorCode::Unsupported,
                format!("Base « {base_id} » inconnue de Forge."),
            )
        })?;
    // niveau d'objet maximum : au-delà, des mods que le plan n'a pas prévus deviennent tirables
    let ilvl_max = poe2_core::forge::atelier::ilvl_max_meme_pool(&base_id, ilvl)
        .map_err(crate::forge::error)?;
    let requete =
        poe2_core::forge::achat::requete_base_bornee(&base.nom, ilvl, ilvl_max, chasses_min);
    let url = crate::upgrade_search::adresse_requete(store.get().league(), &requete);
    crate::upgrade_search::ouvrir(&url)?;
    Ok(url)
}

/// Avancement du plan du build entier : (emplacements faits, total, emplacement en cours).
static PLAN_BUILD_AVANCEMENT: std::sync::Mutex<(usize, usize, String)> =
    std::sync::Mutex::new((0, 0, String::new()));
/// Demande d'arrêt du plan du build entier en cours.
static PLAN_BUILD_ANNULER: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Avancement du plan du build entier, pour la barre de progression.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildCraftProgress {
    pub done: usize,
    pub total: usize,
    pub slot: String,
}

/// Plan de craft du build entier (PoE 2) : pour chaque emplacement de la cible, améliorer l'objet
/// porté, crafter l'objet de la cible depuis une base neuve, ou acheter l'unique ; liste de courses
/// classée par gain par Exalted dans `budget` Exalted au total. Calcul d'une à quelques minutes,
/// hors du fil de l'interface ; avancement par `get_build_craft_progress`.
#[tauri::command]
pub async fn plan_build_craft(
    state: State<'_, crate::character::CharacterState>,
    prices: State<'_, crate::forge_prices::ForgePrices>,
    budget: f64,
) -> Result<poe2_core::forge::plan_build::PlanBuild, AppError> {
    if crate::game::active() != crate::game::Game::Poe2 {
        return Err(app_error(
            crate::contracts::ErrorCode::Unsupported,
            "Le plan du build n'existe que pour PoE 2 pour l'instant.",
        ));
    }
    if !(budget.is_finite() && budget > 0.0) {
        return Err(app_error(
            crate::contracts::ErrorCode::Unsupported,
            "Indique un budget en Exalted.",
        ));
    }
    let (actuel, cible) = state
        .with_pair(crate::game::Game::Poe2, |a, c| (a.clone(), c.clone()))
        .ok_or_else(|| {
            app_error(
                crate::contracts::ErrorCode::NoCharacter,
                "Importe ton personnage actuel et un personnage cible dans Copilot.",
            )
        })?;
    let table = prices.get();
    PLAN_BUILD_ANNULER.store(false, std::sync::atomic::Ordering::Relaxed);
    let res = tauri::async_runtime::spawn_blocking(move || {
        poe2_core::forge::plan_build::planifier(
            &actuel,
            &cible,
            budget,
            &table,
            &PLAN_BUILD_ANNULER,
            &|fait, total, slot| {
                *PLAN_BUILD_AVANCEMENT
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()) = (fait, total, slot.to_string());
            },
        )
    })
    .await
    .map_err(|e| {
        app_error(
            crate::contracts::ErrorCode::Internal,
            format!("Calcul interrompu ({e})."),
        )
    })?;
    res.map_err(|e| app_error(crate::contracts::ErrorCode::Unsupported, e.to_string()))
}

/// Avancement du plan du build entier en cours.
#[tauri::command]
pub fn get_build_craft_progress() -> BuildCraftProgress {
    let (done, total, slot) = PLAN_BUILD_AVANCEMENT
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    BuildCraftProgress { done, total, slot }
}

/// Arrête le plan du build entier en cours (il finit l'emplacement en cours).
#[tauri::command]
pub fn cancel_build_craft() {
    PLAN_BUILD_ANNULER.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// Répartit `budget` Exalted sur tout l'équipement porté (PoE 2, sans personnage cible) : au plus
/// un craft par objet, la combinaison qui rapporte le plus de DPS et d'EHP dans le budget. Calcul
/// d'une à quelques minutes ; même avancement et même arrêt que le plan du build
/// (`get_build_craft_progress`, `cancel_build_craft`).
#[tauri::command]
pub async fn split_gear_budget(
    app: tauri::AppHandle,
    state: State<'_, crate::character::CharacterState>,
    prices: State<'_, crate::forge_prices::ForgePrices>,
    budget: f64,
    buy: Option<bool>,
) -> Result<poe2_core::forge::repartition::Repartition, AppError> {
    if crate::game::active() != crate::game::Game::Poe2 {
        return Err(app_error(
            crate::contracts::ErrorCode::Unsupported,
            "La répartition du budget n'existe que pour PoE 2 pour l'instant.",
        ));
    }
    if !(budget.is_finite() && budget > 0.0) {
        return Err(app_error(
            crate::contracts::ErrorCode::Unsupported,
            "Indique un budget en Exalted.",
        ));
    }
    let actuel = state.with_build(|a| a.clone()).ok_or_else(|| {
        app_error(
            crate::contracts::ErrorCode::NoCharacter,
            "Importe ton personnage dans Copilot.",
        )
    })?;
    let table = prices.get();
    PLAN_BUILD_ANNULER.store(false, std::sync::atomic::Ordering::Relaxed);
    // Lot 2 : achats comparés au craft, si le joueur l'a demandé. Cours des devises lus une fois ;
    // sans eux, pas d'achat (prix non convertibles).
    let (taux, mut interrompu) = if buy.unwrap_or(false) {
        match crate::trade_price::taux_poe2(&app).await {
            Ok(t) if !t.is_empty() => (Some(t), None),
            Ok(_) => (None, Some("cours des devises indisponibles".to_string())),
            Err(e) => (None, Some(e.message)),
        }
    } else {
        (None, None)
    };
    let res = tauri::async_runtime::spawn_blocking(move || {
        let classes: std::collections::BTreeMap<String, String> =
            poe2_core::forge::proposition::emplacements_craftables(&actuel)
                .into_iter()
                .map(|e| (e.emplacement, e.classe))
                .collect();
        let avec_achats = taux.is_some();
        let r = poe2_core::forge::repartition::repartir(
            &actuel,
            budget,
            &table,
            &PLAN_BUILD_ANNULER,
            &|fait, total, slot| {
                *PLAN_BUILD_AVANCEMENT
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()) = (fait, total, slot.to_string());
            },
            |emplacement| {
                let (Some(taux), None, Some(classe)) =
                    (&taux, &interrompu, classes.get(emplacement))
                else {
                    return Vec::new();
                };
                // Au premier refus (limite GGG, réseau), plus aucune requête.
                match tauri::async_runtime::block_on(crate::trade_price::objets_en_vente(
                    &app, &actuel, classe, budget, taux,
                )) {
                    Ok(annonces) => poe2_core::forge::repartition::achats_depuis(
                        &annonces,
                        |a| a.exalted,
                        |a| {
                            poe2_core::forge::repartition::gain_annonce(
                                &actuel,
                                emplacement,
                                classe,
                                a,
                            )
                        },
                    ),
                    Err(e) => {
                        interrompu = Some(e.message);
                        Vec::new()
                    }
                }
            },
        );
        r.map(|mut r| {
            r.avec_achats = avec_achats;
            r.achats_interrompus = interrompu;
            r
        })
    })
    .await
    .map_err(|e| {
        app_error(
            crate::contracts::ErrorCode::Internal,
            format!("Calcul interrompu ({e})."),
        )
    })?;
    res.map_err(|e| app_error(crate::contracts::ErrorCode::Unsupported, e.to_string()))
}

/// Objets portés (PoE 2) que le craft proposé sans cible sait reprendre.
#[tauri::command]
pub fn get_craft_slots(
    state: State<'_, crate::character::CharacterState>,
) -> Vec<poe2_core::forge::proposition::EmplacementCraftable> {
    if crate::game::active() != crate::game::Game::Poe2 {
        return Vec::new();
    }
    state
        .with_build(poe2_core::forge::proposition::emplacements_craftables)
        .unwrap_or_default()
}

/// « Ou acheter » du craft proposé sans cible : la recherche d'upgrades (Alt+U) de
/// l'emplacement `slot`, avec `budget` Exalted comme prix maximal.
#[tauri::command]
pub fn open_slot_upgrade_search(
    character: State<'_, crate::character::CharacterState>,
    store: State<'_, crate::settings::SettingsStore>,
    slot: String,
    budget: Option<f64>,
) -> Result<crate::upgrade_search::UpgradeSearch, AppError> {
    let settings = store.get();
    let budget = budget
        .filter(|b| b.is_finite() && *b > 0.0)
        .map(|b| (b.ceil().min(f64::from(u32::MAX)) as u32, "exalted"))
        .or(settings.budget_recherche());
    let recherche = character
        .with_build(|b| {
            let classe = poe2_core::forge::proposition::emplacements_craftables(b)
                .into_iter()
                .find(|e| e.emplacement == slot)
                .map(|e| e.classe)
                .ok_or_else(|| {
                    app_error(
                        crate::contracts::ErrorCode::Unsupported,
                        "Rien de craftable à cet emplacement.",
                    )
                })?;
            crate::upgrade_search::preparer(Some(b), &classe, settings.league(), budget)
        })
        .ok_or_else(|| {
            app_error(
                crate::contracts::ErrorCode::NoCharacter,
                "Importe ton personnage dans Copilot.",
            )
        })??;
    crate::upgrade_search::ouvrir(&recherche.url)?;
    Ok(recherche)
}

/// L'objet copié en dernier face à l'objet de la cible pour son emplacement
/// (ligne « vers la cible » de l'overlay). `None` sans cible ou sans objet cible.
#[tauri::command]
pub fn get_target_progress(
    app: AppHandle,
    state: State<'_, crate::character::CharacterState>,
) -> Option<crate::gap::TargetProgress> {
    let texte = app.state::<crate::AppState>().last_text()?;
    state
        .with_target(crate::game::active(), |a, c| {
            crate::gap::progress(a, c, &texte)
        })
        .flatten()
}

/// Alt+U « vers la cible » : ouvre la recherche de l'objet de la cible pour
/// l'emplacement de l'objet copié (ou `slot`, s'il est donné).
#[tauri::command]
pub fn open_target_search(
    app: AppHandle,
    state: State<'_, crate::character::CharacterState>,
    store: State<'_, crate::settings::SettingsStore>,
    slot: Option<String>,
) -> Result<crate::gap::TargetSearch, AppError> {
    let game = crate::game::active();
    let settings = store.get();
    let texte = app.state::<crate::AppState>().last_text();
    let r = state
        .with_target(game, |a, c| {
            let slot = slot
                .clone()
                .or_else(|| {
                    texte
                        .as_deref()
                        .and_then(|t| crate::gap::progress(a, c, t))
                        .map(|p| p.slot)
                })
                .ok_or_else(|| {
                    app_error(
                        crate::contracts::ErrorCode::Unsupported,
                        "Ta cible n'a pas d'objet pour cet emplacement.",
                    )
                })?;
            crate::gap::target_search(game, c, &slot, &settings)
        })
        .unwrap_or_else(|| {
            Err(app_error(
                crate::contracts::ErrorCode::NoCharacter,
                "Importe un personnage cible dans Copilot.",
            ))
        })?;
    crate::upgrade_search::ouvrir(&r.url)?;
    Ok(r)
}

/// Alt+U : objet meilleur que celui porté (`false`) ou objet de la cible (`true`).
#[tauri::command]
pub fn set_upgrade_search_target(
    app: AppHandle,
    store: State<'_, crate::settings::SettingsStore>,
    enabled: bool,
) -> Result<crate::settings::Settings, AppError> {
    store
        .update(&app, |s| s.upgrade_search_target = enabled)
        .map_err(|e| {
            app_error(
                crate::contracts::ErrorCode::Internal,
                format!("Réglage non enregistré ({e})."),
            )
        })
}

/// Gain de DPS de l'objet pour le personnage importé : Path of Building PoE 2
/// embarqué, sinon le moteur d'Augur.
#[tauri::command]
pub async fn evaluate_item(
    app: AppHandle,
    item: ParsedItem,
) -> Result<crate::contracts::ItemDelta, AppError> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::chrono::mesurer(crate::chrono::EVALUATION, || evaluer_objet(&app, &item))
    })
    .await
    .map_err(|e| app_error(crate::contracts::ErrorCode::Internal, e.to_string()))?
}

fn evaluer_objet(
    app: &AppHandle,
    item: &ParsedItem,
) -> Result<crate::contracts::ItemDelta, AppError> {
    if let Some(d) = crate::poe2_calc::evaluer(app, item) {
        return Ok(d);
    }
    let character = app.state::<crate::character::CharacterState>();
    character
        .with_build(|b| crate::evaluation::evaluate(Some(b), item))
        .unwrap_or_else(|| crate::evaluation::evaluate(None, item))
}

/// L'overlay a fini d'afficher l'objet copié (chrono « Ctrl+C → overlay »).
#[tauri::command]
pub fn overlay_ready() {
    crate::chrono::overlay_pret();
}

/// Prix estimé de l'objet copié (cote poe.ninja des objets empilables).
#[tauri::command]
pub async fn estimate_price(
    app: AppHandle,
    item: ParsedItem,
) -> Result<crate::contracts::PriceEstimate, AppError> {
    let debut = std::time::Instant::now();
    let r = crate::poe2_price::estimer(&app, &item).await;
    crate::chrono::noter(crate::chrono::COTE, debut.elapsed());
    r
}

/// Cote trade de l'équipement, sur le raccourci du joueur. `mods` : les mods
/// choisis dans l'overlay (absent : la cote automatique) ; `any_base` : toutes
/// les bases de la catégorie.
#[tauri::command]
pub async fn trade_price_check(
    app: AppHandle,
    item: ParsedItem,
    mods: Option<Vec<poe2_core::cote::ChoixMod>>,
    any_base: Option<bool>,
    edition: Option<poe2_core::edition::Edition>,
) -> Result<crate::trade_price::TradePriceCheck, AppError> {
    crate::trade_price::coter(&app, &item, mods, any_base.unwrap_or(false), edition).await
}

/// Unique non identifié : les uniques possibles pour sa base.
#[tauri::command]
pub fn get_possible_uniques(item: ParsedItem) -> Vec<String> {
    if item.rarity != crate::contracts::Rarity::Unique || !item.unidentified {
        return Vec::new();
    }
    poe2_core::uniques::possibles(&item.base_type)
}

/// Unique non identifié vu comme l'unique choisi par le joueur, pour le coter.
#[tauri::command]
pub fn identify_unique(item: ParsedItem, name: String) -> Result<ParsedItem, AppError> {
    let possibles = poe2_core::uniques::possibles(&item.base_type);
    if !item.unidentified || !possibles.contains(&name) {
        return Err(app_error(
            crate::contracts::ErrorCode::Unsupported,
            "Cet unique ne peut pas avoir cette base.".to_string(),
        ));
    }
    let texte = poe2_core::uniques::identifier(&item.raw_text, &name).ok_or_else(|| {
        app_error(
            crate::contracts::ErrorCode::ParseFailed,
            "Texte de l'objet inattendu.".to_string(),
        )
    })?;
    crate::item_text::parse(&texte)
}

/// Éditeur de la cote : runes de la classe de l'objet, qualité actuelle et modifiable ou non.
#[tauri::command]
pub fn get_item_editable(item: ParsedItem) -> Result<poe2_core::edition::Editable, AppError> {
    let objet = poe2_core::parser::parser(&item.raw_text)
        .map_err(|e| app_error(crate::contracts::ErrorCode::ParseFailed, e.to_string()))?;
    Ok(poe2_core::edition::editable(&objet, &item.raw_text))
}

/// Copie le message à envoyer au vendeur d'une annonce (clic du joueur dans l'overlay) : le
/// joueur le colle lui-même dans le chat du jeu. Rien n'est envoyé au jeu.
#[tauri::command]
pub fn copy_whisper(text: String) -> Result<(), AppError> {
    let text = text.trim();
    if !crate::trade_price::message_vendeur_valide(text) {
        return Err(app_error(
            crate::contracts::ErrorCode::Internal,
            "Message refusé.".to_string(),
        ));
    }
    arboard::Clipboard::new()
        .and_then(|mut c| c.set_text(text.to_string()))
        .map_err(|e| {
            app_error(
                crate::contracts::ErrorCode::Internal,
                format!("Presse-papier indisponible ({e})."),
            )
        })
}

/// Ouvre les annonces d'une cote trade dans le navigateur.
#[tauri::command]
pub fn open_trade_listings(url: String) -> Result<(), AppError> {
    crate::trade_price::ouvrir(&url)
}

#[tauri::command]
pub fn get_forge_prices(
    prices: State<'_, crate::forge_prices::ForgePrices>,
) -> poe2_core::forge::prix::TablePrix {
    prices.get()
}

#[tauri::command]
pub fn set_forge_prices(
    app: AppHandle,
    prices: State<'_, crate::forge_prices::ForgePrices>,
    prix: std::collections::BTreeMap<String, f64>,
) -> Result<poe2_core::forge::prix::TablePrix, AppError> {
    prices.set(&app, &prix)
}

#[tauri::command]
pub fn reset_forge_prices(
    app: AppHandle,
    prices: State<'_, crate::forge_prices::ForgePrices>,
) -> Result<poe2_core::forge::prix::TablePrix, AppError> {
    prices.reset(&app)
}

#[tauri::command]
pub async fn refresh_forge_prices(
    app: AppHandle,
    prices: State<'_, crate::forge_prices::ForgePrices>,
    store: State<'_, crate::settings::SettingsStore>,
    ligue: Option<String>,
) -> Result<poe2_core::forge::prix::TablePrix, AppError> {
    // Sans ligue précisée : celle des Réglages (Conquerors of Wraeclast par défaut).
    let ligue = ligue
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .unwrap_or_else(|| store.get().league().to_string());
    prices.refresh(&app, &ligue).await
}

/// Forge PoE 1 : bases craftables (équipement), avec leurs implicites et influences possibles.
#[tauri::command]
pub fn get_forge_poe1_bases() -> Result<Vec<poe2_core::poe1::forge::BaseVue>, AppError> {
    crate::forge_poe1::bases()
}

/// Forge PoE 1 : affixes d'une base à un niveau d'objet, influence comprise.
#[tauri::command]
pub fn get_forge_poe1_affixes(
    base_id: String,
    ilvl: u32,
    influence: Option<String>,
) -> Result<poe2_core::poe1::forge::AffixesPoe1, AppError> {
    crate::forge_poe1::affixes(&base_id, ilvl, influence.as_deref())
}

/// Forge PoE 1 : méthodes de spam et chance de réussite d'un essai.
#[tauri::command]
pub async fn plan_forge_poe1(
    app: AppHandle,
    demande: poe2_core::poe1::forge::DemandePoe1,
    apercu: Option<bool>,
) -> Result<poe2_core::poe1::forge::ResultatPoe1, AppError> {
    crate::forge_poe1::planifier(&app, demande, apercu.unwrap_or(false)).await
}

/// Forge PoE 1 : conseil pour l'objet copié en jeu (plan suivi par l'overlay).
#[tauri::command]
pub fn get_forge_poe1_advice(
    state: State<'_, crate::AppState>,
    forge: State<'_, crate::forge_poe1::ForgePoe1State>,
) -> Result<Option<poe2_core::poe1::forge::suivi::ConseilPoe1>, AppError> {
    match state.last_text() {
        Some(text) => forge.conseil(&text),
        None => Ok(None),
    }
}

/// Forge PoE 1 : plans calculés et plan suivi.
#[tauri::command]
pub fn get_forge_poe1_history(
    forge: State<'_, crate::forge_poe1::ForgePoe1State>,
) -> crate::forge_poe1::HistoriquePoe1 {
    forge.historique()
}

#[tauri::command]
pub fn delete_forge_poe1_history_entry(
    app: AppHandle,
    forge: State<'_, crate::forge_poe1::ForgePoe1State>,
    id: u64,
) -> crate::forge_poe1::HistoriquePoe1 {
    forge.supprimer(&app, id)
}

/// Forge PoE 1 : suit un plan de l'historique (`None` : arrête le suivi).
#[tauri::command]
pub fn follow_forge_poe1_entry(
    app: AppHandle,
    forge: State<'_, crate::forge_poe1::ForgePoe1State>,
    id: Option<u64>,
) -> crate::forge_poe1::HistoriquePoe1 {
    forge.suivre(&app, id)
}

/// Forge PoE 1, « crafter ou acheter » : recherche de l'objet visé sur le site de trade de PoE 1.
#[tauri::command]
pub fn open_forge_poe1_buy_search(
    store: State<'_, crate::settings::SettingsStore>,
    demande: poe2_core::poe1::forge::DemandePoe1,
) -> Result<crate::upgrade_search::ForgeBuySearch, AppError> {
    let r = poe2_core::poe1::forge::achat::recherche(&demande)
        .map_err(|e| app_error(crate::contracts::ErrorCode::Unsupported, e.to_string()))?;
    let url = crate::upgrade_search::adresse_requete_poe1(
        store.get().league_for(crate::game::Game::Poe1),
        &r.requete,
    );
    crate::upgrade_search::ouvrir(&url)?;
    Ok(crate::upgrade_search::ForgeBuySearch {
        url,
        filtres: r.filtres.len(),
        ignorees: r.ignorees,
    })
}

/// Forge PoE 1 : objet de départ collé (Ctrl+Alt+C en jeu) : base, niveau, influence et mods lus.
#[tauri::command]
pub fn analyze_forge_poe1_item(
    texte: String,
) -> Result<poe2_core::poe1::forge::ObjetDepartPoe1, AppError> {
    crate::forge_poe1::analyser(&texte)
}

/// Forge PoE 1 : prix poe.ninja (Chaos) des monnaies, Essences, fossiles et résonateurs.
#[tauri::command]
pub async fn get_forge_poe1_prices(
    app: AppHandle,
) -> Result<crate::forge_poe1::PrixPoe1, AppError> {
    crate::forge_poe1::prix(&app).await
}

/// Craft proposé selon budget (PoE 1) : depuis l'objet porté à `slot` vers l'objet de la cible,
/// avec `budget` en Chaos. Un plan de la Forge PoE 1 par candidat (en parallèle), puis chaque objet
/// obtenu essayé par Path of Building PoE 1.
#[tauri::command]
pub async fn propose_craft_poe1(
    app: AppHandle,
    slot: String,
    budget: f64,
) -> Result<poe2_core::poe1::forge::proposition::PropositionPoe1, AppError> {
    proposer_craft_poe1(app, Some(slot), budget).await
}

/// Overlay : même calcul depuis l'objet copié en dernier (Ctrl+Alt+C), pour son emplacement.
#[tauri::command]
pub async fn propose_craft_copied_poe1(
    app: AppHandle,
    budget: f64,
) -> Result<poe2_core::poe1::forge::proposition::PropositionPoe1, AppError> {
    proposer_craft_poe1(app, None, budget).await
}

/// `slot` donné : depuis l'objet porté ; sinon depuis l'objet copié en dernier.
async fn proposer_craft_poe1(
    app: AppHandle,
    slot: Option<String>,
    budget: f64,
) -> Result<poe2_core::poe1::forge::proposition::PropositionPoe1, AppError> {
    use poe2_core::poe1::forge::proposition::{
        ErreurPropositionPoe1, GainPoe1, proposer, proposer_copie,
    };
    let game = crate::game::Game::Poe1;
    if crate::game::active() != game {
        return Err(app_error(
            crate::contracts::ErrorCode::Unsupported,
            "Passe Augur en mode POE 1 pour ce craft proposé.",
        ));
    }
    if !(budget.is_finite() && budget > 0.0) {
        return Err(app_error(
            crate::contracts::ErrorCode::Unsupported,
            "Indique un budget en Chaos.",
        ));
    }
    let manque = || {
        app_error(
            crate::contracts::ErrorCode::NoCharacter,
            "Importe ton personnage actuel et un personnage cible dans Copilot.",
        )
    };
    let state = app.state::<crate::character::CharacterState>();
    let (actuel, cible) = state
        .with_pair(game, |a, c| (a.clone(), c.clone()))
        .ok_or_else(manque)?;
    // Objet copié : son texte et l'emplacement de la cible qu'il occupe.
    let copie = match &slot {
        Some(_) => None,
        None => {
            let texte = app.state::<crate::AppState>().last_text().ok_or_else(|| {
                app_error(
                    crate::contracts::ErrorCode::Unsupported,
                    "Copie d'abord l'objet en jeu (Ctrl+Alt+C).",
                )
            })?;
            let p = crate::gap::progress(Some(&actuel), &cible, &texte).ok_or_else(|| {
                app_error(
                    crate::contracts::ErrorCode::Unsupported,
                    "Ta cible n'a pas d'objet pour cet emplacement.",
                )
            })?;
            Some((texte, p.slot))
        }
    };
    let emplacement = slot
        .clone()
        .or_else(|| copie.as_ref().map(|(_, s)| s.clone()))
        .unwrap_or_default();
    let prix = crate::forge_poe1::prix(&app).await?.prix;
    let h = app.clone();
    let res = tauri::async_runtime::spawn_blocking(move || {
        let annuler = std::sync::atomic::AtomicBool::new(false);
        let essayer = |texte: &str| match crate::poe1_calc::essayer(&h, texte, &emplacement) {
            Ok((avant, apres)) => Some(GainPoe1::depuis(
                (avant.dps(), apres.dps()),
                (avant.ehp, apres.ehp),
            )),
            Err(e) => {
                log::warn!("craft proposé PoE 1 : objet non essayé par PoB ({e})");
                None
            }
        };
        match &copie {
            Some((texte, _)) => proposer_copie(
                texte,
                &cible,
                &emplacement,
                budget,
                &prix,
                &annuler,
                essayer,
            ),
            None => proposer(
                &actuel,
                &cible,
                &emplacement,
                budget,
                &prix,
                &annuler,
                essayer,
            ),
        }
    })
    .await
    .map_err(|e| {
        app_error(
            crate::contracts::ErrorCode::Internal,
            format!("Calcul interrompu ({e})."),
        )
    })?;
    res.map_err(|e| {
        let code = match e {
            ErreurPropositionPoe1::Forge(_) => crate::contracts::ErrorCode::Internal,
            _ => crate::contracts::ErrorCode::Unsupported,
        };
        app_error(code, e.to_string())
    })
}

/// Répartit `budget` Chaos sur l'équipement porté (PoE 1, sans personnage cible) : comme
/// `split_gear_budget`, gains par Path of Building PoE 1. Même avancement et même arrêt.
#[tauri::command]
pub async fn split_gear_budget_poe1(
    app: AppHandle,
    budget: f64,
    buy: Option<bool>,
) -> Result<poe2_core::poe1::forge::repartition::RepartitionPoe1, AppError> {
    let game = crate::game::Game::Poe1;
    if crate::game::active() != game {
        return Err(app_error(
            crate::contracts::ErrorCode::Unsupported,
            "Passe Augur en mode POE 1 pour répartir ce budget.",
        ));
    }
    if !(budget.is_finite() && budget > 0.0) {
        return Err(app_error(
            crate::contracts::ErrorCode::Unsupported,
            "Indique un budget en Chaos.",
        ));
    }
    let actuel = app
        .state::<crate::character::CharacterState>()
        .with_build_for(game, |a| a.clone())
        .ok_or_else(|| {
            app_error(
                crate::contracts::ErrorCode::NoCharacter,
                "Importe ton personnage dans Copilot.",
            )
        })?;
    let prix = crate::forge_poe1::prix(&app).await?.prix;
    let h = app.clone();
    PLAN_BUILD_ANNULER.store(false, std::sync::atomic::Ordering::Relaxed);
    // Lot 2 : achats comparés au craft, sur demande. Cours en Chaos depuis les prix de la Forge.
    let taux = buy
        .unwrap_or(false)
        .then(|| poe2_core::poe1::forge::repartition::taux_trade(&prix));
    let res =
        tauri::async_runtime::spawn_blocking(move || {
            let mut interrompu: Option<String> = None;
            let avec_achats = taux.is_some();
            let r =
                poe2_core::poe1::forge::repartition::repartir(
                    &actuel,
                    budget,
                    &prix,
                    &PLAN_BUILD_ANNULER,
                    &|fait, total, slot| {
                        *PLAN_BUILD_AVANCEMENT
                            .lock()
                            .unwrap_or_else(|e| e.into_inner()) = (fait, total, slot.to_string());
                    },
                    |texte, emplacement| essai_poe1(&h, texte, emplacement),
                    |emplacement| {
                        let (Some(taux), None) = (&taux, &interrompu) else {
                            return Vec::new();
                        };
                        // Au premier refus (limite GGG, réseau), plus aucune requête.
                        match tauri::async_runtime::block_on(
                            crate::trade_price::objets_en_vente_poe1(&h, emplacement, budget, taux),
                        ) {
                            Ok(annonces) => poe2_core::forge::repartition::achats_depuis(
                                &annonces,
                                |a| a.exalted,
                                |a| {
                                    essai_poe1(&h, &a.texte_pob(), emplacement)
                                        .map(|g| (g.dps, g.ehp, false))
                                },
                            ),
                            Err(e) => {
                                interrompu = Some(e.message);
                                Vec::new()
                            }
                        }
                    },
                );
            r.map(|mut r| {
                r.avec_achats = avec_achats;
                r.achats_interrompus = interrompu;
                r
            })
        })
        .await
        .map_err(|e| {
            app_error(
                crate::contracts::ErrorCode::Internal,
                format!("Calcul interrompu ({e})."),
            )
        })?;
    res.map_err(erreur_poe1)
}

/// « Ou acheter » de la répartition PoE 1 : recherche d'upgrade pondérée par Path of Building pour
/// l'emplacement `slot`, avec `budget` Chaos comme prix maximal.
#[tauri::command]
pub async fn open_slot_upgrade_search_poe1(
    app: AppHandle,
    slot: String,
    budget: Option<f64>,
) -> Result<crate::upgrade_search::UpgradeSearch, AppError> {
    let max = budget
        .filter(|b| b.is_finite() && *b > 0.0)
        .map(|b| b.ceil().min(f64::from(u32::MAX)) as u32);
    tauri::async_runtime::spawn_blocking(move || {
        crate::poe1_calc::rechercher_upgrade_emplacement(&app, &slot, max)
    })
    .await
    .map_err(|e| app_error(crate::contracts::ErrorCode::Internal, e.to_string()))?
}

/// Gain d'un objet (texte PoB) essayé par Path of Building PoE 1 à `emplacement`.
fn essai_poe1(
    app: &AppHandle,
    texte: &str,
    emplacement: &str,
) -> Option<poe2_core::poe1::forge::proposition::GainPoe1> {
    match crate::poe1_calc::essayer(app, texte, emplacement) {
        Ok((avant, apres)) => Some(poe2_core::poe1::forge::proposition::GainPoe1::depuis(
            (avant.dps(), apres.dps()),
            (avant.ehp, apres.ehp),
        )),
        Err(e) => {
            log::warn!("craft généré PoE 1 : objet non essayé par PoB ({e})");
            None
        }
    }
}

fn erreur_poe1(e: poe2_core::poe1::forge::proposition::ErreurPropositionPoe1) -> AppError {
    let code = match e {
        poe2_core::poe1::forge::proposition::ErreurPropositionPoe1::Forge(_) => {
            crate::contracts::ErrorCode::Internal
        }
        _ => crate::contracts::ErrorCode::Unsupported,
    };
    app_error(code, e.to_string())
}

/// Craft généré depuis la cible (PoE 1) : comme `generate_craft`, coûts en Chaos, gain par Path
/// of Building PoE 1.
#[tauri::command]
pub async fn generate_craft_poe1(
    app: AppHandle,
    slot: String,
    budget: f64,
    ilvl: Option<u32>,
    base_id: Option<String>,
    from_copied: bool,
) -> Result<poe2_core::poe1::forge::generation::GenerationPoe1, AppError> {
    use poe2_core::forge::generation::Depart;
    let game = crate::game::Game::Poe1;
    if crate::game::active() != game {
        return Err(app_error(
            crate::contracts::ErrorCode::Unsupported,
            "Passe Augur en mode POE 1 pour ce craft généré.",
        ));
    }
    if !(budget.is_finite() && budget > 0.0) {
        return Err(app_error(
            crate::contracts::ErrorCode::Unsupported,
            "Indique un budget en Chaos.",
        ));
    }
    let depart = if from_copied {
        let texte = app
            .state::<crate::AppState>()
            .last_text()
            .filter(|t| !t.trim().is_empty())
            .ok_or_else(|| {
                app_error(
                    crate::contracts::ErrorCode::Unsupported,
                    "Copie d'abord ton objet de départ en jeu (Ctrl+Alt+C).",
                )
            })?;
        Depart::Objet(texte)
    } else {
        base_id.map_or(Depart::BaseCible, Depart::Base)
    };
    let (actuel, cible) = app
        .state::<crate::character::CharacterState>()
        .with_target(game, |a, c| (a.cloned(), c.clone()))
        .ok_or_else(|| {
            app_error(
                crate::contracts::ErrorCode::NoCharacter,
                "Importe un personnage cible dans Copilot.",
            )
        })?;
    let prix = crate::forge_poe1::prix(&app).await?.prix;
    let h = app.clone();
    let res = tauri::async_runtime::spawn_blocking(move || {
        poe2_core::poe1::forge::generation::generer(
            actuel.as_ref(),
            &cible,
            &slot,
            budget,
            ilvl,
            &depart,
            &prix,
            &std::sync::atomic::AtomicBool::new(false),
            |texte| essai_poe1(&h, texte, &slot),
        )
    })
    .await
    .map_err(|e| {
        app_error(
            crate::contracts::ErrorCode::Internal,
            format!("Calcul interrompu ({e})."),
        )
    })?;
    res.map_err(erreur_poe1)
}

/// Plan de craft du build entier (PoE 1) : comme `plan_build_craft`, coûts en Chaos. Même
/// avancement et même arrêt (`get_build_craft_progress`, `cancel_build_craft`).
#[tauri::command]
pub async fn plan_build_craft_poe1(
    app: AppHandle,
    budget: f64,
) -> Result<poe2_core::poe1::forge::plan_build::PlanBuildPoe1, AppError> {
    let game = crate::game::Game::Poe1;
    if crate::game::active() != game {
        return Err(app_error(
            crate::contracts::ErrorCode::Unsupported,
            "Passe Augur en mode POE 1 pour le plan du build.",
        ));
    }
    if !(budget.is_finite() && budget > 0.0) {
        return Err(app_error(
            crate::contracts::ErrorCode::Unsupported,
            "Indique un budget en Chaos.",
        ));
    }
    let (actuel, cible) = app
        .state::<crate::character::CharacterState>()
        .with_pair(game, |a, c| (a.clone(), c.clone()))
        .ok_or_else(|| {
            app_error(
                crate::contracts::ErrorCode::NoCharacter,
                "Importe ton personnage actuel et un personnage cible dans Copilot.",
            )
        })?;
    let prix = crate::forge_poe1::prix(&app).await?.prix;
    let h = app.clone();
    PLAN_BUILD_ANNULER.store(false, std::sync::atomic::Ordering::Relaxed);
    let res = tauri::async_runtime::spawn_blocking(move || {
        poe2_core::poe1::forge::plan_build::planifier(
            &actuel,
            &cible,
            budget,
            &prix,
            &PLAN_BUILD_ANNULER,
            &|fait, total, slot| {
                *PLAN_BUILD_AVANCEMENT
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()) = (fait, total, slot.to_string());
            },
            |texte, slot| essai_poe1(&h, texte, slot),
        )
    })
    .await
    .map_err(|e| {
        app_error(
            crate::contracts::ErrorCode::Internal,
            format!("Calcul interrompu ({e})."),
        )
    })?;
    res.map_err(erreur_poe1)
}

/// Ouvre le site de trade PoE 1 sur une base neuve (objets normaux, niveau d'objet `ilvl` ou plus).
#[tauri::command]
pub fn open_base_trade_poe1(
    store: State<'_, crate::settings::SettingsStore>,
    base_id: String,
    ilvl: u32,
) -> Result<String, AppError> {
    let base = poe2_core::poe1::forge::donnees::bases()
        .map_err(|e| app_error(crate::contracts::ErrorCode::Internal, e.to_string()))?
        .into_iter()
        .find(|b| b.id == base_id)
        .ok_or_else(|| {
            app_error(
                crate::contracts::ErrorCode::Unsupported,
                format!("Base « {base_id} » inconnue de la Forge PoE 1."),
            )
        })?;
    let requete = poe2_core::forge::achat::requete_base(&base.nom, ilvl);
    let settings = store.get();
    let url = crate::upgrade_search::adresse_requete_poe1(
        settings.league_for(crate::game::Game::Poe1),
        &requete,
    );
    crate::upgrade_search::ouvrir(&url)?;
    Ok(url)
}

/// « Suivre dans la Forge » d'un craft proposé (PoE 1) : calcule le plan (il entre dans
/// l'historique) et le suit ; Ctrl+Alt+C en jeu donne ensuite l'étape suivante dans l'overlay.
#[tauri::command]
pub async fn follow_proposed_craft_poe1(
    app: AppHandle,
    demande: poe2_core::poe1::forge::DemandePoe1,
) -> Result<crate::forge_poe1::HistoriquePoe1, AppError> {
    let r = crate::forge_poe1::planifier(&app, demande, false).await?;
    if r.plan.is_none() {
        return Err(app_error(
            crate::contracts::ErrorCode::Unsupported,
            "Plan indisponible (prix des monnaies manquants).",
        ));
    }
    let forge = app.state::<crate::forge_poe1::ForgePoe1State>();
    let dernier = forge.historique().entrees.iter().map(|e| e.id).max();
    Ok(forge.suivre(&app, dernier))
}

#[tauri::command]
pub fn get_forge_bases() -> Result<Vec<poe2_core::forge::atelier::BaseForge>, AppError> {
    poe2_core::forge::atelier::bases().map_err(crate::forge::error)
}

#[tauri::command]
pub fn get_forge_affixes(
    base_id: String,
    ilvl: u32,
    rune: Option<String>,
) -> Result<poe2_core::forge::atelier::AffixesBase, AppError> {
    poe2_core::forge::atelier::affixes_rune(&base_id, ilvl, rune.as_deref())
        .map_err(crate::forge::error)
}

/// Objet de départ collé dans le panneau Forge (Ctrl+Alt+C en jeu) : base, niveau et mods lus.
#[tauri::command]
pub fn analyze_forge_item(
    texte: String,
) -> Result<poe2_core::forge::atelier::ObjetDepart, AppError> {
    poe2_core::forge::atelier::analyser_objet(&texte).map_err(crate::forge::error)
}

/// « Crafter ou acheter » : ouvre dans le navigateur la recherche de l'objet visé par le plan (même
/// base, chaque mod voulu au tier visé ou mieux, du moins cher au plus cher), dans la ligue des
/// Réglages. Aucune requête n'est envoyée par Augur : le joueur reporte le prix qu'il voit.
#[tauri::command]
pub fn open_forge_buy_search(
    store: State<'_, crate::settings::SettingsStore>,
    demande: poe2_core::forge::atelier::DemandePlan,
) -> Result<crate::upgrade_search::ForgeBuySearch, AppError> {
    let r = poe2_core::forge::achat::recherche(&demande).map_err(crate::forge::error)?;
    let url = crate::upgrade_search::adresse_requete(store.get().league(), &r.requete);
    crate::upgrade_search::ouvrir(&url)?;
    Ok(crate::upgrade_search::ForgeBuySearch {
        url,
        filtres: r.filtres.len(),
        ignorees: r.ignorees,
    })
}

#[tauri::command]
pub fn get_forge_catalogue() -> Vec<poe2_core::forge::atelier::EntreeCatalogue> {
    poe2_core::forge::atelier::catalogue()
}

#[tauri::command]
pub async fn plan_forge_craft(
    app: AppHandle,
    planner: State<'_, crate::forge::ForgePlanner>,
    prices: State<'_, crate::forge_prices::ForgePrices>,
    demande: poe2_core::forge::atelier::DemandePlan,
    apercu: Option<bool>,
) -> Result<poe2_core::forge::atelier::ResultatPlan, AppError> {
    planner
        .plan(&app, demande, prices.get(), apercu.unwrap_or(false))
        .await
}

#[tauri::command]
pub fn get_forge_history(
    planner: State<'_, crate::forge::ForgePlanner>,
) -> poe2_core::forge::historique::Historique {
    planner.historique()
}

#[tauri::command]
pub fn delete_forge_history_entry(
    app: AppHandle,
    planner: State<'_, crate::forge::ForgePlanner>,
    id: u64,
) -> poe2_core::forge::historique::Historique {
    planner.supprimer(&app, id)
}

#[tauri::command]
pub fn get_forge_advice(
    state: State<'_, crate::AppState>,
    planner: State<'_, crate::forge::ForgePlanner>,
) -> Result<Option<poe2_core::forge::suivi::ConseilForge>, AppError> {
    match state.last_text() {
        Some(text) => planner.conseil(&text),
        None => Ok(None),
    }
}

#[tauri::command]
pub fn get_forge_tracking(
    planner: State<'_, crate::forge::ForgePlanner>,
) -> Option<crate::forge::Suivi> {
    planner.suivi()
}

#[tauri::command]
pub fn stop_forge_tracking(app: AppHandle, planner: State<'_, crate::forge::ForgePlanner>) {
    planner.arreter(&app);
}

/// Diagnostic affiché dans Réglages : résumé technique et journal d'Augur.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostic {
    pub resume: String,
    pub journal: Vec<String>,
}

#[tauri::command]
pub fn get_diagnostic(app: AppHandle) -> Diagnostic {
    Diagnostic {
        resume: crate::bug_report::diagnostic(&app),
        journal: crate::diag_log::lines(),
    }
}

/// Copie le résumé et le journal complet dans le presse-papier.
#[tauri::command]
pub fn copy_diagnostic(app: AppHandle) -> Result<(), AppError> {
    let mut text = crate::bug_report::diagnostic(&app);
    let journal = crate::diag_log::lines();
    let en = app.state::<crate::settings::SettingsStore>().get().language
        == crate::settings::Language::En;
    text.push_str(if en { "\n\nLog:\n" } else { "\n\nJournal :\n" });
    if journal.is_empty() {
        text.push_str(if en { "(empty)" } else { "(vide)" });
    } else {
        text.push_str(&journal.join("\n"));
    }
    arboard::Clipboard::new()
        .and_then(|mut c| c.set_text(text))
        .map_err(|e| {
            app_error(
                crate::contracts::ErrorCode::Internal,
                format!("Presse-papier indisponible ({e})."),
            )
        })
}

/// Ouvre dans le navigateur le ticket GitHub prérempli (le joueur le relit et l'envoie lui-même).
#[tauri::command]
pub fn open_bug_report(
    store: State<'_, crate::settings::SettingsStore>,
    report: crate::bug_report::BugReport,
) -> Result<crate::bug_report::BugReportOpened, AppError> {
    let langue = store.get().language;
    let (url, truncated) = crate::bug_report::issue_url(&report, langue)?;
    // Copie d'abord le rapport complet : si le navigateur n'applique pas le
    // modèle ou si un champ a été raccourci, le joueur n'a qu'à coller.
    let rapport = crate::bug_report::rapport_complet(&report, langue);
    let copied = arboard::Clipboard::new()
        .and_then(|mut c| c.set_text(rapport))
        .map_err(|e| log::warn!("rapport de bug non copié : {e}"))
        .is_ok();
    crate::bug_report::open_in_browser(&url)?;
    log::info!(
        "ticket de bug préparé dans le navigateur ({} caractères)",
        url.len()
    );
    Ok(crate::bug_report::BugReportOpened { truncated, copied })
}

/// Ouvre dans le navigateur le ticket GitHub d'idée prérempli (le joueur le relit et l'envoie lui-même).
#[tauri::command]
pub fn open_idea(
    store: State<'_, crate::settings::SettingsStore>,
    report: crate::bug_report::IdeaReport,
) -> Result<crate::bug_report::BugReportOpened, AppError> {
    let langue = store.get().language;
    let (url, truncated) = crate::bug_report::idea_url(&report, langue)?;
    let texte = crate::bug_report::idee_complete(&report, langue);
    let copied = arboard::Clipboard::new()
        .and_then(|mut c| c.set_text(texte))
        .map_err(|e| log::warn!("idée non copiée : {e}"))
        .is_ok();
    crate::bug_report::open_in_browser(&url)?;
    log::info!("ticket d'idée préparé dans le navigateur");
    Ok(crate::bug_report::BugReportOpened { truncated, copied })
}
