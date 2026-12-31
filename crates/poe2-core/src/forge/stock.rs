//! Mode « Je n'ai que… » de la Forge PoE 2 : le joueur dit ce qu'il possède (tant de Chaos Orbs, tant
//! d'Exalted Orbs, tel Omen…), et la Forge cherche la méthode qui a la meilleure chance de finir
//! l'objet avec ce stock, sans rien racheter.
//!
//! Méthode :
//! 1. seules les monnaies, Omens, Essences, os, marques et Fluxes du stock sont permis ;
//! 2. le plan au coût moyen minimal (aux prix du marché : il dépense le moins de valeur) est suivi sur
//!    des crafts simulés (moteur exact) qui comptent chaque unité consommée ; la chance de finir est la
//!    part des crafts qui aboutissent sans dépasser le stock d'aucune ressource ;
//! 3. si une ressource manque trop souvent, elle est écartée et un autre plan est calculé sans elle ;
//!    le plan à la meilleure chance est gardé (à chance égale, le moins cher).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::AtomicBool;

use serde::Serialize;

use super::ItemState;
use super::atelier::{DemandePlan, ErreurAtelier, ResultatPlan, catalogue, planifier_avec};
use super::prix::{BASE_NEUVE, TablePrix};
use super::solveur::{ActionKind, Model, Solution, verify_conso};
use super::suivi::PlanActif;

/// Ce que le joueur possède : quantité par identifiant (monnaie, Omen, Essence, os, marque, Flux).
/// [`BASE_NEUVE`] : bases neuves en réserve ; absente, les bases s'achètent au besoin.
pub type Stock = BTreeMap<String, u32>;

/// Plans calculés au plus : le premier avec tout le stock, puis un par ressource écartée.
const TOURS_MAX: usize = 4;
/// Chance à partir de laquelle on ne cherche pas mieux.
const CHANCE_SUFFISANTE: f64 = 0.995;
/// Une ressource n'est écartée que si elle manque au moins aussi souvent.
const MANQUE_MIN: f64 = 0.05;

/// Une ressource que le plan consomme.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LigneStock {
    pub id: String,
    pub nom: String,
    /// Quantité possédée ; `None` : sans limite (bases achetées au besoin).
    pub stock: Option<u32>,
    /// Consommation moyenne d'un craft fini.
    pub moyenne: f64,
    /// Quantité qui suffit 9 crafts sur 10.
    pub p90: u32,
    /// Part des crafts où le stock de cette ressource ne suffit pas (0 sans limite).
    pub manque: f64,
}

/// Bilan du plan face au stock du joueur.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BilanStock {
    /// Chance de finir l'objet avec le stock, sans rien racheter (0 à 1).
    pub chance: f64,
    /// Crafts simulés.
    pub essais: u64,
    /// Ressources consommées par le plan, celle qui manque le plus souvent d'abord.
    pub lignes: Vec<LigneStock>,
    /// Monnaies du stock mises de côté parce qu'elles manquaient trop souvent (noms).
    pub ecartees: Vec<String>,
    /// Monnaies du stock que le plan n'utilise pas (noms).
    pub inutilisees: Vec<String>,
    /// Plans comparés pour trouver celui-ci.
    pub plans_compares: u32,
}

fn noms() -> BTreeMap<String, String> {
    catalogue().into_iter().map(|e| (e.id, e.nom)).collect()
}

/// Identifiants que le mode stock peut permettre ou écarter (hors bases et runes).
fn ids_permis() -> Vec<String> {
    catalogue()
        .into_iter()
        .filter(|e| {
            matches!(
                e.genre.as_str(),
                "monnaie" | "omen" | "os" | "marque" | "flux" | "essence"
            )
        })
        .map(|e| e.id)
        .collect()
}

/// Suit le plan sur `essais` crafts simulés en comptant ce qu'ils consomment, et le compare au stock.
/// `base_au_depart` : une base neuve est prise au départ (pas d'objet de départ) ; `finition` : Flux
/// appliqué une fois sur l'objet réussi.
#[allow(clippy::too_many_arguments)]
pub fn bilan(
    model: &Model,
    sol: &Solution,
    depart: ItemState,
    essais: u64,
    max_pas: u32,
    graine: u64,
    stock: &Stock,
    base_au_depart: bool,
    finition: Option<&str>,
) -> BilanStock {
    // ressources : chaque monnaie et Omen des actions, la base neuve, le Flux de fin
    let mut ids: Vec<String> = Vec::new();
    let indice = |id: &str, ids: &mut Vec<String>| match ids.iter().position(|x| x == id) {
        Some(i) => i,
        None => {
            ids.push(id.to_string());
            ids.len() - 1
        }
    };
    let ressources: Vec<Vec<usize>> = model
        .actions
        .iter()
        .map(|a| match a.kind {
            ActionKind::Abandon => Vec::new(),
            ActionKind::Currency(_) => a.id.split('+').map(|id| indice(id, &mut ids)).collect(),
        })
        .collect();
    let base = indice(BASE_NEUVE, &mut ids);
    let flux = finition.map(|f| indice(f, &mut ids));
    let n = ids.len();
    let mut essais_conso = verify_conso(
        model,
        sol,
        depart,
        essais,
        max_pas,
        graine,
        &ressources,
        n,
        Some(base),
    );
    for (conso, fini) in &mut essais_conso {
        if base_au_depart {
            conso[base] += 1;
        }
        if let (Some(f), true) = (flux, *fini) {
            conso[f] += 1;
        }
    }
    let limite: Vec<Option<u32>> = ids.iter().map(|id| stock.get(id).copied()).collect();
    let total = essais_conso.len().max(1) as f64;
    let reussis = essais_conso
        .iter()
        .filter(|(c, fini)| {
            *fini
                && c.iter()
                    .zip(&limite)
                    .all(|(q, l)| l.is_none_or(|l| *q <= l))
        })
        .count();
    let finis: Vec<&Vec<u32>> = essais_conso
        .iter()
        .filter(|(_, f)| *f)
        .map(|(c, _)| c)
        .collect();
    let noms = noms();
    let mut lignes: Vec<LigneStock> = (0..n)
        .filter_map(|r| {
            let mut q: Vec<u32> = finis.iter().map(|c| c[r]).collect();
            if q.iter().all(|&x| x == 0) {
                return None;
            }
            q.sort_unstable();
            let moyenne = q.iter().map(|&x| f64::from(x)).sum::<f64>() / q.len() as f64;
            let p90 = q[((q.len() - 1) as f64 * 0.9).round() as usize];
            let manque = match limite[r] {
                Some(l) => essais_conso.iter().filter(|(c, _)| c[r] > l).count() as f64 / total,
                None => 0.0,
            };
            let id = &ids[r];
            let nom = if id == BASE_NEUVE {
                "Bases neuves".to_string()
            } else {
                noms.get(id).cloned().unwrap_or_else(|| id.clone())
            };
            Some(LigneStock {
                id: id.clone(),
                nom,
                stock: limite[r],
                moyenne,
                p90,
                manque,
            })
        })
        .collect();
    lignes.sort_by(|a, b| {
        b.manque
            .total_cmp(&a.manque)
            .then(b.moyenne.total_cmp(&a.moyenne))
    });
    let utilises: BTreeSet<&str> = lignes.iter().map(|l| l.id.as_str()).collect();
    let inutilisees = stock
        .iter()
        .filter(|(id, q)| **q > 0 && id.as_str() != BASE_NEUVE && !utilises.contains(id.as_str()))
        .filter_map(|(id, _)| noms.get(id).cloned())
        .collect();
    BilanStock {
        chance: reussis as f64 / total,
        essais: essais_conso.len() as u64,
        lignes,
        ecartees: Vec::new(),
        inutilisees,
        plans_compares: 1,
    }
}

/// Plan « Je n'ai que… » : la méthode qui a la meilleure chance de finir avec le stock de la demande.
pub fn planifier_stock(
    demande: &DemandePlan,
    table: &TablePrix,
    annuler: &AtomicBool,
    essais_max: u64,
) -> Result<(ResultatPlan, PlanActif), ErreurAtelier> {
    let stock = demande.stock.clone().unwrap_or_default();
    let mut exclues = demande.exclues.clone();
    let permis = ids_permis();
    if !permis
        .iter()
        .any(|id| stock.get(id).is_some_and(|q| *q > 0) && !demande.exclues.contains(id))
    {
        return Err(ErreurAtelier::Stock(
            "indique au moins une monnaie que tu possèdes".into(),
        ));
    }
    for id in permis {
        if stock.get(&id).copied().unwrap_or(0) == 0 && !exclues.contains(&id) {
            exclues.push(id);
        }
    }
    let noms = noms();
    let mut meilleur: Option<(ResultatPlan, PlanActif)> = None;
    let mut erreur = None;
    let mut ecartees: Vec<String> = Vec::new();
    let mut tours = 0u32;
    for _ in 0..TOURS_MAX {
        if annuler.load(std::sync::atomic::Ordering::Relaxed) {
            break;
        }
        tours += 1;
        let d = DemandePlan {
            exclues: exclues.clone(),
            ..demande.clone()
        };
        let (mut r, actif) = match planifier_avec(&d, table, annuler, essais_max) {
            Ok(x) => x,
            Err(e) => {
                erreur.get_or_insert(e);
                break;
            }
        };
        let Some(b) = r.stock.as_mut() else { break };
        b.ecartees = ecartees.clone();
        let chance = b.chance;
        // prochaine ressource à écarter : celle du stock qui manque le plus souvent
        let pire = b
            .lignes
            .iter()
            .filter(|l| l.stock.is_some() && l.id != BASE_NEUVE && l.manque >= MANQUE_MIN)
            .max_by(|a, b| a.manque.total_cmp(&b.manque))
            .map(|l| l.id.clone());
        let mieux = meilleur.as_ref().is_none_or(|(m, _)| {
            let mc = m.stock.as_ref().map_or(0.0, |s| s.chance);
            chance > mc + 0.005
                || (chance >= mc - 0.005 && r.plan.expected_cost < m.plan.expected_cost)
        });
        if mieux {
            meilleur = Some((r, actif));
        }
        if chance >= CHANCE_SUFFISANTE {
            break;
        }
        let Some(pire) = pire else { break };
        ecartees.push(noms.get(&pire).cloned().unwrap_or_else(|| pire.clone()));
        exclues.push(pire);
    }
    match meilleur {
        Some((mut r, actif)) => {
            if let Some(b) = r.stock.as_mut() {
                b.plans_compares = tours;
            }
            Ok((r, actif))
        }
        None => Err(erreur.unwrap_or(ErreurAtelier::Stock(
            "aucun plan possible avec ces monnaies".into(),
        ))),
    }
}

#[cfg(test)]
mod tests;
