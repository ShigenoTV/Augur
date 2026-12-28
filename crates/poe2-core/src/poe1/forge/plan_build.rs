//! Plan de craft du build entier pour PoE 1 (lot D) : même règle que PoE 2
//! ([`crate::forge::plan_build`]), coûts en Chaos, gains par Path of Building PoE 1.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;

use super::generation::{self, VariantePoe1};
use super::proposition::{self, CraftProposePoe1, ErreurPropositionPoe1, GainPoe1};
use crate::cible::{self, Statut};
use crate::forge::generation::Depart;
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

fn rendement(gain: Option<f64>, cout: f64) -> f64 {
    gain.unwrap_or(0.0) / cout.max(1.0)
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
            continue;
        }
        if o.cible_unique {
            piece.action = ActionPoe1::AcheterUnique {
                nom: o.cible.clone().unwrap_or_default(),
            };
            pieces.push(piece);
            continue;
        }
        let emp = o.emplacement.clone();
        let ameliorer = proposition::proposer(actuel, cible, &emp, budget, prix, annuler, |t| {
            essayer(t, &emp)
        })
        .ok()
        .and_then(|p| p.crafts.into_iter().next());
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
        let neuf_ok = neuf.as_ref().ok().and_then(|g| {
            g.complet
                .clone()
                .map(|v| (v, g.base.clone(), g.base_id.clone(), g.ilvl, g.realiste))
        });
        let r_am = ameliorer
            .as_ref()
            .map(|c| rendement(Some(c.gain), c.cout_moyen));
        let r_nf = neuf_ok
            .as_ref()
            .map(|(v, ..)| rendement(v.gain, v.cout_moyen));
        let prendre_neuf = match (r_am, r_nf) {
            (Some(a), Some(n)) => n > a,
            (None, Some(_)) => true,
            _ => false,
        };
        match (prendre_neuf, ameliorer, neuf_ok) {
            (true, am, Some((v, base, base_id, ilvl, realiste))) => {
                piece.cout = Some(v.cout_moyen);
                piece.gain = v.gain;
                piece.autre_cout = am.as_ref().map(|c| c.cout_moyen);
                piece.autre_gain = am.as_ref().map(|c| c.gain);
                piece.action = ActionPoe1::CrafterNeuf {
                    base,
                    base_id,
                    ilvl,
                    variante: v,
                    realiste,
                };
            }
            (false, Some(c), nf) => {
                piece.cout = Some(c.cout_moyen);
                piece.gain = Some(c.gain);
                piece.autre_cout = nf.as_ref().map(|(v, ..)| v.cout_moyen);
                piece.autre_gain = nf.as_ref().and_then(|(v, ..)| v.gain);
                piece.action = ActionPoe1::Ameliorer { craft: c };
            }
            _ => {
                piece.action = ActionPoe1::Impossible {
                    raison: match neuf {
                        Err(e) => e.to_string(),
                        Ok(_) => "aucun plan de Forge dans ce budget".into(),
                    },
                };
            }
        }
        pieces.push(piece);
    }
    progression(total, total, "");

    let mut a_faire: Vec<usize> = (0..pieces.len())
        .filter(|&k| pieces[k].cout.is_some())
        .collect();
    a_faire.sort_by(|&a, &b| {
        let (pa, pb) = (&pieces[a], &pieces[b]);
        let vide = |p: &PiecePoe1| p.porte.is_none();
        vide(pb).cmp(&vide(pa)).then_with(|| {
            if vide(pa) {
                pa.cout.unwrap().total_cmp(&pb.cout.unwrap())
            } else {
                rendement(pb.gain, pb.cout.unwrap())
                    .total_cmp(&rendement(pa.gain, pa.cout.unwrap()))
            }
        })
    });
    let mut reste = budget;
    let (mut cout_dans_budget, mut cout_total, mut gain_dans_budget) = (0.0, 0.0, 0.0);
    for (rang, &k) in a_faire.iter().enumerate() {
        let p = &mut pieces[k];
        let c = p.cout.unwrap();
        p.rang = Some(rang + 1);
        cout_total += c;
        if c <= reste {
            reste -= c;
            p.dans_budget = true;
            cout_dans_budget += c;
            gain_dans_budget += p.gain.unwrap_or(0.0);
        }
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
