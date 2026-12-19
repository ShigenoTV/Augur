//! Commandes de chat sur une touche (« /hideout » sur F5…), comme Exiled Exchange 2.
//! Choix de Max du 18/12/2026.
//!
//! Règles GGG (https://www.pathofexile.com/developer/docs) : une macro est permise si le
//! joueur la lance lui-même, qu'elle a une seule fonction et ne fait qu'une action
//! serveur. Ici : un appui = une commande = un message envoyé au chat. Jamais
//! d'enchaînement de commandes, de répétition ni de minuterie.
//!
//! L'envoi : la commande est mise dans le presse-papier, Augur ouvre le chat (Entrée),
//! colle (Ctrl+V) et valide (Entrée), puis remet l'ancien contenu du presse-papier.
//! Les touches ne sont prises au jeu que lorsqu'il est au premier plan, et aucune
//! n'est attribuée par défaut.
//!
//! `@last` au début (« @last ty ») ou à la fin (« /invite @last ») vise le dernier
//! joueur en message privé : Ctrl+Entrée ouvre le chat déjà adressé à ce joueur.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};

use crate::settings::{ChatCommand, SettingsStore, ShortcutSettings};

/// Nombre de commandes au plus dans Réglages.
pub const MAX_COMMANDS: usize = 12;
/// Longueur maximale d'une commande (le chat du jeu coupe au-delà).
pub const MAX_TEXT: usize = 200;

const PLACEHOLDER_LAST: &str = "@last";
/// Préfixes qui remplacent le canal du chat : pas besoin de vider la ligne avant.
const AUTO_CLEAR: [char; 6] = ['#', '%', '@', '$', '&', '/'];

/// Le presse-papier écrit par Augur n'est pas lu comme un objet copié pendant ce délai.
const IGNORE_CLIPBOARD: Duration = Duration::from_millis(1_500);
/// Temps laissé au jeu pour coller avant de remettre l'ancien presse-papier.
const RESTORE_AFTER: Duration = Duration::from_millis(300);

const VK_SHIFT: u16 = 0x10;
const VK_CONTROL: u16 = 0x11;
const VK_MENU: u16 = 0x12;
const VK_RETURN: u16 = 0x0D;
const VK_HOME: u16 = 0x24;
const VK_DELETE: u16 = 0x2E;
const VK_A: u16 = 0x41;
const VK_V: u16 = 0x56;
const VK_NEUTRE: u16 = 0xE8;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Échéance (ms) jusqu'à laquelle la surveillance du presse-papier ignore les changements.
static IGNORE_UNTIL: AtomicU64 = AtomicU64::new(0);

/// Vrai pendant l'envoi d'une commande : le presse-papier vient d'Augur, pas du jeu.
pub fn clipboard_is_ours() -> bool {
    now_ms() <= IGNORE_UNTIL.load(Ordering::Acquire)
}

/// Ce que l'appui doit coller, et comment ouvrir le chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// Texte mis dans le presse-papier puis collé.
    pub paste: String,
    pub keys: Vec<(u16, bool)>,
}

fn tap(keys: &mut Vec<(u16, bool)>, vk: u16) {
    keys.extend([(vk, false), (vk, true)]);
}

fn with_ctrl(keys: &mut Vec<(u16, bool)>, vk: u16) {
    keys.push((VK_CONTROL, false));
    tap(keys, vk);
    keys.push((VK_CONTROL, true));
}

/// Touches d'une commande : (code virtuel, relâchée ?). `alt`, `shift`, `ctrl` : touches
/// tenues pour le raccourci, relâchées le temps de l'envoi puis remises.
pub fn plan(command: &ChatCommand, alt: bool, shift: bool, ctrl: bool) -> Plan {
    let text = command.text.trim();
    let mut keys = Vec::new();
    if alt {
        // Touche neutre avant de relâcher Alt : Windows n'ouvre pas le menu de la fenêtre.
        keys.extend([(VK_NEUTRE, false), (VK_NEUTRE, true), (VK_MENU, true)]);
    }
    if shift {
        keys.push((VK_SHIFT, true));
    }
    if ctrl {
        keys.push((VK_CONTROL, true));
    }
    let paste;
    if let Some(rest) = text.strip_prefix(PLACEHOLDER_LAST) {
        // « @last ty » : chat ouvert vers le dernier joueur, puis le message.
        paste = rest.trim_start().to_string();
        with_ctrl(&mut keys, VK_RETURN);
    } else if let Some(rest) = text.strip_suffix(PLACEHOLDER_LAST) {
        // « /invite @last » : chat ouvert sur « @Nom », le « @ » retiré, la commande devant.
        paste = rest.to_string();
        with_ctrl(&mut keys, VK_RETURN);
        // Deux fois Début : la première peut servir à prendre le champ (manette).
        tap(&mut keys, VK_HOME);
        tap(&mut keys, VK_HOME);
        tap(&mut keys, VK_DELETE);
    } else {
        paste = text.to_string();
        tap(&mut keys, VK_RETURN);
        if !text.starts_with(AUTO_CLEAR) {
            // Texte sans préfixe de canal : la ligne du chat est vidée avant de coller.
            with_ctrl(&mut keys, VK_A);
        }
    }
    with_ctrl(&mut keys, VK_V);
    if command.send {
        tap(&mut keys, VK_RETURN);
    }
    if ctrl {
        keys.push((VK_CONTROL, false));
    }
    if shift {
        keys.push((VK_SHIFT, false));
    }
    if alt {
        keys.push((VK_MENU, false));
    }
    Plan { paste, keys }
}

/// Vérifie les commandes de Réglages (touches comprises) face aux raccourcis de l'overlay.
pub fn validate(list: &[ChatCommand], overlay: &ShortcutSettings) -> Result<(), String> {
    if list.len() > MAX_COMMANDS {
        return Err(format!("{MAX_COMMANDS} commandes au plus."));
    }
    let mut pris: Vec<(u32, String)> = Vec::new();
    for (texte, nom) in [
        (&overlay.close_overlay, "Fermer l'overlay"),
        (&overlay.upgrade_search, "Chercher un meilleur objet"),
        (&overlay.price_check, "Coter l'objet survolé"),
    ] {
        if let Ok(s) = crate::shortcuts::parse(texte) {
            pris.push((s.id, nom.to_string()));
        }
    }
    for c in list {
        let text = c.text.trim();
        if text.is_empty() {
            return Err("Une commande est vide.".into());
        }
        if text.chars().count() > MAX_TEXT || text.contains(['\n', '\r']) {
            return Err(format!(
                "« {text} » : une seule ligne de {MAX_TEXT} caractères au plus."
            ));
        }
        let hotkey = c.hotkey.trim();
        if hotkey.is_empty() {
            continue;
        }
        let s = crate::shortcuts::parse(hotkey)?;
        if let Some((_, nom)) = pris.iter().find(|(id, _)| *id == s.id) {
            return Err(format!("« {hotkey} » sert déjà à « {nom} »."));
        }
        pris.push((s.id, text.to_string()));
    }
    Ok(())
}

/// La touche de la calculatrice ne sert pas aussi à une commande de chat. Vérifié à
/// l'enregistrement seulement : une commande déjà sur cette touche (réglages d'avant la
/// calculatrice) reste prioritaire, et la calculatrice ne prend alors pas la touche.
pub fn validate_calculator(list: &[ChatCommand], overlay: &ShortcutSettings) -> Result<(), String> {
    let Ok(calc) = crate::shortcuts::parse(overlay.calculator.trim()) else {
        return Ok(());
    };
    match list
        .iter()
        .find(|c| crate::shortcuts::parse(c.hotkey.trim()).is_ok_and(|s| s.id == calc.id))
    {
        Some(c) => Err(format!(
            "« {} » sert déjà à la calculatrice.",
            c.hotkey.trim()
        )),
        None => Ok(()),
    }
}

/// Vrai si une commande de chat a déjà cette touche.
pub fn uses_key(app: &AppHandle, id: u32) -> bool {
    find(app, id).is_some()
}

/// Commande liée à un raccourci, si le jeu est au premier plan.
fn find(app: &AppHandle, id: u32) -> Option<ChatCommand> {
    app.state::<SettingsStore>()
        .get()
        .chat_commands
        .into_iter()
        .find(|c| {
            crate::shortcuts::parse(&c.hotkey)
                .map(|s| s.id == id)
                .unwrap_or(false)
        })
}

/// Raccourci pressé : vrai s'il appartient à une commande de chat (envoyée une fois).
pub fn handle(app: &AppHandle, id: u32) -> bool {
    let Some(command) = find(app, id) else {
        return false;
    };
    if !crate::game_window::game_is_foreground() {
        return true;
    }
    let spawned = std::thread::Builder::new()
        .name("augur-chat-command".into())
        .spawn(move || {
            if let Err(err) = send(&command) {
                log::warn!("commande de chat non envoyée : {err}");
            }
        });
    if let Err(err) = spawned {
        log::warn!("commande de chat non envoyée : {err}");
    }
    true
}

fn send(command: &ChatCommand) -> Result<(), String> {
    let mut clipboard = arboard::Clipboard::new().map_err(|e| e.to_string())?;
    let previous = clipboard.get_text().ok();
    let (alt, shift, ctrl) = keys::held();
    let plan = plan(command, alt, shift, ctrl);
    IGNORE_UNTIL.store(
        now_ms() + IGNORE_CLIPBOARD.as_millis() as u64,
        Ordering::Release,
    );
    clipboard
        .set_text(plan.paste.clone())
        .map_err(|e| e.to_string())?;
    let sent = keys::send(&plan.keys);
    std::thread::sleep(RESTORE_AFTER);
    if let Some(text) = previous {
        IGNORE_UNTIL.store(
            now_ms() + IGNORE_CLIPBOARD.as_millis() as u64,
            Ordering::Release,
        );
        let _ = clipboard.set_text(text);
    }
    sent
}

/// Touches de commandes actuellement prises au jeu.
#[derive(Default)]
pub struct ChatKeys(Mutex<Vec<Shortcut>>);

/// Prend les touches des commandes quand le jeu est au premier plan, les rend sinon
/// (F5 reste libre dans les autres applis). Appelé avec le suivi du raccourci de cote.
pub fn sync(app: &AppHandle) {
    let wanted = crate::game_window::game_is_foreground();
    let settings = app.state::<SettingsStore>().get();
    let voulues: Vec<Shortcut> =
        if wanted && validate(&settings.chat_commands, &settings.shortcuts).is_ok() {
            settings
                .chat_commands
                .iter()
                .filter_map(|c| crate::shortcuts::parse(&c.hotkey).ok())
                .collect()
        } else {
            Vec::new()
        };
    let state = app.state::<ChatKeys>();
    let mut held = state.0.lock().unwrap_or_else(|e| e.into_inner());
    held.retain(|s| {
        let garder = voulues.iter().any(|v| v.id == s.id);
        if !garder {
            let _ = app.global_shortcut().unregister(*s);
        }
        garder
    });
    for s in voulues {
        if held.iter().any(|h| h.id == s.id) {
            continue;
        }
        match app.global_shortcut().register(s) {
            Ok(()) => held.push(s),
            Err(err) => log::warn!("raccourci de commande {s:?} indisponible : {err}"),
        }
    }
}

#[cfg(windows)]
mod keys {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT,
        KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY,
    };

    fn down(vk: i32) -> bool {
        // SAFETY : lecture de l'état d'une touche, sans effet de bord.
        (unsafe { GetAsyncKeyState(vk) } as u16 & 0x8000) != 0
    }

    pub fn held() -> (bool, bool, bool) {
        (down(0x12), down(0x10), down(0x11))
    }

    pub fn send(keys: &[(u16, bool)]) -> Result<(), String> {
        let inputs: Vec<INPUT> = keys
            .iter()
            .map(|&(vk, up)| INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VIRTUAL_KEY(vk),
                        wScan: 0,
                        dwFlags: if up {
                            KEYEVENTF_KEYUP
                        } else {
                            KEYBD_EVENT_FLAGS(0)
                        },
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            })
            .collect();
        // SAFETY : tableau local d'entrées clavier valides, taille d'un INPUT exacte.
        let sent = unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
        if sent as usize == inputs.len() {
            Ok(())
        } else {
            Err(format!(
                "{sent}/{} touches acceptées par Windows",
                inputs.len()
            ))
        }
    }
}

#[cfg(not(windows))]
mod keys {
    pub fn held() -> (bool, bool, bool) {
        (false, false, false)
    }

    pub fn send(_keys: &[(u16, bool)]) -> Result<(), String> {
        Err("envoi de touches disponible sous Windows seulement".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cmd(text: &str, hotkey: &str) -> ChatCommand {
        ChatCommand {
            text: text.into(),
            hotkey: hotkey.into(),
            send: true,
        }
    }

    fn entrees(keys: &[(u16, bool)]) -> usize {
        keys.iter().filter(|k| **k == (VK_RETURN, false)).count()
    }

    #[test]
    fn hideout_ouvre_colle_et_envoie_une_fois() {
        let p = plan(&cmd("/hideout", "F5"), false, false, false);
        assert_eq!(p.paste, "/hideout");
        assert_eq!(
            p.keys,
            vec![
                (VK_RETURN, false),
                (VK_RETURN, true),
                (VK_CONTROL, false),
                (VK_V, false),
                (VK_V, true),
                (VK_CONTROL, true),
                (VK_RETURN, false),
                (VK_RETURN, true),
            ]
        );
    }

    #[test]
    fn un_seul_message_par_appui() {
        for text in ["/hideout", "salut", "@last ty", "/invite @last"] {
            let p = plan(&cmd(text, "F5"), true, true, true);
            // Un collage, au plus deux Entrée (ouvrir + envoyer), touches équilibrées.
            assert_eq!(p.keys.iter().filter(|k| **k == (VK_V, false)).count(), 1);
            assert_eq!(entrees(&p.keys), 2, "{text}");
            assert_eq!(p.keys.len() % 2, 0, "{text}");
        }
    }

    #[test]
    fn sans_envoi_le_texte_reste_dans_le_chat() {
        let mut c = cmd("/whois ", "F6");
        c.send = false;
        let p = plan(&c, false, false, false);
        assert_eq!(entrees(&p.keys), 1);
        assert_eq!(*p.keys.last().unwrap(), (VK_CONTROL, true));
    }

    #[test]
    fn texte_libre_vide_la_ligne_avant() {
        let p = plan(&cmd("gg", "F6"), false, false, false);
        assert!(p.keys.contains(&(VK_A, false)));
        let p = plan(&cmd("/exit", "F9"), false, false, false);
        assert!(!p.keys.contains(&(VK_A, false)));
    }

    #[test]
    fn at_last_au_debut_et_a_la_fin() {
        let p = plan(&cmd("@last ty", ""), false, false, false);
        assert_eq!(p.paste, "ty");
        assert_eq!(
            &p.keys[..4],
            &[
                (VK_CONTROL, false),
                (VK_RETURN, false),
                (VK_RETURN, true),
                (VK_CONTROL, true)
            ]
        );
        let p = plan(&cmd("/invite @last", ""), false, false, false);
        assert_eq!(p.paste, "/invite ");
        assert!(p.keys.contains(&(VK_DELETE, false)));
        assert_eq!(p.keys.iter().filter(|k| **k == (VK_HOME, false)).count(), 2);
    }

    #[test]
    fn modificateurs_relaches_puis_remis() {
        let p = plan(&cmd("/hideout", "Ctrl+Alt+H"), true, false, true);
        assert_eq!(
            &p.keys[..4],
            &[
                (VK_NEUTRE, false),
                (VK_NEUTRE, true),
                (VK_MENU, true),
                (VK_CONTROL, true)
            ]
        );
        let n = p.keys.len();
        assert_eq!(&p.keys[n - 2..], &[(VK_CONTROL, false), (VK_MENU, false)]);
    }

    #[test]
    fn validation() {
        let overlay = ShortcutSettings::default();
        assert!(validate(&crate::settings::chat_commands_par_defaut(), &overlay).is_ok());
        assert!(validate(&[cmd("/hideout", "F5"), cmd("/exit", "F9")], &overlay).is_ok());
        // Deux fois la même touche, ou celle de la cote.
        assert!(validate(&[cmd("/hideout", "F5"), cmd("/exit", "f5")], &overlay).is_err());
        assert!(validate(&[cmd("/hideout", "Ctrl+D")], &overlay).is_err());
        assert!(validate(&[cmd("/hideout", "Escape")], &overlay).is_err());
        // Touches du jeu, lettre seule, texte vide ou sur deux lignes.
        assert!(validate(&[cmd("/hideout", "Ctrl+C")], &overlay).is_err());
        assert!(validate(&[cmd("/hideout", "H")], &overlay).is_err());
        assert!(validate(&[cmd("  ", "")], &overlay).is_err());
        assert!(validate(&[cmd("/a\n/b", "")], &overlay).is_err());
        assert!(validate(&[cmd(&"x".repeat(MAX_TEXT + 1), "")], &overlay).is_err());
        let trop: Vec<_> = (0..=MAX_COMMANDS)
            .map(|i| cmd(&format!("/{i}"), ""))
            .collect();
        assert!(validate(&trop, &overlay).is_err());
    }

    #[test]
    fn touche_de_la_calculatrice() {
        let mut overlay = ShortcutSettings::default();
        assert!(validate_calculator(&[cmd("/hideout", "F5")], &overlay).is_ok());
        assert!(validate_calculator(&[cmd("/hideout", "alt+KeyC")], &overlay).is_err());
        overlay.calculator = String::new();
        assert!(validate_calculator(&[cmd("/hideout", "Alt+C")], &overlay).is_ok());
    }
}
