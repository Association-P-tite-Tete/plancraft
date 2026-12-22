//! S24.6 : panneau Niveaux et calques. Le panneau n'a pas de code Rust propre : ces essais
//! jouent par `ui_call` (S24.2) les appels qu'il fait, comme la coquille les exécute.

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
        let d =
            std::env::temp_dir().join(format!("plancraft-niveaux-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Self(d)
    }
    fn app(&self) -> Desktop {
        let env = Arc::new(SystemEnv::with_data_dir(self.0.join("donnees")));
        let mut d = Desktop::with_adapter(env, "fr", Adapter::Software);
        d.resize(800, 600);
        d.new_project("Niveaux").unwrap();
        d
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn history_total(d: &mut Desktop) -> u64 {
    d.ui_call("history.list", json!({})).unwrap()["total"]
        .as_u64()
        .unwrap()
}

/// REQ-11 : quatre objets sélectionnés rangés sur un calque en un seul appel, donc une seule
/// opération dans l'historique.
#[test]
fn req11_selection_sur_un_calque_en_une_operation() {
    let _g = gpu();
    let dir = Dir::new("calque");
    let mut d = dir.app();
    let level = d.ui_call("level.list", json!({})).unwrap()["levels"][0]["level_id"].clone();
    let walls = d
        .ui_call(
            "wall.create",
            json!({ "level_id": level, "points": [[0, 0], [4000, 0], [4000, 3000], [0, 3000]], "closed": true }),
        )
        .unwrap();
    let ids: Vec<Value> = walls["wall_ids"].as_array().unwrap().clone();
    assert_eq!(ids.len(), 4);
    let layer = d
        .ui_call("layer.create", json!({ "name": "Calque test" }))
        .unwrap()["layer_id"]
        .clone();
    let before = history_total(&mut d);
    let out = d
        .ui_call(
            "object.set_layer",
            json!({ "layer_id": layer, "object_ids": ids }),
        )
        .unwrap();
    assert_eq!(out["count"], 4);
    assert_eq!(history_total(&mut d), before + 1);
    let layers = d.ui_call("layer.list", json!({})).unwrap();
    let mobilier = layers["layers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["name"] == "Calque test")
        .unwrap()
        .clone();
    assert_eq!(mobilier["object_count"], 4);
}

/// REQ-07 : le seul niveau du projet ne se supprime pas ; l'erreur arrive traduite.
#[test]
fn req07_dernier_niveau() {
    let _g = gpu();
    let dir = Dir::new("dernier");
    let mut d = dir.app();
    let level = d.ui_call("level.list", json!({})).unwrap()["levels"][0]["level_id"].clone();
    let e = d
        .ui_call("level.delete", json!({ "level_id": level, "force": true }))
        .unwrap_err();
    assert_eq!(e.code, "last_level");
    assert!(e.message.contains("seul du projet"), "{}", e.message);
}

/// REQ-10, REQ-13 : masquer un calque dans la vue plan est une écriture (panneaux rafraîchis)
/// et `view.get` le rend masqué.
#[test]
fn req10_calque_masque_dans_le_plan() {
    let _g = gpu();
    let dir = Dir::new("masque");
    let mut d = dir.app();
    let layer = d
        .ui_call("layer.create", json!({ "name": "Repères" }))
        .unwrap()["layer_id"]
        .clone();
    assert!(d.writes("layer.update"));
    assert!(d.writes("level.update"));
    d.ui_call(
        "layer.update",
        json!({ "layer_id": layer, "visibility": { "plan": false } }),
    )
    .unwrap();
    let view = d.ui_call("view.get", json!({ "view_id": "plan" })).unwrap();
    assert!(view["hidden_layers"].as_array().unwrap().contains(&layer));
}
