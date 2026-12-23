//! Tests de la story S03.3 : cloisons et doublages (tableau « Vérification »).
//! REQ-09 (surface de pièce réduite) attend la détection de pièces (S05.1) ; REQ-11 est vérifiée
//! dans `plancraft-geom` en simulant une baie, en attendant les ouvertures (S03.4).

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

const CLOISON_72_48: &str = "0193d2a0-0000-7000-8000-000000000011";
const CLOISON_98_48: &str = "0193d2a0-0000-7000-8000-000000000012";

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
    /// Mur simple de 200 tracé de (0, 0) à (5000, 0) : faces à y = −100 et y = 100.
    fn wall(&mut self) -> String {
        let l0 = self.l0.clone();
        let out = self.run(
            "wall.create",
            json!({"level_id": l0, "points": [[0, 0], [5000, 0]], "thickness": 200}),
        );
        Self::ids(&out).remove(0)
    }
    fn partition(&mut self, extra: Value) -> Result<Vec<String>, CommandError> {
        let mut input = extra;
        input["level_id"] = self.l0.clone().into();
        self.exec("partition.create", input).map(|o| Self::ids(&o))
    }
    fn listed(&mut self, id: &str) -> Value {
        self.run("wall.list", json!({}))["walls"]
            .as_array()
            .unwrap()
            .iter()
            .find(|w| w["wall_id"] == json!(id))
            .cloned()
            .unwrap()
    }
    fn linings(&mut self) -> Vec<Value> {
        self.run("lining.list", json!({}))["linings"]
            .as_array()
            .unwrap()
            .clone()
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

fn total_area(outline: &Value) -> f64 {
    outline.as_array().unwrap().iter().map(area).sum()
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

#[test]
fn req01_req02_cloison_par_defaut() {
    let mut t = T::new();
    let ids = t.partition(json!({"points": [[0, 0], [3000, 0]]})).unwrap();
    let w = t.listed(&ids[0]);
    assert_eq!(w["category"], json!("partition"));
    assert_eq!(w["walltype_id"], json!(CLOISON_72_48));
    assert_eq!(w["thickness"], json!(73.0));
    let mats: Vec<&str> = w["layers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["material_id"].as_str().unwrap())
        .collect();
    assert_eq!(mats, ["plasterboard", "metal_stud", "plasterboard"]);
    // Le type porte le nom affiché « 72/48 ».
    let types = t.run("walltype.list", json!({}))["types"].clone();
    let ty = types
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["walltype_id"] == json!(CLOISON_72_48))
        .unwrap();
    assert_eq!(ty["name"], json!("Cloison 72/48"));
}

#[test]
fn req01_type_choisi_et_type_absent() {
    let mut t = T::new();
    let ids = t
        .partition(json!({"points": [[0, 0], [3000, 0]], "partitiontype_id": CLOISON_98_48}))
        .unwrap();
    assert_eq!(t.listed(&ids[0])["thickness"], json!(98.0));
    let e = t
        .partition(json!({"points": [[0, 0], [3000, 0]], "partitiontype_id": "0193d2a0-0000-7000-8000-0000000000ff"}))
        .unwrap_err();
    assert_eq!(e.code, "walltype_not_found");
    assert_eq!(e.path, "/partitiontype_id");
}

#[test]
fn req03_req04_accrochage_et_raccord_sans_couper_le_mur() {
    let mut t = T::new();
    let wall = t.wall();
    let before = t.listed(&wall)["outline"].clone();
    // Extrémité à 30 mm de la face y = 100, tolérance 50 : posée sur la face.
    let ids = t
        .partition(json!({"points": [[2000, 130], [2000, 3000]]}))
        .unwrap();
    let p = t.listed(&ids[0]);
    assert_eq!(p["start"], json!([2000.0, 100.0]));
    // Mur intact (REQ-04) ; cloison arrêtée sur la face.
    assert_eq!(t.listed(&wall)["outline"], before);
    assert!(close(total_area(&before), 5000.0 * 200.0));
    let b = bbox(&p["outline"]);
    assert!(close(b[1], 100.0), "{b:?}");
    assert!(close(total_area(&p["outline"]), 73.0 * 2900.0));
    // Trop loin : pas d'accrochage ; accrochage désactivé : point gardé.
    let far = t
        .partition(json!({"points": [[3000, 180], [3000, 3000]]}))
        .unwrap();
    assert_eq!(t.listed(&far[0])["start"], json!([3000.0, 180.0]));
    let off = t
        .partition(json!({"points": [[4000, 130], [4000, 3000]], "snap": 0}))
        .unwrap();
    assert_eq!(t.listed(&off[0])["start"], json!([4000.0, 130.0]));
}

/// #535 : une cloison dans l'alignement d'une autre part de son axe et reste droite.
#[test]
fn cloison_alignee_reste_droite() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    t.run(
        "wall.create",
        json!({"level_id": l0, "closed": true, "thickness": 300,
               "points": [[0, 0], [8000, 0], [8000, 5000], [0, 5000]]}),
    );
    t.partition(json!({"points": [[4000, 4700], [4000, 4200]]}))
        .unwrap();
    let next = t
        .partition(json!({"points": [[4000, 4200], [4000, 300]]}))
        .unwrap();
    let w = t.listed(&next[0]);
    assert_eq!(w["start"], json!([4000.0, 4200.0]));
    assert_eq!(w["end"][0], json!(4000.0));
}

#[test]
fn cloison_annulable_et_modifiable_comme_un_mur() {
    let mut t = T::new();
    let ids = t.partition(json!({"points": [[0, 0], [3000, 0]]})).unwrap();
    t.run("history.undo", json!({}));
    assert!(t.run("wall.list", json!({}))["walls"]
        .as_array()
        .unwrap()
        .is_empty());
    t.run("history.redo", json!({}));
    assert_eq!(t.listed(&ids[0])["category"], json!("partition"));
    t.run("wall.update", json!({"wall_id": ids[0], "end": [4000, 0]}));
    assert_eq!(t.listed(&ids[0])["length"], json!(4000.0));
    t.run("wall.delete", json!({"wall_id": ids[0]}));
    t.run("history.undo", json!({}));
    assert_eq!(t.listed(&ids[0])["category"], json!("partition"));
}

#[test]
fn req05_req06_doublage_colle_sur_toute_la_longueur() {
    let mut t = T::new();
    let wall = t.wall();
    let out = t.run(
        "lining.create",
        json!({"wall_id": wall, "side": "left", "mode": "glued", "insulation": 80, "board": 12.5}),
    );
    assert_eq!(out["thickness"], json!(92.5));
    let l = &t.linings()[0];
    assert_eq!(l["host_wall_id"], json!(wall));
    assert_eq!(l["side"], json!("left"));
    assert_eq!(
        (l["from"].clone(), l["to"].clone()),
        (json!(0.0), json!(5000.0))
    );
    // Plaqué contre la face y = 100, sur 5000.
    assert_eq!(bbox(&l["outline"]), [0.0, 100.0, 5000.0, 192.5]);
    assert!(close(total_area(&l["outline"]), 5000.0 * 92.5));
    let mats: Vec<&str> = l["layers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["material_id"].as_str().unwrap())
        .collect();
    assert_eq!(mats, ["mineral_wool", "plasterboard"]);
    // Le mur n'est pas modifié.
    assert!(close(
        total_area(&t.listed(&wall)["outline"]),
        5000.0 * 200.0
    ));
}

#[test]
fn req07_lame_d_air_sur_ossature_et_portion() {
    let mut t = T::new();
    let wall = t.wall();
    let out = t.run(
        "lining.create",
        json!({"wall_id": wall, "side": "right", "from": 1000, "to": 3000, "mode": "framed",
               "insulation": 100, "air_gap": 10, "board": 12.5}),
    );
    assert_eq!(out["thickness"], json!(122.5));
    let l = &t.linings()[0];
    assert_eq!(bbox(&l["outline"]), [1000.0, -222.5, 3000.0, -100.0]);
    let layers = l["layers"].as_array().unwrap();
    assert_eq!(layers[0]["material_id"], json!("air"));
    // Lame d'air contre le mur.
    assert_eq!(
        bbox(&layers[0]["outline"]),
        [1000.0, -110.0, 3000.0, -100.0]
    );
    // Collé : pas de lame d'air.
    let e = t
        .exec(
            "lining.create",
            json!({"wall_id": wall, "side": "left", "mode": "glued", "insulation": 80, "air_gap": 10, "board": 12.5}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    assert_eq!(e.path, "/air_gap");
    let e = t
        .exec(
            "lining.create",
            json!({"wall_id": wall, "side": "left", "from": 4000, "to": 6000, "mode": "glued", "insulation": 80, "board": 12.5}),
        )
        .unwrap_err();
    assert_eq!(e.path, "/to");
}

#[test]
fn req08_le_doublage_suit_le_mur() {
    let mut t = T::new();
    let wall = t.wall();
    t.run(
        "lining.create",
        json!({"wall_id": wall, "side": "left", "mode": "glued", "insulation": 80, "board": 12.5}),
    );
    t.run(
        "wall.update",
        json!({"wall_id": wall, "start": [0, 500], "end": [5000, 500]}),
    );
    assert_eq!(
        bbox(&t.linings()[0]["outline"]),
        [0.0, 600.0, 5000.0, 692.5]
    );
    // Supprimé avec son mur, remis avec lui.
    t.run("wall.delete", json!({"wall_id": wall}));
    assert!(t.linings().is_empty());
    t.run("history.undo", json!({}));
    assert_eq!(t.linings().len(), 1);
}

#[test]
fn req10_face_absente() {
    let mut t = T::new();
    let wall = t.wall();
    t.run("wall.delete", json!({"wall_id": wall}));
    let e = t
        .exec(
            "lining.create",
            json!({"wall_id": wall, "side": "left", "mode": "glued", "insulation": 80, "board": 12.5}),
        )
        .unwrap_err();
    assert_eq!(e.code, "wall_face_not_found");
    assert_eq!(e.path, "/wall_id");
}

#[test]
fn doublage_annulable_et_supprimable() {
    let mut t = T::new();
    let wall = t.wall();
    let mk = |side: &str| json!({"wall_id": wall, "side": side, "mode": "glued", "insulation": 80, "board": 12.5});
    let a = t.run("lining.create", mk("left"))["lining_id"].clone();
    let b = t.run("lining.create", mk("right"))["lining_id"].clone();
    t.run("history.undo", json!({}));
    assert_eq!(t.linings().len(), 1);
    t.run("history.redo", json!({}));
    assert_eq!(t.linings()[1]["lining_id"], b);
    // Suppression du premier puis annulation : il revient à son rang.
    t.run("lining.delete", json!({"lining_id": a}));
    assert_eq!(t.linings().len(), 1);
    t.run("history.undo", json!({}));
    let ids: Vec<Value> = t.linings().iter().map(|l| l["lining_id"].clone()).collect();
    assert_eq!(ids, [a.clone(), b]);
    let e = t
        .exec(
            "lining.delete",
            json!({"lining_id": "0193d2a0-0000-7000-8000-0000000000ff"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "lining_not_found");
}
