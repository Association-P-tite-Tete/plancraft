//! Archive `.plancraft` (S01.2) : un ZIP qui contient `project.json`, `manifest.json` et les
//! ressources sous `assets/<sha256>.<ext>`, plus des fichiers annexes à la racine (historique
//! `history.jsonl`, S01.3). Fonctions pures (octets en entrée et en sortie) :
//! l'accès aux fichiers est fait par l'hôte, ce qui garde la compilation wasm32.

use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::{read_project, write_project, FormatError, Project, Timestamp};

/// Version du conteneur (`manifest.json`), indépendante de celle de `project.json`.
pub const FORMAT_VERSION: u32 = 1;

const PROJECT: &str = "project.json";
const MANIFEST: &str = "manifest.json";

/// Contenu de `manifest.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub format_version: u32,
    /// Application qui a écrit l'archive (`PlanCraft 0.0.1`).
    pub application: String,
    pub saved_at: Timestamp,
    /// Fichiers de l'archive (hors manifeste), triés par chemin.
    pub files: Vec<ManifestFile>,
}

/// Fichier listé dans le manifeste avec son empreinte.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManifestFile {
    pub path: String,
    pub sha256: String,
    pub size: u64,
}

/// Erreur d'ouverture d'une archive.
#[derive(Debug, Clone, PartialEq)]
pub enum ArchiveError {
    /// Archive illisible, fichier manquant, empreinte fausse ou chemin suspect.
    Corrupted(String),
    /// `project.json` invalide ou trop récent.
    Format(FormatError),
}

/// Archive ouverte : le projet, les ressources trouvées, et les ressources référencées absentes.
#[derive(Debug, Clone, PartialEq)]
pub struct OpenedArchive {
    pub project: Project,
    pub manifest: Manifest,
    pub assets: BTreeMap<String, Arc<Vec<u8>>>,
    /// Identifiants des ressources référencées par le projet mais absentes de l'archive.
    pub missing_assets: Vec<String>,
    /// Fichiers annexes listés au manifeste (ni `project.json` ni ressource), par chemin.
    pub extra: BTreeMap<String, Vec<u8>>,
}

/// Empreinte SHA-256 en hexadécimal minuscule.
pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Extension de fichier d'un type de média accepté comme ressource, `None` sinon.
pub fn asset_extension(media_type: &str) -> Option<&'static str> {
    Some(match media_type {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/webp" => "webp",
        "image/svg+xml" => "svg",
        "application/pdf" => "pdf",
        "model/gltf-binary" => "glb",
        // Plan DXF source d'un calque (S12.4) : gardé pour le rejeu de l'historique (S26.4).
        "image/vnd.dxf" => "dxf",
        _ => return None,
    })
}

/// Écrit l'archive d'un projet. Seules les ressources référencées par `project.assets` et
/// présentes dans `assets` sont écrites (S01.2/REQ-10) ; une ressource référencée absente est
/// laissée de côté (elle reste signalée à la réouverture).
///
/// `extra` : fichiers annexes (ex. `history.jsonl`) ; un chemin refusé, réservé
/// (`project.json`, `manifest.json`) ou sous `assets/` est ignoré.
///
/// Sortie déterministe : entrées dans un ordre fixe et datées du 1980-01-01 (date minimale du
/// ZIP), la date d'enregistrement est dans le manifeste.
pub fn write_archive(
    project: &Project,
    assets: &BTreeMap<String, Arc<Vec<u8>>>,
    extra: &BTreeMap<String, Vec<u8>>,
    application: &str,
    saved_at: Timestamp,
) -> Vec<u8> {
    let json = write_project(project);
    let mut entries: Vec<(String, &[u8], CompressionMethod)> =
        vec![(PROJECT.to_owned(), &json, CompressionMethod::Deflated)];
    for (name, bytes) in extra {
        if is_safe_path(name) && !name.starts_with("assets/") && name != PROJECT && name != MANIFEST
        {
            entries.push((name.clone(), bytes.as_slice(), CompressionMethod::Deflated));
        }
    }
    for (id, asset) in &project.assets {
        let (Some(bytes), Some(ext)) = (assets.get(id), asset_extension(&asset.media_type)) else {
            continue;
        };
        // Images et PDF déjà compressés : stockés tels quels (S01.2, pièges connus).
        let method = if ext == "svg" {
            CompressionMethod::Deflated
        } else {
            CompressionMethod::Stored
        };
        entries.push((format!("assets/{id}.{ext}"), bytes.as_slice(), method));
    }
    let mut files: Vec<ManifestFile> = entries
        .iter()
        .map(|(path, bytes, _)| ManifestFile {
            path: path.clone(),
            sha256: sha256_hex(bytes),
            size: bytes.len() as u64,
        })
        .collect();
    files.sort_by(|a, b| a.path.cmp(&b.path));
    let manifest = Manifest {
        format_version: FORMAT_VERSION,
        application: application.to_owned(),
        saved_at,
        files,
    };
    let mut manifest_json = serde_json::to_vec_pretty(&manifest).expect("manifeste sérialisable");
    manifest_json.push(b'\n');

    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let mut put = |name: &str, bytes: &[u8], method: CompressionMethod| {
        let opts = SimpleFileOptions::default()
            .compression_method(method)
            .last_modified_time(zip::DateTime::default())
            .unix_permissions(0o644);
        zip.start_file(name, opts).expect("entrée ZIP");
        zip.write_all(bytes).expect("écriture en mémoire");
    };
    put(MANIFEST, &manifest_json, CompressionMethod::Deflated);
    for (path, bytes, method) in &entries {
        put(path, bytes, *method);
    }
    zip.finish().expect("fin du ZIP en mémoire").into_inner()
}

/// Taille décompressée maximale d'une archive (toutes entrées confondues) : 1 Gio (S26.2/REQ-05).
/// Au-delà, l'archive est refusée avant d'allouer (bombe ZIP).
pub const MAX_DECOMPRESSED: u64 = 1 << 30;

/// Lit une entrée ZIP dans la limite de `budget` octets restants, décompte fait. La taille annoncée
/// par l'en-tête est contrôlée avant toute allocation, puis la lecture s'arrête à la limite (un
/// en-tête peut mentir).
pub fn read_zip_entry(
    entry: &mut dyn Read,
    declared: u64,
    budget: &mut u64,
) -> Result<Vec<u8>, String> {
    // Code stable (comme les autres raisons techniques), pas un texte affiché.
    let too_big = || "decompressed_too_large".to_owned();
    if declared > *budget {
        return Err(too_big());
    }
    let mut buf = Vec::with_capacity(declared.min(16 << 20) as usize);
    entry
        .take(*budget + 1)
        .read_to_end(&mut buf)
        .map_err(|e| e.to_string())?;
    if buf.len() as u64 > *budget {
        return Err(too_big());
    }
    *budget -= buf.len() as u64;
    Ok(buf)
}

/// Ouvre une archive : contrôle des chemins, des empreintes du manifeste, puis lecture du projet
/// (validation et migrations de S01.1).
pub fn read_archive(bytes: &[u8]) -> Result<OpenedArchive, ArchiveError> {
    let corrupted = |m: String| ArchiveError::Corrupted(m);
    let mut zip = ZipArchive::new(Cursor::new(bytes))
        .map_err(|e| corrupted(format!("ZIP illisible : {e}")))?;
    let mut content: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut budget = MAX_DECOMPRESSED;
    for i in 0..zip.len() {
        let mut f = zip
            .by_index(i)
            .map_err(|e| corrupted(format!("entrée {i} : {e}")))?;
        if f.is_dir() {
            continue;
        }
        let name = f
            .name()
            .map_err(|e| corrupted(format!("nom d'entrée {i} : {e}")))?
            .into_owned();
        if !is_safe_path(&name) {
            return Err(corrupted(format!("chemin refusé dans l'archive : {name}")));
        }
        let declared = f.size();
        let buf = read_zip_entry(&mut f, declared, &mut budget)
            .map_err(|e| corrupted(format!("{name} : {e}")))?;
        content.insert(name, buf);
    }
    let manifest: Manifest = serde_json::from_slice(
        content
            .get(MANIFEST)
            .ok_or_else(|| corrupted("manifest.json absent".into()))?,
    )
    .map_err(|e| corrupted(format!("manifest.json invalide : {e}")))?;
    if !manifest.files.iter().any(|f| f.path == PROJECT) {
        return Err(corrupted("project.json absent du manifeste".into()));
    }
    for f in &manifest.files {
        // Fichier absent : project.json → archive corrompue ; ressource → signalée plus bas.
        let Some(data) = content.get(&f.path) else {
            if f.path == PROJECT {
                return Err(corrupted("project.json absent".into()));
            }
            continue;
        };
        if sha256_hex(data) != f.sha256 || data.len() as u64 != f.size {
            return Err(corrupted(format!("empreinte fausse : {}", f.path)));
        }
    }
    let project = read_project(&content[PROJECT]).map_err(ArchiveError::Format)?;
    let extra = manifest
        .files
        .iter()
        .filter(|f| f.path != PROJECT && !f.path.starts_with("assets/"))
        .filter_map(|f| content.get(&f.path).map(|b| (f.path.clone(), b.clone())))
        .collect();
    let mut assets = BTreeMap::new();
    let mut missing_assets = Vec::new();
    for (id, asset) in &project.assets {
        let path = asset_extension(&asset.media_type).map(|ext| format!("assets/{id}.{ext}"));
        match path.and_then(|p| content.remove(&p)) {
            Some(data) if sha256_hex(&data) == *id => {
                assets.insert(id.clone(), Arc::new(data));
            }
            Some(_) => return Err(corrupted(format!("ressource {id} : empreinte fausse"))),
            None => missing_assets.push(id.clone()),
        }
    }
    Ok(OpenedArchive {
        project,
        manifest,
        assets,
        missing_assets,
        extra,
    })
}

/// Chemin d'entrée accepté : relatif, sans `..`, sans `\`, sans lecteur ni racine (« zip slip »).
fn is_safe_path(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('/')
        && !name.contains('\\')
        && !name.contains(':')
        && name
            .split('/')
            .all(|seg| !seg.is_empty() && seg != ".." && seg != ".")
}
