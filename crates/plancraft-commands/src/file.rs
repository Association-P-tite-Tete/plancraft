//! Fichier `.plancraft` et ressources : `project.open`, `project.save`, `project.close`,
//! `asset.add`, `asset.remove` (S01.2).

use std::sync::Arc;

use base64::Engine;
use plancraft_io::underlay::UnderlayError;
use plancraft_model::{
    asset_extension, read_archive, sha256_hex, write_archive, ArchiveError, Asset, Timestamp,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::history::{History, HISTORY_BASE_FILE, HISTORY_BLOBS_DIR, HISTORY_FILE};
use crate::project::{format_error, Document, Workspace};
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Registry, Session};

/// Nom et version de l'application écrits dans `manifest.json`.
pub const APPLICATION: &str = concat!("PlanCraft ", env!("CARGO_PKG_VERSION"));

/// Sortie vide `{}`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Nothing {}

/// Avertissement non bloquant (ex. `asset_missing`), traduisible comme une erreur.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Warning {
    pub code: String,
    pub message_key: String,
    pub params: serde_json::Map<String, serde_json::Value>,
}

// --- project.open ----------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OpenInput {
    /// Chemin du fichier `.plancraft`.
    #[schemars(length(min = 1))]
    pub path: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct OpenOutput {
    /// Identifiant du document ouvert, à redonner à chaque commande sur ce projet.
    pub doc: String,
    /// Avertissements : une entrée `asset_missing` par ressource absente (S01.2/REQ-08), `poses_off_face`
    /// si des éléments adossés à un mur ne sont pas sur sa face finie (`lining.check`).
    pub warnings: Vec<Warning>,
}

pub struct ProjectOpen;
impl CommandInfo for ProjectOpen {
    type Input = OpenInput;
    type Output = OpenOutput;
    const NAME: &'static str = "project.open";
    const SUMMARY_KEY: &'static str = "project-open-summary";
    const ERRORS: &'static [&'static str] = &[
        "file_not_found",
        "file_corrupted",
        "schema_too_new",
        "invalid_project",
        "io_error",
    ];
}
impl Session<Workspace> for ProjectOpen {
    fn run(&self, input: OpenInput, ws: &mut Workspace) -> Result<OpenOutput, CommandError> {
        let bytes = ws
            .env()
            .read_file(&input.path)
            .map_err(|e| e.into_command_error())?;
        let (mut document, mut warnings, saved_at, thumbnail) = load_document(&bytes, &input.path)?;
        // S25.1/REQ-03 : le projet ouvert passe en tête des récents, avec sa vignette.
        // Récupération ou archive ouverte à la main : PlanCraft efface ou remplace ces fichiers, le
        // projet ne doit pas y rester.
        let stored = crate::autosave::is_stored(ws, &input.path);
        if stored {
            warnings.push(path_unknown());
        } else {
            crate::recent::touch(
                ws,
                &input.path,
                &document.project.name,
                thumbnail.as_deref(),
            );
            document.path = Some(input.path);
        }
        // S01.7/REQ-03 : récupération plus récente que le fichier, ou avec du travail qu'il n'a pas.
        if let Some((archive_id, at)) =
            crate::autosave::recovery_to_resume(ws, &document.project, &bytes, &saved_at)
        {
            let mut params = serde_json::Map::new();
            params.insert("archive_id".into(), archive_id.into());
            params.insert("at".into(), at.0.into());
            warnings.push(Warning {
                code: "recovery_available".into(),
                message_key: "warning-recovery-available".into(),
                params,
            });
        }
        let doc = ws.insert(document);
        if stored {
            ws.touch(&doc);
        }
        Ok(OpenOutput { doc, warnings })
    }
}

/// Avertissement `save_path_unknown` : le projet est ouvert sans son fichier.
pub(crate) fn path_unknown() -> Warning {
    Warning {
        code: "save_path_unknown".into(),
        message_key: "warning-save-path-unknown".into(),
        params: Default::default(),
    }
}

/// Document lu d'une archive : document, avertissements, date d'enregistrement, vignette.
pub(crate) type Loaded = (Document, Vec<Warning>, Timestamp, Option<Vec<u8>>);

/// Lit une archive `.plancraft` en document (sans chemin) : projet, ressources, historique,
/// avertissements, date d'enregistrement et vignette (S25.1). `label` nomme la source dans les
/// erreurs.
pub(crate) fn load_document(bytes: &[u8], label: &str) -> Result<Loaded, CommandError> {
    let corrupted = |detail: String| {
        CommandError::new("file_corrupted")
            .param("path", label.to_owned())
            .param("detail", detail)
    };
    let opened = read_archive(bytes).map_err(|e| match e {
        ArchiveError::Corrupted(detail) => corrupted(detail),
        ArchiveError::Format(f) => format_error(f),
    })?;
    let mut warnings: Vec<Warning> = opened
        .missing_assets
        .iter()
        .map(|id| {
            let mut params = serde_json::Map::new();
            params.insert("asset_id".into(), id.clone().into());
            if let Some(name) = opened.project.assets.get(id).and_then(|a| a.name.clone()) {
                params.insert("name".into(), name.into());
            }
            Warning {
                code: "asset_missing".into(),
                message_key: "warning-asset-missing".into(),
                params,
            }
        })
        .collect();
    warnings.extend(crate::lining_pose::warning(&opened.project));
    let history = History::from_files(
        &opened.project,
        opened.extra.get(HISTORY_BASE_FILE).map(Vec::as_slice),
        opened.extra.get(HISTORY_FILE).map(Vec::as_slice),
    )
    .map_err(corrupted)?;
    let mut assets = opened.assets;
    let mut extra = opened.extra;
    let thumbnail = extra.remove(crate::preview::THUMBNAIL_FILE);
    for (path, bytes) in extra {
        if let Some(id) = path.strip_prefix(HISTORY_BLOBS_DIR) {
            if sha256_hex(&bytes) != id {
                return Err(corrupted(format!("{path} : empreinte fausse")));
            }
            assets
                .entry(id.to_owned())
                .or_insert_with(|| Arc::new(bytes));
        }
    }
    let mut document = Document::new(opened.project);
    document.assets = assets;
    document.history = Arc::new(history);
    crate::imported::cache(&document);
    Ok((document, warnings, opened.manifest.saved_at, thumbnail))
}

// --- project.save ----------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SaveInput {
    /// Document à enregistrer.
    pub doc: String,
    /// Fichier cible ; par défaut celui du document (ouvert ou déjà enregistré).
    #[schemars(length(min = 1))]
    pub path: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SaveOutput {
    /// Fichier écrit.
    pub path: String,
    /// Taille de l'archive en octets.
    pub bytes: u64,
    /// Avertissements non bloquants : `archive_failed` si la version précédente n'a pas pu
    /// être gardée comme archive datée (S01.7).
    pub warnings: Vec<Warning>,
}

/// Fichier du document `doc` tel que `project.save` l'écrirait, avec sa vignette.
fn packed(ws: &Workspace, doc: &str) -> Result<(Vec<u8>, Vec<u8>), CommandError> {
    let d = ws.doc(doc)?;
    let mut extra = d.history.to_files(&d.project, &d.assets, ws.env())?;
    // S25.1/REQ-06 : vignette du plan, montrée par l'écran d'accueil.
    let thumbnail = crate::preview::thumbnail(&d.project);
    extra.insert(crate::preview::THUMBNAIL_FILE.to_owned(), thumbnail.clone());
    let archive = write_archive(&d.project, &d.assets, &extra, APPLICATION, ws.now());
    Ok((archive, thumbnail))
}

/// Copie de secours du document `doc`, à ranger par l'application : le projet n'est pas compté comme
/// enregistré, et son fichier ne change pas.
pub fn backup_copy(ws: &Workspace, doc: &str) -> Result<Vec<u8>, CommandError> {
    packed(ws, doc).map(|(archive, _)| archive)
}

pub struct ProjectSave;
impl CommandInfo for ProjectSave {
    type Input = SaveInput;
    type Output = SaveOutput;
    const NAME: &'static str = "project.save";
    const SUMMARY_KEY: &'static str = "project-save-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "path_required",
        "path_reserved",
        "io_error",
    ];
}
impl Session<Workspace> for ProjectSave {
    fn run(&self, input: SaveInput, ws: &mut Workspace) -> Result<SaveOutput, CommandError> {
        let d = ws.doc(&input.doc)?;
        let path = input
            .path
            .or_else(|| d.path.clone())
            .ok_or_else(|| CommandError::new("path_required").at("/path"))?;
        if crate::autosave::is_stored(ws, &path) {
            return Err(CommandError::new("path_reserved")
                .param("path", path)
                .at("/path"));
        }
        let name = d.project.name.clone();
        let project_id = d.project.id;
        let (archive, thumbnail) = packed(ws, &input.doc)?;
        // S01.7/REQ-05 : la version précédente du fichier devient une archive datée.
        let warnings = crate::autosave::archive_previous(ws, project_id, &path)
            .err()
            .into_iter()
            .collect();
        ws.env()
            .write_file_atomic(&path, &archive)
            .map_err(|e| e.into_command_error())?;
        crate::autosave::saved(ws, &input.doc);
        crate::recent::touch(ws, &path, &name, Some(&thumbnail));
        let d = ws.doc_mut(&input.doc)?;
        d.path = Some(path.clone());
        d.save_state.saved_revision = d.save_state.revision;
        d.save_state.recovered_revision = d.save_state.revision;
        Ok(SaveOutput {
            path,
            bytes: archive.len() as u64,
            warnings,
        })
    }
}

// --- project.close ---------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DocInput {
    /// Document visé.
    pub doc: String,
}

pub struct ProjectClose;
impl CommandInfo for ProjectClose {
    type Input = DocInput;
    type Output = Nothing;
    const NAME: &'static str = "project.close";
    const SUMMARY_KEY: &'static str = "project-close-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}
impl Session<Workspace> for ProjectClose {
    fn run(&self, input: DocInput, ws: &mut Workspace) -> Result<Nothing, CommandError> {
        ws.doc(&input.doc)?;
        // Fermeture normale : la récupération de ce document ne sert plus (S01.7).
        crate::autosave::closing(ws, &input.doc);
        ws.docs.remove(&input.doc);
        Ok(Nothing {})
    }
}

// --- asset.add -------------------------------------------------------------------------------

/// Entrée de `asset.add` : exactement une source parmi `path`, `base64` et `blob`.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddInput {
    /// Document visé.
    pub doc: String,
    /// Fichier de l'hôte à importer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Contenu encodé en base64 (RFC 4648).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base64: Option<String>,
    /// Ressource déjà chargée dans le document (son empreinte) : sert à l'annulation de
    /// `asset.remove`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blob: Option<String>,
    /// Type de média : `image/png`, `image/jpeg`, `image/webp`, `image/svg+xml`,
    /// `application/pdf` ou `model/gltf-binary`.
    pub media_type: String,
    /// Nom affiché, gardé tel quel dans le projet et son historique : ne pas y mettre l'adresse
    /// ou le client.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Garder la position GPS d'une photo JPEG ; retirée par défaut. La date, l'appareil et les
    /// commentaires d'une image partent toujours.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub keep_gps: bool,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct AddOutput {
    /// Identifiant de la ressource : empreinte SHA-256 du contenu gardé dans le projet.
    pub asset_id: String,
}

/// Refus d'une image nommée `label` (vide : sans nom) : trop grande, avec la taille admise, ou
/// illisible.
pub(crate) fn image_refused(e: UnderlayError, label: &str) -> CommandError {
    let refused = |code| {
        let e = CommandError::new(code).param("path", label);
        if label.is_empty() {
            return e.param("named", false);
        }
        e
    };
    let UnderlayError::TooLarge {
        width,
        height,
        max_megapixels,
        grey,
    } = e
    else {
        return refused("unsupported_image");
    };
    refused("image_too_many_pixels")
        .param("width", width)
        .param("height", height)
        .param("max_megapixels", max_megapixels)
        .param("grey", grey)
}

/// Nom affiché de la ressource `id` ; vide si elle n'en a pas.
pub(crate) fn asset_name<'a>(p: &'a plancraft_model::Project, id: &str) -> &'a str {
    let asset = p.assets.get(id);
    asset.and_then(|a| a.name.as_deref()).unwrap_or_default()
}

pub struct AssetAdd;
impl CommandInfo for AssetAdd {
    type Input = AddInput;
    type Output = AddOutput;
    const NAME: &'static str = "asset.add";
    const SUMMARY_KEY: &'static str = "asset-add-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "asset_too_large",
        "unsupported_media_type",
        "unsupported_image",
        "image_too_many_pixels",
        "file_not_found",
        "io_error",
    ];
}
impl Mutation<Workspace> for AssetAdd {
    fn run(&self, input: AddInput, ws: &mut Workspace) -> Result<Done<AddOutput>, CommandError> {
        if asset_extension(&input.media_type).is_none() {
            return Err(CommandError::new("unsupported_media_type")
                .param("media_type", input.media_type)
                .at("/media_type"));
        }
        let invalid = |field: &str| {
            CommandError::new(crate::codes::INVALID_INPUT)
                .param("command", Self::NAME)
                .param("field", field.to_owned())
                .at(field.to_owned())
        };
        let sources = [&input.path, &input.base64, &input.blob]
            .iter()
            .filter(|s| s.is_some())
            .count();
        if sources != 1 {
            return Err(invalid("/path"));
        }
        let max = ws.max_asset_bytes;
        let d = ws.doc(&input.doc)?;
        let bytes: Arc<Vec<u8>> = if let Some(path) = &input.path {
            Arc::new(
                ws.env()
                    .read_file(path)
                    .map_err(|e| e.into_command_error())?,
            )
        } else if let Some(b64) = &input.base64 {
            Arc::new(
                base64::engine::general_purpose::STANDARD
                    .decode(b64)
                    .map_err(|_| invalid("/base64"))?,
            )
        } else {
            let id = input.blob.as_deref().unwrap_or_default();
            d.assets.get(id).cloned().ok_or_else(|| {
                CommandError::new("asset_not_found")
                    .param("asset_id", id)
                    .at("/blob")
            })?
        };
        let check_size = |bytes: &[u8]| match bytes.len() as u64 {
            size if size > max => Err(CommandError::new("asset_too_large")
                .param("size", size)
                .param("max", max)
                .at("/path")),
            _ => Ok(()),
        };
        check_size(&bytes)?;
        // Une image entre sans ce que l'appareil y a noté : l'original n'est jamais dans le
        // projet ni dans son historique. Une ressource du document (`blob`) ne change pas.
        let bytes = match input.blob {
            None => {
                // Annoncée comme image, elle doit en être une : un autre format (HEIC renommé)
                // garderait ses métadonnées.
                let raster = ["image/png", "image/jpeg", "image/webp"];
                let known = plancraft_io::underlay::sniff(&bytes)
                    .is_some_and(|k| k != plancraft_io::underlay::Kind::Pdf);
                let clean = match known || !raster.contains(&input.media_type.as_str()) {
                    true => plancraft_io::metadata::strip(&bytes, input.keep_gps),
                    false => Err(UnderlayError::Unsupported),
                };
                let clean = clean.map_err(|e| {
                    let from = [&input.path, &input.name].into_iter().flatten().next();
                    image_refused(e, from.map_or("", String::as_str)).at(match input.path {
                        Some(_) => "/path",
                        None => "/base64",
                    })
                })?;
                Arc::new(clean)
            }
            Some(_) => bytes,
        };
        check_size(&bytes)?;
        let id = sha256_hex(&bytes);
        let already = d.project.assets.contains_key(&id);
        let d = ws.doc_mut(&input.doc)?;
        d.assets.entry(id.clone()).or_insert(bytes.clone());
        let inverse = if already {
            // Même contenu déjà référencé (S01.2/REQ-09) : rien à retirer à l'annulation.
            Inverse::new(
                Self::NAME,
                AddInput {
                    doc: input.doc.clone(),
                    path: None,
                    base64: None,
                    blob: Some(id.clone()),
                    media_type: input.media_type.clone(),
                    name: None,
                    keep_gps: false,
                },
            )
        } else {
            d.project.assets.insert(
                id.clone(),
                Asset {
                    media_type: input.media_type,
                    size: bytes.len() as u64,
                    name: input.name,
                },
            );
            Inverse::new(
                "asset.remove",
                RemoveInput {
                    doc: input.doc,
                    asset_id: id.clone(),
                },
            )
        };
        Ok(Done {
            output: AddOutput { asset_id: id },
            inverse,
        })
    }

    /// L'historique garde l'empreinte (`blob`) au lieu du fichier ou du base64 : rejeu sans
    /// relire le fichier d'origine, `history.jsonl` sans le contenu (S01.3).
    fn recorded_input(&self, input: &serde_json::Value, output: &AddOutput) -> serde_json::Value {
        let mut v = input.clone();
        if let Some(obj) = v.as_object_mut() {
            obj.remove("path");
            obj.remove("base64");
            obj.remove("keep_gps");
            obj.insert("blob".into(), output.asset_id.clone().into());
        }
        v
    }
}

/// Vrai si un élément du projet, dans une de ses variantes, se sert de la ressource `id`.
pub(crate) fn asset_used(p: &plancraft_model::Project, id: &str) -> bool {
    fn cites(v: &serde_json::Value, id: &str) -> bool {
        match v {
            serde_json::Value::String(s) => s == id,
            serde_json::Value::Array(a) => a.iter().any(|v| cites(v, id)),
            serde_json::Value::Object(m) => m.iter().any(|(k, v)| k == id || cites(v, id)),
            _ => false,
        }
    }
    let Ok(serde_json::Value::Object(mut m)) = serde_json::to_value(p) else {
        return true;
    };
    m.remove("assets");
    m.values().any(|v| cites(v, id))
}

/// Étape d'annulation `inverse` d'un import, suivie du retrait des ressources `added` qu'il a
/// ajoutées au projet.
pub(crate) fn and_remove(doc: &str, inverse: Inverse, added: Vec<String>) -> Inverse {
    if added.is_empty() {
        return inverse;
    }
    let mut steps = vec![inverse];
    steps.extend(added.into_iter().map(|asset_id| {
        let doc = doc.to_owned();
        Inverse::new(AssetRemove::NAME, RemoveInput { doc, asset_id })
    }));
    let doc = doc.to_owned();
    Inverse::new(
        crate::room::CommandSequence::NAME,
        crate::room::SequenceInput { doc, steps },
    )
}

// --- asset.remove ----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemoveInput {
    /// Document visé.
    pub doc: String,
    /// Ressource à retirer.
    pub asset_id: String,
}

pub struct AssetRemove;
impl CommandInfo for AssetRemove {
    type Input = RemoveInput;
    type Output = Nothing;
    const NAME: &'static str = "asset.remove";
    const SUMMARY_KEY: &'static str = "asset-remove-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "asset_not_found", "asset_in_use"];
}
impl Mutation<Workspace> for AssetRemove {
    fn run(&self, input: RemoveInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let undoing = ws.undoing();
        let d = ws.doc_mut(&input.doc)?;
        // Historique d'avant : la ressource a déjà pu partir avec un fond de plan. L'annulation
        // de son ajout n'a alors plus rien à faire.
        if undoing && !d.project.assets.contains_key(&input.asset_id) {
            let asset = AddInput {
                doc: input.doc,
                path: None,
                base64: None,
                blob: Some(input.asset_id),
                media_type: "image/png".into(),
                name: None,
                keep_gps: false,
            };
            return Ok(Done {
                output: Nothing {},
                inverse: Inverse::new(AssetAdd::NAME, asset),
            });
        }
        // asset_in_use : texture d'un matériau du projet (S06.7), photo d'un désordre (S21.3),
        // fond de plan, capture d'un signalement…
        if !undoing && asset_used(&d.project, &input.asset_id) {
            return Err(CommandError::new("asset_in_use")
                .param("asset_id", input.asset_id.clone())
                .at("/asset_id"));
        }
        let asset = d.project.assets.remove(&input.asset_id).ok_or_else(|| {
            CommandError::new("asset_not_found")
                .param("asset_id", input.asset_id.clone())
                .at("/asset_id")
        })?;
        Ok(Done {
            output: Nothing {},
            inverse: Inverse::new(
                AssetAdd::NAME,
                AddInput {
                    doc: input.doc,
                    path: None,
                    base64: None,
                    blob: Some(input.asset_id),
                    media_type: asset.media_type,
                    name: asset.name,
                    keep_gps: false,
                },
            ),
        })
    }
}

pub(crate) fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_session(ProjectOpen)?;
    reg.register_session(ProjectSave)?;
    reg.register_session(ProjectClose)?;
    reg.register_mutation(AssetAdd)?;
    reg.register_mutation(AssetRemove)?;
    crate::asset_thumbnail::register(reg)?;
    crate::open_any::register(reg)
}
