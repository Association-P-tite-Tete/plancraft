//! Journal des commandes (S14.1/REQ-04) : chaque commande exécutée par l'interface ou par
//! l'assistant connecté, avec son origine et son issue. Borné aux dernières entrées.

use serde::Serialize;

/// Entrées gardées au plus.
pub const LOG_MAX: usize = 10_000;

/// Origine d'une commande du journal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LogOrigin {
    Ui,
    Mcp,
}

/// Ligne du journal.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LogEntry {
    /// Numéro d'ordre depuis le lancement, à partir de 1.
    pub seq: u64,
    pub command: String,
    pub origin: LogOrigin,
    /// Code d'erreur ; absent si la commande a réussi.
    pub error: Option<String>,
}

/// Journal borné.
#[derive(Debug, Default)]
pub struct CommandLog {
    entries: std::collections::VecDeque<LogEntry>,
    next: u64,
}

impl CommandLog {
    pub fn push(&mut self, command: &str, origin: LogOrigin, error: Option<String>) {
        self.next += 1;
        if self.entries.len() == LOG_MAX {
            self.entries.pop_front();
        }
        self.entries.push_back(LogEntry {
            seq: self.next,
            command: command.to_owned(),
            origin,
            error,
        });
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Lignes `from..to` (bornées au journal), de la plus ancienne à la plus récente.
    pub fn rows(&self, from: usize, to: usize) -> Vec<LogEntry> {
        let to = to.min(self.entries.len());
        self.entries.range(from.min(to)..to).cloned().collect()
    }
}
