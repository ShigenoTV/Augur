//! Chronos de performance : combien de temps prennent le démarrage, l'overlay
//! après un Ctrl+C, la préparation de Path of Building, un plan Forge, une cote.
//!
//! Chaque mesure est écrite dans le journal de diagnostic (`chrono : <nom> <ms> ms`,
//! lu par le test de démarrage Windows de la CI) et gardée en mémoire pour le
//! résumé du diagnostic (dernière valeur et médiane). Rien ne quitte la machine.

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Mesures gardées par chrono, pour la médiane.
const MAX_MESURES: usize = 50;

/// Noms des chronos, dans l'ordre du résumé.
pub const DEMARRAGE: &str = "démarrage";
pub const OVERLAY: &str = "Ctrl+C → overlay";
pub const POB_PRET: &str = "PoB prêt";
pub const EVALUATION: &str = "évaluation d'un objet";
pub const PLAN_FORGE: &str = "plan Forge";
pub const PLAN_FORGE_POE1: &str = "plan Forge PoE 1";
pub const COTE: &str = "cote";

const ORDRE: [&str; 7] = [
    DEMARRAGE,
    OVERLAY,
    POB_PRET,
    EVALUATION,
    PLAN_FORGE,
    PLAN_FORGE_POE1,
    COTE,
];

/// Au-delà, la copie n'est plus reliée à l'affichage de l'overlay.
const OVERLAY_MAX: Duration = Duration::from_secs(30);

#[derive(Default)]
struct Releves {
    mesures: BTreeMap<&'static str, VecDeque<u64>>,
    /// Instant où le dernier objet copié a été repéré.
    copie: Option<Instant>,
}

fn releves() -> &'static Mutex<Releves> {
    static R: OnceLock<Mutex<Releves>> = OnceLock::new();
    R.get_or_init(Mutex::default)
}

fn lock() -> std::sync::MutexGuard<'static, Releves> {
    releves().lock().unwrap_or_else(|e| e.into_inner())
}

/// Début du processus (appelé au tout début de `run`).
pub fn debut_processus() -> Instant {
    static DEBUT: OnceLock<Instant> = OnceLock::new();
    *DEBUT.get_or_init(Instant::now)
}

/// Note une mesure et l'écrit dans le journal.
pub fn noter(nom: &'static str, duree: Duration) {
    let ms = u64::try_from(duree.as_millis()).unwrap_or(u64::MAX);
    log::info!("chrono : {nom} {ms} ms");
    let mut r = lock();
    let file = r.mesures.entry(nom).or_default();
    if file.len() == MAX_MESURES {
        file.pop_front();
    }
    file.push_back(ms);
}

/// Mesure la durée de `f`.
pub fn mesurer<T>(nom: &'static str, f: impl FnOnce() -> T) -> T {
    let debut = Instant::now();
    let r = f();
    noter(nom, debut.elapsed());
    r
}

/// Un objet copié en jeu vient d'être repéré.
pub fn copie_reperee() {
    lock().copie = Some(Instant::now());
}

/// L'overlay a fini d'afficher l'objet copié : durée depuis la copie.
pub fn overlay_pret() {
    let copie = lock().copie.take();
    if let Some(debut) = copie {
        let d = debut.elapsed();
        if d <= OVERLAY_MAX {
            noter(OVERLAY, d);
        }
    }
}

fn mediane(v: &VecDeque<u64>) -> u64 {
    let mut tri: Vec<u64> = v.iter().copied().collect();
    tri.sort_unstable();
    tri[tri.len() / 2]
}

/// Lignes du résumé : « nom : dernière ms (médiane ms sur n) ».
pub fn resume(en: bool) -> Vec<String> {
    let r = lock();
    ORDRE
        .iter()
        .filter_map(|nom| {
            let v = r.mesures.get(nom).filter(|v| !v.is_empty())?;
            let dernier = *v.back()?;
            Some(if v.len() == 1 {
                format!("  {nom} : {dernier} ms")
            } else if en {
                format!(
                    "  {nom}: {dernier} ms (median {} ms over {})",
                    mediane(v),
                    v.len()
                )
            } else {
                format!(
                    "  {nom} : {dernier} ms (médiane {} ms sur {})",
                    mediane(v),
                    v.len()
                )
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mediane_impaire_et_paire() {
        assert_eq!(mediane(&VecDeque::from(vec![30, 10, 20])), 20);
        assert_eq!(mediane(&VecDeque::from(vec![40, 10, 30, 20])), 30);
    }

    #[test]
    fn noter_garde_les_dernieres_mesures() {
        for i in 0..(MAX_MESURES as u64 + 5) {
            noter(COTE, Duration::from_millis(i));
        }
        let r = lock();
        let v = &r.mesures[COTE];
        assert_eq!(v.len(), MAX_MESURES);
        assert_eq!(*v.back().unwrap(), MAX_MESURES as u64 + 4);
    }

    #[test]
    fn overlay_sans_copie_ne_note_rien() {
        lock().copie = None;
        overlay_pret();
        assert!(!lock().mesures.contains_key(OVERLAY));
    }
}
