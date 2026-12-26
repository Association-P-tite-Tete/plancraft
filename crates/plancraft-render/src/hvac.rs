//! Symboles de chauffage et de ventilation en plan (S19.1/REQ-04) : l'emprise de l'équipement
//! (la zone d'un plancher chauffant), son repère de type au centre (jeu français du catalogue),
//! un cercle pour une bouche d'extraction, une diagonale pour une zone de plancher chauffant.

use plancraft_commands::hvac::{centroid, entry, footprint};
use plancraft_model::{HvacEquipment, HvacKind, Level, Project};

use crate::model::fingerprint;
use crate::scene::{Item, Point, Shape};
use crate::text::{self, Align};

/// Hauteur maximale du repère de type, en mm.
pub const LABEL_MAX_MM: f64 = 150.0;
/// Hauteur minimale du repère de type, en mm.
const LABEL_MIN_MM: f64 = 40.0;

/// Éléments de scène des équipements d'un niveau, catégorie `hvac`.
pub fn items(p: &Project, level: &Level) -> Vec<Item> {
    level
        .hvac
        .iter()
        .flat_map(|e| strokes(p, level, e))
        .zip(std::iter::repeat(level))
        .map(|((id, stroke), level)| Item {
            text: None,
            object_id: id,
            level_id: level.id,
            category: "hvac".into(),
            version: fingerprint(&stroke),
            shape: Shape::Polyline(stroke),
            layers: Vec::new(),
            stroke: true,
        })
        .collect()
}

/// Traits du symbole d'un équipement, en mm du niveau.
pub fn strokes(
    p: &Project,
    level: &Level,
    e: &HvacEquipment,
) -> Vec<(plancraft_model::ProjectId, Vec<Point>)> {
    let foot = footprint(level, &p.wall_types, e);
    let mut out = Vec::new();
    let mut closed = foot.clone();
    if let Some(first) = foot.first() {
        closed.push(*first);
    }
    out.push(closed);
    let c = centroid(&foot);
    // Plus petite dimension de l'emprise : borne le repère.
    let small = e.size[0].min(e.size[1]).max(1.0);
    match e.kind {
        HvacKind::ExtractVent => {
            let r = small * 0.4;
            out.push(
                (0..=36)
                    .map(|i| {
                        let a = f64::from(i) * 10f64.to_radians();
                        [c[0] + r * a.cos(), c[1] + r * a.sin()]
                    })
                    .collect(),
            );
        }
        HvacKind::UnderfloorHeating if foot.len() >= 4 => {
            out.push(vec![foot[0], foot[foot.len() / 2]]);
        }
        _ => {}
    }
    let label = &entry(e.kind).label;
    let h = (small * 0.5).clamp(LABEL_MIN_MM, LABEL_MAX_MM);
    // Au-delà de la largeur de l'emprise, le repère passe devant l'équipement.
    let w = text::width(label, h);
    let at = if e.kind == HvacKind::ExtractVent || w > e.size[0].max(e.size[1]) {
        let (_, up) = plancraft_commands::hvac::frame(level, &p.wall_types, e);
        let off = small.max(e.size[1]) + h;
        [c[0] + up[0] * off, c[1] + up[1] * off - h / 2.0]
    } else {
        [c[0], c[1] - h / 2.0]
    };
    out.extend(text::strokes(label, at, h, Align::Center));
    out.into_iter().map(|s| (e.id, s)).collect()
}
