//! Tests de la story S01.4 : niveaux (création, hauteurs, altitudes, cave et combles).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{i18n, registry, CommandError, Env, Registry, Workspace};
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
}

impl T {
    /// Projet neuf : un niveau `RDC` à 0, hauteur d'étage 2 700, plancher 200.
    fn new() -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg
            .execute("project.new", json!({"name": "Maison"}), &mut ws)
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        Self { reg, ws, doc }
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
    fn create(&mut self, name: &str, kind: &str, elevation: Option<f64>, height: f64) -> String {
        let mut input = json!({
            "name": name,
            "kind": kind,
            "storey_height": height,
            "floor_thickness": 200,
        });
        if let Some(e) = elevation {
            input["elevation"] = e.into();
        }
        self.run("level.create", input)["level_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }
    fn list(&mut self) -> Vec<Value> {
        self.run("level.list", json!({}))["levels"]
            .as_array()
            .unwrap()
            .clone()
    }
    fn level(&mut self, name: &str) -> Value {
        self.list()
            .into_iter()
            .find(|l| l["name"] == name)
            .unwrap_or_else(|| panic!("niveau {name} absent"))
    }
    fn rdc(&mut self) -> String {
        self.level("RDC")["level_id"].as_str().unwrap().to_owned()
    }
}

#[test]
fn req01_creation() {
    let mut t = T::new();
    let id = t.run(
        "level.create",
        json!({"name": "R+1", "kind": "storey", "storey_height": 2700, "floor_thickness": 200}),
    )["level_id"]
        .clone();
    let l = t.level("R+1");
    assert_eq!(l["level_id"], id);
    assert_eq!(l["kind"], "storey");
    assert_eq!(l["storey_height"], 2700.0);
    assert_eq!(l["floor_thickness"], 200.0);
}

#[test]
fn req02_hauteur_sous_plafond() {
    let mut t = T::new();
    t.create("R+1", "storey", None, 2500.0);
    assert_eq!(t.level("RDC")["clear_height"], 2500.0);
    // Dernier niveau : pas de plancher au-dessus, hauteur d'étage.
    assert_eq!(t.level("R+1")["clear_height"], 2500.0);
    let rdc = t.rdc();
    let r1 = t.level("R+1")["level_id"].clone();
    t.run(
        "level.update",
        json!({"level_id": r1, "floor_thickness": 250}),
    );
    assert_eq!(t.level("RDC")["clear_height"], 2450.0);
    assert!(!rdc.is_empty());
}

#[test]
fn req03_altitude_automatique() {
    let mut t = T::new();
    let out = t.run(
        "level.create",
        json!({"name": "R+1", "kind": "storey", "storey_height": 2600, "floor_thickness": 200}),
    );
    assert_eq!(out["elevation"], 2700.0);
    t.create("R+2", "storey", None, 2500.0);
    assert_eq!(t.level("R+2")["elevation"], 5300.0);
}

#[test]
fn req04_niveau_enterre() {
    let mut t = T::new();
    t.create("Cave", "cellar", Some(-2400.0), 2400.0);
    assert_eq!(t.level("Cave")["underground"], true);
    assert_eq!(t.level("RDC")["underground"], false);
    // Le plancher du RDC (200) réduit la hauteur sous plafond de la cave.
    assert_eq!(t.level("Cave")["clear_height"], 2200.0);
}

#[test]
fn req05_types() {
    let mut t = T::new();
    t.create("Combles", "attic", None, 2000.0);
    assert_eq!(t.level("Combles")["kind"], "attic");
    for kind in ["cellar", "basement", "ground_floor", "storey", "attic"] {
        let e = t.exec(
            "level.create",
            json!({"name": kind, "kind": kind, "elevation": 100000, "storey_height": 1, "floor_thickness": 0}),
        );
        assert!(e.is_ok(), "{kind}");
        let id = e.unwrap()["level_id"].clone();
        t.run("level.delete", json!({ "level_id": id }));
    }
    let e = t
        .exec(
            "level.create",
            json!({"name": "X", "kind": "garage", "storey_height": 2500, "floor_thickness": 0}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    assert_eq!(e.path, "/kind");
}

#[test]
fn req06_ordre() {
    let mut t = T::new();
    t.create("R+1", "storey", Some(2700.0), 2700.0);
    t.create("Combles", "attic", Some(5400.0), 2000.0);
    t.create("Cave", "cellar", Some(-2400.0), 2400.0);
    let names: Vec<Value> = t.list().iter().map(|l| l["name"].clone()).collect();
    assert_eq!(
        names,
        [json!("Cave"), json!("RDC"), json!("R+1"), json!("Combles")]
    );
}

#[test]
fn req07_propagation() {
    let mut t = T::new();
    t.create("R+1", "storey", None, 2700.0);
    t.create("Combles", "attic", None, 2000.0);
    t.create("Cave", "cellar", Some(-2400.0), 2400.0);
    let rdc = t.rdc();
    let out = t.run(
        "level.update",
        json!({"level_id": rdc, "storey_height": 2800}),
    );
    assert_eq!(out["moved"].as_array().unwrap().len(), 2);
    assert_eq!(t.level("R+1")["elevation"], 2800.0);
    assert_eq!(t.level("Combles")["elevation"], 5500.0);
    assert_eq!(
        t.level("Cave")["elevation"],
        -2400.0,
        "le niveau inférieur ne bouge pas"
    );
    // Sans propagation, le RDC agrandi chevaucherait le R+1.
    let e = t
        .exec(
            "level.update",
            json!({"level_id": rdc, "storey_height": 2900, "propagate": false}),
        )
        .unwrap_err();
    assert_eq!(e.code, "level_overlap");
    assert_eq!(t.level("RDC")["storey_height"], 2800.0, "projet intact");
}

#[test]
fn req07_annuler_la_propagation() {
    let mut t = T::new();
    t.create("R+1", "storey", None, 2700.0);
    let before = t.list();
    let rdc = t.rdc();
    t.run(
        "level.update",
        json!({"level_id": rdc, "storey_height": 3000, "name": "Rez"}),
    );
    t.run("history.undo", json!({}));
    assert_eq!(t.list(), before);
    t.run("history.redo", json!({}));
    assert_eq!(t.level("R+1")["elevation"], 3000.0);
    assert_eq!(t.level("Rez")["storey_height"], 3000.0);
}

#[test]
fn req08_chevauchement() {
    let mut t = T::new();
    t.create("R+1", "storey", None, 2700.0);
    let e = t
        .exec(
            "level.create",
            json!({"name": "Mezzanine", "kind": "storey", "elevation": 1000, "storey_height": 2000, "floor_thickness": 200}),
        )
        .unwrap_err();
    assert_eq!(e.code, "level_overlap");
    assert_eq!(e.path, "/elevation");
    assert!(i18n::has_key("fr", &e.message_key));
    // Niveaux jointifs : acceptés (le haut de l'un est le plancher de l'autre).
    t.create("Cave", "cellar", Some(-2700.0), 2700.0);
    // Demi-niveau : un niveau ordinaire à altitude intermédiaire, s'il ne chevauche rien.
    t.create("Entresol", "storey", Some(-3500.0), 800.0);
}

#[test]
fn req09_req10_suppression_et_annulation() {
    let mut t = T::new();
    let id = t.create("R+1", "storey", None, 2600.0);
    let before = t.list();
    t.run("level.delete", json!({"level_id": id, "force": true}));
    assert_eq!(t.list().len(), 1);
    t.run("history.undo", json!({}));
    assert_eq!(t.list(), before, "niveau restauré avec son identifiant");
    let e = t
        .exec(
            "level.delete",
            json!({"level_id": "019b0a1e-9f40-7000-8000-00000000ffff"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "level_not_found");
    // Sans objet sur le niveau (aucun type d'objet avant S03.1), la suppression sans force passe.
    t.run("level.delete", json!({ "level_id": id }));
    let describe = t
        .reg
        .execute(
            "command.describe",
            json!({"name": "level.delete"}),
            &mut t.ws,
        )
        .unwrap()
        .output;
    assert!(describe["errors"]
        .as_array()
        .unwrap()
        .contains(&json!("level_not_empty")));
}

/// S24.6/REQ-07 : le seul niveau d'un projet ne se supprime pas, même avec `force`.
#[test]
fn s24_6_dernier_niveau_refuse() {
    let mut t = T::new();
    let rdc = t.rdc();
    for force in [false, true] {
        let e = t
            .exec("level.delete", json!({ "level_id": rdc, "force": force }))
            .unwrap_err();
        assert_eq!(e.code, "last_level");
    }
    assert_eq!(t.list().len(), 1);
}

#[test]
fn req11_nom_unique() {
    let mut t = T::new();
    for name in ["RDC", "rdc"] {
        let e = t
            .exec(
                "level.create",
                json!({"name": name, "kind": "storey", "storey_height": 2700, "floor_thickness": 200}),
            )
            .unwrap_err();
        assert_eq!(e.code, "level_name_taken");
    }
    let id = t.create("R+1", "storey", None, 2700.0);
    let e = t
        .exec("level.update", json!({"level_id": id, "name": "RDC"}))
        .unwrap_err();
    assert_eq!(e.code, "level_name_taken");
    // Renommer un niveau avec son propre nom : accepté.
    t.run("level.update", json!({"level_id": id, "name": "R+1"}));
}

#[test]
fn verification_de_la_story() {
    let mut t = T::new();
    t.create("Cave", "cellar", Some(-2400.0), 2400.0);
    t.create("R+1", "storey", None, 2700.0);
    t.create("Combles", "attic", None, 2200.0);
    let levels = t.list();
    let summary: Vec<(String, f64, f64)> = levels
        .iter()
        .map(|l| {
            (
                l["name"].as_str().unwrap().to_owned(),
                l["elevation"].as_f64().unwrap(),
                l["clear_height"].as_f64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        summary,
        [
            ("Cave".into(), -2400.0, 2200.0),
            ("RDC".into(), 0.0, 2500.0),
            ("R+1".into(), 2700.0, 2500.0),
            ("Combles".into(), 5400.0, 2200.0),
        ]
    );
}

#[test]
fn rejeu_garde_les_identifiants() {
    let mut t = T::new();
    t.create("R+1", "storey", None, 2700.0);
    let rdc = t.rdc();
    t.run(
        "level.update",
        json!({"level_id": rdc, "storey_height": 2800}),
    );
    let replayed = t.run("history.replay", json!({}))["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(t.ws.docs[&replayed].project, t.ws.docs[&t.doc].project);
}

#[test]
fn propriete_tout_annuler() {
    // Séquences pseudo-aléatoires de commandes de niveaux, puis tout annuler.
    let mut seed: u64 = 42;
    let mut next = |n: u64| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) % n
    };
    for _ in 0..20 {
        let mut t = T::new();
        let initial = t.ws.docs[&t.doc].project.clone();
        for step in 0..40 {
            let ids: Vec<Value> = t.list().iter().map(|l| l["level_id"].clone()).collect();
            let pick = if ids.is_empty() {
                json!("019b0a1e-9f40-7000-8000-00000000ffff")
            } else {
                ids[next(ids.len() as u64) as usize].clone()
            };
            let _ = match next(4) {
                0 => t.exec(
                    "level.create",
                    json!({"name": format!("N{step}"), "kind": "storey",
                           "elevation": (next(40) as f64 - 10.0) * 500.0,
                           "storey_height": 500 + next(3000), "floor_thickness": next(300)}),
                ),
                1 => t.exec(
                    "level.update",
                    json!({"level_id": pick, "storey_height": 500 + next(3000),
                           "propagate": next(2) == 0}),
                ),
                2 => t.exec("level.delete", json!({"level_id": pick, "force": true})),
                _ => t.exec("history.undo", json!({})),
            };
        }
        while t.exec("history.undo", json!({})).is_ok() {}
        assert_eq!(t.ws.docs[&t.doc].project, initial);
    }
}
