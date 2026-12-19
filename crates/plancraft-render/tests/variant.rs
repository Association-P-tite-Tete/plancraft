//! Tests de la story S13.3 avec le rendu : `variant.compare` (REQ-04) rend, pour chaque
//! variante, surfaces, nombre de pièces, coût estimé et image du plan au même cadrage.
//!
//! Maison 8 × 6 m coupée en deux par une cloison ; la variante B n'a pas la cloison.

mod gpu;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use base64::Engine;
use plancraft_commands::{Env, Registry, Workspace};
use plancraft_render::command::registry;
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

fn run(reg: &Registry<Workspace>, ws: &mut Workspace, name: &str, input: Value) -> Value {
    reg.execute(name, input.clone(), ws)
        .unwrap_or_else(|e| panic!("{name} {input} : {e:?}"))
        .output
}

fn dark(p: [u8; 4]) -> bool {
    p[0] < 128 && p[1] < 128 && p[2] < 128
}

#[test]
fn req04_comparaison() {
    let gpu = gpu::open(Adapter::Auto);
    let reg = registry();
    let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
    let doc = run(&reg, &mut ws, "project.new", json!({"name": "Maison"}))["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let level = ws.docs[&doc].project.levels[0].id.to_string();
    run(
        &reg,
        &mut ws,
        "wall.create",
        json!({"doc": doc, "level_id": level, "points": [[0, 0], [8000, 0], [8000, 6000], [0, 6000]], "closed": true, "thickness": 200}),
    );
    let partition = run(
        &reg,
        &mut ws,
        "partition.create",
        json!({"doc": doc, "level_id": level, "points": [[4000, 100], [4000, 5900]]}),
    )["wall_ids"][0]
        .as_str()
        .unwrap()
        .to_owned();
    run(
        &reg,
        &mut ws,
        "pricebook.set",
        json!({"doc": doc, "scope": "project", "code": "CLO-BA13", "label": "Placo BA13", "unit": "m2",
               "unit_price_cents": 4500, "vat_rate": 10, "category": "partition"}),
    );
    let main = ws.docs[&doc].project.id.to_string();
    let b = run(
        &reg,
        &mut ws,
        "variant.create",
        json!({"doc": doc, "name": "B — cuisine ouverte"}),
    )["variant_id"]
        .as_str()
        .unwrap()
        .to_owned();
    run(
        &reg,
        &mut ws,
        "variant.switch",
        json!({"doc": doc, "variant_id": b}),
    );
    run(
        &reg,
        &mut ws,
        "wall.delete",
        json!({"doc": doc, "wall_id": partition}),
    );
    run(
        &reg,
        &mut ws,
        "variant.switch",
        json!({"doc": doc, "variant_id": main}),
    );
    let before = ws.docs[&doc].project.clone();
    let out = run(
        &reg,
        &mut ws,
        "variant.compare",
        json!({"doc": doc, "variant_ids": [main, b]}),
    );
    assert_eq!(ws.docs[&doc].project, before, "lecture seule");
    let v = out["variants"].as_array().unwrap();
    assert_eq!(v.len(), 2);
    assert_eq!(v[0]["name"], json!("Principale"));
    assert_eq!(v[1]["name"], json!("B — cuisine ouverte"));
    assert_eq!(v[0]["rooms"], json!(2));
    assert_eq!(v[1]["rooms"], json!(1));
    let floor = |i: usize| v[i]["floor_mm2"].as_f64().unwrap();
    assert!(floor(1) > floor(0), "la cloison en moins rend sa surface");
    assert!(v[0]["habitable_mm2"].as_f64().is_some());
    let cost = |i: usize| v[i]["estimate_ht_cents"].as_i64();
    assert!(cost(0).is_some_and(|c| c > 0), "{out}");
    assert!(cost(1).unwrap_or(0) < cost(0).unwrap(), "{out}");
    if gpu.is_none() {
        assert_eq!(out["warnings"], json!(["render_unavailable"]));
        return;
    }
    drop(gpu);
    // Images au même cadrage : la cloison n'apparaît que dans la principale.
    let img = |i: usize| {
        let png = base64::engine::general_purpose::STANDARD
            .decode(v[i]["plan_png"].as_str().expect("image"))
            .unwrap();
        Image::from_png(&png).unwrap()
    };
    let (a, bb) = (img(0), img(1));
    assert_eq!((a.width, a.height), (640, 480));
    let band = |im: &Image| {
        let x = im.width / 2;
        (x - 3..=x + 3)
            .flat_map(|x| (im.height / 5..im.height * 35 / 100).map(move |y| (x, y)))
            .filter(|(x, y)| dark(im.pixel(*x, *y)))
            .count()
    };
    assert!(band(&a) > 0);
    assert_eq!(band(&bb), 0);
}
