//! Tests de la story S25.3 : raccourcis clavier (`keymap.*`).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use plancraft_commands::keymap::{display, normalize};
use plancraft_commands::{prefs, registry, CommandError, Env, IoError, Registry, Workspace};
use serde_json::{json, Value};

/// Stockage de l'application en mémoire, partagé entre deux sessions.
#[derive(Default, Clone)]
struct TestEnv {
    data: Arc<Mutex<BTreeMap<String, Vec<u8>>>>,
}
impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        1_797_500_000_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        [7; 10]
    }
    fn data_write(&self, key: &str, bytes: &[u8]) -> Result<(), IoError> {
        self.data.lock().unwrap().insert(key.into(), bytes.to_vec());
        Ok(())
    }
    fn data_read(&self, key: &str) -> Result<Vec<u8>, IoError> {
        let data = self.data.lock().unwrap();
        data.get(key).cloned().ok_or_else(|| IoError {
            code: "file_not_found",
            path: key.into(),
            detail: String::new(),
        })
    }
}

struct Bench {
    env: TestEnv,
    ws: Workspace,
    reg: Registry<Workspace>,
}

impl Bench {
    fn new() -> Self {
        let env = TestEnv::default();
        Self {
            ws: Workspace::new(Arc::new(env.clone())),
            env,
            reg: registry(),
        }
    }
    fn run(&mut self, name: &str, input: Value) -> Result<Value, CommandError> {
        let out = self.reg.execute(name, input, &mut self.ws)?;
        Ok(out.output)
    }
    fn set(&mut self, action: &str, shortcut: Value) -> Result<Value, CommandError> {
        self.run(
            "keymap.set",
            json!({ "action": action, "shortcut": shortcut }),
        )
    }
    fn action(&mut self, id: &str) -> Value {
        let out = self.run("keymap.get", json!({ "actions": [id] })).unwrap();
        out["actions"][0].clone()
    }
    /// Application relancée : mêmes préférences, session neuve.
    fn restart(&mut self) {
        self.ws = Workspace::new(Arc::new(self.env.clone()));
    }
    fn stored(&self) -> Value {
        let data = self.env.data.lock().unwrap();
        serde_json::from_slice(&data[prefs::PREFERENCE_KEY]).unwrap()
    }
}

#[test]
fn req01_chaque_action_et_ses_raccourcis() {
    let mut b = Bench::new();
    let wall = b.action("tool:wall");
    assert_eq!(wall["default"], "M");
    assert_eq!(wall["effective"], "M");
    assert_eq!(wall["context"], "plan");
    let undo = b.action("menu:undo");
    assert_eq!(undo["effective"], "CmdOrCtrl+Z");
    assert_eq!(undo["context"], "global");
    // Une action sans raccourci est là aussi.
    assert!(b.action("menu:close").get("effective").is_none());
}

#[test]
fn les_raccourcis_par_defaut_ne_se_genent_pas() {
    let mut b = Bench::new();
    let out = b.run("keymap.get", json!({})).unwrap();
    for a in out["actions"].as_array().unwrap() {
        assert_eq!(a.get("default"), a.get("effective"), "{a}");
    }
}

#[test]
fn req02_un_outil_declare_devient_une_action() {
    let mut b = Bench::new();
    let mut spec = *plancraft_commands::tools::TOOLS
        .iter()
        .find(|t| t.id == "wall")
        .unwrap();
    spec.id = "wall-test";
    spec.shortcut = Some("K");
    b.reg.declare_tools(&[spec]).unwrap();
    assert_eq!(b.action("tool:wall-test")["effective"], "K");
}

#[test]
fn req03_une_surcharge_survit_au_redemarrage() {
    let mut b = Bench::new();
    let out = b.set("tool:wall", json!("k")).unwrap();
    assert_eq!(out, json!({ "action": "tool:wall", "effective": "K" }));
    b.run("prefs.set", json!({ "values": { "theme": "dark" } }))
        .unwrap();
    b.restart();
    assert_eq!(b.action("tool:wall")["effective"], "K");
    assert_eq!(b.action("tool:wall")["default"], "M");
    // Le raccourci par défaut rendu libre sert à une autre action.
    b.set("tool:door", json!("M")).unwrap();
    // Reprendre la valeur par défaut ne garde pas de surcharge.
    b.set("tool:door", json!("P")).unwrap();
    assert_eq!(
        b.stored()["values"]["keymap"],
        json!({ "tool:wall": "K" }),
        "{}",
        b.stored()
    );
    // Sans raccourci.
    let out = b.set("tool:wall", Value::Null).unwrap();
    assert_eq!(out["effective"], Value::Null);
    b.restart();
    assert!(b.action("tool:wall").get("effective").is_none());
}

#[test]
fn req04_un_raccourci_pris_nomme_l_action_en_place() {
    let mut b = Bench::new();
    let e = b.set("tool:door", json!("M")).unwrap_err();
    assert_eq!(e.code, "shortcut_conflict");
    assert_eq!(e.params["action"], "tool:wall");
    assert_eq!(e.params["name"], "Mur");
    // Un menu agit partout : il gêne aussi un outil.
    let e = b.set("tool:door", json!("CmdOrCtrl+S")).unwrap_err();
    assert_eq!(e.params["action"], "menu:save");
    // Le sien n'est pas un conflit.
    b.set("tool:wall", json!("M")).unwrap();
}

#[test]
fn req05_raccourcis_reserves() {
    let mut b = Bench::new();
    for s in [
        "CmdOrCtrl+Q",
        "Cmd+Q",
        "Alt+F4",
        "Ctrl+Alt+Delete",
        "Ctrl+C",
        "Escape",
        "F9",
        "Ctrl+F9",
        "Shift+F1",
        "Shift+F10",
        "Ctrl+Shift+F6",
        "Cmd+M",
        "Cmd+`",
        "R",
    ] {
        let e = b.set("menu:undo", json!(s)).unwrap_err();
        assert_eq!(e.code, "shortcut_reserved", "{s}");
    }
    // Quitter garde le sien.
    b.set("menu:quit", json!("CmdOrCtrl+Q")).unwrap();
}

#[test]
fn un_texte_qui_n_est_pas_un_raccourci_est_refuse() {
    let mut b = Bench::new();
    for (action, s) in [
        ("tool:wall", ""),
        ("tool:wall", "3"),
        ("tool:wall", "CmdOrCtrl+Shift+3"),
        ("tool:wall", "Alt+M"),
        ("tool:wall", "Hyper+M"),
        ("tool:wall", "Shift+M"),
        ("tool:wall", "F13"),
        ("tool:wall", "CmdOrCtrl+é"),
        ("tool:wall", "CmdOrCtrl+1"),
        ("tool:wall", "CmdOrCtrl+;"),
        // Une lettre seule fermerait le projet pendant une saisie.
        ("menu:close", "K"),
    ] {
        let e = b.set(action, json!(s)).unwrap_err();
        assert_eq!(e.code, "invalid_input", "{action} {s}");
        assert_eq!(e.message_key, "error-shortcut-invalid", "{action} {s}");
    }
    b.set("menu:close", json!("F2")).unwrap();
    b.set("menu:open", json!("CmdOrCtrl+1")).unwrap();
    b.set("tool:wall", json!("é")).unwrap();
    assert_eq!(b.action("tool:wall")["effective"], "É");
}

#[test]
fn req06_tout_retablir() {
    let mut b = Bench::new();
    b.set("tool:wall", json!("K")).unwrap();
    b.set("menu:undo", json!("CmdOrCtrl+U")).unwrap();
    let out = b.run("keymap.reset", json!({})).unwrap();
    assert_eq!(out["reset"], json!(["menu:undo", "tool:wall"]));
    assert_eq!(b.action("tool:wall")["effective"], "M");
    assert_eq!(b.action("menu:undo")["effective"], "CmdOrCtrl+Z");
}

#[test]
fn retablir_une_action_dont_la_touche_est_prise() {
    let mut b = Bench::new();
    b.set("tool:wall", json!("K")).unwrap();
    b.set("tool:door", json!("M")).unwrap();
    let e = b
        .run("keymap.reset", json!({ "actions": ["tool:wall"] }))
        .unwrap_err();
    assert_eq!(e.code, "shortcut_conflict");
    assert_eq!(e.params["action"], "tool:door");
    assert_eq!(b.action("tool:wall")["effective"], "K");
    // Les deux ensemble reprennent leur place.
    b.run(
        "keymap.reset",
        json!({ "actions": ["tool:wall", "tool:door"] }),
    )
    .unwrap();
    assert_eq!(b.action("tool:wall")["effective"], "M");
}

#[test]
fn req09_cmd_sur_mac_ctrl_ailleurs() {
    assert_eq!(display("CmdOrCtrl+Shift+S", "fr", true), "Cmd+Maj+S");
    assert_eq!(display("CmdOrCtrl+Shift+S", "fr", false), "Ctrl+Maj+S");
    assert_eq!(display("CmdOrCtrl+Shift+S", "en", false), "Ctrl+Shift+S");
    assert_eq!(display("Ctrl+Tab", "fr", true), "Ctrl+Tab");
    assert_eq!(
        normalize("shift+ctrl+s").as_deref(),
        Some("CmdOrCtrl+Shift+S")
    );
}

#[test]
fn req10_action_inconnue() {
    let mut b = Bench::new();
    for (name, input) in [
        (
            "keymap.set",
            json!({ "action": "tool:absent", "shortcut": "K" }),
        ),
        ("keymap.reset", json!({ "actions": ["tool:absent"] })),
        ("keymap.get", json!({ "actions": ["tool:absent"] })),
    ] {
        assert_eq!(b.run(name, input).unwrap_err().code, "action_not_found");
    }
}

/// Fichier retouché à la main : une surcharge refusée par l'application ne compte pas, et deux
/// actions ne partagent jamais une touche.
#[test]
fn preferences_abimees() {
    let mut b = Bench::new();
    let file = json!({ "version": 1, "values": { "keymap": {
        "tool:wall": "CmdOrCtrl+Q",
        "tool:door": "X",
        "tool:window": "X",
        "tool:absent": "Z",
        "menu:undo": 4,
    } } });
    let bytes = serde_json::to_vec(&file).unwrap();
    b.env
        .data
        .lock()
        .unwrap()
        .insert(prefs::PREFERENCE_KEY.into(), bytes);
    assert_eq!(b.action("tool:wall")["effective"], "M");
    assert_eq!(b.action("menu:undo")["effective"], "CmdOrCtrl+Z");
    let out = b.run("keymap.get", json!({})).unwrap();
    let on_x: Vec<_> = out["actions"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|a| a["effective"] == "X")
        .collect();
    assert_eq!(on_x.len(), 1);
    // La surcharge d'un outil d'une autre version est gardée.
    b.set("tool:wall", json!("K")).unwrap();
    assert_eq!(b.stored()["values"]["keymap"]["tool:absent"], "Z");
}

/// REQ-07 : la liste des raccourcis à plusieurs touches qu'un outil peut prendre est celle que les
/// deux applications transmettent ; `combo_key` et `isCombo` sont essayés sur le même fichier.
#[test]
fn tout_raccourci_accepte_est_dans_la_liste_transmise() {
    let keys = ('A'..='Z')
        .chain('0'..='9')
        .chain(",-./;'=[]`\\é".chars())
        .map(String::from)
        .chain((1..=12).map(|n| format!("F{n}")));
    let mut accepted = Vec::new();
    for key in keys {
        for mods in ["", "Shift+", "CmdOrCtrl+", "CmdOrCtrl+Shift+"] {
            let s = format!("{mods}{key}");
            // Une lettre seule est une touche de la vue, toujours transmise.
            if s.chars().count() == 1 {
                continue;
            }
            match Bench::new().set("tool:wall", json!(s)) {
                Ok(_) => accepted.push(s),
                Err(e) if e.code == "shortcut_conflict" => accepted.push(s),
                Err(_) => {}
            }
        }
    }
    let listed: Vec<String> =
        serde_json::from_str(include_str!("fixtures/tool_shortcuts.json")).unwrap();
    assert_eq!(accepted, listed);
}
