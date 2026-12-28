//! Nomenclatures dans le rendu (S17.3) : tableaux posés sur les feuilles (REQ-08) et repères des
//! objets numérotés en plan (REQ-06).
//!
//! Le tableau est recalculé depuis le modèle à chaque dessin : un objet ajouté apparaît au
//! prochain affichage de la feuille (REQ-07). Titre, ligne d'en-tête puis une ligne par objet (ou
//! groupe d'objets) ; colonnes à la largeur de leur plus long texte. Catégorie `schedule`,
//! calque PDF « Nomenclatures ».

use plancraft_model::{LayerCategory, Project, ProjectId, ScheduleCategory, Sheet, SheetTable};

use crate::scene::{Item, Point, Shape};
use crate::text::{self, Align};

/// Catégorie des traits et textes des tableaux.
pub const CATEGORY: &str = "schedule";
/// Catégorie des repères en plan (calque Textes).
pub const MARK_CATEGORY: &str = "text";
/// Hauteur des repères en plan, en mm papier.
pub const MARK_MM: f64 = 2.0;
/// Écart le plus grand entre un repère et sa place habituelle, en mm.
const MARK_REACH: f64 = 700.0;
/// Hauteur d'une ligne du tableau, en hauteurs de texte.
const ROW: f64 = 2.2;
/// Marge horizontale d'une cellule, en hauteurs de texte.
const PAD: f64 = 0.6;

fn item(level: ProjectId, object: ProjectId, category: &str, line: Vec<Point>) -> Item {
    Item {
        text: None,
        object_id: object,
        level_id: level,
        category: category.into(),
        version: crate::model::fingerprint(&line),
        shape: Shape::Polyline(line),
        layers: Vec::new(),
        stroke: true,
    }
}

fn push_text(
    out: &mut Vec<Item>,
    (level, object): (ProjectId, ProjectId),
    category: &str,
    s: &str,
    at: Point,
    h: f64,
    align: Align,
) {
    if s.is_empty() {
        return;
    }
    for stroke in text::strokes(s, at, h, align) {
        out.push(item(level, object, category, stroke));
    }
    out.push(text::anchor_item(
        level,
        object,
        s,
        text::anchor_points(s, at, h, align),
    ));
}

/// Éléments d'un tableau posé sur la feuille `sheet` ; rien si sa nomenclature n'existe plus.
pub fn table_items(p: &Project, sheet: &Sheet, t: &SheetTable) -> Vec<Item> {
    let Some(s) = p.schedules.iter().find(|s| s.id == t.schedule_id) else {
        return Vec::new();
    };
    let table = plancraft_commands::schedule::compute(p, s);
    let h = t.text_mm;
    let row = ROW * h;
    let pad = PAD * h;
    let quantity = plancraft_commands::i18n::translate(
        &plancraft_commands::notes::language(p),
        "schedule-quantity",
        &serde_json::Map::new(),
    );
    // En-têtes puis valeurs ; colonne Quantité ajoutée quand des lignes regroupent des objets et
    // que le tableau ne la montre pas déjà (les appareils électriques y comptent des postes).
    let shown = s.category != ScheduleCategory::Electrical
        && table.columns.iter().any(|c| c.prop == "quantity");
    let grouped = s.group && !shown;
    let mut header: Vec<String> = table.columns.iter().map(|c| c.label.clone()).collect();
    if grouped {
        header.push(quantity);
    }
    let rows: Vec<Vec<String>> = table
        .rows
        .iter()
        .map(|r| {
            let mut v = r.values.clone();
            if grouped {
                v.push(r.quantity.to_string());
            }
            v
        })
        .collect();
    let widths: Vec<f64> = (0..header.len())
        .map(|c| {
            std::iter::once(&header[c])
                .chain(rows.iter().map(|r| &r[c]))
                .map(|s| text::width(s, h))
                .fold(0.0, f64::max)
                + 2.0 * pad
        })
        .collect();
    let total: f64 = widths
        .iter()
        .sum::<f64>()
        .max(text::width(&table.title, h) + 2.0 * pad);
    let [x0, top] = t.position_mm;
    let key = (sheet.id, t.id);
    let mut out = Vec::new();
    // Titre au-dessus du cadre.
    push_text(
        &mut out,
        key,
        CATEGORY,
        &table.title,
        [x0 + pad, top - row + (row - h) / 2.0],
        h,
        Align::Left,
    );
    let grid_top = top - row;
    let lines = rows.len() + 1;
    let bottom = grid_top - lines as f64 * row;
    // Cadre, lignes et colonnes.
    out.push(item(
        sheet.id,
        t.id,
        CATEGORY,
        vec![
            [x0, grid_top],
            [x0 + total, grid_top],
            [x0 + total, bottom],
            [x0, bottom],
            [x0, grid_top],
        ],
    ));
    for i in 1..lines {
        let y = grid_top - i as f64 * row;
        out.push(item(
            sheet.id,
            t.id,
            CATEGORY,
            vec![[x0, y], [x0 + total, y]],
        ));
    }
    let mut x = x0;
    for w in &widths[..widths.len().saturating_sub(1)] {
        x += w;
        out.push(item(
            sheet.id,
            t.id,
            CATEGORY,
            vec![[x, grid_top], [x, bottom]],
        ));
    }
    for (i, cells) in std::iter::once(&header).chain(rows.iter()).enumerate() {
        let base = grid_top - (i + 1) as f64 * row + (row - h) / 2.0;
        let mut x = x0;
        for (c, cell) in cells.iter().enumerate() {
            push_text(
                &mut out,
                key,
                CATEGORY,
                cell,
                [x + pad, base],
                h,
                Align::Left,
            );
            x += widths[c];
        }
    }
    out
}

/// Tableaux posés sur une feuille.
pub fn sheet_items(p: &Project, sheet: &Sheet) -> Vec<Item> {
    sheet
        .tables
        .iter()
        .flat_map(|t| table_items(p, sheet, t))
        .collect()
}

/// Repères des objets numérotés en plan (REQ-06), à l'échelle `1:scale` ; aucun quand le
/// calque Textes est masqué dans la vue. Un repère s'écarte un peu de son objet pour ne pas
/// croiser les éléments `drawn` déjà dessinés.
pub fn plan_items(
    p: &Project,
    scale: u32,
    hidden_layers: &[ProjectId],
    drawn: &[Item],
) -> Vec<Item> {
    if p.default_layer(LayerCategory::Text)
        .is_some_and(|l| hidden_layers.contains(&l.id))
    {
        return Vec::new();
    }
    let h = MARK_MM * f64::from(scale.max(1));
    let mut out = Vec::new();
    for (level, object, at, mark) in plancraft_commands::schedule::plan_marks(p) {
        let half = [crate::text::width(&mark, h) / 2.0 + 0.3 * h, 0.8 * h];
        let at = crate::room_label::clear_near(at, half, MARK_REACH, level, drawn);
        push_text(
            &mut out,
            (level, object),
            MARK_CATEGORY,
            &mark,
            [at[0], at[1] - h / 2.0],
            h,
            Align::Center,
        );
    }
    out
}
