//! Textes, repères fléchés et légendes dans le rendu (S07.3) : police à traits, tailles en mm
//! papier multipliées par l'échelle de la vue (REQ-02), repères de texte pour le PDF et le SVG
//! (texte sélectionnable). Catégories `annotation` (traits) et `annotation_mark` (pointes de
//! flèche pleines), calque « Annotations » des exports.

use plancraft_commands::notes::{leader_tip, legend_entries, resolve_text, LegendEntry};
use plancraft_model::{
    LayerCategory, LeaderAnnotation, Legend, Project, ProjectId, TextAlign, TextAnnotation,
};

use crate::scene::{Item, Point, Shape};
use crate::text::{self, Align};

/// Catégorie des traits des annotations.
pub const CATEGORY: &str = "annotation";
/// Catégorie des pointes de flèche (remplies).
pub const MARK: &str = "annotation_mark";
/// Interligne, en hauteurs de capitale.
pub const LINE_PITCH: f64 = 1.6;
/// Longueur de la pointe d'un repère, en hauteurs de capitale.
pub const ARROW: f64 = 1.0;
/// Demi-largeur de la pointe d'un repère, en hauteurs de capitale.
const ARROW_HALF: f64 = 0.3;
/// Écart entre le bout du trait d'un repère et son texte, en hauteurs de capitale.
const LEADER_GAP: f64 = 0.5;
/// Hauteur d'une ligne de légende, en hauteurs de capitale.
pub const LEGEND_ROW: f64 = 2.4;
/// Côté de la case d'un symbole de légende, en hauteurs de capitale.
const LEGEND_SYMBOL: f64 = 1.8;
/// Marge intérieure du cadre d'une légende, en hauteurs de capitale.
const LEGEND_MARGIN: f64 = 0.8;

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

fn rotate(p: Point, origin: Point, angle_deg: f64) -> Point {
    let (s, c) = angle_deg.to_radians().sin_cos();
    [
        origin[0] + p[0] * c - p[1] * s,
        origin[1] + p[0] * s + p[1] * c,
    ]
}

/// Lignes de texte posées : première ligne de base passant par `at`, lignes suivantes vers le
/// bas, chacune alignée sur `at`, le tout tourné de `angle_deg` autour de `at`.
fn lines(
    out: &mut Vec<Item>,
    (level, object): (ProjectId, ProjectId),
    content: &str,
    at: Point,
    h: f64,
    align: Align,
    angle_deg: f64,
) {
    for (i, line) in content.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let w = text::width(line, h);
        let x0 = match align {
            Align::Left => 0.0,
            Align::Center => -w / 2.0,
            Align::Right => -w,
        };
        let y = -(i as f64) * LINE_PITCH * h;
        let anchor: Vec<Point> = [[x0, y], [x0 + w, y], [x0, y + h]]
            .into_iter()
            .map(|q| rotate(q, at, angle_deg))
            .collect();
        for s in text::placed_strokes(line, &anchor) {
            out.push(item(level, object, CATEGORY, Shape::Polyline(s)));
        }
        out.push(text::anchor_item(level, object, line, anchor));
    }
}

/// Éléments d'un texte libre, hauteur `h` en mm de la vue.
pub fn text_items(p: &Project, key: ProjectId, t: &TextAnnotation, scale: u32) -> Vec<Item> {
    let h = t.size_mm * f64::from(scale.max(1));
    let align = match t.align {
        TextAlign::Left => Align::Left,
        TextAlign::Center => Align::Center,
        TextAlign::Right => Align::Right,
    };
    let mut out = Vec::new();
    let content = resolve_text(p, key, &t.text);
    lines(
        &mut out,
        (key, t.id),
        &content,
        t.point,
        h,
        align,
        t.rotation_deg,
    );
    out
}

/// Éléments d'un repère : trait du texte à la pointe, pointe pleine sur le point visé (qui suit
/// l'objet visé, REQ-04), texte au bout du trait du côté opposé à la pointe.
pub fn leader_items(p: &Project, key: ProjectId, l: &LeaderAnnotation, scale: u32) -> Vec<Item> {
    let h = l.size_mm * f64::from(scale.max(1));
    let tip = leader_tip(p, &l.target);
    let from = l.text_point;
    let mut out = Vec::new();
    let (dx, dy) = (tip[0] - from[0], tip[1] - from[1]);
    let len = dx.hypot(dy);
    if len > 0.0 {
        let u = [dx / len, dy / len];
        let n = [-u[1], u[0]];
        let a = (ARROW * h).min(len);
        let base = [tip[0] - u[0] * a, tip[1] - u[1] * a];
        let half = ARROW_HALF * h;
        out.push(item(key, l.id, CATEGORY, Shape::Polyline(vec![from, base])));
        out.push(item(
            key,
            l.id,
            MARK,
            Shape::Polygon(vec![
                tip,
                [base[0] + n[0] * half, base[1] + n[1] * half],
                [base[0] - n[0] * half, base[1] - n[1] * half],
            ]),
        ));
    }
    // Texte du côté opposé à la pointe, première ligne centrée verticalement sur le bout.
    let left = tip[0] <= from[0];
    let gap = LEADER_GAP * h;
    let at = [
        if left { from[0] + gap } else { from[0] - gap },
        from[1] - h / 2.0,
    ];
    let content = resolve_text(p, key, &l.text);
    lines(
        &mut out,
        (key, l.id),
        &content,
        at,
        h,
        if left { Align::Left } else { Align::Right },
        0.0,
    );
    out
}

/// Symbole d'une entrée de légende, ramené dans une case de côté `side` centrée sur `center`.
fn legend_symbol(p: &Project, e: &LegendEntry, center: Point, side: f64) -> Vec<Vec<Point>> {
    if e.category == "materials" {
        return Vec::new();
    }
    if e.category == "plumbing" {
        let h = side / 2.0;
        return vec![vec![[center[0] - h, center[1]], [center[0] + h, center[1]]]];
    }
    let Ok(kind) = serde_json::from_value(serde_json::Value::String(e.symbol.clone())) else {
        return Vec::new();
    };
    let prims = plancraft_commands::elec::symbol(&plancraft_commands::elec::convention(p), kind);
    let (strokes, _) = crate::elec::primitive_strokes(prims, |q| q);
    let pts = strokes.iter().flatten();
    let b = crate::scene::bbox(pts);
    let (w, hh) = (b[2] - b[0], b[3] - b[1]);
    if !(w.is_finite() && hh.is_finite()) || strokes.is_empty() {
        return Vec::new();
    }
    let k = side / w.max(hh).max(1e-9);
    let mid = [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0];
    strokes
        .into_iter()
        .map(|s| {
            s.into_iter()
                .map(|q| {
                    [
                        center[0] + (q[0] - mid[0]) * k,
                        center[1] + (q[1] - mid[1]) * k,
                    ]
                })
                .collect()
        })
        .collect()
}

/// Catégorie du symbole d'une entrée : la couleur de la légende est celle du dessin. Sur une
/// feuille (`sheet`), la catégorie nomme le style du plan de ce métier.
fn legend_category(e: &LegendEntry, sheet: bool) -> String {
    let (style, category) = if e.category == "plumbing" {
        ("plomberie", format!("pipe_{}", e.symbol))
    } else {
        let kind = serde_json::from_value(serde_json::Value::String(e.symbol.clone()));
        let family = kind.map_or("electrical", crate::elec::family);
        ("electricite", family.to_owned())
    };
    if sheet {
        format!("{style}/{category}")
    } else {
        category
    }
}

/// Éléments d'une légende : titre, une ligne par type de symbole présent (symbole, libellé,
/// nombre si demandé, REQ-05 à REQ-07), cadre. Rien quand la vue n'a aucun symbole.
pub fn legend_items(p: &Project, key: ProjectId, g: &Legend, scale: u32) -> Vec<Item> {
    let entries = legend_entries(p, key, g);
    let mut out = Vec::new();
    if entries.is_empty() {
        return out;
    }
    let sheet = p.sheets.iter().any(|s| s.id == key);
    let h = g.size_mm * f64::from(scale.max(1));
    let m = LEGEND_MARGIN * h;
    let [x, top] = g.point;
    let title = plancraft_commands::i18n::translate(
        &plancraft_commands::notes::language(p),
        "legend-title",
        &serde_json::Map::new(),
    );
    let x_text = x + m + (LEGEND_SYMBOL + 0.8) * h;
    let label_w = entries
        .iter()
        .map(|e| text::width(&e.label, h))
        .fold(text::width(&title, h) - (x_text - x - m), f64::max);
    let x_count = x_text + label_w + 1.5 * h;
    let count_w = entries
        .iter()
        .map(|e| text::width(&e.count.to_string(), h))
        .fold(0.0, f64::max);
    let right = if g.count {
        x_count + count_w + m
    } else {
        x_text + label_w + m
    };
    lines(
        &mut out,
        (key, g.id),
        &title,
        [x + m, top - m - h],
        h,
        Align::Left,
        0.0,
    );
    let mut y = top - m - h - 0.6 * h;
    for e in &entries {
        let center = [x + m + LEGEND_SYMBOL * h / 2.0, y - LEGEND_ROW * h / 2.0];
        // Parement : case pleine de sa couleur, cernée.
        if let Some(color) = &e.color {
            let (w, hh) = (LEGEND_SYMBOL * h / 2.0, LEGEND_SYMBOL * h / 3.0);
            let ring = vec![
                [center[0] - w, center[1] - hh],
                [center[0] + w, center[1] - hh],
                [center[0] + w, center[1] + hh],
                [center[0] - w, center[1] + hh],
            ];
            let mut closed = ring.clone();
            closed.push(ring[0]);
            let fill = crate::mesh::cladding_category(color);
            out.push(Item {
                stroke: false,
                ..item(key, g.id, &fill, Shape::Polygon(ring))
            });
            out.push(item(key, g.id, CATEGORY, Shape::Polyline(closed)));
        }
        let category = legend_category(e, sheet);
        for s in legend_symbol(p, e, center, LEGEND_SYMBOL * h) {
            out.push(item(key, g.id, &category, Shape::Polyline(s)));
        }
        let base = center[1] - h / 2.0;
        lines(
            &mut out,
            (key, g.id),
            &e.label,
            [x_text, base],
            h,
            Align::Left,
            0.0,
        );
        if g.count {
            lines(
                &mut out,
                (key, g.id),
                &e.count.to_string(),
                [x_count + count_w, base],
                h,
                Align::Right,
                0.0,
            );
        }
        y -= LEGEND_ROW * h;
    }
    let bottom = y - m;
    out.push(item(
        key,
        g.id,
        CATEGORY,
        Shape::Polyline(vec![
            [x, top],
            [right, top],
            [right, bottom],
            [x, bottom],
            [x, top],
        ]),
    ));
    out
}

/// Éléments de toutes les annotations rangées sous `key` (niveau, élévation ou coupe), à
/// l'échelle `1:scale`.
pub fn items(p: &Project, key: ProjectId, scale: u32) -> Vec<Item> {
    let Some(va) = p.annotations.get(&key) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for t in &va.texts {
        out.extend(text_items(p, key, t, scale));
    }
    for l in &va.leaders {
        out.extend(leader_items(p, key, l, scale));
    }
    for g in &va.legends {
        out.extend(legend_items(p, key, g, scale));
    }
    out
}

/// Annotations de tous les niveaux d'une vue plan ; aucune quand le calque Textes est masqué
/// dans la vue.
pub fn plan_items(p: &Project, scale: u32, hidden_layers: &[ProjectId]) -> Vec<Item> {
    if p.default_layer(LayerCategory::Text)
        .is_some_and(|l| hidden_layers.contains(&l.id))
    {
        return Vec::new();
    }
    p.levels
        .iter()
        .flat_map(|l| items(p, l.id, scale))
        .collect()
}
