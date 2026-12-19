//! S06.5/REQ-08 : rendu haute définition produit en CLI, sans fenêtre.

use assert_cmd::Command;
use serde_json::{json, Value};

#[test]
fn req08_rendu_en_cli_sans_ecran() {
    let dir = std::env::temp_dir().join(format!("plancraft-cli-s065-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let png = dir.join("rendu.png").display().to_string();
    let script = json!({"version": 1, "steps": [
        {"id": "p", "command": "project.new", "input": {"name": "Essai"}},
        {"id": "l", "command": "level.list", "input": {"doc": "$ref:p.doc"}},
        {"command": "wall.create", "input": {"doc": "$ref:p.doc", "level_id": "$ref:l.levels.0.level_id",
            "points": [[0, 0], [6000, 0], [6000, 4000], [0, 4000]], "closed": true, "thickness": 200}},
        {"command": "render.image", "input": {"doc": "$ref:p.doc", "width_px": 320, "height_px": 180,
            "path": png}}
    ]});
    let s = dir.join("rendu.json");
    std::fs::write(&s, serde_json::to_vec(&script).unwrap()).unwrap();
    let out = Command::cargo_bin("plancraft-cli")
        .unwrap()
        .env("PLANCRAFT_DATA_DIR", dir.join("donnees"))
        // Aucun affichage : le rendu se fait hors écran.
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args(["run", &s.display().to_string()])
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    if v["error"]["code"] == "render_unavailable"
        && std::env::var_os("PLANCRAFT_REQUIRE_GPU").is_none()
    {
        eprintln!("rendu ignoré : {v}");
        return;
    }
    assert_eq!(out.status.code(), Some(0), "{v}");
    assert_eq!(v["results"][3]["output"]["ai_generated"], false);
    let bytes = std::fs::read(&png).unwrap();
    assert!(bytes.starts_with(b"\x89PNG"));
    let _ = std::fs::remove_dir_all(&dir);
}
