//! Tests de la story S04.1 : dalles et planchers par pièce (tableau « Vérification »).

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
}

impl T {
    fn new() -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg
            .execute(
                "project.new",
                json!({"name": "Maison", "country": "FR"}),
                &mut ws,
            )
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let l0 = ws.docs[&doc].project.levels[0].id.to_string();
        Self { reg, ws, doc, l0 }
    }
    fn exec(&mut self, name: &str, mut input: Value) -> Result<Value, CommandError> {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }
    fn run(&mut self, name: &str, input: Value) -> Value {
        self.exec(name, input)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
    }
    fn ids(v: &Value) -> Vec<String> {
        v["wall_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect()
    }
}

fn area(poly: &Value) -> f64 {
    let p: Vec<[f64; 2]> = serde_json::from_value(poly.clone()).unwrap();
    let n = p.len();
    (0..n)
        .map(|i| {
            let (a, b) = (p[i], p[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        .abs()
        / 2.0
}

fn bbox(outline: &Value) -> [f64; 4] {
    let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for ring in outline.as_array().unwrap() {
        for q in ring.as_array().unwrap() {
            let (x, y) = (q[0].as_f64().unwrap(), q[1].as_f64().unwrap());
            b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
        }
    }
    b
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

impl T {
    /// Pièce intérieure 5000 × 4000 : murs de 200 axés autour du rectangle intérieur.
    fn rect(&mut self) -> Vec<String> {
        let l0 = self.l0.clone();
        T::ids(&self.run(
            "wall.create",
            json!({"level_id": l0, "points": [[-100, -100], [5100, -100], [5100, 4100], [-100, 4100]], "closed": true, "thickness": 200}),
        ))
    }
    fn slabs(&mut self) -> Value {
        self.run("slab.list", json!({}))
    }
    fn level_slab(&mut self) -> Value {
        self.slabs()["slabs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["basis"]["kind"] == "level")
            .unwrap()
            .clone()
    }
    fn slab(&mut self, id: &Value) -> Value {
        self.slabs()["slabs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| &s["slab_id"] == id)
            .unwrap_or_else(|| panic!("plancher {id} absent"))
            .clone()
    }
    /// Deux pièces : cloison 72/48 à x = 2036,5 (2000 à gauche, 2927 à droite).
    fn split(&mut self) -> (Value, Value, String) {
        self.rect();
        let l0 = self.l0.clone();
        let p = T::ids(&self.run(
            "partition.create",
            json!({"level_id": l0, "points": [[2036.5, 0], [2036.5, 4000]]}),
        ));
        let rooms = self.rooms();
        let left = rooms
            .iter()
            .find(|r| bbox(&json!([r["polygon"][0]]))[0] < 1.0)
            .unwrap()["room_id"]
            .clone();
        let right = rooms.iter().find(|r| r["room_id"] != left).unwrap()["room_id"].clone();
        (left, right, p[0].clone())
    }
    fn rooms(&mut self) -> Vec<Value> {
        self.run("room.list", json!({}))["rooms"]
            .as_array()
            .unwrap()
            .clone()
    }
}

fn layer(m: &str, t: f64, f: &str, lb: bool) -> Value {
    json!({"material_id": m, "thickness": t, "function": f, "load_bearing": lb})
}

#[test]
fn req01_plancher_du_niveau_sous_l_emprise_des_murs() {
    let mut t = T::new();
    // Projet neuf : le plancher du niveau existe, sans contour tant qu'il n'y a pas de murs.
    let s = t.level_slab();
    assert_eq!(s["polygon"], json!([]));
    assert_eq!(s["thickness"], json!(200.0));
    // Rectangle de murs extérieurs 10 × 8 m (axes à 100 mm des faces extérieures).
    let l0 = t.l0.clone();
    t.run(
        "wall.create",
        json!({"level_id": l0, "points": [[100, 100], [9900, 100], [9900, 7900], [100, 7900]], "closed": true, "thickness": 200}),
    );
    let s = t.level_slab();
    assert_eq!(bbox(&s["polygon"]), [0.0, 0.0, 10_000.0, 8_000.0]);
    assert_eq!(s["polygon"].as_array().unwrap().len(), 1, "emprise pleine");
    assert!(close(area(&s["polygon"][0]), 80_000_000.0));
    // Un niveau créé a aussi son plancher.
    let up = t.run(
        "level.create",
        json!({"name": "R+1", "kind": "storey", "storey_height": 2700, "floor_thickness": 220}),
    )["level_id"]
        .clone();
    let list = t.run("slab.list", json!({"level_id": up}));
    assert_eq!(list["slabs"].as_array().unwrap().len(), 1);
    assert_eq!(list["slabs"][0]["basis"], json!({"kind": "level"}));
    assert_eq!(list["slabs"][0]["thickness"], json!(220.0));
}

#[test]
fn req02_req10_plancher_de_piece_suit_ses_murs() {
    let mut t = T::new();
    let w = t.rect();
    let l0 = t.l0.clone();
    let room = t.rooms()[0]["room_id"].clone();
    let out = t.run("slab.create", json!({"level_id": l0, "room_id": room}));
    let id = out["slab_id"].clone();
    let s = t.slab(&id);
    assert_eq!(s["basis"], json!({"kind": "room", "room_id": room}));
    assert_eq!(s["polygon"], t.rooms()[0]["polygon"]);
    // Le mur de droite recule de 500 : la pièce et son plancher suivent (REQ-10).
    t.run("wall.update", json!({"wall_id": w[0], "end": [5600, -100]}));
    t.run(
        "wall.update",
        json!({"wall_id": w[1], "start": [5600, -100], "end": [5600, 4100]}),
    );
    t.run(
        "wall.update",
        json!({"wall_id": w[2], "start": [5600, 4100]}),
    );
    let s = t.slab(&id);
    assert_eq!(bbox(&s["polygon"]), [0.0, 0.0, 5500.0, 4000.0]);
    assert_eq!(
        bbox(&t.level_slab()["polygon"]),
        [-200.0, -200.0, 5700.0, 4200.0]
    );
    // Annuler remet le contour d'avant, rétablir le nouveau.
    for _ in 0..3 {
        t.run("history.undo", json!({}));
    }
    assert_eq!(bbox(&t.slab(&id)["polygon"]), [0.0, 0.0, 5000.0, 4000.0]);
    for _ in 0..3 {
        t.run("history.redo", json!({}));
    }
    assert_eq!(bbox(&t.slab(&id)["polygon"]), [0.0, 0.0, 5500.0, 4000.0]);
    // Renommer la pièce garde le lien.
    t.run("room.update", json!({"room_id": room, "name": "Séjour"}));
    assert_eq!(t.slab(&id)["basis"]["kind"], json!("room"));
}

#[test]
fn piege_piece_disparue_le_plancher_devient_libre() {
    let mut t = T::new();
    let (left, _right, p) = t.split();
    let l0 = t.l0.clone();
    let id = t.run("slab.create", json!({"level_id": l0, "room_id": left}))["slab_id"].clone();
    let before = t.slab(&id)["polygon"].clone();
    // Cloison retirée : la petite pièce est reprise par la grande, son plancher reste.
    t.run("wall.delete", json!({"wall_id": p}));
    let s = t.slab(&id);
    assert_eq!(s["basis"], json!({"kind": "free"}));
    assert_eq!(s["polygon"], before);
    t.run("history.undo", json!({}));
    assert_eq!(t.slab(&id)["basis"]["kind"], json!("room"));
}

#[test]
fn req03_contour_libre_en_l() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    let l = json!([
        [0, 0],
        [4000, 0],
        [4000, 2000],
        [2000, 2000],
        [2000, 4000],
        [0, 4000]
    ]);
    let id = t.run("slab.create", json!({"level_id": l0, "polygon": l}))["slab_id"].clone();
    let s = t.slab(&id);
    assert_eq!(s["basis"], json!({"kind": "free"}));
    assert_eq!(s["polygon"][0].as_array().unwrap().len(), 6);
    assert!(close(area(&s["polygon"][0]), 12_000_000.0));
    // Annuler supprime le plancher, rétablir le recrée avec le même identifiant.
    t.run("history.undo", json!({}));
    assert_eq!(t.slabs()["slabs"].as_array().unwrap().len(), 1);
    t.run("history.redo", json!({}));
    assert_eq!(t.slab(&id)["slab_id"], id);
    // Pièce et contour à la fois, ou aucun des deux : refusé.
    let e = t.exec("slab.create", json!({"level_id": l0})).unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

#[test]
fn req04_composition_par_couches() {
    let mut t = T::new();
    let out = t.run(
        "floortype.create",
        json!({"name": "Hourdis 16+4 chape carrelage", "layers": [
            layer("tile", 10.0, "finish", false),
            layer("screed", 50.0, "finish", false),
            layer("concrete", 40.0, "structure", true),
            layer("hollow_block", 160.0, "structure", true),
        ]}),
    );
    assert_eq!(out["thickness"], json!(260.0));
    let types = t.run("floortype.list", json!({}))["types"].clone();
    let ty = types
        .as_array()
        .unwrap()
        .iter()
        .find(|ty| ty["floortype_id"] == out["floortype_id"])
        .unwrap();
    assert_eq!(ty["layers"].as_array().unwrap().len(), 4);
    assert_eq!(ty["layers"][0]["material_id"], json!("tile"));
    // Matériau inconnu.
    let e = t
        .exec(
            "floortype.create",
            json!({"name": "X", "layers": [layer("adamantium", 10.0, "finish", false)]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "material_not_found");
    // Type utilisé : suppression refusée ; annulation de la création possible avant usage.
    let l0 = t.l0.clone();
    t.run(
        "slab.create",
        json!({"level_id": l0, "polygon": [[0, 0], [1000, 0], [1000, 1000]], "floortype_id": out["floortype_id"]}),
    );
    let e = t
        .exec(
            "floortype.delete",
            json!({"floortype_id": out["floortype_id"]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "floortype_in_use");
}

#[test]
fn req05_bibliotheque_francaise() {
    let mut t = T::new();
    let types = t.run("floortype.list", json!({}))["types"].clone();
    let names: Vec<String> = types
        .as_array()
        .unwrap()
        .iter()
        .map(|ty| ty["name"].as_str().unwrap().to_lowercase())
        .collect();
    for wanted in [
        "dalle béton",
        "hourdis",
        "solivage bois",
        "chape",
        "carrelage",
        "parquet",
        "sol souple",
    ] {
        assert!(
            names.iter().any(|n| n.contains(wanted)),
            "{wanted} absent de {names:?}"
        );
    }
    for ty in types.as_array().unwrap() {
        let sum: f64 = ty["layers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| l["thickness"].as_f64().unwrap())
            .sum();
        assert!(close(sum, ty["thickness"].as_f64().unwrap()));
        assert!(ty["name_key"]
            .as_str()
            .unwrap()
            .starts_with("floortype-builtin-"));
    }
}

#[test]
fn req06_altitude_du_dessus() {
    let mut t = T::new();
    let up = t.run(
        "level.create",
        json!({"name": "R+1", "kind": "storey", "elevation": 2700, "storey_height": 2700, "floor_thickness": 200}),
    )["level_id"]
        .clone();
    let id = t.run(
        "slab.create",
        json!({"level_id": up, "polygon": [[0, 0], [3000, 0], [3000, 3000], [0, 3000]], "offset": -20}),
    )["slab_id"]
        .clone();
    let s = t.slab(&id);
    assert_eq!(s["top"], json!(2680.0));
    assert_eq!(s["bottom"], json!(2480.0));
    t.run("slab.update", json!({"slab_id": id, "offset": 0}));
    assert_eq!(t.slab(&id)["top"], json!(2700.0));
    t.run("history.undo", json!({}));
    assert_eq!(t.slab(&id)["top"], json!(2680.0));
}

#[test]
fn req07_req08_sol_fini_et_ressaut() {
    let mut t = T::new();
    let (bath, bed, _) = t.split();
    let l0 = t.l0.clone();
    let chape = "0193d2a1-0000-7000-8000-000000000007";
    let id = t.run(
        "slab.create",
        json!({"level_id": l0, "room_id": bath, "floortype_id": chape, "offset": -20}),
    )["slab_id"]
        .clone();
    assert_eq!(t.slab(&id)["thickness"], json!(53.0));
    let list = t.slabs();
    let ff = |r: &Value| {
        list["rooms"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| &f["room_id"] == r)
            .unwrap()["finished_floor"]
            .clone()
    };
    assert_eq!(ff(&bath), json!(-20.0));
    assert_eq!(ff(&bed), json!(0.0));
    assert_eq!(
        list["steps"],
        json!([{"level_id": l0, "room_ids": [bed, bath], "height": 20.0}])
    );
    // De plain-pied : plus de ressaut.
    t.run("slab.update", json!({"slab_id": id, "offset": 0}));
    assert_eq!(t.slabs()["steps"], json!([]));
}

#[test]
fn req08_pieces_non_voisines_sans_ressaut() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    // Deux pièces séparées par 3 m de jardin.
    for x in [0, 8000] {
        t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[x - 100, -100], [x + 5100, -100], [x + 5100, 4100], [x - 100, 4100]], "closed": true, "thickness": 200}),
        );
    }
    let rooms = t.rooms();
    assert_eq!(rooms.len(), 2);
    t.run(
        "slab.create",
        json!({"level_id": l0, "room_id": rooms[0]["room_id"], "offset": -20}),
    );
    assert_eq!(t.slabs()["steps"], json!([]));
}

#[test]
fn req09_contour_qui_se_recoupe() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    let eight = json!([[0, 0], [2000, 2000], [2000, 0], [0, 2000]]);
    let e = t
        .exec("slab.create", json!({"level_id": l0, "polygon": eight}))
        .unwrap_err();
    assert_eq!(e.code, "invalid_polygon");
    let flat = json!([[0, 0], [1000, 0], [2000, 0]]);
    let e = t
        .exec("slab.create", json!({"level_id": l0, "polygon": flat}))
        .unwrap_err();
    assert_eq!(e.code, "invalid_polygon");
    let id = t.level_slab()["slab_id"].clone();
    let e = t
        .exec("slab.update", json!({"slab_id": id, "polygon": eight}))
        .unwrap_err();
    assert_eq!(e.code, "invalid_polygon");
}

#[test]
fn suppression_et_annulation() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    let id = t.run(
        "slab.create",
        json!({"level_id": l0, "polygon": [[0, 0], [1000, 0], [1000, 1000]]}),
    )["slab_id"]
        .clone();
    let before = t.slabs();
    t.run("slab.delete", json!({"slab_id": id}));
    assert_eq!(t.slabs()["slabs"].as_array().unwrap().len(), 1);
    t.run("history.undo", json!({}));
    assert_eq!(t.slabs(), before);
    let e = t.exec("slab.delete", json!({"slab_id": l0})).unwrap_err();
    assert_eq!(e.code, "slab_not_found");
    // Un niveau qui porte un plancher posé n'est pas vide.
    let e = t.exec("level.delete", json!({"level_id": l0})).unwrap_err();
    assert_eq!(e.code, "level_not_empty");
}

#[test]
fn rejeu_memes_planchers() {
    let mut t = T::new();
    let (bath, _, _) = t.split();
    let l0 = t.l0.clone();
    t.run(
        "slab.create",
        json!({"level_id": l0, "room_id": bath, "offset": -20}),
    );
    t.run(
        "slab.create",
        json!({"level_id": l0, "polygon": [[6000, 0], [7000, 0], [7000, 1000]]}),
    );
    let before = t.slabs();
    let out = t.run("history.replay", json!({}));
    let copy = out["doc"].as_str().unwrap().to_owned();
    let replayed = t
        .reg
        .execute("slab.list", json!({"doc": copy}), &mut t.ws)
        .unwrap()
        .output;
    assert_eq!(before, replayed);
}
