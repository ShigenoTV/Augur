//! Nettoyage de l'ancienne session pathofexile.com (`POESESSID`).
//!
//! Les coffres de PoE 1 lisaient un point d'accès non documenté du site avec la
//! session du joueur, gardée dans le Gestionnaire d'identification Windows.
//! Décision de Max du 13/12/2026 : fonction retirée (conditions de GGG). Au
//! lancement, Augur efface l'entrée qu'une version précédente a pu laisser.

/// Nom de l'entrée dans le Gestionnaire d'identification.
#[cfg_attr(not(windows), allow(dead_code))]
const CIBLE: &str = "Augur/PoE1/POESESSID";

/// Efface la session enregistrée par une version précédente, si elle existe.
#[cfg(windows)]
pub fn effacer() {
    use windows::Win32::Security::Credentials::{CRED_TYPE_GENERIC, CredDeleteW};
    use windows::core::HSTRING;

    let cible = HSTRING::from(CIBLE);
    // SAFETY : simple suppression par nom ; une entrée absente n'est pas une erreur.
    let _ = unsafe { CredDeleteW(&cible, CRED_TYPE_GENERIC, None) };
}

#[cfg(not(windows))]
pub fn effacer() {}
