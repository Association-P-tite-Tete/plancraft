//! Lecture des fonds de plan (S12.1) : images matricielles (PNG, JPEG, TIFF, WebP) et pages de
//! PDF, rasterisées par `hayro` (MIT OR Apache-2.0, pur Rust, compilable en wasm32).
//!
//! Une page de PDF est mesurée en pixels à [`PDF_DPI`] points par pouce : c'est le repère des
//! points de calage. Le rendu peut la rasteriser plus finement (zoom, REQ-09) avec
//! [`rasterize_pdf`] et un facteur d'échelle.

use std::sync::Arc;

use hayro::hayro_interpret::font::GlyphRun;
use hayro::hayro_interpret::util::TransformExt;
use hayro::hayro_interpret::{
    interpret_page, BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image,
    ImageDrawProps, InterpreterCache, InterpreterSettings, SoftMask,
};
use hayro::hayro_syntax::Pdf;
use hayro::kurbo::{Affine, BezPath, PathEl, Point, Rect};
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings};

/// Résolution de référence d'une page de PDF : pixels par pouce (1 point = 1/72 pouce).
pub const PDF_DPI: f64 = 150.0;

/// Pixels de référence par point PDF.
pub fn pdf_px_per_pt() -> f64 {
    PDF_DPI / 72.0
}

/// Côté maximal d'une image rasterisée (limite des textures et de la mémoire).
pub const MAX_RASTER_SIDE: u32 = 8192;

/// Format reconnu d'après les premiers octets du fichier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Png,
    Jpeg,
    Tiff,
    Webp,
    Pdf,
}

impl Kind {
    /// Type de média du fichier d'origine.
    pub fn media_type(self) -> &'static str {
        match self {
            Kind::Png => "image/png",
            Kind::Jpeg => "image/jpeg",
            Kind::Tiff => "image/tiff",
            Kind::Webp => "image/webp",
            Kind::Pdf => "application/pdf",
        }
    }
}

/// Reconnaît le format par sa signature ; `None` pour un format refusé (GIF, BMP…).
pub fn sniff(bytes: &[u8]) -> Option<Kind> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(Kind::Png)
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(Kind::Jpeg)
    } else if bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*") {
        Some(Kind::Tiff)
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some(Kind::Webp)
    } else if bytes.starts_with(b"%PDF-") {
        Some(Kind::Pdf)
    } else {
        None
    }
}

/// Erreur de lecture d'un fond de plan.
#[derive(Debug, Clone, PartialEq)]
pub enum UnderlayError {
    /// Format non reconnu ou refusé.
    Unsupported,
    /// Page absente du PDF (`pages` : nombre de pages).
    PageNotFound { page: u32, pages: u32 },
    /// Fichier illisible (contenu abîmé).
    Invalid(String),
    /// Image entière mais trop grande pour être décodée ; `max_megapixels` : millions de pixels
    /// admis pour ses couleurs ; `grey` : déjà en niveaux de gris.
    TooLarge {
        width: u32,
        height: u32,
        max_megapixels: u32,
        grey: bool,
    },
}

impl std::fmt::Display for UnderlayError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unsupported => write!(f, "format non pris en charge"),
            Self::PageNotFound { page, pages } => {
                write!(f, "page {page} absente ({pages} pages)")
            }
            Self::Invalid(e) => write!(f, "fichier illisible : {e}"),
            Self::TooLarge {
                width,
                height,
                max_megapixels,
                ..
            } => write!(
                f,
                "image trop grande : {width} × {height} pixels, {max_megapixels} millions admis"
            ),
        }
    }
}

impl std::error::Error for UnderlayError {}

/// Image RGBA 8 bits non prémultipliée, lignes de haut en bas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Raster {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Raster {
    /// Encodage PNG (stockage d'un TIFF converti).
    pub fn to_png(&self) -> Vec<u8> {
        let mut out = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_raw(self.width, self.height, self.rgba.clone())
            .expect("taille cohérente")
            .write_to(&mut out, image::ImageFormat::Png)
            .expect("encodage PNG");
        out.into_inner()
    }

    /// Image réduite pour que son plus grand côté ne dépasse pas `max` (sinon inchangée).
    pub fn fit(self, max: u32) -> Raster {
        let side = self.width.max(self.height);
        if side <= max {
            return self;
        }
        let k = f64::from(max) / f64::from(side);
        let (w, h) = (
            ((f64::from(self.width) * k).round() as u32).max(1),
            ((f64::from(self.height) * k).round() as u32).max(1),
        );
        let img = image::RgbaImage::from_raw(self.width, self.height, self.rgba)
            .expect("taille cohérente");
        let small = image::imageops::resize(&img, w, h, image::imageops::FilterType::Triangle);
        Raster {
            width: w,
            height: h,
            rgba: small.into_raw(),
        }
    }
}

fn image_format(bytes: &[u8]) -> Result<image::ImageFormat, UnderlayError> {
    Ok(match sniff(bytes) {
        Some(Kind::Png) => image::ImageFormat::Png,
        Some(Kind::Jpeg) => image::ImageFormat::Jpeg,
        Some(Kind::Tiff) => image::ImageFormat::Tiff,
        Some(Kind::Webp) => image::ImageFormat::WebP,
        Some(Kind::Pdf) | None => return Err(UnderlayError::Unsupported),
    })
}

/// Mémoire que prennent au plus les pixels d'une image décodée, dans son propre format : 512 Mio,
/// soit 178 millions de pixels en couleur ou 536 en niveaux de gris.
pub const MAX_DECODED_BYTES: u64 = 512 * 1024 * 1024;

/// Ouvre une image pour la décoder en entier. Refusée d'après son en-tête si elle dépasse
/// [`MAX_DECODED_BYTES`].
fn open(bytes: &[u8]) -> Result<impl image::ImageDecoder + '_, UnderlayError> {
    use image::ImageDecoder;
    let mut decoder =
        image::ImageReader::with_format(std::io::Cursor::new(bytes), image_format(bytes)?)
            .into_decoder()
            .map_err(invalid)?;
    let total = decoder.total_bytes();
    if total > MAX_DECODED_BYTES {
        let (width, height) = decoder.dimensions();
        let per_pixel = u64::from(decoder.color_type().bytes_per_pixel());
        return Err(UnderlayError::TooLarge {
            width,
            height,
            max_megapixels: (MAX_DECODED_BYTES / per_pixel / 1_000_000) as u32,
            grey: !decoder.color_type().has_color(),
        });
    }
    // La limite s'ajoute aux pixels, déjà comptés : elle borne ce que le décodeur garde à côté, au
    // plus une bande du fichier et de quoi convertir ses couleurs (TIFF).
    let mut limits = image::Limits::no_limits();
    limits.max_alloc = Some(total * 2 + bytes.len() as u64 + 1024 * 1024);
    decoder.set_limits(limits).map_err(invalid)?;
    Ok(decoder)
}

fn invalid(e: image::ImageError) -> UnderlayError {
    UnderlayError::Invalid(e.to_string())
}

fn to_raster(img: image::DynamicImage) -> Raster {
    let img = img.into_rgba8();
    Raster {
        width: img.width(),
        height: img.height(),
        rgba: img.into_raw(),
    }
}

/// Décode une image matricielle (PNG, JPEG, TIFF, WebP), pixels tels qu'ils sont enregistrés :
/// l'orientation notée par l'appareil photo est ignorée (voir [`decode_upright`]).
pub fn decode_image(bytes: &[u8]) -> Result<Raster, UnderlayError> {
    let img = image::DynamicImage::from_decoder(open(bytes)?).map_err(invalid)?;
    Ok(to_raster(img))
}

/// Image réduite pour que son grand côté tienne en `max` pixels, redressée d'après l'orientation
/// notée par l'appareil photo (EXIF) ; une image plus petite garde sa taille.
pub fn reduced_image(bytes: &[u8], max: u32) -> Result<Raster, UnderlayError> {
    reduced(bytes, max).map(to_raster)
}

/// Comme [`reduced_image`], dans les couleurs du fichier.
fn reduced(bytes: &[u8], max: u32) -> Result<image::DynamicImage, UnderlayError> {
    use image::ImageDecoder;
    let mut decoder = open(bytes)?;
    let orientation = decoder.orientation().map_err(invalid)?;
    let mut img = image::DynamicImage::from_decoder(decoder).map_err(invalid)?;
    if img.width().max(img.height()) > max {
        img = img.thumbnail(max, max);
    }
    img.apply_orientation(orientation);
    Ok(img)
}

/// Orientation notée dans l'image (EXIF) ; aucune si elle est absente ou illisible.
pub(crate) fn orientation(bytes: &[u8]) -> Result<image::metadata::Orientation, UnderlayError> {
    use image::ImageDecoder;
    let mut decoder =
        image::ImageReader::with_format(std::io::Cursor::new(bytes), image_format(bytes)?)
            .into_decoder()
            .map_err(|e| UnderlayError::Invalid(e.to_string()))?;
    Ok(decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms))
}

/// Comme [`decode_image`], redressée comme dans une visionneuse (EXIF).
pub fn decode_upright(bytes: &[u8]) -> Result<Raster, UnderlayError> {
    reduced_image(bytes, u32::MAX)
}

/// Dimensions d'une image redressée (EXIF), lues dans son en-tête.
pub fn upright_size(bytes: &[u8]) -> Result<(u32, u32), UnderlayError> {
    use image::metadata::Orientation as O;
    let (w, h) = image_size(bytes)?;
    Ok(match orientation(bytes)? {
        O::Rotate90 | O::Rotate270 | O::Rotate90FlipH | O::Rotate270FlipH => (h, w),
        O::NoTransforms | O::Rotate180 | O::FlipHorizontal | O::FlipVertical => (w, h),
    })
}

/// Qualité d'une photo JPEG enregistrée redressée.
const UPRIGHT_JPEG_QUALITY: u8 = 92;

/// Octets de la même image dont les pixels sont à l'endroit, sans orientation à appliquer :
/// inchangés si l'image n'en note pas. Erreur : image trop grande, ou à redresser et illisible.
pub fn upright(bytes: &[u8]) -> Result<std::borrow::Cow<'_, [u8]>, UnderlayError> {
    if matches!(orientation(bytes), Ok(o) if o != image::metadata::Orientation::NoTransforms) {
        return encode_again(bytes).map(Into::into);
    }
    match open(bytes) {
        Err(e @ UnderlayError::TooLarge { .. }) => Err(e),
        _ => Ok(bytes.into()),
    }
}

/// Encodage JPEG d'une image gardée dans le projet à la place de son fichier.
fn fine_jpeg(img: image::DynamicImage) -> Result<Vec<u8>, UnderlayError> {
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, UPRIGHT_JPEG_QUALITY)
        .encode_image(&img.into_rgb8())
        .map_err(invalid)?;
    Ok(out)
}

/// Pixels redressés de `bytes`, encodés de nouveau : JPEG pour un JPEG, WebP pour un WebP, PNG
/// sans perte sinon. Les couleurs restent celles du fichier : un scan sans transparence n'en prend
/// pas, sinon il dépasserait à sa relecture la limite qu'il tenait à l'entrée.
pub fn encode_again(bytes: &[u8]) -> Result<Vec<u8>, UnderlayError> {
    let img = reduced(bytes, u32::MAX)?;
    let format = match sniff(bytes) {
        Some(Kind::Jpeg) => return fine_jpeg(img),
        Some(Kind::Webp) => image::ImageFormat::WebP,
        _ => image::ImageFormat::Png,
    };
    // Couleurs en virgule flottante (TIFF) : aucun des deux formats ne les écrit.
    let img = match img {
        image::DynamicImage::ImageRgb32F(_) => img.into_rgb8().into(),
        image::DynamicImage::ImageRgba32F(_) => img.into_rgba8().into(),
        img => img,
    };
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, format).map_err(invalid)?;
    Ok(out.into_inner())
}

/// Grand côté d'une photo gardée sans ses métadonnées, en pixels : une page A4 à 300 points par
/// pouce.
const PHOTO_PX: u32 = 3508;

/// Photo sans rien de ce que l'appareil y a noté (position GPS, date, modèle) : seuls ses pixels,
/// redressés, sont gardés. JPEG pour un JPEG, PNG pour le reste ; erreur pour un fichier qui n'est
/// pas une image lisible.
pub fn clean_photo(bytes: &[u8]) -> Result<Vec<u8>, UnderlayError> {
    let kind = match sniff(bytes) {
        Some(Kind::Pdf) | None => return Err(UnderlayError::Unsupported),
        Some(Kind::Jpeg) => {
            whole_jpeg(bytes)?;
            Kind::Jpeg
        }
        Some(_) => Kind::Png,
    };
    Ok(encode_image(&reduced_image(bytes, PHOTO_PX)?, kind))
}

/// Refuse un JPEG coupé : le décodeur en complète la fin en gris sans rien dire.
pub(crate) fn whole_jpeg(bytes: &[u8]) -> Result<(), UnderlayError> {
    match jpeg_complete(bytes) {
        true => Ok(()),
        false => Err(UnderlayError::Invalid("unexpected end of file".into())),
    }
}

/// Le JPEG va jusqu'à sa marque de fin, segment après segment : la miniature de l'appareil photo a
/// la sienne, qui ne compte pas.
fn jpeg_complete(bytes: &[u8]) -> bool {
    let mut at = 2;
    loop {
        // Données de l'image, puis marque : `FF` suivi d'autre chose que 0 ou d'une reprise.
        while let Some(pair) = bytes.get(at..at + 2) {
            if pair[0] == 0xff && !matches!(pair[1], 0x00 | 0xd0..=0xd7 | 0xff) {
                break;
            }
            at += 1;
        }
        let Some(&marker) = bytes.get(at + 1) else {
            return false;
        };
        if marker == 0xd9 {
            return true;
        }
        let Some(size) = bytes.get(at + 2..at + 4) else {
            return false;
        };
        at += 2 + usize::from(u16::from_be_bytes([size[0], size[1]]));
    }
}

/// Dimensions d'une image matricielle, lues dans son en-tête.
pub fn image_size(bytes: &[u8]) -> Result<(u32, u32), UnderlayError> {
    let (w, h) = image::ImageReader::with_format(std::io::Cursor::new(bytes), image_format(bytes)?)
        .into_dimensions()
        .map_err(|e| UnderlayError::Invalid(e.to_string()))?;
    if w == 0 || h == 0 {
        return Err(UnderlayError::Invalid("image vide".into()));
    }
    Ok((w, h))
}

fn open_pdf(bytes: &[u8]) -> Result<Pdf, UnderlayError> {
    Pdf::new(Arc::new(bytes.to_vec())).map_err(|e| UnderlayError::Invalid(format!("{e:?}")))
}

fn page_index(pdf: &Pdf, page: u32) -> Result<usize, UnderlayError> {
    let pages = pdf.pages().len() as u32;
    if page == 0 || page > pages {
        return Err(UnderlayError::PageNotFound { page, pages });
    }
    Ok(page as usize - 1)
}

/// Nombre de pages d'un PDF.
pub fn pdf_page_count(bytes: &[u8]) -> Result<u32, UnderlayError> {
    Ok(open_pdf(bytes)?.pages().len() as u32)
}

/// Taille de la page `page` (à partir de 1) en pixels de référence ([`PDF_DPI`]), rotation de la
/// page appliquée.
pub fn pdf_page_size(bytes: &[u8], page: u32) -> Result<(u32, u32), UnderlayError> {
    let pdf = open_pdf(bytes)?;
    let i = page_index(&pdf, page)?;
    let (w, h) = pdf.pages()[i].render_dimensions();
    let k = pdf_px_per_pt();
    Ok((
        ((f64::from(w) * k).round() as u32).max(1),
        ((f64::from(h) * k).round() as u32).max(1),
    ))
}

/// Rasterise la page `page` sur fond blanc, à `factor` pixels par pixel de référence (1 : la
/// taille de [`pdf_page_size`] ; 4 : quatre fois plus fin). Le côté est limité à
/// [`MAX_RASTER_SIDE`].
pub fn rasterize_pdf(bytes: &[u8], page: u32, factor: f64) -> Result<Raster, UnderlayError> {
    let pdf = open_pdf(bytes)?;
    let i = page_index(&pdf, page)?;
    let p = &pdf.pages()[i];
    let (w, h) = p.render_dimensions();
    let side = f64::from(w.max(h).max(1.0));
    let scale = (pdf_px_per_pt() * factor).min(f64::from(MAX_RASTER_SIDE) / side) as f32;
    let cache = RenderCache::new();
    let pixmap = hayro::render(
        p,
        &cache,
        &InterpreterSettings::default(),
        &RenderSettings::default(),
        &PixmapSettings {
            x_scale: scale,
            y_scale: scale,
            bg_color: WHITE,
        },
    );
    // Fond blanc opaque : valeurs prémultipliées = valeurs directes.
    Ok(Raster {
        width: u32::from(pixmap.width()),
        height: u32::from(pixmap.height()),
        rgba: pixmap.data_as_u8_slice().to_vec(),
    })
}

/// Traits de la page `page` (tracés et contours de formes), en pixels de référence : segments
/// `[[u1, v1], [u2, v2]]`, courbes aplaties à un dixième de pixel (REQ-12). Le texte et les
/// images sont ignorés.
pub fn pdf_lines(bytes: &[u8], page: u32) -> Result<Vec<[[f64; 2]; 2]>, UnderlayError> {
    let pdf = open_pdf(bytes)?;
    let i = page_index(&pdf, page)?;
    let p = &pdf.pages()[i];
    let k = pdf_px_per_pt();
    let transform = Affine::scale(k) * p.initial_transform(true).to_kurbo();
    let (w, h) = p.render_dimensions();
    let target = Rect::new(0.0, 0.0, f64::from(w) * k, f64::from(h) * k);
    let cache = InterpreterCache::new();
    let mut ctx = Context::new(
        transform,
        target,
        &cache,
        p.xref(),
        InterpreterSettings::default(),
    );
    let mut device = Lines(Vec::new());
    interpret_page(p, &mut ctx, &mut device);
    Ok(device.0)
}

/// Appareil de dessin qui ne garde que les segments des tracés.
struct Lines(Vec<[[f64; 2]; 2]>);

impl Lines {
    fn add(&mut self, path: &BezPath, transform: Affine) {
        let mut start: Option<Point> = None;
        let mut last: Option<Point> = None;
        let push = |a: Point, b: Point, out: &mut Vec<[[f64; 2]; 2]>| {
            if (a - b).hypot() > 1e-6 {
                out.push([[a.x, a.y], [b.x, b.y]]);
            }
        };
        let mut flat = Vec::new();
        hayro::kurbo::flatten(transform * path.clone(), 0.1, |el| flat.push(el));
        for el in flat {
            match el {
                PathEl::MoveTo(p) => {
                    start = Some(p);
                    last = Some(p);
                }
                PathEl::LineTo(p) => {
                    if let Some(a) = last {
                        push(a, p, &mut self.0);
                    }
                    last = Some(p);
                }
                PathEl::ClosePath => {
                    if let (Some(a), Some(s)) = (last, start) {
                        push(a, s, &mut self.0);
                    }
                    last = start;
                }
                // Aplatissement : plus de courbes.
                PathEl::QuadTo(..) | PathEl::CurveTo(..) => {}
            }
        }
    }
}

impl<'a> Device<'a> for Lines {
    fn draw_path(&mut self, path: &BezPath, props: DrawProps<'a>, draw_mode: &DrawMode) {
        if !matches!(draw_mode, DrawMode::Invisible) {
            self.add(path, props.transform);
        }
    }
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_transparency_group(
        &mut self,
        _: f32,
        _: Option<SoftMask<'a>>,
        _: BlendMode,
        _: bool,
        _: bool,
    ) {
    }
    fn draw_glyph_run(&mut self, _: &GlyphRun<'_, 'a>, _: DrawProps<'a>, _: &DrawMode) {}
    fn draw_image(&mut self, _: Image<'a, '_>, _: ImageDrawProps<'a>) {}
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}
}

/// Texte d'une page de PDF : mot ou groupe de caractères posés sur une même ligne de base.
#[derive(Debug, Clone, PartialEq)]
pub struct PdfText {
    pub text: String,
    /// Milieu de la ligne de base du texte, en pixels de référence.
    pub position: [f64; 2],
    /// Direction d'écriture en degrés dans l'image (u vers la droite, v vers le bas), sens
    /// trigonométrique du dessin : 0 = de gauche à droite, 90 = de bas en haut.
    pub angle_deg: f64,
    /// Corps du texte (hauteur d'em), en pixels de référence.
    pub size: f64,
}

/// Textes de la page `page` (S13.1/REQ-03) : caractères dont le code Unicode est connu,
/// regroupés en mots par ligne de base (espacement inférieur à un demi-corps). Les textes
/// invisibles (couche de texte d'un scan reconnu) sont gardés.
pub fn pdf_texts(bytes: &[u8], page: u32) -> Result<Vec<PdfText>, UnderlayError> {
    let pdf = open_pdf(bytes)?;
    let i = page_index(&pdf, page)?;
    let p = &pdf.pages()[i];
    let k = pdf_px_per_pt();
    let transform = Affine::scale(k) * p.initial_transform(true).to_kurbo();
    let (w, h) = p.render_dimensions();
    let target = Rect::new(0.0, 0.0, f64::from(w) * k, f64::from(h) * k);
    let cache = InterpreterCache::new();
    let mut ctx = Context::new(
        transform,
        target,
        &cache,
        p.xref(),
        InterpreterSettings::default(),
    );
    let mut device = Texts(Vec::new());
    interpret_page(p, &mut ctx, &mut device);
    Ok(group_glyphs(device.0))
}

/// Caractère placé : origine, direction unitaire de la ligne de base, corps, avance.
#[derive(Debug, Clone)]
struct PlacedChar {
    text: String,
    origin: Point,
    dir: [f64; 2],
    size: f64,
}

struct Texts(Vec<PlacedChar>);

impl<'a> Device<'a> for Texts {
    fn draw_path(&mut self, _: &BezPath, _: DrawProps<'a>, _: &DrawMode) {}
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_transparency_group(
        &mut self,
        _: f32,
        _: Option<SoftMask<'a>>,
        _: BlendMode,
        _: bool,
        _: bool,
    ) {
    }
    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, 'a>, props: DrawProps<'a>, _: &DrawMode) {
        use hayro::hayro_interpret::hayro_cmap::BfString;
        for g in run.glyphs() {
            let Some(u) = g.as_unicode() else {
                continue;
            };
            let text = match u {
                BfString::Char(c) => c.to_string(),
                BfString::String(s) => s,
            };
            // Glyphes en 1/1000 d'em.
            let t = props.transform * g.transform();
            let origin = t * Point::ZERO;
            let x = t * Point::new(1000.0, 0.0) - origin;
            let y = t * Point::new(0.0, 1000.0) - origin;
            let size = y.hypot();
            if size < 1e-9 || x.hypot() < 1e-9 {
                continue;
            }
            self.0.push(PlacedChar {
                text,
                origin,
                dir: [x.x / x.hypot(), x.y / x.hypot()],
                size,
            });
        }
    }
    fn draw_image(&mut self, _: Image<'a, '_>, _: ImageDrawProps<'a>) {}
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}
}

/// Regroupe les caractères, dans l'ordre du flux, en mots : même direction, même ligne de
/// base, écart avec le précédent inférieur à un demi-corps (un espace coupe le mot).
fn group_glyphs(chars: Vec<PlacedChar>) -> Vec<PdfText> {
    let mut out = Vec::new();
    let mut word: Vec<PlacedChar> = Vec::new();
    let flush = |word: &mut Vec<PlacedChar>, out: &mut Vec<PdfText>| {
        if word.is_empty() {
            return;
        }
        let first = &word[0];
        let last = &word[word.len() - 1];
        let text: String = word.iter().map(|c| c.text.as_str()).collect();
        let size = word.iter().map(|c| c.size).sum::<f64>() / word.len() as f64;
        // Fin du dernier caractère estimée à un demi-corps de son origine.
        let end = last.origin + hayro::kurbo::Vec2::new(last.dir[0], last.dir[1]) * (size * 0.5);
        let mid = first.origin.midpoint(end);
        // Repère de l'image : v vers le bas ; angle dans le sens trigonométrique du dessin.
        let angle = (-first.dir[1]).atan2(first.dir[0]).to_degrees();
        out.push(PdfText {
            text,
            position: [mid.x, mid.y],
            angle_deg: (angle * 1000.0).round() / 1000.0,
            size,
        });
        word.clear();
    };
    for c in chars {
        let blank = c.text.trim().is_empty();
        let joins = word.last().is_some_and(|p| {
            let same_dir = p.dir[0] * c.dir[0] + p.dir[1] * c.dir[1] > 0.999;
            let v = c.origin - p.origin;
            let along = v.x * p.dir[0] + v.y * p.dir[1];
            let across = (v.x * p.dir[1] - v.y * p.dir[0]).abs();
            same_dir && across < 0.2 * p.size && along > -0.1 * p.size && along < p.size
        });
        if !joins || blank {
            flush(&mut word, &mut out);
        }
        if !blank {
            word.push(c);
        }
    }
    flush(&mut word, &mut out);
    out
}

/// PDF minimal d'une page par entrée : taille en points et flux de contenu (ex.
/// `"0 0 m 100 0 l S"`). Sert aux tests et aux exemples.
#[doc(hidden)]
pub fn minimal_pdf(pages: &[([f64; 2], &str)]) -> Vec<u8> {
    pdf_with_resources(pages, "<< >>")
}

/// Comme [`minimal_pdf`], avec la police standard Helvetica nommée `/F1` (textes de test :
/// `"BT /F1 12 Tf 100 200 Td (4,25) Tj ET"`).
#[doc(hidden)]
pub fn minimal_pdf_with_font(pages: &[([f64; 2], &str)]) -> Vec<u8> {
    pdf_with_resources(
        pages,
        "<< /Font << /F1 << /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >> >> >>",
    )
}

fn pdf_with_resources(pages: &[([f64; 2], &str)], resources: &str) -> Vec<u8> {
    let mut objects: Vec<String> = Vec::new();
    let n = pages.len();
    // 1 : catalogue ; 2 : arbre des pages ; puis, par page, la page et son contenu.
    objects.push("<< /Type /Catalog /Pages 2 0 R >>".into());
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 3 + 2 * i)).collect();
    objects.push(format!(
        "<< /Type /Pages /Kids [{}] /Count {n} >>",
        kids.join(" ")
    ));
    for (i, (size, content)) in pages.iter().enumerate() {
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Contents {} 0 R /Resources {resources} >>",
            size[0],
            size[1],
            4 + 2 * i
        ));
        objects.push(format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len() + 1
        ));
    }
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (i, o) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for off in offsets {
        out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

/// Fichier PNG ou TIFF de quelques octets qui annonce 600 000 pixels de côté (essais).
pub fn oversized(kind: Kind) -> Vec<u8> {
    const SIDE: u32 = 600_000;
    let one = Raster {
        width: 1,
        height: 1,
        rgba: vec![255; 4],
    };
    let mut bytes = encode_image(&one, kind);
    if kind == Kind::Png {
        bytes[16..20].copy_from_slice(&SIDE.to_be_bytes());
        bytes[20..24].copy_from_slice(&SIDE.to_be_bytes());
        let crc = crate::metadata::crc32(&bytes[12..29]);
        bytes[29..33].copy_from_slice(&crc.to_be_bytes());
        return bytes;
    }
    // Répertoire TIFF : largeur (256), hauteur (257) et lignes par bande (278).
    let ifd = u32::from_le_bytes(bytes[4..8].try_into().expect("quatre octets")) as usize;
    let count = usize::from(u16::from_le_bytes([bytes[ifd], bytes[ifd + 1]]));
    for entry in (0..count).map(|i| ifd + 2 + 12 * i) {
        if matches!(
            u16::from_le_bytes([bytes[entry], bytes[entry + 1]]),
            256 | 257 | 278
        ) {
            bytes[entry + 2..entry + 4].copy_from_slice(&4u16.to_le_bytes());
            bytes[entry + 8..entry + 12].copy_from_slice(&SIDE.to_le_bytes());
        }
    }
    bytes
}

/// Encode une image RGBA dans le format `kind`, image seulement.
pub fn encode_image(raster: &Raster, kind: Kind) -> Vec<u8> {
    let format = match kind {
        Kind::Png => image::ImageFormat::Png,
        Kind::Jpeg => image::ImageFormat::Jpeg,
        Kind::Tiff => image::ImageFormat::Tiff,
        Kind::Webp => image::ImageFormat::WebP,
        Kind::Pdf => panic!("PDF : voir minimal_pdf"),
    };
    let img = image::RgbaImage::from_raw(raster.width, raster.height, raster.rgba.clone())
        .expect("taille cohérente");
    let mut out = std::io::Cursor::new(Vec::new());
    if kind == Kind::Jpeg {
        image::DynamicImage::ImageRgba8(img)
            .into_rgb8()
            .write_to(&mut out, format)
            .expect("encodage");
    } else {
        img.write_to(&mut out, format).expect("encodage");
    }
    out.into_inner()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raster(w: u32, h: u32) -> Raster {
        Raster {
            width: w,
            height: h,
            rgba: (0..w * h)
                .flat_map(|i| [(i % 256) as u8, 0, 0, 255])
                .collect(),
        }
    }

    #[test]
    fn chaque_format_image_est_reconnu_et_decode() {
        for kind in [Kind::Png, Kind::Jpeg, Kind::Tiff, Kind::Webp] {
            let bytes = encode_image(&raster(5, 3), kind);
            assert_eq!(sniff(&bytes), Some(kind), "{kind:?}");
            assert_eq!(image_size(&bytes).unwrap(), (5, 3), "{kind:?}");
        }
        assert_eq!(sniff(b"GIF89a......"), None);
        assert_eq!(decode_image(b"GIF89a"), Err(UnderlayError::Unsupported));
    }

    /// Photo JPEG 40 × 20, moitié gauche rouge, moitié droite bleue, avec l'orientation EXIF `o`.
    fn photo(o: u8) -> Vec<u8> {
        let img = Raster {
            width: 40,
            height: 20,
            rgba: (0..800)
                .flat_map(|i| {
                    if i % 40 < 20 {
                        [255, 0, 0, 255]
                    } else {
                        [0, 0, 255, 255]
                    }
                })
                .collect(),
        };
        let jpeg = encode_image(&img, Kind::Jpeg);
        let mut exif =
            b"\xff\xe1\x00\x22Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0".to_vec();
        exif.extend([o, 0, 0, 0, 0, 0, 0]);
        [&jpeg[..2], &exif, &jpeg[2..]].concat()
    }

    #[test]
    fn photo_sans_metadonnees() {
        let clean = clean_photo(&photo(6)).unwrap();
        assert_eq!(sniff(&clean), Some(Kind::Jpeg));
        assert!(!clean.windows(4).any(|w| w == b"Exif"));
        // Redressée dans ses pixels : la note de l'appareil n'est plus là pour le dire.
        assert_eq!(image_size(&clean).unwrap(), (20, 40));
        let px = &decode_image(&clean).unwrap().rgba[(5 * 20 + 10) * 4..][..3];
        assert!(px[0] > 200 && px[2] < 60, "{px:?}");
        let big = encode_image(&raster(PHOTO_PX + 500, 20), Kind::Webp);
        let small = clean_photo(&big).unwrap();
        assert_eq!(sniff(&small), Some(Kind::Png));
        assert_eq!(image_size(&small).unwrap().0, PHOTO_PX);
        assert_eq!(clean_photo(b"texte"), Err(UnderlayError::Unsupported));
        // Photo coupée pendant l'envoi.
        for kind in [Kind::Jpeg, Kind::Png, Kind::Webp] {
            let whole = encode_image(&raster(60, 40), kind);
            assert!(clean_photo(&whole).is_ok(), "{kind:?}");
            assert!(clean_photo(&whole[..whole.len() / 2]).is_err(), "{kind:?}");
        }
        let cut = photo(6);
        assert!(clean_photo(&cut[..cut.len() - 2]).is_err());
        assert!(clean_photo(&minimal_pdf(&[([10.0, 10.0], "a")])).is_err());
    }

    #[test]
    fn photo_redressee_comme_dans_une_visionneuse() {
        // Téléphone tenu debout (orientation 6) : la gauche des pixels est en haut de l'image.
        let raw = photo(6);
        assert_eq!(image_size(&raw).unwrap(), (40, 20));
        assert_eq!(upright_size(&raw).unwrap(), (20, 40));
        let same = upright(&raw).unwrap();
        for r in [decode_upright(&raw).unwrap(), decode_image(&same).unwrap()] {
            assert_eq!((r.width, r.height), (20, 40));
            let px = |x: usize, y: usize| &r.rgba[(y * 20 + x) * 4..][..3];
            assert!(px(10, 5)[0] > 200 && px(10, 5)[2] < 60, "{:?}", px(10, 5));
            assert!(
                px(10, 35)[2] > 200 && px(10, 35)[0] < 60,
                "{:?}",
                px(10, 35)
            );
        }
        // Image déjà à l'endroit : octets inchangés.
        let plain = photo(1);
        assert_eq!(&*upright(&plain).unwrap(), &plain[..]);
        assert_eq!(upright_size(&plain).unwrap(), (40, 20));
        assert_eq!(&*upright(b"GIF89a").unwrap(), b"GIF89a");
    }

    /// TIFF en couleur sans compression, ses pixels noirs en une seule bande.
    fn scan(width: u32, height: u32) -> Vec<u8> {
        let size = width * height * 3;
        let entries: [(u16, u32); 9] = [
            (256, width),
            (257, height),
            (258, 8),
            (259, 1),
            (262, 2),
            (273, 8 + 2 + 9 * 12 + 4),
            (277, 3),
            (278, height),
            (279, size),
        ];
        let mut tiff = b"II*\0\x08\0\0\0\x09\0".to_vec();
        for (tag, value) in entries {
            tiff.extend(tag.to_le_bytes());
            tiff.extend([4, 0, 1, 0, 0, 0]);
            tiff.extend(value.to_le_bytes());
        }
        tiff.extend([0; 4]);
        tiff.resize(tiff.len() + size as usize, 0);
        tiff
    }

    /// Scan de 257 Mio une fois décodé : admis, et enregistré en PNG sans prendre de transparence,
    /// qui lui ferait dépasser la limite à sa relecture.
    #[test]
    fn grand_scan_admis() {
        let tiff = scan(10_000, 9_000);
        assert!(tiff.len() as u64 > MAX_DECODED_BYTES / 2);
        let png = encode_again(&tiff).unwrap();
        drop(tiff);
        assert_eq!(image_size(&png).unwrap(), (10_000, 9_000));
        let kept = open(&png).unwrap();
        assert_eq!(
            image::ImageDecoder::color_type(&kept),
            image::ColorType::Rgb8
        );
    }

    /// Trop grande : refusée d'après son en-tête, avec ses dimensions et la taille admise.
    #[test]
    fn image_trop_grande() {
        for kind in [Kind::Png, Kind::Tiff] {
            let big = oversized(kind);
            let refused = UnderlayError::TooLarge {
                width: 600_000,
                height: 600_000,
                max_megapixels: 134,
                grey: false,
            };
            assert_eq!(decode_image(&big), Err(refused.clone()), "{kind:?}");
            assert_eq!(reduced_image(&big, 64), Err(refused.clone()));
            assert_eq!(clean_photo(&big), Err(refused.clone()));
            assert_eq!(upright(&big), Err(refused));
        }
    }

    #[test]
    fn page_de_pdf_mesuree_et_rasterisee() {
        let pdf = minimal_pdf(&[([72.0, 144.0], "0 0 m 72 144 l S"), ([200.0, 100.0], "")]);
        assert_eq!(sniff(&pdf), Some(Kind::Pdf));
        assert_eq!(pdf_page_count(&pdf).unwrap(), 2);
        assert_eq!(pdf_page_size(&pdf, 1).unwrap(), (150, 300));
        assert_eq!(
            pdf_page_size(&pdf, 3),
            Err(UnderlayError::PageNotFound { page: 3, pages: 2 })
        );
        let r = rasterize_pdf(&pdf, 1, 1.0).unwrap();
        assert_eq!((r.width, r.height), (150, 300));
        let r4 = rasterize_pdf(&pdf, 1, 4.0).unwrap();
        assert_eq!((r4.width, r4.height), (600, 1200));
    }

    #[test]
    fn traits_d_un_pdf_vectoriel() {
        // Segment du coin bas gauche au milieu du haut, et un rectangle.
        let pdf = minimal_pdf(&[([72.0, 72.0], "0 0 m 36 72 l S 10 10 20 20 re S")]);
        let lines = pdf_lines(&pdf, 1).unwrap();
        assert_eq!(lines.len(), 5, "{lines:?}");
        let k = pdf_px_per_pt();
        let [a, b] = lines[0];
        // y du PDF vers le haut, v de l'image vers le bas.
        assert!(
            (a[0]).abs() < 1e-6 && (a[1] - 72.0 * k).abs() < 1e-6,
            "{a:?}"
        );
        assert!((b[0] - 36.0 * k).abs() < 1e-6 && b[1].abs() < 1e-6, "{b:?}");
    }
}

#[cfg(test)]
mod text_tests {
    use super::*;

    #[test]
    fn textes_de_cote_et_position() {
        // Page de 200 × 100 pt ; « 4,25 » horizontal en (50, 60) pt, « 3,10 » vertical.
        let pdf = minimal_pdf_with_font(&[(
            [200.0, 100.0],
            "BT /F1 10 Tf 50 60 Td (4,25) Tj ET BT /F1 10 Tf 0 1 -1 0 150 20 Tm (3,10) Tj ET \
             BT /F1 10 Tf 20 20 Td (Salle d'eau) Tj ET",
        )]);
        let texts = pdf_texts(&pdf, 1).unwrap();
        let names: Vec<&str> = texts.iter().map(|t| t.text.as_str()).collect();
        assert_eq!(names, ["4,25", "3,10", "Salle", "d'eau"], "{texts:?}");
        let k = pdf_px_per_pt();
        let t = &texts[0];
        // Ligne de base à 60 pt du bas : v = (100 − 60) × k.
        assert!((t.position[1] - 40.0 * k).abs() < 0.5, "{t:?}");
        assert!(
            t.position[0] > 50.0 * k && t.position[0] < 75.0 * k,
            "{t:?}"
        );
        assert!(t.angle_deg.abs() < 1e-6);
        assert!((t.size - 10.0 * k).abs() < 1e-6);
        assert!((texts[1].angle_deg - 90.0).abs() < 1e-6, "{:?}", texts[1]);
    }
}
