//! Menus de l'application (S14.1/REQ-11) : raccourcis natifs, Cmd sous macOS et Ctrl ailleurs
//! (`CmdOrCtrl`), libellés dans la langue de l'interface.

use tauri::menu::{Menu, MenuItemBuilder, PredefinedMenuItem, Submenu, SubmenuBuilder};
use tauri::{AppHandle, Runtime};

use crate::Shell;

/// Entrées : identifiant (action), clé du libellé, raccourci.
pub const FILE: &[(&str, &str, Option<&str>)] = &[
    ("new", "menu-file-new", Some("CmdOrCtrl+N")),
    ("open", "menu-file-open", Some("CmdOrCtrl+O")),
    ("save", "menu-file-save", Some("CmdOrCtrl+S")),
    ("save_as", "menu-file-save_as", Some("CmdOrCtrl+Shift+S")),
    ("export", "menu-file-export", Some("CmdOrCtrl+E")),
    ("print", "menu-file-print", Some("CmdOrCtrl+P")),
    ("close_tab", "menu-file-close_tab", Some("CmdOrCtrl+W")),
    ("close", "menu-file-close", None),
];
pub const EDIT: &[(&str, &str, Option<&str>)] = &[
    ("undo", "menu-edit-undo", Some("CmdOrCtrl+Z")),
    ("redo", "menu-edit-redo", Some("CmdOrCtrl+Shift+Z")),
];
pub const VIEW: &[(&str, &str, Option<&str>)] = &[
    ("fit", "menu-view-fit", Some("CmdOrCtrl+0")),
    ("zoom_in", "menu-view-zoom_in", Some("CmdOrCtrl+=")),
    ("zoom_out", "menu-view-zoom_out", Some("CmdOrCtrl+-")),
    ("compare_variants", "menu-view-compare_variants", None),
];
/// Menu Aide : guide embarqué (S25.4 ; F1 est lue par la vue et les panneaux, qui donnent le
/// contexte), rapports d'incident (S25.10).
pub const HELP: &[(&str, &str, Option<&str>)] = &[
    ("help", "menu-help-guide", None),
    ("crash_reports", "crash-menu", None),
];
/// Thèmes du menu Affichage > Thème (S14.7) : action `theme:<thème>`.
pub const THEMES: &[(&str, &str)] = &[
    ("theme:light", "theme-light"),
    ("theme:dark", "theme-dark"),
    ("theme:system", "theme-system"),
];

/// Langues du menu Préférences > Langue (S22.2) : action `language:<langue>`, chaque langue
/// écrite dans sa propre langue.
pub const LANGUAGES: &[(&str, &str)] = &[
    ("language:fr", "prefs-language-name-fr"),
    ("language:en", "prefs-language-name-en"),
];

fn submenu<R: Runtime>(
    app: &AppHandle<R>,
    shell: &Shell,
    title: &str,
    items: &[(&str, &str, Option<&str>)],
    quit: bool,
) -> tauri::Result<Submenu<R>> {
    let mut b = SubmenuBuilder::new(app, shell.t(title));
    for (id, key, accel) in items {
        let mut item = MenuItemBuilder::with_id(*id, shell.t(key));
        if let Some(a) = accel {
            item = item.accelerator(*a);
        }
        b = b.item(&item.build(app)?);
    }
    if quit {
        b = b.separator().item(
            &MenuItemBuilder::with_id("quit", shell.t("menu-file-quit"))
                .accelerator("CmdOrCtrl+Q")
                .build(app)?,
        );
    }
    b.build()
}

/// Menu contextuel de la sélection (S24.17/REQ-11), aux entrées fournies par l'application ;
/// leurs identifiants `edit:<action>` passent par les actions communes.
pub fn context<R: Runtime>(
    app: &AppHandle<R>,
    entries: &[plancraft_desktop::selection::MenuEntry],
) -> tauri::Result<Menu<R>> {
    let menu = Menu::new(app)?;
    let item = |e: &plancraft_desktop::selection::MenuEntry| {
        // Le raccourci est rappelé dans le texte : la touche est lue par la vue.
        let text = match &e.shortcut {
            Some(s) => format!("{}\t{s}", e.label),
            None => e.label.clone(),
        };
        MenuItemBuilder::with_id(format!("edit:{}", e.id), text)
            .enabled(e.enabled)
            .build(app)
    };
    for e in entries {
        if e.children.is_empty() {
            menu.append(&item(e)?)?;
            continue;
        }
        let mut sub = SubmenuBuilder::new(app, &e.label).enabled(e.enabled);
        for c in &e.children {
            sub = sub.item(&item(c)?);
        }
        menu.append(&sub.build()?)?;
    }
    Ok(menu)
}

pub fn build<R: Runtime>(app: &AppHandle<R>, shell: &Shell) -> tauri::Result<Menu<R>> {
    let file = submenu(app, shell, "menu-file", FILE, !cfg!(target_os = "macos"))?;
    let edit = submenu(app, shell, "menu-edit", EDIT, false)?;
    let view = submenu(app, shell, "menu-view", VIEW, false)?;
    let mut themes = SubmenuBuilder::new(app, shell.t("menu-view-theme"));
    for (id, key) in THEMES {
        themes = themes.item(&MenuItemBuilder::with_id(*id, shell.t(key)).build(app)?);
    }
    view.append(&PredefinedMenuItem::separator(app)?)?;
    view.append(&themes.build()?)?;
    let mut languages = SubmenuBuilder::new(app, shell.t("prefs-language-title"));
    for (id, key) in LANGUAGES {
        languages = languages.item(&MenuItemBuilder::with_id(*id, shell.t(key)).build(app)?);
    }
    // Fenêtre Préférences (S25.2/REQ-13) : Ctrl+, (Cmd+, sous macOS).
    let prefs = SubmenuBuilder::new(app, shell.t("prefs-title"))
        .item(
            &MenuItemBuilder::with_id("prefs", shell.t("prefs-open"))
                .accelerator("CmdOrCtrl+,")
                .build(app)?,
        )
        .separator()
        .item(&languages.build()?)
        .build()?;
    let menu = Menu::new(app)?;
    if cfg!(target_os = "macos") {
        // Menu de l'application (macOS) : Quitter y vit, avec Cmd+Q.
        let app_menu = SubmenuBuilder::new(app, shell.t("app-title"))
            .item(&PredefinedMenuItem::hide(app, None)?)
            .separator()
            .item(
                &MenuItemBuilder::with_id("quit", shell.t("menu-file-quit"))
                    .accelerator("CmdOrCtrl+Q")
                    .build(app)?,
            )
            .build()?;
        menu.append(&app_menu)?;
    }
    menu.append(&file)?;
    menu.append(&edit)?;
    menu.append(&view)?;
    menu.append(&prefs)?;
    menu.append(&submenu(app, shell, "menu-help", HELP, false)?)?;
    Ok(menu)
}
