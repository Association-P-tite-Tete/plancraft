//! Calculs purs de l'édition des murs (S03.11) : droites, colinéarité, intersection et décalage
//! d'une chaîne de tracés. Longueurs en mm, angles en degrés.

use crate::{Point, TOLERANCE};

/// Écart angulaire toléré entre deux tracés « colinéaires » ou « parallèles », en degrés.
pub const ANGLE_TOLERANCE_DEG: f64 = 0.5;

/// Arrondi au 1/100 mm, pour des rejeux identiques.
pub fn round(v: f64) -> f64 {
    let r = (v * 100.0).round() / 100.0;
    if r == 0.0 {
        0.0
    } else {
        r
    }
}

/// Point arrondi au 1/100 mm.
pub fn round_point(p: Point) -> Point {
    [round(p[0]), round(p[1])]
}

fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn cross(a: Point, b: Point) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

fn norm(a: Point) -> f64 {
    a[0].hypot(a[1])
}

/// Vecteur unitaire de `a` vers `b` (nul si les points sont confondus).
pub fn direction(a: Point, b: Point) -> Point {
    let d = sub(b, a);
    let l = norm(d);
    if l > 0.0 {
        [d[0] / l, d[1] / l]
    } else {
        [0.0, 0.0]
    }
}

/// Normale à droite du sens `a → b`.
pub fn right_normal(a: Point, b: Point) -> Point {
    let u = direction(a, b);
    [u[1], -u[0]]
}

/// Distance le long de `a → b` de la projection de `p`, depuis `a`.
pub fn along(p: Point, a: Point, b: Point) -> f64 {
    dot(sub(p, a), direction(a, b))
}

/// Point à la distance `s` de `a` sur la droite `a → b`.
pub fn at(a: Point, b: Point, s: f64) -> Point {
    let u = direction(a, b);
    [a[0] + s * u[0], a[1] + s * u[1]]
}

/// Distance de `p` à la droite `(a, b)`.
pub fn line_distance(p: Point, a: Point, b: Point) -> f64 {
    cross(direction(a, b), sub(p, a)).abs()
}

/// Distance de `p` au segment `[a, b]`.
pub fn segment_distance(p: Point, a: Point, b: Point) -> f64 {
    let l = norm(sub(b, a));
    let t = if l > 0.0 {
        along(p, a, b).clamp(0.0, l)
    } else {
        0.0
    };
    norm(sub(p, at(a, b, t)))
}

/// Angle entre les droites `(a1, a2)` et `(b1, b2)`, sans orientation, en degrés (0 à 90).
pub fn line_angle_deg(a1: Point, a2: Point, b1: Point, b2: Point) -> f64 {
    let (u, v) = (direction(a1, a2), direction(b1, b2));
    cross(u, v).abs().atan2(dot(u, v).abs()).to_degrees()
}

/// Vrai si les deux tracés sont sur une même droite, à 0,5° et 1 mm près (leur sens ne compte
/// pas).
pub fn collinear(a1: Point, a2: Point, b1: Point, b2: Point) -> bool {
    line_angle_deg(a1, a2, b1, b2) <= ANGLE_TOLERANCE_DEG
        && line_distance(b1, a1, a2) <= TOLERANCE
        && line_distance(b2, a1, a2) <= TOLERANCE
}

/// Intersection des droites `(a1, a2)` et `(b1, b2)` ; `None` si elles sont parallèles à 0,5°
/// près.
pub fn line_intersection(a1: Point, a2: Point, b1: Point, b2: Point) -> Option<Point> {
    if line_angle_deg(a1, a2, b1, b2) <= ANGLE_TOLERANCE_DEG {
        return None;
    }
    let (r, s) = (sub(a2, a1), sub(b2, b1));
    let t = cross(sub(b1, a1), s) / cross(r, s);
    Some([a1[0] + t * r[0], a1[1] + t * r[1]])
}

/// Sommets d'une chaîne de tracés décalée de `distance` vers la droite du sens de parcours.
/// `points` : N sommets (N−1 tracés, ou N tracés si `closed`). Un sommet intérieur est
/// l'intersection des deux tracés décalés qui s'y rejoignent ; un sommet d'extrémité, ou entre
/// deux tracés alignés, est simplement décalé perpendiculairement.
pub fn offset_chain(points: &[Point], closed: bool, distance: f64) -> Vec<Point> {
    let n = points.len();
    let seg = |i: usize| -> (Point, Point) {
        let (a, b) = (points[i], points[(i + 1) % n]);
        let nr = right_normal(a, b);
        let d = [nr[0] * distance, nr[1] * distance];
        ([a[0] + d[0], a[1] + d[1]], [b[0] + d[0], b[1] + d[1]])
    };
    let segments = if closed { n } else { n - 1 };
    (0..n)
        .map(|i| {
            let before = if i > 0 {
                Some(i - 1)
            } else if closed {
                Some(n - 1)
            } else {
                None
            };
            let after = (i < segments).then_some(i);
            let p = match (before, after) {
                (Some(b), Some(a)) => {
                    let (b1, b2) = seg(b);
                    let (a1, a2) = seg(a);
                    line_intersection(b1, b2, a1, a2).unwrap_or(a1)
                }
                (Some(b), None) => seg(b).1,
                (None, Some(a)) => seg(a).0,
                (None, None) => points[i],
            };
            round_point(p)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intersection_et_colinearite() {
        let p = line_intersection([0.0, 0.0], [10.0, 0.0], [5.0, 5.0], [5.0, 1.0]).unwrap();
        assert!((p[0] - 5.0).abs() < 1e-9 && p[1].abs() < 1e-9);
        assert!(line_intersection([0.0, 0.0], [10.0, 0.0], [0.0, 1.0], [10.0, 1.05]).is_none());
        assert!(collinear(
            [0.0, 0.0],
            [3000.0, 0.0],
            [6000.0, 0.5],
            [3000.0, 0.0]
        ));
        let r = 2f64.to_radians();
        assert!(!collinear(
            [0.0, 0.0],
            [3000.0, 0.0],
            [3000.0, 0.0],
            [3000.0 + 3000.0 * r.cos(), 3000.0 * r.sin()]
        ));
    }

    #[test]
    fn decalage_de_chaine() {
        // Trois murs d'une façade en U, tracés dans le sens trigonométrique : la droite est
        // dehors.
        let pts = [[4000.0, 0.0], [4000.0, 3000.0], [0.0, 3000.0], [0.0, 0.0]];
        let out = offset_chain(&pts, false, 200.0);
        assert_eq!(
            out,
            vec![
                [4200.0, 0.0],
                [4200.0, 3200.0],
                [-200.0, 3200.0],
                [-200.0, 0.0]
            ]
        );
        let sq = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        let out = offset_chain(&sq, true, 1.0);
        assert_eq!(out[0], [-1.0, -1.0]);
    }
}
