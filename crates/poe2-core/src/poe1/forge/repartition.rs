//! Répartition d'un budget sur l'équipement pour PoE 1 (idée n°7, lot 3) : même règle que PoE 2
//! ([`crate::forge::repartition`]), coûts en Chaos, crafts du
//! [craft proposé sans cible PoE 1](super::proposition::proposer_sans_cible), gains par Path of
//! Building PoE 1.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};

use super::proposition::{self, CraftProposePoe1, ErreurPropositionPoe1, GainPoe1};
use crate::forge::repartition::{Achat, Part, Repartition, assembler};
use crate::pob::BuildPob;

pub type RepartitionPoe1 = Repartition<CraftProposePoe1>;

/// Répartit `budget` Chaos sur l'équipement porté. `essayer(texte, emplacement)` : gain de l'objet
/// obtenu par Path of Building PoE 1 (`None` si PoB n'a pas pu le calculer).
pub fn repartir(
    actuel: &BuildPob,
    budget: f64,
    prix: &BTreeMap<String, f64>,
    annuler: &AtomicBool,
    progression: &(dyn Fn(usize, usize, &str) + Sync),
    mut essayer: impl FnMut(&str, &str) -> Option<GainPoe1>,
    mut acheter: impl FnMut(&str) -> Vec<Achat>,
) -> Result<RepartitionPoe1, ErreurPropositionPoe1> {
    if prix.len() <= 1 {
        return Err(ErreurPropositionPoe1::SansPrix);
    }
    let emplacements = proposition::emplacements_craftables(actuel);
    let total = emplacements.len();
    let mut parts: Vec<Part<CraftProposePoe1>> = Vec::with_capacity(total);
    let mut options: Vec<Vec<CraftProposePoe1>> = Vec::with_capacity(total);
    let mut dps_calcule = false;
    let mut achats: Vec<Vec<Achat>> = Vec::with_capacity(total);
    for (i, e) in emplacements.iter().enumerate() {
        if annuler.load(Ordering::Relaxed) {
            return Err(ErreurPropositionPoe1::Interrompu);
        }
        progression(i, total, &e.emplacement);
        let mut part = Part {
            emplacement: e.emplacement.clone(),
            objet: e.objet.clone(),
            base: e.base.clone(),
            craft: None,
            meilleur_seul: None,
            options: 0,
            moins_cher: None,
            raison: None,
            approximatif: false,
            achat: None,
            meilleur_achat: None,
            achats: 0,
        };
        let emp = e.emplacement.clone();
        match proposition::proposer_sans_cible(
            actuel,
            &emp,
            budget,
            prix,
            annuler,
            |t| essayer(t, &emp),
            usize::MAX,
        ) {
            Ok(p) => {
                part.options = p.crafts.len();
                part.moins_cher = p.moins_cher;
                part.approximatif = p.gain_inconnu || p.ilvl_suppose;
                dps_calcule |= p.crafts.iter().any(|c| c.gain_dps.is_some());
                if p.crafts.is_empty() {
                    part.raison = Some("aucun craft rentable dans ce budget".into());
                }
                options.push(p.crafts);
            }
            Err(ErreurPropositionPoe1::Interrompu) => {
                return Err(ErreurPropositionPoe1::Interrompu);
            }
            Err(err) => {
                part.raison = Some(err.to_string());
                options.push(Vec::new());
            }
        }
        // Achats comparés (site de trade), une fois les crafts calculés.
        achats.push(acheter(&e.emplacement));
        parts.push(part);
    }
    progression(total, total, "");
    let mut r = assembler(parts, options, achats, budget, |c| (c.cout_moyen, c.gain));
    r.dps_calcule = dps_calcule;
    Ok(r)
}

/// Cours des devises du site de trade de PoE 1 (identifiants « chaos », « divine »…) en Chaos,
/// depuis les prix de la Forge (noms poe.ninja).
pub fn taux_trade(prix: &BTreeMap<String, f64>) -> BTreeMap<String, f64> {
    const DEVISES: [(&str, &str); 14] = [
        ("divine", "Divine Orb"),
        ("exalted", "Exalted Orb"),
        ("alch", "Orb of Alchemy"),
        ("fusing", "Orb of Fusing"),
        ("alt", "Orb of Alteration"),
        ("chrome", "Chromatic Orb"),
        ("jewellers", "Jeweller's Orb"),
        ("regal", "Regal Orb"),
        ("vaal", "Vaal Orb"),
        ("chance", "Orb of Chance"),
        ("annul", "Orb of Annulment"),
        ("gcp", "Gemcutter's Prism"),
        ("scour", "Orb of Scouring"),
        ("mirror", "Mirror of Kalandra"),
    ];
    let mut t = BTreeMap::from([("chaos".to_string(), 1.0)]);
    for (id, nom) in DEVISES {
        if let Some(v) = prix.get(nom).filter(|v| v.is_finite() && **v > 0.0) {
            t.insert(id.to_string(), *v);
        }
    }
    t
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

    const CASQUE: &str = "Rarity: RARE\nGrim Veil\nEternal Burgonet\nItem Level: 84\nImplicits: 0\n+75 to maximum Life\n+32% to Fire Resistance\n";
    const BOTTES: &str = "Rarity: RARE\nGale Track\nTwo-Toned Boots\nItem Level: 84\nImplicits: 0\n+50 to maximum Life\n+20% to Cold Resistance\n";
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

    /// Faux Path of Building : la vie et les résistances de l'objet font l'EHP.
    fn score(texte: &str) -> f64 {
        texte
            .lines()
            .filter_map(|l| {
                let n: f64 = l
                    .trim_start_matches('+')
                    .split(|c: char| !c.is_ascii_digit())
                    .next()?
                    .parse()
                    .ok()?;
                if l.contains("maximum Life") {
                    Some(n * 0.05)
                } else if l.contains("Resistance") {
                    Some(n * 0.03)
                } else {
                    None
                }
            })
            .sum()
    }

    #[test]
    fn repartit_le_budget_poe1() {
        let actuel = build(&[("Helmet", CASQUE), ("Boots", BOTTES), ("Ring 1", ANNEAU)]);
        let base = |emp: &str| {
            score(match emp {
                "Helmet" => CASQUE,
                _ => BOTTES,
            })
        };
        let essais = std::cell::Cell::new(0);
        let r = repartir(
            &actuel,
            200.0,
            &prix(),
            &AtomicBool::new(false),
            &|_, _, _| {},
            |t, emp| {
                essais.set(essais.get() + 1);
                assert_ne!(emp, "Ring 1", "l'unique n'est pas essayé");
                Some(GainPoe1 {
                    dps: None,
                    ehp: score(t) - base(emp),
                })
            },
            |_| Vec::new(),
        )
        .unwrap();
        for p in &r.parts {
            eprintln!(
                "{} {:?} options {} meilleur {:?} raison {:?}",
                p.emplacement,
                p.craft
                    .as_ref()
                    .map(|c| (c.cout_moyen, c.gain, c.mods.clone())),
                p.options,
                p.meilleur_seul.as_ref().map(|c| (c.cout_moyen, c.gain)),
                p.raison
            );
        }
        eprintln!("essais PoB : {}", essais.get());
        assert_eq!(r.parts.len(), 2, "casque et bottes seulement");
        assert!(r.cout <= 200.0 + 1e-6);
        assert!(r.gain > 0.0);
        assert!(r.parts.iter().any(|p| p.craft.is_some()));
        for c in r.parts.iter().filter_map(|p| p.craft.as_ref()) {
            assert!(c.gain > 0.0 && !c.mods.is_empty());
            // L'objectif garde les mods portés utiles (vie, résistance) en plus du nouveau.
            assert!(
                c.demande.voulus.len() > c.mods.len(),
                "{:?}",
                c.demande.voulus
            );
        }
    }

    #[test]
    fn sans_prix_refuse() {
        let actuel = build(&[("Helmet", CASQUE)]);
        let r = repartir(
            &actuel,
            100.0,
            &BTreeMap::new(),
            &AtomicBool::new(false),
            &|_, _, _| {},
            |_, _| None,
            |_| Vec::new(),
        );
        assert!(matches!(r, Err(ErreurPropositionPoe1::SansPrix)));
    }

    #[test]
    fn taux_du_site_de_trade() {
        let t = taux_trade(&BTreeMap::from([
            ("Divine Orb".to_string(), 150.0),
            ("Orb of Fusing".to_string(), 0.4),
        ]));
        assert_eq!(t.get("chaos"), Some(&1.0));
        assert_eq!(t.get("divine"), Some(&150.0));
        assert_eq!(t.get("fusing"), Some(&0.4));
        assert_eq!(t.get("exalted"), None);
    }
}
