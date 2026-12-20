//! Tests de la story S25.2 : préférences de l'application (`prefs.*`).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use plancraft_commands::{prefs, registry, CommandError, Env, IoError, Workspace};
use serde_json::{json, Value};

/// Stockage de l'application en mémoire, partagé entre deux sessions.
#[derive(Default, Clone)]
struct TestEnv {
    data: Arc<Mutex<BTreeMap<String, Vec<u8>>>>,
}
impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        1_797_500_000_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        [7; 10]
    }
    fn data_write(&self, key: &str, bytes: &[u8]) -> Result<(), IoError> {
        self.data.lock().unwrap().insert(key.into(), bytes.to_vec());
        Ok(())
    }
    fn data_read(&self, key: &str) -> Result<Vec<u8>, IoError> {
        self.data
            .lock()
            .unwrap()
            .get(key)
            .cloned()
            .ok_or_else(|| IoError {
                code: "file_not_found",
                path: key.into(),
                detail: String::new(),
            })
    }
}

fn run(ws: &mut Workspace, name: &str, input: Value) -> Value {
    registry().execute(name, input, ws).unwrap().output
}

fn try_run(ws: &mut Workspace, name: &str, input: Value) -> Result<Value, CommandError> {
    registry().execute(name, input, ws).map(|o| o.output)
}

fn app_json(env: &TestEnv) -> Option<Value> {
    let d = env.data.lock().unwrap();
    d.get(prefs::PREFERENCE_KEY)
        .map(|b| serde_json::from_slice(b).unwrap())
}

// 15 préférences de S25.2 + `updates.check` (S25.8).
const KEYS: usize = 16;

#[test]
fn req01_schema_unique() {
    let mut ws = Workspace::new(Arc::new(TestEnv::default()));
    let out = run(&mut ws, "prefs.schema", json!({}));
    let props = out["schema"]["properties"].as_object().unwrap();
    assert_eq!(props.len(), KEYS);
    for (k, p) in props {
        assert!(p.get("default").is_some(), "{k} sans défaut");
        assert!(
            p["x-plancraft-label"]
                .as_str()
                .unwrap()
                .starts_with("prefs-"),
            "{k}"
        );
    }
    let grouped: usize = out["groups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["keys"].as_array().unwrap().len())
        .sum();
    assert_eq!(grouped, KEYS);
}

#[test]
fn req02_lecture_des_valeurs_par_defaut() {
    let mut ws = Workspace::new(Arc::new(TestEnv::default()));
    let out = run(&mut ws, "prefs.get", json!({}));
    assert_eq!(out["values"].as_object().unwrap().len(), KEYS);
    assert_eq!(out["defaults"].as_array().unwrap().len(), KEYS);
    assert_eq!(out["values"]["theme"], "system");
    assert_eq!(out["values"]["mode"], "advanced");
    assert_eq!(out["values"]["autosave.interval_s"], 120);
    let one = run(&mut ws, "prefs.get", json!({"keys": ["units.length"]}));
    assert_eq!(one["values"], json!({"units.length": "mm"}));
    // Clé inconnue.
    let e = try_run(&mut ws, "prefs.get", json!({"keys": ["xx"]})).unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

#[test]
fn req03_req04_ecriture_et_relecture() {
    let env = TestEnv::default();
    let mut ws = Workspace::new(Arc::new(env.clone()));
    let out = run(
        &mut ws,
        "prefs.set",
        json!({"values": {"units.length": "cm"}}),
    );
    assert_eq!(out["values"]["units.length"], "cm");
    let file = app_json(&env).unwrap();
    assert_eq!(file["version"], 1);
    assert_eq!(file["values"]["units.length"], "cm");
    // Nouvelle session sur le même stockage.
    let mut ws = Workspace::new(Arc::new(env.clone()));
    let out = run(&mut ws, "prefs.get", json!({"keys": ["units.length"]}));
    assert_eq!(out["values"]["units.length"], "cm");
    assert_eq!(out["defaults"], json!([]));
}

#[test]
fn req05_valeur_invalide() {
    let env = TestEnv::default();
    let mut ws = Workspace::new(Arc::new(env.clone()));
    run(&mut ws, "prefs.set", json!({"values": {"theme": "dark"}}));
    let before = app_json(&env);
    for bad in [
        json!({"values": {"autosave.interval_s": 5}}),
        json!({"values": {"theme": "pink"}}),
        json!({"values": {"inconnue": 1}}),
        json!({"values": {"units.length": "cm", "grid.step_mm": 1}}),
    ] {
        let e = try_run(&mut ws, "prefs.set", bad.clone()).unwrap_err();
        assert_eq!(e.code, "invalid_input", "{bad}");
    }
    assert_eq!(app_json(&env), before);
}

#[test]
fn req06_reinitialiser() {
    let mut ws = Workspace::new(Arc::new(TestEnv::default()));
    run(
        &mut ws,
        "prefs.set",
        json!({"values": {"theme": "dark", "grid.visible": false}}),
    );
    let out = run(&mut ws, "prefs.reset", json!({"keys": ["theme"]}));
    assert_eq!(out["values"], json!({"theme": "system"}));
    assert_eq!(run(&mut ws, "theme.get", json!({}))["theme"], "system");
    let all = run(&mut ws, "prefs.get", json!({}));
    assert_eq!(all["values"]["grid.visible"], false);
    run(&mut ws, "prefs.reset", json!({}));
    let all = run(&mut ws, "prefs.get", json!({}));
    assert_eq!(all["defaults"].as_array().unwrap().len(), KEYS);
}

#[test]
fn req07_commandes_croisees() {
    let env = TestEnv::default();
    let mut ws = Workspace::new(Arc::new(env.clone()));
    run(&mut ws, "theme.set", json!({"theme": "dark"}));
    let out = run(&mut ws, "prefs.get", json!({"keys": ["theme"]}));
    assert_eq!(out["values"]["theme"], "dark");
    run(&mut ws, "prefs.set", json!({"values": {"mode": "simple"}}));
    assert_eq!(run(&mut ws, "mode.get", json!({}))["mode"], "simple");
    run(&mut ws, "app.language.set", json!({"lang": "en"}));
    let out = run(&mut ws, "prefs.get", json!({"keys": ["language"]}));
    assert_eq!(out["values"]["language"], "en");
    // Une nouvelle session relit les mêmes valeurs par les anciennes commandes.
    let mut ws = Workspace::new(Arc::new(env));
    assert_eq!(run(&mut ws, "mode.get", json!({}))["mode"], "simple");
    assert_eq!(run(&mut ws, "theme.get", json!({}))["theme"], "dark");
    assert_eq!(run(&mut ws, "app.language.get", json!({}))["lang"], "en");
}

#[test]
fn req08_reprise_des_anciens_fichiers() {
    let env = TestEnv::default();
    env.data.lock().unwrap().insert(
        plancraft_commands::theme::PREFERENCE_KEY.into(),
        br#"{"theme":"dark"}"#.to_vec(),
    );
    env.data.lock().unwrap().insert(
        plancraft_commands::mode::PREFERENCE_KEY.into(),
        br#"{"mode":"simple"}"#.to_vec(),
    );
    let mut ws = Workspace::new(Arc::new(env.clone()));
    let out = run(&mut ws, "prefs.get", json!({}));
    assert_eq!(out["values"]["theme"], "dark");
    assert_eq!(out["values"]["mode"], "simple");
    let file = app_json(&env).expect("app.json créé");
    assert_eq!(file["values"]["theme"], "dark");
    // Les anciens fichiers restent en place.
    assert!(env
        .data
        .lock()
        .unwrap()
        .contains_key(plancraft_commands::theme::PREFERENCE_KEY));
}

#[test]
fn req09_hors_projet() {
    let mut ws = Workspace::new(Arc::new(TestEnv::default()));
    let doc = run(&mut ws, "project.new", json!({ "name": "Maison" }))["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let before = ws.doc(&doc).unwrap().project.clone();
    run(
        &mut ws,
        "prefs.set",
        json!({"values": {"units.length": "m", "theme": "dark"}}),
    );
    assert_eq!(ws.doc(&doc).unwrap().project, before);
    assert!(!ws.doc(&doc).unwrap().save_state.modified());
}

/// Préférence inconnue d'un fichier plus récent : gardée telle quelle.
#[test]
fn cle_inconnue_gardee() {
    let env = TestEnv::default();
    env.data.lock().unwrap().insert(
        prefs::PREFERENCE_KEY.into(),
        br#"{"version":1,"values":{"futur.reglage":42}}"#.to_vec(),
    );
    let mut ws = Workspace::new(Arc::new(env.clone()));
    run(&mut ws, "prefs.set", json!({"values": {"theme": "light"}}));
    assert_eq!(app_json(&env).unwrap()["values"]["futur.reglage"], 42);
}
