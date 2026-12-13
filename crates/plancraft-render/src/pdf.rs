//! Export PDF vectoriel des feuilles (S11.3), avec krilla.
//!
//! Une page par feuille, à la taille exacte du papier (REQ-02). Chaque page se dessine depuis la
//! scène de la feuille ([`crate::sheet::sheet_scene`]) par le même code de dessin que l'écran
//! ([`crate::mesh::paint_item`]) : traits, remplissages et hachures en tracés vectoriels
//! (REQ-03), à l'échelle exacte puisque la scène est en mm papier (REQ-04). Les textes gardent
//! leurs traits (identiques à l'écran et partout) et reçoivent par-dessus le même texte, écrit
//! avec une police libre intégrée et transparent, pour rester sélectionnable et extractible
//! (REQ-05). Le logo du cartouche est intégré en image à la résolution demandée (REQ-06).

use krilla::color::rgb;
use krilla::configure::{Archival, ConfigurationBuilder};
use krilla::geom::{PathBuilder, Point as KPoint, Size, Transform};
use krilla::image::Image as KImage;
use krilla::metadata::{DateTime, Metadata};
use krilla::num::NormalizedF32;
use krilla::page::PageSettings;
use krilla::paint::{Fill, FillRule, LineCap, LineJoin, Stroke};
use krilla::surface::Surface;
use krilla::text::{Font, GlyphId, KrillaGlyph};
use krilla::{Document, SerializeSettings};
use plancraft_commands::view::{style, Style};
use plancraft_model::{Project, Sheet};

use crate::mesh::{paint_item, Painter};
use crate::scene::{Point, Shape};

/// Points PDF par millimètre.
pub const PT_PER_MM: f64 = 72.0 / 25.4;
/// Résolution des images par défaut, en points par pouce.
pub const DEFAULT_IMAGE_DPI: u32 = 300;
/// Police libre intégrée pour les textes sélectionnables (DejaVu Sans, licence Bitstream Vera
/// et domaine public).
pub const FONT: &[u8] = include_bytes!("../../../data/fonts/DejaVuSans.ttf");
/// Hauteur des capitales de la police, en fraction du corps.
const FONT_CAP: f64 = 1493.0 / 2048.0;

/// Réglages de l'export.
#[derive(Debug, Clone)]
pub struct PdfOptions {
    /// Résolution des images intégrées (logo), en points par pouce.
    pub image_dpi: u32,
    /// PDF/A-2b (archivage, REQ-11).
    pub pdfa: bool,
    pub title: String,
    pub author: Option<String>,
    pub subject: String,
    /// Langue des textes (`fr`, `en`).
    pub language: String,
    /// Date `[année, mois, jour, heure, minute, seconde]` (UTC).
    pub date: [u16; 6],
}

/// Erreur d'écriture du PDF.
#[derive(Debug)]
pub struct PdfError(pub String);

impl std::fmt::Display for PdfError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Surface krilla en mm papier, axe y vers le haut (transformation posée par la page).
struct PdfPainter<'a, 'b> {
    surface: &'a mut Surface<'b>,
}

fn color(c: [u8; 4]) -> (rgb::Color, NormalizedF32) {
    (
        rgb::Color::new(c[0], c[1], c[2]),
        NormalizedF32::new(f32::from(c[3]) / 255.0).unwrap_or(NormalizedF32::ONE),
    )
}

fn path(points: &[Point], closed: bool) -> Option<krilla::geom::Path> {
    let (first, rest) = points.split_first()?;
    let mut pb = PathBuilder::new();
    pb.move_to(first[0] as f32, first[1] as f32);
    for p in rest {
        pb.line_to(p[0] as f32, p[1] as f32);
    }
    if closed {
        pb.close();
    }
    pb.finish()
}

impl Painter for PdfPainter<'_, '_> {
    fn fill(&mut self, polygon: &[Point], c: [u8; 4]) {
        let Some(p) = path(polygon, true) else {
            return;
        };
        let (rgb, opacity) = color(c);
        self.surface.set_stroke(None);
        self.surface.set_fill(Some(Fill {
            paint: rgb.into(),
            opacity,
            rule: FillRule::EvenOdd,
        }));
        self.surface.draw_path(&p);
    }

    fn stroke(&mut self, points: &[Point], closed: bool, width: f64, c: [u8; 4]) {
        let Some(p) = path(points, closed) else {
            return;
        };
        let (rgb, opacity) = color(c);
        self.surface.set_fill(None);
        self.surface.set_stroke(Some(Stroke {
            paint: rgb.into(),
            width: width as f32,
            opacity,
            line_cap: if closed {
                LineCap::Butt
            } else {
                LineCap::Square
            },
            line_join: LineJoin::Miter,
            ..Default::default()
        }));
        self.surface.draw_path(&p);
    }
}

/// Glyphes de `text` mis en ligne sur `width` (en corps de police : avances au prorata).
fn glyphs(face: &rustybuzz::Face<'_>, text: &str) -> (Vec<KrillaGlyph>, f32) {
    let mut buffer = rustybuzz::UnicodeBuffer::new();
    buffer.push_str(text);
    buffer.set_direction(rustybuzz::Direction::LeftToRight);
    let out = rustybuzz::shape(face, &[], buffer);
    let upem = f32::from(face.units_per_em() as u16);
    let infos = out.glyph_infos();
    let positions = out.glyph_positions();
    let mut total = 0.0;
    let mut glyphs = Vec::with_capacity(infos.len());
    for (i, (info, pos)) in infos.iter().zip(positions).enumerate() {
        let start = info.cluster as usize;
        let end = infos
            .get(i + 1)
            .map_or(text.len(), |n| n.cluster as usize)
            .max(start);
        let adv = pos.x_advance as f32 / upem;
        total += adv;
        glyphs.push(KrillaGlyph::new(
            GlyphId::new(info.glyph_id),
            adv,
            pos.x_offset as f32 / upem,
            pos.y_offset as f32 / upem,
            0.0,
            start..end,
            None,
        ));
    }
    (glyphs, total)
}

/// Texte sélectionnable posé sur son repère `[début, fin, haut]` (mm papier, y vers le haut),
/// transparent : ce sont ses traits qui se voient.
fn draw_text(
    surface: &mut Surface<'_>,
    font: &Font,
    face: &rustybuzz::Face<'_>,
    text: &str,
    anchor: &[Point],
) {
    let [p0, p1, p2] = [anchor[0], anchor[1], anchor[2]];
    let w = (p1[0] - p0[0]).hypot(p1[1] - p0[1]);
    let h = (p2[0] - p0[0]).hypot(p2[1] - p0[1]);
    if text.trim().is_empty() || w <= 0.0 || h <= 0.0 {
        return;
    }
    let size = (h / FONT_CAP) as f32;
    let (glyphs, natural) = glyphs(face, text);
    if natural <= 0.0 {
        return;
    }
    let sx = w as f32 / (natural * size);
    let angle = (p1[1] - p0[1]).atan2(p1[0] - p0[0]) as f32;
    let (c, s) = (angle.cos(), angle.sin());
    // Repère du texte : origine au début de la ligne de base, x le long du texte (étiré à sa
    // largeur dessinée), y vers le bas (convention des glyphes de krilla).
    surface.push_transform(&Transform::from_row(
        c * sx,
        s * sx,
        s,
        -c,
        p0[0] as f32,
        p0[1] as f32,
    ));
    surface.push_opacity(NormalizedF32::ZERO);
    surface.set_stroke(None);
    surface.set_fill(Some(Fill::default()));
    surface.draw_glyphs(
        KPoint::from_xy(0.0, 0.0),
        &glyphs,
        font.clone(),
        text,
        size,
        false,
    );
    surface.pop();
    surface.pop();
}

/// Logo du cartouche en image, réduit à `dpi` points par pouce dans sa zone.
fn draw_logo(surface: &mut Surface<'_>, bytes: &[u8], rect: [f64; 4], dpi: u32) {
    let Ok(raster) = plancraft_io::underlay::decode_image(bytes) else {
        return;
    };
    let (w, h) = (
        f64::from(raster.width.max(1)),
        f64::from(raster.height.max(1)),
    );
    let mm_per_px = (rect[2] / w).min(rect[3] / h);
    let (iw, ih) = (w * mm_per_px, h * mm_per_px);
    // Pixels voulus pour le côté le plus long à la résolution demandée.
    let target = ((iw.max(ih) / 25.4 * f64::from(dpi)).ceil() as u32).max(1);
    let raster = raster.fit(target);
    let image = KImage::from_rgba8(raster.rgba.clone(), raster.width, raster.height);
    let x = rect[0] + (rect[2] - iw) / 2.0;
    let top = rect[1] + rect[3] - (rect[3] - ih) / 2.0;
    surface.push_transform(&Transform::from_row(
        1.0, 0.0, 0.0, -1.0, x as f32, top as f32,
    ));
    if let Some(size) = Size::from_wh(iw as f32, ih as f32) {
        surface.draw_image(image, size);
    }
    surface.pop();
}

/// Style des feuilles : celui de leur image à l'écran (S11.1).
fn sheet_style() -> Style {
    let id = plancraft_commands::view::PlanView::default().style_id;
    style(&id)
        .or_else(|| style("standard"))
        .expect("style standard")
}

/// Ce que toutes les pages partagent : police, style, logo, résolution des images.
struct Shared<'a> {
    font: Font,
    face: rustybuzz::Face<'a>,
    style: Style,
    logo: Option<&'a [u8]>,
    dpi: u32,
}

/// Une page : la feuille `sheet` du projet.
fn page(doc: &mut Document, p: &Project, sheet: &Sheet, sh: &Shared<'_>) -> Result<(), PdfError> {
    let (font, face, st, logo, dpi) = (&sh.font, &sh.face, &sh.style, sh.logo, sh.dpi);
    let [w, h] = sheet.size();
    let settings = PageSettings::from_wh((w * PT_PER_MM) as f32, (h * PT_PER_MM) as f32)
        .ok_or_else(|| PdfError(format!("format de page invalide : {w} × {h} mm")))?;
    let scene = crate::sheet::sheet_scene(p, sheet).map_err(|e| PdfError(e.code))?;
    let mut page = doc.start_page_with(settings);
    let mut surface = page.surface();
    // mm papier, y vers le haut → points, y vers le bas.
    let k = PT_PER_MM as f32;
    surface.push_transform(&Transform::from_row(
        k,
        0.0,
        0.0,
        -k,
        0.0,
        (h * PT_PER_MM) as f32,
    ));
    let index = p.sheets.iter().position(|s| s.id == sheet.id);
    if let (Some(bytes), Some((_, rect))) =
        (logo, index.and_then(|i| crate::titleblock::logo_rect(p, i)))
    {
        draw_logo(&mut surface, bytes, rect, dpi);
    }
    // Ordre de l'écran : la scène dans l'ordre, repères (`label…`) en dernier.
    let ordered = scene
        .items
        .iter()
        .filter(|it| it.level_id == sheet.id && !it.category.starts_with("label"))
        .chain(
            scene
                .items
                .iter()
                .filter(|it| it.level_id == sheet.id && it.category.starts_with("label")),
        );
    let mut texts = Vec::new();
    for it in ordered {
        if let (Some(text), Shape::Polyline(anchor)) = (&it.text, &it.shape) {
            if anchor.len() == 3 {
                texts.push((text.as_str(), anchor.as_slice()));
            }
            continue;
        }
        let look = it
            .category
            .split_once('@')
            .and_then(|(_, state)| scene.phase_looks.get(state));
        paint_item(
            &mut PdfPainter {
                surface: &mut surface,
            },
            it,
            st,
            look,
            1.0,
        );
    }
    for (text, anchor) in texts {
        draw_text(&mut surface, font, face, text, anchor);
    }
    surface.pop();
    surface.finish();
    page.finish();
    Ok(())
}

/// PDF des feuilles `sheets` du projet, une page par feuille ; `logo` : octets de l'image du
/// logo du concepteur ; `progress` reçoit le nombre de pages écrites.
pub fn write(
    p: &Project,
    sheets: &[&Sheet],
    logo: Option<&[u8]>,
    options: &PdfOptions,
    progress: &mut dyn FnMut(usize) -> Result<(), PdfError>,
) -> Result<Vec<u8>, PdfError> {
    let mut settings = SerializeSettings::default();
    if options.pdfa {
        settings.configuration = ConfigurationBuilder::new()
            .with_archival_validator(Archival::A2_B)
            .finish()
            .map_err(|e| PdfError(format!("{e:?}")))?;
    }
    let mut doc = Document::new_with(settings);
    let [y, mo, d, hh, mi, ss] = options.date;
    let mut meta = Metadata::new()
        .title(options.title.clone())
        .description(options.subject.clone())
        .creator("PlanCraft".into())
        .producer("PlanCraft".into())
        .language(options.language.clone())
        .creation_date(
            DateTime::new(y)
                .month(mo as u8)
                .day(d as u8)
                .hour(hh as u8)
                .minute(mi as u8)
                .second(ss as u8),
        );
    if let Some(a) = &options.author {
        meta = meta.authors(vec![a.clone()]);
    }
    doc.set_metadata(meta);
    let font = Font::new(FONT.to_vec().into(), 0)
        .ok_or_else(|| PdfError("police intégrée illisible".into()))?;
    let face = rustybuzz::Face::from_slice(FONT, 0)
        .ok_or_else(|| PdfError("police intégrée illisible".into()))?;
    let shared = Shared {
        font,
        face,
        style: sheet_style(),
        logo,
        dpi: options.image_dpi.max(1),
    };
    for (i, sheet) in sheets.iter().enumerate() {
        page(&mut doc, p, sheet, &shared)?;
        progress(i + 1)?;
    }
    doc.finish().map_err(|e| PdfError(format!("{e:?}")))
}

// --- export.pdf --------------------------------------------------------------------------------

use plancraft_commands::project::Workspace;
use plancraft_commands::{CommandError, CommandInfo, Query};
use plancraft_model::ProjectId;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExportPdfInput {
    /// Document visé.
    pub doc: String,
    /// Fichier `.pdf` écrit.
    pub path: String,
    /// Feuilles exportées, une page chacune, dans cet ordre ; absent : toutes, dans l'ordre de
    /// leur numéro.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheet_ids: Option<Vec<ProjectId>>,
    /// Résolution des images intégrées (logo), en points par pouce ; 300 par défaut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 72, max = 1200))]
    pub image_dpi: Option<u32>,
    /// Catégories d'objets en calques PDF masquables.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layers: Option<bool>,
    /// PDF/A-2b (archivage).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pdfa: Option<bool>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ExportPdfOutput {
    pub path: String,
    /// Nombre de pages (une par feuille).
    pub pages: usize,
    pub bytes: u64,
}

fn invalid(path: &str, detail: &str) -> CommandError {
    CommandError::new(plancraft_commands::codes::INVALID_INPUT)
        .param("command", ExportPdf::NAME)
        .param("field", path.to_owned())
        .param("detail", detail.to_owned())
        .at(path.to_owned())
}

/// Date `[année, mois, jour, heure, minute, seconde]` d'un horodatage ISO 8601.
fn date_parts(ts: &str) -> [u16; 6] {
    let n = |a: usize, b: usize, d: u16| ts.get(a..b).and_then(|s| s.parse().ok()).unwrap_or(d);
    [
        n(0, 4, 2026),
        n(5, 7, 1),
        n(8, 10, 1),
        n(11, 13, 0),
        n(14, 16, 0),
        n(17, 19, 0),
    ]
}

/// `export.pdf` : écrit les feuilles en PDF vectoriel, une page par feuille (S11.3), tâche
/// longue par MCP (REQ-09).
pub struct ExportPdf;
impl CommandInfo for ExportPdf {
    type Input = ExportPdfInput;
    type Output = ExportPdfOutput;
    const NAME: &'static str = "export.pdf";
    const SUMMARY_KEY: &'static str = "export-pdf-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "sheet_not_found",
        "invalid_input",
        "io_error",
    ];
    const LONG_RUNNING: bool = true;
}

impl Query<Workspace> for ExportPdf {
    fn run(&self, input: ExportPdfInput, ws: &Workspace) -> Result<ExportPdfOutput, CommandError> {
        let d = ws.doc(&input.doc)?;
        let p = &d.project;
        let sheets: Vec<&Sheet> = match &input.sheet_ids {
            Some(ids) => ids
                .iter()
                .enumerate()
                .map(|(i, id)| {
                    plancraft_commands::sheet::find(p, *id).map_err(|_| {
                        plancraft_commands::sheet::sheet_not_found(*id)
                            .at(format!("/sheet_ids/{i}"))
                    })
                })
                .collect::<Result<_, _>>()?,
            None => p.sheets.iter().collect(),
        };
        if sheets.is_empty() {
            return Err(invalid("/sheet_ids", "aucune feuille à exporter"));
        }
        if input.layers == Some(true) {
            return Err(invalid("/layers", "calques PDF pas encore pris en charge"));
        }
        let tr = |key: &str, project: &str| {
            let mut m = serde_json::Map::new();
            m.insert("project".into(), project.into());
            plancraft_commands::i18n::translate(&p.language, key, &m)
        };
        let options = PdfOptions {
            image_dpi: input.image_dpi.unwrap_or(DEFAULT_IMAGE_DPI),
            pdfa: input.pdfa.unwrap_or(false),
            title: p.name.clone(),
            author: p
                .info
                .designer
                .as_ref()
                .and_then(|d| d.company_name.clone()),
            subject: tr("export-pdf-subject", &p.name),
            language: p.language.clone(),
            date: date_parts(&ws.now().0),
        };
        let logo = p
            .info
            .designer
            .as_ref()
            .and_then(|d| d.logo_asset_id.as_ref())
            .and_then(|id| d.assets.get(id))
            .map(|b| b.as_slice());
        ws.progress(0, Self::SUMMARY_KEY)?;
        let total = sheets.len();
        let mut cancelled: Option<CommandError> = None;
        let bytes = write(p, &sheets, logo, &options, &mut |done| {
            ws.progress((done * 95 / total) as u8, Self::SUMMARY_KEY)
                .map_err(|e| {
                    let msg = e.code.clone();
                    cancelled = Some(e);
                    PdfError(msg)
                })
        });
        if let Some(e) = cancelled {
            return Err(e);
        }
        let bytes = bytes.map_err(|e| {
            CommandError::new("io_error")
                .param("path", input.path.clone())
                .param("detail", e.0)
        })?;
        ws.env()
            .write_file_atomic(&input.path, &bytes)
            .map_err(|e| e.into_command_error())?;
        ws.progress(100, Self::SUMMARY_KEY)?;
        Ok(ExportPdfOutput {
            path: input.path,
            pages: total,
            bytes: bytes.len() as u64,
        })
    }
}
