//! S15.1 : squelette droit pondéré (pans, croupes, pignons, noues des plans en L et en T).

use plancraft_geom::roof_skeleton::{height_at, skeleton, ArcKind, SkelEdge, Skeleton};

type Point = [f64; 2];

/// Côtés d'un contour : `kinds[i]` = pente en degrés du côté i (0 : pignon), départ à 0.
fn edges(pts: &[Point], slopes: &[f64]) -> Vec<SkelEdge> {
    let n = pts.len();
    (0..n)
        .map(|i| SkelEdge {
            a: pts[i],
            b: pts[(i + 1) % n],
            speed: if slopes[i] == 0.0 {
                0.0
            } else {
                1.0 / slopes[i].to_radians().tan()
            },
            start: 0.0,
        })
        .collect()
}

fn plan_area(s: &Skeleton) -> f64 {
    s.facets
        .iter()
        .map(|f| {
            let n = f.pts.len();
            (0..n)
                .map(|k| {
                    let (a, b) = (f.pts[k], f.pts[(k + 1) % n]);
                    a[0] * b[1] - a[1] * b[0]
                })
                .sum::<f64>()
                / 2.0
        })
        .sum()
}

fn count(s: &Skeleton, kind: ArcKind) -> usize {
    s.arcs.iter().filter(|a| a.kind == kind).count()
}

fn max_z(s: &Skeleton) -> f64 {
    s.facets
        .iter()
        .flat_map(|f| f.pts.iter().map(|p| p[2]))
        .fold(f64::NEG_INFINITY, f64::max)
}

const RECT: [Point; 4] = [
    [0.0, 0.0],
    [10_000.0, 0.0],
    [10_000.0, 8_000.0],
    [0.0, 8_000.0],
];

#[test]
fn rectangle_quatre_pans() {
    let s = skeleton(&edges(&RECT, &[45.0; 4])).unwrap();
    assert!((plan_area(&s) - 80_000_000.0).abs() < 1.0, "couvre tout");
    assert!((max_z(&s) - 4000.0).abs() < 1e-6);
    assert_eq!(count(&s, ArcKind::Hip), 4);
    assert_eq!(count(&s, ArcKind::Ridge), 1);
    assert_eq!(count(&s, ArcKind::Valley), 0);
    assert_eq!(count(&s, ArcKind::Eave), 4);
    let r = s.arcs.iter().find(|a| a.kind == ArcKind::Ridge).unwrap();
    assert!(((r.a[0] - r.b[0]).abs() - 2000.0).abs() < 1e-6);
    assert!((height_at(&s.facets, [5000.0, 4000.0]).unwrap() - 4000.0).abs() < 1e-6);
    assert!((height_at(&s.facets, [5000.0, 1000.0]).unwrap() - 1000.0).abs() < 1e-6);
}

#[test]
fn rectangle_deux_pans_pignons() {
    let s = skeleton(&edges(&RECT, &[35.0, 0.0, 35.0, 0.0])).unwrap();
    assert!((plan_area(&s) - 80_000_000.0).abs() < 1.0);
    let tan = 35f64.to_radians().tan();
    assert!((max_z(&s) - 4000.0 * tan).abs() < 1e-6);
    assert_eq!(count(&s, ArcKind::Hip), 0);
    assert_eq!(count(&s, ArcKind::Rake), 4);
    let r: Vec<_> = s.arcs.iter().filter(|a| a.kind == ArcKind::Ridge).collect();
    assert_eq!(r.len(), 1);
    assert!(((r[0].a[0] - r[0].b[0]).abs() - 10_000.0).abs() < 1e-6);
}

/// Pentes différentes : le faîtage se déplace vers le pan le moins pentu.
#[test]
fn pentes_differentes() {
    let s = skeleton(&edges(&RECT, &[45.0, 0.0, 30.0, 0.0])).unwrap();
    let r = s.arcs.iter().find(|a| a.kind == ArcKind::Ridge).unwrap();
    // y·tan45 = (8000 − y)·tan30.
    let t30 = 30f64.to_radians().tan();
    let y = 8000.0 * t30 / (1.0 + t30);
    assert!((r.a[1] - y).abs() < 1e-6, "{}", r.a[1]);
}

const L: [Point; 6] = [
    [0.0, 0.0],
    [10_000.0, 0.0],
    [10_000.0, 5_000.0],
    [5_000.0, 5_000.0],
    [5_000.0, 9_000.0],
    [0.0, 9_000.0],
];

fn l_area() -> f64 {
    10_000.0 * 5_000.0 + 5_000.0 * 4_000.0
}

/// Plan en L à croupes : une noue partie de l'angle rentrant.
#[test]
fn plan_en_l_croupes() {
    let s = skeleton(&edges(&L, &[40.0; 6])).unwrap();
    assert!((plan_area(&s) - l_area()).abs() < 1.0);
    assert_eq!(count(&s, ArcKind::Valley), 1);
    assert_eq!(count(&s, ArcKind::Hip), 5);
    let tan = 40f64.to_radians().tan();
    assert!((max_z(&s) - 2500.0 * tan).abs() < 1e-6);
    // Faîtages des deux ailes.
    assert!(count(&s, ArcKind::Ridge) >= 2);
}

/// Plan en L à pignons au bout des ailes : deux faîtages, une noue.
#[test]
fn plan_en_l_pignons() {
    // Côtés : sud, est (pignon), nord aile, ouest de l'aile nord... bout nord (pignon), ouest.
    let s = skeleton(&edges(&L, &[40.0, 0.0, 40.0, 40.0, 0.0, 40.0])).unwrap();
    assert!((plan_area(&s) - l_area()).abs() < 1.0);
    assert_eq!(count(&s, ArcKind::Valley), 1);
    let ridges: Vec<_> = s.arcs.iter().filter(|a| a.kind == ArcKind::Ridge).collect();
    assert_eq!(ridges.len(), 2, "{ridges:?}");
    let tan = 40f64.to_radians().tan();
    for r in &ridges {
        assert!((r.a[2] - 2500.0 * tan).abs() < 1e-6);
    }
}

/// Plan en T à croupes : deux noues.
#[test]
fn plan_en_t() {
    let t: [Point; 8] = [
        [0.0, 0.0],
        [12_000.0, 0.0],
        [12_000.0, 5_000.0],
        [8_000.0, 5_000.0],
        [8_000.0, 10_000.0],
        [4_000.0, 10_000.0],
        [4_000.0, 5_000.0],
        [0.0, 5_000.0],
    ];
    let s = skeleton(&edges(&t, &[35.0; 8])).unwrap();
    assert!((plan_area(&s) - (60_000_000.0 + 20_000_000.0)).abs() < 1.0);
    assert_eq!(count(&s, ArcKind::Valley), 2);
}

/// Débords : côtés qui partent plus bas, au bord du débord.
#[test]
fn depart_plus_bas() {
    let tan = 35f64.to_radians().tan();
    let pts = [
        [-400.0, -400.0],
        [10_400.0, -400.0],
        [10_400.0, 8_400.0],
        [-400.0, 8_400.0],
    ];
    let mut e = edges(&pts, &[35.0; 4]);
    for x in &mut e {
        x.start = -400.0 * tan;
    }
    let s = skeleton(&e).unwrap();
    assert!((max_z(&s) - 4000.0 * tan).abs() < 1e-6);
    assert!((height_at(&s.facets, [5000.0, 0.0]).unwrap()).abs() < 1e-6);
}

#[test]
fn contours_degeneres() {
    assert!(skeleton(&edges(&RECT[..2], &[30.0; 2])).is_none());
    // Tout en pignons : rien ne monte, pas de pan.
    let s = skeleton(&edges(&RECT, &[0.0; 4])).unwrap();
    assert!(s.facets.is_empty());
}
