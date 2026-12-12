//! Test de rendu de la story S05.5 : vue « Lots » (REQ-10), pièces colorées selon leur lot.
//!
//! Trois pièces de 4 × 4 m côte à côte : la première au lot 1 (rouge imposé), la deuxième au lot
//! 2 (bleu imposé), la troisième sans lot.

mod gpu;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::view::PlanView;
use plancraft_commands::{Env, Registry, Workspace};
use plancraft_model::{BuiltinView, Project, ProjectId};
use plancraft_render::command::registry;
use plancraft_render::{plan_scene, Adapter};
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

fn ok(reg: &Registry<Workspace>, ws: &mut Workspace, doc: &str, name: &str, mut i: Value) -> Value {
    i["doc"] = doc.into();
    reg.execute(name, i, ws)
        .unwrap_or_else(|e| panic!("{name} : {e:?}"))
        .output
}

/// Projet et identifiants des trois pièces, de gauche à droite.
fn project() -> (Project, [ProjectId; 3]) {
    let reg = registry();
    let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
    let doc = reg
        .execute("project.new", json!({"name": "Lots"}), &mut ws)
        .unwrap()
        .output["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let level = ws.docs[&doc].project.levels[0].id.to_string();
    for i in 0..3 {
        let x0 = i as f64 * 4200.0 - 100.0;
        let x1 = x0 + 4200.0;
        ok(
            &reg,
            &mut ws,
            &doc,
            "wall.create",
            json!({"level_id": level, "points": [[x0, -100], [x1, -100], [x1, 4100], [x0, 4100]], "closed": true, "thickness": 200}),
        );
    }
    let p = &ws.docs[&doc].project;
    let mut rooms: Vec<(f64, ProjectId)> = p.levels[0]
        .rooms
        .iter()
        .map(|r| {
            (
                r.polygon[0].iter().map(|q| q[0]).fold(f64::MAX, f64::min),
                r.id,
            )
        })
        .collect();
    rooms.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert_eq!(rooms.len(), 3);
    let ids = [rooms[0].1, rooms[1].1, rooms[2].1];
    for (n, color, room) in [("1", "#E00000", ids[0]), ("2", "#0000E0", ids[1])] {
        let lot = ok(
            &reg,
            &mut ws,
            &doc,
            "lot.create",
            json!({"number": n, "kind": "dwelling", "color": color}),
        )["lot_id"]
            .clone();
        ok(
            &reg,
            &mut ws,
            &doc,
            "lot.assign_rooms",
            json!({"lot_id": lot, "room_ids": [room]}),
        );
    }
    (ws.docs[&doc].project.clone(), ids)
}

#[test]
fn req10_scene_de_la_vue_lots() {
    let (p, rooms) = project();
    // Vue fournie « Lots » au style lots.
    let v = p
        .views
        .iter()
        .find(|v| v.builtin == Some(BuiltinView::Lots))
        .unwrap();
    assert_eq!(v.style_id, plancraft_render::lot::STYLE);
    assert!(plancraft_commands::view::style(plancraft_render::lot::STYLE).is_some());
    let mut scene = plan_scene(&p);
    plancraft_render::lot::apply(&mut scene, &p);
    let cat = |id: ProjectId| {
        scene
            .items
            .iter()
            .find(|i| i.object_id == id)
            .unwrap()
            .category
            .clone()
    };
    let lot1 = p.lots[0].id;
    assert_eq!(cat(rooms[0]), format!("room@lot-{lot1}"));
    assert_eq!(cat(rooms[2]), "room");
    assert_eq!(
        scene.phase_looks[&format!("lot-{lot1}")].color,
        [224, 0, 0, 255]
    );
    // Légende : titre, puis une pastille et un libellé par lot.
    let legend = plancraft_render::lot::legend(&p, [0.0, 0.0], 50.0, p.levels[0].id);
    let swatches = legend
        .items
        .iter()
        .filter(|i| i.category.starts_with("room@lot-"))
        .count();
    assert_eq!(swatches, 2);
}

#[test]
fn req10_rendu_pieces_colorees_par_lot() {
    let (p, rooms) = project();
    let Some(mut r) = gpu::open(Adapter::Auto) else {
        return;
    };
    let _ = rooms;
    let mut scene = plan_scene(&p);
    plancraft_render::lot::apply(&mut scene, &p);
    let mut v = PlanView {
        viewport: [600, 240],
        grid: false,
        style_id: plancraft_render::lot::STYLE.into(),
        ..PlanView::default()
    };
    v.fit([-300.0, -300.0, 12500.0, 4300.0]);
    let img = r.render(&scene, &v, Some(p.levels[0].id));
    let at = |x: f64, y: f64| {
        let s = v.to_screen([x, y]);
        img.pixel(s[0] as u32, s[1] as u32)
    };
    let (a, b, c) = (at(2000.0, 2000.0), at(6200.0, 2000.0), at(10400.0, 2000.0));
    // Lot 1 : teinte rouge ; lot 2 : teinte bleue ; sans lot : fond standard, ni l'un ni l'autre.
    assert!(a[0] > a[2] + 40 && a[0] > a[1] + 40, "lot 1 : {a:?}");
    assert!(b[2] > b[0] + 40 && b[2] > b[1] + 40, "lot 2 : {b:?}");
    assert!(
        (i32::from(c[0]) - i32::from(c[2])).abs() < 30,
        "sans lot : {c:?}"
    );
    // La vue standard, elle, ne colore pas les lots.
    let mut plain = plan_scene(&p);
    plain.phase_looks.clear();
    v.style_id = "standard".into();
    let img = r.render(&plain, &v, Some(p.levels[0].id));
    let s = v.to_screen([2000.0, 2000.0]);
    let a2 = img.pixel(s[0] as u32, s[1] as u32);
    assert!((i32::from(a2[0]) - i32::from(a2[2])).abs() < 30, "{a2:?}");
}
