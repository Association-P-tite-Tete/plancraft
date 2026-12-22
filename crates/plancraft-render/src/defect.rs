//! Repères des désordres en plan (S21.3) : cercle numéroté (REQ-01) et flèche de la direction de
//! prise de vue (REQ-04), à taille fixe sur le papier. Catégories `defect` (cercle, numéro,
//! tige) et `defect_mark` (pointe pleine), calque PDF « Désordres ».

use plancraft_model::Project;

use crate::scene::{Item, Point, Shape};
use crate::text::{self, Align};

/// Catégorie du cercle, du numéro et de la tige de la flèche.
pub const CATEGORY: &str = "defect";
/// Catégorie de la pointe de la flèche.
pub const MARK: &str = "defect_mark";
/// Rayon du cercle, en mm papier.
pub const RADIUS_MM: f64 = 2.5;
/// Longueur de la flèche au-delà du cercle, en mm papier.
const ARROW_MM: f64 = 6.0;
/// Pointe de la flèche : longueur et demi-largeur, en mm papier.
const HEAD_MM: [f64; 2] = [2.0, 1.0];
/// Segments du cercle.
const SEGMENTS: usize = 32;

fn item(d: &plancraft_model::Defect, category: &str, shape: Shape) -> Item {
    Item {
        text: None,
        object_id: d.id,
        level_id: d.level_id,
        category: category.into(),
        version: crate::model::fingerprint(shape.points()) ^ u64::from(d.number),
        shape,
        layers: Vec::new(),
        stroke: true,
    }
}

/// Éléments des désordres du projet, à l'échelle `1:scale`.
pub fn plan_items(p: &Project, scale: u32) -> Vec<Item> {
    let k = f64::from(scale.max(1));
    let mut out = Vec::new();
    for d in &p.defects {
        let [cx, cy] = d.position;
        let r = RADIUS_MM * k;
        // Flèche d'abord : le cercle blanc la recouvre au centre.
        if let Some(deg) = d.view_dir_deg {
            let (s, c) = deg.to_radians().sin_cos();
            let at = |t: f64, n: f64| -> Point { [cx + c * t - s * n, cy + s * t + c * n] };
            let tip = r + ARROW_MM * k;
            let base = tip - HEAD_MM[0] * k;
            out.push(item(
                d,
                CATEGORY,
                Shape::Polyline(vec![at(r, 0.0), at(base, 0.0)]),
            ));
            out.push(item(
                d,
                MARK,
                Shape::Polygon(vec![
                    at(tip, 0.0),
                    at(base, HEAD_MM[1] * k),
                    at(base, -HEAD_MM[1] * k),
                ]),
            ));
        }
        let circle: Vec<Point> = (0..SEGMENTS)
            .map(|i| {
                let a = std::f64::consts::TAU * i as f64 / SEGMENTS as f64;
                [cx + r * a.cos(), cy + r * a.sin()]
            })
            .collect();
        out.push(item(d, CATEGORY, Shape::Polygon(circle)));
        let label = d.number.to_string();
        let h = 2.0 * k;
        let at = [cx, cy - h / 2.0];
        for stroke in text::strokes(&label, at, h, Align::Center) {
            out.push(item(d, CATEGORY, Shape::Polyline(stroke)));
        }
        out.push(text::anchor_item(
            d.level_id,
            d.id,
            &label,
            text::anchor_points(&label, at, h, Align::Center),
        ));
    }
    out
}
