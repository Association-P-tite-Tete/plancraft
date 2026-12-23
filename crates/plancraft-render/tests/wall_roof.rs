//! Murs qui suivent la toiture en 3D (S03.10) : façade arasée à la sous-face, refend élevé
//! jusqu'au rampant.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::view3d::View3d;
use plancraft_commands::{Env, Workspace};
use plancraft_model::ProjectId;
use plancraft_render::command::registry;
use plancraft_render::model3d::scene_3d;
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

#[test]
fn facade_arasee_et_refend_eleve() {
    let reg = registry();
    let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
    let doc = reg
        .execute("project.new", json!({"name": "Combles"}), &mut ws)
        .unwrap()
        .output["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let level = ws.docs[&doc].project.levels[0].id.to_string();
    let run = |ws: &mut Workspace, name: &str, mut input: Value| {
        input["doc"] = doc.clone().into();
        reg.execute(name, input, ws).unwrap().output
    };
    let walls = run(
        &mut ws,
        "wall.create",
        json!({"level_id": level, "points": [[100, 100], [9900, 100], [9900, 7900], [100, 7900]],
               "closed": true, "thickness": 200, "height": 2500}),
    )["wall_ids"]
        .clone();
    run(
        &mut ws,
        "roof.generate",
        json!({"level_id": level, "shape": "gable", "pitch_deg": 45, "ridge_direction_deg": 0,
               "eave_overhang": 0, "verge_overhang": 0, "thickness": 250, "base_height": 2500}),
    );
    // Refend sous le faîtage, en travers (x = 5000).
    let inner = run(
        &mut ws,
        "wall.create",
        json!({"level_id": level, "points": [[5000, 200], [5000, 7800]], "thickness": 100,
               "height": 2500}),
    )["wall_ids"][0]
        .clone();
    let south = walls[0].clone();
    run(
        &mut ws,
        "wall.update",
        json!({"wall_id": south, "height": 3000}),
    );
    run(
        &mut ws,
        "wall.attach_to_roof",
        json!({"wall_ids": [south, inner]}),
    );
    let s = scene_3d(&ws.docs[&doc].project, &View3d::default());
    let id = |v: &Value| -> ProjectId { serde_json::from_value(v.clone()).unwrap() };
    let top = |o: ProjectId| {
        s.parts
            .iter()
            .filter(|q| q.object_id == o && q.category == "wall")
            .flat_map(|q| q.positions.iter().map(|v| v[2]))
            .fold(f64::MIN, f64::max)
    };
    // Façade : 3000 arasés à la sous-face (2600 sur l'axe, au plus 2700 sur la face intérieure).
    let t = top(id(&south));
    assert!(t <= 2700.0 + 1e-6 && t > 2500.0, "{t}");
    // Refend : monte jusqu'au rampant sous le faîtage (6500 sur l'axe du faîtage).
    let t = top(id(&inner));
    assert!((t - 6500.0).abs() < 60.0, "{t}");
}
