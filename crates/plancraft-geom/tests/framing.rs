//! S15.2 : charpente traditionnelle et fermettes (tableau « Vérification »).

use plancraft_geom::framing::{compute, default_section, MemberKind};
use plancraft_model::{
    Framing, FramingSections, FramingSystem, Project, ProjectId, Roof, RoofShape, RoofWindow,
    RoofWindowGrid, TimberSection, Wall, WallAlignment,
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

/// Maison 10 × 8 m (faces extérieures), toiture deux pans à 35° sans débord.
fn project() -> Project {
    let pts = [
        [100.0, 100.0],
        [9900.0, 100.0],
        [9900.0, 7900.0],
        [100.0, 7900.0],
    ];
    let mut p = Project::new(
        id(1),
        id(2),
        "Essai",
        "FR",
        None,
        plancraft_model::Timestamp("2026-12-18T00:00:00Z".into()),
    );
    p.levels[0].walls = (0..4)
        .map(|k| wall(10 + k as u128, pts[k], pts[(k + 1) % 4]))
        .collect();
    p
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

fn framing(system: FramingSystem) -> Framing {
    Framing {
        id: id(500),
        system,
        spacing: 600.0,
        purlin_span: None,
        sections: FramingSections::default(),
    }
}

fn members(r: &Roof, f: &Framing) -> plancraft_geom::framing::FramingGeometry {
    let p = project();
    let g = plancraft_geom::roof::compute(&p, &p.levels[0], r).unwrap();
    compute(&g, f)
}

fn count(m: &plancraft_geom::framing::FramingGeometry, k: MemberKind) -> usize {
    m.members.iter().filter(|x| x.kind == k).count()
}

/// REQ-01, REQ-02 : deux pans 10 × 8 m, chevrons à 600 : 18 par pan (10 000 / 600 + 1,
/// arrondi) ; deux sablières, une faîtière, une panne intermédiaire par pan (portée de 4 m
/// au-delà de 3 m) ; tous les chevrons sous la sous-face.
#[test]
fn req01_req02_traditionnelle() {
    let r = roof(RoofShape::Gable);
    let m = members(&r, &framing(FramingSystem::Traditional));
    assert!(!m.partial);
    assert_eq!(count(&m, MemberKind::Rafter), 36);
    assert_eq!(count(&m, MemberKind::WallPlate), 2);
    assert_eq!(count(&m, MemberKind::Ridge), 1);
    assert_eq!(count(&m, MemberKind::Purlin), 2);
    let tan = 35f64.to_radians().tan();
    let rafter_len = 4000.0 / 35f64.to_radians().cos();
    for x in m.members.iter().filter(|x| x.kind == MemberKind::Rafter) {
        assert!((x.length() - rafter_len).abs() < 1e-6, "{}", x.length());
        // Sous la sous-face à l'égout (2 500) et au faîtage (2 500 + 4 000 tan 35°).
        let top = x.a[2].max(x.b[2]);
        assert!(top < 2500.0 + 4000.0 * tan);
    }
    // Panne au milieu du rampant, sur toute la longueur.
    let pu = m
        .members
        .iter()
        .find(|x| x.kind == MemberKind::Purlin)
        .unwrap();
    assert!((pu.length() - 10_000.0).abs() < 1e-6);
    // Portée réglée à 1 500 : deux pannes par pan.
    let mut f = framing(FramingSystem::Traditional);
    f.purlin_span = Some(1500.0);
    assert_eq!(count(&members(&r, &f), MemberKind::Purlin), 4);
    // Croupes : quatre arêtiers.
    let m = members(&roof(RoofShape::Hip), &framing(FramingSystem::Traditional));
    assert_eq!(count(&m, MemberKind::Hip), 4);
    assert_eq!(count(&m, MemberKind::WallPlate), 4);
}

/// REQ-03 : fermettes en W à 600 : 18 fermettes, chacune deux arbalétriers, un entrait de 8 m et
/// quatre diagonales.
#[test]
fn req03_fermettes() {
    let m = members(&roof(RoofShape::Gable), &framing(FramingSystem::Trusses));
    assert!(!m.partial);
    assert_eq!(count(&m, MemberKind::BottomChord), 18);
    assert_eq!(count(&m, MemberKind::TopChord), 36);
    assert_eq!(count(&m, MemberKind::Web), 72);
    let bc = m
        .members
        .iter()
        .find(|x| x.kind == MemberKind::BottomChord)
        .unwrap();
    assert!((bc.length() - 8000.0).abs() < 1e-6);
    // Les diagonales relient l'entrait aux arbalétriers.
    for w in m.members.iter().filter(|x| x.kind == MemberKind::Web) {
        assert!((w.a[2] - bc.a[2]).abs() < 1e-6);
        assert!(w.b[2] > bc.a[2] + 100.0);
    }
}

/// REQ-04 : chevrons 63 × 175 saisis, autres pièces à leur section par défaut.
#[test]
fn req04_sections() {
    let mut f = framing(FramingSystem::Traditional);
    f.sections.rafter = Some(TimberSection {
        width: 63.0,
        height: 175.0,
    });
    f.sections.purlin = Some(TimberSection {
        width: 100.0,
        height: 250.0,
    });
    let m = members(&roof(RoofShape::Gable), &f);
    for x in &m.members {
        let want = match x.kind {
            MemberKind::Rafter => (63.0, 175.0),
            MemberKind::Purlin => (100.0, 250.0),
            k => (default_section(k).width, default_section(k).height),
        };
        assert_eq!((x.section.width, x.section.height), want, "{:?}", x.kind);
    }
}

/// REQ-05 (géométrie) : volume total = somme des pièces.
#[test]
fn req05_volume() {
    let m = members(
        &roof(RoofShape::Gable),
        &framing(FramingSystem::Traditional),
    );
    let total: f64 = m.members.iter().map(|x| x.volume()).sum();
    let rafter = m
        .members
        .iter()
        .find(|x| x.kind == MemberKind::Rafter)
        .unwrap();
    assert!((rafter.volume() - rafter.length() * 63.0 * 175.0).abs() < 1e-3);
    assert!(total > 0.0);
}

/// REQ-06 : fenêtre de toit 780 × 980 : chevrons coupés au droit de la trémie, deux chevêtres.
#[test]
fn req06_chevetres() {
    let mut r = roof(RoofShape::Gable);
    r.windows.push(RoofWindow {
        mullion: None,
        id: id(400),
        plane: 0,
        position: [5000.0, 2000.0],
        width: 780.0,
        height: 980.0,
        operation: Default::default(),
        open_deg: None,
        grid: None,
    });
    let m = members(&r, &framing(FramingSystem::Traditional));
    assert_eq!(count(&m, MemberKind::Trimmer), 2);
    // Chevrons traversant la trémie (x de 4 610 à 5 390) : coupés en deux morceaux.
    let cut = m
        .members
        .iter()
        .filter(|x| x.kind == MemberKind::Rafter && x.a[1] < 4000.0)
        .filter(|x| x.a[0] > 4610.0 - 31.5 && x.a[0] < 5390.0 + 31.5)
        .count();
    assert!(cut >= 2 && cut % 2 == 0, "{cut}");
    assert!(count(&m, MemberKind::Rafter) > 36);
    // Les chevêtres vont d'un chevron entier à l'autre et encadrent la trémie.
    for t in m.members.iter().filter(|x| x.kind == MemberKind::Trimmer) {
        let (x0, x1) = (t.a[0].min(t.b[0]), t.a[0].max(t.b[0]));
        assert!(x0 <= 4610.0 && x1 >= 5390.0, "{x0} {x1}");
    }
}

/// S15.9 : deux fenêtres proches partagent leurs chevêtres ; écartées, elles ont chacune les leurs.
#[test]
fn s15_9_chevetres_du_groupe() {
    for (gap, expected) in [(100.0, 2), (1500.0, 4)] {
        let mut r = roof(RoofShape::Gable);
        r.windows.push(RoofWindow {
            mullion: None,
            id: id(400),
            plane: 0,
            position: [5000.0, 2000.0],
            width: 780.0,
            height: 980.0,
            operation: Default::default(),
            open_deg: None,
            grid: Some(RoofWindowGrid {
                columns: 2,
                rows: 1,
                gap,
            }),
        });
        let m = members(&r, &framing(FramingSystem::Traditional));
        assert_eq!(count(&m, MemberKind::Trimmer), expected, "{gap}");
        if expected == 2 {
            for t in m.members.iter().filter(|x| x.kind == MemberKind::Trimmer) {
                let (x0, x1) = (t.a[0].min(t.b[0]), t.a[0].max(t.b[0]));
                assert!(x0 <= 4170.0 && x1 >= 5830.0, "{x0} {x1}");
            }
        }
    }
}
