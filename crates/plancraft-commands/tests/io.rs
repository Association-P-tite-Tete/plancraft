//! S12.8 : `io.formats.list` renvoie le registre des formats.

use std::sync::Arc;

use plancraft_commands::{registry, CommandError, Env, Workspace};
use serde_json::{json, Value};

struct TestEnv;
impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        1_796_651_100_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        [0; 10]
    }
}

fn list(input: Value) -> Result<Value, CommandError> {
    let reg = registry();
    let mut ws = Workspace::new(Arc::new(TestEnv));
    reg.execute("io.formats.list", input, &mut ws)
        .map(|o| o.output)
}

/// REQ-06 : sans filtre, tous les formats ; filtre `read` et `both`.
#[test]
fn req06_liste_et_filtre() {
    let all = list(json!({})).unwrap();
    assert_eq!(
        all["formats"].as_array().unwrap().len(),
        plancraft_io::formats().len()
    );
    let read = list(json!({ "direction": "read" })).unwrap();
    let read = read["formats"].as_array().unwrap();
    assert!(read.iter().all(|f| f["direction"] != "write"));
    assert!(read.iter().any(|f| f["id"] == "pdf_underlay"));
    let both = list(json!({ "direction": "both" })).unwrap();
    assert!(both["formats"]
        .as_array()
        .unwrap()
        .iter()
        .all(|f| f["direction"] == "both"));
}

/// Entrée inconnue refusée (schéma strict).
#[test]
fn champ_inconnu_refuse() {
    assert!(list(json!({ "sens": "read" })).is_err());
}
