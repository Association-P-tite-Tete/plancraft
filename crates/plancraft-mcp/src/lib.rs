//! Serveur MCP de PlanCraft (S02.3), fixé sur la spécification **2026-07-28** seule.
//!
//! - Chaque commande du registre est un outil MCP de même nom, avec ses schémas d'entrée et de
//!   sortie (REQ-01). Aucune logique métier ici (INV-2) : l'adaptateur appelle le registre avec
//!   l'origine `mcp` (REQ-13).
//! - Sans état (REQ-02, REQ-03) : chaque requête porte sa version, son identité et ses capacités
//!   dans `_meta` ; toute autre version que 2026-07-28 est refusée (REQ-05).
//! - Les documents ouverts vivent dans l'espace de travail du processus : l'identifiant renvoyé
//!   par `project.open` sert aux appels suivants (REQ-09), sur stdio comme en HTTP.
//! - Transports : stdio (REQ-06) et Streamable HTTP sans session (REQ-07, REQ-08).
//! - Capacités déclarées : outils, ressources et l'extension Tasks (S02.6). Une commande longue
//!   du registre appelée par un client qui déclare l'extension devient une tâche suivie par
//!   `tasks/get` et arrêtée par `tasks/cancel` ; sans l'extension, l'appel reste direct.

use std::borrow::Cow;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use std::sync::atomic::{AtomicBool, Ordering};

pub mod app;
pub mod auth;
pub mod bridge;
pub mod confirm;

use plancraft_commands::{codes, i18n, CommandError, Env, Origin, Progress, Registry, Workspace};
use plancraft_render::command::registry;
use rmcp::model::{
    CacheScope, CallToolRequestParams, CallToolResponse, CallToolResult, CancelTaskParams,
    ContentBlock, CreateTaskResult, GetTaskParams, GetTaskResult, Implementation, JsonObject,
    ListResourcesResult, ListToolsResult, PaginatedRequestParams, ProtocolVersion,
    ReadResourceRequestParams, ReadResourceResponse, ReadResourceResult, Resource,
    ResourceContents, ServerCapabilities, ServerConfig, Tool, ToolAnnotations, UpdateTaskParams,
};
use rmcp::service::RequestContext;
use rmcp::task_manager::{TaskContext, TaskExit, TaskManager, TaskOptions};
use rmcp::{ErrorData as McpError, RoleServer, ServerHandler, ServiceExt};
use serde_json::{json, Map, Value};

/// La seule version du protocole servie par PlanCraft (INV-5).
pub const PROTOCOL: ProtocolVersion = ProtocolVersion::V_2026_07_28;
const VERSIONS: &[ProtocolVersion] = &[PROTOCOL];

/// Nom du serveur annoncé par `server/discover`.
pub const SERVER_NAME: &str = "plancraft";

/// Durée de fraîcheur des listes (outils, ressources) : elles ne changent qu'avec le binaire.
pub const LIST_TTL_MS: u64 = 3_600_000;

/// Catalogue des commandes, en ressource.
pub const RESOURCE_COMMANDS: &str = "plancraft://commands";
/// Schéma de `project.json` (S01.1), en ressource.
pub const RESOURCE_PROJECT_SCHEMA: &str = "plancraft://schema/project";
/// Consignes pour l'assistant (S22.7/REQ-05), en ressource.
pub const RESOURCE_INSTRUCTIONS: &str = "plancraft://instructions";

/// Clé `_meta` d'une requête qui choisit la langue de la réponse (S22.7/REQ-01) : étiquette
/// BCP 47 (`en`, `fr-CA`), seule sa langue compte.
pub const LOCALE_META: &str = "io.plancraft/locale";

/// Langue de la réponse à une requête (S22.7) : celle de [`LOCALE_META`] si elle est livrée,
/// le français si elle ne l'est pas (REQ-06) ; sans clé, `default`, la langue de l'utilisateur
/// (REQ-02). Seuls les textes lisibles changent, jamais les noms ni les codes (REQ-03).
pub fn request_lang(meta: &JsonObject, default: &str) -> String {
    let Some(tag) = meta.get(LOCALE_META) else {
        return default.to_owned();
    };
    let primary = tag
        .as_str()
        .and_then(|t| t.split(['-', '_']).next())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    if i18n::languages().any(|l| l == primary) {
        primary
    } else {
        i18n::DEFAULT_LANG.to_owned()
    }
}

/// Ressource : procédure recommandée de décalque d'un plan existant (S13.1/REQ-09).
pub const RESOURCE_GUIDE_TRACE: &str = "plancraft://guides/trace-from-plan";

/// Guides par langue (le français, langue source, sert de repli).
const GUIDE_TRACE: &[(&str, &str)] = &[
    ("fr", include_str!("../guides/trace-from-plan.fr.md")),
    ("en", include_str!("../guides/trace-from-plan.en.md")),
];

/// Guide `guides` dans la langue `lang` (`fr-FR` → `fr`), sinon en français.
fn guide(guides: &[(&str, &'static str)], lang: &str) -> &'static str {
    let base = lang.split(['-', '_']).next().unwrap_or("fr");
    guides
        .iter()
        .find(|(l, _)| *l == base)
        .or_else(|| guides.iter().find(|(l, _)| *l == "fr"))
        .map(|(_, t)| *t)
        .expect("guide français présent")
}

/// Durée de conservation d'une tâche, en millisecondes : 15 minutes (S02.6, hypothèse de la
/// story). Une tâche encore en cours à cette échéance est arrêtée et marquée échouée ; une tâche
/// terminée est libérée une durée de conservation après sa fin (REQ-10).
pub const TASK_TTL_MS: u64 = 15 * 60 * 1000;
/// Variable d'environnement qui remplace [`TASK_TTL_MS`] (tests).
pub const TASK_TTL_ENV: &str = "PLANCRAFT_TASK_TTL_MS";
/// Intervalle d'interrogation conseillé aux clients, en millisecondes.
pub const TASK_POLL_MS: u64 = 500;

/// Intervalle de vérification de la sauvegarde automatique (S01.7) pendant que le serveur tourne.
const AUTOSAVE_POLL: Duration = Duration::from_secs(15);

/// Serveur MCP : le registre et l'espace de travail partagé par toutes les requêtes.
#[derive(Clone)]
pub struct PlanCraftServer {
    registry: Arc<Registry<Workspace>>,
    workspace: Arc<Mutex<Workspace>>,
    lang: String,
    tasks: TaskManager,
    task_ttl_ms: u64,
    /// Signature des `requestState` des demandes de validation (S02.7/REQ-05).
    codec: Arc<rmcp::model::RequestStateCodec>,
    /// Prévenu après chaque appel d'outil (application de bureau, S14.1/REQ-14).
    observer: Option<Observer>,
    /// Appelé avant chaque commande, espace de travail déjà verrouillé.
    before: Option<Before>,
}

/// Issue d'un appel d'outil, pour un observateur (journal des commandes de l'application).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallOutcome {
    /// Commande réussie.
    Ok,
    /// Commande refusée ou en échec (résultat d'erreur ou erreur de protocole).
    Error,
    /// Commande longue lancée en tâche.
    Task,
    /// Validation demandée à l'utilisateur (S02.7).
    InputRequired,
}

/// Observateur des appels d'outils : nom de l'outil et issue.
pub type Observer = Arc<dyn Fn(&str, CallOutcome) + Send + Sync>;

/// Préparation d'une commande : son nom et l'espace de travail où elle va s'exécuter.
pub type Before = Arc<dyn Fn(&str, &mut Workspace) + Send + Sync>;

impl PlanCraftServer {
    /// Serveur sur le registre complet et un espace de travail neuf.
    pub fn new(env: Arc<dyn Env>, lang: &str) -> Self {
        Self::with_workspace(Workspace::new(env), lang)
    }

    /// Serveur sur un espace de travail préparé (réglages de sauvegarde, documents ouverts).
    pub fn with_workspace(workspace: Workspace, lang: &str) -> Self {
        Self::with_shared(Arc::new(Mutex::new(workspace)), lang)
    }

    /// Serveur sur un espace de travail partagé avec l'appelant : l'application de bureau et
    /// l'assistant connecté travaillent sur les mêmes documents (S14.1/REQ-14).
    pub fn with_shared(workspace: Arc<Mutex<Workspace>>, lang: &str) -> Self {
        let task_ttl_ms = std::env::var(TASK_TTL_ENV)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(TASK_TTL_MS);
        let codec = {
            let mut ws = workspace.lock().unwrap_or_else(|e| e.into_inner());
            // Aperçus des demandes de validation rendus par la vue plan (S02.7/REQ-02).
            ws.set_previewer(Some(plancraft_render::command::previewer()));
            Arc::new(confirm::codec(ws.env()))
        };
        Self {
            registry: Arc::new(registry()),
            workspace,
            lang: lang.to_owned(),
            tasks: TaskManager::new(),
            task_ttl_ms,
            codec,
            observer: None,
            before: None,
        }
    }

    /// Prévient `observer` après chaque appel d'outil.
    pub fn with_observer(mut self, observer: Observer) -> Self {
        self.observer = Some(observer);
        self
    }

    /// Appelle `before` avant chaque commande : l'application y termine un geste en cours.
    pub fn with_before(mut self, before: Before) -> Self {
        self.before = Some(before);
        self
    }

    /// Langue des textes lisibles des réponses.
    pub fn lang(&self) -> &str {
        &self.lang
    }

    /// Le même serveur (registre, documents, tâches partagés) qui répond dans la langue demandée
    /// par une requête (S22.7).
    pub fn for_request(&self, meta: &JsonObject) -> Self {
        let mut s = self.clone();
        s.lang = request_lang(meta, &self.lang);
        s
    }

    fn notify(&self, name: &str, outcome: CallOutcome) {
        if let Some(o) = &self.observer {
            o(name, outcome);
        }
    }

    fn ws(&self) -> MutexGuard<'_, Workspace> {
        // Une commande qui panique ne doit pas rendre le serveur inutilisable : l'espace de
        // travail n'est modifié qu'après le succès d'une commande (S02.1/REQ-06).
        self.workspace.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Espace de travail prêt pour la commande `name`.
    fn ws_for(&self, name: &str) -> MutexGuard<'_, Workspace> {
        let mut ws = self.ws();
        if let Some(before) = &self.before {
            before(name, &mut ws);
        }
        ws
    }

    /// Exécute une commande du registre avec l'origine `mcp`.
    pub fn execute(&self, name: &str, input: Value) -> Result<Value, CommandError> {
        interface_only(name)?;
        if name == ASK {
            return self.ask_assistant(input, None);
        }
        let mut ws = self.ws_for(name);
        self.registry
            .execute_from(name, input, &mut ws, Origin::Mcp)
            .map(|o| o.output)
    }

    /// Exécute une commande longue en publiant sa progression dans `progress` (S02.6).
    pub fn execute_with_progress(
        &self,
        name: &str,
        input: Value,
        progress: Arc<dyn Progress>,
    ) -> Result<Value, CommandError> {
        interface_only(name)?;
        if name == ASK {
            return self.ask_assistant(input, Some(progress));
        }
        let mut ws = self.ws_for(name);
        ws.set_progress(Some(progress));
        let result = self
            .registry
            .execute_from(name, input, &mut ws, Origin::Mcp)
            .map(|o| o.output);
        ws.set_progress(None);
        result
    }

    /// `assistant.ask` (S14.13) : l'échange avec le fournisseur ne bloque ni l'interface ni les
    /// autres appels.
    fn ask_assistant(
        &self,
        input: Value,
        progress: Option<Arc<dyn Progress>>,
    ) -> Result<Value, CommandError> {
        // Comme les autres commandes : un geste en cours se termine avant la lecture du projet.
        drop(self.ws_for(ASK));
        plancraft_commands::assistant::ask_shared(
            &self.registry,
            &self.workspace,
            input,
            Origin::Mcp,
            progress,
        )
    }

    /// Erreur structurée du registre, avec son message traduit (REQ-11).
    pub fn error_value(&self, e: &CommandError) -> Value {
        json!({
            "code": e.code,
            "message_key": e.message_key,
            "message": i18n::translate(&self.lang, &e.message_key, &e.params),
            "params": e.params,
            "path": e.path,
        })
    }

    /// Un outil par commande du registre, triés par nom (REQ-01).
    pub fn tools(&self) -> Vec<Tool> {
        // Les commandes réservées à l'interface n'ont pas d'outil (S25.10 : `recovery.list`
        // seulement côté MCP).
        let list = self
            .execute("command.list", json!({}))
            .expect("command.list est toujours disponible");
        list["commands"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|c| c["name"].as_str())
            .filter(|name| interface_only(name).is_ok())
            .filter_map(|name| self.tool(name))
            .collect()
    }

    fn tool(&self, name: &str) -> Option<Tool> {
        let d = self
            .execute("command.describe", json!({ "name": name }))
            .ok()?;
        let summary = i18n::translate(
            &self.lang,
            d["summary_key"].as_str().unwrap_or_default(),
            &Map::new(),
        );
        let mut input = object(&d["input_schema"]);
        let confirms = d["confirms"].as_array().is_some_and(|c| !c.is_empty());
        if confirms {
            // Mode de validation (S02.7/REQ-09), retiré des arguments avant le registre.
            if let Some(Value::Object(props)) = input.get_mut("properties") {
                props.insert(
                    confirm::CONFIRM_ARG.into(),
                    json!({
                        "type": "string",
                        "enum": ["ask", "auto"],
                        "default": "ask",
                        "description": self.message("mcp-confirm-description", json!({})),
                    }),
                );
            }
        }
        let output = object(&d["output_schema"]);
        let read_only = d["kind"] == "read";
        let mut annotations = ToolAnnotations::new().read_only(read_only);
        if !read_only {
            annotations = annotations.destructive(name.ends_with(".delete"));
        }
        let mut meta = JsonObject::new();
        meta.insert("plancraft/kind".into(), d["kind"].clone());
        meta.insert("plancraft/errors".into(), d["errors"].clone());
        meta.insert("plancraft/long_running".into(), d["long_running"].clone());
        if confirms {
            meta.insert("plancraft/confirms".into(), d["confirms"].clone());
        }
        if name == app::APP_TOOL {
            // Ressource d'interface affichée par un client MCP Apps (S02.8/REQ-02).
            meta.insert("ui".into(), app::tool_meta());
        }
        Some(
            Tool::new(name.to_owned(), summary, input)
                .with_raw_output_schema(Arc::new(output))
                .with_annotations(annotations)
                .with_meta(rmcp::model::MetaObject(meta)),
        )
    }

    /// Appel d'outil : succès en contenu structuré, échec en résultat d'erreur (REQ-11).
    pub fn call(
        &self,
        name: &str,
        arguments: Option<JsonObject>,
    ) -> Result<CallToolResult, McpError> {
        let input = Value::Object(arguments.unwrap_or_default());
        let result = self.execute(name, input);
        self.result(name, result)
    }

    /// Résultat d'outil d'une exécution du registre.
    fn result(
        &self,
        name: &str,
        result: Result<Value, CommandError>,
    ) -> Result<CallToolResult, McpError> {
        match result {
            Ok(output) => Ok(success(output)),
            Err(e) => self.error_result(name, &e),
        }
    }

    /// Échec en résultat d'erreur, ou erreur de protocole pour un outil inconnu (REQ-11).
    fn error_result(&self, name: &str, e: &CommandError) -> Result<CallToolResult, McpError> {
        // Outil inconnu : erreur de protocole (paramètres invalides), pas résultat d'outil.
        if e.code == "command_not_found" {
            return Err(McpError::invalid_params(
                self.message("mcp-unknown_tool", json!({ "name": name })),
                Some(self.error_value(e)),
            ));
        }
        let error = self.error_value(e);
        let mut result = CallToolResult::structured_error(json!({ "error": error }));
        // Le texte lisible en tête, pour les clients qui n'affichent que le contenu.
        result.content = vec![ContentBlock::text(format!(
            "{} ({})",
            error["message"].as_str().unwrap_or_default(),
            e.code
        ))];
        Ok(result)
    }

    /// Appel d'une commande qui déclare des points de validation (S02.7) : demande MRTR,
    /// reprise signée, refus et projet changé.
    pub fn call_confirmed(
        &self,
        name: &str,
        arguments: Option<JsonObject>,
        request_state: Option<&str>,
        responses: Option<&rmcp::model::InputResponses>,
        elicitation: bool,
    ) -> Result<CallToolResponse, McpError> {
        use plancraft_commands::confirm::{Confirmation, Request};
        let mut arguments = arguments.unwrap_or_default();
        let mode = match confirm::mode(&mut arguments) {
            Ok(m) => m,
            Err(v) => {
                let e = CommandError::new(codes::INVALID_INPUT)
                    .param("command", name)
                    .param("field", "/confirm")
                    .param(
                        "detail",
                        self.message("mcp-confirm-unknown", json!({ "value": v })),
                    )
                    .at("/confirm");
                return self.error_result(name, &e).map(Into::into);
            }
        };
        let mut ws = self.ws_for(name);
        let mut answers = Default::default();
        let mut notice = None;
        if let Some(sealed) = request_state {
            let state = confirm::open(&self.codec, name, sealed)
                .filter(|s| s.arguments == arguments)
                .ok_or_else(|| CommandError::new(confirm::INVALID_CONTINUATION));
            let state = match state {
                Ok(s) => s,
                Err(e) => return self.error_result(name, &e).map(Into::into),
            };
            if state.fingerprint != confirm::fingerprint(&ws, &arguments) {
                // Projet changé : la réponse ne vaut plus ; la commande est essayée à blanc
                // pour poser une nouvelle demande (REQ-07).
                let e = CommandError::new(confirm::PROJECT_CHANGED);
                notice = Some(self.error_value(&e));
                let mut probe = ws.clone();
                probe.set_confirmation(Confirmation {
                    mode: plancraft_commands::confirm::ConfirmMode::Ask,
                    answers: Default::default(),
                });
                let r = self.registry.execute_from(
                    name,
                    Value::Object(arguments.clone()),
                    &mut probe,
                    Origin::Mcp,
                );
                return match r.err().as_ref().and_then(Request::from_error) {
                    Some(request) => self.ask(&ws, name, &arguments, &request, notice, elicitation),
                    None => self.error_result(name, &e).map(Into::into),
                };
            }
            match confirm::answer(responses, &state.point) {
                confirm::Answer::Choice(c) => answers = confirm::answers(&state.point, c),
                confirm::Answer::Declined => {
                    let e = CommandError::new(plancraft_commands::confirm::DECLINED)
                        .param("point", state.point);
                    return self.error_result(name, &e).map(Into::into);
                }
                confirm::Answer::Missing => {}
            }
        }
        ws.set_confirmation(Confirmation { mode, answers });
        let result = self
            .registry
            .execute_from(name, Value::Object(arguments.clone()), &mut ws, Origin::Mcp)
            .map(|o| o.output);
        ws.set_confirmation(Confirmation::default());
        match result {
            Err(e) => match Request::from_error(&e) {
                Some(request) => self.ask(&ws, name, &arguments, &request, notice, elicitation),
                None => self.error_result(name, &e).map(Into::into),
            },
            ok => self.result(name, ok).map(Into::into),
        }
    }

    /// Résultat `input_required` signé pour `request` (REQ-01, REQ-04).
    fn ask(
        &self,
        ws: &Workspace,
        name: &str,
        arguments: &JsonObject,
        request: &plancraft_commands::confirm::Request,
        notice: Option<Value>,
        elicitation: bool,
    ) -> Result<CallToolResponse, McpError> {
        // Client sans élicitation : la demande revient en erreur d'outil lisible ; l'IA pose la
        // question à l'utilisateur puis relance avec `confirm: "auto"` s'il accepte.
        if !elicitation {
            let mut e = CommandError::new(plancraft_commands::confirm::INPUT_REQUIRED);
            if let Value::Object(params) = serde_json::to_value(request).expect("demande") {
                e.params = params;
            }
            e.params.insert(
                "question".into(),
                i18n::translate(&self.lang, &request.question_key, &request.question_params).into(),
            );
            e.params.remove("preview_png");
            return self.error_result(name, &e).map(Into::into);
        }
        let state = confirm::State {
            tool: name.to_owned(),
            arguments: arguments.clone(),
            point: request.point.clone(),
            fingerprint: confirm::fingerprint(ws, arguments),
        };
        Ok(confirm::input_required(
            &self.lang,
            request,
            confirm::seal(&self.codec, &state),
            notice,
        )
        .into())
    }

    /// Ressources publiées : catalogue des commandes et schéma du projet.
    pub fn resources(&self) -> Vec<Resource> {
        vec![
            Resource::new(RESOURCE_COMMANDS, "commands")
                .with_title(self.message("mcp-resource-commands", json!({})))
                .with_mime_type("application/json"),
            Resource::new(RESOURCE_PROJECT_SCHEMA, "project-schema")
                .with_title(self.message("mcp-resource-schema", json!({})))
                .with_mime_type("application/schema+json"),
            Resource::new(RESOURCE_INSTRUCTIONS, "instructions")
                .with_title(self.message("mcp-resource-instructions", json!({})))
                .with_mime_type("text/plain"),
            Resource::new(RESOURCE_GUIDE_TRACE, "guide-trace-from-plan")
                .with_title(i18n::translate(
                    &self.lang,
                    "mcp-guide-trace-from-plan",
                    &Map::new(),
                ))
                .with_mime_type("text/markdown"),
            Resource::new(app::RESOURCE_APP, "view")
                .with_title(i18n::translate(&self.lang, "mcp-app-title", &Map::new()))
                .with_mime_type(app::APP_MIME),
        ]
    }

    /// Contenu d'une ressource, lu dans le registre.
    pub fn read(&self, uri: &str) -> Result<ResourceContents, McpError> {
        if uri == app::RESOURCE_APP {
            return Ok(app::contents(&self.lang));
        }
        if uri == RESOURCE_INSTRUCTIONS {
            return Ok(
                ResourceContents::text(self.instructions(), uri).with_mime_type("text/plain")
            );
        }
        if uri == RESOURCE_GUIDE_TRACE {
            return Ok(ResourceContents::text(guide(GUIDE_TRACE, &self.lang), uri)
                .with_mime_type("text/markdown"));
        }
        let (value, mime) = match uri {
            RESOURCE_COMMANDS => (self.catalogue(), "application/json"),
            RESOURCE_PROJECT_SCHEMA => (
                self.execute("project.describe_schema", json!({}))
                    .map_err(|e| McpError::internal_error(e.code.clone(), None))?["schema"]
                    .clone(),
                "application/schema+json",
            ),
            _ => {
                return Err(McpError::resource_not_found(
                    self.message("mcp-unknown_resource", json!({ "uri": uri })),
                    Some(json!({ "uri": uri })),
                ))
            }
        };
        let text = serde_json::to_string_pretty(&value).expect("JSON sérialisable");
        Ok(ResourceContents::text(text, uri).with_mime_type(mime))
    }

    /// Texte d'une clé de catalogue dans la langue du serveur.
    fn message(&self, key: &str, params: Value) -> String {
        let params = match params {
            Value::Object(m) => m,
            _ => Map::new(),
        };
        i18n::translate(&self.lang, key, &params)
    }

    /// Consignes pour l'assistant : manière d'appeler les outils, réponse dans la langue de
    /// l'utilisateur (S22.7/REQ-05).
    pub fn instructions(&self) -> String {
        self.message("mcp-instructions", json!({}))
    }

    /// Catalogue : chaque commande avec sa nature, son résumé traduit et ses schémas.
    fn catalogue(&self) -> Value {
        let list = self
            .execute("command.list", json!({}))
            .expect("command.list est toujours disponible");
        let commands: Vec<Value> = list["commands"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|c| c["name"].as_str())
            .filter_map(|name| {
                let mut d = self
                    .execute("command.describe", json!({ "name": name }))
                    .ok()?;
                let summary = i18n::translate(
                    &self.lang,
                    d["summary_key"].as_str().unwrap_or_default(),
                    &Map::new(),
                );
                d["summary"] = summary.into();
                Some(d)
            })
            .collect();
        json!({ "commands": commands })
    }

    /// Sauvegarde de récupération des projets modifiés (S01.7) : appelée régulièrement.
    pub fn autosave_tick(&self) {
        let mut ws = self.ws();
        if let Err(e) = self
            .registry
            .execute_unrecorded("autosave.tick", json!({}), &mut ws)
        {
            eprintln!("sauvegarde automatique : {}", e.code);
        }
    }

    fn spawn_autosave(&self) {
        let server = self.clone();
        tokio::spawn(async move {
            let mut every = tokio::time::interval(AUTOSAVE_POLL);
            loop {
                every.tick().await;
                server.autosave_tick();
            }
        });
    }

    /// Lance une commande longue en tâche (S02.6/REQ-03) et rend aussitôt son état initial.
    ///
    /// La commande tourne sur un fil bloquant ; sa progression devient le message d'état de la
    /// tâche (« 40 % … », REQ-04) et le jeton d'annulation suit `tasks/cancel` (REQ-06) ou
    /// l'expiration de la tâche (REQ-10).
    pub fn spawn_task(&self, name: &str, arguments: Option<JsonObject>) -> rmcp::model::Task {
        let server = self.clone();
        let name = name.to_owned();
        let input = Value::Object(arguments.unwrap_or_default());
        let options = TaskOptions::new()
            .with_ttl_ms(self.task_ttl_ms)
            .with_poll_interval_ms(TASK_POLL_MS)
            .with_status_message(status_message(0, ""));
        self.tasks.spawn(options, move |ctx| {
            Box::pin(async move {
                // Posé quand la tâche est abandonnée (expiration) : la commande s'arrête aussi.
                let abandoned = Arc::new(AtomicBool::new(false));
                let _guard = SetOnDrop(abandoned.clone());
                let sink = Arc::new(TaskProgress {
                    ctx,
                    lang: server.lang.clone(),
                    abandoned,
                });
                let worker = server.clone();
                let tool = name.clone();
                let result = tokio::task::spawn_blocking(move || {
                    worker.execute_with_progress(&name, input, sink)
                })
                .await
                .map_err(|e| TaskExit::Error(McpError::internal_error(e.to_string(), None)))?;
                server.notify(
                    &tool,
                    if result.is_ok() {
                        CallOutcome::Ok
                    } else {
                        CallOutcome::Error
                    },
                );
                match result {
                    Ok(output) => Ok(success(output)),
                    Err(e) if e.code == codes::CANCELLED => Err(TaskExit::Cancelled),
                    // Échec : l'erreur structurée du registre, dans les données de l'erreur
                    // (REQ-08).
                    Err(e) => {
                        let error = server.error_value(&e);
                        let message = format!(
                            "{} ({})",
                            error["message"].as_str().unwrap_or_default(),
                            e.code
                        );
                        Err(TaskExit::Error(McpError::internal_error(
                            message,
                            Some(json!({ "error": error })),
                        )))
                    }
                }
            })
        })
    }

    /// Nombre de tâches en cours.
    pub fn running_tasks(&self) -> usize {
        self.tasks.running_task_count()
    }

    /// Appel d'outil : tâche, demande de validation ou appel direct.
    fn call_tool_now(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, McpError> {
        // Le serveur décide seul : une commande longue devient une tâche si le client déclare
        // l'extension ; sinon l'appel reste direct (S02.6/REQ-03).
        if interface_only(&request.name).is_err() {
            return self
                .error_result(
                    &request.name,
                    &CommandError::new("command_not_found").param("name", request.name.to_string()),
                )
                .map(Into::into);
        }
        let tasks = context
            .client_capabilities()
            .is_some_and(|c| c.supports_tasks());
        if tasks && self.registry.is_long_running(&request.name) {
            let task = self.spawn_task(&request.name, request.arguments);
            return Ok(CallToolResponse::Task(CreateTaskResult::new(task)));
        }
        let mut request = request;
        if request.name == app::APP_TOOL
            && app::client_supports(context.client_capabilities().as_ref())
        {
            // Le client affiche la vue, qui demande ses images elle-même : pas d'image ici
            // (S02.8/REQ-03) ; sans MCP Apps, l'image et le résumé (REQ-07).
            let args = request.arguments.get_or_insert_with(JsonObject::new);
            args.entry("image").or_insert(Value::Bool(false));
        }
        if !self.registry.confirms(&request.name).is_empty() {
            return self.call_confirmed(
                &request.name,
                request.arguments,
                request.request_state.as_deref(),
                request.input_responses.as_ref(),
                context
                    .client_capabilities()
                    .is_some_and(|c| c.elicitation.is_some()),
            );
        }
        self.call(&request.name, request.arguments).map(Into::into)
    }
}

/// Résultat d'outil d'une commande réussie : la sortie en contenu structuré ; une image rendue
/// (`view.render`) va aussi en contenu image (S02.4/REQ-10).
fn success(output: Value) -> CallToolResult {
    let png = output["png_base64"]
        .as_str()
        .or_else(|| output["image_png"].as_str())
        .map(str::to_owned);
    // Vue du projet (`view.app`, S02.8/REQ-07) : le résumé lisible en texte.
    let summary = output["resource_uri"]
        .is_string()
        .then(|| output["summary"].as_str().map(str::to_owned))
        .flatten();
    let mut result = CallToolResult::structured(output);
    if png.is_some() || summary.is_some() {
        result.content = png
            .map(|png| ContentBlock::image(png, "image/png"))
            .into_iter()
            .chain(summary.map(ContentBlock::text))
            .collect();
    }
    result
}

/// Message d'état d'une tâche : la progression en tête, lisible par une machine (`42 %`).
fn status_message(percent: u8, message: &str) -> String {
    if message.is_empty() {
        format!("{percent} %")
    } else {
        format!("{percent} % {message}")
    }
}

/// Progression d'une commande longue vers l'état de sa tâche.
struct TaskProgress {
    ctx: TaskContext,
    lang: String,
    abandoned: Arc<AtomicBool>,
}

impl Progress for TaskProgress {
    fn report(&self, percent: u8, message_key: &str) {
        let message = i18n::translate(&self.lang, message_key, &Map::new());
        self.ctx
            .set_status_message(status_message(percent, &message));
    }

    fn is_cancelled(&self) -> bool {
        self.abandoned.load(Ordering::Relaxed) || self.ctx.is_cancel_requested()
    }
}

/// Pose le drapeau quand l'opération de la tâche est abandonnée (expiration, arrêt du serveur).
struct SetOnDrop(Arc<AtomicBool>);

impl Drop for SetOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

fn object(v: &Value) -> JsonObject {
    match v {
        Value::Object(o) => o.clone(),
        _ => JsonObject::new(),
    }
}

impl ServerHandler for PlanCraftServer {
    fn get_info(&self) -> ServerConfig {
        // Outils, ressources et tâches seulement : ni roots, ni sampling, ni logging (S02.3/REQ-15,
        // S02.6/REQ-01).
        let mut capabilities = ServerCapabilities::builder()
            .enable_tools()
            .enable_resources()
            .enable_tasks()
            .build();
        // Extension MCP Apps : vue du projet dans le client (S02.8/REQ-01).
        capabilities
            .extensions
            .get_or_insert_with(Default::default)
            .insert(app::UI_EXTENSION_ID.into(), app::extension_settings());
        let mut info = ServerConfig::new(capabilities);
        info.server_info = Implementation::new(SERVER_NAME, env!("CARGO_PKG_VERSION"));
        info.protocol_version = PROTOCOL;
        info.instructions = Some(self.instructions());
        info
    }

    /// 2026-07-28 seule : `server/discover` n'annonce qu'elle, toute autre version est refusée et
    /// la poignée de main historique n'a aucune version à négocier (REQ-02, REQ-05).
    fn supported_protocol_versions(&self) -> Cow<'static, [ProtocolVersion]> {
        Cow::Borrowed(VERSIONS)
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, McpError> {
        let server = self.for_request(&context.meta.0 .0);
        Ok(ListToolsResult::with_all_items(server.tools())
            .with_ttl_ms(LIST_TTL_MS)
            .with_cache_scope(CacheScope::Public))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, McpError> {
        let name = request.name.to_string();
        let server = self.for_request(&context.meta.0 .0);
        let response = server.call_tool_now(request, context);
        let outcome = match &response {
            Ok(CallToolResponse::Task(_)) => CallOutcome::Task,
            Ok(CallToolResponse::InputRequired(_)) => CallOutcome::InputRequired,
            Ok(CallToolResponse::Complete(r)) if r.is_error != Some(true) => CallOutcome::Ok,
            _ => CallOutcome::Error,
        };
        self.notify(&name, outcome);
        response
    }

    async fn get_task(
        &self,
        request: GetTaskParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<GetTaskResult, McpError> {
        Ok(GetTaskResult::new(self.tasks.get_task(&request.task_id)?))
    }

    /// Aucune commande ne demande d'entrée en cours de tâche : les réponses sont ignorées.
    async fn update_task(
        &self,
        request: UpdateTaskParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<(), McpError> {
        self.tasks
            .update_task(&request.task_id, request.input_responses)
    }

    async fn cancel_task(
        &self,
        request: CancelTaskParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<(), McpError> {
        self.tasks.cancel_task(&request.task_id)
    }

    async fn list_resources(
        &self,
        _request: Option<PaginatedRequestParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<ListResourcesResult, McpError> {
        let server = self.for_request(&context.meta.0 .0);
        Ok(ListResourcesResult::with_all_items(server.resources())
            .with_ttl_ms(LIST_TTL_MS)
            .with_cache_scope(CacheScope::Public))
    }

    async fn read_resource(
        &self,
        request: ReadResourceRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<ReadResourceResponse, McpError> {
        let contents = self.for_request(&context.meta.0 .0).read(&request.uri)?;
        Ok(ReadResourceResult::new(vec![contents])
            .with_ttl_ms(LIST_TTL_MS)
            .with_cache_scope(CacheScope::Public)
            .into())
    }
}

/// Erreur de démarrage ou de transport.
pub type ServeError = Box<dyn std::error::Error + Send + Sync>;

/// Sert MCP sur l'entrée et la sortie standard jusqu'à la fermeture de l'entrée (REQ-06).
pub async fn serve_stdio(server: PlanCraftServer) -> Result<(), ServeError> {
    server.spawn_autosave();
    match server.serve(rmcp::transport::stdio()).await {
        Ok(service) => {
            service.waiting().await?;
            Ok(())
        }
        // Sans poignée de main, toutes les requêtes sont servies avant l'« initialisation » que
        // rmcp attend encore : la fermeture de l'entrée est alors la fin normale du dialogue.
        Err(rmcp::service::ServerInitializeError::ConnectionClosed(_)) => Ok(()),
        Err(e) => Err(e.into()),
    }
}

/// Sert MCP en Streamable HTTP sans session sur `address`, chemin `/mcp` (REQ-07, REQ-08).
///
/// Sans autorisation, seule la boucle locale est servie (S02.9/REQ-09) : hôtes de boucle locale
/// seulement (protection contre le rebond DNS) et toute requête de navigateur portant un en-tête
/// `Origin` est refusée.
pub async fn serve_http(server: PlanCraftServer, address: &str) -> Result<(), ServeError> {
    serve_http_auth(server, address, None).await
}

/// Comme [`serve_http`] ; avec `auth`, le serveur est une ressource protégée OAuth (S02.9) et
/// peut écouter sur toute adresse.
pub async fn serve_http_auth(
    server: PlanCraftServer,
    address: &str,
    auth: Option<auth::server::AuthConfig>,
) -> Result<(), ServeError> {
    let listener = tokio::net::TcpListener::bind(address).await?;
    let local = listener.local_addr()?;
    eprintln!("serveur MCP 2026-07-28 sur http://{}/mcp", local);
    if let Some(a) = &auth {
        let mut params = Map::new();
        params.insert("resource".into(), a.resource.clone().into());
        params.insert("issuer".into(), a.issuer.clone().into());
        eprintln!(
            "{}",
            i18n::translate(&server.lang, "mcp-auth-protected", &params)
        );
    }
    let verifier = auth.map(|a| Arc::new(auth::server::TokenVerifier::new(a)));
    serve_http_with(server, listener, verifier).await
}

/// Comme [`serve_http`], sur une écoute déjà ouverte (tests : port choisi par le système).
pub async fn serve_http_on(
    server: PlanCraftServer,
    listener: tokio::net::TcpListener,
) -> Result<(), ServeError> {
    serve_http_with(server, listener, None).await
}

/// Serveur HTTP sur une écoute ouverte, avec ou sans vérificateur de jetons (S02.9).
pub async fn serve_http_with(
    server: PlanCraftServer,
    listener: tokio::net::TcpListener,
    verifier: Option<Arc<auth::server::TokenVerifier>>,
) -> Result<(), ServeError> {
    use rmcp::transport::streamable_http_server::{
        session::local::LocalSessionManager, StreamableHttpServerConfig, StreamableHttpService,
    };
    // Sans autorisation : boucle locale seulement (S02.9/REQ-09).
    if verifier.is_none() && !listener.local_addr()?.ip().is_loopback() {
        let mut params = Map::new();
        params.insert("address".into(), listener.local_addr()?.to_string().into());
        return Err(i18n::translate(&server.lang, "mcp-auth-not-loopback", &params).into());
    }
    server.spawn_autosave();
    // Réglages indispensables (spike S00.11) : les valeurs par défaut de rmcp 3.12 gardent le
    // mode à sessions et tolèrent l'absence d'en-têtes de version.
    let mut config = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_stateless_protocol_metadata_required(true)
        .with_json_response(true)
        .with_sse_keep_alive(None)
        .enforce_origin_validation();
    if let Some(v) = &verifier {
        // Ressource publique : son hôte, en plus de la boucle locale.
        if let Ok(u) = url::Url::parse(&v.config().resource) {
            if let Some(host) = u.host_str() {
                let mut hosts = vec![
                    "localhost".to_owned(),
                    "127.0.0.1".to_owned(),
                    "::1".to_owned(),
                    host.to_owned(),
                ];
                if let Some(port) = u.port() {
                    hosts.push(format!("{host}:{port}"));
                }
                config = config.with_allowed_hosts(hosts);
            }
        }
    }
    let service = StreamableHttpService::new(
        move || Ok(server.clone()),
        LocalSessionManager::default().into(),
        config,
    );
    let mut app = axum::Router::new().nest_service("/mcp", service);
    if let Some(v) = verifier {
        let guard = v.clone();
        app = app.layer(axum::middleware::from_fn(move |req, next| {
            auth::server::guard(guard.clone(), req, next)
        }));
        let c = v.config().clone();
        let metadata = move || {
            let c = c.clone();
            async move { auth::server::metadata_response(&c) }
        };
        // Métadonnées de ressource protégée (RFC 9728) : chemin inséré et racine.
        let path = v.config().metadata_path();
        let mut wk = axum::Router::new().route(&path, axum::routing::get(metadata.clone()));
        if path != "/.well-known/oauth-protected-resource" {
            wk = wk.route(
                "/.well-known/oauth-protected-resource",
                axum::routing::get(metadata),
            );
        }
        app = app.merge(wk);
    }
    axum::serve(listener, app).await?;
    Ok(())
}

/// Demande à l'assistant intégré, exécutée hors du verrou de l'espace de travail.
const ASK: &str =
    <plancraft_commands::assistant::AssistantAsk as plancraft_commands::CommandInfo>::NAME;

/// Refuse une commande réservée à l'interface, comme une commande inconnue (S25.10).
fn interface_only(name: &str) -> Result<(), CommandError> {
    // Commandes réservées à l'interface : récupération (S25.10), réglages du poste (S25.2, S25.3) et
    // clé de l'assistant intégré (S14.13).
    if plancraft_commands::recovery::INTERFACE_ONLY.contains(&name)
        || plancraft_commands::prefs::INTERFACE_ONLY.contains(&name)
        || plancraft_commands::keymap::INTERFACE_ONLY.contains(&name)
        || plancraft_commands::assistant::INTERFACE_ONLY.contains(&name)
    {
        return Err(
            CommandError::new(plancraft_commands::codes::COMMAND_NOT_FOUND).param("name", name),
        );
    }
    Ok(())
}
