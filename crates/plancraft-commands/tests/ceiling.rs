//! Tests de la story S04.4 : plafonds rampants (tableau « Vérification »).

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

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn bbox(rings: &Value) -> [f64; 4] {
    let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for ring in rings.as_array().unwrap() {
        for q in ring.as_array().unwrap() {
            let (x, y) = (q[0].as_f64().unwrap(), q[1].as_f64().unwrap());
            b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
        }
    }
    b
}

impl T {
    /// Combles 5000 × 4000 (intérieur), murs de 200 ; renvoie la pièce.
    fn attic(&mut self) -> Value {
        let l0 = self.l0.clone();
        self.run(
            "wall.create",
            json!({"level_id": l0, "points": [[-100, -100], [5100, -100], [5100, 4100], [-100, 4100]], "closed": true, "thickness": 200}),
        );
        self.run("room.list", json!({}))["rooms"][0]["room_id"].clone()
    }
    fn h(&mut self, room: &Value, x: f64, y: f64) -> f64 {
        self.run(
            "ceiling.height_at",
            json!({"room_id": room, "point": [x, y]}),
        )["height"]
            .as_f64()
            .unwrap()
    }
    /// Rampant REQ-02 : bas 1000 le long de y = 0, haut 2600 à 4000.
    fn ramp(&mut self, room: &Value) -> Value {
        self.run(
            "ceiling.set",
            json!({"room_id": room, "planes": [{"low_line": [[0, 0], [5000, 0]], "low_height": 1000, "high_height": 2600, "high_line_offset": 4000}]}),
        )
    }
}

#[test]
fn req01_plafond_plat_du_niveau() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    t.run(
        "level.update",
        json!({"level_id": l0, "storey_height": 2500}),
    );
    let room = t.attic();
    for (x, y) in [(10.0, 10.0), (2500.0, 2000.0), (4990.0, 3990.0)] {
        assert_eq!(t.h(&room, x, y), 2500.0);
    }
}

#[test]
fn req02_req06_rampant_par_deux_hauteurs() {
    let mut t = T::new();
    let room = t.attic();
    let out = t.ramp(&room);
    assert!(close(out["min_height"].as_f64().unwrap(), 1000.0));
    assert!(close(out["max_height"].as_f64().unwrap(), 2600.0));
    assert!(close(t.h(&room, 2500.0, 2000.0), 1800.0));
    assert!(close(t.h(&room, 100.0, 0.0), 1000.0));
    // Hors de la pièce (REQ-06).
    let e = t
        .exec(
            "ceiling.height_at",
            json!({"room_id": room, "point": [6000, 2000]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "point_outside_room");
    // Annuler remet le plafond plat.
    t.run("history.undo", json!({}));
    assert_eq!(t.h(&room, 2500.0, 2000.0), 2700.0);
    t.run("history.redo", json!({}));
    assert!(close(t.h(&room, 2500.0, 2000.0), 1800.0));
}

#[test]
fn req03_rampant_par_pente() {
    let mut t = T::new();
    let room = t.attic();
    t.run(
        "ceiling.set",
        json!({"room_id": room, "planes": [{"low_line": [[0, 0], [5000, 0]], "low_height": 1000, "slope_deg": 45}]}),
    );
    assert!(close(t.h(&room, 1000.0, 500.0), 1500.0));
}

#[test]
fn req04_deux_pans_symetriques() {
    let mut t = T::new();
    let room = t.attic();
    // Bas 1000 sur les longs côtés, pente 45° : faîtage au milieu (y = 2000), 3000.
    let out = t.run(
        "ceiling.set",
        json!({"room_id": room, "planes": [
            {"low_line": [[0, 0], [5000, 0]], "low_height": 1000, "slope_deg": 45},
            {"low_line": [[5000, 4000], [0, 4000]], "low_height": 1000, "slope_deg": 45}
        ]}),
    );
    assert!(close(out["max_height"].as_f64().unwrap(), 3000.0));
    assert!(close(t.h(&room, 2500.0, 2000.0), 3000.0));
    assert!(close(t.h(&room, 2500.0, 500.0), 1500.0));
    assert!(close(t.h(&room, 2500.0, 3500.0), 1500.0));
    assert!(close(
        t.h(&room, 2500.0, 1000.0),
        t.h(&room, 2500.0, 3000.0)
    ));
}

#[test]
fn req05_partie_plate() {
    let mut t = T::new();
    let room = t.attic();
    let out = t.run(
        "ceiling.set",
        json!({"room_id": room, "max_height": 2300, "planes": [{"low_line": [[0, 0], [5000, 0]], "low_height": 1000, "high_height": 2600, "high_line_offset": 4000}]}),
    );
    assert_eq!(out["max_height"], json!(2300.0));
    for y in [0.0, 1000.0, 2000.0, 3000.0, 3250.0, 3999.0] {
        assert!(t.h(&room, 2500.0, y) <= 2300.0);
    }
    assert_eq!(t.h(&room, 2500.0, 3999.0), 2300.0);
}

#[test]
fn req07_req09_zone_sous_le_seuil() {
    let mut t = T::new();
    let room = t.attic();
    t.ramp(&room);
    let out = t.run("ceiling.below", json!({"room_id": room}));
    // Seuil du référentiel (règle française, non vérifiée).
    assert_eq!(out["threshold"], json!(1800.0));
    assert_eq!(out["rule_id"], json!("fr.surface.habitable"));
    assert_eq!(
        out["warnings"],
        json!([{"code": "rule_unverified", "rule_id": "fr.surface.habitable"}])
    );
    let b = bbox(&out["polygon"]);
    for (got, want) in b.iter().zip([0.0, 0.0, 5000.0, 2000.0]) {
        assert!((got - want).abs() < 1e-6, "{b:?}");
    }
    assert!((out["area"].as_f64().unwrap() - 10_000_000.0).abs() < 1.0);
    // Même polygone pour un appelant qui donne le seuil (S05.2, S05.6).
    let same = t.run("ceiling.below", json!({"room_id": room, "threshold": 1800}));
    assert_eq!(same["polygon"], out["polygon"]);
    // Plafond plat de 2700 : rien sous 1800, toute la pièce sous 3000.
    t.run("ceiling.set", json!({"room_id": room, "planes": []}));
    assert_eq!(
        t.run("ceiling.below", json!({"room_id": room}))["polygon"],
        json!([])
    );
    let all = t.run("ceiling.below", json!({"room_id": room, "threshold": 3000}));
    assert!((all["area"].as_f64().unwrap() - 20_000_000.0).abs() < 1.0);
}

#[test]
fn req07_deux_pans_zone_sur_les_deux_bords() {
    let mut t = T::new();
    let room = t.attic();
    t.run(
        "ceiling.set",
        json!({"room_id": room, "planes": [
            {"low_line": [[0, 0], [5000, 0]], "low_height": 1000, "slope_deg": 45},
            {"low_line": [[5000, 4000], [0, 4000]], "low_height": 1000, "slope_deg": 45}
        ]}),
    );
    let out = t.run("ceiling.below", json!({"room_id": room, "threshold": 1800}));
    // Deux bandes de 800 de large le long des longs côtés.
    assert!((out["area"].as_f64().unwrap() - 2.0 * 5000.0 * 800.0).abs() < 1.0);
}

#[test]
fn req10_valeurs_refusees() {
    let mut t = T::new();
    let room = t.attic();
    let line = json!([[0, 0], [5000, 0]]);
    for (plane, field) in [
        (
            json!({"low_line": line, "low_height": 1000, "slope_deg": 95}),
            "/planes/0/slope_deg",
        ),
        (
            json!({"low_line": line, "low_height": 1000, "slope_deg": -5}),
            "/planes/0/slope_deg",
        ),
        (
            json!({"low_line": line, "low_height": -10, "slope_deg": 30}),
            "/planes/0/low_height",
        ),
        (
            json!({"low_line": line, "low_height": 1000, "high_height": -1, "high_line_offset": 100}),
            "/planes/0/high_height",
        ),
        (
            json!({"low_line": line, "low_height": 1000}),
            "/planes/0/slope_deg",
        ),
        (
            json!({"low_line": [[0, 0], [0, 0]], "low_height": 1000, "slope_deg": 30}),
            "/planes/0/low_line",
        ),
    ] {
        let e = t
            .exec("ceiling.set", json!({"room_id": room, "planes": [plane]}))
            .unwrap_err();
        assert_eq!(
            (e.code.as_str(), e.path.as_str()),
            ("invalid_input", field),
            "{plane}"
        );
    }
    let e = t
        .exec(
            "ceiling.set",
            json!({"room_id": room, "planes": [], "max_height": -1}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    let e = t
        .exec(
            "ceiling.set",
            json!({"room_id": t.l0.clone(), "planes": []}),
        )
        .unwrap_err();
    assert_eq!(e.code, "room_not_found");
}

#[test]
fn plafond_garde_quand_les_murs_bougent() {
    let mut t = T::new();
    let room = t.attic();
    t.ramp(&room);
    let l0 = t.l0.clone();
    t.run(
        "partition.create",
        json!({"level_id": l0, "points": [[4000, 0], [4000, 4000]]}),
    );
    // La grande partie garde son identifiant et son plafond.
    assert!(close(t.h(&room, 2000.0, 2000.0), 1800.0));
}
