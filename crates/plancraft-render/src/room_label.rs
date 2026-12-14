//! Étiquettes de pièces dans le rendu (S05.3) : lignes de texte à la police à traits, centrées
//! sur le point de l'étiquette, cadre facultatif.
//!
//! La taille est donnée en mm papier : multipliée par le dénominateur de l'échelle de la vue,
//! elle donne la même hauteur imprimée au 1:50 comme au 1:100 (REQ-09).

use plancraft_commands::room_label::{labels, style, RoomLabel};
use plancraft_model::{Project, ProjectId, RoomLabelFont, RoomLabelStyle};

use crate::scene::{Item, Point, Shape};
use crate::text::{self, Align};

/// Interligne, en hauteurs de capitale.
pub const LINE_PITCH: f64 = 1.6;
/// Marge entre le texte et le cadre, en hauteurs de capitale.
const FRAME_MARGIN: f64 = 0.6;
/// Décalage du second tracé de la police grasse, en hauteurs de capitale.
const BOLD_OFFSET: f64 = 0.08;
/// Catégorie de style des étiquettes.
pub const CATEGORY: &str = "text";

fn item(level: ProjectId, room: ProjectId, shape: Shape) -> Item {
    Item {
        text: None,
        object_id: room,
        level_id: level,
        category: CATEGORY.into(),
        version: crate::model::fingerprint(shape.points()),
        shape,
        layers: Vec::new(),
        stroke: true,
    }
}

/// Éléments de scène d'une étiquette, à l'échelle `1:scale`.
pub fn label_items(label: &RoomLabel, style: &RoomLabelStyle, scale: u32) -> Vec<Item> {
    let h = style.size_mm * f64::from(scale.max(1));
    let pitch = LINE_PITCH * h;
    let n = label.lines.len();
    if n == 0 {
        return Vec::new();
    }
    let [cx, cy] = label.point;
    // Bloc centré : du haut de la première capitale au pied de la dernière ligne.
    let total = h + (n - 1) as f64 * pitch;
    let top = cy + total / 2.0;
    let mut out = Vec::new();
    let mut width: f64 = 0.0;
    for (i, line) in label.lines.iter().enumerate() {
        let base = top - h - i as f64 * pitch;
        width = width.max(text::width(line, h));
        let offsets: &[f64] = match style.font {
            RoomLabelFont::Regular => &[0.0],
            RoomLabelFont::Bold => &[0.0, BOLD_OFFSET],
        };
        for dx in offsets {
            for stroke in text::strokes(line, [cx + dx * h, base], h, Align::Center) {
                out.push(item(label.level_id, label.room_id, Shape::Polyline(stroke)));
            }
        }
        out.push(text::anchor_item(
            label.level_id,
            label.room_id,
            line,
            text::anchor_points(line, [cx, base], h, Align::Center),
        ));
    }
    if style.frame {
        let m = FRAME_MARGIN * h;
        let (x0, x1) = (cx - width / 2.0 - m, cx + width / 2.0 + m);
        let (y0, y1) = (top - total - m, top + m);
        let frame: Vec<Point> = vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1], [x0, y0]];
        out.push(item(label.level_id, label.room_id, Shape::Polyline(frame)));
    }
    out
}

/// Étiquettes des pièces de tous les niveaux du projet `p` (déjà réduit aux calques et à la
/// phase de la vue), à l'échelle `1:scale`.
pub fn plan_items(p: &Project, scale: u32) -> Vec<Item> {
    let mut out = Vec::new();
    for level in &p.levels {
        if level.rooms.is_empty() {
            continue;
        }
        let st = style(p, level.id);
        for l in labels(p, level, &st) {
            out.extend(label_items(&l, &st, scale));
        }
    }
    out
}
