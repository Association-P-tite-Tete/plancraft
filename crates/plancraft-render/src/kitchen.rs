//! Meubles de cuisine en plan (S10.1) : contour de l'emprise ; meubles hauts en tireté
//! (catégorie `cabinet_wall`), les autres en trait continu (`cabinet`) ; une colonne porte en
//! plus ses deux diagonales, un fileur un trait de façade.

use plancraft_commands::kitchen;
use plancraft_model::{CabinetKind, Level};

use crate::model::fingerprint;
use crate::scene::{Item, Point, Shape};

/// Traits d'un meuble, en mm du niveau.
pub fn strokes(c: &plancraft_model::Cabinet) -> Vec<Vec<Point>> {
    let f = kitchen::footprint(c);
    let mut out = vec![vec![f[0], f[1], f[2], f[3], f[0]]];
    match c.kind {
        CabinetKind::Tall => {
            out.push(vec![f[0], f[2]]);
            out.push(vec![f[1], f[3]]);
        }
        CabinetKind::Corner => {
            // Repère d'angle : diagonale du coin arrière gauche.
            let (w, d) = (c.width / 2.0, c.depth / 2.0);
            let k = (c.width.min(c.depth)) / 3.0;
            out.push(vec![
                kitchen::to_level(c, [-w + k, -d]),
                kitchen::to_level(c, [-w, -d + k]),
            ]);
        }
        _ => {}
    }
    out
}

/// Éléments de scène des meubles d'un niveau.
pub fn items(level: &Level) -> Vec<Item> {
    let mut out = Vec::new();
    for c in &level.cabinets {
        let category = if c.kind == CabinetKind::Wall || c.elevation > 0.0 {
            "cabinet_wall"
        } else {
            "cabinet"
        };
        for stroke in strokes(c) {
            out.push(Item {
                text: None,
                object_id: c.id,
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
