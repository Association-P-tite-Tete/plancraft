//! Faux plafonds et coffrages (S04.6) : contour couvert, plafond porteur, hauteur sous plafond,
//! bandes en plan et altitudes des coffrages.
//!
//! Le **plafond porteur** en un point est le plafond de la pièce qui le contient (rampants
//! compris, S04.4), sinon la hauteur sous plafond du niveau. Un faux plafond abaisse la hauteur
//! sous plafond de la zone qu'il couvre (REQ-02). Un coffrage pend sous le plafond porteur, de
//! la hauteur de sa section.

use plancraft_model::{clear_height, Boxing, DropCeiling, Level, Project};

use crate::ceiling::{contains, height_at};
use crate::rooms::Region;
use crate::Point;

/// Contour couvert : celui de la pièce suivie si elle existe encore, sinon le contour enregistré.
pub fn polygon_of<'a>(level: &'a Level, d: &'a DropCeiling) -> &'a Region {
    d.room_id
        .and_then(|id| level.rooms.iter().find(|r| r.id == id))
        .map_or(&d.polygon, |r| &r.polygon)
}

/// Plafond porteur au point `q` (mm au-dessus du plancher fini) : plafond de la pièce, sinon la
/// hauteur sous plafond du niveau.
pub fn structural_at(p: &Project, level: &Level, q: Point) -> f64 {
    let flat = clear_height(level, &p.levels);
    level
        .rooms
        .iter()
        .find(|r| contains(&r.polygon, q))
        .map_or(flat, |r| height_at(r.ceiling.as_ref(), flat, q))
}

/// Hauteur sous plafond au point `q` : plafond porteur, abaissé par un faux plafond qui couvre le
/// point (REQ-02).
pub fn clear_height_at(p: &Project, level: &Level, q: Point) -> f64 {
    let h = structural_at(p, level, q);
    level
        .drop_ceilings
        .iter()
        .filter(|d| contains(polygon_of(level, d), q))
        .map(|d| d.height)
        .fold(h, f64::min)
}

/// Faux plafonds plus bas que `t` : leur zone, à ajouter à la zone sous le seuil d'une pièce.
pub fn low_zones(level: &Level, t: f64) -> Vec<Region> {
    level
        .drop_ceilings
        .iter()
        .filter(|d| d.height < t)
        .map(|d| polygon_of(level, d).clone())
        .collect()
}

/// Rectangles en plan d'un coffrage, un par segment du tracé (sens trigonométrique).
pub fn boxing_bands(b: &Boxing) -> Vec<Vec<Point>> {
    let [o1, o2] = b.band();
    b.points
        .windows(2)
        .filter_map(|w| {
            let (a, c) = (w[0], w[1]);
            let len = (c[0] - a[0]).hypot(c[1] - a[1]);
            if len < 1e-9 {
                return None;
            }
            let d = [(c[0] - a[0]) / len, (c[1] - a[1]) / len];
            let n = [-d[1], d[0]];
            let at = |p: Point, o: f64| [p[0] + n[0] * o, p[1] + n[1] * o];
            Some(vec![at(a, o1), at(c, o1), at(c, o2), at(a, o2)])
        })
        .collect()
}

/// Altitudes `[bas, haut]` d'un coffrage au-dessus du plancher fini : sous le plafond porteur le
/// plus bas le long du tracé.
pub fn boxing_z(p: &Project, level: &Level, b: &Boxing) -> [f64; 2] {
    let mut top = f64::INFINITY;
    for band in boxing_bands(b) {
        for q in band {
            top = top.min(structural_at(p, level, q));
        }
    }
    if !top.is_finite() {
        top = clear_height(level, &p.levels);
    }
    [(top - b.height).max(0.0), top]
}
