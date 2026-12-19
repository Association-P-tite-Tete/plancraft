//! S24.19 : rénovation à la souris (outil Démolir, phase active, marquage existant ou neuf).

use std::sync::{Arc, Mutex, MutexGuard};

use plancraft_commands::SystemEnv;
use plancraft_desktop::Desktop;
use plancraft_render::gpu::Adapter;
use serde_json::{json, Value};

fn gpu() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

struct Dir(std::path::PathBuf);
impl Dir {
    fn new(name: &str) -> Self {
        let d = std::env::temp_dir().join(format!("plancraft-reno-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Self(d)
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn app(dir: &Dir) -> (Desktop, String, Value) {
    let env = Arc::new(SystemEnv::with_data_dir(dir.0.join("donnees")));
    let mut d = Desktop::with_adapter(env, "fr", Adapter::Software);
    d.resize(800, 600);
    d.new_project("Rénovation").unwrap();
    d.set_mode("advanced").unwrap();
    let doc = d.doc().unwrap().to_owned();
    let level = d.levels().unwrap()["active"].clone();
    (d, doc, level)
}

/// Trois murs ouverts (polyligne), dans la phase active.
fn walls(d: &mut Desktop, doc: &str, level: &Value) -> Vec<String> {
    d.execute(
        "wall.create",
        json!({ "doc": doc, "level_id": level, "thickness": 200, "closed": false,
                "points": [[0, 0], [4000, 0], [4000, 3000], [0, 3000]] }),
    )
    .unwrap()["wall_ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect()
}

fn phase_of(d: &mut Desktop, doc: &str, id: &str) -> Value {
    let list = d.execute("phase.list", json!({ "doc": doc })).unwrap();
    list["objects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["object_id"] == id)
        .cloned()
        .unwrap_or(Value::Null)
}

fn ids(v: &[String]) -> Vec<plancraft_model::ProjectId> {
    v.iter().map(|s| s.parse().unwrap()).collect()
}

/// REQ-04/05 : phase active Existant, bandeau affiché ; ce qui est dessiné est existant.
#[test]
fn req04_active_phase_and_banner() {
    let _g = gpu();
    let dir = Dir::new("active");
    let (mut d, doc, level) = app(&dir);
    assert_eq!(d.phases().unwrap().active_phase, "new");
    assert_eq!(d.phases().unwrap().banner, None);
    d.set_active_phase("existing").unwrap();
    let ph = d.phases().unwrap();
    assert_eq!(ph.active_phase, "existing");
    assert_eq!(ph.banner, Some("renovation-banner-existing"));
    let w = walls(&mut d, &doc, &level);
    assert_eq!(phase_of(&mut d, &doc, &w[0])["created"], "existing");
    let err = d.set_active_phase("demain").unwrap_err();
    assert_eq!(err.code, "invalid_input");
    d.set_active_phase("new").unwrap();
    assert_eq!(d.phases().unwrap().banner, None);
}

/// REQ-01 : Démolir un mur existant le marque démoli, en une opération annulable.
#[test]
fn req01_demolish_existing() {
    let _g = gpu();
    let dir = Dir::new("demolish");
    let (mut d, doc, level) = app(&dir);
    d.set_active_phase("existing").unwrap();
    let w = walls(&mut d, &doc, &level);
    let before = d.history_len();
    d.demolish(&ids(&w[..1])).unwrap();
    assert_eq!(d.history_len(), before + 1);
    assert_eq!(phase_of(&mut d, &doc, &w[0])["demolished"], true);
    d.undo().unwrap();
    assert!(phase_of(&mut d, &doc, &w[0])["demolished"].is_null());
}

/// REQ-02 : un élément neuf visé seul est refusé, le projet et l'historique inchangés.
#[test]
fn req02_new_element_refused() {
    let _g = gpu();
    let dir = Dir::new("neuf");
    let (mut d, doc, level) = app(&dir);
    let w = walls(&mut d, &doc, &level);
    let before = d.history_len();
    let err = d.demolish(&ids(&w[..1])).unwrap_err();
    assert_eq!(err.code, "phase_not_applicable");
    assert!(!err.message.is_empty());
    assert_eq!(d.history_len(), before);
    assert_eq!(phase_of(&mut d, &doc, &w[0])["created"], "new");
    assert_eq!(d.demolish(&[]).unwrap_err().code, "selection_required");
}

/// REQ-03 : une sélection de trois éléments mêlant neuf et existant : existants démolis en une
/// opération, neuf laissé tel quel.
#[test]
fn req03_selection_in_one_operation() {
    let _g = gpu();
    let dir = Dir::new("selection");
    let (mut d, doc, level) = app(&dir);
    d.set_active_phase("existing").unwrap();
    let w = walls(&mut d, &doc, &level);
    assert_eq!(w.len(), 3);
    d.execute(
        "phase.set",
        json!({ "doc": doc, "object_ids": [w[2]], "created": "new" }),
    )
    .unwrap();
    d.execute("selection.set", json!({ "doc": doc, "object_ids": w }))
        .unwrap();
    d.set_tool("renovation-demolish").unwrap();
    let before = d.history_len();
    d.apply_tool().unwrap();
    assert_eq!(d.history_len(), before + 1);
    assert_eq!(phase_of(&mut d, &doc, &w[0])["demolished"], true);
    assert_eq!(phase_of(&mut d, &doc, &w[1])["demolished"], true);
    let neuf = phase_of(&mut d, &doc, &w[2]);
    assert_eq!(neuf["created"], "new");
    assert!(neuf["demolished"].is_null());
}

/// REQ-06 : Marquer comme existant ou neuf la sélection.
#[test]
fn req06_mark_phase() {
    let _g = gpu();
    let dir = Dir::new("marquer");
    let (mut d, doc, level) = app(&dir);
    let w = walls(&mut d, &doc, &level);
    assert_eq!(
        d.mark_phase("existing").unwrap_err().code,
        "selection_required"
    );
    d.execute(
        "selection.set",
        json!({ "doc": doc, "object_ids": [w[0], w[1]] }),
    )
    .unwrap();
    d.mark_phase("existing").unwrap();
    assert_eq!(phase_of(&mut d, &doc, &w[0])["created"], "existing");
    assert_eq!(phase_of(&mut d, &doc, &w[1])["created"], "existing");
    assert_eq!(phase_of(&mut d, &doc, &w[2])["created"], "new");
    d.mark_phase("new").unwrap();
    assert_eq!(phase_of(&mut d, &doc, &w[0])["created"], "new");
    assert_eq!(d.mark_phase("x").unwrap_err().code, "invalid_input");
}

/// L'outil Démolir est déclaré au registre et rangé en Gros œuvre.
#[test]
fn tool_is_declared() {
    let _g = gpu();
    let dir = Dir::new("outil");
    let (mut d, _doc, _level) = app(&dir);
    d.set_tool("renovation-demolish").unwrap();
    let t = d.execute("tool.get", json!({})).unwrap();
    assert_eq!(t["command"], "phase.demolish");
}
