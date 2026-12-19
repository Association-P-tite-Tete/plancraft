//! S22.3 : `locale.format` et `locale.parse` par la CLI et par MCP (REQ-06, tableau
//! « Vérification »).

mod common;

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

use common::{request, with_meta, TempDir};
use serde_json::{json, Value};

/// Lance `plancraft-cli mcp`, envoie les appels d'outils et renvoie leurs résultats dans l'ordre.
fn mcp(name: &str, calls: &[(&str, Value)]) -> Vec<Value> {
    let dir = TempDir::new(name);
    let mut child = Command::new(env!("CARGO_BIN_EXE_plancraft-cli"))
        .arg("mcp")
        .env("PLANCRAFT_DATA_DIR", dir.0.join("donnees"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("lancement du serveur");
    let mut input = child.stdin.take().unwrap();
    for (i, (tool, args)) in calls.iter().enumerate() {
        let params = with_meta(json!({ "name": tool, "arguments": args }));
        let line = serde_json::to_string(&request(i as i64 + 1, "tools/call", params)).unwrap();
        writeln!(input, "{line}").unwrap();
    }
    drop(input);
    let mut out = vec![Value::Null; calls.len()];
    for l in BufReader::new(child.stdout.take().unwrap()).lines() {
        let v: Value = serde_json::from_str(&l.unwrap()).expect("réponse JSON");
        if let Some(id) = v["id"].as_i64() {
            out[id as usize - 1] = v["result"].clone();
        }
    }
    child.wait().unwrap();
    out
}

/// REQ-06 : la commande renvoie la valeur formatée pour la locale demandée, par MCP.
#[test]
fn req06_locale_format_par_mcp() {
    let r = mcp(
        "s22_3",
        &[
            (
                "locale.format",
                json!({"locale": "fr-CH", "kind": "number", "value": 1234.5}),
            ),
            (
                "locale.format",
                json!({"locale": "fr-BE", "kind": "currency", "value": 1234.5, "currency": "EUR"}),
            ),
            (
                "locale.format",
                json!({"locale": "en-US", "kind": "date", "value": "2026-12-05", "style": "long"}),
            ),
            ("locale.parse", json!({"locale": "fr-FR", "text": "2,5"})),
            (
                "locale.format",
                json!({"locale": "de-DE", "kind": "number", "value": 1}),
            ),
            (
                "locale.format",
                json!({"locale": "fr-FR", "kind": "date", "value": "2026-02-30"}),
            ),
            (
                "locale.format",
                json!({"locale": "fr-FR", "kind": "currency", "value": 1}),
            ),
        ],
    );
    let text = |i: usize| r[i]["structuredContent"]["text"].clone();
    assert_eq!(text(0), "1'234,5");
    assert_eq!(text(1), "1\u{202f}234,50\u{a0}€");
    assert_eq!(text(2), "December 5, 2026");
    assert_eq!(r[3]["structuredContent"]["value"], "2.5");
    let error = |i: usize| r[i]["structuredContent"]["error"].clone();
    assert_eq!(r[4]["isError"], true);
    assert_eq!(error(4)["code"], "unknown_locale");
    assert_eq!(error(4)["path"], "/locale");
    assert!(error(4)["message"].as_str().unwrap().contains("de-DE"));
    assert_eq!(error(5)["code"], "invalid_value");
    assert_eq!(error(5)["path"], "/value");
    assert_eq!(error(6)["code"], "invalid_value");
    assert_eq!(error(6)["path"], "/currency");
}

/// Vérification de la story : la CLI affiche le nombre formaté.
#[test]
fn verifier_par_la_cli() {
    let dir = TempDir::new("s22_3_cli");
    let out = assert_cmd::Command::cargo_bin("plancraft-cli")
        .unwrap()
        .env("PLANCRAFT_DATA_DIR", dir.0.join("donnees"))
        .args([
            "run",
            "--command",
            "locale.format",
            r#"{"locale":"fr-CH","kind":"number","value":1234.5}"#,
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["results"][0]["output"]["text"], "1'234,5", "{v}");
}
