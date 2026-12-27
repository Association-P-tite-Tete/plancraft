//! Formats d'échange (E12) : `io.formats.list` (S12.8), registre des formats de `plancraft-io` ;
//! `export.ifc` (S12.2) ; `import.ifc` vit dans [`crate::ifc_import`] (S12.3).

use std::collections::BTreeSet;

use plancraft_io::ifc::Category;
use plancraft_io::{Direction, Format};
use plancraft_model::{ProjectId, ViewPhase};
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
    pub formats: Vec<ListedFormat>,
}

/// Format déclaré et commande qui l'écrit (S24.16/REQ-01).
#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedFormat {
    #[serde(flatten)]
    pub format: Format,
    /// Commande d'export qui écrit ce format, s'il y en a une (`export.pdf`…).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub export_command: Option<&'static str>,
    /// Entrée imposée à cette commande pour ce format (`{"format": "svg"}` pour `view.export`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub export_input: Option<serde_json::Value>,
    /// Extension du fichier écrit par l'export (`.glb` pour glTF), point compris.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub export_extension: Option<&'static str>,
}

/// Format écrit, commande qui l'écrit, entrée (champ, valeur) qui choisit ce format et
/// extension du fichier écrit.
pub type ExportOf = (
    &'static str,
    &'static str,
    Option<(&'static str, &'static str)>,
    &'static str,
);

/// Commande d'export de chaque format écrit et l'entrée qui choisit ce format (S24.16).
pub const EXPORTS: &[ExportOf] = &[
    ("pdf", "export.pdf", None, ".pdf"),
    ("dxf", "export.dxf", Some(("format", "dxf")), ".dxf"),
    ("dwg", "export.dxf", Some(("format", "dwg")), ".dwg"),
    ("ifc4", "export.ifc", None, ".ifc"),
    ("svg", "view.export", Some(("format", "svg")), ".svg"),
    ("png_view", "view.export", Some(("format", "png")), ".png"),
    ("png_realistic", "render.realistic", None, ".png"),
    ("gltf", "export.gltf", None, ".glb"),
    ("obj", "export.obj", None, ".obj"),
    ("usdz", "export.usdz", None, ".usdz"),
    // STL ou 3MF : `format` reste une option de l'export.
    ("print3d", "export.print3d", None, ".stl"),
    ("bcf", "bcf.export", None, ".bcf"),
];

fn listed(format: Format) -> ListedFormat {
    let export = EXPORTS
        .iter()
        .find(|(id, ..)| *id == format.id)
        .filter(|_| format.direction.covers(Direction::Write));
    ListedFormat {
        export_command: export.map(|(_, c, ..)| *c),
        export_input: export
            .and_then(|(_, _, i, _)| *i)
            .map(|(k, v)| serde_json::json!({ k: v })),
        export_extension: export.map(|(.., e)| *e),
        format,
    }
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
            formats: plancraft_io::filtered(input.direction)
                .into_iter()
                .map(listed)
                .collect(),
        })
    }
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExportIfcInput {
    pub doc: String,
    /// Fichier `.ifc` écrit.
    pub path: String,
    /// Schéma IFC : seul `IFC4` est écrit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,
    /// Phase exportée (S16.2) ; absente : tout le projet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<ViewPhase>,
    /// Catégories exportées ; absent : toutes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include: Option<Vec<Category>>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ExportIfcOutput {
    pub path: String,
    /// Nombre d'entités STEP écrites.
    pub entities: usize,
    /// Objets sans équivalent IFC pris en charge, exportés en `IfcBuildingElementProxy`.
    pub proxies: Vec<ProjectId>,
    pub bytes: u64,
}

/// `export.ifc` : écrit le projet en IFC4 (S12.2), tâche longue par MCP (REQ-12).
pub struct ExportIfc;
impl CommandInfo for ExportIfc {
    type Input = ExportIfcInput;
    type Output = ExportIfcOutput;
    const NAME: &'static str = "export.ifc";
    const SUMMARY_KEY: &'static str = "export-ifc-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "unsupported_schema", "io_error"];
    const LONG_RUNNING: bool = true;
}

impl Query<Workspace> for ExportIfc {
    fn run(&self, input: ExportIfcInput, ws: &Workspace) -> Result<ExportIfcOutput, CommandError> {
        if let Some(s) = &input.schema {
            if !s.eq_ignore_ascii_case(plancraft_io::ifc::SCHEMA) {
                return Err(CommandError::new("unsupported_schema").at("/schema"));
            }
        }
        let d = ws.doc(&input.doc)?;
        let project = crate::phase::visible_project(&d.project, input.phase);
        let include: BTreeSet<Category> = match input.include {
            Some(list) => list.into_iter().collect(),
            None => Category::ALL.into_iter().collect(),
        };
        let options = plancraft_io::ifc::Options {
            include,
            timestamp: ws.now().0.trim_end_matches('Z').to_owned(),
        };
        ws.progress(0, "export-ifc-summary")?;
        let mut cancelled = None;
        let written = plancraft_io::ifc::write(&project, &options, &mut |done, total| {
            if cancelled.is_none() {
                let pct = (done * 90 / total.max(1)) as u8;
                if let Err(e) = ws.progress(pct, "export-ifc-summary") {
                    cancelled = Some(e);
                }
            }
        });
        if let Some(e) = cancelled {
            return Err(e);
        }
        ws.env()
            .write_file_atomic(&input.path, written.text.as_bytes())
            .map_err(|e| e.into_command_error())?;
        ws.progress(100, "export-ifc-summary")?;
        Ok(ExportIfcOutput {
            path: input.path,
            entities: written.entities,
            proxies: written.proxies,
            bytes: written.text.len() as u64,
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(IoFormatsList)?;
    reg.register_query(ExportIfc)?;
    crate::ifc_import::register(reg)?;
    crate::ifc_validate::register(reg)
}
