//! Tests de la story S03.2 : types de murs multicouches (tableau « Vérification »).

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
    fn types(&mut self) -> Vec<Value> {
        self.run("walltype.list", json!({}))["types"]
            .as_array()
            .unwrap()
            .clone()
    }
    fn walls(&mut self) -> Vec<Value> {
        self.run("wall.list", json!({}))["walls"]
            .as_array()
            .unwrap()
            .clone()
    }
    /// Type parpaing 200 + isolant 100 + plaque 13.
    fn doubled(&mut self) -> String {
        self.run(
            "walltype.create",
            json!({"name": "Parpaing doublé", "layers": [
                {"material_id": "concrete_block", "thickness": 200, "function": "structure", "load_bearing": true},
                {"material_id": "mineral_wool", "thickness": 100, "function": "insulation", "load_bearing": false},
                {"material_id": "plasterboard", "thickness": 13, "function": "finish", "load_bearing": false}
            ]}),
        )["walltype_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }
    fn wall(&mut self, points: Value) -> Vec<String> {
        let l0 = self.l0.clone();
        self.run("wall.create", json!({"level_id": l0, "points": points}))["wall_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect()
    }
}

fn has(ring: &Value, p: [f64; 2]) -> bool {
    ring.as_array().unwrap().iter().any(|q| {
        (q[0].as_f64().unwrap() - p[0]).abs() < 1e-6 && (q[1].as_f64().unwrap() - p[1]).abs() < 1e-6
    })
}

#[test]
fn req01_req02_req03_type_et_epaisseur() {
    let mut t = T::new();
    let id = t.doubled();
    let ty = t
        .types()
        .into_iter()
        .find(|x| x["walltype_id"] == json!(id))
        .unwrap();
    assert_eq!(ty["thickness"], json!(313.0));
    let layers = ty["layers"].as_array().unwrap();
    let mats: Vec<&str> = layers
        .iter()
        .map(|l| l["material_id"].as_str().unwrap())
        .collect();
    assert_eq!(mats, ["concrete_block", "mineral_wool", "plasterboard"]);
    assert_eq!(layers[0]["load_bearing"], json!(true));
    assert_eq!(layers[1]["function"], json!("insulation"));
}

#[test]
fn req04_req05_bibliotheque_francaise() {
    let mut t = T::new();
    let names: Vec<String> = t
        .types()
        .iter()
        .map(|x| x["name_key"].as_str().unwrap().to_owned())
        .collect();
    for base in [
        "parpaing-20",
        "brique-20",
        "pierre-50",
        "beton-20",
        "ossature-bois",
    ] {
        for key in [
            format!("walltype-builtin-{base}"),
            format!("walltype-builtin-{base}-doublage"),
        ] {
            assert!(names.contains(&key), "{key} absent de {names:?}");
        }
    }
    // Identifiants fixes d'un projet à l'autre.
    let mut other = T::new();
    assert_eq!(other.types()[0]["walltype_id"], t.types()[0]["walltype_id"]);
    // Toute couche de la bibliothèque a un matériau connu et une épaisseur positive.
    for ty in t.types() {
        for l in ty["layers"].as_array().unwrap() {
            assert!(
                plancraft_commands::walltype::material(l["material_id"].as_str().unwrap())
                    .is_some()
            );
            assert!(l["thickness"].as_f64().unwrap() > 0.0);
        }
    }
}

#[test]
fn req06_req07_attribution_et_cascade() {
    let mut t = T::new();
    let ty = t.doubled();
    let ids = t.wall(json!([[0, 0], [5000, 0], [5000, 4000]]));
    assert_eq!(t.walls()[0]["thickness"], json!(200.0));
    let out = t.run("wall.set_type", json!({"wall_ids": ids, "walltype_id": ty}));
    assert_eq!(out["count"], json!(2));
    assert!(t.walls().iter().all(|w| w["thickness"] == json!(313.0)));
    // Isolant de 100 à 140 : tous les murs du type à 353, raccords recalculés.
    let out = t.run(
        "walltype.update",
        json!({"walltype_id": ty, "layers": [
            {"material_id": "concrete_block", "thickness": 200, "function": "structure", "load_bearing": true},
            {"material_id": "mineral_wool", "thickness": 140, "function": "insulation", "load_bearing": false},
            {"material_id": "plasterboard", "thickness": 13, "function": "finish", "load_bearing": false}
        ]}),
    );
    assert_eq!(out["thickness"], json!(353.0));
    assert_eq!(out["walls_updated"], json!(2));
    let w = t.walls();
    assert!(w.iter().all(|w| w["thickness"] == json!(353.0)));
    // Alignement centré : angle extérieur à 176,5 du tracé.
    assert!(has(&w[0]["outline"][0], [5176.5, -176.5]));
    // Annuler la mise à jour, puis l'attribution.
    t.run("history.undo", json!({}));
    assert!(t.walls().iter().all(|w| w["thickness"] == json!(313.0)));
    t.run("history.undo", json!({}));
    let w = t.walls();
    assert!(w
        .iter()
        .all(|w| w["thickness"] == json!(200.0) && w.get("walltype_id").is_none()));
    // Épaisseur d'un mur typé : celle du type.
    t.run("history.redo", json!({}));
    let e = t
        .exec("wall.update", json!({"wall_id": ids[0], "thickness": 250}))
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

#[test]
fn req08_req09_reference_et_raccord_par_couche() {
    let mut t = T::new();
    let ty = t.doubled();
    let ids = t.wall(json!([[0, 0], [5000, 0], [5000, 4000]]));
    t.run(
        "wall.set_type",
        json!({"wall_ids": ids, "walltype_id": ty, "reference": "core_exterior"}),
    );
    let w = t.walls();
    // Face extérieure du parpaing sur la ligne tracée, doublage vers l'intérieur.
    let layers = w[0]["layers"].as_array().unwrap();
    assert_eq!(layers.len(), 3);
    assert!(
        has(&layers[0]["outline"][0], [0.0, 0.0]) && has(&layers[0]["outline"][0], [0.0, 200.0])
    );
    // Parpaings raccordés entre eux, doublages entre eux, sur la diagonale de l'angle.
    for wall in &w {
        let l = wall["layers"].as_array().unwrap();
        assert!(
            has(&l[0]["outline"][0], [5000.0, 0.0]) && has(&l[0]["outline"][0], [4800.0, 200.0])
        );
        assert!(
            has(&l[2]["outline"][0], [4700.0, 300.0]) && has(&l[2]["outline"][0], [4687.0, 313.0])
        );
    }
}

#[test]
fn req10_req11_refus() {
    let mut t = T::new();
    let ty = t.doubled();
    let ids = t.wall(json!([[0, 0], [5000, 0]]));
    t.run("wall.set_type", json!({"wall_ids": ids, "walltype_id": ty}));
    let e = t
        .exec("walltype.delete", json!({ "walltype_id": ty }))
        .unwrap_err();
    assert_eq!(e.code, "walltype_in_use");
    // Couche d'épaisseur nulle : refusée par le registre.
    let e = t
        .exec(
            "walltype.create",
            json!({"name": "X", "layers": [{"material_id": "brick", "thickness": 0, "function": "structure", "load_bearing": true}]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    assert_eq!(e.path, "/layers/0/thickness");
    let e = t
        .exec(
            "walltype.create",
            json!({"name": "X", "layers": [{"material_id": "kryptonite", "thickness": 10, "function": "structure", "load_bearing": true}]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "material_not_found");
    let absent = "019b0a1e-9f40-7000-8000-00000000eeee";
    let e = t
        .exec(
            "wall.set_type",
            json!({"wall_ids": ids, "walltype_id": absent}),
        )
        .unwrap_err();
    assert_eq!(e.code, "walltype_not_found");
    let e = t
        .exec(
            "wall.set_type",
            json!({"wall_ids": [absent], "walltype_id": ty}),
        )
        .unwrap_err();
    assert_eq!(e.code, "wall_not_found");
    // Mur rendu simple : le type se supprime, l'annulation le remet à son rang.
    t.run(
        "wall.set_type",
        json!({"wall_ids": ids, "walltype_id": null}),
    );
    let before = t.types();
    t.run("walltype.delete", json!({ "walltype_id": ty }));
    assert_eq!(t.types().len(), before.len() - 1);
    t.run("history.undo", json!({}));
    assert_eq!(t.types(), before);
}

#[test]
fn req12_mur_simple_une_couche() {
    let mut t = T::new();
    t.wall(json!([[0, 0], [5000, 0]]));
    let w = &t.walls()[0];
    let layers = w["layers"].as_array().unwrap();
    assert_eq!(layers.len(), 1);
    assert!(layers[0].get("material_id").is_none());
    assert_eq!(layers[0]["outline"], w["outline"]);
}

#[test]
fn rejeu_et_aller_retour() {
    let mut t = T::new();
    let ty = t.doubled();
    let ids = t.wall(json!([[0, 0], [5000, 0]]));
    t.run(
        "wall.set_type",
        json!({"wall_ids": ids, "walltype_id": ty, "reference": "core_interior"}),
    );
    let p = t.ws.docs[&t.doc].project.clone();
    assert_eq!(
        plancraft_model::read_project(&plancraft_model::write_project(&p)).unwrap(),
        p
    );
    let replayed = t.run("history.replay", json!({}))["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(t.ws.docs[&replayed].project.levels, p.levels);
    assert_eq!(t.ws.docs[&replayed].project.wall_types, p.wall_types);
}
