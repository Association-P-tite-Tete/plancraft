//! Élévations dans le rendu (S06.3) : scène d'une élévation et repères en plan (REQ-07).

use plancraft_commands::CommandError;
use plancraft_geom::elevation::{azimuth_normal, LineKind};
use plancraft_model::{Elevation, ElevationKind, Level, Project, ProjectId, WallSide};

use crate::marker_name::MarkerName;
use crate::scene::{Item, Point, Scene, Shape};
use crate::text::{self, Align};

/// Taille d'un repère d'élévation en plan, en mm.
pub const MARKER_MM: f64 = 500.0;
/// Hauteur du nom d'un repère en plan, en mm.
pub const MARKER_TEXT_MM: f64 = 200.0;
/// Distance d'un repère de façade au bâtiment, en mm : au-delà des cotes extérieures.
const FACADE_GAP: f64 = 1700.0;
/// Distance d'un repère intérieur au mur regardé, en mm.
const INTERIOR_GAP: f64 = 700.0;

pub(crate) fn item(object: ProjectId, level: ProjectId, category: &str, shape: Shape) -> Item {
    Item {
        text: None,
        object_id: object,
        level_id: level,
        category: category.into(),
        // Empreinte des points : le pavage en cache est refait quand la cote change.
        version: crate::model::fingerprint(shape.points()),
        shape,
        layers: Vec::new(),
        stroke: true,
    }
}

/// Scène d'une élévation, dans le repère du dessin (`x = u`, `y = z`), au « niveau » de
/// l'identifiant de l'élévation ; et l'emprise à cadrer.
pub fn elevation_scene(p: &Project, e: &Elevation) -> Result<(Scene, [f64; 4]), CommandError> {
    let d = plancraft_commands::elevation::drawing(p, e)?;
    let mut items = Vec::new();
    // Parements d'abord : les traits passent au-dessus.
    for c in plancraft_commands::elevation::claddings(p, &d) {
        let category = crate::mesh::cladding_category(&c.color);
        for poly in c.polygons {
            items.push(Item {
                stroke: false,
                ..item(ProjectId::nil(), e.id, &category, Shape::Polygon(poly))
            });
        }
    }
    for l in &d.lines {
        let category = match l.kind {
            LineKind::Visible => "elevation",
            LineKind::Cut => "elevation_cut",
            LineKind::Level => "level_mark",
            LineKind::Hidden => "hidden",
        };
        items.push(item(
            l.object_id.unwrap_or_default(),
            e.id,
            category,
            Shape::Polyline(vec![l.a, l.b]),
        ));
    }
    let mut bbox = d.bbox;
    // Cotes automatiques de l'élévation (S07.1/REQ-11).
    let t = plancraft_commands::dimension::Target::Elevation(e.id);
    let dims = plancraft_commands::dimension::compute(p, t)?;
    let manual = plancraft_commands::annotation::compute(p, t, &dims);
    let style = plancraft_commands::dimension::style(p, e.id);
    let all = crate::dimension::items(&dims, &style, e.scale, e.id)
        .into_iter()
        .chain(crate::dimension::items(&manual, &style, e.scale, e.id));
    for it in all {
        let b = it.bbox();
        bbox = [
            bbox[0].min(b[0]),
            bbox[1].min(b[1]),
            bbox[2].max(b[2]),
            bbox[3].max(b[3]),
        ];
        items.push(it);
    }
    for t in &d.texts {
        let h = t.height_mm * f64::from(e.scale);
        let at = [t.at[0] - h / 2.0, t.at[1] + h / 3.0];
        let w = text::width(&t.text, h);
        bbox[0] = bbox[0].min(at[0] - w);
        bbox[3] = bbox[3].max(at[1] + h);
        for s in text::strokes(&t.text, at, h, Align::Right) {
            items.push(item(ProjectId::nil(), e.id, "text", Shape::Polyline(s)));
        }
        items.push(text::anchor_item(
            e.id,
            ProjectId::nil(),
            &t.text,
            text::anchor_points(&t.text, at, h, Align::Right),
        ));
    }
    // Textes, repères et légendes de la vue (S07.3).
    for it in crate::annotation::items(p, e.id, e.scale) {
        let b = it.bbox();
        bbox = [
            bbox[0].min(b[0]),
            bbox[1].min(b[1]),
            bbox[2].max(b[2]),
            bbox[3].max(b[3]),
        ];
        items.push(it);
    }
    Ok((
        Scene {
            items,
            ..Default::default()
        },
        bbox,
    ))
}

/// Repères des élévations sur le plan d'un niveau : triangle tourné vers ce qui est regardé et
/// nom (REQ-07). Façades sur chaque niveau qui a des murs, intérieures sur le niveau du mur.
pub fn markers(p: &Project, level: &Level) -> Vec<Item> {
    let mut out = Vec::new();
    for e in &p.elevations {
        let Some((m, n)) = marker_place(p, level, e) else {
            continue;
        };
        // Triangle : pointe vers l'objet regardé (sens -n), base du côté de l'observateur.
        let r = [-n[1], n[0]];
        let apex = [m[0] - n[0] * 0.6 * MARKER_MM, m[1] - n[1] * 0.6 * MARKER_MM];
        let b = [m[0] + n[0] * 0.3 * MARKER_MM, m[1] + n[1] * 0.3 * MARKER_MM];
        let half = 0.45 * MARKER_MM;
        let tri = vec![
            apex,
            [b[0] + r[0] * half, b[1] + r[1] * half],
            [b[0] - r[0] * half, b[1] - r[1] * half],
            apex,
        ];
        out.push(item(
            e.id,
            level.id,
            "elevation_marker",
            Shape::Polyline(tri),
        ));
    }
    out.extend(names(p, level).iter().flat_map(MarkerName::items));
    out
}

/// Noms des repères d'élévation : derrière la base, toujours horizontaux ; centrés au-dessus ou
/// au-dessous d'un repère vertical, écrits vers l'extérieur à côté d'un repère horizontal.
pub(crate) fn names(p: &Project, level: &Level) -> Vec<MarkerName> {
    p.elevations
        .iter()
        .filter_map(|e| {
            let (m, n) = marker_place(p, level, e)?;
            Some(MarkerName {
                object: e.id,
                level: level.id,
                text: e.name.clone(),
                marker: m,
                base: [m[0] + n[0] * 0.3 * MARKER_MM, m[1] + n[1] * 0.3 * MARKER_MM],
                away: n,
                gap: 1.2,
                align: if n[0].abs() <= n[1].abs() {
                    Align::Center
                } else if n[0] > 0.0 {
                    Align::Left
                } else {
                    Align::Right
                },
                height: MARKER_TEXT_MM,
            })
        })
        .collect()
}

/// Position du repère et direction vers l'observateur.
fn marker_place(p: &Project, level: &Level, e: &Elevation) -> Option<(Point, Point)> {
    match e.kind {
        ElevationKind::Facade => {
            if level.walls.is_empty() {
                return None;
            }
            let n = azimuth_normal(e.azimuth?);
            let pts: Vec<Point> = p
                .levels
                .iter()
                .flat_map(|l| &l.walls)
                .flat_map(|w| [w.start, w.end])
                .collect();
            let c = [
                pts.iter().map(|q| q[0]).sum::<f64>() / pts.len() as f64,
                pts.iter().map(|q| q[1]).sum::<f64>() / pts.len() as f64,
            ];
            let reach = pts
                .iter()
                .map(|q| (q[0] - c[0]) * n[0] + (q[1] - c[1]) * n[1])
                .fold(0.0, f64::max);
            let d = reach + FACADE_GAP;
            Some(([c[0] + n[0] * d, c[1] + n[1] * d], n))
        }
        ElevationKind::Interior => {
            let w = level.walls.iter().find(|w| Some(w.id) == e.wall_id)?;
            let len = w.length().max(f64::MIN_POSITIVE);
            let dir = [(w.end[0] - w.start[0]) / len, (w.end[1] - w.start[1]) / len];
            let left = [-dir[1], dir[0]];
            let bands = w.bands(&p.wall_types);
            let (n, off) = match e.side? {
                WallSide::Left => (left, bands[bands.len() - 1].hi),
                WallSide::Right => ([-left[0], -left[1]], bands[0].lo),
            };
            let mid = [(w.start[0] + w.end[0]) / 2.0, (w.start[1] + w.end[1]) / 2.0];
            let face = [mid[0] + left[0] * off, mid[1] + left[1] * off];
            Some((
                [face[0] + n[0] * INTERIOR_GAP, face[1] + n[1] * INTERIOR_GAP],
                n,
            ))
        }
    }
}
