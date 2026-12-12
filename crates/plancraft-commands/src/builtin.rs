//! Commandes intégrées au registre : `command.list` et `command.describe` (S02.1/REQ-13, REQ-14).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::command::{CommandInfo, Kind};
use crate::error::{codes, CommandError};
use crate::registry::Registry;

/// Entrée de `command.list` : aucun paramètre.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {}

/// Une commande dans la liste.
#[derive(Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
pub struct ListedCommand {
    pub name: String,
    pub kind: Kind,
    pub summary_key: String,
}

/// Sortie de `command.list`.
#[derive(Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
pub struct ListOutput {
    pub commands: Vec<ListedCommand>,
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

fn list<C: Clone + 'static>(reg: &Registry<C>, _input: Value) -> Result<Value, CommandError> {
    let commands = reg
        .entries()
        .map(|e| ListedCommand {
            name: e.name.to_owned(),
            kind: e.kind(),
            summary_key: e.summary_key.to_owned(),
        })
        .collect();
    Ok(serde_json::to_value(ListOutput { commands }).expect("liste sérialisable"))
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
