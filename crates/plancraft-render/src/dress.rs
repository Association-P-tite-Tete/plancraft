//! Habillage de la scène pour le rendu réaliste (S06.11) : ce que le modèle ne décrit pas et que
//! l'œil attend. Vantaux et appuis des fenêtres, porte d'entrée fermée, rives, gouttières et
//! faîtage de la toiture, enduit de façade devant la tranche des planchers. Rien n'est ajouté au
//! projet : seule l'image en profite.

use std::collections::HashMap;

use plancraft_commands::view3d::View3d;
use plancraft_geom::slabs::ring_region;
use plancraft_geom::view3d::{self as v3g, P3};
use plancraft_geom::{Point, WallFrame};
use plancraft_model::{
    Level, Opening, OpeningKind, Project, ProjectId, Wall, WallCategory, WallSide,
};

use crate::model3d::{texture_part, Motif, Part};

/// Section d'un vantail de fenêtre et avancée de sa face, en mm.
const SASH: f64 = 62.0;
const SASH_OUT: f64 = 12.0;
/// Appui de fenêtre : débord, épaisseur, oreilles, en mm.
const SILL: [f64; 3] = [45.0, 45.0, 40.0];
/// Rayon d'une gouttière demi-ronde et d'une tuile faîtière, en mm.
const GUTTER: f64 = 62.0;
const RIDGE: f64 = 105.0;

pub(crate) fn dress(p: &Project, view: &View3d, parts: &mut Vec<Part>) {
    let mut added = Vec::new();
    // Plafond et dessous du plancher sont confondus : le plafond passe juste devant.
    for x in parts.iter_mut().filter(|x| x.category == "ceiling") {
        for q in &mut x.positions {
            q[2] -= 1.0;
        }
    }
    for level in p.levels.iter().filter(|l| view.shows(l.id)) {
        let centre = centre(level);
        let mut fronts = Vec::new();
        for w in &level.walls {
            let f = WallFrame::of(w, &p.wall_types);
            let front = (w.category == WallCategory::Wall)
                .then(|| outside(level, &f, w, centre))
                .flatten();
            if let Some(s) = front {
                let k = if s == WallSide::Left { 1.0 } else { -1.0 };
                fronts.push((w.id, [k * f.n[0], k * f.n[1], 0.0]));
            }
            for o in &w.openings {
                joinery(level, &f, o, front, parts, &mut added);
            }
        }
        if let Some(material) = facade(level, &fronts, parts) {
            slab_edges(p, level, &material, parts, &mut added);
            // Pignons : le triangle sous la toiture continue l'enduit de la façade.
            for x in parts.iter_mut().filter(|x| {
                x.category == "wall"
                    && x.material.is_none()
                    && x.rgba.is_none()
                    && fronts.iter().any(|(id, _)| *id == x.object_id)
            }) {
                x.material = material.material.clone();
                x.rgba = material.rgba;
                x.look = material.look.clone();
            }
        }
    }
    roofs(parts, &mut added);
    parts.extend(added);
    parts.retain(|x| !x.is_empty());
}

fn centre(level: &Level) -> Point {
    let (mut c, mut n) = ([0.0, 0.0], 0.0);
    for q in level.walls.iter().flat_map(|w| [w.start, w.end]) {
        c = [c[0] + q[0], c[1] + q[1]];
        n += 1.0;
    }
    [c[0] / f64::max(n, 1.0), c[1] / f64::max(n, 1.0)]
}

/// Côté extérieur d'un mur de façade : celui qui donne hors du plancher ; aucun pour un mur
/// porteur intérieur. Sans plancher : celui qui tourne le dos au centre du niveau.
fn outside(level: &Level, f: &WallFrame, w: &Wall, centre: Point) -> Option<WallSide> {
    let sides = [WallSide::Right, WallSide::Left];
    let probe = |s: WallSide, d: f64| {
        let k = if s == WallSide::Left { d } else { -d };
        f.at(w.length() / 2.0, f.face(s) + k)
    };
    if level.slabs.is_empty() {
        let far = |s| {
            let q = probe(s, 0.0);
            (q[0] - centre[0]).hypot(q[1] - centre[1])
        };
        return sides.into_iter().max_by(|a, b| far(*a).total_cmp(&far(*b)));
    }
    sides.into_iter().find(|s| {
        let q = probe(*s, 300.0);
        // Un palier ou un balcon est dehors : seul le plus grand plancher fait foi, avec les
        // pièces.
        let floor = level
            .slabs
            .iter()
            .filter_map(|x| x.polygon.first())
            .max_by(|a, b| {
                plancraft_geom::sketch::area(a).total_cmp(&plancraft_geom::sketch::area(b))
            });
        !floor
            .into_iter()
            .chain(level.rooms.iter().filter_map(|r| r.polygon.first()))
            .any(|r| inside(q, r))
    })
}

fn inside(q: Point, ring: &[Point]) -> bool {
    let mut odd = false;
    for i in 0..ring.len() {
        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
        if (a[1] > q[1]) != (b[1] > q[1])
            && q[0] < (b[0] - a[0]) * (q[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            odd = !odd;
        }
    }
    odd
}

fn joinery(
    level: &Level,
    f: &WallFrame,
    o: &Opening,
    outside: Option<WallSide>,
    parts: &mut [Part],
    added: &mut Vec<Part>,
) {
    let [s, e] = o.span();
    let (z0, z1) = (level.elevation + o.sill, level.elevation + o.head_height());
    let fr = o.frame.max(50.0).min((e - s) / 4.0);
    if let Some([o1, o2]) = plancraft_geom::window_band(f, o) {
        let leaves = match o.kind {
            OpeningKind::Double | OpeningKind::Sliding | OpeningKind::FrenchDoor => 2,
            OpeningKind::Fixed => 0,
            _ => 1,
        };
        let mut part = like(parts, o.id, level.id, "frame", "frame");
        let (a, b) = (s + fr, e - fr);
        let (lo, hi) = (o1 - SASH_OUT, o2 + SASH_OUT);
        for k in 0..leaves {
            let w = (b - a) / f64::from(leaves);
            let (x0, x1) = (a + w * f64::from(k), a + w * f64::from(k + 1));
            let (za, zb) = (z0 + fr, z1 - fr);
            let mut bar = |t0: f64, t1: f64, h0: f64, h1: f64| {
                part.prism(&ring_region(&f.rect(t0, t1, lo, hi)), h0, h1);
            };
            bar(x0, x0 + SASH, za, zb);
            bar(x1 - SASH, x1, za, zb);
            bar(x0 + SASH, x1 - SASH, za, za + SASH);
            bar(x0 + SASH, x1 - SASH, zb - SASH, zb);
        }
        added.push(part);
        if let Some(out) = outside.filter(|_| o.sill > 0.0) {
            let face = f.face(out);
            let sgn = if out == WallSide::Left { 1.0 } else { -1.0 };
            let inner = if out == WallSide::Left { o2 } else { o1 };
            let mut sill = Part::new(o.id, level.id, "sill", None);
            let [d, t, ears] = SILL;
            // Pièce d'appui dans le tableau, puis nez en débord.
            sill.prism(&band(f, s, e, inner, face), z0 - 1.0, z0 + 6.0);
            sill.prism(
                &band(f, s - ears, e + ears, face, face + sgn * d),
                z0 - t,
                z0 + 6.0,
            );
            added.push(sill);
        }
        return;
    }
    // Porte d'entrée : vantail fermé, au nu intérieur, avec sa poignée.
    let (Some(out), true) = (
        outside,
        matches!(o.kind, OpeningKind::Swing | OpeningKind::DoubleSwing),
    ) else {
        return;
    };
    for part in parts.iter_mut() {
        if part.object_id == o.id && part.category == "door" {
            part.triangles.clear();
            part.positions.clear();
        }
    }
    let mid = (f.lo + f.hi) / 2.0;
    let mut leaf = like(parts, o.id, level.id, "door", "entrance");
    leaf.prism(
        &ring_region(&f.rect(s + fr, e - fr, mid - 25.0, mid + 25.0)),
        z0 + 8.0,
        z1 - fr,
    );
    added.push(leaf);
    let sgn = if out == WallSide::Left { 1.0 } else { -1.0 };
    let mut handle = Part::new(o.id, level.id, "handle", None);
    let x = e - fr - 70.0;
    let z = z0 + 1050.0;
    for k in [sgn, -sgn] {
        let at = mid + k * 25.0;
        handle.prism(
            &band(f, x - 18.0, x + 18.0, at, at + k * 8.0),
            z - 110.0,
            z + 90.0,
        );
        handle.prism(
            &band(f, x - 9.0, x + 9.0, at + k * 8.0, at + k * 55.0),
            z - 9.0,
            z + 9.0,
        );
        handle.prism(
            &band(f, x - 120.0, x + 9.0, at + k * 40.0, at + k * 57.0),
            z - 9.0,
            z + 9.0,
        );
    }
    added.push(handle);
}

/// Morceau vide de catégorie `new` de l'ouverture `id`, à la couleur ou à la matière choisie pour
/// son morceau `from`.
fn like(
    parts: &[Part],
    id: ProjectId,
    level: ProjectId,
    from: &'static str,
    new: &'static str,
) -> Part {
    let mut part = Part::new(id, level, new, None);
    if let Some(x) = parts
        .iter()
        .find(|x| x.object_id == id && x.category == from)
    {
        part.material = x.material.clone();
        part.rgba = x.rgba;
        part.look = x.look.clone();
    }
    part
}

fn band(f: &WallFrame, a: f64, b: f64, o1: f64, o2: f64) -> plancraft_geom::rooms::Region {
    ring_region(&f.rect(a, b, o1.min(o2), o1.max(o2)))
}

/// Couche extérieure des façades d'un niveau, vidée de sa géométrie : matériau ou finition à
/// reprendre. C'est la couche dont tous les points sont le plus loin vers l'extérieur.
fn facade(level: &Level, fronts: &[(ProjectId, P3)], parts: &[Part]) -> Option<Part> {
    let depth = |x: &Part, n: P3| {
        x.positions
            .iter()
            .map(|q| v3g::dot(*q, n))
            .fold(f64::INFINITY, f64::min)
    };
    let (id, n) = fronts.first()?;
    parts
        .iter()
        .filter(|x| x.level_id == level.id && x.object_id == *id)
        .filter(|x| matches!(x.category, "wall" | "finish"))
        .filter(|x| x.material.is_some() || x.look.is_some())
        .max_by(|a, b| depth(a, *n).total_cmp(&depth(b, *n)))
        .map(|x| Part {
            positions: Vec::new(),
            triangles: Vec::new(),
            uvs: Vec::new(),
            ..x.clone()
        })
}

/// La façade passe devant la tranche des planchers ; la tranche d'une trémie est peinte.
fn slab_edges(
    p: &Project,
    level: &Level,
    facade: &Part,
    parts: &mut [Part],
    added: &mut Vec<Part>,
) {
    for s in &level.slabs {
        let Some(ring) = s.polygon.first() else {
            continue;
        };
        for part in parts
            .iter_mut()
            .filter(|x| x.object_id == s.id && x.category == "slab")
        {
            let mut front = facade.clone();
            // Le motif suit celui du mur de façade : mêmes rangs de briques, même réglage.
            if let Some(face) = facade.face {
                front.motif = Some(Motif {
                    object_id: facade.object_id,
                    face,
                    wall: Some(facade.object_id),
                    origin: 0.0,
                });
            }
            front.face = None;
            front.category = "wall";
            front.object_id = s.id;
            let mut well = Part::new(s.id, level.id, "wall", None);
            for t in std::mem::take(&mut part.triangles) {
                let q = t.map(|i| part.positions[i as usize]);
                if normal(q)[2].abs() > 0.1 {
                    part.triangles.push(t);
                } else if q.iter().all(|x| on_ring([x[0], x[1]], ring)) {
                    front.push(q[0], q[1], q[2]);
                } else {
                    well.push(q[0], q[1], q[2]);
                }
            }
            texture_part(p, level, &mut front);
            added.extend([front, well]);
        }
    }
}

fn on_ring(q: Point, ring: &[Point]) -> bool {
    (0..ring.len()).any(|i| {
        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
        let d = [b[0] - a[0], b[1] - a[1]];
        let l = (d[0] * d[0] + d[1] * d[1]).max(1e-9);
        let t = (((q[0] - a[0]) * d[0] + (q[1] - a[1]) * d[1]) / l).clamp(0.0, 1.0);
        (q[0] - a[0] - t * d[0]).hypot(q[1] - a[1] - t * d[1]) < 1.0
    })
}

fn normal([a, b, c]: [P3; 3]) -> P3 {
    v3g::normalize(v3g::cross(v3g::sub(b, a), v3g::sub(c, a)))
}

type Key = [i64; 3];
fn key(q: P3) -> Key {
    q.map(|x| x.round() as i64)
}

/// Arête d'un pan : extrémités, normales des triangles voisins, troisième sommet.
type Edge = (P3, P3, Vec<P3>, P3);

/// Rives et sous-faces peintes, gouttières au bas des pans, tuiles faîtières sur les arêtes.
fn roofs(parts: &mut [Part], added: &mut Vec<Part>) {
    for part in parts.iter_mut().filter(|x| x.category == "roof") {
        let new = |category| Part::new(part.object_id, part.level_id, category, None);
        let mut fascia = new("fascia");
        let mut gutter = new("gutter");
        let mut ridge = new("ridge");
        // Pans du morceau : normale, sommets. Sous un trou de fenêtre de toit ou de lucarne, le
        // même pan continue plus bas : ce bord-là n'a pas de gouttière.
        let slopes: Vec<(P3, [P3; 3])> = (0..part.triangles.len())
            .map(|k| part.triangle(k))
            .map(|q| (normal(q), q))
            .filter(|(n, _)| n[2] >= 0.1)
            .collect();
        ridge.rgba = part.rgba;
        ridge.material = part.material.clone();
        let mut edges: HashMap<(Key, Key), Edge> = HashMap::new();
        for t in std::mem::take(&mut part.triangles) {
            let q = t.map(|i| part.positions[i as usize]);
            let n = normal(q);
            if n[2] < 0.1 {
                fascia.push(q[0], q[1], q[2]);
                continue;
            }
            part.triangles.push(t);
            for k in 0..3 {
                let (a, b) = (q[k], q[(k + 1) % 3]);
                let id = (key(a).min(key(b)), key(a).max(key(b)));
                edges
                    .entry(id)
                    .or_insert((a, b, Vec::new(), q[(k + 2) % 3]))
                    .2
                    .push(n);
            }
        }
        let mut order: Vec<_> = edges.into_iter().collect();
        order.sort_by_key(|(k, _)| *k);
        for (_, (a, b, n, third)) in order {
            let len = v3g::length(v3g::sub(b, a));
            if len < 200.0 {
                continue;
            }
            match n[..] {
                // Bas de pan : arête libre, horizontale, plus basse que le reste du pan.
                [n] if (a[2] - b[2]).abs() < 1.0 && third[2] > a[2] + 1.0 => {
                    let l = n[0].hypot(n[1]).max(1e-9);
                    let out = [n[0] / l, n[1] / l, 0.0];
                    let mid = v3g::scale(v3g::add(a, b), 0.5);
                    if !slopes
                        .iter()
                        .any(|(m, t)| v3g::dot(*m, n) > 0.999 && goes_on(mid, out, n, t))
                    {
                        trough(&mut gutter, a, b, out);
                    }
                }
                [n, m] if v3g::dot(n, m) < 0.98 => {
                    // Arête saillante : les deux pans descendent en s'écartant.
                    let up = v3g::normalize(v3g::add(n, m));
                    let down = v3g::sub(third, a);
                    if v3g::dot(down, up) < 0.0 {
                        cap(&mut ridge, a, b, up);
                    }
                }
                _ => {}
            }
        }
        added.extend([fascia, gutter, ridge]);
    }
}

/// Le triangle `t` prolonge-t-il, dans le plan de normale `n` qui passe par `o`, le pan vers `out` ?
fn goes_on(o: P3, out: P3, n: P3, t: &[P3; 3]) -> bool {
    if t.iter().any(|q| v3g::dot(v3g::sub(*q, o), n).abs() > 5.0) {
        return false;
    }
    // En plan, la demi-droite de `o` vers `out` coupe-t-elle un côté du triangle devant elle ?
    (0..3).any(|k| {
        let (a, b) = (v3g::sub(t[k], o), v3g::sub(t[(k + 1) % 3], o));
        let side = |q: P3| q[0] * out[1] - q[1] * out[0];
        let along = |q: P3| q[0] * out[0] + q[1] * out[1];
        let (sa, sb) = (side(a), side(b));
        if (sa > 0.0) == (sb > 0.0) {
            return false;
        }
        let u = sa / (sa - sb);
        along(a) + u * (along(b) - along(a)) > 1.0
    })
}

/// Points d'un arc autour de l'axe `a → b`, dans le plan `x`, `y`, de `from` à `to` radians.
fn sweep(part: &mut Part, a: P3, b: P3, x: P3, y: P3, r: f64, span: [f64; 2]) {
    const N: usize = 10;
    let at = |o: P3, k: usize| {
        let t = span[0] + (span[1] - span[0]) * k as f64 / N as f64;
        v3g::add(
            o,
            v3g::add(v3g::scale(x, r * t.cos()), v3g::scale(y, r * t.sin())),
        )
    };
    for k in 0..N {
        part.quad(at(a, k), at(b, k), at(b, k + 1), at(a, k + 1));
    }
}

/// Gouttière demi-ronde sous le bord du pan, avec ses deux fonds.
fn trough(part: &mut Part, a: P3, b: P3, out: P3) {
    use std::f64::consts::PI;
    let down = [0.0, 0.0, -1.0];
    let shift = v3g::add(v3g::scale(out, GUTTER + 6.0), v3g::scale(down, 40.0));
    let (a, b) = (v3g::add(a, shift), v3g::add(b, shift));
    for r in [GUTTER, GUTTER - 3.0] {
        sweep(part, a, b, out, down, r, [0.0, PI]);
    }
    for o in [a, b] {
        for k in 0..8 {
            let t = |k: usize| PI * k as f64 / 8.0;
            let q = |t: f64| {
                v3g::add(
                    o,
                    v3g::add(
                        v3g::scale(out, GUTTER * t.cos()),
                        v3g::scale(down, GUTTER * t.sin()),
                    ),
                )
            };
            part.push(o, q(t(k)), q(t(k + 1)));
        }
    }
}

/// Tuiles faîtières : demi-ronds de 40 cm posés bout à bout sur l'arête.
fn cap(part: &mut Part, a: P3, b: P3, up: P3) {
    let axis = v3g::sub(b, a);
    let len = v3g::length(axis);
    let u = v3g::scale(axis, 1.0 / len);
    let x = v3g::normalize(v3g::cross(u, up));
    let n = (len / 400.0).ceil().max(1.0);
    for k in 0..n as usize {
        let (t0, t1) = (len * k as f64 / n, len * (k as f64 + 1.0) / n);
        let low = v3g::scale(up, -RIDGE * 0.45);
        let at = |t: f64| v3g::add(v3g::add(a, v3g::scale(u, t)), low);
        // Un rang sur deux passe un peu au-dessus de l'autre : recouvrement.
        let r = RIDGE + 6.0 * (k % 2) as f64;
        sweep(part, at(t0), at(t1), x, up, r, [0.0, std::f64::consts::PI]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// S06.11/REQ-12 : le bas d'un pan reçoit une gouttière, pas le bord haut d'un trou de fenêtre
    /// de toit, sous lequel le même pan continue.
    #[test]
    fn no_gutter_above_a_roof_window() {
        // Pan montant vers y, égout à y = 0.
        let at = |x: f64, y: f64| [x, y, 3000.0 + y * 0.5];
        let below = [at(0.0, 0.0), at(4000.0, 0.0), at(4000.0, 1000.0)];
        let n = normal(below);
        let out = [0.0, -1.0, 0.0];
        // Bord bas d'un morceau de pan au-dessus du trou.
        assert!(goes_on(at(3000.0, 2000.0), out, n, &below));
        // Égout : rien plus bas.
        assert!(!goes_on(at(3000.0, 0.0), out, n, &below));
        // Un autre bâtiment plus bas, dans un autre plan, ne compte pas.
        let other = below.map(|q| [q[0], q[1] - 5000.0, q[2]]);
        assert!(!goes_on(at(3000.0, 0.0), out, n, &other));
    }
}
