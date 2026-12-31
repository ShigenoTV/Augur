//! Données de la Forge PoE 1 (`data/forge-poe1.json.gz`, `tools/gamedata/forge_poe1_data.py`) et pool
//! d'affixes d'une base.
//!
//! Les poids viennent des tables du jeu (RePoE PoE 1) : pour une base, le poids d'un mod est celui de
//! la **première** étiquette de sa liste `spawn` que l'objet porte (règle du jeu), multiplié par
//! celui de la première étiquette reconnue de sa liste `generation` (en %), les étiquettes de
//! l'objet étant celles de la base plus celle de son influence (`ring_shaper`…).

use std::collections::{BTreeMap, HashMap};
use std::io::Read;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::forge::{Affix, AffixIdx, AffixPool, GroupId, Slot};

const FORGE_POE1_GZ: &[u8] = include_bytes!("../../../data/forge-poe1.json.gz");
const SCHEMA: u32 = 1;

#[derive(Debug, thiserror::Error, Clone, PartialEq)]
pub enum ErreurForgePoe1 {
    #[error("données de la Forge PoE 1 illisibles : {0}")]
    Donnees(String),
    #[error("base inconnue : {0}")]
    BaseInconnue(String),
    #[error("niveau d'objet invalide : {0} (1 à 100)")]
    Niveau(u32),
    #[error("influence inconnue pour cette base : {0}")]
    Influence(String),
    #[error("objectif invalide : {0}")]
    Objectif(String),
    #[error("objet de départ : {0}")]
    ObjetDepart(String),
    #[error("stock : {0}")]
    Stock(String),
}

#[derive(Debug, Deserialize)]
pub struct DonneesPoe1 {
    pub schema: u32,
    pub repoe_version: String,
    pub classes: BTreeMap<String, ClassePoe1>,
    pub bases: Vec<BasePoe1>,
    pub mods: Vec<ModPoe1>,
    pub essences: Vec<EssencePoe1>,
    /// Crafts d'établi qui ajoutent un mod.
    #[serde(default)]
    pub etabli: Vec<CraftPoe1>,
    /// Fossiles qui changent les poids par étiquette de mod.
    #[serde(default)]
    pub fossiles: Vec<FossilePoe1>,
}

#[derive(Debug, Deserialize)]
pub struct FossilePoe1 {
    pub id: String,
    pub nom: String,
    /// (étiquette de mod, multiplicateur en %) : 1000 = ×10, 15 = ×0,15, 0 = mods bloqués.
    pub poids: Vec<(String, u32)>,
    /// Mods `delve` ajoutés au tirage (Faceted Fossil : niveau des gemmes de chaque attribut).
    #[serde(default)]
    pub ajoutes: Vec<String>,
    /// Mods forcés, posés avant le tirage (Hollow Fossil : Abyssal Socket).
    #[serde(default)]
    pub forces: Vec<String>,
    /// Le fossile ne s'utilise que sur une base portant une de ces étiquettes (vide : toutes).
    #[serde(default)]
    pub permis: Vec<String>,
    /// Tirage « chanceux » (Sanctified Fossil) : les mods de haut niveau sortent plus souvent.
    #[serde(default)]
    pub chanceux: bool,
}

#[derive(Debug, Deserialize)]
pub struct CraftPoe1 {
    #[serde(rename = "mod")]
    pub mod_id: String,
    pub classes: Vec<String>,
    /// Nom de la monnaie → quantité.
    pub cout: BTreeMap<String, u32>,
}

#[derive(Debug, Deserialize)]
pub struct ClassePoe1 {
    /// Nom affiché de l'influence (Shaper, Elder, Crusader, Redeemer, Hunter, Warlord) → étiquette.
    pub influences: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
pub struct BasePoe1 {
    pub id: String,
    pub nom: String,
    pub classe: String,
    pub tags: Vec<String>,
    pub niveau_drop: u32,
    #[serde(default)]
    pub implicites: Vec<String>,
    /// Domaine des tables du jeu : `item`, `jewel`, `abyss_jewel`, `flask` ou `tincture`. Une base ne
    /// tire que les mods de son domaine.
    #[serde(default = "domaine_item")]
    pub domaine: String,
}

fn domaine_item() -> String {
    "item".into()
}

impl BasePoe1 {
    /// Joyau ou joyau abyssal : Rare à 2 préfixes / 2 suffixes, 3 ou 4 mods.
    pub fn joyau(&self) -> bool {
        matches!(self.domaine.as_str(), "jewel" | "abyss_jewel")
    }

    /// Flacon ou teinture : Normal, Magique ou Unique, jamais Rare.
    pub fn magique_seulement(&self) -> bool {
        matches!(self.domaine.as_str(), "flask" | "tincture")
    }
}

pub const MODS_RARE_JOYAU: [(u8, f64); 2] = [(3, 2.0 / 3.0), (4, 1.0 / 3.0)];

#[derive(Debug, Deserialize)]
pub struct ModPoe1 {
    pub id: String,
    pub nom: String,
    pub slot: String,
    /// Domaine des tables du jeu (`item`, `jewel`, `flask`…) : tiré seulement sur une base du même domaine.
    #[serde(default = "domaine_item")]
    pub domaine: String,
    pub groupes: Vec<String>,
    #[serde(rename = "type")]
    pub famille: String,
    pub niveau: u32,
    pub texte: String,
    pub spawn: Vec<(String, u32)>,
    /// Multiplicateurs de génération en % (`generation_weights` du jeu) : première étiquette
    /// reconnue, 100 % sans étiquette reconnue (mods d'attaque à 50 % sur un bâton, un sceptre…).
    #[serde(default)]
    pub generation: Vec<(String, u32)>,
    /// Mod posé seulement par une Essence (jamais tiré au hasard).
    pub essence: bool,
    /// Mod artisanal, posé seulement par l'établi.
    #[serde(default)]
    pub artisanal: bool,
    /// Mod `delve`, tiré ou forcé seulement par un fossile (Faceted, Hollow).
    #[serde(default)]
    pub fossile: bool,
    /// Mod voilé (domaine `unveiled`) : obtenu seulement en dévoilant un mod voilé (Veiled Chaos
    /// Orb, Veiled Exalted Orb). `spawn` donne ses poids au dévoilement.
    #[serde(default)]
    pub voile: bool,
    /// Mod élevé par l'Orb of Dominance : jamais tiré, obtenu depuis ce mod d'influence.
    #[serde(default)]
    pub eleve_de: Option<String>,
    /// Première stat (min, max), pour classer un mod d'Essence ou d'établi parmi les tiers.
    #[serde(default)]
    pub valeur: Option<(i64, i64)>,
    /// Étiquettes du mod (`implicit_tags` du jeu) : metamods « Cannot roll … » et fossiles.
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct EssencePoe1 {
    pub id: String,
    pub nom: String,
    /// 1 (Whispering) à 7 (Deafening) ; 0 pour les Essences spéciales (Delirium, Horror…).
    pub rang: u8,
    /// Niveau d'objet maximal accepté (Whispering 35, Muttering 45, Weeping 60, Wailing 75).
    pub ilvl_max: Option<u32>,
    /// Refait directement un objet Rare (Screaming et au-dessus, Essences spéciales). Sinon, un objet
    /// Normal seulement : il faut un Orb of Scouring entre deux essais.
    pub sur_rare: bool,
    /// Mod garanti par classe d'objet.
    pub cibles: BTreeMap<String, String>,
}

fn charger() -> Result<DonneesPoe1, String> {
    let mut json = String::new();
    flate2::read::GzDecoder::new(FORGE_POE1_GZ)
        .read_to_string(&mut json)
        .map_err(|e| e.to_string())?;
    let d: DonneesPoe1 = serde_json::from_str(&json).map_err(|e| e.to_string())?;
    if d.schema != SCHEMA {
        return Err(format!("schéma {} inattendu", d.schema));
    }
    Ok(d)
}

/// Données embarquées, décompressées au premier appel.
pub fn donnees() -> Result<&'static DonneesPoe1, ErreurForgePoe1> {
    static DONNEES: OnceLock<Result<DonneesPoe1, String>> = OnceLock::new();
    DONNEES
        .get_or_init(charger)
        .as_ref()
        .map_err(|e| ErreurForgePoe1::Donnees(e.clone()))
}

/// Poids d'un mod pour un objet portant ces étiquettes : première étiquette reconnue de la liste.
pub fn poids(spawn: &[(String, u32)], tags: &[&str]) -> u32 {
    spawn
        .iter()
        .find(|(t, _)| tags.contains(&t.as_str()))
        .map_or(0, |(_, w)| *w)
}

/// Poids d'un mod tiré au hasard : poids d'apparition multiplié par son multiplicateur de génération.
pub fn poids_mod(m: &ModPoe1, tags: &[&str]) -> u32 {
    let w = poids(&m.spawn, tags);
    match m
        .generation
        .iter()
        .find(|(t, _)| tags.contains(&t.as_str()))
    {
        Some((_, g)) => w * g / 100,
        None => w,
    }
}

/// Une Essence utilisable sur la base, avec l'affixe qu'elle garantit.
#[derive(Debug, Clone)]
pub struct EssenceBase {
    pub essence: &'static EssencePoe1,
    pub affixe: AffixIdx,
}

/// Pool d'une base PoE 1 à un niveau d'objet, influence comprise.
#[derive(Debug, Clone)]
pub struct PoolPoe1 {
    pub base: &'static BasePoe1,
    pub ilvl: u8,
    pub influence: Option<String>,
    pub pool: AffixPool,
    /// Essences applicables à ce niveau d'objet (mod garanti présent dans le pool).
    pub essences: Vec<EssenceBase>,
    /// Crafts d'établi de la classe (mod artisanal présent dans le pool, poids nul).
    pub etabli: Vec<EtabliBase>,
    /// Mods `delve` possibles sur la base (poids nul dans le pool) : (affixe, vrai poids sur la base),
    /// rendus tirables ou forcés par un fossile.
    pub mods_fossiles: Vec<(AffixIdx, u32)>,
    /// Mods voilés possibles sur la base (poids nul dans le pool) : (affixe, poids au dévoilement).
    pub mods_voiles: Vec<(AffixIdx, u32)>,
    /// Côté touché par les monnaies Eldritch (dominance des implicites : Exarch → préfixes,
    /// Eater → suffixes). `None` : pas de monnaies Eldritch (objet influencé ou non précisé).
    pub eldritch: Option<Slot>,
    /// Par affixe du pool : l'influence dont il dépend (mod tirable seulement grâce à l'étiquette de
    /// cette influence), `None` pour un mod de la base.
    pub influence_mods: Vec<Option<String>>,
    /// L'objet part d'une base sans influence : l'influence demandée (une seule) s'obtient en cours de
    /// craft par son Exalted Orb (Shaper's, Elder's, Crusader's…). Jusque-là, ses mods ne sortent pas.
    pub sans_influence: bool,
    /// Memory Strands de l'objet au départ (0 à 100).
    pub brins: u8,
    /// Mode « Je n'ai que… » : quantité possédée par monnaie (nom poe.ninja). Le plan conseillé relève
    /// alors sa chance de finir sans rien racheter ([`super::solveur::PlanPoe1::stock`]).
    pub stock: Option<std::collections::BTreeMap<String, u32>>,
}

/// Un craft d'établi utilisable sur la base.
#[derive(Debug, Clone)]
pub struct EtabliBase {
    pub affixe: AffixIdx,
    /// (nom de la monnaie, quantité).
    pub cout: Vec<(String, u32)>,
}

pub fn base(id: &str) -> Result<&'static BasePoe1, ErreurForgePoe1> {
    donnees()?
        .bases
        .iter()
        .find(|b| b.id == id)
        .ok_or_else(|| ErreurForgePoe1::BaseInconnue(id.to_string()))
}

/// Construit le pool d'une base. Les tiers sont numérotés par famille (`type` du jeu) parmi les mods
/// tirables sur la base, tous niveaux confondus (T1 = niveau requis le plus haut) ; un mod d'Essence
/// prend le tier du mod tirable de même famille au niveau égal ou juste en dessous (T1 s'il n'y en a
/// pas). Le pool garde tous les tiers ; le niveau d'objet filtre au tirage (`Affix::req_ilvl`).
pub fn construire_pool(
    base_id: &str,
    ilvl: u32,
    influence: Option<&str>,
) -> Result<PoolPoe1, ErreurForgePoe1> {
    if !(1..=100).contains(&ilvl) {
        return Err(ErreurForgePoe1::Niveau(ilvl));
    }
    let d = donnees()?;
    let b = base(base_id)?;
    let mut tags: Vec<&str> = b.tags.iter().map(String::as_str).collect();
    let mut influences = influences(influence);
    // Base expérimentale de Heist (Astrolabe Amulet) : porte d'office les six influences.
    let toutes = b
        .implicites
        .iter()
        .any(|i| i.contains("all Conqueror Influences"));
    if !toutes
        && (influences.len() > 2 || (influences.len() == 2 && influences[0] == influences[1]))
    {
        return Err(ErreurForgePoe1::Influence(
            influence.unwrap_or_default().to_string(),
        ));
    }
    if toutes {
        influences = d
            .classes
            .get(&b.classe)
            .map(|c| c.influences.keys().map(String::as_str).collect())
            .unwrap_or_default();
        influences.sort_unstable();
    }
    for inf in &influences {
        let t = d
            .classes
            .get(&b.classe)
            .and_then(|c| c.influences.get(*inf))
            .ok_or_else(|| ErreurForgePoe1::Influence(inf.to_string()))?;
        tags.push(t.as_str());
    }
    let garantis: HashMap<&str, ()> = d
        .essences
        .iter()
        .filter_map(|e| e.cibles.get(&b.classe))
        .map(|m| (m.as_str(), ()))
        .collect();

    let crafts: HashMap<&str, &CraftPoe1> = d
        .etabli
        .iter()
        .filter(|c| c.classes.contains(&b.classe))
        .map(|c| (c.mod_id.as_str(), c))
        .collect();

    // Mods retenus : tirables sur la base, garantis par une Essence ou craftables à l'établi pour la
    // classe.
    let par_id: HashMap<&str, &ModPoe1> = d.mods.iter().map(|m| (m.id.as_str(), m)).collect();
    let retenus: Vec<(&ModPoe1, u32)> = d
        .mods
        .iter()
        .filter_map(|m| {
            if let Some(o) = &m.eleve_de {
                // mod élevé : sur la base si son mod d'origine y est tirable
                let origine = par_id.get(o.as_str())?;
                return (b.domaine == "item" && poids_mod(origine, &tags) > 0).then_some((m, 0));
            }
            if m.fossile || m.voile {
                // mods de fossile (gemmes, châsse abyssale) et voilés : équipement seulement
                return (b.domaine == "item" && poids_mod(m, &tags) > 0).then_some((m, 0));
            }
            let w = if m.essence || m.artisanal || m.domaine != b.domaine {
                0
            } else {
                poids_mod(m, &tags)
            };
            (w > 0 || garantis.contains_key(m.id.as_str()) || crafts.contains_key(m.id.as_str()))
                .then_some((m, w))
        })
        .collect();

    // Groupes d'exclusion et familles : index stables (ordre alphabétique).
    // Un mod voilé a sa propre famille : ses tiers ne se mêlent pas à ceux des mods tirés.
    let mut groupes: BTreeMap<&str, GroupId> = BTreeMap::new();
    for (m, _) in &retenus {
        for g in &m.groupes {
            let n = groupes.len() as GroupId;
            groupes.entry(g.as_str()).or_insert(n);
        }
    }
    let mut familles: BTreeMap<(GroupId, bool, &str), u16> = BTreeMap::new();
    // Niveaux (et première valeur) des tiers tirables de chaque famille.
    let mut par_famille: HashMap<(GroupId, bool, &str), Vec<Palier>> = HashMap::new();
    for (m, w) in &retenus {
        let g = groupe_de(m, &groupes);
        let n = familles.keys().filter(|(h, _, _)| *h == g).count() as u16;
        familles
            .entry((g, m.voile, m.famille.as_str()))
            .or_insert(n);
        // Les tiers d'un mod voilé se comptent parmi les mods voilés de sa famille.
        if *w > 0 || m.voile {
            par_famille
                .entry((g, m.voile, m.famille.as_str()))
                .or_default()
                .push((m.niveau, m.valeur.map(|v| v.0)));
        }
    }
    for v in par_famille.values_mut() {
        v.sort_unstable_by_key(|x| std::cmp::Reverse(x.0));
        v.dedup_by_key(|x| x.0);
    }

    let affixes: Vec<Affix> = retenus
        .iter()
        .map(|(m, w)| {
            let g = groupe_de(m, &groupes);
            let niveaux = par_famille
                .get(&(g, m.voile, m.famille.as_str()))
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            let tier = if m.eleve_de.is_some() {
                // au-dessus du meilleur tier tiré : T0
                0
            } else if *w > 0 || m.voile {
                niveaux
                    .iter()
                    .position(|&(n, _)| n <= m.niveau)
                    .map_or(1, |p| p + 1)
            } else {
                tier_hors_tirage(niveaux, m)
            };
            Affix {
                id: m.id.clone(),
                name: m.nom.clone(),
                family: m.famille.clone(),
                text: m.texte.clone(),
                group: g,
                family_id: familles[&(g, m.voile, m.famille.as_str())],
                slot: if m.slot == "prefix" {
                    Slot::Prefix
                } else {
                    Slot::Suffix
                },
                tier: tier as u8,
                req_ilvl: m.niveau.min(100) as u8,
                weight: *w,
                tags: tags_poe1(&m.tags),
                desecrated: false,
                breach: false,
                cap_shift: (0, 0),
                conqueror: false,
                extra_groups: m
                    .groupes
                    .iter()
                    .skip(1)
                    .map(|g| groupes[g.as_str()])
                    .collect(),
            }
        })
        .collect();

    // Influence d'un mod : il n'a pas de poids sur la base seule, mais en a avec l'étiquette de
    // l'influence.
    let tags_base: Vec<&str> = b.tags.iter().map(String::as_str).collect();
    let etiquettes_influences: Vec<(&str, &str)> = influences
        .iter()
        .filter_map(|inf| {
            let t = d.classes.get(&b.classe)?.influences.get(*inf)?;
            Some((*inf, t.as_str()))
        })
        .collect();
    let influence_mods: Vec<Option<String>> = retenus
        .iter()
        .map(|(m, w)| {
            if *w == 0 || poids_mod(m, &tags_base) > 0 {
                return None;
            }
            etiquettes_influences.iter().find_map(|(inf, t)| {
                let mut avec = tags_base.clone();
                avec.push(t);
                (poids_mod(m, &avec) > 0).then(|| inf.to_string())
            })
        })
        .collect();
    // un mod élevé dépend de l'influence de son mod d'origine
    let rang: HashMap<&str, usize> = retenus
        .iter()
        .enumerate()
        .map(|(i, (m, _))| (m.id.as_str(), i))
        .collect();
    let influence_mods: Vec<Option<String>> = retenus
        .iter()
        .enumerate()
        .map(|(i, (m, _))| match &m.eleve_de {
            Some(o) => rang
                .get(o.as_str())
                .and_then(|&j| influence_mods[j].clone()),
            None => influence_mods[i].clone(),
        })
        .collect();

    let index: HashMap<&str, AffixIdx> = affixes
        .iter()
        .enumerate()
        .map(|(i, a)| (a.id.as_str(), i as AffixIdx))
        .collect();
    let essences = d
        .essences
        .iter()
        .filter(|e| e.ilvl_max.is_none_or(|m| ilvl <= m))
        .filter_map(|e| {
            let m = e.cibles.get(&b.classe)?;
            let affixe = *index.get(m.as_str())?;
            // Un mod garanti au-dessus du niveau d'objet reste posé par l'Essence (règle du jeu).
            Some(EssenceBase { essence: e, affixe })
        })
        .collect();

    let mut etabli: Vec<EtabliBase> = crafts
        .iter()
        .filter_map(|(m, c)| {
            Some(EtabliBase {
                affixe: *index.get(m)?,
                cout: c.cout.iter().map(|(n, q)| (n.clone(), *q)).collect(),
            })
        })
        .collect();
    etabli.sort_by_key(|e| e.affixe);
    let mods_fossiles = retenus
        .iter()
        .enumerate()
        .filter(|(_, (m, _))| m.fossile)
        .map(|(i, (m, _))| (i as AffixIdx, poids_mod(m, &tags)))
        .collect();
    let mods_voiles = retenus
        .iter()
        .enumerate()
        .filter(|(_, (m, _))| m.voile)
        .map(|(i, (m, _))| (i as AffixIdx, poids_mod(m, &tags)))
        .collect();

    Ok(PoolPoe1 {
        base: b,
        ilvl: ilvl as u8,
        influence: (!influences.is_empty()).then(|| influences.join("+")),
        pool: AffixPool {
            cap_delta: decalage_plafond(&b.implicites),
            rare_cap: if b.joyau() { (2, 2) } else { (3, 3) },
            magique_seulement: b.magique_seulement(),
            ..AffixPool::new(affixes)
        },
        essences,
        etabli,
        mods_fossiles,
        mods_voiles,
        eldritch: None,
        influence_mods,
        sans_influence: false,
        brins: 0,
        stock: None,
    })
}

/// Décalage du nombre de préfixes / suffixes autorisés que donnent les implicites d'une base
/// expérimentale de Heist (« -2 Prefix Modifiers allowed », « +1 Suffix Modifier allowed »).
pub fn decalage_plafond(implicites: &[String]) -> (i8, i8) {
    let mut d = (0i8, 0i8);
    for ligne in implicites.iter().flat_map(|i| i.lines()) {
        let mut mots = ligne.split_whitespace();
        let (Some(n), Some(cote), Some(_), Some("allowed"), None) = (
            mots.next(),
            mots.next(),
            mots.next(),
            mots.next(),
            mots.next(),
        ) else {
            continue;
        };
        let Ok(n) = n.parse::<i8>() else { continue };
        match cote {
            "Prefix" => d.0 += n,
            "Suffix" => d.1 += n,
            _ => {}
        }
    }
    d
}

/// Influences d'une demande : une seule (« Shaper ») ou deux jointes par `+` (« Hunter+Shaper »,
/// objet à double influence, par exemple après un Awakener's Orb). Rangées par ordre alphabétique.
pub fn influences(influence: Option<&str>) -> Vec<&str> {
    let mut v: Vec<&str> = influence
        .unwrap_or_default()
        .split('+')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    v.sort_unstable();
    v
}

/// Tier tirable d'une famille : (niveau requis, première valeur minimale).
type Palier = (u32, Option<i64>);

/// Tier d'un mod jamais tiré (Essence, établi) : celui du meilleur tier tirable de sa famille dont la
/// première valeur ne dépasse pas la sienne (« vaut au moins ce tier ») ; à défaut de valeurs, par le
/// niveau requis. Sous tous les tiers tirables : un cran sous le dernier. Famille sans tier tirable : T1.
fn tier_hors_tirage(niveaux: &[Palier], m: &ModPoe1) -> usize {
    if niveaux.is_empty() {
        return 1;
    }
    let pos = match m.valeur {
        Some((v, _)) if niveaux.iter().all(|(_, n)| n.is_some()) => {
            niveaux.iter().position(|(_, n)| n.is_some_and(|n| n <= v))
        }
        _ => niveaux.iter().position(|&(n, _)| n <= m.niveau),
    };
    pos.map_or(niveaux.len() + 1, |p| p + 1)
}

/// Étiquettes de mod suivies dans `Affix::tags` (bit = position) : celles des metamods
/// « Cannot roll Attack / Caster Modifiers » puis celles des fossiles. Les autres sont ignorées.
pub const ETIQUETTES: [&str; 24] = [
    "attack",
    "caster",
    "ailment",
    "attribute",
    "aura",
    "bleed",
    "chaos",
    "cold",
    "critical",
    "curse",
    "damage",
    "defences",
    "drop",
    "elemental",
    "fire",
    "gem",
    "life",
    "lightning",
    "mana",
    "minion",
    "physical",
    "poison",
    "resistance",
    "speed",
];

/// Bit du tag `attack` dans `Affix::tags` (bloqué par « Cannot roll Attack Modifiers »).
pub const TAG_ATTAQUE: u64 = 1;
/// Bit du tag `caster` (bloqué par « Cannot roll Caster Modifiers »).
pub const TAG_SORT: u64 = 2;

/// Bit d'une étiquette de mod dans `Affix::tags` ; 0 si elle n'est pas suivie.
pub fn bit_etiquette(tag: &str) -> u64 {
    ETIQUETTES
        .iter()
        .position(|t| *t == tag)
        .map_or(0, |i| 1 << i)
}

fn tags_poe1(tags: &[String]) -> u64 {
    tags.iter().map(|t| bit_etiquette(t)).fold(0, |a, b| a | b)
}

fn groupe_de(m: &ModPoe1, groupes: &BTreeMap<&str, GroupId>) -> GroupId {
    m.groupes
        .first()
        .map_or(GroupId::MAX - 1, |g| groupes[g.as_str()])
}

/// Une base proposée dans le panneau.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BaseVue {
    pub id: String,
    pub nom: String,
    pub classe: String,
    pub niveau_drop: u32,
    pub implicites: Vec<String>,
    /// Influences possibles pour la classe (Shaper, Elder, Crusader, Redeemer, Hunter, Warlord).
    pub influences: Vec<String>,
    /// Mods au plus par côté : 3, 2 pour un joyau, 1 pour un flacon ou une teinture.
    pub max_par_cote: u8,
}

/// Bases calculables, triées par classe puis niveau d'apparition.
pub fn bases() -> Result<Vec<BaseVue>, ErreurForgePoe1> {
    let d = donnees()?;
    Ok(d.bases
        .iter()
        .map(|b| BaseVue {
            id: b.id.clone(),
            nom: b.nom.clone(),
            classe: b.classe.clone(),
            niveau_drop: b.niveau_drop,
            implicites: b.implicites.clone(),
            influences: d
                .classes
                .get(&b.classe)
                .map(|c| c.influences.keys().cloned().collect())
                .unwrap_or_default(),
            max_par_cote: if b.magique_seulement() {
                1
            } else if b.joyau() {
                2
            } else {
                3
            },
        })
        .collect())
}

/// Part des tiers les plus bas retirés par les monnaies Foulborn (Foulborn Exalted Orb, Regal Orb,
/// Orb of Augmentation, 3.30d) : « higher level modifiers being more likely ». Règle relevée dans
/// l'émulateur Craft of Exile PoE 1 : note de tier 100, soit `1 - 1 / (1 + 1)` = la moitié.
pub const FOULBORN_COUPE: f64 = 0.5;

/// Affixes écartés d'un tirage Foulborn (`true` : écarté). Par famille de mods (et par influence),
/// parmi les tiers tirables à ce niveau d'objet rangés du plus bas au plus haut, les
/// `⌊n × FOULBORN_COUPE⌋` premiers ne sortent plus ; une famille à un seul tier le garde.
pub fn masque_foulborn(pb: &PoolPoe1) -> Vec<bool> {
    masque_coupe(pb, |n| (n as f64 * FOULBORN_COUPE).floor() as usize)
}

/// Part des tiers gardés avec `n` Memory Strands (émulateur Craft of Exile PoE 1,
/// `memoryStrandCutPercentage`).
pub fn part_brins(n: u8) -> f64 {
    100.0 / (2.5 * f64::from(n) + 147.5)
}

/// Affixes écartés d'un tirage sur un objet à `n` Memory Strands : par famille, des `c` tiers tirables
/// à ce niveau d'objet, seuls les `⌊part × (c − 1)⌋ + 1` plus hauts restent (Craft of Exile).
pub fn masque_brins(pb: &PoolPoe1, n: u8) -> Vec<bool> {
    if n == 0 {
        return vec![false; pb.pool.affixes.len()];
    }
    let part = part_brins(n);
    masque_coupe(pb, |c| {
        let gardes = (part * (c.saturating_sub(1)) as f64).floor() as usize + 1;
        c.saturating_sub(gardes)
    })
}

/// Écarte, par famille de mods (et par influence), les `coupe(c)` tiers les plus bas des `c` tiers
/// tirables à ce niveau d'objet.
fn masque_coupe(pb: &PoolPoe1, coupe: impl Fn(usize) -> usize) -> Vec<bool> {
    let affixes = &pb.pool.affixes;
    let mut familles: HashMap<(GroupId, u16, Option<&str>), Vec<usize>> = HashMap::new();
    for (i, a) in affixes.iter().enumerate() {
        if a.weight == 0 || a.req_ilvl > pb.ilvl {
            continue;
        }
        let inf = pb.influence_mods.get(i).and_then(|x| x.as_deref());
        familles
            .entry((a.group, a.family_id, inf))
            .or_default()
            .push(i);
    }
    let mut masque = vec![false; affixes.len()];
    for v in familles.values_mut() {
        v.sort_by_key(|&i| (affixes[i].req_ilvl, i));
        for &i in v.iter().take(coupe(v.len())) {
            masque[i] = true;
        }
    }
    masque
}
