//! Connecteur Anthropic (S14.13) : API Messages avec appels d'outils, clé de l'utilisateur.
//!
//! Les réponses sont gardées et renvoyées telles quelles, blocs de réflexion compris : l'API
//! refuse un historique modifié. Requêtes par [`Env::http_send`], déjà réglé pour les
//! certificats du système et la politique de licences du projet.

use serde_json::{json, Value};

use super::{failed, AssistantProvider, Brief, Conversation, Reply, ToolCall, ToolResult};
use crate::project::{Env, HttpRequest};
use crate::CommandError;

const BASE: &str = "https://api.anthropic.com/v1";
const VERSION: &str = "2026-10-21";
/// Gamme conseillée pour le modèle automatique.
const FAMILY: &str = "opus";
/// Longueur maximale d'une réponse, réflexion comprise, en jetons.
const MAX_TOKENS: u32 = 16_000;

pub struct Anthropic {
    key: String,
    model: String,
}

impl Anthropic {
    pub fn new(key: String, model: String) -> Self {
        Self { key, model }
    }
}

impl AssistantProvider for Anthropic {
    fn start(&self, brief: Brief) -> Box<dyn Conversation> {
        Box::new(Talk {
            key: self.key.clone(),
            model: (self.model != super::AUTO_MODEL).then(|| self.model.clone()),
            system: brief.system,
            tools: serde_json::to_value(&brief.tools).expect("outils sérialisables"),
            messages: vec![json!({"role": "user", "content": brief.text})],
        })
    }
}

struct Talk {
    key: String,
    /// Modèle retenu ; `None` : le plus récent de la gamme, demandé au premier échange.
    model: Option<String>,
    system: String,
    tools: Value,
    messages: Vec<Value>,
}

impl Talk {
    fn send(&self, env: &dyn Env, path: &str, body: Option<&Value>) -> Result<Value, CommandError> {
        let resp = env
            .http_send(&HttpRequest {
                url: format!("{BASE}{path}"),
                headers: vec![
                    ("x-api-key", self.key.clone()),
                    ("anthropic-version", VERSION.to_owned()),
                    ("content-type", "application/json".to_owned()),
                ],
                body: body.map(|b| b.to_string().into_bytes()),
            })
            .map_err(|e| failed("network", e.detail))?;
        let value: Value = serde_json::from_slice(&resp.body).unwrap_or(Value::Null);
        if (200..300).contains(&resp.status) {
            return Ok(value);
        }
        let reason = match resp.status {
            401 | 403 => "auth",
            429 | 529 => "rate_limited",
            _ => "provider",
        };
        let detail = value["error"]["message"].as_str().map_or_else(
            || format!("HTTP {}", resp.status),
            |m| format!("HTTP {} : {m}", resp.status),
        );
        Err(failed(reason, detail))
    }

    fn model(&mut self, env: &dyn Env) -> Result<String, CommandError> {
        if let Some(m) = &self.model {
            return Ok(m.clone());
        }
        // Liste rendue du plus récent au plus ancien.
        let list = self.send(env, "/models?limit=100", None)?;
        let ids: Vec<&str> = list["data"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|m| m["id"].as_str())
            .collect();
        let id = ids
            .iter()
            .find(|id| id.contains(FAMILY))
            .or(ids.first())
            .ok_or_else(|| failed("provider", ""))?
            .to_string();
        self.model = Some(id.clone());
        Ok(id)
    }
}

impl Conversation for Talk {
    fn next(&mut self, env: &dyn Env, results: Vec<ToolResult>) -> Result<Reply, CommandError> {
        if !results.is_empty() {
            let content: Vec<Value> = results
                .into_iter()
                .map(|r| {
                    json!({
                        "type": "tool_result",
                        "tool_use_id": r.id,
                        "content": r.content,
                        "is_error": r.is_error,
                    })
                })
                .collect();
            self.messages
                .push(json!({"role": "user", "content": content}));
        }
        let body = json!({
            "model": self.model(env)?,
            "max_tokens": MAX_TOKENS,
            // Outils et consignes identiques d'un échange à l'autre : lus du cache.
            "cache_control": {"type": "ephemeral"},
            "system": self.system,
            "tools": self.tools,
            "messages": self.messages,
        });
        let mut msg = self.send(env, "/messages", Some(&body))?;
        let content = msg["content"].take();
        let blocks = content.as_array().cloned().unwrap_or_default();
        let text = blocks
            .iter()
            .filter(|b| b["type"] == "text")
            .filter_map(|b| b["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n");
        match msg["stop_reason"].as_str() {
            Some("tool_use") => {}
            Some("end_turn") => {
                return Ok(Reply {
                    text,
                    calls: Vec::new(),
                })
            }
            Some("refusal") => return Err(failed("refused", "")),
            Some("max_tokens" | "model_context_window_exceeded") => {
                return Err(failed("too_long", ""))
            }
            other => return Err(failed("provider", other.unwrap_or_default())),
        }
        let calls = blocks
            .iter()
            .filter(|b| b["type"] == "tool_use")
            .map(|b| ToolCall {
                id: b["id"].as_str().unwrap_or_default().to_owned(),
                name: b["name"].as_str().unwrap_or_default().to_owned(),
                input: b["input"].clone(),
            })
            .collect();
        self.messages
            .push(json!({"role": "assistant", "content": content}));
        Ok(Reply { text, calls })
    }
}
