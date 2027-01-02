//! Catalogue des actions de craft de Forge : monnaies (et leurs versions Greater / Perfect) et
//! Omens qui s'y combinent. Repris du jeu de données de poe2-craft-assistant (règles seulement,
//! sans les prix ni les poids).
//!
//! Le coût d'une action est en Exalted Orbs, lu dans une table de prix fournie par l'appelant
//! (`prix`, identifiant -> prix). Un prix manquant est une erreur : jamais de prix inventé.
//!
//! Les Essences dépendent de la classe d'objet : elles sont ajoutées par `atelier::planifier`, d'après
//! les données embarquées, avec les Omens of Crystallisation. Les os abyssaux (Désécration) dépendent
//! aussi de la classe : [`OS`] et [`type_os`], ajoutés de même avec leurs Omens. Les mods de liche n'ont
//! pas de poids mesuré (poids 1 pour tous, comme l'émulateur de Craft of Exile) : coût approximatif.

use super::donnees::{TAG_AMANAMU, TAG_KURGAL, TAG_ULAMAN};
use super::moteur::{Currency, CurrencyKind, Slot};
use super::solveur::{Action, ActionKind};
use std::collections::{BTreeMap, BTreeSet};

/// Une monnaie du catalogue.
#[derive(Clone, Copy, Debug)]
pub struct Monnaie {
    pub id: &'static str,
    pub nom: &'static str,
    pub genre: CurrencyKind,
    /// Niveau de mod minimum (Craft of Exile, émulateur 0.5.5.5) : Transmutation et Augmentation
    /// Greater 44 / Perfect 70 ; Regal, Exalted et Chaos Greater 35 / Perfect 50.
    pub niveau_min: u8,
}

/// Un Omen qui modifie une monnaie.
#[derive(Clone, Copy, Debug)]
pub struct Omen {
    pub id: &'static str,
    pub nom: &'static str,
    pub s_applique_a: CurrencyKind,
    /// Slot forcé de l'affixe ajouté (Exaltation, Coronation) ; pour l'Alchemy, le côté rempli au
    /// maximum.
    pub ajout: Option<Slot>,
    /// Slot auquel le retrait est restreint (Annulment, Erasure, Crystallisation).
    pub retrait: Option<Slot>,
    /// Omen of Whittling : le Chaos retire le mod du niveau le plus bas.
    pub plus_bas: bool,
    /// Omen of Greater Exaltation / Annulment : deux mods ajoutés ou retirés.
    pub double: bool,
    /// Omen of Light : l'Annulment ne retire que le mod Désécré.
    pub desecre: bool,
    /// Omens of the Sovereign / Liege / Blackblooded : une option de la révélation est un mod de cette
    /// liche (bits `donnees::TAG_*`).
    pub liche: Option<u64>,
    /// Omen of Abyssal Echoes : second jeu d'options à la révélation.
    pub echos: bool,
    /// Omen of Putrefaction : l'objet entier est refait en mods désécrés, puis corrompu.
    pub putrefaction: bool,
}

const fn monnaie(
    id: &'static str,
    nom: &'static str,
    genre: CurrencyKind,
    niveau_min: u8,
) -> Monnaie {
    Monnaie {
        id,
        nom,
        genre,
        niveau_min,
    }
}

pub const MONNAIES: [Monnaie; 19] = {
    use CurrencyKind::*;
    [
        monnaie("transmute", "Orb of Transmutation", Transmute, 0),
        monnaie(
            "transmute_greater",
            "Greater Orb of Transmutation",
            Transmute,
            44,
        ),
        monnaie(
            "transmute_perfect",
            "Perfect Orb of Transmutation",
            Transmute,
            70,
        ),
        monnaie("augment", "Orb of Augmentation", Augment, 0),
        monnaie(
            "augment_greater",
            "Greater Orb of Augmentation",
            Augment,
            44,
        ),
        monnaie(
            "augment_perfect",
            "Perfect Orb of Augmentation",
            Augment,
            70,
        ),
        monnaie("regal", "Regal Orb", Regal, 0),
        monnaie("regal_greater", "Greater Regal Orb", Regal, 35),
        monnaie("regal_perfect", "Perfect Regal Orb", Regal, 50),
        monnaie("alchemy", "Orb of Alchemy", Alchemy, 0),
        monnaie("exalt", "Exalted Orb", Exalt, 0),
        monnaie("exalt_greater", "Greater Exalted Orb", Exalt, 35),
        monnaie("exalt_perfect", "Perfect Exalted Orb", Exalt, 50),
        monnaie("chaos", "Chaos Orb", Chaos, 0),
        monnaie("chaos_greater", "Greater Chaos Orb", Chaos, 35),
        monnaie("chaos_perfect", "Perfect Chaos Orb", Chaos, 50),
        monnaie("annul", "Orb of Annulment", Annul, 0),
        monnaie("fracture", "Fracturing Orb", Fracture, 0),
        // pari de fin de craft : une issue sur quatre relance 1 à 3 mods, l'objet est corrompu
        monnaie("vaal", "Vaal Orb", Vaal, 0),
    ]
};

const fn omen(
    id: &'static str,
    nom: &'static str,
    s_applique_a: CurrencyKind,
    ajout: Option<Slot>,
    retrait: Option<Slot>,
) -> Omen {
    Omen {
        id,
        nom,
        s_applique_a,
        ajout,
        retrait,
        plus_bas: false,
        double: false,
        putrefaction: false,
        desecre: false,
        liche: None,
        echos: false,
    }
}

/// Omens de craft d'affixes (hors Désécration). Pas au catalogue : Homogenising Exaltation /
/// Coronation (le mod ajouté partage une étiquette avec un mod présent : l'état abstrait du solveur ne
/// connaît pas les étiquettes des mods hors objectif), Catalysing Exaltation (qualité de catalyseur, que
/// Forge ne suit pas), et ceux qui ne touchent pas aux affixes (Sanctification, Blessed,
/// Chance, Ancients…). L'Omen of Corruption est au catalogue (Vaal Orb).
pub const OMENS: [Omen; 24] = {
    use CurrencyKind::*;
    use Slot::*;
    [
        omen(
            "omen_sinistral_exaltation",
            "Omen of Sinistral Exaltation",
            Exalt,
            Some(Prefix),
            None,
        ),
        omen(
            "omen_dextral_exaltation",
            "Omen of Dextral Exaltation",
            Exalt,
            Some(Suffix),
            None,
        ),
        Omen {
            double: true,
            ..omen(
                "omen_greater_exaltation",
                "Omen of Greater Exaltation",
                Exalt,
                None,
                None,
            )
        },
        omen(
            "omen_sinistral_annulment",
            "Omen of Sinistral Annulment",
            Annul,
            None,
            Some(Prefix),
        ),
        omen(
            "omen_dextral_annulment",
            "Omen of Dextral Annulment",
            Annul,
            None,
            Some(Suffix),
        ),
        Omen {
            double: true,
            ..omen(
                "omen_greater_annulment",
                "Omen of Greater Annulment",
                Annul,
                None,
                None,
            )
        },
        omen(
            "omen_sinistral_erasure",
            "Omen of Sinistral Erasure",
            Chaos,
            None,
            Some(Prefix),
        ),
        omen(
            "omen_dextral_erasure",
            "Omen of Dextral Erasure",
            Chaos,
            None,
            Some(Suffix),
        ),
        Omen {
            plus_bas: true,
            ..omen("omen_whittling", "Omen of Whittling", Chaos, None, None)
        },
        omen(
            "omen_sinistral_coronation",
            "Omen of Sinistral Coronation",
            Regal,
            Some(Prefix),
            None,
        ),
        omen(
            "omen_dextral_coronation",
            "Omen of Dextral Coronation",
            Regal,
            Some(Suffix),
            None,
        ),
        omen(
            "omen_sinistral_alchemy",
            "Omen of Sinistral Alchemy",
            Alchemy,
            Some(Prefix),
            None,
        ),
        omen(
            "omen_dextral_alchemy",
            "Omen of Dextral Alchemy",
            Alchemy,
            Some(Suffix),
            None,
        ),
        omen(
            "omen_sinistral_crystallisation",
            "Omen of Sinistral Crystallisation",
            Essence,
            None,
            Some(Prefix),
        ),
        omen(
            "omen_dextral_crystallisation",
            "Omen of Dextral Crystallisation",
            Essence,
            None,
            Some(Suffix),
        ),
        Omen {
            desecre: true,
            ..omen("omen_light", "Omen of Light", Annul, None, None)
        },
        omen(
            "omen_sinistral_necromancy",
            "Omen of Sinistral Necromancy",
            Desecrate,
            Some(Prefix),
            None,
        ),
        omen(
            "omen_dextral_necromancy",
            "Omen of Dextral Necromancy",
            Desecrate,
            Some(Suffix),
            None,
        ),
        Omen {
            liche: Some(TAG_ULAMAN),
            ..omen(
                "omen_sovereign",
                "Omen of the Sovereign",
                Desecrate,
                None,
                None,
            )
        },
        Omen {
            liche: Some(TAG_AMANAMU),
            ..omen("omen_liege", "Omen of the Liege", Desecrate, None, None)
        },
        Omen {
            liche: Some(TAG_KURGAL),
            ..omen(
                "omen_blackblooded",
                "Omen of the Blackblooded",
                Desecrate,
                None,
                None,
            )
        },
        // Omen of Corruption : l'issue « rien » du Vaal Orb est retirée (voir `avec_omens`)
        omen("omen_corruption", "Omen of Corruption", Vaal, None, None),
        Omen {
            putrefaction: true,
            ..omen(
                "omen_putrefaction",
                "Omen of Putrefaction",
                Desecrate,
                None,
                None,
            )
        },
        Omen {
            echos: true,
            ..omen(
                "omen_abyssal_echoes",
                "Omen of Abyssal Echoes",
                Desecrate,
                None,
                None,
            )
        },
    ]
};

/// Serle's Triumph, rune d'Augment (« +1 Suffix Modifier allowed », `data/augments.json`).
pub const SERLE: (&str, &str) = ("serles_triumph", "Serle's Triumph");
/// Qualité d'une arme martiale : jusqu'à 20 %, puis au-delà (jusqu'à +10 %) avec un risque de corruption.
pub const WHETSTONE: (&str, &str) = ("whetstone", "Blacksmith's Whetstone");
pub const INFUSER: (&str, &str) = ("vaal_blacksmiths_infuser", "Vaal Blacksmith's Infuser");

/// Classes Forge qui ont une châsse d'Augment (Serle's Triumph, châsse en plus par Vaal Orb) : les
/// classes de Serle's Triumph dans `data/augments.json` (équipement hors bijoux, carquois et pièges).
pub const CLASSES_AUGMENT: [&str; 26] = [
    "Body Armour",
    "Boots",
    "Gloves",
    "Helmet",
    "Buckler",
    "CrestShield",
    "Targe",
    "TowerShield",
    "Focus",
    "Bow",
    "Crossbow",
    "Warstaff",
    "One Hand Mace",
    "Two Hand Mace",
    "Spear",
    "Dagger",
    "Claw",
    "One Hand Sword",
    "Two Hand Sword",
    "One Hand Axe",
    "Two Hand Axe",
    "Flail",
    "Talisman",
    "Wand",
    "Staff",
    "Sceptre",
];

/// Armes martiales (Blacksmith's Whetstone, Vaal Blacksmith's Infuser) : les armes hors baguettes,
/// bâtons de lanceur, sceptres et pièges.
pub const CLASSES_MARTIALES: [&str; 14] = [
    "Bow",
    "Crossbow",
    "Warstaff",
    "One Hand Mace",
    "Two Hand Mace",
    "Spear",
    "Dagger",
    "Claw",
    "One Hand Sword",
    "Two Hand Sword",
    "One Hand Axe",
    "Two Hand Axe",
    "Flail",
    "Talisman",
];

/// Os abyssal : à quelles classes il s'applique.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TypeOs {
    /// armes et carquois
    Jawbone,
    /// armures (corps, casque, gants, bottes, boucliers, focus)
    Rib,
    /// bijoux (amulette, anneau, ceinture)
    Collarbone,
    /// joyaux
    Cranium,
}

/// Un os abyssal (Désécration), règles de l'émulateur de Craft of Exile 0.5.5.5.
#[derive(Clone, Copy, Debug)]
pub struct Os {
    pub id: &'static str,
    pub nom: &'static str,
    pub os: TypeOs,
    /// Ancient : niveau de mod minimum 40 (options de liche et du pool normal).
    pub niveau_min: u8,
    /// Gnawed : objet de niveau 64 au plus.
    pub ilvl_max: Option<u32>,
    /// Altered Collarbone : la révélation propose aussi les mods de Breach.
    pub breach: bool,
}

const fn os(id: &'static str, nom: &'static str, os: TypeOs, qualite: u8) -> Os {
    Os {
        id,
        nom,
        os,
        niveau_min: if qualite == 2 { 40 } else { 0 },
        ilvl_max: if qualite == 0 { Some(64) } else { None },
        breach: false,
    }
}

pub const OS: [Os; 11] = {
    use TypeOs::*;
    [
        os("gnawed_jawbone", "Gnawed Jawbone", Jawbone, 0),
        os("preserved_jawbone", "Preserved Jawbone", Jawbone, 1),
        os("ancient_jawbone", "Ancient Jawbone", Jawbone, 2),
        os("gnawed_rib", "Gnawed Rib", Rib, 0),
        os("preserved_rib", "Preserved Rib", Rib, 1),
        os("ancient_rib", "Ancient Rib", Rib, 2),
        os("gnawed_collarbone", "Gnawed Collarbone", Collarbone, 0),
        os(
            "preserved_collarbone",
            "Preserved Collarbone",
            Collarbone,
            1,
        ),
        os("ancient_collarbone", "Ancient Collarbone", Collarbone, 2),
        // sans niveau de mod minimum ni limite de niveau d'objet (émulateur : `poe2_desecrate_breach`)
        Os {
            breach: true,
            ..os("altered_collarbone", "Altered Collarbone", Collarbone, 1)
        },
        os("preserved_cranium", "Preserved Cranium", Cranium, 1),
    ]
};

/// Type d'os qui s'applique à une classe d'objet (classes de `tables/bases.json`).
pub fn type_os(classe: &str) -> Option<TypeOs> {
    match classe {
        "Amulet" | "Ring" | "Belt" => Some(TypeOs::Collarbone),
        "Body Armour" | "Helmet" | "Gloves" | "Boots" | "Shield" | "TowerShield"
        | "CrestShield" | "Targe" | "Buckler" | "Focus" => Some(TypeOs::Rib),
        "Jewel" => Some(TypeOs::Cranium),
        "One Hand Mace" | "Two Hand Mace" | "Warstaff" | "Spear" | "Bow" | "Crossbow"
        | "One Hand Sword" | "Two Hand Sword" | "Dagger" | "Flail" | "One Hand Axe"
        | "Two Hand Axe" | "Staff" | "Wand" | "Sceptre" | "Claw" | "Quiver" | "Talisman" => {
            Some(TypeOs::Jawbone)
        }
        _ => None,
    }
}

/// Os utilisables sur cette classe à ce niveau d'objet.
pub fn os_pour(classe: &str, ilvl: u32) -> impl Iterator<Item = &'static Os> {
    let t = type_os(classe);
    OS.iter()
        .filter(move |o| Some(o.os) == t && o.ilvl_max.is_none_or(|m| ilvl <= m))
}

/// Monnaie « os abyssal » (sans prix ni Omen).
pub fn desecration(o: &Os) -> Currency {
    Currency {
        id: o.id.to_string(),
        label: o.nom.to_string(),
        kind: CurrencyKind::Desecrate,
        min_mod_level: o.niveau_min,
        breach: o.breach,
        add_slot: None,
        remove_slot: None,
        target: None,
        alt_target: None,
        more_targets: Vec::new(),
        require_tag: None,
        remove_desecrated_only: false,
        remove_lowest_level: false,
        reveal_twice: false,
        requires_rare: false,
        double: false,
        putrefaction: false,
        bloodmark: false,
        amelioration: false,
        unit_cost: 0.0,
    }
}

/// Classes d'objet qu'une matière de marquage accepte (descriptions du jeu, émulateur de Craft of Exile).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CibleMarque {
    /// Iron : arme ou carquois
    ArmeOuCarquois,
    /// Hide : armure (boucliers et focus compris) ou ceinture
    ArmureOuCeinture,
    /// Gold : amulette ou anneau
    AmuletteOuAnneau,
    /// Raw Bloodstone : joyau
    Joyau,
    /// Bloodvial of Komaki : arme (sans carquois)
    Arme,
    /// Bloodvial of Eldra : armure (sans ceinture)
    Armure,
    /// Bloodvial of Sevira : amulette ou ceinture
    AmuletteOuCeinture,
}

/// Une matière de marquage (ligue Conquerors of Wraeclast, 1.0) : Forgemark ou Bloodmark, puis Reforge
/// (voir `CurrencyKind::Forgemark`).
#[derive(Clone, Copy, Debug)]
pub struct Marque {
    pub id: &'static str,
    pub nom: &'static str,
    pub cible: CibleMarque,
    /// Niveau de mod minimum du Reforge : Greater Forgemark 35, Perfect 50.
    pub niveau_min: u8,
    /// Crimson Iron, Scarlet Hide, Vermilion Gold : objet de niveau 64 au plus.
    pub ilvl_max: Option<u32>,
    /// Bloodvial : un suffixe seulement, remplacé par un mod « Conquerors » ; objet de niveau 65 au moins.
    pub sang: bool,
    /// Sanguar Resin / Thread / Oil : le mod marqué passe au palier suivant (voir `Currency::amelioration`).
    pub amelioration: bool,
}

const fn marque(
    id: &'static str,
    nom: &'static str,
    cible: CibleMarque,
    niveau_min: u8,
    ilvl_max: Option<u32>,
) -> Marque {
    Marque {
        id,
        nom,
        cible,
        niveau_min,
        ilvl_max,
        sang: false,
        amelioration: false,
    }
}

/// Matière Sanguar (anciens Crimson Copper / Leather / Silver) : palier suivant du mod marqué, objet de
/// niveau 35 au plus (émulateur de Craft of Exile : `UPGRADE_FORGEMARK_LVL_ERROR`).
const fn sanguar(id: &'static str, nom: &'static str, cible: CibleMarque) -> Marque {
    Marque {
        id,
        nom,
        cible,
        niveau_min: 0,
        ilvl_max: Some(ILVL_MAX_SANGUAR),
        sang: false,
        amelioration: true,
    }
}

/// Niveau d'objet maximum d'une matière Sanguar.
pub const ILVL_MAX_SANGUAR: u32 = 35;

const fn fiole(id: &'static str, nom: &'static str, cible: CibleMarque) -> Marque {
    Marque {
        id,
        nom,
        cible,
        niveau_min: 0,
        ilvl_max: None,
        sang: true,
        amelioration: false,
    }
}

/// Niveau d'objet minimum d'un Bloodmark (émulateur de Craft of Exile : `BLOODMARK_INSUFFICIENT_LEVEL`).
pub const ILVL_MIN_SANG: u32 = 65;

/// Matières de marquage. Pas au catalogue : Bloodstone of Sevira (sans description ni règle connue).
pub const MARQUES: [Marque; 17] = {
    use CibleMarque::*;
    [
        marque("crimson_iron", "Crimson Iron", ArmeOuCarquois, 0, Some(64)),
        marque("sanguine_iron", "Sanguine Iron", ArmeOuCarquois, 35, None),
        marque("sovereign_iron", "Sovereign Iron", ArmeOuCarquois, 50, None),
        marque(
            "scarlet_hide",
            "Scarlet Hide",
            ArmureOuCeinture,
            0,
            Some(64),
        ),
        marque(
            "incurable_hide",
            "Incurable Hide",
            ArmureOuCeinture,
            35,
            None,
        ),
        marque("undying_hide", "Undying Hide", ArmureOuCeinture, 50, None),
        marque(
            "vermilion_gold",
            "Vermilion Gold",
            AmuletteOuAnneau,
            0,
            Some(64),
        ),
        marque("auric_gold", "Auric Gold", AmuletteOuAnneau, 35, None),
        marque("eternal_gold", "Eternal Gold", AmuletteOuAnneau, 50, None),
        marque("raw_bloodstone", "Raw Bloodstone", Joyau, 0, None),
        fiole("bloodvial_komaki", "Bloodvial of Komaki", Arme),
        fiole("bloodvial_eldra", "Bloodvial of Eldra", Armure),
        fiole("bloodvial_rithva", "Bloodvial of Rithva", AmuletteOuAnneau),
        fiole(
            "bloodvial_sevira",
            "Bloodvial of Sevira",
            AmuletteOuCeinture,
        ),
        sanguar("sanguar_resin", "Sanguar Resin", ArmeOuCarquois),
        sanguar("sanguar_thread", "Sanguar Thread", ArmureOuCeinture),
        sanguar("sanguar_oil", "Sanguar Oil", AmuletteOuAnneau),
    ]
};

/// La matière s'applique-t-elle à cette classe d'objet (classes de `tables/bases.json`) ?
fn marque_accepte(cible: CibleMarque, classe: &str) -> bool {
    use CibleMarque::*;
    let os = type_os(classe);
    let carquois = classe == "Quiver";
    match cible {
        ArmeOuCarquois => os == Some(TypeOs::Jawbone),
        Arme => os == Some(TypeOs::Jawbone) && !carquois,
        ArmureOuCeinture => os == Some(TypeOs::Rib) || classe == "Belt",
        Armure => os == Some(TypeOs::Rib),
        AmuletteOuAnneau => matches!(classe, "Amulet" | "Ring"),
        AmuletteOuCeinture => matches!(classe, "Amulet" | "Belt"),
        Joyau => classe == "Jewel",
    }
}

/// Matières de marquage utilisables sur cette classe à ce niveau d'objet.
pub fn marques_pour(classe: &str, ilvl: u32) -> impl Iterator<Item = &'static Marque> {
    MARQUES.iter().filter(move |m| {
        marque_accepte(m.cible, classe)
            && m.ilvl_max.is_none_or(|x| ilvl <= x)
            && (!m.sang || ilvl >= ILVL_MIN_SANG)
    })
}

/// Actions « marquage puis Reforge » d'une matière (sans prix) : un mod marqué de chaque côté, un suffixe
/// seulement pour un Bloodvial.
pub fn reforges(m: &Marque) -> Vec<Currency> {
    let cotes: &[Slot] = if m.sang {
        &[Slot::Suffix]
    } else {
        &[Slot::Prefix, Slot::Suffix]
    };
    cotes
        .iter()
        .map(|&cote| {
            let (suffixe_id, libelle) = match cote {
                Slot::Prefix => ("prefixe", "préfixe"),
                Slot::Suffix => ("suffixe", "suffixe"),
            };
            let suite = if m.amelioration {
                "puis Reforge au palier suivant"
            } else {
                "puis Reforge"
            };
            Currency {
                id: format!("{}:{suffixe_id}", m.id),
                label: format!("{} sur un {libelle}, {suite}", m.nom),
                kind: CurrencyKind::Forgemark,
                min_mod_level: m.niveau_min,
                add_slot: Some(cote),
                bloodmark: m.sang,
                amelioration: m.amelioration,
                ..sans_effet(m.id)
            }
        })
        .collect()
}

/// Éléments des Fluxes, dans l'ordre des lignes de la table d'équivalence (`flux` des données) : feu,
/// froid, foudre, chaos.
pub const ELEMENTS: [&str; 4] = ["feu", "froid", "foudre", "chaos"];

/// Un Flux (1.0, Expedition) : convertit un mod de résistance d'un élément de départ, tiré au hasard
/// parmi ceux de l'objet, vers le mod équivalent de l'élément d'arrivée (Objet Magique ou Rare).
#[derive(Clone, Copy, Debug)]
pub struct Flux {
    pub id: &'static str,
    pub nom: &'static str,
    /// Élément d'arrivée (indice dans [`ELEMENTS`]).
    pub vers: usize,
    /// Éléments de départ.
    pub depuis: &'static [usize],
}

/// Les quatre Fluxes : Blazing (froid ou foudre vers le feu), Chilling, Crackling, Void (feu, froid ou
/// foudre vers le chaos). Description des tables du jeu ; prix sous la catégorie `Expedition`.
pub const FLUX: [Flux; 4] = [
    Flux {
        id: "blazing_flux",
        nom: "Blazing Flux",
        vers: 0,
        depuis: &[1, 2],
    },
    Flux {
        id: "chilling_flux",
        nom: "Chilling Flux",
        vers: 1,
        depuis: &[0, 2],
    },
    Flux {
        id: "crackling_flux",
        nom: "Crackling Flux",
        vers: 2,
        depuis: &[0, 1],
    },
    Flux {
        id: "void_flux",
        nom: "Void Flux",
        vers: 3,
        depuis: &[0, 1, 2],
    },
];

/// Rune d'Expedition sertie dans l'objet (châsse d'Augment) : ses mods d'influence (« Can roll Soul
/// modifiers ») entrent dans le pool des monnaies. La rune reste sur l'objet : une base neuve en
/// demande une autre. Prix sous la catégorie poe.ninja `Runes`.
#[derive(Clone, Copy, Debug)]
pub struct RuneInfluence {
    pub id: &'static str,
    pub nom: &'static str,
    /// Nom de l'influence, écrit sur les mods qu'elle ouvre (« Soul »).
    pub influence: &'static str,
    /// Étiquette des tables du jeu portée par ces mods (`soul`).
    pub etiquette: &'static str,
    /// Classes d'objet où la rune ouvre ses mods (tables des Augments : « Can roll … modifiers »).
    pub classes: &'static [&'static str],
}

/// Classes d'armes de Thrud's Might.
const ARMES_THRUD: &[&str] = &[
    "Bow",
    "Crossbow",
    "Warstaff",
    "One Hand Mace",
    "Two Hand Mace",
    "Spear",
    "Dagger",
    "Claw",
    "One Hand Sword",
    "Two Hand Sword",
    "One Hand Axe",
    "Two Hand Axe",
    "Flail",
    "Talisman",
    "Wand",
    "Staff",
    "Sceptre",
];

/// Les six runes d'Expedition à influence (Augments des tables du jeu, `data/augments.json`).
pub const RUNES: [RuneInfluence; 6] = [
    RuneInfluence {
        id: "medveds_tending",
        nom: "Medved's Tending",
        influence: "Soul",
        etiquette: "soul",
        classes: &["Body Armour"],
    },
    RuneInfluence {
        id: "uhtreds_sidereus",
        nom: "Uhtred's Sidereus",
        influence: "Chronomancy",
        etiquette: "chronomancy",
        classes: &["Boots"],
    },
    RuneInfluence {
        id: "kolrs_hunt",
        nom: "Kolr's Hunt",
        influence: "Marksman",
        etiquette: "marksman",
        classes: &["Gloves"],
    },
    RuneInfluence {
        id: "katlas_gloom",
        nom: "Katla's Gloom",
        influence: "Decay",
        etiquette: "decay",
        classes: &["Gloves"],
    },
    RuneInfluence {
        id: "voranas_carnage",
        nom: "Vorana's Carnage",
        influence: "Berserking",
        etiquette: "berserking",
        classes: &["Helmet"],
    },
    RuneInfluence {
        id: "thruds_might",
        nom: "Thrud's Might",
        influence: "Destruction",
        etiquette: "destruction",
        classes: ARMES_THRUD,
    },
];

/// Rune d'Expedition par identifiant.
pub fn rune_par_id(id: &str) -> Option<&'static RuneInfluence> {
    RUNES.iter().find(|r| r.id == id)
}

/// Liquid Emotions (Delirium) utilisables sur un joyau : sur un joyau Rare, un mod retiré au hasard puis
/// le mod de l'émotion posé, comme une Perfect Essence. Le mod dépend du joyau (Ruby, Emerald, Sapphire ;
/// Time-Lost pour les Ancient) : (identifiant poe.ninja, nom, mods possibles). Table des émotions de Craft
/// of Exile 1.0.1.1, limitée aux mods présents dans les tables du jeu (les émotions « Potent » qui posent
/// un mod artisanal à part, Contempt, Ferocity, Melancholy, restent hors Forge).
#[rustfmt::skip]
pub const EMOTIONS: [(&str, &str, &[&str]); 19] = [
    ("diluted-liquid-ire", "Diluted Liquid Ire", &["JewelArmour", "JewelEnergyShield", "JewelEvasion"]),
    ("diluted-liquid-guilt", "Diluted Liquid Guilt", &["JewelColdDamage", "JewelFireDamage", "JewelLightningDamage"]),
    ("diluted-liquid-greed", "Diluted Liquid Greed", &["JewelChaosDamage", "JewelElementalDamage", "JewelPhysicalDamage"]),
    ("liquid-paranoia", "Liquid Paranoia", &["JewelAttackDamage", "JewelAttackSpeed", "JewelCastSpeed"]),
    ("liquid-envy", "Liquid Envy", &["JewelCooldownSpeed", "JewelLifeCost", "JewelSpellDamage"]),
    ("liquid-disgust", "Liquid Disgust", &["JewelLifeRegeneration", "JewelLifeonKill", "JewelManaonKill"]),
    ("liquid-despair", "Liquid Despair", &["JewelAilmentEffect", "JewelIncreasedDuration", "JewelRageonHit"]),
    ("concentrated-liquid-fear", "Concentrated Liquid Fear", &["JewelCriticalDamage"]),
    ("concentrated-liquid-suffering", "Concentrated Liquid Suffering", &["JewelAreaofEffect", "JewelMaximumRage", "JewelMovementSpeed"]),
    ("ancient-diluted-liquid-ire", "Ancient Diluted Liquid Ire", &["JewelRadiusArmour", "JewelRadiusEnergyShield", "JewelRadiusEvasion"]),
    ("ancient-diluted-liquid-guilt", "Ancient Diluted Liquid Guilt", &["JewelRadiusColdDamage", "JewelRadiusFireDamage", "JewelRadiusLightningDamage"]),
    ("ancient-diluted-liquid-greed", "Ancient Diluted Liquid Greed", &["JewelRadiusChaosDamage", "JewelRadiusElementalDamage", "JewelRadiusPhysicalDamage"]),
    ("ancient-liquid-paranoia", "Ancient Liquid Paranoia", &["JewelRadiusAttackDamage", "JewelRadiusAttackSpeed", "JewelRadiusCastSpeed"]),
    ("ancient-liquid-envy", "Ancient Liquid Envy", &["JewelRadiusCooldownSpeed", "JewelRadiusLifeCost", "JewelRadiusSpellDamage"]),
    ("ancient-liquid-disgust", "Ancient Liquid Disgust", &["JewelRadiusLifeRegeneration", "JewelRadiusLifeonKill", "JewelRadiusManaonKill"]),
    ("ancient-liquid-despair", "Ancient Liquid Despair", &["JewelRadiusAilmentEffect", "JewelRadiusIncreasedDuration", "JewelRadiusRageonHit"]),
    ("ancient-concentrated-liquid-fear", "Ancient Concentrated Liquid Fear", &["JewelRadiusCriticalDamage"]),
    ("ancient-concentrated-liquid-suffering", "Ancient Concentrated Liquid Suffering", &["JewelRadiusAreaofEffect", "JewelRadiusMaximumRage", "JewelRadiusMovementSpeed"]),
    ("ancient-potent-liquid-melancholy", "Ancient Potent Liquid Melancholy", &["JewelRadiusLargeSize"]),
];

/// Monnaie de base sans aucun effet particulier (champs à compléter).
fn sans_effet(id: &str) -> Currency {
    Currency {
        id: id.to_string(),
        label: id.to_string(),
        kind: CurrencyKind::Annul,
        min_mod_level: 0,
        breach: false,
        add_slot: None,
        remove_slot: None,
        target: None,
        alt_target: None,
        more_targets: Vec::new(),
        require_tag: None,
        remove_desecrated_only: false,
        remove_lowest_level: false,
        reveal_twice: false,
        requires_rare: false,
        double: false,
        putrefaction: false,
        bloodmark: false,
        amelioration: false,
        unit_cost: 0.0,
    }
}

/// Paires d'Omens utilisées ensemble (compatibles dans l'émulateur de Craft of Exile : seuls les
/// Omens opposés, Sinistral et Dextral, s'excluent).
pub const PAIRES: [(&str, &str); 17] = [
    ("omen_greater_exaltation", "omen_sinistral_exaltation"),
    ("omen_greater_exaltation", "omen_dextral_exaltation"),
    ("omen_greater_annulment", "omen_sinistral_annulment"),
    ("omen_greater_annulment", "omen_dextral_annulment"),
    // Désécration : côté forcé et liche garantie
    ("omen_sinistral_necromancy", "omen_sovereign"),
    ("omen_sinistral_necromancy", "omen_liege"),
    ("omen_sinistral_necromancy", "omen_blackblooded"),
    ("omen_dextral_necromancy", "omen_sovereign"),
    ("omen_dextral_necromancy", "omen_liege"),
    ("omen_dextral_necromancy", "omen_blackblooded"),
    // Chaos : retrait du mod de plus bas niveau d'un seul côté (Whittling + Erasure)
    ("omen_whittling", "omen_sinistral_erasure"),
    ("omen_whittling", "omen_dextral_erasure"),
    // Désécration : côté forcé ou liche garantie, et options relancées une fois à la révélation
    ("omen_sinistral_necromancy", "omen_abyssal_echoes"),
    ("omen_dextral_necromancy", "omen_abyssal_echoes"),
    ("omen_sovereign", "omen_abyssal_echoes"),
    ("omen_liege", "omen_abyssal_echoes"),
    ("omen_blackblooded", "omen_abyssal_echoes"),
];

/// Omen du catalogue par identifiant.
pub fn omen_par_id(id: &str) -> Option<&'static Omen> {
    OMENS.iter().find(|o| o.id == id)
}

/// Omens qui s'appliquent à une monnaie de ce genre, seuls puis par paires.
pub fn combinaisons(genre: CurrencyKind) -> impl Iterator<Item = Vec<&'static Omen>> {
    let seuls = OMENS
        .iter()
        .filter(move |o| o.s_applique_a == genre)
        .map(|o| vec![o]);
    let paires = PAIRES.iter().filter_map(move |(a, b)| {
        let (a, b) = (omen_par_id(a)?, omen_par_id(b)?);
        (a.s_applique_a == genre && b.s_applique_a == genre).then(|| vec![a, b])
    });
    seuls.chain(paires)
}

/// Monnaie (ou Essence) modifiée par des Omens.
pub fn avec_omens(c: &Currency, omens: &[&Omen]) -> Currency {
    let mut c = c.clone();
    for o in omens {
        c.add_slot = o.ajout.or(c.add_slot);
        c.remove_slot = o.retrait.or(c.remove_slot);
        c.remove_lowest_level |= o.plus_bas;
        c.double |= o.double;
        c.remove_desecrated_only |= o.desecre;
        c.require_tag = o.liche.or(c.require_tag);
        c.reveal_twice |= o.echos;
        c.putrefaction |= o.putrefaction;
        if o.s_applique_a == CurrencyKind::Vaal && c.kind == CurrencyKind::Vaal {
            c.kind = CurrencyKind::VaalCorruption;
        }
        c.id = format!("{}+{}", c.id, o.id);
        c.label = format!("{} + {}", c.label, o.nom);
    }
    c
}

/// Identifiant d'une action « monnaie + Omen ».
pub fn id_combinee(monnaie: &str, omen: &str) -> String {
    format!("{monnaie}+{omen}")
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ErreurCatalogue {
    #[error("prix manquant : {0}")]
    PrixManquant(String),
    #[error("prix invalide pour {0} (nombre positif ou nul attendu)")]
    PrixInvalide(String),
}

fn prix_de(prix: &BTreeMap<String, f64>, id: &str) -> Result<f64, ErreurCatalogue> {
    let p = *prix
        .get(id)
        .ok_or_else(|| ErreurCatalogue::PrixManquant(id.to_string()))?;
    if p.is_finite() && p >= 0.0 {
        Ok(p)
    } else {
        Err(ErreurCatalogue::PrixInvalide(id.to_string()))
    }
}

/// Actions de craft autorisées, avec leur coût, plus l'action « abandon » (repartir d'une base
/// neuve) que le solveur utilise toujours.
///
/// `actives` : identifiants des actions permises (monnaies et combinaisons `id_combinee`) ;
/// `None` = tout le catalogue. Seules les actions retenues ont besoin d'un prix.
pub fn actions(
    prix: &BTreeMap<String, f64>,
    actives: Option<&BTreeSet<String>>,
) -> Result<Vec<Action>, ErreurCatalogue> {
    let permise = |id: &str| actives.is_none_or(|a| a.contains(id));
    let mut out = Vec::new();
    for m in &MONNAIES {
        let base = Currency {
            id: m.id.to_string(),
            label: m.nom.to_string(),
            kind: m.genre,
            min_mod_level: m.niveau_min,
            add_slot: None,
            remove_slot: None,
            target: None,
            alt_target: None,
            more_targets: Vec::new(),
            require_tag: None,
            remove_desecrated_only: false,
            remove_lowest_level: false,
            reveal_twice: false,
            requires_rare: false,
            double: false,
            breach: false,
            putrefaction: false,
            bloodmark: false,
            amelioration: false,
            unit_cost: 0.0,
        };
        if permise(m.id) {
            let cout = prix_de(prix, m.id)?;
            out.push(action(Currency {
                unit_cost: cout,
                ..base.clone()
            }));
        }
        for omens in combinaisons(m.genre) {
            let ids: Vec<&str> = omens.iter().map(|o| o.id).collect();
            let id = id_combinee(m.id, &ids.join("+"));
            if !permise(&id) {
                continue;
            }
            let mut cout = prix_de(prix, m.id)?;
            for o in &ids {
                cout += prix_de(prix, o)?;
            }
            out.push(action(Currency {
                unit_cost: cout,
                ..avec_omens(&base, &omens)
            }));
        }
    }
    out.push(Action {
        id: "abandon".into(),
        label: "Repartir d'une base neuve".into(),
        cost: 0.0,
        kind: ActionKind::Abandon,
    });
    Ok(out)
}

fn action(c: Currency) -> Action {
    Action {
        id: c.id.clone(),
        label: c.label.clone(),
        cost: c.unit_cost,
        kind: ActionKind::Currency(c),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tous_les_prix(v: f64) -> BTreeMap<String, f64> {
        MONNAIES
            .iter()
            .map(|m| m.id)
            .chain(OMENS.iter().map(|o| o.id))
            .map(|id| (id.to_string(), v))
            .collect()
    }

    #[test]
    fn omens_combines_de_la_video() {
        let a = actions(&tous_les_prix(1.0), None).unwrap();
        let c = |id: &str| match &a
            .iter()
            .find(|x| x.id == id)
            .unwrap_or_else(|| panic!("{id}"))
            .kind
        {
            ActionKind::Currency(c) => c.clone(),
            _ => panic!(),
        };
        let w = c("chaos_perfect+omen_whittling+omen_sinistral_erasure");
        assert!(
            w.remove_lowest_level && w.remove_slot == Some(Slot::Prefix) && w.min_mod_level == 50
        );
        let w = c("chaos+omen_whittling+omen_dextral_erasure");
        assert!(w.remove_lowest_level && w.remove_slot == Some(Slot::Suffix));
        let d = desecration(OS.iter().find(|o| o.id == "preserved_jawbone").unwrap());
        let omens = [
            omen_par_id("omen_dextral_necromancy").unwrap(),
            omen_par_id("omen_abyssal_echoes").unwrap(),
        ];
        let d = avec_omens(&d, &omens);
        assert!(d.reveal_twice && d.add_slot == Some(Slot::Suffix));
        assert!(combinaisons(CurrencyKind::Desecrate).any(|v| v.len() == 2
            && v.iter().any(|o| o.id == "omen_liege")
            && v.iter().any(|o| o.id == "omen_abyssal_echoes")));
    }

    #[test]
    fn catalogue_complet() {
        let a = actions(&tous_les_prix(1.0), None).unwrap();
        // 19 monnaies (Vaal Orb compris) + Vaal (Omen of Corruption) + Exalt×3 (3 Omens, 2 paires) + Chaos×3 (3 Omens, 2 paires) + Annul (4 Omens, 2 paires)
        // + Regal×3 (2 Omens) + Alchemy (2 Omens) + abandon ; les os (Désécration) dépendent de la classe
        assert_eq!(a.len(), 19 + 1 + 3 * 5 + 3 * 5 + 6 + 3 * 2 + 2 + 1);
        let deux = a
            .iter()
            .find(|x| x.id == "exalt+omen_greater_exaltation+omen_dextral_exaltation")
            .unwrap();
        assert_eq!(deux.cost, 3.0);
        let ActionKind::Currency(c) = &deux.kind else {
            panic!()
        };
        assert!(c.double && c.add_slot == Some(Slot::Suffix));
        let ActionKind::Currency(w) = &a
            .iter()
            .find(|x| x.id == "chaos+omen_whittling")
            .unwrap()
            .kind
        else {
            panic!()
        };
        assert!(w.remove_lowest_level);
        let combo = a
            .iter()
            .find(|x| x.id == "exalt_greater+omen_dextral_exaltation")
            .unwrap();
        assert_eq!(combo.cost, 2.0, "monnaie + Omen");
        let ActionKind::Currency(c) = &combo.kind else {
            panic!()
        };
        assert_eq!(
            (c.kind, c.min_mod_level, c.add_slot),
            (CurrencyKind::Exalt, 35, Some(Slot::Suffix))
        );
    }

    #[test]
    fn seules_les_actions_retenues_demandent_un_prix() {
        let actives: BTreeSet<String> = [
            "exalt".to_string(),
            id_combinee("annul", "omen_sinistral_annulment"),
        ]
        .into();
        let prix: BTreeMap<String, f64> = [
            ("exalt".to_string(), 1.0),
            ("annul".to_string(), 300.0),
            ("omen_sinistral_annulment".to_string(), 7000.0),
        ]
        .into();
        let a = actions(&prix, Some(&actives)).unwrap();
        let ids: Vec<_> = a.iter().map(|x| x.id.as_str()).collect();
        assert_eq!(ids, ["exalt", "annul+omen_sinistral_annulment", "abandon"]);
        assert_eq!(a[1].cost, 7300.0);

        let sans_omen: BTreeMap<String, f64> =
            [("exalt".to_string(), 1.0), ("annul".to_string(), 300.0)].into();
        assert_eq!(
            actions(&sans_omen, Some(&actives)).unwrap_err(),
            ErreurCatalogue::PrixManquant("omen_sinistral_annulment".into())
        );
        let negatif: BTreeMap<String, f64> = [("exalt".to_string(), -1.0)].into();
        let seul: BTreeSet<String> = ["exalt".to_string()].into();
        assert_eq!(
            actions(&negatif, Some(&seul)).unwrap_err(),
            ErreurCatalogue::PrixInvalide("exalt".into())
        );
    }
}
