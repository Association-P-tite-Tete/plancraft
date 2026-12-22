//! S02.3 : conformité du transport Streamable HTTP sans session (REQ-07, REQ-08, REQ-14).
//! Le serveur est lancé par `plancraft-cli mcp --http 127.0.0.1:0` ; le client parle HTTP/1.1
//! directement pour maîtriser chaque en-tête.

mod common;

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::process::{Child, ChildStderr, Command, Stdio};

use common::{request, with_meta, TempDir, PROTOCOL};
use serde_json::{json, Value};

struct Server {
    child: Child,
    address: String,
    /// Gardée ouverte : le serveur peut encore écrire ses journaux.
    _stderr: BufReader<ChildStderr>,
    _dir: TempDir,
}

impl Server {
    fn start(name: &str) -> Self {
        let dir = TempDir::new(name);
        let mut child = Command::new(env!("CARGO_BIN_EXE_plancraft-cli"))
            .args(["mcp", "--http", "127.0.0.1:0"])
            .env("PLANCRAFT_DATA_DIR", dir.0.join("donnees"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .expect("lancement du serveur");
        // Première ligne d'erreur : « serveur MCP 2026-07-28 sur http://ADRESSE/mcp ».
        let mut stderr = BufReader::new(child.stderr.take().unwrap());
        let mut line = String::new();
        stderr.read_line(&mut line).unwrap();
        let address = line
            .split("http://")
            .nth(1)
            .and_then(|s| s.split('/').next())
            .unwrap_or_else(|| panic!("adresse introuvable : {line}"))
            .to_owned();
        Self {
            child,
            address,
            _stderr: stderr,
            _dir: dir,
        }
    }

    /// Envoie une requête HTTP brute ; renvoie le statut et le corps.
    fn http(&self, method: &str, headers: &[(&str, &str)], body: &str) -> (u16, String) {
        let mut s = TcpStream::connect(&self.address).unwrap();
        let mut req = format!(
            "{method} /mcp HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nContent-Length: {}\r\n",
            self.address,
            body.len()
        );
        for (k, v) in headers {
            req.push_str(&format!("{k}: {v}\r\n"));
        }
        req.push_str("\r\n");
        req.push_str(body);
        s.write_all(req.as_bytes()).unwrap();
        let mut raw = Vec::new();
        s.read_to_end(&mut raw).unwrap();
        let raw = String::from_utf8_lossy(&raw).into_owned();
        let (head, body) = raw.split_once("\r\n\r\n").unwrap_or((&raw, ""));
        let status = head
            .split_whitespace()
            .nth(1)
            .and_then(|c| c.parse().ok())
            .unwrap();
        let body = if head
            .to_ascii_lowercase()
            .contains("transfer-encoding: chunked")
        {
            dechunk(body)
        } else {
            body.to_owned()
        };
        (status, body)
    }

    /// POST JSON-RPC avec les en-têtes de la spécification 2026-07-28.
    fn post(&self, message: &Value, name: Option<&str>) -> (u16, Value) {
        let method = message["method"].as_str().unwrap();
        let mut headers = vec![
            ("Content-Type", "application/json"),
            ("Accept", "application/json, text/event-stream"),
            ("MCP-Protocol-Version", PROTOCOL),
            ("Mcp-Method", method),
        ];
        if let Some(n) = name {
            headers.push(("Mcp-Name", n));
        }
        let (status, body) = self.http("POST", &headers, &message.to_string());
        (status, serde_json::from_str(&body).unwrap_or(Value::Null))
    }

    fn tool(&self, id: i64, name: &str, arguments: Value) -> Value {
        let msg = request(
            id,
            "tools/call",
            with_meta(json!({ "name": name, "arguments": arguments })),
        );
        let (status, body) = self.post(&msg, Some(name));
        assert_eq!(status, 200, "{body}");
        body["result"].clone()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn dechunk(body: &str) -> String {
    let mut out = String::new();
    let mut rest = body;
    while let Some((size, after)) = rest.split_once("\r\n") {
        let n = usize::from_str_radix(size.trim(), 16).unwrap_or(0);
        if n == 0 {
            break;
        }
        out.push_str(&after[..n]);
        rest = &after[n + 2..];
    }
    out
}

#[test]
fn req07_req09_appels_successifs_sans_session() {
    let s = Server::start("http-req07");
    let (status, d) = s.post(&request(1, "server/discover", with_meta(json!({}))), None);
    assert_eq!(status, 200, "{d}");
    assert_eq!(d["result"]["supportedVersions"], json!([PROTOCOL]));

    // Deux requêtes HTTP indépendantes partagent les documents ouverts du serveur.
    let r = s.tool(2, "project.new", json!({ "name": "Maison" }));
    assert_eq!(r["isError"], false, "{r}");
    let doc = r["structuredContent"]["doc"].clone();
    let r = s.tool(3, "level.list", json!({ "doc": doc }));
    assert_eq!(r["isError"], false, "{r}");
    assert_eq!(r["structuredContent"]["levels"][0]["name"], "RDC");

    let (status, l) = s.post(&request(4, "tools/list", with_meta(json!({}))), None);
    assert_eq!(status, 200);
    assert!(l["result"]["ttlMs"].is_u64());
    assert_eq!(l["result"]["cacheScope"], "public");
}

#[test]
fn req07_en_tetes_obligatoires_et_coherents() {
    let s = Server::start("http-entetes");
    let msg = request(
        1,
        "tools/call",
        with_meta(json!({ "name": "command.list", "arguments": {} })),
    );
    let body = msg.to_string();
    let base = [
        ("Content-Type", "application/json"),
        ("Accept", "application/json, text/event-stream"),
        ("MCP-Protocol-Version", PROTOCOL),
    ];
    // Sans Mcp-Method : refus.
    let (status, _) = s.http("POST", &base, &body);
    assert_eq!(status, 400);
    // Mcp-Name différent du nom de l'outil appelé : refus.
    let mut h = base.to_vec();
    h.extend([("Mcp-Method", "tools/call"), ("Mcp-Name", "level.list")]);
    let (status, _) = s.http("POST", &h, &body);
    assert_eq!(status, 400);
    // En-têtes cohérents : accepté.
    let mut h = base.to_vec();
    h.extend([("Mcp-Method", "tools/call"), ("Mcp-Name", "command.list")]);
    let (status, body) = s.http("POST", &h, &body);
    assert_eq!(status, 200, "{body}");
}

#[test]
fn req08_flux_sse_historique_refuse() {
    let s = Server::start("http-sse");
    let (status, _) = s.http(
        "GET",
        &[
            ("Accept", "text/event-stream"),
            ("MCP-Protocol-Version", PROTOCOL),
        ],
        "",
    );
    assert!((400..500).contains(&status), "statut {status}");
}

#[test]
fn requete_de_navigateur_refusee() {
    let s = Server::start("http-origin");
    let msg = request(1, "tools/list", with_meta(json!({})));
    let (status, _) = s.http(
        "POST",
        &[
            ("Content-Type", "application/json"),
            ("Accept", "application/json, text/event-stream"),
            ("MCP-Protocol-Version", PROTOCOL),
            ("Mcp-Method", "tools/list"),
            ("Origin", "https://exemple.invalid"),
        ],
        &msg.to_string(),
    );
    assert_eq!(status, 403);
}

/// S02.9/REQ-09 : sans `--auth`, une écoute hors de la boucle locale est refusée.
#[test]
fn ecoute_reseau_sans_autorisation_refusee() {
    let dir = TempDir::new("http-reseau");
    let out = Command::new(env!("CARGO_BIN_EXE_plancraft-cli"))
        .args(["mcp", "--http", "0.0.0.0:0"])
        .env("PLANCRAFT_DATA_DIR", dir.0.join("donnees"))
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("--auth"), "{err}");
}

/// S02.9 : émetteur en HTTP hors de la boucle locale : refusé avant d'écouter.
#[test]
fn emetteur_non_https_refuse() {
    let dir = TempDir::new("http-emetteur");
    let out = Command::new(env!("CARGO_BIN_EXE_plancraft-cli"))
        .args([
            "mcp",
            "--http",
            "127.0.0.1:0",
            "--auth",
            "http://auth.example.org",
            "--resource",
            "https://plans.example.org/mcp",
        ])
        .env("PLANCRAFT_DATA_DIR", dir.0.join("donnees"))
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("insecure_url"), "{err}");
}
