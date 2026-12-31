//! Solveur PoE 1 : l'enchaînement de monnaies au coût moyen minimal pour atteindre l'objectif.
//!
//! On cherche la meilleure décision dans chaque situation, et pas seulement la meilleure méthode de
//! spam. Les actions proposées sont :
//!
//! - les spams : Transmutation, Alteration, Alchemy, Chaos, Essences ;
//! - les ajouts : Augmentation, Regal, Exalted ;
//! - les retraits : Annulment, Scouring ;
//! - les metamods de l'établi : « Prefix / Suffix Modifiers cannot be changed », leurs versions
//!   partielles de la 3.30 (« 1 / 2 … Modifier(s) cannot be changed », voir `Meta::partiel`) et
//!   « Cannot roll Attack / Caster Modifiers » ;
//! - le retrait du craft (1 Orb of Scouring) et le craft d'établi final.
//!
//! Règles des metamods, relevées dans le code de l'émulateur Craft of Exile pour PoE 1 :
//!
//! - **Chaos** sur un objet aux préfixes (suffixes) verrouillés : on garde ce côté, et le reste de
//!   l'objet est refait. On tire 4, 5 ou 6 mods au total, moins les mods gardés ; le metamod part.
//! - **Scouring** avec verrou : on garde le côté verrouillé et on retire le reste, metamod compris.
//!   L'objet devient Normal (0 mod), Magique (1 mod) ou Rare (2 mods ou plus).
//! - **Annulment** : retire un mod au hasard (chances égales) parmi ceux qui ne sont pas verrouillés,
//!   metamod compris.
//! - **Cannot roll Attack / Caster Modifiers** : les ajouts (Exalted, Regal, Augmentation) ne tirent
//!   plus les mods qui portent le tag `attack` / `caster`.
//!
//! On ne pose qu'un seul mod d'établi à la fois, sauf pour finir : « Can have up to 3 Crafted
//! Modifiers » puis les deux voulus qui manquent (multimod).
//!
//! Comme pour les spams Rare, chaque mod voulu est suivi exactement, et les autres mods sont résumés
//! par leur nombre de chaque côté (poids restant moyen ; dans un tirage depuis un côté vide, le groupe
//! non voulu le plus lourd est suivi à part). Le problème est un plus court chemin
//! stochastique, où l'on minimise le coût moyen. Les relances (Chaos, Alteration, Essence…) mènent
//! toujours à la même loi d'objets, quel que soit l'objet de départ. Chaque loi est donc un « nœud »
//! dont la valeur est résolue exactement par itération de politique : une évaluation affine, puis un
//! système linéaire entre les nœuds. Les boucles locales (Exalted puis Annulment) sont traitées par
//! Gauss-Seidel.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};

use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use serde::Serialize;

use crate::forge::{AffixIdx, AffixPool, Class, Goal, GroupId, Rarity, Slot, WantedAffix};

use super::calcul::{
    ALCHEMY, ALTERATION, AUGMENTATION, CHAOS, Conso, DEUX_MODS_MAGIQUE, RESONATEURS, SCOURING,
    meilleurs_fossiles,
};
use super::donnees::{PoolPoe1, TAG_ATTAQUE, TAG_SORT};

/// Nombre de mods voulus au plus pour le solveur : au-delà, le calcul devient trop long pour l'appli
/// (moins d'une seconde à 4 mods ; à 5 ou 6, la recherche d'une première politique qui aboutit échoue).
pub const VOULUS_MAX: usize = 6;

pub const TRANSMUTATION: &str = "Orb of Transmutation";
pub const REGAL: &str = "Regal Orb";
pub const EXALTED: &str = "Exalted Orb";
pub const DOMINANCE: &str = "Orb of Dominance";
pub const ANNULMENT: &str = "Orb of Annulment";
pub const ELDRITCH_CHAOS: &str = "Eldritch Chaos Orb";
pub const ELDRITCH_EXALTED: &str = "Eldritch Exalted Orb";
pub const ELDRITCH_ANNULMENT: &str = "Eldritch Orb of Annulment";
pub const VEILED_CHAOS: &str = "Veiled Chaos Orb";
pub const VEILED_EXALTED: &str = "Veiled Exalted Orb";
/// Fracturing Orb : sur un Rare d'au moins 4 mods sans mod fracturé.
pub const FRACTURING: &str = "Fracturing Orb";
pub const VAAL: &str = "Vaal Orb";
pub const TAINTED_CHAOS: &str = "Tainted Chaos Orb";
pub const TAINTED_EXALTED: &str = "Tainted Exalted Orb";
const FRACTURE_MODS_MIN: usize = 4;
/// Bestiaire (crafts d'Einhar) : bêtes consommées.
pub const CRAICIC_CROAKER: &str = "Craicic Croaker";
pub const CRAICIC_MAW: &str = "Craicic Maw";
const EMPREINTE: &str = "Bestiaire : empreinte de l'objet Magique (Craicic Croaker)";
const RESTAURER_EMPREINTE: &str = "Remettre l'empreinte (retour à l'objet Magique gardé)";
/// (côté ajouté, bête, libellé) : Farric Lynx Alpha ajoute un suffixe puis retire un préfixe.
const BASCULES: [(usize, &str, &str); 2] = [
    (
        1,
        "Farric Lynx Alpha",
        "Bestiaire : un suffixe ajouté, un préfixe retiré (Farric Lynx Alpha)",
    ),
    (
        0,
        "Farric Wolf Alpha",
        "Bestiaire : un préfixe ajouté, un suffixe retiré (Farric Wolf Alpha)",
    ),
];
/// Bête de « Add a Mod to a … Item » par influence (avec une Craicic Maw).
pub const BETES_INFLUENCE: [(&str, &str); 6] = [
    ("Shaper", "Fenumal Devourer"),
    ("Elder", "Saqawine Blood Viper"),
    ("Redeemer", "Fenumal Queen"),
    ("Hunter", "Craicic Watcher"),
    ("Crusader", "Farric Goliath"),
    ("Warlord", "Fenumal Scrabbler"),
];

/// Action « on repart d'une base neuve » (sans monnaie).
const NOUVELLE_BASE: &str = "Nouvelle base (l'objet fracturé est laissé)";
const NOUVELLE_BASE_CORROMPU: &str = "Nouvelle base (l'objet corrompu est laissé)";

/// Monnaies Foulborn (3.30d) : comme l'Augmentation, le Regal et l'Exalted, sans la moitié basse des
/// tiers de chaque famille (`donnees::masque_foulborn`).
pub const FOULBORN_AUGMENTATION: &str = "Foulborn Orb of Augmentation";
pub const FOULBORN_REGAL: &str = "Foulborn Regal Orb";
pub const FOULBORN_EXALTED: &str = "Foulborn Exalted Orb";

/// Exalted Orb d'une influence (« Shaper's Exalted Orb », « Crusader's Exalted Orb »…) : pose
/// l'influence sur un objet Rare qui n'en a pas, puis ajoute un mod de cette influence.
pub fn exalted_influence(influence: &str) -> String {
    format!("{influence}'s Exalted Orb")
}
/// Crafts Harvest « Reforge a Rare item with new random modifiers, including a [étiquette] modifier » :
/// (étiquette du mod garanti, Lifeforce, quantité). Coûts du jeu (3.30).
const RECOLTES: [(&str, &str, f64); 16] = [
    ("attack", WILD, 75.0),
    ("attribute", VIVID, 200.0),
    ("caster", PRIMAL, 75.0),
    ("chaos", VIVID, 100.0),
    ("cold", VIVID, 50.0),
    ("critical", PRIMAL, 150.0),
    ("defences", PRIMAL, 75.0),
    ("drop", VIVID, 200.0),
    ("elemental", WILD, 200.0),
    ("fire", WILD, 50.0),
    ("life", WILD, 75.0),
    ("lightning", PRIMAL, 50.0),
    ("mana", PRIMAL, 200.0),
    ("minion", PRIMAL, 200.0),
    ("physical", VIVID, 50.0),
    ("speed", VIVID, 150.0),
];
/// Crafts Harvest « Augment » : un mod de l'étiquette est ajouté, puis un autre mod est retiré au
/// hasard. (étiquette, Lifeforce, quantité).
const AUGMENTS: [(&str, &str, f64); 11] = [
    ("attack", WILD, 17_500.0),
    ("caster", PRIMAL, 17_500.0),
    ("chaos", VIVID, 17_500.0),
    ("cold", VIVID, 15_000.0),
    ("critical", PRIMAL, 20_000.0),
    ("defences", PRIMAL, 17_500.0),
    ("fire", WILD, 15_000.0),
    ("life", WILD, 17_500.0),
    ("lightning", PRIMAL, 15_000.0),
    ("physical", VIVID, 15_000.0),
    ("speed", VIVID, 20_000.0),
];
/// Harvest « Reforge Influence » : 5 000 Primal Lifeforce (plus 1 Sacred, non compté, comme pour les
/// Augments ; Craft of Exile 3.30).
const REFORGE_INFLUENCE: f64 = 5_000.0;
pub const WILD: &str = "Wild Crystallised Lifeforce";
/// Harvest Reforge More / Less Likely : 200 Wild Lifeforce ; poids des groupes déjà sur l'objet ×10 ou
/// ×0,1 (émulateur de Craft of Exile, `reforgeMoreLikelyEffect` / `reforgeLessLikelyEffect`).
const PROBABLE_WILD: f64 = 200.0;
const PROBABLE_PLUS: f64 = 10.0;
const PROBABLE_MOINS: f64 = 0.1;
pub const VIVID: &str = "Vivid Crystallised Lifeforce";
pub const PRIMAL: &str = "Primal Crystallised Lifeforce";

/// Mods proposés au dévoilement (Jun).
const CHOIX_DEVOILEMENT: usize = 3;

/// Metamod « Can have up to 3 Crafted Modifiers ».
const MULTIMOD: &str = "StrIntMasterItemGenerationCanHaveMultipleCraftedMods";

/// Metamods de l'établi, par id de mod RePoE. Depuis la 3.30, les verrous complets existent en trois
/// variantes de coût : armes (id seul), armures (`…B`) et bijoux (`…C`) ; voir [`metamod`].
/// Verrous partiels (3.30, « 1 / 2 Prefix Modifier(s) cannot be changed ») : voir [`Meta::partiel`].
const METAMODS: [(&str, Meta); 8] = [
    (
        "StrMasterItemGenerationCannotChangeOnePrefixes",
        Meta::VerrouUnPrefixe,
    ),
    (
        "StrMasterItemGenerationCannotChangeTwoPrefixes",
        Meta::VerrouDeuxPrefixes,
    ),
    (
        "DexMasterItemGenerationCannotChangeOneSuffixes",
        Meta::VerrouUnSuffixe,
    ),
    (
        "DexMasterItemGenerationCannotChangeTwoSuffixes",
        Meta::VerrouDeuxSuffixes,
    ),
    (
        "StrMasterItemGenerationCannotChangePrefixes",
        Meta::VerrouPrefixes,
    ),
    (
        "DexMasterItemGenerationCannotChangeSuffixes",
        Meta::VerrouSuffixes,
    ),
    (
        "IntMasterItemGenerationCannotRollAttackAffixes",
        Meta::SansAttaque,
    ),
    (
        "StrDexMasterItemGenerationCannotRollCasterAffixes",
        Meta::SansSort,
    ),
];

/// Plan conseillé : coût moyen minimal et ce qu'il consomme en moyenne.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanPoe1 {
    /// Coût moyen jusqu'à l'objet fini, en Chaos (prix fournis par l'appli).
    pub cout_moyen: f64,
    /// Première action, sur l'objet Normal.
    pub depart: String,
    /// Actions utilisées, avec leur nombre moyen, de la plus fréquente à la moins fréquente.
    pub actions: Vec<UsageAction>,
    /// Monnaies consommées en moyenne.
    pub monnaies: Vec<Conso>,
    /// Monnaies sans prix : les actions qui les utilisent sont écartées.
    pub sans_prix: Vec<String>,
    /// Pas à pas : l'action conseillée dans chaque situation rencontrée, la plus fréquente d'abord.
    /// L'appli y retrouve la situation de l'objet du joueur.
    pub etapes: Vec<EtapePlan>,
    /// Identifiant de la situation de départ (objet Normal) dans `etapes`.
    pub racine: usize,
    /// Lois des relances (Alchemy, Chaos, Essence, Alteration…) partagées par plusieurs situations.
    pub relances: Vec<IssuesPlan>,
    /// Dispersion du coût : le plan suivi sur de nombreux crafts simulés. `None` si la simulation
    /// n'a rien donné.
    pub simulation: Option<SimulationPoe1>,
    /// Mode « Je n'ai que… » : chance de finir avec le stock du joueur et ce que le plan en consomme.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stock: Option<crate::forge::stock::BilanStock>,
}

/// Crafts simulés en suivant le plan : coût médian, 9 fois sur 10, 99 fois sur 100.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SimulationPoe1 {
    /// Crafts simulés qui ont abouti.
    pub essais: u64,
    /// Crafts arrêtés avant la fin (plafond d'actions) : comptés comme des échecs.
    pub interrompus: u64,
    /// Coût moyen des crafts simulés : contrôle, il doit retrouver le coût moyen du plan.
    pub moyenne: f64,
    pub mediane: f64,
    pub p90: f64,
    pub p99: f64,
    /// Coût aux quantiles 0 %, 0,5 %, …, 100 % des crafts aboutis (`QUANTILES` + 1 valeurs
    /// croissantes), pour « avec mon budget, quelle chance de finir ? ».
    pub quantiles: Vec<f64>,
}

/// Résolution de [`SimulationPoe1::quantiles`] : un point tous les 0,5 % (comme en PoE 2).
pub const QUANTILES: usize = 200;
/// Nombre d'actions simulées au total, réparti entre les crafts (quelques dixièmes de seconde).
const ACTIONS_SIMULEES: f64 = 2e7;
const CRAFTS_MIN: f64 = 2_000.0;
const CRAFTS_MAX: f64 = 20_000.0;

/// Une situation de l'objet et ce qu'il faut y faire.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EtapePlan {
    /// « Normal », « Magique » ou « Rare ».
    pub rarete: String,
    /// Mods voulus présents (indices dans la liste demandée).
    pub voulus: Vec<usize>,
    /// Mods voulus dont le groupe est pris par un tier trop bas (indices).
    pub mauvais_tiers: Vec<usize>,
    /// Autres mods : préfixes, suffixes.
    pub autres_prefixes: u8,
    pub autres_suffixes: u8,
    /// Metamod d'établi présent (texte), s'il y en a un.
    pub metamod: Option<String>,
    /// Memory Strands restantes, au moins (0 : aucune).
    pub brins: u8,
    /// Mods fracturés par une Fracturing Orb en cours de craft : voulus (indices), autres mods.
    pub voulus_fractures: Vec<usize>,
    pub autres_fractures: u8,
    /// Action conseillée.
    pub action: String,
    /// Coût moyen restant jusqu'à l'objet fini, action comprise, en Chaos.
    pub reste: f64,
    /// Nombre moyen de passages par cette situation sur un craft.
    pub passages: f64,
    /// Identifiant de la situation (cible des branches).
    pub id: usize,
    /// Coût d'une utilisation de l'action conseillée, en Chaos.
    pub cout: f64,
    /// Issues de l'action quand elle refait l'objet : indice dans `PlanPoe1::relances`.
    pub relance: Option<usize>,
    /// Issues de l'action sinon (vide avec une relance).
    pub issues: IssuesPlan,
}

/// Issues d'une action, de la plus probable à la moins probable, vers les situations gardées
/// dans `etapes` ou l'objet fini ; les autres sont regroupées.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IssuesPlan {
    pub branches: Vec<BranchePlan>,
    /// Probabilité cumulée des issues regroupées (situations trop rares pour le pas à pas).
    pub autres_issues: f64,
    /// Nombre d'issues regroupées.
    pub nombre_autres: usize,
}

/// Une issue de l'action conseillée.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BranchePlan {
    /// Situation d'arrivée ; `None` : objet fini.
    pub vers: Option<usize>,
    pub probabilite: f64,
}

/// Situations gardées dans le pas à pas : celles où l'on passe au moins une fois sur mille crafts,
/// au plus `ETAPES_MAX` (quelques centaines en pratique).
pub const ETAPES_MAX: usize = 2000;
const PASSAGES_MIN: f64 = 1e-3;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageAction {
    pub action: String,
    pub nombre: f64,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
enum Rarete {
    Normal,
    Magique,
    Rare,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
enum Meta {
    Aucun,
    VerrouPrefixes,
    VerrouSuffixes,
    VerrouUnPrefixe,
    VerrouDeuxPrefixes,
    VerrouUnSuffixe,
    VerrouDeuxSuffixes,
    SansAttaque,
    SansSort,
}

impl Meta {
    /// Côté occupé par le metamod (0 préfixe, 1 suffixe).
    fn cote(self) -> Option<usize> {
        match self {
            Meta::Aucun => None,
            Meta::VerrouSuffixes | Meta::VerrouUnSuffixe | Meta::VerrouDeuxSuffixes => Some(0),
            Meta::VerrouPrefixes
            | Meta::VerrouUnPrefixe
            | Meta::VerrouDeuxPrefixes
            | Meta::SansAttaque
            | Meta::SansSort => Some(1),
        }
    }
    /// Côté protégé par le metamod.
    fn verrou(self) -> Option<usize> {
        match self {
            Meta::VerrouPrefixes | Meta::VerrouUnPrefixe | Meta::VerrouDeuxPrefixes => Some(0),
            Meta::VerrouSuffixes | Meta::VerrouUnSuffixe | Meta::VerrouDeuxSuffixes => Some(1),
            _ => None,
        }
    }
    /// Verrou partiel (3.30) : nombre de mods protégés du côté verrouillé.
    ///
    /// Règle relevée dans l'émulateur Craft of Exile : un Chaos (relance) ou un Annulment garde N mods
    /// tirés au hasard parmi ceux du côté ; un Scouring ne les protège pas. On ne pose donc un verrou
    /// partiel que si le côté a au plus N mods : il agit alors comme le verrou complet, pour moins
    /// cher. Ensuite, seuls Chaos, Annulment (qui n'ajoutent rien au côté) et le retrait du craft
    /// sont proposés, pour que cela reste vrai.
    fn partiel(self) -> Option<u8> {
        match self {
            Meta::VerrouUnPrefixe | Meta::VerrouUnSuffixe => Some(1),
            Meta::VerrouDeuxPrefixes | Meta::VerrouDeuxSuffixes => Some(2),
            _ => None,
        }
    }
    fn variante(self) -> usize {
        match self {
            Meta::SansAttaque => 1,
            Meta::SansSort => 2,
            _ => 0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
struct Etat {
    rarete: Rarete,
    /// Voulus présents.
    bons: u8,
    /// Voulus dont le groupe est pris par un mauvais tier.
    bloques: u8,
    /// Autres mods, par côté.
    autres: [u8; 2],
    meta: Meta,
    /// Mod voilé pas encore dévoilé : 0 aucun, 1 préfixe, 2 suffixe. Seulement le temps d'un tirage :
    /// le dévoilement suit aussitôt.
    voile: u8,
    /// Objet encore sans influence (`PoolPoe1::sans_influence`) : les mods de l'influence demandée ne
    /// sortent pas avant son Exalted Orb (Shaper's, Elder's…).
    pur: bool,
    /// Mods fracturés (compris dans `bons`, `bloques` et `autres`) : jamais retirés ni relancés.
    fx: Fx,
    /// Empreinte gardée (Craicic Croaker) : l'objet Magique qu'elle rendra.
    imp: Option<Empreinte>,
    /// Memory Strands restantes : rang dans `NIVEAUX_BRINS`.
    brins: u8,
    /// Objet corrompu (Vaal Orb) : seules les monnaies Tainted le touchent encore.
    corrompu: bool,
}

/// Objet Magique gardé par une empreinte du Bestiaire.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
struct Empreinte {
    bons: u8,
    bloques: u8,
    autres: [u8; 2],
    pur: bool,
}

/// Mods fracturés d'un objet : voulus, voulus à un mauvais tier, autres par côté.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord, Default)]
struct Fx {
    bons: u8,
    bloques: u8,
    autres: [u8; 2],
}

impl Fx {
    fn nb(&self) -> u8 {
        (self.bons | self.bloques).count_ones() as u8 + self.autres[0] + self.autres[1]
    }
}

impl Etat {
    fn vide(rarete: Rarete) -> Self {
        Etat {
            rarete,
            bons: 0,
            bloques: 0,
            autres: [0, 0],
            meta: Meta::Aucun,
            voile: 0,
            pur: false,
            fx: Fx::default(),
            imp: None,
            brins: 0,
            corrompu: false,
        }
    }
}

/// Memory Strands suivies par le solveur (valeur basse de chaque palier : coupe et consommation un peu
/// prudentes). La moindre Strand compte (2/3 des tiers gardés), d'où le palier 1.
const NIVEAUX_BRINS: [u8; 7] = [0, 1, 10, 25, 50, 75, 100];

fn niveau_brins(n: u8) -> u8 {
    NIVEAUX_BRINS.iter().rposition(|&v| v <= n).unwrap_or(0) as u8
}

/// Rangs de Memory Strands après une monnaie qui en consomme jusqu'à `max`, depuis le rang `b` (Strands
/// réparties uniformément dans le palier, consommation uniforme de 0 à `max`).
fn loi_brins(b: u8, max: u8) -> Vec<(u8, f64)> {
    let b = usize::from(b);
    let bas = NIVEAUX_BRINS[b];
    let haut = NIVEAUX_BRINS.get(b + 1).map_or(bas, |h| h - 1);
    let mut loi = [0.0; NIVEAUX_BRINS.len()];
    let q = 1.0 / f64::from(max + 1) / f64::from(haut - bas + 1);
    for r in bas..=haut {
        for u in 0..=max {
            loi[usize::from(niveau_brins(r.saturating_sub(u)))] += q;
        }
    }
    loi.iter()
        .enumerate()
        .filter(|(_, p)| **p > 0.0)
        .map(|(i, p)| (i as u8, *p))
        .collect()
}

/// Memory Strands consommées au plus par une monnaie (tirage uniforme de 0 à ce nombre, émulateur
/// Craft of Exile `gameConstants.memoryStrands`) ; `None` : la monnaie n'en consomme pas et ne coupe
/// pas les tiers. `mods` : mods explicites avant l'action (Exalted Orbs).
fn conso_brins(genre: Genre, mods: u8) -> Option<u8> {
    const EXALTED: [u8; 6] = [16, 16, 22, 26, 32, 34];
    const FOULBORN_EXALTED: [u8; 6] = [46, 46, 52, 56, 60, 62];
    let i = usize::from(mods).min(5);
    Some(match genre {
        Genre::Transmutation | Genre::Alteration | Genre::Augmentation => 8,
        Genre::FoulbornAugmentation => 32,
        Genre::Regal => 16,
        Genre::FoulbornRegal => 48,
        Genre::Alchemy | Genre::Chaos => 50,
        Genre::Essence(_) | Genre::VeiledChaos => 80,
        Genre::EldritchChaos => 60,
        Genre::Exalted | Genre::EldritchExalted | Genre::ExaltedInfluence => EXALTED[i],
        Genre::FoulbornExalted => FOULBORN_EXALTED[i],
        _ => return None,
    })
}

fn cote(s: Slot) -> usize {
    match s {
        Slot::Prefix => 0,
        Slot::Suffix => 1,
    }
}

/// Ajoute un mod du pool à l'état abstrait (voulu, voulu bloqué ou autre).
fn classer(
    goal: &Goal,
    cotes: &[usize],
    pool: &AffixPool,
    i: AffixIdx,
    e: &mut Etat,
) -> Option<()> {
    let a = pool.affixes.get(i as usize)?;
    let c = cote(a.slot);
    match goal.classify(pool, i) {
        // Zone à deux groupes (changement d'élément Harvest) : un voulu à côté d'un mod qui le bloque
        // n'est qu'un mod de plus, le voulu reste bloqué.
        Class::Wanted(k) if e.bloques >> k & 1 == 1 => e.autres[c] += 1,
        Class::Blocked(k) if e.bons >> k & 1 == 1 => {
            e.bons &= !(1 << k);
            e.bloques |= 1 << k;
            e.autres[c] += 1;
        }
        Class::Wanted(k) if c == cotes[k] => e.bons |= 1 << k,
        Class::Wanted(k) | Class::Blocked(k) => e.bloques |= 1 << k,
        Class::Other => e.autres[c] += 1,
    }
    Some(())
}

/// Poids tirables d'une variante (sans filtre, sans attaque, sans sort).
struct Tirage {
    /// Par voulu, sur son côté : poids accepté et poids d'un mauvais tier.
    bon: Vec<f64>,
    mauvais: Vec<f64>,
    /// Poids « autres » restant en moyenne de chaque côté, selon le nombre d'autres déjà tirés.
    autres: [Vec<f64>; 2],
    /// Groupe « autre » le plus lourd de chaque côté, suivi à part dans un tirage depuis un côté vide
    /// (`Modele::tirer`) : le champ moyen se trompe quand un seul groupe pèse l'essentiel du côté
    /// (Pristine Fossil sur un bouclier : la Vie ×10, 80 % des préfixes).
    dominant: [f64; 2],
    /// Poids « autres » restant en moyenne sans ce groupe, selon le nombre d'autres déjà tirés.
    sans_dominant: [Vec<f64>; 2],
    /// Les autres mods déjà sur l'objet ne viennent pas de ce tirage (Exalted d'une influence sur un
    /// objet sans influence) : ils n'en retirent aucun groupe, le poids « autres » reste entier.
    independant: bool,
}

fn tirage(pool: &AffixPool, goal: &Goal, ilvl: u8, interdit: u64) -> Tirage {
    tirage_requis(pool, goal, ilvl, interdit, 0, &[])
}

/// Même chose, limité aux mods qui portent une des étiquettes `requis` (0 : tous), sans les affixes
/// marqués dans `exclus` (vide : aucun).
fn tirage_requis(
    pool: &AffixPool,
    goal: &Goal,
    ilvl: u8,
    interdit: u64,
    requis: u64,
    exclus: &[bool],
) -> Tirage {
    tirage_general(pool, goal, ilvl, interdit, requis, exclus, None)
}

/// Harvest « Reforge More / Less Likely » : poids des groupes déjà sur l'objet multipliés par `facteur`
/// (×10 ou ×0,1, émulateur de Craft of Exile). `presents` : voulus dont le groupe est sur l'objet
/// (bon ou mauvais tier) ; `autres` : nombre d'autres mods par côté, groupes inconnus, comptés comme
/// des groupes de poids moyen.
fn tirage_probable(
    pool: &AffixPool,
    goal: &Goal,
    ilvl: u8,
    presents: u8,
    autres: [u8; 2],
    facteur: f64,
) -> Tirage {
    tirage_general(
        pool,
        goal,
        ilvl,
        0,
        0,
        &[],
        Some((presents, autres, facteur)),
    )
}

fn tirage_general(
    pool: &AffixPool,
    goal: &Goal,
    ilvl: u8,
    interdit: u64,
    requis: u64,
    exclus: &[bool],
    probable: Option<(u8, [u8; 2], f64)>,
) -> Tirage {
    let n = goal.len();
    let mut bon = vec![0.0; n];
    let mut mauvais = vec![0.0; n];
    let mut autres: [HashMap<GroupId, f64>; 2] = [HashMap::new(), HashMap::new()];
    for (i, a) in pool.affixes.iter().enumerate() {
        if a.weight == 0
            || a.req_ilvl > ilvl
            || a.tags & interdit != 0
            || (requis != 0 && a.tags & requis == 0)
            || exclus.get(i).copied().unwrap_or(false)
        {
            continue;
        }
        let mut w = f64::from(a.weight);
        let classe = goal.classify(pool, i as u16);
        if let (Some((presents, _, f)), Class::Wanted(k) | Class::Blocked(k)) = (probable, classe)
            && presents & (1 << k) != 0
        {
            w *= f;
        }
        match classe {
            Class::Wanted(k) if cote(a.slot) == cote(goal.slots[k]) => bon[k] += w,
            Class::Wanted(k) | Class::Blocked(k) => mauvais[k] += w,
            Class::Other => *autres[cote(a.slot)].entry(a.group).or_default() += w,
        }
    }
    let reste = |w: &[f64]| -> Vec<f64> {
        survie(w, 3)
            .iter()
            .map(|row| row.iter().zip(w).map(|(a, b)| a * b).sum())
            .collect()
    };
    // poids par groupe, du plus lourd au plus léger (ordre stable)
    let poids = |m: &HashMap<GroupId, f64>| -> Vec<f64> {
        let mut v: Vec<(GroupId, f64)> = m.iter().map(|(g, w)| (*g, *w)).collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        v.into_iter().map(|x| x.1).collect()
    };
    let (mut wp, mut ws) = (poids(&autres[0]), poids(&autres[1]));
    // autres mods de l'objet (groupes inconnus) : chacun prend le poids moyen d'un groupe tiré
    // (Σw² / Σw), multiplié par le facteur
    if let Some((_, nb, f)) = probable {
        for (w, k) in [(&mut wp, nb[0]), (&mut ws, nb[1])] {
            let total: f64 = w.iter().sum();
            if total <= 0.0 || k == 0 {
                continue;
            }
            let moyen = w.iter().map(|x| x * x).sum::<f64>() / total;
            for _ in 0..k {
                // le groupe présent remplace un groupe moyen : seul l'écart de poids s'ajoute
                w.push(moyen * (f - 1.0).max(0.0));
                if f < 1.0 {
                    total_moins(w, moyen * (1.0 - f));
                }
            }
            w.sort_by(|a, b| b.total_cmp(a));
            w.retain(|x| *x > 0.0);
        }
    }
    let dominant = [
        wp.first().copied().unwrap_or(0.0),
        ws.first().copied().unwrap_or(0.0),
    ];
    let sans = |w: &[f64]| reste(w.get(1..).unwrap_or(&[]));
    Tirage {
        bon,
        mauvais,
        autres: [reste(&wp), reste(&ws)],
        dominant,
        sans_dominant: [sans(&wp), sans(&ws)],
        independant: false,
    }
}

/// Retire `delta` du poids total en réduisant chaque groupe en proportion de son poids (Reforge Less
/// Likely : les groupes déjà présents, inconnus, pèsent moins).
fn total_moins(w: &mut [f64], delta: f64) {
    let total: f64 = w.iter().sum();
    if total <= 0.0 {
        return;
    }
    let r = ((total - delta) / total).max(0.0);
    for x in w.iter_mut() {
        *x *= r;
    }
}

/// P(groupe j encore absent après k tirages pondérés sans remise), k = 0..=kmax.
fn survie(w: &[f64], kmax: usize) -> Vec<Vec<f64>> {
    // Récurrence sur l'ensemble tiré, limitée à kmax tirages : on garde la probabilité d'être dedans.
    let total: f64 = w.iter().sum();
    let mut dedans = vec![vec![0.0; w.len()]; kmax + 1];
    fn dfs(
        w: &[f64],
        prof: usize,
        kmax: usize,
        pris: &mut Vec<usize>,
        reste: f64,
        p: f64,
        dedans: &mut [Vec<f64>],
    ) {
        for &j in pris.iter() {
            dedans[prof][j] += p;
        }
        if prof == kmax || reste <= 0.0 {
            if prof < kmax {
                for row in dedans.iter_mut().skip(prof + 1) {
                    for &j in pris.iter() {
                        row[j] += p;
                    }
                }
            }
            return;
        }
        for j in 0..w.len() {
            if pris.contains(&j) || w[j] <= 0.0 {
                continue;
            }
            pris.push(j);
            dfs(
                w,
                prof + 1,
                kmax,
                pris,
                reste - w[j],
                p * w[j] / reste,
                dedans,
            );
            pris.pop();
        }
    }
    dfs(w, 0, kmax, &mut Vec::new(), total, 1.0, &mut dedans);
    dedans
        .into_iter()
        .map(|r| r.into_iter().map(|x| 1.0 - x).collect())
        .collect()
}

/// Coût d'un craft d'établi : (monnaie, quantité).
type CoutEtabli = Vec<(String, u32)>;
/// Coût par action, pour évaluer une politique.
type CoutAction<'a> = &'a dyn Fn(&Action) -> f64;
type FonctionCout = Box<dyn Fn(&Action) -> f64>;
/// Valeurs des états et des nœuds pour un coût.
type Valeurs = (Vec<f64>, Vec<f64>);

/// Où mène une action.
#[derive(Clone, Debug)]
enum Issue {
    Succes,
    Noeud(usize),
    Etats(Vec<(usize, f64)>),
}

/// Nature d'une action (le côté verrouillé se lit sur l'état).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Genre {
    Transmutation,
    Alteration,
    Augmentation,
    Regal,
    Alchemy,
    Chaos,
    Exalted,
    Annulment,
    Scouring,
    Essence(usize),
    /// Fossiles dans un Chaotic Resonator (index dans `Modele::fossiles`).
    Fossiles(usize),
    /// Monnaies Eldritch : elles ne touchent que le côté dominant (`Modele::eldritch`).
    EldritchChaos,
    EldritchExalted,
    EldritchAnnulment,
    /// Monnaies voilées : un mod voilé, dévoilé aussitôt (le meilleur des trois choix).
    VeiledChaos,
    VeiledExalted,
    /// Harvest : reforge avec un mod d'une étiquette, ou Augment (index dans `Modele::recoltes`).
    Recolte(usize),
    /// Harvest Reforge More (vrai) / Less Likely.
    Probable(bool),
    Augment(usize),
    /// Monnaies Foulborn (tirage sans la moitié basse des tiers).
    FoulbornAugmentation,
    FoulbornRegal,
    FoulbornExalted,
    /// Exalted Orb de l'influence demandée, sur un objet encore sans influence.
    ExaltedInfluence,
    /// Fracturing Orb : un mod au hasard devient fracturé.
    Fracturing,
    /// Bestiaire : un suffixe ajouté puis un préfixe retiré (Farric Lynx Alpha), ou l'inverse (Farric
    /// Wolf Alpha) ; index du côté ajouté.
    Bascule(usize),
    /// Bestiaire : « Add a Mod to a … Item » (comme un Exalted Orb sur l'objet influencé).
    BeteInfluence(usize),
    /// Bestiaire : empreinte de l'objet Magique (Craicic Croaker), puis son retour.
    Empreinte,
    RestaurerEmpreinte,
    /// Objet abandonné après une fracture ou une corruption : on repart d'une base neuve (prix de la
    /// base non compté).
    NouvelleBase,
    /// Vaal Orb sur un Rare d'équipement : aucun affixe ne change (issues de Craft of Exile : rien,
    /// implicite corrompu, châsses), l'objet est corrompu.
    Vaal,
    /// Tainted Chaos Orb (objet corrompu) : une fois sur deux tous les mods partent, sinon Chaos.
    TaintedChaos,
    /// Tainted Exalted Orb (objet corrompu) : une fois sur deux un mod ajouté, sinon un retiré.
    TaintedExalted,
    Meta(Meta),
    RetirerMeta,
    Finition,
}

#[derive(Clone, Debug)]
struct Action {
    genre: Genre,
    libelle: usize,
    cout: f64,
    /// (index de monnaie, quantité).
    conso: Vec<(usize, f64)>,
    issue: Issue,
}

/// Une loi d'objets commune à plusieurs actions de relance.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Cle {
    Magique,
    Rare,
    Essence(usize),
    Fossiles(usize),
    /// Chaos avec un côté verrouillé : (côté gardé, voulus gardés, mauvais tiers gardés, autres gardés).
    Verrou(usize, u8, u8, u8),
    /// Eldritch Chaos : (côté relancé, metamod gardé, voulus, mauvais tiers et autres gardés de
    /// l'autre côté).
    Eldritch(usize, Meta, u8, u8, u8),
    /// Veiled Chaos : objet refait avec un mod voilé.
    Voile,
    /// Harvest : objet refait avec un mod de l'étiquette (index dans `Modele::recoltes`).
    Recolte(usize),
    /// Harvest Reforge More (vrai) / Less Likely : objet refait, groupes présents ×10 / ×0,1 ;
    /// index du tirage dans `Modele::tirages`.
    Probable(usize),
}

/// Un craft Harvest proposé (étiquette portée par au moins un voulu).
struct Recolte {
    libelle: String,
    lifeforce: &'static str,
    quantite: f64,
    /// Poids des mods de l'étiquette dans `Modele::tirages`.
    variante: usize,
    /// Augment (ajout puis retrait) plutôt que reforge.
    augment: bool,
    #[cfg_attr(not(test), allow(dead_code))]
    requis: u64,
    /// Reforge Influence : le mod garanti est un mod d'influence (pas une étiquette).
    #[cfg_attr(not(test), allow(dead_code))]
    influence: bool,
}

/// Mods voilés d'un groupe d'exclusion, d'un côté, pour le dévoilement.
struct GroupeVoile {
    poids: f64,
    /// Voulus de ce côté obtenus en le choisissant : (voulu, poids des bons tiers).
    voulus: Vec<(usize, f64)>,
    /// Voulus dont la présence sur l'objet écarte ce groupe (même groupe).
    exclu: u8,
}

/// Issues d'un dévoilement : (probabilité, voulu choisi ; `None` : un autre mod).
type Devoilement = Vec<(f64, Option<usize>)>;

/// Une combinaison de fossiles pour le solveur.
struct FossileSolveur {
    libelle: String,
    /// Fossiles puis résonateur.
    monnaies: Vec<String>,
    /// Index de ses poids dans `Modele::tirages`.
    variante: usize,
    /// Objet Rare avant le tirage : mods fracturés et mod forcé (Hollow Fossil).
    depart: Etat,
    #[cfg_attr(not(test), allow(dead_code))]
    force: Option<AffixIdx>,
    #[cfg_attr(not(test), allow(dead_code))]
    pool: AffixPool,
}

struct Modele<'a> {
    goal: &'a Goal,
    complet: u8,
    /// Voulus à finir fracturés (`Nature::Fracture`).
    fractures_exiges: u8,
    /// Voulus « interdits » (changement d'élément Harvest : le groupe de l'élément d'arrivée) : aucun
    /// tier accepté, l'objet fini ne doit pas en porter.
    interdits: u8,
    cotes: Vec<usize>,
    cap_magique: [u8; 2],
    cap_rare: [u8; 2],
    /// Loi du nombre de mods d'un Rare refait (4 à 6, joyau 3 ou 4).
    mods_rare: &'static [(u8, f64)],
    /// Flacon ou teinture : jamais Rare.
    magique_seulement: bool,
    /// Poids tirables : sans filtre, sans attaque, sans sort, puis un par combinaison de fossiles.
    tirages: Vec<Tirage>,
    /// Combinaisons de fossiles proposées (la meilleure par taille de résonateur).
    fossiles: Vec<FossileSolveur>,
    prix: &'a BTreeMap<String, f64>,
    /// Essences utiles : (nom, voulu garanti, sur un Rare, mod garanti).
    #[cfg_attr(not(test), allow(dead_code))]
    essences: Vec<(String, usize, bool, u16)>,
    /// Metamods disponibles : (meta, texte, coût).
    metamods: Vec<(Meta, String, CoutEtabli)>,
    /// Craft final le moins cher par voulu : (texte, coût).
    finitions: Vec<Option<(String, CoutEtabli)>>,
    /// Metamod « Can have up to 3 Crafted Modifiers » de l'établi : (texte, coût).
    multimod: Option<(String, CoutEtabli)>,
    /// Mods fracturés de l'objet de départ : jamais retirés ni relancés (rareté sans objet).
    fixe: Etat,
    /// Côté touché par les monnaies Eldritch (0 préfixes : Exarch dominant ; 1 suffixes : Eater).
    eldritch: Option<usize>,
    /// Mods voilés par côté, groupés comme au dévoilement.
    voiles: [Vec<GroupeVoile>; 2],
    /// Voulus qu'un dévoilement peut donner : sans eux, pas de monnaies voilées.
    voulus_voiles: u8,
    /// Crafts Harvest proposés.
    recoltes: Vec<Recolte>,
    /// Harvest Reforge More / Less Likely : pool et niveau d'objet pour les tirages faits à la demande,
    /// et ces tirages par (plus probable, voulus présents, autres par côté).
    probable: Option<(AffixPool, u8)>,
    tirages_probables: HashMap<(bool, u8, [u8; 2]), usize>,
    /// Dévoilements déjà calculés : (côté, voulus présents).
    cache_voiles: RefCell<HashMap<(usize, u8), Devoilement>>,
    /// Premier des trois tirages Foulborn (sans filtre, sans attaque, sans sort).
    foulborn: usize,
    /// Objet parti sans influence : libellé de l'Exalted Orb de l'influence demandée et premier des
    /// trois tirages limités aux mods de cette influence.
    influence_seule: Option<(String, usize)>,
    /// Tirage à utiliser sur un objet encore sans influence, par tirage (mods de l'influence retirés).
    pur_de: Vec<usize>,
    /// Pureté de l'état dont on calcule les actions : lue par `base` et par les nœuds de relance.
    pur_courant: bool,
    /// Mods fracturés de l'état dont on calcule les actions (Fracturing Orb en cours de craft).
    fx_courant: Fx,
    /// Empreinte de l'état dont on calcule les actions (gardée par les relances).
    imp_courant: Option<Empreinte>,
    /// Memory Strands de l'état dont on calcule les actions (rang), et si le tirage en cours les
    /// applique (monnaies de `conso_brins` seulement).
    brins_courant: u8,
    coupe: std::cell::Cell<bool>,
    /// Par rang de Memory Strands, tirage à utiliser à la place de chaque tirage (tiers bas coupés).
    brins_de: Vec<Vec<usize>>,
    /// Nœuds de relance avec la consommation de Memory Strands : (nœud, consommation max) -> nœud.
    noeuds_brins: HashMap<(usize, u8), usize>,
    /// Loi d'un Chaos devenue celle d'un Tainted Chaos (nœud d'origine → nœud corrompu).
    noeuds_teintes: HashMap<usize, usize>,
    /// Bêtes « Add a Mod to a … Item » des influences de l'objet : (libellé, bête).
    betes_influence: Vec<(String, &'static str)>,

    etats: Vec<Etat>,
    index: HashMap<Etat, usize>,
    noeuds: Vec<Vec<(usize, f64)>>,
    index_noeuds: HashMap<(Cle, bool, Fx, Option<Empreinte>, u8), usize>,
    libelles: Vec<String>,
    index_libelles: HashMap<String, usize>,
    monnaies: Vec<String>,
    index_monnaies: HashMap<String, usize>,
    sans_prix: Vec<String>,
    /// Stock du joueur (mode « Je n'ai que… »), repris du pool.
    stock: Option<BTreeMap<String, u32>>,
}

impl<'a> Modele<'a> {
    fn n(&self, e: &Etat, c: usize) -> u8 {
        let voulus = (0..self.goal.len())
            .filter(|&k| self.cotes[k] == c && (e.bons | e.bloques) & (1 << k) != 0)
            .count() as u8;
        voulus
            + e.autres[c]
            + u8::from(e.meta.cote() == Some(c))
            + u8::from(usize::from(e.voile) == c + 1)
    }

    fn cap(&self, r: Rarete) -> [u8; 2] {
        match r {
            Rarete::Magique => self.cap_magique,
            _ => self.cap_rare,
        }
    }

    /// Objet ne portant que ses mods fracturés, à la rareté donnée (pureté de l'état en cours).
    fn base(&self, r: Rarete) -> Etat {
        let fx = self.fx_courant;
        let mut e = Etat::vide(r);
        e.bons = fx.bons;
        e.bloques = fx.bloques;
        e.autres = fx.autres;
        e.fx = fx;
        e.pur = self.pur_courant;
        e.imp = self.imp_courant;
        e.brins = self.brins_courant;
        e
    }

    /// Tirage à utiliser pour cet état : sur un objet encore sans influence, sa version sans les mods
    /// de l'influence.
    fn var(&self, e: &Etat, variante: usize) -> usize {
        let v = if e.pur {
            self.pur_de.get(variante).copied().unwrap_or(variante)
        } else {
            variante
        };
        if e.brins > 0 && self.coupe.get() {
            self.brins_de
                .get(usize::from(e.brins))
                .and_then(|t| t.get(v))
                .copied()
                .unwrap_or(v)
        } else {
            v
        }
    }

    /// Issue d'une monnaie qui consomme jusqu'à `max` Memory Strands : chaque objet obtenu, avec ses
    /// Strands restantes (tirage uniforme de 0 à `max` depuis la valeur basse du rang).
    fn consommer(&mut self, issue: Issue, max: u8, a_visiter: &mut Vec<usize>) -> Issue {
        let etaler = |m: &mut Self, l: &[(usize, f64)], a_visiter: &mut Vec<usize>| {
            let mut fusion: BTreeMap<usize, f64> = BTreeMap::new();
            for &(i, p) in l {
                let s = m.etats[i];
                if s.brins == 0 {
                    *fusion.entry(i).or_default() += p;
                    continue;
                }
                for (b, q) in loi_brins(s.brins, max) {
                    let mut t = s;
                    t.brins = b;
                    let j = m.etat(t, a_visiter);
                    *fusion.entry(j).or_default() += p * q;
                }
            }
            fusion.into_iter().collect::<Vec<_>>()
        };
        match issue {
            Issue::Noeud(h) => {
                if let Some(&h2) = self.noeuds_brins.get(&(h, max)) {
                    return Issue::Noeud(h2);
                }
                let l = self.noeuds[h].clone();
                let l2 = etaler(self, &l, a_visiter);
                self.noeuds.push(l2);
                let h2 = self.noeuds.len() - 1;
                self.noeuds_brins.insert((h, max), h2);
                Issue::Noeud(h2)
            }
            Issue::Etats(l) => Issue::Etats(etaler(self, &l, a_visiter)),
            autre => autre,
        }
    }

    /// Nombre de mods fracturés.
    fn nb_fixes(&self) -> u8 {
        self.fx_courant.nb()
    }

    /// Rareté après un Scouring : Normal sans mod, Magique avec un mod gardé, Rare au-delà.
    fn decape(&self, mut s: Etat) -> Etat {
        s.meta = Meta::Aucun;
        s.rarete = match self.n(&s, 0) + self.n(&s, 1) {
            0 => Rarete::Normal,
            1 => Rarete::Magique,
            _ => Rarete::Rare,
        };
        s
    }

    /// Issues d'un mod ajouté : (poids, état). Vide si rien ne peut être ajouté.
    fn un_mod(&self, e: &Etat, variante: usize) -> Vec<(f64, Etat)> {
        self.un_mod_cote(e, variante, None)
    }

    /// Même chose, limité à un côté (`seul`, monnaies Eldritch).
    fn un_mod_cote(&self, e: &Etat, variante: usize, seul: Option<usize>) -> Vec<(f64, Etat)> {
        let t = &self.tirages[self.var(e, variante)];
        let cap = self.cap(e.rarete);
        let permis = |c: usize| seul.is_none_or(|s| s == c);
        let ouvert = [
            self.n(e, 0) < cap[0] && permis(0),
            self.n(e, 1) < cap[1] && permis(1),
        ];
        let mut issues = Vec::new();
        for k in 0..self.goal.len() {
            if (e.bons | e.bloques) & (1 << k) != 0 || !ouvert[self.cotes[k]] {
                continue;
            }
            if t.bon[k] > 0.0 {
                let mut s = *e;
                s.bons |= 1 << k;
                issues.push((t.bon[k], s));
            }
            if t.mauvais[k] > 0.0 {
                let mut s = *e;
                s.bloques |= 1 << k;
                issues.push((t.mauvais[k], s));
            }
        }
        for (c, _) in ouvert.iter().enumerate().filter(|(_, o)| **o) {
            let k = if t.independant { 0 } else { e.autres[c] };
            let w = t.autres[c].get(k as usize).copied().unwrap_or(0.0).max(0.0);
            if w > 0.0 {
                let mut s = *e;
                s.autres[c] += 1;
                issues.push((w, s));
            }
        }
        issues
    }

    /// Loi des objets après `n` mods ajoutés l'un après l'autre (arrêt si plus rien ne peut entrer).
    /// `seul` : tirage limité à un côté (Eldritch Chaos).
    fn tirer(
        &self,
        e: Etat,
        n: u8,
        variante: usize,
        seul: Option<usize>,
        p: f64,
        sortie: &mut HashMap<Etat, f64>,
    ) {
        // Un côté sans autre mod au départ suit à part son groupe « autre » le plus lourd.
        let suivi = (e.autres[0] == 0) as u8 | ((e.autres[1] == 0) as u8) << 1;
        self.tirer_suivi(e, n, variante, seul, p, suivi, 0, sortie);
    }

    /// `suivi` : côtés (bit par côté) dont le groupe « autre » dominant est suivi à part ; `pris` :
    /// côtés où il est déjà sur l'objet (compté dans `autres`).
    #[allow(clippy::too_many_arguments)]
    fn tirer_suivi(
        &self,
        e: Etat,
        n: u8,
        variante: usize,
        seul: Option<usize>,
        p: f64,
        suivi: u8,
        pris: u8,
        sortie: &mut HashMap<Etat, f64>,
    ) {
        if n == 0 {
            *sortie.entry(e).or_default() += p;
            return;
        }
        let mut issues: Vec<(f64, Etat, u8)> = Vec::new();
        for (w, s) in self.un_mod_cote(&e, variante, seul) {
            // un mod « autre » d'un côté suivi : remplacé ci-dessous par le dominant et le reste
            let c = (0..2).find(|&c| s.autres[c] > e.autres[c]);
            match c {
                Some(c) if suivi >> c & 1 == 1 => {}
                _ => issues.push((w, s, pris)),
            }
        }
        let t = &self.tirages[self.var(&e, variante)];
        let cap = self.cap(e.rarete);
        for (c, &cap_c) in cap.iter().enumerate() {
            if suivi >> c & 1 == 0 || self.n(&e, c) >= cap_c || seul.is_some_and(|x| x != c) {
                continue;
            }
            let mut s = e;
            s.autres[c] += 1;
            let deja = pris >> c & 1;
            if deja == 0 && t.dominant[c] > 0.0 {
                issues.push((t.dominant[c], s, pris | 1 << c));
            }
            let k = (e.autres[c] - deja) as usize;
            let w = t.sans_dominant[c].get(k).copied().unwrap_or(0.0).max(0.0);
            if w > 0.0 {
                issues.push((w, s, pris));
            }
        }
        let total: f64 = issues.iter().map(|x| x.0).sum();
        if total <= 0.0 {
            *sortie.entry(e).or_default() += p;
            return;
        }
        for (w, s, pr) in issues {
            self.tirer_suivi(s, n - 1, variante, seul, p * w / total, suivi, pr, sortie);
        }
    }

    /// Dévoilement du mod voilé de `e` : trois mods voilés proposés de son côté (tirés au poids, sans
    /// remise, un par groupe, hors groupes déjà sur l'objet) ; on prend un voulu s'il y en a un (le
    /// premier de la liste demandée), sinon un autre mod.
    fn devoiler(&self, e: Etat) -> Vec<(f64, Etat)> {
        if e.voile == 0 {
            return vec![(1.0, e)];
        }
        let c = usize::from(e.voile) - 1;
        let mut s = e;
        s.voile = 0;
        let presents = e.bons | e.bloques;
        let issues = self
            .cache_voiles
            .borrow_mut()
            .entry((c, presents))
            .or_insert_with(|| self.choix_devoilement(c, presents))
            .clone();
        issues
            .into_iter()
            .map(|(p, k)| {
                let mut t = s;
                match k {
                    Some(k) => t.bons |= 1 << k,
                    None => t.autres[c] += 1,
                }
                (p, t)
            })
            .collect()
    }

    fn choix_devoilement(&self, c: usize, presents: u8) -> Devoilement {
        let groupes: Vec<&GroupeVoile> = self.voiles[c]
            .iter()
            .filter(|g| g.exclu & presents == 0 && g.poids > 0.0)
            .collect();
        let mut sortie: BTreeMap<Option<usize>, f64> = BTreeMap::new();
        if groupes.is_empty() {
            return vec![(1.0, None)];
        }
        let total: f64 = groupes.iter().map(|g| g.poids).sum();
        fn dfs(
            groupes: &[&GroupeVoile],
            pris: &mut Vec<usize>,
            reste: f64,
            p: f64,
            sortie: &mut BTreeMap<Option<usize>, f64>,
        ) {
            if pris.len() == CHOIX_DEVOILEMENT || reste <= 1e-9 {
                // Choix du joueur : le premier voulu proposé à un bon tier.
                let mut offerts: Vec<(usize, f64)> = pris
                    .iter()
                    .flat_map(|&j| {
                        let g = groupes[j];
                        g.voulus.iter().map(move |&(k, w)| (k, w / g.poids))
                    })
                    .collect();
                offerts.sort_by_key(|x| x.0);
                let mut sans = p;
                for (k, q) in offerts {
                    *sortie.entry(Some(k)).or_default() += sans * q;
                    sans *= 1.0 - q;
                }
                *sortie.entry(None).or_default() += sans;
                return;
            }
            for j in 0..groupes.len() {
                if pris.contains(&j) {
                    continue;
                }
                let w = groupes[j].poids;
                pris.push(j);
                dfs(groupes, pris, reste - w, p * w / reste, sortie);
                pris.pop();
            }
        }
        dfs(&groupes, &mut Vec::new(), total, 1.0, &mut sortie);
        sortie
            .into_iter()
            .filter(|x| x.1 > 0.0)
            .map(|(k, p)| (p, k))
            .collect()
    }

    fn loi(&self, cle: &Cle) -> HashMap<Etat, f64> {
        let mut sortie = HashMap::new();
        // Memory Strands : seules les monnaies de `conso_brins` coupent les tiers bas
        let avant = self.coupe.get();
        self.coupe.set(!matches!(
            cle,
            Cle::Fossiles(_) | Cle::Recolte(_) | Cle::Probable(_)
        ));
        self.loi_brute(cle, &mut sortie);
        self.coupe.set(avant);
        sortie
    }

    fn loi_brute(&self, cle: &Cle, sortie: &mut HashMap<Etat, f64>) {
        match *cle {
            // Les mods fracturés restent : on tire le nombre de mods total moins ceux gardés.
            Cle::Magique => {
                let vide = self.base(Rarete::Magique);
                let f = self.nb_fixes();
                self.tirer(
                    vide,
                    1u8.saturating_sub(f),
                    0,
                    None,
                    1.0 - DEUX_MODS_MAGIQUE,
                    &mut *sortie,
                );
                self.tirer(
                    vide,
                    2u8.saturating_sub(f),
                    0,
                    None,
                    DEUX_MODS_MAGIQUE,
                    &mut *sortie,
                );
            }
            Cle::Rare => {
                let f = self.nb_fixes();
                for &(n, p) in self.mods_rare {
                    self.tirer(
                        self.base(Rarete::Rare),
                        n.saturating_sub(f),
                        0,
                        None,
                        p,
                        &mut *sortie,
                    );
                }
            }
            Cle::Essence(i) => {
                let k = self.essences[i].1;
                let mut e = self.base(Rarete::Rare);
                e.bons |= 1 << k;
                let f = self.nb_fixes();
                for &(n, p) in self.mods_rare {
                    self.tirer(e, n.saturating_sub(1 + f), 0, None, p, &mut *sortie);
                }
            }
            Cle::Fossiles(j) => {
                let f = &self.fossiles[j];
                let e = self
                    .depart_fossiles(j)
                    .unwrap_or_else(|| self.base(Rarete::Rare));
                let gardes = self.n(&e, 0) + self.n(&e, 1);
                for &(n, p) in self.mods_rare {
                    self.tirer(
                        e,
                        n.saturating_sub(gardes),
                        f.variante,
                        None,
                        p,
                        &mut *sortie,
                    );
                }
            }
            Cle::Verrou(c, bons, bloques, autres) => {
                let mut e = self.base(Rarete::Rare);
                e.bons |= bons;
                e.bloques |= bloques;
                e.autres[c] = e.autres[c].max(autres);
                let gardes = self.n(&e, 0) + self.n(&e, 1);
                for &(n, p) in self.mods_rare {
                    self.tirer(e, n.saturating_sub(gardes), 0, None, p, &mut *sortie);
                }
            }
            // Seul le côté `c` est refait ; l'autre côté, le metamod et les mods fracturés restent.
            Cle::Eldritch(c, meta, bons, bloques, autres) => {
                let o = 1 - c;
                let mut e = self.base(Rarete::Rare);
                e.meta = meta;
                e.bons |= bons;
                e.bloques |= bloques;
                e.autres[o] = e.autres[o].max(autres);
                let gardes = self.n(&e, 0) + self.n(&e, 1);
                for &(n, p) in self.mods_rare {
                    self.tirer(
                        e,
                        n.saturating_sub(gardes),
                        meta.variante(),
                        Some(c),
                        p,
                        &mut *sortie,
                    );
                }
            }
            // Reforge Harvest : un mod de l'étiquette d'abord, puis les autres mods.
            Cle::Probable(v) => {
                let f = self.nb_fixes();
                for &(n, p) in self.mods_rare {
                    self.tirer(
                        self.base(Rarete::Rare),
                        n.saturating_sub(f),
                        v,
                        None,
                        p,
                        &mut *sortie,
                    );
                }
            }
            Cle::Recolte(j) => {
                let r = &self.recoltes[j];
                let mut premier = HashMap::new();
                self.tirer(
                    self.base(Rarete::Rare),
                    1,
                    r.variante,
                    None,
                    1.0,
                    &mut premier,
                );
                let gardes = self.nb_fixes() + 1;
                for (e, p) in premier {
                    for &(n, q) in self.mods_rare {
                        self.tirer(e, n.saturating_sub(gardes), 0, None, p * q, &mut *sortie);
                    }
                }
            }
            // Objet refait : le mod voilé d'un côté ouvert (au hasard), puis les autres mods.
            Cle::Voile => {
                let e0 = self.base(Rarete::Rare);
                let ouverts: Vec<usize> = (0..2)
                    .filter(|&c| self.n(&e0, c) < self.cap_rare[c])
                    .collect();
                if ouverts.is_empty() {
                    sortie.insert(e0, 1.0);
                    return;
                }
                let gardes = self.nb_fixes() + 1;
                let pc = 1.0 / ouverts.len() as f64;
                let mut avant = HashMap::new();
                for &c in &ouverts {
                    let mut e = e0;
                    e.voile = c as u8 + 1;
                    for &(n, p) in self.mods_rare {
                        self.tirer(e, n.saturating_sub(gardes), 0, None, p * pc, &mut avant);
                    }
                }
                for (s, p) in avant {
                    for (q, t) in self.devoiler(s) {
                        *sortie.entry(t).or_default() += p * q;
                    }
                }
            }
        }
    }

    fn libelle(&mut self, l: &str) -> usize {
        if let Some(&i) = self.index_libelles.get(l) {
            return i;
        }
        self.libelles.push(l.to_string());
        self.index_libelles
            .insert(l.to_string(), self.libelles.len() - 1);
        self.libelles.len() - 1
    }

    /// Coût et consommation d'une liste de monnaies ; `None` si une monnaie n'a pas de prix.
    fn payer(&mut self, monnaies: &[(&str, f64)]) -> Option<(f64, Vec<(usize, f64)>)> {
        let mut cout = 0.0;
        let mut conso = Vec::new();
        for &(nom, q) in monnaies {
            let Some(&p) = self.prix.get(nom) else {
                if !self.sans_prix.iter().any(|x| x == nom) {
                    self.sans_prix.push(nom.to_string());
                }
                return None;
            };
            cout += p * q;
            let i = match self.index_monnaies.get(nom) {
                Some(&i) => i,
                None => {
                    self.monnaies.push(nom.to_string());
                    self.index_monnaies
                        .insert(nom.to_string(), self.monnaies.len() - 1);
                    self.monnaies.len() - 1
                }
            };
            conso.push((i, q));
        }
        Some((cout, conso))
    }

    fn etat(&mut self, e: Etat, a_visiter: &mut Vec<usize>) -> usize {
        if let Some(&i) = self.index.get(&e) {
            return i;
        }
        self.etats.push(e);
        let i = self.etats.len() - 1;
        self.index.insert(e, i);
        a_visiter.push(i);
        i
    }

    fn noeud(&mut self, cle: Cle, a_visiter: &mut Vec<usize>) -> usize {
        let cle_pure = (
            cle.clone(),
            self.pur_courant,
            self.fx_courant,
            self.imp_courant,
            self.brins_courant,
        );
        if let Some(&h) = self.index_noeuds.get(&cle_pure) {
            return h;
        }
        let mut loi: Vec<(Etat, f64)> = self.loi(&cle).into_iter().collect();
        loi.sort_by_key(|a| a.0);
        let loi = loi
            .into_iter()
            .map(|(e, p)| (self.etat(e, a_visiter), p))
            .collect();
        self.noeuds.push(loi);
        self.index_noeuds.insert(cle_pure, self.noeuds.len() - 1);
        self.noeuds.len() - 1
    }

    /// État abstrait d'un objet en possession ; `None` s'il dépasse ce que la rareté permet.
    fn etat_objet(&self, pool: &AffixPool, o: &ObjetSolveur) -> Option<Etat> {
        let rarete = match o.rarete {
            Rarity::Normal => Rarete::Normal,
            Rarity::Magic => Rarete::Magique,
            Rarity::Rare => Rarete::Rare,
        };
        let mut e = Etat::vide(rarete);
        if let Some(t) = &o.metamod {
            e.meta = self.metamods.iter().find(|(_, texte, _)| texte == t)?.0;
        }
        e.autres = o.inconnus;
        e.corrompu = o.corrompu;
        for &i in &o.mods {
            classer(self.goal, &self.cotes, pool, i, &mut e)?;
        }
        e.fx = self.fixe.fx;
        let cap = match rarete {
            Rarete::Normal => [0, 0],
            Rarete::Magique => self.cap_magique,
            Rarete::Rare => self.cap_rare,
        };
        // Verrou partiel sur un côté qui a plus de N mods : quels mods restent est tiré au hasard,
        // hors du modèle (voir `Meta::partiel`).
        if let (Some(max), Some(v)) = (e.meta.partiel(), e.meta.verrou())
            && self.n(&e, v) > max
        {
            return None;
        }
        (0..2).all(|c| self.n(&e, c) <= cap[c]).then_some(e)
    }

    fn reussi(&self, e: &Etat) -> bool {
        e.bons == self.complet
            && e.bloques & self.interdits == 0
            && e.fx.bons & self.fractures_exiges == self.fractures_exiges
    }

    /// Tirage de Harvest Reforge More / Less Likely depuis l'objet `e` (fait une fois, à la demande).
    fn tirage_probable(&mut self, plus: bool, e: &Etat) -> usize {
        let presents = e.bons | e.bloques;
        let cle = (plus, presents, e.autres);
        if let Some(&v) = self.tirages_probables.get(&cle) {
            return v;
        }
        let (pool, ilvl) = self.probable.as_ref().expect("Reforge More / Less Likely");
        let f = if plus { PROBABLE_PLUS } else { PROBABLE_MOINS };
        let t = tirage_probable(pool, self.goal, *ilvl, presents, e.autres, f);
        self.tirages.push(t);
        let v = self.tirages.len() - 1;
        self.tirages_probables.insert(cle, v);
        v
    }

    /// Actions possibles dans un état (vide si l'objectif est atteint).
    fn actions(&mut self, i: usize, a_visiter: &mut Vec<usize>) -> Vec<Action> {
        let e = self.etats[i];
        self.pur_courant = e.pur;
        self.fx_courant = e.fx;
        self.imp_courant = e.imp;
        self.brins_courant = e.brins;
        self.coupe.set(true);
        let mut out = Vec::new();
        if self.reussi(&e) {
            return out;
        }
        // actions de fossiles, ajoutées à la fin (`ajouter` tient `out`)
        let mut en_plus: Vec<Action> = Vec::new();
        let mut ajouter =
            |m: &mut Self, genre: Genre, libelle: &str, monnaies: &[(&str, f64)], issue: Issue| {
                if let Some((cout, conso)) = m.payer(monnaies) {
                    let libelle = m.libelle(libelle);
                    out.push(Action {
                        genre,
                        libelle,
                        cout,
                        conso,
                        issue,
                    });
                }
            };
        let vers = |m: &mut Self, loi: Vec<(f64, Etat)>, a_visiter: &mut Vec<usize>| -> Issue {
            let total: f64 = loi.iter().map(|x| x.0).sum();
            let mut fusion: BTreeMap<Etat, f64> = BTreeMap::new();
            for (w, s) in loi {
                *fusion.entry(s).or_default() += w / total;
            }
            Issue::Etats(
                fusion
                    .into_iter()
                    .map(|(s, p)| (m.etat(s, a_visiter), p))
                    .collect(),
            )
        };

        if e.corrompu {
            self.actions_corrompu(&e, &mut out, a_visiter);
            return out;
        }
        match e.rarete {
            Rarete::Normal => {
                let h = self.noeud(Cle::Magique, a_visiter);
                ajouter(
                    self,
                    Genre::Transmutation,
                    TRANSMUTATION,
                    &[(TRANSMUTATION, 1.0)],
                    Issue::Noeud(h),
                );
                let h = self.noeud(Cle::Rare, a_visiter);
                ajouter(
                    self,
                    Genre::Alchemy,
                    ALCHEMY,
                    &[(ALCHEMY, 1.0)],
                    Issue::Noeud(h),
                );
                for j in 0..self.essences.len() {
                    if (e.fx.bons | e.fx.bloques) & (1 << self.essences[j].1) != 0 {
                        continue;
                    }
                    let nom = self.essences[j].0.clone();
                    let h = self.noeud(Cle::Essence(j), a_visiter);
                    ajouter(
                        self,
                        Genre::Essence(j),
                        &nom,
                        &[(nom.as_str(), 1.0)],
                        Issue::Noeud(h),
                    );
                }
                self.ajouter_fossiles(&mut en_plus, a_visiter);
            }
            Rarete::Magique => {
                let h = self.noeud(Cle::Magique, a_visiter);
                ajouter(
                    self,
                    Genre::Alteration,
                    ALTERATION,
                    &[(ALTERATION, 1.0)],
                    Issue::Noeud(h),
                );
                let un = self.un_mod(&e, 0);
                if !un.is_empty() {
                    let issue = vers(self, un, a_visiter);
                    ajouter(
                        self,
                        Genre::Augmentation,
                        AUGMENTATION,
                        &[(AUGMENTATION, 1.0)],
                        issue,
                    );
                }
                let un = self.un_mod(&e, self.foulborn);
                if !un.is_empty() {
                    let issue = vers(self, un, a_visiter);
                    ajouter(
                        self,
                        Genre::FoulbornAugmentation,
                        FOULBORN_AUGMENTATION,
                        &[(FOULBORN_AUGMENTATION, 1.0)],
                        issue,
                    );
                }
                let mut r = e;
                r.rarete = Rarete::Rare;
                let un = self.un_mod(&r, 0);
                if !un.is_empty() {
                    let issue = vers(self, un, a_visiter);
                    ajouter(self, Genre::Regal, REGAL, &[(REGAL, 1.0)], issue);
                }
                let un = self.un_mod(&r, self.foulborn);
                if !un.is_empty() {
                    let issue = vers(self, un, a_visiter);
                    ajouter(
                        self,
                        Genre::FoulbornRegal,
                        FOULBORN_REGAL,
                        &[(FOULBORN_REGAL, 1.0)],
                        issue,
                    );
                }
                // Empreinte (Craicic Croaker) : objet Magique sans mod fracturé, avec au moins un voulu.
                if e.imp.is_none() && e.fx == Fx::default() && e.bons != 0 {
                    let mut s = e;
                    s.imp = Some(Empreinte {
                        bons: e.bons,
                        bloques: e.bloques,
                        autres: e.autres,
                        pur: e.pur,
                    });
                    let is = self.etat(s, a_visiter);
                    ajouter(
                        self,
                        Genre::Empreinte,
                        EMPREINTE,
                        &[(CRAICIC_CROAKER, 1.0)],
                        Issue::Etats(vec![(is, 1.0)]),
                    );
                }
                let s = self.decape(self.base(Rarete::Normal));
                if s != e {
                    let i0 = self.etat(s, a_visiter);
                    ajouter(
                        self,
                        Genre::Scouring,
                        SCOURING,
                        &[(SCOURING, 1.0)],
                        Issue::Etats(vec![(i0, 1.0)]),
                    );
                }
                let issue = self.annuler(&e, a_visiter);
                if let Issue::Etats(v) = &issue
                    && !v.is_empty()
                {
                    ajouter(
                        self,
                        Genre::Annulment,
                        ANNULMENT,
                        &[(ANNULMENT, 1.0)],
                        issue,
                    );
                }
            }
            Rarete::Rare => {
                // Avec un verrou partiel : rien qui ajoute un mod (voir `Meta::partiel`).
                let partiel = e.meta.partiel().is_some();
                // Ajout.
                let un = if partiel {
                    Vec::new()
                } else {
                    self.un_mod(&e, e.meta.variante())
                };
                if !un.is_empty() {
                    let issue = vers(self, un, a_visiter);
                    ajouter(self, Genre::Exalted, EXALTED, &[(EXALTED, 1.0)], issue);
                }
                if !partiel {
                    let un = self.un_mod(&e, self.foulborn + e.meta.variante());
                    if !un.is_empty() {
                        let issue = vers(self, un, a_visiter);
                        ajouter(
                            self,
                            Genre::FoulbornExalted,
                            FOULBORN_EXALTED,
                            &[(FOULBORN_EXALTED, 1.0)],
                            issue,
                        );
                    }
                }
                // Exalted Orb de l'influence : objet sans influence ni mod fracturé (règle du jeu), un
                // mod de l'influence ajouté ; l'objet est influencé ensuite.
                if let Some((nom, v)) = self.influence_seule.clone()
                    && e.pur
                    && !partiel
                    && self.nb_fixes() == 0
                {
                    let mut s = e;
                    s.pur = false;
                    let un = self.un_mod(&s, v + e.meta.variante());
                    if !un.is_empty() {
                        let issue = vers(self, un, a_visiter);
                        ajouter(
                            self,
                            Genre::ExaltedInfluence,
                            &nom,
                            &[(nom.as_str(), 1.0)],
                            issue,
                        );
                    }
                }
                // Bestiaire : un mod d'un côté, puis le retrait d'un mod de l'autre côté (au hasard, hors
                // côté verrouillé et mods fracturés : rien n'est retiré s'il n'y en a pas).
                for (c, bete, libelle) in BASCULES {
                    if partiel || self.n(&e, 1 - c) == 0 {
                        continue;
                    }
                    // bestiaire : pas de Memory Strands
                    self.coupe.set(false);
                    let ajouts = self.un_mod_cote(&e, e.meta.variante(), Some(c));
                    self.coupe.set(true);
                    if ajouts.is_empty() {
                        continue;
                    }
                    let mut loi = Vec::new();
                    for (w, a) in ajouts {
                        let rs = self.retraits(&a, Some(1 - c));
                        if rs.is_empty() {
                            loi.push((w, a));
                        }
                        let n = rs.len() as f64;
                        loi.extend(rs.into_iter().map(|r| (w / n, r)));
                    }
                    let issue = vers(self, loi, a_visiter);
                    ajouter(self, Genre::Bascule(c), libelle, &[(bete, 1.0)], issue);
                }
                // Bestiaire : « Add a Mod to a … Item », sur l'objet déjà influencé.
                if !partiel && !e.pur {
                    for j in 0..self.betes_influence.len() {
                        self.coupe.set(false);
                        let un = self.un_mod(&e, e.meta.variante());
                        self.coupe.set(true);
                        if un.is_empty() {
                            break;
                        }
                        let (libelle, bete) = self.betes_influence[j].clone();
                        let issue = vers(self, un, a_visiter);
                        ajouter(
                            self,
                            Genre::BeteInfluence(j),
                            &libelle,
                            &[(bete, 1.0), (CRAICIC_MAW, 1.0)],
                            issue,
                        );
                    }
                }
                // Fracturing Orb : Rare d'au moins 4 mods, sans mod fracturé ; un mod au hasard (hors
                // craft d'établi) devient fracturé.
                if e.fx == Fx::default() && self.fixe.fx == Fx::default() {
                    let loi = self.fractures(&e);
                    if loi.len() >= FRACTURE_MODS_MIN {
                        let issue = vers(self, loi, a_visiter);
                        ajouter(
                            self,
                            Genre::Fracturing,
                            FRACTURING,
                            &[(FRACTURING, 1.0)],
                            issue,
                        );
                    }
                }
                // Monnaies Eldritch : seulement le côté dominant.
                if let Some(c) = self.eldritch.filter(|_| !partiel) {
                    let un = self.un_mod_cote(&e, e.meta.variante(), Some(c));
                    if !un.is_empty() {
                        let issue = vers(self, un, a_visiter);
                        ajouter(
                            self,
                            Genre::EldritchExalted,
                            ELDRITCH_EXALTED,
                            &[(ELDRITCH_EXALTED, 1.0)],
                            issue,
                        );
                    }
                    // Pas de relance si un verrou d'établi est posé, ou si le metamod est du côté refait.
                    if e.meta.verrou().is_none() && e.meta.cote() != Some(c) {
                        let o = 1 - c;
                        let masque = self.masque(o);
                        let cle = Cle::Eldritch(
                            c,
                            e.meta,
                            e.bons & masque,
                            e.bloques & masque,
                            e.autres[o],
                        );
                        let h = self.noeud(cle, a_visiter);
                        ajouter(
                            self,
                            Genre::EldritchChaos,
                            ELDRITCH_CHAOS,
                            &[(ELDRITCH_CHAOS, 1.0)],
                            Issue::Noeud(h),
                        );
                    }
                    let rs = self.retraits(&e, Some(c));
                    if !rs.is_empty() {
                        let loi = rs.into_iter().map(|s| (1.0, s)).collect();
                        let issue = vers(self, loi, a_visiter);
                        ajouter(
                            self,
                            Genre::EldritchAnnulment,
                            ELDRITCH_ANNULMENT,
                            &[(ELDRITCH_ANNULMENT, 1.0)],
                            issue,
                        );
                    }
                }
                // Veiled Exalted Orb : retire un mod (comme Annulment), puis pose un mod voilé d'un côté
                // ouvert, dévoilé aussitôt.
                if !partiel && self.voulus_voiles & !e.bons != 0 {
                    let rs = self.retraits(&e, None);
                    let pr = 1.0 / rs.len().max(1) as f64;
                    let mut loi = Vec::new();
                    for s in rs {
                        let ouverts: Vec<usize> = (0..2)
                            .filter(|&c| self.n(&s, c) < self.cap_rare[c])
                            .collect();
                        for &c in &ouverts {
                            let mut t = s;
                            t.voile = c as u8 + 1;
                            for (q, u) in self.devoiler(t) {
                                loi.push((pr / ouverts.len() as f64 * q, u));
                            }
                        }
                    }
                    if !loi.is_empty() {
                        let issue = vers(self, loi, a_visiter);
                        ajouter(
                            self,
                            Genre::VeiledExalted,
                            VEILED_EXALTED,
                            &[(VEILED_EXALTED, 1.0)],
                            issue,
                        );
                    }
                }
                // Harvest Augment : un mod de l'étiquette, puis le retrait d'un des autres mods.
                for j in 0..self.recoltes.len() {
                    if partiel || !self.recoltes[j].augment {
                        continue;
                    }
                    let ajouts = self.un_mod(&e, self.recoltes[j].variante);
                    if ajouts.is_empty() {
                        continue;
                    }
                    let rs = self.retraits(&e, None);
                    let mut loi = Vec::new();
                    for (w, a) in ajouts {
                        if rs.is_empty() {
                            loi.push((w, a));
                            continue;
                        }
                        for r in &rs {
                            // L'ajout s'applique à l'objet après le retrait.
                            let mut t = *r;
                            t.bons |= a.bons & !e.bons;
                            t.bloques |= a.bloques & !e.bloques;
                            for c in 0..2 {
                                t.autres[c] += a.autres[c] - e.autres[c];
                            }
                            loi.push((w / rs.len() as f64, t));
                        }
                    }
                    let (nom, q, libelle) = (
                        self.recoltes[j].lifeforce,
                        self.recoltes[j].quantite,
                        self.recoltes[j].libelle.clone(),
                    );
                    let issue = vers(self, loi, a_visiter);
                    ajouter(self, Genre::Augment(j), &libelle, &[(nom, q)], issue);
                }
                // Relance.
                match e.meta.verrou() {
                    Some(c) => {
                        let masque = self.masque(c);
                        let cle = Cle::Verrou(c, e.bons & masque, e.bloques & masque, e.autres[c]);
                        let h = self.noeud(cle, a_visiter);
                        let libelle = format!("{CHAOS} ({})", verrou_texte(c));
                        ajouter(
                            self,
                            Genre::Chaos,
                            &libelle,
                            &[(CHAOS, 1.0)],
                            Issue::Noeud(h),
                        );
                        // Scouring : garde le côté verrouillé (verrou complet seulement).
                        let mut s = self.base(Rarete::Normal);
                        s.bons |= e.bons & masque;
                        s.bloques |= e.bloques & masque;
                        s.autres[c] = e.autres[c];
                        let s = self.decape(s);
                        if !partiel {
                            let is = self.etat(s, a_visiter);
                            let libelle = format!("{SCOURING} ({})", verrou_texte(c));
                            ajouter(
                                self,
                                Genre::Scouring,
                                &libelle,
                                &[(SCOURING, 1.0)],
                                Issue::Etats(vec![(is, 1.0)]),
                            );
                        }
                    }
                    None => {
                        let h = self.noeud(Cle::Rare, a_visiter);
                        ajouter(self, Genre::Chaos, CHAOS, &[(CHAOS, 1.0)], Issue::Noeud(h));
                        // Vaal Orb : ouvre les monnaies Tainted (sans metamod ni Memory Strands ; pas
                        // sur un objet de départ fracturé, qu'une base neuve ne remplacerait pas).
                        if e.meta == Meta::Aucun && e.brins == 0 && self.fixe.fx == Fx::default() {
                            let mut s = e;
                            s.corrompu = true;
                            let is = self.etat(s, a_visiter);
                            ajouter(
                                self,
                                Genre::Vaal,
                                VAAL,
                                &[(VAAL, 1.0)],
                                Issue::Etats(vec![(is, 1.0)]),
                            );
                        }
                        if !e.pur && self.probable.is_some() {
                            for plus in [true, false] {
                                let v = self.tirage_probable(plus, &e);
                                let h = self.noeud(Cle::Probable(v), a_visiter);
                                let libelle = if plus {
                                    "Harvest : Reforge More Likely"
                                } else {
                                    "Harvest : Reforge Less Likely"
                                };
                                ajouter(
                                    self,
                                    Genre::Probable(plus),
                                    libelle,
                                    &[(WILD, PROBABLE_WILD)],
                                    Issue::Noeud(h),
                                );
                            }
                        }
                        for j in 0..self.recoltes.len() {
                            if self.recoltes[j].augment {
                                continue;
                            }
                            let (nom, q, libelle) = (
                                self.recoltes[j].lifeforce,
                                self.recoltes[j].quantite,
                                self.recoltes[j].libelle.clone(),
                            );
                            let h = self.noeud(Cle::Recolte(j), a_visiter);
                            ajouter(
                                self,
                                Genre::Recolte(j),
                                &libelle,
                                &[(nom, q)],
                                Issue::Noeud(h),
                            );
                        }
                        if self.voulus_voiles != 0 {
                            let h = self.noeud(Cle::Voile, a_visiter);
                            ajouter(
                                self,
                                Genre::VeiledChaos,
                                VEILED_CHAOS,
                                &[(VEILED_CHAOS, 1.0)],
                                Issue::Noeud(h),
                            );
                        }
                        let s = self.decape(self.base(Rarete::Normal));
                        let i0 = self.etat(s, a_visiter);
                        ajouter(
                            self,
                            Genre::Scouring,
                            SCOURING,
                            &[(SCOURING, 1.0)],
                            Issue::Etats(vec![(i0, 1.0)]),
                        );
                        for j in 0..self.essences.len() {
                            if !self.essences[j].2
                                || (e.fx.bons | e.fx.bloques) & (1 << self.essences[j].1) != 0
                            {
                                continue;
                            }
                            let nom = self.essences[j].0.clone();
                            let h = self.noeud(Cle::Essence(j), a_visiter);
                            ajouter(
                                self,
                                Genre::Essence(j),
                                &nom,
                                &[(nom.as_str(), 1.0)],
                                Issue::Noeud(h),
                            );
                        }
                        self.ajouter_fossiles(&mut en_plus, a_visiter);
                    }
                }
                // Retrait d'un mod.
                let issue = self.annuler(&e, a_visiter);
                if let Issue::Etats(v) = &issue
                    && !v.is_empty()
                {
                    let libelle = match e.meta.verrou() {
                        Some(c) => format!("{ANNULMENT} ({})", verrou_texte(c)),
                        None => ANNULMENT.to_string(),
                    };
                    ajouter(self, Genre::Annulment, &libelle, &[(ANNULMENT, 1.0)], issue);
                }
                // Metamods.
                if e.meta == Meta::Aucun {
                    let cap = self.cap_rare;
                    for j in 0..self.metamods.len() {
                        let (meta, texte, cout) = self.metamods[j].clone();
                        let c = meta.cote().unwrap_or(1);
                        if self.n(&e, c) >= cap[c] {
                            continue;
                        }
                        // Verrou partiel : seulement si tout le côté verrouillé tient dans les N mods.
                        if let (Some(max), Some(v)) = (meta.partiel(), meta.verrou())
                            && self.n(&e, v) > max
                        {
                            continue;
                        }
                        let mut s = e;
                        s.meta = meta;
                        let is = self.etat(s, a_visiter);
                        let monnaies: Vec<(&str, f64)> = cout
                            .iter()
                            .map(|(n, q)| (n.as_str(), f64::from(*q)))
                            .collect();
                        ajouter(
                            self,
                            Genre::Meta(meta),
                            &format!("Établi : {texte}"),
                            &monnaies,
                            Issue::Etats(vec![(is, 1.0)]),
                        );
                    }
                } else {
                    let mut s = e;
                    s.meta = Meta::Aucun;
                    let is = self.etat(s, a_visiter);
                    ajouter(
                        self,
                        Genre::RetirerMeta,
                        "Établi : retirer le craft",
                        &[(SCOURING, 1.0)],
                        Issue::Etats(vec![(is, 1.0)]),
                    );
                }
            }
        }

        // Retour de l'empreinte : l'objet Magique gardé revient (l'empreinte est consommée).
        if let Some(imp) = e.imp {
            let mut s = Etat::vide(Rarete::Magique);
            s.bons = imp.bons;
            s.bloques = imp.bloques;
            s.autres = imp.autres;
            s.pur = imp.pur;
            let is = self.etat(s, a_visiter);
            ajouter(
                self,
                Genre::RestaurerEmpreinte,
                RESTAURER_EMPREINTE,
                &[],
                Issue::Etats(vec![(is, 1.0)]),
            );
        }
        // Après une fracture : on peut laisser l'objet et repartir d'une base neuve.
        if e.fx != self.fixe.fx {
            let mut s = Etat::vide(Rarete::Normal);
            s.pur = self.influence_seule.is_some();
            let is = self.etat(s, a_visiter);
            ajouter(
                self,
                Genre::NouvelleBase,
                NOUVELLE_BASE,
                &[],
                Issue::Etats(vec![(is, 1.0)]),
            );
        }

        // Craft d'établi final.
        if e.rarete != Rarete::Normal && e.meta == Meta::Aucun {
            let manque = self.complet & !e.bons;
            if manque.count_ones() == 1 && e.bloques & manque == 0 {
                let k = manque.trailing_zeros() as usize;
                let c = self.cotes[k];
                if self.n(&e, c) < self.cap(e.rarete)[c]
                    && let Some((texte, cout)) = self.finitions[k].clone()
                {
                    let monnaies: Vec<(&str, f64)> = cout
                        .iter()
                        .map(|(n, q)| (n.as_str(), f64::from(*q)))
                        .collect();
                    ajouter(
                        self,
                        Genre::Finition,
                        &format!("Établi : {texte}"),
                        &monnaies,
                        Issue::Succes,
                    );
                }
            }
            // Multimod : « Can have up to 3 Crafted Modifiers » (un suffixe), puis les deux voulus qui
            // manquent, craftés à l'établi.
            if manque.count_ones() == 2
                && e.bloques & manque == 0
                && e.rarete == Rarete::Rare
                && let Some((texte_m, cout_m)) = self.multimod.clone()
            {
                let ks: Vec<usize> = (0..self.goal.len())
                    .filter(|&k| manque & (1 << k) != 0)
                    .collect();
                let mut place = [0u8, 1];
                for &k in &ks {
                    place[self.cotes[k]] += 1;
                }
                let tient = (0..2).all(|c| self.n(&e, c) + place[c] <= self.cap_rare[c]);
                let crafts: Option<Vec<(String, CoutEtabli)>> =
                    ks.iter().map(|&k| self.finitions[k].clone()).collect();
                if tient && let Some(crafts) = crafts {
                    let mut monnaies: Vec<(&str, f64)> = cout_m
                        .iter()
                        .map(|(n, q)| (n.as_str(), f64::from(*q)))
                        .collect();
                    for (_, cout) in &crafts {
                        monnaies.extend(cout.iter().map(|(n, q)| (n.as_str(), f64::from(*q))));
                    }
                    let libelle = format!(
                        "Établi : {texte_m}, puis {} et {}",
                        crafts[0].0, crafts[1].0
                    );
                    ajouter(self, Genre::Finition, &libelle, &monnaies, Issue::Succes);
                }
            }
        }
        out.extend(en_plus);
        // Memory Strands : les monnaies de `conso_brins` en consomment
        if e.brins > 0 {
            let mods = self.n(&e, 0) + self.n(&e, 1);
            for a in out.iter_mut() {
                if let Some(max) = conso_brins(a.genre, mods) {
                    let issue = std::mem::replace(&mut a.issue, Issue::Succes);
                    a.issue = self.consommer(issue, max, a_visiter);
                }
            }
        }
        if self.magique_seulement {
            // flacon ou teinture : rien qui rende l'objet Rare ou demande un Rare
            out.retain(|a| {
                matches!(
                    a.genre,
                    Genre::Transmutation
                        | Genre::Alteration
                        | Genre::Augmentation
                        | Genre::FoulbornAugmentation
                        | Genre::Annulment
                        | Genre::Scouring
                        | Genre::Empreinte
                        | Genre::RestaurerEmpreinte
                        | Genre::NouvelleBase
                        | Genre::Finition
                )
            });
        }
        out
    }

    /// Actions sur un objet corrompu : Tainted Chaos et Tainted Exalted Orbs (règles de Craft of
    /// Exile), ou une base neuve.
    fn actions_corrompu(&mut self, e: &Etat, out: &mut Vec<Action>, a_visiter: &mut Vec<usize>) {
        let mut pousser = |m: &mut Self, genre: Genre, nom: &str, issue: Issue| {
            let monnaies: &[(&str, f64)] = if genre == Genre::NouvelleBase {
                &[]
            } else {
                &[(nom, 1.0)]
            };
            if let Some((cout, conso)) = m.payer(monnaies) {
                let libelle = m.libelle(nom);
                out.push(Action {
                    genre,
                    libelle,
                    cout,
                    conso,
                    issue,
                });
            }
        };
        let corrompre = |m: &mut Self, l: Vec<(usize, f64)>, a_visiter: &mut Vec<usize>| {
            l.into_iter()
                .map(|(t, p)| {
                    let mut s = m.etats[t];
                    s.corrompu = true;
                    (m.etat(s, a_visiter), p)
                })
                .collect::<Vec<_>>()
        };
        let mut vide = self.base(Rarete::Normal);
        vide.corrompu = true;
        let vide = self.decape(vide);
        if e.rarete == Rarete::Rare {
            // Tainted Chaos : la moitié du temps l'objet perd tous ses mods (mods fracturés gardés).
            let h = self.noeud(Cle::Rare, a_visiter);
            let ht = match self.noeuds_teintes.get(&h) {
                Some(&ht) => ht,
                None => {
                    let l = self.noeuds[h].clone();
                    let mut l: Vec<(usize, f64)> = corrompre(self, l, a_visiter)
                        .into_iter()
                        .map(|(t, p)| (t, p / 2.0))
                        .collect();
                    l.push((self.etat(vide, a_visiter), 0.5));
                    self.noeuds.push(l);
                    let ht = self.noeuds.len() - 1;
                    self.noeuds_teintes.insert(h, ht);
                    ht
                }
            };
            pousser(self, Genre::TaintedChaos, TAINTED_CHAOS, Issue::Noeud(ht));
            // Tainted Exalted : sans mod, un ajout ; plein, un retrait ; sinon l'un ou l'autre.
            let n = self.n(e, 0) + self.n(e, 1);
            let plein = (0..2).all(|c| self.n(e, c) >= self.cap_rare[c]);
            let ajout: Vec<(f64, Etat)> = if plein { Vec::new() } else { self.un_mod(e, 0) };
            let retrait = if n == 0 {
                Vec::new()
            } else {
                match self.annuler(e, a_visiter) {
                    Issue::Etats(l) => l,
                    _ => Vec::new(),
                }
            };
            let mut l: Vec<(usize, f64)> = Vec::new();
            let part_ajout = match (ajout.is_empty(), retrait.is_empty()) {
                (true, true) => 0.0,
                (false, true) => 1.0,
                (true, false) => 0.0,
                (false, false) => 0.5,
            };
            if part_ajout > 0.0 {
                let total: f64 = ajout.iter().map(|x| x.0).sum();
                for (w, mut s) in ajout {
                    s.corrompu = true;
                    l.push((self.etat(s, a_visiter), part_ajout * w / total));
                }
            }
            if part_ajout < 1.0 && !retrait.is_empty() {
                for (t, p) in corrompre(self, retrait, a_visiter) {
                    l.push((t, (1.0 - part_ajout) * p));
                }
            }
            if !l.is_empty() {
                let mut fusion: BTreeMap<usize, f64> = BTreeMap::new();
                for (t, p) in l {
                    *fusion.entry(t).or_default() += p;
                }
                pousser(
                    self,
                    Genre::TaintedExalted,
                    TAINTED_EXALTED,
                    Issue::Etats(fusion.into_iter().collect()),
                );
            }
        }
        // l'objet corrompu est laissé : base neuve
        let mut s = Etat::vide(Rarete::Normal);
        s.pur = self.influence_seule.is_some();
        let is = self.etat(s, a_visiter);
        pousser(
            self,
            Genre::NouvelleBase,
            NOUVELLE_BASE_CORROMPU,
            Issue::Etats(vec![(is, 1.0)]),
        );
    }

    /// Objet Rare avant le tirage des fossiles `j` : mods fracturés de l'état en cours, plus le mod
    /// forcé (Hollow Fossil). `None` si ce mod tombe sur un voulu fracturé ou ne tient plus.
    fn depart_fossiles(&self, j: usize) -> Option<Etat> {
        let f = &self.fossiles[j].depart;
        let init = &self.fixe;
        let mut e = self.base(Rarete::Rare);
        let bons = f.bons & !init.bons;
        let bloques = f.bloques & !init.bloques;
        if (bons | bloques) & (e.bons | e.bloques) != 0 {
            return None;
        }
        e.bons |= bons;
        e.bloques |= bloques;
        for c in 0..2 {
            e.autres[c] += f.autres[c] - init.autres[c];
        }
        (0..2)
            .all(|c| self.n(&e, c) <= self.cap_rare[c])
            .then_some(e)
    }

    /// Fossiles (objet Normal, ou Rare sans metamod) : l'objet est refait en Rare, mods fracturés gardés.
    fn ajouter_fossiles(&mut self, out: &mut Vec<Action>, a_visiter: &mut Vec<usize>) {
        for j in 0..self.fossiles.len() {
            if self.depart_fossiles(j).is_none() {
                continue;
            }
            let monnaies: Vec<String> = self.fossiles[j].monnaies.clone();
            let m: Vec<(&str, f64)> = monnaies.iter().map(|n| (n.as_str(), 1.0)).collect();
            let Some((cout, conso)) = self.payer(&m) else {
                continue;
            };
            let h = self.noeud(Cle::Fossiles(j), a_visiter);
            let libelle = self.fossiles[j].libelle.clone();
            let libelle = self.libelle(&libelle);
            out.push(Action {
                genre: Genre::Fossiles(j),
                libelle,
                cout,
                conso,
                issue: Issue::Noeud(h),
            });
        }
    }

    fn masque(&self, c: usize) -> u8 {
        (0..self.goal.len())
            .filter(|&k| self.cotes[k] == c)
            .fold(0, |m, k| m | (1 << k))
    }

    /// Annulment : un mod au hasard (chances égales) hors du côté verrouillé et des mods fracturés,
    /// metamod compris.
    fn annuler(&mut self, e: &Etat, a_visiter: &mut Vec<usize>) -> Issue {
        let issues = self.retraits(e, None);
        let n = issues.len() as f64;
        let mut fusion: BTreeMap<Etat, f64> = BTreeMap::new();
        for s in issues {
            *fusion.entry(s).or_default() += 1.0 / n;
        }
        Issue::Etats(
            fusion
                .into_iter()
                .map(|(s, p)| (self.etat(s, a_visiter), p))
                .collect(),
        )
    }

    /// Objets après une fracture : un mod au hasard (chances égales, hors metamod) devient fracturé.
    fn fractures(&self, e: &Etat) -> Vec<(f64, Etat)> {
        let mut loi = Vec::new();
        for k in 0..self.goal.len() {
            if e.bons & (1 << k) != 0 {
                let mut s = *e;
                s.fx.bons |= 1 << k;
                loi.push((1.0, s));
            }
            if e.bloques & (1 << k) != 0 {
                let mut s = *e;
                s.fx.bloques |= 1 << k;
                loi.push((1.0, s));
            }
        }
        for c in 0..2 {
            for _ in 0..e.autres[c] {
                let mut s = *e;
                s.fx.autres[c] = 1;
                loi.push((1.0, s));
            }
        }
        loi
    }

    /// Objets après le retrait d'un mod (chances égales), limité au côté `seul` s'il est donné
    /// (Eldritch Orb of Annulment). Vide si aucun mod ne peut partir.
    fn retraits(&self, e: &Etat, seul: Option<usize>) -> Vec<Etat> {
        let verrou = e.meta.verrou();
        let libre = |c: usize| verrou != Some(c) && seul.is_none_or(|s| s == c);
        let fixe = e.fx;
        let mut issues: Vec<Etat> = Vec::new();
        for (k, &cote) in self.cotes.iter().enumerate().take(self.goal.len()) {
            if !libre(cote) || (fixe.bons | fixe.bloques) & (1 << k) != 0 {
                continue;
            }
            if e.bons & (1 << k) != 0 {
                let mut s = *e;
                s.bons &= !(1 << k);
                issues.push(s);
            }
            if e.bloques & (1 << k) != 0 {
                let mut s = *e;
                s.bloques &= !(1 << k);
                issues.push(s);
            }
        }
        for c in 0..2 {
            if libre(c) {
                for _ in 0..e.autres[c].saturating_sub(fixe.autres[c]) {
                    let mut s = *e;
                    s.autres[c] -= 1;
                    issues.push(s);
                }
            }
        }
        if let Some(c) = e.meta.cote()
            && libre(c)
        {
            let mut s = *e;
            s.meta = Meta::Aucun;
            issues.push(s);
        }
        issues
    }
}

fn verrou_texte(c: usize) -> &'static str {
    if c == 0 {
        "préfixes verrouillés"
    } else {
        "suffixes verrouillés"
    }
}

/// Résout un système linéaire dense (pivot partiel). `None` s'il est singulier.
/// Graphe complet : états, actions, nœuds de relance.
struct Graphe {
    actions: Vec<Vec<Action>>,
    noeuds: Vec<Vec<(usize, f64)>>,
}

impl Graphe {
    fn issue(&self, a: &Action, v: &[f64], x: &[f64]) -> f64 {
        match &a.issue {
            Issue::Succes => 0.0,
            Issue::Noeud(h) => x[*h],
            Issue::Etats(l) => l.iter().map(|(s, p)| p * v[*s]).sum(),
        }
    }

    /// Valeurs optimales pour des valeurs de nœuds fixées (Gauss-Seidel), et politique.
    fn valeurs(&self, x: &[f64], v: &mut [f64], politique: &mut [usize], passes: usize) {
        let n = v.len();
        for passe in 0..passes {
            let mut ecart: f64 = 0.0;
            let ordre: Box<dyn Iterator<Item = usize>> = if passe % 2 == 0 {
                Box::new(0..n)
            } else {
                Box::new((0..n).rev())
            };
            for s in ordre {
                if self.actions[s].is_empty() {
                    continue;
                }
                let (mut best, mut arg) = (f64::INFINITY, 0);
                for (j, a) in self.actions[s].iter().enumerate() {
                    let q = a.cout + self.issue(a, v, x);
                    if q < best {
                        best = q;
                        arg = j;
                    }
                }
                ecart = ecart.max((best - v[s]).abs() / best.abs().max(1.0));
                v[s] = best;
                politique[s] = arg;
            }
            if ecart < 1e-9 {
                break;
            }
        }
    }

    /// Meilleure action de chaque état pour des valeurs données. `true` si la politique change.
    fn ameliorer(&self, v: &[f64], x: &[f64], politique: &mut [usize]) -> bool {
        let mut change = false;
        for (s, acts) in self.actions.iter().enumerate() {
            let Some(actuelle) = acts.get(politique[s]) else {
                continue;
            };
            let q0 = actuelle.cout + self.issue(actuelle, v, x);
            let (mut best, mut arg) = (q0, politique[s]);
            for (j, a) in acts.iter().enumerate() {
                let q = a.cout + self.issue(a, v, x);
                if q < best - 1e-9 * q0.abs().max(1.0) {
                    best = q;
                    arg = j;
                }
            }
            if arg != politique[s] {
                politique[s] = arg;
                change = true;
            }
        }
        change
    }

    /// Rend la politique propre : depuis chaque état, l'objectif est atteint avec une probabilité
    /// non nulle. Un état dont l'action ne mène jamais à l'objectif (cycle Exalted / Annulment qui
    /// ne peut pas produire un mod d'Essence, relance qui ne le tire jamais…) prend l'action la moins
    /// chère, au vu de `v` et `x`, parmi celles qui y mènent. Sans cela, l'évaluation est singulière.
    fn reparer(&self, politique: &mut [usize], v: &[f64], x: &[f64]) {
        let ns = politique.len();
        // Bons : états d'où l'objectif est atteignable sous la politique (au but : aucune action).
        let mut bon: Vec<bool> = self.actions.iter().map(|a| a.is_empty()).collect();
        let mut noeud_bon = vec![false; self.noeuds.len()];
        let mene = |a: &Action, bon: &[bool], noeud_bon: &[bool]| match &a.issue {
            Issue::Succes => true,
            Issue::Noeud(h) => noeud_bon[*h],
            Issue::Etats(l) => l.iter().any(|&(t, p)| p > 0.0 && bon[t]),
        };
        loop {
            let mut change = false;
            for (h, loi) in self.noeuds.iter().enumerate() {
                if !noeud_bon[h] && loi.iter().any(|&(t, p)| p > 0.0 && bon[t]) {
                    noeud_bon[h] = true;
                    change = true;
                }
            }
            for s in 0..ns {
                if bon[s] {
                    continue;
                }
                if let Some(a) = self.actions[s].get(politique[s])
                    && mene(a, &bon, &noeud_bon)
                {
                    bon[s] = true;
                    change = true;
                }
            }
            if change {
                continue;
            }
            // Plus rien ne bouge : un état mauvais qui a une action vers un bon état en change.
            for s in 0..ns {
                if bon[s] {
                    continue;
                }
                let meilleure = self.actions[s]
                    .iter()
                    .enumerate()
                    .filter(|(_, a)| mene(a, &bon, &noeud_bon))
                    .min_by(|(_, a), (_, b)| {
                        (a.cout + self.issue(a, v, x)).total_cmp(&(b.cout + self.issue(b, v, x)))
                    })
                    .map(|(j, _)| j);
                if let Some(j) = meilleure {
                    politique[s] = j;
                    bon[s] = true;
                    change = true;
                }
            }
            if !change {
                return;
            }
        }
    }

    /// Lignes du système `(I - P) v = c` d'une politique : états, puis nœuds de relance.
    fn systeme(&self, politique: &[usize]) -> Vec<Vec<(usize, f64)>> {
        let ns = politique.len();
        let h = self.noeuds.len();
        let n = ns + h;
        let mut lignes: Vec<Vec<(usize, f64)>> = Vec::with_capacity(n);
        for (s, &choix) in politique.iter().enumerate() {
            let mut l = vec![(s, 1.0)];
            if let Some(a) = self.actions[s].get(choix) {
                match &a.issue {
                    Issue::Succes => {}
                    Issue::Noeud(j) => l.push((ns + j, -1.0)),
                    Issue::Etats(e) => {
                        for &(t, p) in e {
                            if t == s {
                                l[0].1 -= p;
                            } else {
                                l.push((t, -p));
                            }
                        }
                    }
                }
            }
            lignes.push(l);
        }
        for loi in &self.noeuds {
            let i = lignes.len();
            let mut l = vec![(i, 1.0)];
            l.extend(loi.iter().map(|&(t, p)| (t, -p)));
            lignes.push(l);
        }
        lignes
    }

    /// Nombre moyen de passages par chaque état en partant de `depart` (système transposé).
    fn visites(&self, politique: &[usize], depart: usize) -> Option<Vec<f64>> {
        let lignes = self.systeme(politique);
        let n = lignes.len();
        let mut t: Vec<Vec<(usize, f64)>> = vec![Vec::new(); n];
        for (i, l) in lignes.iter().enumerate() {
            for &(j, v) in l {
                t[j].push((i, v));
            }
        }
        let mut b = vec![0.0; n];
        b[depart] = 1.0;
        let y = bicgstab(&t, &b)?;
        Some(y.into_iter().map(|v| v.max(0.0)).collect())
    }

    /// Évalue une politique fixée pour plusieurs coûts par action. Pour chaque coût : valeur de chaque
    /// état et de chaque nœud. `None` si la politique n'atteint pas l'objectif.
    ///
    /// Les inconnues sont les valeurs des états et des nœuds de relance ; le système creux
    /// `(I - P) v = c` est résolu par BiCGSTAB, insensible aux boucles lentes (Exalted puis
    /// Annulment, relances rares) qui freinent Gauss-Seidel.
    fn evaluer(&self, politique: &[usize], couts: &[CoutAction]) -> Option<Vec<Valeurs>> {
        let ns = politique.len();
        let n = ns + self.noeuds.len();
        let lignes = self.systeme(politique);
        let mut sortie = Vec::with_capacity(couts.len());
        for c in couts {
            let mut b = vec![0.0; n];
            for s in 0..ns {
                if let Some(a) = self.actions[s].get(politique[s]) {
                    b[s] = c(a);
                }
            }
            let x = bicgstab(&lignes, &b)?;
            let echelle = x.iter().fold(1.0_f64, |m, v| m.max(v.abs()));
            if x.iter().any(|v| !v.is_finite() || *v < -1e-6 * echelle) {
                return None;
            }
            let x: Vec<f64> = x.into_iter().map(|v| v.max(0.0)).collect();
            sortie.push((x[..ns].to_vec(), x[ns..].to_vec()));
        }
        Some(sortie)
    }
}

/// Résout `A x = b` (A creuse par lignes) par BiCGSTAB préconditionné par la diagonale.
/// `None` si la méthode ne converge pas (système singulier : politique qui n'aboutit pas).
fn bicgstab(a: &[Vec<(usize, f64)>], b: &[f64]) -> Option<Vec<f64>> {
    let n = b.len();
    let diag: Vec<f64> = a
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let d: f64 = l.iter().filter(|(j, _)| *j == i).map(|(_, v)| v).sum();
            if d.abs() > 1e-300 { d } else { 1.0 }
        })
        .collect();
    let mul = |x: &[f64], y: &mut [f64]| {
        for (i, l) in a.iter().enumerate() {
            y[i] = l.iter().map(|&(j, v)| v * x[j]).sum();
        }
    };
    let dot = |u: &[f64], v: &[f64]| u.iter().zip(v).map(|(a, b)| a * b).sum::<f64>();
    let norme_b = dot(b, b).sqrt();
    if norme_b == 0.0 {
        return Some(vec![0.0; n]);
    }
    let mut x = vec![0.0; n];
    let mut r = b.to_vec();
    // Résidu « fantôme » : pas exactement r, sinon un second membre creux (un seul état de départ)
    // fait vite tomber r0 · r à zéro.
    let r0: Vec<f64> = r
        .iter()
        .enumerate()
        .map(|(i, x)| x + norme_b * (0.5 + ((i * 7919) % 101) as f64 / 202.0) / (n as f64).sqrt())
        .collect();
    let (mut rho, mut alpha, mut omega) = (1.0, 1.0, 1.0);
    let mut v = vec![0.0; n];
    let mut p = vec![0.0; n];
    let mut y = vec![0.0; n];
    let mut z = vec![0.0; n];
    let mut t = vec![0.0; n];
    let mut sv = vec![0.0; n];
    // Meilleur itéré : rendu si la méthode stagne près du but (grand système mal conditionné).
    let mut meilleur: (f64, Vec<f64>) = (f64::INFINITY, Vec::new());
    let repli = |m: (f64, Vec<f64>)| (m.0 <= 1e-8 * norme_b).then_some(m.1);
    for _ in 0..5_000 {
        let rho1 = dot(&r0, &r);
        if rho1.abs() < 1e-300 {
            return repli(meilleur);
        }
        let beta = (rho1 / rho) * (alpha / omega);
        rho = rho1;
        for i in 0..n {
            p[i] = r[i] + beta * (p[i] - omega * v[i]);
            y[i] = p[i] / diag[i];
        }
        mul(&y, &mut v);
        let d = dot(&r0, &v);
        if d.abs() < 1e-300 {
            return repli(meilleur);
        }
        alpha = rho / d;
        for i in 0..n {
            sv[i] = r[i] - alpha * v[i];
        }
        if dot(&sv, &sv).sqrt() <= 1e-12 * norme_b {
            for i in 0..n {
                x[i] += alpha * y[i];
            }
            return Some(x);
        }
        for i in 0..n {
            z[i] = sv[i] / diag[i];
        }
        mul(&z, &mut t);
        let tt = dot(&t, &t);
        if tt < 1e-300 {
            return repli(meilleur);
        }
        omega = dot(&t, &sv) / tt;
        for i in 0..n {
            x[i] += alpha * y[i] + omega * z[i];
            r[i] = sv[i] - omega * t[i];
        }
        let res = dot(&r, &r).sqrt();
        if !res.is_finite() || res > 1e14 * norme_b {
            return repli(meilleur);
        }
        if res <= 1e-12 * norme_b {
            return Some(x);
        }
        if res < meilleur.0 {
            meilleur = (res, x.clone());
        }
        if omega.abs() < 1e-300 {
            return repli(meilleur);
        }
    }
    repli(meilleur)
}

/// Politique optimale et son coût moyen.
struct Solution<'a> {
    m: Modele<'a>,
    g: Graphe,
    politique: Vec<usize>,
    depart: usize,
    cout_moyen: f64,
    /// Coût moyen restant depuis chaque état, sous la politique.
    restes: Vec<f64>,
}

/// Plan au coût moyen minimal. `None` si l'objectif est hors d'atteinte avec les prix connus.
pub fn plan(pb: &PoolPoe1, goal: &Goal, prix: &BTreeMap<String, f64>) -> Option<PlanPoe1> {
    plan_depuis_objet(pb, goal, prix, None)
}

/// Harvest « Change a modifier that grants [élément] Resistance / Damage into a similar-tier modifier
/// that grants [autre élément] » : 300 Lifeforce de l'élément de départ + 300 de l'élément d'arrivée
/// (émulateur de Craft of Exile, `harvestConvert`, `methods.harvest.convert`). Feu = Wild, froid =
/// Primal, foudre = Vivid.
const ELEMENTS: [(&str, &str); 3] = [("Fire", WILD), ("Cold", PRIMAL), ("Lightning", VIVID)];
const CONVERSION_LIFEFORCE: f64 = 300.0;

/// Mods de même tier d'un élément à l'autre (listes alignées), relevés par
/// `tools/gamedata/equivalences_poe1.js`.
type Equivalences = HashMap<String, (&'static str, HashMap<&'static str, String>)>;

/// Par mod : son élément et ses équivalents dans les autres éléments.
fn equivalences() -> &'static Equivalences {
    static T: std::sync::OnceLock<Equivalences> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let v: serde_json::Value =
            serde_json::from_str(include_str!("../../../data/equivalences-poe1.json"))
                .expect("equivalences-poe1.json");
        let liste = |e: &str| -> Vec<Option<String>> {
            v[e].as_array()
                .map(|a| a.iter().map(|x| x.as_str().map(String::from)).collect())
                .unwrap_or_default()
        };
        let listes: Vec<(&'static str, Vec<Option<String>>)> =
            ELEMENTS.iter().map(|(e, _)| (*e, liste(e))).collect();
        let mut t: Equivalences = HashMap::new();
        for (e, l) in &listes {
            for (i, id) in l.iter().enumerate() {
                let Some(id) = id else { continue };
                for (autre, l2) in &listes {
                    if autre != e
                        && let Some(Some(cible)) = l2.get(i)
                    {
                        t.entry(id.clone())
                            .or_insert_with(|| (e, HashMap::new()))
                            .1
                            .insert(autre, cible.clone());
                    }
                }
            }
        }
        t
    })
}

/// Un voulu d'un élément que l'on vise dans un autre élément, changé à la fin par Harvest.
struct Conversion {
    k: usize,
    /// Élément voulu, élément visé à la place.
    element: &'static str,
    autre: &'static str,
    /// Voulu de remplacement : même tier, autre élément.
    voulu: WantedAffix,
    /// Mods acceptés du remplacement (indices).
    idx: Vec<usize>,
    cout: f64,
    monnaies: [(&'static str, f64); 2],
}

/// Remplacements possibles : pour chaque voulu d'un élément (résistance, dégâts), les mods de même
/// identifiant dans un autre élément, sur le même côté, dans un groupe que l'objectif ne prend pas.
fn conversions(pb: &PoolPoe1, goal: &Goal, prix: &BTreeMap<String, f64>) -> Vec<Conversion> {
    let pool = &pb.pool;
    let table = equivalences();
    let par_id: HashMap<&str, usize> = pool
        .affixes
        .iter()
        .enumerate()
        .map(|(i, a)| (a.id.as_str(), i))
        .collect();
    let mut out = Vec::new();
    for k in 0..goal.len() {
        let w = &goal.wanted[k];
        let natifs: Vec<usize> = (0..pool.affixes.len())
            .filter(|&i| goal.classify(pool, i as AffixIdx) == Class::Wanted(k))
            .filter(|&i| pool.affixes[i].group == w.group)
            .collect();
        let Some(&premier) = natifs.first() else {
            continue;
        };
        let Some((element, _)) = table.get(&pool.affixes[premier].id) else {
            continue;
        };
        let Some(&(element, lf_arrivee)) = ELEMENTS.iter().find(|(e, _)| e == element) else {
            continue;
        };
        for &(autre, lf_depart) in ELEMENTS.iter().filter(|(e, _)| *e != element) {
            let idx: Vec<usize> = natifs
                .iter()
                .filter_map(|&i| {
                    let a = &pool.affixes[i];
                    let j = *par_id.get(table.get(&a.id)?.1.get(autre)?.as_str())?;
                    let b = &pool.affixes[j];
                    (b.slot == a.slot && b.group != a.group && goal.group_index(b.group).is_none())
                        .then_some(j)
                })
                .collect();
            let (Some(pd), Some(pa)) = (prix.get(lf_depart), prix.get(lf_arrivee)) else {
                continue;
            };
            let Some(&j0) = idx.first() else {
                continue;
            };
            let b = &pool.affixes[j0];
            if idx.iter().any(|&j| pool.affixes[j].group != b.group) {
                continue;
            }
            let voulu = WantedAffix {
                group: b.group,
                family: b.family_id,
                max_tier: idx.iter().map(|&j| pool.affixes[j].tier).max().unwrap_or(0),
                nature: Default::default(),
            };
            out.push(Conversion {
                k,
                element,
                autre,
                voulu,
                idx,
                cout: CONVERSION_LIFEFORCE * (pd + pa),
                monnaies: [
                    (lf_depart, CONVERSION_LIFEFORCE),
                    (lf_arrivee, CONVERSION_LIFEFORCE),
                ],
            });
        }
    }
    out
}

/// Objectif de remplacement : le voulu `c.k` dans l'autre élément, et son groupe d'origine en voulu
/// « interdit » (Craft of Exile refuse le changement si l'objet porte déjà un mod de l'élément
/// d'arrivée). Rend aussi le masque des interdits.
fn objectif_converti(pb: &PoolPoe1, goal: &Goal, c: &Conversion) -> Option<(Goal, u8)> {
    let n = goal.len();
    if n >= VOULUS_MAX {
        return None;
    }
    let mut voulus = goal.wanted.clone();
    let natif = voulus[c.k];
    voulus[c.k] = c.voulu;
    voulus.push(WantedAffix {
        max_tier: 0,
        nature: Default::default(),
        ..natif
    });
    // l'interdit ne prend pas de place voulue : une place de plus de son côté pour la vérification
    let extra = if goal.slots[c.k] == Slot::Prefix {
        (1, 0)
    } else {
        (0, 1)
    };
    let g2 = Goal::with_extra(&pb.pool, &voulus, extra).ok()?;
    Some((g2, 1 << n))
}

/// Plan qui vise le voulu `c.k` dans un autre élément puis le change par Harvest à la fin (coût sûr :
/// l'objet fini porte toujours le mod de l'autre élément).
fn plan_avec_conversion(
    pb: &PoolPoe1,
    goal: &Goal,
    prix: &BTreeMap<String, f64>,
    objet: Option<&ObjetSolveur>,
    c: &Conversion,
) -> Option<PlanPoe1> {
    let (g2, interdit) = objectif_converti(pb, goal, c)?;
    // objet qui tient déjà l'objectif de remplacement : il ne reste que le changement d'élément
    let libelle = format!("Harvest : {} → {} (à la fin)", c.autre, c.element);
    let mut plan = match objet {
        Some(o) if tient(pb, &g2, goal.len(), interdit, o) => plan_fini(goal, o, &libelle, c.cout),
        _ => plan_depuis(&resoudre_interdits(pb, &g2, prix, objet, interdit)?),
    };
    ajouter_fin(&mut plan, &[(libelle, 1.0)], c.cout, &c.monnaies);
    Some(plan)
}

/// Ajoute au plan les actions faites une fois l'objectif de remplacement atteint (changement
/// d'élément, Orb of Dominance), leur coût sûr et leurs monnaies.
fn ajouter_fin(
    plan: &mut PlanPoe1,
    actions: &[(String, f64)],
    cout: f64,
    monnaies: &[(&str, f64)],
) {
    plan.cout_moyen += cout;
    for (a, n) in actions {
        plan.actions.push(UsageAction {
            action: a.clone(),
            nombre: *n,
        });
    }
    for &(nom, q) in monnaies {
        match plan.monnaies.iter_mut().find(|x| x.nom == nom) {
            Some(x) => x.quantite += q,
            None => plan.monnaies.push(Conso {
                nom: nom.to_string(),
                quantite: q,
            }),
        }
    }
    plan.monnaies
        .sort_by(|a, b| b.quantite.total_cmp(&a.quantite));
    plan.actions.sort_by(|a, b| b.nombre.total_cmp(&a.nombre));
    if let Some(b) = plan.stock.as_mut() {
        // fin du craft (changement d'élément, Orb of Dominance, implicite Eldritch) : une fois par
        // craft. Une monnaie absente de la simulation reçoit son stock dans `planifier`.
        for &(nom, q) in monnaies {
            match b.lignes.iter_mut().find(|l| l.id == nom) {
                Some(l) => {
                    l.moyenne += q;
                    l.p90 += q.ceil() as u32;
                }
                None => b.lignes.push(crate::forge::stock::LigneStock {
                    id: nom.to_string(),
                    nom: nom.to_string(),
                    stock: None,
                    moyenne: q,
                    p90: q.ceil() as u32,
                    manque: 0.0,
                }),
            }
        }
    }
    if let Some(sim) = plan.simulation.as_mut() {
        // la fin s'ajoute à chaque craft, une fois
        sim.moyenne += cout;
        sim.mediane += cout;
        sim.p90 += cout;
        sim.p99 += cout;
        for q in sim.quantiles.iter_mut() {
            *q += cout;
        }
    }
}

/// Implicite Eldritch d'une base neuve : la Forge suppose la dominance choisie dans la carte ; le plan
/// qui se sert des monnaies Eldritch paie une fois l'implicite de ce côté, le moins cher (Lesser Eldritch
/// Ember pour l'Exarch, côté préfixes ; Lesser Eldritch Ichor pour l'Eater, côté suffixes ; un seul
/// implicite suffit à la dominance dans l'émulateur de Craft of Exile).
pub fn ajouter_implicite_eldritch(plan: &mut PlanPoe1, cote: Slot, prix: &BTreeMap<String, f64>) {
    if !plan
        .actions
        .iter()
        .any(|a| a.action.starts_with("Eldritch"))
    {
        return;
    }
    let nom = match cote {
        Slot::Prefix => "Lesser Eldritch Ember",
        Slot::Suffix => "Lesser Eldritch Ichor",
    };
    // sans prix (pas coté) : coût non compté, comme avant
    if let Some(&p) = prix.get(nom) {
        ajouter_fin(
            plan,
            &[(format!("{nom} (implicite, au début)"), 1.0)],
            p,
            &[(nom, 1.0)],
        );
    }
}

/// Plan d'un objet qui tient déjà l'objectif de remplacement : une seule étape, la fin.
fn plan_fini(goal: &Goal, o: &ObjetSolveur, libelle: &str, cout: f64) -> PlanPoe1 {
    PlanPoe1 {
        cout_moyen: 0.0,
        depart: libelle.to_string(),
        actions: Vec::new(),
        monnaies: Vec::new(),
        sans_prix: Vec::new(),
        etapes: vec![EtapePlan {
            rarete: "Rare".into(),
            voulus: (0..goal.len()).collect(),
            mauvais_tiers: Vec::new(),
            brins: 0,
            autres_prefixes: o.inconnus[0],
            autres_suffixes: o.inconnus[1],
            metamod: o.metamod.clone(),
            voulus_fractures: Vec::new(),
            autres_fractures: 0,
            action: libelle.to_string(),
            reste: cout,
            passages: 1.0,
            id: 0,
            cout,
            relance: None,
            issues: IssuesPlan {
                branches: vec![BranchePlan {
                    vers: None,
                    probabilite: 1.0,
                }],
                autres_issues: 0.0,
                nombre_autres: 0,
            },
        }],
        racine: 0,
        relances: Vec::new(),
        simulation: None,
        stock: None,
    }
}

/// L'objet tient-il l'objectif `g2` (ses `n` premiers voulus, aucun interdit) ?
fn tient(pb: &PoolPoe1, g2: &Goal, n: usize, interdits: u8, o: &ObjetSolveur) -> bool {
    (0..n).all(|k| {
        o.mods
            .iter()
            .any(|&i| g2.classify(&pb.pool, i) == Class::Wanted(k))
    }) && !o
        .mods
        .iter()
        .any(|&i| matches!(g2.classify(&pb.pool, i), Class::Blocked(k) if interdits >> k & 1 == 1))
}

/// Mods élevés du pool (« …Maven ») : indice du mod élevé → indice de son mod d'origine.
fn origines_elevees(pb: &PoolPoe1) -> HashMap<usize, usize> {
    let Ok(d) = super::donnees::donnees() else {
        return HashMap::new();
    };
    let par_id: HashMap<&str, usize> = pb
        .pool
        .affixes
        .iter()
        .enumerate()
        .map(|(i, a)| (a.id.as_str(), i))
        .collect();
    d.mods
        .iter()
        .filter_map(|m| {
            let o = m.eleve_de.as_deref()?;
            Some((*par_id.get(m.id.as_str())?, *par_id.get(o)?))
        })
        .collect()
}

/// Orb of Dominance (règle relevée dans Craft of Exile) : il faut au moins deux mods d'influence ;
/// l'orbe retire un mod d'influence au hasard (hors côté verrouillé par l'établi), puis élève un mod
/// d'influence restant au hasard. Avec le côté du mod à élever verrouillé et ce mod seul mod
/// d'influence de son côté, chaque orbe retire un mod d'influence de l'autre côté ; le mod visé est
/// élevé au plus tard quand il reste seul, donc à coup sûr.
///
/// Objectif : viser le mod d'origine (même groupe, tier du dessous) avec au moins un mod d'influence de
/// l'autre côté (voulu de plus, n'importe lequel) et aucun autre mod d'influence de son côté (voulu
/// « interdit »), une place gardée de l'autre côté pour le verrou d'établi ; puis verrou et orbe.
/// Rend la base avec la place du verrou ôtée, l'objectif, le masque des interdits et le côté du
/// mod à élever.
fn objectif_domine(
    pb: &PoolPoe1,
    goal: &Goal,
    k: usize,
    origines: &HashMap<usize, usize>,
) -> Option<(PoolPoe1, Goal, u8, usize)> {
    let pool = &pb.pool;
    let n = goal.len();
    if n + 2 > VOULUS_MAX + 1 || pb.influence.is_none() {
        return None;
    }
    let influence = |i: usize| pb.influence_mods.get(i).is_some_and(Option::is_some);
    let acceptes: Vec<usize> = (0..pool.affixes.len())
        .filter(|&i| goal.classify(pool, i as AffixIdx) == Class::Wanted(k))
        .collect();
    // le voulu n'accepte que des mods élevés
    let srcs: Vec<usize> = acceptes
        .iter()
        .map(|i| origines.get(i).copied())
        .collect::<Option<Vec<_>>>()?;
    let &o0 = srcs.first()?;
    let origine = &pool.affixes[o0];
    if srcs.iter().any(|&o| pool.affixes[o].group != origine.group) {
        return None;
    }
    // un autre voulu d'influence pourrait être retiré par l'orbe
    for j in (0..n).filter(|&j| j != k) {
        if (0..pool.affixes.len())
            .any(|i| goal.classify(pool, i as AffixIdx) == Class::Wanted(j) && influence(i))
        {
            return None;
        }
    }
    let c = cote(origine.slot);
    let o = 1 - c;
    // groupes qui ont des mods d'influence, par côté, hors objectif : (seulement des mods d'influence ?)
    let mut groupes: [BTreeMap<GroupId, (bool, bool)>; 2] = [BTreeMap::new(), BTreeMap::new()];
    for (i, a) in pool.affixes.iter().enumerate() {
        if origines.contains_key(&i) {
            continue;
        }
        let x = groupes[cote(a.slot)]
            .entry(a.group)
            .or_insert((false, true));
        x.0 |= influence(i);
        x.1 &= influence(i) && a.extra_groups.is_empty();
    }
    let choisir = |cc: usize, purs: bool| -> Vec<GroupId> {
        groupes[cc]
            .iter()
            .filter(|&(g, &(infl, pur))| {
                infl && (pur || !purs)
                    && *g != origine.group
                    && goal.group_index(*g).is_none()
                    && !groupes[1 - cc].contains_key(g)
            })
            .map(|(g, _)| *g)
            .collect()
    };
    // De l'autre côté, seulement des groupes purs (un mod ordinaire d'un groupe mixte bloquerait le
    // voulu). De son côté, tout groupe qui a un mod d'influence est interdit : un mod ordinaire d'un
    // groupe mixte l'est aussi (prudence, il n'y a pas d'autre moyen de l'écarter).
    let autres_c = choisir(c, false);
    // Le mod d'influence de l'autre côté : le groupe pur le plus lourd. Viser « n'importe lequel » (une
    // zone de plusieurs groupes) fausse le modèle : un 2e mod de la zone y serait impossible, alors
    // qu'il prend une place. Un autre mod d'influence de ce côté reste possible (un « autre ») : il
    // coûte au plus une orbe de plus, l'orbe le retirant d'abord.
    let poids_groupe = |g: GroupId| -> u32 {
        pool.affixes
            .iter()
            .filter(|a| a.group == g)
            .map(|a| a.weight)
            .sum()
    };
    let g1 = choisir(o, true)
        .into_iter()
        .max_by_key(|&g| poids_groupe(g))?;
    let premier = |g: GroupId| pool.affixes.iter().find(|a| a.group == g);
    let a1 = premier(g1)?;
    let mut voulus = goal.wanted.clone();
    voulus[k] = WantedAffix {
        group: origine.group,
        family: origine.family_id,
        max_tier: srcs.iter().map(|&i| pool.affixes[i].tier).max()?,
        nature: Default::default(),
    };
    voulus.push(WantedAffix {
        group: g1,
        family: a1.family_id,
        max_tier: u8::MAX,
        nature: Default::default(),
    });
    let mut interdits = 0u8;
    if let Some(&g2) = autres_c.first() {
        if n + 2 > VOULUS_MAX {
            return None;
        }
        voulus.push(WantedAffix {
            group: g2,
            family: premier(g2)?.family_id,
            max_tier: 0,
            nature: Default::default(),
        });
        interdits = 1 << (n + 1);
    }
    // l'interdit ne prend pas de place voulue
    let extra = match (interdits != 0, c) {
        (false, _) => (0, 0),
        (true, 0) => (1, 0),
        (true, _) => (0, 1),
    };
    // une place de l'autre côté pour le verrou d'établi
    let mut pb2 = pb.clone();
    if o == 0 {
        pb2.pool.cap_delta.0 -= 1;
    } else {
        pb2.pool.cap_delta.1 -= 1;
    }
    let mut g2 = Goal::with_extra(&pb2.pool, &voulus, extra).ok()?;
    for (i, a) in pool.affixes.iter().enumerate() {
        if a.group == g1 {
            g2.accepter(pool, n, i);
        }
    }
    if interdits != 0 {
        g2.refuser_tout(n + 1);
        for &g in &autres_c[1..] {
            g2.ajouter_zone(n + 1, g);
        }
    }
    Some((pb2, g2, interdits, c))
}

/// Plan : l'objectif de [`objectif_domine`], puis le verrou d'établi et l'Orb of Dominance.
fn plan_avec_dominance(
    pb: &PoolPoe1,
    goal: &Goal,
    prix: &BTreeMap<String, f64>,
    objet: Option<&ObjetSolveur>,
    k: usize,
    origines: &HashMap<usize, usize>,
) -> Option<PlanPoe1> {
    let pool = &pb.pool;
    let n = goal.len();
    let (pb2, g2, interdits, c) = objectif_domine(pb, goal, k, origines)?;
    let (verrou, cout_verrou) = verrou_dominance(pb, prix, c)?;
    let p_dom = *prix.get(DOMINANCE)?;
    let texte = &pool.affixes[verrou.affixe as usize].text;
    let libelle = format!("Établi : {texte}, puis {DOMINANCE} (à la fin)");
    let cout = cout_verrou + p_dom;
    // objet déjà prêt : les autres voulus, le mod d'origine seul mod d'influence de son côté, et au
    // moins un mod d'influence de l'autre côté
    let pret = objet.is_some_and(|ob| {
        let infl = |i: AffixIdx| {
            pb.influence_mods
                .get(i as usize)
                .is_some_and(Option::is_some)
        };
        let cote_de = |i: AffixIdx| cote(pool.affixes[i as usize].slot);
        (0..n).all(|j| {
            ob.mods
                .iter()
                .any(|&i| g2.classify(pool, i) == Class::Wanted(j))
        }) && ob
            .mods
            .iter()
            .all(|&i| !infl(i) || cote_de(i) != c || g2.classify(pool, i) == Class::Wanted(k))
            && ob.mods.iter().any(|&i| infl(i) && cote_de(i) != c)
    });
    let mut plan = if pret {
        plan_fini(goal, objet.expect("objet"), &libelle, cout)
    } else {
        plan_depuis(&resoudre_interdits(&pb2, &g2, prix, objet, interdits)?)
    };
    let monnaies: Vec<(&str, f64)> = verrou
        .cout
        .iter()
        .map(|(m, q)| (m.as_str(), f64::from(*q)))
        .chain([(DOMINANCE, 1.0)])
        .collect();
    ajouter_fin(
        &mut plan,
        &[(format!("Établi : {texte}"), 1.0), (DOMINANCE.into(), 1.0)],
        cout,
        &monnaies,
    );
    Some(plan)
}

/// Verrou d'établi du côté `c` (« Prefixes / Suffixes Cannot Be Changed ») le moins cher, et son coût.
fn verrou_dominance<'a>(
    pb: &'a PoolPoe1,
    prix: &BTreeMap<String, f64>,
    c: usize,
) -> Option<(&'a super::donnees::EtabliBase, f64)> {
    let pool = &pb.pool;
    let voulu = if c == 0 {
        Meta::VerrouPrefixes
    } else {
        Meta::VerrouSuffixes
    };
    pb.etabli
        .iter()
        .filter_map(|e| {
            let a = &pool.affixes[e.affixe as usize];
            (metamod(&a.id) == Some(voulu)).then(|| {
                let cout: Option<f64> = e
                    .cout
                    .iter()
                    .map(|(m, q)| prix.get(m).map(|p| p * f64::from(*q)))
                    .sum();
                (e, cout)
            })
        })
        .filter_map(|(e, c)| Some((e, c?)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

/// Objet déjà en possession, d'où le plan repart (au lieu d'un objet Normal).
#[derive(Clone, Debug, PartialEq)]
pub struct ObjetSolveur {
    pub rarete: Rarity,
    /// Mods retrouvés dans le pool (indices).
    pub mods: Vec<AffixIdx>,
    /// Mods inconnus ou artisanaux (hors metamod) : préfixes, suffixes. Ils prennent une place.
    pub inconnus: [u8; 2],
    /// Metamod d'établi présent : son texte dans le pool (voir [`textes_metamods`]).
    pub metamod: Option<String>,
    /// Mods fracturés (indices, aussi présents dans `mods`) : ils restent sur l'objet quoi qu'on fasse.
    pub fractures: Vec<AffixIdx>,
    /// Objet corrompu : seules les monnaies Tainted le touchent encore.
    pub corrompu: bool,
}

/// Plan au coût moyen minimal depuis un objet donné (`None` : objet Normal neuf).
pub fn plan_depuis_objet(
    pb: &PoolPoe1,
    goal: &Goal,
    prix: &BTreeMap<String, f64>,
    objet: Option<&ObjetSolveur>,
) -> Option<PlanPoe1> {
    let mut meilleur = resoudre_depuis(pb, goal, prix, objet).map(|s| plan_depuis(&s));
    // objet corrompu : ni Harvest ni Orb of Dominance
    if objet.is_some_and(|o| o.corrompu) {
        return meilleur;
    }
    // Changement d'élément Harvest : par voulu, l'autre élément au changement le moins cher (ou celui
    // que l'objet porte déjà), un voulu à la fois.
    let cs = conversions(pb, goal, prix);
    for k in 0..goal.len() {
        let porte = |c: &&Conversion| {
            objet.is_some_and(|o| o.mods.iter().any(|&i| c.idx.contains(&(i as usize))))
        };
        let choix = cs
            .iter()
            .filter(|c| c.k == k)
            .min_by(|a, b| porte(b).cmp(&porte(a)).then(a.cout.total_cmp(&b.cout)));
        let Some(c) = choix else { continue };
        if let Some(p) = plan_avec_conversion(pb, goal, prix, objet, c)
            && meilleur
                .as_ref()
                .is_none_or(|d| p.cout_moyen < d.cout_moyen * 0.99)
        {
            meilleur = Some(p);
        }
    }
    // Orb of Dominance : un voulu qui n'accepte que des mods élevés.
    let origines = origines_elevees(pb);
    if !origines.is_empty() {
        for k in 0..goal.len() {
            if let Some(p) = plan_avec_dominance(pb, goal, prix, objet, k, &origines)
                && meilleur
                    .as_ref()
                    .is_none_or(|d| p.cout_moyen < d.cout_moyen * 0.99)
            {
                meilleur = Some(p);
            }
        }
    }
    meilleur
}

/// Textes des metamods d'établi de la base (« Prefix Modifiers cannot be changed »…), comme dans le pool.
/// Metamod d'un mod d'établi, variantes `B` (armures) et `C` (bijoux) de la 3.30 comprises.
fn metamod(id: &str) -> Option<Meta> {
    let base = id.strip_suffix(['B', 'C']).unwrap_or(id);
    METAMODS
        .iter()
        .find(|(m, _)| *m == id || *m == base)
        .map(|(_, meta)| *meta)
}

pub fn textes_metamods(pb: &PoolPoe1) -> Vec<String> {
    pb.etabli
        .iter()
        .map(|c| &pb.pool.affixes[c.affixe as usize])
        .filter(|a| metamod(&a.id).is_some())
        .map(|a| a.text.clone())
        .collect()
}

/// Résumé d'une solution : consommation moyenne par monnaie et par action.
fn plan_depuis(sol: &Solution) -> PlanPoe1 {
    let Solution {
        m,
        g,
        politique,
        depart,
        cout_moyen,
        restes,
    } = sol;
    let (depart, cout_moyen) = (*depart, *cout_moyen);

    // Consommation moyenne par monnaie et par action, en une seule évaluation de la politique.
    let nm = m.monnaies.len();
    let fonctions: Vec<FonctionCout> = (0..nm)
        .map(|j| -> FonctionCout {
            Box::new(move |a: &Action| {
                a.conso
                    .iter()
                    .filter(|(i, _)| *i == j)
                    .map(|(_, q)| q)
                    .sum()
            })
        })
        .chain(
            (0..m.libelles.len()).map(|j| -> Box<dyn Fn(&Action) -> f64> {
                Box::new(move |a: &Action| if a.libelle == j { 1.0 } else { 0.0 })
            }),
        )
        .collect();
    let visites = g.visites(politique, depart).unwrap_or_default();
    let moyennes: Vec<f64> = fonctions
        .iter()
        .map(|f| {
            visites
                .iter()
                .enumerate()
                .filter_map(|(s, y)| g.actions.get(s)?.get(politique[s]).map(|a| y * f(a)))
                .sum()
        })
        .collect();
    let mut monnaies: Vec<Conso> = moyennes
        .iter()
        .take(nm)
        .enumerate()
        .filter(|(_, q)| **q > 1e-9)
        .map(|(j, q)| Conso {
            nom: m.monnaies[j].clone(),
            quantite: *q,
        })
        .collect();
    monnaies.sort_by(|a, b| b.quantite.total_cmp(&a.quantite));
    let mut usages: Vec<UsageAction> = moyennes
        .iter()
        .skip(nm)
        .enumerate()
        .filter(|(_, q)| **q > 1e-6)
        .map(|(j, q)| UsageAction {
            action: m.libelles[j].clone(),
            nombre: *q,
        })
        .collect();
    usages.sort_by(|a, b| b.nombre.total_cmp(&a.nombre));
    let depart_libelle = g.actions[depart]
        .get(politique[depart])
        .map(|a| m.libelles[a.libelle].clone())
        .unwrap_or_default();
    let mut sans_prix = m.sans_prix.clone();
    sans_prix.sort();
    let (etapes, relances) = etapes(m, g, politique, restes, &visites);
    let actions_moyennes: f64 = visites.iter().take(politique.len()).sum();
    let simulation = simuler_plan(g, politique, depart, actions_moyennes, 0x5EED_A06E);
    let stock = m.stock.as_ref().and_then(|st| {
        bilan_stock(
            g,
            politique,
            depart,
            actions_moyennes,
            0x5EED_A06E,
            &m.monnaies,
            st,
        )
    });
    PlanPoe1 {
        cout_moyen,
        depart: depart_libelle,
        actions: usages,
        monnaies,
        sans_prix,
        etapes,
        racine: depart,
        relances,
        simulation,
        stock,
    }
}

/// Tire une issue dans une loi `(cible, probabilité)` (probabilités ramenées à leur somme).
fn tirer_issue(loi: &[(usize, f64)], rng: &mut SmallRng) -> Option<usize> {
    let total: f64 = loi.iter().map(|(_, p)| p).sum();
    if total.is_nan() || total <= 0.0 {
        return None;
    }
    let mut x = rng.random::<f64>() * total;
    for &(t, p) in loi {
        if x < p {
            return Some(t);
        }
        x -= p;
    }
    loi.last().map(|(t, _)| *t)
}

/// Suit la politique sur le graphe du solveur (le modèle dont sort le coût moyen), craft après
/// craft, et relève la dispersion du coût. Le nombre de crafts s'adapte à la longueur moyenne d'un
/// craft (`actions_moyennes`), pour un temps de calcul borné.
fn simuler_plan(
    g: &Graphe,
    politique: &[usize],
    depart: usize,
    actions_moyennes: f64,
    graine: u64,
) -> Option<SimulationPoe1> {
    if !actions_moyennes.is_finite() || actions_moyennes <= 0.0 {
        return None;
    }
    let crafts = (ACTIONS_SIMULEES / actions_moyennes).clamp(CRAFTS_MIN, CRAFTS_MAX) as u64;
    // Plafond par craft : bien au-delà de la longueur moyenne (queue de la loi géométrique).
    let plafond = (actions_moyennes * 60.0).max(1_000.0) as u64;
    let mut rng = SmallRng::seed_from_u64(graine);
    let mut couts: Vec<f64> = Vec::with_capacity(crafts as usize);
    let mut interrompus = 0u64;
    'crafts: for _ in 0..crafts {
        let (mut s, mut cout) = (depart, 0.0);
        for _ in 0..plafond {
            let acts = &g.actions[s];
            // Un état sans action est l'objet fini.
            if acts.is_empty() {
                couts.push(cout);
                continue 'crafts;
            }
            let Some(a) = acts.get(politique[s]) else {
                interrompus += 1;
                continue 'crafts;
            };
            cout += a.cout;
            let suivant = match &a.issue {
                Issue::Succes => {
                    couts.push(cout);
                    continue 'crafts;
                }
                Issue::Noeud(h) => tirer_issue(&g.noeuds[*h], &mut rng),
                Issue::Etats(l) => tirer_issue(l, &mut rng),
            };
            match suivant {
                Some(t) => s = t,
                None => {
                    interrompus += 1;
                    continue 'crafts;
                }
            }
        }
        interrompus += 1;
    }
    if couts.is_empty() {
        return None;
    }
    couts.sort_by(f64::total_cmp);
    let n = couts.len();
    let moyenne = couts.iter().sum::<f64>() / n as f64;
    let rang = |q: f64| couts[((q * (n - 1) as f64).round() as usize).min(n - 1)];
    let quantiles = (0..=QUANTILES)
        .map(|i| rang(i as f64 / QUANTILES as f64))
        .collect();
    Some(SimulationPoe1 {
        essais: n as u64,
        interrompus,
        moyenne,
        mediane: rang(0.5),
        p90: rang(0.9),
        p99: rang(0.99),
        quantiles,
    })
}

/// Mode « Je n'ai que… » : suit la politique comme [`simuler_plan`] (mêmes crafts pour une même
/// graine) en comptant ce que chaque craft consomme, et le compare au stock du joueur.
fn bilan_stock(
    g: &Graphe,
    politique: &[usize],
    depart: usize,
    actions_moyennes: f64,
    graine: u64,
    monnaies: &[String],
    stock: &BTreeMap<String, u32>,
) -> Option<crate::forge::stock::BilanStock> {
    use crate::forge::stock::{BilanStock, LigneStock};
    if !actions_moyennes.is_finite() || actions_moyennes <= 0.0 {
        return None;
    }
    let crafts = (ACTIONS_SIMULEES / actions_moyennes).clamp(CRAFTS_MIN, CRAFTS_MAX) as u64;
    let plafond = (actions_moyennes * 60.0).max(1_000.0) as u64;
    let mut rng = SmallRng::seed_from_u64(graine);
    let n = monnaies.len();
    // (consommation par monnaie, craft fini)
    let mut essais: Vec<(Vec<f64>, bool)> = Vec::with_capacity(crafts as usize);
    'crafts: for _ in 0..crafts {
        let (mut s, mut conso) = (depart, vec![0.0f64; n]);
        for _ in 0..plafond {
            let acts = &g.actions[s];
            if acts.is_empty() {
                essais.push((conso, true));
                continue 'crafts;
            }
            let Some(a) = acts.get(politique[s]) else {
                essais.push((conso, false));
                continue 'crafts;
            };
            for &(i, q) in &a.conso {
                conso[i] += q;
            }
            let suivant = match &a.issue {
                Issue::Succes => {
                    essais.push((conso, true));
                    continue 'crafts;
                }
                Issue::Noeud(h) => tirer_issue(&g.noeuds[*h], &mut rng),
                Issue::Etats(l) => tirer_issue(l, &mut rng),
            };
            match suivant {
                Some(t) => s = t,
                None => {
                    essais.push((conso, false));
                    continue 'crafts;
                }
            }
        }
        essais.push((conso, false));
    }
    let total = essais.len().max(1) as f64;
    let limite: Vec<Option<f64>> = monnaies
        .iter()
        .map(|m| stock.get(m).map(|&q| f64::from(q)))
        .collect();
    let suffit = |c: &[f64]| {
        c.iter()
            .zip(&limite)
            .all(|(q, l)| l.is_none_or(|l| *q <= l + 1e-9))
    };
    let reussis = essais.iter().filter(|(c, f)| *f && suffit(c)).count();
    let finis: Vec<&Vec<f64>> = essais.iter().filter(|(_, f)| *f).map(|(c, _)| c).collect();
    if finis.is_empty() {
        return None;
    }
    let mut lignes: Vec<LigneStock> = (0..n)
        .filter_map(|j| {
            let mut q: Vec<f64> = finis.iter().map(|c| c[j]).collect();
            if q.iter().all(|&x| x <= 0.0) {
                return None;
            }
            q.sort_by(f64::total_cmp);
            let moyenne = q.iter().sum::<f64>() / q.len() as f64;
            let p90 = q[((q.len() - 1) as f64 * 0.9).round() as usize].ceil() as u32;
            let manque = match limite[j] {
                Some(l) => essais.iter().filter(|(c, _)| c[j] > l + 1e-9).count() as f64 / total,
                None => 0.0,
            };
            Some(LigneStock {
                id: monnaies[j].clone(),
                nom: monnaies[j].clone(),
                stock: stock.get(&monnaies[j]).copied(),
                moyenne,
                p90,
                manque,
            })
        })
        .collect();
    lignes.sort_by(|a, b| {
        b.manque
            .total_cmp(&a.manque)
            .then(b.moyenne.total_cmp(&a.moyenne))
    });
    let inutilisees = stock
        .iter()
        .filter(|(nom, q)| **q > 0 && !lignes.iter().any(|l| &l.id == *nom))
        .map(|(nom, _)| nom.clone())
        .collect();
    Some(BilanStock {
        chance: reussis as f64 / total,
        essais: essais.len() as u64,
        lignes,
        ecartees: Vec::new(),
        inutilisees,
        plans_compares: 1,
    })
}

/// Situations les plus fréquentes sous la politique, avec l'action conseillée.
fn etapes(
    m: &Modele,
    g: &Graphe,
    politique: &[usize],
    restes: &[f64],
    visites: &[f64],
) -> (Vec<EtapePlan>, Vec<IssuesPlan>) {
    let indices = |masque: u8| -> Vec<usize> {
        (0..m.goal.len())
            .filter(|k| masque & !m.interdits & (1 << k) != 0)
            .collect()
    };
    // un mod « interdit » est montré comme un autre mod de son côté
    let interdits_cote = |e: &Etat, c: usize| -> u8 {
        (0..m.goal.len())
            .filter(|&k| e.bloques & m.interdits & (1 << k) != 0 && m.cotes[k] == c)
            .count() as u8
    };
    let mut sortie: Vec<EtapePlan> = visites
        .iter()
        .enumerate()
        .filter(|(_, y)| **y >= PASSAGES_MIN)
        .filter_map(|(s, y)| {
            let a = g.actions.get(s)?.get(politique[s])?;
            let e = m.etats[s];
            Some(EtapePlan {
                rarete: match e.rarete {
                    Rarete::Normal => "Normal",
                    Rarete::Magique => "Magique",
                    Rarete::Rare => "Rare",
                }
                .to_string(),
                voulus: indices(e.bons),
                mauvais_tiers: indices(e.bloques),
                brins: NIVEAUX_BRINS[usize::from(e.brins)],
                autres_prefixes: e.autres[0] + interdits_cote(&e, 0),
                autres_suffixes: e.autres[1] + interdits_cote(&e, 1),
                metamod: m
                    .metamods
                    .iter()
                    .find(|(meta, _, _)| *meta == e.meta)
                    .map(|(_, texte, _)| texte.clone()),
                voulus_fractures: indices(
                    (e.fx.bons | e.fx.bloques) & !(m.fixe.bons | m.fixe.bloques),
                ),
                autres_fractures: (0..2).map(|c| e.fx.autres[c] - m.fixe.autres[c]).sum(),
                action: m.libelles[a.libelle].clone(),
                reste: restes[s],
                passages: *y,
                id: s,
                cout: a.cout,
                relance: None,
                issues: IssuesPlan::default(),
            })
        })
        .collect();
    sortie.sort_by(|a, b| b.passages.total_cmp(&a.passages));
    sortie.truncate(ETAPES_MAX);

    // Issues, vers les situations gardées ; une loi de relance n'est écrite qu'une fois.
    let gardes: HashSet<usize> = sortie.iter().map(|e| e.id).collect();
    let mut relances = Vec::new();
    let mut index_relances: HashMap<usize, usize> = HashMap::new();
    for e in &mut sortie {
        let a = &g.actions[e.id][politique[e.id]];
        match &a.issue {
            Issue::Succes => {
                e.issues = issues(m, &[], &gardes);
                e.issues.branches.push(BranchePlan {
                    vers: None,
                    probabilite: 1.0,
                });
            }
            Issue::Etats(l) => e.issues = issues(m, l, &gardes),
            Issue::Noeud(h) => {
                let i = *index_relances.entry(*h).or_insert_with(|| {
                    relances.push(issues(m, &g.noeuds[*h], &gardes));
                    relances.len() - 1
                });
                e.relance = Some(i);
            }
        }
    }
    (sortie, relances)
}

/// Loi d'issues fusionnée par situation d'arrivée (les états au but deviennent « objet fini »),
/// des plus probables aux moins probables ; les situations hors de `gardes` sont regroupées.
fn issues(m: &Modele, loi: &[(usize, f64)], gardes: &HashSet<usize>) -> IssuesPlan {
    let mut fusion: BTreeMap<Option<usize>, f64> = BTreeMap::new();
    let mut sortie = IssuesPlan::default();
    for &(t, p) in loi {
        if m.reussi(&m.etats[t]) {
            *fusion.entry(None).or_default() += p;
        } else if gardes.contains(&t) {
            *fusion.entry(Some(t)).or_default() += p;
        } else {
            sortie.autres_issues += p;
            sortie.nombre_autres += 1;
        }
    }
    sortie.branches = fusion
        .into_iter()
        .map(|(vers, probabilite)| BranchePlan { vers, probabilite })
        .collect();
    sortie
        .branches
        .sort_by(|a, b| b.probabilite.total_cmp(&a.probabilite));
    sortie
}

#[cfg(test)]
fn resoudre<'a>(
    pb: &PoolPoe1,
    goal: &'a Goal,
    prix: &'a BTreeMap<String, f64>,
) -> Option<Solution<'a>> {
    resoudre_depuis(pb, goal, prix, None)
}

fn resoudre_depuis<'a>(
    pb: &PoolPoe1,
    goal: &'a Goal,
    prix: &'a BTreeMap<String, f64>,
    objet: Option<&ObjetSolveur>,
) -> Option<Solution<'a>> {
    resoudre_interdits(pb, goal, prix, objet, 0)
}

/// `interdits` : voulus qui ne doivent pas être sur l'objet fini (voir `Modele::interdits`).
fn resoudre_interdits<'a>(
    pb: &PoolPoe1,
    goal: &'a Goal,
    prix: &'a BTreeMap<String, f64>,
    objet: Option<&ObjetSolveur>,
    interdits: u8,
) -> Option<Solution<'a>> {
    let pool = &pb.pool;
    let ilvl = pb.ilvl;
    let n = goal.len();
    if n == 0 || n > VOULUS_MAX {
        return None;
    }
    let cotes: Vec<usize> = goal.slots.iter().map(|s| cote(*s)).collect();
    let (mp, ms) = pool.cap(Rarity::Magic);
    let (rp, rs) = pool.cap(Rarity::Rare);

    // Mods fracturés : un voulu bloqué par un mod fracturé rend l'objectif impossible.
    let mut fixe = Etat::vide(Rarete::Normal);
    for &i in objet.map(|o| o.fractures.as_slice()).unwrap_or_default() {
        classer(goal, &cotes, pool, i, &mut fixe)?;
    }
    if fixe.bloques != 0 {
        return None;
    }
    fixe.fx = Fx {
        bons: fixe.bons,
        bloques: fixe.bloques,
        autres: fixe.autres,
    };
    let essences = pb
        .essences
        .iter()
        .filter_map(|e| match goal.classify(pool, e.affixe) {
            // Le groupe d'un mod fracturé est déjà pris : l'Essence n'y peut rien.
            Class::Wanted(k) if fixe.bons & (1 << k) == 0 => {
                Some((e.essence.nom.clone(), k, e.essence.sur_rare, e.affixe))
            }
            _ => None,
        })
        .collect();
    let cout_etabli = |cout: &[(String, u32)]| -> Option<f64> {
        cout.iter()
            .map(|(n, q)| prix.get(n).map(|p| p * f64::from(*q)))
            .sum()
    };
    let mut finitions: Vec<Option<(String, CoutEtabli, f64)>> = vec![None; n];
    let mut multimod = None;
    let mut metamods = Vec::new();
    for c in &pb.etabli {
        let a = &pool.affixes[c.affixe as usize];
        if a.id == MULTIMOD {
            multimod = Some((a.text.clone(), c.cout.clone()));
            continue;
        }
        if let Some(meta) = metamod(&a.id) {
            metamods.push((meta, a.text.clone(), c.cout.clone()));
            continue;
        }
        if let Class::Wanted(k) = goal.classify(pool, c.affixe)
            && cote(a.slot) == cotes[k]
        {
            let prix_c = cout_etabli(&c.cout).unwrap_or(f64::INFINITY);
            if finitions[k].as_ref().is_none_or(|f| prix_c < f.2) {
                finitions[k] = Some((a.text.clone(), c.cout.clone(), prix_c));
            }
        }
    }
    metamods.sort_by_key(|a| a.0);

    let mut tirages = vec![
        tirage(pool, goal, ilvl, 0),
        tirage(pool, goal, ilvl, TAG_ATTAQUE),
        tirage(pool, goal, ilvl, TAG_SORT),
    ];
    // Fossiles : la meilleure combinaison par taille de Chaotic Resonator (celle des méthodes de spam).
    let mut fossiles = Vec::new();
    let tous = &super::donnees::donnees().ok()?.fossiles;
    for (fs, p, force, _) in meilleurs_fossiles(pb, goal, tous, prix) {
        let mut depart = fixe;
        depart.rarete = Rarete::Rare;
        if let Some(i) = force {
            classer(goal, &cotes, &p, i, &mut depart)?;
            if depart.bloques != 0 {
                continue;
            }
        }
        let noms: Vec<&str> = fs.iter().map(|f| f.nom.as_str()).collect();
        let reso = RESONATEURS[fs.len() - 1];
        tirages.push(tirage(&p, goal, ilvl, 0));
        fossiles.push(FossileSolveur {
            libelle: format!("{} ({reso})", noms.join(" + ")),
            monnaies: noms
                .iter()
                .map(|n| n.to_string())
                .chain([reso.to_string()])
                .collect(),
            variante: tirages.len() - 1,
            depart,
            force,
            pool: p,
        });
    }

    // Mods voilés, par côté et par groupe, pour le dévoilement.
    let mut groupes_voiles: [BTreeMap<GroupId, GroupeVoile>; 2] =
        [BTreeMap::new(), BTreeMap::new()];
    for &(i, w) in &pb.mods_voiles {
        let a = &pool.affixes[i as usize];
        if w == 0 || a.req_ilvl > ilvl {
            continue;
        }
        let c = cote(a.slot);
        let g = groupes_voiles[c].entry(a.group).or_insert(GroupeVoile {
            poids: 0.0,
            voulus: Vec::new(),
            exclu: 0,
        });
        let w = f64::from(w);
        g.poids += w;
        match goal.classify(pool, i) {
            Class::Wanted(k) if c == cotes[k] => {
                g.exclu |= 1 << k;
                match g.voulus.iter_mut().find(|x| x.0 == k) {
                    Some(x) => x.1 += w,
                    None => g.voulus.push((k, w)),
                }
            }
            Class::Wanted(k) | Class::Blocked(k) => g.exclu |= 1 << k,
            Class::Other => {}
        }
    }
    let voulus_voiles = groupes_voiles
        .iter()
        .flat_map(|m| m.values())
        .flat_map(|g| g.voulus.iter())
        .fold(0u8, |m, &(k, _)| m | (1 << k))
        & !fixe.bons;
    let voiles = groupes_voiles.map(|m| m.into_values().collect());

    // Harvest : seulement les étiquettes portées par un voulu (bon tier, bon côté).
    let etiquettes_voulues = pool
        .affixes
        .iter()
        .enumerate()
        .filter(|(i, a)| {
            matches!(goal.classify(pool, *i as AffixIdx), Class::Wanted(k) if cote(a.slot) == cotes[k])
        })
        .fold(0u64, |m, (_, a)| m | a.tags);
    let mut recoltes = Vec::new();
    for (augment, liste) in [(false, &RECOLTES[..]), (true, &AUGMENTS[..])] {
        for &(tag, lifeforce, quantite) in liste {
            let requis = super::donnees::bit_etiquette(tag);
            if requis == 0 || etiquettes_voulues & requis == 0 {
                continue;
            }
            tirages.push(tirage_requis(pool, goal, ilvl, 0, requis, &[]));
            let genre = if augment { "Augment" } else { "Reforge" };
            recoltes.push(Recolte {
                libelle: format!("Harvest : {genre} {tag}"),
                lifeforce,
                quantite,
                variante: tirages.len() - 1,
                augment,
                requis,
                influence: false,
            });
        }
    }

    // Harvest « Reforge an Influenced Rare item with random modifiers, including an Influence
    // modifier » : objet déjà influencé, un mod d'influence garanti ; seulement si un voulu en est un.
    let voulu_influence = pool.affixes.iter().enumerate().any(|(i, a)| {
        matches!(goal.classify(pool, i as AffixIdx), Class::Wanted(k) if cote(a.slot) == cotes[k])
            && pb.influence_mods.get(i).is_some_and(Option::is_some)
    });
    if pb.influence.is_some() && !pb.sans_influence && voulu_influence {
        let hors_influence: Vec<bool> = pb.influence_mods.iter().map(Option::is_none).collect();
        tirages.push(tirage_requis(pool, goal, ilvl, 0, 0, &hors_influence));
        recoltes.push(Recolte {
            libelle: "Harvest : Reforge Influence".into(),
            lifeforce: PRIMAL,
            quantite: REFORGE_INFLUENCE,
            variante: tirages.len() - 1,
            augment: false,
            requis: 0,
            influence: true,
        });
    }

    // Monnaies Foulborn : la moitié basse des tiers de chaque famille ne sort plus.
    let masque_foul = super::donnees::masque_foulborn(pb);
    let foulborn = tirages.len();
    for interdit in [0, TAG_ATTAQUE, TAG_SORT] {
        tirages.push(tirage_requis(pool, goal, ilvl, interdit, 0, &masque_foul));
    }
    // Objet parti sans influence : tirages de l'Exalted Orb de l'influence (ses mods seulement), puis
    // une version sans les mods de l'influence de chaque tirage, pour l'objet tant qu'il est pur.
    let mut pur_de: Vec<usize> = (0..tirages.len()).collect();
    let influence_seule = match pb.influence.as_deref() {
        Some(inf) if pb.sans_influence && !inf.contains('+') => {
            let hors: Vec<bool> = pb
                .influence_mods
                .iter()
                .map(|x| x.as_deref() != Some(inf))
                .collect();
            let de_l_influence: Vec<bool> = pb.influence_mods.iter().map(Option::is_some).collect();
            let ou = |a: &[bool], b: &[bool]| -> Vec<bool> {
                (0..a.len().max(b.len()))
                    .map(|i| {
                        a.get(i).copied().unwrap_or(false) || b.get(i).copied().unwrap_or(false)
                    })
                    .collect()
            };
            // Recette de chaque tirage déjà fait : (pool de fossiles, interdit, requis, Foulborn).
            let mut recettes: Vec<(Option<usize>, u64, u64, bool)> = vec![
                (None, 0, 0, false),
                (None, TAG_ATTAQUE, 0, false),
                (None, TAG_SORT, 0, false),
            ];
            recettes.resize(tirages.len(), (None, 0, 0, false));
            for (j, f) in fossiles.iter().enumerate() {
                recettes[f.variante] = (Some(j), 0, 0, false);
            }
            for r in &recoltes {
                recettes[r.variante] = (None, 0, r.requis, false);
            }
            for (k, interdit) in [0, TAG_ATTAQUE, TAG_SORT].into_iter().enumerate() {
                recettes[foulborn + k] = (None, interdit, 0, true);
            }
            for (v, (fossile, interdit, requis, foul)) in recettes.into_iter().enumerate() {
                let p = fossile.map_or(pool, |j| &fossiles[j].pool);
                let masque = if foul {
                    ou(&de_l_influence, &masque_foul)
                } else {
                    de_l_influence.clone()
                };
                tirages.push(tirage_requis(p, goal, ilvl, interdit, requis, &masque));
                pur_de[v] = tirages.len() - 1;
            }
            let debut = tirages.len();
            for interdit in [0, TAG_ATTAQUE, TAG_SORT] {
                let mut t = tirage_requis(pool, goal, ilvl, interdit, 0, &hors);
                t.independant = true;
                tirages.push(t);
            }
            Some((exalted_influence(inf), debut))
        }
        _ => None,
    };
    // Les tirages ajoutés ci-dessus servent tels quels.
    let deja = pur_de.len();
    pur_de.extend(deja..tirages.len());

    // Memory Strands : pour chaque rang jusqu'à celui de départ, les tirages des monnaies qui
    // relancent des mods, tiers bas coupés. Recette : (tirage, interdit, masque de départ,
    // indépendant).
    let niveau0 = niveau_brins(pb.brins);
    let mut brins_de: Vec<Vec<usize>> = vec![(0..tirages.len()).collect()];
    if niveau0 > 0 {
        let de_l_influence: Vec<bool> = pb.influence_mods.iter().map(Option::is_some).collect();
        let ou = |a: &[bool], b: &[bool]| -> Vec<bool> {
            (0..a.len().max(b.len()))
                .map(|i| a.get(i).copied().unwrap_or(false) || b.get(i).copied().unwrap_or(false))
                .collect()
        };
        let aucun = vec![false; pool.affixes.len()];
        let mut recettes: Vec<(usize, u64, Vec<bool>, bool)> = Vec::new();
        for (k, interdit) in [0, TAG_ATTAQUE, TAG_SORT].into_iter().enumerate() {
            recettes.push((k, interdit, aucun.clone(), false));
            recettes.push((foulborn + k, interdit, masque_foul.clone(), false));
            if influence_seule.is_some() {
                recettes.push((pur_de[k], interdit, de_l_influence.clone(), false));
                recettes.push((
                    pur_de[foulborn + k],
                    interdit,
                    ou(&de_l_influence, &masque_foul),
                    false,
                ));
            }
        }
        if let Some((_, debut)) = &influence_seule {
            let hors: Vec<bool> = pb
                .influence_mods
                .iter()
                .map(|x| x.as_deref() != pb.influence.as_deref())
                .collect();
            for (k, interdit) in [0, TAG_ATTAQUE, TAG_SORT].into_iter().enumerate() {
                recettes.push((debut + k, interdit, hors.clone(), true));
            }
        }
        let n_base = tirages.len();
        for l in 1..=niveau0 {
            // coupe au milieu du palier (les Strands y sont réparties uniformément)
            let bas = NIVEAUX_BRINS[usize::from(l)];
            let haut = NIVEAUX_BRINS.get(usize::from(l) + 1).map_or(bas, |h| h - 1);
            let coupe = super::donnees::masque_brins(pb, bas + (haut - bas) / 2);
            let mut table: Vec<usize> = (0..n_base).collect();
            for (v, interdit, masque, independant) in &recettes {
                let mut t = tirage_requis(pool, goal, ilvl, *interdit, 0, &ou(masque, &coupe));
                t.independant = *independant;
                tirages.push(t);
                table[*v] = tirages.len() - 1;
            }
            brins_de.push(table);
        }
    }

    // Bêtes « Add a Mod to a … Item » des influences demandées.
    let betes_influence = pb
        .influence
        .as_deref()
        .map(|inf| {
            inf.split('+')
                .filter_map(|i| BETES_INFLUENCE.iter().find(|b| b.0 == i))
                .map(|&(i, bete)| {
                    (
                        format!("Bestiaire : Add a Mod to a {i} Item ({bete})"),
                        bete,
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    let mut m = Modele {
        goal,
        complet: ((1u16 << n) - 1) as u8 & !interdits,
        fractures_exiges: goal
            .wanted
            .iter()
            .enumerate()
            .filter(|(_, w)| w.nature == crate::forge::Nature::Fracture)
            .fold(0u8, |acc, (k, _)| acc | 1 << k),
        interdits,
        cotes,
        cap_magique: [mp, ms],
        cap_rare: [rp, rs],
        mods_rare: super::calcul::loi_rare(pool),
        magique_seulement: pool.magique_seulement,
        tirages,
        fossiles,
        prix,
        stock: pb.stock.clone(),
        essences,
        metamods,
        multimod,
        finitions: finitions
            .into_iter()
            .map(|f| f.map(|(t, c, _)| (t, c)))
            .collect(),
        fixe,
        eldritch: pb.eldritch.filter(|_| pb.influence.is_none()).map(cote),
        voiles,
        voulus_voiles,
        recoltes,
        // pas sur un objet parti sans influence (ses tirages purs ne sont pas faits)
        probable: (prix.contains_key(WILD) && !pool.magique_seulement && !pb.sans_influence)
            .then(|| (pool.clone(), ilvl)),
        tirages_probables: HashMap::new(),
        cache_voiles: RefCell::new(HashMap::new()),
        foulborn,
        influence_seule,
        pur_de,
        pur_courant: false,
        fx_courant: Fx::default(),
        imp_courant: None,
        brins_courant: 0,
        coupe: std::cell::Cell::new(true),
        brins_de,
        noeuds_brins: HashMap::new(),
        noeuds_teintes: HashMap::new(),
        betes_influence,
        etats: Vec::new(),
        index: HashMap::new(),
        noeuds: Vec::new(),
        index_noeuds: HashMap::new(),
        libelles: Vec::new(),
        index_libelles: HashMap::new(),
        monnaies: Vec::new(),
        index_monnaies: HashMap::new(),
        sans_prix: Vec::new(),
    };

    // Exploration des états atteignables depuis l'objet de départ.
    let mut a_visiter = Vec::new();
    let pur = m.influence_seule.is_some();
    let depart = match objet {
        None => {
            let mut e = Etat::vide(Rarete::Normal);
            e.pur = pur;
            e.brins = niveau0;
            m.etat(e, &mut a_visiter)
        }
        Some(o) => {
            let mut e = m.etat_objet(pool, o)?;
            e.pur = pur;
            e.brins = niveau0;
            if m.reussi(&e) {
                return None;
            }
            m.etat(e, &mut a_visiter)
        }
    };
    let mut actions: Vec<Vec<Action>> = Vec::new();
    while let Some(i) = a_visiter.pop() {
        let acts = m.actions(i, &mut a_visiter);
        if actions.len() <= i {
            actions.resize(i + 1, Vec::new());
        }
        actions[i] = acts;
    }
    actions.resize(m.etats.len(), Vec::new());
    let g = Graphe {
        actions,
        noeuds: std::mem::take(&mut m.noeuds),
    };

    // Itération de politique sur les nœuds de relance. La première politique est celle d'une valeur
    // de relance fixe `borne` : on la relève tant que cette politique n'atteint pas l'objectif.
    let ns = m.etats.len();
    let mut v = vec![0.0; ns];
    let mut politique = vec![0usize; ns];
    let mut borne = 1e3;
    // Première politique qui aboutit : celle d'une valeur de relance fixe `borne`, relevée au besoin.
    let (mut vals, mut x) = loop {
        if borne > 1e12 {
            return None;
        }
        let x0 = vec![borne; g.noeuds.len()];
        g.valeurs(&x0, &mut v, &mut politique, 300);
        g.reparer(&mut politique, &v, &x0);
        if let Some(r) = g.evaluer(&politique, &[&|a: &Action| a.cout]) {
            break r.into_iter().next()?;
        }
        borne *= 4.0;
    };
    // Itération de politique : meilleure action de chaque état au vu des valeurs exactes de la
    // politique en cours, puis nouvelle évaluation, jusqu'à stabilité.
    for _ in 0..200 {
        let avant = politique.clone();
        if !g.ameliorer(&vals, &x, &mut politique) {
            break;
        }
        let eval = |p: &[usize]| {
            g.evaluer(p, &[&|a: &Action| a.cout])
                .and_then(|r| r.into_iter().next())
        };
        // une action ex aequo peut fermer un cycle qui n'aboutit pas : on le défait
        let r = eval(&politique).or_else(|| {
            g.reparer(&mut politique, &vals, &x);
            eval(&politique)
        });
        match r {
            Some(r) => (vals, x) = r,
            // politique qui n'aboutit plus (cycle sans coût entre actions ex aequo) : on garde la
            // dernière qui aboutit
            None => {
                politique = avant;
                break;
            }
        }
    }
    let cout_moyen = vals[depart];
    if !cout_moyen.is_finite() || cout_moyen >= 1e8 {
        return None;
    }
    Some(Solution {
        m,
        g,
        politique,
        depart,
        cout_moyen,
        restes: vals,
    })
}

#[cfg(test)]
mod tests {
    use rand::rngs::SmallRng;
    use rand::{Rng, SeedableRng};

    use super::*;
    use crate::forge::WantedAffix;
    use crate::poe1::forge::calcul::chance_rare;
    use crate::poe1::forge::donnees::construire_pool;

    /// Glorious Plate.
    const ARMURE: &str = "Metadata/Items/Armours/BodyArmours/BodyStr17";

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

    fn prix(liste: &[(&str, f64)]) -> BTreeMap<String, f64> {
        liste.iter().map(|(n, p)| (n.to_string(), *p)).collect()
    }

    /// Cote du 14/11/2026 (ligue en cours), arrondie.
    fn cote_marche() -> BTreeMap<String, f64> {
        prix(&[
            (CHAOS, 1.0),
            (ALCHEMY, 0.03),
            (TRANSMUTATION, 0.03),
            (ALTERATION, 0.07),
            (AUGMENTATION, 0.04),
            (REGAL, 0.35),
            (EXALTED, 0.45),
            (ANNULMENT, 3.0),
            (SCOURING, 0.78),
            ("Divine Orb", 90.0),
            ("Orb of Chance", 0.4),
            ("Vaal Orb", 0.58),
            ("Screaming Essence of Greed", 1.13),
            ("Screaming Essence of Anger", 1.03),
            ("Screaming Essence of Hatred", 0.85),
        ])
    }

    /// Objet exact pour la simulation.
    #[derive(Clone)]
    struct Objet {
        rarete: Rarete,
        mods: Vec<u16>,
        meta: Meta,
        /// Objet encore sans influence (voir `Etat::pur`).
        pur: bool,
    }

    /// Copie du pool où les affixes marqués ne sortent plus (poids nul).
    fn masquer(pool: &AffixPool, masque: &[bool]) -> AffixPool {
        let mut p = pool.clone();
        for (a, &m) in p.affixes.iter_mut().zip(masque) {
            if m {
                a.weight = 0;
            }
        }
        p
    }

    fn abstrait(m: &Modele, pool: &AffixPool, o: &Objet) -> Etat {
        let mut e = Etat::vide(o.rarete);
        e.meta = o.meta;
        e.pur = o.pur;
        for &i in &o.mods {
            classer(m.goal, &m.cotes, pool, i, &mut e);
        }
        e
    }

    /// État abstrait avec les mods fracturés (`fixes`) et l'empreinte gardée.
    fn abstrait_complet(
        m: &Modele,
        pool: &AffixPool,
        o: &Objet,
        fixes: &[u16],
        empreinte: Option<&Objet>,
    ) -> Etat {
        let mut e = abstrait(m, pool, o);
        let f = abstrait(
            m,
            pool,
            &Objet {
                rarete: Rarete::Normal,
                mods: fixes.to_vec(),
                meta: Meta::Aucun,
                pur: false,
            },
        );
        e.fx = Fx {
            bons: f.bons,
            bloques: f.bloques,
            autres: f.autres,
        };
        e.imp = empreinte.map(|x| {
            let a = abstrait(m, pool, x);
            Empreinte {
                bons: a.bons,
                bloques: a.bloques,
                autres: a.autres,
                pur: x.pur,
            }
        });
        e
    }

    /// Ajoute un mod tiré sur le moteur exact (un mod par groupe, plafond par côté, tags interdits).
    fn ajouter(
        pool: &AffixPool,
        ilvl: u8,
        o: &mut Objet,
        cap: [u8; 2],
        interdit: u64,
        rng: &mut SmallRng,
    ) {
        ajouter_cote(pool, ilvl, o, cap, interdit, None, 0, rng);
    }

    fn interdit(meta: Meta) -> u64 {
        match meta {
            Meta::SansAttaque => TAG_ATTAQUE,
            Meta::SansSort => TAG_SORT,
            _ => 0,
        }
    }
    /// Même chose, limité à un côté (`seul`) et aux mods d'une étiquette `requis` (0 : tous).
    #[allow(clippy::too_many_arguments)]
    /// Même chose, limité à un côté (`seul`).
    fn ajouter_cote(
        pool: &AffixPool,
        ilvl: u8,
        o: &mut Objet,
        mut cap: [u8; 2],
        interdit: u64,
        seul: Option<usize>,
        requis: u64,
        rng: &mut SmallRng,
    ) {
        if let Some(s) = seul {
            cap[1 - s] = 0;
        }
        let mut n = [0u8; 2];
        for &i in &o.mods {
            n[cote(pool.affixes[i as usize].slot)] += 1;
        }
        if let Some(c) = o.meta.cote() {
            n[c] += 1;
        }
        let ok = |j: usize| {
            let a = &pool.affixes[j];
            a.weight > 0
                && a.req_ilvl <= ilvl
                && a.tags & interdit == 0
                && (requis == 0 || a.tags & requis != 0)
                && n[cote(a.slot)] < cap[cote(a.slot)]
                && !o
                    .mods
                    .iter()
                    .any(|&i| pool.affixes[i as usize].conflicts(a))
        };
        let total: u64 = (0..pool.affixes.len())
            .filter(|&j| ok(j))
            .map(|j| u64::from(pool.affixes[j].weight))
            .sum();
        if total == 0 {
            return;
        }
        let mut x = rng.random_range(0..total);
        for j in (0..pool.affixes.len()).filter(|&j| ok(j)) {
            let w = u64::from(pool.affixes[j].weight);
            if x < w {
                o.mods.push(j as u16);
                return;
            }
            x -= w;
        }
    }

    /// Nombre de mods de chaque côté (metamod compris).
    fn compte(pool: &AffixPool, o: &Objet) -> [u8; 2] {
        let mut n = [0u8; 2];
        for &i in &o.mods {
            n[cote(pool.affixes[i as usize].slot)] += 1;
        }
        if let Some(c) = o.meta.cote() {
            n[c] += 1;
        }
        n
    }

    /// Côté du mod voilé : au hasard parmi les côtés ouverts (`None` : objet plein).
    fn cote_voile(pool: &AffixPool, o: &Objet, cap: [u8; 2], rng: &mut SmallRng) -> Option<usize> {
        let n = compte(pool, o);
        let ouverts: Vec<usize> = (0..2).filter(|&c| n[c] < cap[c]).collect();
        match ouverts.len() {
            0 => None,
            k => Some(ouverts[rng.random_range(0..k)]),
        }
    }

    /// Dévoilement exact : trois mods voilés proposés du côté `c` (un par groupe, hors groupes de
    /// l'objet), on prend le premier voulu à un bon tier, sinon un autre mod, sinon le premier proposé.
    fn devoiler_exact(m: &Modele, pb: &PoolPoe1, o: &mut Objet, c: usize, rng: &mut SmallRng) {
        let pool = &pb.pool;
        let mut candidats: Vec<(u16, u32)> = pb
            .mods_voiles
            .iter()
            .copied()
            .filter(|&(i, w)| {
                let a = &pool.affixes[i as usize];
                w > 0
                    && a.req_ilvl <= pb.ilvl
                    && cote(a.slot) == c
                    && !o
                        .mods
                        .iter()
                        .any(|&j| pool.affixes[j as usize].conflicts(a))
            })
            .collect();
        let mut choix: Vec<u16> = Vec::new();
        while choix.len() < CHOIX_DEVOILEMENT && !candidats.is_empty() {
            let total: u64 = candidats.iter().map(|x| u64::from(x.1)).sum();
            let mut x = rng.random_range(0..total);
            let mut pris = candidats[0].0;
            for &(i, w) in &candidats {
                if x < u64::from(w) {
                    pris = i;
                    break;
                }
                x -= u64::from(w);
            }
            choix.push(pris);
            let g = &pool.affixes[pris as usize];
            candidats.retain(|&(i, _)| pool.affixes[i as usize].group != g.group);
        }
        let classe = |i: u16| m.goal.classify(pool, i);
        let voulu = (0..m.goal.len()).find_map(|k| {
            choix
                .iter()
                .copied()
                .find(|&i| matches!(classe(i), Class::Wanted(j) if j == k && m.cotes[k] == c))
        });
        let autre = choix
            .iter()
            .copied()
            .find(|&i| matches!(classe(i), Class::Other));
        if let Some(i) = voulu.or(autre).or(choix.first().copied()) {
            o.mods.push(i);
        }
    }

    /// Harvest Augment exact : un mod de l'étiquette, puis le retrait d'un des mods d'avant (hors côté
    /// verrouillé et mods fracturés, metamod compris).
    fn augment_exact(
        pool: &AffixPool,
        ilvl: u8,
        o: &mut Objet,
        rare: [u8; 2],
        requis: u64,
        fixes: &[u16],
        rng: &mut SmallRng,
    ) {
        let avant = o.mods.clone();
        ajouter_cote(pool, ilvl, o, rare, 0, None, requis, rng);
        let verrou = o.meta.verrou();
        let libres: Vec<usize> = (0..avant.len())
            .filter(|&i| {
                Some(cote(pool.affixes[avant[i] as usize].slot)) != verrou
                    && !fixes.contains(&avant[i])
            })
            .collect();
        let meta_libre = o.meta.cote().is_some_and(|c| Some(c) != verrou);
        let nb = libres.len() + usize::from(meta_libre);
        if nb > 0 {
            let x = rng.random_range(0..nb);
            if x < libres.len() {
                o.mods.remove(libres[x]);
            } else {
                o.meta = Meta::Aucun;
            }
        }
    }

    fn nombre_rare(rng: &mut SmallRng, loi: &[(u8, f64)]) -> u8 {
        let mut x: f64 = rng.random();
        for &(n, p) in loi {
            if x < p {
                return n;
            }
            x -= p;
        }
        loi.last().map_or(4, |l| l.0)
    }

    /// Coût moyen de la politique optimale, simulée sur le moteur exact.
    fn simuler(sol: &Solution, pb: &PoolPoe1, n: usize) -> f64 {
        let neuf = Objet {
            rarete: Rarete::Normal,
            mods: Vec::new(),
            meta: Meta::Aucun,
            pur: false,
        };
        simuler_depuis(sol, pb, n, &neuf, &[])
    }

    /// Même simulation depuis un objet donné, dont les mods `fixes` (fracturés) ne partent jamais.
    fn simuler_depuis(
        sol: &Solution,
        pb: &PoolPoe1,
        n: usize,
        depart: &Objet,
        fixes0: &[u16],
    ) -> f64 {
        simuler_fin(sol, pb, n, depart, fixes0, &|_| 0.0)
    }

    /// Même simulation, avec un coût `fin` payé sur l'objet fini (changement d'élément Harvest).
    fn simuler_fin(
        sol: &Solution,
        pb: &PoolPoe1,
        n: usize,
        depart: &Objet,
        fixes0: &[u16],
        fin: &dyn Fn(&Objet) -> f64,
    ) -> f64 {
        let pool = &pb.pool;
        let ilvl = pb.ilvl;
        let m = &sol.m;
        let mut rng = SmallRng::seed_from_u64(11);
        let mut total = 0.0;
        // Tirages exacts des monnaies Foulborn et de l'objet sans influence.
        let de_l_influence: Vec<bool> = pb.influence_mods.iter().map(Option::is_some).collect();
        let foul = super::super::donnees::masque_foulborn(pb);
        let ou: Vec<bool> = foul
            .iter()
            .zip(&de_l_influence)
            .map(|(a, b)| *a || *b)
            .collect();
        let hors: Vec<bool> = pb
            .influence_mods
            .iter()
            .map(|x| x.as_deref() != pb.influence.as_deref())
            .collect();
        let pool_pur = masquer(pool, &de_l_influence);
        let pool_foul = masquer(pool, &foul);
        let pool_foul_pur = masquer(pool, &ou);
        let pool_influence = masquer(pool, &hors);
        // Harvest Reforge Influence : le mod garanti parmi les seuls mods d'influence
        let hors_influences: Vec<bool> = de_l_influence.iter().map(|x| !x).collect();
        let pool_mods_influence = masquer(pool, &hors_influences);
        let rarete_decape = |nb: usize| match nb {
            0 => Rarete::Normal,
            1 => Rarete::Magique,
            _ => Rarete::Rare,
        };
        // Memory Strands exactes : pool coupé par nombre de Strands (et pureté), fait à la demande
        let mut coupes: HashMap<(u8, bool), AffixPool> = HashMap::new();
        for _ in 0..n {
            let mut o = depart.clone();
            o.pur = m.influence_seule.is_some();
            let mut brins = pb.brins;
            // Mods fracturés (Fracturing Orb en cours de craft) et empreinte gardée.
            let mut fixes_v: Vec<u16> = fixes0.to_vec();
            let mut empreinte: Option<Objet> = None;
            let mut corrompu = false;
            for _pas in 0..100_000 {
                let fixes = fixes_v.clone();
                let nf = fixes.len() as u8;
                let mut e = abstrait_complet(m, pool, &o, &fixes, empreinte.as_ref());
                e.brins = niveau_brins(brins);
                e.corrompu = corrompu;
                let pool_tir = if o.pur { &pool_pur } else { pool };
                let pool_foul_tir = if o.pur { &pool_foul_pur } else { &pool_foul };
                if m.reussi(&e) {
                    break;
                }
                let s = *m
                    .index
                    .get(&e)
                    .unwrap_or_else(|| panic!("état absent du modèle : {e:?}"));
                let a = &sol.g.actions[s][sol.politique[s]];
                total += a.cout;
                let conso = (brins > 0)
                    .then(|| conso_brins(a.genre, (o.mods.len()) as u8))
                    .flatten();
                let pool_tir: &AffixPool = match conso {
                    Some(_) => coupes.entry((brins, o.pur)).or_insert_with(|| {
                        masquer(pool_tir, &super::super::donnees::masque_brins(pb, brins))
                    }),
                    None => pool_tir,
                };
                if let Some(max) = conso {
                    brins = brins.saturating_sub(rng.random_range(0..=max));
                }
                let rare = m.cap_rare;
                let magique = m.cap_magique;
                match a.genre {
                    Genre::Transmutation | Genre::Alteration => {
                        o = Objet {
                            rarete: Rarete::Magique,
                            mods: fixes.to_vec(),
                            meta: Meta::Aucun,
                            pur: o.pur,
                        };
                        let nb = if rng.random::<f64>() < DEUX_MODS_MAGIQUE {
                            2u8
                        } else {
                            1
                        }
                        .saturating_sub(nf);
                        for _ in 0..nb {
                            ajouter(pool_tir, ilvl, &mut o, magique, 0, &mut rng);
                        }
                    }
                    Genre::Alchemy | Genre::Chaos => {
                        let verrou = o.meta.verrou();
                        let garde: Vec<u16> = o
                            .mods
                            .iter()
                            .copied()
                            .filter(|&i| {
                                fixes.contains(&i)
                                    || Some(cote(pool.affixes[i as usize].slot)) == verrou
                            })
                            .collect();
                        let nb =
                            nombre_rare(&mut rng, m.mods_rare).saturating_sub(garde.len() as u8);
                        o = Objet {
                            rarete: Rarete::Rare,
                            mods: garde,
                            meta: Meta::Aucun,
                            pur: o.pur,
                        };
                        for _ in 0..nb {
                            ajouter(pool_tir, ilvl, &mut o, rare, 0, &mut rng);
                        }
                    }
                    Genre::Essence(j) => {
                        let nb = nombre_rare(&mut rng, m.mods_rare).saturating_sub(1 + nf);
                        let mut mods = fixes.to_vec();
                        mods.push(m.essences[j].3);
                        o = Objet {
                            rarete: Rarete::Rare,
                            mods,
                            meta: Meta::Aucun,
                            pur: o.pur,
                        };
                        for _ in 0..nb {
                            ajouter(pool_tir, ilvl, &mut o, rare, 0, &mut rng);
                        }
                    }
                    Genre::Fossiles(j) => {
                        let f = &m.fossiles[j];
                        let mut mods = fixes.to_vec();
                        mods.extend(f.force);
                        let nb =
                            nombre_rare(&mut rng, m.mods_rare).saturating_sub(mods.len() as u8);
                        o = Objet {
                            rarete: Rarete::Rare,
                            mods,
                            meta: Meta::Aucun,
                            pur: o.pur,
                        };
                        let fp = if o.pur {
                            masquer(&f.pool, &de_l_influence)
                        } else {
                            f.pool.clone()
                        };
                        for _ in 0..nb {
                            ajouter(&fp, ilvl, &mut o, rare, 0, &mut rng);
                        }
                    }
                    Genre::Exalted => {
                        let interdit = match o.meta {
                            Meta::SansAttaque => TAG_ATTAQUE,
                            Meta::SansSort => TAG_SORT,
                            _ => 0,
                        };
                        ajouter(pool_tir, ilvl, &mut o, rare, interdit, &mut rng);
                    }
                    Genre::Regal => {
                        o.rarete = Rarete::Rare;
                        ajouter(pool_tir, ilvl, &mut o, rare, 0, &mut rng);
                    }
                    Genre::Augmentation => ajouter(pool_tir, ilvl, &mut o, magique, 0, &mut rng),
                    Genre::Annulment => {
                        let verrou = o.meta.verrou();
                        let libres: Vec<usize> = (0..o.mods.len())
                            .filter(|&i| {
                                Some(cote(pool.affixes[o.mods[i] as usize].slot)) != verrou
                                    && !fixes.contains(&o.mods[i])
                            })
                            .collect();
                        let meta_libre = o.meta.cote().is_some_and(|c| Some(c) != verrou);
                        let nb = libres.len() + usize::from(meta_libre);
                        let x = rng.random_range(0..nb);
                        if x < libres.len() {
                            o.mods.remove(libres[x]);
                        } else {
                            o.meta = Meta::Aucun;
                        }
                    }
                    Genre::Scouring => {
                        let verrou = o.meta.verrou();
                        o.mods.retain(|&i| {
                            fixes.contains(&i)
                                || Some(cote(pool.affixes[i as usize].slot)) == verrou
                        });
                        o.meta = Meta::Aucun;
                        o.rarete = rarete_decape(o.mods.len());
                    }
                    Genre::EldritchExalted => {
                        let (c, x) = (m.eldritch.unwrap(), interdit(o.meta));
                        ajouter_cote(pool_tir, ilvl, &mut o, rare, x, Some(c), 0, &mut rng);
                    }
                    Genre::EldritchChaos => {
                        let c = m.eldritch.unwrap();
                        o.mods.retain(|&i| {
                            fixes.contains(&i) || cote(pool.affixes[i as usize].slot) != c
                        });
                        let n = compte(pool, &o);
                        let nb = nombre_rare(&mut rng, m.mods_rare).saturating_sub(n[0] + n[1]);
                        let x = interdit(o.meta);
                        for _ in 0..nb {
                            ajouter_cote(pool_tir, ilvl, &mut o, rare, x, Some(c), 0, &mut rng);
                        }
                    }
                    Genre::EldritchAnnulment => {
                        let c = m.eldritch.unwrap();
                        let libres: Vec<usize> = (0..o.mods.len())
                            .filter(|&i| {
                                cote(pool.affixes[o.mods[i] as usize].slot) == c
                                    && !fixes.contains(&o.mods[i])
                            })
                            .collect();
                        let meta_libre = o.meta.cote() == Some(c);
                        let x = rng.random_range(0..libres.len() + usize::from(meta_libre));
                        if x < libres.len() {
                            o.mods.remove(libres[x]);
                        } else {
                            o.meta = Meta::Aucun;
                        }
                    }
                    Genre::Probable(plus) => {
                        // groupes des mods avant le reforge : ×10 ou ×0,1
                        let f = if plus { PROBABLE_PLUS } else { PROBABLE_MOINS };
                        let groupes: Vec<GroupId> = o
                            .mods
                            .iter()
                            .map(|&i| pool.affixes[i as usize].group)
                            .collect();
                        let mut p2 = pool_tir.clone();
                        for a in p2.affixes.iter_mut() {
                            if a.weight > 0 && groupes.contains(&a.group) {
                                a.weight = ((f64::from(a.weight) * f).round() as u32).max(1);
                            }
                        }
                        o = Objet {
                            rarete: Rarete::Rare,
                            mods: fixes.to_vec(),
                            meta: Meta::Aucun,
                            pur: o.pur,
                        };
                        let nb = nombre_rare(&mut rng, m.mods_rare).saturating_sub(nf);
                        for _ in 0..nb {
                            ajouter(&p2, ilvl, &mut o, rare, 0, &mut rng);
                        }
                    }
                    Genre::VeiledChaos => {
                        o = Objet {
                            rarete: Rarete::Rare,
                            mods: fixes.to_vec(),
                            meta: Meta::Aucun,
                            pur: o.pur,
                        };
                        if let Some(c) = cote_voile(pool, &o, rare, &mut rng) {
                            let nb = nombre_rare(&mut rng, m.mods_rare).saturating_sub(nf + 1);
                            let mut reserve = rare;
                            reserve[c] -= 1;
                            for _ in 0..nb {
                                ajouter(pool_tir, ilvl, &mut o, reserve, 0, &mut rng);
                            }
                            devoiler_exact(m, pb, &mut o, c, &mut rng);
                        }
                    }
                    Genre::VeiledExalted => {
                        let verrou = o.meta.verrou();
                        let libres: Vec<usize> = (0..o.mods.len())
                            .filter(|&i| {
                                Some(cote(pool.affixes[o.mods[i] as usize].slot)) != verrou
                                    && !fixes.contains(&o.mods[i])
                            })
                            .collect();
                        let meta_libre = o.meta.cote().is_some_and(|c| Some(c) != verrou);
                        let nb = libres.len() + usize::from(meta_libre);
                        if nb > 0 {
                            let x = rng.random_range(0..nb);
                            if x < libres.len() {
                                o.mods.remove(libres[x]);
                            } else {
                                o.meta = Meta::Aucun;
                            }
                        }
                        if let Some(c) = cote_voile(pool, &o, rare, &mut rng) {
                            devoiler_exact(m, pb, &mut o, c, &mut rng);
                        }
                    }
                    Genre::Recolte(j) => {
                        let requis = m.recoltes[j].requis;
                        o = Objet {
                            rarete: Rarete::Rare,
                            mods: fixes.to_vec(),
                            meta: Meta::Aucun,
                            pur: o.pur,
                        };
                        let pool_garanti = if m.recoltes[j].influence {
                            &pool_mods_influence
                        } else {
                            pool_tir
                        };
                        ajouter_cote(pool_garanti, ilvl, &mut o, rare, 0, None, requis, &mut rng);
                        let nb =
                            nombre_rare(&mut rng, m.mods_rare).saturating_sub(o.mods.len() as u8);
                        for _ in 0..nb {
                            ajouter(pool_tir, ilvl, &mut o, rare, 0, &mut rng);
                        }
                    }
                    Genre::Augment(j) => augment_exact(
                        pool_tir,
                        ilvl,
                        &mut o,
                        rare,
                        m.recoltes[j].requis,
                        &fixes,
                        &mut rng,
                    ),
                    Genre::FoulbornAugmentation => {
                        ajouter(pool_foul_tir, ilvl, &mut o, magique, 0, &mut rng)
                    }
                    Genre::FoulbornRegal => {
                        o.rarete = Rarete::Rare;
                        ajouter(pool_foul_tir, ilvl, &mut o, rare, 0, &mut rng);
                    }
                    Genre::FoulbornExalted => {
                        let x = interdit(o.meta);
                        ajouter(pool_foul_tir, ilvl, &mut o, rare, x, &mut rng);
                    }
                    Genre::ExaltedInfluence => {
                        o.pur = false;
                        let x = interdit(o.meta);
                        ajouter(&pool_influence, ilvl, &mut o, rare, x, &mut rng);
                    }
                    Genre::Fracturing => {
                        let x = rng.random_range(0..o.mods.len());
                        fixes_v.push(o.mods[x]);
                    }
                    Genre::Vaal => corrompu = true,
                    Genre::TaintedChaos => {
                        if rng.random::<bool>() {
                            o.mods = fixes.to_vec();
                            o.rarete = rarete_decape(o.mods.len());
                        } else {
                            let nb = nombre_rare(&mut rng, m.mods_rare)
                                .saturating_sub(fixes.len() as u8);
                            o.mods = fixes.to_vec();
                            o.rarete = Rarete::Rare;
                            for _ in 0..nb {
                                ajouter(pool_tir, ilvl, &mut o, rare, 0, &mut rng);
                            }
                        }
                    }
                    Genre::TaintedExalted => {
                        let libres: Vec<usize> = (0..o.mods.len())
                            .filter(|&i| !fixes.contains(&o.mods[i]))
                            .collect();
                        let n_cote = |o: &Objet, c: usize| {
                            o.mods
                                .iter()
                                .filter(|&&i| cote(pool.affixes[i as usize].slot) == c)
                                .count() as u8
                        };
                        let plein = (0..2).all(|c| n_cote(&o, c) >= rare[c]);
                        let ajout = !plein && (o.mods.is_empty() || rng.random::<bool>());
                        if ajout {
                            ajouter(pool_tir, ilvl, &mut o, rare, 0, &mut rng);
                        } else if !libres.is_empty() {
                            o.mods.remove(libres[rng.random_range(0..libres.len())]);
                        }
                    }
                    Genre::NouvelleBase => {
                        corrompu = false;
                        fixes_v.clear();
                        empreinte = None;
                        o = Objet {
                            rarete: Rarete::Normal,
                            mods: Vec::new(),
                            meta: Meta::Aucun,
                            pur: m.influence_seule.is_some(),
                        };
                    }
                    Genre::Bascule(c) => {
                        let x = interdit(o.meta);
                        ajouter_cote(pool_tir, ilvl, &mut o, rare, x, Some(c), 0, &mut rng);
                        let verrou = o.meta.verrou();
                        let libres: Vec<usize> = (0..o.mods.len())
                            .filter(|&i| {
                                let ci = cote(pool.affixes[o.mods[i] as usize].slot);
                                ci == 1 - c && Some(ci) != verrou && !fixes.contains(&o.mods[i])
                            })
                            .collect();
                        let meta_libre = o.meta.cote() == Some(1 - c) && verrou != Some(1 - c);
                        let nb = libres.len() + usize::from(meta_libre);
                        if nb > 0 {
                            let x = rng.random_range(0..nb);
                            if x < libres.len() {
                                o.mods.remove(libres[x]);
                            } else {
                                o.meta = Meta::Aucun;
                            }
                        }
                    }
                    Genre::BeteInfluence(_) => {
                        let x = interdit(o.meta);
                        ajouter(pool_tir, ilvl, &mut o, rare, x, &mut rng);
                    }
                    Genre::Empreinte => empreinte = Some(o.clone()),
                    Genre::RestaurerEmpreinte => {
                        o = empreinte.take().expect("empreinte");
                        fixes_v.clear();
                    }
                    Genre::Meta(mt) => o.meta = mt,
                    Genre::RetirerMeta => o.meta = Meta::Aucun,
                    Genre::Finition => break,
                }
            }
            total += fin(&o);
        }
        total / n as f64
    }

    #[test]
    fn chaos_seul_retrouve_le_spam() {
        let pb = construire_pool(ARMURE, 84, None).unwrap();
        // Tiers hors de portée de l'établi : seuls Alchemy et Chaos comptent.
        let voulus = [
            voulu(&pb.pool, "IncreasedLife9"),
            voulu(&pb.pool, "FireResist6"),
        ];
        let goal = Goal::new(&pb.pool, &voulus).unwrap();
        let p = chance_rare(&pb.pool, &goal, 84, None, None);
        let prix = prix(&[(CHAOS, 1.0), (ALCHEMY, 0.5)]);
        let plan = plan(&pb, &goal, &prix).unwrap();
        // Alchemy sur l'objet Normal, puis Chaos jusqu'à réussir.
        let attendu = 0.5 + (1.0 - p) / p;
        assert!(
            (plan.cout_moyen - attendu).abs() / attendu < 1e-6,
            "{} contre {attendu}",
            plan.cout_moyen
        );
        assert_eq!(plan.depart, ALCHEMY);
        // Pas à pas : l'objet Normal (une fois, Alchemy), puis des Rares qu'on relance au Chaos.
        let e0 = plan.etapes.iter().find(|e| e.rarete == "Normal").unwrap();
        assert_eq!(e0.action, ALCHEMY);
        assert!((e0.passages - 1.0).abs() < 1e-9);
        assert!((e0.reste - plan.cout_moyen).abs() < 1e-6);
        let rares: Vec<_> = plan.etapes.iter().filter(|e| e.rarete == "Rare").collect();
        assert!(!rares.is_empty());
        assert!(
            rares
                .iter()
                .all(|e| e.action == CHAOS && e.voulus.len() < 2)
        );
        assert!(plan.etapes.len() <= ETAPES_MAX);
        assert!(
            plan.etapes
                .windows(2)
                .all(|w| w[0].passages >= w[1].passages)
        );
    }

    #[test]
    fn arbre_du_plan_coherent() {
        let pb = construire_pool(ARMURE, 84, None).unwrap();
        let voulus = [
            voulu(&pb.pool, "IncreasedLife8"),
            voulu(&pb.pool, "FireResist4"),
        ];
        let goal = Goal::new(&pb.pool, &voulus).unwrap();
        let plan = plan(&pb, &goal, &cote_marche()).unwrap();
        let racine = plan.etapes.iter().find(|e| e.id == plan.racine).unwrap();
        assert_eq!(racine.rarete, "Normal");
        assert!((racine.reste - plan.cout_moyen).abs() < 1e-6);
        let reste: BTreeMap<usize, f64> = plan.etapes.iter().map(|e| (e.id, e.reste)).collect();
        let mut fini = false;
        let mut relances_vues = vec![false; plan.relances.len()];
        for e in &plan.etapes {
            let issues = match e.relance {
                Some(r) => {
                    relances_vues[r] = true;
                    assert!(e.issues.branches.is_empty());
                    &plan.relances[r]
                }
                None => &e.issues,
            };
            assert!(!issues.branches.is_empty() || issues.nombre_autres > 0);
            let total: f64 =
                issues.branches.iter().map(|b| b.probabilite).sum::<f64>() + issues.autres_issues;
            assert!((total - 1.0).abs() < 1e-6, "{total}");
            assert!(
                issues
                    .branches
                    .windows(2)
                    .all(|w| w[0].probabilite >= w[1].probabilite)
            );
            assert!(
                issues
                    .branches
                    .iter()
                    .all(|b| b.vers.is_none_or(|t| reste.contains_key(&t)))
            );
            fini |= issues.branches.iter().any(|b| b.vers.is_none());
            // Équation de Bellman quand toutes les issues sont gardées : reste = coût + suite.
            if issues.nombre_autres == 0 {
                let suite: f64 = issues
                    .branches
                    .iter()
                    .map(|b| b.vers.map_or(0.0, |t| reste[&t] * b.probabilite))
                    .sum();
                assert!(
                    (e.reste - e.cout - suite).abs() <= 1e-6 * e.reste.max(1.0),
                    "{} contre {}",
                    e.reste,
                    e.cout + suite
                );
            }
        }
        assert!(relances_vues.iter().all(|v| *v), "relance inutilisée");
        assert!(fini, "aucune issue ne finit l'objet");
    }

    /// Arc à 5 mods voulus dont celui de l'Essence of Insanity : l'Exalted ne peut pas le donner,
    /// la première politique doit être réparée pour atteindre l'objectif.
    #[test]
    fn cinq_voulus_avec_mod_d_essence() {
        let pb =
            construire_pool("Metadata/Items/Weapons/TwoHandWeapons/Bows/Bow3", 84, None).unwrap();
        // Tout tier, comme « tout tier » dans le panneau.
        let texte = |t: &str, slot: Slot, adds: bool| {
            let a = pb
                .pool
                .affixes
                .iter()
                .find(|a| {
                    a.slot == slot && a.text.contains(t) && a.text.starts_with("Adds") == adds
                })
                .unwrap_or_else(|| panic!("{t} absent du pool"));
            WantedAffix {
                group: a.group,
                family: a.family_id,
                max_tier: 255,
                nature: Default::default(),
            }
        };
        let voulus = [
            texte("Physical Damage", Slot::Prefix, true),
            texte("increased Physical Damage", Slot::Prefix, false),
            texte("increased Attack Speed", Slot::Suffix, false),
            texte("Mana per Enemy Killed", Slot::Suffix, false),
            texte("Spectral Spirits", Slot::Suffix, false),
        ];
        let goal = Goal::new(&pb.pool, &voulus).unwrap();
        let mut prix = cote_marche();
        prix.insert("Essence of Insanity".into(), 15.0);
        let sol = resoudre(&pb, &goal, &prix).unwrap();
        let plan = plan_depuis(&sol);
        assert!(plan.actions.iter().any(|a| a.action.contains("Insanity")));
        let sim = simuler(&sol, &pb, 1_500);
        assert!(
            (sol.cout_moyen - sim).abs() / sim < 0.08,
            "solveur {} contre simulation {sim}",
            sol.cout_moyen
        );
    }

    /// Harvest Reforge More Likely : proposé quand la Wild Lifeforce est donnée, et le plan suit la
    /// simulation sur le moteur exact.
    #[test]
    fn reforge_more_likely_conforme_a_la_simulation() {
        let pb = construire_pool(ARMURE, 84, None).unwrap();
        let voulus = [
            voulu(&pb.pool, "ColdResist4"),
            voulu(&pb.pool, "LightningResist4"),
            voulu(&pb.pool, "Strength5"),
        ];
        let goal = Goal::new(&pb.pool, &voulus).unwrap();
        // Wild seulement : les Reforge par étiquette de ces mods (Vivid, Primal) restent hors prix.
        let mut prix = cote_marche();
        prix.insert(WILD.into(), 0.002);
        let sol = resoudre(&pb, &goal, &prix).unwrap();
        let actions: Vec<(String, f64)> = plan_depuis(&sol)
            .actions
            .into_iter()
            .map(|u| (u.action, u.nombre))
            .collect();
        assert!(
            actions.iter().any(|(a, _)| a.contains("Likely")),
            "{actions:?}"
        );
        let sim = simuler(&sol, &pb, 6_000);
        eprintln!("solveur {} simulation {sim} {actions:?}", sol.cout_moyen);
        assert!(
            (sol.cout_moyen - sim).abs() / sim < 0.08,
            "solveur {} contre simulation {sim}",
            sol.cout_moyen
        );
    }

    /// Changement d'élément Harvest : la résistance au froid voulue accepte aussi feu et foudre, changés
    /// à la fin ; le plan est moins cher et suit la simulation sur le moteur exact.
    #[test]
    fn changement_d_element_conforme_a_la_simulation() {
        let pb = construire_pool(ARMURE, 84, None).unwrap();
        let voulus = [
            voulu(&pb.pool, "IncreasedLife8"),
            voulu(&pb.pool, "ColdResist5"),
        ];
        let goal = Goal::new(&pb.pool, &voulus).unwrap();
        let mut prix = cote_marche();
        for n in [WILD, VIVID, PRIMAL] {
            prix.insert(n.into(), 0.001);
        }
        let direct = resoudre(&pb, &goal, &prix).unwrap().cout_moyen;
        let cs = conversions(&pb, &goal, &prix);
        assert_eq!(cs.iter().filter(|c| c.k == 1).count(), 2);
        let c = cs.iter().find(|c| c.k == 1 && c.autre == "Fire").unwrap();
        let plan = plan_avec_conversion(&pb, &goal, &prix, None, c).unwrap();
        assert!(
            plan.actions
                .iter()
                .any(|a| a.action.contains("Fire → Cold")),
            "{:?}",
            plan.actions
        );
        // simulation du plan de remplacement, changement payé sur chaque objet fini
        let (g2, interdit) = objectif_converti(&pb, &goal, c).unwrap();
        let sol = resoudre_interdits(&pb, &g2, &prix, None, interdit).unwrap();
        let neuf = Objet {
            rarete: Rarete::Normal,
            mods: Vec::new(),
            meta: Meta::Aucun,
            pur: false,
        };
        let conflits = std::cell::Cell::new(0u32);
        let groupe_froid = voulus[1].group;
        let sim = simuler_fin(&sol, &pb, 4_000, &neuf, &[], &|o: &Objet| {
            if o.mods
                .iter()
                .any(|&i| pb.pool.affixes[i as usize].group == groupe_froid)
            {
                conflits.set(conflits.get() + 1);
            }
            c.cout
        });
        // l'interdit tient : jamais de résistance au froid à côté du feu au moment du changement
        assert_eq!(conflits.get(), 0);
        eprintln!("plan {} direct {direct} simulation {sim}", plan.cout_moyen);
        assert!(
            (plan.cout_moyen - sim).abs() / sim < 0.08,
            "plan {} contre simulation {sim}",
            plan.cout_moyen
        );
        // objet qui porte déjà la vie et une résistance au feu de même tier : un changement suffit
        let idx = |id: &str| pb.pool.affixes.iter().position(|a| a.id == id).unwrap() as u16;
        let objet = ObjetSolveur {
            rarete: Rarity::Rare,
            mods: vec![idx("IncreasedLife8"), idx("FireResist5")],
            inconnus: [0, 0],
            metamod: None,
            fractures: Vec::new(),
            corrompu: false,
        };
        let fini = plan_depuis_objet(&pb, &goal, &prix, Some(&objet)).unwrap();
        assert!(
            (fini.cout_moyen - 600.0 * 0.001).abs() < 1e-9,
            "{} {:?}",
            fini.cout_moyen,
            fini.actions
        );
        assert_eq!(fini.etapes.len(), 1);
    }

    /// Orb of Dominance : un mod élevé voulu (Elder, bottes) passe par son mod d'origine, un mod
    /// d'influence de l'autre côté, le verrou d'établi et l'orbe ; le plan suit la simulation sur le
    /// moteur exact, où l'orbe est rejouée selon la règle de Craft of Exile.
    #[test]
    fn orb_of_dominance_conforme_a_la_simulation() {
        const BOTTES: &str = "Metadata/Items/Armours/Boots/BootsStr10";
        let pb = construire_pool(BOTTES, 84, Some("Elder")).unwrap();
        let voulus = [voulu(&pb.pool, "IncreasedDurationBootsUberMaven")];
        let goal = Goal::new(&pb.pool, &voulus).unwrap();
        let mut prix = cote_marche();
        prix.insert(DOMINANCE.into(), 5.0);
        prix.insert("Blessed Orb".into(), 0.1);
        // le mod élevé ne se tire jamais : sans l'orbe, pas de plan
        assert!(resoudre(&pb, &goal, &prix).is_none());
        let plan = plan_depuis_objet(&pb, &goal, &prix, None).unwrap();
        assert!(
            plan.actions.iter().any(|a| a.action == DOMINANCE),
            "{:?}",
            plan.actions
        );
        let origines = origines_elevees(&pb);
        let (pb2, g2, interdits, c) = objectif_domine(&pb, &goal, 0, &origines).unwrap();
        let (_, cout_verrou) = verrou_dominance(&pb, &prix, c).unwrap();
        let sol = resoudre_interdits(&pb2, &g2, &prix, None, interdits).unwrap();
        let neuf = Objet {
            rarete: Rarete::Normal,
            mods: Vec::new(),
            meta: Meta::Aucun,
            pur: false,
        };
        let origine = pb
            .pool
            .affixes
            .iter()
            .position(|a| a.id == "IncreasedDurationBootsUber1")
            .unwrap();
        let echecs = std::cell::Cell::new(0u32);
        let plusieurs = std::cell::Cell::new(0u32);
        let rng = std::cell::RefCell::new(SmallRng::seed_from_u64(5));
        let sim = simuler_fin(&sol, &pb2, 1_500, &neuf, &[], &|o: &Objet| {
            // Règle CoE, côté `c` verrouillé : retrait d'un mod d'influence de l'autre côté, puis
            // élévation d'un mod d'influence restant, jusqu'à élever le mod d'origine.
            let infl = |i: &u16| pb.influence_mods[*i as usize].is_some();
            let mut autres: Vec<u16> = o
                .mods
                .iter()
                .filter(|i| infl(i) && cote(pb.pool.affixes[**i as usize].slot) != c)
                .copied()
                .collect();
            let meme: Vec<u16> = o
                .mods
                .iter()
                .filter(|i| infl(i) && cote(pb.pool.affixes[**i as usize].slot) == c)
                .copied()
                .collect();
            if meme != [origine as u16] || autres.is_empty() {
                echecs.set(echecs.get() + 1);
                return f64::INFINITY;
            }
            if autres.len() > 1 {
                plusieurs.set(plusieurs.get() + 1);
            }
            let rng = &mut *rng.borrow_mut();
            let mut orbes = 0.0;
            loop {
                orbes += 1.0;
                autres.swap_remove(rng.random_range(0..autres.len()));
                if rng.random_range(0..=autres.len()) == autres.len() {
                    break;
                }
            }
            cout_verrou + orbes * 5.0
        });
        assert_eq!(echecs.get(), 0);
        eprintln!(
            "plan {} simulation {sim} (plusieurs mods d'influence de l'autre côté : {})",
            plan.cout_moyen,
            plusieurs.get()
        );
        assert!(
            (plan.cout_moyen - sim).abs() / sim < 0.08,
            "plan {} contre simulation {sim}",
            plan.cout_moyen
        );
        // objet qui tient déjà l'origine, la vitesse et un mod d'influence en préfixe : la fin seule
        let idx = |id: &str| pb.pool.affixes.iter().position(|a| a.id == id).unwrap() as u16;
        let pref = (0..pb.pool.affixes.len())
            .find(|&i| {
                pb.influence_mods[i].is_some()
                    && cote(pb.pool.affixes[i].slot) != c
                    && pb.pool.affixes[i].weight > 0
            })
            .unwrap() as u16;
        let objet = ObjetSolveur {
            rarete: Rarity::Rare,
            mods: vec![origine as u16, idx("MovementVelocity4"), pref],
            inconnus: [0, 0],
            metamod: None,
            fractures: Vec::new(),
            corrompu: false,
        };
        let fini = plan_depuis_objet(&pb, &goal, &prix, Some(&objet)).unwrap();
        assert!(
            (fini.cout_moyen - cout_verrou - 5.0).abs() < 1e-9,
            "{} {:?}",
            fini.cout_moyen,
            fini.actions
        );
    }

    /// Corruption : Vaal Orb puis Tainted Chaos / Exalted Orbs, proposés quand ils sont bon marché ;
    /// le plan suit la simulation sur le moteur exact.
    #[test]
    fn monnaies_tainted_conformes_a_la_simulation() {
        let pb = construire_pool(ARMURE, 84, None).unwrap();
        let voulus = [
            voulu(&pb.pool, "IncreasedLife8"),
            voulu(&pb.pool, "FireResist5"),
        ];
        let goal = Goal::new(&pb.pool, &voulus).unwrap();
        let mut prix = cote_marche();
        let sans = resoudre(&pb, &goal, &prix).unwrap().cout_moyen;
        prix.insert(VAAL.into(), 0.5);
        prix.insert(TAINTED_CHAOS.into(), 0.05);
        prix.insert(TAINTED_EXALTED.into(), 0.01);
        let sol = resoudre(&pb, &goal, &prix).unwrap();
        let actions: Vec<(String, f64)> = plan_depuis(&sol)
            .actions
            .into_iter()
            .map(|u| (u.action, u.nombre))
            .collect();
        assert!(
            actions.iter().any(|(a, _)| a == TAINTED_EXALTED),
            "{actions:?}"
        );
        eprintln!("avec {} sans {sans} {actions:?}", sol.cout_moyen);
        assert!(sol.cout_moyen < sans);
        let sim = simuler(&sol, &pb, 4_000);
        eprintln!(
            "solveur {} simulation {sim} (sans : {sans}) {actions:?}",
            sol.cout_moyen
        );
        assert!(
            (sol.cout_moyen - sim).abs() / sim < 0.08,
            "solveur {} contre simulation {sim}",
            sol.cout_moyen
        );
    }

    /// Memory Strands : tiers bas coupés et Strands consommées par les monnaies ; le plan suit la
    /// simulation sur le moteur exact (Strands exactes, pas par paliers) et coûte moins cher.
    #[test]
    fn memory_strands_conformes_a_la_simulation() {
        let mut pb = construire_pool(ARMURE, 84, None).unwrap();
        let voulus = [
            voulu(&pb.pool, "IncreasedLife9"),
            voulu(&pb.pool, "FireResist6"),
        ];
        let goal = Goal::new(&pb.pool, &voulus).unwrap();
        let prix = cote_marche();
        let t0 = std::time::Instant::now();
        let s0 = resoudre(&pb, &goal, &prix).unwrap();
        eprintln!(
            "solveur sans Strands : {:?}, {} états",
            t0.elapsed(),
            s0.m.etats.len()
        );
        let sans = s0.cout_moyen;
        pb.brins = 100;
        let t0 = std::time::Instant::now();
        let sol = resoudre(&pb, &goal, &prix).unwrap();
        eprintln!(
            "solveur avec Strands : {:?}, {} états",
            t0.elapsed(),
            sol.m.etats.len()
        );
        let sim = simuler(&sol, &pb, 4_000);
        eprintln!("sans {sans} avec {} simulation {sim}", sol.cout_moyen);
        assert!(sol.cout_moyen < sans);
        assert!(
            (sol.cout_moyen - sim).abs() / sim < 0.08,
            "solveur {} contre simulation {sim}",
            sol.cout_moyen
        );
    }

    #[test]
    #[ignore = "recoupement Craft of Exile : chance d'un Chaos avec des Memory Strands"]
    fn chance_chaos_avec_brins() {
        let pb = construire_pool(ARMURE, 84, None).unwrap();
        let voulus = [
            voulu(&pb.pool, "IncreasedLife9"),
            voulu(&pb.pool, "FireResist6"),
        ];
        let goal = Goal::new(&pb.pool, &voulus).unwrap();
        for n in [0u8, 1, 30, 100] {
            let p = masquer(&pb.pool, &super::super::donnees::masque_brins(&pb, n));
            eprintln!("brins {n} : {}", chance_rare(&p, &goal, 84, None, None));
        }
    }

    /// Joyau (Rare 2/2, 3 ou 4 mods) et flacon (Magique seulement) : le plan suit la simulation.
    #[test]
    fn joyau_et_flacon_conformes_a_la_simulation() {
        for (base, ids, magique) in [
            (
                "Metadata/Items/Jewels/JewelStr",
                &[
                    "PercentIncreasedLifeJewel",
                    "CriticalStrikeMultiplierJewel",
                    "AllResistancesJewel",
                ][..],
                false,
            ),
            (
                "Metadata/Items/Flasks/FlaskLife11",
                &[
                    "FlaskIncreasedRecoverySpeed1",
                    "FlaskBleedCorruptingBloodImmunity1",
                ][..],
                true,
            ),
        ] {
            let pb = construire_pool(base, 84, None).unwrap();
            assert_eq!(pb.pool.magique_seulement, magique);
            let voulus: Vec<WantedAffix> = ids
                .iter()
                .map(|id| {
                    let a = pb.pool.affixes.iter().find(|a| a.id == *id).unwrap();
                    WantedAffix {
                        group: a.group,
                        family: a.family_id,
                        max_tier: 255,
                        nature: Default::default(),
                    }
                })
                .collect();
            let goal = Goal::new(&pb.pool, &voulus).unwrap();
            let prix = cote_marche();
            let sol = resoudre(&pb, &goal, &prix).unwrap();
            let actions: Vec<(String, f64)> = plan_depuis(&sol)
                .actions
                .into_iter()
                .map(|u| (u.action, u.nombre))
                .collect();
            if magique {
                assert!(
                    actions.iter().all(|(a, _)| !a.contains("Regal")
                        && !a.contains("Chaos")
                        && !a.contains("Alchemy")
                        && !a.contains("Exalted")),
                    "{actions:?}"
                );
            }
            let sim = simuler(&sol, &pb, 6_000);
            eprintln!(
                "{base} solveur {} simulation {sim} {actions:?}",
                sol.cout_moyen
            );
            assert!(
                (sol.cout_moyen - sim).abs() / sim < 0.06,
                "{base} : solveur {} contre simulation {sim}",
                sol.cout_moyen
            );
        }
    }

    #[test]
    fn plan_conforme_a_la_simulation() {
        let pb = construire_pool(ARMURE, 84, None).unwrap();
        let voulus = [
            voulu(&pb.pool, "IncreasedLife8"),
            voulu(&pb.pool, "FireResist4"),
            voulu(&pb.pool, "ColdResist4"),
        ];
        let goal = Goal::new(&pb.pool, &voulus).unwrap();
        let prix = cote_marche();
        let sol = resoudre(&pb, &goal, &prix).unwrap();
        let sim = simuler(&sol, &pb, 6_000);
        let actions: Vec<(String, f64)> = plan_depuis(&sol)
            .actions
            .into_iter()
            .map(|u| (u.action, u.nombre))
            .collect();
        eprintln!("solveur {} simulation {sim} {actions:?}", sol.cout_moyen);
        assert!(
            (sol.cout_moyen - sim).abs() / sim < 0.05,
            "solveur {} contre simulation {sim}",
            sol.cout_moyen
        );
    }

    /// Fossiles dans le plan : avec des fossiles bon marché qui servent l'objectif (Pristine : vie,
    /// Frigid et Prismatic : résistances), le plan est moins cher que sans, les utilise, et la simulation
    /// exacte de la politique retrouve son coût.
    #[test]
    fn fossiles_dans_le_plan() {
        let pb = construire_pool(ARMURE, 84, None).unwrap();
        // Tiers hors de portée de l'établi : le plan ne peut pas finir l'objet au craft.
        let voulus = [
            voulu(&pb.pool, "IncreasedLife9"),
            voulu(&pb.pool, "FireResist6"),
        ];
        let goal = Goal::new(&pb.pool, &voulus).unwrap();
        // Seules monnaies cotées : Alchemy et Chaos, plus les fossiles et les résonateurs.
        let mut prix = prix(&[(CHAOS, 1.0), (ALCHEMY, 0.5)]);
        let sans = resoudre(&pb, &goal, &prix).unwrap().cout_moyen;
        for (n, p) in [
            ("Pristine Fossil", 1.0),
            ("Frigid Fossil", 1.0),
            ("Scorched Fossil", 1.0),
            ("Prismatic Fossil", 1.0),
            ("Primitive Chaotic Resonator", 0.5),
            ("Potent Chaotic Resonator", 1.0),
            ("Powerful Chaotic Resonator", 3.0),
            ("Prime Chaotic Resonator", 10.0),
        ] {
            prix.insert(n.into(), p);
        }
        let sol = resoudre(&pb, &goal, &prix).unwrap();
        assert!(!sol.m.fossiles.is_empty());
        let plan = plan_depuis(&sol);
        eprintln!("sans {sans} avec {} {:?}", sol.cout_moyen, plan.actions);
        assert!(sol.cout_moyen < sans);
        assert!(plan.actions.iter().any(|u| u.action.contains("Fossil")));
        let sim = simuler(&sol, &pb, 6_000);
        assert!(
            (sol.cout_moyen - sim).abs() / sim < 0.05,
            "solveur {} contre simulation {sim}",
            sol.cout_moyen
        );
    }

    #[test]
    fn foulborn_coupe_la_moitie_basse_des_tiers() {
        let pb = construire_pool(ARMURE, 84, None).unwrap();
        let masque = super::super::donnees::masque_foulborn(&pb);
        // Vie : tiers tirables au niveau 84, rangés du plus bas au plus haut.
        let mut vie: Vec<(u8, usize)> = pb
            .pool
            .affixes
            .iter()
            .enumerate()
            .filter(|(_, a)| a.family == "IncreasedLife" && a.weight > 0 && a.req_ilvl <= 84)
            .map(|(i, a)| (a.req_ilvl, i))
            .collect();
        vie.sort();
        assert!(vie.len() >= 4, "{vie:?}");
        let coupe = vie.len() / 2;
        for (k, &(_, i)) in vie.iter().enumerate() {
            assert_eq!(masque[i], k < coupe, "tier {k} de {}", vie.len());
        }
    }

    #[test]
    fn foulborn_dans_le_plan() {
        let pb = construire_pool(ARMURE, 84, None).unwrap();
        let voulus = [
            voulu(&pb.pool, "IncreasedLife9"),
            voulu(&pb.pool, "FireResist7"),
        ];
        let goal = Goal::new(&pb.pool, &voulus).unwrap();
        let mut liste = vec![
            (CHAOS, 1.0),
            (ALCHEMY, 0.5),
            (EXALTED, 1.0),
            (ANNULMENT, 3.0),
            (SCOURING, 0.8),
        ];
        let sans = resoudre(&pb, &goal, &prix(&liste)).unwrap().cout_moyen;
        liste.push((FOULBORN_EXALTED, 1.0));
        liste.push((FOULBORN_REGAL, 0.5));
        liste.push((FOULBORN_AUGMENTATION, 0.1));
        let prix = prix(&liste);
        let sol = resoudre(&pb, &goal, &prix).unwrap();
        let plan = plan_depuis(&sol);
        eprintln!("sans {sans} avec {} {:?}", sol.cout_moyen, plan.actions);
        assert!(sol.cout_moyen < sans);
        assert!(
            plan.actions
                .iter()
                .any(|u| u.action.starts_with("Foulborn"))
        );
        let sim = simuler(&sol, &pb, 6_000);
        assert!(
            (sol.cout_moyen - sim).abs() / sim < 0.05,
            "solveur {} contre simulation {sim}",
            sol.cout_moyen
        );
    }

    #[test]
    fn exalted_d_influence_dans_le_plan() {
        let mut pb = construire_pool(ARMURE, 84, Some("Shaper")).unwrap();
        let voulus = [
            voulu(&pb.pool, "IncreasedLife8"),
            voulu(&pb.pool, "FireResist5"),
            voulu(&pb.pool, "LocalIncreaseSocketedActiveGemLevelUber1"),
        ];
        let goal = Goal::new(&pb.pool, &voulus).unwrap();
        let nom = exalted_influence("Shaper");
        let prix = prix(&[
            (CHAOS, 1.0),
            (ALCHEMY, 0.5),
            (EXALTED, 1.0),
            (ANNULMENT, 3.0),
            (SCOURING, 0.8),
            (nom.as_str(), 15.0),
        ]);
        let deja = resoudre(&pb, &goal, &prix).unwrap();
        assert!(
            plan_depuis(&deja).actions.iter().all(|u| u.action != nom),
            "objet déjà influencé : pas d'Exalted d'influence"
        );
        pb.sans_influence = true;
        let sol = resoudre(&pb, &goal, &prix).unwrap();
        let plan = plan_depuis(&sol);
        eprintln!(
            "influencé {} sans influence {} {:?}",
            deja.cout_moyen, sol.cout_moyen, plan.actions
        );
        // Exactement un Exalted d'influence par craft réussi (l'influence reste ensuite).
        let n = plan
            .actions
            .iter()
            .find(|u| u.action == nom)
            .map_or(0.0, |u| u.nombre);
        assert!(n >= 1.0 - 1e-6, "{n}");
        // Partir sans influence peut coûter moins cher : les mods Shaper ne gênent pas les relances,
        // et l'Exalted d'influence en garantit un à la fin.
        let sim = simuler(&sol, &pb, 6_000);
        assert!(
            (sol.cout_moyen - sim).abs() / sim < 0.05,
            "solveur {} contre simulation {sim}",
            sol.cout_moyen
        );
    }

    #[test]
    fn fracture_dans_le_plan() {
        let pb = construire_pool(ARMURE, 84, None).unwrap();
        let voulus = [
            voulu(&pb.pool, "IncreasedLife9"),
            voulu(&pb.pool, "FireResist6"),
            voulu(&pb.pool, "ColdResist6"),
        ];
        let goal = Goal::new(&pb.pool, &voulus).unwrap();
        let mut prix = prix(&[
            (CHAOS, 1.0),
            (ALCHEMY, 0.5),
            (EXALTED, 1.0),
            (ANNULMENT, 3.0),
            (SCOURING, 0.8),
        ]);
        let sans = resoudre(&pb, &goal, &prix).unwrap().cout_moyen;
        prix.insert(FRACTURING.into(), 2.0);
        let sol = resoudre(&pb, &goal, &prix).unwrap();
        let plan = plan_depuis(&sol);
        eprintln!("sans {sans} avec {} {:?}", sol.cout_moyen, plan.actions);
        assert!(sol.cout_moyen < sans);
        assert!(plan.actions.iter().any(|u| u.action == FRACTURING));
        // Les situations à mod fracturé sont décrites dans le pas à pas.
        assert!(plan.etapes.iter().any(|e| !e.voulus_fractures.is_empty()));
        let sim = simuler(&sol, &pb, 6_000);
        assert!(
            (sol.cout_moyen - sim).abs() / sim < 0.05,
            "solveur {} contre simulation {sim}",
            sol.cout_moyen
        );
    }

    /// La vie voulue fracturée : le plan finit par une Fracturing Orb qui doit tomber sur elle.
    #[test]
    fn voulu_fracture_exige() {
        let pb = construire_pool(ARMURE, 84, None).unwrap();
        let mut voulus = [
            voulu(&pb.pool, "IncreasedLife9"),
            voulu(&pb.pool, "FireResist6"),
            voulu(&pb.pool, "ColdResist6"),
        ];
        let prix = prix(&[
            (CHAOS, 1.0),
            (ALCHEMY, 0.5),
            (EXALTED, 1.0),
            (ANNULMENT, 3.0),
            (SCOURING, 0.8),
            (FRACTURING, 2.0),
        ]);
        let libre = resoudre(&pb, &Goal::new(&pb.pool, &voulus).unwrap(), &prix)
            .unwrap()
            .cout_moyen;
        voulus[0].nature = crate::forge::Nature::Fracture;
        let goal = Goal::new(&pb.pool, &voulus).unwrap();
        let sol = resoudre(&pb, &goal, &prix).unwrap();
        let plan = plan_depuis(&sol);
        eprintln!(
            "libre {libre} fracturée {} {:?}",
            sol.cout_moyen, plan.actions
        );
        assert!(sol.cout_moyen > libre);
        assert!(plan.actions.iter().any(|u| u.action == FRACTURING));
        let sim = simuler(&sol, &pb, 6_000);
        assert!(
            (sol.cout_moyen - sim).abs() / sim < 0.05,
            "solveur {} contre simulation {sim}",
            sol.cout_moyen
        );
    }

    #[test]
    fn bestiaire_dans_le_plan() {
        let mut pb = construire_pool(ARMURE, 84, Some("Shaper")).unwrap();
        pb.sans_influence = false;
        let voulus = [
            voulu(&pb.pool, "IncreasedLife8"),
            voulu(&pb.pool, "FireResist5"),
            voulu(&pb.pool, "ColdResist5"),
        ];
        let goal = Goal::new(&pb.pool, &voulus).unwrap();
        let prix = prix(&[
            (CHAOS, 1.0),
            (ALCHEMY, 0.5),
            (TRANSMUTATION, 0.03),
            (ALTERATION, 0.07),
            (AUGMENTATION, 0.04),
            (REGAL, 0.35),
            (EXALTED, 8.0),
            (ANNULMENT, 3.0),
            (SCOURING, 0.8),
            ("Farric Lynx Alpha", 0.5),
            ("Farric Wolf Alpha", 0.5),
            ("Fenumal Devourer", 1.0),
            (CRAICIC_MAW, 1.0),
            (CRAICIC_CROAKER, 2.0),
        ]);
        let sol = resoudre(&pb, &goal, &prix).unwrap();
        let plan = plan_depuis(&sol);
        eprintln!("{} {:?}", sol.cout_moyen, plan.actions);
        assert!(
            plan.actions
                .iter()
                .any(|u| u.action.starts_with("Bestiaire"))
        );
        let sim = simuler(&sol, &pb, 6_000);
        assert!(
            (sol.cout_moyen - sim).abs() / sim < 0.05,
            "solveur {} contre simulation {sim}",
            sol.cout_moyen
        );
    }

    #[test]
    fn eldritch_dans_le_plan() {
        // Eater dominant : les monnaies Eldritch ne touchent que les suffixes. On garde la vie (préfixe)
        // et on relance les résistances.
        let mut pb = construire_pool(ARMURE, 84, None).unwrap();
        let voulus = [
            voulu(&pb.pool, "IncreasedLife9"),
            voulu(&pb.pool, "FireResist6"),
            voulu(&pb.pool, "ColdResist6"),
        ];
        let goal = Goal::new(&pb.pool, &voulus).unwrap();
        let prix = prix(&[
            (CHAOS, 1.0),
            (ALCHEMY, 0.5),
            (ELDRITCH_CHAOS, 2.0),
            (ELDRITCH_EXALTED, 1.5),
            (ELDRITCH_ANNULMENT, 4.0),
        ]);
        let sans = resoudre(&pb, &goal, &prix).unwrap().cout_moyen;
        pb.eldritch = Some(Slot::Suffix);
        let sol = resoudre(&pb, &goal, &prix).unwrap();
        let plan = plan_depuis(&sol);
        eprintln!("sans {sans} avec {} {:?}", sol.cout_moyen, plan.actions);
        assert!(sol.cout_moyen < sans * 0.8);
        assert!(plan.actions.iter().any(|u| u.action == ELDRITCH_CHAOS));
        let sim = simuler(&sol, &pb, 6_000);
        assert!(
            (sol.cout_moyen - sim).abs() / sim < 0.05,
            "solveur {} contre simulation {sim}",
            sol.cout_moyen
        );
        // Objet influencé : pas d'implicites Eldritch, donc pas de monnaies Eldritch.
        pb.influence = Some("Shaper".into());
        let sol = resoudre(&pb, &goal, &prix).unwrap();
        assert!((sol.cout_moyen - sans).abs() < 1e-6);
    }

    #[test]
    fn eldritch_exarch_prefixes_et_annulment() {
        // Exarch dominant : deux préfixes voulus, relancés sans toucher aux suffixes ; l'Exalted et
        // l'Annulment Eldritch sont aussi proposés.
        let mut pb = construire_pool(ARMURE, 84, None).unwrap();
        pb.eldritch = Some(Slot::Prefix);
        let voulus = [
            voulu(&pb.pool, "IncreasedLife9"),
            voulu(
                &pb.pool,
                "LocalIncreasedPhysicalDamageReductionRatingPercent7",
            ),
        ];
        let goal = Goal::new(&pb.pool, &voulus).unwrap();
        let prix = prix(&[
            (CHAOS, 1.0),
            (ALCHEMY, 0.5),
            (ELDRITCH_CHAOS, 2.0),
            (ELDRITCH_EXALTED, 0.5),
            (ELDRITCH_ANNULMENT, 0.5),
        ]);
        let sol = resoudre(&pb, &goal, &prix).unwrap();
        let plan = plan_depuis(&sol);
        eprintln!("{} {:?}", sol.cout_moyen, plan.actions);
        assert!(
            plan.actions
                .iter()
                .any(|u| u.action.starts_with("Eldritch"))
        );
        let sim = simuler(&sol, &pb, 6_000);
        assert!(
            (sol.cout_moyen - sim).abs() / sim < 0.05,
            "solveur {} contre simulation {sim}",
            sol.cout_moyen
        );
    }

    #[test]
    fn mod_voile_dans_le_plan() {
        // « % increased maximum Life and Mana » n'existe que voilé : sans monnaie voilée, pas de plan.
        let pb = construire_pool(ARMURE, 84, None).unwrap();
        assert!(!pb.mods_voiles.is_empty());
        let voulus = [
            voulu(&pb.pool, "IncreasedLife9"),
            voulu(&pb.pool, "JunMasterVeiledPercentageLifeAndMana"),
        ];
        let goal = Goal::new(&pb.pool, &voulus).unwrap();
        let mut prix = prix(&[
            (CHAOS, 1.0),
            (ALCHEMY, 0.5),
            (EXALTED, 0.5),
            (ANNULMENT, 3.0),
        ]);
        assert!(resoudre(&pb, &goal, &prix).is_none());
        prix.insert(VEILED_CHAOS.into(), 4.0);
        prix.insert(VEILED_EXALTED.into(), 6.0);
        let sol = resoudre(&pb, &goal, &prix).unwrap();
        let plan = plan_depuis(&sol);
        eprintln!("{} {:?}", sol.cout_moyen, plan.actions);
        assert!(plan.actions.iter().any(|u| u.action.starts_with("Veiled")));
        let sim = simuler(&sol, &pb, 6_000);
        assert!(
            (sol.cout_moyen - sim).abs() / sim < 0.05,
            "solveur {} contre simulation {sim}",
            sol.cout_moyen
        );
    }

    #[test]
    fn devoilement_somme_a_un() {
        let pb = construire_pool(ARMURE, 84, None).unwrap();
        let voulus = [
            voulu(&pb.pool, "JunMasterVeiledPercentageLifeAndMana"),
            voulu(&pb.pool, "JunMasterVeiledBlockPercent"),
        ];
        let goal = Goal::new(&pb.pool, &voulus).unwrap();
        let mut prix = cote_marche();
        prix.insert(VEILED_CHAOS.into(), 4.0);
        prix.insert(VEILED_EXALTED.into(), 6.0);
        let sol = resoudre(&pb, &goal, &prix).unwrap();
        let m = &sol.m;
        assert_eq!(m.voulus_voiles, 0b11);
        for presents in [0u8, 1, 2] {
            let d = m.choix_devoilement(0, presents);
            let total: f64 = d.iter().map(|x| x.0).sum();
            assert!((total - 1.0).abs() < 1e-9, "{total}");
            // Trois choix parmi les préfixes voilés : un voulu absent sort assez souvent.
            for k in 0..2 {
                let p: f64 = d.iter().filter(|x| x.1 == Some(k)).map(|x| x.0).sum();
                if presents & (1 << k) != 0 {
                    assert_eq!(p, 0.0);
                } else {
                    assert!(p > 0.2, "voulu {k} : {p}");
                }
            }
        }
    }

    #[test]
    fn multimod_finit_deux_voulus() {
        // Deux résistances craftables à l'établi : avec un Divine bon marché, le plan finit par
        // « Can have up to 3 Crafted Modifiers » puis les deux crafts.
        let pb = construire_pool(ARMURE, 84, None).unwrap();
        let voulus = [
            voulu(&pb.pool, "IncreasedLife9"),
            voulu(&pb.pool, "FireResist4"),
            voulu(&pb.pool, "ColdResist4"),
        ];
        let goal = Goal::new(&pb.pool, &voulus).unwrap();
        // Sans Exalted ni Essence : sans multimod, il faut tirer au Chaos au moins une résistance.
        let sans_divine = prix(&[
            (CHAOS, 1.0),
            (ALCHEMY, 0.5),
            (ALTERATION, 0.07),
            (TRANSMUTATION, 0.03),
            (SCOURING, 0.78),
            (REGAL, 0.35),
        ]);
        let cher = resoudre(&pb, &goal, &sans_divine).unwrap();
        assert!(cher.m.multimod.is_some());
        let mut prix = sans_divine.clone();
        prix.insert("Divine Orb".into(), 1.0);
        let sol = resoudre(&pb, &goal, &prix).unwrap();
        let plan = plan_depuis(&sol);
        eprintln!(
            "cher {} bon marché {} {:?}",
            cher.cout_moyen, sol.cout_moyen, plan.actions
        );
        assert!(sol.cout_moyen < cher.cout_moyen);
        assert!(
            plan.actions
                .iter()
                .any(|u| u.action.contains("Can have up to 3 Crafted Modifiers"))
        );
        let sim = simuler(&sol, &pb, 6_000);
        assert!(
            (sol.cout_moyen - sim).abs() / sim < 0.05,
            "solveur {} contre simulation {sim}",
            sol.cout_moyen
        );
    }

    #[test]
    fn harvest_dans_le_plan() {
        // Reforge « including a Life modifier » : la vie est garantie, il reste les résistances.
        let pb = construire_pool(ARMURE, 84, None).unwrap();
        let voulus = [
            voulu(&pb.pool, "IncreasedLife9"),
            voulu(&pb.pool, "FireResist6"),
        ];
        let goal = Goal::new(&pb.pool, &voulus).unwrap();
        let sans_lifeforce = prix(&[(CHAOS, 1.0), (ALCHEMY, 0.5)]);
        let sans = resoudre(&pb, &goal, &sans_lifeforce).unwrap().cout_moyen;
        let mut avec = sans_lifeforce.clone();
        for (n, p) in [(WILD, 0.01), (VIVID, 0.05), (PRIMAL, 0.02)] {
            avec.insert(n.into(), p);
        }
        let sol = resoudre(&pb, &goal, &avec).unwrap();
        // Étiquettes des voulus seulement : vie, défenses éventuelles, feu, élémentaire…
        assert!(
            sol.m
                .recoltes
                .iter()
                .any(|r| r.libelle == "Harvest : Reforge life")
        );
        assert!(
            sol.m
                .recoltes
                .iter()
                .all(|r| r.libelle != "Harvest : Reforge minion")
        );
        let plan = plan_depuis(&sol);
        eprintln!("sans {sans} avec {} {:?}", sol.cout_moyen, plan.actions);
        assert!(sol.cout_moyen < sans);
        assert!(plan.actions.iter().any(|u| u.action.starts_with("Harvest")));
        let sim = simuler(&sol, &pb, 6_000);
        assert!(
            (sol.cout_moyen - sim).abs() / sim < 0.05,
            "solveur {} contre simulation {sim}",
            sol.cout_moyen
        );
    }

    #[test]
    fn harvest_reforge_influence() {
        // Armure Shaper : un mod Shaper voulu, garanti par « Reforge Influence » ; la simulation exacte
        // tire le mod garanti parmi les seuls mods d'influence.
        let pb = construire_pool(ARMURE, 84, Some("Shaper")).unwrap();
        let shaper = pb
            .pool
            .affixes
            .iter()
            .enumerate()
            .filter(|(i, a)| {
                a.weight > 0
                    && pb.influence_mods[*i].as_deref() == Some("Shaper")
                    && a.req_ilvl <= 84
            })
            .max_by_key(|(_, a)| a.weight)
            .map(|(_, a)| a.id.clone())
            .unwrap();
        let voulus = [voulu(&pb.pool, &shaper)];
        let goal = Goal::new(&pb.pool, &voulus).unwrap();
        let mut p = prix(&[(CHAOS, 1.0), (ALCHEMY, 0.5)]);
        p.insert(PRIMAL.into(), 0.0001);
        let sol = resoudre(&pb, &goal, &p).unwrap();
        let r = sol
            .m
            .recoltes
            .iter()
            .find(|r| r.libelle == "Harvest : Reforge Influence")
            .expect("Reforge Influence proposé");
        assert!(r.influence && !r.augment);
        let plan = plan_depuis(&sol);
        eprintln!("{shaper} {} {:?}", sol.cout_moyen, plan.actions);
        let sim = simuler(&sol, &pb, 6_000);
        assert!(
            (sol.cout_moyen - sim).abs() / sim < 0.05,
            "solveur {} contre simulation {sim}",
            sol.cout_moyen
        );
        // sans influence voulue : pas de Reforge Influence
        let neutre = [voulu(&pb.pool, "IncreasedLife9")];
        let goal = Goal::new(&pb.pool, &neutre).unwrap();
        let sol = resoudre(&pb, &goal, &p).unwrap();
        assert!(sol.m.recoltes.iter().all(|r| !r.influence));
    }

    #[test]
    fn harvest_augment_meme_loi_que_le_moteur() {
        // Loi de l'Augment fire du modèle contre l'Augment exact, sur un objet Rare à trois mods.
        let pb = construire_pool(ARMURE, 84, None).unwrap();
        let pool = &pb.pool;
        let voulus = [voulu(pool, "IncreasedLife9"), voulu(pool, "FireResist6")];
        let goal = Goal::new(pool, &voulus).unwrap();
        let prix = prix(&[(CHAOS, 1.0), (ALCHEMY, 0.5), (WILD, 0.01)]);
        let mut sol = resoudre(&pb, &goal, &prix).unwrap();
        let idx = |id: &str| pool.affixes.iter().position(|a| a.id == id).unwrap() as u16;
        let o = Objet {
            rarete: Rarete::Rare,
            mods: vec![idx("IncreasedLife9"), idx("Strength3"), idx("ColdResist3")],
            meta: Meta::Aucun,
            pur: false,
        };
        let m = &mut sol.m;
        let e = abstrait(m, pool, &o);
        let mut v = Vec::new();
        let i = m.etat(e, &mut v);
        let j = m
            .recoltes
            .iter()
            .position(|r| r.augment && r.libelle == "Harvest : Augment fire")
            .unwrap();
        let actions = m.actions(i, &mut v);
        let a = actions
            .iter()
            .find(|a| a.genre == Genre::Augment(j))
            .unwrap();
        let Issue::Etats(loi) = &a.issue else {
            panic!("issue attendue : états")
        };
        let mut attendu: BTreeMap<Etat, f64> = BTreeMap::new();
        for &(k, p) in loi {
            *attendu.entry(m.etats[k]).or_default() += p;
        }
        let mut rng = SmallRng::seed_from_u64(5);
        let n = 200_000;
        let mut vu: BTreeMap<Etat, f64> = BTreeMap::new();
        for _ in 0..n {
            let mut x = o.clone();
            augment_exact(
                pool,
                84,
                &mut x,
                m.cap_rare,
                m.recoltes[j].requis,
                &[],
                &mut rng,
            );
            *vu.entry(abstrait(m, pool, &x)).or_default() += 1.0 / n as f64;
        }
        let ecart: f64 = attendu
            .keys()
            .chain(vu.keys())
            .collect::<HashSet<_>>()
            .into_iter()
            .map(|s| (attendu.get(s).unwrap_or(&0.0) - vu.get(s).unwrap_or(&0.0)).abs())
            .sum();
        assert!(ecart < 0.02, "écart {ecart} : {attendu:?} contre {vu:?}");
    }

    /// Cas recoupés avec l'émulateur Craft of Exile (`tools/theorycraft/coe_emulateur.js`) : chance de
    /// réussir en une action, selon le modèle du solveur.
    ///
    ///     CAS=cas.json cargo test -p poe2-core --release --lib exporter_cas_emulateur -- --ignored
    #[test]
    #[ignore = "export manuel, voir la doc"]
    fn exporter_cas_emulateur() {
        let chemin = std::env::var("CAS").expect("variable CAS");
        const ANNEAU: &str = "Metadata/Items/Rings/Ring12";
        struct Cas {
            nom: &'static str,
            base: &'static str,
            ilvl: u32,
            influence: Option<&'static str>,
            eldritch: Option<Slot>,
            voulus: &'static [&'static str],
            depart: &'static [&'static str],
            action: &'static str,
        }
        let cas = [
            Cas {
                nom: "Chaos (référence)",
                base: ARMURE,
                ilvl: 84,
                influence: None,
                eldritch: None,
                voulus: &["IncreasedLife9", "FireResist6"],
                depart: &[],
                action: "chaos",
            },
            Cas {
                nom: "Eldritch Chaos, Eater dominant",
                base: ARMURE,
                ilvl: 84,
                influence: None,
                eldritch: Some(Slot::Suffix),
                voulus: &["IncreasedLife9", "FireResist6", "ColdResist6"],
                depart: &["IncreasedLife9"],
                action: "eldritch_chaos",
            },
            Cas {
                nom: "Eldritch Exalted, Exarch dominant",
                base: ARMURE,
                ilvl: 84,
                influence: None,
                eldritch: Some(Slot::Prefix),
                voulus: &[
                    "IncreasedLife9",
                    "LocalIncreasedPhysicalDamageReductionRatingPercent7",
                ],
                depart: &["IncreasedLife9", "FireResist4"],
                action: "eldritch_exalt",
            },
            Cas {
                nom: "Veiled Chaos",
                base: ARMURE,
                ilvl: 84,
                influence: None,
                eldritch: None,
                voulus: &["JunMasterVeiledPercentageLifeAndMana"],
                depart: &[],
                action: "veiled_chaos",
            },
            Cas {
                nom: "Harvest Reforge Life",
                base: ARMURE,
                ilvl: 84,
                influence: None,
                eldritch: None,
                voulus: &["IncreasedLife9", "FireResist6"],
                depart: &[],
                action: "harvest_reforge:life",
            },
            Cas {
                nom: "Harvest Augment Fire",
                base: ARMURE,
                ilvl: 84,
                influence: None,
                eldritch: None,
                voulus: &["IncreasedLife9", "FireResist6"],
                depart: &["IncreasedLife9", "Strength3", "ColdResist3"],
                action: "harvest_augment:fire",
            },
            Cas {
                nom: "Chaos, double influence Hunter + Shaper",
                base: ANNEAU,
                ilvl: 86,
                influence: Some("Hunter+Shaper"),
                eldritch: None,
                voulus: &[
                    "CriticalStrikeChanceUber3_",
                    "PoisonDamageAndDurationInfluence3__",
                ],
                depart: &[],
                action: "chaos",
            },
            Cas {
                nom: "Foulborn Exalted",
                base: ARMURE,
                ilvl: 84,
                influence: None,
                eldritch: None,
                voulus: &["IncreasedLife9", "FireResist6"],
                depart: &["IncreasedLife9", "Strength3"],
                action: "foulborn_exalt",
            },
            Cas {
                nom: "Foulborn Exalted, tier haut",
                base: ARMURE,
                ilvl: 84,
                influence: None,
                eldritch: None,
                voulus: &["IncreasedLife10", "Strength3"],
                depart: &["Strength3", "ColdResist3"],
                action: "foulborn_exalt",
            },
            Cas {
                nom: "Shaper's Exalted sur base sans influence",
                base: ARMURE,
                ilvl: 84,
                influence: Some("Shaper"),
                eldritch: None,
                voulus: &["IncreasedLife9", "LocalIncreaseSocketedActiveGemLevelUber1"],
                depart: &["IncreasedLife9", "Strength3"],
                action: "conqueror",
            },
            Cas {
                nom: "Hunter's Exalted sur anneau sans influence",
                base: ANNEAU,
                ilvl: 86,
                influence: Some("Hunter"),
                eldritch: None,
                voulus: &["PoisonDamageAndDurationInfluence3__"],
                depart: &["FireResist4", "Strength3"],
                action: "conqueror",
            },
            Cas {
                nom: "Farric Lynx Alpha (suffixe ajouté, préfixe retiré)",
                base: ARMURE,
                ilvl: 84,
                influence: None,
                eldritch: None,
                voulus: &["IncreasedLife9", "FireResist6"],
                depart: &[
                    "IncreasedLife9",
                    "LocalIncreasedPhysicalDamageReductionRatingPercent4",
                    "ColdResist3",
                ],
                action: "lynx",
            },
            Cas {
                nom: "Farric Wolf Alpha (préfixe ajouté, suffixe retiré)",
                base: ARMURE,
                ilvl: 84,
                influence: None,
                eldritch: None,
                voulus: &["IncreasedLife9", "FireResist6"],
                depart: &["FireResist6", "Strength3", "ColdResist3"],
                action: "wolf",
            },
            Cas {
                nom: "Harvest Reforge More Likely (2 voulus présents)",
                base: ARMURE,
                ilvl: 84,
                influence: None,
                eldritch: None,
                voulus: &["IncreasedLife9", "FireResist6"],
                depart: &["IncreasedLife9", "FireResist6", "Strength3"],
                action: "harvest_special:more",
            },
            Cas {
                nom: "Harvest Reforge More Likely (1 voulu, 2 autres)",
                base: ARMURE,
                ilvl: 84,
                influence: None,
                eldritch: None,
                voulus: &["IncreasedLife9", "FireResist6"],
                depart: &[
                    "IncreasedLife9",
                    "ColdResist3",
                    "LocalIncreasedPhysicalDamageReductionRatingPercent4",
                ],
                action: "harvest_special:more",
            },
            Cas {
                nom: "Harvest Reforge Less Likely (3 autres)",
                base: ARMURE,
                ilvl: 84,
                influence: None,
                eldritch: None,
                voulus: &["IncreasedLife9", "FireResist6"],
                depart: &[
                    "Strength3",
                    "ColdResist3",
                    "LocalIncreasedPhysicalDamageReductionRatingPercent4",
                ],
                action: "harvest_special:less",
            },
        ];
        let prix = cote_marche();
        let mut sortie = Vec::new();
        for c in &cas {
            let mut pb = construire_pool(c.base, c.ilvl, c.influence).unwrap();
            pb.eldritch = c.eldritch;
            pb.sans_influence = c.action == "conqueror";
            let pool = pb.pool.clone();
            let voulus: Vec<WantedAffix> = c.voulus.iter().map(|id| voulu(&pool, id)).collect();
            let goal = Goal::new(&pool, &voulus).unwrap();
            let mut tous = prix.clone();
            for n in [
                ELDRITCH_CHAOS,
                ELDRITCH_EXALTED,
                ELDRITCH_ANNULMENT,
                VEILED_CHAOS,
                VEILED_EXALTED,
                FOULBORN_EXALTED,
                "Farric Lynx Alpha",
                "Farric Wolf Alpha",
            ] {
                tous.insert(n.into(), 1.0);
            }
            if let Some(inf) = c.influence.filter(|_| pb.sans_influence) {
                tous.insert(exalted_influence(inf), 1.0);
            }
            for n in [WILD, VIVID, PRIMAL] {
                tous.insert(n.into(), 0.01);
            }
            let mut sol = resoudre(&pb, &goal, &tous).unwrap();
            let m = &mut sol.m;
            let idx = |id: &str| pool.affixes.iter().position(|a| a.id == id).unwrap() as u16;
            let o = Objet {
                rarete: Rarete::Rare,
                mods: c.depart.iter().map(|id| idx(id)).collect(),
                meta: Meta::Aucun,
                pur: false,
            };
            let e = abstrait(m, &pool, &o);
            let reussite = |m: &Modele, loi: &[(f64, Etat)]| -> f64 {
                let t: f64 = loi.iter().map(|x| x.0).sum();
                loi.iter()
                    .filter(|x| m.reussi(&x.1))
                    .map(|x| x.0)
                    .sum::<f64>()
                    / t
            };
            let depuis_loi = |l: HashMap<Etat, f64>| -> Vec<(f64, Etat)> {
                l.into_iter().map(|(e, p)| (p, e)).collect()
            };
            let (action, tag) = c.action.split_once(':').unwrap_or((c.action, ""));
            let p = match action {
                "chaos" => reussite(m, &depuis_loi(m.loi(&Cle::Rare))),
                "eldritch_chaos" => {
                    let k = m.eldritch.unwrap();
                    let o2 = 1 - k;
                    let mq = m.masque(o2);
                    let cle = Cle::Eldritch(k, e.meta, e.bons & mq, e.bloques & mq, e.autres[o2]);
                    reussite(m, &depuis_loi(m.loi(&cle)))
                }
                "eldritch_exalt" => {
                    let k = m.eldritch.unwrap();
                    reussite(m, &m.un_mod_cote(&e, 0, Some(k)))
                }
                "veiled_chaos" => reussite(m, &depuis_loi(m.loi(&Cle::Voile))),
                "foulborn_exalt" => reussite(m, &m.un_mod(&e, m.foulborn)),
                "conqueror" => {
                    let (_, v) = m.influence_seule.clone().unwrap();
                    let mut s = e;
                    s.pur = false;
                    reussite(m, &m.un_mod(&s, v))
                }
                "lynx" | "wolf" => {
                    let c = if action == "lynx" { 1 } else { 0 };
                    let mut v = Vec::new();
                    let i = m.etat(e, &mut v);
                    let acts = m.actions(i, &mut v);
                    let a = acts.iter().find(|a| a.genre == Genre::Bascule(c)).unwrap();
                    let Issue::Etats(l) = &a.issue else { panic!() };
                    l.iter()
                        .filter(|(k, _)| m.reussi(&m.etats[*k]))
                        .map(|x| x.1)
                        .sum()
                }
                "harvest_special" => {
                    let v = m.tirage_probable(tag == "more", &e);
                    reussite(m, &depuis_loi(m.loi(&Cle::Probable(v))))
                }
                "harvest_reforge" | "harvest_augment" => {
                    let augment = action == "harvest_augment";
                    let j = m
                        .recoltes
                        .iter()
                        .position(|r| {
                            r.augment == augment && r.libelle.ends_with(&format!(" {tag}"))
                        })
                        .unwrap();
                    if augment {
                        let mut v = Vec::new();
                        let i = m.etat(e, &mut v);
                        let acts = m.actions(i, &mut v);
                        let a = acts.iter().find(|a| a.genre == Genre::Augment(j)).unwrap();
                        let Issue::Etats(l) = &a.issue else { panic!() };
                        l.iter()
                            .filter(|(k, _)| m.reussi(&m.etats[*k]))
                            .map(|x| x.1)
                            .sum()
                    } else {
                        reussite(m, &depuis_loi(m.loi(&Cle::Recolte(j))))
                    }
                }
                _ => unreachable!(),
            };
            let acceptes: Vec<Vec<String>> = (0..goal.len())
                .map(|k| {
                    pool.affixes
                        .iter()
                        .enumerate()
                        .filter(|(i, a)| {
                            matches!(goal.classify(&pool, *i as u16), Class::Wanted(j) if j == k && cote(a.slot) == m.cotes[k])
                        })
                        .map(|(_, a)| a.id.clone())
                        .collect()
                })
                .collect();
            sortie.push(serde_json::json!({
                "nom": c.nom, "base": c.base, "ilvl": c.ilvl, "influence": c.influence,
                "eldritch": c.eldritch.map(|s| if s == Slot::Prefix { "exarch" } else { "eater" }),
                "depart": c.depart, "action": c.action, "acceptes": acceptes, "augur": p,
            }));
        }
        std::fs::write(chemin, serde_json::to_string_pretty(&sortie).unwrap()).unwrap();
    }

    #[test]
    #[ignore = "export pour le test complet : CAS=fichier.json cargo test --release -p poe2-core -- --ignored exporter_test_complet_poe1"]
    fn exporter_test_complet_poe1() {
        // Une base par classe (la plus haute hors bases expérimentales), plus les bases
        // expérimentales de Heist qui changent le plafond d'affixes ou les influences ; ilvl 84, sans
        // influence. Crafts : Alteration (une famille), puis Chaos, fossile seul et Harvest Reforge
        // sur deux familles (le préfixe et le suffixe les plus fréquents). Chance d'un essai selon le
        // modèle du solveur.
        use super::super::donnees::bases;
        let chemin = std::env::var("CAS").unwrap_or_else(|_| "test-complet-poe1.json".into());
        const ILVL: u32 = 84;
        let experimentales: std::collections::HashSet<String> = super::super::donnees::donnees()
            .unwrap()
            .bases
            .iter()
            .filter(|b| b.tags.iter().any(|t| t == "experimental_base"))
            .map(|b| b.id.clone())
            .collect();
        let toutes = bases().unwrap();
        let mut classes: BTreeMap<String, super::super::donnees::BaseVue> = BTreeMap::new();
        for b in toutes.iter().filter(|b| !experimentales.contains(&b.id)) {
            let e = classes.entry(b.classe.clone()).or_insert_with(|| b.clone());
            if b.niveau_drop > e.niveau_drop || (b.niveau_drop == e.niveau_drop && b.id < e.id) {
                *e = b.clone();
            }
        }
        for n in [
            "Simplex Amulet",
            "Focused Amulet",
            "Astrolabe Amulet",
            "Composite Ring",
            "Cogwork Ring",
            "Ratcheting Ring",
            "Crimson Jewel",
            "Hypnotic Eye Jewel",
            "Hallowed Life Flask",
        ] {
            let b = toutes.iter().find(|b| b.nom == n).unwrap();
            classes.insert(n.to_string(), b.clone());
        }
        let mut prix = cote_marche();
        for n in [WILD, VIVID, PRIMAL] {
            prix.insert(n.into(), 0.01);
        }
        // CLASSES=Jewel,LifeFlask : seulement ces classes
        let filtre = std::env::var("CLASSES").ok();
        let mut sortie = Vec::new();
        for (classe, b) in &classes {
            if filtre
                .as_deref()
                .is_some_and(|f| !f.split(',').any(|c| c == classe))
            {
                continue;
            }
            let Ok(pb) = construire_pool(&b.id, ILVL, None) else {
                eprintln!("{classe} : pool impossible");
                continue;
            };
            let pool = pb.pool.clone();
            let familles = |slot: Slot| {
                let mut f: BTreeMap<(GroupId, u16), u64> = BTreeMap::new();
                for a in pool
                    .affixes
                    .iter()
                    .filter(|a| a.slot == slot && a.weight > 0 && a.req_ilvl as u32 <= ILVL)
                {
                    *f.entry((a.group, a.family_id)).or_default() += a.weight as u64;
                }
                let mut v: Vec<((GroupId, u16), u64)> = f.into_iter().collect();
                v.sort_by(|x, y| y.1.cmp(&x.1).then(x.0.cmp(&y.0)));
                v.into_iter().map(|x| x.0).collect::<Vec<_>>()
            };
            let (fp, fs) = (familles(Slot::Prefix), familles(Slot::Suffix));
            if fp.len() < 2 || fs.len() < 2 {
                eprintln!("{classe} : trop peu de familles");
                continue;
            }
            // Base à plafond décalé : l'Alteration vise le côté ouvert sur un Magique, la paire n'est
            // gardée que si un Rare a les deux côtés ouverts.
            let (mp, _) = pool.cap(Rarity::Magic);
            let (rp, rs) = pool.cap(Rarity::Rare);
            let voulu_famille = |f: (GroupId, u16)| WantedAffix {
                group: f.0,
                family: f.1,
                max_tier: pool
                    .affixes
                    .iter()
                    .filter(|a| (a.group, a.family_id) == f)
                    .map(|a| a.tier)
                    .max()
                    .unwrap(),
                nature: Default::default(),
            };
            let objectifs: [(&str, Vec<WantedAffix>); 2] = [
                (
                    "un",
                    vec![voulu_famille(if mp > 0 { fp[0] } else { fs[0] })],
                ),
                ("deux", vec![voulu_famille(fp[0]), voulu_famille(fs[0])]),
            ];
            for (genre, voulus) in objectifs {
                if genre == "deux" && (rp == 0 || rs == 0) {
                    continue;
                }
                let goal = Goal::new(&pool, &voulus).unwrap();
                let Some(mut sol) = resoudre(&pb, &goal, &prix) else {
                    eprintln!("{classe} {genre} : pas de solution");
                    continue;
                };
                let m = &mut sol.m;
                let reussite = |m: &Modele, l: HashMap<Etat, f64>| -> f64 {
                    let t: f64 = l.values().sum();
                    l.iter().filter(|x| m.reussi(x.0)).map(|x| x.1).sum::<f64>() / t
                };
                let acceptes: Vec<Vec<String>> = (0..goal.len())
                    .map(|k| {
                        pool.affixes
                            .iter()
                            .enumerate()
                            .filter(|(i, a)| {
                                matches!(goal.classify(&pool, *i as u16), Class::Wanted(j) if j == k && cote(a.slot) == m.cotes[k])
                            })
                            .map(|(_, a)| a.id.clone())
                            .collect()
                    })
                    .collect();
                let familles: Vec<String> = voulus
                    .iter()
                    .map(|v| {
                        pool.affixes
                            .iter()
                            .find(|a| a.group == v.group && a.family_id == v.family)
                            .map(|a| a.family.clone())
                            .unwrap_or_default()
                    })
                    .collect();
                let mut crafts: Vec<(String, Vec<String>, f64)> = Vec::new();
                if genre == "un" || pool.magique_seulement {
                    // flacon ou teinture : l'Alteration seulement, un ou deux mods
                    crafts.push((
                        "alteration".into(),
                        vec![],
                        reussite(m, m.loi(&Cle::Magique)),
                    ));
                } else {
                    crafts.push(("chaos".into(), vec![], reussite(m, m.loi(&Cle::Rare))));
                    let j = m
                        .fossiles
                        .iter()
                        .position(|f| f.force.is_none() && f.monnaies.len() == 2)
                        .or_else(|| m.fossiles.iter().position(|f| f.force.is_none()));
                    if let Some(j) = j {
                        let fossiles =
                            m.fossiles[j].monnaies[..m.fossiles[j].monnaies.len() - 1].to_vec();
                        crafts.push((
                            "fossil".into(),
                            fossiles,
                            reussite(m, m.loi(&Cle::Fossiles(j))),
                        ));
                    }
                    if let Some(j) = m.recoltes.iter().position(|r| !r.augment) {
                        let tag = m.recoltes[j]
                            .libelle
                            .rsplit(' ')
                            .next()
                            .unwrap()
                            .to_string();
                        crafts.push((
                            format!("harvest_reforge:{tag}"),
                            vec![],
                            reussite(m, m.loi(&Cle::Recolte(j))),
                        ));
                    }
                }
                for (action, fossiles, p) in crafts {
                    sortie.push(serde_json::json!({
                        "nom": format!("{classe} {}", action.split(':').next().unwrap()),
                        "classe": classe, "base": b.id, "base_nom": b.nom, "ilvl": ILVL,
                        "influence": null, "eldritch": null, "depart": [], "action": action,
                        "fossiles": fossiles, "familles": familles, "acceptes": acceptes, "augur": p,
                    }));
                }
            }
        }
        std::fs::write(chemin, serde_json::to_string_pretty(&sortie).unwrap()).unwrap();
    }

    #[test]
    fn dispersion_du_cout_coherente() {
        // La simulation du plan sur le graphe du solveur retrouve son coût moyen, et ses quantiles
        // sont croissants : médiane ≤ 9 sur 10 ≤ 99 sur 100.
        let pb = construire_pool(ARMURE, 84, None).unwrap();
        let voulus = [
            voulu(&pb.pool, "IncreasedLife8"),
            voulu(&pb.pool, "FireResist4"),
        ];
        let goal = Goal::new(&pb.pool, &voulus).unwrap();
        let prix = cote_marche();
        let plan = plan(&pb, &goal, &prix).unwrap();
        let sim = plan.simulation.as_ref().expect("simulation");
        assert_eq!(sim.quantiles.len(), QUANTILES + 1);
        assert!(sim.quantiles.windows(2).all(|w| w[0] <= w[1]));
        assert!(sim.mediane <= sim.p90 && sim.p90 <= sim.p99);
        assert!(sim.essais >= CRAFTS_MIN as u64);
        let moyenne = sim.moyenne;
        assert!(
            (moyenne - plan.cout_moyen).abs() / plan.cout_moyen < 0.03,
            "moyenne simulée {moyenne} contre {}",
            plan.cout_moyen
        );
        // Même graine : même résultat (pas de chiffres qui bougent d'un calcul à l'autre).
        let encore = super::plan(&pb, &goal, &prix).unwrap();
        assert_eq!(encore.simulation, plan.simulation);
    }

    #[test]
    #[ignore = "simulation longue en debug : cargo test --release -p poe2-core -- --ignored metamods"]
    fn metamods_et_exalted_chers() {
        // Metamods bon marché, Exalted cher : le plan passe par les verrous, et la simulation exacte
        // de cette politique (Chaos, Scouring et Annulment verrouillés) doit retrouver son coût.
        let pb = construire_pool(ARMURE, 84, None).unwrap();
        let voulus = [
            voulu(&pb.pool, "IncreasedLife9"),
            voulu(&pb.pool, "FireResist6"),
            voulu(&pb.pool, "ColdResist6"),
            voulu(&pb.pool, "LightningResist6"),
        ];
        let goal = Goal::new(&pb.pool, &voulus).unwrap();
        let mut prix = cote_marche();
        prix.insert(EXALTED.into(), 15.0);
        prix.insert("Divine Orb".into(), 1.0);
        let sol = resoudre(&pb, &goal, &prix).unwrap();
        let plan = plan_depuis(&sol);
        eprintln!("{:?}", plan.actions);
        assert!(
            plan.actions
                .iter()
                .any(|u| u.action.contains("verrouillés")),
            "aucun verrou dans le plan"
        );
        let sim = simuler(&sol, &pb, 20_000);
        eprintln!("solveur {} simulation {sim}", sol.cout_moyen);
        assert!(
            (sol.cout_moyen - sim).abs() / sim < 0.05,
            "solveur {} contre simulation {sim}",
            sol.cout_moyen
        );
    }

    #[test]
    fn objet_fracture_garde_son_mod() {
        // Glorious Plate rare : vie fracturée (voulue), un mauvais suffixe ; on veut vie + feu + froid.
        let pb = construire_pool(ARMURE, 84, None).unwrap();
        let pool = &pb.pool;
        let idx = |id: &str| pool.affixes.iter().position(|a| a.id == id).unwrap() as u16;
        let goal = Goal::new(
            pool,
            &[
                voulu(pool, "IncreasedLife8"),
                voulu(pool, "FireResist4"),
                voulu(pool, "ColdResist4"),
            ],
        )
        .unwrap();
        let vie = idx("IncreasedLife8");
        let autre = idx("LightningResist1");
        let prix = cote_marche();
        let objet = ObjetSolveur {
            rarete: Rarity::Rare,
            mods: vec![vie, autre],
            inconnus: [0, 0],
            metamod: None,
            fractures: vec![vie],
            corrompu: false,
        };
        let sol = resoudre_depuis(&pb, &goal, &prix, Some(&objet)).expect("plan");
        // Aucun état du modèle n'a perdu la vie fracturée.
        assert!(
            sol.m.etats.iter().all(|e| e.bons & 1 != 0),
            "vie fracturée perdue"
        );
        // Le même objet sans fracture coûte plus cher : la vie peut partir.
        let libre = ObjetSolveur {
            fractures: Vec::new(),
            ..objet.clone()
        };
        let sans = resoudre_depuis(&pb, &goal, &prix, Some(&libre)).expect("plan");
        assert!(
            sol.cout_moyen <= sans.cout_moyen + 1e-9,
            "{} contre {}",
            sol.cout_moyen,
            sans.cout_moyen
        );
        let depart = Objet {
            rarete: Rarete::Rare,
            mods: vec![vie, autre],
            meta: Meta::Aucun,
            pur: false,
        };
        let simule = simuler_depuis(&sol, &pb, 20_000, &depart, &[vie]);
        let ecart = (simule - sol.cout_moyen).abs() / sol.cout_moyen;
        assert!(
            ecart < 0.08,
            "simulé {simule}, calculé {} ({ecart})",
            sol.cout_moyen
        );
    }
}
