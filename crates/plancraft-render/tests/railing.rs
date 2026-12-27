//! Garde-corps en plan et en 3D (S03.8/REQ-02) : poteaux, main courante et barreaux.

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
fn req02_poteaux_main_courante_barreaux_en_3d() {
    let reg = registry();
    let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
    let doc = reg
        .execute("project.new", json!({"name": "Mezzanine"}), &mut ws)
        .unwrap()
        .output["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let level = ws.docs[&doc].project.levels[0].id.to_string();
    let mk = |ws: &mut Workspace, infill: serde_json::Value, y: f64| {
        reg.execute(
            "railing.create",
            json!({"doc": doc, "level_id": level, "points": [[0, y], [3000, y]], "kind": "guard",
                   "height_mm": 1000, "infill": infill}),
            ws,
        )
        .unwrap()
        .output["railing_id"]
            .clone()
    };
    let bars = mk(&mut ws, json!({"type": "balusters", "spacing": 110}), 0.0);
    let panel = mk(&mut ws, json!({"type": "panel"}), 2000.0);
    let p = &ws.docs[&doc].project;
    let s = scene_3d(p, &View3d::default());
    let part = |id: &serde_json::Value| {
        let id: plancraft_model::ProjectId = serde_json::from_value(id.clone()).unwrap();
        s.parts
            .iter()
            .find(|q| q.object_id == id)
            .expect("garde-corps en 3D")
    };
    let b = part(&bars);
    let pn = part(&panel);
    assert_eq!(b.category, "railing");
    let [lo, hi] = b.bbox();
    assert!(
        (hi[2] - 1000.0).abs() < 1e-6 && lo[2].abs() < 1e-6,
        "{lo:?} {hi:?}"
    );
    assert!(lo[0] < 0.0 && hi[0] > 3000.0, "poteaux aux extrémités");
    // 2 poteaux (prismes de 12 triangles), main courante (12), 27 barreaux (12 chacun).
    assert_eq!(b.triangles.len() / 12, 2 + 1 + 27, "{}", b.triangles.len());
    assert_eq!(pn.triangles.len() / 12, 2 + 1 + 1);
}
