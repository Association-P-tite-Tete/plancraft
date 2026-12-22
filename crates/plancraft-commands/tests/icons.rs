//! Tests de la story S14.8 : liste du jeu d'icônes (`icon.list`).

use std::sync::Arc;

use plancraft_commands::{registry, Env, Workspace};
use serde_json::{json, Value};

struct TestEnv;
impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        1_797_500_000_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        [7; 10]
    }
}

fn list(input: Value) -> Result<Value, String> {
    let mut ws = Workspace::new(Arc::new(TestEnv));
    registry()
        .execute("icon.list", input, &mut ws)
        .map(|r| r.output)
        .map_err(|e| e.code)
}

#[test]
fn req08_liste_complete() {
    let out = list(json!({})).unwrap();
    let icons = out["icons"].as_array().unwrap();
    // S24.4 : ouverture libre et niche.
    assert_eq!(icons.len(), 96);
    let door = icons.iter().find(|i| i["id"] == "door").unwrap();
    assert_eq!(
        door,
        &json!({"id": "door", "style": "calque", "file": "outils/door.svg",
                "family": "Ouvertures", "accent": "#8A5A1F"})
    );
    for i in icons {
        for key in ["id", "style", "file", "family", "accent"] {
            assert!(i[key].is_string(), "{key} manquant : {i}");
        }
        // REQ-09 : le libellé français du manifeste n'est pas exposé.
        assert!(i.get("label_fr").is_none());
    }
}

#[test]
fn req08_filtre_par_style_et_famille() {
    let out = list(json!({"style": "pastille"})).unwrap();
    assert_eq!(out["icons"].as_array().unwrap().len(), 11);
    let out = list(json!({"style": "volume"})).unwrap();
    assert_eq!(out["icons"].as_array().unwrap().len(), 15);
    let out = list(json!({"family": "Eau"})).unwrap();
    let ids: Vec<_> = out["icons"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["drop", "drain"]);
}

#[test]
fn entree_invalide() {
    assert_eq!(list(json!({"style": "gras"})).unwrap_err(), "invalid_input");
    assert_eq!(
        list(json!({"family": "Inconnue"})).unwrap_err(),
        "invalid_input"
    );
}
