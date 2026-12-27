//! Assistant intégré (S14.13) : `assistant.ask`, `assistant.configure`.
//!
//! - `assistant.ask` confie une demande écrite à un fournisseur de modèle ([`AssistantProvider`])
//!   et rend une proposition (`proposal.create`, S13.2) ou une question, jamais une modification
//!   (REQ-07). L'assistant n'a aucune commande privée (INV-2) : il lit le projet par les
//!   commandes de lecture du registre et ne peut écrire que par `proposal.create`.
//! - `assistant.configure` choisit le fournisseur ; la clé va au trousseau du système par
//!   [`Env::secret_set`](crate::Env::secret_set), jamais dans le projet, les préférences ni un
//!   journal (REQ-11). Réservée à l'interface et à la CLI : une clé ne transite pas par un agent.
//!
//! Le modèle lit des textes écrits par d'autres (noms, notes, fichiers importés) : ses commandes
//! sont limitées à ce qui reste dans le document demandé ([`offered`]), sans accès aux fichiers de
//! la machine, au réseau ni aux autres projets.

mod anthropic;

use std::sync::{Arc, Mutex, PoisonError};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::command::Example;
use crate::command::Kind;
use crate::progress::Progress;
use crate::project::{Env, Workspace};
use crate::proposal::{self, ProposalSource, ProposalStep};
use crate::{CommandError, CommandInfo, Origin, Registry};

/// Commandes offertes à l'interface et à la CLI, pas aux agents MCP.
pub const INTERFACE_ONLY: &[&str] = &["assistant.configure"];

/// Réglage de l'assistant dans le stockage de l'application (sans la clé).
pub const CONFIG_KEY: &str = "preferences/assistant.json";
/// Modèle laissé au choix du fournisseur : le plus récent de sa gamme conseillée.
pub const AUTO_MODEL: &str = "auto";

/// Échanges au plus avec le fournisseur pour une demande.
const MAX_TURNS: usize = 24;
/// Taille au plus d'un résultat de lecture envoyé au fournisseur, en octets.
const MAX_RESULT: usize = 80_000;

const SYSTEM: &str = include_str!("../../../data/assistant/system.md");
const TOOLS: &str = include_str!("../../../data/assistant/tools.json");

// --- Fournisseurs ----------------------------------------------------------------------------

/// Outil offert au modèle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
}

/// Début d'une demande : consignes, outils et texte de l'utilisateur.
#[derive(Debug, Clone, PartialEq)]
pub struct Brief {
    pub system: String,
    pub tools: Vec<ToolSpec>,
    pub text: String,
}

/// Appel d'outil demandé par le modèle.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub input: Value,
}

/// Résultat d'un appel d'outil, rendu au modèle.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolResult {
    pub id: String,
    pub content: String,
    pub is_error: bool,
}

/// Réponse du modèle : des appels d'outils, ou un texte qui termine la demande.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reply {
    pub text: String,
    pub calls: Vec<ToolCall>,
}

/// Fournisseur de modèle, interchangeable.
pub trait AssistantProvider: Send + Sync {
    /// Ouvre l'échange d'une demande ; rien n'est envoyé avant [`Conversation::next`].
    fn start(&self, brief: Brief) -> Box<dyn Conversation>;
}

/// Échange en cours avec un fournisseur, qui en garde l'historique à son format.
pub trait Conversation {
    /// Envoie les résultats des appels précédents (aucun au premier tour) et rend la réponse.
    fn next(&mut self, env: &dyn Env, results: Vec<ToolResult>) -> Result<Reply, CommandError>;
}

/// Erreur `assistant_failed` : `reason` est un code stable (`auth`, `network`, `rate_limited`,
/// `refused`, `too_long`, `provider`), `detail` le message d'origine.
pub fn failed(reason: &str, detail: impl Into<String>) -> CommandError {
    CommandError::new("assistant_failed")
        .param("reason", reason)
        .param("detail", detail.into())
}

/// Fournisseur livré.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ProviderId {
    /// Anthropic (modèles Claude), avec la clé d'API de l'utilisateur.
    Anthropic,
}

impl ProviderId {
    pub fn name(self) -> &'static str {
        match self {
            Self::Anthropic => "anthropic",
        }
    }

    /// Nom de la clé dans le trousseau du système.
    pub fn secret(self) -> String {
        format!("assistant.{}", self.name())
    }
}

// --- Réglage ---------------------------------------------------------------------------------

/// Fichier [`CONFIG_KEY`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Config {
    version: u32,
    provider: ProviderId,
    model: String,
    /// Une clé a été rangée au trousseau (évite de l'interroger pour afficher l'état).
    configured: bool,
}

fn config(ws: &Workspace) -> Option<Config> {
    let bytes = ws.env().data_read(CONFIG_KEY).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// État de l'assistant, pour l'interface : `null` tant que rien n'est réglé.
pub fn status(ws: &Workspace) -> Option<ConfigureOutput> {
    if ws.assistant().is_some() {
        return Some(ConfigureOutput {
            provider: "test".to_owned(),
            model: AUTO_MODEL.to_owned(),
            configured: true,
        });
    }
    config(ws).map(|c| ConfigureOutput {
        provider: c.provider.name().to_owned(),
        model: c.model,
        configured: c.configured,
    })
}

fn keychain(e: crate::project::IoError) -> CommandError {
    CommandError::new("keychain_unavailable").param("detail", e.detail)
}

/// Fournisseur de la session (tests), sinon celui réglé par l'utilisateur.
fn provider(ws: &Workspace) -> Result<Arc<dyn AssistantProvider>, CommandError> {
    if let Some(p) = ws.assistant() {
        return Ok(p.clone());
    }
    let missing = || CommandError::new("assistant_not_configured");
    let c = config(ws).filter(|c| c.configured).ok_or_else(missing)?;
    let key = ws
        .env()
        .secret_get(&c.provider.secret())
        .map_err(keychain)?
        .ok_or_else(missing)?;
    Ok(match c.provider {
        ProviderId::Anthropic => Arc::new(anthropic::Anthropic::new(key, c.model)),
    })
}

// --- assistant.configure ---------------------------------------------------------------------

/// Entrée de `assistant.configure`. Sans `Debug` : elle porte la clé.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConfigureInput {
    /// Fournisseur du modèle.
    pub provider: ProviderId,
    /// Clé d'API de l'utilisateur, rangée au trousseau du système. Absente : la clé déjà rangée
    /// est gardée ; vide : elle est retirée du trousseau.
    pub api_key: Option<String>,
    /// Modèle du fournisseur ; `auto` (défaut) : le plus récent de sa gamme conseillée.
    #[schemars(length(min = 1))]
    pub model: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct ConfigureOutput {
    pub provider: String,
    pub model: String,
    /// Une clé est rangée au trousseau : `assistant.ask` peut servir.
    pub configured: bool,
}

pub struct AssistantConfigure;
impl CommandInfo for AssistantConfigure {
    type Input = ConfigureInput;
    type Output = ConfigureOutput;
    const NAME: &'static str = "assistant.configure";
    const SUMMARY_KEY: &'static str = "assistant-configure-summary";
    const ERRORS: &'static [&'static str] = &["keychain_unavailable", "storage_failed"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"provider": "anthropic", "model": "auto"}"#,
        output: r#"{"provider": "anthropic", "model": "auto", "configured": false}"#,
    }];
}

impl crate::Session<Workspace> for AssistantConfigure {
    fn run(
        &self,
        input: ConfigureInput,
        ws: &mut Workspace,
    ) -> Result<ConfigureOutput, CommandError> {
        let env = ws.env();
        let previous = config(ws).filter(|c| c.provider == input.provider);
        let secret = input.provider.secret();
        let configured = match input.api_key.as_deref().map(str::trim) {
            Some("") => {
                env.secret_delete(&secret).map_err(keychain)?;
                false
            }
            Some(key) => {
                env.secret_set(&secret, key).map_err(keychain)?;
                true
            }
            None => previous.as_ref().is_some_and(|c| c.configured),
        };
        let c = Config {
            version: 1,
            provider: input.provider,
            model: input
                .model
                .or(previous.map(|c| c.model))
                .unwrap_or_else(|| AUTO_MODEL.to_owned()),
            configured,
        };
        env.data_write(
            CONFIG_KEY,
            &serde_json::to_vec_pretty(&c).expect("réglage sérialisable"),
        )
        .map_err(|e| CommandError::new("storage_failed").param("path", e.path))?;
        Ok(ConfigureOutput {
            provider: c.provider.name().to_owned(),
            model: c.model,
            configured: c.configured,
        })
    }
}

// --- assistant.ask ---------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AskInput {
    /// Document visé.
    pub doc: String,
    /// Demande de l'utilisateur, en une phrase (« ajoute une cloison entre la cuisine et le
    /// séjour »).
    #[schemars(length(min = 1))]
    pub text: String,
    /// Langue de la réponse, BCP 47 ; par défaut celle de l'interface.
    #[schemars(regex(pattern = r"^[a-z]{2,3}(-[A-Za-z0-9]{1,8})*$"))]
    pub language: Option<String>,
}

/// Une proposition à valider, ou une question de l'assistant.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct AskOutput {
    /// Proposition créée (`proposal.preview`, `proposal.apply`, `proposal.discard`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proposal_id: Option<String>,
    /// Précision demandée par l'assistant, ou raison pour laquelle il ne propose rien.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub question: Option<String>,
}

pub struct AssistantAsk;
impl CommandInfo for AssistantAsk {
    type Input = AskInput;
    type Output = AskOutput;
    const NAME: &'static str = "assistant.ask";
    const SUMMARY_KEY: &'static str = "assistant-ask-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "assistant_not_configured",
        "assistant_failed",
        "keychain_unavailable",
        crate::codes::CANCELLED,
    ];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "text": "ajoute une cloison"}"#,
        output: r#"{"question": "Entre quelles pièces ?"}"#,
    }];
    const LONG_RUNNING: bool = true;
}

/// Propriétés d'entrée qui touchent la machine ou le réseau.
const HOST_FIELDS: &[&str] = &["path", "file_path", "reference_path", "url"];
/// Lectures utiles sans document : catalogues livrés avec l'application.
const CATALOGUES: &[&str] = &["library.search", "library.list", "rules.get", "rules.list"];

/// Nature d'une commande offerte à l'assistant, `None` si elle ne l'est pas : seulement lire
/// le document demandé ou les catalogues livrés, ou en proposer une modification ; ni fichier de
/// la machine, ni réseau, ni commande longue, ni suite de commandes qui en cacherait une.
pub fn offered(reg: &Registry<Workspace>, name: &str) -> Option<Kind> {
    let kind = reg.entry(name).ok()?.kind();
    let schema = reg.input_schema(name).ok()?;
    let props = schema["properties"].as_object()?;
    let local = props.contains_key("doc") || CATALOGUES.contains(&name);
    let host = props.keys().any(|k| HOST_FIELDS.contains(&k.as_str()));
    let excluded = host
        || !local
        || kind == Kind::Session
        || reg.is_long_running(name)
        || name == "command.sequence"
        || name.starts_with("cadastre.")
        || name.starts_with("test.");
    (!excluded).then_some(kind)
}

fn tools() -> Vec<ToolSpec> {
    serde_json::from_str(TOOLS).expect("data/assistant/tools.json valide")
}

/// Consignes : texte fixe et catalogue des commandes offertes (`command.list`, INV-2).
fn system(reg: &Registry<Workspace>) -> String {
    let of = |kind: Kind| {
        reg.names()
            .into_iter()
            .filter(|n| offered(reg, n) == Some(kind))
            .collect::<Vec<_>>()
            .join(", ")
    };
    SYSTEM
        .replace("{read}", &of(Kind::Read))
        .replace("{write}", &of(Kind::Write))
}

/// Demande telle qu'envoyée : langue, niveau actif et texte de l'utilisateur.
fn request(ws: &Workspace, input: &AskInput) -> Result<String, CommandError> {
    let d = ws.doc(&input.doc)?;
    let language = input
        .language
        .clone()
        .unwrap_or_else(|| crate::language::current(ws));
    let level = d
        .views
        .get(crate::view::DEFAULT_VIEW)
        .and_then(|v| v.level_id)
        .or_else(|| d.project.levels.first().map(|l| l.id));
    let context = json!({ "language": language, "active_level_id": level });
    Ok(format!("{context}\n\n{}", input.text))
}

fn error_json(e: &CommandError) -> String {
    json!({"code": e.code, "path": e.path, "params": e.params}).to_string()
}

fn field<'a>(input: &'a Value, name: &str) -> Result<&'a Value, CommandError> {
    input.get(name).ok_or_else(|| {
        CommandError::new(crate::codes::INVALID_INPUT)
            .param("field", format!("/{name}"))
            .at(format!("/{name}"))
    })
}

fn not_offered(name: &str) -> CommandError {
    CommandError::new(crate::codes::COMMAND_NOT_FOUND).param("name", name)
}

/// Exécute un appel d'outil du modèle ; `create_proposal` réussi rend l'identifiant.
fn call(
    reg: &Registry<Workspace>,
    ws: &mut Workspace,
    ask: &AskInput,
    call: &ToolCall,
) -> Result<(String, Option<String>), CommandError> {
    match call.name.as_str() {
        "describe_commands" => {
            let names = field(&call.input, "names")?;
            let out: Vec<Value> = names
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(|n| match (offered(reg, n), reg.input_schema(n)) {
                    (Some(_), Ok(schema)) => json!({"name": n, "input_schema": schema}),
                    _ => json!({"name": n, "error": crate::codes::COMMAND_NOT_FOUND}),
                })
                .collect();
            Ok((Value::from(out).to_string(), None))
        }
        "read_project" => {
            let name = field(&call.input, "command")?.as_str().unwrap_or_default();
            if offered(reg, name) != Some(Kind::Read) {
                return Err(not_offered(name));
            }
            let mut input = call.input.get("input").cloned().unwrap_or(json!({}));
            if reg.input_schema(name)?["properties"].get("doc").is_some() {
                input = proposal::aimed(&input, &ask.doc);
            }
            let out = reg.execute(name, input, ws)?.output.to_string();
            if out.len() > MAX_RESULT {
                return Err(CommandError::new("result_too_large").param("max", MAX_RESULT as u64));
            }
            Ok((out, None))
        }
        "create_proposal" => {
            let steps: Vec<ProposalStep> =
                serde_json::from_value(field(&call.input, "steps")?.clone()).map_err(|e| {
                    CommandError::new(crate::codes::INVALID_INPUT)
                        .param("field", "/steps")
                        .param("detail", e.to_string())
                })?;
            if let Some(s) = steps
                .iter()
                .find(|s| offered(reg, &s.command) != Some(Kind::Write))
            {
                return Err(not_offered(&s.command));
            }
            let title = field(&call.input, "title")?;
            let out = reg.execute(
                "proposal.create",
                json!({"doc": ask.doc, "title": title, "steps": steps}),
                ws,
            )?;
            let id = out.output["proposal_id"]
                .as_str()
                .expect("proposal.create rend proposal_id")
                .to_owned();
            proposal::credit(
                ws,
                &ask.doc,
                &id,
                ProposalSource::Assistant,
                Some(ask.text.clone()),
            )?;
            Ok((out.output.to_string(), Some(id)))
        }
        other => Err(not_offered(other)),
    }
}

fn ask(reg: &Registry<Workspace>, input: Value, ws: &mut Workspace) -> Result<Value, CommandError> {
    let input: AskInput = proposal::parse(AssistantAsk::NAME, input)?;
    let text = request(ws, &input)?;
    let provider = provider(ws)?;
    let mut talk = provider.start(Brief {
        system: system(reg),
        tools: tools(),
        text,
    });
    let mut results = Vec::new();
    for turn in 0..MAX_TURNS {
        // Avancement et arrêt demandé, à chaque échange (S02.6).
        ws.progress(
            (turn * 100 / MAX_TURNS) as u8,
            if turn == 0 {
                "assistant-progress-reading"
            } else {
                "assistant-progress-preparing"
            },
        )?;
        let reply = talk.next(ws.env(), std::mem::take(&mut results))?;
        if reply.calls.is_empty() {
            let question = reply.text.trim();
            if question.is_empty() {
                return Err(failed("provider", ""));
            }
            return Ok(json!({ "question": question }));
        }
        for c in &reply.calls {
            let (content, is_error) = match call(reg, ws, &input, c) {
                Ok((_, Some(id))) => return Ok(json!({ "proposal_id": id })),
                Ok((out, None)) => (out, false),
                Err(e) => (error_json(&e), true),
            };
            results.push(ToolResult {
                id: c.id.clone(),
                content,
                is_error,
            });
        }
    }
    Err(failed("too_long", ""))
}

/// Exécute `assistant.ask` sans garder l'espace de travail partagé : l'échange avec le
/// fournisseur dure plusieurs secondes et tourne sur une copie, puis la proposition est ajoutée
/// au document s'il est encore ouvert. L'interface et les agents continuent pendant ce temps.
pub fn ask_shared(
    reg: &Registry<Workspace>,
    shared: &Mutex<Workspace>,
    input: Value,
    origin: Origin,
    progress: Option<Arc<dyn Progress>>,
) -> Result<Value, CommandError> {
    let lock = || shared.lock().unwrap_or_else(PoisonError::into_inner);
    let mut copy = lock().clone();
    copy.set_progress(progress);
    let doc = input["doc"].as_str().unwrap_or_default().to_owned();
    let project = copy.docs.get(&doc).map(|d| d.project.id);
    let out = reg
        .execute_from(AssistantAsk::NAME, input, &mut copy, origin)?
        .output;
    if let Some(id) = out["proposal_id"].as_str() {
        let p = proposal::proposal(&copy, &doc, id)?.clone();
        let mut ws = lock();
        let d = ws.doc_mut(&doc)?;
        if Some(d.project.id) == project {
            d.proposals.insert(id.to_owned(), p);
        }
    }
    Ok(out)
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_meta::<AssistantAsk>(Kind::Session, ask)?;
    reg.register_session(AssistantConfigure)
}
