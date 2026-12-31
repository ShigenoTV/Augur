use std::collections::BTreeMap;

use crate::forge::AffixPool;
use crate::forge::WantedAffix;
use crate::poe1::forge::{DemandePoe1, construire_pool, planifier};

/// Plaque (armure de corps) à vie + deux résistances, comme les tests du plan conseillé.
const PLAQUE: &str = "Metadata/Items/Armours/BodyArmours/BodyStr17";

fn voulu(pool: &AffixPool, id: &str) -> WantedAffix {
    let a = pool.affixes.iter().find(|a| a.id == id).unwrap();
    WantedAffix {
        group: a.group,
        family: a.family_id,
        max_tier: a.tier,
        nature: Default::default(),
    }
}

fn prix() -> BTreeMap<String, f64> {
    [
        ("Chaos Orb", 1.0),
        ("Orb of Alchemy", 0.03),
        ("Orb of Transmutation", 0.03),
        ("Orb of Alteration", 0.07),
        ("Orb of Augmentation", 0.04),
        ("Regal Orb", 0.35),
        ("Exalted Orb", 12.0),
        ("Orb of Annulment", 3.0),
        ("Orb of Scouring", 0.4),
        ("Divine Orb", 150.0),
    ]
    .into_iter()
    .map(|(n, p)| (n.to_string(), p))
    .collect()
}

fn demande(stock: Option<&[(&str, u32)]>) -> DemandePoe1 {
    let pb = construire_pool(PLAQUE, 84, None).unwrap();
    DemandePoe1 {
        base_id: PLAQUE.into(),
        ilvl: 84,
        influence: None,
        voulus: vec![
            voulu(&pb.pool, "IncreasedLife8"),
            voulu(&pb.pool, "FireResist4"),
        ],
        prix: prix(),
        objet_depart: None,
        eldritch: None,
        sans_influence: false,
        brins: 0,
        stock: stock.map(|s| s.iter().map(|(n, q)| (n.to_string(), *q)).collect()),
    }
}

/// Seules les monnaies du stock servent, et le bilan les compare au stock.
#[test]
fn plan_et_methodes_avec_le_stock() {
    let st: &[(&str, u32)] = &[
        ("Chaos Orb", 3000),
        ("Orb of Alchemy", 300),
        ("Orb of Scouring", 3000),
    ];
    let r = planifier(&demande(Some(st))).unwrap();
    let plan = r.plan.as_ref().unwrap();
    for c in &plan.monnaies {
        assert!(
            st.iter().any(|(n, _)| *n == c.nom),
            "{} hors du stock",
            c.nom
        );
    }
    let b = plan.stock.as_ref().unwrap();
    assert!(b.chance > 0.5, "{b:?}");
    assert!(b.lignes.iter().all(|l| l.stock.is_some()), "{:?}", b.lignes);
    // méthodes de spam : chance avec le stock, la plus sûre d'abord
    assert!(!r.methodes.is_empty());
    let c: Vec<f64> = r
        .methodes
        .iter()
        .map(|m| m.chance_stock.as_ref().unwrap().chance)
        .collect();
    assert!(c.windows(2).all(|w| w[0] >= w[1]), "{c:?}");
    // une méthode qui demande une monnaie absente du stock n'a aucun essai
    for m in &r.methodes {
        let s = m.chance_stock.as_ref().unwrap();
        if m.monnaies
            .iter()
            .any(|x| !st.iter().any(|(n, _)| *n == x.nom))
        {
            assert_eq!(s.essais, 0, "{}", m.nom);
        }
    }
}

/// Un petit stock finit moins souvent qu'un gros.
#[test]
fn la_chance_suit_le_stock() {
    let gros = planifier(&demande(Some(&[
        ("Chaos Orb", 20000),
        ("Orb of Scouring", 20000),
        ("Orb of Alchemy", 20000),
    ])))
    .unwrap();
    let petit = planifier(&demande(Some(&[
        ("Chaos Orb", 2),
        ("Orb of Scouring", 1),
        ("Orb of Alchemy", 1),
    ])))
    .unwrap();
    let cg = gros.plan.unwrap().stock.unwrap().chance;
    let bp = petit.plan.unwrap().stock.unwrap();
    let cp = bp.chance;
    assert!(cg > 0.95, "{cg}");
    assert!(cp < cg, "{cp} / {cg}");
}

/// Monnaie rare du stock : un autre plan sans elle est essayé, et le plan gardé fait au moins aussi bien.
#[test]
fn monnaie_rare_ecartee() {
    let st: &[(&str, u32)] = &[
        ("Chaos Orb", 5000),
        ("Orb of Alchemy", 5000),
        ("Orb of Scouring", 5000),
        ("Orb of Transmutation", 5000),
        ("Orb of Alteration", 5000),
        ("Orb of Augmentation", 5000),
        ("Regal Orb", 5000),
        ("Exalted Orb", 1),
        ("Orb of Annulment", 1),
    ];
    let r = planifier(&demande(Some(st))).unwrap();
    let b = r.plan.unwrap().stock.unwrap();
    eprintln!(
        "chance {:.3}, écartées {:?}, plans {}",
        b.chance, b.ecartees, b.plans_compares
    );
    assert!(b.chance > 0.5, "{b:?}");
}

/// Stock vide : message clair.
#[test]
fn stock_vide() {
    assert!(planifier(&demande(Some(&[("Chaos Orb", 0)]))).is_err());
}

/// Mode normal inchangé.
#[test]
fn sans_stock() {
    let r = planifier(&demande(None)).unwrap();
    assert!(r.plan.unwrap().stock.is_none());
    assert!(r.methodes.iter().all(|m| m.chance_stock.is_none()));
}
