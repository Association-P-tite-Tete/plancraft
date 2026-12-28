//! Écrivain SVG des vues 2D (S12.10).
//!
//! Le SVG se dessine depuis la scène de la vue par le même code de dessin que l'écran et le PDF
//! ([`crate::mesh::paint_item`]) : traits, remplissages et hachures en tracés vectoriels, en mm
//! du projet ; la taille physique du document vaut l'étendue divisée par l'échelle (REQ-02).
//! Les éléments sont regroupés par catégorie dans des groupes nommés (REQ-03). Les textes posés
//! (repères [`crate::scene::Item::text`]) sont écrits en vrais textes, avec une police déclarée,
//! pour rester éditables : leurs traits de police à traits sont alors laissés de côté.

use std::collections::HashMap;
use std::fmt::Write as _;

use plancraft_commands::view::Style;
use plancraft_model::ProjectId;

use crate::mesh::{paint_item, Painter};
use crate::pdf::{layer_key, layer_name, FONT_CAP};
use crate::scene::{Item, Point, Scene, Shape};
use crate::text;

/// Police déclarée pour les textes (la police libre intégrée au PDF, puis le repli générique).
pub const FONT_FAMILY: &str = "DejaVu Sans, sans-serif";

/// Identifiant du groupe SVG d'un calque : nom anglais au pluriel (`walls`, `dimensions`,
/// `labels` pour les textes et étiquettes…), sinon la catégorie.
pub fn group_id(key: &str) -> String {
    match key {
        "wall" => "walls".into(),
        "lining" => "linings".into(),
        "opening" => "openings".into(),
        "room" => "rooms".into(),
        "dimension" => "dimensions".into(),
        "text" => "labels".into(),
        "stair" => "stairs".into(),
        "slab" => "slabs".into(),
        "guardrail" => "guardrails".into(),
        "elevation" => "elevations".into(),
        "section" => "sections".into(),
        "annotation" => "annotations".into(),
        "sheet_frame" => "frame".into(),
        other => other.replace('_', "-"),
    }
}

/// Réglages d'un SVG.
pub struct SvgOptions<'a> {
    /// Style de la vue (couleurs, épaisseurs, hachures).
    pub style: &'a Style,
    /// Dénominateur de l'échelle : 50 pour 1:50.
    pub scale: f64,
    /// Partie du projet montrée `[xmin, ymin, xmax, ymax]`, en mm.
    pub extent: [f64; 4],
    /// Niveau montré ; `None` : tous les éléments de la scène.
    pub level: Option<ProjectId>,
    /// Fond blanc ; sinon transparent.
    pub white: bool,
    /// Titre du document.
    pub title: &'a str,
    /// Langue des noms de calques.
    pub language: &'a str,
}

/// Nombre court : trois décimales au plus, sans zéros inutiles.
fn num(v: f64) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" {
        "0".into()
    } else {
        s.into()
    }
}

/// Texte échappé pour XML.
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn hex(c: [u8; 4]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

/// Dessin vers des éléments `<path>`, en coordonnées du SVG (y vers le bas).
struct SvgPainter<'a> {
    out: &'a mut String,
    extent: [f64; 4],
}

impl SvgPainter<'_> {
    fn d(&self, points: &[Point], closed: bool) -> Option<String> {
        let (first, rest) = points.split_first()?;
        let mut d = format!(
            "M{} {}",
            num(first[0] - self.extent[0]),
            num(self.extent[3] - first[1])
        );
        for p in rest {
            let _ = write!(
                d,
                "L{} {}",
                num(p[0] - self.extent[0]),
                num(self.extent[3] - p[1])
            );
        }
        if closed {
            d.push('Z');
        }
        Some(d)
    }
}

impl Painter for SvgPainter<'_> {
    fn fill(&mut self, polygon: &[Point], c: [u8; 4]) {
        let Some(d) = self.d(polygon, true) else {
            return;
        };
        let _ = write!(
            self.out,
            r#"<path d="{d}" fill="{}" fill-rule="evenodd""#,
            hex(c)
        );
        if c[3] < 255 {
            let _ = write!(
                self.out,
                r#" fill-opacity="{}""#,
                num(f64::from(c[3]) / 255.0)
            );
        }
        self.out.push_str("/>\n");
    }

    fn stroke(&mut self, points: &[Point], closed: bool, width: f64, c: [u8; 4]) {
        let Some(d) = self.d(points, closed) else {
            return;
        };
        let cap = if closed { "butt" } else { "square" };
        let _ = write!(
            self.out,
            r#"<path d="{d}" fill="none" stroke="{}" stroke-width="{}" stroke-linecap="{cap}" stroke-linejoin="miter""#,
            hex(c),
            num(width)
        );
        if c[3] < 255 {
            let _ = write!(
                self.out,
                r#" stroke-opacity="{}""#,
                num(f64::from(c[3]) / 255.0)
            );
        }
        self.out.push_str("/>\n");
    }
}

/// Traits de police des textes posés, rangés par la case (0,01 mm) de leur premier point.
#[derive(Default)]
pub(crate) struct GlyphIndex {
    cells: HashMap<(i64, i64), Vec<Vec<Point>>>,
}

impl GlyphIndex {
    const CELL: f64 = 0.01;
    const EPS: f64 = 0.002;

    fn cell(p: Point) -> (i64, i64) {
        (
            (p[0] / Self::CELL).floor() as i64,
            (p[1] / Self::CELL).floor() as i64,
        )
    }

    pub(crate) fn insert(&mut self, line: Vec<Point>) {
        if let Some(first) = line.first() {
            self.cells.entry(Self::cell(*first)).or_default().push(line);
        }
    }

    /// Vrai si `points` est un trait de police d'un texte posé.
    pub(crate) fn contains(&self, points: &[Point]) -> bool {
        let Some(first) = points.first() else {
            return false;
        };
        let (cx, cy) = Self::cell(*first);
        (cx - 1..=cx + 1).any(|x| {
            (cy - 1..=cy + 1).any(|y| {
                self.cells.get(&(x, y)).is_some_and(|lines| {
                    lines.iter().any(|l| {
                        l.len() == points.len()
                            && l.iter().zip(points).all(|(a, b)| {
                                (a[0] - b[0]).abs() <= Self::EPS && (a[1] - b[1]).abs() <= Self::EPS
                            })
                    })
                })
            })
        })
    }
}

/// Texte posé `text` sur le repère `anchor`, en vrai texte SVG de couleur `color`.
fn write_text(out: &mut String, text: &str, anchor: &[Point], extent: [f64; 4], color: [u8; 4]) {
    let to = |p: Point| [p[0] - extent[0], extent[3] - p[1]];
    let [p0, p1, p2] = [to(anchor[0]), to(anchor[1]), to(anchor[2])];
    let w = (p1[0] - p0[0]).hypot(p1[1] - p0[1]);
    let h = (p2[0] - p0[0]).hypot(p2[1] - p0[1]);
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    // Repère du texte SVG : x le long de la ligne de base, y vers le bas (opposé au haut).
    let u = [(p1[0] - p0[0]) / w, (p1[1] - p0[1]) / w];
    let up = [(p2[0] - p0[0]) / h, (p2[1] - p0[1]) / h];
    let _ = writeln!(
        out,
        r#"<text transform="matrix({} {} {} {} {} {})" font-family="{FONT_FAMILY}" font-size="{}" fill="{}" textLength="{}" lengthAdjust="spacingAndGlyphs">{}</text>"#,
        num(u[0]),
        num(u[1]),
        num(-up[0]),
        num(-up[1]),
        num(p0[0]),
        num(p0[1]),
        num(h / FONT_CAP),
        hex(color),
        num(w),
        escape(text)
    );
}

/// Élément à écrire : dessin ou vrai texte.
enum Entry<'s> {
    Item(&'s Item),
    Text(&'s str, &'s [Point], [u8; 4]),
}

/// Éléments du niveau `level` dans l'ordre du dessin (repères `label…` en dernier, comme à
/// l'écran), chacun avec son calque et l'objet qu'il montre ; les traits de police d'un texte posé
/// laissent la place au texte.
fn entries<'s>(
    scene: &'s Scene,
    level: Option<ProjectId>,
    style: &Style,
) -> Vec<(&'s str, &'s Item, Entry<'s>)> {
    let on_level = |it: &&Item| level.is_none_or(|l| it.level_id == l);
    let ordered: Vec<&Item> = scene
        .items
        .iter()
        .filter(on_level)
        .filter(|it| !it.category.starts_with("label"))
        .chain(
            scene
                .items
                .iter()
                .filter(on_level)
                .filter(|it| it.category.starts_with("label")),
        )
        .collect();
    // Textes posés : leurs traits de police sont remplacés par le texte.
    let mut glyphs = GlyphIndex::default();
    for it in &ordered {
        if let (Some(t), Shape::Polyline(a)) = (&it.text, &it.shape) {
            if a.len() == 3 {
                for line in text::placed_strokes(t, a) {
                    glyphs.insert(line);
                }
            }
        }
    }
    let mut out = Vec::new();
    let mut last: Option<(&str, [u8; 4], &Item)> = None;
    for it in ordered {
        match (&it.text, &it.shape) {
            (Some(t), Shape::Polyline(a)) if a.len() == 3 => {
                // Le texte suit l'élément dont il a les traits : même calque, même objet.
                let (key, color, owner) = last.unwrap_or(("text", [0, 0, 0, 255], it));
                out.push((key, owner, Entry::Text(t.as_str(), a.as_slice(), color)));
            }
            (Some(_), _) => continue,
            (None, shape) => {
                let key = layer_key(&it.category);
                let color = style
                    .category(crate::scene::base_category(&it.category))
                    .color;
                last = Some((key, color, it));
                if matches!(shape, Shape::Polyline(pts) if it.stroke && glyphs.contains(pts)) {
                    continue;
                }
                out.push((key, it, Entry::Item(it)));
            }
        }
    }
    out
}

fn write_entry(out: &mut String, scene: &Scene, entry: &Entry<'_>, o: &SvgOptions<'_>) {
    match entry {
        Entry::Item(it) => {
            let look = it
                .category
                .split_once('@')
                .and_then(|(_, state)| scene.phase_looks.get(state));
            let mut painter = SvgPainter {
                out,
                extent: o.extent,
            };
            paint_item(&mut painter, it, o.style, look, o.scale);
        }
        Entry::Text(t, a, color) => write_text(out, t, a, o.extent, *color),
    }
}

/// Dessin du niveau dans l'ordre de l'écran, sans l'élément racine : `<g …>` autour des éléments
/// voisins de mêmes attributs, donnés par `attributes` (S14.17).
pub(crate) fn body(
    scene: &Scene,
    o: &SvgOptions<'_>,
    attributes: &dyn Fn(&Item) -> String,
) -> String {
    let mut out = String::new();
    let mut open: Option<String> = None;
    for (_, it, entry) in entries(scene, o.level, o.style) {
        let a = attributes(it);
        if open.as_ref() != Some(&a) {
            if open.is_some() {
                out.push_str("</g>\n");
            }
            let _ = writeln!(out, "<g{a}>");
            open = Some(a);
        }
        write_entry(&mut out, scene, &entry, o);
    }
    if open.is_some() {
        out.push_str("</g>\n");
    }
    out
}

/// SVG de la scène : un groupe par calque, dans l'ordre de leur première apparition.
pub fn write(scene: &Scene, o: &SvgOptions<'_>) -> String {
    let e = o.extent;
    let (w, h) = ((e[2] - e[0]).max(1.0), (e[3] - e[1]).max(1.0));
    // Calques : éléments à dessiner et textes, dans l'ordre.
    let mut layers: Vec<(&str, Vec<Entry<'_>>)> = Vec::new();
    for (key, _, entry) in entries(scene, o.level, o.style) {
        match layers.iter_mut().find(|(k, _)| *k == key) {
            Some((_, v)) => v.push(entry),
            None => layers.push((key, vec![entry])),
        }
    }
    let mut out = String::new();
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    let _ = writeln!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" version="1.1" width="{}mm" height="{}mm" viewBox="0 0 {} {}">"#,
        num(w / o.scale),
        num(h / o.scale),
        num(w),
        num(h)
    );
    let _ = writeln!(out, "<title>{}</title>", escape(o.title));
    if o.white {
        let _ = writeln!(
            out,
            r##"<rect id="background" x="0" y="0" width="{}" height="{}" fill="#ffffff"/>"##,
            num(w),
            num(h)
        );
    }
    for (key, entries) in &layers {
        let _ = writeln!(out, r#"<g id="{}">"#, escape(&group_id(key)));
        let _ = writeln!(
            out,
            "<title>{}</title>",
            escape(&layer_name(o.language, key))
        );
        for entry in entries {
            write_entry(&mut out, scene, entry, o);
        }
        out.push_str("</g>\n");
    }
    out.push_str("</svg>\n");
    out
}
