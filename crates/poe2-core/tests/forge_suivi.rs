//! Overlay de Forge : un vrai objet copié en jeu (Ctrl+Alt+C) suivi sur un plan calculé.

use poe2_core::forge::WantedAffix;
use poe2_core::forge::atelier::{DemandePlan, affixes, bases, planifier};
use poe2_core::forge::prix::TablePrix;
use poe2_core::forge::suivi::{ErreurSuivi, PlanActif, conseiller};
use poe2_core::parser::parser;
use std::sync::atomic::AtomicBool;

fn corpus(nom: &str) -> String {
    let chemin = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/corpus/objets/");
    std::fs::read_to_string(format!("{chemin}{nom}")).unwrap()
}

/// Plan Vie + Feu + Foudre sur Ornate Cuffs niveau 78 (base des gants du corpus).
fn plan(textes: &[&str]) -> PlanActif {
    let id = bases()
        .unwrap()
        .into_iter()
        .find(|b| b.nom == "Ornate Cuffs")
        .unwrap()
        .id;
    let a = affixes(&id, 78).unwrap();
    let voulus = textes
        .iter()
        .map(|t| {
            let g = a.affixes.iter().find(|g| g.libelle.contains(t)).unwrap();
            WantedAffix {
                group: g.group,
                family: g.family,
                max_tier: u8::MAX,
                nature: Default::default(),
            }
        })
        .collect();
    let demande = DemandePlan {
        rune: None,
        base_id: id,
        ilvl: 78,
        voulus,
        exclues: vec![],
        objet_depart: None,
        stock: None,
        finitions: Default::default(),
    };
    planifier(&demande, &TablePrix::indicative(), &AtomicBool::new(false))
        .unwrap()
        .1
}

#[test]
fn gants_du_corpus_au_but() {
    let actif = plan(&["maximum Life", "Fire Resistance", "Lightning Resistance"]);
    let objet = parser(&corpus("reel-rare-gants-avance.txt")).unwrap();
    let c = conseiller(&actif, &objet).unwrap();
    assert_eq!(c.mods.len(), 6);
    assert!(c.mods.iter().all(|m| m.reconnu), "{:#?}", c.mods);
    let voulus: Vec<u8> = c.mods.iter().filter_map(|m| m.voulu).collect();
    assert_eq!(voulus.len(), 3, "{:#?}", c.mods);
    assert!(c.conseil.goal_reached);
}

#[test]
fn objet_magique_en_cours() {
    let actif = plan(&["maximum Life", "Fire Resistance"]);
    let texte = "Item Class: Gloves\nRarity: Magic\nAthlete's Ornate Cuffs\n--------\nItem Level: 78\n--------\n\
{ Prefix Modifier \"Athlete's\" (Tier: 1) — Life }\n+136(120-149) to maximum Life\n";
    let objet = parser(texte).unwrap();
    let c = conseiller(&actif, &objet).unwrap();
    assert_eq!(c.mods[0].voulu, Some(0));
    assert!(!c.conseil.goal_reached);
    assert!(c.conseil.action.is_some(), "une action est conseillée");
    assert!(c.conseil.cost_to_go.unwrap() < actif.expected_cost);

    // copie simple : on ne sait pas quels mods sont des préfixes
    let simple = "Item Class: Gloves\nRarity: Magic\nAthlete's Ornate Cuffs\n--------\nItem Level: 78\n--------\n+136 to maximum Life\n";
    assert_eq!(
        conseiller(&actif, &parser(simple).unwrap()).unwrap_err(),
        ErreurSuivi::CopieSimple
    );
    // autre base
    let bague = parser(&corpus("rare-bague-avance.txt")).unwrap();
    assert!(matches!(
        conseiller(&actif, &bague),
        Err(ErreurSuivi::AutreBase(_))
    ));
}

/// Essais enchaînés (demande de Max du 19/11/2026) : chaque Ctrl+Alt+C sur l'objet en cours dit si
/// l'essai précédent a fait avancer le plan.
#[test]
fn essais_enchaines() {
    use poe2_core::forge::enchainement::{Serie, Verdict};
    let actif = plan(&["maximum Life", "Fire Resistance"]);
    let normal =
        "Item Class: Gloves\nRarity: Normal\nOrnate Cuffs\n--------\nItem Level: 78\n--------\n";
    let bon = "Item Class: Gloves\nRarity: Magic\nAthlete's Ornate Cuffs\n--------\nItem Level: 78\n--------\n\
{ Prefix Modifier \"Athlete's\" (Tier: 1) — Life }\n+136(120-149) to maximum Life\n";
    let mauvais = "Item Class: Gloves\nRarity: Magic\nOrnate Cuffs of the Fox\n--------\nItem Level: 78\n--------\n\
{ Suffix Modifier \"of the Fox\" (Tier: 1) — Attribute }\n+(5-8) to Dexterity\n";
    let mut serie = Serie::default();
    let mut copier = |texte: &str| {
        let c = conseiller(&actif, &parser(texte).unwrap()).unwrap();
        serie.suivre(c.repere(texte))
    };
    assert_eq!(copier(normal), None, "première copie : rien à comparer");
    let e = copier(bon).unwrap();
    assert_eq!(e.verdict, Verdict::Reussi);
    assert_eq!(e.essais, 1);
    assert!(e.depense > 0.0);
    assert!(e.reste < e.reste_avant);
    assert_eq!(copier(bon).unwrap().verdict, Verdict::MemeObjet);
    let e = copier(mauvais).unwrap();
    assert_eq!(e.verdict, Verdict::Rate);
    assert_eq!(e.essais, 2);
}

/// Objet de départ (demande de Max du 10/11/2026) : le plan repart d'un objet déjà en possession.
mod objet_de_depart {
    use super::*;
    use poe2_core::forge::atelier::{ErreurAtelier, analyser_objet};
    use poe2_core::forge::moteur::Rarity;

    const MAGIQUE: &str = "Item Class: Gloves\nRarity: Magic\nAthlete's Ornate Cuffs\n--------\nItem Level: 78\n--------\n\
{ Prefix Modifier \"Athlete's\" (Tier: 1) — Life }\n+136(120-149) to maximum Life\n";

    fn demande(textes: &[&str], depart: Option<String>) -> DemandePlan {
        let id = bases()
            .unwrap()
            .into_iter()
            .find(|b| b.nom == "Ornate Cuffs")
            .unwrap()
            .id;
        let a = affixes(&id, 78).unwrap();
        let voulus = textes
            .iter()
            .map(|t| {
                let g = a.affixes.iter().find(|g| g.libelle.contains(t)).unwrap();
                WantedAffix {
                    group: g.group,
                    family: g.family,
                    max_tier: u8::MAX,
                    nature: Default::default(),
                }
            })
            .collect();
        DemandePlan {
            rune: None,
            base_id: id,
            ilvl: 78,
            voulus,
            exclues: vec![],
            objet_depart: depart,
            stock: None,
            finitions: Default::default(),
        }
    }

    #[test]
    fn analyser_un_objet_magique() {
        let o = analyser_objet(MAGIQUE).unwrap();
        assert_eq!(o.base_nom, "Ornate Cuffs");
        assert_eq!(o.classe, "Gloves");
        assert_eq!(o.ilvl, Some(78));
        assert_eq!(o.rarete, Rarity::Magic);
        assert_eq!(o.mods.len(), 1);
        assert!(o.mods[0].reconnu);

        let rare = analyser_objet(&corpus("reel-rare-gants-avance.txt")).unwrap();
        assert_eq!(rare.rarete, Rarity::Rare);
        assert_eq!(rare.mods.len(), 6);
        assert!(rare.mods.iter().all(|m| m.reconnu), "{:#?}", rare.mods);

        assert!(matches!(
            analyser_objet("n'importe quoi"),
            Err(ErreurAtelier::ObjetDepart(_))
        ));
    }

    #[test]
    fn plan_depuis_un_objet_magique() {
        let voulus = ["maximum Life", "Fire Resistance"];
        let annuler = AtomicBool::new(false);
        let table = TablePrix::indicative();
        let (neuf, _) = planifier(&demande(&voulus, None), &table, &annuler).unwrap();
        assert!(neuf.depart.is_none());
        let (r, actif) =
            planifier(&demande(&voulus, Some(MAGIQUE.into())), &table, &annuler).unwrap();
        let mods = r.depart.as_ref().unwrap();
        assert_eq!(mods[0].voulu, Some(0));
        assert!(
            r.plan.expected_cost < neuf.plan.expected_cost,
            "objet {} / base neuve {}",
            r.plan.expected_cost,
            neuf.plan.expected_cost
        );
        let mc = r.plan.mc.as_ref().unwrap();
        assert!(
            (mc.mean_cost - r.plan.expected_cost).abs() < 0.05 * r.plan.expected_cost,
            "solveur {} / moteur {}",
            r.plan.expected_cost,
            mc.mean_cost
        );
        // l'objet est déjà payé : seules les bases après un abandon s'achètent
        let base = |p: &poe2_core::forge::atelier::ResultatPlan| {
            p.plan
                .shopping
                .iter()
                .find(|l| l.id == "__base")
                .map_or(0.0, |l| l.expected_count)
        };
        assert!(base(&neuf) >= 1.0);
        assert!(base(&r) < base(&neuf));
        // l'overlay suit ensuite le plan sur le même objet
        let c = conseiller(&actif, &parser(MAGIQUE).unwrap()).unwrap();
        assert!(c.conseil.action.is_some());
    }

    /// Flux (1.0) : l'objet porte une résistance au froid, la résistance au feu est voulue. Le plan le
    /// moins cher convertit le mod avec un Blazing Flux au lieu de crafter la résistance au feu.
    #[test]
    fn flux_sur_un_objet_de_depart() {
        let texte = format!(
            "{MAGIQUE}{{ Suffix Modifier \"of the Walrus\" (Tier: 4) — Elemental, Cold, Resistance }}\n\
+28(26-30)% to Cold Resistance\n"
        );
        let mut table = TablePrix::indicative();
        let saisie = [("blazing_flux".to_string(), 0.5)].into_iter().collect();
        table.saisir(&saisie).unwrap();
        let annuler = AtomicBool::new(false);
        let voulus = ["maximum Life", "Fire Resistance"];
        let (r, actif) =
            planifier(&demande(&voulus, Some(texte.clone())), &table, &annuler).unwrap();
        let flux = r.plan.flux.as_ref().expect("plan avec Flux");
        assert_eq!(flux.id, "blazing_flux");
        assert_eq!(
            flux.text,
            "Blazing Flux : la résistance au froid devient résistance au feu"
        );
        // l'objet porte déjà tout : le Flux seul
        assert!(
            (r.plan.expected_cost - 0.5).abs() < 1e-6,
            "{}",
            r.plan.expected_cost
        );
        assert!(r.plan.shopping.iter().any(|l| l.id == "blazing_flux"));
        // l'overlay annonce le Flux une fois l'objectif du solveur atteint
        let c = conseiller(&actif, &parser(&texte).unwrap()).unwrap();
        assert!(c.conseil.goal_reached);
        assert_eq!(
            c.finition.as_ref().map(|f| f.text.as_str()),
            Some(flux.text.as_str())
        );
        assert_eq!((flux.from.as_str(), flux.to.as_str()), ("froid", "feu"));
        assert!(!c.flux_au_hasard);
        // une résistance à la foudre en plus : le Flux tirerait l'une des deux
        let rare = texte.replace(
            "Rarity: Magic\nAthlete's Ornate Cuffs",
            "Rarity: Rare\nDoom Grip\nOrnate Cuffs",
        );
        let deux = format!(
            "{rare}{{ Suffix Modifier \"of the Squall\" (Tier: 6) — Elemental, Lightning, Resistance }}\n\
+14(11-15)% to Lightning Resistance\n"
        );
        let c2 = conseiller(&actif, &parser(&deux).unwrap()).unwrap();
        assert!(c2.conseil.goal_reached);
        assert!(c2.flux_au_hasard);

        // Flux exclu : plan sans Flux, plus cher
        let mut sans = demande(&voulus, Some(texte));
        sans.exclues.push("blazing_flux".into());
        let (r2, _) = planifier(&sans, &table, &annuler).unwrap();
        assert!(r2.plan.flux.is_none());
        assert!(r2.plan.expected_cost > r.plan.expected_cost);
    }

    /// Le Flux convertit un mod tiré au hasard : jamais de variante si un autre voulu est un mod qu'il
    /// convertirait (résistances au froid et au feu voulues : le Blazing Flux ne sert pas).
    #[test]
    fn pas_de_flux_si_un_autre_voulu_serait_converti() {
        let mut table = TablePrix::indicative();
        let saisie = [
            ("blazing_flux".to_string(), 0.0),
            ("chilling_flux".to_string(), 0.0),
            ("crackling_flux".to_string(), 0.0),
            ("void_flux".to_string(), 0.0),
        ]
        .into_iter()
        .collect();
        table.saisir(&saisie).unwrap();
        let (r, _) = planifier(
            &demande(
                &["Fire Resistance", "Cold Resistance", "Lightning Resistance"],
                None,
            ),
            &table,
            &AtomicBool::new(false),
        )
        .unwrap();
        assert!(r.plan.flux.is_none());
    }

    /// Un mod que Forge ne retrouve pas compte comme un mauvais mod de son côté ; le moteur exact le
    /// remplace par un mod hors objectif pour la vérification.
    #[test]
    fn mod_inconnu() {
        let texte = format!(
            "{MAGIQUE}{{ Suffix Modifier \"of Nowhere\" (Tier: 1) }}\n+3 to Nothing At All\n"
        );
        let (r, _) = planifier(
            &demande(&["maximum Life", "Fire Resistance"], Some(texte)),
            &TablePrix::indicative(),
            &AtomicBool::new(false),
        )
        .unwrap();
        let mods = r.depart.as_ref().unwrap();
        assert_eq!(mods.len(), 2);
        assert!(!mods[1].reconnu);
        let mc = r
            .plan
            .mc
            .as_ref()
            .expect("objet remplacé pour le moteur exact");
        assert!(
            (mc.mean_cost - r.plan.expected_cost).abs() < 0.05 * r.plan.expected_cost,
            "solveur {} / moteur {}",
            r.plan.expected_cost,
            mc.mean_cost
        );
    }

    #[test]
    fn objet_deja_au_but() {
        let voulus = ["maximum Life", "Fire Resistance", "Lightning Resistance"];
        let (r, _) = planifier(
            &demande(&voulus, Some(corpus("reel-rare-gants-avance.txt"))),
            &TablePrix::indicative(),
            &AtomicBool::new(false),
        )
        .unwrap();
        assert_eq!(r.plan.expected_cost, 0.0);
    }

    #[test]
    fn texte_vide_base_neuve() {
        let voulus = ["maximum Life"];
        let table = TablePrix::indicative();
        let annuler = AtomicBool::new(false);
        let (r, _) = planifier(&demande(&voulus, Some("  \n".into())), &table, &annuler).unwrap();
        assert!(r.depart.is_none());
    }

    #[test]
    fn objets_refuses() {
        let voulus = ["maximum Life"];
        let table = TablePrix::indicative();
        let annuler = AtomicBool::new(false);
        let erreur =
            |texte: String| match planifier(&demande(&voulus, Some(texte)), &table, &annuler) {
                Err(ErreurAtelier::ObjetDepart(m)) => m,
                Err(e) => panic!("{e}"),
                Ok(_) => panic!("accepté"),
            };
        // autre base
        assert!(erreur(corpus("rare-bague-avance.txt")).contains("pas la base"));
        // autre niveau d'objet
        assert!(erreur(MAGIQUE.replace("Item Level: 78", "Item Level: 70")).contains("niveau"));
        // copie simple
        let simple = "Item Class: Gloves\nRarity: Magic\nAthlete's Ornate Cuffs\n--------\nItem Level: 78\n--------\n+136 to maximum Life\n";
        assert!(erreur(simple.into()).contains("Ctrl+Alt+C"));
    }
}

/// Sceptre copié en jeu en 1.0 : « +1 to Level of all Minion Skills » est passé en préfixe
/// (« Taskmaster's ») ; il reprend le poids de la 0.5 et il est reconnu.
#[test]
fn mod_deplace_en_1_0_reconnu() {
    let texte = "Item Class: Sceptres\nRarity: Rare\nCorruption Gnarl\nRattling Sceptre\n--------\n\
Spirit: 100\n--------\nRequires: Level 8\n--------\nItem Level: 12\n--------\n\
Grants Skill: Level 7 Skeletal Warrior Minion\n--------\n\
{ Prefix Modifier \"Beryl\" (Tier: 11) — Mana }\n+12(10-14) to maximum Mana\n\
{ Prefix Modifier \"Taskmaster's\" (Tier: 4) — Minion, Gem }\n+1 to Level of all Minion Skills\n\
{ Suffix Modifier \"of the Flatworm\" (Tier: 8) — Life, Minion }\n\
Allies in your Presence Regenerate 3.2(3.1-4) Life per second\n";
    let o = poe2_core::forge::atelier::analyser_objet(texte).unwrap();
    assert_eq!(o.base_nom, "Rattling Sceptre");
    assert!(
        o.mods.iter().all(|m| m.reconnu && !m.sans_poids),
        "{:#?}",
        o.mods
    );
}

/// Baguette copiée en 1.0 : « +1 to Level of all Spell Skills » (« Mage's », préfixe en 1.0) n'avait
/// pas de poids avant les données Craft of Exile 1.0 (16/12/2026) ; il est maintenant reconnu avec son
/// poids. (Un mod sans poids reste nommé comme connu : test `tiers_poids_et_mods_sans_poids`.)
#[test]
fn mod_sans_poids_nomme() {
    let texte = "Item Class: Wands\nRarity: Rare\nDoom Song\nWithered Wand\n--------\n\
Item Level: 12\n--------\n\
{ Prefix Modifier \"Beryl\" (Tier: 11) — Mana }\n+12(10-14) to maximum Mana\n\
{ Prefix Modifier \"Mage's\" (Tier: 3) — Caster, Gem }\n+1 to Level of all Spell Skills\n";
    let o = poe2_core::forge::atelier::analyser_objet(texte).unwrap();
    let m: Vec<(bool, bool)> = o.mods.iter().map(|m| (m.reconnu, m.sans_poids)).collect();
    assert_eq!(m, [(true, false), (true, false)], "{:#?}", o.mods);
}

/// Le mod Minion des sceptres (déplacé à la 1.0) peut être un objectif : plan calculé, coût fini.
/// Depuis les données Craft of Exile 1.0 (16/12/2026), ses poids sont ceux du complément, plus des
/// poids 0.5 reportés.
#[test]
fn objectif_minion_sur_sceptre() {
    let id = bases()
        .unwrap()
        .into_iter()
        .find(|b| b.nom == "Rattling Sceptre")
        .unwrap()
        .id;
    let a = affixes(&id, 80).unwrap();
    let g = a
        .affixes
        .iter()
        .find(|g| g.libelle.contains("Level of all Minion Skills") && !g.desecre)
        .unwrap();
    assert!(g.part > 0.0, "{g:?}");
    assert_eq!(g.paliers.len(), 4);
    let demande = DemandePlan {
        rune: None,
        base_id: id,
        ilvl: 80,
        voulus: vec![WantedAffix {
            group: g.group,
            family: g.family,
            max_tier: 2,
            nature: Default::default(),
        }],
        exclues: vec![],
        objet_depart: None,
        stock: None,
        finitions: Default::default(),
    };
    let (r, _) = planifier(&demande, &TablePrix::indicative(), &AtomicBool::new(false)).unwrap();
    assert_eq!(r.poids_reportes, 0);
    assert!(r.plan.expected_cost.is_finite() && r.plan.expected_cost > 0.0);
}
