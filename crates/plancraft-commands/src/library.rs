//! Bibliothèque d'objets libre (S14.4) : `library.list`, `library.search`.
//!
//! Le catalogue (`assets/library/manifest.json`) range chaque objet par catégorie et
//! sous-catégorie, avec sa taille, sa pose (au sol, au mur, au plafond), sa licence SPDX, son
//! auteur et sa source (REQ-01, REQ-02). Seules les licences de [`ALLOWED_LICENSES`] sont admises
//! ([`check_catalog`], contrôlé en CI, REQ-03). Chaque objet a un modèle
//! (`assets/library/models/<id>.json`) : des volumes simples (pavés, cylindres et ellipsoïdes
//! elliptiques) d'où viennent son modèle 3D ([`faces`]) et son symbole de plan
//! ([`symbol_outline`] et les primitives propres du modèle, REQ-04), ainsi qu'une vignette
//! (`assets/library/thumbnails/<id>.svg`, [`thumbnail_svg`]). Les modèles sont embarqués mais
//! ne sont lus qu'à leur première utilisation, puis gardés ([`model`], [`loaded_models`],
//! REQ-10). Noms et mots-clés sont dans les catalogues de langue (`library-item-<id>`,
//! `library-item-<id>-keywords`).
//!
//! Repère local d'un modèle : mm, origine au centre de l'emprise au sol, x = largeur,
//! y = profondeur (+y = devant), z = hauteur ; les coordonnées valent pour la taille du
//! catalogue et suivent la taille de l'objet posé, axe par axe.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::elec::Primitive;
use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Query, Registry};

include!(concat!(env!("OUT_DIR"), "/library_files.rs"));

/// Licences admises dans le catalogue (REQ-03) : domaine public, attribution, licence du projet
/// (objets dessinés par le projet).
pub const ALLOWED_LICENSES: [&str; 3] = ["CC0-1.0", "CC-BY-4.0", PROJECT_LICENSE];

/// Licence du projet, celle des objets qu'il dessine.
pub const PROJECT_LICENSE: &str = "MIT OR Apache-2.0";

/// Licences qui demandent de citer l'auteur dans les exports (REQ-11).
pub const ATTRIBUTION_LICENSES: [&str; 1] = ["CC-BY-4.0"];

/// Taille minimale du catalogue (REQ-09).
pub const MIN_ITEMS: usize = 150;

/// Catégories que le catalogue doit couvrir (REQ-09).
pub const REQUIRED_CATEGORIES: [&str; 6] = [
    "living", "bedroom", "kitchen", "bathroom", "office", "outdoor",
];

/// Langues dans lesquelles chaque objet doit avoir un nom et des mots-clés.
pub const LANGUAGES: [&str; 2] = ["fr", "en"];

/// Nombre de pans des cylindres et des ellipsoïdes.
const SEGMENTS: usize = 24;
/// Nombre de tranches d'un ellipsoïde, d'un pôle à l'autre.
const RINGS: usize = 8;

// --- Catalogue -------------------------------------------------------------------------------

/// Pose d'un objet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Mounting {
    /// Posé au sol (ou sur un meuble, à sa hauteur `elevation`).
    Floor,
    /// Accroché par son dos à la face de mur la plus proche (REQ-08).
    Wall,
    /// Suspendu au plafond : son dessus touche le plafond de la pièce.
    Ceiling,
}

/// Calque d'un objet : mobilier ou plomberie (sanitaires, appareils raccordés à l'eau).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ObjectLayer {
    Furniture,
    Plumbing,
}

impl ObjectLayer {
    /// Type d'objet de `project.describe` et catégorie des dessins.
    pub fn kind(self) -> &'static str {
        match self {
            Self::Furniture => "furniture",
            Self::Plumbing => "plumbing",
        }
    }
}

fn yes() -> bool {
    true
}

fn is_true(v: &bool) -> bool {
    *v
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

/// Fiche d'un objet du catalogue.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Item {
    /// Identifiant stable (`sofa-3`).
    pub id: String,
    /// Catégorie (`living`, `kitchen`…), nom affiché `library-category-<catégorie>`.
    pub category: String,
    /// Sous-catégorie (`seating`, `appliances`…), nom affiché `library-subcategory-<…>`.
    pub subcategory: String,
    pub layer: ObjectLayer,
    pub mounting: Mounting,
    /// Taille par défaut : largeur, profondeur, hauteur, en mm.
    pub size: [f64; 3],
    /// Hauteur par défaut du dessous de l'objet au-dessus du sol fini, en mm (objet mural ou
    /// posé sur un meuble).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub elevation: f64,
    /// Faux pour un objet de taille fixe (`object.resize` le refuse).
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub resizable: bool,
    /// Licence, expression SPDX (REQ-02).
    pub license: String,
    pub author: String,
    /// Origine de l'objet (adresse de la source).
    pub source: String,
    /// Modèle réaliste montré par `render.realistic` (S14.23) ; absent : volumes simples.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub realistic: Option<Origin3d>,
}

/// Origine du modèle réaliste d'un objet (S14.23/REQ-01).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Origin3d {
    /// Licence, expression SPDX : `CC0-1.0` ou celle du projet.
    pub license: String,
    pub author: String,
    /// Adresse de la source.
    pub source: String,
}

#[derive(Deserialize)]
struct Manifest {
    items: Vec<Item>,
}

#[derive(Deserialize)]
struct Fixture {
    items: Vec<Item>,
    models: BTreeMap<String, Value>,
}

static FIXTURE: &str = include_str!("../../../assets/library/test/fixture.json");

fn test_mode() -> bool {
    std::env::var_os(crate::testing::TEST_COMMANDS_ENV).is_some()
}

fn fixture() -> Option<&'static Fixture> {
    static F: OnceLock<Option<Fixture>> = OnceLock::new();
    F.get_or_init(|| {
        test_mode().then(|| serde_json::from_str(FIXTURE).expect("objet de test valide"))
    })
    .as_ref()
}

/// Catalogue fourni, dans l'ordre du manifeste ; avec [`crate::testing::TEST_COMMANDS_ENV`],
/// l'objet de test sous CC-BY (REQ-11) en plus.
pub fn catalog() -> &'static [Item] {
    static CATALOG: OnceLock<Vec<Item>> = OnceLock::new();
    CATALOG.get_or_init(|| {
        let mut items = serde_json::from_str::<Manifest>(MANIFEST)
            .expect("catalogue de la bibliothèque valide")
            .items;
        if let Some(f) = fixture() {
            items.extend(f.items.iter().cloned());
        }
        items
    })
}

/// Fiche de l'objet `id`.
pub fn item(id: &str) -> Option<&'static Item> {
    catalog()
        .iter()
        .find(|i| i.id == id)
        .or_else(|| crate::imported::entry(id).map(|e| e.item))
}

/// Erreur `item_not_found`.
pub fn item_not_found(id: &str, at: &str) -> CommandError {
    CommandError::new("item_not_found")
        .param("item_id", id.to_owned())
        .at(at)
}

/// Crédit d'un objet dont la licence demande une attribution (REQ-11).
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Attribution {
    pub item_id: String,
    /// Nom de l'objet dans la langue demandée.
    pub name: String,
    pub author: String,
    pub license: String,
    pub source: String,
}

/// Crédits des objets du projet sous une licence à attribution ([`ATTRIBUTION_LICENSES`]), un
/// par objet du catalogue utilisé, dans l'ordre du catalogue (REQ-11).
pub fn attributions(p: &plancraft_model::Project, language: &str) -> Vec<Attribution> {
    let used: std::collections::BTreeSet<&str> = p
        .levels
        .iter()
        .flat_map(|l| l.objects.iter().map(|o| o.item_id.as_str()))
        .collect();
    catalog()
        .iter()
        .filter(|i| used.contains(i.id.as_str()))
        .filter(|i| ATTRIBUTION_LICENSES.contains(&i.license.as_str()))
        .map(|i| Attribution {
            item_id: i.id.clone(),
            name: name(language, &i.id),
            author: i.author.clone(),
            license: i.license.clone(),
            source: i.source.clone(),
        })
        .chain(
            // Objets importés (S12.5) : licence déclarée à l'import.
            p.imported_items
                .iter()
                .filter(|i| used.contains(i.id.as_str()))
                .filter(|i| ATTRIBUTION_LICENSES.contains(&i.license.spdx.as_str()))
                .map(|i| Attribution {
                    item_id: i.id.clone(),
                    name: i.name.clone(),
                    author: i.license.author.clone(),
                    license: i.license.spdx.clone(),
                    source: i.license.source_url.clone(),
                }),
        )
        .collect()
}

// --- Modèles ---------------------------------------------------------------------------------

/// Volume d'un modèle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    /// Pavé droit : coins `[min, max]`.
    Box([[f64; 3]; 2]),
    /// Cylindre vertical à base elliptique.
    Cylinder {
        center: [f64; 2],
        radius: [f64; 2],
        z: [f64; 2],
    },
    Ellipsoid {
        center: [f64; 3],
        radius: [f64; 3],
    },
}

/// Volume coloré d'un modèle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Part {
    #[serde(flatten)]
    pub shape: Shape,
    /// Couleur `#rrggbb`.
    pub color: String,
    /// Faux : volume absent du symbole de plan (pieds, socles).
    #[serde(default = "yes")]
    pub plan: bool,
}

/// Modèle d'un objet : volumes (modèle 3D) et primitives propres de son symbole de plan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Model {
    pub parts: Vec<Part>,
    /// Traits du symbole de plan en plus des contours des volumes (oreillers, foyers, vasques).
    #[serde(default)]
    pub symbol: Vec<Primitive>,
}

static LOADED: Mutex<BTreeMap<String, Arc<Model>>> = Mutex::new(BTreeMap::new());

fn model_source(id: &str) -> Option<String> {
    if let Some((_, text)) = MODELS.iter().find(|(k, _)| *k == id) {
        return Some((*text).to_owned());
    }
    fixture()
        .and_then(|f| f.models.get(id))
        .map(ToString::to_string)
}

/// Modèle de l'objet `id`, lu à sa première demande puis gardé (REQ-10) ; `None` si l'objet n'a
/// pas de modèle ou s'il est illisible.
pub fn model(id: &str) -> Option<Arc<Model>> {
    let mut loaded = LOADED.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(m) = loaded.get(id) {
        return Some(m.clone());
    }
    let m: Model = serde_json::from_str(&model_source(id)?).ok()?;
    let m = Arc::new(m);
    loaded.insert(id.to_owned(), m.clone());
    Some(m)
}

/// Lit le modèle `id` sans le garder (contrôles du catalogue).
pub fn parse_model(id: &str) -> Result<Model, String> {
    let text = model_source(id).ok_or_else(|| format!("{id} : modèle absent"))?;
    serde_json::from_str(&text).map_err(|e| format!("{id} : modèle illisible ({e})"))
}

/// Nombre de modèles lus depuis le démarrage (REQ-10).
pub fn loaded_models() -> usize {
    LOADED.lock().unwrap_or_else(|e| e.into_inner()).len()
}

/// Licences admises pour un modèle réaliste (S14.23/REQ-06).
pub const REALISTIC_LICENSES: [&str; 2] = ["CC0-1.0", PROJECT_LICENSE];
/// Poids maximal d'un modèle réaliste et de leur ensemble, en octets (S14.23/REQ-07).
pub const REALISTIC_MAX: [usize; 2] = [1 << 20, 30 << 20];

/// Problèmes des modèles réalistes (S14.23) : `models` donne le poids du fichier de chaque objet.
pub fn check_realistic(items: &[Item], models: &[(&str, usize)]) -> Vec<String> {
    let mut problems = Vec::new();
    for i in items {
        let file = models.iter().find(|(id, _)| *id == i.id);
        match (&i.realistic, file) {
            (None, None) => {}
            (None, Some(_)) => problems.push(format!("{} : modèle réaliste sans origine", i.id)),
            (Some(_), None) => problems.push(format!("{} : modèle réaliste absent", i.id)),
            (Some(o), Some((_, bytes))) => {
                if !REALISTIC_LICENSES.contains(&o.license.as_str()) {
                    problems.push(format!(
                        "{} : modèle réaliste sous licence « {} » (admises : {})",
                        i.id,
                        o.license,
                        REALISTIC_LICENSES.join(", ")
                    ));
                }
                if o.author.trim().is_empty() || !o.source.starts_with("https://") {
                    problems.push(format!("{} : auteur ou source du modèle réaliste", i.id));
                }
                if *bytes > REALISTIC_MAX[0] {
                    problems.push(format!("{} : modèle réaliste de {bytes} octets", i.id));
                }
            }
        }
    }
    let total: usize = models.iter().map(|m| m.1).sum();
    if total > REALISTIC_MAX[1] {
        problems.push(format!("modèles réalistes : {total} octets en tout"));
    }
    problems
}

/// Poids de chaque modèle réaliste embarqué.
#[cfg(not(target_arch = "wasm32"))]
pub fn realistic_files() -> Vec<(&'static str, usize)> {
    REALISTIC.iter().map(|(id, b)| (*id, b.len())).collect()
}

/// Modèle réaliste de l'objet `id` (S14.23) : lu au premier rendu qui l'utilise, puis gardé.
#[cfg(not(target_arch = "wasm32"))]
pub fn realistic_model(id: &str) -> Option<Arc<plancraft_io::mesh::Model3>> {
    let mut kept = REALISTIC_LOADED.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(m) = kept.get(id) {
        return Some(m.clone());
    }
    let bytes = REALISTIC.iter().find(|(k, _)| *k == id)?.1;
    let m = Arc::new(plancraft_io::mesh::read_gltf(bytes, &mut |_| None).ok()?);
    kept.insert(id.to_owned(), m.clone());
    Some(m)
}

#[cfg(not(target_arch = "wasm32"))]
static REALISTIC_LOADED: Mutex<BTreeMap<String, Arc<plancraft_io::mesh::Model3>>> =
    Mutex::new(BTreeMap::new());

/// Nombre de modèles réalistes lus depuis le démarrage (S14.23/REQ-08).
#[cfg(not(target_arch = "wasm32"))]
pub fn loaded_realistic() -> usize {
    REALISTIC_LOADED
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .len()
}

/// Vignette SVG embarquée de l'objet `id`.
pub fn thumbnail(id: &str) -> Option<&'static str> {
    THUMBNAILS
        .iter()
        .find(|(k, _)| *k == id)
        .map(|(_, svg)| *svg)
}

// --- Géométrie -------------------------------------------------------------------------------

/// Face plane et convexe d'un modèle, sommets dans le sens trigonométrique vus de l'extérieur.
#[derive(Debug, Clone, PartialEq)]
pub struct Face {
    pub points: Vec<[f64; 3]>,
    /// Normale extérieure unitaire.
    pub normal: [f64; 3],
    /// Couleur RGBA.
    pub rgba: [u8; 4],
}

/// Couleur `#rrggbb` en RGBA ; gris si illisible.
pub fn rgba(color: &str) -> [u8; 4] {
    crate::phase::parse_color(color).unwrap_or([160, 160, 160, 255])
}

fn newell(points: &[[f64; 3]]) -> [f64; 3] {
    let mut n = [0.0; 3];
    for i in 0..points.len() {
        let (a, b) = (points[i], points[(i + 1) % points.len()]);
        n[0] += (a[1] - b[1]) * (a[2] + b[2]);
        n[1] += (a[2] - b[2]) * (a[0] + b[0]);
        n[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if l < 1e-12 {
        return [0.0, 0.0, 1.0];
    }
    [n[0] / l, n[1] / l, n[2] / l]
}

fn face(points: Vec<[f64; 3]>, rgba: [u8; 4], out: &mut Vec<Face>) {
    let normal = newell(&points);
    out.push(Face {
        points,
        normal,
        rgba,
    });
}

fn ring(c: [f64; 2], r: [f64; 2], z: f64, k: [f64; 3]) -> Vec<[f64; 3]> {
    (0..SEGMENTS)
        .map(|i| {
            let a = std::f64::consts::TAU * i as f64 / SEGMENTS as f64;
            [
                (c[0] + r[0] * a.cos()) * k[0],
                (c[1] + r[1] * a.sin()) * k[1],
                z * k[2],
            ]
        })
        .collect()
}

/// Faces d'un volume, mis à l'échelle `k` (taille posée / taille du catalogue, axe par axe).
pub fn shape_faces(shape: &Shape, rgba: [u8; 4], k: [f64; 3], out: &mut Vec<Face>) {
    match shape {
        Shape::Box([lo, hi]) => {
            let p = |x: f64, y: f64, z: f64| [x * k[0], y * k[1], z * k[2]];
            let (x0, y0, z0, x1, y1, z1) = (lo[0], lo[1], lo[2], hi[0], hi[1], hi[2]);
            for pts in [
                [p(x0, y0, z0), p(x0, y1, z0), p(x1, y1, z0), p(x1, y0, z0)],
                [p(x0, y0, z1), p(x1, y0, z1), p(x1, y1, z1), p(x0, y1, z1)],
                [p(x0, y0, z0), p(x1, y0, z0), p(x1, y0, z1), p(x0, y0, z1)],
                [p(x1, y1, z0), p(x0, y1, z0), p(x0, y1, z1), p(x1, y1, z1)],
                [p(x0, y1, z0), p(x0, y0, z0), p(x0, y0, z1), p(x0, y1, z1)],
                [p(x1, y0, z0), p(x1, y1, z0), p(x1, y1, z1), p(x1, y0, z1)],
            ] {
                face(pts.to_vec(), rgba, out);
            }
        }
        Shape::Cylinder { center, radius, z } => {
            let bottom = ring(*center, *radius, z[0], k);
            let top = ring(*center, *radius, z[1], k);
            let n = bottom.len();
            for i in 0..n {
                let j = (i + 1) % n;
                face(vec![bottom[i], bottom[j], top[j], top[i]], rgba, out);
            }
            face(top, rgba, out);
            face(bottom.into_iter().rev().collect(), rgba, out);
        }
        Shape::Ellipsoid { center, radius } => {
            let at = |ring: usize, seg: usize| {
                let v = std::f64::consts::PI * ring as f64 / RINGS as f64;
                let u = std::f64::consts::TAU * seg as f64 / SEGMENTS as f64;
                [
                    (center[0] + radius[0] * v.sin() * u.cos()) * k[0],
                    (center[1] + radius[1] * v.sin() * u.sin()) * k[1],
                    (center[2] - radius[2] * v.cos()) * k[2],
                ]
            };
            for r in 0..RINGS {
                for s in 0..SEGMENTS {
                    let t = (s + 1) % SEGMENTS;
                    let pts = if r == 0 {
                        vec![at(0, 0), at(1, t), at(1, s)]
                    } else if r == RINGS - 1 {
                        vec![at(r, s), at(r, t), at(RINGS, 0)]
                    } else {
                        vec![at(r, s), at(r, t), at(r + 1, t), at(r + 1, s)]
                    };
                    face(pts, rgba, out);
                }
            }
        }
    }
}

/// Facteur d'échelle d'un objet posé à la taille `size` (taille du catalogue si absente).
pub fn scale(item: &Item, size: [f64; 3]) -> [f64; 3] {
    let f = |i: usize| {
        if item.size[i] > 0.0 {
            size[i] / item.size[i]
        } else {
            1.0
        }
    };
    [f(0), f(1), f(2)]
}

/// Faces du modèle à l'échelle `k`, dans le repère local.
pub fn faces(model: &Model, k: [f64; 3]) -> Vec<Face> {
    let mut out = Vec::new();
    for p in &model.parts {
        shape_faces(&p.shape, rgba(&p.color), k, &mut out);
    }
    out
}

/// Contours en plan des volumes du symbole (pavés, sections au sol des cylindres et des
/// ellipsoïdes), lignes fermées dans le repère local, à l'échelle `k`.
pub fn symbol_outline(model: &Model, k: [f64; 3]) -> Vec<Vec<[f64; 2]>> {
    let mut out = Vec::new();
    let ellipse = |c: [f64; 2], r: [f64; 2]| -> Vec<[f64; 2]> {
        (0..=SEGMENTS)
            .map(|i| {
                let a = std::f64::consts::TAU * i as f64 / SEGMENTS as f64;
                [
                    (c[0] + r[0] * a.cos()) * k[0],
                    (c[1] + r[1] * a.sin()) * k[1],
                ]
            })
            .collect()
    };
    for p in model.parts.iter().filter(|p| p.plan) {
        match &p.shape {
            Shape::Box([lo, hi]) => {
                let (x0, y0, x1, y1) = (lo[0] * k[0], lo[1] * k[1], hi[0] * k[0], hi[1] * k[1]);
                out.push(vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1], [x0, y0]]);
            }
            Shape::Cylinder { center, radius, .. } => out.push(ellipse(*center, *radius)),
            Shape::Ellipsoid { center, radius } => {
                out.push(ellipse([center[0], center[1]], [radius[0], radius[1]]))
            }
        }
    }
    out
}

// --- Vignettes -------------------------------------------------------------------------------

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(a: [f64; 3]) -> [f64; 3] {
    let l = dot(a, a).sqrt();
    [a[0] / l, a[1] / l, a[2] / l]
}

/// Vignette d'un modèle : vue axonométrique de trois quarts avant, faces ombrées peintes du
/// fond vers l'avant, SVG carré de 96 px.
pub fn thumbnail_svg(model: &Model) -> String {
    // Œil de trois quarts avant, au-dessus ; lumière venant d'en haut à l'avant.
    let eye = unit([0.62, 1.0, 0.78]);
    let light = unit([0.35, 0.8, 1.0]);
    let right = unit([eye[1], -eye[0], 0.0]);
    let up = [
        right[1] * eye[2] - right[2] * eye[1],
        right[2] * eye[0] - right[0] * eye[2],
        right[0] * eye[1] - right[1] * eye[0],
    ];
    let mut faces: Vec<Face> = faces(model, [1.0; 3])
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
    const SIZE: f64 = 96.0;
    const MARGIN: f64 = 4.0;
    let span = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(1e-9);
    let s = (SIZE - 2.0 * MARGIN) / span;
    let (ox, oy) = (
        (SIZE - (hi[0] - lo[0]) * s) / 2.0,
        (SIZE - (hi[1] - lo[1]) * s) / 2.0,
    );
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {SIZE} {SIZE}\" \
         width=\"{SIZE}\" height=\"{SIZE}\">\n"
    );
    for f in &faces {
        let shade = 0.62 + 0.38 * dot(f.normal, light).max(0.0);
        let c = |v: u8| (f64::from(v) * shade).round().clamp(0.0, 255.0) as u8;
        let color = format!(
            "#{:02x}{:02x}{:02x}",
            c(f.rgba[0]),
            c(f.rgba[1]),
            c(f.rgba[2])
        );
        let mut d = String::new();
        for (i, p) in f.points.iter().enumerate() {
            let q = proj(*p);
            let (x, y) = (ox + (q[0] - lo[0]) * s, oy + (q[1] - lo[1]) * s);
            d.push_str(&format!(
                "{}{:.1} {:.1}",
                if i == 0 { "M" } else { "L" },
                x,
                y
            ));
        }
        svg.push_str(&format!(
            "<path d=\"{d}Z\" fill=\"{color}\" stroke=\"{color}\" stroke-width=\"0.4\"/>\n"
        ));
    }
    svg.push_str("</svg>\n");
    svg
}

// --- Contrôle du catalogue -------------------------------------------------------------------

/// Problèmes de fiches du catalogue (REQ-02, REQ-03) : licence hors liste, auteur ou source
/// absents, taille nulle, identifiant en double.
pub fn check_items(items: &[Item]) -> Vec<String> {
    let mut problems = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for i in items {
        if !seen.insert(i.id.as_str()) {
            problems.push(format!("{} : identifiant en double", i.id));
        }
        if !ALLOWED_LICENSES.contains(&i.license.as_str()) {
            problems.push(format!(
                "{} : licence « {} » non admise (admises : {})",
                i.id,
                i.license,
                ALLOWED_LICENSES.join(", ")
            ));
        }
        if i.author.trim().is_empty() {
            problems.push(format!("{} : auteur absent", i.id));
        }
        if i.source.trim().is_empty() {
            problems.push(format!("{} : source absente", i.id));
        }
        if i.size.iter().any(|s| s.is_nan() || *s <= 0.0) {
            problems.push(format!("{} : taille nulle", i.id));
        }
    }
    problems
}

/// Contrôle complet du catalogue fourni (REQ-02, REQ-03, REQ-04, REQ-09) : fiches, modèle lisible
/// avec un volume et un symbole de plan, vignette, nom et mots-clés dans chaque langue, taille et
/// couverture du catalogue.
pub fn check_catalog() -> Vec<String> {
    let items = catalog();
    let mut problems = check_items(items);
    for i in items {
        match parse_model(&i.id) {
            Err(e) => problems.push(e),
            Ok(m) => {
                if m.parts.is_empty() {
                    problems.push(format!("{} : modèle 3D vide", i.id));
                }
                if symbol_outline(&m, [1.0; 3]).is_empty() && m.symbol.is_empty() {
                    problems.push(format!("{} : symbole de plan vide", i.id));
                }
            }
        }
        if thumbnail(&i.id).is_none() && !i.id.starts_with("test-") {
            problems.push(format!("{} : vignette absente", i.id));
        }
        for lang in LANGUAGES {
            // S22.9/REQ-01, REQ-05 : nom, mots-clés et description dans chaque langue livrée.
            for key in [name_key(&i.id), keywords_key(&i.id), description_key(&i.id)] {
                if !plancraft_i18n::has_key(lang, &key) {
                    problems.push(format!("{} : « {key} » absent en {lang}", i.id));
                }
            }
            for key in [
                format!("library-category-{}", i.category),
                format!("library-subcategory-{}", i.subcategory),
            ] {
                if !plancraft_i18n::has_key(lang, &key) {
                    problems.push(format!("{} : « {key} » absent en {lang}", i.id));
                }
            }
        }
    }
    let published = items.iter().filter(|i| !i.id.starts_with("test-")).count();
    if published < MIN_ITEMS {
        problems.push(format!(
            "catalogue : {published} objets, {MIN_ITEMS} au moins"
        ));
    }
    for c in REQUIRED_CATEGORIES {
        if !items.iter().any(|i| i.category == c) {
            problems.push(format!("catalogue : catégorie « {c} » vide"));
        }
    }
    for (id, _) in MODELS {
        if !items.iter().any(|i| i.id == *id) {
            problems.push(format!("{id} : modèle hors catalogue"));
        }
    }
    problems
}

// --- Noms, recherche -------------------------------------------------------------------------

/// Clé du nom affiché d'un objet.
pub fn name_key(id: &str) -> String {
    format!("library-item-{id}")
}

/// Clé des mots-clés de recherche d'un objet.
pub fn keywords_key(id: &str) -> String {
    format!("library-item-{id}-keywords")
}

/// Description de l'objet `id` dans `lang` ; vide sans description (objet importé).
fn description(lang: &str, id: &str) -> String {
    let key = description_key(id);
    if plancraft_i18n::has_key(plancraft_i18n::DEFAULT_LANG, &key) {
        plancraft_i18n::translate(lang, &key, &Map::new())
    } else {
        String::new()
    }
}

/// Clé de la description d'un objet (S22.9/REQ-01).
pub fn description_key(id: &str) -> String {
    format!("library-item-{id}-description")
}

/// Nom de l'objet `id` dans `lang` (français à défaut).
pub fn name(lang: &str, id: &str) -> String {
    if let Some(e) = crate::imported::entry(id) {
        return e.name.clone();
    }
    let key = name_key(id);
    if !plancraft_i18n::has_key(lang, &key) && !plancraft_i18n::has_key("fr", &key) {
        // Objet sans traduction (objet de test) : son identifiant.
        return id.to_owned();
    }
    plancraft_i18n::translate(lang, &key, &Map::new())
}

/// Texte réduit pour la recherche : minuscules, sans accents.
pub fn fold(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' | 'á' | 'ã' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' => 'i',
            'ô' | 'ö' | 'ó' | 'õ' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ç' => 'c',
            'ÿ' => 'y',
            'œ' => 'o',
            '’' => '\'',
            c => c,
        })
        .collect()
}

/// Vrai si le nom ou les mots-clés de l'objet dans `lang` contiennent tous les mots de `query`.
pub fn matches(lang: &str, id: &str, query: &str) -> bool {
    matches_folded(lang, id, &fold(query))
}

fn matches_folded(lang: &str, id: &str, query: &str) -> bool {
    let has = |key: &str| plancraft_i18n::has_key(lang, key);
    let mut text = String::new();
    for key in [name_key(id), keywords_key(id)] {
        if has(&key) {
            text.push_str(&fold(&plancraft_i18n::translate(lang, &key, &Map::new())));
            text.push(' ');
        }
    }
    let words: Vec<&str> = query.split_whitespace().collect();
    !words.is_empty() && words.iter().all(|w| text.contains(w))
}

// --- library.list ----------------------------------------------------------------------------

/// Objet du catalogue rendu par `library.list` et `library.search`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct ListedItem {
    pub item_id: String,
    /// Clé du nom affiché (`library-item-<id>`).
    pub name_key: String,
    /// Nom dans la langue demandée.
    pub name: String,
    /// Description dans la langue demandée (S22.9) ; vide pour un objet importé.
    pub description: String,
    pub category: String,
    pub subcategory: String,
    pub layer: ObjectLayer,
    pub mounting: Mounting,
    /// Taille par défaut en mm : largeur, profondeur, hauteur.
    pub size: [f64; 3],
    pub license: String,
    pub author: String,
    pub source: String,
    /// Origine du modèle réaliste montré par `render.realistic` ; absente : volumes simples.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub realistic: Option<Origin3d>,
    /// Vignette SVG (vue de trois quarts).
    pub thumbnail: String,
}

fn listed(i: &Item, lang: &str) -> ListedItem {
    ListedItem {
        item_id: i.id.clone(),
        name_key: name_key(&i.id),
        name: name(lang, &i.id),
        description: description(lang, &i.id),
        category: i.category.clone(),
        subcategory: i.subcategory.clone(),
        layer: i.layer,
        mounting: i.mounting,
        size: i.size,
        license: i.license.clone(),
        author: i.author.clone(),
        source: i.source.clone(),
        realistic: i.realistic.clone(),
        thumbnail: thumbnail(&i.id).map_or_else(
            || {
                crate::imported::entry(&i.id)
                    .map(|e| crate::imported::thumbnail_svg(&e.outline, i.size))
                    .filter(|svg| !svg.is_empty())
                    .unwrap_or_else(|| crate::thumbnail::generic_svg(i))
            },
            str::to_owned,
        ),
    }
}

/// Catégorie du catalogue et ses sous-catégories.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct ListedCategory {
    pub category: String,
    /// Nom dans la langue demandée.
    pub name: String,
    pub subcategories: Vec<String>,
    /// Nombre d'objets de la catégorie.
    pub count: u64,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Seulement les objets de cette catégorie.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    /// Langue des noms (`fr`, `en`) ; français par défaut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// Document dont les objets importés (S12.5) sont ajoutés à la liste.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    /// Catégories du catalogue, dans l'ordre du catalogue.
    pub categories: Vec<ListedCategory>,
    pub items: Vec<ListedItem>,
}

/// Langue sans région (`fr-FR` → `fr`), français par défaut.
fn language(l: Option<&str>) -> String {
    l.and_then(|l| l.split(['-', '_']).next())
        .filter(|l| !l.is_empty())
        .map_or_else(
            || plancraft_i18n::DEFAULT_LANG.to_owned(),
            str::to_lowercase,
        )
}

pub struct LibraryList;
impl CommandInfo for LibraryList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "library.list";
    const SUMMARY_KEY: &'static str = "library-list-summary";
}

impl Query<Workspace> for LibraryList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let lang = language(input.language.as_deref());
        let mut categories: Vec<ListedCategory> = Vec::new();
        let imported: Vec<&'static Item> = match &input.doc {
            Some(doc) => {
                let p = &ws.doc(doc)?.project;
                crate::imported::register(p);
                p.imported_items
                    .iter()
                    .filter_map(|i| item(&i.id))
                    .collect()
            }
            None => Vec::new(),
        };
        let all: Vec<&'static Item> = catalog().iter().chain(imported).collect();
        for i in all.iter().copied() {
            match categories.iter_mut().find(|c| c.category == i.category) {
                Some(c) => {
                    c.count += 1;
                    if !c.subcategories.contains(&i.subcategory) {
                        c.subcategories.push(i.subcategory.clone());
                    }
                }
                None => categories.push(ListedCategory {
                    category: i.category.clone(),
                    name: plancraft_i18n::translate(
                        &lang,
                        &format!("library-category-{}", i.category),
                        &Map::new(),
                    ),
                    subcategories: vec![i.subcategory.clone()],
                    count: 1,
                }),
            }
        }
        let items = all
            .iter()
            .copied()
            .filter(|i| input.category.as_ref().is_none_or(|c| *c == i.category))
            .map(|i| listed(i, &lang))
            .collect();
        Ok(ListOutput { categories, items })
    }
}

// --- library.search --------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SearchInput {
    /// Texte cherché dans les noms et mots-clés de toutes les langues livrées (sans tenir compte
    /// des majuscules ni des accents) ; tous les mots doivent y être (S22.9/REQ-03, REQ-04).
    pub query: String,
    /// Langue des noms rendus (celle de l'interface) ; absente : le français. Ne restreint pas
    /// la recherche (S22.9).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
    /// Ancien nom de `lang` (S14.4), gardé pour les appelants existants.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// Catégorie à laquelle limiter la recherche.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
}

/// Objet trouvé.
#[derive(Debug, Serialize, JsonSchema)]
pub struct FoundItem {
    #[serde(flatten)]
    pub item: ListedItem,
    /// Langue dont le nom ou les mots-clés correspondent (la langue demandée d'abord).
    pub matched_lang: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SearchOutput {
    pub items: Vec<FoundItem>,
}

pub struct LibrarySearch;
impl CommandInfo for LibrarySearch {
    type Input = SearchInput;
    type Output = SearchOutput;
    const NAME: &'static str = "library.search";
    const SUMMARY_KEY: &'static str = "library-search-summary";
}

impl Query<Workspace> for LibrarySearch {
    fn run(&self, input: SearchInput, _: &Workspace) -> Result<SearchOutput, CommandError> {
        let lang = language(input.lang.as_deref().or(input.language.as_deref()));
        // Langue de l'interface d'abord, puis les autres langues livrées.
        let mut langs: Vec<&str> = LANGUAGES.iter().copied().filter(|l| *l == lang).collect();
        langs.extend(LANGUAGES.iter().copied().filter(|l| *l != lang));
        let query = fold(&input.query);
        let items = catalog()
            .iter()
            .filter(|i| input.category.as_ref().is_none_or(|c| *c == i.category))
            .filter_map(|i| {
                let matched = langs.iter().find(|l| matches_folded(l, &i.id, &query))?;
                Some(FoundItem {
                    item: listed(i, &lang),
                    matched_lang: (*matched).to_owned(),
                })
            })
            .collect();
        Ok(SearchOutput { items })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(LibraryList)?;
    reg.register_query(LibrarySearch)?;
    reg.register_query(crate::thumbnail::LibraryThumbnail)?;
    Ok(())
}
