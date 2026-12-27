//! Murs qui suivent la toiture (S03.10) : haut du mur découpé par la sous-face des pans, ou
//! élevé jusqu'à elle, le long du tracé du mur.
//!
//! Le contour est donné dans le plan du mur, `[t, z]` : `t` le long du tracé depuis son départ,
//! `z` altitude absolue. Là où aucun pan ne couvre le tracé, le mur garde sa hauteur propre.

use plancraft_model::{Level, Wall};

use crate::roof::RoofGeometry;
use crate::{signed_area, Point};

const EPS: f64 = 1e-6;

/// Intervalle `[t0, t1]` de `t ∈ [0, 1]` où le segment `a → b` traverse le polygone convexe.
fn clip(a: Point, b: Point, poly: &[Point]) -> Option<[f64; 2]> {
    let n = poly.len();
    if n < 3 {
        return None;
    }
    let ccw = signed_area(poly) > 0.0;
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    let d = [b[0] - a[0], b[1] - a[1]];
    for k in 0..n {
        let (p, q) = (poly[k], poly[(k + 1) % n]);
        let e = [q[0] - p[0], q[1] - p[1]];
        // Intérieur : à gauche d'un côté pour un contour trigonométrique.
        let s = if ccw { 1.0 } else { -1.0 };
        let f = |x: Point| s * (e[0] * (x[1] - p[1]) - e[1] * (x[0] - p[0]));
        let fa = f(a);
        let fd = s * (e[0] * d[1] - e[1] * d[0]);
        if fd.abs() < 1e-12 {
            if fa < -EPS {
                return None;
            }
            continue;
        }
        let t = -fa / fd;
        if fd > 0.0 {
            t0 = t0.max(t);
        } else {
            t1 = t1.min(t);
        }
    }
    (t1 - t0 > 1e-9).then_some([t0, t1])
}

/// Mur couvert par la toiture : au moins un morceau de pan au-dessus de son tracé.
pub fn covered(wall: &Wall, roof: &RoofGeometry) -> bool {
    roof.surface
        .iter()
        .any(|f| clip(wall.start, wall.end, &f.plan()).is_some())
}

/// Haut du mur à l'abscisse `t` (mm le long du tracé) : sous-face du pan qui le couvre, sinon
/// haut propre du mur.
pub fn top_at(level: &Level, wall: &Wall, roof: &RoofGeometry, t: f64) -> f64 {
    let len = wall.length().max(EPS);
    let u = (t / len).clamp(0.0, 1.0);
    let q = [
        wall.start[0] + (wall.end[0] - wall.start[0]) * u,
        wall.start[1] + (wall.end[1] - wall.start[1]) * u,
    ];
    roof.underside_at(q)
        .unwrap_or(level.elevation + wall.height)
}

/// Contour du mur attaché `[t, z]`, sens trigonométrique : pied au plancher du niveau, haut
/// suivant la sous-face (REQ-01, REQ-02).
pub fn outline(level: &Level, wall: &Wall, roof: &RoofGeometry) -> Vec<Point> {
    let len = wall.length();
    let mut ts = vec![0.0, len];
    for f in &roof.surface {
        let plan = f.plan();
        if let Some([t0, t1]) = clip(wall.start, wall.end, &plan) {
            ts.extend([t0 * len, t1 * len]);
        }
        // Sommets des morceaux sur le tracé (faîtage, arêtier traversés).
        for v in &plan {
            let d = [wall.end[0] - wall.start[0], wall.end[1] - wall.start[1]];
            let w = [v[0] - wall.start[0], v[1] - wall.start[1]];
            let t = (w[0] * d[0] + w[1] * d[1]) / (len * len).max(EPS);
            let off = (d[0] * w[1] - d[1] * w[0]) / len.max(EPS);
            if off.abs() < 1e-3 && t > 0.0 && t < 1.0 {
                ts.push(t * len);
            }
        }
    }
    ts.sort_by(f64::total_cmp);
    ts.dedup_by(|x, y| (*x - *y).abs() < 1e-3);
    let bottom = level.elevation;
    let mut top: Vec<Point> = Vec::new();
    for &t in &ts {
        // Valeurs à gauche et à droite : un bord de pan peut faire un saut.
        for s in [t - 1e-3, t + 1e-3] {
            if (0.0..=len).contains(&s) || (s < 0.0 && t == 0.0) || (s > len && t == len) {
                let z = top_at(level, wall, roof, s.clamp(0.0, len));
                let p = [t, z];
                if top
                    .last()
                    .is_none_or(|l| (l[0] - p[0]).abs() > EPS || (l[1] - p[1]).abs() > EPS)
                {
                    top.push(p);
                }
            }
        }
    }
    let mut ring = vec![[0.0, bottom], [len, bottom]];
    ring.extend(top.into_iter().rev());
    ring
}

/// Surface du contour en mm².
pub fn area(outline: &[Point]) -> f64 {
    signed_area(outline).abs()
}

/// Partie du contour au-dessus du haut propre du mur (pignon ou refend élevé jusqu'au rampant),
/// en morceaux `[t, z]` ; vide si le mur ne monte nulle part au-dessus.
pub fn above(level: &Level, wall: &Wall, outline: &[Point]) -> Vec<Vec<Point>> {
    let h = level.elevation + wall.height;
    // Haut du contour, de t = 0 à t = len.
    let mut top: Vec<Point> = outline[2..].iter().rev().copied().collect();
    top.dedup_by(|x, y| (x[0] - y[0]).abs() < EPS && (x[1] - y[1]).abs() < EPS);
    let mut out = Vec::new();
    let mut cur: Vec<Point> = Vec::new();
    for w in top.windows(2) {
        let (a, b) = (w[0], w[1]);
        let (ua, ub) = (a[1] > h + EPS, b[1] > h + EPS);
        let cross = |a: Point, b: Point| {
            let k = (h - a[1]) / (b[1] - a[1]);
            [a[0] + (b[0] - a[0]) * k, h]
        };
        if ua && cur.is_empty() {
            cur.push([a[0], h]);
            cur.push(a);
        } else if !ua && ub {
            cur.push(cross(a, b));
        }
        if ub {
            cur.push(b);
        } else if ua {
            cur.push(cross(a, b));
            close(&mut cur, h, &mut out);
        }
    }
    if let Some(l) = cur.last().copied() {
        cur.push([l[0], h]);
        close(&mut cur, h, &mut out);
    }
    out
}

fn close(cur: &mut Vec<Point>, _h: f64, out: &mut Vec<Vec<Point>>) {
    let mut ring = std::mem::take(cur);
    ring.dedup_by(|x, y| (x[0] - y[0]).abs() < EPS && (x[1] - y[1]).abs() < EPS);
    if ring.len() >= 3 && signed_area(&ring).abs() > 1.0 {
        if signed_area(&ring) < 0.0 {
            ring.reverse();
        }
        out.push(ring);
    }
}
