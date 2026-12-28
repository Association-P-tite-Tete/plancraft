//! Menus de l'application (S14.1/REQ-11) : raccourcis natifs, Cmd sous macOS et Ctrl ailleurs
//! (`CmdOrCtrl`), libellés dans la langue de l'interface. Les entrées et leurs raccourcis par défaut
//! viennent de `plancraft_commands::keymap` (S25.3) ; les menus sont refaits quand un raccourci
//! change.

use plancraft_commands::keymap::{
    display, MenuItem, EDIT, FILE, HELP, LANGUAGES, PREFS, THEMES, VIEW,
};
use tauri::menu::{IsMenuItem, Menu, MenuItemBuilder, PredefinedMenuItem, Submenu, SubmenuBuilder};
use tauri::{AppHandle, Runtime};

use crate::Shell;

/// Entrée `(action, clé du libellé, _)`, avec son raccourci en vigueur.
fn item<R: Runtime>(
    app: &AppHandle<R>,
    shell: &Shell,
    (id, key, _): &MenuItem,
) -> tauri::Result<tauri::menu::MenuItem<R>> {
    let text = shell.t(key);
    let shortcut = shell.desktop().menu_shortcut(id).map(str::to_owned);
    if let Some(s) = shortcut {
        // Un raccourci que le système ne sait pas lire ne prive pas l'application de ses menus.
        match MenuItemBuilder::with_id(*id, &text)
            .accelerator(s)
            .build(app)
        {
            Ok(item) => return Ok(item),
            Err(e) => eprintln!("plancraft : raccourci de « {id} » : {e}"),
        }
    }
    MenuItemBuilder::with_id(*id, text).build(app)
}

fn submenu<R: Runtime>(
    app: &AppHandle<R>,
    shell: &Shell,
    title: &str,
    items: &[MenuItem],
) -> tauri::Result<Submenu<R>> {
    let mut b = SubmenuBuilder::new(app, shell.t(title));
    for entry in items {
        // macOS : À propos vit dans le menu de l'application.
        if entry.0 == "about" && cfg!(target_os = "macos") {
            continue;
        }
        if entry.0 == "quit" {
            // macOS : Quitter vit dans le menu de l'application.
            if cfg!(target_os = "macos") {
                continue;
            }
            b = b.separator();
        }
        b = b.item(&item(app, shell, entry)?);
    }
    b.build()
}

/// Menu contextuel de la sélection (S24.17/REQ-11), aux entrées fournies par l'application ;
/// leurs identifiants `edit:<action>` passent par les actions communes.
pub fn context<R: Runtime>(
    app: &AppHandle<R>,
    entries: &[plancraft_desktop::selection::MenuEntry],
    lang: &str,
) -> tauri::Result<Menu<R>> {
    let menu = Menu::new(app)?;
    let item = |e: &plancraft_desktop::selection::MenuEntry| {
        // Le raccourci est rappelé dans le texte : la touche est lue par la vue.
        let text = match &e.shortcut {
            Some(s) => format!(
                "{}\t{}",
                e.label,
                display(s, lang, cfg!(target_os = "macos"))
            ),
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
    let file = submenu(app, shell, "menu-file", FILE)?;
    let edit = submenu(app, shell, "menu-edit", EDIT)?;
    let view = submenu(app, shell, "menu-view", VIEW)?;
    view.append(&PredefinedMenuItem::separator(app)?)?;
    view.append(&submenu(app, shell, "menu-view-theme", THEMES)?)?;
    // Fenêtre Préférences (S25.2/REQ-13), puis les langues.
    let prefs = submenu(app, shell, "prefs-title", PREFS)?;
    prefs.append(&PredefinedMenuItem::separator(app)?)?;
    prefs.append(&submenu(app, shell, "prefs-language-title", LANGUAGES)?)?;
    let menu = Menu::new(app)?;
    if cfg!(target_os = "macos") {
        // Menu de l'application (macOS) : À propos d'abord, Quitter à la fin, avec Cmd+Q.
        let own = |id: &str| {
            FILE.iter()
                .chain(HELP)
                .filter(|e| e.0 == id)
                .map(|e| item(app, shell, e))
                .collect::<tauri::Result<Vec<_>>>()
        };
        let (about, quit) = (own("about")?, own("quit")?);
        let about: Vec<&dyn IsMenuItem<R>> = about.iter().map(|i| i as _).collect();
        let quit: Vec<&dyn IsMenuItem<R>> = quit.iter().map(|i| i as _).collect();
        let app_menu = SubmenuBuilder::new(app, shell.t("app-title"))
            .items(&about)
            .separator()
            .item(&PredefinedMenuItem::hide(app, None)?)
            .separator()
            .items(&quit)
            .build()?;
        menu.append(&app_menu)?;
    }
    menu.append(&file)?;
    menu.append(&edit)?;
    menu.append(&view)?;
    menu.append(&prefs)?;
    menu.append(&submenu(app, shell, "menu-help", HELP)?)?;
    Ok(menu)
}
