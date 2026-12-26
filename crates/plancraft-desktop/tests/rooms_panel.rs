//! S24.7 : appels du panneau Pièces, surfaces et lots par `ui_call`, comme les fait le
//! composant (apps/shared/ui/rooms) : phase relue (REQ-06), lot créé en une seule opération
//! annulable (REQ-08), surfaces égales aux rapports (INV-7).

use std::sync::Arc;

use plancraft_commands::SystemEnv;
use plancraft_desktop::Desktop;
use plancraft_render::gpu::Adapter;
use serde_json::{json, Value};

struct Dir(std::path::PathBuf);
impl Dir {
    fn new(name: &str) -> Self {
        let d =
            std::env::temp_dir().join(format!("plancraft-pieces-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Self(d)
    }
    fn app(&self) -> Desktop {
        let env = Arc::new(SystemEnv::with_data_dir(self.0.join("donnees")));
        let mut d = Desktop::with_adapter(env, "fr", Adapter::Software);
        d.resize(800, 600);
        d
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Deux pièces de 4 × 5 m côte à côte, au niveau affiché.
fn two_rooms(d: &mut Desktop) -> (String, Vec<String>) {
    d.new_project("Pièces").unwrap();
    let level = d.status().level_id.unwrap().to_string();
    for x in [0.0, 4200.0] {
        d.ui_call(
            "wall.create",
            json!({ "level_id": level, "points": [[x, 0.0], [x + 4200.0, 0.0], [x + 4200.0, 5200.0], [x, 5200.0]], "closed": true, "thickness": 200 }),
        )
        .unwrap();
    }
    let rooms = d
        .ui_call("room.list", json!({ "level_id": level }))
        .unwrap();
    let ids = rooms["rooms"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["room_id"].as_str().unwrap().to_owned())
        .collect();
    (level, ids)
}

/// REQ-01, REQ-06 : `surface.report` par niveau et par phase, comme le relit le panneau.
#[test]
fn req01_req06_rapport_par_phase() {
    let dir = Dir::new("phase");
    let mut d = dir.app();
    let (level, rooms) = two_rooms(&mut d);
    assert!(rooms.len() >= 2, "{rooms:?}");
    let projected = d
        .ui_call(
            "surface.report",
            json!({ "level_id": level, "phase": "projected" }),
        )
        .unwrap();
    assert_eq!(projected["phase"], "projected");
    let listed: Vec<&str> = projected["levels"][0]["rooms"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["room_id"].as_str().unwrap())
        .collect();
    for id in &rooms {
        assert!(listed.contains(&id.as_str()));
    }
    let existing = d
        .ui_call(
            "surface.report",
            json!({ "level_id": level, "phase": "existing" }),
        )
        .unwrap();
    assert_eq!(existing["phase"], "existing");
    // Le panneau demande aussi les noms et usages à `room.list`, dont les phases ont d'autres noms.
    let named = d
        .ui_call(
            "room.list",
            json!({ "level_id": level, "phase": "project" }),
        )
        .unwrap();
    assert_eq!(named["rooms"].as_array().unwrap().len(), listed.len());
}

/// REQ-08 : `history.begin_group`, `lot.create`, `lot.assign_rooms`, `history.end_group` : une
/// seule annulation retire le lot et le rattachement ; surfaces du lot égales à `lot.report`.
#[test]
fn req08_lot_en_une_operation() {
    let dir = Dir::new("lot");
    let mut d = dir.app();
    let (_, rooms) = two_rooms(&mut d);
    let before = d.ui_call("lot.report", json!({})).unwrap();
    assert_eq!(before["lots"], json!([]));

    d.ui_call("history.begin_group", json!({ "label": "lot.create" }))
        .unwrap();
    let lot = d
        .ui_call("lot.create", json!({ "number": "1", "kind": "dwelling" }))
        .unwrap();
    let lot_id = lot["lot_id"].as_str().unwrap().to_owned();
    d.ui_call(
        "lot.assign_rooms",
        json!({ "lot_id": lot_id, "room_ids": rooms[..2] }),
    )
    .unwrap();
    d.ui_call("history.end_group", json!({})).unwrap();

    let report = d.ui_call("lot.report", json!({})).unwrap();
    let lots = report["lots"].as_array().unwrap();
    assert_eq!(lots.len(), 1);
    assert_eq!(lots[0]["levels"][0]["rooms"].as_array().unwrap().len(), 2);
    let surfaces = d.ui_call("surface.report", json!({})).unwrap();
    let floor: f64 = surfaces["levels"][0]["rooms"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| rooms[..2].contains(&r["room_id"].as_str().unwrap().to_owned()))
        .map(|r| r["floor_mm2"].as_f64().unwrap())
        .sum();
    assert!((lots[0]["floor_mm2"].as_f64().unwrap() - floor).abs() < 1.0);

    let ops = d.ui_call("history.list", json!({})).unwrap();
    let grouped: Vec<&Value> = ops["ops"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|o| o["command"].as_str().unwrap().starts_with("lot."))
        .collect();
    assert_eq!(grouped.len(), 2);
    assert!(grouped[0]["group"]["id"].is_number());
    assert_eq!(grouped[0]["group"], grouped[1]["group"]);

    d.ui_call("history.undo", json!({})).unwrap();
    let after = d.ui_call("lot.report", json!({})).unwrap();
    assert_eq!(after["lots"], json!([]), "une annulation retire le lot");
}

/// REQ-03, REQ-04 : sélection et cadrage de la pièce, renommage par `room.update` seul.
#[test]
fn req03_req04_selection_et_renommage() {
    let dir = Dir::new("selection");
    let mut d = dir.app();
    let (level, rooms) = two_rooms(&mut d);
    let sel = d
        .ui_call("selection.set", json!({ "object_ids": [rooms[0]] }))
        .unwrap();
    assert_eq!(sel["object_ids"], json!([rooms[0]]));
    d.ui_call(
        "view.fit",
        json!({ "view_id": "plan", "object_ids": [rooms[0]] }),
    )
    .unwrap();
    d.ui_call(
        "room.update",
        json!({ "room_id": rooms[0], "name": "Bureau" }),
    )
    .unwrap();
    d.ui_call(
        "room.update",
        json!({ "room_id": rooms[0], "usage": "office" }),
    )
    .unwrap();
    let list = d
        .ui_call("room.list", json!({ "level_id": level }))
        .unwrap();
    let r = list["rooms"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["room_id"] == rooms[0].as_str())
        .unwrap()
        .clone();
    assert_eq!(r["name"], "Bureau");
    assert_eq!(r["usage"], "office");
    // Listes fermées lues dans les schémas, pas recopiées par l'interface.
    let describe = d
        .ui_call("command.describe", json!({ "name": "room.update" }))
        .unwrap();
    assert!(describe["input_schema"]["$defs"]["RoomUsage"]["enum"]
        .as_array()
        .unwrap()
        .contains(&json!("office")));
    let describe = d
        .ui_call("command.describe", json!({ "name": "lot.create" }))
        .unwrap();
    assert!(describe["input_schema"]["$defs"]["LotKind"]["enum"]
        .as_array()
        .unwrap()
        .contains(&json!("dwelling")));
}

/// S05.8, S24.7/REQ-10 : appels de l'onglet Tantièmes ; un coefficient s'annule en une opération.
#[test]
fn req10_onglet_tantiemes() {
    let dir = Dir::new("tantiemes");
    let mut d = dir.app();
    let (_, rooms) = two_rooms(&mut d);
    let mut lots = Vec::new();
    for (i, room) in rooms.iter().take(2).enumerate() {
        let lot = d
            .ui_call(
                "lot.create",
                json!({ "number": (i + 1).to_string(), "kind": "dwelling" }),
            )
            .unwrap()["lot_id"]
            .clone();
        // Lot encore vide : refus nommé, affiché par l'onglet.
        assert!(d
            .ui_call("shares.compute", json!({ "base": 1000 }))
            .is_err());
        d.ui_call(
            "lot.assign_rooms",
            json!({ "lot_id": lot, "room_ids": [room] }),
        )
        .unwrap();
        lots.push(lot.as_str().unwrap().to_owned());
    }
    let shares = |d: &mut Desktop| -> Vec<u64> {
        let out = d
            .ui_call("shares.compute", json!({ "base": 1000 }))
            .unwrap();
        out["lots"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| l["shares"].as_u64().unwrap())
            .collect()
    };
    let before = shares(&mut d);
    assert_eq!(before.iter().sum::<u64>(), 1000);
    d.ui_call("weighting.set", json!({ "lots": { lots[0].clone(): 2.0 } }))
        .unwrap();
    let after = shares(&mut d);
    assert_eq!(after.iter().sum::<u64>(), 1000);
    assert!(after[0] > before[0], "{before:?} → {after:?}");
    d.ui_call("history.undo", json!({})).unwrap();
    assert_eq!(shares(&mut d), before);
}
