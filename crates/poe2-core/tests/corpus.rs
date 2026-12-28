//! Parseur d'objets sur le corpus de `tests/corpus/objets/`.

use std::path::{Path, PathBuf};

use poe2_core::parser::{self, Affixe, ErreurParse, GenreMod, Rarete};

fn dossier() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/corpus/objets")
}

fn lire(nom: &str) -> String {
    std::fs::read_to_string(dossier().join(nom)).expect(nom)
}

fn objet(nom: &str) -> parser::Objet {
    parser::parser(&lire(nom)).unwrap_or_else(|e| panic!("{nom} : {e}"))
}

#[test]
fn taux_de_reussite_du_corpus() {
    let mut ok = 0usize;
    let mut echecs = Vec::new();
    for e in std::fs::read_dir(dossier()).unwrap().flatten() {
        let p = e.path();
        if p.extension().and_then(|x| x.to_str()) != Some("txt") {
            continue;
        }
        let texte = std::fs::read_to_string(&p).unwrap();
        match parser::parser(&texte) {
            Ok(o) if o.lignes_inconnues.is_empty() => ok += 1,
            Ok(o) => echecs.push(format!(
                "{} : lignes inconnues {:?}",
                p.display(),
                o.lignes_inconnues
            )),
            Err(err) => echecs.push(format!("{} : {err}", p.display())),
        }
    }
    let total = ok + echecs.len();
    println!("corpus : {ok}/{total} objets reconnus");
    assert!(total > 0);
    // Objectif du sprint : 99 %. Le corpus actuel doit passer à 100 %.
    assert!(echecs.is_empty(), "{}", echecs.join("\n"));
}

#[test]
fn invalides_refuses() {
    for e in std::fs::read_dir(dossier().join("invalides"))
        .unwrap()
        .flatten()
    {
        let texte = std::fs::read_to_string(e.path()).unwrap();
        assert!(
            parser::parser(&texte).is_err(),
            "{} accepté",
            e.path().display()
        );
    }
    assert_eq!(
        parser::parser(&lire("invalides/client-francais.txt")),
        Err(ErreurParse::LangueNonPriseEnCharge)
    );
    assert_eq!(parser::parser(""), Err(ErreurParse::Vide));
    assert!(matches!(
        parser::parser(&"a".repeat(100_000)),
        Err(ErreurParse::TropLong(_))
    ));
}

#[test]
fn rare_simple() {
    let o = objet("rare-baguette.txt");
    assert_eq!(o.classe.as_deref(), Some("Wands"));
    assert_eq!(o.rarete, Rarete::Rare);
    assert_eq!(o.nom.as_deref(), Some("Doom Song"));
    assert_eq!(o.base, "Withered Wand");
    assert_eq!(o.niveau_objet, Some(79));
    assert_eq!(o.exigences.niveau, Some(52));
    assert_eq!(o.exigences.intelligence, Some(89));
    assert!(o.corrompu);
    assert!(!o.avance);
    let modeles: Vec<_> = o.mods.iter().map(|m| m.modele.as_str()).collect();
    assert_eq!(
        modeles,
        [
            "Grants Skill: Level # Chaos Bolt",
            "Adds # to # Fire Damage to Spells",
            "+# to maximum Mana",
            "#% increased Spell Damage",
            "+# to Level of all Spell Skills",
            "+#% to Fire Resistance",
        ]
    );
    assert_eq!(o.mods[1].valeurs, vec![7.0, 14.0]);
}

#[test]
fn rare_avance() {
    let o = objet("rare-casque-avance.txt");
    assert!(o.avance);
    assert_eq!(o.qualite, Some(20));
    let es = o.propriete("Energy Shield").unwrap();
    assert_eq!(es.valeur, "142");
    assert!(es.augmentee);
    assert_eq!(o.emplacements.as_deref(), Some("S S"));
    assert_eq!(o.mods_de_genre(GenreMod::Rune).count(), 1);
    let explicites: Vec<_> = o.mods_de_genre(GenreMod::Explicite).collect();
    assert_eq!(explicites.len(), 4);
    let vie = explicites[1];
    assert_eq!(vie.texte, "+89 to maximum Life");
    assert_eq!(vie.plages, vec![Some((85.0, 99.0))]);
    let e = vie.entete.as_ref().unwrap();
    assert_eq!(
        (e.affixe, e.nom.as_deref(), e.palier),
        (Affixe::Prefixe, Some("Robust"), Some(2))
    );
    assert_eq!(e.tags, vec!["Life"]);
    let froid = explicites[3];
    assert_eq!(froid.valeurs, vec![-10.0]);
    assert_eq!(froid.plages, vec![Some((-12.0, -8.0))]);
    assert_eq!(froid.entete.as_ref().unwrap().affixe, Affixe::Suffixe);
}

#[test]
fn implicite_avance_et_note() {
    let o = objet("rare-bague-avance.txt");
    let imp: Vec<_> = o.mods_de_genre(GenreMod::Implicite).collect();
    assert_eq!(imp.len(), 1);
    assert_eq!(imp[0].modele, "+#% to Fire Resistance");
    assert_eq!(imp[0].entete.as_ref().unwrap().affixe, Affixe::Implicite);
    assert_eq!(o.note.as_deref(), Some("~price 2 exalted"));
    assert_eq!(o.mods_de_genre(GenreMod::Explicite).count(), 3);
}

#[test]
fn magique_normal() {
    let o = objet("magique-amulette.txt");
    assert_eq!(o.rarete, Rarete::Magique);
    assert_eq!(o.nom, None);
    assert_eq!(o.base, "Glowing Amber Amulet of the Wind");
    assert_eq!(o.mods_de_genre(GenreMod::Implicite).count(), 1);
    assert_eq!(o.mods_de_genre(GenreMod::Explicite).count(), 2);

    let o = objet("normal-bouclier.txt");
    assert_eq!(o.rarete, Rarete::Normal);
    assert_eq!(o.propriete("Armour").unwrap().valeur, "29");
    assert_eq!(o.propriete("Block chance").unwrap().valeur, "25%");
}

#[test]
fn uniques() {
    let o = objet("unique-gants.txt");
    assert_eq!(o.nom.as_deref(), Some("Hand of Ash"));
    assert_eq!(o.exigences.dexterite, Some(21));
    assert_eq!(o.mods.len(), 4);
    assert_eq!(
        o.texte_saveur.as_deref(),
        Some("The fire in his palm\nnever touched his sleeve.")
    );

    let o = objet("unique-arme-avance.txt");
    assert!(o.miroir);
    assert_eq!(o.propriete("Attacks per Second").unwrap().valeur, "1.40");
    assert_eq!(o.mods.len(), 3);
    assert!(
        o.mods
            .iter()
            .all(|m| m.entete.as_ref().unwrap().affixe == Affixe::Unique)
    );
    assert_eq!(o.mods[0].valeurs, vec![1.0, 40.0]);
    assert_eq!(o.mods[0].plages, vec![None, Some((30.0, 50.0))]);
    assert_eq!(o.mods[2].texte, "Lightning Damage from Hits Shocks Enemies");
}

#[test]
fn gemme_devise_non_identifie() {
    let o = objet("gemme.txt");
    assert_eq!(o.rarete, Rarete::Gemme);
    assert_eq!(o.base, "Fireball");
    assert_eq!(o.propriete("Cast Time").unwrap().valeur, "1.20 sec");
    assert_eq!(o.exigences.niveau, Some(30));

    let o = objet("devise.txt");
    assert_eq!(o.rarete, Rarete::Devise);
    assert_eq!(o.taille_pile, Some((7, 20)));

    let o = objet("rare-non-identifie.txt");
    assert!(o.non_identifie);
    assert_eq!(o.nom, None);
    assert_eq!(o.base, "Votive Raiment");
    assert!(o.mods.is_empty());
}

#[test]
fn desacralise_et_drapeaux() {
    let o = objet("rare-desacralise-avance.txt");
    assert!(o.corrompu && o.sanctifie);
    let d: Vec<_> = o.mods_de_genre(GenreMod::Desacralise).collect();
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].entete.as_ref().unwrap().palier, None);
    assert_eq!(
        o.mods[2].entete.as_ref().unwrap().tags,
        Vec::<String>::new()
    );
}

#[test]
fn fins_de_ligne_windows() {
    let o = objet("rare-fins-de-ligne-windows.txt");
    assert_eq!(o.base, "Attuned Wand");
    assert_eq!(o.mods[0].modele, "+# to maximum Mana");
}

/// Objets **réels**, copiés en jeu par Max (client anglais, Ctrl+Alt+C) dans
/// poe2-craft-assistant. Sur ce client, Ctrl+C et Ctrl+Alt+C donnent le même
/// texte avec en-têtes de mods.
#[test]
fn reels_gants_et_baton() {
    let o = objet("reel-rare-gants-avance.txt");
    assert!(o.avance);
    assert_eq!(o.classe.as_deref(), Some("Gloves"));
    assert_eq!(o.base, "Ornate Cuffs");
    assert_eq!(o.niveau_objet, Some(78));
    assert_eq!(o.qualite, Some(20));
    assert_eq!(o.exigences.force, Some(39));
    let ex: Vec<_> = o.mods_de_genre(GenreMod::Explicite).collect();
    assert_eq!(ex.len(), 6);
    let e = ex[0].entete.as_ref().unwrap();
    assert_eq!(
        (e.affixe, e.nom.as_deref(), e.palier),
        (Affixe::Prefixe, Some("Athlete's"), Some(1))
    );
    assert_eq!(ex[0].plages, vec![Some((120.0, 149.0))]);
    // « Adds 1 to 4(4-6) » : seule la seconde valeur a une plage.
    assert_eq!(ex[2].modele, "Adds # to # Lightning damage to Attacks");
    assert_eq!(ex[2].plages, vec![None, Some((4.0, 6.0))]);
    assert_eq!(ex[5].entete.as_ref().unwrap().affixe, Affixe::Suffixe);

    let o = objet("reel-rare-baton-avance.txt");
    assert_eq!(o.base, "Roaring Staff");
    assert_eq!(o.emplacements.as_deref(), Some("S S"));
    assert_eq!(o.mods_de_genre(GenreMod::Rune).count(), 2);
    // « Grants Skill: Level 12 Unleash » compte comme un mod explicite sans
    // en-tête, comme sur la baguette du corpus.
    assert_eq!(o.mods_de_genre(GenreMod::Explicite).count(), 7);
}

/// Qualité de catalyseur (relevés de Max du 01/11/2026, client 0.5.5e) : la copie donne les
/// valeurs avant qualité, le jeu applique la valeur tronquée (3 × 1,4 = 4,2 → 4 ; 14 × 1,2 =
/// 16,8 → 16 ; 24 × 1,2 = 28,8 → 28), mesuré sur le niveau d'Arc et les résistances.
#[test]
fn reels_qualite_de_catalyseur_appliquee() {
    let a = objet("reel-rare-amulette-qualite-avance.txt");
    let niveaux = a
        .mods
        .iter()
        .find(|m| m.modele == "+# to Level of all Spell Skills")
        .unwrap();
    assert_eq!(niveaux.entete.as_ref().unwrap().augmentation, Some(40.0));
    assert_eq!(niveaux.entete.as_ref().unwrap().tags, vec!["Caster", "Gem"]);
    assert_eq!(niveaux.valeurs_copiees, vec![3.0]);
    assert_eq!(niveaux.valeurs, vec![4.0]);
    assert_eq!(niveaux.texte, "+4 to Level of all Spell Skills");
    let vitesse = a
        .mods
        .iter()
        .find(|m| m.modele == "#% increased Cast Speed")
        .unwrap();
    assert_eq!(vitesse.valeurs, vec![28.0]);
    assert_eq!(vitesse.plages, vec![Some((26.0, 29.0))]);
    // Mods sans marque : inchangés.
    let mana = a
        .mods
        .iter()
        .find(|m| m.modele == "+# to maximum Mana")
        .unwrap();
    assert_eq!(mana.valeurs, vec![118.0]);
    assert!(a.lignes_inconnues.is_empty());

    let r = objet("reel-rare-anneau-qualite-avance.txt");
    let texte = |modele: &str| {
        r.mods
            .iter()
            .find(|m| m.modele == modele)
            .unwrap()
            .texte
            .clone()
    };
    assert_eq!(
        texte("+#% to all Elemental Resistances"),
        "+16% to all Elemental Resistances"
    );
    assert_eq!(
        texte("#% increased Lightning Damage"),
        "28% increased Lightning Damage"
    );
    assert_eq!(texte("+#% to Chaos Resistance"), "+17% to Chaos Resistance");
    assert_eq!(texte("#% increased Cast Speed"), "7% increased Cast Speed");
}

#[test]
fn reel_bottes_corrompues_desacralisees() {
    let o = objet("reel-rare-bottes-corrompues-avance.txt");
    assert!(o.corrompu);
    assert_eq!(o.niveau_objet, Some(74));
    assert_eq!(o.mods_de_genre(GenreMod::Rune).count(), 1);
    assert_eq!(o.mods_de_genre(GenreMod::Explicite).count(), 5);
    let d: Vec<_> = o.mods_de_genre(GenreMod::Desacralise).collect();
    assert_eq!(d.len(), 1);
    let e = d[0].entete.as_ref().unwrap();
    // Sur un vrai objet, le mod désacralisé révélé porte nom et palier.
    assert_eq!(
        (e.affixe, e.nom.as_deref(), e.palier),
        (Affixe::Suffixe, Some("of Magma"), Some(2))
    );
    assert_eq!(d[0].modele, "+#% to Fire Resistance");
}

/// Objets de PoE 1 (`poe1/`), reconstitués d'après le format public du jeu :
/// à compléter par de vraies copies faites en jeu.
mod poe1 {
    use super::*;

    fn objet(nom: &str) -> parser::Objet {
        super::objet(&format!("poe1/{nom}"))
    }

    #[test]
    fn tout_le_dossier_est_reconnu() {
        for e in std::fs::read_dir(dossier().join("poe1")).unwrap().flatten() {
            let texte = std::fs::read_to_string(e.path()).unwrap();
            let o = parser::parser(&texte).unwrap_or_else(|err| panic!("{:?} : {err}", e.path()));
            assert!(o.lignes_inconnues.is_empty(), "{:?}", e.path());
        }
    }

    #[test]
    fn rare_influencee_au_format_avance() {
        let o = objet("rare-casque-influence-avance.txt");
        assert_eq!(o.rarete, Rarete::Rare);
        assert_eq!(o.nom.as_deref(), Some("Doom Visor"));
        assert_eq!(o.base, "Hubris Circlet");
        assert_eq!(o.qualite, Some(20));
        assert_eq!(o.exigences.niveau, Some(69));
        assert_eq!(o.exigences.intelligence, Some(154));
        assert_eq!(o.emplacements.as_deref(), Some("B-B-R B"));
        assert_eq!(o.niveau_objet, Some(86));
        assert_eq!(o.influences, vec!["Shaper Item".to_string()]);
        let affixes: Vec<_> = o
            .mods
            .iter()
            .filter_map(|m| m.entete.as_ref())
            .map(|e| e.affixe)
            .collect();
        assert_eq!(
            affixes,
            vec![
                Affixe::Implicite,
                Affixe::Prefixe,
                Affixe::Prefixe,
                Affixe::Suffixe,
                Affixe::Suffixe
            ]
        );
        let craft = o.mods.last().unwrap();
        assert_eq!(craft.genre, GenreMod::Artisanal);
        assert_eq!(craft.valeurs, vec![27.0]);
        assert_eq!(o.mods_de_genre(GenreMod::Implicite).count(), 1);
    }

    #[test]
    fn unique_six_liens_et_texte_d_ambiance() {
        let o = objet("unique-armure-6l.txt");
        assert_eq!(o.rarete, Rarete::Unique);
        assert_eq!(o.nom.as_deref(), Some("The Covenant"));
        assert_eq!(o.base, "Spidersilk Robe");
        assert_eq!(o.emplacements.as_deref(), Some("B-B-B-B-B-B"));
        assert_eq!(o.mods.len(), 4);
        assert!(o.texte_saveur.is_some());
    }

    #[test]
    fn carte_devise_et_catalyseur() {
        let carte = objet("carte-divination.txt");
        assert_eq!(carte.rarete, Rarete::CarteDivination);
        assert_eq!(carte.base, "A Chilling Wind");
        assert_eq!(carte.taille_pile, Some((1, 5)));
        let devise = objet("devise-divine.txt");
        assert_eq!(
            (devise.rarete, devise.base.as_str()),
            (Rarete::Devise, "Divine Orb")
        );
        let bague = objet("bague-catalyseur-fracturee.txt");
        assert_eq!(bague.qualite, Some(20));
        assert_eq!(bague.influences, vec!["Fractured Item".to_string()]);
        assert_eq!(bague.mods_de_genre(GenreMod::Fracture).count(), 1);
    }

    /// Cartes (contrôle des cartes de l'overlay) : propriétés de zone à part, mode d'emploi écarté.
    #[test]
    fn cartes_proprietes_et_mods() {
        let o = objet("carte-rare-corrompue.txt");
        assert_eq!(o.classe.as_deref(), Some("Maps"));
        assert_eq!(o.base, "Cemetery Map");
        assert!(o.corrompu);
        for nom in [
            "Map Tier",
            "More Maps",
            "More Divination Cards",
            "Monster Level",
        ] {
            assert!(o.propriete(nom).is_some(), "{nom}");
        }
        assert_eq!(o.mods.len(), 8);
        assert!(o.mods.iter().all(|m| !m.texte.starts_with("Travel")));
        assert_eq!(o.mods[1].modele, "Monsters reflect #% of Elemental Damage");
        let m = objet("carte-magique-avance.txt");
        assert_eq!(m.base, "Fecund Strand Map of Toughness");
        assert_eq!(m.mods.len(), 2);
        assert_eq!(
            m.mods
                .iter()
                .filter_map(|x| x.entete.as_ref())
                .map(|e| e.affixe)
                .collect::<Vec<_>>(),
            vec![Affixe::Prefixe, Affixe::Suffixe]
        );
    }

    /// PoE 1 : même marque « — 20% Increased » dans l'en-tête d'une copie Ctrl+Alt+C.
    #[test]
    fn catalyseur_applique_en_copie_avancee() {
        let bague = objet("bague-catalyseur-avance.txt");
        let vie = bague.mods_de_genre(GenreMod::Fracture).next().unwrap();
        assert_eq!(vie.valeurs_copiees, vec![78.0]);
        // 78 × 1,2 = 93,6 → 93.
        assert_eq!(vie.valeurs, vec![93.0]);
        assert_eq!(vie.texte, "+93 to maximum Life");
        let implicite = bague.mods_de_genre(GenreMod::Implicite).next().unwrap();
        assert_eq!(implicite.valeurs, vec![7.0]);
        let res = bague
            .mods
            .iter()
            .find(|m| m.modele == "+#% to Lightning Resistance")
            .unwrap();
        assert_eq!(res.valeurs, vec![42.0]);
    }
}
