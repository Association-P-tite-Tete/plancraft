//! Récupération après plantage et rapport d'incident local (S25.10).
//!
//! - Marque de session `session.lock` dans le stockage de l'application : posée au démarrage de
//!   l'application, retirée à sa fermeture normale ; trouvée au démarrage suivant, elle signale
//!   un arrêt non propre (REQ-01, REQ-02).
//! - Fiche `recoveries/<project_id>.json` (`<project_id>.<n>.json` pour les suivantes) à côté de chaque récupération écrite par
//!   `autosave.tick` (S01.7) : chemin d'origine du projet. Une récupération dont la fiche manque
//!   est listée quand même. La récupération elle-même ne change ni de format ni de place.
//! - `recovery.list`, `recovery.open`, `recovery.discard` : reprendre ou abandonner ; une
//!   récupération abandonnée devient une archive datée, jamais effacée par la limite du nombre
//!   d'archives (REQ-05).
//! - Crochet de panique ([`install_panic_hook`]) posé par l'hôte (bureau, CLI) : rapport
//!   `crash/<ms>.txt` sans données personnelles (REQ-06, REQ-07), jamais envoyé (REQ-08) ;
//!   `crash.report` les liste.

use std::collections::BTreeSet;
use std::sync::Mutex;

use plancraft_model::{format_utc_millis, read_archive, OpenedArchive, ProjectId, Timestamp};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::autosave::{places, slot_number, Claim, Place, FIRST_SLOT, PROJECTS_DIR};
use crate::file::{load_document, Warning};
use crate::history::HISTORY_FILE;
use crate::project::{Env, IoError, Workspace};
use crate::{CommandError, CommandInfo, Query, Registry, Session};

/// Marque de session, relative au stockage de l'application.
pub const SESSION_LOCK: &str = "session.lock";
/// Dossier des fiches de récupération.
const INDEX_DIR: &str = "recoveries";
/// Dossier des rapports d'incident.
pub const CRASH_DIR: &str = "crash";
/// Nombre de commandes gardées pour le rapport d'incident.
pub const RECENT_COMMANDS: usize = 50;
/// Commandes réservées à l'interface : absentes des outils MCP (exposition de la story).
pub const INTERFACE_ONLY: &[&str] = &["recovery.open", "recovery.discard", "crash.report"];
/// Formulaire de ticket du dépôt pour signaler un incident (REQ-09).
pub const ISSUE_FORM: &str =
    "https://github.com/Association-P-tite-Tete/plancraft/issues/new?template=incident.yml";

fn index_key(at: Place) -> String {
    let id = at.id;
    match at.slot {
        FIRST_SLOT => format!("{INDEX_DIR}/{id}.json"),
        n => format!("{INDEX_DIR}/{id}.{n}.json"),
    }
}

/// Place de la récupération d'une fiche, d'après sa clé.
fn indexed(key: &str) -> Option<Place> {
    let name = key.strip_prefix(&format!("{INDEX_DIR}/"))?;
    let name = name.strip_suffix(".json")?;
    let (id, slot) = match name.split_once('.') {
        Some((id, slot)) => (id, slot_number(slot)?),
        None => (name, FIRST_SLOT),
    };
    let id = id.parse().ok()?;
    Some(Place { id, slot })
}

/// Fiche d'une récupération : de quel fichier elle reprend le travail.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct IndexEntry {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    path: Option<String>,
}

/// Lit la fiche d'une récupération ; `None` si elle manque, est refusée ou abîmée : le fichier
/// d'origine est alors inconnu, ce qu'une fiche vide ferait oublier.
fn read_entry(env: &dyn Env, at: Place) -> Option<IndexEntry> {
    serde_json::from_slice(&env.data_read(&index_key(at)).ok()?).ok()
}

/// Recopie la fiche de la récupération `from` pour `to` ; rien si elle manque.
pub(crate) fn copy_note(env: &dyn Env, from: Place, to: Place) -> Result<(), IoError> {
    match env.data_read(&index_key(from)) {
        Ok(bytes) => env.data_write(&index_key(to), &bytes),
        Err(e) if e.code == "file_not_found" => Ok(()),
        Err(e) => Err(e),
    }
}

/// Écrit la fiche d'une récupération (appelé par la sauvegarde automatique, avant elle).
pub(crate) fn note_recovery(env: &dyn Env, at: Place, path: Option<&str>) -> Result<(), IoError> {
    let entry = IndexEntry {
        path: path.map(str::to_owned),
    };
    let bytes = serde_json::to_vec(&entry).unwrap_or_default();
    env.data_write(&index_key(at), &bytes)
}

/// Retire la fiche d'une récupération (projet enregistré, fermé ou récupération abandonnée).
pub(crate) fn forget(ws: &Workspace, at: Place) {
    let _ = ws.env().data_delete(&index_key(at));
}

// --- Marque de session (REQ-02) --------------------------------------------------------------

/// Démarrage de l'application : note si la session précédente s'est mal terminée (marque
/// trouvée), puis pose la marque. Rend `true` après un arrêt non propre.
pub fn begin_session(ws: &mut Workspace) -> bool {
    let env = ws.env();
    let unclean = env.data_read(SESSION_LOCK).is_ok();
    let stamp = format!("{}\n", env.now_millis());
    let _ = env.data_write(SESSION_LOCK, stamp.as_bytes());
    ws.unclean_exit = unclean;
    unclean
}

/// Fermeture normale de l'application : retire la marque.
pub fn end_session(ws: &Workspace) {
    let _ = ws.env().data_delete(SESSION_LOCK);
}

// --- recovery.list ---------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {}

#[derive(Debug, Serialize, JsonSchema)]
pub struct RecoveryItem {
    pub project_id: ProjectId,
    /// Numéro de la récupération, à redonner à `recovery.open` et `recovery.discard` : un projet
    /// ouvert plusieurs fois en a plusieurs.
    pub slot: u32,
    /// Nom du projet dans la récupération (vide si elle est illisible).
    pub name: String,
    /// Fichier du projet que la récupération reprend ; absent pour un projet jamais enregistré.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Date de la récupération (UTC) ; absente si elle est illisible.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saved_at: Option<Timestamp>,
    /// Plus récente que le fichier du projet (ou fichier absent).
    pub newer_than_file: bool,
    /// Pas plus récente que son fichier, mais avec du travail qu'il ne contient pas : ce projet était
    /// ouvert deux fois, et l'autre a été enregistré après.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub missing_from_file: bool,
    /// Tenue par un autre programme où ce projet est ouvert : ni à reprendre, ni à abandonner.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub in_use: bool,
    /// Récupération illisible : gardée, à ouvrir à la main depuis son dossier (REQ-10).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unreadable: bool,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    pub items: Vec<RecoveryItem>,
    /// La session précédente ne s'est pas terminée normalement (marque de session trouvée).
    pub unclean_exit: bool,
}

pub struct RecoveryList;
impl CommandInfo for RecoveryList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "recovery.list";
    const SUMMARY_KEY: &'static str = "recovery-list-summary";
    const ERRORS: &'static [&'static str] = &["io_error"];
}
impl Query<Workspace> for RecoveryList {
    fn run(&self, _: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let env = ws.env();
        let mut items = Vec::new();
        // Dossier des fiches refusé : une liste vide ferait croire qu'il n'y a rien à reprendre.
        let sheets = env
            .data_list(INDEX_DIR)
            .map_err(IoError::into_command_error)?;
        let mut found: BTreeSet<Place> =
            sheets.iter().filter_map(|(key, _)| indexed(key)).collect();
        // Récupération dont la fiche manque : c'est peut-être le seul exemplaire du travail.
        let folders = match env.data_folders(PROJECTS_DIR) {
            Err(e) if found.is_empty() => return Err(e.into_command_error()),
            folders => folders.unwrap_or_default(),
        };
        let ids = folders.iter().filter_map(|name| name.parse().ok());
        found.extend(ids.flat_map(|id| places(env, id)));
        for at in found {
            let archive = match crate::autosave::read_recovery(env, at) {
                Ok(bytes) => read_archive(&bytes).ok(),
                // Fiche sans récupération (arrêt entre les deux écritures) : ignorée, jamais
                // retirée ici, car un dossier absent un moment donne la même réponse.
                Err(e) if e.code == "file_not_found" => continue,
                // Présente mais refusée par le stockage : signalée comme illisible (REQ-10).
                Err(_) => None,
            };
            let unreadable = archive.is_none();
            // Fiche absente ou refusée : le travail se reprend quand même, sans son fichier.
            let entry = read_entry(env, at).unwrap_or_default();
            let saved_at = archive.as_ref().map(|a| a.manifest.saved_at.clone());
            let file = entry
                .path
                .as_deref()
                .and_then(|p| env.read_file(p).ok())
                .and_then(|b| read_archive(&b).ok());
            let file_saved = file.as_ref().map(|a| a.manifest.saved_at.clone());
            let newer_than_file = match (&saved_at, &file_saved) {
                (Some(r), Some(f)) => r > f,
                _ => true,
            };
            let missing_from_file = match (&archive, &file) {
                (Some(r), Some(f)) if !newer_than_file => unsaved_work(r, f),
                _ => false,
            };
            items.push(RecoveryItem {
                project_id: at.id,
                slot: at.slot,
                name: archive
                    .as_ref()
                    .map(|a| a.project.name.clone())
                    .unwrap_or_default(),
                path: entry.path,
                saved_at,
                newer_than_file,
                missing_from_file,
                in_use: crate::autosave::in_use(ws, at),
                unreadable,
            });
        }
        items.sort_by(|a, b| b.saved_at.cmp(&a.saved_at));
        Ok(ListOutput {
            items,
            unclean_exit: ws.unclean_exit,
        })
    }
}

// --- recovery.open ---------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OpenInput {
    pub project_id: ProjectId,
    /// Récupération visée (`recovery.list`) ; absente : la première.
    #[serde(default = "first_slot")]
    #[schemars(range(min = 1))]
    pub slot: u32,
    /// Lire seulement, pour comparer : la récupération reste à reprendre ou à abandonner, et le
    /// document n'est pas marqué modifié.
    #[serde(default)]
    pub preview: bool,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct OpenOutput {
    /// Document ouvert depuis la récupération, modifié et lié au fichier d'origine.
    pub doc: String,
    pub warnings: Vec<Warning>,
}

pub struct RecoveryOpen;
impl CommandInfo for RecoveryOpen {
    type Input = OpenInput;
    type Output = OpenOutput;
    const NAME: &'static str = "recovery.open";
    const SUMMARY_KEY: &'static str = "recovery-open-summary";
    const ERRORS: &'static [&'static str] = &[
        "recovery_not_found",
        "recovery_in_use",
        "recovery_unreadable",
    ];
}
impl Session<Workspace> for RecoveryOpen {
    fn run(&self, input: OpenInput, ws: &mut Workspace) -> Result<OpenOutput, CommandError> {
        let id = input.project_id;
        let (at, claim) = free_place(ws, id, input.slot)?;
        let key = at.key();
        // Déplacement refusé : la récupération se lit où elle est.
        let _ = crate::autosave::settle(ws.env(), at);
        let bytes = crate::autosave::read_recovery(ws.env(), at).map_err(|e| unread(id, &e))?;
        // Illisible (REQ-10) : rien n'est retiré, le dossier est donné pour l'ouvrir à la main.
        let (mut document, mut warnings, _, _) =
            load_document(&bytes, &key).map_err(|e| unreadable(id, &e.code))?;
        // Lié au chemin d'origine, sans l'écrire (REQ-04) : « Enregistrer » le fera. Fiche absente ou
        // refusée, ou chemin d'une récupération ouverte à la main : le travail s'ouvre sans fichier.
        document.path = match read_entry(ws.env(), at) {
            Some(entry) => entry.path,
            None => {
                warnings.push(crate::file::path_unknown());
                None
            }
        };
        if document
            .path
            .as_deref()
            .is_some_and(|p| crate::autosave::is_stored(ws, p))
        {
            document.path = None;
            warnings.push(crate::file::path_unknown());
        }
        let doc = ws.insert(document);
        if !input.preview {
            ws.touch(&doc);
            crate::autosave::recovered(ws, &doc, at, claim);
        }
        Ok(OpenOutput { doc, warnings })
    }
}

// --- recovery.discard ------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DiscardInput {
    pub project_id: ProjectId,
    /// Récupération visée (`recovery.list`) ; absente : la première.
    #[serde(default = "first_slot")]
    #[schemars(range(min = 1))]
    pub slot: u32,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct DiscardOutput {
    /// Archive datée où la récupération a été rangée (`archive.restore` la rouvre).
    pub archived_as: String,
}

pub struct RecoveryDiscard;
impl CommandInfo for RecoveryDiscard {
    type Input = DiscardInput;
    type Output = DiscardOutput;
    const NAME: &'static str = "recovery.discard";
    const SUMMARY_KEY: &'static str = "recovery-discard-summary";
    const ERRORS: &'static [&'static str] = &["recovery_not_found", "recovery_in_use", "io_error"];
}
impl Session<Workspace> for RecoveryDiscard {
    fn run(&self, input: DiscardInput, ws: &mut Workspace) -> Result<DiscardOutput, CommandError> {
        let id = input.project_id;
        // Gardée jusqu'à la fin : relâchée avant l'effacement, un autre programme pourrait y écrire.
        let (at, _claim) = free_place(ws, id, input.slot)?;
        // Archive datée (REQ-05) que la limite du nombre d'archives n'efface pas.
        let archived_as = crate::autosave::archive_recovery(ws.env(), at)
            .map_err(IoError::into_command_error)?
            .ok_or_else(|| not_found(id))?;
        crate::autosave::forget_recovery(ws, at);
        Ok(DiscardOutput { archived_as })
    }
}

fn first_slot() -> u32 {
    FIRST_SLOT
}

/// Place demandée et sa réservation, si aucun autre programme ne la tient.
fn free_place(ws: &Workspace, id: ProjectId, slot: u32) -> Result<(Place, Claim), CommandError> {
    let at = Place { id, slot };
    let claim = crate::autosave::claim(ws, at).ok_or_else(|| busy(id).at("/project_id"))?;
    Ok((at, claim))
}

/// Récupération tenue par un autre programme où le projet est ouvert.
pub(crate) fn busy(id: ProjectId) -> CommandError {
    CommandError::new("recovery_in_use").param("project_id", id.to_string())
}

/// La récupération contient des opérations que le fichier n'a pas.
pub(crate) fn unsaved_work(recovery: &OpenedArchive, file: &OpenedArchive) -> bool {
    let applied = |a: &OpenedArchive| -> BTreeSet<String> {
        let jsonl = a.extra.get(HISTORY_FILE).map(Vec::as_slice);
        crate::history::applied_ids(jsonl.unwrap_or_default())
    };
    !applied(recovery).is_subset(&applied(file))
}

fn not_found(id: ProjectId) -> CommandError {
    CommandError::new("recovery_not_found")
        .param("project_id", id.to_string())
        .at("/project_id")
}

fn unreadable(id: ProjectId, cause: &str) -> CommandError {
    CommandError::new("recovery_unreadable")
        .param("project_id", id.to_string())
        .param("folder", format!("projects/{id}"))
        .param("cause", cause)
        .at("/project_id")
}

/// Lecture refusée : récupération absente, ou présente mais illisible pour l'instant.
fn unread(id: ProjectId, e: &IoError) -> CommandError {
    match e.code {
        "file_not_found" => not_found(id),
        code => unreadable(id, code),
    }
}

// --- crash.report ----------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReportInput {}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CrashReport {
    /// Clé du rapport dans le stockage de l'application (`crash/<ms>.txt`).
    pub path: String,
    pub created_at: Timestamp,
    /// Version de l'application qui a planté.
    pub version: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ReportOutput {
    /// Rapports écrits sur cet ordinateur, du plus récent au plus ancien. Rien n'est envoyé.
    pub reports: Vec<CrashReport>,
    /// Formulaire de ticket à préremplir pour signaler (le rapport est joint à la main).
    pub issue_url: String,
}

pub struct CrashReportList;
impl CommandInfo for CrashReportList {
    type Input = ReportInput;
    type Output = ReportOutput;
    const NAME: &'static str = "crash.report";
    const SUMMARY_KEY: &'static str = "crash-report-summary";
}
impl Query<Workspace> for CrashReportList {
    fn run(&self, _: ReportInput, ws: &Workspace) -> Result<ReportOutput, CommandError> {
        let env = ws.env();
        let mut reports: Vec<CrashReport> = env
            .data_list(CRASH_DIR)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(key, _)| {
                let name = key.strip_prefix(&format!("{CRASH_DIR}/"))?;
                let ms: i64 = name.strip_suffix(".txt")?.parse().ok()?;
                let text = env.data_read(&key).ok()?;
                let text = String::from_utf8_lossy(&text);
                let version = text
                    .lines()
                    .find_map(|l| l.strip_prefix("version: "))
                    .unwrap_or_default()
                    .to_owned();
                Some(CrashReport {
                    path: key,
                    created_at: Timestamp(format_utc_millis(ms)),
                    version,
                })
            })
            .collect();
        reports.reverse();
        let version = reports.first().map(|r| r.version.as_str()).unwrap_or("");
        Ok(ReportOutput {
            issue_url: issue_url(version, std::env::consts::OS),
            reports,
        })
    }
}

/// Formulaire de ticket prérempli (REQ-09) : version et système seulement ; aucun fichier
/// n'est envoyé, l'utilisateur joint le rapport lui-même.
pub fn issue_url(version: &str, os: &str) -> String {
    let enc = |s: &str| -> String {
        s.bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                    (b as char).to_string()
                }
                _ => format!("%{b:02X}"),
            })
            .collect()
    };
    format!(
        "{ISSUE_FORM}&labels=incident&version={}&os={}",
        enc(version),
        enc(os)
    )
}

// --- Journal des dernières commandes et rapport d'incident (REQ-06, REQ-07) -----------------

/// Dernières commandes exécutées (noms seulement, jamais les arguments) : anneau de taille
/// fixe, sans allocation, lu par le crochet de panique sans attendre (`try_lock`).
struct Recent {
    names: [&'static str; RECENT_COMMANDS],
    next: usize,
    len: usize,
}

static RECENT: Mutex<Recent> = Mutex::new(Recent {
    names: [""; RECENT_COMMANDS],
    next: 0,
    len: 0,
});

/// Note une commande exécutée (appelé par le registre).
pub(crate) fn note_command(name: &'static str) {
    if let Ok(mut r) = RECENT.try_lock() {
        let i = r.next;
        r.names[i] = name;
        r.next = (i + 1) % RECENT_COMMANDS;
        r.len = (r.len + 1).min(RECENT_COMMANDS);
    }
}

/// Dernières commandes, de la plus ancienne à la plus récente (vide si le journal est pris).
pub fn recent_commands() -> Vec<&'static str> {
    let Ok(r) = RECENT.try_lock() else {
        return Vec::new();
    };
    let start = (r.next + RECENT_COMMANDS - r.len) % RECENT_COMMANDS;
    (0..r.len)
        .map(|i| r.names[(start + i) % RECENT_COMMANDS])
        .collect()
}

/// Retire d'un texte ce qui pourrait désigner l'utilisateur (REQ-07) : chemins absolus,
/// textes entre guillemets (noms de projets, adresses, valeurs saisies), adresses
/// électroniques. Les messages des pannes du programme gardent leur sens sans eux.
pub fn scrub(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let closing = |c: char| match c {
        '"' => Some('"'),
        '\'' => Some('\''),
        '«' => Some('»'),
        '“' => Some('”'),
        '`' => Some('`'),
        _ => None,
    };
    let mut prev = ' ';
    while let Some(c) = chars.next() {
        if let Some(end) = closing(c) {
            // Apostrophe dans un mot (« l'index ») : gardée.
            if c == '\'' && prev.is_alphanumeric() {
                out.push(c);
                prev = c;
                continue;
            }
            for d in chars.by_ref() {
                if d == end {
                    break;
                }
            }
            out.push_str("<texte>");
            prev = '>';
            continue;
        }
        let drive = c.is_ascii_alphabetic() && chars.peek() == Some(&':');
        let starts_path =
            (c == '/' || c == '\\' || c == '~' || drive) && !prev.is_alphanumeric() && prev != '/';
        if starts_path {
            let mut token = String::from(c);
            while let Some(&d) = chars.peek() {
                if d.is_whitespace() || matches!(d, ',' | ';' | ')' | ']') {
                    break;
                }
                token.push(d);
                chars.next();
            }
            let pathish = token.len() > 2
                && (token.contains('/') || token.contains('\\'))
                && !(drive && token.len() <= 2);
            if pathish {
                // Fin de chemin « :ligne:colonne » gardée.
                out.push_str("<chemin>");
            } else {
                out.push_str(&token);
            }
            prev = '>';
            continue;
        }
        out.push(c);
        prev = c;
    }
    // Adresses électroniques.
    out.split(' ')
        .map(|w| {
            if w.contains('@') && w.contains('.') {
                "<adresse>"
            } else {
                w
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Pile d'appel réduite aux noms de fonctions (les chemins de fichiers sont retirés, REQ-07).
fn scrub_backtrace(bt: &str) -> String {
    bt.lines()
        .map(str::trim)
        .filter(|l| !l.starts_with("at "))
        .map(scrub)
        .collect::<Vec<_>>()
        .join("\n")
}

/// Texte du rapport d'incident (REQ-06, REQ-07) : version, système, message de la panne,
/// pile d'appel et dernières commandes, sans arguments ni contenu du projet.
pub fn crash_text(
    version: &str,
    created_ms: i64,
    message: &str,
    location: Option<(&str, u32)>,
    backtrace: &str,
    commands: &[&str],
) -> String {
    let mut t = String::new();
    // Marque de format du rapport (fichier technique, lu par crash.report).
    t.push_str("format: plancraft-crash-report/1\n");
    t.push_str(&format!("version: {version}\n"));
    t.push_str(&format!(
        "system: {} {}\n",
        std::env::consts::OS,
        std::env::consts::ARCH
    ));
    t.push_str(&format!("created_at: {}\n", format_utc_millis(created_ms)));
    t.push_str(&format!("message: {}\n", scrub(message)));
    if let Some((file, line)) = location {
        // Fichier source du programme, sans le dossier de la machine qui l'a compilé.
        let short = file.rsplit(['/', '\\']).next().unwrap_or(file);
        t.push_str(&format!("location: {short}:{line}\n"));
    }
    t.push_str(&format!("\ncommands ({}):\n", commands.len()));
    for c in commands {
        t.push_str(&format!("  {c}\n"));
    }
    t.push_str("\nbacktrace:\n");
    t.push_str(&scrub_backtrace(backtrace));
    t.push('\n');
    t
}

/// Appelé avec le chemin du rapport écrit (notification de l'interface).
#[cfg(not(target_arch = "wasm32"))]
pub type OnReport = Box<dyn Fn(&std::path::Path) + Send + Sync>;

/// Pose le crochet de panique de l'hôte (REQ-06) : écrit `crash/<ms>.txt` dans `data_dir`, puis
/// laisse le crochet précédent faire son travail. Aucun accès réseau (REQ-08). `on_report`
/// reçoit le chemin du rapport écrit (notification de l'interface).
#[cfg(not(target_arch = "wasm32"))]
pub fn install_panic_hook(
    data_dir: std::path::PathBuf,
    version: &'static str,
    on_report: Option<OnReport>,
) {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        let message = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| (*s).to_owned())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_default();
        let location = info.location().map(|l| (l.file(), l.line()));
        let backtrace = std::backtrace::Backtrace::force_capture().to_string();
        let text = crash_text(
            version,
            ms,
            &message,
            location,
            &backtrace,
            &recent_commands(),
        );
        let dir = data_dir.join(CRASH_DIR);
        let path = dir.join(format!("{ms}.txt"));
        if std::fs::create_dir_all(&dir).is_ok() && std::fs::write(&path, text).is_ok() {
            if let Some(f) = &on_report {
                f(&path);
            }
        }
        previous(info);
    }));
}

pub(crate) fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(RecoveryList)?;
    reg.register_session(RecoveryOpen)?;
    reg.register_session(RecoveryDiscard)?;
    reg.register_query(CrashReportList)
}
