//! Planchers d'un niveau (S04.1) : emprise des murs, contours valides, pièces voisines.

use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;
use plancraft_model::{Wall, WallSide, WallType};

use crate::rooms::{room_regions, tidy_boundaries, Region, ON_FACE};
use crate::{dot, signed_area, sub, Point, WallFrame};

/// Emprise extérieure des murs d'un niveau (REQ-01) : murs, doublages et espaces qu'ils
/// ferment, réunis. Anneaux à remplir pair-impair ; vide sans mur.
pub fn footprint(walls: &[Wall], types: &[WallType]) -> Vec<Vec<Point>> {
    footprint_and_rooms(walls, types).0
}

/// [`footprint`], avec les espaces fermés par les murs.
pub(crate) fn footprint_and_rooms(
    walls: &[Wall],
    types: &[WallType],
) -> (Vec<Vec<Point>>, Vec<Region>) {
    let mut all = tidy_boundaries(walls, types);
    if all.is_empty() {
        return Default::default();
    }
    let rooms = room_regions(walls, types);
    for r in &rooms {
        all.push(r[0].clone());
    }
    let empty: Vec<Vec<Point>> = Vec::new();
    let mut rings: Vec<Vec<Point>> = all
        .overlay(&empty, OverlayRule::Union, FillRule::NonZero)
        .into_iter()
        .flatten()
        // Les pièces sont arrondies au centième : le long d'un mur de biais il reste un cheveu entre la
        // pièce et le mur, qui n'est pas un trou de l'emprise.
        .filter(|r| !is_hair(r))
        .collect();
    rings.sort_by(|a, b| {
        let (ba, bb) = (crate::bbox(a).unwrap(), crate::bbox(b).unwrap());
        ba[0].total_cmp(&bb[0]).then(ba[1].total_cmp(&bb[1]))
    });
    (rings, rooms)
}

/// Anneau plus étroit que deux pas de la grille des pièces, sur toute sa longueur.
fn is_hair(ring: &[Point]) -> bool {
    let around: f64 = (ring.iter().zip(ring.iter().cycle().skip(1)))
        .map(|(a, b)| (b[0] - a[0]).hypot(b[1] - a[1]))
        .sum();
    signed_area(ring).abs() < ON_FACE * around / 2.0
}

/// Anneau simple : au moins trois sommets, aire non nulle, aucun côté qui en coupe un autre
/// (REQ-09).
pub fn is_simple(ring: &[Point]) -> bool {
    let n = ring.len();
    if n < 3 || signed_area(ring).abs() < 1e-6 {
        return false;
    }
    let seg = |i: usize| (ring[i], ring[(i + 1) % n]);
    for i in 0..n {
        for j in i + 1..n {
            // Côtés voisins : ils partagent un sommet.
            if j == i + 1 || (i == 0 && j == n - 1) {
                continue;
            }
            let (a, b) = seg(i);
            let (c, d) = seg(j);
            if segments_touch(a, b, c, d) {
                return false;
            }
        }
    }
    true
}

fn cross(o: Point, a: Point, b: Point) -> f64 {
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

fn on_segment(a: Point, b: Point, p: Point) -> bool {
    p[0] >= a[0].min(b[0]) - 1e-9
        && p[0] <= a[0].max(b[0]) + 1e-9
        && p[1] >= a[1].min(b[1]) - 1e-9
        && p[1] <= a[1].max(b[1]) + 1e-9
}

fn segments_touch(a: Point, b: Point, c: Point, d: Point) -> bool {
    let (d1, d2) = (cross(c, d, a), cross(c, d, b));
    let (d3, d4) = (cross(a, b, c), cross(a, b, d));
    if ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0))
        && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0))
    {
        return true;
    }
    (d1 == 0.0 && on_segment(c, d, a))
        || (d2 == 0.0 && on_segment(c, d, b))
        || (d3 == 0.0 && on_segment(a, b, c))
        || (d4 == 0.0 && on_segment(a, b, d))
}

/// Largeur de la bande cherchée contre une face de mur, en mm.
const TOUCH: f64 = 5.0;

/// Paires de pièces voisines `(i, j)`, `i < j` : elles bordent les deux faces opposées d'un même
/// mur, sur une longueur commune (REQ-08). Les pièces sont données par leur contour.
pub fn neighbours(walls: &[Wall], types: &[WallType], rooms: &[Region]) -> Vec<(usize, usize)> {
    let mut pairs = Vec::new();
    for w in walls {
        let f = WallFrame::of(w, types);
        let len = w.length();
        let lining = |side: WallSide| {
            w.linings
                .iter()
                .filter(|l| l.side == side)
                .map(|l| l.thickness())
                .fold(0.0, f64::max)
        };
        let left = vec![f.rect(0.0, len, f.hi, f.hi + lining(WallSide::Left) + TOUCH)];
        let right = vec![f.rect(0.0, len, f.lo - lining(WallSide::Right) - TOUCH, f.lo)];
        let touching = |strip: &Vec<Vec<Point>>| -> Vec<(usize, [f64; 2])> {
            rooms
                .iter()
                .enumerate()
                .filter(|(_, r)| !r.is_empty())
                .filter_map(|(i, r)| {
                    let shapes = r.overlay(strip, OverlayRule::Intersect, FillRule::EvenOdd);
                    let area: f64 = shapes.iter().map(crate::rooms::region_area).sum();
                    if area < 1.0 {
                        return None;
                    }
                    let ts = shapes
                        .iter()
                        .flatten()
                        .flatten()
                        .map(|p| dot(sub(*p, f.origin), f.d));
                    let (a, b) = ts.fold((f64::MAX, f64::MIN), |(a, b), t| (a.min(t), b.max(t)));
                    Some((i, [a, b]))
                })
                .collect()
        };
        let (l, r) = (touching(&left), touching(&right));
        for (i, [a1, b1]) in &l {
            for (j, [a2, b2]) in &r {
                if i != j && b1.min(*b2) - a1.max(*a2) > 1.0 {
                    let p = (*i.min(j), *i.max(j));
                    if !pairs.contains(&p) {
                        pairs.push(p);
                    }
                }
            }
        }
    }
    pairs.sort();
    pairs
}

/// Région d'un anneau de plancher saisi, orientée.
pub fn ring_region(ring: &[Point]) -> Region {
    let mut r = ring.to_vec();
    if signed_area(&r) < 0.0 {
        r.reverse();
    }
    vec![r]
}

fn flat(shapes: Vec<Vec<Vec<Point>>>) -> Vec<Vec<Point>> {
    shapes
        .into_iter()
        .flatten()
        .filter(|r| signed_area(r).abs() > 1e-6)
        .collect()
}

/// Union de régions (chacune remplie pair-impair).
pub fn union(regions: &[Region]) -> Region {
    let mut acc: Region = Vec::new();
    for r in regions.iter().filter(|r| !r.is_empty()) {
        acc = if acc.is_empty() {
            flat(r.overlay(
                &Vec::<Vec<Point>>::new(),
                OverlayRule::Union,
                FillRule::EvenOdd,
            ))
        } else {
            flat(acc.overlay(r, OverlayRule::Union, FillRule::EvenOdd))
        };
    }
    acc
}

/// Partie commune à `a` et `b`.
pub fn intersection(a: &Region, b: &Region) -> Region {
    if a.is_empty() || b.is_empty() {
        return Vec::new();
    }
    flat(a.overlay(b, OverlayRule::Intersect, FillRule::EvenOdd))
}

/// `a` privée de `b`.
pub fn difference(a: &Region, b: &Region) -> Region {
    if a.is_empty() || b.is_empty() {
        return a.clone();
    }
    flat(a.overlay(b, OverlayRule::Difference, FillRule::EvenOdd))
}

/// Aire d'une région remplie pair-impair (anneaux de sens quelconque), en mm².
pub fn area(r: &Region) -> f64 {
    if r.is_empty() {
        return 0.0;
    }
    r.overlay(
        &Vec::<Vec<Point>>::new(),
        OverlayRule::Union,
        FillRule::EvenOdd,
    )
    .iter()
    .map(crate::rooms::region_area)
    .sum()
}
