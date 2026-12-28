//! Toiture dans l'export IFC (S12.19, S12.20) : pans, lucarnes, fenêtres de toit, et murs jusqu'au
//! toit. La géométrie vient de `plancraft_geom::roof` ; altitudes absolues ramenées au niveau.

use std::collections::HashMap;

use plancraft_geom::roof::{
    DormerGeometry, DormerPanel, DormerPart, Gable, Pan, RoofGeometry, WindowGeometry,
};
use plancraft_geom::{wall_roof, Point};
use plancraft_model::{DormerPlacement, Level, ProjectId, RoofWindowOperation, Wall};

use super::equipment::kind_name;
use super::read::triangulate;
use super::step::{refs, Ref, V};
use super::{gid, gid_of, Category, Writer};

type P3 = [f64; 3];
/// Solide par ses faces, sommets trigonométriques vus de dehors.
type Solid = Vec<Vec<P3>>;

/// Toitures du niveau, fenêtres de toit fermées (S12.20/REQ-11).
pub(super) fn closed_roofs(p: &plancraft_model::Project, level: &Level) -> Vec<RoofGeometry> {
    level
        .roofs
        .iter()
        .filter_map(|r| {
            let mut r = r.clone();
            for w in &mut r.windows {
                w.open_deg = None;
            }
            plancraft_geom::roof::compute(p, level, &r).ok()
        })
        .collect()
}

/// Polygone partagé par la droite `f = 0` : parties où `f >= 0` et où `f <= 0`. `ring` convexe.
fn split(ring: &[Point], f: impl Fn(Point) -> f64) -> [Vec<Point>; 2] {
    let mut out = [Vec::new(), Vec::new()];
    for k in 0..ring.len() {
        let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
        let (fa, fb) = (f(a), f(b));
        if fa >= 0.0 {
            out[0].push(a);
        }
        if fa <= 0.0 {
            out[1].push(a);
        }
        if fa * fb < 0.0 {
            let t = fa / (fa - fb);
            let q = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            out[0].push(q);
            out[1].push(q);
        }
    }
    // Éclats laissés par les arrondis : largeur moyenne sous un dixième de millimètre.
    out.map(|r| if solid(&r) { r } else { Vec::new() })
}

/// Vrai si le contour est plus large qu'un éclat.
fn solid(r: &[Point]) -> bool {
    let around: f64 = (0..r.len())
        .map(|i| {
            let (a, b) = (r[i], r[(i + 1) % r.len()]);
            (b[0] - a[0]).hypot(b[1] - a[1])
        })
        .sum();
    2.0 * area(r) > SLIVER * around
}

/// Largeur moyenne, en mm, sous laquelle un morceau de mur n'est qu'un arrondi.
const SLIVER: f64 = 0.1;

/// Solides, chacun par ses faces, réunis quand ils partagent une face entière : elle disparaît.
/// Un lecteur qui perce un mur solide par solide y laisserait une cloison. Un groupe qui ne se
/// referme pas (faces partagées en partie seulement) garde ses solides séparés.
fn weld(solids: Vec<Solid>) -> Vec<Solid> {
    let mut points: Vec<P3> = Vec::new();
    let mut number = |q: &P3| {
        let same = |p: &P3| (0..3).all(|k| (p[k] - q[k]).abs() < 0.01);
        points.iter().position(same).unwrap_or_else(|| {
            points.push(*q);
            points.len() - 1
        })
    };
    // Face : numéros de ses sommets, sans répétition.
    let solids: Vec<Vec<Vec<usize>>> = solids
        .iter()
        .map(|faces| {
            let ring = |f: &Vec<P3>| {
                let mut r: Vec<usize> = f.iter().map(&mut number).collect();
                r.dedup();
                if r.len() > 1 && r.first() == r.last() {
                    r.pop();
                }
                r
            };
            let rings: Vec<Vec<usize>> = faces.iter().map(ring).collect();
            rings.into_iter().filter(|r| r.len() > 2).collect()
        })
        .collect();
    let key = |r: &[usize]| {
        let mut k = r.to_vec();
        k.sort_unstable();
        k
    };
    let mut owners: HashMap<Vec<usize>, Vec<usize>> = HashMap::new();
    for (i, faces) in solids.iter().enumerate() {
        for f in faces {
            owners.entry(key(f)).or_default().push(i);
        }
    }
    let mut group: Vec<usize> = (0..solids.len()).collect();
    for o in owners.values().filter(|o| o.len() == 2) {
        let (a, b) = (group[o[0]], group[o[1]]);
        for g in group.iter_mut().filter(|g| **g == a.max(b)) {
            *g = a.min(b);
        }
    }
    let mut out = Vec::new();
    for g in 0..solids.len() {
        let of: Vec<_> = (0..solids.len()).filter(|i| group[*i] == g).collect();
        let faces: Vec<_> = of.iter().flat_map(|i| &solids[*i]).collect();
        let outer: Vec<_> = faces
            .into_iter()
            .filter(|f| owners[&key(f)].len() == 1)
            .collect();
        let mut edges: HashMap<[usize; 2], usize> = HashMap::new();
        for f in &outer {
            for k in 0..f.len() {
                *edges.entry([f[k], f[(k + 1) % f.len()]]).or_default() += 1;
            }
        }
        let closed = edges
            .iter()
            .all(|([a, b], n)| *n == 1 && edges.get(&[*b, *a]) == Some(&1));
        let real = |f: &Vec<usize>| f.iter().map(|i| points[*i]).collect::<Vec<P3>>();
        if closed && of.len() > 1 {
            out.push(outer.into_iter().map(real).collect());
        } else {
            out.extend(of.iter().map(|i| solids[*i].iter().map(real).collect()));
        }
    }
    out
}

/// Aire d'un contour trigonométrique, négative dans l'autre sens.
fn area(ring: &[Point]) -> f64 {
    (0..ring.len())
        .map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            (a[0] * b[1] - b[0] * a[1]) / 2.0
        })
        .sum()
}

/// Contour ouvert, dans le sens trigonométrique.
fn turned(ring: &[Point]) -> Vec<Point> {
    let mut r = ring.to_vec();
    if r.len() > 1 && r.first() == r.last() {
        r.pop();
    }
    if area(&r) < 0.0 {
        r.reverse();
    }
    r
}

/// Contours convexes d'un morceau de mur : lui-même, sinon ses triangles.
fn convex(ring: &[Point]) -> Vec<Vec<Point>> {
    let r = turned(ring);
    let n = r.len();
    let ok = (0..n).all(|i| {
        let (a, b, c) = (r[i], r[(i + 1) % n], r[(i + 2) % n]);
        (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]) >= -1e-6
    });
    if ok {
        return vec![r];
    }
    let (pts, tris) = triangulate(&[r]);
    tris.iter()
        .map(|t| turned(&[pts[t[0]], pts[t[1]], pts[t[2]]]))
        .collect()
}

/// Morceau de mur sous le toit : contour convexe et altitude de son dessus à chaque sommet.
type Trimmed = (Vec<Point>, Vec<f64>);

/// Morceaux d'un mur qui suit la toiture, arasés à la sous-face des pans (S12.20/REQ-02) ; à sa
/// hauteur propre là où aucun pan ne le couvre.
fn under_roof(level: &Level, w: &Wall, pieces: &[Vec<Point>], g: &RoofGeometry) -> Vec<Trimmed> {
    let mut out = Vec::new();
    let mut left: Vec<Vec<Point>> = pieces.iter().flat_map(|r| convex(r)).collect();
    for f in &g.surface {
        let [a, b, c] = plancraft_geom::roof_skeleton::plane_of(&f.pts);
        let under = |q: Point| a * q[0] + b * q[1] + c - f.vt;
        let plan = f.plan();
        let mut rest = Vec::new();
        for ring in left {
            let mut inside = ring;
            for k in 0..plan.len() {
                let (p, q) = (plan[k], plan[(k + 1) % plan.len()]);
                let [i, o] = split(&inside, |x| {
                    (q[0] - p[0]) * (x[1] - p[1]) - (q[1] - p[1]) * (x[0] - p[0])
                });
                if !o.is_empty() {
                    rest.push(o);
                }
                inside = i;
            }
            // Rien sous le plancher : le toit y passe plus bas que le pied du mur.
            let [above, _] = split(&inside, |q| under(q) - level.elevation);
            if !above.is_empty() {
                let z = above.iter().map(|q| under(*q)).collect();
                out.push((above, z));
            }
        }
        left = rest;
    }
    for ring in left {
        let z = vec![level.elevation + w.height; ring.len()];
        out.push((ring, z));
    }
    out
}

/// Parties d'un prolongement au-dessus de la toiture que le mur suit déjà : sous chaque pan, le pied
/// en prend la pente, au contact du mur arasé (#805) ; ailleurs, il part du haut propre du mur.
fn over_roof(level: &Level, w: &Wall, g: &RoofGeometry, piece: &Gable) -> Vec<Solid> {
    // Le pied descend jusqu'au plancher, puis le pan le coupe : il peut passer sous le haut propre.
    let low = |q: &Point| (q[1] - piece.base).abs() < 1e-6;
    let mut whole = piece.clone();
    (whole.outline, whole.lean) = (Vec::new(), Vec::new());
    let n = piece.outline.len();
    for (k, q) in piece.outline.iter().enumerate() {
        let foot = [q[0], level.elevation];
        let before = low(&piece.outline[(k + n - 1) % n]);
        let after = low(&piece.outline[(k + 1) % n]);
        let points = match low(q) && level.elevation < piece.base {
            true if before => vec![foot, *q],
            true if after => vec![*q, foot],
            _ => vec![*q],
        };
        whole.lean.extend(
            piece
                .lean
                .get(k)
                .iter()
                .flat_map(|v| vec![**v; points.len()]),
        );
        whole.outline.extend(points);
    }
    let mut out = Vec::new();
    let mut left = vec![whole.faces()];
    for f in &g.surface {
        let [a, b, c] = plancraft_geom::roof_skeleton::plane_of(&f.pts);
        let mut rest = Vec::new();
        for solid in left {
            let (inside, outside) = within(solid, &f.plan());
            rest.extend(outside);
            let [above, _] = cut(inside, [-a, -b, 1.0, f.vt - c]);
            out.push(above);
        }
        left = rest;
    }
    for solid in left {
        let [above, _] = cut(solid, [0.0, 0.0, 1.0, -(level.elevation + w.height)]);
        out.push(above);
    }
    out.retain(|s| !s.is_empty());
    out
}

/// Parties de `solid` hors de tous les pans de la toiture, en plan.
fn beside_roof(g: &RoofGeometry, solid: Solid) -> Vec<Solid> {
    let mut left = vec![solid];
    for f in &g.surface {
        let parts = left.into_iter().map(|s| within(s, &f.plan()));
        left = parts.flat_map(|(_, rest)| rest).collect();
    }
    left
}

/// Solide convexe coupé à l'aplomb du contour convexe `plan` : la partie dedans, puis le reste.
fn within(mut inside: Solid, plan: &[Point]) -> (Solid, Vec<Solid>) {
    let mut rest = Vec::new();
    for k in 0..plan.len() {
        let (p, q) = (plan[k], plan[(k + 1) % plan.len()]);
        let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
        let [i, o] = cut(inside, [-dy, dx, 0.0, dy * p[0] - dx * p[1]]);
        rest.push(o);
        inside = i;
    }
    rest.retain(|s| !s.is_empty());
    (inside, rest)
}

/// Prolongements d'un mur au-dessus de sa hauteur propre, réunis sous le plus haut d'entre eux, en
/// trapèzes : convexes, et jamais deux au même endroit.
fn highest(parts: &[Gable]) -> Vec<Gable> {
    let sides = |x: &Gable| {
        let n = x.outline.len();
        (0..n)
            .map(|k| (x.outline[k], x.outline[(k + 1) % n]))
            .collect::<Vec<_>>()
    };
    let all: Vec<(Point, Point)> = parts.iter().flat_map(sides).collect();
    let mut ts: Vec<f64> = all.iter().map(|(p, _)| p[0]).collect();
    // Deux dessus qui se croisent.
    for (k, (p, q)) in all.iter().enumerate() {
        for (a, b) in &all[k + 1..] {
            let (u, v) = (q[0] - p[0], b[0] - a[0]);
            if u.abs() < 1e-6 || v.abs() < 1e-6 {
                continue;
            }
            let (m, n) = ((q[1] - p[1]) / u, (b[1] - a[1]) / v);
            if (m - n).abs() > 1e-9 {
                ts.push((a[1] - n * a[0] - p[1] + m * p[0]) / (m - n));
            }
        }
    }
    ts.sort_by(f64::total_cmp);
    ts.dedup_by(|a, b| (*a - *b).abs() < 0.01);
    let mut out = Vec::new();
    for t in ts.windows(2) {
        let mid = (t[0] + t[1]) / 2.0;
        let over = |x: &&Gable| x.heights_at(mid).map_or(f64::MIN, |[_, z]| z);
        let top = parts.iter().max_by(|a, b| over(a).total_cmp(&over(b)));
        let Some(x) = top.filter(|x| over(x) > x.base + 0.1) else {
            continue;
        };
        // Côté du dessus, au milieu de la tranche.
        let side = sides(x).into_iter().filter(|(p, q)| {
            (p[0] - q[0]).abs() > 1e-6 && p[0].min(q[0]) <= mid && mid <= p[0].max(q[0])
        });
        let at = |(p, q): (Point, Point), t: f64| p[1] + (q[1] - p[1]) * (t - p[0]) / (q[0] - p[0]);
        let Some(side) = side.max_by(|a, b| at(*a, mid).total_cmp(&at(*b, mid))) else {
            continue;
        };
        let (lo, hi) =
            (x.outline.iter()).fold((f64::MAX, f64::MIN), |(a, b), q| (a.min(q[0]), b.max(q[0])));
        // L'onglet ne vaut qu'au bout du mur prolongé.
        let miter = |k: usize, end: f64| match (t[k] - end).abs() < 0.02 {
            true => x.miters[k],
            false => Default::default(),
        };
        let z = [0, 1].map(|k| at(side, t[k]).max(x.base));
        out.push(Gable {
            outline: vec![[t[0], x.base], [t[1], x.base], [t[1], z[1]], [t[0], z[0]]],
            miters: [miter(0, lo), miter(1, hi)],
            lean: Vec::new(),
            ..x.clone()
        });
    }
    out
}

/// Solide convexe partagé par le plan `a·x + b·y + c·z + d = 0` : du côté positif, puis de l'autre.
/// Vide, un côté où il ne reste qu'un éclat.
fn cut(solid: Solid, [a, b, c, d]: [f64; 4]) -> [Solid; 2] {
    let l = (a * a + b * b + c * c).sqrt();
    if solid.is_empty() || l < 1e-12 {
        return [solid, Vec::new()];
    }
    let n = [a / l, b / l, c / l];
    let side = |q: &P3| {
        let s = n[0] * q[0] + n[1] * q[1] + n[2] * q[2] + d / l;
        if s.abs() < 1e-4 {
            0.0
        } else {
            s
        }
    };
    if solid.iter().flatten().all(|q| side(q) >= 0.0) {
        return [solid, Vec::new()];
    }
    if solid.iter().flatten().all(|q| side(q) <= 0.0) {
        return [Vec::new(), solid];
    }
    let mut out = [Vec::new(), Vec::new()];
    let mut edge: Vec<P3> = Vec::new();
    for face in &solid {
        let mut rings = [Vec::new(), Vec::new()];
        for k in 0..face.len() {
            let (p, q) = (face[k], face[(k + 1) % face.len()]);
            let (sp, sq) = (side(&p), side(&q));
            if sp >= 0.0 {
                rings[0].push(p);
            }
            if sp <= 0.0 {
                rings[1].push(p);
            }
            if sp == 0.0 {
                edge.push(p);
            }
            if sp * sq < 0.0 {
                // Toujours du même bout : les deux faces de l'arête ont le même point.
                let (p, q, t) = if sp > 0.0 {
                    (p, q, sp / (sp - sq))
                } else {
                    (q, p, sq / (sq - sp))
                };
                let x = [0, 1, 2].map(|i| p[i] + (q[i] - p[i]) * t);
                rings.iter_mut().for_each(|r| r.push(x));
                edge.push(x);
            }
        }
        for (o, r) in out.iter_mut().zip(rings) {
            if r.iter().any(|q| side(q) != 0.0) && r.len() > 2 {
                o.push(r);
            }
        }
    }
    // Face de coupe, convexe : ses sommets tournent autour de leur milieu.
    let mut cap: Vec<P3> = Vec::new();
    for q in edge {
        if !cap
            .iter()
            .any(|p| (0..3).all(|k| (p[k] - q[k]).abs() < 1e-3))
        {
            cap.push(q);
        }
    }
    let mid = [0, 1, 2].map(|i| cap.iter().map(|q| q[i]).sum::<f64>() / cap.len() as f64);
    let axes = plane_axes(n);
    let angle = |q: &P3| {
        let v = flat_on(axes, &[0, 1, 2].map(|i| q[i] - mid[i]));
        v[1].atan2(v[0])
    };
    cap.sort_by(|p, q| angle(p).total_cmp(&angle(q)));
    out[1].push(cap.clone());
    cap.reverse();
    out[0].push(cap);
    out.map(|s| if thick(&s) { s } else { Vec::new() })
}

/// Vrai si le solide est plus épais qu'un éclat.
fn thick(solid: &[Vec<P3>]) -> bool {
    let (mut volume, mut area) = (0.0, 0.0);
    let Some(o) = solid.first().and_then(|f| f.first()) else {
        return false;
    };
    for f in solid {
        let n = newell(f);
        area += (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt() / 2.0;
        volume += (0..3).map(|i| n[i] * (f[0][i] - o[i])).sum::<f64>() / 6.0;
    }
    2.0 * volume > SLIVER * area
}

/// Normale d'un contour, de longueur double de son aire.
fn newell(ring: &[P3]) -> P3 {
    let mut n = [0.0; 3];
    for k in 0..ring.len() {
        let (p, q) = (ring[k], ring[(k + 1) % ring.len()]);
        for (i, v) in n.iter_mut().enumerate() {
            let (j, l) = ((i + 1) % 3, (i + 2) % 3);
            *v += (p[j] - q[j]) * (p[l] + q[l]);
        }
    }
    n
}

/// Deux axes du repère où un contour de normale `n` se lit à plat, sans changer de sens.
fn plane_axes(n: P3) -> [usize; 2] {
    let k = (0..3)
        .max_by(|a, b| n[*a].abs().total_cmp(&n[*b].abs()))
        .unwrap_or(2);
    let (i, j) = ((k + 1) % 3, (k + 2) % 3);
    if n[k] > 0.0 {
        [i, j]
    } else {
        [j, i]
    }
}

fn flat_on([i, j]: [usize; 2], q: &P3) -> Point {
    [q[i], q[j]]
}

/// Écart au plan, en mm, au-delà duquel une face est découpée.
const FLAT: f64 = 0.01;

/// La face si elle est plane, sinon ses triangles : une face de `IfcFacetedBrep` est plane.
fn planar(face: &[P3]) -> Vec<Vec<P3>> {
    let n = newell(face);
    let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    let mean = |i: usize| face.iter().map(|q| q[i]).sum::<f64>() / face.len() as f64;
    let mid = [mean(0), mean(1), mean(2)];
    let off = |q: &P3| (0..3).map(|i| (q[i] - mid[i]) * n[i]).sum::<f64>().abs();
    if face.len() < 4 || l < 1e-9 || face.iter().all(|q| off(q) <= FLAT * l) {
        return vec![face.to_vec()];
    }
    let axes = plane_axes(n);
    let (points, ears) = triangulate(&[face.iter().map(|q| flat_on(axes, q)).collect()]);
    let count = face.len();
    let fan = |k: usize| (1..count - 1).map(move |i| [k, (k + i) % count, (k + i + 1) % count]);
    let mut ways: Vec<Vec<[usize; 3]>> = (0..count).map(|k| fan(k).collect()).collect();
    if points.len() == count {
        ways.insert(0, ears);
    }
    // Triangles les moins plats, tous dans le sens de la face.
    let corner = |t: &[usize; 3]| t.iter().map(|i| face[*i]).collect::<Vec<P3>>();
    let least = |way: &Vec<[usize; 3]>| {
        let along = |t: &[usize; 3]| {
            let m = newell(&corner(t));
            (0..3).map(|i| m[i] * n[i]).sum::<f64>()
        };
        way.iter().map(along).fold(f64::MAX, f64::min)
    };
    let best = ways.iter().max_by(|a, b| least(a).total_cmp(&least(b)));
    best.map_or(Vec::new(), |way| way.iter().map(corner).collect())
}

impl Writer<'_> {
    /// Points d'un solide, écrits une fois chacun, altitudes ramenées à `floor`.
    fn loops(&mut self, faces: &[Vec<P3>], floor: f64) -> Vec<Ref> {
        let mut seen: HashMap<[i64; 3], Ref> = HashMap::new();
        let mut out = Vec::new();
        for face in faces {
            let mut ring: Vec<Ref> = Vec::new();
            for q in face {
                // Millième de millimètre : deux faces voisines partagent leur sommet.
                let key = q.map(|v| (v * 1e3).round() as i64);
                let r = match seen.get(&key) {
                    Some(r) => *r,
                    None => {
                        let r = self.point3(q[0], q[1], q[2] - floor);
                        seen.insert(key, r);
                        r
                    }
                };
                if ring.last() != Some(&r) {
                    ring.push(r);
                }
            }
            if ring.len() > 1 && ring.first() == ring.last() {
                ring.pop();
            }
            if ring.len() < 3 {
                continue;
            }
            let ring = self.s.add("IFCPOLYLOOP", vec![refs(&ring)]);
            let bound = self
                .s
                .add("IFCFACEOUTERBOUND", vec![ring.into(), V::Enum("T")]);
            out.push(self.s.add("IFCFACE", vec![refs(&[bound])]));
        }
        out
    }

    /// Solide à faces planes ; `None` s'il n'a pas de volume.
    fn faceted(&mut self, faces: &[Vec<P3>], floor: f64) -> Option<Ref> {
        if !thick(faces) {
            return None;
        }
        let faces: Vec<Vec<P3>> = faces.iter().flat_map(|f| planar(f)).collect();
        let faces = self.loops(&faces, floor);
        let shell = self.s.add("IFCCLOSEDSHELL", vec![refs(&faces)]);
        Some(self.s.add("IFCFACETEDBREP", vec![shell.into()]))
    }

    /// Faces sans épaisseur : parois d'une lucarne dont l'épaisseur n'est pas réglée.
    fn surfaces<'f>(
        &mut self,
        faces: impl Iterator<Item = &'f Vec<P3>>,
        floor: f64,
    ) -> Option<Ref> {
        let faces: Vec<Vec<P3>> = faces.cloned().collect();
        let faces = self.loops(&faces, floor);
        if faces.is_empty() {
            return None;
        }
        let shell = self.s.add("IFCOPENSHELL", vec![refs(&faces)]);
        let model = self
            .s
            .add("IFCSHELLBASEDSURFACEMODEL", vec![refs(&[shell])]);
        Some(self.shape("SurfaceModel", &[model]))
    }

    /// Solides et faces sans épaisseur d'une même paroi.
    fn thick(&mut self, solids: &[Vec<Vec<P3>>], faces: &[Vec<P3>], floor: f64) -> Option<Ref> {
        if solids.is_empty() {
            return self.surfaces(faces.iter(), floor);
        }
        let mut items: Vec<Ref> = solids
            .iter()
            .filter_map(|s| self.faceted(s, floor))
            .collect();
        let faces = self.loops(faces, floor);
        let kind = if faces.is_empty() {
            "Brep"
        } else {
            let shell = self.s.add("IFCOPENSHELL", vec![refs(&faces)]);
            let model = self
                .s
                .add("IFCSHELLBASEDSURFACEMODEL", vec![refs(&[shell])]);
            items.push(model);
            "SurfaceOrSolidModel"
        };
        Some(self.shape(kind, &items))
    }

    /// Volume d'un mur jusqu'au toit (S12.20/REQ-01, REQ-02) : pignon, prolongement sous une
    /// lucarne et toiture suivie. `None` : le mur s'arrête à sa hauteur propre.
    pub(super) fn wall_to_roof(
        &mut self,
        level: &Level,
        w: &Wall,
        pieces: &[Vec<Point>],
    ) -> Option<Ref> {
        let floor = level.elevation;
        let followed = self
            .followed
            .get(&w.id)
            .filter(|g| wall_roof::covered(w, g));
        let rises = self.roofs.iter().flat_map(|g| &g.rises);
        let rises = rises.filter(|r| r.wall_id == w.id).flat_map(|r| &r.pieces);
        // Mur au-dessus d'un toit plus bas (#662), sauf si le mur suit déjà la toiture.
        let flanks = self.roofs.iter().flat_map(|g| &g.flanks);
        let flanks = flanks.filter(|x| x.wall && !x.taken && x.piece.wall_id == w.id);
        let flanks: Vec<Gable> = flanks.map(|x| x.piece.clone()).collect();
        let gables = self.roofs.iter().flat_map(|g| &g.gables);
        let gables = gables.filter(|g| g.wall_id == w.id).cloned();
        let mut trimmed = None;
        let mut parts: Vec<Gable> = match followed {
            Some(g) => {
                let mut above: Vec<Solid> = rises.flat_map(|r| over_roof(level, w, g, r)).collect();
                // Mur commun à deux annexes : là où le toit suivi s'arrête dans son épaisseur, il
                // monte comme dans la 3D, sous le plus haut des deux toits.
                let mut beside: Vec<Gable> = gables.collect();
                // Un pignon du toit suivi va déjà jusqu'au plus haut des deux.
                let rings = match g.gables.iter().any(|x| x.wall_id == w.id) {
                    true => Vec::new(),
                    false => wall_roof::above(level, w, &wall_roof::outline(level, w, g)),
                };
                for ring in rings {
                    beside.push(Gable {
                        wall_id: w.id,
                        frame: plancraft_geom::WallFrame::of(w, &self.p.wall_types),
                        outline: ring,
                        base: floor + w.height,
                        across: 0.0,
                        miters: Default::default(),
                        lean: Vec::new(),
                    });
                }
                let beside = highest(&beside);
                above.extend(beside.iter().flat_map(|x| beside_roof(g, x.faces())));
                trimmed = Some((under_roof(level, w, pieces, g), above));
                Vec::new()
            }
            None => gables.chain(rises.cloned()).collect(),
        };
        parts.extend(flanks);
        if parts.is_empty() && trimmed.is_none() {
            return None;
        }
        let mut solids = Vec::new();
        let kind = if let Some((trimmed, above)) = trimmed {
            let prisms = trimmed.iter().map(|(ring, z)| {
                let n = ring.len();
                let top = |i: usize| [ring[i][0], ring[i][1], z[i]];
                let foot = |i: usize| [ring[i][0], ring[i][1], floor];
                let mut faces = vec![(0..n).map(top).collect(), (0..n).rev().map(foot).collect()];
                for i in 0..n {
                    let j = (i + 1) % n;
                    faces.push(vec![foot(i), foot(j), top(j), top(i)]);
                }
                faces
            });
            for faces in weld(prisms.chain(above).collect()) {
                solids.extend(self.faceted(&faces, floor));
            }
            "Brep"
        } else {
            for ring in pieces {
                solids.extend(self.extruded(ring, 0.0, w.height));
            }
            "SolidModel"
        };
        for part in parts {
            solids.extend(self.faceted(&part.faces(), floor));
        }
        (!solids.is_empty()).then(|| self.shape(kind, &solids))
    }

    /// Pan de toiture en solide à faces planes : dessus sur le plan du pan, dessous à
    /// l'épaisseur verticale, côtés verticaux ; avec sa suite sous le débord d'un corps plus haut
    /// (#662). `floor` : altitude du niveau, qui porte le pan.
    fn pan_brep(&mut self, g: &RoofGeometry, pan: &Pan, floor: f64) -> Option<Ref> {
        let mut solids = Vec::new();
        let tucked = g.tucked.iter().filter(|f| f.edge == pan.edge);
        for piece in pan.pieces.iter().cloned().chain(tucked.map(|f| f.plan())) {
            let ring = turned(&piece);
            // Un pan réduit à un trait n'a pas de volume.
            if ring.len() < 3 || !solid(&ring) {
                continue;
            }
            let at = |down: f64| -> Vec<P3> {
                let lift = |q: &Point| [q[0], q[1], pan.top(*q) - floor - down];
                ring.iter().map(lift).collect()
            };
            solids.push(self.prism(&at(0.0), &at(pan.vt)));
        }
        if solids.is_empty() {
            return None;
        }
        Some(self.shape("Brep", &solids))
    }

    /// Vide vertical qui traverse un pan sur l'emprise `ring`.
    fn pan_opening(
        &mut self,
        id: V,
        (pan, host): (&Pan, Ref),
        ring: &[Point],
        floor: f64,
        place: Ref,
    ) -> Option<Ref> {
        let zs = ring.iter().map(|q| pan.top(*q) - floor);
        let (lo, hi) = zs.fold((f64::MAX, f64::MIN), |(a, b), z| (a.min(z), b.max(z)));
        let z0 = lo - pan.vt - 50.0;
        let name = self.noun("opening");
        self.opening(
            id,
            &name,
            host,
            place,
            &[ring.to_vec()],
            [z0, hi + 50.0 - z0],
        )
    }

    /// Toitures du niveau : `IfcRoof` agrégeant un `IfcSlab` `ROOF` par pan, percé des fenêtres de
    /// toit et des lucarnes, et un assemblage par lucarne (S12.19/REQ-01, S12.20/REQ-03 à REQ-10).
    pub(super) fn write_roofs(&mut self, level: &Level, place: Ref, out: &mut Vec<Ref>) {
        if !self.include.contains(&Category::Roof) {
            return;
        }
        let floor = level.elevation;
        for g in self.roofs.clone() {
            let pl = self.local(Some(place), [0.0; 3]);
            let name = self.name(g.roof_id, "roof");
            let roof = self.product(
                "IFCROOF",
                gid(g.roof_id),
                &name,
                None,
                pl,
                None,
                "NOTDEFINED",
            );
            out.push(roof);
            self.count(Category::Roof);
            let mut slabs = Vec::new();
            for pan in &g.pans {
                let shape = self.pan_brep(&g, pan, floor);
                let pl = self.local(Some(place), [0.0; 3]);
                let s = self.product(
                    "IFCSLAB",
                    gid_of(g.roof_id, &format!("pan-{}", pan.edge)),
                    &format!("{name} {}", pan.edge + 1),
                    None,
                    pl,
                    shape,
                    "ROOF",
                );
                slabs.push((pan, s));
            }
            let host = |plane: usize| slabs.iter().find(|(p, _)| p.edge == plane).copied();
            let mut parts: Vec<Ref> = slabs.iter().map(|(_, s)| *s).collect();
            // Marche entre deux pans, sans mur pour la fermer : un panneau du toit.
            let steps = g.flanks.iter().filter(|x| !x.wall && !x.taken);
            for (k, x) in steps.enumerate() {
                let Some(brep) = self.faceted(&x.piece.faces(), floor) else {
                    continue;
                };
                let shape = self.shape("Brep", &[brep]);
                let pl = self.local(Some(place), [0.0; 3]);
                parts.push(self.product(
                    "IFCCOVERING",
                    gid_of(g.roof_id, &format!("step-{k}")),
                    &name,
                    None,
                    pl,
                    Some(shape),
                    "CLADDING",
                ));
            }
            for d in &g.dormers {
                parts.extend(self.dormer(level, d, place));
                let Some(host) = host(d.plane) else {
                    continue;
                };
                for (k, ring) in d.openings().enumerate() {
                    let id = gid_of(d.id, &format!("opening-{k}"));
                    self.pan_opening(id, host, ring, floor, place);
                }
            }
            self.rel_aggregates(gid_of(g.roof_id, "pans"), roof, &parts);
            for (k, win) in g.windows.iter().enumerate() {
                let Some(host) = host(win.plane) else {
                    continue;
                };
                // Les fenêtres d'un groupe (S15.9) partagent leur id : un identifiant par fenêtre.
                let rank = g.windows[..k].iter().filter(|w| w.id == win.id).count();
                let suffix = match rank {
                    0 => "opening".to_owned(),
                    n => format!("opening-{n}"),
                };
                let id = gid_of(win.id, &suffix);
                let hole = self.pan_opening(id, host, &win.footprint, floor, place);
                if let Some(hole) = hole.filter(|_| self.include.contains(&Category::Window)) {
                    out.push(self.roof_window(win, rank, hole, floor, place));
                }
            }
        }
    }

    /// Fenêtre de toit fermée qui remplit son percement (S12.20/REQ-09 à REQ-11).
    fn roof_window(
        &mut self,
        win: &WindowGeometry,
        rank: usize,
        hole: Ref,
        floor: f64,
        place: Ref,
    ) -> Ref {
        let shape = self.surfaces(win.faces.iter().map(|(_, f)| f), floor);
        let side = |a: P3, b: P3| {
            let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
        };
        // Contour depuis l'angle bas gauche : largeur le long de l'égout, puis hauteur en pente.
        let size = [
            side(win.outline[0], win.outline[1]),
            side(win.outline[1], win.outline[2]),
        ];
        let id = |suffix: &str| match rank {
            0 => gid_of(win.id, suffix),
            n => gid_of(win.id, &format!("{suffix}-{n}")),
        };
        let own = if rank == 0 { gid(win.id) } else { id("window") };
        let kind = kind_name(&win.operation);
        let name = self.name(win.id, "window");
        let window = self.window(own, &name, Some(&kind), shape, size, "SKYLIGHT", place);
        self.s.add(
            "IFCRELFILLSELEMENT",
            vec![
                id("fills"),
                V::Null,
                V::Null,
                V::Null,
                hole.into(),
                window.into(),
            ],
        );
        self.window_types
            .entry(kind)
            .or_insert_with(|| (win.operation, Vec::new()))
            .1
            .push(window);
        self.count(Category::Window);
        window
    }

    #[allow(clippy::too_many_arguments)]
    fn window(
        &mut self,
        id: V,
        name: &str,
        object_type: Option<&str>,
        shape: Option<Ref>,
        [width, height]: [f64; 2],
        predefined: &'static str,
        place: Ref,
    ) -> Ref {
        let pl = self.local(Some(place), [0.0; 3]);
        self.s.add(
            "IFCWINDOW",
            vec![
                id,
                V::Null,
                name.into(),
                V::Null,
                object_type.map_or(V::Null, |t| t.into()),
                pl.into(),
                shape.map_or(V::Null, V::Ref),
                V::Null,
                height.into(),
                width.into(),
                V::Enum(predefined),
                V::Null,
                V::Null,
            ],
        )
    }

    /// Lucarne en `IfcElementAssembly` : façade et jouées, toit, vitrage, et pour une terrasse son
    /// sol et son garde-corps (S12.20/REQ-04 à REQ-08).
    fn dormer(&mut self, level: &Level, d: &DormerGeometry, place: Ref) -> Option<Ref> {
        let model = level
            .roofs
            .iter()
            .flat_map(|r| &r.dormers)
            .find(|m| m.id == d.id)?;
        let floor = level.elevation;
        let name = self.name(d.id, "dormer");
        // Parois épaisses (#761) en solides ; le reste, et tout sans épaisseur, en surfaces.
        let skin = match d.solids.is_empty() {
            true => d.faces.clone(),
            false => d.surfaces(),
        };
        let of = |parts: &[DormerPart]| {
            let same = |(k, f): &'_ (DormerPart, Vec<P3>)| parts.contains(k).then(|| f.clone());
            skin.iter().filter_map(same).collect::<Vec<_>>()
        };
        let mut parts = Vec::new();
        for (part, class, suffix, predefined) in [
            (DormerPart::Wall, "IFCWALL", "wall", "NOTDEFINED"),
            (DormerPart::Roof, "IFCSLAB", "roof", "ROOF"),
            (DormerPart::Floor, "IFCSLAB", "floor", "FLOOR"),
            (DormerPart::Rail, "IFCRAILING", "rail", "GUARDRAIL"),
        ] {
            let thick = d.solids.iter().filter(|x| match part {
                DormerPart::Roof => x.panel == DormerPanel::Roof,
                DormerPart::Wall => x.panel != DormerPanel::Roof,
                _ => false,
            });
            let thick = weld(thick.map(|x| x.faces.clone()).collect());
            let Some(shape) = self.thick(&thick, &of(&[part]), floor) else {
                continue;
            };
            let pl = self.local(Some(place), [0.0; 3]);
            let id = gid_of(d.id, suffix);
            let r = self.product(class, id, &name, None, pl, Some(shape), predefined);
            if part == DormerPart::Rail {
                if let Some(h) = model.recess.as_ref().and_then(|r| r.guard_height) {
                    let height = V::Typed("IFCPOSITIVELENGTHMEASURE", Box::new(h.into()));
                    self.single_values(d.id, r, "Pset_RailingCommon", &[("Height", height)]);
                }
            }
            parts.push(r);
        }
        let glass = of(&[DormerPart::Glass, DormerPart::Frame]);
        if self.include.contains(&Category::Window) && !glass.is_empty() {
            let shape = self.surfaces(glass.iter(), floor);
            let pts: Vec<P3> = glass.concat();
            let span = |v: &dyn Fn(&P3) -> f64| {
                let (lo, hi) = pts
                    .iter()
                    .map(v)
                    .fold((f64::MAX, f64::MIN), |(a, b), x| (a.min(x), b.max(x)));
                hi - lo
            };
            let width = span(&|q| q[0]).hypot(span(&|q| q[1]));
            let size = [width, span(&|q| q[2])];
            let id = gid_of(d.id, "glass");
            parts.push(self.window(id, &name, None, shape, size, "WINDOW", place));
        }
        if parts.is_empty() {
            return None;
        }
        let kind = match model.placement {
            DormerPlacement::Recessed => kind_name(&model.placement),
            _ => kind_name(&model.kind),
        };
        let pl = self.local(Some(place), [0.0; 3]);
        let whole = self.s.add(
            "IFCELEMENTASSEMBLY",
            vec![
                gid(d.id),
                V::Null,
                name.into(),
                V::Null,
                kind.into(),
                pl.into(),
                V::Null,
                V::Null,
                V::Enum("NOTDEFINED"),
                V::Enum("USERDEFINED"),
            ],
        );
        self.rel_aggregates(gid_of(d.id, "parts"), whole, &parts);
        self.count(Category::Roof);
        Some(whole)
    }

    /// Un `IfcWindowType` par type d'ouverture de fenêtre de toit, avec ses vantaux
    /// (S12.20/REQ-11).
    pub(super) fn write_window_types(&mut self, project: ProjectId) {
        for (kind, (operation, windows)) in std::mem::take(&mut self.window_types) {
            let (partitioning, panels): (_, &[(&'static str, &'static str)]) = match operation {
                RoofWindowOperation::Fixed => ("SINGLE_PANEL", &[("FIXEDCASEMENT", "MIDDLE")]),
                RoofWindowOperation::GlazedRoof => {
                    ("USERDEFINED", &[("FIXEDCASEMENT", "NOTDEFINED")])
                }
                RoofWindowOperation::Pivot => ("SINGLE_PANEL", &[("PIVOTHORIZONTAL", "MIDDLE")]),
                RoofWindowOperation::TopHung => ("SINGLE_PANEL", &[("TOPHUNG", "MIDDLE")]),
                // Partie basse : elle se relève à la verticale, IFC4 n'a pas de mot pour elle.
                RoofWindowOperation::Balcony => (
                    "DOUBLE_PANEL_HORIZONTAL",
                    &[("TOPHUNG", "TOP"), ("OTHEROPERATION", "BOTTOM")],
                ),
            };
            let of = |suffix: &str| gid_of(project, &format!("window-type-{kind}-{suffix}"));
            let mut sets = Vec::new();
            for (k, (how, at)) in panels.iter().enumerate() {
                sets.push(self.s.add(
                    "IFCWINDOWPANELPROPERTIES",
                    vec![
                        of(&format!("panel-{k}")),
                        V::Null,
                        V::Null,
                        V::Null,
                        V::Enum(how),
                        V::Enum(at),
                        V::Null,
                        V::Null,
                        V::Null,
                    ],
                ));
            }
            let t = self.s.add(
                "IFCWINDOWTYPE",
                vec![
                    of("type"),
                    V::Null,
                    kind.as_str().into(),
                    V::Null,
                    V::Null,
                    refs(&sets),
                    V::Null,
                    V::Null,
                    V::Null,
                    V::Enum("SKYLIGHT"),
                    V::Enum(partitioning),
                    V::Null,
                    match partitioning {
                        "USERDEFINED" => kind.as_str().into(),
                        _ => V::Null,
                    },
                ],
            );
            self.s.add(
                "IFCRELDEFINESBYTYPE",
                vec![
                    of("rel"),
                    V::Null,
                    V::Null,
                    V::Null,
                    refs(&windows),
                    t.into(),
                ],
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Une face gauche sort en triangles de même contour ; une face plane reste entière.
    #[test]
    fn faces_planes() {
        let square = |z: f64| {
            vec![
                [0.0, 0.0, 0.0],
                [100.0, 0.0, 0.0],
                [100.0, 100.0, z],
                [0.0, 100.0, 0.0],
            ]
        };
        assert_eq!(planar(&square(0.0)).len(), 1);
        for ring in [square(5.0), square(5.0).into_iter().rev().collect()] {
            let parts = planar(&ring);
            assert_eq!(parts.len(), 2);
            let n = parts.iter().map(|f| newell(f)[2]).sum::<f64>();
            assert!((n - newell(&ring)[2]).abs() < 1e-6, "{n}");
        }
    }

    /// Un cube coupé en biais : deux solides fermés, de même volume à eux deux ; un plan au ras d'une
    /// face ne coupe rien.
    #[test]
    fn solide_coupe() {
        let ring = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        let at = |z: f64| move |q: &Point| [q[0], q[1], z];
        let mut cube: Vec<Vec<P3>> = vec![
            ring.iter().map(at(10.0)).collect(),
            ring.iter().rev().map(at(0.0)).collect(),
        ];
        for k in 0..4 {
            let (a, b) = (ring[k], ring[(k + 1) % 4]);
            cube.push(vec![at(0.0)(&a), at(0.0)(&b), at(10.0)(&b), at(10.0)(&a)]);
        }
        let volume = |s: &Vec<Vec<P3>>| {
            let of = |f: &Vec<P3>| (0..3).map(|i| newell(f)[i] * f[0][i]).sum::<f64>() / 6.0;
            s.iter().map(of).sum::<f64>()
        };
        assert!((volume(&cube) - 1000.0).abs() < 1e-9);
        let [a, b] = cut(cube.clone(), [1.0, 0.5, 1.0, -9.0]);
        assert!(volume(&a) > 1.0 && volume(&b) > 1.0);
        assert!((volume(&a) + volume(&b) - 1000.0).abs() < 1e-6);
        // Recollées, elles redonnent un seul solide.
        assert_eq!(weld(vec![a, b]).len(), 1);
        let [a, b] = cut(cube, [0.0, 0.0, 1.0, 0.0]);
        assert!(a.len() == 6 && b.is_empty());
    }
}
