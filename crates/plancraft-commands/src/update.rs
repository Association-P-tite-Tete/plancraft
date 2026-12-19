//! Mises à jour de l'application (S25.8) : `update.check`, `update.install`.
//!
//! Le cœur ne sait ni télécharger ni installer : l'hôte qui le peut (l'application de bureau)
//! branche un [`Updater`] dans [`Workspace::updater`]. Sans lui (navigateur, CLI, serveur MCP),
//! les deux commandes répondent `not_applicable` (REQ-10). La vérification de la signature du
//! paquet est faite par l'[`Updater`] avant toute installation (REQ-05) ; l'installation n'a lieu
//! qu'à l'appel de `update.install`, c'est-à-dire après un clic de l'utilisateur (REQ-06), et
//! jamais avec un projet modifié non enregistré (REQ-07).
//!
//! Les deux commandes règlent le poste : elles ne sont pas offertes aux agents MCP
//! ([`crate::prefs::INTERFACE_ONLY`]).

use std::sync::Arc;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Query, Registry, Session};

/// Préférence qui autorise la vérification au démarrage (REQ-01, REQ-02).
pub const CHECK_PREFERENCE: &str = "updates.check";

/// Délai au-delà duquel une vérification est abandonnée (REQ-09).
pub const TIMEOUT_S: u64 = 10;

/// Version plus récente annoncée par le serveur de mise à jour.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Release {
    /// Version annoncée (`0.2.0`).
    pub version: String,
    /// Page des notes de la version.
    pub notes_url: String,
}

/// Résultat d'une installation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Installed {
    /// La nouvelle version est installée.
    pub installed: bool,
    /// Un redémarrage de l'application est nécessaire pour l'utiliser.
    pub restart_required: bool,
}

/// Vérification et installation, fournies par l'hôte. Les erreurs sont des [`CommandError`]
/// aux codes du contrat : `update_unreachable`, `update_signature_invalid`.
pub trait Updater: Send + Sync {
    /// Interroge le manifeste une fois ; `None` : rien de plus récent.
    fn check(&self) -> Result<Option<Release>, CommandError>;
    /// Télécharge `version`, vérifie sa signature puis l'installe.
    fn install(&self, version: &str) -> Result<Installed, CommandError>;
}

/// Hôte sans mises à jour (navigateur, CLI, MCP) ou sans clé de mise à jour configurée.
fn not_applicable() -> CommandError {
    CommandError::new("not_applicable")
}

fn updater(ws: &Workspace) -> Result<Arc<dyn Updater>, CommandError> {
    ws.updater.clone().ok_or_else(not_applicable)
}

/// La vérification au démarrage est autorisée par la préférence (active par défaut).
pub fn check_enabled(ws: &Workspace) -> bool {
    crate::prefs::value(ws, CHECK_PREFERENCE)
        .as_bool()
        .unwrap_or(true)
}

/// Vérification au démarrage (REQ-01, REQ-02, REQ-09) : une seule requête si la préférence
/// est active et que l'hôte sait vérifier ; toute erreur est tue (pas de message bloquant).
pub fn startup_check(ws: &Workspace) -> Option<Release> {
    if !check_enabled(ws) {
        return None;
    }
    ws.updater.as_ref()?.check().ok().flatten()
}

/// Documents ouverts modifiés depuis leur dernier enregistrement.
fn unsaved(ws: &Workspace) -> Vec<String> {
    ws.docs
        .iter()
        .filter(|(_, d)| d.save_state.modified())
        .map(|(id, _)| id.clone())
        .collect()
}

// --- update.check ----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CheckInput {}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct CheckOutput {
    /// Une version plus récente existe.
    pub available: bool,
    /// Version annoncée.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// Page des notes de la version annoncée.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes_url: Option<String>,
}

/// `update.check` : interroge le serveur de mise à jour, sans rien télécharger d'autre. Sans
/// exemple au catalogue : la réponse dépend de l'hôte (bureau avec clé de mise à jour).
pub struct UpdateCheck;
impl CommandInfo for UpdateCheck {
    type Input = CheckInput;
    type Output = CheckOutput;
    const NAME: &'static str = "update.check";
    const SUMMARY_KEY: &'static str = "update-check-summary";
    const ERRORS: &'static [&'static str] = &["update_unreachable", "not_applicable"];
}

impl Query<Workspace> for UpdateCheck {
    fn run(&self, _: CheckInput, ws: &Workspace) -> Result<CheckOutput, CommandError> {
        let found = updater(ws)?.check()?;
        Ok(CheckOutput {
            available: found.is_some(),
            version: found.as_ref().map(|r| r.version.clone()),
            notes_url: found.map(|r| r.notes_url),
        })
    }
}

// --- update.install --------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct InstallInput {
    /// Version à installer, telle qu'annoncée par `update.check`.
    pub version: String,
}

/// `update.install` (REQ-05 à REQ-07) : télécharge, vérifie la signature et installe. Remplace
/// l'application ; la version précédente reste réinstallable depuis la page des versions.
pub struct UpdateInstall;
impl CommandInfo for UpdateInstall {
    type Input = InstallInput;
    type Output = Installed;
    const NAME: &'static str = "update.install";
    const SUMMARY_KEY: &'static str = "update-install-summary";
    const ERRORS: &'static [&'static str] = &[
        "update_signature_invalid",
        "unsaved_changes",
        "update_unreachable",
        "not_applicable",
    ];
}

impl Session<Workspace> for UpdateInstall {
    fn run(&self, input: InstallInput, ws: &mut Workspace) -> Result<Installed, CommandError> {
        let u = updater(ws)?;
        let docs = unsaved(ws);
        if !docs.is_empty() {
            return Err(CommandError::new("unsaved_changes").param("docs", docs.join(", ")));
        }
        u.install(input.version.trim())
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(UpdateCheck)?;
    reg.register_session(UpdateInstall)
}
