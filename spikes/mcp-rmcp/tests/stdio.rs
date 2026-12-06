//! S00.11 : rejoue des requêtes JSON-RPC sur le binaire en stdio et vérifie les réponses.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::time::Duration;

use serde_json::Value;

const PROTOCOLE: &str = "2026-07-28";

/// Envoie les lignes du fichier, attend, ferme stdin et renvoie les réponses par id + le code de sortie.
fn rejouer(fixture: &str) -> (HashMap<i64, Value>, Option<i32>) {
    let chemin = format!("{}/tests/fixtures/{fixture}", env!("CARGO_MANIFEST_DIR"));
    let lignes = std::fs::read_to_string(chemin).expect("fixture");
    let mut enfant = Command::new(env!("CARGO_BIN_EXE_spike-mcp-rmcp"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("lancement du serveur");
    let mut entree = enfant.stdin.take().unwrap();
    for l in lignes.lines().filter(|l| !l.trim().is_empty()) {
        // Le serveur peut s'arrêter avant la fin (refus de la poignée de main) : on ignore l'erreur.
        let _ = writeln!(entree, "{l}");
        let _ = entree.flush();
        std::thread::sleep(Duration::from_millis(50));
    }
    std::thread::sleep(Duration::from_millis(300));
    drop(entree);
    let sortie = enfant.stdout.take().unwrap();
    let mut reponses = HashMap::new();
    for l in BufReader::new(sortie).lines() {
        let v: Value = serde_json::from_str(&l.unwrap()).expect("réponse JSON");
        assert_eq!(v["jsonrpc"], "2.0");
        if let Some(id) = v["id"].as_i64() {
            reponses.insert(id, v);
        }
    }
    let code = enfant.wait().unwrap().code();
    (reponses, code)
}

#[test]
fn req01_02_03_04_sequence_sans_etat() {
    let (r, _) = rejouer("sequence.jsonl");

    // REQ-01 : server/discover renvoie les informations et la seule version 2026-07-28.
    let d = &r[&1]["result"];
    assert_eq!(d["supportedVersions"], serde_json::json!([PROTOCOLE]));
    assert_eq!(
        d["_meta"]["io.modelcontextprotocol/serverInfo"]["name"],
        "plancraft-spike-mcp"
    );
    assert!(d["capabilities"]["tools"].is_object());

    // REQ-02 : outil echo listé avec schémas d'entrée et de sortie, puis exécuté.
    let outils = r[&2]["result"]["tools"].as_array().unwrap();
    let echo = outils.iter().find(|t| t["name"] == "echo").expect("echo");
    assert_eq!(
        echo["inputSchema"]["required"],
        serde_json::json!(["texte"])
    );
    assert_eq!(
        echo["outputSchema"]["required"],
        serde_json::json!(["texte", "longueur"])
    );
    let appel = &r[&3]["result"];
    assert_eq!(appel["isError"], false);
    assert_eq!(appel["structuredContent"]["texte"], "Pièce 12 m²");
    assert_eq!(appel["structuredContent"]["longueur"], 11);

    // REQ-03 : toute autre version est refusée (code -32022, version supportée indiquée).
    let e = &r[&4]["error"];
    assert_eq!(e["code"], -32022);
    assert_eq!(e["data"]["supported"], serde_json::json!([PROTOCOLE]));
    // Requête sans _meta : refusée, chaque requête doit porter son contexte (sans état).
    assert_eq!(r[&5]["error"]["code"], -32602);

    // REQ-04 : poignée de main historique refusée en cours de route…
    assert!(
        r[&6].get("result").is_none(),
        "poignée de main acceptée : {}",
        r[&6]
    );
    assert_eq!(r[&6]["error"]["code"], -32022);
    // … et les requêtes suivantes restent servies.
    assert!(r[&7]["result"]["tools"].is_array());
}

#[test]
fn req04_poignee_de_main_en_premier_refusee() {
    let (r, _) = rejouer("poignee-de-main-en-premier.jsonl");
    let e = &r[&1]["error"];
    assert_eq!(e["code"], -32022, "{}", r[&1]);
    // Aucune réponse positive à une poignée de main, même en annonçant 2026-07-28.
    assert!(r.values().all(|v| v.get("result").is_none()), "{r:?}");
}
