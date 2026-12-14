//! Vue « Lots » (S05.5/REQ-10) : chaque pièce teintée de la couleur de son lot, légende des
//! lots.
//!
//! La vue habille sans toucher aux pièces (INV-2) : comme les vues de phase, elle donne aux fonds
//! de pièces une catégorie suffixée (`room@lot-<id>`) et l'apparence de ce suffixe (aplat clair de
//! la couleur du lot). Les pièces sans lot gardent le fond du style.

use plancraft_commands::view::Dash;
use plancraft_model::{PhaseHatch, Project, ProjectId};

use crate::scene::{base_category, Item, PhaseLook, Point, Scene, Shape};
use crate::text::{self, Align};

/// Identifiant du style de la vue Lots.
pub const STYLE: &str = "lots";

/// Suffixe de catégorie des pièces d'un lot.
fn key(lot: ProjectId) -> String {
    format!("lot-{lot}")
}

/// Apparence d'un lot : aplat clair de sa couleur, trait plein.
fn look(p: &Project, lot: &plancraft_model::Lot) -> PhaseLook {
    let color = plancraft_commands::lot::color(p, lot);
    PhaseLook {
        color: plancraft_commands::phase::parse_color(&color).unwrap_or([0, 0, 0, 255]),
        dash: Dash::Solid,
        hatch: PhaseHatch::Solid,
    }
}

/// Empreinte d'une couleur : un lot recoloré refait le pavage.
fn color_fingerprint(c: [u8; 4]) -> u64 {
    u64::from(u32::from_le_bytes(c))
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .max(1)
}

/// Teinte les fonds de pièces de la scène `scene`, tirée du projet `p`, selon leur lot.
pub fn apply(scene: &mut Scene, p: &Project) {
    let lot_of: std::collections::BTreeMap<ProjectId, ProjectId> = p
        .levels
        .iter()
        .flat_map(|l| &l.rooms)
        .filter_map(|r| Some((r.id, r.lot_id?)))
        .collect();
    for lot in &p.lots {
        scene.phase_looks.insert(key(lot.id), look(p, lot));
    }
    for item in &mut scene.items {
        if base_category(&item.category) != "room" {
            continue;
        }
        let Some(lot) = lot_of.get(&item.object_id) else {
            continue;
        };
        let Some(l) = scene.phase_looks.get(&key(*lot)) else {
            continue;
        };
        item.version ^= color_fingerprint(l.color);
        item.category = format!("room@{}", key(*lot));
    }
}

/// Légende des lots : titre, puis pour chaque lot une pastille de sa couleur, son numéro et son
/// nom, dans la langue du projet. Coin haut gauche `at`, tailles en mm papier multipliées par
/// `scale`.
pub fn legend(p: &Project, at: Point, scale: f64, level: ProjectId) -> Scene {
    let h = 2.5 * scale;
    let row = 7.0 * scale;
    let swatch = [12.0 * scale, 5.0 * scale];
    let tr =
        |key: &str| plancraft_commands::i18n::translate(&p.language, key, &serde_json::Map::new());
    let mut scene = Scene::default();
    let text_item = |s: &str, at: Point, items: &mut Vec<Item>| {
        for stroke in text::strokes(s, at, h, Align::Left) {
            items.push(Item {
                text: None,
                object_id: ProjectId::nil(),
                level_id: level,
                category: "text".into(),
                version: crate::model::fingerprint(&stroke),
                shape: Shape::Polyline(stroke),
                layers: Vec::new(),
                stroke: true,
            });
        }
        items.push(text::anchor_item(
            level,
            ProjectId::nil(),
            s,
            text::anchor_points(s, at, h, Align::Left),
        ));
    };
    text_item(
        &tr("legend-lots-title"),
        [at[0], at[1] - h],
        &mut scene.items,
    );
    for (i, lot) in p.lots.iter().enumerate() {
        let top = at[1] - 2.0 * h - i as f64 * row;
        let rect = vec![
            [at[0], top - swatch[1]],
            [at[0] + swatch[0], top - swatch[1]],
            [at[0] + swatch[0], top],
            [at[0], top],
        ];
        let l = look(p, lot);
        scene.phase_looks.insert(key(lot.id), l);
        scene.items.push(Item {
            text: None,
            object_id: lot.id,
            level_id: level,
            category: format!("room@{}", key(lot.id)),
            version: crate::model::fingerprint(&rect) ^ color_fingerprint(l.color),
            shape: Shape::Polygon(rect),
            layers: Vec::new(),
            stroke: true,
        });
        let label = match &lot.name {
            Some(n) => format!("{} {}", lot.number, n),
            None => format!(
                "{} {}",
                lot.number,
                tr(&format!("lot-kind-{}", lot.kind.as_str().replace('_', "-")))
            ),
        };
        text_item(
            &label,
            [
                at[0] + swatch[0] + 2.0 * scale,
                top - swatch[1] + (swatch[1] - h) / 2.0,
            ],
            &mut scene.items,
        );
    }
    scene
}
