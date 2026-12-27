//! Sauvegarde automatique de l'application (S01.7/REQ-01) : une minuterie propre à la session, qui
//! tourne sans assistant connecté. L'instantané des documents modifiés est pris entre deux
//! commandes ; l'archive est compressée et écrite sans retenir l'espace de travail, pour ne pas
//! arrêter le dessin.

use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, TryLockError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use plancraft_commands::file::Warning;
use plancraft_commands::{autosave, i18n, Workspace};

use crate::Desktop;

/// Pas de la minuterie : le plus court intervalle réglable.
const POLL: Duration = Duration::from_secs(1);

/// Dernière écriture échouée, montrée dans la barre d'état (REQ-10).
pub(crate) type Failure = Arc<Mutex<Option<Warning>>>;

/// Minuterie en marche ; elle s'arrête, écriture en cours comprise, quand elle est lâchée.
pub(crate) struct Timer {
    stop: Option<Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Timer {
    fn drop(&mut self) {
        self.stop = None;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Desktop {
    /// Démarre la minuterie ; sans effet si elle tourne déjà. Le réglage est relu à chaque pas.
    pub(crate) fn start_autosave(&mut self) {
        if self.autosave.is_some() {
            return;
        }
        let (stop, stopped) = channel::<()>();
        let (workspace, failure) = (self.workspace.clone(), self.autosave_failure.clone());
        let changed = self.generation_counter();
        let thread = std::thread::spawn(move || {
            let mut pause: Option<Instant> = None;
            while let Err(RecvTimeoutError::Timeout) = stopped.recv_timeout(POLL) {
                if pause.is_some_and(|until| Instant::now() < until) {
                    continue;
                }
                let failed = tick(&workspace);
                // Stockage indisponible : nouvel essai après un intervalle.
                pause = failed.as_ref().map(|(_, wait)| Instant::now() + *wait);
                let failed = failed.map(|(w, _)| w);
                let mut shown = failure.lock().unwrap_or_else(|e| e.into_inner());
                if *shown != failed {
                    *shown = failed;
                    changed.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                }
            }
        });
        self.autosave = Some(Timer {
            stop: Some(stop),
            thread: Some(thread),
        });
    }

    /// Avertissement traduit si la récupération du projet affiché n'a pas pu être écrite.
    pub(crate) fn autosave_warning(&self) -> Option<String> {
        let failure = self.autosave_failure.lock();
        let w = failure.unwrap_or_else(|e| e.into_inner()).clone()?;
        (self.modified() && w.params.get("doc").and_then(|d| d.as_str()) == self.doc())
            .then(|| i18n::translate(&self.lang, &w.message_key, &w.params))
    }
}

/// Un pas : rend l'échec d'écriture et l'attente avant de réessayer. Une commande en cours
/// (espace de travail pris) remet le travail au pas suivant.
fn tick(workspace: &Mutex<Workspace>) -> Option<(Warning, Duration)> {
    let (due, interval) = match workspace.try_lock() {
        Ok(ws) => (autosave::due(&ws), ws.autosave.interval_s),
        Err(TryLockError::Poisoned(e)) => {
            let ws = e.into_inner();
            (autosave::due(&ws), ws.autosave.interval_s)
        }
        Err(TryLockError::WouldBlock) => return None,
    };
    let mut failed = None;
    for snapshot in due {
        match snapshot.write() {
            Ok(()) => snapshot.finish(&mut workspace.lock().unwrap_or_else(|e| e.into_inner())),
            Err(w) => failed = Some((w, Duration::from_secs(interval.into()))),
        }
    }
    failed
}
