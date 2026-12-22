//! S24.11 : déplacement d'un tableau posé sur une feuille (`sheet.table.move`).

use std::sync::Arc;

use plancraft_commands::{registry, SystemEnv, Workspace};
use serde_json::{json, Value};

struct T {
    ws: Workspace,
    doc: String,
}

impl T {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("plancraft-s2411-{}", std::process::id()));
        let mut ws = Workspace::new(Arc::new(SystemEnv::with_data_dir(dir)));
        let doc = registry()
            .execute("project.new", json!({"name": "Feuilles"}), &mut ws)
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        Self { ws, doc }
    }
    fn run(&mut self, name: &str, mut input: Value) -> Result<Value, (String, String)> {
        input["doc"] = self.doc.clone().into();
        registry()
            .execute(name, input, &mut self.ws)
            .map(|r| r.output)
            .map_err(|e| (e.code, e.path))
    }
    fn ok(&mut self, name: &str, input: Value) -> Value {
        self.run(name, input.clone())
            .unwrap_or_else(|e| panic!("{name} {input} : {e:?}"))
    }
    fn history(&mut self) -> Value {
        self.ok("history.list", json!({}))
    }
}

/// Feuille A3 paysage avec la nomenclature des portes posée en (20, 280).
fn placed() -> (T, String) {
    let mut t = T::new();
    let s = t.ok("schedule.create", json!({"category": "doors"}))["schedule_id"].clone();
    let sheet = t.ok(
        "sheet.create",
        json!({"name": "Menuiseries", "format": "A3", "orientation": "landscape"}),
    )["sheet_id"]
        .clone();
    let table = t.ok(
        "schedule.place",
        json!({"schedule_id": s, "sheet_id": sheet, "position": [20, 280]}),
    )["table_id"]
        .as_str()
        .unwrap()
        .to_owned();
    (t, table)
}

/// REQ-10 : le tableau glissé est déplacé, une opération annulable, position relue par
/// `sheet.list` et arrondie au 0,1 mm.
#[test]
fn req10_deplacer_un_tableau() {
    let (mut t, table) = placed();
    let before = t.history()["total"].as_u64();
    let out = t.ok(
        "sheet.table.move",
        json!({"table_id": table, "position": [120.04, 250.06]}),
    );
    assert_eq!(out["position"], json!([120.0, 250.1]));
    let list = t.ok("sheet.list", json!({}));
    let tables = &t.ws.docs[&t.doc].project.sheets[0].tables;
    assert_eq!(tables[0].position_mm, [120.0, 250.1], "{list}");
    let after = t.history()["total"].as_u64();
    assert_eq!(after.zip(before).map(|(a, b)| a - b), Some(1));
    t.ok("history.undo", json!({}));
    assert_eq!(
        t.ws.docs[&t.doc].project.sheets[0].tables[0].position_mm,
        [20.0, 280.0]
    );
}

/// REQ-16 : identifiant absent → `table_not_found`, rien ne change ; hors de la feuille →
/// `invalid_input`.
#[test]
fn req16_tableau_inconnu() {
    let (mut t, table) = placed();
    let project = serde_json::to_value(&t.ws.docs[&t.doc].project).unwrap();
    let history = t.history();
    let e = t
        .run(
            "sheet.table.move",
            json!({"table_id": "01900000-0000-7000-8000-000000000000", "position": [10, 10]}),
        )
        .unwrap_err();
    assert_eq!(e, ("table_not_found".to_owned(), "/table_id".to_owned()));
    let e = t
        .run(
            "sheet.table.move",
            json!({"table_id": table, "position": [500, 10]}),
        )
        .unwrap_err();
    assert_eq!(e, ("invalid_input".to_owned(), "/position".to_owned()));
    assert_eq!(
        serde_json::to_value(&t.ws.docs[&t.doc].project).unwrap(),
        project
    );
    assert_eq!(t.history(), history);
}
