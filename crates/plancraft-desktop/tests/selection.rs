//! S24.17 : sélection multiple, poignées, copier-coller et menu contextuel, pilotés comme le fait
//! la coquille (appui, mouvement, relâchement en pixels, clavier).

use std::sync::{Arc, Mutex, MutexGuard};

use plancraft_commands::SystemEnv;
use plancraft_desktop::handles::HandleKind;
use plancraft_desktop::Pointer;
use plancraft_desktop::{Desktop, UiError};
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
            std::env::temp_dir().join(format!("plancraft-selection-{name}-{}", std::process::id()));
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

/// Application avec un projet ouvert (mode avancé), les murs `walls` tracés et la vue dessinée.
/// `None` sans rendu (pas d'interface graphique) : le pointage n'est pas possible.
fn app(dir: &Dir, walls: &[[[f64; 2]; 2]]) -> Option<(Desktop, String)> {
    let env = Arc::new(SystemEnv::with_data_dir(dir.0.join("donnees")));
    let mut d = Desktop::with_adapter(env, "fr", Adapter::Software);
    d.resize(800, 600);
    d.new_project("Sélection").unwrap();
    d.set_mode("advanced").unwrap();
    let doc = d.doc().unwrap().to_owned();
    let level = d.levels().unwrap()["active"].clone();
    for w in walls {
        d.execute(
            "wall.create",
            json!({ "doc": doc, "level_id": level, "points": w, "thickness": 200 }),
        )
        .unwrap();
    }
    d.execute("view.fit", json!({ "doc": doc })).ok();
    if let Err(e) = d.frame() {
        assert!(
            e.code == "render_unavailable" && std::env::var_os("PLANCRAFT_REQUIRE_GPU").is_none(),
            "rendu : {e:?}"
        );
        return None;
    }
    Some((d, doc))
}

/// Quatre murs séparés : deux à gauche (x de 0 à 2 000), deux à droite (x de 4 000 à 6 000).
const WALLS: [[[f64; 2]; 2]; 4] = [
    [[0.0, 0.0], [2000.0, 0.0]],
    [[0.0, 2000.0], [2000.0, 2000.0]],
    [[4000.0, 0.0], [6000.0, 0.0]],
    [[4000.0, 2000.0], [6000.0, 2000.0]],
];

fn px(d: &Desktop, p: [f64; 2]) -> [f64; 2] {
    d.to_screen(p).unwrap()
}

/// Glisse du point `from` au point `to` (mm), bouton gauche enfoncé.
fn drag(d: &mut Desktop, from: [f64; 2], to: [f64; 2], shift: bool) -> Result<(), UiError> {
    let (a, b) = (px(d, from), px(d, to));
    d.press(a)?;
    d.pointer(Pointer::Move([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]))?;
    d.pointer(Pointer::Move(b))?;
    d.release(b, shift)
}

fn click(d: &mut Desktop, p: [f64; 2], shift: bool) {
    let p = px(d, p);
    d.press(p).unwrap();
    d.release(p, shift).unwrap();
}

fn walls(d: &mut Desktop) -> Vec<Value> {
    let doc = d.doc().unwrap().to_owned();
    d.execute("wall.list", json!({ "doc": doc })).unwrap()["walls"]
        .as_array()
        .unwrap()
        .clone()
}

fn wall_ids(d: &mut Desktop) -> Vec<String> {
    walls(d)
        .iter()
        .map(|w| w["wall_id"].as_str().unwrap().to_owned())
        .collect()
}

fn selected(d: &mut Desktop) -> Vec<String> {
    d.selection()
        .unwrap()
        .object_ids
        .iter()
        .map(|i| i.to_string())
        .collect()
}

fn select(d: &mut Desktop, ids: &[String]) {
    let doc = d.doc().unwrap().to_owned();
    d.execute("selection.set", json!({ "doc": doc, "object_ids": ids }))
        .unwrap();
}

/// Dernière opération de l'historique : commande et entrée.
fn last_op(d: &mut Desktop) -> (String, Value) {
    let doc = d.doc().unwrap().to_owned();
    let out = d.execute("history.list", json!({ "doc": doc })).unwrap();
    let op = out["ops"]
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .find(|o| o["undone"] == false)
        .unwrap()
        .clone();
    (op["command"].as_str().unwrap().to_owned(), op)
}

fn handle(d: &Desktop, kind: HandleKind, role: &str) -> [f64; 2] {
    d.selection_handles()
        .into_iter()
        .find(|h| h.kind == kind && h.role.as_deref() == Some(role))
        .unwrap_or_else(|| panic!("poignée {role}"))
        .point
}

fn near(a: &Value, b: [f64; 2], tol: f64) -> bool {
    (0..2).all(|i| (a[i].as_f64().unwrap() - b[i]).abs() <= tol)
}

#[test]
fn req01_req02_rectangle_contenu_ou_touche() {
    let _g = gpu();
    let dir = Dir::new("rectangle");
    let Some((mut d, _)) = app(&dir, &WALLS) else {
        return;
    };
    let ids = wall_ids(&mut d);
    // Gauche-droite : les deux murs entiers ; le mur du haut à droite n'est que coupé.
    drag(&mut d, [-300.0, -300.0], [4500.0, 2300.0], false).unwrap();
    assert_eq!(selected(&mut d), ids[..2]);
    // Droite-gauche : touchés.
    drag(&mut d, [4500.0, 2300.0], [1500.0, -300.0], false).unwrap();
    assert_eq!(selected(&mut d), ids);
    drag(&mut d, [4500.0, 2300.0], [1500.0, 500.0], false).unwrap();
    assert_eq!(selected(&mut d), vec![ids[1].clone(), ids[3].clone()]);
    // Maj : s'ajoute à la sélection.
    drag(&mut d, [-300.0, -300.0], [2300.0, 300.0], true).unwrap();
    assert_eq!(selected(&mut d).len(), 3);
    // Pendant le tracé : rectangle visible, puis Échap l'abandonne sans rien changer.
    let (a, b) = (px(&d, [-300.0, -300.0]), px(&d, [3000.0, 3000.0]));
    d.press(a).unwrap();
    d.pointer(Pointer::Move(b)).unwrap();
    assert!(!d.marquee().unwrap().crossing());
    d.key("Escape").unwrap();
    d.release(b, false).unwrap();
    assert_eq!(selected(&mut d).len(), 3);
}

#[test]
fn req03_maj_clic_ajoute_et_retire() {
    let _g = gpu();
    let dir = Dir::new("maj");
    let Some((mut d, _)) = app(&dir, &WALLS) else {
        return;
    };
    let ids = wall_ids(&mut d);
    click(&mut d, [500.0, 0.0], false);
    assert_eq!(selected(&mut d), ids[..1]);
    click(&mut d, [500.0, 2000.0], true);
    assert_eq!(selected(&mut d), ids[..2]);
    click(&mut d, [500.0, 0.0], true);
    assert_eq!(selected(&mut d), ids[1..2]);
    // Maj dans le vide : la sélection reste ; clic simple : elle se vide.
    click(&mut d, [3000.0, 1000.0], true);
    assert_eq!(selected(&mut d).len(), 1);
    click(&mut d, [3000.0, 1000.0], false);
    assert!(selected(&mut d).is_empty());
}

#[test]
fn req04_calque_verrouille_ignore() {
    let _g = gpu();
    let dir = Dir::new("verrou");
    let Some((mut d, doc)) = app(&dir, &WALLS) else {
        return;
    };
    let ids = wall_ids(&mut d);
    let layer = d
        .execute("layer.create", json!({ "doc": doc, "name": "Existant" }))
        .unwrap()["layer_id"]
        .clone();
    d.execute(
        "object.set_layer",
        json!({ "doc": doc, "object_ids": [ids[0]], "layer_id": layer }),
    )
    .unwrap();
    d.execute(
        "layer.update",
        json!({ "doc": doc, "layer_id": layer, "locked": true }),
    )
    .unwrap();
    drag(&mut d, [-300.0, -300.0], [2300.0, 2300.0], false).unwrap();
    assert_eq!(selected(&mut d), ids[1..2]);
    click(&mut d, [500.0, 0.0], false);
    assert!(selected(&mut d).is_empty());
}

/// Suppr sur une cote dont le calque est verrouillé : le refus dit pourquoi, comme pour un mur.
#[test]
fn supprimer_une_cote_verrouillee() {
    let _g = gpu();
    let dir = Dir::new("cote-verrou");
    let Some((mut d, doc)) = app(&dir, &WALLS) else {
        return;
    };
    let cote = json!({ "doc": doc, "view_id": "plan", "kind": "linear",
                       "anchors": [{ "point": [0, 0] }, { "point": [1500, 0] }] });
    let id = d.execute("dimension.create", cote).unwrap()["dimension_id"].clone();
    let layers = d.execute("layer.list", json!({ "doc": doc })).unwrap();
    let layers = layers["layers"].as_array().unwrap();
    let layer = &layers.iter().find(|l| l["name"] == "Cotes").unwrap()["layer_id"];
    d.execute(
        "layer.update",
        json!({ "doc": doc, "layer_id": layer, "locked": true }),
    )
    .unwrap();
    d.execute("selection.set", json!({ "doc": doc, "object_ids": [id] }))
        .unwrap();
    assert_eq!(d.key("Delete").unwrap_err().code, "layer_locked");
    let found = json!({ "doc": doc, "view_id": "plan" });
    let list = d.execute("dimension.list", found).unwrap();
    assert_eq!(list["manual"]["dimensions"][0]["id"], id);
}

#[test]
fn req05_req09_req12_deplacer_par_la_poignee() {
    let _g = gpu();
    let dir = Dir::new("deplacer");
    let Some((mut d, _)) = app(&dir, &WALLS) else {
        return;
    };
    let ids = wall_ids(&mut d);
    select(&mut d, &ids[..2]);
    let c = handle(&d, HandleKind::Move, "move");
    assert_eq!(c, [1000.0, 1000.0]);
    let (before, n) = (walls(&mut d), d.history_len());
    let still = d.frame().unwrap().unwrap().rgba.clone();
    let (a, b) = (px(&d, c), px(&d, [2000.0, 1500.0]));
    d.press(a).unwrap();
    d.pointer(Pointer::Move(b)).unwrap();
    // Aperçu : l'image change, pas le projet.
    let ghost = d.frame().unwrap().unwrap().rgba.clone();
    assert_ne!(still, ghost);
    assert_eq!(walls(&mut d), before);
    assert_eq!(d.history_len(), n);
    d.release(b, false).unwrap();
    assert_eq!(d.history_len(), n + 1);
    assert_eq!(last_op(&mut d).0, "edit.move");
    let after = walls(&mut d);
    let mm = 0.5;
    assert!(
        near(&after[0]["start"], [1000.0, 500.0], mm),
        "{}",
        after[0]
    );
    assert!(near(&after[1]["end"], [3000.0, 2500.0], mm), "{}", after[1]);
    assert_eq!(selected(&mut d), ids[..2]);
    d.undo().unwrap();
    assert_eq!(walls(&mut d), before);
}

#[test]
fn req06_tourner_par_pas_de_15_degres() {
    let _g = gpu();
    let dir = Dir::new("tourner");
    let Some((mut d, _)) = app(&dir, &WALLS) else {
        return;
    };
    let ids = wall_ids(&mut d);
    select(&mut d, &ids[..2]);
    let h = handle(&d, HandleKind::Rotate, "rotate");
    let c = [1000.0, 1000.0];
    let turned = |deg: f64| {
        let (s, k) = deg.to_radians().sin_cos();
        let v = [h[0] - c[0], h[1] - c[1]];
        [c[0] + k * v[0] - s * v[1], c[1] + s * v[0] + k * v[1]]
    };
    drag(&mut d, h, turned(37.0), false).unwrap();
    assert_eq!(last_op(&mut d).0, "edit.rotate");
    // 30° retenus : le milieu du premier mur tourne de 30° autour du centre.
    let w = walls(&mut d)[0].clone();
    let dx = w["end"][0].as_f64().unwrap() - w["start"][0].as_f64().unwrap();
    let dy = w["end"][1].as_f64().unwrap() - w["start"][1].as_f64().unwrap();
    assert!((dy.atan2(dx).to_degrees() - 30.0).abs() < 0.01);
    // Moins d'un demi-pas : rien, pas d'opération.
    let n = d.history_len();
    let h = handle(&d, HandleKind::Rotate, "rotate");
    drag(&mut d, h, [h[0] + 120.0, h[1]], false).unwrap();
    assert_eq!(d.history_len(), n);
    // Angle tapé, pris tel quel : clic sur la poignée, 37, Entrée.
    click(&mut d, h, false);
    assert!(d.dragging().is_some());
    for k in ["3", "7", "Enter"] {
        d.key(k).unwrap();
    }
    let w = walls(&mut d)[0].clone();
    let dx = w["end"][0].as_f64().unwrap() - w["start"][0].as_f64().unwrap();
    let dy = w["end"][1].as_f64().unwrap() - w["start"][1].as_f64().unwrap();
    assert!((dy.atan2(dx).to_degrees() - 67.0).abs() < 0.01);
}

#[test]
fn req07_etirer_un_mur_seul() {
    let _g = gpu();
    let dir = Dir::new("etirer");
    let Some((mut d, _)) = app(&dir, &[[[0.0, 0.0], [4000.0, 0.0]]]) else {
        return;
    };
    let ids = wall_ids(&mut d);
    select(&mut d, &ids);
    drag(&mut d, [4000.0, 0.0], [4600.0, 0.0], false).unwrap();
    assert_eq!(last_op(&mut d).0, "wall.update");
    let w = walls(&mut d)[0].clone();
    assert!(near(&w["end"], [4600.0, 0.0], 0.5), "{w}");
    assert!(near(&w["start"], [0.0, 0.0], 0.0), "{w}");
    // Longueur tapée : 500 mm de plus dans la direction du glissement.
    let end = [w["end"][0].as_f64().unwrap(), 0.0];
    let (a, b) = (px(&d, end), px(&d, [end[0] + 200.0, 0.0]));
    d.press(a).unwrap();
    d.pointer(Pointer::Move(b)).unwrap();
    for k in ["5", "0", "0", "m", "m", "Enter"] {
        d.key(k).unwrap();
    }
    d.release(b, false).unwrap();
    let w = walls(&mut d)[0].clone();
    assert!(near(&w["end"], [end[0] + 500.0, 0.0], 0.5), "{w}");
}

#[test]
fn req08_distance_tapee_pendant_le_glissement() {
    let _g = gpu();
    let dir = Dir::new("saisie");
    let Some((mut d, _)) = app(&dir, &WALLS) else {
        return;
    };
    let ids = wall_ids(&mut d);
    select(&mut d, &ids[..2]);
    let c = handle(&d, HandleKind::Move, "move");
    let (a, b) = (px(&d, c), px(&d, [c[0] + 300.0, c[1]]));
    d.press(a).unwrap();
    d.pointer(Pointer::Move(b)).unwrap();
    for k in ["1", ",", "2", " ", "m", "Enter"] {
        d.key(k).unwrap();
    }
    d.release(b, false).unwrap();
    assert!(near(&walls(&mut d)[0]["start"], [1200.0, 0.0], 0.01));
    assert_eq!(selected(&mut d), ids[..2]);
}

#[test]
fn req10_copier_coller_au_curseur_et_dupliquer() {
    let _g = gpu();
    let dir = Dir::new("coller");
    let Some((mut d, _)) = app(&dir, &WALLS) else {
        return;
    };
    let ids = wall_ids(&mut d);
    select(&mut d, &ids[..1]);
    d.edit_action("copy").unwrap();
    let at = px(&d, [5000.0, 1000.0]);
    d.pointer(Pointer::Move(at)).unwrap();
    d.edit_action("paste").unwrap();
    assert_eq!(last_op(&mut d).0, "edit.paste");
    let all = walls(&mut d);
    assert_eq!(all.len(), 5);
    // Centré sur le curseur, et sélectionné.
    assert!(near(&all[4]["start"], [4000.0, 1000.0], 0.5), "{}", all[4]);
    assert_eq!(selected(&mut d), vec![all[4]["wall_id"].as_str().unwrap()]);
    d.edit_action("duplicate").unwrap();
    assert_eq!(walls(&mut d).len(), 6);
    assert_eq!(last_op(&mut d).0, "edit.duplicate");
}

#[test]
fn req11_menu_contextuel() {
    let _g = gpu();
    let dir = Dir::new("menu");
    let Some((mut d, _)) = app(&dir, &WALLS) else {
        return;
    };
    let ids = wall_ids(&mut d);
    let nothing = px(&d, [3000.0, 1000.0]);
    assert!(d.context_menu(nothing).unwrap().is_empty());
    // Clic droit sur un mur : il devient la sélection.
    let at = px(&d, [500.0, 0.0]);
    let menu = d.context_menu(at).unwrap();
    assert_eq!(selected(&mut d), ids[..1]);
    let labels: Vec<&str> = menu.iter().map(|e| e.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "Dupliquer",
            "Symétrie",
            "Réseau",
            "Supprimer",
            "Marquer comme existant",
            "Marquer comme neuf",
            "Propriétés"
        ]
    );
    assert_eq!(menu[0].shortcut.as_deref(), Some("CmdOrCtrl+D"));
    assert!(menu.iter().all(|e| e.enabled));
    assert_eq!(menu[2].children[1].id, "array:3");
    // Symétrie : deux clics donnent l'axe.
    d.edit_action("mirror").unwrap();
    assert_eq!(
        d.command_bar().unwrap().hint.as_deref(),
        Some("edit-hint-mirror-0")
    );
    click(&mut d, [3000.0, -1000.0], false);
    click(&mut d, [3000.0, 3000.0], false);
    assert_eq!(last_op(&mut d).0, "edit.mirror");
    assert_eq!(d.status().tool, "select");
    assert_eq!(walls(&mut d).len(), 4);
    d.undo().unwrap();
    // Réseau de 3 : deux clics donnent le pas.
    select(&mut d, &ids[..1]);
    d.edit_action("array:3").unwrap();
    click(&mut d, [3000.0, -1500.0], false);
    click(&mut d, [3000.0, -1000.0], false);
    assert_eq!(last_op(&mut d).0, "edit.array");
    assert_eq!(walls(&mut d).len(), 6);
    // Propriétés : le panneau s'ouvre.
    select(&mut d, &ids[..1]);
    d.edit_action("properties").unwrap();
    assert_eq!(d.layout().unwrap()["active"]["right"], "inspector");
}

#[test]
fn req13_refus_message_et_apercu_revenu() {
    let _g = gpu();
    let dir = Dir::new("refus");
    let Some((mut d, doc)) = app(&dir, &WALLS) else {
        return;
    };
    let ids = wall_ids(&mut d);
    let door = d
        .execute(
            "door.place",
            json!({ "doc": doc, "wall_id": ids[2], "kind": "swing", "offset": 500,
                    "width": 900, "height": 2100 }),
        )
        .unwrap()["opening_id"]
        .as_str()
        .unwrap()
        .to_owned();
    // Un mur et la porte d'un autre mur : la porte sortirait du sien.
    select(&mut d, &[ids[0].clone(), door]);
    d.frame().unwrap();
    let before = walls(&mut d);
    let c = handle(&d, HandleKind::Move, "move");
    let e = drag(&mut d, c, [c[0] + 1500.0, c[1]], false).unwrap_err();
    assert_eq!(e.code, "opening_out_of_wall");
    assert!(!e.message.is_empty() && !e.message.contains("error-"));
    assert!(d.dragging().is_none());
    assert_eq!(walls(&mut d), before);
}

#[test]
fn req14_suppr_retire_tout_en_une_operation() {
    let _g = gpu();
    let dir = Dir::new("suppr");
    let Some((mut d, _)) = app(&dir, &WALLS) else {
        return;
    };
    let ids = wall_ids(&mut d);
    let (before, n) = (walls(&mut d), d.history_len());
    select(&mut d, &ids[..3]);
    d.key("Delete").unwrap();
    assert_eq!(walls(&mut d).len(), 1);
    assert_eq!(d.history_len(), n + 1);
    assert_eq!(last_op(&mut d).0, "edit.delete");
    d.undo().unwrap();
    assert_eq!(walls(&mut d), before);
    // Flèches et `r` sur un ensemble de murs.
    select(&mut d, &ids[..2]);
    d.key("ArrowRight").unwrap();
    assert!(near(&walls(&mut d)[0]["start"], [10.0, 0.0], 0.0));
    d.key("r").unwrap();
    assert_eq!(last_op(&mut d).0, "edit.rotate");
}

/// S24.22 : un objet choisi à un autre niveau (arbre par pièce) n'a pas de poignées sur ce plan.
#[test]
fn s24_22_pas_de_poignee_d_un_autre_niveau() {
    let _g = gpu();
    let dir = Dir::new("autre-niveau");
    let Some((mut d, doc)) = app(&dir, &WALLS[..1]) else {
        return;
    };
    let here = d.levels().unwrap()["active"].clone();
    let up = d
        .execute(
            "level.create",
            json!({ "doc": doc, "name": "Étage", "kind": "storey", "storey_height": 2700, "floor_thickness": 200 }),
        )
        .unwrap()["level_id"]
        .clone();
    let wall = d
        .execute(
            "wall.create",
            json!({ "doc": doc, "level_id": up, "points": WALLS[1], "thickness": 200 }),
        )
        .unwrap()["wall_ids"][0]
        .clone();
    d.set_level(serde_json::from_value(here).unwrap()).unwrap();
    d.execute("selection.set", json!({ "doc": doc, "object_ids": [wall] }))
        .unwrap();
    assert!(d.selection_handles().is_empty());
    d.set_level(serde_json::from_value(up).unwrap()).unwrap();
    assert!(!d.selection_handles().is_empty());
}

/// #648 : le surlignage d'un mur reste sur le mur ; les cotes automatiques qui le mesurent, avec
/// leurs lignes d'attache, n'en font pas partie.
#[test]
fn surlignage_limite_au_mur_choisi() {
    let _g = gpu();
    let dir = Dir::new("surlignage");
    let env = Arc::new(SystemEnv::with_data_dir(dir.0.join("donnees")));
    let mut d = Desktop::with_adapter(env, "fr", Adapter::Software);
    d.resize(800, 600);
    d.open(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/samples/maison-de-ville.plancraft"
    ))
    .unwrap();
    if d.frame().is_err() {
        return;
    }
    let walls: Vec<_> = {
        let level = d.levels().unwrap()["active"].clone();
        let ws = d.shared_workspace();
        let ws = ws.lock().unwrap();
        let p = &ws.doc(d.doc().unwrap()).unwrap().project;
        let l = p.levels.iter().find(|l| json!(l.id) == level).unwrap();
        l.walls
            .iter()
            .map(|w| (w.id, w.start, w.end, w.thickness))
            .collect()
    };
    // Un repère d'altitude, dessiné comme une cote, se surligne quand il est choisi.
    let input = json!({ "doc": d.doc().unwrap(), "view_id": "plan", "point": [1000, 1000] });
    let out = d.execute("level_mark.create", input).unwrap();
    let mark = serde_json::from_value(out["mark_id"].clone()).unwrap();
    let mut renderer = plancraft_render::PlanRenderer::new(Adapter::Software).unwrap();
    let ws = d.shared_workspace();
    let frame = plancraft_render::interactive::plan_frame(
        &mut renderer,
        &ws.lock().unwrap(),
        d.doc().unwrap(),
        "plan",
        [800, 600],
    )
    .unwrap();
    assert!(!frame.outlines(&[mark]).is_empty(), "repère choisi");
    for (id, a, b, t) in walls {
        let lines = frame.outlines(&[id]);
        assert!(!lines.is_empty(), "{id}");
        // Un raccord d'angle peut dépasser du bout du mur, d'une épaisseur de mur voisin.
        let m = 2.0 * t.max(300.0);
        for [x, y] in lines.into_iter().flatten() {
            assert!(
                x >= a[0].min(b[0]) - m && x <= a[0].max(b[0]) + m,
                "{id} : x {x}"
            );
            assert!(
                y >= a[1].min(b[1]) - m && y <= a[1].max(b[1]) + m,
                "{id} : y {y}"
            );
        }
    }
}

/// #713 : une pièce ouverte se supprime par le menu et la touche Suppr ; fermée, non. Un clic droit
/// sur elle ne remplace pas un ensemble choisi.
#[test]
fn supprimer_une_piece_ouverte() {
    let _g = gpu();
    let dir = Dir::new("piece-ouverte");
    let square = [
        [[0.0, 0.0], [4000.0, 0.0]],
        [[4000.0, 0.0], [4000.0, 3000.0]],
        [[4000.0, 3000.0], [0.0, 3000.0]],
        [[0.0, 3000.0], [0.0, 0.0]],
    ];
    let Some((mut d, doc)) = app(&dir, &square) else {
        return;
    };
    let ids = wall_ids(&mut d);
    let rooms = |d: &mut Desktop| {
        let out = d.execute("room.list", json!({ "doc": doc })).unwrap();
        out["rooms"].as_array().unwrap().len()
    };
    let inside = px(&d, [1200.0, 800.0]);
    let delete = |menu: &[plancraft_desktop::selection::MenuEntry]| {
        menu.iter().find(|e| e.id == "delete").map(|e| e.enabled)
    };
    assert_eq!(rooms(&mut d), 1);
    assert_eq!(delete(&d.context_menu(inside).unwrap()), Some(false));
    select(&mut d, &ids[..1]);
    d.key("Delete").unwrap();
    d.frame().unwrap();
    let inside = px(&d, [1200.0, 800.0]);
    select(&mut d, &ids[1..3]);
    d.context_menu(inside).unwrap();
    assert_eq!(selected(&mut d), ids[1..3]);
    select(&mut d, &[]);
    assert_eq!(delete(&d.context_menu(inside).unwrap()), Some(true));
    d.key("Delete").unwrap();
    assert_eq!((rooms(&mut d), walls(&mut d).len()), (0, 3));
    d.undo().unwrap();
    assert_eq!(rooms(&mut d), 1);
}
