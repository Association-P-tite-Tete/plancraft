//! Projets récents (S25.1) : `recent.list`, `recent.forget`.
//!
//! La liste est rangée dans le stockage de l'application, `preferences/recent.json`
//! (`{version: 1, items: [{path, name, opened_at}]}`), jamais dans le projet : un chemin récent
//! est une donnée personnelle du poste. `project.open` et `project.save` mettent le projet en
//! tête, sans doublon (REQ-03) ; au-delà de [`MAX`] entrées, la plus ancienne sort (décision du
//! 2026-12-19). La vignette de chaque récent (REQ-06) est gardée à côté,
//! `preferences/recent/<empreinte du chemin>.png`, copiée de l'archive à l'ouverture ou à
//! l'enregistrement : la liste se lit sans rouvrir les fichiers.
//!
//! Dans le navigateur (REQ-13), le stockage de l'application est celui de l'origine : la page le
//! garde et le rend au lancement suivant.

use base64::Engine;
use plancraft_model::{sha256_hex, Timestamp};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Example, Query, Registry, Session};

/// Entrée du stockage de l'application.
pub const RECENT_KEY: &str = "preferences/recent.json";
/// Dossier des vignettes des récents.
pub const THUMBNAIL_DIR: &str = "preferences/recent";
/// Nombre maximal de récents.
pub const MAX: usize = 20;
/// Version du fichier.
const VERSION: u32 = 1;

/// Projet récent enregistré.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Stored {
    path: String,
    name: String,
    opened_at: Timestamp,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct File {
    version: u32,
    #[serde(default)]
    items: Vec<Stored>,
}

fn load(ws: &Workspace) -> Vec<Stored> {
    ws.env()
        .data_read(RECENT_KEY)
        .ok()
        .and_then(|b| serde_json::from_slice::<File>(&b).ok())
        .map(|f| f.items)
        .unwrap_or_default()
}

fn save(ws: &Workspace, items: Vec<Stored>) -> Result<(), CommandError> {
    let bytes = serde_json::to_vec_pretty(&File {
        version: VERSION,
        items,
    })
    .expect("récents sérialisables");
    ws.env()
        .data_write(RECENT_KEY, &bytes)
        .map_err(|e| CommandError::new("storage_failed").param("path", e.path))
}

/// Clé de la vignette d'un chemin.
fn thumbnail_key(path: &str) -> String {
    format!("{THUMBNAIL_DIR}/{}.png", &sha256_hex(path.as_bytes())[..32])
}

/// Met `path` en tête des récents (REQ-03), avec sa vignette si l'archive en a une. Un stockage
/// indisponible ne fait pas échouer l'ouverture ni l'enregistrement : la liste n'est pas tenue.
pub(crate) fn touch(ws: &Workspace, path: &str, name: &str, thumbnail: Option<&[u8]>) {
    let mut items = load(ws);
    items.retain(|i| i.path != path);
    items.insert(
        0,
        Stored {
            path: path.to_owned(),
            name: name.to_owned(),
            opened_at: ws.now(),
        },
    );
    for old in items.drain(MAX.min(items.len())..) {
        let _ = ws.env().data_delete(&thumbnail_key(&old.path));
    }
    if save(ws, items).is_err() {
        return;
    }
    let key = thumbnail_key(path);
    let _ = match thumbnail {
        Some(png) => ws.env().data_write(&key, png),
        None => ws.env().data_delete(&key),
    };
}

// --- recent.list -----------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {}

/// Projet récent.
#[derive(Debug, Serialize, JsonSchema)]
pub struct RecentItem {
    /// Chemin du fichier `.plancraft`.
    pub path: String,
    /// Nom du projet à sa dernière ouverture ou son dernier enregistrement.
    pub name: String,
    /// Dernière ouverture ou dernier enregistrement.
    pub opened_at: Timestamp,
    /// Le fichier existe encore à ce chemin (REQ-04).
    pub exists: bool,
    /// Vignette PNG de 256 × 192 pixels, en base64 (REQ-06), si le fichier en avait une.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thumbnail: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    /// Au plus 20 projets, du plus récent au plus ancien.
    pub items: Vec<RecentItem>,
}

/// `recent.list` (REQ-02).
pub struct RecentList;
impl CommandInfo for RecentList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "recent.list";
    const SUMMARY_KEY: &'static str = "recent-list-summary";
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{}"#,
        output: r#"{"items": []}"#,
    }];
}

impl Query<Workspace> for RecentList {
    fn run(&self, _: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let env = ws.env();
        let b64 = base64::engine::general_purpose::STANDARD;
        let items = load(ws)
            .into_iter()
            .take(MAX)
            .map(|i| RecentItem {
                exists: env.file_exists(&i.path),
                thumbnail: env
                    .data_read(&thumbnail_key(&i.path))
                    .ok()
                    .map(|b| b64.encode(b)),
                path: i.path,
                name: i.name,
                opened_at: i.opened_at,
            })
            .collect();
        Ok(ListOutput { items })
    }
}

// --- recent.forget ---------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ForgetInput {
    /// Chemin à retirer des récents.
    #[schemars(length(min = 1))]
    pub path: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ForgetOutput {
    /// Le chemin était dans les récents.
    pub removed: bool,
}

/// `recent.forget` (REQ-05) : préférence du poste, hors projet et hors historique ; offerte à
/// l'interface et à la CLI, pas aux agents MCP.
pub struct RecentForget;
impl CommandInfo for RecentForget {
    type Input = ForgetInput;
    type Output = ForgetOutput;
    const NAME: &'static str = "recent.forget";
    const SUMMARY_KEY: &'static str = "recent-forget-summary";
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"path": "/projets/ancienne-maison.plancraft"}"#,
        output: r#"{"removed": false}"#,
    }];
    const ERRORS: &'static [&'static str] = &["invalid_input", "storage_failed"];
}

impl Session<Workspace> for RecentForget {
    fn run(&self, input: ForgetInput, ws: &mut Workspace) -> Result<ForgetOutput, CommandError> {
        let mut items = load(ws);
        let before = items.len();
        items.retain(|i| i.path != input.path);
        let removed = items.len() != before;
        if removed {
            save(ws, items)?;
            let _ = ws.env().data_delete(&thumbnail_key(&input.path));
        }
        crate::ui_views::forget(ws, &input.path);
        Ok(ForgetOutput { removed })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(RecentList)?;
    reg.register_session(RecentForget)
}
