//! Cœur de `plancraft-cli` (S02.2) : exécution de commandes et de scripts sur le registre,
//! références entre étapes, sortie JSON ou texte, codes de sortie.
//!
//! La CLI n'a aucune logique métier (INV-2) : elle appelle les commandes du registre avec
//! l'origine `cli`, comme l'interface et le serveur MCP.

pub mod catalogue;
pub mod dev;

use plancraft_commands::confirm::Request;
use plancraft_commands::{i18n, CommandError, Origin, Registry, Workspace};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

/// Version courante du format des scripts.
pub const SCRIPT_VERSION: u32 = 1;

/// Script de commandes : étapes exécutées dans l'ordre, arrêt à la première erreur.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Script {
    /// Version du format des scripts (1).
    #[schemars(range(min = 1, max = 1))]
    pub version: u32,
    /// Étapes, exécutées dans l'ordre.
    pub steps: Vec<Step>,
}

/// Étape d'un script. Dans `input`, une chaîne `$ref:<étape>.<chemin>` est remplacée par la
/// valeur de sortie de l'étape nommée (`$ref:p.doc`, `$ref:m1.level_ids.0`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Step {
    /// Nom de l'étape, unique dans le script, pour les références.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(regex(pattern = r"^[A-Za-z0-9_-]+$"))]
    pub id: Option<String>,
    /// Commande du registre (`level.create`).
    pub command: String,
    /// Entrée JSON de la commande (défaut `{}`).
    #[serde(default = "empty_object")]
    pub input: Value,
}

fn empty_object() -> Value {
    json!({})
}

/// Schéma JSON Schema 2020-12 des scripts, publié dans `docs/format/script.schema.json`.
pub fn script_schema() -> Value {
    serde_json::to_value(schemars::schema_for!(Script)).expect("schéma sérialisable")
}

/// Codes de sortie (S02.2/REQ-08).
pub mod exit {
    pub const OK: i32 = 0;
    /// Entrée invalide (arguments, JSON, script, schéma d'une commande).
    pub const INVALID_INPUT: i32 = 2;
    /// Commande ou objet introuvable.
    pub const NOT_FOUND: i32 = 3;
    /// Erreur métier (règle refusée).
    pub const DOMAIN: i32 = 4;
    /// Erreur de fichier.
    pub const FILE: i32 = 5;
}

/// Famille d'une erreur de commande → code de sortie.
pub fn exit_code(code: &str) -> i32 {
    match code {
        "invalid_input" | "invalid_script" | "invalid_json" | "invalid_reference" => {
            exit::INVALID_INPUT
        }
        "file_not_found" | "file_corrupted" | "io_error" | "schema_too_new" | "invalid_project"
        | "path_required" => exit::FILE,
        c if c.ends_with("_not_found") => exit::NOT_FOUND,
        _ => exit::DOMAIN,
    }
}

/// Erreur de la CLI elle-même (script illisible, référence fausse), au format des erreurs de
/// commande pour une sortie uniforme.
pub fn cli_error(code: &str) -> CommandError {
    CommandError::new(code)
}

/// Résultat d'une étape réussie.
#[derive(Debug, Clone, Serialize)]
pub struct StepResult {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub command: String,
    pub output: Value,
}

/// Erreur d'une exécution, avec l'étape en cause.
#[derive(Debug, Clone, Serialize)]
pub struct RunError {
    /// Numéro de l'étape (à partir de 0), absent pour une erreur hors étape.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub code: String,
    pub message_key: String,
    /// Message traduit (français par défaut).
    pub message: String,
    pub params: Map<String, Value>,
    pub path: String,
}

impl RunError {
    pub fn new(e: CommandError, step: Option<usize>, id: Option<String>, lang: &str) -> Self {
        Self {
            step,
            id,
            message: i18n::translate(lang, &e.message_key, &e.params),
            code: e.code,
            message_key: e.message_key,
            params: e.params,
            path: e.path,
        }
    }
}

/// Document de sortie : un seul document JSON par exécution (REQ-07).
#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub ok: bool,
    pub results: Vec<StepResult>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<RunError>,
}

impl Report {
    pub fn exit_code(&self) -> i32 {
        self.error.as_ref().map_or(exit::OK, |e| exit_code(&e.code))
    }

    /// Rendu texte traduit (REQ-11).
    pub fn to_text(&self, lang: &str) -> String {
        let mut out = String::new();
        for r in &self.results {
            let name = r.id.as_deref().unwrap_or(&r.command);
            out.push_str(&format!(
                "{} {name} : {}\n",
                i18n::translate(lang, "cli-ok", &Map::new()),
                r.output
            ));
        }
        if let Some(e) = &self.error {
            let mut params = Map::new();
            params.insert("message".into(), e.message.clone().into());
            params.insert("code".into(), e.code.clone().into());
            out.push_str(&i18n::translate(lang, "cli-error", &params));
            out.push('\n');
        }
        out
    }
}

/// Remplace les références `$ref:<étape>.<chemin>` d'une entrée par les sorties connues.
pub fn resolve_refs(input: &Value, outputs: &Map<String, Value>) -> Result<Value, CommandError> {
    Ok(match input {
        Value::String(s) => match s.strip_prefix("$ref:") {
            Some(reference) => lookup_ref(reference, outputs)?,
            None => input.clone(),
        },
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|v| resolve_refs(v, outputs))
                .collect::<Result<_, _>>()?,
        ),
        Value::Object(obj) => Value::Object(
            obj.iter()
                .map(|(k, v)| Ok((k.clone(), resolve_refs(v, outputs)?)))
                .collect::<Result<_, CommandError>>()?,
        ),
        other => other.clone(),
    })
}

fn lookup_ref(reference: &str, outputs: &Map<String, Value>) -> Result<Value, CommandError> {
    let bad =
        || CommandError::new("invalid_reference").param("reference", format!("$ref:{reference}"));
    let mut parts = reference.split('.');
    let step = parts.next().filter(|s| !s.is_empty()).ok_or_else(bad)?;
    let mut value = outputs.get(step).ok_or_else(bad)?;
    for part in parts {
        value = match value {
            Value::Object(o) => o.get(part),
            Value::Array(a) => part.parse::<usize>().ok().and_then(|i| a.get(i)),
            _ => None,
        }
        .ok_or_else(bad)?;
    }
    Ok(value.clone())
}

/// Vrai si l'entrée de la commande `name` accepte un champ `doc`.
fn takes_doc(reg: &Registry<Workspace>, name: &str, ws: &mut Workspace) -> bool {
    reg.execute("command.describe", json!({ "name": name }), ws)
        .map(|o| o.output["input_schema"]["properties"].get("doc").is_some())
        .unwrap_or(false)
}

/// Exécute les étapes dans l'ordre sur l'espace de travail ; `doc` (projet ouvert par
/// `--project`) est ajouté aux entrées qui l'acceptent et ne le donnent pas (REQ-02).
/// S'arrête à la première erreur (REQ-06) : rien n'est enregistré ici, l'appelant n'enregistre
/// qu'après un succès complet.
pub fn run_steps(
    reg: &Registry<Workspace>,
    ws: &mut Workspace,
    steps: &[Step],
    doc: Option<&str>,
    lang: &str,
) -> Report {
    run_steps_with(reg, ws, steps, doc, lang, None)
}

/// Pose une question de validation (S02.7) et rend le choix, `None` sans réponse.
pub type Prompt<'a> = &'a mut dyn FnMut(&Request) -> Option<String>;

/// Comme [`run_steps`] ; une commande qui demande une validation (erreur `input_required`) est
/// relancée depuis le début avec la réponse de `prompt`, tant qu'elle en demande (S02.7/REQ-10).
/// Sans `prompt` ou sans réponse, la demande reste l'erreur de l'étape.
pub fn run_steps_with(
    reg: &Registry<Workspace>,
    ws: &mut Workspace,
    steps: &[Step],
    doc: Option<&str>,
    lang: &str,
    mut prompt: Option<Prompt<'_>>,
) -> Report {
    let mut report = Report {
        ok: true,
        results: Vec::new(),
        error: None,
    };
    let mut outputs = Map::new();
    let mut seen = std::collections::BTreeSet::new();
    for (i, step) in steps.iter().enumerate() {
        let fail = |e: CommandError| RunError::new(e, Some(i), step.id.clone(), lang);
        if let Some(id) = &step.id {
            if !seen.insert(id.clone()) {
                report.error = Some(fail(
                    CommandError::new("invalid_script").param("detail", format!("id {id} répété")),
                ));
                break;
            }
        }
        let mut input = match resolve_refs(&step.input, &outputs) {
            Ok(v) => v,
            Err(e) => {
                report.error = Some(fail(e));
                break;
            }
        };
        if let (Some(doc), Some(obj)) = (doc, input.as_object_mut()) {
            if !obj.contains_key("doc") && takes_doc(reg, &step.command, ws) {
                obj.insert("doc".into(), doc.into());
            }
        }
        let base = ws.confirmation().clone();
        let mut result = reg.execute_from(&step.command, input.clone(), ws, Origin::Cli);
        while let (Err(e), Some(ask)) = (&result, prompt.as_mut()) {
            let Some(request) = Request::from_error(e) else {
                break;
            };
            let Some(answer) = ask(&request) else {
                break;
            };
            let mut c = ws.confirmation().clone();
            c.answers.insert(request.point.clone(), answer);
            ws.set_confirmation(c);
            result = reg.execute_from(&step.command, input.clone(), ws, Origin::Cli);
        }
        ws.set_confirmation(base);
        match result {
            Ok(outcome) => {
                if let Some(id) = &step.id {
                    outputs.insert(id.clone(), outcome.output.clone());
                }
                report.results.push(StepResult {
                    id: step.id.clone(),
                    command: step.command.clone(),
                    output: outcome.output,
                });
            }
            Err(e) => {
                report.error = Some(fail(e));
                break;
            }
        }
    }
    report.ok = report.error.is_none();
    report
}

/// Question de validation posée sur le terminal (S02.7/REQ-10) : la question et les choix sur
/// la sortie d'erreur, la réponse lue sur `input` (numéro, identifiant ou libellé ; ligne vide :
/// choix par défaut). `None` en fin d'entrée ou après trois réponses invalides.
pub fn ask_on(
    lang: &str,
    request: &Request,
    input: &mut dyn std::io::BufRead,
    out: &mut dyn std::io::Write,
) -> Option<String> {
    let question = i18n::translate(lang, &request.question_key, &request.question_params);
    let labels: Vec<String> = request
        .choices
        .iter()
        .map(|c| i18n::translate(lang, &c.label_key, &Map::new()))
        .collect();
    let _ = writeln!(out, "{question}");
    for (i, (c, l)) in request.choices.iter().zip(&labels).enumerate() {
        let mark = if c.id == request.default { " *" } else { "" };
        let _ = writeln!(out, "  {}. {l} ({}){mark}", i + 1, c.id);
    }
    for _ in 0..3 {
        let _ = write!(out, "> ");
        let _ = out.flush();
        let mut line = String::new();
        if input.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let line = line.trim();
        if line.is_empty() {
            return Some(request.default.clone());
        }
        let found = request
            .choices
            .iter()
            .zip(&labels)
            .enumerate()
            .find(|(i, (c, l))| {
                line == (i + 1).to_string()
                    || line.eq_ignore_ascii_case(&c.id)
                    || line.to_lowercase() == l.to_lowercase()
            });
        if let Some((_, (c, _))) = found {
            return Some(c.id.clone());
        }
    }
    None
}
