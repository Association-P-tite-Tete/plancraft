//! S05.7 : surface de plancher et emprise au sol (`planning_area.report`).
//!
//! Maison existante de 10 × 8 m hors tout, murs de 300 mm.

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

const M2: f64 = 1_000_000.0;

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    doc: String,
    level: String,
}

impl T {
    /// Maison existante 10 × 8 m hors tout.
    fn house() -> Self {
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
            level,
        };
        let walls = t.walls(
            json!([[150, 150], [9850, 150], [9850, 7850], [150, 7850]]),
            true,
            300,
        );
        t.ok(
            "phase.set",
            json!({"object_ids": walls, "created": "existing"}),
        );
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

    fn walls(&mut self, points: Value, closed: bool, thickness: u32) -> Value {
        let l = self.level.clone();
        self.ok(
            "wall.create",
            json!({"level_id": l, "points": points, "closed": closed, "thickness": thickness}),
        )["wall_ids"]
            .clone()
    }

    fn report(&mut self) -> Value {
        self.ok("planning_area.report", json!({}))
    }

    fn rooms(&mut self) -> Vec<Value> {
        self.ok("room.list", json!({}))["rooms"]
            .as_array()
            .unwrap()
            .clone()
    }
}

fn close(v: &Value, expected: f64) -> bool {
    (v.as_f64().unwrap() - expected).abs() < 1.0
}

#[test]
fn req01_req03_surface_au_nu_interieur_et_emprise() {
    let mut t = T::house();
    let r = t.report();
    assert_eq!(
        r["rule_ids"],
        json!(["fr.surface.floor_area", "fr.surface.footprint"])
    );
    let f = &r["floor_area"];
    assert!(close(&f["existing"], 9400.0 * 7400.0), "{f}");
    assert!(close(&f["total"], 9400.0 * 7400.0));
    assert!(close(&f["created"], 0.0) && close(&f["removed"], 0.0));
    assert!(
        close(&r["footprint"]["existing"], 80.0 * M2),
        "{}",
        r["footprint"]
    );
    assert!(close(&r["footprint"]["total"], 80.0 * M2));
    assert_eq!(r["deductions"], json!([]));
}

#[test]
fn req01_les_cloisons_ne_sont_pas_deduites() {
    let mut t = T::house();
    let c = t.walls(json!([[5000, 150], [5000, 7850]]), false, 100);
    t.ok("phase.set", json!({"object_ids": c, "created": "existing"}));
    let r = t.report();
    assert!(close(&r["floor_area"]["existing"], 9400.0 * 7400.0));
}

#[test]
fn req02_req06_tremie_d_escalier_deduite_avec_motif() {
    let mut t = T::house();
    let l = t.level.clone();
    let o = t.ok(
        "slab_opening.create",
        json!({"level_id": l, "polygon": [[1000, 1000], [2000, 1000], [2000, 4000], [1000, 4000]], "usage": "stairs"}),
    )["opening_id"]
        .clone();
    t.ok(
        "phase.set",
        json!({"object_ids": [o], "created": "existing"}),
    );
    let r = t.report();
    assert!(
        close(&r["floor_area"]["total"], 66.56 * M2),
        "{}",
        r["floor_area"]
    );
    let d: Vec<&Value> = r["deductions"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| d["state"] == "projected")
        .collect();
    assert_eq!(d.len(), 1);
    assert_eq!(d[0]["reason_key"], "reason.stair_voids");
    assert_eq!(d[0]["category"], "stair_and_lift_voids");
    assert_eq!(d[0]["level_id"], l.as_str());
    assert!(close(&d[0]["area_mm2"], 3.0 * M2));
}

#[test]
fn req02_hauteur_sous_le_seuil_comprise() {
    let mut t = T::house();
    // Étage de 1 800 mm : seuil compris dans la règle, tout est déduit.
    let l = t.level.clone();
    t.ok(
        "level.update",
        json!({"level_id": l, "storey_height": 1800}),
    );
    let r = t.report();
    assert!(close(&r["floor_area"]["total"], 0.0), "{}", r["floor_area"]);
    assert!(r["deductions"]
        .as_array()
        .unwrap()
        .iter()
        .any(|d| d["reason_key"] == "reason.height_below_min"));
}

#[test]
fn req04_extension_creee_en_phase_projetee() {
    let mut t = T::house();
    // Extension neuve de 5 × 4 m au nu intérieur, murs de 200 mm.
    t.walls(
        json!([[11900, -100], [17100, -100], [17100, 4100], [11900, 4100]]),
        true,
        200,
    );
    let r = t.report();
    let f = &r["floor_area"];
    assert!(close(&f["existing"], 69.56 * M2), "{f}");
    assert!(close(&f["created"], 20.0 * M2), "{f}");
    assert!(close(&f["removed"], 0.0));
    assert!(close(&f["total"], 89.56 * M2));
    let e = &r["footprint"];
    assert!(close(&e["created"], 5400.0 * 4400.0), "{e}");
    assert!(close(&e["total"], 80.0 * M2 + 5400.0 * 4400.0));
}

#[test]
fn req04_surface_supprimee_par_demolition() {
    let mut t = T::house();
    let annexe = t.walls(
        json!([[11900, -100], [17100, -100], [17100, 4100], [11900, 4100]]),
        true,
        200,
    );
    t.ok(
        "phase.set",
        json!({"object_ids": annexe, "created": "existing"}),
    );
    t.ok("phase.demolish", json!({"object_ids": annexe}));
    let r = t.report();
    let f = &r["floor_area"];
    assert!(close(&f["existing"], 89.56 * M2), "{f}");
    assert!(close(&f["removed"], 20.0 * M2));
    assert!(close(&f["total"], 69.56 * M2));
}

#[test]
fn req05_ventilation_par_usage_et_stationnement() {
    let mut t = T::house();
    let c = t.walls(json!([[5000, 150], [5000, 7850]]), false, 100);
    t.ok("phase.set", json!({"object_ids": c, "created": "existing"}));
    let rooms = t.rooms();
    let id = |west: bool| {
        rooms
            .iter()
            .find(|r| (r["polygon"][0][0][0].as_f64().unwrap() < 4000.0) == west)
            .unwrap()["room_id"]
            .clone()
    };
    let (sejour, garage) = (id(true), id(false));
    t.ok("room.update", json!({"room_id": sejour, "usage": "living"}));
    t.ok("room.update", json!({"room_id": garage, "usage": "garage"}));
    let r = t.report();
    let by_use = r["by_use"].as_array().unwrap();
    let living = by_use.iter().find(|u| u["usage"] == "living").unwrap();
    // Séjour : de la face intérieure ouest (300) à la cloison (4 950).
    assert!(
        close(&living["floor_area_mm2"], 4650.0 * 7400.0),
        "{living}"
    );
    // Le garage est déduit (stationnement) ; la cloison compte sans usage.
    assert!(by_use.iter().all(|u| u["usage"] != "garage"));
    let none = by_use.iter().find(|u| u.get("usage").is_none()).unwrap();
    assert!(close(&none["floor_area_mm2"], 100.0 * 7400.0));
    assert!(r["deductions"]
        .as_array()
        .unwrap()
        .iter()
        .any(|d| d["reason_key"] == "reason.parking" && d["category"] == "parking"));
}

#[test]
fn req07_regle_non_verifiee() {
    let mut t = T::house();
    let r = t.report();
    // L'emprise au sol (R*420-1) n'est pas encore vérifiée.
    assert!(r["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w["code"] == "rule_unverified" && w["rule_id"] == "fr.surface.footprint"));
    assert!(!r["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w["rule_id"] == "fr.surface.floor_area"));
}
