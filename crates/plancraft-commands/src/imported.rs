//! Objets 3D importés (S12.5) : `import.model` ajoute un modèle glTF ou OBJ à la bibliothèque
//! du projet, `library.imported.delete` l'en retire.
//!
//! Le modèle lu est normalisé : origine au centre de son emprise en plan, au sol, puis gardé en
//! ressource `.glb` du projet (mètres, axe vertical +y, convention glTF). Sa taille naturelle,
//! son contour vu de dessus (REQ-08) et sa licence (INV-4, REQ-09) sont rangés dans
//! [`ImportedItem`]. Un objet importé se pose, se déplace et se redimensionne (proportionnellement
//! ou par axe, REQ-07) avec les commandes de la bibliothèque, comme un objet du catalogue.
//!
//! Les fiches des objets importés et leurs maillages décodés sont gardés dans des tables de la
//! session : fiches par identifiant d'article (UUID, unique), maillages par empreinte de leur
//! ressource. Elles sont remplies à l'import, à l'ouverture d'un document et après chaque
//! modification.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use plancraft_io::mesh::{self, MeshError, Model3};
use plancraft_model::{sha256_hex, Asset, ImportedItem, MaterialLicense, Project};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::library::{Item, Mounting, ObjectLayer};
use crate::project::{Document, Workspace};
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Registry};

/// Nombre maximal de triangles d'un modèle importé, par défaut (REQ-10).
pub const DEFAULT_MAX_MODEL_TRIANGLES: u64 = 200_000;
/// Préfixe des identifiants d'objets importés.
pub const PREFIX: &str = "imported-";
/// Sous-catégorie des objets importés.
pub const SUBCATEGORY: &str = "imported";
/// Type de média de la ressource normalisée.
pub const GLB_MEDIA_TYPE: &str = "model/gltf-binary";

/// Fiche d'un objet importé gardée par la session.
#[derive(Debug)]
pub struct Entry {
    pub item: &'static Item,
    pub name: String,
    pub asset_id: String,
    /// Contour vu de dessus à la taille naturelle, en mm.
    pub outline: Vec<[f64; 2]>,
}

static ITEMS: Mutex<BTreeMap<String, Arc<Entry>>> = Mutex::new(BTreeMap::new());
static MESHES: Mutex<BTreeMap<String, Arc<Model3>>> = Mutex::new(BTreeMap::new());

fn item_of(i: &ImportedItem) -> Item {
    Item {
        id: i.id.clone(),
        category: i.category.clone(),
        subcategory: SUBCATEGORY.into(),
        layer: ObjectLayer::Furniture,
        mounting: Mounting::Floor,
        size: i.size,
        elevation: 0.0,
        resizable: true,
        license: i.license.spdx.clone(),
        author: i.license.author.clone(),
        source: i.license.source_url.clone(),
    }
}

/// Inscrit les objets importés du projet dans la table de la session (fiche nouvelle ou
/// changée seulement).
pub fn register(p: &Project) {
    if p.imported_items.is_empty() {
        return;
    }
    let mut items = ITEMS.lock().unwrap_or_else(|e| e.into_inner());
    for i in &p.imported_items {
        let item = item_of(i);
        let same = items.get(&i.id).is_some_and(|e| {
            *e.item == item
                && e.name == i.name
                && e.asset_id == i.asset_id
                && e.outline == i.outline
        });
        if !same {
            items.insert(
                i.id.clone(),
                Arc::new(Entry {
                    // Une fiche par import ou changement : la fuite reste bornée.
                    item: Box::leak(Box::new(item)),
                    name: i.name.clone(),
                    asset_id: i.asset_id.clone(),
                    outline: i.outline.clone(),
                }),
            );
        }
    }
}

/// Inscrit les objets importés du document et décode leurs maillages absents de la table.
pub fn cache(d: &Document) {
    register(&d.project);
    for i in &d.project.imported_items {
        if mesh(&i.asset_id).is_some() {
            continue;
        }
        if let Some(bytes) = d.assets.get(&i.asset_id) {
            if let Ok(m) = mesh::read_gltf(bytes, &mut |_| None) {
                MESHES
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .insert(i.asset_id.clone(), Arc::new(m));
            }
        }
    }
}

/// Fiche de l'objet importé `id`, s'il est inscrit.
pub fn entry(id: &str) -> Option<Arc<Entry>> {
    if !id.starts_with(PREFIX) {
        return None;
    }
    ITEMS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(id)
        .cloned()
}

/// Maillage normalisé de la ressource `asset_id` (mètres, +y vertical), s'il est décodé.
pub fn mesh(asset_id: &str) -> Option<Arc<Model3>> {
    MESHES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(asset_id)
        .cloned()
}

/// Point du maillage échangé (mètres, +y vertical, +z vers l'avant) dans le repère du projet
/// (mm, +z vertical).
pub fn to_project(q: [f32; 3]) -> [f64; 3] {
    [
        f64::from(q[0]) * 1000.0,
        -f64::from(q[2]) * 1000.0,
        f64::from(q[1]) * 1000.0,
    ]
}

/// Point du repère du projet (mm, +z vertical) dans le maillage échangé.
pub fn from_project(q: [f64; 3]) -> [f32; 3] {
    [
        (q[0] / 1000.0) as f32,
        (q[2] / 1000.0) as f32,
        (-q[1] / 1000.0) as f32,
    ]
}

fn round(v: f64, step: f64) -> f64 {
    (v / step).round() * step
}

/// Enveloppe convexe (chaîne monotone), sens trigonométrique, sans point répété.
pub fn convex_hull(points: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut pts: Vec<[f64; 2]> = points.to_vec();
    pts.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    pts.dedup();
    if pts.len() < 3 {
        return pts;
    }
    let cross = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| {
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    };
    let mut hull: Vec<[f64; 2]> = Vec::with_capacity(pts.len() * 2);
    for pass in 0..2 {
        let start = hull.len();
        let iter: Box<dyn Iterator<Item = &[f64; 2]>> = if pass == 0 {
            Box::new(pts.iter())
        } else {
            Box::new(pts.iter().rev())
        };
        for &q in iter {
            while hull.len() >= start + 2
                && cross(hull[hull.len() - 2], hull[hull.len() - 1], q) <= 0.0
            {
                hull.pop();
            }
            hull.push(q);
        }
        hull.pop();
    }
    hull
}

/// Modèle normalisé : origine au centre de l'emprise en plan, au sol ; avec sa taille
/// naturelle (mm, arrondie au dixième) et son contour vu de dessus (REQ-08).
pub fn normalize(mut m: Model3) -> (Model3, [f64; 3], Vec<[f64; 2]>) {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    let mut flat: Vec<[f64; 2]> = Vec::new();
    for n in m.all_nodes() {
        for q in n.primitives.iter().flat_map(|p| &p.positions) {
            let r = to_project(*q);
            for k in 0..3 {
                lo[k] = lo[k].min(r[k]);
                hi[k] = hi[k].max(r[k]);
            }
            flat.push([r[0], r[1]]);
        }
    }
    let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, lo[2]];
    fn shift(n: &mut mesh::Node, c: [f64; 3]) {
        for p in &mut n.primitives {
            for q in &mut p.positions {
                let r = to_project(*q);
                *q = from_project([r[0] - c[0], r[1] - c[1], r[2] - c[2]]);
            }
        }
        for ch in &mut n.children {
            shift(ch, c);
        }
    }
    for n in &mut m.nodes {
        shift(n, c);
    }
    let size = [0, 1, 2].map(|k| round((hi[k] - lo[k]).max(1.0), 0.1));
    let outline = convex_hull(
        &flat
            .iter()
            .map(|q| [round(q[0] - c[0], 0.1), round(q[1] - c[1], 0.1)])
            .collect::<Vec<_>>(),
    );
    (m, size, outline)
}

/// Vignette SVG d'un objet importé : son contour vu de dessus, carré de 96 px.
pub fn thumbnail_svg(outline: &[[f64; 2]], size: [f64; 3]) -> String {
    let side = size[0].max(size[1]).max(1.0);
    let k = 80.0 / side;
    let pts: Vec<String> = outline
        .iter()
        .map(|q| format!("{:.1},{:.1}", 48.0 + q[0] * k, 48.0 - q[1] * k))
        .collect();
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 96 96\" width=\"96\" \
         height=\"96\"><polygon points=\"{}\" fill=\"#d9d4cb\" stroke=\"#55524d\" \
         stroke-width=\"1.5\"/></svg>",
        pts.join(" ")
    )
}

// --- import.model ----------------------------------------------------------------------------

/// Licence déclarée d'un modèle importé (INV-4).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LicenseInput {
    /// Identifiant SPDX d'une licence libre : `CC0-1.0` ou `CC-BY-*` (sans NC ni ND).
    pub spdx: String,
    /// Auteur (obligatoire).
    #[serde(default)]
    pub author: String,
    /// Adresse d'origine du modèle.
    #[serde(default)]
    pub source_url: String,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImportInput {
    /// Document visé.
    pub doc: String,
    /// Fichier de l'hôte : `.glb`, `.gltf` (tampons et textures voisins ou embarqués) ou `.obj`
    /// (fichier `.mtl` et textures voisins). Exactement une source parmi `path` et `asset_id`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Ressource `.glb` déjà chargée dans le document (rejeu, annulation d'une suppression).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset_id: Option<String>,
    /// Nom affiché dans la bibliothèque.
    pub name: String,
    /// Catégorie de la bibliothèque (`living`, `kitchen`, `bathroom`…).
    pub category: String,
    /// Licence du modèle : obligatoire (`license_required` sinon, REQ-09).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license: Option<LicenseInput>,
    /// Identifiant imposé (rejeu, annulation) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library_item_id: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ImportOutput {
    /// Identifiant de l'objet de bibliothèque, à passer à `library.place`.
    pub library_item_id: String,
    /// Taille naturelle : largeur, profondeur, hauteur, en mm.
    pub size_mm: [f64; 3],
    /// Nombre de triangles.
    pub triangles: u64,
    /// Ressource `.glb` normalisée du projet.
    pub asset_id: String,
}

fn invalid(command: &str, path: &str, detail: &str) -> CommandError {
    CommandError::new(crate::codes::INVALID_INPUT)
        .param("command", command.to_owned())
        .param("field", path.to_owned())
        .param("detail", detail.to_owned())
        .at(path.to_owned())
}

/// Chemin d'un fichier voisin de `path`, nom relatif sans remontée (`..`) ni racine.
fn sibling(path: &str, name: &str) -> Option<String> {
    let name = name.replace('\\', "/");
    let name = name.strip_prefix("./").unwrap_or(&name);
    if name.is_empty()
        || name.starts_with('/')
        || name.contains(':')
        || name.split('/').any(|s| s == "..")
    {
        return None;
    }
    let dir = match path.rfind(['/', '\\']) {
        Some(i) => &path[..=i],
        None => "",
    };
    Some(format!("{dir}{name}"))
}

/// Décode les URI échappées (`%20`) d'un nom de fichier voisin.
fn unescape(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Catégories connues de la bibliothèque.
pub fn categories() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for i in crate::library::catalog() {
        if !out.contains(&i.category) {
            out.push(i.category.clone());
        }
    }
    out
}

pub struct ImportModel;
impl CommandInfo for ImportModel {
    type Input = ImportInput;
    type Output = ImportOutput;
    const NAME: &'static str = "import.model";
    const SUMMARY_KEY: &'static str = "import-model-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "license_required",
        "model_too_complex",
        "unsupported_media_type",
        "invalid_model",
        "file_not_found",
        "io_error",
        "asset_not_found",
        "asset_too_large",
        "invalid_input",
    ];
    // Lecture et normalisation d'un grand maillage : servie en tâche.
    const LONG_RUNNING: bool = true;
}

impl Mutation<Workspace> for ImportModel {
    fn run(
        &self,
        input: ImportInput,
        ws: &mut Workspace,
    ) -> Result<Done<ImportOutput>, CommandError> {
        ws.progress(0, Self::SUMMARY_KEY)?;
        // Licence d'abord (REQ-09) : rien n'est lu sans elle.
        // Licence libre déclarée, comme les textures (S06.7/REQ-08) : objets de sources
        // publiques seulement (INV-4).
        let license = match &input.license {
            Some(l) if !l.spdx.trim().is_empty() && !l.author.trim().is_empty() => {
                if !crate::material::license_allowed(l.spdx.trim()) {
                    return Err(CommandError::new("license_required")
                        .param("spdx", l.spdx.clone())
                        .at("/license/spdx"));
                }
                MaterialLicense {
                    spdx: l.spdx.trim().to_owned(),
                    author: l.author.trim().to_owned(),
                    source_url: l.source_url.trim().to_owned(),
                }
            }
            _ => return Err(CommandError::new("license_required").at("/license")),
        };
        if input.name.trim().is_empty() {
            return Err(invalid(Self::NAME, "/name", "empty"));
        }
        if !categories().contains(&input.category) {
            return Err(invalid(Self::NAME, "/category", "unknown_category"));
        }
        if let Some(id) = &input.library_item_id {
            let ok = id
                .strip_prefix(PREFIX)
                .is_some_and(|u| uuid::Uuid::parse_str(u).is_ok());
            if !ok {
                return Err(invalid(Self::NAME, "/library_item_id", "imported_uuid"));
            }
        }
        let max_bytes = ws.max_asset_bytes;
        let max_triangles = ws.max_model_triangles;
        let d = ws.doc(&input.doc)?;
        let (model, at) = match (&input.path, &input.asset_id) {
            (Some(path), None) => {
                let env = ws.env();
                let bytes = env.read_file(path).map_err(|e| e.into_command_error())?;
                let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
                let mut resolve = |n: &str| {
                    let p = sibling(path, &unescape(n))?;
                    env.read_file(&p).ok()
                };
                let m = mesh::read(&bytes, name, &mut resolve);
                (m, "/path")
            }
            (None, Some(id)) => {
                let bytes = d.assets.get(id).cloned().ok_or_else(|| {
                    CommandError::new("asset_not_found")
                        .param("asset_id", id.clone())
                        .at("/asset_id")
                })?;
                (mesh::read(&bytes, "model.glb", &mut |_| None), "/asset_id")
            }
            _ => return Err(invalid(Self::NAME, "/path", "path_or_asset_id")),
        };
        let model = model.map_err(|e| match e {
            MeshError::Unsupported => CommandError::new("unsupported_media_type")
                .param("media_type", "application/octet-stream")
                .at(at),
            MeshError::Invalid(detail) => CommandError::new("invalid_model")
                .param("detail", detail)
                .at(at),
            MeshError::Missing(name) => CommandError::new("file_not_found")
                .param("path", name)
                .at(at),
        })?;
        ws.progress(50, Self::SUMMARY_KEY)?;
        let triangles = model.triangles() as u64;
        if triangles > max_triangles {
            return Err(CommandError::new("model_too_complex")
                .param("triangles", triangles)
                .param("max", max_triangles)
                .at(at));
        }
        let (model, size, outline) = normalize(model);
        let glb = Arc::new(mesh::write_glb(&model));
        if glb.len() as u64 > max_bytes {
            return Err(CommandError::new("asset_too_large")
                .param("size", glb.len() as u64)
                .param("max", max_bytes)
                .at(at));
        }
        let asset_id = sha256_hex(&glb);
        let id = match &input.library_item_id {
            Some(id) => id.clone(),
            None => format!("{PREFIX}{}", ws.new_id()),
        };
        let d = ws.doc_mut(&input.doc)?;
        if d.project.imported_items.iter().any(|i| i.id == id) {
            return Err(invalid(Self::NAME, "/library_item_id", "already_used"));
        }
        d.assets.entry(asset_id.clone()).or_insert(glb.clone());
        let known = d.project.assets.contains_key(&asset_id);
        d.project
            .assets
            .entry(asset_id.clone())
            .or_insert_with(|| Asset {
                media_type: GLB_MEDIA_TYPE.into(),
                size: glb.len() as u64,
                name: Some(format!("{}.glb", input.name.trim())),
            });
        d.project.imported_items.push(ImportedItem {
            id: id.clone(),
            name: input.name.trim().to_owned(),
            category: input.category.clone(),
            size,
            asset_id: asset_id.clone(),
            triangles,
            outline,
            license,
        });
        MESHES
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entry(asset_id.clone())
            .or_insert_with(|| Arc::new(model));
        register(&d.project);
        ws.progress(100, Self::SUMMARY_KEY)?;
        let delete = DeleteInput {
            doc: input.doc.clone(),
            library_item_id: id.clone(),
        };
        let mut inverse = Inverse::new(LibraryImportedDelete::NAME, delete);
        // Ressource ajoutée par l'import : elle repart avec lui.
        if !known {
            let remove = crate::file::RemoveInput {
                doc: input.doc.clone(),
                asset_id: asset_id.clone(),
            };
            inverse = Inverse::new(
                crate::room::CommandSequence::NAME,
                crate::room::SequenceInput {
                    doc: input.doc,
                    steps: vec![
                        inverse,
                        Inverse::new(crate::file::AssetRemove::NAME, remove),
                    ],
                },
            );
        }
        Ok(Done {
            output: ImportOutput {
                library_item_id: id.clone(),
                size_mm: size,
                triangles,
                asset_id,
            },
            inverse,
        })
    }

    /// Rejeu : la ressource normalisée (`asset_id`) au lieu du fichier, et l'identifiant
    /// attribué ; `history.jsonl` ne relit pas le fichier d'origine (S01.3).
    fn recorded_input(&self, input: &Value, output: &ImportOutput) -> Value {
        let mut v = input.clone();
        if let Some(obj) = v.as_object_mut() {
            obj.remove("path");
            obj.insert("asset_id".into(), output.asset_id.clone().into());
            obj.insert(
                "library_item_id".into(),
                output.library_item_id.clone().into(),
            );
        }
        v
    }
}

// --- library.imported.delete -----------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    pub doc: String,
    /// Objet importé retiré de la bibliothèque du projet.
    pub library_item_id: String,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct DeleteOutput {
    pub library_item_id: String,
}

/// `library.imported.delete` : retire un objet importé de la bibliothèque du projet (annulation
/// de `import.model`). Refusé tant qu'un objet posé l'utilise ; la ressource reste dans le
/// projet (annulation exacte).
pub struct LibraryImportedDelete;
impl CommandInfo for LibraryImportedDelete {
    type Input = DeleteInput;
    type Output = DeleteOutput;
    const NAME: &'static str = "library.imported.delete";
    const SUMMARY_KEY: &'static str = "library-imported-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "item_not_found", "item_in_use"];
}

impl Mutation<Workspace> for LibraryImportedDelete {
    fn run(
        &self,
        input: DeleteInput,
        ws: &mut Workspace,
    ) -> Result<Done<DeleteOutput>, CommandError> {
        let d = ws.doc_mut(&input.doc)?;
        let Some(at) = d
            .project
            .imported_items
            .iter()
            .position(|i| i.id == input.library_item_id)
        else {
            return Err(crate::library::item_not_found(
                &input.library_item_id,
                "/library_item_id",
            ));
        };
        let used = d
            .project
            .levels
            .iter()
            .flat_map(|l| &l.objects)
            .filter(|o| o.item_id == input.library_item_id)
            .count();
        if used > 0 {
            return Err(CommandError::new("item_in_use")
                .param("item_id", input.library_item_id.clone())
                .param("count", used as u64)
                .at("/library_item_id"));
        }
        let removed = d.project.imported_items.remove(at);
        Ok(Done {
            output: DeleteOutput {
                library_item_id: removed.id.clone(),
            },
            inverse: Inverse::new(
                ImportModel::NAME,
                ImportInput {
                    doc: input.doc,
                    path: None,
                    asset_id: Some(removed.asset_id),
                    name: removed.name,
                    category: removed.category,
                    license: Some(LicenseInput {
                        spdx: removed.license.spdx,
                        author: removed.license.author,
                        source_url: removed.license.source_url,
                    }),
                    library_item_id: Some(removed.id),
                },
            ),
        })
    }
}

pub fn register_commands(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(ImportModel)?;
    reg.register_mutation(LibraryImportedDelete)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enveloppe_convexe() {
        let h = convex_hull(&[[0.0, 0.0], [2.0, 0.0], [1.0, 1.0], [2.0, 2.0], [0.0, 2.0]]);
        assert_eq!(h, vec![[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]]);
    }

    #[test]
    fn fichier_voisin() {
        assert_eq!(
            sibling("/a/b/c.obj", "c.mtl").as_deref(),
            Some("/a/b/c.mtl")
        );
        assert_eq!(
            sibling("/a/b/c.obj", "tex/wood.png").as_deref(),
            Some("/a/b/tex/wood.png")
        );
        assert_eq!(sibling("/a/b/c.obj", "../secret"), None);
        assert_eq!(sibling("/a/b/c.obj", "/etc/passwd"), None);
        assert_eq!(unescape("bois%20clair.png"), "bois clair.png");
    }

    #[test]
    fn repere() {
        let q = [1.0f32, 2.0, -3.0];
        let r = to_project(q);
        assert_eq!(r, [1000.0, 3000.0, 2000.0]);
        assert_eq!(from_project(r), q);
    }
}
