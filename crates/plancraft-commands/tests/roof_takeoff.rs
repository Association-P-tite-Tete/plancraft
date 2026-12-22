//! Tests de la story S15.3 : métrés de toiture et de charpente (tableau « Vérification »).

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
    roof: Value,
}

impl T {
    /// Maison 10 × 10 m (faces extérieures), deux pans à 45° sans débord : chaque pan fait
    /// 10 × 5 m en plan.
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
            roof: Value::Null,
        };
        t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[100, 100], [9900, 100], [9900, 9900], [100, 9900]], "closed": true, "thickness": 200, "height": 2500}),
        );
        t.roof = t.run(
            "roof.generate",
            json!({"level_id": l0, "shape": "gable", "pitch_deg": 45, "ridge_direction_deg": 0, "eave_overhang": 0, "verge_overhang": 0}),
        )["roof_id"]
            .clone();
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
    /// Totaux d'une catégorie : (sorte, unité) → quantité.
    fn totals(&mut self, category: &str, rules: Value) -> Vec<(String, String, f64)> {
        let out = self.run(
            "takeoff.compute",
            json!({"categories": [category], "rules": rules}),
        );
        out["totals"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| {
                (
                    t["kind"].as_str().unwrap_or_default().to_owned(),
                    t["unit"].as_str().unwrap().to_owned(),
                    t["quantity"].as_f64().unwrap(),
                )
            })
            .collect()
    }
}

fn get(v: &[(String, String, f64)], kind: &str, unit: &str) -> f64 {
    v.iter()
        .find(|(k, u, _)| k == kind && u == unit)
        .map(|x| x.2)
        .unwrap_or_else(|| panic!("{kind} {unit} absent de {v:?}"))
}

/// REQ-01, REQ-06 : 2 × 70,71 m² de couverture, lot couverture.
#[test]
fn req01_req06_couverture() {
    let mut t = T::new();
    let out = t.run("takeoff.compute", json!({"categories": ["roofing"]}));
    let pans: Vec<&Value> = out["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["kind"] == "pan")
        .collect();
    assert_eq!(pans.len(), 2);
    for l in &pans {
        assert_eq!(l["quantity"], 70.71);
        assert_eq!(l["trade"], "roofing");
        assert_eq!(l["unit"], "m2");
    }
    assert_eq!(get(&t.totals("roofing", json!([])), "pan", "m2"), 141.42);
}

/// REQ-01 : fenêtre de toit 780 × 980 déduite de son pan.
#[test]
fn req01_ouvertures_deduites() {
    let mut t = T::new();
    let roof = t.roof.clone();
    t.run(
        "roof_window.place",
        json!({"roof_id": roof, "plane_id": 0, "position": [5000, 2500], "width_mm": 780, "height_mm": 980}),
    );
    let pan = get(&t.totals("roofing", json!([])), "pan", "m2");
    assert!((pan - (141.42 - 0.78 * 0.98)).abs() < 0.011, "{pan}");
    // Seuil de déduction au-delà de la fenêtre : rien n'est déduit.
    let rules = json!([{"category": "roofing", "deduct_openings_over_m2": 1.0}]);
    assert_eq!(get(&t.totals("roofing", rules), "pan", "m2"), 141.42);
}

/// REQ-02 : faîtage 10 m, égouts 20 m, rives 4 × 7,07 m.
#[test]
fn req02_lineaires() {
    let mut t = T::new();
    let v = t.totals("roofing", json!([]));
    assert_eq!(get(&v, "ridge", "ml"), 10.0);
    assert_eq!(get(&v, "eave", "ml"), 20.0);
    assert_eq!(get(&v, "rake", "ml"), 28.28);
}

/// REQ-03 : gouttières 20 ml ; descentes : une par égout de 10 m (une tous les 12 m), deux tous
/// les 6 m.
#[test]
fn req03_zinguerie() {
    let mut t = T::new();
    let v = t.totals("flashing", json!([]));
    assert_eq!(get(&v, "gutter", "ml"), 20.0);
    assert_eq!(get(&v, "downpipe", "u"), 2.0);
    let v = t.totals(
        "flashing",
        json!([{"category": "flashing", "downpipe_every_m": 6}]),
    );
    assert_eq!(get(&v, "downpipe", "u"), 4.0);
    let e = t
        .exec(
            "takeoff.compute",
            json!({"rules": [{"category": "flashing", "downpipe_every_m": 0}]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

/// REQ-04 : tuile à 10 u/m² : 1 415 tuiles ; sans produit choisi, pas de ligne.
#[test]
fn req04_elements() {
    let mut t = T::new();
    assert!(!t
        .totals("roofing", json!([]))
        .iter()
        .any(|x| x.0 == "element"));
    let v = t.totals(
        "roofing",
        json!([{"category": "roofing", "units_per_m2": 10}]),
    );
    assert_eq!(get(&v, "element", "u"), 1415.0);
}

/// REQ-05, REQ-06 : charpente en ml par section et en m³, lot charpente ; volumes = nomenclature.
#[test]
fn req05_req06_bois() {
    let mut t = T::new();
    let roof = t.roof.clone();
    t.run(
        "framing.generate",
        json!({"roof_id": roof, "system": "traditional", "spacing_mm": 600, "sections": {"rafter": {"w_mm": 63, "h_mm": 175}}}),
    );
    let out = t.run("takeoff.compute", json!({"categories": ["framing"]}));
    let lines = out["lines"].as_array().unwrap();
    assert!(lines.iter().all(|l| l["trade"] == "framing"));
    let v = t.totals("framing", json!([]));
    let rafter_ml = get(&v, "rafter:63x175", "ml");
    let bom = t.run("framing.bom", json!({}));
    let bom_rafter: f64 = bom["members"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["type"] == "rafter")
        .map(|l| l["length_mm"].as_f64().unwrap() * l["qty"].as_f64().unwrap())
        .sum::<f64>()
        / 1000.0;
    assert!(
        (rafter_ml - bom_rafter).abs() < 0.05,
        "{rafter_ml} {bom_rafter}"
    );
    let m3: f64 = v.iter().filter(|x| x.1 == "m3").map(|x| x.2).sum();
    let bom_m3 = bom["volume_mm3"].as_f64().unwrap() / 1e9;
    assert!((m3 - bom_m3).abs() < 0.01, "{m3} {bom_m3}");
}
