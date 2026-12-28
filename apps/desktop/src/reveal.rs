//! Montre un fichier dans le gestionnaire de fichiers du système, sélectionné : Finder,
//! Explorateur, ou celui du bureau Linux ; à défaut, ouvre son dossier.

use std::io;
use std::path::{Path, PathBuf};
#[cfg(not(target_os = "linux"))]
use std::process::Command;

pub fn reveal(path: &str) -> io::Result<()> {
    let path = target(Path::new(path))?;
    show(&path)
}

/// Fichier à montrer, en chemin absolu ; son dossier s'il a disparu.
fn target(path: &Path) -> io::Result<PathBuf> {
    let path = std::path::absolute(path)?;
    if path.exists() {
        return Ok(path);
    }
    match path.parent() {
        Some(folder) if folder.is_dir() => Ok(folder.to_owned()),
        _ => Err(io::ErrorKind::NotFound.into()),
    }
}

#[cfg(target_os = "macos")]
fn show(path: &Path) -> io::Result<()> {
    Command::new("open").arg("-R").arg(path).spawn().map(|_| ())
}

#[cfg(target_os = "windows")]
fn show(path: &Path) -> io::Result<()> {
    use std::os::windows::process::CommandExt;
    // L'Explorateur lit sa ligne de commande lui-même : guillemets autour du seul chemin.
    Command::new("explorer")
        .raw_arg(format!("/select,\"{}\"", path.display()))
        .spawn()
        .map(|_| ())
}

/// Interface commune des gestionnaires de fichiers (freedesktop.org, `FileManager1`), sinon le
/// dossier ouvert par l'application par défaut.
#[cfg(target_os = "linux")]
fn show(path: &Path) -> io::Result<()> {
    use gtk::gio::prelude::*;
    use gtk::{gio, glib};
    /// Attente du gestionnaire de fichiers, en millisecondes.
    const TIMEOUT_MS: i32 = 5_000;
    let uri = gio::File::for_path(path).uri();
    let shown = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).and_then(|bus| {
        bus.call_sync(
            Some("org.freedesktop.FileManager1"),
            "/org/freedesktop/FileManager1",
            "org.freedesktop.FileManager1",
            "ShowItems",
            Some(&(vec![uri.as_str()], "").to_variant()),
            None::<&glib::VariantTy>,
            gio::DBusCallFlags::NONE,
            TIMEOUT_MS,
            gio::Cancellable::NONE,
        )
    });
    if shown.is_err() {
        let folder = if path.is_dir() {
            path
        } else {
            path.parent().unwrap_or(path)
        };
        crate::actions::open_external(&folder.to_string_lossy());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::target;

    #[test]
    fn fichier_disparu_montre_son_dossier() {
        let dir = std::env::temp_dir();
        let gone = dir.join("plancraft-fichier-absent.pdf");
        assert_eq!(
            target(&gone).unwrap(),
            std::path::absolute(&dir)
                .unwrap()
                .components()
                .collect::<std::path::PathBuf>()
        );
        assert!(target(&dir.join("absent/absent.pdf")).is_err());
    }
}
