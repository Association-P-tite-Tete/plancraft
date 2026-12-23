//! Lecture longue demandée par un panneau (S11.10) : aperçu ou PDF de la brochure. Elle tourne
//! sur une copie de l'espace de travail, hors du fil de l'interface, avec progression et
//! annulation, comme un export (S24.16). Garde aussi les réglages d'un panneau par projet.

use std::sync::atomic::Ordering;
use std::sync::Arc;

use plancraft_commands::{Origin, Progress};
use serde_json::{json, Value};

use crate::export::{translated, ExportState, ExportStatus};
use crate::log::LogOrigin;
use crate::{Desktop, UiError};

/// Dossier des réglages des panneaux, dans le stockage de l'application.
const MEMORY_DIR: &str = "panels";

impl Desktop {
    /// Lance `command`, une lecture du registre ; l'état se lit par [`Desktop::task_status`].
    pub fn task_start(&mut self, command: &str, mut args: Value) -> Result<ExportStatus, UiError> {
        let doc = self.doc_or_err()?;
        if self.writes(command) || self.registry.input_schema(command).is_err() {
            return Err(self.ui_error(
                "command_not_found",
                "error-command-not-found",
                json!({ "name": command }),
            ));
        }
        if self.task.status().state == ExportState::Running {
            return Err(self.ui_error("export_running", "export-dialog-running", json!({})));
        }
        args["doc"] = json!(doc);
        let job = self.task.clone();
        job.begin(
            &self.lang,
            ExportStatus {
                state: ExportState::Running,
                path: args["path"].as_str().map(str::to_owned),
                cancellable: true,
                ..Default::default()
            },
        );
        let mut ws = self.ws().clone();
        ws.set_progress(Some(job.clone() as Arc<dyn Progress>));
        let registry = self.registry.clone();
        let log = self.log.clone();
        let lang = self.lang.clone();
        let command = command.to_owned();
        let run = move || {
            let result = registry
                .execute_from(&command, args, &mut ws, Origin::Ui)
                .map(|o| o.output);
            log.lock().unwrap_or_else(|e| e.into_inner()).push(
                &command,
                LogOrigin::Ui,
                result.as_ref().err().map(|e| e.code.clone()),
            );
            let mut s = job.status();
            s.cancellable = false;
            match result {
                Ok(out) => {
                    s.state = ExportState::Done;
                    s.percent = 100;
                    s.output = out;
                }
                Err(e) => {
                    s.state = if e.code == plancraft_commands::codes::CANCELLED {
                        ExportState::Cancelled
                    } else {
                        ExportState::Failed
                    };
                    s.error = Some(translated(&lang, &e));
                }
            }
        };
        #[cfg(not(target_arch = "wasm32"))]
        std::thread::spawn(run);
        #[cfg(target_arch = "wasm32")]
        run();
        Ok(self.task_status())
    }

    /// État de la lecture en cours ou de la dernière.
    pub fn task_status(&self) -> ExportStatus {
        self.task.status().clone()
    }

    /// Demande l'arrêt de la lecture en cours.
    pub fn task_cancel(&self) {
        if self.task.status().state == ExportState::Running {
            self.task.cancel.store(true, Ordering::SeqCst);
        }
    }

    fn panel_key(&self, panel: &str) -> Option<String> {
        let ok = !panel.is_empty()
            && panel
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b == b'_' || b == b'-');
        ok.then(|| self.project_id())
            .flatten()
            .map(|id| format!("{MEMORY_DIR}/{panel}-{id}.json"))
    }

    /// Réglages gardés par le panneau `panel` pour ce projet ; `null` : aucun.
    pub fn panel_memory(&self, panel: &str) -> Value {
        self.panel_key(panel)
            .and_then(|k| self.env.data_read(&k).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    /// Garde les réglages du panneau `panel` pour ce projet.
    pub fn set_panel_memory(&self, panel: &str, value: &Value) {
        if let (Some(k), Ok(bytes)) = (self.panel_key(panel), serde_json::to_vec_pretty(value)) {
            let _ = self.env.data_write(&k, &bytes);
        }
    }
}
