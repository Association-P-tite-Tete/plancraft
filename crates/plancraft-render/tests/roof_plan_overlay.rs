//! S15.5/REQ-03, REQ-04 : surimpression de la toiture sélectionnée en vue plan (contour
//! d'égout, flèches et pentes des pans) ; maison 10 × 8 m, deux pans à 35°.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{Env, Workspace};
use plancraft_model::ProjectId;
use plancraft_render::model::{roof_overlay, slope_text, SlopeUnit, ROOF_SELECTED, ROOF_SLOPE};
use plancraft_render::scene::Item;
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

fn overlay(unit: SlopeUnit) -> Vec<Item> {
    let (p, roof) = house();
    roof_overlay(&p, &p.levels[0], roof, unit)
}

fn house() -> (plancraft_model::Project, ProjectId) {
    let reg = plancraft_render::command::registry();
    let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
    let doc = reg
        .execute("project.new", json!({"name": "Maison"}), &mut ws)
        .unwrap()
        .output["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let level = ws.docs[&doc].project.levels[0].id;
    reg.execute(
        "wall.create",
        json!({"doc": doc, "level_id": level, "points": [[100, 100], [9900, 100], [9900, 7900], [100, 7900]],
               "closed": true, "thickness": 200, "height": 2500}),
        &mut ws,
    )
    .unwrap();
    let roof: ProjectId = serde_json::from_value(
        reg.execute(
            "roof.generate",
            json!({"doc": doc, "level_id": level, "shape": "gable", "pitch_deg": 35,
                   "eave_overhang": 400, "verge_overhang": 200}),
            &mut ws,
        )
        .unwrap()
        .output["roof_id"]
            .clone(),
    )
    .unwrap();
    (ws.docs[&doc].project.clone(), roof)
}

/// REQ-03 : contour d'égout de la toiture sélectionnée, débords compris.
#[test]
fn req03_contour() {
    let items = overlay(SlopeUnit::Degrees);
    let contour: Vec<&Item> = items
        .iter()
        .filter(|i| i.category == ROOF_SELECTED)
        .collect();
    assert_eq!(contour.len(), 1);
    let pts = contour[0].shape.points();
    assert_eq!(pts.len(), 5, "contour fermé : {pts:?}");
    let (xs, ys): (Vec<f64>, Vec<f64>) = pts.iter().map(|p| (p[0], p[1])).unzip();
    let min = |v: &[f64]| v.iter().copied().fold(f64::INFINITY, f64::min);
    let max = |v: &[f64]| v.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    // Égouts au sud et au nord (400), rives à l'ouest et à l'est (200).
    assert!((min(&ys) + 400.0).abs() < 1e-6 && (max(&ys) - 8400.0).abs() < 1e-6);
    assert!((min(&xs) + 200.0).abs() < 1e-6 && (max(&xs) - 10_200.0).abs() < 1e-6);
}

/// REQ-04 : une flèche descendante et la pente sur chaque pan, en degrés ou en pourcentage.
#[test]
fn req04_fleches_et_pentes() {
    assert_eq!(slope_text(35.0, SlopeUnit::Degrees), "35°");
    assert_eq!(slope_text(35.0, SlopeUnit::Percent), "70 %");
    let items = overlay(SlopeUnit::Percent);
    let texts: Vec<&str> = items.iter().filter_map(|i| i.text.as_deref()).collect();
    assert_eq!(texts, ["70 %", "70 %"]);
    let deg = overlay(SlopeUnit::Degrees);
    let texts: Vec<&str> = deg.iter().filter_map(|i| i.text.as_deref()).collect();
    assert_eq!(texts, ["35°", "35°"]);
    // Corps de flèche : un trait par pan, dans le sens de la descente (nord-sud).
    let bodies: Vec<&Item> = items
        .iter()
        .filter(|i| i.category == ROOF_SLOPE && i.shape.points().len() == 2)
        .filter(|i| {
            let p = i.shape.points();
            (p[1][0] - p[0][0]).abs() < 1e-6 && (p[1][1] - p[0][1]).abs() > 700.0
        })
        .collect();
    assert_eq!(bodies.len(), 2);
    for b in bodies {
        let p = b.shape.points();
        // La pointe est du côté de l'égout (loin du faîtage à y = 4000).
        assert!((p[1][1] - 4000.0).abs() > (p[0][1] - 4000.0).abs());
    }
    assert!(plancraft_render::text::drawable("70 %"));
}

/// Plan de toiture : les deux unités à côté de chaque flèche, sans la croiser.
#[test]
fn plan_de_toiture_pentes_ecrites() {
    let (p, _) = house();
    let items = plancraft_render::model::roof_slopes(&p);
    let texts: Vec<&Item> = items.iter().filter(|i| i.text.is_some()).collect();
    assert_eq!(texts.len(), 2);
    for t in &texts {
        assert_eq!(t.text.as_deref(), Some("35° (70 %)"));
    }
    // Flèches nord-sud au même x : chaque texte est entièrement d'un côté.
    let x = items
        .iter()
        .find(|i| i.category == ROOF_SLOPE && i.text.is_none())
        .unwrap()
        .shape
        .points()[0][0];
    for t in texts {
        let b = t.bbox();
        assert!(b[2] < x || b[0] > x, "{b:?} {x}");
    }
}
