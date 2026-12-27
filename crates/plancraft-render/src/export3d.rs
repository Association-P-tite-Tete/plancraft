//! Commandes `export.gltf` et `export.obj` (S12.5) : la scène 3D du projet écrite en glTF 2.0
//! binaire (.glb) ou en OBJ et MTL par [`plancraft_io::mesh`] ; `export.usdz` (S12.14) écrit la
//! même scène en USDZ par [`plancraft_io::usdz`], textures réduites pour tenir sous la taille
//! maximale.
//!
//! La scène est celle de la vue 3D ([`crate::model3d::scene_3d`]) sans le sol : murs, doublages,
//! menuiseries, planchers, garde-corps, escaliers, plafonds, sols finis, finitions, mobilier et
//! meubles de cuisine (REQ-03). Les nœuds sont rangés par niveau puis par catégorie, nommés
//! (REQ-04). Les longueurs sont en mètres, axe vertical +y (convention glTF, reprise pour l'OBJ,
//! REQ-05). Chaque matériau garde sa couleur, sa rugosité, son métal et sa texture (REQ-11) :
//! matériau de finition du projet (texture en ressource, plaquée à son motif), matériau de la
//! bibliothèque, ou matériaux d'origine d'un objet importé.

use std::collections::BTreeMap;

use plancraft_commands::imported;
use plancraft_commands::view3d::View3d;
use plancraft_commands::{CommandError, CommandInfo, Query, Workspace};
use plancraft_io::mesh::{self, Material, Model3, Node, Primitive, Texture};
use plancraft_io::usdz;
use plancraft_model::{Project, ProjectId, ViewPhase};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::model3d::{color, scene_3d, Look, Part};

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Export3dInput {
    /// Document visé.
    pub doc: String,
    /// Fichier écrit (`.glb` pour `export.gltf`, `.obj` pour `export.obj`).
    pub path: String,
    /// Niveaux exportés ; par défaut tous.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub levels: Option<Vec<ProjectId>>,
    /// Phase exportée (`existing`, `demolition`, `project`, `overlay`) ; par défaut tout le
    /// modèle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<ViewPhase>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ExportGltfOutput {
    pub path: String,
    /// Nœuds écrits (niveaux et catégories).
    pub nodes: usize,
    /// Taille du fichier, en octets.
    pub bytes: usize,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ExportObjOutput {
    pub path: String,
    /// Fichier de matériaux écrit à côté.
    pub mtl_path: String,
    /// Textures écrites à côté.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub textures: Vec<String>,
}

const ERRORS: &[&str] = &["doc_not_found", "level_not_found", "io_error"];

/// Rugosité par défaut d'un morceau sans matériau connu.
const ROUGHNESS: f32 = 0.9;
/// Côté par défaut d'un motif de texture, en mm.
const TEXTURE_SCALE_MM: f64 = 1000.0;

/// Matériau d'un morceau : clé (regroupement) et fiche.
pub(crate) struct Look3 {
    pub key: String,
    pub material: Material,
    /// Texture : clé et image.
    pub texture: Option<(String, Texture)>,
    /// Côté du motif en mm, pour une texture plaquée (finition).
    pub scale_mm: Option<f64>,
}

fn rgb(part: &Part) -> [f32; 4] {
    color(part)
}

pub(crate) type Assets = BTreeMap<String, std::sync::Arc<Vec<u8>>>;

fn texture(assets: &Assets, id: &str) -> Option<Texture> {
    let bytes = assets.get(id)?;
    let media = mesh::image_media_type(bytes)?;
    Some(Texture {
        name: String::new(),
        media_type: media.into(),
        // Les formats 3D ignorent l'orientation EXIF : pixels enregistrés à l'endroit (#626).
        bytes: plancraft_io::underlay::upright(bytes).into_owned(),
    })
}

pub(crate) fn look(p: &Project, assets: &Assets, part: &Part) -> Look3 {
    let base = |key: String, name: String, roughness: f32| Look3 {
        key,
        material: Material {
            name,
            base_color: rgb(part),
            roughness,
            metallic: 0.0,
            texture: None,
        },
        texture: None,
        scale_mm: None,
    };
    let material_id = match &part.look {
        Some(Look::Imported { asset_id, material }) => {
            if let Some(m) = imported::mesh(asset_id).and_then(|m| {
                let mat = m.materials.get(*material)?.clone();
                let tex = mat.texture.and_then(|t| m.textures.get(t).cloned());
                Some((mat, tex))
            }) {
                let (mut mat, tex) = m;
                mat.texture = None;
                return Look3 {
                    key: format!("imported:{asset_id}:{material}"),
                    material: mat,
                    texture: tex.map(|t| (format!("imported:{asset_id}:{}", t.name), t)),
                    scale_mm: None,
                };
            }
            None
        }
        Some(Look::Finish(id)) => Some(id.clone()),
        None => part.material.clone(),
    };
    let Some(id) = material_id else {
        let c = part.rgba.unwrap_or([0; 4]);
        return base(
            format!(
                "{}:{:02x}{:02x}{:02x}{:02x}",
                part.category, c[0], c[1], c[2], c[3]
            ),
            part.category.to_owned(),
            ROUGHNESS,
        );
    };
    if let Some(m) = p.materials.iter().find(|m| m.id == id) {
        let mut l = base(format!("material:{id}"), m.name.clone(), m.roughness as f32);
        if let Some(t) = m.texture_asset.as_deref().and_then(|a| texture(assets, a)) {
            let key = format!("asset:{}", m.texture_asset.as_deref().unwrap_or_default());
            l.texture = Some((key, t));
            l.scale_mm = Some(m.texture_scale_mm.unwrap_or(TEXTURE_SCALE_MM));
        }
        return l;
    }
    match plancraft_commands::walltype::material(&id) {
        Some(m) => base(format!("material:{id}"), m.id.clone(), m.roughness as f32),
        None => base(format!("material:{id}"), id.clone(), ROUGHNESS),
    }
}

/// Coordonnées de texture plaquées d'un morceau (finition texturée) : projection sur le plan
/// le plus proche de la normale du premier triangle qui touche chaque sommet, motif de
/// `scale_mm` de côté.
pub(crate) fn planar_uvs(part: &Part, scale_mm: f64) -> Vec<[f32; 2]> {
    let mut axis: Vec<Option<usize>> = vec![None; part.positions.len()];
    for t in &part.triangles {
        let [a, b, c] = t.map(|i| part.positions[i as usize]);
        let n = plancraft_geom::view3d::cross(
            plancraft_geom::view3d::sub(b, a),
            plancraft_geom::view3d::sub(c, a),
        );
        let k = (0..3)
            .max_by(|&i, &j| n[i].abs().total_cmp(&n[j].abs()))
            .unwrap_or(2);
        for i in t {
            axis[*i as usize].get_or_insert(k);
        }
    }
    part.positions
        .iter()
        .zip(axis)
        .map(|(q, k)| {
            let (u, v) = match k.unwrap_or(2) {
                0 => (q[1], q[2]),
                1 => (q[0], q[2]),
                _ => (q[0], q[1]),
            };
            [(u / scale_mm) as f32, (-v / scale_mm) as f32]
        })
        .collect()
}

/// Maillage échangé de la scène 3D du document (REQ-03, REQ-04, REQ-05, REQ-11).
pub fn model(ws: &Workspace, input: &Export3dInput) -> Result<Model3, CommandError> {
    let d = ws.doc(&input.doc)?;
    if let Some(ids) = &input.levels {
        for (i, id) in ids.iter().enumerate() {
            if !d.project.levels.iter().any(|l| l.id == *id) {
                return Err(CommandError::new("level_not_found")
                    .param("level_id", id.to_string())
                    .at(format!("/levels/{i}")));
            }
        }
    }
    imported::cache(d);
    let p = plancraft_commands::phase::visible_project(&d.project, input.phase);
    let view = View3d {
        visible_levels: input.levels.clone(),
        ..View3d::default()
    };
    let scene = scene_3d(&p, &view);
    let mut out = Model3::default();
    let mut materials: BTreeMap<String, usize> = BTreeMap::new();
    let mut textures: BTreeMap<String, usize> = BTreeMap::new();
    for level in &p.levels {
        let mut categories: Vec<Node> = Vec::new();
        // Primitive de chaque (catégorie, matériau).
        let mut slots: BTreeMap<(usize, usize), usize> = BTreeMap::new();
        for part in scene
            .parts
            .iter()
            .filter(|x| x.level_id == level.id && x.category != "ground" && !x.is_empty())
        {
            let l = look(&p, &d.assets, part);
            let mi = match materials.get(&l.key) {
                Some(i) => *i,
                None => {
                    let mut m = l.material.clone();
                    if let Some((tk, t)) = &l.texture {
                        let ti = *textures.entry(tk.clone()).or_insert_with(|| {
                            let ext = if t.media_type == "image/png" {
                                "png"
                            } else {
                                "jpg"
                            };
                            out.textures.push(Texture {
                                name: format!("texture-{}.{ext}", out.textures.len() + 1),
                                ..t.clone()
                            });
                            out.textures.len() - 1
                        });
                        m.texture = Some(ti);
                    }
                    out.materials.push(m);
                    materials.insert(l.key.clone(), out.materials.len() - 1);
                    out.materials.len() - 1
                }
            };
            let ci = match categories.iter().position(|n| n.name == part.category) {
                Some(i) => i,
                None => {
                    categories.push(Node {
                        name: part.category.to_owned(),
                        ..Node::default()
                    });
                    categories.len() - 1
                }
            };
            let pi = *slots.entry((ci, mi)).or_insert_with(|| {
                categories[ci].primitives.push(Primitive {
                    material: mi,
                    ..Primitive::default()
                });
                categories[ci].primitives.len() - 1
            });
            let textured = out.materials[mi].texture.is_some();
            let uvs = if !textured {
                Vec::new()
            } else if part.uvs.len() == part.positions.len() {
                // Motif d'une finition : v monte le long de la face, l'image se lit vers le bas
                // et garde ses proportions. Objet importé : coordonnées déjà dans l'image.
                match (&part.texture, &l.texture) {
                    (Some(_), Some((_, t))) => {
                        let k = crate::textures::aspect(&t.bytes).unwrap_or(1.0);
                        part.uvs.iter().map(|[u, v]| [*u, -v * k]).collect()
                    }
                    _ => part.uvs.clone(),
                }
            } else {
                planar_uvs(part, l.scale_mm.unwrap_or(TEXTURE_SCALE_MM))
            };
            let prim = &mut categories[ci].primitives[pi];
            let base = prim.positions.len() as u32;
            // Une primitive texturée a des coordonnées pour chaque sommet.
            if textured && prim.uvs.len() != prim.positions.len() {
                prim.uvs.resize(prim.positions.len(), [0.0, 0.0]);
            }
            prim.positions
                .extend(part.positions.iter().map(|q| imported::from_project(*q)));
            if textured {
                prim.uvs.extend(uvs);
            }
            prim.indices
                .extend(part.triangles.iter().flat_map(|t| t.map(|i| base + i)));
        }
        if categories.is_empty() {
            continue;
        }
        out.nodes.push(Node {
            name: if level.name.trim().is_empty() {
                level.id.to_string()
            } else {
                level.name.clone()
            },
            primitives: Vec::new(),
            children: categories,
        });
    }
    Ok(out)
}

/// `export.gltf` (REQ-01, REQ-03 à REQ-05, REQ-11).
pub struct ExportGltf;
impl CommandInfo for ExportGltf {
    type Input = Export3dInput;
    type Output = ExportGltfOutput;
    const NAME: &'static str = "export.gltf";
    const SUMMARY_KEY: &'static str = "export-gltf-summary";
    const ERRORS: &'static [&'static str] = ERRORS;
    const LONG_RUNNING: bool = true;
}

impl Query<Workspace> for ExportGltf {
    fn run(&self, input: Export3dInput, ws: &Workspace) -> Result<ExportGltfOutput, CommandError> {
        ws.progress(0, Self::SUMMARY_KEY)?;
        let m = model(ws, &input)?;
        ws.progress(60, Self::SUMMARY_KEY)?;
        let bytes = mesh::write_glb(&m);
        ws.env()
            .write_file_atomic(&input.path, &bytes)
            .map_err(|e| e.into_command_error())?;
        ws.progress(100, Self::SUMMARY_KEY)?;
        Ok(ExportGltfOutput {
            path: input.path,
            nodes: m.all_nodes().len(),
            bytes: bytes.len(),
        })
    }
}

/// Chemin du fichier de matériaux d'un `.obj` : même nom, extension `.mtl`.
pub fn mtl_path(path: &str) -> String {
    let cut = path.rfind(['/', '\\']).map_or(0, |i| i + 1);
    match path[cut..].rfind('.') {
        Some(dot) if dot > 0 => format!("{}.mtl", &path[..cut + dot]),
        _ => format!("{path}.mtl"),
    }
}

fn sibling(path: &str, name: &str) -> String {
    match path.rfind(['/', '\\']) {
        Some(i) => format!("{}{name}", &path[..=i]),
        None => name.to_owned(),
    }
}

/// `export.obj` (REQ-02, REQ-03, REQ-05) : OBJ, MTL et textures côte à côte.
pub struct ExportObj;
impl CommandInfo for ExportObj {
    type Input = Export3dInput;
    type Output = ExportObjOutput;
    const NAME: &'static str = "export.obj";
    const SUMMARY_KEY: &'static str = "export-obj-summary";
    const ERRORS: &'static [&'static str] = ERRORS;
    const LONG_RUNNING: bool = true;
}

impl Query<Workspace> for ExportObj {
    fn run(&self, input: Export3dInput, ws: &Workspace) -> Result<ExportObjOutput, CommandError> {
        ws.progress(0, Self::SUMMARY_KEY)?;
        let m = model(ws, &input)?;
        ws.progress(60, Self::SUMMARY_KEY)?;
        let mtl = mtl_path(&input.path);
        let mtl_name = mtl.rsplit(['/', '\\']).next().unwrap_or(&mtl).to_owned();
        let (obj_text, mtl_text) = mesh::write_obj(&m, &mtl_name);
        let env = ws.env();
        let mut textures = Vec::new();
        for t in &m.textures {
            let path = sibling(&input.path, &t.name);
            env.write_file_atomic(&path, &t.bytes)
                .map_err(|e| e.into_command_error())?;
            textures.push(path);
        }
        env.write_file_atomic(&mtl, mtl_text.as_bytes())
            .map_err(|e| e.into_command_error())?;
        env.write_file_atomic(&input.path, obj_text.as_bytes())
            .map_err(|e| e.into_command_error())?;
        ws.progress(100, Self::SUMMARY_KEY)?;
        Ok(ExportObjOutput {
            path: input.path,
            mtl_path: mtl,
            textures,
        })
    }
}

/// Taille maximale par défaut d'un USDZ, en octets (25 Mo).
pub const USDZ_MAX_BYTES: usize = 25_000_000;

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExportUsdzInput {
    /// Document visé.
    pub doc: String,
    /// Fichier écrit (`.usdz`).
    pub path: String,
    /// Échelle de maquette : 1 (défaut) pour la grandeur réelle, 50 pour le 1:50.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<f64>,
    /// Taille maximale du fichier en octets (25 Mo par défaut) ; les textures sont réduites
    /// pour tenir dessous.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_bytes: Option<usize>,
    /// Niveaux exportés ; par défaut tous.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub levels: Option<Vec<ProjectId>>,
    /// Phase exportée ; par défaut tout le modèle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<ViewPhase>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ExportUsdzOutput {
    pub path: String,
    /// Taille du fichier, en octets.
    pub bytes: usize,
    /// Nombre de réductions de moitié des textures faites pour tenir sous `max_bytes`.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub texture_reductions: usize,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// `export.usdz` (S12.14) : la scène de `export.gltf` en USDZ, pour la réalité augmentée.
pub struct ExportUsdz;
impl CommandInfo for ExportUsdz {
    type Input = ExportUsdzInput;
    type Output = ExportUsdzOutput;
    const NAME: &'static str = "export.usdz";
    const SUMMARY_KEY: &'static str = "export-usdz-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "level_not_found",
        "invalid_input",
        "export_too_large",
        "io_error",
    ];
    const LONG_RUNNING: bool = true;
}

impl Query<Workspace> for ExportUsdz {
    fn run(
        &self,
        input: ExportUsdzInput,
        ws: &Workspace,
    ) -> Result<ExportUsdzOutput, CommandError> {
        ws.progress(0, Self::SUMMARY_KEY)?;
        let scale = input.scale.unwrap_or(1.0);
        if !(scale.is_finite() && scale > 0.0) {
            return Err(CommandError::new("invalid_input")
                .param("reason", "scale")
                .at("/scale"));
        }
        let max = input.max_bytes.unwrap_or(USDZ_MAX_BYTES);
        let m = model(
            ws,
            &Export3dInput {
                doc: input.doc.clone(),
                path: input.path.clone(),
                levels: input.levels.clone(),
                phase: input.phase,
            },
        )?;
        ws.progress(50, Self::SUMMARY_KEY)?;
        let name = ws.doc(&input.doc)?.project.name.clone();
        let io = |e: std::io::Error| {
            CommandError::new("io_error")
                .param("path", input.path.clone())
                .param("detail", e.to_string())
        };
        let (bytes, reductions) = match usdz::fit(m, &name, scale, max).map_err(io)? {
            Ok(v) => v,
            Err(size) => {
                return Err(CommandError::new("export_too_large")
                    .param("bytes", size)
                    .param("max_bytes", max)
                    .at("/max_bytes"))
            }
        };
        ws.progress(90, Self::SUMMARY_KEY)?;
        ws.env()
            .write_file_atomic(&input.path, &bytes)
            .map_err(|e| e.into_command_error())?;
        ws.progress(100, Self::SUMMARY_KEY)?;
        Ok(ExportUsdzOutput {
            path: input.path,
            bytes: bytes.len(),
            texture_reductions: reductions,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chemin_mtl() {
        assert_eq!(mtl_path("/a/maison.obj"), "/a/maison.mtl");
        assert_eq!(mtl_path("/a.b/maison"), "/a.b/maison.mtl");
        assert_eq!(mtl_path("maison.OBJ"), "maison.mtl");
    }
}
