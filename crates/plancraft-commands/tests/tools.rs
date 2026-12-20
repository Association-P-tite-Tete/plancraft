//! Tests de la story S14.9 : outils déclarés au registre (métier, icône, rang, niveau).

use std::sync::Arc;

use plancraft_commands::mode::Mode;
use plancraft_commands::tools::{ToolSpec, TOOLS, TRADES};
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

fn list(input: Value) -> Result<Value, (String, String)> {
    let mut ws = Workspace::new(Arc::new(TestEnv));
    registry()
        .execute("command.list", input, &mut ws)
        .map(|r| r.output)
        .map_err(|e| (e.code, e.path))
}

#[test]
fn req01_le_mur_declare_son_metier_et_son_icone() {
    let reg = registry();
    let tools = reg.tools_of("wall.create");
    assert_eq!(tools.len(), 1);
    let wall = &tools[0];
    assert_eq!(wall.id, "wall");
    assert_eq!(wall.trade, "structure");
    assert_eq!(wall.icon, "wall");
    assert_eq!(wall.level, Mode::Simple);
    assert_eq!(wall.shortcut.as_deref(), Some("M"));
}

#[test]
fn req01_chaque_outil_vise_une_commande_existante() {
    let reg = registry();
    let names = reg.names();
    for t in TOOLS {
        assert!(names.contains(&t.command), "{} → {}", t.id, t.command);
    }
    assert_eq!(reg.tools().count(), TOOLS.len());
}

#[test]
fn req02_filtre_par_metier() {
    let out = list(json!({"trade": "openings"})).unwrap();
    let commands = out["commands"].as_array().unwrap();
    let names: Vec<&str> = commands
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["door.place", "window.place"]);
    let window = &commands[1];
    let ids: Vec<&str> = window["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["window", "frenchdoor"]);
    assert_eq!(window["tools"][0]["defaults"], json!({"kind": "double"}));
    assert_eq!(window["tools"][0]["trade"], "openings");
}

#[test]
fn req02_sans_filtre_les_commandes_sans_outil_restent_listees() {
    let out = list(json!({})).unwrap();
    let commands = out["commands"].as_array().unwrap();
    let describe = commands
        .iter()
        .find(|c| c["name"] == "command.describe")
        .unwrap();
    assert!(describe.get("tools").is_none());
    let wall = commands
        .iter()
        .find(|c| c["name"] == "wall.create")
        .unwrap();
    assert_eq!(wall["tools"][0]["icon"], "wall");
}

#[test]
fn req02_metier_inconnu_refuse() {
    let err = list(json!({"trade": "inconnu"})).unwrap_err();
    assert_eq!(err, ("invalid_input".to_owned(), "/trade".to_owned()));
}

#[test]
fn req07_metier_inconnu_bloque_la_declaration() {
    let mut reg = registry();
    let spec = ToolSpec {
        id: "essai",
        command: "wall.create",
        trade: "inconnu",
        icon: "wall",
        rank: 1,
        level: Mode::Simple,
        shortcut: None,
        defaults: "",
    };
    let err = reg.declare_tools(&[spec]).unwrap_err();
    assert_eq!(err.code, "unknown_trade");
    assert_eq!(err.params["command"], "wall.create");
    assert_eq!(err.params["tool"], "essai");
}

#[test]
fn req07_icone_absente_et_doublon_refuses() {
    let base = ToolSpec {
        id: "essai",
        command: "wall.create",
        trade: "structure",
        icon: "pas_une_icone",
        rank: 1,
        level: Mode::Simple,
        shortcut: None,
        defaults: "",
    };
    let mut reg = registry();
    assert_eq!(reg.declare_tools(&[base]).unwrap_err().code, "unknown_icon");
    let ok = ToolSpec {
        icon: "wall",
        ..base
    };
    assert_eq!(
        reg.declare_tools(&[ok, ok]).unwrap_err().code,
        "tool_duplicate"
    );
    let absent = ToolSpec {
        command: "pas.une_commande",
        ..ok
    };
    let err = reg.declare_tools(&[absent]).unwrap_err();
    assert_eq!(err.code, "command_not_found");
}

#[test]
fn metiers_dans_l_ordre_des_jetons() {
    // Ordre du fichier (serde_json trie les clés) : on lit le bloc `trade` tel quel.
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../design/tokens.json"
    ))
    .unwrap();
    let start = text.find("\"trade\": {").unwrap();
    let block = &text[start + 10..];
    let block = &block[..block.find("\n  }").unwrap()];
    let keys: Vec<&str> = block
        .lines()
        .filter_map(|l| l.trim().strip_prefix('"'))
        .filter_map(|l| l.split('"').next())
        .collect();
    assert_eq!(keys, TRADES);
}

#[test]
fn niveaux_coherents_avec_les_marques_et_les_profils() {
    use plancraft_commands::mode;
    for t in TOOLS {
        // Un outil simple n'appelle pas une commande marquée avancée.
        if t.level == Mode::Simple {
            assert_ne!(
                mode::command_mark(t.command),
                Some(Mode::Advanced),
                "{}",
                t.id
            );
        }
        // Un outil aussi connu des profils (S14.3) y a le même niveau.
        if mode::tool_command(t.id).is_some() {
            assert_eq!(mode::tool_command(t.id), Some(t.command), "{}", t.id);
            let simple = mode::profile_data(Mode::Simple)
                .tools
                .iter()
                .any(|x| x == t.id);
            assert_eq!(simple, t.level == Mode::Simple, "{}", t.id);
        }
    }
}

#[test]
fn chaque_metier_a_sa_pastille() {
    let icons = plancraft_commands::icon::icons();
    for trade in TRADES {
        let id = plancraft_commands::tools::trade_icon(trade).unwrap();
        let icon = icons.iter().find(|i| i.id == id).unwrap();
        assert_eq!(
            icon.style,
            plancraft_commands::icon::IconStyle::Pastille,
            "{trade}"
        );
    }
}
