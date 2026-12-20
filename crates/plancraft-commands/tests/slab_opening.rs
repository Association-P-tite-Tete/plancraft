//! Tests de la story S04.2 : trémies (tableau « Vérification »).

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
}

/// Surface pair-impair d'un contour à plusieurs anneaux.
fn area(rings: &Value) -> f64 {
    rings
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            let p: Vec<[f64; 2]> = serde_json::from_value(r.clone()).unwrap();
            let n = p.len();
            ((0..n)
                .map(|i| {
                    let (a, b) = (p[i], p[(i + 1) % n]);
                    a[0] * b[1] - b[0] * a[1]
                })
                .sum::<f64>()
                / 2.0)
                .abs()
        })
        .fold((0.0, 0), |(acc, k), a| {
            (if k == 0 { acc + a } else { acc - a }, k + 1)
        })
        .0
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-3
}

const STAIRS: [[f64; 2]; 4] = [
    [500.0, 500.0],
    [1500.0, 500.0],
    [1500.0, 3500.0],
    [500.0, 3500.0],
];

impl T {
    /// Rectangle de murs de 200 : intérieur 5000 × 4000, emprise 5200 × 4200.
    fn rect(&mut self, level: &str) {
        self.run(
            "wall.create",
            json!({"level_id": level, "points": [[-100, -100], [5100, -100], [5100, 4100], [-100, 4100]], "closed": true, "thickness": 200}),
        );
    }
    /// Niveau R+1 posé sur le RDC, avec ses murs.
    fn upper(&mut self) -> String {
        let up = self.run(
            "level.create",
            json!({"name": "R+1", "kind": "storey", "storey_height": 2700, "floor_thickness": 220}),
        )["level_id"]
            .as_str()
            .unwrap()
            .to_owned();
        self.rect(&up);
        up
    }
    fn slabs(&mut self, level: &str) -> Vec<Value> {
        self.run("slab.list", json!({"level_id": level}))["slabs"]
            .as_array()
            .unwrap()
            .clone()
    }
    fn openings(&mut self) -> Vec<Value> {
        self.run("slab_opening.list", json!({}))["openings"]
            .as_array()
            .unwrap()
            .clone()
    }
}

#[test]
fn req01_req03_creation_et_usage() {
    let mut t = T::new();
    let up = t.upper();
    let full = area(&t.slabs(&up)[0]["polygon"]);
    let out = t.run(
        "slab_opening.create",
        json!({"level_id": up, "polygon": STAIRS, "usage": "stairs"}),
    );
    assert!(close(out["area_mm2"].as_f64().unwrap(), 3_000_000.0));
    assert_eq!(out["warnings"], json!([]));
    assert!(out.get("guard_height").is_none());
    let s = &t.slabs(&up)[0];
    // Le contour du plancher ne change pas ; le contour net est percé.
    assert!(close(area(&s["polygon"]), full));
    assert!(close(area(&s["net_polygon"]), full - 3_000_000.0));
    let o = &t.openings()[0];
    assert_eq!(o["usage"], "stairs");
    assert_eq!(o["opening_id"], out["opening_id"]);
    assert_eq!(o["slab_ids"], json!([s["slab_id"]]));
    // Par plancher visé.
    let slab = s["slab_id"].clone();
    let out = t.run(
        "slab_opening.create",
        json!({"slab_id": slab, "polygon": [[3000, 1000], [3400, 1000], [3400, 1400], [3000, 1400]], "usage": "flue"}),
    );
    assert!(close(out["area_mm2"].as_f64().unwrap(), 160_000.0));
    assert_eq!(t.openings().len(), 2);
    // Le RDC n'est pas percé.
    let l0 = t.l0.clone();
    let s0 = &t.slabs(&l0)[0];
    assert_eq!(s0["polygon"], s0["net_polygon"]);
}

#[test]
fn req02_toutes_les_couches_de_tous_les_planchers() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    t.rect(&l0);
    let room = t.run("room.list", json!({}))["rooms"][0]["room_id"].clone();
    t.run("slab.create", json!({"level_id": l0, "room_id": room}));
    let before: Vec<f64> = t
        .slabs(&l0)
        .iter()
        .map(|s| area(&s["net_polygon"]))
        .collect();
    assert_eq!(before.len(), 2);
    t.run(
        "slab_opening.create",
        json!({"level_id": l0, "polygon": STAIRS, "usage": "void"}),
    );
    let slabs = t.slabs(&l0);
    for (s, b) in slabs.iter().zip(&before) {
        assert!(close(area(&s["net_polygon"]), b - 3_000_000.0), "{s}");
    }
    assert_eq!(t.openings()[0]["slab_ids"].as_array().unwrap().len(), 2);
}

#[test]
fn req06_req07_garde_corps_du_referentiel() {
    let mut t = T::new();
    let up = t.upper();
    let out = t.run(
        "slab_opening.create",
        json!({"level_id": up, "polygon": STAIRS, "usage": "stairs", "guard": {"sides": [1, 2]}}),
    );
    assert_eq!(out["guard_height"], json!(1000.0));
    // Hauteur vérifiée par Cédric (S18.6) : plus d'avertissement de règle non vérifiée.
    assert!(!out["warnings"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|w| w["code"] == "rule_unverified"));
    let o = &t.openings()[0];
    assert_eq!(o["guard"], json!({"sides": [1, 2], "height": 1000.0}));
    // Côté inexistant : refus.
    let e = t
        .exec(
            "slab_opening.create",
            json!({"level_id": up, "polygon": STAIRS, "usage": "stairs", "guard": {"sides": [4]}}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    // Pays sans règle de garde-corps : refus plutôt qu'une valeur inventée.
    let p = &mut t.ws.docs.get_mut(&t.doc).unwrap().project;
    p.country = "ZZ".into();
    p.locale.jurisdiction = "ZZ".into();
    let e = t
        .exec(
            "slab_opening.create",
            json!({"level_id": up, "polygon": [[3000, 1000], [3400, 1000], [3400, 1400], [3000, 1400]], "usage": "stairs", "guard": {"sides": [0]}}),
        )
        .unwrap_err();
    assert_eq!(e.code, "rule_missing_for_country");
}

#[test]
fn req08_hors_plancher_et_contour_invalide() {
    let mut t = T::new();
    let up = t.upper();
    let e = t
        .exec(
            "slab_opening.create",
            json!({"level_id": up, "polygon": [[4500, 500], [5600, 500], [5600, 1500], [4500, 1500]], "usage": "void"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "opening_outside_slab");
    assert_eq!(e.path.as_str(), "/polygon");
    // Niveau sans murs : plancher vide, toute trémie en sort.
    let l0 = t.l0.clone();
    let e = t
        .exec(
            "slab_opening.create",
            json!({"level_id": l0, "polygon": STAIRS, "usage": "void"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "opening_outside_slab");
    let e = t
        .exec(
            "slab_opening.create",
            json!({"level_id": up, "polygon": [[500, 500], [1500, 3500], [1500, 500], [500, 3500]], "usage": "void"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_polygon");
    assert!(t.openings().is_empty());
}

#[test]
fn modification_suppression_et_annulation() {
    let mut t = T::new();
    let up = t.upper();
    let id = t.run(
        "slab_opening.create",
        json!({"level_id": up, "polygon": STAIRS, "usage": "stairs", "guard": {"sides": [1]}}),
    )["opening_id"]
        .clone();
    t.run(
        "slab_opening.update",
        json!({"opening_id": id, "usage": "void", "guard": {"sides": []}}),
    );
    let o = &t.openings()[0];
    assert_eq!(o["usage"], "void");
    assert!(o.get("guard").is_none());
    let e = t
        .exec(
            "slab_opening.update",
            json!({"opening_id": id, "polygon": [[4500, 500], [5600, 500], [5600, 1500], [4500, 1500]]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "opening_outside_slab");
    t.run("history.undo", json!({}));
    let o = &t.openings()[0];
    assert_eq!(o["usage"], "stairs");
    assert_eq!(o["guard"]["sides"], json!([1]));
    t.run("slab_opening.delete", json!({"opening_id": id}));
    assert!(t.openings().is_empty());
    let e = t
        .exec("slab_opening.delete", json!({"opening_id": id}))
        .unwrap_err();
    assert_eq!(e.code, "opening_not_found");
    t.run("history.undo", json!({}));
    assert_eq!(t.openings().len(), 1);
    // Annuler la création rebouche.
    t.run("history.undo", json!({}));
    assert!(t.openings().is_empty());
    t.run("history.redo", json!({}));
    assert_eq!(t.openings()[0]["opening_id"], id);
    // Supprimer le niveau emporte ses trémies ; l'annulation les rend.
    t.run("level.delete", json!({"level_id": up, "force": true}));
    assert!(t.openings().is_empty());
    t.run("history.undo", json!({}));
    assert_eq!(t.openings().len(), 1);
}

#[test]
fn rejeu_memes_tremies() {
    let mut t = T::new();
    let up = t.upper();
    t.run(
        "slab_opening.create",
        json!({"level_id": up, "polygon": STAIRS, "usage": "shaft", "guard": {"sides": [0]}}),
    );
    let before = t.openings();
    let out = t.run("history.replay", json!({}));
    let copy = out["doc"].as_str().unwrap().to_owned();
    let replayed = t
        .reg
        .execute("slab_opening.list", json!({"doc": copy}), &mut t.ws)
        .unwrap()
        .output;
    assert_eq!(json!(before), replayed["openings"]);
}
