//! Prix estimé d'un objet de PoE 2 copié en jeu, d'après les pages « échange »
//! de poe.ninja (`/poe2/api/economy/exchange/current/overview?type=…`).
//!
//! poe.ninja PoE 2 ne cote que ce qui s'échange en pile : monnaies, essences,
//! Omens, runes, Soul Cores, catalyseurs, fragments, gemmes brutes… (vérifié le
//! 18/11/2026 : les pages d'uniques n'existent pas pour PoE 2, et les rares ne
//! sont cotés nulle part). Chaque page donne le nom de chaque identifiant
//! (`items`) et sa valeur dans la monnaie de référence (`lines[].primaryValue`,
//! aujourd'hui en Divine) ; tout est converti en Exalted Orbs.
//!
//! Ce module ne fait aucune entrée-sortie : l'appli télécharge les pages et les
//! lui passe. Les prix sont approximatifs : la cote dit « environ », jamais plus.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::cible::ObjetCible;
use crate::forge::achat::{self, RechercheAchat};
use crate::forge::ninja::facteur_exalted;
use crate::parser::GenreMod;
use crate::parser::{Objet, Rarete};
use std::collections::BTreeMap;

/// Catégories « échange » non vides de poe.ninja PoE 2 (18/11/2026).
pub const ECHANGE: [&str; 14] = [
    "Currency",
    "Fragments",
    "Abyss",
    "UncutGems",
    "LineageSupportGems",
    "Essences",
    "SoulCores",
    "Idols",
    "Runes",
    "Ritual",
    "Expedition",
    "Delirium",
    "Breach",
    "Verisium",
];

/// Catégorie probable d'après le nom de l'objet (le type de base).
fn categorie_probable(objet: &Objet) -> Option<&'static str> {
    let n = objet.base.to_ascii_lowercase();
    let a = |mots: &[&str]| mots.iter().any(|m| n.contains(m));
    Some(if n.starts_with("omen of") {
        "Ritual"
    } else if a(&["essence"]) {
        "Essences"
    } else if a(&["soul core"]) {
        "SoulCores"
    } else if a(&["uncut "]) {
        "UncutGems"
    } else if a(&["catalyst", "breach splinter", "breachstone"]) {
        "Breach"
    } else if a(&["alloy", "verisium", "starlit ore"]) {
        "Verisium"
    } else if a(&[" liquid ", "liquid "]) && !a(&["flask"]) {
        "Delirium"
    } else if a(&["flux"]) {
        "Expedition"
    } else if a(&["idol"]) || n.starts_with("carved ") {
        "Idols"
    } else if a(&["collarbone", "jawbone", " rib", "cranium", "'s gaze"]) {
        "Abyss"
    } else if a(&["rune"]) {
        "Runes"
    } else if a(&[
        "fragment",
        "splinter",
        "reliquary key",
        "invitation",
        " fate",
    ]) {
        "Fragments"
    } else if objet.rarete == Rarete::Gemme {
        "LineageSupportGems"
    } else {
        return None;
    })
}

/// Objet qui s'échange en pile (ou une gemme) : toutes les pages sont essayées.
fn empilable(objet: &Objet) -> bool {
    objet.taille_pile.is_some() || matches!(objet.rarete, Rarete::Devise | Rarete::Gemme)
}

/// Classe d'équipement (armes, armures, bijoux, flasques) : jamais cotée par poe.ninja PoE 2.
fn equipement(objet: &Objet) -> bool {
    let c = objet.classe.as_deref().unwrap_or("").to_ascii_lowercase();
    [
        "shield",
        "targe",
        "buckler",
        "focus",
        "foci",
        "quiver",
        "body armour",
        "helmet",
        "glove",
        "boot",
        "ring",
        "amulet",
        "belt",
        "flask",
        "charm",
        "jewel",
        "bow",
        "sword",
        "axe",
        "mace",
        "sceptre",
        "staff",
        "staves",
        "wand",
        "spear",
        "flail",
        "dagger",
        "claw",
        "talisman",
    ]
    .iter()
    .any(|m| c.contains(m))
}

/// Pages à consulter, dans l'ordre, pour coter cet objet. Vide : poe.ninja ne
/// cote pas ce genre d'objet (équipement rare, magique, unique…).
pub fn pages(objet: &Objet) -> Vec<&'static str> {
    if matches!(objet.rarete, Rarete::Rare | Rarete::Magique)
        || (!empilable(objet) && equipement(objet))
        || est_wombgift(objet)
    {
        return Vec::new();
    }
    let probable = categorie_probable(objet);
    let mut v: Vec<&'static str> = probable.into_iter().collect();
    if empilable(objet) {
        for t in ["Currency"].into_iter().chain(ECHANGE) {
            if !v.contains(&t) {
                v.push(t);
            }
        }
    }
    v
}

/// Wombgift (Breach, à faire pousser dans le Genesis Tree) : « Rarity: Currency » mais ni
/// empilable ni sur l'échange de devises, et poe.ninja ne les cote pas (vérifié le 21/12/2026).
/// Son niveau d'objet fixe celui de l'objet obtenu : il se cote sur le trade, par son type et
/// son niveau d'objet.
pub fn est_wombgift(objet: &Objet) -> bool {
    matches!(objet.classe.as_deref(), Some("Wombgifts" | "Wombgift"))
        || objet.base.trim().ends_with(" Wombgift")
}

/// Recherche trade d'un Wombgift : son type, et son niveau d'objet comme plancher.
fn recherche_wombgift(objet: &Objet) -> Option<RechercheAchat> {
    let base = objet.base.trim();
    if base.is_empty() {
        return None;
    }
    let mut types = serde_json::Map::new();
    if let Some(ilvl) = objet.niveau_objet.filter(|n| *n > 0) {
        types.insert("ilvl".into(), serde_json::json!({ "min": ilvl }));
    }
    Some(RechercheAchat {
        base_nom: base.to_string(),
        requete: serde_json::json!({
            "query": {
                "status": { "option": "online" },
                "type": base,
                "filters": { "type_filters": { "filters": types } },
            },
            "sort": { "price": "asc" },
        }),
        filtres: Vec::new(),
        ignorees: Vec::new(),
    })
}

/// Recherche trade d'une monnaie (ou d'un objet empilable) par son nom seul : le secours quand ni
/// l'échange de devises ni poe.ninja ne la cotent (peu échangée, nouvelle…). Les annonces du trade
/// donnent un prix par unité.
fn recherche_devise(objet: &Objet) -> Option<RechercheAchat> {
    let base = objet.base.trim();
    if base.is_empty() {
        return None;
    }
    Some(RechercheAchat {
        base_nom: base.to_string(),
        requete: serde_json::json!({
            "query": { "status": { "option": "online" }, "type": base },
            "sort": { "price": "asc" },
        }),
        filtres: Vec::new(),
        ignorees: Vec::new(),
    })
}

/// Niveau inscrit sur l'objet (« Level: 19 (Max) » → 19), pour les gemmes brutes.
fn niveau(objet: &Objet) -> Option<u32> {
    objet
        .proprietes
        .iter()
        .find(|p| p.nom == "Level")
        .and_then(|p| {
            let chiffres: String = p
                .valeur
                .trim()
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            chiffres.parse().ok()
        })
}

/// Noms sous lesquels poe.ninja peut connaître l'objet.
fn noms(objet: &Objet) -> Vec<String> {
    let mut v = Vec::new();
    if objet.rarete == Rarete::Unique
        && let Some(nom) = &objet.nom
    {
        v.push(nom.clone());
    }
    if let Some(n) = niveau(objet) {
        v.push(format!("{} (Level {n})", objet.base));
    }
    v.push(objet.base.clone());
    v
}

/// Valeur unitaire en Exalted d'un nom dans une page d'échange.
fn valeur(page: &Value, nom: &str, facteur: f64) -> Option<f64> {
    let id = page["items"].as_array()?.iter().find(|i| {
        i["name"]
            .as_str()
            .is_some_and(|n| n.eq_ignore_ascii_case(nom))
    })?["id"]
        .as_str()?;
    let v = page["lines"]
        .as_array()?
        .iter()
        .find(|l| l["id"].as_str() == Some(id))?["primaryValue"]
        .as_f64()
        .filter(|v| v.is_finite() && *v > 0.0)?;
    Some(v * facteur)
}

/// Cote d'un objet empilable, en Exalted Orbs.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cote {
    /// Valeur d'une unité.
    pub unite: f64,
    /// Taille de la pile copiée (1 hors pile).
    pub quantite: u32,
    /// Valeur de la pile entière.
    pub total: f64,
}

/// Cote de l'objet dans une page d'échange (`None` : la page ne le connaît pas).
pub fn coter(page: &Value, objet: &Objet) -> Option<Cote> {
    let facteur = facteur_exalted(page).ok()?;
    let unite = noms(objet).iter().find_map(|n| valeur(page, n, facteur))?;
    let quantite = objet.taille_pile.map_or(1, |(n, _)| n.max(1));
    Some(Cote {
        unite,
        quantite,
        total: unite * f64::from(quantite),
    })
}

/// Évolution du cours sur 7 jours (`lines[].sparkline` de poe.ninja) : (variation totale en %,
/// variation de chaque jour en %). `None` sans courbe.
pub fn tendance(page: &Value, objet: &Objet) -> Option<(f64, Vec<f64>)> {
    let items = page["items"].as_array()?;
    let id = noms(objet).iter().find_map(|nom| {
        items.iter().find(|i| {
            i["name"]
                .as_str()
                .is_some_and(|n| n.eq_ignore_ascii_case(nom))
        })?["id"]
            .as_str()
    })?;
    let ligne = page["lines"]
        .as_array()?
        .iter()
        .find(|l| l["id"].as_str() == Some(id))?;
    let courbe = &ligne["sparkline"];
    let points: Vec<f64> = courbe["data"]
        .as_array()?
        .iter()
        .filter_map(Value::as_f64)
        .filter(|v| v.is_finite())
        .collect();
    let total = courbe["totalChange"].as_f64().filter(|v| v.is_finite())?;
    (points.len() >= 2).then_some((total, points))
}

/// Cours de la Divine Orb en Exalted, tiré de la page `Currency`.
pub fn exalts_par_divine(page_devises: &Value) -> Option<f64> {
    let facteur = facteur_exalted(page_devises).ok()?;
    let v = page_devises["lines"]
        .as_array()?
        .iter()
        .find(|l| l["id"].as_str() == Some("divine"))?["primaryValue"]
        .as_f64()
        .filter(|v| v.is_finite() && *v > 0.0)?;
    Some(v * facteur)
}

/// Montant arrondi pour l'affichage : une décimale sous 10, entier au-delà.
pub fn arrondi(v: f64) -> f64 {
    if v >= 10.0 {
        v.round()
    } else if v >= 0.1 {
        (v * 10.0).round() / 10.0
    } else {
        (v * 1000.0).round() / 1000.0
    }
}

// ── Cote du site de trade (uniques et rares) ────────────────────────────────
//
// Décision de Max du 18/11/2026 : comme Awakened PoE Trade et Exiled Exchange 2, l'appli lance la
// recherche depuis le PC du joueur, sur son raccourci, en suivant les limites que GGG renvoie.
// Ce module prépare la recherche et lit les annonces ; l'appli fait les requêtes.

/// Annonces lues au plus par cote (une seule requête `fetch`).
pub const ANNONCES_MAX: usize = 10;

/// Recherche de trade d'objets comparables, pour toutes les raretés d'équipement : l'unique par son
/// nom, le rare et le magique par leur base et leurs mods explicites à au moins 80 % de leur valeur,
/// l'objet normal et l'objet non identifié par leur base (même niveau d'objet ou plus, même état de
/// corruption). `None` : objet que le trade ne sait pas comparer (monnaie, gemme, rare sans mod
/// reconnu, magique dont ni la base ni la catégorie ne sont connues).
pub fn recherche_trade(objet: &Objet) -> Option<RechercheAchat> {
    recherche_trade_avec(objet, achat::PART_CIBLE)
}

/// [`recherche_trade`] avec les mods cherchés à `part` de leur valeur (réglage « Valeur des mods » :
/// 0,8 par défaut, 1 = valeur exacte).
pub fn recherche_trade_avec(objet: &Objet, part: f64) -> Option<RechercheAchat> {
    let mut r = recherche_objet(objet, part)?;
    ajouter_utilisations(&mut r, objet);
    Some(r)
}

/// [`recherche_trade_avec`] sans les utilisations restantes d'une tablette.
fn recherche_objet(objet: &Objet, part: f64) -> Option<RechercheAchat> {
    if est_wombgift(objet) {
        return recherche_wombgift(objet);
    }
    if objet.rarete == Rarete::Devise {
        return recherche_devise(objet);
    }
    match objet.rarete {
        Rarete::Normal => return recherche_base(objet, "normal"),
        Rarete::Rare if objet.non_identifie => return recherche_base(objet, "rare"),
        Rarete::Unique if objet.non_identifie => return recherche_base(objet, "unique"),
        Rarete::Magique => return recherche_magique(objet, part),
        _ => {}
    }
    let o = match objet.rarete {
        Rarete::Unique => ObjetCible {
            emplacement: String::new(),
            unique: Some(objet.nom.clone()?),
            base: Some(objet.base.clone()),
            lignes: Vec::new(),
        },
        Rarete::Rare if !objet.non_identifie => ObjetCible {
            emplacement: String::new(),
            unique: None,
            base: Some(objet.base.clone()),
            lignes: objet
                .mods
                .iter()
                .filter(|m| {
                    matches!(
                        m.genre,
                        GenreMod::Explicite | GenreMod::Fracture | GenreMod::Desacralise
                    )
                })
                .map(|m| m.texte.clone())
                .collect(),
        },
        _ => return None,
    };
    let mut r = achat::recherche_objet_cible(&o, false);
    if o.unique.is_none() {
        appliquer_mods(&mut r, objet, &mods_trade_avec(objet, part));
    }
    let defense = !r.requete["query"]["filters"]["equipment_filters"].is_null();
    if o.unique.is_some() || !r.filtres.is_empty() || defense {
        return Some(r);
    }
    // Rare sans mod que le trade sait chercher (pierre de passage, tablette…) : sa base seule,
    // comme un objet normal, plutôt qu'aucune cote.
    (!objet.base.is_empty())
        .then(|| recherche_base(objet, "rare"))
        .flatten()
}

/// Objet normal (blanc) ou non identifié : seule sa base compte. Les implicites sont ceux de la
/// base, inutile de les chercher ; le niveau d'objet (paliers de mods accessibles) sert de plancher,
/// sauf pour un unique (ses mods ne dépendent pas du niveau d'objet), comme la qualité quand
/// l'objet en a.
fn recherche_base(objet: &Objet, rarete: &str) -> Option<RechercheAchat> {
    let base = objet.base.trim();
    if base.is_empty() || empilable(objet) {
        return None;
    }
    let mut types = serde_json::Map::new();
    types.insert("rarity".into(), serde_json::json!({ "option": rarete }));
    if rarete != "unique"
        && let Some(ilvl) = objet.niveau_objet.filter(|n| *n > 0)
    {
        types.insert("ilvl".into(), serde_json::json!({ "min": ilvl }));
    }
    if let Some(q) = objet.qualite.filter(|q| *q > 0) {
        types.insert("quality".into(), serde_json::json!({ "min": q }));
    }
    let corrompu = if objet.corrompu { "true" } else { "false" };
    let mut divers = serde_json::Map::new();
    divers.insert(
        "corrupted".into(),
        serde_json::json!({ "option": corrompu }),
    );
    if objet.non_identifie {
        divers.insert(
            "identified".into(),
            serde_json::json!({ "option": "false" }),
        );
    }
    Some(RechercheAchat {
        base_nom: base.to_string(),
        requete: serde_json::json!({
            "query": {
                "status": { "option": "online" },
                "type": base,
                "filters": {
                    "type_filters": { "filters": types },
                    "misc_filters": { "filters": divers },
                },
            },
            "sort": { "price": "asc" },
        }),
        filtres: Vec::new(),
        ignorees: Vec::new(),
    })
}

/// Type de base d'un objet magique, dont le nom porte préfixe et suffixe (« Glowing Amber Amulet
/// of the Wind ») : le plus long nom de base connu contenu dans son nom.
fn base_magique(objet: &Objet) -> Option<String> {
    crate::forge::atelier::bases()
        .ok()
        .unwrap_or_default()
        .into_iter()
        .map(|b| b.nom)
        .chain(AUTRES_BASES.iter().map(|b| b.to_string()))
        .chain(base_waystone(&objet.base))
        .filter(|n| objet.base.contains(n.as_str()))
        .max_by_key(String::len)
}

/// Base d'une pierre de passage magique (« Hale Waystone (Tier 15) of the Fox » → « Waystone
/// (Tier 15) ») : une base par palier.
fn base_waystone(nom: &str) -> Option<String> {
    let debut = nom.find("Waystone (Tier ")?;
    let fin = debut + nom[debut..].find(')')? + 1;
    Some(nom[debut..fin].to_string())
}

/// Bases hors Forge (sans poids de craft) retrouvées dans le nom d'un objet magique : joyaux,
/// tablettes, reliques, flacons, charmes. La plus longue contenue dans le nom gagne.
const AUTRES_BASES: &[&str] = &[
    "Ruby",
    "Emerald",
    "Sapphire",
    "Diamond",
    "Time-Lost Ruby",
    "Time-Lost Emerald",
    "Time-Lost Sapphire",
    "Time-Lost Diamond",
    // Tablettes de la 1.0 (« Overseer Tablet »), puis leurs anciens noms (0.x, « Precursor »).
    "Abyss Tablet",
    "Breach Tablet",
    "Delirium Tablet",
    "Expedition Tablet",
    "Irradiated Tablet",
    "Overseer Tablet",
    "Ritual Tablet",
    "Temple Tablet",
    "Precursor Tablet",
    "Breach Precursor Tablet",
    "Delirium Precursor Tablet",
    "Ritual Precursor Tablet",
    "Expedition Precursor Tablet",
    "Overseer Precursor Tablet",
    "Abyss Precursor Tablet",
    "Urn Relic",
    "Incense Relic",
    "Amphora Relic",
    "Vase Relic",
    "Seal Relic",
    "Coffer Relic",
    "Papyrus Relic",
    "Tapestry Relic",
    "Lesser Life Flask",
    "Medium Life Flask",
    "Greater Life Flask",
    "Grand Life Flask",
    "Giant Life Flask",
    "Colossal Life Flask",
    "Gargantuan Life Flask",
    "Transcendent Life Flask",
    "Ultimate Life Flask",
    "Lesser Mana Flask",
    "Medium Mana Flask",
    "Greater Mana Flask",
    "Grand Mana Flask",
    "Giant Mana Flask",
    "Colossal Mana Flask",
    "Gargantuan Mana Flask",
    "Transcendent Mana Flask",
    "Ultimate Mana Flask",
    "Ruby Charm",
    "Sapphire Charm",
    "Topaz Charm",
    "Amethyst Charm",
    "Stone Charm",
    "Silver Charm",
    "Thawing Charm",
    "Staunching Charm",
    "Antidote Charm",
    "Dousing Charm",
    "Grounding Charm",
    "Golden Charm",
];

/// Objet magique : sa base (ou, base inconnue, sa catégorie) et ses mods explicites à au moins
/// 80 % de leur valeur, même état de corruption. Sans mod reconnu, la base seule.
fn recherche_magique(objet: &Objet, part: f64) -> Option<RechercheAchat> {
    if objet.non_identifie {
        return None;
    }
    let base = base_magique(objet);
    let categorie = categorie_objet(objet);
    if base.is_none() && categorie.is_none() {
        return None;
    }
    let o = ObjetCible {
        emplacement: String::new(),
        unique: None,
        base: base.clone(),
        lignes: objet
            .mods
            .iter()
            .filter(|m| matches!(m.genre, GenreMod::Explicite | GenreMod::Fracture))
            .map(|m| m.texte.clone())
            .collect(),
    };
    let mut r = achat::recherche_objet_cible(&o, false);
    appliquer_mods(&mut r, objet, &mods_trade_avec(objet, part));
    let q = &mut r.requete["query"];
    if r.filtres.is_empty()
        && let Some(q) = q.as_object_mut()
    {
        q.remove("stats");
    }
    if base.is_none()
        && let Some(q) = q.as_object_mut()
    {
        q.remove("type");
    }
    let types = &mut q["filters"]["type_filters"]["filters"];
    types["rarity"] = serde_json::json!({ "option": "magic" });
    if base.is_none() {
        types["category"] = serde_json::json!({ "option": categorie });
    }
    let corrompu = if objet.corrompu { "true" } else { "false" };
    q["filters"]["misc_filters"]["filters"]["corrupted"] =
        serde_json::json!({ "option": corrompu });
    Some(r)
}

// ── Mods choisis par le joueur (demande de Max du 13/12/2026) ───────────────
//
// Comme Exiled Exchange 2 et Awakened PoE Trade : après une première cote, l'overlay liste les mods
// de l'objet, le joueur coche ceux qu'il veut chercher, ajuste leur valeur et relance la cote (une
// recherche par appui, sans élargissement automatique).

/// Un mod de l'objet proposé à la recherche de trade.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModTrade {
    /// Ligne du mod, telle que copiée en jeu.
    pub text: String,
    /// `false` : le site de trade ne sait pas chercher cette ligne.
    pub searchable: bool,
    /// Cherché dans la recherche (par défaut : comme la cote automatique).
    pub enabled: bool,
    /// Valeur demandée au trade, dans le sens du texte (« au moins », ou « au plus » pour une
    /// réduction). `None` : ligne sans valeur, ou valeur laissée libre.
    pub value: Option<f64>,
}

/// Choix du joueur pour un mod de [`mods_trade`], dans le même ordre.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChoixMod {
    pub enabled: bool,
    /// Valeur demandée ; absente : aucune borne.
    #[serde(default)]
    pub value: Option<f64>,
}

/// Lignes de l'objet que la cote trade peut chercher : ses mods explicites (fracturés et
/// désacralisés compris) pour un rare, un magique ou un unique identifiés.
fn lignes_trade(objet: &Objet) -> Vec<String> {
    if !lignes_trade_possibles(objet) {
        return Vec::new();
    }
    let lignes: Vec<String> = objet
        .mods
        .iter()
        // Mode d'emploi d'une tablette, copié comme une ligne de mod.
        .filter(|m| !m.texte.starts_with("Can be used in a personal Map Device"))
        .filter(|m| match m.genre {
            GenreMod::Explicite | GenreMod::Fracture => true,
            GenreMod::Desacralise => objet.rarete != Rarete::Magique,
            _ => false,
        })
        .map(|m| m.texte.clone())
        .collect();
    reunir_lignes(lignes)
}

/// Objet dont les lignes se cherchent sur le trade : rare, magique ou unique identifié.
fn lignes_trade_possibles(objet: &Objet) -> bool {
    !objet.non_identifie
        && matches!(
            objet.rarete,
            Rarete::Rare | Rarete::Magique | Rarete::Unique
        )
}

/// Implicites, enchantements de corruption et runes de l'objet, avec leur genre sur le trade
/// (mods sur plusieurs lignes réunis dans chaque genre).
fn lignes_autres(objet: &Objet) -> Vec<(String, achat::GenreTrade)> {
    [
        (GenreMod::Implicite, achat::GenreTrade::Implicite),
        (GenreMod::Enchantement, achat::GenreTrade::Enchantement),
        (GenreMod::Rune, achat::GenreTrade::Rune),
    ]
    .into_iter()
    .flat_map(|(g, t)| {
        // Utilisations restantes d'une tablette : leur propre filtre (`ajouter_utilisations`).
        let lignes: Vec<String> = objet
            .mods_de_genre(g)
            .filter(|m| !m.texte.ends_with("uses remaining"))
            .map(|m| m.texte.clone())
            .collect();
        reunir_lignes(lignes).into_iter().map(move |l| (l, t))
    })
    .collect()
}

/// Mods écrits sur plusieurs lignes (« Skills which can be boosted by Elemental Ground Surfaces
/// can » / « also be Boosted by Blood Ground ») : réunis en une seule ligne quand le site de trade
/// connaît leur texte entier et pas la première ligne seule (jusqu'à 4 lignes).
fn reunir_lignes(lignes: Vec<String>) -> Vec<String> {
    let mut sortie = Vec::with_capacity(lignes.len());
    let mut i = 0;
    while i < lignes.len() {
        let mut pris = 1;
        if !achat::ligne_connue(&lignes[i]) {
            for n in 2..=4 {
                if i + n > lignes.len() {
                    break;
                }
                if achat::ligne_connue(&lignes[i..i + n].join("\n")) {
                    pris = n;
                    break;
                }
            }
        }
        sortie.push(lignes[i..i + pris].join("\n"));
        i += pris;
    }
    sortie
}

/// Totaux du site de trade (« pseudo ») cherchés à la place d'un mod, comme Exiled Exchange 2 :
/// une annonce compte alors ce stat d'où qu'il vienne (implicite, rune, « toutes les
/// résistances »…). Texte normalisé → (identifiant, libellé, multiplicateur de la valeur).
fn pseudo(normalise: &str) -> Option<(&'static str, &'static str, f64)> {
    const ELEM: (&str, &str) = (
        "pseudo.pseudo_total_elemental_resistance",
        "+{v}% total Elemental Resistance",
    );
    Some(match normalise {
        "#% to fire resistance" | "#% to cold resistance" | "#% to lightning resistance" => {
            (ELEM.0, ELEM.1, 1.0)
        }
        "#% to all elemental resistances" => (ELEM.0, ELEM.1, 3.0),
        "#% to chaos resistance" => (
            "pseudo.pseudo_total_chaos_resistance",
            "+{v}% total to Chaos Resistance",
            1.0,
        ),
        "# to strength" => (
            "pseudo.pseudo_total_strength",
            "+{v} total to Strength",
            1.0,
        ),
        "# to dexterity" => (
            "pseudo.pseudo_total_dexterity",
            "+{v} total to Dexterity",
            1.0,
        ),
        "# to intelligence" => (
            "pseudo.pseudo_total_intelligence",
            "+{v} total to Intelligence",
            1.0,
        ),
        "# to maximum life" => ("pseudo.pseudo_total_life", "+{v} total maximum Life", 1.0),
        "# to maximum mana" => ("pseudo.pseudo_total_mana", "+{v} total maximum Mana", 1.0),
        "#% increased movement speed" => (
            "pseudo.pseudo_increased_movement_speed",
            "{v}% increased Movement Speed",
            1.0,
        ),
        _ => return None,
    })
}

/// Une ligne proposée à la cote : son texte et son filtre (`None` : pas cherchable), ou une
/// défense de l'objet cherchée sur sa valeur totale (clé du filtre d'équipement, valeur minimale).
struct LigneCote {
    texte: String,
    filtre: Option<achat::FiltreAchat>,
    defense: Option<(&'static str, f64)>,
    /// Ligne cherchée par défaut (les mods explicites) ; implicites, enchantements et runes sont
    /// proposés décochés, comme dans Exiled Exchange 2.
    par_defaut: bool,
}

/// Défenses d'une pièce d'armure, avec la clé du filtre d'équipement du site de trade.
const DEFENSES: [(&str, &str); 3] = [
    ("Armour", "ar"),
    ("Evasion Rating", "ev"),
    ("Energy Shield", "es"),
];

/// Mods locaux qui font la défense d'une pièce d'armure : déjà comptés dans sa valeur totale, ils
/// sont cherchés par elle (comme Exiled Exchange 2) et non un par un.
fn defense_locale(normalise: &str) -> bool {
    matches!(
        normalise,
        "# to armour"
            | "# to evasion rating"
            | "# to maximum energy shield"
            | "#% increased armour"
            | "#% increased evasion rating"
            | "#% increased energy shield"
            | "#% increased armour and evasion"
            | "#% increased armour and energy shield"
            | "#% increased evasion and energy shield"
            | "#% increased armour, evasion and energy shield"
    )
}

/// Défenses affichées de l'objet (« Armour: 458 »), dans l'ordre de [`DEFENSES`].
fn defenses(objet: &Objet) -> Vec<(&'static str, &'static str, f64)> {
    DEFENSES
        .iter()
        .filter_map(|(nom, cle)| {
            let p = objet.proprietes.iter().find(|p| {
                p.nom.trim() == *nom || (*nom == "Evasion Rating" && p.nom.trim() == "Evasion")
            })?;
            let v: f64 = p.valeur.replace("(augmented)", "").trim().parse().ok()?;
            (v > 0.0).then_some((*nom, *cle, v))
        })
        .collect()
}

fn afficher(v: f64) -> String {
    let v = (v * 100.0).round() / 100.0;
    if v.fract() == 0.0 {
        format!("{v:.0}")
    } else {
        format!("{v}")
    }
}

/// Lignes de la cote trade : les mods de [`lignes_trade`], les résistances élémentaires réunies en
/// un total, les attributs, la vie, le mana, la vitesse et la résistance au chaos cherchés en total.
fn lignes_cote(objet: &Objet, part: f64) -> Vec<LigneCote> {
    let mut lignes: Vec<LigneCote> = Vec::new();
    // Total en cours par identifiant pseudo : (indice de sa ligne, valeur cumulée, libellé).
    let mut totaux: Vec<(&'static str, usize, f64, &'static str)> = Vec::new();
    let defs = defenses(objet);
    let mut defense_vue = false;
    for texte in lignes_trade(objet) {
        let norm = achat::normaliser(&texte);
        if let (Some((id, libelle, k)), Some(v)) = (pseudo(&norm), achat::valeur_ligne(&texte)) {
            if let Some(t) = totaux.iter_mut().find(|t| t.0 == id) {
                t.2 += v * k;
            } else {
                totaux.push((id, lignes.len(), v * k, libelle));
                lignes.push(LigneCote {
                    texte: String::new(),
                    filtre: None,
                    defense: None,
                    par_defaut: true,
                });
            }
            continue;
        }
        if !defs.is_empty() && defense_locale(&norm) {
            // Une seule fois : la défense totale de l'objet, à la place du premier de ces mods.
            if !defense_vue {
                defense_vue = true;
                for (nom, cle, v) in &defs {
                    lignes.push(LigneCote {
                        texte: format!("{nom}: {}", afficher(*v)),
                        filtre: None,
                        defense: Some((cle, arrondi_valeur(v * part))),
                        par_defaut: true,
                    });
                }
            }
            continue;
        }
        let filtre = achat::filtre_objet_part(&texte, false, part);
        lignes.push(LigneCote {
            texte,
            filtre,
            defense: None,
            par_defaut: true,
        });
    }
    // Implicites, runes (et runes ajoutées par l'éditeur de la cote) : comptées dans les totaux,
    // comme le site de trade, qui additionne toutes les sources d'un total. Les autres lignes de
    // ces genres, et les enchantements de corruption, sont proposées décochées avec leurs
    // identifiants à elles (`implicit.`, `rune.`, `enchant.`). Les implicites et enchantements ne
    // comptent que sur un objet dont les mods sont cherchés (rare, magique, unique identifié).
    let explicites = !lignes.is_empty();
    let autres = if lignes_trade_possibles(objet) {
        lignes_autres(objet)
    } else {
        Vec::new()
    };
    for (texte, genre) in autres {
        if genre == achat::GenreTrade::Rune && !explicites {
            continue;
        }
        let norm = achat::normaliser(&texte);
        let total = (genre != achat::GenreTrade::Enchantement)
            .then(|| pseudo(&norm).zip(achat::valeur_ligne(&texte)))
            .flatten();
        let Some(((id, libelle, k), v)) = total else {
            // Ligne que le site ne cherche pas sous ce genre : pas proposée (elle n'est jamais
            // cherchée par défaut, inutile de la signaler).
            let Some(filtre) = achat::filtre_ligne_genre(&texte, genre, part) else {
                continue;
            };
            let filtre = Some(filtre);
            let marque = match genre {
                achat::GenreTrade::Implicite => " (implicit)",
                achat::GenreTrade::Enchantement => " (enchant)",
                achat::GenreTrade::Rune => " (rune)",
                achat::GenreTrade::Explicite => "",
            };
            lignes.push(LigneCote {
                texte: format!("{texte}{marque}"),
                filtre,
                defense: None,
                par_defaut: false,
            });
            continue;
        };
        if let Some(t) = totaux.iter_mut().find(|t| t.0 == id) {
            t.2 += v * k;
        } else {
            totaux.push((id, lignes.len(), v * k, libelle));
            // Total né d'un implicite seul : proposé décoché (une rune le cherche, comme avant).
            lignes.push(LigneCote {
                texte: String::new(),
                filtre: None,
                defense: None,
                par_defaut: genre == achat::GenreTrade::Rune,
            });
        }
    }
    for (id, i, total, libelle) in totaux {
        let par_defaut = lignes[i].par_defaut;
        lignes[i] = LigneCote {
            texte: libelle.replace("{v}", &afficher(total)),
            filtre: Some(achat::FiltreAchat {
                libelle: libelle.replace("{v}", &afficher(total)),
                ids: vec![id.to_string()],
                min: Some(arrondi_valeur(total * part)),
                max: None,
                option: None,
            }),
            defense: None,
            par_defaut,
        };
    }
    lignes
}

/// Valeur d'un filtre dans le sens du texte : la borne basse, ou l'opposé de la borne haute d'une
/// stat rangée sous sa forme inverse.
fn valeur_filtre(f: &achat::FiltreAchat) -> Option<f64> {
    f.min.or(f.max.map(|m| -m))
}

/// Mods de l'objet proposés au joueur pour la cote trade. Cochés par défaut : ceux que la cote
/// automatique cherche (tous les mods cherchables d'un rare ou d'un magique ; aucun pour un unique,
/// cherché par son nom).
pub fn mods_trade(objet: &Objet) -> Vec<ModTrade> {
    mods_trade_avec(objet, achat::PART_CIBLE)
}

/// [`mods_trade`] avec les valeurs à `part` de celles de l'objet.
pub fn mods_trade_avec(objet: &Objet, part: f64) -> Vec<ModTrade> {
    let defaut = objet.rarete != Rarete::Unique;
    lignes_cote(objet, part)
        .into_iter()
        .map(|l| {
            let searchable = l.filtre.is_some() || l.defense.is_some();
            ModTrade {
                searchable,
                enabled: defaut && l.par_defaut && searchable,
                value: l
                    .defense
                    .map(|d| d.1)
                    .or(l.filtre.as_ref().and_then(valeur_filtre)),
                text: l.texte,
            }
        })
        .collect()
}

/// [`mods_trade`] avec les choix du joueur appliqués (un choix manquant garde le défaut).
pub fn mods_choisis(objet: &Objet, choix: &[ChoixMod]) -> Vec<ModTrade> {
    mods_trade(objet)
        .into_iter()
        .enumerate()
        .map(|(i, mut m)| {
            if let Some(c) = choix.get(i) {
                m.enabled = c.enabled && m.searchable;
                if m.value.is_some() {
                    m.value = c.value.map(arrondi_valeur);
                }
            }
            m
        })
        .collect()
}

fn arrondi_valeur(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// Remplace les stats de la recherche par celles des mods cochés, à leur valeur.
fn appliquer_mods(r: &mut RechercheAchat, objet: &Objet, mods: &[ModTrade]) {
    // La part ne change que les valeurs par défaut, remplacées ici par celles de `mods`.
    let lignes = lignes_cote(objet, achat::PART_CIBLE);
    let mut equipement = serde_json::Map::new();
    for (l, m) in lignes.iter().zip(mods) {
        if let (Some((cle, _)), true, Some(v)) = (l.defense, m.enabled, m.value) {
            equipement.insert(cle.into(), serde_json::json!({ "min": v }));
        }
    }
    let filtres: Vec<achat::FiltreAchat> = lignes
        .into_iter()
        .zip(mods)
        .filter(|(_, m)| m.enabled)
        .filter_map(|(l, m)| {
            let mut f = l.filtre?;
            let inverse = f.min.is_none() && f.max.is_some();
            if valeur_filtre(&f).is_some() {
                (f.min, f.max) = match m.value {
                    Some(v) if inverse => (None, Some(-v)),
                    Some(v) => (Some(v), None),
                    None => (None, None),
                };
            }
            Some(f)
        })
        .collect();
    if let Some(q) = r.requete["query"].as_object_mut() {
        if filtres.is_empty() {
            q.remove("stats");
        } else {
            q.insert("stats".into(), achat::groupes_stats(&filtres));
        }
    }
    let filtres_objet = &mut r.requete["query"]["filters"];
    if equipement.is_empty() {
        if let Some(f) = filtres_objet.as_object_mut() {
            f.remove("equipment_filters");
        }
    } else {
        filtres_objet["equipment_filters"] = serde_json::json!({ "filters": equipement });
    }
    r.ignorees = mods
        .iter()
        .filter(|m| !m.searchable)
        .map(|m| m.text.clone())
        .collect();
    r.filtres = filtres;
}

/// Catégorie du site de trade de l'objet (« armour.boots »), pour chercher toutes ses bases.
pub fn categorie_trade(objet: &Objet) -> Option<&'static str> {
    if objet.rarete == Rarete::Unique {
        return None;
    }
    categorie_objet(objet)
}

/// Catégorie du site de trade d'une classe d'objet : celles de l'équipement, plus les tablettes
/// (`map.tablet`, comme Exiled Exchange 2).
fn categorie_objet(objet: &Objet) -> Option<&'static str> {
    let classe = objet.classe.as_deref()?;
    if est_tablette(objet) {
        return Some("map.tablet");
    }
    crate::comparaison::recherche::categorie(classe)
}

/// Tablette de carte (« Item Class: Tablet »), ou ancienne « Precursor Tablet ».
fn est_tablette(objet: &Objet) -> bool {
    matches!(
        objet.classe.as_deref(),
        Some("Tablet" | "Tablets" | "Precursor Tablets" | "Tower Augmentation")
    ) || objet.base.ends_with(" Tablet")
}

/// Stat « pseudo » du site de trade : utilisations restantes d'une tablette.
const PSEUDO_UTILISATIONS: &str = "pseudo.pseudo_number_of_uses_remaining";

/// Utilisations restantes d'une tablette (« 10 uses remaining »).
fn utilisations(objet: &Objet) -> Option<f64> {
    if !est_tablette(objet) {
        return None;
    }
    objet.mods.iter().find_map(|m| {
        matches!(m.modele.as_str(), "# uses remaining" | "# use remaining")
            .then(|| m.valeurs.first().copied())
            .flatten()
    })
}

/// Tablette : au moins autant d'utilisations restantes (stat pseudo, son propre groupe « and »,
/// gardé tel quel par l'élargissement des rares).
fn ajouter_utilisations(r: &mut RechercheAchat, objet: &Objet) {
    let Some(n) = utilisations(objet) else {
        return;
    };
    let groupe = serde_json::json!({
        "type": "and",
        "filters": [{ "id": PSEUDO_UTILISATIONS, "value": { "min": n } }],
    });
    let q = &mut r.requete["query"];
    match q["stats"].as_array_mut() {
        Some(g) => g.push(groupe),
        None => q["stats"] = serde_json::json!([groupe]),
    }
}

/// Groupe de stats qui ne porte que le filtre des utilisations restantes.
fn groupe_utilisations(g: &Value) -> bool {
    g["filters"]
        .as_array()
        .is_some_and(|f| !f.is_empty() && f.iter().all(|f| f["id"] == PSEUDO_UTILISATIONS))
}

/// Recherche de trade avec les mods choisis par le joueur : la même que [`recherche_trade`] (base,
/// rareté, corruption, nom d'un unique), mais seuls les mods cochés, à la valeur choisie.
/// `toutes_bases` : la catégorie de l'objet (« toutes les bottes ») au lieu de sa base.
pub fn recherche_choisie(
    objet: &Objet,
    choix: &[ChoixMod],
    toutes_bases: bool,
) -> Option<RechercheAchat> {
    let mut r = recherche_trade(objet)?;
    let mods = mods_choisis(objet, choix);
    if !mods.is_empty() {
        appliquer_mods(&mut r, objet, &mods);
        ajouter_utilisations(&mut r, objet);
    }
    if toutes_bases && let Some(cat) = categorie_trade(objet) {
        if let Some(q) = r.requete["query"].as_object_mut() {
            q.remove("type");
        }
        r.requete["query"]["filters"]["type_filters"]["filters"]["category"] =
            serde_json::json!({ "option": cat });
    }
    Some(r)
}

/// Élargissement d'une recherche de trade de rare, quand la précédente n'a
/// trouvé aucune annonce.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Elargissement {
    /// Même base, au moins la moitié des mods (arrondie au-dessus).
    MoitieDesMods,
    /// Comme [`Elargissement::MoitieDesMods`], toutes les bases de la catégorie
    /// (« toutes les épées à deux mains »).
    Categorie,
}

/// Étape d'une cote trade : la recherche, et ce qu'elle a d'élargi.
#[derive(Clone, Debug, PartialEq)]
pub struct EtapeTrade {
    pub requete: Value,
    pub elargissement: Option<Elargissement>,
    /// Mods exigés au moins (recherche élargie) sur le total cherché.
    pub mods_min: usize,
    pub mods_total: usize,
}

/// Recherches à essayer dans l'ordre jusqu'à trouver des annonces : la
/// stricte ([`recherche_trade`]), puis pour un rare (ou une tablette magique) d'au moins 2 mods
/// reconnus, la même base avec au moins la moitié des mods, puis toute la
/// catégorie de l'objet. Exiger tous les mods d'un rare ne donne presque
/// jamais d'annonce.
pub fn etapes_trade(objet: &Objet, stricte: &RechercheAchat) -> Vec<EtapeTrade> {
    let total = stricte.filtres.len();
    let mut etapes = vec![EtapeTrade {
        requete: stricte.requete.clone(),
        elargissement: None,
        mods_min: total,
        mods_total: total,
    }];
    // Tablette magique aussi : ses deux mods exigés ensemble ne donnent souvent aucune annonce.
    let elargir =
        objet.rarete == Rarete::Rare || (objet.rarete == Rarete::Magique && est_tablette(objet));
    if !elargir || total < 2 {
        return etapes;
    }
    let min = total.div_ceil(2);
    // Tous les identifiants dans un seul groupe « count » : un filtre à deux
    // identifiants (stat globale ou locale) ne compte qu'une fois sur l'annonce.
    let groupes = stricte.requete["query"]["stats"].as_array();
    let filtres: Vec<Value> = groupes
        .into_iter()
        .flatten()
        .filter(|g| !groupe_utilisations(g))
        .flat_map(|g| g["filters"].as_array().cloned().unwrap_or_default())
        .collect();
    let mut stats = vec![serde_json::json!({
        "type": "count",
        "value": { "min": min },
        "filters": filtres,
    })];
    // Utilisations restantes d'une tablette : toujours exigées, hors du compte des mods.
    stats.extend(
        groupes
            .into_iter()
            .flatten()
            .filter(|g| groupe_utilisations(g))
            .cloned(),
    );
    let mut moitie = stricte.requete.clone();
    moitie["query"]["stats"] = Value::Array(stats);
    etapes.push(EtapeTrade {
        requete: moitie.clone(),
        elargissement: Some(Elargissement::MoitieDesMods),
        mods_min: min,
        mods_total: total,
    });
    if let Some(cat) = categorie_objet(objet) {
        let mut categorie = moitie;
        if let Some(q) = categorie["query"].as_object_mut() {
            q.remove("type");
        }
        categorie["query"]["filters"]["type_filters"]["filters"]["category"] =
            serde_json::json!({ "option": cat });
        etapes.push(EtapeTrade {
            requete: categorie,
            elargissement: Some(Elargissement::Categorie),
            mods_min: min,
            mods_total: total,
        });
    }
    etapes
}

/// Recherches d'une cote relancée avec les mods choisis par le joueur : sa recherche, puis, si
/// elle ne trouve rien, le même élargissement que la cote automatique (au moins la moitié des
/// mods cochés, puis toutes les bases). Sans lui, une relance d'un rare à 5 ou 6 mods cochés ne
/// trouvait presque jamais d'annonce. « Toutes les bases » déjà coché : l'étape de la catégorie,
/// identique à la précédente, n'est pas refaite.
pub fn etapes_relance(objet: &Objet, choisie: &RechercheAchat) -> Vec<EtapeTrade> {
    let mut etapes = etapes_trade(objet, choisie);
    etapes.dedup_by(|b, a| b.requete == a.requete);
    etapes
}

/// Valeur en Exalted de chaque devise de la page `Currency` de poe.ninja (identifiants communs au
/// site de trade : `exalted`, `divine`, `chaos`, `alch`…).
pub fn taux_devises(page_devises: &Value) -> BTreeMap<String, f64> {
    let mut t = BTreeMap::new();
    let Ok(facteur) = facteur_exalted(page_devises) else {
        return t;
    };
    for l in page_devises["lines"].as_array().into_iter().flatten() {
        if let (Some(id), Some(v)) = (l["id"].as_str(), l["primaryValue"].as_f64())
            && v.is_finite()
            && v > 0.0
        {
            t.insert(id.to_string(), v * facteur);
        }
    }
    t.insert("exalted".into(), 1.0);
    t
}

/// Prix en Exalted des annonces d'une réponse `fetch` du site de trade (devise inconnue : ignorée).
pub fn prix_annonces(fetch: &Value, taux: &BTreeMap<String, f64>) -> Vec<f64> {
    prix_annonces_sauf(fetch, taux, None)
}

/// Vrai si l'annonce est du compte `compte` (« Nom#1234 », ou « Nom » seul : tous ses
/// discriminants), sans tenir compte de la casse.
fn annonce_du_compte(annonce: &Value, compte: &str) -> bool {
    let Some(nom) = annonce["listing"]["account"]["name"].as_str() else {
        return false;
    };
    let compte = compte.trim();
    if compte.is_empty() {
        return false;
    }
    let nom = nom.to_lowercase();
    let compte = compte.to_lowercase();
    nom == compte || (!compte.contains('#') && nom.split('#').next() == Some(compte.as_str()))
}

/// [`prix_annonces`] sans les annonces du compte du joueur (réglage « Nom de compte »).
pub fn prix_annonces_sauf(
    fetch: &Value,
    taux: &BTreeMap<String, f64>,
    compte: Option<&str>,
) -> Vec<f64> {
    fetch["result"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| !compte.is_some_and(|c| annonce_du_compte(r, c)))
        .filter_map(|r| {
            let p = &r["listing"]["price"];
            let montant = p["amount"].as_f64().filter(|v| v.is_finite() && *v > 0.0)?;
            Some(montant * taux.get(p["currency"].as_str()?)?)
        })
        .collect()
}

/// Une annonce lue sur le site de trade, détaillée dans la cote seule (Alt+D sans Ctrl+C).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnnonceTrade {
    /// Prix demandé, dans la devise du vendeur.
    pub amount: f64,
    pub currency: String,
    /// Même prix en Exalted (cours du marché), si la devise est cotée.
    pub exalted: Option<f64>,
    /// Mise en ligne de l'annonce (RFC 3339), pour son âge.
    pub indexed: Option<String>,
    pub ilvl: Option<u32>,
    pub quality: Option<u32>,
    pub corrupted: bool,
    /// Compte du vendeur (« Nom#1234 »), affiché à la demande de Max du 15/12/2026.
    pub seller: Option<String>,
    /// Vente immédiate (Instant Buyout) plutôt qu'échange en personne.
    pub instant: bool,
    /// Message à envoyer au vendeur (échange en personne), tel que le site le donne.
    pub whisper: Option<String>,
    /// Échange en personne en ligne depuis plus de 24 h : souvent oubliée, écartée de la cote s'il
    /// en reste assez. Jamais pour une vente immédiate, toujours achetable.
    pub stale: bool,
}

/// Annonces lues, dans l'ordre du site (les moins chères d'abord), sans celles du compte du
/// joueur. `statut` : `query.status.option` de la recherche ; avec « available » (les deux), une
/// annonce sans message à envoyer est une vente immédiate. `recentes_depuis` : horodatage RFC 3339
/// (UTC, même format que le site) avant lequel une annonce est ancienne.
pub fn annonces_detail(
    fetch: &Value,
    taux: &BTreeMap<String, f64>,
    compte: Option<&str>,
    statut: &str,
    recentes_depuis: Option<&str>,
) -> Vec<AnnonceTrade> {
    fetch["result"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| !compte.is_some_and(|c| annonce_du_compte(r, c)))
        .filter_map(|r| {
            let listing = &r["listing"];
            let p = &listing["price"];
            let amount = p["amount"].as_f64().filter(|v| v.is_finite() && *v > 0.0)?;
            let currency = p["currency"].as_str()?.to_string();
            let item = &r["item"];
            let quality = item["properties"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|q| matches!(q["name"].as_str(), Some("[Quality]" | "Quality")))
                .and_then(|q| q["values"][0][0].as_str())
                .and_then(|v| v.trim_matches(|c: char| !c.is_ascii_digit()).parse().ok());
            let whisper = listing["whisper"]
                .as_str()
                .map(str::trim)
                .filter(|w| !w.is_empty())
                .map(String::from);
            let indexed = listing["indexed"].as_str().map(String::from);
            let instant = match statut {
                "securable" => true,
                "online" => false,
                _ => whisper.is_none(),
            };
            // Une vente immédiate reste achetable quel que soit son âge (remarque de Max du 15/12).
            let ancienne =
                matches!((&indexed, recentes_depuis), (Some(i), Some(d)) if i.as_str() < d);
            Some(AnnonceTrade {
                exalted: taux.get(&currency).map(|t| arrondi(amount * t)),
                amount,
                currency,
                stale: ancienne && !instant,
                indexed,
                ilvl: item["ilvl"].as_u64().map(|v| v as u32),
                quality,
                corrupted: item["corrupted"].as_bool().unwrap_or(false),
                seller: listing["account"]["name"].as_str().map(String::from),
                instant,
                whisper,
            })
        })
        .collect()
}

/// Un objet en vente lu dans une réponse `fetch` du site de trade : de quoi le comparer à l'objet
/// porté (répartition d'un budget, idée n°7 lot 2).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjetAnnonce {
    /// Nom (rare, unique) ou base.
    pub nom: String,
    pub base: String,
    /// Lignes de mods : implicites, enchantements, runes, puis explicites (fracturés, désacralisés,
    /// d'établi compris).
    pub lignes: Vec<String>,
    /// Nombre de lignes en tête de `lignes` qui sont implicites (implicites, enchantements,
    /// runes) : pour écrire l'objet au format de Path of Building.
    pub implicites: usize,
    /// Rareté (« Rare », « Unique », « Magic », « Normal »).
    pub rarete: String,
    /// Propriétés affichées (« Armour », « 412 »), pour les défenses de la pièce.
    pub proprietes: Vec<(String, String)>,
    pub qualite: Option<f64>,
    /// Prix demandé et sa devise ; `exalted` : le même converti par les cours donnés (Exalted en
    /// PoE 2, Chaos en PoE 1).
    pub montant: f64,
    pub devise: String,
    pub exalted: Option<f64>,
    pub vendeur: Option<String>,
    pub whisper: Option<String>,
    pub instant: bool,
    pub corrompu: bool,
}

/// Objets en vente d'une réponse `fetch` (sans les annonces du compte du joueur). `statut` :
/// `query.status.option` de la recherche, comme [`annonces_detail`].
pub fn objets_annonces(
    fetch: &Value,
    taux: &BTreeMap<String, f64>,
    compte: Option<&str>,
    statut: &str,
) -> Vec<ObjetAnnonce> {
    fetch["result"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| !compte.is_some_and(|c| annonce_du_compte(r, c)))
        .filter_map(|r| {
            let listing = &r["listing"];
            let p = &listing["price"];
            let montant = p["amount"].as_f64().filter(|v| v.is_finite() && *v > 0.0)?;
            let devise = p["currency"].as_str()?.to_string();
            let item = &r["item"];
            let base = item["typeLine"]
                .as_str()
                .or_else(|| item["baseType"].as_str())?
                .to_string();
            let nom = item["name"]
                .as_str()
                .filter(|n| !n.is_empty())
                .map_or_else(|| base.clone(), String::from);
            let mut lignes: Vec<String> = Vec::new();
            let mut implicites = 0;
            for cle in [
                "implicitMods",
                "enchantMods",
                "runeMods",
                "fracturedMods",
                "explicitMods",
                "desecratedMods",
                "craftedMods",
            ] {
                lignes.extend(
                    item[cle]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                        .flat_map(|l| l.lines())
                        .map(nettoyer_ligne),
                );
                if matches!(cle, "implicitMods" | "enchantMods" | "runeMods") {
                    implicites = lignes.len();
                }
            }
            let rarete = item["rarity"].as_str().map_or_else(
                || {
                    match item["frameType"].as_u64() {
                        Some(0) => "Normal",
                        Some(1) => "Magic",
                        Some(3) => "Unique",
                        _ => "Rare",
                    }
                    .to_string()
                },
                String::from,
            );
            let proprietes: Vec<(String, String)> = item["properties"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|q| {
                    let nom = q["name"].as_str()?.trim_matches(|c| c == '[' || c == ']');
                    let nom = nom.split('|').next_back().unwrap_or(nom).to_string();
                    let v = q["values"][0][0].as_str()?.to_string();
                    Some((nom, v))
                })
                .collect();
            let qualite = proprietes
                .iter()
                .find(|(n, _)| n == "Quality")
                .and_then(|(_, v)| v.trim_matches(|c: char| !c.is_ascii_digit()).parse().ok());
            let whisper = listing["whisper"]
                .as_str()
                .map(str::trim)
                .filter(|w| !w.is_empty())
                .map(String::from);
            let instant = match statut {
                "securable" => true,
                "online" => false,
                _ => whisper.is_none(),
            };
            Some(ObjetAnnonce {
                exalted: taux.get(&devise).map(|t| montant * t),
                nom,
                base,
                lignes,
                implicites,
                rarete,
                proprietes,
                qualite,
                montant,
                devise,
                vendeur: listing["account"]["name"].as_str().map(String::from),
                whisper,
                instant,
                corrompu: item["corrupted"].as_bool().unwrap_or(false),
            })
        })
        .collect()
}

impl ObjetAnnonce {
    /// L'objet au format texte de Path of Building (PoE 1 : essayé par PoB embarqué).
    pub fn texte_pob(&self) -> String {
        let rarete = self.rarete.to_uppercase();
        let mut t = format!("Rarity: {rarete}\n");
        if self.nom != self.base {
            t.push_str(&format!("{}\n", self.nom));
        }
        t.push_str(&format!("{}\n", self.base));
        if let Some(q) = self.qualite {
            t.push_str(&format!("Quality: {q}\n"));
        }
        t.push_str(&format!("Implicits: {}\n", self.implicites));
        for l in &self.lignes {
            t.push_str(l);
            t.push('\n');
        }
        if self.corrompu {
            t.push_str("Corrupted\n");
        }
        t
    }
}

/// Ligne de mod du site de trade sans ses balises (« [Resistances|+12% to Fire Resistance] »
/// → « +12% to Fire Resistance »).
fn nettoyer_ligne(l: &str) -> String {
    let mut out = String::with_capacity(l.len());
    let mut reste = l;
    while let Some(i) = reste.find('[') {
        out.push_str(&reste[..i]);
        let Some(j) = reste[i..].find(']') else {
            out.push_str(&reste[i..]);
            reste = "";
            break;
        };
        let dedans = &reste[i + 1..i + j];
        out.push_str(dedans.split('|').next_back().unwrap_or(dedans));
        reste = &reste[i + j + 1..];
    }
    out.push_str(reste);
    out.trim().to_string()
}

/// Annonces récentes nécessaires pour écarter les anciennes de la cote.
pub const ANNONCES_RECENTES_MIN: usize = 3;

/// Prix en Exalted retenus pour la cote : les annonces récentes s'il y en a assez, sinon toutes.
/// Renvoie aussi le nombre d'annonces anciennes écartées.
pub fn prix_retenus(annonces: &[AnnonceTrade]) -> (Vec<f64>, usize) {
    let recentes: Vec<f64> = annonces
        .iter()
        .filter(|a| !a.stale)
        .filter_map(|a| a.exalted)
        .collect();
    let toutes: Vec<f64> = annonces.iter().filter_map(|a| a.exalted).collect();
    if recentes.len() >= ANNONCES_RECENTES_MIN {
        let ecartees = toutes.len() - recentes.len();
        (recentes, ecartees)
    } else {
        (toutes, 0)
    }
}

/// Prix conseillé pour vendre vite, en Exalted : 5 % sous l'annonce la moins chère (sous la
/// deuxième dès 5 annonces, la première pouvant être un prix d'appel).
pub fn prix_vente_rapide(prix: &[f64]) -> Option<f64> {
    let mut p: Vec<f64> = prix
        .iter()
        .copied()
        .filter(|v| v.is_finite() && *v > 0.0)
        .collect();
    p.sort_by(f64::total_cmp);
    let base = if p.len() >= 5 { p[1] } else { *p.first()? };
    Some(base * 0.95)
}

/// Fourchette des annonces les moins chères : (bas, médiane, haut). Dès 5 annonces, la moins chère
/// est écartée (prix d'appel ou erreur de saisie).
pub fn fourchette(prix: &[f64]) -> Option<(f64, f64, f64)> {
    let mut p: Vec<f64> = prix.iter().copied().filter(|v| v.is_finite()).collect();
    p.sort_by(f64::total_cmp);
    if p.len() >= 5 {
        p.remove(0);
    }
    let (bas, haut) = (*p.first()?, *p.last()?);
    let n = p.len();
    let mediane = if n % 2 == 1 {
        p[n / 2]
    } else {
        (p[n / 2 - 1] + p[n / 2]) / 2.0
    };
    Some((bas, mediane, haut))
}

#[cfg(test)]
mod tests {
    use super::*;
    const TABLETTE: &str = "Item Class: Tablet\nRarity: Magic\nTreasurer's Overseer Tablet of Shrines\n--------\nItem Level: 68\n--------\nEmpowers the Map Boss of a Map (implicit)\n10 uses remaining (implicit)\n--------\nMap contains 3 additional Rare Chests\nMap has 94% increased chance to contain Shrines\n--------\nCan be used in a personal Map Device to add modifiers to a Map.\n";

    #[test]
    fn tablette_magique_par_base_mods_et_utilisations() {
        let o = parser(TABLETTE).unwrap();
        let r = recherche_trade(&o).expect("tablette cotée");
        let q = &r.requete["query"];
        assert_eq!(q["type"], "Overseer Tablet");
        assert_eq!(
            q["filters"]["type_filters"]["filters"]["rarity"]["option"],
            "magic"
        );
        let stats = q["stats"].as_array().unwrap();
        let ids: Vec<&str> = stats
            .iter()
            .flat_map(|g| g["filters"].as_array().unwrap())
            .filter_map(|f| f["id"].as_str())
            .collect();
        assert!(ids.contains(&"explicit.stat_231864447"), "{ids:?}");
        assert_eq!(ids.len(), 3, "{ids:?}");
        let utilisations = stats.iter().find(|g| groupe_utilisations(g)).unwrap();
        assert_eq!(utilisations["filters"][0]["value"]["min"], 10.0);
        // Le mode d'emploi n'est ni cherché ni signalé « non cherchable ».
        assert!(r.ignorees.is_empty(), "{:?}", r.ignorees);
        assert_eq!(mods_trade(&o).len(), 2);
        assert_eq!(categorie_trade(&o), Some("map.tablet"));
        // Aucune annonce avec les deux mods : au moins un, puis toutes les tablettes.
        let etapes = etapes_trade(&o, &r);
        assert_eq!(etapes.len(), 3);
        assert_eq!(etapes[1].mods_min, 1);
    }

    #[test]
    fn tablette_rare_elargie_garde_les_utilisations() {
        let texte = TABLETTE
            .replace(
                "Rarity: Magic\nTreasurer's Overseer Tablet of Shrines",
                "Rarity: Rare\nDoom Seal\nOverseer Tablet",
            )
            .replace("10 uses remaining", "7 uses remaining");
        let o = parser(&texte).unwrap();
        let r = recherche_trade(&o).expect("tablette rare cotée");
        assert_eq!(r.requete["query"]["type"], "Overseer Tablet");
        let etapes = etapes_trade(&o, &r);
        assert_eq!(etapes.len(), 3);
        for e in &etapes[1..] {
            let stats = e.requete["query"]["stats"].as_array().unwrap();
            assert_eq!(stats.len(), 2, "{stats:?}");
            assert_eq!(stats[0]["filters"].as_array().unwrap().len(), 2);
            assert_eq!(stats[1]["filters"][0]["value"]["min"], 7.0);
        }
        assert_eq!(
            etapes[2].requete["query"]["filters"]["type_filters"]["filters"]["category"]["option"],
            "map.tablet"
        );
    }

    #[test]
    fn tablette_mods_choisis_garde_les_utilisations() {
        let o = parser(TABLETTE).unwrap();
        let choix = [
            ChoixMod {
                enabled: true,
                value: Some(2.0),
            },
            ChoixMod {
                enabled: false,
                value: None,
            },
        ];
        let r = recherche_choisie(&o, &choix, true).unwrap();
        let q = &r.requete["query"];
        assert!(q["type"].is_null());
        assert_eq!(
            q["filters"]["type_filters"]["filters"]["category"]["option"],
            "map.tablet"
        );
        let stats = q["stats"].as_array().unwrap();
        assert_eq!(stats.len(), 2, "{stats:?}");
        assert_eq!(stats[0]["filters"][0]["value"]["min"], 2.0);
        assert!(groupe_utilisations(&stats[1]));
    }

    #[test]
    fn tablette_normale_par_sa_base() {
        let texte = "Item Class: Tablet\nRarity: Normal\nRitual Tablet\n--------\nItem Level: 75\n--------\nAdds Ritual Altars to a Map (implicit)\n4 uses remaining (implicit)\n--------\nCan be used in a personal Map Device to add modifiers to a Map.\n";
        let o = parser(texte).unwrap();
        let r = recherche_trade(&o).unwrap();
        assert_eq!(r.requete["query"]["type"], "Ritual Tablet");
        assert_eq!(
            r.requete["query"]["stats"][0]["filters"][0]["value"]["min"],
            4.0
        );
    }
    use crate::parser::parser;

    fn donnees(nom: &str) -> Value {
        let chemin = format!("{}/tests/donnees/cote/{nom}", env!("CARGO_MANIFEST_DIR"));
        serde_json::from_str(&std::fs::read_to_string(chemin).unwrap()).unwrap()
    }

    fn corpus(nom: &str) -> Objet {
        let chemin = format!(
            "{}/../../tests/corpus/objets/{nom}",
            env!("CARGO_MANIFEST_DIR")
        );
        parser(&std::fs::read_to_string(chemin).unwrap()).unwrap()
    }

    fn devise(nom: &str, pile: Option<&str>) -> Objet {
        let pile = pile.map_or(String::new(), |p| format!("--------\nStack Size: {p}\n"));
        parser(&format!(
            "Item Class: Stackable Currency\nRarity: Currency\n{nom}\n{pile}"
        ))
        .unwrap()
    }

    #[test]
    fn choisit_les_pages_selon_l_objet() {
        assert_eq!(pages(&corpus("devise.txt"))[0], "Currency");
        assert_eq!(pages(&corpus("devise.txt")).len(), ECHANGE.len());
        let essence = devise("Greater Essence of Ruin", Some("3/10"));
        assert_eq!(&pages(&essence)[..2], ["Essences", "Currency"]);
        assert_eq!(pages(&devise("Omen of Light", None))[0], "Ritual");
        assert_eq!(pages(&devise("Uncut Skill Gem", None))[0], "UncutGems");
        assert_eq!(pages(&corpus("gemme.txt"))[0], "LineageSupportGems");
        // L'équipement n'est pas coté par poe.ninja PoE 2.
        assert!(pages(&corpus("rare-bague-avance.txt")).is_empty());
        assert!(pages(&corpus("magique-amulette.txt")).is_empty());
        assert!(pages(&corpus("unique-gants.txt")).is_empty());
        assert!(pages(&corpus("normal-bouclier.txt")).is_empty());
    }

    #[test]
    fn cote_une_pile_en_exalts() {
        let page = donnees("ninja-currency.json");
        let div = exalts_par_divine(&page).unwrap();
        assert!((div - 500.25).abs() < 0.1, "{div}");
        // L'Exalted vaut exactement 1 (ancre de la conversion).
        let ex = coter(&page, &corpus("devise.txt")).unwrap();
        assert_eq!(ex.quantite, 7);
        assert!((ex.unite - 1.0).abs() < 1e-9);
        assert!((ex.total - 7.0).abs() < 1e-9);
        let chaos = coter(&page, &devise("Chaos Orb", Some("20/20"))).unwrap();
        assert!((chaos.unite - 47.5).abs() < 0.1, "{}", chaos.unite);
        assert_eq!(chaos.quantite, 20);
        assert_eq!(coter(&page, &devise("Objet inconnu", None)), None);
    }

    #[test]
    fn cote_une_essence_et_une_gemme_brute_par_niveau() {
        let essences = donnees("ninja-essences.json");
        let e = coter(&essences, &devise("Essence of Delirium", None)).unwrap();
        assert!((e.unite - 2.54 * 500.25).abs() < 1.0, "{}", e.unite);
        assert_eq!(e.quantite, 1);
        let gemme = parser(
            "Item Class: Uncut Skill Gems\nRarity: Currency\nUncut Skill Gem\n--------\nLevel: 19\n--------\nCreates a Skill Gem.",
        )
        .unwrap();
        let g = coter(&donnees("ninja-uncutgems.json"), &gemme).unwrap();
        assert!((g.unite - 0.08158 * 500.25).abs() < 0.1, "{}", g.unite);
    }

    /// Texte copié d'un Wombgift (Ctrl+C en jeu, rapporté chez Exiled Exchange 2, ticket 980).
    const WOMBGIFT: &str = "Item Class: Wombgifts\nRarity: Currency\nBanded Wombgift\n--------\nItem Level: 65\nRequires 108 Hiveblood\n--------\nCan grow into a Belt on the Genesis Tree\n--------\nPlace this item into the belt womb on the Genesis Tree. Right click to retrieve from the Genesis Tree.\n";

    #[test]
    fn wombgift_cote_sur_le_trade_par_type_et_niveau() {
        let o = parser(WOMBGIFT).unwrap();
        assert!(est_wombgift(&o));
        assert_eq!(o.niveau_objet, Some(65));
        // Ni poe.ninja ni l'échange de devises : pas de page à consulter.
        assert!(pages(&o).is_empty());
        let r = recherche_trade(&o).expect("wombgift coté sur le trade");
        assert_eq!(r.requete["query"]["type"], "Banded Wombgift");
        assert_eq!(
            r.requete["query"]["filters"]["type_filters"]["filters"]["ilvl"]["min"],
            65
        );
        assert!(r.requete["query"]["filters"]["type_filters"]["filters"]["rarity"].is_null());
        assert!(r.filtres.is_empty());
        assert!(mods_trade(&o).is_empty());
        assert_eq!(etapes_trade(&o, &r).len(), 1);
        let choisie = recherche_choisie(&o, &[], false).unwrap();
        assert_eq!(choisie.requete, r.requete);
        // Les autres Wombgifts aussi, même sans la classe.
        let lavish = parser(
            &WOMBGIFT
                .replace("Item Class: Wombgifts\n", "")
                .replace("Banded", "Lavish"),
        )
        .unwrap();
        assert!(est_wombgift(&lavish));
        assert!(!est_wombgift(&devise("Breach Splinter", Some("12/300"))));
    }

    #[test]
    fn mods_sur_deux_lignes_negatifs_et_de_reliques_cherches() {
        // Mod 1.0 écrit sur deux lignes : une seule stat de trade.
        let o = parser("Item Class: Amulets\nRarity: Rare\nDoom Song\nGold Amulet\n--------\nItem Level: 80\n--------\nSkills which can be boosted by Elemental Ground Surfaces can\nalso be Boosted by Blood Ground\n+25 to maximum Life\n").unwrap();
        let r = recherche_trade(&o).unwrap();
        assert_eq!(r.filtres.len(), 2, "{:?}", r.filtres);
        assert!(
            r.filtres
                .iter()
                .any(|f| f.ids == ["explicit.stat_1094683419"])
        );
        // Valeur négative : le site écrit « # ».
        let s = parser("Item Class: Sceptres\nRarity: Rare\nDoom Song\nOmen Sceptre\n--------\nItem Level: 80\n--------\nEnemies in your Storms have -10% to all Elemental Resistances\n").unwrap();
        assert_eq!(recherche_trade(&s).unwrap().filtres.len(), 1);
        // Relique : stats « sanctum » du site.
        let rel = parser("Item Class: Relics\nRarity: Magic\nVase Relic of Honour\n--------\nItem Level: 60\n--------\n15% increased maximum Honour\n").unwrap();
        let r = recherche_trade(&rel).unwrap();
        assert_eq!(r.filtres.len(), 1);
        assert!(r.filtres[0].ids[0].starts_with("sanctum."));
    }

    #[test]
    fn mods_d_uniques_valeur_fixe_option_et_texte_fixe() {
        // Original Sin copié avec Ctrl+Alt+C : valeur fixe « 144(120)% », texte fixe « is 0 ».
        let o = parser("Item Class: Rings\nRarity: Unique\nOriginal Sin\nAmethyst Ring\n--------\nItem Level: 80\n--------\n{ Unique Modifier — Elemental, Chaos }\n144(120)% of Elemental Damage Converted to Chaos Damage\n{ Unique Modifier — Chaos, Resistance }\n+21(17-23)% to Chaos Resistance\n{ Unique Modifier }\nChaos Resistance of Enemies in your Presence is 0\n--------\nCorrupted\n").unwrap();
        let m = mods_trade(&o);
        assert!(m.iter().all(|m| m.searchable), "{m:?}");
        assert_eq!(
            m[0].text,
            "144% of Elemental Damage Converted to Chaos Damage"
        );
        assert_eq!(m[2].value, None);
        // Stat à option : cherchée par son option.
        let a = parser("Item Class: Amulets\nRarity: Rare\nDoom Song\nGold Amulet\n--------\nItem Level: 80\n--------\n+2 to Level of all Arc Skills\nCurse Enemies with Enfeeble on Block\n").unwrap();
        let r = recherche_trade(&a).unwrap();
        assert_eq!(r.filtres.len(), 2);
        let stats = r.requete["query"]["stats"].to_string();
        assert!(stats.contains(r#""option":98"#), "{stats}");
        assert_eq!(r.filtres[1].min, Some(100.0));
    }

    #[test]
    fn implicites_enchantements_et_competences_proposes_decoches() {
        let o = parser("Item Class: Sceptres\nRarity: Unique\nGuiding Palm\nOmen Sceptre\n--------\nItem Level: 80\n--------\nGrants Skill: Level 15 Purity of Fire (implicit)\n+8% to Chaos Resistance (implicit)\n--------\n+20 to Strength\n--------\n25% increased Global Defences (enchant)\n--------\nCorrupted\n").unwrap();
        let m = mods_trade(&o);
        let textes: Vec<&str> = m.iter().map(|m| m.text.as_str()).collect();
        assert!(
            textes.contains(&"Grants Skill: Level 15 Purity of Fire (implicit)"),
            "{textes:?}"
        );
        assert!(
            textes.iter().any(|t| t.contains("Chaos Resistance")),
            "{textes:?}"
        );
        assert!(m.iter().all(|m| !m.enabled), "unique : rien de coché");
        let choix: Vec<ChoixMod> = m
            .iter()
            .map(|_| ChoixMod {
                enabled: true,
                value: None,
            })
            .collect();
        let r = recherche_choisie(&o, &choix, false).unwrap();
        let stats = r.requete["query"]["stats"].to_string();
        assert!(stats.contains("skill.purity_of_fire"), "{stats}");
    }

    #[test]
    fn relance_elargie_si_rien_trouve() {
        let o = parser("Item Class: Rings\nRarity: Rare\nDemon Knuckle\nBreach Ring\n--------\nItem Level: 79\n--------\n+20% to Maximum Quality (implicit)\n--------\nMinions deal 41% increased Damage\nMinions deal 36% increased Damage if you've Hit Recently\nMinions have 9% increased Attack and Cast Speed\nMinions have +35% to all Elemental Resistances\n16% increased Cast Speed\n").unwrap();
        let mut choix: Vec<ChoixMod> = mods_trade(&o)
            .iter()
            .map(|m| ChoixMod {
                enabled: m.enabled,
                value: m.value,
            })
            .collect();
        choix[0].value = Some(35.0);
        choix[4].enabled = false;
        let r = recherche_choisie(&o, &choix, false).unwrap();
        let e = etapes_relance(&o, &r);
        assert_eq!(e.len(), 3);
        assert_eq!(e[1].mods_min, 2);
        assert_eq!(e[1].mods_total, 4);
        assert!(e[0].requete.to_string().contains("35"));
        // Toutes les bases déjà cochées : pas deux fois la même recherche.
        let r = recherche_choisie(&o, &choix, true).unwrap();
        let e = etapes_relance(&o, &r);
        assert_eq!(e.len(), 2);
        assert_eq!(e[1].elargissement, Some(Elargissement::MoitieDesMods));
    }

    #[test]
    fn monnaie_sans_cours_cherchee_sur_le_trade_par_son_nom() {
        let o = devise("Omen of Answered Prayers", Some("2/10"));
        let r = recherche_trade(&o).expect("monnaie cherchée sur le trade");
        assert_eq!(r.requete["query"]["type"], "Omen of Answered Prayers");
        assert!(r.requete["query"]["filters"].is_null());
        assert!(mods_trade(&o).is_empty());
        assert_eq!(etapes_trade(&o, &r).len(), 1);
        // Une gemme n'est pas une monnaie : pas de secours trade.
        assert!(recherche_trade(&corpus("gemme.txt")).is_none());
    }

    const CEINTURE_NORMALE: &str = "Item Class: Belts\nRarity: Normal\nUtility Belt\n--------\nItem Level: 55\n--------\n20% of Flask Recovery applied Instantly (implicit)\nHas 1 Charm Slot (implicit)\n";

    #[test]
    fn prepare_la_recherche_trade() {
        let u = recherche_trade(&corpus("unique-gants.txt")).unwrap();
        assert_eq!(
            u.requete["query"]["filters"]["type_filters"]["filters"]["rarity"]["option"],
            "unique"
        );
        assert!(u.requete["query"]["name"].is_string());
        let r = recherche_trade(&corpus("rare-bague-avance.txt")).unwrap();
        assert!(!r.filtres.is_empty());
        assert_eq!(r.requete["sort"]["price"], "asc");
        // Objet magique : base retrouvée dans le nom, mods explicites, rareté magique.
        let m = recherche_trade(&corpus("magique-amulette.txt")).unwrap();
        let q = &m.requete["query"];
        assert_eq!(q["type"], "Amber Amulet");
        assert_eq!(
            q["filters"]["type_filters"]["filters"]["rarity"]["option"],
            "magic"
        );
        assert_eq!(
            q["filters"]["misc_filters"]["filters"]["corrupted"]["option"],
            "false"
        );
        assert!(!m.filtres.is_empty(), "{:?}", m.ignorees);
        // Non identifié : la base, le niveau d'objet, « non identifié ».
        let r = recherche_trade(&corpus("rare-non-identifie.txt")).unwrap();
        let q = &r.requete["query"];
        assert_eq!(q["type"], "Votive Raiment");
        assert_eq!(
            q["filters"]["type_filters"]["filters"]["rarity"]["option"],
            "rare"
        );
        assert_eq!(q["filters"]["type_filters"]["filters"]["ilvl"]["min"], 82);
        assert_eq!(
            q["filters"]["misc_filters"]["filters"]["identified"]["option"],
            "false"
        );
        // Objet normal : sa base, son niveau d'objet en plancher, pas de mods.
        let n = recherche_trade(&parser(CEINTURE_NORMALE).unwrap()).unwrap();
        let q = &n.requete["query"];
        assert_eq!(q["type"], "Utility Belt");
        assert_eq!(
            q["filters"]["type_filters"]["filters"]["rarity"]["option"],
            "normal"
        );
        assert_eq!(q["filters"]["type_filters"]["filters"]["ilvl"]["min"], 55);
        assert!(q["filters"]["type_filters"]["filters"]["quality"].is_null());
        assert_eq!(
            q["filters"]["misc_filters"]["filters"]["corrupted"]["option"],
            "false"
        );
        assert!(q["stats"].is_null());
        assert_eq!(n.requete["sort"]["price"], "asc");
        let bouclier = recherche_trade(&corpus("normal-bouclier.txt")).unwrap();
        assert_eq!(
            bouclier.requete["query"]["filters"]["type_filters"]["filters"]["rarity"]["option"],
            "normal"
        );
        // Une monnaie : son nom seul, le secours quand le marché ne la cote pas.
        let devise = recherche_trade(&corpus("devise.txt")).unwrap();
        assert!(devise.requete["query"]["filters"].is_null());
    }

    #[test]
    fn propose_les_mods_de_l_objet() {
        // Rare : ses mods explicites, cochés comme la cote automatique, à 80 % de leur valeur.
        let rare = corpus("rare-bague-avance.txt");
        let mods = mods_trade(&rare);
        let textes: Vec<&str> = mods.iter().map(|m| m.text.as_str()).collect();
        // Plus l'implicite de résistance, en total décoché (comme Exiled Exchange 2).
        assert_eq!(mods.len(), 4, "{textes:?}");
        let implicite = mods
            .iter()
            .find(|m| m.text.contains("Elemental Resistance"))
            .unwrap();
        assert!(implicite.searchable && !implicite.enabled);
        let auto = recherche_trade(&rare).unwrap();
        assert_eq!(
            mods.iter().filter(|m| m.enabled).count(),
            auto.filtres.len()
        );
        let force = mods.iter().find(|m| m.text.contains("Strength")).unwrap();
        assert!(force.searchable && force.enabled);
        assert_eq!(force.value, Some(9.6));
        // Unique : cherché par son nom, ses mods proposés décochés.
        let unique = mods_trade(&corpus("unique-gants.txt"));
        assert_eq!(unique.len(), 4);
        assert!(unique.iter().all(|m| !m.enabled));
        assert!(unique.iter().any(|m| m.searchable));
        // Objet normal, non identifié, monnaie : rien à choisir.
        assert!(mods_trade(&corpus("normal-bouclier.txt")).is_empty());
        assert!(mods_trade(&corpus("rare-non-identifie.txt")).is_empty());
        assert!(mods_trade(&corpus("devise.txt")).is_empty());
    }

    #[test]
    fn cherche_les_mods_choisis() {
        let rare = corpus("rare-bague-avance.txt");
        let mods = mods_trade(&rare);
        // Sans changement, la même recherche que la cote automatique.
        let choix: Vec<ChoixMod> = mods
            .iter()
            .map(|m| ChoixMod {
                enabled: m.enabled,
                value: m.value,
            })
            .collect();
        let pareil = recherche_choisie(&rare, &choix, false).unwrap();
        assert_eq!(pareil.requete, recherche_trade(&rare).unwrap().requete);
        // Seule la Force, à 11 au moins.
        let choix: Vec<ChoixMod> = mods
            .iter()
            .map(|m| {
                let force = m.text.contains("Strength");
                ChoixMod {
                    enabled: force,
                    value: force.then_some(11.0).or(m.value),
                }
            })
            .collect();
        let r = recherche_choisie(&rare, &choix, false).unwrap();
        assert_eq!(r.filtres.len(), 1);
        assert_eq!(r.filtres[0].min, Some(11.0));
        let stats = &r.requete["query"]["stats"];
        let ids: Vec<&Value> = stats
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|g| g["filters"].as_array().unwrap())
            .collect();
        assert_eq!(ids.len(), r.filtres[0].ids.len());
        assert_eq!(ids[0]["value"]["min"], 11.0);
        assert_eq!(r.requete["query"]["type"], "Ruby Ring");
        // Valeur effacée : le mod est cherché sans borne.
        let choix: Vec<ChoixMod> = mods
            .iter()
            .map(|m| ChoixMod {
                enabled: m.text.contains("Strength"),
                value: None,
            })
            .collect();
        let r = recherche_choisie(&rare, &choix, false).unwrap();
        assert_eq!(r.filtres[0].min, None);
        // Aucun mod coché : la base seule, sans groupe de stats vide.
        let aucun: Vec<ChoixMod> = mods
            .iter()
            .map(|m| ChoixMod {
                enabled: false,
                value: m.value,
            })
            .collect();
        let r = recherche_choisie(&rare, &aucun, false).unwrap();
        assert!(r.requete["query"]["stats"].is_null());
        assert_eq!(r.requete["query"]["type"], "Ruby Ring");
        // Unique : son nom, plus les mods cochés.
        let gants = corpus("unique-gants.txt");
        let choix: Vec<ChoixMod> = mods_trade(&gants)
            .iter()
            .map(|m| ChoixMod {
                enabled: m.searchable,
                value: m.value,
            })
            .collect();
        let u = recherche_choisie(&gants, &choix, false).unwrap();
        assert!(u.requete["query"]["name"].is_string());
        assert!(!u.filtres.is_empty());
        assert!(u.requete["query"]["stats"].is_array());
        // Un mod que le trade ne sait pas chercher ne peut pas être coché.
        let m = mods_choisis(
            &gants,
            &[ChoixMod {
                enabled: true,
                value: None,
            }; 4],
        );
        assert!(m.iter().all(|m| m.enabled == m.searchable));
    }

    const BOTTES: &str = "Item Class: Boots\nRarity: Rare\nInvasion Tread\nBulwark Greaves\n--------\nArmour: 458 (augmented)\n--------\nItem Level: 69\n--------\n+138 to Armour\n25% increased Movement Speed\n+72 to maximum Mana\n+23% of Armour also applies to Elemental Damage\n+18% to Cold Resistance\n+12% to Fire Resistance\n+20 to Strength\n";

    #[test]
    fn tendance_sur_sept_jours() {
        let page = serde_json::json!({
            "core": {"primary": "divine", "rates": {"exalted": 100.0}},
            "items": [{"id": "alch", "name": "Orb of Alchemy"}],
            "lines": [{"id": "alch", "primaryValue": 0.006,
                       "sparkline": {"totalChange": -38.81, "data": [0, -8.67, 14.6, 8.09, -15.81, -25.57, -38.81]}}]
        });
        let o = devise("Orb of Alchemy", None);
        let (total, points) = tendance(&page, &o).unwrap();
        assert_eq!(total, -38.81);
        assert_eq!(points.len(), 7);
        assert!(tendance(&page, &devise("Chaos Orb", None)).is_none());
    }

    #[test]
    fn les_runes_comptent_dans_les_totaux() {
        let avec_rune = format!(
            "{}--------\n+14% to Cold Resistance (rune)\n+10% to Chaos Resistance (rune)\n",
            BOTTES
        );
        let bottes = parser(&avec_rune).unwrap();
        let textes: Vec<String> = mods_trade(&bottes).into_iter().map(|m| m.text).collect();
        assert!(
            textes.contains(&"+44% total Elemental Resistance".to_string()),
            "{textes:?}"
        );
        // Total seulement présent sur la rune : ajouté.
        assert!(
            textes.contains(&"+10% total to Chaos Resistance".to_string()),
            "{textes:?}"
        );
        // Éditeur de la cote : une rune ajoutée compte aussi.
        let e = crate::edition::Edition {
            augments: vec!["Glacial Rune".into()],
            qualite: None,
        };
        let editee = crate::edition::objet_edite(BOTTES, &e).unwrap();
        let textes: Vec<String> = mods_trade(&editee).into_iter().map(|m| m.text).collect();
        assert!(
            textes.contains(&"+44% total Elemental Resistance".to_string()),
            "{textes:?}"
        );
    }

    #[test]
    fn cherche_les_totaux_comme_exiled_exchange() {
        let bottes = parser(BOTTES).unwrap();
        let mods = mods_trade(&bottes);
        let textes: Vec<&str> = mods.iter().map(|m| m.text.as_str()).collect();
        // Les deux résistances élémentaires réunies en un total, à leur place.
        assert_eq!(
            textes,
            vec![
                "Armour: 458",
                "25% increased Movement Speed",
                "+72 total maximum Mana",
                "+23% of Armour also applies to Elemental Damage",
                "+30% total Elemental Resistance",
                "+20 total to Strength",
            ]
        );
        assert_eq!(mods[4].value, Some(24.0));
        let r = recherche_trade(&bottes).unwrap();
        // L'armure locale est cherchée sur l'armure totale de l'objet, pas mod par mod.
        assert_eq!(
            r.requete["query"]["filters"]["equipment_filters"]["filters"]["ar"]["min"],
            366.4
        );
        assert!(!r.requete.to_string().contains("3484657501"));
        let ids: Vec<String> = r.filtres.iter().flat_map(|f| f.ids.clone()).collect();
        for id in [
            "pseudo.pseudo_total_elemental_resistance",
            "pseudo.pseudo_total_strength",
            "pseudo.pseudo_total_mana",
            "pseudo.pseudo_increased_movement_speed",
        ] {
            assert!(ids.iter().any(|i| i == id), "{id} absent de {ids:?}");
        }
        // Toutes les bases : la catégorie au lieu du type.
        let choix: Vec<ChoixMod> = mods
            .iter()
            .map(|m| ChoixMod {
                enabled: m.enabled,
                value: m.value,
            })
            .collect();
        let toutes = recherche_choisie(&bottes, &choix, true).unwrap();
        assert!(toutes.requete["query"]["type"].is_null());
        assert_eq!(
            toutes.requete["query"]["filters"]["type_filters"]["filters"]["category"]["option"],
            "armour.boots"
        );
        let meme = recherche_choisie(&bottes, &choix, false).unwrap();
        assert_eq!(meme.requete["query"]["type"], "Bulwark Greaves");
    }

    #[test]
    fn regle_la_valeur_des_mods_cherches() {
        let bottes = parser(BOTTES).unwrap();
        // Valeur exacte : 30 % de résistances, 458 d'armure.
        let exacts = mods_trade_avec(&bottes, 1.0);
        assert_eq!(exacts[4].value, Some(30.0));
        assert_eq!(exacts[0].value, Some(458.0));
        let r = recherche_trade_avec(&bottes, 1.0).unwrap();
        assert_eq!(
            r.requete["query"]["filters"]["equipment_filters"]["filters"]["ar"]["min"],
            458.0
        );
        // −10 % : 27 % de résistances.
        assert_eq!(mods_trade_avec(&bottes, 0.9)[4].value, Some(27.0));
        // Le défaut reste à 80 %.
        assert_eq!(
            mods_trade(&bottes),
            mods_trade_avec(&bottes, achat::PART_CIBLE)
        );
    }

    #[test]
    fn detaille_les_annonces_lues() {
        let taux = BTreeMap::from([("exalted".to_string(), 1.0), ("divine".to_string(), 200.0)]);
        let fetch: Value = serde_json::json!({ "result": [
            { "listing": { "indexed": "2026-12-15T20:00:00Z", "account": { "name": "Autre#9" },
                "price": { "amount": 12, "currency": "exalted" } },
              "item": { "ilvl": 81, "corrupted": true,
                "properties": [{ "name": "[Quality]", "values": [["+20%", 1]] }] } },
            { "listing": { "account": { "name": "Moi#1" }, "price": { "amount": 1, "currency": "exalted" } }, "item": {} },
            { "listing": { "price": { "amount": 1.5, "currency": "divine" } }, "item": { "ilvl": 75 } },
            { "listing": { "price": { "amount": 3, "currency": "inconnue" } }, "item": {} },
            { "listing": { "price": null }, "item": {} },
        ]});
        let a = annonces_detail(
            &fetch,
            &taux,
            Some("moi#1"),
            "available",
            Some("2026-12-14T21:00:00Z"),
        );
        assert_eq!(a.len(), 3);
        assert_eq!(a[0].amount, 12.0);
        assert_eq!(a[0].indexed.as_deref(), Some("2026-12-15T20:00:00Z"));
        assert_eq!(
            (a[0].ilvl, a[0].quality, a[0].corrupted),
            (Some(81), Some(20), true)
        );
        assert_eq!(a[1].exalted, Some(300.0));
        assert_eq!(
            (a[1].ilvl, a[1].quality, a[1].corrupted),
            (Some(75), None, false)
        );
        assert_eq!(a[2].exalted, None);
        // Sans message à envoyer : vente immédiate ; date absente : pas ancienne.
        assert!(a.iter().all(|x| x.instant && !x.stale));
    }

    #[test]
    fn cote_tous_les_types_d_objet() {
        let types = [
            (
                "Item Class: Jewels\nRarity: Rare\nGloom Spark\nRuby\n--------\nItem Level: 80\n--------\n12% increased Fire Damage\n+5% to Fire Resistance\n",
                Some("Ruby"),
            ),
            (
                "Item Class: Jewels\nRarity: Magic\nPotent Ruby of the Fox\n--------\nItem Level: 80\n--------\n12% increased Fire Damage\n",
                Some("Ruby"),
            ),
            (
                "Item Class: Waystones\nRarity: Rare\nDread Haven\nWaystone (Tier 15)\n--------\nWaystone Tier: 15\n--------\nItem Level: 79\n--------\nArea has patches of Ignited Ground\n",
                Some("Waystone (Tier 15)"),
            ),
            (
                "Item Class: Tablet\nRarity: Magic\nBreach Precursor Tablet of the Hunt\n--------\nItem Level: 80\n--------\n+20% increased Quantity of Items found\n",
                Some("Breach Precursor Tablet"),
            ),
            (
                "Item Class: Relics\nRarity: Magic\nVase Relic of Honour\n--------\nItem Level: 60\n--------\n+10% to Maximum Honour\n",
                Some("Vase Relic"),
            ),
            (
                "Item Class: Waystones\nRarity: Magic\nHale Waystone (Tier 15) of the Fox\n--------\nWaystone Tier: 15\n--------\nItem Level: 79\n--------\nArea has patches of Ignited Ground\n",
                Some("Waystone (Tier 15)"),
            ),
            (
                "Item Class: Relics\nRarity: Magic\nIncense Relic of Honour\n--------\nItem Level: 60\n--------\n+10% to Maximum Honour\n",
                Some("Incense Relic"),
            ),
            (
                "Item Class: Life Flasks\nRarity: Magic\nSurgeon's Ultimate Life Flask of the Distiller\n--------\nItem Level: 80\n",
                Some("Ultimate Life Flask"),
            ),
            (
                "Item Class: Charms\nRarity: Magic\nThawing Ruby Charm\n--------\nItem Level: 80\n",
                Some("Ruby Charm"),
            ),
            (
                "Item Class: Charms\nRarity: Unique\nOchre Sunrise\nRuby Charm\n--------\nItem Level: 80\n",
                Some("Ruby Charm"),
            ),
        ];
        for (texte, base) in types {
            let objet = parser(texte).unwrap();
            let r = recherche_trade(&objet).unwrap_or_else(|| panic!("aucune cote : {texte}"));
            assert_eq!(r.requete["query"]["type"].as_str(), base, "{texte}");
        }
    }

    #[test]
    fn type_de_vente_anciennete_et_prix_conseille() {
        let taux = BTreeMap::from([("exalted".to_string(), 1.0)]);
        let annonce = |prix: u32, quand: &str, whisper: Option<&str>| {
            serde_json::json!({ "listing": { "indexed": quand, "whisper": whisper,
                "price": { "amount": prix, "currency": "exalted" } }, "item": {} })
        };
        let fetch = serde_json::json!({ "result": [
            annonce(5, "2026-12-10T10:00:00Z", Some("@Vieux Hi, I would like to buy your item")),
            annonce(10, "2026-12-15T10:00:00Z", None),
            annonce(11, "2026-12-15T11:00:00Z", Some("@B Hi")),
            annonce(12, "2026-12-15T12:00:00Z", Some("  ")),
        ]});
        let depuis = Some("2026-12-14T21:00:00Z");
        let a = annonces_detail(&fetch, &taux, None, "available", depuis);
        assert_eq!(
            a.iter().map(|x| x.stale).collect::<Vec<_>>(),
            [true, false, false, false]
        );
        assert_eq!(
            a.iter().map(|x| x.instant).collect::<Vec<_>>(),
            [false, true, false, true]
        );
        assert_eq!(
            a[0].whisper.as_deref(),
            Some("@Vieux Hi, I would like to buy your item")
        );
        assert_eq!(a[3].whisper, None);
        // Vente immédiate ancienne : pas grisée.
        let vieille_instant =
            serde_json::json!({ "result": [annonce(5, "2026-12-10T10:00:00Z", None)] });
        assert!(!annonces_detail(&vieille_instant, &taux, None, "available", depuis)[0].stale);
        // La recherche dit le type quand elle n'en cherche qu'un.
        assert!(
            annonces_detail(&fetch, &taux, None, "securable", depuis)
                .iter()
                .all(|x| x.instant)
        );
        assert!(
            annonces_detail(&fetch, &taux, None, "online", depuis)
                .iter()
                .all(|x| !x.instant)
        );
        // 3 récentes : l'ancienne à 5 ex est écartée.
        assert_eq!(prix_retenus(&a), (vec![10.0, 11.0, 12.0], 1));
        // Moins de 3 récentes : tout est gardé.
        assert_eq!(prix_retenus(&a[..3]).1, 0);
        assert_eq!(prix_vente_rapide(&[12.0, 10.0, 11.0]), Some(9.5));
        assert_eq!(prix_vente_rapide(&[1.0, 10.0, 11.0, 12.0, 13.0]), Some(9.5));
        assert_eq!(prix_vente_rapide(&[]), None);
    }

    #[test]
    fn ecarte_les_annonces_du_joueur() {
        let taux = BTreeMap::from([("exalted".to_string(), 1.0)]);
        let fetch: Value = serde_json::json!({ "result": [
            { "listing": { "account": { "name": "Moi#1234" }, "price": { "amount": 1, "currency": "exalted" } } },
            { "listing": { "account": { "name": "Autre#9" }, "price": { "amount": 5, "currency": "exalted" } } },
        ]});
        assert_eq!(prix_annonces_sauf(&fetch, &taux, None).len(), 2);
        assert_eq!(prix_annonces_sauf(&fetch, &taux, Some("moi")), vec![5.0]);
        assert_eq!(
            prix_annonces_sauf(&fetch, &taux, Some("Moi#1234")),
            vec![5.0]
        );
        assert_eq!(prix_annonces_sauf(&fetch, &taux, Some("Moi#1")).len(), 2);
        assert_eq!(prix_annonces_sauf(&fetch, &taux, Some("  ")).len(), 2);
    }

    #[test]
    fn elargit_la_recherche_d_un_rare() {
        let objet = parser(
            "Item Class: Two Hand Swords\nRarity: Rare\nVortex Razor\nRippled Longsword\n--------\nItem Level: 19\n--------\n28% increased Physical Damage (rune)\n--------\nGain 4 Mana per enemy killed\n40% increased Physical Damage\nAdds 8 to 9 Physical Damage\n22% increased Elemental Damage with Attacks\n+10% to Critical Damage Bonus\n+2 to Level of all Melee Skills\n",
        )
        .unwrap();
        let stricte = recherche_trade(&objet).unwrap();
        let e = etapes_trade(&objet, &stricte);
        assert_eq!(e.len(), 3);
        assert_eq!(e[0].requete, stricte.requete);
        assert_eq!(e[0].elargissement, None);
        let n = stricte.filtres.len();
        assert_eq!(n, 6);
        // Au moins la moitié des mods, même base.
        let m = &e[1];
        assert_eq!(m.elargissement, Some(Elargissement::MoitieDesMods));
        assert_eq!((m.mods_min, m.mods_total), (3, 6));
        let groupes = m.requete["query"]["stats"].as_array().unwrap();
        assert_eq!(groupes.len(), 1);
        assert_eq!(groupes[0]["type"], "count");
        assert_eq!(groupes[0]["value"]["min"], 3);
        assert_eq!(groupes[0]["filters"].as_array().unwrap().len(), 6);
        assert_eq!(m.requete["query"]["type"], "Rippled Longsword");
        // Puis toute la catégorie.
        let c = &e[2];
        assert_eq!(c.elargissement, Some(Elargissement::Categorie));
        assert!(c.requete["query"].get("type").is_none());
        assert_eq!(
            c.requete["query"]["filters"]["type_filters"]["filters"]["category"]["option"],
            "weapon.twosword"
        );
        assert_eq!(
            c.requete["query"]["filters"]["type_filters"]["filters"]["rarity"]["option"],
            "nonunique"
        );

        // Un unique n'est jamais élargi.
        let u = corpus("unique-gants.txt");
        assert_eq!(etapes_trade(&u, &recherche_trade(&u).unwrap()).len(), 1);
    }

    #[test]
    fn lit_les_annonces_et_leur_fourchette() {
        let taux = taux_devises(&donnees("ninja-currency.json"));
        assert_eq!(taux["exalted"], 1.0);
        // Les bases normales s'affichent souvent en Orb of Alchemy.
        assert!(taux.get("alch").is_some_and(|v| *v > 0.0));
        let fetch: Value = serde_json::json!({ "result": [
            { "listing": { "price": { "amount": 1, "currency": "divine" } } },
            { "listing": { "price": { "amount": 20, "currency": "exalted" } } },
            { "listing": { "price": { "amount": 3, "currency": "inconnue" } } },
            { "listing": null },
        ]});
        let p = prix_annonces(&fetch, &taux);
        assert_eq!(p.len(), 2);
        assert!((p[0] - 500.25).abs() < 0.1);
        assert_eq!(fourchette(&[]), None);
        assert_eq!(fourchette(&[3.0, 1.0]), Some((1.0, 2.0, 3.0)));
        // Dès 5 annonces, la moins chère est écartée.
        assert_eq!(
            fourchette(&[1.0, 10.0, 11.0, 12.0, 40.0]),
            Some((10.0, 11.5, 40.0))
        );
    }

    #[test]
    fn arrondit_pour_l_affichage() {
        assert_eq!(arrondi(1234.4), 1234.0);
        assert_eq!(arrondi(4.26), 4.3);
        assert_eq!(arrondi(0.01234), 0.012);
    }
}

#[cfg(test)]
mod tests_objets_annonces {
    use super::*;
    use serde_json::json;

    #[test]
    fn lit_les_objets_en_vente() {
        let fetch = json!({ "result": [
            { "listing": { "price": { "amount": 2.0, "currency": "divine" },
                "account": { "name": "Vendeur#1" }, "whisper": "@Vendeur salut" },
              "item": { "name": "Doom Grip", "typeLine": "Stocky Mitts", "corrupted": false,
                "properties": [ { "name": "[Armour]", "values": [["120", 1]] },
                                { "name": "[Quality]", "values": [["+20%", 1]] } ],
                "implicitMods": [],
                "explicitMods": ["+[Life|80] to maximum Life", "+25% to [Resistances|Lightning Resistance]"] } },
            { "listing": { "price": { "amount": 5.0, "currency": "inconnue" } },
              "item": { "name": "", "typeLine": "Stocky Mitts", "explicitMods": [] } },
            { "listing": { "price": { "amount": 9.0, "currency": "exalted" }, "account": { "name": "Moi#2" } },
              "item": { "name": "", "typeLine": "Stocky Mitts" } }
        ]});
        let taux = BTreeMap::from([("divine".to_string(), 40.0), ("exalted".to_string(), 1.0)]);
        let v = objets_annonces(&fetch, &taux, Some("Moi"), "available");
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].nom, "Doom Grip");
        assert_eq!(v[0].exalted, Some(80.0));
        assert_eq!(
            v[0].lignes,
            vec!["+80 to maximum Life", "+25% to Lightning Resistance"]
        );
        assert_eq!(
            v[0].proprietes[0],
            ("Armour".to_string(), "120".to_string())
        );
        assert_eq!(v[0].qualite, Some(20.0));
        assert_eq!((v[0].implicites, v[0].rarete.as_str()), (0, "Rare"));
        assert!(!v[0].instant);
        // Devise inconnue : prix en Exalted absent, l'objet reste lisible.
        assert_eq!(v[1].exalted, None);
        assert_eq!(v[1].nom, "Stocky Mitts");
        assert_eq!(
            v[0].texte_pob(),
            "Rarity: RARE\nDoom Grip\nStocky Mitts\nQuality: 20\nImplicits: 0\n+80 to maximum Life\n+25% to Lightning Resistance\n"
        );
    }
}
