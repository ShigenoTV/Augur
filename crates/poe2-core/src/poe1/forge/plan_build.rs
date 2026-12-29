//! Plan de craft du build entier pour PoE 1 (lot D) : même règle que PoE 2
//! ([`crate::forge::plan_build`] : toutes les options de chaque pièce, emplacements vides d'abord
//! puis la meilleure combinaison dans le budget), coûts en Chaos, gains par Path of Building PoE 1.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;

use super::generation::{self, VariantePoe1};
use super::proposition::{self, CraftProposePoe1, ErreurPropositionPoe1, GainPoe1};
use crate::cible::{self, Statut};
use crate::forge::generation::Depart;
use crate::forge::repartition;
use crate::pob::BuildPob;

#[derive(Clone, Debug, Serialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "type"
)]
pub enum ActionPoe1 {
    Atteint,
    AcheterUnique {
        nom: String,
    },
    Ameliorer {
        craft: CraftProposePoe1,
    },
    CrafterNeuf {
        base: String,
        base_id: String,
        ilvl: u32,
        variante: VariantePoe1,
        realiste: bool,
    },
    Impossible {
        raison: String,
    },
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PiecePoe1 {
    pub emplacement: String,
    pub cible: Option<String>,
    pub porte: Option<String>,
    pub action: ActionPoe1,
    pub cout: Option<f64>,
    pub gain: Option<f64>,
    pub rang: Option<usize>,
    pub dans_budget: bool,
    pub autre_cout: Option<f64>,
    pub autre_gain: Option<f64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanBuildPoe1 {
    pub budget: f64,
    pub pieces: Vec<PiecePoe1>,
    pub cout_dans_budget: f64,
    pub cout_total: f64,
    pub gain_dans_budget: f64,
    pub uniques_a_acheter: usize,
}

enum Voie {
    Ameliorer(CraftProposePoe1),
    Neuf {
        base: String,
        base_id: String,
        ilvl: u32,
        variante: VariantePoe1,
        realiste: bool,
    },
}

impl Voie {
    fn cout(&self) -> f64 {
        match self {
            Voie::Ameliorer(c) => c.cout_moyen,
            Voie::Neuf { variante, .. } => variante.cout_moyen,
        }
    }
    fn gain(&self) -> Option<f64> {
        match self {
            Voie::Ameliorer(c) => Some(c.gain),
            Voie::Neuf { variante, .. } => variante.gain,
        }
    }
    fn est_neuf(&self) -> bool {
        matches!(self, Voie::Neuf { .. })
    }
    fn action(self) -> ActionPoe1 {
        match self {
            Voie::Ameliorer(craft) => ActionPoe1::Ameliorer { craft },
            Voie::Neuf {
                base,
                base_id,
                ilvl,
                variante,
                realiste,
            } => ActionPoe1::CrafterNeuf {
                base,
                base_id,
                ilvl,
                variante,
                realiste,
            },
        }
    }
}

/// Plan du build entier avec `budget` Chaos au total. `essayer(texte, emplacement)` : gain de
/// l'objet obtenu par Path of Building PoE 1.
pub fn planifier(
    actuel: &BuildPob,
    cible: &BuildPob,
    budget: f64,
    prix: &BTreeMap<String, f64>,
    annuler: &AtomicBool,
    progression: &(dyn Fn(usize, usize, &str) + Sync),
    mut essayer: impl FnMut(&str, &str) -> Option<GainPoe1>,
) -> Result<PlanBuildPoe1, ErreurPropositionPoe1> {
    if prix.len() <= 1 {
        return Err(ErreurPropositionPoe1::SansPrix);
    }
    let ecart = cible::ecart(actuel, cible);
    let objets: Vec<_> = ecart.objets.iter().filter(|o| o.cible.is_some()).collect();
    let total = objets.len();
    let mut pieces = Vec::new();
    let mut options: Vec<Vec<Voie>> = Vec::new();
    for (i, o) in objets.iter().enumerate() {
        if annuler.load(Ordering::Relaxed) {
            return Err(ErreurPropositionPoe1::Interrompu);
        }
        progression(i, total, &o.emplacement);
        let mut piece = PiecePoe1 {
            emplacement: o.emplacement.clone(),
            cible: o.cible.clone(),
            porte: o.actuel.clone(),
            action: ActionPoe1::Atteint,
            cout: None,
            gain: None,
            rang: None,
            dans_budget: false,
            autre_cout: None,
            autre_gain: None,
        };
        if o.statut == Statut::Atteint {
            pieces.push(piece);
            options.push(Vec::new());
            continue;
        }
        if o.cible_unique {
            piece.action = ActionPoe1::AcheterUnique {
                nom: o.cible.clone().unwrap_or_default(),
            };
            pieces.push(piece);
            options.push(Vec::new());
            continue;
        }
        let emp = o.emplacement.clone();
        // Voie 1 : améliorer l'objet porté (tous les crafts retenus).
        let ameliorer: Vec<CraftProposePoe1> = if o.actuel.is_some() {
            proposition::proposer_options(actuel, cible, &emp, budget, prix, annuler, |t| {
                essayer(t, &emp)
            })
            .map(|p| p.crafts)
            .unwrap_or_default()
        } else {
            Vec::new()
        };
        // Voie 2 : l'objet de la cible en entier (complet, puis versions allégées).
        let neuf = generation::generer(
            Some(actuel),
            cible,
            &emp,
            budget,
            None,
            &Depart::BaseCible,
            prix,
            annuler,
            |t| essayer(t, &emp),
        );
        let mut opts: Vec<Voie> = Vec::new();
        if let Ok(g) = &neuf {
            for v in g.complet.iter().chain(&g.allegees) {
                opts.push(Voie::Neuf {
                    base: g.base.clone(),
                    base_id: g.base_id.clone(),
                    ilvl: g.ilvl,
                    variante: v.clone(),
                    realiste: g.realiste && v.sans.is_empty(),
                });
            }
        }
        opts.extend(ameliorer.into_iter().map(Voie::Ameliorer));
        if opts.is_empty() {
            piece.action = ActionPoe1::Impossible {
                raison: match neuf {
                    Err(e) => e.to_string(),
                    Ok(_) => "aucun plan de Forge dans ce budget".into(),
                },
            };
        }
        pieces.push(piece);
        options.push(opts);
    }
    progression(total, total, "");

    // Même règle que PoE 2 : vides d'abord, puis la meilleure combinaison dans le reste du budget.
    let groupes: Vec<Vec<(f64, Option<f64>)>> = options
        .iter()
        .map(|o| o.iter().map(|v| (v.cout(), v.gain())).collect())
        .collect();
    let vides: Vec<bool> = pieces.iter().map(|p| p.porte.is_none()).collect();
    let choix = repartition::choisir_plan(&groupes, &vides, budget);
    let (mut cout_dans_budget, mut cout_total, mut gain_dans_budget) = (0.0, 0.0, 0.0);
    for ((p, opts), c) in pieces.iter_mut().zip(options).zip(choix) {
        let Some(k) = c.option else { continue };
        let meilleur = if p.porte.is_none() {
            0
        } else {
            (0..opts.len())
                .max_by(|&a, &b| {
                    opts[a]
                        .gain()
                        .unwrap_or(0.0)
                        .total_cmp(&opts[b].gain().unwrap_or(0.0))
                })
                .unwrap_or(k)
        };
        cout_total += opts[meilleur].cout();
        let v = &opts[k];
        p.cout = Some(v.cout());
        p.gain = v.gain();
        p.rang = c.rang;
        p.dans_budget = c.dans_budget;
        if c.dans_budget {
            cout_dans_budget += v.cout();
            gain_dans_budget += v.gain().unwrap_or(0.0);
        }
        let neuf = v.est_neuf();
        if let Some(a) = opts
            .iter()
            .filter(|o| o.est_neuf() != neuf)
            .max_by(|a, b| a.gain().unwrap_or(0.0).total_cmp(&b.gain().unwrap_or(0.0)))
        {
            p.autre_cout = Some(a.cout());
            p.autre_gain = a.gain();
        }
        p.action = opts
            .into_iter()
            .nth(k)
            .map(Voie::action)
            .unwrap_or(ActionPoe1::Atteint);
    }
    let uniques_a_acheter = pieces
        .iter()
        .filter(|p| matches!(p.action, ActionPoe1::AcheterUnique { .. }))
        .count();
    let ordre = |p: &PiecePoe1| match (&p.action, p.rang) {
        (_, Some(r)) => r,
        (ActionPoe1::AcheterUnique { .. }, _) => 1_000,
        (ActionPoe1::Impossible { .. }, _) => 2_000,
        _ => 3_000,
    };
    pieces.sort_by_key(ordre);
    Ok(PlanBuildPoe1 {
        budget,
        pieces,
        cout_dans_budget,
        cout_total,
        gain_dans_budget,
        uniques_a_acheter,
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

    const PORTE: &str = "Rarity: RARE\nGrim Veil\nEternal Burgonet\nItem Level: 84\nImplicits: 0\n+75 to maximum Life\n+32% to Fire Resistance\n";
    const CIBLE: &str = "Rarity: RARE\nDread Crown\nEternal Burgonet\nItem Level: 84\nImplicits: 0\n+95 to maximum Life\n+44% to Fire Resistance\n+44% to Cold Resistance\n";
    const BOTTES: &str = "Rarity: RARE\nGale Track\nTwo-Toned Boots\nItem Level: 84\nImplicits: 0\n+80 to maximum Life\n+40% to Cold Resistance\n";
    const ANNEAU: &str =
        "Rarity: UNIQUE\nKaom's Sign\nCoral Ring\nImplicits: 0\n+30 to maximum Life\n";

    fn prix() -> BTreeMap<String, f64> {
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
    fn liste_de_courses_poe1() {
        let actuel = build(&[("Helmet", PORTE)]);
        let cible = build(&[("Helmet", CIBLE), ("Boots", BOTTES), ("Ring 1", ANNEAU)]);
        let p = planifier(
            &actuel,
            &cible,
            100_000.0,
            &prix(),
            &AtomicBool::new(false),
            &|_, _, _| {},
            |_, emp| {
                assert_eq!(emp, "Helmet", "pas d'essai pour un emplacement vide");
                Some(GainPoe1 {
                    dps: None,
                    ehp: 3.0,
                })
            },
        )
        .unwrap();
        assert_eq!(p.pieces[0].emplacement, "Boots");
        assert!(matches!(p.pieces[0].action, ActionPoe1::CrafterNeuf { .. }));
        let casque = p.pieces.iter().find(|x| x.emplacement == "Helmet").unwrap();
        assert_eq!(casque.rang, Some(2));
        assert!(casque.autre_cout.is_some());
        assert_eq!(p.uniques_a_acheter, 1);
        let v = serde_json::to_value(&p.pieces[0]).unwrap();
        assert_eq!(v["action"]["type"], "crafterNeuf");
        assert!(v["action"]["baseId"].is_string());
    }
}
