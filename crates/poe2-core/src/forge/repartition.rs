//! Répartition d'un budget sur tout l'équipement (Copilot, idée n°7 du 29/12/2026, lot 1 : PoE 2,
//! sans personnage cible).
//!
//! Le joueur donne un budget global. Pour chaque objet porté que la Forge sait reprendre, Augur
//! calcule les crafts du [craft proposé sans cible](super::proposition::options_sans_cible) (tous
//! ceux qui ont au moins une chance sur deux de finir dans le budget, du moins cher au meilleur),
//! puis choisit **au plus un craft par emplacement** pour que la somme des gains soit la plus haute
//! possible sans que la somme des coûts moyens dépasse le budget (problème du sac à dos à choix
//! multiples, résolu exactement par programmation dynamique sur le budget découpé en
//! [`PAS`] parts).
//!
//! Contrairement au plan du build (lot B, [`super::plan_build`]), qui garde une seule voie par pièce
//! puis remplit le budget dans l'ordre, la répartition peut prendre un craft moins cher sur une pièce
//! pour en financer un autre ailleurs : c'est le meilleur partage du budget, pas le meilleur craft de
//! chaque pièce.

use super::prix::TablePrix;
use super::proposition::{self, CraftPropose, ErreurProposition};
use crate::pob::BuildPob;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};

/// Nombre de parts du budget pour le sac à dos : un coût est arrondi à la part supérieure, donc le
/// total choisi ne dépasse jamais le budget (au pire 1/PAS du budget de marge perdue par pièce).
pub const PAS: usize = 2_000;

/// Ce qu'Augur conseille pour un emplacement.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Part<C = CraftPropose> {
    pub emplacement: String,
    /// Objet porté.
    pub objet: String,
    pub base: String,
    /// Craft retenu dans la répartition (`None` : rien sur cette pièce).
    pub craft: Option<C>,
    /// Le meilleur craft de la pièce seule, s'il diffère du craft retenu (plus cher, plus de gain) :
    /// pour montrer ce que la répartition a sacrifié.
    pub meilleur_seul: Option<C>,
    /// Crafts calculés pour cette pièce (dans le budget, gain positif).
    pub options: usize,
    /// Coût médian du craft le moins cher calculé (même hors budget), pour dire quel budget il faut.
    pub moins_cher: Option<f64>,
    /// Pourquoi rien n'est calculable (base inconnue, rien à gagner…).
    pub raison: Option<String>,
    pub approximatif: bool,
    /// Achat retenu à la place d'un craft (lot 2 : site de trade), exclusif de `craft`.
    pub achat: Option<Achat>,
    /// Achat le plus rentable trouvé (gain par unité), quand il n'est pas retenu.
    pub meilleur_achat: Option<Achat>,
    /// Objets en vente comparés pour cette pièce (gain positif, prix connu).
    pub achats: usize,
}

/// Un objet en vente sur le site de trade, comparé à l'objet porté (lot 2).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Achat {
    /// Nom et base de l'objet.
    pub objet: String,
    pub base: String,
    /// Mods de l'objet.
    pub lignes: Vec<String>,
    /// Prix dans la monnaie des calculs (Exalted en PoE 2, Chaos en PoE 1).
    pub prix: f64,
    /// Prix demandé par le vendeur, dans sa devise.
    pub montant: f64,
    pub devise: String,
    pub gain_dps: Option<f64>,
    pub gain_ehp: f64,
    pub gain: f64,
    pub vendeur: Option<String>,
    /// Message à envoyer au vendeur (échange en personne).
    pub whisper: Option<String>,
    pub instant: bool,
    /// Gain approximatif (une partie du build ou de l'objet n'est pas traduite).
    pub approximatif: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Repartition<C = CraftPropose> {
    pub budget: f64,
    /// Pièces avec un craft retenu (gain décroissant), puis les autres.
    pub parts: Vec<Part<C>>,
    /// Somme des coûts moyens des crafts retenus.
    pub cout: f64,
    /// Somme des gains (approximative : les gains de pièces différentes ne s'additionnent pas
    /// exactement).
    pub gain: f64,
    /// Ce que donnerait le meilleur craft de chaque pièce, sans limite de budget global.
    pub cout_sans_limite: f64,
    pub gain_sans_limite: f64,
    /// DPS calculé par le moteur (sinon seul l'EHP compte).
    pub dps_calcule: bool,
    /// Achats comparés au craft (site de trade interrogé).
    pub avec_achats: bool,
    /// Le site de trade a arrêté la recherche (limite GGG, réseau) : les pièces suivantes n'ont pas
    /// d'achat comparé.
    pub achats_interrompus: Option<String>,
}

/// Choix d'au plus une option par groupe, coût total ≤ `budget`, somme des valeurs maximale. Les
/// options sont des paires (coût, valeur). Renvoie l'indice choisi dans chaque groupe.
pub fn sac_a_dos(groupes: &[Vec<(f64, f64)>], budget: f64) -> Vec<Option<usize>> {
    if !(budget.is_finite() && budget > 0.0) {
        return vec![None; groupes.len()];
    }
    let part = budget / PAS as f64;
    let poids = |c: f64| -> Option<usize> {
        let u = (c.max(0.0) / part - 1e-9).ceil();
        (u.is_finite() && u <= PAS as f64).then_some(u as usize)
    };
    // meilleur[b] = (valeur, -coût réel) pour au plus b parts ; choix[g][b] = option prise au groupe g.
    let mut meilleur: Vec<(f64, f64)> = vec![(0.0, 0.0); PAS + 1];
    let mut choix: Vec<Vec<Option<usize>>> = Vec::with_capacity(groupes.len());
    let mieux =
        |a: (f64, f64), b: (f64, f64)| a.0 > b.0 + 1e-9 || ((a.0 - b.0).abs() <= 1e-9 && a.1 > b.1);
    for g in groupes {
        let mut suivant = meilleur.clone();
        let mut c_g = vec![None; PAS + 1];
        for (k, &(cout, valeur)) in g.iter().enumerate() {
            let Some(w) = poids(cout) else { continue };
            if valeur <= 0.0 {
                continue;
            }
            for b in w..=PAS {
                let base = meilleur[b - w];
                let cand = (base.0 + valeur, base.1 - cout);
                if mieux(cand, suivant[b]) {
                    suivant[b] = cand;
                    c_g[b] = Some(k);
                }
            }
        }
        meilleur = suivant;
        choix.push(c_g);
    }
    // Remontée : au groupe g, l'option prise à b parts, puis b diminue de son poids.
    let mut res = vec![None; groupes.len()];
    let mut b = PAS;
    for g in (0..groupes.len()).rev() {
        if let Some(k) = choix[g][b] {
            res[g] = Some(k);
            b -= poids(groupes[g][k].0).unwrap_or(0);
        }
    }
    res
}

/// Choix du plan du build (avec cible) pour une pièce.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChoixPiece {
    /// Option affichée : celle retenue dans le budget, sinon la plus rentable (gain par unité).
    pub option: Option<usize>,
    pub dans_budget: bool,
    /// Rang dans la liste de courses (1 = à faire en premier).
    pub rang: Option<usize>,
}

/// Gain par unité de coût (coût borné à 1 pour ne pas exploser).
pub fn rendement(gain: Option<f64>, cout: f64) -> f64 {
    gain.unwrap_or(0.0) / cout.max(1.0)
}

/// Plan du build avec cible : pour chaque pièce, ses options (coût, gain ; gain `None` pour un
/// emplacement vide). Les emplacements vides (`vides`) passent d'abord, du moins cher au plus cher :
/// chacun prend sa première option qui tient (les options sont données de la meilleure à la plus
/// légère). Le reste du budget va aux autres pièces par [`sac_a_dos`] (au plus une option chacune,
/// gain total maximal). Une pièce non financée affiche son option la plus rentable, hors budget.
pub fn choisir_plan(
    groupes: &[Vec<(f64, Option<f64>)>],
    vides: &[bool],
    budget: f64,
) -> Vec<ChoixPiece> {
    let n = groupes.len();
    let mut res = vec![
        ChoixPiece {
            option: None,
            dans_budget: false,
            rang: None,
        };
        n
    ];
    let mut reste = if budget.is_finite() {
        budget.max(0.0)
    } else {
        0.0
    };
    // Emplacements vides, du moins cher (option la moins chère) au plus cher.
    let moins_cher =
        |g: &Vec<(f64, Option<f64>)>| g.iter().map(|o| o.0).fold(f64::INFINITY, f64::min);
    let mut vides_ord: Vec<usize> = (0..n)
        .filter(|&i| vides.get(i).copied().unwrap_or(false) && !groupes[i].is_empty())
        .collect();
    vides_ord.sort_by(|&a, &b| moins_cher(&groupes[a]).total_cmp(&moins_cher(&groupes[b])));
    let mut rang = 0;
    for &i in &vides_ord {
        if let Some(k) = groupes[i].iter().position(|o| o.0 <= reste + 1e-9) {
            reste -= groupes[i][k].0;
            rang += 1;
            res[i] = ChoixPiece {
                option: Some(k),
                dans_budget: true,
                rang: Some(rang),
            };
        }
    }
    // Les autres : sac à dos sur le reste.
    let autres: Vec<usize> = (0..n)
        .filter(|&i| !vides.get(i).copied().unwrap_or(false))
        .collect();
    let g: Vec<Vec<(f64, f64)>> = autres
        .iter()
        .map(|&i| {
            groupes[i]
                .iter()
                .map(|o| (o.0, o.1.unwrap_or(0.0)))
                .collect()
        })
        .collect();
    let pris = sac_a_dos(&g, reste);
    let mut finances: Vec<usize> = Vec::new();
    for (j, &i) in autres.iter().enumerate() {
        if let Some(k) = pris[j] {
            res[i].option = Some(k);
            res[i].dans_budget = true;
            finances.push(i);
        }
    }
    let r = |res: &[ChoixPiece], i: usize| {
        let k = res[i].option.unwrap_or(0);
        let o = groupes[i][k];
        rendement(o.1, o.0)
    };
    finances.sort_by(|&a, &b| r(&res, b).total_cmp(&r(&res, a)));
    for i in finances {
        rang += 1;
        res[i].rang = Some(rang);
    }
    // Pièces non financées : l'option la plus rentable, hors budget, classées après.
    let mut hors: Vec<usize> = (0..n)
        .filter(|&i| !res[i].dans_budget && !groupes[i].is_empty())
        .collect();
    for &i in &hors {
        let vide = vides.get(i).copied().unwrap_or(false);
        res[i].option = if vide {
            Some(0)
        } else {
            groupes[i]
                .iter()
                .enumerate()
                .max_by(|a, b| rendement(a.1.1, a.1.0).total_cmp(&rendement(b.1.1, b.1.0)))
                .map(|(k, _)| k)
        };
    }
    hors.sort_by(|&a, &b| r(&res, b).total_cmp(&r(&res, a)));
    for i in hors {
        rang += 1;
        res[i].rang = Some(rang);
    }
    res
}

/// Choisit au plus une option par pièce ([`sac_a_dos`]) parmi ses crafts et ses achats, et remplit
/// la réponse ; `cg(craft)` donne (coût moyen, gain). `dps_calcule` et l'état des achats restent à
/// remplir par l'appelant.
pub fn assembler<C: Clone>(
    mut parts: Vec<Part<C>>,
    options: Vec<Vec<C>>,
    achats: Vec<Vec<Achat>>,
    budget: f64,
    cg: impl Fn(&C) -> (f64, f64),
) -> Repartition<C> {
    let mut achats = achats;
    achats.resize(options.len(), Vec::new());
    let groupes: Vec<Vec<(f64, f64)>> = options
        .iter()
        .zip(&achats)
        .map(|(o, a)| {
            o.iter()
                .map(&cg)
                .chain(a.iter().map(|x| (x.prix, x.gain)))
                .collect()
        })
        .collect();
    let pris = sac_a_dos(&groupes, budget);
    let (mut cout, mut gain, mut cout_sans_limite, mut gain_sans_limite) = (0.0, 0.0, 0.0, 0.0);
    for (((part, opts), achs), (g, k)) in parts
        .iter_mut()
        .zip(options)
        .zip(achats)
        .zip(groupes.iter().zip(pris))
    {
        part.achats = achs.len();
        // Meilleure option de la pièce seule (craft ou achat) : le plus de gain, puis le moins cher.
        if let Some(m) = g
            .iter()
            .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.total_cmp(&a.0)))
        {
            cout_sans_limite += m.0;
            gain_sans_limite += m.1;
        }
        let meilleur_craft = opts.iter().enumerate().max_by(|a, b| {
            cg(a.1)
                .1
                .total_cmp(&cg(b.1).1)
                .then(cg(b.1).0.total_cmp(&cg(a.1).0))
        });
        let meilleur_achat = achs.iter().enumerate().max_by(|a, b| {
            rendement(Some(a.1.gain), a.1.prix).total_cmp(&rendement(Some(b.1.gain), b.1.prix))
        });
        let (cout_pris, gain_pris) = k.map_or((0.0, 0.0), |k| g[k]);
        cout += cout_pris;
        gain += gain_pris;
        match k {
            Some(k) if k < opts.len() => {
                part.meilleur_seul = meilleur_craft
                    .filter(|(j, m)| *j != k && cg(m).1 > gain_pris + 1e-9)
                    .map(|(_, m)| m.clone());
                part.meilleur_achat = meilleur_achat.map(|(_, a)| a.clone());
                part.craft = Some(opts[k].clone());
            }
            Some(k) => {
                let j = k - opts.len();
                part.meilleur_seul = meilleur_craft
                    .filter(|(_, m)| cg(m).1 > gain_pris + 1e-9)
                    .map(|(_, m)| m.clone());
                part.meilleur_achat = meilleur_achat
                    .filter(|(i, _)| *i != j)
                    .map(|(_, a)| a.clone());
                part.achat = Some(achs[j].clone());
            }
            None => {
                // Rien de retenu alors qu'une option existe : le budget est pris ailleurs.
                part.meilleur_seul = meilleur_craft.map(|(_, m)| m.clone());
                part.meilleur_achat = meilleur_achat.map(|(_, a)| a.clone());
            }
        }
    }
    let gain_part = |p: &Part<C>| {
        p.craft
            .as_ref()
            .map(|c| cg(c).1)
            .or(p.achat.as_ref().map(|a| a.gain))
    };
    parts.sort_by(|a, b| match (gain_part(a), gain_part(b)) {
        (Some(x), Some(y)) => y.total_cmp(&x),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => a.raison.is_some().cmp(&b.raison.is_some()),
    });
    Repartition {
        budget,
        parts,
        cout,
        gain,
        cout_sans_limite,
        gain_sans_limite,
        dps_calcule: false,
        avec_achats: false,
        achats_interrompus: None,
    }
}

/// Achats d'une pièce depuis les objets en vente : gain calculé par `gain(objet)` (`None` : pas
/// calculable), prix converti par `prix(objet)` (`None` : devise inconnue). Gardés : gain d'au
/// moins [`super::proposition::GAIN_MIN`], prix connu.
pub fn achats_depuis(
    annonces: &[crate::cote::ObjetAnnonce],
    prix: impl Fn(&crate::cote::ObjetAnnonce) -> Option<f64>,
    mut gain: impl FnMut(&crate::cote::ObjetAnnonce) -> Option<(Option<f64>, f64, bool)>,
) -> Vec<Achat> {
    annonces
        .iter()
        .filter_map(|a| {
            let p = prix(a).filter(|p| p.is_finite() && *p > 0.0)?;
            let (dps, ehp, approximatif) = gain(a)?;
            let total = dps.unwrap_or(0.0) + ehp;
            (total >= super::proposition::GAIN_MIN).then(|| Achat {
                objet: a.nom.clone(),
                base: a.base.clone(),
                lignes: a.lignes.clone(),
                prix: p,
                montant: a.montant,
                devise: a.devise.clone(),
                gain_dps: dps,
                gain_ehp: ehp,
                gain: total,
                vendeur: a.vendeur.clone(),
                whisper: a.whisper.clone(),
                instant: a.instant,
                approximatif,
            })
        })
        .collect()
}

/// Gain d'un objet en vente à `emplacement` (PoE 2) : (gain DPS %, gain EHP %, approximatif),
/// calculé comme le craft (moteur d'Augur), avec les défenses lues sur l'annonce.
pub fn gain_annonce(
    actuel: &BuildPob,
    emplacement: &str,
    classe: &str,
    annonce: &crate::cote::ObjetAnnonce,
) -> Option<(Option<f64>, f64, bool)> {
    if annonce.corrompu && annonce.lignes.is_empty() {
        return None;
    }
    let objet = crate::comparaison::ObjetCompare {
        classe,
        nom: &annonce.nom,
        base: Some(&annonce.base),
        qualite: annonce.qualite,
        lignes: &annonce.lignes,
        defenses: crate::comparaison::defense::DefensesLocales::depuis_proprietes(
            annonce
                .proprietes
                .iter()
                .map(|(n, v)| (n.as_str(), v.as_str())),
        ),
    };
    let a = crate::comparaison::amelioration_objet(actuel, emplacement, &objet).ok()?;
    Some((a.gain_dps(), a.gain_ehp(), a.approximatif))
}

/// Répartit `budget` Exalted sur l'équipement porté. `progression(fait, total, emplacement)` est
/// appelé avant chaque emplacement.
pub fn repartir(
    actuel: &BuildPob,
    budget: f64,
    table: &TablePrix,
    annuler: &AtomicBool,
    progression: &(dyn Fn(usize, usize, &str) + Sync),
    mut acheter: impl FnMut(&str) -> Vec<Achat>,
) -> Result<Repartition, ErreurProposition> {
    let emplacements = proposition::emplacements_craftables(actuel);
    let total = emplacements.len();
    let mut parts: Vec<Part> = Vec::with_capacity(total);
    let mut options: Vec<Vec<CraftPropose>> = Vec::with_capacity(total);
    let mut achats: Vec<Vec<Achat>> = Vec::with_capacity(total);
    for (i, e) in emplacements.iter().enumerate() {
        if annuler.load(Ordering::Relaxed) {
            return Err(ErreurProposition::Interrompu);
        }
        progression(i, total, &e.emplacement);
        let mut part = Part {
            emplacement: e.emplacement.clone(),
            objet: e.objet.clone(),
            base: e.base.clone(),
            craft: None,
            meilleur_seul: None,
            options: 0,
            moins_cher: None,
            raison: None,
            approximatif: false,
            achat: None,
            meilleur_achat: None,
            achats: 0,
        };
        match proposition::options_sans_cible(actuel, &e.emplacement, budget, table, annuler) {
            Ok(p) => {
                part.options = p.crafts.len();
                part.moins_cher = p.moins_cher;
                part.approximatif = p.approximatif;
                if p.crafts.is_empty() {
                    part.raison = Some("aucun craft rentable dans ce budget".into());
                }
                options.push(p.crafts);
            }
            Err(ErreurProposition::Interrompu) => return Err(ErreurProposition::Interrompu),
            Err(err) => {
                part.raison = Some(err.to_string());
                options.push(Vec::new());
            }
        }
        // Achats comparés (site de trade), une fois les crafts calculés.
        achats.push(acheter(&e.emplacement));
        parts.push(part);
    }
    progression(total, total, "");

    let mut r = assembler(parts, options, achats, budget, |c| (c.cout_moyen, c.gain));
    let dps_calcule = crate::comparaison::competence_comparee(actuel).is_some_and(|(_, _, s)| s);
    r.dps_calcule = dps_calcule;
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pob::lire_xml;
    use std::sync::Mutex;

    #[test]
    fn sac_a_dos_partage_le_budget() {
        // Pièce A : 6 Ex → 10 % ou 2 Ex → 6 % ; pièce B : 6 Ex → 9 % ou 3 Ex → 5 %. Budget 8 : un
        // glouton qui prend d'abord le meilleur craft de A (10 %) n'a plus que 2 Ex pour B (rien),
        // l'optimum est A à 6 % + B à 9 % (15 %).
        let g = vec![vec![(6.0, 10.0), (2.0, 6.0)], vec![(6.0, 9.0), (3.0, 5.0)]];
        assert_eq!(sac_a_dos(&g, 8.0), vec![Some(1), Some(0)]);
        // Budget 12 : les deux meilleurs (19 %).
        assert_eq!(sac_a_dos(&g, 12.0), vec![Some(0), Some(0)]);
        // Budget 1 : rien ne tient.
        assert_eq!(sac_a_dos(&g, 1.0), vec![None, None]);
        // Budget 5 : A à 6 % (2) + B à 5 % (3).
        assert_eq!(sac_a_dos(&g, 5.0), vec![Some(1), Some(1)]);
    }

    #[test]
    fn plan_vides_d_abord_puis_sac_a_dos() {
        // Pièce 0 vide (complet 5, léger 2) ; pièces 1 et 2 : comme le premier test du sac à dos.
        let g = vec![
            vec![(5.0, None), (2.0, None)],
            vec![(6.0, Some(10.0)), (2.0, Some(6.0))],
            vec![(6.0, Some(9.0)), (3.0, Some(5.0))],
        ];
        let v = [true, false, false];
        // Budget 13 : le vide prend le complet (5), reste 8 → pièce 1 légère + pièce 2 complète.
        let c = choisir_plan(&g, &v, 13.0);
        assert_eq!(c[0].option, Some(0));
        assert_eq!(c[0].rang, Some(1));
        assert_eq!((c[1].option, c[2].option), (Some(1), Some(0)));
        assert!(c.iter().all(|x| x.dans_budget));
        // Budget 4 : le vide prend la version légère (2), reste 2 → pièce 1 légère.
        let c = choisir_plan(&g, &v, 4.0);
        assert_eq!(c[0].option, Some(1));
        assert_eq!(c[1].option, Some(1));
        assert!(c[1].dans_budget);
        // La pièce 2 n'est pas financée : son option la plus rentable (5/3 > 9/6), hors budget.
        assert!(!c[2].dans_budget);
        assert_eq!(c[2].option, Some(1));
        assert_eq!(c[2].rang, Some(3));
        // Budget 1 : rien ne passe, tout est classé hors budget.
        let c = choisir_plan(&g, &v, 1.0);
        assert!(c.iter().all(|x| !x.dans_budget && x.rang.is_some()));
    }

    #[test]
    fn sac_a_dos_ne_depasse_jamais_le_budget() {
        let g = vec![
            vec![(3.3333, 4.0), (1.1, 1.0)],
            vec![(3.3334, 4.0)],
            vec![(3.3334, 4.0), (0.0004, 0.1)],
        ];
        let r = sac_a_dos(&g, 10.0);
        let total: f64 = r
            .iter()
            .zip(&g)
            .filter_map(|(k, o)| k.map(|k| o[k].0))
            .sum();
        assert!(total <= 10.0 + 1e-9, "{total}");
        assert_eq!(sac_a_dos(&[], 10.0), Vec::<Option<usize>>::new());
        assert_eq!(sac_a_dos(&g, f64::NAN), vec![None, None, None]);
    }

    fn build(objets: &[(&str, &str)]) -> BuildPob {
        let items: String = objets
            .iter()
            .enumerate()
            .map(|(i, (_, t))| format!("<Item id=\"{}\">{t}</Item>\n", i + 2))
            .collect();
        let slots: String = objets
            .iter()
            .enumerate()
            .map(|(i, (s, _))| format!("<Slot name=\"{s}\" itemId=\"{}\"/>", i + 2))
            .collect();
        let xml = format!(
            r#"<PathOfBuilding2>
<Build level="90" className="Sorceress" ascendClassName="Stormweaver" mainSocketGroup="1"/>
<Tree activeSpec="1"><Spec nodes="" treeVersion="0_5"/></Tree>
<Skills activeSkillSet="1"><SkillSet id="1">
<Skill enabled="true" mainActiveSkill="1">
<Gem nameSpec="Lightning Bolt" skillId="LightningBoltPlayer" level="20" quality="0"/>
</Skill></SkillSet></Skills>
<Items activeItemSet="1">
{items}
<ItemSet id="1">{slots}</ItemSet>
</Items>
</PathOfBuilding2>"#
        );
        lire_xml(&xml).unwrap()
    }

    const CASQUE: &str = "Rarity: RARE\nGrim Veil\nTwig Circlet\nItem Level: 82\nImplicits: 0\n+90 to maximum Life\n+32% to Fire Resistance\n";
    const BOTTES: &str = "Rarity: RARE\nGale Track\nStraw Sandals\nItem Level: 82\nImplicits: 0\n+60 to maximum Life\n+20% to Cold Resistance\n";
    const ANNEAU_UNIQUE: &str =
        "Rarity: UNIQUE\nBlackheart\nIron Ring\nImplicits: 0\n+30 to maximum Life\n";

    #[test]
    fn repartit_le_budget_sur_les_pieces() {
        let actuel = build(&[
            ("Helmet", CASQUE),
            ("Boots", BOTTES),
            ("Ring 1", ANNEAU_UNIQUE),
        ]);
        let vus = Mutex::new(Vec::new());
        let table = TablePrix::indicative();
        let t0 = std::time::Instant::now();
        let r = repartir(
            &actuel,
            200.0,
            &table,
            &AtomicBool::new(false),
            &|i, n, e| vus.lock().unwrap().push((i, n, e.to_string())),
            |_| Vec::new(),
        )
        .unwrap();
        eprintln!("{:.1} s", t0.elapsed().as_secs_f64());
        for p in &r.parts {
            eprintln!(
                "{} {:?} options {} meilleur seul {:?} raison {:?}",
                p.emplacement,
                p.craft.as_ref().map(|c| (c.cout_moyen, c.gain)),
                p.options,
                p.meilleur_seul.as_ref().map(|c| (c.cout_moyen, c.gain)),
                p.raison
            );
        }
        // L'unique n'est pas repris : seuls le casque et les bottes sont parcourus.
        let vus = vus.into_inner().unwrap();
        assert_eq!(vus.len(), 3);
        assert_eq!(r.parts.len(), 2);
        assert!(r.cout <= 200.0 + 1e-6);
        assert!(r.gain > 0.0);
        assert!(r.gain <= r.gain_sans_limite + 1e-9);
        let somme: f64 = r
            .parts
            .iter()
            .filter_map(|p| p.craft.as_ref())
            .map(|c| c.cout_moyen)
            .sum();
        assert!((somme - r.cout).abs() < 1e-6);
        // Pièces retenues d'abord, par gain décroissant.
        let gains: Vec<f64> = r
            .parts
            .iter()
            .filter_map(|p| p.craft.as_ref())
            .map(|c| c.gain)
            .collect();
        assert!(gains.windows(2).all(|w| w[0] >= w[1]));

        // Budget serré : la répartition reste sous le budget et ne fait pas mieux que sans limite.
        let serre = repartir(
            &actuel,
            2.0,
            &table,
            &AtomicBool::new(false),
            &|_, _, _| {},
            |_| Vec::new(),
        )
        .unwrap();
        assert!(serre.cout <= 2.0 + 1e-6);
        assert!(serre.gain <= r.gain + 1e-9);
    }

    #[test]
    fn arret_demande() {
        let actuel = build(&[("Helmet", CASQUE)]);
        let r = repartir(
            &actuel,
            100.0,
            &TablePrix::indicative(),
            &AtomicBool::new(true),
            &|_, _, _| {},
            |_| Vec::new(),
        );
        assert!(matches!(r, Err(ErreurProposition::Interrompu)));
    }

    #[test]
    fn serialise_en_camel_case() {
        let r: Repartition = Repartition {
            budget: 1.0,
            parts: vec![],
            cout: 0.0,
            gain: 0.0,
            cout_sans_limite: 0.0,
            gain_sans_limite: 0.0,
            dps_calcule: false,
            avec_achats: true,
            achats_interrompus: None,
        };
        let v = serde_json::to_value(r).unwrap();
        assert!(v.get("coutSansLimite").is_some() && v.get("dpsCalcule").is_some());
    }

    fn achat(prix: f64, gain: f64) -> Achat {
        Achat {
            objet: format!("Objet à {prix}"),
            base: "Stocky Mitts".into(),
            lignes: vec![],
            prix,
            montant: prix,
            devise: "exalted".into(),
            gain_dps: None,
            gain_ehp: gain,
            gain,
            vendeur: None,
            whisper: None,
            instant: true,
            approximatif: false,
        }
    }

    fn part(emp: &str) -> Part<(f64, f64)> {
        Part {
            emplacement: emp.into(),
            objet: String::new(),
            base: String::new(),
            craft: None,
            meilleur_seul: None,
            options: 0,
            moins_cher: None,
            raison: None,
            approximatif: false,
            achat: None,
            meilleur_achat: None,
            achats: 0,
        }
    }

    #[test]
    fn achat_compare_au_craft() {
        // Gants : craft 30 Ex → 4 %, achat 20 Ex → 6 % ; casque : craft 10 Ex → 3 %. Budget 30 :
        // l'achat des gants (20) + le craft du casque (10) = 9 %, mieux que le craft des gants seul
        // (budget de 31 : les coûts sont arrondis au-dessus en parts du budget).
        let r = assembler(
            vec![part("Gloves"), part("Helmet")],
            vec![vec![(30.0, 4.0)], vec![(10.0, 3.0)]],
            vec![vec![achat(20.0, 6.0), achat(80.0, 7.0)], vec![]],
            31.0,
            |c| *c,
        );
        assert!((r.gain - 9.0).abs() < 1e-9 && (r.cout - 30.0).abs() < 1e-9);
        let gants = r.parts.iter().find(|p| p.emplacement == "Gloves").unwrap();
        assert_eq!(gants.achat.as_ref().map(|a| a.prix), Some(20.0));
        assert!(gants.craft.is_none());
        // Le craft des gants rapporte moins que l'achat retenu : il n'est pas montré.
        assert!(gants.meilleur_seul.is_none());
        assert_eq!(gants.achats, 2);
        // Sans limite : l'achat à 80 Ex (7 %) + le casque.
        assert!((r.gain_sans_limite - 10.0).abs() < 1e-9);
        let casque = r.parts.iter().find(|p| p.emplacement == "Helmet").unwrap();
        assert_eq!(casque.craft, Some((10.0, 3.0)));
    }

    #[test]
    fn achats_filtres() {
        let a = |nom: &str, montant: f64, devise: &str| crate::cote::ObjetAnnonce {
            nom: nom.into(),
            base: "b".into(),
            lignes: vec![],
            implicites: 0,
            rarete: "Rare".into(),
            proprietes: vec![],
            qualite: None,
            montant,
            devise: devise.into(),
            exalted: None,
            vendeur: None,
            whisper: None,
            instant: true,
            corrompu: false,
        };
        let annonces = [
            a("bon", 2.0, "divine"),
            a("inconnue", 1.0, "?"),
            a("nul", 1.0, "exalted"),
        ];
        let v = achats_depuis(
            &annonces,
            |o| match o.devise.as_str() {
                "divine" => Some(o.montant * 40.0),
                "exalted" => Some(o.montant),
                _ => None,
            },
            |o| Some((Some(if o.nom == "bon" { 3.0 } else { 0.0 }), 0.05, false)),
        );
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].prix, 80.0);
        assert!((v[0].gain - 3.05).abs() < 1e-9);
    }

    #[test]
    fn achat_lu_sur_le_trade_puis_reparti() {
        // Réponse `fetch` au format du site de trade : un casque meilleur que celui porté (plus de
        // vie, même résistance) et un casque moins bon.
        let actuel = build(&[("Helmet", CASQUE), ("Boots", BOTTES)]);
        let fetch = serde_json::json!({ "result": [
            { "listing": { "price": { "amount": 30.0, "currency": "exalted" },
                "account": { "name": "Vendeur#1" }, "whisper": "@Vendeur Hi" },
              "item": { "name": "Doom Veil", "typeLine": "Twig Circlet", "rarity": "Rare",
                "explicitMods": ["+[Life|150] to maximum Life", "+32% to [Resistances|Fire Resistance]"] } },
            { "listing": { "price": { "amount": 1.0, "currency": "divine" } },
              "item": { "name": "Bad Veil", "typeLine": "Twig Circlet", "rarity": "Rare",
                "explicitMods": ["+10 to maximum Life"] } }
        ]});
        let taux = std::collections::BTreeMap::from([
            ("exalted".to_string(), 1.0),
            ("divine".to_string(), 50.0),
        ]);
        let annonces = crate::cote::objets_annonces(&fetch, &taux, None, "online");
        assert_eq!(annonces.len(), 2);
        let achats = achats_depuis(
            &annonces,
            |a| a.exalted,
            |a| gain_annonce(&actuel, "Helmet", "Helmets", a),
        );
        eprintln!(
            "{:?}",
            achats
                .iter()
                .map(|a| (&a.objet, a.prix, a.gain))
                .collect::<Vec<_>>()
        );
        // Seul le meilleur casque rapporte : +60 de vie.
        assert_eq!(achats.len(), 1);
        assert_eq!(achats[0].objet, "Doom Veil");
        assert!(achats[0].gain_ehp > 0.0);
        // Dans la répartition, sans craft : l'achat tient dans 40 Ex et il est retenu.
        let r = assembler(
            vec![part("Helmet")],
            vec![vec![]],
            vec![achats],
            40.0,
            |c: &(f64, f64)| *c,
        );
        assert_eq!(r.parts[0].achat.as_ref().map(|a| a.prix), Some(30.0));
        assert!((r.cout - 30.0).abs() < 1e-9);
    }
}
