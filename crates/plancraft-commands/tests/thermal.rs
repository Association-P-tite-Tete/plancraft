//! Tests de la story S19.3 : caractéristiques thermiques des parois et menuiseries
//! (tableau « Vérification »).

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
    /// Pièce à droite de la cloison (le garage des tests).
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
        let _ = k;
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
    /// Type parpaing 200 (R fourni 0,23) + laine 120 + plaque 13, posé sur les 4 murs du tour.
    fn insulate(&mut self) -> String {
        let ty = self.run(
            "walltype.create",
            json!({"name": "Parpaing isolé", "layers": [
                {"material_id": "concrete_block", "thickness": 200, "function": "structure", "load_bearing": true},
                {"material_id": "mineral_wool", "thickness": 120, "function": "insulation", "load_bearing": false},
                {"material_id": "plasterboard", "thickness": 13, "function": "finish", "load_bearing": false}
            ]}),
        )["walltype_id"]
            .as_str()
            .unwrap()
            .to_owned();
        let l0 = self.l0.clone();
        let outer: Vec<String> = self.ws.docs[&self.doc].project.levels[0]
            .walls
            .iter()
            .filter(|w| w.id.to_string() != self.partition)
            .map(|w| w.id.to_string())
            .collect();
        let _ = l0;
        self.run(
            "wall.set_type",
            json!({"wall_ids": outer, "walltype_id": ty}),
        );
        ty
    }
    fn report(&mut self) -> Value {
        self.run("thermal.report", json!({}))
    }
}

fn near(v: &Value, x: f64) -> bool {
    (v.as_f64().unwrap() - x).abs() < 1e-9
}

/// Portions déperditives du mur `wall` côté pièce `room`.
fn runs<'a>(r: &'a Value, wall: &str, room: &str) -> Vec<&'a Value> {
    r["walls"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|w| w["wall_id"] == wall && w["room_id"] == room)
        .collect()
}

/// REQ-01 : laine λ 0,035 → enregistrée ; matériau inconnu ou λ nul refusés ; annulation.
#[test]
fn req01_conductivite() {
    let mut t = T::new();
    t.run(
        "material.set_thermal",
        json!({"material_id": "mineral_wool", "lambda_w_mk": 0.035}),
    );
    let m = &t.ws.docs[&t.doc].project.thermal.materials["mineral_wool"];
    assert_eq!(m.lambda_w_mk, Some(0.035));
    assert_eq!(m.r_m2k_w, None);
    let e = t
        .exec(
            "material.set_thermal",
            json!({"material_id": "unobtainium", "lambda_w_mk": 1}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    let e = t
        .exec(
            "material.set_thermal",
            json!({"material_id": "brick", "lambda_w_mk": 0}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    t.run("history.undo", json!({}));
    assert!(t.ws.docs[&t.doc].project.thermal.is_empty());
}

/// REQ-02 et REQ-03 : parpaing R 0,23 + laine 120 mm λ 0,035 + plaque 13 mm λ 0,25
/// → 3,71 ; avec Rsi 0,13 + Rse 0,04 → 3,88 ; U = 0,26.
#[test]
fn req02_req03_resistance() {
    let mut t = T::new();
    t.insulate();
    for (m, v) in [
        ("concrete_block", json!({"r_m2k_w": 0.23})),
        ("mineral_wool", json!({"lambda_w_mk": 0.035})),
        ("plasterboard", json!({"lambda_w_mk": 0.25})),
    ] {
        let mut input = v;
        input["material_id"] = json!(m);
        t.run("material.set_thermal", input);
    }
    let r = t.report();
    let (bottom, living) = (t.bottom.clone(), t.living.clone());
    let w = runs(&r, &bottom, &living);
    assert_eq!(w.len(), 1, "{r}");
    let w = w[0];
    assert_eq!(w["boundary"], "exterior");
    assert_eq!(w["side"], "left");
    assert!(near(&w["r_layers_m2k_w"], 3.71), "{w}");
    assert!(near(&w["r_m2k_w"], 3.88), "{w}");
    assert!(near(&w["u_w_m2k"], 0.26), "{w}");
    assert_eq!(w["thermal_data_missing"], false);
    // Couches de l'extérieur vers l'intérieur.
    let layers: Vec<&str> = w["layers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["material_id"].as_str().unwrap())
        .collect();
    assert_eq!(layers, ["concrete_block", "mineral_wool", "plasterboard"]);
    // Côté froid vers le bas du plan : sud, nord en haut.
    assert!(near(&w["orientation_deg"], 180.0), "{w}");
}

/// REQ-04 : fenêtre Uw 1,3, Sw 0,4 → enregistrés et rendus par le rapport ; surface déduite.
#[test]
fn req04_menuiseries() {
    let mut t = T::new();
    let bottom = t.bottom.clone();
    let o = t.run(
        "window.place",
        json!({"wall_id": bottom, "offset": 1000, "width": 1200, "height": 1250, "sill": 950, "kind": "double"}),
    )["opening_id"]
        .clone();
    t.run(
        "opening.set_thermal",
        json!({"opening_ids": [o.clone()], "uw": 1.3, "sw": 0.4}),
    );
    let r = t.report();
    let win = r["windows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["opening_id"] == o)
        .unwrap()
        .clone();
    assert!(near(&win["uw"], 1.3) && near(&win["sw"], 0.4));
    assert_eq!(win["thermal_data_missing"], false);
    assert!(near(&win["area_mm2"], 1_500_000.0));
    let living = t.living.clone();
    let w = runs(&r, &bottom, &living)[0].clone();
    let len = w["to"].as_f64().unwrap() - w["from"].as_f64().unwrap();
    let h = t.ws.docs[&t.doc].project.levels[0].walls[0].height;
    assert!((w["area_mm2"].as_f64().unwrap() - (len * h - 1_500_000.0)).abs() < 1.0);
    let e = t
        .exec(
            "opening.set_thermal",
            json!({"opening_ids": [o.clone()], "sw": 1.5}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    let ghost = t.living.clone();
    let e = t
        .exec(
            "opening.set_thermal",
            json!({"opening_ids": [ghost], "uw": 1.0}),
        )
        .unwrap_err();
    assert_eq!(e.code, "opening_not_found");
}

/// REQ-05 et REQ-06 : garage non chauffé → la cloison séjour/garage devient déperditive vers
/// un local non chauffé (Rse = Rsi) ; un garage d'usage `garage` l'est par défaut.
#[test]
fn req05_req06_parois_vers_non_chauffe() {
    let mut t = T::new();
    let (part, living, garage) = (t.partition.clone(), t.living.clone(), t.kitchen.clone());
    // Tout chauffé : la cloison n'est pas déperditive.
    let r = t.report();
    assert!(runs(&r, &part, &living).is_empty());
    t.run(
        "room.set_heated",
        json!({"room_ids": [garage.clone()], "heated": false}),
    );
    assert!(!t.ws.docs[&t.doc].project.thermal.heated_rooms[&garage.parse().unwrap()]);
    let r = t.report();
    let w = runs(&r, &part, &living);
    assert_eq!(w.len(), 1, "{r}");
    assert_eq!(w[0]["boundary"], "unheated");
    assert_eq!(w[0]["other_room_id"], json!(garage));
    // Orientation : le garage est à droite (est).
    assert!(near(&w[0]["orientation_deg"], 90.0), "{}", w[0]);
    // Les murs du garage vers l'extérieur ne comptent pas (aucun côté chauffé).
    assert!(r["walls"]
        .as_array()
        .unwrap()
        .iter()
        .all(|w| w["room_id"] != json!(garage)));
    let heated = r["rooms"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["room_id"] == json!(garage))
        .unwrap()["heated"]
        .clone();
    assert_eq!(heated, false);
    // Usage garage : non chauffé sans rien dire.
    t.run("history.undo", json!({}));
    t.run("room.update", json!({"room_id": garage, "usage": "garage"}));
    assert_eq!(runs(&t.report(), &part, &living).len(), 1);
    let e = t
        .exec(
            "room.set_heated",
            json!({"room_ids": [part], "heated": true}),
        )
        .unwrap_err();
    assert_eq!(e.code, "room_not_found");
}

/// REQ-07 : couche sans λ ni R (ou mur sans type) → paroi marquée `thermal_data_missing`.
#[test]
fn req07_donnee_manquante() {
    let mut t = T::new();
    t.insulate();
    t.run(
        "material.set_thermal",
        json!({"material_id": "concrete_block", "r_m2k_w": 0.23}),
    );
    let r = t.report();
    let (bottom, living) = (t.bottom.clone(), t.living.clone());
    let w = runs(&r, &bottom, &living)[0].clone();
    assert_eq!(w["thermal_data_missing"], true);
    assert!(w.get("r_m2k_w").is_none());
    assert!(r["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|x| x["code"] == "thermal_data_missing" && x["params"]["wall_id"] == json!(bottom)));
}
