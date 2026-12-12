//! Formats d'échange (E12) : `io.formats.list` (S12.8), registre des formats de `plancraft-io`.

use plancraft_io::{Direction, Format};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Query, Registry};

#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FormatsInput {
    /// `read`, `write` ou `both` (formats lus et écrits) ; absent : tous.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction: Option<Direction>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct FormatsOutput {
    pub formats: Vec<Format>,
}

/// `io.formats.list` : formats lus et écrits, version, niveau, manques, bibliothèque, licence
/// (REQ-06).
pub struct IoFormatsList;
impl CommandInfo for IoFormatsList {
    type Input = FormatsInput;
    type Output = FormatsOutput;
    const NAME: &'static str = "io.formats.list";
    const SUMMARY_KEY: &'static str = "io-formats-list-summary";
    const ERRORS: &'static [&'static str] = &[];
}

impl Query<Workspace> for IoFormatsList {
    fn run(&self, input: FormatsInput, _ws: &Workspace) -> Result<FormatsOutput, CommandError> {
        Ok(FormatsOutput {
            formats: plancraft_io::filtered(input.direction),
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(IoFormatsList)
}
