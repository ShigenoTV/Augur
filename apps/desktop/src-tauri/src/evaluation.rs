//! `evaluate_item` : gain de DPS de l'objet copié pour le personnage importé
//! (calcul de `poe2_core::comparaison`), converti vers le contrat `ItemDelta`.
//!
//! Défense : EHP (moyenne des plus gros coups encaissables) et résistances,
//! étalonnés sur les stats exportées par Path of Building quand elles y sont
//! (`poe2_core::comparaison::defense`).

use std::time::Instant;

use poe2_core::calc::stats::TypeDegats;
use poe2_core::comparaison::{self, Comparaison, ErreurComparaison, defense};

use crate::contracts::{
    AppError, Confidence, Element, ErrorCode, ItemDelta, MechanicNote, ParsedItem, ResistanceDelta,
    StatDelta, SupportLevel, app_error,
};

/// Identifiant de contrat d'un emplacement PoB (libellés dans `@augur/ui`).
pub fn slot_id(emplacement: &str) -> String {
    match emplacement {
        "Weapon 1" => "weapon1",
        "Weapon 2" => "offhand1",
        "Helmet" => "helmet",
        "Body Armour" => "bodyArmour",
        "Gloves" => "gloves",
        "Boots" => "boots",
        "Belt" => "belt",
        "Amulet" => "amulet",
        "Ring 1" => "ring1",
        "Ring 2" => "ring2",
        autre => autre,
    }
    .to_string()
}

fn note(mechanic: &str) -> MechanicNote {
    note_avec(mechanic, Vec::new())
}

fn note_avec(mechanic: &str, details: Vec<String>) -> MechanicNote {
    MechanicNote {
        mechanic: mechanic.to_string(),
        confidence: Confidence::Assumed,
        details,
    }
}

fn zero() -> StatDelta {
    StatDelta {
        before: 0.0,
        after: 0.0,
    }
}

fn unsupported(slot: &str, ms: u32) -> ItemDelta {
    ItemDelta {
        slot: slot.to_string(),
        equipped_name: None,
        weapon_set: None,
        support: SupportLevel::Unsupported,
        skill: None,
        dps: zero(),
        ehp: zero(),
        resistances: Vec::new(),
        spirit: None,
        mechanics: Vec::new(),
        compute_ms: ms,
    }
}

fn element(t: TypeDegats) -> Option<Element> {
    Some(match t {
        TypeDegats::Feu => Element::Fire,
        TypeDegats::Froid => Element::Cold,
        TypeDegats::Foudre => Element::Lightning,
        TypeDegats::Chaos => Element::Chaos,
        TypeDegats::Physique => return None,
    })
}

/// Nombre entier à la française (« 4 210 »).
fn entier(v: f64) -> String {
    let n = v.round() as i64;
    let s = n.abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push('\u{202f}');
        }
        out.push(c);
    }
    if n < 0 { format!("−{out}") } else { out }
}

/// Résistances (plafonnées, arrondies comme en jeu) et note sur l'EHP.
fn defense_delta(d: &defense::DefenseComparee) -> (StatDelta, Vec<ResistanceDelta>, MechanicNote) {
    let resistances = d
        .avant
        .resistances
        .iter()
        .zip(&d.apres.resistances)
        .filter_map(|(av, ap)| {
            Some(ResistanceDelta {
                element: element(av.type_degats)?,
                before: av.valeur().floor(),
                after: ap.valeur().floor(),
                cap: ap.maximale.floor(),
            })
        })
        .collect();
    let ligne = |nom: &str, a: f64, b: f64| format!("{nom} : {} → {}", entier(a), entier(b));
    let mut details = vec![
        "EHP : moyenne des plus gros coups encaissables (physique avec l'armure, feu, froid, foudre et chaos avec tes résistances), sans esquive ni blocage".to_string(),
        ligne("Vie", d.avant.vie, d.apres.vie),
        ligne(
            "Bouclier d'énergie",
            d.avant.bouclier_energie,
            d.apres.bouclier_energie,
        ),
        ligne("Armure", d.avant.armure, d.apres.armure),
        ligne("Évasion", d.avant.evasion, d.apres.evasion),
    ];
    details.push(if d.etalonnee {
        "Valeurs actuelles reprises de ton export Path of Building ; l'écart de l'objet est calculé par Augur".to_string()
    } else {
        "Ton code Path of Building n'a pas de stats exportées : résistances comptées avec la pénalité de fin de campagne (−60 %) mais sans les bonus de quêtes. Réexporte ton build depuis Path of Building pour des valeurs exactes".to_string()
    });
    (
        StatDelta {
            before: d.avant.ehp(),
            after: d.apres.ehp(),
        },
        resistances,
        note_avec("defense", details),
    )
}

/// Convertit une comparaison du moteur. Les formules générales (dégâts,
/// critique, cadence, recharges) sont confrontées à Path of Building PoE 2 par le
/// banc de simulation (`tools/simulation`) : seules les limites propres au
/// calcul de cet objet sont signalées.
pub fn to_delta(c: &Comparaison, ms: u32) -> ItemDelta {
    let r = &c.rapport;
    let mut mechanics = Vec::new();
    if r.formule_generique {
        mechanics.push(note_avec(
            "formule-generique",
            vec![format!(
                "{} : dégâts de base (ou de l'arme), vitesse et critique du jeu ; ses effets propres (projectiles, zones, chaînes, conditions) ne sont pas comptés",
                c.competence
            )],
        ));
    }
    if let Some(t) = r.cadence_supposee {
        mechanics.push(note_avec(
            "cadence-declenchement",
            vec![format!(
                "{} est déclenché : cadence supposée d'un déclenchement toutes les {} s (temps de recharge du jeu, sinon 1 par seconde). Le DPS affiché en dépend, mais l'écart en % entre les deux objets reste juste",
                c.competence,
                format!("{t}").replace('.', ",")
            )],
        ));
    }
    if r.minion_relatif {
        mechanics.push(note_avec(
            "minion-relatif",
            vec![format!(
                "{} : DPS d'un minion allié de son niveau (2 par niveau de gemme), sans les dégâts propres à chaque minion. Seuls les mods de minions comptent (dégâts, vitesse, critique, niveaux) ; l'écart en % entre les deux objets reste juste",
                c.competence
            )],
        ));
    }
    if r.dot_suppose {
        mechanics.push(note_avec(
            "degats-dans-le-temps",
            vec![format!(
                "{} : dégâts dans le temps comptés pour un seul effet actif à la fois",
                c.competence
            )],
        ));
    }
    if !r.ailments.is_empty() {
        let noms: Vec<&str> = r.ailments.iter().map(String::as_str).collect();
        mechanics.push(note_avec(
            "ailments",
            vec![format!(
                "{} compté{} dans le DPS : cible immobile de ton niveau (85 au plus), un seul ignite et un seul saignement actifs à la fois, poison selon tes mods ; moyenne de Path of Building",
                noms.join(", "),
                if noms.len() > 1 { "s" } else { "" }
            )],
        ));
    }
    if r.double_arme {
        mechanics.push(note_avec(
            "double-arme",
            vec![
                "Deux armes de critique de base différent : la chance de critique est la moyenne des deux mains"
                    .to_string(),
            ],
        ));
    }
    if !r.mods_candidat_non_traduits.is_empty() {
        mechanics.push(note_avec(
            "mods-objet-non-traduits",
            r.mods_candidat_non_traduits.clone(),
        ));
    }
    if !r.mods_non_traduits.is_empty() {
        mechanics.push(note_avec(
            "mods-equipement-non-traduits",
            r.mods_non_traduits.clone(),
        ));
    }
    if r.passifs_non_traduits > 0 || r.passifs_inconnus > 0 {
        let mut details: Vec<String> = r
            .lignes_passifs_non_traduites
            .iter()
            .map(|(l, n)| {
                if *n > 1 {
                    format!("{l} (×{n})")
                } else {
                    l.clone()
                }
            })
            .collect();
        if r.passifs_inconnus > 0 {
            details.push(format!(
                "{} passifs absents de l'arbre d'Augur",
                r.passifs_inconnus
            ));
        }
        mechanics.push(note_avec("passifs-non-traduits", details));
    }
    if !r.supports_non_modelises.is_empty() {
        mechanics.push(note_avec(
            "supports-non-modelises",
            r.supports_non_modelises.iter().cloned().collect(),
        ));
    }
    if r.arbre_autre_version {
        mechanics.push(note("arbre-autre-version"));
    }
    let (ehp, resistances, note_defense) = defense_delta(&c.defense);
    mechanics.push(note_defense);
    let weapon_set = matches!(c.emplacement.as_str(), "Weapon 1" | "Weapon 2").then_some(1);
    ItemDelta {
        slot: slot_id(&c.emplacement),
        equipped_name: c.remplace.clone(),
        weapon_set,
        support: SupportLevel::Approximate,
        skill: Some(c.competence.clone()),
        dps: StatDelta {
            before: c.dps_avant,
            after: c.dps_apres,
        },
        ehp,
        resistances,
        spirit: None,
        mechanics,
        compute_ms: ms,
    }
}

/// Défenses calculées d'une pièce d'armure, lues dans les propriétés du
/// texte copié (« Energy Shield: 245 (augmented) »).
fn defenses_locales(item: &ParsedItem) -> defense::DefensesLocales {
    match poe2_core::parser::parser(&item.raw_text) {
        Ok(o) => defense::DefensesLocales::depuis_proprietes(
            o.proprietes
                .iter()
                .map(|p| (p.nom.as_str(), p.valeur.as_str())),
        ),
        Err(_) => defense::DefensesLocales::default(),
    }
}

/// Évalue l'objet pour le build ; `None` : aucun personnage importé.
pub fn evaluate(
    build: Option<&poe2_core::pob::BuildPob>,
    item: &ParsedItem,
) -> Result<ItemDelta, AppError> {
    let Some(build) = build else {
        return Err(app_error(
            ErrorCode::NoCharacter,
            "Importe ton personnage (code Path of Building) dans la fenêtre Augur.",
        ));
    };
    let debut = Instant::now();
    let nom = item.name.as_deref().unwrap_or(&item.base_type);
    let lignes: Vec<String> = item.mods.iter().map(|m| m.text.clone()).collect();
    let resultat = comparaison::comparer_objet(
        build,
        &comparaison::ObjetCompare {
            classe: &item.item_class,
            nom,
            base: Some(&item.base_type),
            qualite: item.quality.map(f64::from),
            lignes: &lignes,
            defenses: defenses_locales(item),
        },
    );
    let ms = u32::try_from(debut.elapsed().as_millis()).unwrap_or(u32::MAX);
    match resultat {
        Ok(c) => {
            let mut d = to_delta(&c, ms);
            // Les armes comparées sont celles du jeu d'armes retenu à l'import.
            if d.weapon_set.is_some() {
                d.weapon_set = Some(build.jeu_armes);
            }
            Ok(d)
        }
        Err(
            ErreurComparaison::CompetenceNonSupportee(_)
            | ErreurComparaison::AucuneCompetence
            | ErreurComparaison::EmplacementNonSupporte(_),
        ) => Ok(unsupported(
            &comparaison::emplacements(&item.item_class)
                .and_then(|(e, _)| e.first())
                .map_or_else(String::new, |e| slot_id(e)),
            ms,
        )),
        Err(e @ ErreurComparaison::Calcul(_)) => {
            log::warn!("évaluation impossible : {e}");
            Err(app_error(
                ErrorCode::Internal,
                format!("Comparaison impossible ({e})."),
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contracts::{ItemMod, ModKind, Rarity};

    fn baguette() -> ParsedItem {
        ParsedItem {
            raw_text: String::new(),
            advanced: false,
            item_class: "Wands".into(),
            rarity: Rarity::Rare,
            name: Some("Storm Song".into()),
            base_type: "Withered Wand".into(),
            item_level: Some(80),
            quality: None,
            mods: vec![ItemMod {
                text: "100% increased Lightning Damage".into(),
                kind: ModKind::Explicit,
                affix: None,
                tier: None,
                stat_ids: Vec::new(),
                values: vec![100.0],
            }],
            corrupted: false,
            unidentified: false,
            data_patch: String::new(),
        }
    }

    fn build(gemme: &str) -> poe2_core::pob::BuildPob {
        poe2_core::pob::lire_xml(&format!(
            r#"<PathOfBuilding2><Build level="90" className="Sorceress" mainSocketGroup="1"/>
<Skills activeSkillSet="1"><SkillSet id="1"><Skill enabled="true">{gemme}</Skill></SkillSet></Skills>
<Items activeItemSet="1"><Item id="1">Rarity: RARE
Old
Withered Wand
Implicits: 0
20% increased Lightning Damage
</Item><ItemSet id="1"><Slot name="Weapon 1" itemId="1"/></ItemSet></Items></PathOfBuilding2>"#
        ))
        .unwrap()
    }

    #[test]
    fn sans_personnage() {
        let e = evaluate(None, &baguette()).unwrap_err();
        assert_eq!(e.code, ErrorCode::NoCharacter);
    }

    #[test]
    fn delta_de_dps() {
        let b = build(r#"<Gem nameSpec="Arc" skillId="ArcPlayer" level="20"/>"#);
        let d = evaluate(Some(&b), &baguette()).unwrap();
        assert_eq!(d.slot, "weapon1");
        assert_eq!(d.equipped_name.as_deref(), Some("Old"));
        assert_eq!(d.support, SupportLevel::Approximate);
        assert!((d.dps.after / d.dps.before - 2.0 / 1.2).abs() < 1e-9);
        // La baguette ne change aucune défense.
        assert!(d.ehp.before > 0.0);
        assert_eq!(d.ehp.before, d.ehp.after);
        assert_eq!(d.resistances.len(), 4);
    }

    #[test]
    fn detaille_ce_que_le_calcul_ignore() {
        let b = build(
            r#"<Gem nameSpec="Arc" skillId="ArcPlayer" level="20"/><Gem nameSpec="Mystery" skillId="SupportMysteryPlayer" level="1"/>"#,
        );
        let mut objet = baguette();
        objet.mods.push(ItemMod {
            text: "Triggered Spells deal 16% increased Spell Damage".into(),
            ..objet.mods[0].clone()
        });
        let d = evaluate(Some(&b), &objet).unwrap();
        let details = |m: &str| {
            d.mechanics
                .iter()
                .find(|n| n.mechanic == m)
                .map(|n| n.details.clone())
                .unwrap_or_default()
        };
        assert_eq!(
            details("mods-objet-non-traduits"),
            vec!["Triggered Spells deal 16% increased Spell Damage"]
        );
        assert_eq!(details("supports-non-modelises"), vec!["Mystery"]);
        assert!(
            !d.mechanics
                .iter()
                .any(|n| n.mechanic == "formules-supposees")
        );
    }

    #[test]
    fn sort_generique_approximatif() {
        // Ball Lightning : formule générique, pas concordante avec PoB (cadence de touche).
        let b =
            build(r#"<Gem nameSpec="Ball Lightning" skillId="BallLightningPlayer" level="20"/>"#);
        let d = evaluate(Some(&b), &baguette()).unwrap();
        assert_eq!(d.support, SupportLevel::Approximate);
        assert!(
            d.mechanics
                .iter()
                .any(|n| n.mechanic == "formule-generique")
        );
    }

    #[test]
    fn minions_et_degats_dans_le_temps_signales() {
        let a_note = |gemme: &str, note: &str| {
            let d = evaluate(Some(&build(gemme)), &baguette()).unwrap();
            d.mechanics.iter().any(|n| n.mechanic == note)
        };
        assert!(a_note(
            r#"<Gem nameSpec="Raise Zombie" skillId="RaiseZombiePlayer" level="20"/>"#,
            "minion-relatif"
        ));
        assert!(a_note(
            r#"<Gem nameSpec="Contagion" skillId="ContagionPlayer" level="20"/>"#,
            "degats-dans-le-temps"
        ));
    }

    #[test]
    fn ehp_et_resistances_d_une_armure() {
        let b = build(r#"<Gem nameSpec="Arc" skillId="ArcPlayer" level="20"/>"#);
        let robe = ParsedItem {
            raw_text: "Item Class: Body Armours\nRarity: Rare\nStorm Shell\nVile Robe\n--------\nEnergy Shield: 250 (augmented)\n--------\nItem Level: 80\n--------\n+100 to maximum Life\n+40% to Fire Resistance\n".into(),
            item_class: "Body Armours".into(),
            name: Some("Storm Shell".into()),
            base_type: "Vile Robe".into(),
            mods: ["+100 to maximum Life", "+40% to Fire Resistance"]
                .iter()
                .map(|t| ItemMod {
                    text: (*t).into(),
                    ..baguette().mods[0].clone()
                })
                .collect(),
            ..baguette()
        };
        let d = evaluate(Some(&b), &robe).unwrap();
        assert_eq!(d.slot, "bodyArmour");
        assert!(d.ehp.after > d.ehp.before);
        let feu = d
            .resistances
            .iter()
            .find(|r| r.element == Element::Fire)
            .unwrap();
        assert_eq!((feu.before, feu.after, feu.cap), (-60.0, -20.0, 75.0));
        let note = d
            .mechanics
            .iter()
            .find(|n| n.mechanic == "defense")
            .unwrap();
        assert!(
            note.details
                .iter()
                .any(|l| l == "Bouclier d'énergie : 0 → 250"),
            "{:?}",
            note.details
        );
    }

    #[test]
    fn archetype_non_couvert() {
        let b =
            build(r#"<Gem nameSpec="Lightning Arrow" skillId="LightningArrowPlayer" level="20"/>"#);
        let d = evaluate(Some(&b), &baguette()).unwrap();
        assert_eq!(d.support, SupportLevel::Unsupported);
        assert_eq!(d.slot, "weapon1");
    }
}
