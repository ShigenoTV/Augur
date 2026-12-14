use super::*;

const BUILD: &str = include_str!("../tests/donnees/lightning-arrow.xml");

const ANNEAU: &str = "Item Class: Rings
Rarity: Rare
Storm Loop
Gold Ring
--------
Requirements:
Level: 40
--------
Item Level: 80
--------
Adds 10 to 80 Lightning Damage to Attacks
+30% to Cold Resistance
";

const ARC: &str = "Item Class: Bows
Rarity: Rare
Doom Song
Fanatic Bow
--------
Physical Damage: 50-90
Critical Hit Chance: 5.00%
Attacks per Second: 1.10
--------
Requirements:
Level: 79
--------
Item Level: 82
--------
Adds 20 to 40 Physical Damage
80% increased Physical Damage
";

/// Un seul moteur pour tous les tests : PoB met quelques secondes à démarrer.
fn moteur() -> &'static Moteur {
    use std::sync::OnceLock;
    static MOTEUR: OnceLock<(tempfile::TempDir, Moteur)> = OnceLock::new();
    let (_, m) = MOTEUR.get_or_init(|| {
        let dir = tempfile::tempdir().unwrap();
        let m = Moteur::demarrer(dir.path().to_path_buf());
        m.charger(BUILD, None).expect("build chargé");
        (dir, m)
    });
    m
}

#[test]
fn version_du_paquet() {
    assert!(VERSION.contains("arbre 1.0"), "{VERSION}");
}

#[test]
fn comprend_le_build() {
    let dir = tempfile::tempdir().unwrap();
    let m = Moteur::demarrer(dir.path().to_path_buf());
    let info = m.charger(BUILD, None).unwrap();
    assert_eq!(info.main_skill.as_deref(), Some("Lightning Arrow"));
    assert_eq!(info.level, Some(90));
    assert!(info.combined_dps > 0.0, "{info:?}");
    assert!(m.est_charge(BUILD, None));
    assert!(!m.est_charge("<autre/>", None));
    assert_eq!(
        m.info().unwrap().main_skill.as_deref(),
        Some("Lightning Arrow")
    );
}

#[test]
fn compare_un_anneau_sur_les_deux_emplacements() {
    let c = moteur().comparer(ANNEAU).unwrap();
    let noms: Vec<&str> = c.slots.iter().map(|e| e.slot.as_str()).collect();
    assert_eq!(noms, ["Ring 1", "Ring 2"]);
    // Le second anneau est libre : y mettre l'anneau ajoute ses dégâts.
    let libre = &c.slots[1];
    assert!(libre.equipped.is_none());
    assert!(libre.after.dps() > c.before.dps(), "{c:?}");
    assert!(libre.after.resistances.cold.value > c.before.resistances.cold.value);
    assert_eq!(c.meilleur().unwrap().slot, "Ring 2");
}

#[test]
fn compare_une_arme_a_deux_mains() {
    let c = moteur().comparer(ARC).unwrap();
    assert_eq!(c.slots.len(), 1);
    let e = &c.slots[0];
    assert_eq!(e.slot, "Weapon 1");
    assert!(e.after.dps() > c.before.dps() * 1.5, "{c:?}");
    assert!(!e.lines.is_empty());
}

#[test]
fn objet_inconnu() {
    let e = moteur()
        .comparer("Rarity: Rare\nNimporte\nBase Qui N'Existe Pas\n")
        .unwrap_err();
    assert!(matches!(e, ErreurPob::Calcul(_)), "{e:?}");
}

#[test]
fn sans_build() {
    let dir = tempfile::tempdir().unwrap();
    let m = Moteur::demarrer(dir.path().to_path_buf());
    assert_eq!(m.comparer(ANNEAU).unwrap_err(), ErreurPob::SansBuild);
}

#[test]
fn compte_la_competence_choisie() {
    // Second groupe : Fireball. Le build garde Lightning Arrow comme principale.
    let xml = BUILD.replacen(
        "</Skill>",
        r#"</Skill>
<Skill enabled="true" mainActiveSkill="1" set1="true" set2="true" set3="true"><Gem enabled="true" level="20" nameSpec="Fireball" quality="0" skillId="FireballPlayer"/></Skill>"#,
        1,
    );
    let dir = tempfile::tempdir().unwrap();
    let m = Moteur::demarrer(dir.path().to_path_buf());
    let fleche = m.charger(&xml, None).unwrap();
    assert_eq!(fleche.main_skill.as_deref(), Some("Lightning Arrow"));
    let choix = Choix {
        groupe: 1,
        ids: vec!["FireballPlayer".into()],
    };
    let boule = m.charger(&xml, Some(choix.clone())).unwrap();
    assert_eq!(boule.main_skill.as_deref(), Some("Fireball"));
    assert_ne!(boule.combined_dps, fleche.combined_dps);
    assert!(m.est_charge(&xml, Some(&choix)));
    assert!(!m.est_charge(&xml, None));
}

const MINIONS: &str = include_str!("../tests/donnees/skeletal-warrior.xml");

const CASQUE_MINIONS: &str = "Item Class: Helmets
Rarity: Rare
Entropy Visage
Felt Cap
--------
Evasion Rating: 58
--------
Requirements:
Level: 10
--------
Item Level: 13
--------
+14 to maximum Mana
+29 to maximum Life
+1 to Level of all Minion Skills
+19 to Accuracy Rating
5% increased Light Radius
";

/// Compétence de minions : le DPS est celui des minions (sortie `Minion` de
/// PoB), et +1 aux compétences de minions le fait monter.
#[test]
fn dps_des_minions_et_niveaux_de_competences() {
    let dir = tempfile::tempdir().unwrap();
    let m = Moteur::demarrer(dir.path().to_path_buf());
    let info = m.charger(MINIONS, None).unwrap();
    assert_eq!(info.main_skill.as_deref(), Some("Skeletal Warrior Minion"));
    let c = m.comparer(CASQUE_MINIONS).unwrap();
    let e = c.meilleur().unwrap();
    assert!(c.before.dps() > 0.0, "{c:?}");
    assert!(e.after.dps() > c.before.dps() * 1.05, "{c:?}");
}
