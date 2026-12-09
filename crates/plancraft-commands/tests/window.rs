//! Tests de la story S03.5 : fenêtres (tableau « Vérification »).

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
    fn listed(&mut self, id: &str) -> Value {
        self.run("wall.list", json!({}))["walls"]
            .as_array()
            .unwrap()
            .iter()
            .find(|w| w["wall_id"] == json!(id))
            .cloned()
            .unwrap()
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
    /// Mur de 4000 × 2500, épaisseur 200, de (0, 0) à (4000, 0) : intérieur à gauche (y > 0).
    fn wall4(&mut self) -> String {
        let l0 = self.l0.clone();
        let out = self.run(
            "wall.create",
            json!({"level_id": l0, "points": [[0, 0], [4000, 0]], "thickness": 200, "height": 2500}),
        );
        Self::ids(&out).remove(0)
    }
    fn window(&mut self, wall: &str, extra: Value) -> Result<Value, CommandError> {
        let mut input = json!({"wall_id": wall, "offset": 1000, "width": 1200, "height": 1250, "sill": 950, "kind": "double"});
        for (k, v) in extra.as_object().unwrap() {
            input[k] = v.clone();
        }
        self.exec("window.place", input)
    }
    fn openings(&mut self) -> Vec<Value> {
        self.run("opening.list", json!({}))["openings"]
            .as_array()
            .unwrap()
            .clone()
    }
}

#[test]
fn req01_req03_req05_pose_allege_linteau() {
    let mut t = T::new();
    let wall = t.wall4();
    let out = t.window(&wall, json!({})).unwrap();
    assert_eq!(out["head_height"], json!(2200.0));
    let o = &t.openings()[0];
    assert_eq!(o["host_wall_id"], json!(wall));
    assert_eq!(o["kind"], json!("double"));
    assert_eq!(o["sill"], json!(950.0));
    assert_eq!(o["head_height"], json!(2200.0));
    assert_eq!(o["setting"], json!("middle"));
    // Le mur est percé sur la largeur du tableau.
    let w = t.listed(&wall);
    assert!(close(total_area(&w["outline"]), (4000.0 - 1200.0) * 200.0));
}

#[test]
fn req02_types_de_fenetres() {
    let mut t = T::new();
    let wall = t.wall4();
    let l0 = t.l0.clone();
    let long = T::ids(&t.run(
        "wall.create",
        json!({"level_id": l0, "points": [[0, 3000], [9000, 3000]], "height": 2500}),
    ))
    .remove(0);
    let kinds = [
        "single",
        "double",
        "tilt_turn",
        "sliding",
        "fixed",
        "french_door",
    ];
    for (i, kind) in kinds.iter().enumerate() {
        t.window(
            &long,
            json!({"kind": kind, "offset": (100 + 1450 * i as i64), "width": 1200}),
        )
        .unwrap_or_else(|e| panic!("{kind} : {e:?}"));
    }
    // Types de portes refusés par window.place, et l'inverse.
    let e = t.window(&wall, json!({"kind": "swing"})).unwrap_err();
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("invalid_input", "/kind")
    );
    let e = t
        .exec(
            "door.place",
            json!({"wall_id": wall, "offset": 0, "width": 800, "height": 2000, "kind": "single"}),
        )
        .unwrap_err();
    assert_eq!(e.path, "/kind");
}

#[test]
fn req04_porte_fenetre_allege_nulle() {
    let mut t = T::new();
    let wall = t.wall4();
    let out = t
        .window(
            &wall,
            json!({"kind": "french_door", "sill": 500, "height": 2150}),
        )
        .unwrap();
    assert_eq!(out["head_height"], json!(2150.0));
    let o = &t.openings()[0];
    assert_eq!(o["sill"], json!(0.0));
    assert_eq!(o["leaf_width"], json!(600.0));
}

#[test]
fn req06_linteau_trop_haut() {
    let mut t = T::new();
    let wall = t.wall4();
    let e = t.window(&wall, json!({"sill": 1500})).unwrap_err();
    assert_eq!(e.code, "opening_too_high");
    // Un coffre extérieur compte au-dessus du linteau.
    let e = t
        .window(
            &wall,
            json!({"sill": 1100, "shutter": {"kind": "roller", "box": "outside", "box_height": 200}}),
        )
        .unwrap_err();
    assert_eq!(e.code, "opening_too_high");
    // Mur abaissé sous le linteau d'une fenêtre : refusé.
    t.window(&wall, json!({})).unwrap();
    let e = t
        .exec("wall.update", json!({"wall_id": wall, "height": 2000}))
        .unwrap_err();
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("opening_too_high", "/height")
    );
}

#[test]
fn req07_req08_volet_roulant() {
    let mut t = T::new();
    let wall = t.wall4();
    t.window(
        &wall,
        json!({"offset": 200, "width": 1000, "sill": 900, "shutter": {"kind": "roller", "box": "outside", "box_height": 200}}),
    )
    .unwrap();
    t.window(
        &wall,
        json!({"offset": 2000, "width": 1000, "shutter": {"box": "inside", "box_height": 200}}),
    )
    .unwrap();
    let o = t.openings();
    // Extérieur : coffre au-dessus du linteau, baie entière visible.
    assert_eq!(o[0]["shutter"]["box"], json!("outside"));
    assert_eq!(o[0]["visible_height"], json!(1250.0));
    // Intérieur : la baie visible perd la hauteur du coffre.
    assert_eq!(o[1]["shutter"]["kind"], json!("roller"));
    assert_eq!(o[1]["visible_height"], json!(1050.0));
    // Coffre plus haut que la baie : refusé.
    let e = t
        .window(
            &wall,
            json!({"offset": 3100, "width": 800, "shutter": {"box": "inside", "box_height": 1300}}),
        )
        .unwrap_err();
    assert_eq!(e.path, "/shutter/box_height");
}

#[test]
fn req09_position_dans_le_mur() {
    let mut t = T::new();
    let wall = t.wall4();
    t.window(
        &wall,
        json!({"setting": "inner", "offset": 200, "width": 1000}),
    )
    .unwrap();
    t.window(
        &wall,
        json!({"setting": "outer", "offset": 2000, "width": 1000}),
    )
    .unwrap();
    let o = t.openings();
    // Intérieur = face gauche du tracé (y = 100), extérieur = face droite (y = −100).
    assert_eq!(
        bbox(&json!([o[0]["window_outline"]])),
        [200.0, 30.0, 1200.0, 100.0]
    );
    assert_eq!(
        bbox(&json!([o[1]["window_outline"]])),
        [2000.0, -100.0, 3000.0, -30.0]
    );
}

#[test]
fn req11_erreurs_communes() {
    let mut t = T::new();
    let wall = t.wall4();
    let e = t.window(&wall, json!({"offset": 3000})).unwrap_err();
    assert_eq!(e.code, "opening_out_of_wall");
    t.window(&wall, json!({})).unwrap();
    let e = t.window(&wall, json!({"offset": 1500})).unwrap_err();
    assert_eq!(e.code, "opening_overlap");
    let e = t
        .exec(
            "door.place",
            json!({"wall_id": wall, "offset": 1800, "width": 800, "height": 2000, "kind": "swing"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "opening_overlap");
}

#[test]
fn modification_et_annulation_d_une_fenetre() {
    let mut t = T::new();
    let wall = t.wall4();
    let id = t
        .window(
            &wall,
            json!({"shutter": {"box": "inside", "box_height": 200}}),
        )
        .unwrap()["opening_id"]
        .clone();
    t.run(
        "opening.update",
        json!({"opening_id": id, "sill": 1000, "remove_shutter": true, "setting": "outer"}),
    );
    let o = &t.openings()[0];
    assert_eq!(
        (o["sill"].clone(), o["setting"].clone()),
        (json!(1000.0), json!("outer"))
    );
    assert!(o.get("shutter").is_none());
    // Passer en porte-fenêtre ramène l'allège à 0 ; en porte : refusé.
    t.run(
        "opening.update",
        json!({"opening_id": id, "kind": "french_door"}),
    );
    assert_eq!(t.openings()[0]["sill"], json!(0.0));
    let e = t
        .exec("opening.update", json!({"opening_id": id, "kind": "swing"}))
        .unwrap_err();
    assert_eq!(e.path, "/kind");
    t.run("history.undo", json!({}));
    t.run("history.undo", json!({}));
    let o = &t.openings()[0];
    assert_eq!(o["sill"], json!(950.0));
    assert_eq!(o["shutter"]["box_height"], json!(200.0));
    // Suppression puis annulation : la fenêtre revient entière.
    t.run("opening.delete", json!({"opening_id": id}));
    assert!(t.openings().is_empty());
    t.run("history.undo", json!({}));
    assert_eq!(t.openings()[0]["shutter"]["box"], json!("inside"));
}
