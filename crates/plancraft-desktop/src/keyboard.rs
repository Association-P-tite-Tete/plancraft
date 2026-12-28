//! Vue plan au clavier seul (S14.14/REQ-01) : les flèches déplacent un repère d'un pas de grille
//! (un dixième de pas avec Maj), Espace clique à cet endroit. Le repère passe par les mêmes
//! évènements que la souris ([`Desktop::pointer`]) : accrochages, aperçus et outils ne font pas
//! la différence. Avec une sélection et l'outil Sélection, les flèches gardent leur rôle : elles
//! déplacent les éléments choisis, s'ils se déplacent.

use crate::selection::Overlaid;
use crate::{palette, Desktop, Pointer, Tool, UiError};

/// Demi-longueur du repère, en pixels.
const CROSS_PX: f64 = 14.0;
/// Marge gardée entre le repère et le bord de la vue, en pixels : au-delà, la vue glisse.
const MARGIN_PX: f64 = 24.0;
/// Préfixe d'une flèche tapée avec Maj.
pub(crate) const FINE: &str = "Shift+";

/// Raccourci à plusieurs touches ou touche de fonction libre (F9 et F10 règlent la grille et les
/// angles).
pub(crate) fn is_combo(key: &str) -> bool {
    let bare = key.strip_prefix(FINE).unwrap_or(key);
    key.starts_with("CmdOrCtrl+")
        || bare
            .strip_prefix('F')
            .is_some_and(|n| n.parse::<u8>().is_ok_and(|n| n != 9 && n != 10))
}

impl Desktop {
    /// Touche du repère clavier ; faux si elle ne le concerne pas.
    pub(crate) fn keyboard_key(&mut self, key: &str) -> Result<bool, UiError> {
        if self.doc.is_none() || self.drag.is_some() || !self.sheet_state().is_null() {
            return Ok(false);
        }
        let (name, fine) = match key.strip_prefix(FINE) {
            Some(k) => (k, true),
            None => (key, false),
        };
        let (dx, dy) = match name {
            "ArrowLeft" => (-1.0, 0.0),
            "ArrowRight" => (1.0, 0.0),
            "ArrowUp" => (0.0, 1.0),
            "ArrowDown" => (0.0, -1.0),
            // Avec l'outil Sélection, Échap retire d'abord le repère et garde la sélection.
            "Escape" if self.keyboard_cursor.is_some() && matches!(self.tool, Tool::Select) => {
                self.hide_keyboard_cursor();
                return Ok(true);
            }
            // L'espace d'une saisie en cours (« 1,2 m ») reste un caractère.
            " " if self.keyboard_cursor.is_some() && !self.typing() => {
                return self.keyboard_click().map(|_| true);
            }
            _ => return Ok(false),
        };
        // Des éléments choisis : les flèches les déplacent (S14.4, S24.17). Une pièce ou une cote ne
        // se déplace pas : le repère garde alors les flèches.
        if matches!(self.tool, Tool::Select) && self.keyboard_cursor.is_none() {
            let ids = self.selected_ids();
            let moves = |p: &_| !plancraft_commands::edit_move::movable(p, &ids).is_empty();
            if self.project_of_doc(moves).unwrap_or(false) {
                return Ok(false);
            }
        }
        let step = self
            .project_of_doc(|p| p.snap.grid_mm)
            .unwrap_or(plancraft_model::snap::DEFAULT_GRID_MM)
            * if fine { 0.1 } else { 1.0 };
        let from = match self.keyboard_cursor {
            Some(p) => p,
            None => self.keyboard_start(step),
        };
        // Le premier appui montre le repère, les suivants le déplacent.
        let to = if self.keyboard_cursor.is_some() {
            [from[0] + dx * step, from[1] + dy * step]
        } else {
            from
        };
        self.keyboard_cursor = Some(to);
        self.keep_in_view(to)?;
        if let Some(px) = self.to_screen(to) {
            self.pointer_at(Pointer::Move(px))?;
        }
        Ok(true)
    }

    /// Clic au repère : point de l'outil, ou élément sous le repère choisi.
    fn keyboard_click(&mut self) -> Result<(), UiError> {
        let Some(px) = self.keyboard_cursor.and_then(|p| self.to_screen(p)) else {
            return Ok(());
        };
        self.pointer_at(Pointer::Click(px))
    }

    /// Départ du repère : le pointeur s'il est dans la vue, sinon le centre, sur la grille.
    fn keyboard_start(&self, step: f64) -> [f64; 2] {
        let [w, h] = self.viewport.map(f64::from);
        let inside = |p: &[f64; 2]| {
            self.to_screen(*p)
                .is_some_and(|q| q[0] >= 0.0 && q[1] >= 0.0 && q[0] <= w && q[1] <= h)
        };
        self.cursor
            .filter(inside)
            .or_else(|| self.to_world([w / 2.0, h / 2.0]))
            .unwrap_or([0.0, 0.0])
            .map(|v| (v / step).round() * step)
    }

    /// Fait glisser la vue pour garder `world` à l'écran.
    fn keep_in_view(&mut self, world: [f64; 2]) -> Result<(), UiError> {
        let Some(px) = self.to_screen(world) else {
            return Ok(());
        };
        let [w, h] = self.viewport.map(f64::from);
        let shift = |v: f64, size: f64| {
            let m = MARGIN_PX.min(size / 4.0);
            if v < m || v > size - m {
                size / 2.0 - v
            } else {
                0.0
            }
        };
        let (dx, dy) = (shift(px[0], w), shift(px[1], h));
        if dx != 0.0 || dy != 0.0 {
            self.pan_px(dx, dy)?;
        }
        Ok(())
    }

    /// Une longueur est en cours de saisie.
    fn typing(&self) -> bool {
        match &self.tool {
            Tool::Gesture(t) => !t.typed().is_empty(),
            Tool::Wall(t) => !t.typed().is_empty(),
            _ => self.drag.as_ref().is_some_and(|d| !d.typed().is_empty()),
        }
    }

    /// Raccourci d'un outil (S14.9/REQ-04, S25.3) : celui que montre la palette dans le mode courant,
    /// une lettre, une touche de fonction ou Ctrl (Cmd) avec une touche. Un geste commencé, une valeur tapée ou une touche qui a
    /// déjà un sens pour l'outil ou la sélection le font taire.
    pub(crate) fn tool_shortcut(&mut self, key: &str) -> Result<bool, UiError> {
        let mut chars = key.chars();
        let letter = chars.next().filter(|_| chars.next().is_none());
        if letter.is_some_and(|c| !c.is_alphabetic() || self.key_taken(c))
            || self.doc.is_none()
            || !self.sheet_state().is_null()
            || self.gesture_started()
        {
            return Ok(false);
        }
        let mode = self.mode();
        let Some(id) = palette::by_shortcut(&self.registry, &self.keymap, mode, key) else {
            return Ok(false);
        };
        self.set_tool(&id).map(|_| true)
    }

    /// Un point est posé, une valeur tapée ou un rectangle de sélection en cours.
    fn gesture_started(&self) -> bool {
        self.typing()
            || self.marquee.is_some()
            || match &self.tool {
                Tool::Wall(t) => !t.points().is_empty(),
                Tool::Gesture(t) => !t.points().is_empty(),
                Tool::Annotate(t) => !t.points().is_empty() || t.asking().is_some(),
                Tool::Link(t) => !t.is_empty(),
                Tool::Sketch(t) => t.started(),
                Tool::Select | Tool::Place(_) | Tool::Apply(_) => false,
            }
    }

    /// La lettre a déjà un sens : F et G d'une porte ou d'une fenêtre (S24.4), R d'un objet ou
    /// d'un sanitaire posé et de la sélection (S14.4, S24.9, S24.17).
    fn key_taken(&self, c: char) -> bool {
        match c.to_ascii_lowercase() {
            'f' | 'g' => {
                matches!(&self.tool, Tool::Gesture(t) if crate::openings::has_leaf(t.command))
            }
            'r' => match &self.tool {
                Tool::Place(_) => true,
                Tool::Gesture(t) => t.command == crate::plumb_ui::FIXTURE,
                Tool::Select => !self.selected_ids().is_empty(),
                _ => false,
            },
            _ => false,
        }
    }

    /// Le pointeur de la souris reprend la main : le repère disparaît.
    pub fn hide_keyboard_cursor(&mut self) {
        self.keyboard_cursor = None;
    }

    /// Repère clavier, en mm dans le plan.
    pub fn keyboard_cursor(&self) -> Option<[f64; 2]> {
        self.keyboard_cursor
    }

    /// Croix du repère, par-dessus la vue.
    pub(crate) fn keyboard_overlay(&self, px_per_mm: f64) -> Option<Overlaid> {
        let [x, y] = self.keyboard_cursor?;
        let r = CROSS_PX / px_per_mm.max(1e-9);
        Some(Overlaid {
            strokes: vec![vec![[x - r, y], [x + r, y]], vec![[x, y - r], [x, y + r]]],
            width: 2.0,
            rgba: plancraft_render::interactive::selection_rgba(),
        })
    }
}
