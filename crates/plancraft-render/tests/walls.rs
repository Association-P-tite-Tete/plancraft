//! Murs du modèle dans la vue plan (S03.1) : contour d'ensemble sans trait aux raccords.

mod gpu;

use plancraft_commands::view::PlanView;
use plancraft_model::{Project, ProjectId, Timestamp, Wall, WallAlignment};
use plancraft_render::{plan_scene, Adapter, Image, Shape};

fn id(n: u128) -> ProjectId {
    ProjectId::from_u128(n)
}

fn open() -> Option<gpu::Gpu> {
    gpu::open(Adapter::Auto)
}

fn wall(n: u128, a: [f64; 2], b: [f64; 2]) -> Wall {
    Wall {
        id: id(n),
        start: a,
        end: b,
        thickness: 200.0,
        height: 2700.0,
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

/// Pièce de 5 × 4 m fermée, refend en T au milieu, mur qui croise le refend.
fn project() -> Project {
    let mut p = Project::new(
        id(1),
        id(2),
        "Murs",
        "FR",
        None,
        Timestamp("2026-12-07T00:00:00Z".into()),
    );
    let pts = [[0.0, 0.0], [5000.0, 0.0], [5000.0, 4000.0], [0.0, 4000.0]];
    let walls = &mut p.levels[0].walls;
    for i in 0..4 {
        walls.push(wall(10 + i as u128, pts[i], pts[(i + 1) % 4]));
    }
    walls.push(wall(20, [2500.0, 0.0], [2500.0, 4000.0]));
    walls.push(wall(21, [1500.0, 2000.0], [3500.0, 2000.0]));
    p
}

fn white(p: [u8; 4]) -> bool {
    p[0] > 245 && p[1] > 245 && p[2] > 245
}

#[test]
fn scene_des_murs() {
    let p = project();
    let s = plan_scene(&p);
    let walls: Vec<_> = s.items.iter().filter(|i| !i.object_id.is_nil()).collect();
    // 6 murs, le dernier coupé en deux par le refend plus ancien.
    assert_eq!(walls.len(), 7);
    assert!(walls.iter().all(|i| !i.stroke && i.level_id == id(2)));
    let outlines: Vec<_> = s.items.iter().filter(|i| i.object_id.is_nil()).collect();
    // Bord extérieur et deux pièces.
    assert_eq!(outlines.len(), 3);
    assert!(outlines
        .iter()
        .all(|i| matches!(i.shape, Shape::Polyline(_)) && i.stroke));
}

#[test]
fn rendu_des_raccords() {
    let Some(mut r) = open() else { return };
    let p = project();
    let scene = plan_scene(&p);
    let mut v = PlanView {
        viewport: [500, 420],
        grid: false,
        ..PlanView::default()
    };
    v.fit([-300.0, -300.0, 5300.0, 4300.0]);
    let img = r.render(&scene, &v, Some(id(2)));
    let at = |x: f64, y: f64| {
        let s = v.to_screen([x, y]);
        img.pixel(s[0] as u32, s[1] as u32)
    };
    // Faces extérieure et intérieure tracées.
    assert!(!white(at(2500.0, -100.0)) || !white(at(2500.0, -99.0)));
    // Aucun trait dans le corps des murs aux raccords : L (coin), T (refend sur la façade), X.
    for (x, y) in [
        (5000.0, 4000.0),
        (2500.0, 50.0),
        (2500.0, 2000.0),
        (50.0, 2000.0),
    ] {
        assert!(
            white(at(x, y)),
            "trait parasite en ({x}, {y}) : {:?}",
            at(x, y)
        );
    }
    // Survol : le mur sous le curseur, jamais le contour d'ensemble.
    let s = v.to_screen([1000.0, 0.0]);
    let hit = r.pick(&scene, &v, Some(id(2)), s).expect("mur survolé");
    assert_eq!(scene.items[hit].object_id, id(10));
    let path = format!(
        "{}/tests/references/s03-murs.png",
        env!("CARGO_MANIFEST_DIR")
    );
    if std::env::var_os("PLANCRAFT_UPDATE_REFERENCES").is_some() {
        std::fs::write(&path, img.to_png()).unwrap();
        return;
    }
    let expected = Image::from_png(&std::fs::read(&path).expect("image de référence")).unwrap();
    let d = img.difference(&expected, 64);
    assert!(d <= 0.01, "{:.2} % des pixels diffèrent", d * 100.0);
}

/// Rectangle en parpaing doublé de la bibliothèque, face extérieure du parpaing sur le tracé.
#[test]
fn s03_2_couches_hachurees() {
    let mut p = Project::new(
        id(1),
        id(2),
        "Couches",
        "FR",
        None,
        Timestamp("2026-12-08T00:00:00Z".into()),
    );
    p.wall_types = plancraft_commands::walltype::library("FR");
    let ty = p
        .wall_types
        .iter()
        .find(|t| t.name_key.as_deref() == Some("walltype-builtin-parpaing-20-doublage"))
        .unwrap()
        .clone();
    let pts = [[0.0, 0.0], [4000.0, 0.0], [4000.0, 3000.0], [0.0, 3000.0]];
    for i in 0..4 {
        p.levels[0].walls.push(Wall {
            walltype_id: Some(ty.id),
            reference: Some(plancraft_model::CoreReference::CoreExterior),
            thickness: ty.thickness(),
            ..wall(30 + i as u128, pts[i], pts[(i + 1) % 4])
        });
    }
    let scene = plan_scene(&p);
    let w = scene.items.iter().find(|i| i.object_id == id(30)).unwrap();
    // Parpaing et isolant hachurés, plaque sans hachure.
    let mats: Vec<&str> = w.layers.iter().map(|l| l.material.as_str()).collect();
    assert_eq!(mats, ["masonry", "insulation"]);
    let Some(mut r) = open() else { return };
    let mut v = PlanView {
        viewport: [480, 380],
        grid: false,
        ..PlanView::default()
    };
    v.fit([-300.0, -300.0, 1500.0, 1200.0]);
    let img = r.render(&scene, &v, Some(id(2)));
    let path = format!(
        "{}/tests/references/s03-2-couches.png",
        env!("CARGO_MANIFEST_DIR")
    );
    if std::env::var_os("PLANCRAFT_UPDATE_REFERENCES").is_some() {
        std::fs::write(&path, img.to_png()).unwrap();
        return;
    }
    let expected = Image::from_png(&std::fs::read(&path).expect("image de référence")).unwrap();
    let d = img.difference(&expected, 64);
    assert!(d <= 0.01, "{:.2} % des pixels diffèrent", d * 100.0);
}

/// Pièce en murs simples avec un doublage collé sur un mur, une portion de doublage sur ossature
/// et une cloison 72/48 (S03.3).
#[test]
fn s03_3_cloison_et_doublages() {
    use plancraft_model::{Lining, LiningMode, WallCategory, WallSide};
    let mut p = Project::new(
        id(1),
        id(2),
        "Cloisons",
        "FR",
        None,
        Timestamp("2026-12-08T00:00:00Z".into()),
    );
    p.wall_types = plancraft_commands::walltype::library("FR");
    let pts = [[0.0, 0.0], [4000.0, 0.0], [4000.0, 3000.0], [0.0, 3000.0]];
    for i in 0..4 {
        p.levels[0]
            .walls
            .push(wall(40 + i as u128, pts[i], pts[(i + 1) % 4]));
    }
    // Tracé dans le sens trigonométrique : l'intérieur de la pièce est à gauche.
    p.levels[0].walls[0].linings.push(Lining {
        id: id(50),
        side: WallSide::Left,
        from: None,
        to: None,
        mode: LiningMode::Glued,
        insulation: 80.0,
        air_gap: None,
        board: 12.5,
    });
    p.levels[0].walls[1].linings.push(Lining {
        id: id(51),
        side: WallSide::Left,
        from: Some(500.0),
        to: Some(2000.0),
        mode: LiningMode::Framed,
        insulation: 45.0,
        air_gap: Some(10.0),
        board: 12.5,
    });
    let ty = p
        .wall_types
        .iter()
        .find(|t| t.name_key.as_deref() == Some("walltype-builtin-cloison-72-48"))
        .unwrap()
        .clone();
    p.levels[0].walls.push(Wall {
        walltype_id: Some(ty.id),
        thickness: ty.thickness(),
        category: WallCategory::Partition,
        ..wall(45, [2000.0, 1200.0], [2000.0, 2900.0])
    });
    let scene = plan_scene(&p);
    let l = scene.items.iter().find(|i| i.object_id == id(50)).unwrap();
    assert_eq!(l.category, "lining");
    assert!(l.stroke);
    let mats: Vec<&str> = l.layers.iter().map(|l| l.material.as_str()).collect();
    assert_eq!(mats, ["insulation"]);
    let Some(mut r) = open() else { return };
    let mut v = PlanView {
        viewport: [480, 380],
        grid: false,
        ..PlanView::default()
    };
    v.fit([-300.0, -300.0, 4300.0, 3300.0]);
    let img = r.render(&scene, &v, Some(id(2)));
    let path = format!(
        "{}/tests/references/s03-3-doublages.png",
        env!("CARGO_MANIFEST_DIR")
    );
    if std::env::var_os("PLANCRAFT_UPDATE_REFERENCES").is_some() {
        std::fs::write(&path, img.to_png()).unwrap();
        return;
    }
    let expected = Image::from_png(&std::fs::read(&path).expect("image de référence")).unwrap();
    let d = img.difference(&expected, 64);
    assert!(d <= 0.01, "{:.2} % des pixels diffèrent", d * 100.0);
}

/// Pièce avec une porte de chaque type (S03.4) : débattements, panneau, logement.
#[test]
fn s03_4_portes() {
    use plancraft_model::{HingeSide, Opening, OpeningKind, WallSide};
    let mut p = Project::new(
        id(1),
        id(2),
        "Portes",
        "FR",
        None,
        Timestamp("2026-12-08T00:00:00Z".into()),
    );
    let pts = [[0.0, 0.0], [5000.0, 0.0], [5000.0, 4000.0], [0.0, 4000.0]];
    for i in 0..4 {
        p.levels[0]
            .walls
            .push(wall(60 + i as u128, pts[i], pts[(i + 1) % 4]));
    }
    let door = |n: u128, kind, offset, width, hinge_side, opens_to| Opening {
        id: id(n),
        kind,
        offset,
        width,
        height: 2040.0,
        hinge_side,
        opens_to,
        frame: 0.0,
        sill: 0.0,
        shutter: None,
        setting: None,
        arch: None,
        lintel: None,
    };
    // Tracé trigonométrique : l'intérieur est à gauche.
    let w = &mut p.levels[0].walls;
    w[0].openings.push(door(
        70,
        OpeningKind::Swing,
        1000.0,
        830.0,
        HingeSide::Start,
        WallSide::Left,
    ));
    w[0].openings.push(door(
        71,
        OpeningKind::Pocket,
        3000.0,
        830.0,
        HingeSide::End,
        WallSide::Left,
    ));
    w[1].openings.push(door(
        72,
        OpeningKind::DoubleSwing,
        1200.0,
        1400.0,
        HingeSide::Start,
        WallSide::Left,
    ));
    w[2].openings.push(door(
        73,
        OpeningKind::SlidingSurface,
        1500.0,
        900.0,
        HingeSide::Start,
        WallSide::Left,
    ));
    let scene = plan_scene(&p);
    // Débattement : arc de rayon égal au vantail, centré sur la paumelle (1000, 100).
    let arc = scene
        .items
        .iter()
        .filter(|i| i.object_id == id(70))
        .nth(1)
        .unwrap();
    assert_eq!(arc.category, "opening");
    for q in arc.shape.points() {
        let r = (q[0] - 1000.0).hypot(q[1] - 100.0);
        assert!((r - 830.0).abs() < 1e-6, "{r}");
    }
    let pocket = scene
        .items
        .iter()
        .find(|i| i.object_id == id(71) && i.category == "hidden")
        .unwrap();
    let xs: Vec<f64> = pocket.shape.points().iter().map(|q| q[0]).collect();
    let span =
        xs.iter().cloned().fold(f64::MIN, f64::max) - xs.iter().cloned().fold(f64::MAX, f64::min);
    assert!((span - 830.0).abs() < 1e-6);
    let Some(mut r) = open() else { return };
    let mut v = PlanView {
        viewport: [480, 400],
        grid: false,
        ..PlanView::default()
    };
    v.fit([-300.0, -300.0, 5300.0, 4300.0]);
    let img = r.render(&scene, &v, Some(id(2)));
    let path = format!(
        "{}/tests/references/s03-4-portes.png",
        env!("CARGO_MANIFEST_DIR")
    );
    if std::env::var_os("PLANCRAFT_UPDATE_REFERENCES").is_some() {
        std::fs::write(&path, img.to_png()).unwrap();
        return;
    }
    let expected = Image::from_png(&std::fs::read(&path).expect("image de référence")).unwrap();
    let d = img.difference(&expected, 64);
    assert!(d <= 0.01, "{:.2} % des pixels diffèrent", d * 100.0);
}

/// Façade avec une fenêtre de chaque type (S03.5) : menuiserie, vantaux, allège, coffre.
#[test]
fn s03_5_fenetres() {
    use plancraft_model::{
        HingeSide, Opening, OpeningKind, Shutter, ShutterBox, ShutterKind, WallSide, WindowSetting,
    };
    let mut p = Project::new(
        id(1),
        id(2),
        "Fenêtres",
        "FR",
        None,
        Timestamp("2026-12-08T00:00:00Z".into()),
    );
    p.levels[0].walls.push(wall(80, [0.0, 0.0], [9000.0, 0.0]));
    let kinds = [
        OpeningKind::Single,
        OpeningKind::Double,
        OpeningKind::TiltTurn,
        OpeningKind::Sliding,
        OpeningKind::Fixed,
        OpeningKind::FrenchDoor,
    ];
    for (i, kind) in kinds.into_iter().enumerate() {
        let french = kind == OpeningKind::FrenchDoor;
        p.levels[0].walls[0].openings.push(Opening {
            id: id(90 + i as u128),
            kind,
            offset: 200.0 + 1450.0 * i as f64,
            width: 1200.0,
            height: if french { 2150.0 } else { 1250.0 },
            hinge_side: HingeSide::Start,
            opens_to: WallSide::Left,
            frame: 0.0,
            sill: if french { 0.0 } else { 950.0 },
            shutter: (i == 1).then_some(Shutter {
                kind: ShutterKind::Roller,
                box_side: ShutterBox::Inside,
                box_height: 200.0,
            }),
            setting: Some(if i == 0 {
                WindowSetting::Inner
            } else {
                WindowSetting::Middle
            }),
            arch: None,
            lintel: None,
        });
    }
    let scene = plan_scene(&p);
    let cats = |n: u128| -> Vec<String> {
        scene
            .items
            .iter()
            .filter(|i| i.object_id == id(n))
            .map(|i| i.category.clone())
            .collect()
    };
    // Un vantail : trait, arc, menuiserie, deux lignes d'allège.
    assert_eq!(cats(90), ["opening"; 5]);
    // Deux vantaux avec coffre intérieur : 4 + menuiserie + 2 allèges + coffre caché.
    assert_eq!(cats(91).iter().filter(|c| *c == "hidden").count(), 1);
    assert_eq!(cats(91).len(), 8);
    // Porte-fenêtre : pas de ligne d'allège.
    assert_eq!(cats(95).len(), 5);
    // Symboles distincts d'un type à l'autre.
    let counts: Vec<usize> = (90..96).map(|n| cats(n).len()).collect();
    assert_eq!(counts, [5, 8, 6, 5, 4, 5]);
    let Some(mut r) = open() else { return };
    let mut v = PlanView {
        viewport: [640, 240],
        grid: false,
        ..PlanView::default()
    };
    v.fit([-300.0, -1000.0, 9300.0, 1600.0]);
    let img = r.render(&scene, &v, Some(id(2)));
    let path = format!(
        "{}/tests/references/s03-5-fenetres.png",
        env!("CARGO_MANIFEST_DIR")
    );
    if std::env::var_os("PLANCRAFT_UPDATE_REFERENCES").is_some() {
        std::fs::write(&path, img.to_png()).unwrap();
        return;
    }
    let expected = Image::from_png(&std::fs::read(&path).expect("image de référence")).unwrap();
    let d = img.difference(&expected, 64);
    assert!(d <= 0.01, "{:.2} % des pixels diffèrent", d * 100.0);
}

/// Pièces détectées (S05.1) : fond clair sous les murs, pièce non fermée en alerte.
#[test]
fn s05_1_pieces() {
    let mut p = Project::new(
        id(1),
        id(2),
        "Pièces",
        "FR",
        None,
        Timestamp("2026-12-09T00:00:00Z".into()),
    );
    let pts = [[0.0, 0.0], [5000.0, 0.0], [5000.0, 4000.0], [0.0, 4000.0]];
    for i in 0..4 {
        p.levels[0]
            .walls
            .push(wall(100 + i as u128, pts[i], pts[(i + 1) % 4]));
    }
    p.levels[0]
        .walls
        .push(wall(110, [2000.0, 0.0], [2000.0, 4000.0]));
    plancraft_commands::room::detect_level(&mut p.levels[0], &[], "fr");
    assert_eq!(p.levels[0].rooms.len(), 2);
    // Le mur de droite retiré : la pièce de droite n'est plus fermée.
    p.levels[0].walls.remove(1);
    plancraft_commands::room::detect_level(&mut p.levels[0], &[], "fr");
    let scene = plan_scene(&p);
    let cats: Vec<&str> = scene
        .items
        .iter()
        .filter(|i| i.category.starts_with("room"))
        .map(|i| i.category.as_str())
        .collect();
    assert_eq!(cats, ["room", "room_not_closed"]);
    let Some(mut r) = open() else { return };
    let mut v = PlanView {
        viewport: [480, 380],
        grid: false,
        ..PlanView::default()
    };
    v.fit([-300.0, -300.0, 5300.0, 4300.0]);
    let img = r.render(&scene, &v, Some(id(2)));
    let path = format!(
        "{}/tests/references/s05-1-pieces.png",
        env!("CARGO_MANIFEST_DIR")
    );
    if std::env::var_os("PLANCRAFT_UPDATE_REFERENCES").is_some() {
        std::fs::write(&path, img.to_png()).unwrap();
        return;
    }
    let expected = Image::from_png(&std::fs::read(&path).expect("image de référence")).unwrap();
    let d = img.difference(&expected, 64);
    assert!(d <= 0.01, "{:.2} % des pixels diffèrent", d * 100.0);
}

/// Plafond rampant (S04.4/REQ-08) : ligne de 1,80 m tracée à y = 2000 dans des combles de 5 × 4 m.
#[test]
fn s04_4_ligne_de_seuil() {
    let mut p = Project::new(
        id(1),
        id(2),
        "Combles",
        "FR",
        None,
        Timestamp("2026-12-09T00:00:00Z".into()),
    );
    let pts = [
        [-100.0, -100.0],
        [5100.0, -100.0],
        [5100.0, 4100.0],
        [-100.0, 4100.0],
    ];
    for i in 0..4 {
        p.levels[0]
            .walls
            .push(wall(100 + i as u128, pts[i], pts[(i + 1) % 4]));
    }
    plancraft_commands::room::detect_level(&mut p.levels[0], &[], "fr");
    p.levels[0].rooms[0].ceiling = Some(plancraft_model::Ceiling {
        planes: vec![plancraft_model::CeilingPlane {
            low_line: [[0.0, 0.0], [5000.0, 0.0]],
            low_height: 1000.0,
            slope_deg: (1600.0f64 / 4000.0).atan().to_degrees(),
        }],
        max_height: None,
    });
    let scene = plan_scene(&p);
    let lines: Vec<&[[f64; 2]]> = scene
        .items
        .iter()
        .filter(|i| i.category == "height_threshold")
        .map(|i| i.shape.points())
        .collect();
    assert_eq!(lines.len(), 1, "{lines:?}");
    let mut xs: Vec<f64> = lines[0].iter().map(|q| q[0]).collect();
    xs.sort_by(f64::total_cmp);
    assert!(lines[0].iter().all(|q| (q[1] - 2000.0).abs() < 1e-6));
    assert!((xs[0] - 0.0).abs() < 1e-6 && (xs[1] - 5000.0).abs() < 1e-6);
    let Some(mut r) = open() else { return };
    let mut v = PlanView {
        viewport: [480, 380],
        grid: false,
        ..PlanView::default()
    };
    v.fit([-300.0, -300.0, 5300.0, 4300.0]);
    let img = r.render(&scene, &v, Some(id(2)));
    let path = format!(
        "{}/tests/references/s04-4-seuil.png",
        env!("CARGO_MANIFEST_DIR")
    );
    if std::env::var_os("PLANCRAFT_UPDATE_REFERENCES").is_some() {
        std::fs::write(&path, img.to_png()).unwrap();
        return;
    }
    let expected = Image::from_png(&std::fs::read(&path).expect("image de référence")).unwrap();
    let d = img.difference(&expected, 64);
    assert!(d <= 0.01, "{:.2} % des pixels diffèrent", d * 100.0);
}

/// Trémie d'escalier (S04.2/REQ-04, REQ-05) : contour, croix et garde-corps sur le R+1 ; contour
/// en trait interrompu sur le RDC.
#[test]
fn s04_2_tremies() {
    let mut p = Project::new(
        id(1),
        id(2),
        "Maison",
        "FR",
        None,
        Timestamp("2026-12-09T00:00:00Z".into()),
    );
    let pts = [
        [-100.0, -100.0],
        [5100.0, -100.0],
        [5100.0, 4100.0],
        [-100.0, 4100.0],
    ];
    for i in 0..4 {
        p.levels[0]
            .walls
            .push(wall(100 + i as u128, pts[i], pts[(i + 1) % 4]));
    }
    let mut up = p.levels[0].clone();
    up.id = id(3);
    up.name = "R+1".into();
    up.elevation = p.levels[0].top();
    for (k, w) in up.walls.iter_mut().enumerate() {
        w.id = id(200 + k as u128);
    }
    up.slab_openings.push(plancraft_model::SlabOpening {
        id: id(9),
        polygon: vec![
            [500.0, 500.0],
            [1500.0, 500.0],
            [1500.0, 3500.0],
            [500.0, 3500.0],
        ],
        usage: plancraft_model::SlabOpeningUsage::Stairs,
        guard: Some(plancraft_model::Guard {
            sides: vec![1, 2],
            height: 1000.0,
        }),
    });
    p.levels.push(up);
    let scene = plan_scene(&p);
    let count = |level: u128, cat: &str| {
        scene
            .items
            .iter()
            .filter(|i| i.object_id == id(9) && i.level_id == id(level) && i.category == cat)
            .count()
    };
    // Contour et deux diagonales, deux côtés de garde-corps, rien en pointillé sur son niveau.
    assert_eq!(count(3, "slab_opening"), 3);
    assert_eq!(count(3, "guardrail"), 2);
    assert_eq!(count(3, "hidden"), 0);
    // Au RDC : le seul contour, en trait interrompu.
    assert_eq!(count(2, "hidden"), 1);
    assert_eq!(count(2, "slab_opening"), 0);
    let Some(mut r) = open() else { return };
    let mut v = PlanView {
        viewport: [480, 380],
        grid: false,
        ..PlanView::default()
    };
    v.fit([-300.0, -300.0, 5300.0, 4300.0]);
    for (level, name) in [(3, "s04-2-tremie-r1"), (2, "s04-2-tremie-rdc")] {
        let img = r.render(&scene, &v, Some(id(level)));
        let path = format!("{}/tests/references/{name}.png", env!("CARGO_MANIFEST_DIR"));
        if std::env::var_os("PLANCRAFT_UPDATE_REFERENCES").is_some() {
            std::fs::write(&path, img.to_png()).unwrap();
            continue;
        }
        let expected = Image::from_png(&std::fs::read(&path).expect("image de référence")).unwrap();
        let d = img.difference(&expected, 64);
        assert!(
            d <= 0.01,
            "{name} : {:.2} % des pixels diffèrent",
            d * 100.0
        );
    }
}

/// Escalier quart tournant (S04.3/REQ-11) : emprise, marches, ligne de foulée, flèche, ligne de
/// coupe.
#[test]
fn s04_3_escalier() {
    let mut p = Project::new(
        id(1),
        id(2),
        "Maison",
        "FR",
        None,
        Timestamp("2026-12-09T00:00:00Z".into()),
    );
    let pts = [
        [-100.0, -100.0],
        [5100.0, -100.0],
        [5100.0, 4100.0],
        [-100.0, 4100.0],
    ];
    for i in 0..4 {
        p.levels[0]
            .walls
            .push(wall(100 + i as u128, pts[i], pts[(i + 1) % 4]));
    }
    let mut up = p.levels[0].clone();
    up.id = id(3);
    up.elevation = p.levels[0].top();
    for (k, w) in up.walls.iter_mut().enumerate() {
        w.id = id(200 + k as u128);
    }
    p.levels.push(up);
    p.levels[0].stairs.push(plancraft_model::Stair {
        id: id(9),
        to_level_id: id(3),
        shape: plancraft_model::StairShape::QuarterLeft,
        origin: [1000.0, 600.0],
        direction_deg: 0.0,
        width: 900.0,
        risers: None,
        going: Some(250.0),
        stringer: 0.0,
        max_run: None,
    });
    let scene = plan_scene(&p);
    let stair: Vec<_> = scene
        .items
        .iter()
        .filter(|i| i.object_id == id(9) && i.level_id == id(2))
        .collect();
    // 16 hauteurs (2700 / 175 arrondi à 15, 180 mm) : emprise, 15 nez, coupe, foulée, flèche.
    let hidden = stair.iter().filter(|i| i.category == "hidden").count();
    assert!(hidden > 0 && hidden < 15, "{hidden}");
    assert!(stair.len() >= 18, "{}", stair.len());
    let Some(mut r) = open() else { return };
    let mut v = PlanView {
        viewport: [480, 380],
        grid: false,
        ..PlanView::default()
    };
    v.fit([-300.0, -300.0, 5300.0, 4300.0]);
    let img = r.render(&scene, &v, Some(id(2)));
    let path = format!(
        "{}/tests/references/s04-3-escalier.png",
        env!("CARGO_MANIFEST_DIR")
    );
    if std::env::var_os("PLANCRAFT_UPDATE_REFERENCES").is_some() {
        std::fs::write(&path, img.to_png()).unwrap();
        return;
    }
    let expected = Image::from_png(&std::fs::read(&path).expect("image de référence")).unwrap();
    let d = img.difference(&expected, 64);
    assert!(d <= 0.01, "{:.2} % des pixels diffèrent", d * 100.0);
}

/// Niveau fantôme (S01.8) : RDC 5 × 4 m avec un refend ; R+1 plus petit, décalé. Le RDC se
/// dessine en traits grisés sur le R+1 (REQ-01, REQ-03), ne se sélectionne pas (REQ-04), sert
/// d'accrochage (REQ-05) et disparaît sans fantôme (REQ-06).
#[test]
fn s01_8_niveau_fantome() {
    let mut p = project();
    let mut up = p.levels[0].clone();
    up.id = id(3);
    up.elevation = p.levels[0].top();
    up.slabs.clear();
    up.rooms.clear();
    let pts = [
        [1000.0, 1000.0],
        [4000.0, 1000.0],
        [4000.0, 3500.0],
        [1000.0, 3500.0],
    ];
    up.walls = (0..4)
        .map(|i| wall(300 + i as u128, pts[i], pts[(i + 1) % 4]))
        .collect();
    p.levels.push(up);
    let scene = plan_scene(&p);
    // REQ-05 : un clic près d'un angle du RDC s'accroche à cet angle.
    let mut tool = plancraft_render::tools::WallTool::new(
        "doc",
        id(3),
        plancraft_model::LengthUnit::Millimeter,
    );
    tool.snap_targets = plancraft_render::tools::wall_snap_targets(&p, id(2));
    tool.snap_tolerance = 50.0;
    tool.handle(plancraft_render::tools::ToolEvent::Click([-80.0, -120.0]));
    let corner = tool.points()[0];
    assert!(
        plancraft_render::tools::wall_snap_targets(&p, id(2))
            .contains(&plancraft_render::tools::SnapTarget::Point(corner)),
        "{corner:?}"
    );
    assert!(
        corner[0] < 0.0 && corner[1] < 0.0,
        "angle extérieur : {corner:?}"
    );
    // Près d'une face, sans angle proche : projeté sur la face.
    tool.handle(plancraft_render::tools::ToolEvent::Click([2000.0, 4130.0]));
    assert!(
        (tool.points()[1][1] - 4100.0).abs() < 1e-6,
        "{:?}",
        tool.points()[1]
    );
    let Some(mut r) = open() else { return };
    let mut v = PlanView {
        viewport: [480, 380],
        grid: false,
        ..PlanView::default()
    };
    v.fit([-300.0, -300.0, 5300.0, 4300.0]);
    let ghost_px = |img: &plancraft_render::Image| {
        let g = plancraft_commands::view::GHOST;
        (0..img.height)
            .flat_map(|y| (0..img.width).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                let q = img.pixel(x, y);
                (0..3).all(|c| q[c].abs_diff(g[c]) < 40) && q[2] > q[0] + 30
            })
            .count()
    };
    let without = r.render(&scene, &v, Some(id(3)));
    assert_eq!(ghost_px(&without), 0, "REQ-06 : pas de fantôme");
    let img = r.render_with_ghost(&scene, &v, Some(id(3)), Some(id(2)));
    assert!(ghost_px(&img) > 200, "REQ-03 : {}", ghost_px(&img));
    // REQ-04 : le refend du RDC (x = 2500, hors des murs du R+1) n'est pas sélectionnable.
    let s = v.to_screen([2500.0, 600.0]);
    assert!(r.pick(&scene, &v, Some(id(3)), s).is_none());
    let path = format!(
        "{}/tests/references/s01-8-fantome.png",
        env!("CARGO_MANIFEST_DIR")
    );
    if std::env::var_os("PLANCRAFT_UPDATE_REFERENCES").is_some() {
        std::fs::write(&path, img.to_png()).unwrap();
        return;
    }
    let expected = Image::from_png(&std::fs::read(&path).expect("image de référence")).unwrap();
    let d = img.difference(&expected, 64);
    assert!(d <= 0.01, "{:.2} % des pixels diffèrent", d * 100.0);
}
