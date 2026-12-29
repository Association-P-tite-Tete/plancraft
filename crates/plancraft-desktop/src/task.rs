//! Tâche longue d'un panneau (S24.15/REQ-02, REQ-11). Aucune commande nouvelle (INV-1) : la
//! commande du registre tourne sur une copie de l'espace de travail, hors du fil de l'interface,
//! avec progression et annulation (S02.6). Une lecture rend sa sortie ; une modification est
//! refaite sur le projet ouvert avec l'entrée enregistrée par l'historique : rien n'est relu en
//! ligne une seconde fois et l'annulation (Ctrl+Z) marche comme pour toute commande.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use plancraft_commands::codes::INVALID_OUTPUT;
use plancraft_commands::{i18n, CommandError, Origin, Progress, Registry, Workspace};
use plancraft_model::write_archive;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

pub use crate::export::ExportState as TaskState;
use crate::{Desktop, UiError};

/// Avancement de la tâche en cours ou de la dernière tâche.
#[derive(Debug, Clone, PartialEq, Serialize, Default)]
pub struct TaskStatus {
    pub state: TaskState,
    pub command: Option<String>,
    pub percent: u8,
    /// Étape traduite.
    pub message: String,
    /// Sortie de la commande, une fois la tâche réussie.
    pub output: Value,
    /// Erreur traduite ; `cancelled` après une annulation.
    pub error: Option<UiError>,
    /// Cause stable de l'échec (`params.reason`), quand la commande en donne une.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// La tâche a modifié le projet ouvert : la vue et les panneaux sont à rafraîchir.
    pub applied: bool,
}

/// Résultat d'une commande exécutée sur la copie.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TaskResult {
    pub output: Value,
    /// Entrée enregistrée par l'historique, à refaire sur le projet ouvert ; `null` pour une
    /// lecture.
    #[serde(default)]
    pub replay: Option<Value>,
}

/// Tâche confiée à une autre instance du cœur : une page n'a qu'un fil (S14.22/REQ-11).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DetachedTask {
    pub command: String,
    pub input: Value,
    /// Projet au format `.plancraft`, sans historique ; `None` si la commande n'en lit pas.
    #[serde(skip)]
    pub project: Option<Vec<u8>>,
}

/// Tâche lancée : progression publiée, jeton d'annulation, résultat en attente.
#[derive(Default)]
pub struct TaskJob {
    status: Mutex<TaskStatus>,
    cancel: AtomicBool,
    lang: String,
    /// Document visé, repris au moment de refaire la modification.
    doc: Option<String>,
    done: Mutex<Option<Result<TaskResult, CommandError>>>,
}

impl TaskJob {
    fn status(&self) -> std::sync::MutexGuard<'_, TaskStatus> {
        self.status.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Progress for TaskJob {
    fn report(&self, percent: u8, message_key: &str) {
        let mut s = self.status();
        if s.state == TaskState::Running {
            s.percent = percent;
            s.message = i18n::translate(&self.lang, message_key, &Map::new());
        }
    }

    fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }
}

/// Exécute la commande sur la copie `ws` ; rend sa sortie et l'entrée à refaire.
fn run_on_copy(
    registry: &Registry<Workspace>,
    command: &str,
    input: Value,
    writes: bool,
    ws: &mut Workspace,
) -> Result<TaskResult, CommandError> {
    let doc = input["doc"].as_str().map(str::to_owned);
    let output = registry
        .execute_from(command, input, ws, Origin::Ui)?
        .output;
    let replay = match (writes, doc) {
        (true, Some(doc)) => ws
            .doc(&doc)?
            .history
            .ops(ws.env())?
            .pop()
            .filter(|op| op.command == command)
            .map(|op| op.input),
        _ => None,
    };
    Ok(TaskResult { output, replay })
}

impl Desktop {
    /// Contrôle la demande et marque la tâche en cours. Seules les lectures et les modifications
    /// du projet peuvent être des tâches : l'effet d'une commande de session resterait sur la
    /// copie.
    fn task_begin(&mut self, command: &str, args: Value) -> Result<Value, UiError> {
        if self.task.status().state == TaskState::Running {
            return Err(self.ui_error("task_running", "task-running", json!({})));
        }
        let kind = self.kinds.get(command).map(String::as_str);
        if !matches!(kind, Some("read" | "write")) {
            return Err(self.ui_error(
                "command_not_found",
                "error-command-not-found",
                json!({ "name": command }),
            ));
        }
        let input = self.ui_input(command, args)?;
        let _ = self.settle_sun();
        self.task = Arc::new(TaskJob {
            status: Mutex::new(TaskStatus {
                state: TaskState::Running,
                command: Some(command.to_owned()),
                ..Default::default()
            }),
            lang: self.lang.clone(),
            doc: input["doc"].as_str().map(str::to_owned),
            ..Default::default()
        });
        Ok(input)
    }

    /// Lance `command` en tâche ; le document ouvert est ajouté à l'entrée comme pour
    /// [`Desktop::ui_call`]. L'état se lit par [`Desktop::task_status`]. Sans fils (navigateur
    /// sans worker), la commande s'exécute tout de suite.
    pub fn task_start(&mut self, command: &str, args: Value) -> Result<TaskStatus, UiError> {
        let input = self.task_begin(command, args)?;
        let job = self.task.clone();
        let registry = self.registry.clone();
        let mut ws = self.ws().clone();
        ws.set_progress(Some(job.clone() as Arc<dyn Progress>));
        let writes = self.writes(command);
        let command = command.to_owned();
        let run = move || {
            // Une panique finit la tâche en erreur : sans cela, elle resterait en cours.
            let r = catch_unwind(AssertUnwindSafe(|| {
                run_on_copy(&registry, &command, input, writes, &mut ws)
            }))
            .unwrap_or_else(|_| Err(CommandError::new(INVALID_OUTPUT).param("command", command)));
            *job.done.lock().unwrap_or_else(|e| e.into_inner()) = Some(r);
        };
        #[cfg(not(target_arch = "wasm32"))]
        std::thread::spawn(run);
        #[cfg(target_arch = "wasm32")]
        run();
        Ok(self.task_status())
    }

    /// État de la tâche ; quand la commande vient de finir, sa modification est faite ici sur le
    /// projet ouvert.
    pub fn task_status(&mut self) -> TaskStatus {
        let done = self
            .task
            .done
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        if let Some(r) = done {
            let reason = r
                .as_ref()
                .err()
                .and_then(|e| e.params.get("reason")?.as_str().map(str::to_owned));
            let r = r.map_err(|e| self.error(&e));
            if self.task.status().state == TaskState::Running {
                self.task.status().reason = reason;
            }
            return self.task_finish(r);
        }
        self.task.status().clone()
    }

    /// Fin de la tâche. Sans effet sur une tâche déjà annulée.
    pub fn task_finish(&mut self, result: Result<TaskResult, UiError>) -> TaskStatus {
        let job = self.task.clone();
        if job.status().state != TaskState::Running {
            return job.status().clone();
        }
        let command = job.status().command.clone().unwrap_or_default();
        let result = result.and_then(|r| match r.replay {
            None => Ok((r.output, false)),
            Some(mut input) => {
                input["doc"] = json!(job.doc);
                self.execute(&command, input).map(|o| (o, true))
            }
        });
        let mut s = job.status();
        match result {
            Ok((output, applied)) => {
                s.state = TaskState::Done;
                s.percent = 100;
                s.output = output;
                s.applied = applied;
            }
            Err(e) if e.code == plancraft_commands::codes::CANCELLED => {
                s.state = TaskState::Cancelled;
                s.error = Some(e);
            }
            Err(e) => {
                s.state = TaskState::Failed;
                s.error = Some(e);
            }
        }
        s.clone()
    }

    /// Annule la tâche en cours, tout de suite : le projet n'a pas changé, un résultat qui
    /// arriverait encore est ignoré.
    pub fn task_cancel(&self) {
        let mut s = self.task.status();
        if s.state != TaskState::Running {
            return;
        }
        self.task.cancel.store(true, Ordering::SeqCst);
        s.state = TaskState::Cancelled;
        s.error = Some(self.error(&CommandError::new(plancraft_commands::codes::CANCELLED)));
    }

    /// Prépare la tâche pour une autre instance du cœur : l'hôte lui passe la tâche
    /// ([`Desktop::task_run_detached`]), rend ici sa progression ([`Desktop::task_report`]) et
    /// sa fin ([`Desktop::task_finish`]).
    pub fn task_detach(&mut self, command: &str, args: Value) -> Result<DetachedTask, UiError> {
        let input = self.task_begin(command, args)?;
        let project = match &self.task.doc {
            None => None,
            Some(doc) => {
                let ws = self.ws();
                let bytes = ws.doc(doc).map(|d| {
                    let app = concat!("PlanCraft ", env!("CARGO_PKG_VERSION"));
                    write_archive(&d.project, &d.assets, &Default::default(), app, ws.now())
                });
                match bytes {
                    Ok(b) => Some(b),
                    Err(e) => {
                        let e = self.error(&e);
                        self.task.status().state = TaskState::Failed;
                        return Err(e);
                    }
                }
            }
        };
        Ok(DetachedTask {
            command: command.to_owned(),
            input,
            project,
        })
    }

    /// Exécute, dans l'instance de calcul, la tâche préparée par [`Desktop::task_detach`] ; la
    /// copie du projet est rangée sous `project`.
    pub fn task_run_detached(
        &mut self,
        task: DetachedTask,
        project: &str,
        progress: Arc<dyn Progress>,
    ) -> Result<TaskResult, UiError> {
        let mut input = task.input;
        if input.get("doc").is_some() {
            let opened = self.execute("project.open", json!({ "path": project }))?;
            input["doc"] = opened["doc"].clone();
        }
        let writes = self.writes(&task.command);
        let result = {
            let mut ws = self.ws();
            ws.set_progress(Some(progress));
            let r = run_on_copy(&self.registry, &task.command, input, writes, &mut ws);
            ws.set_progress(None);
            r
        };
        result.map_err(|e| self.error(&e))
    }

    /// Progression reçue de l'instance de calcul ; `message` est déjà traduit.
    pub fn task_report(&self, percent: u8, message: &str) {
        let mut s = self.task.status();
        if s.state == TaskState::Running {
            s.percent = percent.min(100);
            s.message = message.to_owned();
        }
    }

    /// Attend la fin de la tâche en cours (essais), au plus `timeout_ms`.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn task_wait(&mut self, timeout_ms: u64) -> TaskStatus {
        let start = std::time::Instant::now();
        loop {
            let s = self.task_status();
            if s.state != TaskState::Running || start.elapsed().as_millis() as u64 >= timeout_ms {
                return s;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
}
