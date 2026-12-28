//! Mises à jour de l'application (S25.8) : recherche au démarrage ou depuis le menu Aide, bandeau
//! du bas de la fenêtre, installation au clic. `update.check` et `update.install` tournent hors du
//! fil de l'interface, sur une copie de l'espace de travail : un réseau lent ne bloque rien
//! (REQ-09).

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, MutexGuard};

use plancraft_commands::update::{saved, Installed, Updater};
use plancraft_commands::{i18n, CommandError, Origin, Workspace};
use serde::Serialize;
use serde_json::{json, Value};

use crate::{Desktop, UiError};

/// Hauteur du bandeau, en pixels logiques au texte normal ; `UpdateBand.svelte` a la même.
pub const BAND_HEIGHT: f64 = 40.0;

/// Ce que dit le bandeau.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NoticeState {
    /// Recherche demandée par le menu, en cours.
    Checking,
    /// Recherche demandée par le menu : aucune version plus récente.
    UpToDate,
    /// Recherche demandée par le menu : échec, raison dans `error`.
    Failed,
    /// Une version plus récente est publiée ; `error` après une installation refusée.
    Available,
    Installing,
    /// Installée, elle servira au prochain démarrage.
    Restart,
}

/// Bandeau de mise à jour.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Notice {
    pub state: NoticeState,
    pub version: Option<String>,
    pub notes_url: Option<String>,
    /// Cette copie sait s'installer elle-même : bouton Installer.
    pub can_install: bool,
    /// Message traduit.
    pub error: Option<String>,
}

impl Notice {
    fn new(state: NoticeState) -> Self {
        Self {
            state,
            version: None,
            notes_url: None,
            can_install: false,
            error: None,
        }
    }
}

/// Bandeau partagé avec le fil de la recherche ou de l'installation.
#[derive(Default)]
pub struct UpdateJob {
    notice: Mutex<Option<Notice>>,
    /// Recherche ou installation en cours : une seule à la fois.
    busy: Mutex<bool>,
}

impl UpdateJob {
    fn notice(&self) -> MutexGuard<'_, Option<Notice>> {
        self.notice.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn busy(&self) -> MutexGuard<'_, bool> {
        self.busy.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Service de l'hôte qui, avant d'installer, relit aussi l'espace de travail vivant : la commande
/// tourne sur une copie, faite avant le téléchargement (REQ-07).
struct Live {
    inner: Arc<dyn Updater>,
    workspace: Arc<Mutex<Workspace>>,
}

impl Updater for Live {
    fn check(&self) -> Result<Option<String>, CommandError> {
        self.inner.check()
    }

    fn install(
        &self,
        version: &str,
        ready: &dyn Fn() -> Result<(), CommandError>,
    ) -> Result<Installed, CommandError> {
        self.inner.install(version, &|| {
            ready()?;
            saved(&self.workspace.lock().unwrap_or_else(|e| e.into_inner()))
        })
    }

    fn can_install(&self) -> bool {
        self.inner.can_install()
    }
}

impl Desktop {
    /// Branche le service de mise à jour de l'hôte ; sans lui, rien n'est cherché ni proposé.
    pub fn set_updater(&mut self, updater: Arc<dyn Updater>) {
        let live = Live {
            inner: updater,
            workspace: self.workspace.clone(),
        };
        self.ws().set_updater(Some(Arc::new(live)));
    }

    /// Bandeau à montrer.
    pub fn update_notice(&self) -> Option<Notice> {
        self.update.notice().clone()
    }

    /// Hauteur du bandeau, 0 sans lui.
    pub fn update_height(&self) -> f64 {
        self.update.notice().as_ref().map_or(0.0, |_| BAND_HEIGHT)
    }

    /// Lance `command` dans son fil ; `done` rend le bandeau qui remplace celui du moment.
    fn update_run(
        &mut self,
        command: &'static str,
        input: Value,
        done: impl FnOnce(Result<Value, String>, Option<Notice>) -> Option<Notice> + Send + 'static,
    ) {
        let job = self.update.clone();
        *job.busy() = true;
        let (registry, generation) = (self.registry.clone(), self.generation.clone());
        let (lang, mut ws) = (self.lang.clone(), self.ws().clone());
        let run = move || {
            let result = registry
                .execute_from(command, input, &mut ws, Origin::Ui)
                .map(|o| o.output)
                .map_err(|e| i18n::translate(&lang, &e.message_key, &e.params));
            {
                let mut notice = job.notice();
                *notice = done(result, notice.take());
            }
            *job.busy() = false;
            generation.fetch_add(1, Ordering::SeqCst);
        };
        #[cfg(not(target_arch = "wasm32"))]
        std::thread::spawn(run);
        #[cfg(target_arch = "wasm32")]
        run();
    }

    /// Cherche une version plus récente par `update.check`. Au démarrage (`manual` faux), seule
    /// une version trouvée se montre (REQ-09) ; depuis le menu, la réponse se montre toujours.
    pub fn update_check(&mut self, manual: bool) {
        // Version déjà installée : il ne reste qu'à redémarrer.
        if matches!(&*self.update.notice(), Some(n) if n.state == NoticeState::Restart) {
            return;
        }
        if *self.update.busy() {
            // Menu cliqué pendant la recherche du démarrage : sa réponse se montrera.
            if manual && self.update.notice().is_none() {
                *self.update.notice() = Some(Notice::new(NoticeState::Checking));
            }
            return;
        }
        if manual {
            *self.update.notice() = Some(Notice::new(NoticeState::Checking));
        }
        let can_install = self.ws().updater().is_some_and(|u| u.can_install());
        self.update_run("update.check", json!({}), move |r, shown| match r {
            Ok(out) if out["available"] == true => Some(Notice {
                version: out["version"].as_str().map(str::to_owned),
                notes_url: out["notes_url"].as_str().map(str::to_owned),
                can_install,
                ..Notice::new(NoticeState::Available)
            }),
            // Personne n'a rien demandé : rien à dire.
            _ if shown.is_none() => None,
            Ok(_) => Some(Notice::new(NoticeState::UpToDate)),
            Err(e) => Some(Notice {
                error: Some(e),
                ..Notice::new(NoticeState::Failed)
            }),
        });
    }

    /// Clic sur Installer (REQ-06) : installe la version annoncée par `update.install`. Un refus
    /// laisse la version proposée, avec la raison.
    pub fn update_install(&mut self) -> Result<(), UiError> {
        let offered = match self.update_notice() {
            Some(n) if n.state == NoticeState::Available && n.can_install => n,
            _ => return Ok(()),
        };
        if *self.update.busy() {
            return Ok(());
        }
        // Date d'ensoleillement encore en réglage : elle compte dans le projet à enregistrer.
        self.settle_sun()?;
        *self.update.notice() = Some(Notice {
            state: NoticeState::Installing,
            error: None,
            ..offered.clone()
        });
        let input = json!({ "version": offered.version });
        self.update_run("update.install", input, move |r, _| {
            Some(match r {
                Ok(_) => Notice {
                    state: NoticeState::Restart,
                    error: None,
                    ..offered
                },
                Err(e) => Notice {
                    error: Some(e),
                    ..offered
                },
            })
        });
        Ok(())
    }

    /// Plus tard : le bandeau se ferme jusqu'au prochain démarrage ou à la prochaine recherche.
    /// Pendant un travail, il reste.
    pub fn update_later(&mut self) {
        if !*self.update.busy() {
            *self.update.notice() = None;
        }
    }

    /// Attend la fin de la recherche ou de l'installation en cours (essais).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn update_wait(&self, timeout_ms: u64) -> Option<Notice> {
        let start = std::time::Instant::now();
        while *self.update.busy() && (start.elapsed().as_millis() as u64) < timeout_ms {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        self.update_notice()
    }
}
