//! Commandes relancées sans que l'utilisateur les ait choisies une à une : annuler, rétablir,
//! rejouer, suite de commandes, essai d'une proposition. Elles restent dans le projet.
//!
//! Une telle commande modifie le projet et rien d'autre : ni commande de session, ni commande
//! réservée à l'interface, aucun autre projet ouvert, et un hôte réduit à ce que [`Reach`] permet.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use serde_json::Value;

use crate::dxf::CadFormat;
use crate::{
    CommandError, Env, HttpRequest, HttpResponse, IoError, Kind, Outcome, Registry, Workspace,
};

/// Code d'une étape qui voudrait agir hors du projet.
pub const OUTSIDE_PROJECT: &str = "outside_project";

/// Ce qu'une commande relancée atteint hors du projet. Jamais un fichier à écrire, le réseau ni une
/// clé.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reach {
    /// Opération faite dans cette session, que l'utilisateur annule ou rétablit : données de
    /// l'application comprises (son bordereau).
    Session,
    /// Proposition pas encore acceptée : lit seulement.
    Draft,
    /// Opération lue dans un fichier : rien.
    File,
}

struct Confined {
    host: Arc<dyn Env>,
    reach: Reach,
    refused: Arc<AtomicBool>,
}

impl Confined {
    fn refuse<T>(&self, what: &str) -> Result<T, IoError> {
        self.refused.store(true, Ordering::SeqCst);
        Err(IoError::unsupported(what))
    }
    /// Refuse sauf si la portée est l'une de `reaches`.
    fn only(&self, reaches: &[Reach], what: &str) -> Result<(), IoError> {
        if reaches.contains(&self.reach) {
            return Ok(());
        }
        self.refuse(what)
    }
}

impl Env for Confined {
    fn now_millis(&self) -> i64 {
        self.host.now_millis()
    }
    fn random_bytes(&self) -> [u8; 10] {
        self.host.random_bytes()
    }
    fn read_file(&self, path: &str) -> Result<Vec<u8>, IoError> {
        self.only(&[Reach::Session, Reach::Draft], path)?;
        self.host.read_file(path)
    }
    fn file_exists(&self, path: &str) -> bool {
        self.reach != Reach::File && self.host.file_exists(path)
    }
    fn write_file_atomic(&self, path: &str, _: &[u8]) -> Result<(), IoError> {
        self.refuse(path)
    }
    // Blocs d'historique, sous une clé tirée par l'application (`History::spill`).
    fn spill_write(&self, key: &str, bytes: &[u8]) -> Result<(), IoError> {
        self.host.spill_write(key, bytes)
    }
    fn spill_read(&self, key: &str) -> Result<Vec<u8>, IoError> {
        self.host.spill_read(key)
    }
    fn data_write(&self, key: &str, bytes: &[u8]) -> Result<(), IoError> {
        self.only(&[Reach::Session], key)?;
        self.host.data_write(key, bytes)
    }
    fn data_lock(&self, key: &str) -> crate::project::Reservation {
        self.host.data_lock(key)
    }
    fn data_read(&self, key: &str) -> Result<Vec<u8>, IoError> {
        self.only(&[Reach::Session, Reach::Draft], key)?;
        self.host.data_read(key)
    }
    fn data_list(&self, prefix: &str) -> Result<Vec<(String, u64)>, IoError> {
        self.only(&[Reach::Session, Reach::Draft], prefix)?;
        self.host.data_list(prefix)
    }
    fn data_folders(&self, prefix: &str) -> Result<Vec<String>, IoError> {
        self.only(&[Reach::Session, Reach::Draft], prefix)?;
        self.host.data_folders(prefix)
    }
    fn data_delete(&self, key: &str) -> Result<(), IoError> {
        self.only(&[Reach::Session], key)?;
        self.host.data_delete(key)
    }
    fn convert_dwg(&self, bytes: &[u8], to: CadFormat) -> Result<Vec<u8>, CommandError> {
        self.only(&[Reach::Session], "dwg")
            .map_err(IoError::into_command_error)?;
        self.host.convert_dwg(bytes, to)
    }
    fn secret_get(&self, name: &str) -> Result<Option<String>, IoError> {
        self.refuse(name)
    }
    fn secret_set(&self, name: &str, _: &str) -> Result<(), IoError> {
        self.refuse(name)
    }
    fn secret_delete(&self, name: &str) -> Result<(), IoError> {
        self.refuse(name)
    }
    fn http_send(&self, request: &HttpRequest) -> Result<HttpResponse, IoError> {
        self.refuse(&request.url)
    }
    fn http_get(&self, url: &str) -> Result<Vec<u8>, IoError> {
        self.refuse(url)
    }
}

/// Exécute `run` sur le seul document `doc`, avec un hôte réduit à `reach` et, pour une opération
/// lue dans un fichier, sans le presse-papiers. Un échec dû à cette réduction devient
/// [`OUTSIDE_PROJECT`], avec le nom de la commande ; une commande qui se passe de ce qui lui est
/// refusé réussit.
pub(crate) fn within(
    ws: &mut Workspace,
    reach: Reach,
    command: &str,
    doc: Option<&str>,
    run: impl FnOnce(&mut Workspace) -> Result<Outcome, CommandError>,
) -> Result<Outcome, CommandError> {
    let host = ws.shared_env();
    let refused = Arc::new(AtomicBool::new(false));
    ws.swap_env(Arc::new(Confined {
        host: host.clone(),
        reach,
        refused: refused.clone(),
    }));
    let mut others = std::mem::take(&mut ws.docs);
    if let Some((name, target)) = doc.and_then(|d| others.remove_entry(d)) {
        ws.docs.insert(name, target);
    }
    let clipboard = match reach {
        Reach::File => ws.clipboard.take(),
        _ => None,
    };
    let out = run(ws);
    ws.docs.append(&mut others);
    if reach == Reach::File {
        ws.clipboard = clipboard;
    }
    ws.swap_env(host);
    out.map_err(|e| {
        match refused.load(Ordering::SeqCst)
            || (reach == Reach::File && e.code == "clipboard_empty")
        {
            true => CommandError::new(OUTSIDE_PROJECT).param("command", command),
            false => e,
        }
    })
}

/// Exécute, hors historique, une commande lue dans un historique ou une suite.
pub(crate) fn rerun(
    reg: &Registry<Workspace>,
    command: &str,
    input: Value,
    ws: &mut Workspace,
    reach: Reach,
) -> Result<Outcome, CommandError> {
    if reg.entry(command)?.kind() != Kind::Write || crate::interface_only(command) {
        return Err(CommandError::new("step_not_allowed").param("command", command));
    }
    let doc = input.get("doc").and_then(Value::as_str).map(str::to_owned);
    within(ws, reach, command, doc.as_deref(), |ws| {
        reg.execute_unrecorded(command, input, ws)
    })
}
