//! S15.4 : géométrie des toitures simples (rectangle orienté, pans, débords, pignons).

use plancraft_geom::roof::{self, compute, oriented_rect};
use plancraft_model::{Project, ProjectId, Roof, RoofShape, Wall, WallAlignment};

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
        shape: None,
        niches: Vec::new(),
        contact: Default::default(),
        photos: Vec::new(),
    }
}

/// Murs dont les faces extérieures font le rectangle `[0, w] × [0, h]` (tracés au milieu).
fn rect_walls(w: f64, h: f64) -> Vec<Wall> {
    let pts = [
        [100.0, 100.0],
        [w - 100.0, 100.0],
        [w - 100.0, h - 100.0],
        [100.0, h - 100.0],
    ];
    (0..4)
        .map(|k| wall(10 + k as u128, pts[k], pts[(k + 1) % 4]))
        .collect()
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

fn gable(pitch: f64) -> Roof {
    Roof {
        id: id(99),
        shape: RoofShape::Gable,
        pitch_deg: pitch,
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

/// Sommets distincts des morceaux d'un pan.
fn pan_points(pan: &plancraft_geom::roof::Pan) -> Vec<[f64; 2]> {
    let mut v: Vec<[f64; 2]> = Vec::new();
    for q in pan.pieces.iter().flatten() {
        if !v
            .iter()
            .any(|o| (o[0] - q[0]).abs() < 1e-6 && (o[1] - q[1]).abs() < 1e-6)
        {
            v.push(*q);
        }
    }
    v
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn rectangle_oriente_aire_minimale_et_grand_cote() {
    // Rectangle 10 × 4 tourné de 30°.
    let r = 30f64.to_radians();
    let (c, s) = (r.cos(), r.sin());
    let pts: Vec<Point> = [[0.0, 0.0], [10.0, 0.0], [10.0, 4.0], [0.0, 4.0]]
        .iter()
        .map(|p| [p[0] * c - p[1] * s, p[0] * s + p[1] * c])
        .collect();
    let o = oriented_rect(&pts, None).unwrap();
    assert!((o.half_u - 5.0).abs() < 1e-9 && (o.half_v - 2.0).abs() < 1e-9);
    assert!((o.u[0].abs() - c).abs() < 1e-9, "u le long du grand côté");
    // Direction imposée : u la suit, même sur le petit côté.
    let o = oriented_rect(&pts, Some(120.0)).unwrap();
    assert!((o.half_u - 2.0).abs() < 1e-9);
    assert!(oriented_rect(&pts[..2], None).is_none());
}

/// REQ-01 et REQ-03 : rectangle 10 × 8 m, deux pans, faîtage parallèle au côté de 10 m.
#[test]
fn req01_req03_couvre_le_rectangle_faitage_dans_la_longueur() {
    let p = project(rect_walls(10_000.0, 8_000.0));
    let level = &p.levels[0];
    let g = compute(&p, level, &gable(35.0)).unwrap();
    assert!(!g.simplified);
    assert!((g.rect.half_u - 5000.0).abs() < 1e-6 && (g.rect.half_v - 4000.0).abs() < 1e-6);
    assert!((g.rect.center[0] - 5000.0).abs() < 1e-6 && (g.rect.center[1] - 4000.0).abs() < 1e-6);
    for q in [
        [0.0, 0.0],
        [10_000.0, 0.0],
        [10_000.0, 8_000.0],
        [0.0, 8_000.0],
        [5000.0, 4000.0],
    ] {
        assert!(g.top_at(q).is_some(), "{q:?} couvert");
    }
    assert!(g.top_at([-10.0, 4000.0]).is_none());
    assert_eq!(g.pans.len(), 2);
    let [a, b] = g.ridge;
    assert!(
        close(a[1], 4000.0) && close(b[1], 4000.0),
        "faîtage horizontal en plan"
    );
    assert!(((b[0] - a[0]).abs() - 10_000.0).abs() < 1e-6);
    // Direction imposée.
    let mut r = gable(35.0);
    r.ridge_direction_deg = Some(90.0);
    let g = compute(&p, level, &r).unwrap();
    let [a, b] = g.ridge;
    assert!(close(a[0], 5000.0) && close(b[0], 5000.0));
    assert!(((b[1] - a[1]).abs() - 8000.0).abs() < 1e-6);
}

/// REQ-02 : quatre pans, faîtage raccourci des croupes.
#[test]
fn req02_quatre_pans() {
    let p = project(rect_walls(10_000.0, 8_000.0));
    let mut r = gable(35.0);
    r.shape = RoofShape::Hip;
    let g = compute(&p, &p.levels[0], &r).unwrap();
    assert_eq!(g.pans.len(), 4);
    assert_eq!(
        pan_points(g.pan(1).unwrap()).len(),
        3,
        "croupe triangulaire"
    );
    let [a, b] = g.ridge;
    assert!(((b[0] - a[0]).abs() - 2000.0).abs() < 1e-6, "10 − 8 m");
    assert!(g.gables.is_empty(), "pas de pignon");
    // Les quatre égouts sont à la même altitude.
    let eaves: Vec<f64> = [
        [5000.0, 0.0],
        [5000.0, 8000.0],
        [0.0, 4000.0],
        [10_000.0, 4000.0],
    ]
    .iter()
    .map(|q| g.top_at(*q).unwrap())
    .collect();
    assert!(eaves.iter().all(|z| close(*z, eaves[0])));
    // Carré : pyramide.
    let p = project(rect_walls(8_000.0, 8_000.0));
    let g = compute(&p, &p.levels[0], &r).unwrap();
    assert!(close(g.ridge[0][0], g.ridge[1][0]));
}

/// REQ-04 et REQ-06 : 35° sur 8 m sans débord, faîtage à 4 × tan 35° au-dessus de l'égout ;
/// complexe de 250 mm.
#[test]
fn req04_req06_pente_et_epaisseur() {
    let p = project(rect_walls(10_000.0, 8_000.0));
    let g = compute(&p, &p.levels[0], &gable(35.0)).unwrap();
    let eave = g.top_at([5000.0, 0.0]).unwrap();
    let ridge = g.top_at([5000.0, 4000.0]).unwrap();
    assert!((ridge - eave - 4000.0 * 35f64.to_radians().tan()).abs() < 1e-6);
    assert!((ridge - eave - 2800.8).abs() < 0.1);
    assert!((g.ridge[0][2] - ridge).abs() < 1e-6);
    assert!((g.vertical_thickness * 35f64.to_radians().cos() - 250.0).abs() < 1e-9);
    assert!(close(g.eave_z, 2500.0), "haut des murs par défaut");
    assert!(close(eave - g.vertical_thickness, g.eave_z));
    // Hauteur de base donnée.
    let mut r = gable(35.0);
    r.base_height = Some(3000.0);
    assert!(close(compute(&p, &p.levels[0], &r).unwrap().eave_z, 3000.0));
}

/// REQ-05 : débords d'égout 400 et de rive 300.
#[test]
fn req05_debords() {
    let p = project(rect_walls(10_000.0, 8_000.0));
    let mut r = gable(35.0);
    r.eave_overhang = 400.0;
    r.verge_overhang = 300.0;
    let g = compute(&p, &p.levels[0], &r).unwrap();
    let ys: Vec<f64> = g
        .pans
        .iter()
        .flat_map(|p| p.pieces.iter().flatten().map(|q| q[1]))
        .collect();
    let xs: Vec<f64> = g
        .pans
        .iter()
        .flat_map(|p| p.pieces.iter().flatten().map(|q| q[0]))
        .collect();
    let min = |v: &[f64]| v.iter().copied().fold(f64::INFINITY, f64::min);
    let max = |v: &[f64]| v.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    assert!(
        close(min(&ys), -400.0) && close(max(&ys), 8400.0),
        "égout à 400 des murs"
    );
    assert!(
        close(min(&xs), -300.0) && close(max(&xs), 10_300.0),
        "rive à 300"
    );
    let tan = 35f64.to_radians().tan();
    let at_face = g.top_at([5000.0, 0.0]).unwrap();
    let at_edge = g.top_at([5000.0, -400.0]).unwrap();
    assert!(
        (at_face - at_edge - 400.0 * tan).abs() < 1e-6,
        "le pan se prolonge"
    );
}

/// REQ-07 : les murs pignons montent jusqu'au rampant.
#[test]
fn req07_pignons() {
    let p = project(rect_walls(10_000.0, 8_000.0));
    let g = compute(&p, &p.levels[0], &gable(35.0)).unwrap();
    let mut ids: Vec<ProjectId> = g.gables.iter().map(|x| x.wall_id).collect();
    ids.sort();
    assert_eq!(ids, vec![id(11), id(13)], "murs est et ouest");
    let tan = 35f64.to_radians().tan();
    for gb in &g.gables {
        assert!(close(gb.base, 2500.0));
        // Milieu du mur (sous le faîtage) : sous-face à 2500 + 3900 × tan (tracé à 100 de la
        // face, b = 0 au milieu).
        let top = gb.top_at(3900.0);
        assert!((top - (2500.0 + 4000.0 * tan)).abs() < 1e-6, "{top}");
        // Bouts : au droit de l'égout la sous-face est à 2500 + 100 × tan.
        assert!((gb.top_at(0.0) - (2500.0 + 100.0 * tan)).abs() < 1e-6);
        assert!(gb.faces().len() >= 5);
    }
    // Quatre pans : aucun pignon (vérifié dans req02).
}

/// REQ-08 : maison en L, toiture sur le rectangle englobant, signalée simplifiée.
#[test]
fn req08_contour_en_l_simplifie() {
    let pts = [
        [100.0, 100.0],
        [9900.0, 100.0],
        [9900.0, 4900.0],
        [5100.0, 4900.0],
        [5100.0, 7900.0],
        [100.0, 7900.0],
    ];
    let walls = (0..6)
        .map(|k| wall(20 + k as u128, pts[k], pts[(k + 1) % 6]))
        .collect();
    let p = project(walls);
    let g = compute(&p, &p.levels[0], &gable(35.0)).unwrap();
    assert!(g.simplified);
    assert!((g.rect.area() - 80_000_000.0).abs() < 1.0);
}

/// Seul le bâtiment retenu est couvert (#726) : ni un muret de jardin, même plus haut, ni une annexe
/// détachée ne changent le toit, avec ou sans réglage par côté. Sans mur retenu (projets d'avant), le
/// toit s'étend toujours à tous les murs.
#[test]
fn murs_detaches_non_couverts() {
    let house = rect_walls(12_000.0, 8_000.0);
    let alone = project(house.clone());
    let mut fence = wall(50, [42_000.0, 0.0], [42_000.0, 6000.0]);
    fence.height = 4000.0;
    // Tracé sur sa face : le milieu de la ligne est au bord de l'emprise.
    fence.alignment = WallAlignment::Left;
    let shed = rect_walls(3000.0, 2000.0).into_iter().enumerate();
    let shed = shed.map(|(k, mut w)| {
        w.id = id(60 + k as u128);
        for q in [&mut w.start, &mut w.end] {
            q[0] += 20_000.0;
        }
        w.height = 3200.0;
        w
    });
    let mut around = house.clone();
    around.push(fence);
    around.extend(shed);
    let around = project(around);
    for by_side in [false, true] {
        let mut r = gable(35.0);
        if by_side {
            let sides = roof::default_edges(&alone, &alone.levels[0], &r).unwrap();
            r.edges = (sides.into_iter())
                .map(|(_, kind)| plancraft_model::RoofEdge {
                    kind,
                    slope_deg: None,
                    eave_overhang: None,
                    verge_overhang: None,
                })
                .collect();
        }
        let whole = compute(&around, &around.levels[0], &r).unwrap();
        r.walls = house.iter().map(|w| w.id).collect();
        let a = compute(&alone, &alone.levels[0], &r).unwrap();
        let b = compute(&around, &around.levels[0], &r).unwrap();
        assert!(!b.simplified && (by_side || whole.simplified));
        assert!(whole.rect.area() > 2.0 * b.rect.area(), "{by_side}");
        assert_eq!((a.rect, a.eave_z), (b.rect, b.eave_z), "{by_side}");
        assert_eq!(a.pans, b.pans, "{by_side}");
    }
}

/// Sans pièce fermée, tous les murs portent le toit (#726) : deux pignons seuls, auvent sur trois
/// murets séparés.
#[test]
fn murs_separes_couverts() {
    let house = rect_walls(12_000.0, 8_000.0);
    let gables = vec![house[1].clone(), house[3].clone()];
    let p = project(gables);
    let g = compute(&p, &p.levels[0], &gable(35.0)).unwrap();
    assert!(
        (g.rect.area() - 12_000.0 * 7800.0).abs() < 1e4,
        "{}",
        g.rect.area()
    );
    let posts = [[0.0, 0.0], [5000.0, 0.0], [0.0, 4000.0]];
    let posts = posts.iter().enumerate();
    let p = project(
        posts
            .map(|(k, q)| wall(70 + k as u128, *q, [q[0] + 1000.0, q[1]]))
            .collect(),
    );
    let g = compute(&p, &p.levels[0], &gable(35.0)).unwrap();
    assert!(
        (g.rect.area() - 6000.0 * 4200.0).abs() < 1e4,
        "{}",
        g.rect.area()
    );
}

/// Sans mur extérieur : erreur ; cloisons seules ignorées.
#[test]
fn sans_mur_exterieur() {
    let mut walls = rect_walls(10_000.0, 8_000.0);
    for w in &mut walls {
        w.category = plancraft_model::WallCategory::Partition;
    }
    let p = project(walls);
    assert_eq!(
        compute(&p, &p.levels[0], &gable(35.0)),
        Err(roof::RoofError::NoExteriorWalls)
    );
}

/// REQ-10 : plans de plafond rampant dérivés de la sous-face.
#[test]
fn req10_plans_de_plafond() {
    let p = project(rect_walls(10_000.0, 8_000.0));
    let level = &p.levels[0];
    let g = compute(&p, level, &gable(35.0)).unwrap();
    let planes = g.ceiling_planes(level);
    assert_eq!(planes.len(), 2);
    let tan = 35f64.to_radians().tan();
    for q in [[5000.0, 1000.0], [5000.0, 4000.0], [2000.0, 7000.0]] {
        let h = planes
            .iter()
            .map(|pl| pl.height_at(q))
            .fold(f64::INFINITY, f64::min);
        assert!(
            (h - (g.underside_at(q).unwrap() - level.elevation)).abs() < 1e-6,
            "{q:?}"
        );
    }
    assert!((planes[0].height_at([5000.0, 4000.0]) - (2500.0 + 4000.0 * tan)).abs() < 1e-6);
}

/// Faces des pans : chacune plane et tournée vers l'extérieur.
#[test]
fn faces_tournees_vers_l_exterieur() {
    let p = project(rect_walls(10_000.0, 8_000.0));
    let mut r = gable(35.0);
    r.shape = RoofShape::Hip;
    r.eave_overhang = 300.0;
    let g = compute(&p, &p.levels[0], &r).unwrap();
    for (i, f) in g.faces() {
        // Normale de Newell ; le centre du pan en dessous du dessus doit être derrière.
        let mut n = [0.0; 3];
        for k in 0..f.len() {
            let (a, b) = (f[k], f[(k + 1) % f.len()]);
            n[0] += (a[1] - b[1]) * (a[2] + b[2]);
            n[1] += (a[2] - b[2]) * (a[0] + b[0]);
            n[2] += (a[0] - b[0]) * (a[1] + b[1]);
        }
        let pan = g.pan(i).unwrap();
        let pts = pan_points(pan);
        let c = pts
            .iter()
            .fold([0.0, 0.0], |s, q| [s[0] + q[0], s[1] + q[1]]);
        let c = [c[0] / pts.len() as f64, c[1] / pts.len() as f64];
        let inside = [c[0], c[1], pan.top(c) - g.vertical_thickness / 2.0];
        let fc = f
            .iter()
            .fold([0.0; 3], |s, q| [s[0] + q[0], s[1] + q[1], s[2] + q[2]]);
        let fc = fc.map(|x| x / f.len() as f64);
        let out = [fc[0] - inside[0], fc[1] - inside[1], fc[2] - inside[2]];
        assert!(
            n[0] * out[0] + n[1] * out[1] + n[2] * out[2] > 0.0,
            "face {f:?}"
        );
    }
}

fn with_roof(r: Roof) -> Project {
    let mut p = project(rect_walls(10_000.0, 8_000.0));
    p.levels[0].roofs.push(r);
    p
}

fn facade(az: f64) -> plancraft_model::Elevation {
    plancraft_model::Elevation {
        id: id(100),
        name: "Façade".into(),
        kind: plancraft_model::ElevationKind::Facade,
        azimuth: Some(az),
        wall_id: None,
        side: None,
        room_id: None,
        depth: None,
        scale: 50,
    }
}

/// REQ-09 : façades. Pignon (est) : la pente monte jusqu'au faîtage, le mur pignon aussi ;
/// gouttereau (sud) : faîtage horizontal sur toute la longueur.
#[test]
fn req09_facades() {
    let mut r = gable(35.0);
    r.verge_overhang = 300.0;
    let p = with_roof(r);
    let tan = 35f64.to_radians().tan();
    let top = 2500.0 + 250.0 / 35f64.to_radians().cos() + 4000.0 * tan;
    let east = plancraft_geom::elevation::drawing(&p, &facade(90.0), "fr").unwrap();
    let roof_lines: Vec<_> = east
        .lines
        .iter()
        .filter(|l| l.object_id == Some(id(99)))
        .collect();
    assert!(!roof_lines.is_empty());
    let zmax = roof_lines
        .iter()
        .flat_map(|l| [l.a[1], l.b[1]])
        .fold(f64::NEG_INFINITY, f64::max);
    assert!((zmax - top).abs() < 1e-3, "{zmax} / {top}");
    // Rampant en biais visible.
    assert!(roof_lines
        .iter()
        .any(|l| (l.a[1] - l.b[1]).abs() > 100.0 && (l.a[0] - l.b[0]).abs() > 100.0));
    // Mur pignon visible au-dessus de 2500, jusque sous le débord de rive qui passe devant lui.
    assert!(east
        .fills
        .iter()
        .filter(|f| f.surface.object_id == id(11))
        .flat_map(|f| f.polygons.iter().flatten())
        .any(|q| q[1] > 4000.0));
    let south = plancraft_geom::elevation::drawing(&p, &facade(180.0), "fr").unwrap();
    let ridge = south.lines.iter().find(|l| {
        l.object_id == Some(id(99)) && (l.a[1] - top).abs() < 1e-3 && (l.b[1] - top).abs() < 1e-3
    });
    let ridge = ridge.expect("faîtage vu");
    assert!(
        ((ridge.a[0] - ridge.b[0]).abs() - 10_600.0).abs() < 1e-3,
        "10 m + 2 rives"
    );
}

/// REQ-09 : coupe transversale, le pan est coupé en bande inclinée ; coupe longitudinale par le
/// faîtage, les pignons sont coupés au-dessus des murs.
#[test]
fn req09_coupe() {
    let mut r = gable(35.0);
    r.eave_overhang = 400.0;
    let p = with_roof(r);
    let s = plancraft_model::Section {
        id: id(200),
        name: "AA".into(),
        level_id: p.levels[0].id,
        line: vec![[5000.0, -2000.0], [5000.0, 10_000.0]],
        look: plancraft_model::WallSide::Left,
        depth: None,
        scale: 50,
    };
    let d = plancraft_geom::section::drawing(&p, &s, &[], "fr").unwrap();
    let cut: Vec<_> = d.cuts.iter().filter(|c| c.object_id == id(99)).collect();
    assert_eq!(cut.len(), 2, "deux pans coupés");
    for c in &cut {
        assert!((c.thickness - 250.0).abs() < 1e-6);
        let w = c
            .polygon
            .iter()
            .map(|q| q[0])
            .fold(f64::NEG_INFINITY, f64::max)
            - c.polygon.iter().map(|q| q[0]).fold(f64::INFINITY, f64::min);
        assert!((w - 4400.0).abs() < 1e-6, "4 m + débord de 400 : {w}");
    }
    let s2 = plancraft_model::Section {
        line: vec![[-1000.0, 4000.0], [11_000.0, 4000.0]],
        ..s
    };
    let d = plancraft_geom::section::drawing(&p, &s2, &[], "fr").unwrap();
    let gables: Vec<_> = d
        .cuts
        .iter()
        .filter(|c| c.object_id == id(11) || c.object_id == id(13))
        .filter(|c| c.polygon.iter().any(|q| q[1] > 2600.0))
        .collect();
    assert_eq!(gables.len(), 2, "deux pignons coupés");
}
