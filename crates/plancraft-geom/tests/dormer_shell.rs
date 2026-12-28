//! Épaisseur des joues, de la façade et du petit toit d'une lucarne (ticket #761).

use plancraft_geom::roof::{compute, DormerGeometry, DormerPanel, DormerPart, DormerSolid};
use plancraft_model::{
    Dormer, DormerKind, DormerPlacement, PedimentShape, Project, ProjectId, Recess, Roof,
    RoofShape, Wall, WallAlignment,
};

type P3 = [f64; 3];

const FRONT: f64 = 800.0;
const KINDS: [DormerKind; 10] = [
    DormerKind::Shed,
    DormerKind::Reverse,
    DormerKind::Gable,
    DormerKind::Hip,
    DormerKind::HalfHip,
    DormerKind::Pediment,
    DormerKind::Trapezoid,
    DormerKind::Arched,
    DormerKind::Oculus,
    DormerKind::Vent,
];

fn id(n: u128) -> ProjectId {
    ProjectId::from_u128(n)
}

/// Maison de 10 m sur 8, toit à deux pans de 45°, façade sud à `y = 0`.
fn house() -> Project {
    let corners = [
        [100.0, 100.0],
        [9900.0, 100.0],
        [9900.0, 7900.0],
        [100.0, 7900.0],
    ];
    let time = plancraft_model::Timestamp("2026-12-27T00:00:00Z".into());
    let mut p = Project::new(id(1), id(2), "Essai", "FR", None, time);
    let wall = |k: usize| Wall {
        id: id(10 + k as u128),
        start: corners[k],
        end: corners[(k + 1) % 4],
        thickness: 200.0,
        height: 2500.0,
        alignment: WallAlignment::Center,
        walltype_id: None,
        reference: None,
        category: Default::default(),
        contact: Default::default(),
        linings: Vec::new(),
        openings: Vec::new(),
        niches: Vec::new(),
        photos: Vec::new(),
        shape: None,
    };
    p.levels[0].walls = (0..4).map(wall).collect();
    p.levels[0].roofs = vec![Roof {
        id: id(99),
        shape: RoofShape::Gable,
        pitch_deg: 45.0,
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
    }];
    p
}

fn dormer(kind: DormerKind) -> Dormer {
    Dormer {
        id: id(300),
        plane: 0,
        kind,
        position: [5000.0, FRONT],
        width: 1500.0,
        height: 1000.0,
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

fn thick(kind: DormerKind) -> Dormer {
    Dormer {
        cheek_thickness: Some(120.0),
        front_thickness: Some(150.0),
        roof_thickness: Some(180.0),
        ..dormer(kind)
    }
}

fn placed(d: Dormer) -> DormerGeometry {
    let mut p = house();
    p.levels[0].roofs[0].dormers.push(d);
    let g = compute(&p, &p.levels[0], &p.levels[0].roofs[0]).unwrap();
    g.dormers.into_iter().next().expect("lucarne posée")
}

fn normal(f: &[P3]) -> P3 {
    let mut n = [0.0; 3];
    for k in 0..f.len() {
        let (a, b) = (f[k], f[(k + 1) % f.len()]);
        n[0] += (a[1] - b[1]) * (a[2] + b[2]);
        n[1] += (a[2] - b[2]) * (a[0] + b[0]);
        n[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    n
}

/// Distance signée de `q` au plan de la face, positive dehors.
fn over(f: &[P3], q: P3) -> f64 {
    let n = normal(f);
    let l = n.iter().map(|v| v * v).sum::<f64>().sqrt();
    (0..3).map(|k| n[k] * (q[k] - f[0][k])).sum::<f64>() / l
}

fn holds(s: &DormerSolid, q: P3) -> bool {
    s.faces.iter().all(|f| over(f, q) <= 0.0)
}

/// Chaque morceau est fermé, orienté vers l'extérieur, et de volume positif.
fn check_closed(d: &DormerGeometry) {
    for s in &d.solids {
        let sum = s
            .faces
            .iter()
            .map(|f| normal(f))
            .fold([0.0; 3], |a, n| std::array::from_fn(|k| a[k] + n[k]));
        assert!(sum.iter().all(|v| v.abs() < 1.0), "{sum:?}");
        assert!(s.volume() > 1e3);
        let all: Vec<P3> = s.faces.iter().flatten().copied().collect();
        let c: P3 =
            std::array::from_fn(|k| all.iter().map(|q| q[k]).sum::<f64>() / all.len() as f64);
        for f in &s.faces {
            assert!(over(f, c) < 0.0, "face tournée vers l'intérieur");
            assert!(
                all.iter().all(|q| over(f, *q) < 0.01),
                "morceau non convexe"
            );
        }
    }
}

/// Points d'une grille décalée, dans la boîte de la lucarne.
fn grid(d: &DormerGeometry) -> Vec<P3> {
    let all: Vec<P3> = d.faces.iter().flat_map(|(_, f)| f.clone()).collect();
    let lo: P3 = std::array::from_fn(|k| all.iter().map(|q| q[k]).fold(f64::INFINITY, f64::min));
    let hi: P3 = std::array::from_fn(|k| all.iter().map(|q| q[k]).fold(0.0, f64::max));
    let mut out = Vec::new();
    for (i, j, k) in
        (0..40).flat_map(|i| (0..40).flat_map(move |j| (0..40).map(move |k| (i, j, k))))
    {
        let t = [i, j, k].map(|x| (f64::from(x) + 0.4137) / 40.0);
        out.push(std::array::from_fn(|a| lo[a] + (hi[a] - lo[a]) * t[a]));
    }
    out
}

/// Dans chaque forme, un point de l'enveloppe est dans une seule paroi s'il est à moins de son
/// épaisseur de la face extérieure, dans aucune sinon : ni manque, ni recouvrement.
#[test]
fn parois_sans_manque_ni_recouvrement() {
    for kind in KINDS {
        let d = placed(thick(kind));
        check_closed(&d);
        // Un fronton dépasse le toit : contrôlé à part.
        if kind == DormerKind::Pediment {
            continue;
        }
        let of = |k: DormerPart| d.faces.iter().filter(move |(x, _)| *x == k).map(|(_, f)| f);
        let on_front = |f: &&Vec<P3>| f.iter().all(|q| (q[1] - FRONT).abs() < 1e-6);
        let pane = of(DormerPart::Glass).next();
        // Le pan est à 45° : son altitude suit `y`.
        let foot = d.faces.iter().flat_map(|(_, f)| f).map(|q| q[2]);
        let foot = foot.fold(f64::INFINITY, f64::min);
        // Un toit courbe se pose sur les joues, à la hauteur où finit la courbe.
        let bed = if matches!(kind, DormerKind::Arched | DormerKind::Oculus) {
            let cheeks = of(DormerPart::Wall).filter(|f| !on_front(f));
            let spring = cheeks.flatten().map(|q| q[2]).fold(0.0, f64::max);
            let flat = |f: &Vec<P3>| {
                let n = normal(f);
                n[2] / n.iter().map(|v| v * v).sum::<f64>().sqrt()
            };
            spring - 180.0 * of(DormerPart::Roof).map(flat).fold(1.0, f64::min)
        } else {
            0.0
        };
        let mut seen = [0; 3];
        for q in grid(&d) {
            let under = of(DormerPart::Roof)
                .map(|f| over(f, q))
                .fold(f64::NEG_INFINITY, f64::max);
            let cheeks = of(DormerPart::Wall).filter(|f| !on_front(f));
            let side = cheeks.map(|f| over(f, q)).fold(f64::NEG_INFINITY, f64::max);
            let out = -(q[1] - FRONT);
            let on_pan = q[2] - foot - (q[1] - FRONT);
            // Sur le pan, sous le toit, entre les joues et derrière la façade, sauf le débord du toit.
            if under > -0.1 || on_pan < 0.1 || side > -0.1 {
                continue;
            }
            let found: Vec<_> = d
                .solids
                .iter()
                .filter(|s| holds(s, q))
                .map(|s| s.panel)
                .collect();
            let expected = if under > -180.0 && q[2] > bed {
                Some(DormerPanel::Roof)
            } else if out > 0.0 || kind == DormerKind::Vent {
                None
            } else if out > -150.0 {
                let through = |f: &Vec<P3>| {
                    let n = f.len();
                    (0..n).all(|k| {
                        let (a, b) = (f[k], f[(k + 1) % n]);
                        (b[0] - a[0]) * (q[2] - a[2]) - (b[2] - a[2]) * (q[0] - a[0]) > 0.0
                    })
                };
                (!pane.is_some_and(through)).then_some(DormerPanel::Front)
            } else if side > -120.0 {
                Some(DormerPanel::Cheek)
            } else {
                None
            };
            let edge = [under + 180.0, out + 150.0, side + 120.0, q[2] - bed];
            if edge.iter().any(|v| v.abs() < 0.1) {
                continue;
            }
            assert_eq!(found, Vec::from_iter(expected), "{kind:?} {q:?}");
            if let Some(&p) = found.first() {
                seen[p as usize] += 1;
            }
        }
        let cheeks = !matches!(kind, DormerKind::Trapezoid | DormerKind::Vent);
        assert!(seen[0] > 100, "{kind:?} {seen:?}");
        assert_eq!(seen[1] > 100, kind != DormerKind::Vent, "{kind:?} {seen:?}");
        assert_eq!(seen[2] > 50, cheeks, "{kind:?} {seen:?}");
    }
}

/// Fronton : la façade garde son épaisseur jusqu'en haut, et le toit commence derrière elle.
#[test]
fn fronton_epais() {
    for shape in [PedimentShape::Triangular, PedimentShape::Segmental] {
        let d = placed(Dormer {
            pediment: Some(shape),
            ..thick(DormerKind::Pediment)
        });
        check_closed(&d);
        for s in &d.solids {
            let y =
                |f: fn(f64, f64) -> f64, z: f64| s.faces.iter().flatten().map(|q| q[1]).fold(z, f);
            let (lo, hi) = (y(f64::min, f64::INFINITY), y(f64::max, 0.0));
            if s.panel == DormerPanel::Front {
                assert!(lo > FRONT - 0.01 && hi < FRONT + 150.01, "{lo} {hi}");
            } else {
                assert!(lo > FRONT + 149.99, "{lo}");
            }
        }
        let top = |k| {
            let s = d.solids.iter().filter(move |s| s.panel == k);
            s.flat_map(|s| s.faces.iter().flatten())
                .map(|q| q[2])
                .fold(0.0, f64::max)
        };
        assert!(top(DormerPanel::Front) > top(DormerPanel::Roof) + 99.0);
        for q in grid(&d) {
            assert!(
                d.solids.iter().filter(|s| holds(s, q)).count() < 2,
                "{shape:?} {q:?}"
            );
        }
    }
}

/// Sans épaisseur, rien ne change ; une seule épaisseur laisse les autres parois en surface.
#[test]
fn une_paroi_a_la_fois() {
    for kind in KINDS {
        let bare = placed(dormer(kind));
        assert!(bare.solids.is_empty());
        assert_eq!(bare.volumes(), bare.surfaces());
        for (k, panel) in [DormerPanel::Roof, DormerPanel::Front, DormerPanel::Cheek]
            .into_iter()
            .enumerate()
        {
            let mut d = dormer(kind);
            *[
                &mut d.roof_thickness,
                &mut d.front_thickness,
                &mut d.cheek_thickness,
            ][k] = Some(100.0);
            let d = placed(d);
            assert!(d.solids.iter().all(|s| s.panel == panel));
            check_closed(&d);
            let none = match kind {
                DormerKind::Vent => k > 0,
                DormerKind::Trapezoid => k == 2,
                _ => false,
            };
            assert_eq!(d.solids.is_empty(), none, "{kind:?} {panel:?}");
            // Le dessin des façades garde son contour ; seule la baie peut se resserrer.
            let walls = |d: &DormerGeometry| {
                let f = d.faces.iter().filter(|(k, _)| *k != DormerPart::Glass);
                f.cloned().collect::<Vec<_>>()
            };
            if kind != DormerKind::Pediment {
                assert_eq!(walls(&d), walls(&bare), "{kind:?} {panel:?}");
            }
        }
    }
}

/// Baie d'office : réduite d'un seul rapport, jamais rognée ni plus basse que son appui, entre les
/// joues et sous le petit toit ; la façade seule n'y touche pas, même profonde, sauf sous le toit d'un
/// chien-assis, qui descend vers l'intérieur.
#[test]
fn baie_entiere_dans_la_place_restante() {
    let pane = |d: &DormerGeometry| {
        let mut f = d.faces.iter().filter(|(k, _)| *k == DormerPart::Glass);
        f.next().map(|(_, f)| f.clone())
    };
    let size = |f: &[P3], k: usize| {
        let v = || f.iter().map(|q| q[k]);
        let (a, b) = (v().fold(f64::MAX, f64::min), v().fold(f64::MIN, f64::max));
        (a, b - a)
    };
    for kind in KINDS.into_iter().filter(|k| *k != DormerKind::Vent) {
        let bare = pane(&placed(dormer(kind))).unwrap();
        for (roof, front, cheek) in [
            (None, Some(600.0), None),
            (Some(120.0), None, None),
            (Some(250.0), Some(300.0), Some(150.0)),
            (None, None, Some(300.0)),
        ] {
            let cheek = cheek.filter(|_| kind != DormerKind::Trapezoid);
            let d = placed(Dormer {
                cheek_thickness: cheek,
                front_thickness: front,
                roof_thickness: roof,
                ..dormer(kind)
            });
            let f = pane(&d).unwrap();
            assert!(!d.cramped && f.len() == bare.len(), "{kind:?}");
            println!(
                "{kind:?} {roof:?} {front:?} {cheek:?} {}",
                size(&f, 0).1 / size(&bare, 0).1
            );
            let ((x0, w0), (z0, h0)) = (size(&bare, 0), size(&bare, 2));
            let ((x, w), (z, h)) = (size(&f, 0), size(&f, 2));
            let r = w / w0;
            assert!(
                (h / h0 - r).abs() < 1e-6 && r <= 1.0 + 1e-9 && r > 0.5,
                "{kind:?} {r}"
            );
            for (a, b) in bare.iter().zip(&f) {
                assert!((b[0] - x - (a[0] - x0) * r).abs() < 1e-6, "{kind:?}");
                assert!((b[2] - z - (a[2] - z0) * r).abs() < 1e-6, "{kind:?}");
            }
            assert!(z > z0 - 1e-6, "{kind:?}");
            if roof.is_none() && cheek.is_none() && kind != DormerKind::Reverse {
                assert_eq!(f, bare, "{kind:?}");
            }
            if let Some(t) = cheek {
                // L'œil-de-bœuf a 100 mm de façade autour de sa baie.
                let band = f64::from(u8::from(kind == DormerKind::Oculus)) * 100.0;
                let half = 750.0 + band - t + 1e-6;
                assert!(f.iter().all(|q| (q[0] - 5000.0).abs() < half), "{kind:?}");
            }
            if let Some(t) = roof {
                let roofs = d.faces.iter().filter(|(k, _)| *k == DormerPart::Roof);
                for (_, x) in roofs {
                    assert!(f.iter().all(|q| over(x, *q) < 1e-6 - t), "{kind:?}");
                }
            }
        }
    }
}

/// Même lucarne sur une maison tournée : mêmes volumes.
#[test]
fn maison_tournee() {
    let (sin, cos) = 33f64.to_radians().sin_cos();
    let turned = |q: [f64; 2]| [q[0] * cos - q[1] * sin, q[0] * sin + q[1] * cos];
    for kind in KINDS {
        let volumes = |d: &DormerGeometry| {
            [DormerPanel::Roof, DormerPanel::Front, DormerPanel::Cheek].map(|k| {
                let s = d.solids.iter().filter(move |s| s.panel == k);
                s.map(DormerSolid::volume).sum::<f64>()
            })
        };
        let straight = placed(thick(kind));
        let mut p = house();
        for w in &mut p.levels[0].walls {
            (w.start, w.end) = (turned(w.start), turned(w.end));
        }
        let mut d = thick(kind);
        d.position = turned(d.position);
        p.levels[0].roofs[0].ridge_direction_deg = Some(33.0);
        p.levels[0].roofs[0].dormers.push(d);
        let mut found = Vec::new();
        for plane in 0..4 {
            p.levels[0].roofs[0].dormers[0].plane = plane;
            let g = compute(&p, &p.levels[0], &p.levels[0].roofs[0]).unwrap();
            found.extend(g.dormers);
        }
        assert_eq!(found.len(), 1, "{kind:?}");
        check_closed(&found[0]);
        for (a, b) in volumes(&straight).iter().zip(volumes(&found[0])) {
            assert!((a - b).abs() < 1e5, "{kind:?} {a} {b}");
        }
    }
}

/// Joue d'une rampante : son volume est l'aire sous le toit, à l'aplomb du pan, fois l'épaisseur.
#[test]
fn volume_d_une_joue() {
    let mut d = dormer(DormerKind::Shed);
    d.cheek_thickness = Some(120.0);
    let g = placed(d);
    let total: f64 = g.solids.iter().map(DormerSolid::volume).sum();
    // Triangle de 1 m de haut sur le pan, et bande dans l'épaisseur du pan à 45°.
    let tan = 15f64.to_radians().tan();
    let depth = 1000.0 / (1.0 - tan);
    let vt = house().levels[0].roofs[0].thickness / 45f64.to_radians().cos();
    let area = depth * 1000.0 / 2.0 + depth * vt;
    assert!((total - 2.0 * area * 120.0).abs() < 1e4, "{total}");
}

/// Terrasse creusée : joues et façade du fond épaissies hors du creux, la baie percée.
#[test]
fn terrasse_creusee() {
    let mut d = dormer(DormerKind::Gable);
    d.placement = DormerPlacement::Recessed;
    d.position = [5000.0, 2500.0];
    d.recess = Some(Recess {
        depth: 1200.0,
        floor: 2600.0,
        guard_height: None,
        bay: None,
    });
    let bare = placed(d.clone());
    (d.cheek_thickness, d.front_thickness, d.roof_thickness) =
        (Some(100.0), Some(200.0), Some(150.0));
    let g = placed(d);
    check_closed(&g);
    assert_eq!(g.faces, bare.faces);
    assert!(g.solids.iter().all(|s| s.panel != DormerPanel::Roof));
    for q in g.solids.iter().flat_map(|s| s.faces.iter().flatten()) {
        let inside = (q[0] - 5000.0).abs() < 749.9 && q[1] > 2500.1 && q[1] < 3699.9;
        assert!(!inside, "{q:?} dans la terrasse");
    }
    for panel in [DormerPanel::Front, DormerPanel::Cheek] {
        assert!(g.solids.iter().any(|s| s.panel == panel));
    }
}
