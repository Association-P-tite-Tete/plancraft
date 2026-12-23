//! Dialogue Exporter et imprimer du bureau (S24.16) : fenêtre du dialogue, emplacement choisi
//! par le dialogue d'enregistrement du système (REQ-04), impression par le système (REQ-09).
//! Formats, options, export et progression sont dans `plancraft_desktop::export`.

use std::sync::Arc;

use plancraft_desktop::export::{print_command, ExportRequest, ExportStatus};
use plancraft_desktop::UiError;
use serde_json::Value;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::DialogExt;

use crate::Shell;

fn shell(app: &AppHandle) -> Arc<Shell> {
    app.state::<Arc<Shell>>().inner().clone()
}

fn bad_request() -> UiError {
    UiError {
        code: "invalid_input".into(),
        message: "request".into(),
        path: None,
    }
}

/// Ouvre (ou ramène devant) la fenêtre du dialogue `export` ou `print`.
pub fn open_dialog(app: &AppHandle, mode: &str) {
    let s = shell(app);
    if s.desktop().doc().is_none() {
        return;
    }
    if let Some(w) = app.get_webview_window(mode) {
        let _ = w.set_focus();
        return;
    }
    let title = s.t(if mode == "print" {
        "print-dialog-title"
    } else {
        "export-dialog-title"
    });
    let built = WebviewWindowBuilder::new(
        app,
        mode,
        WebviewUrl::App(format!("index.html#{mode}").into()),
    )
    .title(title)
    .inner_size(640.0, 520.0)
    .resizable(true)
    .build();
    if let Err(e) = built {
        eprintln!("dialogue {mode} : {e}");
    }
}

/// Demande l'emplacement (nom proposé : projet + extension du format, REQ-04) puis lance
/// l'export ; `None` si l'utilisateur renonce.
pub async fn start(app: &AppHandle, request: Value) -> Result<Option<ExportStatus>, UiError> {
    let s = shell(app);
    let mut req: ExportRequest = {
        let mut v = request;
        if v.get("path").is_none() {
            v["path"] = Value::String(String::new());
        }
        serde_json::from_value(v).map_err(|_| bad_request())?
    };
    let dialog = s.desktop().export_dialog()?;
    let format = dialog
        .formats
        .iter()
        .find(|f| f.id == req.format)
        .ok_or_else(bad_request)?;
    let ext = format
        .extension(&req.options)
        .trim_start_matches('.')
        .to_owned();
    let mut picker = app
        .dialog()
        .file()
        .set_file_name(format!("{}.{ext}", dialog.file_stem));
    if !ext.is_empty() {
        picker = picker.add_filter(format.name.clone(), &[ext.as_str()]);
    }
    // Fil de la commande (asynchrone), pas celui de la fenêtre : l'attente ne la fige pas.
    let Some(mut path) = picker.blocking_save_file().and_then(|p| p.into_path().ok()) else {
        return Ok(None);
    };
    if path.extension().is_none() && !ext.is_empty() {
        path.set_extension(&ext);
    }
    req.path = path.to_string_lossy().into_owned();
    let status = s.desktop().export_start(req)?;
    Ok(Some(status))
}

/// Dialogue de fichier du système : écriture d'un fichier nommé `save`, ou ouverture.
pub fn pick(app: &AppHandle, save: Option<String>, extensions: &[String]) -> Option<String> {
    let ext: Vec<&str> = extensions.iter().map(String::as_str).collect();
    let picker = app
        .dialog()
        .file()
        .add_filter(ext.join(", ").to_uppercase(), &ext);
    let picked = match &save {
        Some(name) => picker.set_file_name(name).blocking_save_file(),
        None => picker.blocking_pick_file(),
    };
    let mut path = picked?.into_path().ok()?;
    if save.is_some() && path.extension().is_none() {
        path.set_extension(ext.first()?);
    }
    Some(path.to_string_lossy().into_owned())
}

/// PDF des feuilles cochées dans le dossier temporaire, confié à l'impression du système
/// (REQ-09).
pub fn print(app: &AppHandle, sheet_ids: Option<Vec<String>>) -> Result<(), UiError> {
    let s = shell(app);
    let stem = s.desktop().export_dialog()?.file_stem;
    let safe: String = stem
        .chars()
        .map(|c| if "\\/:*?\"<>|".contains(c) { '-' } else { c })
        .collect();
    let path = std::env::temp_dir().join(format!("{safe}-impression.pdf"));
    let path = path.to_string_lossy().into_owned();
    s.desktop().print_pdf(sheet_ids, &path)?;
    let (program, args) = print_command(std::env::consts::OS, &path);
    std::process::Command::new(program)
        .args(&args)
        .spawn()
        .map(|_| ())
        .map_err(|e| UiError {
            code: "print_failed".into(),
            message: format!("{program} : {e}"),
            path: None,
        })
}
