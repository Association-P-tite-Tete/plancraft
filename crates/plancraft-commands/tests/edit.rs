//! Tests de la story S01.9 : copier, coller, dupliquer, symétrie et réseau (tableau
//! « Vérification »).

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
    fn ids(v: &Value) -> Vec<String> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_str().unwrap().to_owned())
            .collect()
    }
    /// Socket accrochée au mur `wall` à environ `x` du départ (face intérieure).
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
}

fn close(a: &Value, b: f64) -> bool {
    (a.as_f64().unwrap() - b).abs() < 0.01
}

fn area(poly: &Value) -> f64 {
    let ring = poly[0].as_array().unwrap();
    let mut a = 0.0;
    for i in 0..ring.len() {
        let (p, q) = (&ring[i], &ring[(i + 1) % ring.len()]);
        a += p[0].as_f64().unwrap() * q[1].as_f64().unwrap()
            - q[0].as_f64().unwrap() * p[1].as_f64().unwrap();
    }
    (a / 2.0).abs()
}

#[test]
fn req01_copier_extrait_conforme_au_format() {
    let mut t = T::new();
    let door = t.door(0, json!({}));
    let mut ids = t.walls.clone();
    ids.push(door);
    let out = t.run("edit.copy", json!({"ids": ids}));
    assert_eq!(out["count"], 5);
    assert_eq!(out["kinds"], json!({"wall": 4, "opening": 1}));
    assert_eq!(out["bbox"], json!([0.0, 0.0, 4000.0, 3000.0]));
    // Extrait validé par les sous-schémas du format.
    let schema: Value = serde_json::from_str(
        &std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../docs/format/project.schema.json"
        ))
        .unwrap(),
    )
    .unwrap();
    let wall = json!({"$defs": schema["$defs"], "$ref": "#/$defs/Wall"});
    let v = jsonschema::draft202012::new(&wall).unwrap();
    let ex = serde_json::to_value(t.ws.clipboard.as_ref().unwrap()).unwrap();
    assert_eq!(ex["walls"].as_array().unwrap().len(), 4);
    for w in ex["walls"].as_array().unwrap() {
        assert!(v.is_valid(w), "{w}");
    }
    let clip = t.run("edit.clipboard", json!({}));
    assert_eq!(clip["count"], 5);
    assert_eq!(clip["source_doc"], t.doc.as_str());
}

#[test]
fn req02_coller_avec_decalage() {
    let mut t = T::new();
    t.door(0, json!({}));
    let ids = t.walls.clone();
    t.run("edit.copy", json!({"ids": ids}));
    let out = t.run("edit.paste", json!({"offset": [5000, 0]}));
    let created = T::ids(&out["created"]);
    assert_eq!(created.len(), 4);
    assert!(created.iter().all(|c| !t.walls.contains(c)));
    let south = t.wall(&created[0]);
    assert_eq!(south["start"], json!([5000.0, 0.0]));
    assert_eq!(south["end"], json!([9000.0, 0.0]));
    // La porte suit son mur, avec un nouvel identifiant.
    let orig = t.wall(&t.walls[0].clone());
    assert_eq!(
        south["openings"][0]["offset"],
        orig["openings"][0]["offset"]
    );
    assert_ne!(south["openings"][0]["id"], orig["openings"][0]["id"]);
    // Deux pièces fermées (REQ-13).
    assert_eq!(t.rooms().len(), 2);
}

#[test]
fn req03_coller_sur_un_autre_niveau() {
    let mut t = T::new();
    let up = t.run(
        "level.create",
        json!({"name": "R+1", "kind": "storey", "storey_height": 2700, "floor_thickness": 200}),
    )["level_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let ids = t.walls.clone();
    t.run("edit.copy", json!({"ids": ids}));
    t.run("edit.paste", json!({"level_id": up}));
    let l1 = t.level(1);
    assert_eq!(l1["id"], up.as_str());
    assert_eq!(l1["walls"].as_array().unwrap().len(), 4);
    assert_eq!(l1["walls"][0]["start"], json!([0.0, 0.0]));
    assert_eq!(l1["rooms"].as_array().unwrap().len(), 1);
    let e = t
        .exec(
            "edit.paste",
            json!({"level_id": "0193d2a0-0000-7000-8000-0000000000ff"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "level_not_found");
}

#[test]
fn req04_coller_dans_un_autre_document() {
    let mut t = T::new();
    let ty = t.run(
        "walltype.create",
        json!({"name": "Brique 20", "layers": [
            {"material_id": "brick", "thickness": 200, "function": "structure", "load_bearing": true}]}),
    )["walltype_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let w0 = t.walls[0].clone();
    t.run(
        "wall.set_type",
        json!({"wall_ids": [w0], "walltype_id": ty}),
    );
    t.run("edit.copy", json!({"ids": [w0]}));
    let b = new_doc(&t.reg, &mut t.ws, "Voisin");
    assert!(!t.ws.docs[&b]
        .project
        .wall_types
        .iter()
        .any(|x| x.id.to_string() == ty));
    let out = t.run("edit.paste", json!({"doc": b}));
    let created = T::ids(&out["created"]);
    let p = &t.ws.docs[&b].project;
    let w = p.levels[0]
        .walls
        .iter()
        .find(|w| w.id.to_string() == created[0])
        .unwrap();
    assert_eq!(w.walltype_id.unwrap().to_string(), ty);
    assert!(p.wall_types.iter().any(|x| x.id.to_string() == ty));
}

#[test]
fn req05_dupliquer_sans_toucher_au_presse_papiers() {
    let mut t = T::new();
    let w0 = t.walls[0].clone();
    assert_eq!(t.run("edit.clipboard", json!({}))["count"], 0);
    let out = t.run("edit.duplicate", json!({"ids": [w0], "offset": [0, -1000]}));
    let c = T::ids(&out["created"]);
    assert_eq!(c.len(), 1);
    assert_eq!(t.wall(&c[0])["start"], json!([0.0, -1000.0]));
    assert_eq!(t.run("edit.clipboard", json!({}))["count"], 0);
    // Même résultat qu'un copier-coller.
    t.run("edit.copy", json!({"ids": [w0]}));
    let out = t.run("edit.paste", json!({"offset": [0, -1000]}));
    let c2 = T::ids(&out["created"]);
    let (a, b) = (t.wall(&c[0]), t.wall(&c2[0]));
    assert_eq!(a["start"], b["start"]);
    assert_eq!(a["end"], b["end"]);
    assert_eq!(t.run("edit.clipboard", json!({}))["count"], 1);
}

#[test]
fn req06_symetrie_porte_retournee() {
    let mut t = T::new();
    // Porte du mur sud, paumelles au départ, ouverture vers l'intérieur (gauche du tracé).
    let door = t.door(0, json!({"hinge_side": "start", "opens_to": "left"}));
    let w0 = t.walls[0].clone();
    let before = t.wall(&w0);
    let out = t.run(
        "edit.mirror",
        json!({"ids": [w0], "axis": [[2000, -100], [2000, 5000]]}),
    );
    assert_eq!(T::ids(&out["changed"]), vec![w0.clone()]);
    let after = t.wall(&w0);
    // Mur retourné : départ et fin échangés, mêmes points.
    assert_eq!(after["start"], before["start"]);
    assert_eq!(after["end"], before["end"]);
    let o = &after["openings"][0];
    assert_eq!(o["id"], door.as_str());
    assert_eq!(o["hinge_side"], "end");
    assert_eq!(o["opens_to"], "left");
    // 500 mm du départ, 900 de large : 2600 mm du nouveau départ.
    assert!(close(&o["offset"], 2600.0));
    let e = t
        .exec(
            "edit.mirror",
            json!({"ids": [w0], "axis": [[1, 1], [1, 1]]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "degenerate_axis");
}

#[test]
fn req07_symetrie_en_copie() {
    let mut t = T::new();
    let ids = t.walls.clone();
    let before = t.level(0)["walls"].clone();
    let out = t.run(
        "edit.mirror",
        json!({"ids": ids, "axis": [[5000, 0], [5000, 1000]], "copy": true}),
    );
    let created = T::ids(&out["created"]);
    assert_eq!(created.len(), 4);
    let walls = t.level(0)["walls"].clone();
    assert_eq!(
        walls.as_array().unwrap()[..4],
        before.as_array().unwrap()[..]
    );
    // Mur sud (0,0)→(4000,0) retourné autour de x = 5000 : (6000,0)→(10000,0).
    let s = t.wall(&created[0]);
    assert_eq!(s["start"], json!([6000.0, 0.0]));
    assert_eq!(s["end"], json!([10000.0, 0.0]));
    assert_eq!(t.rooms().len(), 2);
}

#[test]
fn req08_reseau_lineaire() {
    let mut t = T::new();
    let w = t.walls[1].clone(); // est : (4000,0)→(4000,3000)
    let out = t.run(
        "edit.array",
        json!({"ids": [w], "kind": "linear", "count": 4, "step": [3000, 0]}),
    );
    let c = T::ids(&out["created"]);
    assert_eq!(c.len(), 3);
    let xs: Vec<f64> = c
        .iter()
        .map(|id| t.wall(id)["start"][0].as_f64().unwrap())
        .collect();
    assert_eq!(xs, vec![7000.0, 10000.0, 13000.0]);
}

#[test]
fn req09_reseau_polaire() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    let w = t.run(
        "wall.create",
        json!({"level_id": l0, "points": [[10000, 0], [12000, 0]], "thickness": 100}),
    )["wall_ids"][0]
        .as_str()
        .unwrap()
        .to_owned();
    let out = t.run(
        "edit.array",
        json!({"ids": [w], "kind": "polar", "count": 6, "center": [10000, 0], "angle": 60}),
    );
    let c = T::ids(&out["created"]);
    assert_eq!(c.len(), 5);
    for (k, id) in c.iter().enumerate() {
        let a = (60.0 * (k + 1) as f64).to_radians();
        let e = t.wall(id)["end"].clone();
        assert!(close(&e[0], 10000.0 + 2000.0 * a.cos()), "{e}");
        assert!(close(&e[1], 2000.0 * a.sin()), "{e}");
    }
    let e = t
        .exec(
            "edit.array",
            json!({"ids": [w], "kind": "polar", "count": 3}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

#[test]
fn req10_liens_internes_suivent_le_mur_copie() {
    let mut t = T::new();
    let w0 = t.walls[0].clone();
    t.run(
        "window.place",
        json!({"wall_id": w0, "kind": "single", "offset": 1500, "width": 800, "height": 1000, "sill": 1000}),
    );
    let socket = t.socket(0, [3000.0, 150.0]);
    let out = t.run(
        "edit.duplicate",
        json!({"ids": [w0, socket], "offset": [0, -2000]}),
    );
    let c = T::ids(&out["created"]);
    assert_eq!(c.len(), 2);
    assert!(out["detached"].as_array().unwrap().is_empty());
    let wall = t.wall(&c[0]);
    assert_eq!(wall["openings"].as_array().unwrap().len(), 1);
    let d = t.device(&c[1]);
    assert_eq!(d["wall"]["wall_id"], c[0].as_str());
    let o = t.device(&socket);
    assert!(close(&d["point"][0], o["point"][0].as_f64().unwrap()));
    assert!(close(
        &d["point"][1],
        o["point"][1].as_f64().unwrap() - 2000.0
    ));
}

#[test]
fn req11_appareil_seul_pose_libre() {
    let mut t = T::new();
    let socket = t.socket(0, [3000.0, 150.0]);
    let out = t.run(
        "edit.duplicate",
        json!({"ids": [socket], "offset": [0, 500]}),
    );
    let c = T::ids(&out["created"]);
    assert_eq!(T::ids(&out["detached"]), c);
    let d = t.device(&c[0]);
    assert!(d.get("wall").is_none());
}

#[test]
fn req12_liaisons_copiees_sans_circuit() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    let sw = t.run(
        "elec.place",
        json!({"level_id": l0, "kind": "switch", "point": [3500, 150], "wall_id": t.walls[0]}),
    )["device_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let light = t.run(
        "elec.place",
        json!({"level_id": l0, "kind": "ceiling_light", "point": [2000, 1500]}),
    )["device_id"]
        .as_str()
        .unwrap()
        .to_owned();
    t.run(
        "elec.link",
        json!({"control_id": sw, "target_ids": [light]}),
    );
    let panel = t.run(
        "elec.panel.create",
        json!({"level_id": l0, "point": [200, 2500]}),
    )["panel_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let c1 = t.run(
        "elec.circuit.create",
        json!({"panel_id": panel, "usage": "lighting"}),
    )["circuit_id"]
        .as_str()
        .unwrap()
        .to_owned();
    t.run(
        "elec.circuit.assign",
        json!({"circuit_id": c1, "device_ids": [sw, light]}),
    );
    let w0 = t.walls[0].clone();
    let out = t.run(
        "edit.duplicate",
        json!({"ids": [w0, sw, light], "offset": [0, -4000]}),
    );
    let c = T::ids(&out["created"]);
    let (sw2, light2) = (c[1].clone(), c[2].clone());
    let p = t.project();
    let links = p["electrical_links"].as_array().unwrap();
    assert_eq!(links.len(), 2);
    assert!(links
        .iter()
        .any(|l| l["control_id"] == sw2.as_str() && l["target_id"] == light2.as_str()));
    let circuit = &p["electrical_panels"][0]["circuits"][0];
    let devices: Vec<&str> = circuit["devices"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert!(!devices.contains(&sw2.as_str()) && !devices.contains(&light2.as_str()));
}

#[test]
fn req13_piece_dupliquee_meme_surface() {
    let mut t = T::new();
    assert_eq!(t.rooms().len(), 1);
    let ids = t.walls.clone();
    t.run("edit.duplicate", json!({"ids": ids, "offset": [6000, 0]}));
    let rooms = t.rooms();
    assert_eq!(rooms.len(), 2);
    assert!((area(&rooms[0]["polygon"]) - area(&rooms[1]["polygon"])).abs() < 1.0);
}

#[test]
fn req13_nom_de_piece_garde_par_copie_et_symetrie() {
    let mut t = T::new();
    let room = t.rooms()[0]["room_id"].clone();
    t.run(
        "room.update",
        json!({"room_id": room, "name": "Salle de bain", "usage": "bathroom", "color": "#336699"}),
    );
    let ids = t.walls.clone();
    t.run(
        "edit.duplicate",
        json!({"ids": ids.clone(), "offset": [6000, 0]}),
    );
    t.run(
        "edit.mirror",
        json!({"ids": ids.clone(), "axis": [[0, 0], [0, 1]], "copy": true}),
    );
    t.run(
        "edit.array",
        json!({"ids": ids.clone(), "kind": "linear", "count": 2, "step": [0, 6000]}),
    );
    let rooms = t.rooms();
    assert_eq!(rooms.len(), 4);
    for r in &rooms {
        assert_eq!(r["name"], "Salle de bain", "{r}");
        assert_eq!(r["color"], "#336699");
    }
    // Symétrie sur place : la pièce garde son identifiant et son nom.
    t.run(
        "edit.mirror",
        json!({"ids": ids, "axis": [[0, -1000], [1, -1000]]}),
    );
    let rooms = t.rooms();
    assert_eq!(rooms.len(), 4);
    assert!(rooms
        .iter()
        .any(|r| r["room_id"] == room && r["name"] == "Salle de bain"));
}

#[test]
fn req14_annulation_et_rejeu() {
    let mut t = T::new();
    t.door(0, json!({}));
    let socket = t.socket(1, [3850.0, 1500.0]);
    let mut ids = t.walls.clone();
    ids.push(socket);
    let w1 = t.walls[1].clone();
    t.run("edit.copy", json!({"ids": ids.clone()}));
    let cases = [
        ("edit.paste", json!({"offset": [6000, 0]})),
        (
            "edit.duplicate",
            json!({"ids": ids.clone(), "offset": [0, 5000]}),
        ),
        (
            "edit.mirror",
            json!({"ids": ids.clone(), "axis": [[0, 0], [0, 1]]}),
        ),
        (
            "edit.mirror",
            json!({"ids": ids.clone(), "axis": [[0, 0], [1, 0]], "copy": true}),
        ),
        (
            "edit.array",
            json!({"ids": [w1], "kind": "linear", "count": 3, "step": [1000, 0]}),
        ),
    ];
    for (name, input) in cases.iter() {
        let before = t.state();
        t.run(name, input.clone());
        let after = t.state();
        assert_ne!(before, after, "{name}");
        t.run("history.undo", json!({}));
        assert_eq!(t.state(), before, "annulation de {name}");
        t.run("history.redo", json!({}));
        assert_eq!(t.state(), after, "rétablissement de {name}");
    }
    // Rejeu depuis l'historique, presse-papiers vidé.
    t.ws.clipboard = None;
    let out = t.run("history.replay", json!({}));
    let copy = out["doc"].as_str().unwrap().to_owned();
    let replayed = serde_json::to_value(&t.ws.docs[&copy].project).unwrap();
    let p = t.project();
    assert_eq!(replayed["levels"], p["levels"]);
    assert_eq!(replayed["electrical_links"], p["electrical_links"]);
}

#[test]
fn req15_req16_req17_erreurs() {
    let mut t = T::new();
    let before = t.state();
    let e = t
        .exec(
            "edit.copy",
            json!({"ids": ["0193d2a0-0000-7000-8000-0000000000ff"]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "element_not_found");
    let e = t.exec("edit.paste", json!({})).unwrap_err();
    assert_eq!(e.code, "clipboard_empty");
    let w0 = t.walls[0].clone();
    let e = t
        .exec(
            "edit.array",
            json!({"ids": [w0], "kind": "linear", "count": 501, "step": [100, 0]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "array_too_large");
    // Une porte seule ne se copie pas sans son mur.
    let door = t.door(0, json!({}));
    let e = t.exec("edit.copy", json!({"ids": [door]})).unwrap_err();
    assert_eq!(e.code, "invalid_input");
    t.run("history.undo", json!({}));
    assert_eq!(t.state(), before);
}

#[test]
fn req18_calque_verrouille() {
    let mut t = T::new();
    let socket = t.socket(0, [3000.0, 150.0]);
    let layer = t.run("layer.create", json!({"name": "Électricité existante"}))["layer_id"]
        .as_str()
        .unwrap()
        .to_owned();
    t.run(
        "object.set_layer",
        json!({"object_ids": [socket], "layer_id": layer}),
    );
    t.run("layer.update", json!({"layer_id": layer, "locked": true}));
    let before = t.state();
    let e = t
        .exec(
            "edit.mirror",
            json!({"ids": [socket], "axis": [[0, 0], [0, 1]]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "layer_locked");
    assert_eq!(t.state(), before);
}
