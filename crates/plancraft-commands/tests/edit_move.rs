//! Tests de la story S24.17 : déplacer, tourner et supprimer un ensemble (tableau
//! « Vérification », part des commandes).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{registry, CommandError, Env, Registry, Workspace};
use serde_json::{json, Value};

struct TestEnv(AtomicU64);
impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        1_796_651_100_000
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
    l0: String,
    /// Boîte fermée 4000 × 3000 : murs sud, est, nord, ouest.
    walls: Vec<String>,
}

fn new_doc(reg: &Registry<Workspace>, ws: &mut Workspace, name: &str) -> String {
    reg.execute("project.new", json!({"name": name, "country": "FR"}), ws)
        .unwrap()
        .output["doc"]
        .as_str()
        .unwrap()
        .to_owned()
}

impl T {
    fn new() -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = new_doc(&reg, &mut ws, "Maison");
        let l0 = ws.docs[&doc].project.levels[0].id.to_string();
        let mut t = Self {
            reg,
            ws,
            doc,
            l0: l0.clone(),
            walls: Vec::new(),
        };
        let out = t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[0, 0], [4000, 0], [4000, 3000], [0, 3000]],
                   "closed": true, "thickness": 200, "height": 2500}),
        );
        t.walls = out["wall_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect();
        t
    }
    fn exec(&mut self, name: &str, mut input: Value) -> Result<Value, CommandError> {
        if input.get("doc").is_none() && name != "edit.clipboard" {
            input["doc"] = self.doc.clone().into();
        }
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }
    fn run(&mut self, name: &str, input: Value) -> Value {
        self.exec(name, input)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
    }
    fn door(&mut self, wall: usize, extra: Value) -> String {
        let mut input = json!({"wall_id": self.walls[wall], "kind": "swing", "offset": 500,
                               "width": 900, "height": 2100});
        for (k, v) in extra.as_object().unwrap() {
            input[k] = v.clone();
        }
        self.run("door.place", input)["opening_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }
    fn project(&self) -> Value {
        serde_json::to_value(&self.ws.docs[&self.doc].project).unwrap()
    }
    /// Ce qui doit revenir à l'identique après une annulation : niveaux, liaisons, calques.
    fn state(&self) -> Value {
        let p = self.project();
        json!([
            p["levels"],
            p["electrical_links"],
            p["object_layers"],
            p["wall_types"]
        ])
    }
    fn level(&self, i: usize) -> Value {
        self.project()["levels"][i].clone()
    }
    fn wall(&self, id: &str) -> Value {
        self.level(0)["walls"]
            .as_array()
            .unwrap()
            .iter()
            .find(|w| w["id"] == id)
            .cloned()
            .unwrap_or_else(|| panic!("mur {id}"))
    }
    fn device(&self, id: &str) -> Value {
        self.level(0)["electrical_devices"]
            .as_array()
            .unwrap()
            .iter()
            .find(|w| w["id"] == id)
            .cloned()
            .unwrap_or_else(|| panic!("appareil {id}"))
    }
    fn rooms(&mut self) -> Vec<Value> {
        let l0 = self.l0.clone();
        self.run("room.list", json!({"level_id": l0}))["rooms"]
            .as_array()
            .unwrap()
            .clone()
    }
    fn strs(v: &Value) -> Vec<String> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_str().unwrap().to_owned())
            .collect()
    }
    fn undo(&mut self) {
        self.run("history.undo", json!({}));
    }
    fn ops(&mut self) -> usize {
        self.run("history.list", json!({}))["total"]
            .as_u64()
            .unwrap() as usize
    }
    fn furniture(&mut self, point: [f64; 2]) -> String {
        let l0 = self.l0.clone();
        self.run(
            "library.place",
            json!({"level_id": l0, "item_id": "sofa-3", "point": point}),
        )["object_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }
    /// Prise accrochée au mur `wall`, vers `point` (face intérieure).
    fn socket(&mut self, wall: usize, point: [f64; 2]) -> String {
        let (l0, w) = (self.l0.clone(), self.walls[wall].clone());
        self.run(
            "elec.place",
            json!({"level_id": l0, "kind": "socket", "point": point, "wall_id": w}),
        )["device_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }
    fn upstairs(&mut self) -> String {
        self.run(
            "level.create",
            json!({"name": "R+1", "kind": "storey", "storey_height": 2700, "floor_thickness": 200}),
        )["level_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }
}

#[test]
fn req05_req12_murs_et_porte_en_une_operation() {
    let mut t = T::new();
    let door = t.door(3, json!({"offset": 600}));
    let socket = t.socket(0, [2000.0, 150.0]);
    let before = t.state();
    let n = t.ops();
    // Trois murs et la porte du quatrième : elle glisse dans son mur (de haut en bas).
    let mut ids: Vec<String> = t.walls[..3].to_vec();
    ids.push(door.clone());
    let out = t.run("edit.move", json!({"ids": ids, "vector": [1000, 500]}));
    assert_eq!(T::strs(&out["moved"]), ids);
    assert_eq!(out["detached"], json!([]));
    assert_eq!(t.wall(&ids[0])["start"], json!([1000.0, 500.0]));
    assert_eq!(t.wall(&ids[0])["end"], json!([5000.0, 500.0]));
    let west = t.wall(&t.walls[3].clone());
    assert_eq!(west["start"], json!([0.0, 3000.0]));
    assert_eq!(west["openings"][0]["offset"], json!(100.0));
    // La prise suit son mur sans avoir été choisie.
    assert_eq!(t.device(&socket)["wall"]["wall_id"], t.walls[0].as_str());
    assert!((t.device(&socket)["point"][0].as_f64().unwrap() - 3000.0).abs() < 0.01);
    assert_eq!(t.ops(), n + 1);
    t.undo();
    assert_eq!(t.state(), before);
}

#[test]
fn req05_boite_deplacee_garde_sa_piece() {
    let mut t = T::new();
    let room = t.rooms()[0]["room_id"].clone();
    t.run("room.update", json!({"room_id": room, "name": "Bain"}));
    let before = t.state();
    let ids = t.walls.clone();
    t.run("edit.move", json!({"ids": ids, "vector": [10000, 0]}));
    let rooms = t.rooms();
    assert_eq!(rooms.len(), 1);
    assert_eq!(rooms[0]["name"], "Bain");
    assert_eq!(rooms[0]["room_id"], room);
    t.undo();
    assert_eq!(t.state(), before);
    // Rétablir donne le même état que la commande.
    t.run("history.redo", json!({}));
    assert_eq!(t.wall(&ids[0])["start"], json!([10000.0, 0.0]));
}

#[test]
fn req06_rotation_autour_d_un_centre() {
    let mut t = T::new();
    let ids = t.walls.clone();
    let bed = t.furniture([1000.0, 1000.0]);
    let before = t.state();
    let mut all = ids.clone();
    all.push(bed.clone());
    let out = t.run(
        "edit.rotate",
        json!({"ids": all, "center": [2000, 1500], "angle_deg": 90}),
    );
    assert_eq!(T::strs(&out["rotated"]), all);
    // (0, 0) → (3500, -500).
    assert_eq!(t.wall(&ids[0])["start"], json!([3500.0, -500.0]));
    let o = t.level(0)["objects"][0].clone();
    assert_eq!(o["point"], json!([2500.0, 500.0]));
    assert_eq!(o["rotation_deg"], json!(90.0));
    assert_eq!(t.rooms().len(), 1);
    t.undo();
    assert_eq!(t.state(), before);
}

#[test]
fn accroche_gardee_le_long_du_mur_sinon_detachee() {
    let mut t = T::new();
    let s = t.socket(0, [2000.0, 150.0]);
    let offset = t.device(&s)["wall"]["offset"].as_f64().unwrap();
    let out = t.run("edit.move", json!({"ids": [s], "vector": [500, 0]}));
    assert_eq!(out["detached"], json!([]));
    assert_eq!(
        t.device(&s)["wall"]["offset"].as_f64().unwrap(),
        offset + 500.0
    );
    let y = t.device(&s)["point"][1].as_f64().unwrap();
    let out = t.run("edit.move", json!({"ids": [s], "vector": [0, 800]}));
    assert_eq!(T::strs(&out["detached"]), vec![s.clone()]);
    assert!(t.device(&s)["wall"].is_null());
    assert_eq!(t.device(&s)["point"][1].as_f64().unwrap(), y + 800.0);
}

#[test]
fn req13_porte_hors_de_son_mur_refusee() {
    let mut t = T::new();
    let door = t.door(0, json!({}));
    let before = t.state();
    let n = t.ops();
    for v in [[-600, 0], [5000, 0]] {
        let e = t
            .exec("edit.move", json!({"ids": [door], "vector": v}))
            .unwrap_err();
        assert_eq!(e.code, "opening_out_of_wall");
        assert_eq!(e.path, "/vector");
    }
    // Perpendiculaire au mur : la porte ne bouge pas (projection sur l'axe).
    t.run("edit.move", json!({"ids": [door], "vector": [0, 900]}));
    assert_eq!(t.state(), before);
    assert_eq!(t.ops(), n + 1);
    // Une porte ne tourne pas sans son mur.
    let e = t
        .exec(
            "edit.rotate",
            json!({"ids": [door], "center": [0, 0], "angle_deg": 90}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

#[test]
fn refus_inconnu_piece_et_calque_verrouille() {
    let mut t = T::new();
    let ids = t.walls.clone();
    let e = t
        .exec(
            "edit.move",
            json!({"ids": ["0193d2a0-0000-7000-8000-0000000000ff"], "vector": [1, 1]}),
        )
        .unwrap_err();
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("object_not_found", "/ids/0")
    );
    let room = t.rooms()[0]["room_id"].clone();
    for name in ["edit.move", "edit.delete"] {
        let mut input = json!({"ids": [ids[0], room]});
        if name == "edit.move" {
            input["vector"] = json!([1, 1]);
        }
        let e = t.exec(name, input).unwrap_err();
        assert_eq!(
            (e.code.as_str(), e.path.as_str()),
            ("invalid_input", "/ids/1")
        );
    }
    // Calque des murs verrouillé.
    let layers = t.run("layer.list", json!({}));
    let walls = layers["layers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| {
            l["name"]
                .as_str()
                .is_some_and(|n| n.contains("Murs") || n.contains("Walls"))
        })
        .unwrap()["layer_id"]
        .clone();
    t.run("layer.update", json!({"layer_id": walls, "locked": true}));
    for (name, input) in [
        ("edit.move", json!({"ids": ids, "vector": [1, 1]})),
        (
            "edit.rotate",
            json!({"ids": ids, "center": [0, 0], "angle_deg": 15}),
        ),
        ("edit.delete", json!({"ids": ids})),
    ] {
        assert_eq!(
            t.exec(name, input).unwrap_err().code,
            "layer_locked",
            "{name}"
        );
    }
}

#[test]
fn deplacement_vers_un_autre_niveau() {
    let mut t = T::new();
    let up = t.upstairs();
    let door = t.door(0, json!({}));
    let socket = t.socket(0, [2000.0, 150.0]);
    let bed = t.furniture([2000.0, 1500.0]);
    let before = t.state();
    let mut ids = t.walls.clone();
    ids.push(bed);
    let n = t.ops();
    t.run(
        "edit.move",
        json!({"ids": ids, "vector": [0, 0], "level_id": up}),
    );
    let (l0, l1) = (t.level(0), t.level(1));
    assert!(l0["walls"].as_array().is_none_or(|w| w.is_empty()));
    assert_eq!(l1["walls"].as_array().unwrap().len(), 4);
    assert_eq!(l1["walls"][0]["openings"][0]["id"], door.as_str());
    assert_eq!(l1["electrical_devices"][0]["id"], socket.as_str());
    assert_eq!(l1["objects"].as_array().unwrap().len(), 1);
    assert_eq!(l1["rooms"].as_array().unwrap().len(), 1);
    assert_eq!(t.ops(), n + 1);
    t.undo();
    assert_eq!(t.state(), before);
    let e = t
        .exec(
            "edit.move",
            json!({"ids": [door], "vector": [0, 0], "level_id": up}),
        )
        .unwrap_err();
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("invalid_input", "/level_id")
    );
}

#[test]
fn req14_suppression_en_une_operation() {
    let mut t = T::new();
    let door = t.door(0, json!({}));
    let window = t.run(
        "window.place",
        json!({"wall_id": t.walls[1], "kind": "single", "offset": 500, "width": 900,
               "height": 1200, "sill": 900}),
    )["opening_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let socket = t.socket(0, [2000.0, 150.0]);
    let bed = t.furniture([2000.0, 1500.0]);
    let before = t.state();
    let n = t.ops();
    // La porte part avec son mur ; la fenêtre est retirée d'un mur qui reste.
    let ids = vec![t.walls[0].clone(), door, window, socket, bed];
    let out = t.run("edit.delete", json!({"ids": ids}));
    assert_eq!(T::strs(&out["deleted"]), ids);
    let l = t.level(0);
    assert_eq!(l["walls"].as_array().unwrap().len(), 3);
    assert!(l["walls"][0]["openings"]
        .as_array()
        .is_none_or(|o| o.is_empty()));
    assert!(l["objects"].as_array().is_none_or(|o| o.is_empty()));
    assert!(l["electrical_devices"]
        .as_array()
        .is_none_or(|o| o.is_empty()));
    assert_eq!(t.ops(), n + 1);
    t.undo();
    assert_eq!(t.state(), before);
}

#[test]
fn selection_basculee() {
    let mut t = T::new();
    let (a, b) = (t.walls[0].clone(), t.walls[1].clone());
    t.run("selection.set", json!({"object_ids": [a]}));
    let out = t.run(
        "selection.set",
        json!({"object_ids": [a, b], "mode": "toggle"}),
    );
    assert_eq!(T::strs(&out["object_ids"]), vec![b]);
}

#[test]
fn ensembles_acceptes_par_l_interface() {
    use plancraft_commands::edit_move::{deletable, movable, rotatable};
    let mut t = T::new();
    let door = t.door(0, json!({}));
    let room = t.rooms()[0]["room_id"].as_str().unwrap().to_owned();
    let parse = |v: &[String]| -> Vec<_> { v.iter().map(|s| s.parse().unwrap()).collect() };
    let all = parse(&[t.walls[1].clone(), door.clone(), room]);
    let p = &t.ws.docs[&t.doc].project;
    assert_eq!(movable(p, &all), all[..2]);
    assert_eq!(rotatable(p, &all), all[..1]);
    assert_eq!(deletable(p, &all), all[..2]);
}

/// #713 : une pièce dont les murs ont disparu se retire, avec son calepinage ; son plancher garde
/// son contour. Une annulation remet tout.
#[test]
fn piece_ouverte_retiree() {
    use plancraft_commands::edit_move::deletable;
    let mut t = T::new();
    let room = t.rooms()[0]["room_id"].as_str().unwrap().to_owned();
    let l0 = t.l0.clone();
    t.run("floor.layout.set", json!({"room_id": room, "material_id": "tile", "tile": {"w": 600, "h": 600}, "joint": 3, "pattern": "straight"}));
    t.run("slab.create", json!({"level_id": l0, "room_id": room}));
    t.run(
        "dropceiling.create",
        json!({"level_id": l0, "room_id": room, "height": 2300}),
    );
    t.run(
        "room.set_heated",
        json!({"room_ids": [room], "heated": false}),
    );
    t.run(
        "material.apply",
        json!({"target": {"kind": "room", "id": room}, "material_id": "tile"}),
    );
    let layer = t.run("layer.create", json!({"name": "Pièces à part"}))["layer_id"].clone();
    t.run(
        "object.set_layer",
        json!({"object_ids": [room], "layer_id": layer}),
    );
    // Fermée : refusée, seule ou avec ses murs.
    let e = t.exec("edit.delete", json!({"ids": [room]})).unwrap_err();
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("invalid_input", "/ids/0")
    );
    let (a, b) = (t.walls[0].clone(), t.walls[1].clone());
    t.run("edit.delete", json!({"ids": [a]}));
    assert_eq!(t.rooms()[0]["state"], "not_closed");
    let id = [room.parse().unwrap()];
    assert_eq!(deletable(&t.ws.docs[&t.doc].project, &id), id);
    let (before, n) = (t.state(), t.ops());
    // Avec un mur restant, en une seule opération.
    let out = t.run("edit.delete", json!({"ids": [room, b]}));
    assert_eq!(out["deleted"], json!([room, b]));
    assert!(t.rooms().is_empty());
    let l = t.level(0);
    assert!(l["floor_layouts"].as_array().is_none_or(|x| x.is_empty()));
    let slab = l["slabs"].as_array().unwrap().last().unwrap().clone();
    assert_eq!(slab["basis"]["kind"], "free");
    assert_eq!(slab["polygon"][0].as_array().unwrap().len(), 4);
    // Rien ne garde l'identifiant de la pièce : faux plafond libre, réglages retirés.
    assert_eq!(
        l["drop_ceilings"][0]["polygon"][0]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    let left = serde_json::to_string(&t.ws.docs[&t.doc].project).unwrap();
    assert!(!left.contains(&room));
    assert_eq!(t.ops(), n + 1);
    t.undo();
    assert_eq!(t.state(), before);
    t.run("history.redo", json!({}));
    assert!(t.rooms().is_empty());
    // Refermer l'espace crée une nouvelle pièce.
    t.run("wall.create", json!({"level_id": l0, "points": [[0, 3000], [0, 0], [4000, 0], [4000, 3000]], "thickness": 200, "height": 2500}));
    assert_eq!(t.rooms().len(), 1);
    assert_ne!(t.rooms()[0]["room_id"], json!(room));
}
