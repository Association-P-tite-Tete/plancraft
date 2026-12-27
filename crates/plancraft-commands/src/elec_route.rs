//! Cheminement électrique de principe (S08.7) : `elec.route.list`.
//!
//! Rien n'est rangé dans le projet : le tracé est calculé à la lecture depuis l'arrivée du
//! terrain (raccordement électrique de S20.3), les tableaux et les appareils de leurs circuits.
//! Il est indicatif, comme une esquisse d'architecte : de l'arrivée au tableau, puis du tableau
//! au plafond du niveau de l'appareil, le long des axes du mur du tableau, et enfin à la verticale
//! de l'appareil. Parmi quelques parcours à angle droit, il prend celui qui évite le mieux les
//! trémies et le dehors. Une commande liée rejoint son point lumineux, une prise de communication
//! part du coffret de communication, à défaut du tableau. Ni les regroupements de câbles, ni la
//! structure n'entrent en compte : il ne remplace pas l'étude d'un électricien.

use plancraft_model::{
    CircuitUsage, ElecKind, ElecPanel, Level, Project, ProjectId, SiteFeatureKind,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Query, Registry};

/// Hauteur de l'axe d'un tableau au-dessus du sol fini, en mm (le modèle n'en porte pas).
pub const PANEL_AXIS_MM: f64 = 1400.0;
/// Hauteur de l'axe du coffret d'arrivée au-dessus du sol, en mm.
pub const METER_AXIS_MM: f64 = 900.0;
/// Profondeur dessinée d'une arrivée enterrée, en mm.
pub const BURIED_MM: f64 = 600.0;
/// Écart entre les faisceaux de familles différentes, en mm.
pub const LANE_MM: f64 = 80.0;

/// Famille d'un tronçon : elle donne sa couleur au dessin.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum RouteFamily {
    /// Arrivée : du réseau au tableau.
    Supply,
    Lighting,
    Sockets,
    /// Circuits spécialisés.
    Special,
    /// Commande (interrupteur, bouton-poussoir…) vers l'appareil qu'elle commande.
    Control,
    /// Communication : RJ45 et télévision.
    Network,
}

impl RouteFamily {
    fn of(usage: CircuitUsage) -> Self {
        match usage {
            CircuitUsage::Lighting => Self::Lighting,
            CircuitUsage::Sockets | CircuitUsage::WorktopSockets => Self::Sockets,
            _ => Self::Special,
        }
    }

    /// Rang du faisceau, à partir du tableau.
    fn lane(self) -> f64 {
        match self {
            Self::Supply | Self::Lighting | Self::Control => 0.0,
            Self::Sockets => 1.0,
            Self::Special => 2.0,
            Self::Network => 3.0,
        }
    }
}

/// Tracé de principe.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Route {
    pub family: RouteFamily,
    pub panel_id: ProjectId,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub circuit_id: Option<ProjectId>,
    /// Appareil desservi, ou commande d'où part le tracé ; absent pour l'arrivée.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device_id: Option<ProjectId>,
    /// Points `[x, y, z]` en mm, `z` altitude absolue.
    pub points: Vec<[f64; 3]>,
    /// Longueur du tracé, en mm.
    pub length_mm: f64,
}

fn route(
    family: RouteFamily,
    panel_id: ProjectId,
    circuit_id: Option<ProjectId>,
    device_id: Option<ProjectId>,
    mut points: Vec<[f64; 3]>,
) -> Route {
    let gap = |a: &[f64; 3], b: &[f64; 3]| {
        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
    };
    points.dedup_by(|a, b| gap(a, b) < 1.0);
    let length_mm = points.windows(2).map(|w| gap(&w[0], &w[1])).sum::<f64>();
    Route {
        family,
        panel_id,
        circuit_id,
        device_id,
        points,
        length_mm: length_mm.round(),
    }
}

/// Direction du mur le plus proche d'un point du niveau ; à défaut l'axe des x.
fn axis(p: &Project, level: &Level, at: [f64; 2]) -> [f64; 2] {
    crate::elec::nearest_face(level, &p.wall_types, at, None)
        .and_then(|(_, a, _)| level.walls.iter().find(|w| w.id == a.wall_id))
        .map_or([1.0, 0.0], |w| {
            let d = [w.end[0] - w.start[0], w.end[1] - w.start[1]];
            let l = d[0].hypot(d[1]).max(f64::MIN_POSITIVE);
            [d[0] / l, d[1] / l]
        })
}

/// Coude entre deux points en plan : d'abord selon `dir`, puis perpendiculairement.
fn corner(a: [f64; 2], b: [f64; 2], dir: [f64; 2]) -> [f64; 2] {
    let t = (b[0] - a[0]) * dir[0] + (b[1] - a[1]) * dir[1];
    [a[0] + dir[0] * t, a[1] + dir[1] * t]
}

/// Pas de contrôle d'un parcours, en mm.
const SAMPLE_MM: f64 = 100.0;
/// Écart gardé entre un parcours et le bord d'une trémie, en mm.
const VOID_MARGIN_MM: f64 = 150.0;

/// Plafond d'un niveau tel que le voit un faisceau : pièces et murs, moins les trémies du niveau
/// au-dessus.
struct Ceiling<'a> {
    level: &'a Level,
    voids: Vec<&'a [[f64; 2]]>,
}

impl<'a> Ceiling<'a> {
    fn of(p: &'a Project, level: &'a Level) -> Self {
        let above = p
            .levels
            .iter()
            .filter(|l| l.elevation > level.elevation)
            .min_by(|a, b| a.elevation.total_cmp(&b.elevation));
        Self {
            level,
            voids: above
                .iter()
                .flat_map(|l| &l.slab_openings)
                .map(|o| o.polygon.as_slice())
                .collect(),
        }
    }

    /// Vrai si un faisceau peut passer en `q`.
    fn carries(&self, q: [f64; 2]) -> bool {
        let clear = |ring: &[[f64; 2]]| {
            plancraft_geom::label::signed_distance(&vec![ring.to_vec()], q) < -VOID_MARGIN_MM
        };
        if !self.voids.iter().all(|v| clear(v)) {
            return false;
        }
        // Sans pièce, le contour du bâtiment n'est pas connu.
        self.level.rooms.is_empty()
            || self
                .level
                .rooms
                .iter()
                .any(|r| plancraft_geom::ceiling::contains(&r.polygon, q))
            || self.level.walls.iter().any(|w| {
                let (d, l) = (
                    [w.end[0] - w.start[0], w.end[1] - w.start[1]],
                    w.length().max(f64::MIN_POSITIVE),
                );
                let v = [q[0] - w.start[0], q[1] - w.start[1]];
                let t = ((v[0] * d[0] + v[1] * d[1]) / (l * l)).clamp(0.0, 1.0);
                (v[0] - d[0] * t).hypot(v[1] - d[1] * t) <= w.thickness
            })
    }

    /// Longueur d'un parcours hors du plafond, en pas de contrôle.
    fn blocked(&self, line: &[[f64; 2]]) -> usize {
        line.windows(2)
            .map(|w| {
                let (a, b) = (w[0], w[1]);
                let n = ((b[0] - a[0]).hypot(b[1] - a[1]) / SAMPLE_MM).ceil() as usize;
                (1..n)
                    .filter(|i| {
                        let t = *i as f64 / n as f64;
                        !self.carries([a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])])
                    })
                    .count()
            })
            .sum()
    }

    /// Parcours à angle droit de `a` à `b`, selon `dir` et sa perpendiculaire : un coude, sinon
    /// deux coudes, celui qui sort le moins du plafond puis le plus court.
    fn run(&self, a: [f64; 2], b: [f64; 2], dir: [f64; 2]) -> Vec<[f64; 2]> {
        let n = [-dir[1], dir[0]];
        let mut best: Option<(usize, f64, Vec<[f64; 2]>)> = None;
        let mut offer = |line: Vec<[f64; 2]>| {
            let length = line
                .windows(2)
                .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
                .sum::<f64>();
            let out = self.blocked(&line);
            if best
                .as_ref()
                .is_none_or(|(o, l, _)| (out, length + 1.0) < (*o, *l))
            {
                best = Some((out, length, line));
            }
            out == 0
        };
        if offer(vec![a, corner(a, b, dir), b]) || offer(vec![a, corner(a, b, n), b]) {
            return best.map(|b| b.2).unwrap_or_default();
        }
        for axis in [dir, n] {
            let side = [-axis[1], axis[0]];
            let (across, along) = (
                (b[0] - a[0]) * side[0] + (b[1] - a[1]) * side[1],
                (b[0] - a[0]) * axis[0] + (b[1] - a[1]) * axis[1],
            );
            for k in -DETOURS..=DETOURS {
                // Écart le long de `axis`, puis travers, puis retour.
                let t = along / 2.0 + f64::from(k) * DETOUR_MM;
                let c = [a[0] + axis[0] * t, a[1] + axis[1] * t];
                let d = [c[0] + side[0] * across, c[1] + side[1] * across];
                offer(vec![a, c, d, b]);
            }
        }
        best.map(|b| b.2).unwrap_or_default()
    }
}

/// Détours essayés de part et d'autre du milieu, et leur pas en mm.
const DETOURS: i32 = 24;
const DETOUR_MM: f64 = 250.0;

/// Tracé sous le plafond du niveau `level`, de `from` à `to` (altitudes absolues).
fn under_ceiling(
    p: &Project,
    level: &Level,
    from: [f64; 3],
    to: [f64; 3],
    dir: [f64; 2],
    shift: f64,
) -> Vec<[f64; 3]> {
    // Faisceau sous le plafond, jamais plus bas que l'appareil desservi.
    let run =
        (level.elevation + plancraft_model::clear_height(level, &p.levels) - shift).max(to[2]);
    let mut points = vec![from];
    points.extend(
        Ceiling::of(p, level)
            .run([from[0], from[1]], [to[0], to[1]], dir)
            .into_iter()
            .map(|q| [q[0], q[1], run]),
    );
    points.push(to);
    points
}

/// Appareil `id` et son niveau.
fn device(p: &Project, id: ProjectId) -> Option<(&Level, &plancraft_model::ElecDevice)> {
    p.levels.iter().find_map(|l| {
        let d = l.electrical_devices.iter().find(|d| d.id == id)?;
        Some((l, d))
    })
}

/// Position du coffret d'arrivée `[x, y, z]` d'un tableau, et tracé depuis le réseau : bout du
/// raccordement électrique du terrain le plus proche du tableau.
fn meter(p: &Project, panel: &ElecPanel) -> Option<([f64; 3], Vec<[f64; 3]>)> {
    let gap = |q: &[f64; 2]| (q[0] - panel.point[0]).hypot(q[1] - panel.point[1]);
    let mut line = p
        .site
        .features
        .iter()
        .filter(|f| f.kind == SiteFeatureKind::Electricity && !f.points.is_empty())
        .map(|f| f.points.clone())
        .min_by(|a, b| {
            let near = |l: &[[f64; 2]]| l.iter().map(gap).fold(f64::INFINITY, f64::min);
            near(a).total_cmp(&near(b))
        })?;
    if gap(&line[0]) < gap(&line[line.len() - 1]) {
        line.reverse();
    }
    let end = *line.last()?;
    let mut points: Vec<[f64; 3]> = Vec::new();
    if line.len() > 1 {
        points.extend(line.iter().map(|q| [q[0], q[1], -BURIED_MM]));
    }
    let at = [end[0], end[1], METER_AXIS_MM];
    points.push(at);
    Some((at, points))
}

/// Coffrets d'arrivée dessinés : un par tableau alimenté depuis un raccordement du terrain.
pub fn meters(p: &Project) -> Vec<[f64; 3]> {
    let mut out: Vec<[f64; 3]> = Vec::new();
    for (at, _) in p.electrical_panels.iter().filter_map(|x| meter(p, x)) {
        if !out.contains(&at) {
            out.push(at);
        }
    }
    out
}

/// Axe d'un tableau `[x, y, z]`, altitude absolue.
pub fn panel_axis(p: &Project, panel: &ElecPanel) -> Option<[f64; 3]> {
    let level = p.levels.iter().find(|l| l.id == panel.level_id)?;
    Some([
        panel.point[0],
        panel.point[1],
        level.elevation + PANEL_AXIS_MM,
    ])
}

/// Tracés de principe du projet : arrivée de chaque tableau, puis un tracé par appareil de ses
/// circuits, dans l'ordre des circuits ; ensuite les commandes liées et la communication.
pub fn routes(p: &Project) -> Vec<Route> {
    let mut out = Vec::new();
    for panel in &p.electrical_panels {
        let Some(home) = p.levels.iter().find(|l| l.id == panel.level_id) else {
            continue;
        };
        let start = panel.point;
        let z0 = home.elevation + PANEL_AXIS_MM;
        let dir = axis(p, home, start);
        if let Some((at, mut points)) = meter(p, panel) {
            // Du coffret au tableau : sous terre jusqu'au pied du tableau.
            let bend = corner([at[0], at[1]], start, dir);
            points.push([at[0], at[1], -BURIED_MM]);
            points.push([bend[0], bend[1], -BURIED_MM]);
            points.push([start[0], start[1], -BURIED_MM]);
            points.push([start[0], start[1], z0]);
            out.push(route(RouteFamily::Supply, panel.id, None, None, points));
        }
        for c in &panel.circuits {
            let family = RouteFamily::of(c.usage);
            let shift = family.lane() * LANE_MM;
            for id in &c.devices {
                let Some((level, d)) = device(p, *id) else {
                    continue;
                };
                let foot = [start[0] + dir[0] * shift, start[1] + dir[1] * shift];
                let to = [d.point[0], d.point[1], level.elevation + d.height];
                let from = [foot[0], foot[1], z0];
                out.push(route(
                    family,
                    panel.id,
                    Some(c.id),
                    Some(d.id),
                    under_ceiling(p, level, from, to, dir, shift),
                ));
            }
        }
    }
    controls(p, &mut out);
    network(p, &mut out);
    out
}

/// Commandes liées : de chaque commande à l'appareil commandé, sous le plafond de la commande.
/// Une commande de volet sur le même circuit que son volet est déjà desservie : rien de plus.
fn controls(p: &Project, out: &mut Vec<Route>) {
    for link in crate::elec_link::live_links(p) {
        let served = p.electrical_panels.iter().find_map(|x| {
            let c = x
                .circuits
                .iter()
                .find(|c| c.devices.contains(&link.target_id))?;
            Some((x.id, c))
        });
        let (Some((panel, circuit)), Some((level, control)), Some((above, target))) = (
            served,
            device(p, link.control_id),
            device(p, link.target_id),
        ) else {
            continue;
        };
        if control.kind == ElecKind::ShutterControl && circuit.devices.contains(&control.id) {
            continue;
        }
        let from = [
            control.point[0],
            control.point[1],
            level.elevation + control.height,
        ];
        let to = [
            target.point[0],
            target.point[1],
            above.elevation + target.height,
        ];
        let dir = axis(p, level, control.point);
        out.push(route(
            RouteFamily::Control,
            panel,
            Some(circuit.id),
            Some(control.id),
            under_ceiling(p, above, from, to, dir, 0.0),
        ));
    }
}

/// Prises de communication : depuis le coffret de communication, à défaut le premier tableau.
fn network(p: &Project, out: &mut Vec<Route>) {
    let Some(panel) = p.electrical_panels.first() else {
        return;
    };
    let devices = || {
        p.levels
            .iter()
            .flat_map(|l| l.electrical_devices.iter().map(move |d| (l, d)))
    };
    let shift = RouteFamily::Network.lane() * LANE_MM;
    let start = devices()
        .find(|(_, d)| d.kind == ElecKind::CommunicationBox)
        .map(|(l, d)| (l, [d.point[0], d.point[1], l.elevation + d.height]))
        .or_else(|| {
            let l = p.levels.iter().find(|l| l.id == panel.level_id)?;
            Some((l, panel_axis(p, panel)?))
        });
    let Some((home, at)) = start else {
        return;
    };
    let dir = axis(p, home, [at[0], at[1]]);
    let from = [at[0] + dir[0] * shift, at[1] + dir[1] * shift, at[2]];
    let assigned = |id| {
        p.electrical_panels
            .iter()
            .flat_map(|x| &x.circuits)
            .any(|c| c.devices.contains(&id))
    };
    for (level, d) in devices() {
        if !matches!(d.kind, ElecKind::Rj45 | ElecKind::TvSocket) || assigned(d.id) {
            continue;
        }
        let to = [d.point[0], d.point[1], level.elevation + d.height];
        out.push(route(
            RouteFamily::Network,
            panel.id,
            None,
            Some(d.id),
            under_ceiling(p, level, from, to, dir, shift),
        ));
    }
}

// --- elec.route.list ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Document visé.
    pub doc: String,
    /// Un seul tableau ; par défaut tous.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panel_id: Option<ProjectId>,
    /// Un seul circuit ; par défaut tous, arrivées comprises.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub circuit_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    /// Toujours vrai : tracé de principe calculé, sans structure ni regroupements ; il ne
    /// remplace pas l'étude d'un électricien.
    pub indicative: bool,
    pub routes: Vec<Route>,
    /// Longueur cumulée des tracés listés, en mm.
    pub total_mm: f64,
}

pub struct ElecRouteList;
impl CommandInfo for ElecRouteList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "elec.route.list";
    const SUMMARY_KEY: &'static str = "elec-route-list-summary";
    const ERRORS: &'static [&'static str] =
        &["doc_not_found", "panel_not_found", "circuit_not_found"];
    const EXAMPLES: &'static [crate::Example] = &[crate::Example {
        input: r#"{"doc": "doc-1"}"#,
        output: r#"{"indicative": true, "routes": [], "total_mm": 0.0}"#,
    }];
}
impl Query<Workspace> for ElecRouteList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let missing = |code: &str, field: &str, id: ProjectId| {
            CommandError::new(code)
                .param(field, id.to_string())
                .at(format!("/{field}"))
        };
        if let Some(id) = input.panel_id {
            if !p.electrical_panels.iter().any(|x| x.id == id) {
                return Err(missing("panel_not_found", "panel_id", id));
            }
        }
        if let Some(id) = input.circuit_id {
            let mut all = p.electrical_panels.iter().flat_map(|x| &x.circuits);
            if !all.any(|c| c.id == id) {
                return Err(missing("circuit_not_found", "circuit_id", id));
            }
        }
        let routes: Vec<Route> = routes(p)
            .into_iter()
            .filter(|r| input.panel_id.is_none_or(|id| id == r.panel_id))
            .filter(|r| input.circuit_id.is_none_or(|id| Some(id) == r.circuit_id))
            .collect();
        Ok(ListOutput {
            indicative: true,
            total_mm: routes.iter().fold(0.0, |sum, r| sum + r.length_mm),
            routes,
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(ElecRouteList)
}
