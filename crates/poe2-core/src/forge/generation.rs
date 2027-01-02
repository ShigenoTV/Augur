//! Craft généré depuis la cible (Copilot, lot A de l'idée de Max du 28/12/2026 : « un système de
//! génération de craft selon le build cible »).
//!
//! Le craft proposé selon budget ([`super::proposition`]) part de l'objet porté et ajoute un ou deux
//! mods à la fois. Ici, Augur génère l'objet de la cible en entier, depuis une base neuve :
//!
//! 1. les mods de l'objet de la cible sont rapprochés du pool Forge de sa base, au palier le plus
//!    faible qui donne encore [`SEUIL_ATTEINT`] de leur valeur ;
//! 2. la cible est contrôlée (lot C) : mods impossibles sur la base, palier plafonné par le niveau
//!    d'objet, mods qui s'excluent, trop de préfixes ou de suffixes. Ce qui ne peut pas coexister
//!    est écarté : il reste la variante faisable la plus proche ;
//! 3. le solveur de Forge calcule le plan optimal depuis une base neuve pour l'objet complet, et
//!    pour chaque version à un mod de moins (si l'objet complet dépasse le budget) ;
//! 4. si un objet est porté à cet emplacement, le gain de DPS et d'EHP de l'objet obtenu est
//!    recalculé par le moteur d'Augur (borne basse des paliers visés).

use super::atelier::{self, DemandePlan, ErreurAtelier};
use super::moteur::{AffixPool, Slot};
use super::objectif::{MAX_WANTED, WantedAffix};
use super::prix::TablePrix;
use super::proposition::{ILVL_SUPPOSE, minimum, palier_vise, paliers, reconnaitre, valeurs};
use super::solveur::CraftNode;
use super::suivi::gabarit;
use crate::cible::{SEUIL_ATTEINT, explicites};
use crate::comparaison::{self, lignes_objet};
use crate::pob::BuildPob;
use rayon::prelude::*;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use thiserror::Error;

/// Crafts simulés par plan (chance de finir dans le budget) : l'objet complet et au plus six
/// variantes allégées, en quelques secondes.
pub const ESSAIS: u64 = 2_000;
/// Chance minimale de finir dans le budget pour qu'une variante allégée soit proposée.
pub const CHANCE_MINIMALE: f64 = 0.5;
/// Variantes allégées proposées au plus.
pub const ALLEGEES: usize = 3;

#[derive(Debug, Error)]
pub enum ErreurGeneration {
    #[error("le personnage cible n'a pas d'objet à cet emplacement")]
    PasDeCible,
    #[error("la cible porte un unique ({0}) : il s'achète, il ne se crafte pas")]
    CibleUnique(String),
    #[error("l'objet de la cible ne se crafte pas ({0})")]
    NonCraftable(String),
    #[error("base « {0} » inconnue de Forge (ou sans poids connus)")]
    BaseInconnue(String),
    #[error("la base choisie ({0}) n'est pas de la même classe que l'objet de la cible ({1})")]
    AutreClasse(String, String),
    #[error("aucun mod de la cible ne se crafte sur cette base")]
    RienACrafter,
    #[error("calcul interrompu")]
    Interrompu,
    #[error(transparent)]
    Atelier(#[from] ErreurAtelier),
}

/// D'où part le craft.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase", tag = "type", content = "valeur")]
pub enum Depart {
    /// Base neuve, celle de l'objet de la cible.
    #[default]
    BaseCible,
    /// Base neuve choisie par le joueur (identifiant Forge), de la même classe.
    Base(String),
    /// Objet en possession (texte Ctrl+Alt+C), de la même classe.
    Objet(String),
}

/// Un mod de la cible retenu dans l'objet généré.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModGenere {
    /// Ligne de la cible.
    pub cible: String,
    /// Valeur minimale obtenue (borne basse du palier le plus faible accepté).
    pub minimum: String,
    pub prefixe: bool,
    /// Le niveau d'objet ne permet pas d'atteindre 90 % de la cible : le meilleur palier permis est visé.
    pub plafonne: bool,
}

/// Pourquoi un mod de la cible n'est pas dans l'objet généré.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RaisonEcart {
    /// Le mod n'existe pas sur cette base (ou n'est pas reconnu).
    HorsBase,
    /// Le mod s'exclut avec un mod gardé (même groupe d'exclusion).
    Exclusion { avec: String },
    /// Plus de mods de ce côté que la base n'en porte.
    TropDeMods { prefixe: bool, maximum: u8 },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModEcarte {
    pub cible: String,
    pub raison: RaisonEcart,
}

/// L'objet complet, ou une version à un mod de moins.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Variante {
    /// Rangs dans [`Generation::mods`] des mods visés.
    pub mods: Vec<usize>,
    /// Mods retenus laissés de côté par cette version (lignes de la cible).
    pub sans: Vec<String>,
    /// Coût moyen, base neuve comprise (Exalted).
    pub cout_moyen: f64,
    pub cout_median: Option<f64>,
    /// Neuf fois sur dix, le craft coûte au plus…
    pub cout_p90: Option<f64>,
    /// Chance de finir en dépensant au plus le budget (`None` : non simulée).
    pub chance_budget: Option<f64>,
    /// Gain face à l'objet porté (`None` : rien d'équipé, ou calcul impossible).
    pub gain_dps: Option<f64>,
    pub gain_ehp: Option<f64>,
    pub gain: Option<f64>,
    pub premiere_etape: Option<String>,
    /// Demande Forge du plan : « Suivre dans la Forge » la relance telle quelle.
    pub demande: DemandePlan,
}

/// Réponse pour un emplacement.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Generation {
    pub emplacement: String,
    /// Nom de l'objet de la cible.
    pub objet: String,
    pub base: String,
    /// Identifiant Forge de la base (pour le sélecteur de base).
    pub base_id: String,
    /// Classe Forge de la base (les bases proposées au choix).
    pub classe: String,
    /// Le craft part d'un objet en possession (sinon d'une base neuve).
    pub depuis_objet: bool,
    pub ilvl: u32,
    /// Niveau d'objet ni choisi ni présent dans l'export : [`ILVL_SUPPOSE`].
    pub ilvl_suppose: bool,
    pub budget: f64,
    /// Mods retenus (la variante faisable la plus proche de la cible).
    pub mods: Vec<ModGenere>,
    /// Mods de la cible écartés, avec la raison.
    pub ecartes: Vec<ModEcarte>,
    /// La cible est faisable telle quelle (rien d'écarté, aucun palier plafonné).
    pub realiste: bool,
    /// Plan de l'objet complet (mods retenus) ; `None` si le solveur ne trouve pas de chemin.
    pub complet: Option<Variante>,
    /// Versions à un mod de moins qui ont au moins [`CHANCE_MINIMALE`] de finir dans le budget,
    /// meilleur gain (sinon moins cher) d'abord. Vide si l'objet complet tient dans le budget.
    pub allegees: Vec<Variante>,
    /// Objet porté à cet emplacement (base de la comparaison), s'il y en a un.
    pub porte: Option<String>,
    pub dps_calcule: bool,
    /// Gain ou coût approximatif (poids estimés, base portée différente, build en partie traduit…).
    pub approximatif: bool,
}

/// Mod de la cible rapproché du pool de sa base.
pub(crate) struct Retenu {
    pub(crate) affixe: usize,
    pub(crate) max_tier: u8,
    pub(crate) texte: String,
}

/// Contrôle de la cible (lot C) : garde, dans l'ordre de l'objet, les mods qui peuvent coexister.
pub(crate) fn controler(
    pool: &AffixPool,
    candidats: Vec<Retenu>,
    ecartes: &mut Vec<ModEcarte>,
) -> Vec<Retenu> {
    let (cap_p, cap_s) = pool.cap(super::moteur::Rarity::Rare);
    let mut gardes: Vec<Retenu> = Vec::new();
    for c in candidats {
        let a = &pool.affixes[c.affixe];
        // Deux lignes de la cible lues comme le même mod (même groupe, même famille) : une seule compte.
        if gardes.iter().any(|g| {
            let b = &pool.affixes[g.affixe];
            b.group == a.group && b.family_id == a.family_id
        }) {
            continue;
        }
        if let Some(g) = gardes.iter().find(|g| pool.affixes[g.affixe].conflicts(a)) {
            ecartes.push(ModEcarte {
                cible: c.texte,
                raison: RaisonEcart::Exclusion {
                    avec: g.texte.clone(),
                },
            });
            continue;
        }
        let prefixe = a.slot == Slot::Prefix;
        let (n, maximum) = if prefixe {
            (
                gardes
                    .iter()
                    .filter(|g| pool.affixes[g.affixe].slot == Slot::Prefix)
                    .count(),
                cap_p,
            )
        } else {
            (
                gardes
                    .iter()
                    .filter(|g| pool.affixes[g.affixe].slot == Slot::Suffix)
                    .count(),
                cap_s,
            )
        };
        if n >= maximum as usize || gardes.len() >= MAX_WANTED {
            ecartes.push(ModEcarte {
                cible: c.texte,
                raison: RaisonEcart::TropDeMods { prefixe, maximum },
            });
            continue;
        }
        gardes.push(c);
    }
    gardes
}

/// Génère le craft de l'objet de la cible à `emplacement`, depuis `depart` (base neuve de la cible par
/// défaut) de niveau `ilvl` (sinon celui de l'objet de départ ou de l'export, sinon [`ILVL_SUPPOSE`]),
/// avec `budget` Exalted. `actuel` : personnage porté, pour le gain (facultatif).
#[allow(clippy::too_many_arguments)]
pub fn generer(
    actuel: Option<&BuildPob>,
    cible: &BuildPob,
    emplacement: &str,
    budget: f64,
    ilvl: Option<u32>,
    depart: &Depart,
    table: &TablePrix,
    annuler: &AtomicBool,
) -> Result<Generation, ErreurGeneration> {
    let o = cible
        .objet(emplacement)
        .ok_or(ErreurGeneration::PasDeCible)?;
    let objet_cible =
        crate::cible::objet_cible(cible, emplacement).ok_or(ErreurGeneration::PasDeCible)?;
    if let Some(nom) = objet_cible.unique {
        return Err(ErreurGeneration::CibleUnique(nom));
    }
    if super::proposition::rarete(o).is_none() {
        return Err(ErreurGeneration::NonCraftable(
            o.rarete
                .clone()
                .unwrap_or_else(|| "rareté inconnue".into())
                .to_lowercase(),
        ));
    }
    let nom_base = o.base.clone().or_else(|| o.nom.clone()).unwrap_or_default();
    let bases = atelier::bases()?;
    let base_cible = bases
        .iter()
        .filter(|b| b.nom == nom_base || nom_base.contains(b.nom.as_str()))
        .max_by_key(|b| b.nom.len())
        .cloned();
    let (base, ilvl_depart, texte_depart) = match depart {
        Depart::BaseCible => (
            base_cible
                .clone()
                .ok_or_else(|| ErreurGeneration::BaseInconnue(nom_base.clone()))?,
            None,
            None,
        ),
        Depart::Base(id) => (
            bases
                .iter()
                .find(|b| &b.id == id)
                .cloned()
                .ok_or_else(|| ErreurGeneration::BaseInconnue(id.clone()))?,
            None,
            None,
        ),
        Depart::Objet(texte) => {
            let lu = atelier::analyser_objet(texte)?;
            let b = bases
                .iter()
                .find(|b| b.id == lu.base_id)
                .cloned()
                .ok_or_else(|| ErreurGeneration::BaseInconnue(lu.base_nom.clone()))?;
            (b, lu.ilvl, Some(texte.clone()))
        }
    };
    if let Some(bc) = &base_cible
        && bc.classe != base.classe
    {
        return Err(ErreurGeneration::AutreClasse(base.nom, bc.nom.clone()));
    }
    let (ilvl, ilvl_suppose) = match ilvl.filter(|n| (1..=100).contains(n)).or(ilvl_depart) {
        Some(n) => (n, false),
        None => match super::proposition::ilvl(o) {
            Some(n) => (n, false),
            None => (ILVL_SUPPOSE, true),
        },
    };
    let (_, pb) = atelier::pool(&base.id, ilvl)?;
    let pool = &pb.pool;
    let gabarits: Vec<Vec<String>> = pool
        .affixes
        .iter()
        .map(|a| a.text.lines().map(gabarit).collect())
        .collect();

    // 1. Mods de la cible rapprochés du pool.
    let (rc, inconnues) = reconnaitre(pool, &gabarits, &objet_cible.lignes);
    let mut ecartes: Vec<ModEcarte> = inconnues
        .iter()
        .map(|&i| ModEcarte {
            cible: objet_cible.lignes[i].clone(),
            raison: RaisonEcart::HorsBase,
        })
        .collect();
    let mut candidats = Vec::new();
    for m in &rc {
        let a = &pool.affixes[m.idx];
        let texte = objet_cible.lignes[m.lignes.clone()].join(" / ");
        let vals: Vec<f64> = objet_cible.lignes[m.lignes.clone()]
            .iter()
            .flat_map(|l| valeurs(l))
            .collect();
        match palier_vise(pool, a, &vals, ilvl) {
            Some(max_tier) => candidats.push(Retenu {
                affixe: m.idx,
                max_tier,
                texte,
            }),
            // Mod de liche seulement (désacralisé) ou palier hors du niveau d'objet.
            None => ecartes.push(ModEcarte {
                cible: texte,
                raison: RaisonEcart::HorsBase,
            }),
        }
    }

    // 2. Contrôle de la cible.
    let retenus = controler(pool, candidats, &mut ecartes);
    if retenus.is_empty() {
        return Err(ErreurGeneration::RienACrafter);
    }
    let mods: Vec<ModGenere> = retenus
        .iter()
        .map(|r| {
            let a = &pool.affixes[r.affixe];
            let palier = paliers(pool, a, ilvl)
                .find(|b| b.tier == r.max_tier)
                .unwrap_or(a);
            let v = objet_cible
                .lignes
                .iter()
                .find(|l| r.texte.starts_with(l.as_str()))
                .map(|l| valeurs(l))
                .unwrap_or_default();
            let haut = super::proposition::bornes(&palier.text)
                .first()
                .map_or(0.0, |(_, hi)| *hi);
            let plafonne = v
                .first()
                .is_some_and(|&x| x > 0.0 && haut < SEUIL_ATTEINT * x);
            ModGenere {
                cible: r.texte.clone(),
                minimum: palier
                    .text
                    .lines()
                    .map(minimum)
                    .collect::<Vec<_>>()
                    .join(" / "),
                prefixe: a.slot == Slot::Prefix,
                plafonne,
            }
        })
        .collect();
    let realiste = ecartes.is_empty() && !mods.iter().any(|m| m.plafonne);

    // 3. Plans : l'objet complet, puis chaque version à un mod de moins.
    let tous: Vec<usize> = (0..retenus.len()).collect();
    let mut ensembles = vec![tous.clone()];
    if retenus.len() >= 2 {
        ensembles.extend(
            (0..retenus.len())
                .map(|k| tous.iter().copied().filter(|&j| j != k).collect::<Vec<_>>()),
        );
    }

    // 4. Gain face à l'objet porté.
    let porte = actuel.and_then(|a| a.objet(emplacement));
    let dps_calcule = actuel.is_some_and(|a| {
        comparaison::competence_comparee(a).is_some_and(|(_, _, supportee)| supportee)
    });
    let raw_cible: Vec<&str> = lignes_objet(o);
    let expl = explicites(o);
    let mut approximatif = ilvl_suppose
        || porte.is_some_and(|p| p.base.as_deref().or(p.nom.as_deref()) != Some(&base.nom));

    let evaluer = |s: &Vec<usize>| -> Option<(Variante, bool)> {
        if annuler.load(Ordering::Relaxed) {
            return None;
        }
        let voulus: Vec<WantedAffix> = s
            .iter()
            .map(|&k| {
                let a = &pool.affixes[retenus[k].affixe];
                WantedAffix {
                    group: a.group,
                    family: a.family_id,
                    max_tier: retenus[k].max_tier,
                    nature: Default::default(),
                }
            })
            .collect();
        let demande = DemandePlan {
            rune: None,
            base_id: base.id.clone(),
            ilvl,
            voulus,
            exclues: vec![],
            objet_depart: texte_depart.clone(),
            stock: None,
            finitions: Default::default(),
        };
        let Ok((r, _)) = atelier::planifier_avec(&demande, table, annuler, ESSAIS) else {
            return None;
        };
        if !r.plan.expected_cost.is_finite() {
            return None;
        }
        let poids_approx = !r.complet || r.poids_approximatifs || r.poids_reportes > 0;
        // Objet obtenu : implicites de la cible + mods visés à leur borne basse.
        let gain = actuel.filter(|_| porte.is_some()).and_then(|a| {
            let apres: Vec<String> = raw_cible
                .iter()
                .enumerate()
                .filter(|(i, _)| !expl.iter().any(|(j, _)| j == i))
                .map(|(_, l)| (*l).to_string())
                .chain(s.iter().flat_map(|&k| {
                    mods[k]
                        .minimum
                        .split(" / ")
                        .map(str::to_string)
                        .collect::<Vec<_>>()
                }))
                .collect();
            comparaison::amelioration(a, emplacement, &apres).ok()
        });
        let gain_approx = gain.as_ref().is_some_and(|g| g.approximatif);
        let mc = r.plan.mc.as_ref();
        let premiere_etape = match r.plan.nodes.get(&r.plan.root_id) {
            Some(CraftNode::Action(n)) => Some(n.action.label.clone()),
            _ => None,
        };
        Some((
            Variante {
                mods: s.clone(),
                sans: (0..retenus.len())
                    .filter(|k| !s.contains(k))
                    .map(|k| mods[k].cible.clone())
                    .collect(),
                // Depuis un objet en possession, la première base est déjà payée.
                cout_moyen: r.plan.expected_cost
                    + if texte_depart.is_some() {
                        0.0
                    } else {
                        r.plan.base_cost
                    },
                cout_median: mc.map(|m| m.median_cost),
                cout_p90: mc.map(|m| m.p90_cost),
                chance_budget: mc.map(|m| m.success_probability(budget)),
                gain_dps: gain.as_ref().and_then(|g| g.gain_dps()),
                gain_ehp: gain.as_ref().map(|g| g.gain_ehp()),
                gain: gain.as_ref().map(|g| g.gain()),
                premiere_etape,
                demande,
            },
            poids_approx || gain_approx,
        ))
    };
    let chance = |v: &Variante| {
        v.chance_budget.unwrap_or(if v.cout_moyen <= budget {
            CHANCE_MINIMALE
        } else {
            0.0
        })
    };
    // L'objet complet d'abord ; les versions allégées seulement s'il dépasse le budget.
    let complet = evaluer(&ensembles[0]).map(|(v, a)| {
        approximatif |= a;
        v
    });
    let complet_tient = complet
        .as_ref()
        .is_some_and(|v| chance(v) >= CHANCE_MINIMALE);
    let allegees: Vec<Option<(Variante, bool)>> = if complet_tient {
        Vec::new()
    } else {
        ensembles[1..].par_iter().map(evaluer).collect()
    };
    if annuler.load(Ordering::Relaxed) {
        return Err(ErreurGeneration::Interrompu);
    }
    let mut allegees: Vec<Variante> = allegees
        .into_iter()
        .flatten()
        .map(|(v, a)| {
            approximatif |= a;
            v
        })
        .filter(|v| chance(v) >= CHANCE_MINIMALE)
        .collect();
    allegees.sort_by(|a, b| {
        b.gain
            .unwrap_or(0.0)
            .total_cmp(&a.gain.unwrap_or(0.0))
            .then(a.cout_moyen.total_cmp(&b.cout_moyen))
    });
    allegees.truncate(ALLEGEES);

    Ok(Generation {
        emplacement: emplacement.to_string(),
        objet: o.nom.clone().unwrap_or_else(|| nom_base.clone()),
        base: base.nom,
        base_id: base.id,
        classe: base.classe,
        depuis_objet: texte_depart.is_some(),
        ilvl,
        ilvl_suppose,
        budget,
        mods,
        ecartes,
        realiste,
        complet,
        allegees,
        porte: porte.map(|p| p.nom.clone().or_else(|| p.base.clone()).unwrap_or_default()),
        dps_calcule,
        approximatif,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pob::lire_xml;

    fn build(casque: Option<&str>) -> BuildPob {
        let item = casque.map_or(String::new(), |c| format!("<Item id=\"2\">{c}</Item>"));
        let slot = if casque.is_some() {
            r#"<Slot name="Helmet" itemId="2"/>"#
        } else {
            ""
        };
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
{item}
<ItemSet id="1"><Slot name="Weapon 1" itemId="1"/>{slot}</ItemSet>
</Items>
</PathOfBuilding2>"#
        );
        lire_xml(&xml).unwrap()
    }

    const PORTE: &str = "Rarity: RARE\nGrim Veil\nTwig Circlet\nItem Level: 82\nImplicits: 0\n+90 to maximum Life\n+32% to Fire Resistance\n";
    const CIBLE: &str = "Rarity: RARE\nDread Crown\nTwig Circlet\nItem Level: 82\nImplicits: 0\n+160 to maximum Life\n+42% to Fire Resistance\n+43% to Cold Resistance\n+44% to Lightning Resistance\n";

    #[test]
    fn genere_l_objet_complet_depuis_une_base_neuve() {
        let t0 = std::time::Instant::now();
        let g = generer(
            Some(&build(Some(PORTE))),
            &build(Some(CIBLE)),
            "Helmet",
            100_000.0,
            None,
            &Depart::BaseCible,
            &TablePrix::indicative(),
            &AtomicBool::new(false),
        )
        .unwrap();
        eprintln!("{:.1} s", t0.elapsed().as_secs_f64());
        assert_eq!(g.base, "Twig Circlet");
        assert_eq!(g.mods.len(), 4, "{:?}", g.mods);
        assert!(g.realiste, "{:?}", g.ecartes);
        let c = g.complet.as_ref().expect("plan de l'objet complet");
        eprintln!(
            "coût {:.1} médian {:?} chance {:?} gain {:?} {:?}",
            c.cout_moyen, c.cout_median, c.chance_budget, c.gain, c.premiere_etape
        );
        assert_eq!(c.mods, vec![0, 1, 2, 3]);
        assert!(c.demande.objet_depart.is_none());
        assert!(c.gain.is_some_and(|x| x > 0.0));
        // Budget large : l'objet complet tient, pas de version allégée.
        assert!(g.allegees.is_empty());
    }

    #[test]
    fn budget_serre_propose_des_versions_allegees() {
        let g = generer(
            None,
            &build(Some(CIBLE)),
            "Helmet",
            1.0,
            Some(82),
            &Depart::BaseCible,
            &TablePrix::indicative(),
            &AtomicBool::new(false),
        )
        .unwrap();
        let c = g.complet.as_ref().unwrap();
        assert!(c.chance_budget.unwrap() < CHANCE_MINIMALE);
        assert!(c.gain.is_none() && g.porte.is_none());
        for v in &g.allegees {
            assert_eq!(v.mods.len(), 3);
            assert_eq!(v.sans.len(), 1);
            assert!(v.chance_budget.unwrap() >= CHANCE_MINIMALE);
        }
    }

    #[test]
    fn cible_irrealiste_ramenee_a_la_variante_faisable() {
        // Quatre suffixes de résistance (3 au plus sur un casque), un mod de bâton et un palier
        // trop haut pour un niveau d'objet 20.
        let cible = "Rarity: RARE\nDread Crown\nTwig Circlet\nImplicits: 0\n+160 to maximum Life\n+42% to Fire Resistance\n+43% to Cold Resistance\n+44% to Lightning Resistance\n+20% to Chaos Resistance\n+3 to Level of all Spell Skills\n";
        let g = generer(
            None,
            &build(Some(cible)),
            "Helmet",
            100_000.0,
            Some(20),
            &Depart::BaseCible,
            &TablePrix::indicative(),
            &AtomicBool::new(false),
        )
        .unwrap();
        eprintln!("{:?}\n{:?}", g.mods, g.ecartes);
        assert!(!g.realiste);
        assert!(g.mods.iter().filter(|m| !m.prefixe).count() <= 3);
        assert!(g.mods.iter().any(|m| m.plafonne), "{:?}", g.mods);
        assert!(g.ecartes.iter().any(|e| matches!(
            e.raison,
            RaisonEcart::TropDeMods {
                prefixe: false,
                maximum: 3
            }
        )));
        assert!(
            g.ecartes
                .iter()
                .any(|e| e.raison == RaisonEcart::HorsBase && e.cible.contains("Spell Skills"))
        );
    }

    #[test]
    fn base_choisie_de_la_meme_classe_seulement() {
        let bases = atelier::bases().unwrap();
        let casque = bases.iter().find(|b| b.nom == "Twig Circlet").unwrap();
        let autre_classe = bases.iter().find(|b| b.classe != casque.classe).unwrap();
        assert!(matches!(
            generer(
                None,
                &build(Some(CIBLE)),
                "Helmet",
                100_000.0,
                Some(82),
                &Depart::Base(autre_classe.id.clone()),
                &TablePrix::indicative(),
                &AtomicBool::new(false)
            ),
            Err(ErreurGeneration::AutreClasse(_, _))
        ));
        // Depuis un objet copié : la base et le niveau d'objet viennent de la copie, pas d'achat de base.
        let copie = "Item Class: Helmets\nRarity: Normal\nTwig Circlet\n--------\nItem Level: 81\n--------\n";
        let g = generer(
            None,
            &build(Some(CIBLE)),
            "Helmet",
            100_000.0,
            None,
            &Depart::Objet(copie.into()),
            &TablePrix::indicative(),
            &AtomicBool::new(false),
        )
        .unwrap();
        assert!(g.depuis_objet);
        assert_eq!(g.ilvl, 81);
        assert!(g.complet.unwrap().demande.objet_depart.is_some());
    }

    #[test]
    fn unique_ou_emplacement_vide() {
        let unique =
            "Rarity: UNIQUE\nCrown of Thorns\nTwig Circlet\nImplicits: 0\n+30 to maximum Life\n";
        assert!(matches!(
            generer(
                None,
                &build(Some(unique)),
                "Helmet",
                50.0,
                None,
                &Depart::BaseCible,
                &TablePrix::indicative(),
                &AtomicBool::new(false)
            ),
            Err(ErreurGeneration::CibleUnique(_))
        ));
        assert!(matches!(
            generer(
                None,
                &build(None),
                "Helmet",
                50.0,
                None,
                &Depart::BaseCible,
                &TablePrix::indicative(),
                &AtomicBool::new(false)
            ),
            Err(ErreurGeneration::PasDeCible)
        ));
    }
}
