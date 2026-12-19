//! Vignettes en volume de la bibliothèque (S14.21) : `library.thumbnail`.
//!
//! Chaque objet a une vignette PNG au style Volume (`assets/icons/README.md`) : axonométrie de
//! trois quarts, trois tons par face, contour à l'encre. Elle vient, dans l'ordre (REQ-02 à
//! REQ-04) :
//! 1. d'une icône dessinée de `assets/icons/objets` attribuée à l'objet ([`DRAWN`]) ;
//! 2. sinon de son modèle 3D, aux tons du métier de sa catégorie (REQ-08) ;
//! 3. sinon d'une vignette générique de sa catégorie : un bloc à sa taille.
//!
//! Le rendu est logiciel ([`crate::raster`]) : même image sur toute machine. Les vignettes sont
//! gardées en mémoire, indexées par le contenu de leur source et la taille (REQ-06).

use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

use base64::Engine;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::library::{self, Face, Model};
use crate::project::Workspace;
use crate::raster::{ellipse, Canvas, Shape};
use crate::theme::{self, Resolved};
use crate::{CommandError, CommandInfo, Query};

/// Icônes dessinées (style Volume) attribuées à des objets du catalogue : objet, icône du
/// manifeste, dessin.
pub const DRAWN: &[(&str, &str, &str)] = &[
    (
        "sofa-3",
        "objet-canape",
        include_str!("../../../assets/icons/objets/canape.svg"),
    ),
    (
        "bed-double",
        "objet-lit",
        include_str!("../../../assets/icons/objets/lit.svg"),
    ),
    (
        "dining-table-4",
        "objet-table",
        include_str!("../../../assets/icons/objets/table.svg"),
    ),
    (
        "chair",
        "objet-chaise",
        include_str!("../../../assets/icons/objets/chaise.svg"),
    ),
    (
        "wardrobe-2",
        "objet-armoire",
        include_str!("../../../assets/icons/objets/armoire.svg"),
    ),
    (
        "bathtub-170",
        "objet-baignoire",
        include_str!("../../../assets/icons/objets/baignoire.svg"),
    ),
    (
        "shower-90",
        "objet-douche",
        include_str!("../../../assets/icons/objets/douche.svg"),
    ),
    (
        "washbasin",
        "objet-lavabo",
        include_str!("../../../assets/icons/objets/lavabo.svg"),
    ),
    (
        "wc",
        "objet-wc",
        include_str!("../../../assets/icons/objets/wc.svg"),
    ),
    (
        "kitchen-base-600",
        "objet-meuble",
        include_str!("../../../assets/icons/objets/meuble.svg"),
    ),
    (
        "cooker",
        "objet-cuisiniere",
        include_str!("../../../assets/icons/objets/cuisiniere.svg"),
    ),
    (
        "fridge",
        "objet-frigo",
        include_str!("../../../assets/icons/objets/frigo.svg"),
    ),
];

/// Tailles admises, en pixels.
pub const SIZES: &[u32] = &[64, 128, 256];

/// Provenance d'une vignette.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// Icône dessinée de `assets/icons/objets`.
    Drawn,
    /// Rendue depuis le modèle 3D de l'objet.
    Model,
    /// Vignette générique de la catégorie.
    Generic,
}

/// Métier d'une catégorie de la bibliothèque, pour la teinte des vignettes générées (REQ-08) ;
/// `None` : mobilier, qui garde les couleurs de son modèle (pas encore de métier Mobilier).
pub fn trade_of_category(category: &str) -> Option<&'static str> {
    match category {
        "bathroom" | "laundry" => Some("water"),
        "kitchen" => Some("kitchen_bath"),
        "lighting" => Some("electricity"),
        _ => None,
    }
}

/// Part de blanc des trois tons du style Volume : face droite (couleur pleine), face gauche,
/// dessus ; mesurées sur les icônes dessinées.
const TONES: [f64; 3] = [0.0, 0.375, 0.72];
/// Couleur d'accent des objets de mobilier sans métier (couleur des icônes de mobilier).
const FURNITURE: [u8; 4] = [0x8A, 0x5A, 0x1F, 255];

fn mix(c: [u8; 4], white: f64) -> [u8; 4] {
    let m = |v: u8| (f64::from(v) + (255.0 - f64::from(v)) * white).round() as u8;
    [m(c[0]), m(c[1]), m(c[2]), c[3]]
}

fn darken(c: [u8; 4], k: f64) -> [u8; 4] {
    let m = |v: u8| (f64::from(v) * (1.0 - k)).round() as u8;
    [m(c[0]), m(c[1]), m(c[2]), c[3]]
}

fn luma(c: [u8; 4]) -> f64 {
    0.2126 * f64::from(c[0]) + 0.7152 * f64::from(c[1]) + 0.0722 * f64::from(c[2])
}

fn ink() -> [u8; 4] {
    theme::rgba("ink", Resolved::Light).unwrap_or([0x15, 0x20, 0x2B, 255])
}

// --- Icône dessinée ---------------------------------------------------------------------------

fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(" {name}=\"");
    let i = tag.find(&key)? + key.len();
    Some(&tag[i..i + tag[i..].find('"')?])
}

fn num(tag: &str, name: &str) -> f64 {
    attr(tag, name).and_then(|v| v.parse().ok()).unwrap_or(0.0)
}

fn color(v: Option<&str>) -> Option<[u8; 4]> {
    v.filter(|c| *c != "none").map(library::rgba)
}

/// Formes d'un dessin SVG du jeu d'icônes (polygones, lignes brisées, ellipses, cercles), mises
/// à l'échelle `size` px.
pub fn drawn_shapes(svg: &str, size: f64) -> Vec<Shape> {
    let view = attr(svg, "viewBox")
        .and_then(|v| v.split_whitespace().nth(2)?.parse::<f64>().ok())
        .unwrap_or(32.0);
    let k = size / view;
    let root_fill = attr(svg, "fill");
    let mut out = Vec::new();
    for tag in svg
        .split('<')
        .skip(1)
        .map(|t| t.split('>').next().unwrap_or(""))
    {
        let name = tag.split_whitespace().next().unwrap_or("");
        let points: Vec<[f64; 2]> = match name {
            "polygon" | "polyline" => attr(tag, "points")
                .unwrap_or("")
                .split_whitespace()
                .filter_map(|p| {
                    let (x, y) = p.split_once(',')?;
                    Some([x.parse::<f64>().ok()? * k, y.parse::<f64>().ok()? * k])
                })
                .collect(),
            "ellipse" | "circle" => {
                let (rx, ry) = if name == "circle" {
                    (num(tag, "r"), num(tag, "r"))
                } else {
                    (num(tag, "rx"), num(tag, "ry"))
                };
                ellipse(
                    [num(tag, "cx") * k, num(tag, "cy") * k],
                    [rx * k, ry * k],
                    32,
                )
            }
            _ => continue,
        };
        let closed = name != "polyline";
        let fill = if closed {
            color(attr(tag, "fill").or(root_fill))
        } else {
            None
        };
        let stroke = color(attr(tag, "stroke")).map(|c| {
            let w = attr(tag, "stroke-width")
                .and_then(|w| w.parse().ok())
                .unwrap_or(1.0);
            (c, w * k)
        });
        out.push(Shape {
            points,
            closed,
            fill,
            stroke,
        });
    }
    out
}

// --- Modèle 3D --------------------------------------------------------------------------------

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(a: [f64; 3]) -> [f64; 3] {
    let l = dot(a, a).sqrt();
    [a[0] / l, a[1] / l, a[2] / l]
}

/// Faces vues en axonométrie de trois quarts avant (même œil que les icônes dessinées), peintes
/// du fond vers l'avant aux trois tons du style, à la teinte `tint` ou à la couleur de chaque
/// volume ; contour à l'encre. Image carrée de `size` px avec une marge.
pub fn model_shapes(faces: Vec<Face>, tint: Option<[u8; 4]>, size: f64) -> Vec<Shape> {
    let eye = unit([0.62, 1.0, 0.78]);
    let right = unit([eye[1], -eye[0], 0.0]);
    let up = [
        right[1] * eye[2] - right[2] * eye[1],
        right[2] * eye[0] - right[0] * eye[2],
        right[0] * eye[1] - right[1] * eye[0],
    ];
    let mut faces: Vec<Face> = faces
        .into_iter()
        .filter(|f| dot(f.normal, eye) > 1e-6)
        .collect();
    let depth =
        |f: &Face| f.points.iter().map(|p| dot(*p, eye)).sum::<f64>() / f.points.len() as f64;
    faces.sort_by(|a, b| depth(a).total_cmp(&depth(b)));
    let proj = |p: [f64; 3]| [dot(p, right), -dot(p, up)];
    let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for f in &faces {
        for p in &f.points {
            let q = proj(*p);
            lo = [lo[0].min(q[0]), lo[1].min(q[1])];
            hi = [hi[0].max(q[0]), hi[1].max(q[1])];
        }
    }
    let margin = size / 16.0;
    let span = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(1e-9);
    let s = (size - 2.0 * margin) / span;
    let (ox, oy) = (
        (size - (hi[0] - lo[0]) * s) / 2.0,
        (size - (hi[1] - lo[1]) * s) / 2.0,
    );
    let line = (size / 32.0 * 0.6).max(0.6);
    let faces: Vec<(Vec<[f64; 2]>, [u8; 4])> = faces
        .iter()
        .map(|f| {
            let base = match tint {
                // Les pièces sombres du modèle (hublot, poignée) restent lisibles : teinte
                // assombrie.
                Some(t) if luma(f.rgba) < 90.0 => darken(t, 0.55),
                Some(t) => t,
                None => f.rgba,
            };
            let tone = if f.normal[2] > 0.5 {
                TONES[2]
            } else if dot(f.normal, right) < 0.0 {
                TONES[1]
            } else {
                TONES[0]
            };
            let points = f
                .points
                .iter()
                .map(|p| {
                    let q = proj(*p);
                    [ox + (q[0] - lo[0]) * s, oy + (q[1] - lo[1]) * s]
                })
                .collect();
            (points, mix(base, tone))
        })
        .collect();
    // Silhouette : trait épais sous toutes les faces, dont seule la moitié extérieure reste.
    let mut out: Vec<Shape> = faces
        .iter()
        .map(|(points, _)| Shape {
            points: points.clone(),
            closed: true,
            fill: None,
            stroke: Some((ink(), 2.0 * line)),
        })
        .collect();
    // Faces du fond vers l'avant, arêtes à l'encre. Les facettes étroites des volumes courbes
    // gardent un trait fin de leur couleur, qui bouche les joints sans les noircir.
    out.extend(faces.into_iter().map(|(points, fill)| {
        let narrow = facet_width(&points) < 4.0 * line;
        Shape {
            points,
            closed: true,
            fill: Some(fill),
            stroke: Some(if narrow { (fill, 0.8) } else { (ink(), line) }),
        }
    }));
    out
}

/// Largeur d'une face projetée : plus petite dimension de son rectangle englobant orienté sur
/// son plus long côté.
fn facet_width(points: &[[f64; 2]]) -> f64 {
    let n = points.len();
    let Some((a, b)) = (0..n)
        .map(|i| (points[i], points[(i + 1) % n]))
        .max_by(|(a, b), (c, d)| {
            let l = |p: [f64; 2], q: [f64; 2]| (q[0] - p[0]).hypot(q[1] - p[1]);
            l(*a, *b).total_cmp(&l(*c, *d))
        })
    else {
        return 0.0;
    };
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l = dx.hypot(dy).max(1e-9);
    let d = |p: &[f64; 2]| ((p[0] - a[0]) * dy - (p[1] - a[1]) * dx) / l;
    let (lo, hi) = points
        .iter()
        .map(d)
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
            (lo.min(v), hi.max(v))
        });
    hi - lo
}

/// Bloc générique d'une catégorie, à la taille de l'objet.
fn generic_faces(size: [f64; 3], rgba: [u8; 4]) -> Vec<Face> {
    let (x, y) = (size[0] / 2.0, size[1] / 2.0);
    let mut out = Vec::new();
    library::shape_faces(
        &library::Shape::Box([[-x, -y, 0.0], [x, y, size[2].max(1.0)]]),
        rgba,
        [1.0; 3],
        &mut out,
    );
    out
}

/// Vignette SVG générique (bloc de la catégorie) d'un objet sans dessin ni modèle : la liste de
/// la bibliothèque n'a jamais de vignette vide (REQ-01, REQ-04).
pub fn generic_svg(item: &library::Item) -> String {
    const SIDE: f64 = 96.0;
    let c = trade_of_category(&item.category)
        .and_then(|t| theme::rgba(&format!("trade.{t}"), Resolved::Light))
        .unwrap_or(FURNITURE);
    let hex = |c: [u8; 4]| format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]);
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {SIDE} {SIDE}\" \
         width=\"{SIDE}\" height=\"{SIDE}\">\n"
    );
    for s in model_shapes(generic_faces(item.size, c), Some(c), SIDE) {
        let d: Vec<String> = s
            .points
            .iter()
            .enumerate()
            .map(|(i, p)| format!("{}{:.1} {:.1}", if i == 0 { "M" } else { "L" }, p[0], p[1]))
            .collect();
        let (stroke, width) = s.stroke.unwrap_or((ink(), 1.0));
        svg.push_str(&format!(
            "<path d=\"{}Z\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{width:.1}\"/>\n",
            d.concat(),
            hex(s.fill.unwrap_or(c)),
            hex(stroke)
        ));
    }
    svg.push_str("</svg>\n");
    svg
}

// --- Résolution et cache ----------------------------------------------------------------------

/// Source de la vignette de `item_id` : provenance, teinte et formes à `size` px.
fn resolve(item_id: &str, size: f64) -> Option<(Source, u64, Vec<Shape>)> {
    let item = library::item(item_id)?;
    let hash = |parts: &[&str]| {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        parts.hash(&mut h);
        h.finish()
    };
    if let Some((_, _, svg)) = DRAWN.iter().find(|(id, _, _)| *id == item_id) {
        return Some((Source::Drawn, hash(&[svg]), drawn_shapes(svg, size)));
    }
    let tint = trade_of_category(&item.category)
        .and_then(|t| theme::rgba(&format!("trade.{t}"), Resolved::Light));
    let model: Option<Model> = library::model(item_id).map(|m| (*m).clone());
    if let Some(m) = model {
        let key = serde_json::to_string(&m).unwrap_or_default();
        let faces = library::faces(&m, [1.0; 3]);
        return Some((
            Source::Model,
            hash(&[&key]),
            model_shapes(faces, tint, size),
        ));
    }
    let c = tint.unwrap_or(FURNITURE);
    let key = format!("{}:{:?}", item.category, item.size);
    Some((
        Source::Generic,
        hash(&[&key]),
        model_shapes(generic_faces(item.size, c), Some(c), size),
    ))
}

type Key = (String, u32, u64);
static CACHE: OnceLock<Mutex<BTreeMap<Key, (Source, String)>>> = OnceLock::new();
static RENDERS: AtomicUsize = AtomicUsize::new(0);

/// Nombre de vignettes calculées depuis le démarrage (REQ-06).
pub fn render_count() -> usize {
    RENDERS.load(Ordering::SeqCst)
}

/// Vignette PNG (base64) de `item_id` à `size` px et sa provenance ; resservie du cache tant que
/// sa source ne change pas.
pub fn thumbnail(item_id: &str, size: u32) -> Option<(Source, String)> {
    let (source, hash, shapes) = resolve(item_id, f64::from(size))?;
    let key = (item_id.to_owned(), size, hash);
    let cache = CACHE.get_or_init(Default::default);
    if let Some(hit) = cache.lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
        return Some(hit.clone());
    }
    RENDERS.fetch_add(1, Ordering::SeqCst);
    let mut canvas = Canvas::new(size as usize);
    for s in &shapes {
        canvas.draw(s);
    }
    let png = base64::engine::general_purpose::STANDARD.encode(canvas.png());
    cache
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(key, (source, png.clone()));
    Some((source, png))
}

// --- library.thumbnail ------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ThumbnailInput {
    /// Objet de la bibliothèque.
    pub item_id: String,
    /// Côté de l'image en pixels : 64, 128 (défaut) ou 256.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_px: Option<u32>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ThumbnailOutput {
    pub item_id: String,
    /// Image PNG carrée, fond transparent, en base64.
    pub png_base64: String,
    /// `drawn` : icône dessinée ; `model` : rendue depuis le modèle ; `generic` : vignette de la
    /// catégorie.
    pub source: Source,
}

pub struct LibraryThumbnail;
impl CommandInfo for LibraryThumbnail {
    type Input = ThumbnailInput;
    type Output = ThumbnailOutput;
    const NAME: &'static str = "library.thumbnail";
    const SUMMARY_KEY: &'static str = "library-thumbnail-summary";
    const ERRORS: &'static [&'static str] = &["item_not_found", "invalid_input"];
}

impl Query<Workspace> for LibraryThumbnail {
    fn run(&self, input: ThumbnailInput, _: &Workspace) -> Result<ThumbnailOutput, CommandError> {
        let size = input.size_px.unwrap_or(128);
        if !SIZES.contains(&size) {
            return Err(CommandError::new(crate::codes::INVALID_INPUT)
                .param("field", "size_px")
                .param("detail", size.to_string())
                .at("/size_px"));
        }
        let (source, png_base64) = thumbnail(&input.item_id, size)
            .ok_or_else(|| library::item_not_found(&input.item_id, "/item_id"))?;
        Ok(ThumbnailOutput {
            item_id: input.item_id,
            png_base64,
            source,
        })
    }
}
