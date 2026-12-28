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
pub(crate) const FONT_CAP: f64 = 1493.0 / 2048.0;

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
    /// Calques PDF masquables, un par catégorie d'objets (REQ-07), nommés dans `language`.
    pub layers: bool,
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

/// Glyphes de `text` un par caractère (sans crénage ni ligature : le texte est transparent,
/// seule compte sa sélection), avances en corps de police ; et largeur totale.
fn glyphs(face: &skrifa::FontRef<'_>, text: &str) -> (Vec<KrillaGlyph>, f32) {
    use skrifa::prelude::{LocationRef, Size};
    use skrifa::raw::TableProvider;
    use skrifa::MetadataProvider;
    let charmap = face.charmap();
    let metrics = face.glyph_metrics(Size::unscaled(), LocationRef::default());
    let upem = f32::from(face.head().map_or(2048, |h| h.units_per_em()));
    let mut total = 0.0;
    let mut glyphs = Vec::new();
    for (start, c) in text.char_indices() {
        let gid = charmap.map(c).unwrap_or_default();
        let adv = metrics.advance_width(gid).unwrap_or(0.0) / upem;
        total += adv;
        glyphs.push(KrillaGlyph::new(
            GlyphId::new(gid.to_u32()),
            adv,
            0.0,
            0.0,
            0.0,
            start..start + c.len_utf8(),
            None,
        ));
    }
    (glyphs, total)
}

/// Largeur de `text` écrit avec les lettres de la police (mm), capitales de `size` mm.
pub fn printed_width(text: &str, size: f64) -> f64 {
    let Ok(face) = skrifa::FontRef::new(FONT) else {
        return 0.0;
    };
    f64::from(glyphs(&face, text).1) * size / FONT_CAP
}

/// Texte sélectionnable posé sur son repère `[début, fin, haut]` (mm papier, y vers le haut),
/// transparent : ce sont ses traits qui se voient.
fn draw_text(
    surface: &mut Surface<'_>,
    font: &Font,
    face: &skrifa::FontRef<'_>,
    text: &str,
    anchor: &[Point],
) {
    draw_glyphs(surface, font, face, text, anchor, NormalizedF32::ZERO);
}

fn draw_glyphs(
    surface: &mut Surface<'_>,
    font: &Font,
    face: &skrifa::FontRef<'_>,
    text: &str,
    anchor: &[Point],
    opacity: NormalizedF32,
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
    surface.push_opacity(opacity);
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
    let Ok(raster) = plancraft_io::underlay::decode_upright(bytes) else {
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
    face: skrifa::FontRef<'a>,
    style: Style,
    logo: Option<&'a [u8]>,
    dpi: u32,
}

/// Calque PDF d'un élément : sa catégorie sans l'état de phase (`wall@demolished` → `wall`),
/// les catégories annexes rangées avec leur catégorie principale (repères de cotes avec les
/// cotes, repères et étiquettes avec les textes…).
pub(crate) fn layer_key(category: &str) -> &str {
    match crate::scene::plain_category(category) {
        c if c.starts_with(plancraft_commands::view::ELEC_FAMILY_PREFIX) => "electrical",
        "dimension_mark" | "level_mark" | "temporary" | "temporary_mark" => "dimension",
        "label" | "label_background" => "text",
        "elevation_cut" | "elevation_marker" | crate::mesh::CLADDING => "elevation",
        "section_cut" | "section_marker" | "section_thin" => "section",
        "slab_opening" => "slab",
        "annotation_mark" => "annotation",
        "defect_mark" => "defect",
        "takeoff_area" | "takeoff_length" | "takeoff_label" => "takeoff",
        "height_threshold" => "room",
        "site_building" | "siteplan_building" | "site_feature" | "site_network" => "parcel",
        other => other,
    }
}

/// Découpage d'une page en groupes isolés, un par suite d'éléments du même calque (REQ-07) :
/// l'ordre de dessin reste celui de l'écran ; chaque groupe devient un XObject de formulaire
/// que [`optional_content`] rattache à son calque.
struct Runs<'t> {
    /// Calques du document, dans l'ordre de première apparition ; `None` : sans calques.
    keys: Option<&'t mut Vec<String>>,
    current: Option<usize>,
    /// Calque de chaque groupe de la page, dans l'ordre de dessin.
    order: Vec<usize>,
}

impl Runs<'_> {
    fn enter(&mut self, surface: &mut Surface<'_>, key: &str) {
        let Some(keys) = self.keys.as_deref_mut() else {
            return;
        };
        let index = match keys.iter().position(|k| k == key) {
            Some(i) => i,
            None => {
                keys.push(key.to_owned());
                keys.len() - 1
            }
        };
        if self.current == Some(index) {
            return;
        }
        if self.current.is_some() {
            surface.pop();
        }
        surface.push_isolated();
        self.current = Some(index);
        self.order.push(index);
    }

    fn close(&mut self, surface: &mut Surface<'_>) {
        if self.current.take().is_some() {
            surface.pop();
        }
    }
}

/// Une page : la feuille `sheet` du projet. Avec `layers`, les éléments sont regroupés par
/// calque ; rend le calque de chaque groupe, dans l'ordre de dessin.
fn page(
    doc: &mut Document,
    p: &Project,
    sheet: &Sheet,
    sh: &Shared<'_>,
    layers: Option<&mut Vec<String>>,
    caption: Option<&str>,
) -> Result<Vec<usize>, PdfError> {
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
    let mut runs = Runs {
        keys: layers,
        current: None,
        order: Vec::new(),
    };
    let index = p.sheets.iter().position(|s| s.id == sheet.id);
    if let (Some(bytes), Some((_, rect))) =
        (logo, index.and_then(|i| crate::titleblock::logo_rect(p, i)))
    {
        runs.enter(&mut surface, crate::sheet::FRAME_CATEGORY);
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
    // Texte sélectionnable : dans le calque de ses traits, l'élément dessiné juste avant.
    let mut texts = Vec::new();
    let mut last = crate::sheet::FRAME_CATEGORY;
    for it in ordered {
        if let (Some(text), Shape::Polyline(anchor)) = (&it.text, &it.shape) {
            if anchor.len() == 3 {
                texts.push((text.as_str(), anchor.as_slice(), last));
            }
            continue;
        }
        last = layer_key(&it.category);
        runs.enter(&mut surface, last);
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
    for (text, anchor, key) in texts {
        runs.enter(&mut surface, key);
        draw_text(&mut surface, font, face, text, anchor);
    }
    runs.close(&mut surface);
    // Légende au-dessus du cadre, dans la marge haute (dossier, S11.4).
    if let Some(text) = caption {
        let f = sheet.frame();
        let at = [f[0], f[3] + CAPTION_GAP_MM];
        let mut painter = PdfPainter {
            surface: &mut surface,
        };
        for stroke in crate::text::strokes(text, at, CAPTION_MM, crate::text::Align::Left) {
            painter.stroke(&stroke, false, 0.25, [0, 0, 0, 255]);
        }
        let anchor = crate::text::anchor_points(text, at, CAPTION_MM, crate::text::Align::Left);
        draw_text(&mut surface, font, face, text, &anchor);
    }
    surface.pop();
    surface.finish();
    page.finish();
    Ok(runs.order)
}

/// Hauteur des capitales de la légende d'une feuille et écart au cadre, en mm.
const CAPTION_MM: f64 = 4.5;
const CAPTION_GAP_MM: f64 = 4.0;

/// Page de texte et d'images ajoutée après les feuilles (rapport de visite, S21.3).
pub struct ExtraPage<'a> {
    /// Format `[largeur, hauteur]` en mm.
    pub size: [f64; 2],
    /// Marge droite : une ligne plus longue que la largeur utile rapetisse.
    pub margin: f64,
    /// Lignes `(texte, x, y de la ligne de base, hauteur des capitales)` en mm, y vers le haut.
    pub lines: Vec<(String, f64, f64, f64)>,
    /// Images `(octets encodés, [x, y, largeur, hauteur])` en mm : seuls leurs pixels sont
    /// intégrés, sans leurs métadonnées (EXIF, GPS).
    pub images: Vec<(&'a [u8], [f64; 4])>,
}

/// Une page de texte (traits doublés du texte sélectionnable) et d'images.
fn text_page(doc: &mut Document, sh: &Shared<'_>, extra: &ExtraPage<'_>) -> Result<(), PdfError> {
    let [w, h] = extra.size;
    let settings = PageSettings::from_wh((w * PT_PER_MM) as f32, (h * PT_PER_MM) as f32)
        .ok_or_else(|| PdfError(format!("format de page invalide : {w} × {h} mm")))?;
    let mut page = doc.start_page_with(settings);
    let mut surface = page.surface();
    let k = PT_PER_MM as f32;
    surface.push_transform(&Transform::from_row(
        k,
        0.0,
        0.0,
        -k,
        0.0,
        (h * PT_PER_MM) as f32,
    ));
    for (bytes, rect) in &extra.images {
        draw_logo(&mut surface, bytes, *rect, sh.dpi);
    }
    let mut lines = extra.lines.clone();
    // Une ligne trop longue rapetisse pour tenir dans la largeur utile.
    for (text, x, _, size) in &mut lines {
        let room = w - extra.margin - *x;
        let natural = crate::text::width(text, *size);
        if natural > room && room > 0.0 {
            *size *= room / natural;
        }
    }
    let mut painter = PdfPainter {
        surface: &mut surface,
    };
    for (text, x, y, size) in &lines {
        for stroke in crate::text::strokes(text, [*x, *y], *size, crate::text::Align::Left) {
            painter.stroke(&stroke, false, 0.18, [0, 0, 0, 255]);
        }
    }
    for (text, x, y, size) in &lines {
        let anchor = crate::text::anchor_points(text, [*x, *y], *size, crate::text::Align::Left);
        draw_text(&mut surface, &sh.font, &sh.face, text, &anchor);
    }
    surface.pop();
    surface.finish();
    page.finish();
    Ok(())
}

/// Format des pages d'attributions (A4 portrait), en mm.
const ATTRIBUTION_PAGE: [f64; 2] = [210.0, 297.0];
/// Marge des pages d'attributions, en mm.
const ATTRIBUTION_MARGIN: f64 = 20.0;
/// Hauteur du titre et des lignes des pages d'attributions, en mm.
const ATTRIBUTION_TITLE_MM: f64 = 6.0;
const ATTRIBUTION_TEXT_MM: f64 = 3.0;
/// Crédits par page d'attributions.
const ATTRIBUTIONS_PER_PAGE: usize = 16;

/// Nombre de pages d'attributions du projet.
pub fn attribution_page_count(p: &Project, language: &str) -> usize {
    plancraft_commands::library::attributions(p, language)
        .len()
        .div_ceil(ATTRIBUTIONS_PER_PAGE)
}

/// Lignes d'un crédit : nom et auteur, puis licence et source.
pub fn attribution_lines(a: &plancraft_commands::library::Attribution) -> [String; 2] {
    [
        format!("{} - {}", a.name, a.author),
        format!("{} - {}", a.license, a.source),
    ]
}

/// Pages d'attributions (S14.4/REQ-11) : les objets de bibliothèque du projet sous une licence
/// qui demande de citer l'auteur. Texte en traits, doublé du texte sélectionnable.
fn attribution_pages(
    doc: &mut Document,
    p: &Project,
    sh: &Shared<'_>,
    language: &str,
) -> Result<usize, PdfError> {
    let credits = plancraft_commands::library::attributions(p, language);
    let none = serde_json::Map::new();
    let title = plancraft_commands::i18n::translate(language, "pdf-attributions-title", &none);
    let intro = plancraft_commands::i18n::translate(language, "pdf-attributions-intro", &none);
    let h = ATTRIBUTION_PAGE[1];
    let mut pages = 0;
    for chunk in credits.chunks(ATTRIBUTIONS_PER_PAGE) {
        let mut lines: Vec<(String, f64, f64, f64)> = Vec::new();
        let mut y = h - ATTRIBUTION_MARGIN - ATTRIBUTION_TITLE_MM;
        lines.push((title.clone(), ATTRIBUTION_MARGIN, y, ATTRIBUTION_TITLE_MM));
        y -= 3.0 * ATTRIBUTION_TEXT_MM;
        lines.push((intro.clone(), ATTRIBUTION_MARGIN, y, ATTRIBUTION_TEXT_MM));
        y -= 3.0 * ATTRIBUTION_TEXT_MM;
        for a in chunk {
            let [first, second] = attribution_lines(a);
            lines.push((first, ATTRIBUTION_MARGIN, y, ATTRIBUTION_TEXT_MM));
            y -= 1.8 * ATTRIBUTION_TEXT_MM;
            lines.push((second, ATTRIBUTION_MARGIN + 5.0, y, ATTRIBUTION_TEXT_MM));
            y -= 3.0 * ATTRIBUTION_TEXT_MM;
        }
        text_page(
            doc,
            sh,
            &ExtraPage {
                size: ATTRIBUTION_PAGE,
                margin: ATTRIBUTION_MARGIN,
                lines,
                images: Vec::new(),
            },
        )?;
        pages += 1;
    }
    Ok(pages)
}

/// Ligne de texte d'un document A4 : texte, point d'accroche en mm depuis le coin bas gauche,
/// hauteur des capitales en mm.
#[derive(Debug, Clone)]
pub struct TextLine {
    pub text: String,
    pub at: Point,
    pub size: f64,
    pub align: crate::text::Align,
}

/// Page A4 portrait de texte : lignes et filets (segments en mm).
#[derive(Debug, Clone, Default)]
pub struct TextPage {
    pub lines: Vec<TextLine>,
    pub rules: Vec<[Point; 2]>,
    /// Lettres de la police, visibles, au lieu des traits du dessin : page à lire plutôt qu'à
    /// joindre à des plans. Largeurs : [`printed_width`].
    pub printed: bool,
}

/// Format des pages de texte (A4 portrait), en mm.
pub const TEXT_PAGE: [f64; 2] = [210.0, 297.0];

/// Document PDF de pages de texte A4 (attestations) : texte en traits, doublé du texte
/// sélectionnable, comme les feuilles, sauf une page [`TextPage::printed`] ; métadonnées de `options` (titre, auteur, langue, date,
/// PDF/A).
pub fn text_document(options: &PdfOptions, pages: &[TextPage]) -> Result<Vec<u8>, PdfError> {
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
    let face =
        skrifa::FontRef::new(FONT).map_err(|_| PdfError("police intégrée illisible".into()))?;
    let [w, h] = TEXT_PAGE;
    for tp in pages {
        let settings = PageSettings::from_wh((w * PT_PER_MM) as f32, (h * PT_PER_MM) as f32)
            .ok_or_else(|| PdfError(format!("format de page invalide : {w} × {h} mm")))?;
        let mut page = doc.start_page_with(settings);
        let mut surface = page.surface();
        let k = PT_PER_MM as f32;
        surface.push_transform(&Transform::from_row(
            k,
            0.0,
            0.0,
            -k,
            0.0,
            (h * PT_PER_MM) as f32,
        ));
        let mut painter = PdfPainter {
            surface: &mut surface,
        };
        for r in &tp.rules {
            painter.stroke(&r[..], false, 0.25, [0, 0, 0, 255]);
        }
        for l in tp.lines.iter().filter(|_| !tp.printed) {
            for stroke in crate::text::strokes(&l.text, l.at, l.size, l.align) {
                painter.stroke(&stroke, false, 0.18, [0, 0, 0, 255]);
            }
        }
        for l in &tp.lines {
            if tp.printed {
                let w = printed_width(&l.text, l.size);
                let x = match l.align {
                    crate::text::Align::Left => l.at[0],
                    crate::text::Align::Center => l.at[0] - w / 2.0,
                    crate::text::Align::Right => l.at[0] - w,
                };
                let y = l.at[1];
                let anchor = [[x, y], [x + w, y], [x, y + l.size]];
                draw_glyphs(
                    &mut surface,
                    &font,
                    &face,
                    &l.text,
                    &anchor,
                    NormalizedF32::ONE,
                );
                continue;
            }
            let anchor = crate::text::anchor_points(&l.text, l.at, l.size, l.align);
            draw_text(&mut surface, &font, &face, &l.text, &anchor);
        }
        surface.pop();
        surface.finish();
        page.finish();
    }
    doc.finish().map_err(|e| PdfError(format!("{e:?}")))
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
    write_with(p, sheets, logo, options, &[], progress)
}

/// Comme [`write`], avec les pages `extra` après les feuilles (avant les attributions).
pub fn write_with(
    p: &Project,
    sheets: &[&Sheet],
    logo: Option<&[u8]>,
    options: &PdfOptions,
    extra: &[ExtraPage<'_>],
    progress: &mut dyn FnMut(usize) -> Result<(), PdfError>,
) -> Result<Vec<u8>, PdfError> {
    let pages: Vec<DocPage<'_, '_>> = sheets
        .iter()
        .map(|s| DocPage::Sheet(s))
        .chain(extra.iter().map(DocPage::Extra))
        .collect();
    write_document(p, &pages, logo, options, &[], progress)
}

/// Page d'un document assemblé : une feuille du projet ou une page de texte et d'images.
pub enum DocPage<'a, 'b> {
    Sheet(&'a Sheet),
    /// Feuille avec une légende au-dessus du cadre.
    Captioned(&'a Sheet, &'a str),
    Extra(&'a ExtraPage<'b>),
}

/// Signet PDF : titre et page visée (rang à partir de 0), au premier niveau.
pub struct Bookmark {
    pub title: String,
    pub page: usize,
}

/// PDF des pages `pages` dans l'ordre donné (feuilles et pages de texte mêlées), suivies des
/// attributions, avec les signets `bookmarks` (S11.4/REQ-08) ; `progress` reçoit le nombre de
/// feuilles écrites.
pub fn write_document(
    p: &Project,
    pages: &[DocPage<'_, '_>],
    logo: Option<&[u8]>,
    options: &PdfOptions,
    bookmarks: &[Bookmark],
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
    let mut meta = Metadata::new();
    // Export anonymisé (S11.9/REQ-04) : ni titre ni sujet.
    if !options.title.is_empty() {
        meta = meta.title(options.title.clone());
    }
    if !options.subject.is_empty() {
        meta = meta.description(options.subject.clone());
    }
    meta = meta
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
    let face =
        skrifa::FontRef::new(FONT).map_err(|_| PdfError("police intégrée illisible".into()))?;
    let shared = Shared {
        font,
        face,
        style: sheet_style(),
        logo,
        dpi: options.image_dpi.max(1),
    };
    let mut keys = Vec::new();
    let mut groups = Vec::new();
    let mut done = 0;
    for item in pages {
        match item {
            DocPage::Sheet(_) | DocPage::Captioned(..) => {
                let (sheet, caption) = match item {
                    DocPage::Captioned(s, c) => (*s, Some(*c)),
                    DocPage::Sheet(s) => (*s, None),
                    DocPage::Extra(_) => unreachable!(),
                };
                let layers = options.layers.then_some(&mut keys);
                groups.push(page(&mut doc, p, sheet, &shared, layers, caption)?);
                done += 1;
                progress(done)?;
            }
            DocPage::Extra(extra) => {
                text_page(&mut doc, &shared, extra)?;
                groups.push(Vec::new());
            }
        }
    }
    for _ in 0..attribution_pages(&mut doc, p, &shared, &options.language)? {
        groups.push(Vec::new());
    }
    if !bookmarks.is_empty() {
        let mut outline = krilla::outline::Outline::new();
        for b in bookmarks {
            outline.push_child(krilla::outline::OutlineNode::new(
                b.title.clone(),
                krilla::destination::XyzDestination::new(b.page, KPoint::from_xy(0.0, 0.0)),
            ));
        }
        doc.set_outline(outline);
    }
    let pdf = doc.finish().map_err(|e| PdfError(format!("{e:?}")))?;
    if !options.layers {
        return Ok(pdf);
    }
    let names: Vec<String> = keys
        .iter()
        .map(|k| layer_name(&options.language, k))
        .collect();
    optional_content(&pdf, &groups, &names)
}

/// Nom affiché du calque d'une catégorie : clé `pdf-layer-<catégorie>` des traductions, sinon
/// la catégorie elle-même.
pub fn layer_name(language: &str, key: &str) -> String {
    let id = format!("pdf-layer-{}", key.replace('_', "-"));
    if plancraft_commands::i18n::has_key(language, &id)
        || plancraft_commands::i18n::has_key("fr", &id)
    {
        plancraft_commands::i18n::translate(language, &id, &serde_json::Map::new())
    } else {
        key.to_owned()
    }
}

/// Position des objets du PDF : `(numéro, début, fin)`, triés par position. Le PDF de krilla a
/// une table de références classique et ses objets se suivent : un objet s'arrête où commence
/// le suivant (ou la table).
fn object_spans(pdf: &[u8]) -> Result<Vec<(u32, usize, usize)>, PdfError> {
    let bad = || PdfError("calques : table des références illisible".into());
    let tail = &pdf[pdf.len().saturating_sub(64)..];
    let tail = std::str::from_utf8(tail).map_err(|_| bad())?;
    let xref: usize = tail
        .split("startxref")
        .nth(1)
        .and_then(|t| t.split_whitespace().next())
        .and_then(|n| n.parse().ok())
        .ok_or_else(bad)?;
    let table = pdf.get(xref..).ok_or_else(bad)?;
    let end = find(table, b"trailer").ok_or_else(bad)?;
    let table = std::str::from_utf8(&table[..end]).map_err(|_| bad())?;
    let mut lines = table.lines().map(str::trim).filter(|l| !l.is_empty());
    if lines.next() != Some("xref") {
        return Err(bad());
    }
    let mut spans = Vec::new();
    let mut number = 0u32;
    for line in lines {
        let parts: Vec<&str> = line.split_whitespace().collect();
        match parts.as_slice() {
            [first, _count] => number = first.parse().map_err(|_| bad())?,
            [offset, _gen, kind] => {
                if *kind == "n" {
                    spans.push((number, offset.parse::<usize>().map_err(|_| bad())?, 0));
                }
                number += 1;
            }
            _ => return Err(bad()),
        }
    }
    spans.sort_by_key(|s| s.1);
    for i in 0..spans.len() {
        spans[i].2 = spans.get(i + 1).map_or(xref, |n| n.1);
    }
    Ok(spans)
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// Chaîne de texte PDF en UTF-16BE (`<FEFF…>`).
fn text_string(s: &str) -> String {
    let mut out = String::from("<FEFF");
    for u in s.encode_utf16() {
        out.push_str(&format!("{u:04X}"));
    }
    out.push('>');
    out
}

/// Calques PDF (contenu optionnel, REQ-07), ajoutés après coup au PDF de krilla qui ne sait pas
/// les écrire : un groupe de contenu optionnel par nom de `names`, rattaché à chaque XObject de
/// groupe que la page dessine (`groups[page][i]` : calque du i-ème `Do` du flux de la page),
/// et la liste des calques dans le catalogue, tous visibles à l'ouverture.
fn optional_content(
    pdf: &[u8],
    groups: &[Vec<usize>],
    names: &[String],
) -> Result<Vec<u8>, PdfError> {
    use hayro_syntax::content::ops::TypedInstruction;
    let bad = |what: &str| PdfError(format!("calques : {what}"));
    let doc = hayro_syntax::Pdf::new(pdf.to_vec()).map_err(|e| bad(&format!("{e:?}")))?;
    let pages = doc.pages();
    if pages.len() != groups.len() {
        return Err(bad("nombre de pages inattendu"));
    }
    // XObject → calque.
    let mut owner: std::collections::BTreeMap<u32, usize> = Default::default();
    for (page, layers) in pages.iter().zip(groups) {
        let xobjects = &page.resources().x_objects;
        let mut ops = page.typed_operations();
        let mut found = Vec::new();
        while let Some(op) = ops.next() {
            if let TypedInstruction::XObject(x) = op {
                let r = xobjects
                    .get_ref(x.0.as_ref())
                    .ok_or_else(|| bad("XObject sans référence"))?;
                found.push(r.obj_number);
            }
        }
        if found.len() != layers.len() {
            return Err(bad("groupes de la page inattendus"));
        }
        for (obj, layer) in found.into_iter().zip(layers) {
            owner.entry(obj).or_insert(*layer);
        }
    }
    let root = doc.xref().root_id().obj_number;
    drop(doc);
    let spans = object_spans(pdf)?;
    let size = spans.iter().map(|s| s.0).max().unwrap_or(0) + 1;
    let ocg = |layer: usize| size + layer as u32;
    let all = (0..names.len())
        .map(|l| format!("{} 0 R", ocg(l)))
        .collect::<Vec<_>>()
        .join(" ");
    let first = spans.first().map_or(pdf.len(), |s| s.1);
    let mut out = pdf[..first].to_vec();
    let mut offsets: Vec<(u32, usize)> = Vec::new();
    for &(number, start, end) in &spans {
        let bytes = &pdf[start..end];
        let extra = if number == root {
            Some(format!(
                "/OCProperties<</OCGs[{all}]/D<</Name{}/Order[{all}]/ON[{all}]/OFF[]>>>>",
                text_string("PlanCraft")
            ))
        } else {
            owner.get(&number).map(|l| format!("/OC {} 0 R", ocg(*l)))
        };
        offsets.push((number, out.len()));
        match extra {
            Some(extra) => {
                let at = find(bytes, b"<<").ok_or_else(|| bad("objet sans dictionnaire"))? + 2;
                out.extend_from_slice(&bytes[..at]);
                out.extend_from_slice(extra.as_bytes());
                out.extend_from_slice(&bytes[at..]);
            }
            None => out.extend_from_slice(bytes),
        }
    }
    for (l, name) in names.iter().enumerate() {
        offsets.push((ocg(l), out.len()));
        out.extend_from_slice(
            format!(
                "{} 0 obj\n<</Type/OCG/Name{}>>\nendobj\n\n",
                ocg(l),
                text_string(name)
            )
            .as_bytes(),
        );
    }
    // Nouvelle table : une entrée par numéro, libre si l'objet n'existe pas.
    let total = size + names.len() as u32;
    let mut at = vec![None; total as usize];
    for (n, o) in offsets {
        at[n as usize] = Some(o);
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {total}\n").as_bytes());
    for (n, o) in at.iter().enumerate() {
        let line = match o {
            Some(o) => format!("{o:010} 00000 n\r\n"),
            None if n == 0 => "0000000000 65535 f\r\n".to_owned(),
            None => "0000000000 00000 f\r\n".to_owned(),
        };
        out.extend_from_slice(line.as_bytes());
    }
    let old = spans.last().map_or(0, |s| s.2);
    let trailer = &pdf[old..];
    let start = find(trailer, b"trailer").ok_or_else(|| bad("pas de trailer"))?;
    let stop = find(trailer, b"startxref").ok_or_else(|| bad("pas de startxref"))?;
    let dict = std::str::from_utf8(&trailer[start..stop]).map_err(|_| bad("trailer illisible"))?;
    let size_at = dict
        .find("/Size")
        .ok_or_else(|| bad("trailer sans /Size"))?
        + 5;
    let digits = dict[size_at..]
        .trim_start()
        .chars()
        .take_while(char::is_ascii_digit)
        .count();
    let skip = dict[size_at..].len() - dict[size_at..].trim_start().len();
    let dict = format!(
        "{} {total}{}",
        &dict[..size_at],
        &dict[size_at + skip + digits..]
    );
    out.extend_from_slice(dict.as_bytes());
    out.extend_from_slice(format!("startxref\n{xref}\n%%EOF").as_bytes());
    Ok(out)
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
    /// Export anonymisé (S11.9) : nom, adresses, téléphone, courriel et références cadastrales
    /// du client remplacés par des libellés neutres ; métadonnées sans titre, sujet ni auteur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anonymize: Option<bool>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ExportPdfOutput {
    pub path: String,
    /// Nombre de pages : une par feuille, plus les pages d'attributions des objets sous une
    /// licence à attribution (S14.4/REQ-11).
    pub pages: usize,
    pub bytes: u64,
    /// Export anonymisé : champs personnels retirés (`export.anonymize_preview`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub removed_fields: Option<Vec<String>>,
}

fn invalid(path: &str, detail: &str) -> CommandError {
    CommandError::new(plancraft_commands::codes::INVALID_INPUT)
        .param("command", ExportPdf::NAME)
        .param("field", path.to_owned())
        .param("detail", detail.to_owned())
        .at(path.to_owned())
}

/// Date `[année, mois, jour, heure, minute, seconde]` d'un horodatage ISO 8601.
pub(crate) fn date_parts(ts: &str) -> [u16; 6] {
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

/// Feuilles demandées, dans l'ordre donné ; absent : toutes. `path` situe une feuille inconnue.
pub(crate) fn chosen_sheets<'p>(
    p: &'p Project,
    ids: Option<&[ProjectId]>,
    path: &str,
) -> Result<Vec<&'p Sheet>, CommandError> {
    let Some(ids) = ids else {
        return Ok(p.sheets.iter().collect());
    };
    ids.iter()
        .enumerate()
        .map(|(i, id)| {
            plancraft_commands::sheet::find(p, *id).map_err(|_| {
                plancraft_commands::sheet::sheet_not_found(*id).at(format!("{path}/{i}"))
            })
        })
        .collect()
}

/// PDF des feuilles `sheets` de `p`, projet de `d` anonymisé ou non ; `key` : étape publiée.
/// L'échec d'écriture rend une erreur `io_error` sans chemin.
pub(crate) fn sheets_pdf(
    ws: &Workspace,
    d: &plancraft_commands::project::Document,
    p: &Project,
    sheets: &[&Sheet],
    input: &ExportPdfInput,
    key: &str,
) -> Result<Vec<u8>, CommandError> {
    let anonymize = input.anonymize.unwrap_or(false);
    let tr = |key: &str, project: &str| {
        let mut m = serde_json::Map::new();
        m.insert("project".into(), project.into());
        plancraft_commands::i18n::translate(&p.language, key, &m)
    };
    let options = PdfOptions {
        image_dpi: input.image_dpi.unwrap_or(DEFAULT_IMAGE_DPI),
        pdfa: input.pdfa.unwrap_or(false),
        title: if anonymize {
            String::new()
        } else {
            p.name.clone()
        },
        author: p
            .info
            .designer
            .as_ref()
            .and_then(|d| d.company_name.clone())
            .filter(|_| !anonymize),
        subject: if anonymize {
            String::new()
        } else {
            tr("export-pdf-subject", &p.name)
        },
        language: p.language.clone(),
        date: date_parts(&ws.now().0),
        layers: input.layers.unwrap_or(false),
    };
    let logo = p
        .info
        .designer
        .as_ref()
        .and_then(|d| d.logo_asset_id.as_ref())
        .and_then(|id| d.assets.get(id))
        .map(|b| b.as_slice());
    ws.progress(0, key)?;
    let total = sheets.len();
    let mut cancelled: Option<CommandError> = None;
    let bytes = write(p, sheets, logo, &options, &mut |done| {
        ws.progress((done * 95 / total) as u8, key).map_err(|e| {
            let msg = e.code.clone();
            cancelled = Some(e);
            PdfError(msg)
        })
    });
    if let Some(e) = cancelled {
        return Err(e);
    }
    bytes.map_err(|e| {
        CommandError::new("io_error")
            .param("path", input.path.clone())
            .param("detail", e.0)
    })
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
        let anonymize = input.anonymize.unwrap_or(false);
        let anonymized = anonymize.then(|| plancraft_commands::anonymize::anonymize(&d.project));
        let p = anonymized.as_ref().map_or(&d.project, |(q, _)| q);
        let sheets = chosen_sheets(p, input.sheet_ids.as_deref(), "/sheet_ids")?;
        if sheets.is_empty() {
            return Err(invalid("/sheet_ids", "aucune feuille à exporter"));
        }
        let total = sheets.len();
        let language = p.language.clone();
        let bytes = sheets_pdf(ws, d, p, &sheets, &input, Self::SUMMARY_KEY)?;
        ws.env()
            .write_file_atomic(&input.path, &bytes)
            .map_err(|e| e.into_command_error())?;
        ws.progress(100, Self::SUMMARY_KEY)?;
        Ok(ExportPdfOutput {
            path: input.path,
            pages: total + attribution_page_count(p, &language),
            bytes: bytes.len() as u64,
            removed_fields: anonymized.map(|(_, r)| r),
        })
    }
}
