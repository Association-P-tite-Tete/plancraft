//! Actions des menus et de la barre d'outils. Fermer, ouvrir ou créer un projet modifié passe
//! d'abord par la question Enregistrer, Ne pas enregistrer, Annuler (S14.1/REQ-12).

use std::sync::Arc;

use plancraft_desktop::UiError;
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::{
    DialogExt, MessageDialogButtons, MessageDialogKind, MessageDialogResult,
};

use crate::Shell;

/// Extension des projets.
const EXT: &str = "plancraft";
/// Facteur de zoom d'un pas de menu.
const ZOOM_STEP: f64 = 1.25;

fn shell(app: &AppHandle) -> Arc<Shell> {
    app.state::<Arc<Shell>>().inner().clone()
}

/// Affiche une erreur dans une boîte native.
pub fn show_error(app: &AppHandle, e: &UiError) {
    let s = shell(app);
    app.dialog()
        .message(&e.message)
        .title(s.t("app-error-title"))
        .kind(MessageDialogKind::Error)
        .show(|_| {});
}

fn report(app: &AppHandle, r: Result<impl Sized, UiError>) {
    if let Err(e) = r {
        show_error(app, &e);
    }
    shell(app).refresh();
}

/// Exécute l'action `name` (identifiant d'entrée de menu ou de bouton).
pub fn run(app: &AppHandle, name: &str) {
    let s = shell(app);
    match name {
        "new" => {
            let app2 = app.clone();
            confirm_close(app, move || {
                let s = shell(&app2);
                let name = s.t("app-new-project-name");
                let r = s.desktop().new_project(&name);
                report(&app2, r);
            });
        }
        "open" => {
            let app2 = app.clone();
            confirm_close(app, move || {
                let s = shell(&app2);
                let app3 = app2.clone();
                app2.dialog()
                    .file()
                    .add_filter(s.t("app-file-filter"), &[EXT])
                    .pick_file(move |path| {
                        if let Some(p) = path.and_then(|p| p.into_path().ok()) {
                            let r = shell(&app3).desktop().open(&p.to_string_lossy());
                            report(&app3, r);
                        }
                    });
            });
        }
        "save" => save(app, |_| {}),
        "save_as" => save_as(app, |_| {}),
        "close" => {
            let app2 = app.clone();
            confirm_close(app, move || {
                let r = shell(&app2).desktop().close();
                report(&app2, r);
            });
        }
        "quit" => {
            let app2 = app.clone();
            confirm_close(app, move || app2.exit(0));
        }
        "undo" => {
            let r = s.desktop().undo();
            report(app, r);
        }
        "redo" => {
            let r = s.desktop().redo();
            report(app, r);
        }
        "fit" => {
            let r = s.desktop().fit();
            report(app, r);
        }
        "zoom_in" | "zoom_out" => {
            let f = if name == "zoom_in" {
                ZOOM_STEP
            } else {
                1.0 / ZOOM_STEP
            };
            let r = s.desktop().zoom_center(f);
            report(app, r);
        }
        "prefs" => {
            // Fenêtre Préférences (S25.2/REQ-13), générée depuis `prefs.schema`.
            if let Some(w) = app.get_webview_window(crate::PREFS) {
                let _ = w.set_focus();
            } else {
                let r = tauri::WebviewWindowBuilder::new(
                    app,
                    crate::PREFS,
                    tauri::WebviewUrl::App("index.html#prefs".into()),
                )
                .title(s.t("prefs-title"))
                .inner_size(560.0, 640.0)
                .build();
                if let Err(e) = r {
                    eprintln!("plancraft : fenêtre Préférences : {e}");
                }
            }
        }
        // Mises à jour (S25.8).
        "update_check" => check_updates(app, true),
        "update_install" => install_update(app),
        "update_notes" => {
            if let Some(r) = s.desktop().status().update {
                if let Ok(url) = r.notes_url.parse() {
                    let _ = tauri::WebviewWindowBuilder::new(
                        app,
                        "update-notes",
                        tauri::WebviewUrl::External(url),
                    )
                    .title(s.t("update-notes"))
                    .inner_size(900.0, 700.0)
                    .build();
                }
            }
        }
        "update_later" => {
            s.desktop().dismiss_update();
            s.refresh();
        }
        n if n.starts_with("language:") => {
            let r = s.desktop().set_language(&n["language:".len()..]);
            s.sync_language();
            report(app, r);
        }
        "compare_variants" => open_compare(app),
        n if n.starts_with("theme:") => {
            let r = s.desktop().set_theme(&n["theme:".len()..]);
            report(app, r);
        }
        _ => {}
    }
}

/// Ouvre `path` (argument, glisser-déposer), après la question si le projet affiché est modifié.
pub fn open_path(app: &AppHandle, path: &str) {
    let (app2, path) = (app.clone(), path.to_owned());
    confirm_close(app, move || {
        let r = shell(&app2).desktop().open(&path);
        report(&app2, r);
    });
}

/// Enregistre ; sans fichier, demande où. `done(true)` une fois enregistré.
fn save(app: &AppHandle, done: impl FnOnce(bool) + Send + 'static) {
    let s = shell(app);
    if s.desktop().doc().is_none() {
        return done(false);
    }
    if s.desktop().path().is_none() {
        return save_as(app, done);
    }
    let r = s.desktop().save(None);
    let ok = r.is_ok();
    report(app, r);
    done(ok);
}

fn save_as(app: &AppHandle, done: impl FnOnce(bool) + Send + 'static) {
    let s = shell(app);
    if s.desktop().doc().is_none() {
        return done(false);
    }
    let name = s.desktop().status().project.unwrap_or_default();
    let app2 = app.clone();
    app.dialog()
        .file()
        .add_filter(s.t("app-file-filter"), &[EXT])
        .set_file_name(format!("{name}.{EXT}"))
        .save_file(move |path| {
            let Some(mut p) = path.and_then(|p| p.into_path().ok()) else {
                return done(false);
            };
            if p.extension().is_none() {
                p.set_extension(EXT);
            }
            let r = shell(&app2).desktop().save(Some(&p.to_string_lossy()));
            let ok = r.is_ok();
            report(&app2, r);
            done(ok);
        });
}

/// Projet non modifié : `then` tout de suite. Sinon : Enregistrer (puis `then` si
/// l'enregistrement a réussi), Ne pas enregistrer (`then`), Annuler (rien).
pub fn confirm_close(app: &AppHandle, then: impl FnOnce() + Send + 'static) {
    let s = shell(app);
    let (modified, name) = {
        let d = s.desktop();
        (d.modified(), d.status().project.unwrap_or_default())
    };
    if !modified {
        return then();
    }
    let (yes, no, cancel) = (
        s.t("dialog-unsaved-save"),
        s.t("dialog-unsaved-discard"),
        s.t("dialog-unsaved-cancel"),
    );
    let message = s
        .t("dialog-unsaved-message")
        .replace("{ $name }", &name)
        .replace("{$name}", &name);
    let app2 = app.clone();
    let (yes2, no2) = (yes.clone(), no.clone());
    app.dialog()
        .message(message)
        .title(s.t("dialog-unsaved-title"))
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::YesNoCancelCustom(yes, no, cancel))
        .show_with_result(move |choice| match choice {
            MessageDialogResult::Yes => save(&app2, move |ok| {
                if ok {
                    then()
                }
            }),
            MessageDialogResult::Custom(c) if c == yes2 => save(&app2, move |ok| {
                if ok {
                    then()
                }
            }),
            MessageDialogResult::No => then(),
            MessageDialogResult::Custom(c) if c == no2 => then(),
            _ => {}
        });
}

/// Vérifie les mises à jour hors du fil de la fenêtre et du verrou de l'application (délai de
/// 10 s au plus, REQ-09). `asked` : menu Aide (préférence ignorée, résultat dit à l'utilisateur) ;
/// sinon vérification du démarrage, muette et soumise à la préférence `updates.check`.
pub fn check_updates(app: &AppHandle, asked: bool) {
    let Some(updater) = shell(app).desktop().updater(!asked) else {
        if asked {
            let e = shell(app)
                .desktop()
                .execute("update.check", serde_json::json!({}));
            report(app, e);
        }
        return;
    };
    let app = app.clone();
    std::thread::spawn(move || {
        let s = shell(&app);
        match updater.check() {
            Ok(found) => {
                let none = found.is_none();
                s.desktop().announce_update(found);
                s.refresh();
                if asked && none {
                    app.dialog()
                        .message(s.t("update-none"))
                        .title(s.t("update-menu-check"))
                        .show(|_| {});
                }
            }
            Err(e) if asked => {
                let e = s.desktop().command_ui_error(&e);
                show_error(&app, &e);
            }
            Err(_) => {}
        }
    });
}

/// Fenêtre de comparaison des variantes côte à côte (S13.3/REQ-05) : une seule, remise au
/// premier plan si elle est déjà ouverte. Créée sur le fil principal (exigé par certains
/// systèmes quand l'appel vient d'une commande de l'interface).
fn open_compare(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(COMPARE) {
        let _ = w.set_focus();
        return;
    }
    let app2 = app.clone();
    let _ = app.run_on_main_thread(move || {
        let title = shell(&app2).t("variant-compare-title");
        let r = tauri::WebviewWindowBuilder::new(
            &app2,
            COMPARE,
            tauri::WebviewUrl::App("index.html#compare".into()),
        )
        .title(title)
        .inner_size(1200.0, 640.0)
        .min_inner_size(640.0, 400.0)
        .build();
        if let Err(e) = r {
            eprintln!("fenêtre de comparaison : {e}");
        }
    });
}

/// Bouton Installer du bandeau (REQ-06) : projet modifié refusé (REQ-07), signature vérifiée
/// (REQ-05), puis redémarrage demandé.
fn install_update(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let s = shell(&app);
        let r = s.desktop().install_update();
        match r {
            Ok(out) if out["installed"] == true => {
                app.dialog()
                    .message(s.t("update-restart"))
                    .title(s.t("update-menu-check"))
                    .show(|_| {});
                s.refresh();
            }
            other => report(&app, other),
        }
    });
}

/// Étiquette de la fenêtre de comparaison des variantes.
pub const COMPARE: &str = "compare";
