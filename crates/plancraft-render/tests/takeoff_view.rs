//! Test de rendu de la story S17.2 : vue « Métrés » (REQ-08), formes de métré et leurs
//! quantités.
//!
//! Une pièce de 4 × 5 m, une zone de ragréage de 3 × 2 m et une saignée de 4 m.

mod gpu;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::view::PlanView;
use plancraft_commands::{Env, Registry, Workspace};
use plancraft_model::{BuiltinView, Project};
use plancraft_render::command::registry;
use plancraft_render::scene::base_category;
use plancraft_render::{plan_scene, takeoff, Adapter};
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

fn project() -> Project {
    let reg = registry();
    let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
    let doc = reg
        .execute("project.new", json!({"name": "Métrés"}), &mut ws)
        .unwrap()
        .output["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let level = ws.docs[&doc].project.levels[0].id.to_string();
    ok(
        &reg,
        &mut ws,
        &doc,
        "wall.create",
        json!({"level_id": level, "points": [[0, 0], [4200, 0], [4200, 5200], [0, 5200]],
               "closed": true, "thickness": 200}),
    );
    ok(
        &reg,
        &mut ws,
        &doc,
        "takeoff.shape.create",
        json!({"level_id": level, "closed": true, "name": "Ragréage", "category": "floor_covering",
               "points": [[500, 500], [3500, 500], [3500, 2500], [500, 2500]]}),
    );
    ok(
        &reg,
        &mut ws,
        &doc,
        "takeoff.shape.create",
        json!({"level_id": level, "closed": false, "name": "Saignée", "category": "chase",
               "points": [[500, 4000], [2500, 4000], [2500, 3000]], "height": 1200}),
    );
    ws.docs[&doc].project.clone()
}

#[test]
fn req08_scene_de_la_vue_metres() {
    let p = project();
    // Vue fournie « Métrés » au style takeoff.
    let v = p
        .views
        .iter()
        .find(|v| v.builtin == Some(BuiltinView::Takeoff))
        .unwrap();
    assert_eq!(v.name, "Métrés");
    assert_eq!(v.style_id, takeoff::STYLE);
    let style = plancraft_commands::view::style(takeoff::STYLE).unwrap();
    for c in [takeoff::AREA, takeoff::LENGTH, takeoff::LABEL] {
        assert!(style.categories.contains_key(c), "{c}");
    }
    // Les autres vues ne montrent pas les formes.
    let plain = plan_scene(&p);
    assert!(!plain
        .items
        .iter()
        .any(|it| it.category.starts_with("takeoff")));
    let mut scene = plan_scene(&p);
    takeoff::apply(&mut scene, &p, 50);
    let pos = |cat: &str| scene.items.iter().position(|it| it.category == cat);
    let area = pos(takeoff::AREA).expect("surface");
    let length = pos(takeoff::LENGTH).expect("longueur");
    // Aplat sous les murs, juste après les fonds de pièces ; trait par-dessus les murs.
    let last_room = scene
        .items
        .iter()
        .rposition(|it| base_category(&it.category) == "room")
        .unwrap();
    let first_wall = scene
        .items
        .iter()
        .position(|it| base_category(&it.category) == "wall")
        .unwrap();
    assert_eq!(area, last_room + 1);
    assert!(area < first_wall && length > first_wall);
    // Nom et quantité affichés.
    let texts: Vec<&str> = scene
        .items
        .iter()
        .filter_map(|it| it.text.as_deref())
        .collect();
    assert!(texts.contains(&"Ragréage 6,00 m²"), "{texts:?}");
    assert!(texts.contains(&"Saignée 3,00 ml / 3,60 m²"), "{texts:?}");
    assert!(scene.items.iter().any(|it| it.category == takeoff::LABEL));
}

#[test]
fn req08_rendu_des_formes() {
    let p = project();
    let Some(mut r) = gpu::open(Adapter::Auto) else {
        return;
    };
    let mut scene = plan_scene(&p);
    takeoff::apply(&mut scene, &p, 50);
    let mut v = PlanView {
        viewport: [500, 600],
        grid: false,
        style_id: takeoff::STYLE.into(),
        ..PlanView::default()
    };
    v.fit([-300.0, -300.0, 4500.0, 5500.0]);
    let img = r.render(&scene, &v, Some(p.levels[0].id));
    let at = |x: f64, y: f64| {
        let s = v.to_screen([x, y]);
        img.pixel(s[0] as u32, s[1] as u32).map(i32::from)
    };
    // Aplat orange clair dans la zone, loin du texte ; fond de pièce hors zone.
    let inside = at(800.0, 800.0);
    assert!(
        inside[0] > inside[2] + 30 && inside[1] > inside[2] + 10,
        "zone : {inside:?}"
    );
    let outside = at(3800.0, 4800.0);
    assert!(
        (outside[0] - outside[2]).abs() < 30,
        "hors zone : {outside:?}"
    );
    // Trait orange (tireté) sur la saignée : au moins un point bien orange le long du trait.
    let best = (0..40)
        .map(|i| at(600.0 + f64::from(i) * 45.0, 4000.0))
        .max_by_key(|c| c[0] - c[2])
        .unwrap();
    assert!(best[0] > best[2] + 60, "saignée : {best:?}");
}
