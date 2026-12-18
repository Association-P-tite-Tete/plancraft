//! Tests de la story S14.7 : thème de l'interface et jetons de design (`theme.get`, `theme.set`).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use plancraft_commands::theme::{rgba, Resolved};
use plancraft_commands::{registry, Env, IoError, Workspace};
use serde_json::{json, Value};

/// Stockage de l'application en mémoire, partagé entre deux sessions.
#[derive(Default)]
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

fn get(ws: &mut Workspace) -> Value {
    registry()
        .execute("theme.get", json!({}), ws)
        .unwrap()
        .output
}

#[test]
fn jetons_du_theme_clair_par_defaut() {
    let mut ws = Workspace::new(Arc::new(TestEnv::default()));
    let out = get(&mut ws);
    assert_eq!(out["theme"], "system");
    assert_eq!(out["resolved"], "light");
    // Vérification de la story : `tokens.trade.electricity` = `#C2410C`.
    assert_eq!(out["tokens"]["trade"]["electricity"], "#C2410C");
    assert_eq!(out["tokens"]["selection"], "#D61F69");
    assert_eq!(out["tokens"]["font"]["mono"], "JetBrains Mono");
    assert_eq!(out["tokens"]["radius"]["small"], "4px");
    assert!(out["tokens"].get("contrast").is_none());
    assert_eq!(
        rgba("trade.water", Resolved::Light),
        Some([11, 107, 203, 255])
    );
    assert_eq!(rgba("absent", Resolved::Light), None);
}

#[test]
fn req06_req07_theme_sombre_garde_hors_du_projet() {
    let data = Arc::new(Mutex::new(BTreeMap::new()));
    let reg = registry();
    let mut ws = Workspace::new(Arc::new(TestEnv { data: data.clone() }));
    let doc = reg
        .execute("project.new", json!({"name": "Thème"}), &mut ws)
        .unwrap()
        .output["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let before = ws.docs[&doc].project.clone();
    let out = reg
        .execute("theme.set", json!({"theme": "dark"}), &mut ws)
        .unwrap()
        .output;
    assert_eq!(out["theme"], "dark");
    let got = get(&mut ws);
    assert_eq!(got["resolved"], "dark");
    assert_eq!(got["tokens"]["ink"], "#E6EAEE");
    // Projet toujours ouvert, inchangé, rien à annuler.
    assert_eq!(ws.docs[&doc].project, before);
    assert_eq!(ws.docs[&doc].history.len(), 0);

    // REQ-07 : nouvelle session, même stockage : thème sombre conservé.
    let mut ws2 = Workspace::new(Arc::new(TestEnv { data }));
    assert_eq!(get(&mut ws2)["theme"], "dark");

    // Thème du système.
    reg.execute("theme.set", json!({"theme": "system"}), &mut ws2)
        .unwrap();
    assert_eq!(get(&mut ws2)["resolved"], "light");
    ws2.system_dark = true;
    assert_eq!(get(&mut ws2)["resolved"], "dark");
}

#[test]
fn req08_valeur_invalide() {
    let reg = registry();
    let mut ws = Workspace::new(Arc::new(TestEnv::default()));
    reg.execute("theme.set", json!({"theme": "light"}), &mut ws)
        .unwrap();
    let err = reg
        .execute("theme.set", json!({"theme": "blue"}), &mut ws)
        .unwrap_err();
    assert_eq!(err.code, "invalid_input");
    assert_eq!(get(&mut ws)["theme"], "light");
}
