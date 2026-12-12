//! Tests de la story S05.5 : lots (tableau « Vérification », REQ-01 à REQ-09 et REQ-11 ;
//! REQ-10 est un test de rendu, dans `plancraft-render/tests/lot_view.rs`).
//!
//! Projet en France, murs de 200 mm ; les cotes des pièces sont au nu intérieur.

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

const M2: f64 = 1_000_000.0;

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
                json!({"name": "Immeuble", "country": "FR"}),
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

    fn level(&mut self, name: &str) -> String {
        self.run(
            "level.create",
            json!({"name": name, "kind": "storey", "storey_height": 2700, "floor_thickness": 200}),
        )["level_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    /// Pièce de `w` × `h` au nu intérieur, coin intérieur en `(x, y)`, sur le niveau `level`.
    fn room(&mut self, level: &str, x: f64, y: f64, w: f64, h: f64) -> String {
        let (a, b, c, d) = (x - 100.0, y - 100.0, x + w + 100.0, y + h + 100.0);
        self.run(
            "wall.create",
            json!({"level_id": level, "points": [[a, b], [c, b], [c, d], [a, d]], "closed": true, "thickness": 200}),
        );
        let rooms = self.run("room.list", json!({"level_id": level}))["rooms"].clone();
        rooms
            .as_array()
            .unwrap()
            .iter()
            .find(|r| {
                let ring = r["polygon"][0].as_array().unwrap();
                let xs: Vec<f64> = ring.iter().map(|p| p[0].as_f64().unwrap()).collect();
                let ys: Vec<f64> = ring.iter().map(|p| p[1].as_f64().unwrap()).collect();
                let cx = x + w / 2.0;
                let cy = y + h / 2.0;
                xs.iter().cloned().fold(f64::MAX, f64::min) < cx
                    && cx < xs.iter().cloned().fold(f64::MIN, f64::max)
                    && ys.iter().cloned().fold(f64::MAX, f64::min) < cy
                    && cy < ys.iter().cloned().fold(f64::MIN, f64::max)
            })
            .expect("pièce")["room_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn lot(&mut self, number: &str, kind: &str) -> String {
        self.run("lot.create", json!({"number": number, "kind": kind}))["lot_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn assign(&mut self, lot: &str, rooms: &[&str]) -> Value {
        self.run(
            "lot.assign_rooms",
            json!({"lot_id": lot, "room_ids": rooms}),
        )
    }

    fn report(&mut self) -> Value {
        self.run("lot.report", json!({}))
    }

    /// Pièces du lot `lot` dans le rapport, tous niveaux.
    fn lot_rooms(&mut self, lot: &str) -> Vec<String> {
        let r = self.report();
        let l = r["lots"]
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["lot_id"] == lot)
            .unwrap()
            .clone();
        l["levels"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|lv| lv["rooms"].as_array().unwrap().clone())
            .map(|r| r["room_id"].as_str().unwrap().to_owned())
            .collect()
    }

    fn unassigned(&mut self) -> Vec<String> {
        self.report()["unassigned_rooms"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["room_id"].as_str().unwrap().to_owned())
            .collect()
    }

    fn room_lot(&self, room: &str) -> Option<String> {
        self.ws.docs[&self.doc]
            .project
            .levels
            .iter()
            .flat_map(|l| &l.rooms)
            .find(|r| r.id.to_string() == room)
            .and_then(|r| r.lot_id.map(|id| id.to_string()))
    }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1.0
}

#[test]
fn req01_creation_numero_nom_nature() {
    let mut t = T::new();
    let id = t.run(
        "lot.create",
        json!({"number": " 3 ", "name": "Appartement du 1er", "kind": "dwelling"}),
    )["lot_id"]
        .clone();
    let p = &t.ws.docs[&t.doc].project;
    assert_eq!(p.lots.len(), 1);
    let lot = &p.lots[0];
    assert_eq!(lot.id.to_string(), id.as_str().unwrap());
    assert_eq!(lot.number, "3");
    assert_eq!(lot.name.as_deref(), Some("Appartement du 1er"));
    assert_eq!(lot.kind, plancraft_model::LotKind::Dwelling);
    // Annulation : plus de lot ; rétablissement : le même lot.
    t.run("history.undo", json!({}));
    assert!(t.ws.docs[&t.doc].project.lots.is_empty());
    t.run("history.redo", json!({}));
    assert_eq!(t.ws.docs[&t.doc].project.lots[0].id.to_string(), id);
    // Numéro vide refusé.
    let e = t
        .exec("lot.create", json!({"number": "  ", "kind": "cellar"}))
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

#[test]
fn req02_toutes_les_natures() {
    let mut t = T::new();
    let kinds = [
        "dwelling",
        "professional",
        "cellar",
        "garage",
        "parking",
        "annex",
        "common_part",
    ];
    assert_eq!(kinds.len(), plancraft_model::LotKind::ALL.len());
    for (i, k) in kinds.iter().enumerate() {
        t.lot(&format!("{}", i + 1), k);
    }
    let r = t.report();
    let got: Vec<&str> = r["lots"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["kind"].as_str().unwrap())
        .collect();
    assert_eq!(got, kinds);
    // Libellés traduits en français et en anglais.
    for k in plancraft_model::LotKind::ALL {
        let key = format!("lot-kind-{}", k.as_str().replace('_', "-"));
        assert!(i18n::has_key("fr", &key), "{key}");
        assert!(i18n::has_key("en", &key), "{key}");
    }
    let e = t
        .exec("lot.create", json!({"number": "99", "kind": "castle"}))
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

#[test]
fn req03_req04_affectation_et_unicite() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    let rooms: Vec<String> = (0..4)
        .map(|i| t.room(&l0, i as f64 * 6000.0, 0.0, 5000.0, 4000.0))
        .collect();
    let refs: Vec<&str> = rooms.iter().map(String::as_str).collect();
    let lot3 = t.lot("3", "dwelling");
    let lot4 = t.lot("4", "dwelling");
    let out = t.assign(&lot3, &refs);
    assert_eq!(out["assigned"].as_array().unwrap().len(), 4);
    assert_eq!(out["moved_from"], json!([]));
    assert_eq!(t.lot_rooms(&lot3).len(), 4);
    // REQ-04 : une pièce passe au lot 4, elle quitte le lot 3.
    let out = t.assign(&lot4, &[&rooms[0]]);
    assert_eq!(out["moved_from"], json!([lot3]));
    assert_eq!(t.lot_rooms(&lot3).len(), 3);
    assert_eq!(t.lot_rooms(&lot4), vec![rooms[0].clone()]);
    // Annulation : la pièce revient au lot 3.
    t.run("history.undo", json!({}));
    assert_eq!(t.room_lot(&rooms[0]), Some(lot3.clone()));
    assert_eq!(t.lot_rooms(&lot3).len(), 4);
    // Pièce inconnue : rien n'est rattaché.
    let ghost = "01890000-0000-7000-8000-000000000000";
    let e = t
        .exec(
            "lot.assign_rooms",
            json!({"lot_id": lot4, "room_ids": [rooms[1], ghost]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "room_not_found");
    assert_eq!(e.path, "/room_ids/1");
    assert_eq!(t.room_lot(&rooms[1]), Some(lot3.clone()));
    let e = t
        .exec(
            "lot.assign_rooms",
            json!({"lot_id": ghost, "room_ids": [rooms[1]]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "lot_not_found");
}

#[test]
fn req05_lot_sur_plusieurs_niveaux() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    let l1 = t.level("R+1");
    let bas = t.room(&l0, 0.0, 0.0, 5000.0, 4000.0);
    let haut = t.room(&l1, 0.0, 0.0, 5000.0, 3000.0);
    let duplex = t.lot("1", "dwelling");
    t.assign(&duplex, &[&bas, &haut]);
    let r = t.report();
    let levels = r["lots"][0]["levels"].as_array().unwrap();
    assert_eq!(levels.len(), 2);
    assert_eq!(levels[0]["level_id"], l0);
    assert_eq!(levels[1]["level_id"], l1);
    assert!(close(levels[0]["floor_mm2"].as_f64().unwrap(), 20.0 * M2));
    assert!(close(levels[1]["floor_mm2"].as_f64().unwrap(), 15.0 * M2));
    assert!(close(
        r["lots"][0]["floor_mm2"].as_f64().unwrap(),
        35.0 * M2
    ));
}

#[test]
fn req06_numero_unique() {
    let mut t = T::new();
    let a = t.lot("3", "dwelling");
    let e = t
        .exec("lot.create", json!({"number": "3", "kind": "cellar"}))
        .unwrap_err();
    assert_eq!(e.code, "lot_number_taken");
    assert_eq!(e.message_key, "error-lot-number-taken");
    assert!(i18n::has_key("fr", &e.message_key));
    assert!(i18n::has_key("en", &e.message_key));
    assert_eq!(t.ws.docs[&t.doc].project.lots.len(), 1);
    // lot.update refuse aussi un numéro pris, accepte le sien.
    let b = t.lot("4", "cellar");
    let e = t
        .exec("lot.update", json!({"lot_id": b, "number": "3"}))
        .unwrap_err();
    assert_eq!(e.code, "lot_number_taken");
    t.run("lot.update", json!({"lot_id": a, "number": "3"}));
}

#[test]
fn lot_update_et_annulation() {
    let mut t = T::new();
    let a = t.lot("3", "dwelling");
    t.run(
        "lot.update",
        json!({"lot_id": a, "number": "3bis", "name": "Studio", "kind": "professional", "color": "#123456"}),
    );
    let lot = t.ws.docs[&t.doc].project.lots[0].clone();
    assert_eq!(
        (
            lot.number.as_str(),
            lot.name.as_deref(),
            lot.kind,
            lot.color.as_deref()
        ),
        (
            "3bis",
            Some("Studio"),
            plancraft_model::LotKind::Professional,
            Some("#123456")
        )
    );
    assert_eq!(t.report()["lots"][0]["color"], "#123456");
    t.run("history.undo", json!({}));
    let lot = &t.ws.docs[&t.doc].project.lots[0];
    assert_eq!((lot.number.as_str(), lot.name.as_deref()), ("3", None));
    let e = t
        .exec("lot.update", json!({"lot_id": a, "color": "rouge"}))
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    let e = t
        .exec(
            "lot.update",
            json!({"lot_id": "01890000-0000-7000-8000-000000000000", "name": "x"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "lot_not_found");
}

#[test]
fn req07_req08_rapport_par_lot_et_pieces_sans_lot() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    let sejour = t.room(&l0, 0.0, 0.0, 5000.0, 4000.0);
    let chambre = t.room(&l0, 6000.0, 0.0, 3000.0, 4000.0);
    let cave = t.room(&l0, 10000.0, 0.0, 2000.0, 2000.0);
    t.run("room.update", json!({"room_id": cave, "usage": "cellar"}));
    let libre = t.room(&l0, 13000.0, 0.0, 2000.0, 2000.0);
    let appart = t.lot("1", "dwelling");
    let lot_cave = t.lot("2", "cellar");
    t.assign(&appart, &[&sejour, &chambre]);
    t.assign(&lot_cave, &[&cave]);
    let r = t.report();
    let a = &r["lots"][0];
    assert_eq!(a["number"], "1");
    assert_eq!(a["kind"], "dwelling");
    let lv = &a["levels"][0];
    assert_eq!(lv["level_id"], l0);
    assert_eq!(lv["rooms"].as_array().unwrap().len(), 2);
    assert!(close(lv["floor_mm2"].as_f64().unwrap(), 32.0 * M2));
    assert!(close(lv["habitable_mm2"].as_f64().unwrap(), 32.0 * M2));
    // Mêmes surfaces que surface.report, pièce par pièce.
    let s = t.run("surface.report", json!({}));
    for room in lv["rooms"].as_array().unwrap() {
        let sr = s["levels"][0]["rooms"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["room_id"] == room["room_id"])
            .unwrap();
        assert_eq!(room["floor_mm2"], sr["floor_mm2"]);
        assert_eq!(room["habitable_mm2"], sr["habitable_mm2"]);
    }
    // Cave : surface au sol, habitable nulle (usage exclu).
    let c = &r["lots"][1]["levels"][0];
    assert!(close(c["floor_mm2"].as_f64().unwrap(), 4.0 * M2));
    assert!(close(c["habitable_mm2"].as_f64().unwrap(), 0.0));
    // REQ-08 : la pièce libre est listée sans lot.
    assert_eq!(t.unassigned(), vec![libre.clone()]);
    // Filtre par lot.
    let only = t.run("lot.report", json!({"lot_ids": [lot_cave]}));
    assert_eq!(only["lots"].as_array().unwrap().len(), 1);
    // Le rapport ne change ni les pièces ni leurs surfaces.
    let before = t.ws.docs[&t.doc].project.clone();
    t.report();
    assert_eq!(t.ws.docs[&t.doc].project, before);
}

#[test]
fn req09_suppression_laisse_les_pieces_sans_lot() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    let a = t.room(&l0, 0.0, 0.0, 5000.0, 4000.0);
    let b = t.room(&l0, 6000.0, 0.0, 5000.0, 4000.0);
    let lot = t.lot("3", "dwelling");
    t.assign(&lot, &[&a, &b]);
    t.run("lot.delete", json!({"lot_id": lot}));
    assert!(t.ws.docs[&t.doc].project.lots.is_empty());
    assert_eq!(t.room_lot(&a), None);
    let mut u = t.unassigned();
    u.sort();
    let mut want = vec![a.clone(), b.clone()];
    want.sort();
    assert_eq!(u, want);
    // Annulation : le lot et ses rattachements reviennent.
    t.run("history.undo", json!({}));
    assert_eq!(t.room_lot(&a), Some(lot.clone()));
    assert_eq!(t.room_lot(&b), Some(lot.clone()));
    let e = t.exec("lot.delete", json!({"lot_id": a})).unwrap_err();
    assert_eq!(e.code, "lot_not_found");
}

#[test]
fn req11_fusion_garde_le_rattachement_de_la_piece_conservee() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    let big = t.room(&l0, 0.0, 0.0, 5000.0, 4000.0);
    // Cloison de 72/48 axée à x = 2036,5 : 2000 à gauche, 2927 à droite.
    let p = t.run(
        "partition.create",
        json!({"level_id": l0, "points": [[2036.5, 0], [2036.5, 4000]]}),
    )["wall_ids"][0]
        .as_str()
        .unwrap()
        .to_owned();
    let rooms: Vec<String> = t.run("room.list", json!({}))["rooms"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["room_id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(rooms.len(), 2);
    let small = rooms.iter().find(|r| **r != big).unwrap().clone();
    let lot3 = t.lot("3", "dwelling");
    let lot4 = t.lot("4", "dwelling");
    t.assign(&lot3, &[&big]);
    t.assign(&lot4, &[&small]);
    // Fusion : la petite pièce disparaît avec son rattachement ; la grande reste au lot 3.
    t.run("wall.delete", json!({"wall_id": p}));
    let rooms = t.run("room.list", json!({}))["rooms"].clone();
    assert_eq!(rooms.as_array().unwrap().len(), 1);
    assert_eq!(rooms[0]["room_id"], big);
    assert_eq!(t.room_lot(&big), Some(lot3.clone()));
    assert_eq!(t.lot_rooms(&lot3), vec![big.clone()]);
    assert!(t.lot_rooms(&lot4).is_empty());
    assert!(t.unassigned().is_empty());
    // Annulation de la fusion : chaque pièce retrouve son lot.
    t.run("history.undo", json!({}));
    assert_eq!(t.room_lot(&small), Some(lot4.clone()));
    assert_eq!(t.room_lot(&big), Some(lot3));
}

/// Vérification de la story : immeuble de deux appartements avec caves, 4 lots ; le rapport
/// donne les surfaces par lot et aucune pièce sans lot.
#[test]
fn verification_immeuble_deux_appartements_avec_caves() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    let cellar = t.run(
        "level.create",
        json!({"name": "Sous-sol", "kind": "cellar", "elevation": -2500, "storey_height": 2300, "floor_thickness": 200}),
    )["level_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let l1 = t.level("R+1");
    let a1 = t.room(&l0, 0.0, 0.0, 8000.0, 6000.0);
    let a2 = t.room(&l1, 0.0, 0.0, 8000.0, 6000.0);
    let c1 = t.room(&cellar, 0.0, 0.0, 3000.0, 2000.0);
    let c2 = t.room(&cellar, 4000.0, 0.0, 3000.0, 2000.0);
    let lots = [
        (t.lot("1", "dwelling"), a1),
        (t.lot("2", "dwelling"), a2),
        (t.lot("3", "cellar"), c1),
        (t.lot("4", "cellar"), c2),
    ];
    for (lot, room) in &lots {
        t.assign(lot, &[room]);
    }
    let r = t.report();
    assert_eq!(r["lots"].as_array().unwrap().len(), 4);
    assert!(r["unassigned_rooms"].as_array().unwrap().is_empty());
    let floors: Vec<f64> = r["lots"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| (l["floor_mm2"].as_f64().unwrap() / M2).round())
        .collect();
    assert_eq!(floors, [48.0, 48.0, 6.0, 6.0]);
}
