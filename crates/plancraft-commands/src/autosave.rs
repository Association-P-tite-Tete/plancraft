//! Sauvegarde automatique et archives datées (S01.7).
//!
//! Tout est rangé dans le stockage de l'application fourni par l'hôte ([`Env::data_write`]),
//! par projet : `projects/<project_id>/recovery.plancraft` (récupération après un arrêt
//! brutal) et `projects/<project_id>/archives/<ms>.plancraft` (versions précédentes du fichier ;
//! `<ms>-kept.plancraft` : récupération mise de côté, jamais effacée).
//! Le fichier du projet n'est jamais écrit par la sauvegarde automatique (REQ-02).
//!
//! `autosave.tick`, appelée à intervalle régulier par le serveur MCP, écrit la récupération des
//! documents modifiés dont l'intervalle est écoulé, depuis un instantané du modèle, entre deux
//! commandes. L'application de bureau prend le même instantané ([`due`]) sur sa propre minuterie
//! et l'écrit sans retenir l'espace de travail.

use std::collections::BTreeMap;
use std::sync::Arc;

use plancraft_model::{
    format_utc_millis, read_archive, write_archive, Project, ProjectId, Timestamp,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::file::{load_document, Warning, APPLICATION};
use crate::history::History;
use crate::project::{Env, IoError, Workspace};
use crate::{CommandError, CommandInfo, Query, Registry, Session};

/// Identifiant de la récupération pour `archive.restore`.
pub const RECOVERY_ID: &str = "recovery";

/// Réglages de la sauvegarde automatique (préférences de l'application).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AutosaveSettings {
    /// Sauvegarde de récupération active (REQ-09).
    pub enabled: bool,
    /// Intervalle entre deux sauvegardes de récupération, en secondes (2 minutes par défaut).
    pub interval_s: u32,
    /// Nombre d'archives datées gardées par projet (REQ-06, 10 par défaut ; 0 : aucune).
    pub keep_archives: u32,
}

impl Default for AutosaveSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            interval_s: 120,
            keep_archives: 10,
        }
    }
}

fn project_dir(id: ProjectId) -> String {
    format!("projects/{id}")
}

fn recovery_key(id: ProjectId) -> String {
    format!("{}/recovery.plancraft", project_dir(id))
}

/// Récupération en cours d'écriture, tant que l'ancienne, illisible, n'est pas déplacée.
fn next_key(id: ProjectId) -> String {
    format!("{}/recovery-next.plancraft", project_dir(id))
}

/// Lit la récupération du projet ; si elle manque, celle qui allait prendre sa place quand
/// l'application s'est arrêtée.
pub(crate) fn read_recovery(env: &dyn Env, id: ProjectId) -> Result<Vec<u8>, IoError> {
    match env.data_read(&recovery_key(id)) {
        Err(e) if e.code == "file_not_found" => env.data_read(&next_key(id)).map_err(|_| e),
        read => read,
    }
}

/// Termine un remplacement interrompu par un arrêt brutal : la récupération prête prend la place
/// libre, ou part dans les archives si l'ancienne n'a pas bougé. Illisible elle aussi, elle se
/// déplace sans être lue : elle ne bloque pas les sauvegardes suivantes.
pub(crate) fn settle(env: &dyn Env, id: ProjectId) -> Result<(), IoError> {
    let (key, next) = (recovery_key(id), next_key(id));
    let read = env.data_read(&next);
    if matches!(&read, Err(e) if e.code == "file_not_found") {
        return Ok(());
    }
    if absent(env, &key) {
        return env.data_rename(&next, &key);
    }
    match read {
        Ok(bytes) => {
            store_archive(env, id, &bytes)?;
            env.data_delete(&next)
        }
        Err(_) => keep_unread(env, id, &next).map(|_| ()),
    }
}

fn absent(env: &dyn Env, key: &str) -> bool {
    matches!(env.data_read(key), Err(e) if e.code == "file_not_found")
}

/// Le fichier `path` est une récupération ou une archive : PlanCraft l'efface ou le remplace
/// lui-même, un projet n'y est jamais enregistré.
pub(crate) fn is_stored(ws: &Workspace, path: &str) -> bool {
    let key = ws.env().data_key(path);
    key.is_some_and(|k| k.starts_with("projects/"))
}

fn archives_dir(id: ProjectId) -> String {
    format!("{}/archives", project_dir(id))
}

fn archive_key(id: ProjectId, archive_id: &str) -> String {
    format!("{}/{archive_id}.plancraft", archives_dir(id))
}

fn warning(code: &str, e: &IoError) -> Warning {
    let mut params = serde_json::Map::new();
    params.insert("path".into(), e.path.clone().into());
    params.insert("detail".into(), e.detail.clone().into());
    Warning {
        code: code.to_owned(),
        message_key: format!("warning-{}", code.replace('_', "-")),
        params,
    }
}

/// Date d'enregistrement d'une archive (manifeste), `None` si illisible.
fn saved_at(bytes: &[u8]) -> Option<Timestamp> {
    read_archive(bytes).ok().map(|a| a.manifest.saved_at)
}

/// Date de la récupération du projet si elle est plus récente que `file_saved_at` (REQ-03). Lecture
/// refusée : rien n'est annoncé ici, car un hôte sans stockage répond de même ; `recovery.list` la
/// signale, et la sauvegarde suivante la range dans les archives.
pub(crate) fn recovery_newer_than(
    ws: &Workspace,
    project: &Project,
    file_saved_at: &Timestamp,
) -> Option<Timestamp> {
    let bytes = read_recovery(ws.env(), project.id).ok()?;
    saved_at(&bytes).filter(|at| at > file_saved_at)
}

/// Supprime la récupération du projet et sa fiche (S25.10). Un document ouvert du même projet,
/// encore modifié, en refait une.
pub(crate) fn forget_recovery(ws: &mut Workspace, id: ProjectId) {
    let _ = ws.env().data_delete(&recovery_key(id));
    crate::recovery::forget(ws, id);
    for d in ws.docs.values_mut().filter(|d| d.project.id == id) {
        let s = &mut d.save_state;
        s.owns_recovery = false;
        if s.modified() {
            s.recovered_revision = s.saved_revision;
        }
    }
}

/// Autre document ouvert du même projet, avec du travail non enregistré : la récupération peut
/// être la sienne.
fn shared(ws: &Workspace, doc: &str, id: ProjectId) -> bool {
    ws.docs
        .iter()
        .any(|(other, d)| other != doc && d.project.id == id && d.save_state.modified())
}

/// Document enregistré : sa récupération ne sert plus. Celle d'une session précédente, que
/// l'utilisateur n'a pas reprise, est d'abord rangée dans les archives : plus ancienne que le
/// fichier, elle ne serait plus proposée.
pub(crate) fn saved(ws: &mut Workspace, doc: &str) {
    let Some((id, owns)) = owner(ws, doc) else {
        return;
    };
    if shared(ws, doc, id) || (!owns && archive_recovery(ws.env(), id).is_err()) {
        return;
    }
    forget_recovery(ws, id);
}

/// Document sur le point d'être fermé normalement : sa récupération est retirée, jamais celle
/// d'une session précédente ni d'un autre document.
pub(crate) fn closing(ws: &mut Workspace, doc: &str) {
    if let Some((id, true)) = owner(ws, doc) {
        if !shared(ws, doc, id) {
            forget_recovery(ws, id);
        }
    }
}

fn owner(ws: &Workspace, doc: &str) -> Option<(ProjectId, bool)> {
    let d = ws.docs.get(doc)?;
    Some((d.project.id, d.save_state.owns_recovery))
}

/// Range la récupération présente dans les archives et rend l'identifiant de l'archive ; `None`
/// s'il n'y en a pas. Une récupération que le stockage refuse de lire y est déplacée telle quelle :
/// rien n'est perdu, et elle n'empêche pas les sauvegardes suivantes. Après une erreur, l'appelant
/// ne doit ni la remplacer ni la retirer.
pub(crate) fn archive_recovery(env: &dyn Env, id: ProjectId) -> Result<Option<String>, IoError> {
    let key = recovery_key(id);
    // Refusé : elle reste où elle est, et n'empêche pas de ranger l'autre.
    let _ = settle(env, id);
    match env.data_read(&key) {
        Ok(previous) => store_archive(env, id, &previous).map(Some),
        Err(e) if e.code == "file_not_found" => Ok(None),
        Err(_) => keep_unread(env, id, &key).map(Some),
    }
}

/// Déplace la récupération `key` dans les archives sans la lire ; rend l'identifiant de l'archive.
fn keep_unread(env: &dyn Env, id: ProjectId, key: &str) -> Result<String, IoError> {
    let archive_id = free_archive_id(env, &list(env, id)?) + KEPT;
    env.data_rename(key, &archive_key(id, &archive_id))?;
    Ok(archive_id)
}

/// Fin de l'identifiant d'une récupération mise de côté : elle porte un travail qui n'est peut-être
/// nulle part ailleurs, et ne compte pas dans le nombre d'archives gardées.
const KEPT: &str = "-kept";

/// Instant d'une archive, en ms ; `None` si `archive_id` n'en est pas un.
fn archive_ms(archive_id: &str) -> Option<i64> {
    let digits = archive_id.strip_suffix(KEPT).unwrap_or(archive_id);
    let valid = digits.len() == 15 && digits.bytes().all(|b| b.is_ascii_digit());
    valid.then(|| digits.parse().ok()).flatten()
}

/// Identifiant libre : instant en ms sur 15 chiffres (tri chronologique).
fn free_archive_id(env: &dyn Env, existing: &[(String, u64)]) -> String {
    let mut ms = env.now_millis().max(0);
    while existing.iter().any(|(a, _)| archive_ms(a) == Some(ms)) {
        ms += 1;
    }
    format!("{ms:015}")
}

/// Range `bytes`, travail jamais enregistré, comme archive datée du projet que la rétention
/// n'efface pas (récupération abandonnée, S25.10/REQ-05) ; rend son identifiant, celui de l'archive existante si le même
/// contenu y est déjà.
fn store_archive(env: &dyn Env, id: ProjectId, bytes: &[u8]) -> Result<String, IoError> {
    let existing = list(env, id)?;
    let same = |(a, size): &&(String, u64)| {
        a.ends_with(KEPT)
            && *size == bytes.len() as u64
            && env.data_read(&archive_key(id, a)).is_ok_and(|b| b == bytes)
    };
    if let Some((archive_id, _)) = existing.iter().find(same) {
        return Ok(archive_id.clone());
    }
    let archive_id = free_archive_id(env, &existing) + KEPT;
    env.data_write(&archive_key(id, &archive_id), bytes)?;
    Ok(archive_id)
}

/// Garde le contenu actuel de `path` comme archive datée, puis applique la rétention
/// (REQ-05, REQ-06). Un fichier absent (premier enregistrement) n'est pas une erreur ; une
/// autre erreur donne un avertissement `archive_failed`, l'enregistrement continue.
pub(crate) fn archive_previous(ws: &Workspace, id: ProjectId, path: &str) -> Result<(), Warning> {
    let keep = ws.autosave.keep_archives as usize;
    if keep == 0 {
        return Ok(());
    }
    let env = ws.env();
    let previous = match env.read_file(path) {
        Ok(b) => b,
        Err(e) if e.code == "file_not_found" => return Ok(()),
        Err(e) => return Err(warning("archive_failed", &e)),
    };
    let existing = list(env, id).map_err(|e| warning("archive_failed", &e))?;
    let archive_id = free_archive_id(env, &existing);
    env.data_write(&archive_key(id, &archive_id), &previous)
        .map_err(|e| warning("archive_failed", &e))?;
    let mut all = existing;
    all.push((archive_id, previous.len() as u64));
    all.retain(|(a, _)| !a.ends_with(KEPT));
    all.sort();
    let excess = all.len().saturating_sub(keep);
    for (old, _) in &all[..excess] {
        let _ = env.data_delete(&archive_key(id, old));
    }
    Ok(())
}

/// Archives d'un projet : (identifiant, taille), de la plus ancienne à la plus récente.
fn list(env: &dyn Env, id: ProjectId) -> Result<Vec<(String, u64)>, IoError> {
    let dir = archives_dir(id);
    let mut out: Vec<(String, u64)> = env
        .data_list(&dir)?
        .into_iter()
        .filter_map(|(key, size)| {
            let name = key.strip_prefix(&dir)?.trim_start_matches('/');
            let stem = name.strip_suffix(".plancraft")?;
            archive_ms(stem).map(|_| (stem.to_owned(), size))
        })
        .collect();
    out.sort();
    Ok(out)
}

// --- autosave.configure ----------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConfigureInput {
    pub enabled: Option<bool>,
    /// Intervalle en secondes (1 à 86 400).
    #[schemars(range(min = 1, max = 86400))]
    pub interval_s: Option<u32>,
    /// Archives gardées par projet (0 à 1 000), sans compter les récupérations mises de côté.
    #[schemars(range(max = 1000))]
    pub keep_archives: Option<u32>,
}

pub struct AutosaveConfigure;
impl CommandInfo for AutosaveConfigure {
    type Input = ConfigureInput;
    type Output = AutosaveSettings;
    const NAME: &'static str = "autosave.configure";
    const SUMMARY_KEY: &'static str = "autosave-configure-summary";
}
impl Session<Workspace> for AutosaveConfigure {
    fn run(
        &self,
        input: ConfigureInput,
        ws: &mut Workspace,
    ) -> Result<AutosaveSettings, CommandError> {
        let s = &mut ws.autosave;
        if let Some(v) = input.enabled {
            s.enabled = v;
        }
        if let Some(v) = input.interval_s {
            s.interval_s = v;
        }
        if let Some(v) = input.keep_archives {
            s.keep_archives = v;
        }
        Ok(s.clone())
    }
}

// --- autosave.tick ---------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TickInput {}

#[derive(Debug, Serialize, JsonSchema)]
pub struct TickOutput {
    /// Documents dont la récupération vient d'être écrite.
    pub written: Vec<String>,
    /// `autosave_failed` par écriture échouée (REQ-10) ; le travail continue.
    pub warnings: Vec<Warning>,
}

pub struct AutosaveTick;
impl CommandInfo for AutosaveTick {
    type Input = TickInput;
    type Output = TickOutput;
    const NAME: &'static str = "autosave.tick";
    const SUMMARY_KEY: &'static str = "autosave-tick-summary";
}
impl Session<Workspace> for AutosaveTick {
    fn run(&self, _: TickInput, ws: &mut Workspace) -> Result<TickOutput, CommandError> {
        let mut out = TickOutput {
            written: Vec::new(),
            warnings: Vec::new(),
        };
        for snapshot in due(ws) {
            match snapshot.write() {
                Ok(()) => {
                    snapshot.finish(ws);
                    out.written.push(snapshot.doc);
                }
                Err(w) => out.warnings.push(w),
            }
        }
        Ok(out)
    }
}

/// Document à sauvegarder, tel qu'il est entre deux commandes. Une application qui dessine prend
/// l'instantané ([`due`]) puis rend l'espace de travail pendant [`Snapshot::write`] : compresser un
/// gros projet n'arrête ni le dessin ni les commandes. [`Snapshot::finish`] clôt l'écriture.
pub struct Snapshot {
    pub doc: String,
    project: Project,
    assets: BTreeMap<String, Arc<Vec<u8>>>,
    history: Arc<History>,
    path: Option<String>,
    revision: u64,
    saved_revision: u64,
    taken_ms: i64,
    /// Une récupération déjà présente ne vient pas de ce document mais d'une session précédente.
    foreign: bool,
    env: Arc<dyn Env>,
}

/// Documents modifiés dont l'intervalle est écoulé ; aucun si la sauvegarde est désactivée. Un
/// geste en cours (groupe d'opérations ouvert) est attendu, un intervalle de plus au maximum.
pub fn due(ws: &Workspace) -> Vec<Snapshot> {
    if !ws.autosave.enabled {
        return Vec::new();
    }
    let taken_ms = ws.env().now_millis();
    let interval_ms = i64::from(ws.autosave.interval_s) * 1000;
    ws.docs
        .iter()
        .filter(|(_, d)| {
            let s = &d.save_state;
            let wait = interval_ms * if d.history.grouping() { 2 } else { 1 };
            s.modified()
                && s.revision != s.recovered_revision
                // Horloge reculée depuis : l'attente n'a plus de sens, on écrit.
                && !(0..wait).contains(&(taken_ms - s.dirty_since_ms))
        })
        .map(|(doc, d)| Snapshot::of(ws, doc, d))
        .collect()
}

/// Retire le document `doc` pour faire place à un autre, sans perdre son travail non enregistré :
/// il sera proposé au prochain démarrage. Si l'autre est le même projet, dont la récupération est
/// déjà prise, il va dans les archives. En cas d'échec, le document reste ouvert.
pub fn set_aside(ws: &mut Workspace, doc: &str) -> Result<(), Warning> {
    let Some(d) = ws.docs.get(doc) else {
        return Ok(());
    };
    if d.save_state.modified() {
        let snapshot = Snapshot::of(ws, doc, d);
        if shared(ws, doc, d.project.id) {
            let bytes = snapshot.bytes()?;
            store_archive(ws.env(), d.project.id, &bytes)
                .map_err(|e| snapshot.failed(e.path, e.detail))?;
        } else {
            snapshot.write()?;
        }
    } else {
        closing(ws, doc);
    }
    ws.docs.remove(doc);
    Ok(())
}

impl Snapshot {
    fn of(ws: &Workspace, doc: &str, d: &crate::project::Document) -> Self {
        Self {
            doc: doc.to_owned(),
            project: d.project.clone(),
            assets: d.assets.clone(),
            history: d.history.clone(),
            path: d.path.clone(),
            revision: d.save_state.revision,
            saved_revision: d.save_state.saved_revision,
            taken_ms: ws.env().now_millis(),
            foreign: !d.save_state.owns_recovery,
            env: ws.shared_env(),
        }
    }

    fn failed(&self, path: String, detail: String) -> Warning {
        let e = IoError {
            code: "io_error",
            path,
            detail,
        };
        let mut w = warning("autosave_failed", &e);
        w.params.insert("doc".into(), self.doc.clone().into());
        w
    }

    /// Archive du projet, historique compris.
    fn bytes(&self) -> Result<Vec<u8>, Warning> {
        let extra = self
            .history
            .to_files(&self.project, &self.assets, self.env.as_ref())
            .map_err(|e| self.failed(recovery_key(self.project.id), e.code))?;
        let at = Timestamp(format_utc_millis(self.taken_ms));
        Ok(write_archive(
            &self.project,
            &self.assets,
            &extra,
            APPLICATION,
            at,
        ))
    }

    /// Écrit la récupération et sa fiche (S25.10) ; `autosave_failed` si le stockage refuse ou si
    /// l'écriture s'interrompt : la minuterie continue.
    pub fn write(&self) -> Result<(), Warning> {
        let key = recovery_key(self.project.id);
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.write_to(&key)))
            .unwrap_or_else(|_| Err(self.failed(key, "panic".to_owned())))
    }

    fn write_to(&self, key: &str) -> Result<(), Warning> {
        let (env, id) = (self.env.as_ref(), self.project.id);
        let bytes = self.bytes()?;
        let mut unread = false;
        if self.foreign {
            // Récupération que l'utilisateur n'a pas reprise : gardée comme archive datée.
            let settled = settle(env, id);
            match env.data_read(key) {
                Ok(previous) => store_archive(env, id, &previous).map(|_| ()),
                Err(e) => {
                    unread = e.code != "file_not_found";
                    // Son remplacement écrit d'abord à la place de l'autre : il la faut libre.
                    if unread {
                        settled
                    } else {
                        Ok(())
                    }
                }
            }
            .map_err(|e| self.failed(e.path, e.detail))?;
        }
        let written = if unread {
            self.replace_unread(env, key, &bytes)
        } else {
            // La fiche d'abord : arrêté entre les deux, une fiche seule est ignorée, alors qu'une
            // récupération sans fiche ne serait jamais proposée.
            crate::recovery::note_recovery(env, id, self.path.as_deref())
                .and_then(|()| env.data_write(key, &bytes))
        };
        written.map_err(|e| self.failed(e.path, e.detail))
    }

    /// Remplace une récupération illisible, qui part dans les archives : la nouvelle est prête avant
    /// de déplacer l'ancienne, et un refus ensuite la remet en place. Il y en a toujours une à
    /// proposer.
    fn replace_unread(&self, env: &dyn Env, key: &str, bytes: &[u8]) -> Result<(), IoError> {
        let id = self.project.id;
        let next = next_key(id);
        let done = env.data_write(&next, bytes).and_then(|()| {
            let archive_id = keep_unread(env, id, key)?;
            crate::recovery::note_recovery(env, id, self.path.as_deref())
                .and_then(|()| env.data_rename(&next, key))
                .inspect_err(|_| {
                    let _ = env.data_rename(&archive_key(id, &archive_id), key);
                })
        });
        // L'ancienne n'a pas pu revenir : la nouvelle reste, elle est proposée à sa place.
        if done.is_err() && !absent(env, key) {
            let _ = env.data_delete(&next);
        }
        done
    }

    /// Note l'écriture dans le document. Enregistré ou fermé pendant ce temps, il n'a plus besoin
    /// de cette récupération, plus ancienne que son fichier : elle est retirée. Modifié de nouveau
    /// après l'enregistrement, il en aura une autre à l'intervalle suivant.
    pub fn finish(&self, ws: &mut Workspace) {
        let mut current = false;
        if let Some(d) = ws.docs.get_mut(&self.doc) {
            let s = &mut d.save_state;
            if s.modified() && s.saved_revision == self.saved_revision {
                current = true;
                s.recovered_revision = self.revision;
                s.owns_recovery = true;
                // Modifié pendant l'écriture : l'intervalle suivant court depuis l'instantané.
                if s.revision != self.revision {
                    s.dirty_since_ms = self.taken_ms;
                }
            }
        }
        // Le fichier contient cet instantané : le retirer n'emporte le travail de personne d'autre.
        if !current {
            forget_recovery(ws, self.project.id);
        }
    }
}

/// Document repris de sa récupération : la prochaine la remplace, sans la garder en archive.
pub(crate) fn recovered(ws: &mut Workspace, doc: &str) {
    if let Ok(d) = ws.doc_mut(doc) {
        d.save_state.owns_recovery = true;
    }
}

// --- archive.list ----------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Document dont on liste les archives.
    pub doc: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedArchive {
    pub archive_id: String,
    /// Date de l'archive (UTC).
    pub at: Timestamp,
    /// Taille en octets.
    pub bytes: u64,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    /// Archives datées, de la plus récente à la plus ancienne.
    pub archives: Vec<ListedArchive>,
}

pub struct ArchiveList;
impl CommandInfo for ArchiveList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "archive.list";
    const SUMMARY_KEY: &'static str = "archive-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}
impl Query<Workspace> for ArchiveList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let id = ws.doc(&input.doc)?.project.id;
        // Stockage absent ou illisible : aucune archive à proposer.
        let mut archives: Vec<ListedArchive> = list(ws.env(), id)
            .unwrap_or_default()
            .into_iter()
            .map(|(archive_id, bytes)| ListedArchive {
                at: Timestamp(format_utc_millis(archive_ms(&archive_id).unwrap_or(0))),
                archive_id,
                bytes,
            })
            .collect();
        archives.reverse();
        Ok(ListOutput { archives })
    }
}

// --- archive.restore -------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document dont on ouvre une archive.
    pub doc: String,
    /// Archive (`archive.list`) ou `recovery` pour la sauvegarde de récupération.
    pub archive_id: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct RestoreOutput {
    /// Nouveau document ouvert depuis l'archive.
    pub doc: String,
    pub warnings: Vec<Warning>,
}

pub struct ArchiveRestore;
impl CommandInfo for ArchiveRestore {
    type Input = RestoreInput;
    type Output = RestoreOutput;
    const NAME: &'static str = "archive.restore";
    const SUMMARY_KEY: &'static str = "archive-restore-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "archive_not_found",
        "io_error",
        "file_corrupted",
        "schema_too_new",
        "invalid_project",
    ];
}
impl Session<Workspace> for ArchiveRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<RestoreOutput, CommandError> {
        let source = ws.doc(&input.doc)?;
        let id = source.project.id;
        let recovery = input.archive_id == RECOVERY_ID;
        let key = if recovery {
            recovery_key(id)
        } else if archive_ms(&input.archive_id).is_some() {
            archive_key(id, &input.archive_id)
        } else {
            return Err(not_found(&input.archive_id));
        };
        let read = match recovery {
            true => {
                let _ = settle(ws.env(), id);
                read_recovery(ws.env(), id)
            }
            false => ws.env().data_read(&key),
        };
        let bytes = read.map_err(|e| match e.code {
            "file_not_found" => not_found(&input.archive_id),
            _ => e.into_command_error(),
        })?;
        let (mut document, warnings, _, _) = load_document(&bytes, &key)?;
        // La récupération reprend le travail sur le même fichier ; une archive datée s'ouvre
        // sans fichier, pour ne pas écraser la version courante par mégarde.
        if recovery {
            document.path = source.path.clone();
        }
        let doc = ws.insert(document);
        // Contenu jamais enregistré dans le fichier courant : à enregistrer.
        ws.touch(&doc);
        if recovery {
            recovered(ws, &doc);
        }
        Ok(RestoreOutput { doc, warnings })
    }
}

fn not_found(archive_id: &str) -> CommandError {
    CommandError::new("archive_not_found")
        .param("archive_id", archive_id.to_owned())
        .at("/archive_id")
}

pub(crate) fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_session(AutosaveConfigure)?;
    reg.register_session(AutosaveTick)?;
    reg.register_query(ArchiveList)?;
    reg.register_session(ArchiveRestore)
}
