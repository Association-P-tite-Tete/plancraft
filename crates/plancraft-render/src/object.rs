//! Objets de bibliothèque en plan (S14.4/REQ-04) : contours des volumes du modèle et traits
//! propres de son symbole, à l'échelle de l'objet posé, tournés et placés sur le niveau. La
//! catégorie est celle du calque de l'objet (`furniture` ou `plumbing`).

use plancraft_commands::{library, object};
use plancraft_model::{Level, PlacedObject};

use crate::model::fingerprint;
use crate::scene::{Item, Point, Shape};

/// Traits du symbole d'un objet, en mm du niveau ; vide si son modèle est introuvable.
pub fn strokes(o: &PlacedObject) -> Vec<Vec<Point>> {
    let Some(item) = object::item_of(o) else {
        return Vec::new();
    };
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
