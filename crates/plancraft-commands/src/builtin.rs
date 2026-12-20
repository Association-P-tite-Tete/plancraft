//! Commandes intégrées au registre : `command.list` et `command.describe` (S02.1/REQ-13, REQ-14).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::command::{CommandInfo, Kind};
use crate::error::{codes, CommandError};
use crate::registry::Registry;

/// Entrée de `command.list`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Seulement les commandes qui déclarent un outil de ce métier (S14.9/REQ-02) :
    /// `structure`, `openings`, `rooms`, `electricity`, `water`, `kitchen_bath`, `dimensions`,
    /// `layout`.
    #[serde(default)]
    pub trade: Option<String>,
    /// Rend aussi la liste à plat des outils, avec leur commande et leur geste (S24.1/REQ-02).
    #[serde(default)]
    pub tools: bool,
}

/// Une commande dans la liste.
#[derive(Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
pub struct ListedCommand {
    pub name: String,
    pub kind: Kind,
    pub summary_key: String,
    /// Outils de l'interface qui exécutent la commande (S14.9) : métier, icône, rang, niveau,
    /// raccourci, valeurs par défaut ; absent si elle n'en déclare aucun.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<crate::tools::Tool>,
}

/// Un outil de la liste à plat (`tools: true`) : sa commande, son geste et les champs que le
/// geste remplit.
#[derive(Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
pub struct ListedTool {
    pub command: String,
    #[serde(flatten)]
    pub tool: crate::tools::Tool,
}

/// Sortie de `command.list`.
#[derive(Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
pub struct ListOutput {
    pub commands: Vec<ListedCommand>,
    /// Outils déclarés, triés par métier puis rang ; seulement avec `tools: true`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<ListedTool>,
}

/// Entrée de `command.describe`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DescribeInput {
    /// Nom de la commande à décrire.
    pub name: String,
}

/// Sortie de `command.describe`.
#[derive(Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
pub struct DescribeOutput {
    pub name: String,
    pub kind: Kind,
    pub summary_key: String,
    pub input_schema: Value,
    pub output_schema: Value,
    pub errors: Vec<String>,
    /// Commande longue, servie en tâche aux clients MCP qui le demandent (S02.6/REQ-02).
    #[serde(default)]
    pub long_running: bool,
    /// Exemples d'appel (S02.5) : entrée et sortie attendue.
    #[serde(default)]
    pub examples: Vec<DescribedExample>,
    /// Points où la commande demande une validation (S02.7/REQ-08).
    #[serde(default)]
    pub confirms: Vec<crate::confirm::DescribedConfirm>,
}

/// Exemple d'appel décrit par `command.describe`.
#[derive(Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
pub struct DescribedExample {
    pub input: Value,
    pub output: Value,
}

pub struct CommandList;
impl CommandInfo for CommandList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "command.list";
    const SUMMARY_KEY: &'static str = "command-list-summary";
}

pub struct CommandDescribe;
impl CommandInfo for CommandDescribe {
    type Input = DescribeInput;
    type Output = DescribeOutput;
    const NAME: &'static str = "command.describe";
    const SUMMARY_KEY: &'static str = "command-describe-summary";
    const ERRORS: &'static [&'static str] = &[codes::COMMAND_NOT_FOUND];
}

pub(crate) fn register<C: Clone + 'static>(reg: &mut Registry<C>) -> Result<(), CommandError> {
    reg.register_builtin::<CommandList>(list)?;
    reg.register_builtin::<CommandDescribe>(describe)
}

fn list<C: Clone + 'static>(reg: &Registry<C>, input: Value) -> Result<Value, CommandError> {
    let input: ListInput = serde_json::from_value(input)
        .map_err(|e| CommandError::new(codes::INVALID_INPUT).param("detail", e.to_string()))?;
    if let Some(t) = &input.trade {
        if !crate::tools::TRADES.contains(&t.as_str()) {
            return Err(CommandError::new(codes::INVALID_INPUT)
                .param("field", "trade")
                .param("detail", t.clone())
                .at("/trade"));
        }
    }
    let commands = reg
        .entries()
        .filter_map(|e| {
            let tools: Vec<_> = reg
                .tools_of(e.name)
                .iter()
                .filter(|t| input.trade.as_ref().is_none_or(|tr| &t.trade == tr))
                .cloned()
                .collect();
            if input.trade.is_some() && tools.is_empty() {
                return None;
            }
            Some(ListedCommand {
                name: e.name.to_owned(),
                kind: e.kind(),
                summary_key: e.summary_key.to_owned(),
                tools,
            })
        })
        .collect();
    let mut tools: Vec<ListedTool> = if input.tools {
        reg.tools()
            .filter(|(_, t)| input.trade.as_ref().is_none_or(|tr| &t.trade == tr))
            .map(|(c, t)| ListedTool {
                command: c.to_owned(),
                tool: t.clone(),
            })
            .collect()
    } else {
        Vec::new()
    };
    let trade_rank = |t: &str| crate::tools::TRADES.iter().position(|x| *x == t);
    tools.sort_by(|a, b| {
        (trade_rank(&a.tool.trade), a.tool.rank, &a.tool.id).cmp(&(
            trade_rank(&b.tool.trade),
            b.tool.rank,
            &b.tool.id,
        ))
    });
    Ok(serde_json::to_value(ListOutput { commands, tools }).expect("liste sérialisable"))
}

fn describe<C: Clone + 'static>(reg: &Registry<C>, input: Value) -> Result<Value, CommandError> {
    let input: DescribeInput = serde_json::from_value(input)
        .map_err(|e| CommandError::new(codes::INVALID_INPUT).param("detail", e.to_string()))?;
    let e = reg.entry(&input.name)?;
    let out = DescribeOutput {
        name: e.name.to_owned(),
        kind: e.kind(),
        summary_key: e.summary_key.to_owned(),
        input_schema: e.input_schema.clone(),
        output_schema: e.output_schema.clone(),
        errors: e.errors.iter().map(|c| (*c).to_owned()).collect(),
        long_running: e.long_running,
        confirms: e.confirms.iter().map(Into::into).collect(),
        examples: e
            .examples
            .iter()
            .map(|x| DescribedExample {
                input: parse_example(e.name, x.input),
                output: parse_example(e.name, x.output),
            })
            .collect(),
    };
    Ok(serde_json::to_value(out).expect("description sérialisable"))
}

fn parse_example(name: &str, text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|e| panic!("exemple de {name} invalide : {e}"))
}
