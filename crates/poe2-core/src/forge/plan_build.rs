//! Plan de craft du build entier (Copilot, lot B de l'idée de Max du 28/12/2026 ; répartition
//! optimale du budget depuis le lot 4 de l'idée n°7 du 29/12).
//!
//! Pour chaque emplacement de la cible, Augur décide quoi faire :
//!
//! - objet déjà atteint : rien ;
//! - unique : il s'achète ;
//! - sinon, toutes les options sont calculées : les crafts qui améliorent l'objet porté
//!   ([`super::proposition::proposer_options`]) et l'objet de la cible en entier depuis une base
//!   neuve, complet ou allégé d'un mod ([`super::generation`]).
//!
//! Les emplacements vides (rien d'équipé : pas de gain calculable, mais une pièce entière qui
//! manque) passent d'abord, du moins cher au plus cher. Le reste du budget va à la meilleure
//! combinaison d'options des autres pièces, au plus une par pièce, pour le gain total le plus haut
//! ([`super::repartition::choisir_plan`]) : une pièce peut prendre un craft moins cher pour en
//! financer un autre ailleurs.

use super::generation::{self, Depart, Variante};
use super::prix::TablePrix;
use super::proposition::{self, CraftPropose};
use super::repartition;
use crate::cible::{self, Statut};
use crate::pob::BuildPob;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};

/// Ce qu'Augur conseille pour un emplacement.
#[derive(Clone, Debug, Serialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "type"
)]
pub enum Action {
    /// L'objet porté a déjà tous les mods de la cible (ou c'est le même unique).
    Atteint,
    /// La cible porte un unique : il s'achète.
    AcheterUnique { nom: String },
    /// Le meilleur craft sur l'objet porté.
    Ameliorer { craft: CraftPropose },
    /// L'objet de la cible en entier, depuis une base neuve.
    CrafterNeuf {
        base: String,
        base_id: String,
        ilvl: u32,
        variante: Variante,
        /// Mods de la cible écartés (cible irréaliste) ou plafonnés.
        realiste: bool,
    },
    /// Aucune voie calculable (base inconnue, aucun plan…).
    Impossible { raison: String },
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Piece {
    pub emplacement: String,
    /// Objet de la cible.
    pub cible: Option<String>,
    /// Objet porté.
    pub porte: Option<String>,
    pub action: Action,
    /// Coût moyen de l'action (Exalted ; `None` pour un unique ou rien à faire).
    pub cout: Option<f64>,
    /// Gain total en % (DPS + EHP), face à l'objet porté.
    pub gain: Option<f64>,
    /// Rang dans la liste de courses (1 = à faire en premier) ; `None` hors liste.
    pub rang: Option<usize>,
    /// La pièce tient dans le budget global, dans l'ordre de la liste.
    pub dans_budget: bool,
    /// L'autre voie a été calculée (améliorer ↔ crafter neuf) : son coût et son gain, pour comparer.
    pub autre_cout: Option<f64>,
    pub autre_gain: Option<f64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanBuild {
    pub budget: f64,
    /// Dans l'ordre de la liste de courses, puis les uniques, puis le reste.
    pub pieces: Vec<Piece>,
    /// Coût des pièces qui tiennent dans le budget.
    pub cout_dans_budget: f64,
    /// Coût de toutes les pièces craftables.
    pub cout_total: f64,
    /// Gain cumulé (somme des gains, approximative : les gains ne s'additionnent pas exactement).
    pub gain_dans_budget: f64,
    pub uniques_a_acheter: usize,
}

/// Une option d'une pièce : un craft sur l'objet porté ou l'objet de la cible depuis une base neuve.
enum Voie {
    Ameliorer(CraftPropose),
    Neuf {
        base: String,
        base_id: String,
        ilvl: u32,
        variante: Variante,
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
    fn action(self) -> Action {
        match self {
            Voie::Ameliorer(craft) => Action::Ameliorer { craft },
            Voie::Neuf {
                base,
                base_id,
                ilvl,
                variante,
                realiste,
            } => Action::CrafterNeuf {
                base,
                base_id,
                ilvl,
                variante,
                realiste,
            },
        }
    }
}

/// Calcule le plan du build entier avec `budget` Exalted au total. `progression(fait, total,
/// emplacement)` est appelé avant chaque emplacement.
pub fn planifier(
    actuel: &BuildPob,
    cible: &BuildPob,
    budget: f64,
    table: &TablePrix,
    annuler: &AtomicBool,
    progression: &(dyn Fn(usize, usize, &str) + Sync),
) -> Result<PlanBuild, generation::ErreurGeneration> {
    let ecart = cible::ecart(actuel, cible);
    let objets: Vec<_> = ecart.objets.iter().filter(|o| o.cible.is_some()).collect();
    let total = objets.len();
    let mut pieces = Vec::new();
    let mut options: Vec<Vec<Voie>> = Vec::new();
    for (i, o) in objets.iter().enumerate() {
        if annuler.load(Ordering::Relaxed) {
            return Err(generation::ErreurGeneration::Interrompu);
        }
        progression(i, total, &o.emplacement);
        let mut piece = Piece {
            emplacement: o.emplacement.clone(),
            cible: o.cible.clone(),
            porte: o.actuel.clone(),
            action: Action::Atteint,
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
            piece.action = Action::AcheterUnique {
                nom: o.cible.clone().unwrap_or_default(),
            };
            pieces.push(piece);
            options.push(Vec::new());
            continue;
        }
        // Voie 1 : améliorer l'objet porté (tous les crafts retenus, pas seulement le meilleur).
        let ameliorer: Vec<CraftPropose> = if o.actuel.is_some() {
            proposition::proposer_options(actuel, cible, &o.emplacement, budget, table, annuler)
                .map(|p| p.crafts)
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        // Voie 2 : l'objet de la cible en entier (complet, puis versions allégées).
        let neuf = generation::generer(
            Some(actuel),
            cible,
            &o.emplacement,
            budget,
            None,
            &Depart::BaseCible,
            table,
            annuler,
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
            piece.action = Action::Impossible {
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

    // Liste de courses : emplacements vides d'abord (du moins cher), puis la meilleure combinaison
    // d'options dans le reste du budget (au plus une par pièce).
    let groupes: Vec<Vec<(f64, Option<f64>)>> = options
        .iter()
        .map(|o| o.iter().map(|v| (v.cout(), v.gain())).collect())
        .collect();
    let vides: Vec<bool> = pieces.iter().map(|p| p.porte.is_none()).collect();
    let choix = repartition::choisir_plan(&groupes, &vides, budget);
    let (mut cout_dans_budget, mut cout_total, mut gain_dans_budget) = (0.0, 0.0, 0.0);
    for ((p, opts), c) in pieces.iter_mut().zip(options).zip(choix) {
        let Some(k) = c.option else { continue };
        // Tout faire : l'option au meilleur gain de chaque pièce (la première pour un vide).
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
        // L'autre voie : sa meilleure option (gain), pour comparer.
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
            .unwrap_or(Action::Atteint);
    }
    let uniques_a_acheter = pieces
        .iter()
        .filter(|p| matches!(p.action, Action::AcheterUnique { .. }))
        .count();
    // Ordre d'affichage : liste de courses, uniques, impossibles, atteints.
    let ordre = |p: &Piece| match (&p.action, p.rang) {
        (_, Some(r)) => r,
        (Action::AcheterUnique { .. }, _) => 1_000,
        (Action::Impossible { .. }, _) => 2_000,
        _ => 3_000,
    };
    pieces.sort_by_key(ordre);
    Ok(PlanBuild {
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
    use crate::pob::lire_xml;
    use std::sync::Mutex;

    fn build(objets: &[(&str, &str)]) -> BuildPob {
        let items: String = objets
            .iter()
            .enumerate()
            .map(|(i, (_, t))| format!("<Item id=\"{}\">{t}</Item>\n", i + 2))
            .collect();
        let slots: String = objets
            .iter()
            .enumerate()
            .map(|(i, (s, _))| format!("<Slot name=\"{s}\" itemId=\"{}\"/>", i + 2))
            .collect();
        let xml = format!(
            r#"<PathOfBuilding2>
<Build level="90" className="Sorceress" ascendClassName="Stormweaver" mainSocketGroup="1"/>
<Tree activeSpec="1"><Spec nodes="" treeVersion="0_5"/></Tree>
<Skills activeSkillSet="1"><SkillSet id="1">
<Skill enabled="true" mainActiveSkill="1">
<Gem nameSpec="Lightning Bolt" skillId="LightningBoltPlayer" level="20" quality="0"/>
</Skill></SkillSet></Skills>
<Items activeItemSet="1">
<Item id="1">Rarity: RARE
Doom Song
Withered Wand
Implicits: 0
60% increased Lightning Damage
</Item>
{items}
<ItemSet id="1"><Slot name="Weapon 1" itemId="1"/>{slots}</ItemSet>
</Items>
</PathOfBuilding2>"#
        );
        lire_xml(&xml).unwrap()
    }

    const CASQUE_PORTE: &str = "Rarity: RARE\nGrim Veil\nTwig Circlet\nItem Level: 82\nImplicits: 0\n+90 to maximum Life\n+32% to Fire Resistance\n";
    const CASQUE_CIBLE: &str = "Rarity: RARE\nDread Crown\nTwig Circlet\nItem Level: 82\nImplicits: 0\n+160 to maximum Life\n+42% to Fire Resistance\n+43% to Cold Resistance\n";
    const BOTTES_CIBLE: &str = "Rarity: RARE\nGale Track\nStraw Sandals\nItem Level: 82\nImplicits: 0\n+100 to maximum Life\n+30% to Cold Resistance\n";
    const ANNEAU_UNIQUE: &str =
        "Rarity: UNIQUE\nBlackheart\nIron Ring\nImplicits: 0\n+30 to maximum Life\n";

    #[test]
    fn liste_de_courses_du_build() {
        let actuel = build(&[("Helmet", CASQUE_PORTE)]);
        let cible = build(&[
            ("Helmet", CASQUE_CIBLE),
            ("Boots", BOTTES_CIBLE),
            ("Ring 1", ANNEAU_UNIQUE),
        ]);
        let vus = Mutex::new(Vec::new());
        let t0 = std::time::Instant::now();
        let p = planifier(
            &actuel,
            &cible,
            100_000.0,
            &TablePrix::indicative(),
            &AtomicBool::new(false),
            &|i, n, e| vus.lock().unwrap().push((i, n, e.to_string())),
        )
        .unwrap();
        eprintln!("{:.1} s", t0.elapsed().as_secs_f64());
        for x in &p.pieces {
            eprintln!(
                "{} {:?} coût {:?} gain {:?} rang {:?} budget {} autre {:?}",
                x.emplacement,
                std::mem::discriminant(&x.action),
                x.cout,
                x.gain,
                x.rang,
                x.dans_budget,
                x.autre_cout
            );
        }
        // Progression : un appel par emplacement, puis la fin.
        let vus = vus.into_inner().unwrap();
        assert_eq!(vus.last().unwrap().0, vus.last().unwrap().1);
        assert_eq!(p.uniques_a_acheter, 1);
        // Bottes vides : crafter neuf, en tête de liste.
        let bottes = &p.pieces[0];
        assert_eq!(bottes.emplacement, "Boots");
        assert!(matches!(bottes.action, Action::CrafterNeuf { .. }));
        assert_eq!(bottes.rang, Some(1));
        let casque = p.pieces.iter().find(|x| x.emplacement == "Helmet").unwrap();
        assert_eq!(casque.rang, Some(2));
        assert!(casque.dans_budget && casque.gain.is_some_and(|g| g > 0.0));
        assert!(casque.autre_cout.is_some(), "les deux voies sont calculées");
        assert!(matches!(
            p.pieces
                .iter()
                .find(|x| x.emplacement == "Ring 1")
                .unwrap()
                .action,
            Action::AcheterUnique { .. }
        ));
        assert!((p.cout_total - p.cout_dans_budget).abs() < 1e-6);
    }

    #[test]
    fn action_serialisee_en_camel_case() {
        let v = serde_json::to_value(Action::AcheterUnique { nom: "X".into() }).unwrap();
        assert_eq!(
            v,
            serde_json::json!({ "type": "acheterUnique", "nom": "X" })
        );
        let v = serde_json::to_value(Action::Impossible { raison: "r".into() }).unwrap();
        assert_eq!(v["type"], "impossible");
    }

    #[test]
    fn budget_global_rempli_dans_l_ordre() {
        let actuel = build(&[("Helmet", CASQUE_PORTE)]);
        let cible = build(&[("Helmet", CASQUE_CIBLE), ("Boots", BOTTES_CIBLE)]);
        let p = planifier(
            &actuel,
            &cible,
            0.5,
            &TablePrix::indicative(),
            &AtomicBool::new(false),
            &|_, _, _| {},
        )
        .unwrap();
        assert!(p.cout_dans_budget <= 0.5);
        assert!(p.cout_total > p.cout_dans_budget);
        assert!(p.pieces.iter().any(|x| x.rang.is_some() && !x.dans_budget));
    }
}
