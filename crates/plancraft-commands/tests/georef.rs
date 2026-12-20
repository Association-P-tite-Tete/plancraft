//! S12.13 : géoréférence (réglage, système proposé par pays, code inconnu, annulation, écriture
//! IFC par `IfcMapConversion` et `IfcProjectedCRS`).

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use plancraft_commands::{georef, registry, CommandError, Env, IoError, Registry, Workspace};
use serde_json::{json, Value};

#[derive(Default)]
struct Files(Mutex<HashMap<String, Vec<u8>>>);

struct TestEnv {
    counter: AtomicU64,
    files: Arc<Files>,
}

impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        1_796_651_100_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        let mut b = [0u8; 10];
        b[2..].copy_from_slice(&self.counter.fetch_add(1, Ordering::SeqCst).to_be_bytes());
        b
    }
    fn write_file_atomic(&self, path: &str, bytes: &[u8]) -> Result<(), IoError> {
        self.files
            .0
            .lock()
            .unwrap()
            .insert(path.to_owned(), bytes.to_vec());
        Ok(())
    }
}

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    files: Arc<Files>,
    doc: String,
}

impl T {
    fn new() -> Self {
        let files = Arc::new(Files::default());
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv {
            counter: AtomicU64::new(1),
            files: files.clone(),
        }));
        let doc = reg
            .execute("project.new", json!({"name": "Maison"}), &mut ws)
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        Self {
            reg,
            ws,
            files,
            doc,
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

    fn lambert(&mut self) -> Value {
        self.ok(
            "site.georef.set",
            json!({"crs": "EPSG:2154", "base_point": {"e": 651200.5, "n": 6862300.25, "h": 35.2}, "grid_north_deg": 12}),
        )
    }
}

#[test]
fn req01_reglage_enregistre() {
    let mut t = T::new();
    let out = t.lambert();
    assert_eq!(out["georef"]["crs"], "EPSG:2154");
    assert_eq!(out["georef"]["grid_north_deg"], json!(12.0));
    let g = t.ok("site.georef.get", json!({}));
    assert_eq!(
        g["georef"]["base_point"],
        json!({"e": 651200.5, "n": 6862300.25, "h": 35.2})
    );
    assert!(g.get("suggested").is_none());
    // Une seule position géographique : `site.geo` (comme l'import cadastre), altitude au
    // niveau 0 ; le nord géographique du terrain n'est pas touché.
    let site = &t.ws.docs[&t.doc].project.site;
    assert_eq!(
        site.geo,
        Some(plancraft_model::GeoReference {
            crs: "EPSG:2154".into(),
            origin: [651_200_500.0, 6_862_300_250.0],
            grid_north_deg: Some(12.0),
        })
    );
    assert_eq!(site.level0_ngf, Some(35_200.0));
    assert_eq!(site.north_deg, None);
    // Casse indifférente ; angle ramené dans [0, 360).
    let out = t.ok(
        "site.georef.set",
        json!({"crs": "epsg:3946", "base_point": {"e": 1, "n": 2}, "grid_north_deg": -10}),
    );
    assert_eq!(out["georef"]["crs"], "EPSG:3946");
    assert_eq!(out["georef"]["grid_north_deg"], json!(350.0));
}

/// Une position posée par l'import cadastre (S20.2), sans orientation, se lit comme une
/// géoréférence qui suit le quadrillage.
#[test]
fn position_du_cadastre_lue() {
    let mut t = T::new();
    t.ws.docs.get_mut(&t.doc).unwrap().project.site.geo = Some(plancraft_model::GeoReference {
        crs: "EPSG:2154".into(),
        origin: [851_000_000.0, 6_695_000_000.0],
        grid_north_deg: None,
    });
    let g = t.ok("site.georef.get", json!({}));
    assert_eq!(
        g["georef"],
        json!({"crs": "EPSG:2154", "base_point": {"e": 851000.0, "n": 6695000.0}, "grid_north_deg": 0.0})
    );
    assert!(g.get("suggested").is_none());
}

#[test]
fn req02_systeme_propose_par_pays() {
    let mut t = T::new();
    let g = t.ok("site.georef.get", json!({}));
    assert!(g.get("georef").is_none());
    assert_eq!(g["suggested"]["code"], "EPSG:2154", "{g}");
    assert_eq!(g["suggested"]["name"], "RGF93 v1 / Lambert-93");
    assert!(g["supported"].as_array().unwrap().len() >= 10);
    // Autres pays : le système national d'après la juridiction du projet.
    let mut p = t.ws.docs[&t.doc].project.clone();
    for (j, code) in [
        ("CH", "EPSG:2056"),
        ("BE", "EPSG:31370"),
        ("fr-75", "EPSG:2154"),
    ] {
        p.locale.jurisdiction = j.into();
        assert_eq!(
            georef::default_for(&p).map(|c| c.code.as_str()),
            Some(code),
            "{j}"
        );
    }
}

#[test]
fn req06_code_inconnu() {
    let mut t = T::new();
    let e = t
        .run(
            "site.georef.set",
            json!({"crs": "EPSG:99999", "base_point": {"e": 0, "n": 0}, "grid_north_deg": 0}),
        )
        .unwrap_err();
    assert_eq!(e.code, "unknown_crs");
    assert_eq!(e.path, "/crs");
    let e = t
        .run(
            "site.georef.set",
            json!({"crs": "EPSG:2154", "base_point": {"e": 0, "n": 0}, "grid_north_deg": 400}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

#[test]
fn req07_annulation() {
    let mut t = T::new();
    t.lambert();
    t.ok(
        "site.georef.set",
        json!({"crs": "EPSG:3946", "base_point": {"e": 1, "n": 2}, "grid_north_deg": 0}),
    );
    t.ok("history.undo", json!({}));
    let g = t.ok("site.georef.get", json!({}));
    assert_eq!(g["georef"]["crs"], "EPSG:2154");
    assert_eq!(t.ok("site.get", json!({}))["level0_ngf_m"], json!(35.2));
    t.ok("history.undo", json!({}));
    assert!(t.ok("site.georef.get", json!({})).get("georef").is_none());
    t.ok("history.redo", json!({}));
    assert_eq!(
        t.ok("site.georef.get", json!({}))["georef"]["crs"],
        "EPSG:2154"
    );
}

#[test]
fn req03_ifc_map_conversion() {
    let mut t = T::new();
    let level = t.ws.docs[&t.doc].project.levels[0].id.to_string();
    t.ok(
        "wall.create",
        json!({"level_id": level, "points": [[0, 0], [5000, 0]], "thickness": 200}),
    );
    t.lambert();
    t.ok("export.ifc", json!({"path": "/m.ifc"}));
    let text = String::from_utf8(t.files.0.lock().unwrap()["/m.ifc"].clone()).unwrap();
    std::fs::create_dir_all(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/tmp")).unwrap();
    std::fs::write(
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../target/tmp/plancraft-georef.ifc"
        ),
        &text,
    )
    .unwrap();
    let crs = text
        .lines()
        .find(|l| l.contains("IFCPROJECTEDCRS("))
        .expect("IfcProjectedCRS");
    assert!(
        crs.contains("('EPSG:2154','RGF93 v1 / Lambert-93','RGF93',$,$,$,#"),
        "{crs}"
    );
    let conv = text
        .lines()
        .find(|l| l.contains("IFCMAPCONVERSION("))
        .expect("IfcMapConversion");
    // Source : le contexte « Model » ; cible : le système ; décalage en mètres ; axe X tourné
    // du nord ; échelle mm → m.
    let ctx = text
        .lines()
        .find(|l| l.contains("IFCGEOMETRICREPRESENTATIONCONTEXT("))
        .unwrap()
        .split('=')
        .next()
        .unwrap();
    assert!(conv.contains(&format!("({ctx},")), "{conv}");
    assert!(conv.contains(",651200.5,6862300.25,35.2,"), "{conv}");
    let (sin, cos) = 12f64.to_radians().sin_cos();
    let args: Vec<&str> = conv
        .split_once('(')
        .unwrap()
        .1
        .trim_end_matches(");")
        .split(',')
        .collect();
    assert!(
        (args[5].parse::<f64>().unwrap() - cos).abs() < 1e-6,
        "{conv}"
    );
    assert!(
        (args[6].parse::<f64>().unwrap() - sin).abs() < 1e-6,
        "{conv}"
    );
    assert!(
        (args[7].parse::<f64>().unwrap() - 0.001).abs() < 1e-12,
        "{conv}"
    );
}
