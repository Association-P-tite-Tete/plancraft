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

/// S14.2 : le projet n'est dit enregistré qu'une fois son fichier écrit par la page, dans l'état
/// où il a été écrit.
#[test]
fn enregistre_une_fois_le_fichier_ecrit() {
    let mut app = App::new("fr");
    app.call("ui_action", &json!({ "name": "new" })).unwrap();
    let doc = app.desktop().doc().unwrap().to_owned();
    let level = app.call("ui_state", &json!({})).unwrap()["levels"]["active"].clone();
    let wall = json!({ "name": "wall.create", "input": {
        "doc": doc, "level_id": level, "points": [[0, 0], [4000, 0]], "thickness": 200 } });
    let status = |app: &mut App| {
        let s = app.call("ui_state", &json!({})).unwrap()["status"].clone();
        (s["modified"].clone(), s["path"].clone())
    };
    app.call("web_execute", &wall).unwrap();
    let path = "/Maison.plancraft";
    let copy = app.call("web_save_copy", &json!({ "path": path })).unwrap();
    assert!(app.file(path).is_some());
    assert_eq!(status(&mut app), (json!(true), json!(null)));

    let done = json!({ "doc": doc, "path": path, "revision": copy["revision"] });
    app.call("web_saved", &done).unwrap();
    assert_eq!(status(&mut app), (json!(false), json!(path)));

    // Modifié pendant l'écriture : reste à enregistrer.
    let copy = app.call("web_save_copy", &json!({ "path": path })).unwrap();
    app.call("web_execute", &wall).unwrap();
    let done = json!({ "doc": doc, "path": path, "revision": copy["revision"] });
    app.call("web_saved", &done).unwrap();
    assert_eq!(status(&mut app), (json!(true), json!(path)));
}

/// S14.19 : la copie de secours laisse le projet « à enregistrer » et sans fichier ; reprise dans une
/// page neuve, elle rend son contenu, toujours à enregistrer.
#[test]
fn copie_de_secours_puis_reprise() {
    let status = |app: &mut App| {
        let s = app.call("ui_state", &json!({})).unwrap()["status"].clone();
        (s["modified"].clone(), s["path"].clone())
    };
    let mut app = App::new("fr");
    app.call("ui_action", &json!({ "name": "new" })).unwrap();
    let doc = app.desktop().doc().unwrap().to_owned();
    let level = app.call("ui_state", &json!({})).unwrap()["levels"]["active"].clone();
    let start = json!({ "name": "survey.start", "input": {
        "doc": doc, "level_id": level, "room_name": "Chambre" } });
    app.call("web_execute", &start).unwrap();
    let path = "/secours/Maison.plancraft";
    app.call("web_copy", &json!({ "path": path })).unwrap();
    assert_eq!(status(&mut app), (json!(true), json!(null)));

    let mut next = App::new("fr");
    let path = "/Maison.plancraft";
    next.put_file(path, app.file("/secours/Maison.plancraft").unwrap());
    next.call("web_resume", &json!({ "path": path })).unwrap();
    assert_eq!(status(&mut next).0, json!(true));
    let doc = next.desktop().doc().unwrap().to_owned();
    let list = json!({ "name": "survey.list", "input": { "doc": doc } });
    let list = next.call("web_execute", &list).unwrap();
    assert_eq!(list["surveys"][0]["room_name"], "Chambre");
}

/// S15.10 : l'outil actif se règle dans le navigateur comme au bureau, refus compris.
#[test]
fn s15_10_reglage_de_l_outil() {
    let mut app = App::new("fr");
    app.call("ui_action", &json!({ "name": "new" })).unwrap();
    app.call("ui_set_tool", &json!({ "name": "dormer" }))
        .unwrap();
    let kind = |app: &mut App| {
        app.call("ui_state", &json!({})).unwrap()["status"]["command_bar"]["fields"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["name"] == "kind")
            .unwrap()["value"]
            .clone()
    };
    app.call(
        "ui_set_tool_param",
        &json!({ "name": "kind", "value": "hip" }),
    )
    .unwrap();
    assert_eq!(kind(&mut app), "hip");
    let e = app
        .call(
            "ui_set_tool_param",
            &json!({ "name": "kind", "value": "absent" }),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    assert_eq!(kind(&mut app), "hip");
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

/// S14.22/REQ-01 à REQ-03 : les commandes d'export sont dans le navigateur ; le fichier s'écrit
/// en mémoire du cœur, où la page le lit pour le télécharger (dialogue S24.16).
#[test]
fn s14_22_exports_dans_le_navigateur() {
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
    let mut export = |name: &str, input: Value| {
        app.call("web_execute", &json!({ "name": name, "input": input }))
            .map(|_| app.file(input["path"].as_str().unwrap()).expect("écrit"))
    };
    let dxf = export("export.dxf", json!({ "doc": doc, "path": "/plan.dxf" })).unwrap();
    assert!(String::from_utf8_lossy(&dxf).contains("SECTION"));
    let svg = export(
        "view.export",
        json!({ "doc": doc, "view": "plan", "format": "svg", "path": "/plan.svg" }),
    )
    .unwrap();
    assert!(svg.starts_with(b"<?xml"));
    // Projet sans feuille : le PDF est refusé par la commande, avec son code.
    let e = export("export.pdf", json!({ "doc": doc, "path": "/plan.pdf" })).unwrap_err();
    assert_eq!(e.code, "invalid_input");
    // Le dialogue de S24.16 propose désormais ces formats.
    let dialog = app
        .call("ui_export_dialog", &json!({}))
        .unwrap()
        .to_string();
    for f in ["export.pdf", "export.dxf", "view.export"] {
        assert!(dialog.contains(f), "{f} absent du dialogue");
    }
}

/// S24.2/REQ-05 : `ui_call` du navigateur rend les mêmes sorties et les mêmes erreurs que celui
/// du bureau, et l'état donne les panneaux déclarés et leur disposition.
#[test]
fn s24_2_req05_meme_appel_generique() {
    use std::sync::Arc;
    let mut app = App::new("fr-FR");
    app.call("ui_action", &json!({ "name": "new" })).unwrap();
    let web = app
        .call("ui_call", &json!({ "command": "level.list", "args": {} }))
        .unwrap();
    let doc = app.call("web_document", &json!({})).unwrap();
    let direct = app
        .call(
            "web_execute",
            &json!({ "name": "level.list", "input": { "doc": doc } }),
        )
        .unwrap();
    assert_eq!(web, direct);

    let mut desktop = plancraft_desktop::Desktop::with_adapter(
        Arc::new(plancraft_commands::SystemEnv::default()),
        "fr",
        plancraft_render::gpu::Adapter::Software,
    );
    desktop.new_project("Nouveau projet").unwrap();
    let names = |v: &Value| -> Vec<String> {
        v["levels"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| l["name"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(
        names(&desktop.ui_call("level.list", json!({})).unwrap()),
        names(&web)
    );

    let args = json!({ "wall_id": "00000000-0000-0000-0000-000000000000" });
    let e = app
        .call(
            "ui_call",
            &json!({ "command": "wall.delete", "args": args }),
        )
        .unwrap_err();
    let d = desktop.ui_call("wall.delete", args).unwrap_err();
    assert_eq!((e.code, e.message), (d.code, d.message));

    assert_eq!(
        app.call("web_writes", &json!({ "command": "wall.create" }))
            .unwrap(),
        true
    );
    assert_eq!(
        app.call("web_writes", &json!({ "command": "level.list" }))
            .unwrap(),
        false
    );
    let state = app.call("ui_state", &json!({})).unwrap();
    assert_eq!(state["panels"][0]["id"], "outline");
    assert_eq!(state["layout"]["active"]["right"], "outline");
}

/// S25.9/REQ-10 : le dépôt de fichiers du navigateur suit le parcours `file.open_any`.
#[test]
fn s25_9_depot_par_file_open_any() {
    let corpus = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/corpus");
    let mut app = App::new("fr");
    app.put_file(
        "/appartement.plancraft",
        std::fs::read(corpus.join("reference/appartement.plancraft")).unwrap(),
    );
    let out = app
        .call("web_open_any", &json!({ "path": "/appartement.plancraft" }))
        .unwrap();
    assert_eq!(out["action"], "opened");
    let doc = app.desktop().doc().unwrap().to_owned();
    assert_eq!(out["doc"], doc.as_str());
    app.put_file(
        "/plan.png",
        std::fs::read(corpus.join("pdf_underlay/imagemagick-plan.png")).unwrap(),
    );
    let out = app
        .call("web_open_any", &json!({ "path": "/plan.png" }))
        .unwrap();
    assert_eq!(out["action"], "imported");
    assert_eq!(out["command"], "underlay.import");
    assert_eq!(app.desktop().doc(), Some(doc.as_str()));
    app.put_file("/bruit.bin", vec![0, 200, 13, 7, 255, 1, 0, 9]);
    let e = app
        .call("web_open_any", &json!({ "path": "/bruit.bin" }))
        .unwrap_err();
    assert_eq!(e.code, "format_unknown");
}

/// S24.16/REQ-01, REQ-05 : le dialogue Exporter du navigateur liste les formats de ses
/// commandes et écrit le fichier dans le cœur, que la page télécharge.
#[test]
fn s24_16_exporter_dans_le_navigateur() {
    let mut app = App::new("fr");
    app.call("ui_action", &json!({ "name": "new" })).unwrap();
    let dialog = app.call("ui_export_dialog", &json!({})).unwrap();
    let ids: Vec<&str> = dialog["formats"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|f| f["id"].as_str())
        .collect();
    assert!(ids.contains(&"gltf"), "{ids:?}");
    let path = "/export/projet.glb";
    let status = app
        .call(
            "ui_export_start",
            &json!({ "request": { "format": "gltf", "path": path, "options": {} } }),
        )
        .unwrap();
    // Dans le navigateur l'export se fait tout de suite ; hors navigateur (cet essai), en tâche.
    let mut state = status["state"].clone();
    for _ in 0..600 {
        if state != "running" {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        state = app.call("ui_export_status", &json!({})).unwrap()["state"].clone();
    }
    assert_eq!(state, "done");
    assert!(app.file(path).is_some_and(|b| b.starts_with(b"glTF")));
}

/// S14.22/REQ-11 : l'export confié à une autre instance du cœur (le worker de la page) rend le
/// même fichier, publie sa progression, et une annulation ne laisse rien.
#[test]
fn s14_22_req11_export_dans_une_autre_instance() {
    use std::sync::Mutex;
    static SEEN: Mutex<Vec<(u8, String)>> = Mutex::new(Vec::new());
    let mut page = App::new("fr");
    page.call("ui_action", &json!({ "name": "new" })).unwrap();
    let doc = page.desktop().doc().unwrap().to_owned();
    let level = page.call("ui_state", &json!({})).unwrap()["levels"]["active"].clone();
    page.call(
        "web_execute",
        &json!({ "name": "wall.create", "input": {
            "doc": doc, "level_id": level, "points": [[0, 0], [4000, 0], [4000, 3000]],
            "thickness": 200 } }),
    )
    .unwrap();
    for name in ["A", "B"] {
        page.call(
            "web_execute",
            &json!({ "name": "sheet.create", "input": {
                "doc": doc, "name": name, "format": "A0", "orientation": "landscape" } }),
        )
        .unwrap();
    }
    let path = "/export/Maison.pdf";
    let request = json!({ "format": "pdf", "path": path, "options": {} });
    let args = json!({ "request": request });

    // Annulation : état `cancelled` tout de suite, une fin tardive est ignorée.
    let detached = page.call("web_export_detach", &args).unwrap();
    assert_eq!(detached["status"]["state"], "running");
    assert_eq!(detached["status"]["cancellable"], true);
    let e = page.call("web_export_detach", &args).unwrap_err();
    assert_eq!(e.code, "export_running");
    page.call("ui_export_cancel", &json!({})).unwrap();
    let status = page
        .call(
            "web_export_finish",
            &json!({ "request": request, "output": {} }),
        )
        .unwrap();
    assert_eq!(status["state"], "cancelled");
    assert_eq!(status["error"]["code"], "cancelled");
    assert!(page.file(path).is_none());

    // Export complet : copie du projet passée à la seconde instance.
    let detached = page.call("web_export_detach", &args).unwrap();
    let project = detached["project"].as_str().unwrap();
    let mut worker = App::new("fr");
    worker.put_file(project, page.take_file(project).unwrap());
    assert!(page.file(project).is_none());
    let output = worker
        .export_run(&detached["task"], |p, m| {
            SEEN.lock().unwrap().push((p, m.to_owned()));
        })
        .unwrap();
    assert!(output["pages"].as_u64().unwrap() >= 2);
    assert!(worker.take_file(path).unwrap().starts_with(b"%PDF"));
    let seen = SEEN.lock().unwrap().clone();
    assert!(seen.iter().any(|(p, _)| *p > 0 && *p < 100), "{seen:?}");
    assert!(seen.iter().all(|(_, m)| !m.is_empty()));
    page.call(
        "web_export_progress",
        &json!({ "percent": 47, "message": seen[0].1 }),
    )
    .unwrap();
    let running = page.call("ui_export_status", &json!({})).unwrap();
    assert_eq!(running["percent"], 47);
    let status = page
        .call(
            "web_export_finish",
            &json!({ "request": request, "output": output }),
        )
        .unwrap();
    assert_eq!(status["state"], "done");
    // Le PDF est dans la fenêtre Imprimer : il ne change pas le format proposé par Exporter.
    let dialog = page.call("ui_export_dialog", &json!({})).unwrap();
    assert_eq!(dialog["format"], json!(null));

    // Arrêt du worker lui-même : échec traduit, le dialogue peut relancer.
    page.call("web_export_detach", &args).unwrap();
    let status = page
        .call(
            "web_export_finish",
            &json!({ "request": request, "error": "out of memory" }),
        )
        .unwrap();
    assert_eq!(status["state"], "failed");
    assert!(status["error"]["message"]
        .as_str()
        .unwrap()
        .contains("out of memory"));
}

/// S24.15 : tâche d'un panneau confiée au worker ; sa modification est refaite dans la page et
/// s'annule ; une tâche annulée ne change rien.
#[test]
fn s24_15_tache_dans_une_autre_instance() {
    let mut page = App::new("fr");
    page.call("ui_action", &json!({ "name": "new" })).unwrap();
    let args = json!({ "command": "site.set_north", "args": { "angle_deg": 15.0 } });
    let north = |page: &mut App| {
        page.call("ui_call", &json!({ "command": "site.get", "args": {} }))
            .unwrap()["north_deg"]
            .clone()
    };

    // Annulation : une fin tardive est ignorée.
    let detached = page.call("web_task_detach", &args).unwrap();
    assert_eq!(detached["status"]["state"], "running");
    page.call("ui_task_cancel", &json!({})).unwrap();
    let late = json!({ "output": { "output": {}, "replay": { "angle_deg": 15.0 } } });
    let status = page.call("web_task_finish", &late).unwrap();
    assert_eq!(status["state"], "cancelled");
    assert!(north(&mut page).is_null());

    let detached = page.call("web_task_detach", &args).unwrap();
    let project = detached["project"].as_str().unwrap();
    let mut worker = App::new("fr");
    worker.put_file(project, page.take_file(project).unwrap());
    let output = worker.task_run(&detached["task"], |_, _| {}).unwrap();
    page.call(
        "web_task_progress",
        &json!({ "percent": 40, "message": "Lecture" }),
    )
    .unwrap();
    let running = page.call("ui_task_status", &json!({})).unwrap();
    assert_eq!(
        (&running["percent"], &running["message"]),
        (&json!(40), &json!("Lecture"))
    );
    let status = page
        .call("web_task_finish", &json!({ "output": output }))
        .unwrap();
    assert_eq!(status["state"], "done", "{status}");
    assert_eq!(status["applied"], true);
    assert_eq!(north(&mut page), 15.0);
    page.call("ui_call", &json!({ "command": "history.undo", "args": {} }))
        .unwrap();
    assert!(north(&mut page).is_null());

    // Lecture : pas de copie du projet ; worker arrêté, erreur lisible.
    let args = json!({ "command": "cadastre.search", "args": { "query": "Dijon" } });
    let detached = page.call("web_task_detach", &args).unwrap();
    assert!(detached["project"].is_null());
    let status = page
        .call("web_task_finish", &json!({ "error": "mémoire" }))
        .unwrap();
    assert_eq!(status["state"], "failed");
    assert!(status["error"]["message"]
        .as_str()
        .unwrap()
        .contains("mémoire"));
}
