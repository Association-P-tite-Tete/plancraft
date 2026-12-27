//! Tableaux et circuits électriques (S08.3) : `elec.panel.*`, `elec.circuit.*`.
//!
//! Un tableau est posé sur un niveau ; il porte ses équipements (interrupteurs différentiels,
//! parafoudre, protection de recharge de véhicule, contacteur jour/nuit, coffret de
//! communication) et ses circuits. Un circuit a un usage, une section et un calibre, au plus un
//! différentiel du même tableau, et ses appareils (S08.1, sur n'importe quel niveau) : un appareil
//! n'appartient qu'à un circuit (REQ-04). Les numéros de circuit sont donnés dans l'ordre de
//! création et jamais redonnés (REQ-08).
//!
//! Section, calibre et nombre maximal de points par usage viennent du référentiel de règles
//! (`<pays>.electrical.circuits`, INV-7). Le schéma unifilaire (REQ-07) est calculé à la lecture :
//! l'identifiant du tableau sert d'identifiant de vue (feuilles, `view.render`).

use std::collections::BTreeMap;

use plancraft_model::{
    CircuitUsage, ElecCircuit, ElecKind, ElecPanel, PanelEquipment, PanelEquipmentKind, Project,
    ProjectId, RcdType,
};
use plancraft_rules::{Referential, Resolved, RuleWarning};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::file::Nothing;
use crate::project::Workspace;
use crate::wall::{invalid, level_not_found};
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

/// Rangées d'un tableau sans précision.
pub const DEFAULT_ROWS: u32 = 1;
/// Sensibilité d'un différentiel sans précision, en mA.
pub const DEFAULT_RCD_SENSITIVITY_MA: u32 = 30;
/// Calibre d'un différentiel sans précision, en A.
pub const DEFAULT_RCD_RATING_A: f64 = 40.0;

fn panel_not_found(id: ProjectId) -> CommandError {
    CommandError::new("panel_not_found")
        .param("panel_id", id.to_string())
        .at("/panel_id")
}

fn circuit_not_found(id: ProjectId) -> CommandError {
    CommandError::new("circuit_not_found")
        .param("circuit_id", id.to_string())
        .at("/circuit_id")
}

fn equipment_not_found(id: ProjectId) -> CommandError {
    CommandError::new("equipment_not_found")
        .param("equipment_id", id.to_string())
        .at("/equipment_id")
}

fn device_not_found(id: ProjectId, i: usize) -> CommandError {
    CommandError::new("device_not_found")
        .param("device_id", id.to_string())
        .at(format!("/device_ids/{i}"))
}

fn name_of<T: Serialize>(v: T) -> String {
    serde_json::to_value(v)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// L'appareil est-il un point d'utilisation compté sur son circuit (REQ-11) : point lumineux,
/// prise, sortie spécialisée ? Les commandes, prises de communication, coffrets et détecteurs ne
/// le sont pas. Exception pour les commandes de volet : voir [`points`].
pub fn is_point(kind: ElecKind) -> bool {
    use ElecKind::*;
    matches!(
        kind,
        CeilingLight
            | WallLight
            | Spotlight
            | BattenLight
            | WaterproofLight
            | Socket
            | SwitchedSocket
            | WaterproofSocket
            | UsbSocket
            | Socket32a
            | CableOutlet
            | Hob
            | Oven
            | WashingMachine
            | Dishwasher
            | Dryer
            | WaterHeater
            | HeatingOutlet
            | EvCharger
            | Ventilation
    )
}

/// Appareil électrique `id` du projet : (niveau, appareil).
fn device(p: &Project, id: ProjectId) -> Option<&plancraft_model::ElecDevice> {
    p.levels
        .iter()
        .flat_map(|l| l.electrical_devices.iter())
        .find(|d| d.id == id)
}

/// Circuit d'un appareil, et son tableau.
pub fn circuit_of(p: &Project, device: ProjectId) -> Option<(&ElecPanel, &ElecCircuit)> {
    p.electrical_panels.iter().find_map(|panel| {
        panel
            .circuits
            .iter()
            .find(|c| c.devices.contains(&device))
            .map(|c| (panel, c))
    })
}

/// Rang du tableau `id`.
fn find_panel(p: &Project, id: ProjectId) -> Result<usize, CommandError> {
    p.electrical_panels
        .iter()
        .position(|x| x.id == id)
        .ok_or_else(|| panel_not_found(id))
}

/// Tableau et rang du circuit `id`.
fn find_circuit(p: &Project, id: ProjectId) -> Result<(usize, usize), CommandError> {
    p.electrical_panels
        .iter()
        .enumerate()
        .find_map(|(pi, x)| {
            x.circuits
                .iter()
                .position(|c| c.id == id)
                .map(|ci| (pi, ci))
        })
        .ok_or_else(|| circuit_not_found(id))
}

/// Le différentiel `rcd` existe-t-il dans le tableau (REQ-05) ?
fn check_rcd(panel: &ElecPanel, rcd: Option<ProjectId>, command: &str) -> Result<(), CommandError> {
    match rcd {
        Some(id)
            if !panel
                .equipment
                .iter()
                .any(|e| e.id == id && e.kind == PanelEquipmentKind::Rcd) =>
        {
            Err(invalid(command, "/rcd_id"))
        }
        _ => Ok(()),
    }
}

fn positive(command: &str, field: &str, v: Option<f64>) -> Result<(), CommandError> {
    match v {
        Some(x) if !x.is_finite() || x <= 0.0 => Err(invalid(command, field)),
        _ => Ok(()),
    }
}

// --- Référentiel -----------------------------------------------------------------------------

fn rule<'a>(p: &Project) -> Option<Resolved<'a>> {
    Referential::builtin()
        .find(
            &p.locale.jurisdiction,
            "electrical",
            "circuits",
            p.reference_date(),
        )
        .ok()
}

/// Les prises en petite section ont leur propre maximum (paramètres `sockets_small_*`).
pub(crate) fn small_sockets(r: &Resolved<'_>, usage: CircuitUsage, section: f64) -> bool {
    usage == CircuitUsage::Sockets
        && r.number("sockets_small_section")
            .is_some_and(|s| section <= s + 1e-9)
}

/// Section et calibre proposés pour un usage (REQ-09), la section donnée choisissant le calibre
/// des prises en petite section.
pub(crate) fn proposed(
    r: &Resolved<'_>,
    usage: CircuitUsage,
    section: Option<f64>,
) -> (Option<f64>, Option<f64>) {
    let u = name_of(usage);
    let section = section.or_else(|| r.number(&format!("{u}_section")));
    let breaker = match section {
        Some(s) if small_sockets(r, usage, s) => r.number("sockets_small_breaker"),
        _ => r.number(&format!("{u}_breaker")),
    };
    (section, breaker)
}

/// Nombre maximal de points du circuit (REQ-11).
fn max_points(r: &Resolved<'_>, c: &ElecCircuit) -> Option<u32> {
    let key = if small_sockets(r, c.usage, c.section_mm2) {
        "sockets_small_max_points".to_owned()
    } else {
        format!("{}_max_points", name_of(c.usage))
    };
    r.number(&key).map(|v| v as u32)
}

/// Points du circuit : un par socle ou par point (un bloc de N prises compte N), et un par volet
/// sur un circuit de volets ([`shutter_points`]).
pub fn points(p: &Project, c: &ElecCircuit) -> u32 {
    if c.usage == CircuitUsage::Shutters {
        return shutter_points(p, c).0;
    }
    c.devices
        .iter()
        .filter_map(|id| device(p, *id))
        .filter(|d| is_point(d.kind))
        .map(|d| d.quantity)
        .sum()
}

/// Points d'un circuit de volets : le compte, et la part sûre (sorties de câble dessinées ou
/// reliées), égale au compte quand il est sûr.
///
/// Une commande reliée à des sorties de câble (`elec.link`) ne compte pas : ce sont elles qui
/// comptent, une fois chacune, même posées sur aucun circuit. Chaque commande non reliée est
/// supposée piloter une sortie non reliée du circuit, ou à défaut un volet non dessiné. Le compte
/// n'est pas sûr quand il repose sur un volet non dessiné, sauf pour une commande seule.
pub fn shutter_points(p: &Project, c: &ElecCircuit) -> (u32, u32) {
    let targets = |id: ProjectId| -> Vec<ProjectId> {
        crate::elec_link::live_links(p)
            .filter(|k| k.control_id == id)
            .map(|k| k.target_id)
            .collect()
    };
    let (mut known, mut unlinked_outlets, mut unlinked_controls) = (0, 0, 0);
    let mut elsewhere: Vec<ProjectId> = Vec::new();
    for d in c.devices.iter().filter_map(|id| device(p, *id)) {
        if d.kind == ElecKind::ShutterControl {
            let driven = targets(d.id);
            if driven.is_empty() {
                unlinked_controls += d.quantity;
            }
            for id in driven {
                if circuit_of(p, id).is_none() && !elsewhere.contains(&id) {
                    known += device(p, id).map_or(0, |x| x.quantity);
                    elsewhere.push(id);
                }
            }
        } else if is_point(d.kind) {
            let linked = crate::elec_link::live_links(p).any(|k| k.target_id == d.id);
            if linked || d.kind != ElecKind::CableOutlet {
                known += d.quantity;
            } else {
                unlinked_outlets += d.quantity;
            }
        }
    }
    let count = known + unlinked_outlets.max(unlinked_controls);
    let alone = known + unlinked_outlets == 0 && unlinked_controls == 1;
    let sure = if alone {
        count
    } else {
        known + unlinked_outlets
    };
    (count, sure)
}

// --- Annulation ------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    pub doc: String,
    /// Tableaux du projet, tels quels.
    pub panels: Vec<ElecPanel>,
}

fn restore(doc: String, panels: Vec<ElecPanel>) -> Inverse {
    Inverse::new(ElecPanelRestore::NAME, RestoreInput { doc, panels })
}

pub struct ElecPanelRestore;
impl CommandInfo for ElecPanelRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "elec.panel.restore";
    const SUMMARY_KEY: &'static str = "elec-panel-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}

impl Mutation<Workspace> for ElecPanelRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let before = std::mem::replace(&mut p.electrical_panels, input.panels);
        Ok(Done {
            output: Nothing {},
            inverse: restore(input.doc, before),
        })
    }
}

// --- elec.panel.create -----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PanelCreateInput {
    pub doc: String,
    pub level_id: ProjectId,
    /// Position en plan, en mm.
    pub point: [f64; 2],
    /// Nom ; défaut : nom traduit « Tableau » suivi de son rang.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Rangées de modules (défaut 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rows: Option<u32>,
    /// Tableau en gaine technique logement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gtl: Option<bool>,
    /// Identifiant imposé (rejeu) ; absent : nouvel identifiant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panel_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct PanelCreateOutput {
    pub panel_id: ProjectId,
    pub name: String,
}

pub struct ElecPanelCreate;
impl CommandInfo for ElecPanelCreate {
    type Input = PanelCreateInput;
    type Output = PanelCreateOutput;
    const NAME: &'static str = "elec.panel.create";
    const SUMMARY_KEY: &'static str = "elec-panel-create-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found", "invalid_input"];
}

impl Mutation<Workspace> for ElecPanelCreate {
    fn run(
        &self,
        input: PanelCreateInput,
        ws: &mut Workspace,
    ) -> Result<Done<PanelCreateOutput>, CommandError> {
        if input.point.iter().any(|v| !v.is_finite()) {
            return Err(invalid(Self::NAME, "/point"));
        }
        if input.rows == Some(0) {
            return Err(invalid(Self::NAME, "/rows"));
        }
        if input.name.as_deref().is_some_and(|n| n.trim().is_empty()) {
            return Err(invalid(Self::NAME, "/name"));
        }
        let fresh = ws.new_id();
        let p = &mut ws.doc_mut(&input.doc)?.project;
        if !p.levels.iter().any(|l| l.id == input.level_id) {
            return Err(level_not_found(input.level_id));
        }
        let id = input.panel_id.unwrap_or(fresh);
        if p.electrical_panels.iter().any(|x| x.id == id) {
            return Err(invalid(Self::NAME, "/panel_id"));
        }
        let name = input.name.unwrap_or_else(|| {
            let mut params = Map::new();
            params.insert("n".into(), (p.electrical_panels.len() + 1).into());
            crate::i18n::translate(
                &crate::notes::language(p),
                "elec-panel-default-name",
                &params,
            )
        });
        let before = p.electrical_panels.clone();
        p.electrical_panels.push(ElecPanel {
            id,
            name: name.clone(),
            level_id: input.level_id,
            point: input.point,
            rows: input.rows.unwrap_or(DEFAULT_ROWS),
            gtl: input.gtl.unwrap_or(false),
            equipment: Vec::new(),
            circuits: Vec::new(),
            circuit_counter: 0,
        });
        Ok(Done {
            output: PanelCreateOutput { panel_id: id, name },
            inverse: restore(input.doc, before),
        })
    }

    fn recorded_input(&self, input: &Value, output: &PanelCreateOutput) -> Value {
        let mut v = input.clone();
        v["panel_id"] = Value::String(output.panel_id.to_string());
        v["name"] = Value::String(output.name.clone());
        v
    }
}

// --- elec.panel.update -----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PanelUpdateInput {
    pub doc: String,
    pub panel_id: ProjectId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub point: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rows: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gtl: Option<bool>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct PanelIdOutput {
    pub panel_id: ProjectId,
}

pub struct ElecPanelUpdate;
impl CommandInfo for ElecPanelUpdate {
    type Input = PanelUpdateInput;
    type Output = PanelIdOutput;
    const NAME: &'static str = "elec.panel.update";
    const SUMMARY_KEY: &'static str = "elec-panel-update-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "panel_not_found",
        "level_not_found",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for ElecPanelUpdate {
    fn run(
        &self,
        input: PanelUpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<PanelIdOutput>, CommandError> {
        if input.rows == Some(0) {
            return Err(invalid(Self::NAME, "/rows"));
        }
        if input.name.as_deref().is_some_and(|n| n.trim().is_empty()) {
            return Err(invalid(Self::NAME, "/name"));
        }
        if input
            .point
            .is_some_and(|q| q.iter().any(|v| !v.is_finite()))
        {
            return Err(invalid(Self::NAME, "/point"));
        }
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let pi = find_panel(p, input.panel_id)?;
        if let Some(l) = input.level_id {
            if !p.levels.iter().any(|x| x.id == l) {
                return Err(level_not_found(l));
            }
        }
        let before = p.electrical_panels.clone();
        let x = &mut p.electrical_panels[pi];
        if let Some(n) = input.name {
            x.name = n;
        }
        if let Some(l) = input.level_id {
            x.level_id = l;
        }
        if let Some(q) = input.point {
            x.point = q;
        }
        if let Some(r) = input.rows {
            x.rows = r;
        }
        if let Some(g) = input.gtl {
            x.gtl = g;
        }
        Ok(Done {
            output: PanelIdOutput {
                panel_id: input.panel_id,
            },
            inverse: restore(input.doc, before),
        })
    }
}

// --- elec.panel.delete -----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PanelDeleteInput {
    pub doc: String,
    pub panel_id: ProjectId,
}

pub struct ElecPanelDelete;
impl CommandInfo for ElecPanelDelete {
    type Input = PanelDeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "elec.panel.delete";
    const SUMMARY_KEY: &'static str = "elec-panel-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "panel_not_found"];
}

impl Mutation<Workspace> for ElecPanelDelete {
    fn run(
        &self,
        input: PanelDeleteInput,
        ws: &mut Workspace,
    ) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let pi = find_panel(p, input.panel_id)?;
        let before = p.electrical_panels.clone();
        p.electrical_panels.remove(pi);
        Ok(Done {
            output: Nothing {},
            inverse: restore(input.doc, before),
        })
    }
}

// --- elec.panel.add_device -------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddDeviceInput {
    pub doc: String,
    pub panel_id: ProjectId,
    pub kind: PanelEquipmentKind,
    /// Type d'un différentiel (défaut `AC`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rcd_type: Option<RcdType>,
    /// Sensibilité d'un différentiel en mA (défaut 30).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sensitivity_ma: Option<u32>,
    /// Calibre en A (défaut 40 pour un différentiel).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rating_a: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Identifiant imposé (rejeu) ; absent : nouvel identifiant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equipment_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct AddDeviceOutput {
    pub equipment_id: ProjectId,
}

pub struct ElecPanelAddDevice;
impl CommandInfo for ElecPanelAddDevice {
    type Input = AddDeviceInput;
    type Output = AddDeviceOutput;
    const NAME: &'static str = "elec.panel.add_device";
    const SUMMARY_KEY: &'static str = "elec-panel-add-device-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "panel_not_found", "invalid_input"];
}

impl Mutation<Workspace> for ElecPanelAddDevice {
    fn run(
        &self,
        input: AddDeviceInput,
        ws: &mut Workspace,
    ) -> Result<Done<AddDeviceOutput>, CommandError> {
        positive(Self::NAME, "/rating_a", input.rating_a)?;
        if input.sensitivity_ma == Some(0) {
            return Err(invalid(Self::NAME, "/sensitivity_ma"));
        }
        let rcd = input.kind == PanelEquipmentKind::Rcd;
        if !rcd && (input.rcd_type.is_some() || input.sensitivity_ma.is_some()) {
            return Err(invalid(Self::NAME, "/kind"));
        }
        let fresh = ws.new_id();
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let pi = find_panel(p, input.panel_id)?;
        let id = input.equipment_id.unwrap_or(fresh);
        if p.electrical_panels
            .iter()
            .any(|x| x.equipment.iter().any(|e| e.id == id))
        {
            return Err(invalid(Self::NAME, "/equipment_id"));
        }
        let before = p.electrical_panels.clone();
        p.electrical_panels[pi].equipment.push(PanelEquipment {
            id,
            kind: input.kind,
            rcd_type: rcd.then(|| input.rcd_type.unwrap_or(RcdType::Ac)),
            sensitivity_ma: rcd.then(|| input.sensitivity_ma.unwrap_or(DEFAULT_RCD_SENSITIVITY_MA)),
            rating_a: input.rating_a.or(rcd.then_some(DEFAULT_RCD_RATING_A)),
            label: input.label,
        });
        Ok(Done {
            output: AddDeviceOutput { equipment_id: id },
            inverse: restore(input.doc, before),
        })
    }

    fn recorded_input(&self, input: &Value, output: &AddDeviceOutput) -> Value {
        let mut v = input.clone();
        v["equipment_id"] = Value::String(output.equipment_id.to_string());
        v
    }
}

// --- elec.panel.remove_device ----------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemoveDeviceInput {
    pub doc: String,
    pub equipment_id: ProjectId,
}

pub struct ElecPanelRemoveDevice;
impl CommandInfo for ElecPanelRemoveDevice {
    type Input = RemoveDeviceInput;
    type Output = Nothing;
    const NAME: &'static str = "elec.panel.remove_device";
    const SUMMARY_KEY: &'static str = "elec-panel-remove-device-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "equipment_not_found"];
}

impl Mutation<Workspace> for ElecPanelRemoveDevice {
    fn run(
        &self,
        input: RemoveDeviceInput,
        ws: &mut Workspace,
    ) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (pi, ei) = p
            .electrical_panels
            .iter()
            .enumerate()
            .find_map(|(pi, x)| {
                x.equipment
                    .iter()
                    .position(|e| e.id == input.equipment_id)
                    .map(|ei| (pi, ei))
            })
            .ok_or_else(|| equipment_not_found(input.equipment_id))?;
        let before = p.electrical_panels.clone();
        let panel = &mut p.electrical_panels[pi];
        panel.equipment.remove(ei);
        // Les circuits du différentiel retiré n'en ont plus.
        for c in &mut panel.circuits {
            if c.rcd_id == Some(input.equipment_id) {
                c.rcd_id = None;
            }
        }
        Ok(Done {
            output: Nothing {},
            inverse: restore(input.doc, before),
        })
    }
}

// --- elec.circuit.create ---------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CircuitCreateInput {
    pub doc: String,
    pub panel_id: ProjectId,
    pub usage: CircuitUsage,
    /// Section en mm² ; absente : celle du référentiel pour l'usage (REQ-09).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section_mm2: Option<f64>,
    /// Calibre en A ; absent : celui du référentiel pour l'usage et la section (REQ-09).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub breaker_a: Option<f64>,
    /// Différentiel du tableau qui protège le circuit (REQ-05).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rcd_id: Option<ProjectId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Identifiant imposé (rejeu) ; absent : nouvel identifiant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub circuit_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CircuitCreateOutput {
    pub circuit_id: ProjectId,
    pub number: u32,
    pub section_mm2: f64,
    pub breaker_a: f64,
    /// Nombre maximal de points du référentiel pour ce circuit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_points: Option<u32>,
    /// Règles non vérifiées utilisées pour les valeurs proposées.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<RuleWarning>,
}

pub struct ElecCircuitCreate;
impl CommandInfo for ElecCircuitCreate {
    type Input = CircuitCreateInput;
    type Output = CircuitCreateOutput;
    const NAME: &'static str = "elec.circuit.create";
    const SUMMARY_KEY: &'static str = "elec-circuit-create-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "panel_not_found", "invalid_input"];
}

impl Mutation<Workspace> for ElecCircuitCreate {
    fn run(
        &self,
        input: CircuitCreateInput,
        ws: &mut Workspace,
    ) -> Result<Done<CircuitCreateOutput>, CommandError> {
        positive(Self::NAME, "/section_mm2", input.section_mm2)?;
        positive(Self::NAME, "/breaker_a", input.breaker_a)?;
        let fresh = ws.new_id();
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let pi = find_panel(p, input.panel_id)?;
        check_rcd(&p.electrical_panels[pi], input.rcd_id, Self::NAME)?;
        let id = input.circuit_id.unwrap_or(fresh);
        if find_circuit(p, id).is_ok() {
            return Err(invalid(Self::NAME, "/circuit_id"));
        }
        let r = rule(p);
        let mut warnings = Vec::new();
        let (mut section, mut breaker) = (input.section_mm2, input.breaker_a);
        if section.is_none() || breaker.is_none() {
            if let Some(r) = &r {
                let (s, b) = proposed(r, input.usage, section);
                section = section.or(s);
                breaker = breaker.or(b);
                if let Some(w) = r.warning() {
                    warnings.push(w);
                }
            }
        }
        let section = section.ok_or_else(|| invalid(Self::NAME, "/section_mm2"))?;
        let breaker = breaker.ok_or_else(|| invalid(Self::NAME, "/breaker_a"))?;
        let before = p.electrical_panels.clone();
        let panel = &mut p.electrical_panels[pi];
        panel.circuit_counter += 1;
        let circuit = ElecCircuit {
            id,
            number: panel.circuit_counter,
            usage: input.usage,
            section_mm2: section,
            breaker_a: breaker,
            rcd_id: input.rcd_id,
            devices: Vec::new(),
            label: input.label,
        };
        let output = CircuitCreateOutput {
            circuit_id: id,
            number: circuit.number,
            section_mm2: section,
            breaker_a: breaker,
            max_points: r.as_ref().and_then(|r| max_points(r, &circuit)),
            warnings,
        };
        panel.circuits.push(circuit);
        Ok(Done {
            output,
            inverse: restore(input.doc, before),
        })
    }

    fn recorded_input(&self, input: &Value, output: &CircuitCreateOutput) -> Value {
        let mut v = input.clone();
        v["circuit_id"] = Value::String(output.circuit_id.to_string());
        v["section_mm2"] = output.section_mm2.into();
        v["breaker_a"] = output.breaker_a.into();
        v
    }
}

// --- elec.circuit.update ---------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CircuitUpdateInput {
    pub doc: String,
    pub circuit_id: ProjectId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<CircuitUsage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section_mm2: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub breaker_a: Option<f64>,
    /// Nouveau différentiel du tableau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rcd_id: Option<ProjectId>,
    /// Retire le circuit de son différentiel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_rcd: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CircuitIdOutput {
    pub circuit_id: ProjectId,
}

pub struct ElecCircuitUpdate;
impl CommandInfo for ElecCircuitUpdate {
    type Input = CircuitUpdateInput;
    type Output = CircuitIdOutput;
    const NAME: &'static str = "elec.circuit.update";
    const SUMMARY_KEY: &'static str = "elec-circuit-update-summary";
    const ERRORS: &'static [&'static str] =
        &["doc_not_found", "circuit_not_found", "invalid_input"];
}

impl Mutation<Workspace> for ElecCircuitUpdate {
    fn run(
        &self,
        input: CircuitUpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<CircuitIdOutput>, CommandError> {
        positive(Self::NAME, "/section_mm2", input.section_mm2)?;
        positive(Self::NAME, "/breaker_a", input.breaker_a)?;
        if input.rcd_id.is_some() && input.no_rcd == Some(true) {
            return Err(invalid(Self::NAME, "/no_rcd"));
        }
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (pi, ci) = find_circuit(p, input.circuit_id)?;
        check_rcd(&p.electrical_panels[pi], input.rcd_id, Self::NAME)?;
        let before = p.electrical_panels.clone();
        let c = &mut p.electrical_panels[pi].circuits[ci];
        if let Some(u) = input.usage {
            c.usage = u;
        }
        if let Some(s) = input.section_mm2 {
            c.section_mm2 = s;
        }
        if let Some(b) = input.breaker_a {
            c.breaker_a = b;
        }
        if input.rcd_id.is_some() {
            c.rcd_id = input.rcd_id;
        }
        if input.no_rcd == Some(true) {
            c.rcd_id = None;
        }
        if let Some(l) = input.label {
            c.label = Some(l);
        }
        Ok(Done {
            output: CircuitIdOutput {
                circuit_id: input.circuit_id,
            },
            inverse: restore(input.doc, before),
        })
    }
}

// --- elec.circuit.delete ---------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CircuitDeleteInput {
    pub doc: String,
    pub circuit_id: ProjectId,
}

pub struct ElecCircuitDelete;
impl CommandInfo for ElecCircuitDelete {
    type Input = CircuitDeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "elec.circuit.delete";
    const SUMMARY_KEY: &'static str = "elec-circuit-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "circuit_not_found"];
}

impl Mutation<Workspace> for ElecCircuitDelete {
    fn run(
        &self,
        input: CircuitDeleteInput,
        ws: &mut Workspace,
    ) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (pi, ci) = find_circuit(p, input.circuit_id)?;
        let before = p.electrical_panels.clone();
        p.electrical_panels[pi].circuits.remove(ci);
        Ok(Done {
            output: Nothing {},
            inverse: restore(input.doc, before),
        })
    }
}

// --- elec.circuit.assign / unassign ----------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AssignInput {
    pub doc: String,
    pub circuit_id: ProjectId,
    /// Appareils électriques à rattacher (S08.1).
    pub device_ids: Vec<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Moved {
    pub device_id: ProjectId,
    /// Circuit dont l'appareil a été retiré (REQ-04).
    pub circuit_id: ProjectId,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct AssignOutput {
    /// Appareils rattachés au circuit par cet appel.
    pub assigned: Vec<ProjectId>,
    pub moved_from: Vec<Moved>,
}

pub struct ElecCircuitAssign;
impl CommandInfo for ElecCircuitAssign {
    type Input = AssignInput;
    type Output = AssignOutput;
    const NAME: &'static str = "elec.circuit.assign";
    const SUMMARY_KEY: &'static str = "elec-circuit-assign-summary";
    const ERRORS: &'static [&'static str] =
        &["doc_not_found", "circuit_not_found", "device_not_found"];
}

/// Retire `id` de tous les circuits sauf `keep` ; circuit quitté.
fn detach(p: &mut Project, id: ProjectId, keep: Option<ProjectId>) -> Option<ProjectId> {
    let mut from = None;
    for c in p
        .electrical_panels
        .iter_mut()
        .flat_map(|x| x.circuits.iter_mut())
        .filter(|c| Some(c.id) != keep)
    {
        if let Some(i) = c.devices.iter().position(|d| *d == id) {
            c.devices.remove(i);
            from = Some(c.id);
        }
    }
    from
}

impl Mutation<Workspace> for ElecCircuitAssign {
    fn run(
        &self,
        input: AssignInput,
        ws: &mut Workspace,
    ) -> Result<Done<AssignOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (pi, ci) = find_circuit(p, input.circuit_id)?;
        for (i, id) in input.device_ids.iter().enumerate() {
            if device(p, *id).is_none() {
                return Err(device_not_found(*id, i));
            }
        }
        let before = p.electrical_panels.clone();
        let mut assigned = Vec::new();
        let mut moved_from = Vec::new();
        for id in input.device_ids {
            if let Some(from) = detach(p, id, Some(input.circuit_id)) {
                moved_from.push(Moved {
                    device_id: id,
                    circuit_id: from,
                });
            }
            let c = &mut p.electrical_panels[pi].circuits[ci];
            if !c.devices.contains(&id) {
                c.devices.push(id);
                assigned.push(id);
            }
        }
        Ok(Done {
            output: AssignOutput {
                assigned,
                moved_from,
            },
            inverse: restore(input.doc, before),
        })
    }
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UnassignInput {
    pub doc: String,
    pub device_ids: Vec<ProjectId>,
}

pub struct ElecCircuitUnassign;
impl CommandInfo for ElecCircuitUnassign {
    type Input = UnassignInput;
    type Output = AssignOutput;
    const NAME: &'static str = "elec.circuit.unassign";
    const SUMMARY_KEY: &'static str = "elec-circuit-unassign-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}

impl Mutation<Workspace> for ElecCircuitUnassign {
    fn run(
        &self,
        input: UnassignInput,
        ws: &mut Workspace,
    ) -> Result<Done<AssignOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let before = p.electrical_panels.clone();
        let mut moved_from = Vec::new();
        for id in input.device_ids {
            if let Some(from) = detach(p, id, None) {
                moved_from.push(Moved {
                    device_id: id,
                    circuit_id: from,
                });
            }
        }
        Ok(Done {
            output: AssignOutput {
                assigned: Vec::new(),
                moved_from,
            },
            inverse: restore(input.doc, before),
        })
    }
}

// --- elec.circuit.list -----------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    pub doc: String,
    #[serde(default)]
    pub panel_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedCircuit {
    pub circuit_id: ProjectId,
    pub panel_id: ProjectId,
    pub number: u32,
    pub usage: CircuitUsage,
    pub section_mm2: f64,
    pub breaker_a: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rcd_id: Option<ProjectId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Appareils rattachés qui existent encore.
    pub devices: Vec<ProjectId>,
    /// Points d'utilisation (un par socle ou par point, REQ-11) ; sur un circuit de volets qui n'en a
    /// aucun, un par commande de volet.
    pub points: u32,
    /// Maximum du référentiel pour ce circuit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_points: Option<u32>,
    /// Plus de points que le maximum (REQ-11) ; pour des volets, seuls les points sûrs comptent.
    pub overloaded: bool,
    /// Circuit de volets dont le compte n'est pas sûr : des commandes ne sont pas reliées à la
    /// sortie de câble de leur volet (`elec.link`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub points_uncertain: bool,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    pub circuits: Vec<ListedCircuit>,
    /// Points d'utilisation rattachés à aucun circuit (REQ-10), par niveau puis ordre de pose.
    pub unassigned: Vec<ProjectId>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<RuleWarning>,
}

pub struct ElecCircuitList;
impl CommandInfo for ElecCircuitList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "elec.circuit.list";
    const SUMMARY_KEY: &'static str = "elec-circuit-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "panel_not_found"];
}

/// Circuits listés d'un tableau.
pub fn listed(p: &Project, panel: &ElecPanel, r: Option<&Resolved<'_>>) -> Vec<ListedCircuit> {
    panel
        .circuits
        .iter()
        .map(|c| {
            let (points, sure) = match c.usage {
                CircuitUsage::Shutters => shutter_points(p, c),
                _ => {
                    let n = points(p, c);
                    (n, n)
                }
            };
            let max = r.and_then(|r| max_points(r, c));
            ListedCircuit {
                circuit_id: c.id,
                panel_id: panel.id,
                number: c.number,
                usage: c.usage,
                section_mm2: c.section_mm2,
                breaker_a: c.breaker_a,
                rcd_id: c.rcd_id,
                label: c.label.clone(),
                devices: c
                    .devices
                    .iter()
                    .copied()
                    .filter(|id| device(p, *id).is_some())
                    .collect(),
                points,
                max_points: max,
                overloaded: max.is_some_and(|m| sure > m),
                points_uncertain: points != sure,
            }
        })
        .collect()
}

impl Query<Workspace> for ElecCircuitList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        if let Some(id) = input.panel_id {
            find_panel(p, id)?;
        }
        let r = rule(p);
        let mut warnings = Vec::new();
        match &r {
            Some(r) => warnings.extend(r.warning()),
            None => warnings.push(RuleWarning {
                code: "rule_missing_for_country".into(),
                rule_id: format!(
                    "{}.electrical.circuits",
                    p.locale.jurisdiction.to_lowercase()
                ),
            }),
        }
        let circuits = p
            .electrical_panels
            .iter()
            .filter(|x| input.panel_id.is_none_or(|id| id == x.id))
            .flat_map(|x| listed(p, x, r.as_ref()))
            .collect();
        let unassigned = p
            .levels
            .iter()
            .flat_map(|l| l.electrical_devices.iter())
            .filter(|d| is_point(d.kind) && circuit_of(p, d.id).is_none())
            .map(|d| d.id)
            .collect();
        Ok(ListOutput {
            circuits,
            unassigned,
            warnings,
        })
    }
}

// --- elec.panel.list -------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PanelListInput {
    pub doc: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct PanelListOutput {
    pub panels: Vec<ElecPanel>,
}

pub struct ElecPanelList;
impl CommandInfo for ElecPanelList {
    type Input = PanelListInput;
    type Output = PanelListOutput;
    const NAME: &'static str = "elec.panel.list";
    const SUMMARY_KEY: &'static str = "elec-panel-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}

impl Query<Workspace> for ElecPanelList {
    fn run(&self, input: PanelListInput, ws: &Workspace) -> Result<PanelListOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        Ok(PanelListOutput {
            panels: p.electrical_panels.clone(),
        })
    }
}

// --- Schéma unifilaire -----------------------------------------------------------------------

/// Hauteur des textes du schéma, en mm papier.
pub const DIAGRAM_TEXT_MM: f64 = 2.5;
/// Largeur d'une colonne (circuit, équipement), en mm papier.
pub const DIAGRAM_COLUMN_MM: f64 = 32.0;
/// Largeur du schéma par défaut, en mm papier : celle du cadre d'une feuille A3 en paysage.
pub const DIAGRAM_WIDTH_MM: f64 = 400.0;
/// Largeur du schéma en plus de ses colonnes : liaisons à gauche et marges.
const DIAGRAM_SIDES_MM: f64 = 6.0;
/// Écart entre le bas d'une rangée et la barre de la suivante, en mm papier.
const ROW_GAP_MM: f64 = 10.0;
/// Abscisse de la liaison des barres principales de deux rangées, et de celle d'un groupe coupé.
const MAIN_LINK_X: f64 = -5.0;
const GROUP_LINK_X: f64 = -2.0;

/// Trait du schéma unifilaire, en mm papier (y vers le haut).
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct DiagramLine {
    pub a: [f64; 2],
    pub b: [f64; 2],
    /// Protection ou circuit dessiné ; absent pour un trait d'ensemble.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub object_id: Option<ProjectId>,
}

/// Texte du schéma : coin bas gauche, en mm papier.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct DiagramText {
    pub at: [f64; 2],
    pub text: String,
    pub height_mm: f64,
}

/// Schéma unifilaire d'un tableau (REQ-07).
#[derive(Debug, Clone, PartialEq, Default, Serialize, JsonSchema)]
pub struct Diagram {
    pub lines: Vec<DiagramLine>,
    pub texts: Vec<DiagramText>,
    /// Emprise `[xmin, ymin, xmax, ymax]` en mm papier.
    pub bbox: [f64; 4],
}

/// Nombre sans zéro inutile, virgule décimale sauf en anglais.
fn num(v: f64, lang: &str) -> String {
    let s = format!("{}", (v * 100.0).round() / 100.0);
    if lang == "en" {
        s
    } else {
        s.replace('.', ",")
    }
}

fn t(lang: &str, key: &str, params: &[(&str, String)]) -> String {
    let mut m = Map::new();
    for (k, v) in params {
        m.insert((*k).into(), Value::String(v.clone()));
    }
    crate::i18n::translate(lang, key, &m)
}

/// Texte du schéma en lignes de `width` mm au plus.
fn wrap(text: &str, width: f64) -> Vec<String> {
    plancraft_geom::dimension::wrap_text(text, DIAGRAM_TEXT_MM, width)
}

struct Pen {
    d: Diagram,
}

impl Pen {
    fn line(&mut self, a: [f64; 2], b: [f64; 2], object_id: Option<ProjectId>) {
        self.d.lines.push(DiagramLine { a, b, object_id });
    }
    fn rect(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, id: Option<ProjectId>) {
        self.line([x0, y0], [x1, y0], id);
        self.line([x1, y0], [x1, y1], id);
        self.line([x1, y1], [x0, y1], id);
        self.line([x0, y1], [x0, y0], id);
    }
    fn text(&mut self, at: [f64; 2], text: String) {
        self.d.texts.push(DiagramText {
            at,
            text,
            height_mm: DIAGRAM_TEXT_MM,
        });
    }
    /// Lignes de texte empilées vers le bas depuis `top`.
    fn lines(&mut self, x: f64, top: f64, texts: Vec<String>) -> f64 {
        let mut y = top;
        for s in texts {
            y -= DIAGRAM_TEXT_MM * 1.6;
            self.text([x, y], s);
        }
        y
    }

    /// Descente d'un groupe de largeur `w` : son différentiel et son libellé, ou la mention de son
    /// absence.
    fn group_head(&mut self, lang: &str, rcd: Option<&PanelEquipment>, x: f64, w: f64, bus_y: f64) {
        let cx = x + DIAGRAM_COLUMN_MM / 2.0;
        let sub_y = bus_y - 20.0;
        // Libellé à droite, sans atteindre la descente du groupe suivant.
        let Some(e) = rcd else {
            self.line([cx, bus_y], [cx, sub_y], None);
            let label = wrap(&t(lang, "elec-diagram-no-rcd", &[]), w - 3.0);
            self.lines(cx + 2.0, bus_y - 6.0, label);
            return;
        };
        let id = Some(e.id);
        self.line([cx, bus_y], [cx, bus_y - 6.0], id);
        self.rect(cx - 3.0, bus_y - 6.0, cx + 3.0, bus_y - 14.0, id);
        self.line([cx - 3.0, bus_y - 14.0], [cx + 3.0, bus_y - 6.0], id);
        self.line([cx, bus_y - 14.0], [cx, sub_y], id);
        let mut label = vec![t(
            lang,
            "elec-diagram-rcd",
            &[("rating", num(e.rating_a.unwrap_or(0.0), lang))],
        )];
        let detail = t(
            lang,
            "elec-diagram-rcd-detail",
            &[
                ("sensitivity", e.sensitivity_ma.unwrap_or(0).to_string()),
                ("type", e.rcd_type.map(name_of).unwrap_or_default()),
            ],
        );
        label.extend(wrap(&detail, w - 5.5));
        self.lines(cx + 4.5, bus_y - 4.0, label);
    }

    /// Circuit en `cx` sous la barre `sub_y` : disjoncteur et désignation. Rend le bas du texte.
    fn circuit(
        &mut self,
        lang: &str,
        l: &ListedCircuit,
        c: &ElecCircuit,
        cx: f64,
        sub_y: f64,
    ) -> f64 {
        let id = Some(c.id);
        // Disjoncteur : trait interrompu par un contact incliné et une croix.
        self.line([cx, sub_y], [cx, sub_y - 6.0], id);
        self.line([cx, sub_y - 6.0], [cx + 3.0, sub_y - 12.0], id);
        self.line([cx - 1.2, sub_y - 7.2], [cx + 1.2, sub_y - 4.8], id);
        self.line([cx - 1.2, sub_y - 4.8], [cx + 1.2, sub_y - 7.2], id);
        self.line([cx, sub_y - 12.0], [cx, sub_y - 22.0], id);
        let mut texts = vec![
            t(
                lang,
                "elec-diagram-circuit",
                &[("number", c.number.to_string())],
            ),
            t(
                lang,
                "elec-diagram-breaker",
                &[("rating", num(c.breaker_a, lang))],
            ),
            t(
                lang,
                "elec-diagram-section",
                &[("section", num(c.section_mm2, lang))],
            ),
        ];
        let usage = c.label.clone().unwrap_or_else(|| {
            t(
                lang,
                &format!("elec-circuit-usage-{}", name_of(c.usage)),
                &[],
            )
        });
        texts.extend(wrap(&usage, DIAGRAM_COLUMN_MM - 4.0));
        texts.push(match l.max_points {
            Some(m) => t(
                lang,
                "elec-diagram-points-max",
                &[("points", l.points.to_string()), ("max", m.to_string())],
            ),
            None => t(
                lang,
                "elec-diagram-points",
                &[("points", l.points.to_string())],
            ),
        });
        if l.points_uncertain {
            texts.push(t(lang, "elec-diagram-points-uncertain", &[]));
        }
        self.lines(cx - DIAGRAM_COLUMN_MM / 2.0 + 1.0, sub_y - 22.0, texts)
    }

    /// Autre équipement en `cx` sous la barre principale. Rend le bas du texte.
    fn equipment(&mut self, lang: &str, e: &PanelEquipment, cx: f64, bus_y: f64) -> f64 {
        let id = Some(e.id);
        let width = DIAGRAM_COLUMN_MM - 4.0;
        self.line([cx, bus_y], [cx, bus_y - 6.0], id);
        self.rect(cx - 4.0, bus_y - 6.0, cx + 4.0, bus_y - 14.0, id);
        let name = format!("elec-panel-equipment-{}", name_of(e.kind));
        let mut texts = wrap(&t(lang, &name, &[]), width);
        if let Some(a) = e.rating_a {
            texts.push(t(lang, "elec-diagram-breaker", &[("rating", num(a, lang))]));
        }
        if let Some(l) = &e.label {
            texts.extend(wrap(l, width));
        }
        self.lines(cx - DIAGRAM_COLUMN_MM / 2.0 + 1.0, bus_y - 16.0, texts)
    }
}

/// Bloc du schéma : les circuits d'un différentiel (ou sans différentiel), ou un autre équipement.
enum Block<'a> {
    Group {
        rcd: Option<&'a PanelEquipment>,
        circuits: Vec<&'a ElecCircuit>,
        /// Suite, sur une nouvelle rangée, d'un groupe plus long qu'une rangée.
        next: bool,
    },
    Other(&'a PanelEquipment),
}

impl Block<'_> {
    fn columns(&self) -> usize {
        match self {
            Self::Group { circuits, .. } => circuits.len().max(1),
            Self::Other(_) => 1,
        }
    }
}

/// Blocs du tableau : les différentiels dans l'ordre du tableau, les circuits sans différentiel,
/// puis les autres équipements.
fn blocks(panel: &ElecPanel, columns: usize) -> Vec<Block<'_>> {
    let rcds: Vec<&PanelEquipment> = panel
        .equipment
        .iter()
        .filter(|e| e.kind == PanelEquipmentKind::Rcd)
        .collect();
    let mut groups: Vec<(Option<&PanelEquipment>, Vec<&ElecCircuit>)> = rcds
        .iter()
        .map(|e| {
            let cs = panel
                .circuits
                .iter()
                .filter(|c| c.rcd_id == Some(e.id))
                .collect();
            (Some(*e), cs)
        })
        .collect();
    let free: Vec<&ElecCircuit> = panel
        .circuits
        .iter()
        .filter(|c| c.rcd_id.is_none_or(|id| !rcds.iter().any(|e| e.id == id)))
        .collect();
    if !free.is_empty() {
        groups.push((None, free));
    }
    let mut out = Vec::new();
    for (rcd, circuits) in groups {
        if circuits.is_empty() {
            out.push(Block::Group {
                rcd,
                circuits,
                next: false,
            });
            continue;
        }
        for (k, part) in circuits.chunks(columns).enumerate() {
            out.push(Block::Group {
                rcd,
                circuits: part.to_vec(),
                next: k > 0,
            });
        }
    }
    out.extend(
        panel
            .equipment
            .iter()
            .filter(|e| e.kind != PanelEquipmentKind::Rcd)
            .map(Block::Other),
    );
    out
}

/// Rangées du schéma : chaque bloc et son abscisse. Un bloc qui dépasserait `columns`
/// colonnes passe à la rangée suivante ; la suite d'un groupe long occupe la sienne.
fn rows(blocks: Vec<Block<'_>>, columns: usize) -> Vec<Vec<(Block<'_>, f64)>> {
    let col = DIAGRAM_COLUMN_MM;
    let is_next = |b: &Block<'_>| matches!(b, Block::Group { next: true, .. });
    let mut out: Vec<Vec<(Block<'_>, f64)>> = Vec::new();
    let mut x = 0.0;
    for b in blocks {
        let w = col * b.columns() as f64;
        // Demi-colonne d'écart avant les autres équipements, pour le libellé du dernier groupe.
        let last = out.last().and_then(|r| r.last()).map(|(l, _)| l);
        let gap = match (last, &b) {
            (Some(Block::Group { .. }), Block::Other(_)) => col / 2.0,
            _ => 0.0,
        };
        // Le libellé d'un groupe d'un seul circuit occupe la moitié de la colonne suivante.
        let label = match &b {
            Block::Group { circuits, .. } if circuits.len() <= 1 => col / 2.0,
            _ => 0.0,
        };
        let full = x + gap + w + label > col * columns as f64;
        if full || is_next(&b) || last.is_none_or(is_next) {
            out.push(vec![(b, 0.0)]);
            x = w;
        } else if let Some(row) = out.last_mut() {
            row.push((b, x + gap));
            x += gap + w;
        }
    }
    out
}

/// Schéma unifilaire d'un tableau (REQ-07) : arrivée, barre principale, puis un groupe par
/// différentiel (son symbole, sa barre et ses circuits), les circuits sans différentiel, et les
/// autres équipements. Chaque circuit : disjoncteur, numéro, calibre, section, usage, points.
/// Un tableau plus large que `width_mm` ([`DIAGRAM_WIDTH_MM`] par défaut) se dessine sur plusieurs
/// rangées, reliées à gauche ; une rangée porte au moins une colonne.
pub fn diagram(p: &Project, panel: &ElecPanel, width_mm: Option<f64>) -> Diagram {
    let width = width_mm.unwrap_or(DIAGRAM_WIDTH_MM);
    let columns = (((width - DIAGRAM_SIDES_MM) / DIAGRAM_COLUMN_MM) as usize).max(1);
    let lang = crate::notes::language(p);
    let r = rule(p);
    let listed: BTreeMap<ProjectId, ListedCircuit> = listed(p, panel, r.as_ref())
        .into_iter()
        .map(|c| (c.circuit_id, c))
        .collect();
    let col = DIAGRAM_COLUMN_MM;
    let mut pen = Pen {
        d: Diagram::default(),
    };
    // Titre et arrivée.
    let first_bus = -20.0;
    let name = wrap(&panel.name, col * columns as f64 - 4.0);
    for (k, row) in name.iter().rev().enumerate() {
        pen.text([0.0, 6.0 + k as f64 * DIAGRAM_TEXT_MM * 1.6], row.clone());
    }
    pen.line([col / 2.0, 0.0], [col / 2.0, first_bus], None);
    pen.text(
        [col / 2.0 + 2.0, -8.0],
        t(&lang, "elec-diagram-supply", &[]),
    );
    let mut bus_y = first_bus;
    // Barre principale de la dernière rangée reliée, et barre du groupe de la rangée précédente.
    let mut joined = first_bus;
    let mut group_y = first_bus;
    for (k, row) in rows(blocks(panel, columns), columns).iter().enumerate() {
        let mut bottom = bus_y;
        let first = row.first().map(|(b, _)| b);
        if !matches!(first, Some(Block::Group { next: true, .. })) {
            let end = row.last().map_or(0.0, |(_, x)| *x) + col / 2.0;
            pen.line([col / 2.0, bus_y], [end, bus_y], Some(panel.id));
            if k > 0 {
                // Liaison à gauche avec la rangée précédente.
                pen.line([col / 2.0, joined], [MAIN_LINK_X, joined], Some(panel.id));
                pen.line([MAIN_LINK_X, joined], [MAIN_LINK_X, bus_y], Some(panel.id));
                pen.line([MAIN_LINK_X, bus_y], [col / 2.0, bus_y], Some(panel.id));
                joined = bus_y;
            }
        }
        for (b, x) in row {
            let y = match b {
                Block::Group {
                    rcd,
                    circuits,
                    next,
                } => {
                    let sub_y = bus_y - 20.0;
                    if *next {
                        let id = rcd.map(|e| e.id);
                        pen.line([col / 2.0, group_y], [GROUP_LINK_X, group_y], id);
                        pen.line([GROUP_LINK_X, group_y], [GROUP_LINK_X, sub_y], id);
                        pen.line([GROUP_LINK_X, sub_y], [col / 2.0, sub_y], id);
                    } else {
                        let w = col * b.columns() as f64;
                        pen.group_head(&lang, *rcd, *x, w, bus_y);
                    }
                    group_y = sub_y;
                    let mut low = sub_y;
                    if circuits.len() > 1 {
                        pen.line(
                            [x + col / 2.0, sub_y],
                            [x + col * (circuits.len() as f64 - 0.5), sub_y],
                            rcd.map(|e| e.id),
                        );
                    }
                    for (k, c) in circuits.iter().enumerate() {
                        let cx = x + col * k as f64 + col / 2.0;
                        low = low.min(pen.circuit(&lang, &listed[&c.id], c, cx, sub_y));
                    }
                    low
                }
                Block::Other(e) => pen.equipment(&lang, e, x + col / 2.0, bus_y),
            };
            bottom = bottom.min(y);
        }
        bus_y = bottom - ROW_GAP_MM;
    }
    let mut d = pen.d;
    d.bbox = extent(&d);
    d
}

/// Schéma posé dans une fenêtre de largeur `width_mm` : sa disposition par défaut si elle y tient,
/// sinon, ou dans une fenêtre plus large, des rangées à cette largeur.
pub fn diagram_within(p: &Project, panel: &ElecPanel, width_mm: f64) -> Diagram {
    let d = diagram(p, panel, None);
    if width_mm <= DIAGRAM_WIDTH_MM && d.bbox[2] - d.bbox[0] <= width_mm {
        d
    } else {
        diagram(p, panel, Some(width_mm))
    }
}

/// Emprise des traits et des textes, avec 2 mm de marge.
fn extent(d: &Diagram) -> [f64; 4] {
    let mut b = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    let ends = d.lines.iter().flat_map(|l| [l.a, l.b]);
    let texts = d.texts.iter().flat_map(|t| {
        let w = plancraft_geom::dimension::text_width(&t.text, t.height_mm);
        [t.at, [t.at[0] + w, t.at[1] + t.height_mm]]
    });
    for q in ends.chain(texts) {
        b = [
            b[0].min(q[0]),
            b[1].min(q[1]),
            b[2].max(q[0]),
            b[3].max(q[1]),
        ];
    }
    [b[0] - 2.0, b[1] - 2.0, b[2] + 2.0, b[3] + 2.0]
}

/// Tableau dont l'identifiant sert de vue (schéma unifilaire).
pub fn by_view<'a>(p: &'a Project, id: &str) -> Option<&'a ElecPanel> {
    let id: ProjectId = id.parse().ok()?;
    p.electrical_panels.iter().find(|x| x.id == id)
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DiagramInput {
    pub doc: String,
    pub panel_id: ProjectId,
    /// Largeur du schéma en mm papier : les circuits passent à la rangée suivante au-delà ; par
    /// défaut 400, le cadre d'une feuille A3 en paysage. Une rangée porte au moins un circuit.
    #[serde(default)]
    pub width_mm: Option<f64>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct DiagramOutput {
    /// Identifiant de vue du schéma (celui du tableau) : à poser sur une feuille ou à rendre par
    /// `view.render`.
    pub view_id: ProjectId,
    /// Taille du schéma sur le papier `[largeur, hauteur]` en mm (échelle 1:1).
    pub paper_mm: [f64; 2],
    pub diagram: Diagram,
}

pub struct ElecPanelDiagram;
impl CommandInfo for ElecPanelDiagram {
    type Input = DiagramInput;
    type Output = DiagramOutput;
    const NAME: &'static str = "elec.panel.diagram";
    const SUMMARY_KEY: &'static str = "elec-panel-diagram-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "panel_not_found", "invalid_input"];
}

impl Query<Workspace> for ElecPanelDiagram {
    fn run(&self, input: DiagramInput, ws: &Workspace) -> Result<DiagramOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let pi = find_panel(p, input.panel_id)?;
        if input.width_mm.is_some_and(|w| !w.is_finite() || w <= 0.0) {
            return Err(invalid(Self::NAME, "/width_mm"));
        }
        let d = diagram(p, &p.electrical_panels[pi], input.width_mm);
        Ok(DiagramOutput {
            view_id: input.panel_id,
            paper_mm: [d.bbox[2] - d.bbox[0], d.bbox[3] - d.bbox[1]],
            diagram: d,
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(ElecPanelCreate)?;
    reg.register_mutation(ElecPanelUpdate)?;
    reg.register_mutation(ElecPanelDelete)?;
    reg.register_mutation(ElecPanelRestore)?;
    reg.register_mutation(ElecPanelAddDevice)?;
    reg.register_mutation(ElecPanelRemoveDevice)?;
    reg.register_query(ElecPanelList)?;
    reg.register_query(ElecPanelDiagram)?;
    reg.register_mutation(ElecCircuitCreate)?;
    reg.register_mutation(ElecCircuitUpdate)?;
    reg.register_mutation(ElecCircuitDelete)?;
    reg.register_mutation(ElecCircuitAssign)?;
    reg.register_mutation(ElecCircuitUnassign)?;
    reg.register_query(ElecCircuitList)?;
    crate::elec_bom::register(reg)?;
    crate::elec_check::register(reg)?;
    crate::elec_autoplace::register(reg)?;
    Ok(())
}
