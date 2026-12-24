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

// --- PoB PoE 2 v0.27.0 : nouveautés vérifiées par simulation ----------------

/// Depuis PoB PoE 2 v0.27.0, les récompenses de quête sont des nœuds de l'arbre
/// (plus des cases de la page Config) : un build qui les alloue les compte.
#[test]
fn noeuds_de_quete_sur_l_arbre() {
    // 34570 : Head of the Winter Wolf (+10 % froid) ; 17386 : Candlemass' Essence
    // (+20 vie) ; nœuds détachés, alloués sans chemin.
    let avec = BUILD.replacen(r#"nodes="50459""#, r#"nodes="50459,34570,17386""#, 1);
    assert_ne!(avec, BUILD);
    let dir = tempfile::tempdir().unwrap();
    let m = Moteur::demarrer(dir.path().to_path_buf());
    let sans = m.charger(BUILD, None).unwrap();
    let froid_sans = m.comparer(ANNEAU).unwrap().before.resistances.cold.value;
    let info = m.charger(&avec, None).unwrap();
    let froid_avec = m.comparer(ANNEAU).unwrap().before.resistances.cold.value;
    assert!(
        (froid_avec - froid_sans - 10.0).abs() < 0.01,
        "{froid_sans} → {froid_avec}"
    );
    assert!(
        info.life > sans.life + 19.0,
        "{} → {}",
        sans.life,
        info.life
    );
}

/// Jusqu'à 6 charms (v0.27.0) : un build qui en porte six se charge et se calcule.
#[test]
fn six_charms() {
    let mut objets = String::from(
        "<Item id=\"20\">\nRarity: MAGIC\nHeavy Belt\nImplicits: 1\nHas 3 Charm Slot\n+3 Charm Slot\n</Item>\n",
    );
    let mut emplacements = String::from("<Slot itemId=\"20\" itemPbURL=\"\" name=\"Belt\"/>\n");
    for i in 1..=6 {
        objets.push_str(&format!(
            "<Item id=\"{}\">\nRarity: NORMAL\nThawing Charm\nImplicits: 0\n</Item>\n",
            20 + i
        ));
        emplacements.push_str(&format!(
            "<Slot itemId=\"{}\" itemPbURL=\"\" name=\"Charm {i}\" active=\"true\"/>\n",
            20 + i
        ));
    }
    let xml = BUILD
        .replacen("<ItemSet ", &format!("{objets}<ItemSet "), 1)
        .replacen("<Slot ", &format!("{emplacements}<Slot "), 1);
    let dir = tempfile::tempdir().unwrap();
    let m = Moteur::demarrer(dir.path().to_path_buf());
    let base = m.charger(BUILD, None).unwrap();
    let info = m.charger(&xml, None).unwrap();
    assert_eq!(info.main_skill.as_deref(), Some("Lightning Arrow"));
    assert!(
        (info.combined_dps - base.combined_dps).abs() < 1.0,
        "{info:?}"
    );
    // Un charm copié n'est pas comparé.
    let e = m
        .comparer("Item Class: Charms\nRarity: Normal\nThawing Charm\n")
        .unwrap_err();
    assert!(matches!(e, ErreurPob::Calcul(_)), "{e:?}");
}

/// Mods Bloodmarked (Conquerors, 1.0) reconnus sur un anneau.
#[test]
fn mods_bloodmarked() {
    let anneau = "Item Class: Rings
Rarity: Rare
Blood Loop
Gold Ring
--------
Item Level: 80
--------
+30% to Cold Resistance
(5-10)% increased Reservation Efficiency of Skills
+1 to Level of all Wind Skill Gems
";
    let c = moteur().comparer(anneau).unwrap();
    let libre = &c.slots[1];
    assert!(
        libre.after.resistances.cold.value > c.before.resistances.cold.value,
        "{c:?}"
    );
}

/// Unique ajouté en 1.0 (Conquerors of Wraeclast) : reconnu et comparé.
#[test]
fn unique_1_0() {
    let dague = "Item Class: Daggers
Rarity: Unique
Belmund's Bane
Winged Dagger
--------
Item Level: 82
--------
Grants Skill: Level 20 Batwing Brume
Projectile Attacks Chain an additional time
250% increased Physical Damage
+6% to Critical Hit Chance
Hits with this Weapon Impale 5 times
";
    let c = moteur().comparer(dague).unwrap();
    assert!(!c.slots.is_empty(), "{c:?}");
    assert!(c.slots[0].slot.starts_with("Weapon"));
}
