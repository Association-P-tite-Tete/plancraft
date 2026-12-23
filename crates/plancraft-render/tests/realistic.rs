//! Tests de la story S06.11 : `render.realistic`, scène du projet traduite pour le moteur, coupe,
//! annulation ; story S14.23 : modèles réalistes des objets. Aucun moteur graphique requis (REQ-15).

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use plancraft_commands::{CommandError, Env, IoError, Progress, Registry, Workspace};
use plancraft_geom::Point;
use plancraft_render::command::registry;
use plancraft_render::model3d::scene_3d;
use plancraft_render::realistic::{cut, realistic_parts, rings, scene, Load, Options, Quality};
use serde_json::{json, Value};

struct TestEnv {
    ids: AtomicU64,
    files: Mutex<BTreeMap<String, Vec<u8>>>,
}
impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        1_797_242_400_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        let mut b = [0u8; 10];
        b[2..].copy_from_slice(&self.ids.fetch_add(1, Ordering::SeqCst).to_be_bytes());
        b
    }
    fn write_file_atomic(&self, path: &str, bytes: &[u8]) -> Result<(), IoError> {
        self.files
            .lock()
            .unwrap()
            .insert(path.to_owned(), bytes.to_vec());
        Ok(())
    }
}

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    env: Arc<TestEnv>,
    doc: String,
    level: String,
}

impl T {
    /// Maison de 8 × 6 m, murs de 20 cm, une fenêtre au sud.
    fn new() -> Self {
        let reg = registry();
        let env = Arc::new(TestEnv {
            ids: AtomicU64::new(1),
            files: Default::default(),
        });
        let mut ws = Workspace::new(env.clone());
        let doc = reg
            .execute("project.new", json!({"name": "Maison"}), &mut ws)
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let level = ws.docs[&doc].project.levels[0].id.to_string();
        let mut t = Self {
            reg,
            ws,
            env,
            doc,
            level: level.clone(),
        };
        let w = t.ok(
            "wall.create",
            json!({"level_id": level, "points": [[0, 0], [8000, 0], [8000, 6000], [0, 6000]], "closed": true, "thickness": 200}),
        );
        t.ok(
            "window.place",
            json!({"wall_id": w["wall_ids"][0], "offset": 3000, "width": 1800, "height": 1250, "sill": 900, "kind": "double"}),
        );
        t
    }

    fn run(&mut self, name: &str, mut input: Value) -> Result<Value, CommandError> {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }

    fn ok(&mut self, name: &str, input: Value) -> Value {
        self.run(name, input).unwrap()
    }

    /// Rend une image et la décode : largeur, hauteur, RGBA.
    fn shot(&mut self, mut input: Value) -> (u32, u32, Vec<u8>) {
        let base = json!({"width_px": 60, "height_px": 40, "quality": "draft", "path": "/r.png"});
        for (k, v) in base.as_object().unwrap() {
            input
                .as_object_mut()
                .unwrap()
                .entry(k.clone())
                .or_insert(v.clone());
        }
        self.ok("render.realistic", input);
        let bytes = self.env.files.lock().unwrap()["/r.png"].clone();
        let mut r = png::Decoder::new(std::io::Cursor::new(bytes))
            .read_info()
            .unwrap();
        let mut px = vec![0; r.output_buffer_size().unwrap()];
        let i = r.next_frame(&mut px).unwrap();
        (i.width, i.height, px)
    }
}

fn mean(px: &[u8]) -> f64 {
    let v: Vec<f64> = px
        .chunks_exact(4)
        .map(|c| f64::from(c[0]) + f64::from(c[1]) + f64::from(c[2]))
        .collect();
    v.iter().sum::<f64>() / v.len() as f64 / 3.0
}

fn inside() -> Value {
    json!({"eye": [4000, 5500, 1500], "target": [4000, 0, 1300], "fov_deg": 60})
}

#[test]
fn req01_req15_an_interior_is_written_as_png_without_a_graphics_card() {
    let mut t = T::new();
    let out = t.ok(
        "render.realistic",
        json!({"camera": inside(), "width_px": 48, "height_px": 32, "quality": "draft", "path": "/a.png"}),
    );
    assert_eq!(
        out,
        json!({"path": "/a.png", "width_px": 48, "height_px": 32, "samples": 24, "ai_generated": false})
    );
    let (w, h, px) = t.shot(json!({"camera": inside()}));
    assert_eq!((w, h), (60, 40));
    assert!((60.0..200.0).contains(&mean(&px)), "{}", mean(&px));
}

#[test]
fn req04_placed_lights_shine_only_when_asked() {
    let mut t = T::new();
    let level = t.level.clone();
    t.ok(
        "library.place",
        json!({"level_id": level, "item_id": "floor-lamp", "point": [6000, 3000]}),
    );
    let night = json!({"azimuth_deg": 0, "altitude_deg": -40});
    let look =
        |lamps: bool| json!({"camera": inside(), "sun": night, "lamps": lamps, "exposure_ev": 0});
    let (_, _, off) = t.shot(look(false));
    let (_, _, on) = t.shot(look(true));
    // La lumière d'une lampe est chaude ; celle de la nuit, bleue.
    let warmth = |px: &[u8]| {
        px.chunks_exact(4)
            .map(|c| f64::from(c[0]) - f64::from(c[2]))
            .sum::<f64>()
            / (px.len() / 4) as f64
    };
    assert!(warmth(&on) > warmth(&off) + 15.0);
}

#[test]
fn req07_a_cut_removes_what_is_above_and_fills_the_walls() {
    let t = T::new();
    let p = &t.ws.docs[&t.doc].project;
    let mut area = 0.0;
    for mut part in scene_3d(p, &Default::default()).parts {
        let segments = cut(&mut part, 1400.0);
        for k in 0..part.triangles.len() {
            for q in part.triangle(k) {
                assert!(q[2] <= 1400.0 + 1e-6, "{}", part.category);
            }
        }
        if part.category == "wall" {
            for r in rings(&segments) {
                area += shoelace(&r).abs();
            }
        }
    }
    // Murs de 20 cm posés sur l'axe d'un rectangle de 8 × 6 m, moins la fenêtre de 1,80 m.
    let full = 28_000.0 * 200.0;
    assert!((area - (full - 1800.0 * 200.0)).abs() < 1000.0, "{area}");
}

fn shoelace(r: &[Point]) -> f64 {
    (0..r.len())
        .map(|i| {
            let (a, b) = (r[i], r[(i + 1) % r.len()]);
            (a[0] * b[1] - b[0] * a[1]) / 2.0
        })
        .sum()
}

#[test]
fn req08_req09_a_furnished_plan_seen_from_above() {
    let mut t = T::new();
    let (w, h, px) = t.shot(json!({
        "camera": {"top": {"center": [4000, 3000], "width_mm": 16000}},
        "cut_height_mm": 1400, "background": "transparent", "width_px": 160, "height_px": 100
    }));
    let at = |x: u32, y: u32| {
        let i = ((y * w + x) * 4) as usize;
        [px[i], px[i + 1], px[i + 2], px[i + 3]]
    };
    assert_eq!(at(0, 0)[3], 0);
    assert_eq!(at(w - 1, h - 1)[3], 0);
    // 8,2 m de murs sur 16 m : un peu plus de la moitié de l'image, tranche sombre.
    let row: Vec<u32> = (0..w)
        .filter(|x| at(*x, 50)[3] == 255 && at(*x, 50)[0] < 70)
        .collect();
    let span = row.last().unwrap() - row[0] + 1;
    assert!((80..=84).contains(&span), "{span}");
}

#[test]
fn req10_each_quality_casts_more_rays() {
    let n = [Quality::Draft, Quality::Standard, Quality::High].map(Quality::samples);
    assert!(n[0] < n[1] && n[1] < n[2]);
}

/// Demande l'arrêt au troisième message d'avancement.
struct Stop(AtomicU64);
impl Progress for Stop {
    fn report(&self, _: u8, _: &str) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
    fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst) >= 3
    }
}

#[test]
fn req12_a_cancelled_render_writes_nothing() {
    let mut t = T::new();
    let stop = Arc::new(Stop(AtomicU64::new(0)));
    t.ws.set_progress(Some(stop.clone()));
    let e = t
        .run(
            "render.realistic",
            json!({"camera": inside(), "width_px": 60, "height_px": 60, "quality": "draft", "path": "/r.png"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "cancelled");
    assert_eq!(stop.0.load(Ordering::SeqCst), 3);
    assert!(t.env.files.lock().unwrap().is_empty());
}

#[test]
fn req14_too_large_unknown_view_and_unknown_level_are_refused() {
    let mut t = T::new();
    let base = json!({"width_px": 100, "height_px": 100, "path": "/r.png"});
    let with = |k: &str, v: Value| {
        let mut i = base.clone();
        i[k] = v;
        i
    };
    let mut big = with("width_px", json!(10_000));
    big["height_px"] = json!(10_000);
    let code = |t: &mut T, i: Value| t.run("render.realistic", i).unwrap_err().code;
    assert_eq!(code(&mut t, big), "render_too_large");
    assert_eq!(
        code(&mut t, with("view_id", json!("absente"))),
        "view_not_found"
    );
    assert_eq!(
        code(
            &mut t,
            with("level_ids", json!(["01890000-0000-7000-8000-000000000000"]))
        ),
        "level_not_found"
    );
}

#[test]
fn req16_the_house_stands_on_a_lawn_under_the_sky() {
    let mut t = T::new();
    let (w, h, px) = t.shot(json!({
        "camera": {"eye": [4000, -14000, 1700], "target": [4000, 0, 2200], "fov_deg": 50}
    }));
    let band = |y: std::ops::Range<u32>, k: usize| {
        let v: Vec<f64> = y
            .flat_map(|y| (0..w).map(move |x| (y * w + x) * 4))
            .map(|i| f64::from(px[i as usize + k]))
            .collect();
        v.iter().sum::<f64>() / v.len() as f64
    };
    assert!(band(h - 8..h, 1) > band(h - 8..h, 2) + 10.0, "herbe");
    assert!(band(0..6, 2) > band(0..6, 0), "ciel");
}

// --- S14.23 : modèles réalistes des objets ---------------------------------------------------

fn sofa(t: &mut T) -> String {
    let level = t.level.clone();
    t.ok(
        "library.place",
        json!({"level_id": level, "item_id": "sofa-3", "point": [4000, 3000]}),
    )["object_id"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// Triangles de la scène et avertissements, avec les modèles que donne `load`.
fn count(t: &T, load: Load) -> (usize, Vec<Value>) {
    let d = &t.ws.docs[&t.doc];
    let o = Options {
        levels: None,
        cut_height_mm: None,
        sun: None,
        lamps: false,
        surroundings: false,
        ground: false,
    };
    let (s, _, w) = scene(&d.project, &d.assets, &o, load);
    (
        s.triangle_count(),
        w.iter().map(|w| serde_json::to_value(w).unwrap()).collect(),
    )
}

#[test]
fn s14_23_req03_req05_a_model_replaces_the_simple_volumes_or_a_warning_is_given() {
    let mut t = T::new();
    let (empty, _) = count(&t, |_| None);
    sofa(&mut t);
    sofa(&mut t);
    let (simple, warnings) = count(&t, |_| None);
    assert!(simple > empty);
    assert_eq!(
        warnings,
        [json!({
            "code": "realistic_model_missing",
            "message_key": "warning-realistic-model-missing",
            "params": {"item_id": "sofa-3"}
        })]
    );
    let load = plancraft_commands::library::realistic_model;
    let model = load("sofa-3").unwrap();
    let faces: usize = model
        .all_nodes()
        .iter()
        .flat_map(|n| &n.primitives)
        .map(|p| p.indices.len() / 3)
        .sum();
    let (real, warnings) = count(&t, load);
    assert_eq!(real, empty + 2 * faces);
    assert!(warnings.is_empty());
}

#[test]
fn s14_23_req04_the_model_fills_the_turned_and_widened_object() {
    let mut t = T::new();
    let id = sofa(&mut t);
    t.ok(
        "object.resize",
        json!({"object_id": id, "size_mm": [2600, 1000, 850]}),
    );
    t.ok(
        "object.rotate",
        json!({"object_ids": [id], "angle_deg": 90}),
    );
    let level = &t.ws.docs[&t.doc].project.levels[0];
    let o = &level.objects[0];
    let item = plancraft_commands::library::item("sofa-3").unwrap();
    let model = plancraft_commands::library::realistic_model("sofa-3").unwrap();
    let all: Vec<_> = realistic_parts(level, o, item, &model)
        .into_iter()
        .flat_map(|(p, _)| p.positions)
        .collect();
    let bounds = |k: usize, q: &[[f64; 3]]| {
        q.iter()
            .fold((f64::MAX, f64::MIN), |b, p| (b.0.min(p[k]), b.1.max(p[k])))
    };
    let foot: Vec<[f64; 3]> = plancraft_commands::object::footprint(o)
        .iter()
        .map(|q| [q[0], q[1], 0.0])
        .collect();
    for k in 0..2 {
        let (a, b) = (bounds(k, &all), bounds(k, &foot));
        assert!((a.0 - b.0).abs() <= 10.0, "{k} : {a:?} {b:?}");
        assert!((a.1 - b.1).abs() <= 10.0, "{k} : {a:?} {b:?}");
    }
    let z = bounds(2, &all);
    assert!(z.0.abs() <= 10.0 && (z.1 - 850.0).abs() <= 10.0, "{z:?}");
    // Le dossier est du côté opposé à l'avant de l'objet.
    let front = plancraft_commands::object::to_level(o, [0.0, 1.0]);
    let axis = [front[0] - o.point[0], front[1] - o.point[1]];
    let top: Vec<f64> = all
        .iter()
        .filter(|p| p[2] > 750.0)
        .map(|p| (p[0] - o.point[0]) * axis[0] + (p[1] - o.point[1]) * axis[1])
        .collect();
    let mean = top.iter().sum::<f64>() / top.len() as f64;
    assert!(mean < -100.0, "{mean}");
}

#[test]
fn s14_23_req09_the_real_time_view_keeps_the_simple_volumes() {
    let mut t = T::new();
    let id = sofa(&mut t);
    let p = &t.ws.docs[&t.doc].project;
    let n: usize = scene_3d(p, &Default::default())
        .parts
        .iter()
        .filter(|x| x.object_id.to_string() == id)
        .map(|x| x.triangles.len())
        .sum();
    assert!((1..500).contains(&n), "{n}");
}
