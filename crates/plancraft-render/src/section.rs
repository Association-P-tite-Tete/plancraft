//! Coupes dans le rendu (S06.4) : scène d'une coupe (parties coupées hachurées, objets vus,
//! traits de niveau) et repères en plan (REQ-07).

use plancraft_commands::CommandError;
use plancraft_geom::elevation::LineKind;
use plancraft_model::{Level, Project, ProjectId, Section};

use crate::elevation::item;
use crate::scene::{Item, Layer, Point, Scene, Shape};
use crate::text::{self, Align};

/// Épaisseur papier sous laquelle une couche coupée est remplie sans hachure, en mm (piège de
/// la story : plaque de 12,5 mm au 1:100).
pub const THIN_PAPER_MM: f64 = 0.5;
/// Longueur des flèches du repère de coupe en plan, en mm.
pub const ARROW_MM: f64 = 600.0;
/// Hauteur du nom du repère de coupe en plan, en mm.
pub const NAME_MM: f64 = 250.0;
/// Longueur des traits forts aux extrémités de la ligne de coupe en plan, en mm.
const END_MM: f64 = 400.0;

/// Scène d'une coupe, dans le repère du dessin (`x = u`, `y = z`), au « niveau » de
/// l'identifiant de la coupe ; et l'emprise à cadrer.
pub fn section_scene(p: &Project, s: &Section) -> Result<(Scene, [f64; 4]), CommandError> {
    let d = plancraft_commands::section::drawing(p, s)?;
    let scale = f64::from(s.scale.max(1));
    let mut items = Vec::new();
    // Meubles, sanitaires et appareils (S06.10) : calque Mobilier, jamais hachurés.
    let furniture: std::collections::BTreeSet<ProjectId> =
        plancraft_commands::section::furniture_solids(p)
            .iter()
            .filter_map(|f| f.object_id)
            .collect();
    // Parties coupées d'abord (remplissage et hachures), traits par-dessus.
    for c in &d.cuts {
        let is_furniture = c.category == "furniture";
        let thin = !is_furniture && c.thickness / scale < THIN_PAPER_MM;
        let layers = match &c.hatch {
            Some(f) if !thin => vec![Layer {
                polygon: c.polygon.clone(),
                material: f.clone(),
            }],
            _ => Vec::new(),
        };
        let category = if is_furniture {
            "section_furniture"
        } else if thin {
            "section_thin"
        } else {
            "section_cut"
        };
        let mut it = item(
            c.object_id,
            s.id,
            category,
            Shape::Polygon(c.polygon.clone()),
        );
        it.layers = layers;
        it.stroke = false;
        items.push(it);
    }
    for l in &d.lines {
        let seen_furniture = l.object_id.is_some_and(|id| furniture.contains(&id));
        let category = match l.kind {
            LineKind::Visible if seen_furniture => "furniture_seen",
            LineKind::Cut if seen_furniture => "furniture_cut",
            LineKind::Visible => "elevation",
            LineKind::Cut => "elevation_cut",
            LineKind::Level => "level_mark",
            LineKind::Hidden => "hidden",
        };
        items.push(item(
            l.object_id.unwrap_or_default(),
            s.id,
            category,
            Shape::Polyline(vec![l.a, l.b]),
        ));
    }
    let mut bbox = d.bbox;
    for t in &d.texts {
        let h = t.height_mm * scale;
        let at = [t.at[0] - h / 2.0, t.at[1] + h / 3.0];
        let w = text::width(&t.text, h);
        bbox[0] = bbox[0].min(at[0] - w);
        bbox[3] = bbox[3].max(at[1] + h);
        for st in text::strokes(&t.text, at, h, Align::Right) {
            items.push(item(ProjectId::nil(), s.id, "text", Shape::Polyline(st)));
        }
        items.push(text::anchor_item(
            s.id,
            ProjectId::nil(),
            &t.text,
            text::anchor_points(&t.text, at, h, Align::Right),
        ));
    }
    // Textes, repères et légendes de la vue (S07.3).
    for it in crate::annotation::items(p, s.id, s.scale) {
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

/// Repères des coupes sur le plan d'un niveau (REQ-07) : ligne de coupe en tirets, traits forts
/// aux extrémités, flèches dans le sens de vue et nom à chaque bout. Une coupe traverse tout le
/// bâtiment : son repère est sur chaque niveau.
pub fn markers(p: &Project, level: &Level) -> Vec<Item> {
    let mut out = Vec::new();
    for s in &p.sections {
        let Some(line) = plancraft_geom::section::clean_line(&s.line) else {
            continue;
        };
        let Some(n) = plancraft_geom::section::look_direction(&line, s.look) else {
            continue;
        };
        out.push(item(
            s.id,
            level.id,
            "section_line",
            Shape::Polyline(line.clone()),
        ));
        let last = line.len() - 1;
        for (end, next) in [(line[0], line[1]), (line[last], line[last - 1])] {
            let d = [next[0] - end[0], next[1] - end[1]];
            let l = d[0].hypot(d[1]);
            let k = END_MM.min(l) / l;
            out.push(item(
                s.id,
                level.id,
                "section_marker",
                Shape::Polyline(vec![end, [end[0] + d[0] * k, end[1] + d[1] * k]]),
            ));
            // Flèche : du bout de la ligne vers le côté regardé.
            let tip = [end[0] + n[0] * ARROW_MM, end[1] + n[1] * ARROW_MM];
            let r = [-n[1], n[0]];
            let head = |side: f64| -> Point {
                [
                    tip[0] - n[0] * 0.3 * ARROW_MM + r[0] * side * 0.15 * ARROW_MM,
                    tip[1] - n[1] * 0.3 * ARROW_MM + r[1] * side * 0.15 * ARROW_MM,
                ]
            };
            out.push(item(
                s.id,
                level.id,
                "section_marker",
                Shape::Polyline(vec![end, tip]),
            ));
            out.push(item(
                s.id,
                level.id,
                "section_marker",
                Shape::Polyline(vec![head(1.0), tip, head(-1.0)]),
            ));
            // Nom au-delà de la pointe, centré, toujours horizontal.
            let c = [
                tip[0] + n[0] * 0.9 * NAME_MM,
                tip[1] + n[1] * 0.9 * NAME_MM - NAME_MM / 2.0,
            ];
            for st in text::strokes(&s.name, c, NAME_MM, Align::Center) {
                out.push(item(s.id, level.id, "text", Shape::Polyline(st)));
            }
            out.push(text::anchor_item(
                level.id,
                s.id,
                &s.name,
                text::anchor_points(&s.name, c, NAME_MM, Align::Center),
            ));
        }
    }
    out
}
