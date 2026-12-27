//! Cotation automatique (S07.1).
//!
//! Le projet garde, par niveau (vue plan) ou par élévation, les options de la cotation
//! automatique et le style des cotes (`Project::dimensions`). Les cotes sont calculées à la
//! lecture par `plancraft_geom::dimension` : elles suivent les murs et les ouvertures (REQ-06),
//! et relancer `dimension.auto` remplace les cotes automatiques sans toucher aux autres
//! (REQ-10).

use std::collections::BTreeMap;

use plancraft_geom::dimension::{self, Dimensions};
use plancraft_geom::temporary::Temporary;
use plancraft_model::{
    AutoDimensions, DimensionArrow, DimensionStyle, DimensionUnit, Project, ProjectId,
    ViewDimensions,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::file::Nothing;
use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

/// Vue cotée : niveau en plan (échelle de la vue) ou élévation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Target {
    Plan { level: ProjectId, scale: u32 },
    Elevation(ProjectId),
}

impl Target {
    /// Identifiant sous lequel la cotation est rangée dans le projet.
    pub fn id(self) -> ProjectId {
        match self {
            Self::Plan { level, .. } => level,
            Self::Elevation(id) => id,
        }
    }
}

/// Vue `view_id` du document : identifiant d'élévation, ou vue plan de la session (son niveau
/// actif).
pub fn target(ws: &Workspace, doc: &str, view_id: &str) -> Result<Target, CommandError> {
    let p = &ws.doc(doc)?.project;
    if let Some(e) = crate::elevation::by_view(p, view_id) {
        return Ok(Target::Elevation(e.id));
    }
    let v = crate::view::view(ws, doc, view_id)?;
    let level = v
        .active_level(p)
        .ok_or_else(|| crate::view::view_not_found(view_id))?;
    Ok(Target::Plan {
        level,
        scale: v.scale,
    })
}

/// Style des cotes d'une vue : celui enregistré, sinon le style par défaut du projet.
pub fn style(p: &Project, id: ProjectId) -> DimensionStyle {
    p.dimensions
        .get(&id)
        .and_then(|d| d.style)
        .unwrap_or_else(|| DimensionStyle::default_for(p))
}

/// Cotes automatiques d'une vue (vide sans cotation automatique).
pub fn compute(p: &Project, t: Target) -> Result<Dimensions, CommandError> {
    let Some(auto) = p.dimensions.get(&t.id()).and_then(|d| d.auto) else {
        return Ok(Dimensions::default());
    };
    let st = style(p, t.id());
    match t {
        Target::Plan { level, scale } => {
            let Some(l) = p.levels.iter().find(|l| l.id == level) else {
                return Ok(Dimensions::default());
            };
            Ok(dimension::plan(p, l, &auto, &st, scale, &p.language))
        }
        Target::Elevation(id) => {
            let e = crate::elevation::find(p, id)?;
            let d = crate::elevation::drawing(p, e)?;
            let kitchen = crate::kitchen_services::chains(p, e, &d);
            Ok(dimension::elevation_with(
                p,
                e,
                &d,
                &st,
                &p.language,
                kitchen,
            ))
        }
    }
}

fn invalid(command: &str, path: &str, detail: &str) -> CommandError {
    CommandError::new(crate::codes::INVALID_INPUT)
        .param("command", command.to_owned())
        .param("field", path.to_owned())
        .param("detail", detail.to_owned())
        .at(path.to_owned())
}

// --- dimension.restore (inverse commun) ------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé.
    pub doc: String,
    /// Cotation des vues du projet à remettre.
    pub dimensions: BTreeMap<ProjectId, ViewDimensions>,
}

/// `dimension.restore` : remet la cotation des vues (annulation des commandes `dimension.*`).
pub struct DimensionRestore;
impl CommandInfo for DimensionRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "dimension.restore";
    const SUMMARY_KEY: &'static str = "dimension-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "layer_locked"];
}
impl Mutation<Workspace> for DimensionRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let before = std::mem::replace(&mut p.dimensions, input.dimensions);
        Ok(Done {
            output: Nothing {},
            inverse: restore(&input.doc, before),
        })
    }
}

fn restore(doc: &str, dimensions: BTreeMap<ProjectId, ViewDimensions>) -> Inverse {
    Inverse::new(
        DimensionRestore::NAME,
        RestoreInput {
            doc: doc.to_owned(),
            dimensions,
        },
    )
}

// --- dimension.auto --------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AutoInput {
    /// Document visé.
    pub doc: String,
    /// Vue cotée : vue plan (son niveau actif) ou identifiant d'élévation.
    pub view_id: String,
    /// Chaînes extérieures (défaut : oui).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exterior: Option<bool>,
    /// Deux dimensions intérieures par pièce (défaut : oui).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interior: Option<bool>,
    /// Largeur et position des ouvertures (défaut : oui).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub openings: Option<bool>,
    /// Largeur × hauteur et allège près des fenêtres (défaut : oui).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opening_heights: Option<bool>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct AutoOutput {
    /// Cotes et notes automatiques de la vue après la commande.
    pub created: usize,
    /// Cotes et notes automatiques remplacées.
    pub removed: usize,
}

pub struct DimensionAuto;
impl CommandInfo for DimensionAuto {
    type Input = AutoInput;
    type Output = AutoOutput;
    const NAME: &'static str = "dimension.auto";
    const SUMMARY_KEY: &'static str = "dimension-auto-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "view_not_found",
        "wall_not_found",
        "layer_locked",
    ];
}

impl Mutation<Workspace> for DimensionAuto {
    fn run(&self, input: AutoInput, ws: &mut Workspace) -> Result<Done<AutoOutput>, CommandError> {
        let t = target(ws, &input.doc, &input.view_id)?;
        let p = &ws.doc(&input.doc)?.project;
        let removed = compute(p, t)?.count();
        let d = AutoDimensions::default();
        let auto = AutoDimensions {
            exterior: input.exterior.unwrap_or(d.exterior),
            interior: input.interior.unwrap_or(d.interior),
            openings: input.openings.unwrap_or(d.openings),
            opening_heights: input.opening_heights.unwrap_or(d.opening_heights),
        };
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let before = p.dimensions.clone();
        p.dimensions.entry(t.id()).or_default().auto = Some(auto);
        let created = compute(p, t)?.count();
        Ok(Done {
            output: AutoOutput { created, removed },
            inverse: restore(&input.doc, before),
        })
    }
}

// --- dimension.auto_style --------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StyleInput {
    /// Document visé.
    pub doc: String,
    /// Vue : vue plan (son niveau actif) ou identifiant d'élévation.
    pub view_id: String,
    /// Extrémités des lignes de cote : `tick` (trait oblique), `arrow`, `dot`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arrow: Option<DimensionArrow>,
    /// Hauteur des textes en mm sur le papier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub text_mm: Option<f64>,
    /// Unité des valeurs : `cm`, `mm` ou `m`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<DimensionUnit>,
    /// Pas d'arrondi dans l'unité (1 : au centimètre près en `cm`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub precision: Option<f64>,
    /// Distance entre le bâtiment et la première chaîne, puis entre chaînes, en mm papier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub offset_mm: Option<f64>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct StyleOutput {
    pub view_id: String,
    /// Style appliqué.
    pub style: DimensionStyle,
}

pub struct DimensionAutoStyle;
impl CommandInfo for DimensionAutoStyle {
    type Input = StyleInput;
    type Output = StyleOutput;
    const NAME: &'static str = "dimension.auto_style";
    const SUMMARY_KEY: &'static str = "dimension-auto-style-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "view_not_found",
        "layer_locked",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for DimensionAutoStyle {
    fn run(
        &self,
        input: StyleInput,
        ws: &mut Workspace,
    ) -> Result<Done<StyleOutput>, CommandError> {
        let t = target(ws, &input.doc, &input.view_id)?;
        for (path, v) in [
            ("/text_mm", input.text_mm),
            ("/precision", input.precision),
            ("/offset_mm", input.offset_mm),
        ] {
            if let Some(v) = v {
                if !(v.is_finite() && v > 0.0) {
                    return Err(invalid(Self::NAME, path, "valeur positive attendue"));
                }
            }
        }
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let before = p.dimensions.clone();
        let mut s = style(p, t.id());
        if let Some(a) = input.arrow {
            s.arrow = a;
        }
        if let Some(v) = input.text_mm {
            s.text_mm = v;
        }
        if let Some(u) = input.unit {
            // Changer d'unité sans préciser l'arrondi : arrondi habituel de la nouvelle unité.
            if input.precision.is_none() && u != s.unit {
                s.precision = if u == DimensionUnit::M { 0.01 } else { 1.0 };
            }
            s.unit = u;
        }
        if let Some(v) = input.precision {
            s.precision = v;
        }
        if let Some(v) = input.offset_mm {
            s.offset_mm = v;
        }
        p.dimensions.entry(t.id()).or_default().style = Some(s);
        Ok(Done {
            output: StyleOutput {
                view_id: input.view_id,
                style: s,
            },
            inverse: restore(&input.doc, before),
        })
    }
}

// --- dimension.list --------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Document visé.
    pub doc: String,
    /// Vue : vue plan (son niveau actif) ou identifiant d'élévation.
    pub view_id: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    /// Niveau ou élévation coté.
    pub target_id: ProjectId,
    /// Options de la cotation automatique ; absentes : pas de cotation automatique.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auto: Option<AutoDimensions>,
    pub style: DimensionStyle,
    /// Cotes automatiques calculées, en mm du plan (ou `[u, z]` du dessin d'une élévation).
    pub dimensions: Dimensions,
    /// Cotes manuelles et repères d'altitude (S07.2), calculés depuis leurs accroches.
    pub manual: Dimensions,
}

pub struct DimensionList;
impl CommandInfo for DimensionList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "dimension.list";
    const SUMMARY_KEY: &'static str = "dimension-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "view_not_found", "wall_not_found"];
}

impl Query<Workspace> for DimensionList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let t = target(ws, &input.doc, &input.view_id)?;
        let p = &ws.doc(&input.doc)?.project;
        let dimensions = compute(p, t)?;
        let manual = crate::annotation::compute(p, t, &dimensions);
        Ok(ListOutput {
            target_id: t.id(),
            auto: p.dimensions.get(&t.id()).and_then(|d| d.auto),
            style: style(p, t.id()),
            dimensions,
            manual,
        })
    }
}

// --- dimension.temporary (S07.4) -------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TemporaryInput {
    /// Document visé.
    pub doc: String,
    /// Objet sélectionné : mur ou ouverture.
    pub object_id: ProjectId,
}

pub struct DimensionTemporary;
impl CommandInfo for DimensionTemporary {
    type Input = TemporaryInput;
    type Output = Temporary;
    const NAME: &'static str = "dimension.temporary";
    const SUMMARY_KEY: &'static str = "dimension-temporary-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "object_not_found"];
}

/// Cotes temporaires de l'objet `id`, calculées depuis le modèle (lecture seule, rien n'est
/// enregistré).
pub fn temporary(p: &Project, id: ProjectId) -> Result<Temporary, CommandError> {
    plancraft_geom::temporary::temporary(p, id).ok_or_else(|| {
        CommandError::new("object_not_found")
            .param("object_id", id.to_string())
            .at("/object_id")
    })
}

impl Query<Workspace> for DimensionTemporary {
    fn run(&self, input: TemporaryInput, ws: &Workspace) -> Result<Temporary, CommandError> {
        temporary(&ws.doc(&input.doc)?.project, input.object_id)
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(DimensionAuto)?;
    reg.register_mutation(DimensionAutoStyle)?;
    reg.register_mutation(DimensionRestore)?;
    reg.register_query(DimensionList)?;
    reg.register_query(DimensionTemporary)
}
