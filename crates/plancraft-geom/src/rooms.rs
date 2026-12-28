//! Pièces d'un niveau (S05.1) : espaces fermés par les murs, cloisons et doublages.
//!
//! Les limites sont les murs **sans leurs ouvertures** (une porte ne relie pas deux pièces) et les
//! doublages. Les pièces sont les composantes du plan qui restent hors de l'union des limites,
//! sauf la composante extérieure ; un poteau ou un mur isolé dans une pièce en devient un trou
//! (REQ-09).

use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::scale::FixedScaleFloatOverlay;
use i_overlay::float::single::SingleFloatOverlay;
use plancraft_model::{Wall, WallType};

use crate::{bbox, signed_area, Point};

/// Points par mm de la grille du calcul des pièces (centième de mm).
const GRID: f64 = 100.0;

/// Région d'une pièce : anneau extérieur (sens trigonométrique) puis trous (sens horaire).
pub type Region = Vec<Vec<Point>>;

/// Aire d'une région en mm² : anneau extérieur moins les trous.
pub fn region_area(r: &Region) -> f64 {
    let mut it = r.iter();
    let outer = it.next().map_or(0.0, |p| signed_area(p).abs());
    outer - it.map(|h| signed_area(h).abs()).sum::<f64>()
}

/// Limites des pièces d'un niveau : murs sans ouvertures et doublages.
pub fn room_boundaries(walls: &[Wall], types: &[WallType]) -> Vec<Vec<Point>> {
    let closed: Vec<Wall> = walls
        .iter()
        .map(|w| Wall {
            openings: Vec::new(),
            niches: Vec::new(),
            contact: Default::default(),
            photos: Vec::new(),
            ..w.clone()
        })
        .collect();
    let lw = crate::level_walls_typed(&closed, types);
    let mut all: Vec<Vec<Point>> = lw.pieces.iter().flatten().cloned().collect();
    for l in crate::level_linings(&closed, types, &lw, &[]) {
        all.extend(l.polygons);
    }
    all
}

/// Écart, en mm, sous lequel un sommet est sur le côté d'un autre morceau de mur : deux pas de la
/// grille du calcul.
pub(crate) const ON_FACE: f64 = 0.02;

/// Donne au côté d'un morceau de mur les sommets des autres morceaux qui s'y arrêtent. Un mur de biais
/// passe entre les points de la grille : arrondis chacun de leur côté, sa face et le bout du mur qui la
/// touche s'écartaient, et la pièce s'ouvrait par cette fente. Avec un sommet commun, ils s'arrondissent
/// ensemble.
fn join_faces(all: &mut [Vec<Point>]) {
    let ends: Vec<(usize, Point)> = (all.iter().enumerate())
        .flat_map(|(k, r)| r.iter().map(move |q| (k, *q)))
        .collect();
    for (k, ring) in all.iter_mut().enumerate() {
        let n = ring.len();
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            out.push(a);
            let d = [b[0] - a[0], b[1] - a[1]];
            let len = d[0].hypot(d[1]);
            // Un côté d'aplomb a toute la grille avec lui.
            if len < 1.0 || d[0] == 0.0 || d[1] == 0.0 {
                continue;
            }
            let mut on: Vec<(f64, Point)> = (ends.iter())
                .filter(|(j, _)| *j != k)
                .filter_map(|(_, q)| {
                    let v = [q[0] - a[0], q[1] - a[1]];
                    let t = (v[0] * d[0] + v[1] * d[1]) / len;
                    let off = (d[0] * v[1] - d[1] * v[0]) / len;
                    (off.abs() <= ON_FACE && t > ON_FACE && t < len - ON_FACE).then_some((t, *q))
                })
                .collect();
            on.sort_by(|x, y| x.0.total_cmp(&y.0));
            on.dedup_by(|x, y| x.0 - y.0 < ON_FACE);
            out.extend(on.into_iter().map(|x| x.1));
        }
        *ring = out;
    }
}

/// [`room_boundaries`] sans bruit et avec des sommets communs : pièces et emprise partagent les mêmes
/// bords.
pub(crate) fn tidy_boundaries(walls: &[Wall], types: &[WallType]) -> Vec<Vec<Point>> {
    let mut all = room_boundaries(walls, types);
    // Une face peut tomber à mi-chemin entre deux points de la grille : le bout du mur qui s'y arrête,
    // à un milliardième près, serait arrondi de l'autre côté, et cette fente ouvrirait la pièce.
    for v in all.iter_mut().flatten().flatten() {
        *v = (*v * 1e6).round() / 1e6;
    }
    join_faces(&mut all);
    all
}

/// Espaces fermés d'un niveau, triés par coin bas gauche (x puis y) pour un ordre stable.
pub fn room_regions(walls: &[Wall], types: &[WallType]) -> Vec<Region> {
    let all = tidy_boundaries(walls, types);
    let Some([x0, y0, x1, y1]) = bbox(all.iter().flatten()) else {
        return Vec::new();
    };
    // Cadre qui entoure tout : la composante qui touche son bord est l'extérieur.
    let m = 1000.0;
    let frame = vec![vec![
        [x0 - m, y0 - m],
        [x1 + m, y0 - m],
        [x1 + m, y1 + m],
        [x0 - m, y1 + m],
    ]];
    // Grille fixe du centième de mm : une cloison arrêtée sur la face d'un mur légèrement de
    // biais (tracé à la souris, coordonnées non rondes) la touche à un millionième de mm près ; sur
    // la grille automatique, bien plus fine, il restait une fente qui reliait deux pièces.
    let shapes = frame
        .overlay_with_fixed_scale_as::<i64>(&all, OverlayRule::Difference, FillRule::NonZero, GRID)
        .unwrap_or_else(|_| frame.overlay(&all, OverlayRule::Difference, FillRule::NonZero));
    let mut regions: Vec<Region> = shapes
        .into_iter()
        .filter(|shape| {
            let outer = &shape[0];
            // Tolérance large : le calcul booléen arrondit les coordonnées à sa grille, qui
            // dépasse le micromètre quand l'emprise n'a pas de cotes rondes (S03.7).
            !outer
                .iter()
                .any(|p| (p[0] - (x0 - m)).abs() < 1.0 || (p[1] - (y0 - m)).abs() < 1.0)
        })
        .map(|shape| {
            shape
                .into_iter()
                .enumerate()
                .map(|(k, ring)| orient(ring, k == 0))
                .collect::<Region>()
        })
        // Interstices de raccord sous le millimètre carré : pas des pièces.
        .filter(|r| region_area(r) > 1.0)
        .collect();
    regions.sort_by(|a, b| {
        let (ba, bb) = (bbox(&a[0]).unwrap(), bbox(&b[0]).unwrap());
        ba[0].total_cmp(&bb[0]).then(ba[1].total_cmp(&bb[1]))
    });
    regions
}

fn orient(mut ring: Vec<Point>, outer: bool) -> Vec<Point> {
    if (signed_area(&ring) > 0.0) != outer {
        ring.reverse();
    }
    ring
}

/// Aire commune à deux régions en mm².
pub fn overlap_area(a: &Region, b: &Region) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    a.overlay(b, OverlayRule::Intersect, FillRule::EvenOdd)
        .iter()
        .map(region_area)
        .sum()
}
