//! Progression et annulation des commandes longues (S02.6).
//!
//! Le registre ne sait rien des tâches : celui qui lance une commande longue (serveur MCP, CLI,
//! interface) branche un [`Progress`] sur l'espace de travail ; la commande publie sa progression
//! par [`Workspace::progress`](crate::Workspace::progress), qui lui rend l'erreur `cancelled` dès
//! que l'arrêt est demandé (annulation coopérative). Une commande modifiante arrêtée ainsi laisse
//! le projet dans son état d'avant l'appel, comme toute commande qui échoue (S02.1/REQ-06).

/// Récepteur de la progression d'une commande longue.
pub trait Progress: Send + Sync {
    /// Progression `percent` (0 à 100) et clé de traduction du message de l'étape en cours.
    fn report(&self, percent: u8, message_key: &str);
    /// Vrai quand l'arrêt de la commande est demandé.
    fn is_cancelled(&self) -> bool {
        false
    }
}
