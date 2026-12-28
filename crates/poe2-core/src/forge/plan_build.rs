//! Plan de craft du build entier (Copilot, lot B de l'idée de Max du 28/12/2026).
//!
//! Pour chaque emplacement de la cible, Augur décide quoi faire :
//!
//! - objet déjà atteint : rien ;
//! - unique : il s'achète ;
//! - sinon, deux voies sont calculées et la plus rentable (gain par Exalted) est gardée :
//!   améliorer l'objet porté (meilleur craft de [`super::proposition`]) ou crafter l'objet de la
//!   cible en entier depuis une base neuve ([`super::generation`]).
//!
//! Les pièces sont ensuite classées : d'abord les emplacements vides (rien d'équipé : pas de gain
//! calculable, mais une pièce entière qui manque), du moins cher au plus cher, puis par gain par
//! Exalted. Le budget global est rempli dans cet ordre : une pièce qui ne tient plus est sautée, les
//! suivantes moins chères peuvent encore passer.

use super::generation::{self, Depart, Variante};
use super::prix::TablePrix;
use super::proposition::{self, CraftPropose};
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

/// Gain par Exalted d'une voie (le coût est borné à 1 Exalted pour ne pas exploser).
fn rendement(gain: Option<f64>, cout: f64) -> f64 {
    gain.unwrap_or(0.0) / cout.max(1.0)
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
            continue;
        }
        if o.cible_unique {
            piece.action = Action::AcheterUnique {
                nom: o.cible.clone().unwrap_or_default(),
            };
            pieces.push(piece);
            continue;
        }
        // Voie 1 : améliorer l'objet porté.
        let ameliorer =
            proposition::proposer(actuel, cible, &o.emplacement, budget, table, annuler)
                .ok()
                .and_then(|p| p.crafts.into_iter().next());
        // Voie 2 : l'objet de la cible en entier.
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
                piece.action = Action::CrafterNeuf {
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
                piece.action = Action::Ameliorer { craft: c };
            }
            _ => {
                piece.action = Action::Impossible {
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

    // Liste de courses : emplacements vides d'abord (du moins cher), puis gain par Exalted.
    let mut a_faire: Vec<usize> = (0..pieces.len())
        .filter(|&k| pieces[k].cout.is_some())
        .collect();
    a_faire.sort_by(|&a, &b| {
        let (pa, pb) = (&pieces[a], &pieces[b]);
        let vide = |p: &Piece| p.porte.is_none();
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
