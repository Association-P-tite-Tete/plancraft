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
            input.as_object_mut().unwrap().remove("position");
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

/// Copié seul, un équipement mural se pose libre ; copié avec son mur, il suit la copie du
/// mur ; la zone d'un plancher chauffant se copie. Chaque copie s'annule.
#[test]
fn copie_d_equipements() {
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
    t.run(
        "edit.duplicate",
        json!({"ids": [rad, zone], "offset": [0, 1000]}),
    );
    let all = t.equipment();
    assert_eq!(all.len(), 4);
    let copy = |all: &[Value], kind: &str| {
        all.iter()
            .find(|e| e["type"] == kind && !start.contains(e))
            .cloned()
            .unwrap()
    };
    let r = copy(&all, "radiator");
    assert!(r.get("wall_id").is_none(), "{r}");
    assert!(close(&r["point"], 4000.0, 1000.0), "{r}");
    let z = copy(&all, "underfloor_heating");
    assert!(close(&z["zone"][0], 100.0, 1100.0), "{z}");
    t.run("history.undo", json!({}));
    assert_eq!(t.equipment(), start);

    t.run(
        "edit.duplicate",
        json!({"ids": [bottom, rad], "offset": [0, -6000]}),
    );
    let r = copy(&t.equipment(), "radiator");
    assert!(
        r["wall_id"].is_string() && r["wall_id"] != json!(bottom),
        "{r}"
    );
    assert!(close(&r["point"], 4000.0, -6000.0), "{r}");
    t.run("history.undo", json!({}));
    assert_eq!(t.equipment(), start);

    // Collé sur un niveau sans équipement : l'annulation le vide de nouveau.
    t.run("edit.copy", json!({"ids": [rad, zone]}));
    t.run("edit.delete", json!({"ids": [rad, zone]}));
    t.run("edit.paste", json!({"offset": [0, 0]}));
    assert_eq!(t.equipment().len(), 2);
    t.run("history.undo", json!({}));
    assert!(t.equipment().is_empty());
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
    assert_eq!(branch["trade"], "water");
    assert_eq!(branch["children"][0]["label"], "Chauffage");
    assert_eq!(branch["children"][0]["children"][0]["object_id"], id);
}

/// Relecture : un équipement décroché garde sa place quand on change ses caractéristiques ; il ne
/// se raccroche qu'à un hôte donné ; `null` efface une valeur.
#[test]
fn mise_a_jour_d_un_equipement_decroche() {
    let mut t = T::new();
    let (bottom, l0) = (t.bottom.clone(), t.l0.clone());
    let id = t.run(
        "hvac.place",
        json!({"type": "radiator", "host": {"wall_id": bottom}, "position": [1500, 0]}),
    )["equipment_id"]
        .clone();
    t.run("edit.move", json!({"ids": [id], "vector": [0, 1500]}));
    let free = t.item(&id);
    t.run(
        "hvac.update",
        json!({"equipment_id": id, "props": {"power_w": 999}}),
    );
    let r = t.item(&id);
    assert_eq!(r["power_w"], 999.0);
    for k in ["point", "rotation_deg", "elevation", "mount"] {
        assert_eq!(r[k], free[k], "{k}");
    }
    assert!(r.get("wall_id").is_none());
    // Position donnée : il y va, toujours libre, même sur un niveau sans mur.
    let l1 = t.run(
        "level.create",
        json!({"name": "Étage", "kind": "storey", "storey_height": 2700, "floor_thickness": 200}),
    )["level_id"]
        .clone();
    t.run(
        "edit.move",
        json!({"ids": [id], "vector": [0, 0], "level_id": l1}),
    );
    t.run(
        "hvac.update",
        json!({"equipment_id": id, "position": [2000, 2000], "props": {"power_w": null}}),
    );
    let r = t.item(&id);
    assert!(close(&r["point"], 2000.0, 2000.0), "{r}");
    assert_eq!(r["level_id"], l1);
    assert!(r.get("power_w").is_none() && r.get("wall_id").is_none());
    // Hôte donné : accroché.
    t.run(
        "hvac.update",
        json!({"equipment_id": id, "host": {"wall_id": bottom, "level_id": l0}}),
    );
    assert_eq!(t.item(&id)["wall_id"], json!(bottom));
}

/// REQ-05 : un plancher chauffant en L appartient à la pièce qu'il couvre, pas à celle de l'angle
/// où tombe son centre de gravité.
#[test]
fn req05_plancher_chauffant_en_l() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    t.run(
        "wall.create",
        json!({"level_id": l0, "points": [[-100, 1000], [2200, 1000], [2200, 4100]], "thickness": 100}),
    );
    let rooms = t.run("room.list", json!({}))["rooms"]
        .as_array()
        .unwrap()
        .len();
    assert_eq!(rooms, 3);
    let zone = json!([
        [100, 100],
        [2900, 100],
        [2900, 3900],
        [2300, 3900],
        [2300, 900],
        [100, 900]
    ]);
    let out = t.run(
        "hvac.place",
        json!({"type": "underfloor_heating", "host": {"level_id": l0}, "zone": zone}),
    );
    let at = |t: &mut T, p: [f64; 2]| {
        t.run(
            "hvac.place",
            json!({"type": "boiler", "host": {"level_id": l0}, "position": p}),
        )["room_id"]
            .clone()
    };
    assert_eq!(out["room_id"], at(&mut t, [1000.0, 500.0]));
    assert_ne!(out["room_id"], at(&mut t, [1000.0, 2000.0]));
}

/// Changement de niveau : seul, un équipement mural se décroche ; avec son mur, il reste accroché.
/// La symétrie déplace ou copie ; tout s'annule.
#[test]
fn autre_niveau_et_symetrie() {
    let mut t = T::new();
    let bottom = t.bottom.clone();
    let id = t.run(
        "hvac.place",
        json!({"type": "radiator", "host": {"wall_id": bottom}, "position": [1000, 0]}),
    )["equipment_id"]
        .clone();
    let l1 = t.run(
        "level.create",
        json!({"name": "Étage", "kind": "storey", "storey_height": 2700, "floor_thickness": 200}),
    )["level_id"]
        .clone();
    let start = t.equipment();
    let out = t.run(
        "edit.move",
        json!({"ids": [id], "vector": [0, 0], "level_id": l1}),
    );
    assert_eq!(out["detached"], json!([id]));
    let r = t.item(&id);
    assert_eq!(r["level_id"], l1);
    assert!(r.get("wall_id").is_none());
    t.run("history.undo", json!({}));
    assert_eq!(t.equipment(), start);

    let out = t.run(
        "edit.move",
        json!({"ids": [bottom, id], "vector": [0, 0], "level_id": l1}),
    );
    assert_eq!(out["detached"], json!([]));
    let r = t.item(&id);
    assert_eq!((&r["level_id"], &r["wall_id"]), (&l1, &json!(bottom)));
    t.run("history.undo", json!({}));
    assert_eq!(t.equipment(), start);

    let axis = json!([[2000, 0], [2000, 1000]]);
    t.run(
        "edit.mirror",
        json!({"ids": [id], "axis": axis, "copy": false}),
    );
    assert!(close(&t.item(&id)["point"], 3000.0, 0.0));
    t.run("history.undo", json!({}));
    t.run(
        "edit.mirror",
        json!({"ids": [id], "axis": axis, "copy": true}),
    );
    assert_eq!(t.equipment().len(), 2);
    t.run("history.undo", json!({}));
    assert_eq!(t.equipment(), start);
}

/// Calque : celui de la plomberie et du chauffage, changeable et verrouillable ; métier Eau dans
/// les filtres du plan.
#[test]
fn calque_et_metier() {
    use plancraft_commands::visibility::{masked, Trade};
    let mut t = T::new();
    let l0 = t.l0.clone();
    let id = t.run(
        "hvac.place",
        json!({"type": "boiler", "host": {"level_id": l0}, "position": [1000, 1000]}),
    )["equipment_id"]
        .clone();
    let pid: plancraft_model::ProjectId = serde_json::from_value(id.clone()).unwrap();
    let p = &t.ws.docs[&t.doc].project;
    assert!(masked(p, &[Trade::Water].into()).contains(&pid));
    assert!(!masked(p, &[Trade::Electricity].into()).contains(&pid));
    assert_eq!(Trade::of_rail("hvac"), Some(Trade::Water));
    let layer = t.run("layer.create", json!({"name": "Chauffage"}))["layer_id"].clone();
    t.run(
        "object.set_layer",
        json!({"object_ids": [id], "layer_id": layer}),
    );
    t.run("layer.update", json!({"layer_id": layer, "locked": true}));
    let e = t
        .exec("hvac.delete", json!({"equipment_id": id}))
        .unwrap_err();
    assert_eq!(e.code, "layer_locked");
}

/// Un équipement au plafond suit la hauteur du plafond ; l'annulation le remonte.
#[test]
fn plafond_abaisse() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    let id = t.run(
        "hvac.place",
        json!({"type": "extract_vent", "host": {"level_id": l0}, "position": [4000, 2000]}),
    )["equipment_id"]
        .clone();
    let z = t.item(&id)["elevation"].as_f64().unwrap();
    t.run(
        "level.update",
        json!({"level_id": l0, "storey_height": 2500}),
    );
    assert_eq!(t.item(&id)["elevation"], z - 200.0);
    t.run("history.undo", json!({}));
    assert_eq!(t.item(&id)["elevation"], z);
}

/// Saisies refusées plutôt qu'ignorées : dimensions démesurées, zone qui se recoupe, position ou
/// taille d'un plancher chauffant.
#[test]
fn saisies_refusees() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    let host = json!({"level_id": l0});
    let zone = json!([[0, 0], [1000, 0], [1000, 1000], [0, 1000]]);
    for (input, path) in [
        (
            json!({"type": "boiler", "position": [1e11, 0]}),
            "/position",
        ),
        (
            json!({"type": "boiler", "position": [0, 0], "size": [1e6, 100, 100]}),
            "/size",
        ),
        (
            json!({"type": "underfloor_heating", "zone": [[0, 0], [1000, 1000], [1000, 0], [0, 1500]]}),
            "/zone",
        ),
        (
            json!({"type": "underfloor_heating", "zone": zone, "position": [0, 0]}),
            "/position",
        ),
        (
            json!({"type": "underfloor_heating", "zone": zone, "size": [1, 1, 1]}),
            "/size",
        ),
    ] {
        let mut input = input;
        input["host"] = host.clone();
        let e = t.exec("hvac.place", input).unwrap_err();
        assert_eq!((e.code.as_str(), e.path.as_str()), ("invalid_input", path));
    }
    assert!(t.equipment().is_empty());
}

/// Calques de la plomberie et de l'électricité verrouillés : un mur qui porte un radiateur et une
/// prise se déplace quand même, ils le suivent, et l'annulation passe ; choisi lui-même, le radiateur est refusé.
#[test]
fn mur_deplace_calque_verrouille() {
    let mut t = T::new();
    let (bottom, l0) = (t.bottom.clone(), t.l0.clone());
    t.run(
        "elec.place",
        json!({"level_id": l0, "kind": "socket", "wall_id": bottom, "point": [2000, 0]}),
    );
    let id = t.run(
        "hvac.place",
        json!({"type": "radiator", "host": {"wall_id": bottom}, "position": [1000, 0]}),
    )["equipment_id"]
        .clone();
    let start = t.equipment();
    let layers = t.run("layer.list", json!({}));
    for l in layers["layers"].as_array().unwrap() {
        if l["default_for"] == "plumbing" || l["default_for"] == "electrical" {
            t.run(
                "layer.update",
                json!({"layer_id": l["layer_id"], "locked": true}),
            );
        }
    }
    t.run("edit.move", json!({"ids": [bottom], "vector": [0, -500]}));
    let r = t.item(&id);
    assert!(close(&r["point"], 1000.0, -500.0), "{r}");
    assert_eq!(r["wall_id"], json!(bottom));
    t.run("history.undo", json!({}));
    assert_eq!(t.equipment(), start);
    let e = t
        .exec("edit.move", json!({"ids": [id], "vector": [100, 0]}))
        .unwrap_err();
    assert_eq!(e.code, "layer_locked");
}

/// Plan importé en coordonnées brutes (Lambert, en mm) : pose sur un mur lointain ; un équipement
/// amené au loin reste modifiable.
#[test]
fn coordonnees_lointaines() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    let (x, y) = (854_222_670.0, 6_693_204_220.0);
    let wall = t.run(
        "wall.create",
        json!({"level_id": l0, "points": [[x, y], [x + 4000.0, y]], "thickness": 200}),
    )["wall_ids"][0]
        .clone();
    let r = t.run(
        "hvac.place",
        json!({"type": "radiator", "host": {"wall_id": wall}, "position": [x + 1000.0, y + 100.0]}),
    );
    assert_eq!(r["wall_id"], wall);
    let far = t.run(
        "hvac.place",
        json!({"type": "extract_vent", "host": {"level_id": l0}, "position": [0, 0]}),
    )["equipment_id"]
        .clone();
    t.run("edit.move", json!({"ids": [far], "vector": [3e10, 0]}));
    t.run(
        "hvac.update",
        json!({"equipment_id": far, "props": {"airflow_m3h": 75}}),
    );
    assert_eq!(t.item(&far)["airflow_m3h"], 75.0);
}

/// S24.20 : un débit de plus de 10 000 m³/h est une erreur d'unité à la saisie ; celui d'un ancien
/// projet reste, et le reste de l'équipement se modifie.
#[test]
fn debit_hors_bornes() {
    let mut t = T::new();
    let l0 = t.ws.docs[&t.doc].project.levels[0].id;
    let place = |v: f64| json!({"type": "ventilation_unit", "host": {"level_id": l0}, "position": [4000, 1000], "props": {"airflow_m3h": v}});
    let e = t.exec("hvac.place", place(20000.0)).unwrap_err();
    assert_eq!(e.code, "invalid_input");
    let id = t.run("hvac.place", place(135.0))["equipment_id"].clone();
    let p = &mut t.ws.docs.get_mut(&t.doc).unwrap().project;
    let mut all = p.levels.iter_mut().flat_map(|l| &mut l.hvac);
    all.next().unwrap().airflow_m3h = Some(20000.0);
    t.run(
        "hvac.update",
        json!({"equipment_id": id, "props": {"power_w": 40}, "position": [3000, 1000]}),
    );
    assert_eq!(t.item(&id)["airflow_m3h"], 20000.0);
    let more = json!({"equipment_id": id, "props": {"airflow_m3h": 30000}});
    assert_eq!(
        t.exec("hvac.update", more).unwrap_err().code,
        "invalid_input"
    );
}
