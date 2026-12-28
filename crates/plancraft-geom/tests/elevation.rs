//! S06.3 : élévations calculées (projection, arêtes cachées, profondeur, niveaux).

use plancraft_geom::elevation::{self, LineKind};
use plancraft_model::{
    Elevation, ElevationKind, Layer, LayerFunction, Opening, OpeningKind, Project, ProjectId, Wall,
    WallAlignment, WallSide, WallType,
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
        shape: None,
        niches: Vec::new(),
        contact: Default::default(),
        photos: Vec::new(),
    }
}

fn window(n: u128, offset: f64, width: f64, height: f64, sill: f64) -> Opening {
    Opening {
        id: id(n),
        kind: OpeningKind::Single,
        offset,
        width,
        height,
        hinge_side: Default::default(),
        opens_to: WallSide::Left,
        frame: 0.0,
        sill,
        shutter: None,
        setting: None,
        arch: None,
        lintel: None,
    }
}

fn project(walls: Vec<Wall>) -> Project {
    let mut p = Project::new(
        id(1),
        id(2),
        "Essai",
        "FR",
        None,
        plancraft_model::Timestamp("2026-12-10T00:00:00Z".into()),
    );
    p.levels[0].walls = walls;
    p
}

/// Rectangle 10 × 8 m, tracé dans le sens trigonométrique (intérieur à gauche).
fn rectangle() -> Vec<Wall> {
    vec![
        wall(10, [0.0, 0.0], [10000.0, 0.0]),
        wall(11, [10000.0, 0.0], [10000.0, 8000.0]),
        wall(12, [10000.0, 8000.0], [0.0, 8000.0]),
        wall(13, [0.0, 8000.0], [0.0, 0.0]),
    ]
}

fn facade(az: f64, depth: Option<f64>) -> Elevation {
    Elevation {
        id: id(100),
        name: "Façade".into(),
        kind: ElevationKind::Facade,
        azimuth: Some(az),
        wall_id: None,
        side: None,
        room_id: None,
        depth,
        scale: 50,
    }
}

fn lines_of(d: &elevation::Drawing, object: u128) -> usize {
    d.lines
        .iter()
        .filter(|l| l.object_id == Some(id(object)))
        .count()
}

#[test]
fn facade_sud_fenetre_vue_et_largeur() {
    let mut walls = rectangle();
    walls[0]
        .openings
        .push(window(20, 2000.0, 1200.0, 1250.0, 950.0));
    let p = project(walls);
    let d = elevation::drawing(&p, &facade(180.0, None), "fr").unwrap();
    // Largeur hors tout : 10 m + deux demi-épaisseurs.
    let walls_only: Vec<_> = d
        .lines
        .iter()
        .filter(|l| l.kind == LineKind::Visible)
        .collect();
    let umax = walls_only
        .iter()
        .map(|l| l.a[0].max(l.b[0]))
        .fold(0.0, f64::max);
    let umin = walls_only
        .iter()
        .map(|l| l.a[0].min(l.b[0]))
        .fold(f64::INFINITY, f64::min);
    assert!((umax - umin - 10200.0).abs() < 1e-6, "{umin} {umax}");
    assert!(lines_of(&d, 20) >= 8, "{:#?}", d.lines);
    // Fenêtre : de 950 à 2200 de haut.
    let zs: Vec<f64> = d
        .lines
        .iter()
        .filter(|l| l.object_id == Some(id(20)))
        .flat_map(|l| [l.a[1], l.b[1]])
        .collect();
    assert!(zs.iter().any(|z| (z - 950.0).abs() < 1e-6));
    assert!(zs.iter().any(|z| (z - 2200.0).abs() < 1e-6));
    // Vue depuis le sud, la gauche de l'observateur est à l'ouest : la fenêtre (x 2000 à 3200)
    // commence à 2000 + 100 du bord gauche.
    let us: Vec<f64> = d
        .lines
        .iter()
        .filter(|l| l.object_id == Some(id(20)))
        .flat_map(|l| [l.a[0], l.b[0]])
        .collect();
    let u0 = us.iter().cloned().fold(f64::INFINITY, f64::min);
    assert!((u0 - (umin + 2100.0)).abs() < 1e-6, "{u0}");
}

#[test]
fn facade_nord_fenetre_sud_cachee() {
    let mut walls = rectangle();
    walls[0]
        .openings
        .push(window(20, 2000.0, 1200.0, 1250.0, 950.0));
    let p = project(walls);
    let d = elevation::drawing(&p, &facade(0.0, None), "fr").unwrap();
    assert_eq!(lines_of(&d, 20), 0);
    // Le mur sud, derrière, n'a aucun trait visible.
    assert_eq!(lines_of(&d, 10), 0, "{:#?}", d.lines);
    assert!(lines_of(&d, 12) > 0);
}

#[test]
fn profondeur_retire_le_decrochement() {
    // L : la partie est est en retrait de 3 m au sud.
    let walls = vec![
        wall(10, [0.0, 0.0], [5000.0, 0.0]),
        wall(11, [5000.0, 0.0], [5000.0, 3000.0]),
        wall(12, [5000.0, 3000.0], [10000.0, 3000.0]),
        wall(13, [10000.0, 3000.0], [10000.0, 8000.0]),
        wall(14, [10000.0, 8000.0], [0.0, 8000.0]),
        wall(15, [0.0, 8000.0], [0.0, 0.0]),
    ];
    let p = project(walls);
    let all = elevation::drawing(&p, &facade(180.0, None), "fr").unwrap();
    assert!(lines_of(&all, 12) > 0);
    let near = elevation::drawing(&p, &facade(180.0, Some(1000.0)), "fr").unwrap();
    assert_eq!(lines_of(&near, 12), 0);
    assert!(lines_of(&near, 10) > 0);
}

#[test]
fn traits_de_niveau_et_altitudes() {
    let mut p = project(rectangle());
    let mut r1 = p.levels[0].clone();
    r1.id = id(3);
    r1.name = "R+1".into();
    r1.elevation = 2700.0;
    for (k, w) in r1.walls.iter_mut().enumerate() {
        w.id = id(30 + k as u128);
    }
    p.levels.push(r1);
    let d = elevation::drawing(&p, &facade(180.0, None), "fr").unwrap();
    let texts: Vec<&str> = d.texts.iter().map(|t| t.text.as_str()).collect();
    assert_eq!(texts, ["±0,00", "+2,70"]);
    assert_eq!(
        d.lines.iter().filter(|l| l.kind == LineKind::Level).count(),
        2
    );
    assert_eq!(elevation::altitude(-2500.0, "en"), "-2.50");
}

#[test]
fn interieure_mur_sud_depuis_la_piece() {
    let mut walls = rectangle();
    walls[0]
        .openings
        .push(window(20, 2000.0, 1200.0, 1250.0, 950.0));
    let p = project(walls);
    let e = Elevation {
        id: id(101),
        name: "Mur sud".into(),
        kind: ElevationKind::Interior,
        azimuth: None,
        wall_id: Some(id(10)),
        side: Some(WallSide::Left),
        room_id: None,
        depth: None,
        scale: 50,
    };
    let d = elevation::drawing(&p, &e, "fr").unwrap();
    assert!(lines_of(&d, 20) >= 8);
    // Sol et plafond coupés, sur toute la largeur du mur.
    let cuts: Vec<_> = d.lines.iter().filter(|l| l.kind == LineKind::Cut).collect();
    assert!(cuts.len() >= 4, "{cuts:#?}");
    assert!(
        (d.bbox[2] - d.bbox[0] - 10000.0).abs() < 1e-6,
        "{:?}",
        d.bbox
    );
    // Le mur nord, derrière l'observateur, n'est pas dessiné.
    assert_eq!(lines_of(&d, 12), 0);
}

#[test]
fn papier_et_axes() {
    assert_eq!(elevation::paper_mm(4000.0, 50), 80.0);
    let p = project(rectangle());
    assert_eq!(elevation::main_axes(&p), [0.0, 90.0, 180.0, 270.0]);
    let mut q = project(
        rectangle()
            .into_iter()
            .map(|mut w| {
                // Rotation de 30° autour de l'origine.
                let r = |pt: Point| {
                    let (s, c) = 30f64.to_radians().sin_cos();
                    [c * pt[0] - s * pt[1], s * pt[0] + c * pt[1]]
                };
                w.start = r(w.start);
                w.end = r(w.end);
                w
            })
            .collect(),
    );
    q.name = "Tourné".into();
    let axes = elevation::main_axes(&q);
    // Murs tournés de 30° dans le sens trigonométrique : façades à -30°, 60°, 150°, 240°.
    let expect = [330.0, 60.0, 150.0, 240.0];
    for (a, e) in axes.iter().zip(expect) {
        assert!(((a - e + 540.0) % 360.0 - 180.0).abs() < 1e-6, "{axes:?}");
    }
}

/// Traits verticaux de la façade nord à l'abscisse x du plan : `[bas, haut]`, triés.
fn north_verticals(p: &Project, x: f64) -> Vec<[f64; 2]> {
    let d = elevation::drawing(p, &facade(0.0, None), "fr").unwrap();
    let right = d.lines.iter().filter(|l| l.kind == LineKind::Visible);
    let u1 = right
        .clone()
        .flat_map(|l| [l.a[0], l.b[0]])
        .fold(f64::NEG_INFINITY, f64::max);
    // Vu du nord : x décroît vers la droite, le bord droit est la face extérieure ouest.
    let u = u1 - 100.0 - x;
    let mut out: Vec<[f64; 2]> = right
        .filter(|l| (l.a[0] - u).abs() < 1.0 && (l.b[0] - u).abs() < 1.0)
        .map(|l| [l.a[1].min(l.b[1]), l.a[1].max(l.b[1])])
        // Traits horizontaux vus en bout.
        .filter(|z| z[1] - z[0] > 1.0)
        .collect();
    out.sort_by(|a, b| a[0].total_cmp(&b[0]));
    out
}

/// Pièce de 8 × 5 m, mur nord en trois morceaux alignés (#534).
fn split_north() -> Vec<Wall> {
    vec![
        wall(10, [0.0, 0.0], [8000.0, 0.0]),
        wall(11, [8000.0, 0.0], [8000.0, 5000.0]),
        wall(12, [8000.0, 5000.0], [5000.0, 5000.0]),
        wall(13, [5000.0, 5000.0], [3000.0, 5000.0]),
        wall(14, [3000.0, 5000.0], [0.0, 5000.0]),
        wall(15, [0.0, 5000.0], [0.0, 0.0]),
    ]
}

#[test]
fn murs_alignes_sans_trait_a_la_jonction() {
    let p = project(split_north());
    assert!(north_verticals(&p, 5000.0).is_empty());
    assert!(north_verticals(&p, 3000.0).is_empty());
    // Les bords de la façade restent.
    assert_eq!(north_verticals(&p, -100.0), [[0.0, 2500.0]]);
    assert_eq!(north_verticals(&p, 8100.0), [[0.0, 2500.0]]);
}

#[test]
fn trait_garde_si_la_hauteur_le_plan_ou_le_materiau_change() {
    // Plus bas : seul le décroché se dessine.
    let mut p = project(split_north());
    p.levels[0].walls[3].height = 2000.0;
    assert_eq!(north_verticals(&p, 5000.0), [[2000.0, 2500.0]]);
    // Plus épais : la face n'est plus dans le même plan.
    let mut p = project(split_north());
    p.levels[0].walls[3].thickness = 300.0;
    assert_eq!(north_verticals(&p, 5000.0), [[0.0, 2500.0]]);
    // Autre matériau dans le même plan.
    let mut p = project(split_north());
    let ty = WallType {
        id: id(50),
        name: "Pierre".into(),
        name_key: None,
        layers: vec![Layer {
            material_id: "stone".into(),
            thickness: 200.0,
            function: LayerFunction::Structure,
            load_bearing: true,
        }],
    };
    p.wall_types.push(ty);
    p.levels[0].walls[3].walltype_id = Some(id(50));
    assert_eq!(north_verticals(&p, 5000.0), [[0.0, 2500.0]]);
    assert_eq!(north_verticals(&p, 3000.0), [[0.0, 2500.0]]);
    // Finition posée sur la face extérieure d'un seul mur ; la même partout l'efface.
    let mut p = project(split_north());
    let paint = |p: &mut Project, n: u128| {
        p.finishes
            .faces
            .insert(id(n), [("right".to_owned(), "brick".to_owned())].into());
    };
    paint(&mut p, 13);
    assert_eq!(north_verticals(&p, 5000.0), [[0.0, 2500.0]]);
    paint(&mut p, 12);
    assert!(north_verticals(&p, 5000.0).is_empty());
    assert_eq!(north_verticals(&p, 3000.0), [[0.0, 2500.0]]);
}
