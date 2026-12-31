use rand::Rng;
use rand::SeedableRng;
use rand::rngs::SmallRng;

use super::calcul::*;
use super::*;
use crate::forge::{AffixPool, DrawFilter, Goal, ItemState, Mod, Rarity, Slot};

/// Two-Stone Ring (feu et foudre).
const ANNEAU: &str = "Metadata/Items/Rings/Ring12";

fn voulu(pool: &AffixPool, id_mod: &str) -> WantedAffix {
    let a = pool
        .affixes
        .iter()
        .find(|a| a.id == id_mod)
        .unwrap_or_else(|| panic!("{id_mod} absent du pool"));
    WantedAffix {
        group: a.group,
        family: a.family_id,
        max_tier: a.tier,
        nature: Default::default(),
    }
}

fn manquants(pool: &AffixPool, goal: &Goal, item: &ItemState) -> Vec<usize> {
    (0..goal.len())
        .filter(|&k| {
            !item
                .mods()
                .iter()
                .any(|m| goal.classify(pool, m.idx) == crate::forge::Class::Wanted(k))
        })
        .collect()
}

/// Tirage rapide (le moteur exact est trop lent sans optimisation pour 200 000 objets) : mêmes règles
/// que `AffixPool::draw` sans filtre, un mod par groupe, 3 préfixes et 3 suffixes au plus.
struct Tireur {
    eligibles: Vec<(u16, u32, u16, Slot)>,
}

impl Tireur {
    fn new(pool: &AffixPool, ilvl: u8) -> Self {
        Self {
            eligibles: pool
                .affixes
                .iter()
                .enumerate()
                .filter(|(_, a)| a.weight > 0 && a.req_ilvl <= ilvl)
                .map(|(i, a)| (i as u16, a.weight, a.group, a.slot))
                .collect(),
        }
    }

    fn tirer(&self, pris: &[(u16, Slot)], rng: &mut SmallRng) -> Option<u16> {
        let plein = |s: Slot| pris.iter().filter(|(_, t)| *t == s).count() >= 3;
        let (pp, ps) = (plein(Slot::Prefix), plein(Slot::Suffix));
        let ok = |g: u16, s: Slot| {
            !(match s {
                Slot::Prefix => pp,
                Slot::Suffix => ps,
            }) && !pris.iter().any(|(h, _)| *h == g)
        };
        let total: u64 = self
            .eligibles
            .iter()
            .filter(|e| ok(e.2, e.3))
            .map(|e| u64::from(e.1))
            .sum();
        if total == 0 {
            return None;
        }
        let mut x = rng.random_range(0..total);
        for e in self.eligibles.iter().filter(|e| ok(e.2, e.3)) {
            if x < u64::from(e.1) {
                return Some(e.0);
            }
            x -= u64::from(e.1);
        }
        None
    }
}

/// Objet réussi, éventuellement fini par le craft `etabli` (place libre de son côté, groupe libre).
fn fini(pool: &AffixPool, goal: &Goal, item: &ItemState, etabli: Option<u16>, cap: u8) -> bool {
    if goal.is_met(item) {
        return true;
    }
    let Some(e) = etabli else { return false };
    let a = &pool.affixes[e as usize];
    let mut x = *item;
    pool.count(item, a.slot) < cap
        && !item
            .mods()
            .iter()
            .any(|m| pool.affixes[m.idx as usize].conflicts(a))
        && {
            x.push(Mod {
                idx: e,
                ..Mod::default()
            });
            goal.is_met(&x)
        }
}

fn simuler_rare(
    pool: &AffixPool,
    goal: &Goal,
    ilvl: u8,
    garanti: Option<u16>,
    etabli: Option<u16>,
    n: usize,
) -> f64 {
    let mut rng = SmallRng::seed_from_u64(7);
    let tireur = Tireur::new(pool, ilvl);
    let mut ok = 0;
    for _ in 0..n {
        let x: f64 = rng.random();
        let nb = if x < 8.0 / 12.0 {
            4
        } else if x < 11.0 / 12.0 {
            5
        } else {
            6
        };
        let mut item = ItemState::new(Rarity::Rare, ilvl);
        let mut pris: Vec<(u16, Slot)> = Vec::with_capacity(6);
        if let Some(g) = garanti {
            item.push(Mod {
                idx: g,
                ..Mod::default()
            });
            let a = &pool.affixes[g as usize];
            pris.push((a.group, a.slot));
        }
        while item.len() < nb {
            match tireur.tirer(&pris, &mut rng) {
                Some(i) => {
                    let a = &pool.affixes[i as usize];
                    pris.push((a.group, a.slot));
                    item.push(Mod {
                        idx: i,
                        ..Mod::default()
                    })
                }
                None => break,
            }
        }
        if fini(pool, goal, &item, etabli, 3) {
            ok += 1;
        }
    }
    ok as f64 / n as f64
}

/// Méthode Alteration + Augmentation par énumération exacte sur le moteur (`AffixPool::distribution`).
fn enumerer_alteration(pool: &AffixPool, goal: &Goal, ilvl: u8) -> (f64, f64) {
    let f = DrawFilter::default();
    let vide = ItemState::new(Rarity::Magic, ilvl);
    let (mut ok, mut augs) = (0.0, 0.0);
    for (i, p1) in pool.distribution(&vide, &f) {
        let mut un = vide;
        un.push(Mod {
            idx: i,
            ..Mod::default()
        });
        // Un seul mod (une fois sur deux), Augmentation si elle peut finir l'objet.
        if goal.is_met(&un) {
            ok += 0.5 * p1;
        } else {
            let m = manquants(pool, goal, &un);
            if m.len() == 1 && goal.slots[m[0]] != pool.affixes[i as usize].slot {
                augs += 0.5 * p1;
                ok += 0.5 * p1 * chance_suivante(pool, goal, &un);
            }
        }
        // Deux mods (une fois sur deux).
        ok += 0.5 * p1 * chance_suivante(pool, goal, &un);
    }
    (ok, augs)
}

fn chance_suivante(pool: &AffixPool, goal: &Goal, item: &ItemState) -> f64 {
    pool.distribution(item, &DrawFilter::default())
        .into_iter()
        .filter(|&(j, _)| {
            let mut deux = *item;
            deux.push(Mod {
                idx: j,
                ..Mod::default()
            });
            goal.is_met(&deux)
        })
        .map(|(_, p)| p)
        .sum()
}

fn proche(a: f64, b: f64, rel: f64) {
    assert!(
        (a - b).abs() <= rel * b.max(1e-9),
        "calcul {a:.6} trop loin de la simulation {b:.6}"
    );
}

#[test]
fn donnees_chargees() {
    let d = donnees().unwrap();
    assert!(d.bases.len() > 500, "{} bases", d.bases.len());
    assert!(d.essences.len() > 90);
    let anneau = bases()
        .unwrap()
        .into_iter()
        .find(|b| b.id == ANNEAU)
        .unwrap();
    assert_eq!(anneau.nom, "Two-Stone Ring");
    assert_eq!(anneau.influences.len(), 6);
    assert!(anneau.implicites[0].contains("Fire and Lightning"));
}

#[test]
fn influence_ajoute_ses_mods() {
    let neutre = construire_pool(ANNEAU, 86, None).unwrap();
    let shaper = construire_pool(ANNEAU, 86, Some("Shaper")).unwrap();
    let tirables = |p: &donnees::PoolPoe1| p.pool.affixes.iter().filter(|a| a.weight > 0).count();
    assert!(tirables(&shaper) > tirables(&neutre));
    assert!(construire_pool(ANNEAU, 86, Some("Inconnue")).is_err());
}

/// Famille écrite sur chaque ligne : mods de la base, d'influence (avec son nom) et d'Essence.
#[test]
fn familles_des_mods() {
    use crate::forge::atelier::Origine;
    let a = affixes(ANNEAU, 86, Some("Shaper")).unwrap();
    let de = |o: Origine| a.affixes.iter().filter(move |g| g.origine == o);
    assert!(de(Origine::Base).count() > 0);
    assert!(de(Origine::Influence).count() > 0);
    assert!(de(Origine::Influence).all(|g| g.influence.as_deref() == Some("Shaper")));
    assert!(de(Origine::Base).all(|g| g.influence.is_none()));
    assert!(
        a.affixes
            .iter()
            .filter(|g| g.essence)
            .all(|g| g.origine != Origine::Base)
    );
}

#[test]
fn tiers_et_affixes_proposes() {
    let a = affixes(ANNEAU, 86, None).unwrap();
    let vie = a
        .affixes
        .iter()
        .find(|g| g.libelle.contains("maximum Life") && g.slot == Slot::Prefix)
        .expect("vie sur un anneau");
    assert_eq!(vie.paliers[0].tier, 1);
    assert!(vie.part > 0.0);
    // Un niveau d'objet bas retire les meilleurs tiers.
    let bas = affixes(ANNEAU, 30, None).unwrap();
    let vie_bas = bas
        .affixes
        .iter()
        .find(|g| g.group == vie.group && g.family == vie.family)
        .unwrap();
    assert!(vie_bas.paliers.len() < vie.paliers.len());
}

#[test]
fn alteration_exacte() {
    let pb = construire_pool(ANNEAU, 86, None).unwrap();
    for voulus in [
        vec![voulu(&pb.pool, "IncreasedLife6")],
        vec![voulu(&pb.pool, "ColdResist5")],
        vec![
            voulu(&pb.pool, "IncreasedLife5"),
            voulu(&pb.pool, "ColdResist4"),
        ],
    ] {
        let goal = Goal::new(&pb.pool, &voulus).unwrap();
        let (c, aug) = chance_alteration(&pb.pool, &goal, 86).unwrap();
        let (ce, auge) = enumerer_alteration(&pb.pool, &goal, 86);
        proche(c, ce, 1e-9);
        proche(aug, auge, 1e-9);
    }
}

#[test]
fn chaos_proche_de_la_simulation() {
    let pb = construire_pool(ANNEAU, 86, None).unwrap();
    for voulus in [
        vec![
            voulu(&pb.pool, "IncreasedLife5"),
            voulu(&pb.pool, "ColdResist4"),
        ],
        vec![
            voulu(&pb.pool, "IncreasedLife3"),
            voulu(&pb.pool, "ColdResist2"),
            voulu(&pb.pool, "FireResist2"),
        ],
    ] {
        let goal = Goal::new(&pb.pool, &voulus).unwrap();
        let c = chance_rare(&pb.pool, &goal, 86, None, None);
        let s = simuler_rare(&pb.pool, &goal, 86, None, None, 200_000);
        proche(c, s, 0.05);
    }
}

#[test]
fn essence_garantit_son_mod() {
    let pb = construire_pool(ANNEAU, 86, None).unwrap();
    let ess = pb
        .essences
        .iter()
        .find(|e| e.essence.nom == "Deafening Essence of Hatred")
        .expect("Essence of Hatred utilisable sur un anneau");
    let cible = &pb.pool.affixes[ess.affixe as usize];
    let voulus = vec![
        WantedAffix {
            group: cible.group,
            family: cible.family_id,
            max_tier: cible.tier,
            nature: Default::default(),
        },
        voulu(&pb.pool, "IncreasedLife5"),
    ];
    let goal = Goal::new(&pb.pool, &voulus).unwrap();
    let c = chance_rare(&pb.pool, &goal, 86, Some(ess.affixe), None);
    let s = simuler_rare(&pb.pool, &goal, 86, Some(ess.affixe), None, 200_000);
    proche(c, s, 0.05);
    assert!(c > chance_rare(&pb.pool, &goal, 86, None, None));

    let r = planifier(&DemandePoe1 {
        prix: Default::default(),
        base_id: ANNEAU.into(),
        ilvl: 86,
        influence: None,
        voulus,
        objet_depart: None,
        eldritch: None,
        sans_influence: false,
        brins: 0,
        stock: None,
    })
    .unwrap();
    assert_eq!(r.methodes[0].genre, "essence");
    assert!(r.methodes.iter().any(|m| m.genre == "chaos"));
}

#[test]
fn essence_basse_reservee_aux_petits_niveaux() {
    let haut = construire_pool(ANNEAU, 86, None).unwrap();
    assert!(
        !haut
            .essences
            .iter()
            .any(|e| e.essence.nom.starts_with("Whispering"))
    );
    let bas = construire_pool(ANNEAU, 30, None).unwrap();
    assert!(
        bas.essences
            .iter()
            .any(|e| e.essence.nom.starts_with("Whispering"))
    );
}

#[test]
fn deux_prefixes_ecartent_l_alteration() {
    let pb = construire_pool(ANNEAU, 86, None).unwrap();
    let mana = pb
        .pool
        .affixes
        .iter()
        .find(|a| a.slot == Slot::Prefix && a.weight > 0 && a.text.contains("maximum Mana"))
        .unwrap();
    let voulus = vec![
        voulu(&pb.pool, "IncreasedLife5"),
        WantedAffix {
            group: mana.group,
            family: mana.family_id,
            max_tier: mana.tier,
            nature: Default::default(),
        },
    ];
    let goal = Goal::new(&pb.pool, &voulus).unwrap();
    assert!(chance_alteration(&pb.pool, &goal, 86).is_none());
}

fn craft_froid(pb: &donnees::PoolPoe1) -> u16 {
    pb.etabli
        .iter()
        .map(|e| e.affixe)
        .filter(|&i| {
            pb.pool.affixes[i as usize]
                .text
                .contains("to Cold Resistance")
        })
        .max_by_key(|&i| pb.pool.affixes[i as usize].req_ilvl)
        .expect("craft de résistance au froid sur un anneau")
}

#[test]
fn etabli_finit_un_rare() {
    let pb = construire_pool(ANNEAU, 86, None).unwrap();
    let craft = craft_froid(&pb);
    let a = &pb.pool.affixes[craft as usize];
    assert!(a.weight == 0, "un mod d'établi n'est jamais tiré");
    let voulus = vec![
        voulu(&pb.pool, "IncreasedLife5"),
        WantedAffix {
            group: a.group,
            family: a.family_id,
            max_tier: a.tier,
            nature: Default::default(),
        },
    ];
    let goal = Goal::new(&pb.pool, &voulus).unwrap();
    let sans = chance_rare(&pb.pool, &goal, 86, None, None);
    let avec = chance_rare(&pb.pool, &goal, 86, None, Some(craft));
    let s = simuler_rare(&pb.pool, &goal, 86, None, Some(craft), 200_000);
    proche(avec, s, 0.05);
    assert!(avec > 2.0 * sans, "{avec} contre {sans}");
}

#[test]
fn etabli_finit_un_magique() {
    let pb = construire_pool(ANNEAU, 86, None).unwrap();
    let craft = craft_froid(&pb);
    let a = &pb.pool.affixes[craft as usize];
    let voulus = vec![
        voulu(&pb.pool, "IncreasedLife5"),
        WantedAffix {
            group: a.group,
            family: a.family_id,
            max_tier: a.tier,
            nature: Default::default(),
        },
    ];
    let goal = Goal::new(&pb.pool, &voulus).unwrap();
    let (avec, aug) = chance_alteration_etabli(&pb.pool, &goal, 86, craft).unwrap();
    let (sans, _) = chance_alteration(&pb.pool, &goal, 86).unwrap();
    assert!(avec > 2.0 * sans, "{avec} contre {sans}");
    // Simulation : Alteration, Augmentation si un second mod peut finir l'objet, puis l'établi.
    let mut rng = SmallRng::seed_from_u64(3);
    let f = DrawFilter::default();
    let (mut ok, mut augs) = (0, 0);
    let n = 200_000;
    for _ in 0..n {
        let mut item = ItemState::new(Rarity::Magic, 86);
        let nb = if rng.random_bool(0.5) { 2 } else { 1 };
        while item.len() < nb {
            let i = pool_tirer(&pb.pool, &item, &f, &mut rng);
            item.push(Mod {
                idx: i,
                ..Mod::default()
            });
        }
        if item.len() == 1 && !fini(&pb.pool, &goal, &item, Some(craft), 1) {
            let peut = pb.pool.distribution(&item, &f).iter().any(|&(j, _)| {
                let mut x = item;
                x.push(Mod {
                    idx: j,
                    ..Mod::default()
                });
                fini(&pb.pool, &goal, &x, Some(craft), 1)
            });
            if peut {
                augs += 1;
                let i = pool_tirer(&pb.pool, &item, &f, &mut rng);
                item.push(Mod {
                    idx: i,
                    ..Mod::default()
                });
            }
        }
        if fini(&pb.pool, &goal, &item, Some(craft), 1) {
            ok += 1;
        }
    }
    proche(avec, ok as f64 / n as f64, 0.05);
    proche(aug, augs as f64 / n as f64, 0.05);

    let r = planifier(&DemandePoe1 {
        prix: Default::default(),
        base_id: ANNEAU.into(),
        ilvl: 86,
        influence: None,
        voulus,
        objet_depart: None,
        eldritch: None,
        sans_influence: false,
        brins: 0,
        stock: None,
    })
    .unwrap();
    let premiere = &r.methodes[0];
    assert!(premiere.finition.is_some(), "{:?}", premiere.nom);
    assert!(premiere.nom.ends_with("+ établi"));
}

fn pool_tirer(pool: &AffixPool, item: &ItemState, f: &DrawFilter, rng: &mut SmallRng) -> u16 {
    pool.draw(item, f, rng).unwrap()
}

fn fossile(nom: &str) -> &'static donnees::FossilePoe1 {
    donnees::donnees()
        .unwrap()
        .fossiles
        .iter()
        .find(|f| f.nom == nom)
        .unwrap_or_else(|| panic!("{nom} absent des données"))
}

fn poids_de(pool: &AffixPool, id: &str) -> u32 {
    pool.affixes.iter().find(|a| a.id == id).unwrap().weight
}

#[test]
fn fossiles_changent_les_poids() {
    let pb = construire_pool(ANNEAU, 86, None).unwrap();
    let vie = poids_de(&pb.pool, "IncreasedLife5");
    let froid = poids_de(&pb.pool, "ColdResist4");
    let mana = poids_de(&pb.pool, "IncreasedMana5");
    // Pristine : vie ×10 ; Frigid : froid ×10, feu bloqué ; le reste ne bouge pas (poids ×100).
    let p = pool_fossiles(
        &pb.pool,
        &[fossile("Pristine Fossil"), fossile("Frigid Fossil")],
    );
    assert_eq!(poids_de(&p, "IncreasedLife5"), vie * 1000);
    assert_eq!(poids_de(&p, "ColdResist4"), froid * 1000);
    assert_eq!(poids_de(&p, "FireResist4"), 0);
    assert_eq!(poids_de(&p, "IncreasedMana5"), mana * 100);
    // Bonus additifs : froid (×10) + élémentaire (×6) = ×16 ; Aetheric : attaque ×0,15.
    let p = pool_fossiles(
        &pb.pool,
        &[fossile("Frigid Fossil"), fossile("Prismatic Fossil")],
    );
    assert_eq!(poids_de(&p, "ColdResist4"), froid * 1600);
    let attaque = pb
        .pool
        .affixes
        .iter()
        .find(|a| {
            a.weight > 0 && a.tags & donnees::TAG_ATTAQUE != 0 && a.tags & donnees::TAG_SORT == 0
        })
        .unwrap();
    let p = pool_fossiles(&pb.pool, &[fossile("Aetheric Fossil")]);
    assert_eq!(poids_de(&p, &attaque.id), attaque.weight * 15);
}

#[test]
fn fossiles_proches_de_la_simulation() {
    let pb = construire_pool(ANNEAU, 86, None).unwrap();
    let voulus = vec![
        voulu(&pb.pool, "IncreasedLife5"),
        voulu(&pb.pool, "ColdResist4"),
    ];
    let goal = Goal::new(&pb.pool, &voulus).unwrap();
    let p = pool_fossiles(
        &pb.pool,
        &[fossile("Pristine Fossil"), fossile("Frigid Fossil")],
    );
    let c = chance_rare(&p, &goal, 86, None, None);
    let s = simuler_rare(&p, &goal, 86, None, None, 100_000);
    proche(c, s, 0.05);
    assert!(c > 5.0 * chance_rare(&pb.pool, &goal, 86, None, None));
}

#[test]
fn methodes_fossiles_par_resonateur() {
    let pb = construire_pool(ANNEAU, 86, None).unwrap();
    let voulus = vec![
        voulu(&pb.pool, "IncreasedLife5"),
        voulu(&pb.pool, "ColdResist4"),
    ];
    let prix: std::collections::BTreeMap<String, f64> = [
        ("Pristine Fossil", 2.0),
        ("Frigid Fossil", 1.0),
        ("Scorched Fossil", 1.0),
        ("Prismatic Fossil", 1.0),
        ("Dense Fossil", 1.0),
        ("Primitive Chaotic Resonator", 1.0),
        ("Potent Chaotic Resonator", 3.0),
        ("Powerful Chaotic Resonator", 10.0),
        ("Prime Chaotic Resonator", 30.0),
    ]
    .iter()
    .map(|(n, p)| (n.to_string(), *p))
    .collect();
    let t = std::time::Instant::now();
    let r = methodes(&pb, &voulus, &prix).unwrap();
    eprintln!("méthodes en {:?}", t.elapsed());
    let fos: Vec<_> = r.methodes.iter().filter(|m| m.genre == "fossile").collect();
    assert!(!fos.is_empty());
    for m in &fos {
        eprintln!("{} {:.5} {:?}", m.nom, m.chance, m.monnaies);
    }
    // Les fossiles qui bloquent un voulu (Scorched : froid, Dense : vie) ne sont jamais proposés.
    assert!(
        fos.iter()
            .all(|m| !m.id.contains("Scorched") && !m.id.contains("Dense"))
    );
    // Pristine + Frigid dans un Potent : la paire attendue, résonateur compté.
    let paire = fos
        .iter()
        .find(|m| m.monnaies.len() == 3 && m.finition.is_none())
        .expect("une combinaison de deux fossiles");
    assert!(paire.id.contains("Pristine Fossil") && paire.id.contains("Frigid Fossil"));
    assert!(
        paire
            .monnaies
            .iter()
            .any(|c| c.nom == "Potent Chaotic Resonator")
    );
    let chaos = r.methodes.iter().find(|m| m.id == "chaos").unwrap();
    assert!(paire.chance > 5.0 * chaos.chance);
}

/// Glorious Plate rare : vie (Athlete's), résistance au feu, metamod « Prefix Modifiers cannot be changed » (texte 3.30).
const PLAQUE_COPIEE: &str = r#"Item Class: Body Armours
Rarity: Rare
Doom Shell
Glorious Plate
--------
Armour: 553
--------
Requirements:
Level: 68
Str: 191
--------
Sockets: R-R
--------
Item Level: 84
--------
{ Prefix Modifier "Athlete's" (Tier: 2) — Life }
+120(115-129) to maximum Life
{ Suffix Modifier "of the Kiln" (Tier: 4) — Elemental, Fire, Resistance }
+26(24-29)% to Fire Resistance
{ Master Crafted Suffix Modifier "of Prefixes" (Rank: 1) }
Prefix Modifiers cannot be changed (crafted)
"#;

const PLAQUE: &str = "Metadata/Items/Armours/BodyArmours/BodyStr17";

#[test]
fn objet_de_depart_lu() {
    let o = analyser_objet(PLAQUE_COPIEE).unwrap();
    assert_eq!(o.base_id, PLAQUE);
    assert_eq!(o.ilvl, Some(84));
    assert_eq!(o.rarete, Rarity::Rare);
    assert_eq!(
        o.metamod.as_deref(),
        Some("Prefix Modifiers cannot be changed")
    );
    let reconnus: Vec<bool> = o.mods.iter().map(|m| m.reconnu).collect();
    // Le metamod est reconnu (le plan le connaît), il ne compte pas comme un mauvais mod.
    assert_eq!(reconnus, [true, true, true]);
}

#[test]
fn plan_depuis_l_objet_de_depart() {
    let pb = construire_pool(PLAQUE, 84, None).unwrap();
    let voulus = vec![
        voulu(&pb.pool, "IncreasedLife8"),
        voulu(&pb.pool, "FireResist4"),
        voulu(&pb.pool, "ColdResist4"),
    ];
    let prix: std::collections::BTreeMap<String, f64> = [
        ("Chaos Orb", 1.0),
        ("Orb of Alchemy", 0.03),
        ("Orb of Transmutation", 0.03),
        ("Orb of Alteration", 0.07),
        ("Orb of Augmentation", 0.04),
        ("Regal Orb", 0.35),
        ("Exalted Orb", 12.0),
        ("Orb of Annulment", 3.0),
        ("Orb of Scouring", 0.4),
        ("Divine Orb", 150.0),
    ]
    .into_iter()
    .map(|(n, p)| (n.to_string(), p))
    .collect();
    let demande = |objet: Option<&str>| DemandePoe1 {
        base_id: PLAQUE.into(),
        ilvl: 84,
        influence: None,
        voulus: voulus.clone(),
        prix: prix.clone(),
        objet_depart: objet.map(str::to_string),
        eldritch: None,
        sans_influence: false,
        brins: 0,
        stock: None,
    };
    let neuf = planifier(&demande(None)).unwrap();
    let depuis = planifier(&demande(Some(PLAQUE_COPIEE))).unwrap();
    assert!(neuf.depart.is_none());
    let mods = depuis.depart.as_ref().unwrap();
    assert_eq!(mods.iter().filter(|m| m.voulu.is_some()).count(), 2);
    let (p0, p1) = (neuf.plan.unwrap(), depuis.plan.unwrap());
    // Deux voulus sur trois déjà là, préfixes verrouillés : il reste moins à dépenser.
    assert!(
        p1.cout_moyen < p0.cout_moyen,
        "{} contre {}",
        p1.cout_moyen,
        p0.cout_moyen
    );
    let racine = p1.etapes.iter().find(|e| e.id == p1.racine).unwrap();
    assert_eq!(racine.rarete, "Rare");
    assert_eq!(racine.voulus, vec![0, 1]);
    assert_eq!(
        racine.metamod.as_deref(),
        Some("Prefix Modifiers cannot be changed")
    );
    assert!((racine.reste - p1.cout_moyen).abs() < 1e-6);

    // Mauvaise base, objet déjà fini.
    let mut autre = demande(Some(PLAQUE_COPIEE));
    autre.base_id = "Metadata/Items/Armours/BodyArmours/BodyStr16".into();
    assert!(matches!(
        planifier(&autre),
        Err(ErreurForgePoe1::ObjetDepart(_))
    ));
    let mut fini = demande(Some(PLAQUE_COPIEE));
    fini.voulus.pop();
    assert!(matches!(
        planifier(&fini),
        Err(ErreurForgePoe1::ObjetDepart(_))
    ));
}

const PLAQUE_FRACTUREE: &str = r#"Item Class: Body Armours
Rarity: Rare
Doom Shell
Glorious Plate
--------
Armour: 553
--------
Requirements:
Level: 68
Str: 191
--------
Item Level: 84
--------
{ Fractured Prefix Modifier "Athlete's" (Tier: 2) — Life }
+120(115-129) to maximum Life (fractured)
{ Suffix Modifier "of the Kiln" (Tier: 4) — Elemental, Fire, Resistance }
+26(24-29)% to Fire Resistance
--------
Fractured Item
"#;

#[test]
fn objet_fracture_lu_et_planifie() {
    let o = analyser_objet(PLAQUE_FRACTUREE).unwrap();
    let fractures: Vec<bool> = o.mods.iter().map(|m| m.fracture).collect();
    assert_eq!(fractures, [true, false]);
    assert!(o.mods.iter().all(|m| m.reconnu));

    let pb = construire_pool(PLAQUE, 84, None).unwrap();
    let demande = DemandePoe1 {
        base_id: PLAQUE.into(),
        ilvl: 84,
        influence: None,
        voulus: vec![
            voulu(&pb.pool, "IncreasedLife8"),
            voulu(&pb.pool, "FireResist4"),
            voulu(&pb.pool, "ColdResist4"),
        ],
        prix: [
            ("Chaos Orb", 1.0),
            ("Orb of Alchemy", 0.03),
            ("Orb of Transmutation", 0.03),
            ("Orb of Alteration", 0.07),
            ("Orb of Augmentation", 0.04),
            ("Regal Orb", 0.35),
            ("Exalted Orb", 12.0),
            ("Orb of Annulment", 3.0),
            ("Orb of Scouring", 0.4),
            ("Divine Orb", 150.0),
        ]
        .into_iter()
        .map(|(n, p)| (n.to_string(), p))
        .collect(),
        objet_depart: Some(PLAQUE_FRACTUREE.into()),
        eldritch: None,
        sans_influence: false,
        brins: 0,
        stock: None,
    };
    let r = planifier(&demande).unwrap();
    let plan = r.plan.expect("plan depuis l'objet fracturé");
    // La vie fracturée reste dans toutes les situations du plan.
    assert!(plan.etapes.iter().all(|e| e.voulus.contains(&0)));

    // Un mod fracturé au mauvais tier bloque l'objectif.
    let mut bloque = demande.clone();
    bloque.voulus[0] = voulu(&pb.pool, "IncreasedLife12");
    assert!(matches!(
        planifier(&bloque),
        Err(ErreurForgePoe1::ObjetDepart(_))
    ));
}

#[test]
fn suivi_de_l_objet_en_cours() {
    let pb = construire_pool(PLAQUE, 84, None).unwrap();
    let voulus = vec![
        voulu(&pb.pool, "IncreasedLife8"),
        voulu(&pb.pool, "FireResist4"),
        voulu(&pb.pool, "ColdResist4"),
    ];
    let prix: std::collections::BTreeMap<String, f64> = [
        ("Chaos Orb", 1.0),
        ("Orb of Alchemy", 0.03),
        ("Orb of Transmutation", 0.03),
        ("Orb of Alteration", 0.07),
        ("Orb of Augmentation", 0.04),
        ("Regal Orb", 0.35),
        ("Exalted Orb", 12.0),
        ("Orb of Annulment", 3.0),
        ("Orb of Scouring", 0.4),
        ("Divine Orb", 150.0),
    ]
    .into_iter()
    .map(|(n, p)| (n.to_string(), p))
    .collect();
    let d = DemandePoe1 {
        base_id: PLAQUE.into(),
        ilvl: 84,
        influence: None,
        voulus,
        prix,
        objet_depart: None,
        eldritch: None,
        sans_influence: false,
        brins: 0,
        stock: None,
    };
    let noms = suivi::libelles(&d).unwrap();
    assert_eq!(noms.len(), 3);
    assert!(noms[0].contains("Life"), "{noms:?}");

    let c = suivi::conseiller(&d, PLAQUE_COPIEE).unwrap().unwrap();
    assert_eq!(c.base_nom, "Glorious Plate");
    assert_eq!(c.rarete, "Rare");
    assert_eq!(c.presents.len(), 2);
    assert_eq!(c.manquants.len(), 1);
    assert!(!c.fini);
    assert!(
        c.action.is_some() && c.reste.is_some_and(|r| r > 0.0),
        "{c:?}"
    );

    // Objet fini : plus d'action.
    let mut deux = d.clone();
    deux.voulus.pop();
    let c = suivi::conseiller(&deux, PLAQUE_COPIEE).unwrap().unwrap();
    assert!(c.fini && c.action.is_none());

    // Autre base : pas de conseil.
    let mut autre = d.clone();
    autre.base_id = "Metadata/Items/Armours/BodyArmours/BodyStr16".into();
    assert!(suivi::conseiller(&autre, PLAQUE_COPIEE).unwrap().is_none());
    assert!(suivi::conseiller(&d, "pas un objet").unwrap().is_none());
}

/// Bâton (Long Staff).
const BATON: &str = "Metadata/Items/Weapons/TwoHandWeapons/Staves/Staff3";

/// Faceted Fossil : les mods `delve` de niveau des gemmes ne sortent qu'avec lui, au poids du jeu ×10
/// (étiquette `gem`) ; le calcul colle à la simulation.
#[test]
fn faceted_ajoute_les_mods_de_gemmes() {
    let pb = construire_pool(BATON, 84, None).unwrap();
    let id = "DelveStrengthGemLevel1";
    let (i, w) = *pb
        .mods_fossiles
        .iter()
        .find(|(i, _)| pb.pool.affixes[*i as usize].id == id)
        .unwrap();
    assert_eq!(pb.pool.affixes[i as usize].weight, 0);
    assert_eq!(w, 1000);
    let voulus = vec![voulu(&pb.pool, id)];
    let goal = Goal::new(&pb.pool, &voulus).unwrap();
    assert_eq!(chance_rare(&pb.pool, &goal, 84, None, None), 0.0);
    let (p, force) = pool_fossiles_base(&pb, &[fossile("Faceted Fossil")]).unwrap();
    assert!(force.is_none());
    assert_eq!(poids_de(&p, id), 1000 * 1000);
    let c = chance_rare(&p, &goal, 84, None, None);
    proche(c, simuler_rare(&p, &goal, 84, None, None, 100_000), 0.03);
    let r = methodes(&pb, &voulus, &std::collections::BTreeMap::new()).unwrap();
    assert!(
        r.methodes
            .iter()
            .any(|m| m.genre == "fossile" && m.id.contains("Faceted")),
        "{:?}",
        r.methodes.iter().map(|m| &m.id).collect::<Vec<_>>()
    );
}

/// Hollow Fossil : l'Abyssal Socket est posé d'abord (une place de suffixe en moins), seulement sur une
/// base permise ; Sanctified : poids × (1 + (niveau − 40) / 100).
#[test]
fn hollow_et_sanctified() {
    let pb = construire_pool(BATON, 84, None).unwrap();
    let (p, force) = pool_fossiles_base(&pb, &[fossile("Hollow Fossil")]).unwrap();
    let socket = force.expect("Abyssal Socket forcé");
    assert_eq!(p.affixes[socket as usize].id, "DelveAbyssJewelSocket1");
    let voulus = vec![
        voulu(&pb.pool, "SpellAddedFireDamageTwoHand4"),
        voulu(&pb.pool, "IncreasedCastSpeedTwoHand5"),
    ];
    let goal = Goal::new(&pb.pool, &voulus).unwrap();
    let c = chance_rare(&p, &goal, 84, force, None);
    proche(c, simuler_rare(&p, &goal, 84, force, None, 1_000_000), 0.05);
    // un anneau n'accepte pas le Hollow Fossil
    let anneau = construire_pool(ANNEAU, 84, None).unwrap();
    assert!(pool_fossiles_base(&anneau, &[fossile("Hollow Fossil")]).is_none());

    let (p, _) = pool_fossiles_base(&pb, &[fossile("Sanctified Fossil")]).unwrap();
    for (a, b) in pb
        .pool
        .affixes
        .iter()
        .zip(&p.affixes)
        .filter(|(a, _)| a.weight > 0)
    {
        let attendu =
            (f64::from(a.weight) * (1.0 + (f64::from(a.req_ilvl) - 40.0) / 100.0)).round();
        assert_eq!(f64::from(b.weight), attendu * 100.0, "{}", a.id);
    }
}

#[test]
fn mods_voiles_proposes_et_eldritch_dans_la_demande() {
    const ARMURE: &str = "Metadata/Items/Armours/BodyArmours/BodyStr17";
    let pb = construire_pool(ARMURE, 84, None).unwrap();
    let voile = pb
        .pool
        .affixes
        .iter()
        .position(|a| a.id == "JunMasterVeiledPercentageLifeAndMana")
        .unwrap();
    // Poids nul dans le pool : jamais tiré par Chaos ou Exalted, seulement dévoilé.
    assert_eq!(pb.pool.affixes[voile].weight, 0);
    assert!(
        pb.mods_voiles
            .iter()
            .any(|&(i, w)| i as usize == voile && w > 0)
    );
    // Proposé comme objectif, marqué « jamais tiré au hasard ».
    let a = affixes(ARMURE, 84, None).unwrap();
    let g = a
        .affixes
        .iter()
        .find(|g| {
            g.paliers
                .iter()
                .any(|p| p.texte.contains("increased maximum Mana"))
        })
        .unwrap();
    assert!(g.essence);

    let voulus = vec![
        voulu(&pb.pool, "IncreasedLife9"),
        voulu(&pb.pool, "FireResist6"),
    ];
    let prix: BTreeMap<String, f64> = [
        ("Chaos Orb", 1.0),
        ("Orb of Alchemy", 0.5),
        ("Eldritch Chaos Orb", 2.0),
    ]
    .into_iter()
    .map(|(n, p)| (n.to_string(), p))
    .collect();
    let demande = |eldritch: Option<&str>, influence: Option<&str>| DemandePoe1 {
        prix: prix.clone(),
        base_id: ARMURE.into(),
        ilvl: 84,
        influence: influence.map(str::to_string),
        voulus: voulus.clone(),
        objet_depart: None,
        eldritch: eldritch.map(str::to_string),
        sans_influence: false,
        brins: 0,
        stock: None,
    };
    let cout = |d: DemandePoe1| planifier(&d).unwrap().plan.unwrap().cout_moyen;
    let sans = cout(demande(None, None));
    assert!(cout(demande(Some("eater"), None)) < sans);
    // Exarch : préfixes seulement ; la vie se relance alors sans toucher à la résistance.
    assert!(cout(demande(Some("exarch"), None)) < sans);
    // L'implicite Eldritch d'une base neuve est payé une fois (Lesser Ember pour l'Exarch), s'il est coté.
    let avant = cout(demande(Some("exarch"), None));
    let mut d = demande(Some("exarch"), None);
    d.prix.insert("Lesser Eldritch Ember".into(), 0.6);
    let plan = planifier(&d).unwrap().plan.unwrap();
    assert!((plan.cout_moyen - avant - 0.6).abs() < 1e-9);
    assert!(
        plan.actions
            .iter()
            .any(|a| a.action.starts_with("Lesser Eldritch Ember"))
    );
}

#[test]
fn double_influence() {
    // Deux influences : les mods des deux pools sont tirables, l'ordre ne compte pas.
    let simple = construire_pool(ANNEAU, 86, Some("Shaper")).unwrap();
    let double = construire_pool(ANNEAU, 86, Some("Shaper+Hunter")).unwrap();
    assert_eq!(double.influence.as_deref(), Some("Hunter+Shaper"));
    let tirables = |pb: &donnees::PoolPoe1| pb.pool.affixes.iter().filter(|a| a.weight > 0).count();
    assert!(tirables(&double) > tirables(&simple));
    let hunter = construire_pool(ANNEAU, 86, Some("Hunter")).unwrap();
    assert!(tirables(&double) > tirables(&hunter));
    assert!(construire_pool(ANNEAU, 86, Some("Shaper+Shaper")).is_err());
    assert!(construire_pool(ANNEAU, 86, Some("Shaper+Hunter+Elder")).is_err());
    let a = affixes(ANNEAU, 86, Some("Hunter+Shaper")).unwrap();
    assert!(a.affixes.len() > affixes(ANNEAU, 86, Some("Shaper")).unwrap().affixes.len());
}

#[test]
fn objet_a_double_influence_lu() {
    let texte = format!("{PLAQUE_COPIEE}--------\nShaper Item\nHunter Item\n");
    let o = analyser_objet(&texte).unwrap();
    assert_eq!(o.influence.as_deref(), Some("Hunter+Shaper"));
}

#[test]
fn multiplicateurs_de_generation() {
    // Les mods d'attaque n'ont que 50 % de leur poids sur une dague runique (Demon Dagger), mais
    // tout leur poids sur une dague d'attaque (Stiletto) ; un mod sans multiplicateur ne change pas.
    let poids = |base: &str, id: &str| {
        let pb = donnees::construire_pool(base, 84, None).unwrap();
        pb.pool.affixes.iter().find(|a| a.id == id).unwrap().weight
    };
    const RUNIQUE: &str = "Metadata/Items/Weapons/OneHandWeapons/Daggers/Dagger22";
    const ATTAQUE: &str = "Metadata/Items/Weapons/OneHandWeapons/Daggers/Dagger4";
    assert_eq!(poids(RUNIQUE, "LocalIncreasedAttackSpeed1"), 500);
    assert_eq!(poids(ATTAQUE, "LocalIncreasedAttackSpeed1"), 1000);
    assert_eq!(poids(RUNIQUE, "IncreasedManaWeapon1"), 1000);
}

#[test]
fn groupe_dominant_non_voulu_suivi_a_part() {
    // Pristine Fossil sur un bouclier : la Vie (non voulue) pèse 80 % des préfixes. Le résumé des
    // autres mods par un poids moyen donnait 28,7 % au lieu de 31,8 % ; le groupe dominant est
    // désormais suivi à part.
    let pb = construire_pool("Metadata/Items/Armours/Shields/ShieldDexInt13", 84, None).unwrap();
    // tous les paliers acceptés
    let tous = |id: &str| {
        let mut v = voulu(&pb.pool, id);
        v.max_tier = u8::MAX;
        v
    };
    let voulus = vec![tous("IncreasedMana1"), tous("LifeRegeneration1")];
    let goal = Goal::new(&pb.pool, &voulus).unwrap();
    let p = pool_fossiles(&pb.pool, &[fossile("Pristine Fossil")]);
    let c = chance_rare(&p, &goal, 84, None, None);
    let s = simuler_rare(&p, &goal, 84, None, None, 200_000);
    proche(c, s, 0.02);
}

#[test]
fn bases_experimentales_de_heist() {
    // Plafond d'affixes décalé par l'implicite : Simplex Amulet (-2 préfixes, -1 suffixe) n'a aucun
    // mod Magique et 1/2 en Rare ; Composite Ring (+3 / -3) n'a que des préfixes.
    let simplex = construire_pool("Metadata/Items/Amulets/AmuletE2", 84, None).unwrap();
    assert_eq!(simplex.pool.cap(Rarity::Magic), (0, 0));
    assert_eq!(simplex.pool.cap(Rarity::Rare), (1, 2));
    let composite = construire_pool("Metadata/Items/Rings/RingE3", 84, None).unwrap();
    assert_eq!(composite.pool.cap(Rarity::Magic), (4, 0));
    assert_eq!(composite.pool.cap(Rarity::Rare), (6, 0));
    assert_eq!(
        donnees::decalage_plafond(&[
            "+1 Prefix Modifier allowed\n-2 Suffix Modifiers allowed".into()
        ]),
        (1, -2)
    );

    let dex = |pb: &donnees::PoolPoe1| {
        pb.pool
            .affixes
            .iter()
            .find(|a| a.slot == Slot::Suffix && a.family == "Dexterity")
            .map(|a| WantedAffix {
                group: a.group,
                family: a.family_id,
                max_tier: u8::MAX,
                nature: Default::default(),
            })
            .unwrap()
    };
    let goal = Goal::new(&simplex.pool, &[dex(&simplex)]).unwrap();
    assert_eq!(
        chance_alteration(&simplex.pool, &goal, 84),
        Some((0.0, 0.0))
    );

    // Astrolabe Amulet : les six influences d'office, donc leurs mods tirables.
    let astrolabe = construire_pool("Metadata/Items/Amulets/AmuletE1", 84, None).unwrap();
    let neutre = construire_pool("Metadata/Items/Amulets/AmuletE3", 84, None).unwrap();
    assert!(astrolabe.pool.affixes.len() > neutre.pool.affixes.len() + 50);
    assert_eq!(
        astrolabe.influence.as_deref().map(|i| i.split('+').count()),
        Some(6)
    );
}

#[test]
fn alteration_par_enumeration_retrouve_la_formule() {
    // Sur une base ordinaire, l'énumération des bases à plafond décalé donne la formule fermée.
    let pb = construire_pool(ANNEAU, 86, None).unwrap();
    for voulus in [
        vec![voulu(&pb.pool, "IncreasedLife6")],
        vec![
            voulu(&pb.pool, "IncreasedLife5"),
            voulu(&pb.pool, "ColdResist4"),
        ],
    ] {
        let goal = Goal::new(&pb.pool, &voulus).unwrap();
        let (c, aug) = chance_alteration(&pb.pool, &goal, 86).unwrap();
        let (ce, auge) = chance_alteration_plafond(&pb.pool, &goal, 86).unwrap();
        proche(c, ce, 1e-9);
        proche(aug, auge, 1e-9);
    }
}

#[test]
fn verrous_complets_par_classe_en_3_30() {
    // 3.30 : un verrou complet par famille d'objets (armes, armures `…B`, bijoux `…C`), coûts différents.
    for base in [ANNEAU, PLAQUE] {
        let pb = construire_pool(base, 84, None).unwrap();
        let textes = solveur::textes_metamods(&pb);
        for t in [
            "Prefix Modifiers cannot be changed",
            "Suffix Modifiers cannot be changed",
            "Cannot roll Attack Modifiers",
            "Cannot roll Caster Modifiers",
        ] {
            assert!(
                textes.iter().any(|x| x == t),
                "{base} : {t} absent de {textes:?}"
            );
        }
    }
}

#[test]
fn verrou_partiel_de_la_3_30() {
    // « 1 Prefix Modifier cannot be changed » (1 Divine) sur un objet à un seul préfixe : agit comme le
    // verrou complet (4 Divine + 4 Blessed sur une armure), donc le plan devient moins cher.
    let pb = construire_pool(PLAQUE, 84, None).unwrap();
    let textes = solveur::textes_metamods(&pb);
    for t in [
        "1 Prefix Modifier cannot be changed",
        "2 Prefix Modifiers cannot be changed",
        "1 Suffix Modifier cannot be changed",
        "2 Suffix Modifiers cannot be changed",
    ] {
        assert!(textes.iter().any(|x| x == t), "{t} absent de {textes:?}");
    }
    let voulus = vec![
        voulu(&pb.pool, "IncreasedLife8"),
        voulu(&pb.pool, "FireResist4"),
        voulu(&pb.pool, "ColdResist4"),
    ];
    let prix: std::collections::BTreeMap<String, f64> = [
        ("Chaos Orb", 1.0),
        ("Orb of Alchemy", 0.03),
        ("Orb of Transmutation", 0.03),
        ("Orb of Alteration", 0.07),
        ("Orb of Augmentation", 0.04),
        ("Regal Orb", 0.35),
        ("Exalted Orb", 12.0),
        ("Orb of Annulment", 3.0),
        ("Orb of Scouring", 0.4),
        ("Divine Orb", 150.0),
        ("Blessed Orb", 1.0),
    ]
    .into_iter()
    .map(|(n, p)| (n.to_string(), p))
    .collect();
    let demande = |objet: &str| DemandePoe1 {
        base_id: PLAQUE.into(),
        ilvl: 84,
        influence: None,
        voulus: voulus.clone(),
        prix: prix.clone(),
        objet_depart: Some(objet.to_string()),
        eldritch: None,
        sans_influence: false,
        brins: 0,
        stock: None,
    };
    let complet = planifier(&demande(PLAQUE_COPIEE)).unwrap().plan.unwrap();
    let un = PLAQUE_COPIEE.replace(
        "Prefix Modifiers cannot be changed (crafted)",
        "1 Prefix Modifier cannot be changed (crafted)",
    );
    let partiel = planifier(&demande(&un)).unwrap().plan.unwrap();
    let racine = partiel
        .etapes
        .iter()
        .find(|e| e.id == partiel.racine)
        .unwrap();
    assert_eq!(
        racine.metamod.as_deref(),
        Some("1 Prefix Modifier cannot be changed")
    );
    // Même situation, même suite : le verrou partiel protège le seul préfixe comme le verrou complet.
    assert!((partiel.cout_moyen - complet.cout_moyen).abs() < 1e-6 * complet.cout_moyen);
    // Avec le verrou partiel, rien qui ajoute un mod ni de Scouring.
    for e in &partiel.etapes {
        if e.metamod.as_deref() == Some("1 Prefix Modifier cannot be changed") {
            assert!(
                e.action.starts_with("Chaos Orb")
                    || e.action.starts_with("Orb of Annulment")
                    || e.action.starts_with("Établi : retirer"),
                "{}",
                e.action
            );
        }
    }
    // Sans metamod : le plan pose le verrou partiel plutôt que le complet, plus cher.
    let nu = PLAQUE_COPIEE.replace(
        "{ Master Crafted Suffix Modifier \"of Prefixes\" (Rank: 1) }\nPrefix Modifiers cannot be changed (crafted)\n",
        "",
    );
    assert_ne!(nu, PLAQUE_COPIEE);
    let plan = planifier(&demande(&nu)).unwrap().plan.unwrap();
    assert!(
        plan.etapes.iter().all(|e| !e
            .action
            .contains("Établi : Prefix Modifiers cannot be changed")),
        "{:?}",
        plan.etapes.iter().map(|e| &e.action).collect::<Vec<_>>()
    );
}

#[test]
fn verrou_partiel_sur_un_cote_trop_plein() {
    // Deux préfixes sous « 1 Prefix Modifier cannot be changed » : celui qui reste est tiré au hasard,
    // hors du modèle : pas de plan depuis cet objet.
    let pb = construire_pool(PLAQUE, 84, None).unwrap();
    let deux = PLAQUE_COPIEE
        .replace(
            "{ Suffix Modifier \"of the Kiln\" (Tier: 4) — Elemental, Fire, Resistance }\n+26(24-29)% to Fire Resistance\n",
            "{ Prefix Modifier \"Reinforced\" (Tier: 8) — Defences, Armour }\n20(15-26)% increased Armour\n{ Suffix Modifier \"of the Kiln\" (Tier: 4) — Elemental, Fire, Resistance }\n+26(24-29)% to Fire Resistance\n",
        )
        .replace(
            "Prefix Modifiers cannot be changed (crafted)",
            "1 Prefix Modifier cannot be changed (crafted)",
        );
    let demande = DemandePoe1 {
        base_id: PLAQUE.into(),
        ilvl: 84,
        influence: None,
        voulus: vec![
            voulu(&pb.pool, "IncreasedLife8"),
            voulu(&pb.pool, "FireResist4"),
            voulu(&pb.pool, "ColdResist4"),
        ],
        prix: [("Chaos Orb".to_string(), 1.0)].into_iter().collect(),
        objet_depart: Some(deux),
        eldritch: None,
        sans_influence: false,
        brins: 0,
        stock: None,
    };
    let r = planifier(&demande).unwrap();
    assert_eq!(r.depart.as_ref().map(Vec::len), Some(4));
    assert!(r.plan.is_none());
}

/// Objets normal et magique à qualité : « Superior » est retiré avant de chercher la base.
#[test]
fn objet_depart_superior() {
    let normal = "Item Class: Body Armours\nRarity: Normal\nSuperior Shabby Jerkin\n--------\nQuality: +20% (augmented)\nEvasion Rating: 30 (augmented)\n--------\nItem Level: 40\n";
    assert_eq!(analyser_objet(normal).unwrap().base_nom, "Shabby Jerkin");
    let magique = "Item Class: Body Armours\nRarity: Magic\nSuperior Healthy Shabby Jerkin of the Fox\n--------\nQuality: +20% (augmented)\n--------\nItem Level: 40\n--------\n{ Prefix Modifier \"Healthy\" (Tier: 7) — Life }\n+25(20-29) to maximum Life\n{ Suffix Modifier \"of the Fox\" (Tier: 7) — Attribute }\n+12(8-12) to Dexterity\n";
    assert_eq!(analyser_objet(magique).unwrap().base_nom, "Shabby Jerkin");
}
