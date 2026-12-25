//! Lucarnes et fenêtres de toit posées à la souris (S15.10) : types proposés et visée d'un pan.
//!
//! L'interface lit ici ce qu'elle peut poser (`roof_opening.types`) et ce que donnerait un clic
//! ([`aim`]) : elle ne connaît ni les types, ni les règles de pose (INV-1).

use plancraft_geom::roof::{self, RoofGeometry};
use plancraft_model::{DormerKind, ProjectId, RoofWindowOperation};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::roof::PlacementChoice;
use crate::{CommandError, CommandInfo, Document, Example, Mutation, Query, Registry, Workspace};

/// Commandes de pose sur un pan que [`aim`] sait essayer.
pub const PLACE_COMMANDS: &[&str] = &["dormer.create", "roof_window.place"];

// --- roof_opening.types ----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TypesInput {}

/// Forme de lucarne posable.
#[derive(Debug, Serialize, JsonSchema)]
pub struct DormerType {
    /// `kind` de `dormer.create`.
    pub kind: DormerKind,
    /// Clé de traduction du nom.
    pub name_key: String,
    /// Dessin du manifeste des icônes.
    pub icon: String,
    /// Dimensions de départ, en mm, modifiables avant et après la pose.
    pub width_mm: f64,
    pub height_mm: f64,
}

/// Position proposée pour une lucarne.
#[derive(Debug, Serialize, JsonSchema)]
pub struct DormerPlacementType {
    pub placement: PlacementChoice,
    pub name_key: String,
    pub icon: String,
}

/// Fenêtre de toit posable.
#[derive(Debug, Serialize, JsonSchema)]
pub struct WindowType {
    /// `operation` de `roof_window.place`.
    pub operation: RoofWindowOperation,
    pub name_key: String,
    pub icon: String,
    /// Dimensions de départ, en mm, modifiables avant et après la pose.
    pub width_mm: f64,
    pub height_mm: f64,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct TypesOutput {
    /// Formes de lucarne, les plus courantes d'abord.
    pub dormers: Vec<DormerType>,
    pub placements: Vec<DormerPlacementType>,
    pub windows: Vec<WindowType>,
}

/// Nom d'une variante dans les fichiers et les commandes, en tirets pour les clés.
fn slug<T: Serialize>(v: &T) -> String {
    serde_json::to_value(v)
        .ok()
        .and_then(|v| v.as_str().map(|s| s.replace('_', "-")))
        .unwrap_or_default()
}

/// `roof_opening.types` : ce que les outils Lucarne et Fenêtre de toit proposent (REQ-03).
pub struct RoofOpeningTypes;
impl CommandInfo for RoofOpeningTypes {
    type Input = TypesInput;
    type Output = TypesOutput;
    const NAME: &'static str = "roof_opening.types";
    const SUMMARY_KEY: &'static str = "roof-opening-types-summary";
    const EXAMPLES: &'static [Example] = &[Example {
        input: "{}",
        output: r#"{"dormers":[{"height_mm":1000.0,"icon":"dormer-gable","kind":"gable","name_key":"dormer-kind-gable","width_mm":1200.0},{"height_mm":1000.0,"icon":"dormer-hip","kind":"hip","name_key":"dormer-kind-hip","width_mm":1200.0},{"height_mm":900.0,"icon":"dormer-shed","kind":"shed","name_key":"dormer-kind-shed","width_mm":1800.0},{"height_mm":700.0,"icon":"dormer-reverse","kind":"reverse","name_key":"dormer-kind-reverse","width_mm":1000.0}],"placements":[{"icon":"dormer-on-roof","name_key":"dormer-placement-roof","placement":"roof"},{"icon":"dormer-on-wall","name_key":"dormer-placement-wall","placement":"wall"},{"icon":"dormer-on-hanging","name_key":"dormer-placement-hanging","placement":"hanging"}],"windows":[{"height_mm":980.0,"icon":"roof-window-pivot","name_key":"roof-window-operation-pivot","operation":"pivot","width_mm":780.0},{"height_mm":980.0,"icon":"roof-window-top-hung","name_key":"roof-window-operation-top-hung","operation":"top_hung","width_mm":780.0},{"height_mm":980.0,"icon":"roof-window-fixed","name_key":"roof-window-operation-fixed","operation":"fixed","width_mm":780.0}]}"#,
    }];
}

impl Query<Workspace> for RoofOpeningTypes {
    fn run(&self, _: TypesInput, _: &Workspace) -> Result<TypesOutput, CommandError> {
        use DormerKind::{Gable, Hip, Reverse, Shed};
        use RoofWindowOperation::{Fixed, Pivot, TopHung};
        Ok(TypesOutput {
            dormers: [
                (Gable, 1200.0, 1000.0),
                (Hip, 1200.0, 1000.0),
                (Shed, 1800.0, 900.0),
                (Reverse, 1000.0, 700.0),
            ]
            .map(|(kind, width_mm, height_mm)| DormerType {
                kind,
                name_key: format!("dormer-kind-{}", slug(&kind)),
                icon: format!("dormer-{}", slug(&kind)),
                width_mm,
                height_mm,
            })
            .into(),
            placements: [
                PlacementChoice::Roof,
                PlacementChoice::Wall,
                PlacementChoice::Hanging,
            ]
            .map(|placement| DormerPlacementType {
                placement,
                name_key: format!("dormer-placement-{}", slug(&placement)),
                icon: format!("dormer-on-{}", slug(&placement)),
            })
            .into(),
            windows: [Pivot, TopHung, Fixed]
                .map(|operation| WindowType {
                    operation,
                    name_key: format!("roof-window-operation-{}", slug(&operation)),
                    icon: format!("roof-window-{}", slug(&operation)),
                    width_mm: 780.0,
                    height_mm: 980.0,
                })
                .into(),
        })
    }
}

// --- visée -----------------------------------------------------------------------------------

/// Ce que donnerait un clic sur un pan : l'entrée de la commande, l'emprise et le refus éventuel.
#[derive(Debug, Clone, PartialEq)]
pub struct Aim {
    /// Entrée complète de la commande de pose.
    pub input: Value,
    /// Contours à montrer, en plan ; autour du point visé quand la pose est refusée.
    pub outlines: Vec<Vec<[f64; 2]>>,
    pub error: Option<CommandError>,
}

/// Vise le pan `plane` de la toiture `roof_id`, sous `point`, avec les réglages `params` de l'outil, champs de la
/// commande ; `None` si ce pan n'existe pas. La pose est essayée
/// à blanc : l'aperçu a exactement les refus de la commande (REQ-06, REQ-07).
pub fn aim(
    ws: &Workspace,
    doc: &str,
    (roof_id, plane): (ProjectId, u32),
    point: [f64; 2],
    command: &str,
    params: &Map<String, Value>,
) -> Option<Aim> {
    let project = &ws.doc(doc).ok()?.project;
    let level = project
        .levels
        .iter()
        .find(|l| l.roofs.iter().any(|r| r.id == roof_id))?;
    let roofs = roof::level_roofs(project, level);
    let g = roofs.iter().find(|g| g.roof_id == roof_id)?;
    let edge = plane as usize;
    g.pans.iter().find(|x| x.edge == edge)?;
    let mut input = params.clone();
    let position = point.map(|v| (v * 100.0).round() / 100.0);
    input.insert("doc".into(), json!(doc));
    input.insert("roof_id".into(), json!(roof_id));
    input.insert("plane_id".into(), json!(plane));
    input.insert("position".into(), json!(position));
    let input = Value::Object(input);
    let (outlines, error) = match try_place(ws, command, &input, level.id) {
        Ok(o) => (o, None),
        Err(e) => (vec![rectangle(g, edge, position, command, params)], Some(e)),
    };
    Some(Aim {
        input,
        outlines,
        error,
    })
}

/// Rectangle de l'objet refusé, à ses dimensions : centré pour une fenêtre, derrière la façade
/// pour une lucarne.
fn rectangle(
    g: &RoofGeometry,
    edge: usize,
    at: [f64; 2],
    command: &str,
    params: &Map<String, Value>,
) -> Vec<[f64; 2]> {
    let (dir, inward) = g.outline[edge].frame();
    let slope = g.outline[edge].slope_deg.to_radians();
    let size = |k: &str| params.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let (half, height) = (size("width_mm") / 2.0, size("height_mm"));
    let (u0, u1) = if command == "dormer.create" {
        (0.0, height / slope.tan().max(0.1))
    } else {
        let half = height * slope.cos() / 2.0;
        (-half, half)
    };
    [[-half, u0], [half, u0], [half, u1], [-half, u1]]
        .map(|[s, u]| [0, 1].map(|k| at[k] + dir[k] * s + inward[k] * u))
        .into()
}

/// Exécute la pose sur une copie du document et rend les emprises de l'objet créé.
fn try_place(
    ws: &Workspace,
    command: &str,
    input: &Value,
    level_id: ProjectId,
) -> Result<Vec<Vec<[f64; 2]>>, CommandError> {
    let doc = input["doc"].as_str().unwrap_or_default();
    let project = ws.doc(doc)?.project.clone();
    let mut scratch = ws.scratch();
    let copy = scratch.insert(Document::new(project));
    let mut input = input.clone();
    input["doc"] = json!(copy);
    let id = match command {
        "dormer.create" => run_blank(crate::roof::DormerCreate, input, &mut scratch)?.dormer_id,
        "roof_window.place" => {
            run_blank(crate::roof::RoofWindowPlace, input, &mut scratch)?.window_id
        }
        _ => {
            return Err(CommandError::new("command_not_found").param("command", command.to_owned()))
        }
    };
    let p = &scratch.doc(&copy)?.project;
    Ok(p.levels
        .iter()
        .filter(|l| l.id == level_id)
        .flat_map(|l| roof::level_roofs(p, l))
        .flat_map(|g| {
            let dormers = g.dormers.into_iter().map(|d| (d.id, d.footprint));
            let windows = g.windows.into_iter().map(|w| (w.id, w.footprint));
            dormers.chain(windows).collect::<Vec<_>>()
        })
        .filter(|(x, _)| *x == id)
        .map(|(_, f)| f)
        .collect())
}

fn run_blank<C>(command: C, input: Value, ws: &mut Workspace) -> Result<C::Output, CommandError>
where
    C: Mutation<Workspace>,
{
    let input: C::Input = serde_json::from_value(input).map_err(|e| {
        CommandError::new("invalid_input")
            .param("command", C::NAME)
            .param("field", e.to_string())
    })?;
    command.run(input, ws).map(|d| d.output)
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(RoofOpeningTypes)
}
