//! Niveaux : `level.create`, `level.update`, `level.delete`, `level.list` (S01.4).
//!
//! Toutes les longueurs sont en millimètres (INV-8). Un niveau occupe la tranche d'altitude
//! `[elevation, elevation + storey_height)` ; deux niveaux ne peuvent pas se chevaucher.

use plancraft_model::{clear_height, Level, LevelKind, Project, ProjectId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::file::Nothing;
use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Done, Example, Inverse, Mutation, Query, Registry};

/// Écart d'altitude négligeable (mm) : calculs en flottants.
const EPSILON: f64 = 1e-6;

fn level_not_found(id: ProjectId) -> CommandError {
    CommandError::new("level_not_found")
        .param("level_id", id.to_string())
        .at("/level_id")
}

fn index_of(p: &Project, id: ProjectId) -> Result<usize, CommandError> {
    p.levels
        .iter()
        .position(|l| l.id == id)
        .ok_or_else(|| level_not_found(id))
}

/// Refuse un nom déjà pris par un autre niveau, sans tenir compte de la casse (REQ-11).
fn check_name(p: &Project, name: &str, except: Option<ProjectId>) -> Result<(), CommandError> {
    let wanted = name.trim().to_lowercase();
    if p.levels
        .iter()
        .any(|l| Some(l.id) != except && l.name.trim().to_lowercase() == wanted)
    {
        return Err(CommandError::new("level_name_taken")
            .param("name", name.to_owned())
            .at("/name"));
    }
    Ok(())
}

/// Refuse un niveau qui chevauche un autre niveau (REQ-08).
fn check_overlap(p: &Project, level: &Level) -> Result<(), CommandError> {
    let shrunk = Level {
        elevation: level.elevation + EPSILON,
        storey_height: level.storey_height - 2.0 * EPSILON,
        ..level.clone()
    };
    if let Some(other) = p
        .levels
        .iter()
        .find(|l| l.id != level.id && l.overlaps(&shrunk))
    {
        return Err(CommandError::new("level_overlap")
            .param("name", level.name.clone())
            .param("other", other.name.clone())
            .param("elevation", level.elevation)
            .at("/elevation"));
    }
    Ok(())
}

// --- level.create ----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateInput {
    /// Document visé.
    pub doc: String,
    /// Nom, unique dans le projet (`R+1`).
    #[schemars(length(min = 1))]
    pub name: String,
    /// Type : `cellar` (cave), `basement` (sous-sol), `ground_floor` (rez-de-chaussée),
    /// `storey` (étage), `attic` (combles).
    pub kind: LevelKind,
    /// Altitude du dessus du plancher en mm ; par défaut, au-dessus du plus haut niveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elevation: Option<f64>,
    /// Hauteur d'étage en mm.
    #[schemars(range(min = 1.0))]
    pub storey_height: f64,
    /// Épaisseur du plancher en mm.
    #[schemars(range(min = 0.0))]
    pub floor_thickness: f64,
    /// Identifiant imposé (annulation d'une suppression, rejeu) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
    /// Murs à remettre sur le niveau (annulation de `level.delete`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub walls: Option<Vec<plancraft_model::Wall>>,
    /// Pièces à remettre sur le niveau (annulation de `level.delete`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rooms: Option<Vec<plancraft_model::Room>>,
    /// Compteur de pièces à remettre (annulation de `level.delete`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room_counter: Option<u32>,
    /// Planchers à remettre (annulation de `level.delete`) ; par défaut le plancher du niveau
    /// (S04.1/REQ-01).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slabs: Option<Vec<plancraft_model::Slab>>,
    /// Trémies à remettre (annulation de `level.delete`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slab_openings: Option<Vec<plancraft_model::SlabOpening>>,
    /// Escaliers (S04.3), pour rétablir un niveau supprimé.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stairs: Option<Vec<plancraft_model::Stair>>,
    /// Appareils électriques (S08.1), pour rétablir un niveau supprimé.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub electrical_devices: Option<Vec<plancraft_model::ElecDevice>>,
    /// Objets de bibliothèque (S14.4), pour rétablir un niveau supprimé.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub objects: Option<Vec<plancraft_model::PlacedObject>>,
    /// Calques de fond (S12.1), pour rétablir un niveau supprimé.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub underlays: Option<Vec<plancraft_model::Underlay>>,
    /// Repères de construction (S24.18), pour rétablir un niveau supprimé.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guides: Option<Vec<plancraft_model::snap::Guide>>,
    /// Formes de métré (S17.2), pour rétablir un niveau supprimé.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub takeoff_shapes: Option<Vec<plancraft_model::TakeoffShape>>,
    /// Tronçons de plomberie (S09.2), pour rétablir un niveau supprimé.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pipes: Option<Vec<plancraft_model::Pipe>>,
    /// Meubles de cuisine (S10.1), pour rétablir un niveau supprimé.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cabinets: Option<Vec<plancraft_model::Cabinet>>,
    /// Toitures (S15.4), pour rétablir un niveau supprimé.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roofs: Option<Vec<plancraft_model::Roof>>,
    /// Garde-corps (S03.8), pour rétablir un niveau supprimé.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub railings: Option<Vec<plancraft_model::Railing>>,
    /// Murs attachés à une toiture (S03.10), pour rétablir un niveau supprimé.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roof_attachments: Option<Vec<plancraft_model::RoofAttachment>>,
    /// Blocs d'esquisse (S13.6), pour rétablir un niveau supprimé.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sketch_blocks: Option<Vec<plancraft_model::SketchBlock>>,
    /// Plans de travail (S10.2), pour rétablir un niveau supprimé.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktops: Option<Vec<plancraft_model::Worktop>>,
    /// Électroménager (S10.3), pour rétablir un niveau supprimé.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appliances: Option<Vec<plancraft_model::Appliance>>,
    /// Calepinages des sols (S04.5), pour rétablir un niveau supprimé.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub floor_layouts: Option<Vec<plancraft_model::FloorLayout>>,
    /// Zones de revêtement mural (S03.9), pour rétablir un niveau supprimé.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall_finish_zones: Option<Vec<plancraft_model::WallFinishZone>>,
    /// Faux plafonds (S04.6), pour rétablir un niveau supprimé.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drop_ceilings: Option<Vec<plancraft_model::DropCeiling>>,
    /// Coffrages (S04.6), pour rétablir un niveau supprimé.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boxings: Option<Vec<plancraft_model::Boxing>>,
    /// Équipements de chauffage et de ventilation (S19.1), pour rétablir un niveau supprimé.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hvac: Option<Vec<plancraft_model::HvacEquipment>>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CreateOutput {
    pub level_id: ProjectId,
    /// Altitude retenue en mm (calculée si absente de l'entrée).
    pub elevation: f64,
}

pub struct LevelCreate;
impl CommandInfo for LevelCreate {
    type Input = CreateInput;
    type Output = CreateOutput;
    const NAME: &'static str = "level.create";
    const SUMMARY_KEY: &'static str = "level-create-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_overlap", "level_name_taken"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "name": "Étage", "kind": "storey", "storey_height": 2700, "floor_thickness": 200}"#,
        output: r#"{"level_id": "01a24f84-4c00-7000-8000-000000000003", "elevation": 2700.0}"#,
    }];
}
impl Mutation<Workspace> for LevelCreate {
    fn run(
        &self,
        input: CreateInput,
        ws: &mut Workspace,
    ) -> Result<Done<CreateOutput>, CommandError> {
        let new_id = ws.new_id();
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let id = input.level_id.unwrap_or(new_id);
        if p.levels.iter().any(|l| l.id == id) {
            return Err(CommandError::new(crate::codes::INVALID_INPUT)
                .param("command", Self::NAME)
                .param("field", "/level_id")
                .at("/level_id"));
        }
        check_name(p, &input.name, None)?;
        // REQ-03 : au-dessus du plus haut niveau (haut du niveau le plus élevé).
        let elevation = input.elevation.unwrap_or_else(|| {
            p.levels
                .iter()
                .map(Level::top)
                .max_by(f64::total_cmp)
                .unwrap_or(0.0)
        });
        let level = Level {
            id,
            name: input.name,
            kind: input.kind,
            elevation,
            storey_height: input.storey_height,
            floor_thickness: input.floor_thickness,
            walls: input.walls.unwrap_or_default(),
            rooms: input.rooms.unwrap_or_default(),
            room_counter: input.room_counter.unwrap_or(0),
            slabs: input
                .slabs
                .unwrap_or_else(|| vec![plancraft_model::Slab::for_level(id)]),
            slab_openings: input.slab_openings.unwrap_or_default(),
            stairs: input.stairs.unwrap_or_default(),
            electrical_devices: input.electrical_devices.unwrap_or_default(),
            objects: input.objects.unwrap_or_default(),
            underlays: input.underlays.unwrap_or_default(),
            guides: input.guides.unwrap_or_default(),
            takeoff_shapes: input.takeoff_shapes.unwrap_or_default(),
            pipes: input.pipes.unwrap_or_default(),
            cabinets: input.cabinets.unwrap_or_default(),
            roofs: input.roofs.unwrap_or_default(),
            railings: input.railings.unwrap_or_default(),
            roof_attachments: input.roof_attachments.unwrap_or_default(),
            sketch_blocks: input.sketch_blocks.unwrap_or_default(),
            worktops: input.worktops.unwrap_or_default(),
            appliances: input.appliances.unwrap_or_default(),
            floor_layouts: input.floor_layouts.unwrap_or_default(),
            wall_finish_zones: input.wall_finish_zones.unwrap_or_default(),
            drop_ceilings: input.drop_ceilings.unwrap_or_default(),
            boxings: input.boxings.unwrap_or_default(),
            hvac: input.hvac.unwrap_or_default(),
        };
        check_overlap(p, &level)?;
        p.levels.push(level);
        Ok(Done {
            output: CreateOutput {
                level_id: id,
                elevation,
            },
            inverse: Inverse::new(
                LevelDelete::NAME,
                DeleteInput {
                    doc: input.doc,
                    level_id: id,
                    force: Some(true),
                },
            ),
        })
    }

    /// Identifiant et altitude enregistrés : le rejeu recrée le même niveau au même endroit.
    fn recorded_input(&self, input: &Value, output: &CreateOutput) -> Value {
        let mut v = input.clone();
        v["level_id"] = Value::String(output.level_id.to_string());
        v["elevation"] = output.elevation.into();
        v
    }
}

// --- level.update ----------------------------------------------------------------------------

#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateInput {
    /// Document visé.
    pub doc: String,
    /// Niveau à modifier.
    pub level_id: ProjectId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<LevelKind>,
    /// Altitude du dessus du plancher en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elevation: Option<f64>,
    /// Hauteur d'étage en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1.0))]
    pub storey_height: Option<f64>,
    /// Épaisseur du plancher en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub floor_thickness: Option<f64>,
    /// Décaler les niveaux posés sur ce niveau quand son haut bouge (défaut `true`, REQ-07).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub propagate: Option<bool>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct UpdateOutput {
    pub level_id: ProjectId,
    /// Niveaux supérieurs décalés par la propagation.
    pub moved: Vec<ProjectId>,
}

pub struct LevelUpdate;
impl CommandInfo for LevelUpdate {
    type Input = UpdateInput;
    type Output = UpdateOutput;
    const NAME: &'static str = "level.update";
    const SUMMARY_KEY: &'static str = "level-update-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "level_not_found",
        "level_overlap",
        "level_name_taken",
    ];
}
impl Mutation<Workspace> for LevelUpdate {
    fn run(
        &self,
        input: UpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<UpdateOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let i = index_of(p, input.level_id)?;
        let old = p.levels[i].clone();
        if let Some(name) = &input.name {
            check_name(p, name, Some(old.id))?;
        }
        let mut new = old.clone();
        if let Some(v) = &input.name {
            new.name = v.clone();
        }
        if let Some(v) = input.kind {
            new.kind = v;
        }
        if let Some(v) = input.elevation {
            new.elevation = v;
        }
        if let Some(v) = input.storey_height {
            new.storey_height = v;
        }
        if let Some(v) = input.floor_thickness {
            new.floor_thickness = v;
        }
        let propagate = input.propagate.unwrap_or(true);
        // REQ-07 : les niveaux posés sur ce niveau suivent le déplacement de son haut.
        let delta = new.top() - old.top();
        let mut moved = Vec::new();
        if propagate && delta.abs() > EPSILON {
            for l in p.levels.iter_mut() {
                if l.id != old.id && l.elevation >= old.top() - EPSILON {
                    l.elevation += delta;
                    moved.push(l.id);
                }
            }
        }
        p.levels[i] = new.clone();
        check_overlap(p, &new)?;
        for id in &moved {
            let l = p.levels.iter().find(|l| l.id == *id).cloned();
            if let Some(l) = l {
                check_overlap(p, &l)?;
            }
        }
        let changed = |a: bool| a.then_some(());
        let inverse = UpdateInput {
            doc: input.doc,
            level_id: old.id,
            name: changed(input.name.is_some()).map(|_| old.name.clone()),
            kind: changed(input.kind.is_some()).map(|_| old.kind),
            elevation: changed(input.elevation.is_some()).map(|_| old.elevation),
            storey_height: changed(input.storey_height.is_some()).map(|_| old.storey_height),
            floor_thickness: changed(input.floor_thickness.is_some()).map(|_| old.floor_thickness),
            propagate: Some(propagate),
        };
        moved.sort();
        Ok(Done {
            output: UpdateOutput {
                level_id: old.id,
                moved,
            },
            inverse: Inverse::new(Self::NAME, inverse),
        })
    }
}

// --- level.delete ----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    /// Document visé.
    pub doc: String,
    /// Niveau à supprimer.
    pub level_id: ProjectId,
    /// Supprimer aussi les objets du niveau (sinon `level_not_empty`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub force: Option<bool>,
}

pub struct LevelDelete;
impl CommandInfo for LevelDelete {
    type Input = DeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "level.delete";
    const SUMMARY_KEY: &'static str = "level-delete-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "level_not_found",
        "level_not_empty",
        "last_level",
    ];
}
impl Mutation<Workspace> for LevelDelete {
    fn run(&self, input: DeleteInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let i = index_of(p, input.level_id)?;
        // REQ-09, REQ-10 : objets posés sur le niveau. Chaque nouveau type d'objet ajoute ici son
        // décompte, et à l'inverse la restauration de ses objets.
        let objects = p.levels[i].walls.len()
            + p.levels[i]
                .slabs
                .iter()
                .filter(|s| s.basis != plancraft_model::SlabBasis::Level)
                .count()
            + p.levels[i].slab_openings.len()
            + p.levels[i].stairs.len()
            + p.levels[i].electrical_devices.len()
            + p.levels[i].objects.len()
            + p.levels[i].pipes.len()
            + p.levels[i].cabinets.len()
            + p.levels[i].roofs.len()
            + p.levels[i].railings.len()
            + p.levels[i].sketch_blocks.len()
            + p.levels[i].worktops.len()
            + p.levels[i].appliances.len()
            + p.levels[i].drop_ceilings.len()
            + p.levels[i].boxings.len()
            + p.levels[i].hvac.len()
            // Pièces en cours de relevé (S14.19), gardées dans le projet.
            + p.surveys.iter().filter(|s| s.level_id == input.level_id).count();
        if objects > 0 && !input.force.unwrap_or(false) {
            return Err(CommandError::new("level_not_empty")
                .param("name", p.levels[i].name.clone())
                .param("objects", objects as u64)
                .at("/level_id"));
        }
        // S24.6/REQ-07 : un projet garde toujours au moins un niveau (après `level_not_empty`,
        // pour que la confirmation d'un niveau occupé reste la première réponse).
        if p.levels.len() == 1 {
            return Err(CommandError::new("last_level")
                .param("name", p.levels[i].name.clone())
                .at("/level_id"));
        }
        let level = p.levels.remove(i);
        Ok(Done {
            output: Nothing {},
            inverse: Inverse::new(
                LevelCreate::NAME,
                CreateInput {
                    doc: input.doc,
                    name: level.name,
                    kind: level.kind,
                    elevation: Some(level.elevation),
                    storey_height: level.storey_height,
                    floor_thickness: level.floor_thickness,
                    level_id: Some(level.id),
                    walls: (!level.walls.is_empty()).then_some(level.walls),
                    rooms: (!level.rooms.is_empty()).then_some(level.rooms),
                    room_counter: (level.room_counter > 0).then_some(level.room_counter),
                    slabs: Some(level.slabs),
                    slab_openings: (!level.slab_openings.is_empty()).then_some(level.slab_openings),
                    stairs: (!level.stairs.is_empty()).then_some(level.stairs),
                    electrical_devices: (!level.electrical_devices.is_empty())
                        .then_some(level.electrical_devices),
                    objects: (!level.objects.is_empty()).then_some(level.objects),
                    underlays: (!level.underlays.is_empty()).then_some(level.underlays),
                    guides: (!level.guides.is_empty()).then_some(level.guides),
                    takeoff_shapes: (!level.takeoff_shapes.is_empty())
                        .then_some(level.takeoff_shapes),
                    pipes: (!level.pipes.is_empty()).then_some(level.pipes),
                    cabinets: (!level.cabinets.is_empty()).then_some(level.cabinets),
                    roofs: (!level.roofs.is_empty()).then_some(level.roofs),
                    railings: (!level.railings.is_empty()).then_some(level.railings),
                    roof_attachments: (!level.roof_attachments.is_empty())
                        .then_some(level.roof_attachments),
                    sketch_blocks: (!level.sketch_blocks.is_empty()).then_some(level.sketch_blocks),
                    worktops: (!level.worktops.is_empty()).then_some(level.worktops),
                    appliances: (!level.appliances.is_empty()).then_some(level.appliances),
                    floor_layouts: (!level.floor_layouts.is_empty()).then_some(level.floor_layouts),
                    wall_finish_zones: (!level.wall_finish_zones.is_empty())
                        .then_some(level.wall_finish_zones),
                    drop_ceilings: (!level.drop_ceilings.is_empty()).then_some(level.drop_ceilings),
                    boxings: (!level.boxings.is_empty()).then_some(level.boxings),
                    hvac: (!level.hvac.is_empty()).then_some(level.hvac),
                },
            ),
        })
    }
}

// --- level.list ------------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Document visé.
    pub doc: String,
}

/// Niveau listé, avec ses valeurs dérivées.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedLevel {
    pub level_id: ProjectId,
    pub name: String,
    pub kind: LevelKind,
    pub elevation: f64,
    pub storey_height: f64,
    pub floor_thickness: f64,
    /// Hauteur sous plafond en mm : hauteur d'étage moins l'épaisseur du plancher du niveau
    /// au-dessus (REQ-02).
    pub clear_height: f64,
    /// Altitude de plancher négative (REQ-04).
    pub underground: bool,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    /// Niveaux par altitude croissante (REQ-06).
    pub levels: Vec<ListedLevel>,
}

pub struct LevelList;
impl CommandInfo for LevelList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "level.list";
    const SUMMARY_KEY: &'static str = "level-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1"}"#,
        output: r#"{"levels": [{"level_id": "01a24f84-4c00-7000-8000-000000000002", "name": "RDC", "kind": "ground_floor", "elevation": 0.0, "storey_height": 2700.0, "floor_thickness": 200.0, "clear_height": 2700.0, "underground": false}]}"#,
    }];
}
impl Query<Workspace> for LevelList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let levels = &ws.doc(&input.doc)?.project.levels;
        let mut sorted: Vec<&Level> = levels.iter().collect();
        sorted.sort_by(|a, b| a.elevation.total_cmp(&b.elevation));
        Ok(ListOutput {
            levels: sorted
                .into_iter()
                .map(|l| ListedLevel {
                    level_id: l.id,
                    name: l.name.clone(),
                    kind: l.kind,
                    elevation: l.elevation,
                    storey_height: l.storey_height,
                    floor_thickness: l.floor_thickness,
                    clear_height: clear_height(l, levels),
                    underground: l.underground(),
                })
                .collect(),
        })
    }
}

pub(crate) fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(LevelCreate)?;
    reg.register_mutation(LevelUpdate)?;
    reg.register_mutation(LevelDelete)?;
    reg.register_query(LevelList)
}
