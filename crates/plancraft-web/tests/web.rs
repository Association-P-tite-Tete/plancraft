//! S14.2 : application navigateur, partie testable hors navigateur (le pont des panneaux et
//! l'hôte de fichiers). Les essais dans les navigateurs sont dans apps/web/tests (Playwright).

use std::path::PathBuf;

use plancraft_render::command::DESKTOP_ONLY;
use plancraft_web::App;
use serde_json::{json, Value};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// REQ-02 : le navigateur a le registre du bureau, moins les requêtes qui relisent une image
/// du GPU. La liste attendue est gardée dans apps/web/tests/commands.json, que l'essai
/// Playwright compare à `command.list` dans chaque navigateur.
#[test]
fn req02_liste_des_commandes_du_navigateur() {
    let desktop = plancraft_render::command::registry();
    let names = desktop.names();
    for n in DESKTOP_ONLY {
        assert!(names.contains(n), "{n} absente du bureau");
    }
    let web: Vec<&str> = names
        .into_iter()
        .filter(|n| !DESKTOP_ONLY.contains(n) && !n.starts_with("test."))
        .collect();
    let file = root().join("apps/web/tests/commands.json");
    let want = serde_json::to_string_pretty(&json!({ "commands": web })).unwrap() + "\n";
    if std::env::var_os("PLANCRAFT_UPDATE_FIXTURES").is_some() {
        std::fs::write(&file, &want).unwrap();
    }
    let got = std::fs::read_to_string(&file).unwrap_or_default();
    assert_eq!(
        got, want,
        "apps/web/tests/commands.json périmé : PLANCRAFT_UPDATE_FIXTURES=1 cargo test -p plancraft-web"
    );
}

/// REQ-02 : les panneaux du bureau parlent au cœur par les mêmes appels.
#[test]
fn req02_appels_des_panneaux() {
    let mut app = App::new("fr-FR");
    app.call("ui_action", &json!({ "name": "new" })).unwrap();
    let state = app.call("ui_state", &json!({})).unwrap();
    assert_eq!(state["lang"], "fr");
    assert_eq!(state["status"]["project"], "Nouveau projet");
    assert!(state["strings"]["web-stored"].is_string());
    app.call("ui_set_tool", &json!({ "name": "wall" })).unwrap();
    assert_eq!(
        app.call("ui_state", &json!({})).unwrap()["status"]["tool"],
        "wall"
    );
    let rows = app
        .call("ui_log_rows", &json!({ "from": 0, "to": 10 }))
        .unwrap();
    assert_eq!(rows[0]["command"], "project.new");
    let e = app.call("ui_inconnu", &json!({})).unwrap_err();
    assert_eq!(e.code, "invalid_input");
    assert_eq!(e.message, "Appel inconnu : ui_inconnu");
    let e = app.call("ui_set_tool", &json!({})).unwrap_err();
    assert_eq!(e.code, "invalid_input");
    assert_eq!(e.message, "Argument absent ou invalide : name");
}

fn walls(app: &mut App) -> usize {
    let doc = app.desktop().doc().unwrap().to_owned();
    let out = app
        .call(
            "web_execute",
            &json!({ "name": "wall.list", "input": { "doc": doc } }),
        )
        .unwrap();
    out["walls"].as_array().map_or(0, Vec::len)
}

/// REQ-03 : ouvrir, modifier, enregistrer, rouvrir ; les fichiers restent dans la page.
#[test]
fn req03_ouvrir_modifier_enregistrer() {
    let mut app = App::new("fr");
    app.call("ui_action", &json!({ "name": "new" })).unwrap();
    let doc = app.desktop().doc().unwrap().to_owned();
    let level = app.call("ui_state", &json!({})).unwrap()["levels"]["active"].clone();
    app.call(
        "web_execute",
        &json!({ "name": "wall.create", "input": {
            "doc": doc, "level_id": level, "points": [[0, 0], [4000, 0]], "thickness": 200 } }),
    )
    .unwrap();
    let out = app
        .call("web_save", &json!({ "path": "/Maison.plancraft" }))
        .unwrap();
    assert_eq!(out["path"], "/Maison.plancraft");
    let bytes = app.file("/Maison.plancraft").expect("fichier écrit");
    assert_eq!(&bytes[..2], b"PK", "archive .plancraft");

    let mut other = App::new("fr");
    other.put_file("/copie.plancraft", bytes);
    other
        .call("web_open", &json!({ "path": "/copie.plancraft" }))
        .unwrap();
    assert_eq!(walls(&mut other), 1);
    let e = other
        .call("web_open", &json!({ "path": "/absent.plancraft" }))
        .unwrap_err();
    assert_eq!(e.code, "file_not_found");
}

/// Souris et clavier : tracer un mur à l'écran comme dans l'application de bureau.
#[test]
fn trace_d_un_mur_a_la_souris() {
    let mut app = App::new("fr");
    app.call("ui_action", &json!({ "name": "new" })).unwrap();
    app.call("web_resize", &json!({ "width": 800, "height": 600 }))
        .unwrap();
    app.call("ui_set_tool", &json!({ "name": "wall" })).unwrap();
    for (kind, x) in [("click", 200.0), ("move", 600.0), ("click", 600.0)] {
        app.call("web_pointer", &json!({ "kind": kind, "x": x, "y": 300.0 }))
            .unwrap();
    }
    app.call("web_key", &json!({ "key": "Enter" })).unwrap();
    assert_eq!(walls(&mut app), 1);
    app.call("ui_action", &json!({ "name": "undo" })).unwrap();
    assert_eq!(walls(&mut app), 0);
    let e = app
        .call("web_pointer", &json!({ "kind": "drag", "x": 0, "y": 0 }))
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    let v: Value = app
        .call("ui_action", &json!({ "name": "zoom_in" }))
        .unwrap();
    assert!(v.is_null());
}

/// S14.22/REQ-02, REQ-03, REQ-09 : export depuis la page, fichier écrit en mémoire du cœur pour
/// le téléchargement, octets du bureau.
#[test]
fn s14_22_export_depuis_la_page() {
    let mut app = App::new("fr");
    app.call("ui_action", &json!({ "name": "new" })).unwrap();
    let doc = app.desktop().doc().unwrap().to_owned();
    let level = app.call("ui_state", &json!({})).unwrap()["levels"]["active"].clone();
    app.call(
        "web_execute",
        &json!({ "name": "wall.create", "input": {
            "doc": doc, "level_id": level, "points": [[0, 0], [4000, 0], [4000, 3000]],
            "thickness": 200 } }),
    )
    .unwrap();
    let out = app.call("web_export", &json!({ "format": "dxf" })).unwrap();
    assert_eq!(out["name"], "Nouveau_projet.dxf");
    let dxf = app.file(out["path"].as_str().unwrap()).expect("DXF écrit");
    // Même fichier que la commande du bureau.
    app.call(
        "web_execute",
        &json!({ "name": "export.dxf", "input": { "doc": doc, "path": "/bureau.dxf" } }),
    )
    .unwrap();
    assert_eq!(dxf, app.file("/bureau.dxf").unwrap());
    let out = app.call("web_export", &json!({ "format": "svg" })).unwrap();
    let svg = app.file(out["path"].as_str().unwrap()).expect("SVG écrit");
    assert!(svg.starts_with(b"<?xml"));
    let e = app
        .call("web_export", &json!({ "format": "doc" }))
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    // Projet sans feuille : le PDF est refusé par la commande, avec son code.
    let e = app
        .call("web_export", &json!({ "format": "pdf" }))
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}
