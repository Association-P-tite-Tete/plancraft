//! S09.1/REQ-06 : appareils sanitaires en symbole de plan (avec leurs repères de raccordement)
//! et en objet 3D ; image de référence d'une salle d'eau aménagée.
//!
//! Images de référence : `PLANCRAFT_UPDATE_REFERENCES=1 cargo test -p plancraft-render --test
//! plumbing_render`.

mod gpu;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::plumbing::FixtureKind;
use plancraft_commands::view::PlanView;
use plancraft_commands::view3d::View3d;
use plancraft_commands::{Env, Workspace};
use plancraft_geom::view3d::Camera3;
use plancraft_model::{Project, ProjectId};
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

/// Salle d'eau 3000 × 2500 (murs de 200) : douche dans l'angle, vasque, WC suspendu, lave-linge,
/// ballon ; les objets posés par `plumb.fixture.place`.
fn salle_d_eau() -> (Project, Vec<ProjectId>) {
    let reg = plancraft_render::command::registry();
    let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
    let run = |name: &str, input: Value, ws: &mut Workspace| {
        reg.execute(name, input, ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output
    };
    let doc = run("project.new", json!({"name": "Salle d'eau"}), &mut ws)["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let l0 = ws.docs[&doc].project.levels[0].id;
    run(
        "wall.create",
        json!({"doc": doc, "level_id": l0, "points": [[-100, -100], [3100, -100], [3100, 2600], [-100, 2600]], "closed": true, "thickness": 200}),
        &mut ws,
    );
    let mut ids = Vec::new();
    for (kind, point) in [
        ("shower", [450.0, 2050.0]),
        ("washbasin", [1500.0, 2300.0]),
        ("wall_hung_wc", [2700.0, 1200.0]),
        ("washing_machine", [1500.0, 300.0]),
        ("water_heater", [400.0, 400.0]),
    ] {
        let out = run(
            "plumb.fixture.place",
            json!({"doc": doc, "level_id": l0, "kind": kind, "point": point}),
            &mut ws,
        );
        ids.push(serde_json::from_value(out["fixture_id"].clone()).unwrap());
    }
    (ws.docs[&doc].project.clone(), ids)
}

/// REQ-06 : chaque appareil a un symbole de plan (calque Plomberie) et un objet 3D.
#[test]
fn req06_plan_et_3d() {
    let (p, ids) = salle_d_eau();
    let scene = plan_scene(&p);
    let s3 = scene_3d(&p, &View3d::default());
    for id in &ids {
        let items: Vec<_> = scene.items.iter().filter(|i| i.object_id == *id).collect();
        assert!(!items.is_empty());
        assert!(items.iter().all(|i| i.category == "plumbing"));
        assert!(s3.parts.iter().any(|q| q.object_id == *id));
    }
    // Repères de raccordement : la vasque en a trois de plus que son symbole seul.
    let basin = &p.levels[0].objects[1];
    let marks = plancraft_render::object::connection_marks(basin);
    assert_eq!(
        marks.len(),
        4,
        "eau froide, eau chaude (cercle barré), évacuation"
    );
    let _ = FixtureKind::ALL;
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

/// REQ-06 : images de référence du plan et de la vue 3D de la salle d'eau.
#[test]
fn s09_1_salle_d_eau() {
    let (p, _) = salle_d_eau();
    let mut r = renderer!();
    let mut v = PlanView {
        viewport: [760, 640],
        grid: false,
        ..PlanView::default()
    };
    v.fit([-300.0, -300.0, 3300.0, 2800.0]);
    let level = p.levels[0].id;
    let img = r.render(&plan_scene(&p), &v, Some(level));
    reference(&img, "s09-1-plan");
    let cam = Camera3 {
        position: [1500.0, -1800.0, 7500.0],
        target: [1500.0, 1250.0, 0.0],
        fov_deg: 50.0,
    };
    let img = r.render_3d_with(&p, &View3d::default(), &cam, [640, 480], false);
    reference(&img, "s09-1-3d");
}
