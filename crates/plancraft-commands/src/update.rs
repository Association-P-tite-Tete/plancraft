//! Mises à jour de l'application de bureau (S25.8) : `update.check`, `update.install`.
//!
//! Ce module ne connaît pas l'installateur : l'hôte branche un [`Updater`]
//! ([`Workspace::set_updater`]). Sans lui (navigateur, copie construite sans clé de signature),
//! les deux commandes rendent `not_applicable` (REQ-10). La CLI branche [`ManifestUpdater`], qui
//! vérifie sans installer.
//!
//! Une requête porte la version, le système et l'architecture ([`user_agent`]), rien d'autre
//! (REQ-03) ; avec la préférence `updates.check` inactive, aucune n'est envoyée (REQ-02).

use std::time::Duration;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Example, Query, Registry, Session};

/// Un agent ne met pas à jour le poste : commandes de l'interface et de la CLI seulement.
pub const INTERFACE_ONLY: &[&str] = &["update.check", "update.install"];

/// Préférence qui autorise la recherche de mises à jour.
pub const PREFERENCE: &str = "updates.check";

/// Pages des versions publiées.
const RELEASES: &str = "https://github.com/Association-P-tite-Tete/plancraft/releases";

/// Début de l'adresse des paquets de `version` : rien d'autre n'est téléchargé, même si le manifeste
/// le demande.
pub fn package_prefix(version: &str) -> String {
    format!("{RELEASES}/download/v{version}/")
}

/// Manifeste de la dernière version publiée ; une version en brouillon n'y paraît pas.
/// Même adresse que `plugins.updater.endpoints` d'`apps/desktop/tauri.conf.json`.
pub const MANIFEST_URL: &str =
    "https://github.com/Association-P-tite-Tete/plancraft/releases/latest/download/latest.json";

/// Délai de la vérification (REQ-09).
pub const TIMEOUT: Duration = Duration::from_secs(10);

/// En-tête `User-Agent` des requêtes : version, système, architecture (REQ-03).
pub fn user_agent() -> String {
    format!(
        "PlanCraft/{} ({}; {})",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH
    )
}

/// Page des notes d'une version, déduite de son numéro : une adresse écrite dans le manifeste
/// n'est jamais ouverte.
pub fn notes_url(version: &str) -> String {
    format!("{RELEASES}/tag/v{version}")
}

/// Pourquoi `not_applicable` : choisit la phrase montrée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// Ni navigateur, ni copie sans clé de signature ne se met à jour seule.
    Host,
    /// Préférence `updates.check` inactive (REQ-02).
    Disabled,
    /// La version se télécharge à la main : paquet DEB, dossier protégé.
    Manual,
    /// Un export est en cours, que l'installation arrêterait.
    Busy,
}

/// Erreur `not_applicable`, avec sa raison.
pub fn not_applicable(reason: Reason) -> CommandError {
    CommandError::new("not_applicable").param(
        "reason",
        match reason {
            Reason::Host => "host",
            Reason::Disabled => "disabled",
            Reason::Manual => "manual",
            Reason::Busy => "busy",
        },
    )
}

/// Erreur `update_unreachable` ; `detail` est une donnée technique, pas montrée.
pub fn unreachable(detail: impl std::fmt::Display) -> CommandError {
    CommandError::new("update_unreachable").param("detail", detail.to_string())
}

/// Mise à jour mise en place par [`Updater::install`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Installed {
    /// La nouvelle version ne sert qu'au prochain démarrage.
    pub restart_required: bool,
}

/// Service de mise à jour de l'hôte.
pub trait Updater: Send + Sync {
    /// Version publiée plus récente que celle-ci, sinon `None`. Rend la main en [`TIMEOUT`].
    fn check(&self) -> Result<Option<String>, CommandError>;

    /// Télécharge `version`, contrôle sa signature, appelle `ready`, puis l'installe. `ready`
    /// refuse si le travail en cours serait perdu : il a pu changer pendant le téléchargement.
    fn install(
        &self,
        version: &str,
        ready: &dyn Fn() -> Result<(), CommandError>,
    ) -> Result<Installed, CommandError> {
        let _ = (version, ready);
        Err(not_applicable(Reason::Manual))
    }

    /// Cette copie sait s'installer elle-même ; sinon seules les notes sont proposées.
    fn can_install(&self) -> bool {
        false
    }

    /// L'installation arrête l'application sans rendre la main (Windows) : rien ne doit changer
    /// entre `ready` et cet arrêt.
    fn stops_application(&self) -> bool {
        false
    }
}

/// Aucun projet ouvert n'a de modification à enregistrer (REQ-07).
pub fn saved(ws: &Workspace) -> Result<(), CommandError> {
    match ws.docs.values().find(|d| d.save_state.modified()) {
        Some(d) => Err(CommandError::new("unsaved_changes").param("name", d.project.name.clone())),
        None => Ok(()),
    }
}

/// Service de mise à jour, si l'hôte en a un et si la préférence l'autorise.
fn updater(ws: &Workspace) -> Result<&dyn Updater, CommandError> {
    let updater = ws
        .updater()
        .ok_or_else(|| not_applicable(Reason::Host))?
        .as_ref();
    if crate::prefs::value(ws, PREFERENCE) != Value::Bool(true) {
        return Err(not_applicable(Reason::Disabled));
    }
    Ok(updater)
}

// --- update.check ----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CheckInput {}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct CheckOutput {
    /// Une version plus récente est publiée.
    pub available: bool,
    /// Son numéro.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// Page de ses notes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes_url: Option<String>,
}

/// `update.check` (REQ-01 à REQ-03, REQ-09, REQ-10).
pub struct UpdateCheck;
impl CommandInfo for UpdateCheck {
    type Input = CheckInput;
    type Output = CheckOutput;
    const NAME: &'static str = "update.check";
    const SUMMARY_KEY: &'static str = "update-check-summary";
    const ERRORS: &'static [&'static str] = &["update_unreachable", "not_applicable"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{}"#,
        output: r#"{"available": true, "version": "0.2.0", "notes_url": "https://github.com/Association-P-tite-Tete/plancraft/releases/tag/v0.2.0"}"#,
    }];
}

impl Query<Workspace> for UpdateCheck {
    fn run(&self, _: CheckInput, ws: &Workspace) -> Result<CheckOutput, CommandError> {
        let version = updater(ws)?.check()?;
        Ok(CheckOutput {
            available: version.is_some(),
            notes_url: version.as_deref().map(notes_url),
            version,
        })
    }
}

// --- update.install --------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct InstallInput {
    /// Version annoncée par `update.check` ; une autre n'est pas installée.
    pub version: String,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct InstallOutput {
    pub installed: bool,
    /// La nouvelle version ne sert qu'au prochain démarrage.
    pub restart_required: bool,
}

/// `update.install` (REQ-05 à REQ-07) : appelée après un clic de l'utilisateur seulement.
pub struct UpdateInstall;
impl CommandInfo for UpdateInstall {
    type Input = InstallInput;
    type Output = InstallOutput;
    const NAME: &'static str = "update.install";
    const SUMMARY_KEY: &'static str = "update-install-summary";
    const ERRORS: &'static [&'static str] = &[
        "update_signature_invalid",
        "unsaved_changes",
        "update_unreachable",
        "not_applicable",
    ];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"version": "0.2.0"}"#,
        output: r#"{"installed": true, "restart_required": true}"#,
    }];
}

impl Session<Workspace> for UpdateInstall {
    fn run(&self, input: InstallInput, ws: &mut Workspace) -> Result<InstallOutput, CommandError> {
        let updater = updater(ws)?;
        saved(ws)?;
        let done = updater.install(&input.version, &|| saved(ws))?;
        Ok(InstallOutput {
            installed: true,
            restart_required: done.restart_required,
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(UpdateCheck)?;
    reg.register_session(UpdateInstall)
}

// --- Vérification sans installateur (CLI) ----------------------------------------------------

/// Vérifie le manifeste publié, sans savoir installer : `plancraft-cli run update.check`.
#[cfg(not(target_arch = "wasm32"))]
pub struct ManifestUpdater;

#[cfg(not(target_arch = "wasm32"))]
impl Updater for ManifestUpdater {
    fn check(&self) -> Result<Option<String>, CommandError> {
        let bytes = crate::http::get_within(MANIFEST_URL, &user_agent(), TIMEOUT)
            .map_err(|e| unreachable(e.detail))?;
        newer(&bytes, env!("CARGO_PKG_VERSION"))
    }
}

/// Version du manifeste `bytes`, si elle est plus récente que `current`.
#[cfg(not(target_arch = "wasm32"))]
fn newer(bytes: &[u8], current: &str) -> Result<Option<String>, CommandError> {
    #[derive(Deserialize)]
    struct Manifest {
        version: String,
    }
    let manifest: Manifest = serde_json::from_slice(bytes).map_err(unreachable)?;
    let parse = |v: &str| semver::Version::parse(v.trim_start_matches('v')).map_err(unreachable);
    let version = parse(&manifest.version)?;
    Ok((version > parse(current)?).then(|| version.to_string()))
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn s25_8_adresse_des_paquets() {
        let packages = package_prefix("0.2.0");
        assert_eq!(
            packages,
            "https://github.com/Association-P-tite-Tete/plancraft/releases/download/v0.2.0/"
        );
        assert!(MANIFEST_URL.starts_with(RELEASES));
    }

    #[test]
    fn s25_8_version_du_manifeste() {
        let manifest = |v: &str| format!(r#"{{"version": "{v}", "platforms": {{}}}}"#);
        let newer = |v: &str| newer(manifest(v).as_bytes(), "0.9.0");
        assert_eq!(newer("0.10.0").unwrap().as_deref(), Some("0.10.0"));
        assert_eq!(newer("v1.0.0").unwrap().as_deref(), Some("1.0.0"));
        assert_eq!(newer("0.9.0").unwrap(), None);
        assert_eq!(newer("0.8.12").unwrap(), None);
        assert_eq!(newer("../x").unwrap_err().code, "update_unreachable");
        let page = super::newer(b"<html>", "0.9.0").unwrap_err();
        assert_eq!(page.code, "update_unreachable");
    }
}
