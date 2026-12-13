//! S13.2 : application d'une proposition par MCP (REQ-05, REQ-06) sur stdio : demande de
//! validation MRTR avec l'aperçu de la proposition, refus sans effet, accord appliqué.

mod common;

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use common::{request, TempDir, PROTOCOL};
use serde_json::{json, Value};

/// `_meta` d'un client qui déclare l'élicitation en formulaire.
fn meta(elicitation: bool) -> Value {
    let caps = if elicitation {
        json!({ "elicitation": { "form": {} } })
    } else {
        json!({})
    };
    json!({
        "io.modelcontextprotocol/protocolVersion": PROTOCOL,
        "io.modelcontextprotocol/clientCapabilities": caps,
        "io.modelcontextprotocol/clientInfo": { "name": "essai-validation", "version": "0" }
    })
}

struct Server {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
    next_id: i64,
    elicitation: bool,
}

impl Server {
    fn start(data: &PathBuf) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_plancraft-cli"))
            .arg("mcp")
            .env("PLANCRAFT_DATA_DIR", data)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("lancement du serveur");
        let input = child.stdin.take();
        let output = BufReader::new(child.stdout.take().unwrap());
        Self {
            child,
            input,
            output,
            next_id: 0,
            elicitation: true,
        }
    }

    fn send(&mut self, params: Value) -> Value {
        self.next_id += 1;
        let mut params = params;
        params["_meta"] = meta(self.elicitation);
        let message = request(self.next_id, "tools/call", params);
        let input = self.input.as_mut().unwrap();
        writeln!(input, "{}", serde_json::to_string(&message).unwrap()).unwrap();
        input.flush().unwrap();
        loop {
            let mut l = String::new();
            assert!(self.output.read_line(&mut l).unwrap() > 0, "serveur arrêté");
            let v: Value = serde_json::from_str(&l).unwrap();
            if v["id"] == message["id"] {
                assert!(v.get("error").is_none(), "erreur de protocole : {v}");
                return v["result"].clone();
            }
        }
    }

    fn tool(&mut self, name: &str, arguments: Value) -> Value {
        self.send(json!({ "name": name, "arguments": arguments }))
    }

    /// Relance avec la réponse `response` au point `point`.
    fn resume(
        &mut self,
        name: &str,
        arguments: Value,
        state: &Value,
        point: &str,
        response: Value,
    ) -> Value {
        self.send(json!({
            "name": name,
            "arguments": arguments,
            "requestState": state,
            "inputResponses": { point: response },
        }))
    }

    fn ok(&mut self, name: &str, arguments: Value) -> Value {
        let r = self.tool(name, arguments);
        assert_eq!(r["isError"], false, "{name} : {r}");
        r["structuredContent"].clone()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        drop(self.input.take());
        let _ = self.child.wait();
    }
}

fn accept(choice: &str) -> Value {
    json!({ "action": "accept", "content": { "choice": choice } })
}

/// Maison 8 × 6 m coupée par une cloison, et proposition qui supprime la cloison.
fn setup(name: &str) -> (TempDir, Server, String, String) {
    let dir = TempDir::new(name);
    let mut s = Server::start(&dir.0.join("donnees"));
    let doc = s.ok("project.new", json!({ "name": "Maison" }))["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let level = s.ok("level.list", json!({ "doc": doc }))["levels"][0]["level_id"]
        .as_str()
        .unwrap()
        .to_owned();
    s.ok(
        "wall.create",
        json!({"doc": doc, "level_id": level, "points": [[0, 0], [8000, 0], [8000, 6000], [0, 6000]], "closed": true}),
    );
    let partition = s.ok(
        "partition.create",
        json!({"doc": doc, "level_id": level, "points": [[4000, 100], [4000, 5900]]}),
    )["wall_ids"][0]
        .clone();
    let proposal = s.ok(
        "proposal.create",
        json!({"doc": doc, "title": "Ouvrir la cuisine sur le séjour", "steps": [{"command": "wall.delete", "input": {"wall_id": partition}}]}),
    )["proposal_id"]
        .as_str()
        .unwrap()
        .to_owned();
    (dir, s, doc, proposal)
}

fn walls(s: &mut Server, doc: &str) -> usize {
    s.ok("wall.list", json!({ "doc": doc }))["walls"]
        .as_array()
        .unwrap()
        .len()
}

/// REQ-05 : `proposal.apply` demande la validation avec l'aperçu ; l'accord applique.
#[test]
fn req05_demande_avec_apercu_puis_accord() {
    let (_d, mut s, doc, proposal) = setup("proposition-accord");
    assert_eq!(walls(&mut s, &doc), 5);
    let args = json!({ "doc": doc, "proposal_id": proposal });
    let r = s.tool("proposal.apply", args.clone());
    assert_eq!(r["resultType"], "input_required", "{r}");
    let e = &r["inputRequests"]["apply"];
    assert_eq!(
        e["params"]["message"],
        "Appliquer la proposition « Ouvrir la cuisine sur le séjour » (1 étape(s)) au projet ?"
    );
    let choice = &e["params"]["requestedSchema"]["properties"]["choice"];
    assert_eq!(choice["enum"], json!(["apply", "decline"]));
    let png = r["_meta"]["plancraft/confirm"]["preview_png"]
        .as_str()
        .expect("aperçu");
    assert!(png.starts_with("iVBORw0KGgo"), "PNG attendu");
    assert_eq!(walls(&mut s, &doc), 5);
    let done = s.resume(
        "proposal.apply",
        args,
        &r["requestState"],
        "apply",
        accept("apply"),
    );
    assert_eq!(done["isError"], false, "{done}");
    assert_eq!(done["structuredContent"]["applied"], 1);
    assert_eq!(walls(&mut s, &doc), 4);
    // Un seul Annuler revient en arrière.
    s.ok("history.undo", json!({ "doc": doc }));
    assert_eq!(walls(&mut s, &doc), 5);
}

/// REQ-06 : refus (choix ou élicitation refusée) : projet inchangé, proposition gardée.
#[test]
fn req06_refus_garde_la_proposition() {
    let (_d, mut s, doc, proposal) = setup("proposition-refus");
    let args = json!({ "doc": doc, "proposal_id": proposal });
    let r = s.tool("proposal.apply", args.clone());
    for response in [accept("decline"), json!({ "action": "decline" })] {
        let no = s.resume(
            "proposal.apply",
            args.clone(),
            &r["requestState"],
            "apply",
            response,
        );
        assert_eq!(no["isError"], true);
        assert_eq!(
            no["structuredContent"]["error"]["code"],
            "confirmation_declined"
        );
        assert_eq!(walls(&mut s, &doc), 5);
    }
    // La proposition est toujours là : on peut la montrer puis l'appliquer.
    let preview = s.ok("proposal.preview", args.clone());
    // Supprimés triés par identifiant : la cloison et la pièce fusionnée, dans un ordre qui
    // dépend des identifiants tirés.
    let removed = preview["diff"]["removed"].as_array().unwrap();
    assert!(removed.iter().any(|o| o["category"] == "partition"));
    let mut auto = args;
    auto["confirm"] = json!("auto");
    assert_eq!(s.ok("proposal.apply", auto)["applied"], 1);
    assert_eq!(walls(&mut s, &doc), 4);
}
