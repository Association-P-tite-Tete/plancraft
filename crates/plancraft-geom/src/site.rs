//! Terrain (S20.1) : contour de parcelle saisi par cotes, surface, périmètre, flèche nord.
//!
//! Saisie par cotes : on part d'une origine, cap initial selon l'axe +X du plan ; chaque côté
//! tourne d'abord à gauche de `angle_deg` degrés (angle de déviation, négatif pour tourner à
//! droite), puis avance de sa longueur. Le dernier côté doit revenir à l'origine à
//! [`CLOSURE_TOLERANCE`] près.

use crate::Point;

/// Écart de fermeture toléré d'une saisie par cotes, en mm (REQ-03).
pub const CLOSURE_TOLERANCE: f64 = 10.0;

/// Points confondus à moins de cette distance fusionnés, en mm.
const SAME_POINT: f64 = 1e-3;

/// Côté d'une saisie par cotes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Leg {
    /// Longueur en mm.
    pub length: f64,
    /// Déviation à gauche par rapport au côté précédent (au cap +X pour le premier), en degrés.
    pub angle_deg: f64,
}

/// Coordonnée arrondie au micromètre : des angles droits donnent des sommets exacts.
fn round(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

/// Sommets parcourus par une saisie par cotes et écart de fermeture : les sommets sont les
/// départs de chaque côté (le premier est `origin`) ; l'écart est la distance entre l'arrivée
/// du dernier côté et `origin`.
pub fn walk(origin: Point, legs: &[Leg]) -> (Vec<Point>, f64) {
    let mut heading = 0.0_f64;
    let mut at = origin;
    let mut points = Vec::with_capacity(legs.len());
    for leg in legs {
        points.push([round(at[0]), round(at[1])]);
        heading += leg.angle_deg.to_radians();
        at = [
            at[0] + leg.length * heading.cos(),
            at[1] + leg.length * heading.sin(),
        ];
    }
    let gap = ((at[0] - origin[0]).powi(2) + (at[1] - origin[1]).powi(2)).sqrt();
    (points, gap)
}

/// Contour nettoyé : points consécutifs confondus fusionnés, dernier point retiré s'il répète le
/// premier.
pub fn clean_ring(points: &[Point]) -> Vec<Point> {
    let same = |a: Point, b: Point| (a[0] - b[0]).hypot(a[1] - b[1]) < SAME_POINT;
    let mut out: Vec<Point> = Vec::with_capacity(points.len());
    for &p in points {
        if out.last().is_none_or(|&q| !same(p, q)) {
            out.push(p);
        }
    }
    while out.len() > 1 && same(out[0], out[out.len() - 1]) {
        out.pop();
    }
    out
}

/// Surface d'un contour fermé, en mm².
pub fn area(ring: &[Point]) -> f64 {
    crate::signed_area(ring).abs()
}

/// Périmètre d'un contour fermé, en mm.
pub fn perimeter(ring: &[Point]) -> f64 {
    let n = ring.len();
    (0..n)
        .map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            (b[0] - a[0]).hypot(b[1] - a[1])
        })
        .sum()
}

/// Direction du nord en plan, vecteur unitaire, pour un angle compté dans le sens horaire depuis
/// l'axe +Y du plan.
pub fn north_direction(angle_deg: f64) -> Point {
    let a = angle_deg.to_radians();
    [a.sin(), a.cos()]
}

/// Flèche nord de longueur `size` centrée sur `center` : contour de la pointe (triangle plein) et
/// tige. La pointe est vers le nord.
pub struct NorthArrow {
    /// Pointe : triangle `[pointe, base gauche, base droite]`.
    pub head: Vec<Point>,
    /// Tige : du bas de la flèche à la base de la pointe.
    pub shaft: [Point; 2],
    /// Point où poser la lettre `N`, au-delà de la pointe.
    pub letter_at: Point,
}

/// Flèche nord (REQ-06).
pub fn north_arrow(center: Point, size: f64, angle_deg: f64) -> NorthArrow {
    let d = north_direction(angle_deg);
    let n = [-d[1], d[0]];
    let at = |along: f64, across: f64| {
        [
            center[0] + d[0] * along + n[0] * across,
            center[1] + d[1] * along + n[1] * across,
        ]
    };
    let half = size / 2.0;
    NorthArrow {
        head: vec![
            at(half, 0.0),
            at(half - 0.4 * size, 0.15 * size),
            at(half - 0.4 * size, -0.15 * size),
        ],
        shaft: [at(-half, 0.0), at(half - 0.4 * size, 0.0)],
        letter_at: at(half + 0.3 * size, 0.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn legs(v: &[(f64, f64)]) -> Vec<Leg> {
        v.iter()
            .map(|&(length, angle_deg)| Leg { length, angle_deg })
            .collect()
    }

    #[test]
    fn rectangle_par_cotes() {
        let (pts, gap) = walk(
            [0.0, 0.0],
            &legs(&[
                (20000.0, 0.0),
                (30000.0, 90.0),
                (20000.0, 90.0),
                (30000.0, 90.0),
            ]),
        );
        assert_eq!(
            pts,
            vec![
                [0.0, 0.0],
                [20000.0, 0.0],
                [20000.0, 30000.0],
                [0.0, 30000.0]
            ]
        );
        assert!(gap < 1e-6);
        assert_eq!(area(&pts), 600_000_000.0);
        assert_eq!(perimeter(&pts), 100_000.0);
    }

    #[test]
    fn ecart_de_fermeture() {
        let (_, gap) = walk(
            [0.0, 0.0],
            &legs(&[
                (20000.0, 0.0),
                (30000.0, 90.0),
                (20000.0, 90.0),
                (29950.0, 90.0),
            ]),
        );
        assert!((gap - 50.0).abs() < 1e-6, "{gap}");
    }

    #[test]
    fn nettoyage() {
        let r = clean_ring(&[[0.0, 0.0], [1.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 0.0]]);
        assert_eq!(r, vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]]);
    }

    #[test]
    fn fleche_nord() {
        let a = north_arrow([0.0, 0.0], 1000.0, 0.0);
        assert!((a.head[0][0]).abs() < 1e-9 && (a.head[0][1] - 500.0).abs() < 1e-9);
        let a = north_arrow([0.0, 0.0], 1000.0, 90.0);
        assert!((a.head[0][0] - 500.0).abs() < 1e-9 && a.head[0][1].abs() < 1e-9);
    }
}
