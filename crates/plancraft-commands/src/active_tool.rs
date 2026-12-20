//! Outil actif (S14.10) : `tool.set` et `tool.get`.
//!
//! L'outil actif est un état de l'application, partagé par l'interface, la ligne de commande et
//! l'agent : il n'est pas enregistré dans le projet et n'entre pas dans l'historique. Ses
//! paramètres sont des valeurs de l'entrée de la commande de l'outil, validées contre le schéma
//! de cette commande avant d'être retenues (REQ-03, REQ-04) : aucune règle n'est codée par outil.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::command::{CommandInfo, Kind};
use crate::error::codes;
use crate::project::Workspace;
use crate::tools::Gesture;
use crate::{CommandError, Registry};

/// Outil neutre : sélection, sans commande ni paramètre.
pub const SELECT: &str = "select";

/// Outil actif de l'application.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ActiveTool {
    /// Identifiant de l'outil (`command.list`, bloc `tools`), ou `select`.
    pub tool: String,
    /// Commande exécutée par l'outil ; absente pour `select`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    /// Valeurs passées à la commande : celles de l'outil, puis celles choisies.
    pub params: Map<String, Value>,
    /// Geste de l'outil (S24.1) ; absent pour `select`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gesture: Option<Gesture>,
    /// Points déjà saisis du geste en cours, en mm (S24.1) : l'interface les tient à jour.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<[f64; 2]>,
    /// Longueur en cours de saisie au clavier pendant le geste.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub typed: String,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetInput {
    /// Outil à activer : un identifiant d'outil du registre (`command.list`), ou `select`.
    pub tool: String,
    /// Valeurs de l'entrée de la commande de l'outil (longueurs en mm), validées contre son
    /// schéma ; elles complètent les valeurs de l'outil. Absent : celles de l'outil seules.
    #[serde(default)]
    pub params: Option<Map<String, Value>>,
}

/// Outil actif, tel que `tool.set` et `tool.get` le rendent.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct ToolOutput {
    /// Outil actif ; absent : aucun outil choisi depuis le lancement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    /// Commande de l'outil, nom du registre (jamais traduit).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    pub params: Map<String, Value>,
    /// Geste de l'outil (S24.1) : `point`, `host`, `segment`, `polyline`, `polygon`,
    /// `rectangle` ou `apply`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gesture: Option<Gesture>,
    /// Points déjà saisis du geste en cours (mm) ; absent : aucun.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<[f64; 2]>,
    /// Longueur en cours de saisie au clavier ; absente : aucune.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub typed: String,
}

impl From<Option<&ActiveTool>> for ToolOutput {
    fn from(t: Option<&ActiveTool>) -> Self {
        t.map(|t| ToolOutput {
            tool: Some(t.tool.clone()),
            command: t.command.clone(),
            params: t.params.clone(),
            gesture: t.gesture,
            points: t.points.clone(),
            typed: t.typed.clone(),
        })
        .unwrap_or_default()
    }
}

/// `tool.set` : active un outil avec ses paramètres (état d'application, sans annulation).
pub struct ToolSet;
impl CommandInfo for ToolSet {
    type Input = SetInput;
    type Output = ToolOutput;
    const NAME: &'static str = "tool.set";
    const SUMMARY_KEY: &'static str = "tool-set-summary";
    const ERRORS: &'static [&'static str] = &["tool_not_found"];
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetInput {}

/// `tool.get` : outil actif de l'application.
pub struct ToolGet;
impl CommandInfo for ToolGet {
    type Input = GetInput;
    type Output = ToolOutput;
    const NAME: &'static str = "tool.get";
    const SUMMARY_KEY: &'static str = "tool-get-summary";
    const ERRORS: &'static [&'static str] = &[];
}

/// Outil `id` résolu : sa commande et ses valeurs propres (`tool_not_found` sinon, REQ-08).
pub fn resolve(
    reg: &Registry<Workspace>,
    id: &str,
) -> Result<(Option<&'static str>, Map<String, Value>), CommandError> {
    resolve_tool(reg, id).map(|(c, d, _)| (c, d))
}

/// Outil résolu : métier, paramètres retenus et geste déclaré.
type Resolved = (Option<&'static str>, Map<String, Value>, Option<Gesture>);

/// Comme [`resolve`], avec le geste de l'outil.
fn resolve_tool(reg: &Registry<Workspace>, id: &str) -> Result<Resolved, CommandError> {
    if id == SELECT {
        return Ok((None, Map::new(), None));
    }
    reg.tools()
        .find(|(_, t)| t.id == id)
        .map(|(command, t)| (Some(command), t.defaults.clone(), Some(t.gesture)))
        .ok_or_else(|| {
            CommandError::new("tool_not_found")
                .param("tool", id.to_owned())
                .at("/tool")
        })
}

/// Outil `id` avec `params` : valeurs de l'outil complétées par `params`, validées contre le
/// schéma de sa commande (REQ-03, REQ-04). Rien n'est changé : l'appelant retient le résultat.
pub fn build(
    reg: &Registry<Workspace>,
    id: &str,
    params: Option<Map<String, Value>>,
) -> Result<ActiveTool, CommandError> {
    let (command, mut values, gesture) = resolve_tool(reg, id)?;
    let params = params.unwrap_or_default();
    match command {
        Some(command) => {
            values.extend(params);
            reg.check_partial(command, &Value::Object(values.clone()))
                .map_err(|e| {
                    let path = e.path.clone();
                    e.at(format!("/params{path}"))
                })?;
        }
        None if !params.is_empty() => {
            let name = params.keys().next().cloned().unwrap_or_default();
            return Err(CommandError::new(codes::INVALID_INPUT)
                .param("command", ToolSet::NAME)
                .param("field", format!("/params/{name}"))
                .param("detail", format!("{SELECT} : {name}"))
                .at(format!("/params/{name}")));
        }
        None => {}
    }
    Ok(ActiveTool {
        tool: id.to_owned(),
        command: command.map(str::to_owned),
        params: values,
        gesture,
        points: Vec::new(),
        typed: String::new(),
    })
}

fn set(reg: &Registry<Workspace>, input: Value, ws: &mut Workspace) -> Result<Value, CommandError> {
    let input: SetInput = serde_json::from_value(input)
        .map_err(|e| CommandError::new(codes::INVALID_INPUT).param("detail", e.to_string()))?;
    let tool = build(reg, &input.tool, input.params)?;
    ws.active_tool = Some(tool);
    Ok(
        serde_json::to_value(ToolOutput::from(ws.active_tool.as_ref()))
            .expect("outil sérialisable"),
    )
}

fn get(_: &Registry<Workspace>, _: Value, ws: &mut Workspace) -> Result<Value, CommandError> {
    Ok(
        serde_json::to_value(ToolOutput::from(ws.active_tool.as_ref()))
            .expect("outil sérialisable"),
    )
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_meta::<ToolSet>(Kind::Session, set)?;
    reg.register_meta::<ToolGet>(Kind::Read, get)
}
