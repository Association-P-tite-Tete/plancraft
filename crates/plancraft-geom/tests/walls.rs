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

// --- S03.2 : murs multicouches --------------------------------------------------------------

use plancraft_geom::level_walls_typed;
use plancraft_model::{CoreReference, LayerFunction, WallLayer, WallType};

fn layer(m: &str, t: f64, f: LayerFunction, lb: bool) -> WallLayer {
    WallLayer {
        material_id: m.into(),
        thickness: t,
        function: f,
        load_bearing: lb,
    }
}

/// Parpaing 200 + isolant 100 + plaque 13, de l'extérieur vers l'intérieur.
fn doubled() -> WallType {
    WallType {
        id: ProjectId::from_u128(900),
        name: "Parpaing doublé".into(),
        name_key: None,
        layers: vec![
            layer("concrete_block", 200.0, LayerFunction::Structure, true),
            layer("mineral_wool", 100.0, LayerFunction::Insulation, false),
            layer("plasterboard", 13.0, LayerFunction::Finish, false),
        ],
    }
}

fn typed(n: u128, a: Point, b: Point, r: Option<CoreReference>) -> Wall {
    Wall {
        walltype_id: Some(ProjectId::from_u128(900)),
        reference: r,
        thickness: 313.0,
        ..wall(n, a, b, 313.0)
    }
}

#[test]
fn s03_2_req03_req12_epaisseur_et_mur_simple() {
    let t = doubled();
    assert_eq!(t.thickness(), 313.0);
    assert_eq!(t.core(), [0.0, 200.0]);
    // Mur simple : une couche de son épaisseur, sans matériau.
    let g = level_walls(&[wall(1, [0.0, 0.0], [5000.0, 0.0], 200.0)]);
    assert_eq!(g.layers[0].len(), 1);
    assert_eq!(g.layers[0][0].material_id, None);
    same_ring(&g.layers[0][0].polygons[0], &g.pieces[0][0]);
}

#[test]
fn s03_2_req08_ligne_de_reference() {
    let types = [doubled()];
    // Face extérieure du parpaing sur la ligne tracée : tout le mur à gauche (intérieur).
    let w = typed(
        1,
        [0.0, 0.0],
        [5000.0, 0.0],
        Some(CoreReference::CoreExterior),
    );
    let g = level_walls_typed(std::slice::from_ref(&w), &types);
    same_ring(
        &g.layers[0][0].polygons[0],
        &[[0.0, 0.0], [5000.0, 0.0], [5000.0, 200.0], [0.0, 200.0]],
    );
    same_ring(
        &g.pieces[0][0],
        &[[0.0, 0.0], [5000.0, 0.0], [5000.0, 313.0], [0.0, 313.0]],
    );
    // Face intérieure du parpaing : parpaing dehors, doublage dedans.
    let w = typed(
        1,
        [0.0, 0.0],
        [5000.0, 0.0],
        Some(CoreReference::CoreInterior),
    );
    let g = level_walls_typed(&[w], &types);
    assert!(has(&g.layers[0][0].polygons[0], [0.0, -200.0]));
    assert!(has(&g.layers[0][2].polygons[0], [0.0, 113.0]));
    // Sans référence : alignement du mur sur l'épaisseur totale.
    let w = typed(1, [0.0, 0.0], [5000.0, 0.0], None);
    let g = level_walls_typed(&[w], &types);
    assert!(has(&g.pieces[0][0], [0.0, -156.5]));
}

#[test]
fn s03_2_req09_raccord_par_couche() {
    let types = [doubled()];
    let r = Some(CoreReference::CoreExterior);
    let walls = [
        typed(1, [0.0, 0.0], [5000.0, 0.0], r),
        typed(2, [5000.0, 0.0], [5000.0, 4000.0], r),
    ];
    let g = level_walls_typed(&walls, &types);
    // Limites de couches aux décalages 0, 200, 300, 313 : elles se rejoignent sur la diagonale
    // de l'angle, couche par couche.
    let bounds = [0.0, 200.0, 300.0, 313.0];
    for wall in 0..2 {
        for k in 0..3 {
            let poly = &g.layers[wall][k].polygons[0];
            for o in [bounds[k], bounds[k + 1]] {
                assert!(
                    has(poly, [5000.0 - o, o]),
                    "mur {wall} couche {k} : {poly:?}"
                );
            }
        }
    }
    // Parpaing contre parpaing : même arête de raccord.
    assert!(g.layers[0][0].load_bearing && g.layers[1][0].load_bearing);
    assert_eq!(
        g.layers[0][0].material_id.as_deref(),
        Some("concrete_block")
    );
    assert_eq!(g.outline.len(), 1);
}

// --- S03.3 : doublages et accrochage des cloisons -------------------------------------------

use plancraft_geom::{level_linings, snap_end};
use plancraft_model::{Lining, LiningMode, WallSide};

fn glued(n: u128, side: WallSide) -> Lining {
    Lining {
        id: ProjectId::from_u128(n),
        side,
        from: None,
        to: None,
        mode: LiningMode::Glued,
        insulation: 80.0,
        air_gap: None,
        board: 12.5,
    }
}

#[test]
fn s03_3_req05_req06_req07_doublage_contre_la_face() {
    let mut w = wall(1, [0.0, 0.0], [5000.0, 0.0], 200.0);
    w.linings.push(glued(50, WallSide::Left));
    assert_eq!(w.linings[0].thickness(), 92.5);
    let walls = [w];
    let lw = level_walls(&walls);
    let l = level_linings(&walls, &[], &lw, &[]);
    assert_eq!(l.len(), 1);
    same_ring(
        &l[0].polygons[0],
        &[[0.0, 100.0], [5000.0, 100.0], [5000.0, 192.5], [0.0, 192.5]],
    );
    // Couches : isolant contre le mur, plaque dehors.
    assert_eq!(l[0].layers[0].material_id.as_deref(), Some("mineral_wool"));
    assert!(has(&l[0].layers[1].polygons[0], [0.0, 180.0]));
    // Sur ossature : lame d'air, isolant, plaque.
    let framed = Lining {
        mode: LiningMode::Framed,
        insulation: 100.0,
        air_gap: Some(10.0),
        ..glued(51, WallSide::Right)
    };
    assert_eq!(framed.thickness(), 122.5);
    let mut w = wall(1, [0.0, 0.0], [5000.0, 0.0], 200.0);
    w.linings.push(framed);
    let walls = [w];
    let l = level_linings(&walls, &[], &level_walls(&walls), &[]);
    assert!(has(&l[0].polygons[0], [0.0, -222.5]));
    assert_eq!(l[0].layers.len(), 3);
}

#[test]
fn s03_3_req08_le_doublage_suit_le_mur() {
    let mut w = wall(1, [0.0, 500.0], [5000.0, 500.0], 200.0);
    w.linings.push(glued(50, WallSide::Left));
    let walls = [w];
    let l = level_linings(&walls, &[], &level_walls(&walls), &[]);
    assert!(has(&l[0].polygons[0], [0.0, 692.5]));
}

#[test]
fn s03_3_req11_interrompu_au_droit_d_une_baie() {
    let mut w = wall(1, [0.0, 0.0], [5000.0, 0.0], 200.0);
    w.linings.push(glued(50, WallSide::Left));
    let walls = [w];
    let l = level_linings(&walls, &[], &level_walls(&walls), &[vec![[2000.0, 3200.0]]]);
    assert_eq!(l[0].polygons.len(), 2);
    let area: f64 = l[0].polygons.iter().map(|p| signed_area(p)).sum();
    assert!((area - 3800.0 * 92.5).abs() < 1e-3);
}

#[test]
fn s03_3_angle_interieur_raccorde() {
    // Deux murs en L, doublés côté intérieur : pas de recouvrement entre doublages ni avec les murs.
    let mut a = wall(1, [0.0, 0.0], [5000.0, 0.0], 200.0);
    let mut b = wall(2, [5000.0, 0.0], [5000.0, 4000.0], 200.0);
    a.linings.push(glued(50, WallSide::Left));
    b.linings.push(glued(51, WallSide::Left));
    let walls = [a, b];
    let lw = level_walls(&walls);
    let l = level_linings(&walls, &[], &lw, &[]);
    // A s'arrête sur la face intérieure de B (x = 4900) ; B s'arrête sur le doublage de A.
    assert!(has(&l[0].polygons[0], [4900.0, 192.5]));
    assert!(has(&l[1].polygons[0], [4807.5, 192.5]));
    let area = |p: &[Vec<Point>]| p.iter().map(|q| signed_area(q)).sum::<f64>();
    assert!((area(&l[0].polygons) - 4900.0 * 92.5).abs() < 1e-3);
    assert!((area(&l[1].polygons) - (3900.0 - 92.5) * 92.5).abs() < 1e-3);
}

#[test]
fn s03_3_req03_accrochage_a_une_face() {
    let walls = [wall(1, [0.0, 0.0], [5000.0, 0.0], 200.0)];
    let snap = |p, from| snap_end(p, from, &walls, &[], 50.0);
    // À 30 mm de la face haute, tolérance 50 : posé sur la face.
    assert_eq!(
        snap([2500.0, 130.0], [2500.0, 3000.0]),
        Some([2500.0, 100.0])
    );
    assert_eq!(snap([2500.0, 180.0], [2500.0, 3000.0]), None);
    assert_eq!(
        snap([2500.0, -70.0], [2500.0, -3000.0]),
        Some([2500.0, -100.0])
    );
}

/// #535 : l'accrochage garde la direction de la cloison.
#[test]
fn accrochage_sans_changer_la_direction() {
    let walls = [wall(1, [0.0, 0.0], [5000.0, 0.0], 73.0)];
    let snap = |p, from| snap_end(p, from, &walls, &[], 50.0);
    // Dans l'alignement : le bout reste sur l'axe, ou rejoint l'extrémité du mur.
    let next = [9000.0, 0.0];
    assert_eq!(snap([5000.0, 0.0], next), Some([5000.0, 0.0]));
    assert_eq!(snap([5030.0, 0.0], next), Some([5000.0, 0.0]));
    assert_eq!(snap([5060.0, 0.0], next), None);
    // Parallèle, à 20 mm de la face : rien.
    assert_eq!(snap([1000.0, 56.5], [4000.0, 56.5]), None);
    // Oblique à 45° : le bout glisse le long de la cloison jusqu'à la face.
    let q = snap([1056.5, 56.5], [3000.0, 2000.0]).unwrap();
    assert!(
        (q[0] - 1036.5).abs() < 1e-9 && (q[1] - 36.5).abs() < 1e-9,
        "{q:?}"
    );
    // Bout sur l'axe : la face du côté de la cloison, pas celle d'en face.
    assert_eq!(snap([2500.0, 0.0], [2500.0, 3000.0]), Some([2500.0, 36.5]));
    assert_eq!(
        snap([2500.0, 0.0], [2500.0, -3000.0]),
        Some([2500.0, -36.5])
    );
    // Au-delà du bout du mur : pas de face à rejoindre.
    assert_eq!(snap([5200.0, 40.0], [5200.0, 3000.0]), None);
}
