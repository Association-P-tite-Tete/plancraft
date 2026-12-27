//! Plans de travail, découpes et crédences de cuisine (S10.2) : `kitchen.worktop.create`,
//! `kitchen.worktop.update`, `kitchen.worktop.delete`, `kitchen.worktop.restore`,
//! `kitchen.cutout.add`, `kitchen.cutout.delete`, `kitchen.backsplash.create`,
//! `kitchen.backsplash.delete`.
//!
//! Un plan de travail ([`Worktop`]) ne garde que ses réglages et la liste des meubles bas qu'il
//! couvre. Son contour se calcule à la lecture ([`geometry`]) : union des emprises des meubles
//! couverts, prolongées du débord avant et, aux extrémités libres, des débords latéraux, moins les
//! murs (REQ-01 à REQ-03). Il suit donc les meubles qui bougent ; un meuble supprimé sort de la
//! liste et un meuble bas posé contre un meuble couvert y entre ([`sync`], REQ-04).
//!
//! Les meubles sont regroupés en branches par orientation (un L en a deux, un U trois). La plus
//! longue branche passe d'un seul tenant ; les autres viennent buter contre elle : chaque contact
//! est un joint d'angle (REQ-03). Un morceau plus long que la longueur maximale du matériau reçoit
//! des joints proposés à intervalles égaux, signalés par `worktop_too_long` (REQ-09).
//!
//! Les découpes sont des rectangles orientés comme le meuble qu'elles surplombent (REQ-05) ; une
//! découpe hors du plan est refusée, une découpe trop près du bord est signalée (REQ-06). La
//! crédence longe les bords du plan qui touchent un mur, du dessus du plan jusqu'au dessous des
//! meubles hauts à défaut de hauteur (REQ-07).

use std::sync::OnceLock;

use plancraft_geom::rooms::Region;
use plancraft_geom::slabs::{area, difference, ring_region, union};
use plancraft_geom::{signed_area, Point, WallFrame};
use plancraft_model::{
    Backsplash, Cabinet, CabinetKind, Cutout, CutoutKind, Level, Project, ProjectId, WallType,
    Worktop,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::file::Nothing;
use crate::kitchen::{overlap, row_of, to_level, RowKind};
use crate::project::Workspace;
use crate::wall::{invalid, level_not_found};
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Registry};

/// Jeu de contact, en mm.
const TOUCH: f64 = 1.0;
/// Tolérance d'alignement de deux bords, en mm.
const ALIGN: f64 = 0.5;

// --- Catalogue -------------------------------------------------------------------------------

/// Valeurs par défaut des plans de travail.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Defaults {
    pub material: String,
    pub front_overhang: f64,
    pub side_overhang: f64,
    pub min_cutout_edge: f64,
    pub max_length: f64,
    pub backsplash_height: f64,
    pub backsplash_thickness: f64,
}

/// Matériau de plan de travail : épaisseur courante et longueur maximale d'un morceau.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WorktopMaterial {
    pub id: String,
    pub thickness: f64,
    pub max_length: f64,
}

/// Catalogue des plans de travail (`data/kitchen/worktops.json`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Catalog {
    #[serde(default)]
    pub comment: String,
    pub defaults: Defaults,
    pub materials: Vec<WorktopMaterial>,
}

/// Catalogue fourni.
pub fn catalog() -> &'static Catalog {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| {
        serde_json::from_str(include_str!("../../../data/kitchen/worktops.json"))
            .expect("data/kitchen/worktops.json valide")
    })
}

fn material(id: &str) -> Option<&'static WorktopMaterial> {
    catalog().materials.iter().find(|m| m.id == id)
}

/// Longueur maximale d'un morceau du plan `w` : la sienne, sinon celle de son matériau, sinon
/// celle du catalogue.
pub fn max_length(w: &Worktop) -> f64 {
    w.max_length
        .or_else(|| {
            w.material_id
                .as_deref()
                .and_then(material)
                .map(|m| m.max_length)
        })
        .unwrap_or(catalog().defaults.max_length)
}

/// Distance minimale entre une découpe et le bord du plan `w`.
pub fn min_cutout_edge(w: &Worktop) -> f64 {
    w.min_cutout_edge
        .unwrap_or(catalog().defaults.min_cutout_edge)
}

/// Nom d'un matériau de plan de travail dans la langue `lang`.
pub fn material_name(lang: &str, id: &str) -> String {
    crate::i18n::translate(
        lang,
        &format!("kitchen-worktop-material-{}", id.replace('_', "-")),
        &serde_json::Map::new(),
    )
}

// --- Géométrie -------------------------------------------------------------------------------

fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}
fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
fn len(a: Point) -> f64 {
    a[0].hypot(a[1])
}
fn lerp(a: Point, b: Point, t: f64) -> Point {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}
fn round2(p: Point) -> Point {
    p.map(|v| (v * 100.0).round() / 100.0)
}
fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

/// Meuble posé au sol de la rangée basse : seul un tel meuble porte un plan de travail.
pub fn is_base(c: &Cabinet) -> bool {
    c.elevation <= 0.0 && row_of(c.kind) == RowKind::Base
}

/// Point du niveau `p` dans le repère local du meuble `c` (+y = devant).
pub(crate) fn local(c: &Cabinet, p: Point) -> Point {
    let up = crate::object::front(c.rotation_deg);
    let right = [up[1], -up[0]];
    let d = sub(p, c.point);
    [dot(d, right), dot(d, up)]
}

/// `p` est dans l'emprise de `c`, à `tol` près.
pub(crate) fn inside(c: &Cabinet, p: Point, tol: f64) -> bool {
    let q = local(c, p);
    q[0].abs() <= c.width / 2.0 + tol && q[1].abs() <= c.depth / 2.0 + tol
}

/// Meubles couverts par `w`, dans l'ordre de sa liste (les absents sont ignorés).
pub fn covered<'a>(level: &'a Level, w: &Worktop) -> Vec<&'a Cabinet> {
    w.cabinet_ids
        .iter()
        .filter_map(|id| level.cabinets.iter().find(|c| c.id == *id))
        .collect()
}

/// Rectangle couvert au-dessus du meuble `c` : emprise prolongée du débord avant et, sur chaque
/// côté libre (aucun autre meuble couvert contre lui), du débord latéral.
fn cover_rect(c: &Cabinet, others: &[&Cabinet], w: &Worktop) -> Vec<Point> {
    let (hw, hd) = (c.width / 2.0, c.depth / 2.0);
    let free = |s: f64| {
        let probe = to_level(c, [s * (hw + 2.0 * TOUCH), 0.0]);
        !others
            .iter()
            .any(|o| o.id != c.id && inside(o, probe, TOUCH))
    };
    let l = if free(-1.0) { w.side_overhangs[0] } else { 0.0 };
    let r = if free(1.0) { w.side_overhangs[1] } else { 0.0 };
    let f = w.front_overhang;
    [
        [-hw - l, -hd],
        [hw + r, -hd],
        [hw + r, hd + f],
        [-hw - l, hd + f],
    ]
    .iter()
    .map(|q| to_level(c, *q))
    .collect()
}

/// Murs du niveau, en une région.
fn walls_region(level: &Level, types: &[WallType]) -> Region {
    let rects: Vec<Region> = level
        .walls
        .iter()
        .map(|w| {
            let f = WallFrame::of(w, types);
            ring_region(&f.rect(0.0, w.length(), f.lo, f.hi))
        })
        .collect();
    union(&rects)
}

/// Anneaux d'une région sans points doublés ni alignés.
fn clean(region: Region) -> Region {
    region
        .into_iter()
        .map(|ring| {
            let mut pts: Vec<Point> = Vec::new();
            for p in ring {
                if pts.last().is_none_or(|q| len(sub(p, *q)) > 0.01) {
                    pts.push(p);
                }
            }
            if pts.len() > 1 && len(sub(pts[0], pts[pts.len() - 1])) <= 0.01 {
                pts.pop();
            }
            loop {
                let n = pts.len();
                if n < 3 {
                    break;
                }
                let k = (0..n).find(|&i| {
                    let (a, b, c) = (pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n]);
                    let (u, v) = (sub(b, a), sub(c, b));
                    (u[0] * v[1] - u[1] * v[0]).abs() <= 1e-3 * len(u).max(len(v)).max(1.0)
                });
                match k {
                    Some(i) => {
                        pts.remove(i);
                    }
                    None => break,
                }
            }
            pts
        })
        .filter(|r| r.len() >= 3 && signed_area(r).abs() > 1.0)
        .collect()
}

/// Distance de `p` au segment `[a, b]`.
fn point_segment(p: Point, a: Point, b: Point) -> f64 {
    let ab = sub(b, a);
    let l2 = dot(ab, ab);
    let t = if l2 == 0.0 {
        0.0
    } else {
        (dot(sub(p, a), ab) / l2).clamp(0.0, 1.0)
    };
    len(sub(p, lerp(a, b, t)))
}

fn cross(a: Point, b: Point) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

/// Distance entre deux segments (nulle s'ils se coupent).
fn segment_segment(a0: Point, a1: Point, b0: Point, b1: Point) -> f64 {
    let (r, s) = (sub(a1, a0), sub(b1, b0));
    let d = cross(r, s);
    if d.abs() > 1e-12 {
        let t = cross(sub(b0, a0), s) / d;
        let u = cross(sub(b0, a0), r) / d;
        if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
            return 0.0;
        }
    }
    point_segment(a0, b0, b1)
        .min(point_segment(a1, b0, b1))
        .min(point_segment(b0, a0, a1))
        .min(point_segment(b1, a0, a1))
}

fn edges(region: &Region) -> impl Iterator<Item = (Point, Point)> + '_ {
    region.iter().flat_map(|ring| {
        let n = ring.len();
        (0..n).map(move |i| (ring[i], ring[(i + 1) % n]))
    })
}

/// Parties communes des bords de `a` et de `b` (bords alignés qui se recouvrent), fusionnées.
fn shared(a: &Region, b: &Region) -> Vec<[Point; 2]> {
    let mut out: Vec<[Point; 2]> = Vec::new();
    for (f0, f1) in edges(a) {
        let fl = len(sub(f1, f0));
        if fl < 1e-6 {
            continue;
        }
        let dir = [(f1[0] - f0[0]) / fl, (f1[1] - f0[1]) / fl];
        for (e0, e1) in edges(b) {
            let off = |p: Point| cross(dir, sub(p, f0)).abs();
            if off(e0) > ALIGN || off(e1) > ALIGN {
                continue;
            }
            let (t0, t1) = (dot(sub(e0, f0), dir), dot(sub(e1, f0), dir));
            let (lo, hi) = (t0.min(t1).max(0.0), t0.max(t1).min(fl));
            if hi - lo > TOUCH {
                out.push([lerp(f0, f1, lo / fl), lerp(f0, f1, hi / fl)]);
            }
        }
    }
    merge_segments(out)
}

/// Segments alignés qui se touchent ou se recouvrent, réunis.
fn merge_segments(mut segs: Vec<[Point; 2]>) -> Vec<[Point; 2]> {
    loop {
        let mut merged = false;
        'outer: for i in 0..segs.len() {
            for j in i + 1..segs.len() {
                let [a0, a1] = segs[i];
                let [b0, b1] = segs[j];
                let al = len(sub(a1, a0));
                if al < 1e-9 {
                    continue;
                }
                let dir = [(a1[0] - a0[0]) / al, (a1[1] - a0[1]) / al];
                let off = |p: Point| cross(dir, sub(p, a0)).abs();
                if off(b0) > ALIGN || off(b1) > ALIGN {
                    continue;
                }
                let t = |p: Point| dot(sub(p, a0), dir);
                let (lo_b, hi_b) = (t(b0).min(t(b1)), t(b0).max(t(b1)));
                if lo_b > al + TOUCH || hi_b < -TOUCH {
                    continue;
                }
                let (lo, hi) = (lo_b.min(0.0), hi_b.max(al));
                let at = |s: f64| [a0[0] + dir[0] * s, a0[1] + dir[1] * s];
                segs[i] = [at(lo), at(hi)];
                segs.remove(j);
                merged = true;
                break 'outer;
            }
        }
        if !merged {
            return segs;
        }
    }
}

/// Rectangle d'une découpe dans le repère du niveau.
pub fn cutout_rect(c: &Cutout) -> Vec<Point> {
    let up = crate::object::front(c.rotation_deg);
    let right = [up[1], -up[0]];
    let (hw, hd) = (c.width / 2.0, c.depth / 2.0);
    [[-hw, -hd], [hw, -hd], [hw, hd], [-hw, hd]]
        .iter()
        .map(|q| {
            [
                c.center[0] + right[0] * q[0] + up[0] * q[1],
                c.center[1] + right[1] * q[0] + up[1] * q[1],
            ]
        })
        .collect()
}

/// Joint d'un plan de travail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum JointKind {
    /// Contact de deux branches d'un L ou d'un U (REQ-03).
    Corner,
    /// Joint proposé dans un morceau trop long pour le matériau (REQ-09).
    Length,
}

/// Joint : segment qui coupe le plan, en mm du niveau.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Joint {
    pub kind: JointKind,
    pub from: [f64; 2],
    pub to: [f64; 2],
}

/// Avertissement d'un plan de travail.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct WorktopWarning {
    /// `worktop_too_long`, `cutout_too_close_to_edge`, `cutout_outside_worktop` ou
    /// `cutout_reduced`.
    pub code: &'static str,
    pub worktop_id: ProjectId,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cutout_id: Option<ProjectId>,
    /// Distance de la découpe au bord, en mm.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub distance: Option<f64>,
    /// Distance minimale réglée, en mm.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    /// Longueur du morceau, en mm.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub length: Option<f64>,
    /// Longueur maximale du matériau, en mm.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_length: Option<f64>,
    /// Découpe réduite faute de place : largeur et profondeur percées, en mm.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub depth: Option<f64>,
    /// Largeur et profondeur courantes de cette découpe, en mm.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usual_width: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usual_depth: Option<f64>,
}

impl WorktopWarning {
    fn new(code: &'static str, worktop_id: ProjectId) -> Self {
        Self {
            code,
            worktop_id,
            cutout_id: None,
            distance: None,
            min: None,
            length: None,
            max_length: None,
            width: None,
            depth: None,
            usual_width: None,
            usual_depth: None,
        }
    }

    /// `cutout_reduced` si la découpe `size` est plus petite que sa taille courante.
    pub(crate) fn reduced(
        worktop_id: ProjectId,
        cutout_id: ProjectId,
        size: [f64; 2],
        usual: [f64; 2],
    ) -> Option<Self> {
        (0..2).any(|i| size[i] < usual[i] - 0.5).then(|| Self {
            cutout_id: Some(cutout_id),
            width: Some(size[0].round()),
            depth: Some(size[1].round()),
            usual_width: Some(usual[0]),
            usual_depth: Some(usual[1]),
            ..Self::new("cutout_reduced", worktop_id)
        })
    }
}

/// Géométrie calculée d'un plan de travail.
#[derive(Debug, Clone, Default)]
pub struct Geometry {
    /// Contour du plan, découpes non comprises.
    pub outline: Region,
    /// Morceaux : un par branche (dans l'ordre de pose : la plus longue d'abord).
    pub pieces: Vec<Region>,
    pub joints: Vec<Joint>,
    /// Dessous et dessus du plan au-dessus du sol fini, en mm.
    pub bottom: f64,
    pub top: f64,
    /// Rectangles des découpes, dans l'ordre de `Worktop::cutouts`.
    pub cutouts: Vec<Vec<Point>>,
    /// Bords du plan contre un mur (pied de la crédence).
    pub wall_edges: Vec<[Point; 2]>,
    /// Hauteur de la crédence (réglée ou jusqu'aux meubles hauts), s'il y en a une.
    pub backsplash_height: Option<f64>,
    /// Panneaux de crédence en plan (épaisseur comprise).
    pub backsplash: Vec<Vec<Point>>,
    pub warnings: Vec<WorktopWarning>,
}

/// Géométrie du plan de travail `w` du niveau `level`.
pub fn geometry(level: &Level, types: &[WallType], w: &Worktop) -> Geometry {
    let cabs = covered(level, w);
    let mut g = Geometry::default();
    if cabs.is_empty() {
        return g;
    }
    g.bottom = cabs
        .iter()
        .map(|c| c.elevation + c.height)
        .fold(f64::MIN, f64::max);
    g.top = g.bottom + w.thickness;
    let walls = walls_region(level, types);
    let rects: Vec<Vec<Point>> = cabs.iter().map(|c| cover_rect(c, &cabs, w)).collect();
    let all = union(&rects.iter().map(|r| ring_region(r)).collect::<Vec<_>>());
    g.outline = clean(difference(&all, &walls));

    // Branches : meubles de même orientation.
    struct Leg {
        u: Point,
        raw: Region,
        extent: f64,
        first: usize,
    }
    let mut legs: Vec<(i64, Vec<usize>)> = Vec::new();
    for (i, c) in cabs.iter().enumerate() {
        let key = ((c.rotation_deg.rem_euclid(360.0) * 2.0).round() as i64).rem_euclid(720);
        match legs.iter_mut().find(|(k, _)| *k == key) {
            Some((_, v)) => v.push(i),
            None => legs.push((key, vec![i])),
        }
    }
    let mut legs: Vec<Leg> = legs
        .into_iter()
        .map(|(_, idx)| {
            let up = crate::object::front(cabs[idx[0]].rotation_deg);
            let u = [up[1], -up[0]];
            let raw = union(
                &idx.iter()
                    .map(|&i| ring_region(&rects[i]))
                    .collect::<Vec<_>>(),
            );
            let (lo, hi) = raw
                .iter()
                .flatten()
                .fold((f64::MAX, f64::MIN), |(lo, hi), p| {
                    (lo.min(dot(*p, u)), hi.max(dot(*p, u)))
                });
            Leg {
                u,
                raw,
                extent: hi - lo,
                first: idx[0],
            }
        })
        .collect();
    legs.sort_by(|a, b| {
        b.extent
            .total_cmp(&a.extent)
            .then_with(|| a.first.cmp(&b.first))
    });
    let mut taken = walls;
    for leg in &legs {
        let piece = clean(difference(&leg.raw, &taken));
        taken = union(&[taken, leg.raw.clone()]);
        g.pieces.push(piece);
    }
    // Joints d'angle (REQ-03).
    for i in 0..g.pieces.len() {
        for j in i + 1..g.pieces.len() {
            for [a, b] in shared(&g.pieces[i], &g.pieces[j]) {
                g.joints.push(Joint {
                    kind: JointKind::Corner,
                    from: round2(a),
                    to: round2(b),
                });
            }
        }
    }
    // Morceaux trop longs (REQ-09) : joints proposés à intervalles égaux.
    let max = max_length(w);
    for (leg, piece) in legs.iter().zip(&g.pieces) {
        if piece.is_empty() {
            continue;
        }
        let u = leg.u;
        let v = [-u[1], u[0]];
        let (lo, hi) = piece
            .iter()
            .flatten()
            .fold((f64::MAX, f64::MIN), |(lo, hi), p| {
                (lo.min(dot(*p, u)), hi.max(dot(*p, u)))
            });
        let length = hi - lo;
        if length <= max + ALIGN {
            continue;
        }
        let n = (length / max).ceil() as usize;
        for k in 1..n {
            let uc = lo + length * k as f64 / n as f64;
            let mut vs: Vec<f64> = Vec::new();
            for (a, b) in edges(piece) {
                let (da, db) = (dot(a, u) - uc, dot(b, u) - uc);
                if (da <= 0.0 && db >= 0.0 || da >= 0.0 && db <= 0.0) && (da - db).abs() > 1e-12 {
                    vs.push(dot(lerp(a, b, da / (da - db)), v));
                }
            }
            if vs.is_empty() {
                continue;
            }
            let (vlo, vhi) = vs
                .iter()
                .fold((f64::MAX, f64::MIN), |(lo, hi), x| (lo.min(*x), hi.max(*x)));
            let at = |s: f64| [u[0] * uc + v[0] * s, u[1] * uc + v[1] * s];
            g.joints.push(Joint {
                kind: JointKind::Length,
                from: round2(at(vlo)),
                to: round2(at(vhi)),
            });
        }
        let mut warn = WorktopWarning::new("worktop_too_long", w.id);
        warn.length = Some(round1(length));
        warn.max_length = Some(max);
        g.warnings.push(warn);
    }
    // Découpes (REQ-05, REQ-06).
    let min = min_cutout_edge(w);
    for c in &w.cutouts {
        let rect = cutout_rect(c);
        if area(&difference(&ring_region(&rect), &g.outline)) > 1.0 {
            let mut warn = WorktopWarning::new("cutout_outside_worktop", w.id);
            warn.cutout_id = Some(c.id);
            g.warnings.push(warn);
        } else {
            let n = rect.len();
            let d = edges(&g.outline)
                .flat_map(|(a, b)| {
                    let rect = &rect;
                    (0..n).map(move |i| segment_segment(rect[i], rect[(i + 1) % n], a, b))
                })
                .fold(f64::MAX, f64::min);
            if d < min - 1e-6 {
                let mut warn = WorktopWarning::new("cutout_too_close_to_edge", w.id);
                warn.cutout_id = Some(c.id);
                warn.distance = Some(round1(d));
                warn.min = Some(min);
                g.warnings.push(warn);
            }
        }
        g.cutouts.push(rect);
    }
    // Bords contre les murs et crédence (REQ-07).
    g.wall_edges = shared(&walls_region(level, types), &g.outline);
    if let Some(b) = &w.backsplash {
        let height = b.height.unwrap_or_else(|| {
            level
                .cabinets
                .iter()
                .filter(|c| !is_base(c) && c.kind != CabinetKind::Tall && c.elevation > g.top)
                .filter(|c| plancraft_geom::ceiling::contains(&g.outline, c.point))
                .map(|c| c.elevation - g.top)
                .fold(None, |m: Option<f64>, x| Some(m.map_or(x, |m| m.min(x))))
                .unwrap_or(catalog().defaults.backsplash_height)
        });
        g.backsplash_height = Some(round1(height));
        for [a, b2] in &g.wall_edges {
            let d = sub(*b2, *a);
            let l = len(d);
            if l < 1e-9 {
                continue;
            }
            let mut n = [-d[1] / l, d[0] / l];
            let mid = lerp(*a, *b2, 0.5);
            if !plancraft_geom::ceiling::contains(&g.outline, [mid[0] + n[0], mid[1] + n[1]]) {
                n = [-n[0], -n[1]];
            }
            let t = b.thickness;
            g.backsplash.push(vec![
                *a,
                *b2,
                [b2[0] + n[0] * t, b2[1] + n[1] * t],
                [a[0] + n[0] * t, a[1] + n[1] * t],
            ]);
        }
    }
    g
}

// --- Suivi des meubles (REQ-04) --------------------------------------------------------------

/// Suite de toute commande modifiante (REQ-04) : un meuble supprimé sort des plans qui le
/// couvraient ; un meuble bas nouvellement posé contre un meuble couvert, à la même hauteur et
/// libre de tout autre plan, y entre. Le contour se recalcule ensuite à la lecture.
pub fn sync(before: &Workspace, after: &mut Workspace) -> Vec<(String, Inverse)> {
    let mut steps = Vec::new();
    for (name, doc) in after.docs.iter_mut() {
        let p = &mut doc.project;
        let old = before.docs.get(name).map(|d| &d.project);
        for level in p.levels.iter_mut() {
            if level.worktops.is_empty() {
                continue;
            }
            let Some(prev) = old.and_then(|o| o.levels.iter().find(|l| l.id == level.id)) else {
                continue;
            };
            if prev.cabinets == level.cabinets {
                continue;
            }
            let mut worktops = level.worktops.clone();
            for w in worktops.iter_mut() {
                w.cabinet_ids
                    .retain(|id| level.cabinets.iter().any(|c| c.id == *id));
            }
            let fresh: Vec<&Cabinet> = level
                .cabinets
                .iter()
                .filter(|c| is_base(c) && !prev.cabinets.iter().any(|x| x.id == c.id))
                .collect();
            loop {
                let mut grown = false;
                for c in &fresh {
                    if worktops.iter().any(|w| w.cabinet_ids.contains(&c.id)) {
                        continue;
                    }
                    let fp = crate::kitchen::footprint(c);
                    let host = worktops.iter().position(|w| {
                        covered(level, w).iter().any(|n| {
                            ((n.elevation + n.height) - (c.elevation + c.height)).abs() <= TOUCH
                                && crate::kitchen::overlap(
                                    &fp,
                                    &crate::kitchen::footprint(n),
                                    -TOUCH,
                                )
                        })
                    });
                    if let Some(k) = host {
                        worktops[k].cabinet_ids.push(c.id);
                        grown = true;
                    }
                }
                if !grown {
                    break;
                }
            }
            if worktops == level.worktops {
                continue;
            }
            level.worktops = worktops;
            steps.push((
                name.clone(),
                restore(name.clone(), prev.id, prev.worktops.clone()),
            ));
        }
    }
    steps
}

// --- Recherche, annulation -------------------------------------------------------------------

fn worktop_not_found(id: ProjectId) -> CommandError {
    CommandError::new("worktop_not_found")
        .param("worktop_id", id.to_string())
        .at("/worktop_id")
}

pub(crate) fn find(p: &Project, id: ProjectId) -> Result<(usize, usize), CommandError> {
    p.levels
        .iter()
        .enumerate()
        .find_map(|(li, l)| {
            l.worktops
                .iter()
                .position(|w| w.id == id)
                .map(|wi| (li, wi))
        })
        .ok_or_else(|| worktop_not_found(id))
}

/// Identifiant déjà pris par un plan, une découpe ou une crédence.
pub(crate) fn taken(p: &Project, id: ProjectId) -> bool {
    p.levels.iter().flat_map(|l| &l.worktops).any(|w| {
        w.id == id
            || w.cutouts.iter().any(|c| c.id == id)
            || w.backsplash.as_ref().is_some_and(|b| b.id == id)
    })
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    pub doc: String,
    pub level_id: ProjectId,
    /// Plans de travail du niveau, tels quels.
    pub worktops: Vec<Worktop>,
}

pub(crate) fn restore(doc: String, level_id: ProjectId, worktops: Vec<Worktop>) -> Inverse {
    Inverse::new(
        WorktopRestore::NAME,
        RestoreInput {
            doc,
            level_id,
            worktops,
        },
    )
}

pub struct WorktopRestore;
impl CommandInfo for WorktopRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "kitchen.worktop.restore";
    const SUMMARY_KEY: &'static str = "kitchen-worktop-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

impl Mutation<Workspace> for WorktopRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let level = p
            .levels
            .iter_mut()
            .find(|l| l.id == input.level_id)
            .ok_or_else(|| level_not_found(input.level_id))?;
        let before = std::mem::replace(&mut level.worktops, input.worktops);
        Ok(Done {
            output: Nothing {},
            inverse: restore(input.doc, input.level_id, before),
        })
    }
}

// --- Contrôles -------------------------------------------------------------------------------

fn finite_min(
    command: &str,
    v: Option<f64>,
    min: f64,
    strict: bool,
    at: &str,
) -> Result<(), CommandError> {
    match v {
        Some(v) if !v.is_finite() || v < min || (strict && v <= min) => Err(invalid(command, at)),
        _ => Ok(()),
    }
}

fn check_material(p: &Project, id: Option<&str>, at: &str) -> Result<(), CommandError> {
    match id {
        Some(id) if material(id).is_none() && !crate::material::exists(p, id) => {
            Err(CommandError::new("material_not_found")
                .param("material_id", id.to_owned())
                .at(at.to_owned()))
        }
        _ => Ok(()),
    }
}

/// Contrôle les meubles à couvrir : tous existants, sur un même niveau, meubles bas posés au sol,
/// sans doublon ni plan déjà posé dessus (hors `skip`). Rend l'indice du niveau.
fn check_cabinets(
    command: &str,
    p: &Project,
    ids: &[ProjectId],
    skip: Option<ProjectId>,
) -> Result<usize, CommandError> {
    if ids.is_empty() {
        return Err(invalid(command, "/cabinet_ids"));
    }
    let mut level = None;
    for (i, id) in ids.iter().enumerate() {
        let at = format!("/cabinet_ids/{i}");
        let (li, c) = p
            .levels
            .iter()
            .enumerate()
            .find_map(|(li, l)| l.cabinets.iter().find(|c| c.id == *id).map(|c| (li, c)))
            .ok_or_else(|| {
                CommandError::new("cabinet_not_found")
                    .param("cabinet_id", id.to_string())
                    .at(at.clone())
            })?;
        if level.is_some_and(|l| l != li) || !is_base(c) || ids[..i].contains(id) {
            return Err(invalid(command, &at));
        }
        let elsewhere = p.levels[li]
            .worktops
            .iter()
            .any(|w| Some(w.id) != skip && w.cabinet_ids.contains(id));
        if elsewhere {
            return Err(invalid(command, &at));
        }
        level = Some(li);
    }
    Ok(level.unwrap_or(0))
}

// --- Sorties -----------------------------------------------------------------------------------

fn ring_out(r: &[Point]) -> Vec<[f64; 2]> {
    r.iter().map(|p| round2(*p)).collect()
}

/// Plus grand anneau d'une région.
fn main_ring(region: &Region) -> Vec<[f64; 2]> {
    region
        .iter()
        .max_by(|a, b| signed_area(a).abs().total_cmp(&signed_area(b).abs()))
        .map(|r| ring_out(r))
        .unwrap_or_default()
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct WorktopOutput {
    pub worktop_id: ProjectId,
    /// Contour du plan (son plus grand morceau d'un seul tenant), en mm du niveau.
    pub polygon: Vec<[f64; 2]>,
    /// Tous les anneaux du contour (plusieurs si des meubles couverts ne se touchent pas).
    pub polygons: Vec<Vec<[f64; 2]>>,
    pub joints: Vec<Joint>,
    /// Dessus du plan au-dessus du sol fini, en mm.
    pub top: f64,
    pub warnings: Vec<WorktopWarning>,
}

fn worktop_output(p: &Project, li: usize, wi: usize) -> WorktopOutput {
    let level = &p.levels[li];
    let w = &level.worktops[wi];
    let g = geometry(level, &p.wall_types, w);
    WorktopOutput {
        worktop_id: w.id,
        polygon: main_ring(&g.outline),
        polygons: g.outline.iter().map(|r| ring_out(r)).collect(),
        joints: g.joints,
        top: round1(g.top),
        warnings: g.warnings,
    }
}

// --- kitchen.worktop.create ------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateInput {
    pub doc: String,
    /// Meubles bas couverts (d'un même niveau).
    pub cabinet_ids: Vec<ProjectId>,
    /// Épaisseur en mm ; par défaut celle du matériau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thickness_mm: Option<f64>,
    /// Débord avant en mm (20 par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub front_overhang: Option<f64>,
    /// Débords latéraux gauche et droite aux extrémités libres, en mm (0 par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side_overhangs: Option<[f64; 2]>,
    /// Matériau : du catalogue des plans (`laminate` par défaut) ou des matériaux du projet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material_id: Option<String>,
    /// Longueur maximale d'un morceau en mm ; par défaut celle du matériau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_length_mm: Option<f64>,
    /// Distance minimale d'une découpe au bord en mm (50 par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_cutout_edge_mm: Option<f64>,
    /// Identifiant imposé (rejeu de l'historique).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktop_id: Option<ProjectId>,
}

pub struct WorktopCreate;
impl CommandInfo for WorktopCreate {
    type Input = CreateInput;
    type Output = WorktopOutput;
    const NAME: &'static str = "kitchen.worktop.create";
    const SUMMARY_KEY: &'static str = "kitchen-worktop-create-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "cabinet_not_found",
        "material_not_found",
        "invalid_input",
    ];
}

fn check_settings(
    command: &str,
    thickness: Option<f64>,
    front: Option<f64>,
    sides: Option<[f64; 2]>,
    max_len: Option<f64>,
    min_edge: Option<f64>,
) -> Result<(), CommandError> {
    finite_min(command, thickness, 0.0, true, "/thickness_mm")?;
    finite_min(command, front, 0.0, false, "/front_overhang")?;
    if let Some(s) = sides {
        finite_min(command, Some(s[0]), 0.0, false, "/side_overhangs/0")?;
        finite_min(command, Some(s[1]), 0.0, false, "/side_overhangs/1")?;
    }
    finite_min(command, max_len, 0.0, true, "/max_length_mm")?;
    finite_min(command, min_edge, 0.0, false, "/min_cutout_edge_mm")
}

impl Mutation<Workspace> for WorktopCreate {
    fn run(
        &self,
        input: CreateInput,
        ws: &mut Workspace,
    ) -> Result<Done<WorktopOutput>, CommandError> {
        check_settings(
            Self::NAME,
            input.thickness_mm,
            input.front_overhang,
            input.side_overhangs,
            input.max_length_mm,
            input.min_cutout_edge_mm,
        )?;
        let fresh = ws.new_id();
        let p = &mut ws.doc_mut(&input.doc)?.project;
        check_material(p, input.material_id.as_deref(), "/material_id")?;
        let li = check_cabinets(Self::NAME, p, &input.cabinet_ids, None)?;
        let id = input.worktop_id.unwrap_or(fresh);
        if taken(p, id) {
            return Err(invalid(Self::NAME, "/worktop_id"));
        }
        let d = &catalog().defaults;
        let mat = input
            .material_id
            .clone()
            .unwrap_or_else(|| d.material.clone());
        let thickness = input
            .thickness_mm
            .or_else(|| material(&mat).map(|m| m.thickness))
            .or_else(|| material(&d.material).map(|m| m.thickness))
            .unwrap_or(38.0);
        let w = Worktop {
            id,
            cabinet_ids: input.cabinet_ids.clone(),
            thickness,
            front_overhang: input.front_overhang.unwrap_or(d.front_overhang),
            side_overhangs: input
                .side_overhangs
                .unwrap_or([d.side_overhang, d.side_overhang]),
            material_id: Some(mat),
            max_length: input.max_length_mm,
            min_cutout_edge: input.min_cutout_edge_mm,
            cutouts: Vec::new(),
            backsplash: None,
        };
        let level_id = p.levels[li].id;
        let before = p.levels[li].worktops.clone();
        p.levels[li].worktops.push(w);
        let wi = p.levels[li].worktops.len() - 1;
        Ok(Done {
            output: worktop_output(p, li, wi),
            inverse: restore(input.doc, level_id, before),
        })
    }

    fn recorded_input(&self, input: &Value, output: &WorktopOutput) -> Value {
        let mut v = input.clone();
        v["worktop_id"] = Value::String(output.worktop_id.to_string());
        v
    }
}

// --- kitchen.worktop.update ------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateInput {
    pub doc: String,
    pub worktop_id: ProjectId,
    /// Nouvelle liste des meubles couverts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cabinet_ids: Option<Vec<ProjectId>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thickness_mm: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub front_overhang: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side_overhangs: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_length_mm: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_cutout_edge_mm: Option<f64>,
}

pub struct WorktopUpdate;
impl CommandInfo for WorktopUpdate {
    type Input = UpdateInput;
    type Output = WorktopOutput;
    const NAME: &'static str = "kitchen.worktop.update";
    const SUMMARY_KEY: &'static str = "kitchen-worktop-update-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "worktop_not_found",
        "cabinet_not_found",
        "material_not_found",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for WorktopUpdate {
    fn run(
        &self,
        input: UpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<WorktopOutput>, CommandError> {
        check_settings(
            Self::NAME,
            input.thickness_mm,
            input.front_overhang,
            input.side_overhangs,
            input.max_length_mm,
            input.min_cutout_edge_mm,
        )?;
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, wi) = find(p, input.worktop_id)?;
        check_material(p, input.material_id.as_deref(), "/material_id")?;
        if let Some(ids) = &input.cabinet_ids {
            let l = check_cabinets(Self::NAME, p, ids, Some(input.worktop_id))?;
            if l != li {
                return Err(invalid(Self::NAME, "/cabinet_ids"));
            }
        }
        let level_id = p.levels[li].id;
        let before = p.levels[li].worktops.clone();
        let w = &mut p.levels[li].worktops[wi];
        if let Some(ids) = input.cabinet_ids {
            w.cabinet_ids = ids;
        }
        if let Some(m) = input.material_id {
            if input.thickness_mm.is_none() {
                if let Some(cat) = material(&m) {
                    w.thickness = cat.thickness;
                }
            }
            w.material_id = Some(m);
        }
        if let Some(t) = input.thickness_mm {
            w.thickness = t;
        }
        if let Some(f) = input.front_overhang {
            w.front_overhang = f;
        }
        if let Some(s) = input.side_overhangs {
            w.side_overhangs = s;
        }
        if let Some(m) = input.max_length_mm {
            w.max_length = Some(m);
        }
        if let Some(m) = input.min_cutout_edge_mm {
            w.min_cutout_edge = Some(m);
        }
        Ok(Done {
            output: worktop_output(p, li, wi),
            inverse: restore(input.doc, level_id, before),
        })
    }
}

// --- kitchen.worktop.delete ------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    pub doc: String,
    pub worktop_id: ProjectId,
}

pub struct WorktopDelete;
impl CommandInfo for WorktopDelete {
    type Input = DeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "kitchen.worktop.delete";
    const SUMMARY_KEY: &'static str = "kitchen-worktop-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "worktop_not_found"];
}

impl Mutation<Workspace> for WorktopDelete {
    fn run(&self, input: DeleteInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, wi) = find(p, input.worktop_id)?;
        let level_id = p.levels[li].id;
        let before = p.levels[li].worktops.clone();
        p.levels[li].worktops.remove(wi);
        Ok(Done {
            output: Nothing {},
            inverse: restore(input.doc, level_id, before),
        })
    }
}

// --- kitchen.cutout.add ----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CutoutInput {
    pub doc: String,
    pub worktop_id: ProjectId,
    /// `sink` (évier), `hob` (plaque) ou `other`.
    pub kind: CutoutKind,
    /// Centre de la découpe en mm du niveau.
    pub center: [f64; 2],
    /// Largeur le long du plan, en mm ; sans valeur, celle du type, réduite pour tenir dans le
    /// plan.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f64>,
    /// Profondeur en travers du plan, en mm ; sans valeur, comme la largeur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth: Option<f64>,
    /// Orientation ; par défaut celle du meuble sous le centre.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation_deg: Option<f64>,
    /// Identifiant imposé (rejeu de l'historique).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cutout_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CutoutOutput {
    pub cutout_id: ProjectId,
    /// Taille percée, en mm.
    pub width: f64,
    pub depth: f64,
    /// Coins de la découpe en mm du niveau.
    pub polygon: Vec<[f64; 2]>,
    /// `cutout_too_close_to_edge` si la découpe est plus près du bord que le minimum réglé,
    /// `cutout_reduced` si elle a été réduite pour tenir.
    pub warnings: Vec<WorktopWarning>,
}

pub struct CutoutAdd;
impl CommandInfo for CutoutAdd {
    type Input = CutoutInput;
    type Output = CutoutOutput;
    const NAME: &'static str = "kitchen.cutout.add";
    const SUMMARY_KEY: &'static str = "kitchen-cutout-add-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "worktop_not_found",
        "cutout_outside_worktop",
        "cutout_overlap",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for CutoutAdd {
    fn run(
        &self,
        input: CutoutInput,
        ws: &mut Workspace,
    ) -> Result<Done<CutoutOutput>, CommandError> {
        if !input.center.iter().all(|v| v.is_finite()) {
            return Err(invalid(Self::NAME, "/center"));
        }
        finite_min(Self::NAME, input.width, 0.0, true, "/width")?;
        finite_min(Self::NAME, input.depth, 0.0, true, "/depth")?;
        if input.rotation_deg.is_some_and(|r| !r.is_finite()) {
            return Err(invalid(Self::NAME, "/rotation_deg"));
        }
        let fresh = ws.new_id();
        let replaying = ws.replaying();
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, wi) = find(p, input.worktop_id)?;
        let id = input.cutout_id.unwrap_or(fresh);
        if taken(p, id) {
            return Err(invalid(Self::NAME, "/cutout_id"));
        }
        let level_id = p.levels[li].id;
        let before = p.levels[li].worktops.clone();
        let usual = cutout_size(input.kind);
        let [width, depth] = fit_cutout(
            &p.levels[li],
            &p.wall_types,
            wi,
            (input.center, input.rotation_deg),
            [input.width, input.depth],
            usual,
        );
        let reduced = WorktopWarning::reduced(
            input.worktop_id,
            id,
            [width, depth],
            [0, 1].map(|i| [input.width, input.depth][i].unwrap_or(usual[i])),
        );
        let (polygon, mut warnings) = add_cutout(
            p,
            (li, wi),
            Cutout {
                id,
                kind: input.kind,
                center: input.center,
                width,
                depth,
                rotation_deg: 0.0,
            },
            input.rotation_deg,
            replaying,
        )?;
        warnings.extend(reduced);
        Ok(Done {
            output: CutoutOutput {
                cutout_id: id,
                width,
                depth,
                polygon,
                warnings,
            },
            inverse: restore(input.doc, level_id, before),
        })
    }

    fn recorded_input(&self, input: &Value, output: &CutoutOutput) -> Value {
        let mut v = input.clone();
        v["cutout_id"] = Value::String(output.cutout_id.to_string());
        v["width"] = output.width.into();
        v["depth"] = output.depth.into();
        v
    }
}

/// Taille courante d'une découpe : celle de l'appareil du catalogue, 500 × 400 mm sinon.
fn cutout_size(kind: CutoutKind) -> [f64; 2] {
    use plancraft_model::ApplianceKind::{Hob, Sink};
    let appliance = match kind {
        CutoutKind::Sink => Some(Sink),
        CutoutKind::Hob => Some(Hob),
        CutoutKind::Other => None,
    };
    appliance
        .and_then(|k| crate::appliance::entry(k).cutout)
        .unwrap_or([500.0, 400.0])
}

/// Taille d'une découpe centrée en `at` sur le plan `wi` : les mesures `given` telles quelles, les
/// autres au plus `usual`, réduites (de moitié au plus) pour garder la distance minimale au bord et
/// laisser les autres découpes intactes. Trop peu de place : la taille courante, que
/// [`add_cutout`] refuse.
pub(crate) fn fit_cutout(
    level: &Level,
    types: &[WallType],
    wi: usize,
    (center, rotation): ([f64; 2], Option<f64>),
    given: [Option<f64>; 2],
    usual: [f64; 2],
) -> [f64; 2] {
    /// Pas de réduction et matière gardée entre deux découpes, en mm.
    const STEP: f64 = 10.0;
    const BETWEEN: f64 = 20.0;
    let least = usual.map(|v| v / 2.0);
    let size = [0, 1].map(|i| given[i].unwrap_or(usual[i]));
    let w = &level.worktops[wi];
    let outline = geometry(level, types, w).outline;
    let edge = min_cutout_edge(w);
    let rotation_deg = rotation.unwrap_or_else(|| rotation_at(level, w, center));
    let others: Vec<Vec<Point>> = w.cutouts.iter().map(cutout_rect).collect();
    let holds = |[width, depth]: [f64; 2]| {
        let around = |gap: f64| {
            cutout_rect(&Cutout {
                id: ProjectId::nil(),
                kind: CutoutKind::Other,
                center,
                width: width + 2.0 * gap,
                depth: depth + 2.0 * gap,
                rotation_deg,
            })
        };
        let apart = around(BETWEEN);
        area(&difference(&ring_region(&around(edge)), &outline)) <= 1.0
            && !others.iter().any(|o| overlap(&apart, o, TOUCH))
    };
    let largest = |i: usize, other: f64| {
        let mut v = size[i];
        while given[i].is_none() && v >= least[i] {
            if holds(if i == 0 { [v, other] } else { [other, v] }) {
                return Some(v);
            }
            v -= STEP;
        }
        given[i]
    };
    let depth = largest(1, given[0].unwrap_or(least[0]));
    match depth.and_then(|d| largest(0, d).map(|v| [v, d])) {
        Some(fitted) => fitted,
        None => size,
    }
}

/// Orientation du plan `w` sous `center` : celle du meuble couvert à cet endroit, sinon du plus
/// proche.
fn rotation_at(level: &Level, w: &Worktop, center: Point) -> f64 {
    let cabs = covered(level, w);
    cabs.iter()
        .find(|k| {
            let q = local(k, center);
            q[0].abs() <= k.width / 2.0
                && q[1] >= -k.depth / 2.0
                && q[1] <= k.depth / 2.0 + w.front_overhang
        })
        .or_else(|| {
            cabs.iter()
                .min_by(|a, b| len(sub(a.point, center)).total_cmp(&len(sub(b.point, center))))
        })
        .map_or(0.0, |k| k.rotation_deg)
}

/// Perce le plan `wi` du niveau `li` de la découpe `c` (orientation `rotation`, sinon celle du
/// meuble sous son centre) : `cutout_outside_worktop` si elle sort du plan, `cutout_overlap` si
/// elle en touche une autre. `replaying` : l'historique d'un ancien projet garde ses découpes
/// confondues. Rend ses coins et ses avertissements.
pub(crate) fn add_cutout(
    p: &mut Project,
    (li, wi): (usize, usize),
    mut c: Cutout,
    rotation: Option<f64>,
    replaying: bool,
) -> Result<(Vec<[f64; 2]>, Vec<WorktopWarning>), CommandError> {
    let level = &p.levels[li];
    let w = &level.worktops[wi];
    c.rotation_deg = rotation.unwrap_or_else(|| rotation_at(level, w, c.center));
    let outline = geometry(level, &p.wall_types, w).outline;
    if area(&difference(&ring_region(&cutout_rect(&c)), &outline)) > 1.0 {
        return Err(CommandError::new("cutout_outside_worktop")
            .param("worktop_id", w.id.to_string())
            .at("/center"));
    }
    let rect = cutout_rect(&c);
    if !replaying
        && w.cutouts
            .iter()
            .any(|o| overlap(&rect, &cutout_rect(o), TOUCH))
    {
        return Err(CommandError::new("cutout_overlap").at("/center"));
    }
    let id = c.id;
    let polygon = ring_out(&rect);
    p.levels[li].worktops[wi].cutouts.push(c);
    let level = &p.levels[li];
    let warnings = geometry(level, &p.wall_types, &level.worktops[wi])
        .warnings
        .into_iter()
        .filter(|x| x.cutout_id == Some(id))
        .collect();
    Ok((polygon, warnings))
}

// --- kitchen.cutout.delete -------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CutoutDeleteInput {
    pub doc: String,
    pub cutout_id: ProjectId,
}

pub struct CutoutDelete;
impl CommandInfo for CutoutDelete {
    type Input = CutoutDeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "kitchen.cutout.delete";
    const SUMMARY_KEY: &'static str = "kitchen-cutout-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "cutout_not_found"];
}

impl Mutation<Workspace> for CutoutDelete {
    fn run(
        &self,
        input: CutoutDeleteInput,
        ws: &mut Workspace,
    ) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let found = p.levels.iter().enumerate().find_map(|(li, l)| {
            l.worktops.iter().enumerate().find_map(|(wi, w)| {
                w.cutouts
                    .iter()
                    .position(|c| c.id == input.cutout_id)
                    .map(|ci| (li, wi, ci))
            })
        });
        let (li, wi, ci) = found.ok_or_else(|| {
            CommandError::new("cutout_not_found")
                .param("cutout_id", input.cutout_id.to_string())
                .at("/cutout_id")
        })?;
        let level_id = p.levels[li].id;
        let before = p.levels[li].worktops.clone();
        p.levels[li].worktops[wi].cutouts.remove(ci);
        Ok(Done {
            output: Nothing {},
            inverse: restore(input.doc, level_id, before),
        })
    }
}

// --- kitchen.backsplash.create ---------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BacksplashInput {
    pub doc: String,
    pub worktop_id: ProjectId,
    /// Hauteur au-dessus du plan en mm ; par défaut jusqu'au dessous des meubles hauts, ou 600.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height_mm: Option<f64>,
    /// Épaisseur en mm (10 par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thickness_mm: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material_id: Option<String>,
    /// Identifiant imposé (rejeu de l'historique).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backsplash_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct BacksplashOutput {
    pub backsplash_id: ProjectId,
    /// Hauteur retenue en mm.
    pub height: f64,
    /// Bords du plan garnis (pied de la crédence contre les murs), en mm du niveau.
    pub segments: Vec<[[f64; 2]; 2]>,
}

pub struct BacksplashCreate;
impl CommandInfo for BacksplashCreate {
    type Input = BacksplashInput;
    type Output = BacksplashOutput;
    const NAME: &'static str = "kitchen.backsplash.create";
    const SUMMARY_KEY: &'static str = "kitchen-backsplash-create-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "worktop_not_found",
        "material_not_found",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for BacksplashCreate {
    fn run(
        &self,
        input: BacksplashInput,
        ws: &mut Workspace,
    ) -> Result<Done<BacksplashOutput>, CommandError> {
        finite_min(Self::NAME, input.height_mm, 0.0, true, "/height_mm")?;
        finite_min(Self::NAME, input.thickness_mm, 0.0, true, "/thickness_mm")?;
        let fresh = ws.new_id();
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, wi) = find(p, input.worktop_id)?;
        check_material(p, input.material_id.as_deref(), "/material_id")?;
        let id = input.backsplash_id.unwrap_or(fresh);
        let current = p.levels[li].worktops[wi].backsplash.as_ref().map(|b| b.id);
        if Some(id) != current && taken(p, id) {
            return Err(invalid(Self::NAME, "/backsplash_id"));
        }
        let level_id = p.levels[li].id;
        let before = p.levels[li].worktops.clone();
        p.levels[li].worktops[wi].backsplash = Some(Backsplash {
            id,
            height: input.height_mm,
            thickness: input
                .thickness_mm
                .unwrap_or(catalog().defaults.backsplash_thickness),
            material_id: input.material_id.clone(),
        });
        let level = &p.levels[li];
        let g = geometry(level, &p.wall_types, &level.worktops[wi]);
        Ok(Done {
            output: BacksplashOutput {
                backsplash_id: id,
                height: g.backsplash_height.unwrap_or_default(),
                segments: g.wall_edges.iter().map(|s| s.map(round2)).collect(),
            },
            inverse: restore(input.doc, level_id, before),
        })
    }

    fn recorded_input(&self, input: &Value, output: &BacksplashOutput) -> Value {
        let mut v = input.clone();
        v["backsplash_id"] = Value::String(output.backsplash_id.to_string());
        v
    }
}

// --- kitchen.backsplash.delete ---------------------------------------------------------------

pub struct BacksplashDelete;
impl CommandInfo for BacksplashDelete {
    type Input = DeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "kitchen.backsplash.delete";
    const SUMMARY_KEY: &'static str = "kitchen-backsplash-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "worktop_not_found"];
}

impl Mutation<Workspace> for BacksplashDelete {
    fn run(&self, input: DeleteInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, wi) = find(p, input.worktop_id)?;
        let level_id = p.levels[li].id;
        let before = p.levels[li].worktops.clone();
        p.levels[li].worktops[wi].backsplash = None;
        Ok(Done {
            output: Nothing {},
            inverse: restore(input.doc, level_id, before),
        })
    }
}

// --- Liste ---------------------------------------------------------------------------------------

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedCutout {
    pub cutout_id: ProjectId,
    pub kind: CutoutKind,
    pub center: [f64; 2],
    pub width: f64,
    pub depth: f64,
    pub rotation_deg: f64,
    pub polygon: Vec<[f64; 2]>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedBacksplash {
    pub backsplash_id: ProjectId,
    /// Hauteur retenue en mm.
    pub height: f64,
    /// Hauteur réglée ; absente : jusqu'aux meubles hauts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height_set: Option<f64>,
    pub thickness: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub material_id: Option<String>,
    pub segments: Vec<[[f64; 2]; 2]>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedWorktop {
    pub worktop_id: ProjectId,
    pub level_id: ProjectId,
    pub cabinet_ids: Vec<ProjectId>,
    pub thickness: f64,
    pub front_overhang: f64,
    pub side_overhangs: [f64; 2],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub material_id: Option<String>,
    /// Longueur maximale d'un morceau retenue, en mm.
    pub max_length: f64,
    /// Distance minimale d'une découpe au bord retenue, en mm.
    pub min_cutout_edge: f64,
    /// Dessus du plan au-dessus du sol fini, en mm.
    pub top: f64,
    pub polygons: Vec<Vec<[f64; 2]>>,
    pub joints: Vec<Joint>,
    pub cutouts: Vec<ListedCutout>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backsplash: Option<ListedBacksplash>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<WorktopWarning>,
}

/// Plans de travail du niveau, avec leur géométrie calculée (pour `kitchen.list`).
pub fn listed(p: &Project, level: &Level) -> Vec<ListedWorktop> {
    level
        .worktops
        .iter()
        .map(|w| {
            let g = geometry(level, &p.wall_types, w);
            ListedWorktop {
                worktop_id: w.id,
                level_id: level.id,
                cabinet_ids: w.cabinet_ids.clone(),
                thickness: w.thickness,
                front_overhang: w.front_overhang,
                side_overhangs: w.side_overhangs,
                material_id: w.material_id.clone(),
                max_length: max_length(w),
                min_cutout_edge: min_cutout_edge(w),
                top: round1(g.top),
                polygons: g.outline.iter().map(|r| ring_out(r)).collect(),
                joints: g.joints.clone(),
                cutouts: w
                    .cutouts
                    .iter()
                    .zip(&g.cutouts)
                    .map(|(c, r)| ListedCutout {
                        cutout_id: c.id,
                        kind: c.kind,
                        center: c.center,
                        width: c.width,
                        depth: c.depth,
                        rotation_deg: c.rotation_deg,
                        polygon: ring_out(r),
                    })
                    .collect(),
                backsplash: w.backsplash.as_ref().map(|b| ListedBacksplash {
                    backsplash_id: b.id,
                    height: g.backsplash_height.unwrap_or_default(),
                    height_set: b.height,
                    thickness: b.thickness,
                    material_id: b.material_id.clone(),
                    segments: g.wall_edges.iter().map(|s| s.map(round2)).collect(),
                }),
                warnings: g.warnings,
            }
        })
        .collect()
}

/// Matériau du catalogue des plans, nommé dans la langue du projet.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedMaterial {
    pub id: String,
    pub name: String,
    pub thickness: f64,
    pub max_length: f64,
}

pub fn materials(lang: &str) -> Vec<ListedMaterial> {
    catalog()
        .materials
        .iter()
        .map(|m| ListedMaterial {
            id: m.id.clone(),
            name: material_name(lang, &m.id),
            thickness: m.thickness,
            max_length: m.max_length,
        })
        .collect()
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(WorktopCreate)?;
    reg.register_mutation(WorktopUpdate)?;
    reg.register_mutation(WorktopDelete)?;
    reg.register_mutation(WorktopRestore)?;
    reg.register_mutation(CutoutAdd)?;
    reg.register_mutation(CutoutDelete)?;
    reg.register_mutation(BacksplashCreate)?;
    reg.register_mutation(BacksplashDelete)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segments_communs() {
        let a = vec![vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]]];
        let b = vec![vec![[10.0, 2.0], [20.0, 2.0], [20.0, 8.0], [10.0, 8.0]]];
        let s = shared(&a, &b);
        assert_eq!(s.len(), 1);
        assert!((len(sub(s[0][1], s[0][0])) - 6.0).abs() < 1e-9);
    }

    #[test]
    fn distance_segments() {
        assert_eq!(
            segment_segment([0.0, 0.0], [10.0, 0.0], [5.0, -1.0], [5.0, 1.0]),
            0.0
        );
        assert!(
            (segment_segment([0.0, 0.0], [10.0, 0.0], [0.0, 3.0], [10.0, 3.0]) - 3.0).abs() < 1e-9
        );
    }
}
