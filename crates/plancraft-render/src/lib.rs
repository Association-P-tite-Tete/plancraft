//! Rendu de PlanCraft : vue plan 2D (S06.1) et vue 3D (S06.2, modules [`model3d`], [`view3d`]).
//!
//! La vue ne fait que lire (INV-2) : une [`Scene`] tirée du modèle et l'état de la vue
//! ([`PlanView`], commandes `view.*`). Le pavage d'un niveau est mis en cache par échelle, style
//! et version des objets : zoomer et déplacer ne changent que la caméra (REQ-08, REQ-15).

// Dans le navigateur, le rendu passe par une surface de canevas (S14.x) : la relecture d'image
// et le cache ne servent qu'en natif.
#![cfg_attr(target_arch = "wasm32", allow(dead_code, unused_imports))]

pub mod annotation;
pub mod app;
pub mod carrez;
pub mod command;
pub mod defect;
pub mod dimension;
pub mod dossier;
pub mod dxf;
pub mod elec;
pub mod elevation;
pub mod export;
pub mod export3d;
pub mod gpu;
pub mod gpu3d;
pub mod grid;
pub mod hatch;
#[cfg(not(target_arch = "wasm32"))]
pub mod hd;
pub mod hvac;
pub mod index;
pub mod interactive;
pub mod iptc;
pub mod keymap_pdf;
pub mod kitchen;
pub mod lot;
mod marker_name;
pub mod material;
pub mod mesh;
pub mod model;
pub mod model3d;
pub mod network;
pub mod object;
pub mod opening_preview;
pub mod pdf;
pub mod phase;
#[cfg(not(target_arch = "wasm32"))]
pub mod print3d;
pub mod proposal;
pub mod review;
pub mod roof_plan;
pub mod room_label;
pub mod scene;
pub mod schedule;
pub mod section;
pub mod selection_box;
pub mod sheet;
pub mod site;
pub mod siteplan;
pub mod snap;
pub mod soft;
#[cfg(not(target_arch = "wasm32"))]
pub mod sun_study;
pub mod sunlight;
pub mod svg;
pub mod takeoff;
pub mod text;
pub mod textures;
pub mod titleblock;
pub mod tools;
pub mod underlay;
pub mod variant;
pub mod view3d;
pub mod visit;

use plancraft_commands::view::{ghost_style, grid_step, style, PlanView, Style, GRID_MIN_PX};
use plancraft_model::ProjectId;

/// Rendu d'une vue 2D en image : le GPU au bureau, le rendu logiciel dans le navigateur
/// (S14.22), derrière les mêmes commandes.
pub trait Raster2d {
    /// Image de la vue, avec niveau fantôme et calques de fond.
    fn render_full(
        &mut self,
        scene: &Scene,
        view: &PlanView,
        level: Option<ProjectId>,
        ghost: Option<ProjectId>,
        underlays: &[UnderlayLayer<'_>],
    ) -> Image;
    /// Côté maximal d'une tuile d'un grand export, en pixels.
    fn tile_side(&self) -> u32;
    /// Fond des prochaines images (`None` : fond habituel).
    fn set_background(&mut self, rgba: Option<[f64; 4]>);
}

#[cfg(not(target_arch = "wasm32"))]
impl Raster2d for PlanRenderer {
    fn render_full(
        &mut self,
        scene: &Scene,
        view: &PlanView,
        level: Option<ProjectId>,
        ghost: Option<ProjectId>,
        underlays: &[UnderlayLayer<'_>],
    ) -> Image {
        PlanRenderer::render_full(self, scene, view, level, ghost, underlays)
    }
    fn tile_side(&self) -> u32 {
        self.gpu.max_texture_side()
    }
    fn set_background(&mut self, rgba: Option<[f64; 4]>) {
        self.gpu.set_background(rgba);
    }
}

impl Raster2d for soft::SoftRenderer {
    fn render_full(
        &mut self,
        scene: &Scene,
        view: &PlanView,
        level: Option<ProjectId>,
        ghost: Option<ProjectId>,
        underlays: &[UnderlayLayer<'_>],
    ) -> Image {
        soft::SoftRenderer::render_full(self, scene, view, level, ghost, underlays)
    }
    fn tile_side(&self) -> u32 {
        soft::SOFT_TILE
    }
    fn set_background(&mut self, rgba: Option<[f64; 4]>) {
        soft::SoftRenderer::set_background(self, rgba);
    }
}

/// Rendu des images 2D des commandes : GPU au bureau, logiciel dans le navigateur.
#[cfg(not(target_arch = "wasm32"))]
pub type Renderer2d = PlanRenderer;
/// Rendu des images 2D des commandes : GPU au bureau, logiciel dans le navigateur.
#[cfg(target_arch = "wasm32")]
pub type Renderer2d = soft::SoftRenderer;

pub use gpu::{Adapter, Camera, Gpu, GpuMesh, GpuQuad, GpuTexture, RenderError};
pub use index::SpatialIndex;
pub use mesh::Mesh;
pub use model::plan_scene;
pub use scene::{Item, Layer, Point, Scene, Shape};
pub use underlay::UnderlayLayer;

/// Image RGBA 8 bits, lignes de haut en bas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Image {
    /// Pixel `(x, y)`.
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * self.width + x) * 4) as usize;
        [
            self.rgba[i],
            self.rgba[i + 1],
            self.rgba[i + 2],
            self.rgba[i + 3],
        ]
    }

    /// Couleurs prémultipliées (rendu sur fond transparent) ramenées en couleurs droites, comme
    /// les attend le PNG.
    pub fn unpremultiply(&mut self) {
        for px in self.rgba.chunks_exact_mut(4) {
            let a = u32::from(px[3]);
            if a > 0 && a < 255 {
                for c in &mut px[..3] {
                    *c = ((u32::from(*c) * 255 + a / 2) / a).min(255) as u8;
                }
            }
        }
    }

    /// Encodage PNG.
    pub fn to_png(&self) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, self.width, self.height);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut w = enc.write_header().expect("en-tête PNG");
            w.write_image_data(&self.rgba).expect("image PNG");
        }
        out
    }

    /// Décodage d'un PNG RGBA 8 bits.
    pub fn from_png(bytes: &[u8]) -> Result<Self, String> {
        let dec = png::Decoder::new(std::io::Cursor::new(bytes));
        let mut r = dec.read_info().map_err(|e| e.to_string())?;
        let mut buf = vec![0; r.output_buffer_size().ok_or("PNG trop grand")?];
        let info = r.next_frame(&mut buf).map_err(|e| e.to_string())?;
        if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
            return Err("PNG RGBA 8 bits attendu".into());
        }
        buf.truncate(info.buffer_size());
        Ok(Self {
            width: info.width,
            height: info.height,
            rgba: buf,
        })
    }

    /// Part des pixels dont un canal diffère de plus de `threshold` (0 à 1) ; 1 si les tailles
    /// diffèrent. Sert à comparer des rendus de GPU différents « à la tolérance près » (REQ-11).
    pub fn difference(&self, other: &Image, threshold: u8) -> f64 {
        if (self.width, self.height) != (other.width, other.height) {
            return 1.0;
        }
        let differing = self
            .rgba
            .chunks_exact(4)
            .zip(other.rgba.chunks_exact(4))
            .filter(|(a, b)| {
                a.iter()
                    .zip(b.iter())
                    .any(|(x, y)| x.abs_diff(*y) > threshold)
            })
            .count();
        differing as f64 / f64::from(self.width * self.height)
    }
}

/// Côté des tuiles du pavage, en mm : seules les tuiles visibles sont dessinées, le temps d'image
/// dépend de ce qui est à l'écran et non de la taille du projet (REQ-14).
pub const TILE_MM: f64 = 10_000.0;

/// Clé d'une tuile : plan de dessin, puis colonne et rangée du pavage.
pub(crate) type TileKey = (usize, i64, i64);

/// Range les éléments d'un niveau en tuiles, dans l'ordre de la scène : chacun va dans la tuile de
/// son centre. Les fonds (pièces, dalles) et les aplats de murs débordent de leur tuile ; ils ont
/// leur propre plan de dessin, sinon ils recouvriraient ce que porte la tuile d'avant (#643).
#[derive(Default)]
pub(crate) struct Paving {
    plane: usize,
    kind: Option<u8>,
}

impl Paving {
    /// Tuile de l'élément suivant, d'emprise `b`.
    pub(crate) fn key(&mut self, item: &Item, b: [f64; 4]) -> TileKey {
        // Repères superposés (`label…`, S02.4) : dans une tuile dessinée en dernier.
        if item.category.starts_with("label") {
            return (usize::MAX, i64::MAX, i64::MAX);
        }
        let filled = matches!(item.shape, Shape::Polygon(_));
        let kind = match scene::plain_category(&item.category) {
            "wall" if filled => 1,
            c if filled && room_label::background(c) => 0,
            _ => 2,
        };
        if self.kind.replace(kind).is_some_and(|k| k != kind) {
            self.plane += 1;
        }
        let at = |lo: f64, hi: f64| ((lo + hi) / 2.0 / TILE_MM).floor() as i64;
        (self.plane, at(b[0], b[2]), at(b[1], b[3]))
    }
}

/// Maillage d'une tuile et emprise de ses éléments.
struct Tile {
    bbox: [f64; 4],
    mesh: GpuMesh,
}

/// Pavage d'un niveau mis en cache.
struct Cached {
    key: CacheKey,
    origin: Point,
    tiles: Vec<Tile>,
    index: SpatialIndex,
}

#[derive(Debug, Clone, PartialEq)]
struct CacheKey {
    level: Option<ProjectId>,
    scale: u32,
    style: String,
    /// Empreinte des éléments du niveau : nombre, versions et apparence.
    fingerprint: (usize, u64, u64),
}

/// La version d'un élément ne suit souvent que ses points : sa catégorie et son contour, qui
/// choisissent le trait, comptent aussi (un meuble rehaussé passe en tireté sans bouger).
fn fingerprint(scene: &Scene, level: Option<ProjectId>) -> (usize, u64, u64) {
    let mut n = 0;
    let (mut sum, mut mix) = (0u64, 0u64);
    for (i, item) in scene.items.iter().enumerate() {
        if Some(item.level_id) == level {
            n += 1;
            let look = model::fingerprint_str(&item.category).rotate_left(u32::from(item.stroke));
            let version = item.version ^ look;
            sum = sum.wrapping_add(version);
            mix = mix.rotate_left(7) ^ (version.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ i as u64);
        }
    }
    (n, sum, mix)
}

/// Ce dont dépend l'image d'un plan, avec ses calques de fond : même clé, mêmes fonds, même image.
#[cfg(not(target_arch = "wasm32"))]
#[derive(PartialEq)]
struct ImageKey {
    view: PlanView,
    level: (Option<ProjectId>, (usize, u64, u64)),
    ghost: Option<(ProjectId, (usize, u64, u64))>,
    looks: std::collections::BTreeMap<String, scene::PhaseLook>,
}

/// Dernière image d'un plan, avec ce qu'elle montre.
#[cfg(not(target_arch = "wasm32"))]
struct Still {
    key: ImageKey,
    underlays: Vec<plancraft_model::Underlay>,
    image: Image,
}

/// Côté maximal d'une texture de calque de fond, en pixels (mémoire bornée).
pub const MAX_UNDERLAY_TEXTURE: u32 = 8192;

/// Rendu de la vue plan d'un projet.
pub struct PlanRenderer {
    gpu: Gpu,
    cache: Option<Cached>,
    /// Pavage du niveau fantôme (S01.8), à part : il n'entre pas dans l'index de sélection.
    ghost_cache: Option<Cached>,
    /// Nombre de pavages de niveau faits (tests du cache).
    pub tessellations: usize,
    /// Indices dessinés à la dernière image (tuiles visibles et grille ; mesures REQ-14).
    pub drawn_indices: u64,
    /// Textures des calques de fond (S12.1), par ressource, page et finesse : seules celles de
    /// la dernière image sont gardées.
    textures: std::collections::HashMap<(String, u32, i32), GpuTexture>,
    /// Tailles des textures de calque de fond dessinées à la dernière image (tests REQ-09).
    pub underlay_textures: Vec<[u32; 2]>,
    /// Scène 3D en cache (S06.2).
    cache3d: Option<view3d::Cached3d>,
    /// Dernière image du plan à l'écran (#674).
    #[cfg(not(target_arch = "wasm32"))]
    still: Option<Still>,
    /// Nombre d'images du plan à l'écran dessinées, hors reprises (tests du cache).
    #[cfg(not(target_arch = "wasm32"))]
    pub stills: usize,
    /// Nombre de scènes 3D construites (tests du cache, S06.2/REQ-02).
    pub scenes_3d: usize,
}

impl PlanRenderer {
    /// Oublie les pavages en cache (plan, niveau fantôme, 3D) : la prochaine image les refait,
    /// par exemple après un changement de langue de l'interface (S22.2), dont dépendent les
    /// textes du plan.
    pub fn invalidate(&mut self) {
        self.cache = None;
        self.ghost_cache = None;
        self.cache3d = None;
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.still = None;
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn new(adapter: Adapter) -> Result<Self, RenderError> {
        Ok(Self {
            gpu: Gpu::new(adapter)?,
            cache: None,
            ghost_cache: None,
            tessellations: 0,
            drawn_indices: 0,
            textures: std::collections::HashMap::new(),
            underlay_textures: Vec::new(),
            cache3d: None,
            still: None,
            stills: 0,
            scenes_3d: 0,
        })
    }

    pub fn gpu(&self) -> &Gpu {
        &self.gpu
    }

    /// Prépare (ou reprend du cache) le pavage du niveau affiché.
    fn prepare(&mut self, scene: &Scene, view: &PlanView, level: Option<ProjectId>) -> &Cached {
        let key = CacheKey {
            level,
            scale: view.scale,
            style: view.style_id.clone(),
            fingerprint: fingerprint(scene, level),
        };
        if self.cache.as_ref().is_none_or(|c| c.key != key) {
            let st: Style = style(&view.style_id)
                .or_else(|| style("standard"))
                .expect("style standard");
            let built = self.build(scene, view, level, &st, key, None);
            self.cache = Some(built);
        }
        self.cache.as_ref().expect("cache rempli")
    }

    /// Prépare le pavage du niveau fantôme : contours seuls, dans le style fantôme.
    fn prepare_ghost(
        &mut self,
        scene: &Scene,
        view: &PlanView,
        level: ProjectId,
        origin: Point,
    ) -> &Cached {
        let key = CacheKey {
            level: Some(level),
            scale: view.scale,
            style: "ghost".into(),
            fingerprint: fingerprint(scene, Some(level)),
        };
        // Même origine que le niveau affiché : les deux se dessinent avec la même caméra.
        if self
            .ghost_cache
            .as_ref()
            .is_none_or(|c| c.key != key || c.origin != origin)
        {
            let built = self.build(scene, view, Some(level), &ghost_style(), key, Some(origin));
            self.ghost_cache = Some(built);
        }
        self.ghost_cache.as_ref().expect("cache rempli")
    }

    /// Pavage d'un niveau en tuiles ; `ghost_origin` : niveau fantôme, posé sur l'origine du niveau
    /// affiché et dessiné en contours seuls, sans couches.
    fn build(
        &mut self,
        scene: &Scene,
        view: &PlanView,
        level: Option<ProjectId>,
        st: &Style,
        key: CacheKey,
        ghost_origin: Option<Point>,
    ) -> Cached {
        let ghost = ghost_origin.is_some();
        {
            let st = st.clone();
            let indices: Vec<usize> = level
                .map(|l| scene.on_level(l).map(|(i, _)| i).collect())
                .unwrap_or_default();
            let b = scene::bbox(
                indices
                    .iter()
                    .flat_map(|&i| scene.items[i].shape.points().iter()),
            );
            let origin = ghost_origin.unwrap_or([(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0]);
            let mut paving = Paving::default();
            let mut tiles: std::collections::BTreeMap<TileKey, ([f64; 4], Mesh)> =
                std::collections::BTreeMap::new();
            for &i in &indices {
                let item = &scene.items[i];
                let ib = item.bbox();
                let key = paving.key(item, ib);
                let (tb, mesh) = tiles.entry(key).or_insert((
                    [
                        f64::INFINITY,
                        f64::INFINITY,
                        f64::NEG_INFINITY,
                        f64::NEG_INFINITY,
                    ],
                    Mesh::default(),
                ));
                // Marge du trait le plus épais (mm papier × échelle).
                let m = 2.0 * f64::from(view.scale);
                *tb = [
                    tb[0].min(ib[0] - m),
                    tb[1].min(ib[1] - m),
                    tb[2].max(ib[2] + m),
                    tb[3].max(ib[3] + m),
                ];
                if ghost {
                    // Contours d'ensemble des murs plutôt que leurs morceaux (pas d'onglets aux
                    // angles), ni fonds de pièces ni repères.
                    let wall_piece = scene::base_category(&item.category) == "wall"
                        && matches!(item.shape, Shape::Polygon(_));
                    if wall_piece
                        || item.category.starts_with("room")
                        || item.category.starts_with("label")
                    {
                        continue;
                    }
                    let outline = Item {
                        stroke: true,
                        layers: Vec::new(),
                        ..item.clone()
                    };
                    mesh.append(&mesh::item_mesh(
                        &outline,
                        &st,
                        f64::from(view.scale),
                        origin,
                    ));
                } else {
                    // Apparence de l'état de phase (S16.1), d'après le suffixe de la catégorie.
                    let look = item
                        .category
                        .split_once('@')
                        .and_then(|(_, state)| scene.phase_looks.get(state));
                    mesh.append(&mesh::item_mesh_phased(
                        item,
                        &st,
                        look,
                        f64::from(view.scale),
                        origin,
                    ));
                }
            }
            self.tessellations += 1;
            Cached {
                index: SpatialIndex::new(
                    scene,
                    if ghost { Vec::new() } else { indices }.into_iter(),
                ),
                tiles: tiles
                    .into_values()
                    .map(|(bbox, mesh)| Tile {
                        bbox,
                        mesh: self.gpu.upload(&mesh),
                    })
                    .collect(),
                origin,
                key,
            }
        }
    }

    /// Élément sous un pixel de la fenêtre (survol, sélection), à 4 pixels près.
    pub fn pick(
        &mut self,
        scene: &Scene,
        view: &PlanView,
        level: Option<ProjectId>,
        px: [f64; 2],
    ) -> Option<usize> {
        self.pick_within(scene, view, level, px, interactive::PICK_PX)
    }

    /// Comme [`Self::pick`], à `reach_px` pixels près.
    pub fn pick_within(
        &mut self,
        scene: &Scene,
        view: &PlanView,
        level: Option<ProjectId>,
        px: [f64; 2],
        reach_px: f64,
    ) -> Option<usize> {
        let p = view.to_world(px);
        let tol = reach_px / view.px_per_mm();
        let c = self.prepare(scene, view, level);
        c.index.pick(scene, p, tol)
    }

    /// Image de la vue : niveau affiché, style, échelle, grille (REQ-01 à REQ-05, REQ-10).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn render(&mut self, scene: &Scene, view: &PlanView, level: Option<ProjectId>) -> Image {
        self.render_with_ghost(scene, view, level, None)
    }

    /// Image de la vue avec, par-dessus le niveau affiché, le niveau fantôme `ghost` en traits
    /// grisés (S01.8/REQ-01, REQ-03). Le fantôme n'entre pas dans la sélection (REQ-04).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn render_with_ghost(
        &mut self,
        scene: &Scene,
        view: &PlanView,
        level: Option<ProjectId>,
        ghost: Option<ProjectId>,
    ) -> Image {
        self.render_full(scene, view, level, ghost, &[])
    }

    /// Image de la vue avec, sous les objets du niveau, les calques de fond `underlays` dans
    /// l'ordre, chacun à son opacité (S12.1/REQ-06, REQ-09, REQ-11). Un calque dont l'image ne
    /// se lit pas est laissé de côté.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn render_full(
        &mut self,
        scene: &Scene,
        view: &PlanView,
        level: Option<ProjectId>,
        ghost: Option<ProjectId>,
        underlays: &[UnderlayLayer<'_>],
    ) -> Image {
        self.draw(
            scene,
            view,
            level,
            ghost,
            underlays,
            |gpu, quads, meshes, camera, [w, h]| gpu.render_layers(quads, meshes, camera, w, h),
        )
    }

    /// Comme [`Self::render_full`], en reprenant la dernière image quand rien de ce qu'elle montre
    /// n'a changé : à l'écran, le plan est redemandé à chaque pas du soleil et à chaque survol
    /// (#674).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn render_still(
        &mut self,
        scene: &Scene,
        view: &PlanView,
        level: Option<ProjectId>,
        ghost: Option<ProjectId>,
        underlays: &[UnderlayLayer<'_>],
    ) -> Image {
        let key = ImageKey {
            view: view.clone(),
            level: (level, fingerprint(scene, level)),
            ghost: ghost.map(|g| (g, fingerprint(scene, Some(g)))),
            looks: scene.phase_looks.clone(),
        };
        // Les fonds se comparent sans copie : leurs traits se comptent en dizaines de milliers.
        let same = |old: &[plancraft_model::Underlay]| {
            old.len() == underlays.len() && old.iter().zip(underlays).all(|(a, b)| a == b.underlay)
        };
        if let Some(s) = &self.still {
            if s.key == key && same(&s.underlays) {
                return s.image.clone();
            }
        }
        let image = self.render_full(scene, view, level, ghost, underlays);
        self.stills += 1;
        self.still = Some(Still {
            key,
            underlays: underlays.iter().map(|u| u.underlay.clone()).collect(),
            image: image.clone(),
        });
        image
    }

    /// Ouvre le rendu pour un canevas du navigateur (S14.2) : WebGPU, sinon WebGL2.
    #[cfg(target_arch = "wasm32")]
    pub async fn for_canvas(
        canvas: web_sys::HtmlCanvasElement,
    ) -> Result<(Self, gpu::Canvas), RenderError> {
        let (gpu, canvas) = Gpu::for_canvas(canvas).await?;
        Ok((
            Self {
                gpu,
                cache: None,
                ghost_cache: None,
                tessellations: 0,
                drawn_indices: 0,
                textures: std::collections::HashMap::new(),
                underlay_textures: Vec::new(),
                cache3d: None,
                scenes_3d: 0,
            },
            canvas,
        ))
    }

    /// Dessine la vue dans le canevas (S14.2/REQ-05) ; la taille de la vue suit celle du canevas.
    #[cfg(target_arch = "wasm32")]
    pub fn present(
        &mut self,
        canvas: &mut gpu::Canvas,
        scene: &Scene,
        view: &PlanView,
        level: Option<ProjectId>,
        ghost: Option<ProjectId>,
        underlays: &[UnderlayLayer<'_>],
    ) -> Result<(), RenderError> {
        self.gpu.resize(canvas, view.viewport);
        let target: &gpu::Canvas = canvas;
        self.draw(
            scene,
            view,
            level,
            ghost,
            underlays,
            |gpu, quads, meshes, camera, _| gpu.present(target, quads, meshes, camera),
        )
    }

    /// Prépare l'image de la vue puis la confie à `finish` (relecture en natif, canevas dans le
    /// navigateur).
    fn draw<R>(
        &mut self,
        scene: &Scene,
        view: &PlanView,
        level: Option<ProjectId>,
        ghost: Option<ProjectId>,
        underlays: &[UnderlayLayer<'_>],
        finish: impl FnOnce(&Gpu, &[GpuQuad<'_>], &[&GpuMesh], Camera, [u32; 2]) -> R,
    ) -> R {
        let k = view.px_per_mm();
        let origin = self.prepare(scene, view, level).origin;
        let ghost = ghost.filter(|g| Some(*g) != level);
        if let Some(g) = ghost {
            self.prepare_ghost(scene, view, g, origin);
        }
        let grid_mesh = view.grid.then(|| {
            let g = mesh::grid(view.visible(), grid_step(k, GRID_MIN_PX), 1.0 / k, origin);
            self.gpu.upload(&g)
        });
        // Fonds vectoriels (DXF, S12.4) : traits d'un pixel, sous les objets du niveau.
        let vector_mesh = {
            let m = underlay::vector_mesh(underlays, view.visible(), origin, 1.0 / k);
            (!m.is_empty()).then(|| self.gpu.upload(&m))
        };
        let camera = Camera {
            offset: [view.center[0] - origin[0], view.center[1] - origin[1]],
            px_per_mm: k,
        };
        let visible = view.visible();
        let cached = self.cache.as_ref().expect("cache rempli");
        let mut meshes: Vec<&GpuMesh> = Vec::new();
        if let Some(g) = &grid_mesh {
            meshes.push(g);
        }
        if let Some(v) = &vector_mesh {
            meshes.push(v);
        }
        meshes.extend(
            cached
                .tiles
                .iter()
                .filter(|t| {
                    t.bbox[0] <= visible[2]
                        && t.bbox[2] >= visible[0]
                        && t.bbox[1] <= visible[3]
                        && t.bbox[3] >= visible[1]
                })
                .map(|t| &t.mesh),
        );
        // Fantôme par-dessus le niveau affiché (traits seuls : il reste visible dans les pièces).
        if let (Some(_), Some(g)) = (ghost, self.ghost_cache.as_ref()) {
            meshes.extend(
                g.tiles
                    .iter()
                    .filter(|t| {
                        t.bbox[0] <= visible[2]
                            && t.bbox[2] >= visible[0]
                            && t.bbox[1] <= visible[3]
                            && t.bbox[3] >= visible[1]
                    })
                    .map(|t| &t.mesh),
            );
        }
        self.drawn_indices = meshes.iter().map(|m| u64::from(m.indices())).sum();
        // Calques de fond : textures à la finesse du zoom, reprises du cache si possible.
        let max_side = self.gpu.max_texture_side().min(MAX_UNDERLAY_TEXTURE);
        let mut keys = Vec::new();
        for layer in underlays {
            let u = layer.underlay;
            if u.vector.is_some() {
                continue;
            }
            let e = underlay::raster_exponent(u, k);
            let key = (u.asset_id.clone(), u.page.unwrap_or(0), e);
            if !self.textures.contains_key(&key) {
                match underlay::raster(layer, e, max_side) {
                    Ok(r) => {
                        let t = self.gpu.upload_texture(r.width, r.height, &r.rgba);
                        self.textures.insert(key.clone(), t);
                    }
                    Err(_) => continue,
                }
            }
            keys.push((key, *layer));
        }
        let quads: Vec<GpuQuad<'_>> = keys
            .iter()
            .map(|(key, layer)| {
                let corners = layer
                    .underlay
                    .corners()
                    .map(|c| [c[0] - origin[0], c[1] - origin[1]]);
                self.gpu
                    .quad(&self.textures[key], corners, layer.underlay.opacity)
            })
            .collect();
        let img = finish(&self.gpu, &quads, &meshes, camera, view.viewport);
        self.underlay_textures = keys
            .iter()
            .map(|(key, _)| self.textures[key].size)
            .collect();
        drop(quads);
        let used: std::collections::HashSet<_> = keys.into_iter().map(|(key, _)| key).collect();
        self.textures.retain(|key, _| used.contains(key));
        img
    }
}
