//! Connecteur Anthropic (S14.13) : API Messages avec appels d'outils, clé de l'utilisateur.
//!
//! Les réponses sont gardées et renvoyées telles quelles, blocs de réflexion compris : l'API
//! refuse un historique modifié. Requêtes par [`Env::http_send`], déjà réglé pour les
//! certificats du système et la politique de licences du projet.

use serde_json::{json, Value};

use super::wire::Wire;
use super::{failed, AssistantProvider, Brief, Conversation, Reply, ToolCall, ToolResult, Usage};
use crate::project::Env;
use crate::CommandError;

const VERSION: &str = "2026-10-21";
/// Longueur maximale d'une réponse, réflexion comprise, en jetons.
const MAX_TOKENS: u32 = 16_000;

pub struct Anthropic {
    wire: Wire,
    /// Gamme conseillée pour le modèle automatique.
    family: &'static str,
    model: String,
}

impl Anthropic {
    pub fn new(base: &str, family: &'static str, key: String, model: String) -> Self {
        Self {
            wire: Wire {
                base: base.to_owned(),
                auth: Some(("x-api-key", key.clone())),
                key: Some(key),
                headers: vec![("anthropic-version", VERSION.to_owned())],
            },
            family,
            model,
        }
    }
}

impl AssistantProvider for Anthropic {
    fn start(&self, brief: Brief) -> Box<dyn Conversation> {
        Box::new(Talk {
            wire: self.wire.clone(),
            family: self.family,
            model: (self.model != super::AUTO_MODEL).then(|| self.model.clone()),
            system: brief.system,
            tools: serde_json::to_value(&brief.tools).expect("outils sérialisables"),
            messages: vec![json!({"role": "user", "content": brief.text})],
        })
    }
}

struct Talk {
    wire: Wire,
    family: &'static str,
    /// Modèle retenu ; `None` : le plus récent de la gamme, demandé au premier échange.
    model: Option<String>,
    system: String,
    tools: Value,
    messages: Vec<Value>,
}

impl Talk {
    fn resolve(&mut self, env: &dyn Env) -> Result<String, CommandError> {
        if let Some(m) = &self.model {
            return Ok(m.clone());
        }
        // Liste rendue du plus récent au plus ancien.
        let list = self.wire.get(env, "/models?limit=100")?;
        let ids: Vec<&str> = list["data"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|m| m["id"].as_str())
            .collect();
        let id = ids
            .iter()
            .find(|id| id.contains(self.family))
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
            "model": self.resolve(env)?,
            "max_tokens": MAX_TOKENS,
            // Outils et consignes identiques d'un échange à l'autre : lus du cache.
            "cache_control": {"type": "ephemeral"},
            "system": self.system,
            "tools": self.tools,
            "messages": self.messages,
        });
        let mut msg = self.wire.post(env, "/messages", &body)?;
        let usage = usage(&msg["usage"]);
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
                return Ok(self.wire.clean(Reply {
                    text,
                    calls: Vec::new(),
                    usage,
                }))
            }
            Some("refusal") => return Err(failed("refused", "")),
            Some("max_tokens" | "model_context_window_exceeded") => {
                return Err(failed("too_long", ""))
            }
            other => {
                let detail = other.unwrap_or_default().to_owned();
                return Err(failed("provider", self.wire.scrub(detail)));
            }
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
        Ok(self.wire.clean(Reply { text, calls, usage }))
    }

    fn model(&self) -> Option<&str> {
        self.model.as_deref()
    }
}

/// Jetons annoncés ; la lecture et l'écriture du cache sont comptées à part par le service.
fn usage(value: &Value) -> Option<Usage> {
    let n = |k: &str| value[k].as_u64();
    let cache = n("cache_creation_input_tokens")
        .unwrap_or(0)
        .saturating_add(n("cache_read_input_tokens").unwrap_or(0));
    Some(Usage {
        input_tokens: n("input_tokens")?.saturating_add(cache),
        output_tokens: n("output_tokens")?,
    })
}
