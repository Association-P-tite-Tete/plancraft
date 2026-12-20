//! Tests de la story S04.6 : faux plafonds et coffrages (tableau « Vérification »).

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
    l0: String,
    room: String,
}

impl T {
    /// Pièce de 4 × 3 m (faces intérieures sur le rectangle), niveau de 2700 mm.
    fn new() -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg
            .execute(
                "project.new",
                json!({"name": "Maison", "country": "FR"}),
                &mut ws,
            )
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let l0 = ws.docs[&doc].project.levels[0].id.to_string();
        let mut t = Self {
            reg,
            ws,
            doc,
            l0: l0.clone(),
            room: String::new(),
        };
        t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[0, 0], [4000, 0], [4000, 3000], [0, 3000]],
                   "closed": true, "thickness": 200, "height": 2700, "alignment": "left"}),
        );
        t.room = t.run("room.list", json!({}))["rooms"][0]["room_id"]
            .as_str()
            .unwrap()
            .to_owned();
        t
    }
    fn exec(&mut self, name: &str, mut input: Value) -> Result<Value, CommandError> {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }
    fn run(&mut self, name: &str, input: Value) -> Value {
        self.exec(name, input)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
    }
    fn lines(&mut self, cats: Value) -> Vec<Value> {
        self.run("takeoff.compute", json!({"categories": cats}))["lines"]
            .as_array()
            .unwrap()
            .clone()
    }
    /// Coffrage 200 × 200 sur 3 m contre le mur ouest (face x = 0), dans l'angle sous plafond.
    fn boxing(&mut self) -> Value {
        let l0 = self.l0.clone();
        self.run(
            "boxing.create",
            json!({"level_id": l0, "points": [[0, 3000], [0, 0]],
                   "section": {"width": 200, "height": 200}, "against": "wall"}),
        )
    }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn req01_req02_faux_plafond_hauteur_sous_plafond() {
    let mut t = T::new();
    let room = t.room.clone();
    let out = t.run(
        "dropceiling.create",
        json!({"room_id": room, "height": 2400}),
    );
    let id = out["ceiling_id"].clone();
    let c = &t.run("dropceiling.list", json!({}))["ceilings"][0];
    assert_eq!(c["ceiling_id"], id);
    assert!(close(c["area_m2"].as_f64().unwrap(), 12.0), "{c}");
    assert_eq!(c["structural_height"], 2700.0);
    assert_eq!(c["type_id"], "plasterboard");
    // REQ-02 : hauteur sous plafond 2400 dans la zone couverte.
    let h = t.run(
        "ceiling.height_at",
        json!({"room_id": room, "point": [2000, 1500]}),
    );
    assert_eq!(h["height"], 2400.0);
    // Sous le seuil de 2,50 m, toute la pièce est comptée basse.
    let b = t.run("ceiling.below", json!({"room_id": room, "threshold": 2500}));
    assert!(close(b["area"].as_f64().unwrap(), 12e6), "{b}");
    // Annulation.
    t.run("history.undo", json!({}));
    let h = t.run(
        "ceiling.height_at",
        json!({"room_id": room, "point": [2000, 1500]}),
    );
    assert_eq!(h["height"], 2700.0);
}

#[test]
fn req01_contour_libre_modification_suppression() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    let id = t.run(
        "dropceiling.create",
        json!({"level_id": l0, "points": [[0, 0], [2000, 0], [2000, 1000], [0, 1000]],
               "height": 2500, "type_id": "plasterboard"}),
    )["ceiling_id"]
        .clone();
    let c = &t.run("dropceiling.list", json!({}))["ceilings"][0];
    assert!(close(c["area_m2"].as_f64().unwrap(), 2.0));
    t.run(
        "dropceiling.update",
        json!({"ceiling_id": id, "height": 2300}),
    );
    assert_eq!(
        t.run("dropceiling.list", json!({}))["ceilings"][0]["height"],
        2300.0
    );
    t.run("history.undo", json!({}));
    assert_eq!(
        t.run("dropceiling.list", json!({}))["ceilings"][0]["height"],
        2500.0
    );
    t.run("dropceiling.delete", json!({"ceiling_id": id}));
    assert!(t.run("dropceiling.list", json!({}))["ceilings"]
        .as_array()
        .unwrap()
        .is_empty());
    t.run("history.undo", json!({}));
    assert_eq!(
        t.run("dropceiling.list", json!({}))["ceilings"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let e = t
        .exec("dropceiling.delete", json!({"ceiling_id": l0}))
        .unwrap_err();
    assert_eq!(e.code, "ceiling_not_found");
}

#[test]
fn req03_req04_coffrage_et_retombee() {
    let mut t = T::new();
    let id = t.boxing()["boxing_id"].clone();
    let b = &t.run("boxing.list", json!({}))["boxings"][0];
    assert_eq!(b["boxing_id"], id);
    assert!(close(b["length_m"].as_f64().unwrap(), 3.0));
    assert!(close(b["face_area_m2"].as_f64().unwrap(), 1.2));
    assert_eq!(b["z"], json!([2500.0, 2700.0]));
    // Retombée 300 × 200 sous le plafond, au milieu de la pièce.
    let l0 = t.l0.clone();
    t.run(
        "boxing.create",
        json!({"level_id": l0, "points": [[2000, 0], [2000, 3000]],
               "section": {"width": 200, "height": 300}, "against": "ceiling"}),
    );
    let b = &t.run("boxing.list", json!({}))["boxings"][1];
    assert_eq!(b["z"], json!([2400.0, 2700.0]));
    assert!(close(b["face_area_m2"].as_f64().unwrap(), 3.0 * 0.8));
    // Tracé invalide.
    let e = t
        .exec(
            "boxing.create",
            json!({"level_id": l0, "points": [[0, 0]], "section": {"width": 200, "height": 200},
                   "against": "wall"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_path");
    // Modification, suppression, annulation.
    t.run(
        "boxing.update",
        json!({"boxing_id": id, "section": {"width": 300, "height": 250}}),
    );
    assert_eq!(
        t.run("boxing.list", json!({}))["boxings"][0]["width"],
        300.0
    );
    t.run("history.undo", json!({}));
    assert_eq!(
        t.run("boxing.list", json!({}))["boxings"][0]["width"],
        200.0
    );
    t.run("boxing.delete", json!({"boxing_id": id}));
    assert_eq!(
        t.run("boxing.list", json!({}))["boxings"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    t.run("history.undo", json!({}));
    assert_eq!(
        t.run("boxing.list", json!({}))["boxings"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn req05_plan_tirets_coupe_volume() {
    let mut t = T::new();
    let room = t.room.clone();
    let cid = t.run(
        "dropceiling.create",
        json!({"room_id": room, "height": 2400}),
    )["ceiling_id"]
        .clone();
    let bid = t.boxing()["boxing_id"].clone();
    // Coupe en travers de la pièce : faux plafond 4000 mm de long, coffrage 200 × 200.
    let l0 = t.l0.clone();
    let s = t.run(
        "section.create",
        json!({"level_id": l0, "line": [[-1000, 1500], [5000, 1500]], "look": "left"}),
    );
    let d = t.run("section.drawing", json!({"view_id": s["view_id"]}))["drawing"].clone();
    let cuts = |id: &Value| -> Vec<Value> {
        d["cuts"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|c| &c["object_id"] == id)
            .cloned()
            .collect()
    };
    let c = cuts(&cid);
    assert_eq!(c.len(), 1);
    let poly: Vec<[f64; 2]> = serde_json::from_value(c[0]["polygon"].clone()).unwrap();
    let us: Vec<f64> = poly.iter().map(|q| q[0]).collect();
    let zs: Vec<f64> = poly.iter().map(|q| q[1]).collect();
    let span = |v: &[f64]| {
        v.iter().cloned().fold(f64::NEG_INFINITY, f64::max)
            - v.iter().cloned().fold(f64::INFINITY, f64::min)
    };
    assert!(close(span(&us), 4000.0));
    assert!(close(span(&zs), 50.0));
    assert!(zs.iter().any(|z| close(*z, 2400.0)));
    let b = cuts(&bid);
    assert_eq!(b.len(), 1);
    assert_eq!(b[0]["material_id"], "plasterboard");
    let bp: Vec<[f64; 2]> = serde_json::from_value(b[0]["polygon"].clone()).unwrap();
    let bz: Vec<f64> = bp.iter().map(|q| q[1]).collect();
    assert!(close(span(&bz), 200.0));
}

#[test]
fn req06_metres() {
    let mut t = T::new();
    let room = t.room.clone();
    t.run(
        "dropceiling.create",
        json!({"room_id": room, "height": 2400}),
    );
    t.boxing();
    let lines = t.lines(json!(["drop_ceiling", "boxing", "boxing_face"]));
    let q = |c: &str| -> (f64, String) {
        let l = lines.iter().find(|l| l["category"] == c).unwrap();
        (
            l["quantity"].as_f64().unwrap(),
            l["unit"].as_str().unwrap().to_owned(),
        )
    };
    assert_eq!(q("drop_ceiling"), (12.0, "m2".into()));
    assert_eq!(q("boxing"), (3.0, "ml".into()));
    assert_eq!(q("boxing_face"), (1.2, "m2".into()));
}

#[test]
fn req07_au_dessus_du_porteur() {
    let mut t = T::new();
    let room = t.room.clone();
    let e = t
        .exec(
            "dropceiling.create",
            json!({"room_id": room, "height": 2800}),
        )
        .unwrap_err();
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("above_structural_ceiling", "/height")
    );
    // Épaisseur comprise : 2680 + 50 dépasse 2700.
    let e = t
        .exec(
            "dropceiling.create",
            json!({"room_id": room, "height": 2680}),
        )
        .unwrap_err();
    assert_eq!(e.code, "above_structural_ceiling");
    // Sous un rampant : le porteur le plus bas compte.
    t.run(
        "ceiling.set",
        json!({"room_id": room, "planes": [{"low_line": [[0, 0], [4000, 0]], "low_height": 1800,
               "slope_deg": 30}], "max_height": 2700}),
    );
    let e = t
        .exec(
            "dropceiling.create",
            json!({"room_id": room, "height": 2000}),
        )
        .unwrap_err();
    assert_eq!(e.code, "above_structural_ceiling");
    let id = t.run(
        "dropceiling.create",
        json!({"room_id": room, "height": 1700}),
    )["ceiling_id"]
        .clone();
    let e = t
        .exec(
            "dropceiling.update",
            json!({"ceiling_id": id, "height": 2500}),
        )
        .unwrap_err();
    assert_eq!(e.code, "above_structural_ceiling");
}
