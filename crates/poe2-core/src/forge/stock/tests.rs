use std::sync::atomic::AtomicBool;

use super::*;
use crate::forge::WantedAffix;
use crate::forge::atelier::{affixes, bases, planifier};

/// Bracelets à vie + résistance au feu (deux mods courants), aux prix indicatifs.
fn demande(stock: Option<Stock>) -> DemandePlan {
    let id = bases()
        .unwrap()
        .into_iter()
        .find(|b| b.nom == "Suede Bracers")
        .unwrap()
        .id;
    let a = affixes(&id, 75).unwrap();
    let voulu = |texte: &str| {
        let g = a
            .affixes
            .iter()
            .find(|g| !g.essence && g.libelle.contains(texte))
            .unwrap();
        WantedAffix {
            group: g.group,
            family: g.family,
            max_tier: 3,
            nature: Default::default(),
        }
    };
    DemandePlan {
        rune: None,
        base_id: id,
        ilvl: 75,
        voulus: vec![voulu("maximum Life"), voulu("Fire Resistance")],
        exclues: vec![],
        objet_depart: None,
        stock,
        finitions: Default::default(),
    }
}

fn stock(entrees: &[(&str, u32)]) -> Stock {
    entrees.iter().map(|(id, q)| (id.to_string(), *q)).collect()
}

fn plan(s: Stock) -> ResultatPlan {
    planifier(
        &demande(Some(s)),
        &TablePrix::indicative(),
        &AtomicBool::new(false),
    )
    .unwrap()
    .0
}

/// Seules les monnaies du stock servent : toutes les achats du plan en viennent.
#[test]
fn le_plan_n_utilise_que_le_stock() {
    let s = stock(&[
        ("transmute", 200),
        ("augment", 200),
        ("regal", 50),
        ("alchemy", 0),
    ]);
    let r = plan(s.clone());
    for l in &r.plan.shopping {
        if l.id == "__base" {
            continue;
        }
        for id in l.id.split('+') {
            assert!(s.get(id).is_some_and(|q| *q > 0), "{id} hors du stock");
        }
    }
    let b = r.stock.as_ref().unwrap();
    assert!(b.essais >= 1_000);
    assert!(
        b.lignes.iter().any(|l| l.id == "transmute"),
        "{:?}",
        b.lignes
    );
    // bases sans limite : jamais un manque
    let base = b.lignes.iter().find(|l| l.id == BASE_NEUVE).unwrap();
    assert_eq!(base.stock, None);
    assert_eq!(base.manque, 0.0);
}

/// Un gros stock suffit presque toujours, un tout petit presque jamais ; la chance suit le stock.
#[test]
fn la_chance_suit_le_stock() {
    let gros = plan(stock(&[
        ("transmute", 5000),
        ("augment", 5000),
        ("regal", 5000),
    ]));
    let petit = plan(stock(&[("transmute", 2), ("augment", 2), ("regal", 1)]));
    let cg = gros.stock.as_ref().unwrap().chance;
    let cp = petit.stock.as_ref().unwrap().chance;
    assert!(cg > 0.95, "gros stock : {cg}");
    assert!(cp < cg, "petit {cp} / gros {cg}");
    let b = petit.stock.as_ref().unwrap();
    assert!(b.lignes.iter().any(|l| l.manque > 0.0), "{:?}", b.lignes);
    // la chance du bilan correspond aux manques : elle ne dépasse pas 1 − le manque le plus fréquent
    let pire = b.lignes.iter().map(|l| l.manque).fold(0.0, f64::max);
    assert!(cp <= 1.0 - pire + 1e-9, "chance {cp}, manque {pire}");
}

/// Bases en réserve comptées : sans base, rien n'est possible depuis une base neuve.
#[test]
fn bases_limitees() {
    let r = plan(stock(&[
        ("transmute", 500),
        ("augment", 500),
        ("regal", 100),
        (BASE_NEUVE, 0),
    ]));
    let b = r.stock.as_ref().unwrap();
    assert_eq!(b.chance, 0.0);
    let base = b.lignes.iter().find(|l| l.id == BASE_NEUVE).unwrap();
    assert_eq!(base.stock, Some(0));
    assert_eq!(base.manque, 1.0);
}

/// Monnaie du stock qui manque souvent : un autre plan sans elle est essayé, et le meilleur gardé.
#[test]
fn ressource_rare_ecartee_si_mieux_sans() {
    // un seul Regal : le plan au coût minimal en use souvent plus d'un ; avec beaucoup d'Alchemy,
    // un plan sans Regal finit plus souvent.
    let r = plan(stock(&[
        ("transmute", 3000),
        ("augment", 3000),
        ("regal", 1),
        ("alchemy", 3000),
        ("chaos", 3000),
    ]));
    let b = r.stock.as_ref().unwrap();
    assert!(b.plans_compares >= 1);
    // le plan gardé a au moins la chance du premier plan (avec tout le stock)
    let premier = planifier_avec(
        &DemandePlan {
            exclues: ids_permis()
                .into_iter()
                .filter(|id| {
                    !["transmute", "augment", "regal", "alchemy", "chaos"].contains(&id.as_str())
                })
                .collect(),
            ..demande(Some(stock(&[
                ("transmute", 3000),
                ("augment", 3000),
                ("regal", 1),
                ("alchemy", 3000),
                ("chaos", 3000),
            ])))
        },
        &TablePrix::indicative(),
        &AtomicBool::new(false),
        4_000,
    )
    .unwrap()
    .0;
    let c0 = premier.stock.as_ref().unwrap().chance;
    assert!(b.chance >= c0 - 1e-9, "gardé {} / premier {c0}", b.chance);
    eprintln!(
        "chance {:.3} (premier {c0:.3}), écartées {:?}, plans {}",
        b.chance, b.ecartees, b.plans_compares
    );
}

/// Stock vide : message clair au lieu d'un plan.
#[test]
fn stock_vide() {
    let Err(e) = planifier(
        &demande(Some(stock(&[("transmute", 0)]))),
        &TablePrix::indicative(),
        &AtomicBool::new(false),
    ) else {
        panic!("un plan sans stock");
    };
    assert!(matches!(e, ErreurAtelier::Stock(_)), "{e}");
}

/// Mode normal inchangé : pas de bilan.
#[test]
fn sans_stock_pas_de_bilan() {
    let r = planifier(
        &demande(None),
        &TablePrix::indicative(),
        &AtomicBool::new(false),
    )
    .unwrap()
    .0;
    assert!(r.stock.is_none());
}
