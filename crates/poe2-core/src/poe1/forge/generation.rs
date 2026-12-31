//! Craft généré depuis la cible pour PoE 1 (lot D de l'idée de Max du 28/12/2026).
//!
//! Même démarche que pour PoE 2 ([`crate::forge::generation`]) : l'objet de la cible en entier,
//! depuis une base neuve (celle de la cible, une autre de la même classe) ou un objet copié, avec le
//! contrôle de la cible (mods hors base, qui s'excluent, trop de préfixes ou de suffixes, tier
//! plafonné par le niveau d'objet). Différences : coûts en Chaos, influence de l'objet de la cible
//! reprise, tiers d'Essence et d'établi écartés (sans poids), gain par Path of Building PoE 1
//! (fourni par l'appli via `essayer`, appelé à la suite une fois les plans faits).

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};

use rayon::prelude::*;
use serde::Serialize;

use super::donnees::{BaseVue, bases, construire_pool};
use super::proposition::{
    ErreurPropositionPoe1, GainPoe1, base_de, chance_budget, influence, objet_pob_copie,
    palier_vise, voulu,
};
use super::{DemandePoe1, planifier};
use crate::cible::{SEUIL_ATTEINT, explicites};
use crate::forge::generation::{
    ALLEGEES, CHANCE_MINIMALE, Depart, ModEcarte, ModGenere, RaisonEcart, Retenu, controler,
};
use crate::forge::moteur::Slot;
use crate::forge::proposition::{
    ILVL_SUPPOSE, bornes, ilvl, minimum, rarete, reconnaitre, valeurs,
};
use crate::forge::suivi::gabarit;
use crate::pob::BuildPob;

/// L'objet complet, ou une version à un mod de moins (coûts en Chaos).
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VariantePoe1 {
    pub mods: Vec<usize>,
    pub sans: Vec<String>,
    pub cout_moyen: f64,
    pub cout_median: Option<f64>,
    pub cout_p90: Option<f64>,
    pub chance_budget: Option<f64>,
    pub gain_dps: Option<f64>,
    pub gain_ehp: Option<f64>,
    pub gain: Option<f64>,
    pub premiere_etape: Option<String>,
    /// Demande de la Forge PoE 1 : « Suivre dans la Forge » la relance telle quelle.
    pub demande: DemandePoe1,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerationPoe1 {
    pub emplacement: String,
    pub objet: String,
    pub base: String,
    pub base_id: String,
    pub classe: String,
    pub depuis_objet: bool,
    pub ilvl: u32,
    pub ilvl_suppose: bool,
    /// Influence de l'objet de la cible (« Shaper », « Hunter+Shaper »).
    pub influence: Option<String>,
    pub budget: f64,
    pub mods: Vec<ModGenere>,
    pub ecartes: Vec<ModEcarte>,
    pub realiste: bool,
    pub complet: Option<VariantePoe1>,
    pub allegees: Vec<VariantePoe1>,
    pub porte: Option<String>,
    /// Path of Building n'a pas pu essayer certains objets obtenus.
    pub gain_inconnu: bool,
}

/// Un plan fait, avant l'essai dans PoB.
struct Planifie {
    mods: Vec<usize>,
    plan: super::solveur::PlanPoe1,
    demande: DemandePoe1,
    texte_apres: String,
}

/// Génère le craft de l'objet de la cible à `emplacement` (voir le module). `prix` : prix des
/// monnaies en Chaos. `essayer` : gain de l'objet obtenu (texte PoB) à cet emplacement, `None` si
/// PoB n'a pas pu le calculer ; n'est appelé que si un objet est porté (`actuel`).
#[allow(clippy::too_many_arguments)]
pub fn generer(
    actuel: Option<&BuildPob>,
    cible: &BuildPob,
    emplacement: &str,
    budget: f64,
    ilvl_choisi: Option<u32>,
    depart: &Depart,
    prix: &BTreeMap<String, f64>,
    annuler: &AtomicBool,
    mut essayer: impl FnMut(&str) -> Option<GainPoe1>,
) -> Result<GenerationPoe1, ErreurPropositionPoe1> {
    let o = cible
        .objet(emplacement)
        .ok_or(ErreurPropositionPoe1::PasDeCible)?;
    let objet_cible =
        crate::cible::objet_cible(cible, emplacement).ok_or(ErreurPropositionPoe1::PasDeCible)?;
    if let Some(nom) = objet_cible.unique {
        return Err(ErreurPropositionPoe1::CibleUnique(nom));
    }
    let r = rarete(o).ok_or_else(|| {
        ErreurPropositionPoe1::NonCraftable(
            o.rarete
                .clone()
                .unwrap_or_else(|| "rareté inconnue".into())
                .to_lowercase(),
        )
    })?;
    if prix.len() <= 1 {
        return Err(ErreurPropositionPoe1::SansPrix);
    }
    let base_cible: Option<BaseVue> = base_de(o, r).ok();
    let (base, ilvl_depart, texte_depart): (BaseVue, Option<u32>, Option<String>) = match depart {
        Depart::BaseCible => (
            base_cible.clone().ok_or_else(|| {
                ErreurPropositionPoe1::BaseInconnue(
                    o.base.clone().or_else(|| o.nom.clone()).unwrap_or_default(),
                )
            })?,
            None,
            None,
        ),
        Depart::Base(id) => (
            bases()?
                .into_iter()
                .find(|b| &b.id == id)
                .ok_or_else(|| ErreurPropositionPoe1::BaseInconnue(id.clone()))?,
            None,
            None,
        ),
        Depart::Objet(texte) => {
            let copie = objet_pob_copie(texte, emplacement)?;
            let rc = rarete(&copie).unwrap_or(r);
            (base_de(&copie, rc)?, ilvl(&copie), Some(texte.clone()))
        }
    };
    if let Some(bc) = &base_cible
        && bc.classe != base.classe
    {
        return Err(ErreurPropositionPoe1::Copie(format!(
            "la base {} n'est pas de la même classe que l'objet de la cible ({})",
            base.nom, bc.nom
        )));
    }
    let (ilvl, ilvl_suppose) = match ilvl_choisi
        .filter(|n| (1..=100).contains(n))
        .or(ilvl_depart)
    {
        Some(n) => (n, false),
        None => match ilvl(o) {
            Some(n) => (n, false),
            None => (ILVL_SUPPOSE, true),
        },
    };
    // Influence de la cible, si la base choisie la connaît.
    let influence = base_cible
        .as_ref()
        .and_then(|bc| influence(o, bc))
        .filter(|i| i.split('+').all(|x| base.influences.iter().any(|b| b == x)));
    let pb = construire_pool(&base.id, ilvl, influence.as_deref())?;
    let pool = &pb.pool;
    let gabarits: Vec<Vec<String>> = pool
        .affixes
        .iter()
        .map(|a| a.text.lines().map(gabarit).collect())
        .collect();

    // Mods de la cible, puis contrôle (règles de PoE 2).
    let (rc, inconnues) = reconnaitre(pool, &gabarits, &objet_cible.lignes);
    let mut ecartes: Vec<ModEcarte> = inconnues
        .iter()
        .map(|&i| ModEcarte {
            cible: objet_cible.lignes[i].clone(),
            raison: RaisonEcart::HorsBase,
        })
        .collect();
    let mut candidats = Vec::new();
    let mut vises: Vec<(String, String)> = Vec::new();
    for m in &rc {
        let a = &pool.affixes[m.idx];
        let texte = objet_cible.lignes[m.lignes.clone()].join(" / ");
        let vals: Vec<f64> = objet_cible.lignes[m.lignes.clone()]
            .iter()
            .flat_map(|l| valeurs(l))
            .collect();
        match palier_vise(pool, a, &vals, ilvl) {
            Some(v) => {
                vises.push((texte.clone(), v.text.clone()));
                candidats.push(Retenu {
                    affixe: m.idx,
                    max_tier: v.tier,
                    texte,
                });
            }
            None => ecartes.push(ModEcarte {
                cible: texte,
                raison: RaisonEcart::HorsBase,
            }),
        }
    }
    let retenus = controler(pool, candidats, &mut ecartes);
    if retenus.is_empty() {
        return Err(ErreurPropositionPoe1::RienACrafter);
    }
    let mods: Vec<ModGenere> = retenus
        .iter()
        .map(|r| {
            let a = &pool.affixes[r.affixe];
            let vise = vises
                .iter()
                .find(|(t, _)| t == &r.texte)
                .map_or(a.text.as_str(), |(_, v)| v.as_str());
            let v = objet_cible
                .lignes
                .iter()
                .find(|l| r.texte.starts_with(l.as_str()))
                .map(|l| valeurs(l))
                .unwrap_or_default();
            let haut = bornes(vise).first().map_or(0.0, |(_, hi)| *hi);
            ModGenere {
                cible: r.texte.clone(),
                minimum: vise.lines().map(minimum).collect::<Vec<_>>().join(" / "),
                prefixe: a.slot == Slot::Prefix,
                plafonne: v
                    .first()
                    .is_some_and(|&x| x > 0.0 && haut < SEUIL_ATTEINT * x),
            }
        })
        .collect();
    let realiste = ecartes.is_empty() && !mods.iter().any(|m| m.plafonne);

    let tous: Vec<usize> = (0..retenus.len()).collect();
    let mut ensembles = vec![tous.clone()];
    if retenus.len() >= 2 {
        ensembles
            .extend((0..retenus.len()).map(|k| tous.iter().copied().filter(|&j| j != k).collect()));
    }

    // Texte PoB de l'objet obtenu : en-tête et implicites de la cible, mods visés à leur borne basse.
    let toutes: Vec<&str> = o.texte.lines().collect();
    let decalage = toutes
        .iter()
        .position(|l| l.starts_with("Implicits:"))
        .map_or(0, |i| i + 1);
    let expl = explicites(o);
    let porte = actuel.and_then(|a| a.objet(emplacement));

    let planifier_ensemble = |s: &Vec<usize>| -> Option<Planifie> {
        if annuler.load(Ordering::Relaxed) {
            return None;
        }
        let demande = DemandePoe1 {
            base_id: base.id.clone(),
            ilvl,
            influence: influence.clone(),
            voulus: s
                .iter()
                .map(|&k| voulu(&pool.affixes[retenus[k].affixe], retenus[k].max_tier))
                .collect(),
            prix: prix.clone(),
            objet_depart: texte_depart.clone(),
            eldritch: None,
            sans_influence: false,
            brins: 0,
            stock: None,
        };
        let plan = planifier(&demande).ok()?.plan?;
        if !plan.cout_moyen.is_finite() {
            return None;
        }
        let mut apres: Vec<String> = toutes
            .iter()
            .enumerate()
            .filter(|(i, _)| !expl.iter().any(|(j, _)| j + decalage == *i))
            .map(|(_, l)| (*l).to_string())
            .collect();
        apres.extend(s.iter().flat_map(|&k| {
            mods[k]
                .minimum
                .split(" / ")
                .map(str::to_string)
                .collect::<Vec<_>>()
        }));
        Some(Planifie {
            mods: s.clone(),
            plan,
            demande,
            texte_apres: apres.join("\n"),
        })
    };
    let mut gain_inconnu = false;
    let mut finir = |p: Planifie| -> VariantePoe1 {
        let gain = if porte.is_some() {
            let g = essayer(&p.texte_apres);
            gain_inconnu |= g.is_none();
            g
        } else {
            None
        };
        let sim = p.plan.simulation.as_ref();
        let premiere_etape = p
            .plan
            .etapes
            .iter()
            .find(|e| e.id == p.plan.racine)
            .map(|e| e.action.clone())
            .or_else(|| (!p.plan.depart.is_empty()).then(|| p.plan.depart.clone()));
        VariantePoe1 {
            sans: (0..retenus.len())
                .filter(|k| !p.mods.contains(k))
                .map(|k| mods[k].cible.clone())
                .collect(),
            mods: p.mods,
            cout_moyen: p.plan.cout_moyen,
            cout_median: sim.map(|s| s.mediane),
            cout_p90: sim.map(|s| s.p90),
            chance_budget: sim.map(|s| chance_budget(s, budget)),
            gain_dps: gain.and_then(|g| g.dps),
            gain_ehp: gain.map(|g| g.ehp),
            gain: gain.map(|g| g.total()),
            premiere_etape,
            demande: p.demande,
        }
    };
    let chance = |v: &VariantePoe1| {
        v.chance_budget.unwrap_or(if v.cout_moyen <= budget {
            CHANCE_MINIMALE
        } else {
            0.0
        })
    };

    let complet = planifier_ensemble(&ensembles[0]).map(&mut finir);
    let complet_tient = complet
        .as_ref()
        .is_some_and(|v| chance(v) >= CHANCE_MINIMALE);
    let planifies: Vec<Option<Planifie>> = if complet_tient {
        Vec::new()
    } else {
        ensembles[1..].par_iter().map(planifier_ensemble).collect()
    };
    if annuler.load(Ordering::Relaxed) {
        return Err(ErreurPropositionPoe1::Interrompu);
    }
    let mut allegees: Vec<VariantePoe1> = planifies
        .into_iter()
        .flatten()
        .map(&mut finir)
        .filter(|v| chance(v) >= CHANCE_MINIMALE)
        .collect();
    allegees.sort_by(|a, b| {
        b.gain
            .unwrap_or(0.0)
            .total_cmp(&a.gain.unwrap_or(0.0))
            .then(a.cout_moyen.total_cmp(&b.cout_moyen))
    });
    allegees.truncate(ALLEGEES);

    Ok(GenerationPoe1 {
        emplacement: emplacement.to_string(),
        objet: o.nom.clone().unwrap_or_else(|| base.nom.clone()),
        base: base.nom,
        base_id: base.id,
        classe: base.classe,
        depuis_objet: texte_depart.is_some(),
        ilvl,
        ilvl_suppose,
        influence,
        budget,
        mods,
        ecartes,
        realiste,
        complet,
        allegees,
        porte: porte.map(|p| p.nom.clone().or_else(|| p.base.clone()).unwrap_or_default()),
        gain_inconnu,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pob;

    fn build(objets: &[(&str, &str)]) -> BuildPob {
        let items: String = objets
            .iter()
            .enumerate()
            .map(|(i, (_, t))| format!("<Item id=\"{}\">{t}</Item>", i + 1))
            .collect();
        let slots: String = objets
            .iter()
            .enumerate()
            .map(|(i, (s, _))| format!("<Slot name=\"{s}\" itemId=\"{}\"/>", i + 1))
            .collect();
        let xml = format!(
            r#"<PathOfBuilding><Build level="90" className="Marauder" ascendClassName="None" mainSocketGroup="1"><PlayerStat stat="Life" value="4000"/></Build>
<Skills activeSkillSet="1"><SkillSet id="1"><Skill enabled="true"><Gem nameSpec="Cyclone" skillId="Cyclone" level="20"/></Skill></SkillSet></Skills>
<Items activeItemSet="1">{items}<ItemSet id="1">{slots}</ItemSet></Items></PathOfBuilding>"#
        );
        pob::importer_poe1(&pob::encoder(&xml)).unwrap()
    }

    pub(super) const PORTE: &str = "Rarity: RARE\nGrim Veil\nEternal Burgonet\nItem Level: 84\nImplicits: 0\n+75 to maximum Life\n+32% to Fire Resistance\n";
    pub(super) const CIBLE: &str = "Rarity: RARE\nDread Crown\nEternal Burgonet\nItem Level: 84\nImplicits: 0\n+95 to maximum Life\n+44% to Fire Resistance\n+44% to Cold Resistance\n";

    pub(super) fn prix() -> BTreeMap<String, f64> {
        [
            ("Chaos Orb", 1.0),
            ("Orb of Alchemy", 0.1),
            ("Orb of Transmutation", 0.05),
            ("Orb of Alteration", 0.1),
            ("Orb of Augmentation", 0.05),
            ("Regal Orb", 0.5),
            ("Exalted Orb", 15.0),
            ("Orb of Annulment", 3.0),
            ("Orb of Scouring", 0.4),
            ("Divine Orb", 150.0),
        ]
        .into_iter()
        .map(|(n, p)| (n.to_string(), p))
        .collect()
    }

    #[test]
    fn genere_l_objet_complet_poe1() {
        let actuel = build(&[("Helmet", PORTE)]);
        let cible = build(&[("Helmet", CIBLE)]);
        let mut essais = 0;
        let g = generer(
            Some(&actuel),
            &cible,
            "Helmet",
            100_000.0,
            None,
            &Depart::BaseCible,
            &prix(),
            &AtomicBool::new(false),
            |texte| {
                essais += 1;
                assert!(texte.contains("Eternal Burgonet"), "{texte}");
                assert!(!texte.contains("+95 to maximum Life"), "{texte}");
                Some(GainPoe1 {
                    dps: None,
                    ehp: 5.0,
                })
            },
        )
        .unwrap();
        assert_eq!(g.base, "Eternal Burgonet");
        assert_eq!(g.mods.len(), 3, "{:?}", g.ecartes);
        assert!(g.realiste);
        let c = g.complet.expect("plan complet");
        assert_eq!(c.mods, vec![0, 1, 2]);
        assert_eq!(c.gain, Some(5.0));
        assert!(c.demande.objet_depart.is_none());
        assert!(g.allegees.is_empty());
        assert_eq!(essais, 1);
    }

    #[test]
    fn budget_serre_et_cible_irrealiste_poe1() {
        let cible = "Rarity: RARE\nDread Crown\nEternal Burgonet\nImplicits: 0\n+95 to maximum Life\n+44% to Fire Resistance\n+44% to Cold Resistance\n+44% to Lightning Resistance\n+30% to Chaos Resistance\n";
        let g = generer(
            None,
            &build(&[("Helmet", cible)]),
            "Helmet",
            0.01,
            Some(84),
            &Depart::BaseCible,
            &prix(),
            &AtomicBool::new(false),
            |_| panic!("pas d'objet porté : pas d'essai"),
        )
        .unwrap();
        assert!(!g.realiste);
        assert!(g.ecartes.iter().any(|e| matches!(
            e.raison,
            RaisonEcart::TropDeMods {
                prefixe: false,
                maximum: 3
            }
        )));
        assert!(g.porte.is_none() && !g.gain_inconnu);
    }
}
