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

/// #567 : au-dessus du haut du mur, le pignon de la toiture et le mur attaché gardent les couches
/// du mur et la finition de chaque face.
#[test]
fn t567_pignon_et_mur_eleve_gardent_matiere_et_finition() {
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
        reg.execute(name, input, ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output
    };
    let ty = run(
        &mut ws,
        "walltype.create",
        json!({"name": "Isolé", "layers": [
            {"material_id": "brick", "thickness": 200, "function": "structure", "load_bearing": true},
            {"material_id": "mineral_wool", "thickness": 100, "function": "insulation", "load_bearing": false}]}),
    )["walltype_id"]
        .clone();
    let walls = run(
        &mut ws,
        "wall.create",
        json!({"level_id": level, "points": [[0, 0], [10000, 0], [10000, 8000], [0, 8000]],
               "closed": true, "thickness": 300, "height": 2500}),
    )["wall_ids"]
        .clone();
    let inner = run(
        &mut ws,
        "wall.create",
        json!({"level_id": level, "points": [[5000, 300], [5000, 7700]], "thickness": 300, "height": 2500}),
    )["wall_ids"][0]
        .clone();
    let mut all = walls.as_array().unwrap().clone();
    all.push(inner.clone());
    run(
        &mut ws,
        "wall.set_type",
        json!({"wall_ids": all, "walltype_id": ty}),
    );
    run(
        &mut ws,
        "roof.generate",
        json!({"level_id": level, "shape": "gable", "pitch_deg": 45, "ridge_direction_deg": 0,
               "eave_overhang": 0, "verge_overhang": 0, "thickness": 250, "base_height": 2500}),
    );
    run(&mut ws, "wall.attach_to_roof", json!({"wall_ids": [inner]}));
    for w in [&walls[1], &inner] {
        run(
            &mut ws,
            "material.apply",
            json!({"material_id": "tile", "target": {"kind": "face", "id": w, "face": "right"}}),
        );
    }
    let s = scene_3d(&ws.docs[&doc].project, &View3d::default());
    for w in [&walls[1], &inner] {
        let id: ProjectId = serde_json::from_value(w.clone()).unwrap();
        // Morceaux entièrement au-dessus du haut du mur.
        let above: Vec<_> = s
            .parts
            .iter()
            .filter(|q| q.object_id == id && !q.positions.is_empty())
            .filter(|q| q.positions.iter().all(|v| v[2] >= 2500.0 - 1e-6))
            .collect();
        for m in ["brick", "mineral_wool"] {
            assert!(
                above
                    .iter()
                    .any(|q| q.category == "wall" && q.material.as_deref() == Some(m)),
                "{m}"
            );
        }
        assert!(above
            .iter()
            .filter(|q| q.category == "wall")
            .all(|q| q.material.is_some()));
        let film: Vec<_> = above.iter().filter(|q| q.category == "finish").collect();
        assert!(!film.is_empty() && film.iter().all(|q| q.face == Some("right")));
        assert!(film.iter().all(|q| q.rgba.is_some() && q.texture.is_some()));
    }
}
