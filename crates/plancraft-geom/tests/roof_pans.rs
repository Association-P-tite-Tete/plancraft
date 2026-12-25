//! S15.1 : géométrie des toitures par pans (pente et débords par côté, types de côtés, plan en
//! L, lucarnes, fenêtres de toit, vues).

use plancraft_geom::roof::{compute, default_edges, RoofGeometry};
use plancraft_geom::roof_skeleton::ArcKind;
use plancraft_model::{
    Dormer, DormerKind, Project, ProjectId, Roof, RoofEdge, RoofEdgeKind, RoofShape, RoofWindow,
    Wall, WallAlignment,
};

type Point = [f64; 2];

fn id(n: u128) -> ProjectId {
    ProjectId::from_u128(n)
}

fn wall(n: u128, a: Point, b: Point) -> Wall {
    Wall {
        id: id(n),
        start: a,
        end: b,
        thickness: 200.0,
        height: 2500.0,
        alignment: WallAlignment::Center,
        walltype_id: None,
        reference: None,
        category: Default::default(),
        linings: Vec::new(),
        openings: Vec::new(),
        niches: Vec::new(),
        shape: None,
    }
}

/// Murs tracés au milieu dont les faces extérieures suivent le contour `pts` décalé de 100.
fn ring(pts: &[Point]) -> Vec<Wall> {
    let n = pts.len();
    (0..n)
        .map(|k| wall(10 + k as u128, pts[k], pts[(k + 1) % n]))
        .collect()
}

/// Faces extérieures `[0, 10 000] × [0, 8 000]` ; côtés 0 sud, 1 est, 2 nord, 3 ouest.
fn rect() -> Vec<Wall> {
    ring(&[
        [100.0, 100.0],
        [9900.0, 100.0],
        [9900.0, 7900.0],
        [100.0, 7900.0],
    ])
}

/// Plan en L : faces extérieures (0,0) (10 000,0) (10 000,5 000) (5 000,5 000) (5 000,8 000)
/// (0,8 000).
fn ell() -> Vec<Wall> {
    ring(&[
        [100.0, 100.0],
        [9900.0, 100.0],
        [9900.0, 4900.0],
        [4900.0, 4900.0],
        [4900.0, 7900.0],
        [100.0, 7900.0],
    ])
}

fn project(walls: Vec<Wall>) -> Project {
    let mut p = Project::new(
        id(1),
        id(2),
        "Essai",
        "FR",
        None,
        plancraft_model::Timestamp("2026-12-18T00:00:00Z".into()),
    );
    p.levels[0].walls = walls;
    p
}

fn edge(kind: RoofEdgeKind) -> RoofEdge {
    RoofEdge {
        kind,
        slope_deg: None,
        eave_overhang: None,
        verge_overhang: None,
    }
}

fn roof(shape: RoofShape) -> Roof {
    Roof {
        id: id(99),
        shape,
        pitch_deg: 35.0,
        ridge_direction_deg: None,
        eave_overhang: 0.0,
        verge_overhang: 0.0,
        thickness: 250.0,
        base_height: None,
        edges: Vec::new(),
        dormers: Vec::new(),
        windows: Vec::new(),
        framing: None,
    }
}

/// Toiture par pans du contour, types par défaut.
fn by_sides(p: &Project, shape: RoofShape) -> Roof {
    let mut r = roof(shape);
    r.edges = default_edges(p, &p.levels[0], &r)
        .unwrap()
        .into_iter()
        .map(|(_, k)| edge(k))
        .collect();
    r
}

fn count(g: &RoofGeometry, kind: ArcKind) -> usize {
    g.lines.iter().filter(|a| a.kind == kind).count()
}

/// Les côtés se numérotent de la même façon en toiture simple et par pans, et le résultat est
/// le même sur un rectangle.
#[test]
fn simple_et_par_pans_identiques_sur_un_rectangle() {
    let p = project(rect());
    for shape in [RoofShape::Gable, RoofShape::Hip] {
        let a = compute(&p, &p.levels[0], &roof(shape)).unwrap();
        let r = by_sides(&p, shape);
        assert_eq!(r.edges.len(), 4);
        assert_eq!(r.edges[0].kind, RoofEdgeKind::Eave, "côté 0 = sud");
        let b = compute(&p, &p.levels[0], &r).unwrap();
        assert!(b.follows_outline);
        for q in [[5000.0, 4000.0], [2000.0, 1000.0], [9000.0, 7000.0]] {
            assert!((a.top_at(q).unwrap() - b.top_at(q).unwrap()).abs() < 1e-6);
        }
        assert_eq!(a.pans.len(), b.pans.len());
    }
}

/// REQ-01 : pan sud passé de 35° à 45°, le faîtage se déplace vers le sud (dessus des pans, dont
/// l'épaisseur à la verticale dépend de la pente).
#[test]
fn req01_pente_par_pan() {
    let p = project(rect());
    let mut r = by_sides(&p, RoofShape::Gable);
    r.edges[0].slope_deg = Some(45.0);
    let g = compute(&p, &p.levels[0], &r).unwrap();
    let (tan, rad) = (35f64.to_radians().tan(), |d: f64| d.to_radians());
    let vt = |d: f64| 250.0 / rad(d).cos();
    let y = (8000.0 * tan + vt(35.0) - vt(45.0)) / (1.0 + tan);
    let [a, b] = g.ridge;
    assert!(
        (a[1] - y).abs() < 1e-6 && (b[1] - y).abs() < 1e-6,
        "{a:?} {y}"
    );
    assert!((g.pan(0).unwrap().slope_deg - 45.0).abs() < 1e-12);
}

/// REQ-02 : côté est en croupe, deux arêtiers.
#[test]
fn req02_croupe_sur_un_cote() {
    let p = project(rect());
    let mut r = by_sides(&p, RoofShape::Gable);
    r.edges[1].kind = RoofEdgeKind::Hip;
    let g = compute(&p, &p.levels[0], &r).unwrap();
    assert_eq!(count(&g, ArcKind::Hip), 2);
    assert_eq!(g.pans.len(), 3);
    assert_eq!(g.gables.len(), 1, "pignon ouest seul");
    // Le faîtage s'arrête à 4 m du mur est.
    let xmax = g.ridge[0][0].max(g.ridge[1][0]);
    assert!((xmax - 6000.0).abs() < 1e-6, "{xmax}");
}

/// REQ-03 : débord d'égout de 500 au sud seulement, rive de 200 à l'ouest.
#[test]
fn req03_debords_par_pan() {
    let p = project(rect());
    let mut r = by_sides(&p, RoofShape::Gable);
    r.edges[0].eave_overhang = Some(500.0);
    r.edges[3].verge_overhang = Some(200.0);
    let g = compute(&p, &p.levels[0], &r).unwrap();
    let pts: Vec<Point> = g.surface.iter().flat_map(|f| f.plan()).collect();
    let min = |k: usize| pts.iter().map(|q| q[k]).fold(f64::INFINITY, f64::min);
    let max = |k: usize| pts.iter().map(|q| q[k]).fold(f64::NEG_INFINITY, f64::max);
    assert!((min(1) + 500.0).abs() < 1e-6, "égout sud 500");
    assert!((max(1) - 8000.0).abs() < 1e-6, "égout nord sans débord");
    assert!((min(0) + 200.0).abs() < 1e-6, "rive ouest 200");
    assert!((max(0) - 10_000.0).abs() < 1e-6, "rive est sans débord");
    // Égouts à la même altitude au droit des murs.
    let s = g.top_at([5000.0, 0.0]).unwrap();
    let n = g.top_at([5000.0, 8000.0]).unwrap();
    assert!((s - n).abs() < 1e-6);
}

/// REQ-04 : plan en L. Croupes partout : une noue ; pignons aux deux bouts : deux faîtages et
/// une noue ; toiture non simplifiée.
#[test]
fn req04_plan_en_l() {
    let p = project(ell());
    let mut r = by_sides(&p, RoofShape::Hip);
    for e in &mut r.edges {
        e.kind = RoofEdgeKind::Eave;
    }
    let g = compute(&p, &p.levels[0], &r).unwrap();
    assert!(!g.simplified);
    assert_eq!(g.outline.len(), 6);
    assert_eq!(count(&g, ArcKind::Valley), 1);
    assert_eq!(count(&g, ArcKind::Hip), 5);
    // Pignons aux bouts des deux ailes (côtés est et nord de l'aile).
    r.edges[1].kind = RoofEdgeKind::Gable;
    r.edges[4].kind = RoofEdgeKind::Gable;
    let g = compute(&p, &p.levels[0], &r).unwrap();
    assert_eq!(count(&g, ArcKind::Ridge), 2, "{:?}", g.lines);
    assert_eq!(count(&g, ArcKind::Valley), 1);
    assert_eq!(g.gables.len(), 2);
    // Dans la cour du L : pas de toit.
    assert!(g.top_at([7500.0, 6500.0]).is_none());
}

fn dormer(kind: DormerKind, plane: u32, at: Point, w: f64, h: f64) -> Dormer {
    Dormer {
        id: id(300),
        plane,
        kind,
        position: at,
        width: w,
        height: h,
        slope_deg: None,
        placement: Default::default(),
        opening_id: None,
    }
}

/// REQ-05 : jacobine 1200 × 1400 sur le pan sud : pan percé, faces de la lucarne fermées.
#[test]
fn req05_lucarnes() {
    let p = project(rect());
    for kind in [
        DormerKind::Gable,
        DormerKind::Shed,
        DormerKind::Reverse,
        DormerKind::Hip,
    ] {
        let mut r = roof(RoofShape::Gable);
        r.dormers
            .push(dormer(kind, 0, [5000.0, 800.0], 1200.0, 1400.0));
        let g = compute(&p, &p.levels[0], &r).unwrap();
        assert_eq!(g.dormers.len(), 1, "{kind:?}");
        let d = &g.dormers[0];
        // Pan percé juste derrière la façade, entier à côté.
        assert!(!g.covers([5000.0, 900.0]), "{kind:?} percé");
        assert!(g.covers([3000.0, 900.0]));
        assert!(g.top_at([5000.0, 900.0]).is_some(), "dessus non percé");
        // Pied de façade sur le pan.
        let zf = g.top_at([5000.0, 800.0]).unwrap();
        let low = d
            .faces
            .iter()
            .flat_map(|(_, f)| f.iter().map(|q| q[2]))
            .fold(f64::INFINITY, f64::min);
        assert!((low - zf).abs() < 1e-6);
        let high = d
            .faces
            .iter()
            .flat_map(|(_, f)| f.iter().map(|q| q[2]))
            .fold(f64::NEG_INFINITY, f64::max);
        assert!(high >= zf + 1400.0 - 1e-6);
    }
    // Hors du pan : écartée.
    let mut r = roof(RoofShape::Gable);
    r.dormers.push(dormer(
        DormerKind::Gable,
        0,
        [9800.0, 800.0],
        1200.0,
        1400.0,
    ));
    assert!(compute(&p, &p.levels[0], &r).unwrap().dormers.is_empty());
    // Trop haute pour le pan (dépasse le faîtage).
    let mut r = roof(RoofShape::Gable);
    r.dormers
        .push(dormer(DormerKind::Shed, 0, [5000.0, 800.0], 1200.0, 3000.0));
    assert!(compute(&p, &p.levels[0], &r).unwrap().dormers.is_empty());
}

/// S15.7 : capucine 1200 × 1000 à trois pans : croupe au-dessus d'une façade rectangulaire, même
/// pente partout, corps fermé au-dessus du pan, avec ou sans faîtage.
#[test]
fn s15_7_capucine() {
    use plancraft_geom::roof::DormerPart;
    use plancraft_geom::roof_skeleton::ArcKind;
    let p = project(rect());
    for (height, slope, expected, ridges) in [
        (1000.0, None, 45.0_f64, 1),
        (1000.0, Some(35.0), 35.0, 1),
        // Trop basse et trop plate pour un faîtage : la croupe rejoint le pan avant.
        (150.0, Some(10.0), 10.0, 0),
    ] {
        let mut r = roof(RoofShape::Gable);
        let mut x = dormer(DormerKind::Hip, 0, [5000.0, 800.0], 1200.0, height);
        x.slope_deg = slope;
        r.dormers.push(x);
        let g = compute(&p, &p.levels[0], &r).unwrap();
        let d = &g.dormers[0];
        let of = |k: DormerPart| d.faces.iter().filter(move |(q, _)| *q == k).map(|(_, f)| f);
        let count = |k: ArcKind| d.lines.iter().filter(|(q, _)| *q == k).count();
        assert_eq!((count(ArcKind::Hip), count(ArcKind::Ridge)), (2, ridges));
        // Façade : la seule face verticale au nu, à quatre sommets.
        let front: Vec<_> = of(DormerPart::Wall)
            .filter(|f| f.iter().all(|q| (q[1] - 800.0).abs() < 1e-6))
            .collect();
        assert_eq!(front.len(), 1);
        assert_eq!(front[0].len(), 4);
        // Trois pans, tous à la pente demandée et tournés vers le haut.
        let normal = |f: &[[f64; 3]]| {
            let mut n = [0.0; 3];
            for k in 0..f.len() {
                let (a, b) = (f[k], f[(k + 1) % f.len()]);
                n[0] += a[1] * b[2] - a[2] * b[1];
                n[1] += a[2] * b[0] - a[0] * b[2];
                n[2] += a[0] * b[1] - a[1] * b[0];
            }
            n
        };
        assert_eq!(of(DormerPart::Roof).count(), 3);
        let mut plan = 0.0;
        for f in of(DormerPart::Roof) {
            let n = normal(f);
            let got = n[0].hypot(n[1]).atan2(n[2]).to_degrees();
            assert!((got - expected).abs() < 1e-6, "pente {got}");
            plan += n[2] / 2.0;
        }
        // Vus de dessus, les trois pans couvrent juste le percement : ni trou, ni saillie.
        let hole = plancraft_geom::signed_area(&d.footprint);
        assert!((plan - hole).abs() < 1.0, "{plan} contre {hole}");
        // Chaque arête est partagée par deux faces, ou posée sur le pan.
        let key = |q: &[f64; 3]| q.map(|v| (v * 100.0).round() as i64);
        let mut seen = std::collections::HashMap::new();
        for f in of(DormerPart::Roof).chain(of(DormerPart::Wall)) {
            for k in 0..f.len() {
                let (a, b) = (f[k], f[(k + 1) % f.len()]);
                let pair = (key(&a).min(key(&b)), key(&a).max(key(&b)));
                seen.entry(pair).or_insert((0, a, b)).0 += 1;
            }
        }
        for (n, a, b) in seen.values() {
            let on = |q: &[f64; 3]| (g.top_at([q[0], q[1]]).unwrap() - q[2]).abs() < 1e-6;
            assert!(*n == 2 || (*n == 1 && on(a) && on(b)), "{n} {a:?} {b:?}");
        }
    }
}

/// REQ-06 : fenêtre de toit 780 × 980 sur le pan nord : pan percé de 780 × 980 · cos α en plan.
#[test]
fn req06_fenetre_de_toit() {
    let p = project(rect());
    let mut r = roof(RoofShape::Gable);
    r.windows.push(RoofWindow {
        id: id(400),
        plane: 2,
        position: [5000.0, 6000.0],
        width: 780.0,
        height: 980.0,
        operation: Default::default(),
        open_deg: None,
        grid: None,
    });
    let g = compute(&p, &p.levels[0], &r).unwrap();
    assert_eq!(g.windows.len(), 1);
    let w = &g.windows[0];
    let ys: Vec<f64> = w.footprint.iter().map(|q| q[1]).collect();
    let depth = ys.iter().copied().fold(f64::NEG_INFINITY, f64::max)
        - ys.iter().copied().fold(f64::INFINITY, f64::min);
    assert!((depth - 980.0 * 35f64.to_radians().cos()).abs() < 1e-6);
    assert!(!g.covers([5000.0, 6000.0]));
    assert!(g.covers([5000.0, 6600.0]));
    // Vitrage sur le dessus du pan.
    for q in &w.outline {
        assert!((q[2] - g.top_at([q[0], q[1]]).unwrap()).abs() < 1e-6);
    }
    // Hors du pan (déborde du faîtage) : écartée.
    r.windows[0].position = [5000.0, 4200.0];
    assert!(compute(&p, &p.levels[0], &r).unwrap().windows.is_empty());
}

/// REQ-07 : façade et coupe d'une maison en L à croupe avec deux lucarnes.
#[test]
fn req07_vues_maison_en_l() {
    let mut p = project(ell());
    let mut r = by_sides(&p, RoofShape::Hip);
    r.edges[4].kind = RoofEdgeKind::Gable;
    r.dormers
        .push(dormer(DormerKind::Gable, 0, [5800.0, 300.0], 1200.0, 900.0));
    let mut d2 = dormer(DormerKind::Shed, 0, [7600.0, 300.0], 1000.0, 700.0);
    d2.id = id(301);
    r.dormers.push(d2);
    p.levels[0].roofs.push(r);
    let g = compute(&p, &p.levels[0], &p.levels[0].roofs[0]).unwrap();
    assert_eq!(g.dormers.len(), 2);
    let south = plancraft_geom::elevation::drawing(
        &p,
        &plancraft_model::Elevation {
            id: id(100),
            name: "Sud".into(),
            kind: plancraft_model::ElevationKind::Facade,
            azimuth: Some(180.0),
            wall_id: None,
            side: None,
            depth: None,
            scale: 50,
        },
        "fr",
    )
    .unwrap();
    let roof_lines = south
        .lines
        .iter()
        .filter(|l| l.object_id == Some(id(99)))
        .count();
    assert!(roof_lines > 10, "{roof_lines}");
    let s = plancraft_model::Section {
        id: id(200),
        name: "AA".into(),
        level_id: p.levels[0].id,
        line: vec![[3000.0, -2000.0], [3000.0, 10_000.0]],
        look: plancraft_model::WallSide::Left,
        depth: None,
        scale: 50,
    };
    let d = plancraft_geom::section::drawing(&p, &s, &[], "fr").unwrap();
    let cut = d.cuts.iter().filter(|c| c.object_id == id(99)).count();
    assert!(cut >= 2, "{cut}");
}
