//! S15.15 : toit à une pente et toit d'annexe posé contre la maison.

use plancraft_geom::roof::{compute, Gable, RoofGeometry};
use plancraft_geom::roof_skeleton::ArcKind;
use plancraft_geom::rooms::room_regions;
use plancraft_model::{
    Project, ProjectId, Roof, RoofFall, RoofShape, Room, RoomState, Wall, WallAlignment,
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
        contact: Default::default(),
        photos: Default::default(),
    }
}

/// Murs `lines` et leurs pièces, tournés de `deg` autour de l'origine.
fn project(lines: &[(Point, Point)], deg: f64) -> Project {
    let (s, c) = deg.to_radians().sin_cos();
    let turn =
        |q: Point| [q[0] * c - q[1] * s, q[0] * s + q[1] * c].map(plancraft_geom::transform::round);
    let mut p = Project::new(
        id(1),
        id(2),
        "Essai",
        "FR",
        None,
        plancraft_model::Timestamp("2026-12-18T00:00:00Z".into()),
    );
    let walls = lines.iter().enumerate();
    p.levels[0].walls = walls
        .map(|(k, (a, b))| wall(10 + k as u128, turn(*a), turn(*b)))
        .collect();
    let regions = room_regions(&p.levels[0].walls, &p.wall_types);
    p.levels[0].rooms = (regions.into_iter().enumerate())
        .map(|(k, polygon)| Room {
            id: id(50 + k as u128),
            name: format!("Pièce {k}"),
            usage: None,
            color: None,
            polygon,
            state: RoomState::Closed,
            ceiling: None,
            label_point: None,
            lot_id: None,
        })
        .collect();
    p
}

/// Maison `[0, 10 000] × [0, 8 000]` (faces extérieures) et annexe à l'est, de `y0` à `y1`, longue
/// de 4 m.
fn house(y0: f64, y1: f64) -> Vec<(Point, Point)> {
    vec![
        ([100.0, 100.0], [9900.0, 100.0]),
        ([9900.0, 100.0], [9900.0, 7900.0]),
        ([9900.0, 7900.0], [100.0, 7900.0]),
        ([100.0, 7900.0], [100.0, 100.0]),
        ([9900.0, y0 + 100.0], [13900.0, y0 + 100.0]),
        ([13900.0, y0 + 100.0], [13900.0, y1 - 100.0]),
        ([13900.0, y1 - 100.0], [9900.0, y1 - 100.0]),
    ]
}

fn roof(shape: RoofShape, rooms: &[u128]) -> Roof {
    Roof {
        id: id(99),
        shape,
        pitch_deg: 10.0,
        ridge_direction_deg: None,
        eave_overhang: 300.0,
        verge_overhang: 200.0,
        thickness: 200.0,
        base_height: None,
        edges: Vec::new(),
        dormers: Vec::new(),
        windows: Vec::new(),
        walls: Vec::new(),
        place: None,
        rooms: rooms.iter().map(|n| id(*n)).collect(),
        fall: RoofFall::Outward,
        framing: None,
    }
}

fn of(p: &Project, r: &Roof) -> RoofGeometry {
    let g = compute(p, &p.levels[0], r).unwrap();
    assert!(!g.simplified && !g.open);
    // Les morceaux couvrent le contour élargi, sans trou ni recouvrement.
    let area = |r: &[Point]| plancraft_geom::signed_area(r);
    let parts: f64 = g.surface.iter().map(|f| area(&f.plan())).sum();
    let whole = area(&g.eave_outline());
    assert!((parts - whole).abs() < 1e-5 * whole, "{parts} sur {whole}");
    g
}

/// Longueur en plan des lignes d'une nature.
fn length(g: &RoofGeometry, kind: ArcKind) -> f64 {
    let lines = g.lines.iter().filter(|l| l.kind == kind);
    lines
        .map(|l| (l.b[0] - l.a[0]).hypot(l.b[1] - l.a[1]))
        .sum()
}

fn bounds(points: &[Point]) -> [f64; 4] {
    let v = |k: usize| points.iter().map(move |q| q[k]);
    let min = |k| v(k).fold(f64::INFINITY, f64::min);
    let max = |k| v(k).fold(f64::NEG_INFINITY, f64::max);
    [min(0), min(1), max(0), max(1)].map(|x| (x * 10.0).round() / 10.0)
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 0.1, "{a} au lieu de {b}");
}

/// Sous-face au point donné, au-dessus du plancher.
fn under(g: &RoofGeometry, q: Point) -> f64 {
    g.underside_at(q).unwrap()
}

/// Rectangle seul : un pan, haut sur un long côté, 8 m × tan 10° de dénivelé.
#[test]
fn une_pente_sur_un_rectangle() {
    let p = project(&house(0.0, 6000.0)[..4], 0.0);
    let g = of(&p, &roof(RoofShape::Shed, &[]));
    assert_eq!(g.pans.len(), 1);
    assert_eq!(g.pans[0].slope_deg, 10.0);
    let (low, high) = ([5000.0, 7999.0], [5000.0, 1.0]);
    let rise = under(&g, high) - under(&g, low);
    near(rise, 7998.0 * 10f64.to_radians().tan());
    // Le bas du toit est posé sur les murs, à leur face extérieure.
    near(under(&g, [5000.0, 8000.0]), 2500.0);
    near(length(&g, ArcKind::Eave), 10_400.0);
    near(length(&g, ArcKind::Rake), 10_400.0 + 2.0 * 8500.0);
    assert_eq!(g.ridge[0][1].round(), -200.0);
    // Trois murs montent jusqu'au toit ; celui du bas ne bouge pas.
    assert_eq!(g.gables.len(), 3);
}

/// Garage accolé : le toit s'arrête au mur de la maison, sans débord, et descend vers l'extérieur.
#[test]
fn annexe_vers_l_exterieur() {
    let p = project(&house(1000.0, 7000.0), 0.0);
    let g = of(&p, &roof(RoofShape::Shed, &[51]));
    let ring: Vec<Point> = g.outline.iter().map(|e| e.a).collect();
    assert_eq!(bounds(&ring), [10_000.0, 1000.0, 14_000.0, 7000.0]);
    assert_eq!(
        bounds(&g.eave_outline()),
        [10_000.0, 800.0, 14_300.0, 7200.0]
    );
    let against: Vec<bool> = g.outline.iter().map(|e| e.against).collect();
    assert_eq!(against, [false, false, false, true]);
    near(under(&g, [14_000.0, 4000.0]), 2500.0);
    near(
        under(&g, [10_000.0, 4000.0]),
        2500.0 + 4000.0 * 10f64.to_radians().tan(),
    );
    near(length(&g, ArcKind::Abutment), 6400.0);
    near(length(&g, ArcKind::AbutmentEave), 0.0);
    near(length(&g, ArcKind::Eave), 6400.0);
    // Le mur commun n'est pas prolongé par le toit du garage.
    let mut raised: Vec<ProjectId> = g.gables.iter().map(|x| x.wall_id).collect();
    raised.sort();
    assert_eq!(raised, [id(14), id(16)]);
}

/// Pente inversée : la façade monte, l'eau arrive contre la maison, dans un chéneau.
#[test]
fn annexe_vers_la_maison() {
    let p = project(&house(1000.0, 7000.0), 0.0);
    let r = Roof {
        fall: RoofFall::Inward,
        ..roof(RoofShape::Shed, &[51])
    };
    let g = of(&p, &r);
    near(under(&g, [10_000.0, 4000.0]), 2500.0);
    near(
        under(&g, [14_000.0, 4000.0]),
        2500.0 + 4000.0 * 10f64.to_radians().tan(),
    );
    near(length(&g, ArcKind::AbutmentEave), 6400.0);
    near(length(&g, ArcKind::Abutment), 0.0);
    near(length(&g, ArcKind::Eave), 0.0);
    // Le mur de devant est prolongé jusqu'au toit.
    let front = g.gables.iter().find(|x| x.wall_id == id(15)).unwrap();
    let top = front.outline.iter().map(|q| q[1]).fold(0.0, f64::max);
    near(top, 2500.0 + 3900.0 * 10f64.to_radians().tan());
}

/// Pente inversée : les murs prolongés se rejoignent à l'angle, sans vide ni recouvrement, et leur
/// dessus suit le toit dans toute leur épaisseur.
#[test]
fn murs_prolonges_joints_a_l_angle() {
    for deg in [0.0, 30.0] {
        let p = project(&house(1000.0, 7000.0), deg);
        let r = Roof {
            fall: RoofFall::Inward,
            ..roof(RoofShape::Shed, &[51])
        };
        let g = of(&p, &r);
        assert_eq!(g.gables.len(), 3);
        let tan = 10f64.to_radians().tan();
        let mut area = 0.0;
        for x in &g.gables {
            area += plancraft_geom::signed_area(&x.body());
            for q in x.faces().into_iter().flatten().filter(|q| q[2] > 2501.0) {
                // Le dessous du toit, à l'aplomb du même point.
                assert!((q[2] - under(&g, [q[0], q[1]])).abs() < 0.1, "{q:?}");
            }
        }
        // Façade de 6 m et retours de 4 m, faces extérieures : chaque angle compté une fois.
        near(area / 200.0, 5800.0 + 2.0 * 3900.0);
        let top = |x: &Gable| {
            x.faces()
                .into_iter()
                .flatten()
                .fold(0.0, |m, q| q[2].max(m))
        };
        let highest = g.gables.iter().map(top).fold(0.0, f64::max);
        near(highest, 2500.0 + 4000.0 * tan);
    }
}

/// Deux pentes : faîtage perpendiculaire à la maison, pignon contre elle.
#[test]
fn annexe_a_deux_pentes() {
    let p = project(&house(1000.0, 7000.0), 0.0);
    let g = of(&p, &roof(RoofShape::Gable, &[51]));
    assert_eq!(g.pans.len(), 2);
    near(g.ridge[0][1], 4000.0);
    near(g.ridge[1][1], 4000.0);
    near(length(&g, ArcKind::Abutment), 6600.0);
    near(length(&g, ArcKind::AbutmentEave), 0.0);
    near(length(&g, ArcKind::Eave), 2.0 * 4200.0);
    // Quatre pans : pas de croupe contre la maison.
    let g = of(&p, &roof(RoofShape::Hip, &[51]));
    assert_eq!(g.pans.len(), 3);
    near(length(&g, ArcKind::AbutmentEave), 0.0);
}

/// Façade du garage dans l'alignement de celle de la maison, et garage plus profond qu'elle.
#[test]
fn annexe_alignee_ou_plus_profonde() {
    let p = project(&house(0.0, 6000.0), 0.0);
    let g = of(&p, &roof(RoofShape::Shed, &[51]));
    let ring: Vec<Point> = g.outline.iter().map(|e| e.a).collect();
    assert_eq!(bounds(&ring), [10_000.0, 0.0, 14_000.0, 6000.0]);
    let lines = [
        ([100.0, 100.0], [9900.0, 100.0]),
        ([9900.0, 100.0], [9900.0, 9900.0]),
        ([9900.0, 7900.0], [100.0, 7900.0]),
        ([100.0, 7900.0], [100.0, 100.0]),
        ([9900.0, 100.0], [13_900.0, 100.0]),
        ([13_900.0, 100.0], [13_900.0, 9900.0]),
        ([13_900.0, 9900.0], [9900.0, 9900.0]),
    ];
    let p = project(&lines, 0.0);
    for fall in [RoofFall::Outward, RoofFall::Inward] {
        let r = Roof {
            fall,
            ..roof(RoofShape::Shed, &[51])
        };
        let g = of(&p, &r);
        assert_eq!(g.outline.len(), 6, "retour du mur au bout de la maison");
        assert_eq!(g.pans.len(), 1);
        let ring: Vec<Point> = g.outline.iter().map(|e| e.a).collect();
        assert_eq!(bounds(&ring), [9800.0, 0.0, 14_000.0, 10_000.0]);
        let along = length(&g, ArcKind::Abutment) + length(&g, ArcKind::AbutmentEave);
        // 8 m contre la façade, le retour de 200 et le débord de rive des deux bouts.
        near(
            along,
            8000.0
                + 200.0
                + 200.0
                + if fall == RoofFall::Outward {
                    200.0
                } else {
                    300.0
                },
        );
        let lowest = ring
            .iter()
            .map(|q| under(&g, *q))
            .fold(f64::INFINITY, f64::min);
        near(lowest, 2500.0);
    }
}

/// Le même garage, tourné degré par degré : mêmes longueurs, même hauteur.
#[test]
fn annexe_tournee() {
    let straight = project(&house(1000.0, 7000.0), 0.0);
    for (turned, shape, fall) in (0..720).flat_map(|k| {
        let turned = project(
            &house(1000.0, 7000.0),
            k as f64 / 2.0 + 0.3 * (k % 3) as f64,
        );
        assert_eq!(turned.levels[0].rooms.len(), 2);
        [
            (RoofShape::Shed, RoofFall::Outward),
            (RoofShape::Shed, RoofFall::Inward),
            (RoofShape::Gable, RoofFall::Outward),
        ]
        .map(|(s, f)| (turned.clone(), s, f))
    }) {
        let annex = |p: &Project| {
            let garage = p.levels[0].rooms.iter().min_by(|a, b| {
                let area = |r: &Room| plancraft_geom::rooms::region_area(&r.polygon);
                area(a).total_cmp(&area(b))
            });
            Roof {
                fall,
                rooms: vec![garage.unwrap().id],
                ..roof(shape, &[])
            }
        };
        let (a, b) = (
            of(&straight, &annex(&straight)),
            of(&turned, &annex(&turned)),
        );
        for kind in [
            ArcKind::Eave,
            ArcKind::Rake,
            ArcKind::Abutment,
            ArcKind::AbutmentEave,
            ArcKind::Ridge,
        ] {
            near(length(&a, kind), length(&b, kind));
        }
        near(a.ridge[0][2], b.ridge[0][2]);
        assert_eq!(a.outline.len(), b.outline.len());
    }
}

/// Deux pièces voisines font un seul toit ; deux pièces séparées n'en font aucun.
#[test]
fn plusieurs_pieces() {
    let mut lines = house(1000.0, 7000.0);
    lines.push(([9900.0, 4000.0], [13_900.0, 4000.0]));
    let p = project(&lines, 0.0);
    assert_eq!(p.levels[0].rooms.len(), 3);
    let g = of(&p, &roof(RoofShape::Shed, &[51, 52]));
    let ring: Vec<Point> = g.outline.iter().map(|e| e.a).collect();
    assert_eq!(g.outline.len(), 4);
    assert_eq!(bounds(&ring), [10_000.0, 1000.0, 14_000.0, 7000.0]);
    // Une seule des deux : elle s'arrête au mur qui les sépare, et la pente descend du
    // plus long côté accolé.
    let g = of(&p, &roof(RoofShape::Shed, &[51]));
    assert_eq!(g.outline.iter().filter(|e| e.against).count(), 2);
    near(g.ridge[0][1], g.ridge[1][1]);
    near((g.ridge[0][0] - g.ridge[1][0]).abs(), 4200.0);
    let mut far = house(1000.0, 7000.0);
    far.extend([
        ([100.0, 1100.0], [-3900.0, 1100.0]),
        ([-3900.0, 1100.0], [-3900.0, 6900.0]),
        ([-3900.0, 6900.0], [100.0, 6900.0]),
    ]);
    let p = project(&far, 0.0);
    let r = roof(RoofShape::Shed, &[50, 52]);
    assert!(compute(&p, &p.levels[0], &r).is_err());
}

/// Annexe en L autour de l'angle de la maison : un seul plan, qui couvre tout.
#[test]
fn annexe_en_l() {
    let lines = [
        ([100.0, 100.0], [9900.0, 100.0]),
        ([9900.0, 100.0], [9900.0, 7900.0]),
        ([9900.0, 7900.0], [100.0, 7900.0]),
        ([100.0, 7900.0], [100.0, 100.0]),
        ([9900.0, 1100.0], [13_900.0, 1100.0]),
        ([13_900.0, 1100.0], [13_900.0, 11_900.0]),
        ([13_900.0, 11_900.0], [5900.0, 11_900.0]),
        ([5900.0, 11_900.0], [5900.0, 7900.0]),
    ];
    let p = project(&lines, 0.0);
    let g = of(&p, &roof(RoofShape::Shed, &[51]));
    assert_eq!((g.pans.len(), g.outline.len()), (1, 6));
    assert!(g.surface.len() >= 2);
    let ring: Vec<Point> = g.outline.iter().map(|e| e.a).collect();
    let lowest = ring
        .iter()
        .map(|q| under(&g, *q))
        .fold(f64::INFINITY, f64::min);
    near(lowest, 2500.0);
    near(
        length(&g, ArcKind::Abutment),
        7000.0 + 4200.0 + 200.0 + 200.0,
    );
}

/// Façades alignées, garage étroit ou coupé d'une cloison : même contour à tous les angles.
#[test]
fn autres_annexes_tournees() {
    let mut split = house(1000.0, 7000.0);
    split.push(([9900.0, 4000.0], [13_900.0, 4000.0]));
    for lines in [house(0.0, 6000.0), house(0.0, 8000.0), split] {
        // Pièces de l'annexe : celles dont le milieu est à l'est de la maison.
        let annex = |p: &Project, deg: f64| {
            let (s, c) = deg.to_radians().sin_cos();
            let east = |r: &&Room| {
                let ring = &r.polygon[0];
                let mean = |k: usize| ring.iter().map(|q| q[k]).sum::<f64>() / ring.len() as f64;
                mean(0) * c + mean(1) * s > 10_000.0
            };
            let rooms = p.levels[0].rooms.iter().filter(east).map(|r| r.id);
            Roof {
                rooms: rooms.collect(),
                ..roof(RoofShape::Shed, &[])
            }
        };
        let p = project(&lines, 0.0);
        let straight = of(&p, &annex(&p, 0.0));
        for k in 0..180 {
            let deg = k as f64 * 2.0 + 0.7 * (k % 4) as f64;
            let p = project(&lines, deg);
            let g = of(&p, &annex(&p, deg));
            assert_eq!(g.outline.len(), straight.outline.len(), "{deg}°");
            // Au millimètre : deux sommets confondus à cet écart n'en font qu'un.
            for kind in [ArcKind::Abutment, ArcKind::Eave] {
                let gap = length(&g, kind) - length(&straight, kind);
                assert!(gap.abs() < 2.0, "{deg}° : {gap} mm");
            }
        }
    }
}
