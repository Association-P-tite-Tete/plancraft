//! Tests de la story S19.4 : contrôle thermique des éléments travaillés (tableau
//! « Vérification »).
//!
//! Maison de référence : rectangle intérieur 5000 × 4000 (murs de 200) coupé par une cloison, à
//! Dijon (21000, zone H1c : colonne H1). Mur type parpaing (R 0,23) + laine 120 mm + plaque 13 :
//! R des couches 3,71 avec λ laine 0,035, au-dessus du minimum de 3,2 (règle S18.11 en vigueur
//! en 2026). Les valeurs viennent des règles de S18.11, encore `unverified`.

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
    /// Murs du tour : bas (face extérieure au sud), droite, haut (au nord), gauche.
    outer: Vec<String>,
}

impl T {
    fn new() -> Self {
        Self::at(Some("21000"))
    }
    fn at(postal: Option<&str>) -> Self {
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
            outer: Vec::new(),
        };
        let walls = t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[-100, -100], [5100, -100], [5100, 4100], [-100, 4100]], "closed": true, "thickness": 200}),
        );
        t.outer = walls["wall_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|w| w.as_str().unwrap().to_owned())
            .collect();
        t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[3000, -100], [3000, 4100]], "thickness": 100}),
        );
        if let Some(code) = postal {
            t.run(
                "project.set_info",
                json!({"site_address": {"postal_code": code, "city": "Ville"}}),
            );
        }
        let ty = t.run(
            "walltype.create",
            json!({"name": "Parpaing isolé", "layers": [
                {"material_id": "concrete_block", "thickness": 200, "function": "structure", "load_bearing": true},
                {"material_id": "mineral_wool", "thickness": 120, "function": "insulation", "load_bearing": false},
                {"material_id": "plasterboard", "thickness": 13, "function": "finish", "load_bearing": false}
            ]}),
        )["walltype_id"]
            .as_str()
            .unwrap()
            .to_owned();
        let outer = t.outer.clone();
        t.run(
            "wall.set_type",
            json!({"wall_ids": outer, "walltype_id": ty}),
        );
        for (m, v) in [
            ("concrete_block", json!({"r_m2k_w": 0.23})),
            ("mineral_wool", json!({"lambda_w_mk": 0.035})),
            ("plasterboard", json!({"lambda_w_mk": 0.25})),
        ] {
            let mut input = v;
            input["material_id"] = json!(m);
            t.run("material.set_thermal", input);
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
    fn check(&mut self) -> Value {
        self.run("thermal.check", json!({}))
    }
    fn findings(&mut self) -> Vec<Value> {
        self.check()["findings"].as_array().unwrap().clone()
    }
    /// Laine moins performante : R des couches 0,23 + 0,12 / λ + 0,052.
    fn wool(&mut self, lambda: f64) {
        self.run(
            "material.set_thermal",
            json!({"material_id": "mineral_wool", "lambda_w_mk": lambda}),
        );
    }
    fn window(&mut self, wall: usize, extra: Value) -> String {
        let w = self.outer[wall].clone();
        let mut input =
            json!({"wall_id": w, "offset": 1000, "width": 1200, "height": 1350, "kind": "double"});
        for (k, v) in extra.as_object().unwrap() {
            input[k] = v.clone();
        }
        self.run("window.place", input)["opening_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }
}

/// REQ-01 et REQ-03 : maison de référence à Dijon → zone H1c, colonne H1, aucune paroi sous le
/// minimum ; règles citées.
#[test]
fn req01_req03_rapport_et_zone() {
    let mut t = T::new();
    let out = t.check();
    assert_eq!(out["department"], "21");
    assert_eq!(out["zone"], "H1c");
    assert_eq!(out["column"], "h1");
    assert_eq!(out["findings"], json!([]), "{out}");
    assert_eq!(
        out["rule_ids"],
        json!([
            "fr.thermal.climate_zone",
            "fr.thermal.opaque_min_r",
            "fr.thermal.glazing"
        ])
    );
    // Corse : 20000 → 2A, 20200 → 2B, zone H3.
    let mut c = T::at(Some("20200"));
    let out = c.check();
    assert_eq!(out["department"], "2B");
    assert_eq!(out["zone"], "H3");
    assert_eq!(out["column"], "h3");
}

/// REQ-04 : laine λ 0,05 → R 2,68 < 3,2 sur chaque mur du tour ; au seuil exact, pas d'écart.
#[test]
fn req04_r_minimal() {
    let mut t = T::new();
    t.wool(0.05);
    let f = t.findings();
    assert_eq!(f.len(), 4, "{f:?}");
    for x in &f {
        assert_eq!(x["key"], "wall_r");
        assert_eq!(x["rule_id"], "fr.thermal.opaque_min_r");
        assert_eq!(x["required"], 3.2);
        assert!((x["found"].as_f64().unwrap() - 2.68).abs() < 0.006, "{x}");
    }
    // R des couches = 3,2 tout juste : 0,23 + 0,12 / λ + 0,052 = 3,2 → λ = 0,12 / 2,918.
    t.wool(0.12 / 2.918);
    assert_eq!(t.findings(), Vec::<Value>::new());
}

/// REQ-02 : murs existants non modifiés → non contrôlés ; un doublage neuf sur le mur du bas le
/// fait contrôler.
#[test]
fn req02_elements_travailles() {
    let mut t = T::new();
    t.wool(0.05);
    let outer = t.outer.clone();
    t.run(
        "phase.set",
        json!({"object_ids": outer, "created": "existing"}),
    );
    assert_eq!(t.findings(), Vec::<Value>::new());
    // Doublage collé neuf de 10 mm de laine et plaque de 13 : 2,68 + 0,2 + 0,052 = 2,93, sous 3,2.
    let bottom = t.outer[0].clone();
    t.run(
        "lining.create",
        json!({"wall_id": bottom, "side": "left", "mode": "glued", "insulation": 10, "board": 13}),
    );
    let f = t.findings();
    assert_eq!(f.len(), 1, "{f:?}");
    assert_eq!(f[0]["object_id"], json!(t.outer[0]));
    assert!(
        (f[0]["found"].as_f64().unwrap() - 2.93).abs() < 0.006,
        "{f:?}"
    );
}

/// REQ-05 : fenêtre neuve Uw 2,1 > 1,9 → écart ; Uw 1,6 conforme ; fenêtre existante ignorée ;
/// Sw d'une fenêtre à volet : 0,4 > 0,15 au sud, 0,3 ≤ 0,35 au nord.
#[test]
fn req05_menuiseries() {
    let mut t = T::new();
    let south = t.window(0, json!({}));
    t.run(
        "opening.set_thermal",
        json!({"opening_ids": [south], "uw": 2.1, "sw": 0.4}),
    );
    let f = t.findings();
    assert_eq!(f.len(), 1, "{f:?}");
    assert_eq!(f[0]["key"], "window_uw");
    assert_eq!(f[0]["found"], 2.1);
    assert_eq!(f[0]["required"], 1.9);
    t.run(
        "opening.set_thermal",
        json!({"opening_ids": [south], "uw": 1.6}),
    );
    assert_eq!(t.findings(), Vec::<Value>::new());
    t.run(
        "phase.set",
        json!({"object_ids": [south], "created": "existing"}),
    );
    t.run(
        "opening.set_thermal",
        json!({"opening_ids": [south], "uw": 3.0}),
    );
    assert_eq!(t.findings(), Vec::<Value>::new());

    let shutter = json!({"shutter": {"kind": "roller", "box": "outside", "box_height": 200}});
    let south2 = t.window(
        0,
        json!({"offset": 3200, "width": 1000, "shutter": shutter["shutter"]}),
    );
    let north = t.window(2, json!({"shutter": shutter["shutter"]}));
    t.run(
        "opening.set_thermal",
        json!({"opening_ids": [south2], "uw": 1.4, "sw": 0.4}),
    );
    t.run(
        "opening.set_thermal",
        json!({"opening_ids": [north], "uw": 1.4, "sw": 0.3}),
    );
    let f = t.findings();
    assert_eq!(f.len(), 1, "{f:?}");
    assert_eq!(f[0]["key"], "window_sw");
    assert_eq!(f[0]["object_id"], json!(south2));
    assert_eq!(f[0]["required"], 0.15);
    // Menuiserie sans Uw : signalée comme donnée manquante.
    let w3 = t.window(1, json!({"offset": 1500}));
    let out = t.check();
    assert_eq!(out["data_missing"], json!([w3]));
}

/// REQ-06 : sans adresse, ou code postal hors métropole → `climate_zone_unknown`.
#[test]
fn req06_zone_inconnue() {
    let mut t = T::at(None);
    let e = t.exec("thermal.check", json!({})).unwrap_err();
    assert_eq!(e.code, "climate_zone_unknown");
    let mut t = T::at(Some("97400"));
    let e = t.exec("thermal.check", json!({})).unwrap_err();
    assert_eq!(e.code, "climate_zone_unknown");
    assert_eq!(e.params["department"], "97");
}

/// REQ-07 : règles `unverified` → `rule_unverified` pour chacune.
#[test]
fn req07_regles_non_verifiees() {
    let mut t = T::new();
    assert_eq!(
        t.check()["warnings"],
        json!([
            {"code": "rule_unverified", "rule_id": "fr.thermal.climate_zone"},
            {"code": "rule_unverified", "rule_id": "fr.thermal.opaque_min_r"},
            {"code": "rule_unverified", "rule_id": "fr.thermal.glazing"}
        ])
    );
}
