//! Placement du panneau de l'overlay près du curseur, dans l'écran courant.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Décalage entre le curseur et le panneau, pour ne pas masquer le tooltip du jeu.
pub const CURSOR_GAP: f64 = 24.0;

/// Place le panneau à droite du curseur, ou à gauche s'il déborderait de
/// l'écran, aligné verticalement sur le curseur puis contenu dans l'écran.
pub fn place_panel(cursor: (f64, f64), panel: (f64, f64), screen: Rect) -> (f64, f64) {
    let (cx, cy) = cursor;
    let (w, h) = panel;
    let right_edge = screen.x + screen.width;
    let bottom_edge = screen.y + screen.height;

    let x = if cx + CURSOR_GAP + w <= right_edge {
        cx + CURSOR_GAP
    } else {
        (cx - CURSOR_GAP - w).max(screen.x)
    };
    let y = (cy - 48.0).min(bottom_edge - h).max(screen.y);
    (x, y)
}

/// Ramène un panneau placé à `pos` dans l'écran (overlay épinglé dont la
/// place enregistrée déborde, par exemple après un changement de taille).
pub fn keep_inside(pos: (f64, f64), panel: (f64, f64), screen: Rect) -> (f64, f64) {
    let max_x = (screen.x + screen.width - panel.0).max(screen.x);
    let max_y = (screen.y + screen.height - panel.1).max(screen.y);
    (pos.0.clamp(screen.x, max_x), pos.1.clamp(screen.y, max_y))
}

/// Bornes de la fenêtre de l'overlay, en pixels CSS. La largeur couvre le
/// panneau principal plus la liste « Mods cherchés » à sa droite (environ
/// 860 px à 100 %, 1 300 px à 150 %) : 720 coupait cette liste.
const FIT_MIN: (f64, f64) = (200.0, 80.0);
const FIT_MAX: (f64, f64) = (1600.0, 1200.0);

/// Taille de l'overlay en pixels physiques, pour un panneau de `css` pixels CSS.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FittedSize {
    pub width: u32,
    pub height: u32,
    /// La hauteur a été limitée à celle de l'écran : le panneau défile.
    pub clamped: bool,
}

/// Taille de fenêtre qui contient tout le panneau : arrondie vers le haut en
/// pixels physiques (jamais une fraction de pixel trop petite), hauteur
/// limitée à celle de l'écran (`screen_height`, pixels physiques).
pub fn fit_size(css: (f64, f64), scale: f64, screen_height: Option<f64>) -> FittedSize {
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    let w = css.0.clamp(FIT_MIN.0, FIT_MAX.0);
    let h = css.1.clamp(FIT_MIN.1, FIT_MAX.1);
    // Marge d'un dixième de pixel : absorbe les écarts de calcul flottant.
    let width = (w * scale - 0.1).ceil().max(1.0);
    let mut height = (h * scale - 0.1).ceil().max(1.0);
    let mut clamped = css.1 > FIT_MAX.1;
    if let Some(max) = screen_height.filter(|m| *m > 0.0)
        && height > max
    {
        height = max.floor();
        clamped = true;
    }
    FittedSize {
        width: width as u32,
        height: height as u32,
        clamped,
    }
}

/// Place d'un bandeau centré en haut de l'écran, à `margin` du bord.
pub fn top_center(width: f64, screen: Rect, margin: f64) -> (f64, f64) {
    let x = screen.x + ((screen.width - width) / 2.0).max(0.0);
    (x, screen.y + margin)
}

/// Distance au-delà de laquelle l'overlay se ferme quand le curseur s'éloigne.
pub const DISMISS_DISTANCE: f64 = 360.0;

/// Vrai si le curseur s'est assez éloigné du point d'ancrage, hors du panneau.
pub fn should_dismiss(anchor: (f64, f64), cursor: (f64, f64), panel: Rect) -> bool {
    let inside = cursor.0 >= panel.x
        && cursor.0 <= panel.x + panel.width
        && cursor.1 >= panel.y
        && cursor.1 <= panel.y + panel.height;
    if inside {
        return false;
    }
    let (dx, dy) = (cursor.0 - anchor.0, cursor.1 - anchor.1);
    (dx * dx + dy * dy).sqrt() > DISMISS_DISTANCE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_arrondit_vers_le_haut_en_pixels_physiques() {
        // 780,9 px CSS à 125 % = 976,125 px : il faut 977, pas 976.
        let f = fit_size((360.0, 780.9), 1.25, None);
        assert_eq!((f.width, f.height, f.clamped), (450, 977, false));
        assert_eq!(fit_size((360.0, 400.0), 1.0, None).height, 400);
        assert_eq!(fit_size((360.0, 400.2), 1.0, None).height, 401);
    }

    #[test]
    fn fit_garde_la_liste_des_mods_cherches() {
        // Panneau (430 px) + écart + liste des mods (385 px) à 110 % : 821 px CSS.
        assert_eq!(fit_size((821.0, 600.0), 1.0, None).width, 821);
        assert_eq!(fit_size((1250.0, 600.0), 1.5, None).width, 1875);
    }

    #[test]
    fn fit_reste_dans_l_ecran() {
        let f = fit_size((360.0, 1100.0), 1.0, Some(1040.0));
        assert_eq!((f.height, f.clamped), (1040, true));
        assert_eq!(
            fit_size((50.0, 10.0), 1.0, None),
            FittedSize {
                width: 200,
                height: 80,
                clamped: false
            }
        );
    }

    const SCREEN: Rect = Rect {
        x: 0.0,
        y: 0.0,
        width: 1920.0,
        height: 1080.0,
    };

    #[test]
    fn a_droite_du_curseur_par_defaut() {
        assert_eq!(
            place_panel((500.0, 400.0), (380.0, 600.0), SCREEN),
            (524.0, 352.0)
        );
    }

    #[test]
    fn bascule_a_gauche_pres_du_bord_droit() {
        assert_eq!(
            place_panel((1800.0, 400.0), (380.0, 600.0), SCREEN),
            (1396.0, 352.0)
        );
    }

    #[test]
    fn reste_dans_l_ecran_verticalement() {
        assert_eq!(
            place_panel((500.0, 1000.0), (380.0, 600.0), SCREEN).1,
            480.0
        );
        assert_eq!(place_panel((500.0, 10.0), (380.0, 600.0), SCREEN).1, 0.0);
    }

    #[test]
    fn respecte_un_second_ecran() {
        let second = Rect {
            x: 1920.0,
            y: 0.0,
            width: 2560.0,
            height: 1440.0,
        };
        assert_eq!(
            place_panel((4400.0, 700.0), (380.0, 600.0), second).0,
            3996.0
        );
    }

    #[test]
    fn garde_le_panneau_epingle_dans_l_ecran() {
        assert_eq!(
            keep_inside((100.0, 200.0), (380.0, 600.0), SCREEN),
            (100.0, 200.0)
        );
        assert_eq!(
            keep_inside((1800.0, 900.0), (380.0, 600.0), SCREEN),
            (1540.0, 480.0)
        );
        assert_eq!(
            keep_inside((-50.0, -10.0), (380.0, 600.0), SCREEN),
            (0.0, 0.0)
        );
        // Panneau plus haut que l'écran : collé en haut.
        assert_eq!(keep_inside((0.0, 50.0), (380.0, 2000.0), SCREEN).1, 0.0);
    }

    #[test]
    fn bandeau_centre_en_haut() {
        assert_eq!(top_center(640.0, SCREEN, 6.0), (640.0, 6.0));
        let second = Rect {
            x: 1920.0,
            y: -200.0,
            width: 2560.0,
            height: 1440.0,
        };
        assert_eq!(top_center(640.0, second, 9.0), (2880.0, -191.0));
        // Écran plus étroit que le bandeau : collé à gauche.
        let etroit = Rect {
            x: 0.0,
            y: 0.0,
            width: 500.0,
            height: 800.0,
        };
        assert_eq!(top_center(640.0, etroit, 0.0), (0.0, 0.0));
    }

    #[test]
    fn ferme_quand_le_curseur_s_eloigne() {
        let panel = Rect {
            x: 524.0,
            y: 352.0,
            width: 380.0,
            height: 600.0,
        };
        assert!(!should_dismiss((500.0, 400.0), (520.0, 420.0), panel));
        assert!(
            !should_dismiss((500.0, 400.0), (880.0, 900.0), panel),
            "dans le panneau"
        );
        assert!(should_dismiss((500.0, 400.0), (100.0, 900.0), panel));
    }
}
