//! S20.1 : terrain (parcelle dessinée ou saisie par cotes, fermeture, surface, altitudes, nord,
//! remplacement annulable, polygone invalide).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{registry, CommandError, Env, Registry, Workspace};
use plancraft_model::{read_project, write_project};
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

fn rectangle() -> Value {
    json!({"points": [[0, 0], [20000, 0], [20000, 30000], [0, 30000]]})
}

fn legs(last: f64) -> Value {
    json!({"legs": [
        {"length_mm": 20000, "angle_deg": 0},
        {"length_mm": 30000, "angle_deg": 90},
        {"length_mm": 20000, "angle_deg": 90},
        {"length_mm": last, "angle_deg": 90}
    ]})
}

#[test]
fn req01_req04_rectangle_dessine() {
    let mut t = T::new();
    let out = t.ok("site.parcel.set", rectangle());
    assert!(out["parcel_id"].is_string());
    assert_eq!(out["area_mm2"], json!(600_000_000.0));
    assert_eq!(out["perimeter_mm"], json!(100_000.0));
    let s = t.site();
    assert_eq!(s["parcel"]["id"], out["parcel_id"]);
    assert_eq!(s["parcel"]["area_m2"], json!(600.0));
    assert_eq!(s["parcel"]["perimeter_m"], json!(100.0));
    assert_eq!(s["parcel"]["polygon"][2], json!([20000.0, 30000.0]));
    // Premier point répété en fin : accepté, retiré.
    let out = t.ok(
        "site.parcel.set",
        json!({"points": [[0, 0], [20000, 0], [20000, 30000], [0, 30000], [0, 0]]}),
    );
    assert_eq!(out["area_mm2"], json!(600_000_000.0));
    assert_eq!(t.site()["parcel"]["polygon"].as_array().unwrap().len(), 4);
}

#[test]
fn req02_saisie_par_cotes() {
    let mut t = T::new();
    let out = t.ok("site.parcel.set", legs(30000.0));
    assert_eq!(out["area_mm2"], json!(600_000_000.0));
    assert_eq!(out["perimeter_mm"], json!(100_000.0));
    assert_eq!(
        t.site()["parcel"]["polygon"],
        json!([
            [0.0, 0.0],
            [20000.0, 0.0],
            [20000.0, 30000.0],
            [0.0, 30000.0]
        ])
    );
    // Origine imposée, angles à droite : même rectangle parcouru dans l'autre sens.
    let out = t.ok(
        "site.parcel.set",
        json!({"origin": [1000, 2000], "legs": [
            {"length_mm": 20000, "angle_deg": 0},
            {"length_mm": 30000, "angle_deg": -90},
            {"length_mm": 20000, "angle_deg": -90},
            {"length_mm": 30000, "angle_deg": -90}
        ]}),
    );
    assert_eq!(out["area_mm2"], json!(600_000_000.0));
    assert_eq!(t.site()["parcel"]["polygon"][2], json!([21000.0, -28000.0]));
    // Écart sous la tolérance : contour fermé sur le point de départ.
    let out = t.ok("site.parcel.set", legs(29995.0));
    assert_eq!(out["area_mm2"], json!(600_000_000.0));
}

#[test]
fn req03_contour_non_ferme() {
    let mut t = T::new();
    let e = t.err("site.parcel.set", legs(29950.0));
    assert_eq!(e.code, "parcel_not_closed");
    assert_eq!(e.params["gap_mm"], json!(50.0));
    assert_eq!(e.params["tolerance_mm"], json!(10.0));
    assert_eq!(e.path, "/legs");
    assert!(t.site()["parcel"].is_null());
}

#[test]
fn req05_altitudes_ngf() {
    let mut t = T::new();
    let out = t.ok(
        "site.set_altitude",
        json!({"ground_ngf_m": 245.30, "level0_ngf_m": 245.50}),
    );
    assert_eq!(out, json!({"ground_ngf_m": 245.3, "level0_ngf_m": 245.5}));
    let p = &t.ws.docs[&t.doc].project;
    assert_eq!(p.site.ground_ngf, Some(245_300.0));
    assert_eq!(p.site.level0_ngf, Some(245_500.0));
    // Une seule valeur : l'autre est gardée ; null efface.
    let out = t.ok("site.set_altitude", json!({"level0_ngf_m": 245.6}));
    assert_eq!(out, json!({"ground_ngf_m": 245.3, "level0_ngf_m": 245.6}));
    let out = t.ok("site.set_altitude", json!({"ground_ngf_m": null}));
    assert_eq!(out, json!({"ground_ngf_m": null, "level0_ngf_m": 245.6}));
    t.ok("history.undo", json!({}));
    assert_eq!(t.site()["ground_ngf_m"], json!(245.3));
    // Entrées invalides.
    assert_eq!(t.err("site.set_altitude", json!({})).code, "invalid_input");
    let e = t.err("site.set_altitude", json!({"ground_ngf_m": 12000}));
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("invalid_input", "/ground_ngf_m")
    );
}

#[test]
fn req06_nord() {
    let mut t = T::new();
    assert_eq!(
        t.ok("site.set_north", json!({"angle_deg": 15}))["angle_deg"],
        json!(15.0)
    );
    assert_eq!(t.site()["north_deg"], json!(15.0));
    assert_eq!(
        t.ok("site.set_north", json!({"angle_deg": -90}))["angle_deg"],
        json!(270.0)
    );
    assert_eq!(
        t.ok("site.set_north", json!({"angle_deg": 360}))["angle_deg"],
        json!(0.0)
    );
    let e = t.err("site.set_north", json!({"angle_deg": 400}));
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("invalid_input", "/angle_deg")
    );
    t.ok("history.undo", json!({}));
    assert_eq!(t.site()["north_deg"], json!(270.0));
    t.ok("history.undo", json!({}));
    t.ok("history.undo", json!({}));
    assert!(t.site()["north_deg"].is_null());
}

#[test]
fn req07_remplacement_annulable() {
    let mut t = T::new();
    let first = t.ok("site.parcel.set", rectangle())["parcel_id"].clone();
    let second = t.ok(
        "site.parcel.set",
        json!({"points": [[0, 0], [10000, 0], [10000, 10000]]}),
    )["parcel_id"]
        .clone();
    assert_ne!(first, second);
    let s = t.site();
    assert_eq!(s["parcel"]["id"], second);
    assert_eq!(s["parcel"]["area_m2"], json!(50.0));
    t.ok("history.undo", json!({}));
    let s = t.site();
    assert_eq!(s["parcel"]["id"], first);
    assert_eq!(s["parcel"]["area_m2"], json!(600.0));
    // Rejouer redonne la même parcelle (identifiant enregistré).
    t.ok("history.redo", json!({}));
    assert_eq!(t.site()["parcel"]["id"], second);
    t.ok("history.undo", json!({}));
    t.ok("history.undo", json!({}));
    assert!(t.site()["parcel"].is_null());
}

#[test]
fn req08_polygone_invalide() {
    let mut t = T::new();
    // Polygone en huit.
    let e = t.err(
        "site.parcel.set",
        json!({"points": [[0, 0], [10000, 10000], [10000, 0], [0, 10000]]}),
    );
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("invalid_polygon", "/points")
    );
    // Saisie par cotes qui se recoupe : un huit fermé.
    let e = t.err(
        "site.parcel.set",
        json!({"legs": [
            {"length_mm": 14142.1356, "angle_deg": 45},
            {"length_mm": 10000, "angle_deg": -135},
            {"length_mm": 14142.1356, "angle_deg": -135},
            {"length_mm": 10000, "angle_deg": 135}
        ]}),
    );
    assert_eq!(e.code, "invalid_polygon");
    // Moins de trois points, ni points ni cotes, les deux à la fois.
    assert_eq!(
        t.err("site.parcel.set", json!({"points": [[0, 0], [1000, 0]]}))
            .code,
        "invalid_polygon"
    );
    assert_eq!(t.err("site.parcel.set", json!({})).code, "invalid_input");
    let mut both = rectangle();
    both["legs"] = legs(30000.0)["legs"].clone();
    assert_eq!(t.err("site.parcel.set", both).code, "invalid_input");
    assert!(t.site()["parcel"].is_null());
}

#[test]
fn parcelle_deplacer_un_sommet() {
    let mut t = T::new();
    assert_eq!(
        t.err(
            "site.parcel.update",
            json!({"vertex_index": 0, "point": [0, 0]})
        )
        .code,
        "parcel_not_found"
    );
    t.ok("site.parcel.set", rectangle());
    let out = t.ok(
        "site.parcel.update",
        json!({"vertex_index": 2, "point": [20000, 40000]}),
    );
    // Trapèze : (30 + 40) / 2 × 20 m = 700 m².
    assert_eq!(out["area_mm2"], json!(700_000_000.0));
    // Sommet qui fait recouper le contour.
    let e = t.err(
        "site.parcel.update",
        json!({"vertex_index": 2, "point": [10000, -5000]}),
    );
    assert_eq!(e.code, "invalid_polygon");
    let e = t.err(
        "site.parcel.update",
        json!({"vertex_index": 4, "point": [0, 0]}),
    );
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("invalid_input", "/vertex_index")
    );
    t.ok("history.undo", json!({}));
    assert_eq!(t.site()["parcel"]["area_m2"], json!(600.0));
}

#[test]
fn terrain_enregistre_et_relu() {
    let mut t = T::new();
    t.ok("site.parcel.set", rectangle());
    t.ok("site.set_north", json!({"angle_deg": 15}));
    t.ok(
        "site.set_altitude",
        json!({"ground_ngf_m": 245.3, "level0_ngf_m": 245.5}),
    );
    let p = t.ws.docs[&t.doc].project.clone();
    let bytes = write_project(&p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["site"]["north_deg"], json!(15.0));
    assert_eq!(v["site"]["ground_ngf"], json!(245300.0));
    assert_eq!(read_project(&bytes).unwrap(), p);
    // La géométrie du bâtiment ne change pas.
    assert!(p.levels.iter().all(|l| l.walls.is_empty()));
}
