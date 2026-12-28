//! Plafonds rampants (S04.4) : hauteur en un point, étendue des hauteurs, zone sous un seuil et
//! ligne de seuil d'une pièce.
//!
//! En chaque point, la hauteur est celle du pan le plus bas, plafonnée par la partie plate ; sans
//! plafond, la hauteur sous plafond du niveau. La zone où la hauteur est sous le seuil `t` est
//! l'union, sur les pans, des demi-plans où le pan est sous `t`, coupée par la pièce. Pas
//! d'arrondi ici : seulement à l'affichage.

use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;
use plancraft_model::{Ceiling, CeilingPlane};

use crate::rooms::Region;
use crate::{bbox, Point};

/// Hauteur sous plafond au point `p` : plafond de la pièce, sinon `flat` (REQ-01, REQ-04, REQ-05).
pub fn height_at(ceiling: Option<&Ceiling>, flat: f64, p: Point) -> f64 {
    ceiling.map_or(flat, |c| c.height_at(p))
}

/// Point dans une région (anneaux remplis pair-impair), bord compris.
pub fn contains(region: &Region, p: Point) -> bool {
    let mut inside = false;
    for ring in region {
        let n = ring.len();
        for i in 0..n {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            if crate::segment_distance(p, a, b) < 1e-6 {
                return true;
            }
            if (a[1] > p[1]) != (b[1] > p[1]) {
                let x = a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
                if p[0] < x {
                    inside = !inside;
                }
            }
        }
    }
    inside
}

/// Coupe un polygone par le demi-plan `f(p) ≤ 0`, `f` affine (Sutherland-Hodgman).
pub(crate) fn clip(poly: &[Point], f: impl Fn(Point) -> f64) -> Vec<Point> {
    let n = poly.len();
    let mut out = Vec::new();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        let (fa, fb) = (f(a), f(b));
        if fa <= 0.0 {
            out.push(a);
        }
        if (fa < 0.0 && fb > 0.0) || (fa > 0.0 && fb < 0.0) {
            let t = fa / (fa - fb);
            out.push([a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]);
        }
    }
    out
}

/// Hauteurs minimale et maximale sous plafond dans la région.
pub fn height_range(region: &Region, ceiling: Option<&Ceiling>, flat: f64) -> (f64, f64) {
    let Some(c) = ceiling else {
        return (flat, flat);
    };
    // Fonction concave (minimum de fonctions affines) : minimum en un sommet du contour.
    let min = region
        .iter()
        .flatten()
        .map(|p| c.height_at(*p))
        .fold(f64::INFINITY, f64::min);
    // Maximum : sur chaque cellule où un pan est le plus bas, en un sommet de la cellule.
    let mut max = f64::NEG_INFINITY;
    if let Some(outer) = region.first() {
        for (i, pi) in c.planes.iter().enumerate() {
            let mut cell = outer.clone();
            for (j, pj) in c.planes.iter().enumerate() {
                if i != j && !cell.is_empty() {
                    cell = clip(&cell, |p| pi.height_at(p) - pj.height_at(p));
                }
            }
            for p in cell {
                max = max.max(pi.height_at(p));
            }
        }
    }
    let max = c.max_height.map_or(max, |m| max.min(m));
    (min, max.max(min))
}

/// Aire signée et moments du premier ordre (∫x, ∫y) d'un anneau.
fn moments(ring: &[Point]) -> (f64, f64, f64) {
    let (mut a, mut mx, mut my) = (0.0, 0.0, 0.0);
    let n = ring.len();
    for i in 0..n {
        let (p, q) = (ring[i], ring[(i + 1) % n]);
        let c = p[0] * q[1] - q[0] * p[1];
        a += c;
        mx += (p[0] + q[0]) * c;
        my += (p[1] + q[1]) * c;
    }
    (a / 2.0, mx / 6.0, my / 6.0)
}

/// Intégrale signée (selon le sens de l'anneau) d'une fonction affine sur un anneau.
fn integral(ring: &[Point], f: impl Fn(Point) -> f64) -> f64 {
    if ring.len() < 3 {
        return 0.0;
    }
    let (a, mx, my) = moments(ring);
    let c = f([0.0, 0.0]);
    let gx = f([1.0, 0.0]) - c;
    let gy = f([0.0, 1.0]) - c;
    gx * mx + gy * my + c * a
}

/// Intégrale signée de la hauteur sous plafond sur un anneau : sur chaque cellule où un pan (ou
/// la partie plate) est le plus bas, la hauteur est affine.
fn ring_volume(ring: &[Point], c: &Ceiling) -> f64 {
    let mut v = 0.0;
    for (i, pi) in c.planes.iter().enumerate() {
        let mut cell = ring.to_vec();
        for (j, pj) in c.planes.iter().enumerate() {
            if i != j && cell.len() >= 3 {
                // Départage des égalités par l'indice : chaque point dans une seule cellule.
                let tie = if j < i { 1e-9 } else { 0.0 };
                cell = clip(&cell, |p| pi.height_at(p) - pj.height_at(p) + tie);
            }
        }
        if let Some(m) = c.max_height {
            if cell.len() >= 3 {
                cell = clip(&cell, |p| pi.height_at(p) - m);
            }
        }
        v += integral(&cell, |p| pi.height_at(p));
    }
    if let Some(m) = c.max_height {
        let mut cell = ring.to_vec();
        for pi in &c.planes {
            if cell.len() >= 3 {
                cell = clip(&cell, |p| m - pi.height_at(p) + 1e-9);
            }
        }
        v += integral(&cell, |_| m);
    }
    v
}

/// Volume sous plafond d'une région, en mm³ (S05.4) : intégrale exacte de la hauteur sous
/// plafond (pans rampants compris), pas surface × hauteur maximale. Anneaux pair-impair : un
/// anneau contenu dans un nombre impair d'autres anneaux est un trou.
pub fn volume(region: &Region, ceiling: Option<&Ceiling>, flat: f64) -> f64 {
    let mut v = 0.0;
    for (k, ring) in region.iter().enumerate() {
        let Some(first) = ring.first() else {
            continue;
        };
        let depth = region
            .iter()
            .enumerate()
            .filter(|(j, other)| *j != k && contains(&vec![(*other).clone()], *first))
            .count();
        let sign = if depth % 2 == 0 { 1.0 } else { -1.0 };
        let orient = moments(ring).0.signum();
        let raw = match ceiling {
            None => moments(ring).0 * flat,
            Some(c) => ring_volume(ring, c),
        };
        v += sign * orient * raw;
    }
    v
}

/// Partie de la région où la hauteur sous plafond est **sous** `threshold` (REQ-07, REQ-09) :
/// anneaux remplis pair-impair, vide si aucune.
pub fn below(region: &Region, ceiling: Option<&Ceiling>, flat: f64, threshold: f64) -> Region {
    if region.is_empty() {
        return Vec::new();
    }
    let all = || region.clone();
    let Some(c) = ceiling else {
        return if flat < threshold { all() } else { Vec::new() };
    };
    if c.max_height.is_some_and(|m| m < threshold) {
        return all();
    }
    let Some([x0, y0, x1, y1]) = bbox(region.iter().flatten()) else {
        return Vec::new();
    };
    let m = 1000.0;
    let frame = vec![
        [x0 - m, y0 - m],
        [x1 + m, y0 - m],
        [x1 + m, y1 + m],
        [x0 - m, y1 + m],
    ];
    let halves: Vec<Vec<Point>> = c
        .planes
        .iter()
        .map(|pl: &CeilingPlane| clip(&frame, |p| pl.height_at(p) - threshold))
        .filter(|h| h.len() >= 3)
        .collect();
    if halves.is_empty() {
        return Vec::new();
    }
    let zone: Vec<Vec<Point>> = halves
        .overlay(
            &Vec::<Vec<Point>>::new(),
            OverlayRule::Union,
            FillRule::NonZero,
        )
        .into_iter()
        .flatten()
        .collect();
    region
        .overlay(&zone, OverlayRule::Intersect, FillRule::EvenOdd)
        .into_iter()
        .flatten()
        .filter(|r| crate::signed_area(r).abs() > 1.0)
        .collect()
}

/// Ligne de seuil dans la pièce (REQ-08) : bords de la zone sous le seuil qui ne sont pas sur le
/// contour de la pièce, en segments.
pub fn threshold_lines(
    region: &Region,
    ceiling: Option<&Ceiling>,
    flat: f64,
    threshold: f64,
) -> Vec<[Point; 2]> {
    let zone = below(region, ceiling, flat, threshold);
    let on_room = |p: Point| {
        region.iter().any(|ring| {
            (0..ring.len())
                .any(|i| crate::segment_distance(p, ring[i], ring[(i + 1) % ring.len()]) < 1e-3)
        })
    };
    let mut out = Vec::new();
    for ring in &zone {
        for i in 0..ring.len() {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
            if !on_room(mid) {
                out.push([a, b]);
            }
        }
    }
    out
}
