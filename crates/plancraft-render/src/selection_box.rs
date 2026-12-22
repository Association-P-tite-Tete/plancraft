//! Rectangle de sélection (S24.17/REQ-01, REQ-02) : tiré de gauche à droite il choisit ce qu'il
//! contient (trait plein), de droite à gauche ce qu'il touche (trait tireté).

use plancraft_geom::rect;
use plancraft_model::ProjectId;

use crate::scene::{Point, Scene, Shape};

/// Tiret et intervalle du trait, en pixels.
const DASH_PX: [f64; 2] = [8.0, 5.0];

/// Rectangle tiré du point `from` au point `to`, en mm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SelectionBox {
    pub from: Point,
    pub to: Point,
}

impl SelectionBox {
    /// Tiré de droite à gauche : choisit les éléments touchés.
    pub fn crossing(&self) -> bool {
        self.to[0] < self.from[0]
    }

    /// Traits du rectangle, en mm, pour une échelle de `px_per_mm`.
    pub fn strokes(&self, px_per_mm: f64) -> Vec<Vec<Point>> {
        let [x0, y0, x1, y1] = rect::from_corners(self.from, self.to);
        let ring = [[x0, y0], [x1, y0], [x1, y1], [x0, y1], [x0, y0]];
        if !self.crossing() {
            return vec![ring.to_vec()];
        }
        let k = px_per_mm.max(1e-9);
        let (dash, gap) = (DASH_PX[0] / k, DASH_PX[1] / k);
        let mut out = Vec::new();
        for e in ring.windows(2) {
            let len = (e[1][0] - e[0][0]).hypot(e[1][1] - e[0][1]);
            let at = |d: f64| {
                let t = (d / len).min(1.0);
                [
                    e[0][0] + t * (e[1][0] - e[0][0]),
                    e[0][1] + t * (e[1][1] - e[0][1]),
                ]
            };
            let mut d = 0.0;
            while len > 0.0 && d < len {
                out.push(vec![at(d), at(d + dash)]);
                d += dash + gap;
            }
        }
        out
    }

    /// Objets du niveau `level` choisis par le rectangle, dans l'ordre de dessin : tous leurs
    /// tracés dedans, ou un seul touché. Un tracé sans objet ne compte pas.
    pub fn pick(&self, scene: &Scene, level: Option<ProjectId>) -> Vec<ProjectId> {
        let r = rect::from_corners(self.from, self.to);
        let mut order: Vec<ProjectId> = Vec::new();
        let mut chosen: std::collections::BTreeMap<ProjectId, bool> = Default::default();
        for it in &scene.items {
            if it.object_id.is_nil() || Some(it.level_id) != level || it.text.is_some() {
                continue;
            }
            let pts = it.shape.points();
            let hit = if self.crossing() {
                rect::touches(&r, pts, matches!(it.shape, Shape::Polygon(_)))
            } else {
                rect::contains(&r, pts)
            };
            match chosen.get_mut(&it.object_id) {
                Some(c) if self.crossing() => *c |= hit,
                Some(c) => *c &= hit,
                None => {
                    order.push(it.object_id);
                    chosen.insert(it.object_id, hit);
                }
            }
        }
        order.retain(|id| chosen[id]);
        order
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plein_ou_tirete() {
        let b = SelectionBox {
            from: [0.0, 0.0],
            to: [100.0, 50.0],
        };
        assert!(!b.crossing());
        assert_eq!(b.strokes(1.0).len(), 1);
        let b = SelectionBox {
            from: [100.0, 0.0],
            to: [0.0, 50.0],
        };
        assert!(b.crossing());
        assert!(b.strokes(1.0).len() > 10);
    }
}
