//! Cours des devises pour la calculatrice de l'overlay (demande de Max du 19/12/2026).
//!
//! Le joueur insère dans son calcul le cours d'une devise (« 1 Divine = 512 Exalted »). Les
//! cours viennent d'une page « échange » au format poe.ninja, de PoE 1 ou de PoE 2 (la page
//! des devises PoE 2 est celle de l'échange officiel de GGG, poe.ninja en secours) : chaque
//! objet y a sa valeur dans la monnaie de référence de la page (`core.primary`), ramenée ici
//! dans l'unité choisie.
//!
//! Aucune entrée-sortie : l'appli télécharge la page et la passe ici.

use std::collections::HashMap;

use serde_json::Value;

/// Cours d'une devise, dans l'unité demandée.
#[derive(Debug, Clone, PartialEq)]
pub struct CoursDevise {
    /// Identifiant poe.ninja (« divine », « chaos », « alch »…).
    pub id: String,
    pub nom: String,
    pub valeur: f64,
}

fn positif(v: Option<f64>) -> Option<f64> {
    v.filter(|v| v.is_finite() && *v > 0.0)
}

/// Valeur de `unite` dans la monnaie de référence de la page.
fn valeur_unite(page: &Value, unite: &str) -> Option<f64> {
    if page["core"]["primary"].as_str() == Some(unite) {
        return Some(1.0);
    }
    let ligne = page["lines"]
        .as_array()
        .and_then(|l| l.iter().find(|l| l["id"].as_str() == Some(unite)))
        .and_then(|l| positif(l["primaryValue"].as_f64()));
    // `core.rates.<unite>` : unités pour une unité de référence.
    ligne.or_else(|| positif(page["core"]["rates"][unite].as_f64()).map(|r| 1.0 / r))
}

/// Noms des objets de la page : `items` à la racine (PoE 2) ou dans `core` (PoE 1).
fn noms(page: &Value) -> HashMap<&str, &str> {
    [&page["items"], &page["core"]["items"]]
        .into_iter()
        .filter_map(Value::as_array)
        .flatten()
        .filter_map(|i| Some((i["id"].as_str()?, i["name"].as_str()?)))
        .collect()
}

/// Cours de chaque objet de la page en `unite`, du plus cher au moins cher. Vide si la page ne
/// permet pas de convertir dans cette unité.
pub fn cours_en(page: &Value, unite: &str) -> Vec<CoursDevise> {
    let Some(base) = valeur_unite(page, unite) else {
        return Vec::new();
    };
    let noms = noms(page);
    let mut vus = std::collections::HashSet::new();
    let mut cours: Vec<CoursDevise> = page["lines"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|l| {
            let id = l["id"].as_str()?;
            let v = positif(l["primaryValue"].as_f64())?;
            let nom = noms.get(id)?;
            vus.insert(id).then(|| CoursDevise {
                id: id.to_string(),
                nom: (*nom).to_string(),
                valeur: v / base,
            })
        })
        .collect();
    // L'unité elle-même vaut 1, même si la page ne la cote pas (référence de la page).
    if !cours.iter().any(|c| c.id == unite)
        && let Some(nom) = noms.get(unite)
    {
        cours.push(CoursDevise {
            id: unite.to_string(),
            nom: (*nom).to_string(),
            valeur: 1.0,
        });
    }
    cours.sort_by(|a, b| {
        b.valeur
            .total_cmp(&a.valeur)
            .then_with(|| a.nom.cmp(&b.nom))
    });
    cours
}

#[cfg(test)]
mod tests {
    use super::*;

    fn donnees(chemin: &str) -> Value {
        let chemin = format!("{}/tests/donnees/{chemin}", env!("CARGO_MANIFEST_DIR"));
        serde_json::from_str(&std::fs::read_to_string(chemin).unwrap()).unwrap()
    }

    fn valeur(c: &[CoursDevise], id: &str) -> f64 {
        c.iter().find(|c| c.id == id).unwrap().valeur
    }

    #[test]
    fn poe2_en_exalted() {
        // Page en Divine : 1 Exalted = 0,001999 Divine, donc 1 Divine ≈ 500 Exalted.
        let c = cours_en(&donnees("cote/ninja-currency.json"), "exalted");
        assert!((valeur(&c, "exalted") - 1.0).abs() < 1e-9);
        assert!(
            (valeur(&c, "divine") - 1.0 / 0.001999).abs() < 1e-6,
            "{c:?}"
        );
        assert!((valeur(&c, "alch") - 0.00794 / 0.001999).abs() < 1e-6);
        // Du plus cher au moins cher.
        assert_eq!(c[0].id, "divine");
        assert!(c.windows(2).all(|w| w[0].valeur >= w[1].valeur));
        assert!(c.iter().all(|c| !c.nom.is_empty()));
    }

    #[test]
    fn poe2_en_divine() {
        let c = cours_en(&donnees("cote/ninja-currency.json"), "divine");
        assert!((valeur(&c, "divine") - 1.0).abs() < 1e-9);
        assert!((valeur(&c, "exalted") - 0.001999).abs() < 1e-9);
    }

    #[test]
    fn poe1_en_chaos() {
        let c = cours_en(&donnees("poe1/ninja-currency.json"), "chaos");
        assert!((valeur(&c, "chaos") - 1.0).abs() < 1e-9);
        assert!((valeur(&c, "divine") - 78.29).abs() < 1e-9);
        assert_eq!(c[0].id, "divine");
        assert_eq!(c.len(), 3);
    }

    #[test]
    fn unite_inconnue() {
        assert!(cours_en(&donnees("poe1/ninja-currency.json"), "mirror").is_empty());
        assert!(cours_en(&Value::Null, "chaos").is_empty());
    }
}
