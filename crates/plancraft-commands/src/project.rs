//! Espace de travail (documents ouverts) et commandes du projet (S01.1).

use std::collections::BTreeMap;
use std::sync::Arc;

use plancraft_model::{format_utc_millis, project_schema, Project, Timestamp, SCHEMA_VERSION};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::autosave::AutosaveSettings;
use crate::history::{History, DEFAULT_HISTORY_LIMIT};
use crate::progress::Progress;
use crate::{CommandError, CommandInfo, Example, Query, Registry, Session};

/// Horloge et source d'aléa fournies par l'hôte (application, CLI, navigateur, tests).
///
/// Les commandes ne lisent jamais l'horloge système elles-mêmes : elles restent déterministes
/// en test et compilent pour wasm32, où l'hôte JavaScript fournit l'instant et l'aléa.
pub trait Env: Send + Sync {
    /// Instant courant, en millisecondes depuis l'époque Unix.
    fn now_millis(&self) -> i64;
    /// 10 octets aléatoires pour un identifiant UUID v7.
    fn random_bytes(&self) -> [u8; 10];
    /// Système et processeur de l'ordinateur ; `None` pour un hôte qui n'en dit rien (navigateur).
    fn system(&self) -> Option<String> {
        None
    }
    /// Lit un fichier de l'hôte.
    fn read_file(&self, path: &str) -> Result<Vec<u8>, IoError> {
        Err(IoError::unsupported(path))
    }
    /// Le fichier `path` existe chez l'hôte (projets récents, S25.1/REQ-04).
    fn file_exists(&self, path: &str) -> bool {
        self.read_file(path).is_ok()
    }
    /// Écrit un fichier de façon sûre : jamais de fichier cible à moitié écrit (S01.2/REQ-06).
    fn write_file_atomic(&self, path: &str, bytes: &[u8]) -> Result<(), IoError> {
        let _ = bytes;
        Err(IoError::unsupported(path))
    }
    /// Crée le dossier `path` s'il manque ; son dossier parent doit exister. Sans effet pour un
    /// hôte sans dossiers (S14.17).
    fn create_dir(&self, path: &str) -> Result<(), IoError> {
        let _ = path;
        Ok(())
    }
    /// Garde hors mémoire un bloc d'historique sous la clé `key` (S01.3/REQ-12). Un bloc écrit
    /// n'est jamais modifié. Sans prise en charge par l'hôte, l'historique reste en mémoire.
    fn spill_write(&self, key: &str, bytes: &[u8]) -> Result<(), IoError> {
        let _ = bytes;
        Err(IoError::unsupported(key))
    }
    /// Relit un bloc d'historique écrit par [`Env::spill_write`].
    fn spill_read(&self, key: &str) -> Result<Vec<u8>, IoError> {
        Err(IoError::unsupported(key))
    }
    /// Écrit de façon sûre une entrée du stockage de l'application (récupération, archives
    /// datées, S01.7). Clé relative, segments séparés par `/` (`projects/<id>/recovery.plancraft`).
    fn data_write(&self, key: &str, bytes: &[u8]) -> Result<(), IoError> {
        let _ = bytes;
        Err(IoError::unsupported(key))
    }
    /// Clé du stockage de l'application où se trouve le fichier `path`, s'il y est rangé.
    fn data_key(&self, path: &str) -> Option<String> {
        let _ = path;
        None
    }
    /// Réserve `key` tant que la valeur rendue vit. Libérée par le système quand le programme
    /// s'arrête, même brutalement. Un hôte dont le stockage ne sert qu'à un programme rend toujours
    /// une réservation.
    fn data_lock(&self, key: &str) -> Reservation {
        let _ = key;
        Reservation::Held(Arc::new(()))
    }
    /// Lit une entrée du stockage de l'application.
    fn data_read(&self, key: &str) -> Result<Vec<u8>, IoError> {
        Err(IoError::unsupported(key))
    }
    /// Entrées directement sous `prefix` (dossier), avec leur taille, triées par clé.
    fn data_list(&self, prefix: &str) -> Result<Vec<(String, u64)>, IoError> {
        Err(IoError::unsupported(prefix))
    }
    /// Noms des dossiers directement sous `prefix`. Aucun sur un hôte qui n'en garde pas d'une
    /// session à l'autre.
    fn data_folders(&self, prefix: &str) -> Result<Vec<String>, IoError> {
        let _ = prefix;
        Ok(Vec::new())
    }
    /// Déplace une entrée vers une clé libre. Un hôte à fichiers le fait sans la lire : une entrée
    /// dont la lecture est refusée se déplace quand même.
    fn data_rename(&self, from: &str, to: &str) -> Result<(), IoError> {
        self.data_write(to, &self.data_read(from)?)?;
        self.data_delete(from)
    }
    /// Supprime une entrée ; une entrée absente n'est pas une erreur.
    fn data_delete(&self, key: &str) -> Result<(), IoError> {
        Err(IoError::unsupported(key))
    }
    /// Convertit un dessin DWG en DXF ou l'inverse (`to` : format voulu) par l'outil externe
    /// configuré, appelé en processus séparé (S12.4/REQ-09). Sans outil :
    /// `dwg_converter_missing` (REQ-10).
    fn convert_dwg(
        &self,
        bytes: &[u8],
        to: crate::dxf::CadFormat,
    ) -> Result<Vec<u8>, CommandError> {
        let _ = (bytes, to);
        Err(crate::dxf::converter_missing())
    }
    /// Lit un secret du trousseau du système (S14.13/REQ-11) ; `None` s'il n'y est pas.
    fn secret_get(&self, name: &str) -> Result<Option<String>, IoError> {
        Err(IoError::unsupported(name))
    }
    /// Range un secret dans le trousseau du système, jamais dans un fichier de l'application.
    fn secret_set(&self, name: &str, value: &str) -> Result<(), IoError> {
        let _ = value;
        Err(IoError::unsupported(name))
    }
    /// Retire un secret du trousseau ; un secret absent n'est pas une erreur.
    fn secret_delete(&self, name: &str) -> Result<(), IoError> {
        Err(IoError::unsupported(name))
    }
    /// Envoie une requête à un service choisi par l'utilisateur (S14.13) : POST si elle a un
    /// corps, GET sinon ; `https`, ou `http` sur l'ordinateur même (S14.25). Une redirection
    /// n'est pas suivie. Un statut hors 2xx est une réponse, pas une erreur.
    fn http_send(&self, request: &HttpRequest) -> Result<HttpResponse, IoError> {
        Err(IoError::unsupported(&request.url))
    }
    /// Lit une ressource d'un service public en ligne (requête GET, `https` seulement, sans
    /// clé ni identifiant : S20.2/REQ-06). Sans accès au réseau fourni par l'hôte : `io_error`.
    fn http_get(&self, url: &str) -> Result<Vec<u8>, IoError> {
        Err(IoError::unsupported(url))
    }
}

/// Requête de [`Env::http_send`]. Sans `Debug` : ses en-têtes portent une clé.
pub struct HttpRequest {
    pub url: String,
    pub headers: Vec<(&'static str, String)>,
    pub body: Option<Vec<u8>>,
    /// Délai court, sans nouvel essai ; `None` : celui d'un modèle qui réfléchit.
    pub timeout: Option<std::time::Duration>,
}

/// Réponse de [`Env::http_send`].
#[derive(Debug, Clone, PartialEq)]
pub struct HttpResponse {
    pub status: u16,
    pub body: Vec<u8>,
}

/// Clé du stockage de l'application acceptée : relative, sans `..`, `\` ni `:`.
pub fn is_valid_data_key(key: &str) -> bool {
    !key.is_empty()
        && !key.starts_with('/')
        && !key.contains('\\')
        && !key.contains(':')
        && key
            .split('/')
            .all(|s| !s.is_empty() && s != "." && s != "..")
}

/// Réservation d'une clé du stockage de l'application ([`Env::data_lock`]).
pub type DataLock = Arc<dyn std::any::Any + Send + Sync>;

/// Réponse de l'hôte à une demande de réservation ([`Env::data_lock`]).
pub enum Reservation {
    Held(DataLock),
    /// Un autre programme la tient.
    Taken,
    /// Stockage sans réservation (certains disques réseau) : rien ne dit si un autre programme s'en
    /// sert.
    Unsupported,
}

/// Erreur d'accès à un fichier de l'hôte.
#[derive(Debug, Clone, PartialEq)]
pub struct IoError {
    /// `file_not_found` ou `io_error`.
    pub code: &'static str,
    pub path: String,
    pub detail: String,
}

impl IoError {
    pub fn unsupported(path: &str) -> Self {
        Self {
            code: "io_error",
            path: path.to_owned(),
            detail: "accès aux fichiers non fourni par l'hôte".to_owned(),
        }
    }

    /// Erreur de commande correspondante (`file_not_found` ou `io_error`).
    pub fn into_command_error(self) -> CommandError {
        CommandError::new(self.code)
            .param("path", self.path)
            .param("detail", self.detail)
    }
}

/// Environnement du système hôte (hors wasm32) : horloge système, aléa de la bibliothèque
/// standard (non cryptographique, suffisant pour des identifiants), blocs d'historique dans un
/// dossier temporaire supprimé avec l'environnement.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Default)]
pub struct SystemEnv {
    spill_dir: std::sync::OnceLock<std::path::PathBuf>,
    data_dir: Option<std::path::PathBuf>,
    /// Convertisseur DWG imposé ; sinon la variable `PLANCRAFT_DWG_CONVERTER` (S12.4).
    dwg_converter: Option<std::path::PathBuf>,
}

#[cfg(not(target_arch = "wasm32"))]
impl SystemEnv {
    /// Environnement du système, données de l'application dans le dossier par défaut
    /// ([`SystemEnv::default_data_dir`]).
    pub fn new() -> Self {
        Self {
            spill_dir: std::sync::OnceLock::new(),
            data_dir: Self::default_data_dir(),
            dwg_converter: None,
        }
    }

    /// Environnement du système avec un dossier de données choisi (tests, mode portable).
    pub fn with_data_dir(dir: impl Into<std::path::PathBuf>) -> Self {
        Self {
            spill_dir: std::sync::OnceLock::new(),
            data_dir: Some(dir.into()),
            dwg_converter: None,
        }
    }

    /// Même environnement, avec le convertisseur DWG `program` (préférence de l'utilisateur,
    /// tests) au lieu de la variable `PLANCRAFT_DWG_CONVERTER`.
    pub fn with_dwg_converter(mut self, program: impl Into<std::path::PathBuf>) -> Self {
        self.dwg_converter = Some(program.into());
        self
    }

    /// Dossier de données de l'application : `PLANCRAFT_DATA_DIR` s'il est défini, sinon
    /// `%APPDATA%\PlanCraft` (Windows), `~/Library/Application Support/PlanCraft` (macOS),
    /// `$XDG_DATA_HOME/plancraft` ou `~/.local/share/plancraft` (autres).
    pub fn default_data_dir() -> Option<std::path::PathBuf> {
        use std::path::PathBuf;
        let var = |k: &str| {
            std::env::var_os(k)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        };
        if let Some(dir) = var("PLANCRAFT_DATA_DIR") {
            return Some(dir);
        }
        if cfg!(windows) {
            return var("APPDATA").map(|d| d.join("PlanCraft"));
        }
        if cfg!(target_os = "macos") {
            return var("HOME").map(|h| h.join("Library/Application Support/PlanCraft"));
        }
        var("XDG_DATA_HOME")
            .map(|d| d.join("plancraft"))
            .or_else(|| var("HOME").map(|h| h.join(".local/share/plancraft")))
    }

    fn data_path(&self, key: &str) -> Result<std::path::PathBuf, IoError> {
        let dir = self.data_dir.as_ref().ok_or_else(|| IoError {
            code: "io_error",
            path: key.to_owned(),
            detail: "dossier de données de l'application inconnu".to_owned(),
        })?;
        if !is_valid_data_key(key) {
            return Err(IoError {
                code: "io_error",
                path: key.to_owned(),
                detail: "clé refusée".to_owned(),
            });
        }
        Ok(dir.join(key))
    }

    fn spill_path(&self, key: &str) -> std::path::PathBuf {
        let dir = self.spill_dir.get_or_init(|| {
            let tag: String = self
                .random_bytes()
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
            std::env::temp_dir().join(format!("plancraft-historique-{}-{tag}", std::process::id()))
        });
        // Clés produites par l'historique (UUID) ; tout autre caractère est neutralisé.
        let safe: String = key
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        dir.join(format!("{safe}.jsonl"))
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Drop for SystemEnv {
    fn drop(&mut self) {
        if let Some(dir) = self.spill_dir.get() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Env for SystemEnv {
    fn system(&self) -> Option<String> {
        use std::env::consts::{ARCH, OS};
        Some(format!("{OS} {ARCH}"))
    }

    fn now_millis(&self) -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0)
    }

    fn read_file(&self, path: &str) -> Result<Vec<u8>, IoError> {
        std::fs::read(path).map_err(|e| crate::fs::io_error(path, &e))
    }

    fn file_exists(&self, path: &str) -> bool {
        std::path::Path::new(path).is_file()
    }

    fn write_file_atomic(&self, path: &str, bytes: &[u8]) -> Result<(), IoError> {
        crate::fs::write_atomic(std::path::Path::new(path), bytes)
            .map_err(|e| crate::fs::io_error(path, &e))
    }

    fn create_dir(&self, path: &str) -> Result<(), IoError> {
        if std::path::Path::new(path).is_dir() {
            return Ok(());
        }
        std::fs::create_dir(path).map_err(|e| crate::fs::io_error(path, &e))
    }

    fn spill_write(&self, key: &str, bytes: &[u8]) -> Result<(), IoError> {
        let path = self.spill_path(key);
        let shown = path.display().to_string();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| crate::fs::io_error(&shown, &e))?;
        }
        std::fs::write(&path, bytes).map_err(|e| crate::fs::io_error(&shown, &e))
    }

    fn spill_read(&self, key: &str) -> Result<Vec<u8>, IoError> {
        let path = self.spill_path(key);
        std::fs::read(&path).map_err(|e| crate::fs::io_error(&path.display().to_string(), &e))
    }

    fn data_write(&self, key: &str, bytes: &[u8]) -> Result<(), IoError> {
        let path = self.data_path(key)?;
        let shown = path.display().to_string();
        if let Some(dir) = path.parent() {
            crate::fs::create_dir_synced(dir).map_err(|e| crate::fs::io_error(&shown, &e))?;
            crate::fs::remove_stale_temps(dir);
        }
        crate::fs::write_atomic(&path, bytes).map_err(|e| crate::fs::io_error(&shown, &e))
    }

    fn data_key(&self, path: &str) -> Option<String> {
        use std::path::Path;
        let dir = self.data_dir.as_ref()?.canonicalize().ok()?;
        let path = Path::new(path);
        // Liens et casse résolus ; un fichier à créer, d'après son dossier.
        let full = path.canonicalize().ok().or_else(|| {
            let parent = path.parent()?;
            let parent = match parent.as_os_str().is_empty() {
                true => Path::new("."),
                false => parent,
            };
            Some(parent.canonicalize().ok()?.join(path.file_name()?))
        })?;
        let key = |inside: &Path| {
            let parts = inside.components();
            let parts = parts.map(|c| c.as_os_str().to_string_lossy().into_owned());
            parts.collect::<Vec<_>>().join("/")
        };
        if let Ok(inside) = full.strip_prefix(&dir) {
            return Some(key(inside));
        }
        // Dossier des projets déplacé ailleurs, un lien à sa place.
        let projects = dir.join("projects").canonicalize().ok()?;
        let inside = full.strip_prefix(projects).ok()?;
        Some(format!("projects/{}", key(inside)))
    }

    fn data_lock(&self, key: &str) -> Reservation {
        // Sans dossier de données, rien n'est écrit.
        let Ok(path) = self.data_path(key) else {
            return Reservation::Held(Arc::new(()));
        };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        // Le fichier reste après usage : l'effacer laisserait deux programmes réserver chacun le leur.
        let file = std::fs::File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path);
        let Ok(file) = file else {
            return Reservation::Unsupported;
        };
        match file.try_lock() {
            Ok(()) => Reservation::Held(Arc::new(file)),
            Err(std::fs::TryLockError::WouldBlock) => Reservation::Taken,
            Err(std::fs::TryLockError::Error(_)) => Reservation::Unsupported,
        }
    }

    fn data_rename(&self, from: &str, to: &str) -> Result<(), IoError> {
        let (from, to) = (self.data_path(from)?, self.data_path(to)?);
        let shown = to.display().to_string();
        if let Some(dir) = to.parent() {
            crate::fs::create_dir_synced(dir).map_err(|e| crate::fs::io_error(&shown, &e))?;
        }
        crate::fs::rename_synced(&from, &to).map_err(|e| crate::fs::io_error(&shown, &e))
    }

    fn data_read(&self, key: &str) -> Result<Vec<u8>, IoError> {
        let path = self.data_path(key)?;
        std::fs::read(&path).map_err(|e| crate::fs::io_error(&path.display().to_string(), &e))
    }

    fn data_list(&self, prefix: &str) -> Result<Vec<(String, u64)>, IoError> {
        let dir = self.data_path(prefix)?;
        let entries = match std::fs::read_dir(&dir) {
            Ok(e) => e,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(crate::fs::io_error(&dir.display().to_string(), &e)),
        };
        let mut out = Vec::new();
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            // Fichiers temporaires d'une écriture interrompue : ignorés.
            if name.starts_with('.') {
                continue;
            }
            if let Ok(meta) = entry.metadata() {
                if meta.is_file() {
                    out.push((
                        format!("{}/{name}", prefix.trim_end_matches('/')),
                        meta.len(),
                    ));
                }
            }
        }
        out.sort();
        Ok(out)
    }

    fn data_folders(&self, prefix: &str) -> Result<Vec<String>, IoError> {
        // Sans dossier de données, l'hôte ne garde rien.
        let Ok(dir) = self.data_path(prefix) else {
            return Ok(Vec::new());
        };
        let entries = match std::fs::read_dir(&dir) {
            Ok(e) => e,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(crate::fs::io_error(&dir.display().to_string(), &e)),
        };
        let folders = entries.flatten().filter(|e| e.path().is_dir());
        let mut names: Vec<String> = folders
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        Ok(names)
    }

    fn data_delete(&self, key: &str) -> Result<(), IoError> {
        let path = self.data_path(key)?;
        match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                Err(crate::fs::io_error(&path.display().to_string(), &e))
            }
            _ => Ok(()),
        }
    }

    fn convert_dwg(
        &self,
        bytes: &[u8],
        to: crate::dxf::CadFormat,
    ) -> Result<Vec<u8>, CommandError> {
        let program = self
            .dwg_converter
            .clone()
            .or_else(|| std::env::var_os(crate::dxf::CONVERTER_VAR).map(Into::into))
            .filter(|p| !p.as_os_str().is_empty())
            .ok_or_else(crate::dxf::converter_missing)?;
        crate::dxf::run_converter(&program, bytes, to, crate::dxf::CONVERTER_TIMEOUT)
    }

    fn http_get(&self, url: &str) -> Result<Vec<u8>, IoError> {
        crate::http::get(url)
    }

    fn secret_get(&self, name: &str) -> Result<Option<String>, IoError> {
        crate::keychain::get(name)
    }

    fn secret_set(&self, name: &str, value: &str) -> Result<(), IoError> {
        crate::keychain::set(name, value)
    }

    fn secret_delete(&self, name: &str) -> Result<(), IoError> {
        crate::keychain::delete(name)
    }

    fn http_send(&self, request: &HttpRequest) -> Result<HttpResponse, IoError> {
        crate::http::send(request)
    }

    fn random_bytes(&self) -> [u8; 10] {
        use std::hash::{BuildHasher, Hasher};
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let mut out = [0u8; 10];
        for chunk in out.chunks_mut(8) {
            let mut h = std::collections::hash_map::RandomState::new().build_hasher();
            h.write_u64(COUNTER.fetch_add(1, Ordering::Relaxed));
            chunk.copy_from_slice(&h.finish().to_le_bytes()[..chunk.len()]);
        }
        out
    }
}

/// Document ouvert : un projet en mémoire, ses ressources et son fichier.
#[derive(Debug, Clone, PartialEq)]
pub struct Document {
    pub project: Project,
    /// Octets des ressources chargées, par empreinte SHA-256. Une ressource retirée du projet
    /// reste ici jusqu'à la fermeture (annulation possible) mais n'est plus enregistrée.
    pub assets: BTreeMap<String, Arc<Vec<u8>>>,
    /// Fichier `.plancraft` d'origine ou du dernier enregistrement.
    pub path: Option<String>,
    /// Historique d'opérations (S01.3), partagé pour que la copie du document reste légère.
    pub history: Arc<History>,
    /// État de sauvegarde (S01.7).
    pub save_state: SaveState,
    /// Vues ouvertes sur le document (S06.1), par identifiant ; non enregistrées dans le fichier.
    pub views: BTreeMap<String, crate::view::PlanView>,
    /// Vues 3D ouvertes (S06.2), par identifiant ; non enregistrées dans le fichier.
    pub views_3d: BTreeMap<String, crate::view3d::View3d>,
    /// Propositions en attente de validation (S13.2), par identifiant ; état de session, non
    /// enregistré dans le fichier. Partagées pour que la copie du document reste légère.
    pub proposals: BTreeMap<String, Arc<crate::proposal::Proposal>>,
    /// Lignes de métré gardées par objet (S17.1/REQ-10) ; état de session.
    pub takeoff: crate::takeoff::CacheCell,
    /// Sélection partagée par les vues et l'agent (S14.1/REQ-07) ; état de session.
    pub selection: Vec<plancraft_model::ProjectId>,
}

/// État de sauvegarde d'un document : révision courante (chaque modification ou annulation
/// l'incrémente), révision enregistrée, révision écrite en récupération.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SaveState {
    pub revision: u64,
    pub saved_revision: u64,
    pub recovered_revision: u64,
    /// Instant de la première modification non encore écrite en récupération, en ms :
    /// l'intervalle de sauvegarde court à partir de là.
    pub dirty_since_ms: i64,
    /// Place de la récupération de ce document (écrite par lui, ou reprise), réservée tant qu'il
    /// est ouvert ; aucune avant sa première sauvegarde automatique.
    pub recovery: Option<crate::autosave::Held>,
}

impl SaveState {
    /// Modifié depuis le dernier enregistrement.
    pub fn modified(&self) -> bool {
        self.revision != self.saved_revision
    }
}

impl Document {
    /// Document neuf : son historique part de `project`.
    pub fn new(project: Project) -> Self {
        Self {
            history: Arc::new(History::new(project.clone())),
            project,
            assets: BTreeMap::new(),
            path: None,
            save_state: SaveState::default(),
            views: crate::view::default_views(),
            views_3d: crate::view3d::default_views(),
            proposals: BTreeMap::new(),
            takeoff: crate::takeoff::CacheCell::default(),
            selection: Vec::new(),
        }
    }
}

/// Taille maximale d'une ressource par défaut : 200 Mio (S01.2, hypothèse de la story).
pub const DEFAULT_MAX_ASSET_BYTES: u64 = 200 * 1024 * 1024;

/// Espace de travail : les documents ouverts, désignés par leur identifiant `doc`.
#[derive(Clone)]
pub struct Workspace {
    pub docs: BTreeMap<String, Document>,
    /// Taille maximale d'une ressource ajoutée par `asset.add`, en octets.
    pub max_asset_bytes: u64,
    /// Nombre maximal de triangles d'un modèle importé par `import.model` (S12.5/REQ-10).
    pub max_model_triangles: u64,
    /// Mode de l'interface choisi dans la session (S14.3) ; absent : préférence gardée.
    pub ui_mode: Option<crate::mode::Mode>,
    /// Thème choisi dans la session (S14.7) ; absent : préférence gardée.
    pub ui_theme: Option<crate::theme::Theme>,
    /// Thème du système, fourni par l'hôte (sombre ou non) : résout le thème `system`.
    pub system_dark: bool,
    /// Forme de l'interface (S14.15), donnée par l'application d'après son écran.
    pub ui_form: crate::ui_layout::Form,
    /// Outil actif de l'application (S14.10), partagé par l'interface, la CLI et l'agent.
    pub active_tool: Option<crate::active_tool::ActiveTool>,
    /// Langue de l'interface choisie dans la session (S22.2) ; absente : préférence gardée.
    pub ui_language: Option<String>,
    /// Langues du système, fournies par l'hôte dans l'ordre de préférence (`en-GB`, `fr`) :
    /// langue de l'interface quand aucune n'est choisie (S22.2/REQ-01).
    pub system_languages: Vec<String>,
    /// Opérations d'historique gardées en mémoire par document (S01.3/REQ-12).
    pub history_limit: usize,
    /// Réglages de la sauvegarde automatique (S01.7).
    pub autosave: AutosaveSettings,
    /// Onglets de vues de chaque document ouvert (S24.3), état de session.
    pub ui_views: BTreeMap<String, crate::ui_views::ViewTabs>,
    /// La session précédente de l'application ne s'est pas terminée normalement (S25.10),
    /// posé par [`crate::recovery::begin_session`].
    pub unclean_exit: bool,
    next_doc: u64,
    env: Arc<dyn Env>,
    /// Progression de la commande longue en cours, branchée par l'appelant (S02.6).
    progress: Option<Arc<dyn Progress>>,
    /// Packs de règles de la session : `None` tant qu'aucun pack n'est chargé à chaud (packs
    /// embarqués seuls, S23.1).
    rules: Option<Arc<plancraft_rules::Referential>>,
    /// Mode de validation et réponses de la commande en cours (S02.7).
    confirmation: crate::confirm::Confirmation,
    /// Opérations de l'historique en cours de rétablissement ou de rejeu : déjà acceptées, elles
    /// ne repassent pas un contrôle ajouté depuis.
    replaying: bool,
    /// Annulation en cours : chaque étape remet une part d'un état déjà accepté, l'état n'est
    /// complet qu'à la dernière.
    undoing: bool,
    /// Presse-papiers de session (S01.9) : dernier extrait copié par `edit.copy`, jamais
    /// enregistré.
    pub clipboard: Option<crate::edit::Extract>,
    /// Rendu des aperçus de validation, branché par l'appelant qui sait rendre (S02.7/REQ-02).
    previewer: Option<crate::confirm::Previewer>,
    /// Fournisseur imposé à `assistant.ask` à la place de celui réglé (S14.13, tests).
    assistant: Option<Arc<dyn crate::assistant::AssistantProvider>>,
}

impl Workspace {
    pub fn new(env: Arc<dyn Env>) -> Self {
        Self {
            docs: BTreeMap::new(),
            max_asset_bytes: DEFAULT_MAX_ASSET_BYTES,
            max_model_triangles: crate::imported::DEFAULT_MAX_MODEL_TRIANGLES,
            ui_mode: None,
            ui_theme: None,
            system_dark: false,
            ui_form: Default::default(),
            active_tool: None,
            ui_language: None,
            system_languages: Vec::new(),
            history_limit: DEFAULT_HISTORY_LIMIT,
            autosave: AutosaveSettings::default(),
            ui_views: BTreeMap::new(),
            unclean_exit: false,
            next_doc: 1,
            env,
            progress: None,
            rules: None,
            confirmation: crate::confirm::Confirmation::default(),
            replaying: false,
            undoing: false,
            clipboard: None,
            previewer: None,
            assistant: None,
        }
    }

    /// Packs de règles servis aux commandes `rules.*` : les packs embarqués et ceux chargés à
    /// chaud par `rules.packs.load` (S23.1).
    pub fn referential(&self) -> &plancraft_rules::Referential {
        self.rules
            .as_deref()
            .unwrap_or_else(|| plancraft_rules::Referential::builtin())
    }

    /// Ajoute un pack de règles à la session (`pack_conflict` si sa juridiction est déjà
    /// chargée).
    pub fn add_rule_pack(
        &mut self,
        pack: plancraft_rules::Pack,
    ) -> Result<(), plancraft_rules::RuleError> {
        let rules = self
            .rules
            .get_or_insert_with(|| Arc::new(plancraft_rules::Referential::builtin().clone()));
        Arc::make_mut(rules).add(pack)
    }

    /// Remplace les packs de règles de la session (référentiel de test, règle modifiée).
    pub fn set_referential(&mut self, referential: plancraft_rules::Referential) {
        self.rules = Some(Arc::new(referential));
    }

    /// Règle la validation des commandes suivantes (S02.7) : mode et réponses par point.
    pub fn set_confirmation(&mut self, confirmation: crate::confirm::Confirmation) {
        self.confirmation = confirmation;
    }

    /// La commande en cours vient de l'historique (rétablir, rejouer).
    pub fn replaying(&self) -> bool {
        self.replaying
    }

    /// La commande en cours annule une opération.
    pub fn undoing(&self) -> bool {
        self.undoing
    }

    /// Exécute `f` comme une annulation.
    pub(crate) fn as_undo<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let before = std::mem::replace(&mut self.undoing, true);
        let out = f(self);
        self.undoing = before;
        out
    }

    /// Exécute `f` comme un rétablissement ou un rejeu.
    pub(crate) fn as_replay<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let before = std::mem::replace(&mut self.replaying, true);
        let out = f(self);
        self.replaying = before;
        out
    }

    /// Réglage de validation en cours.
    pub fn confirmation(&self) -> &crate::confirm::Confirmation {
        &self.confirmation
    }

    /// Branche le rendu des aperçus de validation (S02.7/REQ-02).
    pub fn set_previewer(&mut self, previewer: Option<crate::confirm::Previewer>) {
        self.previewer = previewer;
    }

    /// Rendu des aperçus branché, s'il y en a un.
    pub fn previewer(&self) -> Option<&crate::confirm::Previewer> {
        self.previewer.as_ref()
    }

    /// Impose le fournisseur de `assistant.ask` (S14.13) ; `None` : celui réglé par
    /// `assistant.configure`.
    pub fn set_assistant(
        &mut self,
        provider: Option<Arc<dyn crate::assistant::AssistantProvider>>,
    ) {
        self.assistant = provider;
    }

    /// Fournisseur imposé, s'il y en a un.
    pub fn assistant(&self) -> Option<&Arc<dyn crate::assistant::AssistantProvider>> {
        self.assistant.as_ref()
    }

    /// Branche (ou retire) le récepteur de progression des commandes longues (S02.6).
    pub fn set_progress(&mut self, progress: Option<Arc<dyn Progress>>) {
        self.progress = progress;
    }

    /// Publie la progression d'une commande longue (S02.6/REQ-04) et vérifie le jeton
    /// d'annulation : rend l'erreur `cancelled` si l'arrêt est demandé (REQ-06). Sans récepteur
    /// branché, ne fait rien.
    pub fn progress(&self, percent: u8, message_key: &str) -> Result<(), CommandError> {
        if let Some(p) = &self.progress {
            if p.is_cancelled() {
                return Err(CommandError::new(crate::codes::CANCELLED));
            }
            p.report(percent.min(100), message_key);
        }
        Ok(())
    }

    /// Nouvel identifiant UUID v7 (ordonné dans le temps).
    pub fn new_id(&self) -> Uuid {
        let ms = self.env.now_millis().max(0) as u64;
        uuid::Builder::from_unix_timestamp_millis(ms, &self.env.random_bytes()).into_uuid()
    }

    /// Système de l'hôte, s'il le dit ([`Env::system`]).
    pub fn system(&self) -> Option<String> {
        self.env.system()
    }

    /// Instant courant en UTC.
    pub fn now(&self) -> Timestamp {
        Timestamp(format_utc_millis(self.env.now_millis()))
    }

    /// Environnement de l'hôte (horloge, aléa, fichiers).
    pub fn env(&self) -> &dyn Env {
        self.env.as_ref()
    }

    /// Environnement partagé, pour écrire sans garder l'espace de travail.
    pub(crate) fn shared_env(&self) -> Arc<dyn Env> {
        self.env.clone()
    }

    /// Remplace l'environnement de l'hôte et rend le précédent.
    pub(crate) fn swap_env(&mut self, env: Arc<dyn Env>) -> Arc<dyn Env> {
        std::mem::replace(&mut self.env, env)
    }

    /// Espace de travail vide sur le même environnement : appels à blanc (S24.4/REQ-05).
    pub fn scratch(&self) -> Workspace {
        Workspace::new(self.env.clone())
    }

    /// Ajoute un document et renvoie son identifiant (`doc-1`, `doc-2`…).
    pub fn insert(&mut self, mut doc: Document) -> String {
        Arc::make_mut(&mut doc.history).limit = self.history_limit;
        let id = format!("doc-{}", self.next_doc);
        self.next_doc += 1;
        self.docs.insert(id.clone(), doc);
        id
    }

    /// Document ouvert `doc`, ou `doc_not_found` (S01.2/REQ-11).
    pub fn doc(&self, doc: &str) -> Result<&Document, CommandError> {
        self.docs.get(doc).ok_or_else(|| doc_not_found(doc))
    }

    /// Historique du document `doc` en écriture, avec l'environnement (blocs hors mémoire).
    pub fn history_mut(&mut self, doc: &str) -> Result<(&mut History, &dyn Env), CommandError> {
        let d = self.docs.get_mut(doc).ok_or_else(|| doc_not_found(doc))?;
        Ok((Arc::make_mut(&mut d.history), self.env.as_ref()))
    }

    /// Note une modification du document `doc` (sauvegarde automatique, S01.7).
    pub fn touch(&mut self, doc: &str) {
        let now = self.env.now_millis();
        if let Some(d) = self.docs.get_mut(doc) {
            let s = &mut d.save_state;
            if s.revision == s.recovered_revision {
                s.dirty_since_ms = now;
            }
            s.revision += 1;
        }
    }

    /// Document ouvert `doc` en écriture, ou `doc_not_found`.
    pub fn doc_mut(&mut self, doc: &str) -> Result<&mut Document, CommandError> {
        self.docs.get_mut(doc).ok_or_else(|| doc_not_found(doc))
    }
}

fn doc_not_found(doc: &str) -> CommandError {
    CommandError::new("doc_not_found")
        .param("doc", doc)
        .at("/doc")
}

// --- project.new -----------------------------------------------------------------------------

/// Entrée de `project.new`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NewInput {
    /// Nom du projet.
    #[schemars(length(min = 1))]
    pub name: String,
    /// Pays, code ISO 3166-1 alpha-2 (défaut `FR`).
    #[schemars(regex(pattern = r"^[A-Z]{2}$"))]
    pub country: Option<String>,
    /// Langue des documents, BCP 47 (défaut : celle du pays).
    #[schemars(regex(pattern = r"^[a-z]{2,3}(-[A-Za-z0-9]{1,8})*$"))]
    pub language: Option<String>,
    /// Gabarit de départ (S01.6) : `maison-individuelle` ou identifiant d'un gabarit de
    /// l'utilisateur (`template.list`).
    pub template_id: Option<String>,
    /// Niveaux à créer (S25.1/REQ-11) : niveaux hors sol, rez-de-chaussée compris, et cave.
    #[serde(default)]
    pub levels: Option<NewLevels>,
    /// Unités d'affichage (S25.1/REQ-08) ; par défaut celles du pays. Le fichier garde des
    /// millimètres (INV-8).
    #[serde(default)]
    pub units: Option<NewUnits>,
}

/// Niveaux d'un nouveau projet (S25.1/REQ-11).
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NewLevels {
    /// Niveaux hors sol, rez-de-chaussée compris (1 à 5).
    #[schemars(range(min = 1, max = 5))]
    pub count: u8,
    /// Ajouter une cave sous le rez-de-chaussée.
    #[serde(default)]
    pub basement: bool,
}

/// Unités d'affichage d'un nouveau projet ; un champ absent garde la valeur du pays.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NewUnits {
    pub length: Option<plancraft_model::LengthUnit>,
    pub area: Option<plancraft_model::AreaUnit>,
}

/// Sortie de `project.new`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct NewOutput {
    /// Identifiant du document ouvert, à redonner à chaque commande sur ce projet.
    pub doc: String,
    /// Identifiant stable du projet.
    pub project_id: Uuid,
}

pub struct ProjectNew;
impl CommandInfo for ProjectNew {
    type Input = NewInput;
    type Output = NewOutput;
    const NAME: &'static str = "project.new";
    const SUMMARY_KEY: &'static str = "project-new-summary";
    const ERRORS: &'static [&'static str] = &["template_not_found"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"name": "Maison"}"#,
        output: r#"{"doc": "doc-1", "project_id": "01a24f84-4c00-7000-8000-000000000001"}"#,
    }];
}
impl Session<Workspace> for ProjectNew {
    fn run(&self, input: NewInput, ws: &mut Workspace) -> Result<NewOutput, CommandError> {
        let country = input.country.as_deref().unwrap_or("FR");
        let mut project = Project::new(
            ws.new_id(),
            ws.new_id(),
            input.name,
            country,
            input.language.as_deref(),
            ws.now(),
        );
        // Bibliothèque de types de murs du pays (S03.2/REQ-04).
        project.wall_types = crate::walltype::library(country);
        // Bibliothèque de types de planchers du pays (S04.1/REQ-05).
        project.floor_types = crate::slab::library(country);
        // Gabarit de départ (S01.6/REQ-02) : pays et langue du gabarit sauf s'ils sont donnés.
        let (mut project, assets) = match &input.template_id {
            Some(t) => {
                let (mut p, assets) = crate::template::instantiate(ws, t, project.clone())?;
                if input.country.is_some() || input.language.is_some() {
                    // Pays ou langue donnés : profil recalculé comme pour un projet vierge.
                    let country = input.country.clone().unwrap_or_else(|| p.country.clone());
                    let language = input.language.clone().unwrap_or_else(|| {
                        if input.country.is_some() {
                            project.language.clone()
                        } else {
                            p.language.clone()
                        }
                    });
                    p.locale = plancraft_model::LocaleProfile::for_project(&country, &language);
                    p.country = country;
                    p.language = language;
                }
                (p, assets)
            }
            None => (project, BTreeMap::new()),
        };
        // Profil pays (S23.2/REQ-01, REQ-04) : valeurs du pack de la juridiction.
        if input.template_id.is_none() || input.country.is_some() || input.language.is_some() {
            crate::locale::initial(ws.referential(), &mut project);
        }
        if let Some(levels) = &input.levels {
            add_levels(ws, &mut project, levels);
        }
        if let Some(units) = &input.units {
            if let Some(l) = units.length {
                project.display_units.length = l;
            }
            if let Some(a) = units.area {
                project.display_units.area = a;
            }
        }
        let project_id = project.id;
        let doc = ws.insert(crate::template::document(project, assets));
        Ok(NewOutput { doc, project_id })
    }
}

/// Complète les niveaux d'un nouveau projet (S25.1/REQ-11) : étages ajoutés au-dessus du plus
/// haut niveau jusqu'à `count` niveaux hors sol, puis une cave sous le rez-de-chaussée si elle
/// est demandée et absente. Hauteurs reprises du rez-de-chaussée (décision du 2026-12-19 : celles
/// du profil pays, qui n'en fixe pas d'autres aujourd'hui).
fn add_levels(ws: &Workspace, p: &mut Project, want: &NewLevels) {
    use plancraft_model::{Level, LevelKind, Slab};
    let Some(model) = p
        .levels
        .iter()
        .find(|l| l.kind == LevelKind::GroundFloor)
        .or_else(|| p.levels.first())
        .cloned()
    else {
        return;
    };
    let blank = |id, name: String, kind, elevation| {
        let mut l = model.clone();
        (l.id, l.name, l.kind, l.elevation) = (id, name, kind, elevation);
        l.slabs = vec![Slab::for_level(id)];
        l.walls.clear();
        l.rooms.clear();
        l.room_counter = 0;
        l.slab_openings.clear();
        l.stairs.clear();
        l.electrical_devices.clear();
        l.objects.clear();
        l.underlays.clear();
        l.takeoff_shapes.clear();
        l.pipes.clear();
        l.cabinets.clear();
        l.roofs.clear();
        l.sketch_blocks.clear();
        l.worktops.clear();
        l.appliances.clear();
        l.hvac.clear();
        l
    };
    let lang = plancraft_model::primary_language(&p.language).to_owned();
    let name = |key: &str, n: Option<u8>| {
        let mut args = serde_json::Map::new();
        if let Some(n) = n {
            args.insert("n".into(), n.into());
        }
        crate::i18n::translate(&lang, key, &args)
    };
    let above = |l: &Level| l.elevation >= model.elevation - 1e-6;
    let mut count = p.levels.iter().filter(|l| above(l)).count();
    while count < usize::from(want.count) {
        let top = p
            .levels
            .iter()
            .map(Level::top)
            .fold(f64::NEG_INFINITY, f64::max);
        let n = count as u8;
        let level = blank(
            ws.new_id(),
            name("level-name-storey", Some(n)),
            LevelKind::Storey,
            top,
        );
        p.levels.push(level);
        count += 1;
    }
    if want.basement && !p.levels.iter().any(|l| !above(l)) {
        let level = blank(
            ws.new_id(),
            name("level-name-cellar", None),
            LevelKind::Cellar,
            model.elevation - model.storey_height,
        );
        p.levels.insert(0, level);
    }
}

// --- project.describe_schema -----------------------------------------------------------------

/// Entrée de `project.describe_schema` : aucun paramètre.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DescribeSchemaInput {}

/// Sortie de `project.describe_schema`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct DescribeSchemaOutput {
    /// Version courante du schéma de `project.json`.
    pub schema_version: u32,
    /// Schéma JSON Schema 2020-12 de `project.json`.
    pub schema: Value,
}

pub struct ProjectDescribeSchema;
impl CommandInfo for ProjectDescribeSchema {
    type Input = DescribeSchemaInput;
    type Output = DescribeSchemaOutput;
    const NAME: &'static str = "project.describe_schema";
    const SUMMARY_KEY: &'static str = "project-describe-schema-summary";
}
impl Query<Workspace> for ProjectDescribeSchema {
    fn run(
        &self,
        _: DescribeSchemaInput,
        _: &Workspace,
    ) -> Result<DescribeSchemaOutput, CommandError> {
        Ok(DescribeSchemaOutput {
            schema_version: SCHEMA_VERSION,
            schema: project_schema(),
        })
    }
}

/// Enregistre les commandes du projet.
pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_session(ProjectNew)?;
    reg.register_query(ProjectDescribeSchema)?;
    crate::file::register(reg)?;
    crate::autosave::register(reg)?;
    crate::kept::register(reg)?;
    crate::recovery::register(reg)?;

    crate::level::register(reg)?;
    crate::view::register(reg)?;
    crate::view3d::register(reg)?;
    crate::saved_view::register(reg)?;
    crate::phase::register(reg)?;
    crate::wall::register(reg)?;
    crate::walltype::register(reg)?;
    crate::partition::register(reg)?;
    crate::lining::register(reg)?;
    crate::opening::register(reg)?;
    crate::room::register(reg)?;
    crate::slab::register(reg)?;
    crate::rules::register(reg)?;
    crate::locale::register(reg)?;
    crate::i18n_catalog::register(reg)?;
    crate::ceiling::register(reg)?;
    crate::io::register(reg)?;
    crate::issue::register(reg)?;
    crate::sh3d::register(reg)?;
    crate::surface::register(reg)?;
    crate::lot::register(reg)?;
    crate::shares::register(reg)?;
    crate::carrez::register(reg)?;
    crate::planning_area::register(reg)?;
    crate::decency::register(reg)?;
    crate::slab_opening::register(reg)?;
    crate::stair::register(reg)?;
    crate::elec::register(reg)?;
    crate::elec_link::register(reg)?;
    crate::elec_route::register(reg)?;
    crate::elec_circuit::register(reg)?;
    crate::hvac::register(reg)?;
    crate::thermal::register(reg)?;
    crate::thermal_check::register(reg)?;
    crate::ventilation::register(reg)?;
    crate::library::register(reg)?;
    crate::object::register(reg)?;
    crate::replace::register(reg)?;
    crate::plumbing::register(reg)?;
    crate::pipe::register(reg)?;
    crate::kitchen::register(reg)?;
    crate::roof::register(reg)?;
    crate::roof_opening::register(reg)?;
    crate::framing::register(reg)?;
    crate::imported::register_commands(reg)?;
    crate::mode::register(reg)?;
    crate::ui_layout::register(reg)?;
    crate::snap::register(reg)?;
    crate::ui_views::register(reg)?;
    crate::visibility::register(reg)?;
    crate::tree::register(reg)?;
    crate::theme::register(reg)?;
    crate::about::register(reg)?;
    crate::language::register(reg)?;
    crate::prefs::register(reg)?;
    crate::keymap::register(reg)?;
    crate::recent::register(reg)?;
    crate::icon::register(reg)?;
    crate::block::register(reg)?;
    crate::describe::register(reg)?;
    crate::layer::register(reg)?;
    crate::template::register(reg)?;
    crate::sample::register(reg)?;
    crate::regulatory::register(reg)?;
    crate::elevation::register(reg)?;
    crate::section::register(reg)?;
    crate::structure_ui::register(reg)?;
    crate::sheet::register(reg)?;
    crate::titleblock::register(reg)?;
    crate::defect::register(reg)?;
    crate::description::register(reg)?;
    crate::diagnostic::register(reg)?;
    crate::site::register(reg)?;
    crate::cadastre::register(reg)?;
    crate::siteplan::register(reg)?;
    crate::sun::register(reg)?;
    crate::dimension::register(reg)?;
    crate::annotation::register(reg)?;
    crate::notes::register(reg)?;
    crate::material::register(reg)?;
    crate::takeoff::register(reg)?;
    crate::takeoff_shape::register(reg)?;
    crate::pricebook::register(reg)?;
    crate::estimate::register(reg)?;
    crate::table_export::register(reg)?;
    crate::schedule::register(reg)?;
    crate::proposal::register(reg)?;
    crate::assistant::register(reg)?;
    crate::underlay::register(reg)?;
    crate::trace::register(reg)?;
    crate::sketch::register(reg)?;
    crate::survey::register(reg)?;
    crate::variant::register(reg)?;
    crate::dxf::register(reg)?;
    crate::selection::register(reg)?;
    crate::edit::register(reg)?;
    crate::edit_move::register(reg)?;
    crate::active_tool::register(reg)?;
    crate::checks::register(reg)?;
    crate::history::register(reg)?;
    crate::audit::register(reg)?;
    crate::help::register(reg)
}

/// Registre complet de PlanCraft : commandes intégrées et commandes métier.
/// L'interface, la CLI et le serveur MCP l'utilisent tous (INV-2).
pub fn registry() -> Registry<Workspace> {
    let mut reg = Registry::new();
    register(&mut reg).expect("commandes du projet valides");
    // Outils de l'interface (S14.9) : une déclaration invalide arrête la construction.
    reg.declare_tools(crate::tools::TOOLS)
        .unwrap_or_else(|e| panic!("outils du registre invalides : {} {:?}", e.code, e.params));
    reg
}

/// Conversion d'une erreur de lecture du format en erreur de commande.
pub fn format_error(e: plancraft_model::FormatError) -> CommandError {
    let field = if e.path.is_empty() {
        "/".to_owned()
    } else {
        e.path.clone()
    };
    let mut err = CommandError::new(e.code)
        .at(e.path)
        .param("field", field)
        .param("detail", e.detail);
    if let Some(v) = e.found_version {
        err = err.param("found", v).param("supported", SCHEMA_VERSION);
    }
    err
}
