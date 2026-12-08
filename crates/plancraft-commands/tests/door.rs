//! Tests de la story S03.4 : portes (tableau « Vérification »).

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
    /// Mur simple de 200 tracé de (0, 0) à (5000, 0) : faces à y = −100 et y = 100.
    fn wall(&mut self) -> String {
        let l0 = self.l0.clone();
        let out = self.run(
            "wall.create",
            json!({"level_id": l0, "points": [[0, 0], [5000, 0]], "thickness": 200}),
        );
        Self::ids(&out).remove(0)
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

impl T {
    fn door(&mut self, wall: &str, extra: Value) -> Result<Value, CommandError> {
        let mut input =
            json!({"wall_id": wall, "offset": 1000, "width": 830, "height": 2040, "kind": "swing"});
        for (k, v) in extra.as_object().unwrap() {
            input[k] = v.clone();
        }
        self.exec("door.place", input)
    }
    fn openings(&mut self) -> Vec<Value> {
        self.run("opening.list", json!({}))["openings"]
            .as_array()
            .unwrap()
            .clone()
    }
}

/// Bornes le long de x des morceaux d'un mur horizontal.
fn spans(outline: &Value) -> Vec<[f64; 2]> {
    let mut v: Vec<[f64; 2]> = outline
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            let b = bbox(&json!([r]));
            [b[0], b[2]]
        })
        .collect();
    v.sort_by(|a, b| a[0].total_cmp(&b[0]));
    v
}

#[test]
fn req01_req03_req04_pose_et_percement() {
    let mut t = T::new();
    let wall = t.wall();
    let out = t
        .door(&wall, json!({"hinge_side": "start", "opens_to": "left"}))
        .unwrap();
    assert_eq!(out["clear_width"], json!(830.0));
    let o = &t.openings()[0];
    assert_eq!(o["host_wall_id"], json!(wall));
    assert_eq!(
        (o["hinge_side"].clone(), o["opens_to"].clone()),
        (json!("start"), json!("left"))
    );
    // Mur interrompu entre 1000 et 1830, sur toute son épaisseur.
    let w = t.listed(&wall);
    assert_eq!(spans(&w["outline"]), [[0.0, 1000.0], [1830.0, 5000.0]]);
    assert!(close(total_area(&w["outline"]), (5000.0 - 830.0) * 200.0));
}

#[test]
fn req02_types_de_portes() {
    let mut t = T::new();
    let wall = t.wall();
    for (i, kind) in ["swing", "double_swing", "sliding_surface", "pocket"]
        .iter()
        .enumerate()
    {
        t.door(
            &wall,
            json!({"kind": kind, "offset": ([200, 1100, 2000, 4000][i]), "width": 800}),
        )
        .unwrap_or_else(|e| panic!("{kind} : {e:?}"));
    }
    let e = t.door(&wall, json!({"kind": "revolving"})).unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

#[test]
fn req06_cotes_et_passage_libre() {
    let mut t = T::new();
    let wall = t.wall();
    let out = t.door(&wall, json!({"frame": 45})).unwrap();
    assert_eq!(out["clear_width"], json!(740.0));
    let o = &t.openings()[0];
    assert_eq!(
        (
            o["width"].clone(),
            o["height"].clone(),
            o["clear_width"].clone()
        ),
        (json!(830.0), json!(2040.0), json!(740.0))
    );
    assert_eq!(o["leaf_width"], json!(740.0));
    let id = o["opening_id"].clone();
    t.run(
        "opening.update",
        json!({"opening_id": id, "kind": "double_swing"}),
    );
    assert_eq!(t.openings()[0]["leaf_width"], json!(370.0));
}

#[test]
fn req07_req08_galandage() {
    let mut t = T::new();
    let wall = t.wall();
    t.door(
        &wall,
        json!({"kind": "pocket", "offset": 1000, "hinge_side": "end"}),
    )
    .unwrap();
    let o = &t.openings()[0];
    // Logement de 830 dans le mur, après le tableau.
    let b = bbox(&json!([o["pocket"]]));
    assert!(close(b[2] - b[0], 830.0), "{b:?}");
    assert_eq!((b[0], b[2]), (1830.0, 2660.0));
    assert!(b[1] > -100.0 && b[3] < 100.0);
    // Galandage dans une cloison de 50 : refusé.
    let l0 = t.l0.clone();
    let thin = T::ids(&t.run(
        "wall.create",
        json!({"level_id": l0, "points": [[0, 3000], [5000, 3000]], "thickness": 50}),
    ))
    .remove(0);
    let e = t.door(&thin, json!({"kind": "pocket"})).unwrap_err();
    assert_eq!(e.code, "wall_too_thin");
    // Le logement doit tenir dans le mur.
    let e = t
        .door(
            &wall,
            json!({"kind": "pocket", "offset": 4200, "width": 700, "hinge_side": "end"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "opening_out_of_wall");
    // Il compte pour le chevauchement.
    let e = t
        .door(&wall, json!({"offset": 2000, "width": 600}))
        .unwrap_err();
    assert_eq!(e.code, "opening_overlap");
}

#[test]
fn req09_req10_hors_du_mur_et_chevauchement() {
    let mut t = T::new();
    let wall = t.wall();
    let e = t.door(&wall, json!({"offset": 4500})).unwrap_err();
    assert_eq!(e.code, "opening_out_of_wall");
    assert_eq!(e.path, "/offset");
    t.door(&wall, json!({})).unwrap();
    let e = t.door(&wall, json!({"offset": 1500})).unwrap_err();
    assert_eq!(e.code, "opening_overlap");
    // Bord à bord : accepté.
    t.door(&wall, json!({"offset": 1830})).unwrap();
    let e = t
        .door("0193d2a0-0000-7000-8000-0000000000ff", json!({}))
        .unwrap_err();
    assert_eq!(e.code, "wall_not_found");
}

#[test]
fn req11_la_porte_suit_le_mur() {
    let mut t = T::new();
    let wall = t.wall();
    t.door(&wall, json!({})).unwrap();
    t.run("wall.update", json!({"wall_id": wall, "end": [6000, 0]}));
    assert_eq!(t.openings()[0]["offset"], json!(1000.0));
    let w = t.listed(&wall);
    assert!(close(total_area(&w["outline"]), (6000.0 - 830.0) * 200.0));
    // Mur raccourci au point de couper la porte : refusé.
    let e = t
        .exec("wall.update", json!({"wall_id": wall, "end": [1500, 0]}))
        .unwrap_err();
    assert_eq!(e.code, "opening_out_of_wall");
    assert_eq!(e.path, "/end");
}

#[test]
fn req12_inversion_et_annulation() {
    let mut t = T::new();
    let wall = t.wall();
    let id = t.door(&wall, json!({})).unwrap()["opening_id"].clone();
    t.run("opening.update", json!({"opening_id": id, "flip": "side"}));
    assert_eq!(t.openings()[0]["opens_to"], json!("right"));
    t.run("opening.update", json!({"opening_id": id, "flip": "hinge"}));
    assert_eq!(t.openings()[0]["hinge_side"], json!("end"));
    t.run("history.undo", json!({}));
    assert_eq!(t.openings()[0]["hinge_side"], json!("start"));
    t.run("history.undo", json!({}));
    assert_eq!(t.openings()[0]["opens_to"], json!("left"));
    let e = t
        .exec("opening.update", json!({"opening_id": id, "offset": 4500}))
        .unwrap_err();
    assert_eq!(e.code, "opening_out_of_wall");
}

#[test]
fn req13_suppression_referme_le_mur() {
    let mut t = T::new();
    let wall = t.wall();
    let id = t.door(&wall, json!({})).unwrap()["opening_id"].clone();
    t.run("opening.delete", json!({"opening_id": id}));
    let w = t.listed(&wall);
    assert_eq!(w["outline"].as_array().unwrap().len(), 1);
    assert!(close(total_area(&w["outline"]), 5000.0 * 200.0));
    t.run("history.undo", json!({}));
    assert_eq!(t.openings()[0]["opening_id"], id);
    let e = t
        .exec("opening.delete", json!({"opening_id": wall}))
        .unwrap_err();
    assert_eq!(e.code, "opening_not_found");
}

#[test]
fn doublage_interrompu_au_droit_de_la_porte() {
    let mut t = T::new();
    let wall = t.wall();
    t.run(
        "lining.create",
        json!({"wall_id": wall, "side": "left", "mode": "glued", "insulation": 80, "board": 12.5}),
    );
    t.door(&wall, json!({})).unwrap();
    let l = &t.linings()[0];
    assert_eq!(spans(&l["outline"]), [[0.0, 1000.0], [1830.0, 5000.0]]);
}
