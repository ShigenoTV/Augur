//! Suivi d'XP : multiplicateur d'expérience selon le niveau du personnage et celui de la zone,
//! lus dans `Client.txt` (« is now level », « Generating level »), comme le suivi d'XP d'Exiled
//! Exchange 2.
//!
//! - Zone sûre : ⌊3 + niveau / 16⌋ niveaux d'écart sans pénalité. En PoE 2, aucune zone sûre quand
//!   le personnage dépasse le niveau des monstres (formule d'EE2, relevés de CrimsonCasts) ; en
//!   PoE 1, la même zone sûre des deux côtés (wiki PoE 1).
//! - Au-delà : ((niveau + 5) / (niveau + 5 + écart^2,5))^k, au moins 1 %, avec k = 1,3 (PoE 2,
//!   formule d'EE2) ou 1,5 (PoE 1). Les pénalités propres aux niveaux 95+ ne sont pas comptées.

use serde::Serialize;

use super::zones::{TypeZone, type_zone};

/// Jeu, pour la formule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Formule {
    Poe1,
    Poe2,
}

pub fn zone_sure(niveau: u32) -> u32 {
    3 + niveau / 16
}

/// Multiplicateur d'XP en % (1 à 100).
pub fn multiplicateur(formule: Formule, perso: u32, zone: u32) -> f64 {
    let sure = match formule {
        Formule::Poe2 if perso > zone => 0,
        _ => zone_sure(perso),
    };
    let ecart = f64::from(perso.abs_diff(zone).saturating_sub(sure));
    let k = match formule {
        Formule::Poe1 => 1.5,
        Formule::Poe2 => 1.3,
    };
    let p = f64::from(perso) + 5.0;
    (100.0 * (p / (p + ecart.powf(2.5))).powf(k)).clamp(1.0, 100.0)
}

/// Niveaux d'avance de la zone sur le personnage au-delà de la zone sûre (négatif : la zone dépasse
/// la zone sûre). 0 ou 1 : le plus d'XP par monstre sans pénalité.
pub fn marge(perso: u32, zone: u32) -> i64 {
    i64::from(zone_sure(perso)) - (i64::from(zone) - i64::from(perso))
}

/// État du suivi, affiché dans l'appli.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SuiviXp {
    /// Dernier niveau du personnage lu (ou réglé à la main).
    pub niveau: Option<u32>,
    /// Niveau de la dernière zone de jeu (villes et refuges ignorés).
    pub niveau_zone: Option<u32>,
    /// Multiplicateur d'XP en %, quand les deux niveaux sont connus.
    pub multiplicateur: Option<f64>,
    pub marge: Option<i64>,
}

impl SuiviXp {
    pub fn zone(&mut self, formule: Formule, niveau: u32, area_id: &str) {
        if matches!(type_zone(area_id), TypeZone::Hideout | TypeZone::Ville) {
            return;
        }
        self.niveau_zone = Some(niveau);
        self.recalculer(formule);
    }

    pub fn personnage(&mut self, formule: Formule, niveau: u32) {
        self.niveau = Some(niveau);
        self.recalculer(formule);
    }

    pub fn recalculer(&mut self, formule: Formule) {
        (self.multiplicateur, self.marge) = match (self.niveau, self.niveau_zone) {
            (Some(p), Some(z)) => (
                Some((multiplicateur(formule, p, z) * 10.0).round() / 10.0),
                Some(marge(p, z)),
            ),
            _ => (None, None),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pas_de_penalite_dans_la_zone_sure() {
        // Niveau 14 : zone sûre de 3 niveaux.
        assert_eq!(multiplicateur(Formule::Poe2, 14, 17), 100.0);
        assert_eq!(multiplicateur(Formule::Poe2, 14, 14), 100.0);
        assert!(multiplicateur(Formule::Poe2, 14, 20) < 100.0);
        // PoE 2 : au-dessus des monstres, pénalité dès le premier niveau.
        assert!(multiplicateur(Formule::Poe2, 20, 17) < 100.0);
        // PoE 1 : la zone sûre vaut aussi au-dessus.
        assert_eq!(multiplicateur(Formule::Poe1, 20, 17), 100.0);
    }

    #[test]
    fn penalite_croissante_et_bornee() {
        let a = multiplicateur(Formule::Poe2, 50, 60);
        let b = multiplicateur(Formule::Poe2, 50, 70);
        assert!(a > b && b >= 1.0, "{a} {b}");
        assert_eq!(multiplicateur(Formule::Poe2, 1, 100), 1.0);
    }

    #[test]
    fn marge_ideale() {
        assert_eq!(marge(14, 14), 3);
        assert_eq!(marge(14, 17), 0);
        assert_eq!(marge(14, 18), -1);
    }

    #[test]
    fn suivi_ignore_villes_et_refuges() {
        let mut s = SuiviXp::default();
        s.zone(Formule::Poe2, 65, "MapCrypt");
        assert_eq!(s.multiplicateur, None);
        s.personnage(Formule::Poe2, 60);
        assert_eq!(s.niveau_zone, Some(65));
        assert_eq!(s.multiplicateur, Some(100.0));
        s.zone(Formule::Poe2, 1, "HideoutBlankMountain");
        assert_eq!(s.niveau_zone, Some(65));
        s.zone(Formule::Poe2, 80, "MapCrypt");
        assert!(s.multiplicateur.unwrap() < 100.0);
    }
}
