//! Validation par l'utilisateur en requêtes multi-allers-retours (MRTR, S02.7).
//!
//! Une commande qui déclare un point de validation et n'a pas de réponse rend l'erreur
//! `input_required` du registre. Le serveur la traduit en résultat `input_required` :
//! une demande d'élicitation (formulaire à un choix) et un `requestState` signé qui porte
//! l'outil, ses arguments, le point et l'empreinte du projet (REQ-01, REQ-04). Le client relance
//! le même appel avec `inputResponses` et le `requestState` ; le serveur vérifie la signature
//! (REQ-05) et l'empreinte (REQ-07), puis rejoue la commande **depuis le début** avec la réponse
//! (REQ-03). Rien n'est gardé entre les deux appels : un serveur redémarré reprend la demande.

use std::collections::BTreeMap;
use std::time::Duration;

use plancraft_commands::confirm::{ConfirmMode, Request};
use plancraft_commands::{i18n, Env, Workspace};
use rmcp::model::{
    InputRequest, InputRequests, InputRequiredResult, InputResponses, JsonObject, MetaObject,
    RequestStateCodec, SealOptions,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Clé de signature des `requestState`, gardée dans les données de l'application pour qu'une
/// demande survive au redémarrage du serveur (REQ-04).
pub const KEY_FILE: &str = "mcp/request-state.key";
/// Durée de validité d'une demande de validation.
pub const STATE_TTL: Duration = Duration::from_secs(60 * 60);
/// Argument d'outil qui choisit le mode de validation (REQ-09) : `auto` ou `ask` (défaut).
pub const CONFIRM_ARG: &str = "confirm";

/// Code d'un `requestState` altéré, expiré ou d'un autre appel (REQ-05).
pub const INVALID_CONTINUATION: &str = "invalid_continuation";
/// Code d'un projet modifié entre la demande et la reprise (REQ-07).
pub const PROJECT_CHANGED: &str = "project_changed";

/// État transporté par le client entre la demande et la reprise.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct State {
    /// Outil appelé.
    pub tool: String,
    /// Arguments de l'appel (sans `confirm`).
    pub arguments: JsonObject,
    /// Point de validation en attente.
    pub point: String,
    /// Empreinte SHA-256 du projet visé au moment de la demande.
    pub fingerprint: String,
}

/// Signature des états : clé lue dans les données de l'application, créée au premier usage.
pub fn codec(env: &dyn Env) -> RequestStateCodec {
    let key = env
        .data_read(KEY_FILE)
        .ok()
        .filter(|k| k.len() >= RequestStateCodec::MIN_KEY_LENGTH)
        .unwrap_or_else(|| {
            let key: Vec<u8> = (0..4).flat_map(|_| env.random_bytes()).collect();
            // Sans dossier de données, la clé reste en mémoire : la reprise après redémarrage
            // échoue alors proprement avec `invalid_continuation`.
            let _ = env.data_write(KEY_FILE, &key);
            key
        });
    RequestStateCodec::try_new(key).expect("clé d'au moins 32 octets")
}

/// Signe `state` ; l'outil est aussi lié en donnée associée.
pub fn seal(codec: &RequestStateCodec, state: &State) -> String {
    let options = SealOptions::new()
        .associated_data(state.tool.as_bytes())
        .ttl(STATE_TTL);
    codec
        .seal_json_with(state, &options)
        .expect("état sérialisable")
}

/// Ouvre un état signé pour l'outil `tool` ; `None` s'il est altéré, expiré ou d'un autre outil.
pub fn open(codec: &RequestStateCodec, tool: &str, sealed: &str) -> Option<State> {
    codec
        .open_json_with::<State>(sealed, tool.as_bytes())
        .ok()
        .filter(|s| s.tool == tool)
}

/// Empreinte du projet visé par l'appel (argument `doc`), ou de tous les projets ouverts.
pub fn fingerprint(ws: &Workspace, arguments: &JsonObject) -> String {
    let projects: Vec<&plancraft_model::Project> =
        match arguments.get("doc").and_then(Value::as_str) {
            Some(doc) => ws.docs.get(doc).map(|d| &d.project).into_iter().collect(),
            None => ws.docs.values().map(|d| &d.project).collect(),
        };
    let bytes = serde_json::to_vec(&projects).expect("projet sérialisable");
    plancraft_model::sha256_hex(&bytes)
}

/// Mode demandé par l'argument `confirm` ; `Err` si la valeur est inconnue.
pub fn mode(arguments: &mut JsonObject) -> Result<ConfirmMode, Value> {
    match arguments.remove(CONFIRM_ARG) {
        None => Ok(ConfirmMode::Ask),
        Some(Value::String(s)) if s == "ask" => Ok(ConfirmMode::Ask),
        Some(Value::String(s)) if s == "auto" => Ok(ConfirmMode::Auto),
        Some(other) => Err(other),
    }
}

/// Réponse de l'utilisateur à un point, lue dans `inputResponses`.
#[derive(Debug, Clone, PartialEq)]
pub enum Answer {
    /// Choix fait (élicitation acceptée).
    Choice(String),
    /// Élicitation refusée ou abandonnée : la proposition est refusée (REQ-06).
    Declined,
    /// Pas de réponse pour ce point.
    Missing,
}

/// Réponse au point `point` : résultat d'élicitation `{action, content: {choice}}`.
pub fn answer(responses: Option<&InputResponses>, point: &str) -> Answer {
    let Some(r) = responses.and_then(|r| r.get(point)) else {
        return Answer::Missing;
    };
    match r["action"].as_str() {
        Some("accept") => match r["content"]["choice"].as_str() {
            Some(c) => Answer::Choice(c.to_owned()),
            None => Answer::Missing,
        },
        Some("decline") | Some("cancel") => Answer::Declined,
        _ => Answer::Missing,
    }
}

/// Résultat `input_required` d'une demande du registre (REQ-01, REQ-02).
pub fn input_required(
    lang: &str,
    request: &Request,
    sealed_state: String,
    notice: Option<Value>,
) -> InputRequiredResult {
    let question = i18n::translate(lang, &request.question_key, &request.question_params);
    let labels: Vec<String> = request
        .choices
        .iter()
        .map(|c| i18n::translate(lang, &c.label_key, &Default::default()))
        .collect();
    let ids: Vec<&str> = request.choices.iter().map(|c| c.id.as_str()).collect();
    let elicitation = json!({
        "method": "elicitation/create",
        "params": {
            "mode": "form",
            "message": question,
            "requestedSchema": {
                "type": "object",
                "properties": {
                    "choice": {
                        "type": "string",
                        "title": question,
                        "enum": ids,
                        "enumNames": labels,
                        "default": request.default,
                    }
                },
                "required": ["choice"],
            }
        }
    });
    let elicitation: InputRequest =
        serde_json::from_value(elicitation).expect("demande d'élicitation valide");
    let mut requests = InputRequests::new();
    requests.insert(request.point.clone(), elicitation);
    // Demande lisible par un client PlanCraft : question, choix, défaut et aperçu.
    let mut confirm = json!({
        "point": request.point,
        "question": question,
        "choices": request.choices.iter().zip(&labels)
            .map(|(c, l)| json!({ "id": c.id, "label": l }))
            .collect::<Vec<_>>(),
        "default": request.default,
    });
    if let Some(png) = &request.preview_png {
        confirm["preview_png"] = json!(png);
    }
    let mut meta = serde_json::Map::new();
    meta.insert("plancraft/confirm".into(), confirm);
    if let Some(n) = notice {
        meta.insert("plancraft/notice".into(), n);
    }
    InputRequiredResult::new(Some(requests), Some(sealed_state)).with_meta(MetaObject(meta))
}

/// Réponses à passer au registre.
pub fn answers(point: &str, choice: String) -> BTreeMap<String, String> {
    BTreeMap::from([(point.to_owned(), choice)])
}
