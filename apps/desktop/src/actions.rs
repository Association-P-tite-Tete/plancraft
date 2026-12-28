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
/// Extensions des fichiers à importer (S25.9), proposées par Fichier > Ouvrir.
const IMPORTS: &[&str] = &[
    "dxf", "dwg", "pdf", "png", "jpg", "jpeg", "tif", "tiff", "webp", "gltf", "glb", "obj", "bcf",
];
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
            // Fichier > Ouvrir, tous formats (S25.9) : projet ou fichier à importer, choisi
            // ensuite par `file.open_any` selon le contenu.
            let app2 = app.clone();
            let mut all = vec![EXT];
            all.extend_from_slice(IMPORTS);
            app.dialog()
                .file()
                .add_filter(s.t("app-file-filter-all"), &all)
                .add_filter(s.t("app-file-filter"), &[EXT])
                .pick_file(move |path| {
                    if let Some(p) = path.and_then(|p| p.into_path().ok()) {
                        open_path(&app2, &p.to_string_lossy());
                    }
                });
        }
        "crash_reports" => crash_reports(app, false),
        // Menu Aide (S25.4) : aide du contexte, panneau Aide ouvert.
        "help" => {
            let r = s.desktop().help(None);
            report(app, r);
        }
        "cheatsheet" => cheatsheet(app),
        "about" => about(app),
        "save" => save(app, |_| {}),
        "save_as" => save_as(app, |_| {}),
        // Ctrl+W : l'onglet de la vue ; le projet seulement s'il ne reste que le plan.
        "close_tab" => {
            let r = s.desktop().close_tab();
            match r {
                Ok(true) => run(app, "close"),
                r => report(app, r),
            }
        }
        "close" => {
            let app2 = app.clone();
            confirm_close(app, move || {
                let r = shell(&app2).desktop().close();
                report(&app2, r);
            });
        }
        "quit" => {
            let app2 = app.clone();
            confirm_close(app, move || {
                // Projet fermé d'abord : « Ne pas enregistrer » ne doit pas le reproposer.
                let _ = shell(&app2).desktop().close();
                app2.exit(0);
            });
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
        "compare_variants" => open_compare(app),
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
                .inner_size(560.0, 640.0);
                let r = crate::below_title_bar(r).build();
                if let Err(e) = r {
                    eprintln!("plancraft : fenêtre Préférences : {e}");
                }
            }
        }
        // Copier, coller, dupliquer, menu contextuel (S24.17).
        n if n.starts_with("edit:") => {
            let r = s.desktop().edit_action(&n["edit:".len()..]);
            report(app, r);
        }
        n if n.starts_with("language:") => {
            let r = s.desktop().set_language(&n["language:".len()..]);
            s.sync_language();
            report(app, r);
        }
        // Image HD de la vue 3D (S24.24) : dialogue Exporter réglé sur elle.
        "export_3d" => {
            let r = s.desktop().prepare_hd_image();
            report(app, r);
            crate::export::open_dialog(app, "export");
        }
        // Dialogue Exporter et imprimer (S24.16).
        "export" | "print" => crate::export::open_dialog(app, name),
        n if n.starts_with("theme:") => {
            let r = s.desktop().set_theme(&n["theme:".len()..]);
            report(app, r);
        }
        _ => {}
    }
}

/// Ouvre `path` (argument, glisser-déposer), après la question si le projet affiché est modifié.
pub fn open_path(app: &AppHandle, path: &str) {
    // Double-clic, glisser-déposer, Fichier > Ouvrir : `file.open_any` (S25.9). Un autre projet
    // remplace le projet affiché, d'où la question d'abord ; un import va dans le projet affiché.
    let s = shell(app);
    let replaces = {
        let d = s.desktop();
        matches!(d.detect(path), Ok("plancraft")) && d.path().as_deref() != Some(path)
    };
    let (app2, path) = (app.clone(), path.to_owned());
    let go = move || {
        let r = shell(&app2).desktop().open_any(&path);
        report(&app2, r);
    };
    if replaces {
        confirm_close(app, go);
    } else {
        go();
    }
}

/// Ouvre un travail mis de côté, après la question si le projet affiché est modifié.
pub fn open_kept(app: &AppHandle, project_id: String, archive_id: String) {
    let app2 = app.clone();
    confirm_close(app, move || {
        let r = shell(&app2)
            .desktop()
            .open_kept(&project_id, &archive_id);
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

/// Aide-mémoire des raccourcis (S25.3) : le fichier est demandé, puis montré.
fn cheatsheet(app: &AppHandle) {
    let s = shell(app);
    let app2 = app.clone();
    app.dialog()
        .file()
        .add_filter("PDF", &["pdf"])
        .set_file_name(format!("{}.pdf", s.t("keymap-cheatsheet-file")))
        .save_file(move |path| {
            let Some(mut p) = path.and_then(|p| p.into_path().ok()) else {
                return;
            };
            if p.extension().is_none() {
                p.set_extension("pdf");
            }
            let path = p.to_string_lossy().into_owned();
            let r = shell(&app2)
                .desktop()
                .execute("keymap.cheatsheet", serde_json::json!({ "path": path }));
            match r {
                Ok(_) => open_external(&path),
                Err(e) => show_error(&app2, &e),
            }
        });
}

/// Fenêtre À propos : une seule, remise au premier plan si elle est déjà ouverte.
fn about(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(ABOUT) {
        let _ = w.set_focus();
        return;
    }
    let built = tauri::WebviewWindowBuilder::new(
        app,
        ABOUT,
        tauri::WebviewUrl::App("index.html#about".into()),
    )
    .title(shell(app).t("about-menu"))
    .inner_size(380.0, 440.0)
    .resizable(false);
    if let Err(e) = crate::below_title_bar(built).build() {
        eprintln!("fenêtre À propos : {e}");
    }
}

/// Étiquette de la fenêtre À propos.
pub const ABOUT: &str = "about";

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
    let message = s.fill("dialog-unsaved-message", &[("name", &name)]);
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

// --- Reprise après plantage et rapports d'incident (S25.10) ----------------------------------

/// Ouvre un dossier ou une adresse avec l'application du système (gestionnaire de fichiers,
/// navigateur). Rien n'est envoyé par PlanCraft lui-même (REQ-08).
pub fn open_external(target: &str) {
    let program = if cfg!(target_os = "windows") {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let _ = std::process::Command::new(program).arg(target).spawn();
}

/// Dossier des données de l'application (récupérations, rapports).
fn data_dir() -> std::path::PathBuf {
    plancraft_commands::SystemEnv::default_data_dir().unwrap_or_default()
}

/// Démarrage : après un arrêt non propre, signale le rapport d'incident écrit (s'il y en a
/// un), puis propose chaque récupération : Restaurer, Comparer à l'enregistré, Abandonner
/// (REQ-03). Fermer la fenêtre sans choisir garde la récupération. Une fois un projet restauré,
/// les autres attendent le démarrage suivant : un seul projet s'affiche à la fois.
pub fn offer_recovery(app: &AppHandle, unclean: bool) {
    let found = shell(app).desktop().recoveries();
    let items = found.as_ref().cloned().unwrap_or_default();
    if found.is_err() {
        report(app, found);
    }
    let app2 = app.clone();
    let next = move || ask_recovery(&app2, items, 0);
    if unclean {
        crash_reports(app, true);
    }
    next();
}

/// Date et heure du poste, à la minute, d'une date UTC enregistrée ; rendue telle quelle si elle
/// est illisible.
fn local_time(utc: &str, lang: &str) -> String {
    let format = match lang {
        "fr" => "%d/%m/%Y %H:%M",
        _ => "%Y-%m-%d %H:%M",
    };
    utc.parse::<jiff::Timestamp>().map_or_else(
        |_| utc.to_owned(),
        |t| {
            t.to_zoned_datetime(jiff::tz::TimeZone::system())
                .strftime(format)
                .to_string()
        },
    )
}

fn ask_recovery(app: &AppHandle, items: Vec<serde_json::Value>, i: usize) {
    let Some(item) = items.get(i).cloned() else {
        return;
    };
    let s = shell(app);
    let id = item["project_id"].as_str().unwrap_or_default().to_owned();
    let name = item["name"].as_str().unwrap_or_default().to_owned();
    let at = local_time(
        item["saved_at"].as_str().unwrap_or_default(),
        s.desktop().lang(),
    );
    let app2 = app.clone();
    let next = move |app: &AppHandle| ask_recovery(app, items, i + 1);
    if item["unreadable"] == true {
        // REQ-10 : gardée ; le dossier qui la contient est proposé.
        let folder = data_dir().join("projects").join(&id);
        let open = s.t("recovery-unreadable-folder");
        let open2 = open.clone();
        let message = s.fill(
            "recovery-unreadable",
            &[("folder", &folder.to_string_lossy())],
        );
        app.dialog()
            .message(message)
            .title(s.t("recovery-title"))
            .kind(MessageDialogKind::Warning)
            .buttons(MessageDialogButtons::OkCancelCustom(
                open,
                s.t("dialog-unsaved-cancel"),
            ))
            .show_with_result(move |choice| {
                if matches!(&choice, MessageDialogResult::Custom(c) if *c == open2)
                    || choice == MessageDialogResult::Ok
                {
                    open_external(&folder.to_string_lossy());
                }
                next(&app2);
            });
        return;
    }
    let (restore, compare, discard) = (
        s.t("recovery-restore"),
        s.t("recovery-compare"),
        s.t("recovery-discard"),
    );
    let (r2, c2, d2) = (restore.clone(), compare.clone(), discard.clone());
    let message = format!(
        "{}\n\n{}",
        s.t("recovery-intro"),
        s.fill("recovery-item", &[("name", &name), ("at", &at)])
    );
    app.dialog()
        .message(message)
        .title(s.t("recovery-title"))
        .kind(MessageDialogKind::Info)
        .buttons(MessageDialogButtons::YesNoCancelCustom(
            restore, compare, discard,
        ))
        .show_with_result(move |choice| {
            let s = shell(&app2);
            match choice {
                MessageDialogResult::Yes => {
                    let r = s.desktop().restore_recovery(&item);
                    let restored = r.is_ok();
                    report(&app2, r);
                    if restored {
                        return;
                    }
                }
                MessageDialogResult::Custom(c) if c == r2 => {
                    let r = s.desktop().restore_recovery(&item);
                    let restored = r.is_ok();
                    report(&app2, r);
                    if restored {
                        return;
                    }
                }
                MessageDialogResult::No => {
                    return compare_then_ask(&app2, Box::new(next), item, name)
                }
                MessageDialogResult::Custom(c) if c == c2 => {
                    return compare_then_ask(&app2, Box::new(next), item, name)
                }
                MessageDialogResult::Custom(c) if c == d2 => {
                    return confirm_discard(&app2, Box::new(next), item, name);
                }
                _ => {}
            }
            next(&app2);
        });
}

/// Abandonner : demandé une seconde fois, car Échap et la croix de la fenêtre rendent la même
/// réponse que le dernier bouton. Ici, ils gardent la récupération.
fn confirm_discard(
    app: &AppHandle,
    next: Box<dyn FnOnce(&AppHandle) + Send>,
    item: serde_json::Value,
    name: String,
) {
    let s = shell(app);
    let discard = s.t("recovery-discard");
    let d2 = discard.clone();
    let app2 = app.clone();
    app.dialog()
        .message(s.fill("recovery-discard-confirm", &[("name", &name)]))
        .title(s.t("recovery-discard"))
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom(
            discard,
            s.t("recovery-keep"),
        ))
        .show_with_result(move |choice| {
            let discard = matches!(&choice, MessageDialogResult::Custom(c) if *c == d2);
            if discard || choice == MessageDialogResult::Ok {
                let r = shell(&app2).desktop().discard_recovery(&item);
                report(&app2, r);
            }
            next(&app2);
        });
}

/// Comparer à l'enregistré : écart affiché, puis Restaurer ou Abandonner.
fn compare_then_ask(
    app: &AppHandle,
    next: Box<dyn FnOnce(&AppHandle) + Send>,
    item: serde_json::Value,
    name: String,
) {
    let s = shell(app);
    let summary = match s.desktop().compare_recovery(&item) {
        Ok(Some(c)) => {
            let count = |v: &serde_json::Value| v.as_array().map_or(0, Vec::len).to_string();
            s.fill(
                "recovery-compare-result",
                &[
                    ("pairs", &count(&c["pairs"])),
                    ("ours", &count(&c["unmatched"]["ours"])),
                    ("reference", &count(&c["unmatched"]["reference"])),
                ],
            )
        }
        Ok(None) => s.t("recovery-intro"),
        Err(e) => e.message,
    };
    let (restore, discard) = (s.t("recovery-restore"), s.t("recovery-discard"));
    let (r2, d2) = (restore.clone(), discard.clone());
    let app2 = app.clone();
    app.dialog()
        .message(summary)
        .title(s.t("recovery-compare"))
        .kind(MessageDialogKind::Info)
        .buttons(MessageDialogButtons::OkCancelCustom(restore, discard))
        .show_with_result(move |choice| {
            let s = shell(&app2);
            match choice {
                MessageDialogResult::Ok => {
                    let r = s.desktop().restore_recovery(&item);
                    let restored = r.is_ok();
                    report(&app2, r);
                    if restored {
                        return;
                    }
                }
                MessageDialogResult::Custom(c) if c == r2 => {
                    let r = s.desktop().restore_recovery(&item);
                    let restored = r.is_ok();
                    report(&app2, r);
                    if restored {
                        return;
                    }
                }
                MessageDialogResult::Custom(c) if c == d2 => {
                    return confirm_discard(&app2, Box::new(next), item, name);
                }
                _ => {}
            }
            next(&app2);
        });
}

/// Rapports d'incident (REQ-06, REQ-09) : « Ouvrir le dossier » ou « Signaler » (formulaire de
/// ticket prérempli dans le navigateur, le rapport à joindre par l'utilisateur). Au démarrage
/// (`after_crash`), seulement s'il y a un rapport.
pub fn crash_reports(app: &AppHandle, after_crash: bool) {
    let s = shell(app);
    let out = s
        .desktop()
        .execute("crash.report", serde_json::json!({}))
        .unwrap_or_default();
    let has = out["reports"].as_array().is_some_and(|r| !r.is_empty());
    if after_crash && !has {
        return;
    }
    let url = out["issue_url"].as_str().unwrap_or_default().to_owned();
    let (folder, issue) = (s.t("crash-open-folder"), s.t("crash-report-issue"));
    let (f2, i2) = (folder.clone(), issue.clone());
    let message = if has {
        s.t("crash-written-detail")
    } else {
        s.t("crash-none")
    };
    app.dialog()
        .message(message)
        .title(if has {
            s.t("crash-written")
        } else {
            s.t("crash-menu")
        })
        .kind(MessageDialogKind::Info)
        .buttons(MessageDialogButtons::OkCancelCustom(folder, issue))
        .show_with_result(move |choice| match choice {
            MessageDialogResult::Ok => open_external(&data_dir().join("crash").to_string_lossy()),
            MessageDialogResult::Custom(c) if c == f2 => {
                open_external(&data_dir().join("crash").to_string_lossy())
            }
            MessageDialogResult::Custom(c) if c == i2 => open_external(&url),
            _ => {}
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
        .min_inner_size(640.0, 400.0);
        let r = crate::below_title_bar(r).build();
        if let Err(e) = r {
            eprintln!("fenêtre de comparaison : {e}");
        }
    });
}

/// Étiquette de la fenêtre de comparaison des variantes.
pub const COMPARE: &str = "compare";
