//! Mode « Je n'ai que… » de la Forge PoE 1 : le joueur dit ce qu'il possède, et la Forge cherche la
//! méthode qui a la meilleure chance de finir l'objet avec ce stock, sans rien racheter. Même méthode
//! qu'en PoE 2 ([`crate::forge::stock`]) : seules les monnaies du stock ont un prix ; le plan conseillé
//! (coût moyen minimal) est suivi sur des crafts simulés qui comptent chaque monnaie consommée ; une
//! monnaie qui manque trop souvent est écartée et un autre plan calculé sans elle ; le plan à la
//! meilleure chance est gardé. Chaque méthode de spam dit sa chance avec les essais que le stock permet.

use std::collections::BTreeMap;

use crate::forge::stock::BilanStock;

use super::calcul::{ChanceStock, MethodePoe1};
use super::solveur::PlanPoe1;

/// Plans calculés au plus : le premier avec tout le stock, puis un par monnaie écartée.
const TOURS_MAX: usize = 4;
const CHANCE_SUFFISANTE: f64 = 0.995;
const MANQUE_MIN: f64 = 0.05;

fn chance(p: &PlanPoe1) -> f64 {
    p.stock.as_ref().map_or(0.0, |b| b.chance)
}

/// Complète le bilan : stock de chaque monnaie, et monnaie posée une fois en fin de craft (hors
/// simulation) qui dépasse le stock.
fn completer(b: &mut BilanStock, stock: &BTreeMap<String, u32>) {
    for l in &mut b.lignes {
        if l.stock.is_none()
            && let Some(&q) = stock.get(&l.nom)
        {
            l.stock = Some(q);
            if l.moyenne > f64::from(q) + 1e-9 {
                l.manque = 1.0;
                b.chance = 0.0;
            }
        }
    }
    b.lignes.sort_by(|a, c| {
        c.manque
            .total_cmp(&a.manque)
            .then(c.moyenne.total_cmp(&a.moyenne))
    });
    b.inutilisees
        .retain(|n| !b.lignes.iter().any(|l| &l.nom == n));
}

/// Plan conseillé « Je n'ai que… » : `calculer` rend le plan au coût moyen minimal pour des prix donnés
/// (les monnaies sans prix sont écartées) ; `prix` ne contient que les monnaies du stock.
pub fn plan_stock(
    prix: &BTreeMap<String, f64>,
    stock: &BTreeMap<String, u32>,
    calculer: impl Fn(&BTreeMap<String, f64>) -> Option<PlanPoe1>,
) -> Option<PlanPoe1> {
    let mut prix = prix.clone();
    let mut meilleur: Option<PlanPoe1> = None;
    let mut ecartees: Vec<String> = Vec::new();
    let mut tours = 0u32;
    for _ in 0..TOURS_MAX {
        tours += 1;
        // sans action au départ, l'objectif est hors d'atteinte avec ces monnaies
        let Some(mut p) = calculer(&prix).filter(|p| !p.depart.is_empty()) else {
            break;
        };
        let Some(b) = p.stock.as_mut() else {
            meilleur.get_or_insert(p);
            break;
        };
        completer(b, stock);
        b.ecartees = ecartees.clone();
        let pire = b
            .lignes
            .iter()
            .filter(|l| l.manque >= MANQUE_MIN)
            .max_by(|a, c| a.manque.total_cmp(&c.manque))
            .map(|l| l.nom.clone());
        let c = b.chance;
        let mieux = meilleur.as_ref().is_none_or(|m| {
            let mc = chance(m);
            c > mc + 0.005 || (c >= mc - 0.005 && p.cout_moyen < m.cout_moyen)
        });
        if mieux {
            meilleur = Some(p);
        }
        if c >= CHANCE_SUFFISANTE {
            break;
        }
        let Some(pire) = pire else { break };
        prix.remove(&pire);
        ecartees.push(pire);
    }
    if let Some(b) = meilleur.as_mut().and_then(|p| p.stock.as_mut()) {
        b.plans_compares = tours;
    }
    meilleur
}

/// Chance de chaque méthode de spam avec le stock : autant d'essais que la monnaie la plus juste en
/// permet, chacun réussi avec la chance de la méthode. Les méthodes sont rangées de la plus sûre à
/// la moins sûre avec ce stock.
pub fn methodes_stock(methodes: &mut [MethodePoe1], stock: &BTreeMap<String, u32>) {
    for m in methodes.iter_mut() {
        let mut essais = u64::MAX;
        let mut limite = None;
        for c in m.monnaies.iter().filter(|c| c.quantite > 1e-9) {
            let q = f64::from(stock.get(&c.nom).copied().unwrap_or(0));
            let n = (q / c.quantite + 1e-9).floor() as u64;
            if n < essais {
                essais = n;
                limite = Some(c.nom.clone());
            }
        }
        if let Some(f) = &m.finition {
            // le craft d'établi de la fin se paie une fois : sans lui, pas d'objet fini
            for c in &f.monnaies {
                if f64::from(stock.get(&c.nom).copied().unwrap_or(0)) + 1e-9 < c.quantite {
                    essais = 0;
                    limite = Some(c.nom.clone());
                }
            }
        }
        if essais == u64::MAX {
            essais = 0;
        }
        let p = m.chance.clamp(0.0, 1.0);
        let chance = if essais == 0 {
            0.0
        } else {
            1.0 - (1.0 - p).powf(essais as f64)
        };
        m.chance_stock = Some(ChanceStock {
            essais,
            chance,
            limite,
        });
    }
    methodes.sort_by(|a, b| {
        let c = |m: &MethodePoe1| m.chance_stock.as_ref().map_or(0.0, |s| s.chance);
        c(b).total_cmp(&c(a))
    });
}

#[cfg(test)]
mod tests;
