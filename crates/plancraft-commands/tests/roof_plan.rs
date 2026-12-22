//! Tests de la story S15.5 : toiture en vue plan, sélection et poignées (tableau « Vérification »,
//! cas des tests d'intégration ; les cas du bureau sont dans `plancraft-desktop`).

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
}

impl T {
    /// Maison de 10 × 8 m (faces extérieures), toiture `shape` à 35°, débords 400 / 200.
    fn new(shape: &str) -> (Self, String) {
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
        let mut t = Self { reg, ws, doc, l0 };
        let l0 = t.l0.clone();
        t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[100, 100], [9900, 100], [9900, 7900], [100, 7900]],
                   "closed": true, "thickness": 200, "height": 2500}),
        );
        let roof = t.run(
            "roof.generate",
            json!({"level_id": l0, "shape": shape, "pitch_deg": 35, "eave_overhang": 400,
                   "verge_overhang": 200, "thickness": 250}),
        )["roof_id"]
            .as_str()
            .unwrap()
            .to_owned();
        (t, roof)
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
    fn handles(&mut self, roof: &str) -> Vec<Value> {
        self.run("roof.handles", json!({ "roof_id": roof }))["handles"]
            .as_array()
            .unwrap()
            .clone()
    }
    fn roof(&mut self) -> Value {
        self.run("roof.list", json!({}))["roofs"][0]["roof"].clone()
    }
}

fn count(h: &[Value], role: &str) -> usize {
    h.iter().filter(|h| h["role"] == role).count()
}

/// REQ-02 : `roof.pick` au centre du pan sud rend la toiture et le pan sud ; hors toiture, rien.
#[test]
fn req02_pick() {
    let (mut t, roof) = T::new("gable");
    let l0 = t.l0.clone();
    let out = t.run(
        "roof.pick",
        json!({ "level_id": l0, "point": [5000, 2000] }),
    );
    assert_eq!(out["roof_id"], roof.as_str());
    let plane = out["plane_index"].as_u64().unwrap();
    // Le pan sud descend vers le sud : sa poignée de pente monte vers le nord (+y).
    let h = t.handles(&roof);
    let slope = h
        .iter()
        .find(|h| h["role"] == "slope" && h["plane_index"] == plane)
        .expect("poignée du pan sud");
    assert!(slope["axis"][1].as_f64().unwrap() > 0.99, "{slope}");
    // Débord d'égout compris (400 mm au sud).
    let edge = t.run(
        "roof.pick",
        json!({ "level_id": l0, "point": [5000, -300] }),
    );
    assert_eq!(edge["plane_index"], plane);
    let none = t.run(
        "roof.pick",
        json!({ "level_id": l0, "point": [5000, -1000] }),
    );
    assert!(none.get("roof_id").is_none(), "{none}");
    let err = t
        .exec(
            "roof.pick",
            json!({ "level_id": "00000000-0000-7000-8000-000000000000", "point": [0, 0] }),
        )
        .unwrap_err();
    assert_eq!(err.code, "level_not_found");
}

/// REQ-05 : toit à quatre pans : 4 pentes, 4 débords, aucun faîtage (croupes) ; toit à deux
/// pans : 2 pentes, 2 égouts, 2 rives et la poignée de faîtage.
#[test]
fn req05_poignees() {
    let (mut t, roof) = T::new("hip");
    let h = t.handles(&roof);
    assert_eq!(count(&h, "slope"), 4, "{h:?}");
    assert_eq!(count(&h, "eave") + count(&h, "verge"), 4);
    assert_eq!(count(&h, "ridge"), 0);
    for x in &h {
        assert_eq!(x["input"]["roof_id"], roof.as_str());
        assert!(x["command"] == "roof.update", "toiture simple : {x}");
    }

    let (mut t, roof) = T::new("gable");
    let h = t.handles(&roof);
    assert_eq!(count(&h, "slope"), 2);
    assert_eq!(count(&h, "eave"), 2);
    assert_eq!(count(&h, "verge"), 2);
    let ridge: Vec<&Value> = h.iter().filter(|h| h["role"] == "ridge").collect();
    assert_eq!(ridge.len(), 1);
    assert_eq!(ridge[0]["kind"], "rotate");
    assert_eq!(ridge[0]["field"], "ridge_direction_deg");
    assert_eq!(ridge[0]["step"], 15.0);
    // Égout sud : poignée au bord du débord, glissée vers l'extérieur (-y).
    let south = h
        .iter()
        .find(|h| h["role"] == "eave" && h["point"][1].as_f64().unwrap() < 0.0)
        .unwrap();
    assert!((south["point"][1].as_f64().unwrap() + 400.0).abs() < 1e-6);
    assert!(south["axis"][1].as_f64().unwrap() < -0.99);
    assert_eq!(south["base"], 400.0);
    let slope = h.iter().find(|h| h["role"] == "slope").unwrap();
    assert_eq!(slope["range_error"], "invalid_slope");
    assert_eq!(slope["range"][1], 75.0);
    assert!((slope["value"].as_f64().unwrap() - 35.0).abs() < 1e-9);

    // Toiture par pans : chaque poignée règle son côté par `roof.plane.update`.
    t.run(
        "roof.plane.update",
        json!({ "roof_id": roof, "plane_id": 0, "slope_deg": 40 }),
    );
    for x in t.handles(&roof) {
        if x["role"] != "ridge" {
            assert_eq!(x["command"], "roof.plane.update", "{x}");
            assert!(x["input"]["plane_id"].is_u64());
        }
    }
    let err = t
        .exec(
            "roof.handles",
            json!({ "roof_id": "00000000-0000-7000-8000-000000000000" }),
        )
        .unwrap_err();
    assert_eq!(err.code, "roof_not_found");
}

/// REQ-09 : l'appel d'une poignée est une seule opération, annulée en une fois.
#[test]
fn req09_une_operation() {
    let (mut t, roof) = T::new("gable");
    let before = t.roof();
    let h = t.handles(&roof);
    let eave = h.iter().find(|h| h["role"] == "eave").unwrap();
    let mut input = eave["input"].clone();
    input[eave["field"].as_str().unwrap()] = json!(640.0);
    t.run(eave["command"].as_str().unwrap(), input);
    assert_eq!(t.roof()["eave_overhang"], 640.0);
    t.run("history.undo", json!({}));
    assert_eq!(t.roof(), before);
}
