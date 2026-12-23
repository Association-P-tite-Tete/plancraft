//! S06.8 : lumière et ombres du soleil dans la vue 3D, nuit, étude d'ensoleillement.
//!
//! Les rendus passent par le verrou de `tests/gpu/mod.rs` (lavapipe).

mod gpu;

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::view3d::View3d;
use plancraft_commands::{Env, Progress, Registry, SystemEnv, Workspace};
use plancraft_geom::view3d::Camera3;
use plancraft_model::Project;
use plancraft_render::sunlight::Light;
use plancraft_render::{Adapter, Image};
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

/// Annule la commande longue une fois l'avancement donné dépassé.
struct StopAt(u8, AtomicBool);
impl StopAt {
    fn new(percent: u8) -> Arc<Self> {
        Arc::new(Self(percent, AtomicBool::new(false)))
    }
}
impl Progress for StopAt {
    fn report(&self, percent: u8, _: &str) {
        if percent >= self.0 {
            self.1.store(true, Ordering::SeqCst);
        }
    }
    fn is_cancelled(&self) -> bool {
        self.1.load(Ordering::SeqCst)
    }
}

/// Maison de plain-pied de 8 × 6 m placée à Dijon.
struct House {
    reg: Registry<Workspace>,
    ws: Workspace,
    doc: String,
}

impl House {
    fn new(env: Arc<dyn Env>) -> Self {
        let reg = plancraft_render::command::registry();
        let mut ws = Workspace::new(env);
        let doc = reg
            .execute("project.new", json!({"name": "Maison"}), &mut ws)
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let level = ws.docs[&doc].project.levels[0].id;
        let mut h = Self { reg, ws, doc };
        h.ok(
            "wall.create",
            json!({"level_id": level, "points": [[0, 0], [8000, 0], [8000, 6000], [0, 6000]], "closed": true, "thickness": 200}),
        );
        h.ok("site.set_location", json!({"lat": 47.32, "lon": 5.04}));
        h
    }

    fn ok(&mut self, name: &str, mut input: Value) -> Value {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute(name, input, &mut self.ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output
    }

    fn project(&self) -> &Project {
        &self.ws.docs[&self.doc].project
    }
}

/// Caméra au-dessus de la maison, regard vertical.
fn top() -> Camera3 {
    Camera3 {
        position: [4000.0, 3000.0, 60000.0],
        target: [4000.0, 3000.0, 0.0],
        fov_deg: 40.0,
    }
}

const VP: [u32; 2] = [400, 400];

/// Luminosité (vert) du sol au point `(x, y)` du plan.
fn ground(img: &Image, at: [f64; 2]) -> i32 {
    let [px, py] = top().project(VP, [at[0], at[1], 0.0]).unwrap();
    i32::from(img.pixel(px as u32, py as u32)[1])
}

fn mean(img: &Image) -> f64 {
    let g: u64 = img.rgba.chunks_exact(4).map(|p| u64::from(p[1])).sum();
    g as f64 / (img.rgba.len() / 4) as f64
}

macro_rules! renderer {
    () => {
        match gpu::open(Adapter::Auto) {
            Some(r) => r,
            None => return,
        }
    };
}

/// Sans instant réglé : lumière fixe d'avant (images de référence inchangées).
#[test]
fn s06_8_lumiere_par_defaut() {
    let h = House::new(Arc::new(TestEnv(AtomicU64::new(1))));
    assert_eq!(Light::of(h.project()), Light::default());
}

/// REQ-03 : Dijon, 21 décembre midi : l'ombre portée de la maison pointe au nord du projet ;
/// nord tourné : l'ombre tourne avec lui.
#[test]
fn s06_8_req03_ombre_au_nord() {
    let mut h = House::new(Arc::new(TestEnv(AtomicU64::new(1))));
    let out = h.ok("sun.set", json!({"datetime": "2026-12-21T12:30"}));
    assert_eq!(out["warnings"], json!([]));
    let mut r = renderer!();
    let v = View3d::default();
    let img = r.render_3d_with(h.project(), &v, &top(), VP, true);
    // 2 m au-delà des murs nord et sud : ombre au nord, soleil au sud.
    let (north, south) = (
        ground(&img, [4000.0, 8100.0]),
        ground(&img, [4000.0, -2100.0]),
    );
    assert!(south - north > 25, "nord {north}, sud {south}");
    // Nord du projet à droite de la feuille (+X) : l'ombre part vers +X.
    h.ok("site.set_north", json!({"angle_deg": 90}));
    let img = r.render_3d_with(h.project(), &v, &top(), VP, true);
    let (east, west) = (
        ground(&img, [10100.0, 3000.0]),
        ground(&img, [-2100.0, 3000.0]),
    );
    assert!(west - east > 25, "+X {east}, -X {west}");
}

/// REQ-06 : soleil couché : éclairage de nuit, plus sombre et sans ombre portée.
#[test]
fn s06_8_req06_eclairage_de_nuit() {
    let mut h = House::new(Arc::new(TestEnv(AtomicU64::new(1))));
    h.ok("sun.set", json!({"datetime": "2026-12-21T12:30"}));
    let mut r = renderer!();
    let v = View3d::default();
    let day = r.render_3d_with(h.project(), &v, &top(), VP, true);
    let out = h.ok("sun.set", json!({"datetime": "2026-12-21T23:00"}));
    assert_eq!(out["warnings"], json!([{"code": "sun_below_horizon"}]));
    assert!(Light::of(h.project()).is_night());
    let night = r.render_3d_with(h.project(), &v, &top(), VP, true);
    assert!(
        mean(&night) < 0.7 * mean(&day),
        "{} / {}",
        mean(&night),
        mean(&day)
    );
    let (north, south) = (
        ground(&night, [4000.0, 8100.0]),
        ground(&night, [4000.0, -2100.0]),
    );
    assert!((north - south).abs() <= 2, "nord {north}, sud {south}");
}

/// REQ-04 : 8 h – 18 h au pas de 60 min : 11 images écrites ; dossier absent : `write_failed`.
#[test]
fn s06_8_req04_etude() {
    let mut h = House::new(Arc::new(SystemEnv::default()));
    // Adaptateur présent ? Puis verrou gardé pendant que la commande rend.
    if gpu::open(Adapter::Auto).is_none() {
        return;
    }
    let _g = gpu::lock();
    let dir = std::env::temp_dir().join(format!("plancraft-sun-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = h.ok(
        "sun.study",
        json!({"date": "2026-06-21", "from": "08:00", "to": "18:00", "step_min": 60,
               "dir": dir.display().to_string(), "width_px": 160, "height_px": 90}),
    );
    let images = out["images"].as_array().unwrap();
    assert_eq!(images.len(), 11);
    assert_eq!(images[0]["time"], "08:00");
    assert_eq!(images[10]["time"], "18:00");
    for i in images {
        let bytes = std::fs::read(i["path"].as_str().unwrap()).unwrap();
        assert_eq!(&bytes[1..4], b"PNG");
    }
    // Le soleil tourne d'est en ouest au fil de la journée.
    let az: Vec<f64> = images
        .iter()
        .map(|i| i["azimuth_deg"].as_f64().unwrap())
        .collect();
    assert!(az.windows(2).all(|w| w[1] > w[0]), "{az:?}");
    // Le projet n'a pas changé.
    assert!(h.project().site.sun.is_none());
    // S24.15/REQ-11 : annulée après la troisième image, l'étude n'en laisse aucune.
    std::fs::remove_dir_all(&dir).unwrap();
    std::fs::create_dir_all(&dir).unwrap();
    h.ws.set_progress(Some(StopAt::new(25)));
    let e = h
        .reg
        .execute(
            "sun.study",
            json!({"doc": h.doc, "date": "2026-06-21", "from": "08:00", "to": "18:00", "step_min": 60,
                   "dir": dir.display().to_string(), "width_px": 32, "height_px": 32}),
            &mut h.ws,
        )
        .expect_err("étude annulée");
    h.ws.set_progress(None);
    assert_eq!(e.code, "cancelled");
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    std::fs::remove_dir_all(&dir).unwrap();
    let missing = dir.join("absent");
    let e = h
        .reg
        .execute(
            "sun.study",
            json!({"doc": h.doc, "date": "2026-06-21", "from": "12:00", "to": "12:00",
                   "step_min": 60, "dir": missing.display().to_string(), "width_px": 32, "height_px": 32}),
            &mut h.ws,
        )
        .expect_err("dossier absent");
    assert_eq!(e.code, "write_failed");
    let e = h
        .reg
        .execute(
            "sun.study",
            json!({"doc": h.doc, "date": "2026-06-21", "from": "18:00", "to": "08:00",
                   "step_min": 60, "dir": "x"}),
            &mut h.ws,
        )
        .expect_err("heures inversées");
    assert_eq!(e.code, "invalid_input");
}
