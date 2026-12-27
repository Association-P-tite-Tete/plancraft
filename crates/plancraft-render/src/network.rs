//! Réseaux dessinés par-dessus une vue posée (S08.7) : conduites et cheminement électrique de
//! principe, projetés dans le repère de la vue. Une vue verticale les montre par transparence,
//! devant les murs : on lit leur passage d'un niveau à l'autre.

use plancraft_commands::elec_route::{self, RouteFamily};
use plancraft_commands::sheet::PlacedView;
use plancraft_geom::projection::{of_elevation, of_section, Projection};
use plancraft_model::{ElecKind, PipeNetwork, Project, ProjectId, ViewNetwork};

use crate::elevation::item;
use crate::scene::{Item, Point, Shape};
use crate::text::{self, Align};

/// Demi-côté du repère d'un appareil sur une vue verticale, en mm papier.
const MARK_MM: f64 = 0.8;
/// Coffrets du tableau et de l'arrivée `[largeur, hauteur]`, en mm du modèle.
const PANEL_MM: [f64; 2] = [400.0, 600.0];
const METER_MM: [f64; 2] = [250.0, 350.0];
/// Hauteur du nom d'un coffret, en mm papier.
const NAME_MM: f64 = 2.0;

/// Style de métier d'une vue qui montre ces réseaux : le bâtiment en gris.
pub fn style(networks: &[ViewNetwork]) -> Option<&'static str> {
    if networks.contains(&ViewNetwork::Electrical) {
        Some("electricite")
    } else if networks.contains(&ViewNetwork::Plumbing) {
        Some("plomberie")
    } else {
        None
    }
}

fn route_category(f: RouteFamily) -> &'static str {
    match f {
        RouteFamily::Supply => "electricite/route_supply",
        RouteFamily::Lighting => "electricite/route_light",
        RouteFamily::Sockets => "electricite/route_socket",
        RouteFamily::Special => "electricite/route_special",
        RouteFamily::Control => "electricite/route_control",
        RouteFamily::Network => "electricite/route_network",
    }
}

fn pipe_category(n: PipeNetwork) -> &'static str {
    match n {
        PipeNetwork::Cold => "plomberie/pipe_cold",
        PipeNetwork::Hot => "plomberie/pipe_hot",
        PipeNetwork::Waste => "plomberie/pipe_waste",
    }
}

/// Rectangle fermé centré.
fn boxed(c: Point, half: [f64; 2]) -> Vec<Point> {
    let (x0, y0, x1, y1) = (
        c[0] - half[0],
        c[1] - half[1],
        c[0] + half[0],
        c[1] + half[1],
    );
    vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1], [x0, y0]]
}

/// Éléments des réseaux demandés sur la vue posée `v`, au niveau de scène `level`.
pub fn items(
    p: &Project,
    v: PlacedView<'_>,
    networks: &[ViewNetwork],
    level: ProjectId,
    scale: u32,
) -> Vec<Item> {
    let frames = match v {
        PlacedView::Elevation(e) => of_elevation(p, e).into_iter().collect(),
        PlacedView::Section(s) => of_section(s),
        PlacedView::Plan(_) => {
            return if networks.contains(&ViewNetwork::Electrical) {
                plan_routes(p, level)
            } else {
                Vec::new()
            };
        }
        PlacedView::SitePlan(_) | PlacedView::Diagram(_) => return Vec::new(),
    };
    let mut out = Vec::new();
    for f in &frames {
        if networks.contains(&ViewNetwork::Plumbing) {
            for l in &p.levels {
                for pipe in &l.pipes {
                    let line: Vec<[f64; 3]> = pipe
                        .points
                        .iter()
                        .map(|q| [q[0], q[1], q[2] + l.elevation])
                        .collect();
                    for run in f.polyline(&line) {
                        let c = pipe_category(pipe.network);
                        out.push(item(pipe.id, level, c, Shape::Polyline(run)));
                    }
                }
            }
        }
        if networks.contains(&ViewNetwork::Electrical) {
            electrical(p, f, level, scale, &mut out);
        }
    }
    out
}

fn electrical(p: &Project, f: &Projection, level: ProjectId, scale: u32, out: &mut Vec<Item>) {
    let k = f64::from(scale.max(1));
    for r in elec_route::routes(p) {
        let id = r.device_id.unwrap_or(r.panel_id);
        for run in f.polyline(&r.points) {
            let c = route_category(r.family);
            out.push(item(id, level, c, Shape::Polyline(run)));
        }
    }
    let half = MARK_MM * k;
    for l in &p.levels {
        for d in &l.electrical_devices {
            let at = [d.point[0], d.point[1], l.elevation + d.height];
            if d.kind == ElecKind::DistributionBoard || !f.shows(at) {
                continue;
            }
            let q = f.point(at);
            let c = format!("electricite/{}", crate::elec::family(d.kind));
            let mark = boxed([q[0], q[1]], [half, half]);
            out.push(item(d.id, level, &c, Shape::Polyline(mark)));
        }
    }
    let mut cabinet = |id, at: [f64; 3], size: [f64; 2], name: &str| {
        if !f.shows(at) {
            return;
        }
        let q = f.point(at);
        let c = "electricite/electrical_board";
        let ring = boxed([q[0], q[1]], [size[0] / 2.0, size[1] / 2.0]);
        out.push(item(id, level, c, Shape::Polyline(ring)));
        let h = NAME_MM * k;
        let at = [q[0] + size[0] / 2.0 + h / 2.0, q[1] - h / 2.0];
        for s in text::strokes(name, at, h, Align::Left) {
            out.push(item(id, level, c, Shape::Polyline(s)));
        }
        let anchor = text::anchor_points(name, at, h, Align::Left);
        out.push(text::anchor_item(level, id, name, anchor));
    };
    for x in &p.electrical_panels {
        if let Some(at) = elec_route::panel_axis(p, x) {
            cabinet(x.id, at, PANEL_MM, &x.name);
        }
    }
    let name = plancraft_commands::i18n::translate(
        &plancraft_commands::notes::language(p),
        "sheet-network-meter",
        &serde_json::Map::new(),
    );
    for at in elec_route::meters(p) {
        cabinet(ProjectId::nil(), at, METER_MM, &name);
    }
}

/// Cheminement en plan : tronçons horizontaux des tracés qui desservent le niveau, et l'arrivée
/// sur le niveau du tableau.
fn plan_routes(p: &Project, level: ProjectId) -> Vec<Item> {
    let Some(l) = p.levels.iter().find(|l| l.id == level) else {
        return Vec::new();
    };
    let here = |r: &elec_route::Route| match r.device_id {
        Some(id) => l.electrical_devices.iter().any(|d| d.id == id),
        None => p
            .electrical_panels
            .iter()
            .any(|x| x.id == r.panel_id && x.level_id == level),
    };
    elec_route::routes(p)
        .iter()
        .filter(|r| here(r))
        .map(|r| {
            let mut line: Vec<Point> = r.points.iter().map(|q| [q[0], q[1]]).collect();
            line.dedup();
            let id = r.device_id.unwrap_or(r.panel_id);
            item(id, level, route_category(r.family), Shape::Polyline(line))
        })
        .collect()
}
