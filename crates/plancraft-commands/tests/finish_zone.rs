//! S03.9 : zones de revêtement mural (faïence, crédence, soubassement).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{registry, CommandError, Env, Registry, Workspace};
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

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    doc: String,
    level: String,
}

impl T {
    fn new() -> Self {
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
        Self {
            reg,
            ws,
            doc,
            level,
        }
    }

    fn run(&mut self, name: &str, mut input: Value) -> Result<Value, CommandError> {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }

    fn ok(&mut self, name: &str, input: Value) -> Value {
        self.run(name, input)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
    }

    fn err(&mut self, name: &str, input: Value) -> CommandError {
        match self.run(name, input) {
            Ok(v) => panic!("{name} aurait dû échouer : {v}"),
            Err(e) => e,
        }
    }

    fn walls(&mut self, points: Value) -> Vec<String> {
        let level = self.level.clone();
        self.ok(
            "wall.create",
            json!({"level_id": level, "points": points, "thickness": 200, "height": 2500}),
        )["wall_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect()
    }

    fn zone(&mut self, segments: Value, bottom: f64, top: f64) -> Result<Value, CommandError> {
        self.run(
            "wall.finish_zone.create",
            json!({"segments": segments, "bottom": bottom, "top": top,
                   "material_id": "wall_tile_white"}),
        )
    }

    fn list(&mut self) -> Vec<Value> {
        self.ok("wall.finish_zone.list", json!({}))["zones"]
            .as_array()
            .unwrap()
            .clone()
    }
}

fn m2(v: &Value) -> f64 {
    v.as_f64().unwrap() / 1e6
}

#[test]
fn req01_req02_credence_sur_un_mur() {
    let mut t = T::new();
    let w = t.walls(json!([[0, 0], [3000, 0]]));
    let out = t
        .zone(
            json!([{"wall_id": w[0], "side": "left", "start": 0, "end": 2400}]),
            900.0,
            1500.0,
        )
        .unwrap();
    assert!((m2(&out["area_mm2"]) - 1.44).abs() < 1e-9, "{out}");
    let zones = t.list();
    assert_eq!(zones.len(), 1);
    assert_eq!(zones[0]["zone_id"], out["zone_id"]);
    assert_eq!(zones[0]["material_id"], "wall_tile_white");
    assert_eq!(zones[0]["bottom"], 900.0);
    assert_eq!(zones[0]["top"], 1500.0);
}

#[test]
fn req03_douche_en_angle_sur_deux_murs() {
    let mut t = T::new();
    let w = t.walls(json!([[0, 900], [0, 0], [900, 0]]));
    assert_eq!(w.len(), 2);
    let out = t
        .zone(
            json!([{"wall_id": w[0], "side": "left", "start": 0, "end": 900},
                   {"wall_id": w[1], "side": "left", "start": 0, "end": 900}]),
            0.0,
            2100.0,
        )
        .unwrap();
    assert!((m2(&out["area_mm2"]) - 3.78).abs() < 1e-9, "{out}");

    // Deux murs qui ne se touchent pas.
    let far = t.walls(json!([[5000, 0], [5900, 0]]));
    let e = t.err(
        "wall.finish_zone.create",
        json!({"segments": [{"wall_id": w[0], "side": "left", "start": 0, "end": 900},
                            {"wall_id": far[0], "side": "left", "start": 0, "end": 900}],
               "bottom": 0, "top": 2100, "material_id": "wall_tile_white"}),
    );
    assert_eq!(e.code, "walls_not_contiguous");
}

#[test]
fn req05_ouvertures_deduites_selon_le_seuil() {
    let mut t = T::new();
    let w = t.walls(json!([[0, 0], [4000, 0]]));
    // Fenêtre de 0,5 m² : pas au-delà du seuil de 0,5 m², non déduite.
    t.ok(
        "window.place",
        json!({"wall_id": w[0], "offset": 500, "width": 1000, "height": 500, "sill": 1000,
               "kind": "single"}),
    );
    let z = t
        .zone(
            json!([{"wall_id": w[0], "side": "left", "start": 0, "end": 4000}]),
            0.0,
            2000.0,
        )
        .unwrap();
    assert!((m2(&z["area_mm2"]) - 8.0).abs() < 1e-9, "{z}");
    // Fenêtre de 1,2 m² (1000 × 1200), dont 1000 × 1000 dans la zone : déduite.
    t.ok(
        "window.place",
        json!({"wall_id": w[0], "offset": 2500, "width": 1000, "height": 1200, "sill": 1000,
               "kind": "single"}),
    );
    let zones = t.list();
    assert!((m2(&zones[0]["gross_area_mm2"]) - 8.0).abs() < 1e-9);
    assert!(
        (m2(&zones[0]["area_mm2"]) - 7.0).abs() < 1e-9,
        "{}",
        zones[0]
    );
}

#[test]
fn req06_metre_de_la_zone() {
    let mut t = T::new();
    let w = t.walls(json!([[0, 0], [3000, 0]]));
    let z = t
        .zone(
            json!([{"wall_id": w[0], "side": "left", "start": 0, "end": 2400}]),
            900.0,
            1500.0,
        )
        .unwrap();
    let out = t.ok("takeoff.compute", json!({}));
    let lines: Vec<&Value> = out["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["category"] == "finish_zone")
        .collect();
    assert_eq!(lines.len(), 1, "{out}");
    assert_eq!(lines[0]["material_id"], "wall_tile_white");
    assert_eq!(lines[0]["unit"], "m2");
    assert_eq!(lines[0]["trade"], "finishes");
    assert!((lines[0]["quantity"].as_f64().unwrap() - 1.44).abs() < 1e-6);
    assert_eq!(lines[0]["object_ids"][0], z["zone_id"]);
}

#[test]
fn req07_hors_face_refuse() {
    let mut t = T::new();
    let w = t.walls(json!([[0, 0], [3000, 0]]));
    for (seg, bottom, top) in [
        (
            json!({"wall_id": w[0], "side": "left", "start": 0, "end": 3200}),
            0.0,
            1000.0,
        ),
        (
            json!({"wall_id": w[0], "side": "left", "start": -10, "end": 1000}),
            0.0,
            1000.0,
        ),
        (
            json!({"wall_id": w[0], "side": "left", "start": 0, "end": 1000}),
            0.0,
            2600.0,
        ),
        (
            json!({"wall_id": w[0], "side": "left", "start": 0, "end": 1000}),
            1200.0,
            1000.0,
        ),
    ] {
        let e = t.zone(json!([seg]), bottom, top).unwrap_err();
        assert_eq!(e.code, "zone_out_of_wall", "{seg} {bottom} {top}");
    }
    assert!(t.list().is_empty());
}

#[test]
fn update_delete_et_annulation() {
    let mut t = T::new();
    let w = t.walls(json!([[0, 0], [3000, 0]]));
    let id = t
        .zone(
            json!([{"wall_id": w[0], "side": "right", "start": 0, "end": 2000}]),
            0.0,
            1000.0,
        )
        .unwrap()["zone_id"]
        .clone();
    let out = t.ok(
        "wall.finish_zone.update",
        json!({"zone_id": id, "top": 1500, "material_id": "tile"}),
    );
    assert!((m2(&out["area_mm2"]) - 3.0).abs() < 1e-9);
    assert_eq!(t.list()[0]["material_id"], "tile");
    t.ok("history.undo", json!({}));
    assert_eq!(t.list()[0]["top"], 1000.0);
    assert_eq!(t.list()[0]["material_id"], "wall_tile_white");

    t.ok("wall.finish_zone.delete", json!({"zone_id": id}));
    assert!(t.list().is_empty());
    let e = t.err("wall.finish_zone.delete", json!({"zone_id": id}));
    assert_eq!(e.code, "zone_not_found");
    t.ok("history.undo", json!({}));
    assert_eq!(t.list().len(), 1);
    t.ok("history.undo", json!({}));
    assert!(t.list().is_empty());

    let e = t.err(
        "wall.finish_zone.update",
        json!({"zone_id": "01ARZ3NDEKTSV4RRFFQ69G5FAV"}),
    );
    assert!(["zone_not_found", "invalid_input"].contains(&e.code.as_str()));
}
