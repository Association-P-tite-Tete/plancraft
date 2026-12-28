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
        contact: Default::default(),
        photos: Vec::new(),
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
        walls: Vec::new(),
        place: None,
        rooms: Vec::new(),
        fall: Default::default(),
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
        height_follows_bay: false,
        slope_deg: None,
        placement: Default::default(),
        opening_id: None,
        front_overhang: None,
        pediment: None,
        rise: None,
        recess: None,
        cheek_thickness: None,
        front_thickness: None,
        roof_thickness: None,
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
        DormerKind::HalfHip,
        DormerKind::Trapezoid,
        DormerKind::Pediment,
        DormerKind::Arched,
        DormerKind::Oculus,
        DormerKind::Vent,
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

/// Une lucarne posée à [5000, 800] sur le pan sud, et la toiture qui la porte.
fn placed(x: Dormer) -> (RoofGeometry, plancraft_geom::roof::DormerGeometry) {
    let p = project(rect());
    let mut r = roof(RoofShape::Gable);
    r.dormers.push(x);
    let g = compute(&p, &p.levels[0], &r).unwrap();
    let d = g.dormers[0].clone();
    (g, d)
}

fn faces_of(
    d: &plancraft_geom::roof::DormerGeometry,
    part: plancraft_geom::roof::DormerPart,
) -> Vec<Vec<[f64; 3]>> {
    let of = d.faces.iter().filter(|(k, _)| *k == part);
    of.map(|(_, f)| f.clone()).collect()
}

/// Normale d'une face, de longueur double de son aire.
fn normal(f: &[[f64; 3]]) -> [f64; 3] {
    let mut n = [0.0; 3];
    for k in 0..f.len() {
        let (a, b) = (f[k], f[(k + 1) % f.len()]);
        n[0] += a[1] * b[2] - a[2] * b[1];
        n[1] += a[2] * b[0] - a[0] * b[2];
        n[2] += a[0] * b[1] - a[1] * b[0];
    }
    n
}

/// Toutes les faces sont planes et ont une aire.
fn assert_planar(d: &plancraft_geom::roof::DormerGeometry) {
    for (_, f) in &d.faces {
        let n = normal(f);
        let len = n.iter().map(|v| v * v).sum::<f64>().sqrt();
        assert!(len > 1.0, "{f:?}");
        for q in f {
            let off: f64 = (0..3).map(|k| (q[k] - f[0][k]) * n[k] / len).sum();
            assert!(off.abs() < 1e-6, "{f:?}");
        }
    }
}

/// S15.11/REQ-01, REQ-02 : normande 1200 × 1000 : demi-croupe à mi-hauteur du faîtage, 300 mm
/// devant la façade par défaut ; pignon tronqué sous elle.
#[test]
fn s15_11_normande() {
    use plancraft_geom::roof::DormerPart;
    for (given, out, corners) in [
        (None, 300.0, 5),
        (Some(200.0), 200.0, 6),
        (Some(0.0), 0.0, 6),
    ] {
        let mut x = dormer(DormerKind::HalfHip, 0, [5000.0, 800.0], 1200.0, 1000.0);
        x.front_overhang = given;
        let (g, d) = placed(x);
        assert_planar(&d);
        let eave = g.top_at([5000.0, 800.0]).unwrap() + 1000.0;
        let roofs = faces_of(&d, DormerPart::Roof);
        assert_eq!(roofs.len(), 3);
        for f in &roofs {
            let n = normal(f);
            assert!((n[0].hypot(n[1]).atan2(n[2]).to_degrees() - 45.0).abs() < 1e-6);
        }
        // Bord avant : de l'égout de la lucarne à mi-hauteur du faîtage (600 / 2).
        let front = roofs
            .iter()
            .flatten()
            .map(|q| q[1])
            .fold(f64::INFINITY, f64::min);
        assert!((front - (800.0 - out)).abs() < 1e-6, "{front}");
        let hip = roofs.iter().find(|f| f.len() == 3).unwrap();
        let low = hip.iter().map(|q| q[2]).fold(f64::INFINITY, f64::min);
        assert!((low - eave - 300.0).abs() < 1e-6);
        assert_eq!(d.symbol.is_empty(), out == 0.0);
        // Façade : tronquée là où la demi-croupe la couvre, jamais au-dessus du toit.
        let facade = faces_of(&d, DormerPart::Wall)
            .into_iter()
            .find(|f| f.iter().all(|q| (q[1] - 800.0).abs() < 1e-6))
            .unwrap();
        assert_eq!(facade.len(), corners);
        let top = facade
            .iter()
            .map(|q| q[2])
            .fold(f64::NEG_INFINITY, f64::max);
        assert!((top - eave - (300.0 + out)).abs() < 1e-6, "{top}");
        // Le percement s'arrête à la façade.
        assert!(d.footprint.iter().all(|q| q[1] >= 800.0 - 1e-6));
    }
    // Faîtage court : la demi-croupe remonte, sans dépasser le pan.
    let mut x = dormer(DormerKind::HalfHip, 0, [5000.0, 800.0], 1200.0, 50.0);
    x.front_overhang = Some(0.0);
    x.slope_deg = Some(12.0);
    let (_, d) = placed(x);
    assert_planar(&d);
    let ridge = d
        .lines
        .iter()
        .find(|(k, _)| *k == ArcKind::Ridge)
        .unwrap()
        .1;
    assert!(ridge[1][1] > ridge[0][1]);
}

/// S15.11/REQ-03 : trapèze 1200 × 900 : joues inclinées à 60°, couvertes comme le toit, plus
/// larges que la façade à son pied ; vues de dessus, elles ferment juste le percement.
#[test]
fn s15_11_trapeze() {
    use plancraft_geom::roof::DormerPart;
    let (g, d) = placed(dormer(
        DormerKind::Trapezoid,
        0,
        [5000.0, 800.0],
        1200.0,
        900.0,
    ));
    assert_planar(&d);
    let roofs = faces_of(&d, DormerPart::Roof);
    assert_eq!((roofs.len(), faces_of(&d, DormerPart::Wall).len()), (3, 1));
    let cheeks: Vec<_> = roofs.iter().filter(|f| f.len() == 3).collect();
    assert_eq!(cheeks.len(), 2);
    let spread = 900.0 / 60f64.to_radians().tan();
    let xs = d.footprint.iter().map(|q| q[0]);
    assert!((xs.fold(f64::NEG_INFINITY, f64::max) - 5600.0 - spread).abs() < 1e-6);
    for f in &cheeks {
        // En façade, la joue descend à 60°.
        let at: Vec<_> = f.iter().filter(|q| (q[1] - 800.0).abs() < 1e-6).collect();
        let slope = (at[0][2] - at[1][2])
            .atan2(at[0][0] - at[1][0])
            .to_degrees();
        assert!(
            [60.0, 120.0].iter().any(|t| (slope.abs() - t).abs() < 1e-6),
            "{slope}"
        );
        assert!(normal(f)[2] > 0.0);
    }
    let plan: f64 = roofs.iter().map(|f| normal(f)[2] / 2.0).sum();
    let hole = plancraft_geom::signed_area(&d.footprint);
    assert!((plan - hole).abs() < 1.0, "{plan} contre {hole}");
    for q in roofs.iter().flatten().filter(|q| q[1] > 801.0) {
        assert!((g.top_at([q[0], q[1]]).unwrap() - q[2]).abs() < 1e-6);
    }
}

/// S15.11/REQ-04, REQ-05 : fronton triangulaire par défaut, puis cintré ; la façade monte de
/// 100 mm au-dessus du toit et l'arc reste à moins de 5 mm du cercle.
#[test]
fn s15_11_fronton() {
    use plancraft_geom::roof::DormerPart;
    use plancraft_model::PedimentShape;
    let r = 600.0 * 30f64.to_radians().tan();
    for shape in [
        None,
        Some(PedimentShape::Triangular),
        Some(PedimentShape::Segmental),
    ] {
        let mut x = dormer(DormerKind::Pediment, 0, [5000.0, 800.0], 1200.0, 1200.0);
        x.pediment = shape;
        let (g, d) = placed(x);
        assert_planar(&d);
        let eave = g.top_at([5000.0, 800.0]).unwrap() + 1200.0;
        let facade = faces_of(&d, DormerPart::Wall)
            .into_iter()
            .find(|f| f.iter().all(|q| (q[1] - 800.0).abs() < 1e-6))
            .unwrap();
        let top = facade
            .iter()
            .map(|q| q[2])
            .fold(f64::NEG_INFINITY, f64::max);
        assert!((top - eave - r - 100.0).abs() < 1e-6, "{top}");
        assert_eq!(faces_of(&d, DormerPart::Roof).len(), 2);
        if shape != Some(PedimentShape::Segmental) {
            assert_eq!(facade.len(), 5);
            continue;
        }
        // Cercle qui passe par les deux bouts de la corde et par le sommet.
        let radius = (600.0 * 600.0 + r * r) / (2.0 * r);
        let centre = [5000.0, top - radius];
        let arc: Vec<_> = facade.iter().filter(|q| q[2] > eave + 1.0).collect();
        assert!(arc.len() >= 7);
        for q in &arc {
            assert!(((q[0] - centre[0]).hypot(q[2] - centre[1]) - radius).abs() < 1e-6);
        }
        // Aucun trait vertical entre deux facettes du dos.
        let inner = d.edges.iter().filter(|[a, b]| {
            (a[0] - b[0]).abs() < 1e-6
                && (a[0] - 5000.0).abs() < 599.0
                && [a, b].iter().all(|q| (801.0..1100.0).contains(&q[1]))
                && a[2] > eave
        });
        assert_eq!(inner.count(), 0);
    }
}

/// S15.11/REQ-04 : fronton cintré à plus de 45° : il monte jusqu'au faîtage sans dépasser la largeur
/// de la lucarne, et toutes ses faces regardent dehors.
#[test]
fn s15_11_fronton_cintre_raide() {
    use plancraft_geom::roof::DormerPart;
    for slope in [45.0, 46.0, 60.0] {
        let mut x = dormer(DormerKind::Pediment, 0, [5000.0, 800.0], 1200.0, 1000.0);
        x.pediment = Some(plancraft_model::PedimentShape::Segmental);
        x.slope_deg = Some(slope);
        let (g, d) = placed(x);
        assert_planar(&d);
        let all = || d.faces.iter().flat_map(|(_, f)| f);
        assert!(
            all().all(|q| (q[0] - 5000.0).abs() < 600.0 + 1e-6),
            "{slope}"
        );
        let eave = g.top_at([5000.0, 800.0]).unwrap() + 1000.0;
        let top = all().map(|q| q[2]).fold(f64::MIN, f64::max);
        let ridge = 600.0 * f64::to_radians(slope).tan();
        assert!((top - eave - ridge - 100.0).abs() < 1e-6, "{slope} {top}");
        // Dessus du fronton : vers le haut ou vers son côté ; dos : vers le toit.
        for f in faces_of(&d, DormerPart::Wall) {
            if f.iter().any(|q| q[2] < eave + 99.0) {
                continue;
            }
            let mut n = [0.0; 3];
            for k in 0..f.len() {
                let (a, b) = (f[k], f[(k + 1) % f.len()]);
                n[0] += a[1] * b[2] - a[2] * b[1];
                n[1] += a[2] * b[0] - a[0] * b[2];
                n[2] += a[0] * b[1] - a[1] * b[0];
            }
            let middle = f.iter().map(|q| q[0] - 5000.0).sum::<f64>();
            assert!(
                n[1] > 0.0 || n[2] >= -1e-6 && n[0] * middle >= -1e-6,
                "{slope} {f:?}"
            );
        }
    }
}

/// S15.12/REQ-01, REQ-02, REQ-05 : bombée 1200 × 900 : flèche de 300 mm par défaut, facettes à
/// moins de 5 mm de l'arc, même large ; le toit ferme le percement, sans trait entre facettes.
#[test]
fn s15_12_bombee() {
    use plancraft_geom::roof::DormerPart;
    for (width, given, rise) in [
        (1200.0, None, 300.0),
        (1200.0, Some(200.0), 200.0),
        (2000.0, Some(1000.0), 1000.0),
    ] {
        let mut x = dormer(DormerKind::Arched, 0, [5000.0, 800.0], width, 900.0);
        x.rise = given;
        let (g, d) = placed(x);
        assert_planar(&d);
        let eave = g.top_at([5000.0, 800.0]).unwrap() + 900.0;
        let front: Vec<_> = faces_of(&d, DormerPart::Wall)[0]
            .iter()
            .map(|q| [q[0] - 5000.0, q[2] - eave])
            .filter(|q| q[1] > -1e-6)
            .collect();
        let top = front.iter().map(|q| q[1]).fold(0.0, f64::max);
        assert!((top - rise).abs() < 1e-6, "{top}");
        // Écart mesuré au milieu de chaque facette.
        let half = width / 2.0;
        let radius = (half * half + rise * rise) / (2.0 * rise);
        for w in front.windows(2) {
            let mid = [(w[0][0] + w[1][0]) / 2.0, (w[0][1] + w[1][1]) / 2.0];
            let gap = radius - mid[0].hypot(mid[1] - (rise - radius));
            assert!((0.0..=5.0).contains(&gap), "{gap}");
        }
        let roofs = faces_of(&d, DormerPart::Roof);
        assert_eq!(roofs.len(), front.len() - 1);
        let plan: f64 = roofs.iter().map(|f| normal(f)[2] / 2.0).sum();
        let hole = plancraft_geom::signed_area(&d.footprint);
        assert!((plan - hole).abs() < 1.0, "{plan} contre {hole}");
        // Traits qui partent de la façade vers le pan : les deux naissances seulement, chacune
        // commune au toit et à la jouée.
        let runs = d.edges.iter().filter(|[a, b]| {
            (a[1] - b[1]).abs() > 1.0 && (a[2] - b[2]).abs() < 1e-6 && (a[0] - b[0]).abs() < 1e-6
        });
        assert_eq!(runs.count(), 4);
    }
}

/// En volume, la baie de chaque lucarne est percée, avec un cadre et une vitre en retrait ; aucune
/// face n'en recouvre une autre, et la façade perd exactement la surface de la baie.
#[test]
fn baie_percee_et_vitree_en_volume() {
    use plancraft_geom::roof::DormerPart;
    let area = |f: &[[f64; 3]]| normal(f).iter().map(|v| v * v).sum::<f64>().sqrt() / 2.0;
    for kind in [
        DormerKind::Shed,
        DormerKind::Reverse,
        DormerKind::Gable,
        DormerKind::Hip,
        DormerKind::HalfHip,
        DormerKind::Pediment,
        DormerKind::Trapezoid,
        DormerKind::Arched,
        DormerKind::Oculus,
    ] {
        let (_, d) = placed(dormer(kind, 0, [5000.0, 800.0], 1200.0, 900.0));
        let solid = d.volumes();
        let of = |list: &[(DormerPart, Vec<[f64; 3]>)], k: DormerPart| {
            let kept = list.iter().filter(move |(x, _)| *x == k);
            kept.map(|(_, f)| f.clone()).collect::<Vec<_>>()
        };
        let front = |list: &[(DormerPart, Vec<[f64; 3]>)]| {
            let walls = of(list, DormerPart::Wall).into_iter();
            let flat = walls.filter(|f| f.iter().all(|q| (q[1] - 800.0).abs() < 1e-6));
            flat.map(|f| area(&f)).sum::<f64>()
        };
        let bay = area(&of(&d.faces, DormerPart::Glass)[0]);
        let lost = front(&d.faces) - front(&solid);
        assert!((lost - bay).abs() < 1.0, "{kind:?} {lost} {bay}");
        let panes = of(&solid, DormerPart::Glass);
        assert_eq!(panes.len(), 2, "{kind:?}");
        assert!(panes.iter().flatten().all(|q| q[1] > 860.0 && q[1] < 910.0));
        assert!(!of(&solid, DormerPart::Frame).is_empty());
        // Deux faces dans un même plan ne se recouvrent pas.
        let unit = |f: &[[f64; 3]]| {
            let n = normal(f);
            let l = n.iter().map(|v| v * v).sum::<f64>().sqrt();
            assert!(l > 1.0, "{kind:?} {f:?}");
            n.map(|v| v / l)
        };
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        for (i, (_, a)) in solid.iter().enumerate() {
            let na = unit(a);
            let c = [0, 1, 2].map(|k| a.iter().map(|q| q[k]).sum::<f64>() / a.len() as f64);
            for (j, (_, b)) in solid.iter().enumerate() {
                let nb = unit(b);
                if i == j
                    || dot(na, nb).abs() < 1.0 - 1e-9
                    || (dot(nb, c) - dot(nb, b[0])).abs() > 0.5
                {
                    continue;
                }
                let inside = (0..b.len()).all(|k| {
                    let (p, q) = (b[k], b[(k + 1) % b.len()]);
                    let (u, v) = (
                        [0, 1, 2].map(|k| q[k] - p[k]),
                        [0, 1, 2].map(|k| c[k] - p[k]),
                    );
                    let x = [
                        u[1] * v[2] - u[2] * v[1],
                        u[2] * v[0] - u[0] * v[2],
                        u[0] * v[1] - u[1] * v[0],
                    ];
                    dot(x, nb) > 1e-6
                });
                assert!(!inside, "{kind:?} : la face {i} est sur la face {j}");
            }
        }
    }
}

/// S15.12/REQ-03, REQ-04 : œil-de-bœuf rond puis ovale, aux dimensions données ; outeau ouvert,
/// sans façade ni vitrage.
#[test]
fn s15_12_oeil_de_boeuf_et_outeau() {
    use plancraft_geom::roof::DormerPart;
    for (w, h) in [(600.0, 600.0), (800.0, 500.0)] {
        let (_, d) = placed(dormer(DormerKind::Oculus, 0, [5000.0, 800.0], w, h));
        assert_planar(&d);
        let glass = &faces_of(&d, DormerPart::Glass)[0];
        let size = |k: usize| {
            let v = glass.iter().map(|q| q[k]);
            v.clone().fold(f64::NEG_INFINITY, f64::max) - v.fold(f64::INFINITY, f64::min)
        };
        assert!((size(0) - w).abs() < 1e-6 && (size(2) - h).abs() < 1e-6);
        let area = normal(glass).iter().map(|v| v * v).sum::<f64>().sqrt() / 2.0;
        let ellipse = std::f64::consts::PI * w * h / 4.0;
        assert!(area < ellipse && area > 0.97 * ellipse, "{area}");
        // La façade entoure la baie.
        let front = &faces_of(&d, DormerPart::Wall)[0];
        for q in glass {
            let p: Vec<_> = front.iter().map(|x| [x[0], x[2]]).collect();
            let inside = (0..p.len()).all(|k| {
                let (a, b) = (p[k], p[(k + 1) % p.len()]);
                (b[0] - a[0]) * (q[2] - a[1]) - (b[1] - a[1]) * (q[0] - a[0]) > 0.0
            });
            assert!(inside, "{q:?}");
        }
    }
    let (g, d) = placed(dormer(DormerKind::Vent, 0, [5000.0, 800.0], 600.0, 400.0));
    assert_planar(&d);
    assert!(d.faces.iter().all(|(k, _)| *k == DormerPart::Roof));
    assert_eq!((d.faces.len(), d.footprint.len()), (2, 3));
    assert!(!g.covers([5000.0, 900.0]));
    let ridge = d.lines[0].1;
    assert!((ridge[0][2] - g.top_at([5000.0, 800.0]).unwrap() - 400.0).abs() < 1e-6);
    assert!((ridge[1][2] - g.top_at([ridge[1][0], ridge[1][1]]).unwrap()).abs() < 1e-6);
}

/// S15.13/REQ-01 à REQ-05, REQ-08 : terrasse 2000 × 1500 : pan ouvert sur cette emprise, creux
/// fermé de tous côtés, sol et lisse aux hauteurs demandées.
#[test]
fn s15_13_terrasse() {
    use plancraft_geom::roof::DormerPart;
    use plancraft_model::{DormerPlacement, Recess, RecessBay};
    let terrace = |recess: Recess| {
        let mut x = dormer(DormerKind::Gable, 0, [5000.0, 800.0], 2000.0, 1000.0);
        x.placement = DormerPlacement::Recessed;
        x.recess = Some(recess);
        x
    };
    let recess = Recess {
        depth: 1500.0,
        floor: 150.0,
        guard_height: Some(1000.0),
        bay: Some(RecessBay {
            width: 1600.0,
            height: 2100.0,
            sill: 0.0,
        }),
    };
    let (g, d) = placed(terrace(recess.clone()));
    assert_planar(&d);
    assert!((plancraft_geom::signed_area(&d.footprint) - 3e6).abs() < 1e-3);
    for (q, open) in [
        ([4010.0, 810.0], true),
        ([5990.0, 2290.0], true),
        ([3990.0, 1500.0], false),
        ([5000.0, 790.0], false),
        ([5000.0, 2310.0], false),
    ] {
        assert_eq!(!g.covers(q), open, "{q:?}");
    }
    let floor = &faces_of(&d, DormerPart::Floor)[0];
    assert!(floor.iter().all(|q| (q[2] - 150.0).abs() < 1e-6));
    let rail = faces_of(&d, DormerPart::Rail);
    let top = rail
        .iter()
        .flatten()
        .map(|q| q[2])
        .fold(f64::NEG_INFINITY, f64::max);
    assert!((top - 1150.0).abs() < 1e-6, "{top}");
    // Creux étanche : les faces tournées vers la terrasse ont pour somme d'aires orientées celle
    // de l'ouverture du pan, changée de signe.
    let mut sum = [0.0; 3];
    for (k, f) in &d.faces {
        if *k != DormerPart::Rail {
            for (s, n) in sum.iter_mut().zip(normal(f)) {
                *s += n / 2.0;
            }
        }
    }
    let tan = 35f64.to_radians().tan();
    for (got, want) in sum.iter().zip([0.0, -3e6 * tan, 3e6]) {
        assert!((got - want).abs() < 1.0, "{sum:?}");
    }
    // Rien ne dépasse du pan.
    for (_, f) in d.faces.iter().filter(|(k, _)| *k != DormerPart::Rail) {
        for q in f {
            assert!(q[2] <= g.top_at([q[0], q[1]]).unwrap() + 1e-6);
        }
    }
    // Sans garde-corps ; puis trop profonde, baie plus haute que la façade, sol au-dessus du pan.
    let (_, bare) = placed(terrace(Recess {
        guard_height: None,
        ..recess.clone()
    }));
    assert!(faces_of(&bare, DormerPart::Rail).is_empty());
    let p = project(rect());
    let mut tall = recess.clone();
    tall.bay.as_mut().unwrap().height = 4500.0;
    for bad in [
        Recess {
            depth: 6000.0,
            ..recess.clone()
        },
        tall,
        Recess {
            floor: 3800.0,
            bay: None,
            ..recess
        },
    ] {
        let mut r = roof(RoofShape::Gable);
        r.dormers.push(terrace(bad.clone()));
        let g = compute(&p, &p.levels[0], &r).unwrap();
        assert!(g.dormers.is_empty(), "{bad:?}");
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
        mullion: None,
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
            room_id: None,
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
        mullion: None,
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

/// S15.7/REQ-04 : quelle que soit la forme, le pan est percé d'exactement
/// l'aire de l'emprise, y compris aux dimensions qui rapprochent deux sommets.
#[test]
fn percement_exact_toutes_formes() {
    let p = project(rect());
    let plan = |f: &plancraft_geom::roof::RoofFacet| {
        let ring: Vec<Point> = f.pts.iter().map(|q| [q[0], q[1]]).collect();
        plancraft_geom::signed_area(&ring).abs()
    };
    let mut seen = std::collections::BTreeMap::new();
    for kind in [
        DormerKind::Gable,
        DormerKind::Shed,
        DormerKind::Reverse,
        DormerKind::Hip,
        DormerKind::HalfHip,
        DormerKind::Trapezoid,
        DormerKind::Pediment,
        DormerKind::Arched,
        DormerKind::Oculus,
        DormerKind::Vent,
    ] {
        for pitch in [
            35.0_f64,
            45.0,
            60.0,
            1.8_f64.atan().to_degrees(),
            70.0,
            75.0,
        ] {
            for slope in [None, Some(10.0), Some(30.0), Some(45.0), Some(60.0)] {
                for width in [600.0, 1000.0, 1200.0, 1500.0] {
                    for height in [300.0, 500.0, 600.0, 750.0, 1000.0, 1500.0] {
                        let mut r = roof(RoofShape::Gable);
                        r.pitch_deg = pitch;
                        let mut x = dormer(kind, 0, [5000.0, 800.0], width, height);
                        x.slope_deg = slope;
                        r.dormers.push(x);
                        let g = compute(&p, &p.levels[0], &r).unwrap();
                        let Some(d) = g.dormers.first() else { continue };
                        *seen.entry(format!("{kind:?}")).or_insert(0) += 1;
                        let hole: f64 = d
                            .openings()
                            .map(|x| plancraft_geom::signed_area(x).abs())
                            .sum();
                        let gone = g.surface.iter().map(plan).sum::<f64>()
                            - g.facets.iter().map(plan).sum::<f64>();
                        assert!(
                            (gone - hole).abs() < 1.0,
                            "{kind:?} pente {pitch}, {slope:?}, {width} × {height} : \
                             {gone} contre {hole}"
                        );
                    }
                }
            }
        }
    }
    // Chaque forme a vraiment été essayée.
    assert!(
        seen.len() == 10 && seen.values().all(|n| *n > 100),
        "{seen:?}"
    );
}

/// #717 : coupe à travers une fenêtre de toit : cadre et ouvrant pleins dans le percement, vitrage en
/// trait fin, ouvrant tourné quand la fenêtre est ouverte.
#[test]
fn coupe_a_travers_une_fenetre_de_toit() {
    use plancraft_geom::elevation::LineKind;
    use plancraft_model::RoofWindowOperation::{Balcony, Fixed, GlazedRoof, Pivot, TopHung};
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
        mullion: None,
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
        (Fixed, None, 4),
        (Pivot, None, 8),
        (Pivot, Some(30.0), 8),
        (TopHung, Some(30.0), 8),
    ] {
        let w = &mut p.levels[0].roofs[0].windows[0];
        (w.operation, w.open_deg) = (operation, open);
        let d = cut(&p, across);
        let polys = own(&d);
        assert_eq!(polys.len(), pieces, "{operation:?} {open:?}");
        // Cadre 45 × 80 mm, puis ouvrant 50 × 65 mm, tournés ou non, chacun en deux morceaux de
        // part et d'autre du dessus du toit.
        let mut areas: Vec<f64> = polys.iter().map(|q| area(q)).collect();
        areas.sort_by(f64::total_cmp);
        let expected: &[f64] = if pieces == 4 {
            &[900.0, 900.0, 2700.0, 2700.0]
        } else {
            &[750.0, 750.0, 900.0, 900.0, 2500.0, 2500.0, 2700.0, 2700.0]
        };
        for (a, b) in areas.iter().zip(expected) {
            assert!((a - b).abs() < 0.1, "{areas:?}");
        }
        let lines = |kind| {
            let mine = d.lines.iter().filter(move |l| l.object_id == Some(id(400)));
            mine.filter(move |l| l.kind == kind).count()
        };
        // Le côté commun au cadre et à l'ouvrant fermé ne se trace qu'une fois.
        assert!(lines(LineKind::Cut) >= 7 * pieces / 4);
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
    assert_eq!(own(&d).len(), 4);
    // Verrière de trois travées (S15.14) : deux montants de plus, et trois vitrages.
    let w = &mut p.levels[0].roofs[0].windows[0];
    let grid = plancraft_model::RoofWindowGrid {
        columns: 3,
        rows: 1,
        gap: 0.0,
    };
    (w.operation, w.grid) = (GlazedRoof, Some(grid));
    let d = cut(&p, [[-1000.0, 1500.0], [11000.0, 1500.0]]);
    assert_eq!(own(&d).len(), 8);
    let glass = |l: &&plancraft_geom::elevation::Line| l.object_id == Some(id(400));
    let glass = d.lines.iter().filter(glass);
    assert_eq!(glass.filter(|l| l.kind == LineKind::Visible).count(), 12);
    // Fenêtre balcon : le cadre et ses deux ouvrants, l'un sur l'autre, fermés ou ouverts.
    let w = &mut p.levels[0].roofs[0].windows[0];
    (w.operation, w.grid) = (Balcony, None);
    for open in [None, Some(40.0)] {
        p.levels[0].roofs[0].windows[0].open_deg = open;
        assert_eq!(own(&cut(&p, across)).len(), 12, "{open:?}");
    }
    let w = &mut p.levels[0].roofs[0].windows[0];
    (w.operation, w.open_deg) = (Fixed, None);
    // À côté de la fenêtre, ou arrêtée avant elle : rien.
    assert!(own(&cut(&p, [[7000.0, -1000.0], [7000.0, 9000.0]])).is_empty());
    assert!(own(&cut(&p, [[5000.0, 3000.0], [5000.0, 9000.0]])).is_empty());
    // Arrêtée au milieu : seulement le bas du cadre.
    assert_eq!(
        own(&cut(&p, [[5000.0, -1000.0], [5000.0, 1500.0]])).len(),
        2
    );
}

/// #562 : façade vue dans l'alignement de douze lucarnes de largeurs différentes. Leurs joues et
/// leurs toits se superposent à un cheveu près ; retirés tous à la fois d'une face, ils faisaient
/// durer le calcul des minutes. Le dessin ne garde que ce qui se voit.
#[test]
fn facade_en_enfilade_de_lucarnes() {
    let c = [[0.0, 0.0], [18e3, 0.0], [18e3, 6e3], [0.0, 6e3]];
    let mut p = project(ring(&c));
    let mut r = roof(RoofShape::Gable);
    r.pitch_deg = 36.0;
    for i in 0..12u32 {
        let (k, side) = (f64::from(i / 2), i % 2);
        let at = [2000.0 + 2600.0 * k, if side == 0 { 800.0 } else { 5200.0 }];
        let width = 1100.0 + 15.0 * f64::from(i);
        let mut d = dormer(DormerKind::Gable, side * 2, at, width, 700.0);
        d.id = id(900 + u128::from(i));
        d.slope_deg = Some(36.0);
        r.dormers.push(d);
    }
    let g = compute(&p, &p.levels[0], &r).unwrap();
    assert_eq!(g.dormers.len(), 12);
    p.levels[0].roofs.push(r);
    let e = plancraft_model::Elevation {
        id: id(100),
        name: "Ouest".into(),
        kind: plancraft_model::ElevationKind::Facade,
        azimuth: Some(270.0),
        wall_id: None,
        side: None,
        room_id: None,
        depth: None,
        scale: 50,
    };
    let d = plancraft_geom::elevation::drawing(&p, &e, "fr").unwrap();
    let polygons: Vec<_> = d.fills.iter().flat_map(|f| &f.polygons).collect();
    let points: usize = polygons.iter().map(|x| x.len()).sum();
    assert!(
        polygons.len() <= 40 && points <= 200,
        "{} {points}",
        polygons.len()
    );
    // Rien n'est peint deux fois : les surfaces vues font la silhouette.
    let areas: f64 = polygons
        .iter()
        .map(|x| plancraft_geom::signed_area(x))
        .sum();
    let flat: Vec<Vec<Point>> = polygons.into_iter().cloned().collect();
    let whole = plancraft_geom::elevation::union(&flat);
    let whole: f64 = whole.iter().map(|x| plancraft_geom::signed_area(x)).sum();
    assert!((areas - whole).abs() < 1e-3 * whole, "{areas} {whole}");
}

/// #732 : le cadre d'une fenêtre de toit touche les deux bords du percement sans mordre sur le
/// toit, quelle que soit la pente.
#[test]
fn cadre_au_ras_du_percement() {
    for pitch in [20.0, 45.0, 60.0] {
        let mut p = project(rect());
        let mut r = roof(RoofShape::Gable);
        r.pitch_deg = pitch;
        r.windows = vec![RoofWindow {
            id: id(400),
            plane: 0,
            position: [5000.0, 1500.0],
            width: 780.0,
            height: 980.0,
            operation: plancraft_model::RoofWindowOperation::Pivot,
            open_deg: None,
            grid: None,
            mullion: None,
        }];
        p.levels[0].roofs = vec![r];
        let s = plancraft_model::Section {
            id: id(500),
            name: "AA".into(),
            level_id: p.levels[0].id,
            line: vec![[5000.0, -1000.0], [5000.0, 9000.0]],
            look: plancraft_model::WallSide::Left,
            depth: None,
            scale: 50,
        };
        let d = plancraft_geom::section::drawing(&p, &s, &[], "fr").unwrap();
        let g = plancraft_geom::roof::level_roofs(&p, &p.levels[0]).remove(0);
        // Bords du percement dans la coupe, qui part de `y = -1000`, vue dans un sens ou l'autre.
        let half = 490.0 * f64::to_radians(pitch).cos();
        let pan = g.pans[0].clone();
        let flip = d
            .cuts
            .iter()
            .any(|c| c.object_id == id(400) && c.polygon[0][0] > 5000.0);
        let y = |u: f64| if flip { 9000.0 - u } else { u - 1000.0 };
        let below: Vec<f64> = d
            .cuts
            .iter()
            .filter(|c| c.object_id == id(400))
            .flat_map(|c| &c.polygon)
            .filter(|q| q[1] < pan.top([5000.0, y(q[0])]) - 1.0)
            .map(|q| y(q[0]) - 1500.0)
            .collect();
        let lo = below.iter().copied().fold(f64::INFINITY, f64::min);
        let hi = below.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        assert!(
            (lo + half).abs() < 1e-6 && (hi - half).abs() < 1e-6,
            "{pitch} : {lo} {hi} {half}"
        );
    }
}

/// #735 : coupe dans l'épaisseur d'un pignon, au ras d'une lucarne pendante : le pignon monte
/// jusqu'à sa pointe, et le mur prolongé s'arrête contre lui, sans recouvrement ni trait commun.
#[test]
fn coupe_dans_un_mur_d_angle() {
    use plancraft_geom::elevation::LineKind;
    let mut p = project(rect());
    let mut r = roof(RoofShape::Gable);
    r.pitch_deg = 45.0;
    let mut d = dormer(DormerKind::Gable, 0, [600.0, 100.0], 1200.0, 900.0);
    d.placement = plancraft_model::DormerPlacement::Hanging;
    r.dormers = vec![d];
    p.levels[0].roofs = vec![r];
    let g = plancraft_geom::roof::level_roofs(&p, &p.levels[0]).remove(0);
    let (gable, rise) = (g.gables.iter().map(|x| x.wall_id), g.rises[0].wall_id);
    let gables: Vec<_> = gable.collect();
    for x in [40.0, 100.0, 160.0] {
        let s = plancraft_model::Section {
            id: id(500),
            name: "AA".into(),
            level_id: p.levels[0].id,
            line: vec![[x, -1000.0], [x, 9000.0]],
            look: plancraft_model::WallSide::Left,
            depth: None,
            scale: 50,
        };
        let d = plancraft_geom::section::drawing(&p, &s, &[], "fr").unwrap();
        let base = g.gables[0].base;
        let above = |own: &dyn Fn(plancraft_model::ProjectId) -> bool| -> Vec<Vec<Point>> {
            d.cuts
                .iter()
                .filter(|c| own(c.object_id) && c.polygon.iter().all(|q| q[1] > base - 1.0))
                .map(|c| c.polygon.clone())
                .collect()
        };
        let tips = above(&|i| gables.contains(&i));
        let risen = above(&|i| i == rise);
        assert!(!risen.is_empty());
        // Pointe du pignon : la sous-face au faîtage.
        let top = tips.iter().flatten().map(|q| q[1]).fold(0.0, f64::max);
        let ridge = g.underside_at([x, 4000.0]).unwrap();
        assert!((top - ridge).abs() < 1.0, "{x} : {top} {ridge}");
        // Aucun morceau n'en recouvre un autre : son milieu n'est que dans lui.
        let all: Vec<_> = tips.iter().chain(&risen).collect();
        for (i, a) in all.iter().enumerate() {
            let n = a.len() as f64;
            let m = [0, 1].map(|k| a.iter().map(|q| q[k]).sum::<f64>() / n);
            for (j, b) in all.iter().enumerate() {
                let inside = (0..b.len()).all(|k| {
                    let (p, q) = (b[k], b[(k + 1) % b.len()]);
                    (q[0] - p[0]) * (m[1] - p[1]) - (q[1] - p[1]) * (m[0] - p[0]) > 0.0
                });
                assert_eq!(inside, i == j, "{x} : {i} {j}");
            }
        }
        // Aucun trait à l'intérieur du volume réuni : tout trait du mur prolongé est sur son bord.
        let us = || risen.iter().flatten().map(|q| q[0]);
        let (u0, u1) = (
            us().fold(f64::INFINITY, f64::min),
            us().fold(f64::NEG_INFINITY, f64::max),
        );
        let crossing = d.lines.iter().filter(|l| {
            let m = [(l.a[0] + l.b[0]) / 2.0, (l.a[1] + l.b[1]) / 2.0];
            l.kind == LineKind::Cut
                && l.object_id
                    .is_some_and(|i| i == rise || gables.contains(&i))
                && m[0] > u0 + 1.0
                && m[0] < u1 - 1.0
                && m[1] > base + 1.0
                && m[1] < risen.iter().flatten().map(|q| q[1]).fold(0.0, f64::max) - 1.0
        });
        assert_eq!(crossing.count(), 0, "{x}");
    }
}

/// Corps haut entre deux ailes basses : au sud, un seul mur ; pignons aux bouts des ailes et du
/// corps (côtés 1, 3, 5 et 7).
fn high_body() -> (Project, Roof) {
    let p = project(ring(&[
        [100.0, 100.0],
        [13_900.0, 100.0],
        [13_900.0, 3900.0],
        [9900.0, 3900.0],
        [9900.0, 7900.0],
        [4100.0, 7900.0],
        [4100.0, 3900.0],
        [100.0, 3900.0],
    ]));
    let mut r = by_sides(&p, RoofShape::Hip);
    r.eave_overhang = 300.0;
    r.verge_overhang = 200.0;
    for k in [1, 3, 5, 7] {
        r.edges[k].kind = RoofEdgeKind::Gable;
    }
    (p, r)
}

/// #662 : le mur du corps haut monte au-dessus du toit des ailes, jusqu'au rampant, et ce toit
/// continue sous le débord jusqu'à lui.
#[test]
fn corps_haut_ferme_au_dessus_des_ailes() {
    let (p, r) = high_body();
    let g = compute(&p, &p.levels[0], &r).unwrap();
    assert_eq!(g.flanks.len(), 2);
    for (x, wall) in [(9950.0, 13), (4050.0, 15)] {
        let f = g.flanks.iter().find(|f| f.piece.wall_id == id(wall));
        let f = f.expect("mur prolongé");
        assert!(f.wall);
        // Du mur au croisement des deux toits : du dessous du toit bas au dessous du toit haut.
        let out = if x > 7000.0 { 10_150.0 } else { 3850.0 };
        for y in [3800.0, 3000.0, 2300.0] {
            let t = (y - f.piece.frame.origin[1]) * f.piece.frame.d[1];
            let [low, high] = f.piece.heights_at(t).expect("fermé");
            assert!((high - g.underside_at([x, y]).unwrap()).abs() < 1e-6);
            let wing = [if x > 7000.0 { 11_000.0 } else { 3000.0 }, y];
            assert!((low - g.underside_at(wing).unwrap()).abs() < 1e-6);
            let under = g.tucked.iter().filter(|f| {
                let top = plancraft_geom::roof_skeleton::plane_of(&f.pts);
                plancraft_geom::roof_skeleton::inside_convex(&f.plan(), [out, y])
                    && (top[0] * out + top[1] * y + top[2] - g.top_at(wing).unwrap()).abs() < 1e-6
            });
            assert_eq!(under.count(), 1, "{x} {y}");
        }
    }
    // Le dessus de la toiture ne change pas : mêmes pans, mêmes surfaces.
    assert_eq!(g.surface, g.facets);
}

/// #661 : façade brisée, pentes et débords différents. Où le pan haut laisse voir plus que son
/// épaisseur au-dessus de son voisin, un panneau ou un mur ferme la marche.
#[test]
fn marches_au_hasard_fermees() {
    use plancraft_geom::roof_skeleton::{inside_convex, plane_of};
    let mut seed = 7u64;
    let mut rnd = |a: f64, b: f64| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        a + (b - a) * ((seed >> 33) as f64 / (1u64 << 31) as f64)
    };
    let mut open = 0;
    for it in 0..600 {
        let amp = [40.0, 200.0, 1500.0][it % 3];
        let n = 2 + it / 3 % 4;
        let mut pts = vec![[0.0, 0.0]];
        for k in 1..=n {
            let x = 10_000.0 * k as f64 / (n + 1) as f64 + rnd(-600.0, 600.0);
            if rnd(0.0, 1.0) < 0.3 {
                pts.push([x, pts[pts.len() - 1][1]]);
            }
            pts.push([x, rnd(-amp, amp)]);
        }
        pts.extend([[10_000.0, 0.0], [10_000.0, 8000.0], [0.0, 8000.0]]);
        let p = project(ring(&pts));
        let mut r = by_sides(&p, RoofShape::Hip);
        r.eave_overhang = 600.0;
        for e in &mut r.edges {
            if rnd(0.0, 1.0) < 0.4 {
                e.slope_deg = Some(rnd(20.0, 60.0));
            }
        }
        let g = compute(&p, &p.levels[0], &r).unwrap();
        for f in &g.surface {
            let (plan, high) = (f.plan(), plane_of(&f.pts));
            let z = |pl: [f64; 3], q: Point| pl[0] * q[0] + pl[1] * q[1] + pl[2];
            for k in 0..plan.len() {
                let (a, b) = (plan[k], plan[(k + 1) % plan.len()]);
                let l = (b[0] - a[0]).hypot(b[1] - a[1]);
                if l < 5.0 {
                    continue;
                }
                let m = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
                let out = [m[0] + (b[1] - a[1]) / l, m[1] - (b[0] - a[0]) / l];
                let Some(o) = g.surface.iter().find(|o| inside_convex(&o.plan(), out)) else {
                    continue;
                };
                let (low, top) = (z(plane_of(&o.pts), m), z(high, m) - f.vt);
                if top - low < 5.0 {
                    continue;
                }
                open += 1;
                let closed = g.flanks.iter().any(|x| {
                    let w = &x.piece.frame;
                    let v = [m[0] - w.origin[0], m[1] - w.origin[1]];
                    let (t, off) = (v[0] * w.d[0] + v[1] * w.d[1], v[0] * w.n[0] + v[1] * w.n[1]);
                    let z = x.piece.heights_at(t);
                    off.abs() < 1.0 && z.is_some_and(|[z0, z1]| z0 <= low && (z1 - top).abs() < 0.1)
                });
                assert!(closed, "essai {it}, {m:?} : {low} {top}");
            }
        }
    }
    assert!(open > 100, "{open}");
}
