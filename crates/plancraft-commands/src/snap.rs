//! Accrochages et repères de construction (S24.18) : `snap.get`, `snap.set` (réglages du
//! projet) et `guide.create`, `guide.delete`, `guide.list`, `guide.restore` (repères des
//! niveaux).
//!
//! Les réglages sont enregistrés dans le projet (un relevé et un plan neuf n'ont pas la même
//! grille, REQ-12) ; le moteur d'accrochage qui les applique est dans
//! `plancraft_render::snap`. Les repères sont des droites infinies d'aide au dessin, jamais
//! imprimées ni exportées (REQ-09).

use plancraft_model::snap::{Guide, SnapModes, SnapSettings};
use plancraft_model::ProjectId;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Done, Example, Inverse, Mutation, Query, Registry};

/// Pas de grille minimal, en millimètres (REQ-11).
pub const MIN_GRID_MM: f64 = 1.0;

fn invalid(command: &str, field: &str) -> CommandError {
    CommandError::new(crate::codes::INVALID_INPUT)
        .param("command", command.to_owned())
        .param("field", field.trim_start_matches('/').to_owned())
        .at(field.to_owned())
}

// --- snap.get -----------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetInput {
    /// Document visé.
    pub doc: String,
}

/// `snap.get` (REQ-01) : réglages d'accrochage du projet.
pub struct SnapGet;
impl CommandInfo for SnapGet {
    type Input = GetInput;
    type Output = SnapSettings;
    const NAME: &'static str = "snap.get";
    const SUMMARY_KEY: &'static str = "snap-get-summary";
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1"}"#,
        output: r#"{"angle_deg": 15.0, "grid_mm": 100.0, "grid_visible": false, "modes": {"angle": true, "endpoint": true, "ghost": true, "grid": false, "guide": true, "intersection": true, "midpoint": true, "perpendicular": true}}"#,
    }];
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}
impl Query<Workspace> for SnapGet {
    fn run(&self, input: GetInput, ws: &Workspace) -> Result<SnapSettings, CommandError> {
        Ok(ws.doc(&input.doc)?.project.snap.clone())
    }
}

// --- snap.set -----------------------------------------------------------------------------------

/// Modes à changer ; un mode absent garde sa valeur.
#[derive(Debug, Default, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ModesInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub midpoint: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub perpendicular: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intersection: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grid: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub angle: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guide: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ghost: Option<bool>,
}

impl ModesInput {
    fn apply(&self, m: &mut SnapModes) {
        let set = |v: &mut bool, n: Option<bool>| {
            if let Some(n) = n {
                *v = n;
            }
        };
        set(&mut m.endpoint, self.endpoint);
        set(&mut m.midpoint, self.midpoint);
        set(&mut m.perpendicular, self.perpendicular);
        set(&mut m.intersection, self.intersection);
        set(&mut m.grid, self.grid);
        set(&mut m.angle, self.angle);
        set(&mut m.guide, self.guide);
        set(&mut m.ghost, self.ghost);
    }
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetInput {
    /// Document visé.
    pub doc: String,
    /// Modes à activer (`true`) ou désactiver (`false`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modes: Option<ModesInput>,
    /// Pas de la grille, en millimètres (au moins 1 mm).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grid_mm: Option<f64>,
    /// Pas des angles contraints, en degrés (1 à 90).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub angle_deg: Option<f64>,
    /// La vue dessine la grille.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grid_visible: Option<bool>,
}

/// `snap.set` (REQ-02, REQ-11) : change les réglages ; l'annulation remet les précédents.
pub struct SnapSet;
impl CommandInfo for SnapSet {
    type Input = SetInput;
    type Output = SnapSettings;
    const NAME: &'static str = "snap.set";
    const SUMMARY_KEY: &'static str = "snap-set-summary";
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "grid_mm": 250, "modes": {"grid": true}}"#,
        output: r#"{"angle_deg": 15.0, "grid_mm": 250.0, "grid_visible": false, "modes": {"angle": true, "endpoint": true, "ghost": true, "grid": true, "guide": true, "intersection": true, "midpoint": true, "perpendicular": true}}"#,
    }];
    const ERRORS: &'static [&'static str] = &["doc_not_found", "invalid_input"];
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreSettingsInput {
    /// Document visé.
    pub doc: String,
    /// Réglages à remettre.
    pub snap: SnapSettings,
}

impl Mutation<Workspace> for SnapSet {
    fn run(&self, input: SetInput, ws: &mut Workspace) -> Result<Done<SnapSettings>, CommandError> {
        if let Some(g) = input.grid_mm {
            if !g.is_finite() || g < MIN_GRID_MM {
                return Err(invalid(Self::NAME, "/grid_mm"));
            }
        }
        if let Some(a) = input.angle_deg {
            if !a.is_finite() || !(1.0..=90.0).contains(&a) {
                return Err(invalid(Self::NAME, "/angle_deg"));
            }
        }
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let before = p.snap.clone();
        if let Some(m) = &input.modes {
            m.apply(&mut p.snap.modes);
        }
        if let Some(g) = input.grid_mm {
            p.snap.grid_mm = g;
        }
        if let Some(a) = input.angle_deg {
            p.snap.angle_deg = a;
        }
        if let Some(v) = input.grid_visible {
            p.snap.grid_visible = v;
        }
        Ok(Done {
            output: p.snap.clone(),
            inverse: Inverse::new(
                SnapRestore::NAME,
                RestoreSettingsInput {
                    doc: input.doc,
                    snap: before,
                },
            ),
        })
    }
}

/// `snap.restore` : remet des réglages (annulation de `snap.set`).
pub struct SnapRestore;
impl CommandInfo for SnapRestore {
    type Input = RestoreSettingsInput;
    type Output = SnapSettings;
    const NAME: &'static str = "snap.restore";
    const SUMMARY_KEY: &'static str = "snap-restore-summary";
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "snap": {"angle_deg": 15.0, "grid_mm": 250.0, "grid_visible": false, "modes": {"angle": true, "endpoint": true, "ghost": true, "grid": true, "guide": true, "intersection": true, "midpoint": true, "perpendicular": true}}}"#,
        output: r#"{"angle_deg": 15.0, "grid_mm": 250.0, "grid_visible": false, "modes": {"angle": true, "endpoint": true, "ghost": true, "grid": true, "guide": true, "intersection": true, "midpoint": true, "perpendicular": true}}"#,
    }];
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}
impl Mutation<Workspace> for SnapRestore {
    fn run(
        &self,
        input: RestoreSettingsInput,
        ws: &mut Workspace,
    ) -> Result<Done<SnapSettings>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let before = std::mem::replace(&mut p.snap, input.snap);
        Ok(Done {
            output: p.snap.clone(),
            inverse: Inverse::new(
                Self::NAME,
                RestoreSettingsInput {
                    doc: input.doc,
                    snap: before,
                },
            ),
        })
    }
}

// --- guide.restore ------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé.
    pub doc: String,
    /// Niveau visé.
    pub level_id: ProjectId,
    /// Repères du niveau à remettre (liste complète).
    pub guides: Vec<Guide>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct RestoreOutput {
    /// Nombre de repères du niveau après la remise.
    pub restored: usize,
}

/// `guide.restore` : remet la liste des repères d'un niveau (annulation des `guide.*`).
pub struct GuideRestore;
impl CommandInfo for GuideRestore {
    type Input = RestoreInput;
    type Output = RestoreOutput;
    const NAME: &'static str = "guide.restore";
    const SUMMARY_KEY: &'static str = "guide-restore-summary";
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "level_id": "01a24f84-4c00-7000-8000-000000000002", "guides": []}"#,
        output: r#"{"restored": 0}"#,
    }];
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}
impl Mutation<Workspace> for GuideRestore {
    fn run(
        &self,
        input: RestoreInput,
        ws: &mut Workspace,
    ) -> Result<Done<RestoreOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let level = p
            .levels
            .iter_mut()
            .find(|l| l.id == input.level_id)
            .ok_or_else(|| crate::wall::level_not_found(input.level_id))?;
        let restored = input.guides.len();
        let before = std::mem::replace(&mut level.guides, input.guides);
        Ok(Done {
            output: RestoreOutput { restored },
            inverse: restore(&input.doc, input.level_id, before),
        })
    }
}

fn restore(doc: &str, level_id: ProjectId, guides: Vec<Guide>) -> Inverse {
    Inverse::new(
        GuideRestore::NAME,
        RestoreInput {
            doc: doc.to_owned(),
            level_id,
            guides,
        },
    )
}

// --- guide.create -------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateInput {
    /// Document visé.
    pub doc: String,
    /// Niveau du repère.
    pub level_id: ProjectId,
    /// Point de passage `[x, y]`, en millimètres.
    pub from: [f64; 2],
    /// Second point `[x, y]` ; sinon `angle_deg`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<[f64; 2]>,
    /// Angle de la droite en degrés, depuis l'axe x, sens trigonométrique ; sans `to`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub angle_deg: Option<f64>,
    /// Identifiant imposé (rejeu) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guide_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct CreateOutput {
    pub guide_id: ProjectId,
}

/// `guide.create` (REQ-08) : droite de construction par deux points ou un point et un angle.
pub struct GuideCreate;
impl CommandInfo for GuideCreate {
    type Input = CreateInput;
    type Output = CreateOutput;
    const NAME: &'static str = "guide.create";
    const SUMMARY_KEY: &'static str = "guide-create-summary";
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "level_id": "01a24f84-4c00-7000-8000-000000000002", "from": [0, 1200], "angle_deg": 0}"#,
        output: r#"{"guide_id": "01a24f84-4c00-7000-8000-000000000003"}"#,
    }];
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found", "invalid_input"];
}

/// Direction unitaire du repère.
fn direction(input: &CreateInput) -> Result<[f64; 2], CommandError> {
    let finite = |p: [f64; 2]| p[0].is_finite() && p[1].is_finite();
    if !finite(input.from) {
        return Err(invalid(GuideCreate::NAME, "/from"));
    }
    match (input.to, input.angle_deg) {
        (Some(to), None) => {
            let (dx, dy) = (to[0] - input.from[0], to[1] - input.from[1]);
            let l = dx.hypot(dy);
            if !finite(to) || l < 1e-6 {
                return Err(invalid(GuideCreate::NAME, "/to"));
            }
            Ok([dx / l, dy / l])
        }
        (None, Some(a)) if a.is_finite() => {
            let r = a.to_radians();
            Ok([round(r.cos()), round(r.sin())])
        }
        (None, Some(_)) => Err(invalid(GuideCreate::NAME, "/angle_deg")),
        _ => Err(invalid(GuideCreate::NAME, "/to")),
    }
}

/// Supprime le bruit des fonctions trigonométriques (cos 90° = 6e-17).
fn round(v: f64) -> f64 {
    (v * 1e12).round() / 1e12
}

impl Mutation<Workspace> for GuideCreate {
    fn run(
        &self,
        input: CreateInput,
        ws: &mut Workspace,
    ) -> Result<Done<CreateOutput>, CommandError> {
        let direction = direction(&input)?;
        let id = match input.guide_id {
            Some(id) => id,
            None => ws.new_id(),
        };
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let level = p
            .levels
            .iter_mut()
            .find(|l| l.id == input.level_id)
            .ok_or_else(|| crate::wall::level_not_found(input.level_id))?;
        if level.guides.iter().any(|g| g.id == id) {
            return Err(invalid(Self::NAME, "/guide_id"));
        }
        let before = level.guides.clone();
        level.guides.push(Guide {
            id,
            from: input.from,
            direction,
        });
        Ok(Done {
            output: CreateOutput { guide_id: id },
            inverse: restore(&input.doc, input.level_id, before),
        })
    }

    fn recorded_input(&self, input: &Value, output: &CreateOutput) -> Value {
        let mut v = input.clone();
        v["guide_id"] = output.guide_id.to_string().into();
        v
    }
}

// --- guide.delete -------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    /// Document visé.
    pub doc: String,
    /// Repères à supprimer, sur un ou plusieurs niveaux.
    #[schemars(length(min = 1))]
    pub guide_ids: Vec<ProjectId>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct DeleteOutput {
    pub deleted: usize,
}

/// `guide.delete` : supprime des repères ; l'annulation les remet par `guide.restore`.
pub struct GuideDelete;
impl CommandInfo for GuideDelete {
    type Input = DeleteInput;
    type Output = DeleteOutput;
    const NAME: &'static str = "guide.delete";
    const SUMMARY_KEY: &'static str = "guide-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "object_not_found"];
}
impl Mutation<Workspace> for GuideDelete {
    fn run(
        &self,
        input: DeleteInput,
        ws: &mut Workspace,
    ) -> Result<Done<DeleteOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        for (i, id) in input.guide_ids.iter().enumerate() {
            if !p
                .levels
                .iter()
                .any(|l| l.guides.iter().any(|g| g.id == *id))
            {
                return Err(CommandError::new("object_not_found")
                    .param("object_id", id.to_string())
                    .at(format!("/guide_ids/{i}")));
            }
        }
        let mut steps = Vec::new();
        let mut deleted = 0;
        for level in &mut p.levels {
            let before = level.guides.clone();
            level.guides.retain(|g| !input.guide_ids.contains(&g.id));
            if level.guides.len() != before.len() {
                deleted += before.len() - level.guides.len();
                steps.push(restore(&input.doc, level.id, before));
            }
        }
        let inverse = if steps.len() == 1 {
            steps.pop().expect("une étape")
        } else {
            Inverse::new(
                crate::room::CommandSequence::NAME,
                crate::room::SequenceInput {
                    doc: input.doc.clone(),
                    steps,
                },
            )
        };
        Ok(Done {
            output: DeleteOutput { deleted },
            inverse,
        })
    }
}

// --- guide.list ---------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Document visé.
    pub doc: String,
    /// Niveau visé.
    pub level_id: ProjectId,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ListOutput {
    pub guides: Vec<Guide>,
}

/// `guide.list` : repères d'un niveau.
pub struct GuideList;
impl CommandInfo for GuideList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "guide.list";
    const SUMMARY_KEY: &'static str = "guide-list-summary";
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "level_id": "01a24f84-4c00-7000-8000-000000000002"}"#,
        output: r#"{"guides": []}"#,
    }];
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}
impl Query<Workspace> for GuideList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let level = p
            .levels
            .iter()
            .find(|l| l.id == input.level_id)
            .ok_or_else(|| crate::wall::level_not_found(input.level_id))?;
        Ok(ListOutput {
            guides: level.guides.clone(),
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(SnapGet)?;
    reg.register_mutation(SnapSet)?;
    reg.register_mutation(SnapRestore)?;
    reg.register_mutation(GuideCreate)?;
    reg.register_mutation(GuideDelete)?;
    reg.register_mutation(GuideRestore)?;
    reg.register_query(GuideList)
}
