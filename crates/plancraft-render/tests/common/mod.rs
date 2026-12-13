//! Scènes d'essai : murs droits à couches, symboles, sur un ou deux niveaux.
#![allow(dead_code)]

use plancraft_model::ProjectId;
use plancraft_render::{Item, Layer, Point, Scene, Shape};

pub fn id(n: u128) -> ProjectId {
    ProjectId::from_u128(n)
}

/// Mur droit de `a` à `b`, couches `(matériau, épaisseur)` de gauche à droite de l'axe.
pub fn wall(n: u128, level: ProjectId, a: Point, b: Point, layers: &[(&str, f64)]) -> Item {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = (dx * dx + dy * dy).sqrt();
    let (nx, ny) = (-dy / len, dx / len);
    let total: f64 = layers.iter().map(|l| l.1).sum();
    let off = |p: Point, d: f64| [p[0] + nx * d, p[1] + ny * d];
    let mut d = total / 2.0;
    let mut out = Vec::new();
    for (m, t) in layers {
        let d2 = d - t;
        out.push(Layer {
            polygon: vec![off(a, d), off(b, d), off(b, d2), off(a, d2)],
            material: (*m).to_owned(),
        });
        d = d2;
    }
    Item {
        text: None,
        object_id: id(n),
        level_id: level,
        category: "wall".into(),
        shape: Shape::Polygon(vec![
            off(a, total / 2.0),
            off(b, total / 2.0),
            off(b, -total / 2.0),
            off(a, -total / 2.0),
        ]),
        layers: out,
        stroke: true,
        version: 1,
    }
}

/// Symbole électrique (prise) : cercle approché et trait.
pub fn socket(n: u128, level: ProjectId, c: Point) -> Item {
    let r = 120.0;
    let mut pts: Vec<Point> = (0..=24)
        .map(|i| {
            let a = i as f64 / 24.0 * std::f64::consts::TAU;
            [c[0] + r * a.cos(), c[1] + r * a.sin()]
        })
        .collect();
    pts.push([c[0], c[1] - r - 150.0]);
    Item {
        text: None,
        object_id: id(n),
        level_id: level,
        category: "electrical".into(),
        shape: Shape::Polyline(pts),
        layers: vec![],
        stroke: true,
        version: 1,
    }
}

/// Pièce de 4 × 3 m en murs de 200 (parpaing 150 + isolant 50), une prise, au niveau `rdc` ;
/// un mur au niveau `etage`.
pub fn house(rdc: ProjectId, etage: ProjectId) -> Scene {
    let l = [("masonry", 150.0), ("insulation", 50.0)];
    Scene {
        items: vec![
            wall(1, rdc, [0.0, 0.0], [4000.0, 0.0], &l),
            wall(2, rdc, [4000.0, 0.0], [4000.0, 3000.0], &l),
            wall(3, rdc, [4000.0, 3000.0], [0.0, 3000.0], &l),
            wall(4, rdc, [0.0, 3000.0], [0.0, 0.0], &l),
            socket(5, rdc, [2000.0, 600.0]),
            wall(
                6,
                etage,
                [-500.0, 1500.0],
                [4500.0, 1500.0],
                &[("concrete", 200.0)],
            ),
        ],
        ..Default::default()
    }
}
