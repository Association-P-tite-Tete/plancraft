//! Tests de la story S08.1 : symboles électriques (tableau « Vérification »).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{registry, CommandError, Env, IoError, Registry, Workspace};
use serde_json::{json, Value};

struct TestEnv(AtomicU64);
impl Env for TestEnv {
    fn read_file(&self, path: &str) -> Result<Vec<u8>, IoError> {
        std::fs::read(path).map_err(|e| IoError {
            code: "io_error",
            path: path.to_owned(),
            detail: e.to_string(),
        })
    }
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
    kitchen: String,
    living: String,
}

/// Tous les types : ceux de la story (REQ-02, REQ-03) et ceux de la légende française.
fn kinds() -> Vec<String> {
    plancraft_model::ElecKind::ALL
        .iter()
        .map(|k| {
            serde_json::to_value(k)
                .unwrap()
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect()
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
        t.run("room.update", json!({"room_id": k, "usage": "kitchen"}));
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
    fn place(&mut self, kind: &str, point: [f64; 2]) -> Value {
        let l0 = self.l0.clone();
        self.run(
            "elec.place",
            json!({"level_id": l0, "kind": kind, "point": point}),
        )
    }
    fn devices(&mut self, filter: Value) -> Vec<Value> {
        self.run("elec.list", filter)["devices"]
            .as_array()
            .unwrap()
            .clone()
    }
    fn device(&mut self, id: &Value) -> Value {
        self.devices(json!({}))
            .into_iter()
            .find(|d| d["device_id"] == *id)
            .unwrap()
    }
}

fn close(v: &Value, x: f64, y: f64) -> bool {
    (v[0].as_f64().unwrap() - x).abs() < 1e-6 && (v[1].as_f64().unwrap() - y).abs() < 1e-6
}

/// REQ-01 : prise 16 A en (1000, 50) → appareil créé.
#[test]
fn req01_pose() {
    let mut t = T::new();
    let out = t.place("socket", [1000.0, 50.0]);
    assert!(out["device_id"].is_string());
    assert_eq!(out["warnings"], json!([]));
    let d = t.device(&out["device_id"]);
    assert_eq!(d["kind"], "socket");
    assert_eq!(d["level_id"], json!(t.l0));
    assert_eq!(d["quantity"], 1);
}

/// REQ-02, REQ-03 : chaque type est accepté ; un type inconnu est refusé.
#[test]
fn req02_req03_types() {
    let mut t = T::new();
    let kinds = kinds();
    assert_eq!(kinds.len(), 35);
    // Types de la story (REQ-02, REQ-03) et de la légende française.
    for k in [
        "socket",
        "switched_socket",
        "socket32a",
        "switch",
        "two_way_switch",
        "push_button",
        "ceiling_light",
        "wall_light",
        "cable_outlet",
        "rj45",
        "smoke_detector",
        "hob",
        "oven",
        "washing_machine",
        "dishwasher",
        "dryer",
        "water_heater",
        "ev_charger",
        "double_switch",
        "intermediate_switch",
        "pilot_light_switch",
        "dimmer",
        "shutter_control",
        "spotlight",
        "batten_light",
        "waterproof_light",
        "waterproof_socket",
        "tv_socket",
        "usb_socket",
        "heating_outlet",
        "distribution_board",
        "communication_box",
        "junction_box",
        "ventilation",
        "earth_electrode",
    ] {
        assert!(kinds.iter().any(|x| x == k), "{k}");
    }
    for (i, k) in kinds.iter().enumerate() {
        let out = t.place(k, [500.0 + 100.0 * i as f64, 1500.0]);
        assert!(out["device_id"].is_string(), "{k}");
    }
    assert_eq!(t.devices(json!({})).len(), kinds.len());
    let l0 = t.l0.clone();
    let e = t
        .exec(
            "elec.place",
            json!({"level_id": l0, "kind": "toaster", "point": [0, 0]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

/// REQ-04 : prise posée à 30 mm d'une face → accrochée à la face, orientée vers la pièce.
#[test]
fn req04_accroche_murale() {
    let mut t = T::new();
    let out = t.place("socket", [2000.0, 30.0]);
    assert_eq!(out["wall_id"], json!(t.bottom));
    assert_eq!(out["snap"], "attached");
    assert!(close(&out["point"], 2000.0, 0.0), "{}", out["point"]);
    let d = t.device(&out["device_id"]);
    assert_eq!(d["wall_id"], json!(t.bottom));
    // Mur tracé vers +x : la pièce est à gauche (+y), le symbole regarde vers +y.
    assert!((d["facing_deg"].as_f64().unwrap() - 90.0).abs() < 1e-6);
    // Côté extérieur : accrochée à la face extérieure (y = -200), regard vers -y.
    let out = t.place("socket", [2000.0, -260.0]);
    assert!(close(&out["point"], 2000.0, -200.0), "{}", out["point"]);
    let d = t.device(&out["device_id"]);
    assert!((d["facing_deg"].as_f64().unwrap() - 270.0).abs() < 1e-6);
    // Contre la cloison, côté cuisine : face x = 3050, regard vers +x.
    let out = t.place("switch", [3080.0, 2000.0]);
    assert_eq!(out["wall_id"], json!(t.partition));
    assert!(close(&out["point"], 3050.0, 2000.0), "{}", out["point"]);
    let d = t.device(&out["device_id"]);
    assert!(d["facing_deg"].as_f64().unwrap().abs() < 1e-6);
    // Mur imposé : accrochée à ce mur même loin de lui.
    let (l0, part) = (t.l0.clone(), t.partition.clone());
    let out = t.run(
        "elec.place",
        json!({"level_id": l0, "kind": "socket", "point": [2000, 2000], "wall_id": part}),
    );
    assert!(close(&out["point"], 2950.0, 2000.0), "{}", out["point"]);
    // Point lumineux au plafond : jamais accroché.
    let out = t.place("ceiling_light", [2500.0, 20.0]);
    assert!(out.get("wall_id").is_none());
    assert!(close(&out["point"], 2500.0, 20.0));
    // Loin de tout mur, un appareil mural reste libre, à sa rotation.
    let out = t.run(
        "elec.place",
        json!({"level_id": l0, "kind": "socket", "point": [1500, 2000], "rotation_deg": 30}),
    );
    assert!(out.get("wall_id").is_none());
    assert_eq!(out["snap"], "free");
    let d = t.device(&out["device_id"]);
    assert!((d["facing_deg"].as_f64().unwrap() - 120.0).abs() < 1e-6);
}

/// REQ-04, décision du 2026-12-12 : accrochage ferme jusqu'à 200 mm de la face, attraction
/// douce (face proposée, appareil libre) de 200 à 500 mm, libre au-delà.
#[test]
fn req04_zones_d_accrochage() {
    use plancraft_commands::elec::{SNAP_ATTACH_DISTANCE, SNAP_SUGGEST_DISTANCE};
    assert_eq!(SNAP_ATTACH_DISTANCE, 200.0);
    assert_eq!(SNAP_SUGGEST_DISTANCE, 500.0);
    let mut t = T::new();
    // 0 à 200 mm : collé au parement, orienté perpendiculairement au mur, vers la pièce.
    for y in [0.0, 120.0, 200.0] {
        let out = t.place("socket", [1000.0, y]);
        assert_eq!(out["snap"], "attached", "{y}");
        assert_eq!(out["wall_id"], json!(t.bottom));
        assert!(out.get("suggested_wall_id").is_none());
        assert!(close(&out["point"], 1000.0, 0.0), "{}", out["point"]);
        let d = t.device(&out["device_id"]);
        assert!((d["facing_deg"].as_f64().unwrap() - 90.0).abs() < 1e-6);
    }
    // 200 à 500 mm : libre à son point (prise de sol, îlot), face du bas proposée.
    for y in [201.0, 350.0, 500.0] {
        let out = t.place("socket", [1000.0, y]);
        assert_eq!(out["snap"], "suggested", "{y}");
        assert!(out.get("wall_id").is_none());
        assert_eq!(out["suggested_wall_id"], json!(t.bottom));
        assert!(close(&out["suggested_point"], 1000.0, 0.0));
        assert!(close(&out["point"], 1000.0, y), "{}", out["point"]);
        let d = t.device(&out["device_id"]);
        assert!(d.get("wall_id").is_none());
        // Accepter la proposition : `elec.update` avec le mur proposé.
        let wall = out["suggested_wall_id"].clone();
        let up = t.run(
            "elec.update",
            json!({"device_id": out["device_id"], "wall_id": wall}),
        );
        assert_eq!(up["snap"], "attached");
        assert!(close(&up["point"], 1000.0, 0.0), "{}", up["point"]);
    }
    // Au-delà de 500 mm : libre, sans proposition.
    let out = t.place("socket", [1000.0, 501.0]);
    assert_eq!(out["snap"], "free");
    assert!(out.get("suggested_wall_id").is_none());
    assert!(out.get("suggested_point").is_none());
    // Au plafond : toujours libre, même près d'un mur.
    let out = t.place("ceiling_light", [1000.0, 300.0]);
    assert_eq!(out["snap"], "free");
    // Déplacement par `elec.update` : mêmes zones.
    let id = t.place("switch", [1500.0, 2000.0])["device_id"].clone();
    let up = t.run(
        "elec.update",
        json!({"device_id": id, "point": [1500, 3700]}),
    );
    assert_eq!(up["snap"], "suggested");
    assert!(close(&up["suggested_point"], 1500.0, 4000.0));
    let up = t.run(
        "elec.update",
        json!({"device_id": id, "point": [1500, 3850]}),
    );
    assert_eq!(up["snap"], "attached");
    assert!(close(&up["point"], 1500.0, 4000.0));
}

/// Décision du 2026-12-12 : un appareil au plafond suit la pente d'un plafond rampant (hauteur
/// au point de l'appareil), moins sa suspension ; il suit aussi les changements du plafond.
#[test]
fn hauteur_sous_plafond_rampant() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    // Plafond plat : hauteur sous plafond du niveau.
    let flat = t.place("ceiling_light", [1500.0, 1000.0]);
    assert_eq!(flat["height"], 2700.0);
    // Rampant du séjour : 1000 mm le long de y = 0, monte de 1 pour 2 vers +y.
    let living = t.living.clone();
    t.run(
        "ceiling.set",
        json!({"room_id": living, "planes": [{"low_line": [[0, 0], [2950, 0]], "low_height": 1000, "high_height": 2000, "high_line_offset": 2000}]}),
    );
    // L'appareil déjà posé suit le nouveau plafond (1000 + 1000 / 2).
    assert_eq!(t.device(&flat["device_id"])["height"], 1500.0);
    // Deux points différents du rampant.
    let low = t.place("spotlight", [1500.0, 600.0]);
    assert_eq!(low["height"], 1300.0);
    let high = t.place("smoke_detector", [1500.0, 3000.0]);
    assert_eq!(high["height"], 2500.0);
    // Luminaire suspendu : 300 mm sous le plafond au point.
    let hung = t.run(
        "elec.place",
        json!({"level_id": l0, "kind": "ceiling_light", "point": [1500, 3000], "suspension": 300}),
    );
    assert_eq!(hung["height"], 2200.0);
    let d = t.device(&hung["device_id"]);
    assert_eq!(d["suspension"], 300.0);
    assert_eq!(d["height"], 2200.0);
    // Déplacé plus bas sur la pente : la hauteur suit, la suspension reste.
    let up = t.run(
        "elec.update",
        json!({"device_id": hung["device_id"], "point": [1500, 2000]}),
    );
    assert_eq!(up["height"], 1700.0);
    let up = t.run(
        "elec.update",
        json!({"device_id": hung["device_id"], "suspension": 0}),
    );
    assert_eq!(up["height"], 2000.0);
    // Dans la cuisine (plafond plat) : hauteur du niveau.
    assert_eq!(t.place("ceiling_light", [4000.0, 2000.0])["height"], 2700.0);
    // Plafond remis à plat, puis annulation : les hauteurs suivent.
    t.run("ceiling.set", json!({"room_id": living, "planes": []}));
    assert_eq!(t.device(&low["device_id"])["height"], 2700.0);
    t.run("history.undo", json!({}));
    assert_eq!(t.device(&low["device_id"])["height"], 1300.0);
    assert_eq!(t.device(&high["device_id"])["height"], 2500.0);
    // Refus : hauteur imposée au plafond, suspension au mur, suspension sous le sol.
    for (input, at) in [
        (
            json!({"level_id": l0, "kind": "ceiling_light", "point": [1500, 2000], "height": 2000}),
            "/height",
        ),
        (
            json!({"level_id": l0, "kind": "socket", "point": [1500, 20], "suspension": 100}),
            "/suspension",
        ),
        (
            json!({"level_id": l0, "kind": "ceiling_light", "point": [1500, 600], "suspension": 1400}),
            "/suspension",
        ),
    ] {
        let e = t.exec("elec.place", input).unwrap_err();
        assert_eq!(e.code, "invalid_input");
        assert_eq!(e.path, at, "{e:?}");
    }
}

/// REQ-05 : hauteur par défaut du type ; hauteur donnée enregistrée.
#[test]
fn req05_hauteur() {
    let mut t = T::new();
    let s = t.place("socket", [1000.0, 50.0]);
    assert_eq!(s["height"], 300.0);
    let i = t.place("switch", [50.0, 1000.0]);
    assert_eq!(i["height"], 1100.0);
    // Plafond : hauteur sous plafond du niveau (2700, aucun niveau au-dessus).
    let c = t.place("ceiling_light", [1500.0, 2000.0]);
    assert_eq!(c["height"], 2700.0);
    let l0 = t.l0.clone();
    let h = t.run(
        "elec.place",
        json!({"level_id": l0, "kind": "socket", "point": [1200, 50], "height": 1050}),
    );
    assert_eq!(h["height"], 1050.0);
    let d = t.device(&h["device_id"]);
    assert_eq!(d["height"], 1050.0);
    let e = t
        .exec(
            "elec.place",
            json!({"level_id": l0, "kind": "socket", "point": [0, 0], "height": -5}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

/// REQ-06 : `quantity: 3` → un seul appareil, bloc de trois postes.
#[test]
fn req06_groupement() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    let out = t.run(
        "elec.place",
        json!({"level_id": l0, "kind": "socket", "point": [1000, 50], "quantity": 3}),
    );
    let all = t.devices(json!({}));
    assert_eq!(all.len(), 1);
    assert_eq!(all[0]["quantity"], 3);
    assert_eq!(all[0]["device_id"], out["device_id"]);
    let e = t
        .exec(
            "elec.place",
            json!({"level_id": l0, "kind": "socket", "point": [0, 0], "quantity": 0}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

/// REQ-08 : prise dans la cuisine → `room_id` = cuisine (aussi contre la cloison).
#[test]
fn req08_piece() {
    let mut t = T::new();
    let out = t.place("socket", [4000.0, 40.0]);
    assert_eq!(out["room_id"], json!(t.kitchen));
    let out = t.place("socket", [3060.0, 1000.0]);
    assert_eq!(out["room_id"], json!(t.kitchen));
    let out = t.place("socket", [2940.0, 1000.0]);
    assert_eq!(out["room_id"], json!(t.living));
    let out = t.place("ceiling_light", [1500.0, 2000.0]);
    assert_eq!(out["room_id"], json!(t.living));
}

/// REQ-09 : la cloison se déplace → la prise accrochée suit ; l'annulation la remet.
#[test]
fn req09_suivi_du_mur() {
    let mut t = T::new();
    let out = t.place("socket", [3070.0, 2000.0]);
    let id = out["device_id"].clone();
    let free = t.place("socket", [1500.0, 2000.0])["device_id"].clone();
    let part = t.partition.clone();
    t.run(
        "wall.update",
        json!({"wall_id": part, "start": [3500, -100], "end": [3500, 4100]}),
    );
    let d = t.device(&id);
    assert!(close(&d["point"], 3550.0, 2000.0), "{}", d["point"]);
    assert_eq!(d["wall_id"], json!(part));
    assert_eq!(d["room_id"], json!(t.kitchen));
    // L'appareil libre ne bouge pas.
    assert!(close(&t.device(&free)["point"], 1500.0, 2000.0));
    t.run("history.undo", json!({}));
    let d = t.device(&id);
    assert!(close(&d["point"], 3050.0, 2000.0), "{}", d["point"]);
    t.run("history.redo", json!({}));
    let d = t.device(&id);
    assert!(close(&d["point"], 3550.0, 2000.0), "{}", d["point"]);
    // Mur supprimé : l'appareil reste à sa dernière position, sans accroche.
    t.run("wall.delete", json!({"wall_ids": [part]}));
    let d = t.device(&id);
    assert!(d.get("wall_id").is_none());
    assert!(close(&d["point"], 3550.0, 2000.0), "{}", d["point"]);
    t.run("history.undo", json!({}));
    assert_eq!(t.device(&id)["wall_id"], json!(part));
}

/// REQ-10 : `elec.list {room_id}` → appareils de la pièce, avec type et hauteur.
#[test]
fn req10_liste() {
    let mut t = T::new();
    t.place("socket", [4000.0, 40.0]);
    t.place("switch", [4980.0, 2000.0]);
    t.place("socket", [1000.0, 40.0]);
    let k = t.kitchen.clone();
    let list = t.devices(json!({"room_id": k}));
    assert_eq!(list.len(), 2);
    for d in &list {
        assert_eq!(d["room_id"], json!(t.kitchen));
        assert!(d["height"].is_number());
        assert!(d.get("circuit_id").is_none());
    }
    assert_eq!(list[0]["kind"], "socket");
    assert_eq!(list[1]["kind"], "switch");
    let l0 = t.l0.clone();
    assert_eq!(t.devices(json!({"level_id": l0})).len(), 3);
    // Par pièce : toutes les prises d'une pièce se suivent.
    let all = t.devices(json!({}));
    let rooms: Vec<_> = all.iter().map(|d| d["room_id"].clone()).collect();
    assert!(rooms[0] == rooms[1] || rooms[1] == rooms[2], "{rooms:?}");
}

/// REQ-11 : prise hors des murs → posée, `elec_outside_room`.
#[test]
fn req11_hors_piece() {
    let mut t = T::new();
    let out = t.place("socket", [8000.0, 8000.0]);
    assert!(out["device_id"].is_string());
    assert!(out.get("room_id").is_none());
    assert_eq!(out["warnings"][0]["code"], "elec_outside_room");
    assert_eq!(
        out["warnings"][0]["message_key"],
        "warning-elec-outside-room"
    );
    let d = t.device(&out["device_id"]);
    assert!(d.get("room_id").is_none());
}

/// REQ-12 : projet d'un pays sans jeu de symboles → jeu français.
#[test]
fn req12_symboles_par_pays() {
    let mut t = T::with_country("BE");
    assert_eq!(t.run("elec.list", json!({}))["symbol_set"], "fr");
    let mut t = T::new();
    assert_eq!(t.run("elec.list", json!({}))["symbol_set"], "fr");
    let set = plancraft_commands::elec::symbol_set("BE");
    assert_eq!(set.set, "fr");
    // Chaque type a son symbole, et deux types n'ont jamais le même dessin (REQ-07).
    for k in plancraft_model::ElecKind::ALL {
        assert!(set.symbols.contains_key(&k), "{k:?}");
    }
    let drawings: std::collections::BTreeSet<String> = set
        .symbols
        .values()
        .map(|s| serde_json::to_string(s).unwrap())
        .collect();
    assert_eq!(drawings.len(), plancraft_model::ElecKind::ALL.len());
    // Chaque type est au catalogue.
    for k in plancraft_model::ElecKind::ALL {
        plancraft_commands::elec::entry(k);
    }
}

/// Modification, suppression et annulation (contrat des commandes).
#[test]
fn update_delete_et_annulation() {
    let mut t = T::new();
    let out = t.place("socket", [1000.0, 50.0]);
    let id = out["device_id"].clone();
    t.run("history.undo", json!({}));
    assert!(t.devices(json!({})).is_empty());
    t.run("history.redo", json!({}));
    assert_eq!(t.device(&id)["kind"], "socket");
    // Type changé sans hauteur : hauteur par défaut du nouveau type.
    t.run(
        "elec.update",
        json!({"device_id": id, "kind": "switch", "quantity": 2}),
    );
    let d = t.device(&id);
    assert_eq!(d["kind"], "switch");
    assert_eq!(d["height"], 1100.0);
    assert_eq!(d["quantity"], 2);
    // Nouveau point : réaccroché à la face la plus proche.
    let out = t.run(
        "elec.update",
        json!({"device_id": id, "point": [4000, 3980], "height": 1200}),
    );
    assert_eq!(out["room_id"], json!(t.kitchen));
    let d = t.device(&id);
    assert!(close(&d["point"], 4000.0, 4000.0), "{}", d["point"]);
    assert_eq!(d["height"], 1200.0);
    t.run("history.undo", json!({}));
    let d = t.device(&id);
    assert!(close(&d["point"], 1000.0, 0.0), "{}", d["point"]);
    assert_eq!(d["height"], 1100.0);
    t.run("elec.delete", json!({"device_id": id}));
    assert!(t.devices(json!({})).is_empty());
    t.run("history.undo", json!({}));
    assert_eq!(t.device(&id)["kind"], "switch");
    // Erreurs.
    let ghost = "00000000-0000-7000-8000-000000000999";
    for (name, input) in [
        ("elec.update", json!({"device_id": ghost, "height": 10})),
        ("elec.delete", json!({"device_id": ghost})),
    ] {
        assert_eq!(t.exec(name, input).unwrap_err().code, "device_not_found");
    }
    let e = t
        .exec(
            "elec.place",
            json!({"level_id": ghost, "kind": "socket", "point": [0, 0]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "level_not_found");
    let l0 = t.l0.clone();
    let e = t
        .exec(
            "elec.place",
            json!({"level_id": l0, "kind": "socket", "point": [0, 0], "wall_id": ghost}),
        )
        .unwrap_err();
    assert_eq!(e.code, "wall_not_found");
    let b = t.bottom.clone();
    let e = t
        .exec(
            "elec.place",
            json!({"level_id": l0, "kind": "ceiling_light", "point": [0, 0], "wall_id": b}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

/// Niveau supprimé : les appareils comptent comme objets posés et reviennent à l'annulation ;
/// la description du projet les montre (catégorie `electrical`).
#[test]
fn niveau_et_description() {
    let mut t = T::new();
    let id = t.place("socket", [1000.0, 50.0])["device_id"].clone();
    let d = t.run("project.describe", json!({"categories": ["electrical"]}));
    let objects = d["objects"].as_array().unwrap();
    assert_eq!(objects.len(), 1);
    assert_eq!(objects[0]["id"], id);
    assert_eq!(objects[0]["layer_category"], "electrical");
    let o = t.run("object.get", json!({"object_id": id}));
    assert_eq!(o["object"]["category"], "electrical");
    let l0 = t.l0.clone();
    t.run(
        "level.create",
        json!({"name": "R+1", "kind": "storey", "storey_height": 2700, "floor_thickness": 200}),
    );
    t.run("level.delete", json!({"level_id": l0, "force": true}));
    assert!(t.devices(json!({})).is_empty());
    t.run("history.undo", json!({}));
    assert_eq!(t.devices(json!({})).len(), 1);
}

/// Mur doublé : l'appareil, l'objet et le meuble se posent sur la face finie, devant le doublage.
/// Ils suivent l'ajout et le retrait du doublage, et la vue d'avant travaux montre le mur nu.
#[test]
fn mur_double() {
    let mut t = T::new();
    let (l0, bottom) = (t.l0.clone(), t.bottom.clone());
    let before = t.place("socket", [1000.0, 50.0])["device_id"].clone();
    t.run(
        "library.place",
        json!({"level_id": l0, "item_id": "washbasin", "point": [2000, 250]}),
    );
    t.run(
        "kitchen.cabinet.place",
        json!({"level_id": l0, "kind": "base", "width_mm": 600, "point": [4000, 300]}),
    );
    t.run(
        "hvac.place",
        json!({"type": "radiator", "host": {"wall_id": bottom}, "position": [1500, 100]}),
    );
    let backs = |t: &T, p: &plancraft_model::Project| {
        let l = &p.levels[0];
        let (o, c) = (&l.objects[0], &l.cabinets[0]);
        assert!(o.wall.is_some() && c.wall.is_some(), "{}", t.doc);
        [o.point[1] - o.size[1] / 2.0, c.point[1] - c.depth / 2.0]
    };
    let project = |t: &T| t.ws.docs[&t.doc].project.clone();
    let near = |a: [f64; 2], y: f64| a.iter().all(|v| (v - y).abs() < 1e-6);
    assert!(near(backs(&t, &project(&t)), 0.0));

    // Pas de doublage au-delà de 4500 mm du début du mur.
    let lining = t.run(
        "lining.create",
        json!({"wall_id": bottom, "side": "left", "mode": "glued", "insulation": 100, "board": 12.5, "from": 0, "to": 4500}),
    )["lining_id"]
        .clone();
    assert!(close(&t.device(&before)["point"], 1000.0, 112.5));
    assert!(near(backs(&t, &project(&t)), 112.5));
    assert_eq!(project(&t).levels[0].hvac[0].point, [1500.0, 112.5]);
    let after = t.place("socket", [1500.0, 300.0]);
    assert!(close(&after["point"], 1500.0, 112.5), "{after}");
    assert_eq!(after["room_id"], json!(t.living));
    let bare = t.place("socket", [4700.0, 50.0]);
    assert!(close(&bare["point"], 4700.0, 0.0), "{bare}");

    // Vue existante : le doublage est neuf, la prise revient sur le mur nu.
    t.run(
        "phase.set",
        json!({"object_ids": [bottom], "created": "existing"}),
    );
    t.run(
        "phase.set",
        json!({"object_ids": [lining], "created": "new"}),
    );
    let p = project(&t);
    let v =
        plancraft_commands::phase::visible_project(&p, Some(plancraft_model::ViewPhase::Existing));
    assert!(v.levels[0].walls.iter().all(|w| w.linings.is_empty()));
    assert!(near(backs(&t, &v), 0.0));
    assert_eq!(v.levels[0].electrical_devices[0].point, [1000.0, 0.0]);
    assert_eq!(v.levels[0].hvac[0].point, [1500.0, 0.0]);

    t.run("lining.delete", json!({"lining_id": lining}));
    assert!(close(&t.device(&before)["point"], 1000.0, 0.0));
    assert!(near(backs(&t, &project(&t)), 0.0));
    t.run("history.undo", json!({}));
    assert!(close(&t.device(&before)["point"], 1000.0, 112.5));
}

/// Positions en y de ce qui s'adosse au mur du bas : prise, lavabo, meuble, découpe, appareil posé.
fn depths(p: &plancraft_model::Project) -> [f64; 5] {
    let l = &p.levels[0];
    [
        l.electrical_devices[0].point[1],
        l.objects[0].point[1],
        l.cabinets[0].point[1],
        l.worktops[0].cutouts[0].center[1],
        l.appliances[0].point[1],
    ]
}

impl T {
    /// Prise, lavabo et meuble d'évier contre le mur du bas.
    fn bottom_wall(&mut self) {
        let l0 = self.l0.clone();
        self.place("socket", [1000.0, 50.0]);
        self.run(
            "library.place",
            json!({"level_id": l0, "item_id": "washbasin", "point": [2000, 250]}),
        );
        let cabinet = self.run(
            "kitchen.cabinet.place",
            json!({"level_id": l0, "kind": "base", "width_mm": 800, "point": [4000, 300]}),
        )["cabinet_id"]
            .clone();
        let top = self.run("kitchen.worktop.create", json!({"cabinet_ids": [cabinet]}))
            ["worktop_id"]
            .clone();
        self.run(
            "kitchen.appliance.place",
            json!({"kind": "sink", "worktop_id": top}),
        );
    }
    fn line_bottom(&mut self) -> Value {
        let bottom = self.bottom.clone();
        self.run(
            "lining.create",
            json!({"wall_id": bottom, "side": "left", "mode": "glued", "insulation": 100, "board": 12.5}),
        )["lining_id"]
            .clone()
    }
    fn project(&self) -> plancraft_model::Project {
        self.ws.docs[&self.doc].project.clone()
    }
    fn misplaced(&mut self) -> u64 {
        self.run("lining.check", json!({}))["issues"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["value"].as_u64().unwrap())
            .sum()
    }
}

fn shifted(a: [f64; 5], by: f64) -> [f64; 5] {
    a.map(|v| v + by)
}

fn same(a: [f64; 5], b: [f64; 5]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6)
}

/// La découpe et l'évier suivent leur meuble : doublage ajouté, retiré, mur déplacé, annulation.
#[test]
fn evier_suit_son_meuble() {
    let mut t = T::new();
    t.bottom_wall();
    let bare = depths(&t.project());
    let levels = t.project().levels;
    let lining = t.line_bottom();
    assert!(same(depths(&t.project()), shifted(bare, 112.5)));
    // L'annulation remet le niveau à l'identique, éléments portés compris.
    t.run("history.undo", json!({}));
    assert_eq!(t.project().levels, levels);
    t.run("history.redo", json!({}));
    assert!(same(depths(&t.project()), shifted(bare, 112.5)));
    let lined = t.project().levels;
    t.run("lining.delete", json!({"lining_id": lining}));
    assert!(same(depths(&t.project()), bare));
    t.run("history.undo", json!({}));
    assert_eq!(t.project().levels, lined);
    t.run("history.redo", json!({}));
    assert!(same(depths(&t.project()), bare));
    let bottom = t.bottom.clone();
    t.run("edit.move", json!({"ids": [bottom], "vector": [0, -200]}));
    assert!(same(depths(&t.project()), shifted(bare, -200.0)));
    t.run("history.undo", json!({}));
    assert!(same(depths(&t.project()), bare));
    assert_eq!(t.misplaced(), 0);
}

/// Toute la cuisine déplacée ou tournée avec ses murs : l'évier et sa découpe bougent une fois.
/// Sans les murs, la découpe suit aussi son meuble.
#[test]
fn evier_deplace_une_fois() {
    for lined in [false, true] {
        let mut t = T::new();
        t.bottom_wall();
        if lined {
            t.line_bottom();
        }
        let start = t.project();
        let l = start.levels[0].clone();
        let kitchen = |l: &plancraft_model::Level| {
            let ids = l.cabinets.iter().map(|c| c.id);
            json!(ids
                .chain(l.appliances.iter().map(|a| a.id))
                .collect::<Vec<_>>())
        };
        let mut every = kitchen(&l).as_array().unwrap().clone();
        every.extend(l.walls.iter().map(|w| json!(w.id)));
        let walls: Vec<Value> = l.walls.iter().map(|w| json!(w.id)).collect();
        let kit = kitchen(&l);
        // Meuble, évier et découpe : même transformation pour les trois.
        let check = |t: &T, f: &dyn Fn([f64; 2]) -> [f64; 2], turn: f64, tag: &str| {
            let n = &t.project().levels[0];
            let near = |a: [f64; 2], b: [f64; 2]| {
                assert!(
                    (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-3,
                    "{tag}, doublé {lined} : {a:?} au lieu de {b:?}"
                );
            };
            near(n.cabinets[0].point, f(l.cabinets[0].point));
            near(n.appliances[0].point, f(l.appliances[0].point));
            near(
                n.worktops[0].cutouts[0].center,
                f(l.worktops[0].cutouts[0].center),
            );
            let want = (l.appliances[0].rotation_deg + turn).rem_euclid(360.0);
            assert!((n.appliances[0].rotation_deg - want).abs() < 1e-6, "{tag}");
        };
        let shift = |q: [f64; 2]| [q[0] + 1000.0, q[1] + 500.0];
        let slide = |q: [f64; 2]| [q[0] + 100.0, q[1]];
        let quarter = |q: [f64; 2]| [-q[1], q[0]];
        type Step<'a> = (&'a str, Value, &'a dyn Fn([f64; 2]) -> [f64; 2], f64);
        let cases: [Step<'_>; 5] = [
            (
                "edit.move",
                json!({"ids": every, "vector": [1000, 500]}),
                &shift,
                0.0,
            ),
            (
                "edit.move",
                json!({"ids": walls, "vector": [1000, 500]}),
                &shift,
                0.0,
            ),
            (
                "edit.move",
                json!({"ids": kit, "vector": [100, 0]}),
                &slide,
                0.0,
            ),
            (
                "edit.rotate",
                json!({"ids": every, "center": [0, 0], "angle_deg": 90}),
                &quarter,
                90.0,
            ),
            (
                "edit.rotate",
                json!({"ids": walls, "center": [0, 0], "angle_deg": 90}),
                &quarter,
                90.0,
            ),
        ];
        for (name, input, f, turn) in cases {
            let tag = format!("{name} {input}");
            t.run(name, input);
            check(&t, f, turn, &tag);
            assert_eq!(t.misplaced(), 0, "{tag}");
            let done = t.project().levels;
            t.run("history.undo", json!({}));
            assert_eq!(t.project().levels, start.levels, "{tag}");
            t.run("history.redo", json!({}));
            assert_eq!(t.project().levels, done, "{tag}");
            t.run("history.undo", json!({}));
        }
    }
}

/// Un élément à cheval sur la fin d'un doublage partiel se pose devant la plaque, dès la pose et
/// quand le doublage arrive ; bord à bord, il reste sur le mur nu.
#[test]
fn fin_de_doublage() {
    let mut t = T::new();
    let (l0, bottom) = (t.l0.clone(), t.bottom.clone());
    let start = t.project().levels[0]
        .walls
        .iter()
        .find(|w| json!(w.id) == bottom)
        .unwrap()
        .start[0];
    let put = |t: &mut T, x: f64| {
        t.run(
            "library.place",
            json!({"level_id": l0, "item_id": "washbasin", "point": [x, 250]}),
        );
        t.run(
            "hvac.place",
            json!({"type": "radiator", "host": {"wall_id": bottom}, "position": [x, 100]}),
        );
        let l = &t.project().levels[0];
        let (o, e) = (l.objects.last().unwrap(), l.hvac.last().unwrap());
        (o.size[0], e.size[0])
    };
    let backs = |t: &T| {
        let l = &t.project().levels[0];
        let o = l.objects.iter().map(|o| o.point[1] - o.size[1] / 2.0);
        (
            o.collect::<Vec<_>>(),
            l.hvac.iter().map(|e| e.point[1]).collect::<Vec<_>>(),
        )
    };
    let near = |a: &[f64], b: &[f64]| {
        assert!(
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6),
            "{a:?} au lieu de {b:?}"
        )
    };
    let (o, e) = put(&mut t, 2000.0);
    // Fin du doublage entre le bord et le milieu de l'élément le plus étroit.
    let end = 2000.0 - o.min(e) / 4.0;
    let lining = t.run(
        "lining.create",
        json!({"wall_id": bottom, "side": "left", "mode": "glued", "insulation": 100, "board": 12.5, "from": 0, "to": end - start}),
    )["lining_id"]
        .clone();
    near(&backs(&t).0, &[112.5]);
    near(&backs(&t).1, &[112.5]);
    t.run("history.undo", json!({}));
    near(&backs(&t).0, &[0.0]);
    t.run("history.redo", json!({}));
    put(&mut t, end + o.max(e) / 4.0);
    near(&backs(&t).0, &[112.5; 2]);
    near(&backs(&t).1, &[112.5; 2]);
    assert_eq!(t.misplaced(), 0);
    t.run("lining.delete", json!({"lining_id": lining}));
    near(&backs(&t).0, &[0.0; 2]);
    near(&backs(&t).1, &[0.0; 2]);
    // Un radiateur étroit sur le mur nu, élargi jusqu'au doublage, passe devant la plaque.
    let narrow = t.run(
        "lining.create",
        json!({"wall_id": bottom, "side": "left", "mode": "glued", "insulation": 100, "board": 12.5, "from": 0, "to": 1000.0 - start}),
    )["lining_id"]
        .clone();
    let id = t.run(
        "hvac.place",
        json!({"type": "radiator", "host": {"wall_id": bottom}, "position": [1300, 100], "size": [400, 100, 600]}),
    )["equipment_id"]
        .clone();
    let last = |t: &T| t.project().levels[0].hvac.last().unwrap().point;
    assert_eq!(last(&t), [1300.0, 0.0]);
    let wide = json!({"equipment_id": id, "size": [800, 100, 600]});
    t.run("hvac.update", wide);
    assert_eq!(last(&t), [1300.0, 112.5]);
    t.run("history.undo", json!({}));
    assert_eq!(last(&t), [1300.0, 0.0]);
    t.run("history.redo", json!({}));
    let slim = json!({"equipment_id": id, "size": [400, 100, 600]});
    t.run("hvac.update", slim);
    assert_eq!(last(&t), [1300.0, 0.0]);
    t.run("lining.delete", json!({"lining_id": narrow}));
    // Un meuble dont le bord touche la fin du doublage n'est pas devant lui.
    t.run(
        "kitchen.cabinet.place",
        json!({"level_id": l0, "kind": "base", "width_mm": 600, "point": [3800, 300], "wall_id": bottom}),
    );
    for (to, y) in [(3500.0, 300.0), (3520.0, 412.5)] {
        let id = t.run(
            "lining.create",
            json!({"wall_id": bottom, "side": "left", "mode": "glued", "insulation": 100, "board": 12.5, "from": 3000.0 - start, "to": to - start}),
        )["lining_id"]
            .clone();
        let c = t.project().levels[0].cabinets[0].clone();
        assert!(
            (c.point[1] - y - (c.depth - 600.0) / 2.0).abs() < 1e-6,
            "{to} : {c:?}"
        );
        t.run("lining.delete", json!({"lining_id": id}));
    }
}

/// Une plaque décentrée garde sa place dans son meuble quand on déplace celui-ci par `kitchen.cabinet.update`,
/// et change de côté avec lui dans un miroir des murs.
#[test]
fn plaque_suit_modification_et_miroir() {
    let mut t = T::new();
    t.bottom_wall();
    let cabinet = json!(t.project().levels[0].cabinets[0].id);
    // Plaque décentrée de 100 mm vers la droite de la pièce.
    let sink = json!(t.project().levels[0].appliances[0].id);
    let center = t.project().levels[0].cabinets[0].point[0];
    t.run("kitchen.appliance.delete", json!({"appliance_id": sink}));
    let top = json!(t.project().levels[0].worktops[0].id);
    t.run(
        "kitchen.appliance.place",
        json!({"kind": "hob", "worktop_id": top, "point": [center + 100.0, 310]}),
    );
    let start = t.project().levels;
    let at = |t: &T| {
        let l = &t.project().levels[0];
        let (c, a, x) = (&l.cabinets[0], &l.appliances[0], &l.worktops[0].cutouts[0]);
        let gap = |q: [f64; 2]| (q[0] - c.point[0], q[1] - c.point[1]);
        (c.point, gap(a.point), gap(x.center), a.rotation_deg)
    };
    let close = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).hypot(a.1 - b.1) < 1e-3;
    let (from, sink, cut, _) = at(&t);
    assert!(sink.0.abs() > 50.0, "{sink:?}");
    let input = json!({"cabinet_id": cabinet, "point": [center - 500.0, 300]});
    t.run("kitchen.cabinet.update", input);
    let (to, s, c, _) = at(&t);
    assert!((to[0] - from[0] + 500.0).abs() < 1e-6, "{to:?}");
    assert!(close(s, sink) && close(c, cut), "{s:?} {c:?}");
    let done = t.project().levels;
    t.run("history.undo", json!({}));
    assert_eq!(t.project().levels, start);
    t.run("history.redo", json!({}));
    assert_eq!(t.project().levels, done);
    t.run("history.undo", json!({}));

    let walls: Vec<Value> = start[0].walls.iter().map(|w| json!(w.id)).collect();
    // Miroir gauche-droite, puis haut-bas (le meuble se retourne).
    for (axis, sign) in [
        (json!([[0, 0], [0, 100]]), [-1.0, 1.0]),
        (json!([[0, 0], [100, 0]]), [1.0, -1.0]),
    ] {
        t.run(
            "edit.mirror",
            json!({"ids": walls, "axis": axis, "copy": false}),
        );
        let (to, s, c, _) = at(&t);
        assert!(
            (to[0] - from[0] * sign[0]).hypot(to[1] - from[1] * sign[1]) < 1e-3,
            "{to:?}"
        );
        assert!(close(s, (sink.0 * sign[0], sink.1 * sign[1])), "{s:?}");
        assert!(close(c, (cut.0 * sign[0], cut.1 * sign[1])), "{c:?}");
        let done = t.project().levels;
        t.run("history.undo", json!({}));
        assert_eq!(t.project().levels, start);
        t.run("history.redo", json!({}));
        assert_eq!(t.project().levels, done);
        t.run("history.undo", json!({}));
    }
}

/// Évier centré sur le joint de deux meubles : un miroir l'emporte du bon côté, un second le
/// ramène à sa place.
#[test]
fn evier_sur_le_joint_en_miroir() {
    for lined in [false, true] {
        let mut t = T::new();
        let l0 = t.l0.clone();
        let bottom = t.bottom.clone();
        let ids: Vec<Value> = [3400.0, 4000.0, 4600.0]
            .iter()
            .map(|x| {
                t.run(
                    "kitchen.cabinet.place",
                    json!({"level_id": l0, "kind": "base", "width_mm": 600, "point": [x, 300], "wall_id": bottom}),
                )["cabinet_id"]
                    .clone()
            })
            .collect();
        let top =
            t.run("kitchen.worktop.create", json!({"cabinet_ids": ids}))["worktop_id"].clone();
        let c = t.project().levels[0].cabinets[1].clone();
        let joint = c.point[0] + c.width / 2.0;
        t.run(
            "kitchen.appliance.place",
            json!({"kind": "sink", "worktop_id": top, "point": [joint, 320]}),
        );
        if lined {
            t.line_bottom();
        }
        let start = t.project().levels;
        let at = |t: &T| {
            let l = &t.project().levels[0];
            [l.appliances[0].point, l.worktops[0].cutouts[0].center]
        };
        let near = |a: [[f64; 2]; 2], b: [[f64; 2]; 2]| {
            let far = |(a, b): (&[f64; 2], &[f64; 2])| (a[0] - b[0]).hypot(a[1] - b[1]);
            assert!(
                a.iter().zip(&b).all(|x| far(x) < 1e-3),
                "{a:?} au lieu de {b:?}"
            );
        };
        let first = at(&t);
        let walls: Vec<Value> = start[0].walls.iter().map(|w| json!(w.id)).collect();
        let mirror = json!({"ids": walls, "axis": [[0, 0], [0, 100]], "copy": false});
        t.run("edit.mirror", mirror.clone());
        near(at(&t), first.map(|q| [-q[0], q[1]]));
        assert_eq!(t.misplaced(), 0);
        t.run("edit.mirror", mirror);
        near(at(&t), first);
        t.run("history.undo", json!({}));
        t.run("history.undo", json!({}));
        assert_eq!(t.project().levels, start);
    }
}

/// Projet enregistré quand la pose ignorait les doublages : rien ne change à l'ouverture, un
/// avertissement et `lining.check` le disent, `lining.refit` repose tout et s'annule.
#[test]
fn mur_double_ancien_fichier() {
    let mut t = T::new();
    t.bottom_wall();
    let bare = depths(&t.project());
    t.line_bottom();
    let mut p = t.project();
    let l = &mut p.levels[0];
    l.electrical_devices[0].point[1] = bare[0];
    l.objects[0].point[1] = bare[1];
    l.cabinets[0].point[1] = bare[2];
    l.worktops[0].cutouts[0].center[1] = bare[3];
    l.appliances[0].point[1] = bare[4];
    let bytes = plancraft_model::write_archive(
        &p,
        &Default::default(),
        &Default::default(),
        "essai",
        plancraft_model::Timestamp("2026-12-07T10:25:00Z".into()),
    );
    let path = std::env::temp_dir().join(format!("mur-double-{}.plancraft", std::process::id()));
    std::fs::write(&path, bytes).unwrap();
    let out = t
        .reg
        .execute("project.open", json!({"path": path}), &mut t.ws);
    std::fs::remove_file(&path).unwrap();
    let out = out.unwrap().output;
    assert_eq!(out["warnings"][0]["code"], "poses_off_face", "{out}");
    assert_eq!(out["warnings"][0]["params"]["count"], 3);
    t.doc = out["doc"].as_str().unwrap().to_owned();
    assert_eq!(depths(&t.project()), bare);
    // La pièce de la prise est trouvée quand même.
    assert_eq!(t.devices(json!({}))[0]["room_id"], json!(t.living));
    assert_eq!(t.misplaced(), 3);
    // Un autre mur qui change ne les fait pas sauter.
    let partition = t.partition.clone();
    t.run(
        "wall.update",
        json!({"wall_id": partition, "thickness": 120}),
    );
    assert_eq!(depths(&t.project()), bare);
    // Déplacer leur mur les repose ; l'annuler remet chacun où il était, l'avertissement compris.
    let bottom = t.bottom.clone();
    t.run("edit.move", json!({"ids": [bottom], "vector": [0, -200]}));
    assert_eq!(t.misplaced(), 0);
    t.run("history.undo", json!({}));
    assert_eq!(depths(&t.project()), bare);
    let found = t.run("checks.run", json!({"sources": ["lining.check"]}))["findings"].clone();
    assert_eq!(found[0]["message_key"], "checks-lining-off-face");
    assert_eq!(found[0]["object_ids"].as_array().unwrap().len(), 3);

    let out = t.run("lining.refit", json!({}));
    assert_eq!(out["moved"].as_array().unwrap().len(), 3);
    assert!(same(depths(&t.project()), shifted(bare, 112.5)));
    assert_eq!(t.misplaced(), 0);
    t.run("history.undo", json!({}));
    assert_eq!(depths(&t.project()), bare);
    t.run("history.redo", json!({}));
    assert_eq!(t.run("lining.refit", json!({}))["moved"], json!([]));
}

/// Variantes : un élément propre à une variante, alors que le doublage change dans la principale,
/// est signalé et se repose, dans les deux sens ; l'autre variante ne bouge pas.
#[test]
fn mur_double_variantes() {
    for lined_first in [false, true] {
        let mut t = T::new();
        t.bottom_wall();
        let bare = depths(&t.project());
        let main = t.project().id;
        let lining = lined_first.then(|| t.line_bottom());
        let c = t.run("variant.create", json!({"name": "C"}))["variant_id"].clone();
        t.run("variant.switch", json!({"variant_id": c}));
        let id = t.devices(json!({}))[0]["device_id"].clone();
        t.run(
            "elec.update",
            json!({"device_id": id, "point": [1200, 120]}),
        );
        t.run("variant.switch", json!({"variant_id": main}));
        match lining {
            Some(l) => {
                t.run("lining.delete", json!({"lining_id": l}));
            }
            None => {
                t.line_bottom();
            }
        }
        let shown = depths(&t.project());
        assert_eq!(t.misplaced(), 0);
        t.run("variant.switch", json!({"variant_id": c}));
        assert_eq!(t.misplaced(), 1, "doublé d'abord : {lined_first}");
        t.run("lining.refit", json!({}));
        assert_eq!(t.misplaced(), 0);
        let y = if lined_first { 0.0 } else { 112.5 };
        assert_eq!(t.devices(json!({}))[0]["point"], json!([1200.0, y]));
        t.run("variant.switch", json!({"variant_id": main}));
        assert_eq!(depths(&t.project()), shown);
        assert!(same(shown, shifted(bare, y)));
    }
}

/// Le projet d'exemple n'a rien à reposer, et le contrôle comme la correction refusent un niveau
/// inconnu.
#[test]
fn exemple_bien_pose() {
    let mut t = T::new();
    let out = t
        .reg
        .execute("sample.open", json!({"sample": "townhouse"}), &mut t.ws)
        .unwrap()
        .output;
    assert!(
        !out.to_string().contains("poses_off_face"),
        "{}",
        out["warnings"]
    );
    t.doc = out["doc"].as_str().unwrap().to_owned();
    assert_eq!(t.run("lining.check", json!({}))["issues"], json!([]));
    for name in ["lining.check", "lining.refit"] {
        let input = json!({"doc": t.doc, "level_id": t.living});
        let e = t.reg.execute(name, input, &mut t.ws).unwrap_err();
        assert_eq!(e.code, "level_not_found");
    }
}
