//! Tests de la story S24.5 côté registre : outils du métier Structure, `structure.room_outline`,
//! contrôle d'un escalier proposé sans rien poser.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::structure_ui::stair_preview;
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

fn setup() -> (
    plancraft_commands::Registry<Workspace>,
    Workspace,
    String,
    String,
) {
    let reg = registry();
    let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
    let doc = reg
        .execute("project.new", json!({"name": "Maison"}), &mut ws)
        .unwrap()
        .output["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let l0 = ws.docs[&doc].project.levels[0].id.to_string();
    reg.execute(
        "wall.create",
        json!({"doc": doc, "level_id": l0, "closed": true, "thickness": 200,
               "points": [[0, 0], [4000, 0], [4000, 3000], [0, 3000]]}),
        &mut ws,
    )
    .unwrap();
    (reg, ws, doc, l0)
}

/// REQ-01 (partie livrée) : Plancher et Trémie en `polygon`, Escalier en `segment`.
#[test]
fn req01_gestes_du_metier_structure() {
    let (reg, mut ws, _, _) = setup();
    let out = reg
        .execute(
            "command.list",
            json!({"tools": true, "trade": "structure"}),
            &mut ws,
        )
        .unwrap()
        .output;
    let gesture = |id: &str| -> Value {
        out["tools"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["id"] == id)
            .unwrap()["gesture"]
            .clone()
    };
    assert_eq!(gesture("slab"), "polygon");
    assert_eq!(gesture("shaft"), "polygon");
    assert_eq!(gesture("stair"), "segment");
}

/// REQ-02, REQ-03 : contour de la pièce sous le point ; hors pièce, `structure_no_room`.
#[test]
fn req02_req03_contour_d_une_piece() {
    let (reg, mut ws, doc, l0) = setup();
    let out = reg
        .execute(
            "structure.room_outline",
            json!({"doc": doc, "level_id": l0, "point": [2000, 1500]}),
            &mut ws,
        )
        .unwrap()
        .output;
    let poly = out["polygon"].as_array().unwrap();
    assert_eq!(poly.len(), 4, "{out}");
    // Face intérieure des murs de 200 mm, tracés sur leur axe.
    let xs: Vec<f64> = poly.iter().map(|p| p[0].as_f64().unwrap()).collect();
    assert!(xs.iter().all(|x| *x > 0.0 && *x < 4000.0), "{out}");
    let e = reg
        .execute(
            "structure.room_outline",
            json!({"doc": doc, "level_id": l0, "point": [6000, 1500]}),
            &mut ws,
        )
        .unwrap_err();
    assert_eq!(e.code, "structure_no_room");
}

/// REQ-08 : le contrôle d'un escalier proposé ne pose rien.
#[test]
fn req08_controle_sans_pose() {
    let (reg, mut ws, doc, l0) = setup();
    let up = reg
        .execute(
            "level.create",
            json!({"doc": doc, "name": "R+1", "kind": "storey", "storey_height": 2700,
                   "floor_thickness": 220}),
            &mut ws,
        )
        .unwrap()
        .output["level_id"]
        .clone();
    let before = ws.docs[&doc].project.clone();
    let out = stair_preview(
        &ws,
        &json!({"doc": doc, "from_level_id": l0, "to_level_id": up, "shape": "straight",
                "origin": [0, 0], "direction_deg": 90, "width": 900}),
    )
    .unwrap();
    assert!(out["riser_height"].as_f64().unwrap() > 0.0, "{out}");
    assert!(out["checks"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["id"] == "riser_height"));
    assert_eq!(ws.docs[&doc].project, before);
}
