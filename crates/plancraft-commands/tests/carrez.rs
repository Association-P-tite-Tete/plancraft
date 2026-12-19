//! Tests de la story S05.6 : surface Carrez par lot (tableau « Vérification », REQ-01 à REQ-08 et
//! REQ-12 ; l'attestation PDF, REQ-09 à REQ-11, est testée dans
//! `plancraft-render/tests/carrez_certificate.rs`).
//!
//! Projet en France, murs de 200 mm, cotes des pièces au nu intérieur, niveau de 2,70 m.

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
    next_x: f64,
}

impl T {
    fn new() -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg
            .execute(
                "project.new",
                json!({"name": "Immeuble", "country": "FR"}),
                &mut ws,
            )
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let l0 = ws.docs[&doc].project.levels[0].id.to_string();
        Self {
            reg,
            ws,
            doc,
            l0,
            next_x: 0.0,
        }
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

    /// Pièce de `w` × `h` au nu intérieur, posée à droite des précédentes ; renvoie son
    /// identifiant, l'abscisse de son coin et l'identifiant du premier mur de son contour.
    fn room(&mut self, w: f64, h: f64) -> (String, f64, String) {
        let x = self.next_x;
        self.next_x += w + 1000.0;
        let (a, b, c, d) = (x - 100.0, -100.0, x + w + 100.0, h + 100.0);
        let level = self.l0.clone();
        let wall = self.run(
            "wall.create",
            json!({"level_id": level, "points": [[a, b], [c, b], [c, d], [a, d]], "closed": true, "thickness": 200}),
        )["wall_ids"][0]
            .as_str()
            .unwrap()
            .to_owned();
        let rooms = self.run("room.list", json!({"level_id": level}))["rooms"].clone();
        let id = rooms
            .as_array()
            .unwrap()
            .iter()
            .find(|r| {
                let ring = r["polygon"][0].as_array().unwrap();
                let xs: Vec<f64> = ring.iter().map(|p| p[0].as_f64().unwrap()).collect();
                let cx = x + w / 2.0;
                xs.iter().cloned().fold(f64::MAX, f64::min) < cx
                    && cx < xs.iter().cloned().fold(f64::MIN, f64::max)
            })
            .expect("pièce")["room_id"]
            .as_str()
            .unwrap()
            .to_owned();
        (id, x, wall)
    }

    fn usage(&mut self, room: &str, usage: &str) {
        self.run("room.update", json!({"room_id": room, "usage": usage}));
    }

    fn lot(&mut self, number: &str, kind: &str, rooms: &[&str]) -> String {
        let id = self.run("lot.create", json!({"number": number, "kind": kind}))["lot_id"]
            .as_str()
            .unwrap()
            .to_owned();
        if !rooms.is_empty() {
            self.run("lot.assign_rooms", json!({"lot_id": id, "room_ids": rooms}));
        }
        id
    }

    fn report(&mut self) -> Value {
        self.run("carrez.report", json!({}))
    }
}

fn lot<'a>(out: &'a Value, id: &str) -> &'a Value {
    out["lots"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["lot_id"] == id)
        .expect("lot")
}

fn room<'a>(l: &'a Value, id: &str) -> &'a Value {
    l["rooms"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["room_id"] == id)
        .expect("pièce")
}

fn close(a: &Value, b: f64) -> bool {
    (a.as_f64().unwrap() - b).abs() < 1.0
}

#[test]
fn req01_regle_du_referentiel() {
    let mut t = T::new();
    let (r, _, _) = t.room(5000.0, 4000.0);
    t.lot("3", "dwelling", &[&r]);
    let out = t.report();
    assert_eq!(out["rule"]["id"], "fr.surface.carrez");
    // Règle FR pas encore vérifiée : signalée.
    assert_eq!(out["rule"]["verified"], false);
    assert!(out["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w["code"] == "rule_unverified" && w["rule_id"] == "fr.surface.carrez"));
}

#[test]
fn req02_req03_planchers_au_nu_interieur() {
    let mut t = T::new();
    let (r, _, wall) = t.room(5000.0, 4000.0);
    t.run(
        "door.place",
        json!({"wall_id": wall, "offset": 1000, "width": 830, "height": 2040, "kind": "swing"}),
    );
    let l = t.lot("3", "dwelling", &[&r]);
    let out = t.report();
    let lt = lot(&out, &l);
    // Murs, cloisons et embrasures sont hors du contour au nu intérieur : 20,00 m².
    assert!(close(&room(lt, &r)["area_mm2"], 20.0e6));
    assert_eq!(room(lt, &r)["included"], true);
    assert_eq!(lt["total_m2"], 20.0);
}

#[test]
fn req03_escalier_deduit() {
    let mut t = T::new();
    let (r, x, _) = t.room(5000.0, 4000.0);
    let level = t.l0.clone();
    t.run(
        "slab_opening.create",
        json!({"level_id": level, "usage": "stairs",
               "polygon": [[x, 0], [x + 1000.0, 0], [x + 1000.0, 2500.0], [x, 2500.0]]}),
    );
    let l = t.lot("3", "dwelling", &[&r]);
    let out = t.report();
    let rr = room(lot(&out, &l), &r).clone();
    assert!(close(&rr["area_mm2"], 17.5e6), "{rr}");
    assert_eq!(rr["deductions"][0]["reason_key"], "reason.stairs");
}

#[test]
fn req04_rampant_sous_le_seuil() {
    let mut t = T::new();
    let (r, x, _) = t.room(5000.0, 4000.0);
    // 1,00 m au bord bas, pente 0,4 : 1,80 m à 2 m du bord bas.
    t.run(
        "ceiling.set",
        json!({"room_id": r, "planes": [{"low_line": [[x, 0], [x + 5000.0, 0]], "low_height": 1000, "high_height": 2600, "high_line_offset": 4000}]}),
    );
    let l = t.lot("3", "dwelling", &[&r]);
    let out = t.report();
    let rr = room(lot(&out, &l), &r).clone();
    assert!(close(&rr["area_mm2"], 10.0e6), "{rr}");
    assert_eq!(rr["deductions"][0]["reason_key"], "reason.height_below_min");
    assert!(close(&rr["deductions"][0]["area_mm2"], 10.0e6));
}

#[test]
fn req05_cave_exclue() {
    let mut t = T::new();
    let (s, _, _) = t.room(5000.0, 4000.0);
    let (c, _, _) = t.room(2000.0, 3000.0);
    t.usage(&c, "cellar");
    let l = t.lot("3", "dwelling", &[&s, &c]);
    let out = t.report();
    let lt = lot(&out, &l);
    let cave = room(lt, &c);
    assert_eq!(cave["included"], false);
    assert_eq!(cave["reason_key"], "reason.carrez.excluded_use");
    assert_eq!(cave["area_mm2"], 0.0);
    assert_eq!(lt["total_m2"], 20.0);
}

#[test]
fn req06_petit_lot_exclu() {
    let mut t = T::new();
    let (r, _, _) = t.room(2500.0, 3000.0);
    let l = t.lot("7", "dwelling", &[&r]);
    let out = t.report();
    let lt = lot(&out, &l);
    assert_eq!(lt["reason_key"], "reason.carrez.small_lot");
    assert!(close(&lt["measured_mm2"], 7.5e6));
    assert_eq!(lt["total_mm2"], 0.0);
    assert_eq!(lt["total_m2"], 0.0);
}

#[test]
fn req07_justification_par_piece() {
    let mut t = T::new();
    let (s, _, _) = t.room(5000.0, 4000.0);
    let (c, _, _) = t.room(2000.0, 3000.0);
    t.usage(&c, "garage");
    let l = t.lot("3", "dwelling", &[&s, &c]);
    let out = t.report();
    let rooms = lot(&out, &l)["rooms"].as_array().unwrap().clone();
    assert_eq!(rooms.len(), 2);
    for r in &rooms {
        assert!(r["included"].is_boolean());
        assert!(r["floor_mm2"].as_f64().unwrap() > 0.0);
        assert!(r["level_name"].is_string());
        assert_eq!(r.get("reason_key").is_some(), r["included"] == false, "{r}");
    }
}

#[test]
fn req08_total_a_deux_decimales() {
    let mut t = T::new();
    let (r, _, _) = t.room(3333.0, 3000.0);
    let l = t.lot("3", "dwelling", &[&r]);
    let out = t.report();
    let lt = lot(&out, &l);
    assert!(close(&lt["total_mm2"], 9.999e6));
    assert_eq!(lt["total_m2"], 10.0);
    assert_eq!(room(lt, &r)["area_m2"], 10.0);
}

#[test]
fn req12_lot_non_concerne() {
    let mut t = T::new();
    let (r, _, _) = t.room(2500.0, 5000.0);
    let l = t.lot("P1", "parking", &[&r]);
    let out = t.report();
    let lt = lot(&out, &l);
    assert_eq!(lt["concerned"], false);
    assert_eq!(lt["reason_key"], "reason.carrez.not_concerned");
    assert!(lt["rooms"].as_array().unwrap().is_empty());
    // Filtre par lot et lot inconnu.
    let one = t.run("carrez.report", json!({"lot_ids": [l]}));
    assert_eq!(one["lots"].as_array().unwrap().len(), 1);
    let e = t
        .exec(
            "carrez.report",
            json!({"lot_ids": ["01900000-0000-7000-8000-0000000000ff"]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "lot_not_found");
}

#[test]
fn sans_regle_pour_le_pays() {
    let mut t = T::new();
    t.ws.docs
        .get_mut(&t.doc)
        .unwrap()
        .project
        .locale
        .jurisdiction = "CH".into();
    let e = t.exec("carrez.report", json!({})).unwrap_err();
    assert_eq!(e.code, "rule_missing_for_country");
}
