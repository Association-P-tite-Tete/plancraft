//! S17.2 : polylignes de métré (surfaces et longueurs dessinées).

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
    level: String,
}

impl T {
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
        let level = ws.docs[&doc].project.levels[0].id.to_string();
        Self {
            reg,
            ws,
            doc,
            level,
        }
    }

    fn run(&mut self, name: &str, mut input: Value) -> Result<Value, CommandError> {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }

    fn ok(&mut self, name: &str, input: Value) -> Value {
        self.run(name, input)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
    }

    fn walls(&mut self, name: &str, points: Value, closed: bool) -> Vec<String> {
        let level = self.level.clone();
        let mut input = json!({"level_id": level, "points": points, "closed": closed,
                               "height": 2500});
        if name == "wall.create" {
            input["thickness"] = json!(200);
        }
        self.ok(name, input)["wall_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect()
    }

    /// Pièce intérieure de 4 × 5 m : axes 4,2 × 5,2 m, murs de 20 cm.
    fn room(&mut self) -> (Vec<String>, String) {
        let w = self.walls(
            "wall.create",
            json!([[0, 0], [4200, 0], [4200, 5200], [0, 5200]]),
            true,
        );
        let room = self.ws.docs[&self.doc].project.levels[0].rooms[0]
            .id
            .to_string();
        (w, room)
    }

    fn compute(&mut self, input: Value) -> Value {
        self.ok("takeoff.compute", input)
    }

    fn lines(&mut self, input: Value) -> Vec<Value> {
        self.compute(input)["lines"].as_array().unwrap().clone()
    }

    fn shape(&mut self, input: Value) -> Result<Value, CommandError> {
        let mut input = input;
        input["level_id"] = self.level.clone().into();
        self.run("takeoff.shape.create", input)
    }

    fn shapes(&self) -> usize {
        self.ws.docs[&self.doc].project.levels[0]
            .takeoff_shapes
            .len()
    }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.005
}

/// Rectangle de 3 × 2 m dans la pièce (axes 0..4200 × 0..5200).
fn ragreage() -> Value {
    json!({"points": [[500, 500], [3500, 500], [3500, 2500], [500, 2500]], "closed": true,
           "name": "Ragréage", "category": "floor_covering"})
}

/// Saignée de 4 m en deux segments, hauteur 1,2 m.
fn saignee() -> Value {
    json!({"points": [[500, 4000], [2500, 4000], [2500, 2000]], "closed": false,
           "name": "Saignée électrique", "category": "electrical_chase", "trade": "electrical",
           "height": 1200})
}

#[test]
fn req01_req03_req05_surface_nommee() {
    let mut t = T::new();
    let out = t.shape(ragreage()).unwrap();
    assert_eq!(out["unit"], "m2");
    assert!(close(out["quantity"].as_f64().unwrap(), 6.0));
    let p = &t.ws.docs[&t.doc].project;
    let sh = &p.levels[0].takeoff_shapes[0];
    assert!(sh.closed);
    assert_eq!(sh.name, "Ragréage");
    assert_eq!(sh.category, "floor_covering");
    assert_eq!(sh.id.to_string(), out["shape_id"].as_str().unwrap());
    // Un polygone fermé qui répète son premier point donne la même surface.
    let mut again = ragreage();
    again["points"]
        .as_array_mut()
        .unwrap()
        .push(json!([500, 500]));
    let out = t.shape(again).unwrap();
    assert!(close(out["quantity"].as_f64().unwrap(), 6.0));
}

#[test]
fn req02_req06_longueur_et_surface_verticale() {
    let mut t = T::new();
    let out = t.shape(saignee()).unwrap();
    assert_eq!(out["unit"], "ml");
    assert!(close(out["quantity"].as_f64().unwrap(), 4.0));
    assert!(close(out["vertical_area"].as_f64().unwrap(), 4.8));
    assert!(!t.ws.docs[&t.doc].project.levels[0].takeoff_shapes[0].closed);
    // Sans hauteur : pas de surface verticale.
    let mut flat = saignee();
    flat.as_object_mut().unwrap().remove("height");
    let out = t.shape(flat).unwrap();
    assert!(out.get("vertical_area").is_none());
    // Une surface n'a pas de hauteur.
    let mut bad = ragreage();
    bad["height"] = json!(1000);
    let e = t.shape(bad).unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

#[test]
fn req04_rattachement_piece_lot_phase() {
    let mut t = T::new();
    let (_, room) = t.room();
    let out = t.shape(ragreage()).unwrap();
    assert_eq!(out["room_id"], room.as_str());
    // Lot de la pièce par défaut, lot donné sinon ; phase donnée.
    let lot = t.ok("lot.create", json!({"number": "1", "kind": "dwelling"}))["lot_id"]
        .as_str()
        .unwrap()
        .to_owned();
    t.ok(
        "lot.assign_rooms",
        json!({"lot_id": lot, "room_ids": [room]}),
    );
    let lines = t.lines(json!({"categories": ["floor_covering"]}));
    let l = lines.iter().find(|l| l["label"] == "Ragréage").unwrap();
    assert_eq!(l["room_id"], room.as_str());
    assert_eq!(l["lot_id"], lot.as_str());
    let other = t.ok("lot.create", json!({"number": "2", "kind": "dwelling"}))["lot_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut s = saignee();
    s["lot_id"] = json!(other);
    s["phase"] = json!("new");
    t.shape(s).unwrap();
    let lines = t.lines(json!({"categories": ["electrical_chase"]}));
    assert_eq!(lines.len(), 2);
    for l in &lines {
        assert_eq!(l["lot_id"], other.as_str());
        assert_eq!(l["phase"], "new");
        assert_eq!(l["room_id"], room.as_str());
        assert_eq!(l["trade"], "electrical");
    }
    // Lot inconnu refusé.
    let mut s = saignee();
    s["lot_id"] = json!("01900000-0000-7000-8000-000000000000");
    assert_eq!(t.shape(s).unwrap_err().code, "lot_not_found");
    // Hors de toute pièce : pas de pièce.
    let mut far = ragreage();
    far["points"] = json!([[10000, 10000], [11000, 10000], [11000, 11000]]);
    assert!(t.shape(far).unwrap().get("room_id").is_none());
}

#[test]
fn req07_lignes_de_metre() {
    let mut t = T::new();
    t.room();
    let id = t.shape(ragreage()).unwrap()["shape_id"]
        .as_str()
        .unwrap()
        .to_owned();
    t.shape(saignee()).unwrap();
    let lines = t.lines(json!({}));
    let r = lines.iter().find(|l| l["label"] == "Ragréage").unwrap();
    assert_eq!(r["category"], "floor_covering");
    assert_eq!(r["unit"], "m2");
    assert!(close(r["quantity"].as_f64().unwrap(), 6.0));
    assert_eq!(r["object_ids"], json!([id]));
    // Lot de travaux de la règle de la catégorie quand la forme n'en donne pas.
    assert_eq!(r["trade"], "flooring");
    let s: Vec<&Value> = lines
        .iter()
        .filter(|l| l["label"] == "Saignée électrique")
        .collect();
    assert_eq!(s.len(), 2);
    assert!(s
        .iter()
        .any(|l| l["unit"] == "ml" && close(l["quantity"].as_f64().unwrap(), 4.0)));
    assert!(s
        .iter()
        .any(|l| l["unit"] == "m2" && close(l["quantity"].as_f64().unwrap(), 4.8)));
    // Totaux : la forme reste distincte du sol de la pièce.
    let totals = t.compute(json!({"categories": ["floor_covering"]}))["totals"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(totals.len(), 2);
    assert!(totals
        .iter()
        .any(|x| x["label"] == "Ragréage" && close(x["quantity"].as_f64().unwrap(), 6.0)));
    // Le cache suit la forme : modifiée, elle seule est recalculée.
    t.compute(json!({}));
    t.ok(
        "takeoff.shape.update",
        json!({"shape_id": id, "points": [[500, 500], [2500, 500], [2500, 2500], [500, 2500]]}),
    );
    let out = t.compute(json!({"categories": ["floor_covering"]}));
    assert_eq!(out["recomputed"], 1);
    let r = out["lines"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["label"] == "Ragréage")
        .unwrap()
        .clone();
    assert!(close(r["quantity"].as_f64().unwrap(), 4.0));
}

#[test]
fn req09_polygone_invalide() {
    let mut t = T::new();
    // Polygone en huit : ses côtés se croisent.
    let mut huit = ragreage();
    huit["points"] = json!([[0, 0], [2000, 2000], [2000, 0], [0, 2000]]);
    let e = t.shape(huit).unwrap_err();
    assert_eq!(e.code, "invalid_polygon");
    // Deux points fermés, points confondus : refusés.
    let mut two = ragreage();
    two["points"] = json!([[0, 0], [1000, 0]]);
    assert_eq!(t.shape(two).unwrap_err().code, "invalid_polygon");
    let mut nulle = saignee();
    nulle["points"] = json!([[0, 0], [0, 0]]);
    assert_eq!(t.shape(nulle).unwrap_err().code, "invalid_input");
    let mut sans_nom = ragreage();
    sans_nom["name"] = json!("  ");
    assert_eq!(t.shape(sans_nom).unwrap_err().code, "invalid_input");
    assert_eq!(t.shapes(), 0);
    // Une modification qui croise les côtés est refusée aussi, la forme reste intacte.
    let id = t.shape(ragreage()).unwrap()["shape_id"].clone();
    let e = t
        .run(
            "takeoff.shape.update",
            json!({"shape_id": id, "points": [[0, 0], [2000, 2000], [2000, 0], [0, 2000]]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_polygon");
    assert_eq!(
        t.ws.docs[&t.doc].project.levels[0].takeoff_shapes[0].points[1],
        [3500.0, 500.0]
    );
}

#[test]
fn modification_suppression_et_annulation() {
    let mut t = T::new();
    let id = t.shape(saignee()).unwrap()["shape_id"].clone();
    let before = t.ws.docs[&t.doc].project.clone();
    // Changement de nom, de hauteur, puis retrait de la hauteur.
    let out = t.ok(
        "takeoff.shape.update",
        json!({"shape_id": id, "name": "Tranchée", "height": 600}),
    );
    assert!(close(out["vertical_area"].as_f64().unwrap(), 2.4));
    let out = t.ok(
        "takeoff.shape.update",
        json!({"shape_id": id, "height": null}),
    );
    assert!(out.get("vertical_area").is_none());
    let sh = &t.ws.docs[&t.doc].project.levels[0].takeoff_shapes[0];
    assert_eq!(sh.name, "Tranchée");
    assert_eq!(sh.height, None);
    // Fermer la polyligne en fait une surface et oublie la hauteur.
    let out = t.ok(
        "takeoff.shape.update",
        json!({"shape_id": id, "height": 900}),
    );
    assert!(out.get("vertical_area").is_some());
    let out = t.ok(
        "takeoff.shape.update",
        json!({"shape_id": id, "closed": true}),
    );
    assert_eq!(out["unit"], "m2");
    assert!(close(out["quantity"].as_f64().unwrap(), 2.0));
    for _ in 0..4 {
        t.ok("history.undo", json!({}));
    }
    assert_eq!(t.ws.docs[&t.doc].project, before);
    // Suppression, annulée puis rétablie.
    t.ok("takeoff.shape.delete", json!({"shape_id": id}));
    assert_eq!(t.shapes(), 0);
    t.ok("history.undo", json!({}));
    assert_eq!(t.ws.docs[&t.doc].project, before);
    t.ok("history.redo", json!({}));
    assert_eq!(t.shapes(), 0);
    let e = t
        .run("takeoff.shape.delete", json!({"shape_id": id}))
        .unwrap_err();
    assert_eq!(e.code, "shape_not_found");
    let e = t
        .run("takeoff.shape.update", json!({"shape_id": id, "name": "x"}))
        .unwrap_err();
    assert_eq!(e.code, "shape_not_found");
    // Création annulée : plus de forme.
    t.shape(ragreage()).unwrap();
    t.ok("history.undo", json!({}));
    assert_eq!(t.shapes(), 0);
}

#[test]
fn niveau_supprime_puis_retabli_garde_ses_formes() {
    let mut t = T::new();
    let level = t.ok(
        "level.create",
        json!({"name": "R+1", "kind": "storey", "storey_height": 2700, "floor_thickness": 200}),
    )["level_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut s = ragreage();
    s["level_id"] = json!(level);
    t.run("takeoff.shape.create", s).unwrap();
    let before = t.ws.docs[&t.doc].project.clone();
    t.ok("level.delete", json!({"level_id": level}));
    t.ok("history.undo", json!({}));
    assert_eq!(t.ws.docs[&t.doc].project, before);
}

#[test]
fn texte_de_la_vue_metres() {
    let mut t = T::new();
    t.shape(ragreage()).unwrap();
    t.shape(saignee()).unwrap();
    let p = &t.ws.docs[&t.doc].project;
    let shapes = &p.levels[0].takeoff_shapes;
    assert_eq!(
        plancraft_commands::takeoff_shape::label(&shapes[0], "fr"),
        "Ragréage 6,00 m²"
    );
    assert_eq!(
        plancraft_commands::takeoff_shape::label(&shapes[1], "en"),
        "Saignée électrique 4.00 ml / 4.80 m²"
    );
}
