//! Uniques possibles d'un type de base (`data/uniques-par-base.json`, généré par
//! `tools/gamedata/uniques_data.py` depuis les données d'Exiled Exchange 2). Sert à l'overlay sur
//! un unique non identifié : le joueur choisit l'unique à coter.

use std::collections::BTreeMap;
use std::sync::OnceLock;

fn table() -> &'static BTreeMap<String, Vec<String>> {
    static T: OnceLock<BTreeMap<String, Vec<String>>> = OnceLock::new();
    T.get_or_init(|| {
        serde_json::from_str(include_str!("../data/uniques-par-base.json")).unwrap_or_default()
    })
}

/// Uniques qui peuvent avoir ce type de base, triés par nom (vide si aucun connu).
pub fn possibles(base: &str) -> Vec<String> {
    table().get(base.trim()).cloned().unwrap_or_default()
}

/// Texte copié d'un unique non identifié réécrit comme si c'était `nom` : le nom est ajouté
/// au-dessus de la base et la ligne « Unidentified » retirée. `None` si le texte n'a pas la
/// forme attendue.
pub fn identifier(texte: &str, nom: &str) -> Option<String> {
    let lignes: Vec<&str> = texte.lines().collect();
    let rarete = lignes.iter().position(|l| l.trim() == "Rarity: Unique")?;
    let mut sortie: Vec<String> = Vec::with_capacity(lignes.len() + 1);
    for (i, l) in lignes.iter().enumerate() {
        if l.trim() == "Unidentified" {
            continue;
        }
        sortie.push((*l).to_string());
        if i == rarete {
            sortie.push(nom.to_string());
        }
    }
    Some(sortie.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uniques_d_une_base() {
        assert!(possibles("Grand Cuisses").contains(&"Ab Aeterno".to_string()));
        assert!(possibles("Base inconnue").is_empty());
    }

    #[test]
    fn identifie_un_unique() {
        let texte = "Item Class: Boots\nRarity: Unique\nGrand Cuisses\n--------\nItem Level: 80\n--------\nUnidentified\n";
        let t = identifier(texte, "Ab Aeterno").unwrap();
        let o = crate::parser::parser(&t).unwrap();
        assert_eq!(o.nom.as_deref(), Some("Ab Aeterno"));
        assert_eq!(o.base, "Grand Cuisses");
        assert!(!o.non_identifie);
        assert!(identifier("Rarity: Rare\nX\n", "Y").is_none());
    }
}
