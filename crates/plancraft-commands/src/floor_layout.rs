//! Calepinage des sols (S04.5) : `floor.layout.set`, `floor.layout.clear`,
//! `floor.layout.restore` (annulation) et `floor.layout.report`.
//!
//! Un calepinage par pièce ; seuls ses paramètres sont enregistrés, les éléments sont recalculés
//! depuis le contour de la pièce à chaque lecture (`plancraft_geom::layout`).

use plancraft_geom::layout;
use plancraft_model::{FloorLayout, LayoutPattern, Level, Project, ProjectId, Room};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::file::Nothing;
use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

fn room_not_found(id: ProjectId) -> CommandError {
    CommandError::new("room_not_found")
        .param("room_id", id.to_string())
        .at("/room_id")
}

fn layout_not_found(id: ProjectId) -> CommandError {
    CommandError::new("layout_not_found")
        .param("room_id", id.to_string())
        .at("/room_id")
}

/// Rang du niveau qui porte la pièce `id`.
fn level_of(p: &Project, id: ProjectId) -> Option<usize> {
    p.levels
        .iter()
        .position(|l| l.rooms.iter().any(|r| r.id == id))
}

/// Calepinage d'une pièce et sa pièce.
pub fn of_room(level: &Level, room: ProjectId) -> Option<(&FloorLayout, &Room)> {
    let l = level.floor_layouts.iter().find(|l| l.room_id == room)?;
    Some((l, level.rooms.iter().find(|r| r.id == room)?))
}

/// Éléments posés d'un calepinage dans sa pièce.
pub fn pieces(l: &FloorLayout, room: &Room) -> Vec<layout::Piece> {
    layout::pieces(l, &room.polygon)
}

// --- floor.layout.set ------------------------------------------------------------------------

/// Format d'un élément.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TileSize {
    /// Longueur en mm (le long des rangées).
    pub w: f64,
    /// Largeur en mm.
    pub h: f64,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetInput {
    /// Document visé.
    pub doc: String,
    pub room_id: ProjectId,
    pub material_id: String,
    pub tile: TileSize,
    /// Largeur du joint en mm.
    #[serde(default)]
    pub joint: f64,
    #[serde(default)]
    pub pattern: LayoutPattern,
    /// Décalage des rangées en fraction de la longueur (pose décalée), 0,5 par défaut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset_ratio: Option<f64>,
    /// Coin d'un élément en mm dans le repère du niveau ; par défaut un élément centré sur la
    /// pièce.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<[f64; 2]>,
    /// Angle de pose en degrés.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub angle_deg: Option<f64>,
    /// Réemploi des chutes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reuse_offcuts: Option<bool>,
    /// Largeur sous laquelle une coupe est signalée, en mm (50 par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_cut: Option<f64>,
    /// Identifiant imposé (rejeu) ; par défaut celui du calepinage remplacé, ou un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SetOutput {
    pub layout_id: ProjectId,
}

pub struct LayoutSet;
impl CommandInfo for LayoutSet {
    type Input = SetInput;
    type Output = SetOutput;
    const NAME: &'static str = "floor.layout.set";
    const SUMMARY_KEY: &'static str = "floor-layout-set-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "room_not_found",
        "material_not_found",
        "invalid_format",
    ];
}

impl Mutation<Workspace> for LayoutSet {
    fn run(&self, input: SetInput, ws: &mut Workspace) -> Result<Done<SetOutput>, CommandError> {
        let fresh = ws.new_id();
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let li = level_of(p, input.room_id).ok_or_else(|| room_not_found(input.room_id))?;
        if !crate::material::exists(p, &input.material_id) {
            return Err(CommandError::new("material_not_found")
                .param("material_id", input.material_id.clone())
                .at("/material_id"));
        }
        let level = &mut p.levels[li];
        let k = level
            .floor_layouts
            .iter()
            .position(|l| l.room_id == input.room_id);
        let id = input
            .layout_id
            .or(k.map(|k| level.floor_layouts[k].id))
            .unwrap_or(fresh);
        let new = FloorLayout {
            id,
            room_id: input.room_id,
            material_id: input.material_id,
            tile: [input.tile.w, input.tile.h],
            joint: input.joint,
            pattern: input.pattern,
            offset_ratio: input.offset_ratio,
            origin: input.origin,
            angle_deg: input.angle_deg.unwrap_or(0.0),
            reuse_offcuts: input.reuse_offcuts.unwrap_or(false),
            min_cut: input.min_cut,
        };
        if !layout::valid(&new) {
            let at = if new.tile.iter().any(|d| !(d.is_finite() && *d > 0.0)) {
                "/tile"
            } else if !(new.joint.is_finite() && new.joint >= 0.0) {
                "/joint"
            } else if new.offset_ratio.is_some() {
                "/offset_ratio"
            } else {
                ""
            };
            return Err(CommandError::new("invalid_format")
                .param("w", input.tile.w)
                .param("h", input.tile.h)
                .param("joint", input.joint)
                .at(at));
        }
        let level_id = level.id;
        let inverse = match k {
            Some(k) => {
                let before = std::mem::replace(&mut level.floor_layouts[k], new);
                Inverse::new(
                    LayoutRestore::NAME,
                    RestoreInput {
                        doc: input.doc,
                        level_id,
                        layout: before,
                    },
                )
            }
            None => {
                level.floor_layouts.push(new);
                Inverse::new(
                    LayoutClear::NAME,
                    ClearInput {
                        doc: input.doc,
                        room_id: input.room_id,
                    },
                )
            }
        };
        Ok(Done {
            output: SetOutput { layout_id: id },
            inverse,
        })
    }

    fn recorded_input(&self, input: &Value, output: &SetOutput) -> Value {
        let mut v = input.clone();
        v["layout_id"] = serde_json::to_value(output.layout_id).expect("identifiant");
        v
    }
}

// --- floor.layout.clear ----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ClearInput {
    /// Document visé.
    pub doc: String,
    pub room_id: ProjectId,
}

pub struct LayoutClear;
impl CommandInfo for LayoutClear {
    type Input = ClearInput;
    type Output = Nothing;
    const NAME: &'static str = "floor.layout.clear";
    const SUMMARY_KEY: &'static str = "floor-layout-clear-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "layout_not_found"];
}

impl Mutation<Workspace> for LayoutClear {
    fn run(&self, input: ClearInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let found = p.levels.iter().enumerate().find_map(|(li, l)| {
            l.floor_layouts
                .iter()
                .position(|f| f.room_id == input.room_id)
                .map(|k| (li, k))
        });
        let (li, k) = found.ok_or_else(|| layout_not_found(input.room_id))?;
        let level = &mut p.levels[li];
        let layout = level.floor_layouts.remove(k);
        Ok(Done {
            output: Nothing {},
            inverse: Inverse::new(
                LayoutRestore::NAME,
                RestoreInput {
                    doc: input.doc,
                    level_id: level.id,
                    layout,
                },
            ),
        })
    }
}

// --- floor.layout.restore --------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé.
    pub doc: String,
    pub level_id: ProjectId,
    /// Calepinage complet : remplace celui de sa pièce, ou est ajouté.
    pub layout: FloorLayout,
}

pub struct LayoutRestore;
impl CommandInfo for LayoutRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "floor.layout.restore";
    const SUMMARY_KEY: &'static str = "floor-layout-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

impl Mutation<Workspace> for LayoutRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let level = p
            .levels
            .iter_mut()
            .find(|l| l.id == input.level_id)
            .ok_or_else(|| crate::wall::level_not_found(input.level_id))?;
        let room_id = input.layout.room_id;
        let inverse = match level
            .floor_layouts
            .iter()
            .position(|l| l.room_id == room_id)
        {
            Some(k) => {
                let before = std::mem::replace(&mut level.floor_layouts[k], input.layout);
                Inverse::new(
                    Self::NAME,
                    RestoreInput {
                        doc: input.doc,
                        level_id: input.level_id,
                        layout: before,
                    },
                )
            }
            None => {
                level.floor_layouts.push(input.layout);
                Inverse::new(
                    LayoutClear::NAME,
                    ClearInput {
                        doc: input.doc,
                        room_id,
                    },
                )
            }
        };
        Ok(Done {
            output: Nothing {},
            inverse,
        })
    }
}

// --- floor.layout.report ---------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReportInput {
    /// Document visé.
    pub doc: String,
    /// Pièce seule ; par défaut toutes les pièces calepinées.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room_id: Option<ProjectId>,
}

/// Coupe plus étroite que le minimum (REQ-08).
#[derive(Debug, Serialize, JsonSchema)]
pub struct SmallCut {
    /// Largeur de la coupe en mm.
    pub width: f64,
    /// Centre du morceau en mm dans le repère du niveau.
    pub at: [f64; 2],
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct RoomReport {
    pub room_id: ProjectId,
    pub layout_id: ProjectId,
    pub material_id: String,
    /// Éléments entiers.
    pub full: usize,
    /// Éléments coupés.
    pub cut: usize,
    /// Coupes prises dans une chute (réemploi).
    pub reused: usize,
    /// Surface de chutes en mm² : commandé moins posé.
    pub waste_mm2: f64,
    /// Éléments à commander, chutes comprises.
    pub order_count: usize,
    /// Surface commandée en mm².
    pub order_mm2: f64,
    /// Surface posée en mm².
    pub laid_mm2: f64,
    pub small_cuts: Vec<SmallCut>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ReportOutput {
    pub rooms: Vec<RoomReport>,
}

pub struct LayoutReport;
impl CommandInfo for LayoutReport {
    type Input = ReportInput;
    type Output = ReportOutput;
    const NAME: &'static str = "floor.layout.report";
    const SUMMARY_KEY: &'static str = "floor-layout-report-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}

/// Rapport d'un calepinage dans sa pièce.
pub fn report(l: &FloorLayout, room: &Room) -> RoomReport {
    let ps = pieces(l, room);
    let c = layout::counts(l, &ps);
    RoomReport {
        room_id: room.id,
        layout_id: l.id,
        material_id: l.material_id.clone(),
        full: c.full,
        cut: c.cut,
        reused: c.reused,
        waste_mm2: c.waste,
        order_count: c.order_count,
        order_mm2: c.order_area,
        laid_mm2: c.laid_area,
        small_cuts: c
            .small_cuts
            .iter()
            .map(|&i| SmallCut {
                width: ps[i].width(),
                at: ps[i].center(),
            })
            .collect(),
    }
}

impl Query<Workspace> for LayoutReport {
    fn run(&self, input: ReportInput, ws: &Workspace) -> Result<ReportOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let rooms = p
            .levels
            .iter()
            .flat_map(|level| {
                level
                    .floor_layouts
                    .iter()
                    .filter(|l| input.room_id.is_none_or(|id| id == l.room_id))
                    .filter_map(|l| of_room(level, l.room_id))
            })
            .map(|(l, r)| report(l, r))
            .collect();
        Ok(ReportOutput { rooms })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(LayoutSet)?;
    reg.register_mutation(LayoutClear)?;
    reg.register_mutation(LayoutRestore)?;
    reg.register_query(LayoutReport)
}
