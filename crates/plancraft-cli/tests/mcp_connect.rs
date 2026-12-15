//! S14.1/REQ-14 : `plancraft-cli mcp --connect` pilote l'application ouverte. L'application est
//! simulée par un pont ouvert dans le test sur un espace de travail partagé, comme le fait
//! l'application de bureau.

mod common;

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

use common::{request, with_meta, TempDir};
use plancraft_commands::{SystemEnv, Workspace};
use plancraft_mcp::{bridge, CallOutcome, PlanCraftServer};
use serde_json::{json, Value};

#[test]
fn connect_runs_tool_calls_in_the_open_application() {
    let dir = TempDir::new("connect");
    let data = dir.0.join("donnees");
    let env = Arc::new(SystemEnv::with_data_dir(&data));
    let workspace = Arc::new(Mutex::new(Workspace::new(env.clone())));
    let calls: Arc<Mutex<Vec<(String, CallOutcome)>>> = Arc::default();
    let seen = calls.clone();
    let server = PlanCraftServer::with_shared(workspace.clone(), "fr").with_observer(Arc::new(
        move |name: &str, outcome| seen.lock().unwrap().push((name.to_owned(), outcome)),
    ));
    let connected: Arc<Mutex<Vec<usize>>> = Arc::default();
    let changes = connected.clone();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let pont = runtime
        .block_on(bridge::start(
            server,
            env.as_ref(),
            Arc::new(move |n| changes.lock().unwrap().push(n)),
        ))
        .expect("pont ouvert");
    assert_eq!(bridge::read_info(env.as_ref()), Some(pont.info.clone()));

    let mut child = Command::new(env!("CARGO_BIN_EXE_plancraft-cli"))
        .args(["mcp", "--connect"])
        .env("PLANCRAFT_DATA_DIR", &data)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("lancement du relais");
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    let mut call = |id: i64, name: &str, arguments: Value| -> Value {
        let msg = request(
            id,
            "tools/call",
            with_meta(json!({ "name": name, "arguments": arguments })),
        );
        writeln!(input, "{msg}").unwrap();
        input.flush().unwrap();
        loop {
            let mut l = String::new();
            assert!(output.read_line(&mut l).unwrap() > 0, "relais arrêté");
            let v: Value = serde_json::from_str(&l).unwrap();
            if v["id"] == id {
                return v["result"]["structuredContent"].clone();
            }
        }
    };

    let created = call(1, "project.new", json!({ "name": "Essai" }));
    let doc = created["doc"].as_str().expect("doc").to_owned();
    let level = call(2, "level.list", json!({ "doc": doc }))["levels"][0]["level_id"].clone();
    let walls = call(
        3,
        "wall.create",
        json!({ "doc": doc, "level_id": level, "points": [[0, 0], [4000, 0]] }),
    );
    let wall_id = walls["wall_ids"][0].clone();
    assert!(wall_id.is_string(), "{walls}");
    let selected = call(
        4,
        "selection.set",
        json!({ "doc": doc, "object_ids": [wall_id] }),
    );
    assert_eq!(selected["object_ids"], json!([wall_id]));
    drop(input);
    assert!(child.wait().unwrap().success());

    // L'application voit le mur créé par l'assistant, son origine et la sélection.
    {
        let ws = workspace.lock().unwrap();
        let d = ws.doc(&doc).unwrap();
        assert_eq!(
            d.project
                .levels
                .iter()
                .map(|l| l.walls.len())
                .sum::<usize>(),
            1
        );
        assert_eq!(d.selection.len(), 1);
        let ops = d.history.ops(ws.env()).unwrap();
        let last = ops.last().expect("opération enregistrée");
        assert_eq!(last.command, "wall.create");
        assert_eq!(serde_json::to_value(last.origin).unwrap(), json!("mcp"));
    }
    let names: Vec<(String, CallOutcome)> = calls.lock().unwrap().clone();
    assert_eq!(
        names,
        vec![
            ("project.new".to_owned(), CallOutcome::Ok),
            ("level.list".to_owned(), CallOutcome::Ok),
            ("wall.create".to_owned(), CallOutcome::Ok),
            ("selection.set".to_owned(), CallOutcome::Ok),
        ]
    );
    // Indicateur « assistant connecté » : une connexion, puis aucune.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while connected.lock().unwrap().last() != Some(&0) && std::time::Instant::now() < deadline {
        std::thread::yield_now();
    }
    assert_eq!(*connected.lock().unwrap(), vec![1, 0]);
    pont.close(env.as_ref());
    assert_eq!(bridge::read_info(env.as_ref()), None);
}

#[test]
fn connect_refuses_a_wrong_token() {
    let dir = TempDir::new("connect-jeton");
    let env = Arc::new(SystemEnv::with_data_dir(dir.0.join("donnees")));
    let server = PlanCraftServer::new(env.clone(), "fr");
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let pont = runtime
        .block_on(bridge::start(server, env.as_ref(), Arc::new(|_| {})))
        .unwrap();
    let wrong = bridge::BridgeInfo {
        token: "faux".into(),
        ..pont.info.clone()
    };
    let msg = request(1, "tools/list", with_meta(json!({})));
    let mut out = Vec::new();
    runtime
        .block_on(bridge::relay(
            &wrong,
            format!("{msg}\n").as_bytes(),
            &mut out,
        ))
        .unwrap();
    assert!(out.is_empty(), "aucune réponse sans le bon jeton");
}

#[test]
fn connect_without_application_fails() {
    let dir = TempDir::new("connect-absent");
    let out = Command::new(env!("CARGO_BIN_EXE_plancraft-cli"))
        .args(["mcp", "--connect"])
        .env("PLANCRAFT_DATA_DIR", dir.0.join("donnees"))
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(5));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("Aucune application PlanCraft ouverte"),
        "{err}"
    );
}
