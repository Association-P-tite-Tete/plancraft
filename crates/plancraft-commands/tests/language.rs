//! Tests de la story S22.2 : langue de l'interface (`app.language.set`, `app.language.get`).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use plancraft_commands::{registry, Env, IoError, Workspace};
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

/// REQ-06 : langue active et langues livrées ; REQ-01 : français sans langue du système.
#[test]
fn req06_lecture() {
    let mut ws = Workspace::new(Arc::new(TestEnv::default()));
    assert_eq!(
        run(&mut ws, "app.language.get", json!({})),
        json!({ "lang": "fr", "available": ["en", "fr"] })
    );
}

/// REQ-01 : langue du système négociée, sinon le français.
#[test]
fn req01_detection() {
    let mut ws = Workspace::new(Arc::new(TestEnv::default()));
    ws.system_languages = vec!["en-GB".into()];
    assert_eq!(run(&mut ws, "app.language.get", json!({}))["lang"], "en");
    ws.system_languages = vec!["de-DE".into()];
    assert_eq!(run(&mut ws, "app.language.get", json!({}))["lang"], "fr");
}

/// REQ-02, REQ-03 : changement immédiat, gardé dans les préférences, jamais dans le projet ni
/// dans son historique.
#[test]
fn req02_req03_changement_et_memoire() {
    let env = TestEnv::default();
    let mut ws = Workspace::new(Arc::new(env.clone()));
    ws.system_languages = vec!["fr-FR".into()];
    let doc = run(&mut ws, "project.new", json!({ "name": "Maison" }))["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let before = ws.doc(&doc).unwrap().project.clone();
    assert_eq!(
        run(&mut ws, "app.language.set", json!({ "lang": "en" })),
        json!({ "lang": "en" })
    );
    assert_eq!(run(&mut ws, "app.language.get", json!({}))["lang"], "en");
    assert_eq!(ws.doc(&doc).unwrap().project, before);
    assert!(env
        .data
        .lock()
        .unwrap()
        .contains_key(plancraft_commands::prefs::PREFERENCE_KEY));
    // Nouvelle session, système en français : la langue choisie reste.
    let mut ws2 = Workspace::new(Arc::new(env.clone()));
    ws2.system_languages = vec!["fr-FR".into()];
    assert_eq!(run(&mut ws2, "app.language.get", json!({}))["lang"], "en");
    // Rien dans l'historique : annuler ne touche pas la langue.
    assert!(registry()
        .execute("history.undo", json!({ "doc": doc }), &mut ws)
        .is_err());
    assert_eq!(run(&mut ws, "app.language.get", json!({}))["lang"], "en");
}

/// REQ-05 : langue non livrée refusée, langue inchangée.
#[test]
fn req05_langue_inconnue() {
    let mut ws = Workspace::new(Arc::new(TestEnv::default()));
    let e = registry()
        .execute("app.language.set", json!({ "lang": "xx" }), &mut ws)
        .unwrap_err();
    assert_eq!(e.code, "unknown_language");
    assert_eq!(e.path, "/lang");
    assert!(e.message("fr").contains("« xx »"), "{}", e.message("fr"));
    assert_eq!(run(&mut ws, "app.language.get", json!({}))["lang"], "fr");
    // Casse indifférente.
    assert_eq!(
        run(&mut ws, "app.language.set", json!({ "lang": "EN" }))["lang"],
        "en"
    );
}
