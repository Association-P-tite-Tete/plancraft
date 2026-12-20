//! Charpente (S15.2) en 3D : une poutre par pièce, sous la couverture.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::view3d::View3d;
use plancraft_commands::{Env, Workspace};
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
fn s15_2_charpente_en_3d() {
    let reg = plancraft_render::command::registry();
    let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
    let run = |name: &str, mut input: Value, ws: &mut Workspace, doc: &str| {
        if !doc.is_empty() {
            input["doc"] = doc.into();
        }
        reg.execute(name, input, ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output
    };
    let doc = run("project.new", json!({"name": "Maison"}), &mut ws, "")["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let level = ws.docs[&doc].project.levels[0].id.to_string();
    run(
        "wall.create",
        json!({"level_id": level, "points": [[100, 100], [9900, 100], [9900, 7900], [100, 7900]], "closed": true, "thickness": 200, "height": 2500}),
        &mut ws,
        &doc,
    );
    let roof = run(
        "roof.generate",
        json!({"level_id": level, "shape": "gable", "pitch_deg": 35, "eave_overhang": 400, "verge_overhang": 300}),
        &mut ws,
        &doc,
    )["roof_id"]
        .clone();
    let out = run(
        "framing.generate",
        json!({"roof_id": roof, "system": "traditional", "spacing_mm": 600}),
        &mut ws,
        &doc,
    );
    let s3 = scene_3d(&ws.docs[&doc].project, &View3d::default());
    let framing: Vec<_> = s3
        .parts
        .iter()
        .filter(|p| p.category == "framing")
        .collect();
    assert_eq!(framing.len(), 1);
    assert_eq!(
        framing[0].object_id.to_string(),
        out["framing_id"].as_str().unwrap()
    );
    let roof_part = s3.parts.iter().find(|p| p.category == "roof").unwrap();
    let [flo, fhi] = framing[0].bbox();
    let [rlo, rhi] = roof_part.bbox();
    assert!(fhi[2] < rhi[2], "sous la couverture");
    assert!(flo[0] >= rlo[0] - 1e-6 && fhi[0] <= rhi[0] + 1e-6);
}
