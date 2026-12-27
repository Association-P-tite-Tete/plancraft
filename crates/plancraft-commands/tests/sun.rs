//! S06.8 : géolocalisation et ensoleillement (position, fuseau, soleil, nuit, refus,
//! annulation).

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
        Self { reg, ws, doc }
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

    fn err(&mut self, name: &str, input: Value) -> CommandError {
        self.run(name, input).expect_err(name)
    }

    fn site(&mut self) -> Value {
        self.ok("site.get", json!({}))
    }
}

fn close(v: &Value, expected: f64, tol: f64) -> bool {
    (v.as_f64().unwrap() - expected).abs() < tol
}

/// REQ-01 : Dijon 47,32 / 5,04, fuseau Europe/Paris déduit ; fuseau donné ; annulation.
#[test]
fn s06_8_req01_position() {
    let mut t = T::new();
    let out = t.ok("site.set_location", json!({"lat": 47.32, "lon": 5.04}));
    assert_eq!(
        out,
        json!({"lat": 47.32, "lon": 5.04, "timezone": "Europe/Paris"})
    );
    assert_eq!(t.site()["location"]["timezone"], "Europe/Paris");
    assert_eq!(t.site()["timezone_manual"], false);
    let out = t.ok(
        "site.set_location",
        json!({"lat": 45.5, "lon": -73.57, "timezone": "America/Toronto"}),
    );
    assert_eq!(out["timezone"], "America/Toronto");
    assert_eq!(t.site()["timezone_manual"], true);
    t.ok("history.undo", json!({}));
    assert_eq!(t.site()["location"]["lat"], 47.32);
    t.ok("history.undo", json!({}));
    assert!(t.site()["location"].is_null());
}

/// REQ-07 : latitude ou longitude hors bornes, fuseau inconnu.
#[test]
fn s06_8_req07_position_invalide() {
    let mut t = T::new();
    for (input, at) in [
        (json!({"lat": 95.0, "lon": 5.0}), "/lat"),
        (json!({"lat": -90.5, "lon": 5.0}), "/lat"),
        (json!({"lat": 47.0, "lon": 181.0}), "/lon"),
        (
            json!({"lat": 47.0, "lon": 5.0, "timezone": "Europe/Dijon"}),
            "/timezone",
        ),
    ] {
        let e = t.err("site.set_location", input);
        assert_eq!(e.code, "invalid_location");
        assert_eq!(e.path, at);
    }
    assert!(t.site()["location"].is_null());
}

/// REQ-02 : 21 juin, 14 h locale (12 h UTC) à Dijon : azimut et hauteur, nord du projet.
#[test]
fn s06_8_req02_soleil() {
    let mut t = T::new();
    assert_eq!(
        t.err("sun.set", json!({"datetime": "2026-06-21T14:00"}))
            .code,
        "location_missing"
    );
    t.ok("site.set_location", json!({"lat": 47.32, "lon": 5.04}));
    t.ok("site.set_north", json!({"angle_deg": 30}));
    let out = t.ok("sun.set", json!({"datetime": "2026-06-21T14:00"}));
    // Référence SPA du NREL : azimut 190,3°, hauteur 65,8°.
    assert!(close(&out["azimuth_deg"], 190.335, 0.5), "{out}");
    assert!(close(&out["elevation_deg"], 65.844, 0.5), "{out}");
    assert!(close(&out["plan_bearing_deg"], 220.335, 0.5), "{out}");
    assert_eq!(out["datetime"], "2026-06-21T14:00:00");
    assert_eq!(out["warnings"], json!([]));
    // Le nord n'a pas bougé.
    assert_eq!(t.site()["north_deg"], 30.0);
    assert_eq!(t.site()["sun"]["datetime"], "2026-06-21T14:00:00");
    let e = t.err("sun.set", json!({"datetime": "21/06/2026"}));
    assert_eq!(e.code, "invalid_input");
    t.ok("history.undo", json!({}));
    assert!(t.site()["sun"].is_null());
}

/// REQ-06 : 23 h en décembre : soleil sous l'horizon.
#[test]
fn s06_8_req06_nuit() {
    let mut t = T::new();
    t.ok("site.set_location", json!({"lat": 47.32, "lon": 5.04}));
    let out = t.ok("sun.set", json!({"datetime": "2026-12-21T23:00"}));
    assert_eq!(out["warnings"], json!([{"code": "sun_below_horizon"}]));
    assert!(out["elevation_deg"].as_f64().unwrap() < 0.0);
}
