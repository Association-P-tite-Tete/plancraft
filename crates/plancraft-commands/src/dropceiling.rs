//! Faux plafonds et coffrages (S04.6) : `dropceiling.create/update/delete/restore/list`,
//! `boxing.create/update/delete/restore/list`.
//!
//! Un faux plafond couvre une pièce (son contour suit la pièce) ou un contour libre, à une
//! hauteur au-dessus du plancher fini qui devient la hauteur sous plafond de la zone (REQ-02) ;
//! il doit rester sous le plafond porteur, épaisseur comprise (REQ-07). Un coffrage file une
//! section rectangulaire le long d'un tracé, sous le plafond porteur, dans l'angle d'un mur
//! (`against: "wall"`, à gauche du tracé) ou centré sous le plafond (`"ceiling"`, retombée).

use plancraft_geom::dropceiling::{boxing_bands, boxing_z, polygon_of, structural_at};
use plancraft_model::{
    Boxing, BoxingAgainst, DropCeiling, Level, Project, ProjectId, DEFAULT_DROP_CEILING_THICKNESS,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::file::Nothing;
use crate::project::Workspace;
use crate::wall::{invalid, level_not_found};
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

fn ceiling_not_found(id: ProjectId) -> CommandError {
    CommandError::new("ceiling_not_found")
        .param("ceiling_id", id.to_string())
        .at("/ceiling_id")
}

fn boxing_not_found(id: ProjectId) -> CommandError {
    CommandError::new("boxing_not_found")
        .param("boxing_id", id.to_string())
        .at("/boxing_id")
}

fn level_index(p: &Project, id: ProjectId) -> Result<usize, CommandError> {
    p.levels
        .iter()
        .position(|l| l.id == id)
        .ok_or_else(|| level_not_found(id))
}

fn find_ceiling(p: &Project, id: ProjectId) -> Option<(usize, usize)> {
    p.levels.iter().enumerate().find_map(|(li, l)| {
        l.drop_ceilings
            .iter()
            .position(|d| d.id == id)
            .map(|k| (li, k))
    })
}

fn find_boxing(p: &Project, id: ProjectId) -> Option<(usize, usize)> {
    p.levels
        .iter()
        .enumerate()
        .find_map(|(li, l)| l.boxings.iter().position(|b| b.id == id).map(|k| (li, k)))
}

/// Isolant le plus épais sur un faux plafond, en mm.
const MAX_INSULATION: f64 = 1000.0;

/// Plafond porteur le plus bas sous le contour couvert, en mm.
fn structural_min(p: &Project, level: &Level, d: &DropCeiling) -> f64 {
    polygon_of(level, d)
        .iter()
        .flatten()
        .map(|q| structural_at(p, level, *q))
        .fold(f64::INFINITY, f64::min)
}

/// Contrôle d'un faux plafond : cotes, matériau, contour, plafond porteur (REQ-07).
fn check_ceiling(
    command: &str,
    p: &Project,
    level: &Level,
    d: &DropCeiling,
) -> Result<(), CommandError> {
    let pos = |v: f64| v.is_finite() && v > 0.0;
    if !pos(d.height) {
        return Err(invalid(command, "/height"));
    }
    if !pos(d.thickness) {
        return Err(invalid(command, "/thickness"));
    }
    if !(0.0..=MAX_INSULATION).contains(&d.insulation) {
        return Err(invalid(command, "/insulation"));
    }
    if let Some(m) = &d.type_id {
        if !crate::material::exists(p, m) {
            return Err(invalid(command, "/type_id"));
        }
    }
    let region = polygon_of(level, d);
    if plancraft_geom::slabs::area(region) < 1.0 {
        return Err(invalid(command, "/points"));
    }
    let s = structural_min(p, level, d);
    let depth = d.thickness + d.insulation;
    if d.height + depth > s + 1e-6 {
        return Err(CommandError::new("above_structural_ceiling")
            .param("height", d.height)
            .param("thickness", depth)
            .param("structural", s)
            .at("/height"));
    }
    Ok(())
}

/// Tracé valide : au moins deux points, segments non nuls (REQ-03).
fn check_path(points: &[[f64; 2]]) -> Result<(), CommandError> {
    let ok = points.len() >= 2
        && points.iter().all(|q| q[0].is_finite() && q[1].is_finite())
        && points
            .windows(2)
            .all(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]) > 1e-6);
    if ok {
        Ok(())
    } else {
        Err(CommandError::new("invalid_path").at("/points"))
    }
}

fn check_boxing(command: &str, b: &Boxing) -> Result<(), CommandError> {
    check_path(&b.points)?;
    let pos = |v: f64| v.is_finite() && v > 0.0;
    if !pos(b.width) {
        return Err(invalid(command, "/section/width"));
    }
    if !pos(b.height) {
        return Err(invalid(command, "/section/height"));
    }
    Ok(())
}

// --- dropceiling.create ----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateInput {
    /// Document visé.
    pub doc: String,
    /// Pièce couverte ; sinon `level_id` et `points`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room_id: Option<ProjectId>,
    /// Niveau d'un contour libre.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
    /// Contour libre `[[x, y], …]` en mm (au moins trois points).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub points: Option<Vec<[f64; 2]>>,
    /// Hauteur de la sous-face en mm depuis le plancher fini.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub height: f64,
    /// Épaisseur en mm (défaut 50).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub thickness: Option<f64>,
    /// Matériau de la sous-face (défaut : plaque de plâtre).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub type_id: Option<String>,
    /// Épaisseur en mm d'isolant (laine minérale) posé sur le faux plafond, au plus 1000 ; 0 :
    /// aucun. Il compte dans le rapport et le contrôle thermiques.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0, max = 1000.0))]
    pub insulation: Option<f64>,
    /// Identifiant imposé (rejeu) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ceiling_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CeilingOutput {
    pub ceiling_id: ProjectId,
}

pub struct DropCeilingCreate;
impl CommandInfo for DropCeilingCreate {
    type Input = CreateInput;
    type Output = CeilingOutput;
    const NAME: &'static str = "dropceiling.create";
    const SUMMARY_KEY: &'static str = "dropceiling-create-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "room_not_found",
        "level_not_found",
        "above_structural_ceiling",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for DropCeilingCreate {
    fn run(
        &self,
        input: CreateInput,
        ws: &mut Workspace,
    ) -> Result<Done<CeilingOutput>, CommandError> {
        let id = match input.ceiling_id {
            Some(id) => id,
            None => ws.new_id(),
        };
        let p = &mut ws.doc_mut(&input.doc)?.project;
        if find_ceiling(p, id).is_some() {
            return Err(invalid(Self::NAME, "/ceiling_id"));
        }
        let (li, polygon) = match (input.room_id, &input.points) {
            (Some(rid), None) => p
                .levels
                .iter()
                .enumerate()
                .find_map(|(li, l)| {
                    l.rooms
                        .iter()
                        .find(|r| r.id == rid)
                        .map(|r| (li, r.polygon.clone()))
                })
                .ok_or_else(|| {
                    CommandError::new("room_not_found")
                        .param("room_id", rid.to_string())
                        .at("/room_id")
                })?,
            (None, Some(pts)) => {
                let lid = input
                    .level_id
                    .ok_or_else(|| invalid(Self::NAME, "/level_id"))?;
                if pts.len() < 3 || pts.iter().any(|q| !(q[0].is_finite() && q[1].is_finite())) {
                    return Err(invalid(Self::NAME, "/points"));
                }
                (level_index(p, lid)?, vec![pts.clone()])
            }
            _ => return Err(invalid(Self::NAME, "/room_id")),
        };
        let d = DropCeiling {
            id,
            room_id: input.room_id,
            polygon,
            height: input.height,
            thickness: input.thickness.unwrap_or(DEFAULT_DROP_CEILING_THICKNESS),
            type_id: input.type_id,
            insulation: input.insulation.unwrap_or(0.0),
        };
        check_ceiling(Self::NAME, p, &p.levels[li], &d)?;
        p.levels[li].drop_ceilings.push(d);
        Ok(Done {
            output: CeilingOutput { ceiling_id: id },
            inverse: Inverse::new(
                DropCeilingDelete::NAME,
                CeilingIdInput {
                    doc: input.doc,
                    ceiling_id: id,
                },
            ),
        })
    }

    fn recorded_input(&self, input: &Value, output: &CeilingOutput) -> Value {
        let mut v = input.clone();
        v["ceiling_id"] = serde_json::to_value(output.ceiling_id).expect("identifiant");
        v
    }
}

// --- dropceiling.update ----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateInput {
    /// Document visé.
    pub doc: String,
    pub ceiling_id: ProjectId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub height: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub thickness: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub type_id: Option<String>,
    /// Épaisseur en mm d'isolant (laine minérale) posé sur le faux plafond, au plus 1000 ; 0 :
    /// aucun. Il compte dans le rapport et le contrôle thermiques.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0, max = 1000.0))]
    pub insulation: Option<f64>,
    /// Nouveau contour libre (détache le faux plafond de sa pièce).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub points: Option<Vec<[f64; 2]>>,
}

pub struct DropCeilingUpdate;
impl CommandInfo for DropCeilingUpdate {
    type Input = UpdateInput;
    type Output = CeilingOutput;
    const NAME: &'static str = "dropceiling.update";
    const SUMMARY_KEY: &'static str = "dropceiling-update-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "ceiling_not_found",
        "above_structural_ceiling",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for DropCeilingUpdate {
    fn run(
        &self,
        input: UpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<CeilingOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, k) =
            find_ceiling(p, input.ceiling_id).ok_or_else(|| ceiling_not_found(input.ceiling_id))?;
        let before = p.levels[li].drop_ceilings[k].clone();
        let mut d = before.clone();
        d.height = input.height.unwrap_or(d.height);
        d.thickness = input.thickness.unwrap_or(d.thickness);
        d.insulation = input.insulation.unwrap_or(d.insulation);
        if input.type_id.is_some() {
            d.type_id = input.type_id;
        }
        if let Some(pts) = input.points {
            if pts.len() < 3 {
                return Err(invalid(Self::NAME, "/points"));
            }
            d.room_id = None;
            d.polygon = vec![pts];
        } else if d.room_id.is_some() {
            // Copie à jour du contour suivi.
            d.polygon = polygon_of(&p.levels[li], &before).clone();
        }
        check_ceiling(Self::NAME, p, &p.levels[li], &d)?;
        p.levels[li].drop_ceilings[k] = d;
        Ok(Done {
            output: CeilingOutput {
                ceiling_id: before.id,
            },
            inverse: Inverse::new(
                DropCeilingRestore::NAME,
                CeilingRestoreInput {
                    doc: input.doc,
                    level_id: p.levels[li].id,
                    index: Some(k),
                    ceiling: before,
                },
            ),
        })
    }
}

/// Étape d'annulation qui remet un faux plafond à sa place `index`.
pub(crate) fn restore_inverse(
    doc: &str,
    level_id: ProjectId,
    index: usize,
    ceiling: DropCeiling,
) -> Inverse {
    Inverse::new(
        DropCeilingRestore::NAME,
        CeilingRestoreInput {
            doc: doc.to_owned(),
            level_id,
            index: Some(index),
            ceiling,
        },
    )
}

// --- dropceiling.delete ----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CeilingIdInput {
    /// Document visé.
    pub doc: String,
    pub ceiling_id: ProjectId,
}

pub struct DropCeilingDelete;
impl CommandInfo for DropCeilingDelete {
    type Input = CeilingIdInput;
    type Output = Nothing;
    const NAME: &'static str = "dropceiling.delete";
    const SUMMARY_KEY: &'static str = "dropceiling-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "ceiling_not_found"];
}

impl Mutation<Workspace> for DropCeilingDelete {
    fn run(
        &self,
        input: CeilingIdInput,
        ws: &mut Workspace,
    ) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, k) =
            find_ceiling(p, input.ceiling_id).ok_or_else(|| ceiling_not_found(input.ceiling_id))?;
        let d = p.levels[li].drop_ceilings.remove(k);
        Ok(Done {
            output: Nothing {},
            inverse: Inverse::new(
                DropCeilingRestore::NAME,
                CeilingRestoreInput {
                    doc: input.doc,
                    level_id: p.levels[li].id,
                    index: Some(k),
                    ceiling: d,
                },
            ),
        })
    }
}

// --- dropceiling.restore ---------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CeilingRestoreInput {
    /// Document visé.
    pub doc: String,
    pub level_id: ProjectId,
    /// Rang parmi les faux plafonds du niveau ; par défaut à la fin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<usize>,
    /// Faux plafond complet : remplace celui de même identifiant, ou est remis au rang donné.
    pub ceiling: DropCeiling,
}

pub struct DropCeilingRestore;
impl CommandInfo for DropCeilingRestore {
    type Input = CeilingRestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "dropceiling.restore";
    const SUMMARY_KEY: &'static str = "dropceiling-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found", "invalid_input"];
}

impl Mutation<Workspace> for DropCeilingRestore {
    fn run(
        &self,
        input: CeilingRestoreInput,
        ws: &mut Workspace,
    ) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let li = level_index(p, input.level_id)?;
        let id = input.ceiling.id;
        let existing = find_ceiling(p, id);
        if existing.is_some_and(|(l, _)| l != li) {
            return Err(invalid(Self::NAME, "/ceiling/id"));
        }
        let list = &mut p.levels[li].drop_ceilings;
        let inverse = match existing.map(|e| e.1) {
            Some(k) => {
                let before = std::mem::replace(&mut list[k], input.ceiling);
                Inverse::new(
                    Self::NAME,
                    CeilingRestoreInput {
                        doc: input.doc,
                        level_id: input.level_id,
                        index: Some(k),
                        ceiling: before,
                    },
                )
            }
            None => {
                let at = input.index.unwrap_or(usize::MAX).min(list.len());
                list.insert(at, input.ceiling);
                Inverse::new(
                    DropCeilingDelete::NAME,
                    CeilingIdInput {
                        doc: input.doc,
                        ceiling_id: id,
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

// --- dropceiling.list ------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Document visé.
    pub doc: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedCeiling {
    pub ceiling_id: ProjectId,
    pub level_id: ProjectId,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub room_id: Option<ProjectId>,
    /// Contour couvert (celui de la pièce suivie).
    pub polygon: Vec<Vec<[f64; 2]>>,
    /// Hauteur sous faux plafond en mm.
    pub height: f64,
    pub thickness: f64,
    /// Matériau de la sous-face.
    pub type_id: String,
    /// Isolant posé dessus, en mm.
    pub insulation: f64,
    /// Surface couverte en m².
    pub area_m2: f64,
    /// Plafond porteur le plus bas au-dessus, en mm.
    pub structural_height: f64,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    pub ceilings: Vec<ListedCeiling>,
}

pub struct DropCeilingList;
impl CommandInfo for DropCeilingList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "dropceiling.list";
    const SUMMARY_KEY: &'static str = "dropceiling-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

/// Matériau par défaut d'un faux plafond.
pub const DEFAULT_CEILING_MATERIAL: &str = "plasterboard";

impl Query<Workspace> for DropCeilingList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        if let Some(id) = input.level_id {
            level_index(p, id)?;
        }
        let mut ceilings = Vec::new();
        for l in p
            .levels
            .iter()
            .filter(|l| input.level_id.is_none_or(|id| id == l.id))
        {
            for d in &l.drop_ceilings {
                let polygon = polygon_of(l, d).clone();
                ceilings.push(ListedCeiling {
                    ceiling_id: d.id,
                    level_id: l.id,
                    room_id: d.room_id,
                    area_m2: plancraft_geom::slabs::area(&polygon) / 1e6,
                    polygon,
                    height: d.height,
                    thickness: d.thickness,
                    type_id: d
                        .type_id
                        .clone()
                        .unwrap_or_else(|| DEFAULT_CEILING_MATERIAL.to_owned()),
                    insulation: d.insulation,
                    structural_height: structural_min(p, l, d),
                });
            }
        }
        Ok(ListOutput { ceilings })
    }
}

// --- boxing.* --------------------------------------------------------------------------------

/// Section d'un coffrage, en mm.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Section {
    /// Largeur en mm (en plan).
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub width: f64,
    /// Hauteur en mm (retombée sous le plafond).
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub height: f64,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BoxingCreateInput {
    /// Document visé.
    pub doc: String,
    pub level_id: ProjectId,
    /// Tracé `[[x, y], …]` en mm (au moins deux points).
    pub points: Vec<[f64; 2]>,
    pub section: Section,
    /// `wall` : dans l'angle mur-plafond, à gauche du tracé ; `ceiling` : centré sous le plafond.
    pub against: BoxingAgainst,
    /// Identifiant imposé (rejeu) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boxing_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct BoxingOutput {
    pub boxing_id: ProjectId,
}

pub struct BoxingCreate;
impl CommandInfo for BoxingCreate {
    type Input = BoxingCreateInput;
    type Output = BoxingOutput;
    const NAME: &'static str = "boxing.create";
    const SUMMARY_KEY: &'static str = "boxing-create-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "level_not_found",
        "invalid_path",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for BoxingCreate {
    fn run(
        &self,
        input: BoxingCreateInput,
        ws: &mut Workspace,
    ) -> Result<Done<BoxingOutput>, CommandError> {
        let id = match input.boxing_id {
            Some(id) => id,
            None => ws.new_id(),
        };
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let li = level_index(p, input.level_id)?;
        if find_boxing(p, id).is_some() {
            return Err(invalid(Self::NAME, "/boxing_id"));
        }
        let b = Boxing {
            id,
            points: input.points,
            width: input.section.width,
            height: input.section.height,
            against: input.against,
        };
        check_boxing(Self::NAME, &b)?;
        p.levels[li].boxings.push(b);
        Ok(Done {
            output: BoxingOutput { boxing_id: id },
            inverse: Inverse::new(
                BoxingDelete::NAME,
                BoxingIdInput {
                    doc: input.doc,
                    boxing_id: id,
                },
            ),
        })
    }

    fn recorded_input(&self, input: &Value, output: &BoxingOutput) -> Value {
        let mut v = input.clone();
        v["boxing_id"] = serde_json::to_value(output.boxing_id).expect("identifiant");
        v
    }
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BoxingUpdateInput {
    /// Document visé.
    pub doc: String,
    pub boxing_id: ProjectId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub points: Option<Vec<[f64; 2]>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<Section>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub against: Option<BoxingAgainst>,
}

pub struct BoxingUpdate;
impl CommandInfo for BoxingUpdate {
    type Input = BoxingUpdateInput;
    type Output = BoxingOutput;
    const NAME: &'static str = "boxing.update";
    const SUMMARY_KEY: &'static str = "boxing-update-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "boxing_not_found",
        "invalid_path",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for BoxingUpdate {
    fn run(
        &self,
        input: BoxingUpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<BoxingOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, k) =
            find_boxing(p, input.boxing_id).ok_or_else(|| boxing_not_found(input.boxing_id))?;
        let before = p.levels[li].boxings[k].clone();
        let mut b = before.clone();
        if let Some(pts) = input.points {
            b.points = pts;
        }
        if let Some(s) = input.section {
            b.width = s.width;
            b.height = s.height;
        }
        b.against = input.against.unwrap_or(b.against);
        check_boxing(Self::NAME, &b)?;
        p.levels[li].boxings[k] = b;
        Ok(Done {
            output: BoxingOutput {
                boxing_id: before.id,
            },
            inverse: Inverse::new(
                BoxingRestore::NAME,
                BoxingRestoreInput {
                    doc: input.doc,
                    level_id: p.levels[li].id,
                    index: Some(k),
                    boxing: before,
                },
            ),
        })
    }
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BoxingIdInput {
    /// Document visé.
    pub doc: String,
    pub boxing_id: ProjectId,
}

pub struct BoxingDelete;
impl CommandInfo for BoxingDelete {
    type Input = BoxingIdInput;
    type Output = Nothing;
    const NAME: &'static str = "boxing.delete";
    const SUMMARY_KEY: &'static str = "boxing-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "boxing_not_found"];
}

impl Mutation<Workspace> for BoxingDelete {
    fn run(&self, input: BoxingIdInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, k) =
            find_boxing(p, input.boxing_id).ok_or_else(|| boxing_not_found(input.boxing_id))?;
        let b = p.levels[li].boxings.remove(k);
        Ok(Done {
            output: Nothing {},
            inverse: Inverse::new(
                BoxingRestore::NAME,
                BoxingRestoreInput {
                    doc: input.doc,
                    level_id: p.levels[li].id,
                    index: Some(k),
                    boxing: b,
                },
            ),
        })
    }
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BoxingRestoreInput {
    /// Document visé.
    pub doc: String,
    pub level_id: ProjectId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<usize>,
    /// Coffrage complet : remplace celui de même identifiant, ou est remis au rang donné.
    pub boxing: Boxing,
}

pub struct BoxingRestore;
impl CommandInfo for BoxingRestore {
    type Input = BoxingRestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "boxing.restore";
    const SUMMARY_KEY: &'static str = "boxing-restore-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "level_not_found",
        "invalid_path",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for BoxingRestore {
    fn run(
        &self,
        input: BoxingRestoreInput,
        ws: &mut Workspace,
    ) -> Result<Done<Nothing>, CommandError> {
        check_boxing(Self::NAME, &input.boxing)?;
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let li = level_index(p, input.level_id)?;
        let id = input.boxing.id;
        let existing = find_boxing(p, id);
        if existing.is_some_and(|(l, _)| l != li) {
            return Err(invalid(Self::NAME, "/boxing/id"));
        }
        let list = &mut p.levels[li].boxings;
        let inverse = match existing.map(|e| e.1) {
            Some(k) => {
                let before = std::mem::replace(&mut list[k], input.boxing);
                Inverse::new(
                    Self::NAME,
                    BoxingRestoreInput {
                        doc: input.doc,
                        level_id: input.level_id,
                        index: Some(k),
                        boxing: before,
                    },
                )
            }
            None => {
                let at = input.index.unwrap_or(usize::MAX).min(list.len());
                list.insert(at, input.boxing);
                Inverse::new(
                    BoxingDelete::NAME,
                    BoxingIdInput {
                        doc: input.doc,
                        boxing_id: id,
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

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedBoxing {
    pub boxing_id: ProjectId,
    pub level_id: ProjectId,
    pub points: Vec<[f64; 2]>,
    pub width: f64,
    pub height: f64,
    pub against: BoxingAgainst,
    /// Longueur du tracé en m.
    pub length_m: f64,
    /// Surface des faces vues en m² (dessous et côtés).
    pub face_area_m2: f64,
    /// Altitudes `[bas, haut]` au-dessus du plancher fini, en mm.
    pub z: [f64; 2],
    /// Emprise en plan, un rectangle par segment.
    pub outline: Vec<Vec<[f64; 2]>>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct BoxingListOutput {
    pub boxings: Vec<ListedBoxing>,
}

pub struct BoxingList;
impl CommandInfo for BoxingList {
    type Input = ListInput;
    type Output = BoxingListOutput;
    const NAME: &'static str = "boxing.list";
    const SUMMARY_KEY: &'static str = "boxing-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

impl Query<Workspace> for BoxingList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<BoxingListOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        if let Some(id) = input.level_id {
            level_index(p, id)?;
        }
        let mut boxings = Vec::new();
        for l in p
            .levels
            .iter()
            .filter(|l| input.level_id.is_none_or(|id| id == l.id))
        {
            for b in &l.boxings {
                boxings.push(ListedBoxing {
                    boxing_id: b.id,
                    level_id: l.id,
                    points: b.points.clone(),
                    width: b.width,
                    height: b.height,
                    against: b.against,
                    length_m: b.length() / 1000.0,
                    face_area_m2: b.length() * b.face_width() / 1e6,
                    z: boxing_z(p, l, b),
                    outline: boxing_bands(b),
                });
            }
        }
        Ok(BoxingListOutput { boxings })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(DropCeilingCreate)?;
    reg.register_mutation(DropCeilingUpdate)?;
    reg.register_mutation(DropCeilingDelete)?;
    reg.register_mutation(DropCeilingRestore)?;
    reg.register_query(DropCeilingList)?;
    reg.register_mutation(BoxingCreate)?;
    reg.register_mutation(BoxingUpdate)?;
    reg.register_mutation(BoxingDelete)?;
    reg.register_mutation(BoxingRestore)?;
    reg.register_query(BoxingList)
}
