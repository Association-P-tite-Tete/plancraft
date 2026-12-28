//! Tests de la story S14.9 : outils déclarés au registre (métier, icône, rang, niveau).

use std::sync::Arc;

use plancraft_commands::mode::Mode;
use plancraft_commands::tools::{Gesture, ToolSpec, TOOLS, TRADES};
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
    // S24.4 : ouverture libre et niche rejoignent le métier.
    assert_eq!(
        names,
        [
            "door.place",
            "niche.place",
            "opening.free.place",
            "window.place"
        ]
    );
    let window = &commands[3];
    let ids: Vec<&str> = window["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["window", "frenchdoor"]);
    assert_eq!(window["tools"][0]["defaults"]["kind"], "double");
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
        gesture: Gesture::Polyline,
        host: None,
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
        gesture: Gesture::Polyline,
        host: None,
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

/// S24.1/REQ-01 : chaque outil déclare un geste connu, dont les champs sont dans le schéma de sa
/// commande ; un geste sans ses champs bloque la déclaration.
#[test]
fn s24_1_req01_chaque_outil_a_un_geste() {
    let reg = registry();
    for (command, t) in reg.tools() {
        if t.gesture != Gesture::Apply {
            assert!(!t.fills.is_empty(), "{} ({command}) sans champ", t.id);
        }
        if t.gesture == Gesture::Host {
            let host = t.host.as_deref().expect("hôte");
            if host == "face" {
                // S24.14 : la face visée, en cible ou en objet et face nommée.
                assert!(
                    t.fills == ["target"] || t.fills == ["object_id", "face"],
                    "{} : {:?}",
                    t.id,
                    t.fills
                );
            } else if command == "hvac.place" {
                // S24.20 : hôte composé et point cliqué.
                assert_eq!(t.fills, ["host.wall_id", "position"], "{}", t.id);
            } else if command == "elevation.create" {
                // Côté et endroit visés : un mur peut border plusieurs pièces.
                assert_eq!(t.fills, ["wall_id", "side", "wall_offset"], "{}", t.id);
            } else {
                // Position le long de l'hôte, ou côté visé (doublage, élévation d'un mur), facultatifs.
                // Mur cible d'un autre mur (`to_wall_id`), point de coupe `at` (S03.11).
                // Liste où entre l'objet visé (`room_ids`, S15.15).
                let ids = [
                    format!("{host}_id"),
                    format!("to_{host}_id"),
                    format!("{host}_ids"),
                ];
                assert!(ids.contains(&t.fills[0]), "{}", t.id);
                assert!(
                    t.fills.len() == 1
                        || (t.fills.len() == 2
                            && ["offset", "at", "side"].contains(&t.fills[1].as_str())),
                    "{}",
                    t.id
                );
            }
        }
    }
    let gesture = |id: &str| TOOLS.iter().find(|t| t.id == id).unwrap().gesture;
    assert_eq!(gesture("stair"), Gesture::Segment);
    assert_eq!(gesture("slab"), Gesture::Polygon);
    assert_eq!(gesture("door"), Gesture::Host);
    assert_eq!(
        TOOLS.iter().find(|t| t.id == "door").unwrap().host,
        Some("wall")
    );

    let mut reg = registry();
    let bad = ToolSpec {
        id: "essai",
        command: "wall.create",
        trade: "structure",
        icon: "wall",
        rank: 1,
        level: Mode::Simple,
        shortcut: None,
        defaults: "",
        gesture: Gesture::Host,
        host: Some("door"),
    };
    let err = reg.declare_tools(&[bad]).unwrap_err();
    assert_eq!(err.code, "tool_gesture_invalid");
    assert_eq!(err.params["gesture"], "host");
}

/// S24.1/REQ-02 : `command.list {tools: true}` rend la liste à plat des outils, avec geste, hôte
/// et champs remplis.
#[test]
fn s24_1_req02_liste_des_outils_avec_geste() {
    let out = list(json!({ "tools": true })).unwrap();
    let tools = out["tools"].as_array().unwrap();
    assert_eq!(tools.len(), TOOLS.len());
    let door = tools.iter().find(|t| t["id"] == "door").unwrap();
    assert_eq!(door["command"], "door.place");
    assert_eq!(door["gesture"], "host");
    assert_eq!(door["host"], "wall");
    assert_eq!(door["fills"], json!(["wall_id", "offset"]));
    let slab = tools.iter().find(|t| t["id"] == "slab").unwrap();
    assert_eq!(slab["fills"], json!(["polygon"]));
    // Sans `tools` : pas de liste à plat.
    assert!(list(json!({})).unwrap().get("tools").is_none());
    // Filtre par métier.
    let water = list(json!({ "tools": true, "trade": "water" })).unwrap();
    assert!(water["tools"]
        .as_array()
        .unwrap()
        .iter()
        .all(|t| t["trade"] == "water"));
}

/// S24.14 : Pinceau et Pipette visent une face (hôte `face`) : `material.apply` reçoit la
/// cible, `material.pick` l'objet et la face.
#[test]
fn s24_14_pinceau_et_pipette() {
    let reg = registry();
    let tools: Vec<_> = reg.tools().collect();
    let find = |id: &str| {
        tools
            .iter()
            .find(|(_, t)| t.id == id)
            .map(|(c, t)| (c.to_owned(), t.fills.clone(), t.host.clone()))
    };
    let (cmd, fills, host) = find("brush").expect("brush");
    assert_eq!((cmd, host.as_deref()), ("material.apply", Some("face")));
    assert_eq!(fills, ["target"]);
    let (cmd, fills, _) = find("eyedropper").expect("eyedropper");
    assert_eq!(cmd, "material.pick");
    assert_eq!(fills, ["object_id", "face"]);
}
