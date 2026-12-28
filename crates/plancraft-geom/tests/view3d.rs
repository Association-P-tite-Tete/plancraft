//! S06.2 : calculs de la vue 3D (orbite, visite, collisions, rayon de sélection, matrices).

use plancraft_geom::view3d::{
    self, collides, ray_triangle, transform, walk_obstacles, walk_step, Camera3, WALK_RADIUS,
};
use plancraft_model::{Opening, OpeningKind, Project, ProjectId, Wall, WallAlignment, WallSide};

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

fn opening(n: u128, offset: f64, width: f64, height: f64, sill: f64) -> Opening {
    Opening {
        id: id(n),
        kind: OpeningKind::Swing,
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

fn close(a: [f64; 3], b: [f64; 3], tol: f64) -> bool {
    (0..3).all(|k| (a[k] - b[k]).abs() < tol)
}

fn camera() -> Camera3 {
    Camera3 {
        position: [10000.0, -8000.0, 6000.0],
        target: [4000.0, 3000.0, 1000.0],
        fov_deg: 50.0,
    }
}

#[test]
fn req03_orbite_autour_de_la_cible() {
    let c = camera();
    let o = c.orbit(30.0, 0.0);
    // Même cible, même distance, même hauteur ; la caméra a tourné de 30° autour de la verticale.
    assert_eq!(o.target, c.target);
    assert!((o.distance() - c.distance()).abs() < 1e-6);
    assert!((o.position[2] - c.position[2]).abs() < 1e-6);
    let az = |p: [f64; 3]| (p[1] - c.target[1]).atan2(p[0] - c.target[0]).to_degrees();
    let mut d = az(o.position) - az(c.position);
    if d < -180.0 {
        d += 360.0;
    }
    assert!((d - 30.0).abs() < 1e-6, "{d}");
    // La cible reste au centre de l'image.
    let px = o.project([800, 600], o.target).unwrap();
    assert!((px[0] - 400.0).abs() < 1e-6 && (px[1] - 300.0).abs() < 1e-6);
    // Un tour complet ramène la caméra.
    assert!(close(c.orbit(360.0, 0.0).position, c.position, 1e-6));
}

#[test]
fn req03_elevation_bornee() {
    let o = camera().orbit(0.0, 200.0);
    let el = ((o.position[2] - o.target[2]) / o.distance())
        .asin()
        .to_degrees();
    assert!((el - view3d::MAX_PITCH_DEG).abs() < 1e-6, "{el}");
    let o = camera().orbit(0.0, -200.0);
    assert!(o.position[2] < o.target[2]);
}

#[test]
fn dolly_rapproche_sans_traverser_la_cible() {
    let c = camera();
    let d = c.dolly(0.5);
    assert!((d.distance() - c.distance() / 2.0).abs() < 1e-6);
    assert!((c.dolly(0.0).distance() - view3d::MIN_DISTANCE).abs() < 1e-6);
}

#[test]
fn rayon_et_projection_reciproques() {
    let c = camera();
    let vp = [1024, 768];
    let p = [3000.0, 2000.0, 500.0];
    let px = c.project(vp, p).unwrap();
    let (o, d) = c.ray(vp, px);
    // Le point est sur le rayon.
    let t = view3d::dot(view3d::sub(p, o), d);
    assert!(close(view3d::add(o, view3d::scale(d, t)), p, 1e-6));
    // Le centre de l'image vise la cible.
    let (_, d) = c.ray(vp, [512.0, 384.0]);
    assert!(close(
        d,
        view3d::normalize(view3d::sub(c.target, c.position)),
        1e-9
    ));
}

#[test]
fn matrice_vue_projection_coherente() {
    let c = camera();
    let vp = [1000u32, 500u32];
    let m = c.view_proj(2.0, 50.0, 100_000.0);
    let p = [3000.0, 2000.0, 500.0];
    let ndc = transform(&m, p);
    let px = c.project(vp, p).unwrap();
    assert!((((ndc[0] + 1.0) * 500.0) - px[0]).abs() < 1e-6);
    assert!((((1.0 - ndc[1]) * 250.0) - px[1]).abs() < 1e-6);
    assert!((0.0..1.0).contains(&ndc[2]));
    // La cible est plus proche que le point derrière elle.
    let far = view3d::add(c.target, view3d::sub(c.target, c.position));
    assert!(transform(&m, c.target)[2] < transform(&m, far)[2]);
}

#[test]
fn rayon_triangle() {
    let (a, b, cc) = ([0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [0.0, 1000.0, 0.0]);
    let t = ray_triangle([200.0, 200.0, 500.0], [0.0, 0.0, -1.0], a, b, cc);
    assert_eq!(t, Some(500.0));
    assert_eq!(
        ray_triangle([900.0, 900.0, 500.0], [0.0, 0.0, -1.0], a, b, cc),
        None
    );
    // Derrière l'origine du rayon : pas d'intersection.
    assert_eq!(
        ray_triangle([200.0, 200.0, 500.0], [0.0, 0.0, 1.0], a, b, cc),
        None
    );
}

fn room() -> Project {
    let mut p = Project::new(
        id(1),
        id(2),
        "Essai",
        "FR",
        None,
        plancraft_model::Timestamp("2026-12-12T00:00:00Z".into()),
    );
    let mut south = wall(10, [0.0, 0.0], [6000.0, 0.0]);
    // Porte de 900 au sol, fenêtre à 1 m d'allège.
    south.openings.push(opening(20, 1000.0, 900.0, 2100.0, 0.0));
    south
        .openings
        .push(opening(21, 4000.0, 1200.0, 1000.0, 1000.0));
    p.levels[0].walls = vec![
        south,
        wall(11, [6000.0, 0.0], [6000.0, 4000.0]),
        wall(12, [6000.0, 4000.0], [0.0, 4000.0]),
        wall(13, [0.0, 4000.0], [0.0, 0.0]),
    ];
    p
}

#[test]
fn req05_arret_devant_un_mur() {
    let p = room();
    let obs = walk_obstacles(&p.levels[0], &p.wall_types);
    // Marche de 3 m vers le nord depuis le milieu de la pièce : arrêt devant le mur nord
    // (face intérieure à y = 3900), à la distance du rayon du visiteur.
    let (end, blocked) = walk_step(&obs, [3000.0, 2000.0], [0.0, 3000.0], WALK_RADIUS);
    assert!(blocked);
    assert!(end[1] < 3900.0 - WALK_RADIUS + 1e-6, "{end:?}");
    assert!(end[1] > 3900.0 - WALK_RADIUS - 100.0, "{end:?}");
    assert!((end[0] - 3000.0).abs() < 1e-6);
}

#[test]
fn req05_glisse_le_long_du_mur() {
    let p = room();
    let obs = walk_obstacles(&p.levels[0], &p.wall_types);
    let (end, blocked) = walk_step(&obs, [3000.0, 3000.0], [1000.0, 1000.0], WALK_RADIUS);
    assert!(blocked);
    assert!(end[1] < 3900.0 - WALK_RADIUS + 1e-6);
    assert!((end[0] - 4000.0).abs() < 1e-6, "{end:?}");
}

#[test]
fn req05_la_porte_se_franchit_pas_la_fenetre() {
    let p = room();
    let obs = walk_obstacles(&p.levels[0], &p.wall_types);
    // Par la porte (x de 1000 à 1900) : on sort au sud.
    let (end, blocked) = walk_step(&obs, [1450.0, 1500.0], [0.0, -3000.0], 200.0);
    assert!(!blocked, "{end:?}");
    assert!((end[1] + 1500.0).abs() < 1e-6);
    // Par la fenêtre (allège 1 m) : arrêt.
    let (end, blocked) = walk_step(&obs, [4600.0, 1500.0], [0.0, -3000.0], 200.0);
    assert!(blocked);
    assert!(end[1] > 100.0);
    assert!(collides(&obs, [3000.0, 0.0], 10.0));
    assert!(!collides(&obs, [3000.0, 2000.0], WALK_RADIUS));
}
