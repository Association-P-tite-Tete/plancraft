//! S14.1/REQ-07 : sélection partagée (`selection.set`, `selection.get`).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{registry, Env, Workspace};
use serde_json::{json, Value};

struct TestEnv(AtomicU64);
impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        1_796_651_100_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        let mut b = [0u8; 10];
        b[2..].copy_from_slice(&self.0.fetch_add(1, Ordering::SeqCst).to_be_bytes());
        b
    }
}

fn ids(v: &Value) -> Vec<String> {
    v["object_ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i.as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn s14_1_req07_selection_partagee() {
    let reg = registry();
    let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
    let doc = reg
        .execute("project.new", json!({"name": "Maison"}), &mut ws)
        .unwrap()
        .output["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let level = ws.docs[&doc].project.levels[0].id.to_string();
    let mut run = |name: &str, mut input: Value| {
        input["doc"] = doc.clone().into();
        reg.execute(name, input, &mut ws)
    };
    let walls: Vec<String> = run(
        "wall.create",
        json!({"level_id": level, "points": [[0, 0], [4000, 0], [4000, 3000]], "thickness": 200}),
    )
    .unwrap()
    .output["wall_ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    assert!(ids(&run("selection.get", json!({})).unwrap().output).is_empty());
    let out = run("selection.set", json!({"object_ids": [walls[0]]}))
        .unwrap()
        .output;
    assert_eq!(ids(&out), [walls[0].clone()]);
    assert_eq!(out["selection"][0]["category"], "wall");
    assert_eq!(out["selection"][0]["update_command"], "wall.update");
    assert_eq!(out["selection"][0]["level_id"], level.as_str());
    // Ajout, sans doublon, puis retrait.
    let out = run(
        "selection.set",
        json!({"object_ids": [walls[1], walls[0]], "mode": "add"}),
    )
    .unwrap()
    .output;
    assert_eq!(ids(&out), walls);
    let out = run(
        "selection.set",
        json!({"object_ids": [walls[0]], "mode": "remove"}),
    )
    .unwrap()
    .output;
    assert_eq!(ids(&out), [walls[1].clone()]);
    // Objet inconnu : erreur, sélection inchangée.
    let e = run(
        "selection.set",
        json!({"object_ids": [walls[0], "0190f5d0-0000-7000-8000-000000000099"]}),
    )
    .unwrap_err();
    assert_eq!(e.code, "object_not_found");
    assert_eq!(e.path, "/object_ids/1");
    assert_eq!(
        ids(&run("selection.get", json!({})).unwrap().output),
        [walls[1].clone()]
    );
    // État d'affichage : ni historique ni modification du document.
    let history = run("history.list", json!({})).unwrap().output;
    assert!(!history.to_string().contains("selection.set"));
    // Un objet supprimé sort de la sélection.
    run("wall.delete", json!({"wall_ids": [walls[1]]})).unwrap();
    assert!(ids(&run("selection.get", json!({})).unwrap().output).is_empty());
}

#[test]
fn s14_1_req05_commandes_de_modification_existent() {
    let reg = registry();
    for c in [
        "wall",
        "partition",
        "door",
        "window",
        "room",
        "slab",
        "slab_opening",
        "stair",
        "electrical",
    ] {
        let name = plancraft_commands::selection::update_command(c).unwrap();
        assert!(reg.names().contains(&name), "{name}");
    }
    assert_eq!(
        plancraft_commands::selection::update_command("lining"),
        None
    );
}
