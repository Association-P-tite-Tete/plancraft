//! S24.19 : rénovation à la souris (outil Démolir, phase active, marquage existant ou neuf).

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

/// Image du plan, dont dépend l'objet visé sous le curseur. Faux : pas de moteur de rendu (macOS en
/// CI), l'essai s'arrête là ; `PLANCRAFT_REQUIRE_GPU` en fait un échec.
fn drawn(d: &mut Desktop) -> bool {
    match d.frame() {
        Ok(_) => true,
        Err(e) => {
            assert!(
                e.code == "render_unavailable"
                    && std::env::var_os("PLANCRAFT_REQUIRE_GPU").is_none(),
                "rendu : {e:?}"
            );
            false
        }
    }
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

/// Choix du sélecteur de la barre d'outils (REQ-04) : l'appel même de l'interface.
fn set_phase(d: &mut Desktop, phase: &str) {
    d.ui_call("project.set_info", json!({ "active_phase": phase }))
        .unwrap();
}

/// Pixel de la vue où tombe le point `world` du plan.
fn px(d: &Desktop, world: [f64; 2]) -> [f64; 2] {
    d.to_screen(world).unwrap()
}

fn click(d: &mut Desktop, world: [f64; 2]) {
    let at = px(d, world);
    d.press(at).unwrap();
    d.release(at, false).unwrap();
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
    set_phase(&mut d, "existing");
    let ph = d.phases().unwrap();
    assert_eq!(ph.active_phase, "existing");
    assert_eq!(ph.banner, Some("renovation-banner-existing"));
    let w = walls(&mut d, &doc, &level);
    assert_eq!(phase_of(&mut d, &doc, &w[0])["created"], "existing");
    set_phase(&mut d, "new");
    assert_eq!(d.phases().unwrap().banner, None);
}

/// REQ-01 : Démolir un mur existant le marque démoli, en une opération annulable.
#[test]
fn req01_demolish_existing() {
    let _g = gpu();
    let dir = Dir::new("demolish");
    let (mut d, doc, level) = app(&dir);
    set_phase(&mut d, "existing");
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

/// Un élément déjà démoli visé de nouveau : message, aucune opération ; dans une sélection, seul
/// ce qui tient encore est démoli.
#[test]
fn already_demolished_is_refused() {
    let _g = gpu();
    let dir = Dir::new("deja");
    let (mut d, doc, level) = app(&dir);
    set_phase(&mut d, "existing");
    let w = walls(&mut d, &doc, &level);
    d.demolish(&ids(&w[..1])).unwrap();
    let before = d.history_len();
    let err = d.demolish(&ids(&w[..1])).unwrap_err();
    assert_eq!(err.message, "Cet élément est déjà démoli.");
    assert_eq!(d.history_len(), before);
    d.demolish(&ids(&w[..2])).unwrap();
    assert_eq!(d.history_len(), before + 1);
    assert_eq!(phase_of(&mut d, &doc, &w[1])["demolished"], true);
}

/// Deux projets de même nom se distinguent par leur document.
#[test]
fn status_names_the_document() {
    let _g = gpu();
    let dir = Dir::new("document");
    let (mut d, doc, _level) = app(&dir);
    assert_eq!(d.status().doc.as_deref(), Some(doc.as_str()));
    d.new_project("Rénovation").unwrap();
    assert!(d.status().doc.is_some_and(|other| other != doc));
    d.close().unwrap();
    assert_eq!(d.status().doc, None);
}

/// REQ-03 : une sélection de trois éléments mêlant neuf et existant : existants démolis en une
/// opération, neuf laissé tel quel.
#[test]
fn req03_selection_in_one_operation() {
    let _g = gpu();
    let dir = Dir::new("selection");
    let (mut d, doc, level) = app(&dir);
    set_phase(&mut d, "existing");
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

/// REQ-01, REQ-02 : au clic, l'élément visé seulement ; survolé, il se montre « à démolir ».
#[test]
fn req01_req02_click_demolishes() {
    let _g = gpu();
    let dir = Dir::new("clic");
    let (mut d, doc, level) = app(&dir);
    set_phase(&mut d, "existing");
    let w = walls(&mut d, &doc, &level);
    d.execute(
        "phase.set",
        json!({ "doc": doc, "object_ids": [w[2]], "created": "new" }),
    )
    .unwrap();
    d.fit().unwrap();
    if !drawn(&mut d) {
        return;
    }
    d.set_tool("renovation-demolish").unwrap();
    let at = px(&d, [2000.0, 0.0]);
    d.pointer(Pointer::Move(at)).unwrap();
    assert!(d.aimed_demolition().is_some(), "mur visé non montré");
    let at = px(&d, [2000.0, 3000.0]);
    d.pointer(Pointer::Move(at)).unwrap();
    assert!(d.aimed_demolition().is_none(), "mur neuf montré");
    let before = d.history_len();
    d.pointer(Pointer::Click(at)).unwrap_err();
    assert_eq!(d.history_len(), before);
    // Le contour « à démolir » ne survit ni à une annulation ni à un changement de projet.
    let at = px(&d, [2000.0, 0.0]);
    d.pointer(Pointer::Move(at)).unwrap();
    assert!(d.aimed_demolition().is_some());
    d.undo().unwrap();
    assert!(d.aimed_demolition().is_none(), "contour après annulation");
    d.redo().unwrap();
    click(&mut d, [2000.0, 0.0]);
    assert_eq!(d.history_len(), before + 1);
    assert_eq!(phase_of(&mut d, &doc, &w[0])["demolished"], true);
}

/// Curseur hachuré : montré avec l'outil Démolir seul, à côté du pointeur, de taille fixe à
/// l'écran ; la touche X prend l'outil, D reste aux cotes.
#[test]
fn hatched_cursor_and_shortcut() {
    let _g = gpu();
    let dir = Dir::new("curseur");
    let (mut d, _doc, _level) = app(&dir);
    d.key("d").unwrap();
    assert_eq!(
        d.execute("tool.get", json!({})).unwrap()["command"],
        "dimension.create"
    );
    assert!(d.demolish_cursor(0.1).is_none());
    d.key("x").unwrap();
    assert_eq!(
        d.execute("tool.get", json!({})).unwrap()["command"],
        "phase.demolish"
    );
    assert!(d.demolish_cursor(0.1).is_none(), "pointeur hors de la vue");
    let at = px(&d, [1000.0, 1000.0]);
    d.pointer(Pointer::Move(at)).unwrap();
    for scale in [0.05, 0.5] {
        let o = d.demolish_cursor(scale).unwrap();
        // Un contour et ses hachures.
        assert!(o.strokes.len() > 4);
        for p in o.strokes.iter().flatten() {
            let (x, y) = ((p[0] - 1000.0) * scale, (1000.0 - p[1]) * scale);
            assert!(
                (11.0..=29.0).contains(&x) && (11.0..=29.0).contains(&y),
                "{x} {y}"
            );
        }
    }
    d.key("Escape").unwrap();
    d.key("Escape").unwrap();
    assert!(d.demolish_cursor(0.1).is_none(), "outil quitté");
}

/// REQ-06 : entrées du menu contextuel, grisées sur ce qui n'a pas de phase.
#[test]
fn req06_context_menu() {
    let _g = gpu();
    let dir = Dir::new("menu");
    let (mut d, doc, level) = app(&dir);
    let w = walls(&mut d, &doc, &level);
    d.fit().unwrap();
    if !drawn(&mut d) {
        return;
    }
    let at = px(&d, [2000.0, 0.0]);
    let menu = d.context_menu(at).unwrap();
    let e = menu.iter().find(|e| e.id == "phase:existing").unwrap();
    assert!(e.enabled);
    assert_eq!(e.label, "Marquer comme existant");
    d.edit_action("phase:existing").unwrap();
    assert_eq!(phase_of(&mut d, &doc, &w[0])["created"], "existing");
    assert_eq!(phase_of(&mut d, &doc, &w[1])["created"], "new");
}

/// Une pièce de 4 m × 3 m et un désordre posé d'un clic sur son mur du bas.
fn defect(d: &mut Desktop, doc: &str, level: &Value, at: [f64; 2]) -> Value {
    d.execute(
        "wall.create",
        json!({ "doc": doc, "level_id": level, "thickness": 200, "closed": true,
                "points": [[0, 0], [4000, 0], [4000, 3000], [0, 3000]] }),
    )
    .unwrap();
    d.fit().unwrap();
    d.set_tool("defect-add").unwrap();
    click(d, at);
    d.execute("defect.list", json!({ "doc": doc })).unwrap()["defects"][0].clone()
}

/// Champ de texte vidé dans les propriétés : effacé là où la commande le permet, refusé avec un
/// message sinon ; jamais sans effet ni sans mot.
#[test]
fn champ_vide_efface_ou_refuse() {
    let _g = gpu();
    let dir = Dir::new("champ-vide");
    let (mut d, doc, level) = app(&dir);
    let found = defect(&mut d, &doc, &level, [2000.0, 60.0]);
    assert!(found["wall_id"].is_string(), "{found}");
    let read = |d: &mut Desktop| {
        d.execute("defect.list", json!({ "doc": doc })).unwrap()["defects"][0].clone()
    };
    d.set_property("comment", json!("Fissure")).unwrap();
    assert_eq!(read(&mut d)["comment"], "Fissure");
    d.set_property("comment", json!("")).unwrap();
    let now = read(&mut d);
    assert_eq!(now["comment"].as_str().unwrap_or_default(), "", "{now}");
    d.set_property("wall_id", json!("")).unwrap();
    assert!(read(&mut d)["wall_id"].is_null());

    let select = |d: &mut Desktop, id: &Value| {
        let sel = json!({ "doc": doc, "object_ids": [id] });
        d.execute("selection.set", sel).unwrap();
    };
    let get = |d: &mut Desktop, id: &Value| {
        let o = json!({ "doc": doc, "object_id": id });
        d.execute("object.get", o).unwrap()["object"]["properties"].clone()
    };
    let pipe = d
        .execute(
            "plumb.pipe.create",
            json!({ "doc": doc, "level_id": level, "network": "waste", "diameter_mm": 40,
                    "points": [[500, 1000, 0], [2500, 1000, 0]] }),
        )
        .unwrap()["pipe_id"]
        .clone();
    select(&mut d, &pipe);
    d.set_property("material", json!("PVC")).unwrap();
    assert_eq!(get(&mut d, &pipe)["material"], "PVC");
    d.set_property("material", json!("")).unwrap();
    let now = get(&mut d, &pipe);
    assert_eq!(now["material"].as_str().unwrap_or_default(), "", "{now}");

    let room = found["room_id"].clone();
    select(&mut d, &room);
    let before = get(&mut d, &room);
    for field in ["name", "color"] {
        let e = d.set_property(field, json!("")).unwrap_err();
        assert_eq!(e.code, "invalid_input", "{field}");
        assert!(!e.message.is_empty());
    }
    assert_eq!(get(&mut d, &room), before);
}

/// REQ-07, REQ-09, REQ-10 : repère au point cliqué, dans sa pièce, choisi et modifiable ; la vue
/// le cadre ; l'annulation le retire.
#[test]
fn req07_req10_defect() {
    let _g = gpu();
    let dir = Dir::new("desordre");
    let (mut d, doc, level) = app(&dir);
    let found = defect(&mut d, &doc, &level, [2000.0, 60.0]);
    let p: [f64; 2] = serde_json::from_value(found["position"].clone()).unwrap();
    // Point cliqué, au pixel près : ni l'axe ni la face du mur ne l'attirent.
    assert!(
        (p[0] - 2000.0).abs() < 1.0 && (p[1] - 60.0).abs() < 1.0,
        "{p:?}"
    );
    assert!(found["room_id"].is_string(), "{found}");
    assert!(!found["room_name"].as_str().unwrap().is_empty());
    let id = found["defect_id"].clone();
    let form = d.inspector().unwrap().unwrap();
    assert_eq!(
        (form.category.as_str(), form.command.as_str()),
        ("defect", "defect.update")
    );
    d.set_property("severity", json!(3)).unwrap();
    d.set_property("kind", json!("damp")).unwrap();
    let list = d.execute("defect.list", json!({ "doc": doc })).unwrap();
    assert_eq!(list["defects"][0]["severity"], 3);
    assert_eq!(list["defects"][0]["kind"], "damp");
    let fit = d
        .ui_call("view.fit", json!({ "view_id": "plan", "object_ids": [id] }))
        .unwrap();
    let b: [f64; 4] = serde_json::from_value(fit["bbox"].clone()).unwrap();
    assert!(b[0] < p[0] && p[0] < b[2] && b[1] < p[1] && p[1] < b[3]);
    // Un repère choisi ne se démolit pas et n'a pas de phase.
    assert_eq!(d.mark_phase("new").unwrap_err().code, "selection_required");
    // Suppr retire le désordre choisi, annulable.
    let sel = json!({ "doc": doc, "object_ids": [id] });
    d.execute("selection.set", sel).unwrap();
    let lines = d.log_len();
    d.edit_action("delete").unwrap();
    assert_eq!(d.log_len(), lines + 1, "une seule ligne au journal");
    let list = d.execute("defect.list", json!({ "doc": doc })).unwrap();
    assert_eq!(list["defects"], json!([]));
    d.undo().unwrap();
    let list = d.execute("defect.list", json!({ "doc": doc })).unwrap();
    assert_eq!(list["defects"][0]["defect_id"], id);
    for _ in 0..3 {
        d.undo().unwrap();
    }
    let list = d.execute("defect.list", json!({ "doc": doc })).unwrap();
    assert_eq!(list["defects"], json!([]));
}

/// REQ-07 : un désordre cliqué sur un mur le suit quand on le déplace ; au milieu de la pièce,
/// il reste libre.
#[test]
fn req07_defect_follows_the_clicked_wall() {
    let _g = gpu();
    let dir = Dir::new("suit");
    let (mut d, doc, level) = app(&dir);
    let found = defect(&mut d, &doc, &level, [2000.0, 60.0]);
    let wall = found["wall_id"].clone();
    assert!(wall.is_string(), "{found}");
    d.set_tool("defect-add").unwrap();
    click(&mut d, [2000.0, 1500.0]);
    let list = d.execute("defect.list", json!({ "doc": doc })).unwrap()["defects"].clone();
    assert!(list[1].get("wall_id").is_none(), "{list}");
    d.execute(
        "edit.move",
        json!({ "doc": doc, "ids": [wall.clone()], "vector": [0, -500] }),
    )
    .unwrap();
    let moved = d.execute("defect.list", json!({ "doc": doc })).unwrap()["defects"].clone();
    let y = |v: &Value| v["position"][1].as_f64().unwrap();
    assert!((y(&moved[0]) - y(&list[0]) + 500.0).abs() < 0.02);
    assert_eq!(moved[1]["position"], list[1]["position"]);
    // L'inspecteur montre le mur d'accroche.
    let id = found["defect_id"].clone();
    d.execute("selection.set", json!({ "doc": doc, "object_ids": [id] }))
        .unwrap();
    let form = d.inspector().unwrap().unwrap();
    let field = form.fields.iter().find(|f| f.name == "wall_id").unwrap();
    assert_eq!(field.value, wall);
}

/// Suppr sur un mur et deux désordres : une seule annulation rend le tout, un seul
/// rétablissement le retire.
#[test]
fn delete_wall_and_defects_in_one_undo() {
    let _g = gpu();
    let dir = Dir::new("suppr");
    let (mut d, doc, level) = app(&dir);
    let mut chosen = walls(&mut d, &doc, &level)[..1].to_vec();
    for x in [1000, 2000] {
        let input = json!({ "doc": doc, "level_id": level, "position": [x, 1000],
                            "kind": "crack", "severity": 1 });
        let out = d.execute("defect.add", input).unwrap();
        chosen.push(out["defect_id"].as_str().unwrap().to_owned());
    }
    let count = |d: &mut Desktop| {
        let list = |d: &mut Desktop, name: &str, key: &str| {
            let out = d.execute(name, json!({ "doc": doc })).unwrap();
            out[key].as_array().unwrap().len()
        };
        (
            list(d, "wall.list", "walls"),
            list(d, "defect.list", "defects"),
        )
    };
    assert_eq!(count(&mut d), (3, 2));
    let sel = json!({ "doc": doc, "object_ids": chosen });
    d.execute("selection.set", sel).unwrap();
    d.edit_action("delete").unwrap();
    assert_eq!(count(&mut d), (2, 0));
    d.undo().unwrap();
    assert_eq!(count(&mut d), (3, 2));
    d.redo().unwrap();
    assert_eq!(count(&mut d), (2, 0));
}

/// REQ-11 : le rapport passe par le dialogue d'export (emplacement, progression) sans figurer
/// parmi les formats ni changer le format retenu ; son nom ne vise pas le dossier de plans.
#[test]
fn req11_visit_report() {
    let _g = gpu();
    let dir = Dir::new("rapport");
    let (mut d, doc, level) = app(&dir);
    defect(&mut d, &doc, &level, [2000.0, 60.0]);
    let dialog = d.export_dialog().unwrap();
    assert!(dialog.formats.iter().all(|f| f.command != "visit.report"));
    let (format, stem) = dialog.target("visit_report").unwrap();
    assert_eq!(format.extensions, [".pdf"]);
    assert_eq!(stem, "Rénovation - Rapport de visite");
    let kept = dialog.format.clone();
    let path = dir.0.join("rapport.pdf");
    let req =
        serde_json::from_value(json!({ "format": "visit_report", "path": path.to_string_lossy() }))
            .unwrap();
    d.export_start(req).unwrap();
    let done = d.export_wait(60_000);
    assert_eq!(
        serde_json::to_value(done.state).unwrap(),
        "done",
        "{done:?}"
    );
    assert!(std::fs::read(&path).unwrap().starts_with(b"%PDF"));
    assert_eq!(d.export_dialog().unwrap().format, kept);
}
