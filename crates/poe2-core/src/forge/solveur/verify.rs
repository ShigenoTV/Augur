use super::model::*;
use super::solve::*;
use crate::forge::*;
use rand::{SeedableRng, rngs::SmallRng};
use rayon::prelude::*;
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifyResult {
    pub trials: u64,
    pub mean_cost: f64,
    /// écart-type du coût des essais réussis (racine de la variance) : la régularité du chemin
    pub std_dev: f64,
    pub ci95_mean: (f64, f64),
    pub median_cost: f64,
    pub p90_cost: f64,
    pub p99_cost: f64,
    pub mean_steps: f64,
    pub mean_abandons: f64,
    /// essais interrompus (max_steps atteint) : exclus des statistiques
    pub censored: u64,
    /// Coût (hors base neuve) aux quantiles 0 %, 0,5 %, …, 100 % des essais réussis (`QUANTILE_STEPS` + 1
    /// valeurs croissantes) : permet de répondre à « j'ai X, quelle chance de finir ? » sans renvoyer
    /// tous les essais.
    pub cost_quantiles: Vec<f64>,
}

/// Résolution de `VerifyResult::cost_quantiles` : un point tous les 0,5 %.
pub const QUANTILE_STEPS: usize = 200;

impl VerifyResult {
    /// Probabilité de finir le craft en dépensant au plus `budget` (hors base neuve), en suivant le plan.
    /// Lecture prudente des quantiles (palier inférieur, jamais interpolé : un coût discret reste exact) ;
    /// les essais interrompus comptent comme des échecs. Même calcul côté interface (`successProbability`).
    pub fn success_probability(&self, budget: f64) -> f64 {
        let q = &self.cost_quantiles;
        // les coûts des essais sont stockés en f32 : tolérance relative pour qu'un budget pile égal compte
        let budget = budget + budget.abs() * 1e-6;
        if q.is_empty() || budget < q[0] {
            return 0.0;
        }
        let i = q.partition_point(|&c| c <= budget) - 1;
        let done = self.trials as f64 / (self.trials + self.censored) as f64;
        i as f64 / (q.len() - 1) as f64 * done
    }
}

/// Exécute la politique sur le moteur EXACT (tirage pondéré réel, exclusion de groupes complète).
/// Écart avec `V(s0)` = erreur d'abstraction.
pub fn verify_policy(
    model: &Model,
    sol: &Solution,
    start: ItemState,
    trials: u64,
    max_steps: u32,
    seed: u64,
    mut on_progress: impl FnMut(u64, u64) -> bool,
) -> Option<VerifyResult> {
    let all = run_trials(
        model,
        sol,
        start,
        trials,
        max_steps,
        seed,
        &|| false,
        &mut on_progress,
    )?;
    summarize(all)
}

/// Essais au plus utiles d'une vérification bornée : en dessous, pas de statistiques.
pub const MIN_TRIALS_BORNE: usize = 100;

/// [`verify_policy`] bornée : s'arrête dès que `stop` répond vrai (délai dépassé, calcul annulé) et résume
/// les essais déjà faits, s'il y en a au moins [`MIN_TRIALS_BORNE`]. Un craft très long (des dizaines de
/// milliers de monnaies par essai) ne bloque donc plus le plan : la vérification porte sur moins d'essais.
pub fn verify_policy_borne(
    model: &Model,
    sol: &Solution,
    start: ItemState,
    trials: u64,
    max_steps: u32,
    seed: u64,
    stop: &(dyn Fn() -> bool + Sync),
) -> Option<VerifyResult> {
    let all = run_trials(
        model,
        sol,
        start,
        trials,
        max_steps,
        seed,
        stop,
        &mut |_, _| true,
    )?;
    (all.len() >= MIN_TRIALS_BORNE)
        .then_some(all)
        .and_then(summarize)
}

#[allow(clippy::too_many_arguments)]
fn run_trials(
    model: &Model,
    sol: &Solution,
    start: ItemState,
    trials: u64,
    max_steps: u32,
    seed: u64,
    stop: &(dyn Fn() -> bool + Sync),
    on_progress: &mut dyn FnMut(u64, u64) -> bool,
) -> Option<Vec<(f32, u32, u32, bool)>> {
    const CHUNK: u64 = 512;
    const BATCH: u64 = 64;
    let chunks = trials.div_ceil(CHUNK);
    let mut all: Vec<(f32, u32, u32, bool)> = Vec::with_capacity(trials as usize); // coût, étapes, abandons, censuré
    let mut c0 = 0;
    while c0 < chunks {
        let c1 = (c0 + BATCH).min(chunks);
        let part: Vec<Vec<(f32, u32, u32, bool)>> = (c0..c1)
            .into_par_iter()
            .map(|c| {
                let n = CHUNK.min(trials - c * CHUNK);
                let mut rng = SmallRng::seed_from_u64(
                    seed.wrapping_add(c.wrapping_mul(0x9E37_79B9_7F4A_7C15)),
                );
                (0..n)
                    .map_while(|_| {
                        (!stop()).then(|| one_trial(model, sol, start, max_steps, &mut rng))
                    })
                    .collect()
            })
            .collect();
        let arrete = stop();
        // arrêt en cours de lot : chaque paquet garde autant d'essais que le plus court, pris dans l'ordre,
        // pour ne pas favoriser les paquets tombés sur des essais courts
        let garde = if arrete {
            part.iter()
                .map(Vec::len)
                .filter(|&n| n > 0)
                .min()
                .unwrap_or(0)
        } else {
            usize::MAX
        };
        for p in part {
            all.extend(p.into_iter().take(garde));
        }
        c0 = c1;
        if !on_progress(all.len() as u64, trials) {
            return None;
        }
        if arrete {
            break;
        }
    }
    Some(all)
}

fn summarize(all: Vec<(f32, u32, u32, bool)>) -> Option<VerifyResult> {
    let censored = all.iter().filter(|r| r.3).count() as u64;
    let mut ok: Vec<&(f32, u32, u32, bool)> = all.iter().filter(|r| !r.3).collect();
    if ok.is_empty() {
        return None;
    }
    let n = ok.len() as f64;
    let mean = ok.iter().map(|r| r.0 as f64).sum::<f64>() / n;
    let var = ok.iter().map(|r| (r.0 as f64 - mean).powi(2)).sum::<f64>() / (n - 1.0).max(1.0);
    let se = (var / n).sqrt();
    ok.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    let q = |p: f64| ok[((ok.len() as f64 - 1.0) * p).round() as usize].0 as f64;
    Some(VerifyResult {
        trials: ok.len() as u64,
        mean_cost: mean,
        std_dev: var.sqrt(),
        ci95_mean: (mean - 1.96 * se, mean + 1.96 * se),
        median_cost: q(0.5),
        p90_cost: q(0.9),
        p99_cost: q(0.99),
        mean_steps: ok.iter().map(|r| r.1 as f64).sum::<f64>() / n,
        mean_abandons: ok.iter().map(|r| r.2 as f64).sum::<f64>() / n,
        censored,
        cost_quantiles: (0..=QUANTILE_STEPS)
            .map(|i| q(i as f64 / QUANTILE_STEPS as f64))
            .collect(),
    })
}

/// Refus consécutifs du moteur exact au-delà desquels un essai est interrompu (compté comme censuré).
/// Assez large pour qu'une monnaie au résultat aléatoire (Perfect Essence, Désécration d'un objet plein)
/// ait mille fois sa chance de passer.
const MAX_REFUSED: u32 = 64;

pub(crate) fn one_trial(
    model: &Model,
    sol: &Solution,
    start: ItemState,
    max_steps: u32,
    rng: &mut SmallRng,
) -> (f32, u32, u32, bool) {
    let fresh = ItemState::new(Rarity::Normal, start.ilvl);
    let (mut item, mut cost, mut abandons) = (start, 0.0f64, 0u32);
    // monnaies refusées d'affilée par le moteur exact (voir plus bas)
    let mut refused = 0u32;
    for step in 0..max_steps {
        if model.goal.is_met(&item) {
            return (cost as f32, step, abandons, false);
        }
        let act = match model.project(&item).and_then(|s| sol.id(&s)) {
            Some(i) if sol.policy[i] != NONE => sol.policy[i] as usize,
            _ => model
                .actions
                .iter()
                .position(|a| matches!(a.kind, ActionKind::Abandon))
                .unwrap_or(0),
        };
        match &model.actions[act].kind {
            ActionKind::Abandon => {
                cost += model.abandon_extra;
                abandons += 1;
                item = fresh;
            }
            ActionKind::Currency(c) => {
                // en jeu, une monnaie qui ne s'applique pas n'est pas consommée : rien à payer. Si le plan
                // la redemande sans fin (plan et moteur exact en désaccord sur cet état), l'essai est
                // interrompu au lieu de tourner jusqu'à `max_steps`.
                if model.pool.apply_pour(&mut item, c, rng, Some(&model.goal))
                    == Outcome::NotApplicable
                {
                    refused += 1;
                    if refused >= MAX_REFUSED {
                        return (cost as f32, step + 1, abandons, true);
                    }
                    continue;
                }
                refused = 0;
                cost += model.actions[act].cost;
            }
        }
        // objet « mort » (fracturé sur un mauvais affixe, ou corrompu par une Putrefaction ratée) :
        // abandon immédiat
        if model.project(&item).is_none() || item.corrupted && !model.goal.is_met(&item) {
            cost += model.abandon_extra;
            abandons += 1;
            item = fresh;
        }
    }
    (cost as f32, max_steps, abandons, true)
}

/// Un essai de [`verify_conso`] : unités consommées par ressource, et craft fini (pas interrompu).
pub type ConsoEssai = (Vec<u32>, bool);

/// Comme [`verify_policy`], mais relève ce que chaque essai consomme : `ressources[a]` liste les
/// ressources (indices `< n_res`) qu'use une utilisation de l'action `a` (une monnaie et ses Omens),
/// `base` la ressource d'une base neuve prise après un abandon. Mêmes essais que [`verify_policy`]
/// pour une même graine. Sert au mode « Je n'ai que… » : chance de finir sans dépasser un stock.
#[allow(clippy::too_many_arguments)]
pub fn verify_conso(
    model: &Model,
    sol: &Solution,
    start: ItemState,
    trials: u64,
    max_steps: u32,
    seed: u64,
    ressources: &[Vec<usize>],
    n_res: usize,
    base: Option<usize>,
) -> Vec<ConsoEssai> {
    const CHUNK: u64 = 512;
    let chunks = trials.div_ceil(CHUNK);
    (0..chunks)
        .into_par_iter()
        .flat_map_iter(|c| {
            let n = CHUNK.min(trials - c * CHUNK);
            let mut rng =
                SmallRng::seed_from_u64(seed.wrapping_add(c.wrapping_mul(0x9E37_79B9_7F4A_7C15)));
            (0..n)
                .map(|_| {
                    let mut conso = vec![0u32; n_res];
                    let fini =
                        one_trial_with(model, sol, start, max_steps, &mut rng, |a| match a {
                            Some(a) => {
                                for &r in ressources.get(a).map(Vec::as_slice).unwrap_or(&[]) {
                                    conso[r] += 1;
                                }
                            }
                            None => {
                                if let Some(b) = base {
                                    conso[b] += 1;
                                }
                            }
                        });
                    (conso, fini)
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// [`one_trial`] qui signale chaque monnaie consommée (`Some(action)`) et chaque abandon (`None`).
/// Rend vrai si l'objectif est atteint avant `max_steps`.
fn one_trial_with(
    model: &Model,
    sol: &Solution,
    start: ItemState,
    max_steps: u32,
    rng: &mut SmallRng,
    mut on_use: impl FnMut(Option<usize>),
) -> bool {
    let fresh = ItemState::new(Rarity::Normal, start.ilvl);
    let mut item = start;
    let mut refused = 0u32;
    for _ in 0..max_steps {
        if model.goal.is_met(&item) {
            return true;
        }
        let act = match model.project(&item).and_then(|s| sol.id(&s)) {
            Some(i) if sol.policy[i] != NONE => sol.policy[i] as usize,
            _ => model
                .actions
                .iter()
                .position(|a| matches!(a.kind, ActionKind::Abandon))
                .unwrap_or(0),
        };
        match &model.actions[act].kind {
            ActionKind::Abandon => {
                on_use(None);
                item = fresh;
            }
            ActionKind::Currency(c) => {
                if model.pool.apply_pour(&mut item, c, rng, Some(&model.goal))
                    == Outcome::NotApplicable
                {
                    refused += 1;
                    if refused >= MAX_REFUSED {
                        return false;
                    }
                    continue;
                }
                refused = 0;
                on_use(Some(act));
            }
        }
        if model.project(&item).is_none() || item.corrupted && !model.goal.is_met(&item) {
            on_use(None);
            item = fresh;
        }
    }
    false
}
