//! Objets de bibliothèque en plan (S14.4/REQ-04) : contours des volumes du modèle et traits
//! propres de son symbole, à l'échelle de l'objet posé, tournés et placés sur le niveau. La
//! catégorie est celle du calque de l'objet (`furniture` ou `plumbing`). Un appareil sanitaire
//! (S09.1) porte en plus ses points de raccordement : cercle pour l'eau froide, cercle barré
//! pour l'eau chaude, carré pour l'évacuation.

use plancraft_commands::plumbing::{self, ConnectionKind};
use plancraft_commands::{library, object};
use plancraft_model::{Level, PlacedObject};

use crate::model::fingerprint;
use crate::scene::{Item, Point, Shape};

/// Traits du symbole d'un objet, en mm du niveau ; vide si son modèle est introuvable.
pub fn strokes(o: &PlacedObject) -> Vec<Vec<Point>> {
    let Some(item) = object::item_of(o) else {
        return Vec::new();
    };
    // Objet importé (S12.5/REQ-08) : son contour vu de dessus, à l'échelle de l'objet posé.
    if let Some(e) = plancraft_commands::imported::entry(&item.id) {
        let k = library::scale(item, o.size);
        let mut line: Vec<Point> = e
            .outline
            .iter()
            .map(|q| object::to_level(o, [q[0] * k[0], q[1] * k[1]]))
            .collect();
        if let Some(first) = line.first().copied() {
            line.push(first);
        }
        return vec![line];
    }
    let Some(model) = library::model(&item.id) else {
        return Vec::new();
    };
    let k = library::scale(item, o.size);
    let mut out: Vec<Vec<Point>> = library::symbol_outline(&model, k)
        .into_iter()
        .map(|line| line.into_iter().map(|q| object::to_level(o, q)).collect())
        .collect();
    let (extra, _) = crate::elec::primitive_strokes(&model.symbol, |q| {
        object::to_level(o, [q[0] * k[0], q[1] * k[1]])
    });
    out.extend(extra);
    out.extend(connection_marks(o));
    out
}

/// Rayon des repères de raccordement, en mm.
pub const CONNECTION_MARK_MM: f64 = 30.0;

/// Repères des raccordements d'un appareil sanitaire (S09.1/REQ-03), gardés dans l'emprise de
/// l'appareil (un raccordement au dos a son repère juste devant le dos).
pub fn connection_marks(o: &PlacedObject) -> Vec<Vec<Point>> {
    let r = CONNECTION_MARK_MM;
    let (w, d) = (
        (o.size[0] / 2.0 - r).max(0.0),
        (o.size[1] / 2.0 - r).max(0.0),
    );
    let mut out = Vec::new();
    for (kind, q, _) in plumbing::local_connections(o) {
        let c = [q[0].clamp(-w, w), q[1].clamp(-d, d)];
        let at = |dx: f64, dy: f64| object::to_level(o, [c[0] + dx, c[1] + dy]);
        match kind {
            ConnectionKind::Waste => {
                out.push(vec![at(-r, -r), at(r, -r), at(r, r), at(-r, r), at(-r, -r)])
            }
            kind => {
                out.push(
                    (0..=24)
                        .map(|i| {
                            let a = std::f64::consts::TAU * i as f64 / 24.0;
                            at(r * a.cos(), r * a.sin())
                        })
                        .collect(),
                );
                if kind == ConnectionKind::Hot {
                    out.push(vec![at(-r, -r), at(r, r)]);
                }
            }
        }
    }
    out
}

/// Éléments de scène des objets d'un niveau.
pub fn items(level: &Level) -> Vec<Item> {
    let mut out = Vec::new();
    for o in &level.objects {
        let category = object::item_of(o).map_or("furniture", |i| i.layer.kind());
        for stroke in strokes(o) {
            out.push(Item {
                text: None,
                object_id: o.id,
                level_id: level.id,
                category: category.into(),
                version: fingerprint(&stroke),
                shape: Shape::Polyline(stroke),
                layers: Vec::new(),
                stroke: true,
            });
        }
    }
    out
}
