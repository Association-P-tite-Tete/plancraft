//! S22.7 : réponses MCP dans la langue demandée (tableau « Vérification »).

mod common;

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

use common::{meta, request, TempDir};
use serde_json::{json, Value};

/// Requête avec `_meta` complet, plus la langue demandée si `locale` est donnée.
fn params(params: Value, locale: Option<&str>) -> Value {
    let mut m = meta();
    if let Some(l) = locale {
        m["io.plancraft/locale"] = l.into();
    }
    let mut p = params;
    p["_meta"] = m;
    p
}

/// Lance `plancraft-cli mcp` (langue de l'utilisateur `lang`), envoie les requêtes et renvoie
/// leurs réponses dans l'ordre.
fn exchange(name: &str, lang: Option<&str>, calls: &[(&str, Value)]) -> Vec<Value> {
    let dir = TempDir::new(name);
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_plancraft-cli"));
    if let Some(l) = lang {
        cmd.args(["--lang", l]);
    }
    let mut child = cmd
        .arg("mcp")
        .env("PLANCRAFT_DATA_DIR", dir.0.join("donnees"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("lancement du serveur");
    let mut input = child.stdin.take().unwrap();
    for (i, (method, p)) in calls.iter().enumerate() {
        let line = serde_json::to_string(&request(i as i64 + 1, method, p.clone())).unwrap();
        writeln!(input, "{line}").unwrap();
    }
    drop(input);
    let mut out = vec![Value::Null; calls.len()];
    for l in BufReader::new(child.stdout.take().unwrap()).lines() {
        let v: Value = serde_json::from_str(&l.unwrap()).expect("réponse JSON");
        if let Some(id) = v["id"].as_i64() {
            out[id as usize - 1] = v;
        }
    }
    child.wait().unwrap();
    out
}

fn tools(r: &Value) -> Vec<(String, String, Value)> {
    r["result"]["tools"]
        .as_array()
        .expect("liste d'outils")
        .iter()
        .map(|t| {
            (
                t["name"].as_str().unwrap().to_owned(),
                t["description"].as_str().unwrap_or_default().to_owned(),
                t["inputSchema"]["properties"].clone(),
            )
        })
        .collect()
}

fn description<'a>(list: &'a [(String, String, Value)], name: &str) -> &'a str {
    &list.iter().find(|t| t.0 == name).unwrap().1
}

/// REQ-01, REQ-02, REQ-03, REQ-06 : descriptions dans la langue demandée, français sans langue
/// ou avec une langue non livrée ; noms d'outils et de paramètres identiques.
#[test]
fn req01_req02_req03_req06_descriptions_traduites_noms_stables() {
    let r = exchange(
        "s22_7_liste",
        None,
        &[
            ("tools/list", params(json!({}), Some("en"))),
            ("tools/list", params(json!({}), None)),
            ("tools/list", params(json!({}), Some("fr-CA"))),
            ("tools/list", params(json!({}), Some("xx"))),
            ("tools/list", params(json!({}), Some("en-GB"))),
        ],
    );
    let en = tools(&r[0]);
    let default = tools(&r[1]);
    let fr = tools(&r[2]);
    let unknown = tools(&r[3]);
    assert_eq!(
        description(&en, "project.new"),
        "Creates a project with one ground-floor level (\"RDC\") and opens it in the workspace."
    );
    assert_eq!(
        description(&default, "project.new"),
        "Crée un projet d'un niveau « RDC » et l'ouvre dans l'espace de travail."
    );
    assert_eq!(fr, default);
    assert_eq!(unknown, default, "langue non livrée : français (REQ-06)");
    assert_eq!(tools(&r[4]), en);
    // REQ-03 : mêmes outils, mêmes paramètres, dans le même ordre.
    let names = |l: &[(String, String, Value)]| -> Vec<(String, Vec<String>)> {
        l.iter()
            .map(|t| {
                let keys = t.2.as_object().map(|o| o.keys().cloned().collect());
                (t.0.clone(), keys.unwrap_or_default())
            })
            .collect()
    };
    assert_eq!(names(&en), names(&fr));
    // Toutes les descriptions anglaises sont traduites (aucun repli sur le français).
    let same: Vec<&str> = en
        .iter()
        .zip(&fr)
        .filter(|(e, f)| e.1 == f.1)
        .map(|(e, _)| e.0.as_str())
        .collect();
    assert!(same.is_empty(), "descriptions non traduites : {same:?}");
}

/// REQ-02 : sans langue dans la requête, la langue de l'utilisateur (`--lang`).
#[test]
fn req02_langue_de_l_utilisateur() {
    let r = exchange(
        "s22_7_defaut",
        Some("en"),
        &[
            ("tools/list", params(json!({}), None)),
            ("tools/list", params(json!({}), Some("fr"))),
        ],
    );
    assert!(description(&tools(&r[0]), "project.new").starts_with("Creates a project"));
    assert!(description(&tools(&r[1]), "project.new").starts_with("Crée un projet"));
}

/// REQ-04 : message d'erreur traduit, code inchangé.
#[test]
fn req04_erreurs_traduites() {
    let call = json!({ "name": "level.list", "arguments": { "doc": "d999" } });
    let r = exchange(
        "s22_7_erreurs",
        None,
        &[
            ("tools/call", params(call.clone(), Some("en"))),
            ("tools/call", params(call, None)),
            (
                "tools/call",
                params(json!({ "name": "wall.fly", "arguments": {} }), Some("en")),
            ),
        ],
    );
    let en = &r[0]["result"]["structuredContent"]["error"];
    let fr = &r[1]["result"]["structuredContent"]["error"];
    assert_eq!(en["code"], "doc_not_found");
    assert_eq!(fr["code"], "doc_not_found");
    assert_eq!(en["message"], "Document \"d999\" is not open.");
    assert_eq!(fr["message"], "Le document « d999 » n'est pas ouvert.");
    assert_eq!(r[0]["result"]["isError"], true);
    // Outil inconnu : erreur de protocole, message traduit.
    assert_eq!(r[2]["error"]["message"], "unknown tool: wall.fly");
    assert_eq!(r[2]["error"]["data"]["code"], "command_not_found");
}

/// REQ-05 : la consigne de l'agent demande de répondre dans la langue de l'utilisateur, en
/// français et en anglais (ressource et `server/discover`).
#[test]
fn req05_consigne_de_l_agent() {
    let read = json!({ "uri": "plancraft://instructions" });
    let r = exchange(
        "s22_7_consigne",
        None,
        &[
            ("resources/read", params(read.clone(), None)),
            ("resources/read", params(read, Some("en"))),
            ("resources/list", params(json!({}), Some("en"))),
            ("server/discover", params(json!({}), None)),
        ],
    );
    let text = |i: usize| {
        r[i]["result"]["contents"][0]["text"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    assert!(
        text(0).contains("Réponds à l'utilisateur dans sa langue"),
        "{}",
        text(0)
    );
    assert!(
        text(1).contains("Answer the user in their language"),
        "{}",
        text(1)
    );
    assert!(text(1).contains("io.plancraft/locale"));
    let titles: Vec<&str> = r[2]["result"]["resources"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|x| x["title"].as_str())
        .collect();
    assert!(
        titles.contains(&"Instructions for the assistant"),
        "{titles:?}"
    );
    let discover = serde_json::to_string(&r[3]["result"]).unwrap();
    assert!(
        discover.contains("Réponds à l'utilisateur dans sa langue"),
        "{discover}"
    );
}
