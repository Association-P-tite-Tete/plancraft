//! Tests de la story S14.3 : modes simple et avancé (`mode.set`, `mode.get`), marques de mode
//! des commandes et des propriétés, profils en données.
//!
//! Le registre complet (`plancraft_render::command::registry`) est celui de la CLI, de MCP et
//! de l'application : toute commande publiée doit y porter sa marque (contrôle de CI).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use plancraft_commands::mode::{self, Mode, MARK};
use plancraft_commands::{Env, IoError, Registry, Workspace};
use serde_json::{json, Value};

/// Horloge fixe et stockage de l'application en mémoire.
#[derive(Default)]
struct TestEnv {
    ids: AtomicU64,
    data: Mutex<BTreeMap<String, Vec<u8>>>,
}
impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        1_797_415_200_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        let mut b = [0u8; 10];
        b[2..].copy_from_slice(&(self.ids.fetch_add(1, Ordering::SeqCst) + 1).to_be_bytes());
        b
    }
    fn data_write(&self, key: &str, bytes: &[u8]) -> Result<(), IoError> {
        self.data
            .lock()
            .unwrap()
            .insert(key.to_owned(), bytes.to_vec());
        Ok(())
    }
    fn data_read(&self, key: &str) -> Result<Vec<u8>, IoError> {
        self.data
            .lock()
            .unwrap()
            .get(key)
            .cloned()
            .ok_or_else(|| IoError {
                code: "file_not_found",
                path: key.to_owned(),
                detail: String::new(),
            })
    }
}

fn run(reg: &Registry<Workspace>, ws: &mut Workspace, name: &str, input: Value) -> Value {
    reg.execute(name, input, ws)
        .unwrap_or_else(|e| panic!("{name} : {e:?}"))
        .output
}

#[test]
fn req01_req06_bascule_et_profil() {
    let reg = plancraft_render::command::registry();
    let mut ws = Workspace::new(Arc::new(TestEnv::default()));
    // Par défaut : avancé, tout est montré.
    let g = run(&reg, &mut ws, "mode.get", json!({}));
    assert_eq!(g["mode"], "advanced");
    assert!(g["profile"]["hidden_commands"]
        .as_array()
        .unwrap()
        .is_empty());
    assert!(g["profile"]["tools"]
        .as_array()
        .unwrap()
        .contains(&json!("section")));
    // Bascule en simple, projet ouvert gardé (REQ-01).
    let doc = run(&reg, &mut ws, "project.new", json!({"name": "Maison"}))["doc"].clone();
    assert_eq!(
        run(&reg, &mut ws, "mode.set", json!({"mode": "simple"}))["mode"],
        "simple"
    );
    assert!(ws.docs.contains_key(doc.as_str().unwrap()));
    let g = run(&reg, &mut ws, "mode.get", json!({}));
    assert_eq!(g["mode"], "simple");
    let p = &g["profile"];
    // REQ-06 : outils visibles, propriétés masquées, valeurs par défaut.
    assert_eq!(p["tools"], json!(["select", "wall", "partition", "place"]));
    assert!(p["hidden_tools"]
        .as_array()
        .unwrap()
        .contains(&json!("section")));
    assert!(p["hidden_commands"]
        .as_array()
        .unwrap()
        .contains(&json!("section.create")));
    assert_eq!(p["hidden_properties"]["wall.update"], json!(["alignment"]));
    assert_eq!(p["defaults"]["wall.create"]["alignment"], "center");
    // Mode inconnu refusé.
    let e = reg
        .execute("mode.set", json!({"mode": "expert"}), &mut ws)
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

#[test]
fn req02_bascule_sans_perte() {
    let reg = plancraft_render::command::registry();
    let mut ws = Workspace::new(Arc::new(TestEnv::default()));
    let doc = run(&reg, &mut ws, "project.new", json!({"name": "Maison"}))["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let level = ws.docs[&doc].project.levels[0].id;
    run(
        &reg,
        &mut ws,
        "wall.create",
        json!({"doc": doc, "level_id": level, "points": [[0, 0], [4000, 0]], "thickness": 300, "alignment": "left"}),
    );
    let before = serde_json::to_value(&ws.docs[&doc].project).unwrap();
    run(&reg, &mut ws, "mode.set", json!({"mode": "simple"}));
    run(&reg, &mut ws, "mode.set", json!({"mode": "advanced"}));
    let after = serde_json::to_value(&ws.docs[&doc].project).unwrap();
    assert_eq!(before, after);
    assert_eq!(after["levels"][0]["walls"][0]["alignment"], "left");
    // Le mode n'entre pas dans l'historique.
    let h = run(&reg, &mut ws, "history.list", json!({"doc": doc}));
    assert!(!h.to_string().contains("mode.set"));
}

#[test]
fn req07_preference_hors_projet() {
    let reg = plancraft_render::command::registry();
    let env = Arc::new(TestEnv::default());
    let mut ws = Workspace::new(env.clone());
    run(&reg, &mut ws, "mode.set", json!({"mode": "simple"}));
    assert!(env
        .data
        .lock()
        .unwrap()
        .contains_key(plancraft_commands::prefs::PREFERENCE_KEY));
    // Nouvelle session (redémarrage) : le mode est retrouvé.
    let mut again = Workspace::new(env.clone());
    assert_eq!(
        run(&reg, &mut again, "mode.get", json!({}))["mode"],
        "simple"
    );
    // Le projet ne porte aucun mode.
    let doc = run(&reg, &mut again, "project.new", json!({"name": "M"}))["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let p = serde_json::to_string(&again.docs[&doc].project).unwrap();
    assert!(!p.contains("\"mode\""));
}

#[test]
fn marques_de_toutes_les_commandes_et_proprietes() {
    let reg = plancraft_render::command::registry();
    let mut ws = Workspace::new(Arc::new(TestEnv::default()));
    let names: BTreeSet<&str> = reg.names().into_iter().collect();
    let marks = mode::marks();
    // Toute commande publiée est marquée ; aucune marque orpheline.
    let unmarked: Vec<&&str> = names
        .iter()
        .filter(|n| !marks.commands.contains_key(**n))
        .collect();
    assert!(unmarked.is_empty(), "commandes sans marque : {unmarked:?}");
    let stale: Vec<&String> = marks
        .commands
        .keys()
        .filter(|n| !names.contains(n.as_str()))
        .collect();
    assert!(stale.is_empty(), "marques sans commande : {stale:?}");
    for name in &names {
        let d = run(&reg, &mut ws, "command.describe", json!({ "name": name }));
        let s = &d["input_schema"];
        assert!(s[MARK] == "simple" || s[MARK] == "advanced", "{name}");
        for (p, v) in s["properties"].as_object().into_iter().flatten() {
            assert!(v[MARK].is_string(), "{name}.{p}");
        }
    }
    // Propriétés marquées : elles existent dans le schéma.
    for (command, props) in &marks.properties {
        let d = run(
            &reg,
            &mut ws,
            "command.describe",
            json!({ "name": command }),
        );
        for p in props.keys() {
            assert_eq!(
                d["input_schema"]["properties"][p][MARK], "advanced",
                "{command}.{p}"
            );
        }
    }
}

/// REQ-03 : les commandes des stories « mode : avance » du backlog sont marquées avancées.
#[test]
fn marques_conformes_au_backlog() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/stories");
    let mut by_command: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for f in std::fs::read_dir(dir).unwrap() {
        let text = std::fs::read_to_string(f.unwrap().path()).unwrap();
        let field = |k: &str| {
            text.lines()
                .find_map(|l| l.strip_prefix(k))
                .map(|v| v.split('#').next().unwrap().trim().to_owned())
        };
        let (Some(m), Some(c)) = (field("mode:"), field("commands:")) else {
            continue;
        };
        for name in c.trim_matches(['[', ']']).split(',') {
            let name = name.trim().split(' ').next().unwrap();
            if !name.is_empty() {
                by_command
                    .entry(name.to_owned())
                    .or_default()
                    .insert(m.clone());
            }
        }
    }
    for (name, m) in &mode::marks().commands {
        if let Some(modes) = by_command.get(name) {
            let advanced = modes.len() == 1 && modes.contains("avance");
            assert_eq!(*m == Mode::Advanced, advanced, "{name} : stories {modes:?}");
        }
    }
}

#[test]
fn profils_coherents() {
    let reg = plancraft_render::command::registry();
    let mut ws = Workspace::new(Arc::new(TestEnv::default()));
    let names: BTreeSet<&str> = reg.names().into_iter().collect();
    for m in [Mode::Simple, Mode::Advanced] {
        let p = mode::profile(m);
        for t in &p.tools {
            assert!(mode::known_tools().contains(&t.as_str()), "{t}");
            // Un outil visible appelle une commande montrée par le mode.
            if let Some(c) = mode::tool_command(t) {
                assert!(names.contains(c), "{c}");
                assert!(mode::shows(m, mode::command_mark(c).unwrap()), "{m:?} {t}");
            }
        }
        // Valeurs par défaut : seulement pour des paramètres masqués, acceptées par le schéma.
        for (command, values) in &p.defaults {
            let hidden = &p.hidden_properties[command];
            let d = run(
                &reg,
                &mut ws,
                "command.describe",
                json!({ "name": command }),
            );
            for (k, v) in values {
                assert!(hidden.contains(k), "{command}.{k}");
                let prop = &d["input_schema"]["properties"][k];
                assert!(!prop.is_null(), "{command}.{k}");
                let _ = v;
            }
        }
    }
    assert!(!mode::profile(Mode::Simple)
        .tools
        .contains(&"section".to_owned()));
}
