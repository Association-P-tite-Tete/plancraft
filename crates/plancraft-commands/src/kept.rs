//! Travail mis de côté (`projects/<project_id>/archives/<ms>-kept.plancraft`) : récupérations
//! abandonnées ou jamais reprises (S01.7, S25.10). La limite du nombre d'archives ne les efface
//! pas : l'utilisateur les voit, les rouvre par `archive.restore` ou les supprime ici, tous projets
//! confondus et sans ouvrir de projet.

use plancraft_model::{format_utc_millis, read_archive, ProjectId, Timestamp};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::autosave::{archive_key, archive_ms, archives, PROJECTS_DIR};
use crate::command::Example;
use crate::file::Nothing;
use crate::project::{IoError, Workspace};
use crate::{CommandError, CommandInfo, Query, Registry, Session};

/// Commandes réservées à l'interface : supprimer ne s'annule pas.
pub const INTERFACE_ONLY: &[&str] = &["archive.delete"];

// --- archive.kept ----------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KeptInput {}

#[derive(Debug, Serialize, JsonSchema)]
pub struct KeptArchive {
    pub project_id: ProjectId,
    pub archive_id: String,
    /// Nom du projet dans l'archive (vide si elle est illisible).
    pub name: String,
    /// Date du travail (UTC) ; illisible, date où il a été mis de côté.
    pub at: Timestamp,
    /// Taille en octets.
    pub bytes: u64,
    /// Illisible : gardée quand même.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unreadable: bool,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct KeptOutput {
    /// Du plus récent au plus ancien.
    pub items: Vec<KeptArchive>,
}

pub struct ArchiveKept;
impl CommandInfo for ArchiveKept {
    type Input = KeptInput;
    type Output = KeptOutput;
    const NAME: &'static str = "archive.kept";
    const SUMMARY_KEY: &'static str = "archive-kept-summary";
    const EXAMPLES: &'static [Example] = &[Example {
        input: "{}",
        output: r#"{"items": []}"#,
    }];
    const ERRORS: &'static [&'static str] = &["io_error"];
}
impl Query<Workspace> for ArchiveKept {
    fn run(&self, _: KeptInput, ws: &Workspace) -> Result<KeptOutput, CommandError> {
        let env = ws.env();
        let mut items = Vec::new();
        let folders = env.data_folders(PROJECTS_DIR);
        for name in folders.map_err(IoError::into_command_error)? {
            let Ok(project_id) = name.parse::<ProjectId>() else {
                continue;
            };
            for (archive_id, bytes) in archives(env, project_id, true).unwrap_or_default() {
                let read = env.data_read(&archive_key(project_id, &archive_id));
                let read = read.ok().and_then(|b| read_archive(&b).ok());
                let set_aside = archive_ms(&archive_id).unwrap_or(0);
                items.push(KeptArchive {
                    project_id,
                    unreadable: read.is_none(),
                    at: read.as_ref().map_or_else(
                        || Timestamp(format_utc_millis(set_aside)),
                        |a| a.manifest.saved_at.clone(),
                    ),
                    name: read.map(|a| a.project.name).unwrap_or_default(),
                    archive_id,
                    bytes,
                });
            }
        }
        items.sort_by(|a, b| b.at.cmp(&a.at));
        Ok(KeptOutput { items })
    }
}

// --- archive.delete --------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    pub project_id: ProjectId,
    /// Archive de `archive.kept` ou `archive.list`.
    pub archive_id: String,
}

pub struct ArchiveDelete;
impl CommandInfo for ArchiveDelete {
    type Input = DeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "archive.delete";
    const SUMMARY_KEY: &'static str = "archive-delete-summary";
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"project_id": "018f0000-0000-7000-8000-000000000001", "archive_id": "001796630400000-kept"}"#,
        output: "{}",
    }];
    const ERRORS: &'static [&'static str] = &["archive_not_found", "io_error"];
}
impl Session<Workspace> for ArchiveDelete {
    /// Une archive déjà supprimée n'est pas une erreur.
    fn run(&self, input: DeleteInput, ws: &mut Workspace) -> Result<Nothing, CommandError> {
        if archive_ms(&input.archive_id).is_none() {
            return Err(crate::autosave::not_found(&input.archive_id));
        }
        let key = archive_key(input.project_id, &input.archive_id);
        let deleted = ws.env().data_delete(&key);
        deleted.map_err(IoError::into_command_error)?;
        Ok(Nothing {})
    }
}

pub(crate) fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(ArchiveKept)?;
    reg.register_session(ArchiveDelete)
}
