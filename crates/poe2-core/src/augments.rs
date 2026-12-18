//! Runes, Soul Cores, Idols et autres objets à sertir de PoE 2 (`data/augments.json`, généré par
//! `tools/gamedata/augments_data.py` depuis RePoE). Sert à l'éditeur de la cote : le joueur ajoute
//! une rune à l'objet avant de le coter, comme Exiled Exchange 2.

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize)]
struct Effet {
    classes: Vec<String>,
    lignes: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct Donnee {
    nom: String,
    genre: String,
    niveau: u32,
    effets: Vec<Effet>,
}

/// Un objet à sertir et ce qu'il ajoute à une classe d'objet donnée.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Augment {
    pub nom: String,
    /// « Rune », « Soul Core », « Idol »…
    pub genre: String,
    pub niveau: u32,
    pub lignes: Vec<String>,
}

fn donnees() -> &'static [Donnee] {
    static D: OnceLock<Vec<Donnee>> = OnceLock::new();
    D.get_or_init(|| {
        serde_json::from_str(include_str!("../data/augments.json")).unwrap_or_default()
    })
}

/// Objets à sertir dans une classe d'objet (« Body Armours », « Bows »…), triés par genre et niveau.
pub fn pour_classe(classe: &str) -> Vec<Augment> {
    donnees()
        .iter()
        .filter_map(|d| {
            // La catégorie la plus précise gagne (« Body Armour » avant « Armour ») : celle qui
            // vise le moins de classes.
            let effet = d
                .effets
                .iter()
                .filter(|e| e.classes.iter().any(|c| c == classe))
                .min_by_key(|e| e.classes.len())?;
            Some(Augment {
                nom: d.nom.clone(),
                genre: d.genre.clone(),
                niveau: d.niveau,
                lignes: effet.lignes.clone(),
            })
        })
        .collect()
}

/// Lignes ajoutées par un objet à sertir dans une classe d'objet.
pub fn lignes(nom: &str, classe: &str) -> Option<Vec<String>> {
    pour_classe(classe)
        .into_iter()
        .find(|a| a.nom == nom)
        .map(|a| a.lignes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runes_par_classe() {
        let armure = pour_classe("Body Armours");
        assert!(armure.len() > 20, "{} objets", armure.len());
        let desert = armure.iter().find(|a| a.nom == "Desert Rune").unwrap();
        assert_eq!(desert.genre, "Rune");
        assert!(
            desert.lignes[0].contains("Fire Resistance"),
            "{:?}",
            desert.lignes
        );
        let arc = lignes("Desert Rune", "Bows").unwrap();
        assert!(arc[0].contains("Fire Damage"), "{arc:?}");
        assert!(pour_classe("Rings").iter().all(|a| a.genre != "Rune"));
        assert!(lignes("Rune inconnue", "Bows").is_none());
    }
}
