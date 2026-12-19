//! Plan de masse (S20.3) : retraits du bâti aux limites de la parcelle, orientation des
//! limites.
//!
//! Pour chaque limite (côté de la parcelle), le retrait est la plus courte distance entre ce
//! côté et une façade (arête du contour du bâti) : distance de deux segments, avec les points
//! les plus proches de part et d'autre, d'où part et où arrive la cote.

use crate::Point;

/// Retrait d'une limite.
#[derive(Debug, Clone, PartialEq)]
pub struct Setback {
    /// Côté de la parcelle (du sommet `boundary` au suivant).
    pub boundary: usize,
    /// Façade la plus proche (indice dans la liste des façades).
    pub facade: usize,
    /// Distance en mm.
    pub distance: f64,
    /// Point de la façade le plus proche.
    pub from: Point,
    /// Point de la limite le plus proche.
    pub to: Point,
}

fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn lerp(a: Point, b: Point, t: f64) -> Point {
    [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]
}

/// Point du segment `[a, b]` le plus proche de `p`.
pub fn closest_on_segment(p: Point, a: Point, b: Point) -> Point {
    let d = sub(b, a);
    let l2 = dot(d, d);
    if l2 <= 0.0 {
        return a;
    }
    lerp(a, b, (dot(sub(p, a), d) / l2).clamp(0.0, 1.0))
}

fn cross(a: Point, b: Point) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

/// Plus courte distance entre les segments `[a0, a1]` et `[b0, b1]`, avec les points les plus
/// proches sur chacun.
pub fn segment_distance(a0: Point, a1: Point, b0: Point, b1: Point) -> (f64, Point, Point) {
    // Segments qui se coupent : distance nulle au point d'intersection.
    let (r, s) = (sub(a1, a0), sub(b1, b0));
    let den = cross(r, s);
    if den.abs() > 1e-12 {
        let t = cross(sub(b0, a0), s) / den;
        let u = cross(sub(b0, a0), r) / den;
        if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
            let p = lerp(a0, a1, t);
            return (0.0, p, p);
        }
    }
    let mut best = (f64::MAX, a0, b0);
    for (p, on_a) in [(a0, true), (a1, true), (b0, false), (b1, false)] {
        let (pa, pb) = if on_a {
            (p, closest_on_segment(p, b0, b1))
        } else {
            (closest_on_segment(p, a0, a1), p)
        };
        let d = sub(pa, pb);
        let dist = dot(d, d).sqrt();
        if dist < best.0 {
            best = (dist, pa, pb);
        }
    }
    best
}

/// Retrait de chaque limite de `parcel` (contour fermé) au bâti décrit par ses façades.
/// Sans façade : aucun retrait.
pub fn setbacks(facades: &[[Point; 2]], parcel: &[Point]) -> Vec<Setback> {
    if facades.is_empty() {
        return Vec::new();
    }
    let n = parcel.len();
    (0..n)
        .map(|j| {
            let (b0, b1) = (parcel[j], parcel[(j + 1) % n]);
            let mut best = Setback {
                boundary: j,
                facade: 0,
                distance: f64::MAX,
                from: b0,
                to: b0,
            };
            for (i, f) in facades.iter().enumerate() {
                let (d, pa, pb) = segment_distance(f[0], f[1], b0, b1);
                if d < best.distance - 1e-9 {
                    best = Setback {
                        boundary: j,
                        facade: i,
                        distance: d,
                        from: pa,
                        to: pb,
                    };
                }
            }
            best
        })
        .collect()
}

/// Arêtes de contours fermés, dans l'ordre.
pub fn edges(rings: &[Vec<Point>]) -> Vec<[Point; 2]> {
    rings
        .iter()
        .filter(|r| r.len() >= 2)
        .flat_map(|r| (0..r.len()).map(move |i| [r[i], r[(i + 1) % r.len()]]))
        .filter(|e| e[0] != e[1])
        .collect()
}

/// Orientation d'une limite : direction, vue de l'intérieur de la parcelle, vers laquelle elle
/// fait face, en huit secteurs (`N`, `NE`, `E`, `SE`, `S`, `SW`, `W`, `NW`). `north_deg` : nord
/// en plan, degrés dans le sens horaire depuis +Y.
pub fn facing(parcel: &[Point], boundary: usize, north_deg: f64) -> &'static str {
    const SECTORS: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
    let n = parcel.len();
    let (a, b) = (parcel[boundary], parcel[(boundary + 1) % n]);
    let d = sub(b, a);
    // Normale extérieure : à droite du sens de parcours pour un contour trigonométrique.
    let ccw = crate::signed_area(parcel) > 0.0;
    let out = if ccw { [d[1], -d[0]] } else { [-d[1], d[0]] };
    // Azimut de la normale, sens horaire depuis +Y, puis depuis le nord.
    let az = out[0].atan2(out[1]).to_degrees() - north_deg;
    let k = ((az.rem_euclid(360.0) + 22.5) / 45.0).floor() as usize % 8;
    SECTORS[k]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distance_de_segments() {
        let (d, a, b) = segment_distance([0.0, 0.0], [10.0, 0.0], [2.0, 3.0], [8.0, 3.0]);
        assert_eq!(d, 3.0);
        assert_eq!(a[1], 0.0);
        assert_eq!(b[1], 3.0);
        let (d, _, _) = segment_distance([0.0, 0.0], [10.0, 0.0], [5.0, -1.0], [5.0, 1.0]);
        assert_eq!(d, 0.0);
        let (d, _, _) = segment_distance([0.0, 0.0], [1.0, 0.0], [4.0, 4.0], [5.0, 4.0]);
        assert_eq!(d, 5.0);
    }

    #[test]
    fn retraits_et_orientation() {
        // Parcelle 20 × 30 m, maison 8 × 6 m posée à 3 m de la limite nord (haut).
        let parcel = [
            [0.0, 0.0],
            [20000.0, 0.0],
            [20000.0, 30000.0],
            [0.0, 30000.0],
        ];
        let house = vec![vec![
            [6000.0, 21000.0],
            [14000.0, 21000.0],
            [14000.0, 27000.0],
            [6000.0, 27000.0],
        ]];
        let s = setbacks(&edges(&house), &parcel);
        assert_eq!(s.len(), 4);
        let d: Vec<f64> = s.iter().map(|x| x.distance).collect();
        assert_eq!(d, vec![21000.0, 6000.0, 3000.0, 6000.0]);
        assert_eq!(s[2].from[1], 27000.0);
        assert_eq!(s[2].to[1], 30000.0);
        let f: Vec<&str> = (0..4).map(|j| facing(&parcel, j, 0.0)).collect();
        assert_eq!(f, vec!["S", "E", "N", "W"]);
        // Nord à droite de la feuille : la limite du haut regarde l'ouest.
        assert_eq!(facing(&parcel, 2, 90.0), "W");
        let mut cw = parcel.to_vec();
        cw.reverse();
        // Sens horaire : l'arête 0 est alors la limite du haut, toujours au nord.
        assert_eq!(facing(&cw, 0, 0.0), "N");
        assert!(setbacks(&[], &parcel).is_empty());
    }
}
