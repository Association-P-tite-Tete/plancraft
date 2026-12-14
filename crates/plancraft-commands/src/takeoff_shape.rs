//! Formes de métré (S17.2) : `takeoff.shape.create`, `takeoff.shape.update`,
//! `takeoff.shape.delete` et `takeoff.shape.restore`.
//!
//! Une forme de métré est une surface (polygone fermé) ou une longueur (polyligne ouverte)
//! dessinée sur un niveau pour métrer ce que le modèle ne contient pas : zone de ragréage,
//! saignée, tranchée. Elle porte un nom, une catégorie d'ouvrage, un lot de travaux, un lot du
//! projet et une phase ; la pièce qui la contient est retrouvée à chaque calcul (REQ-04). Le moteur
//! de métrés (S17.1) en tire une ligne par forme (REQ-07). Les objets du bâtiment ne changent pas.

use plancraft_model::{Level, PhaseState, Project, ProjectId, TakeoffShape};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::file::Nothing;
use crate::project::Workspace;
use crate::wall::{invalid, level_not_found};
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Registry};

/// Quantité d'une forme.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quantity {
    /// Surface en m² (forme fermée) ou longueur en ml (forme ouverte), non arrondie.
    pub quantity: f64,
    /// `m2` ou `ml`.
    pub unit: &'static str,
    /// Surface verticale en m² d'une longueur qui a une hauteur (REQ-06).
    pub vertical_area: Option<f64>,
}

fn length(points: &[[f64; 2]]) -> f64 {
    points
        .windows(2)
        .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
        .sum()
}

/// Sommets d'un polygone sans le dernier s'il répète le premier.
fn ring(points: &[[f64; 2]]) -> &[[f64; 2]] {
    match points {
        [first, .., last] if points.len() > 3 && first == last => &points[..points.len() - 1],
        _ => points,
    }
}

/// Surface ou longueur de la forme (REQ-05), et surface verticale (REQ-06).
pub fn quantity(sh: &TakeoffShape) -> Quantity {
    if sh.closed {
        Quantity {
            quantity: plancraft_geom::signed_area(ring(&sh.points)).abs() / 1e6,
            unit: "m2",
            vertical_area: None,
        }
    } else {
        let len = length(&sh.points);
        Quantity {
            quantity: len / 1000.0,
            unit: "ml",
            vertical_area: sh.height.map(|h| len * h / 1e6),
        }
    }
}

/// Point qui représente la forme : centre de gravité d'une surface, milieu (en longueur) d'une
/// polyligne.
pub fn anchor(sh: &TakeoffShape) -> [f64; 2] {
    let pts = ring(&sh.points);
    if sh.closed {
        let a = plancraft_geom::signed_area(pts);
        if a.abs() > 1e-9 {
            let (mut cx, mut cy) = (0.0, 0.0);
            for i in 0..pts.len() {
                let (p, q) = (pts[i], pts[(i + 1) % pts.len()]);
                let k = p[0] * q[1] - q[0] * p[1];
                cx += (p[0] + q[0]) * k;
                cy += (p[1] + q[1]) * k;
            }
            return [cx / (6.0 * a), cy / (6.0 * a)];
        }
    }
    let mut rest = length(pts) / 2.0;
    for w in pts.windows(2) {
        let l = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        if l >= rest && l > 0.0 {
            let t = rest / l;
            return [
                w[0][0] + (w[1][0] - w[0][0]) * t,
                w[0][1] + (w[1][1] - w[0][1]) * t,
            ];
        }
        rest -= l;
    }
    pts.first().copied().unwrap_or([0.0, 0.0])
}

/// Pièce du niveau qui contient la forme (REQ-04), par son point représentatif.
pub fn room_of(level: &Level, sh: &TakeoffShape) -> Option<ProjectId> {
    let at = anchor(sh);
    level
        .rooms
        .iter()
        .find(|r| plancraft_geom::ceiling::contains(&r.polygon, at))
        .map(|r| r.id)
}

/// Nombre à deux décimales, virgule sauf en anglais.
fn decimal(v: f64, language: &str) -> String {
    let s = format!("{:.2}", round(v));
    if language.starts_with("en") {
        s
    } else {
        s.replace('.', ",")
    }
}

/// Texte affiché sur la forme dans la vue Métrés (REQ-08) : nom et quantité, par exemple
/// `Ragréage 6,00 m²` ou `Saignée 4,00 ml / 4,80 m²`.
pub fn label(sh: &TakeoffShape, language: &str) -> String {
    let q = quantity(sh);
    let unit = if q.unit == "m2" { "m²" } else { "ml" };
    let mut s = format!("{} {} {unit}", sh.name, decimal(q.quantity, language));
    if let Some(v) = q.vertical_area {
        s.push_str(&format!(" / {} m²", decimal(v, language)));
    }
    s
}

fn shape_not_found(id: ProjectId) -> CommandError {
    CommandError::new("shape_not_found")
        .param("shape_id", id.to_string())
        .at("/shape_id")
}

fn invalid_polygon() -> CommandError {
    CommandError::new("invalid_polygon").at("/points")
}

/// Niveau et rang de la forme `id`.
fn find(p: &Project, id: ProjectId) -> Option<(usize, usize)> {
    p.levels.iter().enumerate().find_map(|(li, l)| {
        l.takeoff_shapes
            .iter()
            .position(|s| s.id == id)
            .map(|si| (li, si))
    })
}

/// Contrôle d'une forme complète : géométrie (REQ-09), nom, catégorie, lot.
fn check(command: &str, p: &Project, sh: &TakeoffShape) -> Result<(), CommandError> {
    if sh.points.iter().flatten().any(|v| !v.is_finite()) {
        return Err(invalid(command, "/points"));
    }
    if sh.closed {
        let r = ring(&sh.points);
        if !plancraft_geom::slabs::is_simple(r) {
            return Err(invalid_polygon());
        }
        if sh.height.is_some() {
            return Err(invalid(command, "/height"));
        }
    } else if sh.points.len() < 2 || length(&sh.points) <= 0.0 {
        return Err(invalid(command, "/points"));
    }
    if sh.height.is_some_and(|h| !h.is_finite() || h <= 0.0) {
        return Err(invalid(command, "/height"));
    }
    if sh.name.trim().is_empty() {
        return Err(invalid(command, "/name"));
    }
    if sh.category.trim().is_empty() {
        return Err(invalid(command, "/category"));
    }
    if sh.trade.as_deref().is_some_and(|t| t.trim().is_empty()) {
        return Err(invalid(command, "/trade"));
    }
    if let Some(lot) = sh.lot_id {
        if !p.lots.iter().any(|l| l.id == lot) {
            return Err(CommandError::new("lot_not_found")
                .param("lot_id", lot.to_string())
                .at("/lot_id"));
        }
    }
    Ok(())
}

/// Résultat commun à la création et à la modification.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ShapeOutput {
    pub shape_id: ProjectId,
    /// Surface en m² ou longueur en ml, arrondie au centième.
    pub quantity: f64,
    /// `m2` (surface) ou `ml` (longueur).
    pub unit: String,
    /// Surface verticale en m² d'une longueur qui a une hauteur.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vertical_area: Option<f64>,
    /// Pièce qui contient la forme.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub room_id: Option<ProjectId>,
}

fn round(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn output(level: &Level, sh: &TakeoffShape) -> ShapeOutput {
    let q = quantity(sh);
    ShapeOutput {
        shape_id: sh.id,
        quantity: round(q.quantity),
        unit: q.unit.to_owned(),
        vertical_area: q.vertical_area.map(round),
        room_id: room_of(level, sh),
    }
}

fn restore_inverse(doc: String, level_id: ProjectId, shapes: Vec<TakeoffShape>) -> Inverse {
    Inverse::new(
        TakeoffShapeRestore::NAME,
        RestoreInput {
            doc,
            level_id,
            shapes,
        },
    )
}

// --- takeoff.shape.create --------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateInput {
    /// Document visé.
    pub doc: String,
    pub level_id: ProjectId,
    /// Sommets `[x, y]` en mm : au moins 3 pour une surface, 2 pour une longueur.
    #[schemars(length(min = 2))]
    pub points: Vec<[f64; 2]>,
    /// `true` : surface (polygone fermé) ; `false` : longueur (polyligne ouverte).
    pub closed: bool,
    /// Nom de l'ouvrage (ex. `Ragréage`).
    #[schemars(length(min = 1))]
    pub name: String,
    /// Catégorie d'ouvrage (ex. `floor_covering`, ou une catégorie libre).
    #[schemars(length(min = 1))]
    pub category: String,
    /// Lot de travaux ; absent : celui de la règle de la catégorie, sinon `other`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trade: Option<String>,
    /// Lot du projet ; absent : celui de la pièce qui contient la forme.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lot_id: Option<ProjectId>,
    /// Phase de l'ouvrage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<PhaseState>,
    /// Hauteur d'une longueur en mm (surface verticale) ; refusée pour une surface.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub height: Option<f64>,
    /// Identifiant imposé (rejeu) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape_id: Option<ProjectId>,
}

pub struct TakeoffShapeCreate;
impl CommandInfo for TakeoffShapeCreate {
    type Input = CreateInput;
    type Output = ShapeOutput;
    const NAME: &'static str = "takeoff.shape.create";
    const SUMMARY_KEY: &'static str = "takeoff-shape-create-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "level_not_found",
        "lot_not_found",
        "invalid_polygon",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for TakeoffShapeCreate {
    fn run(
        &self,
        input: CreateInput,
        ws: &mut Workspace,
    ) -> Result<Done<ShapeOutput>, CommandError> {
        let fresh = ws.new_id();
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let li = p
            .levels
            .iter()
            .position(|l| l.id == input.level_id)
            .ok_or_else(|| level_not_found(input.level_id))?;
        let id = input.shape_id.unwrap_or(fresh);
        if find(p, id).is_some() {
            return Err(invalid(Self::NAME, "/shape_id"));
        }
        let sh = TakeoffShape {
            id,
            name: input.name.trim().to_owned(),
            category: input.category.trim().to_owned(),
            trade: input.trade.map(|t| t.trim().to_owned()),
            points: input.points,
            closed: input.closed,
            height: input.height,
            lot_id: input.lot_id,
            phase: input.phase,
        };
        check(Self::NAME, p, &sh)?;
        let level = &mut p.levels[li];
        let out = output(level, &sh);
        let inverse = restore_inverse(input.doc, level.id, level.takeoff_shapes.clone());
        level.takeoff_shapes.push(sh);
        Ok(Done {
            output: out,
            inverse,
        })
    }

    fn recorded_input(&self, input: &Value, output: &ShapeOutput) -> Value {
        let mut v = input.clone();
        v["shape_id"] = Value::String(output.shape_id.to_string());
        v
    }
}

// --- takeoff.shape.update --------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateInput {
    /// Document visé.
    pub doc: String,
    pub shape_id: ProjectId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 2))]
    pub points: Option<Vec<[f64; 2]>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub category: Option<String>,
    /// Lot de travaux ; `null` : celui de la règle de la catégorie.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::template::present"
    )]
    #[schemars(with = "Option<String>")]
    pub trade: Option<Option<String>>,
    /// Lot du projet ; `null` : celui de la pièce.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::template::present"
    )]
    #[schemars(with = "Option<ProjectId>")]
    pub lot_id: Option<Option<ProjectId>>,
    /// Phase ; `null` : sans phase.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::template::present"
    )]
    #[schemars(with = "Option<PhaseState>")]
    pub phase: Option<Option<PhaseState>>,
    /// Hauteur d'une longueur en mm ; `null` : sans surface verticale.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::template::present"
    )]
    #[schemars(with = "Option<f64>")]
    pub height: Option<Option<f64>>,
}

pub struct TakeoffShapeUpdate;
impl CommandInfo for TakeoffShapeUpdate {
    type Input = UpdateInput;
    type Output = ShapeOutput;
    const NAME: &'static str = "takeoff.shape.update";
    const SUMMARY_KEY: &'static str = "takeoff-shape-update-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "shape_not_found",
        "lot_not_found",
        "invalid_polygon",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for TakeoffShapeUpdate {
    fn run(
        &self,
        input: UpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<ShapeOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, si) = find(p, input.shape_id).ok_or_else(|| shape_not_found(input.shape_id))?;
        let mut sh = p.levels[li].takeoff_shapes[si].clone();
        if let Some(v) = input.points {
            sh.points = v;
        }
        if let Some(v) = input.closed {
            sh.closed = v;
            // Une surface n'a pas de hauteur : la fermer l'oublie, sauf si elle est redonnée.
            if v && input.height.is_none() {
                sh.height = None;
            }
        }
        if let Some(v) = input.name {
            sh.name = v.trim().to_owned();
        }
        if let Some(v) = input.category {
            sh.category = v.trim().to_owned();
        }
        if let Some(v) = input.trade {
            sh.trade = v.map(|t| t.trim().to_owned());
        }
        if let Some(v) = input.lot_id {
            sh.lot_id = v;
        }
        if let Some(v) = input.phase {
            sh.phase = v;
        }
        if let Some(v) = input.height {
            sh.height = v;
        }
        check(Self::NAME, p, &sh)?;
        let level = &mut p.levels[li];
        let out = output(level, &sh);
        let inverse = restore_inverse(input.doc, level.id, level.takeoff_shapes.clone());
        level.takeoff_shapes[si] = sh;
        Ok(Done {
            output: out,
            inverse,
        })
    }
}

// --- takeoff.shape.delete --------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    /// Document visé.
    pub doc: String,
    pub shape_id: ProjectId,
}

pub struct TakeoffShapeDelete;
impl CommandInfo for TakeoffShapeDelete {
    type Input = DeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "takeoff.shape.delete";
    const SUMMARY_KEY: &'static str = "takeoff-shape-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "shape_not_found"];
}

impl Mutation<Workspace> for TakeoffShapeDelete {
    fn run(&self, input: DeleteInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, si) = find(p, input.shape_id).ok_or_else(|| shape_not_found(input.shape_id))?;
        let level = &mut p.levels[li];
        let inverse = restore_inverse(input.doc, level.id, level.takeoff_shapes.clone());
        level.takeoff_shapes.remove(si);
        Ok(Done {
            output: Nothing {},
            inverse,
        })
    }
}

// --- takeoff.shape.restore -------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé.
    pub doc: String,
    pub level_id: ProjectId,
    /// Formes de métré du niveau, telles quelles.
    pub shapes: Vec<TakeoffShape>,
}

pub struct TakeoffShapeRestore;
impl CommandInfo for TakeoffShapeRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "takeoff.shape.restore";
    const SUMMARY_KEY: &'static str = "takeoff-shape-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

impl Mutation<Workspace> for TakeoffShapeRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let level = p
            .levels
            .iter_mut()
            .find(|l| l.id == input.level_id)
            .ok_or_else(|| level_not_found(input.level_id))?;
        let before = std::mem::replace(&mut level.takeoff_shapes, input.shapes);
        Ok(Done {
            output: Nothing {},
            inverse: restore_inverse(input.doc, input.level_id, before),
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(TakeoffShapeCreate)?;
    reg.register_mutation(TakeoffShapeUpdate)?;
    reg.register_mutation(TakeoffShapeDelete)?;
    reg.register_mutation(TakeoffShapeRestore)
}
