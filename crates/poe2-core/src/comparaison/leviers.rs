//! Pistes pour rattraper la cible (carte « Écart » de Copilot) : chaque
//! changement possible vers la cible est essayé seul sur le personnage actuel
//! (une pièce de la cible à la place de la sienne, un support de la cible
//! ajouté à la compétence comparée, un passif de la cible alloué), et le moteur
//! recalcule DPS, EHP, vie, bouclier d'énergie et résistances.
//!
//! Les défenses sont étalonnées sur les stats exportées par Path of Building
//! avec le personnage actuel, comme l'overlay : l'écart calculé par Augur
//! s'ajoute aux valeurs de PoB.

use std::collections::BTreeSet;

use super::{Chiffres, Rapport, bilan_defense, competence_comparee, defense, dps, modeliser};
use crate::pob::{BuildPob, GemmePob};

/// Ce qu'on change sur le personnage actuel.
#[derive(Debug, Clone, PartialEq)]
pub enum Changement {
    /// L'objet de la cible à cet emplacement (PoB : « Helmet », « Ring 1 »…).
    Objet {
        emplacement: String,
        objet: Option<String>,
    },
    /// Un support de la cible ajouté à la compétence comparée.
    Support { competence: String, support: String },
    /// Un passif de la cible alloué (ses lignes de stats).
    Passif { id: u32, lignes: Vec<String> },
}

/// Un changement et les chiffres du personnage actuel une fois fait.
#[derive(Debug, Clone, PartialEq)]
pub struct Levier {
    pub changement: Changement,
    pub chiffres: Chiffres,
}

/// Chiffres du personnage actuel (ceux de [`super::chiffres`]) et de chaque
/// changement vers la cible. Les objets sont essayés pour les emplacements
/// `emplacements` (ceux où l'écart n'est pas atteint).
pub fn leviers(actuel: &BuildPob, cible: &BuildPob, emplacements: &[String]) -> Vec<Levier> {
    let bilan_actuel = bilan_defense(actuel, &[], None);
    let comparee = competence_comparee(actuel).filter(|(_, _, s)| *s);
    let chiffres_de = |modifie: &BuildPob| -> Chiffres {
        let mut rapport = Rapport::default();
        let total = comparee.and_then(|(groupe, gemme, _)| {
            let (perso, _) = modeliser(modifie, groupe, gemme, &[], None, &mut rapport).ok()?;
            dps(&perso).ok().map(|(t, _)| t)
        });
        let d = defense::comparer(actuel, &bilan_actuel, &bilan_defense(modifie, &[], None));
        Chiffres {
            competence: comparee.map(|(_, g, _)| g.nom.clone()),
            dps: total,
            approximatif: !rapport.complet() || !d.etalonnee,
            defenses: d.apres,
        }
    };

    let mut leviers = Vec::new();

    // Objets de la cible, un emplacement à la fois.
    for e in emplacements {
        let Some(o) = cible.objet(e) else { continue };
        let mut m = actuel.clone();
        m.objets.retain(|x| &x.emplacement != e);
        m.objets.push(o.clone());
        leviers.push(Levier {
            changement: Changement::Objet {
                emplacement: e.clone(),
                objet: o.nom.clone().or_else(|| o.base.clone()),
            },
            chiffres: chiffres_de(&m),
        });
    }

    // Supports de la cible pour la compétence comparée.
    if let Some((groupe, gemme, _)) = comparee {
        let presents: BTreeSet<&str> = actuel.groupes[groupe]
            .supports()
            .map(|s| s.skill_id.as_str())
            .collect();
        let supports_cible: Vec<&GemmePob> = cible
            .groupes
            .iter()
            .filter(|g| g.actif && g.actives().any(|a| a.skill_id == gemme.skill_id))
            .flat_map(|g| g.supports())
            .filter(|s| !presents.contains(s.skill_id.as_str()))
            .collect();
        let mut vus = BTreeSet::new();
        for s in supports_cible {
            if !vus.insert(s.skill_id.clone()) {
                continue;
            }
            let mut m = actuel.clone();
            m.groupes[groupe].gemmes.push(s.clone());
            leviers.push(Levier {
                changement: Changement::Support {
                    competence: gemme.nom.clone(),
                    support: s.nom.clone(),
                },
                chiffres: chiffres_de(&m),
            });
        }
    }

    // Passifs de la cible, un à la fois (ceux qui ont des stats connues).
    let arbre = super::donnees::arbre();
    let alloues: BTreeSet<u32> = actuel.passifs.iter().copied().collect();
    let mut vus = BTreeSet::new();
    for id in &cible.passifs {
        if alloues.contains(id) || !vus.insert(*id) {
            continue;
        }
        let Some(lignes) = arbre.passifs.get(&cible.cle_passif(*id)) else {
            continue;
        };
        if lignes.is_empty() {
            continue;
        }
        let mut m = actuel.clone();
        m.passifs.push(*id);
        if let Some(effet) = cible.variantes.get(id) {
            m.variantes.insert(*id, *effet);
        }
        leviers.push(Levier {
            changement: Changement::Passif {
                id: *id,
                lignes: lignes.clone(),
            },
            chiffres: chiffres_de(&m),
        });
    }
    leviers
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calc::stats::TypeDegats;
    use crate::pob;

    fn build(casque: &str, supports: &str, passifs: &str) -> BuildPob {
        let xml = format!(
            r#"<PathOfBuilding2>
<Build level="90" className="Sorceress" ascendClassName="Stormweaver" mainSocketGroup="1"/>
<Tree activeSpec="1"><Spec nodes="{passifs}" treeVersion="1_0"/></Tree>
<Skills activeSkillSet="1"><SkillSet id="1">
<Skill enabled="true" mainActiveSkill="1">
<Gem nameSpec="Lightning Bolt" skillId="LightningBoltPlayer" level="20" quality="0"/>{supports}
</Skill></SkillSet></Skills>
<Items activeItemSet="1"><Item id="1">Rarity: RARE
Doom Song
Withered Wand
Implicits: 0
60% increased Lightning Damage
</Item><Item id="2">Rarity: RARE
Gale Crown
Voltaic Helm
Implicits: 0
{casque}
</Item><ItemSet id="1"><Slot name="Weapon 1" itemId="1"/><Slot name="Helmet" itemId="2"/></ItemSet></Items>
</PathOfBuilding2>"#
        );
        pob::lire_xml(&xml).unwrap()
    }

    const SUPPORT: &str = r#"<Gem nameSpec="Controlled Destruction" skillId="SupportControlledDestructionPlayer" level="1"/>"#;

    #[test]
    fn chaque_changement_vers_la_cible_est_chiffre() {
        let actuel = build("+50 to maximum Life", "", "");
        let cible = build(
            "+90 to maximum Life\n+30% to Cold Resistance",
            SUPPORT,
            "11315",
        );
        let base = super::super::chiffres(&actuel);
        let l = leviers(&actuel, &cible, &["Helmet".to_string()]);
        assert_eq!(l.len(), 3, "{l:#?}");

        // Casque de la cible : +40 vie, +30 % froid, DPS inchangé.
        let casque = &l[0];
        assert!(
            matches!(&casque.changement, Changement::Objet { emplacement, .. } if emplacement == "Helmet")
        );
        let c = &casque.chiffres.defenses;
        assert!((c.vie - base.defenses.vie - 40.0).abs() < 1.0, "{c:?}");
        let froid = |d: &defense::Defenses| d.resistance(TypeDegats::Froid).unwrap().valeur();
        assert!((froid(c) - froid(&base.defenses) - 30.0).abs() < 1e-6);
        assert_eq!(casque.chiffres.dps, base.dps);

        // Support et passif : plus de DPS, défenses inchangées.
        for levier in &l[1..] {
            assert!(
                levier.chiffres.dps.unwrap() > base.dps.unwrap(),
                "{levier:?}"
            );
            assert_eq!(levier.chiffres.defenses.vie, base.defenses.vie);
        }
        assert!(
            matches!(&l[1].changement, Changement::Support { support, .. } if support == "Controlled Destruction")
        );
        assert!(matches!(
            &l[2].changement,
            Changement::Passif { id: 11315, .. }
        ));
    }

    #[test]
    fn rien_a_essayer_quand_la_cible_est_atteinte() {
        let a = build("+50 to maximum Life", SUPPORT, "11315");
        assert!(leviers(&a, &a.clone(), &[]).is_empty());
    }
}
