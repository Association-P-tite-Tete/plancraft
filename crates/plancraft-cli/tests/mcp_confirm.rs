//! S02.7 : validation par l'utilisateur en requêtes multi-allers-retours (MRTR) sur stdio.
//! Le client de test déclare l'élicitation ; la commande de test `test.confirm` renomme le
//! projet après validation.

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
            .env("PLANCRAFT_TEST_COMMANDS", "1")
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

    fn project_name(&mut self, doc: &str) -> String {
        self.ok(
            "project.describe",
            json!({ "doc": doc, "detail": "summary" }),
        )["project"]["name"]
            .as_str()
            .unwrap()
            .to_owned()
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

fn setup(name: &str) -> (TempDir, Server, String) {
    let dir = TempDir::new(name);
    let mut s = Server::start(&dir.0.join("donnees"));
    let doc = s.ok("project.new", json!({ "name": "Maison" }))["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    (dir, s, doc)
}

/// REQ-01, REQ-02, REQ-03 : demande avec question, choix et aperçu ; reprise « oui » appliquée.
#[test]
fn req01_req02_req03_demande_apercu_et_reprise() {
    let (_d, mut s, doc) = setup("mrtr-oui");
    let args = json!({ "doc": doc, "name": "Villa" });
    let r = s.tool("test.confirm", args.clone());
    assert_eq!(r["resultType"], "input_required", "{r}");
    let e = &r["inputRequests"]["apply"];
    assert_eq!(e["method"], "elicitation/create");
    assert_eq!(e["params"]["mode"], "form");
    assert_eq!(e["params"]["message"], "Renommer le projet en « Villa » ?");
    let choice = &e["params"]["requestedSchema"]["properties"]["choice"];
    assert_eq!(choice["enum"], json!(["yes", "no"]));
    assert_eq!(choice["default"], "yes");
    let c = &r["_meta"]["plancraft/confirm"];
    assert_eq!(c["choices"][0]["label"], "Oui");
    let png = c["preview_png"].as_str().expect("aperçu");
    assert!(png.starts_with("iVBORw0KGgo"), "PNG attendu");
    assert!(r["requestState"].is_string());
    assert_eq!(s.project_name(&doc), "Maison");
    let done = s.resume(
        "test.confirm",
        args,
        &r["requestState"],
        "apply",
        accept("yes"),
    );
    assert_eq!(done["isError"], false, "{done}");
    assert_eq!(done["structuredContent"]["choice"], "yes");
    assert_eq!(s.project_name(&doc), "Villa");
}

/// REQ-06 : « non », ou élicitation refusée : projet inchangé.
#[test]
fn req06_refus() {
    let (_d, mut s, doc) = setup("mrtr-non");
    let args = json!({ "doc": doc, "name": "Villa" });
    let r = s.tool("test.confirm", args.clone());
    let no = s.resume(
        "test.confirm",
        args.clone(),
        &r["requestState"],
        "apply",
        accept("no"),
    );
    assert_eq!(no["isError"], true);
    assert_eq!(
        no["structuredContent"]["error"]["code"],
        "confirmation_declined"
    );
    let declined = s.resume(
        "test.confirm",
        args,
        &r["requestState"],
        "apply",
        json!({ "action": "decline" }),
    );
    assert_eq!(
        declined["structuredContent"]["error"]["code"],
        "confirmation_declined"
    );
    assert_eq!(s.project_name(&doc), "Maison");
}

/// REQ-05 : état altéré, ou réutilisé avec d'autres arguments : `invalid_continuation`.
#[test]
fn req05_etat_altere() {
    let (_d, mut s, doc) = setup("mrtr-altere");
    let args = json!({ "doc": doc, "name": "Villa" });
    let r = s.tool("test.confirm", args.clone());
    let state = r["requestState"].as_str().unwrap();
    let mut bad: Vec<char> = state.chars().collect();
    let i = bad.len() / 2;
    bad[i] = if bad[i] == 'A' { 'B' } else { 'A' };
    let bad: String = bad.into_iter().collect();
    let r1 = s.resume("test.confirm", args, &json!(bad), "apply", accept("yes"));
    assert_eq!(
        r1["structuredContent"]["error"]["code"],
        "invalid_continuation"
    );
    let other = json!({ "doc": doc, "name": "Autre" });
    let r2 = s.resume("test.confirm", other, &json!(state), "apply", accept("yes"));
    assert_eq!(
        r2["structuredContent"]["error"]["code"],
        "invalid_continuation"
    );
    assert_eq!(s.project_name(&doc), "Maison");
}

/// REQ-07 : projet modifié entre la demande et la reprise : `project_changed` et nouvelle
/// demande ; rien n'est appliqué.
#[test]
fn req07_projet_change() {
    let (_d, mut s, doc) = setup("mrtr-change");
    let args = json!({ "doc": doc, "name": "Villa" });
    let r = s.tool("test.confirm", args.clone());
    let level = s.ok("level.list", json!({ "doc": doc }))["levels"][0]["level_id"].clone();
    s.ok(
        "wall.create",
        json!({ "doc": doc, "level_id": level, "points": [[0, 0], [3000, 0]] }),
    );
    let again = s.resume(
        "test.confirm",
        args,
        &r["requestState"],
        "apply",
        accept("yes"),
    );
    assert_eq!(again["resultType"], "input_required", "{again}");
    assert_eq!(
        again["_meta"]["plancraft/notice"]["code"],
        "project_changed"
    );
    assert_ne!(again["requestState"], r["requestState"]);
    assert_eq!(s.project_name(&doc), "Maison");
}

/// REQ-04 : serveur redémarré entre la demande et la reprise : la reprise réussit (clé de
/// signature gardée dans les données, état porté par le client).
#[test]
fn req04_reprise_apres_redemarrage() {
    let dir = TempDir::new("mrtr-redemarrage");
    let data = dir.0.join("donnees");
    let file = dir
        .0
        .join("maison.plancraft")
        .to_string_lossy()
        .into_owned();
    {
        let mut s = Server::start(&data);
        let doc = s.ok("project.new", json!({ "name": "Maison" }))["doc"].clone();
        s.ok("project.save", json!({ "doc": doc, "path": file }));
    }
    let (state, args) = {
        let mut s = Server::start(&data);
        let doc = s.ok("project.open", json!({ "path": file }))["doc"].clone();
        let args = json!({ "doc": doc, "name": "Villa" });
        let r = s.tool("test.confirm", args.clone());
        assert_eq!(r["resultType"], "input_required");
        (r["requestState"].clone(), args)
    };
    let mut s = Server::start(&data);
    let doc = s.ok("project.open", json!({ "path": file }))["doc"].clone();
    assert_eq!(doc, args["doc"]);
    let done = s.resume("test.confirm", args, &state, "apply", accept("yes"));
    assert_eq!(done["isError"], false, "{done}");
    assert_eq!(s.project_name(doc.as_str().unwrap()), "Villa");
}

/// REQ-09 : `confirm: "auto"` applique le choix par défaut sans demander ; l'argument est
/// publié dans le schéma de l'outil.
#[test]
fn req09_mode_automatique() {
    let (_d, mut s, doc) = setup("mrtr-auto");
    let out = s.ok(
        "test.confirm",
        json!({ "doc": doc, "name": "Villa", "confirm": "auto" }),
    );
    assert_eq!(out["choice"], "yes");
    assert_eq!(s.project_name(&doc), "Villa");
    let bad = s.tool(
        "test.confirm",
        json!({ "doc": doc, "name": "X", "confirm": "jamais" }),
    );
    assert_eq!(bad["structuredContent"]["error"]["code"], "invalid_input");
}

/// Client sans élicitation : la demande revient en erreur d'outil `input_required` lisible.
#[test]
fn client_sans_elicitation() {
    let (_d, mut s, doc) = setup("mrtr-sans");
    s.elicitation = false;
    let r = s.tool("test.confirm", json!({ "doc": doc, "name": "Villa" }));
    assert_eq!(r["isError"], true, "{r}");
    let e = &r["structuredContent"]["error"];
    assert_eq!(e["code"], "input_required");
    assert_eq!(e["params"]["question"], "Renommer le projet en « Villa » ?");
    assert_eq!(e["params"]["default"], "yes");
    assert_eq!(s.project_name(&doc), "Maison");
}

/// Vérification de la story : supprimer un mur porteur demande une validation avec aperçu ;
/// « garder » laisse le projet intact.
#[test]
fn mur_porteur_par_mcp() {
    let (_d, mut s, doc) = setup("mrtr-mur");
    let level = s.ok("level.list", json!({ "doc": doc }))["levels"][0]["level_id"].clone();
    let id = s.ok(
        "wall.create",
        json!({ "doc": doc, "level_id": level, "points": [[0, 0], [4000, 0]] }),
    )["wall_ids"][0]
        .clone();
    s.ok(
        "wall.set_type",
        json!({ "doc": doc, "wall_ids": [id], "walltype_id": "0193d2a0-0000-7000-8000-000000000001" }),
    );
    let args = json!({ "doc": doc, "wall_id": id });
    let r = s.tool("wall.delete", args.clone());
    assert_eq!(r["resultType"], "input_required", "{r}");
    assert!(r["_meta"]["plancraft/confirm"]["preview_png"].is_string());
    let keep = s.resume(
        "wall.delete",
        args,
        &r["requestState"],
        "delete_load_bearing",
        accept("keep"),
    );
    assert_eq!(
        keep["structuredContent"]["error"]["code"],
        "confirmation_declined"
    );
    let walls = s.ok("wall.list", json!({ "doc": doc }))["walls"].clone();
    assert_eq!(walls.as_array().unwrap().len(), 1);
    // Outil : argument `confirm` et points de validation publiés.
    let tools = s_list_tools(&mut s);
    let t = tools.iter().find(|t| t["name"] == "wall.delete").unwrap();
    assert_eq!(
        t["inputSchema"]["properties"]["confirm"]["enum"],
        json!(["ask", "auto"])
    );
    assert_eq!(
        t["_meta"]["plancraft/confirms"][0]["id"],
        "delete_load_bearing"
    );
}

fn s_list_tools(s: &mut Server) -> Vec<Value> {
    s.next_id += 1;
    let message = request(s.next_id, "tools/list", json!({ "_meta": meta(true) }));
    let input = s.input.as_mut().unwrap();
    writeln!(input, "{}", serde_json::to_string(&message).unwrap()).unwrap();
    input.flush().unwrap();
    loop {
        let mut l = String::new();
        assert!(s.output.read_line(&mut l).unwrap() > 0);
        let v: Value = serde_json::from_str(&l).unwrap();
        if v["id"] == message["id"] {
            return v["result"]["tools"].as_array().unwrap().clone();
        }
    }
}
