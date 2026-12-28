//! L'historique d'un fichier ouvert s'annule et se rétablit dans le projet seulement, en ligne de
//! commande comme par MCP.

mod common;

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

use common::{request, with_meta, TempDir};
use serde_json::{json, Value};

/// Lance `steps` sur le projet `project` et rend le succès et tout ce qui est écrit.
fn run(d: &TempDir, project: Option<&str>, steps: Value) -> (bool, String) {
    let script = d.0.join("script.json");
    let s = json!({ "version": 1, "steps": steps });
    std::fs::write(&script, s.to_string()).unwrap();
    let mut c = Command::new(env!("CARGO_BIN_EXE_plancraft-cli"));
    c.env("PLANCRAFT_DATA_DIR", d.0.join("donnees"))
        .args(["--format", "json", "run"]);
    if let Some(p) = project {
        c.args(["--project", p]);
    }
    let out = c.arg(&script).output().unwrap();
    let text = [out.stdout, out.stderr].concat();
    (out.status.success(), String::from_utf8(text).unwrap())
}

/// Projet enregistré dont la dernière opération lit un fichier du poste, à annuler et à rétablir.
fn opened(d: &TempDir) -> String {
    let path = d.0.join("recu.plancraft").to_string_lossy().into_owned();
    let image = d.0.join("image.png");
    std::fs::write(&image, b"\x89PNG\r\n\x1a\nimage du poste").unwrap();
    let (ok, text) = run(
        d,
        None,
        json!([
            { "id": "p", "command": "project.new", "input": { "name": "Essai" } },
            { "command": "level.create", "input": { "doc": "$ref:p.doc", "name": "Haut",
                "kind": "storey", "storey_height": 2700, "floor_thickness": 200 } },
            { "command": "project.save", "input": { "doc": "$ref:p.doc", "path": path } }
        ]),
    );
    assert!(ok, "{text}");
    let bytes = std::fs::read(&path).unwrap();
    let mut a = plancraft_model::read_archive(&bytes).unwrap();
    let line = &a.extra["history.jsonl"];
    let mut op: Value = serde_json::from_slice(line).unwrap();
    let input = json!({ "doc": "d", "path": image, "media_type": "image/png" });
    op["inverse"] = json!({ "command": "asset.add", "input": input });
    let mut again = op.clone();
    again["op_id"] = "00000000-0000-7000-8000-000000000001".into();
    again["command"] = "asset.add".into();
    again["input"] = input;
    again["undone"] = true.into();
    a.extra
        .insert("history.jsonl".into(), format!("{op}\n{again}\n").into());
    let saved = a.manifest.saved_at;
    let bytes = plancraft_model::write_archive(&a.project, &a.assets, &a.extra, "t", saved);
    std::fs::write(&path, bytes).unwrap();
    path
}

#[test]
fn en_ligne_de_commande() {
    let d = TempDir::new("historique-cli");
    let path = opened(&d);
    for command in ["history.undo", "history.redo"] {
        let (ok, text) = run(
            &d,
            Some(&path),
            json!([{ "command": command, "input": {} }]),
        );
        assert!(!ok, "{command} : {text}");
        assert!(text.contains("outside_project"), "{command} : {text}");
    }
}

#[test]
fn par_mcp() {
    let d = TempDir::new("historique-mcp");
    let path = opened(&d);
    let mut child = Command::new(env!("CARGO_BIN_EXE_plancraft-cli"))
        .arg("mcp")
        .env("PLANCRAFT_DATA_DIR", d.0.join("donnees"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let mut id = 0;
    let mut call = |name: &str, arguments: Value| -> Value {
        id += 1;
        let params = with_meta(json!({ "name": name, "arguments": arguments }));
        writeln!(input, "{}", request(id, "tools/call", params)).unwrap();
        loop {
            let v: Value = serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap();
            if v["id"] == id {
                return v["result"].clone();
            }
        }
    };
    let opened = call("project.open", json!({ "path": path }));
    let doc = opened["structuredContent"]["doc"].clone();
    assert!(doc.is_string(), "{opened}");
    for command in ["history.undo", "history.redo"] {
        let r = call(command, json!({ "doc": doc }));
        assert_eq!(r["isError"], true, "{command} : {r}");
        assert!(r.to_string().contains("outside_project"), "{command} : {r}");
    }
    drop(input);
    child.wait().unwrap();
}
