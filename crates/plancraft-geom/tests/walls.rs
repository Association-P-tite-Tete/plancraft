//! Contours et raccords des murs (S03.1, tableau « Vérification » et pièges connus).

use plancraft_geom::{level_walls, signed_area, wall_rectangle, Point};
use plancraft_model::{ProjectId, Wall, WallAlignment};

fn wall(n: u128, a: Point, b: Point, t: f64) -> Wall {
    Wall {
        id: ProjectId::from_u128(n),
        start: a,
        end: b,
        thickness: t,
        height: 2500.0,
        alignment: WallAlignment::Center,
    }
}

fn close(a: Point, b: Point) -> bool {
    (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6
}

fn has(poly: &[Point], p: Point) -> bool {
    poly.iter().any(|q| close(*q, p))
}

fn same_ring(poly: &[Point], expected: &[Point]) {
    assert_eq!(poly.len(), expected.len(), "{poly:?}");
    for p in expected {
        assert!(has(poly, *p), "{p:?} absent de {poly:?}");
    }
}

fn area(polys: &[Vec<Point>]) -> f64 {
    polys.iter().map(|p| signed_area(p)).sum()
}

#[test]
fn req01_mur_isole() {
    let w = wall(1, [0.0, 0.0], [5000.0, 0.0], 200.0);
    let g = level_walls(std::slice::from_ref(&w));
    same_ring(
        &g.pieces[0][0],
        &[
            [0.0, -100.0],
            [5000.0, -100.0],
            [5000.0, 100.0],
            [0.0, 100.0],
        ],
    );
    same_ring(&wall_rectangle(&w), &g.pieces[0][0]);
    assert_eq!(g.outline.len(), 1);
}

#[test]
fn req06_alignement() {
    let mut w = wall(1, [0.0, 0.0], [5000.0, 0.0], 200.0);
    w.alignment = WallAlignment::Left;
    same_ring(
        &wall_rectangle(&w),
        &[[0.0, -200.0], [5000.0, -200.0], [5000.0, 0.0], [0.0, 0.0]],
    );
    w.alignment = WallAlignment::Right;
    same_ring(
        &wall_rectangle(&w),
        &[[0.0, 0.0], [5000.0, 0.0], [5000.0, 200.0], [0.0, 200.0]],
    );
}

#[test]
fn req07_raccord_en_l() {
    let walls = [
        wall(1, [0.0, 0.0], [5000.0, 0.0], 200.0),
        wall(2, [5000.0, 0.0], [5000.0, 4000.0], 200.0),
    ];
    let g = level_walls(&walls);
    for p in &g.pieces {
        assert!(has(&p[0], [5100.0, -100.0]), "angle extérieur : {p:?}");
        assert!(has(&p[0], [4900.0, 100.0]), "angle intérieur : {p:?}");
    }
    // Contour d'ensemble : un seul L de 6 sommets, sans trait au raccord.
    assert_eq!(g.outline.len(), 1);
    assert_eq!(g.outline[0].len(), 6, "{:?}", g.outline);
    // Tolérance de 1 mm : extrémité décalée de 0,8 mm, toujours raccordée.
    let shifted = [
        walls[0].clone(),
        wall(2, [5000.8, 0.0], [5000.8, 4000.0], 200.0),
    ];
    assert!(has(&level_walls(&shifted).pieces[0][0], [5100.8, -100.0]));
}

#[test]
fn req03_rectangle_ferme() {
    let p = [[0.0, 0.0], [5000.0, 0.0], [5000.0, 4000.0], [0.0, 4000.0]];
    let walls: Vec<Wall> = (0..4)
        .map(|i| wall(i as u128, p[i], p[(i + 1) % 4], 200.0))
        .collect();
    let g = level_walls(&walls);
    // Anneau : bord extérieur et trou, 4 sommets chacun.
    assert_eq!(g.outline.len(), 2, "{:?}", g.outline);
    assert!(g.outline.iter().all(|r| r.len() == 4));
    let outer = 5200.0 * 4200.0;
    let inner = 4800.0 * 3800.0;
    let sum: f64 = g.pieces.iter().map(|p| area(p)).sum();
    assert!((sum - (outer - inner)).abs() < 1e-3, "{sum}");
}

#[test]
fn req08_req09_raccord_en_t() {
    let walls = [
        wall(1, [0.0, 0.0], [5000.0, 0.0], 200.0),
        wall(2, [2500.0, 0.0], [2500.0, 3000.0], 200.0),
    ];
    let g = level_walls(&walls);
    // A reste un seul rectangle de 5000.
    assert_eq!(g.pieces[0].len(), 1);
    same_ring(
        &g.pieces[0][0],
        &[
            [0.0, -100.0],
            [5000.0, -100.0],
            [5000.0, 100.0],
            [0.0, 100.0],
        ],
    );
    // B commence sur la face de A, en y = 100.
    same_ring(
        &g.pieces[1][0],
        &[
            [2400.0, 100.0],
            [2600.0, 100.0],
            [2600.0, 3000.0],
            [2400.0, 3000.0],
        ],
    );
    assert_eq!(g.outline.len(), 1);
    assert_eq!(g.outline[0].len(), 8, "{:?}", g.outline);
    // B tracé depuis le haut : même résultat, arrêt sur la même face.
    let rev = [
        walls[0].clone(),
        wall(2, [2500.0, 3000.0], [2500.0, 0.0], 200.0),
    ];
    let g = level_walls(&rev);
    assert!(has(&g.pieces[1][0], [2400.0, 100.0]) && has(&g.pieces[1][0], [2600.0, 100.0]));
    // B sous A : arrêt sur la face basse.
    let below = [
        walls[0].clone(),
        wall(2, [2500.0, 0.0], [2500.0, -3000.0], 200.0),
    ];
    assert!(has(&level_walls(&below).pieces[1][0], [2400.0, -100.0]));
}

#[test]
fn epaisseurs_differentes_en_t_et_en_l() {
    // T : cloison de 100 sur un mur de 200.
    let t = [
        wall(1, [0.0, 0.0], [5000.0, 0.0], 200.0),
        wall(2, [2500.0, 0.0], [2500.0, 3000.0], 100.0),
    ];
    same_ring(
        &level_walls(&t).pieces[1][0],
        &[
            [2450.0, 100.0],
            [2550.0, 100.0],
            [2550.0, 3000.0],
            [2450.0, 3000.0],
        ],
    );
    // L : 200 puis 100.
    let l = [
        wall(1, [0.0, 0.0], [5000.0, 0.0], 200.0),
        wall(2, [5000.0, 0.0], [5000.0, 4000.0], 100.0),
    ];
    let g = level_walls(&l);
    assert!(has(&g.pieces[0][0], [5050.0, -100.0]));
    assert!(has(&g.pieces[0][0], [4950.0, 100.0]));
    assert_eq!(g.outline.len(), 1);
}

#[test]
fn req10_croisement_en_x() {
    let walls = [
        wall(1, [0.0, 0.0], [5000.0, 0.0], 200.0),
        wall(2, [2500.0, -2000.0], [2500.0, 2000.0], 200.0),
    ];
    let g = level_walls(&walls);
    assert_eq!(g.pieces.len(), 2);
    // A entier, B en deux morceaux : aucun recouvrement.
    assert_eq!(g.pieces[0].len(), 1);
    assert_eq!(g.pieces[1].len(), 2);
    let total = area(&g.pieces[0]) + area(&g.pieces[1]);
    assert!((total - (5000.0 * 200.0 + 4000.0 * 200.0 - 200.0 * 200.0)).abs() < 1e-3);
    // Contour fusionné : une croix de 12 sommets.
    assert_eq!(g.outline.len(), 1);
    assert_eq!(g.outline[0].len(), 12, "{:?}", g.outline);
}

#[test]
fn req11_raccord_recalcule() {
    let walls = [
        wall(1, [0.0, 0.0], [5000.0, 0.0], 200.0),
        wall(2, [5000.0, 0.0], [5000.0, 4000.0], 200.0),
    ];
    // Second mur supprimé : le premier redevient rectangulaire.
    let g = level_walls(&walls[..1]);
    same_ring(
        &g.pieces[0][0],
        &[
            [0.0, -100.0],
            [5000.0, -100.0],
            [5000.0, 100.0],
            [0.0, 100.0],
        ],
    );
}

#[test]
fn murs_presque_paralleles_coupes_d_equerre() {
    // 3° entre les deux murs : pas de pointe à l'infini.
    let a = 3f64.to_radians();
    let walls = [
        wall(1, [0.0, 0.0], [5000.0, 0.0], 200.0),
        wall(
            2,
            [5000.0, 0.0],
            [5000.0 + 4000.0 * a.cos(), 4000.0 * a.sin()],
            200.0,
        ),
    ];
    let g = level_walls(&walls);
    for p in &g.pieces {
        for q in &p[0] {
            assert!(q[0].abs() < 10_000.0 && q[1].abs() < 1_000.0, "{q:?}");
        }
    }
    // Murs alignés : faces continues, extrémités d'équerre.
    let straight = [
        wall(1, [0.0, 0.0], [5000.0, 0.0], 200.0),
        wall(2, [5000.0, 0.0], [9000.0, 0.0], 200.0),
    ];
    let g = level_walls(&straight);
    assert!(has(&g.pieces[0][0], [5000.0, 100.0]));
    assert_eq!(g.outline[0].len(), 4, "{:?}", g.outline);
}

#[test]
fn etoile_de_trois_murs() {
    let walls = [
        wall(1, [0.0, 0.0], [3000.0, 0.0], 200.0),
        wall(2, [0.0, 0.0], [-1500.0, 2598.0], 200.0),
        wall(3, [0.0, 0.0], [-1500.0, -2598.0], 200.0),
    ];
    let g = level_walls(&walls);
    // Chaque mur passe par le nœud : le centre est couvert, aucun recouvrement.
    for p in &g.pieces {
        assert!(has(&p[0], [0.0, 0.0]), "{p:?}");
    }
    assert_eq!(g.outline.len(), 1);
    let total: f64 = g.pieces.iter().map(|p| area(p)).sum();
    let union: f64 = area(&g.outline);
    assert!((total - union).abs() < 1.0, "{total} {union}");
}
