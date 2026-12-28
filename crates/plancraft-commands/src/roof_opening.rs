//! Lucarnes et fenêtres de toit posées à la souris (S15.10) : types proposés et visée d'un pan.
//!
//! L'interface lit ici ce qu'elle peut poser (`roof_opening.types`) et ce que donnerait un clic
//! ([`aim`]) : elle ne connaît ni les types, ni les règles de pose (INV-1).

use plancraft_geom::roof::{self, RoofGeometry};
use plancraft_model::{
    Dormer, DormerKind, DormerPlacement, Level, Project, ProjectId, Roof, RoofWindow,
    RoofWindowOperation,
};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::describe::{bbox_of, props, ObjectRef};
use crate::roof::{DormerCreateInput, PlacementChoice, WindowPlaceInput};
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
    /// Clé du nom de l'action qui la donne à une lucarne posée. Présente pour une position qui ne
    /// se garde pas : la lucarne y est amenée une fois, puis reste posée sur le toit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action_key: Option<String>,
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
        output: r#"{"dormers":[{"height_mm":1000.0,"icon":"dormer-gable","kind":"gable","name_key":"dormer-kind-gable","width_mm":1200.0},{"height_mm":1000.0,"icon":"dormer-hip","kind":"hip","name_key":"dormer-kind-hip","width_mm":1200.0},{"height_mm":900.0,"icon":"dormer-shed","kind":"shed","name_key":"dormer-kind-shed","width_mm":1800.0},{"height_mm":700.0,"icon":"dormer-reverse","kind":"reverse","name_key":"dormer-kind-reverse","width_mm":1000.0},{"height_mm":1000.0,"icon":"dormer-half-hip","kind":"half_hip","name_key":"dormer-kind-half-hip","width_mm":1200.0},{"height_mm":900.0,"icon":"dormer-trapezoid","kind":"trapezoid","name_key":"dormer-kind-trapezoid","width_mm":1200.0},{"height_mm":1200.0,"icon":"dormer-pediment","kind":"pediment","name_key":"dormer-kind-pediment","width_mm":1200.0},{"height_mm":900.0,"icon":"dormer-arched","kind":"arched","name_key":"dormer-kind-arched","width_mm":1200.0},{"height_mm":600.0,"icon":"dormer-oculus","kind":"oculus","name_key":"dormer-kind-oculus","width_mm":600.0},{"height_mm":400.0,"icon":"dormer-vent","kind":"vent","name_key":"dormer-kind-vent","width_mm":600.0}],"placements":[{"icon":"dormer-on-roof","name_key":"dormer-placement-roof","placement":"roof"},{"action_key":"dormer-placement-wall-action","icon":"dormer-on-wall","name_key":"dormer-placement-wall","placement":"wall"},{"icon":"dormer-on-hanging","name_key":"dormer-placement-hanging","placement":"hanging"},{"icon":"dormer-on-recessed","name_key":"dormer-placement-recessed","placement":"recessed"}],"windows":[{"height_mm":980.0,"icon":"roof-window-pivot","name_key":"roof-window-operation-pivot","operation":"pivot","width_mm":780.0},{"height_mm":980.0,"icon":"roof-window-top-hung","name_key":"roof-window-operation-top-hung","operation":"top_hung","width_mm":780.0},{"height_mm":980.0,"icon":"roof-window-fixed","name_key":"roof-window-operation-fixed","operation":"fixed","width_mm":780.0},{"height_mm":1800.0,"icon":"roof-window-glazed-roof","name_key":"roof-window-operation-glazed-roof","operation":"glazed_roof","width_mm":3000.0},{"height_mm":2500.0,"icon":"roof-window-balcony","name_key":"roof-window-operation-balcony","operation":"balcony","width_mm":940.0}]}"#,
    }];
}

/// Formes de lucarne, les plus courantes d'abord : largeur et hauteur de départ, en mm.
const STARTS: [(DormerKind, f64, f64); 10] = [
    (DormerKind::Gable, 1200.0, 1000.0),
    (DormerKind::Hip, 1200.0, 1000.0),
    (DormerKind::Shed, 1800.0, 900.0),
    (DormerKind::Reverse, 1000.0, 700.0),
    (DormerKind::HalfHip, 1200.0, 1000.0),
    (DormerKind::Trapezoid, 1200.0, 900.0),
    (DormerKind::Pediment, 1200.0, 1200.0),
    (DormerKind::Arched, 1200.0, 900.0),
    (DormerKind::Oculus, 600.0, 600.0),
    (DormerKind::Vent, 600.0, 400.0),
];

/// Largeur et hauteur de départ d'une forme de lucarne, en mm.
pub(crate) fn start_size(kind: DormerKind) -> [f64; 2] {
    let found = STARTS.iter().find(|s| s.0 == kind);
    found.map_or([1200.0, 1000.0], |s| [s.1, s.2])
}

impl Query<Workspace> for RoofOpeningTypes {
    fn run(&self, _: TypesInput, _: &Workspace) -> Result<TypesOutput, CommandError> {
        use RoofWindowOperation::{Balcony, Fixed, GlazedRoof, Pivot, TopHung};
        Ok(TypesOutput {
            dormers: STARTS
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
                PlacementChoice::Recessed,
            ]
            .map(|placement| DormerPlacementType {
                placement,
                name_key: format!("dormer-placement-{}", slug(&placement)),
                icon: format!("dormer-on-{}", slug(&placement)),
                action_key: (placement == PlacementChoice::Wall)
                    .then(|| "dormer-placement-wall-action".into()),
            })
            .into(),
            windows: [
                (Pivot, 780.0, 980.0),
                (TopHung, 780.0, 980.0),
                (Fixed, 780.0, 980.0),
                (GlazedRoof, 3000.0, 1800.0),
                (Balcony, 940.0, 2500.0),
            ]
            .map(|(operation, width_mm, height_mm)| WindowType {
                operation,
                name_key: format!("roof-window-operation-{}", slug(&operation)),
                icon: format!("roof-window-{}", slug(&operation)),
                width_mm,
                height_mm,
            })
            .into(),
        })
    }
}

// --- objet posé ------------------------------------------------------------------------------

/// Lucarne ou fenêtre de toit de `g` sous le point `q` du plan.
pub fn at(g: &RoofGeometry, q: [f64; 2]) -> Option<ProjectId> {
    let dormers = g.dormers.iter().map(|d| (d.id, &d.footprint));
    let windows = g.windows.iter().map(|w| (w.id, &w.footprint));
    dormers
        .chain(windows)
        .find(|(_, f)| plancraft_geom::ceiling::contains(&vec![(*f).clone()], q))
        .map(|(id, _)| id)
}

/// Vrai si `id` est une lucarne ou une fenêtre de toit de `r`.
pub fn holds(r: &Roof, id: ProjectId) -> bool {
    r.dormers.iter().any(|d| d.id == id) || r.windows.iter().any(|w| w.id == id)
}

/// Emprises en plan de la lucarne ou de la fenêtre de toit `id` ; une par fenêtre d'un groupe.
pub fn outlines(p: &Project, id: ProjectId) -> Vec<Vec<[f64; 2]>> {
    (p.levels.iter())
        .filter(|l| l.roofs.iter().any(|r| holds(r, id)))
        .flat_map(|l| roof::level_roofs(p, l))
        .flat_map(|g| {
            let dormers = g.dormers.into_iter().map(|d| (d.id, d.footprint));
            let windows = g.windows.into_iter().map(|w| (w.id, w.footprint));
            dormers.chain(windows).collect::<Vec<_>>()
        })
        .filter(|(x, _)| *x == id)
        .map(|(_, f)| f)
        .collect()
}

/// Description de la lucarne ou de la fenêtre de toit `id` (REQ-08, REQ-09), aux noms des champs
/// de sa commande `*.update`.
pub(crate) fn object(p: &Project, id: ProjectId) -> Option<ObjectRef> {
    let (level, roof, category, full) = p.levels.iter().find_map(|l| {
        l.roofs.iter().find_map(|r| {
            let dormer = r.dormers.iter().find(|d| d.id == id);
            let window = r.windows.iter().find(|w| w.id == id);
            let found = dormer
                .map(|d| ("dormer", dormer_properties(p, l, r, d)))
                .or_else(|| window.map(|w| ("roof_window", window_properties(w))));
            found.map(|(category, full)| (l, r, category, full))
        })
    })?;
    let mut full = full;
    full["id"] = json!(id);
    full["roof_id"] = json!(roof.id);
    Some(ObjectRef {
        id,
        category,
        level_id: level.id,
        bbox: bbox_of(outlines(p, id).iter().flatten(), 0.0),
        summary: props(
            &full,
            &["roof_id", "kind", "operation", "width_mm", "height_mm"],
        ),
        full,
    })
}

/// Vrai si la hauteur de la lucarne peut suivre la fenêtre du mur : pendante, et d'une forme sans
/// proportions propres.
fn can_follow(d: &Dormer) -> bool {
    d.placement == DormerPlacement::Hanging
        && !matches!(d.kind, DormerKind::Oculus | DormerKind::Vent)
}

fn dormer_properties(p: &Project, level: &Level, r: &Roof, d: &Dormer) -> Value {
    // Pente d'office quand la lucarne n'en a pas de réglée.
    let slope = d.slope_deg.or_else(|| {
        let g = roof::compute(p, level, r).ok()?;
        let pan = g.pans.iter().find(|x| x.edge == d.plane as usize)?;
        Some(roof::dormer_slope(d.kind, pan.slope_deg))
    });
    json!({
        "plane_id": d.plane,
        "kind": d.kind,
        "position": d.position,
        "width_mm": d.width,
        "height_mm": d.height,
        "height_follows_bay": d.height_follows_bay && can_follow(d),
        "slope_deg": slope,
        "placement": d.placement,
        "front_overhang_mm": d.front_overhang.unwrap_or(roof::FRONT_OVERHANG),
        "pediment": d.pediment.unwrap_or_default(),
        "rise_mm": d.rise.unwrap_or(d.width / 4.0),
        "depth_mm": d.recess.as_ref().map(|r| r.depth),
        "floor_mm": d.recess.as_ref().map(|r| r.floor),
        "guard_height_mm": d.recess.as_ref().map(|r| r.guard_height.unwrap_or(0.0)),
        "cheek_thickness_mm": d.cheek_thickness,
        "front_thickness_mm": d.front_thickness,
        "roof_thickness_mm": d.roof_thickness,
    })
}

fn window_properties(w: &RoofWindow) -> Value {
    let grid = w
        .grid
        .map_or((1, 1, None), |g| (g.columns, g.rows, Some(g.gap)));
    json!({
        "plane_id": w.plane,
        "operation": w.operation,
        "position": w.position,
        "width_mm": w.width,
        "height_mm": w.height,
        "open_deg": w.open_deg.unwrap_or(0.0),
        "columns": grid.0,
        "rows": grid.1,
        "gap_mm": grid.2.filter(|_| w.operation != RoofWindowOperation::GlazedRoof),
        "mullion_mm": w.mullion.unwrap_or(roof::WINDOW_MULLION),
    })
}

/// Vrai si le réglage `field` de `command` a un sens pour l'objet de propriétés `object` :
/// l'inspecteur ne montre pas ceux que la commande refuserait ou ignorerait, ni le pan, que
/// personne ne choisit par son identifiant.
pub fn applies(command: &str, field: &str, object: &Value) -> bool {
    let recessed = object["placement"] == "recessed";
    match (command, field) {
        // Emprise, côtés et doublons d'un toit : par la vue, l'arborescence ou l'assistant.
        ("roof.update", "wall_ids" | "room_ids" | "high_side" | "reset" | "pitch_pct") => false,
        // Une pente n'a pas de faîtage, et seul un toit d'annexe a un sens à choisir.
        ("roof.update", "ridge_direction_deg") => object["shape"] != "shed",
        ("roof.update", "fall") => object["shape"] == "shed" && object["rooms"].is_array(),
        ("dormer.update" | "roof_window.update", "plane_id") => false,
        // Lue seulement : `height_mm` à `null` fait suivre la fenêtre, une valeur l'arrête.
        ("dormer.update", "height_follows_bay") => false,
        ("roof_window.update", "open_deg") => {
            object["operation"] != "fixed" && object["operation"] != "glazed_roof"
        }
        ("roof_window.update", "rows") => {
            object["operation"] != "glazed_roof" && object["operation"] != "balcony"
        }
        ("roof_window.update", "mullion_mm") => object["operation"] == "glazed_roof",
        ("dormer.update", "depth_mm" | "floor_mm" | "guard_height_mm") => recessed,
        // Une terrasse creusée n'a pas de toit, et sa forme ne compte pas.
        ("dormer.update", _) if recessed => matches!(
            field,
            "position" | "width_mm" | "placement" | "cheek_thickness_mm" | "front_thickness_mm"
        ),
        ("dormer.update", "cheek_thickness_mm") => {
            object["kind"] != "trapezoid" && object["kind"] != "vent"
        }
        ("dormer.update", "front_thickness_mm") => object["kind"] != "vent",
        ("dormer.update", "front_overhang_mm") => object["kind"] == "half_hip",
        ("dormer.update", "pediment") => object["kind"] == "pediment",
        ("dormer.update", "rise_mm") => object["kind"] == "arched",
        ("dormer.update", "slope_deg") => {
            !["arched", "oculus", "vent"].contains(&object["kind"].as_str().unwrap_or_default())
        }
        ("roof_window.update", "gap_mm") => !object["gap_mm"].is_null(),
        _ => true,
    }
}

/// Nature (`dormer` ou `window`) de l'ouverture `id` si elle ne tient plus dans son pan : elle n'est
/// pas dessinée, et sa commande de modification refuse tout réglage qui ne l'y ramène pas.
pub fn undrawn(p: &Project, id: ProjectId) -> Option<&'static str> {
    let level = p
        .levels
        .iter()
        .find(|l| l.roofs.iter().any(|r| holds(r, id)))?;
    let r = level.roofs.iter().find(|r| holds(r, id))?;
    let roofs = roof::level_roofs(p, level);
    let g = roofs.iter().find(|g| g.roof_id == r.id)?;
    if r.dormers.iter().any(|d| d.id == id) {
        return (!g.dormers.iter().any(|d| d.id == id)).then_some("dormer");
    }
    (!g.windows.iter().any(|w| w.id == id)).then_some("window")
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
///
/// Un objet qui ne tient pas juste au point visé glisse sur le pan jusqu'à la place libre la plus
/// proche, tant que son emprise couvre encore ce point ; ses dimensions ne changent pas. Un point
/// déjà sur une lucarne ou une fenêtre, ou à moins de `near` mm d'elle, ne fait rien glisser : un
/// double clic qui tremble de quelques pixels en poserait deux.
pub fn aim(
    ws: &Workspace,
    doc: &str,
    (roof_id, plane): (ProjectId, u32),
    (point, near): ([f64; 2], f64),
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
    let mut input = Value::Object(input);
    let mut tried = try_place(ws, command, &input);
    if tried
        .as_ref()
        .is_err_and(|e| DOES_NOT_FIT.contains(&&*e.code))
    {
        if let Some(free) = slide((project, level.id), g, command, &input, near) {
            let mut moved = input.clone();
            moved["position"] = json!(free);
            if let Ok(o) = try_place(ws, command, &moved) {
                (input, tried) = (moved, Ok(o));
            }
        }
    }
    let (outlines, error) = match tried {
        Ok(o) => (o, None),
        Err(e) => (vec![rectangle(g, edge, position, command, params)], Some(e)),
    };
    Some(Aim {
        input,
        outlines,
        error,
    })
}

/// Refus de place, qu'un déplacement peut lever.
const DOES_NOT_FIT: &[&str] = &[
    "dormer_out_of_plane",
    "opening_out_of_plane",
    "roof_opening_overlap",
];

/// Pas de la recherche d'une place voisine, en mm.
const SLIDE_STEP: f64 = 50.0;
/// Écart, en mm, dû à l'arrondi des positions au centième.
const ROUNDING: f64 = 0.02;
/// Places essayées au plus, à chaque mouvement du pointeur : le pas s'élargit pour un grand groupe.
const SLIDE_TRIES: f64 = 2500.0;

/// Place libre la plus proche du point visé, à moins d'une emprise ; `None` s'il n'y en a pas, ou si
/// le point est déjà sur une lucarne ou une fenêtre, à `near` mm près (un double clic en poserait
/// deux).
fn slide(
    (project, level_id): (&Project, ProjectId),
    g: &RoofGeometry,
    command: &str,
    input: &Value,
    near: f64,
) -> Option<[f64; 2]> {
    let li = project.levels.iter().position(|l| l.id == level_id)?;
    let level = &project.levels[li];
    let fresh = ProjectId::from_u128(0);
    let mut aimed: [f64; 2] = serde_json::from_value(input["position"].clone()).ok()?;
    // Objet posé en un point : ses emprises, ou rien s'il est impossible.
    type Place<'a> = Box<dyn Fn([f64; 2]) -> Option<Vec<Vec<[f64; 2]>>> + 'a>;
    let pan_of = |plane: u32| g.pans.iter().find(|x| x.edge == plane as usize);
    let (place, along_only, width, height, plane): (Place, bool, f64, f64, u32) =
        if command == "dormer.create" {
            let i: DormerCreateInput = serde_json::from_value(input.clone()).ok()?;
            let d = i.draft(fresh).ok()?;
            let pan = pan_of(d.plane)?;
            let e = g.outline.get(pan.edge)?;
            let choice = i.placement.unwrap_or_default();
            let snapped = matches!(choice, PlacementChoice::Wall | PlacementChoice::Hanging);
            let (width, plane) = (d.width, d.plane);
            let depth = d.recess.as_ref().map(|r| r.depth);
            // Profondeur la plus longue d'une lucarne : sa hauteur et son toit jusqu'au pan.
            let slope = pan.slope_deg.to_radians().tan().max(0.05);
            let reach = depth.unwrap_or((d.height + d.width) / slope);
            let mut walls = Vec::new();
            if let Some(r) = &d.recess {
                walls = roof::outer_walls(project, level, &g.outline);
                // Visée sur un mur ou sur le débord : la terrasse part de sa face intérieure.
                let floor = level.elevation + r.floor;
                let tall = walls.iter().filter(|w| w.top > floor);
                aimed = tall.fold(aimed, |q, w| w.inside(q));
            }
            let place = move |at: [f64; 2]| {
                let mut d = d.clone();
                d.position = at;
                if d.recess.is_some() {
                    let t = roof::recess(&d, level.elevation, pan, e, &walls)?;
                    return Some(vec![t.footprint]);
                }
                if snapped {
                    d = roof::hanging(project, level, &d, pan, e)?.0;
                }
                let g = roof::dormer(&d, pan, e)?;
                Some(g.openings().cloned().collect())
            };
            (Box::new(place), snapped, width, reach, plane)
        } else {
            let i: WindowPlaceInput = serde_json::from_value(input.clone()).ok()?;
            let w = i.draft(fresh);
            let pan = pan_of(w.plane)?;
            let e = g.outline.get(pan.edge)?;
            let (n, m, gap) = w
                .grid
                .filter(|_| w.operation != RoofWindowOperation::GlazedRoof)
                .map_or((1.0, 1.0, 0.0), |g| {
                    (f64::from(g.columns), f64::from(g.rows), g.gap)
                });
            let (width, height) = (n * (w.width + gap) - gap, m * (w.height + gap) - gap);
            let plane = w.plane;
            let base = roof::window_footprints(&w, pan, e);
            let place = move |at: [f64; 2]| {
                let moved = |q: &[f64; 2]| [0, 1].map(|k| q[k] + at[k] - w.position[k]);
                // Les coins du groupe d'abord : la plupart des places sont hors du pan.
                let ends = [base.first(), base.last()].into_iter().flatten().flatten();
                let inside = ends.into_iter().all(|q| pan.contains(moved(q)));
                inside.then(|| base.iter().map(|o| o.iter().map(moved).collect()).collect())
            };
            (Box::new(place), false, width, height, plane)
        };
    let (dir, inward) = g.outline.get(plane as usize)?.frame();
    let reach = [width / 2.0, if along_only { 0.0 } else { height }];
    let tries: f64 = reach.iter().map(|r| 2.0 * r / SLIDE_STEP + 1.0).product();
    let step = SLIDE_STEP * (tries / SLIDE_TRIES).sqrt().max(1.0);
    // Pas réguliers, et les deux bouts : l'objet posé juste à côté du point visé.
    let steps = |reach: f64| -> Vec<f64> {
        let n = (reach / step).floor() as i32;
        let inner = (-n..=n).map(|k| f64::from(k) * step);
        let ends = [-reach, reach].into_iter().filter(|_| reach > 0.0);
        inner.chain(ends).collect()
    };
    let across = steps(reach[1]);
    let mut offsets: Vec<[f64; 2]> = steps(reach[0])
        .into_iter()
        .flat_map(|s| across.iter().map(move |u| [s, *u]))
        .collect();
    offsets.sort_by(|a, b| a[0].hypot(a[1]).total_cmp(&b[0].hypot(b[1])));
    // Le point visé reste dans le rectangle de l'emprise, à `margin` près, dans le repère du pan.
    let covers = |outlines: &[&Vec<[f64; 2]>], margin: f64| {
        let axis = if along_only {
            &[dir][..]
        } else {
            &[dir, inward][..]
        };
        axis.iter().all(|a| {
            let at = outlines
                .iter()
                .copied()
                .flatten()
                .map(|q| (q[0] - aimed[0]) * a[0] + (q[1] - aimed[1]) * a[1]);
            let (lo, hi) = at.fold((f64::MAX, f64::MIN), |r, v| (r.0.min(v), r.1.max(v)));
            lo <= margin && hi >= -margin
        })
    };
    // Percements déjà faits, par objet, avec leur rectangle.
    let bounds = |o: &Vec<[f64; 2]>| plancraft_geom::bbox(o).unwrap_or_default();
    let mut taken: Vec<(ProjectId, Vec<&Vec<[f64; 2]>>)> = Vec::new();
    for (id, h) in g.holes() {
        match taken.last_mut().filter(|x| x.0 == id) {
            Some(x) => x.1.push(h),
            None => taken.push((id, vec![h])),
        }
    }
    let holes: Vec<_> = (taken.iter().flat_map(|x| &x.1))
        .map(|h| (bounds(h), *h))
        .collect();
    let free = |outlines: &[Vec<[f64; 2]>]| {
        let all = plancraft_geom::bbox(outlines.iter().flatten()).unwrap_or_default();
        let apart = |a: &[f64; 4], b: &[f64; 4]| {
            a[0] >= b[2] || b[0] >= a[2] || a[1] >= b[3] || b[1] >= a[3]
        };
        let near = holes.iter().filter(|(b, _)| !apart(b, &all));
        let near: Vec<_> = near.collect();
        near.is_empty()
            || !outlines.iter().any(|o| {
                let own = bounds(o);
                let mut hit = near.iter().filter(|(b, _)| !apart(b, &own));
                hit.any(|(_, h)| roof::footprints_overlap(o, h))
            })
    };
    // Contre la façade, seul compte ce qui prend la place de l'objet visé.
    let here = along_only.then(|| place(aimed)).flatten();
    let blocks = |own: &[&Vec<[f64; 2]>]| {
        let hits = |o: &Vec<[f64; 2]>| own.iter().any(|h| roof::footprints_overlap(o, h));
        !along_only || here.as_ref().is_some_and(|x| x.iter().any(hits))
    };
    if taken
        .iter()
        .any(|(_, own)| covers(own, near.max(ROUNDING)) && blocks(own))
    {
        return None;
    }
    let pan = pan_of(plane)?;
    // Du moins cher au plus cher : des milliers de places à chaque mouvement.
    let fits = |o: &[Vec<[f64; 2]>]| {
        covers(&o.iter().collect::<Vec<_>>(), ROUNDING)
            && free(o)
            && (command == "dormer.create" || o.iter().all(|x| pan.holds(x)))
    };
    offsets.into_iter().find_map(|[s, u]| {
        let at = [0, 1].map(|k| aimed[k] + dir[k] * s + inward[k] * u);
        let at = at.map(|v| (v * 100.0).round() / 100.0);
        place(at).filter(|o| fits(o)).map(|_| at)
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
    // Lucarne sans hauteur saisie : celle de départ de sa forme.
    let kind = params.get("kind").cloned();
    let start = || {
        let kind = serde_json::from_value(kind.unwrap_or_default());
        kind.map_or(0.0, |k| start_size(k)[1])
    };
    let given = params.get("height_mm").and_then(Value::as_f64);
    let (half, height) = (size("width_mm") / 2.0, given.unwrap_or_else(start));
    let recessed = params.get("placement").is_some_and(|p| p == "recessed");
    let (u0, u1) = if recessed {
        let depth = params.get("depth_mm").and_then(Value::as_f64);
        (0.0, depth.unwrap_or(crate::roof::DEFAULT_TERRACE_DEPTH))
    } else if command == "dormer.create" {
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
    Ok(outlines(&scratch.doc(&copy)?.project, id))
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
