//! Zones de revêtement mural en 3D (S03.9/REQ-04) : pellicule de la couleur du matériau, de la
//! hauteur basse à la haute, devant la face du mur.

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
fn req04_faience_visible_en_3d() {
    let reg = registry();
    let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
    let doc = reg
        .execute("project.new", json!({"name": "Faïence"}), &mut ws)
        .unwrap()
        .output["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let level = ws.docs[&doc].project.levels[0].id.to_string();
    let wall = reg
        .execute(
            "wall.create",
            json!({"doc": doc, "level_id": level, "points": [[0, 0], [3000, 0]],
                   "thickness": 200, "height": 2500}),
            &mut ws,
        )
        .unwrap()
        .output["wall_ids"][0]
        .clone();
    let zone = reg
        .execute(
            "wall.finish_zone.create",
            json!({"doc": doc, "segments": [{"wall_id": wall, "side": "left", "start": 500,
                   "end": 2900}], "bottom": 900, "top": 1500, "material_id": "wall_tile_white"}),
            &mut ws,
        )
        .unwrap()
        .output["zone_id"]
        .clone();
    let p = &ws.docs[&doc].project;
    let id = serde_json::from_value(zone).unwrap();
    let s = scene_3d(p, &View3d::default());
    let part = s
        .parts
        .iter()
        .find(|q| q.object_id == id)
        .expect("pellicule de la zone");
    assert_eq!(part.category, "finish_zone");
    assert_eq!(part.rgba, Some([0xf1, 0xf1, 0xee, 0xff]));
    let [lo, hi] = s.object_bbox(id).unwrap();
    assert!((lo[2] - 900.0).abs() < 1e-6 && (hi[2] - 1500.0).abs() < 1e-6);
    assert!((lo[0] - 500.0).abs() < 1e-6 && (hi[0] - 2900.0).abs() < 1e-6);
    // Devant la face gauche (y > 0), au-delà de la finition du mur.
    assert!(lo[1] > 100.0, "{lo:?}");
}
