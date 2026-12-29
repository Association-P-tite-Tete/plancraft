//! Échange HTTP avec un fournisseur (S14.25) : une adresse, sa clé, et rien d'autre. Commun aux
//! deux connecteurs, pour que la clé ne parte qu'à son hôte (REQ-06), qu'aucune redirection ne
//! soit suivie (REQ-09) et qu'aucune réponse ne la recopie (REQ-16).

use std::time::Duration;

use serde_json::Value;

use super::{failed, Reply};
use crate::project::{Env, HttpRequest};
use crate::CommandError;

/// En dessous, une clé n'est pas masquée : elle se confondrait avec le texte de la réponse.
const MIN_SECRET: usize = 6;
/// Seuil dans les paramètres d'un appel, qui iront dans le projet : une clé plus courte peut être un
/// mot du projet (« ollama », « secret »), que le masque abîmerait.
const MIN_SECRET_INPUT: usize = 16;
const MASK: &str = "•••";

#[derive(Clone)]
pub struct Wire {
    /// Adresse du service, sans `/` final.
    pub base: String,
    /// En-tête de la clé et sa valeur.
    pub auth: Option<(&'static str, String)>,
    /// Clé telle que saisie, à masquer dans ce qui revient.
    pub key: Option<String>,
    /// Autres en-têtes fixes du service.
    pub headers: Vec<(&'static str, String)>,
}

impl Wire {
    /// Clé en `Authorization: Bearer`, ou aucune.
    pub fn bearer(base: &str, key: Option<String>) -> Self {
        Self {
            base: base.to_owned(),
            auth: key
                .as_ref()
                .map(|k| ("authorization", format!("Bearer {k}"))),
            key,
            headers: Vec::new(),
        }
    }

    /// Texte montré à l'utilisateur ou gardé, sans la clé.
    pub fn scrub(&self, text: String) -> String {
        match &self.key {
            Some(k) if k.len() >= MIN_SECRET => text.replace(k.as_str(), MASK),
            _ => text,
        }
    }

    /// Réponse sans la clé : ni la question montrée ni une proposition gardée dans le projet ne
    /// la recopie. Les noms (modèles, outils) ne changent pas.
    pub fn clean(&self, mut reply: Reply) -> Reply {
        reply.text = self.scrub(reply.text);
        if self
            .key
            .as_ref()
            .is_some_and(|k| k.len() >= MIN_SECRET_INPUT)
        {
            for c in &mut reply.calls {
                c.input = self.scrub_value(c.input.take());
            }
        }
        reply
    }

    fn scrub_value(&self, value: Value) -> Value {
        match value {
            Value::String(s) => Value::String(self.scrub(s)),
            Value::Array(a) => a.into_iter().map(|v| self.scrub_value(v)).collect(),
            Value::Object(o) => o
                .into_iter()
                .map(|(k, v)| (k, self.scrub_value(v)))
                .collect(),
            other => other,
        }
    }

    pub fn post(&self, env: &dyn Env, path: &str, body: &Value) -> Result<Value, CommandError> {
        self.send(env, &format!("{}{path}", self.base), Some(body), None)
    }

    pub fn get(&self, env: &dyn Env, path: &str) -> Result<Value, CommandError> {
        self.send(env, &format!("{}{path}", self.base), None, None)
    }

    /// Requête à `url` ; rend toujours un objet JSON : page web, corps vide, texte ou liste sont
    /// une réponse inutilisable. `timeout` : délai court, sans nouvel essai (détection locale).
    pub fn send(
        &self,
        env: &dyn Env,
        url: &str,
        body: Option<&Value>,
        timeout: Option<Duration>,
    ) -> Result<Value, CommandError> {
        let mut headers = vec![("content-type", "application/json".to_owned())];
        headers.extend(self.headers.iter().cloned());
        headers.extend(self.auth.iter().cloned());
        let resp = env
            .http_send(&HttpRequest {
                url: url.to_owned(),
                headers,
                body: body.map(|b| b.to_string().into_bytes()),
                timeout,
            })
            .map_err(|e| failed("network", self.scrub(e.detail)))?;
        let value: Value = serde_json::from_slice(&resp.body).unwrap_or(Value::Null);
        if (200..300).contains(&resp.status) {
            return if value.is_object() {
                Ok(value)
            } else {
                Err(failed("provider", ""))
            };
        }
        let (code, message) = explain(&value);
        let reason = reason(resp.status, &code, &message);
        let detail = if message.is_empty() {
            format!("HTTP {}", resp.status)
        } else {
            format!("HTTP {} : {message}", resp.status)
        };
        Err(failed(reason, self.scrub(detail)))
    }
}

/// Code et message d'une erreur, aux formes rencontrées : `{error: {code, message}}`,
/// `{error: "…"}`, `[{error: …}]`, `{message}`, `{detail}`.
fn explain(value: &Value) -> (String, String) {
    let value = value.get(0).unwrap_or(value);
    let error = value.get("error").unwrap_or(value);
    let text = |v: &Value| match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    };
    let first = |keys: &[&str]| {
        keys.iter()
            .map(|k| text(&error[*k]))
            .find(|s| !s.is_empty())
            .unwrap_or_default()
    };
    let code = [text(&error["code"]), text(&error["type"])].join(" ");
    let message = match error {
        Value::String(s) => s.clone(),
        _ => first(&["message", "detail"]),
    };
    (code, message)
}

/// Cause stable d'un refus : le code du fournisseur d'abord, puis le statut.
fn reason(status: u16, code: &str, message: &str) -> &'static str {
    let code = code.to_lowercase();
    let message = message.to_lowercase();
    let any = |text: &str, words: &[&str]| words.iter().any(|w| text.contains(w));
    if status == 402
        || any(
            &code,
            &[
                "credit_balance",
                "spend_limit",
                "usage_limit",
                "insufficient_quota",
                "billing",
            ],
        )
        || any(&message, &["credit balance"])
    {
        "billing"
    } else if any(&code, &["context_length"])
        || any(
            &message,
            &[
                "context length",
                "context window",
                "maximum context",
                "context size",
                "prompt is too long",
            ],
        )
    {
        "context"
    } else if any(
        &message,
        &["does not support tools", "tool use is not supported"],
    ) {
        "model"
    } else if any(
        &message,
        &["api key not valid", "valid api key", "invalid api key"],
    ) {
        "auth"
    } else {
        match status {
            300..=399 => "network",
            401 | 403 => "auth",
            404 => "model",
            429 | 503 | 529 => "rate_limited",
            _ => "provider",
        }
    }
}
