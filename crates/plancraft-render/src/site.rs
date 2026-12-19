//! Terrain en plan (S20.1) : contour de la parcelle au rez-de-chaussée, flèche nord sur chaque
//! niveau quand le nord est réglé (REQ-06) ; emprises des bâtiments existants importées du
//! cadastre (S20.2/REQ-04), catégorie `site_building`, avec la parcelle.

use plancraft_model::{Level, LevelKind, Project, ProjectId};

use crate::scene::{bbox, Item, Shape};
use crate::text::{strokes, Align};

/// Longueur de la flèche nord : part du plus grand côté du dessin du niveau, bornée, en mm.
const ARROW_SHARE: f64 = 0.08;
const ARROW_MIN: f64 = 1000.0;
const ARROW_MAX: f64 = 4000.0;

/// Niveau qui porte la parcelle : le rez-de-chaussée, à défaut le niveau le plus proche de
/// l'altitude 0.
pub fn parcel_level(p: &Project) -> Option<ProjectId> {
    p.levels
        .iter()
        .find(|l| l.kind == LevelKind::GroundFloor)
        .or_else(|| {
            p.levels
                .iter()
                .min_by(|a, b| a.elevation.abs().total_cmp(&b.elevation.abs()))
        })
        .map(|l| l.id)
}

fn version(points: &[[f64; 2]], salt: u64) -> u64 {
    points.iter().fold(salt, |h, q| {
        h.rotate_left(9) ^ q[0].to_bits() ^ q[1].to_bits().rotate_left(17)
    })
}

/// Éléments du terrain pour `level`, ajoutés après `drawn` (éléments déjà dessinés, tous niveaux
/// confondus) : la flèche nord se place à droite du dessin du niveau, en haut.
pub fn items(p: &Project, level: &Level, drawn: &[Item]) -> Vec<Item> {
    let mut out = Vec::new();
    if let Some(parcel) = &p.site.parcel {
        if parcel_level(p) == Some(level.id) {
            let mut closed = parcel.polygon.clone();
            closed.push(parcel.polygon[0]);
            out.push(Item {
                text: None,
                object_id: parcel.id,
                level_id: level.id,
                category: "parcel".into(),
                version: version(&closed, 0x5a17),
                shape: Shape::Polyline(closed),
                layers: Vec::new(),
                stroke: true,
            });
            for (i, b) in p.site.reference_buildings.iter().enumerate() {
                let mut closed = b.polygon.clone();
                closed.push(b.polygon[0]);
                out.push(Item {
                    text: None,
                    object_id: parcel.id,
                    level_id: level.id,
                    category: "site_building".into(),
                    version: version(&closed, 0xb417 ^ i as u64),
                    shape: Shape::Polyline(closed),
                    layers: Vec::new(),
                    stroke: true,
                });
            }
        }
    }
    let Some(angle) = p.site.north_deg else {
        return out;
    };
    let pts: Vec<&[f64; 2]> = drawn
        .iter()
        .chain(out.iter())
        .filter(|it| it.level_id == level.id)
        .flat_map(|it| it.shape.points().iter())
        .collect();
    let (center, size) = if pts.is_empty() {
        ([0.0, 0.0], ARROW_MIN)
    } else {
        let b = bbox(pts.into_iter());
        let size = (ARROW_SHARE * (b[2] - b[0]).max(b[3] - b[1])).clamp(ARROW_MIN, ARROW_MAX);
        ([b[2] + 1.5 * size, b[3] - size], size)
    };
    let a = plancraft_geom::site::north_arrow(center, size, angle);
    let salt = angle.to_bits();
    let mut push = |shape: Shape| {
        out.push(Item {
            text: None,
            object_id: ProjectId::nil(),
            level_id: level.id,
            category: "north_arrow".into(),
            version: version(shape.points(), salt),
            shape,
            layers: Vec::new(),
            stroke: true,
        })
    };
    push(Shape::Polygon(a.head.clone()));
    push(Shape::Polyline(a.shaft.to_vec()));
    // Lettre N droite, centrée au-delà de la pointe.
    let h = 0.3 * size;
    for s in strokes(
        "N",
        [a.letter_at[0], a.letter_at[1] - h / 2.0],
        h,
        Align::Center,
    ) {
        push(Shape::Polyline(s));
    }
    out
}
