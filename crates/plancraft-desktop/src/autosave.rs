//! Sauvegarde automatique de l'application (S01.7/REQ-01) : une minuterie propre à la session, qui
//! tourne sans assistant connecté. L'instantané des documents modifiés est pris entre deux
//! commandes ; l'archive est compressée et écrite sans retenir l'espace de travail, pour ne pas
//! arrêter le dessin.

use std::panic::{catch_unwind, AssertUnwindSafe};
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
        let (changed, pass) = (self.generation_counter(), self.autosave_pass.clone());
        let thread = std::thread::spawn(move || {
            let mut pause: Option<Instant> = None;
            while let Err(RecvTimeoutError::Timeout) = stopped.recv_timeout(POLL) {
                if pause.is_some_and(|until| Instant::now() < until) {
                    continue;
                }
                let shown = || failure.lock().unwrap_or_else(|e| e.into_inner());
                let before = shown().clone();
                // Rien d'essayé : l'avertissement affiché reste vrai.
                let after = {
                    let _pass = pass.lock().unwrap_or_else(|e| e.into_inner());
                    // Un passage interrompu n'arrête pas la minuterie.
                    catch_unwind(AssertUnwindSafe(|| tick(&workspace, before.as_ref())))
                };
                let Ok(Some(after)) = after else {
                    continue;
                };
                // Stockage indisponible : nouvel essai après un intervalle.
                pause = after.as_ref().map(|(_, wait)| Instant::now() + *wait);
                let after = after.map(|(w, _)| w);
                if before != after {
                    *shown() = after;
                    changed.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                }
            }
        });
        self.autosave = Some(Timer {
            stop: Some(stop),
            thread: Some(thread),
        });
    }

    /// Avertissement traduit si la récupération du projet affiché n'a pas pu être écrite ; aucun
    /// une fois la sauvegarde automatique coupée.
    pub(crate) fn autosave_warning(&self) -> Option<String> {
        let failure = self.autosave_failure.lock();
        let w = failure.unwrap_or_else(|e| e.into_inner()).clone()?;
        let enabled = self.ws().autosave.enabled;
        (enabled && self.modified() && w.params.get("doc").and_then(|d| d.as_str()) == self.doc())
            .then(|| i18n::translate(&self.lang, &w.message_key, &w.params))
    }
}

/// Un pas : rend l'échec d'écriture et l'attente avant de réessayer, ou `None` si rien n'a été
/// essayé. Une commande en cours (espace de travail pris) remet le travail au pas suivant.
/// `shown` : échec affiché, oublié quand son projet n'a plus rien à écrire.
fn tick(
    workspace: &Mutex<Workspace>,
    shown: Option<&Warning>,
) -> Option<Option<(Warning, Duration)>> {
    let ws = match workspace.try_lock() {
        Ok(ws) => ws,
        Err(TryLockError::Poisoned(e)) => e.into_inner(),
        Err(TryLockError::WouldBlock) => return None,
    };
    let due = autosave::due(&ws);
    if due.is_empty() {
        let waiting = shown
            .and_then(|w| ws.doc(w.params.get("doc")?.as_str()?).ok())
            .is_some_and(|d| d.save_state.modified());
        return (!waiting).then_some(None);
    }
    let interval = Duration::from_secs(ws.autosave.interval_s.into());
    drop(ws);
    let mut failed = None;
    for snapshot in due {
        match snapshot.write() {
            Ok(()) => snapshot.finish(&mut workspace.lock().unwrap_or_else(|e| e.into_inner())),
            Err(w) => failed = Some((w, interval)),
        }
    }
    Some(failed)
}
