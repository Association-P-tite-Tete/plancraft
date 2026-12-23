//! S05.3 : étiquettes de pièces dans le rendu (REQ-09 : taille en mm papier quelle que soit
//! l'échelle).

mod gpu;

use plancraft_commands::view::{PlanView, PX_PER_MM};
use plancraft_model::{Project, ProjectId, Room, RoomLabelField, RoomLabelStyle, Timestamp};
use plancraft_render::{Adapter, Scene};

fn id(n: u128) -> ProjectId {
    ProjectId::from_u128(n)
}

/// Projet d'une pièce de 8 × 6 m nommée « HH », étiquette réduite à son nom.
fn project() -> (Project, ProjectId) {
    let mut p = Project::new(
        id(1),
        id(2),
        "Essai",
        "FR",
        None,
        Timestamp("2026-12-12T00:00:00Z".into()),
    );
    let level = p.levels[0].id;
    p.levels[0].rooms.push(Room {
        id: id(3),
        name: "HH".into(),
        usage: None,
        color: None,
        polygon: vec![vec![
            [0.0, 0.0],
            [8000.0, 0.0],
            [8000.0, 6000.0],
            [0.0, 6000.0],
        ]],
        state: Default::default(),
        ceiling: None,
        label_point: None,
        lot_id: None,
    });
    p.room_labels.insert(
        level,
        RoomLabelStyle {
            fields: vec![RoomLabelField::Name],
            ..RoomLabelStyle::default()
        },
    );
    (p, level)
}

/// Hauteur des capitales en mm papier : hauteur en mm du projet divisée par l'échelle.
#[test]
fn req09_taille_papier_dans_la_scene() {
    let (p, _) = project();
    for scale in [50, 100] {
        let items = plancraft_render::room_label::plan_items(&p, scale, &[]);
        assert!(!items.is_empty());
        let ys: Vec<f64> = items
            .iter()
            .flat_map(|it| it.shape.points().iter().map(|q| q[1]))
            .collect();
        let h = ys.iter().cloned().fold(f64::MIN, f64::max)
            - ys.iter().cloned().fold(f64::MAX, f64::min);
        assert!((h / f64::from(scale) - 2.5).abs() < 1e-9, "1:{scale} : {h}");
        // Étiquette centrée sur le point le plus éloigné des bords (centre de la pièce).
        let mid = (ys.iter().cloned().fold(f64::MIN, f64::max)
            + ys.iter().cloned().fold(f64::MAX, f64::min))
            / 2.0;
        assert!((mid - 3000.0).abs() < 2.0, "{mid}");
    }
}

/// Imprimé à 100 % : 2,5 mm à l'écran au 1:50 comme au 1:100.
#[test]
fn req09_texte_de_2_5_mm_au_1_50_et_au_1_100() {
    let (p, level) = project();
    let Some(mut r) = gpu::open(Adapter::Auto) else {
        return;
    };
    for scale in [50, 100] {
        let scene = Scene {
            items: plancraft_render::room_label::plan_items(&p, scale, &[]),
            ..Default::default()
        };
        let v = PlanView {
            viewport: [200, 120],
            grid: false,
            scale,
            zoom: 1.0,
            center: [4000.0, 3000.0],
            ..PlanView::default()
        };
        let img = r.render(&scene, &v, Some(level));
        let rows: Vec<u32> = (0..img.height)
            .filter(|&y| (0..img.width).any(|x| img.pixel(x, y)[0] < 200))
            .collect();
        let px = f64::from(rows.last().unwrap() - rows[0] + 1);
        // Hauteur des capitales plus l'épaisseur du trait (0,18 mm), à un pixel près de chaque
        // côté (lissage).
        let expected = (2.5 + 0.18) * PX_PER_MM;
        assert!(
            (px - expected).abs() <= 2.0,
            "1:{scale} : {px} px, attendu {expected:.1}"
        );
    }
}

/// Une étiquette automatique s'écarte de ce qu'elle croiserait ; déplacée à la main, elle reste.
#[test]
fn etiquette_ecartee_d_une_cote() {
    use plancraft_render::scene::{Item, Shape};
    let (mut p, level) = project();
    let line = |y: f64| Item {
        text: None,
        object_id: id(9),
        level_id: level,
        category: "dimension".into(),
        version: 0,
        shape: Shape::Polyline(vec![[0.0, y], [8000.0, y]]),
        layers: Vec::new(),
        stroke: true,
    };
    let span = |items: &[Item]| {
        items
            .iter()
            .flat_map(|it| it.shape.points().iter().map(|q| q[1]))
            .fold((f64::MAX, f64::MIN), |(a, b), y| (a.min(y), b.max(y)))
    };
    let drawn = [line(3000.0)];
    let (lo, hi) = span(&plancraft_render::room_label::plan_items(&p, 50, &drawn));
    assert!(lo > 3000.0 || hi < 3000.0, "{lo} {hi}");
    assert!((lo + hi) / 2.0 - 3000.0 < 400.0, "au plus près : {lo} {hi}");
    p.levels[0].rooms[0].label_point = Some([4000.0, 3000.0]);
    let (lo, hi) = span(&plancraft_render::room_label::plan_items(&p, 50, &drawn));
    assert!(lo < 3000.0 && hi > 3000.0, "{lo} {hi}");
}
