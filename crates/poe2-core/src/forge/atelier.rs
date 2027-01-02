//! Forge côté application : données embarquées, bases prises en charge, affixes d'une base et
//! plan de craft (solveur + vérification sur le moteur exact), prêts à sérialiser pour le
//! panneau.
//!
//! Données : `data/forge.json.gz`, produit par `tools/gamedata/forge_data.py` (tables RePoE et
//! relevé de poids poe2db, estimations de Krakenbul sous CC BY-NC-SA 3.0 : l'attribution
//! accompagne chaque réponse, voir [`Attribution`]).

use super::catalogue::{
    CLASSES_AUGMENT, CLASSES_MARTIALES, ELEMENTS, EMOTIONS, FLUX, Flux, INFUSER, MARQUES, MONNAIES,
    OMENS, OS, RUNES, RuneInfluence, SERLE, WHETSTONE, actions, avec_omens, combinaisons,
    desecration, id_combinee, marques_pour, os_pour, reforges, rune_par_id,
};
use super::donnees::{
    BaseTable, ErreurPool, PoolBase, RelevePoids, SansPoids, TableBases, TableMods,
    construire_pool, construire_pool_influence, depend_de,
};
use super::moteur::{Affix, AffixPool, Currency, CurrencyKind, GroupId, ItemState, Rarity, Slot};
use super::objectif::{Class, Goal, Nature, WantedAffix};
use super::prix::{BASE_NEUVE, REVENTE_BASE, SourcePrix, TablePrix};
use super::solveur::{
    Action, ActionKind, CraftPlan, FluxStep, GoalItem, MacroState, Model, PlanConfig, PlanInputs,
    ShoppingLine, SolveConfig, build_plan, solve, verify_policy_borne,
};
use super::suivi::{self, ErreurSuivi, ModLu, PlanActif, lire_objet};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, OnceLock};

/// Version du fichier `forge.json.gz` comprise par ce module.
pub const SCHEMA_DONNEES: u32 = 1;

const FORGE_GZ: &[u8] = include_bytes!("../../data/forge.json.gz");

/// Essais Monte-Carlo pour le P50 / P90 (moteur exact, graine fixe : résultat reproductible).
const ESSAIS_VERIFICATION: u64 = 4_000;
const GRAINE_VERIFICATION: u64 = 7;
/// Durée au plus de la vérification sur le moteur exact (comme le solveur, 45 s).
const DUREE_VERIFICATION: std::time::Duration = std::time::Duration::from_secs(45);
/// Pas de moteur (monnaies appliquées) au plus pour toute la vérification.
const PAS_VERIFICATION: f64 = 12_000_000.0;

/// Taille de la vérification sur le moteur exact : (essais, pas au plus par essai). Un essai interrompu
/// sort des statistiques et tire la moyenne vers le bas : sur un craft long (joyau à trois mods voulus,
/// environ 7 000 monnaies), la limite fixe de 10 000 pas en coupait 40 % et la vérification affichait
/// la moitié du vrai coût. La limite suit donc le nombre moyen de monnaies du plan (15 fois : un essai
/// sur trois millions environ dépasse), et le nombre d'essais baisse pour garder le calcul borné.
fn taille_verification(achats: &[super::solveur::ShoppingLine]) -> (u64, u32) {
    let pas: f64 = achats
        .iter()
        .map(|l| l.expected_count)
        .sum::<f64>()
        .max(1.0);
    let max_pas = (pas * 15.0).clamp(10_000.0, 5_000_000.0);
    let essais = (PAS_VERIFICATION / pas).clamp(1_000.0, ESSAIS_VERIFICATION as f64);
    (essais as u64, max_pas as u32)
}

/// Données embarquées.
#[derive(Debug, Deserialize)]
pub struct DonneesForge {
    pub schema: u32,
    pub repoe_version: String,
    pub mods: TableMods,
    pub bases: TableBases,
    pub releve: RelevePoids,
    /// Essences et Alloys, et leurs mods possibles par classe d'objet (Craft of Exile,
    /// `essences-coe.json`).
    #[serde(default)]
    pub essences: Vec<EssenceForge>,
    /// Mods de résistance équivalents des Fluxes (1.0) : lignes `[feu, froid, foudre, chaos]`
    /// d'identifiants RePoE, case vide sans mod de cet élément (Craft of Exile, `flux-coe.json`).
    #[serde(default)]
    pub flux: Vec<[Option<String>; 4]>,
}

/// Une Essence ou un Alloy : mods possibles par classe d'objet (identifiants RePoE). Plusieurs mods pour
/// une classe : un seul est posé, tiré à chances égales parmi ceux sans conflit de groupe.
#[derive(Clone, Debug, Deserialize)]
pub struct EssenceForge {
    /// Identifiant poe.ninja, qui sert aussi de clé de prix.
    pub id: String,
    pub nom: String,
    /// `lesser`, `normal`, `greater` (objet Magique, qui devient Rare) ; `perfect`, `corrupted`,
    /// `alloy`, `emotion` (objet Rare : un mod retiré, puis le mod garanti posé). Une émotion (Liquid
    /// Emotion sur joyau) liste un mod par sorte de joyau : seul celui du pool de la base compte.
    #[serde(rename = "type")]
    pub genre: String,
    pub cibles: BTreeMap<String, Vec<String>>,
}

impl EssenceForge {
    pub fn sur_rare(&self) -> bool {
        matches!(
            self.genre.as_str(),
            "perfect" | "corrupted" | "alloy" | "emotion"
        )
    }
}

/// Identifiant qui exclut toutes les Essences d'un calcul.
pub const ESSENCES: &str = "essences";

/// Au plus ce nombre d'Essences « remplisseuses » (mod garanti hors objectif) par côté et par genre :
/// les moins chères ; les autres ne changent pas le plan et alourdissent le calcul.
const MAX_ESSENCES_INUTILES: usize = 2;

/// Identifiants des Essences des données embarquées (aucun si elles sont illisibles).
pub fn ids_essences() -> impl Iterator<Item = &'static str> {
    donnees()
        .ok()
        .into_iter()
        .flat_map(|d| d.essences.iter().map(|e| e.id.as_str()))
}

#[derive(Debug, thiserror::Error)]
pub enum ErreurAtelier {
    #[error("données de Forge illisibles : {0}")]
    Donnees(String),
    #[error("base inconnue : {0}")]
    BaseInconnue(String),
    #[error("niveau d'objet invalide : {0} (1 à 100)")]
    Niveau(u32),
    #[error(transparent)]
    Pool(#[from] ErreurPool),
    #[error("objectif invalide : {0}")]
    Objectif(String),
    #[error("prix : {0}")]
    Prix(String),
    #[error("calcul impossible : {0}")]
    Solveur(String),
    #[error("objet de départ : {0}")]
    ObjetDepart(String),
    #[error("stock : {0}")]
    Stock(String),
}

fn charger() -> Result<DonneesForge, String> {
    let mut json = String::new();
    flate2::read::GzDecoder::new(FORGE_GZ)
        .read_to_string(&mut json)
        .map_err(|e| e.to_string())?;
    let mut d: DonneesForge = serde_json::from_str(&json).map_err(|e| e.to_string())?;
    if d.schema != SCHEMA_DONNEES {
        return Err(format!("schéma {} inattendu", d.schema));
    }
    d.essences
        .extend(EMOTIONS.iter().map(|(id, nom, mods)| EssenceForge {
            id: (*id).into(),
            nom: (*nom).into(),
            genre: "emotion".into(),
            cibles: BTreeMap::from([(
                "Jewel".to_string(),
                mods.iter().map(|m| (*m).to_string()).collect(),
            )]),
        }));
    Ok(d)
}

/// Données embarquées, décompressées au premier appel.
pub fn donnees() -> Result<&'static DonneesForge, ErreurAtelier> {
    static DONNEES: OnceLock<Result<DonneesForge, String>> = OnceLock::new();
    DONNEES
        .get_or_init(charger)
        .as_ref()
        .map_err(|e| ErreurAtelier::Donnees(e.clone()))
}

/// Origine des poids, à afficher avec chaque probabilité ou coût.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Attribution {
    pub source: String,
    pub licence: String,
    pub date_releve: String,
    pub repoe_version: String,
    /// Source du complément Craft of Exile (poids des mods que poe2db n'a pas mesurés).
    pub complement: Option<String>,
    pub date_complement: Option<String>,
}

fn attribution(d: &DonneesForge) -> Attribution {
    Attribution {
        source: d.releve.source.clone(),
        licence: d.releve.licence.clone(),
        date_releve: d.releve.date_releve.clone(),
        repoe_version: d.repoe_version.clone(),
        complement: d.releve.complement.as_ref().map(|c| c.source.clone()),
        date_complement: d.releve.complement.as_ref().map(|c| c.date_releve.clone()),
    }
}

/// Une base proposée dans le panneau.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BaseForge {
    pub id: String,
    pub nom: String,
    pub classe: String,
    pub niveau_drop: u32,
    /// Page de poids poe2db utilisée.
    pub page: String,
    /// Aucun poids mesuré pour cette classe : tous les mods au même poids.
    pub approximatif: bool,
    /// Mods au plus par côté (préfixes / suffixes) : 3, 2 pour un joyau, 1 pour un flacon ou un charme.
    pub max_par_cote: u8,
}

/// Bases écartées malgré des poids : leur pool ne correspond pas à celui de Craft of Exile (contrôle
/// du 08/11/2026). Energy Blade est créée par une compétence et existe en deux classes ; Craft of
/// Exile donne à Grasping Mail des mods de bijou que les tables du jeu ne lui autorisent pas.
/// Fists of Stone (gants d'Ascendance, et leur version Runeforged) ne se modifient pas : Craft of
/// Exile les marque « unmodifiable » (contrôle du 08/11/2026, seules bases concernées).
fn ecartee(nom: &str) -> bool {
    nom.starts_with("[DNT]")
        || nom == "Energy Blade"
        || nom.ends_with("Grasping Mail")
        || nom.ends_with("Fists of Stone")
}

/// Bases calculables (au moins un mod avec un poids, chez poe2db ou en complément ; les mods sans
/// poids sont écartés et signalés), triées par classe puis niveau d'apparition.
pub fn bases() -> Result<Vec<BaseForge>, ErreurAtelier> {
    static BASES: OnceLock<Vec<BaseForge>> = OnceLock::new();
    let d = donnees()?;
    Ok(BASES.get_or_init(|| calculables(d)).clone())
}

fn calculables(d: &DonneesForge) -> Vec<BaseForge> {
    let mut v: Vec<BaseForge> = d
        .bases
        .bases
        .iter()
        .filter(|b| !ecartee(&b.nom))
        .filter_map(|b| {
            let page = d.releve.page_de(b)?;
            let pb = construire_pool(&d.mods, b, 100, &d.releve).ok()?;
            // 1.0 (décision de Max du 11/12/2026) : une base garde sa place même si de nouveaux mods
            // n'ont pas encore de poids ; ils sont écartés du calcul et le panneau le signale
            // (« N mod(s) éligibles sans poids connu », « Coût approximatif »).
            (!pb.pool.affixes.is_empty()).then(|| BaseForge {
                id: b.id.clone(),
                nom: b.nom.clone(),
                classe: b.classe.clone(),
                niveau_drop: b.niveau_drop,
                page,
                approximatif: pb.poids_approximatifs,
                max_par_cote: if pb.pool.magique_seulement {
                    1
                } else {
                    pb.pool.rare_cap.0.min(pb.pool.rare_cap.1)
                },
            })
        })
        .collect();
    v.sort_by(|a, b| (&a.classe, a.niveau_drop, &a.nom).cmp(&(&b.classe, b.niveau_drop, &b.nom)));
    v
}

fn base<'a>(d: &'a DonneesForge, id: &str) -> Result<&'a BaseTable, ErreurAtelier> {
    d.bases
        .bases
        .iter()
        .find(|b| b.id == id)
        .ok_or_else(|| ErreurAtelier::BaseInconnue(id.to_string()))
}

pub(crate) fn pool(
    id: &str,
    ilvl: u32,
) -> Result<(&'static DonneesForge, PoolBase), ErreurAtelier> {
    pool_rune(id, ilvl, None)
}

/// Rune d'Expedition demandée, si elle s'applique à cette classe d'objet.
fn rune_pour(
    classe: &str,
    rune: Option<&str>,
) -> Result<Option<&'static RuneInfluence>, ErreurAtelier> {
    let Some(id) = rune.filter(|r| !r.is_empty()) else {
        return Ok(None);
    };
    let r =
        rune_par_id(id).ok_or_else(|| ErreurAtelier::Objectif(format!("rune inconnue : {id}")))?;
    if !r.classes.contains(&classe) {
        return Err(ErreurAtelier::Objectif(format!(
            "{} ne se sertit pas sur cette classe d'objet",
            r.nom
        )));
    }
    Ok(Some(r))
}

/// Runes d'Expedition qui ouvrent au moins un mod sur cette base.
fn runes_de(d: &DonneesForge, b: &BaseTable) -> Vec<&'static RuneInfluence> {
    RUNES
        .iter()
        .filter(|r| r.classes.contains(&b.classe.as_str()))
        .filter(|r| {
            d.mods
                .mods
                .iter()
                .any(|m| depend_de(m, &b.tags, r.etiquette))
        })
        .collect()
}

/// [`pool`] d'une base où est sertie la rune d'Expedition `rune` (identifiant de [`RUNES`]).
pub(crate) fn pool_rune(
    id: &str,
    ilvl: u32,
    rune: Option<&str>,
) -> Result<(&'static DonneesForge, PoolBase), ErreurAtelier> {
    if !(1..=100).contains(&ilvl) {
        return Err(ErreurAtelier::Niveau(ilvl));
    }
    let d = donnees()?;
    let b = base(d, id)?;
    // les mods d'une Liquid Emotion sont des mods ordinaires du joyau : déjà dans le pool s'ils
    // peuvent sortir sur cette sorte de joyau, jamais ajoutés sinon
    let cibles: Vec<&str> = d
        .essences
        .iter()
        .filter(|e| e.genre != "emotion")
        .filter_map(|e| e.cibles.get(&b.classe))
        .flatten()
        .map(String::as_str)
        .collect();
    Ok((
        d,
        construire_pool_influence(
            &d.mods,
            b,
            ilvl,
            &d.releve,
            &cibles,
            rune_pour(&b.classe, rune)?.map(|r| r.etiquette),
        )?,
    ))
}

/// Un palier d'un affixe.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PalierAffixe {
    pub tier: u8,
    pub niveau: u8,
    pub texte: String,
    pub poids: u32,
}

/// Un affixe visable (groupe d'exclusion + famille) sur la base.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupeAffixe {
    pub group: GroupId,
    pub family: u16,
    pub slot: Slot,
    /// Texte du meilleur palier accessible.
    pub libelle: String,
    /// Chance que le prochain mod d'un Rare vide de ce côté (préfixe ou suffixe) soit celui-ci,
    /// tous paliers confondus (poids estimés).
    pub part: f64,
    /// Aucun palier tirable à ce niveau d'objet : seule une Essence le pose.
    pub essence: bool,
    /// Mod de liche, posé seulement par un os abyssal (Désécration).
    pub desecre: bool,
    /// Mod « Conquerors », posé seulement par le Reforge d'un Bloodmark (Bloodvial).
    pub conquerant: bool,
    /// Paliers accessibles, du meilleur (T1) au plus bas.
    pub paliers: Vec<PalierAffixe>,
    /// Natures que le joueur peut exiger pour ce mod sur cette base (fracturé, désacralisé, Essence) ;
    /// vide : aucun choix (mod de liche toujours désacralisé, mod « Conquerors » toujours fracturé).
    pub natures: Vec<Nature>,
    /// Tous les groupes d'exclusion du mod (le sien, plus ceux d'un Alloy hybride) : deux voulus qui en
    /// partagent un s'excluent, le panneau grise l'un quand l'autre est coché.
    pub groupes: Vec<GroupId>,
    /// Famille du mod, écrite sur sa ligne dans le panneau : d'où il vient sur cette base.
    pub origine: Origine,
    /// Influence dont dépend un mod d'influence (PoE 1 : « Shaper », « Hunter »…).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub influence: Option<String>,
}

/// Famille d'un mod : tiré sur la base, posé seulement par une Essence, mod de liche (os abyssal),
/// mod Breach (Altered Collarbone), « Conquerors » (Bloodvial) ; PoE 1 : mod d'influence, mod de
/// fossile (`delve`), mod voilé.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Origine {
    Base,
    Essence,
    Desecre,
    Breach,
    Conquerant,
    Influence,
    Fossile,
    Voile,
}

/// Ajoute à `g` les groupes d'exclusion d'un palier de `a`, sans doublon.
pub(crate) fn ajoute_groupes(g: &mut GroupeAffixe, a: &Affix) {
    for x in a.groups() {
        if !g.groupes.contains(&x) {
            g.groupes.push(x);
        }
    }
}

/// Niveau d'objet le plus haut qui garde le même pool que `ilvl` sur cette base : juste sous le niveau
/// requis du premier mod (normal ou Désécré) qui n'est pas tirable à `ilvl`. `None` : aucun mod plus haut
/// (tout niveau au-dessus donne le même pool). Sert à la recherche d'une base neuve : un objet de niveau
/// plus haut ajouterait des mods non prévus par le plan (ex. bâton ilvl 82 : un palier de dégâts
/// physiques en plus).
pub fn ilvl_max_meme_pool(base_id: &str, ilvl: u32) -> Result<Option<u32>, ErreurAtelier> {
    let (_, tout) = pool(base_id, 100)?;
    Ok(tout
        .pool
        .affixes
        .iter()
        .map(|a| a.req_ilvl as u32)
        .filter(|&n| n > ilvl)
        .min()
        .map(|n| n - 1))
}

/// Affixes d'une base à un niveau d'objet.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AffixesBase {
    pub base_id: String,
    pub ilvl: u32,
    pub page: String,
    pub affixes: Vec<GroupeAffixe>,
    /// Mods éligibles écartés faute de poids : les probabilités sont alors incomplètes.
    pub sans_poids: Vec<SansPoids>,
    /// Poids venus du complément Craft of Exile.
    pub poids_complement: usize,
    pub attribution: Attribution,
    /// Runes d'Expedition à influence qu'on peut sertir sur cette base (choix du panneau).
    pub runes: Vec<RuneProposee>,
    /// La base a une châsse d'Augment (Serle's Triumph, châsse en plus par Vaal Orb).
    pub augment: bool,
    /// Arme martiale (qualité par Blacksmith's Whetstone et Vaal Blacksmith's Infuser).
    pub martiale: bool,
    /// Rune sertie pour ces affixes (`None` : aucune).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rune: Option<String>,
}

/// Rune d'Expedition proposée sur une base.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuneProposee {
    pub id: String,
    pub nom: String,
    /// Influence des mods qu'elle ouvre (« Soul »).
    pub influence: String,
}

/// Préfixes d'abord.
fn rang(s: Slot) -> u8 {
    match s {
        Slot::Prefix => 0,
        Slot::Suffix => 1,
    }
}

/// Pool de tirage d'un mod, pour sa part : côté, puis Désécration (+2) ou « Conquerors » (+4).
fn pool_de(a: &Affix) -> u8 {
    rang(a.slot) + 2 * a.desecrated as u8 + 4 * a.conqueror as u8
}

/// Affixes que le panneau propose comme objectif.
pub fn affixes(base_id: &str, ilvl: u32) -> Result<AffixesBase, ErreurAtelier> {
    affixes_rune(base_id, ilvl, None)
}

/// [`affixes`] d'une base où est sertie la rune d'Expedition `rune` : ses mods d'influence en plus.
pub fn affixes_rune(
    base_id: &str,
    ilvl: u32,
    rune: Option<&str>,
) -> Result<AffixesBase, ErreurAtelier> {
    let (d, pb) = pool_rune(base_id, ilvl, rune)?;
    let b = base(d, base_id)?;
    let classe = b.classe.as_str();
    let rune = rune_pour(classe, rune)?;
    let par_id: BTreeMap<&str, &super::donnees::ModTable> =
        d.mods.mods.iter().map(|m| (m.id.as_str(), m)).collect();
    let d_influence = |id: &str| {
        rune.is_some_and(|r| {
            par_id
                .get(id)
                .is_some_and(|m| depend_de(m, &b.tags, r.etiquette))
        })
    };
    // Fracture : Rare d'au moins 4 mods (Fracturing Orb) ; Désécration : un os pour cette classe ; Essence :
    // une Essence ou un Alloy dont un mod possible est de ce groupe
    let fracturable = !pb.pool.magique_seulement && {
        let (p, q) = pb.pool.cap(Rarity::Rare);
        p + q >= 4
    };
    let os = os_pour(classe, ilvl).next().is_some() && !pb.pool.magique_seulement;
    // une Liquid Emotion pose un mod ordinaire du joyau : pas de nature « par Essence »
    let essences: BTreeSet<&str> = d
        .essences
        .iter()
        .filter(|e| e.genre != "emotion")
        .filter_map(|e| e.cibles.get(classe))
        .flatten()
        .map(String::as_str)
        .collect();
    let mut par_cle: BTreeMap<(u8, GroupId, u16), GroupeAffixe> = BTreeMap::new();
    let mut total: BTreeMap<u8, f64> = BTreeMap::new();
    for a in &pb.pool.affixes {
        // part d'un mod de liche : parmi les mods de liche de ce côté (pool de Désécration à part) ; de même
        // pour un mod « Conquerors » (pool du Bloodmark)
        *total.entry(pool_de(a)).or_default() += f64::from(a.weight);
        let g = par_cle
            .entry((rang(a.slot), a.group, a.family_id))
            .or_insert_with(|| GroupeAffixe {
                group: a.group,
                family: a.family_id,
                slot: a.slot,
                libelle: String::new(),
                part: 0.0,
                essence: false,
                desecre: a.desecrated,
                conquerant: a.conqueror,
                paliers: Vec::new(),
                natures: Vec::new(),
                groupes: Vec::new(),
                origine: if a.conqueror {
                    Origine::Conquerant
                } else if d_influence(&a.id) {
                    Origine::Influence
                } else if a.breach {
                    Origine::Breach
                } else if a.desecrated {
                    Origine::Desecre
                } else {
                    Origine::Base
                },
                influence: if d_influence(&a.id) {
                    rune.map(|r| r.influence.to_string())
                } else {
                    None
                },
            });
        ajoute_groupes(g, a);
        if !a.desecrated && !a.conqueror {
            let mut ajoute = |n: Nature| {
                if !g.natures.contains(&n) {
                    g.natures.push(n);
                }
            };
            if fracturable {
                ajoute(Nature::Fracture);
            }
            if os && a.weight > 0 {
                ajoute(Nature::Desacralise);
            }
            if essences.contains(a.id.as_str()) {
                ajoute(Nature::Essence);
            }
        }
        g.part += f64::from(a.weight);
        g.paliers.push(PalierAffixe {
            tier: a.tier,
            niveau: a.req_ilvl,
            texte: a.text.clone(),
            poids: a.weight,
        });
    }
    let mut affixes: Vec<GroupeAffixe> = par_cle
        .into_values()
        .map(|mut g| {
            g.paliers.sort_by_key(|p| p.tier);
            g.libelle = g
                .paliers
                .first()
                .map(|p| p.texte.clone())
                .unwrap_or_default();
            let t = total
                .get(&(rang(g.slot) + 2 * g.desecre as u8 + 4 * g.conquerant as u8))
                .copied()
                .unwrap_or(0.0);
            g.part = if t > 0.0 { g.part / t } else { 0.0 };
            g.essence = g.paliers.iter().all(|p| p.poids == 0);
            if g.essence && g.origine == Origine::Base {
                g.origine = Origine::Essence;
            }
            g.natures.sort_by_key(|n| *n as u8);
            g
        })
        .collect();
    affixes.sort_by(|a, b| {
        rang(a.slot)
            .cmp(&rang(b.slot))
            .then(b.part.total_cmp(&a.part))
    });
    Ok(AffixesBase {
        base_id: base_id.to_string(),
        ilvl,
        page: pb.page.clone(),
        affixes,
        sans_poids: pb.sans_poids,
        poids_complement: pb.poids_complement,
        attribution: attribution(d),
        augment: CLASSES_AUGMENT.contains(&b.classe.as_str()),
        martiale: CLASSES_MARTIALES.contains(&b.classe.as_str()),
        runes: runes_de(d, b)
            .into_iter()
            .map(|r| RuneProposee {
                id: r.id.into(),
                nom: r.nom.into(),
                influence: r.influence.into(),
            })
            .collect(),
        rune: rune.map(|r| r.id.to_string()),
    })
}

/// Une entrée de la table de prix, avec son nom lisible.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntreeCatalogue {
    pub id: String,
    pub nom: String,
    /// `base`, `monnaie`, `omen`, `os` (Désécration), `marque` (Forgemark, Bloodmark), `flux` ou
    /// `essence`.
    pub genre: String,
}

/// Monnaies, Omens, Essences et prix de base, dans l'ordre d'affichage.
pub fn catalogue() -> Vec<EntreeCatalogue> {
    let e = |id: &str, nom: &str, genre: &str| EntreeCatalogue {
        id: id.into(),
        nom: nom.into(),
        genre: genre.into(),
    };
    [
        e(BASE_NEUVE, "Base neuve", "base"),
        e(REVENTE_BASE, "Revente d'une base ratée", "base"),
    ]
    .into_iter()
    .chain(MONNAIES.iter().map(|m| e(m.id, m.nom, "monnaie")))
    .chain(OMENS.iter().map(|o| e(o.id, o.nom, "omen")))
    .chain(OS.iter().map(|o| e(o.id, o.nom, "os")))
    .chain(MARQUES.iter().map(|m| e(m.id, m.nom, "marque")))
    .chain(FLUX.iter().map(|f| e(f.id, f.nom, "flux")))
    .chain(RUNES.iter().map(|r| e(r.id, r.nom, "rune")))
    .chain([e(SERLE.0, SERLE.1, "rune")])
    .chain([WHETSTONE, INFUSER].map(|(id, nom)| e(id, nom, "qualite")))
    .chain(
        donnees()
            .ok()
            .into_iter()
            .flat_map(|d| d.essences.iter())
            .map(|x| e(&x.id, &x.nom, "essence")),
    )
    .collect()
}

/// Ce que le panneau demande.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DemandePlan {
    pub base_id: String,
    pub ilvl: u32,
    pub voulus: Vec<WantedAffix>,
    /// Monnaies, Omens et Essences que le joueur ne veut pas utiliser ([`ESSENCES`] : toutes les
    /// Essences).
    #[serde(default)]
    pub exclues: Vec<String>,
    /// Texte d'un objet déjà en possession (Ctrl+Alt+C en jeu) d'où repartir, au lieu d'une base
    /// neuve. Absent ou vide : base neuve.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub objet_depart: Option<String>,
    /// Rune d'Expedition à influence sertie dans l'objet (identifiant de [`RUNES`]) : ses mods
    /// entrent dans le pool, et chaque base neuve en demande une.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rune: Option<String>,
    /// Mode « Je n'ai que… » : ce que le joueur possède (quantité par identifiant de monnaie, d'Omen,
    /// d'Essence…, [`BASE_NEUVE`] pour les bases neuves en réserve, absente : achetées au besoin).
    /// Le plan n'utilise que ces monnaies et vise la meilleure chance de finir sans rien racheter
    /// ([`super::stock`]). Absent : mode normal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stock: Option<super::stock::Stock>,
    /// Étapes de finition choisies par le joueur (Serle's Triumph, qualité, châsse en plus).
    #[serde(default, skip_serializing_if = "OptionsFinition::aucune")]
    pub finitions: OptionsFinition,
}

/// Étapes de finition que le joueur ajoute au plan (craft d'arme « endgame »).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct OptionsFinition {
    /// Serle's Triumph serti dans la châsse d'Augment : un suffixe de plus permis. Son prix est compté
    /// une fois (à sertir quand le craft est sûr, comme une finition).
    pub serle: bool,
    /// Qualité au-delà de 20 % sur une arme martiale (Whetstones puis Vaal Blacksmith's Infuser) :
    /// affichée, hors coût espéré (risque de corruption non publié).
    pub qualite: bool,
    /// Vaal Orb en tout dernier pour une châsse de plus : affiché, hors coût espéré (pari qui corrompt).
    pub chasse_vaal: bool,
}

impl OptionsFinition {
    pub fn aucune(&self) -> bool {
        *self == Self::default()
    }
}

/// Étape de finition d'un plan (voir [`OptionsFinition`]).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Finition {
    pub id: String,
    pub nom: String,
    pub texte: String,
    /// Coût de l'étape (au plus, pour la qualité) ; `None` : sans prix.
    pub cout: Option<f64>,
    /// Coût compris dans le coût espéré du plan.
    pub compris: bool,
}

impl DemandePlan {
    fn texte_depart(&self) -> Option<&str> {
        self.objet_depart
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
    }
}

/// Prix d'une monnaie, d'un Omen ou de la base achetés par le plan, avec sa source.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrixUtilise {
    pub id: String,
    pub prix: f64,
    pub source: SourcePrix,
}

/// Plan prêt pour le panneau.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultatPlan {
    pub plan: CraftPlan,
    /// Faux si des mods sans poids ont été écartés du pool : coût sous-estimé ou surestimé.
    pub complet: bool,
    pub sans_poids: usize,
    /// Classe sans poids mesuré : tous les mods au même poids (coût très approximatif).
    pub poids_approximatifs: bool,
    /// Poids venus du complément Craft of Exile.
    pub poids_complement: usize,
    /// Poids de la 0.5 repris pour des mods déplacés à la 1.0 : coût approximatif.
    pub poids_reportes: usize,
    pub prix: Vec<PrixUtilise>,
    pub ligue: Option<String>,
    pub attribution: Attribution,
    /// Mods de l'objet de départ tels que Forge les a compris (`None` : base neuve).
    pub depart: Option<Vec<ModLu>>,
    /// Mode « Je n'ai que… » : chance de finir avec le stock du joueur et ce que le plan en consomme.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stock: Option<super::stock::BilanStock>,
    /// Mod voulu « fracturé » d'un niveau plus haut qu'un autre mod voulu : conseil d'en fracturer un plus
    /// bas (l'Omen of Whittling retire toujours le mod du plus bas niveau ; un mod de haut niveau ne
    /// craint rien de lui, un mod bas, si).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conseil_fracture: Option<ConseilFracture>,
    /// Étapes de finition demandées (Serle's Triumph, qualité, châsse en plus par Vaal Orb).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub finitions: Vec<Finition>,
}

/// Conseil sur le mod à fracturer (voir [`ResultatPlan::conseil_fracture`]).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConseilFracture {
    /// mod voulu fracturé par le joueur, et son niveau de mod
    pub fracture: String,
    pub niveau_fracture: u8,
    /// mod voulu de plus bas niveau qu'il vaudrait mieux fracturer
    pub conseille: String,
    pub niveau_conseille: u8,
}

/// Le mod voulu fracturé est-il le plus bas en niveau des mods voulus ordinaires ? Sinon, conseil de
/// fracturer le plus bas (niveau = celui du meilleur palier accepté).
fn conseil_fracture(pool: &AffixPool, voulus: &[WantedAffix]) -> Option<ConseilFracture> {
    let meilleur = |w: &WantedAffix| {
        pool.affixes
            .iter()
            .filter(|a| a.group == w.group && a.family_id == w.family && a.tier <= w.max_tier)
            .min_by_key(|a| a.tier)
    };
    let f = voulus.iter().find(|w| w.nature == Nature::Fracture)?;
    let af = meilleur(f)?;
    let bas = voulus
        .iter()
        .filter(|w| w.nature == Nature::Indifferente)
        .filter_map(meilleur)
        .filter(|a| !a.desecrated && a.req_ilvl < af.req_ilvl)
        .min_by_key(|a| a.req_ilvl)?;
    Some(ConseilFracture {
        fracture: af.text.clone(),
        niveau_fracture: af.req_ilvl,
        conseille: bas.text.clone(),
        niveau_conseille: bas.req_ilvl,
    })
}

/// Actions permises : les monnaies et leurs Omens que le joueur n'a pas exclus. Une combinaison dont un
/// Omen n'a pas de prix (ni cote, ni saisie : Omens rares, absents de poe.ninja) n'est pas proposée ;
/// une monnaie sans prix reste une erreur.
pub(crate) fn actives(exclues: &[String], prix: &BTreeMap<String, f64>) -> BTreeSet<String> {
    let ok = |id: &str| !exclues.iter().any(|e| e == id);
    let a_un_prix = |id: &str| prix.get(id).is_some_and(|p| p.is_finite() && *p >= 0.0);
    let mut a = BTreeSet::new();
    for m in MONNAIES.iter().filter(|m| ok(m.id)) {
        // Vaal Orb (pari de fin de craft) : proposé seulement s'il a un prix
        if m.genre == CurrencyKind::Vaal && !a_un_prix(m.id) {
            continue;
        }
        a.insert(m.id.to_string());
        for omens in combinaisons(m.genre) {
            if omens.iter().all(|o| ok(o.id) && a_un_prix(o.id)) {
                let ids: Vec<&str> = omens.iter().map(|o| o.id).collect();
                a.insert(id_combinee(m.id, &ids.join("+")));
            }
        }
    }
    a
}

/// Monnaies, Omens et os abyssaux de la classe que le plan ne peut pas utiliser faute de prix (ni relevé,
/// ni saisie), hors exclusions du joueur : noms du jeu, dans l'ordre du catalogue.
pub(crate) fn sans_prix(
    classe: &str,
    ilvl: u32,
    table: &TablePrix,
    exclues: &[String],
) -> Vec<&'static str> {
    let manque = |id: &str| {
        !exclues.iter().any(|e| e == id)
            && !table
                .prix
                .get(id)
                .is_some_and(|p| p.is_finite() && *p >= 0.0)
    };
    let os: Vec<&'static super::catalogue::Os> = os_pour(classe, ilvl).collect();
    MONNAIES
        .iter()
        .filter(|m| manque(m.id))
        .map(|m| m.nom)
        .chain(
            OMENS
                .iter()
                // Omens de Désécration : seulement si la classe a des os
                .filter(|o| o.s_applique_a != CurrencyKind::Desecrate || !os.is_empty())
                .filter(|o| manque(o.id))
                .map(|o| o.nom),
        )
        .chain(os.iter().filter(|o| manque(o.id)).map(|o| o.nom))
        .collect()
}

/// Essences et Alloys utilisables sur la classe : tous leurs mods possibles présents dans le pool, et un
/// prix (relevé poe.ninja ou saisie ; jamais de prix inventé). Celles à un seul mod hors objectif ne
/// sont gardées que pour les [`MAX_ESSENCES_INUTILES`] moins chères de chaque côté ; celles à plusieurs
/// mods tous hors objectif sont écartées (elles ne servent pas le plan).
fn actions_essences(
    essences: &[EssenceForge],
    classe: &str,
    pool: &super::moteur::AffixPool,
    goal: &Goal,
    table: &TablePrix,
    exclues: &[String],
) -> Vec<Action> {
    if exclues.iter().any(|e| e == ESSENCES) {
        return Vec::new();
    }
    let mut v: Vec<(Action, Option<(Slot, bool)>)> = essences
        .iter()
        .filter(|e| !exclues.contains(&e.id))
        .filter_map(|e| {
            let position = |cible: &String| {
                let i = pool.affixes.iter().position(|a| &a.id == cible)?;
                u16::try_from(i).ok()
            };
            let cibles = e.cibles.get(classe)?;
            let idx: Vec<u16> = if e.genre == "emotion" {
                // le mod de l'émotion pour cette sorte de joyau : celui qui peut sortir sur la base
                let sur_base: Vec<u16> = cibles
                    .iter()
                    .filter_map(position)
                    .filter(|&i| pool.affixes[i as usize].weight > 0)
                    .collect();
                if sur_base.len() != 1 {
                    return None;
                }
                sur_base
            } else {
                cibles.iter().map(position).collect::<Option<_>>()?
            };
            let (&premier, autres) = idx.split_first()?;
            let prix = *table
                .prix
                .get(&e.id)
                .filter(|p| p.is_finite() && **p >= 0.0)?;
            let hors = |i: &u16| matches!(goal.classify(pool, *i), Class::Other);
            // Alloy hybride (mod à plusieurs groupes d'exclusion : Swift Alloy sur anneau et gants,
            // Transcendent Alloy sur arme d'attaque) : proposé seulement quand son mod est voulu. Hors
            // objectif, il ne servirait que de remplisseur, que l'état abstrait du solveur ne sait pas
            // suivre (il bloque des groupes que des mauvais affixes anonymes peuvent déjà occuper).
            let hybride_inutile = |i: &u16| {
                !pool.affixes[*i as usize].extra_groups.is_empty()
                    && (!matches!(goal.classify(pool, *i), Class::Wanted(_))
                        || goal.zones(pool, *i).len() > 1)
            };
            if autres.iter().chain([&premier]).any(hybride_inutile) {
                return None;
            }
            if autres.iter().chain([&premier]).all(hors) && !autres.is_empty() {
                return None;
            }
            let inutile = (autres.is_empty() && hors(&premier))
                .then(|| (pool.affixes[premier as usize].slot, e.sur_rare()));
            let c = Currency {
                id: e.id.clone(),
                label: e.nom.clone(),
                kind: CurrencyKind::Essence,
                min_mod_level: 0,
                add_slot: None,
                remove_slot: None,
                target: Some(premier),
                alt_target: None,
                more_targets: autres.to_vec(),
                require_tag: None,
                remove_desecrated_only: false,
                remove_lowest_level: false,
                reveal_twice: false,
                requires_rare: e.sur_rare(),
                double: false,
                breach: false,
                putrefaction: false,
                bloodmark: false,
                amelioration: false,
                unit_cost: prix,
            };
            let vers_action = |c: Currency| Action {
                id: c.id.clone(),
                label: c.label.clone(),
                cost: c.unit_cost,
                kind: ActionKind::Currency(c),
            };
            // Essence Perfect ou Corrupted dont un mod sert l'objectif : aussi avec l'Omen of Sinistral /
            // Dextral Crystallisation (retrait d'un côté choisi), s'il a un prix
            let mut out = Vec::new();
            if inutile.is_none() && matches!(e.genre.as_str(), "perfect" | "corrupted") {
                for omens in combinaisons(CurrencyKind::Essence) {
                    let prix_omens: Option<f64> = omens
                        .iter()
                        .map(|o| {
                            table.prix.get(o.id).copied().filter(|p| {
                                p.is_finite() && *p >= 0.0 && !exclues.iter().any(|x| x == o.id)
                            })
                        })
                        .sum();
                    if let Some(po) = prix_omens {
                        out.push((
                            vers_action(Currency {
                                unit_cost: prix + po,
                                ..avec_omens(&c, &omens)
                            }),
                            None,
                        ));
                    }
                }
            }
            out.insert(0, (vers_action(c), inutile));
            Some(out)
        })
        .flatten()
        .collect();
    v.sort_by(|a, b| a.0.cost.total_cmp(&b.0.cost).then(a.0.id.cmp(&b.0.id)));
    let mut gardees: BTreeMap<(u8, bool), usize> = BTreeMap::new();
    v.into_iter()
        .filter(|(_, inutile)| match inutile {
            None => true,
            Some((slot, rare)) => {
                let n = gardees.entry((rang(*slot), *rare)).or_default();
                *n += 1;
                *n <= MAX_ESSENCES_INUTILES
            }
        })
        .map(|(a, _)| a)
        .collect()
}

/// Os abyssaux (Désécration) utilisables sur la classe à ce niveau d'objet, seuls et avec leurs Omens, s'ils
/// ont un prix (relevé poe.ninja ou saisie ; jamais de prix inventé) et ne sont pas exclus.
fn actions_os(classe: &str, ilvl: u32, table: &TablePrix, exclues: &[String]) -> Vec<Action> {
    let prix = |id: &str| {
        table
            .prix
            .get(id)
            .copied()
            .filter(|p| p.is_finite() && *p >= 0.0 && !exclues.iter().any(|e| e == id))
    };
    let vers_action = |c: Currency| Action {
        id: c.id.clone(),
        label: c.label.clone(),
        cost: c.unit_cost,
        kind: ActionKind::Currency(c),
    };
    let mut out = Vec::new();
    for o in os_pour(classe, ilvl) {
        let Some(p) = prix(o.id) else {
            continue;
        };
        let c = desecration(o);
        out.push(vers_action(Currency {
            unit_cost: p,
            ..c.clone()
        }));
        for omens in combinaisons(CurrencyKind::Desecrate) {
            let po: Option<f64> = omens.iter().map(|x| prix(x.id)).sum();
            if let Some(po) = po {
                out.push(vers_action(Currency {
                    unit_cost: p + po,
                    ..avec_omens(&c, &omens)
                }));
            }
        }
    }
    out
}

/// Matières de marquage (Forgemark, Bloodmark) utilisables sur la classe à ce niveau d'objet, chacune suivie du
/// Reforge, si elles ont un prix (échange de devises officiel ou saisie ; jamais de prix inventé) et ne sont
/// pas exclues.
fn actions_marques(classe: &str, ilvl: u32, table: &TablePrix, exclues: &[String]) -> Vec<Action> {
    let mut out = Vec::new();
    for m in marques_pour(classe, ilvl) {
        let Some(p) = table
            .prix
            .get(m.id)
            .copied()
            .filter(|p| p.is_finite() && *p >= 0.0 && !exclues.iter().any(|e| e == m.id))
        else {
            continue;
        };
        for c in reforges(m) {
            out.push(Action {
                id: c.id.clone(),
                label: c.label.clone(),
                cost: p,
                kind: ActionKind::Currency(Currency { unit_cost: p, ..c }),
            });
        }
    }
    out
}

/// Résumé des sources de prix, affiché avec le plan.
fn source_des_prix(table: &TablePrix) -> String {
    let n = |s: SourcePrix| table.sources.values().filter(|v| **v == s).count();
    let mut parts = Vec::new();
    if n(SourcePrix::Joueur) > 0 {
        parts.push(format!("{} saisis", n(SourcePrix::Joueur)));
    }
    if n(SourcePrix::PoeNinja) > 0 {
        let ligue = table
            .marche
            .as_ref()
            .map(|m| m.ligue.as_str())
            .unwrap_or("");
        parts.push(format!("{} poe.ninja ({ligue})", n(SourcePrix::PoeNinja)));
    }
    if n(SourcePrix::Indicatif) > 0 {
        parts.push(format!("{} indicatifs", n(SourcePrix::Indicatif)));
    }
    format!("Prix en Exalted : {}", parts.join(", "))
}

/// Objet déjà en possession, lu pour le panneau (bouton « Analyser »).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjetDepart {
    pub base_id: String,
    pub base_nom: String,
    pub classe: String,
    /// Niveau d'objet lu sur l'objet (absent de certaines copies).
    pub ilvl: Option<u32>,
    pub rarete: Rarity,
    pub mods: Vec<ModLu>,
}

fn lire_texte(texte: &str) -> Result<crate::parser::Objet, ErreurAtelier> {
    crate::parser::parser(texte).map_err(|e| ErreurAtelier::ObjetDepart(e.to_string()))
}

/// Base de Forge de l'objet : nom exact, ou pour un objet magique le nom de base le plus long contenu
/// dans son nom (« Athlete's Ornate Cuffs of the Fox »).
fn base_de(objet: &crate::parser::Objet) -> Result<BaseForge, ErreurAtelier> {
    let nom = objet.base.as_str();
    let magique = objet.rarete == crate::parser::Rarete::Magique;
    bases()?
        .into_iter()
        .filter(|b| b.nom == nom || (magique && nom.contains(b.nom.as_str())))
        .max_by_key(|b| b.nom.len())
        .ok_or_else(|| {
            ErreurAtelier::ObjetDepart(format!(
                "base « {nom} » inconnue de Forge (ou sans poids connus)"
            ))
        })
}

fn erreur_suivi(e: ErreurSuivi) -> ErreurAtelier {
    ErreurAtelier::ObjetDepart(e.to_string())
}

/// Lit un objet collé (Ctrl+Alt+C) : sa base, son niveau d'objet et ses mods retrouvés dans le pool. Les
/// valeurs des mods ne servent pas (seuls le nom d'affixe, le texte et le tier) : peu importe que la copie
/// affiche les valeurs avant ou après qualité.
pub fn analyser_objet(texte: &str) -> Result<ObjetDepart, ErreurAtelier> {
    let objet = lire_texte(texte)?;
    let b = base_de(&objet)?;
    let ilvl = objet.niveau_objet.filter(|n| (1..=100).contains(n));
    let (_, pb) = pool(&b.id, ilvl.unwrap_or(100))?;
    let lu = lire_objet(
        &pb.pool,
        &pb.sans_poids,
        None,
        ilvl.unwrap_or(100) as u8,
        &objet,
    )
    .map_err(erreur_suivi)?;
    Ok(ObjetDepart {
        base_id: b.id,
        base_nom: b.nom,
        classe: b.classe,
        ilvl,
        rarete: lu.item.rarity,
        mods: lu.mods,
    })
}

/// Objet de départ de la demande, rapproché du modèle : état abstrait de départ, objet pour la
/// vérification sur le moteur exact (`None` si un mod inconnu ne s'y remplace pas), mods lus.
fn depart(
    demande: &DemandePlan,
    texte: &str,
    model: &Model,
    sans_poids: &[SansPoids],
) -> Result<(MacroState, Option<ItemState>, Vec<ModLu>), ErreurAtelier> {
    let objet = lire_texte(texte)?;
    let b = base_de(&objet)?;
    if b.id != demande.base_id {
        return Err(ErreurAtelier::ObjetDepart(format!(
            "c'est un objet {}, pas la base choisie",
            b.nom
        )));
    }
    if let Some(n) = objet.niveau_objet
        && n != demande.ilvl
    {
        return Err(ErreurAtelier::ObjetDepart(format!(
            "niveau d'objet {n}, différent du niveau choisi ({})",
            demande.ilvl
        )));
    }
    let lu = lire_objet(
        &model.pool,
        sans_poids,
        Some(&model.goal),
        model.ilvl,
        &objet,
    )
    .map_err(erreur_suivi)?;
    let etat = suivi::etat(model, &lu).ok_or_else(|| {
        ErreurAtelier::ObjetDepart(
            "un mod fracturé hors objectif : l'objectif est inatteignable sur cet objet".into(),
        )
    })?;
    let item = remplacer_inconnus(model, &lu, &etat);
    Ok((etat, item, lu.mods))
}

/// Objet pour le moteur exact : chaque mod inconnu (sans poids, désacralisé, artisanal) remplacé par un
/// mod hors objectif du même côté, sans conflit de groupe. `None` si l'objet obtenu ne se projette pas
/// sur le même état que l'objet lu.
fn remplacer_inconnus(model: &Model, lu: &suivi::ObjetLu, etat: &MacroState) -> Option<ItemState> {
    let mut item = lu.item;
    for (slot, n) in [(Slot::Prefix, lu.inconnus.0), (Slot::Suffix, lu.inconnus.1)] {
        for _ in 0..n {
            let pris: BTreeSet<GroupId> = item
                .mods()
                .iter()
                .flat_map(|m| {
                    let a = &model.pool.affixes[m.idx as usize];
                    std::iter::once(a.group).chain(a.extra_groups.iter().copied())
                })
                .collect();
            let i = model.pool.affixes.iter().enumerate().position(|(k, a)| {
                a.slot == slot
                    && a.weight > 0
                    && !a.desecrated
                    && a.cap_shift == (0, 0)
                    && a.extra_groups.is_empty()
                    && !pris.contains(&a.group)
                    && u16::try_from(k)
                        .is_ok_and(|k| matches!(model.goal.classify(&model.pool, k), Class::Other))
            })?;
            if item.mods().len() >= 6 {
                return None;
            }
            item.push(super::moteur::Mod {
                idx: u16::try_from(i).ok()?,
                fractured: false,
                crafted: false,
                desecrated: false,
            });
        }
    }
    (model.project(&item).as_ref() == Some(etat)).then_some(item)
}

/// Calcule le plan de craft optimal depuis une base neuve (ou l'objet de départ de la demande), avec les prix effectifs de `table`.
/// Rend aussi le plan « actif », que l'overlay suit sur l'objet en cours de craft
/// ([`super::suivi`]).
pub fn planifier(
    demande: &DemandePlan,
    table: &TablePrix,
    annuler: &AtomicBool,
) -> Result<(ResultatPlan, PlanActif), ErreurAtelier> {
    if demande.stock.is_some() {
        return super::stock::planifier_stock(demande, table, annuler, ESSAIS_VERIFICATION);
    }
    planifier_avec(demande, table, annuler, ESSAIS_VERIFICATION)
}

/// [`planifier`] avec au plus `essais_max` crafts simulés pour la vérification (coût médian, chance
/// de finir dans un budget) : le craft proposé de Copilot compare beaucoup de plans et se contente
/// d'une simulation plus courte.
pub fn planifier_avec(
    demande: &DemandePlan,
    table: &TablePrix,
    annuler: &AtomicBool,
    essais_max: u64,
) -> Result<(ResultatPlan, PlanActif), ErreurAtelier> {
    let direct = planifier_variante(demande, table, annuler, essais_max, None);
    let variantes = match pool_rune(&demande.base_id, demande.ilvl, demande.rune.as_deref()) {
        Ok((d, pb)) => match Goal::new(&pb.pool, &demande.voulus) {
            Ok(goal) => variantes_flux(d, &pb.pool, &goal, demande, table),
            Err(_) => Vec::new(),
        },
        Err(_) => Vec::new(),
    };
    let mut meilleur = direct;
    for v in &variantes {
        if annuler.load(std::sync::atomic::Ordering::Relaxed) {
            break;
        }
        // une variante impossible (objet de départ au mod d'origine fracturé...) est seulement écartée
        if let Ok(r) = planifier_variante(demande, table, annuler, essais_max, Some(v))
            && meilleur.as_ref().map_or(true, |(m, _)| {
                r.0.plan.expected_cost < m.plan.expected_cost - 1e-9
            })
        {
            meilleur = Ok(r);
        }
    }
    meilleur
}

/// Plan qui crafte un voulu de résistance sous un autre élément, puis le convertit avec un Flux (1.0).
#[derive(Clone, Debug)]
struct VarianteFlux {
    /// Voulu converti.
    k: usize,
    flux: &'static Flux,
    /// Élément de départ (indice dans [`ELEMENTS`]).
    depuis: usize,
    /// Objectif du solveur : le voulu `k` remplacé par le mod de départ.
    voulus: Vec<WantedAffix>,
    /// Mods de départ acceptés pour `k` (indices dans le pool) : ceux dont l'équivalent est accepté.
    acceptes: Vec<usize>,
    /// Groupes qui bloquent `k` : autres mods que le Flux pourrait convertir à sa place, et groupe
    /// d'arrivée (le Flux refuse un mod dont l'équivalent est déjà sur l'objet).
    zone: Vec<GroupId>,
    prix: f64,
    texte: String,
}

/// Variantes « crafter sous un autre élément, puis Flux » de la demande : pour chaque voulu de
/// résistance et chaque élément de départ d'un Flux qui mène à son élément. Le Flux convertit un mod tiré
/// au hasard parmi ceux qu'il sait convertir : la variante n'est gardée que si aucun autre voulu n'est
/// un tel mod, et ces mods bloquent l'objectif du solveur (l'objet fini n'en porte qu'un, le bon).
fn variantes_flux(
    d: &DonneesForge,
    pool: &AffixPool,
    goal: &Goal,
    demande: &DemandePlan,
    table: &TablePrix,
) -> Vec<VarianteFlux> {
    let indice = |id: &str| pool.affixes.iter().position(|a| a.id == id);
    let mut out = Vec::new();
    for (k, w) in demande.voulus.iter().enumerate() {
        let acceptes: Vec<&str> = pool
            .affixes
            .iter()
            .filter(|a| a.group == w.group && a.family_id == w.family && a.tier <= w.max_tier)
            .map(|a| a.id.as_str())
            .collect();
        for f in &FLUX {
            if demande.exclues.iter().any(|e| e == f.id) {
                continue;
            }
            let Some(prix) = table
                .prix
                .get(f.id)
                .copied()
                .filter(|p| p.is_finite() && *p >= 0.0)
            else {
                continue;
            };
            let lignes: Vec<&[Option<String>; 4]> = d
                .flux
                .iter()
                .filter(|l| {
                    l[f.vers]
                        .as_deref()
                        .is_some_and(|id| acceptes.contains(&id))
                })
                .collect();
            if lignes.is_empty() {
                continue;
            }
            for &src in f.depuis {
                let mut sources: Vec<usize> = lignes
                    .iter()
                    .filter_map(|l| l[src].as_deref().and_then(indice))
                    .collect();
                sources.sort_unstable();
                sources.dedup();
                // mod nommé dans l'objectif du solveur : un mod ordinaire plutôt qu'un mod Désécré
                let Some(&premier) = sources.iter().min_by_key(|&&i| {
                    let a = &pool.affixes[i];
                    (a.desecrated, a.tier)
                }) else {
                    continue;
                };
                let groupes_src: BTreeSet<GroupId> =
                    sources.iter().map(|&i| pool.affixes[i].group).collect();
                let mut zone = BTreeSet::new();
                for l in &d.flux {
                    for &e in f.depuis {
                        if let Some(i) = l[e].as_deref().and_then(indice) {
                            zone.insert(pool.affixes[i].group);
                        }
                    }
                }
                for l in &lignes {
                    if let Some(i) = l[f.vers].as_deref().and_then(indice) {
                        zone.insert(pool.affixes[i].group);
                    }
                }
                let zone: Vec<GroupId> = zone.difference(&groupes_src).copied().collect();
                if zone
                    .iter()
                    .chain(&groupes_src)
                    .any(|g| goal.group_index(*g).is_some_and(|j| j != k))
                {
                    continue;
                }
                let a = &pool.affixes[premier];
                let mut voulus = demande.voulus.clone();
                voulus[k] = WantedAffix {
                    group: a.group,
                    family: a.family_id,
                    max_tier: a.tier,
                    nature: Default::default(),
                };
                out.push(VarianteFlux {
                    k,
                    flux: f,
                    depuis: src,
                    voulus,
                    acceptes: sources,
                    zone,
                    prix,
                    texte: format!(
                        "{} : la résistance {} devient résistance {}",
                        f.nom,
                        article(ELEMENTS[src]),
                        article(ELEMENTS[f.vers])
                    ),
                });
            }
        }
    }
    out
}

/// « au feu », « au froid », « à la foudre », « au chaos ».
fn article(element: &str) -> String {
    if element == "foudre" {
        format!("à la {element}")
    } else {
        format!("au {element}")
    }
}

/// [`planifier_avec`] pour l'objectif de la demande, ou pour celui d'une variante à Flux.
fn planifier_variante(
    demande: &DemandePlan,
    table: &TablePrix,
    annuler: &AtomicBool,
    essais_max: u64,
    variante: Option<&VarianteFlux>,
) -> Result<(ResultatPlan, PlanActif), ErreurAtelier> {
    let (d, pb) = pool_rune(&demande.base_id, demande.ilvl, demande.rune.as_deref())?;
    let ilvl = u8::try_from(demande.ilvl).map_err(|_| ErreurAtelier::Niveau(demande.ilvl))?;
    let classe_base = base(d, &demande.base_id)?.classe.clone();
    let opts = &demande.finitions;
    let prix_de = |id: &str| {
        table
            .prix
            .get(id)
            .copied()
            .filter(|p| p.is_finite() && *p >= 0.0)
    };
    let prix_serle = if opts.serle {
        if !CLASSES_AUGMENT.contains(&classe_base.as_str()) {
            return Err(ErreurAtelier::Objectif(format!(
                "{} ne se sertit pas sur cette classe d'objet",
                SERLE.1
            )));
        }
        Some(prix_de(SERLE.0).ok_or_else(|| {
            ErreurAtelier::Prix(format!(
                "{} sans prix : actualise les cours ou saisis-le dans la table des prix",
                SERLE.1
            ))
        })?)
    } else {
        None
    };
    let mut pool_base = pb.pool.clone();
    if prix_serle.is_some() {
        // « +1 Suffix Modifier allowed » : un suffixe de plus, dès le départ du calcul
        pool_base.cap_delta.1 += 1;
    }
    let pool = Arc::new(pool_base);
    let voulus = variante.map_or(&demande.voulus, |v| &v.voulus);
    let mut goal = Goal::new(&pool, voulus).map_err(ErreurAtelier::Objectif)?;
    if let Some(v) = variante {
        goal.refuser_tout(v.k);
        for &i in &v.acceptes {
            goal.accepter(&pool, v.k, i);
        }
        for &g in &v.zone {
            goal.ajouter_zone(v.k, g);
        }
    }
    let goal = Arc::new(goal);

    let actives = actives(&demande.exclues, &table.prix);
    let mut acts =
        actions(&table.prix, Some(&actives)).map_err(|e| ErreurAtelier::Prix(e.to_string()))?;
    let classe = &base(d, &demande.base_id)?.classe;
    let abandon = acts.pop();
    acts.extend(actions_essences(
        &d.essences,
        classe,
        &pool,
        &goal,
        table,
        &demande.exclues,
    ));
    acts.extend(actions_os(classe, demande.ilvl, table, &demande.exclues));
    acts.extend(actions_marques(
        classe,
        demande.ilvl,
        table,
        &demande.exclues,
    ));
    acts.extend(abandon);
    if variante.is_some() {
        // le Flux vient en dernier : objet ni corrompu, ni au mod de départ fracturé (le jeu ne le
        // change pas), donc ni fracture, ni marquage, ni pari de corruption en route
        acts.retain(|a| match &a.kind {
            ActionKind::Currency(c) => !matches!(
                c.kind,
                CurrencyKind::Fracture
                    | CurrencyKind::Forgemark
                    | CurrencyKind::Vaal
                    | CurrencyKind::VaalCorruption
            ),
            ActionKind::Abandon => true,
        });
    }
    if pool.magique_seulement {
        // flacon ou charme : seules les monnaies d'un objet Magique servent
        acts.retain(|a| match &a.kind {
            ActionKind::Currency(c) => matches!(
                c.kind,
                CurrencyKind::Transmute | CurrencyKind::Augment | CurrencyKind::Annul
            ),
            ActionKind::Abandon => true,
        });
    }
    let (mut prix_base, revente) = table.base();
    // la rune reste sertie : chaque base neuve (départ ou après un abandon) en demande une
    if let Some(r) = rune_pour(classe, demande.rune.as_deref())? {
        prix_base += table.prix.get(r.id).copied().ok_or_else(|| {
            ErreurAtelier::Prix(format!(
                "{} sans prix : saisis-le dans la table des prix",
                r.nom
            ))
        })?;
    }
    let goal_items: Vec<GoalItem> = voulus
        .iter()
        .map(|w| {
            let meilleur = pool
                .affixes
                .iter()
                .filter(|a| a.group == w.group && a.family_id == w.family)
                .min_by_key(|a| a.tier);
            GoalItem {
                label: meilleur.map(|a| a.text.clone()).unwrap_or_default(),
                slot: meilleur.map(|a| a.slot).unwrap_or(Slot::Prefix),
                group: w.group,
                family_id: w.family,
                max_tier: w.max_tier,
                nature: w.nature,
            }
        })
        .collect();

    let labels: Vec<String> = goal_items.iter().map(|g| g.label.clone()).collect();
    let model = Model::new(pool, goal, ilvl, acts, prix_base, revente);
    let (depart, objet_mc, mods_depart) = match demande.texte_depart() {
        Some(texte) => {
            let (etat, item, mods) = self::depart(demande, texte, &model, &pb.sans_poids)?;
            if variante.is_some_and(|v| etat.frac as usize == v.k + 1) {
                return Err(ErreurAtelier::ObjetDepart(
                    "mod de départ fracturé : un Flux ne le change pas".into(),
                ));
            }
            (etat, item, Some(mods))
        }
        None => (
            MacroState::empty(Rarity::Normal),
            Some(ItemState::new(Rarity::Normal, ilvl)),
            None,
        ),
    };
    let sol = solve(&model, &[depart], &SolveConfig::default(), annuler).map_err(|e| {
        // objectif inatteignable : souvent faute de cours (os, Omens sans prix jamais proposés)
        let manque = sans_prix(classe, demande.ilvl, table, &demande.exclues);
        if e.contains("inatteignable") && !manque.is_empty() {
            ErreurAtelier::Solveur(format!(
                "{e}. Sans prix, donc jamais proposés : {}. Actualise les cours ou saisis leur prix dans \
                 la table des prix",
                manque.join(", ")
            ))
        } else {
            ErreurAtelier::Solveur(e)
        }
    })?;
    let mut plan = build_plan(
        &PlanInputs {
            model: &model,
            sol: &sol,
            start: depart,
            base_id: &demande.base_id,
            base_cost: prix_base,
            salvage: revente,
            goal_items,
            prices_source: source_des_prix(table),
        },
        &PlanConfig::default(),
    )
    .map_err(ErreurAtelier::Solveur)?;
    if mods_depart.is_some() {
        // L'objet de départ est déjà payé : seules les bases neuves après un abandon s'achètent.
        for l in plan.shopping.iter_mut().filter(|l| l.id == "__base") {
            l.expected_count -= 1.0;
            l.expected_cost -= prix_base;
            l.label = "Bases neuves (après un abandon)".into();
        }
        plan.shopping
            .retain(|l| l.id != "__base" || l.expected_count > 1e-9);
    }
    let (essais, max_pas) = taille_verification(&plan.shopping);
    let essais = essais.min(essais_max.max(1));
    // vérification bornée dans le temps : un craft très long (des dizaines de milliers de monnaies par
    // essai) se vérifie sur moins d'essais au lieu de bloquer le plan
    let debut_verif = std::time::Instant::now();
    let stop = || {
        annuler.load(std::sync::atomic::Ordering::Relaxed)
            || debut_verif.elapsed() > DUREE_VERIFICATION
    };
    plan.mc = objet_mc.and_then(|item| {
        verify_policy_borne(
            &model,
            &sol,
            item,
            essais,
            max_pas,
            GRAINE_VERIFICATION,
            &stop,
        )
    });
    let bilan = match (&demande.stock, objet_mc) {
        (Some(stock), Some(item)) => Some(super::stock::bilan(
            &model,
            &sol,
            item,
            essais,
            max_pas,
            GRAINE_VERIFICATION,
            stock,
            mods_depart.is_none(),
            variante.map(|v| v.flux.id),
        )),
        _ => None,
    };
    if let Some(v) = variante {
        ajouter_flux(&mut plan, v);
    }
    let finitions = finitions(opts, &classe_base, prix_serle, &prix_de, &mut plan);

    // Prix réellement utilisés par le plan (achats moyens), avec leur source.
    let mut utilises: BTreeSet<&str> = BTreeSet::new();
    for ligne in &plan.shopping {
        if ligne.id == "__base" {
            utilises.extend([BASE_NEUVE, REVENTE_BASE]);
        } else {
            utilises.extend(ligne.id.split('+'));
        }
    }
    let prix = utilises
        .into_iter()
        .filter_map(|id| {
            Some(PrixUtilise {
                id: id.to_string(),
                prix: *table.prix.get(id)?,
                source: *table.sources.get(id)?,
            })
        })
        .collect();

    let resultat = ResultatPlan {
        complet: pb.complet(),
        poids_approximatifs: pb.poids_approximatifs,
        sans_poids: pb.sans_poids.len(),
        poids_complement: pb.poids_complement,
        poids_reportes: pb.poids_reportes,
        prix,
        ligue: table.marche.as_ref().map(|m| m.ligue.clone()),
        attribution: attribution(d),
        plan,
        depart: mods_depart,
        stock: bilan,
        conseil_fracture: conseil_fracture(&model.pool, voulus),
        finitions,
    };
    let base_nom = base(d, &demande.base_id)?.nom.clone();
    let actif = PlanActif {
        base_id: demande.base_id.clone(),
        base_nom,
        ilvl,
        labels,
        expected_cost: resultat.plan.expected_cost,
        model,
        sol,
        sans_poids: pb.sans_poids,
        finition: resultat.plan.flux.clone(),
    };
    Ok((resultat, actif))
}

/// Étapes de finition du plan. Serle's Triumph : prix compté une fois dans le coût espéré, les achats et
/// la vérification. Qualité et châsse par Vaal Orb : affichées avec leur coût, hors coût espéré (leur
/// risque n'est pas chiffrable ou l'étape corrompt l'objet).
fn finitions(
    opts: &OptionsFinition,
    classe: &str,
    prix_serle: Option<f64>,
    prix_de: &dyn Fn(&str) -> Option<f64>,
    plan: &mut CraftPlan,
) -> Vec<Finition> {
    let mut out = Vec::new();
    if let Some(p) = prix_serle {
        ajouter_cout_fixe(plan, SERLE.0, &format!("{}, serti une fois", SERLE.1), p);
        out.push(Finition {
            id: SERLE.0.into(),
            nom: SERLE.1.into(),
            texte: "Serti dans la châsse d'Augment : un 4e suffixe permis. Le plan en tient compte ; à \
                    sertir une fois le plus risqué passé (fracture), il n'est compté qu'une fois."
                .into(),
            cout: Some(p),
            compris: true,
        });
    }
    if opts.qualite && CLASSES_MARTIALES.contains(&classe) {
        // au moins +1 % par Whetstone : 20 au plus pour passer de 0 à 20 %
        let w = prix_de(WHETSTONE.0).map(|p| 20.0 * p);
        let i = prix_de(INFUSER.0);
        out.push(Finition {
            id: WHETSTONE.0.into(),
            nom: format!("Qualité : {}", WHETSTONE.1),
            texte: "Sur la base blanche, avant la première monnaie : jusqu'à 20 % de qualité (20 \
                    Whetstones au plus)."
                .into(),
            cout: w,
            compris: false,
        });
        out.push(Finition {
            id: INFUSER.0.into(),
            nom: format!("Qualité : {}", INFUSER.1),
            texte: "Ensuite, jusqu'à 30 % : chaque Infuser ajoute de la qualité au-delà du maximum mais \
                    peut corrompre l'objet (chance non publiée par GGG, Augur ne la chiffre pas). Prix \
                    d'un Infuser."
                .into(),
            cout: i,
            compris: false,
        });
    }
    if opts.chasse_vaal && CLASSES_AUGMENT.contains(&classe) {
        let vaal = prix_de("vaal");
        let omen = prix_de("omen_corruption");
        out.push(Finition {
            id: "vaal".into(),
            nom: "Châsse en plus : Vaal Orb".into(),
            texte: match (vaal, omen) {
                (Some(_), Some(o)) => format!(
                    "En tout dernier, l'objet fini : 1 chance sur 4 d'une châsse de plus (1 sur 3 avec \
                     l'Omen of Corruption, {o:.0} ex de plus). 1 chance sur 4 que 1 à 3 mods soient \
                     relancés ; l'objet est corrompu dans tous les cas."
                ),
                _ => "En tout dernier, l'objet fini : 1 chance sur 4 d'une châsse de plus (1 sur 3 avec \
                      l'Omen of Corruption). 1 chance sur 4 que 1 à 3 mods soient relancés ; l'objet \
                      est corrompu dans tous les cas."
                    .into(),
            },
            cout: vaal,
            compris: false,
        });
    }
    out
}

/// Coût payé une seule fois sur l'objet réussi : ajouté au coût espéré, aux achats et à chaque essai de
/// la vérification.
fn ajouter_cout_fixe(plan: &mut CraftPlan, id: &str, label: &str, prix: f64) {
    plan.expected_cost += prix;
    plan.shopping.push(ShoppingLine {
        id: id.to_string(),
        label: label.to_string(),
        expected_count: 1.0,
        unit_cost: prix,
        expected_cost: prix,
    });
    if let Some(mc) = plan.mc.as_mut() {
        mc.mean_cost += prix;
        mc.ci95_mean = (mc.ci95_mean.0 + prix, mc.ci95_mean.1 + prix);
        mc.median_cost += prix;
        mc.p90_cost += prix;
        mc.p99_cost += prix;
        mc.cost_quantiles.iter_mut().for_each(|q| *q += prix);
    }
}

/// Le Flux, appliqué une fois sur l'objet réussi : son prix s'ajoute au coût espéré, aux achats et à
/// chaque essai de la vérification.
fn ajouter_flux(plan: &mut CraftPlan, v: &VarianteFlux) {
    plan.expected_cost += v.prix;
    plan.shopping.push(ShoppingLine {
        id: v.flux.id.to_string(),
        label: format!("{}, à la fin", v.flux.nom),
        expected_count: 1.0,
        unit_cost: v.prix,
        expected_cost: v.prix,
    });
    if let Some(mc) = plan.mc.as_mut() {
        mc.mean_cost += v.prix;
        mc.ci95_mean = (mc.ci95_mean.0 + v.prix, mc.ci95_mean.1 + v.prix);
        mc.median_cost += v.prix;
        mc.p90_cost += v.prix;
        mc.p99_cost += v.prix;
        mc.cost_quantiles.iter_mut().for_each(|q| *q += v.prix);
    }
    plan.flux = Some(FluxStep {
        id: v.flux.id.to_string(),
        name: v.flux.nom.to_string(),
        from: ELEMENTS[v.depuis].to_string(),
        to: ELEMENTS[v.flux.vers].to_string(),
        text: v.texte.clone(),
        cost: v.prix,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn donnees_embarquees_lisibles() {
        let d = donnees().unwrap();
        assert!(d.mods.mods.len() > 1000);
        assert_eq!(d.releve.licence, "CC BY-NC-SA 3.0");
        let b = bases().unwrap();
        assert!(b.len() > 100, "{} bases", b.len());
        assert!(b.iter().any(|b| b.nom == "Suede Bracers"));
        // dagues complétées par Craft of Exile ; bases [DNT] et à pool douteux écartées
        assert!(b.iter().any(|b| b.classe == "Dagger"));
        assert!(!b.iter().any(|b| ecartee(&b.nom)));
        assert!(!b.iter().any(|b| b.nom.contains("Fists of Stone")));
        // 35 + Vaal Orb et Omen of Corruption + 8 Omens de Désécration (Putrefaction comprise) et
        // Omen of Light + 11 os (Altered Collarbone compris) + 17 matières de marquage (Sanguar comprises) et 4 Fluxes (1.0)
        // + 6 runes d'Expedition à influence + Serle's Triumph, Whetstone et Vaal Blacksmith's Infuser
        assert_eq!(
            catalogue().len(),
            35 + 2 + 8 + 11 + 17 + 4 + 6 + 3 + d.essences.len()
        );
        assert_eq!(d.flux.len(), 15);
        assert!(d.essences.len() > 90);
        assert_eq!(d.essences.iter().filter(|e| e.genre == "alloy").count(), 13);
        // chaque mod garanti est dans les tables embarquées
        for e in &d.essences {
            for m in e.cibles.values().flatten() {
                assert!(d.mods.mods.iter().any(|x| &x.id == m), "{} : {m}", e.id);
            }
        }
    }

    /// Classes ajoutées au lot 4 : talismans et pièges (poids mesurés ; Craft of Exile 1.0 pour les
    /// pièges), joyaux, flacons et charmes (aucun poids mesuré : poids uniforme, signalé approximatif).
    #[test]
    fn classes_du_lot_4() {
        let b = bases().unwrap();
        let d = donnees().unwrap();
        for (classe, approx) in [
            ("Talisman", false),
            ("Jewel", true),
            ("LifeFlask", true),
            ("ManaFlask", true),
            ("UtilityFlask", true),
            ("TrapTool", false),
        ] {
            let v: Vec<_> = b.iter().filter(|x| x.classe == classe).collect();
            assert!(!v.is_empty(), "{classe}");
            assert!(v.iter().all(|x| x.approximatif == approx), "{classe}");
            let (_, pb) = pool(&v[0].id, 82).unwrap();
            eprintln!(
                "{classe} {} : {} mods, page {}",
                v[0].nom,
                pb.pool.affixes.len(),
                pb.page
            );
            assert_eq!(
                pb.pool.magique_seulement,
                classe.ends_with("Flask"),
                "{classe}"
            );
            let cap = if classe == "Jewel" { (2, 2) } else { (3, 3) };
            assert_eq!(pb.pool.rare_cap, cap, "{classe}");
            // pas de mod de flacon sur un objet qui n'en est pas un
            let flacon = classe.ends_with("Flask");
            assert!(pb.pool.affixes.iter().filter(|a| !a.desecrated).all(|a| {
                let m = d.mods.mods.iter().find(|m| m.id == a.id).unwrap();
                (m.domaine == "flask") == flacon
            }));
        }
    }

    /// Toutes les Essences cotées (relevé poe.ninja réel du 08/11/2026) : le calcul reste rapide et le
    /// moteur exact confirme le coût du solveur.
    #[test]
    fn plan_avec_les_essences_cotees() {
        let chemin = format!(
            "{}/tests/donnees/forge/ninja-essences.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let doc = serde_json::from_str(&std::fs::read_to_string(chemin).unwrap()).unwrap();
        let releve = super::super::ninja::releve("L", 1, &[("Essences", doc)], None).unwrap();
        let mut table = TablePrix::indicative();
        table.appliquer_marche(releve);
        let id = bases()
            .unwrap()
            .into_iter()
            .find(|b| b.nom == "Suede Bracers")
            .unwrap()
            .id;
        let a = affixes(&id, 75).unwrap();
        let voulu = |texte: &str| {
            let g = a
                .affixes
                .iter()
                .find(|g| !g.essence && g.libelle.contains(texte))
                .unwrap();
            WantedAffix {
                group: g.group,
                family: g.family,
                max_tier: 2,
                nature: Default::default(),
            }
        };
        let demande = DemandePlan {
            rune: None,
            base_id: id,
            ilvl: 75,
            voulus: vec![voulu("maximum Life"), voulu("Fire Resistance")],
            exclues: vec![],
            objet_depart: None,
            stock: None,
            finitions: Default::default(),
        };
        let debut = std::time::Instant::now();
        let (r, _) = planifier(&demande, &table, &AtomicBool::new(false)).unwrap();
        for l in &r.plan.shopping {
            eprintln!(
                "{} {:.2} x {:.2} = {:.1}",
                l.id, l.expected_count, l.unit_cost, l.expected_cost
            );
        }
        let mc = r.plan.mc.as_ref().unwrap();
        assert!(
            (mc.mean_cost - r.plan.expected_cost).abs() < 0.05 * r.plan.expected_cost,
            "solveur {} / moteur {} censures {}",
            r.plan.expected_cost,
            mc.mean_cost,
            mc.censored
        );
        eprintln!(
            "{} ex en {:?}, achats {:?}",
            r.plan.expected_cost,
            debut.elapsed(),
            r.plan.shopping.iter().map(|s| &s.id).collect::<Vec<_>>()
        );
    }

    /// Armure de corps : le % de vie n'existe que par la Perfect Essence of the Body (mod réservé aux
    /// Essences). Le plan passe par elle dès qu'elle a un prix, et jamais sans.
    #[test]
    fn plan_avec_une_essence_perfect() {
        let b = bases()
            .unwrap()
            .into_iter()
            .find(|b| b.classe == "Body Armour" && b.page == "Body_Armours_int")
            .unwrap();
        let a = affixes(&b.id, 80).unwrap();
        let vie = a
            .affixes
            .iter()
            .find(|g| g.essence && g.libelle.contains("increased maximum Life"))
            .unwrap();
        assert_eq!(vie.part, 0.0);
        let demande = DemandePlan {
            rune: None,
            base_id: b.id.clone(),
            ilvl: 80,
            voulus: vec![WantedAffix {
                group: vie.group,
                family: vie.family,
                max_tier: u8::MAX,
                nature: Default::default(),
            }],
            exclues: vec![],
            objet_depart: None,
            stock: None,
            finitions: Default::default(),
        };
        let annuler = AtomicBool::new(false);
        let mut table = TablePrix::indicative();
        assert!(matches!(
            planifier(&demande, &table, &annuler),
            Err(ErreurAtelier::Solveur(_))
        ));
        table
            .saisir(&[("perfect-essence-of-the-body".to_string(), 50.0)].into())
            .unwrap();
        let (r, _) = planifier(&demande, &table, &annuler).unwrap();
        let achats: Vec<&str> = r.plan.shopping.iter().map(|s| s.id.as_str()).collect();
        assert!(
            achats.contains(&"perfect-essence-of-the-body"),
            "{achats:?}"
        );
        let mc = r.plan.mc.as_ref().unwrap();
        assert!(
            (mc.mean_cost - r.plan.expected_cost).abs() < 0.05 * r.plan.expected_cost,
            "solveur {} / moteur {} censures {}",
            r.plan.expected_cost,
            mc.mean_cost,
            mc.censored
        );
        let exclues = DemandePlan {
            exclues: vec![ESSENCES.to_string()],
            ..demande
        };
        assert!(planifier(&exclues, &table, &annuler).is_err());
    }

    /// Tous les Omens du catalogue cotés (saisie) : le plan les considère, et le moteur exact confirme son
    /// coût ; la Perfect Essence est aussi proposée avec l'Omen of Crystallisation.
    #[test]
    fn plan_avec_tous_les_omens() {
        let b = bases()
            .unwrap()
            .into_iter()
            .find(|b| b.classe == "Body Armour" && b.page == "Body_Armours_int")
            .unwrap();
        let a = affixes(&b.id, 80).unwrap();
        let vie = a
            .affixes
            .iter()
            .find(|g| g.essence && g.libelle.contains("increased maximum Life"))
            .unwrap();
        let feu = a
            .affixes
            .iter()
            .find(|g| !g.essence && g.libelle.contains("Fire Resistance"))
            .unwrap();
        let demande = DemandePlan {
            rune: None,
            base_id: b.id.clone(),
            ilvl: 80,
            voulus: vec![
                WantedAffix {
                    group: vie.group,
                    family: vie.family,
                    max_tier: u8::MAX,
                    nature: Default::default(),
                },
                WantedAffix {
                    group: feu.group,
                    family: feu.family,
                    max_tier: 2,
                    nature: Default::default(),
                },
            ],
            exclues: vec![],
            objet_depart: None,
            stock: None,
            finitions: Default::default(),
        };
        let mut table = TablePrix::indicative();
        let mut saisie: BTreeMap<String, f64> =
            OMENS.iter().map(|o| (o.id.to_string(), 3.0)).collect();
        saisie.insert("perfect-essence-of-the-body".into(), 50.0);
        table.saisir(&saisie).unwrap();
        let (d, pb) = pool(&b.id, 80).unwrap();
        let goal = Goal::new(&pb.pool, &demande.voulus).unwrap();
        let ess = actions_essences(&d.essences, &b.classe, &pb.pool, &goal, &table, &[]);
        assert!(
            ess.iter()
                .any(|e| e.id == "perfect-essence-of-the-body+omen_sinistral_crystallisation"),
            "{:?}",
            ess.iter().map(|e| &e.id).collect::<Vec<_>>()
        );
        let (r, _) = planifier(&demande, &table, &AtomicBool::new(false)).unwrap();
        for l in &r.plan.shopping {
            eprintln!(
                "{} {:.2} x {:.2} = {:.1}",
                l.id, l.expected_count, l.unit_cost, l.expected_cost
            );
        }
        let mc = r.plan.mc.as_ref().unwrap();
        assert!(
            (mc.mean_cost - r.plan.expected_cost).abs() < 0.05 * r.plan.expected_cost,
            "solveur {} / moteur {} censures {}",
            r.plan.expected_cost,
            mc.mean_cost,
            mc.censored
        );
    }

    /// Plan sur une Essence ou un Alloy à prix saisi, dont l'objectif est un mod que seule elle pose ;
    /// le moteur exact confirme le coût du solveur.
    fn plan_par(classe: &str, ilvl: u32, texte: &str, id: &str, prix: f64) -> ResultatPlan {
        let b = bases()
            .unwrap()
            .into_iter()
            .find(|b| b.classe == classe)
            .unwrap();
        let a = affixes(&b.id, ilvl).unwrap();
        let g = a
            .affixes
            .iter()
            .find(|g| g.essence && g.libelle.contains(texte))
            .unwrap_or_else(|| panic!("{texte} absent"));
        let demande = DemandePlan {
            rune: None,
            base_id: b.id.clone(),
            ilvl,
            voulus: vec![WantedAffix {
                group: g.group,
                family: g.family,
                max_tier: u8::MAX,
                nature: Default::default(),
            }],
            exclues: vec![],
            objet_depart: None,
            stock: None,
            finitions: Default::default(),
        };
        let mut table = TablePrix::indicative();
        table.saisir(&[(id.to_string(), prix)].into()).unwrap();
        let (r, _) = planifier(&demande, &table, &AtomicBool::new(false)).unwrap();
        let achats: Vec<&str> = r.plan.shopping.iter().map(|s| s.id.as_str()).collect();
        assert!(achats.contains(&id), "{achats:?}");
        let mc = r.plan.mc.as_ref().unwrap();
        assert!(
            (mc.mean_cost - r.plan.expected_cost).abs() < 0.05 * r.plan.expected_cost,
            "solveur {} / moteur {} censures {}",
            r.plan.expected_cost,
            mc.mean_cost,
            mc.censored
        );
        r
    }

    /// Plan dont les voulus sont donnés par identifiant de mod (pire tier de leur famille accepté), prix
    /// indicatifs plus ceux saisis ; le moteur exact confirme le coût du solveur.
    fn plan_ids(base: &str, ilvl: u32, ids: &[&str], saisie: &[(&str, f64)]) -> ResultatPlan {
        let avec: Vec<(&str, Nature)> = ids.iter().map(|id| (*id, Nature::Indifferente)).collect();
        plan_natures(base, ilvl, &avec, saisie)
    }

    /// Craft d'arme de la vidéo du 02/01/2027 (bâton ilvl 81) : crit fracturé, +5 Melee Skills, vitesse
    /// d'attaque désacralisée et foudre au meilleur palier. Avant : évaluation de politique refusée pour un
    /// résidu de 1e-9, value iteration seule non convergée en 45 s (plan absurde), puis vérification sans
    /// fin. Le plan doit converger vite et la vérification confirmer son coût.
    #[test]
    fn craft_du_baton_de_la_video() {
        let base = "Metadata/Items/Weapons/TwoHandWeapons/Staves/FourQuarterstaff3Endgame";
        let ids = [
            ("LocalIncreasedCriticalStrikeChance6", Nature::Fracture),
            (
                "GlobalMeleeSkillGemLevelTwoHandWeapon5",
                Nature::Indifferente,
            ),
            ("LocalIncreasedAttackSpeed8", Nature::Desacralise),
            ("LocalAddedLightningDamageTwoHand10", Nature::Indifferente),
        ];
        let (_, pb) = pool(base, 81).unwrap();
        let voulus = ids
            .iter()
            .map(|&(id, nature)| {
                let a = pb.pool.affixes.iter().find(|a| a.id == id).unwrap();
                WantedAffix {
                    group: a.group,
                    family: a.family_id,
                    max_tier: a.tier,
                    nature,
                }
            })
            .collect();
        let demande = DemandePlan {
            rune: None,
            base_id: base.into(),
            ilvl: 81,
            voulus,
            exclues: vec![],
            objet_depart: None,
            stock: None,
            finitions: Default::default(),
        };
        let mut table = TablePrix::indicative();
        let saisie: BTreeMap<String, f64> = [
            ("preserved_jawbone", 3.0),
            ("ancient_jawbone", 20.0),
            ("gnawed_jawbone", 1.0),
            ("omen_whittling", 300.0),
            ("omen_greater_exaltation", 100.0),
            ("omen_light", 20.0),
            ("omen_dextral_necromancy", 20.0),
            ("omen_sinistral_necromancy", 20.0),
            ("omen_abyssal_echoes", 30.0),
            ("omen_greater_annulment", 200.0),
        ]
        .iter()
        .map(|(k, v)| (k.to_string(), *v))
        .collect();
        table.saisir(&saisie).unwrap();
        let (r, _) = planifier(&demande, &table, &AtomicBool::new(false)).unwrap();
        assert!(r.plan.solver.converged, "{:?}", r.plan.solver);
        let mc = r.plan.mc.as_ref().expect("vérification faite");
        assert!(
            (mc.mean_cost - r.plan.expected_cost).abs() < 0.1 * r.plan.expected_cost,
            "solveur {} / moteur {}",
            r.plan.expected_cost,
            mc.mean_cost
        );
        let ids: Vec<&str> = r.plan.shopping.iter().map(|l| l.id.as_str()).collect();
        assert!(ids.iter().any(|i| i.contains("omen_whittling")), "{ids:?}");
        assert!(
            ids.iter().any(|i| i.contains("omen_abyssal_echoes")),
            "{ids:?}"
        );
    }

    fn plan_natures(
        base: &str,
        ilvl: u32,
        ids: &[(&str, Nature)],
        saisie: &[(&str, f64)],
    ) -> ResultatPlan {
        let (_, pb) = pool(base, ilvl).unwrap();
        let voulus = ids
            .iter()
            .map(|&(id, nature)| {
                let a = pb.pool.affixes.iter().find(|a| a.id == *id).unwrap();
                let pire = pb
                    .pool
                    .affixes
                    .iter()
                    .filter(|b| b.group == a.group && b.family_id == a.family_id)
                    .map(|b| b.tier)
                    .max()
                    .unwrap();
                WantedAffix {
                    group: a.group,
                    family: a.family_id,
                    max_tier: pire,
                    nature,
                }
            })
            .collect();
        let demande = DemandePlan {
            rune: None,
            base_id: base.into(),
            ilvl,
            voulus,
            exclues: vec![],
            objet_depart: None,
            stock: None,
            finitions: Default::default(),
        };
        let mut table = TablePrix::indicative();
        let saisie: BTreeMap<String, f64> =
            saisie.iter().map(|(k, v)| (k.to_string(), *v)).collect();
        table.saisir(&saisie).unwrap();
        let (r, _) = planifier(&demande, &table, &AtomicBool::new(false)).unwrap();
        for l in &r.plan.shopping {
            eprintln!(
                "{} {:.2} x {:.2} = {:.1}",
                l.id, l.expected_count, l.unit_cost, l.expected_cost
            );
        }
        let mc = r.plan.mc.as_ref().unwrap();
        assert!(
            (mc.mean_cost - r.plan.expected_cost).abs() < 0.05 * r.plan.expected_cost,
            "solveur {} / moteur {} censures {}",
            r.plan.expected_cost,
            mc.mean_cost,
            mc.censored
        );
        r
    }

    /// Anneau : la vie voulue fracturée passe par une Fracturing Orb (ou un marquage) et coûte plus cher que
    /// la vie « peu importe » ; le moteur exact (qui exige le mod fracturé) confirme le coût.
    /// Bâton : Serle's Triumph ajoute un suffixe permis (4 suffixes voulus deviennent possibles) et son prix
    /// est compté une fois ; qualité et châsse par Vaal Orb sont affichées hors coût espéré.
    #[test]
    fn finitions_serle_qualite_chasse() {
        let base = "Metadata/Items/Weapons/TwoHandWeapons/Staves/FourQuarterstaff3Endgame";
        let (_, pb) = pool(base, 81).unwrap();
        // quatre suffixes voulus, au palier le plus bas accepté (calcul rapide)
        let voulus: Vec<WantedAffix> = [
            "LocalIncreasedCriticalStrikeChance1",
            "LocalCriticalMultiplier1",
            "LocalIncreasedAttackSpeed1",
            "Dexterity1",
        ]
        .iter()
        .map(|id| {
            let a = pb.pool.affixes.iter().find(|a| a.id == *id).unwrap();
            let pire = pb
                .pool
                .affixes
                .iter()
                .filter(|b| b.group == a.group && b.family_id == a.family_id)
                .map(|b| b.tier)
                .max()
                .unwrap();
            WantedAffix {
                group: a.group,
                family: a.family_id,
                max_tier: pire,
                nature: Nature::Indifferente,
            }
        })
        .collect();
        let mut demande = DemandePlan {
            rune: None,
            base_id: base.into(),
            ilvl: 81,
            voulus,
            exclues: vec![],
            objet_depart: None,
            stock: None,
            finitions: Default::default(),
        };
        let mut table = TablePrix::indicative();
        table
            .saisir(&BTreeMap::from([
                ("serles_triumph".to_string(), 500.0),
                ("whetstone".to_string(), 1.0),
                ("vaal_blacksmiths_infuser".to_string(), 30.0),
                ("vaal".to_string(), 2.0),
            ]))
            .unwrap();
        let annuler = AtomicBool::new(false);
        assert!(
            planifier(&demande, &table, &annuler).is_err(),
            "4 suffixes sans Serle"
        );
        demande.finitions = OptionsFinition {
            serle: true,
            qualite: true,
            chasse_vaal: true,
        };
        let (r, _) = planifier(&demande, &table, &annuler).unwrap();
        let serle = r
            .plan
            .shopping
            .iter()
            .find(|l| l.id == "serles_triumph")
            .expect("Serle's Triumph aux achats");
        assert_eq!(serle.expected_count, 1.0);
        let ids: Vec<(&str, bool, Option<f64>)> = r
            .finitions
            .iter()
            .map(|f| (f.id.as_str(), f.compris, f.cout))
            .collect();
        assert_eq!(
            ids,
            [
                ("serles_triumph", true, Some(500.0)),
                ("whetstone", false, Some(20.0)),
                ("vaal_blacksmiths_infuser", false, Some(30.0)),
                ("vaal", false, Some(2.0)),
            ]
        );
        // sur un anneau : ni châsse d'Augment ni arme martiale
        let a = affixes("Metadata/Items/Rings/FourRing3", 82).unwrap();
        assert!(!a.augment && !a.martiale);
        let a = affixes(base, 81).unwrap();
        assert!(a.augment && a.martiale);
    }

    /// Bâton : fracturer « +5 Melee Skills » (niveau 81) plutôt que le crit (73) fait conseiller le crit.
    #[test]
    fn conseil_du_mod_a_fracturer() {
        let base = "Metadata/Items/Weapons/TwoHandWeapons/Staves/FourQuarterstaff3Endgame";
        let (_, pb) = pool(base, 81).unwrap();
        let w = |id: &str, nature: Nature| {
            let a = pb.pool.affixes.iter().find(|a| a.id == id).unwrap();
            WantedAffix {
                group: a.group,
                family: a.family_id,
                max_tier: a.tier,
                nature,
            }
        };
        let skills = "GlobalMeleeSkillGemLevelTwoHandWeapon5";
        let crit = "LocalIncreasedCriticalStrikeChance6";
        let c = conseil_fracture(
            &pb.pool,
            &[w(skills, Nature::Fracture), w(crit, Nature::Indifferente)],
        )
        .unwrap();
        assert_eq!((c.niveau_fracture, c.niveau_conseille), (81, 73));
        assert!(c.conseille.contains("Critical Hit Chance"), "{c:?}");
        assert!(
            conseil_fracture(
                &pb.pool,
                &[w(skills, Nature::Indifferente), w(crit, Nature::Fracture)],
            )
            .is_none()
        );
    }

    /// Bâton, vitesse d'attaque voulue « désacralisée » sans aucun cours d'os : le message dit ce qui manque
    /// au lieu d'un simple « inatteignable ».
    #[test]
    fn inatteignable_faute_de_prix_dit_ce_qui_manque() {
        let base = "Metadata/Items/Weapons/TwoHandWeapons/Staves/FourQuarterstaff3Endgame";
        let (_, pb) = pool(base, 81).unwrap();
        let a = pb
            .pool
            .affixes
            .iter()
            .find(|a| a.id == "LocalIncreasedAttackSpeed8")
            .unwrap();
        let demande = DemandePlan {
            rune: None,
            base_id: base.into(),
            ilvl: 81,
            voulus: vec![WantedAffix {
                group: a.group,
                family: a.family_id,
                max_tier: a.tier,
                nature: Nature::Desacralise,
            }],
            exclues: vec![],
            objet_depart: None,
            stock: None,
            finitions: Default::default(),
        };
        let e = planifier(&demande, &TablePrix::indicative(), &AtomicBool::new(false))
            .err()
            .expect("sans os, pas de mod désacralisé")
            .to_string();
        assert!(e.contains("Preserved Jawbone"), "{e}");
        assert!(e.contains("Omen of Dextral Necromancy"), "{e}");
        assert!(!e.contains("Preserved Rib"), "{e}");
    }

    #[test]
    fn plan_avec_mod_voulu_fracture() {
        let base = "Metadata/Items/Rings/FourRing3";
        let libre = plan_natures(
            base,
            82,
            &[
                ("IncreasedLife1", Nature::Indifferente),
                ("FireResist1", Nature::Indifferente),
            ],
            &[],
        );
        let r = plan_natures(
            base,
            82,
            &[
                ("IncreasedLife1", Nature::Fracture),
                ("FireResist1", Nature::Indifferente),
            ],
            &[],
        );
        let achats: Vec<&str> = r.plan.shopping.iter().map(|s| s.id.as_str()).collect();
        assert!(
            achats
                .iter()
                .any(|a| a.starts_with("fracture") || a.contains("iron") || a.contains("gold")),
            "{achats:?}"
        );
        assert!(
            r.plan.expected_cost > libre.plan.expected_cost,
            "fracturé {} / libre {}",
            r.plan.expected_cost,
            libre.plan.expected_cost
        );
        // Fracture en premier (règle de Max, 01/01/2027) : tant que le mod n'est pas fracturé, le plan ne
        // monte jamais l'objet au-delà de 4 mods.
        let j = serde_json::to_value(&r.plan).unwrap();
        for (id, n) in j["nodes"].as_object().unwrap() {
            let e = &n["state"];
            if !e["fracturedWanted"].is_null() || n["kind"] != "action" {
                continue;
            }
            let mods = e["heldWanted"].as_array().unwrap().len()
                + e["blockedWanted"].as_array().unwrap().len()
                + e["badPrefixes"].as_u64().unwrap() as usize
                + e["badSuffixes"].as_u64().unwrap() as usize;
            assert!(mods <= 4, "{id} : {mods} mods sans fracture ({e})");
        }
    }

    /// Anneau : la résistance au feu voulue désacralisée passe par un os (révélation du Well of Souls).
    #[test]
    fn plan_avec_mod_voulu_desacralise() {
        let r = plan_natures(
            "Metadata/Items/Rings/FourRing3",
            82,
            &[
                ("FireResist1", Nature::Desacralise),
                ("IncreasedLife1", Nature::Indifferente),
            ],
            &[
                ("preserved_collarbone", 1.0),
                ("gnawed_collarbone", 0.2),
                ("ancient_collarbone", 0.5),
            ],
        );
        let achats: Vec<&str> = r.plan.shopping.iter().map(|s| s.id.as_str()).collect();
        assert!(
            achats.iter().any(|a| a.contains("collarbone")),
            "{achats:?}"
        );
    }

    /// Gants : la vie voulue « posée par Essence » passe par une Essence (relevé poe.ninja réel du 08/11).
    #[test]
    fn plan_avec_mod_voulu_d_essence() {
        let chemin = format!(
            "{}/tests/donnees/forge/ninja-essences.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let doc = serde_json::from_str(&std::fs::read_to_string(chemin).unwrap()).unwrap();
        let releve = super::super::ninja::releve("L", 1, &[("Essences", doc)], None).unwrap();
        let mut table = TablePrix::indicative();
        table.appliquer_marche(releve);
        let id = bases()
            .unwrap()
            .into_iter()
            .find(|b| b.nom == "Suede Bracers")
            .unwrap()
            .id;
        let a = affixes(&id, 75).unwrap();
        let g = a
            .affixes
            .iter()
            .find(|g| !g.essence && g.libelle.contains("maximum Life"))
            .unwrap();
        assert!(g.natures.contains(&Nature::Essence), "{:?}", g.natures);
        let demande = DemandePlan {
            rune: None,
            base_id: id,
            ilvl: 75,
            voulus: vec![WantedAffix {
                group: g.group,
                family: g.family,
                max_tier: u8::MAX,
                nature: Nature::Essence,
            }],
            exclues: vec![],
            objet_depart: None,
            stock: None,
            finitions: Default::default(),
        };
        let (r, _) = planifier(&demande, &table, &AtomicBool::new(false)).unwrap();
        let achats: Vec<&str> = r.plan.shopping.iter().map(|s| s.id.as_str()).collect();
        assert!(achats.iter().any(|a| a.contains("essence")), "{achats:?}");
        let mc = r.plan.mc.as_ref().unwrap();
        assert!(
            (mc.mean_cost - r.plan.expected_cost).abs() < 0.05 * r.plan.expected_cost,
            "solveur {} / moteur {}",
            r.plan.expected_cost,
            mc.mean_cost
        );
    }

    /// Deux voulus fracturés : refusé (un seul mod fracturé par objet).
    #[test]
    fn deux_voulus_fractures_refuses() {
        let (_, pb) = pool("Metadata/Items/Rings/FourRing3", 82).unwrap();
        let w = |id: &str| {
            let a = pb.pool.affixes.iter().find(|a| a.id == id).unwrap();
            WantedAffix {
                group: a.group,
                family: a.family_id,
                max_tier: u8::MAX,
                nature: Nature::Fracture,
            }
        };
        assert!(Goal::new(&pb.pool, &[w("IncreasedLife1"), w("FireResist1")]).is_err());
    }

    /// Natures proposées : un mod normal d'anneau peut être fracturé ou désacralisé ; un mod de liche ou
    /// « Conquerors » n'a pas de choix.
    #[test]
    fn natures_proposees() {
        let a = affixes("Metadata/Items/Rings/FourRing3", 82).unwrap();
        let vie = a
            .affixes
            .iter()
            .find(|g| g.libelle.contains("maximum Life") && !g.desecre)
            .unwrap();
        assert!(vie.natures.contains(&Nature::Fracture), "{:?}", vie.natures);
        assert!(
            vie.natures.contains(&Nature::Desacralise),
            "{:?}",
            vie.natures
        );
        assert!(
            a.affixes
                .iter()
                .filter(|g| g.desecre || g.conquerant)
                .all(|g| g.natures.is_empty())
        );
    }

    /// Liquid Emotion sur joyau : Diluted Liquid Ire pose « increased Armour » sur un Ruby, « Energy
    /// Shield » sur un Sapphire, rien sur un Diamond (aucun mod unique pour lui) ; Ancient seulement sur
    /// un Time-Lost.
    #[test]
    fn liquid_emotions_sur_joyau() {
        let d = donnees().unwrap();
        let mut table = TablePrix::indicative();
        table
            .saisir(&BTreeMap::from([
                ("diluted-liquid-ire".to_string(), 2.0),
                ("ancient-diluted-liquid-ire".to_string(), 2.0),
            ]))
            .unwrap();
        let cible = |base: &str, emotion: &str| -> Option<String> {
            let (_, pb) = pool(base, 80).unwrap();
            let a = &pb.pool.affixes[0];
            let w = WantedAffix {
                group: a.group,
                family: a.family_id,
                max_tier: u8::MAX,
                nature: Nature::Indifferente,
            };
            let goal = Goal::new(&pb.pool, &[w]).unwrap();
            actions_essences(&d.essences, "Jewel", &pb.pool, &goal, &table, &[])
                .into_iter()
                .find(|a| a.id == emotion)
                .and_then(|a| match a.kind {
                    ActionKind::Currency(c) => {
                        c.target.map(|i| pb.pool.affixes[i as usize].id.clone())
                    }
                    ActionKind::Abandon => None,
                })
        };
        assert_eq!(
            cible("Metadata/Items/Jewels/JewelStr", "diluted-liquid-ire").as_deref(),
            Some("JewelArmour")
        );
        assert_eq!(
            cible("Metadata/Items/Jewels/JewelInt", "diluted-liquid-ire").as_deref(),
            Some("JewelEnergyShield")
        );
        assert_eq!(
            cible("Metadata/Items/Jewels/JewelDiamond", "diluted-liquid-ire"),
            None
        );
        assert_eq!(
            cible(
                "Metadata/Items/Jewels/JewelStr",
                "ancient-diluted-liquid-ire"
            ),
            None
        );
        assert_eq!(
            cible(
                "Metadata/Items/Jewels/JewelRadiusStr",
                "ancient-diluted-liquid-ire"
            )
            .as_deref(),
            Some("JewelRadiusArmour")
        );
        // pas de nature « par Essence » ni de mod ajouté au pool d'un autre joyau
        let a = affixes("Metadata/Items/Jewels/JewelStr", 80).unwrap();
        assert!(
            !a.affixes
                .iter()
                .any(|g| g.libelle.contains("Energy Shield") && g.essence)
        );
    }

    /// Rune d'Expedition : Medved's Tending proposée sur une armure de corps, ses mods « Soul »
    /// ajoutés au pool (famille Influence), refusée sur une autre classe ; son prix s'ajoute à la base.
    #[test]
    fn rune_d_influence() {
        const CORPS: &str = "Metadata/Items/Armours/BodyArmours/FourBodyDex1";
        let sans = affixes(CORPS, 82).unwrap();
        let ids: Vec<&str> = sans.runes.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["medveds_tending"]);
        assert!(sans.affixes.iter().all(|g| g.origine != Origine::Influence));
        let avec = affixes_rune(CORPS, 82, Some("medveds_tending")).unwrap();
        let soul: Vec<_> = avec
            .affixes
            .iter()
            .filter(|g| g.origine == Origine::Influence)
            .collect();
        assert!(soul.len() >= 5, "{}", soul.len());
        assert!(
            soul.iter()
                .all(|g| g.influence.as_deref() == Some("Soul") && g.part > 0.0)
        );
        assert!(avec.affixes.len() > sans.affixes.len());
        assert!(affixes_rune(CORPS, 82, Some("kolrs_hunt")).is_err());
        // ilvl 60 : les mods Soul (niveau 65) ne sortent pas encore
        let bas = affixes_rune(CORPS, 60, Some("medveds_tending")).unwrap();
        assert!(bas.affixes.iter().all(|g| g.origine != Origine::Influence));

        // plan : un mod Soul voulu, la rune payée avec chaque base
        let (_, pb) = pool_rune(CORPS, 82, Some("medveds_tending")).unwrap();
        let a = pb
            .pool
            .affixes
            .iter()
            .find(|a| a.id == "SoulInfluenceIncreasedLifePercent")
            .unwrap();
        let demande = |rune: Option<&str>| DemandePlan {
            base_id: CORPS.into(),
            ilvl: 82,
            voulus: vec![WantedAffix {
                group: a.group,
                family: a.family_id,
                max_tier: a.tier,
                nature: Nature::Indifferente,
            }],
            exclues: vec![],
            objet_depart: None,
            rune: rune.map(str::to_string),
            stock: None,
            finitions: Default::default(),
        };
        let mut table = TablePrix::indicative();
        let annuler = AtomicBool::new(false);
        // sans prix pour la rune : refus clair
        assert!(matches!(
            planifier(&demande(Some("medveds_tending")), &table, &annuler),
            Err(ErreurAtelier::Prix(_))
        ));
        table
            .saisir(&BTreeMap::from([("medveds_tending".to_string(), 50.0)]))
            .unwrap();
        let (r, _) = planifier(&demande(Some("medveds_tending")), &table, &annuler).unwrap();
        let base_ligne = r.plan.shopping.iter().find(|l| l.id == "__base").unwrap();
        assert!(base_ligne.unit_cost >= 50.0, "{}", base_ligne.unit_cost);
    }

    /// Famille écrite sur chaque ligne de l'anneau : base, Essence, liche, Breach, « Conquerors ».
    #[test]
    fn familles_des_mods() {
        let a = affixes("Metadata/Items/Rings/FourRing3", 82).unwrap();
        let de = |o: Origine| a.affixes.iter().filter(move |g| g.origine == o).count();
        for o in [
            Origine::Base,
            Origine::Desecre,
            Origine::Breach,
            Origine::Conquerant,
        ] {
            assert!(de(o) > 0, "{o:?}");
        }
        let infusion = a
            .affixes
            .iter()
            .find(|g| g.paliers.iter().any(|p| p.texte.contains("Infusion")) && g.desecre)
            .map(|g| g.origine);
        assert_eq!(infusion, Some(Origine::Breach));
        assert!(
            a.affixes
                .iter()
                .filter(|g| g.essence && !g.desecre && !g.conquerant)
                .all(|g| g.origine == Origine::Essence)
        );
    }

    /// Anneau : l'infusion élémentaire de Breach ne sort que d'un Altered Collarbone.
    #[test]
    fn plan_avec_altered_collarbone() {
        let r = plan_ids(
            "Metadata/Items/Rings/FourRing3",
            82,
            &["GenesisTreeRingMaximumElementalInfusion"],
            &[("altered_collarbone", 1.0)],
        );
        let achats: Vec<&str> = r.plan.shopping.iter().map(|s| s.id.as_str()).collect();
        assert!(achats.contains(&"altered_collarbone"), "{achats:?}");
    }

    /// Anneau : la résistance au chaos est rare ; une résistance élémentaire puis un Void Flux revient
    /// moins cher. Le prix du Flux est compté une fois, et la vérification sur le moteur exact suit.
    #[test]
    fn plan_avec_void_flux() {
        let direct = plan_ids(
            "Metadata/Items/Rings/FourRing3",
            82,
            &["ChaosResist1", "IncreasedLife1"],
            &[],
        );
        assert!(direct.plan.flux.is_none());
        let r = plan_ids(
            "Metadata/Items/Rings/FourRing3",
            82,
            &["ChaosResist1", "IncreasedLife1"],
            &[("void_flux", 1.0)],
        );
        let flux = r.plan.flux.as_ref().expect("plan avec Void Flux");
        assert_eq!(flux.id, "void_flux");
        eprintln!(
            "direct {:.2}, {} {:.2}",
            direct.plan.expected_cost, flux.text, r.plan.expected_cost
        );
        assert!(r.plan.expected_cost < direct.plan.expected_cost);
        let ligne = r
            .plan
            .shopping
            .iter()
            .find(|l| l.id == "void_flux")
            .unwrap();
        assert_eq!(ligne.expected_count, 1.0);
        // l'objectif du solveur porte la résistance de départ
        assert!(
            !r.plan.goal[0].label.contains("Chaos"),
            "{}",
            r.plan.goal[0].label
        );
    }

    /// Amulette : un mod « Conquerors » ne sort que d'un Bloodvial (Bloodmark puis Reforge), ici avec la vie.
    #[test]
    fn plan_avec_bloodvial() {
        let r = plan_ids(
            "Metadata/Items/Amulets/FourAmuletB1a",
            82,
            &["ConquerorsAmuletWarcrySkillLevels1", "IncreasedLife1"],
            &[("bloodvial_rithva", 5.0), ("bloodvial_sevira", 50.0)],
        );
        let achats: Vec<&str> = r.plan.shopping.iter().map(|s| s.id.as_str()).collect();
        assert!(achats.contains(&"bloodvial_rithva:suffixe"), "{achats:?}");
        assert!(
            !achats.iter().any(|a| a.starts_with("bloodvial_sevira")),
            "{achats:?}"
        );
    }

    /// Les matières de marquage dépendent de la classe et du niveau d'objet.
    #[test]
    fn matieres_de_marquage_par_classe() {
        use crate::forge::catalogue::marques_pour;
        let ids = |classe: &str, ilvl: u32| -> Vec<&str> {
            marques_pour(classe, ilvl).map(|m| m.id).collect()
        };
        assert_eq!(
            ids("Bow", 60),
            ["crimson_iron", "sanguine_iron", "sovereign_iron"]
        );
        assert_eq!(
            ids("Bow", 82),
            ["sanguine_iron", "sovereign_iron", "bloodvial_komaki"]
        );
        assert_eq!(ids("Quiver", 82), ["sanguine_iron", "sovereign_iron"]);
        assert_eq!(
            ids("Belt", 82),
            ["incurable_hide", "undying_hide", "bloodvial_sevira"]
        );
        assert_eq!(
            ids("Amulet", 82),
            [
                "auric_gold",
                "eternal_gold",
                "bloodvial_rithva",
                "bloodvial_sevira"
            ]
        );
        assert_eq!(
            ids("Body Armour", 82),
            ["incurable_hide", "undying_hide", "bloodvial_eldra"]
        );
        assert_eq!(ids("Jewel", 82), ["raw_bloodstone"]);
        assert!(ids("LifeFlask", 82).is_empty());
        // Sanguar : objet de niveau 35 au plus
        assert_eq!(
            ids("Bow", 35),
            [
                "crimson_iron",
                "sanguine_iron",
                "sovereign_iron",
                "sanguar_resin"
            ]
        );
        assert_eq!(ids("Quiver", 30).last(), Some(&"sanguar_resin"));
        assert_eq!(ids("Belt", 35).last(), Some(&"sanguar_thread"));
        assert_eq!(ids("Ring", 35).last(), Some(&"sanguar_oil"));
        assert!(!ids("Bow", 36).contains(&"sanguar_resin"));
    }

    /// Charme (Magique seulement) : un préfixe et un suffixe, par Transmutation, Augmentation, Annulment
    /// et bases neuves, jamais une monnaie de Rare.
    #[test]
    fn plan_charme_magique_seulement() {
        let base = bases()
            .unwrap()
            .into_iter()
            .find(|b| b.nom == "Ruby Charm")
            .unwrap();
        let (_, pb) = pool(&base.id, 82).unwrap();
        let premier = |slot: Slot| {
            pb.pool
                .affixes
                .iter()
                .filter(|a| a.slot == slot && a.weight > 0)
                .min_by_key(|a| (a.req_ilvl, a.id.clone()))
                .unwrap()
                .id
                .clone()
        };
        let (p, s) = (premier(Slot::Prefix), premier(Slot::Suffix));
        let r = plan_ids(&base.id, 82, &[&p, &s], &[]);
        for l in &r.plan.shopping {
            assert!(
                l.id == "__base"
                    || l.id.split('+').all(|m| ["transmute", "augment", "annul"]
                        .iter()
                        .any(|x| m.starts_with(x))),
                "{}",
                l.id
            );
        }
        assert!(r.poids_approximatifs);
    }

    /// Joyau : le mod abyssal (Désécration, Preserved Cranium) et un suffixe normal, plafond 2/2.
    #[test]
    fn plan_joyau_avec_mod_abyssal() {
        let base = bases()
            .unwrap()
            .into_iter()
            .find(|b| b.nom == "Emerald")
            .unwrap();
        assert_eq!(base.max_par_cote, 2);
        let r = plan_ids(
            &base.id,
            82,
            &["AbyssModJewelPrefixColdDamageAndPen", "JewelAilmentChance"],
            &[("preserved_cranium", 1.0)],
        );
        let achats: Vec<&str> = r.plan.shopping.iter().map(|s| s.id.as_str()).collect();
        assert!(
            achats.iter().any(|a| a.starts_with("preserved_cranium")),
            "{achats:?}"
        );
    }

    /// Anneau : deux mods de liche ne tiennent ensemble que par l'Omen of Putrefaction (un seul mod
    /// désécré sinon).
    #[test]
    fn plan_avec_putrefaction() {
        let r = plan_ids(
            "Metadata/Items/Rings/FourRing3",
            82,
            &[
                "AbyssModRingAmanamuSuffixLifeLeechAmount",
                "AbyssModArmourJewelleryUlamanSuffixLightningChaosResistance",
            ],
            &[("omen_putrefaction", 2.0), ("preserved_collarbone", 1.0)],
        );
        let achats: Vec<&str> = r.plan.shopping.iter().map(|s| s.id.as_str()).collect();
        assert!(
            achats.iter().any(|a| a.ends_with("+omen_putrefaction")),
            "{achats:?}"
        );
    }

    /// Amulette : le % de Force n'existe que par la Perfect Essence of the Infinite, qui pose % de Force,
    /// de Dextérité ou d'Intelligence à chances égales (Craft of Exile) : environ trois Essences par succès.
    #[test]
    fn plan_avec_une_essence_a_plusieurs_mods() {
        let r = plan_par(
            "Amulet",
            80,
            "increased Strength",
            "perfect-essence-of-the-infinite",
            30.0,
        );
        let n: f64 = r
            .plan
            .shopping
            .iter()
            .filter(|s| s.id == "perfect-essence-of-the-infinite")
            .map(|s| s.expected_count)
            .sum();
        assert!((2.5..4.0).contains(&n), "{n} Essences");
    }

    /// Anneau : le Runic Ward maximum n'existe que par le Runic Alloy (objet Rare : un mod retiré, puis
    /// le mod posé).
    #[test]
    fn plan_avec_un_alloy() {
        plan_par("Ring", 80, "Runic Ward", "runic-alloy", 20.0);
    }

    /// Mêmes tirages que l'émulateur de Craft of Exile (`poe2_essence`, 3 000 essais par cas le 08/11/2026,
    /// relevés dans la PR) : mod posé à chances égales parmi les mods libres, mod retiré du côté du mod
    /// posé quand ce côté est plein, sinon au hasard.
    #[test]
    fn memes_tirages_que_craft_of_exile() {
        use crate::forge::moteur::{ItemState, Mod, Outcome};
        use rand::SeedableRng;
        let d = donnees().unwrap();
        let essai = |base: &str, rarete, mods: &[&str], essence: &str| {
            let b = bases()
                .unwrap()
                .into_iter()
                .find(|b| b.nom == base)
                .unwrap();
            let (_, pb) = pool(&b.id, 80).unwrap();
            let p = &pb.pool;
            let idx = |id: &str| {
                p.affixes
                    .iter()
                    .position(|a| a.id == id)
                    .unwrap_or_else(|| panic!("{id} absent")) as u16
            };
            let e = d.essences.iter().find(|e| e.nom == essence).unwrap();
            let cibles: Vec<u16> = e.cibles[&b.classe].iter().map(|c| idx(c)).collect();
            let c = Currency {
                id: e.id.clone(),
                label: e.nom.clone(),
                kind: CurrencyKind::Essence,
                min_mod_level: 0,
                add_slot: None,
                remove_slot: None,
                target: Some(cibles[0]),
                alt_target: None,
                more_targets: cibles[1..].to_vec(),
                require_tag: None,
                remove_desecrated_only: false,
                remove_lowest_level: false,
                reveal_twice: false,
                requires_rare: e.sur_rare(),
                double: false,
                breach: false,
                putrefaction: false,
                bloodmark: false,
                amelioration: false,
                unit_cost: 1.0,
            };
            let mut rng = rand::rngs::SmallRng::seed_from_u64(8);
            let (mut poses, mut retires) = (BTreeMap::new(), BTreeMap::new());
            for _ in 0..3000 {
                let mut it = ItemState::new(rarete, 80);
                for m in mods {
                    it.push(Mod {
                        idx: idx(m),
                        fractured: false,
                        crafted: false,
                        desecrated: false,
                    });
                }
                assert_eq!(p.apply(&mut it, &c, &mut rng), Outcome::Applied);
                let ids: Vec<&str> = it
                    .mods()
                    .iter()
                    .map(|m| p.affixes[m.idx as usize].id.as_str())
                    .collect();
                let pose = it.mods().iter().find(|m| m.crafted).unwrap().idx;
                *poses
                    .entry(p.affixes[pose as usize].id.clone())
                    .or_insert(0u32) += 1;
                let parti = mods
                    .iter()
                    .find(|m| !ids.contains(m))
                    .copied()
                    .unwrap_or("-");
                *retires.entry(parti.to_string()).or_insert(0u32) += 1;
            }
            (poses, retires)
        };
        // part de chaque issue : 1/k à ±5 points
        let egal = |m: &BTreeMap<String, u32>, ids: &[&str]| {
            assert_eq!(m.len(), ids.len(), "{m:?}");
            for id in ids {
                let f = f64::from(m[*id]) / 3000.0;
                assert!((f - 1.0 / ids.len() as f64).abs() < 0.05, "{id} {f} {m:?}");
            }
        };
        let (poses, retires) = essai(
            "Shortsword",
            Rarity::Magic,
            &["LocalAddedPhysicalDamage1"],
            "Essence of the Infinite",
        );
        egal(&poses, &["Strength4", "Dexterity4", "Intelligence4"]);
        egal(&retires, &["-"]);
        let (poses, _) = essai(
            "Shortsword",
            Rarity::Magic,
            &["Strength1"],
            "Essence of the Infinite",
        );
        egal(&poses, &["Dexterity4", "Intelligence4"]);
        let pleins = [
            "IncreasedLife1",
            "FireResist1",
            "ColdResist1",
            "LightningResist1",
        ];
        let (poses, retires) = essai(
            "Gold Amulet",
            Rarity::Rare,
            &pleins,
            "Perfect Essence of the Infinite",
        );
        egal(
            &poses,
            &[
                "EssencePercentStrength1",
                "EssencePercentDexterity1",
                "EssencePercentIntelligence1",
            ],
        );
        egal(
            &retires,
            &["FireResist1", "ColdResist1", "LightningResist1"],
        );
        let (_, retires) = essai(
            "Gold Amulet",
            Rarity::Rare,
            &["IncreasedLife1", "FireResist1"],
            "Perfect Essence of the Infinite",
        );
        egal(&retires, &["IncreasedLife1", "FireResist1"]);
        let (poses, retires) = essai(
            "Iron Ring",
            Rarity::Rare,
            &[
                "IncreasedLife1",
                "IncreasedMana1",
                "AddedFireDamage1",
                "FireResist1",
            ],
            "Runic Alloy",
        );
        egal(&poses, &["AlloyMaximumRunicWard1"]);
        egal(
            &retires,
            &["IncreasedLife1", "IncreasedMana1", "AddedFireDamage1"],
        );
        let (_, retires) = essai(
            "Iron Ring",
            Rarity::Rare,
            &["IncreasedLife1", "FireResist1"],
            "Runic Alloy",
        );
        egal(&retires, &["IncreasedLife1", "FireResist1"]);
    }

    /// Alloys hybrides (mod à plusieurs groupes d'exclusion), mêmes issues que l'émulateur de Craft of
    /// Exile (`poe2_essence` puis Exalt, 3 000 essais par cas le 09/11/2026, relevés dans la PR) : refusé dès
    /// qu'un mod de l'objet partage un de ses groupes, sinon posé (un mod retiré au hasard) ; une fois posé,
    /// aucun mod de ses groupes n'est plus tiré.
    #[test]
    fn alloys_hybrides_comme_craft_of_exile() {
        use crate::forge::moteur::{DrawFilter, ItemState, Mod, Outcome};
        use rand::SeedableRng;
        let d = donnees().unwrap();
        let pool_de = |base: &str| {
            let b = bases()
                .unwrap()
                .into_iter()
                .find(|b| b.nom == base)
                .unwrap();
            let (_, pb) = pool(&b.id, 80).unwrap();
            (b.classe, pb.pool)
        };
        let idx = |p: &crate::forge::moteur::AffixPool, id: &str| {
            p.affixes
                .iter()
                .position(|a| a.id == id)
                .unwrap_or_else(|| panic!("{id} absent")) as u16
        };
        let objet = |p: &crate::forge::moteur::AffixPool, mods: &[&str], crafted: &[&str]| {
            let mut it = ItemState::new(Rarity::Rare, 80);
            for (m, c) in mods
                .iter()
                .map(|m| (m, false))
                .chain(crafted.iter().map(|m| (m, true)))
            {
                it.push(Mod {
                    idx: idx(p, m),
                    fractured: false,
                    crafted: c,
                    desecrated: false,
                });
            }
            it
        };
        // (refus, retraits) sur 3 000 essais
        let essai = |base: &str, mods: &[&str], alloy: &str| {
            let (classe, p) = pool_de(base);
            let e = d.essences.iter().find(|e| e.nom == alloy).unwrap();
            let cible = idx(&p, &e.cibles[&classe][0]);
            assert!(!p.affixes[cible as usize].extra_groups.is_empty());
            let c = Currency {
                id: e.id.clone(),
                label: e.nom.clone(),
                kind: CurrencyKind::Essence,
                min_mod_level: 0,
                add_slot: None,
                remove_slot: None,
                target: Some(cible),
                alt_target: None,
                more_targets: vec![],
                require_tag: None,
                remove_desecrated_only: false,
                remove_lowest_level: false,
                reveal_twice: false,
                requires_rare: e.sur_rare(),
                double: false,
                breach: false,
                putrefaction: false,
                bloodmark: false,
                amelioration: false,
                unit_cost: 1.0,
            };
            let mut rng = rand::rngs::SmallRng::seed_from_u64(9);
            let (mut refus, mut retires) = (0u32, BTreeMap::new());
            for _ in 0..3000 {
                let mut it = objet(&p, mods, &[]);
                if p.apply(&mut it, &c, &mut rng) == Outcome::NotApplicable {
                    refus += 1;
                    continue;
                }
                assert!(it.mods().iter().any(|m| m.crafted && m.idx == cible));
                let ids: Vec<&str> = it
                    .mods()
                    .iter()
                    .map(|m| p.affixes[m.idx as usize].id.as_str())
                    .collect();
                let parti = mods.iter().find(|m| !ids.contains(m)).unwrap();
                *retires.entry(parti.to_string()).or_insert(0u32) += 1;
            }
            (refus, retires)
        };
        let egal = |m: &BTreeMap<String, u32>, ids: &[&str]| {
            assert_eq!(m.len(), ids.len(), "{m:?}");
            for id in ids {
                let f = f64::from(m[*id]) / 3000.0;
                assert!((f - 1.0 / ids.len() as f64).abs() < 0.05, "{id} {f} {m:?}");
            }
        };
        // Transcendent Alloy (Force, Dextérité et Intelligence) : refusé sur un arc à Dextérité
        let t = "Transcendent Alloy";
        let (refus, _) = essai("Crude Bow", &["Dexterity1", "LocalCriticalMultiplier1"], t);
        assert_eq!(refus, 3000);
        let suffixes = [
            "LocalIncreasedAttackSpeed1",
            "LocalCriticalMultiplier1",
            "LifeGainedFromEnemyDeath1",
        ];
        let (refus, retires) = essai("Crude Bow", &suffixes, t);
        assert_eq!(refus, 0);
        egal(&retires, &suffixes);
        // Swift Alloy : vitesse d'attaque sur anneau (refusé avec la vitesse d'incantation), vitesse
        // d'incantation sur gants (refusé avec la vitesse d'attaque)
        let s = "Swift Alloy";
        let (refus, _) = essai("Iron Ring", &["IncreasedLife1", "CastSpeedJewellery1"], s);
        assert_eq!(refus, 3000);
        let (refus, retires) = essai("Iron Ring", &["IncreasedLife1", "FireResist1"], s);
        assert_eq!(refus, 0);
        egal(&retires, &["IncreasedLife1", "FireResist1"]);
        let (refus, _) = essai(
            "Suede Bracers",
            &["IncreasedLife1", "IncreasedAttackSpeed1"],
            s,
        );
        assert_eq!(refus, 3000);
        let (refus, retires) = essai("Suede Bracers", &["IncreasedLife1", "FireResist1"], s);
        assert_eq!(refus, 0);
        egal(&retires, &["IncreasedLife1", "FireResist1"]);

        // Exalt sur un arc qui porte le mod du Transcendent Alloy : jamais de Dextérité (8 % des tirages
        // sinon) ; parts des autres familles comme chez Craft of Exile (à 2 points près)
        let (_, p) = pool_de("Crude Bow");
        let it = objet(
            &p,
            &[],
            &["AlloyAttributeIncreasedLocalPhysicalDamageHybrid1"],
        );
        let mut part: BTreeMap<String, f64> = BTreeMap::new();
        for (i, q) in p.distribution(&it, &DrawFilter::default()) {
            // famille au sens de Craft of Exile : identifiant du mod sans son numéro de palier
            let id = p.affixes[i as usize]
                .id
                .trim_end_matches(|c: char| c.is_ascii_digit());
            *part.entry(id.to_string()).or_default() += q;
        }
        assert!(!part.keys().any(|f| f.contains("Dexterity")), "{part:?}");
        for (famille, n) in [
            ("LocalAddedLightningDamage", 292.0),
            ("LocalAddedPhysicalDamage", 211.0),
            ("ManaGainedFromEnemyDeath", 218.0),
            ("LocalIncreasedAttackSpeed", 131.0),
            ("LocalIncreasedPhysicalDamagePercent", 130.0),
        ] {
            let q = part.get(famille).copied().unwrap_or(0.0);
            assert!((q - n / 3000.0).abs() < 0.02, "{famille} {q} {part:?}");
        }
    }

    /// Alloys hybrides dans un plan : le mod voulu n'existe que par l'Alloy.
    #[test]
    fn plan_avec_les_alloys_hybrides() {
        plan_par("Ring", 80, "increased Attack Speed", "swift-alloy", 20.0);
        plan_par("Gloves", 80, "increased Cast Speed", "swift-alloy", 20.0);
        plan_par("Bow", 80, "to all Attributes", "transcendent-alloy", 20.0);
    }

    /// Alloy hybride avec d'autres mods voulus : les mods tirés de ses autres groupes (Dextérité sur un
    /// arc, vitesse d'attaque sur des gants) le bloquent ; le moteur exact confirme le coût du solveur.
    #[test]
    fn plan_alloy_hybride_et_autres_mods() {
        let cas = |base: &str, textes: &[&str], alloy: &str| {
            let id = bases()
                .unwrap()
                .into_iter()
                .find(|b| b.nom == base)
                .unwrap()
                .id;
            let a = affixes(&id, 80).unwrap();
            let voulus = textes
                .iter()
                .map(|t| {
                    let g = a
                        .affixes
                        .iter()
                        .find(|g| g.libelle.contains(t))
                        .unwrap_or_else(|| panic!("{t} absent"));
                    WantedAffix {
                        group: g.group,
                        family: g.family,
                        max_tier: 4,
                        nature: Default::default(),
                    }
                })
                .collect();
            let demande = DemandePlan {
                rune: None,
                base_id: id,
                ilvl: 80,
                voulus,
                exclues: vec![],
                objet_depart: None,
                stock: None,
                finitions: Default::default(),
            };
            let mut table = TablePrix::indicative();
            table.saisir(&[(alloy.to_string(), 20.0)].into()).unwrap();
            let (r, _) = planifier(&demande, &table, &AtomicBool::new(false)).unwrap();
            let achats: Vec<&str> = r.plan.shopping.iter().map(|s| s.id.as_str()).collect();
            assert!(achats.contains(&alloy), "{achats:?}");
            let mc = r.plan.mc.as_ref().unwrap();
            assert!(
                (mc.mean_cost - r.plan.expected_cost).abs() < 0.05 * r.plan.expected_cost,
                "{base} : solveur {} / moteur {}",
                r.plan.expected_cost,
                mc.mean_cost
            );
        };
        cas(
            "Crude Bow",
            &["to all Attributes", "increased Physical Damage"],
            "transcendent-alloy",
        );
        cas(
            "Suede Bracers",
            &["increased Cast Speed", "maximum Life"],
            "swift-alloy",
        );

        // le mod du Transcendent Alloy et la Dextérité s'excluent : objectif refusé
        let id = bases()
            .unwrap()
            .into_iter()
            .find(|b| b.nom == "Crude Bow")
            .unwrap()
            .id;
        let a = affixes(&id, 80).unwrap();
        let voulu = |t: &str| {
            let g = a.affixes.iter().find(|g| g.libelle.contains(t)).unwrap();
            WantedAffix {
                group: g.group,
                family: g.family,
                max_tier: u8::MAX,
                nature: Default::default(),
            }
        };
        let demande = DemandePlan {
            rune: None,
            base_id: id,
            ilvl: 80,
            voulus: vec![voulu("to all Attributes"), voulu("to Dexterity")],
            exclues: vec![],
            objet_depart: None,
            stock: None,
            finitions: Default::default(),
        };
        match planifier(&demande, &TablePrix::indicative(), &AtomicBool::new(false)) {
            Err(ErreurAtelier::Objectif(m)) => {
                assert!(
                    m.contains("to all Attributes") && m.contains("to Dexterity"),
                    "{m}"
                )
            }
            r => panic!("objectif accepté : {:?}", r.map(|_| ())),
        }
        // le panneau le sait d'avance : le mod hybride porte les groupes de la Force, de la Dextérité
        // et de l'Intelligence, dont il grise les mods
        let groupes = |t: &str| {
            a.affixes
                .iter()
                .find(|g| g.libelle.contains(t))
                .unwrap()
                .groupes
                .clone()
        };
        let hybride = groupes("to all Attributes");
        assert!(hybride.len() >= 3, "{hybride:?}");
        for t in ["to Strength", "to Dexterity", "to Intelligence"] {
            assert!(groupes(t).iter().any(|g| hybride.contains(g)), "{t}");
        }
        assert!(
            !groupes("increased Physical Damage")
                .iter()
                .any(|g| hybride.contains(g))
        );
    }

    #[test]
    fn affixes_d_une_base() {
        let id = &bases()
            .unwrap()
            .into_iter()
            .find(|b| b.nom == "Suede Bracers")
            .unwrap()
            .id;
        let a = affixes(id, 45).unwrap();
        // 1.0 : de nouveaux mods n'ont pas encore de poids (relevé poe2db d'avant la 1.0) ; ils sont
        // listés à part et n'entrent pas dans les probabilités.
        assert!(!a.affixes.is_empty());
        for slot in [Slot::Prefix, Slot::Suffix] {
            let s: f64 = a
                .affixes
                .iter()
                .filter(|g| g.slot == slot)
                .map(|g| g.part)
                .sum();
            assert!((s - 1.0).abs() < 1e-9, "{slot:?} {s}");
        }
        let vie = a
            .affixes
            .iter()
            .find(|g| g.libelle.contains("maximum Life"))
            .unwrap();
        assert_eq!(
            vie.paliers[0].tier,
            vie.paliers.iter().map(|p| p.tier).min().unwrap()
        );
        assert!(matches!(affixes(id, 0), Err(ErreurAtelier::Niveau(0))));
        assert!(matches!(
            affixes("inconnue", 45),
            Err(ErreurAtelier::BaseInconnue(_))
        ));
    }

    #[test]
    fn plan_vie_et_feu() {
        let id = bases()
            .unwrap()
            .into_iter()
            .find(|b| b.nom == "Suede Bracers")
            .unwrap()
            .id;
        let a = affixes(&id, 45).unwrap();
        let voulu = |texte: &str| {
            let g = a
                .affixes
                .iter()
                .find(|g| g.libelle.contains(texte))
                .unwrap();
            WantedAffix {
                group: g.group,
                family: g.family,
                max_tier: u8::MAX,
                nature: Default::default(),
            }
        };
        let demande = DemandePlan {
            rune: None,
            base_id: id,
            ilvl: 45,
            voulus: vec![voulu("maximum Life"), voulu("Fire Resistance")],
            exclues: vec![],
            objet_depart: None,
            stock: None,
            finitions: Default::default(),
        };
        let (r, actif) =
            planifier(&demande, &TablePrix::indicative(), &AtomicBool::new(false)).unwrap();
        assert_eq!(actif.base_nom, "Suede Bracers");
        // 1.0 : coût marqué approximatif tant que les nouveaux mods n'ont pas de poids.
        assert_eq!(r.complet, r.sans_poids == 0);
        assert!(r.plan.expected_cost.is_finite() && r.plan.expected_cost > 0.0);
        let mc = r.plan.mc.as_ref().unwrap();
        assert!(mc.p90_cost >= mc.median_cost);
        let ids: Vec<&str> = r.prix.iter().map(|p| p.id.as_str()).collect();
        assert!(ids.contains(&BASE_NEUVE), "{ids:?}");
        assert!(r.prix.len() < 26, "seuls les prix des achats : {ids:?}");
        assert!(r.prix.iter().all(|p| p.source == SourcePrix::Indicatif));
        assert!(r.plan.prices_source.contains("indicatifs"));
    }

    /// Vérification d'un craft long : la limite de pas suit le plan (aucun essai coupé), le nombre
    /// d'essais baisse pour garder le calcul borné.
    #[test]
    fn verification_a_la_taille_du_plan() {
        let ligne = |n: f64| crate::forge::solveur::ShoppingLine {
            id: "chaos".into(),
            label: String::new(),
            expected_count: n,
            unit_cost: 1.0,
            expected_cost: n,
        };
        assert_eq!(
            taille_verification(&[ligne(40.0)]),
            (ESSAIS_VERIFICATION, 10_000)
        );
        let (essais, pas) = taille_verification(&[ligne(6_000.0), ligne(800.0)]);
        assert_eq!(pas, 102_000);
        assert!((1_000..ESSAIS_VERIFICATION).contains(&essais), "{essais}");
    }

    /// Joyau à trois mods voulus (environ 7 000 monnaies) : avant, la vérification coupait 40 % des
    /// essais à 10 000 pas et affichait la moitié du coût du solveur. Long en debug.
    #[test]
    #[ignore]
    fn joyau_a_trois_mods_verifie_sans_essai_coupe() {
        let base = bases()
            .unwrap()
            .into_iter()
            .find(|b| b.nom == "Emerald")
            .unwrap();
        let r = plan_ids(
            &base.id,
            82,
            &[
                "JewelLightningDamage",
                "JewelAccuracy",
                "JewelAilmentChance",
            ],
            &[("preserved_cranium", 1.0)],
        );
        assert_eq!(r.plan.mc.unwrap().censored, 0);
    }
}

/// Export des cas de Désécration pour le recoupement avec l'émulateur de Craft of Exile
/// (`tools/theorycraft/coe_emulateur_poe2.js`) : pour chaque cas, chance qu'un mod de la famille visée
/// soit parmi les options de la révélation, sur le moteur exact et dans le modèle du solveur.
///
///     CAS=cas.json cargo test -p poe2-core --release --lib exporter_cas_desecration -- --ignored
#[cfg(test)]
mod recoupement {
    use super::*;
    use crate::forge::catalogue::{OS, avec_omens, desecration, omen_par_id};
    use crate::forge::moteur::{AffixIdx, Mod, Outcome};
    use crate::forge::solveur::{ActionKind, Model};
    use rand::SeedableRng;

    struct Cas {
        nom: &'static str,
        base: &'static str,
        ilvl: u32,
        depart: &'static [&'static str],
        os: &'static str,
        omens: &'static [&'static str],
        vise: &'static str,
    }

    const CAS: [Cas; 9] = [
        Cas {
            nom: "Anneau, Preserved Collarbone, Dextral Necromancy, résistance feu",
            base: "Metadata/Items/Rings/FourRing3",
            ilvl: 82,
            depart: &[],
            os: "preserved_collarbone",
            omens: &["omen_dextral_necromancy"],
            vise: "FireResist1",
        },
        Cas {
            nom: "Anneau, Preserved Collarbone, Dextral Necromancy + Liege, vol de vie (Amanamu)",
            base: "Metadata/Items/Rings/FourRing3",
            ilvl: 82,
            depart: &[],
            os: "preserved_collarbone",
            omens: &["omen_dextral_necromancy", "omen_liege"],
            vise: "AbyssModRingAmanamuSuffixLifeLeechAmount",
        },
        Cas {
            nom: "Anneau, Preserved Collarbone, sans Omen, vol de vie (Amanamu)",
            base: "Metadata/Items/Rings/FourRing3",
            ilvl: 82,
            depart: &[],
            os: "preserved_collarbone",
            omens: &[],
            vise: "AbyssModRingAmanamuSuffixLifeLeechAmount",
        },
        Cas {
            nom: "Robe, 3 préfixes, Ancient Rib, résistance feu",
            base: "Metadata/Items/Armours/BodyArmours/FourBodyInt8Endgame",
            ilvl: 82,
            depart: &[
                "IncreasedLife8",
                "LocalIncreasedEnergyShield6",
                "LocalIncreasedEnergyShieldPercent6",
            ],
            os: "ancient_rib",
            omens: &[],
            vise: "FireResist1",
        },
        Cas {
            nom: "Robe, Preserved Rib, Abyssal Echoes, vie",
            base: "Metadata/Items/Armours/BodyArmours/FourBodyInt8Endgame",
            ilvl: 82,
            depart: &["FireResist5"],
            os: "preserved_rib",
            omens: &["omen_abyssal_echoes"],
            vise: "IncreasedLife1",
        },
        Cas {
            nom: "Anneau ilvl 60, Gnawed Collarbone, Dextral Necromancy, résistance froid (pas de mod de liche sous 65)",
            base: "Metadata/Items/Rings/FourRing3",
            ilvl: 60,
            depart: &["FireResist3"],
            os: "gnawed_collarbone",
            omens: &["omen_dextral_necromancy"],
            vise: "ColdResist1",
        },
        Cas {
            nom: "Anneau, Altered Collarbone, Dextral Necromancy, infusion élémentaire (Breach)",
            base: "Metadata/Items/Rings/FourRing3",
            ilvl: 82,
            depart: &[],
            os: "altered_collarbone",
            omens: &["omen_dextral_necromancy"],
            vise: "GenesisTreeRingMaximumElementalInfusion",
        },
        Cas {
            nom: "Ceinture, Altered Collarbone, résistance feu",
            base: "Metadata/Items/Belts/FourBelt9",
            ilvl: 82,
            depart: &["IncreasedLife5"],
            os: "altered_collarbone",
            omens: &[],
            vise: "FireResist1",
        },
        Cas {
            nom: "Anneau, Omen of Putrefaction, résistance feu",
            base: "Metadata/Items/Rings/FourRing3",
            ilvl: 82,
            depart: &["IncreasedLife5", "ColdResist4"],
            os: "preserved_collarbone",
            omens: &["omen_putrefaction"],
            vise: "FireResist1",
        },
    ];

    #[test]
    #[ignore]
    fn exporter_cas_desecration() {
        let sortie = std::env::var("CAS").unwrap_or_else(|_| "cas-desecration.json".into());
        let mut out = Vec::new();
        for c in &CAS {
            let (_, pb) = pool(c.base, c.ilvl).unwrap();
            let p = Arc::new(pb.pool);
            let idx = |id: &str| {
                p.affixes
                    .iter()
                    .position(|a| a.id == id)
                    .unwrap_or_else(|| panic!("{id} absent"))
            };
            let v = &p.affixes[idx(c.vise)];
            let pire = p
                .affixes
                .iter()
                .filter(|a| a.group == v.group && a.family_id == v.family_id)
                .map(|a| a.tier)
                .max()
                .unwrap();
            let famille: Vec<String> = p
                .affixes
                .iter()
                .filter(|a| {
                    a.group == v.group && a.family_id == v.family_id && a.req_ilvl as u32 <= c.ilvl
                })
                .map(|a| a.id.clone())
                .collect();
            let goal = Arc::new(
                Goal::new(
                    &p,
                    &[WantedAffix {
                        group: v.group,
                        family: v.family_id,
                        max_tier: pire,
                        nature: Default::default(),
                    }],
                )
                .unwrap(),
            );
            let os = OS.iter().find(|o| o.id == c.os).unwrap();
            let omens: Vec<_> = c.omens.iter().map(|o| omen_par_id(o).unwrap()).collect();
            let cur = Currency {
                unit_cost: 1.0,
                ..avec_omens(&desecration(os), &omens)
            };
            let mut it = ItemState::new(Rarity::Rare, c.ilvl as u8);
            for id in c.depart {
                it.push(Mod {
                    idx: idx(id) as u16,
                    fractured: false,
                    crafted: false,
                    desecrated: false,
                });
            }
            let mut rng = rand::rngs::SmallRng::seed_from_u64(3);
            const N: usize = 200_000;
            let mut ok = 0;
            for _ in 0..N {
                let mut t = it;
                if p.apply_pour(&mut t, &cur, &mut rng, Some(&goal)) == Outcome::Applied {
                    ok += goal.is_met(&t) as usize;
                }
            }
            let action = Action {
                id: cur.id.clone(),
                label: cur.label.clone(),
                cost: 1.0,
                kind: ActionKind::Currency(cur.clone()),
            };
            let model = Model::new(
                p.clone(),
                goal.clone(),
                c.ilvl as u8,
                vec![action],
                1.0,
                0.0,
            );
            let s = model.project(&it).unwrap();
            let mut tr = Vec::new();
            model.outcomes(s, 0, &mut tr);
            let modele: f64 = tr
                .iter()
                .filter(|t| model.is_goal(&t.to))
                .map(|t| t.p)
                .sum();
            let coe_omens: Vec<&str> = c
                .omens
                .iter()
                .map(|o| match *o {
                    "omen_sinistral_necromancy" => "OmenOnAbyssAddPrefixes",
                    "omen_dextral_necromancy" => "OmenOnAbyssAddSuffixes",
                    "omen_sovereign" => "OmenOnAbyssGuarenteeLichTypeMod1",
                    "omen_liege" => "OmenOnAbyssGuarenteeLichTypeMod2",
                    "omen_blackblooded" => "OmenOnAbyssGuarenteeLichTypeMod3",
                    "omen_abyssal_echoes" => "OmenOnAbyssRerollOptions",
                    "omen_putrefaction" => "OmenOnAbyssVeilAllAndCorrupt",
                    autre => panic!("{autre}"),
                })
                .collect();
            out.push(serde_json::json!({
                "nom": c.nom,
                "base": c.base,
                "ilvl": c.ilvl,
                "depart": c.depart,
                "os": c.os,
                "niveau_min": os.niveau_min,
                "omens": coe_omens,
                "famille": famille,
                "augur_moteur": ok as f64 / N as f64,
                "augur_modele": modele,
            }));
        }
        std::fs::write(&sortie, serde_json::to_string_pretty(&out).unwrap()).unwrap();
    }

    /// Test complet (21/11/2026) : pour chaque classe d'objet, une base, plusieurs crafts depuis un objet
    /// fixé ; chance que la famille visée soit sur l'objet après une application, sur le moteur exact et dans
    /// le modèle du solveur. Comparé à l'émulateur par `tools/theorycraft/coe_test_complet_poe2.js`.
    ///
    ///     CAS=cas.json cargo test -p poe2-core --release --lib exporter_test_complet_poe2 -- --ignored
    #[test]
    #[ignore]
    fn exporter_test_complet_poe2() {
        use crate::forge::catalogue::{MONNAIES, type_os};
        let sortie = std::env::var("CAS").unwrap_or_else(|_| "test-complet-poe2.json".into());
        const ILVL: u32 = 82;
        let mut classes: BTreeMap<String, BaseForge> = BTreeMap::new();
        for b in bases().unwrap() {
            let e = classes.entry(b.classe.clone()).or_insert_with(|| b.clone());
            if b.niveau_drop > e.niveau_drop || (b.niveau_drop == e.niveau_drop && b.id < e.id) {
                *e = b;
            }
        }
        // CLASSES=Jewel,Talisman : seulement ces classes
        let filtre = std::env::var("CLASSES").ok();
        let mut out = Vec::new();
        for (classe, b) in &classes {
            if filtre
                .as_deref()
                .is_some_and(|f| !f.split(',').any(|c| c == classe))
            {
                continue;
            }
            let (_, pb) = pool(&b.id, ILVL).unwrap();
            let uniforme = pb.poids_approximatifs;
            let p = Arc::new(pb.pool);
            // familles tirables, de la plus fréquente à la plus rare, par côté
            let familles = |slot: Slot| {
                let mut f: BTreeMap<(GroupId, u16), u64> = BTreeMap::new();
                for a in p.affixes.iter().filter(|a| {
                    a.slot == slot && !a.desecrated && a.weight > 0 && a.req_ilvl as u32 <= ILVL
                }) {
                    *f.entry((a.group, a.family_id)).or_default() += a.weight as u64;
                }
                let mut v: Vec<((GroupId, u16), u64)> = f.into_iter().collect();
                // poids uniformes : ex aequo du dernier au premier groupe (l'émulateur double la première
                // entrée de son pool, biais à ne pas mesurer)
                v.sort_by(|x, y| {
                    y.1.cmp(&x.1).then(if uniforme {
                        y.0.cmp(&x.0)
                    } else {
                        x.0.cmp(&y.0)
                    })
                });
                v.into_iter().map(|x| x.0).collect::<Vec<_>>()
            };
            let (fp, fs) = (familles(Slot::Prefix), familles(Slot::Suffix));
            let min = if p.magique_seulement { 2 } else { 4 };
            if fp.len() < min || fs.len() < min {
                continue;
            }
            // un palier tirable d'une famille (le plus bas) et tous ses paliers accessibles
            let palier = |f: (GroupId, u16)| {
                p.affixes
                    .iter()
                    .enumerate()
                    .filter(|(_, a)| (a.group, a.family_id) == f && !a.desecrated && a.weight > 0)
                    .min_by_key(|(_, a)| a.req_ilvl)
                    .map(|(i, _)| i as AffixIdx)
                    .unwrap()
            };
            let ids = |f: (GroupId, u16)| -> Vec<String> {
                p.affixes
                    .iter()
                    .filter(|a| (a.group, a.family_id) == f && a.req_ilvl as u32 <= ILVL)
                    .map(|a| a.id.clone())
                    .collect()
            };
            let monnaie = |id: &str| {
                let m = MONNAIES.iter().find(|m| m.id == id).unwrap();
                Currency {
                    id: m.id.into(),
                    label: m.nom.into(),
                    kind: m.genre,
                    min_mod_level: m.niveau_min,
                    unit_cost: 1.0,
                    ..desecration(&OS[1])
                }
            };
            type Craft<'a> = (&'a str, Currency, Rarity, Vec<AffixIdx>, (GroupId, u16));
            let mut crafts: Vec<Craft> = if p.magique_seulement {
                // flacon ou charme : Magique seulement
                vec![
                    (
                        "transmute",
                        monnaie("transmute"),
                        Rarity::Normal,
                        vec![],
                        fs[1],
                    ),
                    (
                        "augment",
                        monnaie("augment"),
                        Rarity::Magic,
                        vec![palier(fp[1])],
                        fs[0],
                    ),
                ]
            } else {
                vec![
                    ("alchemy", monnaie("alchemy"), Rarity::Normal, vec![], fp[0]),
                    (
                        "transmute",
                        monnaie("transmute"),
                        Rarity::Normal,
                        vec![],
                        fs[1],
                    ),
                    (
                        "exalt",
                        monnaie("exalt"),
                        Rarity::Rare,
                        vec![palier(fp[3]), palier(fs[3])],
                        fp[1],
                    ),
                    (
                        "exalt_greater",
                        monnaie("exalt_greater"),
                        Rarity::Rare,
                        vec![palier(fp[3]), palier(fs[3])],
                        fs[0],
                    ),
                    (
                        "chaos",
                        monnaie("chaos"),
                        Rarity::Rare,
                        vec![palier(fp[2]), palier(fp[3]), palier(fs[2]), palier(fs[3])],
                        fs[0],
                    ),
                ]
            };
            if let Some(t) = type_os(classe).filter(|_| !p.magique_seulement) {
                let os = OS
                    .iter()
                    .find(|o| o.os == t && o.id.starts_with("preserved"))
                    .unwrap();
                let omen = omen_par_id("omen_dextral_necromancy").unwrap();
                crafts.push((
                    "desecrate",
                    Currency {
                        unit_cost: 1.0,
                        ..avec_omens(&desecration(os), &[omen])
                    },
                    Rarity::Rare,
                    vec![palier(fp[2]), palier(fs[2])],
                    fs[0],
                ));
            }
            for (nom, cur, rarete, depart, vise) in crafts {
                let pire = p
                    .affixes
                    .iter()
                    .filter(|a| (a.group, a.family_id) == vise)
                    .map(|a| a.tier)
                    .max()
                    .unwrap();
                let goal = Arc::new(
                    Goal::new(
                        &p,
                        &[WantedAffix {
                            group: vise.0,
                            family: vise.1,
                            max_tier: pire,
                            nature: Default::default(),
                        }],
                    )
                    .unwrap(),
                );
                let mut it = ItemState::new(rarete, ILVL as u8);
                for &i in &depart {
                    it.push(Mod {
                        idx: i,
                        fractured: false,
                        crafted: false,
                        desecrated: false,
                    });
                }
                let mut rng = rand::rngs::SmallRng::seed_from_u64(11);
                const N: usize = 100_000;
                let mut ok = 0;
                for _ in 0..N {
                    let mut t = it;
                    if p.apply_pour(&mut t, &cur, &mut rng, Some(&goal)) == Outcome::Applied {
                        ok += goal.is_met(&t) as usize;
                    }
                }
                let action = Action {
                    id: cur.id.clone(),
                    label: cur.label.clone(),
                    cost: 1.0,
                    kind: ActionKind::Currency(cur.clone()),
                };
                let model = Model::new(p.clone(), goal.clone(), ILVL as u8, vec![action], 1.0, 0.0);
                let s = model.project(&it).unwrap();
                let mut tr = Vec::new();
                model.outcomes(s, 0, &mut tr);
                let modele: f64 = tr
                    .iter()
                    .filter(|t| model.is_goal(&t.to))
                    .map(|t| t.p)
                    .sum();
                out.push(serde_json::json!({
                    "classe": classe,
                    "base": b.id,
                    "base_nom": b.nom,
                    "ilvl": ILVL,
                    "craft": nom,
                    "os": if nom == "desecrate" { cur.id.split('+').next() } else { None },
                    "niveau_min": cur.min_mod_level,
                    "rarete": format!("{rarete:?}"),
                    "depart": depart.iter().map(|&i| p.affixes[i as usize].id.clone()).collect::<Vec<_>>(),
                    "vise": p.affixes[palier(vise) as usize].text.clone(),
                    "famille": ids(vise),
                    "augur_moteur": ok as f64 / N as f64,
                    "augur_modele": modele,
                }));
            }
        }
        std::fs::write(&sortie, serde_json::to_string_pretty(&out).unwrap()).unwrap();
    }

    /// Objet normal à qualité : le jeu préfixe son nom de « Superior », la Forge retrouve la base.
    #[test]
    fn objet_depart_superior() {
        let texte = "Item Class: Body Armours\nRarity: Normal\nSuperior Maraketh Cuirass\n--------\nQuality: +11% (augmented)\nArmour: 198 (augmented)\n--------\nRequires: Level 20, 33 (augmented) Str\n--------\nItem Level: 34\n";
        let o = analyser_objet(texte).unwrap();
        assert_eq!(o.base_nom, "Maraketh Cuirass");
        assert_eq!(o.ilvl, Some(34));
        assert!(o.mods.is_empty());
    }
}

/// Export des cas de marquage (Forgemark, Bloodmark) puis Reforge pour le recoupement avec l'émulateur de
/// Craft of Exile (`tools/theorycraft/coe_emulateur_marquage.js`) : pour chaque cas, loi exacte du mod
/// tiré par le Reforge sur le moteur d'Augur.
///
///     CAS=cas.json cargo test -p poe2-core --release --lib exporter_cas_marquage -- --ignored
#[cfg(test)]
mod recoupement_marquage {
    use super::*;
    use crate::forge::catalogue::{MARQUES, reforges};
    use crate::forge::moteur::{DrawFilter, Mod};

    /// (nom, base, ilvl, matière, côté marqué)
    const CAS: [(&str, &str, u32, &str, Slot); 8] = [
        (
            "Anneau ilvl 82, Auric Gold sur un suffixe",
            "Metadata/Items/Rings/FourRing10",
            82,
            "auric_gold",
            Slot::Suffix,
        ),
        (
            "Amulette ilvl 82, Bloodvial of Rithva",
            "Metadata/Items/Amulets/FourAmuletB1a",
            82,
            "bloodvial_rithva",
            Slot::Suffix,
        ),
        (
            "Arc ilvl 60, Crimson Iron sur un préfixe",
            "Metadata/Items/Weapons/TwoHandWeapons/Bows/FourBow10",
            60,
            "crimson_iron",
            Slot::Prefix,
        ),
        (
            "Arc ilvl 82, Bloodvial of Komaki",
            "Metadata/Items/Weapons/TwoHandWeapons/Bows/FourBow10",
            82,
            "bloodvial_komaki",
            Slot::Suffix,
        ),
        (
            "Robe ilvl 82, Undying Hide sur un préfixe",
            "Metadata/Items/Armours/BodyArmours/FourBodyDex10",
            82,
            "undying_hide",
            Slot::Prefix,
        ),
        (
            "Robe ilvl 82, Bloodvial of Eldra",
            "Metadata/Items/Armours/BodyArmours/FourBodyDex10",
            82,
            "bloodvial_eldra",
            Slot::Suffix,
        ),
        (
            "Ceinture ilvl 82, Bloodvial of Sevira",
            "Metadata/Items/Belts/FourBelt10",
            82,
            "bloodvial_sevira",
            Slot::Suffix,
        ),
        (
            "Carquois ilvl 75, Sanguine Iron sur un suffixe",
            "Metadata/Items/Quivers/FourQuiver10",
            75,
            "sanguine_iron",
            Slot::Suffix,
        ),
    ];

    #[test]
    #[ignore]
    fn exporter_cas_marquage() {
        let sortie = std::env::var("CAS").unwrap_or_else(|_| "cas-marquage.json".into());
        let mut out = Vec::new();
        for (nom, base, ilvl, marque, cote) in CAS {
            let (_, pb) = pool(base, ilvl).unwrap();
            let p = pb.pool;
            let m = MARQUES.iter().find(|m| m.id == marque).unwrap();
            let c = reforges(m)
                .into_iter()
                .find(|c| c.add_slot == Some(cote))
                .unwrap();
            // objet de départ : le mod normal le plus lourd de chaque côté (meilleur palier accessible),
            // puis un second suffixe ; le mod marqué est le premier du côté visé
            let lourd = |slot: Slot, pris: &[usize]| -> usize {
                (0..p.affixes.len())
                    .filter(|&i| {
                        let a = &p.affixes[i];
                        a.slot == slot
                            && a.weight > 0
                            && !a.desecrated
                            && !a.conqueror
                            && a.req_ilvl as u32 <= ilvl
                            && !pris.iter().any(|&j| p.affixes[j].conflicts(a))
                    })
                    .max_by_key(|&i| (p.affixes[i].weight, p.affixes[i].req_ilvl))
                    .unwrap()
            };
            let mut depart = vec![lourd(Slot::Prefix, &[])];
            depart.push(lourd(Slot::Suffix, &depart));
            depart.push(lourd(Slot::Suffix, &depart));
            let marque_pos = depart
                .iter()
                .position(|&i| p.affixes[i].slot == cote)
                .unwrap();
            let mut it = ItemState::new(Rarity::Rare, ilvl as u8);
            for &i in &depart {
                it.push(Mod {
                    idx: i as u16,
                    ..Default::default()
                });
            }
            it.remove(marque_pos);
            let f = DrawFilter {
                min_mod_level: c.min_mod_level,
                force_slot: Some(cote),
                conqueror: c.bloodmark,
                ..Default::default()
            };
            let loi: BTreeMap<String, f64> = p
                .distribution(&it, &f)
                .into_iter()
                .map(|(i, q)| (p.affixes[i as usize].id.clone(), q))
                .collect();
            out.push(serde_json::json!({
                "nom": nom,
                "base": base,
                "ilvl": ilvl,
                "depart": depart.iter().map(|&i| p.affixes[i].id.clone()).collect::<Vec<_>>(),
                "marque": marque_pos,
                "niveau": c.min_mod_level,
                "sang": c.bloodmark,
                "loi": loi,
            }));
        }
        std::fs::write(&sortie, serde_json::to_string_pretty(&out).unwrap()).unwrap();
        eprintln!("{} cas écrits dans {sortie}", out.len());
    }
}
