//! S00.5 : projets de référence (REQ-01, REQ-02, REQ-08), mesure d'ouverture (REQ-03) et verdict
//! des budgets (REQ-04, REQ-05, REQ-09).

use std::time::Duration;

use plancraft_bench::{
    house, measure_open, percentile, tower, write_reference, Frames, Report, Stats,
    DWELLINGS_PER_STOREY, DWELLING_STOREYS,
};
use serde_json::json;

#[test]
fn req01_maison_r1_d_environ_90_m2_habitables() {
    let mut b = house();
    let r = b.ok("surface.report", json!({}));
    let habitable = r["totals"]["habitable_mm2"]
        .as_f64()
        .expect("surface habitable")
        / 1e6;
    assert!((85.0..=95.0).contains(&habitable), "{habitable} m²");
    let p = b.project();
    assert_eq!(p.levels.len(), 3, "cave, rez-de-chaussée, étage");
}

#[test]
fn req02_contenu_representatif() {
    let mut b = house();
    let d = b.ok("project.describe", json!({"detail": "summary"}));
    let mut counts = std::collections::BTreeMap::<String, u64>::new();
    for level in d["levels"].as_array().unwrap() {
        for (k, v) in level["counts"].as_object().unwrap() {
            *counts.entry(k.clone()).or_default() += v.as_u64().unwrap();
        }
    }
    // Murs et cloisons, ouvertures, pièces, escalier, électricité, plomberie et cuisine.
    for category in [
        "wall",
        "door",
        "window",
        "room",
        "stair",
        "electrical",
        "plumbing",
        "pipe",
        "cabinet",
    ] {
        assert!(
            counts.get(category).copied().unwrap_or(0) > 0,
            "{category} : {counts:?}"
        );
    }
}

#[test]
fn req03_ouverture_mesuree() {
    let path = write_reference("test-maison-r1-cave", house);
    let s = measure_open(&path, 3);
    assert_eq!(s.runs, 3);
    assert!(s.median_ms > 0.0 && s.median_ms <= s.max_ms);
}

#[test]
fn req08_immeuble_de_120_logements() {
    let b = tower();
    let p = b.project();
    assert_eq!(p.levels.len(), DWELLING_STOREYS + 1, "R+0 à R+8");
    assert_eq!(DWELLING_STOREYS * DWELLINGS_PER_STOREY, 120);
    // Chaque logement a une porte palière sur le couloir et une porte intérieure.
    let doors: usize = p.levels[1..]
        .iter()
        .flat_map(|l| &l.walls)
        .flat_map(|w| &w.openings)
        .filter(|o| o.kind == plancraft_model::OpeningKind::Swing)
        .count();
    assert_eq!(doors, 120 * 2);
    // Deux pièces au moins par logement.
    let rooms: usize = p.levels[1..].iter().map(|l| l.rooms.len()).sum();
    assert!(rooms >= 240, "{rooms} pièces");
}

#[test]
fn statistiques() {
    let ms = |v: &[u64]| {
        v.iter()
            .map(|&m| Duration::from_millis(m))
            .collect::<Vec<_>>()
    };
    let s = Stats::of(&ms(&[5, 1, 3, 2, 4]));
    assert_eq!(s.median_ms, 3.0);
    assert_eq!(s.p99_ms, 5.0);
    assert_eq!(Stats::of(&ms(&[4, 1, 3, 2])).median_ms, 2.5);
    let sorted: Vec<f64> = (1..=200).map(f64::from).collect();
    assert_eq!(percentile(&sorted, 0.99), 198.0);
}

fn stats(median: f64) -> Stats {
    Stats {
        runs: 10,
        median_ms: median,
        p99_ms: median,
        max_ms: median,
    }
}

fn report(open: f64) -> Report {
    Report {
        open_house: stats(open),
        open_tower: stats(open * 4.0),
        frames: None,
        wasm_gzip_bytes: None,
    }
}

#[test]
fn req04_seuil_de_2_s() {
    assert!(report(1999.0).check(None).failures.is_empty());
    // Délai artificiel de 2,5 s : échec.
    let v = report(2500.0).check(None);
    assert_eq!(v.failures.len(), 1, "{v:?}");
}

#[test]
fn req05_regression_de_plus_de_20_pourcent() {
    let main = report(100.0);
    assert!(
        report(120.0).check(Some(&main)).warnings.is_empty(),
        "20 % pile : pas d'alerte"
    );
    let v = report(130.0).check(Some(&main));
    assert_eq!(v.warnings.len(), 1, "{v:?}");
    assert!(v.failures.is_empty());
    // Sans résultat de main : pas de comparaison.
    assert!(report(130.0).check(None).warnings.is_empty());
}

#[test]
fn req09_budgets_de_trame_et_de_wasm() {
    let frames = |software: bool, plan: f64, d3: f64| Frames {
        adapter: "test".into(),
        software,
        plan: stats(plan),
        view3d: stats(d3),
        sun: Some(stats(100.0)),
        sun_step: Some(stats(100.0)),
    };
    let mut r = report(100.0);
    r.frames = Some(frames(false, 8.0, 16.0));
    assert!(r.check(None).failures.is_empty());
    r.frames = Some(frames(false, 9.0, 17.0));
    assert_eq!(r.check(None).failures.len(), 2);
    // Ombres de l'heure choisie : 100 ms (S24.24/REQ-06).
    let mut slow = frames(false, 8.0, 16.0);
    slow.sun = Some(stats(101.0));
    r.frames = Some(slow.clone());
    assert_eq!(r.check(None).failures.len(), 1);
    // Et pour le pas entier du curseur (#674).
    slow.sun_step = Some(stats(101.0));
    r.frames = Some(slow);
    assert_eq!(r.check(None).failures.len(), 2);
    // Adaptateur logiciel : signalé, sans échec.
    r.frames = Some(frames(true, 90.0, 170.0));
    let v = r.check(None);
    assert!(v.failures.is_empty());
    assert!(v.warnings.is_empty());
    assert_eq!(v.notes.len(), 2);
    // wasm compressé à 16 Mo : échec.
    r.frames = None;
    r.wasm_gzip_bytes = Some(16_000_000);
    assert_eq!(r.check(None).failures.len(), 1);
    r.wasm_gzip_bytes = Some(15_000_000);
    assert!(r.check(None).failures.is_empty());
}

#[test]
fn rapport_json_et_markdown() {
    let r = report(120.0);
    let back: Report = serde_json::from_slice(&serde_json::to_vec(&r).unwrap()).unwrap();
    assert_eq!(back, r);
    let md = r.markdown(Some(&report(100.0)), &r.check(Some(&report(100.0))));
    assert!(md.contains("120.0 ms"));
    assert!(md.contains("100.0 ms"));
}

#[test]
fn taille_compressee_du_wasm() {
    let path = plancraft_bench::work_dir().join("test-gzip.bin");
    std::fs::write(&path, vec![0u8; 1_000_000]).unwrap();
    let size = plancraft_bench::gzip_size(&path).unwrap();
    assert!(size > 0 && size < 10_000, "{size}");
}
