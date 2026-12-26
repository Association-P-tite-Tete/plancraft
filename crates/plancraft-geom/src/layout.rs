//! Calepinage des sols (S04.5) : éléments d'un motif de pose découpés par le contour de la
//! pièce, comptage des entiers et des coupes, réemploi simple des chutes.
//!
//! Le motif est construit dans le repère de pose (origine au coin d'un élément, axe `u` le long
//! de la longueur), puis tourné de l'angle de pose autour de l'origine. Chaque élément garde son
//! propre repère (les lames verticales des chevrons ont `u` vertical) : les dimensions d'une
//! coupe y sont mesurées.

use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;
use plancraft_model::{FloorLayout, LayoutPattern, DEFAULT_MIN_CUT};

use crate::rooms::{region_area, Region};
use crate::Point;

/// Tolérance d'aire (mm²) sous laquelle un morceau est vide et au-delà de laquelle un élément
/// est réputé entier.
const AREA_EPS: f64 = 1.0;
/// Décalage des rangées par défaut (pose décalée).
pub const DEFAULT_OFFSET_RATIO: f64 = 0.5;

/// Élément posé, entier ou coupé.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    /// Morceau posé dans le repère du niveau (plusieurs anneaux si la coupe le partage).
    pub region: Region,
    /// Contour de l'élément entier, dans le repère du niveau.
    pub tile: [Point; 4],
    pub full: bool,
    /// Aire posée en mm².
    pub area: f64,
    /// Dimensions du morceau dans le repère de l'élément `[le long, en travers]`, en mm.
    pub size: [f64; 2],
}

impl Piece {
    /// Plus petite dimension du morceau : largeur de la coupe.
    pub fn width(&self) -> f64 {
        self.size[0].min(self.size[1])
    }

    /// Centre du rectangle englobant du morceau.
    pub fn center(&self) -> Point {
        let pts = self.region.iter().flatten();
        let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for p in pts {
            for k in 0..2 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0]
    }
}

/// Quantités d'un calepinage (REQ-05, REQ-06).
#[derive(Debug, Clone, PartialEq)]
pub struct Counts {
    pub full: usize,
    pub cut: usize,
    /// Éléments à commander : entiers, plus un par coupe qui ne vient pas d'une chute.
    pub order_count: usize,
    /// Surface des éléments commandés, en mm².
    pub order_area: f64,
    /// Surface posée, en mm².
    pub laid_area: f64,
    /// Chutes : commandé moins posé, en mm².
    pub waste: f64,
    /// Coupes réalisées dans une chute.
    pub reused: usize,
    /// Rangs dans [`pieces`] des coupes plus étroites que le minimum (REQ-08).
    pub small_cuts: Vec<usize>,
}

/// Vrai si le format est utilisable (REQ-09) : dimensions strictement positives, joint positif
/// ou nul, décalage dans `[0, 1[`, minimum de coupe positif ou nul.
pub fn valid(l: &FloorLayout) -> bool {
    let finite = |v: f64| v.is_finite();
    l.tile.iter().all(|&d| finite(d) && d > 0.0)
        && finite(l.joint)
        && l.joint >= 0.0
        && finite(l.angle_deg)
        && l.offset_ratio
            .is_none_or(|r| finite(r) && (0.0..1.0).contains(&r))
        && l.min_cut.is_none_or(|m| finite(m) && m >= 0.0)
        && l.origin.is_none_or(|o| o.iter().all(|v| v.is_finite()))
}

fn bbox(region: &Region) -> [f64; 4] {
    let mut b = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for p in region.iter().flatten() {
        b[0] = b[0].min(p[0]);
        b[1] = b[1].min(p[1]);
        b[2] = b[2].max(p[0]);
        b[3] = b[3].max(p[1]);
    }
    b
}

/// Repère de pose : origine et angle total (motif diagonal compris).
struct Frame {
    o: Point,
    cos: f64,
    sin: f64,
}

impl Frame {
    fn of(l: &FloorLayout, room: &Region) -> Self {
        let extra = if l.pattern == LayoutPattern::Diagonal {
            45.0
        } else {
            0.0
        };
        let a = (l.angle_deg + extra).to_radians();
        let (sin, cos) = a.sin_cos();
        let o = l.origin.unwrap_or_else(|| {
            // Un élément centré sur la pièce.
            let b = bbox(room);
            let c = [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0];
            let [hu, hv] = [l.tile[0] / 2.0, l.tile[1] / 2.0];
            [c[0] - (hu * cos - hv * sin), c[1] - (hu * sin + hv * cos)]
        });
        Self { o, cos, sin }
    }

    fn to_world(&self, [u, v]: Point) -> Point {
        [
            self.o[0] + u * self.cos - v * self.sin,
            self.o[1] + u * self.sin + v * self.cos,
        ]
    }

    fn to_local(&self, p: Point) -> Point {
        let (x, y) = (p[0] - self.o[0], p[1] - self.o[1]);
        [x * self.cos + y * self.sin, -x * self.sin + y * self.cos]
    }
}

/// Élément du motif dans le repère de pose : rectangle `[u0, v0, u1, v1]` et sens (vrai : sa
/// longueur suit `v`).
type Cell = ([f64; 4], bool);

/// Éléments du motif couvrant le rectangle `[umin, vmin, umax, vmax]` du repère de pose.
fn cells(l: &FloorLayout, b: [f64; 4]) -> Vec<Cell> {
    let [len, wid] = l.tile;
    let (pu, pv) = (len + l.joint, wid + l.joint);
    let mut out = Vec::new();
    match l.pattern {
        LayoutPattern::Herringbone => {
            // Lames horizontales H_k et verticales V_k en escalier (pas (W', W')), escaliers
            // répétés de (L', -L') : u + v = 2kW', u - v = 2aL'.
            let corners = [[b[0], b[1]], [b[2], b[1]], [b[0], b[3]], [b[2], b[3]]];
            let ks: Vec<f64> = corners.iter().map(|c| (c[0] + c[1]) / (2.0 * pv)).collect();
            let as_: Vec<f64> = corners.iter().map(|c| (c[0] - c[1]) / (2.0 * pu)).collect();
            let range = |v: &[f64]| {
                let lo = v.iter().copied().fold(f64::INFINITY, f64::min).floor() as i64 - 2;
                let hi = v.iter().copied().fold(f64::NEG_INFINITY, f64::max).ceil() as i64 + 2;
                lo..=hi
            };
            for a in range(&as_) {
                for k in range(&ks) {
                    let (tu, tv) = (
                        a as f64 * pu + k as f64 * pv,
                        -(a as f64) * pu + k as f64 * pv,
                    );
                    out.push(([tu, tv, tu + len, tv + wid], false));
                    let (u0, v0) = (tu + pu, tv + pv - pu);
                    out.push(([u0, v0, u0 + wid, v0 + len], true));
                }
            }
        }
        _ => {
            let ratio = match l.pattern {
                LayoutPattern::Offset => l.offset_ratio.unwrap_or(DEFAULT_OFFSET_RATIO),
                _ => 0.0,
            };
            let r0 = (b[1] / pv).floor() as i64 - 1;
            let r1 = (b[3] / pv).ceil() as i64;
            for r in r0..=r1 {
                let shift = (r as f64 * ratio).rem_euclid(1.0) * pu;
                let c0 = ((b[0] - shift) / pu).floor() as i64 - 1;
                let c1 = ((b[2] - shift) / pu).ceil() as i64;
                let v = r as f64 * pv;
                for c in c0..=c1 {
                    let u = c as f64 * pu + shift;
                    out.push(([u, v, u + len, v + wid], false));
                }
            }
        }
    }
    out.retain(|(r, _)| r[2] > b[0] && r[0] < b[2] && r[3] > b[1] && r[1] < b[3]);
    out
}

/// Éléments posés dans la pièce de contour `room` (anneau extérieur puis trous), dans l'ordre
/// du motif.
pub fn pieces(l: &FloorLayout, room: &Region) -> Vec<Piece> {
    if !valid(l) || room.is_empty() {
        return Vec::new();
    }
    let f = Frame::of(l, room);
    let local: Region = room
        .iter()
        .map(|r| r.iter().map(|&p| f.to_local(p)).collect())
        .collect();
    let tile_area = l.tile[0] * l.tile[1];
    let mut out = Vec::new();
    for ([u0, v0, u1, v1], vertical) in cells(l, bbox(&local)) {
        let ring = vec![[u0, v0], [u1, v0], [u1, v1], [u0, v1]];
        let clipped: Region = local
            .overlay(&vec![ring], OverlayRule::Intersect, FillRule::EvenOdd)
            .into_iter()
            .flatten()
            .filter(|r| crate::signed_area(r).abs() > 1e-6)
            .collect();
        let area = region_area(&clipped);
        if area <= AREA_EPS {
            continue;
        }
        let pb = bbox(&clipped);
        let (du, dv) = (pb[2] - pb[0], pb[3] - pb[1]);
        let size = if vertical { [dv, du] } else { [du, dv] };
        out.push(Piece {
            region: clipped
                .iter()
                .map(|r| r.iter().map(|&p| f.to_world(p)).collect())
                .collect(),
            tile: [[u0, v0], [u1, v0], [u1, v1], [u0, v1]].map(|p| f.to_world(p)),
            full: area >= tile_area - AREA_EPS,
            area,
            size,
        });
    }
    out
}

/// Plus grand reste d'un rectangle `o` dont on a coupé `p` dans un coin (coupe en guillotine).
fn remainder(o: [f64; 2], p: [f64; 2]) -> Option<[f64; 2]> {
    let a = [o[0], o[1] - p[1]];
    let b = [o[0] - p[0], o[1]];
    let best = if a[0] * a[1] >= b[0] * b[1] { a } else { b };
    (best[0] > 1.0 && best[1] > 1.0).then_some(best)
}

/// Quantités d'un calepinage (REQ-05) ; avec le réemploi, chaque coupe est prise dans la plus
/// petite chute où elle tient, dans le même sens (REQ-06).
pub fn counts(l: &FloorLayout, pieces: &[Piece]) -> Counts {
    let tile_area = l.tile[0] * l.tile[1];
    let min_cut = l.min_cut.unwrap_or(DEFAULT_MIN_CUT);
    let full = pieces.iter().filter(|p| p.full).count();
    let mut cuts: Vec<usize> = (0..pieces.len()).filter(|&i| !pieces[i].full).collect();
    // Les plus grandes coupes d'abord : leurs chutes servent aux petites.
    cuts.sort_by(|&a, &b| pieces[b].area.total_cmp(&pieces[a].area).then(a.cmp(&b)));
    let mut offcuts: Vec<[f64; 2]> = Vec::new();
    let (mut new_tiles, mut reused) = (0, 0);
    let eps = 1e-6;
    for &i in &cuts {
        let s = pieces[i].size;
        let slot = l
            .reuse_offcuts
            .then(|| {
                offcuts
                    .iter()
                    .enumerate()
                    .filter(|(_, o)| o[0] + eps >= s[0] && o[1] + eps >= s[1])
                    .min_by(|a, b| (a.1[0] * a.1[1]).total_cmp(&(b.1[0] * b.1[1])))
                    .map(|(k, _)| k)
            })
            .flatten();
        let from = match slot {
            Some(k) => {
                reused += 1;
                offcuts.swap_remove(k)
            }
            None => {
                new_tiles += 1;
                l.tile
            }
        };
        if let Some(r) = remainder(from, s) {
            offcuts.push(r);
        }
    }
    let order_count = full + new_tiles;
    let laid_area: f64 = pieces.iter().map(|p| p.area).sum();
    let order_area = order_count as f64 * tile_area;
    Counts {
        full,
        cut: cuts.len(),
        order_count,
        order_area,
        laid_area,
        waste: (order_area - laid_area).max(0.0),
        reused,
        small_cuts: (0..pieces.len())
            .filter(|&i| !pieces[i].full && pieces[i].width() < min_cut - 1e-9)
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use plancraft_model::ProjectId;

    fn layout(pattern: LayoutPattern, tile: [f64; 2], joint: f64) -> FloorLayout {
        FloorLayout {
            id: ProjectId::nil(),
            room_id: ProjectId::nil(),
            material_id: "tile".into(),
            tile,
            joint,
            pattern,
            offset_ratio: None,
            origin: Some([0.0, 0.0]),
            angle_deg: 0.0,
            reuse_offcuts: false,
            min_cut: None,
        }
    }

    fn room(w: f64, h: f64) -> Region {
        vec![vec![[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]]]
    }

    #[test]
    fn motifs_sans_joint_couvrent_la_piece() {
        for pattern in [
            LayoutPattern::Straight,
            LayoutPattern::Offset,
            LayoutPattern::Diagonal,
            LayoutPattern::Herringbone,
        ] {
            for tile in [[600.0, 600.0], [900.0, 150.0], [700.0, 200.0]] {
                let mut l = layout(pattern, tile, 0.0);
                l.origin = Some([123.0, 77.0]);
                l.angle_deg = 10.0;
                let p = pieces(&l, &room(3100.0, 2300.0));
                let sum: f64 = p.iter().map(|q| q.area).sum();
                assert!(
                    (sum - 3100.0 * 2300.0).abs() < 1.0,
                    "{pattern:?} {tile:?} : {sum}"
                );
            }
        }
    }

    #[test]
    fn joint_retire_de_la_surface_posee() {
        let l = layout(LayoutPattern::Straight, [600.0, 600.0], 3.0);
        let p = pieces(&l, &room(1206.0, 603.0));
        assert_eq!(p.iter().filter(|q| q.full).count(), 2);
        let sum: f64 = p.iter().map(|q| q.area).sum();
        assert!(
            (sum - 2.0 * 360_000.0).abs() < 1.0,
            "joints non posés : {sum}"
        );
    }
}
