//! Plafond d'une pièce au droit des lucarnes et des fenêtres de toit de son niveau : il s'arrête
//! au bord de la trémie, dont l'habillage monte jusqu'au toit, et les ouvertures qu'il coupe quand
//! même sont signalées avec la hauteur qui les dégage.
//!
//! Un plafond en pente s'arrête à l'emprise de la lucarne ; sa partie plate, s'il en a une, passe
//! au-dessus de la lucarne tant que le toit de celle-ci monte plus haut. Il s'arrête de même tout
//! autour d'une fenêtre de toit, partie plate comprise. Un plafond plat réglé plus bas que le haut
//! d'une fenêtre reste où il est : c'est un choix, ou une hauteur d'étage à corriger.

use plancraft_model::{Ceiling, CeilingPlane, Level, Project, ProjectId, Room};

use crate::ceiling::{clip, contains};
use crate::roof::{DormerGeometry, DormerPanel, DormerPart, RoofGeometry, P3};
use crate::roof_skeleton::plane_of;
use crate::rooms::Region;
use crate::slabs::{area, difference, intersection, ring_region, union};
use crate::{bbox, segment_distance, Point, WallFrame};

/// Recul du point sondé derrière la face d'un mur, en mm.
const PROBE: f64 = 5.0;
/// Dépassement toléré d'une ouverture au-dessus du plafond, en mm : l'arrondi d'une hauteur saisie.
const TOLERANCE: f64 = 1.0;
/// Écart entre l'habillage et ce qu'il cache, en mm.
const GAP: f64 = 2.0;
/// Dépassement toléré du plafond au-dessus de la sous-face du toit, en mm.
const INTO_ROOF: f64 = 10.0;
/// Hauteur au-dessus du plancher sous laquelle un toit appartient à une construction plus basse, en mm.
const LOW_ROOF: f64 = 500.0;
/// Surface en dessous de laquelle un morceau de plafond est ignoré, en mm².
const SLIVER: f64 = 100.0;

/// Hauteur d'un morceau de plafond.
pub enum Height {
    /// Pan incliné du plafond de la pièce.
    Slope(CeilingPlane),
    Flat(f64),
    /// Sous le toit d'une lucarne : `z = a·x + b·y + c`.
    Lining([f64; 3]),
}

/// Morceau de plafond en pente ou plat.
pub struct Piece {
    pub region: Region,
    pub height: Height,
}

impl Piece {
    pub fn height_at(&self, q: Point) -> f64 {
        match &self.height {
            Height::Slope(c) => c.height_at(q),
            Height::Flat(h) => *h,
            Height::Lining([a, b, c]) => a * q[0] + b * q[1] + c,
        }
    }

    fn sloped(&self) -> bool {
        matches!(self.height, Height::Slope(_))
    }
}

/// Plafond dessiné d'une pièce ; altitudes relatives au plancher du niveau.
#[derive(Default)]
pub struct CeilingShape {
    pub pieces: Vec<Piece>,
    /// Habillage vertical des trémies, tourné vers leur intérieur.
    pub reveals: Vec<Vec<P3>>,
}

/// Zone de chaque pan, là où il est le plus bas, et de la partie plate, dans la pièce.
fn zones(region: &Region, c: &Ceiling) -> Vec<Piece> {
    let Some(b) = bbox(region.iter().flatten()) else {
        return Vec::new();
    };
    let m = 1000.0;
    let big = vec![
        [b[0] - m, b[1] - m],
        [b[2] + m, b[1] - m],
        [b[2] + m, b[3] + m],
        [b[0] - m, b[3] + m],
    ];
    let mut out = Vec::new();
    let mut keep = |k: Vec<Point>, height| {
        if k.len() >= 3 {
            // Pièce ∩ zone du pan = pièce − (pièce − zone).
            let region = difference(region, &difference(region, &ring_region(&k)));
            out.push(Piece { region, height });
        }
    };
    for (i, hi) in c.planes.iter().enumerate() {
        let mut k = big.clone();
        for (j, hj) in c.planes.iter().enumerate() {
            if i != j {
                k = clip(&k, |q| hi.height_at(q) - hj.height_at(q));
            }
        }
        if let Some(m) = c.max_height {
            k = clip(&k, |q| hi.height_at(q) - m);
        }
        keep(k, Height::Slope(hi.clone()));
    }
    if let Some(m) = c.max_height {
        let mut k = big;
        for hi in &c.planes {
            k = clip(&k, |q| m - hi.height_at(q));
        }
        keep(k, Height::Flat(m));
    }
    out
}

/// Trémie d'une lucarne ou d'une fenêtre de toit au-dessus d'une pièce.
struct Hole<'a> {
    region: Region,
    /// Hauteur où s'arrête l'habillage, si la partie plate du plafond le ferme.
    lid: Option<f64>,
    roof: &'a RoofGeometry,
    dormer: Option<&'a DormerGeometry>,
}

impl Hole<'_> {
    /// Fermée par ses propres murs (terrasse rentrante) : pas d'habillage.
    fn walled(&self) -> bool {
        let floor = |d: &DormerGeometry| d.faces.iter().any(|(k, _)| *k == DormerPart::Floor);
        self.dormer.is_some_and(floor)
    }

    /// Côté de direction `d`, la trémie à sa gauche, qui borde une lucarne ailleurs qu'à sa façade.
    fn behind_front(&self, d: Point) -> bool {
        self.dormer.is_some_and(|x| {
            let (_, n) = self.roof.outline[x.plane].frame();
            crate::dot([-d[1], d[0]], n) < 0.99
        })
    }

    /// Altitude où s'arrête l'habillage du côté de direction `d`, la trémie à sa gauche : le toit
    /// de la lucarne, ou celui de la maison pour une fenêtre et devant la façade d'une lucarne.
    fn top(&self, q: Point, d: Point) -> f64 {
        let own = self.dormer.filter(|_| self.behind_front(d));
        let z = own.and_then(|x| {
            if let Some(under) = &x.under {
                return Some(under.at(q));
            }
            let roofs = x.faces.iter().filter(|(k, _)| *k == DormerPart::Roof);
            // Le versant le plus proche, le plus haut à un millimètre près : la découpe de la trémie
            // arrondit ses sommets, et le toit d'une lucarne à fronton commence derrière lui.
            let above = roofs.filter_map(|(_, f)| {
                let (plan, [a, b, c]) = facet(f)?;
                Some((away(&vec![plan], q), a * q[0] + b * q[1] + c))
            });
            let best = above.min_by(|x, y| x.0.total_cmp(&y.0).then(y.1.total_cmp(&x.1)));
            best.map(|x| x.1)
        });
        z.or_else(|| self.roof.top_at(q))
            .unwrap_or(f64::NEG_INFINITY)
    }
}

/// Dessous du toit d'une lucarne au-dessus de `hole` : contours en plan et plans `z = a·x + b·y + c`.
fn soffits(d: &DormerGeometry, hole: &Region) -> Vec<(Vec<Point>, [f64; 3])> {
    let Some(under) = &d.under else {
        let roofs = d.faces.iter().filter(|(k, _)| *k == DormerPart::Roof);
        return roofs.filter_map(|(_, f)| facet(f)).collect();
    };
    let Some([x0, y0, x1, y1]) = bbox(hole.iter().flatten()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (i, own) in under.planes.iter().enumerate() {
        let z = |[a, b, c]: &[f64; 3], q: Point| a * q[0] + b * q[1] + c;
        let mut zone = vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
        for other in under.planes.iter().take(i).chain(&under.planes[i + 1..]) {
            zone = clip(&zone, |q| z(own, q) - z(other, q));
        }
        for (k, floor) in under.floors.iter().enumerate() {
            let mut low = clip(&zone, |q| z(own, q) - z(floor, q));
            for other in under.floors.iter().take(k).chain(&under.floors[k + 1..]) {
                low = clip(&low, |q| z(other, q) - z(floor, q));
            }
            out.push((low, *floor));
        }
        for floor in &under.floors {
            zone = clip(&zone, |q| z(floor, q) - z(own, q));
        }
        out.push((zone, *own));
    }
    out
}

/// Emprise en plan des joues et de la façade épaisses d'une lucarne.
fn walls_of(d: &DormerGeometry) -> Vec<Region> {
    let solids = d.solids.iter().filter(|s| s.panel != DormerPanel::Roof);
    let faces = solids.flat_map(|s| &s.faces);
    faces
        .filter_map(|f| facet(f))
        .map(|(plan, _)| ring_region(&plan))
        .collect()
}

/// Contour en plan et plan `z = a·x + b·y + c` d'une face de toit vue de dessus.
fn facet(face: &[P3]) -> Option<(Vec<Point>, [f64; 3])> {
    let plan: Vec<Point> = face.iter().map(|q| [q[0], q[1]]).collect();
    (crate::signed_area(&plan) > SLIVER).then(|| (plan, plane_of(face)))
}

/// Toits du projet au-dessus du niveau, `all` : les siens, et ceux d'une annexe rangés dans un autre
/// niveau, avec leurs seules lucarnes et fenêtres qui donnent dans ses pièces. Un toit plus bas que son
/// plancher, ou séparé de lui par les pièces d'un étage, n'y donne pas ; un niveau dont le plancher est
/// juste sous le toit ne porte que lui et ne sépare rien.
pub fn over(p: &Project, level: &Level, all: &[RoofGeometry]) -> Vec<RoofGeometry> {
    let gives = |g: &RoofGeometry, ring: &[Point]| {
        let n = ring.len().max(1) as f64;
        let mid = ring
            .iter()
            .fold([0.0; 2], |s, q| [s[0] + q[0] / n, s[1] + q[1] / n]);
        let Some(z) = g.underside_at(mid) else {
            return false;
        };
        let between =
            |l: &&Level| l.elevation > level.elevation + 1.0 && l.elevation + LOW_ROOF < z;
        let mut rooms = p.levels.iter().filter(between).flat_map(|l| &l.rooms);
        z >= level.elevation + LOW_ROOF && !rooms.any(|r| contains(&r.polygon, mid))
    };
    all.iter()
        .filter_map(|g| {
            let mut own = g.clone();
            if g.level_id != level.id {
                own.dormers.retain(|d| gives(g, &d.footprint));
                own.windows.retain(|w| gives(g, &w.footprint));
                if own.dormers.is_empty() && own.windows.is_empty() {
                    return None;
                }
            }
            Some(own)
        })
        .collect()
}

/// Trémies qui percent le plafond en pente de la pièce, dont `slope` est la partie inclinée.
fn holes<'a>(
    level: &Level,
    room: &Room,
    slope: &Region,
    roofs: &'a [RoofGeometry],
) -> Vec<Hole<'a>> {
    let max = room.ceiling.as_ref().and_then(|c| c.max_height);
    let mut out = Vec::new();
    for g in roofs {
        for d in &g.dormers {
            let rings: Vec<Region> = d.openings().map(|r| ring_region(r)).collect();
            // Le plafond va jusqu'au nu intérieur des parois épaisses.
            let open = match (d.solids.is_empty(), union(&rings)) {
                (true, open) => open,
                (false, open) => difference(&open, &union(&walls_of(d))),
            };
            // Une terrasse creusée est dehors : aucun plafond ne la traverse, même plat.
            let floors = d.faces.iter().filter(|(k, _)| *k == DormerPart::Floor);
            let floor = floors.flat_map(|(_, f)| f).map(|q| q[2] - level.elevation);
            let outside = floor.fold(f64::INFINITY, f64::min) < max.unwrap_or(f64::INFINITY);
            let region = match outside {
                true => intersection(&open, &room.polygon),
                false => intersection(&open, slope),
            };
            if area(&region) > SLIVER {
                out.push(Hole {
                    region,
                    lid: max,
                    roof: g,
                    dormer: Some(d),
                });
            }
        }
        for w in &g.windows {
            let ring = ring_region(&w.footprint);
            if area(&intersection(&ring, slope)) > SLIVER
                && crosses(level, g, &w.footprint, max.unwrap_or(f64::INFINITY))
            {
                out.push(Hole {
                    region: intersection(&ring, &room.polygon),
                    lid: None,
                    roof: g,
                    dormer: None,
                });
            }
        }
    }
    out
}

/// Vrai si l'emprise `ring` commence plus bas, sous le toit, que la hauteur `h`.
fn crosses(level: &Level, g: &RoofGeometry, ring: &[Point], h: f64) -> bool {
    let under = ring.iter().filter_map(|q| g.underside_at(*q));
    under.fold(f64::INFINITY, f64::min) - level.elevation < h
}

/// Plafond d'une pièce percé de ses trémies ; `flat` est la hauteur sous plafond du niveau.
pub fn shape(level: &Level, room: &Room, flat: f64, roofs: &[RoofGeometry]) -> CeilingShape {
    let Some(c) = &room.ceiling else {
        return CeilingShape {
            pieces: vec![Piece {
                region: room.polygon.clone(),
                height: Height::Flat(flat),
            }],
            reveals: Vec::new(),
        };
    };
    let mut out = CeilingShape {
        pieces: zones(&room.polygon, c),
        reveals: Vec::new(),
    };
    if roofs
        .iter()
        .all(|g| g.dormers.is_empty() && g.windows.is_empty())
    {
        return out;
    }
    let sloped: Vec<Region> = out
        .pieces
        .iter()
        .filter(|x| x.sloped())
        .map(|x| x.region.clone())
        .collect();
    let holes = holes(level, room, &union(&sloped), roofs);
    if holes.is_empty() {
        return out;
    }
    let all: Vec<Region> = holes.iter().map(|h| h.region.clone()).collect();
    for piece in &mut out.pieces {
        piece.region = difference(&piece.region, &union(&all));
    }
    for h in holes.iter().filter(|h| !h.walled()) {
        // Sous le toit de la lucarne, puis la partie plate là où il monte plus haut.
        let lid = h.lid.unwrap_or(f64::INFINITY);
        let mut lined: Vec<Region> = Vec::new();
        let under = h.dormer.iter().flat_map(|d| soffits(d, &h.region));
        for (mut plan, [a, b, c]) in under {
            let z = [a, b, c - level.elevation - GAP];
            if lid.is_finite() {
                plan = clip(&plan, |q| z[0] * q[0] + z[1] * q[1] + z[2] - lid);
            }
            if plan.len() < 3 {
                continue;
            }
            let region = intersection(&ring_region(&plan), &h.region);
            if area(&region) > SLIVER {
                lined.push(region.clone());
                out.pieces.push(Piece {
                    region,
                    height: Height::Lining(z),
                });
            }
        }
        if lid.is_finite() {
            out.pieces.push(Piece {
                region: difference(&h.region, &union(&lined)),
                height: Height::Flat(lid),
            });
        }
        for ring in &h.region {
            // Intérieur de la trémie à gauche.
            let mut ring = ring.clone();
            if crate::signed_area(&ring) < 0.0 {
                ring.reverse();
            }
            for k in 0..ring.len() {
                let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
                let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
                if crate::dist(a, b) < 1.0 {
                    continue;
                }
                let d = crate::wall_edit::direction(a, b);
                // Contre un mur, qui peut s'arrêter sous le toit de la lucarne ; jamais devant la
                // façade de celle-ci, ni devant une fenêtre de toit.
                if to_edge(&room.polygon, mid) < 1.0 && !h.behind_front(d) {
                    continue;
                }
                let top = |q: Point| (h.top(q, d) - level.elevation).min(lid);
                // Devant le chant du toit et la jouée, qui sont sur le bord de la trémie ; le bas
                // touche le plafond.
                let (n, from) = ([-d[1] * GAP, d[0] * GAP], out.reveals.len());
                reveal(a, b, |q| c.height_at(q), top, &mut out.reveals);
                for q in out.reveals[from..].iter_mut().flat_map(|f| &mut f[2..]) {
                    (q[0], q[1]) = (q[0] + n[0], q[1] + n[1]);
                }
            }
        }
    }
    out
}

/// Distance du point au contour de la région.
fn to_edge(region: &Region, q: Point) -> f64 {
    let sides = region
        .iter()
        .flat_map(|r| (0..r.len()).map(move |i| segment_distance(q, r[i], r[(i + 1) % r.len()])));
    sides.fold(f64::INFINITY, f64::min)
}

/// Distance du point à la région, nulle dedans et à un millimètre du bord.
fn away(region: &Region, q: Point) -> f64 {
    let d = to_edge(region, q);
    if d < 1.0 || contains(region, q) {
        return 0.0;
    }
    d
}

/// Habillage vertical du côté `a`–`b` d'une trémie, du plafond (`low`) au toit (`high`), coupé où
/// l'un des deux change de pente.
fn reveal(
    a: Point,
    b: Point,
    low: impl Fn(Point) -> f64,
    high: impl Fn(Point) -> f64,
    out: &mut Vec<Vec<P3>>,
) {
    let at = |t: f64| [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])];
    // Sondage juste à l'intérieur du côté : les bouts peuvent tomber sur le bord d'un pan.
    let inner = |t: f64| t.clamp(1e-6, 1.0 - 1e-6);
    let mut cuts = vec![0.0];
    for f in [&low as &dyn Fn(Point) -> f64, &high] {
        kinks(&|t| f(at(inner(t))), 0.0, 1.0, 0, &mut cuts);
    }
    cuts.push(1.0);
    cuts.sort_by(f64::total_cmp);
    cuts.dedup_by(|x, y| (*x - *y).abs() < 1e-6);
    for t in cuts.windows(2) {
        let (p, q) = (at(t[0]), at(t[1]));
        let z = |t: f64| {
            let q = at(inner(t));
            (low(q), high(q).max(low(q)))
        };
        let ((l0, h0), (l1, h1)) = (z(t[0]), z(t[1]));
        if !(h0.is_finite() && h1.is_finite()) || (h0 - l0).max(h1 - l1) < 1.0 {
            continue;
        }
        // Vu de l'intérieur de la trémie, à gauche de `a`–`b`.
        out.push(vec![
            [q[0], q[1], l1],
            [p[0], p[1], l0],
            [p[0], p[1], h0],
            [q[0], q[1], h1],
        ]);
    }
}

/// Abscisses où la fonction affine par morceaux `f` change de pente entre `a` et `b`.
fn kinks(f: &dyn Fn(f64) -> f64, a: f64, b: f64, depth: u32, out: &mut Vec<f64>) {
    let mid = (a + b) / 2.0;
    let quarter = |x: f64| f(a + x * (b - a));
    let line = |x: f64| f(a) + x * (f(b) - f(a));
    if [0.25, 0.5, 0.75]
        .iter()
        .all(|x| (quarter(*x) - line(*x)).abs() < 0.01)
    {
        return;
    }
    if depth > 16 {
        out.push(mid);
        return;
    }
    // Un changement de pente au milieu même ne se voit dans aucune des deux moitiés.
    if ((quarter(0.375) + quarter(0.625)) / 2.0 - quarter(0.5)).abs() > 0.001 {
        out.push(mid);
    }
    kinks(f, a, mid, depth + 1, out);
    kinks(f, mid, b, depth + 1, out);
}

/// Ouverture coupée par le plafond d'une pièce.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cut {
    /// Fenêtre ou porte, lucarne ou fenêtre de toit.
    pub object_id: ProjectId,
    pub room_id: ProjectId,
    /// Hauteur du plafond au droit de l'ouverture, en mm.
    pub ceiling: f64,
    /// Hauteur du haut de l'ouverture : plafond le plus bas qui la dégage, en mm.
    pub needed: f64,
}

/// Ouvertures du niveau dont le haut dépasse le plafond, ou le faux plafond, d'une pièce où elles
/// donnent.
pub fn cuts(p: &Project, level: &Level, flat: f64, roofs: &[RoofGeometry]) -> Vec<Cut> {
    let mut out: Vec<Cut> = Vec::new();
    let drops: Vec<(f64, Region)> = level
        .drop_ceilings
        .iter()
        .map(|d| (d.height, crate::dropceiling::polygon_of(level, d).clone()))
        .collect();
    for room in level.rooms.iter().filter(|r| !r.polygon.is_empty()) {
        let c = room.ceiling.as_ref();
        let zones = c.map(|c| zones(&room.polygon, c)).unwrap_or_default();
        let part = |sloped: bool| {
            let v = zones.iter().filter(|x| x.sloped() == sloped);
            union(&v.map(|x| x.region.clone()).collect::<Vec<_>>())
        };
        let (slope, level_part) = match c {
            Some(_) => (part(true), part(false)),
            None => (Vec::new(), room.polygon.clone()),
        };
        let holes = holes(level, room, &slope, roofs);
        let height = |q: Point| {
            let hole = holes.iter().find(|h| contains(&h.region, q));
            let own = match hole {
                Some(h) => h.lid.unwrap_or(f64::INFINITY),
                None => crate::ceiling::height_at(c, flat, q),
            };
            let drops = drops.iter().filter(|(_, r)| contains(r, q));
            drops.fold(own, |h, (d, _)| h.min(*d))
        };
        let mut push = |object_id, ceiling: f64, needed: f64| {
            if needed > ceiling + TOLERANCE {
                out.push(Cut {
                    object_id,
                    room_id: room.id,
                    ceiling,
                    needed,
                });
            }
        };
        for w in &level.walls {
            let f = WallFrame::of(w, &p.wall_types);
            for o in &w.openings {
                let [t0, t1] = o.span();
                let mut low = f64::INFINITY;
                for off in [f.lo - PROBE, f.hi + PROBE] {
                    for t in [t0 + PROBE, (t0 + t1) / 2.0, t1 - PROBE] {
                        let q = f.at(t, off);
                        if contains(&room.polygon, q) {
                            low = low.min(height(q));
                        }
                    }
                }
                push(o.id, low, o.sill + o.height);
            }
        }
        // Hauteur de la partie plate, seule à pouvoir encore couper une lucarne ou une fenêtre.
        let lid = c.map_or(Some(flat), |c| c.max_height);
        let Some(lid) = lid else { continue };
        for g in roofs {
            for d in &g.dormers {
                let panes = d.faces.iter().filter(|(k, _)| *k == DormerPart::Glass);
                let z: Vec<f64> = panes.flat_map(|(_, f)| f).map(|q| q[2]).collect();
                let low = z.iter().copied().fold(f64::INFINITY, f64::min) - level.elevation;
                let high = z.iter().copied().fold(f64::NEG_INFINITY, f64::max) - level.elevation;
                // Au-dessus de la partie plate, mais percée dans la partie en pente : son habillage
                // s'arrête sous elle.
                let ring = ring_region(&d.footprint);
                let within = if low < lid { &room.polygon } else { &slope };
                if low.is_finite() && area(&intersection(&ring, within)) > SLIVER {
                    push(d.id, lid, high);
                }
            }
            for w in &g.windows {
                // Sous un plafond tout plat, une fenêtre des combles perdus n'est pas à la pièce ; dès
                // qu'il a une partie en pente, la partie plate la cache.
                if (!slope.is_empty() || crosses(level, g, &w.footprint, lid))
                    && area(&intersection(&ring_region(&w.footprint), &level_part)) > SLIVER
                {
                    // Hauteur du plafond en pente au haut de la fenêtre, ou du toit sous un plafond
                    // tout plat.
                    let tops = w.footprint.iter().filter_map(|q| {
                        let slopes = c.iter().flat_map(|c| &c.planes).map(|h| h.height_at(*q));
                        let own = slopes.fold(f64::INFINITY, f64::min);
                        let roof = g.underside_at(*q)? - level.elevation;
                        Some(own.min(roof))
                    });
                    push(w.id, lid, tops.fold(f64::NEG_INFINITY, f64::max));
                }
            }
        }
    }
    out
}

/// Plafond d'une pièce qui passe au-dessus d'un toit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Above {
    pub room_id: ProjectId,
    pub roof_id: ProjectId,
    /// Hauteur du plafond là où il dépasse le plus, en mm.
    pub ceiling: f64,
    /// Hauteur de la sous-face du toit au même endroit, en mm.
    pub roof: f64,
}

/// Pièces du niveau dont le plafond passe au-dessus de la sous-face d'un toit, une fois par pièce, là où
/// il dépasse le plus. `roofs` : toits de tout le projet, celui d'une annexe pouvant être rangé dans un
/// autre niveau. Ni ses débords, qui peuvent mordre sur la pièce voisine, ni les lucarnes, où le plafond
/// monte plus haut que le toit, ne comptent.
pub fn above_roof(level: &Level, flat: f64, roofs: &[RoofGeometry]) -> Vec<Above> {
    let dormers = roofs.iter().flat_map(|g| &g.dormers);
    let open: Vec<Region> = dormers
        .flat_map(|d| d.openings().map(|r| ring_region(r)))
        .collect();
    let facets: Vec<(&RoofGeometry, Region, [f64; 3])> = (roofs.iter())
        .flat_map(|g| {
            let walls: Vec<Point> = g.outline.iter().map(|e| e.a).collect();
            let walls = ring_region(&walls);
            g.surface.iter().map(move |f| {
                let [a, b, c] = plane_of(&f.pts);
                let region = intersection(&ring_region(&f.plan()), &walls);
                (g, region, [a, b, c - f.vt - level.elevation])
            })
        })
        .collect();
    let mut out = Vec::new();
    for room in level.rooms.iter().filter(|r| !r.polygon.is_empty()) {
        let pieces = match &room.ceiling {
            Some(c) => zones(&room.polygon, c),
            None => vec![Piece {
                region: room.polygon.clone(),
                height: Height::Flat(flat),
            }],
        };
        let mut worst: Option<Above> = None;
        for piece in &pieces {
            let region = match open.is_empty() {
                true => piece.region.clone(),
                false => difference(&piece.region, &union(&open)),
            };
            for (g, facet, [a, b, c]) in &facets {
                let under = intersection(&region, facet);
                let height = |q: &Point| a * q[0] + b * q[1] + c;
                let low = under.iter().flatten().all(|q| height(q) < LOW_ROOF);
                if low || area(&under) < SLIVER {
                    continue;
                }
                for q in under.iter().flatten() {
                    let roof = height(q);
                    let ceiling = piece.height_at(*q);
                    let more = worst.map_or(INTO_ROOF, |w| w.ceiling - w.roof);
                    if ceiling - roof > more {
                        worst = Some(Above {
                            room_id: room.id,
                            roof_id: g.roof_id,
                            ceiling,
                            roof,
                        });
                    }
                }
            }
        }
        out.extend(worst);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::kinks;

    #[test]
    fn un_changement_de_pente_est_trouve_ou_qu_il_soit() {
        for at in [0.5, 0.25, 0.3, 0.871] {
            let mut found = Vec::new();
            let f = |t: f64| 2000.0 + 600.0 * f64::min(t, at);
            kinks(&f, 0.0, 1.0, 0, &mut found);
            assert!(
                found.iter().any(|t| (t - at).abs() < 1e-3),
                "{at} {found:?}"
            );
        }
    }
}
