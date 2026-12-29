//! « Cet objet est-il mieux que le mien ? » pour PoE 2 avec Path of Building
//! PoE 2 embarqué (crate `pob-poe2`) ; le moteur d'Augur (`evaluation`) prend le
//! relais tant que PoB n'est pas prêt, ou quand il ne comprend pas l'objet.
//!
//! PoB démarre en tâche de fond (quelques secondes) dès qu'un build PoE 2 est
//! importé ou que l'appli démarre avec un build PoE 2 enregistré. Ensuite chaque
//! comparaison prend quelques dizaines de millisecondes, et les dernières sont
//! gardées : recopier le même objet avec le même build s'affiche tout de suite.

use std::collections::VecDeque;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Mutex, OnceLock};

use pob_poe2::{Comparaison, Emplacement, ErreurPob, Moteur, Resume};
use tauri::{AppHandle, Manager};

use crate::character::CharacterState;
use crate::contracts::{Element, ItemDelta, ParsedItem, ResistanceDelta, StatDelta, SupportLevel};

#[derive(Default)]
pub struct Poe2Calc {
    moteur: OnceLock<Moteur>,
    /// Dernières comparaisons (empreinte du build, de la compétence et de l'objet).
    cache: Mutex<VecDeque<(u64, ItemDelta)>>,
}

/// Comparaisons gardées en mémoire.
const MAX_CACHE: usize = 32;

fn empreinte(xml: &str, choix: Option<&pob_poe2::Choix>, texte: &str) -> u64 {
    let mut h = DefaultHasher::new();
    xml.hash(&mut h);
    choix.map(|c| (c.groupe, c.ids.clone())).hash(&mut h);
    texte.hash(&mut h);
    h.finish()
}

impl Poe2Calc {
    fn en_cache(&self, cle: u64) -> Option<ItemDelta> {
        let cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        cache
            .iter()
            .find(|(k, _)| *k == cle)
            .map(|(_, d)| d.clone())
    }

    fn garder(&self, cle: u64, d: &ItemDelta) {
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        if cache.len() == MAX_CACHE {
            cache.pop_front();
        }
        cache.push_back((cle, d.clone()));
    }
}

impl Poe2Calc {
    fn moteur(&self, app: &AppHandle) -> &Moteur {
        self.moteur.get_or_init(|| {
            let cache = app
                .path()
                .app_local_data_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("augur"))
                .join("pob-poe2");
            log::info!(
                "démarrage de Path of Building PoE 2 ({})",
                pob_poe2::VERSION.trim()
            );
            Moteur::demarrer(cache)
        })
    }
}

/// Charge le build PoE 2 importé dans PoB s'il ne l'est pas déjà. Bloquant.
fn assurer_build(app: &AppHandle) -> Result<(), ErreurPob> {
    let etat = app.state::<CharacterState>();
    let xml = etat.poe2_xml().ok_or(ErreurPob::SansBuild)?;
    let choix = etat.poe2_choix();
    let debut = std::time::Instant::now();
    let moteur = app.state::<Poe2Calc>().inner().moteur(app);
    if !moteur.est_charge(&xml, choix.as_ref()) {
        let info = moteur.charger(&xml, choix)?;
        crate::chrono::noter(crate::chrono::POB_PRET, debut.elapsed());
        log::info!(
            "build PoE 2 chargé dans PoB : {} {}, {}",
            info.ascendancy
                .as_deref()
                .or(info.class_name.as_deref())
                .unwrap_or("?"),
            info.level.unwrap_or(0),
            info.main_skill
                .as_deref()
                .unwrap_or("sans compétence principale")
        );
    }
    Ok(())
}

/// Prépare PoB en tâche de fond (au démarrage ou après un import PoE 2).
pub fn prechauffer(app: &AppHandle) {
    if app.state::<CharacterState>().poe2_xml().is_none() {
        return;
    }
    let h = app.clone();
    let _ = std::thread::Builder::new()
        .name("pob-poe2-prechauffe".into())
        .spawn(move || {
            if let Err(e) = assurer_build(&h) {
                log::warn!("Path of Building PoE 2 : {e}");
            }
        });
}

fn resistances(avant: &Resume, apres: &Resume) -> Vec<ResistanceDelta> {
    [
        (
            Element::Fire,
            avant.resistances.fire,
            apres.resistances.fire,
        ),
        (
            Element::Cold,
            avant.resistances.cold,
            apres.resistances.cold,
        ),
        (
            Element::Lightning,
            avant.resistances.lightning,
            apres.resistances.lightning,
        ),
        (
            Element::Chaos,
            avant.resistances.chaos,
            apres.resistances.chaos,
        ),
    ]
    .into_iter()
    .map(|(element, a, b)| ResistanceDelta {
        element,
        before: a.value.floor(),
        after: b.value.floor(),
        cap: b.cap.floor(),
    })
    .collect()
}

/// Emplacement de base (« Weapon 1 Swap » → « Weapon 1 ») et jeu d'armes.
fn emplacement_de_base(slot: &str) -> (&str, Option<u8>) {
    for (suffixe, jeu) in [(" Swap", 2), (" Set 3", 3)] {
        if let Some(base) = slot.strip_suffix(suffixe) {
            return (base, Some(jeu));
        }
    }
    let arme = matches!(slot, "Weapon 1" | "Weapon 2");
    (slot, arme.then_some(1))
}

fn delta(c: &Comparaison, e: &Emplacement, skill: Option<String>) -> ItemDelta {
    let (base, weapon_set) = emplacement_de_base(&e.slot);
    ItemDelta {
        slot: crate::evaluation::slot_id(base),
        equipped_name: e.equipped.clone(),
        weapon_set,
        // Calcul de Path of Building lui-même : aucune approximation d'Augur.
        support: SupportLevel::Verified,
        skill,
        dps: StatDelta {
            before: c.before.dps(),
            after: e.after.dps(),
        },
        ehp: StatDelta {
            before: c.before.ehp,
            after: e.after.ehp,
        },
        resistances: resistances(&c.before, &e.after),
        spirit: None,
        mechanics: Vec::new(),
        compute_ms: c.compute_ms,
    }
}

/// Comparaison par Path of Building, si le build importé y est déjà chargé.
/// `None` : PoB pas encore prêt (il démarre en tâche de fond), objet non compris
/// ou sans emplacement ; le moteur d'Augur prend alors le relais.
pub fn evaluer(app: &AppHandle, item: &ParsedItem) -> Option<ItemDelta> {
    let etat = app.state::<CharacterState>();
    let xml = etat.poe2_xml()?;
    let choix = etat.poe2_choix();
    let calc = app.state::<Poe2Calc>();
    let moteur = calc.inner().moteur(app);
    if !moteur.est_charge(&xml, choix.as_ref()) {
        prechauffer(app);
        return None;
    }
    if item.raw_text.trim().is_empty() {
        return None;
    }
    let cle = empreinte(&xml, choix.as_ref(), &item.raw_text);
    if let Some(d) = calc.en_cache(cle) {
        return Some(d);
    }
    match moteur.comparer(&item.raw_text) {
        Ok(c) => {
            let skill = moteur.info().and_then(|i| i.main_skill);
            let d = c.meilleur().map(|e| delta(&c, e, skill))?;
            calc.garder(cle, &d);
            Some(d)
        }
        Err(e) => {
            log::info!("Path of Building PoE 2 : {e} ; moteur d'Augur à la place");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empreinte_change_avec_le_build_et_l_objet() {
        let a = empreinte("<build/>", None, "Item Class: Rings");
        assert_eq!(a, empreinte("<build/>", None, "Item Class: Rings"));
        assert_ne!(a, empreinte("<build2/>", None, "Item Class: Rings"));
        assert_ne!(a, empreinte("<build/>", None, "Item Class: Amulets"));
        let choix = pob_poe2::Choix {
            groupe: 1,
            ids: vec![],
        };
        assert_ne!(a, empreinte("<build/>", Some(&choix), "Item Class: Rings"));
    }

    #[test]
    fn emplacements_des_jeux_d_armes() {
        assert_eq!(emplacement_de_base("Weapon 1 Swap"), ("Weapon 1", Some(2)));
        assert_eq!(emplacement_de_base("Weapon 2 Set 3"), ("Weapon 2", Some(3)));
        assert_eq!(emplacement_de_base("Weapon 2"), ("Weapon 2", Some(1)));
        assert_eq!(emplacement_de_base("Ring 2"), ("Ring 2", None));
    }
}
