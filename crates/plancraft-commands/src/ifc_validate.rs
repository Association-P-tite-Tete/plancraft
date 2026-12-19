//! `ifc.validate` (S12.12) : contrôle du projet exporté en IFC, ou d'un fichier IFC, par un
//! fichier IDS 1.0. Lecture seule.

use plancraft_io::ids;
use plancraft_io::ifc::parse;
use schemars::JsonSchema;
use serde::Deserialize;

use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Query, Registry};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ValidateInput {
    /// Document contrôlé (exporté en IFC4 en mémoire). Exclusif de `ifc_path`.
    #[serde(default)]
    pub doc: Option<String>,
    /// Fichier IFC contrôlé à la place du projet (REQ-04).
    #[serde(default)]
    pub ifc_path: Option<String>,
    /// Fichier IDS 1.0.
    pub ids_path: String,
}

/// `ifc.validate` : rapport par spécification, objets conformes et non conformes.
pub struct IfcValidate;
impl CommandInfo for IfcValidate {
    type Input = ValidateInput;
    type Output = ids::Report;
    const NAME: &'static str = "ifc.validate";
    const SUMMARY_KEY: &'static str = "ifc-validate-summary";
    const ERRORS: &'static [&'static str] = &[
        "invalid_ids",
        "invalid_ifc",
        "unsupported_schema",
        "document_not_found",
        "file_not_found",
        "io_error",
        "invalid_input",
    ];
    // Une grande maquette se lit et se contrôle en tâche.
    const LONG_RUNNING: bool = true;
}

fn invalid(field: &str, detail: &str) -> CommandError {
    CommandError::new(crate::codes::INVALID_INPUT)
        .param("command", IfcValidate::NAME)
        .param("field", field.to_owned())
        .param("detail", detail.to_owned())
        .at(field.to_owned())
}

impl Query<Workspace> for IfcValidate {
    fn run(&self, input: ValidateInput, ws: &Workspace) -> Result<ids::Report, CommandError> {
        ws.progress(0, "ifc-validate-summary")?;
        let ids_bytes = ws
            .env()
            .read_file(&input.ids_path)
            .map_err(|e| e.into_command_error())?;
        let spec = ids::read(&ids_bytes).map_err(|e| {
            CommandError::new("invalid_ids")
                .param("detail", e.0)
                .at("/ids_path")
        })?;
        let ifc_bytes = match (&input.doc, &input.ifc_path) {
            (Some(_), Some(_)) => return Err(invalid("/ifc_path", "doc_or_ifc_path")),
            (None, None) => return Err(invalid("/doc", "doc_or_ifc_path")),
            (None, Some(path)) => ws
                .env()
                .read_file(path)
                .map_err(|e| e.into_command_error())?,
            (Some(doc), None) => {
                let d = ws.doc(doc)?;
                let options = plancraft_io::ifc::Options {
                    timestamp: ws.now().0.trim_end_matches('Z').to_owned(),
                    ..Default::default()
                };
                plancraft_io::ifc::write(&d.project, &options, &mut |_, _| {})
                    .text
                    .into_bytes()
            }
        };
        ws.progress(30, "ifc-validate-summary")?;
        let file = parse::parse(&ifc_bytes).map_err(|e| {
            CommandError::new("invalid_ifc")
                .param("line", e.line as u64)
                .param("detail", e.detail)
                .at(if input.doc.is_some() {
                    "/doc"
                } else {
                    "/ifc_path"
                })
        })?;
        let report = ids::check(&spec, &file).map_err(|e| {
            CommandError::new("unsupported_schema")
                .param(
                    "schema",
                    e.trim_start_matches("unsupported_schema:").to_owned(),
                )
                .at("/ifc_path")
        })?;
        ws.progress(100, "ifc-validate-summary")?;
        Ok(report)
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(IfcValidate)
}
