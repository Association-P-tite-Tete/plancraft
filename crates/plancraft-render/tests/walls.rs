//! Murs du modèle dans la vue plan (S03.1) : contour d'ensemble sans trait aux raccords.

use plancraft_commands::view::PlanView;
use plancraft_model::{Project, ProjectId, Timestamp, Wall, WallAlignment};
use plancraft_render::{plan_scene, Adapter, Image, PlanRenderer, Shape};

fn id(n: u128) -> ProjectId {
    ProjectId::from_u128(n)
}

fn open() -> Option<PlanRenderer> {
    match PlanRenderer::new(Adapter::Auto) {
        Ok(r) => Some(r),
        Err(e) if std::env::var_os("PLANCRAFT_REQUIRE_GPU").is_some() => {
            panic!("adaptateur graphique obligatoire : {e:?}")
        }
        Err(e) => {
            eprintln!("rendu ignoré, aucun adaptateur : {e:?}");
            None
        }
    }
}

fn wall(n: u128, a: [f64; 2], b: [f64; 2]) -> Wall {
    Wall {
        id: id(n),
        start: a,
        end: b,
        thickness: 200.0,
        height: 2700.0,
        alignment: WallAlignment::Center,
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
