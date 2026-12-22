//! Faux aplomb en 3D (S03.7/REQ-04) : la face penche, le pied reste en place.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::view3d::View3d;
use plancraft_commands::{Env, Workspace};
use plancraft_render::command::registry;
use plancraft_render::model3d::scene_3d;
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
fn req04_face_inclinee_en_3d() {
    let reg = registry();
    let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
    let doc = reg
        .execute("project.new", json!({"name": "Fruit"}), &mut ws)
        .unwrap()
        .output["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let level = ws.docs[&doc].project.levels[0].id.to_string();
    let wall = reg
        .execute(
            "wall.create",
            json!({"doc": doc, "level_id": level, "points": [[0, 0], [4000, 0]],
                   "thickness": 500, "height": 2500}),
            &mut ws,
        )
        .unwrap()
        .output["wall_ids"][0]
        .clone();
    reg.execute(
        "wall.update",
        json!({"doc": doc, "wall_id": wall, "batter": {"left": 30, "right": 10}}),
        &mut ws,
    )
    .unwrap();
    let p = &ws.docs[&doc].project;
    let id = p.levels[0].walls[0].id;
    let s = scene_3d(p, &View3d::default());
    let pts: Vec<[f64; 3]> = s
        .parts
        .iter()
        .filter(|q| q.object_id == id && q.category == "wall")
        .flat_map(|q| q.positions.iter().copied())
        .collect();
    assert!(!pts.is_empty());
    let max_y = |z: f64| {
        pts.iter()
            .filter(|q| (q[2] - z).abs() < 1e-6)
            .map(|q| q[1])
            .fold(f64::NEG_INFINITY, f64::max)
    };
    let min_y = |z: f64| {
        pts.iter()
            .filter(|q| (q[2] - z).abs() < 1e-6)
            .map(|q| q[1])
            .fold(f64::INFINITY, f64::min)
    };
    assert!((max_y(0.0) - 250.0).abs() < 1e-6);
    assert!((min_y(0.0) + 250.0).abs() < 1e-6);
    assert!((max_y(2500.0) - 220.0).abs() < 1e-6, "{}", max_y(2500.0));
    assert!((min_y(2500.0) + 240.0).abs() < 1e-6, "{}", min_y(2500.0));
}
