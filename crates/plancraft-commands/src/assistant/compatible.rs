//! Connecteur commun (S14.25) des services compatibles : `POST /responses` et
//! `POST /chat/completions`, avec appels d'outils.
//!
//! Comme pour Anthropic, chaque réponse repart telle quelle : éléments de raisonnement et
//! signatures compris, sans quoi le service refuse la suite.

use std::collections::BTreeMap;
use std::time::Duration;

use serde_json::{json, Value};

use super::catalogue::{Format, Info, ProviderKind};
use super::wire::Wire;
use super::{
    failed, AssistantProvider, Brief, Conversation, LocalModel, ProviderId, Reply, ToolCall,
    ToolResult, Usage, AUTO_MODEL,
};
use crate::project::Env;
use crate::CommandError;

/// Longueur maximale d'une réponse, raisonnement compris, en jetons (`responses`).
const MAX_TOKENS: u32 = 16_000;
/// Délai d'une question à un logiciel de l'ordinateur : il répond tout de suite ou il est fermé.
const LOCAL_TIMEOUT: Duration = Duration::from_millis(1500);
/// Modèles locaux interrogés un par un, au plus.
const MAX_LOCAL: usize = 30;
/// Modèles annoncés par un service mais inutilisables pour une conversation.
const NOT_CHAT: &[&str] = &[
    "embed",
    "image",
    "audio",
    "realtime",
    "transcribe",
    "tts",
    "whisper",
    "moderation",
    "ocr",
    "speech",
    "imagen",
    "veo",
    "live",
    "search",
    "turbo-instruct",
];

pub struct Compatible {
    pub info: &'static Info,
    pub wire: Wire,
    pub model: String,
}

impl AssistantProvider for Compatible {
    fn start(&self, brief: Brief) -> Box<dyn Conversation> {
        let tools = brief
            .tools
            .iter()
            .map(|t| {
                let mut f = json!({
                    "name": t.name,
                    "description": t.description,
                    "parameters": t.input_schema,
                });
                match self.info.format {
                    Format::Responses => {
                        f["type"] = json!("function");
                        // Entrées de commandes libres : le mode strict les refuserait.
                        f["strict"] = json!(false);
                        f
                    }
                    _ => json!({"type": "function", "function": f}),
                }
            })
            .collect();
        let user = json!({"role": "user", "content": brief.text});
        let messages = match self.info.format {
            Format::Responses => vec![user],
            _ => vec![json!({"role": "system", "content": brief.system}), user],
        };
        Box::new(Talk {
            info: self.info,
            wire: self.wire.clone(),
            asked: self.model.clone(),
            model: None,
            system: brief.system,
            tools,
            messages,
            names: BTreeMap::new(),
        })
    }
}

struct Talk {
    info: &'static Info,
    wire: Wire,
    /// Modèle demandé, `auto` compris.
    asked: String,
    /// Modèle retenu au premier échange.
    model: Option<String>,
    system: String,
    tools: Value,
    messages: Vec<Value>,
    /// Outil de chaque appel, demandé avec le résultat par certains services.
    names: BTreeMap<String, String>,
}

/// Nom d'un modèle sans le préfixe qu'ajoute la liste de Google.
fn bare(id: &str) -> &str {
    id.strip_prefix("models/").unwrap_or(id)
}

/// Modèle automatique (REQ-13) : le premier conseillé que le service annonce, sinon le premier
/// de conversation qui ne se dit pas incapable d'outils.
fn pick(info: &Info, list: &Value) -> Option<String> {
    let usable: Vec<&str> = list["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|m| m["capabilities"]["function_calling"] != json!(false))
        .filter_map(|m| m["id"].as_str().map(bare))
        .filter(|id| {
            let id = id.to_lowercase();
            id.starts_with(&info.family) && !NOT_CHAT.iter().any(|w| id.contains(w))
        })
        .collect();
    info.recommended
        .iter()
        .find(|r| usable.contains(&r.as_str()))
        .cloned()
        .or_else(|| usable.first().map(|s| (*s).to_owned()))
}

/// Modèles installés (REQ-03) : `None` si le logiciel n'est pas ouvert. Les modèles qu'il
/// exécuterait sur un serveur distant sont écartés : rien ne doit quitter l'ordinateur (REQ-04).
pub fn local_models(env: &dyn Env, info: &Info) -> Option<Vec<LocalModel>> {
    let root = info.base_url.strip_suffix("/v1")?;
    let wire = Wire::bearer(root, None);
    let ask = |path: &str, body: Option<&Value>| {
        wire.send(env, &format!("{root}{path}"), body, Some(LOCAL_TIMEOUT))
            .ok()
    };
    if info.id == ProviderId::Ollama {
        let list = ask("/api/tags", None)?;
        let present = |v: &Value| v.as_str().is_some_and(|s| !s.is_empty());
        let models = list["models"].as_array()?;
        return Some(
            models
                .iter()
                .filter(|m| !present(&m["remote_host"]) && !present(&m["remote_model"]))
                .take(MAX_LOCAL)
                .filter_map(|m| {
                    let id = m["name"].as_str()?;
                    let details = ask("/api/show", Some(&json!({ "model": id })));
                    let can: Option<Vec<&str>> = details
                        .as_ref()
                        .and_then(|d| d["capabilities"].as_array())
                        .map(|c| c.iter().filter_map(Value::as_str).collect());
                    if can.as_ref().is_some_and(|c| !c.contains(&"completion")) {
                        return None;
                    }
                    Some(LocalModel {
                        id: id.to_owned(),
                        tools: can.map(|c| c.contains(&"tools")),
                        size_bytes: m["size"].as_u64(),
                    })
                })
                .collect(),
        );
    }
    let list = ask("/api/v1/models", None)?;
    Some(
        list["models"]
            .as_array()?
            .iter()
            .filter(|m| m["type"] == "llm")
            .filter_map(|m| {
                Some(LocalModel {
                    id: m["key"].as_str()?.to_owned(),
                    tools: m["capabilities"]["trained_for_tool_use"].as_bool(),
                    size_bytes: m["size_bytes"].as_u64(),
                })
            })
            .collect(),
    )
}

/// `nom` et `nom:latest` désignent le même modèle.
fn same(a: &str, b: &str) -> bool {
    a.trim_end_matches(":latest") == b.trim_end_matches(":latest")
}

impl Talk {
    fn resolve(&mut self, env: &dyn Env) -> Result<String, CommandError> {
        if let Some(m) = &self.model {
            return Ok(m.clone());
        }
        let auto = self.asked == AUTO_MODEL;
        let id = if self.info.kind == ProviderKind::Local {
            let models = local_models(env, self.info)
                .ok_or_else(|| failed("network", self.info.name.as_str()))?;
            models
                .iter()
                .find(|m| {
                    if auto {
                        m.tools != Some(false)
                    } else {
                        same(&m.id, &self.asked)
                    }
                })
                .map(|m| m.id.clone())
                .ok_or_else(|| failed("model", if auto { "" } else { self.asked.as_str() }))?
        } else if auto {
            let list = self.wire.get(env, "/models").map_err(|e| {
                // Pas de liste à cette adresse : c'est l'adresse qui est en cause.
                match e.params.get("reason").and_then(Value::as_str) {
                    Some("model") => failed("network", "HTTP 404"),
                    _ => e,
                }
            })?;
            pick(self.info, &list).ok_or_else(|| failed("model", ""))?
        } else {
            self.asked.clone()
        };
        self.model = Some(id.clone());
        Ok(id)
    }

    fn call(&mut self, id: &str, name: &Value, arguments: &Value) -> ToolCall {
        let name = name.as_str().unwrap_or_default().to_owned();
        self.names.insert(id.to_owned(), name.clone());
        // Texte JSON, objet déjà lu, ou texte malformé d'un petit modèle : ce dernier devient
        // `null`, l'outil répond par une erreur que le modèle corrige.
        let input = match arguments {
            Value::String(s) if s.trim().is_empty() => json!({}),
            Value::String(s) => serde_json::from_str(s).unwrap_or(Value::Null),
            other => other.clone(),
        };
        ToolCall {
            id: id.to_owned(),
            name,
            input,
        }
    }

    fn responses(&mut self, env: &dyn Env, model: String) -> Result<Reply, CommandError> {
        let mut msg = self.wire.post(
            env,
            "/responses",
            &json!({
                "model": model,
                "instructions": self.system,
                "input": self.messages,
                "tools": self.tools,
                "max_output_tokens": MAX_TOKENS,
                // Rien n'est gardé chez le fournisseur pour la suite : l'historique repart d'ici.
                "store": false,
            }),
        )?;
        let usage = usage(&msg["usage"], "input_tokens", "output_tokens");
        match msg["status"].as_str() {
            Some("completed") => {}
            Some("incomplete") => {
                let why = msg["incomplete_details"]["reason"].as_str();
                return Err(failed(
                    if why == Some("content_filter") {
                        "refused"
                    } else {
                        "too_long"
                    },
                    "",
                ));
            }
            _ => {
                let detail = msg["error"]["message"].as_str().unwrap_or_default();
                return Err(failed("provider", self.wire.scrub(detail.to_owned())));
            }
        }
        let Value::Array(items) = msg["output"].take() else {
            return Err(failed("provider", ""));
        };
        let (mut text, mut calls) = (Vec::new(), Vec::new());
        for item in &items {
            match item["type"].as_str() {
                Some("function_call") => {
                    let id = item["call_id"].as_str().unwrap_or_default().to_owned();
                    calls.push(self.call(&id, &item["name"], &item["arguments"]));
                }
                Some("message") => {
                    for part in item["content"].as_array().into_iter().flatten() {
                        if let Some(t) = part["text"].as_str().or(part["refusal"].as_str()) {
                            text.push(t.to_owned());
                        }
                    }
                }
                _ => {}
            }
        }
        self.messages.extend(items);
        Ok(Reply {
            text: text.join("\n"),
            calls,
            usage,
        })
    }

    fn chat(&mut self, env: &dyn Env, model: String) -> Result<Reply, CommandError> {
        let mut out = self.wire.post(
            env,
            "/chat/completions",
            &json!({"model": model, "messages": self.messages, "tools": self.tools}),
        )?;
        let usage = usage(&out["usage"], "prompt_tokens", "completion_tokens");
        // Lu sans supposer la forme : un service saisi peut répondre n'importe quoi.
        let Some(choice) = out.pointer_mut("/choices/0") else {
            let detail = out["error"]["message"].as_str().unwrap_or_default();
            return Err(failed("provider", self.wire.scrub(detail.to_owned())));
        };
        match choice.get("finish_reason").and_then(Value::as_str) {
            Some("length" | "model_length") => return Err(failed("too_long", "")),
            Some("content_filter") => return Err(failed("refused", "")),
            Some("error") => return Err(failed("provider", "")),
            _ => {}
        }
        let Some(mut message) = choice
            .get_mut("message")
            .map(Value::take)
            .filter(Value::is_object)
        else {
            return Err(failed("provider", ""));
        };
        let text = plain(&message["content"]);
        let mut calls = Vec::new();
        let turn = self.messages.len();
        let list = message.get_mut("tool_calls").and_then(Value::as_array_mut);
        for (i, c) in list.into_iter().flatten().enumerate() {
            if !c.is_object() {
                return Err(failed("provider", ""));
            }
            // Appel sans identifiant : on lui en donne un, le même des deux côtés.
            if c["id"].as_str().unwrap_or_default().is_empty() {
                c["id"] = json!(format!("call_{turn}_{i}"));
            }
            let id = c["id"].as_str().unwrap_or_default().to_owned();
            calls.push(self.call(&id, &c["function"]["name"], &c["function"]["arguments"]));
        }
        self.messages.push(message);
        Ok(Reply { text, calls, usage })
    }
}

/// Texte d'un message : chaîne ou morceaux, sans la réflexion qu'un modèle local y laisse.
fn plain(content: &Value) -> String {
    let text = match content {
        Value::String(s) => s.clone(),
        Value::Array(parts) => parts
            .iter()
            .filter_map(|p| p["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    };
    match text.rsplit_once("</think>") {
        Some((_, answer)) => answer.to_owned(),
        None => text,
    }
}

fn usage(value: &Value, input: &str, output: &str) -> Option<Usage> {
    Some(Usage {
        input_tokens: value[input].as_u64()?,
        output_tokens: value[output].as_u64()?,
    })
}

impl Conversation for Talk {
    fn next(&mut self, env: &dyn Env, results: Vec<ToolResult>) -> Result<Reply, CommandError> {
        for r in results {
            let message = match self.info.format {
                Format::Responses => json!({
                    "type": "function_call_output",
                    "call_id": r.id,
                    "output": r.content,
                }),
                _ => json!({
                    "role": "tool",
                    "tool_call_id": r.id,
                    "name": self.names.get(&r.id),
                    "content": r.content,
                }),
            };
            self.messages.push(message);
        }
        let model = self.resolve(env)?;
        let reply = match self.info.format {
            Format::Responses => self.responses(env, model),
            _ => self.chat(env, model),
        }?;
        Ok(self.wire.clean(reply))
    }

    fn model(&self) -> Option<&str> {
        self.model.as_deref()
    }

    /// Mémoire de travail du modèle chargé, que seuls les logiciels locaux annoncent.
    fn context(&self, env: &dyn Env) -> Option<u64> {
        let model = self.model.as_deref()?;
        let root = self.info.base_url.strip_suffix("/v1")?;
        let ask = |path: &str| {
            self.wire
                .send(env, &format!("{root}{path}"), None, Some(LOCAL_TIMEOUT))
                .ok()
        };
        match self.info.id {
            ProviderId::Ollama => ask("/api/ps")?["models"]
                .as_array()?
                .iter()
                .find(|m| m["name"].as_str().is_some_and(|n| same(n, model)))?["context_length"]
                .as_u64(),
            ProviderId::LmStudio => ask("/api/v1/models")?["models"]
                .as_array()?
                .iter()
                .find(|m| m["key"] == model)?["loaded_instances"][0]["config"]["context_length"]
                .as_u64(),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::catalogue::info;
    use super::*;

    #[test]
    fn req13_modele_conseille() {
        let list = |ids: &[&str]| json!({"data": ids.iter().map(|i| json!({"id": i})).collect::<Vec<_>>()});
        let openai = info(ProviderId::OpenAi);
        let all = [
            "text-embedding-4",
            "gpt-image-3",
            "gpt-6-luna",
            "gpt-6.2-sol",
        ];
        assert_eq!(pick(openai, &list(&all)).as_deref(), Some("gpt-6.2-sol"));
        assert_eq!(
            pick(openai, &list(&all[..3])).as_deref(),
            Some("gpt-6-luna")
        );
        assert_eq!(pick(openai, &list(&all[..2])), None);
        let google = info(ProviderId::Google);
        assert_eq!(
            pick(
                google,
                &list(&["models/gemini-4-carbon", "models/gemini-4-hydrogen"])
            )
            .as_deref(),
            Some("gemini-4-hydrogen")
        );
        let mistral = json!({"data": [
            {"id": "sans-outil", "capabilities": {"function_calling": false}},
            {"id": "avec-outil", "capabilities": {"function_calling": true}},
        ]});
        assert_eq!(
            pick(info(ProviderId::Mistral), &mistral).as_deref(),
            Some("avec-outil")
        );
        // Adresse saisie : « instruct » y désigne des modèles de conversation.
        assert_eq!(
            pick(
                info(ProviderId::Custom),
                &list(&["nomic-embed", "Exemple-70B-Instruct"])
            )
            .as_deref(),
            Some("Exemple-70B-Instruct")
        );
    }

    #[test]
    fn texte_sans_reflexion() {
        assert_eq!(plain(&json!("<think>a</think>Où ?")), "Où ?");
        assert_eq!(
            plain(&json!([{"type": "thinking"}, {"type": "text", "text": "Où ?"}])),
            "Où ?"
        );
    }
}
