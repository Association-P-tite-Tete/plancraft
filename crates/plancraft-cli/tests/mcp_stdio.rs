//! S02.3 : conformité du serveur MCP sur stdio à la spécification 2026-07-28 (REQ-14).
//! Chaque test lance `plancraft-cli mcp` et dialogue en JSON-RPC, une ligne par message.

mod common;

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::Duration;

use common::{fixture, request, with_meta, TempDir, PROTOCOL};
use serde_json::{json, Value};

/// Client de test : un serveur `plancraft-cli mcp` et ses tubes.
struct Client {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
    next_id: i64,
    _dir: TempDir,
}

impl Client {
    fn start(name: &str) -> Self {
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
            _dir: dir,
        }
    }

    fn path(&self, name: &str) -> String {
        self._dir.0.join(name).to_string_lossy().into_owned()
    }

    /// Envoie un message brut et lit la réponse portant le même identifiant.
    fn send(&mut self, message: &Value) -> Value {
        let line = serde_json::to_string(message).unwrap();
        let input = self.input.as_mut().expect("entrée ouverte");
        writeln!(input, "{line}").unwrap();
        input.flush().unwrap();
        loop {
            let mut l = String::new();
            assert!(self.output.read_line(&mut l).unwrap() > 0, "serveur arrêté");
            let v: Value = serde_json::from_str(&l).expect("réponse JSON");
            assert_eq!(v["jsonrpc"], "2.0");
            if v["id"] == message["id"] {
                return v;
            }
        }
    }

    /// Requête avec `_meta` complet.
    fn call(&mut self, method: &str, params: Value) -> Value {
        self.next_id += 1;
        let id = self.next_id;
        self.send(&request(id, method, with_meta(params)))
    }

    /// `tools/call` : renvoie le résultat de l'outil.
    fn tool(&mut self, name: &str, arguments: Value) -> Value {
        let r = self.call(
            "tools/call",
            json!({ "name": name, "arguments": arguments }),
        );
        r["result"].clone()
    }

    /// `tools/call` qui doit réussir : renvoie sa sortie structurée.
    fn ok(&mut self, name: &str, arguments: Value) -> Value {
        let r = self.tool(name, arguments);
        assert_eq!(r["isError"], false, "{name} : {r}");
        r["structuredContent"].clone()
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        drop(self.input.take());
        let _ = self.child.wait();
    }
}

/// Envoie toutes les lignes d'un fichier, ferme l'entrée et renvoie les réponses par identifiant
/// (le serveur peut s'arrêter avant la fin, par exemple après une poignée de main refusée).
fn replay(name: &str) -> HashMap<i64, Value> {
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
    for l in fixture(name) {
        let _ = writeln!(input, "{l}");
        let _ = input.flush();
        std::thread::sleep(Duration::from_millis(50));
    }
    std::thread::sleep(Duration::from_millis(200));
    drop(input);
    let mut responses = HashMap::new();
    for l in BufReader::new(child.stdout.take().unwrap()).lines() {
        let v: Value = serde_json::from_str(&l.unwrap()).expect("réponse JSON");
        if let Some(id) = v["id"].as_i64() {
            responses.insert(id, v);
        }
    }
    let _ = child.wait();
    responses
}

/// Commandes du registre qui ont un outil MCP : toutes sauf celles réservées à l'interface
/// (S25.10).
fn published(commands: &Value) -> Vec<Value> {
    commands
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| {
            let name = c["name"].as_str().unwrap_or_default();
            !plancraft_commands::recovery::INTERFACE_ONLY.contains(&name)
                && !plancraft_commands::prefs::INTERFACE_ONLY.contains(&name)
                && !plancraft_commands::keymap::INTERFACE_ONLY.contains(&name)
                && !plancraft_commands::assistant::INTERFACE_ONLY.contains(&name)
                && !plancraft_commands::update::INTERFACE_ONLY.contains(&name)
        })
        .cloned()
        .collect()
}

#[test]
fn req01_un_outil_par_commande_avec_ses_schemas() {
    let mut c = Client::start("req01");
    let tools = c.call("tools/list", json!({}))["result"]["tools"].clone();
    let tools = tools.as_array().expect("liste d'outils");
    let commands = c.ok("command.list", json!({}))["commands"].clone();
    let commands = published(&commands);
    assert_eq!(tools.len(), commands.len());
    for (tool, command) in tools.iter().zip(&commands) {
        assert_eq!(tool["name"], command["name"]);
        let d = c.ok("command.describe", json!({ "name": command["name"] }));
        // Une commande à validation (S02.7) ajoute l'argument `confirm`, retiré avant le registre.
        let mut input = tool["inputSchema"].clone();
        if !d["confirms"].as_array().unwrap().is_empty() {
            let props = input["properties"].as_object_mut().unwrap();
            assert!(props.remove("confirm").is_some(), "{}", tool["name"]);
        }
        assert_eq!(input, d["input_schema"], "{}", tool["name"]);
        assert_eq!(tool["outputSchema"], d["output_schema"], "{}", tool["name"]);
        assert!(tool["description"].as_str().is_some_and(|s| !s.is_empty()));
        assert_eq!(
            tool["annotations"]["readOnlyHint"],
            d["kind"] == "read",
            "{}",
            tool["name"]
        );
    }
}

#[test]
fn req02_appel_d_outil_en_premier_message() {
    let mut c = Client::start("req02");
    let r = c.tool("project.new", json!({ "name": "Maison" }));
    assert_eq!(r["isError"], false, "{r}");
    assert!(r["structuredContent"]["doc"].is_string());
    // Le texte reprend le contenu structuré pour les clients qui ne lisent que lui.
    let text = r["content"][0]["text"].as_str().unwrap();
    let parsed: Value = serde_json::from_str(text).unwrap();
    assert_eq!(parsed, r["structuredContent"]);
}

#[test]
fn req03_meta_obligatoire() {
    let mut c = Client::start("req03");
    let r = c.send(&request(1, "tools/list", json!({})));
    assert_eq!(r["error"]["code"], -32602, "{r}");
    let r = c.send(&request(2, "tools/list", json!({ "_meta": {} })));
    assert!(r.get("error").is_some(), "{r}");
    // Le serveur continue de servir les requêtes complètes.
    assert!(c.call("tools/list", json!({}))["result"]["tools"].is_array());
}

#[test]
fn req04_req15_decouverte() {
    let mut c = Client::start("req04");
    let d = c.call("server/discover", json!({}))["result"].clone();
    assert_eq!(d["supportedVersions"], json!([PROTOCOL]));
    assert_eq!(
        d["_meta"]["io.modelcontextprotocol/serverInfo"]["name"],
        "plancraft"
    );
    let caps = d["capabilities"].as_object().unwrap();
    assert!(caps["tools"].is_object());
    assert!(caps["resources"].is_object());
    // REQ-15 : aucune capacité exclue.
    for exclue in ["roots", "sampling", "logging"] {
        assert!(!caps.contains_key(exclue), "{exclue} déclarée : {d}");
    }
    assert!(d["ttlMs"].is_u64());
    assert!(d["cacheScope"].is_string());
}

#[test]
fn req05_autre_version_refusee() {
    let r = replay("version-refusee.jsonl");
    let e = &r[&1]["error"];
    assert_eq!(e["code"], -32022, "{}", r[&1]);
    assert_eq!(e["data"]["supported"], json!([PROTOCOL]));
}

#[test]
fn req02_poignee_de_main_historique_refusee() {
    let r = replay("poignee-de-main.jsonl");
    assert!(!r.is_empty());
    assert!(
        r.values().all(|v| v.get("result").is_none()),
        "poignée de main acceptée : {r:?}"
    );
    assert_eq!(r[&1]["error"]["code"], -32022, "{}", r[&1]);
}

#[test]
fn req09_identifiant_de_document_entre_appels() {
    let mut c = Client::start("req09");
    let doc = c.ok("project.new", json!({ "name": "Maison" }))["doc"].clone();
    let path = c.path("maison.plancraft");
    c.ok("project.save", json!({ "doc": doc, "path": path }));
    c.ok("project.close", json!({ "doc": doc }));

    let opened = c.ok("project.open", json!({ "path": path }))["doc"].clone();
    assert!(opened.is_string());
    let levels = c.ok("level.list", json!({ "doc": opened }))["levels"].clone();
    assert_eq!(levels.as_array().unwrap().len(), 1);
    assert_eq!(levels[0]["name"], "RDC");
}

#[test]
fn req10_listes_en_cache() {
    let mut c = Client::start("req10");
    for method in ["tools/list", "resources/list"] {
        let r = c.call(method, json!({}))["result"].clone();
        assert!(r["ttlMs"].as_u64().is_some_and(|t| t > 0), "{method} : {r}");
        assert_eq!(r["cacheScope"], "public", "{method}");
    }
}

#[test]
fn req11_erreur_structuree_du_registre() {
    let mut c = Client::start("req11");
    // Entrée invalide : champ obligatoire absent.
    let r = c.tool("level.create", json!({ "doc": "d1" }));
    assert_eq!(r["isError"], true, "{r}");
    let e = &r["structuredContent"]["error"];
    assert_eq!(e["code"], "invalid_input");
    assert_eq!(e["message_key"], "error-invalid-input");
    assert!(e["message"].as_str().is_some_and(|m| !m.is_empty()));
    assert!(r["content"][0]["text"].is_string());

    // Objet introuvable.
    let r = c.tool("level.list", json!({ "doc": "d999" }));
    assert_eq!(r["isError"], true);
    assert_eq!(r["structuredContent"]["error"]["code"], "doc_not_found");
    assert_eq!(r["structuredContent"]["error"]["params"]["doc"], "d999");

    // Outil inconnu : erreur de protocole.
    let r = c.call("tools/call", json!({ "name": "wall.fly", "arguments": {} }));
    assert_eq!(r["error"]["code"], -32602, "{r}");
}

#[test]
fn req13_origine_mcp_dans_l_historique() {
    let mut c = Client::start("req13");
    let doc = c.ok("project.new", json!({ "name": "Maison" }))["doc"].clone();
    c.ok(
        "level.create",
        json!({ "doc": doc, "name": "Étage", "kind": "storey",
                "storey_height": 2700, "floor_thickness": 200 }),
    );
    let ops = c.ok("history.list", json!({ "doc": doc }))["ops"].clone();
    let last = ops.as_array().unwrap().last().unwrap().clone();
    assert_eq!(last["command"], "level.create");
    assert_eq!(last["origin"], "mcp");
}

#[test]
fn ressources_catalogue_et_schema() {
    let mut c = Client::start("ressources");
    let list = c.call("resources/list", json!({}))["result"]["resources"].clone();
    let uris: Vec<&str> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["uri"].as_str().unwrap())
        .collect();
    assert_eq!(
        uris,
        [
            "plancraft://commands",
            "plancraft://schema/project",
            "plancraft://instructions",
            "plancraft://guides/trace-from-plan",
            // Vue du projet, extension MCP Apps (S02.8).
            "ui://plancraft/view"
        ]
    );

    let r = c.call("resources/read", json!({ "uri": "plancraft://commands" }));
    let text = r["result"]["contents"][0]["text"].as_str().unwrap();
    let catalogue: Value = serde_json::from_str(text).unwrap();
    let names: Vec<&str> = catalogue["commands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"level.create"));
    assert!(catalogue["commands"][0]["summary"].is_string());

    let r = c.call(
        "resources/read",
        json!({ "uri": "plancraft://schema/project" }),
    );
    let text = r["result"]["contents"][0]["text"].as_str().unwrap();
    let schema: Value = serde_json::from_str(text).unwrap();
    assert!(schema["$schema"].as_str().unwrap().contains("2020-12"));

    // S13.1/REQ-09 : procédure de décalque en français.
    let r = c.call(
        "resources/read",
        json!({ "uri": "plancraft://guides/trace-from-plan" }),
    );
    let guide = &r["result"]["contents"][0];
    assert_eq!(guide["mimeType"], "text/markdown", "{r}");
    let text = guide["text"].as_str().unwrap();
    assert!(text.starts_with("# Décalquer un plan existant"), "{text}");
    for step in [
        "underlay.calibrate",
        "underlay.detect_lines",
        "wall.create",
        "model.compare",
    ] {
        assert!(text.contains(step), "étape {step} absente du guide");
    }

    let r = c.call("resources/read", json!({ "uri": "plancraft://rien" }));
    // 2026-07-28 : ressource introuvable = paramètres invalides.
    assert_eq!(r["error"]["code"], -32602, "{r}");
}

#[test]
fn req06_fin_normale_a_la_fermeture_de_l_entree() {
    let mut c = Client::start("req06");
    assert!(c.call("tools/list", json!({}))["result"].is_object());
    drop(c.input.take());
    let status = c.child.wait().unwrap();
    assert!(status.success(), "{status:?}");
}

/// S18.1/REQ-08 : explication d'une règle par l'outil MCP.
#[test]
fn s18_1_req08_explication_de_regle() {
    let mut c = Client::start("s18_1");
    let out = c.ok("rules.explain", json!({ "id": "fr.surface.habitable" }));
    assert_eq!(out["source"]["article"], "R156-1");
    assert_eq!(out["parameters"]["min_height"]["value"], 1800);
    assert_eq!(out["status"], "verified");
    assert!(!out["summary"].as_str().unwrap().is_empty());
}

/// S23.1/REQ-07, REQ-10 : packs listés par l'outil MCP, pack chargé à chaud sans redémarrer.
#[test]
fn s23_1_packs_de_regles() {
    let mut c = Client::start("s23_1");
    let out = c.ok("rules.packs.list", json!({}));
    let fr = out["packs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["jurisdiction"] == "FR")
        .expect("pack FR listé")
        .clone();
    assert!(fr["version"].as_str().is_some_and(|v| !v.is_empty()));
    assert_eq!(fr["rules"], 54);
    assert!(fr["verified"].as_u64().unwrap() >= 1);
    let xx = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../plancraft-rules/tests/data/packs/xx"
    );
    let out = c.ok("rules.packs.load", json!({ "path": xx }));
    assert_eq!(out, json!({"jurisdiction": "XX", "rules": 1}));
    let out = c.ok("rules.list", json!({ "country": "XX" }));
    assert_eq!(out["rules"][0]["id"], "xx.surface.min_height");
    assert_eq!(out["rules"][0]["jurisdiction"], "XX");
    // Deuxième chargement : conflit, jamais de choix implicite.
    let r = c.tool("rules.packs.load", json!({ "path": xx }));
    assert_eq!(r["isError"], true);
    assert_eq!(r["structuredContent"]["error"]["code"], "pack_conflict");
}

/// S02.4/REQ-10 : `view.render` par MCP rend un contenu image PNG.
#[test]
fn s02_4_req10_rendu_en_contenu_image() {
    let mut c = Client::start("s02_4");
    let doc = c.ok("project.new", json!({ "name": "Maison" }))["doc"].clone();
    let level = c.ok("level.list", json!({ "doc": doc }))["levels"][0]["level_id"].clone();
    c.ok(
        "wall.create",
        json!({ "doc": doc, "level_id": level, "points": [[0, 0], [4000, 0], [4000, 3000]], "thickness": 200 }),
    );
    let r = c.tool(
        "view.render",
        json!({ "doc": doc, "width": 320, "height": 240 }),
    );
    if r["isError"] == true
        && r["structuredContent"]["error"]["code"] == "render_unavailable"
        && std::env::var_os("PLANCRAFT_REQUIRE_GPU").is_none()
    {
        return;
    }
    assert_eq!(r["isError"], false, "{r}");
    assert_eq!(r["content"][0]["type"], "image");
    assert_eq!(r["content"][0]["mimeType"], "image/png");
    let data = r["content"][0]["data"].as_str().unwrap();
    assert_eq!(data, r["structuredContent"]["png_base64"].as_str().unwrap());
    assert_eq!(r["structuredContent"]["width"], 320);
}

/// S12.8/REQ-06 : `io.formats.list` par MCP renvoie le registre, filtrable par sens.
#[test]
fn s12_8_req06_liste_des_formats() {
    let mut c = Client::start("s12_8");
    let all = c.ok("io.formats.list", json!({}))["formats"].clone();
    let all = all.as_array().unwrap();
    assert_eq!(all.len(), plancraft_io::formats().len());
    let gltf = all.iter().find(|f| f["id"] == "gltf").unwrap();
    assert_eq!(gltf["version"], "glTF 2.0");
    assert_eq!(gltf["level"], "partial");
    for key in [
        "name",
        "direction",
        "missing",
        "extension",
        "library",
        "license",
    ] {
        assert!(gltf.get(key).is_some(), "{key} absent");
    }
    let write = c.ok("io.formats.list", json!({ "direction": "write" }))["formats"].clone();
    let write = write.as_array().unwrap();
    assert!(write.iter().all(|f| f["direction"] != "read"));
    assert!(write.iter().any(|f| f["id"] == "pdf"));
    assert!(!write.iter().any(|f| f["id"] == "e57"));
}

/// S22.1/REQ-08 : `i18n.catalog` par MCP renvoie les messages d'une langue et sa complétude.
#[test]
fn s22_1_req08_catalogue_de_messages() {
    let mut c = Client::start("s22_1");
    let en = c.ok("i18n.catalog", json!({ "lang": "en" }));
    assert_eq!(en["lang"], "en");
    let completeness = en["completeness"].as_f64().unwrap();
    assert!((0.0..=1.0).contains(&completeness), "{completeness}");
    assert_eq!(en["messages"]["room-default-name"], "Room {$n}");
    let fr = c.ok("i18n.catalog", json!({ "lang": "fr" }));
    assert_eq!(fr["completeness"], 1.0);
    let r = c.tool("i18n.catalog", json!({ "lang": "xx" }));
    assert_eq!(r["isError"], true);
    assert_eq!(r["structuredContent"]["error"]["code"], "unknown_language");
    assert!(r["structuredContent"]["error"]["message"]
        .as_str()
        .is_some_and(|m| m.contains("xx")));
}

/// S14.3/REQ-08 : en mode simple, le serveur MCP expose toujours toutes les commandes, avec
/// leurs marques de mode.
#[test]
fn s14_3_req08_toutes_les_commandes_en_mode_simple() {
    let mut c = Client::start("s14_3");
    assert_eq!(
        c.ok("mode.set", json!({"mode": "simple"}))["mode"],
        "simple"
    );
    assert_eq!(c.ok("mode.get", json!({}))["mode"], "simple");
    let tools = c.call("tools/list", json!({}))["result"]["tools"].clone();
    let tools = tools.as_array().unwrap();
    let commands = c.ok("command.list", json!({}))["commands"].clone();
    assert_eq!(tools.len(), published(&commands).len());
    let section = tools
        .iter()
        .find(|t| t["name"] == "section.create")
        .unwrap();
    assert_eq!(section["inputSchema"]["x-plancraft-mode"], "advanced");
    let wall = tools.iter().find(|t| t["name"] == "wall.update").unwrap();
    assert_eq!(
        wall["inputSchema"]["properties"]["alignment"]["x-plancraft-mode"],
        "advanced"
    );
}

/// S05.4/REQ-06 : `decency.check` par l'outil MCP, rapport par logement et par pièce.
#[test]
fn s05_4_req06_controle_de_decence() {
    let mut c = Client::start("s05_4");
    let doc = c.ok("project.new", json!({ "name": "Studio", "country": "FR" }))["doc"].clone();
    let level = c.ok("level.list", json!({ "doc": doc }))["levels"][0]["level_id"].clone();
    c.ok(
        "wall.create",
        json!({ "doc": doc, "level_id": level, "closed": true, "thickness": 200,
                "points": [[-100, -100], [3100, -100], [3100, 3300], [-100, 3300]] }),
    );
    let out = c.ok("decency.check", json!({ "doc": doc }));
    assert_eq!(out["rule_ids"][0], "fr.decence.main_room");
    let d = &out["dwellings"][0];
    assert_eq!(d["ok"], true);
    let crit = &d["rooms"][0]["criteria"];
    assert_eq!(crit[0]["key"], "area");
    assert!((crit[0]["measured"].as_f64().unwrap() - 9.6).abs() < 1e-6);
    assert_eq!(crit[0]["threshold"], 9.0);
}
