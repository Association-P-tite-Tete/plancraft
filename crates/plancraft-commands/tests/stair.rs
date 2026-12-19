//! Tests de la story S04.3 : escaliers (tableau « Vérification »).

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

fn close(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() < eps
}

impl T {
    /// R+1 au sol fini 2720 (hauteur d'étage 2720, plancher 220), murs 6200 × 4200.
    fn upper(&mut self) -> String {
        let l0 = self.l0.clone();
        self.run(
            "level.update",
            json!({"level_id": l0, "storey_height": 2720}),
        );
        let up = self.run(
            "level.create",
            json!({"name": "R+1", "kind": "storey", "storey_height": 2700, "floor_thickness": 220}),
        )["level_id"]
            .as_str()
            .unwrap()
            .to_owned();
        for l in [l0, up.clone()] {
            self.run(
                "wall.create",
                json!({"level_id": l, "points": [[-100, -100], [6100, -100], [6100, 4100], [-100, 4100]], "closed": true, "thickness": 200}),
            );
        }
        up
    }
    fn stair(&mut self, up: &str, extra: Value) -> Value {
        let l0 = self.l0.clone();
        let mut input = json!({"from_level_id": l0, "to_level_id": up, "shape": "straight", "origin": [1000, 500], "direction_deg": 0, "width": 900});
        for (k, v) in extra.as_object().unwrap() {
            input[k] = v.clone();
        }
        self.run("stair.create", input)
    }
    fn check(&mut self, id: &Value) -> Value {
        self.run("stair.check", json!({"stair_id": id}))
    }
}

fn check<'a>(c: &'a Value, id: &str) -> &'a Value {
    c["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == id)
        .unwrap()
}

#[test]
fn req01_req03_req04_hauteur_et_marches() {
    let mut t = T::new();
    let up = t.upper();
    let out = t.stair(&up, json!({"going": 260}));
    assert_eq!(out["rise"], json!(2720.0));
    assert_eq!(out["risers"], 16);
    assert_eq!(out["riser_height"], json!(170.0));
    assert!(out["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .all(|w| w["code"] == "rule_unverified"));
    // Sans giron : giron au milieu de la plage de Blondel (620 − 2 × 170).
    let out = t.stair(&up, json!({"origin": [1000, 2500]}));
    assert!(close(out["going"].as_f64().unwrap(), 280.0, 1e-9));
    // Nombre imposé.
    let out = t.stair(
        &up,
        json!({"risers": 17, "going": 250, "origin": [4000, 500]}),
    );
    assert!(close(out["riser_height"].as_f64().unwrap(), 160.0, 1e-9));
}

#[test]
fn req02_req10_formes_emprise_reculement() {
    let mut t = T::new();
    let up = t.upper();
    let out = t.stair(&up, json!({"going": 260}));
    assert!(close(out["run"].as_f64().unwrap(), 3900.0, 1e-9));
    assert_eq!(out["footprint"].as_array().unwrap().len(), 4);
    let mut areas = Vec::new();
    for shape in ["straight", "quarter_left", "quarter_right", "half"] {
        let out = t.stair(&up, json!({"shape": shape, "going": 250}));
        let fp: Vec<[f64; 2]> = serde_json::from_value(out["footprint"].clone()).unwrap();
        let n = fp.len();
        let a = (0..n)
            .map(|i| fp[i][0] * fp[(i + 1) % n][1] - fp[(i + 1) % n][0] * fp[i][1])
            .sum::<f64>()
            .abs()
            / 2.0;
        areas.push((shape, out["run"].as_f64().unwrap(), a));
    }
    // Quart gauche et droit : mêmes dimensions, en miroir ; les autres formes diffèrent.
    assert!(close(areas[1].2, areas[2].2, 1e-3));
    assert!(
        areas[0].1 > areas[1].1 && areas[1].1 > areas[3].1,
        "{areas:?}"
    );
    let e = t
        .exec(
            "stair.create",
            json!({"from_level_id": t.l0.clone(), "to_level_id": up, "shape": "spiral", "origin": [0, 0], "direction_deg": 0, "width": 900}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

#[test]
fn req05_req08_controles() {
    let mut t = T::new();
    let up = t.upper();
    let id = t.stair(&up, json!({"going": 260}))["stair_id"].clone();
    let c = t.check(&id);
    let b = check(&c, "blondel");
    assert_eq!(b["value"], json!(600.0));
    assert_eq!(b["min"], json!(580.0));
    assert_eq!(b["max"], json!(660.0));
    assert_eq!(b["rule_id"], "fr.stairs.blondel");
    assert_eq!(b["status"], "pass");
    let r = check(&c, "riser_height");
    assert_eq!(r["value"], json!(170.0));
    assert_eq!(r["status"], "pass");
    assert!(check(&c, "headroom")["value"].is_number());
    // Giron trop court : Blondel hors plage.
    t.run("stair.update", json!({"stair_id": id, "going": 220}));
    let c = t.check(&id);
    assert_eq!(check(&c, "blondel")["status"], "fail");
    assert_eq!(check(&c, "blondel")["code"], "stair_blondel_out_of_range");
    // Repère non vérifié (hauteur de marche à confirmer) : signalé ; échappée vérifiée : non.
    let warned = |id: &str| {
        c["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["rule_id"] == id)
    };
    assert!(warned("fr.stairs.riser_height"));
    assert!(!warned("fr.stairs.headroom"));
}

#[test]
fn req06_balancement_quart_tournant() {
    let mut t = T::new();
    let up = t.upper();
    let out = t.stair(&up, json!({"shape": "quarter_left", "going": 250}));
    let id = out["stair_id"].clone();
    // Les points des nez sur la ligne de foulée sont espacés d'un giron le long de cette ligne :
    // l'arc entre deux points du virage vaut le giron (écart < 1 mm).
    let list = t.run("stair.list", json!({}));
    let s = list["stairs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["stair_id"] == id)
        .unwrap();
    assert_eq!(s["computed"]["going"], json!(250.0));
    // Contrôle direct par la géométrie : longueur de la ligne de foulée = girons × giron.
    let spec = plancraft_geom::stairs::Spec {
        shape: plancraft_model::StairShape::QuarterLeft,
        origin: [1000.0, 500.0],
        direction_deg: 0.0,
        width: 900.0,
        stringer: 0.0,
        treads: 15,
        going: 250.0,
    };
    let l = plancraft_geom::stairs::layout(&spec).unwrap();
    let f = plancraft_geom::stairs::walking_offset(spec.shape, 900.0, 0.0);
    let a = (l.length - std::f64::consts::FRAC_PI_2 * f) / 2.0;
    let centre = [1000.0 + a, 950.0];
    for w in l.nosing_points.windows(2) {
        let (p, q) = (w[0], w[1]);
        // Développé entre deux points : droite, arc, ou mélange (on le recalcule à partir des
        // abscisses projetées sur la ligne de foulée).
        let s = |x: [f64; 2]| {
            if x[0] <= 1000.0 + a + 1e-9 {
                x[0] - 1000.0
            } else if x[1] >= 950.0 - 1e-9 {
                a + std::f64::consts::FRAC_PI_2 * f + (x[1] - 950.0)
            } else {
                let ang = (x[0] - centre[0]).atan2(centre[1] - x[1]);
                a + ang * f
            }
        };
        assert!(close(s(q) - s(p), 250.0, 1.0), "{p:?} → {q:?}");
    }
}

#[test]
fn req07_req09_echappee_et_tremie() {
    let mut t = T::new();
    let up = t.upper();
    // Droit 16 × 170, giron 260 : nez de x = 1000 à 4900 (dernier à 4640), y de 50 à 950.
    let id = t.stair(&up, json!({"going": 260}))["stair_id"].clone();
    // Sans trémie : signalé.
    let c = t.check(&id);
    assert_eq!(check(&c, "opening")["status"], "fail");
    assert_eq!(check(&c, "opening")["code"], "stair_no_opening");
    assert!(c.get("opening_id").is_none());
    // Trémie longue (de x = 1700 à 4900) : échappée suffisante, trémie liée.
    let o = t.run(
        "slab_opening.create",
        json!({"level_id": up, "polygon": [[1700, 0], [4900, 0], [4900, 1000], [1700, 1000]], "usage": "stairs"}),
    )["opening_id"]
        .clone();
    let c = t.check(&id);
    assert_eq!(c["opening_id"], o);
    assert_eq!(check(&c, "opening")["status"], "pass");
    let h = check(&c, "headroom");
    assert_eq!(h["status"], "pass", "{h}");
    assert_eq!(h["min"], json!(1900.0));
    // Trémie raccourcie de 400 : échappée insuffisante.
    t.run(
        "slab_opening.update",
        json!({"opening_id": o, "polygon": [[2100, 0], [4900, 0], [4900, 1000], [2100, 1000]]}),
    );
    let c = t.check(&id);
    let h = check(&c, "headroom");
    assert_eq!(h["status"], "fail", "{h}");
    assert_eq!(h["code"], "stair_headroom_too_low");
    assert!(h["value"].as_f64().unwrap() < 1900.0);
}

#[test]
fn req12_ne_rentre_pas() {
    let mut t = T::new();
    let up = t.upper();
    let out = t.stair(&up, json!({"max_run": 2000}));
    assert!(out["run"].as_f64().unwrap() <= 2000.0 + 1e-6);
    assert_eq!(out["warnings"][0]["code"], "stair_blondel_out_of_range");
    assert_eq!(
        t.run("stair.list", json!({}))["stairs"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    // Avec de la place : pas d'avertissement, et ça tient.
    let out = t.stair(&up, json!({"max_run": 4500, "origin": [1000, 2500]}));
    assert!(out["run"].as_f64().unwrap() <= 4500.0 + 1e-6);
    assert!(out["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .all(|w| w["code"] == "rule_unverified"));
}

#[test]
fn modification_suppression_annulation_rejeu() {
    let mut t = T::new();
    let up = t.upper();
    let id = t.stair(&up, json!({"going": 260}))["stair_id"].clone();
    let out = t.run(
        "stair.update",
        json!({"stair_id": id, "shape": "half", "width": 1000}),
    );
    assert_eq!(out["risers"], 16);
    t.run("history.undo", json!({}));
    let list = t.run("stair.list", json!({}));
    assert_eq!(list["stairs"][0]["stair"]["shape"], "straight");
    t.run("stair.update", json!({"stair_id": id, "reset": ["going"]}));
    let list = t.run("stair.list", json!({}));
    assert!(list["stairs"][0]["stair"].get("going").is_none());
    t.run("stair.delete", json!({"stair_id": id}));
    let e = t.exec("stair.check", json!({"stair_id": id})).unwrap_err();
    assert_eq!(e.code, "stair_not_found");
    t.run("history.undo", json!({}));
    let before = t.run("stair.list", json!({}));
    assert_eq!(before["stairs"].as_array().unwrap().len(), 1);
    let copy = t.run("history.replay", json!({}))["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let replayed = t
        .reg
        .execute("stair.list", json!({"doc": copy}), &mut t.ws)
        .unwrap()
        .output;
    assert_eq!(
        before["stairs"][0]["computed"],
        replayed["stairs"][0]["computed"]
    );
    assert_eq!(
        before["stairs"][0]["stair_id"],
        replayed["stairs"][0]["stair_id"]
    );
    // Le niveau d'arrivée bouge : la hauteur suit.
    t.run(
        "level.update",
        json!({"level_id": t.l0.clone(), "storey_height": 2550}),
    );
    let list = t.run("stair.list", json!({}));
    assert_eq!(list["stairs"][0]["computed"]["rise"], json!(2550.0));
}
