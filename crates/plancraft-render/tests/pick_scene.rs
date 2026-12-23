//! Clic sur la vue plan sans adaptateur graphique (runner macOS sans Metal) : l'objet est retrouvé
//! d'après la scène seule. Aucun rendu ici, donc ce test tourne sur toutes les machines.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{Env, Workspace};
use plancraft_render::interactive::{pick_scene, plan_scene};
use serde_json::json;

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

#[test]
fn clic_sans_moteur_de_rendu() {
    let reg = plancraft_render::command::registry();
    let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
    let run = |ws: &mut Workspace, name: &str, input| {
        reg.execute(name, input, ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output
    };
    let doc = run(&mut ws, "project.new", json!({ "name": "Clic" }))["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let level = ws.docs[&doc].project.levels[0].id.to_string();
    let wall = run(
        &mut ws,
        "wall.create",
        json!({ "doc": doc, "level_id": level, "points": [[0, 0], [4000, 0]] }),
    )["wall_ids"][0]
        .clone();
    run(
        &mut ws,
        "view.fit",
        json!({ "doc": doc, "view_id": "plan" }),
    );

    let frame = plan_scene(&ws, &doc, "plan", [800, 600]).unwrap();
    let on = frame.to_screen([2000.0, 0.0]);
    let off = frame.to_screen([2000.0, 1500.0]);
    assert_eq!(json!(pick_scene(&frame, on)), wall);
    assert_eq!(pick_scene(&frame, off), None);
}
