//! Éditeur de la cote (Ctrl+D), comme celui d'Exiled Exchange 2 : avant de coter un objet, le
//! joueur peut y ajouter des runes (ou Soul Cores, Idols…) et changer sa qualité. Le texte copié
//! est réécrit puis relu par le parseur : la cote cherche l'objet tel qu'il serait.
//!
//! - Runes : leurs lignes sont ajoutées comme des mods de rune ; les résistances, attributs, vie
//!   et mana comptent dans les totaux cherchés (voir `cote::lignes_cote`).
//! - Qualité d'une armure ou d'une arme : la ligne « Quality » est changée et les défenses
//!   affichées suivent (base × (100 + qualité) %, à peu près : les ajouts plats n'en profitent pas).
//! - Catalyseur d'un bijou (« Quality (Lightning Modifiers) », copie Ctrl+Alt+C) : la qualité et
//!   les marques « — N% Increased » des mods touchés changent ensemble ; le parseur réapplique
//!   l'augmentation aux valeurs.

use serde::{Deserialize, Serialize};

use crate::augments;
use crate::parser::{self, Objet};

/// Runes ajoutées au plus (le plus grand nombre d'emplacements d'un objet).
pub const AUGMENTS_MAX: usize = 6;
/// Qualité maximale proposée.
pub const QUALITE_MAX: u32 = 20;

const SEPARATEUR: &str = "--------";

/// Changements choisis dans l'overlay.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Edition {
    /// Noms des objets à sertir ajoutés (« Desert Rune »…).
    pub augments: Vec<String>,
    /// Qualité voulue (qualité normale, ou celle du catalyseur d'un bijou).
    pub qualite: Option<u32>,
}

impl Edition {
    pub fn vide(&self) -> bool {
        self.augments.is_empty() && self.qualite.is_none()
    }
}

/// Ce que l'éditeur peut changer sur cet objet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Editable {
    /// Objets à sertir de sa classe.
    pub augments: Vec<augments::Augment>,
    /// Qualité actuelle (0 sans ligne « Quality »).
    pub qualite: u32,
    /// Vrai : qualité de catalyseur (bijou), sinon qualité normale.
    pub catalyseur: bool,
    /// La qualité peut-elle être changée ici ? (bijou copié sans Ctrl+Alt+C : non)
    pub qualite_modifiable: bool,
}

fn ligne_qualite(l: &str) -> bool {
    let l = l.trim_start();
    l.starts_with("Quality:") || l.starts_with("Quality (")
}

fn catalyseur(texte: &str) -> bool {
    texte
        .lines()
        .any(|l| l.trim_start().starts_with("Quality ("))
}

/// Ce que l'éditeur propose pour un objet copié.
pub fn editable(objet: &Objet, texte: &str) -> Editable {
    let classe = objet.classe.as_deref().unwrap_or_default();
    let cat = catalyseur(texte);
    let armure_ou_arme = !defenses_ou_degats(objet).is_empty();
    Editable {
        augments: augments::pour_classe(classe),
        qualite: objet.qualite.unwrap_or(0).max(0) as u32,
        catalyseur: cat,
        qualite_modifiable: if cat {
            texte.contains("% Increased }")
        } else {
            armure_ou_arme
        },
    }
}

/// Propriétés que la qualité normale augmente (défenses d'une armure, dégâts d'une arme).
fn defenses_ou_degats(objet: &Objet) -> Vec<usize> {
    objet
        .proprietes
        .iter()
        .enumerate()
        .filter(|(_, p)| {
            matches!(
                p.nom.trim(),
                "Armour" | "Evasion Rating" | "Evasion" | "Energy Shield" | "Physical Damage"
            )
        })
        .map(|(i, _)| i)
        .collect()
}

/// Remplace la valeur d'une ligne de qualité : « Quality: +12% (augmented) » → « +20% ».
fn reecrire_qualite(l: &str, q: u32) -> String {
    let (nom, _) = l.split_once(':').unwrap_or((l, ""));
    format!("{nom}: +{q}% (augmented)")
}

/// Remplace « — 20% Increased » par « — N% Increased » dans un en-tête de mod avancé.
fn reecrire_augmentation(l: &str, q: u32) -> String {
    let Some(fin) = l.rfind("% Increased") else {
        return l.to_string();
    };
    let debut = l[..fin]
        .rfind(|c: char| !c.is_ascii_digit())
        .map(|i| i + 1)
        .unwrap_or(0);
    format!("{}{q}{}", &l[..debut], &l[fin..])
}

/// Texte copié réécrit avec l'édition. Runes inconnues pour la classe : ignorées.
pub fn texte_edite(texte: &str, classe: &str, edition: &Edition) -> String {
    let mut lignes: Vec<String> = texte.lines().map(str::to_string).collect();
    if let Some(q) = edition.qualite.map(|q| q.min(QUALITE_MAX)) {
        let cat = catalyseur(texte);
        let mut vue = false;
        for l in &mut lignes {
            if ligne_qualite(l) {
                *l = reecrire_qualite(l, q);
                vue = true;
            } else if cat && l.trim_start().starts_with('{') && l.contains("% Increased") {
                *l = reecrire_augmentation(l, q);
            }
        }
        if !vue && !cat && q > 0 {
            // Pas de ligne « Quality » (objet à 0 %) : un bloc de propriétés après l'en-tête.
            if let Some(i) = lignes.iter().position(|l| l.trim() == SEPARATEUR) {
                lignes.insert(i + 1, format!("Quality: +{q}% (augmented)"));
                lignes.insert(i + 2, SEPARATEUR.to_string());
            }
        }
    }
    let ajouts: Vec<String> = edition
        .augments
        .iter()
        .take(AUGMENTS_MAX)
        .filter_map(|nom| augments::lignes(nom, classe))
        .flatten()
        .map(|l| format!("{l} (rune)"))
        .collect();
    let mut sortie = lignes.join("\n");
    if !ajouts.is_empty() {
        sortie = format!(
            "{}\n{SEPARATEUR}\n{}\n",
            sortie.trim_end(),
            ajouts.join("\n")
        );
    }
    sortie
}

/// Objet tel qu'il serait avec l'édition (relu par le parseur, défenses ajustées à la qualité).
pub fn objet_edite(texte: &str, edition: &Edition) -> Result<Objet, parser::ErreurParse> {
    let avant = parser::parser(texte)?;
    if edition.vide() {
        return Ok(avant);
    }
    let classe = avant.classe.clone().unwrap_or_default();
    let mut apres = parser::parser(&texte_edite(texte, &classe, edition))?;
    if let Some(q) = edition.qualite.map(|q| q.min(QUALITE_MAX))
        && !catalyseur(texte)
    {
        let ancienne = f64::from(avant.qualite.unwrap_or(0).max(0));
        let ratio = (100.0 + f64::from(q)) / (100.0 + ancienne);
        for i in defenses_ou_degats(&apres) {
            let p = &mut apres.proprietes[i];
            p.valeur = mettre_a_l_echelle(&p.valeur, ratio);
        }
    }
    Ok(apres)
}

/// « 458 » ou « 113-377 » multiplié par `ratio`, arrondi à l'entier.
fn mettre_a_l_echelle(valeur: &str, ratio: f64) -> String {
    valeur
        .split('-')
        .map(|v| match v.trim().parse::<f64>() {
            Ok(n) => format!("{}", (n * ratio).round()),
            Err(_) => v.to_string(),
        })
        .collect::<Vec<_>>()
        .join("-")
}

#[cfg(test)]
mod tests {
    use super::*;

    const CUIRASSE: &str = "Item Class: Body Armours\nRarity: Rare\nGrim Shell\nMaraketh Cuirass\n--------\nQuality: +10% (augmented)\nArmour: 440 (augmented)\n--------\nRequires: Level 60\n--------\nSockets: S S \n--------\nItem Level: 80\n--------\n+30% to Fire Resistance\n+80 to maximum Life\n";
    const ANNEAU: &str = "Item Class: Rings\nRarity: Rare\nStorm Loop\nSapphire Ring\n--------\nQuality (Lightning Modifiers): +20% (augmented)\n--------\nItem Level: 80\n--------\n{ Suffix Modifier \"of the Squall\" (Tier: 5) — Elemental, Lightning, Resistance  — 20% Increased }\n+10(8-12)% to Lightning Resistance\n{ Suffix Modifier \"of the Lynx\" (Tier: 6) — Attribute }\n+12(9-12) to Dexterity\n";

    #[test]
    fn ajoute_une_rune() {
        let e = Edition {
            augments: vec!["Desert Rune".into()],
            qualite: None,
        };
        let o = objet_edite(CUIRASSE, &e).unwrap();
        let rune = o
            .mods
            .iter()
            .find(|m| m.genre == crate::parser::GenreMod::Rune)
            .expect("mod de rune");
        assert!(rune.texte.contains("Fire Resistance"), "{}", rune.texte);
        // Rune inconnue : rien n'est ajouté.
        let e = Edition {
            augments: vec!["Rune inconnue".into()],
            qualite: None,
        };
        assert_eq!(objet_edite(CUIRASSE, &e).unwrap().mods.len(), 2);
    }

    #[test]
    fn qualite_normale_et_defenses() {
        let e = Edition {
            augments: vec![],
            qualite: Some(20),
        };
        let o = objet_edite(CUIRASSE, &e).unwrap();
        assert_eq!(o.qualite, Some(20));
        let armure = o.proprietes.iter().find(|p| p.nom == "Armour").unwrap();
        assert_eq!(armure.valeur, "480");
        // Bornée à 20 %.
        let e = Edition {
            augments: vec![],
            qualite: Some(99),
        };
        assert_eq!(objet_edite(CUIRASSE, &e).unwrap().qualite, Some(20));
        let ed = editable(&parser::parser(CUIRASSE).unwrap(), CUIRASSE);
        assert!(ed.qualite_modifiable && !ed.catalyseur);
        assert_eq!(ed.qualite, 10);
    }

    #[test]
    fn qualite_ajoutee_a_un_objet_sans_qualite() {
        let texte = CUIRASSE.replace("Quality: +10% (augmented)\n", "");
        let e = Edition {
            augments: vec![],
            qualite: Some(20),
        };
        let o = objet_edite(&texte, &e).unwrap();
        assert_eq!(o.qualite, Some(20));
        let armure = o.proprietes.iter().find(|p| p.nom == "Armour").unwrap();
        assert_eq!(armure.valeur, "528");
        assert_eq!(o.mods.len(), 2);
    }

    #[test]
    fn catalyseur_d_un_bijou() {
        let ed = editable(&parser::parser(ANNEAU).unwrap(), ANNEAU);
        assert!(ed.catalyseur && ed.qualite_modifiable);
        let e = Edition {
            augments: vec![],
            qualite: Some(0),
        };
        let o = objet_edite(ANNEAU, &e).unwrap();
        let res = o
            .mods
            .iter()
            .find(|m| m.texte.contains("Lightning"))
            .unwrap();
        assert_eq!(res.valeurs, vec![10.0]);
        let e = Edition {
            augments: vec![],
            qualite: Some(20),
        };
        let o = objet_edite(ANNEAU, &e).unwrap();
        let res = o
            .mods
            .iter()
            .find(|m| m.texte.contains("Lightning"))
            .unwrap();
        assert_eq!(res.valeurs, vec![12.0]);
        // La dextérité, non touchée par le catalyseur, ne bouge pas.
        let dex = o
            .mods
            .iter()
            .find(|m| m.texte.contains("Dexterity"))
            .unwrap();
        assert_eq!(dex.valeurs, vec![12.0]);
        // Bijou copié sans Ctrl+Alt+C : la qualité de catalyseur n'est pas modifiable.
        let simple = "Item Class: Rings\nRarity: Rare\nStorm Loop\nSapphire Ring\n--------\nQuality (Lightning Modifiers): +20% (augmented)\n--------\nItem Level: 80\n--------\n+12% to Lightning Resistance\n";
        assert!(!editable(&parser::parser(simple).unwrap(), simple).qualite_modifiable);
    }
}
