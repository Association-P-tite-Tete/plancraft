//! S24.14 : outils Pinceau et Pipette (hôte `face` du moteur de gestes) en vue plan, pilotés
//! comme le fait la coquille (pointeur en pixels).

use std::sync::{Arc, Mutex, MutexGuard};

use plancraft_commands::SystemEnv;
use plancraft_desktop::{Desktop, Pointer};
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
            std::env::temp_dir().join(format!("plancraft-pinceau-{name}-{}", std::process::id()));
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

/// Projet d'une pièce de 4 × 3 m fermée par quatre murs ; rend l'application, les murs et la
/// pièce.
fn app(dir: &Dir) -> (Desktop, Vec<Value>, Value) {
    let env = Arc::new(SystemEnv::with_data_dir(dir.0.join("donnees")));
    let mut d = Desktop::with_adapter(env, "fr", Adapter::Software);
    d.resize(800, 600);
    d.new_project("Pinceau").unwrap();
    let level = d.levels().unwrap()["active"].clone();
    let walls = d
        .ui_call(
            "wall.create",
            json!({ "level_id": level, "points": [[0, 0], [4000, 0], [4000, 3000], [0, 3000]], "closed": true, "thickness": 200 }),
        )
        .unwrap()["wall_ids"]
        .as_array()
        .unwrap()
        .clone();
    let rooms = d
        .ui_call("room.detect", json!({ "level_id": level }))
        .unwrap();
    let room = [&rooms["created"], &rooms["updated"]]
        .iter()
        .find_map(|v| v.get(0).cloned())
        .unwrap_or(Value::Null);
    assert!(room.is_string(), "{rooms}");
    d.ui_call("view.fit", json!({ "view_id": "plan" })).ok();
    (d, walls, room)
}

/// Clic au point `world` (mm) sur la vue dessinée à jour, comme après un rafraîchissement.
fn try_click(d: &mut Desktop, world: [f64; 2]) -> Result<(), plancraft_desktop::UiError> {
    if let Err(e) = d.frame() {
        assert!(
            e.code == "render_unavailable" && std::env::var_os("PLANCRAFT_REQUIRE_GPU").is_none(),
            "rendu : {e:?}"
        );
    }
    let px = d.to_screen(world).unwrap();
    d.pointer(Pointer::Move(px))?;
    d.pointer(Pointer::Click(px))
}

fn pick(d: &mut Desktop, object: &Value, face: &str) -> Value {
    d.ui_call(
        "material.pick",
        json!({ "object_id": object, "face": face }),
    )
    .unwrap()["material_id"]
        .clone()
}

fn history(d: &mut Desktop) -> u64 {
    d.ui_call("history.list", json!({})).unwrap()["total"]
        .as_u64()
        .unwrap()
}

/// REQ-03, REQ-09 : le Pinceau sur le sol de la pièce pose le matériau choisi en une opération ;
/// annuler rend l'ancien.
#[test]
fn req03_req09_pinceau_sur_le_sol() {
    let _g = gpu();
    let dir = Dir::new("sol");
    let (mut d, _, room) = app(&dir);
    let before = pick(&mut d, &room, "floor");
    d.ui_call(
        "tool.set",
        json!({ "tool": "brush", "params": { "material_id": "tile" } }),
    )
    .unwrap();
    d.sync_tool();
    assert_eq!(d.ui_call("tool.get", json!({})).unwrap()["gesture"], "host");
    let n = history(&mut d);
    try_click(&mut d, [2000.0, 1500.0]).unwrap();
    assert_eq!(pick(&mut d, &room, "floor"), "tile");
    assert_eq!(history(&mut d), n + 1);
    d.ui_call("history.undo", json!({})).unwrap();
    assert_eq!(pick(&mut d, &room, "floor"), before);
}

/// REQ-04 : hors de toute face, `material-brush-no-face` et historique inchangé.
#[test]
fn req04_hors_de_toute_face() {
    let _g = gpu();
    let dir = Dir::new("vide");
    let (mut d, _, _) = app(&dir);
    d.ui_call(
        "tool.set",
        json!({ "tool": "brush", "params": { "material_id": "tile" } }),
    )
    .unwrap();
    d.sync_tool();
    let n = history(&mut d);
    let e = try_click(&mut d, [9000.0, 9000.0]).unwrap_err();
    assert_eq!(e.code, "material_brush_no_face");
    assert!(e.message.contains("Aucune face"), "{}", e.message);
    assert_eq!(history(&mut d), n);
}

/// S24.21/REQ-05 : le Pinceau déjà en main n'atteint plus une pièce ni un mur masqués.
#[test]
fn s24_21_pinceau_sans_effet_sur_un_objet_masque() {
    let _g = gpu();
    let dir = Dir::new("masque");
    let (mut d, _, _) = app(&dir);
    d.ui_call(
        "tool.set",
        json!({ "tool": "brush", "params": { "material_id": "tile" } }),
    )
    .unwrap();
    d.sync_tool();
    d.ui_call(
        "view.visibility.set",
        json!({ "view_id": "plan", "trades": ["dimensions"] }),
    )
    .unwrap();
    let n = history(&mut d);
    for at in [[2000.0, 1500.0], [2000.0, 0.0]] {
        let e = try_click(&mut d, at).unwrap_err();
        assert_eq!(e.code, "material_brush_no_face");
    }
    assert_eq!(history(&mut d), n);
}

/// REQ-05, REQ-07 : côté du mur selon le clic ; la Pipette reprend le matériau et repasse au
/// Pinceau ; « Retirer » (matériau nul) enlève l'affectation.
#[test]
fn req05_req07_pipette_et_retrait() {
    let _g = gpu();
    let dir = Dir::new("mur");
    let (mut d, walls, _) = app(&dir);
    let south = walls[0].clone();
    let before_left = pick(&mut d, &south, "left");
    // Mur sud tracé vers l'est : l'intérieur (y > 0) est son côté gauche.
    d.ui_call(
        "tool.set",
        json!({ "tool": "brush", "params": { "material_id": "render" } }),
    )
    .unwrap();
    d.sync_tool();
    try_click(&mut d, [2000.0, 60.0]).unwrap();
    assert_eq!(pick(&mut d, &south, "left"), "render");
    assert_ne!(pick(&mut d, &south, "right"), "render");
    d.ui_call("tool.set", json!({ "tool": "eyedropper" }))
        .unwrap();
    d.sync_tool();
    d.ui_call(
        "tool.set",
        json!({ "tool": "brush", "params": { "material_id": "tile" } }),
    )
    .unwrap();
    d.ui_call("tool.set", json!({ "tool": "eyedropper" }))
        .unwrap();
    d.sync_tool();
    try_click(&mut d, [2000.0, 60.0]).unwrap();
    let tool = d.ui_call("tool.get", json!({})).unwrap();
    assert_eq!(tool["tool"], "brush");
    assert_eq!(tool["params"]["material_id"], "render");
    d.ui_call(
        "tool.set",
        json!({ "tool": "brush", "params": { "material_id": null } }),
    )
    .unwrap();
    d.sync_tool();
    try_click(&mut d, [2000.0, 60.0]).unwrap();
    assert_eq!(pick(&mut d, &south, "left"), before_left);
}

/// REQ-03, REQ-04, REQ-05 en 3D : le Pinceau et la Pipette prennent la face sous le clic, sans
/// toucher à la sélection ; dans le ciel, `material-brush-no-face`.
#[test]
fn req03_req04_req05_en_3d() {
    let _g = gpu();
    let dir = Dir::new("3d");
    let (mut d, walls, _) = app(&dir);
    let south = walls[0].clone();
    // Face au mur sud, depuis le sud : le centre de la vue est sur sa face extérieure (droite).
    d.open_view("3d", None).unwrap();
    d.ui_call(
        "view.3d.set_camera",
        json!({ "position": [2000, -6000, 1200], "target": [2000, 0, 1200] }),
    )
    .unwrap();
    d.ui_call(
        "tool.set",
        json!({ "tool": "brush", "params": { "material_id": "render" } }),
    )
    .unwrap();
    d.sync_tool();
    let n = history(&mut d);
    d.pointer(Pointer::Click([400.0, 300.0])).unwrap();
    assert_eq!(pick(&mut d, &south, "right"), "render");
    assert_ne!(pick(&mut d, &south, "left"), "render");
    assert_eq!(history(&mut d), n + 1);
    let sel = d.ui_call("selection.get", json!({})).unwrap();
    assert!(
        !sel.to_string().contains(south.as_str().unwrap()),
        "sélection inchangée : {sel}"
    );
    let e = d.pointer(Pointer::Click([400.0, 3.0])).unwrap_err();
    assert_eq!(e.code, "material_brush_no_face");
    assert_eq!(history(&mut d), n + 1);
    d.ui_call("tool.set", json!({ "tool": "eyedropper" }))
        .unwrap();
    d.sync_tool();
    d.pointer(Pointer::Click([400.0, 300.0])).unwrap();
    let tool = d.ui_call("tool.get", json!({})).unwrap();
    assert_eq!(tool["tool"], "brush");
    assert_eq!(tool["params"]["material_id"], "render");
    assert_eq!(history(&mut d), n + 1);
}

fn brush(d: &mut Desktop, params: Value) {
    d.ui_call("tool.set", json!({ "tool": "brush", "params": params }))
        .unwrap();
    d.sync_tool();
}

/// REQ-03 : le Pinceau repris sans matériau garde le dernier choisi, même après « Retirer » ;
/// il n'efface jamais la finition.
#[test]
fn req03_pinceau_repris_garde_le_dernier_materiau() {
    let _g = gpu();
    let dir = Dir::new("repris");
    let (mut d, walls, room) = app(&dir);
    brush(&mut d, json!({ "material_id": "tile" }));
    try_click(&mut d, [2000.0, 1500.0]).unwrap();
    d.set_tool("select").unwrap();
    d.set_tool("brush").unwrap();
    let tool = d.ui_call("tool.get", json!({})).unwrap();
    assert_eq!(tool["params"]["material_id"], "tile");
    try_click(&mut d, [2000.0, 1500.0]).unwrap();
    assert_eq!(pick(&mut d, &room, "floor"), "tile");
    // Par `tool.set` sans paramètre (assistant, ligne de commande) : même reprise.
    d.ui_call("tool.set", json!({ "tool": "select" })).unwrap();
    d.sync_tool();
    d.ui_call("tool.set", json!({ "tool": "brush" })).unwrap();
    d.sync_tool();
    try_click(&mut d, [2000.0, 60.0]).unwrap();
    assert_eq!(pick(&mut d, &walls[0], "left"), "tile");
    // « Retirer » n'est pas un matériau : le Pinceau repris ensuite pose le dernier.
    brush(&mut d, json!({ "material_id": null }));
    try_click(&mut d, [2000.0, 60.0]).unwrap();
    d.set_tool("brush").unwrap();
    try_click(&mut d, [2000.0, 60.0]).unwrap();
    assert_eq!(
        pick(&mut d, &walls[0], "left"),
        "tile",
        "sans quitter l'outil"
    );
    brush(&mut d, json!({ "material_id": null }));
    try_click(&mut d, [2000.0, 60.0]).unwrap();
    d.set_tool("select").unwrap();
    d.set_tool("brush").unwrap();
    try_click(&mut d, [2000.0, 60.0]).unwrap();
    assert_eq!(pick(&mut d, &walls[0], "left"), "tile");
}

/// REQ-03 : Pinceau pris sans jamais choisir de matériau, le clic est refusé avec un message et
/// la finition reste.
#[test]
fn req03_pinceau_sans_materiau_refuse() {
    let _g = gpu();
    let dir = Dir::new("sans");
    let (mut d, _, room) = app(&dir);
    d.ui_call(
        "material.apply",
        json!({ "material_id": "tile", "target": { "kind": "face", "id": room, "face": "floor" } }),
    )
    .unwrap();
    d.set_tool("brush").unwrap();
    let n = history(&mut d);
    let e = try_click(&mut d, [2000.0, 1500.0]).unwrap_err();
    assert_eq!(e.code, "material_brush_no_material");
    assert!(e.message.contains("Aucun matériau choisi"), "{}", e.message);
    assert_eq!(pick(&mut d, &room, "floor"), "tile");
    assert_eq!(history(&mut d), n);
}

/// REQ-05, REQ-07 : Pipette sans matériau connu, « Retirer » sur une face nue ou qui hérite :
/// un message, sans opération.
#[test]
fn req05_req07_messages_sans_effet() {
    let _g = gpu();
    let dir = Dir::new("messages");
    let (mut d, _, room) = app(&dir);
    let n = history(&mut d);
    d.set_tool("eyedropper").unwrap();
    let e = try_click(&mut d, [2000.0, 1500.0]).unwrap_err();
    assert_eq!(e.code, "material_pick_none");
    brush(&mut d, json!({ "material_id": null }));
    let e = try_click(&mut d, [2000.0, 1500.0]).unwrap_err();
    assert_eq!(e.code, "material_brush_nothing");
    assert_eq!(history(&mut d), n);
    d.ui_call(
        "material.apply",
        json!({ "material_id": "tile", "target": { "kind": "room", "id": room } }),
    )
    .unwrap();
    let n = history(&mut d);
    let e = try_click(&mut d, [2000.0, 1500.0]).unwrap_err();
    assert_eq!(e.code, "material_brush_inherited");
    assert_eq!(history(&mut d), n);
}

/// REQ-03 : mur aligné sur une face (tout le corps d'un côté du tracé) : les deux faces
/// s'atteignent, de part et d'autre du milieu du corps.
#[test]
fn req03_mur_aligne_les_deux_faces() {
    let _g = gpu();
    let dir = Dir::new("aligne");
    let (mut d, _, _) = app(&dir);
    let level = d.levels().unwrap()["active"].clone();
    let w = d
        .ui_call(
            "wall.create",
            json!({ "level_id": level, "points": [[0, 5000], [4000, 5000]], "thickness": 300, "alignment": "right" }),
        )
        .unwrap()["wall_ids"][0]
        .clone();
    d.ui_call("view.fit", json!({ "view_id": "plan" })).ok();
    brush(&mut d, json!({ "material_id": "tile" }));
    try_click(&mut d, [2000.0, 5250.0]).unwrap();
    brush(&mut d, json!({ "material_id": "render" }));
    try_click(&mut d, [2000.0, 5050.0]).unwrap();
    assert_eq!(pick(&mut d, &w, "left"), "tile");
    assert_eq!(pick(&mut d, &w, "right"), "render");
}
