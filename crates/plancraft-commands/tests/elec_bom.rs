//! Tests de la story S08.5 : nomenclature électrique (tableau « Vérification »).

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
    /// Projet vide, sans murs : les appareils restent où on les pose.
    fn bare() -> Self {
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
    fn wall_box(&mut self, x0: f64, x1: f64) {
        let l0 = self.l0.clone();
        self.run(
            "wall.create",
            json!({"level_id": l0, "points": [[x0, -100], [x1, -100], [x1, 3100], [x0, 3100]], "closed": true, "thickness": 200}),
        );
    }
    fn place(&mut self, kind: &str, point: [f64; 2]) -> Value {
        let l0 = self.l0.clone();
        self.run(
            "elec.place",
            json!({"level_id": l0, "kind": kind, "point": point}),
        )["device_id"]
            .clone()
    }
    fn panel(&mut self, point: [f64; 2]) -> Value {
        let l0 = self.l0.clone();
        self.run("elec.panel.create", json!({"level_id": l0, "point": point}))["panel_id"].clone()
    }
    fn circuit(&mut self, panel: &Value, usage: &str, devices: &[Value]) -> Value {
        let c = self.run(
            "elec.circuit.create",
            json!({"panel_id": panel, "usage": usage}),
        )["circuit_id"]
            .clone();
        if !devices.is_empty() {
            self.run(
                "elec.circuit.assign",
                json!({"circuit_id": c, "device_ids": devices}),
            );
        }
        c
    }
    fn bom(&mut self, input: Value) -> Value {
        self.run("elec.bom", input)
    }
}

fn qty(devices: &Value, kind: &str) -> u64 {
    devices
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| d["type"] == kind)
        .map(|d| d["qty"].as_u64().unwrap())
        .sum()
}

/// REQ-01 : 12 prises et 6 interrupteurs → 12 u et 6 u ; un bloc de 2 compte 2.
#[test]
fn req01_quantites() {
    let mut t = T::bare();
    for i in 0..10 {
        t.place("socket", [1000.0 * i as f64, 5000.0]);
    }
    let bloc = t.place("socket", [0.0, 8000.0]);
    t.run("elec.update", json!({"device_id": bloc, "quantity": 2}));
    for i in 0..6 {
        t.place("switch", [1000.0 * i as f64, 10_000.0]);
    }
    let b = t.bom(json!({}));
    assert_eq!(qty(&b["devices"], "socket"), 12);
    assert_eq!(qty(&b["devices"], "switch"), 6);
    assert_eq!(b["devices"].as_array().unwrap().len(), 2);
    assert!(b["devices"][0].get("group").is_none());
    assert!(b["devices"][0].get("range").is_none());
}

/// REQ-02 : regroupement par pièce et par circuit.
#[test]
fn req02_regroupement() {
    let mut t = T::bare();
    t.wall_box(-100.0, 4100.0);
    t.wall_box(4100.0, 8100.0);
    let rooms = t.run("room.list", json!({}))["rooms"].clone();
    assert_eq!(rooms.as_array().unwrap().len(), 2);
    let a = t.place("ceiling_light", [2000.0, 1500.0]);
    let b = t.place("ceiling_light", [6000.0, 1500.0]);
    let c = t.place("ceiling_light", [6500.0, 1500.0]);
    let by_room = t.bom(json!({"group_by": "room"}))["devices"].clone();
    let list = by_room.as_array().unwrap();
    assert_eq!(list.len(), 2);
    let counts: Vec<u64> = list.iter().map(|d| d["qty"].as_u64().unwrap()).collect();
    let mut sorted = counts.clone();
    sorted.sort();
    assert_eq!(sorted, vec![1, 2]);
    assert!(list.iter().all(|d| d["group"]["room_id"].is_string()));

    let panel = t.panel([0.0, 0.0]);
    t.circuit(&panel, "lighting", &[a.clone(), b.clone()]);
    let by_circuit = t.bom(json!({"group_by": "circuit"}))["devices"].clone();
    let list = by_circuit.as_array().unwrap();
    assert_eq!(list.len(), 2);
    let on = list
        .iter()
        .find(|d| d["group"]["circuit_number"] == 1)
        .unwrap();
    assert_eq!(on["qty"], 2);
    let off = list
        .iter()
        .find(|d| d["group"].get("circuit_id").is_none())
        .unwrap();
    assert_eq!(off["device_ids"], json!([c]));
}

/// REQ-03 : tableau à 2 différentiels et 8 disjoncteurs, listés par calibre et type.
#[test]
fn req03_protections() {
    let mut t = T::bare();
    let panel = t.panel([0.0, 0.0]);
    t.run(
        "elec.panel.add_device",
        json!({"panel_id": panel, "kind": "rcd", "rcd_type": "AC"}),
    );
    t.run(
        "elec.panel.add_device",
        json!({"panel_id": panel, "kind": "rcd", "rcd_type": "A", "rating_a": 63.0}),
    );
    for _ in 0..4 {
        t.circuit(&panel, "sockets", &[]);
    }
    for _ in 0..3 {
        t.circuit(&panel, "lighting", &[]);
    }
    t.circuit(&panel, "cooking", &[]);
    let prot = t.bom(json!({}))["protections"].clone();
    let list = prot.as_array().unwrap();
    let rcds: Vec<&Value> = list.iter().filter(|p| p["kind"] == "rcd").collect();
    assert_eq!(rcds.len(), 2);
    assert!(rcds
        .iter()
        .any(|p| p["rcd_type"] == "AC" && p["rating_a"] == 40.0 && p["sensitivity_ma"] == 30));
    assert!(rcds
        .iter()
        .any(|p| p["rcd_type"] == "A" && p["rating_a"] == 63.0));
    let breakers: Vec<(f64, u64)> = list
        .iter()
        .filter(|p| p["kind"] == "breaker")
        .map(|p| (p["rating_a"].as_f64().unwrap(), p["qty"].as_u64().unwrap()))
        .collect();
    assert_eq!(breakers.iter().map(|b| b.1).sum::<u64>(), 8);
    assert_eq!(breakers, vec![(16.0, 3), (20.0, 4), (32.0, 1)]);
}

/// REQ-04 : prise à 6 m en ligne droite du tableau, facteur 1,3 → 7,8 m ; chaînage dans l'ordre
/// du circuit ; facteur inférieur à 1 refusé.
#[test]
fn req04_cables() {
    let mut t = T::bare();
    let panel = t.panel([0.0, 0.0]);
    let s = t.place("socket", [6000.0, 0.0]);
    t.circuit(&panel, "sockets", &[s]);
    let b = t.bom(json!({"cable_factor": 1.3}));
    assert_eq!(
        b["cables"],
        json!([{"section_mm2": 2.5, "length_mm": 7800.0}])
    );
    assert_eq!(b["circuit_cables"][0]["number"], 1);

    // Deuxième prise 2 m plus loin puis 1 m au-dessus : chaînage (6 + 2 + 1) × 1 = 9 m.
    let s2 = t.place("socket", [8000.0, 1000.0]);
    let c1 = b["circuit_cables"][0]["circuit_id"].clone();
    t.run(
        "elec.circuit.assign",
        json!({"circuit_id": c1, "device_ids": [s2]}),
    );
    let b = t.bom(json!({"cable_factor": 1.0}));
    assert_eq!(b["cables"][0]["length_mm"], 9000.0);
    // Défaut 1,3.
    let b = t.bom(json!({}));
    assert_eq!(b["cable_factor"], 1.3);
    assert_eq!(b["cables"][0]["length_mm"], 11_700.0);

    // Sections additionnées par section.
    let l = t.place("ceiling_light", [0.0, 3000.0]);
    t.circuit(&panel, "lighting", &[l]);
    let b = t.bom(json!({"cable_factor": 1.0}));
    assert_eq!(
        b["cables"],
        json!([{"section_mm2": 1.5, "length_mm": 3000.0}, {"section_mm2": 2.5, "length_mm": 9000.0}])
    );

    let e = t
        .exec("elec.bom", json!({"cable_factor": 0.8}))
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

/// REQ-05 : `takeoff.compute` donne les lignes de câble et de protection du lot électricité.
#[test]
fn req05_metres() {
    let mut t = T::bare();
    let panel = t.panel([0.0, 0.0]);
    t.run(
        "elec.panel.add_device",
        json!({"panel_id": panel, "kind": "rcd", "rcd_type": "A"}),
    );
    let s = t.place("socket", [6000.0, 0.0]);
    t.circuit(&panel, "sockets", &[s]);
    let out = t.run("takeoff.compute", json!({}));
    let lines = out["lines"].as_array().unwrap();
    let cable = lines
        .iter()
        .find(|l| l["category"] == "electrical_cable")
        .unwrap();
    assert_eq!(cable["trade"], "electrical");
    assert_eq!(cable["unit"], "ml");
    assert_eq!(cable["quantity"], 7.8);
    assert_eq!(cable["kind"], "cable_2p5mm2");
    let prot: Vec<&str> = lines
        .iter()
        .filter(|l| l["category"] == "electrical_protection")
        .map(|l| l["kind"].as_str().unwrap())
        .collect();
    assert_eq!(prot, vec!["rcd_a_30ma_40a", "breaker_20a"]);
    assert!(lines
        .iter()
        .any(|l| l["category"] == "electrical" && l["kind"] == "socket"));
    let rules = t.run("takeoff.rules", json!({}));
    assert!(rules["rules"]
        .as_array()
        .unwrap()
        .iter()
        .any(|r| r["category"] == "electrical_cable"));
}

/// REQ-06 : la nomenclature d'appareils électriques est disponible, avec la colonne circuit.
#[test]
fn req06_nomenclature() {
    let mut t = T::bare();
    let panel = t.panel([0.0, 0.0]);
    let s = t.place("socket", [6000.0, 0.0]);
    t.place("socket", [7000.0, 0.0]);
    t.circuit(&panel, "sockets", &[s]);
    let cats = t.run("schedule.categories", json!({}));
    assert!(cats["categories"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["category"] == "electrical"));
    let id = t.run(
        "schedule.create",
        json!({"category": "electrical", "columns": [{"prop": "kind"}, {"prop": "circuit"}]}),
    )["schedule_id"]
        .clone();
    let tab = t.run("schedule.compute", json!({"schedule_id": id}));
    let circuits: Vec<&str> = tab["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["values"][1].as_str().unwrap())
        .collect();
    assert_eq!(circuits, vec!["1", ""]);
    assert_eq!(tab["columns"][1]["label"], "Circuit");
}

/// Lecture seule : l'historique ne bouge pas.
#[test]
fn lecture_seule() {
    let mut t = T::bare();
    t.place("socket", [0.0, 0.0]);
    let before = t.ws.docs[&t.doc].project.clone();
    t.bom(json!({"group_by": "room"}));
    assert_eq!(t.ws.docs[&t.doc].project, before);
}
