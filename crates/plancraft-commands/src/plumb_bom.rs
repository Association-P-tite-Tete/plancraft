//! Nomenclature plomberie (S09.3) : `plumb.bom`.
//!
//! Lecture seule (INV-2) : longueurs de tube par réseau, matériau et diamètre, majorées du
//! coefficient de chute (10 % par défaut) ; raccords déduits du tracé des réseaux (S09.2) ;
//! appareils sanitaires par type (S09.1). Regroupement par pièce ou pour le projet.
//!
//! Raccords, réseau par réseau et niveau par niveau :
//! - coude : changement de direction de plus de [`ELBOW_MIN_DEG`] à un sommet d'un tronçon, ou
//!   entre deux tronçons qui se rejoignent bout à bout ;
//! - té : bout d'un tronçon qui aboutit au milieu d'un autre (piquage), ou trois bouts (et plus)
//!   au même point (un té par bout au-delà du deuxième) ;
//! - réduction : deux tronçons bout à bout de diamètres différents.
//!
//! Une pente d'évacuation (quelques pour cent) ne fait pas de coude. Le raccord à un appareil ne
//! compte pas (fourni avec l'appareil). Les mêmes quantités alimentent le moteur de métrés (S17.1,
//! REQ-05) par [`analyse`] : catégories `plumbing_pipe` (ml), `plumbing_fitting` et
//! `plumbing_fixture` (u) du lot plomberie.

use std::collections::BTreeMap;

use plancraft_model::{Level, Pipe, PipeNetwork, Project, ProjectId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::pipe::JOIN_TOLERANCE;
use crate::plumbing::{fixture_of, FixtureKind};
use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Example, Query, Registry};

/// Coefficient de chute sans précision, en %.
pub const DEFAULT_WASTE_PCT: f64 = 10.0;
/// Changement de direction à partir duquel un coude est compté, en degrés.
pub const ELBOW_MIN_DEG: f64 = 10.0;

/// Sorte de raccord (REQ-02).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum FittingKind {
    Elbow,
    Tee,
    Reducer,
}

/// Morceau de tube d'un tronçon, dans une pièce.
#[derive(Debug, Clone)]
pub struct PipeRun {
    pub level_id: ProjectId,
    pub pipe_id: ProjectId,
    pub network: PipeNetwork,
    pub material: Option<String>,
    pub dn: Option<f64>,
    pub room_id: Option<ProjectId>,
    /// Longueur sans chute, en mm.
    pub length_mm: f64,
}

/// Raccord déduit du tracé, rapporté au tronçon qui le porte.
#[derive(Debug, Clone)]
pub struct Fitting {
    pub level_id: ProjectId,
    pub pipe_id: ProjectId,
    pub network: PipeNetwork,
    pub kind: FittingKind,
    /// Diamètre du raccord (le plus grand des tronçons raccordés).
    pub dn: Option<f64>,
    /// Diamètre réduit d'une réduction.
    pub dn_small: Option<f64>,
    pub room_id: Option<ProjectId>,
}

/// Appareil sanitaire.
#[derive(Debug, Clone)]
pub struct Fixture {
    pub level_id: ProjectId,
    pub fixture_id: ProjectId,
    pub kind: FixtureKind,
    pub room_id: Option<ProjectId>,
}

/// Tout ce que compte la nomenclature, avant regroupement.
#[derive(Debug, Default)]
pub struct Analysis {
    pub runs: Vec<PipeRun>,
    pub fittings: Vec<Fitting>,
    pub fixtures: Vec<Fixture>,
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn norm(a: [f64; 3]) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

/// Angle entre deux directions, en degrés.
fn angle(a: [f64; 3], b: [f64; 3]) -> f64 {
    let (na, nb) = (norm(a), norm(b));
    if na <= 0.0 || nb <= 0.0 {
        return 0.0;
    }
    let c = (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]) / (na * nb);
    c.clamp(-1.0, 1.0).acos().to_degrees()
}

fn room_at(level: &Level, q: [f64; 2]) -> Option<ProjectId> {
    level
        .rooms
        .iter()
        .find(|r| plancraft_geom::ceiling::contains(&r.polygon, q))
        .map(|r| r.id)
}

fn same_dn(a: Option<f64>, b: Option<f64>) -> bool {
    match (a, b) {
        (Some(x), Some(y)) => (x - y).abs() < 1e-6,
        _ => true,
    }
}

fn max_dn(a: Option<f64>, b: Option<f64>) -> Option<f64> {
    match (a, b) {
        (Some(x), Some(y)) => Some(x.max(y)),
        (x, y) => x.or(y),
    }
}

/// Le point `q` est-il au milieu du tronçon `p` (sur un segment, loin de ses deux bouts) ?
fn on_interior(p: &Pipe, q: [f64; 3]) -> bool {
    let first = p.points[0];
    let last = p.points[p.points.len() - 1];
    if norm(sub(q, first)) <= JOIN_TOLERANCE || norm(sub(q, last)) <= JOIN_TOLERANCE {
        return false;
    }
    p.points.windows(2).any(|s| {
        let ab = sub(s[1], s[0]);
        let l2 = ab[0] * ab[0] + ab[1] * ab[1] + ab[2] * ab[2];
        let t = if l2 <= 0.0 {
            0.0
        } else {
            let aq = sub(q, s[0]);
            ((aq[0] * ab[0] + aq[1] * ab[1] + aq[2] * ab[2]) / l2).clamp(0.0, 1.0)
        };
        let c = [
            s[0][0] + ab[0] * t,
            s[0][1] + ab[1] * t,
            s[0][2] + ab[2] * t,
        ];
        norm(sub(q, c)) <= JOIN_TOLERANCE
    })
}

/// Bout d'un tronçon : rang, point, direction qui s'éloigne du bout le long du tronçon.
struct EndInfo {
    pipe: usize,
    at: [f64; 3],
    away: [f64; 3],
}

fn level_fittings(level: &Level, out: &mut Vec<Fitting>) {
    let pipes = &level.pipes;
    let fitting = |i: usize, kind, dn, dn_small, at: [f64; 3]| Fitting {
        level_id: level.id,
        pipe_id: pipes[i].id,
        network: pipes[i].network,
        kind,
        dn,
        dn_small,
        room_id: room_at(level, [at[0], at[1]]),
    };
    // Coudes aux sommets d'un tronçon.
    for (i, p) in pipes.iter().enumerate() {
        for w in p.points.windows(3) {
            if angle(sub(w[1], w[0]), sub(w[2], w[1])) > ELBOW_MIN_DEG {
                out.push(fitting(i, FittingKind::Elbow, p.diameter_mm, None, w[1]));
            }
        }
    }
    // Bouts : piquages sur un autre tronçon, ou nœuds de bouts.
    let mut ends: Vec<EndInfo> = Vec::new();
    for (i, p) in pipes.iter().enumerate() {
        let n = p.points.len();
        for (at, next) in [
            (p.points[0], p.points[1]),
            (p.points[n - 1], p.points[n - 2]),
        ] {
            let host = pipes
                .iter()
                .enumerate()
                .find(|(j, q)| *j != i && q.network == p.network && on_interior(q, at));
            if let Some((j, q)) = host {
                out.push(fitting(
                    j,
                    FittingKind::Tee,
                    max_dn(q.diameter_mm, p.diameter_mm),
                    None,
                    at,
                ));
            } else {
                ends.push(EndInfo {
                    pipe: i,
                    at,
                    away: sub(next, at),
                });
            }
        }
    }
    let mut used = vec![false; ends.len()];
    for a in 0..ends.len() {
        if used[a] {
            continue;
        }
        let network = pipes[ends[a].pipe].network;
        let node: Vec<usize> = (a..ends.len())
            .filter(|&b| {
                !used[b]
                    && pipes[ends[b].pipe].network == network
                    && norm(sub(ends[b].at, ends[a].at)) <= JOIN_TOLERANCE
            })
            .collect();
        for &b in &node {
            used[b] = true;
        }
        let at = ends[a].at;
        match node.as_slice() {
            [x, y] => {
                let (px, py) = (&pipes[ends[*x].pipe], &pipes[ends[*y].pipe]);
                // Deux bouts dans le prolongement : directions opposées.
                let straight = 180.0 - angle(ends[*x].away, ends[*y].away) <= ELBOW_MIN_DEG;
                let dn = max_dn(px.diameter_mm, py.diameter_mm);
                if !straight {
                    out.push(fitting(ends[*x].pipe, FittingKind::Elbow, dn, None, at));
                }
                if !same_dn(px.diameter_mm, py.diameter_mm) {
                    let small = match (px.diameter_mm, py.diameter_mm) {
                        (Some(u), Some(v)) => Some(u.min(v)),
                        _ => None,
                    };
                    out.push(fitting(ends[*x].pipe, FittingKind::Reducer, dn, small, at));
                }
            }
            nodes if nodes.len() >= 3 => {
                let dn = nodes
                    .iter()
                    .map(|k| pipes[ends[*k].pipe].diameter_mm)
                    .fold(None, max_dn);
                for _ in 2..nodes.len() {
                    out.push(fitting(ends[a].pipe, FittingKind::Tee, dn, None, at));
                }
            }
            _ => {}
        }
    }
}

/// Analyse du projet : morceaux de tube par pièce, raccords, appareils.
pub fn analyse(p: &Project) -> Analysis {
    let mut a = Analysis::default();
    for level in &p.levels {
        for pipe in &level.pipes {
            for s in pipe.points.windows(2) {
                let mid = [(s[0][0] + s[1][0]) / 2.0, (s[0][1] + s[1][1]) / 2.0];
                a.runs.push(PipeRun {
                    level_id: level.id,
                    pipe_id: pipe.id,
                    network: pipe.network,
                    material: pipe.material.clone(),
                    dn: pipe.diameter_mm,
                    room_id: room_at(level, mid),
                    length_mm: norm(sub(s[1], s[0])),
                });
            }
        }
        level_fittings(level, &mut a.fittings);
        for o in &level.objects {
            if let Some(f) = fixture_of(o) {
                a.fixtures.push(Fixture {
                    level_id: level.id,
                    fixture_id: o.id,
                    kind: f.kind,
                    room_id: crate::plumbing::room_of(level, o),
                });
            }
        }
    }
    a
}

fn snake<T: Serialize>(v: &T) -> String {
    serde_json::to_value(v)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// Clé d'un diamètre (centièmes de mm) pour trier et regrouper.
fn key(v: Option<f64>) -> Option<i64> {
    v.map(|x| (x * 100.0).round() as i64)
}

/// Nombre sans zéros inutiles, point décimal remplacé par `p`.
pub fn fmt_num(v: f64) -> String {
    format!("{}", (v * 100.0).round() / 100.0).replace('.', "p")
}

/// Sorte de ligne de métré d'un tube : `waste_pvc_100`, `cold_per_16`, `hot_x`…
pub fn pipe_kind(network: PipeNetwork, material: Option<&str>, dn: Option<f64>) -> String {
    let m: String = material
        .unwrap_or("x")
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect();
    let d = dn.map_or_else(|| "x".to_owned(), fmt_num);
    format!("{}_{m}_{d}", snake(&network))
}

/// Sorte de ligne de métré d'un raccord : `waste_elbow_100`, `cold_reducer_20x16`…
pub fn fitting_kind(f: &Fitting) -> String {
    let d = f.dn.map_or_else(|| "x".to_owned(), fmt_num);
    let small = f
        .dn_small
        .map(|s| format!("x{}", fmt_num(s)))
        .unwrap_or_default();
    format!("{}_{}_{d}{small}", snake(&f.network), snake(&f.kind))
}

// --- plumb.bom -------------------------------------------------------------------------------

/// Regroupement (REQ-06).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BomGroupBy {
    Room,
    #[default]
    Project,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BomInput {
    pub doc: String,
    /// `room` ou `project` (défaut).
    #[serde(default)]
    pub group_by: BomGroupBy,
    /// Coefficient de chute des tubes, en % (défaut 10).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0, max = 100.0))]
    pub waste_pct: Option<f64>,
}

/// Groupe d'une ligne ; absent pour le projet entier.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, JsonSchema)]
pub struct BomGroup {
    /// Pièce ; absente : hors pièce.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub room_id: Option<ProjectId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct BomPipe {
    pub network: PipeNetwork,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub material: Option<String>,
    /// Diamètre extérieur en mm ; absent : non précisé.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dn: Option<f64>,
    /// Longueur majorée de la chute, arrondie au mm.
    pub length_mm: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<BomGroup>,
}

#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct BomFitting {
    pub network: PipeNetwork,
    pub kind: FittingKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dn: Option<f64>,
    /// Diamètre réduit d'une réduction.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dn_small: Option<f64>,
    pub qty: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<BomGroup>,
}

#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct BomFixture {
    #[serde(rename = "type")]
    pub kind: FixtureKind,
    pub qty: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<BomGroup>,
    pub fixture_ids: Vec<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct BomOutput {
    pub pipes: Vec<BomPipe>,
    pub fittings: Vec<BomFitting>,
    pub fixtures: Vec<BomFixture>,
    pub waste_pct: f64,
}

pub struct PlumbBom;
impl CommandInfo for PlumbBom {
    type Input = BomInput;
    type Output = BomOutput;
    const NAME: &'static str = "plumb.bom";
    const SUMMARY_KEY: &'static str = "plumb-bom-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "invalid_input"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1"}"#,
        output: r#"{"pipes": [], "fittings": [], "fixtures": [], "waste_pct": 10.0}"#,
    }];
}

impl Query<Workspace> for PlumbBom {
    fn run(&self, input: BomInput, ws: &Workspace) -> Result<BomOutput, CommandError> {
        let pct = input.waste_pct.unwrap_or(DEFAULT_WASTE_PCT);
        if !pct.is_finite() || !(0.0..=100.0).contains(&pct) {
            return Err(CommandError::new(crate::codes::INVALID_INPUT)
                .param("command", Self::NAME.to_owned())
                .param("field", "/waste_pct".to_owned())
                .at("/waste_pct"));
        }
        let p = &ws.doc(&input.doc)?.project;
        let a = analyse(p);
        let group = |room: Option<ProjectId>| match input.group_by {
            BomGroupBy::Project => None,
            BomGroupBy::Room => Some(BomGroup { room_id: room }),
        };

        type PipeKey = (Option<BomGroup>, PipeNetwork, Option<String>, Option<i64>);
        let mut pipes: BTreeMap<PipeKey, BomPipe> = BTreeMap::new();
        for r in &a.runs {
            let g = group(r.room_id);
            pipes
                .entry((g.clone(), r.network, r.material.clone(), key(r.dn)))
                .or_insert(BomPipe {
                    network: r.network,
                    material: r.material.clone(),
                    dn: r.dn,
                    length_mm: 0.0,
                    group: g,
                })
                .length_mm += r.length_mm;
        }
        let pipes = pipes
            .into_values()
            .map(|mut b| {
                b.length_mm = (b.length_mm * (1.0 + pct / 100.0)).round();
                b
            })
            .collect();

        type FitKey = (
            Option<BomGroup>,
            PipeNetwork,
            FittingKind,
            Option<i64>,
            Option<i64>,
        );
        let mut fittings: BTreeMap<FitKey, BomFitting> = BTreeMap::new();
        for f in &a.fittings {
            let g = group(f.room_id);
            fittings
                .entry((g.clone(), f.network, f.kind, key(f.dn), key(f.dn_small)))
                .or_insert(BomFitting {
                    network: f.network,
                    kind: f.kind,
                    dn: f.dn,
                    dn_small: f.dn_small,
                    qty: 0,
                    group: g,
                })
                .qty += 1;
        }

        let mut fixtures: BTreeMap<(Option<BomGroup>, FixtureKind), BomFixture> = BTreeMap::new();
        for f in &a.fixtures {
            let g = group(f.room_id);
            let e = fixtures.entry((g.clone(), f.kind)).or_insert(BomFixture {
                kind: f.kind,
                qty: 0,
                group: g,
                fixture_ids: Vec::new(),
            });
            e.qty += 1;
            e.fixture_ids.push(f.fixture_id);
        }
        Ok(BomOutput {
            pipes,
            fittings: fittings.into_values().collect(),
            fixtures: fixtures.into_values().collect(),
            waste_pct: pct,
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(PlumbBom)?;
    Ok(())
}
