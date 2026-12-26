//! Tests de la story S19.1 : équipements de chauffage et de ventilation (tableau
//! « Vérification »).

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
    /// Mur du bas (tracé de gauche à droite, face intérieure en y = 0).
    bottom: String,
    /// Cloison de 100 en x = 3000 (faces 2950 et 3050), tracée vers le haut.
    partition: String,
    /// Salle de bains, à droite de la cloison.
    kitchen: String,
    living: String,
}

impl T {
    /// Rectangle intérieur 5000 × 4000 (murs de 200), coupé en x = 3000 par une cloison :
    /// séjour à gauche, cuisine à droite.
    fn new() -> Self {
        Self::with_country("FR")
    }
    fn with_country(country: &str) -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg
            .execute(
                "project.new",
                json!({"name": "Maison", "country": country}),
                &mut ws,
            )
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let l0 = ws.docs[&doc].project.levels[0].id.to_string();
        let mut t = Self {
            reg,
            ws,
            doc,
            l0: l0.clone(),
            bottom: String::new(),
            partition: String::new(),
            kitchen: String::new(),
            living: String::new(),
        };
        let walls = t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[-100, -100], [5100, -100], [5100, 4100], [-100, 4100]], "closed": true, "thickness": 200}),
        );
        t.bottom = walls["wall_ids"][0].as_str().unwrap().to_owned();
        let p = t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[3000, -100], [3000, 4100]], "thickness": 100}),
        );
        t.partition = p["wall_ids"][0].as_str().unwrap().to_owned();
        let rooms = t.run("room.list", json!({}))["rooms"]
            .as_array()
            .unwrap()
            .clone();
        assert_eq!(rooms.len(), 2);
        for r in rooms {
            let x = r["polygon"][0][0][0].as_f64().unwrap();
            let id = r["room_id"].as_str().unwrap().to_owned();
            if x > 3000.0 {
                t.kitchen = id;
            } else {
                t.living = id;
            }
        }
        let k = t.kitchen.clone();
        t.run("room.update", json!({"room_id": k, "usage": "bathroom"}));
        t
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
    fn equipment(&mut self) -> Vec<Value> {
        self.run("hvac.list", json!({}))["equipment"]
            .as_array()
            .unwrap()
            .clone()
    }
    fn item(&mut self, id: &Value) -> Value {
        self.equipment()
            .into_iter()
            .find(|e| e["equipment_id"] == *id)
            .unwrap()
    }
}

fn close(v: &Value, x: f64, y: f64) -> bool {
    (v[0].as_f64().unwrap() - x).abs() < 1e-6 && (v[1].as_f64().unwrap() - y).abs() < 1e-6
}

/// REQ-01 : radiateur sur le mur du bas → posé contre la face, tourné vers la pièce ; au sol et
/// au plafond aussi.
#[test]
fn req01_pose_mur_sol_plafond() {
    let mut t = T::new();
    let wall = t.bottom.clone();
    let out = t.run(
        "hvac.place",
        json!({"type": "radiator", "host": {"wall_id": wall}, "position": [1500, 300]}),
    );
    assert_eq!(out["mount"], "wall");
    assert_eq!(out["wall_id"], json!(t.bottom));
    assert!(close(&out["point"], 1500.0, 0.0), "{out}");
    assert_eq!(out["elevation"], 150.0);
    let e = t.item(&out["equipment_id"]);
    assert_eq!(e["type"], "radiator");
    assert_eq!(e["rotation_deg"], 0.0);
    assert_eq!(e["size"], json!([800.0, 100.0, 600.0]));

    let l0 = t.l0.clone();
    let floor = t.run(
        "hvac.place",
        json!({"type": "water_tank", "host": {"level_id": l0}, "position": [4000, 3000]}),
    );
    assert_eq!(floor["mount"], "floor");
    assert_eq!(floor["elevation"], 0.0);
    let ceiling = t.run(
        "hvac.place",
        json!({"type": "extract_vent", "host": {"level_id": l0}, "position": [4000, 2000]}),
    );
    assert_eq!(ceiling["mount"], "ceiling");
    // Sous le plafond (hauteur sous plafond du niveau, moins la hauteur de la bouche).
    let h = ceiling["elevation"].as_f64().unwrap();
    assert!(h > 2000.0, "{h}");
    // Au mur le plus proche, sans mur imposé.
    let near = t.run(
        "hvac.place",
        json!({"type": "air_inlet", "host": {"level_id": l0, "surface": "wall"}, "position": [1000, 3800]}),
    );
    assert!(close(&near["point"], 1000.0, 4000.0), "{near}");
    assert_eq!(near["elevation"], 2050.0);
}

/// REQ-02 : 9 types (la story en annonce 8, mais en nomme 9 : PAC intérieure et extérieure).
#[test]
fn req02_types() {
    let mut t = T::new();
    let types = t.run("hvac.list", json!({}))["types"]
        .as_array()
        .unwrap()
        .clone();
    let names: Vec<&str> = types.iter().map(|x| x["type"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        [
            "radiator",
            "underfloor_heating",
            "heat_pump_indoor",
            "heat_pump_outdoor",
            "boiler",
            "water_tank",
            "ventilation_unit",
            "extract_vent",
            "air_inlet"
        ]
    );
    // Chaque type se pose sur son premier support.
    let l0 = t.l0.clone();
    for x in &types {
        let kind = x["type"].as_str().unwrap();
        let mount = x["mounts"][0].clone();
        let mut input = json!({"type": kind, "host": {"level_id": l0, "surface": mount}, "position": [1000, 1000]});
        if kind == "underfloor_heating" {
            input["zone"] = json!([[0, 0], [2000, 0], [2000, 2000], [0, 2000]]);
        }
        t.run("hvac.place", input);
    }
    assert_eq!(t.equipment().len(), 9);
    // Type inconnu refusé.
    let e = t
        .exec(
            "hvac.place",
            json!({"type": "fireplace", "host": {"level_id": l0}, "position": [0, 0]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

/// REQ-03 : radiateur 1500 W → puissance enregistrée ; débit et volume selon le type ; une
/// caractéristique que le type n'a pas est refusée.
#[test]
fn req03_caracteristiques() {
    let mut t = T::new();
    let wall = t.bottom.clone();
    let l0 = t.l0.clone();
    let r = t.run(
        "hvac.place",
        json!({"type": "radiator", "host": {"wall_id": wall}, "position": [1000, 0], "props": {"power_w": 1500}}),
    );
    assert_eq!(t.item(&r["equipment_id"])["power_w"], 1500.0);
    let v = t.run(
        "hvac.place",
        json!({"type": "ventilation_unit", "host": {"level_id": l0}, "position": [4000, 1000], "props": {"airflow_m3h": 135}}),
    );
    assert_eq!(t.item(&v["equipment_id"])["airflow_m3h"], 135.0);
    let b = t.run(
        "hvac.place",
        json!({"type": "water_tank", "host": {"level_id": l0}, "position": [4000, 3000], "props": {"volume_l": 200}}),
    );
    assert_eq!(t.item(&b["equipment_id"])["volume_l"], 200.0);
    let e = t
        .exec(
            "hvac.place",
            json!({"type": "radiator", "host": {"level_id": l0}, "position": [500, 500], "props": {"volume_l": 50}}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    assert_eq!(e.path, "/props/volume_l");
    // Mise à jour : la puissance change, le reste demeure.
    let id = r["equipment_id"].clone();
    t.run(
        "hvac.update",
        json!({"equipment_id": id, "props": {"power_w": 2000}}),
    );
    let x = t.item(&id);
    assert_eq!(x["power_w"], 2000.0);
    assert!(close(&x["point"], 1000.0, 0.0));
}

/// REQ-05 : bouche dans la salle de bains → `room_id` = salle de bains ; radiateur mural du
/// séjour → séjour ; plancher chauffant → pièce de sa zone.
#[test]
fn req05_piece() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    let v = t.run(
        "hvac.place",
        json!({"type": "extract_vent", "host": {"level_id": l0}, "position": [4000, 2000]}),
    );
    assert_eq!(v["room_id"], json!(t.kitchen));
    let wall = t.bottom.clone();
    let r = t.run(
        "hvac.place",
        json!({"type": "radiator", "host": {"wall_id": wall}, "position": [1000, 0]}),
    );
    assert_eq!(r["room_id"], json!(t.living));
    let z = t.run(
        "hvac.place",
        json!({"type": "underfloor_heating", "host": {"level_id": l0}, "zone": [[100, 100], [2900, 100], [2900, 3900], [100, 3900]], "props": {"power_w": 1200}}),
    );
    assert_eq!(z["room_id"], json!(t.living));
    let living = t.living.clone();
    let listed = t.run("hvac.list", json!({"room_id": living}))["equipment"]
        .as_array()
        .unwrap()
        .len();
    assert_eq!(listed, 2);
    let bath = t.run("hvac.list", json!({"type": "extract_vent"}))["equipment"]
        .as_array()
        .unwrap()
        .len();
    assert_eq!(bath, 1);
}

/// REQ-06 : `takeoff.compute` → une ligne `hvac` par équipement (par type), le plancher
/// chauffant en m².
#[test]
fn req06_metres() {
    let mut t = T::new();
    let wall = t.bottom.clone();
    let l0 = t.l0.clone();
    for x in [500, 1500] {
        t.run(
            "hvac.place",
            json!({"type": "radiator", "host": {"wall_id": wall.clone()}, "position": [x, 0]}),
        );
    }
    t.run(
        "hvac.place",
        json!({"type": "extract_vent", "host": {"level_id": l0.clone()}, "position": [4000, 2000]}),
    );
    t.run(
        "hvac.place",
        json!({"type": "underfloor_heating", "host": {"level_id": l0}, "zone": [[0, 0], [2000, 0], [2000, 1500], [0, 1500]]}),
    );
    let lines = t.run("takeoff.compute", json!({}))["lines"]
        .as_array()
        .unwrap()
        .clone();
    let hvac: Vec<&Value> = lines.iter().filter(|l| l["category"] == "hvac").collect();
    assert_eq!(hvac.len(), 3);
    assert!(hvac
        .iter()
        .all(|l| l["trade"] == "hvac" && l["unit"] == "u"));
    assert_eq!(hvac.iter().filter(|l| l["kind"] == "radiator").count(), 2);
    let floor: Vec<&Value> = lines
        .iter()
        .filter(|l| l["category"] == "underfloor_heating")
        .collect();
    assert_eq!(floor.len(), 1);
    assert_eq!(floor[0]["quantity"], 3.0);
    assert_eq!(floor[0]["unit"], "m2");
}

/// REQ-07 : entrée d'air au sol → `invalid_host` ; plancher chauffant au mur aussi.
#[test]
fn req07_hote_invalide() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    let e = t
        .exec(
            "hvac.place",
            json!({"type": "air_inlet", "host": {"level_id": l0, "surface": "floor"}, "position": [1000, 1000]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_host");
    assert_eq!(e.params["type"], "air_inlet");
    assert_eq!(e.params["host"], "floor");
    // Sans surface : le premier support du type (le mur) ; au plafond : refusé.
    let e = t
        .exec(
            "hvac.place",
            json!({"type": "air_inlet", "host": {"level_id": l0, "surface": "ceiling"}, "position": [1000, 1000]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_host");
    let wall = t.bottom.clone();
    let e = t
        .exec(
            "hvac.place",
            json!({"type": "underfloor_heating", "host": {"wall_id": wall}, "zone": [[0, 0], [1000, 0], [1000, 1000]]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_host");
    assert!(t.equipment().is_empty());
}

/// Annulation : pose, modification, suppression ; le radiateur suit son mur qui bouge.
#[test]
fn annulation_et_suivi_du_mur() {
    let mut t = T::new();
    let wall = t.partition.clone();
    let r = t.run(
        "hvac.place",
        json!({"type": "radiator", "host": {"wall_id": wall.clone()}, "position": [3200, 2000]}),
    );
    let id = r["equipment_id"].clone();
    assert!(close(&r["point"], 3050.0, 2000.0), "{r}");
    t.run(
        "hvac.update",
        json!({"equipment_id": id.clone(), "position": [3200, 1000]}),
    );
    assert!(close(&t.item(&id)["point"], 3050.0, 1000.0));
    t.run("history.undo", json!({}));
    assert!(close(&t.item(&id)["point"], 3050.0, 2000.0));
    // La cloison glisse de 200 vers la droite : le radiateur la suit.
    t.run(
        "wall.update",
        json!({"wall_id": wall, "start": [3200, -100], "end": [3200, 4100]}),
    );
    assert!(close(&t.item(&id)["point"], 3250.0, 2000.0));
    t.run("history.undo", json!({}));
    assert!(close(&t.item(&id)["point"], 3050.0, 2000.0));
    t.run("hvac.delete", json!({"equipment_id": id.clone()}));
    assert!(t.equipment().is_empty());
    t.run("history.undo", json!({}));
    assert_eq!(t.equipment().len(), 1);
    t.run("history.undo", json!({}));
    assert!(t.equipment().is_empty());
    let e = t
        .exec("hvac.delete", json!({"equipment_id": id}))
        .unwrap_err();
    assert_eq!(e.code, "equipment_not_found");
}

/// Un équipement mural suit les éditions de mur : coupure, déplacement avec ou sans son mur,
/// suppression ; chaque étape s'annule.
#[test]
fn editions_et_equipements() {
    let mut t = T::new();
    let (bottom, l0) = (t.bottom.clone(), t.l0.clone());
    let rad = t.run(
        "hvac.place",
        json!({"type": "radiator", "host": {"wall_id": bottom}, "position": [4000, 0]}),
    )["equipment_id"]
        .clone();
    let zone = t.run(
        "hvac.place",
        json!({"type": "underfloor_heating", "host": {"level_id": l0}, "zone": [[100, 100], [1100, 100], [1100, 2100], [100, 2100]]}),
    )["equipment_id"]
        .clone();
    let start = t.equipment();

    // Mur coupé avant le radiateur : il passe sur le nouveau morceau, sans bouger.
    t.run("wall.split", json!({"wall_id": bottom, "at": 2100}));
    let r = t.item(&rad);
    assert_ne!(r["wall_id"], json!(bottom));
    assert!(close(&r["point"], 4000.0, 0.0), "{r}");
    t.run("history.undo", json!({}));
    assert_eq!(t.equipment(), start);

    // Glissement le long du mur : toujours accroché.
    let out = t.run("edit.move", json!({"ids": [rad], "vector": [-500, 0]}));
    assert_eq!(out["detached"], json!([]));
    let r = t.item(&rad);
    assert_eq!(r["wall_id"], json!(bottom));
    assert!(close(&r["point"], 3500.0, 0.0), "{r}");
    t.run("history.undo", json!({}));
    assert_eq!(t.equipment(), start);

    // Tiré hors du mur : décroché, orientation gardée ; la zone suit son contour.
    let out = t.run(
        "edit.move",
        json!({"ids": [rad, zone], "vector": [0, 1000]}),
    );
    assert_eq!(out["detached"], json!([rad]));
    let r = t.item(&rad);
    assert!(r.get("wall_id").is_none(), "{r}");
    assert!(close(&r["point"], 4000.0, 1000.0), "{r}");
    let z = t.item(&zone);
    assert!(close(&z["zone"][0], 100.0, 1100.0), "{z}");
    t.run("history.undo", json!({}));
    assert_eq!(t.equipment(), start);

    // Quart de tour d'une zone : largeur et profondeur s'échangent.
    t.run(
        "edit.rotate",
        json!({"ids": [zone], "center": [100, 100], "angle_deg": 90}),
    );
    let z = t.item(&zone);
    assert!(
        (z["size"][0].as_f64().unwrap() - 2000.0).abs() < 1e-6,
        "{z}"
    );
    assert!(
        (z["size"][1].as_f64().unwrap() - 1000.0).abs() < 1e-6,
        "{z}"
    );
    t.run("history.undo", json!({}));

    t.run("edit.delete", json!({"ids": [rad, zone]}));
    assert!(t.equipment().is_empty());
    t.run("history.undo", json!({}));
    assert_eq!(t.equipment(), start);
}

/// Décrit, rangé dans l'arborescence et nommé dans le descriptif de la pièce.
#[test]
fn decrit_et_range() {
    let mut t = T::new();
    let (bottom, kitchen) = (t.bottom.clone(), t.kitchen.clone());
    let id = t.run(
        "hvac.place",
        json!({"type": "radiator", "host": {"wall_id": bottom}, "position": [4000, 0], "props": {"power_w": 1500}}),
    )["equipment_id"]
        .clone();
    let d = t.run("project.describe", json!({"categories": ["hvac"]}));
    let text = d.to_string();
    assert!(text.contains(id.as_str().unwrap()), "{text}");
    assert!(text.contains(&kitchen), "{text}");
    let tree = t.run("project.tree", json!({"group_by": "category"}));
    let branch = tree["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == "hvac")
        .expect("branche Chauffage et ventilation");
    assert!(branch.get("trade").is_none());
    assert_eq!(branch["children"][0]["label"], "Chauffage");
    assert_eq!(branch["children"][0]["children"][0]["object_id"], id);
}
