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
        std::fs::rename(&tmp, target)?;
        sync_parent(target);
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

/// Écrit sur le disque le dossier qui contient `path` : sans cela, une coupure de courant peut faire
/// perdre une création ou un renommage. L'entrée est déjà en place : un système qui refuse n'est pas
/// une erreur. Sans effet sous Windows, où la bibliothèque standard n'ouvre pas un dossier : le
/// dernier renommage peut s'y perdre, l'ancien fichier reste alors entier.
fn sync_parent(path: &Path) {
    #[cfg(unix)]
    if let Some(dir) = path.parent() {
        let dir = if dir.as_os_str().is_empty() {
            Path::new(".")
        } else {
            dir
        };
        let _ = std::fs::File::open(dir).and_then(|d| d.sync_all());
    }
    #[cfg(not(unix))]
    let _ = path;
}

/// Crée `dir` et ses parents manquants, chacun synchronisé dans son propre dossier.
pub fn create_dir_synced(dir: &Path) -> io::Result<()> {
    if dir.as_os_str().is_empty() || dir.is_dir() {
        return Ok(());
    }
    if let Some(parent) = dir.parent() {
        create_dir_synced(parent)?;
    }
    match std::fs::create_dir(dir) {
        // Créé entre-temps par une autre écriture.
        Err(_) if dir.is_dir() => {}
        r => r?,
    }
    sync_parent(dir);
    Ok(())
}

/// Déplace un fichier dans le même stockage sans le lire, dossiers synchronisés.
pub fn rename_synced(from: &Path, to: &Path) -> io::Result<()> {
    std::fs::rename(from, to)?;
    sync_parent(to);
    sync_parent(from);
    Ok(())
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

/// Âge à partir duquel un fichier temporaire vient d'une écriture coupée net.
const STALE_TEMP: std::time::Duration = std::time::Duration::from_secs(3600);

/// Efface de `dir` les fichiers temporaires de [`write_atomic`] laissés par une écriture coupée net.
/// Un fichier récent peut être en cours d'écriture par un autre programme : il reste.
pub(crate) fn remove_stale_temps(dir: &Path) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let ours = name.starts_with('.') && name.contains(".plancraft.") && name.ends_with(".tmp");
        let old = || {
            let at = entry.metadata().ok()?.modified().ok()?;
            Some(at.elapsed().ok()? > STALE_TEMP)
        };
        if ours && old() == Some(true) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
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
