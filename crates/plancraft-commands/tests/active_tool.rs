//! Tests de la story S14.10 : outil actif partagé (`tool.set`, `tool.get`).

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

fn run(ws: &mut Workspace, name: &str, input: Value) -> Result<Value, (String, String)> {
    registry()
        .execute(name, input, ws)
        .map(|r| r.output)
        .map_err(|e| (e.code, e.path))
}

fn ws() -> Workspace {
    Workspace::new(Arc::new(TestEnv))
}

#[test]
fn req07_tool_set_active_l_outil_avec_ses_parametres() {
    let mut ws = ws();
    assert_eq!(
        run(&mut ws, "tool.get", json!({})).unwrap(),
        json!({ "params": {} })
    );
    let out = run(
        &mut ws,
        "tool.set",
        json!({ "tool": "wall", "params": { "thickness": 200.0 } }),
    )
    .unwrap();
    assert_eq!(
        out,
        json!({ "tool": "wall", "command": "wall.create", "params": { "thickness": 200.0 },
                "gesture": "polyline" })
    );
    assert_eq!(run(&mut ws, "tool.get", json!({})).unwrap(), out);
    // État d'application : rien dans l'historique, aucun document requis.
    assert!(ws.docs.is_empty());
}

#[test]
fn req07_les_valeurs_de_l_outil_sont_completees() {
    let mut ws = ws();
    let out = run(
        &mut ws,
        "tool.set",
        json!({ "tool": "window", "params": { "width": 900.0 } }),
    )
    .unwrap();
    assert_eq!(out["command"], "window.place");
    assert_eq!(
        out["params"],
        json!({ "kind": "double", "width": 900.0, "height": 1150.0 })
    );
    assert_eq!(out["gesture"], "host");
    // Sans paramètres : les valeurs de l'outil seules ; `select` n'a pas de commande.
    let out = run(&mut ws, "tool.set", json!({ "tool": "outlet" })).unwrap();
    assert_eq!(out["params"], json!({ "kind": "socket" }));
    let out = run(&mut ws, "tool.set", json!({ "tool": "select" })).unwrap();
    assert_eq!(out, json!({ "tool": "select", "params": {} }));
}

#[test]
fn req08_outil_inconnu_refuse_sans_changer_l_outil_actif() {
    let mut ws = ws();
    run(&mut ws, "tool.set", json!({ "tool": "wall" })).unwrap();
    let err = run(&mut ws, "tool.set", json!({ "tool": "inconnu" })).unwrap_err();
    assert_eq!(err, ("tool_not_found".to_owned(), "/tool".to_owned()));
    assert_eq!(run(&mut ws, "tool.get", json!({})).unwrap()["tool"], "wall");
}

#[test]
fn req04_valeur_refusee_par_le_schema_sans_changer_l_outil() {
    let mut ws = ws();
    run(
        &mut ws,
        "tool.set",
        json!({ "tool": "wall", "params": { "thickness": 200.0 } }),
    )
    .unwrap();
    for (params, path) in [
        (json!({ "thickness": "abc" }), "/params/thickness"),
        (json!({ "thickness": -5.0 }), "/params/thickness"),
        (json!({ "alignment": "diagonal" }), "/params/alignment"),
        // Champ absent du schéma de `wall.create` (épaisseur d'une cloison : son type).
        (json!({ "colour": "red" }), "/params"),
    ] {
        let err = run(
            &mut ws,
            "tool.set",
            json!({ "tool": "wall", "params": params }),
        )
        .unwrap_err();
        assert_eq!(
            err,
            ("invalid_input".to_owned(), path.to_owned()),
            "{params}"
        );
    }
    let err = run(
        &mut ws,
        "tool.set",
        json!({ "tool": "partition", "params": { "thickness": 100.0 } }),
    )
    .unwrap_err();
    assert_eq!(err.0, "invalid_input");
    let err = run(
        &mut ws,
        "tool.set",
        json!({ "tool": "select", "params": { "x": 1 } }),
    )
    .unwrap_err();
    assert_eq!(err, ("invalid_input".to_owned(), "/params/x".to_owned()));
    assert_eq!(
        run(&mut ws, "tool.get", json!({})).unwrap()["params"],
        json!({ "thickness": 200.0 })
    );
}

#[test]
fn les_commandes_sont_au_catalogue() {
    let reg = registry();
    let mut ws = ws();
    for name in ["tool.set", "tool.get"] {
        let d = reg
            .execute("command.describe", json!({ "name": name }), &mut ws)
            .unwrap()
            .output;
        assert_eq!(d["name"], name);
    }
    let d = reg
        .execute("command.describe", json!({ "name": "tool.set" }), &mut ws)
        .unwrap()
        .output;
    assert!(d["errors"]
        .as_array()
        .unwrap()
        .iter()
        .any(|e| e == "tool_not_found"));
}
