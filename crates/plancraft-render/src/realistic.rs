//! Rendu réaliste (S06.11) : `render.realistic` calcule une image par lancer de rayons, sur le
//! processeur seul ([`plancraft_light`]). Ce module traduit la scène 3D du projet
//! ([`crate::model3d::scene_3d`]) pour le moteur : unités, matières, lampes, soleil, jardin, et
//! coupe horizontale à murs pleins pour les plans meublés.

use std::collections::{BTreeMap, HashMap};
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use plancraft_commands::file::Warning;
use plancraft_commands::view3d::{view3d, View3d, DEFAULT_VIEW_3D};
use plancraft_commands::{CommandError, CommandInfo, Example, Query, Workspace};
use plancraft_geom::slabs::{difference, ring_region, union};
use plancraft_geom::sun::SunPosition;
use plancraft_geom::view3d::{self as v3g, P3};
use plancraft_geom::Point;
use plancraft_io::mesh::Model3;
use plancraft_light::{
    linear, v3, Camera, Lamp, Material, Mesh, Pattern, Scene, Settings, Sky, Texture, V3,
};
use plancraft_model::{Project, ProjectId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::export3d::{look, planar_uvs, Assets};
use crate::hd::{
    png_with_metadata, too_large, watermark, watermark_label, write_failed, MAX_IMAGE,
};
use crate::model3d::{color, scene_3d, tessellate, Look, Part};
use crate::Image;

/// Rebonds de la lumière (au moins 4, REQ-03).
const BOUNCES: u32 = 7;
/// Soleil par défaut, en degrés : milieu d'après-midi d'été.
const SUN: SunInput = SunInput {
    azimuth_deg: 222.0,
    altitude_deg: 41.0,
};
/// Demi-côté de la pelouse, en mètres (REQ-16).
const LAWN: f64 = 600.0;
/// Angle entre deux faces d'un meuble en deçà duquel l'arête est lissée.
const SMOOTH_COS: f64 = 0.76;
/// Pente du regard en deçà de laquelle les verticales sont redressées (22°).
const UPRIGHT: f64 = 0.4;
/// Décalage de la coupe : évite de passer exactement par une arête, en mm.
const CUT_SHIFT: f64 = 0.37;

/// Qualité du calcul (REQ-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Quality {
    /// Essai rapide.
    Draft,
    #[default]
    Standard,
    /// Impression en grand format.
    High,
}

impl Quality {
    /// Rayons par pixel.
    pub fn samples(self) -> u32 {
        match self {
            Quality::Draft => 24,
            Quality::Standard => 96,
            Quality::High => 256,
        }
    }
}

/// Position du soleil (REQ-02).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SunInput {
    /// Azimut depuis le nord géographique, sens horaire (180 : sud), en degrés.
    #[schemars(range(min = 0.0, max = 360.0))]
    pub azimuth_deg: f64,
    /// Hauteur au-dessus de l'horizon, en degrés ; négative : nuit.
    #[schemars(range(min = -90.0, max = 90.0))]
    pub altitude_deg: f64,
}

/// Vue de dessus à l'échelle (REQ-08).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TopInput {
    /// Point du plan au centre de l'image `[x, y]`, en mm.
    pub center: [f64; 2],
    /// Largeur couverte par l'image, en mm.
    #[schemars(range(min = 100.0))]
    pub width_mm: f64,
}

/// Caméra : perspective, ou vue de dessus.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum RealisticCamera {
    Top {
        top: TopInput,
    },
    Eye {
        /// Position de l'œil `[x, y, z]`, en mm.
        eye: [f64; 3],
        /// Point visé `[x, y, z]`, en mm.
        target: [f64; 3],
        /// Angle de vue vertical, en degrés ; celui de la vue 3D par défaut.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[schemars(range(min = 5.0, max = 120.0))]
        fov_deg: Option<f64>,
    },
}

/// Fond de l'image (REQ-09).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Background {
    #[default]
    Sky,
    Transparent,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RealisticInput {
    /// Document visé.
    pub doc: String,
    /// Vue 3D d'où viennent la caméra (si `camera` est absent) et les niveaux montrés (si
    /// `level_ids` est absent) ; sans `camera`, une toiture masquée dans cette vue le reste.
    /// `3d` par défaut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera: Option<RealisticCamera>,
    /// Niveaux montrés.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_ids: Option<Vec<ProjectId>>,
    /// Coupe horizontale : hauteur au-dessus du plancher du plus haut niveau montré, en mm. Ce
    /// qui dépasse est retiré, les murs coupés sont pleins.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1.0))]
    pub cut_height_mm: Option<f64>,
    /// Soleil ; celui du projet (`sun.set`) par défaut, sinon un après-midi d'été.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sun: Option<SunInput>,
    /// Allume les luminaires posés.
    #[serde(default)]
    pub lamps: bool,
    /// Entoure la maison d'une pelouse et d'un horizon ; vrai par défaut, sans effet sur un fond
    /// transparent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surroundings: Option<bool>,
    #[serde(default)]
    pub background: Background,
    /// Correction de l'exposition automatique, en valeurs photographiques.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = -6.0, max = 6.0))]
    pub exposure_ev: Option<f64>,
    #[serde(default)]
    pub quality: Quality,
    /// Largeur de l'image, en pixels.
    #[serde(default = "default_width")]
    #[schemars(range(min = 1))]
    pub width_px: u32,
    /// Hauteur de l'image, en pixels.
    #[serde(default = "default_height")]
    #[schemars(range(min = 1))]
    pub height_px: u32,
    /// Fichier `.png` écrit.
    pub path: String,
    /// Mention « image non contractuelle » dans le coin bas droit.
    #[serde(default)]
    pub watermark: bool,
}

fn default_width() -> u32 {
    1600
}

fn default_height() -> u32 {
    1067
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct RealisticOutput {
    pub path: String,
    pub width_px: u32,
    pub height_px: u32,
    /// Rayons calculés par pixel.
    pub samples: u32,
    /// Toujours faux : l'image vient du moteur seul, sans modèle génératif.
    pub ai_generated: bool,
    /// Objets rendus en volumes simples faute de modèle réaliste lisible (S14.23/REQ-05).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<Warning>,
}

// --- Matières --------------------------------------------------------------------------------

/// Motif d'une matière de la bibliothèque ou du projet, selon son identifiant puis sa famille.
fn pattern(id: &str, family: &str) -> Pattern {
    match id {
        "wood_cladding" => Pattern::Planks {
            width: 0.12,
            length: 2.4,
        },
        "wood_flooring" | "oak_parquet" | "walnut_parquet" => Pattern::Planks {
            width: 0.14,
            length: 1.4,
        },
        "carpet_grey" | "carpet_beige" => Pattern::Fabric,
        "roof_flat_tile" => Pattern::Shingles {
            width: 0.165,
            height: 0.11,
        },
        "roof_slate" => Pattern::Shingles {
            width: 0.22,
            height: 0.11,
        },
        "slate_floor" => Pattern::Tiles { size: 0.4 },
        "resilient_flooring" => Pattern::None,
        "wall_tile_white" => Pattern::Tiles { size: 0.2 },
        "terracotta_tile" => Pattern::Tiles { size: 0.3 },
        "floor_tile_grey" => Pattern::Tiles { size: 0.6 },
        "render" | "lime_render" => Pattern::Roughcast,
        "brick" | "facing_brick" => Pattern::Brick,
        "polished_concrete" => Pattern::Concrete,
        _ => match family {
            "tile" => Pattern::Tiles { size: 0.45 },
            "render" => Pattern::Roughcast,
            "brick" => Pattern::Brick,
            "wood" => Pattern::Wood,
            "flooring" | "parquet" => Pattern::Planks {
                width: 0.14,
                length: 1.4,
            },
            "stone" => Pattern::Stone,
            "roofing" => Pattern::RoofTiles,
            "masonry" | "concrete" => Pattern::Concrete,
            "plaster" | "paint" => Pattern::Plaster,
            _ => Pattern::None,
        },
    }
}

/// Motif, rugosité et caractère métallique d'un morceau sans matériau (couleur de catégorie).
fn by_category(category: &str) -> (Pattern, f32, f32) {
    match category {
        "wall" | "lining" | "ceiling" | "drop_ceiling" | "boxing" => (Pattern::Plaster, 0.85, 0.0),
        "slab" => (Pattern::Concrete, 0.8, 0.0),
        "stair" | "framing" => (Pattern::Wood, 0.45, 0.0),
        "door" => (Pattern::Wood, 0.4, 0.0),
        "handle" | "gutter" => (Pattern::None, 0.35, 0.85),
        "ridge" => (Pattern::Roughcast, 0.85, 0.0),
        "sill" => (Pattern::Concrete, 0.8, 0.0),
        "frame" | "entrance" | "fascia" => (Pattern::None, 0.35, 0.0),
        "guardrail" | "railing" => (Pattern::None, 0.35, 0.8),
        "hvac" => (Pattern::None, 0.4, 0.0),
        "roof" => (Pattern::RoofTiles, 0.85, 0.0),
        "furniture" => (Pattern::None, 0.45, 0.0),
        _ => (Pattern::None, 0.8, 0.0),
    }
}

/// Couleur d'un morceau sans matériau ni finition, là où celle de la vue 3D ne convient pas.
fn tint(part: &Part) -> Option<V3> {
    if part.material.is_some() || part.rgba.is_some() {
        return None;
    }
    Some(match part.category {
        "frame" | "fascia" => v3(0.80, 0.80, 0.78),
        "entrance" => v3(0.055, 0.085, 0.075),
        "handle" => v3(0.62, 0.61, 0.58),
        "gutter" => v3(0.50, 0.52, 0.54),
        "sill" => v3(0.58, 0.56, 0.52),
        "ridge" => rgb([0.60, 0.31, 0.22, 1.0]),
        _ => return None,
    })
}

fn rgb(c: [f32; 4]) -> V3 {
    let k = |x: f32| linear((x.clamp(0.0, 1.0) * 255.0).round() as u8);
    v3(k(c[0]), k(c[1]), k(c[2]))
}

/// Matières et textures de la scène, une fois chacune.
#[derive(Default)]
struct Palette {
    keys: BTreeMap<String, usize>,
    materials: Vec<Material>,
    texture_keys: BTreeMap<String, Option<usize>>,
    textures: Vec<Texture>,
}

impl Palette {
    fn add(&mut self, key: String, m: impl FnOnce(&mut Self) -> Material) -> usize {
        if let Some(i) = self.keys.get(&key) {
            return *i;
        }
        let m = m(self);
        self.materials.push(m);
        self.keys.insert(key, self.materials.len() - 1);
        self.materials.len() - 1
    }

    /// Matière d'un morceau, et côté du motif de sa texture plaquée, en mm.
    fn of(&mut self, p: &Project, assets: &Assets, part: &Part) -> (usize, Option<f64>) {
        let l = look(p, assets, part);
        let scale = l.scale_mm;
        let id = match &part.look {
            Some(Look::Finish(id)) => Some(id.as_str()),
            Some(Look::Imported { .. }) => None,
            None => part.material.as_deref(),
        };
        let family = id.and_then(|id| {
            p.materials
                .iter()
                .find(|m| m.id == id)
                .map(|m| m.family.clone())
                .or_else(|| plancraft_commands::walltype::material(id).map(|m| m.family.clone()))
        });
        let (mut motif, mut roughness, mut metallic) = by_category(part.category);
        if let (Some(id), Some(f)) = (id, &family) {
            motif = match (part.category, f.as_str()) {
                // Une couverture sans matériau de couverture garde ses tuiles, à sa couleur.
                (_, "glass") => Pattern::None,
                ("roof", "roofing" | "metal" | "stone" | "wood") => pattern(id, f),
                ("roof", _) => motif,
                // Calepinage : chaque lame ou carreau est déjà un morceau, sans joint à dessiner.
                ("floor_layout", "tile" | "stone") => Pattern::Concrete,
                ("floor_layout", "wood" | "flooring" | "parquet") => Pattern::Wood,
                _ => pattern(id, f),
            };
        }
        let i = self.add(format!("{}:{motif:?}", l.key), |pal| {
            if let (Some(_), Some(f)) = (id, &family) {
                roughness = l.material.roughness;
                metallic = f32::from(u8::from(f == "metal")) * 0.9;
            }
            if matches!(part.look, Some(Look::Imported { .. })) {
                (motif, roughness, metallic) =
                    (Pattern::None, l.material.roughness, l.material.metallic);
            }
            let texture = l
                .texture
                .as_ref()
                .and_then(|(k, t)| pal.texture(k, &t.bytes));
            Material {
                base: tint(part).unwrap_or_else(|| rgb(l.material.base_color)),
                roughness,
                metallic,
                glass: part.category == "glass"
                    || family.as_deref() == Some("glass")
                    || l.material.base_color[3] < 0.35,
                pattern: if texture.is_some() {
                    Pattern::None
                } else {
                    motif
                },
                texture,
                ..Material::default()
            }
        });
        (i, scale)
    }

    /// Matière `m` du modèle réaliste d'un article. Une matière nommée `glass` est un vitrage.
    fn model(&mut self, item: &str, model: &Model3, m: usize) -> usize {
        let Some(x) = model.materials.get(m) else {
            return self.add("model".into(), |_| Material::default());
        };
        self.add(format!("model:{item}:{m}"), |pal| Material {
            base: v3(x.base_color[0], x.base_color[1], x.base_color[2]),
            roughness: x.roughness,
            metallic: x.metallic,
            glass: x.name == "glass",
            texture: x.texture.and_then(|t| {
                let bytes = &model.textures.get(t)?.bytes;
                let mut h = std::hash::DefaultHasher::new();
                bytes.hash(&mut h);
                pal.texture(&format!("model:{:x}", h.finish()), bytes)
            }),
            ..Material::default()
        })
    }

    /// Proportions (largeur / hauteur) de l'image d'une matière ; aucune sans image.
    fn textures_of(&self, material: usize) -> Option<f32> {
        let t = &self.textures[self.materials[material].texture?];
        Some(t.width as f32 / t.height.max(1) as f32)
    }

    fn texture(&mut self, key: &str, bytes: &[u8]) -> Option<usize> {
        if let Some(t) = self.texture_keys.get(key) {
            return *t;
        }
        let t = plancraft_io::underlay::decode_image(bytes).ok().map(|r| {
            self.textures.push(Texture {
                width: r.width,
                height: r.height,
                rgba: r.rgba,
            });
            self.textures.len() - 1
        });
        self.texture_keys.insert(key.to_owned(), t);
        t
    }
}

/// Place le motif d'un morceau comme dans la vue 3D (S06.9) : décalage, rotation et taille
/// réglés par la personne. `aspect` : proportions de l'image plaquée ; aucune pour une matière à
/// motif calculé, dont les coordonnées sont alors en mètres.
fn place_motif(part: &mut Part, scale_mm: Option<f64>, aspect: Option<f32>) {
    let placed = part.uvs.len() == part.positions.len();
    match (&part.texture, aspect) {
        // Les coordonnées comptent les motifs, `v` vers le haut ; l'image se lit vers le bas.
        (Some(_), Some(k)) if placed => {
            for q in &mut part.uvs {
                q[1] *= -k;
            }
        }
        (Some(t), None) if placed => {
            let side = (t.side_mm / 1000.0) as f32;
            for q in &mut part.uvs {
                *q = q.map(|x| x * side);
            }
        }
        (None, Some(_)) if placed => {}
        (_, Some(_)) => part.uvs = scale_mm.map_or_else(Vec::new, |mm| planar_uvs(part, mm)),
        _ => part.uvs.clear(),
    }
}

// --- Coupe horizontale -----------------------------------------------------------------------

/// Retire d'un morceau ce qui dépasse `z` (mm) ; rend les segments de la section, où le plan
/// tranche ses faces (REQ-07).
pub fn cut(part: &mut Part, z: f64) -> Vec<[Point; 2]> {
    let mut section = Vec::new();
    let old = std::mem::take(&mut part.triangles);
    let mut added: HashMap<(u32, u32), u32> = HashMap::new();
    for t in old {
        let above = t.map(|i| part.positions[i as usize][2] > z);
        match above.iter().filter(|a| **a).count() {
            0 => part.triangles.push(t),
            3 => {}
            _ => {
                let mut ring = Vec::with_capacity(4);
                let mut on = Vec::with_capacity(2);
                for k in 0..3 {
                    let (a, b) = (t[k], t[(k + 1) % 3]);
                    if !above[k] {
                        ring.push(a);
                    }
                    if above[k] != above[(k + 1) % 3] {
                        let i = *added.entry((a.min(b), a.max(b))).or_insert_with(|| {
                            let (p, q) = (part.positions[a as usize], part.positions[b as usize]);
                            let u = (z - p[2]) / (q[2] - p[2]);
                            part.positions.push([
                                p[0] + u * (q[0] - p[0]),
                                p[1] + u * (q[1] - p[1]),
                                z,
                            ]);
                            if !part.uvs.is_empty() {
                                let (p, q) = (part.uvs[a as usize], part.uvs[b as usize]);
                                let u = u as f32;
                                part.uvs
                                    .push([p[0] + u * (q[0] - p[0]), p[1] + u * (q[1] - p[1])]);
                            }
                            (part.positions.len() - 1) as u32
                        });
                        ring.push(i);
                        on.push(i);
                    }
                }
                for k in 1..ring.len() - 1 {
                    part.triangles.push([ring[0], ring[k], ring[k + 1]]);
                }
                if let [a, b] = on[..] {
                    let xy = |i: u32| {
                        let q = part.positions[i as usize];
                        [q[0], q[1]]
                    };
                    section.push([xy(a), xy(b)]);
                }
            }
        }
    }
    section
}

/// Contours fermés d'une section : segments mis bout à bout. Un contour ouvert est écarté.
pub fn rings(segments: &[[Point; 2]]) -> Vec<Vec<Point>> {
    let key = |p: Point| ((p[0] * 20.0).round() as i64, (p[1] * 20.0).round() as i64);
    let mut at: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (i, s) in segments.iter().enumerate() {
        if key(s[0]) != key(s[1]) {
            at.entry(key(s[0])).or_default().push(i);
            at.entry(key(s[1])).or_default().push(i);
        }
    }
    let mut used = vec![false; segments.len()];
    let mut out = Vec::new();
    for i in 0..segments.len() {
        if used[i] || key(segments[i][0]) == key(segments[i][1]) {
            continue;
        }
        used[i] = true;
        let mut ring = vec![segments[i][0], segments[i][1]];
        let start = key(segments[i][0]);
        loop {
            let end = key(ring[ring.len() - 1]);
            if end == start {
                ring.pop();
                if ring.len() >= 3 {
                    out.push(ring);
                }
                break;
            }
            let Some(&j) = at[&end].iter().find(|j| !used[**j]) else {
                break;
            };
            used[j] = true;
            let [a, b] = segments[j];
            ring.push(if key(a) == end { b } else { a });
        }
    }
    out
}

// --- Scène -----------------------------------------------------------------------------------

fn metres(q: P3) -> V3 {
    v3(
        (q[0] / 1000.0) as f32,
        (q[1] / 1000.0) as f32,
        (q[2] / 1000.0) as f32,
    )
}

/// Sommets, triangles, normales et coordonnées de texture.
type Smoothed = (Vec<V3>, Vec<[u32; 3]>, Vec<V3>, Vec<[f32; 2]>);

/// Normales lissées des formes rondes (pieds, abat-jour, vasques) : moyenne des faces voisines
/// qui se suivent sous un faible angle. Rend un maillage à sommets propres à chaque face.
fn smoothed(part: &Part) -> Smoothed {
    let key = |q: P3| q.map(|x| (x * 10.0).round() as i64);
    let mut faces: HashMap<[i64; 3], Vec<P3>> = HashMap::new();
    let normal = |k: usize| {
        let [a, b, c] = part.triangle(k);
        v3g::cross(v3g::sub(b, a), v3g::sub(c, a))
    };
    for k in 0..part.triangles.len() {
        let n = normal(k);
        for q in part.triangle(k) {
            faces.entry(key(q)).or_default().push(n);
        }
    }
    let (mut positions, mut normals, mut uvs) = (Vec::new(), Vec::new(), Vec::new());
    for (k, t) in part.triangles.iter().enumerate() {
        let n = normal(k);
        let l = v3g::length(n).max(1e-12);
        for (q, i) in part.triangle(k).into_iter().zip(t) {
            let mut sum = [0.0; 3];
            for m in &faces[&key(q)] {
                if v3g::dot(*m, n) > SMOOTH_COS * v3g::length(*m) * l {
                    sum = v3g::add(sum, *m);
                }
            }
            let sum = v3g::normalize(sum);
            positions.push(metres(q));
            normals.push(v3(sum[0] as f32, sum[1] as f32, sum[2] as f32));
            if !part.uvs.is_empty() {
                uvs.push(part.uvs[*i as usize]);
            }
        }
    }
    let triangles = (0..part.triangles.len() as u32)
        .map(|k| [3 * k, 3 * k + 1, 3 * k + 2])
        .collect();
    (positions, triangles, normals, uvs)
}

/// Luminaires posés : objet et altitude de son niveau.
fn lights(p: &Project, view: &View3d) -> Vec<ProjectId> {
    p.levels
        .iter()
        .filter(|l| view.shows(l.id))
        .flat_map(|l| &l.objects)
        .filter(|o| {
            plancraft_commands::object::item_of(o).is_some_and(|i| i.category == "lighting")
        })
        .map(|o| o.id)
        .collect()
}

/// Réglages de la scène, hors caméra.
#[derive(Debug, Clone)]
pub struct Options {
    pub levels: Option<Vec<ProjectId>>,
    pub cut_height_mm: Option<f64>,
    pub sun: Option<SunInput>,
    pub lamps: bool,
    pub surroundings: bool,
    pub ground: bool,
    /// Toitures, lucarnes et fenêtres de toit montrées.
    pub roof: bool,
    /// Position de l'œil, en mm ; absente : vue de dessus.
    pub eye: Option<P3>,
}

/// Lit le modèle réaliste d'un article de la bibliothèque.
pub type Load = fn(&str) -> Option<Arc<Model3>>;

/// Morceaux d'un objet posé, tirés de son modèle réaliste (S14.23/REQ-03, REQ-04) : un par
/// matière, avec le rang de celle-ci dans le modèle.
pub fn realistic_parts(
    level: &plancraft_model::Level,
    o: &plancraft_model::PlacedObject,
    item: &plancraft_commands::library::Item,
    model: &Model3,
) -> Vec<(Part, usize)> {
    let k = plancraft_commands::library::scale(item, o.size);
    let z0 = level.elevation + o.elevation;
    let mut out = Vec::new();
    for prim in model.all_nodes().iter().flat_map(|n| &n.primitives) {
        let mut part = Part::new(o.id, level.id, "furniture", None);
        part.positions = prim
            .positions
            .iter()
            .map(|q| {
                let r = plancraft_commands::imported::to_project(*q);
                let xy = plancraft_commands::object::to_level(o, [r[0] * k[0], r[1] * k[1]]);
                [xy[0], xy[1], z0 + r[2] * k[2]]
            })
            .collect();
        part.triangles = prim
            .indices
            .chunks_exact(3)
            .map(|t| [t[0], t[1], t[2]])
            .collect();
        part.uvs.clone_from(&prim.uvs);
        out.push((part, prim.material));
    }
    out
}

/// Scène du moteur, altitude au-dessus de tout en mètres, et avertissements.
pub fn scene(p: &Project, assets: &Assets, o: &Options, load: Load) -> (Scene, f32, Vec<Warning>) {
    let view = View3d {
        visible_levels: o.levels.clone(),
        show_roof: o.roof,
        ..View3d::default()
    };
    let shown = || p.levels.iter().filter(|l| view.shows(l.id));
    let top_floor = shown()
        .map(|l| l.elevation)
        .fold(f64::NEG_INFINITY, f64::max);
    let z_cut = o
        .cut_height_mm
        .filter(|_| top_floor.is_finite())
        .map(|h| top_floor + h + CUT_SHIFT);

    let mut pal = Palette::default();
    let mut meshes = Vec::new();
    let lighting = lights(p, &view);
    // Abat-jour de chaque luminaire : son morceau le plus clair.
    let mut shades: BTreeMap<ProjectId, (f32, usize)> = BTreeMap::new();
    let mut parts = scene_3d(p, &view).parts;
    crate::dress::dress(p, &view, &mut parts);
    // Objets qui ont un modèle réaliste : il remplace leurs volumes simples.
    let mut warnings: Vec<Warning> = Vec::new();
    let mut missing = std::collections::BTreeSet::new();
    let mut models: Vec<(Part, usize, bool)> = Vec::new();
    for level in shown() {
        for obj in &level.objects {
            let Some(item) = plancraft_commands::object::item_of(obj) else {
                continue;
            };
            if item.realistic.is_none() || !parts.iter().any(|x| x.object_id == obj.id) {
                continue;
            }
            let Some(model) = load(&item.id) else {
                if missing.insert(item.id.clone()) {
                    warnings.push(Warning {
                        code: "realistic_model_missing".into(),
                        message_key: "warning-realistic-model-missing".into(),
                        params: [("item_id".to_owned(), item.id.clone().into())]
                            .into_iter()
                            .collect(),
                    });
                }
                continue;
            };
            parts.retain(|x| x.object_id != obj.id);
            for (part, m) in realistic_parts(level, obj, item, &model) {
                let shade = model.materials.get(m).is_some_and(|m| m.name == "shade");
                models.push((part, pal.model(&item.id, &model, m), shade));
            }
        }
    }
    for (i, part) in parts.iter().enumerate() {
        if lighting.contains(&part.object_id) {
            let c = rgb(color(part)).lum();
            let s = shades.entry(part.object_id).or_insert((c, i));
            if c > s.0 {
                *s = (c, i);
            }
        }
    }
    // Matière des morceaux tirés d'un modèle réaliste.
    let mut own: BTreeMap<usize, usize> = BTreeMap::new();
    for (part, material, shade) in models {
        own.insert(parts.len(), material);
        if shade {
            shades.insert(part.object_id, (f32::INFINITY, parts.len()));
        }
        parts.push(part);
    }
    let poche = pal.add("cut".into(), |_| Material {
        base: V3::splat(0.012),
        roughness: 1.0,
        ..Material::default()
    });
    let covers: Vec<Cover> = parts.iter().filter_map(Cover::of).collect();
    let mut lamps = Vec::new();
    let mut high = 0.0f64;
    for (i, part) in parts.iter_mut().enumerate() {
        if part.category == "ground" {
            if o.ground {
                meshes.push(ground(p, part, o.surroundings, &mut pal));
            }
            continue;
        }
        let shade = shades.get(&part.object_id).is_some_and(|s| s.1 == i);
        if shade && o.lamps {
            let [lo, hi] = part.bbox();
            let at = [
                (lo[0] + hi[0]) / 2.0,
                (lo[1] + hi[1]) / 2.0,
                (lo[2] + hi[2]) / 2.0,
            ];
            if z_cut.is_none_or(|z| at[2] < z) {
                lamps.push(Lamp {
                    at: metres(at),
                    radius: 0.05,
                    intensity: v3(1.0, 0.72, 0.44) * 1.6,
                });
            }
        }
        let (mut material, scale) = match own.get(&i) {
            Some(m) => (*m, None),
            None => pal.of(p, assets, part),
        };
        place_motif(part, scale, pal.textures_of(material));
        if let Some(z) = z_cut {
            let segments = cut(part, z);
            // Une vitre et une pellicule de finition n'ont pas d'épaisseur à boucher.
            if !matches!(part.category, "glass" | "finish" | "finish_zone") {
                let cap = if matches!(part.category, "wall" | "lining" | "boxing" | "roof") {
                    poche
                } else {
                    material
                };
                let section = rings(&segments);
                if !section.is_empty() {
                    let (pts, tris) = tessellate(&section);
                    meshes.push(Mesh {
                        material: cap,
                        positions: pts.iter().map(|q| metres([q[0], q[1], z])).collect(),
                        triangles: tris,
                        ..Mesh::default()
                    });
                }
            }
        }
        if part.is_empty() {
            continue;
        }
        high = high.max(part.bbox()[1][2]);
        if shade && o.lamps {
            let lit = pal.materials[material].clone();
            material = pal.add(format!("lit:{material}"), |_| Material {
                emission: v3(1.0, 0.78, 0.52) * 2.4,
                ..lit
            });
        }
        let mesh = if part.category == "furniture" {
            let (positions, triangles, normals, uvs) = smoothed(part);
            Mesh {
                material,
                positions,
                triangles,
                normals,
                uvs,
                one_sided: false,
                shade: shades.contains_key(&part.object_id),
            }
        } else {
            Mesh {
                material,
                positions: part.positions.iter().map(|q| metres(*q)).collect(),
                triangles: part.triangles.clone(),
                uvs: part.uvs.clone(),
                one_sided: part.category == "ceiling" && see_through(part, &covers, o.eye),
                // Un plafond plus haut que la toiture de sa pièce ne lui fait pas d'ombre.
                shade: part.category == "ceiling" && covered(part, &covers),
                ..Mesh::default()
            }
        };
        meshes.push(mesh);
    }
    let mut sky = sky(p, o.sun);
    sky.trees = o.surroundings && o.ground;
    let scene = Scene::new(meshes, pal.materials, pal.textures, lamps, sky);
    (scene, (high / 1000.0) as f32 + 1.0, warnings)
}

/// Emprise et dessus d'un plancher ou d'une toiture.
struct Cover {
    lo: Point,
    hi: Point,
    top: f64,
}

impl Cover {
    fn of(part: &Part) -> Option<Self> {
        if !matches!(part.category, "slab" | "roof") || part.is_empty() {
            return None;
        }
        let [lo, hi] = part.bbox();
        Some(Self {
            lo: [lo[0], lo[1]],
            hi: [hi[0], hi[1]],
            top: hi[2],
        })
    }
}

/// Un plafond ne se voit que d'en dessous, comme dans la vue 3D : de dehors, une pièce sans
/// toiture montre son intérieur. Il arrête pourtant la lumière quand l'œil est dans une pièce que
/// rien ne couvre encore, sinon elle serait éclairée comme une cour.
fn see_through(part: &Part, covers: &[Cover], eye: Option<P3>) -> bool {
    let [lo, hi] = part.bbox();
    let indoors = eye.is_some_and(|e| {
        e[2] < hi[2]
            && e[2] > lo[2] - 6000.0
            && within([e[0], e[1]], [lo[0], lo[1]], [hi[0], hi[1]])
    });
    !indoors || covered(part, covers)
}

fn within(q: Point, a: Point, b: Point) -> bool {
    q[0] >= a[0] && q[0] <= b[0] && q[1] >= a[1] && q[1] <= b[1]
}

/// Un plancher ou une toiture passe-t-il au-dessus de ce plafond, ou juste dessous ?
fn covered(part: &Part, covers: &[Cover]) -> bool {
    let [lo, hi] = part.bbox();
    let middle = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
    covers
        .iter()
        .any(|c| c.top > hi[2] - 1000.0 && within(middle, c.lo, c.hi))
}

/// Terrain : pelouse jusqu'à l'horizon, ou sol neutre ; percé sous la maison, pour qu'une trémie
/// vers la cave ne montre pas d'herbe.
fn ground(p: &Project, part: &Part, lawn: bool, pal: &mut Palette) -> Mesh {
    let z = part.positions[0][2];
    let [lo, hi] = part.bbox();
    let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
    let square = |r: f64| {
        ring_region(&[
            [c[0] - r, c[1] - r],
            [c[0] + r, c[1] - r],
            [c[0] + r, c[1] + r],
            [c[0] - r, c[1] + r],
        ])
    };
    let house: Vec<_> = p
        .levels
        .iter()
        .filter(|l| (l.elevation - z).abs() < 10.0)
        .flat_map(|l| &l.slabs)
        .filter_map(|s| s.polygon.first())
        .map(|r| ring_region(r))
        .collect();
    // Petit carré autour de la maison, puis le reste : les points proches restent précis.
    let near = square((hi[0] - lo[0]).max(hi[1] - lo[1]) / 2.0);
    let mut positions = Vec::new();
    let mut triangles = Vec::new();
    let far = difference(&square(LAWN * 1000.0), &near);
    let near = if house.is_empty() {
        near
    } else {
        difference(&near, &union(&house))
    };
    for region in [near, far] {
        let n = positions.len() as u32;
        let (pts, tris) = tessellate(&region);
        positions.extend(pts.iter().map(|q| metres([q[0], q[1], z])));
        triangles.extend(tris.iter().map(|t| t.map(|i| i + n)));
    }
    let material = if lawn {
        pal.add("lawn".into(), |_| Material {
            base: v3(0.115, 0.165, 0.040),
            roughness: 1.0,
            pattern: Pattern::Lawn,
            ..Material::default()
        })
    } else {
        pal.add("ground".into(), |_| Material {
            base: v3(0.42, 0.41, 0.38),
            roughness: 0.95,
            ..Material::default()
        })
    };
    Mesh {
        material,
        positions,
        triangles,
        ..Mesh::default()
    }
}

/// Caméra en perspective. Un regard peu incliné est redressé, comme avec un objectif à décentrement :
/// les verticales de la maison restent droites et le point visé reste au centre.
fn perspective(eye: P3, target: P3, fov_deg: f64) -> Camera {
    let d = v3g::sub(target, eye);
    let slope = d[2] / d[0].hypot(d[1]).max(1e-6);
    let half = (fov_deg.to_radians() / 2.0).tan();
    let level = slope.abs() <= UPRIGHT;
    Camera::Perspective {
        eye: metres(eye),
        target: metres(if level {
            [target[0], target[1], eye[2]]
        } else {
            target
        }),
        fov_deg: fov_deg as f32,
        shift: if level {
            (slope / half / 2.0) as f32
        } else {
            0.0
        },
    }
}

/// Ciel et soleil, nord du projet compris.
fn sky(p: &Project, sun: Option<SunInput>) -> Sky {
    let s = sun
        .or_else(|| {
            let s: SunPosition = plancraft_commands::sun::site_sun(&p.site)?;
            Some(SunInput {
                azimuth_deg: s.azimuth_deg,
                altitude_deg: s.elevation_deg,
            })
        })
        .unwrap_or(SUN);
    let north = p.site.north_deg.unwrap_or(0.0);
    Sky::at((north + s.azimuth_deg) as f32, s.altitude_deg as f32)
}

// --- Commande --------------------------------------------------------------------------------

/// `render.realistic` : image par lancer de rayons (REQ-01 à REQ-16).
pub struct RenderRealistic;

impl CommandInfo for RenderRealistic {
    type Input = RealisticInput;
    type Output = RealisticOutput;
    const NAME: &'static str = "render.realistic";
    const SUMMARY_KEY: &'static str = "render-realistic-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "view_not_found",
        "level_not_found",
        "render_too_large",
        "cancelled",
        "write_failed",
    ];
    const LONG_RUNNING: bool = true;
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "camera": {"eye": [800, 800, 1500], "target": [5000, 4000, 1200], "fov_deg": 55}, "quality": "draft", "width_px": 96, "height_px": 64, "path": "sejour.png"}"#,
        output: r#"{"path": "sejour.png", "width_px": 96, "height_px": 64, "samples": 24, "ai_generated": false}"#,
    }];
}

impl Query<Workspace> for RenderRealistic {
    fn run(&self, input: RealisticInput, ws: &Workspace) -> Result<RealisticOutput, CommandError> {
        let size = [input.width_px, input.height_px];
        let (long, short) = (size[0].max(size[1]), size[0].min(size[1]));
        if long > MAX_IMAGE[0] || short > MAX_IMAGE[1] || short == 0 {
            return Err(too_large("/width_px", size, MAX_IMAGE));
        }
        let d = ws.doc(&input.doc)?;
        let p = &d.project;
        let id = input.view_id.as_deref().unwrap_or(DEFAULT_VIEW_3D);
        let v = view3d(ws, &input.doc, id)?.clone();
        for (i, id) in input.level_ids.iter().flatten().enumerate() {
            if !p.levels.iter().any(|l| l.id == *id) {
                return Err(CommandError::new("level_not_found")
                    .param("level_id", id.to_string())
                    .at(format!("/level_ids/{i}")));
            }
        }
        ws.progress(0, Self::SUMMARY_KEY)?;
        plancraft_commands::imported::cache(d);
        let own_camera = input.camera.is_some();
        let transparent = input.background == Background::Transparent;
        let (scene, high, warnings) = scene(
            p,
            &d.assets,
            &Options {
                levels: input.level_ids.or_else(|| v.visible_levels.clone()),
                cut_height_mm: input.cut_height_mm,
                sun: input.sun,
                lamps: input.lamps,
                surroundings: input.surroundings.unwrap_or(true),
                ground: !transparent,
                // Sans caméra demandée, l'image reprend ce que montre la vue 3D.
                roof: own_camera || v.show_roof,
                eye: match &input.camera {
                    Some(RealisticCamera::Top { .. }) => None,
                    Some(RealisticCamera::Eye { eye, .. }) => Some(*eye),
                    None => Some(v.camera(p).position),
                },
            },
            plancraft_commands::library::realistic_model,
        );
        let camera = match input.camera {
            Some(RealisticCamera::Top { top }) => Camera::Top {
                center: top.center.map(|x| (x / 1000.0) as f32),
                width: (top.width_mm / 1000.0) as f32,
                z: high,
            },
            Some(RealisticCamera::Eye {
                eye,
                target,
                fov_deg,
            }) => perspective(eye, target, fov_deg.unwrap_or(v.fov_deg)),
            None => {
                let c = v.camera(p);
                perspective(c.position, c.target, c.fov_deg)
            }
        };
        let samples = input.quality.samples();
        let picture = plancraft_light::render(
            &scene,
            &camera,
            &Settings {
                width: size[0],
                height: size[1],
                samples,
                bounces: BOUNCES,
                exposure_ev: input.exposure_ev.unwrap_or(0.0) as f32,
                transparent,
                denoise: true,
            },
            |k| ws.progress((k * 97.0) as u8, Self::SUMMARY_KEY),
        )?;
        let mut img = Image {
            width: picture.width,
            height: picture.height,
            rgba: picture.rgba,
        };
        if input.watermark {
            watermark(&mut img, &watermark_label(p));
        }
        ws.env()
            .write_file_atomic(&input.path, &png_with_metadata(&img, None))
            .map_err(|e| write_failed(&input.path, e.detail))?;
        ws.progress(100, Self::SUMMARY_KEY)?;
        Ok(RealisticOutput {
            path: input.path,
            width_px: img.width,
            height_px: img.height,
            samples,
            ai_generated: false,
            warnings,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use plancraft_commands::material::{TextureInfo, TextureSource};

    fn square(category: &'static str, z: f64) -> Part {
        let id = ProjectId::nil();
        let mut part = Part::new(id, id, category, None);
        let r = ring_region(&[[0.0, 0.0], [4000.0, 0.0], [4000.0, 4000.0], [0.0, 4000.0]]);
        part.prism(&r, z, z + 100.0);
        part
    }

    /// S06.11/REQ-05 : le motif calculé prend le placement réglé (taille, rotation, décalage), en
    /// mètres ; l'image plaquée garde ses proportions et se lit vers le bas.
    #[test]
    fn a_motif_keeps_its_placement() {
        let mut part = square("finish", 0.0);
        part.texture = Some(TextureInfo {
            texture_id: "brick_red".into(),
            source: TextureSource::Builtin,
            side_mm: 900.0,
            family: None,
            license: plancraft_commands::material::builtin_license(),
        });
        part.uvs = vec![[2.0, 1.0]; part.positions.len()];
        let mut image = part.clone();
        place_motif(&mut part, None, None);
        assert_eq!(part.uvs[0], [1.8, 0.9]);
        place_motif(&mut image, None, Some(2.0));
        assert_eq!(image.uvs[0], [2.0, -2.0]);
    }

    /// Un plafond ne cache pas l'intérieur vu de dehors, mais ferme la pièce où est l'œil quand
    /// rien ne la couvre encore.
    #[test]
    fn a_ceiling_closes_an_uncovered_room_from_inside_only() {
        let ceiling = square("ceiling", 2500.0);
        let roof = Cover::of(&square("roof", 2700.0)).unwrap();
        let floor = Cover::of(&square("slab", -200.0)).unwrap();
        let inside = Some([2000.0, 2000.0, 1600.0]);
        let outside = Some([9000.0, 2000.0, 6000.0]);
        assert!(!see_through(&ceiling, &[floor], inside));
        assert!(see_through(&ceiling, &[], outside));
        assert!(see_through(&ceiling, &[], None));
        assert!(see_through(&ceiling, &[roof], inside));
    }
}
