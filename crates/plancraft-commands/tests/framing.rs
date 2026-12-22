//! Tests de la story S15.2 : charpente (tableau « Vérification »).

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
    /// Maison 10 × 8 m (faces extérieures), toiture deux pans à 35° sans débord.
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
            json!({"level_id": l0, "points": [[100, 100], [9900, 100], [9900, 7900], [100, 7900]], "closed": true, "thickness": 200, "height": 2500}),
        );
        t.roof = t.run(
            "roof.generate",
            json!({"level_id": l0, "shape": "gable", "pitch_deg": 35, "eave_overhang": 0, "verge_overhang": 0}),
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
    fn generate(&mut self, extra: Value) -> Value {
        let mut input = json!({"roof_id": self.roof, "system": "traditional", "spacing_mm": 600});
        for (k, v) in extra.as_object().unwrap() {
            input[k] = v.clone();
        }
        self.run("framing.generate", input)
    }
    fn qty(&mut self, kind: &str) -> u64 {
        self.run("framing.bom", json!({}))["members"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|l| l["type"] == kind)
            .map(|l| l["qty"].as_u64().unwrap())
            .sum()
    }
}

/// REQ-01, REQ-02, REQ-07 : pièces créées, 18 chevrons par pan, avertissement de sections non
/// dimensionnées ; annulation.
#[test]
fn req01_req02_generation() {
    let mut t = T::new();
    let out = t.generate(json!({}));
    assert!(out["members"].as_u64().unwrap() > 36);
    assert_eq!(out["warnings"], json!(["framing_not_sized"]));
    assert_eq!(t.qty("rafter"), 36);
    assert_eq!(t.qty("wall_plate"), 2);
    assert_eq!(t.qty("ridge"), 1);
    let listed = t.run("roof.list", json!({}))["roofs"][0]["computed"]["framing"].clone();
    assert_eq!(listed["framing_id"], out["framing_id"]);
    assert_eq!(listed["warnings"], json!(["framing_not_sized"]));
    t.run("history.undo", json!({}));
    assert_eq!(t.run("framing.bom", json!({}))["members"], json!([]));
}

/// REQ-03 : fermettes en W à 600.
#[test]
fn req03_fermettes() {
    let mut t = T::new();
    t.generate(json!({"system": "trusses"}));
    assert_eq!(t.qty("bottom_chord"), 18);
    assert_eq!(t.qty("web"), 72);
    assert_eq!(t.qty("rafter"), 0);
}

/// REQ-04 : chevrons 63 × 175 ; modification de section et d'entraxe ; section invalide refusée.
#[test]
fn req04_sections() {
    let mut t = T::new();
    let id = t.generate(json!({"sections": {"rafter": {"w_mm": 63, "h_mm": 175}}}))["framing_id"]
        .clone();
    let bom = t.run("framing.bom", json!({"framing_id": id}));
    let rafter = bom["members"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["type"] == "rafter")
        .unwrap()
        .clone();
    assert_eq!(rafter["section"], "63x175");
    assert_eq!(rafter["label"], "Chevron");
    t.run(
        "framing.update",
        json!({"framing_id": id, "spacing_mm": 400, "sections": {"rafter": {"w_mm": 50, "h_mm": 150}}}),
    );
    let bom = t.run("framing.bom", json!({"framing_id": id}));
    assert!(bom["members"]
        .as_array()
        .unwrap()
        .iter()
        .any(|l| l["section"] == "50x150"));
    assert_eq!(t.qty("rafter"), 2 * 26, "10 000 − 50 / 400 → 25 + 1");
    let e = t
        .exec(
            "framing.update",
            json!({"framing_id": id, "sections": {"rafter": {"w_mm": 0, "h_mm": 150}}}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    let e = t
        .exec(
            "framing.update",
            json!({"framing_id": id, "spacing_mm": 50}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

/// REQ-05 : nomenclature par type, section et longueur ; volume = somme des lignes.
#[test]
fn req05_nomenclature() {
    let mut t = T::new();
    t.generate(json!({}));
    let bom = t.run("framing.bom", json!({}));
    let lines = bom["members"].as_array().unwrap();
    let sum: f64 = lines
        .iter()
        .map(|l| l["volume_mm3"].as_f64().unwrap())
        .sum();
    assert!((sum - bom["volume_mm3"].as_f64().unwrap()).abs() < 1e-3);
    for l in lines {
        let v = l["w_mm"].as_f64().unwrap()
            * l["h_mm"].as_f64().unwrap()
            * l["length_mm"].as_f64().unwrap()
            * l["qty"].as_f64().unwrap();
        assert!((v - l["volume_mm3"].as_f64().unwrap()).abs() < 1e-3);
    }
    // Chevrons : une seule ligne (même longueur), 36 pièces de 4 883 mm.
    let rafters: Vec<&Value> = lines.iter().filter(|l| l["type"] == "rafter").collect();
    assert_eq!(rafters.len(), 1);
    assert_eq!(rafters[0]["length_mm"], 4883.0);
    assert_eq!(bom["warnings"], json!(["framing_not_sized"]));
}

/// REQ-06 : fenêtre de toit : chevêtres et chevrons coupés.
#[test]
fn req06_fenetre_de_toit() {
    let mut t = T::new();
    t.generate(json!({}));
    let roof = t.roof.clone();
    t.run(
        "roof_window.place",
        json!({"roof_id": roof, "plane_id": 0, "position": [5000, 2000], "width_mm": 780, "height_mm": 980}),
    );
    assert_eq!(t.qty("trimmer"), 2);
    assert!(t.qty("rafter") > 36);
}

/// Erreurs : toiture ou charpente inconnue ; suppression et annulation.
#[test]
fn erreurs_et_suppression() {
    let mut t = T::new();
    let e = t
        .exec(
            "framing.generate",
            json!({"roof_id": "0190a000-0000-7000-8000-000000000000", "system": "traditional", "spacing_mm": 600}),
        )
        .unwrap_err();
    assert_eq!(e.code, "roof_not_found");
    let id = t.generate(json!({}))["framing_id"].clone();
    t.run("framing.delete", json!({"framing_id": id}));
    let e = t
        .exec("framing.bom", json!({"framing_id": id}))
        .unwrap_err();
    assert_eq!(e.code, "framing_not_found");
    t.run("history.undo", json!({}));
    assert_eq!(t.qty("rafter"), 36);
    // Une nouvelle génération remplace la charpente de la toiture.
    t.generate(json!({"system": "trusses"}));
    assert_eq!(t.qty("rafter"), 0);
}
