//! Tests de la story S24.3 : onglets de vues de la zone de dessin (`ui.views.list`,
//! `ui.views.open`, `ui.views.close`, `ui.views.split`).

use std::path::PathBuf;
use std::sync::Arc;

use plancraft_commands::{registry, SystemEnv, Workspace};
use serde_json::{json, Value};

struct Dir(PathBuf);
impl Dir {
    fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("plancraft-s243-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Self(p)
    }
    /// Espace de travail neuf sur ce dossier : un redémarrage de l'application.
    fn ws(&self) -> Workspace {
        Workspace::new(Arc::new(SystemEnv::with_data_dir(self.0.join("donnees"))))
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn run(ws: &mut Workspace, name: &str, input: Value) -> Result<Value, (String, String)> {
    registry()
        .execute(name, input, ws)
        .map(|r| r.output)
        .map_err(|e| (e.code, e.path))
}

fn ok(ws: &mut Workspace, name: &str, input: Value) -> Value {
    run(ws, name, input.clone()).unwrap_or_else(|e| panic!("{name} {input} : {e:?}"))
}

/// Projet neuf avec un mur et une coupe ; renvoie (doc, coupe).
fn project(ws: &mut Workspace) -> (String, String) {
    let doc = ok(ws, "project.new", json!({"name": "Onglets"}))["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let level = ws.docs[&doc].project.levels[0].id.to_string();
    ok(
        ws,
        "wall.create",
        json!({"doc": doc, "level_id": level, "points": [[0, 0], [4000, 0]]}),
    );
    let section = ok(
        ws,
        "section.create",
        json!({"doc": doc, "level_id": level, "line": [[2000, -1000], [2000, 1000]], "look": "left"}),
    )["view_id"]
        .as_str()
        .unwrap()
        .to_owned();
    (doc, section)
}

fn tab_ids(v: &Value) -> Vec<String> {
    v["tabs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["tab_id"].as_str().unwrap().to_owned())
        .collect()
}

/// REQ-01 : un projet ouvert montre le plan seul, en premier.
#[test]
fn req01_plan_en_premier() {
    let dir = Dir::new("plan");
    let mut ws = dir.ws();
    let (doc, _) = project(&mut ws);
    let l = ok(&mut ws, "ui.views.list", json!({"doc": doc}));
    assert_eq!(tab_ids(&l), ["plan"]);
    assert_eq!(l["tabs"][0]["kind"], "plan");
    assert_eq!(l["active"]["left"], "plan");
    assert_eq!(l["split"], false);
}

/// REQ-02, REQ-03 : ouvrir la 3D puis la coupe deux fois ; un seul onglet par vue, actif.
#[test]
fn req02_req03_ouvrir_et_deja_ouverte() {
    let dir = Dir::new("ouvrir");
    let mut ws = dir.ws();
    let (doc, section) = project(&mut ws);
    let o = ok(
        &mut ws,
        "ui.views.open",
        json!({"doc": doc, "view": {"kind": "3d"}}),
    );
    assert_eq!(o["tab_id"], "3d");
    let l = ok(&mut ws, "ui.views.list", json!({"doc": doc}));
    assert_eq!(l["active"]["left"], "3d");
    for _ in 0..2 {
        ok(
            &mut ws,
            "ui.views.open",
            json!({"doc": doc, "view": {"kind": "section", "id": section}}),
        );
    }
    let l = ok(&mut ws, "ui.views.list", json!({"doc": doc}));
    assert_eq!(tab_ids(&l), ["plan", "3d", section.as_str()]);
    assert_eq!(l["active"]["left"], json!(section));
}

/// REQ-04 : une vue inconnue est refusée sans changer les onglets.
#[test]
fn req04_vue_inconnue() {
    let dir = Dir::new("inconnue");
    let mut ws = dir.ws();
    let (doc, _) = project(&mut ws);
    let before = ok(&mut ws, "ui.views.list", json!({"doc": doc}));
    let e = run(
        &mut ws,
        "ui.views.open",
        json!({"doc": doc, "view": {"kind": "section", "id": "inconnu"}}),
    )
    .unwrap_err();
    assert_eq!(e.0, "view_not_found");
    assert_eq!(ok(&mut ws, "ui.views.list", json!({"doc": doc})), before);
    // Une coupe sans identifiant est une entrée invalide.
    let e = run(
        &mut ws,
        "ui.views.open",
        json!({"doc": doc, "view": {"kind": "section"}}),
    )
    .unwrap_err();
    assert_eq!(e, ("invalid_input".to_owned(), "/view/id".to_owned()));
}

/// REQ-05 : fermer la 3D la retire ; le plan ne se ferme pas ; le projet ne change pas.
#[test]
fn req05_fermer() {
    let dir = Dir::new("fermer");
    let mut ws = dir.ws();
    let (doc, _) = project(&mut ws);
    ok(
        &mut ws,
        "ui.views.open",
        json!({"doc": doc, "view": {"kind": "3d"}}),
    );
    let project = serde_json::to_value(&ws.docs[&doc].project).unwrap();
    let history = ok(&mut ws, "history.list", json!({"doc": doc}));
    let out = ok(
        &mut ws,
        "ui.views.close",
        json!({"doc": doc, "tab_id": "3d"}),
    );
    assert_eq!(out["tabs"], json!(["plan"]));
    let e = run(
        &mut ws,
        "ui.views.close",
        json!({"doc": doc, "tab_id": "plan"}),
    )
    .unwrap_err();
    assert_eq!(e.0, "tab_not_closable");
    let e = run(
        &mut ws,
        "ui.views.close",
        json!({"doc": doc, "tab_id": "rien"}),
    )
    .unwrap_err();
    assert_eq!(e.0, "tab_not_found");
    assert_eq!(
        serde_json::to_value(&ws.docs[&doc].project).unwrap(),
        project
    );
    assert_eq!(ok(&mut ws, "history.list", json!({"doc": doc})), history);
    let l = ok(&mut ws, "ui.views.list", json!({"doc": doc}));
    assert_eq!(l["active"]["left"], "plan");
}

/// REQ-07 : partage de la zone ; ratio borné à 20–80 %.
#[test]
fn req07_cote_a_cote() {
    let dir = Dir::new("partage");
    let mut ws = dir.ws();
    let (doc, _) = project(&mut ws);
    ok(
        &mut ws,
        "ui.views.open",
        json!({"doc": doc, "view": {"kind": "3d"}, "pane": "right"}),
    );
    let out = ok(
        &mut ws,
        "ui.views.split",
        json!({"doc": doc, "split": true, "ratio": 0.9}),
    );
    assert_eq!(out["ratio"], 0.8);
    let out = ok(
        &mut ws,
        "ui.views.split",
        json!({"doc": doc, "split": true, "ratio": 0.05}),
    );
    assert_eq!(out["ratio"], 0.2);
    let l = ok(&mut ws, "ui.views.list", json!({"doc": doc}));
    assert_eq!(l["split"], true);
    assert_eq!(l["active"]["left"], "plan");
    assert_eq!(l["active"]["right"], "3d");
}

/// REQ-12 : la coupe supprimée du projet ferme son onglet.
#[test]
fn req12_vue_supprimee() {
    let dir = Dir::new("supprimee");
    let mut ws = dir.ws();
    let (doc, section) = project(&mut ws);
    ok(
        &mut ws,
        "ui.views.open",
        json!({"doc": doc, "view": {"kind": "section", "id": section}}),
    );
    ok(
        &mut ws,
        "section.delete",
        json!({"doc": doc, "view_id": section}),
    );
    let l = ok(&mut ws, "ui.views.list", json!({"doc": doc}));
    assert_eq!(tab_ids(&l), ["plan"]);
    assert_eq!(l["active"]["left"], "plan");
}

/// REQ-13 : trois onglets retrouvés à la réouverture du projet.
#[test]
fn req13_onglets_memorises() {
    let dir = Dir::new("memoire");
    let path = dir.0.join("maison.plancraft");
    let path = path.to_str().unwrap();
    let mut ws = dir.ws();
    let (doc, section) = project(&mut ws);
    ok(&mut ws, "project.save", json!({"doc": doc, "path": path}));
    ok(
        &mut ws,
        "ui.views.open",
        json!({"doc": doc, "view": {"kind": "3d"}}),
    );
    ok(
        &mut ws,
        "ui.views.open",
        json!({"doc": doc, "view": {"kind": "section", "id": section}}),
    );
    let before = ok(&mut ws, "ui.views.list", json!({"doc": doc}));
    assert_eq!(tab_ids(&before).len(), 3);
    drop(ws);
    let mut ws = dir.ws();
    let doc = ok(&mut ws, "project.open", json!({"path": path}))["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let after = ok(&mut ws, "ui.views.list", json!({"doc": doc}));
    assert_eq!(after, before);
}
