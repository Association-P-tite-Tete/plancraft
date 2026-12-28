//! Symboles électriques en plan (S08.1) : un symbole distinct par type (REQ-07), bloc de
//! prises « ×3 » (REQ-06), symboles accrochés tournés vers la pièce (REQ-04).
//!
//! Images de référence : `PLANCRAFT_UPDATE_REFERENCES=1 cargo test -p plancraft-render --test
//! elec_symbols`.

mod gpu;

use plancraft_commands::view::PlanView;
use plancraft_model::{
    ElecAnchor, ElecDevice, ElecKind, Project, ProjectId, Timestamp, Wall, WallAlignment, WallSide,
};
use plancraft_render::{plan_scene, Adapter, Image, Shape};

fn id(n: u128) -> ProjectId {
    ProjectId::from_u128(n)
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

fn device(n: u128, kind: ElecKind, point: [f64; 2]) -> ElecDevice {
    ElecDevice {
        id: id(n),
        kind,
        point,
        height: 300.0,
        suspension: 0.0,
        quantity: 1,
        rotation_deg: 0.0,
        wall: None,
    }
}

/// Pièce 6000 × 4000 (murs de 200 tracés sur l'axe) : les 35 types en grille (ordre de la
/// légende, sept par rangée), une prise ×3
/// accrochée au mur du bas, un interrupteur accroché au mur de droite.
fn project() -> Project {
    let mut p = Project::new(
        id(1),
        id(2),
        "Électricité",
        "FR",
        None,
        Timestamp("2026-12-12T00:00:00Z".into()),
    );
    let pts = [
        [-100.0, -100.0],
        [6100.0, -100.0],
        [6100.0, 4100.0],
        [-100.0, 4100.0],
    ];
    let level = &mut p.levels[0];
    for i in 0..4 {
        level
            .walls
            .push(wall(10 + i as u128, pts[i], pts[(i + 1) % 4]));
    }
    for (i, k) in ElecKind::ALL.iter().enumerate() {
        let (col, row) = (i % 7, i / 7);
        level.electrical_devices.push(device(
            100 + i as u128,
            *k,
            [600.0 + 800.0 * col as f64, 650.0 + 750.0 * row as f64],
        ));
    }
    let mut block = device(200, ElecKind::Socket, [3000.0, 0.0]);
    block.quantity = 3;
    block.wall = Some(ElecAnchor {
        wall_id: id(10),
        offset: 3100.0,
        side: WallSide::Left,
    });
    level.electrical_devices.push(block);
    let mut switch = device(201, ElecKind::Switch, [6000.0, 3500.0]);
    switch.height = 1100.0;
    switch.wall = Some(ElecAnchor {
        wall_id: id(11),
        offset: 3600.0,
        side: WallSide::Left,
    });
    level.electrical_devices.push(switch);
    p
}

fn strokes_of(scene: &plancraft_render::Scene, object: ProjectId) -> Vec<Vec<[f64; 2]>> {
    scene
        .items
        .iter()
        .filter(|i| i.object_id == object)
        .map(|i| match &i.shape {
            Shape::Polyline(p) | Shape::Polygon(p) => p.clone(),
        })
        .collect()
}

/// REQ-07 : chaque type a un symbole, distinct de tous les autres (formes relatives au point
/// de pose), dans la catégorie `electrical`.
#[test]
fn req07_symbole_distinct_par_type() {
    let p = project();
    let scene = plan_scene(&p);
    let mut drawings = std::collections::BTreeSet::new();
    for (i, k) in ElecKind::ALL.iter().enumerate() {
        let d = &p.levels[0].electrical_devices[i];
        let items: Vec<_> = scene
            .items
            .iter()
            .filter(|it| it.object_id == d.id)
            .collect();
        assert!(!items.is_empty(), "{k:?}");
        assert!(items
            .iter()
            .all(|it| it.category.starts_with("electrical_")));
        let rel: Vec<Vec<(i64, i64)>> = strokes_of(&scene, d.id)
            .iter()
            .map(|s| {
                s.iter()
                    .map(|q| {
                        (
                            (q[0] - d.point[0]).round() as i64,
                            (q[1] - d.point[1]).round() as i64,
                        )
                    })
                    .collect()
            })
            .collect();
        drawings.insert(format!("{rel:?}"));
    }
    assert_eq!(drawings.len(), ElecKind::ALL.len());
}

/// REQ-06 : un bloc de trois prises est un seul symbole de prise suivi de « ×3 ».
#[test]
fn req06_bloc_de_prises() {
    let mut p = project();
    let scene = plan_scene(&p);
    let block = strokes_of(&scene, id(200));
    let n = ElecKind::ALL.len();
    assert_eq!(p.levels[0].electrical_devices[n].id, id(200));
    p.levels[0].electrical_devices[n].quantity = 1;
    let single = strokes_of(&plan_scene(&p), id(200));
    let label = plancraft_render::text::strokes(
        "×3",
        [0.0, 0.0],
        120.0,
        plancraft_render::text::Align::Center,
    );
    assert_eq!(block.len(), single.len() + label.len());
    assert_eq!(block[..single.len()], single[..]);
    // Le repère est du côté de la pièce (y > 0), au-delà du symbole.
    let top = single
        .iter()
        .flatten()
        .map(|q| q[1])
        .fold(f64::MIN, f64::max);
    assert!(block[single.len()..].iter().flatten().all(|q| q[1] > top));
}

/// REQ-04 : le symbole accroché au mur de droite regarde vers la pièce (-x).
#[test]
fn req04_symbole_tourne_vers_la_piece() {
    let p = project();
    let s = strokes_of(&plan_scene(&p), id(201));
    let xs: Vec<f64> = s.iter().flatten().map(|q| q[0]).collect();
    assert!(xs.iter().all(|x| *x <= 6000.0 + 1e-6), "{xs:?}");
    assert!(xs.iter().any(|x| *x < 5700.0));
}

/// REQ-06, REQ-07 : image de référence de tous les symboles.
#[test]
fn s08_1_symboles() {
    let scene = plan_scene(&project());
    let Some(mut r) = gpu::open(Adapter::Auto) else {
        return;
    };
    let mut v = PlanView {
        viewport: [960, 660],
        grid: false,
        ..PlanView::default()
    };
    v.fit([-300.0, -300.0, 6300.0, 4300.0]);
    let img = r.render(&scene, &v, Some(id(2)));
    let path = format!(
        "{}/tests/references/s08-1-symboles.png",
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

/// S08.2/REQ-02 : chaque liaison est un trait courbe de la commande vers le point commandé,
/// dans la catégorie `electrical` ; une liaison vers un autre niveau n'est pas dessinée.
#[test]
fn s08_2_req02_trait_de_liaison() {
    let mut p = project();
    // Interrupteur (id 201, accroché au mur de droite) → plafonnier (8e type de la grille).
    let light = p.levels[0]
        .electrical_devices
        .iter()
        .find(|d| d.kind == ElecKind::CeilingLight)
        .unwrap()
        .clone();
    p.electrical_links.push(plancraft_model::ElecLink {
        id: id(300),
        control_id: id(201),
        target_id: light.id,
    });
    p.electrical_links.push(plancraft_model::ElecLink {
        id: id(301),
        control_id: id(201),
        target_id: id(999),
    });
    let scene = plan_scene(&p);
    let link = strokes_of(&scene, id(300));
    assert_eq!(link.len(), 1);
    let curve = &link[0];
    let switch = &p.levels[0].electrical_devices[ElecKind::ALL.len() + 1];
    let (from, _) = plancraft_commands::elec::placement(&p.levels[0], &p.wall_types, switch);
    let close = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-6;
    assert!(close(curve[0], from));
    assert!(close(*curve.last().unwrap(), light.point));
    // Courbe : le milieu du trait s'écarte de la corde.
    let mid = curve[curve.len() / 2];
    let chord = [
        (from[0] + light.point[0]) / 2.0,
        (from[1] + light.point[1]) / 2.0,
    ];
    assert!((mid[0] - chord[0]).hypot(mid[1] - chord[1]) > 100.0);
    let item = scene.items.iter().find(|i| i.object_id == id(300)).unwrap();
    assert!(item.category.starts_with("electrical_"));
    assert!(strokes_of(&scene, id(301)).is_empty());
}
