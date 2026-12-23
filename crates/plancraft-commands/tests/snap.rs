//! S24.18 : réglages d'accrochage du projet (`snap.get`, `snap.set`) et repères de
//! construction (`guide.*`).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{registry, CommandError, Env, Registry, Workspace};
use serde_json::{json, Value};

struct TestEnv(AtomicU64);
impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        1_797_700_000_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        let mut b = [0u8; 10];
        b[2..].copy_from_slice(&self.0.fetch_add(1, Ordering::SeqCst).to_be_bytes());
        b
    }
}

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    doc: String,
    level: String,
}

impl T {
    fn new() -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg
            .execute("project.new", json!({"name": "Relevé"}), &mut ws)
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let level = ws.docs[&doc].project.levels[0].id.to_string();
        Self {
            reg,
            ws,
            doc,
            level,
        }
    }
    fn run(&mut self, name: &str, mut input: Value) -> Result<Value, CommandError> {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }
    fn ok(&mut self, name: &str, input: Value) -> Value {
        self.run(name, input)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
    }
}

#[test]
fn req01_huit_modes_tous_actifs_sauf_la_grille() {
    let mut t = T::new();
    let s = t.ok("snap.get", json!({}));
    let modes = s["modes"].as_object().unwrap();
    assert_eq!(modes.len(), 8);
    for (name, on) in modes {
        assert_eq!(on.as_bool().unwrap(), name != "grid", "{name}");
    }
    assert_eq!(s["grid_mm"], 100.0);
    assert_eq!(s["angle_deg"], 15.0);
    assert_eq!(s["grid_visible"], false);
}

#[test]
fn req02_reglages_relus_et_annules() {
    let mut t = T::new();
    let set = t.ok(
        "snap.set",
        json!({"grid_mm": 500, "angle_deg": 45, "modes": {"midpoint": false, "grid": true}}),
    );
    let got = t.ok("snap.get", json!({}));
    assert_eq!(set, got);
    assert_eq!(got["grid_mm"], 500.0);
    assert_eq!(got["angle_deg"], 45.0);
    assert_eq!(got["modes"]["midpoint"], false);
    assert_eq!(got["modes"]["grid"], true);
    assert_eq!(got["modes"]["endpoint"], true, "mode absent inchangé");
    t.ok("history.undo", json!({}));
    assert_eq!(t.ok("snap.get", json!({}))["grid_mm"], 100.0);
}

#[test]
fn req11_reglages_invalides() {
    let mut t = T::new();
    for (input, path) in [
        (json!({"grid_mm": 0.5}), "/grid_mm"),
        (json!({"angle_deg": 120}), "/angle_deg"),
        (json!({"angle_deg": 0}), "/angle_deg"),
    ] {
        let e = t.run("snap.set", input).unwrap_err();
        assert_eq!((e.code.as_str(), e.path.as_str()), ("invalid_input", path));
    }
}

#[test]
fn req08_req10_repere_pose_liste_et_annule() {
    let mut t = T::new();
    let level = t.level.clone();
    let id = t.ok(
        "guide.create",
        json!({"level_id": level, "from": [0, 0], "angle_deg": 90}),
    )["guide_id"]
        .clone();
    let list = t.ok("guide.list", json!({"level_id": level}));
    assert_eq!(list["guides"].as_array().unwrap().len(), 1);
    assert_eq!(list["guides"][0]["id"], id);
    assert_eq!(list["guides"][0]["direction"], json!([0.0, 1.0]));
    // Par deux points.
    let two = t.ok(
        "guide.create",
        json!({"level_id": level, "from": [0, 0], "to": [3000, 4000]}),
    )["guide_id"]
        .clone();
    let list = t.ok("guide.list", json!({"level_id": level}));
    assert_eq!(list["guides"][1]["direction"], json!([0.6, 0.8]));
    // Annulation : une opération retire le repère.
    t.ok("history.undo", json!({}));
    assert_eq!(
        t.ok("guide.list", json!({"level_id": level}))["guides"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    t.ok("history.redo", json!({}));
    // Suppression puis annulation.
    assert_eq!(
        t.ok("guide.delete", json!({"guide_ids": [id, two]}))["deleted"],
        2
    );
    assert!(t.ok("guide.list", json!({"level_id": level}))["guides"]
        .as_array()
        .unwrap()
        .is_empty());
    t.ok("history.undo", json!({}));
    assert_eq!(
        t.ok("guide.list", json!({"level_id": level}))["guides"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    t.ok("history.undo", json!({}));
    t.ok("history.undo", json!({}));
    assert!(t.ok("guide.list", json!({"level_id": level}))["guides"]
        .as_array()
        .unwrap()
        .is_empty());
}

#[test]
fn req08_repere_invalide() {
    let mut t = T::new();
    let level = t.level.clone();
    let e = t
        .run("guide.create", json!({"level_id": level, "from": [0, 0]}))
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    let e = t
        .run(
            "guide.create",
            json!({"level_id": level, "from": [0, 0], "to": [0, 0]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    let e = t
        .run(
            "guide.create",
            json!({"level_id": "0193d2a0-0000-7000-8000-00000000ffff", "from": [0, 0], "angle_deg": 0}),
        )
        .unwrap_err();
    assert_eq!(e.code, "level_not_found");
    let e = t
        .run(
            "guide.delete",
            json!({"guide_ids": ["0193d2a0-0000-7000-8000-00000000ffff"]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "object_not_found");
}

#[test]
fn req12_reglages_et_reperes_enregistres_dans_le_projet() {
    let mut t = T::new();
    let level = t.level.clone();
    t.ok("snap.set", json!({"grid_mm": 250, "grid_visible": true}));
    t.ok(
        "guide.create",
        json!({"level_id": level, "from": [1000, 0], "angle_deg": 0}),
    );
    let p = t.ws.docs[&t.doc].project.clone();
    let bytes = plancraft_model::write_project(&p);
    let back = plancraft_model::read_project(&bytes).unwrap();
    assert_eq!(back.snap.grid_mm, 250.0);
    assert!(back.snap.grid_visible);
    assert_eq!(back.levels[0].guides.len(), 1);
    assert_eq!(back.levels[0].guides[0].from, [1000.0, 0.0]);
    // Projet aux réglages par défaut : rien d'écrit (fichiers antérieurs inchangés).
    let fresh = T::new();
    let raw: Value = serde_json::from_slice(&plancraft_model::write_project(
        &fresh.ws.docs[&fresh.doc].project,
    ))
    .unwrap();
    assert!(raw.get("snap").is_none());
}
