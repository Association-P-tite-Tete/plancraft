//! S14.14/REQ-01 : la vue plan au clavier seul, sans souris.

use std::sync::Arc;

use plancraft_commands::SystemEnv;
use plancraft_desktop::Desktop;
use plancraft_render::gpu::Adapter;
use serde_json::{json, Value};

/// Application sans rendu : le pointage au clavier n'en a pas besoin pour tracer.
fn app(name: &str) -> Desktop {
    let dir = std::env::temp_dir().join(format!("plancraft-clavier-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let env = Arc::new(SystemEnv::with_data_dir(dir));
    let mut d = Desktop::with_adapter(env, "fr", Adapter::Software);
    d.resize(800, 600);
    d.new_project("Clavier").unwrap();
    d
}

fn walls(d: &mut Desktop) -> Vec<Value> {
    let doc = d.doc().unwrap().to_owned();
    d.execute("wall.list", json!({ "doc": doc })).unwrap()["walls"]
        .as_array()
        .unwrap()
        .clone()
}

fn keys(d: &mut Desktop, key: &str, times: usize) {
    for _ in 0..times {
        d.key(key).unwrap();
    }
}

fn length(w: &Value) -> f64 {
    let p = |k: &str, i: usize| w[k][i].as_f64().unwrap();
    (p("end", 0) - p("start", 0)).hypot(p("end", 1) - p("start", 1))
}

#[test]
fn req01_piece_de_quatre_murs_au_clavier() {
    let mut d = app("piece");
    d.set_tool("wall").unwrap();
    // Premier appui : le repère apparaît au centre de la vue, sur la grille.
    d.key("ArrowRight").unwrap();
    let start = d.keyboard_cursor().unwrap();
    assert_eq!(start.map(|v| v % 100.0), [0.0, 0.0]);
    d.key(" ").unwrap();
    for arrow in ["ArrowRight", "ArrowUp", "ArrowLeft", "ArrowDown"] {
        keys(&mut d, arrow, 30);
        d.key(" ").unwrap();
    }
    d.key("Enter").unwrap();
    let w = walls(&mut d);
    assert_eq!(w.len(), 4);
    for w in &w {
        assert!((length(w) - 3000.0).abs() < 1.0, "{w}");
    }
    let doc = d.doc().unwrap().to_owned();
    let rooms = d.execute("room.list", json!({ "doc": doc })).unwrap();
    assert_eq!(rooms["rooms"].as_array().unwrap().len(), 1);
}

#[test]
fn req01_pas_fin_saisie_et_echap() {
    let mut d = app("fin");
    d.set_tool("wall").unwrap();
    d.key("ArrowRight").unwrap();
    let a = d.keyboard_cursor().unwrap();
    d.key("Shift+ArrowRight").unwrap();
    assert!((d.keyboard_cursor().unwrap()[0] - a[0] - 10.0).abs() < 1e-6);
    d.key(" ").unwrap();
    // Une longueur tapée part dans la direction du repère ; son espace reste un caractère.
    keys(&mut d, "ArrowRight", 3);
    for c in "2,5 m".chars() {
        d.key(&c.to_string()).unwrap();
    }
    keys(&mut d, "Enter", 2);
    let w = walls(&mut d);
    assert_eq!(w.len(), 1);
    assert!((length(&w[0]) - 2500.0).abs() < 1.0, "{}", w[0]);

    // Sélection : Espace choisit le mur sous le repère, Échap retire le repère, puis les flèches
    // déplacent le mur.
    d.set_tool("select").unwrap();
    keys(&mut d, "ArrowRight", 2);
    assert!(d.keyboard_cursor().is_some());
    d.key("Escape").unwrap();
    assert!(d.keyboard_cursor().is_none());
}

#[test]
fn req01_le_repere_reste_dans_la_vue() {
    let mut d = app("vue");
    d.set_tool("wall").unwrap();
    keys(&mut d, "ArrowRight", 400);
    let px = d.to_screen(d.keyboard_cursor().unwrap()).unwrap();
    assert!((0.0..=800.0).contains(&px[0]), "{px:?}");
}
