//! Craft proposé selon budget pour PoE 1 (lot 3 de l'idée de Max du 08/12/2026).
//!
//! Même démarche que pour PoE 2 (`crate::forge::proposition`) : pour un emplacement et un budget,
//! Augur part de l'objet porté par le personnage actuel (Path of Building PoE 1) et vise l'objet du
//! même emplacement dans le personnage cible. Les candidats sont les mods de la cible qui manquent à
//! l'objet ou y sont plus faibles, un par un ou deux par deux. Pour chacun :
//!
//! 1. l'objectif de la Forge PoE 1 = les mods de la cible déjà atteints (à garder), les mods plus
//!    faibles non visés (à garder à leur tier actuel) et le ou les mods visés, chacun au tier qui donne
//!    au moins [`SEUIL_ATTEINT`] de la valeur de la cible ;
//! 2. le plan conseillé du solveur PoE 1 depuis l'objet porté (copie avancée reconstruite) : coût
//!    moyen en Chaos, et chance de finir dans le budget lue sur la simulation du plan ;
//! 3. le gain : l'objet obtenu (borne basse des tiers visés) essayé par Path of Building PoE 1, que
//!    l'appli fournit par `essayer` (un seul PoB, appelé à la suite une fois les plans faits).
//!
//! Classement : gain espéré (chance de finir dans le budget × gain), puis nombre de mods gagnés, puis
//! coût. Moins d'une chance sur deux de finir dans le budget : écarté.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};

use rayon::prelude::*;
use serde::Serialize;
use thiserror::Error;

use super::donnees::{BaseVue, ErreurForgePoe1, PoolPoe1, bases, construire_pool};
use super::solveur::{PlanPoe1, SimulationPoe1};
use super::{DemandePoe1, planifier};
use crate::cible::{SEUIL_ATTEINT, explicites};
use crate::comparaison::lignes_objet;
use crate::forge::WantedAffix;
use crate::forge::moteur::{Affix, AffixPool, Rarity, Slot};
use crate::forge::objectif::MAX_WANTED;
use crate::forge::proposition::{
    CHANCE_MINIMALE, ILVL_SUPPOSE, ModVise, PROPOSES, Reconnu, bornes, ilvl, minimum, rarete,
    reconnaitre, valeurs,
};
use crate::forge::suivi::gabarit;
use crate::pob::{BuildPob, ObjetPob};

#[derive(Debug, Error)]
pub enum ErreurPropositionPoe1 {
    #[error("rien d'équipé à cet emplacement dans le personnage actuel")]
    RienEquipe,
    #[error("le personnage cible n'a pas d'objet à cet emplacement")]
    PasDeCible,
    #[error("la cible porte un unique ({0}) : il s'achète, il ne se crafte pas")]
    CibleUnique(String),
    #[error("l'objet porté ne se crafte pas ({0})")]
    NonCraftable(String),
    #[error("base « {0} » inconnue de la Forge PoE 1")]
    BaseInconnue(String),
    #[error("l'objet porté a déjà tous les mods de la cible")]
    DejaAtteint,
    #[error("aucun mod de la cible ne se crafte sur cette base")]
    RienACrafter,
    #[error("prix des monnaies indisponibles : réessaie quand la cote du marché répond")]
    SansPrix,
    #[error("objet copié illisible ({0})")]
    Copie(String),
    #[error("calcul interrompu")]
    Interrompu,
    #[error(transparent)]
    Forge(#[from] ErreurForgePoe1),
}

/// Gain de l'objet obtenu, en % : DPS (`None` si le build n'en a pas) et EHP.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GainPoe1 {
    pub dps: Option<f64>,
    pub ehp: f64,
}

impl GainPoe1 {
    /// Gain à partir des chiffres de PoB avant / après (DPS, EHP).
    pub fn depuis(dps: (f64, f64), ehp: (f64, f64)) -> GainPoe1 {
        let pct = |(a, b): (f64, f64)| (b / a - 1.0) * 100.0;
        GainPoe1 {
            dps: (dps.0 > 0.0).then(|| pct(dps)),
            ehp: if ehp.0 > 0.0 { pct(ehp) } else { 0.0 },
        }
    }

    pub fn total(&self) -> f64 {
        self.dps.unwrap_or(0.0) + self.ehp
    }
}

/// Un craft proposé (coûts en Chaos).
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CraftProposePoe1 {
    pub mods: Vec<ModVise>,
    pub cout_moyen: f64,
    pub cout_median: Option<f64>,
    pub cout_p90: Option<f64>,
    /// Chance de finir en dépensant au plus le budget (`None` : plan non simulé).
    pub chance_budget: Option<f64>,
    pub gain_dps: Option<f64>,
    pub gain_ehp: f64,
    pub gain: f64,
    pub gain_espere: f64,
    /// Première action conseillée par le plan.
    pub premiere_etape: Option<String>,
    /// Le plan peut retirer des mods de l'objet (Chaos, Annulment, Scouring, Reforge…).
    pub peut_abimer: bool,
    /// Demande de la Forge PoE 1 : « Suivre dans la Forge » la relance telle quelle.
    pub demande: DemandePoe1,
}

/// Réponse pour un emplacement (montants en Chaos).
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PropositionPoe1 {
    pub emplacement: String,
    pub objet: String,
    pub base: String,
    pub ilvl: u32,
    pub ilvl_suppose: bool,
    /// Influence lue sur l'objet porté (« Shaper », « Hunter+Shaper »).
    pub influence: Option<String>,
    pub budget: f64,
    pub crafts: Vec<CraftProposePoe1>,
    pub candidats: usize,
    /// Coût médian du craft le moins cher (même au-delà du budget).
    pub moins_cher: Option<f64>,
    pub atteints: Vec<String>,
    pub hors_base: Vec<String>,
    pub non_reconnus: Vec<String>,
    /// Path of Building n'a pas pu essayer certains objets obtenus : leur gain est compté nul.
    pub gain_inconnu: bool,
}

/// Chance de finir avec `budget` d'après la simulation du plan (même règle que PoE 2).
pub fn chance_budget(sim: &SimulationPoe1, budget: f64) -> f64 {
    let q = &sim.quantiles;
    let budget = budget + budget.abs() * 1e-6;
    if q.is_empty() || budget < q[0] || sim.essais == 0 {
        return 0.0;
    }
    let i = q.partition_point(|&c| c <= budget) - 1;
    let fini = sim.essais as f64 / (sim.essais + sim.interrompus) as f64;
    i as f64 / (q.len() - 1) as f64 * fini
}

/// Influences de l'objet PoB (lignes « Shaper Item »…) que la classe connaît, jointes par `+`.
pub(super) fn influence(o: &ObjetPob, base: &BaseVue) -> Option<String> {
    let mut lues: Vec<String> = o
        .texte
        .lines()
        .filter_map(|l| l.trim().strip_suffix(" Item"))
        .filter(|i| base.influences.iter().any(|b| b == i))
        .map(str::to_string)
        .collect();
    lues.sort_unstable();
    lues.dedup();
    lues.truncate(2);
    (!lues.is_empty()).then(|| lues.join("+"))
}

/// Implicites de l'objet PoB (les `n` lignes qui suivent « Implicits: n »).
pub(super) fn implicites(o: &ObjetPob) -> Vec<String> {
    let lignes: Vec<&str> = o.texte.lines().collect();
    let Some(i) = lignes.iter().position(|l| l.starts_with("Implicits:")) else {
        return Vec::new();
    };
    let n: usize = lignes[i]["Implicits:".len()..].trim().parse().unwrap_or(0);
    lignes[i + 1..]
        .iter()
        .take(n)
        .map(|l| sans_balises(l).to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

/// Ligne PoB sans ses balises de tête (`{crafted}`, `{range:0.5}`…).
fn sans_balises(l: &str) -> &str {
    let mut r = l.trim();
    while let Some(fin) = r.strip_prefix('{').and_then(|x| x.find('}')) {
        r = r[fin + 2..].trim_start();
    }
    r
}

/// Base de la Forge PoE 1 : nom exact (Magique : le nom de base le plus long contenu dans le nom) ;
/// entre bases homonymes, celle dont les implicites sont sur l'objet.
pub(super) fn base_de(o: &ObjetPob, rarete: Rarity) -> Result<BaseVue, ErreurPropositionPoe1> {
    let nom = o.base.clone().or_else(|| o.nom.clone()).unwrap_or_default();
    let mut c: Vec<BaseVue> = bases()?
        .into_iter()
        .filter(|b| b.nom == nom || (rarete == Rarity::Magic && nom.contains(b.nom.as_str())))
        .collect();
    let long = c.iter().map(|b| b.nom.len()).max().unwrap_or(0);
    c.retain(|b| b.nom.len() == long);
    let imp: Vec<String> = implicites(o).iter().map(|l| gabarit(l)).collect();
    c.into_iter()
        .max_by_key(|b| {
            b.implicites
                .iter()
                .filter(|i| imp.contains(&gabarit(i)))
                .count()
        })
        .ok_or(ErreurPropositionPoe1::BaseInconnue(nom))
}

/// Une ligne explicite de l'objet porté : texte résolu, fracturée, artisanale.
struct Ligne {
    texte: String,
    fracture: bool,
    artisanale: bool,
}

/// Texte de copie avancée (Ctrl+Alt+C) de l'objet porté, lu par la Forge PoE 1 comme objet de départ.
/// Un mod d'établi compte comme une place prise de son côté ; un metamod est reconnu par le plan.
#[allow(clippy::too_many_arguments)]
fn texte_depart(
    base: &BaseVue,
    rarete: Rarity,
    ilvl: u32,
    influence: Option<&str>,
    implicites: &[String],
    pool: &AffixPool,
    reconnus: &[Reconnu],
    lignes: &[Ligne],
    inconnues: &[usize],
) -> String {
    let r = match rarete {
        Rarity::Normal => "Normal",
        Rarity::Magic => "Magic",
        Rarity::Rare => "Rare",
    };
    let mut t = format!("Item Class: {}\nRarity: {r}\n", base.classe);
    if rarete == Rarity::Rare {
        t.push_str("Objet porté\n");
    }
    t.push_str(&format!(
        "{}\n--------\nItem Level: {ilvl}\n--------\n",
        base.nom
    ));
    if !implicites.is_empty() {
        for l in implicites {
            t.push_str(&format!("{{ Implicit Modifier }}\n{l} (implicit)\n"));
        }
        t.push_str("--------\n");
    }
    let cote = |s: Slot| match s {
        Slot::Prefix => "Prefix",
        Slot::Suffix => "Suffix",
    };
    let ecrire = |t: &mut String, s: Slot, nom: &str, tier: u8, rang: std::ops::Range<usize>| {
        let artisanal = rang.clone().any(|i| lignes[i].artisanale);
        if artisanal {
            t.push_str(&format!(
                "{{ Master Crafted {} Modifier \"{nom}\" (Rank: 1) }}\n",
                cote(s)
            ));
        } else {
            t.push_str(&format!(
                "{{ {} Modifier \"{nom}\" (Tier: {tier}) }}\n",
                cote(s)
            ));
        }
        for i in rang {
            let l = &lignes[i];
            t.push_str(&l.texte);
            if artisanal {
                t.push_str(" (crafted)");
            } else if l.fracture {
                t.push_str(" (fractured)");
            }
            t.push('\n');
        }
    };
    let mut cotes = (0usize, 0usize);
    for m in reconnus {
        let a = &pool.affixes[m.idx];
        match a.slot {
            Slot::Prefix => cotes.0 += 1,
            Slot::Suffix => cotes.1 += 1,
        }
        ecrire(&mut t, a.slot, &a.name, a.tier, m.lignes.clone());
    }
    // Lignes non reconnues : un mod sans intérêt du côté le moins rempli.
    for &i in inconnues {
        let s = if cotes.0 <= cotes.1 {
            cotes.0 += 1;
            Slot::Prefix
        } else {
            cotes.1 += 1;
            Slot::Suffix
        };
        ecrire(&mut t, s, "?", 1, i..i + 1);
    }
    if let Some(inf) = influence {
        t.push_str("--------\n");
        for i in inf.split('+') {
            t.push_str(&format!("{i} Item\n"));
        }
    }
    t
}

/// Tiers de la même famille permis par le niveau d'objet, tirés au hasard. Les tiers d'Essence et
/// d'établi partagent la numérotation (sans poids) : ils ne comptent que pour un mod qui n'existe pas
/// autrement.
fn paliers<'a>(pool: &'a AffixPool, a: &Affix, ilvl: u32) -> Vec<&'a Affix> {
    let famille = |b: &&Affix| {
        b.group == a.group && b.family_id == a.family_id && u32::from(b.req_ilvl) <= ilvl
    };
    let tires: Vec<&Affix> = pool
        .affixes
        .iter()
        .filter(famille)
        .filter(|b| b.weight > 0)
        .collect();
    if tires.is_empty() {
        pool.affixes.iter().filter(famille).collect()
    } else {
        tires
    }
}

/// Tier le plus faible accepté pour un mod de la cible : celui qui atteint encore [`SEUIL_ATTEINT`]
/// de la valeur de la cible ; sinon le meilleur permis par le niveau d'objet.
pub(super) fn palier_vise<'a>(
    pool: &'a AffixPool,
    a: &Affix,
    valeurs_cible: &[f64],
    ilvl: u32,
) -> Option<&'a Affix> {
    let v = valeurs_cible.first().copied().unwrap_or(0.0);
    let p = paliers(pool, a, ilvl);
    let accepte = |b: &Affix| {
        if v <= 0.0 {
            return b.tier <= a.tier;
        }
        let hi = b
            .text
            .lines()
            .flat_map(bornes)
            .next()
            .map_or(0.0, |(_, hi)| hi);
        hi >= SEUIL_ATTEINT * v
    };
    p.iter()
        .copied()
        .filter(|b| accepte(b))
        .max_by_key(|b| b.tier)
        .or_else(|| p.iter().copied().min_by_key(|b| b.tier))
}

/// Mod de la cible rapproché du pool de la base portée.
struct ModCible {
    texte: String,
    affixe: usize,
    max_tier: u8,
    /// Tier visé (texte de sa borne basse).
    vise: String,
    actuel: Option<usize>,
    atteint: bool,
}

pub(super) fn voulu(a: &Affix, max_tier: u8) -> WantedAffix {
    WantedAffix {
        group: a.group,
        family: a.family_id,
        max_tier,
        nature: Default::default(),
    }
}

/// Le plan peut retirer des mods de l'objet ou le refaire.
fn peut_abimer(plan: &PlanPoe1) -> bool {
    const RISQUES: [&str; 7] = [
        "Chaos Orb",
        "Annulment",
        "Scouring",
        "Alchemy",
        "Essence",
        "Resonator",
        "Reforge",
    ];
    plan.actions
        .iter()
        .any(|u| RISQUES.iter().any(|r| u.action.contains(r)))
}

/// Un candidat dont le plan est fait, avant l'essai dans PoB.
struct Planifie {
    mods: Vec<ModVise>,
    plan: PlanPoe1,
    demande: DemandePoe1,
    texte_apres: String,
}

/// Calcule les crafts proposés pour `emplacement` avec `budget` Chaos, depuis l'objet porté. `prix` :
/// prix des monnaies en Chaos (cote du marché). `essayer` : gain de l'objet obtenu (texte PoB) à cet
/// emplacement, par Path of Building PoE 1 ; `None` si PoB n'a pas pu le calculer.
pub fn proposer(
    actuel: &BuildPob,
    cible: &BuildPob,
    emplacement: &str,
    budget: f64,
    prix: &BTreeMap<String, f64>,
    annuler: &AtomicBool,
    essayer: impl FnMut(&str) -> Option<GainPoe1>,
) -> Result<PropositionPoe1, ErreurPropositionPoe1> {
    let o = actuel
        .objet(emplacement)
        .ok_or(ErreurPropositionPoe1::RienEquipe)?;
    proposer_objet(
        o,
        None,
        cible,
        emplacement,
        budget,
        prix,
        annuler,
        essayer,
        PROPOSES,
    )
}

/// Comme [`proposer`], mais garde tous les crafts retenus (pas seulement les [`PROPOSES`]
/// premiers) : le plan du build choisit parmi eux.
#[allow(clippy::too_many_arguments)]
pub fn proposer_options(
    actuel: &BuildPob,
    cible: &BuildPob,
    emplacement: &str,
    budget: f64,
    prix: &BTreeMap<String, f64>,
    annuler: &AtomicBool,
    essayer: impl FnMut(&str) -> Option<GainPoe1>,
) -> Result<PropositionPoe1, ErreurPropositionPoe1> {
    let o = actuel
        .objet(emplacement)
        .ok_or(ErreurPropositionPoe1::RienEquipe)?;
    proposer_objet(
        o,
        None,
        cible,
        emplacement,
        budget,
        prix,
        annuler,
        essayer,
        usize::MAX,
    )
}

/// Même calcul depuis l'objet copié en jeu (Ctrl+Alt+C, overlay) au lieu de l'objet porté : le plan
/// repart de la copie telle quelle, le gain compare l'objet obtenu à celui porté.
pub fn proposer_copie(
    texte: &str,
    cible: &BuildPob,
    emplacement: &str,
    budget: f64,
    prix: &BTreeMap<String, f64>,
    annuler: &AtomicBool,
    essayer: impl FnMut(&str) -> Option<GainPoe1>,
) -> Result<PropositionPoe1, ErreurPropositionPoe1> {
    let o = objet_pob_copie(texte, emplacement)?;
    proposer_objet(
        &o,
        Some(texte),
        cible,
        emplacement,
        budget,
        prix,
        annuler,
        essayer,
        PROPOSES,
    )
}

/// Objet copié en jeu (copie avancée) réécrit au format de Path of Building : rareté, nom, base,
/// influences, niveau d'objet, implicites puis explicites (balises `{fractured}` / `{crafted}`).
pub fn objet_pob_copie(texte: &str, emplacement: &str) -> Result<ObjetPob, ErreurPropositionPoe1> {
    use crate::parser::{GenreMod, Rarete, parser};
    let objet = parser(texte).map_err(|e| ErreurPropositionPoe1::Copie(e.to_string()))?;
    if !objet.avance {
        return Err(ErreurPropositionPoe1::Copie(
            "copie simple : copie l'objet avec Ctrl+Alt+C".into(),
        ));
    }
    if objet.non_identifie {
        return Err(ErreurPropositionPoe1::NonCraftable("non identifié".into()));
    }
    let rarete = match objet.rarete {
        Rarete::Normal => "NORMAL",
        Rarete::Magique => "MAGIC",
        Rarete::Rare => "RARE",
        Rarete::Unique => "UNIQUE",
        _ => {
            return Err(ErreurPropositionPoe1::NonCraftable(
                "ce n'est pas un équipement".into(),
            ));
        }
    };
    let mut t = format!("Rarity: {rarete}\n");
    if let Some(n) = &objet.nom {
        t.push_str(&format!("{n}\n"));
    }
    t.push_str(&format!("{}\n", objet.base));
    for i in &objet.influences {
        t.push_str(&format!("{i}\n"));
    }
    if let Some(n) = objet.niveau_objet {
        t.push_str(&format!("Item Level: {n}\n"));
    }
    let implicites: Vec<&str> = objet
        .mods_de_genre(GenreMod::Implicite)
        .map(|m| m.texte.as_str())
        .collect();
    t.push_str(&format!("Implicits: {}\n", implicites.len()));
    for l in implicites {
        t.push_str(&format!("{l}\n"));
    }
    for m in &objet.mods {
        let balise = match m.genre {
            GenreMod::Explicite => "",
            GenreMod::Fracture => "{fractured}",
            GenreMod::Artisanal => "{crafted}",
            _ => continue,
        };
        t.push_str(&format!("{balise}{}\n", m.texte));
    }
    if objet.corrompu {
        t.push_str("Corrupted\n");
    }
    if objet.miroir {
        t.push_str("Mirrored\n");
    }
    let base = (objet.rarete != Rarete::Magique || objet.nom.is_some()).then(|| objet.base.clone());
    Ok(ObjetPob {
        emplacement: emplacement.to_string(),
        rarete: Some(rarete.to_string()),
        nom: objet.nom.clone().or_else(|| Some(objet.base.clone())),
        base,
        texte: t,
    })
}

#[allow(clippy::too_many_arguments)]
fn proposer_objet(
    o: &ObjetPob,
    copie: Option<&str>,
    cible: &BuildPob,
    emplacement: &str,
    budget: f64,
    prix: &BTreeMap<String, f64>,
    annuler: &AtomicBool,
    mut essayer: impl FnMut(&str) -> Option<GainPoe1>,
    garder: usize,
) -> Result<PropositionPoe1, ErreurPropositionPoe1> {
    let objet_cible =
        crate::cible::objet_cible(cible, emplacement).ok_or(ErreurPropositionPoe1::PasDeCible)?;
    if let Some(nom) = objet_cible.unique {
        return Err(ErreurPropositionPoe1::CibleUnique(nom));
    }
    let rarete = rarete(o).ok_or_else(|| {
        ErreurPropositionPoe1::NonCraftable(
            o.rarete
                .clone()
                .unwrap_or_else(|| "rareté inconnue".into())
                .to_lowercase(),
        )
    })?;
    let lignes_brutes: Vec<&str> = o.texte.lines().map(str::trim).collect();
    if lignes_brutes.contains(&"Corrupted") {
        return Err(ErreurPropositionPoe1::NonCraftable("corrompu".into()));
    }
    if lignes_brutes.contains(&"Mirrored") {
        return Err(ErreurPropositionPoe1::NonCraftable("objet miroir".into()));
    }
    if prix.len() <= 1 {
        return Err(ErreurPropositionPoe1::SansPrix);
    }
    let base = base_de(o, rarete)?;
    let (ilvl, ilvl_suppose) = match ilvl(o) {
        Some(n) => (n, false),
        None => (ILVL_SUPPOSE, true),
    };
    let influence = influence(o, &base);
    let pb: PoolPoe1 = construire_pool(&base.id, ilvl, influence.as_deref())?;
    let pool = &pb.pool;
    let gabarits: Vec<Vec<String>> = pool
        .affixes
        .iter()
        .map(|a| a.text.lines().map(gabarit).collect())
        .collect();

    // Objet porté.
    let expl: Vec<(usize, String)> = explicites(o);
    let raw: Vec<&str> = lignes_objet(o);
    let lignes: Vec<Ligne> = expl
        .iter()
        .map(|(i, l)| {
            let r = raw.get(*i).copied().unwrap_or_default();
            Ligne {
                texte: l.clone(),
                fracture: r.contains("{fractured}"),
                artisanale: r.contains("{crafted}"),
            }
        })
        .collect();
    let textes: Vec<String> = lignes.iter().map(|l| l.texte.clone()).collect();
    let (reconnus, inconnues) = reconnaitre(pool, &gabarits, &textes);

    // Objet cible.
    let (rc, inconnues_cible) = reconnaitre(pool, &gabarits, &objet_cible.lignes);
    let mut hors_base: Vec<String> = inconnues_cible
        .iter()
        .map(|&i| objet_cible.lignes[i].clone())
        .collect();
    let mut mods_cible: Vec<ModCible> = Vec::new();
    for m in &rc {
        let a = &pool.affixes[m.idx];
        let texte = objet_cible.lignes[m.lignes.clone()].join(" / ");
        let vals: Vec<f64> = objet_cible.lignes[m.lignes.clone()]
            .iter()
            .flat_map(|l| valeurs(l))
            .collect();
        let Some(vise) = palier_vise(pool, a, &vals, ilvl) else {
            hors_base.push(texte);
            continue;
        };
        let max_tier = vise.tier;
        let vise = vise.text.clone();
        if mods_cible
            .iter()
            .any(|c| pool.affixes[c.affixe].group == a.group)
        {
            continue;
        }
        // Mod de l'objet porté de la même famille ; un mod d'établi se refait toujours.
        let actuel = reconnus.iter().position(|r| {
            let b = &pool.affixes[r.idx];
            b.group == a.group && b.family_id == a.family_id
        });
        let atteint = actuel.is_some_and(|k| pool.affixes[reconnus[k].idx].tier <= max_tier);
        mods_cible.push(ModCible {
            texte,
            affixe: m.idx,
            max_tier,
            vise,
            actuel,
            atteint,
        });
    }
    let atteints: Vec<String> = mods_cible
        .iter()
        .filter(|c| c.atteint)
        .map(|c| c.texte.clone())
        .collect();
    let a_faire: Vec<usize> = (0..mods_cible.len())
        .filter(|&k| !mods_cible[k].atteint)
        .collect();
    if a_faire.is_empty() {
        return Err(if mods_cible.is_empty() {
            ErreurPropositionPoe1::RienACrafter
        } else {
            ErreurPropositionPoe1::DejaAtteint
        });
    }

    let imp = implicites(o);
    let depart = match copie {
        Some(t) => t.to_string(),
        None => texte_depart(
            &base,
            rarete,
            ilvl,
            influence.as_deref(),
            &imp,
            pool,
            &reconnus,
            &lignes,
            &inconnues,
        ),
    };
    let gardes: Vec<WantedAffix> = mods_cible
        .iter()
        .filter(|c| c.atteint)
        .map(|c| voulu(&pool.affixes[c.affixe], c.max_tier))
        .collect();

    let mut ensembles: Vec<Vec<usize>> = a_faire.iter().map(|&k| vec![k]).collect();
    for (i, &a) in a_faire.iter().enumerate() {
        for &b in &a_faire[i + 1..] {
            ensembles.push(vec![a, b]);
        }
    }

    // Texte PoB de l'objet porté, lignes numérotées comme `lignes_objet`.
    let toutes: Vec<&str> = o.texte.lines().collect();
    let decalage = toutes
        .iter()
        .position(|l| l.starts_with("Implicits:"))
        .map_or(0, |i| i + 1);

    // Un plan de la Forge PoE 1 par candidat, en parallèle.
    let planifies: Vec<Option<Planifie>> = ensembles
        .par_iter()
        .map(|s| {
            if annuler.load(Ordering::Relaxed) {
                return None;
            }
            let mut voulus = gardes.clone();
            for &k in a_faire.iter().filter(|k| !s.contains(k)) {
                if let Some(j) = mods_cible[k].actuel {
                    let a = &pool.affixes[reconnus[j].idx];
                    voulus.push(voulu(a, a.tier));
                }
            }
            voulus.extend(
                s.iter()
                    .map(|&k| voulu(&pool.affixes[mods_cible[k].affixe], mods_cible[k].max_tier)),
            );
            if voulus.len() > MAX_WANTED {
                return None;
            }
            let demande = DemandePoe1 {
                base_id: base.id.clone(),
                ilvl,
                influence: influence.clone(),
                voulus,
                prix: prix.clone(),
                objet_depart: Some(depart.clone()),
                eldritch: None,
                sans_influence: false,
                brins: 0,
                stock: None,
            };
            let plan = planifier(&demande).ok()?.plan?;
            if !plan.cout_moyen.is_finite() {
                return None;
            }
            let mut retirees: Vec<usize> = Vec::new();
            let mut ajoutees: Vec<String> = Vec::new();
            let mut mods = Vec::new();
            for &k in s {
                let c = &mods_cible[k];
                let min: Vec<String> = c.vise.lines().map(minimum).collect();
                let remplace = c.actuel.map(|j| {
                    let rec = &reconnus[j];
                    retirees.extend(rec.lignes.clone().map(|i| expl[i].0 + decalage));
                    textes[rec.lignes.clone()].join(" / ")
                });
                mods.push(ModVise {
                    cible: c.texte.clone(),
                    minimum: min.join(" / "),
                    remplace,
                });
                ajoutees.extend(min);
            }
            let mut apres: Vec<String> = toutes
                .iter()
                .enumerate()
                .filter(|(i, _)| !retirees.contains(i))
                .map(|(_, l)| (*l).to_string())
                .collect();
            apres.extend(ajoutees);
            Some(Planifie {
                mods,
                plan,
                demande,
                texte_apres: apres.join("\n"),
            })
        })
        .collect();
    if annuler.load(Ordering::Relaxed) {
        return Err(ErreurPropositionPoe1::Interrompu);
    }

    // Gains par Path of Building, à la suite (un seul PoB).
    let mut gain_inconnu = false;
    let mut tous: Vec<CraftProposePoe1> = Vec::new();
    for p in planifies.into_iter().flatten() {
        if annuler.load(Ordering::Relaxed) {
            return Err(ErreurPropositionPoe1::Interrompu);
        }
        let gain = essayer(&p.texte_apres);
        gain_inconnu |= gain.is_none();
        let gain = gain.unwrap_or(GainPoe1 {
            dps: None,
            ehp: 0.0,
        });
        let sim = p.plan.simulation.as_ref();
        let chance_budget = sim.map(|s| chance_budget(s, budget));
        let chance = chance_budget.unwrap_or(if p.plan.cout_moyen <= budget {
            CHANCE_MINIMALE
        } else {
            0.0
        });
        let premiere_etape = p
            .plan
            .etapes
            .iter()
            .find(|e| e.id == p.plan.racine)
            .map(|e| e.action.clone())
            .or_else(|| (!p.plan.depart.is_empty()).then(|| p.plan.depart.clone()));
        let total = gain.total();
        tous.push(CraftProposePoe1 {
            mods: p.mods,
            cout_moyen: p.plan.cout_moyen,
            cout_median: sim.map(|s| s.mediane),
            cout_p90: sim.map(|s| s.p90),
            chance_budget,
            gain_dps: gain.dps,
            gain_ehp: gain.ehp,
            gain: total,
            gain_espere: chance * total,
            premiere_etape,
            peut_abimer: peut_abimer(&p.plan),
            demande: p.demande,
        });
    }
    let candidats = tous.len();
    let moins_cher = tous
        .iter()
        .map(|c| c.cout_median.unwrap_or(c.cout_moyen))
        .min_by(f64::total_cmp);
    let mut crafts: Vec<CraftProposePoe1> = tous
        .into_iter()
        .filter(|c| {
            let ch = c.chance_budget.unwrap_or(if c.cout_moyen <= budget {
                CHANCE_MINIMALE
            } else {
                0.0
            });
            ch >= CHANCE_MINIMALE
        })
        .collect();
    crafts.sort_by(|a, b| {
        b.gain_espere
            .total_cmp(&a.gain_espere)
            .then(b.mods.len().cmp(&a.mods.len()))
            .then(a.cout_moyen.total_cmp(&b.cout_moyen))
    });
    crafts.truncate(garder);

    Ok(PropositionPoe1 {
        emplacement: emplacement.to_string(),
        objet: o.nom.clone().unwrap_or_else(|| base.nom.clone()),
        base: base.nom,
        ilvl,
        ilvl_suppose,
        influence,
        budget,
        crafts,
        candidats,
        moins_cher,
        atteints,
        hors_base,
        non_reconnus: inconnues.iter().map(|&i| textes[i].clone()).collect(),
        gain_inconnu,
    })
}

// ───────────────────────── Sans personnage cible (idée n°7, lot 3) ─────────────────────────

/// Un mod de l'objet porté et ce que coûterait sa perte (PoE 1).
struct ExistantPoe1 {
    /// Rangs dans les lignes explicites de l'objet porté.
    lignes: std::ops::Range<usize>,
    cote: Slot,
    affixe: usize,
    perte: f64,
    fracture: bool,
}

/// Une famille de mods du pool au tier visé (PoE 1).
struct FamillePoe1 {
    affixe: usize,
    moyen: usize,
    remplace: Option<usize>,
}

/// Craft proposé sans personnage cible pour PoE 1 : même démarche que PoE 2
/// ([`crate::forge::proposition::proposer_sans_cible`]). Chaque famille de mods tirable de la base
/// (tiers à poids non nul, niveau d'objet permis) est essayée au tier qui donne 90 % du meilleur, son
/// gain mesuré par Path of Building PoE 1 (`essayer`) ; les [`FAMILLES`] plus rentables sont
/// planifiées seules (au tier visé et au tier « petit budget ») et deux par deux. Un mod porté qui
/// rapporte moins de [`GAIN_MIN`] peut céder sa place quand un côté est plein. Garde au plus
/// `garder` crafts (chance d'au moins une sur deux de finir dans le budget, gain positif).
#[allow(clippy::too_many_arguments)]
pub fn proposer_sans_cible(
    actuel: &BuildPob,
    emplacement: &str,
    budget: f64,
    prix: &BTreeMap<String, f64>,
    annuler: &AtomicBool,
    mut essayer: impl FnMut(&str) -> Option<GainPoe1>,
    garder: usize,
) -> Result<PropositionPoe1, ErreurPropositionPoe1> {
    use crate::forge::proposition::{FAMILLES, GAIN_MIN, SEUIL_PETIT_BUDGET};
    let o = actuel
        .objet(emplacement)
        .ok_or(ErreurPropositionPoe1::RienEquipe)?;
    let rarete = rarete(o).ok_or_else(|| {
        ErreurPropositionPoe1::NonCraftable(
            o.rarete
                .clone()
                .unwrap_or_else(|| "rareté inconnue".into())
                .to_lowercase(),
        )
    })?;
    let lignes_brutes: Vec<&str> = o.texte.lines().map(str::trim).collect();
    if lignes_brutes.contains(&"Corrupted") {
        return Err(ErreurPropositionPoe1::NonCraftable("corrompu".into()));
    }
    if lignes_brutes.contains(&"Mirrored") {
        return Err(ErreurPropositionPoe1::NonCraftable("objet miroir".into()));
    }
    if prix.len() <= 1 {
        return Err(ErreurPropositionPoe1::SansPrix);
    }
    let base = base_de(o, rarete)?;
    let (ilvl, ilvl_suppose) = match ilvl(o) {
        Some(n) => (n, false),
        None => (ILVL_SUPPOSE, true),
    };
    let influence = influence(o, &base);
    let pb: PoolPoe1 = construire_pool(&base.id, ilvl, influence.as_deref())?;
    let pool = &pb.pool;
    let gabarits: Vec<Vec<String>> = pool
        .affixes
        .iter()
        .map(|a| a.text.lines().map(gabarit).collect())
        .collect();
    let cap = usize::from(base.max_par_cote.max(1));

    let expl: Vec<(usize, String)> = explicites(o);
    let raw: Vec<&str> = lignes_objet(o);
    let lignes: Vec<Ligne> = expl
        .iter()
        .map(|(i, l)| {
            let r = raw.get(*i).copied().unwrap_or_default();
            Ligne {
                texte: l.clone(),
                fracture: r.contains("{fractured}"),
                artisanale: r.contains("{crafted}"),
            }
        })
        .collect();
    let textes: Vec<String> = lignes.iter().map(|l| l.texte.clone()).collect();
    let (reconnus, inconnues) = reconnaitre(pool, &gabarits, &textes);

    let toutes: Vec<&str> = o.texte.lines().collect();
    let decalage = toutes
        .iter()
        .position(|l| l.starts_with("Implicits:"))
        .map_or(0, |i| i + 1);
    // Texte PoB après retrait de lignes explicites (rangs) et ajout de lignes.
    let apres = |retirees: &[usize], ajoutees: &[String]| -> String {
        let idx: Vec<usize> = retirees.iter().map(|&i| expl[i].0 + decalage).collect();
        let mut v: Vec<String> = toutes
            .iter()
            .enumerate()
            .filter(|(i, _)| !idx.contains(i))
            .map(|(_, l)| (*l).to_string())
            .collect();
        v.extend(ajoutees.iter().cloned());
        v.join("\n")
    };

    // Mods portés et leur perte (Path of Building, à la suite).
    let mut existants: Vec<ExistantPoe1> = Vec::new();
    for r in &reconnus {
        if annuler.load(Ordering::Relaxed) {
            return Err(ErreurPropositionPoe1::Interrompu);
        }
        let retirees: Vec<usize> = r.lignes.clone().collect();
        let perte = essayer(&apres(&retirees, &[])).map_or(0.0, |g| -g.total());
        existants.push(ExistantPoe1 {
            lignes: r.lignes.clone(),
            cote: pool.affixes[r.idx].slot,
            affixe: r.idx,
            perte,
            fracture: r.lignes.clone().any(|i| lignes[i].fracture),
        });
    }
    // Lignes non reconnues : comptées du côté le moins rempli (comme la copie reconstruite).
    let prefixes = existants.iter().filter(|e| e.cote == Slot::Prefix).count();
    let mut occupes = (prefixes, existants.len() - prefixes);
    for _ in &inconnues {
        if occupes.0 <= occupes.1 {
            occupes.0 += 1;
        } else {
            occupes.1 += 1;
        }
    }
    let occupes_cote = |c: Slot| match c {
        Slot::Prefix => occupes.0,
        Slot::Suffix => occupes.1,
    };
    let garde = |e: &ExistantPoe1| e.fracture || e.perte >= GAIN_MIN;

    // Familles tirables au tier visé (90 % du meilleur permis) et au tier « petit budget » (60 %).
    let mut familles: Vec<FamillePoe1> = Vec::new();
    let mut vues: Vec<(crate::forge::moteur::GroupId, u16)> = Vec::new();
    for a in &pool.affixes {
        if a.weight == 0 || u32::from(a.req_ilvl) > ilvl || vues.contains(&(a.group, a.family_id)) {
            continue;
        }
        vues.push((a.group, a.family_id));
        let tiers: Vec<&Affix> = paliers(pool, a, ilvl)
            .into_iter()
            .filter(|b| b.weight > 0)
            .collect();
        let Some(meilleur) = tiers.iter().copied().min_by_key(|b| b.tier) else {
            continue;
        };
        let lo = meilleur
            .text
            .lines()
            .flat_map(bornes)
            .next()
            .map_or(0.0, |(lo, _)| lo);
        let hi = |b: &Affix| {
            b.text
                .lines()
                .flat_map(bornes)
                .next()
                .map_or(0.0, |(_, hi)| hi)
        };
        let palier = |seuil: f64| {
            tiers
                .iter()
                .copied()
                .filter(|b| lo <= 0.0 || hi(b) >= seuil * lo)
                .max_by_key(|b| b.tier)
        };
        let (Some(vise), Some(moyen)) = (palier(SEUIL_ATTEINT), palier(SEUIL_PETIT_BUDGET)) else {
            continue;
        };
        let idx = |b: &Affix| pool.affixes.iter().position(|x| std::ptr::eq(x, b));
        let (Some(i_vise), Some(i_moyen)) = (idx(vise), idx(moyen)) else {
            continue;
        };
        let remplace = existants.iter().position(|e| {
            let b = &pool.affixes[e.affixe];
            b.group == vise.group || vise.extra_groups.contains(&b.group)
        });
        if let Some(k) = remplace {
            let e = &existants[k];
            let b = &pool.affixes[e.affixe];
            if e.fracture || (b.family_id == vise.family_id && b.tier <= vise.tier) {
                continue;
            }
        }
        let i_moyen = match remplace.map(|k| &pool.affixes[existants[k].affixe]) {
            Some(b) if b.family_id == vise.family_id && b.tier <= moyen.tier => i_vise,
            _ => i_moyen,
        };
        familles.push(FamillePoe1 {
            affixe: i_vise,
            moyen: i_moyen,
            remplace,
        });
    }

    // Candidat : mods visés, objectif de la Forge et texte de l'objet obtenu.
    struct CandidatPoe1 {
        mods: Vec<ModVise>,
        voulus: Vec<WantedAffix>,
        texte_apres: String,
    }
    let construire = |s: &[(&FamillePoe1, usize)]| -> Option<CandidatPoe1> {
        let mut retires: Vec<usize> = s.iter().filter_map(|(f, _)| f.remplace).collect();
        let mut mods: Vec<ModVise> = Vec::new();
        let mut ajoutees: Vec<String> = Vec::new();
        let mut ajoutes_cote = (0usize, 0usize);
        for &(f, idx) in s {
            let a = &pool.affixes[idx];
            let remplace = match f.remplace {
                Some(k) => Some(k),
                None => {
                    let retires_cote = retires
                        .iter()
                        .filter(|&&k| existants[k].cote == a.slot)
                        .count();
                    let ajoutes = match a.slot {
                        Slot::Prefix => ajoutes_cote.0,
                        Slot::Suffix => ajoutes_cote.1,
                    };
                    if occupes_cote(a.slot) + ajoutes - retires_cote < cap {
                        None
                    } else {
                        let k = existants
                            .iter()
                            .enumerate()
                            .filter(|(k, e)| e.cote == a.slot && !retires.contains(k) && !garde(e))
                            .min_by(|x, y| x.1.perte.total_cmp(&y.1.perte))
                            .map(|(k, _)| k)?;
                        retires.push(k);
                        Some(k)
                    }
                }
            };
            if f.remplace.is_none() && remplace.is_none() {
                match a.slot {
                    Slot::Prefix => ajoutes_cote.0 += 1,
                    Slot::Suffix => ajoutes_cote.1 += 1,
                }
            }
            let min: Vec<String> = a.text.lines().map(minimum).collect();
            mods.push(ModVise {
                cible: a.text.replace('\n', " / "),
                minimum: min.join(" / "),
                remplace: remplace.map(|k| textes[existants[k].lignes.clone()].join(" / ")),
            });
            ajoutees.extend(min);
        }
        let mut voulus: Vec<WantedAffix> = s
            .iter()
            .map(|&(_, i)| voulu(&pool.affixes[i], pool.affixes[i].tier))
            .collect();
        let mut gardes: Vec<&ExistantPoe1> = existants
            .iter()
            .enumerate()
            .filter(|(k, e)| !retires.contains(k) && !e.fracture && e.perte >= GAIN_MIN)
            .map(|(_, e)| e)
            .collect();
        gardes.sort_by(|x, y| y.perte.total_cmp(&x.perte));
        voulus.extend(
            gardes
                .iter()
                .map(|e| voulu(&pool.affixes[e.affixe], pool.affixes[e.affixe].tier))
                .take(MAX_WANTED.saturating_sub(s.len())),
        );
        let lignes_retirees: Vec<usize> = retires
            .iter()
            .flat_map(|&k| existants[k].lignes.clone())
            .collect();
        Some(CandidatPoe1 {
            mods,
            voulus,
            texte_apres: apres(&lignes_retirees, &ajoutees),
        })
    };

    // Gain de chaque famille seule (Path of Building, à la suite), puis les plus rentables.
    let mut classees: Vec<(&FamillePoe1, f64)> = Vec::new();
    for f in &familles {
        if annuler.load(Ordering::Relaxed) {
            return Err(ErreurPropositionPoe1::Interrompu);
        }
        let Some(c) = construire(&[(f, f.affixe)]) else {
            continue;
        };
        if let Some(g) = essayer(&c.texte_apres)
            && g.total() >= GAIN_MIN
        {
            classees.push((f, g.total()));
        }
    }
    if classees.is_empty() {
        return Err(ErreurPropositionPoe1::RienACrafter);
    }
    classees.sort_by(|a, b| b.1.total_cmp(&a.1));
    classees.truncate(FAMILLES);
    let retenues: Vec<&FamillePoe1> = classees.iter().map(|(f, _)| *f).collect();
    let mut candidats: Vec<CandidatPoe1> = Vec::new();
    for f in &retenues {
        candidats.extend(construire(&[(f, f.affixe)]));
        if f.moyen != f.affixe {
            candidats.extend(construire(&[(f, f.moyen)]));
        }
    }
    for (i, a) in retenues.iter().enumerate() {
        for b in &retenues[i + 1..] {
            let (x, y) = (&pool.affixes[a.affixe], &pool.affixes[b.affixe]);
            let exclus = x.group == y.group
                || x.extra_groups.contains(&y.group)
                || y.extra_groups.contains(&x.group)
                || (a.remplace.is_some() && a.remplace == b.remplace);
            if !exclus {
                candidats.extend(construire(&[(a, a.moyen), (b, b.moyen)]));
            }
        }
    }

    let imp = implicites(o);
    let depart = texte_depart(
        &base,
        rarete,
        ilvl,
        influence.as_deref(),
        &imp,
        pool,
        &reconnus,
        &lignes,
        &inconnues,
    );
    // Un plan de la Forge PoE 1 par candidat, en parallèle.
    let planifies: Vec<Option<Planifie>> = candidats
        .into_par_iter()
        .map(|c| {
            if annuler.load(Ordering::Relaxed) || c.voulus.is_empty() || c.voulus.len() > MAX_WANTED
            {
                return None;
            }
            let demande = DemandePoe1 {
                base_id: base.id.clone(),
                ilvl,
                influence: influence.clone(),
                voulus: c.voulus,
                prix: prix.clone(),
                objet_depart: Some(depart.clone()),
                eldritch: None,
                sans_influence: false,
                brins: 0,
                stock: None,
            };
            let plan = planifier(&demande).ok()?.plan?;
            plan.cout_moyen.is_finite().then_some(Planifie {
                mods: c.mods,
                plan,
                demande,
                texte_apres: c.texte_apres,
            })
        })
        .collect();
    if annuler.load(Ordering::Relaxed) {
        return Err(ErreurPropositionPoe1::Interrompu);
    }
    let mut gain_inconnu = false;
    let mut tous: Vec<CraftProposePoe1> = Vec::new();
    for p in planifies.into_iter().flatten() {
        if annuler.load(Ordering::Relaxed) {
            return Err(ErreurPropositionPoe1::Interrompu);
        }
        let gain = essayer(&p.texte_apres);
        gain_inconnu |= gain.is_none();
        let gain = gain.unwrap_or(GainPoe1 {
            dps: None,
            ehp: 0.0,
        });
        let sim = p.plan.simulation.as_ref();
        let chance_b = sim.map(|s| chance_budget(s, budget));
        let chance = chance_b.unwrap_or(if p.plan.cout_moyen <= budget {
            CHANCE_MINIMALE
        } else {
            0.0
        });
        let premiere_etape = p
            .plan
            .etapes
            .iter()
            .find(|e| e.id == p.plan.racine)
            .map(|e| e.action.clone())
            .or_else(|| (!p.plan.depart.is_empty()).then(|| p.plan.depart.clone()));
        let total = gain.total();
        tous.push(CraftProposePoe1 {
            mods: p.mods,
            cout_moyen: p.plan.cout_moyen,
            cout_median: sim.map(|s| s.mediane),
            cout_p90: sim.map(|s| s.p90),
            chance_budget: chance_b,
            gain_dps: gain.dps,
            gain_ehp: gain.ehp,
            gain: total,
            gain_espere: chance * total,
            premiere_etape,
            peut_abimer: peut_abimer(&p.plan),
            demande: p.demande,
        });
    }
    let candidats = tous.len();
    let moins_cher = tous
        .iter()
        .map(|c| c.cout_median.unwrap_or(c.cout_moyen))
        .min_by(f64::total_cmp);
    let mut crafts: Vec<CraftProposePoe1> = tous
        .into_iter()
        .filter(|c| {
            let ch = c.chance_budget.unwrap_or(if c.cout_moyen <= budget {
                CHANCE_MINIMALE
            } else {
                0.0
            });
            ch >= CHANCE_MINIMALE && c.gain > 0.0
        })
        .collect();
    crafts.sort_by(|a, b| {
        b.gain_espere
            .total_cmp(&a.gain_espere)
            .then(b.mods.len().cmp(&a.mods.len()))
            .then(a.cout_moyen.total_cmp(&b.cout_moyen))
    });
    crafts.truncate(garder);
    Ok(PropositionPoe1 {
        emplacement: emplacement.to_string(),
        objet: o.nom.clone().unwrap_or_else(|| base.nom.clone()),
        base: base.nom,
        ilvl,
        ilvl_suppose,
        influence,
        budget,
        crafts,
        candidats,
        moins_cher,
        atteints: vec![],
        hors_base: vec![],
        non_reconnus: inconnues.iter().map(|&i| textes[i].clone()).collect(),
        gain_inconnu,
    })
}

/// Objets portés (normaux, magiques ou rares, ni corrompus ni miroirs) dont la base est dans la
/// Forge PoE 1 : les emplacements que la répartition d'un budget sait reprendre.
pub fn emplacements_craftables(
    actuel: &BuildPob,
) -> Vec<crate::forge::proposition::EmplacementCraftable> {
    let mut v: Vec<_> = actuel
        .objets
        .iter()
        .filter(|o| {
            !o.texte
                .lines()
                .any(|l| matches!(l.trim(), "Corrupted" | "Mirrored"))
        })
        .filter_map(|o| {
            let r = rarete(o)?;
            let base = base_de(o, r).ok()?;
            Some(crate::forge::proposition::EmplacementCraftable {
                emplacement: o.emplacement.clone(),
                objet: o.nom.clone().unwrap_or_else(|| base.nom.clone()),
                classe: base.classe.clone(),
                base: base.nom,
            })
        })
        .collect();
    v.sort_by_key(|e| {
        crate::forge::reforge::ORDRE
            .iter()
            .position(|x| *x == e.emplacement)
            .unwrap_or(usize::MAX)
    });
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pob;

    fn build(casque: &str) -> BuildPob {
        let xml = format!(
            r#"<PathOfBuilding><Build level="90" className="Marauder" ascendClassName="None" mainSocketGroup="1"><PlayerStat stat="Life" value="4000"/></Build>
<Skills activeSkillSet="1"><SkillSet id="1"><Skill enabled="true"><Gem nameSpec="Cyclone" skillId="Cyclone" level="20"/></Skill></SkillSet></Skills>
<Items activeItemSet="1"><Item id="1">{casque}</Item><ItemSet id="1"><Slot name="Helmet" itemId="1"/></ItemSet></Items></PathOfBuilding>"#
        );
        pob::importer_poe1(&pob::encoder(&xml)).unwrap()
    }

    const ACTUEL: &str = "Rarity: RARE\nGrim Veil\nEternal Burgonet\nItem Level: 84\nImplicits: 0\n+75 to maximum Life\n+32% to Fire Resistance\n{crafted}+20% to Chaos Resistance\n";
    const CIBLE: &str = "Rarity: RARE\nDread Crown\nEternal Burgonet\nItem Level: 84\nImplicits: 0\n+95 to maximum Life\n+44% to Fire Resistance\n+44% to Cold Resistance\n";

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

    #[test]
    fn copie_reconstruite_lue_par_la_forge() {
        let a = build(ACTUEL);
        let o = a.objet("Helmet").unwrap();
        let base = base_de(o, Rarity::Rare).unwrap();
        let pb = construire_pool(&base.id, 84, None).unwrap();
        let g: Vec<Vec<String>> = pb
            .pool
            .affixes
            .iter()
            .map(|a| a.text.lines().map(gabarit).collect())
            .collect();
        let lignes: Vec<Ligne> = [
            ("+75 to maximum Life", false, false),
            ("+32% to Fire Resistance", true, false),
            ("+20% to Chaos Resistance", false, true),
            ("Truc inconnu", false, false),
        ]
        .into_iter()
        .map(|(t, f, c)| Ligne {
            texte: t.into(),
            fracture: f,
            artisanale: c,
        })
        .collect();
        let textes: Vec<String> = lignes.iter().map(|l| l.texte.clone()).collect();
        let (r, inconnues) = reconnaitre(&pb.pool, &g, &textes);
        assert_eq!(r.len(), 3, "{inconnues:?}");
        let t = texte_depart(
            &base,
            Rarity::Rare,
            84,
            Some("Shaper"),
            &[],
            &pb.pool,
            &r,
            &lignes,
            &inconnues,
        );
        let lu = super::super::analyser_objet(&t).unwrap();
        assert_eq!(lu.base_id, base.id, "{t}");
        assert_eq!(lu.influence.as_deref(), Some("Shaper"));
        assert_eq!(lu.mods.len(), 4, "{t}");
        assert!(lu.mods[0].reconnu && !lu.mods[0].fracture, "{:?}", lu.mods);
        assert!(lu.mods[1].reconnu && lu.mods[1].fracture);
        // Mod d'établi et ligne inconnue : une place prise, pas un mod reconnu.
        assert!(!lu.mods[2].reconnu && !lu.mods[3].reconnu);
    }

    #[test]
    fn propose_des_crafts_vers_la_cible() {
        let t0 = std::time::Instant::now();
        let mut essais = Vec::new();
        let p = proposer(
            &build(ACTUEL),
            &build(CIBLE),
            "Helmet",
            300.0,
            &prix(),
            &AtomicBool::new(false),
            |t| {
                essais.push(t.to_string());
                // Faux PoB : chaque ligne de vie ou de résistance vaut un peu.
                let n = t
                    .lines()
                    .filter(|l| l.contains("Life") || l.contains("Resist"))
                    .count();
                Some(GainPoe1 {
                    dps: None,
                    ehp: n as f64,
                })
            },
        )
        .unwrap();
        eprintln!(
            "{:.1} s, {} candidats",
            t0.elapsed().as_secs_f64(),
            p.candidats
        );
        for c in &p.crafts {
            eprintln!(
                "{:?} coût {:.1} chance {:?} {:?} abîme {}",
                c.mods.iter().map(|m| &m.minimum).collect::<Vec<_>>(),
                c.cout_moyen,
                c.chance_budget,
                c.premiere_etape,
                c.peut_abimer
            );
        }
        assert_eq!(p.base, "Eternal Burgonet");
        assert!(p.atteints.is_empty(), "{:?}", p.atteints);
        assert!(p.hors_base.is_empty(), "{:?}", p.hors_base);
        assert!(p.non_reconnus.is_empty(), "{:?}", p.non_reconnus);
        // Vie et feu plus faibles, froid manquant : 3 seuls + 3 paires.
        assert_eq!(p.candidats, 6);
        assert_eq!(essais.len(), 6);
        // L'objet essayé garde l'en-tête PoB et remplace la ligne de vie.
        let e = &essais[0];
        assert!(e.starts_with("Rarity: RARE\nGrim Veil"), "{e}");
        assert!(e.contains("{crafted}+20% to Chaos Resistance"), "{e}");
        assert!(!p.crafts.is_empty() && p.crafts.len() <= PROPOSES);
        for c in &p.crafts {
            assert!(c.chance_budget.unwrap() >= CHANCE_MINIMALE);
            assert_eq!(c.demande.base_id, p.crafts[0].demande.base_id);
        }
        assert!(
            p.crafts
                .windows(2)
                .all(|w| w[0].gain_espere >= w[1].gain_espere)
        );
    }

    const COPIE: &str = r#"Item Class: Helmets
Rarity: Rare
Grim Veil
Eternal Burgonet
--------
Armour: 400
--------
Item Level: 84
--------
{ Prefix Modifier "Robust" (Tier: 5) — Life }
+75(70-84) to maximum Life
{ Suffix Modifier "of the Furnace" (Tier: 5) — Elemental, Fire, Resistance }
+32(30-35)% to Fire Resistance (fractured)
--------
Shaper Item
"#;

    #[test]
    fn depuis_la_copie_en_jeu() {
        let o = objet_pob_copie(COPIE, "Helmet").unwrap();
        assert_eq!(o.base.as_deref(), Some("Eternal Burgonet"));
        assert!(
            o.texte
                .contains("Shaper Item\nItem Level: 84\nImplicits: 0\n"),
            "{}",
            o.texte
        );
        assert!(
            o.texte.contains("{fractured}+32% to Fire Resistance"),
            "{}",
            o.texte
        );
        let mut essais = 0;
        let p = proposer_copie(
            COPIE,
            &build(CIBLE),
            "Helmet",
            300.0,
            &prix(),
            &AtomicBool::new(false),
            |t| {
                essais += 1;
                assert!(t.contains("{fractured}+32% to Fire Resistance"), "{t}");
                Some(GainPoe1 {
                    dps: None,
                    ehp: 1.0,
                })
            },
        )
        .unwrap();
        assert_eq!(p.influence.as_deref(), Some("Shaper"));
        assert!(p.candidats > 0 && essais == p.candidats);
        // Le feu, fracturé, ne se remplace pas : aucun craft ne le vise.
        for c in &p.crafts {
            assert!(
                c.mods.iter().all(|m| !m.cible.contains("Fire")),
                "{:?}",
                c.mods
            );
            assert_eq!(c.demande.objet_depart.as_deref(), Some(COPIE));
        }
        assert!(matches!(
            proposer_copie(
                "Rarity: Rare\nX\nEternal Burgonet\n--------\n+75 to maximum Life\n",
                &build(CIBLE),
                "Helmet",
                300.0,
                &prix(),
                &AtomicBool::new(false),
                |_| None
            ),
            Err(ErreurPropositionPoe1::Copie(_))
        ));
    }

    #[test]
    fn cas_refuses() {
        let r = |a: &str, c: &str, slot: &str, prix: &BTreeMap<String, f64>| {
            proposer(
                &build(a),
                &build(c),
                slot,
                100.0,
                prix,
                &AtomicBool::new(false),
                |_| None,
            )
        };
        let unique =
            "Rarity: UNIQUE\nAbyssus\nEternal Burgonet\nImplicits: 0\n+30 to maximum Life\n";
        assert!(matches!(
            r(ACTUEL, unique, "Helmet", &prix()),
            Err(ErreurPropositionPoe1::CibleUnique(_))
        ));
        assert!(matches!(
            r(ACTUEL, ACTUEL, "Helmet", &prix()),
            Err(ErreurPropositionPoe1::DejaAtteint)
        ));
        assert!(matches!(
            r(ACTUEL, CIBLE, "Gloves", &prix()),
            Err(ErreurPropositionPoe1::RienEquipe)
        ));
        assert!(matches!(
            r(ACTUEL, CIBLE, "Helmet", &BTreeMap::new()),
            Err(ErreurPropositionPoe1::SansPrix)
        ));
        let corrompu = format!("{ACTUEL}Corrupted\n");
        assert!(matches!(
            r(&corrompu, CIBLE, "Helmet", &prix()),
            Err(ErreurPropositionPoe1::NonCraftable(_))
        ));
    }

    #[test]
    fn chance_dans_le_budget() {
        let sim = SimulationPoe1 {
            essais: 90,
            interrompus: 10,
            moyenne: 50.0,
            mediane: 50.0,
            p90: 90.0,
            p99: 99.0,
            quantiles: (0..=100).map(f64::from).collect(),
        };
        assert!((chance_budget(&sim, 50.0) - 0.45).abs() < 1e-9);
        assert_eq!(chance_budget(&sim, -1.0), 0.0);
        assert!((chance_budget(&sim, 1000.0) - 0.9).abs() < 1e-9);
        let g = GainPoe1::depuis((100.0, 110.0), (1000.0, 1050.0));
        assert!((g.total() - 15.0).abs() < 1e-9);
        assert_eq!(GainPoe1::depuis((0.0, 10.0), (0.0, 1.0)).dps, None);
    }
}
