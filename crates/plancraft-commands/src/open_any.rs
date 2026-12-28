//! Ouvrir ou importer n'importe quel fichier (S25.9) : `file.open_any` reconnaît le format par
//! son contenu (registre des formats, S12.8) puis appelle `project.open` ou la commande
//! d'import du format. Double-clic, glisser-déposer et menu Fichier > Ouvrir passent tous par
//! elle, sur le bureau comme dans le navigateur (INV-1, INV-2).

use plancraft_io::registry::{detect, FormatId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::command::{Kind, Origin};
use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Registry};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OpenAnyInput {
    /// Chemin du fichier : projet `.plancraft` ou fichier à importer (DXF, DWG, PDF, image,
    /// glTF, OBJ, remarques BCF).
    #[schemars(length(min = 1))]
    pub path: String,
    /// Projet ouvert où importer. Sans lui, un fichier d'import crée d'abord un projet vide
    /// nommé d'après le fichier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc: Option<String>,
    /// Objet 3D (glTF, OBJ) : nom dans la bibliothèque ; par défaut le nom du fichier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub name: Option<String>,
    /// Objet 3D : catégorie de la bibliothèque ; par défaut la première.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    /// Objet 3D : licence du modèle, obligatoire pour l'importer (`license_required` sinon).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license: Option<crate::imported::LicenseInput>,
}

/// Ce que `file.open_any` a fait.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// Projet ouvert (ou déjà ouvert : son document est rendu sans deuxième ouverture).
    Opened,
    /// Fichier importé dans le projet `doc`.
    Imported,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct OpenAnyOutput {
    pub action: Action,
    /// Format reconnu, identifiant du registre (`plancraft`, `dxf`, `pdf_underlay`…).
    pub format_id: String,
    /// Document ouvert ou qui a reçu l'import.
    pub doc: String,
    /// Commande appelée (`project.open`, `import.dxf`, `underlay.import`, `import.model`,
    /// `bcf.import`).
    pub command: String,
    /// Vrai si le projet était déjà ouvert : rien n'a été relu (REQ-04).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub already_open: bool,
    /// Vrai si un projet vide a été créé pour recevoir l'import.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub created: bool,
    /// Sortie de la commande appelée.
    pub result: Value,
}

pub struct FileOpenAny;
impl CommandInfo for FileOpenAny {
    type Input = OpenAnyInput;
    type Output = OpenAnyOutput;
    const NAME: &'static str = "file.open_any";
    const SUMMARY_KEY: &'static str = "file-open-any-summary";
    const ERRORS: &'static [&'static str] = &[
        "format_unknown",
        "format_not_supported",
        "file_not_found",
        "io_error",
        "doc_not_found",
        "level_not_found",
    ];
    const LONG_RUNNING: bool = true;
}

/// Commande qui ouvre ou importe un fichier de ce format (`None` : format reconnu sans
/// commande de lecture livrée).
pub fn command_for(format: FormatId) -> Option<&'static str> {
    Some(match format {
        "plancraft" => "project.open",
        "dxf" | "dwg" => "import.dxf",
        "pdf_underlay" => "underlay.import",
        "gltf" | "obj" => "import.model",
        "bcf" => "bcf.import",
        _ => return None,
    })
}

/// Nom du fichier, sans dossier.
pub fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// Nom du fichier sans son extension : nom donné au projet ou à l'objet importé.
pub fn stem(path: &str) -> String {
    let name = file_name(path);
    let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
    if stem.trim().is_empty() {
        name.to_owned()
    } else {
        stem.to_owned()
    }
}

/// Format du fichier `path` lu par l'environnement : contenu d'abord, extension ensuite
/// (REQ-06) ; `format_unknown` avec le nom du fichier sinon (REQ-09).
pub fn detect_path(ws: &Workspace, path: &str) -> Result<FormatId, CommandError> {
    let bytes = ws
        .env()
        .read_file(path)
        .map_err(|e| e.into_command_error())?;
    detect(&bytes, file_name(path)).ok_or_else(|| {
        CommandError::new("format_unknown")
            .param("name", file_name(path).to_owned())
            .at("/path")
    })
}

/// Document déjà ouvert depuis ce fichier.
fn open_doc(ws: &Workspace, path: &str) -> Option<String> {
    ws.docs
        .iter()
        .find(|(_, d)| d.path.as_deref() == Some(path))
        .map(|(id, _)| id.clone())
}

/// Niveau où poser un import : niveau actif de la vue plan, sinon le plus proche du sol.
fn level(ws: &Workspace, doc: &str) -> Result<Value, CommandError> {
    let p = &ws.doc(doc)?.project;
    let id = crate::view::view(ws, doc, crate::view::DEFAULT_VIEW)
        .ok()
        .and_then(|v| v.active_level(p))
        .or_else(|| {
            p.levels
                .iter()
                .min_by(|a, b| a.elevation.abs().total_cmp(&b.elevation.abs()))
                .map(|l| l.id)
        })
        .ok_or_else(|| CommandError::new("level_not_found").at("/doc"))?;
    Ok(json!(id))
}

fn open_any(
    reg: &Registry<Workspace>,
    input: Value,
    ws: &mut Workspace,
    origin: Option<Origin>,
) -> Result<Value, CommandError> {
    let input: OpenAnyInput = serde_json::from_value(input).map_err(|e| {
        CommandError::new(crate::codes::INVALID_INPUT).param("detail", e.to_string())
    })?;
    let path = input.path;
    let format = detect_path(ws, &path)?;
    let command = command_for(format).ok_or_else(|| {
        CommandError::new("format_not_supported")
            .param("name", file_name(&path).to_owned())
            .param("format_id", format)
            .at("/path")
    })?;
    let run = |name: &str, v: Value, ws: &mut Workspace| match origin {
        Some(o) => reg.execute_from(name, v, ws, o),
        None => reg.execute_unrecorded(name, v, ws),
    };
    let out = |action, doc: String, result: Value, already_open, created| OpenAnyOutput {
        action,
        format_id: format.to_owned(),
        doc,
        command: command.to_owned(),
        already_open,
        created,
        result,
    };
    let output = if command == "project.open" {
        // Déjà ouvert (REQ-04) : le même document, sans deuxième copie.
        if let Some(doc) = open_doc(ws, &path) {
            out(Action::Opened, doc, json!({}), true, false)
        } else {
            let r = run(command, json!({ "path": path }), ws)?.output;
            let doc = r["doc"].as_str().unwrap_or_default().to_owned();
            out(Action::Opened, doc, r, false, false)
        }
    } else {
        // Import (REQ-08) ; sans projet, projet vide nommé d'après le fichier.
        let (doc, created) = match input.doc {
            Some(d) => {
                ws.doc(&d).map_err(|e| e.at("/doc"))?;
                (d, false)
            }
            None => {
                let r = run("project.new", json!({ "name": stem(&path) }), ws)?.output;
                (r["doc"].as_str().unwrap_or_default().to_owned(), true)
            }
        };
        let mut args = json!({ "doc": doc, "path": path });
        match command {
            "import.dxf" => {
                args["level_id"] = level(ws, &doc)?;
                if format == "dwg" {
                    args["format"] = json!("dwg");
                }
            }
            "underlay.import" => args["level_id"] = level(ws, &doc)?,
            "bcf.import" => {}
            _ => {
                // Objet de bibliothèque : nom du fichier et première catégorie connue, sauf
                // indication ; sans licence, `import.model` refuse (`license_required`).
                args["name"] = json!(input.name.unwrap_or_else(|| stem(&path)));
                let first = || crate::imported::categories().into_iter().next();
                args["category"] = json!(input.category.or_else(first).unwrap_or_default());
                if let Some(license) = input.license {
                    args["license"] = json!(license);
                }
            }
        }
        let r = run(command, args, ws)?.output;
        out(Action::Imported, doc, r, false, created)
    };
    serde_json::to_value(output)
        .map_err(|e| CommandError::new("io_error").param("detail", e.to_string()))
}

pub(crate) fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_meta_from::<FileOpenAny>(Kind::Session, open_any)
}
