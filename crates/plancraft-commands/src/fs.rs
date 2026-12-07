//! Fichiers de l'hôte (hors wasm32) : écriture sûre par fichier temporaire puis renommage
//! (S01.2/REQ-06).

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::IoError;

/// Écrit `bytes` dans `target` sans jamais laisser `target` à moitié écrit : écriture dans un
/// fichier temporaire du même dossier, synchronisation disque, puis renommage sur la cible
/// (remplacement atomique sur Linux et macOS, `MoveFileExW` avec remplacement sous Windows).
pub fn write_atomic(target: &Path, bytes: &[u8]) -> io::Result<()> {
    write_atomic_with(target, bytes, |_| Ok(()))
}

/// Comme [`write_atomic`], avec un point d'arrêt simulé juste avant le renommage (tests).
pub fn write_atomic_with(
    target: &Path,
    bytes: &[u8],
    before_rename: impl FnOnce(&Path) -> io::Result<()>,
) -> io::Result<()> {
    let tmp = temp_path(target);
    let result = (|| {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        before_rename(&tmp)?;
        std::fs::rename(&tmp, target)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

fn temp_path(target: &Path) -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let name = target
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    target.with_file_name(format!(
        ".{name}.{}-{}.tmp",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ))
}

/// Erreur d'entrée-sortie convertie pour les commandes.
pub fn io_error(path: &str, e: &io::Error) -> IoError {
    IoError {
        code: if e.kind() == io::ErrorKind::NotFound {
            "file_not_found"
        } else {
            "io_error"
        },
        path: path.to_owned(),
        detail: e.to_string(),
    }
}
