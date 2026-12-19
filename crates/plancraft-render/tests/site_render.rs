//! Tests de rendu de la story S20.1 : parcelle et flèche nord en plan (REQ-06).

mod gpu;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::view::PlanView;
use plancraft_commands::{registry, Env, Workspace};
use plancraft_model::Project;
use plancraft_render::scene::{bbox, Item, Shape};
use plancraft_render::{plan_scene, Adapter, Image};
use serde_json::json;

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

/// Projet avec une parcelle de 20 × 30 m et une maison de 8 × 6 m ; nord à `north` degrés.
fn project(north: Option<f64>) -> Project {
    let reg = registry();
    let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
    let doc = reg
        .execute("project.new", json!({"name": "Maison"}), &mut ws)
        .unwrap()
        .output["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let level = ws.docs[&doc].project.levels[0].id.to_string();
    for (name, input) in [
        (
            "wall.create",
            json!({"level_id": level, "points": [[6000, 8000], [14000, 8000], [14000, 14000], [6000, 14000]], "closed": true, "thickness": 200}),
        ),
        (
            "site.parcel.set",
            json!({"points": [[0, 0], [20000, 0], [20000, 30000], [0, 30000]]}),
        ),
    ] {
        let mut input = input;
        input["doc"] = doc.clone().into();
        reg.execute(name, input, &mut ws).unwrap();
    }
    if let Some(a) = north {
        reg.execute(
            "site.set_north",
            json!({"doc": doc, "angle_deg": a}),
            &mut ws,
        )
        .unwrap();
    }
    ws.docs[&doc].project.clone()
}

fn arrow(items: &[Item]) -> Vec<&Item> {
    items
        .iter()
        .filter(|i| i.category == "north_arrow")
        .collect()
}

#[test]
fn req06_fleche_nord_dans_la_scene() {
    // Sans nord réglé : pas de flèche, la parcelle est au rez-de-chaussée.
    let p = project(None);
    let scene = plan_scene(&p);
    assert!(arrow(&scene.items).is_empty());
    let parcel: Vec<&Item> = scene
        .items
        .iter()
        .filter(|i| i.category == "parcel")
        .collect();
    assert_eq!(parcel.len(), 1);
    assert_eq!(parcel[0].level_id, p.levels[0].id);
    assert_eq!(parcel[0].object_id, p.site.parcel.as_ref().unwrap().id);
    assert_eq!(parcel[0].shape.points().len(), 5);

    // Nord à 15° : la tige de la flèche est inclinée de 15° à droite de la verticale.
    let p = project(Some(15.0));
    let scene = plan_scene(&p);
    let a = arrow(&scene.items);
    assert!(a.len() >= 3, "pointe, tige et lettre N");
    let Shape::Polyline(shaft) = &a[1].shape else {
        panic!("tige attendue")
    };
    let (dx, dy) = (shaft[1][0] - shaft[0][0], shaft[1][1] - shaft[0][1]);
    let angle = dx.atan2(dy).to_degrees();
    assert!((angle - 15.0).abs() < 1e-9, "{angle}");
    // La flèche est à droite de la parcelle, hors du dessin.
    let b = bbox(a.iter().flat_map(|i| i.shape.points().iter()));
    assert!(b[0] > 20000.0, "{b:?}");
}

/// Pixels non blancs dans un carré de 7 × 7 autour de `s`.
fn inked_near(img: &Image, s: [f64; 2]) -> bool {
    let (cx, cy) = (s[0].round() as i64, s[1].round() as i64);
    (-3..=3).any(|dx| {
        (-3..=3).any(|dy| {
            let (x, y) = (cx + dx, cy + dy);
            x >= 0 && y >= 0 && (x as u32) < img.width && (y as u32) < img.height && {
                let p = img.pixel(x as u32, y as u32);
                p[0] < 200 || p[1] < 200 || p[2] < 200
            }
        })
    })
}

#[test]
fn req06_fleche_nord_rendue_a_15_degres() {
    let p = project(Some(15.0));
    let scene = plan_scene(&p);
    let level = p.levels[0].id;
    let a = arrow(&scene.items);
    let Shape::Polyline(shaft) = &a[1].shape else {
        panic!("tige attendue")
    };
    let (start, end) = (shaft[0], shaft[1]);
    let mut view = PlanView {
        viewport: [800, 600],
        grid: false,
        ..PlanView::default()
    };
    // Cadrage sur la flèche, avec une marge.
    let b = bbox(a.iter().flat_map(|i| i.shape.points().iter()));
    let m = 0.5 * (b[2] - b[0]).max(b[3] - b[1]);
    view.fit([b[0] - m, b[1] - m, b[2] + m, b[3] + m]);
    let Some(mut r) = gpu::open(Adapter::Auto) else {
        return;
    };
    let img = r.render(&scene, &view, Some(level));
    // Le long de la tige inclinée : encré.
    let at = |t: f64| {
        view.to_screen([
            start[0] + t * (end[0] - start[0]),
            start[1] + t * (end[1] - start[1]),
        ])
    };
    for t in [0.2, 0.5, 0.8] {
        assert!(inked_near(&img, at(t)), "tige à t = {t}");
    }
    // Le long de la verticale du même point de départ (nord à 0°), loin de la tige : blanc.
    let len = (end[0] - start[0]).hypot(end[1] - start[1]);
    let vertical = view.to_screen([start[0] - 0.05 * len, start[1] + 0.8 * len]);
    let tilted = at(0.8);
    assert!(
        (vertical[0] - tilted[0]).abs() > 8.0,
        "écart trop faible pour conclure"
    );
    assert!(!inked_near(&img, vertical), "trait vertical inattendu");
}

/// S20.2/REQ-04 : emprises des bâtiments existants dessinées avec la parcelle.
#[test]
fn s20_2_batiments_existants_en_plan() {
    let mut p = project(None);
    p.site.reference_buildings = vec![plancraft_model::ReferenceBuilding {
        polygon: vec![
            [1000.0, 1000.0],
            [5000.0, 1000.0],
            [5000.0, 4000.0],
            [1000.0, 4000.0],
        ],
        kind: "hard".into(),
    }];
    let scene = plan_scene(&p);
    let b: Vec<&Item> = scene
        .items
        .iter()
        .filter(|i| i.category == "site_building")
        .collect();
    assert_eq!(b.len(), 1);
    assert_eq!(b[0].level_id, p.levels[0].id);
    assert_eq!(b[0].shape.points().len(), 5);
}
