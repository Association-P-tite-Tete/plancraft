//! Disposition de la fenêtre (S14.1/REQ-02) : barre d'outils en haut, rail des métiers et
//! palette à gauche (S14.9), onglets de vues au-dessus de la vue (S24.3), panneau latéral (inspecteur et journal) à droite, barre de
//! commande sous la vue (S14.10), barre d'état en bas, vue plan au centre. Les panneaux sont
//! des webviews enfants posées à côté de la vue, jamais par-dessus (spike S00.7, condition 2).

/// Hauteur de la barre d'outils, en pixels logiques.
pub const TOOLBAR: f64 = 44.0;
/// Hauteur de la barre d'état.
pub const STATUS: f64 = 26.0;
/// Largeur du panneau latéral.
pub const SIDE: f64 = 320.0;
/// Hauteur de la barre de commande, bande sous la vue (S14.10).
pub const COMMANDBAR: f64 = 40.0;
/// Hauteur de la barre des onglets de vues, au-dessus de la vue (S24.3).
pub const VIEWS: f64 = 30.0;
/// Largeur du rail des métiers et de la palette du métier choisi (S14.9).
pub const RAIL: f64 = 220.0;

/// Zones d'une fenêtre de `width` × `height` pixels physiques à l'échelle `scale`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    width: f64,
    height: f64,
    scale: f64,
    /// Hauteur (pixels logiques) prise en haut de la fenêtre par la barre de menus quand elle en
    /// fait partie (GTK, Linux) ; 0 ailleurs. Les panneaux se placent sous elle, la vue aussi.
    top: f64,
    /// Hauteur (pixels logiques) du bandeau de proposition, au-dessus de la barre de commande
    /// (S14.13) ; 0 sans proposition ni demande.
    band: f64,
}

impl Layout {
    pub fn new(width: u32, height: u32, scale: f64) -> Self {
        Self {
            width: f64::from(width),
            height: f64::from(height),
            scale: if scale > 0.0 { scale } else { 1.0 },
            top: 0.0,
            band: 0.0,
        }
    }

    /// Avec un bandeau de `band` pixels logiques, pris sur la vue, au plus la moitié de sa
    /// hauteur.
    pub fn with_band(mut self, band: f64) -> Self {
        let free = self.logical().1 - TOOLBAR - VIEWS - STATUS - COMMANDBAR;
        self.band = band.clamp(0.0, (free / 2.0).max(0.0));
        self
    }

    /// Avec une barre de menus de `top` pixels logiques dans la fenêtre.
    pub fn with_top(mut self, top: f64) -> Self {
        self.top = top.max(0.0);
        self
    }

    /// Taille de la zone des panneaux (sous la barre de menus).
    fn logical(&self) -> (f64, f64) {
        (
            self.width / self.scale,
            (self.height / self.scale - self.top).max(1.0),
        )
    }

    /// Vue plan `[x, y, largeur, hauteur]` en pixels logiques, dans la zone des panneaux.
    pub fn view(&self) -> [f64; 4] {
        let (w, h) = self.logical();
        [
            RAIL,
            TOOLBAR + VIEWS,
            (w - SIDE - RAIL).max(1.0),
            (h - TOOLBAR - VIEWS - STATUS - COMMANDBAR - self.band).max(1.0),
        ]
    }

    /// Barre des onglets de vues : bande au-dessus de la vue, de même largeur (S24.3).
    pub fn views(&self) -> [f64; 4] {
        let v = self.view();
        [v[0], TOOLBAR, v[2], VIEWS]
    }

    /// Barre de commande et bandeau de proposition : bande sous la vue, de même largeur, hors de la surface de rendu
    /// (S14.10, ADR 0001 : pas de superposition).
    pub fn commandbar(&self) -> [f64; 4] {
        let v = self.view();
        [v[0], v[1] + v[3], v[2], COMMANDBAR + self.band]
    }

    /// Rail des métiers et palette, à gauche de la vue (S14.9).
    pub fn rail(&self) -> [f64; 4] {
        let (_, h) = self.logical();
        [0.0, TOOLBAR, RAIL, (h - TOOLBAR - STATUS).max(1.0)]
    }

    /// Vue plan dans la fenêtre (barre de menus comprise), en pixels logiques.
    pub fn view_in_window(&self) -> [f64; 4] {
        let v = self.view();
        [v[0], v[1] + self.top, v[2], v[3]]
    }

    /// Vue plan dans la fenêtre, en pixels physiques.
    pub fn view_px(&self) -> [u32; 4] {
        let v = self.view_in_window();
        let px = |x: f64| (x * self.scale).round().max(0.0) as u32;
        [px(v[0]), px(v[1]), px(v[2]).max(1), px(v[3]).max(1)]
    }

    pub fn toolbar(&self) -> [f64; 4] {
        let (w, _) = self.logical();
        [0.0, 0.0, w, TOOLBAR]
    }

    pub fn side(&self) -> [f64; 4] {
        let (w, h) = self.logical();
        [
            (w - SIDE).max(0.0),
            TOOLBAR,
            SIDE.min(w),
            (h - TOOLBAR - STATUS).max(1.0),
        ]
    }

    pub fn status(&self) -> [f64; 4] {
        let (w, h) = self.logical();
        [0.0, (h - STATUS).max(0.0), w, STATUS]
    }

    /// Point de saisie (pixels physiques) → point de la vue, s'il y est. Sous Linux, la vue est
    /// une fenêtre X11 enfant : tao donne alors la position dans cette fenêtre, déjà relative à
    /// la vue ; ailleurs, la position est dans la fenêtre principale.
    pub fn pointer_in_view(&self, p: [f64; 2]) -> Option<[f64; 2]> {
        if cfg!(target_os = "linux") {
            let v = self.view_px();
            (p[0] >= 0.0 && p[1] >= 0.0 && p[0] < f64::from(v[2]) && p[1] < f64::from(v[3]))
                .then_some(p)
        } else {
            self.in_view(p)
        }
    }

    /// Point de la fenêtre (pixels physiques) → point de la vue (pixels physiques), s'il y est.
    pub fn in_view(&self, p: [f64; 2]) -> Option<[f64; 2]> {
        let v = self.view_px();
        let (x, y) = (p[0] - f64::from(v[0]), p[1] - f64::from(v[1]));
        (x >= 0.0 && y >= 0.0 && x < f64::from(v[2]) && y < f64::from(v[3])).then_some([x, y])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zones_cover_the_window_without_overlap() {
        let l = Layout::new(2560, 1600, 2.0);
        assert_eq!(l.view(), [220.0, 74.0, 740.0, 660.0]);
        assert_eq!(l.views(), [220.0, 44.0, 740.0, 30.0]);
        assert_eq!(l.view_px(), [440, 148, 1480, 1320]);
        assert_eq!(l.commandbar(), [220.0, 734.0, 740.0, 40.0]);
        assert_eq!(l.rail(), [0.0, 44.0, 220.0, 730.0]);
        assert_eq!(l.side(), [960.0, 44.0, 320.0, 730.0]);
        assert_eq!(l.status(), [0.0, 774.0, 1280.0, 26.0]);
        assert_eq!(l.in_view([450.0, 150.0]), Some([10.0, 2.0]));
        assert_eq!(l.in_view([450.0, 100.0]), None);
        assert_eq!(l.in_view([10.0, 200.0]), None);
        assert_eq!(l.in_view([1930.0, 200.0]), None);
        // Barre de menus GTK de 24 px : panneaux et vue en dessous.
        let l = Layout::new(1280, 800, 1.0).with_top(24.0);
        assert_eq!(l.view(), [220.0, 74.0, 740.0, 636.0]);
        assert_eq!(l.view_px(), [220, 98, 740, 636]);
        assert_eq!(l.commandbar(), [220.0, 710.0, 740.0, 40.0]);
        assert_eq!(l.status(), [0.0, 750.0, 1280.0, 26.0]);
        // Bandeau de proposition (S14.13) : pris sur la vue, jamais par-dessus.
        let b = l.with_band(190.0);
        assert_eq!(b.view(), [220.0, 74.0, 740.0, 446.0]);
        assert_eq!(b.commandbar(), [220.0, 520.0, 740.0, 230.0]);
        assert_eq!(b.status(), l.status());
        let small = Layout::new(720, 300, 1.0).with_band(190.0);
        assert_eq!(small.view()[3], 80.0);
    }
}
