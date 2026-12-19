//! Meubles de cuisine en plan (S10.1) : contour de l'emprise ; meubles hauts en tireté
//! (catégorie `cabinet_wall`), les autres en trait continu (`cabinet`) ; une colonne porte en
//! plus ses deux diagonales, un fileur un trait de façade.
//!
//! Plans de travail (S10.2) : contour et découpes (catégorie `worktop`), joints en tireté
//! (`worktop_joint`), crédence le long des murs (`worktop`). Un évier porte en plus le contour de
//! sa cuve, une plaque ses quatre foyers.
//!
//! Électroménager (S10.3) hors plan de travail : contour (catégorie `appliance`, en tireté
//! `appliance_wall` pour un appareil en hauteur) et repère du type (diagonale du froid, croix du
//! lave-vaisselle, cadre intérieur du four et du micro-ondes). Plaque et évier posés sur un plan
//! sont dessinés par leur découpe.

use plancraft_commands::{appliance, kitchen, worktop};
use plancraft_model::{ApplianceKind, CabinetKind, CutoutKind, Level, WallType};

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

/// Cercle de `n` segments.
fn circle(c: Point, r: f64, n: usize) -> Vec<Point> {
    (0..=n)
        .map(|k| {
            let a = std::f64::consts::TAU * k as f64 / n as f64;
            [c[0] + r * a.cos(), c[1] + r * a.sin()]
        })
        .collect()
}

fn closed(ring: &[Point]) -> Vec<Point> {
    let mut v = ring.to_vec();
    if let Some(f) = ring.first() {
        v.push(*f);
    }
    v
}

/// Traits des plans de travail d'un niveau : `(id, catégorie, trait)`.
pub fn worktop_strokes(
    level: &Level,
    types: &[WallType],
) -> Vec<(plancraft_model::ProjectId, &'static str, Vec<Point>)> {
    let mut out = Vec::new();
    for w in &level.worktops {
        let g = worktop::geometry(level, types, w);
        for ring in &g.outline {
            out.push((w.id, "worktop", closed(ring)));
        }
        for j in &g.joints {
            out.push((w.id, "worktop_joint", vec![j.from, j.to]));
        }
        for (c, rect) in w.cutouts.iter().zip(&g.cutouts) {
            out.push((w.id, "worktop", closed(rect)));
            let at = |x: f64, y: f64| {
                let up = [
                    -c.rotation_deg.to_radians().sin(),
                    c.rotation_deg.to_radians().cos(),
                ];
                let right = [up[1], -up[0]];
                [
                    c.center[0] + right[0] * x + up[0] * y,
                    c.center[1] + right[1] * x + up[1] * y,
                ]
            };
            let (hw, hd) = (c.width / 2.0, c.depth / 2.0);
            match c.kind {
                CutoutKind::Sink => {
                    // Cuve : contour en retrait de 40 mm.
                    let k = 40.0_f64.min(hw / 3.0).min(hd / 3.0);
                    let r = [
                        at(-hw + k, -hd + k),
                        at(hw - k, -hd + k),
                        at(hw - k, hd - k),
                        at(-hw + k, hd - k),
                    ];
                    out.push((w.id, "worktop", closed(&r)));
                }
                CutoutKind::Hob => {
                    let r = (hw.min(hd) / 2.0) * 0.7;
                    for (x, y) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
                        out.push((w.id, "worktop", circle(at(x * hw, y * hd), r, 24)));
                    }
                }
                CutoutKind::Other => {}
            }
        }
        for panel in &g.backsplash {
            out.push((w.id, "worktop", closed(panel)));
        }
    }
    out
}

/// Éléments de scène des plans de travail d'un niveau.
pub fn worktop_items(level: &Level, types: &[WallType]) -> Vec<Item> {
    worktop_strokes(level, types)
        .into_iter()
        .map(|(id, category, stroke)| Item {
            text: None,
            object_id: id,
            level_id: level.id,
            category: category.into(),
            version: fingerprint(&stroke),
            shape: Shape::Polyline(stroke),
            layers: Vec::new(),
            stroke: true,
        })
        .collect()
}

/// Traits d'un appareil (hors plan de travail), en mm du niveau.
pub fn appliance_strokes(a: &plancraft_model::Appliance) -> Vec<Vec<Point>> {
    let f = appliance::footprint(a);
    let mut out = vec![vec![f[0], f[1], f[2], f[3], f[0]]];
    match a.kind {
        ApplianceKind::Fridge | ApplianceKind::Freezer => out.push(vec![f[0], f[2]]),
        ApplianceKind::Dishwasher | ApplianceKind::Hood => {
            out.push(vec![f[0], f[2]]);
            out.push(vec![f[1], f[3]]);
        }
        ApplianceKind::Oven | ApplianceKind::Microwave => {
            let (w, d) = (a.width / 2.0, a.depth / 2.0);
            let k = 40.0_f64.min(w / 3.0).min(d / 3.0);
            let r = [
                [-w + k, -d + k],
                [w - k, -d + k],
                [w - k, d - k],
                [-w + k, d - k],
            ]
            .map(|q| appliance::to_level_a(a, q));
            out.push(closed(&r));
        }
        ApplianceKind::Hob | ApplianceKind::Sink => {
            let r = (a.width.min(a.depth) / 4.0) * 0.7;
            out.push(circle(a.point, r, 24));
        }
    }
    out
}

/// Éléments de scène de l'électroménager d'un niveau (hors plan de travail).
pub fn appliance_items(level: &Level) -> Vec<Item> {
    let mut out = Vec::new();
    for a in level.appliances.iter().filter(|a| a.worktop_id.is_none()) {
        let category = if a.kind == ApplianceKind::Hood || a.elevation >= 1000.0 {
            "appliance_wall"
        } else {
            "appliance"
        };
        for stroke in appliance_strokes(a) {
            out.push(Item {
                text: None,
                object_id: a.id,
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
