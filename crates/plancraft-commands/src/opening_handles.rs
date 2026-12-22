//! Poignées des ouvertures (S24.4) : `opening.handles`, et l'appel à blanc des commandes de pose
//! que l'aperçu de l'interface utilise pour savoir si une baie tient (REQ-05).
//!
//! Les poignées suivent le contrat du moteur de poignées de S24.1 (`{kind, point, axis?,
//! command, field, step?, input}`) : le moteur de l'interface les glisse ou les bascule et
//! n'appelle `opening.update` qu'une fois, au relâchement (REQ-09) ou au clic (REQ-10).

use plancraft_model::{HingeSide, OpeningKind, ProjectId, WallSide};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::opening::{find, opening_not_found};
use crate::project::{Document, Workspace};
use crate::{CommandError, CommandInfo, Mutation, Query, Registry};

/// Sorte de poignée, au sens du moteur de poignées.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum HandleKind {
    /// Glissement le long de `axis` : la valeur est `base` plus le déplacement (mm).
    Slide,
    /// Bascule : un clic envoie `value`.
    Toggle,
}

/// Rôle d'une poignée d'ouverture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// Glissement le long du mur (losange au milieu).
    Slide,
    /// Largeur, bord côté départ du mur (le bord opposé ne bouge pas).
    WidthStart,
    /// Largeur, bord côté fin du mur.
    WidthEnd,
    /// Sens : face vers laquelle l'ouverture s'ouvre.
    Swing,
    /// Main : côté des paumelles.
    Hinge,
}

/// Second champ modifié par le même glissement : `base + factor × déplacement`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Linked {
    pub field: String,
    pub base: f64,
    pub factor: f64,
}

/// Poignée d'ouverture.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Handle {
    pub kind: HandleKind,
    pub role: Role,
    /// Position de la poignée, en mm.
    pub point: [f64; 2],
    /// Direction du glissement (vecteur unitaire).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axis: Option<[f64; 2]>,
    /// Commande appelée : `opening.update`.
    pub command: String,
    /// Champ d'entrée qui reçoit la valeur.
    pub field: String,
    /// Valeur de départ du champ glissé.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<f64>,
    /// Valeur envoyée par une bascule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<Value>,
    /// Champ modifié en même temps (largeur côté départ : la position suit).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub also: Option<Linked>,
    /// Pas d'arrondi (mm).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<f64>,
    /// Autres valeurs de l'entrée : `doc`, `opening_id`.
    pub input: Map<String, Value>,
}

/// Distance (mm) entre la ligne du mur et les poignées de sens et de main.
const SIDE_GAP: f64 = 300.0;
/// Pas des glissements : le millimètre.
const STEP: f64 = 1.0;

fn has_swing(k: OpeningKind) -> bool {
    !matches!(k, OpeningKind::Free | OpeningKind::Fixed)
}

fn has_hinge(k: OpeningKind) -> bool {
    matches!(
        k,
        OpeningKind::Swing
            | OpeningKind::SlidingSurface
            | OpeningKind::Pocket
            | OpeningKind::Single
            | OpeningKind::TiltTurn
    )
}

// --- opening.handles -------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HandlesInput {
    /// Document visé.
    pub doc: String,
    /// Ouverture sélectionnée.
    pub opening_id: ProjectId,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct HandlesOutput {
    pub handles: Vec<Handle>,
}

/// `opening.handles` (REQ-08) : glissement, largeur, et pour une menuiserie sens et main.
pub struct OpeningHandles;
impl CommandInfo for OpeningHandles {
    type Input = HandlesInput;
    type Output = HandlesOutput;
    const NAME: &'static str = "opening.handles";
    const SUMMARY_KEY: &'static str = "opening-handles-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "opening_not_found"];
}

impl Query<Workspace> for OpeningHandles {
    fn run(&self, input: HandlesInput, ws: &Workspace) -> Result<HandlesOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let (li, wi, k) =
            find(p, input.opening_id).ok_or_else(|| opening_not_found(input.opening_id))?;
        let w = &p.levels[li].walls[wi];
        let o = &w.openings[k];
        let (dx, dy) = (w.end[0] - w.start[0], w.end[1] - w.start[1]);
        let len = dx.hypot(dy).max(1e-9);
        let u = [dx / len, dy / len];
        // Gauche du tracé (repère du projet, y vers le haut).
        let left = [-u[1], u[0]];
        let at = |t: f64, n: f64, side: [f64; 2]| {
            [
                w.start[0] + u[0] * t + side[0] * n,
                w.start[1] + u[1] * t + side[1] * n,
            ]
        };
        let mut base = Map::new();
        base.insert("doc".into(), json!(input.doc));
        base.insert("opening_id".into(), json!(o.id));
        let slide = |role, point, axis: [f64; 2], field: &str, start, also| Handle {
            kind: HandleKind::Slide,
            role,
            point,
            axis: Some(axis),
            command: "opening.update".into(),
            field: field.into(),
            base: Some(start),
            value: None,
            also,
            step: Some(STEP),
            input: base.clone(),
        };
        let mid = o.offset + o.width / 2.0;
        let mut handles = vec![
            slide(Role::Slide, at(mid, 0.0, left), u, "offset", o.offset, None),
            slide(
                Role::WidthStart,
                at(o.offset, 0.0, left),
                [-u[0], -u[1]],
                "width",
                o.width,
                Some(Linked {
                    field: "offset".into(),
                    base: o.offset,
                    factor: -1.0,
                }),
            ),
            slide(
                Role::WidthEnd,
                at(o.offset + o.width, 0.0, left),
                u,
                "width",
                o.width,
                None,
            ),
        ];
        let side = match o.opens_to {
            WallSide::Left => 1.0,
            WallSide::Right => -1.0,
        };
        let toggle = |role, point, field: &str, value: Value| Handle {
            kind: HandleKind::Toggle,
            role,
            point,
            axis: None,
            command: "opening.update".into(),
            field: field.into(),
            base: None,
            value: Some(value),
            also: None,
            step: None,
            input: base.clone(),
        };
        if has_swing(o.kind) {
            let other = match o.opens_to {
                WallSide::Left => WallSide::Right,
                WallSide::Right => WallSide::Left,
            };
            handles.push(toggle(
                Role::Swing,
                at(mid, side * SIDE_GAP, left),
                "opens_to",
                json!(other),
            ));
        }
        if has_hinge(o.kind) {
            let (edge, other) = match o.hinge_side {
                HingeSide::Start => (o.offset, HingeSide::End),
                HingeSide::End => (o.offset + o.width, HingeSide::Start),
            };
            handles.push(toggle(
                Role::Hinge,
                at(edge, side * SIDE_GAP, left),
                "hinge_side",
                json!(other),
            ));
        }
        Ok(HandlesOutput { handles })
    }
}

// --- appel à blanc ---------------------------------------------------------------------------

/// Commandes de pose sur un mur que l'aperçu sait essayer.
pub const PLACE_COMMANDS: &[&str] = &[
    "door.place",
    "window.place",
    "opening.free.place",
    "niche.place",
];

fn run_blank<C>(command: C, input: Value, ws: &mut Workspace) -> Result<(), CommandError>
where
    C: Mutation<Workspace>,
{
    let input: C::Input = serde_json::from_value(input).map_err(|e| {
        CommandError::new("invalid_input")
            .param("command", C::NAME)
            .param("field", e.to_string())
    })?;
    command.run(input, ws).map(|_| ())
}

/// Appel à blanc (REQ-05) : exécute la commande de pose `command` sur une copie du document,
/// sans historique ni écriture, et rend ses erreurs telles quelles. L'aperçu a donc exactement
/// les refus de la pose.
pub fn try_place(ws: &Workspace, command: &str, input: &Value) -> Result<(), CommandError> {
    let doc = input["doc"].as_str().unwrap_or_default();
    let project = ws.doc(doc)?.project.clone();
    let mut scratch = ws.scratch();
    let id = scratch.insert(Document::new(project));
    let mut input = input.clone();
    input["doc"] = json!(id);
    match command {
        "door.place" => run_blank(crate::opening::DoorPlace, input, &mut scratch),
        "window.place" => run_blank(crate::opening::WindowPlace, input, &mut scratch),
        "opening.free.place" => run_blank(crate::opening::OpeningFreePlace, input, &mut scratch),
        "niche.place" => run_blank(crate::niche::NichePlace, input, &mut scratch),
        _ => Err(CommandError::new("command_not_found").param("command", command.to_owned())),
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(OpeningHandles)
}
