//! Meubles de cuisine (S10.1) : contours en plan (meubles hauts en tireté), caissons et façades
//! générés en 3D ; un mur de 3,47 m garni de meubles bas puis hauts.
//!
//! Images de référence : `PLANCRAFT_UPDATE_REFERENCES=1 cargo test -p plancraft-render --test
//! kitchen_render`.

mod gpu;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::view::PlanView;
use plancraft_commands::view3d::View3d;
use plancraft_commands::{kitchen, Env, Workspace};
use plancraft_geom::view3d::Camera3;
use plancraft_model::{CabinetKind, Project};
use plancraft_render::model3d::scene_3d;
use plancraft_render::{plan_scene, Adapter, Image};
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

/// Cuisine 3470 × 2500 : le mur du bas garni de meubles bas puis de meubles hauts (modules et
/// fileur), une colonne sur le mur de gauche.
fn cuisine() -> Project {
    let reg = plancraft_render::command::registry();
    let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
    let run = |name: &str, input: Value, ws: &mut Workspace| {
        reg.execute(name, input, ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output
    };
    let doc = run("project.new", json!({"name": "Cuisine"}), &mut ws)["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let l0 = ws.docs[&doc].project.levels[0].id;
    let walls = run(
        "wall.create",
        json!({"doc": doc, "level_id": l0, "points": [[-100, -100], [3570, -100], [3570, 2600], [-100, 2600]], "closed": true, "thickness": 200}),
        &mut ws,
    )["wall_ids"]
        .clone();
    for kind in ["base", "wall"] {
        let out = run(
            "kitchen.run.create",
            json!({"doc": doc, "wall_id": walls[0], "side": "left", "from": 100, "to": 3570, "kind": kind}),
            &mut ws,
        );
        assert_eq!(out["warnings"], json!([]));
        assert_eq!(out["fillers"].as_array().unwrap().len(), 1, "{out}");
    }
    run(
        "kitchen.cabinet.place",
        json!({"doc": doc, "level_id": l0, "kind": "tall", "width_mm": 600, "point": [300, 1600]}),
        &mut ws,
    );
    ws.docs[&doc].project.clone()
}

/// Plan : un contour par meuble, `cabinet_wall` pour les meubles hauts ; 3D : caisson dans
/// l'emprise et à la hauteur du meuble.
#[test]
fn s10_1_plan_et_3d() {
    let p = cuisine();
    let scene = plan_scene(&p);
    let s3 = scene_3d(&p, &View3d::default());
    for c in &p.levels[0].cabinets {
        let items: Vec<_> = scene.items.iter().filter(|i| i.object_id == c.id).collect();
        assert!(!items.is_empty());
        let want = if c.kind == CabinetKind::Wall || c.elevation > 0.0 {
            "cabinet_wall"
        } else {
            "cabinet"
        };
        assert!(items.iter().all(|i| i.category == want), "{:?}", c.kind);
        let parts: Vec<_> = s3.parts.iter().filter(|q| q.object_id == c.id).collect();
        assert!(!parts.is_empty());
        let fp = kitchen::footprint(c);
        let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
        for b in parts.iter().map(|q| q.bbox()) {
            for k in 0..3 {
                lo[k] = lo[k].min(b[0][k]);
                hi[k] = hi[k].max(b[1][k]);
            }
        }
        let xs = fp.iter().map(|q| q[0]);
        let ys = fp.iter().map(|q| q[1]);
        let (x0, x1) = (
            xs.clone().fold(f64::MAX, f64::min),
            xs.fold(f64::MIN, f64::max),
        );
        let (y0, y1) = (
            ys.clone().fold(f64::MAX, f64::min),
            ys.fold(f64::MIN, f64::max),
        );
        assert!(lo[0] >= x0 - 1.0 && hi[0] <= x1 + 1.0);
        assert!(lo[1] >= y0 - 1.0 && hi[1] <= y1 + 1.0);
        assert!((lo[2] - c.elevation).abs() < 1.0, "{:?}", c.kind);
        assert!((hi[2] - c.elevation - c.height).abs() < 1.0);
    }
}

macro_rules! renderer {
    () => {
        match gpu::open(Adapter::Auto) {
            Some(r) => r,
            None => return,
        }
    };
}

fn reference(img: &Image, name: &str) {
    let path = format!("{}/tests/references/{name}.png", env!("CARGO_MANIFEST_DIR"));
    if std::env::var_os("PLANCRAFT_UPDATE_REFERENCES").is_some() {
        std::fs::write(&path, img.to_png()).unwrap();
        return;
    }
    let expected = Image::from_png(&std::fs::read(&path).expect("image de référence")).unwrap();
    let d = img.difference(&expected, 64);
    if d > 0.01 {
        let out = std::env::temp_dir().join(format!("plancraft-{name}-obtenu.png"));
        std::fs::write(&out, img.to_png()).unwrap();
        panic!(
            "{name} : {:.2} % des pixels diffèrent (image obtenue : {})",
            d * 100.0,
            out.display()
        );
    }
}

/// Vérification de la story : images de référence du plan et de la vue 3D.
#[test]
fn s10_1_cuisine() {
    let p = cuisine();
    let mut r = renderer!();
    let mut v = PlanView {
        viewport: [760, 600],
        grid: false,
        ..PlanView::default()
    };
    v.fit([-300.0, -300.0, 3800.0, 2800.0]);
    let img = r.render(&plan_scene(&p), &v, Some(p.levels[0].id));
    reference(&img, "s10-1-plan");
    let cam = Camera3 {
        position: [2600.0, 2300.0, 2000.0],
        target: [1500.0, 0.0, 1000.0],
        fov_deg: 70.0,
    };
    let img = r.render_3d_with(&p, &View3d::default(), &cam, [640, 480], false);
    reference(&img, "s10-1-3d");
}
