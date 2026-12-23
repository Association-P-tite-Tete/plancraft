//! S05.6/REQ-09 à REQ-11 : attestation de surface privative en PDF, refusée sans règle vérifiée.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use hayro_syntax::Pdf;
use plancraft_commands::{Env, IoError, Workspace};
use plancraft_render::command::registry;
use plancraft_rules::{Referential, BUILTIN_FILES};
use serde_json::{json, Value};

#[derive(Default)]
struct TestEnv {
    ids: AtomicU64,
    files: Mutex<BTreeMap<String, Vec<u8>>>,
}
impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        1_797_156_000_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        let mut b = [0u8; 10];
        b[2..].copy_from_slice(&self.ids.fetch_add(1, Ordering::SeqCst).to_be_bytes());
        b
    }
    fn write_file_atomic(&self, path: &str, bytes: &[u8]) -> Result<(), IoError> {
        self.files
            .lock()
            .unwrap()
            .insert(path.to_owned(), bytes.to_vec());
        Ok(())
    }
}

/// Référentiel embarqué, règle Carrez remise à « non vérifiée ».
fn unverified() -> Referential {
    let mut files: Vec<(String, String)> = BUILTIN_FILES
        .iter()
        .map(|(n, t)| (n.to_string(), t.to_string()))
        .collect();
    let f = files
        .iter_mut()
        .find(|(n, _)| n == "fr/surface.json")
        .unwrap();
    let mut v: Value = serde_json::from_str(&f.1).unwrap();
    for r in v["rules"].as_array_mut().unwrap() {
        if r["id"] == "fr.surface.carrez" {
            for ver in r["versions"].as_array_mut().unwrap() {
                let o = ver.as_object_mut().unwrap();
                o.insert("status".into(), json!("unverified"));
                o.remove("verified_on");
                o.remove("verified_by");
            }
        }
    }
    f.1 = v.to_string();
    let refs: Vec<(&str, &str)> = files
        .iter()
        .map(|(n, t)| (n.as_str(), t.as_str()))
        .collect();
    Referential::from_files(&refs).unwrap()
}

struct T {
    reg: plancraft_commands::Registry<Workspace>,
    ws: Workspace,
    env: Arc<TestEnv>,
    doc: String,
}

impl T {
    fn run(&mut self, name: &str, input: Value) -> Result<Value, plancraft_commands::CommandError> {
        let mut input = input;
        input["doc"] = json!(self.doc);
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }
    fn ok(&mut self, name: &str, input: Value) -> Value {
        self.run(name, input)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
    }
}

/// Lot 3 : séjour 5 × 4 m et cave 2 × 3 m ; lot P1 : stationnement.
fn setup() -> (T, String, String) {
    let env = Arc::new(TestEnv::default());
    let reg = registry();
    let mut ws = Workspace::new(env.clone());
    let doc = reg
        .execute(
            "project.new",
            json!({"name": "Immeuble rue Haute", "country": "FR"}),
            &mut ws,
        )
        .unwrap()
        .output["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut t = T { reg, ws, env, doc };
    let level = t.ws.docs[&t.doc].project.levels[0].id.to_string();
    let mut rooms = Vec::new();
    for (x, w, h) in [
        (0.0, 5000.0, 4000.0),
        (6000.0, 2000.0, 3000.0),
        (9000.0, 2500.0, 5000.0),
    ] {
        let (a, b, c, d) = (x - 100.0, -100.0, x + w + 100.0, h + 100.0);
        t.ok(
            "wall.create",
            json!({"level_id": level, "points": [[a, b], [c, b], [c, d], [a, d]], "closed": true, "thickness": 200}),
        );
        let list = t.ok("room.list", json!({"level_id": level}))["rooms"].clone();
        let id = list
            .as_array()
            .unwrap()
            .iter()
            .find(|r| {
                let xs: Vec<f64> = r["polygon"][0]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| p[0].as_f64().unwrap())
                    .collect();
                xs.iter().cloned().fold(f64::MAX, f64::min) < x + 1.0
                    && x + 1.0 < xs.iter().cloned().fold(f64::MIN, f64::max)
            })
            .unwrap()["room_id"]
            .as_str()
            .unwrap()
            .to_owned();
        rooms.push(id);
    }
    t.ok(
        "room.update",
        json!({"room_id": rooms[0], "name": "Séjour"}),
    );
    t.ok(
        "room.update",
        json!({"room_id": rooms[1], "name": "Cave", "usage": "cellar"}),
    );
    let lot = t.ok("lot.create", json!({"number": "3", "kind": "dwelling"}))["lot_id"]
        .as_str()
        .unwrap()
        .to_owned();
    t.ok(
        "lot.assign_rooms",
        json!({"lot_id": lot, "room_ids": [rooms[0], rooms[1]]}),
    );
    let parking = t.ok("lot.create", json!({"number": "P1", "kind": "parking"}))["lot_id"]
        .as_str()
        .unwrap()
        .to_owned();
    t.ok(
        "lot.assign_rooms",
        json!({"lot_id": parking, "room_ids": [rooms[2]]}),
    );
    (t, lot, parking)
}

fn input(lot: &str, path: &str) -> Value {
    json!({"lot_id": lot, "surveyor": {"name": "Camille Martin", "company": "Mesures 21"},
           "survey_date": "2026-12-18", "output_path": path})
}

#[test]
fn req10_regle_non_verifiee_refusee() {
    let (mut t, lot, _) = setup();
    t.ws.set_referential(unverified());
    let e = t
        .run("carrez.certificate", input(&lot, "/a.pdf"))
        .unwrap_err();
    assert_eq!(e.code, "rule_unverified");
    assert_eq!(e.params["rule_id"], "fr.surface.carrez");
    assert!(t.env.files.lock().unwrap().is_empty());
}

#[test]
fn req09_req11_attestation_pdf() {
    let (mut t, lot, parking) = setup();
    let out = t.ok("carrez.certificate", input(&lot, "/sortie/lot-3.pdf"));
    assert_eq!(out["path"], "/sortie/lot-3.pdf");
    assert_eq!(out["pages"], 1);
    assert_eq!(out["total_m2"], 20.0);
    let bytes = t.env.files.lock().unwrap()["/sortie/lot-3.pdf"].clone();
    assert_eq!(Pdf::new(bytes.clone()).unwrap().pages().len(), 1);
    // Lot non concerné, date invalide.
    let e = t
        .run("carrez.certificate", input(&parking, "/p.pdf"))
        .unwrap_err();
    assert_eq!(e.code, "lot_not_concerned");
    let mut bad = input(&lot, "/b.pdf");
    bad["survey_date"] = json!("2026-02-30");
    assert_eq!(
        t.run("carrez.certificate", bad).unwrap_err().code,
        "invalid_input"
    );
    // Texte extrait, quand poppler est installé (job CI `pdf`).
    let path = std::env::temp_dir().join("plancraft-s05-6-attestation.pdf");
    std::fs::write(&path, &bytes).unwrap();
    if let Ok(o) = std::process::Command::new("pdftotext")
        .args(["-enc", "UTF-8"])
        .arg(&path)
        .arg("-")
        .output()
    {
        let text = String::from_utf8_lossy(&o.stdout);
        for want in [
            "Attestation de surface privative",
            "Immeuble rue Haute",
            "Lot : 3",
            "fr.surface.carrez",
            "Séjour",
            "Cave",
            "nature exclue",
            "20,00 m²",
            "2026-12-18",
            "Camille Martin, Mesures 21",
            "modèle numérique",
            "mesurage sur place",
        ] {
            assert!(text.contains(want), "{want} absent de : {text}");
        }
    }
}
