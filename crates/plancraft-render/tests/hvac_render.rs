//! Équipements de chauffage et de ventilation (S19.1/REQ-04) : symbole en plan (emprise et
//! repère de type, catégorie `hvac`), volume en 3D à la hauteur de pose.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::view3d::View3d;
use plancraft_commands::{Env, Workspace};
use plancraft_model::{HvacKind, Project};
use plancraft_render::model3d::scene_3d;
use plancraft_render::plan_scene;
use plancraft_render::scene::Shape;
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

/// Pièce 4000 × 3000 : radiateur sur le mur du bas, VMC au plafond, bouche au plafond, entrée
/// d'air sur le mur du haut, plancher chauffant.
fn logement() -> Project {
    let reg = plancraft_render::command::registry();
    let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
    let run = |name: &str, input: Value, ws: &mut Workspace| {
        reg.execute(name, input, ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output
    };
    let doc = run("project.new", json!({"name": "Logement"}), &mut ws)["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let l0 = ws.docs[&doc].project.levels[0].id;
    let walls = run(
        "wall.create",
        json!({"doc": doc, "level_id": l0, "points": [[-100, -100], [4100, -100], [4100, 3100], [-100, 3100]], "closed": true, "thickness": 200}),
        &mut ws,
    )["wall_ids"]
        .clone();
    for input in [
        json!({"type": "radiator", "host": {"wall_id": walls[0]}, "position": [2000, 0]}),
        json!({"type": "ventilation_unit", "host": {"level_id": l0}, "position": [3000, 2000]}),
        json!({"type": "extract_vent", "host": {"level_id": l0}, "position": [1000, 2000]}),
        json!({"type": "air_inlet", "host": {"wall_id": walls[2]}, "position": [2000, 3000]}),
        json!({"type": "underfloor_heating", "host": {"level_id": l0}, "zone": [[100, 100], [1900, 100], [1900, 1500], [100, 1500]]}),
    ] {
        let mut input = input;
        input["doc"] = json!(doc);
        run("hvac.place", input, &mut ws);
    }
    ws.docs[&doc].project.clone()
}

#[test]
fn s19_1_symboles_et_volumes() {
    let p = logement();
    let scene = plan_scene(&p);
    let s3 = scene_3d(&p, &View3d::default());
    for e in &p.levels[0].hvac {
        let items: Vec<_> = scene.items.iter().filter(|i| i.object_id == e.id).collect();
        // Emprise fermée et repère de type au moins.
        assert!(items.len() >= 2, "{:?}", e.kind);
        assert!(items.iter().all(|i| i.category == "hvac"));
        let Shape::Polyline(outline) = &items[0].shape else {
            panic!("contour attendu");
        };
        assert_eq!(outline.first(), outline.last());
        let parts: Vec<_> = s3.parts.iter().filter(|x| x.object_id == e.id).collect();
        if e.kind == HvacKind::UnderfloorHeating {
            assert!(parts.is_empty(), "plancher chauffant sans volume propre");
            continue;
        }
        assert_eq!(parts.len(), 1);
        let [lo, hi] = parts[0].bbox();
        assert!((lo[2] - e.elevation).abs() < 1e-6, "{:?}", e.kind);
        assert!((hi[2] - lo[2] - e.size[2]).abs() < 1e-6, "{:?}", e.kind);
    }
    // Radiateur adossé à la face intérieure du mur du bas (y = 0), 100 de profondeur.
    let r = p.levels[0]
        .hvac
        .iter()
        .find(|e| e.kind == HvacKind::Radiator)
        .unwrap();
    let [lo, hi] = s3
        .parts
        .iter()
        .find(|x| x.object_id == r.id)
        .unwrap()
        .bbox();
    assert!((lo[1] - 0.0).abs() < 1e-6 && (hi[1] - 100.0).abs() < 1e-6);
    assert!((lo[0] - 1600.0).abs() < 1e-6 && (hi[0] - 2400.0).abs() < 1e-6);
    assert!((lo[2] - 150.0).abs() < 1e-6 && (hi[2] - 750.0).abs() < 1e-6);
}
