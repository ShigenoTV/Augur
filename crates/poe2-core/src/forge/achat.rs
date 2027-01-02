//! « Crafter ou acheter » (demande de Max du 13/11/2026) : la recherche de l'objet visé sur le site de
//! trade, pour comparer son prix au coût espéré du craft.
//!
//! Aucune source publique ne cote les objets Rares (poe.ninja ne cote que les objets échangeables en
//! vrac, et l'API officielle demande un client OAuth que GGG n'accorde plus). Augur prépare donc la
//! recherche de l'objet (même base, chaque mod voulu au tier visé ou mieux) ; l'appli l'ouvre dans le
//! navigateur du joueur, qui lance la recherche et reporte le prix qu'il y voit. Augur n'envoie
//! aucune requête au site de trade.
//!
//! Identifiants des stats (`explicit.stat_…`) : `data/trade-stats.json`, généré par
//! `tools/gamedata/trade_stats.py` (voir `crates/poe2-core/data/README.md` pour l'attribution).

use super::atelier::{self, DemandePlan, ErreurAtelier, PalierAffixe};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::OnceLock;

const TRADE_STATS: &str = include_str!("../../data/trade-stats.json");

#[derive(Debug, Deserialize)]
pub(crate) struct EntreeStat {
    ids: Vec<String>,
    #[serde(default)]
    negate: bool,
    /// Texte fixe sur le site (« … is 0 ») : cherché sans valeur.
    #[serde(default)]
    fixe: bool,
    /// Stat « à option » du site (« # to Level of all Arc Skills » : option 98).
    #[serde(default)]
    option: Option<u32>,
    /// Texte sans nombre qui vaut une valeur (« Curse Enemies with Enfeeble on Block » : 100).
    #[serde(default)]
    valeur: Option<f64>,
    /// Identifiants des autres genres de lignes (implicite, enchantement de corruption, rune,
    /// compétence donnée par l'objet).
    #[serde(default)]
    implicit: Vec<String>,
    #[serde(default)]
    enchant: Vec<String>,
    #[serde(default)]
    rune: Vec<String>,
    #[serde(default)]
    skill: Vec<String>,
}

/// Genre d'une ligne d'objet, pour choisir ses identifiants sur le site de trade.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GenreTrade {
    /// Mod explicite (fracturé, désacralisé compris).
    Explicite,
    Implicite,
    /// Enchantement de corruption.
    Enchantement,
    Rune,
}

impl EntreeStat {
    /// Identifiants de la stat pour une ligne de ce genre (vide : le site ne la cherche pas ainsi).
    fn ids_pour(&self, genre: GenreTrade) -> &[String] {
        match genre {
            GenreTrade::Explicite if self.ids.is_empty() => &self.skill,
            GenreTrade::Explicite => &self.ids,
            // « Grants Skill: Level # Purity of Fire » en implicite : identifiant `skill.`.
            GenreTrade::Implicite if self.implicit.is_empty() => &self.skill,
            GenreTrade::Implicite => &self.implicit,
            GenreTrade::Enchantement => &self.enchant,
            GenreTrade::Rune => &self.rune,
        }
    }
}

/// Texte de mod normalisé → identifiants du site de trade (un fichier par jeu).
#[derive(Debug, Deserialize)]
pub(crate) struct TableStats {
    stats: BTreeMap<String, EntreeStat>,
}

impl TableStats {
    pub(crate) fn lire(json: &str) -> TableStats {
        serde_json::from_str(json).expect("table des stats de trade embarquée valide")
    }
}

fn table() -> &'static TableStats {
    static T: OnceLock<TableStats> = OnceLock::new();
    T.get_or_init(|| serde_json::from_str(TRADE_STATS).expect("trade-stats.json embarqué valide"))
}

fn plage() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"\((-?\d+(?:\.\d+)?)-(-?\d+(?:\.\d+)?)\)").expect("regex"))
}

fn nombre() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    // Pas de look-behind en `regex` : on capture le caractère qui précède.
    R.get_or_init(|| Regex::new(r"(^|[^\w#])([+-]?\d+(?:\.\d+)?)").expect("regex"))
}

/// Texte d'une ligne de mod, valeurs remplacées par `#`, « + » retiré, en minuscules (même règle
/// que `tools/gamedata/trade_stats.py`).
pub fn normaliser(ligne: &str) -> String {
    let t = plage().replace_all(ligne, "#");
    let t = nombre().replace_all(&t, "${1}#");
    let t = t.replace("+#", "#");
    // Mod sur plusieurs lignes : les espaces autour des retours à la ligne ne comptent pas.
    t.split('\n')
        .map(str::trim)
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_lowercase()
}

fn valeur() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(r"\((-?\d+(?:\.\d+)?)-(-?\d+(?:\.\d+)?)\)|(?:^|[^\w#(])([+-]?\d+(?:\.\d+)?)")
            .expect("regex")
    })
}

/// Plus petite valeur de chaque nombre de la ligne, dans l'ordre (borne basse d'une plage, ou valeur
/// fixe).
fn bornes_basses(ligne: &str) -> Vec<f64> {
    let n = |m: Option<regex::Match>| m.and_then(|m| m.as_str().parse::<f64>().ok());
    valeur()
        .captures_iter(ligne)
        .filter_map(|c| match (n(c.get(1)), n(c.get(2)), n(c.get(3))) {
            (Some(a), Some(b), _) => Some(a.min(b)),
            (_, _, x) => x,
        })
        .collect()
}

/// Valeur que le site de trade donne à une ligne : la seule valeur, ou la moyenne de deux
/// (« Adds # to # »).
fn valeur_trade(valeurs: &[f64]) -> Option<f64> {
    match valeurs {
        [] => None,
        [v] => Some(*v),
        vs => Some(vs.iter().sum::<f64>() / vs.len() as f64),
    }
}

/// Un filtre de stat de la recherche.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FiltreAchat {
    /// Ligne du mod voulu (meilleur palier accessible).
    pub libelle: String,
    /// Identifiants de trade acceptés (stat globale ou locale).
    pub ids: Vec<String>,
    /// Valeur minimale (ou maximale si `negate`) du site de trade : la borne basse du tier visé.
    pub min: Option<f64>,
    pub max: Option<f64>,
    /// Option du site pour une stat « à option » (cherchée par option, sans valeur).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub option: Option<u32>,
}

/// Recherche de l'objet visé, prête à ouvrir.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RechercheAchat {
    pub base_nom: String,
    /// Corps de la recherche (`query` + `sort`) du site de trade.
    pub requete: Value,
    pub filtres: Vec<FiltreAchat>,
    /// Lignes de mods voulus que le site de trade ne sait pas chercher : la recherche est plus large.
    pub ignorees: Vec<String>,
}

fn arrondi(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// Filtre d'une ligne de mod pour les paliers acceptés : borne basse la plus faible d'entre eux.
#[cfg(test)]
fn filtre_ligne(ligne_ref: &str, rang: usize, paliers: &[&PalierAffixe]) -> Option<FiltreAchat> {
    filtre_ligne_dans(table(), ligne_ref, rang, paliers)
}

/// Filtre d'une ligne de mod pour les paliers acceptés (borne basse la plus faible d'entre eux),
/// avec la table de stats d'un jeu.
pub(crate) fn filtre_ligne_dans(
    table: &TableStats,
    ligne_ref: &str,
    rang: usize,
    paliers: &[&PalierAffixe],
) -> Option<FiltreAchat> {
    let e = table
        .stats
        .get(&normaliser(ligne_ref))
        .filter(|e| !e.ids.is_empty())?;
    let seuil = paliers
        .iter()
        .filter_map(|p| p.texte.split('\n').nth(rang))
        .filter_map(|l| valeur_trade(&bornes_basses(l)))
        .reduce(f64::min)
        .map(arrondi)
        .filter(|_| !e.fixe);
    // Stat rangée sous sa forme inverse (« reduced » en « increased » négatif) : au moins autant de
    // réduction, c'est au plus -seuil.
    let (min, max) = match seuil {
        Some(v) if e.negate => (None, Some(-v)),
        s => (s, None),
    };
    Some(FiltreAchat {
        libelle: ligne_ref.to_string(),
        ids: e.ids.clone(),
        min: if e.option.is_some() { None } else { min },
        max,
        option: e.option,
    })
}

/// Corps de la recherche : même base, objet non unique et non corrompu, en ligne, du moins cher au
/// plus cher. Un filtre à un identifiant va dans le groupe « and » ; un filtre à deux (globale ou
/// locale) a son propre groupe « count » (au moins un).
pub fn requete(base_nom: &str, filtres: &[FiltreAchat]) -> Value {
    json!({
        "query": {
            "status": { "option": "online" },
            "type": base_nom,
            "stats": groupes_stats(filtres),
            "filters": {
                "type_filters": { "filters": { "rarity": { "option": "nonunique" } } },
                "misc_filters": { "filters": { "corrupted": { "option": "false" } } },
            },
        },
        "sort": { "price": "asc" },
    })
}

/// Groupes de stats (`query.stats`) d'une recherche : les filtres à un identifiant dans le groupe
/// « and », chaque filtre à deux identifiants dans son propre groupe « count » (au moins un).
pub fn groupes_stats(filtres: &[FiltreAchat]) -> Value {
    let valeur = |f: &FiltreAchat| {
        let mut v = serde_json::Map::new();
        if let Some(o) = f.option {
            v.insert("option".into(), json!(o));
            return Value::Object(v);
        }
        if let Some(m) = f.min {
            v.insert("min".into(), json!(m));
        }
        if let Some(m) = f.max {
            v.insert("max".into(), json!(m));
        }
        Value::Object(v)
    };
    let filtre = |id: &str, f: &FiltreAchat| {
        let v = valeur(f);
        if v.as_object().is_some_and(|o| o.is_empty()) {
            json!({ "id": id })
        } else {
            json!({ "id": id, "value": v })
        }
    };
    let et: Vec<Value> = filtres
        .iter()
        .filter(|f| f.ids.len() == 1)
        .map(|f| filtre(&f.ids[0], f))
        .collect();
    let mut groupes = vec![json!({ "type": "and", "filters": et })];
    for f in filtres.iter().filter(|f| f.ids.len() > 1) {
        groupes.push(json!({
            "type": "count",
            "value": { "min": 1 },
            "filters": f.ids.iter().map(|id| filtre(id, f)).collect::<Vec<_>>(),
        }));
    }
    Value::Array(groupes)
}

/// Part de la valeur de l'objet cible demandée au site de trade : un jet un peu
/// plus bas passe (même règle que l'écart actuel → cible).
pub const PART_CIBLE: f64 = 0.8;

/// Recherche de l'objet du personnage cible pour un emplacement (Alt+U « vers
/// la cible ») : l'unique par son nom, sinon la même base avec chaque mod de la
/// cible à au moins [`PART_CIBLE`] de sa valeur. `poe1` choisit la table de stats.
pub fn recherche_objet_cible(o: &crate::cible::ObjetCible, poe1: bool) -> RechercheAchat {
    let base_nom = o.base.clone().unwrap_or_default();
    if let Some(nom) = &o.unique {
        let mut query = json!({
            "status": { "option": "online" },
            "name": nom,
            "filters": { "type_filters": { "filters": { "rarity": { "option": "unique" } } } },
        });
        if !base_nom.is_empty() && &base_nom != nom {
            query["type"] = json!(base_nom);
        }
        return RechercheAchat {
            base_nom,
            requete: json!({ "query": query, "sort": { "price": "asc" } }),
            filtres: Vec::new(),
            ignorees: Vec::new(),
        };
    }
    let table = if poe1 {
        crate::poe1::forge::achat::table_stats()
    } else {
        table()
    };
    let mut filtres = Vec::new();
    let mut ignorees = Vec::new();
    for ligne in &o.lignes {
        match filtre_objet_dans(table, ligne, PART_CIBLE) {
            Some(f) => filtres.push(f),
            None => ignorees.push(ligne.clone()),
        }
    }
    RechercheAchat {
        requete: requete(&base_nom, &filtres),
        base_nom,
        filtres,
        ignorees,
    }
}

/// Recherche d'une base neuve (craft généré depuis la cible) : objets normaux de cette base, au moins
/// de ce niveau d'objet, non corrompus, en ligne, du moins cher au plus cher.
pub fn requete_base(base_nom: &str, ilvl: u32) -> Value {
    requete_base_bornee(base_nom, ilvl, None, None)
}

/// [`requete_base`] avec un niveau d'objet maximum (même pool de mods que le plan, voir
/// [`super::atelier::ilvl_max_meme_pool`]) et un nombre minimum de châsses d'Augment (base Exceptional).
pub fn requete_base_bornee(
    base_nom: &str,
    ilvl: u32,
    ilvl_max: Option<u32>,
    chasses_min: Option<u32>,
) -> Value {
    let mut niveau = json!({ "min": ilvl });
    if let Some(max) = ilvl_max.filter(|&m| m >= ilvl) {
        niveau["max"] = json!(max);
    }
    let mut filtres = json!({
        "type_filters": { "filters": { "rarity": { "option": "normal" } } },
        "misc_filters": { "filters": {
            "ilvl": niveau,
            "corrupted": { "option": "false" },
        } },
    });
    if let Some(n) = chasses_min.filter(|&n| n > 0) {
        filtres["equipment_filters"] = json!({ "filters": { "rune_sockets": { "min": n } } });
    }
    json!({
        "query": {
            "status": { "option": "online" },
            "type": base_nom,
            "stats": [{ "type": "and", "filters": [] }],
            "filters": filtres,
        },
        "sort": { "price": "asc" },
    })
}

/// Valeur que le site de trade donne à une ligne de mod (moyenne de « Adds # to # »).
pub fn valeur_ligne(ligne: &str) -> Option<f64> {
    valeur_trade(&bornes_basses(ligne))
}

/// Filtre d'une ligne de mod d'un objet réel : sa valeur à au moins [`PART_CIBLE`] (au plus, pour
/// une stat rangée sous sa forme inverse). `None` : ligne que le site de trade ne sait pas chercher.
pub fn filtre_objet(ligne: &str, poe1: bool) -> Option<FiltreAchat> {
    filtre_objet_part(ligne, poe1, PART_CIBLE)
}

/// [`filtre_objet`] avec une autre part de la valeur (réglage de la cote Alt+D ; 1 = valeur exacte).
pub fn filtre_objet_part(ligne: &str, poe1: bool, part: f64) -> Option<FiltreAchat> {
    let table = if poe1 {
        crate::poe1::forge::achat::table_stats()
    } else {
        table()
    };
    filtre_objet_dans(table, ligne, part)
}

/// La ligne (éventuellement sur plusieurs lignes, séparées par `\n`) a une stat de trade PoE 2.
pub fn ligne_connue(ligne: &str) -> bool {
    entree(table(), ligne).is_some()
}

/// [`filtre_objet_part`] (PoE 2) pour une ligne d'un genre donné : ses identifiants de ce genre.
pub fn filtre_ligne_genre(ligne: &str, genre: GenreTrade, part: f64) -> Option<FiltreAchat> {
    filtre_genre_dans(table(), ligne, genre, part)
}

/// Stat d'une ligne ; une valeur négative (« have -10% to all Elemental Resistances ») est aussi
/// cherchée sous le texte du site, qui écrit « # » pour toute valeur.
fn entree<'a>(table: &'a TableStats, ligne: &str) -> Option<&'a EntreeStat> {
    let n = normaliser(ligne);
    table.stats.get(&n).or_else(|| {
        n.contains("-#")
            .then(|| table.stats.get(&n.replace("-#", "#")))
            .flatten()
    })
}

fn filtre_objet_dans(table: &TableStats, ligne: &str, part: f64) -> Option<FiltreAchat> {
    filtre_genre_dans(table, ligne, GenreTrade::Explicite, part)
}

fn filtre_genre_dans(
    table: &TableStats,
    ligne: &str,
    genre: GenreTrade,
    part: f64,
) -> Option<FiltreAchat> {
    let e = entree(table, ligne)?;
    let ids = e.ids_pour(genre);
    if ids.is_empty() {
        return None;
    }
    // Valeur fixe du site (texte sans nombre) : cherchée telle quelle, sans la marge.
    let v = valeur_trade(&bornes_basses(ligne))
        .map(|v| arrondi(v * part))
        .or(e.valeur)
        .filter(|_| !e.fixe && e.option.is_none());
    let (min, max) = match v {
        Some(v) if e.negate => (None, Some(-v)),
        v => (v, None),
    };
    Some(FiltreAchat {
        libelle: ligne.to_string(),
        ids: ids.to_vec(),
        min,
        max,
        option: e.option,
    })
}

/// Recherche de l'objet que le plan vise.
pub fn recherche(demande: &DemandePlan) -> Result<RechercheAchat, ErreurAtelier> {
    let base_nom = atelier::bases()?
        .into_iter()
        .find(|b| b.id == demande.base_id)
        .map(|b| b.nom)
        .ok_or_else(|| ErreurAtelier::BaseInconnue(demande.base_id.clone()))?;
    let affixes = atelier::affixes(&demande.base_id, demande.ilvl)?;
    let (filtres, ignorees) = filtres_voulus(table(), &affixes.affixes, &demande.voulus)
        .map_err(ErreurAtelier::Objectif)?;
    Ok(RechercheAchat {
        requete: requete(&base_nom, &filtres),
        base_nom,
        filtres,
        ignorees,
    })
}

/// Filtres de stats des mods voulus (meilleur palier accepté) et lignes que le site ne sait pas
/// chercher. Erreur : un voulu dont le groupe n'est pas sur la base.
pub(crate) fn filtres_voulus(
    table: &TableStats,
    affixes: &[atelier::GroupeAffixe],
    voulus: &[crate::forge::WantedAffix],
) -> Result<(Vec<FiltreAchat>, Vec<String>), String> {
    let mut filtres = Vec::new();
    let mut ignorees = Vec::new();
    for w in voulus {
        let g = affixes
            .iter()
            .find(|a| a.group == w.group && a.family == w.family)
            .ok_or_else(|| format!("groupe {} absent de cette base", w.group))?;
        let acceptes: Vec<&PalierAffixe> =
            g.paliers.iter().filter(|p| p.tier <= w.max_tier).collect();
        let reference = acceptes.last().copied().or(g.paliers.first());
        let Some(reference) = reference else { continue };
        for (rang, ligne) in reference.texte.split('\n').enumerate() {
            match filtre_ligne_dans(table, ligne, rang, &acceptes) {
                Some(f) => filtres.push(f),
                None => ignorees.push(ligne.to_string()),
            }
        }
    }
    Ok((filtres, ignorees))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recherche_d_une_base_neuve() {
        let r = requete_base("Twig Circlet", 82);
        assert_eq!(r["query"]["type"], "Twig Circlet");
        assert_eq!(
            r["query"]["filters"]["type_filters"]["filters"]["rarity"]["option"],
            "normal"
        );
        assert_eq!(
            r["query"]["filters"]["misc_filters"]["filters"]["ilvl"]["min"],
            82
        );
        assert_eq!(r["sort"]["price"], "asc");
    }
    use crate::forge::WantedAffix;

    #[test]
    fn base_neuve_bornee_au_meme_pool() {
        // bâton Sinister Quarterstaff : à ilvl 81, le palier « 170-179% increased Physical Damage » (82)
        // n'est pas tirable ; la recherche s'arrête donc à 81
        let base = "Metadata/Items/Weapons/TwoHandWeapons/Staves/FourQuarterstaff3Endgame";
        assert_eq!(atelier::ilvl_max_meme_pool(base, 81).unwrap(), Some(81));
        assert_eq!(atelier::ilvl_max_meme_pool(base, 100).unwrap(), None);
        let r = requete_base_bornee("Sinister Quarterstaff", 81, Some(81), Some(3));
        let f = &r["query"]["filters"];
        assert_eq!(f["misc_filters"]["filters"]["ilvl"]["min"], 81);
        assert_eq!(f["misc_filters"]["filters"]["ilvl"]["max"], 81);
        assert_eq!(f["equipment_filters"]["filters"]["rune_sockets"]["min"], 3);
        let r = requete_base("Twig Circlet", 82);
        assert!(r["query"]["filters"]["misc_filters"]["filters"]["ilvl"]["max"].is_null());
        assert!(r["query"]["filters"]["equipment_filters"].is_null());
    }

    #[test]
    fn recherche_de_l_objet_cible() {
        let o = crate::cible::ObjetCible {
            emplacement: "Helmet".into(),
            unique: None,
            base: Some("Voltaic Helm".into()),
            lignes: vec![
                "+80 to maximum Life".into(),
                "+40% to Fire Resistance".into(),
                "Ligne inconnue du site".into(),
            ],
        };
        let r = recherche_objet_cible(&o, false);
        assert_eq!(r.filtres.len(), 2);
        assert_eq!(r.filtres[0].min, Some(64.0));
        assert_eq!(r.filtres[1].min, Some(32.0));
        assert_eq!(r.ignorees, vec!["Ligne inconnue du site"]);
        assert_eq!(r.requete["query"]["type"], "Voltaic Helm");
        let u = crate::cible::ObjetCible {
            unique: Some("Crown of Eyes".into()),
            base: Some("Hubris Circlet".into()),
            ..o
        };
        let r = recherche_objet_cible(&u, true);
        assert_eq!(r.requete["query"]["name"], "Crown of Eyes");
        assert_eq!(r.requete["query"]["type"], "Hubris Circlet");
        assert!(r.filtres.is_empty());
    }

    #[test]
    fn normalisation_identique_au_script() {
        assert_eq!(normaliser("+(10-19) to maximum Life"), "# to maximum life");
        assert_eq!(
            normaliser("Adds (3-4) to (5-8) Cold damage to Attacks"),
            "adds # to # cold damage to attacks"
        );
        assert_eq!(
            normaliser("(-10--5)% to Chaos Resistance"),
            "#% to chaos resistance"
        );
        assert_eq!(normaliser("15% increased Spirit"), "#% increased spirit");
    }

    #[test]
    fn bornes_des_plages_et_valeurs_fixes() {
        assert_eq!(bornes_basses("+(10-19) to maximum Life"), vec![10.0]);
        assert_eq!(
            bornes_basses("Adds (3-4) to (5-8) Cold damage to Attacks"),
            vec![3.0, 5.0]
        );
        assert_eq!(bornes_basses("Adds 1 to (2-3) Cold damage"), vec![1.0, 2.0]);
        assert_eq!(bornes_basses("Loads an additional bolt"), Vec::<f64>::new());
        assert_eq!(valeur_trade(&[3.0, 5.0]), Some(4.0));
    }

    #[test]
    fn chaque_ligne_de_mod_de_forge_est_reconnue_ou_listee() {
        let brut: Value = serde_json::from_str(TRADE_STATS).unwrap();
        let sans: Vec<String> = serde_json::from_value(brut["sans_stat"].clone()).unwrap();
        let d = atelier::donnees().unwrap();
        for m in &d.mods.mods {
            for l in m.texte.split('\n') {
                let n = normaliser(l);
                assert!(
                    n.is_empty() || table().stats.contains_key(&n) || sans.contains(&n),
                    "ligne inconnue de trade-stats.json : {n} (régénérer avec trade_stats.py)"
                );
            }
        }
    }

    #[test]
    fn recherche_vie_au_tier_vise() {
        let base = atelier::bases()
            .unwrap()
            .into_iter()
            .find(|b| b.classe == "Body Armour")
            .unwrap();
        let aff = atelier::affixes(&base.id, 82).unwrap();
        let vie = aff
            .affixes
            .iter()
            .find(|a| a.libelle.ends_with("to maximum Life"))
            .unwrap();
        let t2 = vie.paliers.iter().find(|p| p.tier == 2).unwrap();
        let demande = DemandePlan {
            rune: None,
            base_id: base.id.clone(),
            ilvl: 82,
            voulus: vec![WantedAffix {
                group: vie.group,
                family: vie.family,
                max_tier: 2,
                nature: Default::default(),
            }],
            exclues: vec![],
            objet_depart: None,
            stock: None,
            finitions: Default::default(),
        };
        let r = recherche(&demande).unwrap();
        assert_eq!(r.base_nom, base.nom);
        assert!(r.ignorees.is_empty());
        assert_eq!(r.filtres.len(), 1);
        let f = &r.filtres[0];
        assert_eq!(f.ids, vec!["explicit.stat_3299347043".to_string()]);
        assert_eq!(f.min, valeur_trade(&bornes_basses(&t2.texte)));
        assert_eq!(r.requete["query"]["type"], base.nom.as_str());
        assert_eq!(
            r.requete["query"]["stats"][0]["filters"][0]["id"],
            "explicit.stat_3299347043"
        );
        assert_eq!(r.requete["sort"]["price"], "asc");
    }

    #[test]
    fn stat_inversee_donne_un_maximum() {
        let p = |tier, texte: &str| PalierAffixe {
            tier,
            niveau: 1,
            texte: texte.into(),
            poids: 1,
        };
        let (t1, t2) = (
            p(1, "(25-30)% reduced Flask Charges used"),
            p(2, "(15-20)% reduced Flask Charges used"),
        );
        let f = filtre_ligne(&t2.texte, 0, &[&t1, &t2]).unwrap();
        assert_eq!(f.ids, vec!["explicit.stat_644456512".to_string()]);
        assert_eq!((f.min, f.max), (None, Some(-15.0)));
    }

    #[test]
    fn stat_globale_ou_locale_dans_un_groupe_count() {
        let f = FiltreAchat {
            libelle: "+(10-15) to Armour".into(),
            ids: vec!["explicit.stat_a".into(), "explicit.stat_b".into()],
            min: Some(10.0),
            max: None,
            option: None,
        };
        let q = requete("Base", &[f]);
        let g = &q["query"]["stats"][1];
        assert_eq!(g["type"], "count");
        assert_eq!(g["value"]["min"], 1);
        assert_eq!(g["filters"][1]["value"]["min"], 10.0);
    }
}
