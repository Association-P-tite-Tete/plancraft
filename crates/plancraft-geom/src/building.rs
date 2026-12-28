//! Bâtiments d'un niveau et bâtiment que couvre une toiture (tickets #726 et #654).
//!
//! Un bâtiment est un contour d'un seul tenant de murs extérieurs. Il est fermé si ses murs entourent
//! une pièce ; un jeu plus petit que [`CLOSE_GAP`] ne l'ouvre pas, et un mur de jardin accolé, qui ne
//! borde aucune pièce, n'en fait pas partie ; un mur mitoyen qui continue derrière la maison s'arrête à
//! elle. Une toiture retient des murs de son bâtiment (`Roof::walls`) : elle le garde même si un autre
//! devient plus grand, reste en place s'il s'ouvre, et n'en couvre jamais un autre d'elle-même s'il est
//! supprimé. Elle peut y ajouter des murs accolés, ceux d'un porche ou d'un auvent. Sans mur retenu
//! (projets d'avant), elle couvre tous les murs extérieurs du niveau.
//!
//! Un toit d'annexe (S15.15) retient des pièces (`Roof::rooms`) : il couvre leurs murs, et s'arrête à la
//! face extérieure du mur commun avec les pièces qu'il ne couvre pas.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use plancraft_model::{Level, Project, ProjectId, Roof, Room, RoomState, Wall, WallType};

use crate::roof::exterior_walls;
use crate::rooms::Region;
use crate::{dist, signed_area, Point, WallFrame};

/// Jeu entre deux murs qui n'ouvre pas un bâtiment, en mm : l'accrochage par défaut du dessin.
pub const CLOSE_GAP: f64 = 50.0;

/// Part de la maison ouverte, une fois refermée, sous laquelle ses pièces fermées ne sont qu'un
/// placard, et non le bâtiment.
const CLOSET_SHARE: f64 = 0.4;

/// Surface sous laquelle des pièces fermées peuvent n'être qu'un placard, en mm² (choix du projet).
const CLOSET_AREA: f64 = 6e6;

/// Même surface quand un mur des pièces va bien plus loin qu'elles, en mm² : le bureau dans un angle
/// d'un hangar ouvert (choix du projet).
const OFFICE_AREA: f64 = 12e6;

/// Hauteur sous laquelle trois murs sans quatrième ne sont que des murets, en mm (choix du projet).
const LOW_WALL: f64 = 1800.0;

/// Part de la hauteur du bâtiment sous laquelle un mur accolé est un mur de jardin (choix du projet).
const FULL_HEIGHT: f64 = 0.9;

/// Surface, en mm², d'une petite maison : au-dessus, un bâtiment fermé n'est jamais la petite pièce
/// d'un plus grand ; en dessous, son porche peut encore entourer autant (choix du projet).
const SMALL_HOUSE: f64 = 40e6;

/// Diagonale d'un angle droit entre deux murs, en nombre d'épaisseurs, arrondie au-dessus.
const CORNER: f64 = 1.5;

/// Distance au plus entre le corps d'un mur et la pièce qu'il borde, en mm : ses doublages.
const LINING_REACH: f64 = 300.0;

/// Écart sous lequel deux coordonnées de murs d'aplomb sont la même, en mm : les arrondis d'une
/// rotation.
const SAME_LINE: f64 = 0.05;

/// Débord d'une pièce de fermeture dans le mur qu'elle touche, en mm.
const OVERRUN: f64 = 5.0;

/// Surface de pièce, en mm², sous laquelle une coupe de mur ne découvre rien.
const BARE: f64 = 1e3;

/// Bâtiment d'un niveau.
#[derive(Debug, Clone, PartialEq)]
pub struct Building {
    /// Contour extérieur ; plusieurs seulement pour des murs séparés sans bâtiment fermé.
    pub rings: Vec<Vec<Point>>,
    /// Murs extérieurs compris dans le contour.
    pub walls: Vec<ProjectId>,
    pub closed: bool,
    /// Murs accolés qui ne bordent aucune pièce : jardin, porche, auvent.
    pub attached: Vec<ProjectId>,
    /// Murs du contour, sans ce qui dépasse des pièces.
    parts: Vec<Wall>,
}

impl Building {
    fn area(&self) -> f64 {
        self.rings.iter().map(|r| signed_area(r).abs()).sum()
    }

    /// Surface du rectangle qui entoure le bâtiment, fermé ou non, dans le sens de ses murs.
    fn size(&self) -> f64 {
        let frame = Frame {
            origin: [0.0, 0.0],
            d: main_wall(&self.parts).map_or([1.0, 0.0], run),
        };
        let points: Vec<Point> = (self.rings.iter().flatten())
            .map(|q| frame.enter(*q))
            .collect();
        crate::bbox(&points).map_or(0.0, |[x0, y0, x1, y1]| (x1 - x0) * (y1 - y0))
    }

    fn has(&self, walls: &[ProjectId]) -> bool {
        self.walls.iter().any(|w| walls.contains(w))
    }

    /// Murs séparés ou maison entrouverte, réunis.
    fn join(all: impl Iterator<Item = Building>) -> Building {
        let mut out = Building {
            rings: Vec::new(),
            walls: Vec::new(),
            closed: false,
            attached: Vec::new(),
            parts: Vec::new(),
        };
        for b in all {
            out.rings.extend(b.rings);
            out.walls.extend(b.walls);
            out.parts.extend(b.parts);
        }
        out
    }

    /// Vrai si trois murs au moins laissent un passage : une maison ouverte, et non deux pignons.
    pub fn open(&self) -> bool {
        !self.closed && self.walls.len() >= 3
    }
}

/// Milieu du corps d'un mur.
fn middle(w: &Wall, types: &[WallType]) -> Point {
    let f = WallFrame::of(w, types);
    f.at(w.length() / 2.0, (f.lo + f.hi) / 2.0)
}

/// Point du corps d'un mur le plus proche de `q`, et sa distance.
fn nearest(w: &Wall, types: &[WallType], q: Point) -> (Point, f64) {
    let f = WallFrame::of(w, types);
    let v = [q[0] - f.origin[0], q[1] - f.origin[1]];
    let t = (v[0] * f.d[0] + v[1] * f.d[1]).clamp(0.0, w.length());
    let o = (v[0] * f.n[0] + v[1] * f.n[1]).clamp(f.lo, f.hi);
    let p = f.at(t, o);
    (p, dist(p, q))
}

/// Repère d'une maison tournée : ses murs y sont d'aplomb.
struct Frame {
    origin: Point,
    /// Direction de l'axe x.
    d: [f64; 2],
}

impl Frame {
    fn enter(&self, q: Point) -> Point {
        let v = crate::sub(q, self.origin);
        [crate::dot(v, self.d), v[1] * self.d[0] - v[0] * self.d[1]]
    }

    fn leave(&self, q: Point) -> Point {
        let (d, o) = (self.d, self.origin);
        [
            o[0] + q[0] * d[0] - q[1] * d[1],
            o[1] + q[0] * d[1] + q[1] * d[0],
        ]
    }
}

/// Vrai si deux directions sont les mêmes à l'angle droit près, à un cheveu près.
fn square(a: [f64; 2], b: [f64; 2]) -> bool {
    crate::cross(a, b).abs().min(crate::dot(a, b).abs()) < SAME_LINE / 1000.0
}

/// Mur dont la direction est suivie, à l'angle droit près, par le plus de mètres de mur ; le plus
/// long d'entre eux donne la direction la plus juste.
fn main_wall(walls: &[Wall]) -> Option<&Wall> {
    let along = |d: [f64; 2]| {
        let same = walls.iter().filter(|w| square(run(w), d));
        same.map(|w| w.length()).sum::<f64>()
    };
    let real = walls.iter().filter(|w| w.length() > 1.0);
    real.max_by(|a, b| {
        let by = |w: &Wall| (along(run(w)).round(), w.length());
        let (a, b) = (by(a), by(b));
        a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))
    })
}

/// Murs d'une maison tournée, remis d'aplomb : un arrondi au millième y laisse des jeux infimes qui
/// séparent des murs en T et décalent des angles. Une seconde rotation peut ramener la maison d'aplomb
/// en gardant ces jeux. `None` si tous les murs de la direction principale sont exactement d'aplomb et
/// alignés, comme dans une maison jamais tournée.
fn upright(walls: &[Wall]) -> Option<(Vec<Wall>, Frame)> {
    let best = main_wall(walls)?;
    let d = run(best);
    let slack = |v: f64| v > 1e-6 && v <= SAME_LINE;
    let exact = |d: [f64; 2]| d[0].abs().min(d[1].abs()) < 1e-9;
    if exact(d) {
        let same: Vec<&Wall> = walls.iter().filter(|w| square(run(w), d)).collect();
        let shifted = [0, 1].iter().any(|&k| {
            let mut all: Vec<f64> = same.iter().flat_map(|w| [w.start[k], w.end[k]]).collect();
            all.sort_by(f64::total_cmp);
            all.windows(2).any(|w| slack(w[1] - w[0]))
        });
        if !shifted && same.iter().all(|w| exact(run(w))) {
            return None;
        }
    }
    let frame = Frame {
        origin: best.start,
        d,
    };
    let mut out = walls.to_vec();
    for w in &mut out {
        (w.start, w.end) = (frame.enter(w.start), frame.enter(w.end));
    }
    // Coordonnées à un cheveu l'une de l'autre : la même.
    for k in [0, 1] {
        let mut all: Vec<f64> = out.iter().flat_map(|w| [w.start[k], w.end[k]]).collect();
        all.sort_by(f64::total_cmp);
        let mut kept: Vec<f64> = Vec::new();
        for x in all {
            if kept.last().is_none_or(|y| x - y > SAME_LINE) {
                kept.push(x);
            }
        }
        let snap = |x: f64| {
            let y = kept[kept.partition_point(|y| *y <= x).max(1) - 1];
            (y / SAME_LINE).round() * SAME_LINE
        };
        for w in &mut out {
            (w.start[k], w.end[k]) = (snap(w.start[k]), snap(w.end[k]));
        }
    }
    Some((out, frame))
}

/// Pièces de mur qui referment les jeux d'au plus `limit` mm entre des bouts libres. Un bout seul
/// rejoint le mur juste devant lui, ou, aussi loin qu'il soit, les murs `house` s'ils sont donnés.
fn bridges(walls: &[Wall], types: &[WallType], limit: f64, house: Option<&[Wall]>) -> Vec<Wall> {
    // Bouts libres : ils ne touchent ni le bout ni le corps d'un autre mur.
    let mut free: Vec<(usize, Point)> = Vec::new();
    for (k, w) in walls.iter().enumerate().filter(|(_, w)| w.length() > 1e-6) {
        let f = WallFrame::of(w, types);
        for (q, t) in [(w.start, 0.0), (w.end, w.length())] {
            let cap = f.at(t, (f.lo + f.hi) / 2.0);
            let mut others = walls.iter().enumerate().filter(|(j, _)| *j != k);
            if !others.any(|(_, o)| {
                [o.start, o.end]
                    .iter()
                    .any(|x| dist(*x, q) <= crate::TOLERANCE)
                    || nearest(o, types, cap).1 <= 1e-3
            }) {
                free.push((k, q));
            }
        }
    }
    let piece = |k: usize, a: Point, b: Point| Wall {
        id: ProjectId::from_u128(0),
        start: a,
        end: b,
        ..walls[k].clone()
    };
    let mut pairs: Vec<(f64, usize, usize)> = Vec::new();
    for i in 0..free.len() {
        for j in i + 1..free.len() {
            let ((k, a), (l, b)) = (free[i], free[j]);
            // Jeu entre les corps : dans un angle, le bout d'un mur s'arrête à la face de l'autre.
            let gap = (dist(a, b))
                .min(nearest(&walls[l], types, a).1)
                .min(nearest(&walls[k], types, b).1);
            let reach = limit + walls[k].thickness.max(walls[l].thickness);
            if k != l && gap <= limit && dist(a, b) <= reach {
                pairs.push((gap, i, j));
            }
        }
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut used = vec![false; free.len()];
    let mut out = Vec::new();
    for (_, i, j) in pairs {
        if !used[i] && !used[j] {
            (used[i], used[j]) = (true, true);
            out.push(piece(free[i].0, free[i].1, free[j].1));
        }
    }
    // Un bout seul.
    let reach = house.map_or(limit.min(CLOSE_GAP), |_| f64::INFINITY);
    for (_, (k, q)) in free.iter().enumerate().filter(|(i, _)| !used[*i]) {
        let others = house.unwrap_or(walls).iter();
        let others = others.filter(|o| !std::ptr::eq(*o, &walls[*k]));
        let near = others.map(|o| nearest(o, types, *q));
        let near = near.min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((p, gap)) = near.filter(|n| n.1 > 1e-6 && n.1 <= reach) {
            let s = (gap + OVERRUN) / gap;
            out.push(piece(
                *k,
                *q,
                [q[0] + (p[0] - q[0]) * s, q[1] + (p[1] - q[1]) * s],
            ));
        }
    }
    out
}

/// Morceaux de l'axe du mur `w` qui ne bordent aucune pièce, d'un côté ni de l'autre.
fn unbordered(w: &Wall, types: &[WallType], rooms: &[Region]) -> Vec<[f64; 2]> {
    let f = WallFrame::of(w, types);
    let len = w.length();
    let mut free = vec![[0.0, len]];
    for ring in rooms.iter().flatten() {
        for k in 0..ring.len() {
            let at = |q: Point| {
                let v = [q[0] - f.origin[0], q[1] - f.origin[1]];
                [v[0] * f.d[0] + v[1] * f.d[1], v[0] * f.n[0] + v[1] * f.n[1]]
            };
            let (a, b) = (at(ring[k]), at(ring[(k + 1) % ring.len()]));
            let near = |o: f64| (f.lo - LINING_REACH..=f.hi + LINING_REACH).contains(&o);
            let along = (a[1] - b[1]).abs() <= 0.02 * (a[0] - b[0]).abs();
            if along && near(a[1]) && near(b[1]) {
                free = crate::framing::cut(&free, a[0].min(b[0]), a[0].max(b[0]));
            }
        }
    }
    free
}

/// Part de la longueur du mur `w` qui borde une pièce, d'un côté au moins.
fn bordering(w: &Wall, types: &[WallType], rooms: &[Region]) -> f64 {
    let len = w.length();
    if len <= 1e-6 {
        return 0.0;
    }
    let free = unbordered(w, types, rooms);
    1.0 - free.iter().map(|[a, b]| b - a).sum::<f64>() / len
}

/// Mur `w` arrêté au dernier des murs `used` qui ferme une pièce contre lui : la suite d'un mur
/// mitoyen, au fond du jardin, n'est pas de la maison.
fn trimmed(w: &Wall, types: &[WallType], rooms: &[Region], used: &[&Wall]) -> Wall {
    let (f, len) = (WallFrame::of(w, types), w.length());
    let axis = |f: &WallFrame| f.at(0.0, (f.lo + f.hi) / 2.0);
    // Étendue, le long de chaque face de `w`, des murs qui le touchent en biais ou d'équerre, et point
    // où se croisent les deux tracés, comme dans un angle dessiné.
    let crossings: Vec<([[f64; 2]; 2], [f64; 2])> = (used.iter())
        .filter(|o| o.id != w.id)
        .filter_map(|o| {
            let g = WallFrame::of(o, types);
            let sin = f.d[0] * g.d[1] - f.d[1] * g.d[0];
            if sin.abs() < 0.2 {
                return None;
            }
            let cross =
                |a: Point, b: Point| ((b[0] - a[0]) * g.d[1] - (b[1] - a[1]) * g.d[0]) / sin;
            let t = cross(axis(&f), axis(&g));
            let half = (g.hi - g.lo) / 2.0 / sin.abs();
            // Le bout d'un mur en biais est coupé d'équerre : une de ses faces s'arrête plus tôt.
            let cos = (f.d[0] * g.d[0] + f.d[1] * g.d[1]).abs();
            let reach = (f.hi - f.lo) / 2.0 / sin.abs() + half * cos + 1.0;
            let near = nearest(o, types, f.at(t, (f.lo + f.hi) / 2.0)).1 <= reach;
            // Un mur en biais ne touche pas les deux faces au même endroit.
            let faces = [f.lo, f.hi].map(|o| {
                let t = cross(f.at(0.0, o), axis(&g));
                [t - half, t + half]
            });
            let at = cross(w.start, o.start);
            // Un mur en biais arrêté à la face de `w` ne ferme l'angle que si `w` le dépasse. Celui dont
            // le tracé atteint celui de `w` fait un angle dessiné, quel que soit leur alignement.
            let q = f.at(at, 0.0);
            let k = crate::dot(crate::sub(q, o.start), g.d).clamp(0.0, o.length());
            let short = cos > 1e-6 && crate::dist(q, g.at(k, 0.0)) > 1.0;
            let ends = match short {
                true => [faces[0][0].min(faces[1][0]), faces[0][1].max(faces[1][1])],
                false => [at, at],
            };
            near.then_some((faces, ends))
        })
        .collect();
    let free = unbordered(w, types, rooms);
    let (mut from, mut to) = (0.0, len);
    for [a, b] in &free {
        if *a <= 1e-6 && *b < len - 1e-6 {
            let ends = |c: &[f64; 2]| (b - LINING_REACH..=b + 1.0).contains(&c[1]);
            let last = crossings.iter().filter(|(c, _)| c.iter().any(ends));
            from = last.map(|x| x.1[0]).fold(f64::INFINITY, f64::min);
        }
        if *b >= len - 1e-6 && *a > 1e-6 {
            let ends = |c: &[f64; 2]| (a - 1.0..=a + LINING_REACH).contains(&c[0]);
            let last = crossings.iter().filter(|(c, _)| c.iter().any(ends));
            to = last.map(|x| x.1[1]).fold(f64::NEG_INFINITY, f64::max);
        }
    }
    let mut out = w.clone();
    let point = |t: f64| [w.start[0] + f.d[0] * t, w.start[1] + f.d[1] * t];
    if from.is_finite() && from > CLOSE_GAP {
        out.start = point(from);
    }
    if to.is_finite() && len - to > CLOSE_GAP {
        out.end = point(to);
    }
    out
}

/// Murs de `loose` reliés de proche en proche au bâtiment formé par `parts`.
fn chained(parts: &[Wall], loose: &[&Wall], types: &[WallType]) -> Vec<ProjectId> {
    let touches = |a: &Wall, b: &Wall| {
        let end = |w: &Wall, o: &Wall| {
            let near = |q: &Point| nearest(o, types, *q).1 <= CLOSE_GAP;
            [w.start, w.end].iter().any(near)
        };
        end(a, b) || end(b, a)
    };
    let mut linked: Vec<&Wall> = Vec::new();
    loop {
        let known = |w: &Wall| linked.iter().any(|x| x.id == w.id);
        let next = loose.iter().find(|w| {
            !known(w) && (parts.iter().chain(linked.iter().copied())).any(|o| touches(w, o))
        });
        match next {
            Some(w) => linked.push(w),
            None => return linked.iter().map(|w| w.id).collect(),
        }
    }
}

/// Distance de la pièce la plus proche au point de `w`, bouts ou milieu, qui en est le plus loin.
fn away(w: &Wall, types: &[WallType], rooms: &[Region]) -> f64 {
    let f = WallFrame::of(w, types);
    let len = w.length();
    let spots = [0.0, len / 2.0, len];
    let spots = spots
        .into_iter()
        .flat_map(|t| [f.at(t, f.lo), f.at(t, f.hi)]);
    let sides = || {
        let rings = rooms.iter().flatten();
        rings.flat_map(|r| (0..r.len()).map(move |k| (r[k], r[(k + 1) % r.len()])))
    };
    let near = |q: Point| {
        sides()
            .map(|(a, b)| crate::segment_distance(q, a, b))
            .fold(f64::INFINITY, f64::min)
    };
    spots.map(near).fold(0.0, f64::max)
}

/// Contours extérieurs seulement : les cours intérieures restent sous la toiture.
fn outer_rings(rings: Vec<Vec<Point>>) -> Vec<Vec<Point>> {
    let hidden = |k: usize| {
        let mut others = rings.iter().enumerate().filter(|(j, _)| *j != k);
        others.any(|(_, o)| begins_in(&rings[k], o))
    };
    let kept = (0..rings.len()).filter(|k| !rings[*k].is_empty() && !hidden(*k));
    kept.map(|k| rings[k].clone()).collect()
}

fn begins_in(r: &[Point], ring: &[Point]) -> bool {
    let q = r.first();
    q.is_some_and(|q| crate::elevation::contains(ring, *q))
}

/// Bâtiments formés par `walls`, les jeux d'au plus `limit` mm refermés.
fn group(walls: &[Wall], types: &[WallType], limit: f64) -> Vec<Building> {
    let Some((straight, frame)) = upright(walls) else {
        return group_upright(walls, types, limit);
    };
    let mut all = group_upright(&straight, types, limit);
    for b in &mut all {
        for q in b.rings.iter_mut().flatten() {
            *q = frame.leave(*q);
        }
        for w in &mut b.parts {
            (w.start, w.end) = (frame.leave(w.start), frame.leave(w.end));
        }
    }
    all
}

/// Murs coupés `cut` et leur contour. Une coupe qui laisserait une pièce de `rooms` hors du contour est
/// défaite : le mur garde sa longueur, celle qu'il a dans `whole`.
fn still_over(
    mut cut: Vec<Wall>,
    whole: &[&Wall],
    types: &[WallType],
    rooms: &[Region],
) -> (Vec<Wall>, Vec<Vec<Point>>) {
    let inside = crate::slabs::union(rooms);
    let under = |walls: &[Wall]| {
        let rings = outer_rings(crate::slabs::footprint_and_rooms(walls, types).0);
        let over: Vec<Region> = rings.iter().map(|r| crate::slabs::ring_region(r)).collect();
        let bare = crate::slabs::difference(&inside, &crate::slabs::union(&over));
        (rings, crate::slabs::area(&bare))
    };
    let (mut rings, mut bare) = under(&cut);
    for k in 0..cut.len() {
        if bare <= BARE {
            break;
        }
        if cut[k] == *whole[k] {
            continue;
        }
        let short = std::mem::replace(&mut cut[k], whole[k].clone());
        let (next, left) = under(&cut);
        if left < bare - BARE {
            (rings, bare) = (next, left);
        } else {
            cut[k] = short;
        }
    }
    if bare > BARE {
        // Il faut en défaire plusieurs à la fois.
        let all: Vec<Wall> = whole.iter().map(|w| (*w).clone()).collect();
        let (next, left) = under(&all);
        if left < bare - BARE {
            return (all, next);
        }
    }
    (cut, rings)
}

/// [`group`], murs d'aplomb.
fn group_upright(walls: &[Wall], types: &[WallType], limit: f64) -> Vec<Building> {
    let mut all = walls.to_vec();
    all.extend(bridges(walls, types, limit, None));
    let (rings, rooms) = crate::slabs::footprint_and_rooms(&all, types);
    let mut out = Vec::new();
    for ring in outer_rings(rings) {
        let own: Vec<&Wall> = (all.iter())
            .filter(|w| crate::elevation::contains(&ring, middle(w, types)))
            .collect();
        let inner: Vec<Region> = (rooms.iter())
            .filter(|room| begins_in(&room[0], &ring))
            .cloned()
            .collect();
        let mut shares: Vec<f64> = own.iter().map(|w| bordering(w, types, &inner)).collect();
        // Bout de mur dans l'épaisseur d'un angle : il ne touche pas la pièce, mais ferme le contour.
        let bordered = own.iter().zip(&shares).filter(|(_, s)| **s > 0.0);
        let thick = bordered.map(|(w, _)| w.thickness).fold(0.0, f64::max);
        for (w, s) in own.iter().zip(&mut shares).filter(|(_, s)| **s <= 0.0) {
            if away(w, types, &inner) <= CORNER * thick {
                *s = 1.0;
            }
        }
        let real = |w: &&Wall| w.id != ProjectId::from_u128(0);
        let building = |ring: Vec<Point>, walls: &[&Wall], closed: bool| Building {
            walls: walls.iter().copied().filter(real).map(|w| w.id).collect(),
            rings: vec![ring],
            closed,
            attached: Vec::new(),
            parts: walls.iter().map(|w| (*w).clone()).collect(),
        };
        let used: Vec<&Wall> = (own.iter().zip(&shares))
            .filter(|(_, s)| **s > 0.0)
            .map(|(w, _)| *w)
            .collect();
        if used.is_empty() || (limit.is_finite() && closet_only(&own, &shares, &inner, types)) {
            out.push(building(ring, &own, false));
        } else {
            // Sans les murs accolés qui ne bordent aucune pièce, ni la suite des murs mitoyens ;
            // ils pouvaient relier deux bâtiments.
            let kept: Vec<Wall> = (used.iter().zip(shares.iter().filter(|s| **s > 0.0)))
                .map(|(w, s)| match *s < 1.0 {
                    true => trimmed(w, types, &inner, &used),
                    false => (*w).clone(),
                })
                .collect();
            let lengths = |all: &[&Wall]| all.iter().map(|w| w.length()).sum::<f64>();
            let same = lengths(&kept.iter().collect::<Vec<_>>()) >= lengths(&own) - 1e-6;
            if used.len() == own.len() && same {
                out.push(building(ring, &own, true));
                continue;
            }
            let loose: Vec<&Wall> = (own.iter().zip(&shares))
                .filter(|(w, s)| **s <= 0.0 && real(w))
                .map(|(w, _)| *w)
                .collect();
            let (kept, rings) = still_over(kept, &used, types, &inner);
            for ring in rings {
                let own: Vec<&Wall> = (kept.iter())
                    .filter(|w| crate::elevation::contains(&ring, middle(w, types)))
                    .collect();
                let mut b = building(ring, &own, true);
                b.attached = chained(&b.parts, &loose, types);
                out.push(b);
            }
        }
    }
    out
}

/// Direction du tracé d'un mur.
fn run(w: &Wall) -> [f64; 2] {
    crate::wall_edit::direction(w.start, w.end)
}

/// Vrai si `w` prolonge un des murs `others`, ou le longe : la suite d'un mur mitoyen.
fn in_line(w: &Wall, others: &[&Wall]) -> bool {
    others.iter().any(|o| {
        let (a, b) = (run(o), run(w));
        let off = |q: Point| ((q[0] - o.start[0]) * a[1] - (q[1] - o.start[1]) * a[0]).abs();
        (a[0] * b[1] - a[1] * b[0]).abs() < 0.02
            && off(w.start).min(off(w.end)) <= (o.thickness + w.thickness) / 2.0
    })
}

/// Vrai si une maison tient entre deux murs mitoyens plus longs qu'elle : deux murs parallèles la
/// dépassent, et aucun autre mur n'entoure plus grand qu'elle.
fn between_party_walls(own: &[&Wall], shares: &[f64]) -> bool {
    let all = || own.iter().copied().zip(shares.iter().copied());
    let around: Vec<&Wall> = all().filter(|(_, s)| *s > 0.0).map(|x| x.0).collect();
    let long: Vec<&Wall> = all()
        .filter(|(w, s)| *s > 0.0 && w.length() * (1.0 - s) > 2.0 * CORNER * w.thickness)
        .map(|x| x.0)
        .collect();
    let facing = |a: &Wall, b: &Wall| {
        let (u, v) = (run(a), run(b));
        (u[0] * v[1] - u[1] * v[0]).abs() < 0.2 && !in_line(a, &[b])
    };
    let mut loose = all().filter(|(w, s)| *s <= 0.0 && w.height >= LOW_WALL);
    long.iter().any(|a| long.iter().any(|b| facing(a, b)))
        && loose.all(|(w, _)| in_line(w, &around))
}

/// `find` sur les murs `walls`, d'aplomb et leurs bouts libres refermés au plus court ; les `house`
/// premiers sont ceux de la maison. Rend aussi le repère du résultat s'il est tourné.
fn shut<T>(
    walls: Vec<Wall>,
    house: usize,
    types: &[WallType],
    find: impl Fn(&[Wall]) -> T,
) -> (T, Option<Frame>) {
    let (mut walls, frame) = match upright(&walls) {
        Some((w, f)) => (w, Some(f)),
        None => (walls, None),
    };
    let more = bridges(&walls, types, f64::INFINITY, Some(&walls[..house]));
    walls.extend(more);
    (find(&walls), frame)
}

/// Surface qu'enferment en plus les murs `extra` autour du bâtiment `b`, leurs bouts libres refermés
/// au plus court.
fn enclosed(b: &Building, extra: &[Wall], types: &[WallType]) -> f64 {
    let mut walls = b.parts.clone();
    walls.extend(extra.iter().cloned());
    let (rooms, frame) = shut(walls, b.parts.len(), types, |w| {
        crate::slabs::footprint_and_rooms(w, types).1
    });
    let inside = |q: Point| {
        let q = frame.as_ref().map_or(q, |f| f.leave(q));
        b.rings.iter().any(|r| crate::elevation::contains(r, q))
    };
    let outer = rooms.iter().map(|r| &r[0]);
    let outer = outer.filter(|r| interior(r).is_some_and(|q| !inside(q)));
    outer.map(|r| signed_area(r).abs()).sum()
}

/// Vrai si les pièces fermées `rooms` ne sont qu'un placard dans une maison ouverte : elles sont
/// petites, un peu moins si leurs murs vont bien plus loin, et la maison refermée est bien plus
/// grande.
fn closet_only(own: &[&Wall], shares: &[f64], rooms: &[Region], types: &[WallType]) -> bool {
    let room: f64 = rooms.iter().map(|r| signed_area(&r[0]).abs()).sum();
    let beyond = shares.iter().any(|s| *s > 0.0 && *s < 0.5);
    let most = if beyond { OFFICE_AREA } else { CLOSET_AREA };
    if beyond && between_party_walls(own, shares) {
        return false;
    }
    if room >= most || (!beyond && shares.iter().all(|s| *s > 0.0)) {
        return false;
    }
    let mut walls: Vec<Wall> = own.iter().map(|w| (*w).clone()).collect();
    walls.extend(bridges(&walls, types, f64::INFINITY, None));
    let (_, shut) = crate::slabs::footprint_and_rooms(&walls, types);
    room < CLOSET_SHARE * shut.iter().map(|r| signed_area(&r[0]).abs()).sum::<f64>()
}

/// Murs en paquets dont les rectangles englobants ne se touchent pas : la maison et le garage détaché,
/// chacun d'aplomb à sa façon.
fn separate(walls: &[Wall], types: &[WallType]) -> Vec<Vec<Wall>> {
    let mut packs: Vec<([f64; 4], Vec<usize>)> = Vec::new();
    for (k, w) in walls.iter().enumerate() {
        let f = WallFrame::of(w, types);
        let Some([x0, y0, x1, y1]) = crate::bbox(&f.rect(0.0, w.length(), f.lo, f.hi)) else {
            continue;
        };
        let far = CLOSE_GAP + w.thickness;
        let mut pack = ([x0 - far, y0 - far, x1 + far, y1 + far], vec![k]);
        // Réunir le paquet à ceux qu'il touche peut lui en faire toucher d'autres.
        while let Some(i) = packs.iter().position(|(b, _)| {
            let a = &pack.0;
            a[0] <= b[2] && b[0] <= a[2] && a[1] <= b[3] && b[1] <= a[3]
        }) {
            let (b, more) = packs.swap_remove(i);
            let a = pack.0;
            pack.0 = [
                a[0].min(b[0]),
                a[1].min(b[1]),
                a[2].max(b[2]),
                a[3].max(b[3]),
            ];
            pack.1.extend(more);
        }
        packs.push(pack);
    }
    let own = |mut ids: Vec<usize>| {
        ids.sort_unstable();
        ids.into_iter().map(|k| walls[k].clone()).collect()
    };
    packs.into_iter().map(|(_, ids)| own(ids)).collect()
}

/// Derniers niveaux calculés : murs extérieurs, types de mur et bâtiments trouvés.
type Known = (Vec<Wall>, Vec<WallType>, Rc<Vec<Building>>);

/// Nombre de niveaux gardés : l'avant et l'après d'une commande sur une maison à étages.
const KNOWN_LEVELS: usize = 8;

thread_local! {
    static KNOWN: RefCell<VecDeque<Known>> = const { RefCell::new(VecDeque::new()) };
}

/// Bâtiments du niveau, du plus grand au plus petit. Chaque toiture et chaque avis les demandent : ils
/// ne sont recalculés que si un mur extérieur ou un type de mur a changé.
pub fn buildings(p: &Project, level: &Level) -> Rc<Vec<Building>> {
    let walls = exterior_walls(level);
    let known = KNOWN.with_borrow(|k| {
        let mut k = k.iter();
        let same = k.find(|(w, t, _)| *w == walls && *t == p.wall_types);
        same.map(|(_, _, all)| all.clone())
    });
    if let Some(all) = known {
        return all;
    }
    let apart = separate(&walls, &p.wall_types).into_iter();
    let mut all: Vec<Building> = apart
        .flat_map(|walls| group(&walls, &p.wall_types, CLOSE_GAP))
        .collect();
    // À surface égale au mm² près, le plus à gauche puis le plus bas.
    all.sort_by(|a, b| {
        let corner = |b: &Building| {
            let first = b.rings.first().and_then(crate::bbox);
            first.map_or([0.0; 2], |r| [r[0], r[1]])
        };
        let ([x0, y0], [x1, y1]) = (corner(a), corner(b));
        (b.area().round().total_cmp(&a.area().round()))
            .then(x0.total_cmp(&x1))
            .then(y0.total_cmp(&y1))
    });
    let all = Rc::new(all);
    KNOWN.with_borrow_mut(|k| {
        k.truncate(KNOWN_LEVELS - 1);
        k.push_front((walls, p.wall_types.clone(), all.clone()));
    });
    all
}

/// Vrai si tous les murs que retient la toiture sont supprimés.
pub fn lost(level: &Level, roof: &Roof) -> bool {
    if !roof.rooms.is_empty() {
        return !level.rooms.iter().any(|r| roof.rooms.contains(&r.id));
    }
    !roof.walls.is_empty() && !roof.walls.iter().any(|id| exists(level, *id))
}

fn exists(level: &Level, id: ProjectId) -> bool {
    level.walls.iter().any(|w| w.id == id)
}

/// Vrai si la toiture couvre une maison ouverte : ses murs `building` laissent un passage, ou il en
/// manque.
pub fn is_open(level: &Level, roof: &Roof, building: &Building) -> bool {
    if !roof.rooms.is_empty() {
        return !building.closed;
    }
    !roof.walls.is_empty()
        && (building.open()
            || (!building.closed && roof.walls.iter().any(|id| !exists(level, *id))))
}

/// Tous les murs extérieurs du niveau, d'un seul tenant ou non : ce que couvre une toiture qui ne
/// retient aucun mur (projets d'avant).
fn everything(p: &Project, level: &Level) -> Building {
    let walls = exterior_walls(level);
    Building {
        rings: outer_rings(crate::slabs::footprint(&walls, &p.wall_types)),
        walls: walls.iter().map(|w| w.id).collect(),
        closed: false,
        attached: Vec::new(),
        parts: walls,
    }
}

/// Bâtiment `b` agrandi de ceux de ses murs accolés que nomme `ids`.
fn extended(b: &Building, p: &Project, level: &Level, ids: &[ProjectId]) -> Building {
    let named = |w: &&Wall| b.attached.contains(&w.id) && ids.contains(&w.id);
    let extra: Vec<&Wall> = level.walls.iter().filter(named).collect();
    let linked = chained(&b.parts, &extra, &p.wall_types);
    if linked.is_empty() {
        return b.clone();
    }
    let mut out = b.clone();
    out.attached.retain(|id| !linked.contains(id));
    let added = extra.into_iter().filter(|w| linked.contains(&w.id));
    out.parts.extend(added.cloned());
    out.walls.extend(linked);
    // Le toit d'un porche couvre ce que ses murs entourent, et non leur seule épaisseur.
    let (mut rings, frame) = shut(out.parts.clone(), b.parts.len(), &p.wall_types, |w| {
        outer_rings(crate::slabs::footprint(w, &p.wall_types))
    });
    for q in rings.iter_mut().flatten() {
        *q = frame.as_ref().map_or(*q, |f| f.leave(*q));
    }
    let own = |r: &Vec<Point>| {
        let on = |w: &Wall| crate::elevation::contains(r, middle(w, &p.wall_types));
        b.parts.iter().any(on)
    };
    out.rings = rings.into_iter().filter(own).collect();
    out
}

/// Largeur, en mm, sous laquelle un bout de contour est le bord d'un mur, et non un côté du toit.
const EAR: f64 = 300.0;

/// Emprise d'un toit d'annexe.
#[derive(Debug, Clone, PartialEq)]
pub struct Annex {
    pub building: Building,
    /// Reste du niveau, murs compris : la maison, contre laquelle le toit s'arrête.
    pub house: Region,
    /// Annexes sous un autre toit, jusqu'à l'axe des murs communs.
    pub annexes: Region,
}

/// Murs le long d'un côté de pièce.
struct Beside {
    /// Direction de l'extérieur de la pièce.
    out: [f64; 2],
    /// Du bord de la pièce à l'axe et à l'autre face du plus gros mur, en mm ; `None` sans mur.
    wall: Option<[f64; 2]>,
}

/// Mur le long de chaque côté de `ring`.
fn beside(ring: &[Point], walls: &[Wall], types: &[WallType]) -> Vec<Beside> {
    let n = ring.len();
    let side = |k: usize| {
        let (a, b) = (ring[k], ring[(k + 1) % n]);
        let d = crate::wall_edit::direction(a, b);
        let out = [d[1], -d[0]];
        let len = dist(a, b);
        let deep = walls.iter().filter_map(|w| {
            let f = WallFrame::of(w, types);
            if crate::cross(f.d, d).abs() > 0.02 {
                return None;
            }
            let at = |o: f64| crate::dot(crate::sub(f.at(0.0, o), a), out);
            let (near, far) = (at(f.lo).min(at(f.hi)), at(f.lo).max(at(f.hi)));
            let ends = [w.start, w.end].map(|q| crate::dot(crate::sub(q, a), d));
            let shared = ends[0].max(ends[1]).min(len) - ends[0].min(ends[1]).max(0.0);
            let beside = (-OVERRUN..=LINING_REACH).contains(&near) && far > 0.0;
            (beside && shared > 1.0).then_some([(near + far) / 2.0, far])
        });
        let wall = deep.max_by(|x, y| x[1].total_cmp(&y[1]));
        Beside { out, wall }
    };
    (0..n).map(side).collect()
}

/// Pièce `room` et les murs qui la bordent, jusqu'à leur autre face, angles saillants compris. Ouverte,
/// elle garde la place du mur qui lui manque, de l'épaisseur des autres. Seul l'axe du mur est à elle
/// contre les pièces `half`, sous un autre toit d'annexe : chacun couvre sa moitié.
fn with_walls(room: &Room, walls: &[Wall], types: &[WallType], half: &Region) -> Region {
    let Some(ring) = room.polygon.first() else {
        return Vec::new();
    };
    let n = ring.len();
    let sides = beside(ring, walls, types);
    let deepest = (sides.iter().filter_map(|s| s.wall)).fold(0.0, |m, w| f64::max(m, w[1]));
    let missing = match room.state {
        RoomState::Closed => 0.0,
        _ => deepest,
    };
    let sides = sides.iter().enumerate().map(|(k, s)| {
        let [axis, far] = s.wall.unwrap_or([missing / 2.0, missing]);
        let (a, b) = (ring[k], ring[(k + 1) % n]);
        let beyond = |t: &f64| {
            let q = [0, 1].map(|i| a[i] + (b[i] - a[i]) * t + s.out[i] * (far + 5.0));
            half.iter().any(|r| crate::elevation::contains(r, q))
        };
        let shared = [0.1, 0.3, 0.5, 0.7, 0.9].iter().any(beyond);
        (s.out, if shared { axis } else { far })
    });
    crate::slabs::union(&[
        room.polygon[..1].to_vec(),
        crate::slabs::ring_region(&shifted(ring, &sides.collect::<Vec<_>>())),
    ])
}

/// Contour `ring` dont chaque côté avance de sa distance, dans sa direction : un seul contour, car des
/// bandes assemblées bord à bord laisseraient des fentes sur une maison tournée.
fn shifted(ring: &[Point], sides: &[([f64; 2], f64)]) -> Vec<Point> {
    let n = ring.len();
    let shift = |q: Point, (o, r): ([f64; 2], f64)| [q[0] + o[0] * r, q[1] + o[1] * r];
    let mut wide = Vec::with_capacity(n);
    for k in 0..n {
        let (q, s, t) = (ring[k], sides[(k + n - 1) % n], sides[k]);
        let sin = s.0[0] * t.0[1] - s.0[1] * t.0[0];
        if sin.abs() > 0.02 {
            wide.push([
                q[0] + (s.1 * t.0[1] - t.1 * s.0[1]) / sin,
                q[1] + (t.1 * s.0[0] - s.1 * t.0[0]) / sin,
            ]);
        } else {
            wide.extend([shift(q, s), shift(q, t)]);
        }
    }
    wide
}

/// Pièce `room` élargie d'un millimètre : murs et pièce, arrondis chacun de son côté, se touchent.
fn swollen(room: &Region) -> Region {
    let Some(ring) = room.first() else {
        return Vec::new();
    };
    let n = ring.len();
    let sides = (0..n).map(|k| {
        let d = crate::wall_edit::direction(ring[k], ring[(k + 1) % n]);
        ([d[1], -d[0]], 1.0)
    });
    crate::slabs::ring_region(&shifted(ring, &sides.collect::<Vec<_>>()))
}

/// Contour sans ses sommets alignés ni ses pointes de moins d'un millimètre de large, que laisse le
/// découpage d'une maison tournée ; coordonnées au millième.
fn trim_spikes(mut r: Vec<Point>) -> Vec<Point> {
    let thin = |r: &[Point], k: usize| {
        let n = r.len();
        let (p, q, s) = (r[(k + n - 1) % n], r[k], r[(k + 1) % n]);
        let longest = dist(p, q).max(dist(q, s));
        crate::cross(crate::sub(q, p), crate::sub(s, q)).abs() < longest.max(1e-6)
    };
    while let Some(k) = (0..r.len()).find(|k| r.len() > 3 && thin(&r, *k)) {
        r.remove(k);
    }
    for v in r.iter_mut().flatten() {
        *v = (*v * 1e3).round() / 1e3;
    }
    r
}

/// Contour sans ses oreilles de moins de [`EAR`] de large : le bout d'un mur d'annexe plus épais que
/// celui de la maison passe devant sa façade, et n'est pas un côté du toit.
fn trim_ears(mut r: Vec<Point>) -> Vec<Point> {
    // Côté `k` : bout de l'oreille, entre deux côtés de sens opposés qui tournent du même côté.
    let ear = |r: &[Point], k: usize| {
        let n = r.len();
        let at = |i: usize| r[(k + n + i - 1) % n];
        let (p, q, s, t) = (at(0), at(1), at(2), at(3));
        let (a, b) = (
            crate::wall_edit::direction(p, q),
            crate::wall_edit::direction(s, t),
        );
        let tip = crate::sub(s, q);
        let convex = crate::cross(a, tip) > 0.0 && crate::cross(tip, b) > 0.0;
        if !convex || dist(q, s) > EAR || crate::dot(a, b) > -0.9998 {
            return None;
        }
        // Le plus court des deux longs côtés s'en va : l'autre s'arrête où passait le suivant.
        let (before, after) = (at(n - 1), at(4));
        let short_last = dist(s, t) < dist(p, q);
        let (line, next) = match short_last {
            true => ((p, a), (t, crate::sub(after, t))),
            false => ((t, b), (p, crate::sub(p, before))),
        };
        let den = crate::cross(line.1, next.1);
        let long = dist(s, t).min(dist(p, q));
        let u = crate::cross(crate::sub(next.0, line.0), next.1) / den;
        let x = [line.0[0] + line.1[0] * u, line.0[1] + line.1[1] * u];
        // La pointe d'un angle aigu n'est pas une oreille : le côté suivant doit la fermer.
        let near = den.abs() > 1e-6 && dist(x, if short_last { t } else { p }) <= 2.0 * EAR;
        (near && long <= 4.0 * EAR).then_some((short_last, x))
    };
    while let Some((k, (short_last, x))) =
        (0..r.len()).find_map(|k| (r.len() > 4).then(|| ear(&r, k)).flatten().map(|e| (k, e)))
    {
        let n = r.len();
        // Sommets de l'oreille : son bout, et celui du côté court.
        let end = if short_last {
            (k + 2) % n
        } else {
            (k + n - 1) % n
        };
        r[end] = x;
        let mut gone = [k, (k + 1) % n];
        gone.sort_unstable();
        r.remove(gone[1]);
        r.remove(gone[0]);
    }
    trim_spikes(r)
}

/// Emprise du toit d'annexe qui couvre les pièces `ids` : leurs murs, sauf ceux qu'elles partagent avec
/// une pièce qu'il ne couvre pas. `None` si une pièce manque ou si elles ne se touchent pas toutes.
pub fn annex(p: &Project, level: &Level, ids: &[ProjectId]) -> Option<Annex> {
    let rooms = level.rooms.iter().filter(|r| !r.polygon.is_empty());
    let (own, others): (Vec<&Room>, Vec<&Room>) = rooms.partition(|r| ids.contains(&r.id));
    if own.is_empty() {
        return None;
    }
    let types = &p.wall_types;
    let closed = own.iter().all(|r| r.state == RoomState::Closed);
    let filled = |r: &&Room| r.polygon[..1].to_vec();
    let inside = crate::slabs::union(&own.iter().map(filled).collect::<Vec<_>>());
    let grown = |all: &[&Room], half: &Region| {
        let all = all.iter().map(|r| with_walls(r, &level.walls, types, half));
        crate::slabs::union(&all.collect::<Vec<_>>())
    };
    // Une pièce ouverte compte tant qu'il lui reste un mur qui ne borde pas aussi l'autre côté.
    let borders = |r: &Room, w: &Wall| {
        let sides = beside(&r.polygon[0], std::slice::from_ref(w), types);
        sides.iter().any(|s| s.wall.is_some())
    };
    let stands = |r: &Room, others: &[&Room]| {
        let alone = |w: &Wall| borders(r, w) && !others.iter().any(|o| borders(o, w));
        r.state == RoomState::Closed || level.walls.iter().any(alone)
    };
    if !own.iter().any(|r| stands(r, &others)) {
        return None;
    }
    let shut = others.iter().copied().filter(|r| stands(r, &own));
    // Un autre toit d'annexe s'arrête à l'axe du mur commun, comme celui-ci ; la maison garde le sien.
    let roofed = |r: &&Room| level.roofs.iter().any(|x| x.rooms.contains(&r.id));
    let (annexes, house): (Vec<&Room>, Vec<&Room>) = shut.partition(roofed);
    let house = crate::slabs::difference(&grown(&house, &Vec::new()), &inside);
    let annexes = crate::slabs::difference(&grown(&annexes, &inside), &inside);
    let rest = crate::slabs::union(&[house.clone(), annexes.clone()]);
    // Seuls les vrais murs comptent : un côté peut longer deux murs d'épaisseurs différentes.
    let solid: Vec<Region> = (crate::slabs::footprint(&level.walls, types).into_iter())
        .map(|r| crate::slabs::ring_region(&r))
        .collect();
    let whole = grown(&own, &Vec::new());
    let mut body: Vec<Region> = own.iter().map(|r| swollen(&filled(r))).collect();
    body.push(match closed {
        true => crate::slabs::intersection(&whole, &crate::slabs::union(&solid)),
        false => whole,
    });
    let body = crate::slabs::difference(&crate::slabs::union(&body), &rest);
    // Contours extérieurs, dans le sens trigonométrique ; les éclats du découpage sont écartés.
    let rings = crate::slabs::union(&[inside, body]).into_iter();
    let mut rings: Vec<Vec<Point>> = rings.map(trim_spikes).collect();
    rings.retain(|r| signed_area(r) > OVERRUN * OVERRUN);
    let [ring] = rings.as_slice() else {
        return None;
    };
    let ring = &trim_ears(ring.clone());
    let within = |w: &&Wall| crate::elevation::contains(ring, middle(w, types));
    let parts: Vec<Wall> = exterior_walls(level)
        .iter()
        .filter(within)
        .cloned()
        .collect();
    Some(Annex {
        building: Building {
            walls: parts.iter().map(|w| w.id).collect(),
            rings: vec![ring.clone()],
            closed,
            attached: Vec::new(),
            parts,
        },
        house,
        annexes,
    })
}

/// Pièces du toit d'annexe `roof` après un changement de murs : une pièce coupée en deux reste couverte
/// en entier, une pièce supprimée n'y est plus. Toutes supprimées, elle les garde en mémoire.
fn keep_rooms(
    (p0, before): (&Project, &Level),
    after: &Level,
    old: &Roof,
    roof: &Roof,
) -> Vec<ProjectId> {
    let there = |l: &Level, id: ProjectId| l.rooms.iter().any(|r| r.id == id);
    let mut kept: Vec<ProjectId> = roof.rooms.clone();
    if old.rooms == roof.rooms {
        if let Some(was) = annex(p0, before, &old.rooms) {
            let inside = |r: &&Room| {
                let q = r.polygon.first().and_then(|ring| interior(ring));
                let on = |q: Point| {
                    was.building
                        .rings
                        .iter()
                        .any(|o| crate::elevation::contains(o, q))
                };
                !there(before, r.id) && q.is_some_and(on)
            };
            kept.extend(after.rooms.iter().filter(inside).map(|r| r.id));
        }
    }
    let left: Vec<ProjectId> = kept
        .iter()
        .copied()
        .filter(|id| there(after, *id))
        .collect();
    match left.is_empty() {
        true => roof.rooms.clone(),
        false => left,
    }
}

/// Bâtiment que couvre la toiture : celui qui a le plus de murs qu'elle retient, avec ceux qu'elle y
/// ajoute ; tous les murs extérieurs si elle n'en retient aucun ; vide s'ils sont tous supprimés.
pub fn covered(p: &Project, level: &Level, roof: &Roof) -> Building {
    if !roof.rooms.is_empty() {
        let annex = annex(p, level, &roof.rooms);
        return annex.map_or_else(|| Building::join(std::iter::empty()), |a| a.building);
    }
    if roof.walls.is_empty() {
        return everything(p, level);
    }
    if lost(level, roof) {
        return Building::join(std::iter::empty());
    }
    let count = |b: &Building| b.walls.iter().filter(|w| roof.walls.contains(w)).count();
    let all = buildings(p, level);
    let kept = all.iter().any(|b| count(b) > 0);
    let mut pool: Vec<Building> = (all.iter())
        .filter(|b| !kept || count(b) > 0)
        .cloned()
        .collect();
    // Un mur de la maison poussé contre le garage n'emporte pas le toit.
    let closed = pool.iter().filter(|b| b.closed);
    let closed = closed.max_by(|a, b| {
        let by = |b: &Building| (count(b), b.area().round());
        by(a)
            .partial_cmp(&by(b))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let open = pool.iter().filter(|b| !b.closed).map(count).sum::<usize>();
    match closed {
        Some(b) if count(b) >= open => return extended(b, p, level, &roof.walls),
        Some(_) => pool.retain(|b| !b.closed),
        None => {}
    }
    // Maison ouverte : la toiture reste sur le contour que ses murs fermaient.
    if let ([only], true) = (pool.as_slice(), kept) {
        let walls = exterior_walls(level);
        let own: Vec<Wall> = (walls.into_iter())
            .filter(|w| only.walls.contains(&w.id))
            .collect();
        let shut = group(&own, &p.wall_types, f64::INFINITY);
        if let [shut] = shut.as_slice() {
            if shut.closed && only.open() {
                return Building {
                    closed: false,
                    ..shut.clone()
                };
            }
        }
    }
    Building::join(pool.into_iter())
}

/// Murs à retenir pour une nouvelle toiture : ceux du plus grand bâtiment fermé encore découvert, à
/// défaut du plus grand ; tous les murs extérieurs s'il n'y a pas de bâtiment fermé.
pub fn to_cover(p: &Project, level: &Level) -> Vec<ProjectId> {
    let roofs = level.roofs.iter();
    let taken: Vec<ProjectId> = roofs.flat_map(|r| covered(p, level, r).walls).collect();
    let all = buildings(p, level);
    let (closed, open): (Vec<&Building>, Vec<&Building>) = all.iter().partition(|b| b.closed);
    let first = closed.iter().find(|b| !b.has(&taken));
    match first.or(closed.first()) {
        Some(b) => b.walls.clone(),
        None => open.iter().flat_map(|b| b.walls.clone()).collect(),
    }
}

/// Murs du bâtiment à couvrir que désigne `ids`, avec les murs accolés qui y sont nommés ; `None` pour
/// un muret, ou pour des murs de deux bâtiments. Sans bâtiment fermé, deux murs séparés suffisent (deux
/// pignons, un auvent).
pub fn designated(p: &Project, level: &Level, ids: &[ProjectId]) -> Option<Vec<ProjectId>> {
    let all = buildings(p, level);
    let named: Vec<&Building> = all.iter().filter(|b| b.has(ids)).collect();
    if all.iter().any(|b| b.closed) {
        let [b] = named.as_slice() else {
            return None;
        };
        let b = extended(b, p, level, ids);
        let known = ids.iter().all(|id| b.walls.contains(id));
        return (known && (b.closed || b.open())).then_some(b.walls);
    }
    let known = ids.iter().all(|id| named.iter().any(|b| b.has(&[*id])));
    let walls: Vec<ProjectId> = named.iter().flat_map(|b| b.walls.clone()).collect();
    (known && walls.len() >= 2).then(|| ids.to_vec())
}

/// Autre emprise à proposer pour une toiture posée : `follow`, le bâtiment à suivre, pour une toiture
/// d'avant qui couvre tous les murs du niveau ; `attached`, son bâtiment avec les murs accolés, comme un
/// porche.
pub fn choices(p: &Project, level: &Level, roof: &Roof) -> Vec<(&'static str, Vec<ProjectId>)> {
    if !roof.rooms.is_empty() {
        return Vec::new();
    }
    let all = buildings(p, level);
    let own = covered(p, level, roof);
    if roof.walls.is_empty() {
        let others: Vec<ProjectId> = (level.roofs.iter())
            .filter(|r| r.id != roof.id && !r.walls.is_empty())
            .flat_map(|r| covered(p, level, r).walls)
            .collect();
        // Le plus grand qui reste, ou rien : le toit de la maison ouverte n'est pas pour l'abri.
        let left = || all.iter().filter(|b| !b.has(&others));
        let largest = left().map(Building::size).fold(0.0, f64::max);
        let free = left().find(|b| b.closed && b.size() >= largest);
        let differs = |b: &&Building| (own.area() - b.area()).abs() > 1e4;
        return free
            .filter(differs)
            .map(|b| ("follow", b.walls.clone()))
            .into_iter()
            .collect();
    }
    // Un mur qui mène à un autre bâtiment n'est pas un porche.
    let shared = |id: &ProjectId| all.iter().filter(|b| b.attached.contains(id)).count() > 1;
    if own.closed && !own.attached.is_empty() && !own.attached.iter().any(shared) {
        let porch = porches(&own, level, &p.wall_types);
        if !porch.is_empty() {
            let walls = own.walls.iter().copied().chain(porch).collect();
            return vec![("attached", walls)];
        }
    }
    Vec::new()
}

/// Murs accolés d'un porche ou d'un auvent : hauts, ils entourent avec le bâtiment une surface qui ne
/// dépasse pas la sienne. Un mur de jardin seul ou un grand clos n'en est pas un.
fn porches(b: &Building, level: &Level, types: &[WallType]) -> Vec<ProjectId> {
    let high = |w: &&Wall| b.attached.contains(&w.id) && w.height >= LOW_WALL;
    let high: Vec<&Wall> = level.walls.iter().filter(high).collect();
    let linked = chained(&b.parts, &high, types);
    let mut left: Vec<&Wall> = high;
    left.retain(|w| linked.contains(&w.id));
    let most = b.area().max(SMALL_HOUSE);
    let fits = |walls: &[Wall]| {
        let area = enclosed(b, walls, types);
        area > 0.0 && area <= most
    };
    let (mut out, mut alone): (Vec<ProjectId>, Vec<Wall>) = Default::default();
    while let Some(w) = left.pop() {
        // Murs qui se tiennent : le L d'un auvent.
        let more = chained(std::slice::from_ref(w), &left, types);
        let mut set = vec![w.clone()];
        set.extend((left.iter().filter(|x| more.contains(&x.id))).map(|x| (*x).clone()));
        left.retain(|x| !more.contains(&x.id));
        if fits(&set) {
            out.extend(set.iter().map(|w| w.id));
        } else if enclosed(b, &set, types) <= 0.0 {
            alone.extend(set);
        }
    }
    // Deux murs séparés : ceux d'un porche.
    if fits(&alone) {
        out.extend(alone.iter().map(|w| w.id));
    }
    out
}

/// Vrai si le bâtiment fermé `b` n'est qu'une petite partie de ce qu'entourent les murs hauts qui s'y
/// accrochent : un bureau dans un hangar, une chambre dans une maison à qui il manque un mur.
pub fn small_part(p: &Project, level: &Level, b: &Building) -> bool {
    if !b.closed || b.area() >= SMALL_HOUSE {
        return false;
    }
    let all = buildings(p, level);
    let other = |w: &Wall| (all.iter()).any(|o| o.closed && o.walls != b.walls && o.has(&[w.id]));
    let least = b.parts.iter().map(|w| w.height);
    let least = LOW_WALL.max(FULL_HEIGHT * least.fold(f64::INFINITY, f64::min));
    let walls = exterior_walls(level);
    // Les murs du bâtiment, entiers : le long pan du hangar.
    let (mut around, loose): (Vec<Wall>, Vec<Wall>) =
        walls.into_iter().partition(|w| b.walls.contains(&w.id));
    let high = loose.iter().filter(|w| w.height >= least && !other(w));
    let high: Vec<&Wall> = high.collect();
    let linked = chained(&around, &high, &p.wall_types);
    let beside = high.into_iter().filter(|w| linked.contains(&w.id));
    let beside: Vec<Wall> = beside.cloned().collect();
    let parts: Vec<&Wall> = b.parts.iter().collect();
    if beside.iter().all(|w| in_line(w, &parts)) {
        return false;
    }
    around.extend(beside);
    let own = b.area();
    own < CLOSET_SHARE * (own + enclosed(b, &around, &p.wall_types))
}

/// Point à l'intérieur d'un contour : milieu de sa plus large corde à mi-hauteur.
fn interior(ring: &[Point]) -> Option<Point> {
    let [_, y0, _, y1] = crate::bbox(ring)?;
    // Décalé des sommets, souvent à mi-hauteur juste.
    let y = y0 + (y1 - y0) * 0.4873;
    let mut xs: Vec<f64> = Vec::new();
    for k in 0..ring.len() {
        let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
        if (a[1] > y) != (b[1] > y) {
            xs.push(a[0] + (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]));
        }
    }
    xs.sort_by(f64::total_cmp);
    let widest = (xs.chunks_exact(2)).max_by(|a, b| (a[1] - a[0]).total_cmp(&(b[1] - b[0])))?;
    Some([((widest[0] + widest[1]) / 2.0).round(), y.round()])
}

/// Murs que retient une toiture, l'endroit de son bâtiment quand il n'est plus fermé, et les pièces d'un
/// toit d'annexe.
pub type Kept = (Vec<ProjectId>, Option<Point>, Vec<ProjectId>);

/// Ce que doit retenir la toiture `roof` (`old` dans le niveau d'avant) après un changement de murs.
///
/// Ses murs tous supprimés, elle n'est plus sur aucun bâtiment : elle attend qu'une maison refermée
/// passe au même endroit (murs retracés), sans jamais aller sur une autre. Une toiture d'avant, qui n'a
/// pas de bâtiment à elle, continue de couvrir tous les murs.
pub fn keep(
    (p0, before): (&Project, &Level),
    (p1, after): (&Project, &Level),
    old: &Roof,
    roof: &Roof,
) -> Kept {
    if !roof.rooms.is_empty() {
        return (Vec::new(), None, keep_rooms((p0, before), after, old, roof));
    }
    if roof.walls.is_empty() {
        return (Vec::new(), None, Vec::new());
    }
    let was = covered(p0, before, old);
    let place = if was.closed {
        was.rings.first().and_then(|r| interior(r))
    } else {
        roof.place
    };
    let next = roof;
    if lost(after, next) {
        let others = after.roofs.iter().filter(|r| r.id != roof.id);
        let taken: Vec<ProjectId> = others.flat_map(|r| covered(p1, after, r).walls).collect();
        // Un garage amené là n'est pas la maison retracée.
        let old = buildings(p0, before);
        let moved = |b: &Building| old.iter().any(|x| x.closed && x.has(&b.walls));
        let here = |b: &Building| {
            let on = |q: Point| b.rings.iter().any(|r| crate::elevation::contains(r, q));
            b.closed && place.is_some_and(on) && !b.has(&taken) && !moved(b)
        };
        return match buildings(p1, after).iter().find(|b| here(b)) {
            Some(b) => (b.walls.clone(), None, Vec::new()),
            None => (next.walls.clone(), place, Vec::new()),
        };
    }
    let closed = covered(p1, after, next).closed;
    (
        next.walls.clone(),
        if closed { None } else { place },
        Vec::new(),
    )
}

/// Vrai si un bâtiment fermé du niveau n'est sous aucune des toitures `roofs`, d'emprises `outlines`, ou
/// si une maison ouverte plus grande que ce qu'elles couvrent est dans ce cas. Un muret ou un mur isolé
/// n'attend pas de toit.
pub fn uncovered(p: &Project, level: &Level, roofs: &[&Roof], outlines: &[Vec<Point>]) -> bool {
    // Un toit d'annexe ne couvre que ses pièces : le reste attend un toit, sauf sous un étage.
    let (annexes, whole): (Vec<&Roof>, Vec<&Roof>) =
        roofs.iter().copied().partition(|r| !r.rooms.is_empty());
    let above: Vec<Vec<Point>> = match annexes.is_empty() {
        true => Vec::new(),
        false => (p.levels.iter())
            .filter(|l| l.elevation > level.elevation)
            .flat_map(|l| outer_rings(crate::slabs::footprint(&exterior_walls(l), &p.wall_types)))
            .collect(),
    };
    let kept: Vec<ProjectId> = (whole.iter())
        .flat_map(|r| covered(p, level, r).walls)
        .collect();
    let under = |id: &ProjectId| {
        let w = level.walls.iter().find(|w| w.id == *id);
        w.is_some_and(|w| {
            let q = middle(w, &p.wall_types);
            outlines
                .iter()
                .chain(&above)
                .any(|o| crate::elevation::contains(o, q))
        })
    };
    let largest = roofs.iter().map(|r| covered(p, level, r).size());
    let largest = largest.fold(0.0, f64::max);
    let high = |b: &Building| b.parts.iter().all(|w| w.height >= LOW_WALL);
    let waits = |b: &Building| b.closed || (b.open() && high(b) && b.size() > largest);
    let all = buildings(p, level);
    let mut waiting = all.iter().filter(|b| waits(b));
    waiting.any(|b| !b.has(&kept) && !b.walls.iter().all(under))
}
