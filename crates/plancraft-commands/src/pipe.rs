//! Réseaux de plomberie (S09.2) : `plumb.pipe.create`, `plumb.pipe.update`, `plumb.pipe.delete`,
//! `plumb.pipe.restore`, `plumb.pipe.list`, `plumb.check`.
//!
//! Un tronçon est une polyligne en 3D d'un réseau (eau froide, eau chaude, évacuation) posée sur
//! un niveau. Seuls ses points, son diamètre et son matériau sont enregistrés. Les raccordements
//! aux appareils sanitaires (S09.1) et aux autres tronçons, le sens d'écoulement, les pentes, les
//! diamètres exigés et les traversées de murs et de planchers sont recalculés à chaque lecture :
//! ils suivent les appareils, les murs et les niveaux.
//!
//! Le sens d'écoulement d'une évacuation se déduit du graphe, jamais de l'ordre de saisie : un
//! tronçon raccordé à un appareil s'en éloigne ; un tronçon qui part du bout aval d'un tronçon
//! orienté le prolonge ; un tronçon qui aboutit ailleurs sur un tronçon orienté s'y déverse. Un
//! tronçon sans appareil en amont s'écoule de son extrémité la plus haute vers la plus basse.
//!
//! Diamètres minimaux par type d'appareil et plage de pente viennent du référentiel de règles
//! (`<pays>.plumbing.waste_diameter`, `<pays>.plumbing.waste_slope`, INV-7).

use std::collections::BTreeSet;

use plancraft_model::{Level, Pipe, PipeNetwork, Project, ProjectId, SlabBasis};
use plancraft_rules::{Referential, Resolved, RuleWarning};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::file::Nothing;
use crate::plumbing::{connections, fixture_of, ConnectionKind, FixtureKind};
use crate::project::Workspace;
use crate::wall::{invalid, level_not_found};
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

/// Distance en plan sous laquelle une extrémité de tronçon se raccorde à un point de
/// raccordement d'appareil, ou en 3D à un autre tronçon du même réseau (REQ-02), en mm.
pub const CONNECT_TOLERANCE: f64 = 50.0;
/// Distance en 3D sous laquelle deux tronçons se touchent, une fois raccordés, en mm.
pub const JOIN_TOLERANCE: f64 = 1.0;
/// Dénivelé sous lequel un segment est tenu pour horizontal, en mm.
const LEVEL_TOLERANCE: f64 = 0.5;

fn pipe_not_found(id: ProjectId) -> CommandError {
    CommandError::new("pipe_not_found")
        .param("pipe_id", id.to_string())
        .at("/pipe_id")
}

fn connection_kind(n: PipeNetwork) -> ConnectionKind {
    match n {
        PipeNetwork::Cold => ConnectionKind::Cold,
        PipeNetwork::Hot => ConnectionKind::Hot,
        PipeNetwork::Waste => ConnectionKind::Waste,
    }
}

fn round(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn dist2d(a: [f64; 2], b: [f64; 2]) -> f64 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn norm(a: [f64; 3]) -> f64 {
    dot(a, a).sqrt()
}

/// Point le plus proche de `q` sur le segment `[a, b]`, et son paramètre.
fn closest_on_segment(q: [f64; 3], a: [f64; 3], b: [f64; 3]) -> ([f64; 3], f64) {
    let ab = sub(b, a);
    let l2 = dot(ab, ab);
    let t = if l2 <= 0.0 {
        0.0
    } else {
        (dot(sub(q, a), ab) / l2).clamp(0.0, 1.0)
    };
    ([a[0] + ab[0] * t, a[1] + ab[1] * t, a[2] + ab[2] * t], t)
}

// --- Graphe du réseau ------------------------------------------------------------------------

/// Extrémité d'un tronçon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    Start,
    End,
}

/// Où une extrémité touche un autre tronçon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Touch {
    Start,
    End,
    Interior,
}

fn end_point(p: &Pipe, e: End) -> [f64; 3] {
    match e {
        End::Start => p.points[0],
        End::End => p.points[p.points.len() - 1],
    }
}

/// Où le point `q` touche le tronçon `p` (à `tol` près en 3D), s'il le touche.
fn touches(p: &Pipe, q: [f64; 3], tol: f64) -> Option<Touch> {
    if norm(sub(q, p.points[0])) <= tol {
        return Some(Touch::Start);
    }
    if norm(sub(q, p.points[p.points.len() - 1])) <= tol {
        return Some(Touch::End);
    }
    p.points
        .windows(2)
        .any(|s| norm(sub(q, closest_on_segment(q, s[0], s[1]).0)) <= tol)
        .then_some(Touch::Interior)
}

/// Le tronçon `p` part-il de son bout `e` par une descente plus raide que 45° ?
fn falls_from(p: &Pipe, e: End) -> bool {
    let n = p.points.len();
    let (a, b) = match e {
        End::Start => (p.points[0], p.points[1]),
        End::End => (p.points[n - 1], p.points[n - 2]),
    };
    a[2] - b[2] > LEVEL_TOLERANCE && slope(a, b).is_none()
}

/// Bout haut d'une chute : le tronçon en part à plus de 45° et finit plus bas.
fn chute_top(p: &Pipe) -> Option<End> {
    [End::Start, End::End].into_iter().find(|&e| {
        falls_from(p, e) && end_point(p, e)[2] - end_point(p, other(e))[2] > LEVEL_TOLERANCE
    })
}

fn other(e: End) -> End {
    match e {
        End::Start => End::End,
        End::End => End::Start,
    }
}

/// Longueur parcourue par l'eau dans le tronçon `p` jusqu'à l'endroit le plus proche de `q`.
fn distance_along(p: &Pipe, forward: bool, q: [f64; 3]) -> f64 {
    let (mut run, mut best) = (0.0, (f64::INFINITY, 0.0));
    for s in p.points.windows(2) {
        let c = closest_on_segment(q, s[0], s[1]).0;
        let gap = norm(sub(q, c));
        if gap < best.0 {
            best = (gap, run + norm(sub(c, s[0])));
        }
        run += norm(sub(s[1], s[0]));
    }
    if forward {
        best.1
    } else {
        run - best.1
    }
}

/// Appareils dont un raccordement du réseau du tronçon est au point `q` (en plan, REQ-02).
fn fixtures_at(level: &Level, network: PipeNetwork, q: [f64; 3]) -> Vec<(ProjectId, FixtureKind)> {
    let kind = connection_kind(network);
    level
        .objects
        .iter()
        .filter_map(|o| {
            let f = fixture_of(o)?;
            connections(o)
                .iter()
                .any(|c| c.kind == kind && dist2d(c.point, [q[0], q[1]]) <= CONNECT_TOLERANCE)
                .then_some((o.id, f.kind))
        })
        .collect()
}

/// Réseau d'un niveau analysé : sens d'écoulement et appareils en amont de chaque tronçon.
struct Graph {
    /// Pour chaque tronçon : `true` si l'eau va du premier point vers le dernier.
    forward: Vec<bool>,
    /// Appareils raccordés directement à chaque tronçon.
    direct: Vec<BTreeSet<(ProjectId, FixtureKind)>>,
    /// Appareils en amont de chaque tronçon (évacuation), directs compris.
    upstream: Vec<BTreeSet<(ProjectId, FixtureKind)>>,
}

impl Graph {
    fn of(level: &Level) -> Self {
        let pipes = &level.pipes;
        let n = pipes.len();
        let at = |i: usize, e: End| fixtures_at(level, pipes[i].network, end_point(&pipes[i], e));
        let ends: Vec<[Vec<(ProjectId, FixtureKind)>; 2]> = (0..n)
            .map(|i| [at(i, End::Start), at(i, End::End)])
            .collect();
        // Contacts : (tronçon, extrémité) → (autre tronçon, où).
        let mut contacts: Vec<(usize, End, usize, Touch)> = Vec::new();
        for i in 0..n {
            for e in [End::Start, End::End] {
                let q = end_point(&pipes[i], e);
                for j in (0..n).filter(|&j| j != i && pipes[j].network == pipes[i].network) {
                    if let Some(t) = touches(&pipes[j], q, JOIN_TOLERANCE) {
                        contacts.push((i, e, j, t));
                    }
                }
            }
        }
        // Sens d'écoulement (évacuation) : depuis les appareils, de proche en proche.
        // Une chute sans appareil descend, quel que soit le tronçon qu'elle touche, sauf si l'eau
        // d'un appareil ne peut sortir que par elle : c'est alors une montée.
        let paths = Paths::of(pipes, &ends, &contacts);
        let mut dir: Vec<Option<bool>> = (0..n)
            .map(|i| match (ends[i][0].is_empty(), ends[i][1].is_empty()) {
                (false, true) => Some(true),
                (true, false) => Some(false),
                _ if pipes[i].network != PipeNetwork::Waste => None,
                _ => chute_top(&pipes[i]).map(|top| (top == End::Start) != paths.climbs(i, top)),
            })
            .collect();
        // Une branche en pente vers le haut d'une chute s'y déverse, même si un autre tronçon
        // arrive au même point.
        for &(i, e, j, t) in &contacts {
            let head = match chute_top(&pipes[j]) {
                Some(End::Start) if dir[j] == Some(true) => Touch::Start,
                Some(End::End) if dir[j] == Some(false) => Touch::End,
                _ => continue,
            };
            let drop = end_point(&pipes[i], other(e))[2] - end_point(&pipes[i], e)[2];
            if dir[i].is_none() && t == head && drop > LEVEL_TOLERANCE {
                dir[i] = Some(e == End::End);
            }
        }
        loop {
            let mut changed = false;
            for &(i, e, j, t) in &contacts {
                if dir[i].is_some() {
                    continue;
                }
                let Some(fj) = dir[j] else { continue };
                let downstream_j = if fj { Touch::End } else { Touch::Start };
                // Depuis le bout aval de j : i le prolonge et part de `e` ; ailleurs : i s'y
                // déverse et finit en `e`.
                dir[i] = Some((t == downstream_j) == (e == End::Start));
                changed = true;
            }
            if !changed {
                break;
            }
        }
        let forward: Vec<bool> = (0..n)
            .map(|i| {
                dir[i].unwrap_or_else(|| {
                    let p = &pipes[i];
                    p.points[0][2] >= p.points[p.points.len() - 1][2]
                })
            })
            .collect();
        let downstream = |i: usize| if forward[i] { End::End } else { End::Start };
        let direct: Vec<BTreeSet<_>> = ends
            .iter()
            .map(|e| e.iter().flatten().copied().collect())
            .collect();
        // Appareils en amont : ceux du bout amont, puis ceux des tronçons qui se déversent dans
        // le tronçon (leur bout aval le touche). Une chute partie du milieu d'un tronçon reçoit
        // ce qui arrive avant elle.
        let mut upstream: Vec<BTreeSet<_>> = (0..n)
            .map(|i| {
                let k = usize::from(!forward[i]);
                ends[i][k].iter().copied().collect()
            })
            .collect();
        loop {
            let mut changed = false;
            for &(i, e, j, t) in &contacts {
                let outlet_j = if forward[j] { Touch::End } else { Touch::Start };
                let (from, to) = if e == downstream(i) && t == outlet_j {
                    // Les deux se vident au même endroit : le suivant les reçoit, pas eux.
                    continue;
                } else if e == downstream(i) {
                    (upstream[i].clone(), j)
                } else if t == Touch::Interior {
                    let reach = |a: usize, x: End| {
                        distance_along(&pipes[j], forward[j], end_point(&pipes[a], x))
                    };
                    let limit = reach(i, e) + JOIN_TOLERANCE;
                    let mut received: BTreeSet<_> =
                        ends[j][usize::from(!forward[j])].iter().copied().collect();
                    for &(k, x, into, _) in &contacts {
                        if into == j && k != i && x == downstream(k) && reach(k, x) <= limit {
                            received.extend(upstream[k].iter().copied());
                        }
                    }
                    (received, i)
                } else {
                    continue;
                };
                let before = upstream[to].len();
                upstream[to].extend(from);
                changed |= upstream[to].len() > before;
            }
            if !changed {
                break;
            }
        }
        Self {
            forward,
            direct,
            upstream,
        }
    }
}

/// Passage de l'eau d'un nœud au suivant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    /// L'eau y descend ou y reste de niveau.
    Flows,
    /// Elle y remonte une pente douce.
    Rises,
    /// Elle y remonte à plus de 45°.
    Climbs,
}

/// Chemins possibles de l'eau dans les évacuations d'un niveau : un nœud par sommet de tronçon et
/// par raccord, relié au suivant.
#[derive(Default)]
struct Paths {
    /// Tronçon et altitude de chaque nœud.
    nodes: Vec<(usize, f64)>,
    /// Nœuds du premier et du dernier point de chaque tronçon.
    ends: Vec<[usize; 2]>,
    /// Voisins de chaque nœud, avec le passage pour y aller et celui pour en revenir.
    links: Vec<Vec<(usize, Way, Way)>>,
    /// Bouts libres par où l'eau peut sortir : ni appareil, ni raccord, ni haut d'une chute (une
    /// ventilation).
    exits: Vec<usize>,
    /// Bouts qui reçoivent un appareil.
    sources: Vec<usize>,
    /// L'eau de ce nœud atteint-elle une sortie sans remonter ?
    drains: Vec<bool>,
}

impl Paths {
    fn of(
        pipes: &[Pipe],
        fixtures: &[[Vec<(ProjectId, FixtureKind)>; 2]],
        contacts: &[(usize, End, usize, Touch)],
    ) -> Self {
        let mut w = Self::default();
        let mut joints: Vec<Option<usize>> = vec![None; contacts.len()];
        for (k, p) in pipes.iter().enumerate() {
            // Raccords posés au milieu du tronçon, rangés par segment.
            let mut inner: Vec<Vec<(f64, f64, usize)>> = vec![Vec::new(); p.points.len() - 1];
            for (c, &(i, e, j, t)) in contacts.iter().enumerate() {
                if j != k || t != Touch::Interior {
                    continue;
                }
                let q = end_point(&pipes[i], e);
                let (s, _, z, at) = (p.points.windows(2).enumerate())
                    .map(|(s, w)| {
                        let (x, at) = closest_on_segment(q, w[0], w[1]);
                        (s, norm(sub(q, x)), x[2], at)
                    })
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .expect("un tronçon a au moins un segment");
                inner[s].push((at, z, c));
            }
            let first = w.node(k, p.points[0][2]);
            let mut last = first;
            for (s, points) in inner.iter_mut().zip(p.points.windows(2)) {
                let climb = points[1][2] - points[0][2];
                let steep = slope(points[0], points[1]).is_none();
                s.sort_by(|a, b| a.0.total_cmp(&b.0));
                for &(_, z, c) in s.iter() {
                    let n = w.node(k, z);
                    joints[c] = Some(n);
                    w.link(last, n, climb, steep);
                    last = n;
                }
                let n = w.node(k, points[1][2]);
                w.link(last, n, climb, steep);
                last = n;
            }
            w.ends.push([first, last]);
        }
        for (joint, &(i, e, j, t)) in joints.iter().zip(contacts) {
            let to = match t {
                Touch::Start => w.end(j, End::Start),
                Touch::End => w.end(j, End::End),
                Touch::Interior => joint.expect("raccord rangé au-dessus"),
            };
            w.link(w.end(i, e), to, 0.0, false);
        }
        for (k, p) in pipes.iter().enumerate() {
            for (side, e) in [End::Start, End::End].into_iter().enumerate() {
                if !fixtures[k][side].is_empty() {
                    w.sources.push(w.end(k, e));
                } else if !contacts.iter().any(|c| c.0 == k && c.1 == e) && !falls_from(p, e) {
                    w.exits.push(w.end(k, e));
                }
            }
        }
        // En partant des sorties, on remonte le courant.
        w.drains = w.reach(w.exits.clone(), |_, _, back| back == Way::Flows);
        w
    }

    fn node(&mut self, pipe: usize, z: f64) -> usize {
        self.nodes.push((pipe, z));
        self.links.push(Vec::new());
        self.nodes.len() - 1
    }

    fn end(&self, pipe: usize, e: End) -> usize {
        self.ends[pipe][usize::from(e == End::End)]
    }

    /// Relie deux nœuds ; `climb` : dénivelé du segment, de `a` vers `b` ; `steep` : à plus de 45°.
    fn link(&mut self, a: usize, b: usize, climb: f64, steep: bool) {
        let way = |climb: f64| match climb > LEVEL_TOLERANCE {
            false => Way::Flows,
            true if steep => Way::Climbs,
            true => Way::Rises,
        };
        self.links[a].push((b, way(climb), way(-climb)));
        self.links[b].push((a, way(-climb), way(climb)));
    }

    /// Nœuds atteints depuis `from`, par les passages que `open` accepte : nœud d'arrivée, passage
    /// pour y aller, passage pour en revenir.
    fn reach(&self, from: Vec<usize>, open: impl Fn(usize, Way, Way) -> bool) -> Vec<bool> {
        let mut seen = vec![false; self.nodes.len()];
        for &n in &from {
            seen[n] = true;
        }
        let mut todo = from;
        while let Some(a) = todo.pop() {
            for &(b, there, back) in &self.links[a] {
                if !seen[b] && open(b, there, back) {
                    seen[b] = true;
                    todo.push(b);
                }
            }
        }
        seen
    }

    /// L'eau doit-elle remonter le tronçon raide `i`, de son pied vers `top` ? Oui quand l'eau d'un
    /// appareil relié à son pied n'atteint aucune sortie sans remonter, et que le haut en a une. Une
    /// autre montée n'est pas une sortie. Tant qu'aucune sortie n'est dessinée, le tronçon descend.
    fn climbs(&self, i: usize, top: End) -> bool {
        let (top, foot) = (self.end(i, top), self.end(i, other(top)));
        if self.drains[foot] {
            return false;
        }
        let around = |n: usize| -> Vec<usize> {
            (self.links[n].iter().map(|l| l.0))
                .filter(|&b| self.nodes[b].0 != i)
                .collect()
        };
        let below = self.reach(around(foot), |b, _, _| self.nodes[b].0 != i);
        if !self.sources.iter().any(|&s| below[s] && !self.drains[s]) {
            return false;
        }
        if self.drains[top] {
            return true;
        }
        // Sortie plus haute que le tronçon, au bout d'autres montées, raides ou douces.
        let middle = (self.nodes[top].1 + self.nodes[foot].1) / 2.0;
        let above = self.reach(around(top), |b, _, _| {
            self.nodes[b].0 != i && self.nodes[b].1 > middle
        });
        let exits = || self.exits.iter().filter(|&&x| above[x]);
        // Un bout libre atteint en montant une pente douce, palier plat compris, est une branche qui
        // attend son appareil, sauf si un appareil du haut ne descend pas jusqu'ici : le collecteur
        // est alors en contre-pente.
        let outlet = |x: usize| {
            let flat = self.reach(vec![x], |b, there, back| {
                above[b] && there == Way::Flows && back == Way::Flows
            });
            let arrives =
                |&(b, _, there): &(usize, Way, Way)| above[b] && !flat[b] && there != Way::Rises;
            (0..flat.len()).any(|n| flat[n] && self.links[n].iter().any(arrives))
        };
        if exits().any(|&x| outlet(x)) {
            return true;
        }
        let falling = self.reach(vec![top], |b, _, back| {
            self.nodes[b].0 != i && back == Way::Flows
        });
        exits().next().is_some() && self.sources.iter().any(|&s| above[s] && !falling[s])
    }
}

// --- Règles ----------------------------------------------------------------------------------

fn rule<'a>(p: &Project, name: &str) -> Option<Resolved<'a>> {
    Referential::builtin()
        .find(&p.locale.jurisdiction, "plumbing", name, p.reference_date())
        .ok()
}

fn push_warning(w: &mut Vec<RuleWarning>, r: &Resolved<'_>) {
    if let Some(x) = r.warning() {
        if !w.contains(&x) {
            w.push(x);
        }
    }
}

/// Avertissement `diameter_to_verify` quand la règle de diamètre ne donne pas de minimum
/// universel par appareil (paramètre `sizing` à `to_verify`) : le dimensionnement dépend de
/// données que le projet ne porte pas encore (raccordement, longueur, matériau, groupement).
fn push_sizing_warning(w: &mut Vec<RuleWarning>, r: &Resolved<'_>) {
    let to_verify = r
        .version
        .parameters
        .get("sizing")
        .and_then(|x| x.value.as_str())
        == Some("to_verify");
    let x = RuleWarning {
        code: "diameter_to_verify".into(),
        rule_id: r.rule.id.clone(),
    };
    if to_verify && !w.contains(&x) {
        w.push(x);
    }
}

/// Diamètre minimal exigé par les appareils `fixtures` (le plus exigeant, REQ-05, REQ-07).
fn required_diameter(
    r: &Resolved<'_>,
    fixtures: &BTreeSet<(ProjectId, FixtureKind)>,
) -> Option<f64> {
    fixtures
        .iter()
        .filter_map(|(_, k)| r.number(&k.name()))
        .reduce(f64::max)
}

// --- Pentes ----------------------------------------------------------------------------------

/// Pente d'un segment dans le sens d'écoulement, en % (REQ-04) ; `None` pour un segment
/// vertical ou plus raide que 45° (descente, chute). Positive : le segment descend.
fn slope(a: [f64; 3], b: [f64; 3]) -> Option<f64> {
    let h = dist2d([a[0], a[1]], [b[0], b[1]]);
    let drop = a[2] - b[2];
    (h >= 1.0 && drop.abs() <= h).then(|| round(drop / h * 100.0))
}

/// Pentes des segments d'un tronçon d'évacuation, dans l'ordre des points, mesurées dans le sens
/// d'écoulement.
fn slopes(p: &Pipe, forward: bool) -> Vec<Option<f64>> {
    p.points
        .windows(2)
        .map(|s| {
            if forward {
                slope(s[0], s[1])
            } else {
                slope(s[1], s[0])
            }
        })
        .collect()
}

/// Le segment remonte-t-il dans le sens d'écoulement (REQ-08) ?
fn rises(a: [f64; 3], b: [f64; 3], forward: bool) -> bool {
    let (from, to) = if forward { (a, b) } else { (b, a) };
    to[2] - from[2] > LEVEL_TOLERANCE
}

// --- Traversées ------------------------------------------------------------------------------

/// Élément traversé par un tronçon (REQ-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CrossingKind {
    Wall,
    Floor,
}

/// Traversée d'un mur ou d'un plancher par un tronçon (REQ-10).
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Crossing {
    /// Rang du segment (entre les points `segment` et `segment + 1`).
    pub segment: usize,
    pub kind: CrossingKind,
    /// Mur ou plancher traversé ; absent pour un plancher que le modèle ne décrit pas.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub element_id: Option<ProjectId>,
    /// Point de la traversée `[x, y, z]`, en mm du niveau.
    pub point: [f64; 3],
}

/// Intervalle de paramètres du segment `[a, b]` à l'intérieur du polygone convexe `poly`.
fn clip_convex(a: [f64; 2], b: [f64; 2], poly: &[[f64; 2]]) -> Option<(f64, f64)> {
    let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
    let d = [b[0] - a[0], b[1] - a[1]];
    // Orientation du polygone : intérieur à gauche des arêtes s'il tourne dans le sens direct.
    let area: f64 = (0..poly.len())
        .map(|i| {
            let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
            p[0] * q[1] - q[0] * p[1]
        })
        .sum();
    let sign = if area >= 0.0 { 1.0 } else { -1.0 };
    for i in 0..poly.len() {
        let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
        let e = [q[0] - p[0], q[1] - p[1]];
        // Distance signée (intérieur positif) : n · (x − p), n normale intérieure.
        let n = [-e[1] * sign, e[0] * sign];
        let num = n[0] * (a[0] - p[0]) + n[1] * (a[1] - p[1]);
        let den = n[0] * d[0] + n[1] * d[1];
        if den.abs() < 1e-12 {
            if num < 0.0 {
                return None;
            }
            continue;
        }
        let t = -num / den;
        if den > 0.0 {
            t0 = t0.max(t);
        } else {
            t1 = t1.min(t);
        }
        if t0 > t1 {
            return None;
        }
    }
    (t1 - t0 > 1e-9).then_some((t0, t1))
}

fn lerp(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [
        round(a[0] + (b[0] - a[0]) * t),
        round(a[1] + (b[1] - a[1]) * t),
        round(a[2] + (b[2] - a[2]) * t),
    ]
}

fn level_slab(level: &Level) -> Option<ProjectId> {
    level
        .slabs
        .iter()
        .find(|s| s.basis == SlabBasis::Level)
        .map(|s| s.id)
}

/// Traversées des murs et des planchers d'un tronçon du niveau `li` (REQ-10). Un mur est
/// traversé quand un segment entre dans son emprise entre le sol et le haut du mur ; un plancher
/// quand un segment passe le milieu de son épaisseur (celui du niveau, ou celui du niveau
/// au-dessus).
pub fn crossings(p: &Project, li: usize, pipe: &Pipe) -> Vec<Crossing> {
    let level = &p.levels[li];
    let mut out = Vec::new();
    let upper = p
        .levels
        .iter()
        .find(|u| u.id != level.id && (u.elevation - level.top()).abs() < 1e-6);
    let mut floors = vec![(-level.floor_thickness / 2.0, level_slab(level))];
    if let Some(u) = upper {
        floors.push((level.storey_height - u.floor_thickness / 2.0, level_slab(u)));
    }
    for (k, s) in pipe.points.windows(2).enumerate() {
        let (a, b) = (s[0], s[1]);
        for w in &level.walls {
            let rect = plancraft_geom::wall_rectangle_typed(w, &p.wall_types);
            let Some((t0, t1)) = clip_convex([a[0], a[1]], [b[0], b[1]], &rect) else {
                continue;
            };
            let q = lerp(a, b, (t0 + t1) / 2.0);
            if q[2] >= 0.0 && q[2] <= w.height {
                out.push(Crossing {
                    segment: k,
                    kind: CrossingKind::Wall,
                    element_id: Some(w.id),
                    point: q,
                });
            }
        }
        for &(z, id) in &floors {
            if (a[2] - z) * (b[2] - z) < 0.0 {
                let t = (z - a[2]) / (b[2] - a[2]);
                out.push(Crossing {
                    segment: k,
                    kind: CrossingKind::Floor,
                    element_id: id,
                    point: lerp(a, b, t),
                });
            }
        }
    }
    out
}

// --- Saisie ----------------------------------------------------------------------------------

fn check_points(command: &str, points: &[[f64; 3]]) -> Result<(), CommandError> {
    if points.len() < 2 {
        return Err(invalid(command, "/points"));
    }
    for (i, q) in points.iter().enumerate() {
        if q.iter().any(|v| !v.is_finite()) {
            return Err(invalid(command, &format!("/points/{i}")));
        }
        if i > 0 && norm(sub(*q, points[i - 1])) < 1.0 {
            return Err(invalid(command, &format!("/points/{i}")));
        }
    }
    Ok(())
}

fn check_diameter(command: &str, d: Option<f64>) -> Result<(), CommandError> {
    match d {
        Some(d) if !d.is_finite() || d <= 0.0 => Err(invalid(command, "/diameter_mm")),
        _ => Ok(()),
    }
}

/// Raccorde les extrémités d'un tronçon (REQ-02) : à moins de [`CONNECT_TOLERANCE`] d'un point
/// de raccordement d'appareil du même réseau, l'extrémité y est portée en plan (son altitude est
/// gardée, REQ-03) ; sinon, près d'un autre tronçon du même réseau, elle est portée sur lui.
fn snap(level: &Level, pipe: &mut Pipe) {
    let kind = connection_kind(pipe.network);
    let last = pipe.points.len() - 1;
    for k in [0, last] {
        let q = pipe.points[k];
        let fixture = level
            .objects
            .iter()
            .flat_map(connections)
            .filter(|c| c.kind == kind)
            .map(|c| (dist2d(c.point, [q[0], q[1]]), c.point))
            .filter(|(d, _)| *d <= CONNECT_TOLERANCE)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, c)) = fixture {
            pipe.points[k] = [c[0], c[1], q[2]];
            continue;
        }
        let other = level
            .pipes
            .iter()
            .filter(|o| o.id != pipe.id && o.network == pipe.network)
            .flat_map(|o| o.points.windows(2))
            .map(|s| closest_on_segment(q, s[0], s[1]).0)
            .map(|c| (norm(sub(c, q)), c))
            .filter(|(d, _)| *d <= CONNECT_TOLERANCE)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, c)) = other {
            pipe.points[k] = [round(c[0]), round(c[1]), round(c[2])];
        }
    }
}

/// Niveau et rang du tronçon `id`.
fn find(p: &Project, id: ProjectId) -> Result<(usize, usize), CommandError> {
    p.levels
        .iter()
        .enumerate()
        .find_map(|(li, l)| l.pipes.iter().position(|x| x.id == id).map(|i| (li, i)))
        .ok_or_else(|| pipe_not_found(id))
}

/// Retour commun de `plumb.pipe.create` et `plumb.pipe.update`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct PipeOutput {
    pub pipe_id: ProjectId,
    /// Points enregistrés, raccordements faits (REQ-02, REQ-03).
    pub points: Vec<[f64; 3]>,
    /// Appareils raccordés au tronçon (REQ-02).
    pub connected_to: Vec<ProjectId>,
    /// Diamètre du tronçon ; pour une évacuation sans diamètre saisi, le minimum du référentiel
    /// pour les appareils en amont (REQ-05).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diameter_mm: Option<f64>,
    /// Pente de chaque segment d'une évacuation en %, dans le sens d'écoulement (REQ-04) ;
    /// `null` pour une descente verticale.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slope_pct: Option<Vec<Option<f64>>>,
    /// Traversées de murs et de planchers (REQ-10).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub crossings: Vec<Crossing>,
    /// Règles non vérifiées utilisées.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<RuleWarning>,
}

/// Raccorde le tronçon `pi` du niveau `li`, propose son diamètre (REQ-05) et décrit le résultat.
fn settle(p: &mut Project, li: usize, pi: usize, propose: bool) -> PipeOutput {
    let mut pipe = p.levels[li].pipes[pi].clone();
    snap(&p.levels[li], &mut pipe);
    p.levels[li].pipes[pi] = pipe;
    let mut warnings = Vec::new();
    let graph = Graph::of(&p.levels[li]);
    let pipe = &p.levels[li].pipes[pi];
    let mut diameter = pipe.diameter_mm;
    if propose && pipe.network == PipeNetwork::Waste && diameter.is_none() {
        if let Some(r) = rule(p, "waste_diameter") {
            diameter = required_diameter(&r, &graph.upstream[pi]);
            if diameter.is_some() {
                push_warning(&mut warnings, &r);
            } else if !graph.upstream[pi].is_empty() {
                push_sizing_warning(&mut warnings, &r);
            }
        }
    }
    let out = PipeOutput {
        pipe_id: pipe.id,
        points: pipe.points.clone(),
        connected_to: graph.direct[pi].iter().map(|(id, _)| *id).collect(),
        diameter_mm: diameter,
        slope_pct: (pipe.network == PipeNetwork::Waste).then(|| slopes(pipe, graph.forward[pi])),
        crossings: crossings(p, li, pipe),
        warnings,
    };
    p.levels[li].pipes[pi].diameter_mm = diameter;
    out
}

// --- plumb.pipe.create -----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateInput {
    pub doc: String,
    pub level_id: ProjectId,
    pub network: PipeNetwork,
    /// Points `[x, y, z]` en mm : `z` altitude de l'axe au-dessus du dessus du plancher du niveau
    /// (REQ-03). Au moins deux points.
    pub points: Vec<[f64; 3]>,
    /// Diamètre extérieur en mm ; absent sur une évacuation raccordée : minimum du référentiel
    /// (REQ-05).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diameter_mm: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<String>,
    /// Identifiant imposé (rejeu de l'historique) ; absent : nouvel identifiant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pipe_id: Option<ProjectId>,
}

pub struct PlumbPipeCreate;
impl CommandInfo for PlumbPipeCreate {
    type Input = CreateInput;
    type Output = PipeOutput;
    const NAME: &'static str = "plumb.pipe.create";
    const SUMMARY_KEY: &'static str = "plumb-pipe-create-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found", "invalid_input"];
}

impl Mutation<Workspace> for PlumbPipeCreate {
    fn run(
        &self,
        input: CreateInput,
        ws: &mut Workspace,
    ) -> Result<Done<PipeOutput>, CommandError> {
        check_points(Self::NAME, &input.points)?;
        check_diameter(Self::NAME, input.diameter_mm)?;
        let fresh = ws.new_id();
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let li = p
            .levels
            .iter()
            .position(|l| l.id == input.level_id)
            .ok_or_else(|| level_not_found(input.level_id))?;
        let id = input.pipe_id.unwrap_or(fresh);
        if p.levels.iter().any(|l| l.pipes.iter().any(|x| x.id == id)) {
            return Err(invalid(Self::NAME, "/pipe_id"));
        }
        let before = p.levels[li].pipes.clone();
        p.levels[li].pipes.push(Pipe {
            id,
            network: input.network,
            points: input.points,
            diameter_mm: input.diameter_mm,
            material: input.material,
        });
        let pi = p.levels[li].pipes.len() - 1;
        let output = settle(p, li, pi, true);
        Ok(Done {
            output,
            inverse: restore(input.doc, input.level_id, before),
        })
    }

    fn recorded_input(&self, input: &Value, output: &PipeOutput) -> Value {
        let mut v = input.clone();
        v["pipe_id"] = Value::String(output.pipe_id.to_string());
        v
    }
}

// --- plumb.pipe.update -----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateInput {
    pub doc: String,
    pub pipe_id: ProjectId,
    /// Nouveau tracé (raccordé comme à la création).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub points: Option<Vec<[f64; 3]>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diameter_mm: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<String>,
}

pub struct PlumbPipeUpdate;
impl CommandInfo for PlumbPipeUpdate {
    type Input = UpdateInput;
    type Output = PipeOutput;
    const NAME: &'static str = "plumb.pipe.update";
    const SUMMARY_KEY: &'static str = "plumb-pipe-update-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "pipe_not_found", "invalid_input"];
}

impl Mutation<Workspace> for PlumbPipeUpdate {
    fn run(
        &self,
        input: UpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<PipeOutput>, CommandError> {
        if let Some(points) = &input.points {
            check_points(Self::NAME, points)?;
        }
        check_diameter(Self::NAME, input.diameter_mm)?;
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, pi) = find(p, input.pipe_id)?;
        let level_id = p.levels[li].id;
        let before = p.levels[li].pipes.clone();
        let pipe = &mut p.levels[li].pipes[pi];
        if let Some(points) = input.points {
            pipe.points = points;
        }
        if let Some(d) = input.diameter_mm {
            pipe.diameter_mm = Some(d);
        }
        if let Some(m) = input.material {
            pipe.material = Some(m);
        }
        let output = settle(p, li, pi, false);
        Ok(Done {
            output,
            inverse: restore(input.doc, level_id, before),
        })
    }
}

// --- plumb.pipe.delete -----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    pub doc: String,
    pub pipe_id: ProjectId,
}

pub struct PlumbPipeDelete;
impl CommandInfo for PlumbPipeDelete {
    type Input = DeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "plumb.pipe.delete";
    const SUMMARY_KEY: &'static str = "plumb-pipe-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "pipe_not_found"];
}

impl Mutation<Workspace> for PlumbPipeDelete {
    fn run(&self, input: DeleteInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, pi) = find(p, input.pipe_id)?;
        let level_id = p.levels[li].id;
        let before = p.levels[li].pipes.clone();
        p.levels[li].pipes.remove(pi);
        Ok(Done {
            output: Nothing {},
            inverse: restore(input.doc, level_id, before),
        })
    }
}

// --- plumb.pipe.restore ----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    pub doc: String,
    pub level_id: ProjectId,
    /// Tronçons du niveau, tels quels.
    pub pipes: Vec<Pipe>,
}

fn restore(doc: String, level_id: ProjectId, pipes: Vec<Pipe>) -> Inverse {
    Inverse::new(
        PlumbPipeRestore::NAME,
        RestoreInput {
            doc,
            level_id,
            pipes,
        },
    )
}

pub struct PlumbPipeRestore;
impl CommandInfo for PlumbPipeRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "plumb.pipe.restore";
    const SUMMARY_KEY: &'static str = "plumb-pipe-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

impl Mutation<Workspace> for PlumbPipeRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let level = p
            .levels
            .iter_mut()
            .find(|l| l.id == input.level_id)
            .ok_or_else(|| level_not_found(input.level_id))?;
        let before = std::mem::replace(&mut level.pipes, input.pipes);
        Ok(Done {
            output: Nothing {},
            inverse: restore(input.doc, input.level_id, before),
        })
    }
}

// --- plumb.pipe.list -------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    pub doc: String,
    #[serde(default)]
    pub level_id: Option<ProjectId>,
    #[serde(default)]
    pub network: Option<PipeNetwork>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedPipe {
    pub pipe_id: ProjectId,
    pub level_id: ProjectId,
    pub network: PipeNetwork,
    pub points: Vec<[f64; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diameter_mm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub material: Option<String>,
    /// Longueur développée en mm.
    pub length_mm: f64,
    pub connected_to: Vec<ProjectId>,
    /// Appareils en amont (évacuation).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub upstream: Vec<ProjectId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slope_pct: Option<Vec<Option<f64>>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub crossings: Vec<Crossing>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    pub pipes: Vec<ListedPipe>,
}

pub struct PlumbPipeList;
impl CommandInfo for PlumbPipeList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "plumb.pipe.list";
    const SUMMARY_KEY: &'static str = "plumb-pipe-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

fn length(p: &Pipe) -> f64 {
    round(p.points.windows(2).map(|s| norm(sub(s[1], s[0]))).sum())
}

fn check_level(p: &Project, id: Option<ProjectId>) -> Result<(), CommandError> {
    match id {
        Some(id) if !p.levels.iter().any(|l| l.id == id) => Err(level_not_found(id)),
        _ => Ok(()),
    }
}

impl Query<Workspace> for PlumbPipeList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        check_level(p, input.level_id)?;
        let mut pipes = Vec::new();
        for (li, level) in p.levels.iter().enumerate() {
            if input.level_id.is_some_and(|id| id != level.id) {
                continue;
            }
            let graph = Graph::of(level);
            for (i, x) in level.pipes.iter().enumerate() {
                if input.network.is_some_and(|n| n != x.network) {
                    continue;
                }
                let waste = x.network == PipeNetwork::Waste;
                pipes.push(ListedPipe {
                    pipe_id: x.id,
                    level_id: level.id,
                    network: x.network,
                    points: x.points.clone(),
                    diameter_mm: x.diameter_mm,
                    material: x.material.clone(),
                    length_mm: length(x),
                    connected_to: graph.direct[i].iter().map(|(id, _)| *id).collect(),
                    upstream: if waste {
                        graph.upstream[i].iter().map(|(id, _)| *id).collect()
                    } else {
                        Vec::new()
                    },
                    slope_pct: waste.then(|| slopes(x, graph.forward[i])),
                    crossings: crossings(p, li, x),
                });
            }
        }
        Ok(ListOutput { pipes })
    }
}

// --- plumb.check -----------------------------------------------------------------------------

/// Défaut d'un tronçon d'évacuation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum IssueKind {
    /// Pente sous le minimum du référentiel (REQ-06).
    SlopeLow,
    /// Pente au-dessus du maximum du référentiel (REQ-06).
    SlopeHigh,
    /// Segment qui remonte dans le sens d'écoulement (REQ-08), toujours en erreur.
    CounterSlope,
    /// Diamètre sous le minimum de l'appareil le plus exigeant en amont (REQ-07).
    DiameterSmall,
}

#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Issue {
    pub pipe_id: ProjectId,
    pub level_id: ProjectId,
    /// Rang du segment en défaut ; absent pour un défaut du tronçon entier (diamètre).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub segment: Option<usize>,
    pub kind: IssueKind,
    /// `error` pour une contre-pente, `warning` sinon.
    pub severity: Severity,
    /// Valeur relevée : pente en %, diamètre en mm.
    pub value: f64,
    /// Valeur attendue (borne de la plage, diamètre minimal) ; absente pour une contre-pente
    /// sans règle de pente.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expected: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Warning,
    Error,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(extend("x-plancraft-check" = {"output": "issues"}))]
pub struct CheckInput {
    pub doc: String,
    #[serde(default)]
    pub level_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CheckOutput {
    pub issues: Vec<Issue>,
    /// Règles non vérifiées utilisées, ou absentes pour le pays du projet
    /// (`rule_missing_for_country` : le contrôle correspondant n'est pas fait).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<RuleWarning>,
}

pub struct PlumbCheck;
impl CommandInfo for PlumbCheck {
    type Input = CheckInput;
    type Output = CheckOutput;
    const NAME: &'static str = "plumb.check";
    const SUMMARY_KEY: &'static str = "plumb-check-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

/// Contrôles des évacuations d'un projet (REQ-06 à REQ-08).
pub fn check(p: &Project, level_id: Option<ProjectId>) -> CheckOutput {
    let mut warnings = Vec::new();
    let country = p.locale.jurisdiction.to_lowercase();
    let mut resolve = |name: &str| {
        let r = rule(p, name);
        match &r {
            Some(r) => push_warning(&mut warnings, r),
            None => warnings.push(RuleWarning {
                code: "rule_missing_for_country".into(),
                rule_id: format!("{country}.plumbing.{name}"),
            }),
        }
        r
    };
    let slope_rule = resolve("waste_slope");
    let diameter_rule = resolve("waste_diameter");
    let range = slope_rule.as_ref().and_then(|r| {
        Some((
            r.number("min_slope")?,
            r.number("max_slope"),
            r.rule.id.clone(),
        ))
    });
    let mut issues = Vec::new();
    for level in p
        .levels
        .iter()
        .filter(|l| level_id.is_none_or(|id| id == l.id))
    {
        let graph = Graph::of(level);
        for (i, x) in level.pipes.iter().enumerate() {
            if x.network != PipeNetwork::Waste {
                continue;
            }
            let issue = |segment, kind, value, expected, rule_id| Issue {
                pipe_id: x.id,
                level_id: level.id,
                segment,
                kind,
                severity: if kind == IssueKind::CounterSlope {
                    Severity::Error
                } else {
                    Severity::Warning
                },
                value,
                expected,
                rule_id,
            };
            let forward = graph.forward[i];
            for (k, s) in x.points.windows(2).enumerate() {
                let slope = if forward {
                    slope(s[0], s[1])
                } else {
                    slope(s[1], s[0])
                };
                let min = range.as_ref().map(|r| r.0);
                let id = range.as_ref().map(|r| r.2.clone());
                if rises(s[0], s[1], forward) {
                    let value = slope.unwrap_or_else(|| {
                        let (a, b) = if forward { (s[0], s[1]) } else { (s[1], s[0]) };
                        round(a[2] - b[2])
                    });
                    issues.push(issue(Some(k), IssueKind::CounterSlope, value, min, id));
                    continue;
                }
                let (Some(v), Some((min, max, id))) = (slope, &range) else {
                    continue;
                };
                if v < *min - 1e-9 {
                    issues.push(issue(
                        Some(k),
                        IssueKind::SlopeLow,
                        v,
                        Some(*min),
                        Some(id.clone()),
                    ));
                } else if let Some(max) = max.filter(|m| v > *m + 1e-9) {
                    issues.push(issue(
                        Some(k),
                        IssueKind::SlopeHigh,
                        v,
                        Some(max),
                        Some(id.clone()),
                    ));
                }
            }
            if let Some(r) = &diameter_rule {
                if !graph.upstream[i].is_empty()
                    && required_diameter(r, &graph.upstream[i]).is_none()
                {
                    push_sizing_warning(&mut warnings, r);
                }
            }
            if let (Some(r), Some(d)) = (&diameter_rule, x.diameter_mm) {
                if let Some(min) = required_diameter(r, &graph.upstream[i]) {
                    if d < min - 1e-9 {
                        issues.push(issue(
                            None,
                            IssueKind::DiameterSmall,
                            d,
                            Some(min),
                            Some(r.rule.id.clone()),
                        ));
                    }
                }
            }
        }
    }
    CheckOutput { issues, warnings }
}

impl Query<Workspace> for PlumbCheck {
    fn run(&self, input: CheckInput, ws: &Workspace) -> Result<CheckOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        check_level(p, input.level_id)?;
        Ok(check(p, input.level_id))
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(PlumbPipeCreate)?;
    reg.register_mutation(PlumbPipeUpdate)?;
    reg.register_mutation(PlumbPipeDelete)?;
    reg.register_mutation(PlumbPipeRestore)?;
    reg.register_query(PlumbPipeList)?;
    reg.register_query(PlumbCheck)?;
    crate::plumb_bom::register(reg)?;
    Ok(())
}
