//! Dessin du cartouche d'une feuille (S11.2) : zones du modèle, libellés dans la langue du
//! projet, valeurs lues dans le projet à chaque dessin, et tableau des indices au-dessus.
//!
//! Le cartouche se pose dans le coin bas droit du cadre de la feuille. Un modèle plus grand que
//! le cadre est réduit pour y tenir. La zone du logo reste vide sans logo (REQ-08) ; avec un
//! logo, [`logo_rect`] donne le rectangle où poser l'image.

use plancraft_commands::titleblock::{resolve, Template};
use plancraft_model::{Project, ProjectId, Sheet};

use crate::scene::{Item, Point, Shape};
use crate::sheet::FRAME_CATEGORY;
use crate::text::{self, Align};

/// Catégorie des textes du cartouche.
pub const TEXT_CATEGORY: &str = "text";
/// Hauteur des libellés, en mm papier.
const LABEL_MM: f64 = 1.8;
/// Retrait des textes depuis le bord de leur zone, en mm papier.
const INSET: f64 = 1.5;
/// Hauteur de la mention « aucune conformité réglementaire vérifiée », en mm papier.
const NOTICE_MM: f64 = 3.0;
/// Hauteur d'une ligne du tableau des indices, en mm papier.
const REVISION_ROW: f64 = 6.0;
/// Hauteur des textes du tableau des indices, en mm papier.
const REVISION_TEXT: f64 = 2.2;
/// Largeurs des colonnes indice et date du tableau des indices, en mm papier.
const REVISION_COLUMNS: [f64; 2] = [12.0, 25.0];

/// Placement du cartouche : coin bas gauche sur la feuille et facteur de réduction.
fn origin(sheet: &Sheet, t: &Template) -> (Point, f64) {
    let f = sheet.frame();
    let k = ((f[2] - f[0]) / t.size_mm[0])
        .min((f[3] - f[1]) / t.size_mm[1])
        .min(1.0);
    ([f[2] - t.size_mm[0] * k, f[1]], k)
}

fn rect_ring(r: [f64; 4]) -> Vec<Point> {
    vec![
        [r[0], r[1]],
        [r[0] + r[2], r[1]],
        [r[0] + r[2], r[1] + r[3]],
        [r[0], r[1] + r[3]],
        [r[0], r[1]],
    ]
}

fn item(sheet: ProjectId, category: &str, line: Vec<Point>) -> Item {
    Item {
        text: None,
        object_id: ProjectId::nil(),
        level_id: sheet,
        category: category.into(),
        version: crate::model::fingerprint(&line),
        shape: Shape::Polyline(line),
        layers: Vec::new(),
        stroke: true,
    }
}

/// Texte tenu dans `max_w` : hauteur réduite jusqu'à moitié, puis coupé.
fn fit(text: &str, h: f64, max_w: f64) -> (String, f64) {
    let w = text::width(text, h);
    if w <= max_w {
        return (text.to_owned(), h);
    }
    let h2 = (h * max_w / w).max(h / 2.0);
    let mut s: String = text.to_owned();
    while !s.is_empty() && text::width(&s, h2) > max_w {
        s.pop();
    }
    (s, h2)
}

fn push_text(out: &mut Vec<Item>, sheet: ProjectId, s: &str, at: Point, h: f64) {
    for stroke in text::strokes(s, at, h, Align::Left) {
        out.push(item(sheet, TEXT_CATEGORY, stroke));
    }
    out.push(text::anchor_item(
        sheet,
        ProjectId::nil(),
        s,
        text::anchor_points(s, at, h, Align::Left),
    ));
}

/// Largeur d'une table des révisions posée (S11.8/REQ-04), en mm papier.
pub const REVISION_TABLE_WIDTH: f64 = 130.0;
/// Largeur de la colonne auteur du tableau des indices, en mm papier.
const REVISION_AUTHOR: f64 = 25.0;

/// Dessine le tableau des indices de `sheet`, coin bas gauche en `o`, de largeur `w`, réduit
/// par `k` : en-tête en haut, puis du plus récent au plus ancien. La colonne auteur n'apparaît
/// que si un indice a un auteur.
fn revision_rows(out: &mut Vec<Item>, p: &Project, sheet: &Sheet, o: Point, w: f64, k: f64) {
    let tr =
        |key: &str| plancraft_commands::i18n::translate(&p.language, key, &serde_json::Map::new());
    let row = REVISION_ROW * k;
    let h = REVISION_TEXT * k;
    let with_author = sheet.revisions.iter().any(|r| r.author.is_some());
    let mut cols = vec![
        o[0],
        o[0] + REVISION_COLUMNS[0] * k,
        o[0] + (REVISION_COLUMNS[0] + REVISION_COLUMNS[1]) * k,
    ];
    let mut header = vec![
        tr("titleblock-revisions-index"),
        tr("titleblock-revisions-date"),
    ];
    if with_author {
        cols.push(o[0] + (REVISION_COLUMNS[0] + REVISION_COLUMNS[1] + REVISION_AUTHOR) * k);
        header.push(tr("revision-table-author"));
    }
    header.push(tr("titleblock-revisions-description"));
    let rows: Vec<Vec<String>> = sheet
        .revisions
        .iter()
        .map(|r| {
            let mut cells = vec![r.index.clone(), r.date.clone()];
            if with_author {
                cells.push(r.author.clone().unwrap_or_default());
            }
            cells.push(r.description.clone());
            cells
        })
        .chain(std::iter::once(header))
        .collect();
    for (i, cells) in rows.iter().enumerate() {
        let y = o[1] + i as f64 * row;
        out.push(item(sheet.id, FRAME_CATEGORY, rect_ring([o[0], y, w, row])));
        for (c, cell) in cells.iter().enumerate() {
            let x = cols[c];
            let right = cols.get(c + 1).copied().unwrap_or(o[0] + w);
            if c > 0 {
                out.push(item(sheet.id, FRAME_CATEGORY, vec![[x, y], [x, y + row]]));
            }
            let (s, sh) = fit(cell, h, right - x - 2.0 * INSET * k);
            push_text(out, sheet.id, &s, [x + INSET * k, y + (row - sh) / 2.0], sh);
        }
    }
}

/// Éléments du cartouche et du tableau des indices de la feuille de rang `index`. Le tableau se
/// dessine sur chaque table des révisions posée (S11.8/REQ-04) ; sans table posée, au-dessus
/// du cartouche (S11.2/REQ-06).
pub fn items(p: &Project, index: usize) -> Vec<Item> {
    let mut out = Vec::new();
    let Some(sheet) = p.sheets.get(index) else {
        return out;
    };
    for t in &sheet.revision_tables {
        let h = (sheet.revisions.len() + 1) as f64 * REVISION_ROW;
        let [x, y] = t.position_mm;
        revision_rows(&mut out, p, sheet, [x, y - h], REVISION_TABLE_WIDTH, 1.0);
    }
    let Some((t, resolved)) = resolve(p, index) else {
        return out;
    };
    let (o, k) = origin(sheet, t);
    // Contour du cartouche, puis chaque zone.
    out.push(item(
        sheet.id,
        FRAME_CATEGORY,
        rect_ring([o[0], o[1], t.size_mm[0] * k, t.size_mm[1] * k]),
    ));
    for (z, f) in t.zones.iter().zip(&resolved.fields) {
        let r = [
            o[0] + z.rect[0] * k,
            o[1] + z.rect[1] * k,
            z.rect[2] * k,
            z.rect[3] * k,
        ];
        out.push(item(sheet.id, FRAME_CATEGORY, rect_ring(r)));
        let inset = INSET * k;
        let max_w = r[2] - 2.0 * inset;
        let top = r[1] + r[3] - inset;
        let (label, lh) = fit(&f.label, LABEL_MM * k, max_w);
        push_text(&mut out, sheet.id, &label, [r[0] + inset, top - lh], lh);
        // Le logo est une image, posée à part (`logo_rect`).
        if f.name == "logo" || f.value.is_empty() {
            continue;
        }
        let (value, vh) = fit(&f.value, z.text_mm * k, max_w);
        let room = (top - lh - inset) - r[1];
        let y = r[1] + ((room - vh) / 2.0).max(inset);
        push_text(&mut out, sheet.id, &value, [r[0] + inset, y], vh);
    }
    // Haut de ce qui est déjà posé : cartouche, puis tableau des indices s'il existe.
    let mut top = o[1] + t.size_mm[1] * k;
    // Tableau des indices au-dessus du cartouche, le plus récent en haut (REQ-06).
    if sheet.revision_tables.is_empty() && !sheet.revisions.is_empty() {
        top += (sheet.revisions.len() + 1) as f64 * REVISION_ROW * k;
        let base = [o[0], o[1] + t.size_mm[1] * k];
        revision_rows(&mut out, p, sheet, base, t.size_mm[0] * k, k);
    }
    // Mention d'un projet sans pays au-dessus de l'ensemble (S23.3/REQ-04).
    if let Some(notice) = &resolved.notice {
        let (s, h) = fit(notice, NOTICE_MM * k, t.size_mm[0] * k - 2.0 * INSET * k);
        push_text(
            &mut out,
            sheet.id,
            &s,
            [o[0] + INSET * k, top + INSET * k],
            h,
        );
    }
    out
}

/// Logo du cartouche de la feuille de rang `index` : ressource et zone `[x, y, largeur,
/// hauteur]` en mm papier (retrait compris) ; aucun sans logo (REQ-08).
pub fn logo_rect(p: &Project, index: usize) -> Option<(String, [f64; 4])> {
    let (t, resolved) = resolve(p, index)?;
    let asset = resolved
        .fields
        .iter()
        .find(|f| f.name == "logo" && !f.value.is_empty())?
        .value
        .clone();
    let z = t.zones.iter().find(|z| z.field == "logo")?;
    let (o, k) = origin(&p.sheets[index], t);
    let inset = INSET * k;
    // Sous le libellé.
    let label = (LABEL_MM + INSET) * k;
    Some((
        asset,
        [
            o[0] + z.rect[0] * k + inset,
            o[1] + z.rect[1] * k + inset,
            z.rect[2] * k - 2.0 * inset,
            z.rect[3] * k - 2.0 * inset - label,
        ],
    ))
}

/// Calque d'image qui pose un logo de `size` pixels dans `rect`, proportions gardées et centré.
pub fn logo_underlay(asset_id: &str, size: [u32; 2], rect: [f64; 4]) -> plancraft_model::Underlay {
    let (w, h) = (f64::from(size[0].max(1)), f64::from(size[1].max(1)));
    let mm_per_px = (rect[2] / w).min(rect[3] / h);
    let (iw, ih) = (w * mm_per_px, h * mm_per_px);
    plancraft_model::Underlay {
        id: ProjectId::nil(),
        name: None,
        asset_id: asset_id.to_owned(),
        page: None,
        width_px: size[0].max(1),
        height_px: size[1].max(1),
        mm_per_px,
        rotation_deg: 0.0,
        offset: [
            rect[0] + (rect[2] - iw) / 2.0,
            rect[1] + rect[3] - (rect[3] - ih) / 2.0,
        ],
        opacity: 1.0,
        locked: true,
        visible: true,
        lines: Vec::new(),
        vector: None,
        calibrated: true,
    }
}
