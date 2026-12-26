//! Cotes manuelles et repères d'altitude (S07.2) : `dimension.create`, `dimension.update`,
//! `dimension.delete`, `level_mark.create`.
//!
//! Rangés avec la cotation de leur vue (`Project::dimensions`, par niveau ou élévation), à part
//! des options automatiques : `dimension.auto` ne les touche pas. Une cote ne garde que ses
//! accroches ; valeur et position sont recalculées à la lecture (`plancraft_geom::annotation`).
//! Quand une commande supprime un objet accroché, la cote ou le repère disparaît dans la même
//! opération d'historique ([`prune`], appelé après chaque commande modifiante) ; annuler rétablit
//! les deux (REQ-05).

use plancraft_geom::annotation::{self, Place};
use plancraft_geom::dimension::Dimensions;
use plancraft_model::{
    Anchor, AnchorRef, DimensionOrientation, LevelMark, ManualDimension, ManualDimensionKind,
    Project, ProjectId,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::dimension::{self as auto, Target};
use crate::file::Nothing;
use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Registry};

/// Décalage par défaut d'une cote manuelle, en mm papier.
pub const DEFAULT_OFFSET_MM: f64 = 8.0;

fn invalid(command: &str, path: &str, detail: &str) -> CommandError {
    CommandError::new(crate::codes::INVALID_INPUT)
        .param("command", command.to_owned())
        .param("field", path.to_owned())
        .param("detail", detail.to_owned())
        .at(path.to_owned())
}

fn anchor_not_found(path: String) -> CommandError {
    CommandError::new("anchor_not_found")
        .param("field", path.clone())
        .at(path)
}

fn dimension_not_found(id: ProjectId) -> CommandError {
    CommandError::new("dimension_not_found")
        .param("dimension_id", id.to_string())
        .at("/dimension_id")
}

/// Vue où se résolvent les accroches d'une cotation rangée sous `id` (`None` : niveau ou
/// élévation disparus).
pub fn place(p: &Project, id: ProjectId) -> Option<Place<'_>> {
    if let Some(l) = p.levels.iter().find(|l| l.id == id) {
        return Some(Place::Plan(l));
    }
    p.elevations
        .iter()
        .any(|e| e.id == id)
        .then_some(Place::Elevation)
}

fn scale(p: &Project, t: Target) -> u32 {
    match t {
        Target::Plan { scale, .. } => scale,
        Target::Elevation(id) => p
            .elevations
            .iter()
            .find(|e| e.id == id)
            .map_or(50, |e| e.scale),
    }
}

/// Cotes manuelles et repères d'une vue, textes posés hors de ceux des cotes automatiques
/// `fixed`.
pub fn compute(p: &Project, t: Target, fixed: &Dimensions) -> Dimensions {
    let (Some(vd), Some(pl)) = (p.dimensions.get(&t.id()), place(p, t.id())) else {
        return Dimensions::default();
    };
    annotation::manual(
        p,
        pl,
        &vd.manual,
        &vd.level_marks,
        &auto::style(p, t.id()),
        scale(p, t),
        &p.language,
        fixed,
    )
}

/// Vrai si la cote `id` de la vue `view` a quelque chose à mesurer.
fn drawn(p: &Project, view: ProjectId, id: ProjectId) -> bool {
    let target = match place(p, view) {
        Some(Place::Plan(_)) => Target::Plan {
            level: view,
            scale: 50,
        },
        _ => Target::Elevation(view),
    };
    compute(p, target, &Dimensions::default())
        .dimensions
        .iter()
        .any(|d| d.id == Some(id))
}

/// Après chaque commande modifiante : retire les cotes et repères dont un objet accroché a
/// disparu ; étape d'annulation qui remet la cotation d'avant la commande.
pub fn prune(before: &Workspace, after: &mut Workspace) -> Vec<(String, Inverse)> {
    let mut steps = Vec::new();
    for (name, doc) in after.docs.iter_mut() {
        let p = &doc.project;
        let mut next = p.dimensions.clone();
        for (id, vd) in next.iter_mut() {
            let Some(pl) = place(p, *id) else {
                continue;
            };
            vd.manual.retain(|d| annotation::resolves(p, pl, d));
            vd.level_marks
                .retain(|m| annotation::mark_resolves(p, pl, m));
        }
        if next == p.dimensions {
            continue;
        }
        let prev = before
            .docs
            .get(name)
            .map(|d| d.project.dimensions.clone())
            .unwrap_or_default();
        doc.project.dimensions = next;
        steps.push((
            name.clone(),
            Inverse::new(
                auto::DimensionRestore::NAME,
                auto::RestoreInput {
                    doc: name.clone(),
                    dimensions: prev,
                },
            ),
        ));
    }
    steps
}

fn restore(ws: &Workspace, doc: &str) -> Result<Inverse, CommandError> {
    Ok(Inverse::new(
        auto::DimensionRestore::NAME,
        auto::RestoreInput {
            doc: doc.to_owned(),
            dimensions: ws.doc(doc)?.project.dimensions.clone(),
        },
    ))
}

/// Contrôle une accroche : objet ou point, l'un des deux ; elle doit se résoudre dans la vue.
fn check_anchor(
    command: &str,
    p: &Project,
    pl: Place,
    a: &Anchor,
    path: String,
    wall_only: bool,
) -> Result<(), CommandError> {
    match (a.object_id, a.point) {
        (Some(_), Some(_)) | (None, None) => {
            return Err(invalid(command, &path, "objet ou point, l'un des deux"))
        }
        (None, Some(_)) if a.reference.is_some() => {
            return Err(invalid(command, &path, "ref seulement avec un objet"))
        }
        (Some(_), None) if matches!(pl, Place::Elevation) => {
            return Err(invalid(
                command,
                &path,
                "élévation : accroches par points libres",
            ))
        }
        _ => {}
    }
    if let Some(q) = a.point {
        if !(q[0].is_finite() && q[1].is_finite()) {
            return Err(invalid(command, &path, "point fini attendu"));
        }
    }
    let probe = ManualDimension {
        id: ProjectId::nil(),
        kind: if wall_only {
            ManualDimensionKind::Angular
        } else {
            ManualDimensionKind::Linear
        },
        anchors: vec![*a],
        orientation: DimensionOrientation::Aligned,
        offset_mm: 0.0,
        override_text: None,
    };
    if annotation::resolves(p, pl, &probe) {
        Ok(())
    } else {
        Err(anchor_not_found(path))
    }
}

// --- dimension.create ------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateInput {
    /// Document visé.
    pub doc: String,
    /// Vue : vue plan (son niveau actif) ou identifiant d'élévation.
    pub view_id: String,
    pub kind: ManualDimensionKind,
    /// Deux accroches (linéaire), deux murs (angulaire), trois points d'un arc (rayon). Chaque
    /// accroche : `{object_id, ref?}` ou `{point: [x, y]}`.
    #[schemars(length(min = 2, max = 3))]
    pub anchors: Vec<Anchor>,
    /// Cote linéaire : `aligned` (défaut), `horizontal`, `vertical`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orientation: Option<DimensionOrientation>,
    /// Décalage de la ligne de cote en mm papier (défaut 8 ; signé) ; rayon de l'arc d'une
    /// cote angulaire.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset_mm: Option<f64>,
    /// Texte affiché à la place de la valeur (REQ-09).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub override_text: Option<String>,
    /// Identifiant imposé (rejeu) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dimension_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct CreateOutput {
    pub dimension_id: ProjectId,
    /// Valeur mesurée : mm (linéaire, rayon) ou degrés (angulaire).
    pub value: f64,
}

pub struct DimensionCreate;
impl CommandInfo for DimensionCreate {
    type Input = CreateInput;
    type Output = CreateOutput;
    const NAME: &'static str = "dimension.create";
    const SUMMARY_KEY: &'static str = "dimension-create-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "view_not_found",
        "anchor_not_found",
        "dimension_empty",
        "layer_locked",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for DimensionCreate {
    fn run(
        &self,
        input: CreateInput,
        ws: &mut Workspace,
    ) -> Result<Done<CreateOutput>, CommandError> {
        let name = Self::NAME;
        let t = auto::target(ws, &input.doc, &input.view_id)?;
        let p = &ws.doc(&input.doc)?.project;
        let pl = place(p, t.id()).ok_or_else(|| crate::view::view_not_found(&input.view_id))?;
        let wanted = match input.kind {
            ManualDimensionKind::Linear | ManualDimensionKind::Angular => 2,
            ManualDimensionKind::Radius => 3,
        };
        if input.anchors.len() != wanted {
            return Err(invalid(name, "/anchors", "nombre d'accroches"));
        }
        if input.orientation.is_some() && input.kind != ManualDimensionKind::Linear {
            return Err(invalid(name, "/orientation", "cote linéaire seulement"));
        }
        if let Some(o) = input.offset_mm {
            if !o.is_finite() {
                return Err(invalid(name, "/offset_mm", "nombre fini attendu"));
            }
        }
        let angular = input.kind == ManualDimensionKind::Angular;
        for (i, a) in input.anchors.iter().enumerate() {
            if angular && (a.object_id.is_none() || a.reference.is_some()) {
                return Err(invalid(
                    name,
                    &format!("/anchors/{i}"),
                    "cote angulaire : deux murs",
                ));
            }
            check_anchor(name, p, pl, a, format!("/anchors/{i}"), angular)?;
        }
        let id = match input.dimension_id {
            Some(id) => id,
            None => ws.new_id(),
        };
        let inverse = restore(ws, &input.doc)?;
        let p = &mut ws.doc_mut(&input.doc)?.project;
        p.dimensions
            .entry(t.id())
            .or_default()
            .manual
            .push(ManualDimension {
                id,
                kind: input.kind,
                anchors: input.anchors,
                orientation: input.orientation.unwrap_or_default(),
                offset_mm: input.offset_mm.unwrap_or(DEFAULT_OFFSET_MM),
                override_text: input.override_text,
            });
        let d = compute(p, t, &Dimensions::default());
        let value = d
            .dimensions
            .iter()
            .find(|d| d.id == Some(id))
            .map(|d| d.value)
            .ok_or_else(|| {
                // Même refus que `dimension.update`.
                if matches!(
                    input.orientation,
                    Some(DimensionOrientation::Horizontal | DimensionOrientation::Vertical)
                ) {
                    return CommandError::new("dimension_empty").at("/orientation");
                }
                invalid(
                    name,
                    "/anchors",
                    "rien à coter (points confondus, alignés ou murs parallèles)",
                )
            })?;
        Ok(Done {
            output: CreateOutput {
                dimension_id: id,
                value,
            },
            inverse,
        })
    }

    fn recorded_input(&self, input: &Value, output: &CreateOutput) -> Value {
        let mut v = input.clone();
        v["dimension_id"] = output.dimension_id.to_string().into();
        v
    }
}

// --- dimension.update ------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateInput {
    /// Document visé.
    pub doc: String,
    pub dimension_id: ProjectId,
    /// Décalage de la ligne de cote en mm papier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset_mm: Option<f64>,
    /// Texte forcé ; `null` : la valeur revient.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::template::present"
    )]
    #[schemars(with = "Option<String>")]
    pub override_text: Option<Option<String>>,
    /// Cote linéaire : `aligned`, `horizontal`, `vertical`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orientation: Option<DimensionOrientation>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct DimensionOutput {
    pub dimension_id: ProjectId,
}

pub struct DimensionUpdate;
impl CommandInfo for DimensionUpdate {
    type Input = UpdateInput;
    type Output = DimensionOutput;
    const NAME: &'static str = "dimension.update";
    const SUMMARY_KEY: &'static str = "dimension-update-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "dimension_not_found",
        "dimension_empty",
        "layer_locked",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for DimensionUpdate {
    fn run(
        &self,
        input: UpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<DimensionOutput>, CommandError> {
        let name = Self::NAME;
        if let Some(o) = input.offset_mm {
            if !o.is_finite() {
                return Err(invalid(name, "/offset_mm", "nombre fini attendu"));
            }
        }
        if let Some(Some(t)) = &input.override_text {
            if t.is_empty() {
                return Err(invalid(name, "/override_text", "texte non vide attendu"));
            }
        }
        let inverse = restore(ws, &input.doc)?;
        let replaying = ws.replaying();
        let id = input.dimension_id;
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (view, d) = p
            .dimensions
            .iter_mut()
            .flat_map(|(view, vd)| vd.manual.iter_mut().map(|d| (*view, d)))
            .find(|(_, d)| d.id == id)
            .ok_or_else(|| dimension_not_found(id))?;
        let turned = input.orientation.is_some_and(|o| o != d.orientation);
        if let Some(o) = input.orientation {
            if d.kind != ManualDimensionKind::Linear {
                return Err(invalid(name, "/orientation", "cote linéaire seulement"));
            }
            d.orientation = o;
        }
        if let Some(o) = input.offset_mm {
            d.offset_mm = o;
        }
        if let Some(t) = input.override_text {
            d.override_text = t;
        }
        // Une cote qui mesure zéro ne se dessine plus et ne se sélectionne plus.
        if turned && !replaying && !drawn(p, view, id) {
            return Err(CommandError::new("dimension_empty").at("/orientation"));
        }
        Ok(Done {
            output: DimensionOutput { dimension_id: id },
            inverse,
        })
    }
}

// --- dimension.delete ------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    /// Document visé.
    pub doc: String,
    /// Cote manuelle ou repère d'altitude.
    pub dimension_id: ProjectId,
}

pub struct DimensionDelete;
impl CommandInfo for DimensionDelete {
    type Input = DeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "dimension.delete";
    const SUMMARY_KEY: &'static str = "dimension-delete-summary";
    const ERRORS: &'static [&'static str] =
        &["doc_not_found", "dimension_not_found", "layer_locked"];
}

impl Mutation<Workspace> for DimensionDelete {
    fn run(&self, input: DeleteInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let inverse = restore(ws, &input.doc)?;
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let id = input.dimension_id;
        let mut found = false;
        for vd in p.dimensions.values_mut() {
            let n = vd.manual.len() + vd.level_marks.len();
            vd.manual.retain(|d| d.id != id);
            vd.level_marks.retain(|m| m.id != id);
            found |= vd.manual.len() + vd.level_marks.len() != n;
        }
        if !found {
            return Err(dimension_not_found(id));
        }
        Ok(Done {
            output: Nothing {},
            inverse,
        })
    }
}

// --- level_mark.create -----------------------------------------------------------------------

/// Objet visé par un repère d'altitude.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ObjectRef {
    pub object_id: ProjectId,
    /// Mur : `top` (haut du mur) ; ouverture : `sill` (défaut) ou `head`.
    #[serde(default, rename = "ref", skip_serializing_if = "Option::is_none")]
    pub reference: Option<AnchorRef>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MarkInput {
    /// Document visé.
    pub doc: String,
    /// Vue : vue plan (son niveau actif) ou identifiant d'élévation.
    pub view_id: String,
    /// Point visé `[x, y]` en plan (dessus du plancher du niveau) ou `[u, z]` en élévation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub point: Option<[f64; 2]>,
    /// Objet visé en plan : mur, ouverture, plancher, pièce.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub object_ref: Option<ObjectRef>,
    /// Identifiant imposé (rejeu) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mark_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct MarkOutput {
    pub mark_id: ProjectId,
    /// Altitude par rapport au zéro du projet, en mm.
    pub elevation_mm: f64,
}

pub struct LevelMarkCreate;
impl CommandInfo for LevelMarkCreate {
    type Input = MarkInput;
    type Output = MarkOutput;
    const NAME: &'static str = "level_mark.create";
    const SUMMARY_KEY: &'static str = "level-mark-create-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "view_not_found",
        "anchor_not_found",
        "layer_locked",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for LevelMarkCreate {
    fn run(&self, input: MarkInput, ws: &mut Workspace) -> Result<Done<MarkOutput>, CommandError> {
        let name = Self::NAME;
        let t = auto::target(ws, &input.doc, &input.view_id)?;
        let p = &ws.doc(&input.doc)?.project;
        let pl = place(p, t.id()).ok_or_else(|| crate::view::view_not_found(&input.view_id))?;
        let anchor = Anchor {
            object_id: input.object_ref.map(|o| o.object_id),
            reference: input.object_ref.and_then(|o| o.reference),
            point: input.point,
        };
        if input.point.is_some() && input.object_ref.is_some() {
            return Err(invalid(name, "/point", "point ou objet, l'un des deux"));
        }
        let path = if input.object_ref.is_some() {
            "/object_ref"
        } else {
            "/point"
        };
        check_anchor(name, p, pl, &anchor, path.to_owned(), false)?;
        let elevation_mm =
            annotation::mark_elevation(pl, &anchor).ok_or_else(|| anchor_not_found(path.into()))?;
        let id = match input.mark_id {
            Some(id) => id,
            None => ws.new_id(),
        };
        let inverse = restore(ws, &input.doc)?;
        let p = &mut ws.doc_mut(&input.doc)?.project;
        p.dimensions
            .entry(t.id())
            .or_default()
            .level_marks
            .push(LevelMark { id, anchor });
        Ok(Done {
            output: MarkOutput {
                mark_id: id,
                elevation_mm,
            },
            inverse,
        })
    }

    fn recorded_input(&self, input: &Value, output: &MarkOutput) -> Value {
        let mut v = input.clone();
        v["mark_id"] = output.mark_id.to_string().into();
        v
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(DimensionCreate)?;
    reg.register_mutation(DimensionUpdate)?;
    reg.register_mutation(DimensionDelete)?;
    reg.register_mutation(LevelMarkCreate)?;
    // Accroche visée sous le curseur (S24.10).
    crate::dimension_pick::register(reg)
}
