//! Pavage en triangles (lyon) : remplissages, contours, hachures, tirets, grille.
//!
//! Les sommets sont en mm relatifs à une origine choisie près de la scène (`f32` précis même loin
//! de l'origine du projet). Les épaisseurs de trait sont en mm papier, donc `épaisseur × échelle`
//! en mm du projet (REQ-05) : zoomer ne refait pas le pavage.

use lyon::math::point;
use lyon::path::Path;
use lyon::tessellation::{
    BuffersBuilder, FillOptions, FillTessellator, FillVertex, LineCap, LineJoin, StrokeOptions,
    StrokeTessellator, StrokeVertex, VertexBuffers,
};
use plancraft_commands::view::{CategoryStyle, Dash, Style};

use crate::hatch;
use plancraft_model::PhaseHatch;

use crate::scene::{Item, PhaseLook, Point, Shape};

/// Sommet envoyé au GPU.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub p: [f32; 2],
    pub color: [f32; 4],
}

/// Épaisseur des lignes de hachure, en mm papier.
pub const HATCH_STROKE_MM: f64 = 0.13;

/// Triangles prêts à dessiner.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

fn rgba(c: [u8; 4]) -> [f32; 4] {
    c.map(|v| f32::from(v) / 255.0)
}

impl Mesh {
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// Ajoute un autre maillage à la suite.
    pub fn append(&mut self, other: &Mesh) {
        let base = self.vertices.len() as u32;
        self.vertices.extend_from_slice(&other.vertices);
        self.indices.extend(other.indices.iter().map(|i| i + base));
    }

    fn path(points: &[Point], origin: Point, closed: bool) -> Option<Path> {
        let (first, rest) = points.split_first()?;
        let rel = |p: &Point| point((p[0] - origin[0]) as f32, (p[1] - origin[1]) as f32);
        let mut b = Path::builder();
        b.begin(rel(first));
        for p in rest {
            b.line_to(rel(p));
        }
        b.end(closed);
        Some(b.build())
    }

    /// Remplit un polygone.
    pub fn fill(&mut self, polygon: &[Point], origin: Point, color: [u8; 4]) {
        let Some(path) = Self::path(polygon, origin, true) else {
            return;
        };
        let color = rgba(color);
        let mut buf: VertexBuffers<Vertex, u32> = VertexBuffers::new();
        let _ = FillTessellator::new().tessellate_path(
            &path,
            &FillOptions::tolerance(0.01),
            &mut BuffersBuilder::new(&mut buf, |v: FillVertex| Vertex {
                p: v.position().to_array(),
                color,
            }),
        );
        self.push(buf);
    }

    /// Trace une ligne brisée de largeur `width` (mm du projet).
    pub fn stroke(
        &mut self,
        points: &[Point],
        closed: bool,
        origin: Point,
        width: f64,
        color: [u8; 4],
    ) {
        let Some(path) = Self::path(points, origin, closed) else {
            return;
        };
        let color = rgba(color);
        let mut buf: VertexBuffers<Vertex, u32> = VertexBuffers::new();
        let options = StrokeOptions::tolerance(0.01)
            .with_line_width(width as f32)
            .with_line_join(LineJoin::MiterClip)
            .with_line_cap(if closed {
                LineCap::Butt
            } else {
                LineCap::Square
            });
        let _ = StrokeTessellator::new().tessellate_path(
            &path,
            &options,
            &mut BuffersBuilder::new(&mut buf, |v: StrokeVertex| Vertex {
                p: v.position().to_array(),
                color,
            }),
        );
        self.push(buf);
    }

    fn push(&mut self, buf: VertexBuffers<Vertex, u32>) {
        let base = self.vertices.len() as u32;
        self.vertices.extend(buf.vertices);
        self.indices
            .extend(buf.indices.into_iter().map(|i| i + base));
    }

    /// Trait d'une catégorie : plein ou en tirets, épaisseur en mm papier à l'échelle.
    pub fn styled(
        &mut self,
        points: &[Point],
        closed: bool,
        origin: Point,
        s: &CategoryStyle,
        scale: f64,
    ) {
        paint_styled(
            &mut MeshPainter { mesh: self, origin },
            points,
            closed,
            s,
            scale,
        );
    }
}

/// Nombre de motifs (tirets, hachures) d'un tracé au-delà duquel il n'est plus détaillé : une
/// ligne démesurée épuiserait la mémoire. À l'échelle 1:50, plus d'un kilomètre.
pub(crate) const MAX_PATTERNS: f64 = 20_000.0;

/// Découpe une ligne brisée en tirets `on` / `off` (mm du projet). Trait plein pour une ligne
/// démesurée ([`MAX_PATTERNS`]).
pub fn dashes(points: &[Point], on: f64, off: f64) -> Vec<Vec<Point>> {
    let mut out = Vec::new();
    let length: f64 = points
        .windows(2)
        .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
        .sum();
    let patterns = length / (on + off.max(0.0));
    if on <= 0.0 || points.len() < 2 || !patterns.is_finite() || patterns > MAX_PATTERNS {
        return vec![points.to_vec()];
    }
    let mut drawing = true;
    let mut left = on;
    let mut current = vec![points[0]];
    for w in points.windows(2) {
        let (mut a, b) = (w[0], w[1]);
        let mut seg = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        while seg > 0.0 {
            let step = left.min(seg);
            let t = step / seg;
            let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            if drawing {
                current.push(p);
            }
            seg -= step;
            left -= step;
            a = p;
            if left <= 1e-9 {
                if drawing {
                    out.push(std::mem::take(&mut current));
                } else {
                    current = vec![p];
                }
                drawing = !drawing;
                left = if drawing { on } else { off };
            }
        }
    }
    if drawing && current.len() > 1 {
        out.push(current);
    }
    out
}

/// Pavage d'un élément dans un style, à l'échelle `1:scale` : remplissage des couches, hachures
/// (si le style les active), contour.
pub fn item_mesh(item: &Item, style: &Style, scale: f64, origin: Point) -> Mesh {
    item_mesh_phased(item, style, None, scale, origin)
}

/// Remplissage clair d'un état de phase : sa couleur éclaircie (aplat lisible sous les traits).
/// Couleur claire (luminance relative > 0,45) : peu lisible en trait sur fond blanc, surtout en
/// impression noir et blanc.
pub fn light(c: [u8; 4]) -> bool {
    let y = 0.299 * f64::from(c[0]) + 0.587 * f64::from(c[1]) + 0.114 * f64::from(c[2]);
    y > 0.45 * 255.0
}

pub fn tint(c: [u8; 4]) -> [u8; 4] {
    let l = |v: u8| (255.0 - (255.0 - f64::from(v)) * 0.3).round() as u8;
    [l(c[0]), l(c[1]), l(c[2]), 255]
}

/// Catégorie d'un parement de façade, suivie de sa couleur (`cladding@material-a8553a`).
pub const CLADDING: &str = "cladding";
const CLADDING_COLOR: &str = "material-";

/// Catégorie d'un parement de couleur `#rrggbb`.
pub fn cladding_category(color: &str) -> String {
    format!(
        "{CLADDING}@{CLADDING_COLOR}{}",
        color.trim_start_matches('#')
    )
}

/// Couleur d'un parement, éclaircie d'un tiers pour laisser lire les traits.
pub fn cladding_fill(category: &str) -> Option<[u8; 4]> {
    let hex = category.split_once('@')?.1.strip_prefix(CLADDING_COLOR)?;
    let c = plancraft_commands::phase::parse_color(&format!("#{hex}"))?;
    let l = |v: u8| (255.0 - (255.0 - f64::from(v)) * 0.65).round() as u8;
    Some([l(c[0]), l(c[1]), l(c[2]), 255])
}

/// Surface de dessin : le même code de dessin des éléments ([`paint_item`]) sert l'écran (pavage
/// en triangles, [`Mesh`]) et l'export PDF (S11.3). Points en mm du projet, épaisseurs en mm du
/// projet.
pub trait Painter {
    /// Remplit un polygone.
    fn fill(&mut self, polygon: &[Point], color: [u8; 4]);
    /// Trace une ligne brisée de largeur `width`.
    fn stroke(&mut self, points: &[Point], closed: bool, width: f64, color: [u8; 4]);
}

/// Pavage autour d'une origine (sommets `f32` relatifs).
struct MeshPainter<'a> {
    mesh: &'a mut Mesh,
    origin: Point,
}

impl Painter for MeshPainter<'_> {
    fn fill(&mut self, polygon: &[Point], color: [u8; 4]) {
        self.mesh.fill(polygon, self.origin, color);
    }
    fn stroke(&mut self, points: &[Point], closed: bool, width: f64, color: [u8; 4]) {
        self.mesh.stroke(points, closed, self.origin, width, color);
    }
}

/// Trait d'une catégorie : plein ou en tirets, épaisseur en mm papier à l'échelle.
pub fn paint_styled(
    p: &mut impl Painter,
    points: &[Point],
    closed: bool,
    s: &CategoryStyle,
    scale: f64,
) {
    let width = s.stroke_mm * scale;
    match s.dash {
        Dash::Solid => p.stroke(points, closed, width, s.color),
        Dash::Dashed { on_mm, off_mm } => {
            let mut pts = points.to_vec();
            if closed {
                if let Some(first) = points.first() {
                    pts.push(*first);
                }
            }
            for d in dashes(&pts, on_mm * scale, off_mm * scale) {
                p.stroke(&d, false, width, s.color);
            }
        }
    }
}

/// Pavage d'un élément, habillé de l'apparence de son état de phase s'il en a une (S16.1) :
/// couleur et trait de l'état ; aplat clair ou hachures de la couleur de l'état à la place des
/// hachures des matériaux.
pub fn item_mesh_phased(
    item: &Item,
    style: &Style,
    look: Option<&PhaseLook>,
    scale: f64,
    origin: Point,
) -> Mesh {
    let mut m = Mesh::default();
    paint_item(
        &mut MeshPainter {
            mesh: &mut m,
            origin,
        },
        item,
        style,
        look,
        scale,
    );
    m
}

/// Dessin d'un élément dans un style, à l'échelle `1:scale`, sur une surface quelconque :
/// remplissage, hachures (des matériaux ou de l'état de phase), limites de couches, contour.
pub fn paint_item(
    m: &mut impl Painter,
    item: &Item,
    style: &Style,
    look: Option<&PhaseLook>,
    scale: f64,
) {
    let category = crate::scene::base_category(&item.category);
    let mut cat = style.category(category);
    let hatching = style.resolve(category).0.hatching;
    let hatch = look.map_or(PhaseHatch::None, |l| l.hatch);
    // Contour d'un état de couleur claire (jaune du démoli) : trait de l'état dans l'encre du
    // style, l'aplat et les hachures gardent la couleur de l'état (S14.12/REQ-02 : lisible en
    // noir et blanc).
    let mut contour = None;
    if let Some(l) = look {
        if light(l.color) {
            contour = Some(cat.color);
        }
        cat.color = l.color;
        cat.dash = l.dash;
        if l.hatch == PhaseHatch::Solid {
            cat.fill = cat.fill.map(|_| tint(l.color));
        }
    }
    if let Some(c) = cladding_fill(&item.category) {
        cat.fill = cat.fill.map(|_| c);
    }
    if let Shape::Polygon(poly) = &item.shape {
        if let Some(fill) = cat.fill {
            m.fill(poly, fill);
        }
        // Hachures de l'état sur les parties coupées (S16.1/REQ-06, REQ-07).
        if cat.fill.is_some() && matches!(hatch, PhaseHatch::Diagonal | PhaseHatch::Cross) {
            let h = crate::hatch::Hatch {
                angle_deg: 45.0,
                spacing_mm: 1.2,
                cross: hatch == PhaseHatch::Cross,
                color: cat.color,
            };
            for s in hatch::segments(poly, &h, scale) {
                m.stroke(&s, false, HATCH_STROKE_MM * scale, h.color);
            }
        }
    }
    for layer in &item.layers {
        if !hatching {
            continue;
        }
        if hatch == PhaseHatch::None {
            if let Some(h) = hatch::pattern(&layer.material) {
                for s in hatch::segments(&layer.polygon, &h, scale) {
                    m.stroke(&s, false, HATCH_STROKE_MM * scale, h.color);
                }
            }
        }
        // Limite entre couches : trait fin de la couleur du contour.
        m.stroke(&layer.polygon, true, HATCH_STROKE_MM * scale, cat.color);
    }
    if item.stroke {
        let mut cat = cat;
        if let Some(c) = contour {
            cat.color = c;
        }
        let pts = item.shape.points();
        // Ligne brisée qui revient à son départ : tracée fermée (angle net au départ).
        let looped =
            matches!(item.shape, Shape::Polyline(_)) && pts.len() > 2 && pts.first() == pts.last();
        if looped {
            paint_styled(m, &pts[..pts.len() - 1], true, &cat, scale);
        } else {
            let closed = matches!(item.shape, Shape::Polygon(_));
            paint_styled(m, pts, closed, &cat, scale);
        }
    }
}

/// Lignes de grille sur la partie `visible`, pas `step` (mm), d'un pixel d'épaisseur (`px_mm` :
/// mm du projet par pixel). Les axes x = 0 et y = 0 sont plus marqués.
pub fn grid(visible: [f64; 4], step: f64, px_mm: f64, origin: Point) -> Mesh {
    let mut m = Mesh::default();
    let minor = [228, 228, 228, 255];
    let axis = [170, 170, 170, 255];
    let x0 = (visible[0] / step).floor() as i64;
    let x1 = (visible[2] / step).ceil() as i64;
    let y0 = (visible[1] / step).floor() as i64;
    let y1 = (visible[3] / step).ceil() as i64;
    // Garde-fou : jamais plus de 2 000 lignes par direction.
    if x1 - x0 > 2000 || y1 - y0 > 2000 {
        return m;
    }
    for i in x0..=x1 {
        let x = i as f64 * step;
        let c = if i == 0 { axis } else { minor };
        m.stroke(&[[x, visible[1]], [x, visible[3]]], false, origin, px_mm, c);
    }
    for j in y0..=y1 {
        let y = j as f64 * step;
        let c = if j == 0 { axis } else { minor };
        m.stroke(&[[visible[0], y], [visible[2], y]], false, origin, px_mm, c);
    }
    m
}
