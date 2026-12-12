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
}

impl std::fmt::Display for UnderlayError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unsupported => write!(f, "format non pris en charge"),
            Self::PageNotFound { page, pages } => {
                write!(f, "page {page} absente ({pages} pages)")
            }
            Self::Invalid(e) => write!(f, "fichier illisible : {e}"),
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

/// Décode une image matricielle (PNG, JPEG, TIFF, WebP).
pub fn decode_image(bytes: &[u8]) -> Result<Raster, UnderlayError> {
    let img = image::load_from_memory_with_format(bytes, image_format(bytes)?)
        .map_err(|e| UnderlayError::Invalid(e.to_string()))?
        .into_rgba8();
    Ok(Raster {
        width: img.width(),
        height: img.height(),
        rgba: img.into_raw(),
    })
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

/// PDF minimal d'une page par entrée : taille en points et flux de contenu (ex.
/// `"0 0 m 100 0 l S"`). Sert aux tests et aux exemples.
#[doc(hidden)]
pub fn minimal_pdf(pages: &[([f64; 2], &str)]) -> Vec<u8> {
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
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Contents {} 0 R /Resources << >> >>",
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

/// Encode une image RGBA dans le format `kind` (tests : fichiers de chaque format).
#[doc(hidden)]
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
