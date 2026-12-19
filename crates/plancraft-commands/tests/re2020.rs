//! Tests de la story S19.6 : données pour l'étude RE2020 d'une extension (tableau
//! « Vérification »).
//!
//! Maison existante : intérieur 10 000 × 4 000 (40 m²) en phase existante ; extension accolée à
//! droite en phase neuve, intérieur `w` × 4 000. Seuils lus dans `fr.thermal_new.extension_regime`
//! (S18.13, encore `unverified`) : 50 m² (≤), 80 m² pour une maison, 150 m² et 30 % sinon.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{registry, CommandError, Env, IoError, Registry, Workspace};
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
    fn write_file_atomic(&self, path: &str, bytes: &[u8]) -> Result<(), IoError> {
        std::fs::write(path, bytes).map_err(|e| IoError {
            code: "io_error",
            path: path.to_owned(),
            detail: e.to_string(),
        })
    }
}

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    doc: String,
    l0: String,
}

static N: AtomicU64 = AtomicU64::new(0);

impl T {
    /// Maison existante seule.
    fn house() -> Self {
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
        t.run("project.set_info", json!({"active_phase": "existing"}));
        let l0 = t.l0.clone();
        t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[-100, -100], [10100, -100], [10100, 4100], [-100, 4100]], "closed": true, "thickness": 200}),
        );
        t
    }
    /// Maison et extension neuve d'intérieur `width` × 4 000.
    fn with_extension(width: f64) -> Self {
        let mut t = Self::house();
        t.run("project.set_info", json!({"active_phase": "new"}));
        let l0 = t.l0.clone();
        let x = 10_100.0 + width + 200.0;
        t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[10100, -100], [x, -100], [x, 4100], [10100, 4100]], "thickness": 200}),
        );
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
    fn regime(&mut self, building: &str) -> Value {
        self.run("re2020.applicability", json!({"building": building}))
    }
    fn export(&mut self, format: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "plancraft-s19-6-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("re2020.{format}"));
        self.run(
            "re2020.export",
            json!({"path": path.to_str().unwrap(), "format": format, "locale": "fr"}),
        );
        path
    }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1.0
}

/// REQ-01, REQ-02 : extension de maison de 30 m² → exigences de moyens, seuil de 50 m² lu dans
/// la règle ; 60 m² → régime intermédiaire (seuil 80) ; 90 m² → RE2020 complète.
#[test]
fn req01_req02_regime_selon_le_seuil() {
    let mut t = T::with_extension(7500.0);
    let a = t.regime("house");
    assert!(close(a["created_mm2"].as_f64().unwrap(), 30e6), "{a}");
    assert!(close(a["existing_mm2"].as_f64().unwrap(), 40e6), "{a}");
    assert_eq!(a["regime_key"], "means");
    assert_eq!(a["threshold_mm2"], 50e6);
    assert_eq!(a["rule_id"], "fr.thermal_new.extension_regime");
    assert_eq!(a["raised"], false);
    assert!(a["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w["code"] == "rule_unverified"));
    let mut t = T::with_extension(15_000.0);
    let a = t.regime("house");
    assert_eq!(a["regime_key"], "intermediate");
    assert_eq!(a["threshold_mm2"], 80e6);
    let mut t = T::with_extension(22_500.0);
    assert_eq!(t.regime("house")["regime_key"], "complete");
}

/// REQ-01 au seuil exact : 50 m² pile → exigences de moyens (borne incluse de la fiche
/// d'application) ; hors maison, 60 m² pour 40 m² existants (150 %) → RE2020 complète.
#[test]
fn req01_seuil_exact_et_autre_usage() {
    let mut t = T::with_extension(12_500.0);
    let a = t.regime("house");
    assert!(close(a["created_mm2"].as_f64().unwrap(), 50e6), "{a}");
    assert_eq!(a["regime_key"], "means");
    let mut t = T::with_extension(15_000.0);
    let a = t.regime("other");
    assert_eq!(a["regime_key"], "complete");
    assert_eq!(a["threshold_mm2"], 150e6);
    assert_eq!(a["share"], 1.5);
}

/// REQ-02 : le régime suit la date de dépôt : en 2022, RT 2012 ; avant 2022, hors champ.
#[test]
fn req02_date_de_depot() {
    let mut t = T::with_extension(15_000.0);
    t.run(
        "project.regulatory.set",
        json!({"reference_date": "2022-06-01"}),
    );
    assert_eq!(t.regime("house")["regime_key"], "rt2012");
    t.run(
        "project.regulatory.set",
        json!({"reference_date": "2021-06-01"}),
    );
    let a = t.regime("house");
    assert_eq!(a["regime_key"], "out_of_scope");
    assert!(a.get("rule_id").is_none());
}

/// REQ-03, REQ-04, REQ-05 : l'export ne contient que la partie neuve (murs, menuiseries, pièce)
/// et porte la mention.
#[test]
fn req03_req04_req05_export_partie_neuve() {
    let mut t = T::with_extension(7500.0);
    let path = t.export("json");
    let d: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(d["format"], "plancraft-re2020-export");
    assert!(d["notice"]
        .as_str()
        .unwrap()
        .contains("n'est pas une étude thermique"));
    assert_eq!(d["applicability"]["regime_key"], "means");
    let rooms = d["rooms"].as_array().unwrap();
    assert_eq!(rooms.len(), 1, "{rooms:?}");
    assert!((rooms[0]["area_m2"].as_f64().unwrap() - 30.0).abs() < 0.01);
    let doc = t.doc.clone();
    let p = &t.ws.docs[&doc].project;
    let new_walls: Vec<String> = p.levels[0]
        .walls
        .iter()
        .filter(|w| p.phase_of(w.id).created == plancraft_model::CreatedPhase::New)
        .map(|w| w.id.to_string())
        .collect();
    let elements = d["elements"].as_array().unwrap();
    let walls: Vec<&Value> = elements.iter().filter(|e| e["type"] == "wall").collect();
    assert!(!walls.is_empty());
    for w in &walls {
        assert!(
            new_walls.contains(&w["object_id"].as_str().unwrap().to_owned()),
            "mur existant exporté : {w}"
        );
        assert!(w["orientation"].is_string() && w["area_m2"].as_f64().unwrap() > 0.0);
    }
    assert!(elements
        .iter()
        .all(|e| e["type"] != "wall" || e["adjacent"] == "exterior"));
    let path = t.export("xlsx");
    let bytes = std::fs::read(path).unwrap();
    assert_eq!(&bytes[..2], b"PK");
}

/// REQ-06 : sans partie neuve, `no_new_construction`.
#[test]
fn req06_sans_phase_projetee() {
    let mut t = T::house();
    let e = t.exec("re2020.applicability", json!({})).unwrap_err();
    assert_eq!(e.code, "no_new_construction");
    let e = t
        .exec(
            "re2020.export",
            json!({"path": "/tmp/x.json", "format": "json"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "no_new_construction");
}
