//! Candidats murs : paires de lignes parallèles à une distance d'épaisseur de mur (S13.1/REQ-02).
//!
//! Les lignes sont en mm du projet. Deux lignes parallèles dont l'écart est entre
//! [`WallParams::min_thickness`] et [`WallParams::max_thickness`] et qui se recouvrent le long
//! de leur axe donnent un candidat : axe au milieu, sur la partie commune, épaisseur = écart.
//! Les paires au plus long recouvrement passent d'abord ; une portion de ligne déjà prise par une
//! paire ne sert pas deux fois. Un trait seul très épais (mur dessiné d'un trait plein) est aussi un
//! candidat. Enfin, les extrémités voisines de deux candidats sécants sont prolongées ou
//! raccourcies jusqu'à l'intersection de leurs axes (angles et murs en T).
//!
//! C'est une aide : l'agent décide de ce qu'il trace.

use crate::lines::{Line, LineKind};
use crate::{add, cross, dist, dot, left, scale, sub, Point};

#[derive(Debug, Clone, Copy)]
pub struct WallParams {
    /// Épaisseur minimale d'un mur, en mm.
    pub min_thickness: f64,
    /// Épaisseur maximale d'un mur, en mm.
    pub max_thickness: f64,
    /// Écart d'angle maximal entre les deux faces, en degrés.
    pub angle_deg: f64,
    /// Recouvrement minimal des deux faces, en mm.
    pub min_overlap: f64,
    /// Épaisseur à partir de laquelle un trait seul est un mur, en mm.
    pub solid_stroke: f64,
}

impl Default for WallParams {
    fn default() -> Self {
        Self {
            min_thickness: 40.0,
            max_thickness: 700.0,
            angle_deg: 2.0,
            min_overlap: 200.0,
            solid_stroke: 100.0,
        }
    }
}

/// Mur probable.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallCandidate {
    /// Axe du mur, en mm du projet.
    pub axis: [Point; 2],
    /// Épaisseur estimée, en mm.
    pub thickness: f64,
    /// Confiance de 0 à 1.
    pub confidence: f64,
}

fn overlaps(claims: &[(f64, f64)], lo: f64, hi: f64) -> bool {
    let len = hi - lo;
    claims
        .iter()
        .any(|&(a, b)| (hi.min(b) - lo.max(a)) > 0.2 * len)
}

/// Candidats murs des lignes `lines` (mm du projet).
pub fn candidates(lines: &[Line], p: &WallParams) -> Vec<WallCandidate> {
    let sin_tol = p.angle_deg.to_radians().sin();
    let mut pairs = Vec::new();
    for i in 0..lines.len() {
        for j in (i + 1)..lines.len() {
            let (li, lj) = (&lines[i], &lines[j]);
            let (di, dj) = (li.dir(), lj.dir());
            if cross(di, dj).abs() > sin_tol {
                continue;
            }
            let n = left(di);
            let s = dot(sub(lj.mid(), li.a), n);
            if s.abs() < p.min_thickness || s.abs() > p.max_thickness {
                continue;
            }
            // Un bord a la matière (son côté sombre) vers l'autre face : deux bords se font face
            // par leur côté sombre, un trait est du côté sombre du bord (une ligne de cote
            // dessinée hors d'un mur poché ne forme pas de mur avec sa face).
            if li.dark.is_some_and(|k| dot(sub(lj.mid(), li.a), k) <= 0.0)
                || lj.dark.is_some_and(|k| dot(sub(li.mid(), lj.a), k) <= 0.0)
            {
                continue;
            }
            let (t1, t2) = {
                let (a, b) = (dot(sub(lj.a, li.a), di), dot(sub(lj.b, li.a), di));
                (a.min(b), a.max(b))
            };
            let (lo, hi) = (t1.max(0.0), t2.min(li.length()));
            if hi - lo < p.min_overlap {
                continue;
            }
            pairs.push((s.abs(), hi - lo, i, j, lo, hi, s));
        }
    }
    // Les plus longs recouvrements d'abord (faces complètes d'un mur), puis les plus serrés :
    // un trait intermédiaire (axe d'une fenêtre, ligne de cote) ne vole pas la face d'un mur.
    pairs.sort_by(|x, y| y.1.total_cmp(&x.1).then(x.0.total_cmp(&y.0)));
    let mut claims: Vec<Vec<(f64, f64)>> = vec![Vec::new(); lines.len()];
    let mut out = Vec::new();
    for (thickness, overlap, i, j, lo, hi, s) in pairs {
        let (li, lj) = (&lines[i], &lines[j]);
        let di = li.dir();
        // Intervalle commun sur l'axe de j.
        let (pj_lo, pj_hi) = {
            let pa = add(li.a, scale(di, lo));
            let pb = add(li.a, scale(di, hi));
            let dj = lj.dir();
            let (a, b) = (dot(sub(pa, lj.a), dj), dot(sub(pb, lj.a), dj));
            (a.min(b), a.max(b))
        };
        if overlaps(&claims[i], lo, hi) || overlaps(&claims[j], pj_lo, pj_hi) {
            continue;
        }
        claims[i].push((lo, hi));
        claims[j].push((pj_lo, pj_hi));
        let o = add(li.a, scale(left(di), s / 2.0));
        let ratio = overlap / li.length().min(lj.length()).max(1e-9);
        out.push(WallCandidate {
            axis: [add(o, scale(di, lo)), add(o, scale(di, hi))],
            thickness,
            // Un candidat court (moins d'un mètre) est moins sûr.
            confidence: (li.confidence.min(lj.confidence)
                * ratio.min(1.0)
                * (overlap / 1000.0).min(1.0))
            .clamp(0.0, 1.0),
        });
    }
    for l in lines {
        if l.kind == LineKind::Stroke
            && l.width >= p.solid_stroke
            && l.width <= p.max_thickness
            && l.length() >= p.min_overlap
        {
            out.push(WallCandidate {
                axis: [l.a, l.b],
                thickness: l.width,
                confidence: l.confidence * 0.8,
            });
        }
    }
    join_ends(&mut out);
    // Un raccord peut réduire un court candidat à presque rien.
    out.retain(|w| dist(w.axis[0], w.axis[1]) >= p.min_overlap / 2.0);
    out.sort_by(|x, y| y.confidence.total_cmp(&x.confidence));
    out
}

/// Intersection des droites `(a1, d1)` et `(a2, d2)`.
fn intersect(a1: Point, d1: Point, a2: Point, d2: Point) -> Option<Point> {
    let c = cross(d1, d2);
    if c.abs() < 1e-9 {
        return None;
    }
    let t = cross(sub(a2, a1), d2) / c;
    Some(add(a1, scale(d1, t)))
}

/// Distance de `q` au segment `[a, b]`.
fn seg_dist(q: Point, a: Point, b: Point) -> f64 {
    let d = sub(b, a);
    let l2 = dot(d, d);
    if l2 < 1e-12 {
        return dist(q, a);
    }
    let t = (dot(sub(q, a), d) / l2).clamp(0.0, 1.0);
    dist(q, add(a, scale(d, t)))
}

/// Prolonge ou raccourcit les extrémités voisines de candidats sécants jusqu'à l'intersection
/// de leurs axes.
fn join_ends(walls: &mut [WallCandidate]) {
    let n = walls.len();
    for i in 0..n {
        for j in 0..n {
            if i == j {
                continue;
            }
            let (wi, wj) = (walls[i], walls[j]);
            let di = crate::unit(sub(wi.axis[1], wi.axis[0]));
            let dj = crate::unit(sub(wj.axis[1], wj.axis[0]));
            // Murs franchement sécants seulement (plus de 20°).
            if cross(di, dj).abs() < 20f64.to_radians().sin() {
                continue;
            }
            let Some(x) = intersect(wi.axis[0], di, wj.axis[0], dj) else {
                continue;
            };
            let tol = wi.thickness.max(wj.thickness);
            // L'intersection doit toucher j (à une épaisseur près).
            if seg_dist(x, wj.axis[0], wj.axis[1]) > tol {
                continue;
            }
            for e in 0..2 {
                if dist(walls[i].axis[e], x) <= tol {
                    walls[i].axis[e] = x;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stroke(a: Point, b: Point) -> Line {
        Line {
            a,
            b,
            kind: LineKind::Stroke,
            width: 0.0,
            dark: None,
            confidence: 1.0,
        }
    }

    #[test]
    fn rectangle_de_murs() {
        // Rectangle extérieur 10 × 8 m, murs de 200.
        let lines = [
            stroke([0.0, 0.0], [10000.0, 0.0]),
            stroke([10000.0, 0.0], [10000.0, 8000.0]),
            stroke([10000.0, 8000.0], [0.0, 8000.0]),
            stroke([0.0, 8000.0], [0.0, 0.0]),
            stroke([200.0, 200.0], [9800.0, 200.0]),
            stroke([9800.0, 200.0], [9800.0, 7800.0]),
            stroke([9800.0, 7800.0], [200.0, 7800.0]),
            stroke([200.0, 7800.0], [200.0, 200.0]),
        ];
        let walls = candidates(&lines, &WallParams::default());
        assert_eq!(walls.len(), 4, "{walls:?}");
        for w in &walls {
            assert!((w.thickness - 200.0).abs() < 1e-6);
            for e in w.axis {
                let corner = [
                    [100.0, 100.0],
                    [9900.0, 100.0],
                    [9900.0, 7900.0],
                    [100.0, 7900.0],
                ];
                assert!(
                    corner.iter().any(|c| dist(*c, e) < 1e-6),
                    "extrémité {e:?} pas au coin d'axe"
                );
            }
        }
    }

    #[test]
    fn traits_trop_ecartes_ignores() {
        let lines = [
            stroke([0.0, 0.0], [5000.0, 0.0]),
            stroke([0.0, 3000.0], [5000.0, 3000.0]),
        ];
        assert!(candidates(&lines, &WallParams::default()).is_empty());
    }
}
