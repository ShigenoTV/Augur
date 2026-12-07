//! Cours des devises de PoE 2 d'après l'échange de devises officiel de GGG (décision de Max du
//! 04/12/2026 : source principale des prix des devises PoE 2, poe.ninja en secours).
//!
//! API publique, sans OAuth : `GET https://web.poecdn.com/api/currency-exchange/poe2/<heure>`,
//! où `<heure>` est un horodatage unix tronqué à l'heure. Chaque réponse est un « digest » de
//! l'heure écoulée, toutes ligues confondues : pour chaque marché (paire d'objets, désignés par
//! leur chemin interne `Metadata/Items/...`), le volume échangé de chaque côté et les ratios
//! extrêmes de l'heure (`lowest_ratio`/`highest_ratio` : `{A: a, B: b}` = a A contre b B). L'heure
//! en cours n'est jamais servie (doc GGG, vérifiée le 04/12/2026).
//!
//! Ce module ne fait aucune entrée-sortie : l'appli télécharge les digests et les lui passe.
//! Il en tire un prix en Exalted Orbs par objet, puis fabrique des pages au format de poe.ninja
//! (`core`, `items`, `lines`) pour que l'overlay, la Forge et la cote du trade les lisent comme
//! avant. Les prix restent approximatifs.

use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

use serde::Deserialize;
use serde_json::{Value, json};

/// Racine de l'API d'échange de devises PoE 2.
pub const API: &str = "https://web.poecdn.com/api/currency-exchange/poe2";

/// Nombre d'heures cumulées pour coter : un objet peu échangé a plus de chances d'apparaître.
pub const HEURES: u64 = 3;

pub const EXALTED: &str = "Metadata/Items/Currency/CurrencyAddModToRare";
pub const DIVINE: &str = "Metadata/Items/Currency/CurrencyModValues";
pub const CHAOS: &str = "Metadata/Items/Currency/CurrencyRerollRare";

/// Un marché d'un digest horaire.
#[derive(Debug, Clone, Deserialize)]
pub struct Marche {
    pub league: String,
    pub market_pair: [String; 2],
    #[serde(default)]
    pub volume_traded: HashMap<String, f64>,
    #[serde(default)]
    pub lowest_ratio: HashMap<String, f64>,
    #[serde(default)]
    pub highest_ratio: HashMap<String, f64>,
}

/// Réponse de l'API pour une heure.
#[derive(Debug, Clone, Deserialize)]
pub struct Digest {
    pub next_change_id: u64,
    #[serde(default)]
    pub markets: Vec<Marche>,
}

impl Digest {
    /// Ne garde que les marchés d'une ligue (le digest complet pèse plus d'un Mo).
    pub fn ligue(mut self, ligue: &str) -> Self {
        self.markets.retain(|m| m.league == ligue);
        self
    }
}

/// Heures à demander, de la plus récente à la plus ancienne : la dernière heure terminée, puis
/// les précédentes.
pub fn heures(maintenant: u64, n: u64) -> Vec<u64> {
    let derniere = (maintenant / 3600).saturating_sub(1) * 3600;
    (0..n).map(|i| derniere.saturating_sub(i * 3600)).collect()
}

fn positif(v: Option<&f64>) -> Option<f64> {
    v.copied().filter(|v| v.is_finite() && *v > 0.0)
}

/// Estimation du prix de `x` dans un marché où `y` vaut `prix_y` : (prix, poids). Le prix moyen
/// réellement payé (rapport des volumes) prime ; sans volume, milieu des ratios de l'heure, avec un
/// poids quasi nul.
fn estimation(m: &Marche, x: &str, y: &str, prix_y: f64) -> Option<(f64, f64)> {
    let (vx, vy) = (
        positif(m.volume_traded.get(x)),
        positif(m.volume_traded.get(y)),
    );
    if let (Some(vx), Some(vy)) = (vx, vy) {
        return Some((vy / vx * prix_y, vy * prix_y));
    }
    let taux = |r: &HashMap<String, f64>| Some(positif(r.get(y))? / positif(r.get(x))?);
    let t = match (taux(&m.lowest_ratio), taux(&m.highest_ratio)) {
        (Some(a), Some(b)) => (a * b).sqrt(),
        (Some(a), None) | (None, Some(a)) => a,
        (None, None) => return None,
    };
    Some((t * prix_y, 1e-6))
}

/// Prix de `x` d'après tous ses marchés avec un objet déjà coté (moyenne géométrique pondérée par
/// la valeur échangée).
fn coter(marches: &[&Marche], x: &str, connus: &BTreeMap<String, f64>) -> Option<f64> {
    let (mut somme, mut poids) = (0.0, 0.0);
    for m in marches {
        let [a, b] = &m.market_pair;
        let y = match (a == x, b == x) {
            (true, false) => b,
            (false, true) => a,
            _ => continue,
        };
        let Some(&py) = connus.get(y.as_str()) else {
            continue;
        };
        if let Some((p, w)) = estimation(m, x, y, py)
            && p.is_finite()
            && p > 0.0
        {
            somme += w * p.ln();
            poids += w;
        }
    }
    (poids > 0.0).then(|| (somme / poids).exp())
}

/// Prix en Exalted de chaque objet échangé dans `ligue` sur les digests donnés. L'Exalted vaut 1 ;
/// la Divine puis la Chaos sont cotées d'abord, puis chaque objet d'après ses marchés avec ces
/// trois devises.
pub fn cours(digests: &[Digest], ligue: &str) -> BTreeMap<String, f64> {
    let marches: Vec<&Marche> = digests
        .iter()
        .flat_map(|d| &d.markets)
        .filter(|m| m.league == ligue)
        .collect();
    let mut connus = BTreeMap::new();
    if marches.is_empty() {
        return connus;
    }
    connus.insert(EXALTED.to_string(), 1.0);
    for pivot in [DIVINE, CHAOS, DIVINE] {
        if !connus.contains_key(pivot)
            && let Some(p) = coter(&marches, pivot, &connus)
        {
            connus.insert(pivot.to_string(), p);
        }
    }
    let pivots = connus.clone();
    let mut objets: Vec<&str> = marches
        .iter()
        .flat_map(|m| m.market_pair.iter().map(String::as_str))
        .collect();
    objets.sort_unstable();
    objets.dedup();
    for x in objets {
        if !connus.contains_key(x)
            && let Some(p) = coter(&marches, x, &pivots)
        {
            connus.insert(x.to_string(), p);
        }
    }
    connus
}

/// Écart toléré avec poe.ninja (décision de Max du 07/12/2026) : au-delà de ×2 dans un sens ou
/// dans l'autre, le prix de l'échange officiel est jugé faussé (quelques échanges à des taux
/// absurdes sur un objet peu échangé) et Augur garde celui de poe.ninja.
pub const ECART_MAX: f64 = 2.0;

/// Remplace, dans des cours en Exalted (`Metadata/...` -> prix), ceux qui s'écartent de plus de
/// [`ECART_MAX`] du prix des pages poe.ninja données (n'importe quelle catégorie, au format
/// `core`/`lines`). L'Exalted reste à 1. Renvoie les objets corrigés. Sans page poe.ninja
/// lisible, rien ne change.
pub fn corriger_ecarts(cours: &mut BTreeMap<String, f64>, ninja: &[Value]) -> Vec<String> {
    let mut reference: HashMap<&str, f64> = HashMap::new();
    for doc in ninja {
        let Ok(facteur) = crate::forge::ninja::facteur_exalted(doc) else {
            continue;
        };
        for l in doc["lines"].as_array().into_iter().flatten() {
            if let (Some(id), Some(v)) = (l["id"].as_str(), l["primaryValue"].as_f64())
                && v.is_finite()
                && v > 0.0
            {
                reference.insert(id, v * facteur);
            }
        }
    }
    let table = objets();
    let mut corriges = Vec::new();
    for (meta, prix) in cours.iter_mut() {
        if meta == EXALTED {
            continue;
        }
        let Some(&n) = table.get(meta).and_then(|o| reference.get(o.id.as_str())) else {
            continue;
        };
        let rapport = *prix / n;
        if !(1.0 / ECART_MAX..=ECART_MAX).contains(&rapport) {
            *prix = n;
            corriges.push(meta.clone());
        }
    }
    corriges
}

/// Correspondance d'un objet de l'échange : nom anglais, page poe.ninja (vide si inconnue) et
/// identifiant court (celui de poe.ninja, et du site de trade pour les devises).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Objet {
    pub nom: String,
    pub categorie: String,
    pub id: String,
}

/// Table `data/echange.json` (générée par `tools/gamedata/echange_data.py`).
pub fn objets() -> &'static HashMap<String, Objet> {
    static T: OnceLock<HashMap<String, Objet>> = OnceLock::new();
    T.get_or_init(|| {
        let brut: HashMap<String, [String; 3]> =
            serde_json::from_str(include_str!("../data/echange.json")).unwrap_or_default();
        brut.into_iter()
            .map(|(k, [nom, categorie, id])| (k, Objet { nom, categorie, id }))
            .collect()
    })
}

/// Page au format poe.ninja (`core.primary = "exalted"`, `items`, `lines[].primaryValue`) des
/// objets cotés : ceux d'une catégorie poe.ninja, ou tous avec `None`.
pub fn page(cours: &BTreeMap<String, f64>, categorie: Option<&str>) -> Value {
    let table = objets();
    let mut vus = std::collections::HashSet::new();
    let (mut items, mut lines) = (Vec::new(), Vec::new());
    for (meta, prix) in cours {
        let Some(o) = table.get(meta) else {
            continue;
        };
        if categorie.is_some_and(|c| c != o.categorie) || !vus.insert(o.id.as_str()) {
            continue;
        }
        items.push(json!({ "id": o.id, "name": o.nom, "category": o.categorie }));
        lines.push(json!({ "id": o.id, "primaryValue": prix }));
    }
    json!({
        "core": { "primary": "exalted", "secondary": "divine", "rates": {} },
        "items": items,
        "lines": lines,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn digest() -> Digest {
        let chemin = format!(
            "{}/tests/donnees/echange/digest-2026-12-04.json",
            env!("CARGO_MANIFEST_DIR")
        );
        serde_json::from_str(&std::fs::read_to_string(chemin).unwrap()).unwrap()
    }

    #[test]
    fn heures_terminees_seulement() {
        // 04/12/2026 23:19:48 UTC : la dernière heure servie est 22:00.
        assert_eq!(
            heures(1_796_426_388, 3),
            vec![1_796_421_600, 1_796_418_000, 1_796_414_400]
        );
    }

    /// Digest réel de 21:00 UTC le 04/12/2026, ligue Runes of Aldur (extrait).
    #[test]
    fn digest_reel_converti_en_exalted() {
        let c = cours(&[digest()], "Runes of Aldur");
        assert_eq!(c[EXALTED], 1.0);
        // 33 Divine contre 16 307 Exalted : ≈ 494 Exalted la Divine.
        assert!((c[DIVINE] - 16307.0 / 33.0).abs() < 1e-6, "{}", c[DIVINE]);
        // La Chaos s'échange surtout contre la Divine (4 115 Chaos pour 527 Divine) : ce marché
        // pèse bien plus que le petit marché Chaos/Exalted.
        let chaos = c[CHAOS];
        assert!((55.0..66.0).contains(&chaos), "{chaos}");
        // 100 Orbs of Augmentation pour 1 Exalted.
        assert!((c["Metadata/Items/Currency/CurrencyAddModToMagic"] - 0.01).abs() < 1e-9);
        assert!(c.keys().any(|k| k.contains("Omen")));
        // Autre ligue : autres marchés.
        let s = cours(&[digest()], "Standard");
        assert!((s[DIVINE] - 4768.0 / 19.0).abs() < 1e-6);
        assert!(cours(&[digest()], "Inconnue").is_empty());
    }

    #[test]
    fn sans_volume_milieu_des_ratios() {
        let m: Marche = serde_json::from_value(json!({
            "league": "L",
            "market_pair": ["X", EXALTED],
            "volume_traded": { "X": 0, EXALTED: 0 },
            "lowest_ratio": { "X": 1, EXALTED: 4 },
            "highest_ratio": { "X": 1, EXALTED: 9 },
        }))
        .unwrap();
        let d = Digest {
            next_change_id: 0,
            markets: vec![m],
        };
        assert!((cours(&[d], "L")["X"] - 6.0).abs() < 1e-9);
    }

    #[test]
    fn page_au_format_poe_ninja() {
        let c = cours(&[digest()], "Runes of Aldur");
        let p = page(&c, Some("Currency"));
        assert_eq!(crate::forge::ninja::facteur_exalted(&p), Ok(1.0));
        let ids: Vec<&str> = p["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["id"].as_str().unwrap())
            .collect();
        for id in ["exalted", "divine", "chaos", "aug"] {
            assert!(ids.contains(&id), "{id} absent : {ids:?}");
        }
        assert!(!ids.iter().any(|i| i.starts_with("omen")));
        let tous = page(&c, None);
        assert!(tous["items"].as_array().unwrap().len() > ids.len());
        let d = crate::cote::exalts_par_divine(&p).unwrap();
        assert!((d - 16307.0 / 33.0).abs() < 1e-6);
    }

    #[test]
    fn table_des_objets_lisible() {
        let t = objets();
        assert!(t.len() > 500);
        assert_eq!(t[EXALTED].id, "exalted");
        assert_eq!(t[DIVINE].nom, "Divine Orb");
        assert_eq!(t[CHAOS].categorie, "Currency");
    }

    /// Cas réel du 05/12/2026 (Forbidden Rites, 3 h d'échange officiel contre poe.ninja) :
    /// l'Artificer et la Greater Regal étaient gonflés par quelques échanges en Divine.
    #[test]
    fn garde_poe_ninja_quand_l_ecart_depasse_deux() {
        const ARTIFICER: &str = "Metadata/Items/Currency/CurrencyAddEquipmentSocket";
        const GREATER_REGAL: &str = "Metadata/Items/Currency/CurrencyUpgradeMagicToRare2";
        let mut c: BTreeMap<String, f64> = [
            (EXALTED, 1.0),
            (DIVINE, 402.0),
            (CHAOS, 32.31),
            (ARTIFICER, 27.42),
            (GREATER_REGAL, 47.06),
            ("Metadata/Items/Inconnu", 5.0),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
        let ninja = json!({
            "core": { "primary": "divine", "rates": { "exalted": 441.1 } },
            "lines": [
                { "id": "divine", "primaryValue": 1.0 },
                { "id": "exalted", "primaryValue": 1.0 / 441.1 },
                { "id": "chaos", "primaryValue": 0.0818 },
                { "id": "artificers", "primaryValue": 0.004_13 },
                { "id": "greater-regal-orb", "primaryValue": 1.61 / 441.1 },
            ],
        });
        let corriges = corriger_ecarts(&mut c, &[ninja]);
        assert_eq!(corriges, vec![ARTIFICER, GREATER_REGAL]);
        assert!((c[ARTIFICER] - 0.004_13 * 441.1).abs() < 1e-9);
        assert!((c[GREATER_REGAL] - 1.61).abs() < 1e-9);
        // écarts sous ×2 : les cours officiels restent
        assert_eq!(c[DIVINE], 402.0);
        assert_eq!(c[CHAOS], 32.31);
        assert_eq!(c[EXALTED], 1.0);
        assert_eq!(c["Metadata/Items/Inconnu"], 5.0);
    }

    #[test]
    fn sans_poe_ninja_rien_ne_change() {
        let mut c: BTreeMap<String, f64> = [(EXALTED.to_string(), 1.0), (CHAOS.to_string(), 99.0)]
            .into_iter()
            .collect();
        let avant = c.clone();
        assert!(corriger_ecarts(&mut c, &[]).is_empty());
        assert!(corriger_ecarts(&mut c, &[json!({ "lines": [] })]).is_empty());
        assert_eq!(c, avant);
    }
}
