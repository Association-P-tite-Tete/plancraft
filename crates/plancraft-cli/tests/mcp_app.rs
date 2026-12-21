//! S02.8 : extension MCP Apps, vue plan / 3D du projet dans le client IA (spécification
//! 2026-07-28). Chaque test lance `plancraft-cli mcp` et dialogue en JSON-RPC, en client qui
//! déclare (ou non) l'extension ; le client de test rejoue les appels d'outils de la vue.

mod common;

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use common::{request, TempDir, PROTOCOL};
use serde_json::{json, Value};

const UI: &str = "io.modelcontextprotocol/ui";
const MIME: &str = "text/html;profile=mcp-app";
const URI: &str = "ui://plancraft/view";

/// `_meta` d'un client qui déclare (ou non) l'extension MCP Apps.
fn meta(apps: bool) -> Value {
    let capabilities = if apps {
        json!({ "extensions": { UI: { "mimeTypes": [MIME] } } })
    } else {
        json!({})
    };
    json!({
        "io.modelcontextprotocol/protocolVersion": PROTOCOL,
        "io.modelcontextprotocol/clientCapabilities": capabilities,
        "io.modelcontextprotocol/clientInfo": { "name": "essai-apps", "version": "0" }
    })
}

struct Client {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
    next_id: i64,
    apps: bool,
    /// Méthodes envoyées au serveur (REQ-06).
    log: Vec<String>,
    _dir: TempDir,
}

impl Client {
    fn start(name: &str, apps: bool) -> Self {
        let dir = TempDir::new(name);
        let mut child = Command::new(env!("CARGO_BIN_EXE_plancraft-cli"))
            .arg("mcp")
            .env("PLANCRAFT_DATA_DIR", dir.0.join("donnees"))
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
            apps,
            log: Vec::new(),
            _dir: dir,
        }
    }

    fn call(&mut self, method: &str, params: Value) -> Value {
        self.next_id += 1;
        self.log.push(method.to_owned());
        let mut params = params;
        params
            .as_object_mut()
            .unwrap()
            .insert("_meta".into(), meta(self.apps));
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

    fn ok(&mut self, name: &str, arguments: Value) -> Value {
        let r = self.tool(name, arguments);
        assert_eq!(r["isError"], false, "{name} : {r}");
        r["structuredContent"].clone()
    }

    /// Rendu disponible ? Sans adaptateur graphique (poste sans GPU ni rendu logiciel), le test
    /// s'arrête, sauf si `PLANCRAFT_REQUIRE_GPU` l'exige (CI).
    fn can_render(&mut self, doc: &Value) -> bool {
        let r = self.tool(
            "view.render",
            json!({ "doc": doc, "width": 16, "height": 16 }),
        );
        !(r["isError"] == true
            && r["structuredContent"]["error"]["code"] == "render_unavailable"
            && std::env::var_os("PLANCRAFT_REQUIRE_GPU").is_none())
    }

    /// Projet « Maison » : une pièce de 4 × 3 m fermée par quatre murs.
    fn house(&mut self) -> (Value, Value) {
        let doc = self.ok("project.new", json!({ "name": "Maison" }))["doc"].clone();
        let level = self.ok("level.list", json!({ "doc": doc }))["levels"][0]["level_id"].clone();
        self.ok(
            "wall.create",
            json!({
                "doc": doc,
                "level_id": level,
                "points": [[0, 0], [4000, 0], [4000, 3000], [0, 3000]],
                "closed": true
            }),
        );
        (doc, level)
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        drop(self.input.take());
        let _ = self.child.wait();
    }
}

/// Outils appelés par la vue : `tool("nom"` dans son script.
fn view_tools(html: &str) -> Vec<String> {
    let mut tools: Vec<String> = html
        .split("tool(\"")
        .skip(1)
        .filter_map(|s| s.split('"').next())
        .map(str::to_owned)
        .collect();
    tools.sort();
    tools.dedup();
    tools
}

/// Pixel d'un point du plan (mm) dans une image de `view.render`.
fn to_pixel(render: &Value, p: [f64; 2]) -> [f64; 2] {
    let b: Vec<f64> = render["bbox"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap())
        .collect();
    let (w, h) = (
        render["width"].as_f64().unwrap(),
        render["height"].as_f64().unwrap(),
    );
    [
        (p[0] - b[0]) / (b[2] - b[0]) * w,
        (b[3] - p[1]) / (b[3] - b[1]) * h,
    ]
}

/// REQ-01 : extension déclarée et ressource d'interface publiée.
#[test]
fn req01_extension_et_ressource_declarees() {
    let mut c = Client::start("app-req01", true);
    let d = c.call("server/discover", json!({}))["result"].clone();
    assert_eq!(
        d["capabilities"]["extensions"][UI]["mimeTypes"],
        json!([MIME]),
        "{d}"
    );
    let resources = c.call("resources/list", json!({}))["result"]["resources"].clone();
    let r = resources
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["uri"] == URI)
        .expect("ressource de la vue");
    assert_eq!(r["mimeType"], MIME);
}

/// REQ-02 : `view.app` désigne la ressource dans ses métadonnées.
#[test]
fn req02_outil_lie_a_la_ressource() {
    let mut c = Client::start("app-req02", true);
    let tools = c.call("tools/list", json!({}))["result"]["tools"].clone();
    let t = tools
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "view.app")
        .expect("outil view.app");
    assert_eq!(t["_meta"]["ui"]["resourceUri"], URI, "{t}");
    assert_eq!(t["annotations"]["readOnlyHint"], true);
}

/// REQ-03, REQ-05, REQ-06 : un client MCP Apps reçoit le résumé, lit la ressource, puis la vue
/// affiche le plan et désigne un mur cliqué, uniquement par des appels d'outils.
#[test]
fn req03_req05_req06_vue_plan_et_selection() {
    let mut c = Client::start("app-req03", true);
    let (doc, level) = c.house();
    c.log.clear();
    if !c.can_render(&doc) {
        return;
    }

    // L'agent appelle l'outil : résumé seul, la vue rendra elle-même ses images.
    let r = c.tool("view.app", json!({ "doc": doc }));
    assert_eq!(r["isError"], false, "{r}");
    let out = &r["structuredContent"];
    assert_eq!(out["resource_uri"], URI);
    assert_eq!(out["mode"], "plan");
    assert!(out.get("image_png").is_none(), "image inutile : {out}");
    let summary = out["summary"].as_str().unwrap();
    assert!(
        summary.contains("Maison") && summary.contains("4 mur"),
        "{summary}"
    );
    assert_eq!(r["content"][0]["type"], "text");

    // Le client lit la ressource d'interface.
    let read = c.call("resources/read", json!({ "uri": URI }))["result"].clone();
    let contents = &read["contents"][0];
    assert_eq!(contents["mimeType"], MIME);
    assert!(contents["_meta"]["ui"]["csp"].is_object());
    let html = contents["text"].as_str().unwrap().to_owned();
    assert!(html.contains("ui/initialize") && html.contains("ui/update-model-context"));

    // REQ-06 : la vue n'a pas d'autre canal que les outils du serveur.
    for channel in [
        "fetch(",
        "XMLHttpRequest",
        "WebSocket",
        "EventSource",
        "sendBeacon",
    ] {
        assert!(!html.contains(channel), "canal à part : {channel}");
    }
    let used = view_tools(&html);
    assert_eq!(
        used,
        [
            "selection.set",
            "view.3d.orbit",
            "view.3d.pick",
            "view.plan.pick",
            "view.render"
        ]
    );
    let tools = c.call("tools/list", json!({}))["result"]["tools"].clone();
    for name in &used {
        assert!(
            tools.as_array().unwrap().iter().any(|t| t["name"] == *name),
            "{name} n'est pas un outil"
        );
    }

    // La vue rend le plan (REQ-03)…
    c.log.clear();
    let render = c.ok(
        "view.render",
        json!({ "doc": doc, "view": "plan", "width": 800, "height": 600 }),
    );
    assert!(render["png_base64"].as_str().unwrap().len() > 100);

    // … puis la personne clique le mur du bas : la vue désigne ce mur (REQ-05).
    let px = to_pixel(&render, [2000.0, 0.0]);
    let hit = c.ok(
        "view.plan.pick",
        json!({ "doc": doc, "view": "plan", "pixel": px, "viewport": [800, 600] }),
    );
    let walls = c.ok("wall.list", json!({ "doc": doc, "level_id": level }))["walls"].clone();
    let bottom = walls
        .as_array()
        .unwrap()
        .iter()
        .find(|w| {
            let a = &w["start"];
            let b = &w["end"];
            a[1] == 0.0 && b[1] == 0.0
        })
        .map(|w| w["wall_id"].clone())
        .expect("mur du bas");
    assert_eq!(hit["category"], "wall", "{hit}");
    assert_eq!(hit["object_id"], bottom, "{hit}");
    let sel = c.ok(
        "selection.set",
        json!({ "doc": doc, "object_ids": [hit["object_id"]] }),
    );
    assert_eq!(sel["selection"][0]["id"], hit["object_id"]);
    assert_eq!(sel["selection"][0]["category"], "wall");

    // Au milieu : la pièce ; dehors : rien.
    let room = c.ok(
        "view.plan.pick",
        json!({ "doc": doc, "pixel": to_pixel(&render, [2000.0, 1500.0]), "viewport": [800, 600] }),
    );
    assert_eq!(room["category"], "room", "{room}");
    let none = c.ok(
        "view.plan.pick",
        json!({ "doc": doc, "pixel": to_pixel(&render, [2000.0, -600.0]), "viewport": [800, 600] }),
    );
    assert!(none.get("object_id").is_none(), "{none}");

    // REQ-06 : le journal ne contient que des appels d'outils.
    assert!(c.log.iter().all(|m| m == "tools/call"), "{:?}", c.log);
}

/// REQ-04 : en 3D, la vue rend la scène, tourne autour et désigne l'objet visé.
#[test]
fn req04_vue_3d_en_orbite() {
    let mut c = Client::start("app-req04", true);
    let (doc, _) = c.house();
    if !c.can_render(&doc) {
        return;
    }
    let out = c.ok("view.app", json!({ "doc": doc, "mode": "3d" }));
    assert_eq!(out["mode"], "3d");
    assert!(out["summary"].as_str().unwrap().contains("3D"));
    let before = c.ok(
        "view.render",
        json!({ "doc": doc, "view": "3d", "width": 640, "height": 480 }),
    );
    assert_eq!(before["scale"], "perspective");
    c.ok(
        "view.3d.orbit",
        json!({ "doc": doc, "yaw_deg": 40, "pitch_deg": 10 }),
    );
    let after = c.ok(
        "view.render",
        json!({ "doc": doc, "view": "3d", "width": 640, "height": 480 }),
    );
    assert_ne!(
        before["png_base64"], after["png_base64"],
        "l'orbite change l'image"
    );
    let hit = c.ok(
        "view.3d.pick",
        json!({ "doc": doc, "pixel": [320, 240], "viewport": [640, 480] }),
    );
    assert!(hit.get("object_id").is_some(), "{hit}");
}

/// REQ-07 : un client sans MCP Apps reçoit l'image PNG et le résumé.
#[test]
fn req07_repli_image_et_resume() {
    let mut c = Client::start("app-req07", false);
    let (doc, _) = c.house();
    if !c.can_render(&doc) {
        return;
    }
    let r = c.tool(
        "view.app",
        json!({ "doc": doc, "width": 400, "height": 300 }),
    );
    assert_eq!(r["isError"], false, "{r}");
    let content = r["content"].as_array().unwrap();
    assert_eq!(content[0]["type"], "image");
    assert_eq!(content[0]["mimeType"], "image/png");
    assert_eq!(content[1]["type"], "text");
    assert!(content[1]["text"].as_str().unwrap().contains("Maison"));
    let png = r["structuredContent"]["image_png"].as_str().unwrap();
    assert_eq!(content[0]["data"], png);

    // Document inconnu : erreur structurée.
    let e = c.tool("view.app", json!({ "doc": "inconnu" }));
    assert_eq!(e["isError"], true);
    assert_eq!(e["structuredContent"]["error"]["code"], "doc_not_found");
}
