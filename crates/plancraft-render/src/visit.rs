//! Rapport de visite (S21.3/REQ-05, REQ-06) : `visit.report` écrit un PDF avec, pour chaque
//! niveau qui porte des désordres, une page A4 paysage du plan repéré, puis une fiche A4 portrait
//! par désordre (type, gravité, commentaire, direction de prise de vue, photos).
//!
//! Les photos sont redessinées depuis leurs pixels : leurs métadonnées (EXIF, position GPS)
//! n'entrent pas dans le PDF. Avec `keep_gps`, la position gardée à l'ajout est écrite en clair
//! sur la fiche.

use plancraft_commands::project::Workspace;
use plancraft_commands::{CommandError, CommandInfo, Query};
use plancraft_model::{Defect, Project, ProjectId, Sheet};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::pdf::{ExtraPage, PdfError, PdfOptions, DEFAULT_IMAGE_DPI};

/// Page du plan : A4 paysage, marges et échelles proposées (la plus grande qui fait tenir le
/// niveau et ses repères).
const PLAN_PAGE: [f64; 2] = [297.0, 210.0];
const PLAN_MARGIN: f64 = 15.0;
pub(crate) const SCALES: [u32; 8] = [20, 50, 100, 200, 500, 1000, 2000, 5000];
/// Fiches : A4 portrait.
const SHEET_PAGE: [f64; 2] = [210.0, 297.0];
const MARGIN: f64 = 20.0;
const TITLE_MM: f64 = 6.0;
const TEXT_MM: f64 = 3.0;
/// Caractères par ligne du commentaire.
const WRAP: usize = 80;
/// Cellule d'une photo : deux colonnes, hauteur fixe, en mm.
const PHOTO_GAP: f64 = 6.0;
const PHOTO_H: f64 = 75.0;
/// Marge autour du dessin du niveau, en mm modèle.
const MODEL_PAD: f64 = 1000.0;

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VisitReportInput {
    /// Document visé.
    pub doc: String,
    /// Fichier `.pdf` écrit.
    pub path: String,
    /// Écrire sur les fiches la position GPS des photos qui l'ont gardée à leur ajout (`keep_gps`
    /// de `defect.add` et `defect.update`) ; absente par défaut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_gps: Option<bool>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct VisitReportOutput {
    pub path: String,
    /// Pages : une par niveau repéré, puis au moins une par désordre.
    pub pages: usize,
    /// Avec `keep_gps`, photos dont le projet n'a pas la position ; leur fiche le dit aussi.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub photos_without_gps: Option<usize>,
}

fn tr(lang: &str, key: &str, params: Value) -> String {
    let m: Map<String, Value> = match params {
        Value::Object(m) => m,
        _ => Map::new(),
    };
    plancraft_commands::i18n::translate(lang, key, &m)
}

/// Coupe un texte en lignes d'au plus `width` caractères, aux espaces.
pub(crate) fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut out = Vec::new();
    for para in text.lines() {
        let mut line = String::new();
        for word in para.split_whitespace() {
            if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > width {
                out.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        if !line.is_empty() {
            out.push(line);
        }
    }
    out
}

/// Rectangle englobant `[xmin, ymin, xmax, ymax]` du dessin d'un niveau et de ses repères.
pub(crate) fn level_bbox(p: &Project, level: ProjectId, defects: &[&Defect]) -> [f64; 4] {
    let scene = crate::plan_scene(p);
    let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    let mut grow = |pt: [f64; 2]| {
        b[0] = b[0].min(pt[0]);
        b[1] = b[1].min(pt[1]);
        b[2] = b[2].max(pt[0]);
        b[3] = b[3].max(pt[1]);
    };
    for it in scene.items.iter().filter(|it| it.level_id == level) {
        for pt in it.shape.points() {
            grow(*pt);
        }
    }
    for d in defects {
        grow(d.position);
    }
    [
        b[0] - MODEL_PAD,
        b[1] - MODEL_PAD,
        b[2] + MODEL_PAD,
        b[3] + MODEL_PAD,
    ]
}

/// Copie du projet avec une vue et une feuille par niveau repéré ; rend les feuilles ajoutées.
fn with_plan_sheets(p: &Project) -> Result<(Project, Vec<ProjectId>), CommandError> {
    let mut q = p.clone();
    let mut ids = Vec::new();
    let rect = [
        PLAN_MARGIN,
        PLAN_MARGIN,
        PLAN_PAGE[0] - 2.0 * PLAN_MARGIN,
        PLAN_PAGE[1] - 2.0 * PLAN_MARGIN,
    ];
    for (i, level) in p.levels.iter().enumerate() {
        let defects: Vec<&Defect> = p
            .defects
            .iter()
            .filter(|d| d.level_id == level.id)
            .collect();
        if defects.is_empty() {
            continue;
        }
        let b = level_bbox(p, level.id, &defects);
        let (w, h) = (b[2] - b[0], b[3] - b[1]);
        let scale = SCALES
            .iter()
            .copied()
            .find(|s| w / f64::from(*s) <= rect[2] && h / f64::from(*s) <= rect[3])
            .unwrap_or(SCALES[SCALES.len() - 1]);
        // Identifiants propres à cette copie, jamais enregistrés.
        let view_id =
            ProjectId::from_u128(0x5213_0000_0000_0000_0000_0000_0000_0000 + 2 * i as u128);
        let sheet_id = ProjectId::from_u128(view_id.as_u128() + 1);
        let invalid = |e: serde_json::Error| {
            CommandError::new(plancraft_commands::codes::INVALID_INPUT)
                .param("reason", e.to_string())
        };
        q.views.push(
            serde_json::from_value(json!({
                "id": view_id,
                "name": format!("visit-report-{}", level.id),
                "level_id": level.id,
                "scale": scale,
                "style_id": "standard",
            }))
            .map_err(invalid)?,
        );
        q.sheets.push(
            serde_json::from_value(json!({
                "id": sheet_id,
                "name": level.name,
                "format": "A4",
                "orientation": "landscape",
                "margins_mm": [PLAN_MARGIN, PLAN_MARGIN, PLAN_MARGIN, PLAN_MARGIN],
                "viewports": [{
                    "id": ProjectId::from_u128(sheet_id.as_u128() + 0x1_0000),
                    "view_id": view_id,
                    "rect_mm": rect,
                    "scale": scale,
                    "center": [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0],
                }],
            }))
            .map_err(invalid)?,
        );
        ids.push(sheet_id);
    }
    Ok((q, ids))
}

/// Fiches d'un désordre : textes puis photos, deux par ligne, sur autant de pages que besoin.
fn defect_pages<'a>(
    p: &Project,
    d: &Defect,
    photos: &[&'a [u8]],
    keep_gps: bool,
    lang: &str,
) -> Vec<ExtraPage<'a>> {
    let level = p
        .levels
        .iter()
        .find(|l| l.id == d.level_id)
        .map(|l| l.name.clone())
        .unwrap_or_default();
    let mut text = vec![
        (
            tr(
                lang,
                "visit-report-defect-title",
                json!({ "number": d.number }),
            ),
            TITLE_MM,
        ),
        (
            tr(lang, "visit-report-level", json!({ "level": level })),
            TEXT_MM,
        ),
        (
            tr(
                lang,
                "visit-report-kind",
                json!({ "kind": plancraft_commands::defect::kind_label(lang, d.kind) }),
            ),
            TEXT_MM,
        ),
        (
            tr(
                lang,
                "visit-report-severity",
                json!({ "severity": d.severity, "label": tr(lang, &format!("defect-severity-{}", d.severity), Value::Null) }),
            ),
            TEXT_MM,
        ),
    ];
    if let Some(dir) = d.view_dir_deg {
        text.push((
            tr(
                lang,
                "visit-report-direction",
                json!({ "degrees": format!("{dir:.0}") }),
            ),
            TEXT_MM,
        ));
    }
    if let Some(c) = &d.comment {
        text.push((tr(lang, "visit-report-comment", Value::Null), TEXT_MM));
        for line in wrap(c, WRAP) {
            text.push((line, TEXT_MM));
        }
    }
    if keep_gps {
        for (i, bytes) in photos.iter().enumerate() {
            let line = match plancraft_io::photo::gps(bytes) {
                Some((lat, lon)) => tr(
                    lang,
                    "visit-report-gps",
                    json!({ "photo": i + 1, "lat": format!("{lat:.6}"), "lon": format!("{lon:.6}") }),
                ),
                None => tr(lang, "visit-report-no-gps", json!({ "photo": i + 1 })),
            };
            text.push((line, TEXT_MM));
        }
    }
    let [w, h] = SHEET_PAGE;
    let mut lines = Vec::new();
    let mut y = h - MARGIN;
    for (s, size) in text {
        y -= size;
        lines.push((s, MARGIN, y, size));
        y -= size * 1.2;
    }
    let cell_w = (w - 2.0 * MARGIN - PHOTO_GAP) / 2.0;
    let mut pages = Vec::new();
    let mut page = ExtraPage {
        size: SHEET_PAGE,
        margin: MARGIN,
        lines,
        images: Vec::new(),
    };
    let mut top = y - PHOTO_GAP;
    for pair in photos.chunks(2) {
        if top - PHOTO_H < MARGIN {
            pages.push(std::mem::replace(
                &mut page,
                ExtraPage {
                    size: SHEET_PAGE,
                    margin: MARGIN,
                    lines: vec![(
                        tr(
                            lang,
                            "visit-report-defect-title",
                            json!({ "number": d.number }),
                        ),
                        MARGIN,
                        h - MARGIN - TITLE_MM,
                        TITLE_MM,
                    )],
                    images: Vec::new(),
                },
            ));
            top = h - MARGIN - 2.0 * TITLE_MM - PHOTO_GAP;
        }
        for (c, bytes) in pair.iter().enumerate() {
            let x = MARGIN + c as f64 * (cell_w + PHOTO_GAP);
            page.images
                .push((*bytes, [x, top - PHOTO_H, cell_w, PHOTO_H]));
        }
        top -= PHOTO_H + PHOTO_GAP;
    }
    pages.push(page);
    pages
}

fn write_failed(path: &str, detail: String) -> CommandError {
    CommandError::new("write_failed")
        .param("path", path.to_owned())
        .param("detail", detail)
        .at("/path")
}

/// `visit.report` : rapport de visite en PDF, plans repérés puis une fiche par désordre.
pub struct VisitReport;
impl CommandInfo for VisitReport {
    type Input = VisitReportInput;
    type Output = VisitReportOutput;
    const NAME: &'static str = "visit.report";
    const SUMMARY_KEY: &'static str = "visit-report-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "write_failed"];
    const LONG_RUNNING: bool = true;
}

impl Query<Workspace> for VisitReport {
    fn run(
        &self,
        input: VisitReportInput,
        ws: &Workspace,
    ) -> Result<VisitReportOutput, CommandError> {
        let doc = ws.doc(&input.doc)?;
        let p = &doc.project;
        let lang = plancraft_commands::notes::language(p);
        ws.progress(0, Self::SUMMARY_KEY)?;
        let (q, sheet_ids) = with_plan_sheets(p)?;
        let sheets: Vec<&Sheet> = sheet_ids
            .iter()
            .filter_map(|id| q.sheets.iter().find(|s| s.id == *id))
            .collect();
        let mut defects: Vec<&Defect> = p.defects.iter().collect();
        defects.sort_by_key(|d| d.number);
        let keep_gps = input.keep_gps.unwrap_or(false);
        let mut extra = Vec::new();
        let mut without_gps = 0;
        for d in defects {
            let photos: Vec<&[u8]> = d
                .photos
                .iter()
                .filter_map(|id| doc.assets.get(id).map(|b| b.as_slice()))
                .collect();
            let unplaced = |b: &&&[u8]| plancraft_io::photo::gps(b).is_none();
            without_gps += photos.iter().filter(unplaced).count();
            extra.extend(defect_pages(p, d, &photos, keep_gps, &lang));
        }
        let options = PdfOptions {
            image_dpi: DEFAULT_IMAGE_DPI,
            pdfa: false,
            title: tr(&lang, "visit-report-title", json!({ "project": p.name })),
            author: None,
            subject: tr(&lang, "visit-report-title", json!({ "project": p.name })),
            language: p.language.clone(),
            date: crate::pdf::date_parts(&ws.now().0),
            layers: false,
        };
        let total = sheets.len().max(1);
        let mut cancelled: Option<CommandError> = None;
        let bytes = crate::pdf::write_with(&q, &sheets, None, &options, &extra, &mut |done| {
            ws.progress((done * 90 / total) as u8, Self::SUMMARY_KEY)
                .map_err(|e| {
                    let msg = e.code.clone();
                    cancelled = Some(e);
                    PdfError(msg)
                })
        });
        if let Some(e) = cancelled {
            return Err(e);
        }
        let bytes = bytes.map_err(|e| write_failed(&input.path, e.0))?;
        ws.env()
            .write_file_atomic(&input.path, &bytes)
            .map_err(|e| write_failed(&input.path, e.detail))?;
        ws.progress(100, Self::SUMMARY_KEY)?;
        Ok(VisitReportOutput {
            path: input.path,
            pages: sheets.len()
                + extra.len()
                + crate::pdf::attribution_page_count(&q, &options.language),
            photos_without_gps: keep_gps.then_some(without_gps),
        })
    }
}
