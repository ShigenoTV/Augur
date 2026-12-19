//! Cote seule (Alt+D sans Ctrl+C préalable, demande de Max du 15/12/2026).
//!
//! Jeu (PoE 2 ou PoE 1) au premier plan, un appui sur le raccourci de cote envoie au jeu
//! **un seul** Ctrl+C (l'objet sous le curseur est copié par le jeu), puis l'overlay
//! affiche la cote de cet objet, sans la comparaison Copilot ni la Forge.
//!
//! Règles GGG (https://www.pathofexile.com/developer/docs) : une macro est permise si
//! le joueur la lance lui-même, qu'elle a une seule fonction et ne fait qu'une action
//! qui touche le jeu ; le presse-papier n'est lu qu'une fois par appui. Ici : un appui
//! = un Ctrl+C (copie locale, aucune action serveur) = une lecture = une cote.
//! Jamais de répétition, de minuterie ni de déclenchement automatique.
//!
//! Secours : si la copie échoue (rien sous le curseur, envoi refusé), l'appui cote
//! l'objet déjà affiché dans l'overlay, comme avant.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tauri::{AppHandle, Emitter, Manager};

use crate::{game_window, overlay, shortcuts};

/// Charge : `ParsedItem`. L'objet copié par Alt+D, à coter seul.
pub const EVENT_ITEM_PRICE_CHECK: &str = "augur://item-price-check";

/// Temps laissé au jeu pour remplir le presse-papier après le Ctrl+C envoyé.
const COPY_TIMEOUT: Duration = Duration::from_millis(500);

/// Appui en attente de l'objet copié : échéance en ms (0 = aucun).
#[derive(Default)]
pub struct PendingPriceCheck(AtomicU64);

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

impl PendingPriceCheck {
    fn arm(&self, at: u64) {
        self.0
            .store(at + COPY_TIMEOUT.as_millis() as u64, Ordering::Release);
    }

    /// Un appui attend l'objet copié (le presse-papier est alors surveillé de plus près).
    pub fn is_armed(&self) -> bool {
        self.0.load(Ordering::Acquire) != 0
    }

    /// Prend l'appui en attente s'il n'a pas expiré : un seul objet par appui.
    pub fn take(&self) -> bool {
        self.take_at(now_ms())
    }

    fn take_at(&self, at: u64) -> bool {
        let deadline = self.0.swap(0, Ordering::AcqRel);
        deadline != 0 && at <= deadline
    }
}

/// Appui sur le raccourci de cote.
pub fn requested(app: &AppHandle) {
    let ctl = app.state::<overlay::OverlayCtl>();
    // Curseur sur l'overlay (choix des mods) ou jeu absent : cote de l'objet affiché.
    // PoE 1 aussi (demande de Max du 15/12/2026) : la cote poe.ninja de l'objet, sans le build.
    let copy = game_window::game_is_foreground() && !overlay::cursor_over_overlay(app);
    if !copy {
        if ctl.is_visible() {
            let _ = app.emit_to(overlay::LABEL, shortcuts::EVENT_PRICE_CHECK, ());
        }
        return;
    }
    let pending = app.state::<PendingPriceCheck>();
    pending.arm(now_ms());
    crate::clipboard::wake_watcher();
    if let Err(err) = keys::send_copy() {
        log::warn!("Ctrl+C non envoyé au jeu : {err}");
        fallback(app);
        return;
    }
    // Le jeu n'a rien copié à temps (pas d'objet sous le curseur) : secours.
    let handle = app.clone();
    let _ = std::thread::Builder::new()
        .name("augur-quick-price".into())
        .spawn(move || {
            std::thread::sleep(COPY_TIMEOUT + Duration::from_millis(50));
            if handle
                .state::<PendingPriceCheck>()
                .0
                .swap(0, Ordering::AcqRel)
                != 0
            {
                fallback(&handle);
            }
        });
}

fn fallback(app: &AppHandle) {
    app.state::<PendingPriceCheck>()
        .0
        .store(0, Ordering::Release);
    if app.state::<overlay::OverlayCtl>().is_visible() {
        let _ = app.emit_to(overlay::LABEL, shortcuts::EVENT_PRICE_CHECK, ());
    }
}

/// Touches envoyées pour copier l'objet : (code virtuel, relâchée ?).
///
/// Alt et Maj, tenus pour le raccourci, sont relâchés le temps du Ctrl+C (sinon le jeu
/// verrait Ctrl+Alt+C, la copie détaillée), puis remis. Une touche neutre précède le
/// relâchement d'Alt pour que Windows n'ouvre pas le menu de la fenêtre.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn copy_sequence(alt: bool, shift: bool, ctrl: bool) -> Vec<(u16, bool)> {
    const VK_SHIFT: u16 = 0x10;
    const VK_CONTROL: u16 = 0x11;
    const VK_MENU: u16 = 0x12;
    const VK_C: u16 = 0x43;
    const VK_NEUTRE: u16 = 0xE8;
    let mut keys = Vec::new();
    if alt {
        keys.extend([(VK_NEUTRE, false), (VK_NEUTRE, true), (VK_MENU, true)]);
    }
    if shift {
        keys.push((VK_SHIFT, true));
    }
    if !ctrl {
        keys.push((VK_CONTROL, false));
    }
    keys.extend([(VK_C, false), (VK_C, true)]);
    if !ctrl {
        keys.push((VK_CONTROL, true));
    }
    if shift {
        keys.push((VK_SHIFT, false));
    }
    if alt {
        keys.push((VK_MENU, false));
    }
    keys
}

#[cfg(windows)]
mod keys {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT,
        KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY,
    };

    fn held(vk: i32) -> bool {
        // SAFETY : lecture de l'état d'une touche, sans effet de bord.
        (unsafe { GetAsyncKeyState(vk) } as u16 & 0x8000) != 0
    }

    pub fn send_copy() -> Result<(), String> {
        let inputs: Vec<INPUT> = super::copy_sequence(held(0x12), held(0x10), held(0x11))
            .into_iter()
            .map(|(vk, up)| INPUT {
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
    pub fn send_copy() -> Result<(), String> {
        Err("envoi de touches disponible sous Windows seulement".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_seul_ctrl_c_par_appui() {
        for (alt, shift, ctrl) in [
            (true, false, false),
            (false, false, true),
            (true, true, false),
        ] {
            let seq = copy_sequence(alt, shift, ctrl);
            assert_eq!(seq.iter().filter(|k| **k == (0x43, false)).count(), 1);
            // Chaque touche enfoncée est relâchée (ou remise dans son état d'origine).
            assert_eq!(seq.len() % 2, 0);
        }
    }

    #[test]
    fn alt_relache_pendant_la_copie_puis_remis() {
        let seq = copy_sequence(true, false, false);
        assert_eq!(
            seq,
            vec![
                (0xE8, false),
                (0xE8, true),
                (0x12, true),
                (0x11, false),
                (0x43, false),
                (0x43, true),
                (0x11, true),
                (0x12, false),
            ]
        );
    }

    #[test]
    fn ctrl_deja_tenu_pas_renvoye() {
        assert_eq!(
            copy_sequence(false, false, true),
            vec![(0x43, false), (0x43, true)]
        );
    }

    #[test]
    fn appui_pris_une_fois_et_expire() {
        let p = PendingPriceCheck::default();
        assert!(!p.take_at(1_000));
        p.arm(1_000);
        assert!(p.take_at(1_200));
        assert!(!p.take_at(1_201));
        p.arm(1_000);
        assert!(!p.take_at(1_000 + COPY_TIMEOUT.as_millis() as u64 + 1));
        assert!(!p.is_armed());
        p.arm(1_000);
        assert!(p.is_armed());
    }
}
