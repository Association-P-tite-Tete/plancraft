//! Sélection par rectangle (S24.17) : un tracé est-il entièrement dans un rectangle, ou touché
//! par lui ?

use crate::Point;

/// Rectangle `[xmin, ymin, xmax, ymax]` de coins opposés `a` et `b`.
pub fn from_corners(a: Point, b: Point) -> [f64; 4] {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[0].max(b[0]),
        a[1].max(b[1]),
    ]
}

fn inside(r: &[f64; 4], p: Point) -> bool {
    p[0] >= r[0] && p[0] <= r[2] && p[1] >= r[1] && p[1] <= r[3]
}

/// Tous les points de `points` sont dans le rectangle.
pub fn contains(r: &[f64; 4], points: &[Point]) -> bool {
    !points.is_empty() && points.iter().all(|p| inside(r, *p))
}

/// Le segment `[a, b]` passe dans le rectangle (découpe de Liang et Barsky).
pub fn touches_segment(r: &[f64; 4], a: Point, b: Point) -> bool {
    let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
    for k in 0..2 {
        let d = b[k] - a[k];
        let (lo, hi) = (r[k] - a[k], r[k + 2] - a[k]);
        if d.abs() < 1e-12 {
            if lo > 0.0 || hi < 0.0 {
                return false;
            }
            continue;
        }
        let (u, v) = (lo / d, hi / d);
        t0 = t0.max(u.min(v));
        t1 = t1.min(u.max(v));
    }
    t0 <= t1
}

/// Le tracé `points` touche le rectangle ; `closed` : contour fermé, dont l'intérieur compte.
pub fn touches(r: &[f64; 4], points: &[Point], closed: bool) -> bool {
    let n = points.len();
    if n == 1 {
        return inside(r, points[0]);
    }
    let edges = if closed { n } else { n.saturating_sub(1) };
    if (0..edges).any(|i| touches_segment(r, points[i], points[(i + 1) % n])) {
        return true;
    }
    // Rectangle entièrement à l'intérieur du contour.
    closed && n >= 3 && {
        let (x, y) = (r[0], r[1]);
        let mut odd = false;
        for i in 0..n {
            let (a, b) = (points[i], points[(i + 1) % n]);
            if (a[1] > y) != (b[1] > y) && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0] {
                odd = !odd;
            }
        }
        odd
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: [f64; 4] = [0.0, 0.0, 10.0, 10.0];

    #[test]
    fn contenu_ou_touche() {
        assert_eq!(from_corners([10.0, 0.0], [0.0, 10.0]), R);
        assert!(contains(&R, &[[1.0, 1.0], [9.0, 9.0]]));
        assert!(!contains(&R, &[[1.0, 1.0], [11.0, 9.0]]));
        // Traverse sans sommet dedans.
        assert!(touches(&R, &[[-5.0, 5.0], [15.0, 5.0]], false));
        assert!(!touches(&R, &[[-5.0, 5.0], [-1.0, 5.0]], false));
        assert!(!touches(&R, &[[-5.0, 8.0], [5.0, 18.0]], false));
        // Rectangle dans un grand contour : touché, sauf pour une ligne ouverte.
        let big = [[-9.0, -9.0], [30.0, -9.0], [30.0, 30.0], [-9.0, 30.0]];
        assert!(touches(&R, &big, true));
        assert!(!touches(&R, &big, false));
    }
}
