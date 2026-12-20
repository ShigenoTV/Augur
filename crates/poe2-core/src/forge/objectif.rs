use super::moteur::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const MAX_WANTED: usize = 6;

/// « Ce groupe d'affixes, au tier `max_tier` ou mieux ».
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WantedAffix {
    pub group: GroupId,
    /// sous-famille visée dans le groupe (voir `Affix::family_id`) ; les autres familles du groupe bloquent
    #[serde(default)]
    pub family: u16,
    pub max_tier: u8,
    /// Nature exigée du mod sur l'objet fini (fracturé, désacralisé, posé par Essence) ; par défaut, peu
    /// importe comment il est arrivé.
    #[serde(default, skip_serializing_if = "Nature::indifferente")]
    pub nature: Nature,
}

/// Nature d'un mod voulu sur l'objet fini.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Nature {
    /// Peu importe la façon dont le mod est arrivé.
    #[default]
    Indifferente,
    /// Mod fracturé (Fracturing Orb, ou marquage puis Reforge).
    Fracture,
    /// Mod désacralisé : posé par la révélation d'une Désécration (os abyssal).
    Desacralise,
    /// Mod posé par une Essence ou un Alloy (le mod « crafté » de l'objet, un seul par objet).
    Essence,
}

impl Nature {
    pub fn indifferente(&self) -> bool {
        *self == Nature::Indifferente
    }

    pub fn libelle(&self) -> &'static str {
        match self {
            Nature::Indifferente => "quelconque",
            Nature::Fracture => "fracturé",
            Nature::Desacralise => "désacralisé",
            Nature::Essence => "d'Essence",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    /// Affixe accepté pour le k-ième voulu.
    Wanted(usize),
    /// Même groupe que le k-ième voulu mais tier insuffisant : occupe le groupe (bloque).
    Blocked(usize),
    Other,
}

#[derive(Clone, Debug)]
pub struct Goal {
    pub wanted: Vec<WantedAffix>,
    pub slots: Vec<Slot>,
    by_group: HashMap<GroupId, usize>,
    accepted: Vec<Vec<bool>>, // accepted[k][affix_idx]
    /// liche[affix_idx] : mod de liche (toujours désacralisé)
    liche: Vec<bool>,
}

impl Goal {
    pub fn new(pool: &AffixPool, wanted: &[WantedAffix]) -> Result<Self, String> {
        Self::with_extra(pool, wanted, (0, 0))
    }

    /// `extra` : places de préfixe / suffixe qu'un mod décaleur garanti peut ouvrir en plus du plafond de
    /// la base (Potent Liquid Contempt : « +1 Suffix/Prefix Modifier allowed »). Le solveur dira ensuite
    /// si l'objectif est réellement atteignable.
    pub fn with_extra(
        pool: &AffixPool,
        wanted: &[WantedAffix],
        extra: (u8, u8),
    ) -> Result<Self, String> {
        if wanted.is_empty() || wanted.len() > MAX_WANTED {
            return Err(format!(
                "l'objectif doit contenir 1 à {MAX_WANTED} affixes (reçu {})",
                wanted.len()
            ));
        }
        // Chaque voulu occupe une « zone » : tous les groupes d'exclusion de son mod (un seul pour un
        // mod ordinaire ; plusieurs pour un Alloy hybride, ex. Transcendent Alloy : Force, Dextérité et
        // Intelligence). Tout mod qui touche la zone sans être accepté la bloque.
        let mut by_group = HashMap::new();
        let mut slots = Vec::new();
        let mut textes: Vec<String> = Vec::new();
        for (k, w) in wanted.iter().enumerate() {
            let a = pool
                .affixes
                .iter()
                .find(|a| a.group == w.group && a.family_id == w.family)
                .ok_or_else(|| format!("groupe {} absent du pool de cette base", w.group))?;
            for g in a.groups() {
                if let Some(j) = by_group.insert(g, k).filter(|&j| j != k) {
                    return Err(format!(
                        "« {} » et « {} » s'excluent (même groupe d'exclusion, un objet ne porte pas les deux) : décoche l'un des deux",
                        textes[j],
                        a.text.replace('\n', " / ")
                    ));
                }
            }
            textes.push(a.text.replace('\n', " / "));
            slots.push(a.slot);
        }
        for n in [Nature::Fracture, Nature::Desacralise, Nature::Essence] {
            if wanted.iter().filter(|w| w.nature == n).count() > 1 {
                return Err(format!(
                    "un objet ne porte qu'un mod {} : un seul voulu peut l'exiger",
                    n.libelle()
                ));
            }
        }
        for w in wanted.iter().filter(|w| w.nature == Nature::Fracture) {
            if pool
                .affixes
                .iter()
                .any(|a| a.group == w.group && a.family_id == w.family && a.desecrated)
            {
                return Err("un mod de liche (désacralisé) ne peut pas être fracturé".into());
            }
        }
        let p = slots.iter().filter(|s| **s == Slot::Prefix).count();
        let s = slots.len() - p;
        let (cap_p, cap_s) = pool.cap(Rarity::Rare);
        let (cap_p, cap_s) = ((cap_p + extra.0).min(6), (cap_s + extra.1).min(6));
        if p > cap_p as usize || s > cap_s as usize {
            return Err(format!(
                "plus de {cap_p} préfixes ou {cap_s} suffixes voulus sur cette base : objectif impossible"
            ));
        }
        let accepted = wanted
            .iter()
            .map(|w| {
                pool.affixes
                    .iter()
                    .map(|a| a.group == w.group && a.family_id == w.family && a.tier <= w.max_tier)
                    .collect()
            })
            .collect();
        Ok(Self {
            wanted: wanted.to_vec(),
            slots,
            by_group,
            accepted,
            liche: pool.affixes.iter().map(|a| a.desecrated).collect(),
        })
    }

    pub fn len(&self) -> usize {
        self.wanted.len()
    }
    pub fn is_empty(&self) -> bool {
        self.wanted.is_empty()
    }

    #[inline]
    pub fn classify(&self, pool: &AffixPool, idx: AffixIdx) -> Class {
        let a = &pool.affixes[idx as usize];
        let zone = if a.extra_groups.is_empty() {
            self.by_group.get(&a.group).copied()
        } else {
            a.groups().find_map(|g| self.by_group.get(&g).copied())
        };
        match zone {
            None => Class::Other,
            Some(k) if self.accepted[k][idx as usize] => Class::Wanted(k),
            Some(k) => Class::Blocked(k),
        }
    }

    /// Zones des voulus que le mod touche (par un de ses groupes d'exclusion), sans doublon. Plus d'une
    /// seulement pour un mod à plusieurs groupes (ex. Transcendent Alloy face à Force ET Dextérité voulues).
    pub fn zones(&self, pool: &AffixPool, idx: AffixIdx) -> Vec<usize> {
        let mut v: Vec<usize> = Vec::new();
        for g in pool.affixes[idx as usize].groups() {
            if let Some(&k) = self.by_group.get(&g)
                && !v.contains(&k)
            {
                v.push(k);
            }
        }
        v
    }

    /// Ajoute le groupe `g` à la zone du voulu `k` : ses mods (non acceptés) le bloquent. PoE 1 : le
    /// changement d'élément Harvest échoue si l'objet porte déjà un mod du groupe d'arrivée.
    pub fn ajouter_zone(&mut self, k: usize, g: GroupId) {
        self.by_group.entry(g).or_insert(k);
    }

    /// Accepte le mod `idx` pour le voulu `k` (son groupe rejoint la zone du voulu s'il est libre).
    pub fn accepter(&mut self, pool: &AffixPool, k: usize, idx: usize) {
        self.by_group.entry(pool.affixes[idx].group).or_insert(k);
        self.accepted[k][idx] = true;
    }

    /// Plus aucun mod accepté pour le voulu `k` (voulu « interdit » : sa zone bloque seulement).
    pub fn refuser_tout(&mut self, k: usize) {
        self.accepted[k].iter_mut().for_each(|x| *x = false);
    }

    pub fn group_index(&self, g: GroupId) -> Option<usize> {
        self.by_group.get(&g).copied()
    }

    /// Le mod `m` porte-t-il la nature exigée pour le voulu `k` ?
    #[inline]
    pub fn nature_ok(&self, k: usize, m: &Mod) -> bool {
        match self.wanted[k].nature {
            Nature::Indifferente => true,
            Nature::Fracture => m.fractured,
            Nature::Desacralise => m.desecrated || self.liche[m.idx as usize],
            Nature::Essence => m.crafted,
        }
    }

    /// Une nature est-elle exigée pour au moins un voulu ?
    pub fn avec_natures(&self) -> bool {
        self.wanted.iter().any(|w| !w.nature.indifferente())
    }

    /// Chaque voulu est sur l'objet, au tier accepté et avec sa nature exigée.
    #[inline]
    pub fn is_met(&self, item: &ItemState) -> bool {
        self.accepted.iter().enumerate().all(|(k, s)| {
            item.mods()
                .iter()
                .any(|m| s[m.idx as usize] && self.nature_ok(k, m))
        })
    }
}
