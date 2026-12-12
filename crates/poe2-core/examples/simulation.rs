//! Banc de simulation : lit des builds PoB (XML) et écrit, une ligne JSON par
//! build, les sorties du moteur d'Augur. Usage :
//! `cargo run --release -p poe2-core --example simulation -- build1.xml build2.xml…`
use std::io::Write;

use poe2_core::{comparaison, pob};

fn main() {
    let mut out = std::io::stdout().lock();
    // AUGUR_TRACE=1 : écrit aussi la trace du DPS sur la sortie d'erreur.
    let trace = std::env::var_os("AUGUR_TRACE").is_some();
    for chemin in std::env::args().skip(1) {
        let ligne = match std::fs::read_to_string(&chemin)
            .map_err(|e| e.to_string())
            .and_then(|xml| pob::lire_xml(&xml).map_err(|e| e.to_string()))
            .and_then(|b| comparaison::simuler(&b).map_err(|e| e.to_string()))
        {
            Ok((competence, r, rapport)) => {
                if trace {
                    if let Some(t) = r.trace("dps") {
                        eprintln!("{t}");
                    }
                }
                let valeurs: serde_json::Map<String, serde_json::Value> = r
                    .valeurs
                    .iter()
                    .map(|(k, t)| (k.clone(), serde_json::json!(t.valeur)))
                    .collect();
                serde_json::json!({
                    "fichier": chemin,
                    "competence": competence,
                    "valeurs": valeurs,
                    "formule_generique": rapport.formule_generique,
                    "double_arme": rapport.double_arme,
                    "dot_suppose": rapport.dot_suppose,
                    "minion_relatif": rapport.minion_relatif,
                    "cadence_supposee": rapport.cadence_supposee,
                    "supports_non_modelises": rapport.supports_non_modelises,
                    "mods_non_traduits": rapport.mods_non_traduits,
                    "passifs_non_traduits": rapport.passifs_non_traduits,
                    "ailments": rapport.ailments,
                })
            }
            Err(e) => serde_json::json!({ "fichier": chemin, "erreur": e }),
        };
        writeln!(out, "{ligne}").unwrap();
    }
}
