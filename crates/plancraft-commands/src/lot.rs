//! Lots : `lot.create`, `lot.update`, `lot.delete`, `lot.assign_rooms`, `lot.report` et
//! `lot.restore` (S05.5).
//!
//! Un lot regroupe des pièces d'un ou de plusieurs niveaux (REQ-05). Le rattachement est porté
//! par la pièce (`Room::lot_id`) : une pièce n'est que dans un seul lot (REQ-04), et une pièce qui
//! disparaît à une fusion emporte son rattachement tandis que la pièce conservée garde le sien
//! (REQ-11), sans code de plus. Le rapport reprend les surfaces de S05.2 sans les recalculer
//! autrement (`surface::report`).
//!
//! Annulation : chaque commande rend un `lot.restore` qui remet la liste des lots et le lot des
//! pièces touchées.

use std::collections::BTreeMap;

use plancraft_model::{Lot, LotKind, Project, ProjectId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::file::Nothing;
use crate::project::Workspace;
use crate::surface::{report, ReportPhase};
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

/// Palette de la vue Lots (S05.5/REQ-10) : couleurs franches et distinctes, données dans l'ordre
/// des lots du projet quand un lot n'a pas de couleur à lui.
pub const PALETTE: [&str; 10] = [
    "#E63946", "#2A9D8F", "#F4A261", "#457B9D", "#8E44AD", "#43AA8B", "#F9C74F", "#D81B60",
    "#277DA1", "#90BE6D",
];

/// Couleur `#rrggbb` d'un lot dans la vue Lots : la sienne, sinon celle de la palette selon son
/// rang dans le projet.
pub fn color(p: &Project, lot: &Lot) -> String {
    lot.color.clone().unwrap_or_else(|| {
        let i = p.lots.iter().position(|l| l.id == lot.id).unwrap_or(0);
        PALETTE[i % PALETTE.len()].to_owned()
    })
}

pub(crate) fn lot_not_found(id: ProjectId) -> CommandError {
    CommandError::new("lot_not_found")
        .param("lot_id", id.to_string())
        .at("/lot_id")
}

fn number_taken(number: &str) -> CommandError {
    CommandError::new("lot_number_taken")
        .param("number", number.to_owned())
        .at("/number")
}

/// Numéro nettoyé, refusé s'il est vide ou déjà pris par un autre lot (REQ-06).
fn check_number(
    p: &Project,
    command: &str,
    number: &str,
    except: Option<ProjectId>,
) -> Result<String, CommandError> {
    let n = number.trim();
    if n.is_empty() {
        return Err(crate::wall::invalid(command, "/number"));
    }
    if p.lots.iter().any(|l| l.number == n && Some(l.id) != except) {
        return Err(number_taken(n));
    }
    Ok(n.to_owned())
}

/// Nom nettoyé ; vide : pas de nom.
fn clean_name(name: Option<String>) -> Option<String> {
    name.map(|n| n.trim().to_owned()).filter(|n| !n.is_empty())
}

/// Lot de chaque pièce désignée, tel qu'il est.
fn assignments(p: &Project, rooms: impl IntoIterator<Item = ProjectId>) -> Rooms {
    let mut out = Rooms::new();
    for id in rooms {
        if let Some(r) = p.levels.iter().flat_map(|l| &l.rooms).find(|r| r.id == id) {
            out.insert(id, r.lot_id);
        }
    }
    out
}

/// Inverse : lots et rattachements d'avant.
fn restore(doc: &str, lots: Vec<Lot>, rooms: Rooms) -> Inverse {
    Inverse::new(
        LotRestore::NAME,
        RestoreInput {
            doc: doc.to_owned(),
            lots,
            rooms,
        },
    )
}

/// Lot de chaque pièce, par identifiant de pièce ; `null` : pièce sans lot.
pub type Rooms = BTreeMap<ProjectId, Option<ProjectId>>;

#[derive(Debug, Serialize, JsonSchema)]
pub struct LotOutput {
    pub lot_id: ProjectId,
}

// --- lot.create ------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateInput {
    /// Document visé.
    pub doc: String,
    /// Numéro, unique dans le projet (« 3 », « A12 »).
    #[schemars(length(min = 1))]
    pub number: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Nature : `dwelling` (logement), `professional` (local professionnel), `cellar`, `garage`,
    /// `parking` (stationnement), `annex`, `common_part` (partie commune).
    pub kind: LotKind,
    /// Couleur de la vue Lots `#rrggbb` ; absente : couleur de la palette.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(regex(pattern = r"^#[0-9a-fA-F]{6}$"))]
    pub color: Option<String>,
    /// Identifiant imposé (rejeu) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lot_id: Option<ProjectId>,
}

pub struct LotCreate;
impl CommandInfo for LotCreate {
    type Input = CreateInput;
    type Output = LotOutput;
    const NAME: &'static str = "lot.create";
    const SUMMARY_KEY: &'static str = "lot-create-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "lot_number_taken", "invalid_input"];
}

impl Mutation<Workspace> for LotCreate {
    fn run(&self, input: CreateInput, ws: &mut Workspace) -> Result<Done<LotOutput>, CommandError> {
        let id = input.lot_id.unwrap_or_else(|| ws.new_id());
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let number = check_number(p, Self::NAME, &input.number, None)?;
        if p.lots.iter().any(|l| l.id == id) {
            return Err(crate::wall::invalid(Self::NAME, "/lot_id"));
        }
        let before = p.lots.clone();
        p.lots.push(Lot {
            id,
            number,
            name: clean_name(input.name),
            kind: input.kind,
            color: input.color,
        });
        Ok(Done {
            output: LotOutput { lot_id: id },
            inverse: restore(&input.doc, before, Rooms::new()),
        })
    }

    /// Identifiant généré ajouté à l'entrée enregistrée : rétablir et rejouer redonnent le même.
    fn recorded_input(&self, input: &serde_json::Value, output: &LotOutput) -> serde_json::Value {
        let mut v = input.clone();
        v["lot_id"] = serde_json::to_value(output.lot_id).expect("identifiant");
        v
    }
}

// --- lot.update ------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateInput {
    /// Document visé.
    pub doc: String,
    pub lot_id: ProjectId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub number: Option<String>,
    /// Nom ; chaîne vide : retire le nom.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<LotKind>,
    /// Couleur de la vue Lots `#rrggbb`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(regex(pattern = r"^#[0-9a-fA-F]{6}$"))]
    pub color: Option<String>,
}

pub struct LotUpdate;
impl CommandInfo for LotUpdate {
    type Input = UpdateInput;
    type Output = LotOutput;
    const NAME: &'static str = "lot.update";
    const SUMMARY_KEY: &'static str = "lot-update-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "lot_not_found",
        "lot_number_taken",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for LotUpdate {
    fn run(&self, input: UpdateInput, ws: &mut Workspace) -> Result<Done<LotOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let i = p
            .lots
            .iter()
            .position(|l| l.id == input.lot_id)
            .ok_or_else(|| lot_not_found(input.lot_id))?;
        let number = input
            .number
            .as_deref()
            .map(|n| check_number(p, Self::NAME, n, Some(input.lot_id)))
            .transpose()?;
        let before = p.lots.clone();
        let lot = &mut p.lots[i];
        if let Some(n) = number {
            lot.number = n;
        }
        if input.name.is_some() {
            lot.name = clean_name(input.name);
        }
        if let Some(k) = input.kind {
            lot.kind = k;
        }
        if input.color.is_some() {
            lot.color = input.color;
        }
        Ok(Done {
            output: LotOutput {
                lot_id: input.lot_id,
            },
            inverse: restore(&input.doc, before, Rooms::new()),
        })
    }
}

// --- lot.delete ------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    /// Document visé.
    pub doc: String,
    pub lot_id: ProjectId,
}

pub struct LotDelete;
impl CommandInfo for LotDelete {
    type Input = DeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "lot.delete";
    const SUMMARY_KEY: &'static str = "lot-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "lot_not_found"];
}

impl Mutation<Workspace> for LotDelete {
    fn run(&self, input: DeleteInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        if !p.lots.iter().any(|l| l.id == input.lot_id) {
            return Err(lot_not_found(input.lot_id));
        }
        let before = p.lots.clone();
        let mut rooms = Rooms::new();
        // Ses pièces restent, sans lot (REQ-09).
        for r in p.levels.iter_mut().flat_map(|l| l.rooms.iter_mut()) {
            if r.lot_id == Some(input.lot_id) {
                rooms.insert(r.id, r.lot_id.take());
            }
        }
        p.lots.retain(|l| l.id != input.lot_id);
        Ok(Done {
            output: Nothing {},
            inverse: restore(&input.doc, before, rooms),
        })
    }
}

// --- lot.assign_rooms ------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AssignInput {
    /// Document visé.
    pub doc: String,
    pub lot_id: ProjectId,
    /// Pièces à rattacher, de n'importe quels niveaux ; une pièce d'un autre lot en est retirée.
    #[schemars(length(min = 1))]
    pub room_ids: Vec<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct AssignOutput {
    /// Pièces rattachées au lot.
    pub assigned: Vec<ProjectId>,
    /// Lots dont des pièces ont été retirées (REQ-04).
    pub moved_from: Vec<ProjectId>,
}

pub struct LotAssignRooms;
impl CommandInfo for LotAssignRooms {
    type Input = AssignInput;
    type Output = AssignOutput;
    const NAME: &'static str = "lot.assign_rooms";
    const SUMMARY_KEY: &'static str = "lot-assign-rooms-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "lot_not_found", "room_not_found"];
}

impl Mutation<Workspace> for LotAssignRooms {
    fn run(
        &self,
        input: AssignInput,
        ws: &mut Workspace,
    ) -> Result<Done<AssignOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        if !p.lots.iter().any(|l| l.id == input.lot_id) {
            return Err(lot_not_found(input.lot_id));
        }
        let before = assignments(p, input.room_ids.iter().copied());
        for (i, id) in input.room_ids.iter().enumerate() {
            if !before.contains_key(id) {
                return Err(CommandError::new("room_not_found")
                    .param("room_id", id.to_string())
                    .at(format!("/room_ids/{i}")));
            }
        }
        let mut assigned = Vec::new();
        let mut moved_from = Vec::new();
        for id in &input.room_ids {
            if assigned.contains(id) {
                continue;
            }
            assigned.push(*id);
            if let Some(old) = before[id].filter(|o| *o != input.lot_id) {
                if !moved_from.contains(&old) {
                    moved_from.push(old);
                }
            }
        }
        for r in p.levels.iter_mut().flat_map(|l| l.rooms.iter_mut()) {
            if before.contains_key(&r.id) {
                r.lot_id = Some(input.lot_id);
            }
        }
        Ok(Done {
            output: AssignOutput {
                assigned,
                moved_from,
            },
            inverse: restore(&input.doc, p.lots.clone(), before),
        })
    }
}

// --- lot.restore -----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé.
    pub doc: String,
    /// Lots du projet, tels quels.
    pub lots: Vec<Lot>,
    /// Lot à redonner à chaque pièce désignée ; les autres pièces ne changent pas.
    #[serde(default)]
    pub rooms: Rooms,
}

pub struct LotRestore;
impl CommandInfo for LotRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "lot.restore";
    const SUMMARY_KEY: &'static str = "lot-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}

impl Mutation<Workspace> for LotRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let rooms = assignments(p, input.rooms.keys().copied());
        for r in p.levels.iter_mut().flat_map(|l| l.rooms.iter_mut()) {
            if let Some(lot) = input.rooms.get(&r.id) {
                r.lot_id = *lot;
            }
        }
        let lots = std::mem::replace(&mut p.lots, input.lots);
        Ok(Done {
            output: Nothing {},
            inverse: restore(&input.doc, lots, rooms),
        })
    }
}

// --- lot.report ------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReportInput {
    /// Document visé.
    pub doc: String,
    /// Seulement ces lots ; par défaut tous.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lot_ids: Option<Vec<ProjectId>>,
}

/// Pièce d'un lot et ses surfaces (S05.2), en mm².
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct LotRoom {
    pub room_id: ProjectId,
    pub name: String,
    pub floor_mm2: f64,
    /// Absente sans règle de surface habitable pour le pays.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub habitable_mm2: Option<f64>,
    /// Pièce non fermée : hors des totaux.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub not_closed: bool,
}

/// Pièces d'un lot sur un niveau et leurs totaux (pièces fermées).
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct LotLevel {
    pub level_id: ProjectId,
    pub level_name: String,
    pub rooms: Vec<LotRoom>,
    pub floor_mm2: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub habitable_mm2: Option<f64>,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct LotReport {
    pub lot_id: ProjectId,
    pub number: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub kind: LotKind,
    /// Couleur de la vue Lots `#rrggbb`.
    pub color: String,
    /// Niveaux où le lot a des pièces, dans l'ordre des niveaux du projet.
    pub levels: Vec<LotLevel>,
    /// Totaux du lot, tous niveaux.
    pub floor_mm2: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub habitable_mm2: Option<f64>,
}

/// Pièce rattachée à aucun lot (REQ-08).
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct UnassignedRoom {
    pub room_id: ProjectId,
    pub level_id: ProjectId,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct ReportOutput {
    pub lots: Vec<LotReport>,
    pub unassigned_rooms: Vec<UnassignedRoom>,
}

pub struct LotReportCommand;
impl CommandInfo for LotReportCommand {
    type Input = ReportInput;
    type Output = ReportOutput;
    const NAME: &'static str = "lot.report";
    const SUMMARY_KEY: &'static str = "lot-report-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "lot_not_found"];
}

fn add(total: &mut Option<f64>, v: Option<f64>) {
    if let Some(v) = v {
        *total.get_or_insert(0.0) += v;
    }
}

/// Rapport des lots du projet `p` (REQ-07, REQ-08) : surfaces de `surface.report` (état
/// projeté) regroupées par lot puis par niveau.
pub fn lot_report(p: &Project, lot_ids: Option<&[ProjectId]>) -> ReportOutput {
    let surfaces = report(p, None, ReportPhase::Projected);
    let has_rule = surfaces.rule.is_some();
    let lot_of: BTreeMap<ProjectId, Option<ProjectId>> = p
        .levels
        .iter()
        .flat_map(|l| &l.rooms)
        .map(|r| {
            (
                r.id,
                r.lot_id.filter(|id| p.lots.iter().any(|l| l.id == *id)),
            )
        })
        .collect();
    let mut lots = Vec::new();
    for lot in p
        .lots
        .iter()
        .filter(|l| lot_ids.is_none_or(|ids| ids.contains(&l.id)))
    {
        let mut levels = Vec::new();
        let (mut floor, mut habitable) = (0.0, has_rule.then_some(0.0));
        for ls in &surfaces.levels {
            let rooms: Vec<LotRoom> = ls
                .rooms
                .iter()
                .filter(|r| lot_of.get(&r.room_id).copied().flatten() == Some(lot.id))
                .map(|r| LotRoom {
                    room_id: r.room_id,
                    name: r.name.clone(),
                    floor_mm2: r.floor_mm2,
                    habitable_mm2: r.habitable_mm2,
                    not_closed: r.not_closed,
                })
                .collect();
            if rooms.is_empty() {
                continue;
            }
            let (mut lf, mut lh) = (0.0, has_rule.then_some(0.0));
            for r in rooms.iter().filter(|r| !r.not_closed) {
                lf += r.floor_mm2;
                add(&mut lh, r.habitable_mm2);
            }
            floor += lf;
            add(&mut habitable, lh);
            levels.push(LotLevel {
                level_id: ls.level_id,
                level_name: ls.name.clone(),
                rooms,
                floor_mm2: lf,
                habitable_mm2: lh,
            });
        }
        lots.push(LotReport {
            lot_id: lot.id,
            number: lot.number.clone(),
            name: lot.name.clone(),
            kind: lot.kind,
            color: color(p, lot),
            levels,
            floor_mm2: floor,
            habitable_mm2: habitable,
        });
    }
    // Mêmes pièces que le rapport des surfaces (état projeté).
    let unassigned_rooms = surfaces
        .levels
        .iter()
        .flat_map(|l| l.rooms.iter().map(move |r| (l.level_id, r)))
        .filter(|(_, r)| lot_of.get(&r.room_id).copied().flatten().is_none())
        .map(|(level_id, r)| UnassignedRoom {
            room_id: r.room_id,
            level_id,
            name: r.name.clone(),
        })
        .collect();
    ReportOutput {
        lots,
        unassigned_rooms,
    }
}

impl Query<Workspace> for LotReportCommand {
    fn run(&self, input: ReportInput, ws: &Workspace) -> Result<ReportOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        if let Some(ids) = &input.lot_ids {
            for (i, id) in ids.iter().enumerate() {
                if !p.lots.iter().any(|l| l.id == *id) {
                    return Err(lot_not_found(*id).at(format!("/lot_ids/{i}")));
                }
            }
        }
        Ok(lot_report(p, input.lot_ids.as_deref()))
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(LotCreate)?;
    reg.register_mutation(LotUpdate)?;
    reg.register_mutation(LotDelete)?;
    reg.register_mutation(LotAssignRooms)?;
    reg.register_mutation(LotRestore)?;
    reg.register_query(LotReportCommand)
}
