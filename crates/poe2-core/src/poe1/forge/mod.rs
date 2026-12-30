//! Forge pour Path of Exile 1 : premier jalon, méthodes de « spam ».
//!
//! Le moteur de tirage (`crate::forge::moteur`) et l'objectif (`crate::forge::objectif`) sont ceux de
//! la Forge PoE 2 ; les données (bases, mods et vrais poids du jeu, Essences) et les règles de tirage
//! sont propres à PoE 1. Cadrage : `docs/forge/poe1.md`.
//!
//! - [`donnees`] : données embarquées et pool d'une base (influence comprise) ;
//! - [`calcul`] : chance de réussite d'un essai pour Alteration, Chaos, Alchemy et chaque Essence ;
//! - [`solveur`] : plan au coût moyen minimal (Regal, Exalted, Annulment, metamods, établi).
//!
//! Le coût des méthodes de spam est appliqué par l'appli. Le solveur, lui, reçoit les prix : la
//! meilleure décision en dépend.

pub mod achat;
pub mod calcul;
pub mod depart;
pub mod donnees;
pub mod generation;
pub mod plan_build;
pub mod proposition;
pub mod repartition;
pub mod solveur;
pub mod suivi;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::forge::atelier::{GroupeAffixe, Origine, PalierAffixe};
use crate::forge::{Goal, GroupId, Nature, Rarity, Slot, WantedAffix};

pub use calcul::{MethodePoe1, ResultatPoe1};
pub use depart::{ObjetDepartPoe1, analyser_objet};
pub use donnees::{BaseVue, ErreurForgePoe1, bases, construire_pool, donnees};
pub use solveur::{BranchePlan, EtapePlan, IssuesPlan, PlanPoe1, UsageAction};

/// Affixes d'une base PoE 1 à un niveau d'objet.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AffixesPoe1 {
    pub base_id: String,
    pub ilvl: u32,
    pub influence: Option<String>,
    pub affixes: Vec<GroupeAffixe>,
}

fn rang(s: Slot) -> u8 {
    match s {
        Slot::Prefix => 0,
        Slot::Suffix => 1,
    }
}

/// Affixes que le panneau propose comme objectif : tiers tirables à ce niveau d'objet, plus les mods
/// garantis par une Essence utilisable, les mods `delve` d'un fossile et les mods voilés (marqués
/// `essence` s'ils ne sont jamais tirés au hasard).
pub fn affixes(
    base_id: &str,
    ilvl: u32,
    influence: Option<&str>,
) -> Result<AffixesPoe1, ErreurForgePoe1> {
    let pb = construire_pool(base_id, ilvl, influence)?;
    let fracturable = !pb.pool.magique_seulement && {
        let (p, q) = pb.pool.cap(Rarity::Rare);
        p + q >= 4
    };
    let garantis: Vec<u16> = pb
        .essences
        .iter()
        .map(|e| e.affixe)
        .chain(
            pb.mods_fossiles
                .iter()
                .chain(&pb.mods_voiles)
                .filter(|(i, w)| *w > 0 && u32::from(pb.pool.affixes[*i as usize].req_ilvl) <= ilvl)
                .map(|(i, _)| *i),
        )
        .collect();
    let mut par_cle: BTreeMap<(u8, GroupId, u16), GroupeAffixe> = BTreeMap::new();
    let mut total: BTreeMap<u8, f64> = BTreeMap::new();
    for (i, a) in pb.pool.affixes.iter().enumerate() {
        let tirable = a.weight > 0 && u32::from(a.req_ilvl) <= ilvl;
        if !tirable && !garantis.contains(&(i as u16)) {
            continue;
        }
        let w = if tirable { a.weight } else { 0 };
        let idx = i as u16;
        let influence = pb.influence_mods.get(i).cloned().flatten();
        let origine = if pb.mods_voiles.iter().any(|(j, _)| *j == idx) {
            Origine::Voile
        } else if pb.mods_fossiles.iter().any(|(j, _)| *j == idx) {
            Origine::Fossile
        } else if influence.is_some() {
            Origine::Influence
        } else {
            Origine::Base
        };
        *total.entry(rang(a.slot)).or_default() += f64::from(w);
        let g = par_cle
            .entry((rang(a.slot), a.group, a.family_id))
            .or_insert_with(|| GroupeAffixe {
                group: a.group,
                family: a.family_id,
                slot: a.slot,
                libelle: String::new(),
                part: 0.0,
                essence: false,
                desecre: false,
                conquerant: false,
                paliers: Vec::new(),
                // Fracturing Orb : Rare d'au moins 4 mods (pas un objet Magique seulement : flacon, teinture)
                natures: if fracturable {
                    vec![Nature::Fracture]
                } else {
                    Vec::new()
                },
                groupes: Vec::new(),
                origine,
                influence: influence.clone(),
            });
        crate::forge::atelier::ajoute_groupes(g, a);
        g.part += f64::from(w);
        g.paliers.push(PalierAffixe {
            tier: a.tier,
            niveau: a.req_ilvl,
            texte: a.text.clone(),
            poids: w,
        });
    }
    let mut affixes: Vec<GroupeAffixe> = par_cle
        .into_values()
        .map(|mut g| {
            g.paliers
                .sort_by_key(|p| (p.tier, std::cmp::Reverse(p.niveau)));
            g.libelle = g
                .paliers
                .first()
                .map(|p| p.texte.clone())
                .unwrap_or_default();
            let t = total.get(&rang(g.slot)).copied().unwrap_or(0.0);
            g.part = if t > 0.0 { g.part / t } else { 0.0 };
            g.essence = g.paliers.iter().all(|p| p.poids == 0);
            if g.essence && g.origine == Origine::Base {
                g.origine = Origine::Essence;
            }
            g
        })
        .collect();
    affixes.sort_by(|a, b| {
        rang(a.slot)
            .cmp(&rang(b.slot))
            .then(b.part.total_cmp(&a.part))
    });
    Ok(AffixesPoe1 {
        base_id: base_id.to_string(),
        ilvl,
        influence: influence.map(str::to_string),
        affixes,
    })
}

/// Demande de l'appli : base, niveau d'objet, influence et mods voulus.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DemandePoe1 {
    pub base_id: String,
    pub ilvl: u32,
    /// Influence (« Shaper ») ou double influence jointe par `+` (« Hunter+Shaper »).
    #[serde(default)]
    pub influence: Option<String>,
    pub voulus: Vec<WantedAffix>,
    /// Prix des monnaies en Chaos (cote du marché ou saisie du joueur) : sans prix, pas de plan.
    #[serde(default)]
    pub prix: BTreeMap<String, f64>,
    /// Texte d'un objet déjà en possession (Ctrl+Alt+C en jeu) d'où le plan conseillé repart.
    /// Absent ou vide : objet Normal neuf. Les méthodes de spam partent toujours d'une base neuve.
    #[serde(default)]
    pub objet_depart: Option<String>,
    /// Dominance des implicites Eldritch : « exarch » (les monnaies Eldritch touchent les préfixes) ou
    /// « eater » (les suffixes). Absent : pas de monnaies Eldritch. Ignoré sur un objet influencé.
    #[serde(default)]
    pub eldritch: Option<String>,
    /// L'objet part d'une base sans influence, et l'influence demandée (une seule) se pose en cours de
    /// craft par son Exalted Orb (Shaper's, Elder's, Crusader's, Redeemer's, Hunter's, Warlord's).
    #[serde(default)]
    pub sans_influence: bool,
    /// Memory Strands de l'objet au départ (0 à 100) : les monnaies qui relancent des mods gardent les
    /// meilleurs tiers et en consomment. Un objet de départ qui en affiche les remplace.
    #[serde(default)]
    pub brins: u8,
}

/// Méthodes de spam pour la demande, de la plus probable à la moins probable.
pub fn planifier(d: &DemandePoe1) -> Result<ResultatPoe1, ErreurForgePoe1> {
    let mut pb = construire_pool(&d.base_id, d.ilvl, d.influence.as_deref())?;
    pb.eldritch = match d.eldritch.as_deref() {
        Some("exarch") => Some(Slot::Prefix),
        Some("eater") => Some(Slot::Suffix),
        _ => None,
    };
    // Un objet de départ déjà influencé n'a plus besoin de l'Exalted Orb de son influence.
    let deja_influence = d
        .objet_depart
        .as_deref()
        .is_some_and(|t| depart::influence_texte(t).is_some());
    pb.sans_influence = d.sans_influence
        && !deja_influence
        && d.influence.as_deref().is_some_and(|i| !i.contains('+'));
    pb.brins = d
        .objet_depart
        .as_deref()
        .and_then(depart::brins_texte)
        .unwrap_or(d.brins)
        .min(100);
    // Un mod voulu fracturé : les méthodes de spam ne fracturent rien, seul le plan conseillé (Fracturing
    // Orb en cours de craft) y mène.
    let fracture = d.voulus.iter().any(|w| w.nature == Nature::Fracture);
    let mut r = if fracture {
        let sans: Vec<WantedAffix> = d
            .voulus
            .iter()
            .map(|w| WantedAffix {
                nature: Nature::Indifferente,
                ..*w
            })
            .collect();
        let mut r = calcul::methodes(&pb, &sans, &d.prix)?;
        r.methodes.clear();
        r.ecartees = vec![calcul::Ecartee {
            nom: "Méthodes de spam".into(),
            raison: "un mod voulu doit être fracturé : seul le plan conseillé (Fracturing Orb en cours de craft) y mène".into(),
        }];
        r
    } else {
        calcul::methodes(&pb, &d.voulus, &d.prix)?
    };
    let texte = d
        .objet_depart
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty());
    if d.prix.is_empty() && texte.is_none() {
        return Ok(r);
    }
    let goal = Goal::new(&pb.pool, &d.voulus).map_err(ErreurForgePoe1::Objectif)?;
    let objet = match texte {
        Some(t) => {
            let (mods, o) = depart::objet_depart(&pb, &goal, t)?;
            r.depart = Some(mods);
            Some(o)
        }
        None => None,
    };
    if !d.prix.is_empty() {
        r.plan = solveur::plan_depuis_objet(&pb, &goal, &d.prix, objet.as_ref());
        // base neuve : l'implicite Eldritch est à poser (un objet de départ le porte déjà)
        if let (Some(plan), Some(cote), None) = (r.plan.as_mut(), pb.eldritch, objet.as_ref()) {
            solveur::ajouter_implicite_eldritch(plan, cote, &d.prix);
        }
    }
    Ok(r)
}

#[cfg(test)]
mod tests;
