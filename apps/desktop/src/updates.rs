//! Mises à jour signées (S25.8) par l'extension de mise à jour de Tauri.
//!
//! L'extension n'est branchée que si la configuration porte une clé publique de mise à jour
//! (`plugins.updater.pubkey`, ajoutée par la CI quand le secret de signature existe) : sans
//! elle, `update.*` répondent `not_applicable` et rien n'est annoncé. L'extension vérifie la
//! signature minisign du paquet avec cette clé avant de l'installer (REQ-05).

use std::time::Duration;

use plancraft_commands::update::{Installed, Release, Updater, TIMEOUT_S};
use plancraft_commands::CommandError;
use plancraft_desktop::update::{notes_url, user_agent, ENDPOINT};
use tauri::{AppHandle, Runtime};
use tauri_plugin_updater::UpdaterExt;

/// La configuration porte une clé de mise à jour.
pub fn configured<R: tauri::Runtime>(ctx: &tauri::Context<R>) -> bool {
    ctx.config()
        .plugins
        .0
        .get("updater")
        .and_then(|u| u.get("pubkey"))
        .and_then(|k| k.as_str())
        .is_some_and(|k| !k.trim().is_empty())
}

/// [`Updater`] au-dessus de l'extension de Tauri.
pub struct TauriUpdater<R: Runtime> {
    app: AppHandle<R>,
}

impl<R: Runtime> TauriUpdater<R> {
    pub fn new(app: AppHandle<R>) -> Self {
        Self { app }
    }

    fn updater(&self) -> Result<tauri_plugin_updater::Updater, CommandError> {
        let ua = user_agent(
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH,
        );
        let endpoint = ENDPOINT.parse().map_err(|_| unreachable("endpoint"))?;
        self.app
            .updater_builder()
            // REQ-03 : adresse fixe, un seul en-tête propre (version, système, architecture).
            .endpoints(vec![endpoint])
            .and_then(|b| b.header("User-Agent", ua))
            .map(|b| b.timeout(Duration::from_secs(TIMEOUT_S)))
            .and_then(|b| b.build())
            .map_err(map_err)
    }

    fn found(&self) -> Result<Option<tauri_plugin_updater::Update>, CommandError> {
        tauri::async_runtime::block_on(self.updater()?.check()).map_err(map_err)
    }
}

fn unreachable(detail: &str) -> CommandError {
    CommandError::new("update_unreachable").param("detail", detail.to_owned())
}

/// Erreurs de l'extension vers les codes du contrat.
fn map_err(e: tauri_plugin_updater::Error) -> CommandError {
    use tauri_plugin_updater::Error as E;
    match e {
        E::Minisign(_) | E::SignatureUtf8(_) | E::Base64(_) => {
            CommandError::new("update_signature_invalid").param("detail", e.to_string())
        }
        other => unreachable(&other.to_string()),
    }
}

impl<R: Runtime> Updater for TauriUpdater<R> {
    fn check(&self) -> Result<Option<Release>, CommandError> {
        Ok(self.found()?.map(|u| Release {
            notes_url: notes_url(&u.version),
            version: u.version,
        }))
    }

    fn install(&self, version: &str) -> Result<Installed, CommandError> {
        let Some(update) = self.found()? else {
            return Err(CommandError::new("invalid_input")
                .param("field", "version")
                .at("/version"));
        };
        if update.version != version {
            return Err(CommandError::new("invalid_input")
                .param("field", "version")
                .at("/version"));
        }
        tauri::async_runtime::block_on(update.download_and_install(|_, _| {}, || {}))
            .map_err(map_err)?;
        Ok(Installed {
            installed: true,
            restart_required: true,
        })
    }
}
