//! Vue « Métrés » (S17.2/REQ-08) : formes de métré dessinées sur le plan, surfaces en aplat et
//! longueurs en trait épais, avec leur nom et leur quantité.
//!
//! Les aplats passent sous les murs (juste après les fonds de pièces), les longueurs et les
//! textes par-dessus tout le reste. Les autres vues ne montrent pas les formes de métré.

use plancraft_model::{Project, ProjectId, TakeoffShape};

use crate::scene::{base_category, Item, Scene, Shape};
use crate::text::{self, Align};

/// Identifiant du style de la vue Métrés.
pub const STYLE: &str = "takeoff";
/// Catégorie des surfaces.
pub const AREA: &str = "takeoff_area";
/// Catégorie des longueurs.
pub const LENGTH: &str = "takeoff_length";
/// Catégorie des textes (nom et quantité).
pub const LABEL: &str = "takeoff_label";
/// Hauteur du texte, en mm papier.
pub const LABEL_MM: f64 = 2.5;

fn item(level: ProjectId, object: ProjectId, category: &str, shape: Shape) -> Item {
    Item {
        text: None,
        object_id: object,
        level_id: level,
        category: category.into(),
        version: crate::model::fingerprint(shape.points()),
        shape,
        layers: Vec::new(),
        stroke: true,
    }
}

/// Tracé d'une forme : polygone d'une surface, polyligne d'une longueur.
pub fn shape_item(level: ProjectId, sh: &TakeoffShape) -> Item {
    if sh.closed {
        item(level, sh.id, AREA, Shape::Polygon(sh.points.clone()))
    } else {
        item(level, sh.id, LENGTH, Shape::Polyline(sh.points.clone()))
    }
}

/// Texte d'une forme, centré sur son point représentatif, à l'échelle `1:scale`.
pub fn label_items(p: &Project, level: ProjectId, sh: &TakeoffShape, scale: u32) -> Vec<Item> {
    let h = LABEL_MM * f64::from(scale.max(1));
    let content =
        plancraft_commands::takeoff_shape::label(sh, &plancraft_commands::notes::language(p));
    let [x, y] = plancraft_commands::takeoff_shape::anchor(sh);
    // Une longueur : texte au-dessus du trait ; une surface : centré.
    let base = if sh.closed { y - h / 2.0 } else { y + h / 2.0 };
    let mut out: Vec<Item> = text::strokes(&content, [x, base], h, Align::Center)
        .into_iter()
        .map(|s| item(level, sh.id, LABEL, Shape::Polyline(s)))
        .collect();
    out.push(text::anchor_item(
        level,
        sh.id,
        &content,
        text::anchor_points(&content, [x, base], h, Align::Center),
    ));
    out
}

/// Ajoute à la scène d'une vue plan les formes de métré des niveaux de `p`, à l'échelle
/// `1:scale` : aplats après le dernier fond de pièce, traits et textes à la fin.
pub fn apply(scene: &mut Scene, p: &Project, scale: u32) {
    let mut areas = Vec::new();
    let mut on_top = Vec::new();
    for level in &p.levels {
        for sh in &level.takeoff_shapes {
            let it = shape_item(level.id, sh);
            if sh.closed {
                areas.push(it);
            } else {
                on_top.push(it);
            }
            on_top.extend(label_items(p, level.id, sh, scale));
        }
    }
    let at = scene
        .items
        .iter()
        .rposition(|it| base_category(&it.category).starts_with("room"))
        .map_or(0, |i| i + 1);
    scene.items.splice(at..at, areas);
    scene.items.extend(on_top);
}
