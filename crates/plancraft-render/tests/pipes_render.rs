//! S09.2/REQ-09 : réseaux d'eau froide, d'eau chaude et d'évacuation dessinés en plan dans trois
//! couleurs et traits distincts ; image de référence d'une salle d'eau raccordée.
//!
//! Images de référence : `PLANCRAFT_UPDATE_REFERENCES=1 cargo test -p plancraft-render --test
//! pipes_render`.

mod gpu;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::view::{styles, PlanView};
use plancraft_commands::{Env, Workspace};
use plancraft_model::{PipeNetwork, Project};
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

/// Salle d'eau 3000 × 2500 (murs de 200) : douche, lavabo et WC raccordés en eau froide, eau
/// chaude et évacuation à une chute dans l'angle.
fn salle_d_eau() -> Project {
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
    let stack = [2800.0, 200.0];
    let pipe = |network: &str, points: Value, ws: &mut Workspace| {
        run(
            "plumb.pipe.create",
            json!({"doc": doc, "level_id": l0, "network": network, "points": points}),
            ws,
        );
    };
    pipe(
        "waste",
        json!([[stack[0], stack[1], 1000], [stack[0], stack[1], -400]]),
        &mut ws,
    );
    for (kind, point) in [
        ("shower", [450.0, 2050.0]),
        ("washbasin", [1500.0, 2300.0]),
        ("wc", [2300.0, 2300.0]),
    ] {
        let out = run(
            "plumb.fixture.place",
            json!({"doc": doc, "level_id": l0, "kind": kind, "point": point}),
            &mut ws,
        );
        for c in out["connections"].as_array().unwrap() {
            let (x, y, h) = (
                c["point"][0].as_f64().unwrap(),
                c["point"][1].as_f64().unwrap(),
                c["height"].as_f64().unwrap(),
            );
            match c["kind"].as_str().unwrap() {
                "waste" => {
                    let d = (stack[0] - x).abs() + (stack[1] - y).abs();
                    pipe(
                        "waste",
                        json!([
                            [x, y, h],
                            [x, stack[1], h - 0.02 * (y - stack[1]).abs()],
                            [stack[0], stack[1], h - 0.02 * d]
                        ]),
                        &mut ws,
                    );
                }
                network => {
                    let off = if network == "cold" { 0.0 } else { 60.0 };
                    pipe(
                        network,
                        json!([[x, y, h], [x, 100.0 + off, h], [2400.0, 100.0 + off, h]]),
                        &mut ws,
                    );
                }
            }
        }
    }
    ws.docs[&doc].project.clone()
}

/// REQ-09 : un trait par tronçon, dans la catégorie de son réseau ; les trois catégories ont des
/// couleurs et des traits distincts dans le style standard et le style plomberie.
#[test]
fn req09_trois_styles() {
    let p = salle_d_eau();
    let scene = plan_scene(&p);
    for x in &p.levels[0].pipes {
        let items: Vec<_> = scene.items.iter().filter(|i| i.object_id == x.id).collect();
        assert_eq!(items.len(), 1);
        let want = match x.network {
            PipeNetwork::Cold => "pipe_cold",
            PipeNetwork::Hot => "pipe_hot",
            PipeNetwork::Waste => "pipe_waste",
        };
        assert_eq!(items[0].category, want);
    }
    for id in ["standard", "plomberie"] {
        let style = styles().into_iter().find(|s| s.id == id).unwrap();
        let looks: Vec<_> = ["pipe_cold", "pipe_hot", "pipe_waste"]
            .iter()
            .map(|c| style.categories[c])
            .collect();
        for i in 0..3 {
            for j in i + 1..3 {
                assert_ne!(looks[i].color, looks[j].color, "{id}");
                assert!(
                    looks[i].dash != looks[j].dash || looks[i].stroke_mm != looks[j].stroke_mm,
                    "{id} : traits distincts"
                );
            }
        }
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

/// REQ-09 : image de référence du plan de la salle d'eau raccordée ; les trois couleurs sont
/// dessinées.
#[test]
fn s09_2_reseaux() {
    let p = salle_d_eau();
    let mut r = renderer!();
    let mut v = PlanView {
        viewport: [760, 640],
        grid: false,
        ..PlanView::default()
    };
    v.fit([-300.0, -300.0, 3300.0, 2800.0]);
    let img = r.render(&plan_scene(&p), &v, Some(p.levels[0].id));
    for (name, rgb) in [
        ("eau froide", [0, 90, 200]),
        ("eau chaude", [200, 30, 30]),
        ("évacuation", [120, 80, 40]),
    ] {
        let found = (0..img.height).any(|y| {
            (0..img.width).any(|x| {
                let q = img.pixel(x, y);
                (0..3).all(|k| (i32::from(q[k]) - rgb[k]).abs() < 40)
            })
        });
        assert!(found, "{name}");
    }
    reference(&img, "s09-2-plan");
}
