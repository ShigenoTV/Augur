//! Quel mod reforger (Copilot, idée retenue par Max le 10/12/2026, lot 1 : PoE 2).
//!
//! Pour chaque objet rare porté par le personnage importé de Path of Building,
//! Augur retire un à un ses mods explicites et recalcule DPS et EHP avec le
//! moteur de comparaison ([`comparaison::amelioration`], mêmes calculs que
//! l'overlay). Les mods sont classés du moins coûteux au plus coûteux à perdre :
//! le premier est celui à reforger en priorité.
//!
//! - Perte = perte de DPS en % + perte d'EHP en % (1 % de DPS vaut 1 % d'EHP,
//!   comme pour la recherche d'upgrades). Une résistance qui repasse sous le
//!   plafond fait chuter l'EHP : elle pèse donc lourd. Sans DPS calculé (compétence
//!   hors moteur), seul l'EHP compte et le résultat est marqué approximatif.
//! - Les lignes sont regroupées en mods grâce au pool de la Forge (un mod hybride
//!   sur deux lignes se retire d'un bloc) ; le côté (préfixe ou suffixe) et le
//!   palier viennent du même rapprochement. Base inconnue de la Forge : une ligne
//!   = un mod, sans côté, résultat approximatif.
//! - Un mod fracturé ne se retire pas : il est listé à part, jamais proposé.
//! - Pour chaque mod, une demande Forge prête : l'objet porté comme objet de
//!   départ, les autres mods à garder à leur palier actuel. « Reforger dans la
//!   Forge » l'ouvre ; le joueur y ajoute le mod qu'il veut à la place.

use super::atelier::{self, DemandePlan};
use super::moteur::{AffixPool, Rarity, Slot};
use super::objectif::{MAX_WANTED, WantedAffix};
use super::proposition::{ILVL_SUPPOSE, Reconnu, ilvl, rarete, reconnaitre, texte_depart};
use super::suivi::gabarit;
use crate::cible::explicites;
use crate::comparaison::{self, lignes_objet};
use crate::pob::{BuildPob, ObjetPob};
use serde::Serialize;

/// Un mod de l'objet porté et ce que coûterait sa perte.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModAReforger {
    /// Lignes du mod (« / » entre les lignes d'un mod hybride).
    pub texte: String,
    /// « prefix » ou « suffix » ; `None` si le mod n'est pas reconnu.
    pub cote: Option<&'static str>,
    /// Palier (1 = meilleur), si le mod est reconnu.
    pub palier: Option<u8>,
    /// Mod fracturé : il ne se retire pas.
    pub fracture: bool,
    /// Mod de l'établi (PoE 1) : il se retire et se repose à l'établi.
    pub etabli: bool,
    /// Perte de DPS en % si le mod disparaît (`None` : DPS non calculé).
    pub perte_dps: Option<f64>,
    /// Perte d'EHP en %.
    pub perte_ehp: f64,
    /// Perte totale en % (DPS + EHP) : le classement se fait sur elle.
    pub perte: f64,
    /// Demande Forge : l'objet porté comme départ, les autres mods à garder.
    /// `None` si la base est inconnue de la Forge.
    pub demande: Option<DemandePlan>,
}

/// Classement des mods d'un objet porté.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjetAReforger {
    /// Emplacement PoB (« Helmet », « Ring 1 »…).
    pub emplacement: String,
    pub objet: String,
    pub base: String,
    /// Mods du moins coûteux au plus coûteux à perdre ; les fracturés à la fin.
    pub mods: Vec<ModAReforger>,
    /// DPS calculé par le moteur (sinon seul l'EHP compte).
    pub dps_calcule: bool,
    pub approximatif: bool,
}

/// Ordre d'affichage des emplacements (les autres à la fin, dans l'ordre de PoB).
pub(crate) const ORDRE: [&str; 10] = [
    "Weapon 1",
    "Weapon 2",
    "Helmet",
    "Body Armour",
    "Gloves",
    "Boots",
    "Amulet",
    "Ring 1",
    "Ring 2",
    "Belt",
];

/// Tous les objets rares portés (non corrompus, avec au moins deux mods), arme d'abord.
pub fn classer_tout(build: &BuildPob) -> Vec<ObjetAReforger> {
    let mut v: Vec<ObjetAReforger> = build
        .objets
        .iter()
        .filter_map(|o| classer(build, &o.emplacement))
        .collect();
    ordonner(&mut v);
    v
}

/// Range les objets dans l'ordre d'affichage des emplacements (arme d'abord).
pub fn ordonner(objets: &mut [ObjetAReforger]) {
    objets.sort_by_key(|o| {
        ORDRE
            .iter()
            .position(|e| *e == o.emplacement)
            .unwrap_or(ORDRE.len())
    });
}

fn corrompu(o: &ObjetPob) -> bool {
    o.texte.lines().any(|l| l.trim() == "Corrupted")
}

/// Classe les mods de l'objet porté à `emplacement`. `None` si l'objet n'est pas un rare
/// reforgeable (absent, autre rareté, corrompu, moins de deux mods).
pub fn classer(build: &BuildPob, emplacement: &str) -> Option<ObjetAReforger> {
    let o = build.objet(emplacement)?;
    if rarete(o) != Some(Rarity::Rare) || corrompu(o) {
        return None;
    }
    let expl = explicites(o);
    if expl.len() < 2 {
        return None;
    }
    let lignes: Vec<String> = expl.iter().map(|(_, l)| l.clone()).collect();
    let raw: Vec<&str> = lignes_objet(o);
    let fracturee = |i: usize| {
        raw.get(expl[i].0)
            .is_some_and(|r| r.contains("{fractured}"))
    };

    // Rapprochement avec le pool de la Forge (si la base y est).
    let nom_base = o.base.clone().or_else(|| o.nom.clone()).unwrap_or_default();
    let base = atelier::bases()
        .ok()
        .and_then(|v| v.into_iter().find(|b| b.nom == nom_base));
    let (ilvl, ilvl_suppose) = match ilvl(o) {
        Some(n) => (n, false),
        None => (ILVL_SUPPOSE, true),
    };
    let pool_base = base
        .as_ref()
        .and_then(|b| atelier::pool(&b.id, ilvl).ok().map(|(_, pb)| pb));
    let (reconnus, inconnues): (Vec<Reconnu>, Vec<usize>) = match &pool_base {
        Some(pb) => {
            let g: Vec<Vec<String>> = pb
                .pool
                .affixes
                .iter()
                .map(|a| a.text.lines().map(gabarit).collect())
                .collect();
            reconnaitre(&pb.pool, &g, &lignes)
        }
        None => (Vec::new(), (0..lignes.len()).collect()),
    };

    // Un mod = un bloc de lignes (rangs dans `expl`) et son affixe reconnu.
    struct Bloc {
        lignes: Vec<usize>,
        affixe: Option<usize>,
    }
    let mut blocs: Vec<Bloc> = reconnus
        .iter()
        .map(|r| Bloc {
            lignes: r.lignes.clone().collect(),
            affixe: Some(r.idx),
        })
        .chain(inconnues.iter().map(|&i| Bloc {
            lignes: vec![i],
            affixe: None,
        }))
        .collect();
    blocs.sort_by_key(|b| b.lignes[0]);

    // Texte de départ pour la Forge (mêmes règles que le craft proposé).
    let depart = match (&base, &pool_base) {
        (Some(b), Some(pb)) => {
            let marquees: Vec<(String, bool)> = (0..expl.len())
                .map(|i| (lignes[i].clone(), fracturee(i)))
                .collect();
            Some(texte_depart(
                b,
                Rarity::Rare,
                ilvl,
                &pb.pool,
                &reconnus,
                &marquees,
                &inconnues,
            ))
        }
        _ => None,
    };

    let dps_calcule = comparaison::competence_comparee(build).is_some_and(|(_, _, s)| s);
    let mut approximatif = pool_base.is_none() || !inconnues.is_empty() || ilvl_suppose;
    let mut mods: Vec<ModAReforger> = Vec::new();
    for bloc in &blocs {
        let retirees: Vec<usize> = bloc.lignes.iter().map(|&i| expl[i].0).collect();
        let apres: Vec<String> = raw
            .iter()
            .enumerate()
            .filter(|(i, _)| !retirees.contains(i))
            .map(|(_, l)| (*l).to_string())
            .collect();
        let gain = comparaison::amelioration(build, emplacement, &apres).ok();
        approximatif |= gain.as_ref().is_none_or(|g| g.approximatif);
        let (perte_dps, perte_ehp, perte) = gain.as_ref().map_or((None, 0.0, 0.0), |g| {
            (
                g.gain_dps().map(|p| 0.0 - p),
                0.0 - g.gain_ehp(),
                0.0 - g.gain(),
            )
        });
        let affixe = bloc
            .affixe
            .and_then(|i| pool_base.as_ref().map(|pb| &pb.pool.affixes[i]));
        mods.push(ModAReforger {
            texte: bloc
                .lignes
                .iter()
                .map(|&i| lignes[i].as_str())
                .collect::<Vec<_>>()
                .join(" / "),
            cote: affixe.map(|a| match a.slot {
                Slot::Prefix => "prefix",
                Slot::Suffix => "suffix",
            }),
            palier: affixe.map(|a| a.tier),
            fracture: bloc.lignes.iter().any(|&i| fracturee(i)),
            etabli: false,
            perte_dps,
            perte_ehp,
            perte,
            demande: None,
        });
    }
    // Demande Forge de chaque mod : les autres mods reconnus à garder à leur palier actuel, au plus
    // MAX_WANTED, les plus coûteux à perdre d'abord.
    if let (Some(b), Some(pb), Some(d)) = (&base, &pool_base, &depart) {
        for k in 0..mods.len() {
            let mut autres: Vec<usize> = (0..blocs.len())
                .filter(|&j| j != k && blocs[j].affixe.is_some())
                .collect();
            autres.sort_by(|&x, &y| mods[y].perte.total_cmp(&mods[x].perte));
            autres.truncate(MAX_WANTED);
            let voulus = autres
                .iter()
                .filter_map(|&j| blocs[j].affixe)
                .map(|i| a_garder(&pb.pool, i))
                .collect();
            mods[k].demande = Some(DemandePlan {
                rune: None,
                base_id: b.id.clone(),
                ilvl,
                voulus,
                exclues: vec![],
                objet_depart: Some(d.clone()),
                stock: None,
                finitions: Default::default(),
            });
        }
    }
    mods.sort_by(|a, b| {
        a.fracture
            .cmp(&b.fracture)
            .then(a.perte.total_cmp(&b.perte))
    });
    Some(ObjetAReforger {
        emplacement: emplacement.to_string(),
        objet: o.nom.clone().unwrap_or_else(|| nom_base.clone()),
        base: nom_base,
        mods,
        dps_calcule,
        approximatif,
    })
}

/// Classement : les fracturés à la fin, sinon du moins coûteux au plus coûteux à perdre.
pub fn trier(mods: &mut [ModAReforger]) {
    mods.sort_by(|a, b| {
        a.fracture
            .cmp(&b.fracture)
            .then(a.perte.total_cmp(&b.perte))
    });
}

/// Pertes en % (DPS, EHP, total) quand DPS et EHP passent de `avant` à `apres`. Sans DPS
/// (`dps_avant` nul), seul l'EHP compte.
pub fn pertes(dps: (f64, f64), ehp: (f64, f64)) -> (Option<f64>, f64, f64) {
    let pct = |(a, b): (f64, f64)| if a > 0.0 { (1.0 - b / a) * 100.0 } else { 0.0 };
    let d = (dps.0 > 0.0).then(|| pct(dps));
    let e = pct(ehp);
    (d, e, d.unwrap_or(0.0) + e)
}

/// Mod à garder tel quel : sa famille, à son palier actuel ou mieux.
fn a_garder(pool: &AffixPool, idx: usize) -> WantedAffix {
    let a = &pool.affixes[idx];
    WantedAffix {
        group: a.group,
        family: a.family_id,
        max_tier: a.tier,
        nature: Default::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pob::lire_xml;

    fn build(casque: &str) -> BuildPob {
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
+1 to Level of all Spell Skills
</Item>
<Item id="2">{casque}</Item>
<ItemSet id="1"><Slot name="Weapon 1" itemId="1"/><Slot name="Helmet" itemId="2"/></ItemSet>
</Items>
</PathOfBuilding2>"#
        );
        lire_xml(&xml).unwrap()
    }

    const CASQUE: &str = "Rarity: RARE\nGrim Veil\nTwig Circlet\nItem Level: 82\nImplicits: 0\n+90 to maximum Life\n+32% to Fire Resistance\n+12 to Dexterity\n";

    #[test]
    fn classe_du_moins_au_plus_couteux() {
        let r = classer(&build(CASQUE), "Helmet").unwrap();
        for m in &r.mods {
            eprintln!(
                "{} {:?} T{:?} perte {:.2} (dps {:?}, ehp {:.2})",
                m.texte, m.cote, m.palier, m.perte, m.perte_dps, m.perte_ehp
            );
        }
        assert_eq!(r.base, "Twig Circlet");
        assert!(r.dps_calcule);
        assert_eq!(r.mods.len(), 3);
        // La Dextérité ne sert ni au DPS du sort ni à l'EHP : c'est elle qu'on reforge.
        assert_eq!(r.mods[0].texte, "+12 to Dexterity");
        assert!(r.mods[0].perte.abs() < 1e-6, "{}", r.mods[0].perte);
        assert!(r.mods.windows(2).all(|w| w[0].perte <= w[1].perte));
        assert!(r.mods[1..].iter().all(|m| m.perte > 0.0));
        let vie = r.mods.iter().find(|m| m.texte.contains("Life")).unwrap();
        assert_eq!(vie.cote, Some("prefix"));
        assert!(vie.palier.is_some());
    }

    #[test]
    fn demande_forge_garde_les_autres_mods() {
        let r = classer(&build(CASQUE), "Helmet").unwrap();
        let m = &r.mods[0];
        let d = m.demande.as_ref().unwrap();
        // Les deux autres mods à garder, pas celui qu'on reforge.
        assert_eq!(d.voulus.len(), 2);
        let o = atelier::analyser_objet(d.objet_depart.as_deref().unwrap()).unwrap();
        assert_eq!(o.mods.len(), 3);
        assert!(o.mods.iter().all(|x| x.reconnu), "{:?}", o.mods);
    }

    #[test]
    fn fracture_a_la_fin_et_objets_ecartes() {
        let fracture = "Rarity: RARE\nGrim Veil\nTwig Circlet\nItem Level: 82\nImplicits: 0\n{fractured}+12 to Dexterity\n+90 to maximum Life\n+32% to Fire Resistance\n";
        let r = classer(&build(fracture), "Helmet").unwrap();
        assert!(r.mods.last().unwrap().fracture);
        assert!(r.mods[..2].iter().all(|m| !m.fracture));
        // Corrompu, unique, un seul mod : rien à reforger.
        let corrompu = format!("{CASQUE}Corrupted\n");
        assert!(classer(&build(&corrompu), "Helmet").is_none());
        let unique = "Rarity: UNIQUE\nCrown of Thorns\nTwig Circlet\nImplicits: 0\n+30 to maximum Life\n+10 to Dexterity\n";
        assert!(classer(&build(unique), "Helmet").is_none());
        let seul = "Rarity: RARE\nGrim Veil\nTwig Circlet\nImplicits: 0\n+90 to maximum Life\n";
        assert!(classer(&build(seul), "Helmet").is_none());
        // Base inconnue de la Forge : une ligne = un mod, sans côté, approximatif.
        let inconnu = "Rarity: RARE\nGrim Veil\nMystery Hood\nImplicits: 0\n+90 to maximum Life\n+12 to Dexterity\n";
        let r = classer(&build(inconnu), "Helmet").unwrap();
        assert!(r.approximatif);
        assert!(
            r.mods
                .iter()
                .all(|m| m.cote.is_none() && m.demande.is_none())
        );
        // Tout le personnage : la baguette et le casque.
        let tout = classer_tout(&build(CASQUE));
        assert_eq!(
            tout.iter()
                .map(|o| o.emplacement.as_str())
                .collect::<Vec<_>>(),
            ["Weapon 1", "Helmet"]
        );
        // Sur la baguette, le +1 aux sorts et les dégâts de foudre coûtent du DPS.
        assert!(tout[0].mods.iter().all(|m| m.perte_dps.unwrap() > 0.0));
    }
}
