//! Données de jeu embarquées pour la comparaison d'objets, produites par
//! `tools/gamedata/extract_build_data.py` :
//!
//! - `data/gemmes.json` : chaque sort à dégâts par niveau (RePoE ; Lightning
//!   Bolt et Arc vérifiés en jeu, les autres en formule générique), et le
//!   texte des effets de chaque support ;
//! - `data/arbre.json` : texte des stats de chaque passif (arbre de Path of
//!   Building PoE 2, licence MIT, données d'origine GGG).

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;

use crate::calc::stats::TypeDegats;
use crate::calc::{Infusion, TypeModificateur};

#[derive(Debug, Clone, Deserialize)]
pub struct NiveauGemme {
    /// Dégâts de base min et max par type (« foudre », « feu »…) ; vide pour
    /// une attaque, dont les dégâts viennent de l'arme.
    #[serde(default)]
    pub degats: BTreeMap<String, [f64; 2]>,
    /// Attaque : dégâts de l'arme, en % (« Attack Damage: 250% of base »).
    #[serde(default)]
    pub multiplicateur: Option<f64>,
    #[serde(default)]
    pub chaines: Option<f64>,
    /// Dégâts dans le temps de base, par seconde et par type.
    #[serde(default)]
    pub dot: BTreeMap<String, f64>,
    /// Effets de la gemme sur les ailments à dégâts : (stat du moteur,
    /// nature, valeur), par exemple `["ignite_chance", "more", 200]`.
    #[serde(default)]
    pub ailments: Vec<(String, TypeModificateur, f64)>,
}

impl NiveauGemme {
    pub fn degats(&self) -> BTreeMap<TypeDegats, [f64; 2]> {
        self.degats
            .iter()
            .filter_map(|(k, v)| TypeDegats::depuis_nom(k).map(|t| (t, *v)))
            .collect()
    }

    pub fn dot(&self) -> BTreeMap<TypeDegats, f64> {
        self.dot
            .iter()
            .filter_map(|(k, v)| TypeDegats::depuis_nom(k).map(|t| (t, *v)))
            .collect()
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct GemmeActive {
    pub nom: String,
    pub temps_incantation: f64,
    pub critique_base: f64,
    pub niveaux: BTreeMap<String, NiveauGemme>,
    #[serde(default)]
    pub chaines_par_qualite: f64,
    #[serde(default)]
    pub infusion: Option<Infusion>,
    /// Tags d'élément du sort, pour les bonus de niveaux (« Fire Spell Skills »).
    #[serde(default)]
    pub elements: Vec<String>,
    /// Types de la compétence (« Spell », « Melee »…) et de ses minions : ils
    /// décident des supports qui s'y appliquent.
    #[serde(default)]
    pub types: Vec<String>,
    #[serde(default)]
    pub types_minion: Vec<String>,
    /// Archétype vérifié en jeu ; sinon, formule générique.
    #[serde(default)]
    pub verifiee: bool,
    /// Sort déclenché (Hailstorm, Coursing Current…) : `temps_incantation`
    /// est son temps de recharge, ou 1 s s'il n'en a pas.
    #[serde(default)]
    pub declenche: bool,
    /// Temps de recharge d'une compétence lancée, en secondes.
    #[serde(default)]
    pub temps_recharge: Option<f64>,
    /// Utilisations stockées (plus d'une : recharge non arrondie au tick).
    #[serde(default)]
    pub utilisations_stockees: Option<u32>,
    /// Règles de l'attaque à deux armes.
    #[serde(default)]
    pub deux_armes: Option<DeuxArmes>,
    /// Carreaux d'arbalète par chargement (compétence de munitions de la gemme).
    #[serde(default)]
    pub carreaux: Option<f64>,
    /// Vitesse de rechargement propre à la gemme (« more », en %).
    #[serde(default)]
    pub rechargement_more: Option<f64>,
    /// Les mods de dégâts des sorts s'appliquent à ses dégâts dans le temps.
    #[serde(default)]
    pub dot_sort: bool,
    /// « sort » (défaut), « attaque », « minion_attaque », « minion_sort » ou
    /// « secondaire » (dégâts secondaires : Seismic Cry, Radiance…).
    /// Pour les minions, les dégâts de chaque niveau sont ceux d'un monstre
    /// allié de niveau 2 × niveau de la gemme : un indice, juste en %.
    #[serde(default)]
    pub genre: Option<String>,
    /// Attaque : vitesse de la gemme en % de celle de l'arme (« Attack Speed: 90% of base »).
    #[serde(default = "cent")]
    pub vitesse_attaque: f64,
    /// Attaque : temps ajouté au temps d'attaque de l'arme, en secondes, avant la
    /// vitesse de la gemme (`AdditionalAttackTime` du jeu, 1.0 : Boneshatter +0,45 s).
    #[serde(default)]
    pub temps_attaque_additionnel: f64,
    /// Canalisation à relâchement : temps entre deux coups en multiple du temps
    /// d'utilisation (Path of Building PoE 2, `hitTimeMultiplier`).
    #[serde(default = "un")]
    pub temps_coup: f64,
    /// Intervalle fixe entre deux coups, en secondes (`hitTimeOverride` de PoB PoE 2).
    #[serde(default)]
    pub intervalle_coups: Option<f64>,
    /// Conversion propre à la compétence, en % : `{ physique: { foudre: 80 } }`.
    #[serde(default)]
    pub conversion: BTreeMap<String, BTreeMap<String, f64>>,
}

fn cent() -> f64 {
    100.0
}

fn un() -> f64 {
    1.0
}

/// Attaque à deux armes : règles propres à la compétence (données du jeu).
#[derive(Debug, Clone, Deserialize)]
pub struct DeuxArmes {
    /// Les deux armes frappent à chaque attaque (sinon, alternance).
    #[serde(default)]
    pub deux_coups: bool,
    /// Dégâts « more » en maniant deux armes, en %.
    #[serde(default)]
    pub degats_more: Option<f64>,
    /// Vitesse d'attaque « more » en maniant deux armes, en %.
    #[serde(default)]
    pub vitesse_more: Option<f64>,
}

/// Base d'arme : dégâts physiques, temps d'attaque (s), critique (%).
#[derive(Debug, Clone, Deserialize)]
pub struct BaseArme {
    pub classe: String,
    pub physique: [f64; 2],
    pub temps_attaque: f64,
    pub critique: f64,
    /// Dégâts de base d'autres types, venus des implicites cachés de la base
    /// (part des dégâts de base convertie, dégâts ajoutés des arcs et bâtons).
    #[serde(default)]
    pub elements: BTreeMap<String, [f64; 2]>,
    /// Temps de rechargement de base d'une arbalète, en secondes.
    #[serde(default)]
    pub rechargement: Option<f64>,
}

impl GemmeActive {
    pub fn est_attaque(&self) -> bool {
        self.genre.as_deref() == Some("attaque")
    }

    pub fn est_secondaire(&self) -> bool {
        self.genre.as_deref() == Some("secondaire")
    }

    pub fn est_minion(&self) -> bool {
        matches!(
            self.genre.as_deref(),
            Some("minion_attaque" | "minion_sort")
        )
    }

    pub fn conversion(&self) -> BTreeMap<TypeDegats, BTreeMap<TypeDegats, f64>> {
        self.conversion
            .iter()
            .filter_map(|(src, c)| {
                let src = TypeDegats::depuis_nom(src)?;
                let c = c
                    .iter()
                    .filter_map(|(t, v)| TypeDegats::depuis_nom(t).map(|t| (t, *v)))
                    .collect();
                Some((src, c))
            })
            .collect()
    }

    pub fn elements(&self) -> Vec<TypeDegats> {
        self.elements
            .iter()
            .filter_map(|e| TypeDegats::depuis_nom(e))
            .collect()
    }

    /// Niveau borné aux niveaux connus (1 à 40 dans RePoE).
    pub fn niveau(&self, n: i32) -> Option<(u32, &NiveauGemme)> {
        let max = self
            .niveaux
            .keys()
            .filter_map(|k| k.parse::<u32>().ok())
            .max()?;
        let n = (n.max(1) as u32).min(max);
        self.niveaux.get(&n.to_string()).map(|d| (n, d))
    }
}

#[derive(Debug, Deserialize)]
pub struct Gemmes {
    pub actives: BTreeMap<String, GemmeActive>,
    pub supports: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub armes: BTreeMap<String, BaseArme>,
    /// Version de l'export RePoE d'où viennent les sorts (absente avant le 18/11/2026).
    #[serde(default)]
    pub repoe_version: Option<String>,
    /// Compétence enregistrée par PoB (premier effet de la gemme, sans dégâts :
    /// « Load Explosive Shot », lancer d'un piège) -> effet de la même gemme
    /// qui porte les dégâts.
    #[serde(default)]
    pub alias: BTreeMap<String, String>,
    /// Gemmes actives sans DPS calculé, avec la raison affichée.
    #[serde(default)]
    pub sans_dps: BTreeMap<String, String>,
    /// Types requis, exclus et ajoutés de chaque support.
    #[serde(default)]
    pub compatibilite: BTreeMap<String, Compatibilite>,
}

/// Règle de compatibilité d'un support, en notation polonaise inverse comme
/// dans les données du jeu (« Spell, Hit, AND »).
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Compatibilite {
    #[serde(default)]
    pub requis: Vec<String>,
    #[serde(default)]
    pub exclus: Vec<String>,
    #[serde(default)]
    pub ajoutes: Vec<String>,
    /// Temps de recharge imposé à la compétence supportée, en secondes.
    #[serde(default)]
    pub recharge: Option<f64>,
    /// Plusieurs utilisations stockées : recharge non arrondie au tick.
    #[serde(default)]
    pub recharge_non_arrondie: bool,
}

/// Évalue une expression de types (notation polonaise inverse, opérateurs
/// AND, OR, NOT) : vraie si une valeur restée sur la pile est vraie.
fn expression_vraie(
    expr: &[String],
    types: &std::collections::BTreeSet<&str>,
    minion: &[String],
) -> bool {
    let mut pile: Vec<bool> = Vec::new();
    for t in expr {
        match t.as_str() {
            "AND" | "OR" => {
                let b = pile.pop().unwrap_or(false);
                if let Some(a) = pile.last_mut() {
                    *a = if t == "AND" { *a && b } else { *a || b };
                }
            }
            "NOT" => {
                if let Some(a) = pile.last_mut() {
                    *a = !*a;
                }
            }
            nom => pile.push(types.contains(nom) || minion.iter().any(|m| m == nom)),
        }
    }
    pile.into_iter().any(|v| v)
}

impl Gemmes {
    /// Supports de la liste qui s'appliquent à la compétence, dans l'ordre :
    /// d'abord les types ajoutés par les supports compatibles (jusqu'à ce que
    /// plus rien ne change), puis la règle de chaque support. Un support sans
    /// règle connue est supposé compatible.
    pub fn supports_compatibles(&self, active: &GemmeActive, supports: &[&str]) -> Vec<bool> {
        let mut types: std::collections::BTreeSet<&str> =
            active.types.iter().map(String::as_str).collect();
        if types.is_empty() {
            return vec![true; supports.len()];
        }
        let compatible = |id: &str, types: &std::collections::BTreeSet<&str>| {
            let Some(c) = self.compatibilite.get(id) else {
                return true;
            };
            if !c.exclus.is_empty() && expression_vraie(&c.exclus, types, &[]) {
                return false;
            }
            c.requis.is_empty() || expression_vraie(&c.requis, types, &active.types_minion)
        };
        loop {
            let avant = types.len();
            for id in supports {
                if compatible(id, &types) {
                    if let Some(c) = self.compatibilite.get(*id) {
                        types.extend(c.ajoutes.iter().map(String::as_str));
                    }
                }
            }
            if types.len() == avant {
                break;
            }
        }
        // Un support qui s'exclut lui-même par le type qu'il ajoute (Blade
        // Eruption) reste compatible : l'exclusion ne vise que les autres.
        supports
            .iter()
            .map(|id| {
                let propres = self.compatibilite.get(*id).map(|c| &c.ajoutes);
                let sans_les_siens: std::collections::BTreeSet<&str> = types
                    .iter()
                    .copied()
                    .filter(|t| {
                        active.types.iter().any(|a| a == t)
                            || !propres.is_some_and(|p| p.iter().any(|x| x == t))
                    })
                    .collect();
                compatible(id, &sans_les_siens)
            })
            .collect()
    }
}

impl Gemmes {
    /// Compétence calculée pour l'identifiant que PoB enregistre, en passant
    /// par l'effet de la gemme qui porte les dégâts quand ce n'est pas le premier.
    pub fn active(&self, skill_id: &str) -> Option<&GemmeActive> {
        self.actives
            .get(skill_id)
            .or_else(|| self.alias.get(skill_id).and_then(|id| self.actives.get(id)))
    }

    /// Base d'arme d'après le nom de base (un objet magique l'entoure de ses
    /// affixes : « Heavy Gemini Bow of Skill »). Le nom le plus long gagne.
    pub fn base_arme(&self, nom: &str) -> Option<(&str, &BaseArme)> {
        self.armes
            .iter()
            .filter(|(b, _)| nom.contains(b.as_str()))
            .max_by_key(|(b, _)| b.len())
            .map(|(b, a)| (b.as_str(), a))
    }
}

#[derive(Debug, Deserialize)]
pub struct Arbre {
    pub version: String,
    pub passifs: BTreeMap<String, Vec<String>>,
}

/// Compétences dont le calcul concorde avec Path of Building PoE 2 sur le banc
/// de simulation (`tools/simulation`) : seules, avec objets et en deux armes.
pub fn concordantes() -> &'static std::collections::BTreeSet<String> {
    #[derive(Deserialize)]
    struct Simulation {
        concordantes: std::collections::BTreeSet<String>,
    }
    static C: OnceLock<std::collections::BTreeSet<String>> = OnceLock::new();
    C.get_or_init(|| {
        serde_json::from_str::<Simulation>(include_str!("../../data/simulation.json"))
            .expect("data/simulation.json invalide")
            .concordantes
    })
}

pub fn gemmes() -> &'static Gemmes {
    static G: OnceLock<Gemmes> = OnceLock::new();
    G.get_or_init(|| {
        serde_json::from_str(include_str!("../../data/gemmes.json"))
            .expect("data/gemmes.json invalide (vérifié par les tests)")
    })
}

pub fn arbre() -> &'static Arbre {
    static A: OnceLock<Arbre> = OnceLock::new();
    A.get_or_init(|| {
        serde_json::from_str(include_str!("../../data/arbre.json"))
            .expect("data/arbre.json invalide (vérifié par les tests)")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn donnees_lisibles() {
        let lb = &gemmes().actives["LightningBoltPlayer"];
        let (n, d) = lb.niveau(20).unwrap();
        assert_eq!((n, d.degats["foudre"]), (20, [30.0, 565.0]));
        assert!(lb.verifiee);
        let fb = &gemmes().actives["FireballPlayer"];
        assert!(!fb.verifiee);
        assert_eq!(fb.elements(), vec![TypeDegats::Feu]);
        assert!(
            fb.niveau(20)
                .unwrap()
                .1
                .degats()
                .contains_key(&TypeDegats::Feu)
        );
        assert!(gemmes().actives.len() > 50);
        let la = &gemmes().actives["LightningArrowPlayer"];
        assert!(la.est_attaque());
        assert_eq!(la.vitesse_attaque, 100.0); // 90 avant la 1.0
        assert_eq!(la.niveau(20).unwrap().1.multiplicateur, Some(250.0));
        assert_eq!(
            la.conversion()[&TypeDegats::Physique][&TypeDegats::Foudre],
            80.0
        );
        let (nom, arc) = gemmes().base_arme("Heavy Gemini Bow of Skill").unwrap();
        assert_eq!((nom, arc.classe.as_str()), ("Gemini Bow", "Bows"));
        assert_eq!(lb.niveau(99).unwrap().0, 40);
        assert_eq!(lb.niveau(0).unwrap().0, 1);
        let arc = &gemmes().actives["ArcPlayer"];
        assert_eq!(arc.chaines_par_qualite, 0.1);
        assert!(arc.infusion.is_some());
        assert!(gemmes().supports.contains_key("SupportZenithPlayerTwo"));
        assert!(arbre().passifs.len() > 4000);
    }
}
