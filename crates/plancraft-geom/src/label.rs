//! Point d'une pièce où poser son étiquette (S05.3/REQ-01) : point intérieur le plus éloigné des
//! bords, ou pôle d'inaccessibilité.
//!
//! Recherche par subdivision de cellules carrées (méthode publiée de Garcia-Castellanos et
//! Lombardo, 2007) : chaque cellule borne la distance atteignable en son sein (distance de son
//! centre aux bords plus sa demi-diagonale) ; on subdivise d'abord les cellules les plus
//! prometteuses et on écarte celles qui ne peuvent plus battre le meilleur point de plus que la
//! précision demandée.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use crate::rooms::Region;
use crate::Point;

/// Distance signée du point `p` aux bords de la région : positive à l'intérieur (anneaux
/// remplis pair-impair, trous compris), négative à l'extérieur.
pub fn signed_distance(region: &Region, p: Point) -> f64 {
    let mut inside = false;
    let mut d = f64::INFINITY;
    for ring in region {
        let n = ring.len();
        for i in 0..n {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            if (a[1] > p[1]) != (b[1] > p[1])
                && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0])
            {
                inside = !inside;
            }
            d = d.min(crate::segment_distance(p, a, b));
        }
    }
    if inside {
        d
    } else {
        -d
    }
}

struct Cell {
    c: Point,
    half: f64,
    d: f64,
    max: f64,
}

impl Cell {
    fn new(region: &Region, c: Point, half: f64) -> Self {
        let d = signed_distance(region, c);
        Self {
            c,
            half,
            d,
            max: d + half * std::f64::consts::SQRT_2,
        }
    }
}

impl PartialEq for Cell {
    fn eq(&self, other: &Self) -> bool {
        self.max == other.max
    }
}
impl Eq for Cell {}
impl PartialOrd for Cell {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Cell {
    fn cmp(&self, other: &Self) -> Ordering {
        self.max.total_cmp(&other.max)
    }
}

/// Centre de gravité de l'anneau `ring` (moyenne des sommets si son aire est nulle).
fn centroid(ring: &[Point]) -> Option<Point> {
    if ring.is_empty() {
        return None;
    }
    let (mut a, mut x, mut y) = (0.0, 0.0, 0.0);
    for i in 0..ring.len() {
        let (p, q) = (ring[i], ring[(i + 1) % ring.len()]);
        let f = p[0] * q[1] - q[0] * p[1];
        a += f;
        x += (p[0] + q[0]) * f;
        y += (p[1] + q[1]) * f;
    }
    if a.abs() < 1e-9 {
        let n = ring.len() as f64;
        return Some([
            ring.iter().map(|p| p[0]).sum::<f64>() / n,
            ring.iter().map(|p| p[1]).sum::<f64>() / n,
        ]);
    }
    Some([x / (3.0 * a), y / (3.0 * a)])
}

/// Point intérieur de la région le plus éloigné de ses bords, à `precision` mm près ; `None`
/// pour une région vide.
pub fn pole(region: &Region, precision: f64) -> Option<Point> {
    let outer = region.first().filter(|r| !r.is_empty())?;
    let (mut x0, mut y0, mut x1, mut y1) = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    for p in outer {
        x0 = x0.min(p[0]);
        y0 = y0.min(p[1]);
        x1 = x1.max(p[0]);
        y1 = y1.max(p[1]);
    }
    let size = (x1 - x0).min(y1 - y0);
    if size <= 0.0 {
        return Some(outer[0]);
    }
    let precision = precision.max(size * 1e-6);
    let half = size / 2.0;
    let mut queue = BinaryHeap::new();
    let mut x = x0;
    while x < x1 {
        let mut y = y0;
        while y < y1 {
            queue.push(Cell::new(region, [x + half, y + half], half));
            y += size;
        }
        x += size;
    }
    let mut best = Cell::new(region, centroid(outer).unwrap_or(outer[0]), 0.0);
    let middle = Cell::new(region, [(x0 + x1) / 2.0, (y0 + y1) / 2.0], 0.0);
    if middle.d > best.d {
        best = middle;
    }
    let (mut best_c, mut best_d) = (best.c, best.d);
    while let Some(cell) = queue.pop() {
        if cell.d > best_d {
            (best_c, best_d) = (cell.c, cell.d);
        }
        if cell.max - best_d <= precision {
            // File triée : aucune cellule restante ne peut faire mieux.
            break;
        }
        let h = cell.half / 2.0;
        for (dx, dy) in [(-h, -h), (h, -h), (-h, h), (h, h)] {
            queue.push(Cell::new(region, [cell.c[0] + dx, cell.c[1] + dy], h));
        }
    }
    Some(best_c)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Point> {
        vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
    }

    #[test]
    fn rectangle_au_centre() {
        let p = pole(&vec![rect(0.0, 0.0, 6000.0, 4000.0)], 1.0).unwrap();
        assert!((p[1] - 2000.0).abs() < 2.0, "{p:?}");
        assert!((signed_distance(&vec![rect(0.0, 0.0, 6000.0, 4000.0)], p) - 2000.0).abs() < 2.0);
    }

    #[test]
    fn piece_en_l_loin_des_bords() {
        // L : 6 × 2 en bas, 2 × 6 à gauche ; le centre de gravité tombe près de l'angle rentrant.
        let l = vec![vec![
            [0.0, 0.0],
            [6000.0, 0.0],
            [6000.0, 2000.0],
            [2000.0, 2000.0],
            [2000.0, 6000.0],
            [0.0, 6000.0],
        ]];
        let p = pole(&l, 1.0).unwrap();
        let d = signed_distance(&l, p);
        assert!(d > 0.0);
        // La plus grande distance possible dans un bras de 2 m de large est 1 m ; l'angle offre
        // un peu plus.
        assert!(d >= 1000.0 - 1.0, "{p:?} à {d}");
    }

    #[test]
    fn trou_evite() {
        // Poteau au milieu de la pièce.
        let r = vec![
            rect(0.0, 0.0, 4000.0, 4000.0),
            rect(1500.0, 1500.0, 2500.0, 2500.0),
        ];
        let p = pole(&r, 1.0).unwrap();
        assert!(signed_distance(&r, p) > 500.0, "{p:?}");
        assert!(pole(&Vec::new(), 1.0).is_none());
    }
}
