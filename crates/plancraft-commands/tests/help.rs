//! Tests de la story S25.4 : aide contextuelle (`help.topic`, `help.search`, correspondance des
//! outils et panneaux avec le guide).

use std::sync::Arc;

use plancraft_commands::help::{self, PANEL_HELP};
use plancraft_commands::tools::TOOLS;
use plancraft_commands::{registry, Env, Workspace};
use serde_json::{json, Value};

struct TestEnv;
impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        1_797_500_000_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        [7; 10]
    }
}

fn run(name: &str, input: Value) -> Result<Value, String> {
    let mut ws = Workspace::new(Arc::new(TestEnv));
    registry()
        .execute(name, input, &mut ws)
        .map(|o| o.output)
        .map_err(|e| e.code.to_string())
}

/// REQ-01 : l'outil Mur ouvre la page « Tracer des murs », en HTML.
#[test]
fn req01_page_de_l_outil_mur() {
    let out = run("help.topic", json!({"id": "tool:wall"})).unwrap();
    assert_eq!(out["help_id"], "guide.walls");
    assert_eq!(out["title"], "Tracer des murs");
    let html = out["html"].as_str().unwrap();
    assert!(html.contains("<h2>"), "{html}");
    // Libellés traduits, liens internes vers l'aide, aucun script.
    assert!(!html.contains("{{t:"), "{html}");
    assert!(html.contains("href=\"help:guide.openings\""), "{html}");
    assert!(!html.contains("<script"));
    // Commande et panneau désignés aussi.
    let out = run("help.topic", json!({"id": "command:wall.create"})).unwrap();
    assert_eq!(out["help_id"], "guide.walls");
    let out = run("help.topic", json!({"id": "panel:rail"})).unwrap();
    assert_eq!(out["help_id"], "guide.start");
}

/// REQ-03 : page dans la langue de l'interface, sinon en français.
#[test]
fn req03_langue_de_l_interface() {
    let en = run(
        "help.topic",
        json!({"id": "tool:wall", "language": "en-GB"}),
    )
    .unwrap();
    assert_eq!(en["language"], "en");
    assert_ne!(en["title"], "Tracer des murs");
    let de = run("help.topic", json!({"id": "tool:wall", "language": "de"})).unwrap();
    assert_eq!(de["language"], "fr");
    assert_eq!(de["title"], "Tracer des murs");
}

/// REQ-04 : les captures sont intégrées à la page (aucune requête réseau).
#[test]
fn req04_captures_integrees() {
    let html = run("help.topic", json!({"id": "tool:wall"})).unwrap()["html"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(html.contains("src=\"data:image/png;base64,"), "{html}");
    assert!(!html.contains("src=\"/guide/"), "{html}");
}

/// REQ-05 : chaque outil et chaque panneau déclarés ont une page dans chaque langue du guide ;
/// chaque `help_id` est unique dans sa langue.
#[test]
fn req05_correspondance_complete() {
    let ids = help::help_ids();
    assert!(ids.contains_key("fr") && ids.contains_key("en"), "{ids:?}");
    for (lang, list) in &ids {
        let mut sorted = list.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), list.len(), "help_id en double ({lang})");
    }
    for t in TOOLS {
        let id = help::tool_help_id(t);
        for (lang, list) in &ids {
            assert!(list.contains(&id), "outil {} : {id} absent ({lang})", t.id);
        }
    }
    for (panel, id) in PANEL_HELP {
        for (lang, list) in &ids {
            assert!(list.contains(id), "panneau {panel} : {id} absent ({lang})");
        }
    }
    // Panneaux déclarés (S24.2) : leur `help_id` existe dans chaque langue.
    for p in plancraft_commands::ui_layout::declared() {
        for (lang, list) in &ids {
            assert!(
                list.contains(&p.help_id.as_str()),
                "panneau déclaré {} : {} absent ({lang})",
                p.id,
                p.help_id
            );
        }
        let out = run("help.topic", json!({"id": format!("panel:{}", p.id)})).unwrap();
        assert_eq!(out["help_id"], p.help_id.as_str());
    }
}

/// REQ-02 : F1 ouvre l'aide de l'outil actif, sinon du panneau qui a le focus, sinon le
/// sommaire (`help.context`).
#[test]
fn req02_aide_du_contexte() {
    let reg = registry();
    let mut ws = Workspace::new(Arc::new(TestEnv));
    let ctx =
        |ws: &mut Workspace, input: Value| reg.execute("help.context", input, ws).unwrap().output;

    // Rien d'actif : sommaire, même avec un panneau inconnu.
    let out = ctx(&mut ws, json!({}));
    assert_eq!(out["topic"], "guide.index");
    assert_eq!(out["help_id"], "guide.index");
    assert_eq!(
        ctx(&mut ws, json!({"panel": "absent"}))["topic"],
        "guide.index"
    );

    // Panneau qui a le focus.
    let out = ctx(&mut ws, json!({"panel": "sheets"}));
    assert_eq!(out["topic"], "panel:sheets");
    assert_eq!(out["help_id"], "guide.sheets");

    // L'outil actif passe avant le panneau ; la sélection ne compte pas.
    reg.execute("tool.set", json!({"tool": "select"}), &mut ws)
        .unwrap();
    assert_eq!(
        ctx(&mut ws, json!({"panel": "sheets"}))["topic"],
        "panel:sheets"
    );
    reg.execute("tool.set", json!({"tool": "wall"}), &mut ws)
        .unwrap();
    let out = ctx(&mut ws, json!({"panel": "sheets", "language": "en"}));
    assert_eq!(out["topic"], "tool:wall");
    assert_eq!(out["help_id"], "guide.walls");
    assert_eq!(out["language"], "en");
    assert!(out["html"].as_str().unwrap().contains("<h2>"));
}

/// REQ-06 : la recherche « cote » met la page de cotation en tête, avec un extrait.
#[test]
fn req06_recherche() {
    let out = run("help.search", json!({"text": "cote"})).unwrap();
    let results = out["results"].as_array().unwrap();
    assert!(!results.is_empty() && results.len() <= 10);
    assert_eq!(results[0]["help_id"], "guide.dimensions", "{out}");
    assert!(!results[0]["excerpt"].as_str().unwrap().is_empty());
    let scores: Vec<u64> = results
        .iter()
        .map(|r| r["score"].as_u64().unwrap())
        .collect();
    assert!(scores.windows(2).all(|w| w[0] >= w[1]), "{scores:?}");
    let out = run("help.search", json!({"text": "mur", "limit": 2})).unwrap();
    assert!(out["results"].as_array().unwrap().len() <= 2);
    assert_eq!(
        run("help.search", json!({"text": "mur", "limit": 21})).unwrap_err(),
        "invalid_input"
    );
    assert_eq!(
        run("help.search", json!({"text": "  "})).unwrap_err(),
        "invalid_input"
    );
}

/// Aucune balise de libellé ni lien mort : extraits de recherche et pages, dans chaque langue.
#[test]
fn textes_et_liens_affichables() {
    for (lang, ids) in help::help_ids() {
        for id in ids {
            let out = run("help.topic", json!({"id": id, "language": lang})).unwrap();
            let html = out["html"].as_str().unwrap();
            assert!(
                !html.contains(".md\"") && !html.contains(".md#"),
                "{lang}/{id}"
            );
        }
        for text in ["panneau", "panel", "niveau", "level"] {
            let input = json!({"text": text, "language": lang, "limit": 20});
            let out = run("help.search", input).unwrap().to_string();
            assert!(!out.contains("{{t:"), "{lang} {text} : {out}");
        }
    }
    let page = run("help.topic", json!({"id": "guide.shortcuts"})).unwrap();
    let html = page["html"].as_str().unwrap();
    assert!(html.contains("href=\"help:guide.start#"), "{html}");
}

/// REQ-07 : sujet inconnu.
#[test]
fn req07_sujet_inconnu() {
    for id in [
        "tool:absent",
        "panel:absent",
        "command:nope.nope",
        "guide.absent",
    ] {
        assert_eq!(
            run("help.topic", json!({"id": id})).unwrap_err(),
            "help_not_found",
            "{id}"
        );
    }
}

/// REQ-08 : lien vers la même page du guide en ligne.
#[test]
fn req08_lien_en_ligne() {
    let fr = run("help.topic", json!({"id": "guide.walls"})).unwrap();
    assert_eq!(fr["url"], "https://plancraft.ptitetete.org/guide/murs/");
    assert!(fr["html"]
        .as_str()
        .unwrap()
        .contains("href=\"https://plancraft.ptitetete.org/guide/murs/\""));
    let en = run("help.topic", json!({"id": "murs", "language": "en"})).unwrap();
    assert_eq!(en["url"], "https://plancraft.ptitetete.org/en/guide/murs/");
    let index = run("help.topic", json!({"id": "guide.index"})).unwrap();
    assert_eq!(index["url"], "https://plancraft.ptitetete.org/guide/");
}

/// REQ-09 : première phrase de l'aide d'un outil, pour son infobulle.
#[test]
fn req09_phrase_de_l_infobulle() {
    let wall = TOOLS.iter().find(|t| t.id == "wall").unwrap();
    let s = help::tool_summary(wall, "fr").unwrap();
    assert!(!s.is_empty() && s.len() < 300, "{s}");
}
