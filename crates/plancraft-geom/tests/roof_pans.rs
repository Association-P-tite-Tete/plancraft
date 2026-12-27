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

/// Murs en saillie tirés au hasard contre une maison, en biais, parallèles ou alignés : les lignes
/// et les pans restent près des murs.
#[test]
fn saillies_au_hasard_bornees() {
    let mut seed = 7u64;
    let mut rnd = |a: f64, b: f64| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        a + (b - a) * ((seed >> 33) as f64 / (1u64 << 31) as f64)
    };
    let mut simplified = 0;
    for it in 0..2000 {
        let shape = [RoofShape::Gable, RoofShape::Hip][it % 2];
        let mut r = by_sides(&project(rect()), shape);
        r.eave_overhang = 300.0;
        r.verge_overhang = 60.0;
        let mut walls = rect();
        let n = 1 + rnd(0.0, 3.0) as usize;
        let mut a = [rnd(0.0, 10_000.0), rnd(6000.0, 9500.0)];
        for k in 0..n {
            let mut b = [rnd(-1000.0, 11_000.0), rnd(6000.0, 11_000.0)];
            match it % 3 {
                0 => b[1] = a[1],
                1 if k % 2 == 0 => b[0] = a[0],
                _ => {}
            }
            if it % 5 == 0 && k == n - 1 {
                b[1] = 7900.0;
            }
            walls.push(wall(50 + k as u128, a, b));
            a = b;
        }
        let p = project(walls);
        let g = compute(&p, &p.levels[0], &r).unwrap();
        simplified += usize::from(g.simplified);
        let facets = g.surface.iter().flat_map(|f| f.pts.iter().copied());
        for q in g.lines.iter().flat_map(|l| [l.a, l.b]).chain(facets) {
            // Pire pointe admise : dix fois le débord de 300.
            let near = (-4500.0..14_500.0).contains(&q[0]) && (-3500.0..14_500.0).contains(&q[1]);
            assert!(near, "essai {it} : {q:?}");
        }
    }
    assert!(
        simplified < 100,
        "{simplified} contours non suivis sur 2000"
    );
}

fn plan_area(pts: &[Point]) -> f64 {
    let n = pts.len();
    let cross = |a: Point, b: Point| a[0] * b[1] - a[1] * b[0];
    (0..n).map(|k| cross(pts[k], pts[(k + 1) % n])).sum::<f64>() / 2.0
}

/// Contour de la toiture débords compris : côtés de `outline` poussés de leur débord.
fn with_overhangs(g: &RoofGeometry) -> Vec<Point> {
    let line = |k: usize| {
        let e = &g.outline[k % g.outline.len()];
        let v = [e.b[0] - e.a[0], e.b[1] - e.a[1]];
        let l = v[0].hypot(v[1]);
        let n = [-v[1] / l, v[0] / l];
        (n, n[0] * e.a[0] + n[1] * e.a[1] - e.offset)
    };
    (0..g.outline.len())
        .map(|k| {
            let ((a, c), (b, d)) = (line(k), line(k + 1));
            let det = a[0] * b[1] - a[1] * b[0];
            [(c * b[1] - d * a[1]) / det, (a[0] * d - b[0] * c) / det]
        })
        .collect()
}

/// Maisons en L, en T, en U et à décrochement, droites ou tournées, cotes entières ou non, un côté
/// réglé à une autre pente : les pans couvrent tout le contour, débords compris, sans trou.
#[test]
fn toits_par_pans_sans_trou() {
    let shapes: [&[Point]; 4] = [
        &[
            [0., 0.],
            [10_000., 0.],
            [10_000., 5000.],
            [4600., 5000.],
            [4600., 9000.],
            [0., 9000.],
        ],
        &[
            [0., 0.],
            [12_000., 0.],
            [12_000., 4500.],
            [8000., 4500.],
            [8000., 8000.],
            [3500., 8000.],
            [3500., 4500.],
            [0., 4500.],
        ],
        &[
            [0., 0.],
            [13_000., 0.],
            [13_000., 9000.],
            [9500., 9000.],
            [9500., 4000.],
            [3500., 4000.],
            [3500., 9000.],
            [0., 9000.],
        ],
        &[
            [0., 0.],
            [11_000., 0.],
            [11_000., 8000.],
            [6000., 8000.],
            [6000., 7200.],
            [0., 7200.],
        ],
    ];
    for (s, pts) in shapes.iter().enumerate() {
        for turn in [0.0f64, 0.31, 0.77, 1.2] {
            for round in [true, false] {
                let (sin, cos) = turn.sin_cos();
                let pts: Vec<Point> = pts
                    .iter()
                    .map(|p| [p[0] * cos - p[1] * sin, p[0] * sin + p[1] * cos])
                    .map(|q| if round { q.map(f64::round) } else { q })
                    .collect();
                let p = project(ring(&pts));
                for shape in [RoofShape::Gable, RoofShape::Hip] {
                    let base = by_sides(&p, shape);
                    for k in 0..=base.edges.len() {
                        let mut r = base.clone();
                        (r.eave_overhang, r.verge_overhang) = (400.0, 200.0);
                        if let Some(e) = r.edges.get_mut(k) {
                            e.slope_deg = Some(25.0);
                        }
                        let what =
                            format!("forme {s}, {turn} rad, arrondi {round}, {shape:?}, côté {k}");
                        let g = compute(&p, &p.levels[0], &r).unwrap();
                        assert!(!g.simplified, "{what}");
                        let covered: f64 = g.surface.iter().map(|f| plan_area(&f.plan())).sum();
                        let whole = plan_area(&with_overhangs(&g));
                        assert!(
                            (covered / whole - 1.0).abs() < 1e-4,
                            "{what} : {covered} sur {whole}"
                        );
                    }
                }
            }
        }
    }
}

/// L droit à deux pans : le faîtage de l'aile s'arrête sur le grand pan, qui continue.
#[test]
fn faitage_de_l_aile_en_l() {
    let p = project(ell());
    let r = by_sides(&p, RoofShape::Gable);
    let g = compute(&p, &p.levels[0], &r).unwrap();
    // Point de l'aile ouest, sous le faîtage du grand corps de bâtiment.
    assert!(g.top_at([2500.0, 4000.0]).is_some());
    let ridges: Vec<_> = g
        .lines
        .iter()
        .filter(|l| l.kind == ArcKind::Ridge)
        .collect();
    let east = ridges
        .iter()
        .find(|l| (l.a[1] - 2500.0).abs() < 1.0 && (l.b[1] - 2500.0).abs() < 1.0);
    let east = east.expect("faîtage de l'aile est");
    let (x0, x1) = (east.a[0].min(east.b[0]), east.a[0].max(east.b[0]));
    assert!(
        (x0 - 5000.0).abs() < 1.0 && (x1 - 10_000.0).abs() < 1.0,
        "{x0} {x1}"
    );
}

/// Un seul côté en pente dans un L : aucun toit ne ferme, le rectangle est signalé.
#[test]
fn toit_impossible_signale() {
    let p = project(ell());
    let mut r = by_sides(&p, RoofShape::Gable);
    for (k, e) in r.edges.iter_mut().enumerate() {
        e.kind = if k == 2 {
            RoofEdgeKind::Eave
        } else {
            RoofEdgeKind::Gable
        };
    }
    let g = compute(&p, &p.levels[0], &r).unwrap();
    assert!(g.simplified && !g.follows_outline);
    assert!(g.top_at([2500.0, 6500.0]).is_some());
}

/// S15.7/REQ-04 : à la limite où le faîtage de la capucine est de longueur nulle, l'arrondi ne
/// laisse pas deux sommets confondus dans l'emprise : le pan est percé d'exactement son aire.
#[test]
fn s15_7_capucine_faitage_nul() {
    let p = project(rect());
    let steep = 1.8_f64.atan().to_degrees();
    let half = 1.5_f64.atan().to_degrees();
    let mut cases = vec![
        (steep, None, 1500.0, 600.0),
        (half, None, 1200.0, 300.0),
        (75.0, Some(60.0), 1000.0, 1000.0),
    ];
    // Hauteur qui annule le faîtage, sur une grille de pentes et de largeurs.
    for pitch in [50.0_f64, 55.0, 60.0, 65.0, 70.0, 75.0] {
        for slope in [20.0_f64, 30.0, 40.0, 45.0] {
            for width in [900.0, 1000.0, 1300.0, 1500.0, 1750.0] {
                let rise = pitch.to_radians().tan() - slope.to_radians().tan();
                cases.push((pitch, Some(slope), width, width / 2.0 * rise));
            }
        }
    }
    let plan = |f: &plancraft_geom::roof::RoofFacet| {
        let ring: Vec<Point> = f.pts.iter().map(|q| [q[0], q[1]]).collect();
        plancraft_geom::signed_area(&ring).abs()
    };
    for (pitch, slope, width, height) in cases {
        let mut r = roof(RoofShape::Gable);
        r.pitch_deg = pitch;
        let mut x = dormer(DormerKind::Hip, 0, [5000.0, 800.0], width, height);
        x.slope_deg = slope;
        r.dormers.push(x);
        let g = compute(&p, &p.levels[0], &r).unwrap();
        let case = format!("pente {pitch}, lucarne {slope:?}, {width} × {height}");
        assert_eq!(g.dormers.len(), 1, "{case}");
        let hole = plancraft_geom::signed_area(&g.dormers[0].footprint).abs();
        let gone = g.surface.iter().map(plan).sum::<f64>() - g.facets.iter().map(plan).sum::<f64>();
        assert!((gone - hole).abs() < 1.0, "{case} : {gone} contre {hole}");
        assert!(!g.covers([5000.0, 810.0]), "{case}");
        assert!(!g.covers([5000.0, 800.0 + width / 4.0]), "{case}");
    }
}

/// #689 : le pan sud d'un plan en U monte au-dessus de chaque aile, avec un creux entre elles. Une
/// lucarne ou une fenêtre très large, dont tous les coins sont sur le pan, ne passe pas par-dessus.
#[test]
fn rien_par_dessus_le_creux_d_un_pan() {
    let p = project(ring(&[
        [100.0, 100.0],
        [23900.0, 100.0],
        [23900.0, 11900.0],
        [16100.0, 11900.0],
        [16100.0, 3900.0],
        [7900.0, 3900.0],
        [7900.0, 11900.0],
        [100.0, 11900.0],
    ]));
    let mut r = by_sides(&p, RoofShape::Hip);
    let g = compute(&p, &p.levels[0], &r).unwrap();
    let pan = g.pan(0).unwrap();
    // Creux : au milieu, le pan s'arrête à 2 m de l'égout ; sur les ailes, à 4 m.
    assert!(pan.contains([4000.0, 3000.0]) && pan.contains([20000.0, 3000.0]));
    assert!(pan.contains([12000.0, 1900.0]) && !pan.contains([12000.0, 2100.0]));
    let window = |x: f64, y: f64, width: f64| RoofWindow {
        id: id(400),
        plane: 0,
        position: [x, y],
        width,
        height: 1000.0,
        operation: Default::default(),
        open_deg: None,
        grid: None,
    };
    for (x, width, y, fits) in [
        (12000.0, 16000.0, 700.0, true),
        (12000.0, 16000.0, 2400.0, false),
        (4000.0, 1200.0, 2400.0, true),
    ] {
        r.windows = vec![window(x, y, width)];
        r.dormers = vec![dormer(DormerKind::Reverse, 0, [x, y - 500.0], width, 800.0)];
        let g = compute(&p, &p.levels[0], &r).unwrap();
        assert_eq!(g.windows.len(), usize::from(fits), "fenêtre {x} {y}");
        assert_eq!(g.dormers.len(), usize::from(fits), "lucarne {x} {y}");
    }
}

/// #717 : coupe à travers une fenêtre de toit : cadre et ouvrant pleins dans le percement, vitrage en
/// trait fin, ouvrant tourné quand la fenêtre est ouverte.
#[test]
fn coupe_a_travers_une_fenetre_de_toit() {
    use plancraft_geom::elevation::LineKind;
    use plancraft_model::RoofWindowOperation::{Fixed, Pivot, TopHung};
    let mut p = project(rect());
    let mut r = roof(RoofShape::Gable);
    r.windows = vec![RoofWindow {
        id: id(400),
        plane: 0,
        position: [5000.0, 1500.0],
        width: 780.0,
        height: 980.0,
        operation: Pivot,
        open_deg: None,
        grid: None,
    }];
    p.levels[0].roofs = vec![r];
    // Coupe en travers du faîtage, ou d'un pignon à l'autre.
    let cut = |p: &Project, line: [Point; 2]| {
        let s = plancraft_model::Section {
            id: id(500),
            name: "AA".into(),
            level_id: p.levels[0].id,
            line: line.to_vec(),
            look: plancraft_model::WallSide::Left,
            depth: None,
            scale: 50,
        };
        plancraft_geom::section::drawing(p, &s, &[], "fr").unwrap()
    };
    let across = [[5000.0, -1000.0], [5000.0, 9000.0]];
    let area = |q: &[Point]| plancraft_geom::signed_area(q).abs();
    let own = |d: &plancraft_geom::section::SectionDrawing| -> Vec<Vec<Point>> {
        let mine = d.cuts.iter().filter(|c| c.object_id == id(400));
        mine.map(|c| c.polygon.clone()).collect()
    };
    for (operation, open, pieces) in [
        (Fixed, None, 2),
        (Pivot, None, 4),
        (Pivot, Some(30.0), 4),
        (TopHung, Some(30.0), 4),
    ] {
        let w = &mut p.levels[0].roofs[0].windows[0];
        (w.operation, w.open_deg) = (operation, open);
        let d = cut(&p, across);
        let polys = own(&d);
        assert_eq!(polys.len(), pieces, "{operation:?} {open:?}");
        // Cadre 45 × 80 mm, puis ouvrant 50 × 65 mm, tournés ou non.
        let mut areas: Vec<f64> = polys.iter().map(|q| area(q)).collect();
        areas.sort_by(f64::total_cmp);
        let expected: &[f64] = if pieces == 2 {
            &[3600.0, 3600.0]
        } else {
            &[3250.0, 3250.0, 3600.0, 3600.0]
        };
        for (a, b) in areas.iter().zip(expected) {
            assert!((a - b).abs() < 0.1, "{areas:?}");
        }
        let lines = |kind| {
            let mine = d.lines.iter().filter(move |l| l.object_id == Some(id(400)));
            mine.filter(move |l| l.kind == kind).count()
        };
        // Le côté commun au cadre et à l'ouvrant fermé ne se trace qu'une fois.
        assert!(lines(LineKind::Cut) >= 7 * pieces / 2);
        assert!(lines(LineKind::Visible) >= 4);
        // Ouverte : l'ouvrant sort du plan du toit.
        let top = polys.iter().flatten().map(|q| q[1]).fold(0.0, f64::max);
        let closed = 1500.0 + 490.0 * 35f64.to_radians().cos();
        let roof = 2500.0 + 250.0 / 35f64.to_radians().cos() + closed * 35f64.to_radians().tan();
        assert!((top < roof + 30.0) || open.is_some(), "{top} {roof}");
    }
    // Le long de l'égout : montants gauche et droit.
    let w = &mut p.levels[0].roofs[0].windows[0];
    (w.operation, w.open_deg) = (Fixed, None);
    let d = cut(&p, [[-1000.0, 1500.0], [11000.0, 1500.0]]);
    assert_eq!(own(&d).len(), 2);
    // À côté de la fenêtre, ou arrêtée avant elle : rien.
    assert!(own(&cut(&p, [[7000.0, -1000.0], [7000.0, 9000.0]])).is_empty());
    assert!(own(&cut(&p, [[5000.0, 3000.0], [5000.0, 9000.0]])).is_empty());
    // Arrêtée au milieu : seulement le bas du cadre.
    assert_eq!(
        own(&cut(&p, [[5000.0, -1000.0], [5000.0, 1500.0]])).len(),
        1
    );
}
