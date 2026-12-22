//! Faux aplombs des murs anciens (S03.7/REQ-04) : déplacement horizontal d'un point du corps
//! d'un mur selon sa hauteur, pour incliner ses faces en 3D et en coupe.

use plancraft_model::{Wall, WallSide, WallType};

use crate::{dot, sub, Point};

/// Le mur a un fruit sur au moins une face.
pub fn has_batter(w: &Wall) -> bool {
    w.batter(WallSide::Left) != 0.0 || w.batter(WallSide::Right) != 0.0
}

/// Normale gauche unitaire du tracé.
pub fn normal(w: &Wall) -> Point {
    let len = w.length().max(f64::MIN_POSITIVE);
    let d = [(w.end[0] - w.start[0]) / len, (w.end[1] - w.start[1]) / len];
    [-d[1], d[0]]
}

/// Déplacement le long de la normale gauche du point `p` du corps du mur, à la hauteur `z` mm
/// au-dessus de son pied : nul au pied, le fruit de chaque face en tête, interpolé dans
/// l'épaisseur. Un fruit positif rentre la face vers l'intérieur du mur.
pub fn shift(w: &Wall, types: &[WallType], p: Point, z: f64) -> f64 {
    if !has_batter(w) || w.height <= 0.0 {
        return 0.0;
    }
    let n = normal(w);
    let len = w.length().max(f64::MIN_POSITIVE);
    let d = [n[1], -n[0]];
    let rel = sub(p, w.start);
    let t = (dot(rel, d) / len).clamp(0.0, 1.0);
    let o = dot(rel, n);
    let bands = w.bands(types);
    let k = 1.0 + (w.end_scale(types) - 1.0) * t;
    let (lo, hi) = (bands[0].lo * k, bands[bands.len() - 1].hi * k);
    let wgt = if hi - lo > 1e-9 {
        ((o - lo) / (hi - lo)).clamp(0.0, 1.0)
    } else {
        0.5
    };
    let f = (z / w.height).clamp(0.0, 1.0);
    let at_lo = w.batter(WallSide::Right);
    let at_hi = -w.batter(WallSide::Left);
    f * ((1.0 - wgt) * at_lo + wgt * at_hi)
}
