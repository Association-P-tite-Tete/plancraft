//! S02.6 : extension Tasks du serveur MCP (spécification 2026-07-28). Chaque test lance
//! `plancraft-cli mcp` avec la commande de test `test.long_task` et dialogue en JSON-RPC.

mod common;

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

use common::{request, TempDir, PROTOCOL};
use serde_json::{json, Value};

const TASKS: &str = "io.modelcontextprotocol/tasks";

/// `_meta` d'un client qui déclare (ou non) l'extension Tasks.
fn meta(tasks: bool) -> Value {
    let capabilities = if tasks {
        json!({ "extensions": { TASKS: {} } })
    } else {
        json!({})
    };
    json!({
        "io.modelcontextprotocol/protocolVersion": PROTOCOL,
        "io.modelcontextprotocol/clientCapabilities": capabilities,
        "io.modelcontextprotocol/clientInfo": { "name": "essai-taches", "version": "0" }
    })
}

struct Client {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
    next_id: i64,
    tasks: bool,
    _dir: TempDir,
}

impl Client {
    fn start(name: &str, ttl_ms: Option<u64>) -> Self {
        let dir = TempDir::new(name);
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_plancraft-cli"));
        cmd.arg("mcp")
            .env("PLANCRAFT_DATA_DIR", dir.0.join("donnees"))
            .env("PLANCRAFT_TEST_COMMANDS", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        if let Some(ttl) = ttl_ms {
            cmd.env("PLANCRAFT_TASK_TTL_MS", ttl.to_string());
        }
        let mut child = cmd.spawn().expect("lancement du serveur");
        let input = child.stdin.take();
        let output = BufReader::new(child.stdout.take().unwrap());
        Self {
            child,
            input,
            output,
            next_id: 0,
            tasks: true,
            _dir: dir,
        }
    }

    /// Requête avec `_meta` ; renvoie la réponse de même identifiant.
    fn call(&mut self, method: &str, params: Value) -> Value {
        self.next_id += 1;
        let mut params = params;
        params
            .as_object_mut()
            .unwrap()
            .insert("_meta".into(), meta(self.tasks));
        let message = request(self.next_id, method, params);
        let input = self.input.as_mut().expect("entrée ouverte");
        writeln!(input, "{}", serde_json::to_string(&message).unwrap()).unwrap();
        input.flush().unwrap();
        loop {
            let mut l = String::new();
            assert!(self.output.read_line(&mut l).unwrap() > 0, "serveur arrêté");
            let v: Value = serde_json::from_str(&l).expect("réponse JSON");
            if v["id"] == message["id"] {
                return v;
            }
        }
    }

    fn tool(&mut self, name: &str, arguments: Value) -> Value {
        self.call(
            "tools/call",
            json!({ "name": name, "arguments": arguments }),
        )["result"]
            .clone()
    }

    /// Lance une commande longue : renvoie l'identifiant de la tâche créée.
    fn spawn(&mut self, arguments: Value) -> String {
        let r = self.tool("test.long_task", arguments);
        assert_eq!(r["resultType"], "task", "{r}");
        r["taskId"]
            .as_str()
            .expect("identifiant de tâche")
            .to_owned()
    }

    fn get(&mut self, task: &str) -> Value {
        self.call("tasks/get", json!({ "taskId": task }))
    }

    /// Interroge la tâche jusqu'à un état terminal.
    fn wait(&mut self, task: &str) -> Value {
        let start = Instant::now();
        loop {
            let r = self.get(task);
            let status = r["result"]["status"]
                .as_str()
                .unwrap_or_default()
                .to_owned();
            if ["completed", "failed", "cancelled"].contains(&status.as_str()) {
                return r["result"].clone();
            }
            assert!(start.elapsed() < Duration::from_secs(20), "tâche sans fin");
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        drop(self.input.take());
        let _ = self.child.wait();
    }
}

/// Progression en tête du message d'état : « 40 % … ».
fn percent(task: &Value) -> u32 {
    task["statusMessage"]
        .as_str()
        .and_then(|m| m.split(' ').next())
        .and_then(|p| p.parse().ok())
        .unwrap_or_else(|| panic!("progression attendue : {task}"))
}

#[test]
fn s02_6_req01_extension_declaree() {
    let mut c = Client::start("taches-req01", None);
    let r = c.call("server/discover", json!({}));
    assert!(
        r["result"]["capabilities"]["extensions"][TASKS].is_object(),
        "{r}"
    );
}

#[test]
fn s02_6_req02_commande_longue_marquee() {
    let mut c = Client::start("taches-req02", None);
    let d = c.tool("command.describe", json!({ "name": "test.long_task" }));
    assert_eq!(d["structuredContent"]["long_running"], true);
    let d = c.tool("command.describe", json!({ "name": "project.new" }));
    assert_eq!(d["structuredContent"]["long_running"], false);
}

#[test]
fn s02_6_req03_req04_req05_tache_suivie_jusqu_au_resultat() {
    let mut c = Client::start("taches-req03", None);
    // Serveur prêt (démarrage, clé de continuation) avant de mesurer : REQ-03 porte sur la
    // réponse à l'appel de la tâche, pas sur le lancement du processus.
    c.call("server/discover", json!({}));
    let start = Instant::now();
    let task = c.spawn(json!({ "duration_ms": 3000, "steps": 10 }));
    // REQ-03 : identifiant renvoyé tout de suite.
    assert!(
        start.elapsed() < Duration::from_millis(200),
        "{:?}",
        start.elapsed()
    );
    // REQ-04 : à mi-parcours, en cours avec une progression entre 1 et 99.
    std::thread::sleep(Duration::from_millis(1500));
    let mid = c.get(&task)["result"].clone();
    assert_eq!(mid["status"], "working", "{mid}");
    let p = percent(&mid);
    assert!((1..=99).contains(&p), "{mid}");
    // REQ-05 : terminée, avec le résultat de la commande.
    let done = c.wait(&task);
    assert_eq!(done["status"], "completed", "{done}");
    assert_eq!(done["result"]["structuredContent"]["steps_done"], 10);
    assert_eq!(percent(&done), 100);
}

#[test]
fn s02_6_req06_req09_annulation_projet_intact() {
    let mut c = Client::start("taches-req06", None);
    let doc = c.tool("project.new", json!({ "name": "Maison" }))["structuredContent"]["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let before = c.tool("project.describe", json!({ "doc": doc }));
    let task = c.spawn(json!({
        "doc": doc, "rename": "Import en cours", "duration_ms": 3000, "steps": 30
    }));
    std::thread::sleep(Duration::from_millis(500));
    let r = c.call("tasks/cancel", json!({ "taskId": task }));
    assert!(r["error"].is_null(), "{r}");
    let start = Instant::now();
    let end = c.wait(&task);
    assert_eq!(end["status"], "cancelled", "{end}");
    // Travail arrêté : bien avant les 3 s prévues.
    assert!(
        start.elapsed() < Duration::from_secs(1),
        "{:?}",
        start.elapsed()
    );
    assert!(percent(&end) < 100, "{end}");
    // REQ-09 : le projet est celui d'avant la tâche.
    let after = c.tool("project.describe", json!({ "doc": doc }));
    assert_eq!(before, after);
}

#[test]
fn s02_6_req08_echec_erreur_structuree() {
    let mut c = Client::start("taches-req08", None);
    let task = c.spawn(json!({ "duration_ms": 200, "steps": 4, "fail_at": 2 }));
    let end = c.wait(&task);
    assert_eq!(end["status"], "failed", "{end}");
    let error = &end["error"]["data"]["error"];
    assert_eq!(error["code"], "test_failure", "{end}");
    assert_eq!(error["message_key"], "error-test-failure");
    assert_eq!(error["params"]["step"], 2);
}

#[test]
fn s02_6_req10_tache_liberee_apres_conservation() {
    let mut c = Client::start("taches-req10", Some(1000));
    let task = c.spawn(json!({ "duration_ms": 0, "steps": 1 }));
    assert_eq!(c.wait(&task)["status"], "completed");
    std::thread::sleep(Duration::from_millis(2000));
    let r = c.get(&task);
    assert_eq!(r["error"]["code"], -32602, "{r}");
}

#[test]
fn s02_6_appel_direct_sans_extension() {
    // Ne doit pas changer : sans l'extension, la commande longue répond directement.
    let mut c = Client::start("taches-direct", None);
    c.tasks = false;
    let r = c.tool("test.long_task", json!({ "duration_ms": 100, "steps": 2 }));
    assert_eq!(r["isError"], false, "{r}");
    assert_eq!(r["structuredContent"]["steps_done"], 2);
}

#[test]
fn s02_6_req11_cli_progression_sur_stderr() {
    let out = Command::new(env!("CARGO_BIN_EXE_plancraft-cli"))
        .args(["run", "--progress", "--command", "test.long_task"])
        .arg(r#"{"duration_ms": 100, "steps": 4}"#)
        .env("PLANCRAFT_TEST_COMMANDS", "1")
        .output()
        .unwrap();
    assert!(out.status.success());
    let stderr = String::from_utf8(out.stderr).unwrap();
    let lines: Vec<&str> = stderr
        .lines()
        .filter(|l| l.starts_with("progression "))
        .collect();
    assert_eq!(lines.len(), 5, "{stderr}");
    assert!(lines[4].starts_with("progression 100 %"), "{stderr}");
    // La sortie standard ne contient que le rapport JSON.
    let report: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["ok"], true);
    // Sans --progress, rien sur la sortie d'erreur.
    let out = Command::new(env!("CARGO_BIN_EXE_plancraft-cli"))
        .args(["run", "--command", "test.long_task"])
        .arg(r#"{"duration_ms": 0, "steps": 2}"#)
        .env("PLANCRAFT_TEST_COMMANDS", "1")
        .output()
        .unwrap();
    assert!(!String::from_utf8_lossy(&out.stderr).contains("progression"));
}

/// S11.3/REQ-09 : `export.pdf` appelé en tâche par MCP, suivi jusqu'au fichier écrit.
#[test]
fn s11_3_req09_export_pdf_en_tache() {
    let mut c = Client::start("taches-export-pdf", None);
    let doc = c.tool("project.new", json!({ "name": "Maison" }))["structuredContent"]["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    c.tool(
        "sheet.create",
        json!({ "doc": doc, "name": "Plans", "format": "A3", "orientation": "landscape" }),
    );
    let path = c._dir.0.join("plans.pdf");
    let r = c.tool(
        "export.pdf",
        json!({ "doc": doc, "path": path.to_string_lossy() }),
    );
    assert_eq!(r["resultType"], "task", "{r}");
    let task = r["taskId"].as_str().unwrap().to_owned();
    let done = c.wait(&task);
    assert_eq!(done["status"], "completed", "{done}");
    assert_eq!(done["result"]["structuredContent"]["pages"], 1);
    assert_eq!(percent(&done), 100);
    let bytes = std::fs::read(&path).expect("PDF écrit");
    assert!(bytes.starts_with(b"%PDF-"));
}
