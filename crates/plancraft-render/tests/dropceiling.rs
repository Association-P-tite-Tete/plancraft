//! Faux plafonds et coffrages en plan et en 3D (S04.6/REQ-05) : contours en trait interrompu
//! en plan, volumes en 3D.

use plancraft_commands::view3d::View3d;
use plancraft_model::{Boxing, BoxingAgainst, DropCeiling, Project, ProjectId, Timestamp};
use plancraft_render::model3d::scene_3d;
use plancraft_render::plan_scene;

fn id(n: u128) -> ProjectId {
    ProjectId::from_u128(n)
}

fn project() -> Project {
    let mut p = Project::new(
        id(1),
        id(2),
        "Faux plafonds",
        "FR",
        None,
        Timestamp("2026-12-19T00:00:00Z".into()),
    );
    let l = &mut p.levels[0];
    l.drop_ceilings.push(DropCeiling {
        id: id(10),
        room_id: None,
        polygon: vec![vec![
            [0.0, 0.0],
            [4000.0, 0.0],
            [4000.0, 3000.0],
            [0.0, 3000.0],
        ]],
        height: 2400.0,
        thickness: 50.0,
        type_id: None,
        insulation: 0.0,
    });
    l.boxings.push(Boxing {
        id: id(11),
        points: vec![[0.0, 3000.0], [0.0, 0.0]],
        width: 200.0,
        height: 200.0,
        against: BoxingAgainst::Wall,
    });
    p
}

#[test]
fn req05_plan_en_trait_interrompu() {
    let p = project();
    let scene = plan_scene(&p);
    for n in [10, 11] {
        let items: Vec<_> = scene
            .items
            .iter()
            .filter(|i| i.object_id == id(n))
            .collect();
        assert!(!items.is_empty(), "objet {n}");
        assert!(items.iter().all(|i| i.category == "hidden"));
    }
}

#[test]
fn req05_volumes_en_3d() {
    let p = project();
    let s = scene_3d(&p, &View3d::default());
    let [lo, hi] = s.object_bbox(id(10)).unwrap();
    assert!((lo[2] - 2400.0).abs() < 1e-6 && (hi[2] - 2450.0).abs() < 1e-6);
    let [lo, hi] = s.object_bbox(id(11)).unwrap();
    assert!((lo[2] - 2500.0).abs() < 1e-6 && (hi[2] - 2700.0).abs() < 1e-6);
    assert!((hi[0] - lo[0] - 200.0).abs() < 1e-6, "{lo:?} {hi:?}");
}
