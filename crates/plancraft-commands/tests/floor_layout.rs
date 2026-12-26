//! S04.5 : calepinage des sols (pose, motifs, quantités, réemploi des chutes, métrés).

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
    room: String,
}

impl T {
    /// Pièce de 3000 × 2000 mm (faces intérieures sur les axes).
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
        let mut t = Self {
            reg,
            ws,
            doc,
            room: String::new(),
        };
        t.ok(
            "wall.create",
            json!({"level_id": level, "points": [[0, 0], [3000, 0], [3000, 2000], [0, 2000]],
                   "closed": true, "thickness": 200, "height": 2500, "alignment": "left"}),
        );
        let room = &t.ws.docs[&t.doc].project.levels[0].rooms[0];
        let area = plancraft_geom::rooms::region_area(&room.polygon);
        assert!((area - 6.0e6).abs() < 1.0, "pièce de 6 m² : {area}");
        t.room = room.id.to_string();
        t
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

    fn set(&mut self, extra: Value) -> Result<Value, CommandError> {
        let mut input = json!({"room_id": self.room, "material_id": "tile",
                               "tile": {"w": 600, "h": 600}, "joint": 0,
                               "origin": [0, 0]});
        for (k, v) in extra.as_object().unwrap() {
            input[k] = v.clone();
        }
        self.run("floor.layout.set", input)
    }

    fn report(&mut self) -> Value {
        let room = self.room.clone();
        let out = self.ok("floor.layout.report", json!({"room_id": room}));
        assert_eq!(out["rooms"].as_array().unwrap().len(), 1, "{out}");
        out["rooms"][0].clone()
    }
}

#[test]
fn req01_req05_entiers_coupes_et_chutes() {
    let mut t = T::new();
    let id = t.set(json!({})).unwrap()["layout_id"].clone();
    let r = t.report();
    assert_eq!(r["layout_id"], id);
    assert_eq!(r["full"], 15, "{r}");
    assert_eq!(r["cut"], 5, "{r}");
    assert_eq!(r["order_count"], 20);
    assert!((r["order_mm2"].as_f64().unwrap() - 20.0 * 360_000.0).abs() < 1e-6);
    assert!((r["laid_mm2"].as_f64().unwrap() - 6.0e6).abs() < 1.0);
    // Chutes : 5 coupes de 600 × 200 dans des carreaux de 600 × 600.
    assert!((r["waste_mm2"].as_f64().unwrap() - 5.0 * 600.0 * 400.0).abs() < 1.0);
    assert_eq!(r["small_cuts"].as_array().unwrap().len(), 0);
}

#[test]
fn req02_req03_motifs_et_angle() {
    let mut t = T::new();
    for (pattern, extra) in [
        ("straight", json!({})),
        ("offset", json!({"offset_ratio": 0.5})),
        ("diagonal", json!({})),
        ("herringbone", json!({"tile": {"w": 600, "h": 150}})),
        ("straight", json!({"angle_deg": 30})),
    ] {
        let mut input = extra.clone();
        input["pattern"] = json!(pattern);
        t.set(input).unwrap();
        let r = t.report();
        assert!(
            (r["laid_mm2"].as_f64().unwrap() - 6.0e6).abs() < 1.0,
            "{pattern} {extra} : {r}"
        );
    }
    // Pose décalée : les rangées 2 et 4 commencent à mi-carreau (coupes aux deux bouts) :
    // 5 + 4 + 5 entiers, 2 + 6 coupes.
    t.set(json!({"pattern": "offset"})).unwrap();
    let r = t.report();
    assert_eq!(r["full"], 14, "{r}");
    assert_eq!(r["cut"], 8, "{r}");
    // Origine absente : un carreau centré sur la pièce.
    let room = t.room.clone();
    t.ok(
        "floor.layout.set",
        json!({"room_id": room, "material_id": "tile", "tile": {"w": 600, "h": 600}}),
    );
    let r = t.report();
    // 3000 = 5 × 600 ; 2000 = 100 + 3 × 600 + 100 : bandes de 100 mm en haut et en bas.
    assert_eq!(r["full"], 15, "{r}");
    assert_eq!(r["cut"], 10, "{r}");
}

#[test]
fn req06_reemploi_des_chutes() {
    let mut t = T::new();
    t.set(json!({"reuse_offcuts": true})).unwrap();
    let r = t.report();
    // Une chute de 600 × 400 sert la coupe suivante, puis son reste de 600 × 200.
    assert_eq!(r["reused"], 3, "{r}");
    assert_eq!(r["order_count"], 17, "{r}");
    assert!((r["waste_mm2"].as_f64().unwrap() - (17.0 * 360_000.0 - 6.0e6)).abs() < 1.0);
}

#[test]
fn req07_metres_en_m2_et_elements() {
    let mut t = T::new();
    let id = t.set(json!({})).unwrap()["layout_id"].clone();
    let out = t.ok("takeoff.compute", json!({}));
    let lines: Vec<&Value> = out["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["category"] == "floor_layout")
        .collect();
    assert_eq!(lines.len(), 2, "{out}");
    let m2 = lines.iter().find(|l| l["unit"] == "m2").unwrap();
    let u = lines.iter().find(|l| l["unit"] == "u").unwrap();
    assert!(
        (m2["quantity"].as_f64().unwrap() - 7.2).abs() < 1e-6,
        "{m2}"
    );
    assert_eq!(u["quantity"].as_f64().unwrap(), 20.0);
    assert_eq!(m2["material_id"], "tile");
    assert_eq!(m2["room_id"].as_str().unwrap(), t.room);
    assert_eq!(m2["object_ids"][0], id);
}

#[test]
fn req08_petites_coupes_signalees() {
    let mut t = T::new();
    // Origine à 30 mm du bord : une bande de 30 mm le long du mur de gauche.
    t.set(json!({"origin": [30, 0]})).unwrap();
    let r = t.report();
    let small = r["small_cuts"].as_array().unwrap();
    assert_eq!(small.len(), 4, "{r}");
    for s in small {
        assert!((s["width"].as_f64().unwrap() - 30.0).abs() < 1e-6, "{s}");
    }
    t.set(json!({"origin": [30, 0], "min_cut": 20})).unwrap();
    assert!(t.report()["small_cuts"].as_array().unwrap().is_empty());
}

#[test]
fn req09_format_invalide() {
    let mut t = T::new();
    for extra in [
        json!({"tile": {"w": 0, "h": 600}}),
        json!({"tile": {"w": 600, "h": -1}}),
        json!({"joint": -2}),
        json!({"pattern": "offset", "offset_ratio": 1.5}),
    ] {
        let e = t.set(extra.clone()).unwrap_err();
        assert_eq!(e.code, "invalid_format", "{extra}");
    }
    let room = t.room.clone();
    let out = t.ok("floor.layout.report", json!({"room_id": room}));
    assert!(out["rooms"].as_array().unwrap().is_empty());
}

#[test]
fn annulation_et_effacement() {
    let mut t = T::new();
    t.set(json!({})).unwrap();
    t.set(json!({"tile": {"w": 300, "h": 300}})).unwrap();
    assert_eq!(t.report()["full"], 60);
    t.ok("history.undo", json!({}));
    assert_eq!(t.report()["full"], 15);
    let room = t.room.clone();
    t.ok("floor.layout.clear", json!({"room_id": room}));
    let out = t.ok("floor.layout.report", json!({}));
    assert!(out["rooms"].as_array().unwrap().is_empty());
    let e = t
        .run("floor.layout.clear", json!({"room_id": room}))
        .unwrap_err();
    assert_eq!(e.code, "layout_not_found");
    t.ok("history.undo", json!({}));
    assert_eq!(t.report()["full"], 15);
    t.ok("history.undo", json!({}));
    t.ok("history.undo", json!({}));
    let out = t.ok("floor.layout.report", json!({}));
    assert!(out["rooms"].as_array().unwrap().is_empty());
}
