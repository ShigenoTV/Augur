//! Craft proposé selon budget (Copilot, idée de Max du 08/12/2026, lot 1 : PoE 2).
//!
//! Pour un emplacement et un budget, Augur part de l'objet porté (personnage
//! actuel importé de Path of Building) et vise l'objet du même emplacement dans
//! le personnage cible. Les candidats sont les mods de la cible qui manquent à
//! l'objet ou y sont plus faibles, pris un par un ou deux par deux. Pour chacun :
//!
//! 1. l'objectif Forge = les mods de la cible déjà atteints (à garder) + le ou
//!    les mods visés, chacun au palier qui donne au moins [`SEUIL_ATTEINT`] de
//!    la valeur de la cible (ou au meilleur palier permis par le niveau d'objet) ;
//! 2. le plan optimal du solveur de Forge depuis l'objet porté (texte de copie
//!    avancée reconstruit à partir des mods reconnus) : coût moyen, chance de
//!    finir dans le budget ;
//! 3. le gain : DPS et EHP recalculés par le moteur d'Augur avec l'objet obtenu
//!    (borne basse du palier visé), 1 % de DPS valant 1 % d'EHP comme pour la
//!    recherche d'upgrades.
//!
//! Classement : gain espéré (chance de finir dans le budget × gain), puis nombre
//! de mods de la cible gagnés, puis coût. Un craft dont la chance de finir dans
//! le budget est sous [`CHANCE_MINIMALE`] est écarté.

use super::atelier::{self, DemandePlan, ErreurAtelier};
use super::moteur::{Affix, AffixPool, Rarity, Slot};
use super::objectif::{MAX_WANTED, WantedAffix};
use super::prix::TablePrix;
use super::solveur::CraftNode;
use super::suivi::gabarit;
use crate::cible::{SEUIL_ATTEINT, explicites};
use crate::comparaison::{self, lignes_objet};
use crate::pob::{BuildPob, ObjetPob};
use rayon::prelude::*;
use regex::Regex;
use serde::Serialize;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use thiserror::Error;

/// Chance minimale de finir dans le budget pour qu'un craft soit proposé.
pub const CHANCE_MINIMALE: f64 = 0.5;
/// Crafts proposés au plus.
pub const PROPOSES: usize = 3;
/// Crafts simulés par candidat (chance de finir dans le budget, à 0,5 % près des quantiles) : un
/// quart de la Forge, pour comparer une vingtaine de plans en quelques secondes.
pub const ESSAIS: u64 = 1_000;
/// Niveau d'objet supposé quand l'export de Path of Building ne le donne pas.
pub const ILVL_SUPPOSE: u32 = 82;

#[derive(Debug, Error)]
pub enum ErreurProposition {
    #[error("rien d'équipé à cet emplacement dans le personnage actuel")]
    RienEquipe,
    #[error("le personnage cible n'a pas d'objet à cet emplacement")]
    PasDeCible,
    #[error("la cible porte un unique ({0}) : il s'achète, il ne se crafte pas")]
    CibleUnique(String),
    #[error("l'objet porté ne se crafte pas ({0})")]
    NonCraftable(String),
    #[error("base « {0} » inconnue de Forge (ou sans poids connus)")]
    BaseInconnue(String),
    #[error("l'objet porté a déjà tous les mods de la cible")]
    DejaAtteint,
    #[error("aucun mod de la cible ne se crafte sur cette base")]
    RienACrafter,
    #[error("calcul interrompu")]
    Interrompu,
    #[error(transparent)]
    Atelier(#[from] ErreurAtelier),
}

/// Un mod que le craft ajoute (ou améliore).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModVise {
    /// Mod de la cible.
    pub cible: String,
    /// Valeur minimale obtenue (borne basse du palier le plus faible accepté).
    pub minimum: String,
    /// Ligne actuelle remplacée (mod plus faible), sinon `None` (mod ajouté).
    pub remplace: Option<String>,
}

/// Un craft proposé.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CraftPropose {
    pub mods: Vec<ModVise>,
    /// Coût moyen du plan (Exalted), hors objet porté.
    pub cout_moyen: f64,
    pub cout_median: Option<f64>,
    /// Neuf fois sur dix, le craft coûte au plus…
    pub cout_p90: Option<f64>,
    /// Chance de finir en dépensant au plus le budget (`None` : non simulée).
    pub chance_budget: Option<f64>,
    pub gain_dps: Option<f64>,
    pub gain_ehp: f64,
    /// Gain total en % (DPS + EHP).
    pub gain: f64,
    /// Chance de finir × gain.
    pub gain_espere: f64,
    /// Première action conseillée par le plan.
    pub premiere_etape: Option<String>,
    /// Le plan peut retirer des mods de l'objet (Chaos, Annulment) ou repartir d'une base neuve.
    pub peut_abimer: bool,
    /// Demande Forge du plan : « Suivre dans la Forge » la relance telle quelle.
    pub demande: DemandePlan,
}

/// Réponse pour un emplacement.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Proposition {
    pub emplacement: String,
    pub objet: String,
    pub base: String,
    pub ilvl: u32,
    /// Niveau d'objet absent de l'export : [`ILVL_SUPPOSE`].
    pub ilvl_suppose: bool,
    pub budget: f64,
    pub crafts: Vec<CraftPropose>,
    /// Candidats calculés.
    pub candidats: usize,
    /// Coût médian du craft le moins cher (même s'il dépasse le budget), pour dire quel budget il faut.
    pub moins_cher: Option<f64>,
    /// Mods de la cible déjà atteints par l'objet porté.
    pub atteints: Vec<String>,
    /// Mods de la cible impossibles sur cette base (ou non reconnus).
    pub hors_base: Vec<String>,
    /// Lignes de l'objet porté non reconnues (comptées comme des mods sans intérêt).
    pub non_reconnus: Vec<String>,
    /// DPS calculé par le moteur (sinon seul l'EHP compte).
    pub dps_calcule: bool,
    pub approximatif: bool,
}

// ───────────────────────── Reconnaissance des mods ─────────────────────────

fn re_bornes() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(r"\((-?\d+(?:\.\d+)?)-(-?\d+(?:\.\d+)?)\)|(\d+(?:\.\d+)?)").expect("regex")
    })
}

fn re_valeur() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"\d+(?:\.\d+)?").expect("regex"))
}

/// Bornes de chaque nombre d'une ligne d'affixe (« +(40-49) to maximum Life » → [(40, 49)]).
pub(super) fn bornes(texte: &str) -> Vec<(f64, f64)> {
    let n = |m: Option<regex::Match>| m.and_then(|m| m.as_str().parse::<f64>().ok());
    re_bornes()
        .captures_iter(texte)
        .filter_map(|c| match (n(c.get(1)), n(c.get(2)), n(c.get(3))) {
            (Some(a), Some(b), _) => Some((a.min(b), a.max(b))),
            (_, _, Some(x)) => Some((x, x)),
            _ => None,
        })
        .collect()
}

pub(super) fn valeurs(ligne: &str) -> Vec<f64> {
    re_valeur()
        .find_iter(ligne)
        .filter_map(|m| m.as_str().parse().ok())
        .collect()
}

/// Ligne d'affixe à sa borne basse (« +(40-49) to maximum Life » → « +40 to maximum Life »).
pub(super) fn minimum(texte: &str) -> String {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"\((-?\d+(?:\.\d+)?)-(-?\d+(?:\.\d+)?)\)").expect("regex"))
        .replace_all(texte, "$1")
        .into_owned()
}

/// Un mod de l'objet rapproché d'un affixe du pool.
#[derive(Clone, Debug)]
pub(super) struct Reconnu {
    pub(super) idx: usize,
    /// Rangs des lignes dans la liste des explicites.
    pub(super) lignes: std::ops::Range<usize>,
}

/// Rapproche les lignes explicites d'un objet des affixes du pool : texte sans nombres identique
/// (mods sur plusieurs lignes d'abord), puis palier dont les plages contiennent les valeurs (le plus
/// proche sinon). Renvoie les mods reconnus et les rangs des lignes non reconnues.
pub(super) fn reconnaitre(
    pool: &AffixPool,
    gabarits: &[Vec<String>],
    lignes: &[String],
) -> (Vec<Reconnu>, Vec<usize>) {
    let g: Vec<String> = lignes.iter().map(|l| gabarit(l)).collect();
    let mut reconnus = Vec::new();
    let mut inconnues = Vec::new();
    let mut i = 0;
    'lignes: while i < lignes.len() {
        for n in (1..=3usize).rev() {
            if i + n > lignes.len() {
                continue;
            }
            let vals: Vec<f64> = lignes[i..i + n].iter().flat_map(|l| valeurs(l)).collect();
            let meilleur = pool
                .affixes
                .iter()
                .enumerate()
                .filter(|(k, _)| gabarits[*k].len() == n && gabarits[*k][..] == g[i..i + n])
                .map(|(k, a)| {
                    let b: Vec<(f64, f64)> = a.text.lines().flat_map(bornes).collect();
                    let ecart: f64 = if b.len() == vals.len() {
                        b.iter()
                            .zip(&vals)
                            .map(|((lo, hi), v)| (lo - v).max(v - hi).max(0.0) / hi.abs().max(1.0))
                            .sum()
                    } else {
                        f64::MAX / 4.0
                    };
                    (k, a, ecart)
                })
                .min_by(|x, y| {
                    x.2.total_cmp(&y.2)
                        .then(x.1.desecrated.cmp(&y.1.desecrated))
                        .then(x.1.tier.cmp(&y.1.tier))
                });
            if let Some((k, _, _)) = meilleur {
                reconnus.push(Reconnu {
                    idx: k,
                    lignes: i..i + n,
                });
                i += n;
                continue 'lignes;
            }
        }
        inconnues.push(i);
        i += 1;
    }
    (reconnus, inconnues)
}

/// Paliers de la même famille d'affixe, permis par le niveau d'objet.
pub(super) fn paliers<'a>(
    pool: &'a AffixPool,
    a: &Affix,
    ilvl: u32,
) -> impl Iterator<Item = &'a Affix> {
    let (g, f) = (a.group, a.family_id);
    pool.affixes.iter().filter(move |b| {
        b.group == g && b.family_id == f && u32::from(b.req_ilvl) <= ilvl && !b.desecrated
    })
}

/// Palier le plus faible accepté pour un mod de la cible : celui qui atteint encore
/// [`SEUIL_ATTEINT`] de la valeur de la cible ; si aucun palier permis ne l'atteint, le meilleur.
pub(super) fn palier_vise(
    pool: &AffixPool,
    a: &Affix,
    valeurs_cible: &[f64],
    ilvl: u32,
) -> Option<u8> {
    let v = valeurs_cible.first().copied().unwrap_or(0.0);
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
    paliers(pool, a, ilvl)
        .filter(|b| accepte(b))
        .map(|b| b.tier)
        .max()
        .or_else(|| paliers(pool, a, ilvl).map(|b| b.tier).min())
}

// ───────────────────────── Proposition ─────────────────────────

/// Mod de la cible, rapproché du pool de la base portée.
struct ModCible {
    texte: String,
    affixe: usize,
    max_tier: u8,
    /// Mod de l'objet porté de la même famille (rang dans les reconnus), s'il y en a un.
    actuel: Option<usize>,
    atteint: bool,
}

pub(super) fn rarete(o: &ObjetPob) -> Option<Rarity> {
    match o.rarete.as_deref()? {
        "NORMAL" => Some(Rarity::Normal),
        "MAGIC" => Some(Rarity::Magic),
        "RARE" => Some(Rarity::Rare),
        _ => None,
    }
}

pub(super) fn ilvl(o: &ObjetPob) -> Option<u32> {
    o.texte
        .lines()
        .find_map(|l| l.trim().strip_prefix("Item Level:"))
        .and_then(|v| v.trim().parse().ok())
        .filter(|n| (1..=100).contains(n))
}

/// Texte de copie avancée (Ctrl+Alt+C) de l'objet porté, pour repartir de lui dans Forge.
pub(super) fn texte_depart(
    base: &atelier::BaseForge,
    rarete: Rarity,
    ilvl: u32,
    pool: &AffixPool,
    reconnus: &[Reconnu],
    explicites: &[(String, bool)],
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
    let cote = |s: Slot| match s {
        Slot::Prefix => "Prefix",
        Slot::Suffix => "Suffix",
    };
    for m in reconnus {
        let a = &pool.affixes[m.idx];
        let d = if a.desecrated { "Desecrated " } else { "" };
        t.push_str(&format!(
            "{{ {d}{} Modifier \"{}\" (Tier: {}) }}\n",
            cote(a.slot),
            a.name,
            a.tier
        ));
        for i in m.lignes.clone() {
            let (ligne, fracture) = &explicites[i];
            t.push_str(ligne);
            // Mod fracturé (« {fractured} » dans PoB) : la copie du jeu le marque ainsi.
            if *fracture {
                t.push_str(" (fractured)");
            }
            t.push('\n');
        }
    }
    // Lignes non reconnues : un mod sans intérêt du côté le moins rempli.
    let prefixes = reconnus
        .iter()
        .filter(|m| pool.affixes[m.idx].slot == Slot::Prefix)
        .count();
    let mut cotes = (prefixes, reconnus.len() - prefixes);
    for &i in inconnues {
        let s = if cotes.0 <= cotes.1 {
            cotes.0 += 1;
            Slot::Prefix
        } else {
            cotes.1 += 1;
            Slot::Suffix
        };
        t.push_str(&format!(
            "{{ {} Modifier \"?\" (Tier: 1) }}\n{}\n",
            cote(s),
            explicites[i].0
        ));
    }
    t
}

/// Calcule les crafts proposés pour l'emplacement `emplacement` avec `budget` Exalted.
pub fn proposer(
    actuel: &BuildPob,
    cible: &BuildPob,
    emplacement: &str,
    budget: f64,
    table: &TablePrix,
    annuler: &AtomicBool,
) -> Result<Proposition, ErreurProposition> {
    let o = actuel
        .objet(emplacement)
        .ok_or(ErreurProposition::RienEquipe)?;
    let objet_cible =
        crate::cible::objet_cible(cible, emplacement).ok_or(ErreurProposition::PasDeCible)?;
    if let Some(nom) = objet_cible.unique {
        return Err(ErreurProposition::CibleUnique(nom));
    }
    let rarete = rarete(o).ok_or_else(|| {
        ErreurProposition::NonCraftable(
            o.rarete
                .clone()
                .unwrap_or_else(|| "rareté inconnue".into())
                .to_lowercase(),
        )
    })?;
    if o.texte.lines().any(|l| l.trim() == "Corrupted") {
        return Err(ErreurProposition::NonCraftable("corrompu".into()));
    }
    let nom_base = o.base.clone().or_else(|| o.nom.clone()).unwrap_or_default();
    let base = atelier::bases()?
        .into_iter()
        .filter(|b| {
            b.nom == nom_base || (rarete == Rarity::Magic && nom_base.contains(b.nom.as_str()))
        })
        .max_by_key(|b| b.nom.len())
        .ok_or_else(|| ErreurProposition::BaseInconnue(nom_base.clone()))?;
    let (ilvl, ilvl_suppose) = match ilvl(o) {
        Some(n) => (n, false),
        None => (ILVL_SUPPOSE, true),
    };
    let (_, pb) = atelier::pool(&base.id, ilvl)?;
    let pool = &pb.pool;
    let gabarits: Vec<Vec<String>> = pool
        .affixes
        .iter()
        .map(|a| a.text.lines().map(gabarit).collect())
        .collect();

    // Objet porté.
    let expl: Vec<(usize, String)> = explicites(o);
    let lignes: Vec<String> = expl.iter().map(|(_, l)| l.clone()).collect();
    let (reconnus, inconnues) = reconnaitre(pool, &gabarits, &lignes);

    // Objet cible, rapproché du pool de la base portée.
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
        let Some(max_tier) = palier_vise(pool, a, &vals, ilvl) else {
            hors_base.push(texte);
            continue;
        };
        if mods_cible.iter().any(|c| {
            let b = &pool.affixes[c.affixe];
            b.group == a.group
        }) {
            continue;
        }
        let actuel = reconnus.iter().position(|r| {
            let b = &pool.affixes[r.idx];
            b.group == a.group && b.family_id == a.family_id
        });
        let atteint = actuel.is_some_and(|k| pool.affixes[reconnus[k].idx].tier <= max_tier);
        mods_cible.push(ModCible {
            texte,
            affixe: m.idx,
            max_tier,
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
            ErreurProposition::RienACrafter
        } else {
            ErreurProposition::DejaAtteint
        });
    }

    let raw: Vec<&str> = lignes_objet(o);
    let marquees: Vec<(String, bool)> = expl
        .iter()
        .map(|(i, l)| {
            let f = raw.get(*i).is_some_and(|r| r.contains("{fractured}"));
            (l.clone(), f)
        })
        .collect();
    let depart = texte_depart(&base, rarete, ilvl, pool, &reconnus, &marquees, &inconnues);
    let gardes: Vec<WantedAffix> = mods_cible
        .iter()
        .filter(|c| c.atteint)
        .map(|c| wanted(pool, c))
        .collect();

    // Candidats : chaque mod à faire seul, puis deux par deux.
    let mut ensembles: Vec<Vec<usize>> = a_faire.iter().map(|&k| vec![k]).collect();
    for (i, &a) in a_faire.iter().enumerate() {
        for &b in &a_faire[i + 1..] {
            ensembles.push(vec![a, b]);
        }
    }

    let dps_calcule = comparaison::competence_comparee(actuel).is_some_and(|(_, _, s)| s);
    let mut approximatif = !inconnues.is_empty() || ilvl_suppose;
    // Un plan Forge par candidat, en parallèle (le solveur est mono-fil, sa vérification déjà parallèle).
    let resultats: Vec<Option<(CraftPropose, bool)>> = ensembles
        .par_iter()
        .map(|s| {
            if annuler.load(Ordering::Relaxed) {
                return None;
            }
            // Mods à garder : ceux déjà atteints, et les plus faibles non visés à leur palier actuel
            // (le plan ne doit pas les perdre).
            let mut voulus = gardes.clone();
            for &k in a_faire.iter().filter(|k| !s.contains(k)) {
                if let Some(j) = mods_cible[k].actuel {
                    let a = &pool.affixes[reconnus[j].idx];
                    voulus.push(WantedAffix {
                        group: a.group,
                        family: a.family_id,
                        max_tier: a.tier,
                        nature: Default::default(),
                    });
                }
            }
            voulus.extend(s.iter().map(|&k| wanted(pool, &mods_cible[k])));
            if voulus.len() > MAX_WANTED {
                return None;
            }
            let demande = DemandePlan {
                base_id: base.id.clone(),
                ilvl,
                voulus,
                exclues: vec![],
                objet_depart: Some(depart.clone()),
            };
            // Objectif inatteignable (trop de mods d'un côté…) : candidat écarté.
            let Ok((r, _)) = atelier::planifier_avec(&demande, table, annuler, ESSAIS) else {
                return None;
            };
            if !r.plan.expected_cost.is_finite() {
                return None;
            }
            // Mods visés et lignes de l'objet obtenu.
            let mut retirees: Vec<usize> = Vec::new();
            let mut ajoutees: Vec<String> = Vec::new();
            let mut mods = Vec::new();
            for &k in s {
                let c = &mods_cible[k];
                let a = &pool.affixes[c.affixe];
                let palier = paliers(pool, a, ilvl)
                    .find(|b| b.tier == c.max_tier)
                    .unwrap_or(a);
                let min: Vec<String> = palier.text.lines().map(minimum).collect();
                let remplace = c.actuel.map(|j| {
                    let rec = &reconnus[j];
                    retirees.extend(rec.lignes.clone().map(|i| expl[i].0));
                    lignes[rec.lignes.clone()].join(" / ")
                });
                mods.push(ModVise {
                    cible: c.texte.clone(),
                    minimum: min.join(" / "),
                    remplace,
                });
                ajoutees.extend(min);
            }
            let apres: Vec<String> = raw
                .iter()
                .enumerate()
                .filter(|(i, _)| !retirees.contains(i))
                .map(|(_, l)| (*l).to_string())
                .chain(ajoutees)
                .collect();
            let gain = comparaison::amelioration(actuel, emplacement, &apres).ok();
            let gain_approximatif = gain.as_ref().is_some_and(|g| g.approximatif);
            let mc = r.plan.mc.as_ref();
            let chance_budget = mc.map(|m| m.success_probability(budget));
            let (gain_dps, gain_ehp, total) = gain
                .as_ref()
                .map_or((None, 0.0, 0.0), |g| (g.gain_dps(), g.gain_ehp(), g.gain()));
            let chance = chance_budget.unwrap_or(if r.plan.expected_cost <= budget {
                0.5
            } else {
                0.0
            });
            let premiere_etape = match r.plan.nodes.get(&r.plan.root_id) {
                Some(CraftNode::Action(n)) => Some(n.action.label.clone()),
                _ => None,
            };
            let peut_abimer = r.plan.nodes.values().any(|n| match n {
                CraftNode::Action(n) => {
                    n.action.is_abandon
                        || n.action
                            .id
                            .split('+')
                            .any(|id| id.starts_with("chaos") || id == "annul")
                }
                CraftNode::Terminal(_) => false,
            });
            Some((
                CraftPropose {
                    mods,
                    cout_moyen: r.plan.expected_cost,
                    cout_median: mc.map(|m| m.median_cost),
                    cout_p90: mc.map(|m| m.p90_cost),
                    chance_budget,
                    gain_dps,
                    gain_ehp,
                    gain: total,
                    gain_espere: chance * total,
                    premiere_etape,
                    peut_abimer,
                    demande,
                },
                gain_approximatif,
            ))
        })
        .collect();
    if annuler.load(Ordering::Relaxed) {
        return Err(ErreurProposition::Interrompu);
    }
    let mut tous: Vec<CraftPropose> = Vec::new();
    for (c, approx) in resultats.into_iter().flatten() {
        approximatif |= approx;
        tous.push(c);
    }
    let candidats = tous.len();
    let moins_cher = tous
        .iter()
        .map(|c| c.cout_median.unwrap_or(c.cout_moyen))
        .min_by(f64::total_cmp);
    let chance = |c: &CraftPropose| {
        c.chance_budget.unwrap_or(if c.cout_moyen <= budget {
            CHANCE_MINIMALE
        } else {
            0.0
        })
    };
    let mut crafts: Vec<CraftPropose> = tous
        .into_iter()
        .filter(|c| chance(c) >= CHANCE_MINIMALE)
        .collect();
    crafts.sort_by(|a, b| {
        b.gain_espere
            .total_cmp(&a.gain_espere)
            .then(b.mods.len().cmp(&a.mods.len()))
            .then(a.cout_moyen.total_cmp(&b.cout_moyen))
    });
    crafts.truncate(PROPOSES);

    Ok(Proposition {
        emplacement: emplacement.to_string(),
        objet: o.nom.clone().unwrap_or_else(|| nom_base.clone()),
        base: base.nom,
        ilvl,
        ilvl_suppose,
        budget,
        crafts,
        candidats,
        moins_cher,
        atteints,
        hors_base,
        non_reconnus: inconnues.iter().map(|&i| lignes[i].clone()).collect(),
        dps_calcule,
        approximatif,
    })
}

fn wanted(pool: &AffixPool, c: &ModCible) -> WantedAffix {
    let a = &pool.affixes[c.affixe];
    WantedAffix {
        group: a.group,
        family: a.family_id,
        max_tier: c.max_tier,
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
</Item>
<Item id="2">{casque}</Item>
<ItemSet id="1"><Slot name="Weapon 1" itemId="1"/><Slot name="Helmet" itemId="2"/></ItemSet>
</Items>
</PathOfBuilding2>"#
        );
        lire_xml(&xml).unwrap()
    }

    const ACTUEL: &str = "Rarity: RARE\nGrim Veil\nTwig Circlet\nItem Level: 82\nImplicits: 0\n+90 to maximum Life\n+32% to Fire Resistance\n";
    const CIBLE: &str = "Rarity: RARE\nDread Crown\nTwig Circlet\nItem Level: 82\nImplicits: 0\n+160 to maximum Life\n+42% to Fire Resistance\n+43% to Cold Resistance\n+44% to Lightning Resistance\n";

    #[test]
    fn reconnait_les_mods_et_leur_palier() {
        let b = atelier::bases()
            .unwrap()
            .into_iter()
            .find(|b| b.nom == "Twig Circlet")
            .unwrap();
        let (_, pb) = atelier::pool(&b.id, 82).unwrap();
        let g: Vec<Vec<String>> = pb
            .pool
            .affixes
            .iter()
            .map(|a| a.text.lines().map(gabarit).collect())
            .collect();
        let lignes = vec![
            "+90 to maximum Life".to_string(),
            "Truc inconnu".to_string(),
        ];
        let (r, inconnues) = reconnaitre(&pb.pool, &g, &lignes);
        assert_eq!(r.len(), 1);
        let a = &pb.pool.affixes[r[0].idx];
        assert_eq!(a.text, "+(80-99) to maximum Life");
        assert_eq!(inconnues, vec![1]);
        // 90 % de 160 = 144 : le palier 2 (120-149) suffit, pas le 3 (100-119).
        assert_eq!(palier_vise(&pb.pool, a, &[160.0], 82), Some(2));
        assert_eq!(
            minimum("+(120-149) to maximum Life"),
            "+120 to maximum Life"
        );
    }

    #[test]
    fn copie_reconstruite_lue_par_forge() {
        let b = atelier::bases()
            .unwrap()
            .into_iter()
            .find(|b| b.nom == "Twig Circlet")
            .unwrap();
        let (_, pb) = atelier::pool(&b.id, 82).unwrap();
        let g: Vec<Vec<String>> = pb
            .pool
            .affixes
            .iter()
            .map(|a| a.text.lines().map(gabarit).collect())
            .collect();
        let lignes = vec![
            "+90 to maximum Life".to_string(),
            "+32% to Fire Resistance".to_string(),
            "Truc inconnu".to_string(),
        ];
        let (r, inconnues) = reconnaitre(&pb.pool, &g, &lignes);
        let t = texte_depart(
            &b,
            Rarity::Rare,
            82,
            &pb.pool,
            &r,
            &lignes
                .iter()
                .zip([true, false, false])
                .map(|(l, f)| (l.clone(), f))
                .collect::<Vec<_>>(),
            &inconnues,
        );
        let o = atelier::analyser_objet(&t).unwrap();
        assert_eq!(o.mods.len(), 3, "{t}");
        assert!(o.mods[0].reconnu && o.mods[0].fracture, "{:?}", o.mods);
        assert!(o.mods[1].reconnu && !o.mods[1].fracture);
        assert!(!o.mods[2].reconnu);
    }

    #[test]
    fn propose_des_crafts_vers_la_cible() {
        let t0 = std::time::Instant::now();
        let p = proposer(
            &build(ACTUEL),
            &build(CIBLE),
            "Helmet",
            200.0,
            &TablePrix::indicative(),
            &AtomicBool::new(false),
        )
        .unwrap();
        eprintln!(
            "{:.1} s, {} candidats",
            t0.elapsed().as_secs_f64(),
            p.candidats
        );
        for c in &p.crafts {
            eprintln!(
                "{:?} coût {:.1} chance {:?} gain {:.2} (dps {:?}, ehp {:.2}) {:?} abîme {}",
                c.mods.iter().map(|m| &m.minimum).collect::<Vec<_>>(),
                c.cout_moyen,
                c.chance_budget,
                c.gain,
                c.gain_dps,
                c.gain_ehp,
                c.premiere_etape,
                c.peut_abimer
            );
        }
        assert_eq!(p.base, "Twig Circlet");
        assert!(p.atteints.is_empty(), "{:?}", p.atteints);
        assert!(p.hors_base.is_empty(), "{:?}", p.hors_base);
        assert!(p.non_reconnus.is_empty());
        assert!(p.dps_calcule);
        // Vie et feu plus faibles, froid et foudre manquants : 4 seuls + 6 paires.
        assert_eq!(p.candidats, 10);
        assert!(!p.crafts.is_empty() && p.crafts.len() <= PROPOSES);
        for c in &p.crafts {
            assert!(c.chance_budget.unwrap() >= CHANCE_MINIMALE);
            assert!(c.gain > 0.0);
        }
        assert!(
            p.crafts
                .windows(2)
                .all(|w| w[0].gain_espere >= w[1].gain_espere)
        );
    }

    #[test]
    fn cible_unique_ou_deja_atteinte() {
        let unique =
            "Rarity: UNIQUE\nCrown of Thorns\nTwig Circlet\nImplicits: 0\n+30 to maximum Life\n";
        assert!(matches!(
            proposer(
                &build(ACTUEL),
                &build(unique),
                "Helmet",
                50.0,
                &TablePrix::indicative(),
                &AtomicBool::new(false)
            ),
            Err(ErreurProposition::CibleUnique(_))
        ));
        assert!(matches!(
            proposer(
                &build(ACTUEL),
                &build(ACTUEL),
                "Helmet",
                50.0,
                &TablePrix::indicative(),
                &AtomicBool::new(false)
            ),
            Err(ErreurProposition::DejaAtteint)
        ));
        assert!(matches!(
            proposer(
                &build(ACTUEL),
                &build(CIBLE),
                "Gloves",
                50.0,
                &TablePrix::indicative(),
                &AtomicBool::new(false)
            ),
            Err(ErreurProposition::RienEquipe)
        ));
    }
}
