//! Vue 3D (S06.2) : scène tirée du modèle, mise en cache, image et sélection par lancer de rayon.
//!
//! La scène est refaite quand le modèle ou les niveaux visibles changent (REQ-02) ; tourner ou
//! déplacer la caméra ne refait que l'image. Lumière : ambiante, plus une lumière directionnelle
//! venue du sud-sud-ouest à 45° qui porte des ombres (REQ-07).

use std::hash::{Hash, Hasher};

use plancraft_commands::view3d::View3d;
use plancraft_geom::view3d::{self as v3, Camera3, P3};
use plancraft_model::{Project, ProjectId};

use crate::gpu3d::{Frame3d, GpuMesh3, GpuTextures3, Vertex3, SHADOW_SIZE};
use crate::model3d::{color, scene_3d, Scene3d};
use crate::{textures, PlanRenderer};

/// Direction de la lumière directionnelle : azimut (degrés depuis l'est, sens trigonométrique)
/// et hauteur.
pub const SUN_AZIMUTH_DEG: f64 = 200.0;
pub const SUN_ELEVATION_DEG: f64 = 45.0;
/// Part de la lumière ambiante et de la lumière directionnelle.
pub const AMBIENT: f32 = 0.45;
pub const DIFFUSE: f32 = 0.6;

/// Scène 3D en cache et son maillage GPU.
pub(crate) struct Cached3d {
    key: u64,
    /// Empreinte des ressources du projet utilisées en textures.
    assets_key: u64,
    mesh: GpuMesh3,
    textures: Option<GpuTextures3>,
    pub(crate) scene: Scene3d,
}

/// Empreinte de ce qui change la scène : niveaux (objets), types de murs et de planchers,
/// finitions et matériaux du projet (S06.9), niveaux affichés.
fn key(p: &Project, view: &View3d) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    serde_json::to_vec(&(
        &p.levels,
        &p.wall_types,
        &p.floor_types,
        &p.finishes,
        &p.materials,
    ))
    .unwrap_or_default()
    .hash(&mut h);
    view.visible_levels.hash(&mut h);
    h.finish()
}

/// Direction vers la lumière (unitaire).
pub fn sun() -> P3 {
    let (az, el) = (SUN_AZIMUTH_DEG.to_radians(), SUN_ELEVATION_DEG.to_radians());
    [el.cos() * az.cos(), el.cos() * az.sin(), el.sin()]
}

/// Couches de textures de la scène (S06.9) : clé de chaque texture utilisée et lisible, dans
/// l'ordre des couches, et leurs niveaux de mipmap. Au plus [`textures::MAX_LAYERS`].
pub fn texture_layers(
    scene: &Scene3d,
    assets: &plancraft_commands::template::Assets,
) -> (Vec<String>, Vec<Vec<Vec<u8>>>) {
    let mut keys = Vec::new();
    let mut layers = Vec::new();
    for t in scene.parts.iter().filter_map(|p| p.texture.as_ref()) {
        let k = textures::key(t);
        if keys.contains(&k) || keys.len() >= textures::MAX_LAYERS {
            continue;
        }
        if let Some(rgba) = textures::bytes(t, assets).and_then(textures::layer_rgba) {
            keys.push(k);
            layers.push(textures::mips(rgba, textures::LAYER));
        }
    }
    (keys, layers)
}

/// Sommets GPU de la scène, relatifs à son centre ; `layers` : clés des couches de textures
/// envoyées (une texture absente garde la couleur du matériau, REQ-11).
pub fn vertices(scene: &Scene3d, layers: &[String]) -> Vec<Vertex3> {
    let o = scene.center;
    let mut out = Vec::new();
    for part in &scene.parts {
        let c = color(part);
        let one = if part.one_sided { 1.0 } else { 0.0 };
        let layer = part
            .texture
            .as_ref()
            .filter(|_| part.uvs.len() == part.positions.len())
            .and_then(|t| layers.iter().position(|k| *k == textures::key(t)))
            .map_or(-1.0, |i| i as f32);
        for k in 0..part.triangles.len() {
            let [a, b, cc] = part.triangle(k);
            let n = v3::normalize(v3::cross(v3::sub(b, a), v3::sub(cc, a)));
            let n = n.map(|x| x as f32);
            let tri = part.triangles[k];
            for (j, q) in [a, b, cc].into_iter().enumerate() {
                let uv = if layer >= 0.0 {
                    part.uvs[tri[j] as usize]
                } else {
                    [0.0; 2]
                };
                out.push(Vertex3 {
                    p: [
                        (q[0] - o[0]) as f32,
                        (q[1] - o[1]) as f32,
                        (q[2] - o[2]) as f32,
                    ],
                    n,
                    color: c,
                    one_sided: one,
                    uv,
                    layer,
                });
            }
        }
    }
    out
}

/// Uniformes d'une image : caméra, lumière et carte d'ombre cadrée sur le bâtiment.
pub fn frame(scene: &Scene3d, cam: &Camera3, viewport: [u32; 2], shadows: bool) -> Frame3d {
    let (c, r) = (scene.center, scene.radius);
    let d = v3::length(v3::sub(cam.position, c));
    let near = (0.1 * (d - 1.5 * r)).max(30.0);
    let far = d + 2.0 * r + 4.0 * r.max(20_000.0);
    let aspect = f64::from(viewport[0].max(1)) / f64::from(viewport[1].max(1));
    let l = sun();
    let eye = v3::add(c, v3::scale(l, 2.0 * r));
    let box_r = 1.2 * r;
    let light = v3::mul(
        &v3::orthographic(-box_r, box_r, -box_r, box_r, 0.5 * r, 3.5 * r),
        &v3::look_at(eye, c),
    );
    let rel = v3::sub(cam.position, c);
    Frame3d {
        view_proj: v3::to_gpu(&cam.view_proj(aspect, near, far), c),
        light_view_proj: v3::to_gpu(&light, c),
        camera_pos: [rel[0] as f32, rel[1] as f32, rel[2] as f32, 1.0],
        light_dir: [l[0] as f32, l[1] as f32, l[2] as f32, AMBIENT],
        params: [
            if shadows { 1.0 } else { 0.0 },
            1.0 / SHADOW_SIZE as f32,
            DIFFUSE,
            0.0005,
        ],
    }
}

impl PlanRenderer {
    /// Scène 3D de la vue (refaite seulement si le modèle ou les niveaux affichés ont changé),
    /// sans les textures des ressources du projet.
    pub fn scene_3d(&mut self, p: &Project, view: &View3d) -> &Scene3d {
        // Même modèle : la scène en cache est gardée, avec les textures qu'elle a déjà.
        if self.cache3d.as_ref().is_some_and(|c| c.key == key(p, view)) {
            return &self.cache3d.as_ref().expect("scène 3D").scene;
        }
        self.scene_3d_with(p, view, &Default::default())
    }

    /// Scène 3D de la vue avec les ressources du document (textures du projet, S06.9/REQ-09).
    pub fn scene_3d_with(
        &mut self,
        p: &Project,
        view: &View3d,
        assets: &plancraft_commands::template::Assets,
    ) -> &Scene3d {
        let k = key(p, view);
        let used: Vec<&String> = p
            .materials
            .iter()
            .filter_map(|m| m.texture_asset.as_ref())
            .filter(|a| assets.contains_key(*a))
            .collect();
        let ak = {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            used.hash(&mut h);
            h.finish()
        };
        if self
            .cache3d
            .as_ref()
            .is_none_or(|c| c.key != k || c.assets_key != ak)
        {
            let scene = scene_3d(p, view);
            let (keys, layers) = texture_layers(&scene, assets);
            let textures = self.gpu().upload_textures_3d(textures::LAYER, &layers);
            let keys = if textures.is_some() { keys } else { Vec::new() };
            let mesh = self.gpu().upload_3d(&vertices(&scene, &keys));
            self.scenes_3d += 1;
            self.cache3d = Some(Cached3d {
                key: k,
                assets_key: ak,
                mesh,
                textures,
                scene,
            });
        }
        &self.cache3d.as_ref().expect("scène 3D").scene
    }

    /// Image de la vue 3D avec sa caméra (posée ou automatique), ombres comprises.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn render_3d(&mut self, p: &Project, view: &View3d, viewport: [u32; 2]) -> crate::Image {
        let cam = view.camera(p);
        self.render_3d_with(p, view, &cam, viewport, true)
    }

    /// Image de la vue 3D vue par `cam` ; `shadows` : ombres portées.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn render_3d_with(
        &mut self,
        p: &Project,
        view: &View3d,
        cam: &Camera3,
        viewport: [u32; 2],
        shadows: bool,
    ) -> crate::Image {
        let f = frame(self.scene_3d(p, view), cam, viewport, shadows);
        let cached = self.cache3d.as_ref().expect("scène 3D");
        self.drawn_indices = u64::from(cached.mesh.vertices());
        self.gpu()
            .render_3d(
                &[&cached.mesh],
                cached.textures.as_ref(),
                &f,
                viewport[0].max(1),
                viewport[1].max(1),
            )
    }

    /// Morceau `[x, y, largeur, hauteur]` (pixels, origine en haut à gauche) de l'image de taille
    /// `full` de la vue 3D vue par `cam` : les grandes images se rendent par tuiles (S12.10),
    /// chaque tuile recadrant la projection de l'image entière.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn render_3d_tile(
        &mut self,
        p: &Project,
        view: &View3d,
        cam: &Camera3,
        full: [u32; 2],
        tile: [u32; 4],
        shadows: bool,
    ) -> crate::Image {
        let mut f = frame(self.scene_3d(p, view), cam, full, shadows);
        let (w, h) = (full[0].max(1) as f32, full[1].max(1) as f32);
        let x0 = 2.0 * tile[0] as f32 / w - 1.0;
        let x1 = 2.0 * (tile[0] + tile[2]) as f32 / w - 1.0;
        let y1 = 1.0 - 2.0 * tile[1] as f32 / h;
        let y0 = 1.0 - 2.0 * (tile[1] + tile[3]) as f32 / h;
        let (sx, tx) = (2.0 / (x1 - x0), -(x1 + x0) / (x1 - x0));
        let (sy, ty) = (2.0 / (y1 - y0), -(y1 + y0) / (y1 - y0));
        // Matrice par colonnes : x' = sx·x + tx·w, y' = sy·y + ty·w.
        for col in f.view_proj.iter_mut() {
            let wv = col[3];
            col[0] = sx * col[0] + tx * wv;
            col[1] = sy * col[1] + ty * wv;
        }
        let cached = self.cache3d.as_ref().expect("scène 3D");
        self.drawn_indices = u64::from(cached.mesh.vertices());
        self.gpu()
            .render_3d(
                &[&cached.mesh],
                cached.textures.as_ref(),
                &f,
                tile[2].max(1),
                tile[3].max(1),
            )
    }

    /// Objet sous le pixel `px` de la vue 3D (REQ-10) : identifiant, catégorie du morceau et
    /// point touché.
    pub fn pick_3d(
        &mut self,
        p: &Project,
        view: &View3d,
        cam: &Camera3,
        viewport: [u32; 2],
        px: [f64; 2],
    ) -> Option<(ProjectId, &'static str, P3)> {
        pick(self.scene_3d(p, view), cam, viewport, px)
    }
}

/// Objet de `scene` sous le pixel `px` vu par `cam`.
pub fn pick(
    scene: &Scene3d,
    cam: &Camera3,
    viewport: [u32; 2],
    px: [f64; 2],
) -> Option<(ProjectId, &'static str, P3)> {
    let (o, d) = cam.ray(viewport, px);
    let (i, t) = scene.pick(o, d)?;
    let part = &scene.parts[i];
    Some((part.object_id, part.category, v3::add(o, v3::scale(d, t))))
}
