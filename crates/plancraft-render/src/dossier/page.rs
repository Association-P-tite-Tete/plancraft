//! Mise en page de la brochure de visite (S11.10) : pages A4 composées d'aplats, d'images, de
//! tracés et de textes en polices embarquées, puis écrites en PDF par krilla.
//!
//! Repère d'une page : millimètres depuis le coin haut gauche, `y` vers le bas ; corps des
//! textes en points. Les textes passent par `harfrust` (crénage, ligatures), donc leur largeur
//! mesurée ici est celle du PDF.

use std::sync::{Arc, OnceLock};

use harfrust::{Buffer, ShapeOptions, ShaperFont};
use krilla::color::rgb;
use krilla::geom::{PathBuilder, Point as KPoint, Rect, Size, Transform};
use krilla::image::Image as KImage;
use krilla::num::NormalizedF32;
use krilla::page::PageSettings;
use krilla::paint::{Fill, FillRule, LinearGradient, SpreadMethod, Stop, Stroke, StrokeDash};
use krilla::surface::Surface;
use krilla::text::{Font, GlyphId, KrillaGlyph};
use krilla::Document;

use crate::pdf::{PdfError, PT_PER_MM};

/// Page A4 portrait, en mm.
pub const PAGE: [f64; 2] = [210.0, 297.0];

/// Couleur sRGB et opacité.
pub type Color = [u8; 4];
pub const INK: Color = [0x1f, 0x2c, 0x26, 255];
pub const ACCENT: Color = [0xb4, 0x53, 0x2f, 255];
pub const PALE: Color = [0xdf, 0xe6, 0xdf, 255];
pub const GREY: Color = [0x5d, 0x69, 0x63, 255];
pub const RULE: Color = [0xc5, 0xce, 0xc7, 255];
pub const WHITE: Color = [255, 255, 255, 255];
/// Texte secondaire et filets sur fond sombre.
pub const GREY_ON_DARK: Color = [0xa9, 0xb8, 0xaf, 255];
pub const RULE_ON_DARK: Color = [0x54, 0x64, 0x5b, 255];
pub const INK_ON_DARK: Color = [0xee, 0xf2, 0xee, 255];

/// Polices de la brochure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    /// Titres et grands chiffres.
    Display,
    /// Phrases d'accroche.
    Lead,
    Text,
    Bold,
}

const FACES: [Face; 4] = [Face::Display, Face::Lead, Face::Text, Face::Bold];

impl Face {
    fn bytes(self) -> &'static [u8] {
        match self {
            Face::Display => {
                include_bytes!("../../../../data/fonts/brochure/Newsreader-Display.ttf")
            }
            Face::Lead => include_bytes!("../../../../data/fonts/brochure/Newsreader-Text.ttf"),
            Face::Text => {
                include_bytes!("../../../../data/fonts/brochure/HankenGrotesk-Regular.ttf")
            }
            Face::Bold => {
                include_bytes!("../../../../data/fonts/brochure/HankenGrotesk-SemiBold.ttf")
            }
        }
    }

    /// Approche ajoutée entre deux lettres, en corps.
    fn tracking(self) -> f64 {
        match self {
            Face::Display => -0.018,
            Face::Lead => -0.006,
            _ => 0.0,
        }
    }

    fn shaping(self) -> &'static harfrust::Font {
        static FONTS: OnceLock<Vec<harfrust::Font>> = OnceLock::new();
        let i = FACES.iter().position(|f| *f == self).unwrap_or(0);
        &FONTS.get_or_init(|| {
            FACES
                .iter()
                .map(|f| harfrust::Font::new(f.bytes().to_vec(), 0).expect("police embarquée"))
                .collect()
        })[i]
    }
}

/// Glyphes d'une ligne, avances en corps, et sa largeur en corps.
fn shape(face: Face, text: &str) -> (Vec<KrillaGlyph>, f64) {
    let font = face.shaping();
    let mut buffer = Buffer::new();
    buffer.push_str(text);
    buffer.guess_segment_properties();
    if harfrust::shape(&ShaperFont::new(font), &mut buffer, ShapeOptions::new()).is_err() {
        return (Vec::new(), 0.0);
    }
    let upem = f64::from(font.units_per_em());
    let infos = buffer.glyph_infos();
    let mut width = 0.0;
    let glyphs = infos
        .iter()
        .zip(buffer.glyph_positions())
        .enumerate()
        .map(|(i, (g, p))| {
            let start = g.cluster as usize;
            let end = infos[i + 1..]
                .iter()
                .map(|n| n.cluster as usize)
                .find(|c| *c > start)
                .unwrap_or(text.len());
            let advance = f64::from(p.x_advance) / upem + face.tracking();
            width += advance;
            KrillaGlyph::new(
                GlyphId::new(g.glyph_id),
                advance as f32,
                (f64::from(p.x_offset) / upem) as f32,
                (f64::from(p.y_offset) / upem) as f32,
                0.0,
                start..end,
                None,
            )
        })
        .collect();
    (glyphs, width)
}

/// Largeur d'un texte de corps `size` (points), en mm.
pub fn width(face: Face, size: f64, text: &str) -> f64 {
    shape(face, text).1 * size / PT_PER_MM
}

/// Coupe `text` en lignes d'au plus `room` mm, aux espaces ordinaires (une espace insécable ne
/// coupe pas).
pub fn wrap(face: Face, size: f64, text: &str, room: f64) -> Vec<String> {
    let mut out = Vec::new();
    for para in text.lines() {
        let mut line = String::new();
        for word in para.split(' ').filter(|w| !w.is_empty()) {
            let next = if line.is_empty() {
                word.to_owned()
            } else {
                format!("{line} {word}")
            };
            if !line.is_empty() && width(face, size, &next) > room {
                out.push(std::mem::replace(&mut line, word.to_owned()));
            } else {
                line = next;
            }
        }
        out.push(line);
    }
    out
}

/// Image d'une page : octets JPEG ou PNG, et sa taille en pixels.
#[derive(Debug, Clone)]
pub struct Picture {
    pub bytes: Arc<Vec<u8>>,
    pub size: [u32; 2],
}

#[derive(Debug, Clone)]
pub enum Item {
    /// Aplat `[x, y, largeur, hauteur]`, coins arrondis de `radius` mm.
    Rect {
        rect: [f64; 4],
        radius: f64,
        color: Color,
    },
    /// Dégradé vertical : opacités de `color` du haut au bas du rectangle, `(place, opacité)`.
    Shade {
        rect: [f64; 4],
        color: Color,
        stops: Vec<(f64, f64)>,
    },
    /// Image qui couvre `rect`, recadrée autour de `focus` (0 à 1 dans chaque sens) ; `fit` :
    /// image entière, centrée.
    Picture {
        picture: Picture,
        rect: [f64; 4],
        focus: [f64; 2],
        fit: bool,
    },
    /// Place d'une image pas encore calculée : rang dans la liste des images de la brochure.
    Slot {
        slot: usize,
        rect: [f64; 4],
        focus: [f64; 2],
        fit: bool,
    },
    Polygon {
        points: Vec<[f64; 2]>,
        color: Color,
    },
    Line {
        points: Vec<[f64; 2]>,
        width: f64,
        color: Color,
        dash: Option<[f64; 2]>,
    },
    /// Ligne de texte : début de la ligne de base, corps en points.
    Text {
        at: [f64; 2],
        face: Face,
        size: f64,
        color: Color,
        text: String,
    },
}

/// Alignement d'un texte sur son abscisse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// Page composée.
#[derive(Debug, Clone)]
pub struct Page {
    pub background: Color,
    pub items: Vec<Item>,
}

impl Page {
    pub fn new(background: Color) -> Self {
        Self {
            background,
            items: Vec::new(),
        }
    }

    pub fn dark(&self) -> bool {
        self.background == INK
    }

    /// Couleur du texte courant, du texte secondaire et des filets sur ce fond.
    pub fn colors(&self) -> [Color; 3] {
        if self.dark() {
            [INK_ON_DARK, GREY_ON_DARK, RULE_ON_DARK]
        } else {
            [INK, GREY, RULE]
        }
    }

    /// Texte de toute la page, une ligne par texte posé.
    pub fn text_content(&self) -> String {
        self.items
            .iter()
            .filter_map(|i| match i {
                Item::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Une ligne ; `at` : abscisse de l'alignement et ligne de base.
    pub fn line(
        &mut self,
        at: [f64; 2],
        align: Align,
        face: Face,
        size: f64,
        color: Color,
        text: &str,
    ) {
        let x = match align {
            Align::Left => at[0],
            Align::Center => at[0] - width(face, size, text) / 2.0,
            Align::Right => at[0] - width(face, size, text),
        };
        self.items.push(Item::Text {
            at: [x, at[1]],
            face,
            size,
            color,
            text: text.to_owned(),
        });
    }

    /// Paragraphe depuis le haut `y`, sur `room` mm ; rend l'ordonnée sous la dernière ligne.
    /// `leading` : interligne en corps.
    #[allow(clippy::too_many_arguments)]
    pub fn para(
        &mut self,
        [x, y]: [f64; 2],
        room: f64,
        face: Face,
        size: f64,
        leading: f64,
        color: Color,
        text: &str,
    ) -> f64 {
        let step = size * leading / PT_PER_MM;
        let mut top = y;
        for l in wrap(face, size, text, room) {
            // Ligne de base : milieu de l'interligne, plus le tiers du corps.
            let base = top + step / 2.0 + size * 0.33 / PT_PER_MM;
            self.line([x, base], Align::Left, face, size, color, &l);
            top += step;
        }
        top
    }

    /// Titre en grands caractères ; réduit pour que son mot le plus long tienne.
    pub fn title(&mut self, at: [f64; 2], room: f64, size: f64, color: Color, text: &str) -> f64 {
        let longest = text
            .split(' ')
            .map(|w| width(Face::Display, size, w))
            .fold(0.0, f64::max);
        let size = if longest > room {
            size * room / longest
        } else {
            size
        };
        self.para(at, room, Face::Display, size, 1.02, color, text)
    }

    /// Lignes « libellé, valeur » séparées par des filets ; rend l'ordonnée du bas.
    pub fn facts(&mut self, [x, y]: [f64; 2], room: f64, rows: &[Fact]) -> f64 {
        const SIZE: f64 = 11.0;
        let [ink, _, rule] = self.colors();
        let mut top = y;
        for r in rows {
            self.items.push(Item::Line {
                points: vec![[x, top], [x + room, top]],
                width: 0.18,
                color: rule,
                dash: None,
            });
            let face = if r.total { Face::Bold } else { Face::Text };
            let value = width(Face::Bold, SIZE, &r.value);
            let lines = wrap(face, SIZE, &r.label, room - value - 5.0);
            let step = SIZE * 1.4 / PT_PER_MM;
            for (i, l) in lines.iter().enumerate() {
                let base = top + 6.4 + i as f64 * step;
                self.line([x, base], Align::Left, face, SIZE, ink, l);
            }
            self.line(
                [x + room, top + 6.4],
                Align::Right,
                Face::Bold,
                SIZE,
                ink,
                &r.value,
            );
            top += 4.9 + lines.len().max(1) as f64 * step;
        }
        top
    }
}

/// Ligne d'une liste de faits ; `total` : en gras.
#[derive(Debug, Clone, PartialEq)]
pub struct Fact {
    pub label: String,
    pub value: String,
    pub total: bool,
}

impl Fact {
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            total: false,
        }
    }
}

// --- PDF -------------------------------------------------------------------------------------

/// Polices et images partagées par les pages d'un document.
pub struct Writer {
    fonts: Vec<Font>,
    images: Vec<(Arc<Vec<u8>>, KImage)>,
}

fn paint(c: Color) -> (rgb::Color, NormalizedF32) {
    (
        rgb::Color::new(c[0], c[1], c[2]),
        NormalizedF32::new(f32::from(c[3]) / 255.0).unwrap_or(NormalizedF32::ONE),
    )
}

fn fill(c: Color) -> Fill {
    let (color, opacity) = paint(c);
    Fill {
        paint: color.into(),
        opacity,
        rule: FillRule::NonZero,
    }
}

fn path(points: &[[f64; 2]], closed: bool) -> Option<krilla::geom::Path> {
    let (first, rest) = points.split_first()?;
    let mut b = PathBuilder::new();
    b.move_to(first[0] as f32, first[1] as f32);
    for q in rest {
        b.line_to(q[0] as f32, q[1] as f32);
    }
    if closed {
        b.close();
    }
    b.finish()
}

fn rounded([x, y, w, h]: [f64; 4], r: f64) -> Option<krilla::geom::Path> {
    let mut b = PathBuilder::new();
    if r <= 0.0 {
        b.push_rect(Rect::from_xywh(x as f32, y as f32, w as f32, h as f32)?);
        return b.finish();
    }
    let f = |v: f64| v as f32;
    b.move_to(f(x + r), f(y));
    b.line_to(f(x + w - r), f(y));
    b.quad_to(f(x + w), f(y), f(x + w), f(y + r));
    b.line_to(f(x + w), f(y + h - r));
    b.quad_to(f(x + w), f(y + h), f(x + w - r), f(y + h));
    b.line_to(f(x + r), f(y + h));
    b.quad_to(f(x), f(y + h), f(x), f(y + h - r));
    b.line_to(f(x), f(y + r));
    b.quad_to(f(x), f(y), f(x + r), f(y));
    b.close();
    b.finish()
}

impl Writer {
    pub fn new() -> Result<Self, PdfError> {
        let fonts = FACES
            .iter()
            .map(|f| Font::new(f.bytes().to_vec().into(), 0))
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| PdfError("font".into()))?;
        Ok(Self {
            fonts,
            images: Vec::new(),
        })
    }

    fn image(&mut self, p: &Picture) -> Result<KImage, PdfError> {
        if let Some((_, k)) = self.images.iter().find(|(b, _)| Arc::ptr_eq(b, &p.bytes)) {
            return Ok(k.clone());
        }
        let data = p.bytes.as_ref().clone().into();
        let k = if p.bytes.starts_with(&[0xff, 0xd8]) {
            KImage::from_jpeg(data, true)
        } else {
            KImage::from_png(data, true)
        }
        .map_err(PdfError)?;
        self.images.push((p.bytes.clone(), k.clone()));
        Ok(k)
    }

    /// Ajoute la page au document.
    pub fn write(&mut self, doc: &mut Document, page: &Page) -> Result<(), PdfError> {
        let settings =
            PageSettings::from_wh((PAGE[0] * PT_PER_MM) as f32, (PAGE[1] * PT_PER_MM) as f32)
                .ok_or_else(|| PdfError("page".into()))?;
        let mut kpage = doc.start_page_with(settings);
        let mut s = kpage.surface();
        let k = PT_PER_MM as f32;
        s.push_transform(&Transform::from_scale(k, k));
        if page.background != WHITE {
            s.set_stroke(None);
            s.set_fill(Some(fill(page.background)));
            if let Some(p) = rounded([0.0, 0.0, PAGE[0], PAGE[1]], 0.0) {
                s.draw_path(&p);
            }
        }
        for item in &page.items {
            self.item(&mut s, item)?;
        }
        s.pop();
        s.finish();
        kpage.finish();
        Ok(())
    }

    fn item(&mut self, s: &mut Surface<'_>, item: &Item) -> Result<(), PdfError> {
        match item {
            Item::Rect {
                rect,
                radius,
                color,
            } => {
                s.set_stroke(None);
                s.set_fill(Some(fill(*color)));
                if let Some(p) = rounded(*rect, *radius) {
                    s.draw_path(&p);
                }
            }
            Item::Shade { rect, color, stops } => {
                let (c, _) = paint(*color);
                let one = |v: f64| NormalizedF32::new(v as f32).unwrap_or(NormalizedF32::ONE);
                s.set_stroke(None);
                s.set_fill(Some(Fill {
                    paint: LinearGradient {
                        x1: 0.0,
                        y1: rect[1] as f32,
                        x2: 0.0,
                        y2: (rect[1] + rect[3]) as f32,
                        transform: Transform::identity(),
                        spread_method: SpreadMethod::Pad,
                        stops: stops
                            .iter()
                            .map(|(at, opacity)| Stop {
                                offset: one(*at),
                                color: c.into(),
                                opacity: one(*opacity),
                            })
                            .collect(),
                        anti_alias: false,
                    }
                    .into(),
                    opacity: NormalizedF32::ONE,
                    rule: FillRule::NonZero,
                }));
                if let Some(p) = rounded(*rect, 0.0) {
                    s.draw_path(&p);
                }
            }
            Item::Picture {
                picture,
                rect,
                focus,
                fit,
            } => {
                let image = self.image(picture)?;
                let [x, y, w, h] = *rect;
                let [iw, ih] = picture.size.map(|v| f64::from(v.max(1)));
                let k = if *fit {
                    (w / iw).min(h / ih)
                } else {
                    (w / iw).max(h / ih)
                };
                let (dw, dh) = (iw * k, ih * k);
                let at = [x + (w - dw) * focus[0], y + (h - dh) * focus[1]];
                let (Some(clip), Some(size)) =
                    (rounded(*rect, 0.0), Size::from_wh(dw as f32, dh as f32))
                else {
                    return Ok(());
                };
                s.push_clip_path(&clip, &FillRule::NonZero);
                s.push_transform(&Transform::from_translate(at[0] as f32, at[1] as f32));
                s.draw_image(image, size);
                s.pop();
                s.pop();
            }
            Item::Slot { rect, fit, .. } => {
                if !fit {
                    self.item(
                        s,
                        &Item::Rect {
                            rect: *rect,
                            radius: 0.0,
                            color: PALE,
                        },
                    )?;
                }
            }
            Item::Polygon { points, color } => {
                s.set_stroke(None);
                s.set_fill(Some(fill(*color)));
                if let Some(p) = path(points, true) {
                    s.draw_path(&p);
                }
            }
            Item::Line {
                points,
                width,
                color,
                dash,
            } => {
                let (c, opacity) = paint(*color);
                s.set_fill(None);
                s.set_stroke(Some(Stroke {
                    paint: c.into(),
                    width: *width as f32,
                    opacity,
                    dash: dash.map(|d| StrokeDash {
                        array: d.map(|v| v as f32).to_vec(),
                        offset: 0.0,
                    }),
                    ..Default::default()
                }));
                if let Some(p) = path(points, false) {
                    s.draw_path(&p);
                }
            }
            Item::Text {
                at,
                face,
                size,
                color,
                text,
            } => {
                let (glyphs, _) = shape(*face, text);
                if glyphs.is_empty() {
                    return Ok(());
                }
                let i = FACES.iter().position(|f| f == face).unwrap_or(0);
                s.set_stroke(None);
                s.set_fill(Some(fill(*color)));
                s.draw_glyphs(
                    KPoint::from_xy(at[0] as f32, at[1] as f32),
                    &glyphs,
                    self.fonts[i].clone(),
                    text,
                    (*size / PT_PER_MM) as f32,
                    false,
                );
            }
        }
        Ok(())
    }
}
