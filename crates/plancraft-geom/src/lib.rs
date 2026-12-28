//! Géométrie de PlanCraft : contours des murs et raccords (S03.1).
//!
//! Un mur n'enregistre que ses paramètres (ligne tracée, épaisseur, alignement) ; son contour est
//! **calculé** à partir de tous les murs du niveau :
//!
//! - **L et étoile** (REQ-07) : extrémités confondues à [`TOLERANCE`] près. Autour du nœud, les
//!   murs sont rangés par angle ; deux murs voisins partagent le point d'intersection de leurs
//!   faces en regard. À partir de trois murs, le contour passe aussi par le nœud.
//! - **T** (REQ-08, REQ-09) : extrémité libre posée dans le corps d'un autre mur ; elle s'arrête
//!   sur la face de ce mur tournée vers elle. Le mur touché ne change pas.
//! - **X** (REQ-10) : axes qui se croisent hors des extrémités ; le mur le plus récent perd la
//!   partie recouverte par le plus ancien. Le contour d'ensemble est l'union des murs.
//!
//! Deux faces presque parallèles (moins de [`MIN_JOIN_ANGLE_DEG`]) ne se prolongent pas : le mur
//! est coupé d'équerre.
//!
//! Longueurs en millimètres (INV-8). Sans dépendance au système : compile pour le navigateur.

pub mod annotation;
pub mod batter;
pub mod building;
pub mod ceiling;
pub mod ceiling_roof;
pub mod dimension;
pub mod dropceiling;
pub mod elevation;
pub mod framing;
pub mod geo;
pub mod label;
pub mod layout;
pub mod marker;
pub mod projection;
pub mod railing;
pub mod rect;
pub mod roof;
pub mod roof_skeleton;
pub mod rooms;
pub mod section;
pub mod site;
pub mod siteplan;
pub mod sketch;
pub mod slabs;
pub mod stairs;
pub mod stroke;
pub mod sun;
pub mod temporary;
pub mod transform;
pub mod view3d;
pub mod wall_edit;
pub mod wall_roof;

use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;
use plancraft_model::{
    Band, HingeSide, Niche, Opening, OpeningKind, Wall, WallSide, WallType, WindowSetting,
};

/// Point `[x, y]` en millimètres.
pub type Point = [f64; 2];

/// Tolérance de contact entre murs, en millimètres : constante unique (REQ-07, REQ-08, REQ-12).
pub const TOLERANCE: f64 = 1.0;

/// Angle minimal entre deux murs pour prolonger leurs faces jusqu'à leur intersection.
pub const MIN_JOIN_ANGLE_DEG: f64 = 5.0;

/// Contours calculés des murs d'un niveau.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LevelWalls {
    /// Pour chaque mur (même ordre que l'entrée), ses morceaux : un seul polygone, sauf s'il est
    /// coupé par un mur plus ancien qui le croise. Polygones dans le sens trigonométrique.
    pub pieces: Vec<Vec<Vec<Point>>>,
    /// Pour chaque mur, ses couches de l'extérieur vers l'intérieur (S03.2) ; un mur simple a une
    /// couche (REQ-12). Chaque couche se raccorde à la couche de même rang du mur voisin.
    pub layers: Vec<Vec<LayerShape>>,
    /// Contour d'ensemble : anneaux fermés de l'union des murs (bords extérieurs et trous), sans
    /// les traits intérieurs des raccords.
    pub outline: Vec<Vec<Point>>,
}

/// Couche d'un mur raccordée.
#[derive(Debug, Clone, PartialEq)]
pub struct LayerShape {
    /// Matériau ; `None` pour un mur simple.
    pub material_id: Option<String>,
    pub load_bearing: bool,
    /// Morceaux de la couche (plusieurs si un mur plus ancien la croise).
    pub polygons: Vec<Vec<Point>>,
}

/// Contour d'un mur simple seul (extrémités d'équerre), sens trigonométrique.
pub fn wall_rectangle(w: &Wall) -> Vec<Point> {
    wall_rectangle_typed(w, &[])
}

/// Contour d'un mur seul avec son type (extrémités d'équerre).
pub fn wall_rectangle_typed(w: &Wall, types: &[WallType]) -> Vec<Point> {
    let g = Geo::of(w);
    let b = w.bands(types);
    let (lo, hi) = (b[0].lo, b[b.len() - 1].hi);
    ccw(vec![
        g.at(w.start, lo),
        g.at(w.end, lo),
        g.at(w.end, hi),
        g.at(w.start, hi),
    ])
}

/// Contours et raccords des murs simples d'un niveau.
pub fn level_walls(walls: &[Wall]) -> LevelWalls {
    level_walls_typed(walls, &[])
}

/// Contours et raccords de tous les murs d'un niveau, couches comprises.
pub fn level_walls_typed(walls: &[Wall], types: &[WallType]) -> LevelWalls {
    walls_joined(walls, types, true)
}

/// Morceaux de chaque mur d'un niveau, raccords d'angle et croisements compris, sans les
/// percements des ouvertures : volume d'un mur que l'export IFC perce ensuite par ses propres
/// ouvertures (S12.2).
pub fn level_walls_uncut(walls: &[Wall], types: &[WallType]) -> Vec<Vec<Vec<Point>>> {
    walls_joined(walls, types, false).pieces
}

fn walls_joined(walls: &[Wall], types: &[WallType], cut_openings: bool) -> LevelWalls {
    let bands: Vec<Vec<Band>> = walls.iter().map(|w| w.bands(types)).collect();
    let ctx = Ctx {
        walls,
        geo: walls.iter().map(Geo::of).collect(),
        bounds: bands
            .iter()
            .map(|b| {
                let mut v: Vec<f64> = b.iter().map(|x| x.lo).collect();
                v.push(b[b.len() - 1].hi);
                v
            })
            .collect(),
        scale: walls.iter().map(|w| w.end_scale(types)).collect(),
    };
    let mut polygons: Vec<Vec<Point>> = Vec::with_capacity(walls.len());
    let mut layer_polys: Vec<Vec<Vec<Point>>> = Vec::with_capacity(walls.len());
    for i in 0..walls.len() {
        let s = ctx.cap(i, End::Start);
        let e = ctx.cap(i, End::End);
        let n = s.points.len();
        let mut poly = vec![s.points[0], e.points[0]];
        poly.extend(e.center);
        poly.push(e.points[n - 1]);
        poly.push(s.points[n - 1]);
        poly.extend(s.center);
        polygons.push(ccw(dedup(poly)));
        layer_polys.push(
            (0..n - 1)
                .map(|k| {
                    ccw(dedup(vec![
                        s.points[k],
                        e.points[k],
                        e.points[k + 1],
                        s.points[k + 1],
                    ]))
                })
                .collect(),
        );
    }
    // Croisements : le mur le plus récent perd la partie commune avec le plus ancien (REQ-10).
    let mut pieces: Vec<Vec<Vec<Point>>> = polygons.iter().map(|p| vec![p.clone()]).collect();
    let mut layers: Vec<Vec<LayerShape>> = layer_polys
        .into_iter()
        .zip(&bands)
        .map(|(polys, b)| {
            polys
                .into_iter()
                .zip(b)
                .map(|(poly, band)| LayerShape {
                    material_id: band.material_id.clone(),
                    load_bearing: band.load_bearing,
                    polygons: vec![poly],
                })
                .collect()
        })
        .collect();
    for j in 0..walls.len() {
        for i in 0..j {
            if crosses(&walls[i], &walls[j]) {
                pieces[j] = difference(&pieces[j], &polygons[i]);
                for l in &mut layers[j] {
                    l.polygons = difference(&l.polygons, &polygons[i]);
                }
            }
        }
    }
    // Percements des ouvertures sur toute l'épaisseur, toutes couches (S03.4/REQ-03).
    for (j, w) in walls.iter().enumerate() {
        if !cut_openings || w.openings.is_empty() {
            continue;
        }
        let f = WallFrame::of(w, types);
        let cuts: Vec<Vec<Point>> = w
            .openings
            .iter()
            .map(|o| {
                let [a, b] = o.span();
                f.rect(a, b, f.lo - TOLERANCE, f.hi + TOLERANCE)
            })
            .collect();
        pieces[j] = difference_all(&pieces[j], &cuts);
        for l in &mut layers[j] {
            l.polygons = difference_all(&l.polygons, &cuts);
        }
    }
    // Niches (S03.6/REQ-03) : creux depuis une face, sur leur profondeur.
    for (j, w) in walls.iter().enumerate() {
        if w.niches.is_empty() {
            continue;
        }
        let f = WallFrame::of(w, types);
        let cuts: Vec<Vec<Point>> = w.niches.iter().map(|n| niche_rect(&f, n)).collect();
        pieces[j] = difference_all(&pieces[j], &cuts);
        for l in &mut layers[j] {
            l.polygons = difference_all(&l.polygons, &cuts);
        }
    }
    let all: Vec<Vec<Point>> = pieces.iter().flatten().cloned().collect();
    let empty: Vec<Vec<Point>> = Vec::new();
    let outline = all
        .overlay(&empty, OverlayRule::Union, FillRule::NonZero)
        .into_iter()
        .flatten()
        .collect();
    LevelWalls {
        pieces,
        layers,
        outline,
    }
}

/// Doublage raccordé (S03.3).
#[derive(Debug, Clone, PartialEq)]
pub struct LiningShape {
    /// Rang du mur hôte et du doublage dans ce mur.
    pub wall: usize,
    pub lining: usize,
    /// Morceaux du doublage (coupé par les murs voisins, les doublages plus anciens et les
    /// ouvertures).
    pub polygons: Vec<Vec<Point>>,
    /// Couches depuis la face du mur : lame d'air, isolant, plaque.
    pub layers: Vec<LayerShape>,
}

/// Doublages des murs d'un niveau. `openings[i]` : intervalles `[début, fin]` (mm le long du
/// tracé du mur `i`) où le doublage s'interrompt (baies, REQ-11) ; manquant = aucun.
pub fn level_linings(
    walls: &[Wall],
    types: &[WallType],
    lw: &LevelWalls,
    openings: &[Vec<[f64; 2]>],
) -> Vec<LiningShape> {
    // Les murs et les doublages plus anciens arrêtent un doublage : angle intérieur raccordé.
    let mut blockers: Vec<Vec<Point>> = lw.pieces.iter().flatten().cloned().collect();
    let mut out = Vec::new();
    for (i, w) in walls.iter().enumerate() {
        let g = Geo::of(w);
        let bands = w.bands(types);
        let (lo, hi) = (bands[0].lo, bands[bands.len() - 1].hi);
        let len = w.length();
        let at = |t: f64, o: f64| {
            [
                w.start[0] + g.d[0] * t + g.n[0] * o,
                w.start[1] + g.d[1] * t + g.n[1] * o,
            ]
        };
        for (k, l) in w.linings.iter().enumerate() {
            let a = l.from.unwrap_or(0.0).clamp(0.0, len);
            let b = l.to.unwrap_or(len).clamp(0.0, len);
            // Intervalles du doublage hors ouvertures.
            let mut spans = vec![[a.min(b), a.max(b)]];
            let own = w.openings.iter().map(Opening::span);
            for o in openings
                .get(i)
                .map(Vec::as_slice)
                .unwrap_or(&[])
                .iter()
                .copied()
                .chain(own)
            {
                spans = spans
                    .into_iter()
                    .flat_map(|[s, e]| {
                        let mut v = Vec::new();
                        if o[0] > s {
                            v.push([s, o[0].min(e)]);
                        }
                        if o[1] < e {
                            v.push([o[1].max(s), e]);
                        }
                        v
                    })
                    .filter(|[s, e]| e - s > TOLERANCE)
                    .collect();
            }
            let (base, dir) = match l.side {
                WallSide::Left => (hi, 1.0),
                WallSide::Right => (lo, -1.0),
            };
            let rects = |o1: f64, o2: f64| -> Vec<Vec<Point>> {
                spans
                    .iter()
                    .map(|&[s, e]| ccw(vec![at(s, o1), at(e, o1), at(e, o2), at(s, o2)]))
                    .collect()
            };
            let total = l.thickness();
            let whole = difference_all(&rects(base, base + dir * total), &blockers);
            let mut depth = 0.0;
            let layers = l
                .layers()
                .into_iter()
                .map(|(m, t)| {
                    let (o1, o2) = (base + dir * depth, base + dir * (depth + t));
                    depth += t;
                    LayerShape {
                        material_id: Some(m.to_owned()),
                        load_bearing: false,
                        polygons: difference_all(&rects(o1, o2), &blockers),
                    }
                })
                .collect();
            blockers.extend(whole.iter().cloned());
            out.push(LiningShape {
                wall: i,
                lining: k,
                polygons: whole,
                layers,
            });
        }
    }
    out
}

/// Repère d'un mur : départ, direction, normale (à gauche du tracé) et faces `lo` (droite) et
/// `hi` (gauche), en mm depuis la ligne tracée. Sert aux ouvertures et à leurs symboles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallFrame {
    pub origin: Point,
    pub d: Point,
    pub n: Point,
    pub lo: f64,
    pub hi: f64,
}

impl WallFrame {
    pub fn of(w: &Wall, types: &[WallType]) -> Self {
        let g = Geo::of(w);
        let bands = w.bands(types);
        // Mur d'épaisseur variable (S03.7) : enveloppe des deux extrémités.
        let k = w.end_scale(types);
        let (lo, hi) = (bands[0].lo, bands[bands.len() - 1].hi);
        Self {
            origin: w.start,
            d: g.d,
            n: g.n,
            lo: lo.min(lo * k),
            hi: hi.max(hi * k),
        }
    }

    /// Point à `t` mm le long du tracé et `o` mm le long de la normale.
    pub fn at(&self, t: f64, o: f64) -> Point {
        [
            self.origin[0] + self.d[0] * t + self.n[0] * o,
            self.origin[1] + self.d[1] * t + self.n[1] * o,
        ]
    }

    /// Rectangle `[t1, t2] × [o1, o2]`, sens trigonométrique.
    pub fn rect(&self, t1: f64, t2: f64, o1: f64, o2: f64) -> Vec<Point> {
        ccw(vec![
            self.at(t1, o1),
            self.at(t2, o1),
            self.at(t2, o2),
            self.at(t1, o2),
        ])
    }

    /// Face vers laquelle donne `side` (décalage le long de la normale).
    pub fn face(&self, side: WallSide) -> f64 {
        match side {
            WallSide::Left => self.hi,
            WallSide::Right => self.lo,
        }
    }
}

/// Bande `[o1, o2]` (décalage le long de la normale) creusée par une niche : depuis sa face sur
/// sa profondeur (S03.6). Face gauche = `hi`.
pub fn niche_band(f: &WallFrame, n: &Niche) -> [f64; 2] {
    match n.side {
        WallSide::Left => [f.hi - n.depth, f.hi],
        WallSide::Right => [f.lo, f.lo + n.depth],
    }
}

/// Rectangle de découpe d'une niche, débordant de la face pour une différence nette.
fn niche_rect(f: &WallFrame, n: &Niche) -> Vec<Point> {
    let [o1, o2] = niche_band(f, n);
    let [a, b] = n.span();
    match n.side {
        WallSide::Left => f.rect(a, b, o1, o2 + TOLERANCE),
        WallSide::Right => f.rect(a, b, o1 - TOLERANCE, o2),
    }
}

/// Contour en plan du creux d'une niche dans son mur.
pub fn niche_outline(w: &Wall, types: &[WallType], n: &Niche) -> Vec<Point> {
    let f = WallFrame::of(w, types);
    let [o1, o2] = niche_band(&f, n);
    let [a, b] = n.span();
    f.rect(a, b, o1, o2)
}

/// Épaisseur du logement d'une porte à galandage, en mm, centré dans le mur.
pub const POCKET_DEPTH: f64 = 50.0;

/// Intervalle `[début, fin]` le long du tracé du logement d'une porte à galandage, du côté de
/// `hinge_side`, long d'un vantail (S03.4/REQ-07) ; `None` pour les autres portes.
pub fn pocket_span(o: &Opening) -> Option<[f64; 2]> {
    if o.kind != OpeningKind::Pocket {
        return None;
    }
    let leaf = o.leaf_width();
    Some(match o.hinge_side {
        HingeSide::Start => [o.offset - leaf, o.offset],
        HingeSide::End => [o.offset + o.width, o.offset + o.width + leaf],
    })
}

/// Contour du logement d'une porte à galandage dans son mur.
pub fn pocket_outline(w: &Wall, types: &[WallType], o: &Opening) -> Option<Vec<Point>> {
    let [a, b] = pocket_span(o)?;
    let f = WallFrame::of(w, types);
    let mid = (f.lo + f.hi) / 2.0;
    Some(f.rect(a, b, mid - POCKET_DEPTH / 2.0, mid + POCKET_DEPTH / 2.0))
}

/// Épaisseur dessinée d'une menuiserie de fenêtre, en mm.
pub const WINDOW_DEPTH: f64 = 70.0;

/// Bande `[o1, o2]` (décalage le long de la normale) de la menuiserie d'une fenêtre selon sa
/// position dans le mur : intérieur = face gauche du tracé (S03.5/REQ-09).
pub fn window_band(f: &WallFrame, o: &Opening) -> Option<[f64; 2]> {
    if !o.kind.is_window() {
        return None;
    }
    let depth = WINDOW_DEPTH.min(f.hi - f.lo);
    Some(match o.setting.unwrap_or_default() {
        WindowSetting::Inner => [f.hi - depth, f.hi],
        WindowSetting::Outer => [f.lo, f.lo + depth],
        WindowSetting::Middle => {
            let mid = (f.lo + f.hi) / 2.0;
            [mid - depth / 2.0, mid + depth / 2.0]
        }
    })
}

/// Contour en plan de la menuiserie d'une fenêtre, sur la largeur du tableau.
pub fn window_outline(w: &Wall, types: &[WallType], o: &Opening) -> Option<Vec<Point>> {
    let f = WallFrame::of(w, types);
    let [o1, o2] = window_band(&f, o)?;
    let [a, b] = o.span();
    Some(f.rect(a, b, o1, o2))
}

/// Accrochage de l'extrémité `p` d'une cloison tracée depuis `from` (S03.3/REQ-03) : point de la
/// face de mur la plus proche, à moins de `tolerance` de `p`, pris sur la ligne de la cloison
/// pour ne jamais changer sa direction. Un mur dans l'alignement accroche par son extrémité, sur
/// l'axe ; un mur parallèle n'accroche pas.
pub fn snap_end(
    p: Point,
    from: Point,
    walls: &[Wall],
    types: &[WallType],
    tolerance: f64,
) -> Option<Point> {
    let (vx, vy) = (p[0] - from[0], p[1] - from[1]);
    let length = vx.hypot(vy);
    if length < TOLERANCE {
        return None;
    }
    let u = [vx / length, vy / length];
    // Distance à la cible, puis déplacement signé de `p` le long de la cloison : à distance égale,
    // la face rencontrée la première.
    let mut best: Option<(f64, f64)> = None;
    let mut offer = |distance: f64, shift: f64| {
        if distance > tolerance || shift.abs() > MAX_SNAP_SHIFT * tolerance || shift <= -length {
            return;
        }
        let nearer = best.is_none_or(|(d, m)| {
            distance < d - DISTANCE_TIE || (distance < d + DISTANCE_TIE && shift < m)
        });
        if nearer {
            best = Some((distance, shift));
        }
    };
    for w in walls {
        let g = Geo::of(w);
        let (t, s) = (dot(sub(p, w.start), g.d), dot(sub(p, w.start), g.n));
        let (along, across) = (dot(u, g.d), dot(u, g.n));
        if across.abs() * length < TOLERANCE {
            // Parallèle : seul un mur dans l'alignement compte, par son bout.
            if s.abs() <= TOLERANCE {
                for end in [0.0, w.length()] {
                    let shift = (end - t) * along.signum();
                    offer(shift.abs(), shift);
                }
            }
            continue;
        }
        let bands = w.bands(types);
        for o in [bands[0].lo, bands[bands.len() - 1].hi] {
            let shift = (o - s) / across;
            let at = t + shift * along;
            if at >= -TOLERANCE && at <= w.length() + TOLERANCE {
                offer((o - s).abs(), shift);
            }
        }
    }
    best.map(|(_, m)| [p[0] + u[0] * m, p[1] + u[1] * m])
}

/// Déplacement le plus long d'une extrémité accrochée, en tolérances d'accrochage : une cloison
/// presque parallèle à une face la rejoindrait trop loin du point donné.
const MAX_SNAP_SHIFT: f64 = 2.0;
/// Écart sous lequel deux cibles d'accrochage sont à la même distance, en mm.
const DISTANCE_TIE: f64 = 1e-6;

/// Aire signée d'un polygone (positive dans le sens trigonométrique).
pub fn signed_area(poly: &[Point]) -> f64 {
    let n = poly.len();
    (0..n)
        .map(|i| {
            let (a, b) = (poly[i], poly[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        / 2.0
}

/// Rectangle englobant `[xmin, ymin, xmax, ymax]` de polygones.
pub fn bbox<'a>(points: impl IntoIterator<Item = &'a Point>) -> Option<[f64; 4]> {
    points.into_iter().fold(None, |b, p| {
        Some(match b {
            None => [p[0], p[1], p[0], p[1]],
            Some(b) => [
                b[0].min(p[0]),
                b[1].min(p[1]),
                b[2].max(p[0]),
                b[3].max(p[1]),
            ],
        })
    })
}

// --- calcul ---------------------------------------------------------------------------------

/// Repère d'un mur : direction unitaire `d` du tracé et normale gauche `n`.
#[derive(Debug, Clone, Copy)]
struct Geo {
    d: Point,
    n: Point,
}

impl Geo {
    fn of(w: &Wall) -> Self {
        let len = w.length().max(f64::MIN_POSITIVE);
        let d = [(w.end[0] - w.start[0]) / len, (w.end[1] - w.start[1]) / len];
        Self {
            d,
            n: [-d[1], d[0]],
        }
    }

    /// Point de la face décalée de `off` le long de la normale, au droit de `p`.
    fn at(&self, p: Point, off: f64) -> Point {
        [p[0] + self.n[0] * off, p[1] + self.n[1] * off]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    Start,
    End,
}

impl End {
    fn other(self) -> Self {
        match self {
            End::Start => End::End,
            End::End => End::Start,
        }
    }
}

/// Extrémité d'un mur : un point par limite de couche (de la face basse à la face haute), et
/// le nœud éventuel (étoile).
struct Cap {
    points: Vec<Point>,
    center: Option<Point>,
}

/// Face d'un mur : droite passant par `p`, de direction `d`.
#[derive(Debug, Clone, Copy)]
struct Line {
    p: Point,
    d: Point,
}

/// Face au décalage `off` au départ, `off × scale` à la fin (mur d'épaisseur variable, S03.7).
fn face(w: &Wall, g: &Geo, off: f64, scale: f64) -> Line {
    let p = g.at(w.start, off);
    if (scale - 1.0).abs() < 1e-12 {
        return Line { p, d: g.d };
    }
    let q = g.at(w.end, off * scale);
    let v = sub(q, p);
    let len = v[0].hypot(v[1]).max(f64::MIN_POSITIVE);
    Line {
        p,
        d: [v[0] / len, v[1] / len],
    }
}

fn point(w: &Wall, end: End) -> Point {
    match end {
        End::Start => w.start,
        End::End => w.end,
    }
}

fn dist(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn cross(a: Point, b: Point) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

pub(crate) fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

pub(crate) fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}

/// Les deux directions font moins de [`MIN_JOIN_ANGLE_DEG`] (ou sont presque opposées).
fn nearly_parallel(a: Point, b: Point) -> bool {
    cross(a, b).abs() < MIN_JOIN_ANGLE_DEG.to_radians().sin()
}

/// Intersection de deux droites non parallèles.
fn intersect(a: Line, b: Line) -> Point {
    let t = cross(sub(b.p, a.p), b.d) / cross(a.d, b.d);
    [a.p[0] + a.d[0] * t, a.p[1] + a.d[1] * t]
}

/// Murs du niveau, repères et limites de couches (décalages croissants, faces comprises).
struct Ctx<'a> {
    walls: &'a [Wall],
    geo: Vec<Geo>,
    /// Limites de couches au départ ; à la fin, multipliées par `scale` (S03.7).
    bounds: Vec<Vec<f64>>,
    scale: Vec<f64>,
}

/// Bras d'un mur au départ d'un nœud : direction sortante et passage décalage → distance à la
/// face gauche (dans le sens sortant).
#[derive(Clone, Copy)]
struct Arm {
    wall: usize,
    end: End,
    u: Point,
}

impl Ctx<'_> {
    fn faces(&self, i: usize) -> [f64; 2] {
        let b = &self.bounds[i];
        [b[0], b[b.len() - 1]]
    }

    fn line(&self, i: usize, off: f64) -> Line {
        face(&self.walls[i], &self.geo[i], off, self.scale[i])
    }

    /// Facteur des décalages à l'extrémité `end` du mur `i`.
    fn sc(&self, i: usize, end: End) -> f64 {
        match end {
            End::Start => 1.0,
            End::End => self.scale[i],
        }
    }

    fn arm(&self, (wall, end): (usize, End)) -> Arm {
        let d = self.geo[wall].d;
        let u = match end {
            End::Start => d,
            End::End => [-d[0], -d[1]],
        };
        Arm { wall, end, u }
    }

    /// Décalage de la ligne du bras à la distance `s` de sa face gauche (sens sortant).
    fn offset_from_left(&self, a: Arm, s: f64) -> f64 {
        let k = self.sc(a.wall, a.end);
        let [lo, hi] = self.faces(a.wall).map(|o| o * k);
        let s = s.clamp(0.0, hi - lo);
        match a.end {
            End::Start => hi - s,
            End::End => (lo + s) / k,
        }
    }

    /// Décalage de la ligne du bras à la distance `s` de sa face droite (sens sortant).
    fn offset_from_right(&self, a: Arm, s: f64) -> f64 {
        let k = self.sc(a.wall, a.end);
        let [lo, hi] = self.faces(a.wall).map(|o| o * k);
        let s = s.clamp(0.0, hi - lo);
        match a.end {
            End::Start => lo + s,
            End::End => (hi - s) / k,
        }
    }

    /// Extrémité `end` du mur `i`, raccordée aux murs voisins.
    fn cap(&self, i: usize, end: End) -> Cap {
        let w = &self.walls[i];
        let g = &self.geo[i];
        let p = point(w, end);
        let bounds = &self.bounds[i];
        let k = self.sc(i, end);
        let square = Cap {
            points: bounds.iter().map(|&o| g.at(p, o * k)).collect(),
            center: None,
        };
        // Extrémités des autres murs au même endroit (nœud).
        let mut members: Vec<(usize, End)> = vec![(i, end)];
        for (j, other) in self.walls.iter().enumerate() {
            if j == i {
                continue;
            }
            for e in [End::Start, End::End] {
                if dist(point(other, e), p) <= TOLERANCE {
                    members.push((j, e));
                }
            }
        }
        if members.len() >= 2 {
            return self.node_cap(&members, square);
        }
        // Extrémité posée dans le corps d'un autre mur : raccord en T. Si l'autre mur finit lui aussi dans
        // celui-ci, aucun ne passe : leurs bouts, à moins d'une épaisseur l'un de l'autre, forment un angle.
        let hosts: Vec<usize> = (0..self.walls.len())
            .filter(|&j| j != i && self.lands_in(i, p, j))
            .collect();
        let meets = |j: usize| {
            let ends = [End::Start, End::End].map(|e| (e, point(&self.walls[j], e)));
            let met = ends.into_iter().find(|&(_, q)| {
                self.lands_in(j, q, i) && dist(p, q) < dist(q, point(w, end.other()))
            });
            met.filter(|&(_, q)| self.free_end(j, q)).map(|m| (j, m.0))
        };
        let corner: Vec<(usize, End)> = hosts.iter().filter_map(|&j| meets(j)).collect();
        let through = hosts.iter().find(|&&j| corner.iter().all(|&(k, _)| k != j));
        let Some(&j) = through else {
            if corner.is_empty() {
                return square;
            }
            members.extend(corner);
            return self.node_cap(&members, square);
        };
        // Face du mur touché tournée vers le reste du mur qui s'y arrête : toutes les couches s'y
        // arrêtent.
        let host = &self.walls[j];
        let hg = &self.geo[j];
        let [hlo, hhi] = self.faces_at(j, dot(sub(p, host.start), hg.d));
        let side = dot(sub(point(w, end.other()), host.start), hg.n);
        let [flo, fhi] = self.faces(j);
        let off = if side >= (hlo + hhi) / 2.0 { fhi } else { flo };
        let target = self.line(j, off);
        Cap {
            points: bounds
                .iter()
                .map(|&o| intersect(self.line(i, o), target))
                .collect(),
            center: None,
        }
    }

    /// Faces du mur `j` à la distance `t` de son départ.
    fn faces_at(&self, j: usize, t: f64) -> [f64; 2] {
        let length = self.walls[j].length().max(f64::MIN_POSITIVE);
        let f = 1.0 + (self.scale[j] - 1.0) * (t / length);
        self.faces(j).map(|o| o * f.clamp(0.0, f64::MAX))
    }

    /// L'extrémité `p` du mur `i` est dans le corps du mur `j`, qui ne lui est pas parallèle.
    fn lands_in(&self, i: usize, p: Point, j: usize) -> bool {
        let (host, hg) = (&self.walls[j], &self.geo[j]);
        if nearly_parallel(self.geo[i].d, hg.d) {
            return false;
        }
        let rel = sub(p, host.start);
        let (t, s) = (dot(rel, hg.d), dot(rel, hg.n));
        let [lo, hi] = self.faces_at(j, t);
        t >= -TOLERANCE
            && t <= host.length() + TOLERANCE
            && s >= lo - TOLERANCE
            && s <= hi + TOLERANCE
    }

    /// Aucun autre mur que `j` ne finit exactement en `q`.
    fn free_end(&self, j: usize, q: Point) -> bool {
        let mut others = self.walls.iter().enumerate().filter(|(k, _)| *k != j);
        others.all(|(_, w)| dist(w.start, q) > TOLERANCE && dist(w.end, q) > TOLERANCE)
    }

    /// Raccord au nœud formé par `members` (le premier est l'extrémité calculée). Chaque limite
    /// de couche rejoint la limite à la même distance de la face en regard du voisin : à
    /// composition égale, couche porteuse contre couche porteuse et doublage contre doublage.
    fn node_cap(&self, members: &[(usize, End)], square: Cap) -> Cap {
        let mut arms: Vec<(usize, Arm)> =
            members.iter().map(|&m| self.arm(m)).enumerate().collect();
        arms.sort_by(|a, b| {
            let angle = |u: Point| u[1].atan2(u[0]);
            angle(a.1.u).total_cmp(&angle(b.1.u)).then(a.0.cmp(&b.0))
        });
        let m = arms.len();
        let k = arms
            .iter()
            .position(|a| a.0 == 0)
            .expect("extrémité dans le nœud");
        let me = arms[k].1;
        let next = arms[(k + 1) % m].1;
        let prev = arms[(k + m - 1) % m].1;
        let i = me.wall;
        let k = self.sc(i, me.end);
        let [lo, hi] = self.faces(i).map(|o| o * k);
        let total = hi - lo;
        let points = self.bounds[i]
            .iter()
            .zip(&square.points)
            .map(|(&o, &sq)| {
                // Distance à la face gauche du bras.
                let s = match me.end {
                    End::Start => hi - o,
                    End::End => o * k - lo,
                };
                // Moitié gauche : avec le voisin suivant ; moitié droite : avec le précédent.
                if s <= total / 2.0 {
                    if nearly_parallel(me.u, next.u) {
                        return sq;
                    }
                    let off = self.offset_from_right(next, s);
                    intersect(self.line(i, o), self.line(next.wall, off))
                } else {
                    if nearly_parallel(me.u, prev.u) {
                        return sq;
                    }
                    let off = self.offset_from_left(prev, total - s);
                    intersect(self.line(i, o), self.line(prev.wall, off))
                }
            })
            .collect();
        let center = (m >= 3).then(|| {
            let n = m as f64;
            let sum = members.iter().fold([0.0, 0.0], |s, &(j, e)| {
                let q = point(&self.walls[j], e);
                [s[0] + q[0], s[1] + q[1]]
            });
            [sum[0] / n, sum[1] / n]
        });
        Cap { points, center }
    }
}

/// Les axes des deux murs se croisent loin de leurs extrémités (croisement en X).
fn crosses(a: &Wall, b: &Wall) -> bool {
    let (da, db) = (sub(a.end, a.start), sub(b.end, b.start));
    let den = cross(da, db);
    if den.abs() < f64::EPSILON {
        return false;
    }
    let ab = sub(b.start, a.start);
    let t = cross(ab, db) / den;
    let u = cross(ab, da) / den;
    let (la, lb) = (a.length(), b.length());
    t * la > TOLERANCE
        && (1.0 - t) * la > TOLERANCE
        && u * lb > TOLERANCE
        && (1.0 - u) * lb > TOLERANCE
}

/// `pieces` moins `clip`.
fn difference(pieces: &[Vec<Point>], clip: &[Point]) -> Vec<Vec<Point>> {
    difference_all(pieces, &[clip.to_vec()])
}

/// `pieces` moins l'union de `clips` (polygones dans le sens trigonométrique).
fn difference_all(pieces: &[Vec<Point>], clips: &[Vec<Point>]) -> Vec<Vec<Point>> {
    if clips.is_empty() || pieces.is_empty() {
        return pieces.to_vec();
    }
    let clip = clips.to_vec();
    pieces
        .to_vec()
        .overlay(&clip, OverlayRule::Difference, FillRule::NonZero)
        .into_iter()
        .filter_map(|shape| shape.into_iter().next())
        .map(ccw)
        .collect()
}

/// Retire les sommets confondus (à 1 µm près).
fn dedup(mut poly: Vec<Point>) -> Vec<Point> {
    poly.dedup_by(|a, b| dist(*a, *b) < 1e-6);
    while poly.len() > 1 && dist(poly[0], poly[poly.len() - 1]) < 1e-6 {
        poly.pop();
    }
    poly
}

/// Met un polygone dans le sens trigonométrique.
fn ccw(mut poly: Vec<Point>) -> Vec<Point> {
    if signed_area(&poly) < 0.0 {
        poly.reverse();
    }
    poly
}

/// Distance d'un point à un segment, en mm.
pub(crate) fn segment_distance(p: Point, a: Point, b: Point) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len2 = dx * dx + dy * dy;
    let t = if len2 == 0.0 {
        0.0
    } else {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0)
    };
    (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
}
