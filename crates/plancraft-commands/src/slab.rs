//! Planchers et types de planchers (S04.1) : `slab.create`, `slab.update`, `slab.delete`,
//! `slab.restore`, `slab.list`, `floortype.list`, `floortype.create`, `floortype.delete`.
//!
//! Chaque niveau a un plancher **de niveau** qui couvre l'emprise extérieure de ses murs (REQ-01).
//! Un plancher peut aussi suivre une pièce (REQ-02) ou un contour saisi (REQ-03). Les contours
//! liés (niveau, pièce) sont recalculés avec les pièces, dans la même opération d'historique que
//! la commande qui a changé les murs ([`sync_level`], appelé par `room::after_mutation`).
//!
//! Le dessus d'un plancher est à l'altitude du niveau plus son décalage (REQ-06) : c'est le sol
//! fini des pièces qu'il porte (REQ-07). Un type de plancher décrit ses couches du dessus vers le
//! dessous, avec le même modèle de couche que les murs (REQ-04).

use std::sync::OnceLock;

use plancraft_geom::rooms::{overlap_area, region_area};
use plancraft_geom::slabs::{footprint, is_simple, neighbours, ring_region};
use plancraft_model::{FloorType, Layer, Level, Project, ProjectId, Slab, SlabBasis, WallType};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::file::Nothing;
use crate::project::Workspace;
use crate::wall::{invalid, level_not_found};
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

/// Écart de sol fini en dessous duquel deux pièces sont de plain-pied, en mm.
const STEP_TOLERANCE: f64 = 0.5;

#[derive(Deserialize)]
struct LibraryFile {
    types: Vec<FloorType>,
}

/// Bibliothèque de types de planchers d'un pays (`data/floortypes/<pays>.json`) ; la française
/// pour les pays sans bibliothèque propre.
pub fn library(country: &str) -> Vec<FloorType> {
    static FR: OnceLock<Vec<FloorType>> = OnceLock::new();
    let _ = country;
    FR.get_or_init(|| {
        let f: LibraryFile = serde_json::from_str(include_str!("../../../data/floortypes/fr.json"))
            .expect("data/floortypes/fr.json valide");
        f.types
    })
    .clone()
}

fn slab_not_found(id: ProjectId) -> CommandError {
    CommandError::new("slab_not_found")
        .param("slab_id", id.to_string())
        .at("/slab_id")
}

fn floortype_not_found(id: ProjectId) -> CommandError {
    CommandError::new("floortype_not_found")
        .param("floortype_id", id.to_string())
        .at("/floortype_id")
}

fn invalid_polygon() -> CommandError {
    CommandError::new("invalid_polygon").at("/polygon")
}

fn check_layers(layers: &[Layer]) -> Result<(), CommandError> {
    for (i, l) in layers.iter().enumerate() {
        if crate::walltype::material(&l.material_id).is_none() {
            return Err(CommandError::new("material_not_found")
                .param("material_id", l.material_id.clone())
                .at(format!("/layers/{i}/material_id")));
        }
    }
    Ok(())
}

fn check_floortype(p: &Project, id: Option<ProjectId>) -> Result<(), CommandError> {
    match id {
        Some(id) if !p.floor_types.iter().any(|t| t.id == id) => Err(floortype_not_found(id)),
        _ => Ok(()),
    }
}

/// Niveau et rang du plancher `id`.
fn find(p: &Project, id: ProjectId) -> Option<(usize, usize)> {
    p.levels
        .iter()
        .enumerate()
        .find_map(|(li, l)| l.slabs.iter().position(|s| s.id == id).map(|si| (li, si)))
}

fn restore_inverse(doc: String, level: &Level) -> Inverse {
    Inverse::new(
        SlabRestore::NAME,
        RestoreInput {
            doc,
            level_id: level.id,
            slabs: level.slabs.clone(),
        },
    )
}

/// Recalcule les contours liés d'un niveau : emprise des murs pour le plancher du niveau, contour
/// de la pièce pour un plancher de pièce ; un plancher dont la pièce a disparu garde son dernier
/// contour et devient libre.
pub fn sync_level(level: &mut Level, types: &[WallType]) {
    let mut fp = None;
    for i in 0..level.slabs.len() {
        match level.slabs[i].basis {
            SlabBasis::Level => {
                let polygon = fp
                    .get_or_insert_with(|| footprint(&level.walls, types))
                    .clone();
                level.slabs[i].polygon = polygon;
            }
            SlabBasis::Room { room_id } => match level.rooms.iter().find(|r| r.id == room_id) {
                Some(r) => level.slabs[i].polygon = r.polygon.clone(),
                None => level.slabs[i].basis = SlabBasis::Free,
            },
            SlabBasis::Free => {}
        }
    }
}

/// Altitude du sol fini d'une pièce (REQ-07) : dessus de son plancher de pièce, sinon du plancher
/// libre qui la couvre le plus (au moins la moitié), sinon du plancher du niveau, sinon altitude
/// du niveau.
pub fn finished_floor(level: &Level, room_id: ProjectId) -> Option<f64> {
    let room = level.rooms.iter().find(|r| r.id == room_id)?;
    if let Some(s) = level
        .slabs
        .iter()
        .find(|s| s.basis == SlabBasis::Room { room_id })
    {
        return Some(s.top(level));
    }
    let area = region_area(&room.polygon);
    let free = level
        .slabs
        .iter()
        .filter(|s| s.basis == SlabBasis::Free)
        .map(|s| (overlap_area(&s.polygon, &room.polygon), s))
        .filter(|(ov, _)| area > 0.0 && *ov >= area / 2.0)
        .max_by(|a, b| a.0.total_cmp(&b.0));
    if let Some((_, s)) = free {
        return Some(s.top(level));
    }
    Some(
        level
            .slabs
            .iter()
            .find(|s| s.basis == SlabBasis::Level)
            .map_or(level.elevation, |s| s.top(level)),
    )
}

/// Ressaut entre deux pièces voisines (REQ-08).
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct FloorStep {
    pub level_id: ProjectId,
    /// Pièce la plus haute, puis la plus basse.
    pub room_ids: [ProjectId; 2],
    /// Hauteur du ressaut en mm.
    pub height: f64,
}

/// Ressauts d'un niveau : pièces voisines dont les sols finis diffèrent.
pub fn floor_steps(level: &Level, types: &[WallType]) -> Vec<FloorStep> {
    let polygons: Vec<_> = level.rooms.iter().map(|r| r.polygon.clone()).collect();
    neighbours(&level.walls, types, &polygons)
        .into_iter()
        .filter_map(|(i, j)| {
            let (a, b) = (&level.rooms[i], &level.rooms[j]);
            let (fa, fb) = (finished_floor(level, a.id)?, finished_floor(level, b.id)?);
            let height = (fa - fb).abs();
            (height > STEP_TOLERANCE).then_some(FloorStep {
                level_id: level.id,
                room_ids: if fa >= fb { [a.id, b.id] } else { [b.id, a.id] },
                height,
            })
        })
        .collect()
}

// --- slab.create -----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateInput {
    /// Document visé.
    pub doc: String,
    pub level_id: ProjectId,
    /// Pièce dont le plancher suit le contour (REQ-02) ; exclusif de `polygon`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room_id: Option<ProjectId>,
    /// Contour libre `[[x, y]…]` en mm (REQ-03) ; exclusif de `room_id`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 3))]
    pub polygon: Option<Vec<[f64; 2]>>,
    /// Type de plancher ; absent : dalle de l'épaisseur de plancher du niveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub floortype_id: Option<ProjectId>,
    /// Décalage du dessus par rapport à l'altitude du niveau, en mm (négatif : décaissé).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<f64>,
    /// Identifiant imposé (rejeu) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slab_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CreateOutput {
    pub slab_id: ProjectId,
    /// Épaisseur en mm.
    pub thickness: f64,
}

pub struct SlabCreate;
impl CommandInfo for SlabCreate {
    type Input = CreateInput;
    type Output = CreateOutput;
    const NAME: &'static str = "slab.create";
    const SUMMARY_KEY: &'static str = "slab-create-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "level_not_found",
        "room_not_found",
        "floortype_not_found",
        "invalid_polygon",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for SlabCreate {
    fn run(
        &self,
        input: CreateInput,
        ws: &mut Workspace,
    ) -> Result<Done<CreateOutput>, CommandError> {
        let fresh = ws.new_id();
        let p = &mut ws.doc_mut(&input.doc)?.project;
        check_floortype(p, input.floortype_id)?;
        let id = input.slab_id.unwrap_or(fresh);
        if find(p, id).is_some() {
            return Err(invalid(Self::NAME, "/slab_id"));
        }
        let floor_types = p.floor_types.clone();
        let level = p
            .levels
            .iter_mut()
            .find(|l| l.id == input.level_id)
            .ok_or_else(|| level_not_found(input.level_id))?;
        let (basis, polygon) = match (input.room_id, &input.polygon) {
            (Some(room_id), None) => {
                let room = level
                    .rooms
                    .iter()
                    .find(|r| r.id == room_id)
                    .ok_or_else(|| {
                        CommandError::new("room_not_found")
                            .param("room_id", room_id.to_string())
                            .at("/room_id")
                    })?;
                (SlabBasis::Room { room_id }, room.polygon.clone())
            }
            (None, Some(ring)) => {
                if !is_simple(ring) {
                    return Err(invalid_polygon());
                }
                (SlabBasis::Free, ring_region(ring))
            }
            _ => return Err(invalid(Self::NAME, "/polygon")),
        };
        let inverse = restore_inverse(input.doc, level);
        let slab = Slab {
            id,
            basis,
            floortype_id: input.floortype_id,
            offset: input.offset.unwrap_or(0.0),
            polygon,
        };
        let thickness = slab.thickness(level, &floor_types);
        level.slabs.push(slab);
        Ok(Done {
            output: CreateOutput {
                slab_id: id,
                thickness,
            },
            inverse,
        })
    }

    fn recorded_input(&self, input: &Value, output: &CreateOutput) -> Value {
        let mut v = input.clone();
        v["slab_id"] = Value::String(output.slab_id.to_string());
        v
    }
}

// --- slab.update -----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateInput {
    /// Document visé.
    pub doc: String,
    pub slab_id: ProjectId,
    /// Nouveau type de plancher.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub floortype_id: Option<ProjectId>,
    /// Nouveau décalage du dessus, en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<f64>,
    /// Nouveau contour `[[x, y]…]` : le plancher devient libre (il ne suit plus sa pièce).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 3))]
    pub polygon: Option<Vec<[f64; 2]>>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SlabOutput {
    pub slab_id: ProjectId,
}

pub struct SlabUpdate;
impl CommandInfo for SlabUpdate {
    type Input = UpdateInput;
    type Output = SlabOutput;
    const NAME: &'static str = "slab.update";
    const SUMMARY_KEY: &'static str = "slab-update-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "slab_not_found",
        "floortype_not_found",
        "invalid_polygon",
    ];
}

impl Mutation<Workspace> for SlabUpdate {
    fn run(
        &self,
        input: UpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<SlabOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, si) = find(p, input.slab_id).ok_or_else(|| slab_not_found(input.slab_id))?;
        check_floortype(p, input.floortype_id)?;
        if input.polygon.as_ref().is_some_and(|r| !is_simple(r)) {
            return Err(invalid_polygon());
        }
        let level = &mut p.levels[li];
        let inverse = restore_inverse(input.doc, level);
        let slab = &mut level.slabs[si];
        if input.floortype_id.is_some() {
            slab.floortype_id = input.floortype_id;
        }
        if let Some(o) = input.offset {
            slab.offset = o;
        }
        if let Some(ring) = &input.polygon {
            slab.polygon = ring_region(ring);
            slab.basis = SlabBasis::Free;
        }
        Ok(Done {
            output: SlabOutput {
                slab_id: input.slab_id,
            },
            inverse,
        })
    }
}

// --- slab.delete -----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    /// Document visé.
    pub doc: String,
    pub slab_id: ProjectId,
}

pub struct SlabDelete;
impl CommandInfo for SlabDelete {
    type Input = DeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "slab.delete";
    const SUMMARY_KEY: &'static str = "slab-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "slab_not_found"];
}

impl Mutation<Workspace> for SlabDelete {
    fn run(&self, input: DeleteInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, si) = find(p, input.slab_id).ok_or_else(|| slab_not_found(input.slab_id))?;
        let level = &mut p.levels[li];
        let inverse = restore_inverse(input.doc, level);
        level.slabs.remove(si);
        Ok(Done {
            output: Nothing {},
            inverse,
        })
    }
}

// --- slab.restore ----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé.
    pub doc: String,
    pub level_id: ProjectId,
    /// Planchers du niveau, tels quels.
    pub slabs: Vec<Slab>,
}

pub struct SlabRestore;
impl CommandInfo for SlabRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "slab.restore";
    const SUMMARY_KEY: &'static str = "slab-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

impl Mutation<Workspace> for SlabRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let level = p
            .levels
            .iter_mut()
            .find(|l| l.id == input.level_id)
            .ok_or_else(|| level_not_found(input.level_id))?;
        let slabs = std::mem::replace(&mut level.slabs, input.slabs);
        Ok(Done {
            output: Nothing {},
            inverse: Inverse::new(
                Self::NAME,
                RestoreInput {
                    doc: input.doc,
                    level_id: input.level_id,
                    slabs,
                },
            ),
        })
    }
}

// --- slab.list -------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Document visé.
    pub doc: String,
    /// Seulement ce niveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedSlab {
    pub slab_id: ProjectId,
    pub level_id: ProjectId,
    /// `level` (emprise des murs), `room` (avec `room_id`) ou `free`.
    pub basis: SlabBasis,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub floortype_id: Option<ProjectId>,
    /// Décalage du dessus en mm.
    pub offset: f64,
    /// Épaisseur en mm.
    pub thickness: f64,
    /// Altitude du dessus (sol fini) en mm.
    pub top: f64,
    /// Altitude du dessous en mm.
    pub bottom: f64,
    /// Contour : anneaux remplis pair-impair, en mm.
    pub polygon: Vec<Vec<[f64; 2]>>,
    /// Contour percé des trémies du niveau (S04.2) : toutes les couches y sont retirées.
    pub net_polygon: Vec<Vec<[f64; 2]>>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct RoomFloor {
    pub room_id: ProjectId,
    pub level_id: ProjectId,
    /// Altitude du sol fini en mm (REQ-07).
    pub finished_floor: f64,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    pub slabs: Vec<ListedSlab>,
    /// Sol fini de chaque pièce.
    pub rooms: Vec<RoomFloor>,
    /// Ressauts entre pièces voisines (REQ-08), avertissement `warning-floor-step`.
    pub steps: Vec<FloorStep>,
}

pub struct SlabList;
impl CommandInfo for SlabList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "slab.list";
    const SUMMARY_KEY: &'static str = "slab-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

impl Query<Workspace> for SlabList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        if let Some(id) = input.level_id {
            if !p.levels.iter().any(|l| l.id == id) {
                return Err(level_not_found(id));
            }
        }
        let mut out = ListOutput {
            slabs: Vec::new(),
            rooms: Vec::new(),
            steps: Vec::new(),
        };
        for level in p
            .levels
            .iter()
            .filter(|l| input.level_id.is_none_or(|id| id == l.id))
        {
            for s in &level.slabs {
                let thickness = s.thickness(level, &p.floor_types);
                out.slabs.push(ListedSlab {
                    slab_id: s.id,
                    level_id: level.id,
                    basis: s.basis,
                    floortype_id: s.floortype_id,
                    offset: s.offset,
                    thickness,
                    top: s.top(level),
                    bottom: s.top(level) - thickness,
                    polygon: s.polygon.clone(),
                    net_polygon: crate::slab_opening::net_polygon(level, s),
                });
            }
            for r in &level.rooms {
                if let Some(f) = finished_floor(level, r.id) {
                    out.rooms.push(RoomFloor {
                        room_id: r.id,
                        level_id: level.id,
                        finished_floor: f,
                    });
                }
            }
            out.steps.extend(floor_steps(level, &p.wall_types));
        }
        Ok(out)
    }
}

// --- floortype.list --------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DocInput {
    /// Document visé.
    pub doc: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedType {
    pub floortype_id: ProjectId,
    pub name: String,
    /// Clé de traduction du nom (types de la bibliothèque).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name_key: Option<String>,
    /// Épaisseur totale en mm.
    pub thickness: f64,
    /// Couches du dessus vers le dessous.
    pub layers: Vec<Layer>,
    /// Nombre de planchers de ce type.
    pub slabs: u64,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct TypeListOutput {
    pub types: Vec<ListedType>,
}

pub struct FloorTypeList;
impl CommandInfo for FloorTypeList {
    type Input = DocInput;
    type Output = TypeListOutput;
    const NAME: &'static str = "floortype.list";
    const SUMMARY_KEY: &'static str = "floortype-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}

fn uses(p: &Project, id: ProjectId) -> u64 {
    p.levels
        .iter()
        .flat_map(|l| &l.slabs)
        .filter(|s| s.floortype_id == Some(id))
        .count() as u64
}

impl Query<Workspace> for FloorTypeList {
    fn run(&self, input: DocInput, ws: &Workspace) -> Result<TypeListOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        Ok(TypeListOutput {
            types: p
                .floor_types
                .iter()
                .map(|t| ListedType {
                    floortype_id: t.id,
                    name: t.name.clone(),
                    name_key: t.name_key.clone(),
                    thickness: t.thickness(),
                    layers: t.layers.clone(),
                    slabs: uses(p, t.id),
                })
                .collect(),
        })
    }
}

// --- floortype.create ------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TypeCreateInput {
    /// Document visé.
    pub doc: String,
    #[schemars(length(min = 1))]
    pub name: String,
    /// Couches du dessus vers le dessous.
    #[schemars(length(min = 1))]
    pub layers: Vec<Layer>,
    /// Clé de traduction du nom (annulation de la suppression d'un type de la bibliothèque).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_key: Option<String>,
    /// Identifiant imposé (rejeu, annulation) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub floortype_id: Option<ProjectId>,
    /// Rang dans la liste des types (annulation) ; par défaut à la fin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<usize>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct TypeOutput {
    pub floortype_id: ProjectId,
    /// Épaisseur totale en mm.
    pub thickness: f64,
}

pub struct FloorTypeCreate;
impl CommandInfo for FloorTypeCreate {
    type Input = TypeCreateInput;
    type Output = TypeOutput;
    const NAME: &'static str = "floortype.create";
    const SUMMARY_KEY: &'static str = "floortype-create-summary";
    const ERRORS: &'static [&'static str] =
        &["doc_not_found", "invalid_input", "material_not_found"];
}

impl Mutation<Workspace> for FloorTypeCreate {
    fn run(
        &self,
        input: TypeCreateInput,
        ws: &mut Workspace,
    ) -> Result<Done<TypeOutput>, CommandError> {
        if input.name.trim().is_empty() {
            return Err(invalid(Self::NAME, "/name"));
        }
        if input.layers.is_empty() {
            return Err(invalid(Self::NAME, "/layers"));
        }
        for (i, l) in input.layers.iter().enumerate() {
            if l.thickness.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
                return Err(invalid(Self::NAME, &format!("/layers/{i}/thickness")));
            }
        }
        check_layers(&input.layers)?;
        let fresh = ws.new_id();
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let id = input.floortype_id.unwrap_or(fresh);
        if p.floor_types.iter().any(|t| t.id == id) {
            return Err(invalid(Self::NAME, "/floortype_id"));
        }
        let t = FloorType {
            id,
            name: input.name,
            name_key: input.name_key,
            layers: input.layers,
        };
        let thickness = t.thickness();
        let at = input.index.unwrap_or(usize::MAX).min(p.floor_types.len());
        p.floor_types.insert(at, t);
        Ok(Done {
            output: TypeOutput {
                floortype_id: id,
                thickness,
            },
            inverse: Inverse::new(
                FloorTypeDelete::NAME,
                TypeDeleteInput {
                    doc: input.doc,
                    floortype_id: id,
                },
            ),
        })
    }

    fn recorded_input(&self, input: &Value, output: &TypeOutput) -> Value {
        let mut v = input.clone();
        v["floortype_id"] = Value::String(output.floortype_id.to_string());
        v
    }
}

// --- floortype.delete ------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TypeDeleteInput {
    /// Document visé.
    pub doc: String,
    pub floortype_id: ProjectId,
}

pub struct FloorTypeDelete;
impl CommandInfo for FloorTypeDelete {
    type Input = TypeDeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "floortype.delete";
    const SUMMARY_KEY: &'static str = "floortype-delete-summary";
    const ERRORS: &'static [&'static str] =
        &["doc_not_found", "floortype_not_found", "floortype_in_use"];
}

impl Mutation<Workspace> for FloorTypeDelete {
    fn run(
        &self,
        input: TypeDeleteInput,
        ws: &mut Workspace,
    ) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let i = p
            .floor_types
            .iter()
            .position(|t| t.id == input.floortype_id)
            .ok_or_else(|| floortype_not_found(input.floortype_id))?;
        let used = uses(p, input.floortype_id);
        if used > 0 {
            return Err(CommandError::new("floortype_in_use")
                .param("name", p.floor_types[i].name.clone())
                .param("slabs", used)
                .at("/floortype_id"));
        }
        let t = p.floor_types.remove(i);
        Ok(Done {
            output: Nothing {},
            inverse: Inverse::new(
                FloorTypeCreate::NAME,
                TypeCreateInput {
                    doc: input.doc,
                    name: t.name,
                    layers: t.layers,
                    name_key: t.name_key,
                    floortype_id: Some(t.id),
                    index: Some(i),
                },
            ),
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(SlabCreate)?;
    reg.register_mutation(SlabUpdate)?;
    reg.register_mutation(SlabDelete)?;
    reg.register_mutation(SlabRestore)?;
    reg.register_query(SlabList)?;
    reg.register_query(FloorTypeList)?;
    reg.register_mutation(FloorTypeCreate)?;
    reg.register_mutation(FloorTypeDelete)?;
    crate::floor_layout::register(reg)
}
