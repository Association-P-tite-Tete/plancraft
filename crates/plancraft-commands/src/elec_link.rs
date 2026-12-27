//! Liaisons de commande (S08.2) : `elec.link`, `elec.unlink`, `elec.link_restore`.
//!
//! Une liaison relie une commande (interrupteur, va-et-vient, permutateur, bouton-poussoir…) à un
//! point commandé (point lumineux, prise commandée, sortie de câble d'un volet). Les types compatibles viennent de
//! `data/elec/links.json`. Le montage d'un point se déduit de ses commandes à chaque lecture
//! ([`assembly`]) : boutons-poussoirs = télérupteur (`impulse`), deux commandes va-et-vient ou
//! plus = `two_way`, sinon `simple`. Les liaisons vivent au niveau du projet (un va-et-vient
//! d'escalier relie deux niveaux) ; une liaison dont un appareil n'existe plus est ignorée.

use plancraft_model::{ElecDevice, ElecKind, ElecLink, Project, ProjectId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::file::Nothing;
use crate::project::Workspace;
use crate::wall::invalid;
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Registry};

/// Rôle d'une commande dans un montage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// Interrupteur simple, double allumage, à voyant, variateur.
    Switch,
    /// Va-et-vient ou permutateur.
    TwoWay,
    /// Bouton-poussoir (télérupteur).
    PushButton,
    /// Commande de volet : seulement vers la sortie de câble d'un volet.
    Shutter,
}

/// Montage d'un point commandé (REQ-03, REQ-04).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Assembly {
    /// Une commande simple (ou plusieurs commandes indépendantes).
    Simple,
    /// Va-et-vient : deux commandes va-et-vient ou plus (permutateurs compris).
    TwoWay,
    /// Télérupteur : boutons-poussoirs.
    Impulse,
}

#[derive(Deserialize)]
struct ControlEntry {
    kind: ElecKind,
    role: Role,
}

#[derive(Deserialize)]
struct TargetEntry {
    kind: ElecKind,
    light: bool,
    /// Commandé par une commande de volet, et par elle seule.
    #[serde(default)]
    shutter: bool,
}

#[derive(Deserialize)]
struct Table {
    controls: Vec<ControlEntry>,
    targets: Vec<TargetEntry>,
}

fn table() -> &'static Table {
    static TABLE: std::sync::OnceLock<Table> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        serde_json::from_str(include_str!("../../../data/elec/links.json"))
            .expect("table des liaisons fournie valide")
    })
}

/// Rôle de commande du type `kind`, s'il commande.
pub fn role(kind: ElecKind) -> Option<Role> {
    table()
        .controls
        .iter()
        .find(|c| c.kind == kind)
        .map(|c| c.role)
}

/// Une commande du type `control` peut-elle piloter un appareil du type `target` (REQ-05) ?
pub fn drives(control: ElecKind, target: ElecKind) -> bool {
    let Some(role) = role(control) else {
        return false;
    };
    table()
        .targets
        .iter()
        .any(|t| t.kind == target && t.shutter == (role == Role::Shutter))
}

/// Le type `kind` est-il un point lumineux (REQ-07) ?
pub fn is_light(kind: ElecKind) -> bool {
    table().targets.iter().any(|t| t.kind == kind && t.light)
}

/// Appareil `id` du projet.
pub fn device(p: &Project, id: ProjectId) -> Option<&ElecDevice> {
    p.levels
        .iter()
        .flat_map(|l| &l.electrical_devices)
        .find(|d| d.id == id)
}

/// Liaisons dont les deux appareils existent.
pub fn live_links(p: &Project) -> impl Iterator<Item = &ElecLink> {
    p.electrical_links
        .iter()
        .filter(|k| device(p, k.control_id).is_some() && device(p, k.target_id).is_some())
}

/// Montage du point `target` d'après les commandes qui le pilotent (REQ-03, REQ-04) ; `None` sans
/// commande.
pub fn assembly(p: &Project, target: ProjectId) -> Option<Assembly> {
    let roles: Vec<Role> = live_links(p)
        .filter(|k| k.target_id == target)
        .filter_map(|k| device(p, k.control_id).and_then(|d| role(d.kind)))
        .collect();
    if roles.is_empty() {
        None
    } else if roles.contains(&Role::PushButton) {
        Some(Assembly::Impulse)
    } else if roles.iter().filter(|r| **r == Role::TwoWay).count() >= 2 {
        Some(Assembly::TwoWay)
    } else {
        Some(Assembly::Simple)
    }
}

fn device_not_found(id: ProjectId, at: &str) -> CommandError {
    CommandError::new("device_not_found")
        .param("device_id", id.to_string())
        .at(at)
}

fn incompatible(control: ElecKind, target: ElecKind, at: &str) -> CommandError {
    let name = |k: ElecKind| {
        serde_json::to_value(k)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default()
    };
    CommandError::new("elec_link_incompatible")
        .param("control", name(control))
        .param("target", name(target))
        .at(at)
}

fn restore_inverse(doc: String, links: Vec<ElecLink>) -> Inverse {
    Inverse::new(ElecLinkRestore::NAME, LinkRestoreInput { doc, links })
}

/// Liaisons qui touchent l'appareil `id`, retirées de `links` (REQ-06).
pub fn drop_links_of(links: &mut Vec<ElecLink>, id: ProjectId) -> bool {
    let n = links.len();
    links.retain(|k| k.control_id != id && k.target_id != id);
    links.len() != n
}

// --- elec.link -------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LinkInput {
    /// Document visé.
    pub doc: String,
    /// Commande (interrupteur, va-et-vient, permutateur, bouton-poussoir, variateur, commande de
    /// volet…).
    pub control_id: ProjectId,
    /// Points commandés (points lumineux, prises commandées ; pour une commande de volet, sorties
    /// de câble des volets).
    #[schemars(length(min = 1))]
    pub target_ids: Vec<ProjectId>,
    /// Identifiants imposés des liaisons créées, dans l'ordre de `target_ids` (rejeu).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link_ids: Option<Vec<ProjectId>>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct LinkOutput {
    /// Liaisons, dans l'ordre de `target_ids` (une liaison qui existait déjà est reprise).
    pub link_ids: Vec<ProjectId>,
    /// Montage des points commandés : le plus complet s'ils diffèrent (télérupteur, puis
    /// va-et-vient, puis simple).
    pub assembly: Assembly,
}

pub struct ElecLinkCmd;
impl CommandInfo for ElecLinkCmd {
    type Input = LinkInput;
    type Output = LinkOutput;
    const NAME: &'static str = "elec.link";
    const SUMMARY_KEY: &'static str = "elec-link-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "device_not_found",
        "elec_link_incompatible",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for ElecLinkCmd {
    fn run(&self, input: LinkInput, ws: &mut Workspace) -> Result<Done<LinkOutput>, CommandError> {
        if input.target_ids.is_empty() {
            return Err(invalid(Self::NAME, "/target_ids"));
        }
        if input
            .link_ids
            .as_ref()
            .is_some_and(|ids| ids.len() != input.target_ids.len())
        {
            return Err(invalid(Self::NAME, "/link_ids"));
        }
        let mut fresh = Vec::with_capacity(input.target_ids.len());
        for _ in &input.target_ids {
            fresh.push(ws.new_id());
        }
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let control = device(p, input.control_id)
            .ok_or_else(|| device_not_found(input.control_id, "/control_id"))?
            .kind;
        let control_role = role(control);
        let before = p.electrical_links.clone();
        let mut links = before.clone();
        let mut link_ids = Vec::with_capacity(input.target_ids.len());
        for (i, &target_id) in input.target_ids.iter().enumerate() {
            let at = format!("/target_ids/{i}");
            let target = device(p, target_id)
                .ok_or_else(|| device_not_found(target_id, &at))?
                .kind;
            // REQ-05 : la commande doit commander, la cible être commandable, et un point en
            // télérupteur ne mélange pas boutons-poussoirs et autres commandes.
            let Some(r) = control_role else {
                return Err(incompatible(control, target, "/control_id"));
            };
            if !drives(control, target) || target_id == input.control_id {
                return Err(incompatible(control, target, &at));
            }
            let mixed = links
                .iter()
                .filter(|k| k.target_id == target_id && k.control_id != input.control_id)
                .filter_map(|k| device(p, k.control_id).and_then(|d| role(d.kind)))
                .any(|other| (other == Role::PushButton) != (r == Role::PushButton));
            if mixed {
                return Err(incompatible(control, target, &at));
            }
            if let Some(k) = links
                .iter()
                .find(|k| k.control_id == input.control_id && k.target_id == target_id)
            {
                link_ids.push(k.id);
                continue;
            }
            let id = input.link_ids.as_ref().map_or(fresh[i], |ids| ids[i]);
            if links.iter().any(|k| k.id == id) {
                return Err(invalid(Self::NAME, "/link_ids"));
            }
            links.push(ElecLink {
                id,
                control_id: input.control_id,
                target_id,
            });
            link_ids.push(id);
        }
        p.electrical_links = links;
        let assembly = input
            .target_ids
            .iter()
            .filter_map(|t| assembly(p, *t))
            .max()
            .unwrap_or(Assembly::Simple);
        Ok(Done {
            output: LinkOutput { link_ids, assembly },
            inverse: restore_inverse(input.doc, before),
        })
    }

    fn recorded_input(&self, input: &Value, output: &LinkOutput) -> Value {
        let mut v = input.clone();
        v["link_ids"] = serde_json::to_value(&output.link_ids).unwrap_or(Value::Null);
        v
    }
}

// --- elec.unlink -----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UnlinkInput {
    /// Document visé.
    pub doc: String,
    pub link_id: ProjectId,
}

pub struct ElecUnlink;
impl CommandInfo for ElecUnlink {
    type Input = UnlinkInput;
    type Output = Nothing;
    const NAME: &'static str = "elec.unlink";
    const SUMMARY_KEY: &'static str = "elec-unlink-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "link_not_found"];
}

impl Mutation<Workspace> for ElecUnlink {
    fn run(&self, input: UnlinkInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let i = p
            .electrical_links
            .iter()
            .position(|k| k.id == input.link_id)
            .ok_or_else(|| {
                CommandError::new("link_not_found")
                    .param("link_id", input.link_id.to_string())
                    .at("/link_id")
            })?;
        let before = p.electrical_links.clone();
        p.electrical_links.remove(i);
        Ok(Done {
            output: Nothing {},
            inverse: restore_inverse(input.doc, before),
        })
    }
}

// --- elec.link_restore -----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LinkRestoreInput {
    /// Document visé.
    pub doc: String,
    /// Liaisons du projet, telles quelles.
    pub links: Vec<ElecLink>,
}

pub struct ElecLinkRestore;
impl CommandInfo for ElecLinkRestore {
    type Input = LinkRestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "elec.link_restore";
    const SUMMARY_KEY: &'static str = "elec-link-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}

impl Mutation<Workspace> for ElecLinkRestore {
    fn run(
        &self,
        input: LinkRestoreInput,
        ws: &mut Workspace,
    ) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let before = std::mem::replace(&mut p.electrical_links, input.links);
        Ok(Done {
            output: Nothing {},
            inverse: restore_inverse(input.doc, before),
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(ElecLinkCmd)?;
    reg.register_mutation(ElecUnlink)?;
    reg.register_mutation(ElecLinkRestore)
}
