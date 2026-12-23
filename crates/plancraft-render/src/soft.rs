//! Rendu logiciel des vues 2D (S14.22) : mêmes maillages que le GPU ([`crate::mesh`]), même
//! ordre de dessin, anticrénelage par 4 échantillons comme la passe du GPU
//! ([`crate::gpu::SAMPLES`]). Il sert dans le navigateur, où la relecture d'une image du GPU
//! n'est qu'asynchrone : `view.render`, `view.export` en PNG, `proposal.preview` et
//! `variant.compare` y donnent ainsi une image sans carte graphique, à quelques pixels près de
//! celle du bureau (REQ-04).

use plancraft_commands::view::{ghost_style, grid_step, style, PlanView, Style, GRID_MIN_PX};
use plancraft_model::ProjectId;

use crate::mesh::{self, Mesh};
use crate::scene::{self, Item, Point, Scene, Shape};
use crate::{underlay, Image, UnderlayLayer};

/// Positions des 4 échantillons dans un pixel (motif standard de l'anticrénelage 4×).
const SAMPLE_POS: [[f32; 2]; 4] = [
    [0.375, 0.125],
    [0.875, 0.375],
    [0.125, 0.625],
    [0.625, 0.875],
];
/// Hauteur d'une bande rendue d'un coup, en pixels : borne la mémoire des échantillons.
const BAND: u32 = 256;
/// Côté des tuiles d'un grand export (la mémoire du navigateur est comptée).
pub const SOFT_TILE: u32 = 2048;
/// Côté des tuiles de pavage, en mm : même découpage, donc même ordre de dessin, que le GPU.
const TILE_MM: f64 = crate::TILE_MM;

/// Rendu logiciel d'un plan, d'une élévation, d'une coupe ou d'une feuille.
#[derive(Default)]
pub struct SoftRenderer {
    background: Option<[f64; 4]>,
}

/// Triangle à peindre, sommets en pixels de l'image entière.
struct Tri {
    p: [[f32; 2]; 3],
    c: [[f32; 4]; 3],
    bbox: [f32; 4],
}

/// Texture d'un calque de fond posée sur son quadrilatère, en pixels de l'image.
struct Quad {
    /// Haut gauche, haut droit, bas gauche : repère affine de la texture.
    o: [f32; 2],
    u: [f32; 2],
    v: [f32; 2],
    w: u32,
    h: u32,
    rgba: Vec<u8>,
    opacity: f32,
    bbox: [f32; 4],
}

impl SoftRenderer {
    pub fn new() -> Self {
        Self::default()
    }

    /// Fond des prochaines images (`None` : blanc).
    pub fn set_background(&mut self, rgba: Option<[f64; 4]>) {
        self.background = rgba;
    }

    /// Image de la vue : mêmes calques, maillages et ordre que [`crate::PlanRenderer`].
    pub fn render_full(
        &mut self,
        scene: &Scene,
        view: &PlanView,
        level: Option<ProjectId>,
        ghost: Option<ProjectId>,
        underlays: &[UnderlayLayer<'_>],
    ) -> Image {
        let [w, h] = [view.viewport[0].max(1), view.viewport[1].max(1)];
        let k = view.px_per_mm();
        let st: Style = style(&view.style_id)
            .or_else(|| style("standard"))
            .expect("style standard");
        let visible = view.visible();
        let (origin, tiles) = level_meshes(scene, view, level, &st, None);
        let ghost = ghost.filter(|g| Some(*g) != level);
        let mut meshes: Vec<Mesh> = Vec::new();
        if view.grid {
            meshes.push(mesh::grid(
                visible,
                grid_step(k, GRID_MIN_PX),
                1.0 / k,
                origin,
            ));
        }
        let vector = underlay::vector_mesh(underlays, visible, origin, 1.0 / k);
        if !vector.is_empty() {
            meshes.push(vector);
        }
        let on_screen = |b: &[f64; 4]| {
            b[0] <= visible[2] && b[2] >= visible[0] && b[1] <= visible[3] && b[3] >= visible[1]
        };
        meshes.extend(tiles.into_iter().filter(|(b, _)| on_screen(b)).map(|t| t.1));
        if let Some(g) = ghost {
            let (_, gt) = level_meshes(scene, view, Some(g), &ghost_style(), Some(origin));
            meshes.extend(gt.into_iter().filter(|(b, _)| on_screen(b)).map(|t| t.1));
        }
        // Repère des pixels : y vers le bas, centre de la vue au milieu de l'image.
        let to_px = |x: f64, y: f64| -> [f32; 2] {
            [
                ((x - view.center[0]) * k + f64::from(w) / 2.0) as f32,
                (f64::from(h) / 2.0 - (y - view.center[1]) * k) as f32,
            ]
        };
        let mut tris = Vec::new();
        for m in &meshes {
            for t in m.indices.chunks_exact(3) {
                let vs = [
                    &m.vertices[t[0] as usize],
                    &m.vertices[t[1] as usize],
                    &m.vertices[t[2] as usize],
                ];
                let p =
                    vs.map(|v| to_px(f64::from(v.p[0]) + origin[0], f64::from(v.p[1]) + origin[1]));
                let bbox = [
                    p[0][0].min(p[1][0]).min(p[2][0]),
                    p[0][1].min(p[1][1]).min(p[2][1]),
                    p[0][0].max(p[1][0]).max(p[2][0]),
                    p[0][1].max(p[1][1]).max(p[2][1]),
                ];
                if bbox[2] < 0.0 || bbox[0] > w as f32 || bbox[3] < 0.0 || bbox[1] > h as f32 {
                    continue;
                }
                tris.push(Tri {
                    p,
                    c: vs.map(|v| v.color),
                    bbox,
                });
            }
        }
        // Calques de fond en image, à la finesse du zoom (comme les textures du GPU).
        let mut quads = Vec::new();
        for layer in underlays.iter().filter(|l| l.underlay.vector.is_none()) {
            let u = layer.underlay;
            let e = underlay::raster_exponent(u, k);
            let Ok(r) = underlay::raster(layer, e, crate::MAX_UNDERLAY_TEXTURE) else {
                continue;
            };
            let c = u.corners().map(|c| to_px(c[0], c[1]));
            let bbox = [
                c.iter().map(|p| p[0]).fold(f32::INFINITY, f32::min),
                c.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min),
                c.iter().map(|p| p[0]).fold(f32::NEG_INFINITY, f32::max),
                c.iter().map(|p| p[1]).fold(f32::NEG_INFINITY, f32::max),
            ];
            quads.push(Quad {
                o: c[0],
                u: [c[1][0] - c[0][0], c[1][1] - c[0][1]],
                v: [c[3][0] - c[0][0], c[3][1] - c[0][1]],
                w: r.width,
                h: r.height,
                rgba: r.rgba,
                opacity: u.opacity.clamp(0.0, 1.0) as f32,
                bbox,
            });
        }
        let clear = self
            .background
            .unwrap_or([1.0, 1.0, 1.0, 1.0])
            .map(|v| v as f32);
        let mut rgba = vec![0u8; w as usize * h as usize * 4];
        let mut y0 = 0;
        while y0 < h {
            let bh = BAND.min(h - y0);
            let mut band = Band::new(w, y0, bh, clear);
            for q in &quads {
                band.quad(q);
            }
            for t in &tris {
                band.triangle(t);
            }
            band.resolve(&mut rgba[(y0 as usize * w as usize * 4)..]);
            y0 += bh;
        }
        Image {
            width: w,
            height: h,
            rgba,
        }
    }
}

/// Maillages d'un niveau par tuile, dans l'ordre du GPU : tuiles de [`TILE_MM`] dans l'ordre
/// des clés, repères `label…` en dernier ; `ghost_origin` : niveau fantôme en contours seuls.
fn level_meshes(
    scene: &Scene,
    view: &PlanView,
    level: Option<ProjectId>,
    st: &Style,
    ghost_origin: Option<Point>,
) -> (Point, Vec<([f64; 4], Mesh)>) {
    let ghost = ghost_origin.is_some();
    let indices: Vec<usize> = level
        .map(|l| scene.on_level(l).map(|(i, _)| i).collect())
        .unwrap_or_default();
    let b = scene::bbox(
        indices
            .iter()
            .flat_map(|&i| scene.items[i].shape.points().iter()),
    );
    let origin = ghost_origin.unwrap_or([(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0]);
    let mut tiles: std::collections::BTreeMap<(i64, i64), ([f64; 4], Mesh)> =
        std::collections::BTreeMap::new();
    let scale = f64::from(view.scale);
    for &i in &indices {
        let item = &scene.items[i];
        let ib = item.bbox();
        let key = if item.category.starts_with("label") {
            (i64::MAX, i64::MAX)
        } else {
            (
                (((ib[0] + ib[2]) / 2.0) / TILE_MM).floor() as i64,
                (((ib[1] + ib[3]) / 2.0) / TILE_MM).floor() as i64,
            )
        };
        let (tb, m) = tiles.entry(key).or_insert((
            [
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            ],
            Mesh::default(),
        ));
        let margin = 2.0 * scale;
        *tb = [
            tb[0].min(ib[0] - margin),
            tb[1].min(ib[1] - margin),
            tb[2].max(ib[2] + margin),
            tb[3].max(ib[3] + margin),
        ];
        if ghost {
            let wall_piece = scene::base_category(&item.category) == "wall"
                && matches!(item.shape, Shape::Polygon(_));
            if wall_piece || item.category.starts_with("room") || item.category.starts_with("label")
            {
                continue;
            }
            let outline = Item {
                stroke: true,
                layers: Vec::new(),
                ..item.clone()
            };
            m.append(&mesh::item_mesh(&outline, st, scale, origin));
        } else {
            let look = item
                .category
                .split_once('@')
                .and_then(|(_, state)| scene.phase_looks.get(state));
            m.append(&mesh::item_mesh_phased(item, st, look, scale, origin));
        }
    }
    (origin, tiles.into_values().collect())
}

/// Bande de l'image : 4 échantillons par pixel, couleurs prémultipliées comme celles que
/// mélange le GPU.
struct Band {
    w: u32,
    y0: u32,
    h: u32,
    px: Vec<[[f32; 4]; 4]>,
}

impl Band {
    fn new(w: u32, y0: u32, h: u32, clear: [f32; 4]) -> Self {
        Self {
            w,
            y0,
            h,
            px: vec![[clear; 4]; w as usize * h as usize],
        }
    }

    /// Mélange « par-dessus » (facteurs `SrcAlpha`, `OneMinusSrcAlpha`, comme le GPU).
    fn blend(dst: &mut [f32; 4], src: [f32; 4]) {
        let a = src[3];
        for i in 0..4 {
            dst[i] = src[i] * a + dst[i] * (1.0 - a);
        }
    }

    /// Pixels de la bande couverts par `bbox` : colonnes et lignes (relatives à la bande).
    fn span(&self, bbox: [f32; 4]) -> Option<(u32, u32, u32, u32)> {
        let x0 = bbox[0].floor().max(0.0) as u32;
        let x1 = (bbox[2].ceil().max(0.0) as u32).min(self.w);
        let top = self.y0 as f32;
        let y0 = (bbox[1] - top).floor().max(0.0) as u32;
        let y1 = ((bbox[3] - top).ceil().max(0.0) as u32).min(self.h);
        (x0 < x1 && y0 < y1).then_some((x0, x1, y0, y1))
    }

    fn triangle(&mut self, t: &Tri) {
        let Some((x0, x1, y0, y1)) = self.span(t.bbox) else {
            return;
        };
        let [a, b, c] = t.p;
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if area.abs() < 1e-12 {
            return;
        }
        let uniform = t.c[0] == t.c[1] && t.c[1] == t.c[2];
        let edge = |p: [f32; 2], q: [f32; 2], s: [f32; 2]| {
            (q[0] - p[0]) * (s[1] - p[1]) - (q[1] - p[1]) * (s[0] - p[0])
        };
        for y in y0..y1 {
            let gy = (self.y0 + y) as f32;
            for x in x0..x1 {
                let cell = &mut self.px[(y * self.w + x) as usize];
                for (k, sp) in SAMPLE_POS.iter().enumerate() {
                    let s = [x as f32 + sp[0], gy + sp[1]];
                    let w0 = edge(b, c, s) / area;
                    let w1 = edge(c, a, s) / area;
                    let w2 = edge(a, b, s) / area;
                    if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                        continue;
                    }
                    let col = if uniform {
                        t.c[0]
                    } else {
                        std::array::from_fn(|i| w0 * t.c[0][i] + w1 * t.c[1][i] + w2 * t.c[2][i])
                    };
                    Self::blend(&mut cell[k], col);
                }
            }
        }
    }

    fn quad(&mut self, q: &Quad) {
        let Some((x0, x1, y0, y1)) = self.span(q.bbox) else {
            return;
        };
        // Inverse du repère affine (u, v) de la texture.
        let det = q.u[0] * q.v[1] - q.u[1] * q.v[0];
        if det.abs() < 1e-12 {
            return;
        }
        for y in y0..y1 {
            let gy = (self.y0 + y) as f32;
            for x in x0..x1 {
                let cell = &mut self.px[(y * self.w + x) as usize];
                for (k, sp) in SAMPLE_POS.iter().enumerate() {
                    let d = [x as f32 + sp[0] - q.o[0], gy + sp[1] - q.o[1]];
                    let s = (d[0] * q.v[1] - d[1] * q.v[0]) / det;
                    let t = (q.u[0] * d[1] - q.u[1] * d[0]) / det;
                    if !(0.0..1.0).contains(&s) || !(0.0..1.0).contains(&t) {
                        continue;
                    }
                    let tx = ((s * q.w as f32) as u32).min(q.w - 1);
                    let ty = ((t * q.h as f32) as u32).min(q.h - 1);
                    let i = ((ty * q.w + tx) * 4) as usize;
                    let px = &q.rgba[i..i + 4];
                    let col = [
                        f32::from(px[0]) / 255.0,
                        f32::from(px[1]) / 255.0,
                        f32::from(px[2]) / 255.0,
                        f32::from(px[3]) / 255.0 * q.opacity,
                    ];
                    Self::blend(&mut cell[k], col);
                }
            }
        }
    }

    /// Moyenne des échantillons, en octets.
    fn resolve(&self, out: &mut [u8]) {
        for (i, cell) in self.px.iter().enumerate() {
            for c in 0..4 {
                let v = cell.iter().map(|s| s[c]).sum::<f32>() / 4.0;
                out[i * 4 + c] = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }
    }
}
