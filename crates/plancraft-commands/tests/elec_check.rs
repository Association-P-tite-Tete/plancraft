//! Tests de la story S08.4 : contrôle de l'installation électrique (tableau « Vérification »).
//! Les règles du pack France (S18.5) sont non vérifiées : chaque rapport porte `rule_unverified`.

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
    fn date(&mut self, d: &str) {
        self.run("project.regulatory.set", json!({"reference_date": d}));
    }
    /// Pièce intérieure `w` × `h` mm à partir de (`x0`, 0), d'usage `usage` ; rend son id.
    fn room(&mut self, x0: f64, w: f64, h: f64, usage: &str) -> Value {
        let l0 = self.l0.clone();
        self.run(
            "wall.create",
            json!({"level_id": l0, "points": [[x0 - 100.0, -100], [x0 + w + 100.0, -100], [x0 + w + 100.0, h + 100.0], [x0 - 100.0, h + 100.0]], "closed": true, "thickness": 200}),
        );
        let rooms = self.run("room.list", json!({}))["rooms"].clone();
        let id = rooms[0]["room_id"].clone();
        self.run("room.update", json!({"room_id": id, "usage": usage}));
        id
    }
    fn place(&mut self, kind: &str, point: [f64; 2]) -> Value {
        let l0 = self.l0.clone();
        self.run(
            "elec.place",
            json!({"level_id": l0, "kind": kind, "point": point}),
        )["device_id"]
            .clone()
    }
    fn place_n(
        &mut self,
        kind: &str,
        point: [f64; 2],
        quantity: u32,
        height: Option<f64>,
    ) -> Value {
        let id = self.place(kind, point);
        let mut u = json!({"device_id": id, "quantity": quantity});
        if let Some(h) = height {
            u["height"] = h.into();
        }
        self.run("elec.update", u);
        id
    }
    fn check(&mut self) -> Value {
        self.run("elec.check", json!({}))
    }
}

fn find<'a>(c: &'a Value, key: &str) -> Vec<&'a Value> {
    c["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["key"] == key)
        .collect()
}

/// REQ-01, REQ-02, REQ-06 : chambre avec 2 prises → écart trouvé 2, exigé 3, avec la règle.
#[test]
fn req01_req02_req06_chambre() {
    let mut t = T::new();
    let room = t.room(0.0, 3000.0, 3000.0, "bedroom");
    t.place("socket", [1000.0, 1500.0]);
    t.place("socket", [2000.0, 1500.0]);
    t.place("ceiling_light", [1500.0, 1500.0]);
    t.place("switch", [1500.0, 1000.0]);
    let c = t.check();
    let f = find(&c, "sockets");
    assert_eq!(f.len(), 1);
    assert_eq!(f[0]["rule_id"], "fr.electrical.rooms");
    assert_eq!(f[0]["room_id"], room);
    assert_eq!(f[0]["found"], 2.0);
    assert_eq!(f[0]["required"], 3.0);
    assert_eq!(f[0]["message_key"], "elec-check-finding-sockets");
    assert!(find(&c, "lights").is_empty());
    assert!(find(&c, "controls").is_empty());
    t.place("socket", [1500.0, 2000.0]);
    assert!(find(&t.check(), "sockets").is_empty());
}

/// REQ-02 : pièce sans point lumineux ni commande ; cuisine avec prises du plan de travail.
#[test]
fn req02_points_lumineux_et_cuisine() {
    let mut t = T::new();
    t.room(0.0, 3000.0, 3000.0, "kitchen");
    for i in 0..4 {
        t.place("socket", [800.0 + 400.0 * i as f64, 1500.0]);
    }
    let c = t.check();
    assert_eq!(find(&c, "lights")[0]["required"], 1.0);
    assert_eq!(find(&c, "controls")[0]["found"], 0.0);
    let s = find(&c, "sockets");
    assert_eq!(
        (s[0]["found"].clone(), s[0]["required"].clone()),
        (json!(4.0), json!(6.0))
    );
    let w = find(&c, "worktop_sockets");
    assert_eq!(
        (w[0]["found"].clone(), w[0]["required"].clone()),
        (json!(0.0), json!(4.0))
    );
    t.place_n("socket", [1000.0, 2200.0], 4, Some(1100.0));
    let c = t.check();
    assert!(find(&c, "worktop_sockets").is_empty());
    assert!(find(&c, "sockets").is_empty());
}

/// REQ-03 : plaque de cuisson sans circuit dédié → écart ; sur son circuit de cuisson → aucun.
#[test]
fn req03_circuit_specialise() {
    let mut t = T::new();
    t.room(0.0, 3000.0, 3000.0, "kitchen");
    let hob = t.place("hob", [1500.0, 1500.0]);
    let c = t.check();
    let f = find(&c, "dedicated_circuit");
    assert_eq!(f.len(), 1);
    assert_eq!(f[0]["device_id"], hob);
    assert_eq!(f[0]["rule_id"], "fr.electrical.dedicated");
    let l0 = t.l0.clone();
    let panel = t.run(
        "elec.panel.create",
        json!({"level_id": l0, "point": [600, 600]}),
    )["panel_id"]
        .clone();
    let cooking = t.run(
        "elec.circuit.create",
        json!({"panel_id": panel, "usage": "cooking"}),
    )["circuit_id"]
        .clone();
    t.run(
        "elec.circuit.assign",
        json!({"circuit_id": cooking, "device_ids": [hob]}),
    );
    let c = t.check();
    assert!(find(&c, "dedicated_circuit").is_empty());
    // Un seul circuit spécialisé quand 4 sont demandés.
    let d = find(&c, "dedicated_circuits");
    assert_eq!(
        (d[0]["found"].clone(), d[0]["required"].clone()),
        (json!(1.0), json!(4.0))
    );
}

/// REQ-04 : circuit de 10 prises (édition 2002 : 8 au plus) → écart ; calibre trop fort.
#[test]
fn req04_points_par_circuit_et_calibre() {
    let mut t = T::new();
    t.date("2023-05-01");
    t.room(0.0, 6000.0, 3000.0, "office");
    let ids: Vec<Value> = (0..10)
        .map(|i| t.place("socket", [700.0 + 500.0 * i as f64, 1500.0]))
        .collect();
    let l0 = t.l0.clone();
    let panel = t.run(
        "elec.panel.create",
        json!({"level_id": l0, "point": [600, 600]}),
    )["panel_id"]
        .clone();
    let circuit = t.run(
        "elec.circuit.create",
        json!({"panel_id": panel, "usage": "sockets", "breaker_a": 32}),
    )["circuit_id"]
        .clone();
    t.run(
        "elec.circuit.assign",
        json!({"circuit_id": circuit, "device_ids": ids}),
    );
    let c = t.check();
    let f = find(&c, "points_per_circuit");
    assert_eq!(f.len(), 1);
    assert_eq!(f[0]["circuit_id"], circuit);
    assert_eq!(
        (f[0]["found"].clone(), f[0]["required"].clone()),
        (json!(10.0), json!(8.0))
    );
    assert_eq!(f[0]["rule_id"], "fr.electrical.circuits");
    let b = find(&c, "breaker");
    assert_eq!(
        (b[0]["found"].clone(), b[0]["required"].clone()),
        (json!(32.0), json!(20.0))
    );
    // Différentiels : aucun quand 2 sont demandés.
    assert_eq!(find(&c, "rcd_count")[0]["required"], 2.0);
}

/// REQ-05 : la date de référence choisit l'édition.
#[test]
fn req05_edition_selon_la_date() {
    let mut t = T::new();
    t.room(0.0, 3000.0, 3000.0, "bedroom");
    let e2026 = t.check()["edition"].clone();
    t.date("2023-05-01");
    let c = t.check();
    assert_ne!(c["edition"], e2026);
    assert!(c["edition"].as_str().unwrap().contains("2002"));
    assert!(e2026.as_str().unwrap().contains("2024"));
    assert_eq!(c["date"], "2023-05-01");
}

/// REQ-08 : règles non vérifiées signalées.
#[test]
fn req08_regle_non_verifiee() {
    let mut t = T::new();
    t.room(0.0, 3000.0, 3000.0, "bedroom");
    let c = t.check();
    let w: Vec<&str> = c["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|w| w["code"] == "rule_unverified")
        .map(|w| w["rule_id"].as_str().unwrap())
        .collect();
    assert!(w.contains(&"fr.electrical.rooms"), "{w:?}");
    assert_eq!(
        c["rule_ids"],
        json!([
            "fr.electrical.rooms",
            "fr.electrical.dedicated",
            "fr.electrical.circuits",
            "fr.electrical.installation"
        ])
    );
}

/// REQ-09 : séjour avec 2 blocs doubles et 1 bloc triple → 2024 : 7 prises ; 2002 : 4 prises.
#[test]
fn req09_decompte_des_blocs() {
    let mut t = T::new();
    // Séjour de 6 × 5 = 30 m² : 2024 → 7 exigées ; 2002 → 8 exigées.
    t.room(0.0, 6000.0, 5000.0, "living");
    t.place_n("socket", [1000.0, 2500.0], 2, None);
    t.place_n("socket", [3000.0, 2500.0], 2, None);
    t.place_n("socket", [5000.0, 2500.0], 3, None);
    let c = t.check();
    assert!(find(&c, "sockets").is_empty(), "{c}");
    t.date("2023-05-01");
    let c = t.check();
    let s = find(&c, "sockets");
    assert_eq!(
        (s[0]["found"].clone(), s[0]["required"].clone()),
        (json!(4.0), json!(8.0))
    );
}

/// Paliers du séjour en 2024 : < 20 m² → 5, 20 à 24 → 6, 24 à 28 → 7, au-delà → 7.
#[test]
fn paliers_du_sejour() {
    for (w, required) in [(4900.0, 5.0), (5000.0, 6.0), (6000.0, 7.0), (8000.0, 7.0)] {
        let mut t = T::new();
        t.room(0.0, w, 4000.0, "living");
        let c = t.check();
        let s = find(&c, "sockets");
        assert_eq!(
            s[0]["required"],
            required,
            "séjour de {} m²",
            w * 4.0 / 1000.0
        );
    }
}

/// Niveau inconnu refusé ; lecture seule.
#[test]
fn niveau_inconnu_et_lecture_seule() {
    let mut t = T::new();
    t.room(0.0, 3000.0, 3000.0, "bedroom");
    let e = t
        .exec(
            "elec.check",
            json!({"level_id": "01900000-0000-7000-8000-0000000000ff"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "level_not_found");
    let before = t.ws.docs[&t.doc].project.clone();
    let l0 = t.l0.clone();
    t.run("elec.check", json!({"level_id": l0}));
    assert_eq!(t.ws.docs[&t.doc].project, before);
}
