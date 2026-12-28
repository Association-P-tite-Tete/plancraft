//! Disposition de la fenêtre (S14.1/REQ-02) : barre d'outils en haut, rail des métiers et
//! palette à gauche (S14.9), onglets de vues et filtres du plan au-dessus de la vue (S24.3, S24.21), panneau latéral (inspecteur et journal) à droite, barre de
//! commande sous la vue (S14.10), barre d'état en bas, vue plan au centre. Les panneaux sont
//! des webviews enfants posées à côté de la vue, jamais par-dessus (spike S00.7, condition 2).

/// Hauteur de la barre d'outils, en pixels logiques.
pub const TOOLBAR: f64 = 56.0;
/// Hauteur de la barre d'état.
pub const STATUS: f64 = 30.0;
/// Largeur du panneau latéral à partir d'une fenêtre de 1 280 px (S24.25/REQ-07) ; en dessous, il
/// se réduit avec la fenêtre jusqu'à [`SIDE_MIN`].
pub const SIDE: f64 = 400.0;
pub const SIDE_MIN: f64 = 320.0;
/// Hauteur de la barre de commande, bande sous la vue (S14.10).
pub const COMMANDBAR: f64 = 54.0;
/// Hauteur des bandes au-dessus de la vue : onglets de vues (S24.3), 44, et filtres du plan par
/// métier (S24.21), 42.
pub const VIEWS: f64 = 86.0;
/// Largeur du rail des métiers et de la palette du métier choisi (S14.9) à partir d'une fenêtre
/// de 1 440 px ; en dessous, elle se réduit avec la fenêtre jusqu'à [`RAIL_MIN`].
pub const RAIL: f64 = 288.0;
pub const RAIL_MIN: f64 = 220.0;

/// Agrandissement du texte pris en compte au plus.
pub const TEXT_MAX: f64 = 2.5;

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
    /// Hauteur (pixels logiques) du bandeau de mise à jour, au-dessus de la barre d'état (S25.8).
    notice: f64,
    /// Agrandissement du texte demandé au système (S14.14/REQ-06) : 1 par défaut.
    text: f64,
}

impl Layout {
    pub fn new(width: u32, height: u32, scale: f64) -> Self {
        Self {
            width: f64::from(width),
            height: f64::from(height),
            scale: if scale > 0.0 { scale } else { 1.0 },
            top: 0.0,
            band: 0.0,
            notice: 0.0,
            text: 1.0,
        }
    }

    /// Avec une barre de menus de `top` pixels logiques dans la fenêtre.
    pub fn with_top(mut self, top: f64) -> Self {
        self.top = top.max(0.0);
        self
    }

    /// Avec un texte agrandi `text` fois : les bandes et les panneaux suivent, pour ne couper
    /// aucun libellé (S14.14/REQ-06).
    pub fn with_text(mut self, text: f64) -> Self {
        self.text = if text.is_finite() {
            text.clamp(1.0, TEXT_MAX)
        } else {
            1.0
        };
        self
    }

    /// Avec un bandeau de mise à jour de `notice` pixels logiques au texte normal, sur toute la
    /// largeur. À appeler après [`Self::with_text`].
    pub fn with_notice(mut self, notice: f64) -> Self {
        self.notice = self.tall(notice.max(0.0));
        self
    }

    /// Avec un bandeau de `band` pixels logiques au texte normal, agrandi comme les autres
    /// bandes et pris sur la vue, au plus la moitié de sa hauteur. À appeler après
    /// [`Self::with_top`], [`Self::with_text`] et [`Self::with_notice`].
    pub fn with_band(mut self, band: f64) -> Self {
        let free = self.logical().1 - self.bars();
        self.band = self.tall(band).clamp(0.0, (free / 2.0).max(0.0));
        self
    }

    /// Hauteur des bandes fixes au-dessus et au-dessous de la vue.
    fn bars(&self) -> f64 {
        self.tall(TOOLBAR) + self.tall(VIEWS) + self.foot() + self.tall(COMMANDBAR)
    }

    /// Hauteur du bas de la fenêtre : barre d'état et bandeau de mise à jour.
    fn foot(&self) -> f64 {
        self.tall(STATUS) + self.notice
    }

    /// Hauteur d'une bande au texte agrandi.
    fn tall(&self, height: f64) -> f64 {
        height * self.text
    }

    /// Largeur d'un panneau au texte agrandi, bornée à une part de la fenêtre pour garder la vue.
    fn wide(&self, width: f64, share: f64) -> f64 {
        (width * self.text).min((self.width / self.scale * share).max(width))
    }

    /// Mêmes largeurs dans le navigateur : grille de `apps/web/src/Shell.svelte`.
    fn rail_width(&self) -> f64 {
        let w = self.width / self.scale;
        self.wide((w * 0.2).clamp(RAIL_MIN, RAIL), 0.3)
    }

    fn side_width(&self) -> f64 {
        let w = self.width / self.scale;
        self.wide((w * 0.3125).clamp(SIDE_MIN, SIDE), 0.35)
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
            self.rail_width(),
            self.tall(TOOLBAR) + self.tall(VIEWS),
            (w - self.side_width() - self.rail_width()).max(1.0),
            (h - self.bars() - self.band).max(1.0),
        ]
    }

    /// Onglets de vues et filtres du plan : bande au-dessus de la vue, de même largeur (S24.3).
    pub fn views(&self) -> [f64; 4] {
        let v = self.view();
        [v[0], self.tall(TOOLBAR), v[2], self.tall(VIEWS)]
    }

    /// Barre de commande et bandeau de proposition : bande sous la vue, de même largeur, hors de la surface de rendu
    /// (S14.10, ADR 0001 : pas de superposition).
    pub fn commandbar(&self) -> [f64; 4] {
        let v = self.view();
        [v[0], v[1] + v[3], v[2], self.tall(COMMANDBAR) + self.band]
    }

    /// Rail des métiers et palette, à gauche de la vue (S14.9).
    pub fn rail(&self) -> [f64; 4] {
        let (_, h) = self.logical();
        [
            0.0,
            self.tall(TOOLBAR),
            self.rail_width(),
            (h - self.tall(TOOLBAR) - self.foot()).max(1.0),
        ]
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
        [0.0, 0.0, w, self.tall(TOOLBAR)]
    }

    pub fn side(&self) -> [f64; 4] {
        let (w, h) = self.logical();
        [
            (w - self.side_width()).max(0.0),
            self.tall(TOOLBAR),
            self.side_width().min(w),
            (h - self.tall(TOOLBAR) - self.foot()).max(1.0),
        ]
    }

    pub fn status(&self) -> [f64; 4] {
        let (w, h) = self.logical();
        [0.0, (h - self.foot()).max(0.0), w, self.foot()]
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
        assert_eq!(l.view(), [256.0, 142.0, 624.0, 574.0]);
        assert_eq!(l.views(), [256.0, 56.0, 624.0, 86.0]);
        assert_eq!(l.view_px(), [512, 284, 1248, 1148]);
        assert_eq!(l.commandbar(), [256.0, 716.0, 624.0, 54.0]);
        assert_eq!(l.rail(), [0.0, 56.0, 256.0, 714.0]);
        assert_eq!(l.side(), [880.0, 56.0, 400.0, 714.0]);
        assert_eq!(l.status(), [0.0, 770.0, 1280.0, 30.0]);
        assert_eq!(l.in_view([522.0, 286.0]), Some([10.0, 2.0]));
        assert_eq!(l.in_view([522.0, 270.0]), None);
        assert_eq!(l.in_view([10.0, 300.0]), None);
        assert_eq!(l.in_view([1770.0, 300.0]), None);
        // Barre de menus GTK de 24 px : panneaux et vue en dessous.
        let l = Layout::new(1280, 800, 1.0).with_top(24.0);
        assert_eq!(l.view(), [256.0, 142.0, 624.0, 550.0]);
        assert_eq!(l.view_px(), [256, 166, 624, 550]);
        assert_eq!(l.commandbar(), [256.0, 692.0, 624.0, 54.0]);
        assert_eq!(l.status(), [0.0, 746.0, 1280.0, 30.0]);
        // Bandeau de proposition (S14.13) : pris sur la vue, jamais par-dessus.
        let b = l.with_band(190.0);
        assert_eq!(b.view(), [256.0, 142.0, 624.0, 360.0]);
        assert_eq!(b.commandbar(), [256.0, 502.0, 624.0, 244.0]);
        assert_eq!(b.status(), l.status());
        let small = Layout::new(720, 300, 1.0).with_band(190.0);
        assert_eq!(small.view()[3], 37.0);
    }

    /// Bandeau de mise à jour (S25.8) : au-dessus de la barre d'état, sous toutes les autres zones.
    #[test]
    fn s25_8_notice_sits_above_the_status_bar() {
        let l = Layout::new(1280, 800, 1.0);
        let n = l.with_notice(40.0);
        assert_eq!(n.status(), [0.0, 730.0, 1280.0, 70.0]);
        for (with, without) in [
            (n.view(), l.view()),
            (n.rail(), l.rail()),
            (n.side(), l.side()),
        ] {
            assert_eq!(with[3], without[3] - 40.0);
            assert_eq!(with[1], without[1]);
        }
        assert_eq!(n.commandbar()[1], l.commandbar()[1] - 40.0);
        assert_eq!(l.with_text(2.0).with_notice(40.0).status()[3], 140.0);
        assert_eq!(l.with_notice(0.0), l);
    }

    /// S24.25/REQ-07 : 400 px à droite dès 1 280 px ; plus étroit, la vue garde sa place.
    #[test]
    fn s24_25_side_panels_follow_the_window() {
        let widths = |w| {
            let l = Layout::new(w, 800, 1.0);
            [l.rail()[2], l.view()[2], l.side()[2]]
        };
        assert_eq!(widths(720), [220.0, 180.0, 320.0]);
        assert_eq!(widths(1280), [256.0, 624.0, 400.0]);
        assert_eq!(widths(1440), [288.0, 752.0, 400.0]);
        assert_eq!(widths(1920), [288.0, 1232.0, 400.0]);
    }

    #[test]
    fn enlarged_text_grows_bars_and_keeps_the_view() {
        let l = Layout::new(1280, 800, 1.0).with_text(2.0);
        assert_eq!(l.toolbar()[3], 112.0);
        assert_eq!(l.status(), [0.0, 740.0, 1280.0, 60.0]);
        assert_eq!(l.rail()[2], 384.0);
        assert_eq!(l.side()[2], 448.0);
        assert_eq!(l.view(), [384.0, 284.0, 448.0, 348.0]);
        // Le bandeau de proposition grandit aussi, sans prendre plus de la moitié de la vue.
        assert_eq!(l.with_band(50.0).view()[3], 248.0);
        assert_eq!(l.with_band(190.0).view()[3], 174.0);
        // Valeurs absurdes : bornées.
        let same = Layout::new(1280, 800, 1.0);
        assert_eq!(same.with_text(f64::NAN), same);
        assert_eq!(same.with_text(0.5), same);
    }
}
