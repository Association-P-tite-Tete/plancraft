//! Aperçu coté d'une ouverture pendant la pose (S24.4/REQ-02, REQ-05) : contour de la baie dans
//! l'épaisseur du mur, arc de débattement en tireté, et les deux distances aux extrémités du
//! mur, tracés par-dessus la vue dans la couleur du métier, ou dans la couleur d'erreur quand la
//! baie ne tient pas.

use crate::scene::Point;
use crate::text::{self, Align};

/// Ouverture proposée sur un mur, en mm.
#[derive(Debug, Clone, PartialEq)]
pub struct OpeningPreview {
    /// Départ et fin de la ligne tracée du mur.
    pub start: Point,
    pub end: Point,
    /// Épaisseur montrée (mm), centrée sur la ligne tracée.
    pub thickness: f64,
    /// Bord de la baie depuis le départ du mur.
    pub offset: f64,
    pub width: f64,
    /// Vantail : face d'ouverture (`true` : à gauche du tracé) et paumelles côté départ ; `None`
    /// pour une ouverture libre ou une niche.
    pub leaf: Option<(bool, bool)>,
    /// La pose serait refusée.
    pub error: bool,
}

/// Écart (mm) entre la ligne du mur et la ligne de cote, de chaque côté.
const DIM_GAP: f64 = 250.0;

impl OpeningPreview {
    fn length(&self) -> f64 {
        (self.end[0] - self.start[0]).hypot(self.end[1] - self.start[1])
    }

    fn frame(&self) -> (Point, Point) {
        let len = self.length().max(1e-9);
        let u = [
            (self.end[0] - self.start[0]) / len,
            (self.end[1] - self.start[1]) / len,
        ];
        (u, [-u[1], u[0]])
    }

    /// Point à `t` mm le long du mur et `n` mm à sa gauche.
    pub fn at(&self, t: f64, n: f64) -> Point {
        let (u, l) = self.frame();
        [
            self.start[0] + u[0] * t + l[0] * n,
            self.start[1] + u[1] * t + l[1] * n,
        ]
    }

    /// Distances de la baie au départ et à la fin du mur (REQ-02).
    pub fn distances(&self) -> [f64; 2] {
        [self.offset, self.length() - self.offset - self.width]
    }

    /// Contour fermé de la baie dans l'épaisseur du mur.
    pub fn outline(&self) -> Vec<Point> {
        let h = self.thickness / 2.0;
        let (a, b) = (self.offset, self.offset + self.width);
        vec![
            self.at(a, -h),
            self.at(b, -h),
            self.at(b, h),
            self.at(a, h),
            self.at(a, -h),
        ]
    }

    /// Arc de débattement du vantail, en tirets (quart de cercle du côté d'ouverture).
    pub fn swing(&self) -> Vec<Vec<Point>> {
        let Some((left, hinge_start)) = self.leaf else {
            return Vec::new();
        };
        let s = if left { 1.0 } else { -1.0 };
        let face = s * self.thickness / 2.0;
        let (pivot, dir) = if hinge_start {
            (self.offset, 1.0)
        } else {
            (self.offset + self.width, -1.0)
        };
        let r = self.width;
        let steps = 24;
        let pts: Vec<Point> = (0..=steps)
            .map(|i| {
                let a = std::f64::consts::FRAC_PI_2 * i as f64 / steps as f64;
                self.at(pivot + dir * r * a.cos(), face + s * r * a.sin())
            })
            .collect();
        // Un segment sur deux : tireté.
        let mut out: Vec<Vec<Point>> = pts.windows(2).step_by(2).map(|w| w.to_vec()).collect();
        out.push(vec![self.at(pivot, face), self.at(pivot, face + s * r)]);
        out
    }

    /// Lignes de cote : départ du mur → baie, baie → fin du mur, côté droit du tracé, avec la
    /// position de leur texte.
    pub fn dimensions(&self) -> [([Point; 2], Point, f64); 2] {
        let n = -(self.thickness / 2.0 + DIM_GAP);
        let len = self.length();
        let [d0, d1] = self.distances();
        let b = self.offset + self.width;
        [
            (
                [self.at(0.0, n), self.at(self.offset, n)],
                self.at(self.offset / 2.0, n - DIM_GAP / 2.0),
                d0,
            ),
            (
                [self.at(b, n), self.at(len, n)],
                self.at((b + len) / 2.0, n - DIM_GAP / 2.0),
                d1,
            ),
        ]
    }

    /// Tous les traits à dessiner, en mm, et les textes `labels` des deux cotes posés à
    /// `text_h` mm de haut.
    pub fn strokes(&self, labels: &[String; 2], text_h: f64) -> Vec<Vec<Point>> {
        let mut out = vec![self.outline()];
        out.extend(self.swing());
        for ((line, at, _), label) in self.dimensions().iter().zip(labels) {
            out.push(line.to_vec());
            // Petits traits d'attache aux deux bouts.
            for p in line {
                out.push(vec![
                    [p[0] - text_h / 3.0, p[1] - text_h / 3.0],
                    [p[0] + text_h / 3.0, p[1] + text_h / 3.0],
                ]);
            }
            out.extend(text::strokes(label, *at, text_h, Align::Center));
        }
        out
    }
}

/// Couleur de l'aperçu : métier Ouvertures, ou jeton `warn` si la pose est impossible.
pub fn rgba(error: bool) -> [u8; 4] {
    let token = if error { "warn" } else { "trade.openings" };
    plancraft_commands::theme::rgba(token, plancraft_commands::theme::Resolved::Light)
        .expect("jeton de couleur")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distances_aux_extremites() {
        let p = OpeningPreview {
            start: [0.0, 0.0],
            end: [4000.0, 0.0],
            thickness: 200.0,
            offset: 785.0,
            width: 830.0,
            leaf: Some((true, true)),
            error: false,
        };
        assert_eq!(p.distances(), [785.0, 2385.0]);
        assert_eq!(p.outline()[0], [785.0, -100.0]);
        // Arc à gauche du tracé : vers les y positifs.
        assert!(p.swing().iter().flatten().all(|q| q[1] >= 100.0 - 1e-9));
    }
}
