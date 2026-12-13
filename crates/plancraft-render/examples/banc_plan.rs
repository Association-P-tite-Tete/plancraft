//! Banc de fluidité de la vue plan (S06.1, REQ-08, REQ-14, REQ-15).
//!
//! Construit un immeuble synthétique R+8 (9 niveaux, 126 logements à murs à couches et prises),
//! puis enchaîne panoramique et zoom sur le niveau 0 et affiche le temps par image (médiane, p99)
//! et le nombre d'images par seconde. Chaque image est relue en mémoire : le temps mesuré majore
//! celui d'une fenêtre à l'écran.
//!
//! ```text
//! cargo run --release -p plancraft-render --example banc_plan -- [secondes] [murs-en-plus]
//! ```
//!
//! `murs-en-plus` ajoute une grille de murs courts sur le niveau 0 (10 000 puis 100 000 pour
//! vérifier que le temps par image reste à peu près constant, REQ-14).

use std::time::{Duration, Instant};

use plancraft_commands::view::PlanView;
use plancraft_model::ProjectId;
use plancraft_render::{Adapter, Item, Layer, PlanRenderer, Point, Scene, Shape};

fn id(n: u128) -> ProjectId {
    ProjectId::from_u128(n)
}

/// Mur droit à couches `(matériau, épaisseur)`.
fn wall(n: u128, level: ProjectId, a: Point, b: Point, layers: &[(&str, f64)]) -> Item {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = (dx * dx + dy * dy).sqrt();
    let (nx, ny) = (-dy / len, dx / len);
    let total: f64 = layers.iter().map(|l| l.1).sum();
    let off = |p: Point, d: f64| [p[0] + nx * d, p[1] + ny * d];
    let mut d = total / 2.0;
    let mut out = Vec::new();
    for (m, t) in layers {
        out.push(Layer {
            polygon: vec![off(a, d), off(b, d), off(b, d - t), off(a, d - t)],
            material: (*m).to_owned(),
        });
        d -= t;
    }
    Item {
        text: None,
        object_id: id(n),
        level_id: level,
        category: "wall".into(),
        shape: Shape::Polygon(vec![
            off(a, total / 2.0),
            off(b, total / 2.0),
            off(b, -total / 2.0),
            off(a, -total / 2.0),
        ]),
        layers: out,
        stroke: true,
        version: 1,
    }
}

fn socket(n: u128, level: ProjectId, c: Point) -> Item {
    let r = 120.0;
    let pts = (0..=24)
        .map(|i| {
            let a = f64::from(i) / 24.0 * std::f64::consts::TAU;
            [c[0] + r * a.cos(), c[1] + r * a.sin()]
        })
        .collect();
    Item {
        text: None,
        object_id: id(n),
        level_id: level,
        category: "electrical".into(),
        shape: Shape::Polyline(pts),
        layers: vec![],
        stroke: true,
        version: 1,
    }
}

/// R+8 : 9 niveaux de 14 logements de 9 × 7 m (126 au total, au moins les 120 du banc S00.5), avec
/// façades à couches, cloisons et prises.
fn building(extra: u32) -> (Scene, ProjectId) {
    let mut items = Vec::new();
    let mut n = 0u128;
    let mut next = || {
        n += 1;
        n
    };
    let facade = [("concrete", 200.0), ("insulation", 140.0)];
    let partition = [("masonry", 70.0)];
    for level in 0..9u128 {
        let lvl = id(1000 + level);
        for apt in 0..14u32 {
            let (x0, y0) = (f64::from(apt % 7) * 9000.0, f64::from(apt / 7) * 7000.0);
            let c = |x: f64, y: f64| [x0 + x, y0 + y];
            for (a, b) in [
                (c(0.0, 0.0), c(9000.0, 0.0)),
                (c(9000.0, 0.0), c(9000.0, 7000.0)),
                (c(9000.0, 7000.0), c(0.0, 7000.0)),
                (c(0.0, 7000.0), c(0.0, 0.0)),
            ] {
                items.push(wall(next(), lvl, a, b, &facade));
            }
            for (a, b) in [
                (c(3000.0, 0.0), c(3000.0, 7000.0)),
                (c(6000.0, 0.0), c(6000.0, 4000.0)),
                (c(3000.0, 4000.0), c(9000.0, 4000.0)),
                (c(0.0, 3500.0), c(3000.0, 3500.0)),
            ] {
                items.push(wall(next(), lvl, a, b, &partition));
            }
            for k in 0..6 {
                items.push(socket(next(), lvl, c(500.0 + f64::from(k) * 1400.0, 400.0)));
            }
        }
    }
    let rdc = id(1000);
    for i in 0..extra {
        let (x, y) = (
            f64::from(i % 1000) * 1000.0,
            -20_000.0 - f64::from(i / 1000) * 1000.0,
        );
        items.push(wall(
            next(),
            rdc,
            [x, y],
            [x + 600.0, y],
            &[("masonry", 200.0)],
        ));
    }
    (
        Scene {
            items,
            ..Default::default()
        },
        rdc,
    )
}

fn main() {
    let mut args = std::env::args().skip(1);
    let seconds: u64 = args.next().and_then(|s| s.parse().ok()).unwrap_or(10);
    let extra: u32 = args.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let (scene, rdc) = building(extra);
    let mut r = PlanRenderer::new(Adapter::Auto).expect("adaptateur graphique");
    println!("adaptateur : {}", r.gpu().describe());
    println!(
        "éléments : {} (niveau 0 : {})",
        scene.items.len(),
        scene.on_level(rdc).count()
    );

    let mut v = PlanView {
        viewport: [1280, 800],
        center: [31_500.0, 7000.0],
        zoom: 1.0,
        ..PlanView::default()
    };
    let start = Instant::now();
    r.render(&scene, &v, Some(rdc));
    println!(
        "premier pavage : {:.0} ms",
        start.elapsed().as_secs_f64() * 1e3
    );

    let mut frames: Vec<Duration> = Vec::new();
    let end = Instant::now() + Duration::from_secs(seconds);
    let mut t = 0.0f64;
    while Instant::now() < end {
        // Panoramique circulaire et zoom de 0,5 à 4 autour du centre.
        t += 0.02;
        v.center = [31_500.0 + 20_000.0 * t.cos(), 7000.0 + 6000.0 * t.sin()];
        v.zoom = 2f64.powf(1.5 * (t * 0.7).sin() + 0.5);
        let s = Instant::now();
        r.render(&scene, &v, Some(rdc));
        frames.push(s.elapsed());
    }
    frames.sort();
    let pct = |p: f64| frames[((frames.len() - 1) as f64 * p) as usize].as_secs_f64() * 1e3;
    let mean = frames.iter().sum::<Duration>().as_secs_f64() / frames.len() as f64;
    println!(
        "images : {}  médiane {:.2} ms  p99 {:.2} ms  moyenne {:.0} i/s",
        frames.len(),
        pct(0.5),
        pct(0.99),
        1.0 / mean
    );
    println!("budgets : REQ-08 ≥ 60 i/s ; REQ-15 p99 ≤ 8,3 ms (machine de référence)");
    println!("pavages : {}", r.tessellations);
}
