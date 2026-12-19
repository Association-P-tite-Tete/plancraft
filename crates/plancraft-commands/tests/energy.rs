//! Tests de la story S19.5 : export des données utiles au DPE et à l'audit (tableau
//! « Vérification »).
//!
//! Maison de référence de S19.4 : rectangle intérieur 5000 × 4000 (murs de 200) coupé par une
//! cloison, à Dijon (21000). Mur type parpaing + laine 120 mm + plaque 13.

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

impl T {
    fn export(&mut self, format: &str) -> (Value, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!(
            "plancraft-s19-5-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("energie.{format}"));
        let out = self.run(
            "energy.export",
            json!({"path": path.to_str().unwrap(), "format": format, "locale": "fr"}),
        );
        (out, path)
    }
    fn json(&mut self) -> (Value, Value) {
        let (out, path) = self.export("json");
        let data: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        (out, data)
    }
}

static N: AtomicU64 = AtomicU64::new(0);

fn schema_path() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/schemas/energy-export.json")
}

/// REQ-01, REQ-02, REQ-06 : le fichier liste parois, menuiseries, volumes et pièces chauffées ;
/// chaque paroi porte type, surface, orientation, R ou U et local adjacent ; mention présente.
#[test]
fn req01_req02_req06_export_json() {
    let mut t = T::new();
    let south = t.window(0, json!({}));
    t.run(
        "opening.set_thermal",
        json!({"opening_ids": [south], "uw": 1.4, "sw": 0.5}),
    );
    let (out, d) = t.json();
    assert_eq!(d["format"], "plancraft-energy-export");
    assert!(
        d["notice"]
            .as_str()
            .unwrap()
            .contains("n'est pas un diagnostic"),
        "{}",
        d["notice"]
    );
    let walls: Vec<&Value> = d["elements"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["type"] == "wall")
        .collect();
    assert!(walls.len() >= 4, "{walls:?}");
    for w in &walls {
        for k in [
            "type",
            "area_m2",
            "orientation",
            "r_m2k_w",
            "u_w_m2k",
            "adjacent",
        ] {
            assert!(!w[k].is_null(), "{k} : {w}");
        }
        assert_eq!(w["adjacent"], "exterior");
    }
    // Mur bas : face extérieure au sud, 5200 de long sur 2500 moins la fenêtre.
    let s = walls.iter().find(|w| w["orientation"] == "S").unwrap();
    assert!(s["area_m2"].as_f64().unwrap() > 0.0);
    let floors = d["elements"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["type"] == "lower_floor")
        .count();
    assert_eq!(floors, 2);
    let o = &d["openings"][0];
    assert_eq!(o["uw"], 1.4);
    assert_eq!(o["orientation"], "S");
    assert_eq!(o["area_m2"], 1.62);
    let rooms = d["rooms"].as_array().unwrap();
    assert_eq!(rooms.len(), 2);
    assert!(rooms
        .iter()
        .all(|r| r["heated"] == true && r["volume_m3"].as_f64().unwrap() > 0.0));
    assert!(d["general"]["heated_volume_m3"].as_f64().unwrap() > 0.0);
    assert_eq!(d["general"]["department"], "21");
    assert_eq!(out["missing"], d["missing"]);
}

/// REQ-03 : le schéma publié est à jour et le JSON exporté le respecte.
#[test]
fn req03_schema_publie_et_respecte() {
    let schema = plancraft_commands::energy::schema();
    let path = schema_path();
    let text = format!("{}\n", serde_json::to_string_pretty(&schema).unwrap());
    if std::env::var_os("PLANCRAFT_UPDATE_SCHEMA").is_some() {
        std::fs::write(&path, &text).unwrap();
    }
    assert_eq!(
        std::fs::read_to_string(&path).unwrap_or_default(),
        text,
        "docs/schemas/energy-export.json périmé. Régénérer : PLANCRAFT_UPDATE_SCHEMA=1 cargo test -p plancraft-commands --test energy"
    );
    let mut t = T::new();
    t.window(1, json!({}));
    let (_, d) = t.json();
    let v = jsonschema::validator_for(&schema).unwrap();
    let errors: Vec<String> = v.iter_errors(&d).map(|e| e.to_string()).collect();
    assert!(errors.is_empty(), "{errors:?}");
}

/// REQ-03 : tableur XLSX lisible, une feuille par famille, mention en tête.
#[test]
fn req03_tableur_xlsx() {
    let mut t = T::new();
    let (_, path) = t.export("xlsx");
    let mut zip = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
    let mut wb = String::new();
    std::io::Read::read_to_string(&mut zip.by_name("xl/workbook.xml").unwrap(), &mut wb).unwrap();
    for name in ["Généralités", "Parois", "Menuiseries", "Pièces", "Systèmes"] {
        assert!(wb.contains(name), "{name} : {wb}");
    }
    let mut all = String::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        if f.name().is_ok_and(|n| n.ends_with(".xml")) {
            std::io::Read::read_to_string(&mut f, &mut all).unwrap();
        }
    }
    assert!(
        all.contains("n&apos;est pas un diagnostic") || all.contains("n'est pas un diagnostic")
    );
}

/// REQ-05 : sans système de chauffage, `heating` est listé manquant ; un radiateur le retire.
/// La liste vient de la règle `fr.dpe.input_data` (non vérifiée : avertissement).
#[test]
fn req05_donnees_manquantes() {
    let mut t = T::new();
    let (out, d) = t.json();
    let missing: Vec<&str> = out["missing"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    for k in [
        "heating",
        "ventilation",
        "domestic_hot_water",
        "thermal_bridges",
        "altitude",
        "construction_year",
    ] {
        assert!(missing.contains(&k), "{k} : {missing:?}");
    }
    for k in [
        "department",
        "walls",
        "reference_area",
        "mean_ceiling_height",
    ] {
        assert!(!missing.contains(&k), "{k} : {missing:?}");
    }
    assert_eq!(d["rule_id"], "fr.dpe.input_data");
    assert!(out["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w["code"] == "rule_unverified" && w["rule_id"] == "fr.dpe.input_data"));
    let wall = t.outer[2].clone();
    t.run(
        "hvac.place",
        json!({"type": "radiator", "host": {"wall_id": wall}, "position": [1500, 300]}),
    );
    let (out, d) = t.json();
    assert!(!out["missing"]
        .as_array()
        .unwrap()
        .contains(&json!("heating")));
    assert_eq!(d["systems"][0]["usage"], "heating");
}

/// Erreur d'écriture : dossier absent.
#[test]
fn write_failed() {
    let mut t = T::new();
    let e = t
        .exec(
            "energy.export",
            json!({"path": "/plancraft-absent/x/energie.json", "format": "json"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "write_failed");
}
