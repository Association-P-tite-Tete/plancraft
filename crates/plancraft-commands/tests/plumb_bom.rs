//! Tests de la story S09.3 : nomenclature plomberie (tableau « Vérification »).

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
    /// Projet vide ; avec `room`, une pièce intérieure 3000 × 2500 (faces en x = 0, x = 3000,
    /// y = 0, y = 2500).
    fn new(room: bool) -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg
            .execute("project.new", json!({"name": "Salle d'eau"}), &mut ws)
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let l0 = ws.docs[&doc].project.levels[0].id.to_string();
        let mut t = Self { reg, ws, doc, l0 };
        if room {
            let l0 = t.l0.clone();
            t.run(
                "wall.create",
                json!({"level_id": l0, "points": [[-100, -100], [3100, -100], [3100, 2600], [-100, 2600]], "closed": true, "thickness": 200}),
            );
        }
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
    fn place(&mut self, kind: &str, point: [f64; 2]) -> Value {
        let l0 = self.l0.clone();
        self.run(
            "plumb.fixture.place",
            json!({"level_id": l0, "kind": kind, "point": point}),
        )["fixture_id"]
            .clone()
    }
    fn pipe(&mut self, network: &str, points: Value, dn: f64, material: &str) -> Value {
        let l0 = self.l0.clone();
        self.run(
            "plumb.pipe.create",
            json!({"level_id": l0, "network": network, "points": points, "diameter_mm": dn, "material": material}),
        )["pipe_id"]
            .clone()
    }
    fn bom(&mut self, input: Value) -> Value {
        self.run("plumb.bom", input)
    }
}

fn fittings(b: &Value, kind: &str) -> u64 {
    b["fittings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["kind"] == kind)
        .map(|f| f["qty"].as_u64().unwrap())
        .sum()
}

/// REQ-01 et REQ-04 : évacuation PVC 100 de 5 m → 5,5 m avec la chute par défaut, 5,0 m à 0 %.
#[test]
fn req01_req04_tubes_et_chute() {
    let mut t = T::new(false);
    t.pipe("waste", json!([[0, 0, 0], [5000, 0, 0]]), 100.0, "PVC");
    t.pipe("cold", json!([[0, 1000, 0], [2000, 1000, 0]]), 16.0, "PER");
    let b = t.bom(json!({}));
    assert_eq!(b["waste_pct"], 10.0);
    let pipes = b["pipes"].as_array().unwrap();
    assert_eq!(pipes.len(), 2);
    let waste = pipes.iter().find(|p| p["network"] == "waste").unwrap();
    assert_eq!(
        waste,
        &json!({"network": "waste", "material": "PVC", "dn": 100.0, "length_mm": 5500.0})
    );
    let b = t.bom(json!({"waste_pct": 0}));
    let waste = b["pipes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["network"] == "waste")
        .unwrap()
        .clone();
    assert_eq!(waste["length_mm"], 5000.0);
    let e = t.exec("plumb.bom", json!({"waste_pct": -5})).unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

/// REQ-02 : tracé en L avec un piquage → 1 coude, 1 té.
#[test]
fn req02_raccords_l_et_piquage() {
    let mut t = T::new(false);
    t.pipe(
        "cold",
        json!([[0, 0, 0], [2000, 0, 0], [2000, 1500, 0]]),
        16.0,
        "PER",
    );
    t.pipe("cold", json!([[1000, 0, 0], [1000, -800, 0]]), 16.0, "PER");
    let b = t.bom(json!({}));
    assert_eq!(fittings(&b, "elbow"), 1);
    assert_eq!(fittings(&b, "tee"), 1);
    assert_eq!(fittings(&b, "reducer"), 0);
    let tee = b["fittings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["kind"] == "tee")
        .unwrap()
        .clone();
    assert_eq!(tee["network"], "cold");
    assert_eq!(tee["dn"], 16.0);
}

/// REQ-02 : réduction entre deux tronçons alignés ; bouts à angle droit → coude ; trois bouts au
/// même point → té ; une pente d'évacuation ne fait pas de coude ; réseaux séparés.
#[test]
fn req02_reductions_noeuds_et_pentes() {
    let mut t = T::new(false);
    t.pipe("cold", json!([[0, 0, 0], [1000, 0, 0]]), 20.0, "PER");
    t.pipe("cold", json!([[1000, 0, 0], [2000, 0, 0]]), 16.0, "PER");
    let b = t.bom(json!({}));
    assert_eq!(fittings(&b, "elbow"), 0);
    assert_eq!(fittings(&b, "reducer"), 1);
    let r = b["fittings"][0].clone();
    assert_eq!(
        (r["dn"].clone(), r["dn_small"].clone()),
        (json!(20.0), json!(16.0))
    );

    let mut t = T::new(false);
    t.pipe("hot", json!([[0, 0, 0], [1000, 0, 0]]), 16.0, "PER");
    t.pipe("hot", json!([[1000, 0, 0], [1000, 1000, 0]]), 16.0, "PER");
    assert_eq!(fittings(&t.bom(json!({})), "elbow"), 1);
    t.pipe("hot", json!([[1000, 0, 0], [1000, -1000, 0]]), 16.0, "PER");
    let b = t.bom(json!({}));
    assert_eq!(fittings(&b, "tee"), 1);
    assert_eq!(fittings(&b, "elbow"), 0);
    // L'eau froide au même point ne se raccorde pas à l'eau chaude.
    t.pipe("cold", json!([[1000, 0, 0], [3000, 0, 0]]), 16.0, "PER");
    assert_eq!(fittings(&t.bom(json!({})), "tee"), 1);

    let mut t = T::new(false);
    t.pipe(
        "waste",
        json!([[0, 0, 0], [1000, 0, -20], [2000, 0, -50]]),
        40.0,
        "PVC",
    );
    let b = t.bom(json!({}));
    assert_eq!(b["fittings"], json!([]));
}

/// REQ-03 : 1 WC, 1 lavabo → 1 u chacun.
#[test]
fn req03_appareils() {
    let mut t = T::new(true);
    t.place("wc", [500.0, 400.0]);
    t.place("washbasin", [2000.0, 300.0]);
    let b = t.bom(json!({}));
    let list = b["fixtures"].as_array().unwrap();
    assert_eq!(list.len(), 2);
    for kind in ["wc", "washbasin"] {
        let f = list.iter().find(|f| f["type"] == kind).unwrap();
        assert_eq!(f["qty"], 1);
        assert!(f.get("group").is_none());
    }
}

/// REQ-05 : `takeoff.compute` donne les lignes du lot plomberie.
#[test]
fn req05_metres() {
    let mut t = T::new(true);
    t.place("wc", [500.0, 400.0]);
    t.pipe(
        "waste",
        json!([[1000, 1000, 0], [2000, 1000, 0], [2000, 2000, 0]]),
        100.0,
        "PVC",
    );
    let out = t.run("takeoff.compute", json!({}));
    let lines = out["lines"].as_array().unwrap();
    let pipe: f64 = lines
        .iter()
        .filter(|l| l["category"] == "plumbing_pipe")
        .map(|l| {
            assert_eq!(l["trade"], "plumbing");
            assert_eq!(l["unit"], "ml");
            assert_eq!(l["kind"], "waste_pvc_100");
            l["quantity"].as_f64().unwrap()
        })
        .sum();
    assert!((pipe - 2.2).abs() < 1e-9, "{pipe}");
    let fit = lines
        .iter()
        .find(|l| l["category"] == "plumbing_fitting")
        .unwrap();
    assert_eq!(fit["kind"], "waste_elbow_100");
    assert_eq!(fit["quantity"], 1.0);
    let fx = lines
        .iter()
        .find(|l| l["category"] == "plumbing_fixture")
        .unwrap();
    assert_eq!(fx["kind"], "wc");
    assert!(fx["room_id"].is_string());
    let totals = out["totals"].as_array().unwrap();
    assert!(totals
        .iter()
        .any(|x| x["category"] == "plumbing_pipe" && x["quantity"] == 2.2));
}

/// REQ-06 : regroupement par pièce (un segment compte dans la pièce de son milieu).
#[test]
fn req06_par_piece() {
    let mut t = T::new(true);
    t.place("wc", [500.0, 400.0]);
    t.pipe(
        "waste",
        json!([[1000, 1000, 0], [2000, 1000, 0], [6000, 1000, 0]]),
        100.0,
        "PVC",
    );
    let room = t.run("room.list", json!({}))["rooms"][0]["room_id"].clone();
    let b = t.bom(json!({"group_by": "room", "waste_pct": 0}));
    let pipes = b["pipes"].as_array().unwrap();
    assert_eq!(pipes.len(), 2);
    let inside = pipes
        .iter()
        .find(|p| p["group"]["room_id"] == room)
        .unwrap();
    assert_eq!(inside["length_mm"], 1000.0);
    let outside = pipes
        .iter()
        .find(|p| p["group"].get("room_id").is_none())
        .unwrap();
    assert_eq!(outside["length_mm"], 4000.0);
    assert_eq!(b["fixtures"][0]["group"]["room_id"], room);
}

/// Lecture seule.
#[test]
fn lecture_seule() {
    let mut t = T::new(true);
    t.pipe("cold", json!([[0, 0, 0], [1000, 0, 0]]), 16.0, "PER");
    let before = t.ws.docs[&t.doc].project.clone();
    t.bom(json!({"group_by": "room"}));
    assert_eq!(t.ws.docs[&t.doc].project, before);
}
