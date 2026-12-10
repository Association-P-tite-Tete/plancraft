//! Erreur structurée renvoyée par le registre et par les commandes (S02.1/REQ-10).

use serde::Serialize;
use serde_json::{Map, Value};

/// Codes d'erreur du registre lui-même. Les commandes déclarent les leurs (`Command::ERRORS`).
pub mod codes {
    pub const COMMAND_NOT_FOUND: &str = "command_not_found";
    pub const COMMAND_DUPLICATE: &str = "command_duplicate";
    pub const INVALID_COMMAND_NAME: &str = "invalid_command_name";
    pub const INVALID_INPUT: &str = "invalid_input";
    pub const INVALID_OUTPUT: &str = "invalid_output";
    /// Commande longue arrêtée à la demande (annulation coopérative, S02.6/REQ-06).
    pub const CANCELLED: &str = "cancelled";
}

/// Erreur d'une commande : un code stable pour les machines, une clé de traduction et ses
/// paramètres pour les personnes, et le chemin JSON (RFC 6901) du champ en cause, vide sinon.
///
/// Sérialisée en JSON plat `{code, message_key, params, path}`, identique pour l'interface,
/// la CLI et le serveur MCP.
#[derive(Debug, Clone, PartialEq, Serialize, thiserror::Error)]
#[error("{code} ({message_key}) {path}")]
pub struct CommandError {
    pub code: String,
    pub message_key: String,
    pub params: Map<String, Value>,
    pub path: String,
}

impl CommandError {
    /// Erreur de code `code`, de clé de traduction `error-<code>` (tirets à la place des `_`).
    pub fn new(code: &str) -> Self {
        Self {
            code: code.to_owned(),
            message_key: message_key(code),
            params: Map::new(),
            path: String::new(),
        }
    }

    /// Ajoute un paramètre du message (`{ $nom }` dans la traduction).
    pub fn param(mut self, name: &str, value: impl Into<Value>) -> Self {
        self.params.insert(name.to_owned(), value.into());
        self
    }

    /// Chemin JSON (pointeur RFC 6901, ex. `/walls/0/thickness`) du champ en cause.
    pub fn at(mut self, path: impl Into<String>) -> Self {
        self.path = path.into();
        self
    }

    /// Message pour une personne, dans la langue `lang` (repli sur le français).
    pub fn message(&self, lang: &str) -> String {
        crate::i18n::translate(lang, &self.message_key, &self.params)
    }
}

/// Clé de traduction d'un code d'erreur : `invalid_input` → `error-invalid-input`.
pub fn message_key(code: &str) -> String {
    format!("error-{}", code.replace('_', "-"))
}
