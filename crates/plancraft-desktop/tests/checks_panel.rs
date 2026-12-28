//! S24.13 : appels du panneau Conformité par `ui_call` (apps/shared/ui/checks) : liste commune
//! (REQ-01), aller à l'objet avec son niveau (REQ-09), explication de la règle (REQ-10).

use std::sync::Arc;

use plancraft_commands::SystemEnv;
use plancraft_desktop::Desktop;
use plancraft_render::gpu::Adapter;
use serde_json::json;

struct Dir(std::path::PathBuf);
impl Dir {
    fn new(name: &str) -> Self {
        let d = std::env::temp_dir().join(format!(
            "plancraft-conformite-{name}-{}",
            std::process::id()
        ));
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

#[test]
fn req01_req09_req10_parcours() {
    let dir = Dir::new("parcours");
    let mut d = dir.app();
    d.new_project("Conformité").unwrap();
    let l0 = d.status().level_id.unwrap().to_string();
    let up = d
        .ui_call(
            "level.create",
            json!({"name": "R+1", "kind": "storey", "storey_height": 2700, "floor_thickness": 220}),
        )
        .unwrap()["level_id"]
        .as_str()
        .unwrap()
        .to_owned();
    for l in [&l0, &up] {
        d.ui_call(
            "wall.create",
            json!({"level_id": l, "points": [[-100, -100], [6100, -100], [6100, 4100], [-100, 4100]], "closed": true, "thickness": 200}),
        )
        .unwrap();
    }
    let stair = d
        .ui_call(
            "stair.create",
            json!({"from_level_id": l0, "to_level_id": up, "shape": "straight", "origin": [1000, 500], "direction_deg": 0, "width": 900, "going": 220}),
        )
        .unwrap()["stair_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let out = d.ui_call("checks.run", json!({})).unwrap();
    let ran: Vec<&str> = out["ran"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r.as_str().unwrap())
        .collect();
    assert_eq!(
        ran,
        [
            "ceiling.check",
            "elec.check",
            "kitchen.check",
            "lining.check",
            "plumb.check",
            "roof.check",
            "rules.check",
            "stair.check"
        ]
    );
    let f = out["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["source"] == "stair.check" && f["rule_id"].is_string())
        .unwrap()
        .clone();
    assert_eq!(f["object_ids"], json!([stair]));
    let sel = d
        .ui_call("selection.set", json!({ "object_ids": f["object_ids"] }))
        .unwrap();
    assert_eq!(sel["selection"][0]["level_id"], f["level_id"]);
    let explained = d
        .ui_call(
            "rules.explain",
            json!({ "id": f["rule_id"], "language": "fr" }),
        )
        .unwrap();
    assert!(explained["summary"].as_str().is_some_and(|s| !s.is_empty()));
    assert!(explained["source"]["version"].is_string());
}

/// S08.4 : les messages du contrôle électrique arrivent traduits dans l'interface.
#[test]
fn messages_du_controle_electrique() {
    let dir = Dir::new("elec");
    let mut d = dir.app();
    d.new_project("Électricité").unwrap();
    let sample = d
        .ui_call("sample.open", json!({"sample": "townhouse"}))
        .unwrap();
    let out = d
        .ui_call("elec.check", json!({"doc": sample["doc"]}))
        .unwrap();
    let findings = out["findings"].as_array().unwrap();
    assert!(!findings.is_empty());
    for lang in ["fr", "en"] {
        let strings = plancraft_desktop::ui_strings(lang);
        for f in findings {
            let key = f["message_key"].as_str().unwrap();
            assert!(strings.contains_key(key), "{lang} : {key}");
        }
    }
}

/// #611 : l'inspecteur d'un escalier propose les niveaux par leur nom.
#[test]
fn niveau_d_arrivee_par_son_nom() {
    let dir = Dir::new("arrivee");
    let mut d = dir.app();
    d.new_project("Escalier").unwrap();
    let l0 = d.status().level_id.unwrap().to_string();
    let mut level = |name: &str| {
        let input =
            json!({"name": name, "kind": "storey", "storey_height": 2700, "floor_thickness": 220});
        d.ui_call("level.create", input).unwrap()["level_id"].clone()
    };
    let (first, second) = (level("Étage"), level("Combles"));
    let cave = json!({"name": "Cave", "kind": "basement", "storey_height": 2400, "floor_thickness": 220, "elevation": -2620});
    d.ui_call("level.create", cave).unwrap();
    let stair = d
        .ui_call(
            "stair.create",
            json!({"from_level_id": l0, "to_level_id": first, "shape": "straight", "origin": [1000, 500], "direction_deg": 0, "width": 900}),
        )
        .unwrap()["stair_id"]
        .clone();
    d.ui_call("selection.set", json!({ "object_ids": [stair] }))
        .unwrap();
    let form = d.inspector().unwrap().unwrap();
    let f = form
        .fields
        .iter()
        .find(|f| f.name == "to_level_id")
        .unwrap();
    assert_eq!(f.value, first);
    let shown: Vec<_> = f
        .choices
        .iter()
        .map(|c| (c.description.as_str(), &c.value))
        .collect();
    assert_eq!(shown, [("Étage", &first), ("Combles", &second)]);
}

/// Ancien projet dont une prise est restée dans un doublage : l'état de l'application le dit dès
/// l'ouverture, et « Reposer contre les murs » (`lining.refit`) l'efface.
#[test]
fn elements_a_reposer_signales() {
    let dir = Dir::new("reposer");
    let mut d = dir.app();
    d.new_project("Doublage").unwrap();
    assert_eq!(d.levels().unwrap()["off_face"], 0);
    let l0 = d.status().level_id.unwrap().to_string();
    let walls = d
        .ui_call(
            "wall.create",
            json!({"level_id": l0, "points": [[-100, -100], [6100, -100], [6100, 4100], [-100, 4100]], "closed": true, "thickness": 200}),
        )
        .unwrap()["wall_ids"]
        .clone();
    d.ui_call(
        "elec.place",
        json!({"level_id": l0, "kind": "socket", "point": [1000, 50]}),
    )
    .unwrap();
    d.ui_call(
        "lining.create",
        json!({"wall_id": walls[0], "side": "left", "mode": "glued", "insulation": 100, "board": 12.5}),
    )
    .unwrap();
    let path = dir.0.join("ancien.plancraft");
    let path = path.to_str().unwrap();
    d.save(Some(path)).unwrap();
    let mut project = plancraft_model::read_archive(&std::fs::read(path).unwrap())
        .unwrap()
        .project;
    project.levels[0].electrical_devices[0].point = [1000.0, 0.0];
    let bytes = plancraft_model::write_archive(
        &project,
        &Default::default(),
        &Default::default(),
        "essai",
        plancraft_model::Timestamp("2026-12-07T10:25:00Z".into()),
    );
    std::fs::write(path, bytes).unwrap();
    d.open(path).unwrap();
    assert_eq!(d.levels().unwrap()["off_face"], 1);
    d.ui_call("lining.refit", json!({})).unwrap();
    assert_eq!(d.levels().unwrap()["off_face"], 0);
    d.undo().unwrap();
    assert_eq!(d.levels().unwrap()["off_face"], 1);
}
