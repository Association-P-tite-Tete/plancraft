//! Types de murs multicouches (S03.2) : `walltype.list`, `walltype.create`, `walltype.update`,
//! `walltype.delete`, `wall.set_type`.
//!
//! Un type est une liste ordonnée de couches, de l'extérieur vers l'intérieur ; l'extérieur est à
//! droite du sens du tracé. Son épaisseur est la somme des couches ; les murs du type la suivent.
//! Bibliothèque du pays et liste des matériaux en données (`data/`), pas en code.

use std::sync::OnceLock;

use plancraft_model::{CoreReference, Project, ProjectId, WallAlignment, WallLayer, WallType};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::file::Nothing;
use crate::project::Workspace;
use crate::{codes, CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

/// Matériau de couche.
#[derive(Debug, Clone, Deserialize)]
pub struct Material {
    pub id: String,
    pub name: String,
    /// Famille de hachure en plan (`masonry`, `concrete`, `insulation`, `wood`) ou aucune.
    pub hatch: Option<String>,
    /// Couleur de base dans la vue 3D (S06.2), `#rrggbb`.
    #[serde(default)]
    pub color: Option<String>,
    /// Famille du panneau Matériaux (S06.7).
    #[serde(default)]
    pub family: String,
    /// Rugosité, de 0 (brillant) à 1 (mat).
    #[serde(default = "default_roughness")]
    pub roughness: f64,
    /// Texture de `assets/textures` (S06.9) et côté de son motif.
    #[serde(default)]
    pub texture: Option<BuiltinTexture>,
}

/// Texture d'un matériau fourni (S06.9).
#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
pub struct BuiltinTexture {
    pub id: String,
    pub side_mm: f64,
}

fn default_roughness() -> f64 {
    0.9
}

#[derive(Deserialize)]
struct MaterialsFile {
    materials: Vec<Material>,
}

#[derive(Deserialize)]
struct LibraryFile {
    types: Vec<WallType>,
}

/// Matériaux disponibles pour les couches (`data/materials.json`).
pub fn materials() -> &'static [Material] {
    static M: OnceLock<Vec<Material>> = OnceLock::new();
    M.get_or_init(|| {
        let f: MaterialsFile = serde_json::from_str(include_str!("../../../data/materials.json"))
            .expect("data/materials.json valide");
        f.materials
    })
}

/// Matériau `id`.
pub fn material(id: &str) -> Option<&'static Material> {
    materials().iter().find(|m| m.id == id)
}

/// Bibliothèque de types de murs d'un pays (`data/walltypes/<pays>.json`) ; la française pour
/// les pays sans bibliothèque propre.
pub fn library(country: &str) -> Vec<WallType> {
    static FR: OnceLock<Vec<WallType>> = OnceLock::new();
    let _ = country;
    FR.get_or_init(|| {
        let f: LibraryFile = serde_json::from_str(include_str!("../../../data/walltypes/fr.json"))
            .expect("data/walltypes/fr.json valide");
        f.types
    })
    .clone()
}

fn walltype_not_found(id: ProjectId, path: &str) -> CommandError {
    CommandError::new("walltype_not_found")
        .param("walltype_id", id.to_string())
        .at(path)
}

fn invalid(command: &str, field: &str) -> CommandError {
    CommandError::new(codes::INVALID_INPUT)
        .param("command", command.to_owned())
        .param("field", field.to_owned())
        .at(field)
}

fn check_layers(layers: &[WallLayer]) -> Result<(), CommandError> {
    for (i, l) in layers.iter().enumerate() {
        if material(&l.material_id).is_none() {
            return Err(CommandError::new("material_not_found")
                .param("material_id", l.material_id.clone())
                .at(format!("/layers/{i}/material_id")));
        }
    }
    Ok(())
}

/// Épaisseur des murs du type `id` remise à celle du type ; nombre de murs touchés (REQ-07).
fn cascade(p: &mut Project, id: ProjectId) -> u64 {
    let Some(t) = p
        .wall_types
        .iter()
        .find(|t| t.id == id)
        .map(WallType::thickness)
    else {
        return 0;
    };
    let mut n = 0;
    for w in p
        .levels
        .iter_mut()
        .flat_map(|l| l.walls.iter_mut())
        .filter(|w| w.walltype_id == Some(id))
    {
        w.thickness = t;
        n += 1;
    }
    n
}

// --- walltype.list ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DocInput {
    /// Document visé.
    pub doc: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedType {
    pub walltype_id: ProjectId,
    pub name: String,
    /// Clé de traduction du nom (types de la bibliothèque).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name_key: Option<String>,
    /// Épaisseur totale en mm.
    pub thickness: f64,
    pub layers: Vec<WallLayer>,
    /// Nombre de murs de ce type.
    pub walls: u64,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    pub types: Vec<ListedType>,
}

pub struct WallTypeList;
impl CommandInfo for WallTypeList {
    type Input = DocInput;
    type Output = ListOutput;
    const NAME: &'static str = "walltype.list";
    const SUMMARY_KEY: &'static str = "walltype-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}

impl Query<Workspace> for WallTypeList {
    fn run(&self, input: DocInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let count = |id: ProjectId| {
            p.levels
                .iter()
                .flat_map(|l| &l.walls)
                .filter(|w| w.walltype_id == Some(id))
                .count() as u64
        };
        Ok(ListOutput {
            types: p
                .wall_types
                .iter()
                .map(|t| ListedType {
                    walltype_id: t.id,
                    name: t.name.clone(),
                    name_key: t.name_key.clone(),
                    thickness: t.thickness(),
                    layers: t.layers.clone(),
                    walls: count(t.id),
                })
                .collect(),
        })
    }
}

// --- walltype.create -------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateInput {
    /// Document visé.
    pub doc: String,
    #[schemars(length(min = 1))]
    pub name: String,
    /// Couches de l'extérieur vers l'intérieur.
    #[schemars(length(min = 1))]
    pub layers: Vec<WallLayer>,
    /// Clé de traduction du nom (annulation de la suppression d'un type de la bibliothèque).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_key: Option<String>,
    /// Identifiant imposé (rejeu, annulation) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub walltype_id: Option<ProjectId>,
    /// Rang dans la liste des types (annulation) ; par défaut à la fin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<usize>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct TypeOutput {
    pub walltype_id: ProjectId,
    /// Épaisseur totale en mm.
    pub thickness: f64,
}

pub struct WallTypeCreate;
impl CommandInfo for WallTypeCreate {
    type Input = CreateInput;
    type Output = TypeOutput;
    const NAME: &'static str = "walltype.create";
    const SUMMARY_KEY: &'static str = "walltype-create-summary";
    const ERRORS: &'static [&'static str] =
        &["doc_not_found", "invalid_input", "material_not_found"];
}

impl Mutation<Workspace> for WallTypeCreate {
    fn run(
        &self,
        input: CreateInput,
        ws: &mut Workspace,
    ) -> Result<Done<TypeOutput>, CommandError> {
        check_layers(&input.layers)?;
        let fresh = ws.new_id();
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let id = input.walltype_id.unwrap_or(fresh);
        if p.wall_types.iter().any(|t| t.id == id) {
            return Err(invalid(Self::NAME, "/walltype_id"));
        }
        let t = WallType {
            id,
            name: input.name,
            name_key: input.name_key,
            layers: input.layers,
        };
        let thickness = t.thickness();
        let at = input.index.unwrap_or(usize::MAX).min(p.wall_types.len());
        p.wall_types.insert(at, t);
        Ok(Done {
            output: TypeOutput {
                walltype_id: id,
                thickness,
            },
            inverse: Inverse::new(
                WallTypeDelete::NAME,
                DeleteInput {
                    doc: input.doc,
                    walltype_id: id,
                },
            ),
        })
    }

    fn recorded_input(&self, input: &Value, output: &TypeOutput) -> Value {
        let mut v = input.clone();
        v["walltype_id"] = Value::String(output.walltype_id.to_string());
        v
    }
}

// --- walltype.update -------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateInput {
    /// Document visé.
    pub doc: String,
    pub walltype_id: ProjectId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub name: Option<String>,
    /// Nouvelles couches, de l'extérieur vers l'intérieur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub layers: Option<Vec<WallLayer>>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct UpdateOutput {
    pub walltype_id: ProjectId,
    pub thickness: f64,
    /// Murs du type mis à la nouvelle épaisseur.
    pub walls_updated: u64,
}

pub struct WallTypeUpdate;
impl CommandInfo for WallTypeUpdate {
    type Input = UpdateInput;
    type Output = UpdateOutput;
    const NAME: &'static str = "walltype.update";
    const SUMMARY_KEY: &'static str = "walltype-update-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "walltype_not_found",
        "invalid_input",
        "material_not_found",
    ];
}

impl Mutation<Workspace> for WallTypeUpdate {
    fn run(
        &self,
        input: UpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<UpdateOutput>, CommandError> {
        if let Some(layers) = &input.layers {
            check_layers(layers)?;
        }
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let t = p
            .wall_types
            .iter_mut()
            .find(|t| t.id == input.walltype_id)
            .ok_or_else(|| walltype_not_found(input.walltype_id, "/walltype_id"))?;
        let before = t.clone();
        if let Some(n) = input.name.clone() {
            t.name = n;
            // Nom changé par l'utilisateur : il n'est plus traduit.
            t.name_key = None;
        }
        if let Some(l) = input.layers.clone() {
            t.layers = l;
        }
        let thickness = t.thickness();
        let walls_updated = cascade(p, input.walltype_id);
        Ok(Done {
            output: UpdateOutput {
                walltype_id: input.walltype_id,
                thickness,
                walls_updated,
            },
            inverse: Inverse::new(
                WallTypeRestore::NAME,
                RestoreInput {
                    doc: input.doc,
                    walltype: before,
                },
            ),
        })
    }
}

/// Remet un type tel quel (annulation de `walltype.update`, clé de traduction comprise).
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    pub doc: String,
    pub walltype: WallType,
}

pub struct WallTypeRestore;
impl CommandInfo for WallTypeRestore {
    type Input = RestoreInput;
    type Output = UpdateOutput;
    const NAME: &'static str = "walltype.restore";
    const SUMMARY_KEY: &'static str = "walltype-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "walltype_not_found"];
}

impl Mutation<Workspace> for WallTypeRestore {
    fn run(
        &self,
        input: RestoreInput,
        ws: &mut Workspace,
    ) -> Result<Done<UpdateOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let id = input.walltype.id;
        let t = p
            .wall_types
            .iter_mut()
            .find(|t| t.id == id)
            .ok_or_else(|| walltype_not_found(id, "/walltype/id"))?;
        let before = std::mem::replace(t, input.walltype);
        let thickness = t.thickness();
        let walls_updated = cascade(p, id);
        Ok(Done {
            output: UpdateOutput {
                walltype_id: id,
                thickness,
                walls_updated,
            },
            inverse: Inverse::new(
                Self::NAME,
                RestoreInput {
                    doc: input.doc,
                    walltype: before,
                },
            ),
        })
    }
}

// --- walltype.delete -------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    /// Document visé.
    pub doc: String,
    pub walltype_id: ProjectId,
}

pub struct WallTypeDelete;
impl CommandInfo for WallTypeDelete {
    type Input = DeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "walltype.delete";
    const SUMMARY_KEY: &'static str = "walltype-delete-summary";
    const ERRORS: &'static [&'static str] =
        &["doc_not_found", "walltype_not_found", "walltype_in_use"];
}

impl Mutation<Workspace> for WallTypeDelete {
    fn run(&self, input: DeleteInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let i = p
            .wall_types
            .iter()
            .position(|t| t.id == input.walltype_id)
            .ok_or_else(|| walltype_not_found(input.walltype_id, "/walltype_id"))?;
        let used = p
            .levels
            .iter()
            .flat_map(|l| &l.walls)
            .filter(|w| w.walltype_id == Some(input.walltype_id))
            .count();
        if used > 0 {
            return Err(CommandError::new("walltype_in_use")
                .param("name", p.wall_types[i].name.clone())
                .param("walls", used as u64)
                .at("/walltype_id"));
        }
        let t = p.wall_types.remove(i);
        Ok(Done {
            output: Nothing {},
            inverse: Inverse::new(
                WallTypeCreate::NAME,
                CreateInput {
                    doc: input.doc,
                    name: t.name,
                    layers: t.layers,
                    name_key: t.name_key,
                    walltype_id: Some(t.id),
                    index: Some(i),
                },
            ),
        })
    }
}

// --- wall.set_type ---------------------------------------------------------------------------

/// État de type d'un mur (annulation de `wall.set_type`).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WallTypeState {
    pub wall_id: ProjectId,
    pub walltype_id: Option<ProjectId>,
    pub reference: Option<CoreReference>,
    pub thickness: f64,
    pub alignment: WallAlignment,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetTypeInput {
    /// Document visé.
    pub doc: String,
    /// Murs visés.
    #[serde(default)]
    pub wall_ids: Vec<ProjectId>,
    /// Type à appliquer ; `null` rend les murs simples (épaisseur gardée).
    #[serde(default)]
    pub walltype_id: Option<ProjectId>,
    /// Ligne de référence sur la partie porteuse du type ; sans elle, l'alignement du mur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<CoreReference>,
    /// États à remettre tels quels (annulation) ; remplace les autres champs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restore: Option<Vec<WallTypeState>>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SetTypeOutput {
    /// Murs modifiés.
    pub count: u64,
}

pub struct WallSetType;
impl CommandInfo for WallSetType {
    type Input = SetTypeInput;
    type Output = SetTypeOutput;
    const NAME: &'static str = "wall.set_type";
    const SUMMARY_KEY: &'static str = "wall-set-type-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "wall_not_found",
        "walltype_not_found",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for WallSetType {
    fn run(
        &self,
        input: SetTypeInput,
        ws: &mut Workspace,
    ) -> Result<Done<SetTypeOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let find = |p: &Project, id: ProjectId| {
            p.levels
                .iter()
                .enumerate()
                .find_map(|(li, l)| l.walls.iter().position(|w| w.id == id).map(|wi| (li, wi)))
        };
        let targets: Vec<WallTypeState> = match input.restore {
            Some(states) => states,
            None => {
                if input.wall_ids.is_empty() {
                    return Err(invalid(Self::NAME, "/wall_ids"));
                }
                let thickness = match input.walltype_id {
                    Some(id) => Some(
                        p.wall_types
                            .iter()
                            .find(|t| t.id == id)
                            .ok_or_else(|| walltype_not_found(id, "/walltype_id"))?
                            .thickness(),
                    ),
                    None => None,
                };
                let mut v = Vec::new();
                for (i, id) in input.wall_ids.iter().enumerate() {
                    let (li, wi) = find(p, *id).ok_or_else(|| {
                        CommandError::new("wall_not_found")
                            .param("wall_id", id.to_string())
                            .at(format!("/wall_ids/{i}"))
                    })?;
                    let w = &p.levels[li].walls[wi];
                    v.push(WallTypeState {
                        wall_id: *id,
                        walltype_id: input.walltype_id,
                        reference: input.walltype_id.and(input.reference),
                        thickness: thickness.unwrap_or(w.thickness),
                        alignment: w.alignment,
                    });
                }
                v
            }
        };
        let mut previous = Vec::new();
        for (i, s) in targets.iter().enumerate() {
            let (li, wi) = find(p, s.wall_id).ok_or_else(|| {
                CommandError::new("wall_not_found")
                    .param("wall_id", s.wall_id.to_string())
                    .at(format!("/restore/{i}/wall_id"))
            })?;
            let w = &p.levels[li].walls[wi];
            previous.push(WallTypeState {
                wall_id: w.id,
                walltype_id: w.walltype_id,
                reference: w.reference,
                thickness: w.thickness,
                alignment: w.alignment,
            });
        }
        for s in &targets {
            let (li, wi) = find(p, s.wall_id).expect("mur vérifié");
            let w = &mut p.levels[li].walls[wi];
            w.walltype_id = s.walltype_id;
            w.reference = s.reference;
            w.thickness = s.thickness;
            w.alignment = s.alignment;
        }
        Ok(Done {
            output: SetTypeOutput {
                count: targets.len() as u64,
            },
            inverse: Inverse::new(
                Self::NAME,
                SetTypeInput {
                    doc: input.doc,
                    wall_ids: Vec::new(),
                    walltype_id: None,
                    reference: None,
                    restore: Some(previous),
                },
            ),
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(WallTypeList)?;
    reg.register_mutation(WallTypeCreate)?;
    reg.register_mutation(WallTypeUpdate)?;
    reg.register_mutation(WallTypeRestore)?;
    reg.register_mutation(WallTypeDelete)?;
    reg.register_mutation(WallSetType)
}
