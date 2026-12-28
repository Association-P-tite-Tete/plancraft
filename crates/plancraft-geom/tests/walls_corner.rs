//! Angle dont les murs ne finissent pas au même point : un mur tracé quelques centimètres trop long, ou
//! trop court, ferme quand même la pièce.

use plancraft_geom::rooms::{region_area, room_regions};
use plancraft_geom::slabs::{area, footprint};
use plancraft_model::{ProjectId, Wall, WallAlignment};

type Point = [f64; 2];

fn wall(n: u128, a: Point, b: Point, thickness: f64) -> Wall {
    Wall {
        id: ProjectId::from_u128(n),
        start: a,
        end: b,
        thickness,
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

/// Maison de 8 × 8 m à l'axe dont l'angle haut gauche est mal fini : le mur gauche dépasse de `up`, le mur du
/// haut de `left`.
fn house(up: f64, left: f64, [side, top]: [f64; 2], deg: f64) -> Vec<Wall> {
    let (s, c) = deg.to_radians().sin_cos();
    let at = |x: f64, y: f64| [x * c - y * s, x * s + y * c];
    vec![
        wall(1, at(0.0, 0.0), at(0.0, 8000.0 + up), side),
        wall(2, at(8000.0, 0.0), at(8000.0, 8000.0), 200.0),
        wall(3, at(0.0, 0.0), at(8000.0, 0.0), 200.0),
        wall(4, at(8000.0, 8000.0), at(-left, 8000.0), top),
    ]
}

/// L'angle est le même que si les deux murs finissaient sur leurs axes, quel que soit l'ordre des murs.
#[test]
fn un_mur_qui_depasse_ferme_son_angle() {
    for t in [[200.0, 200.0], [300.0, 200.0], [200.0, 365.0]] {
        for deg in [0.0, 17.0, 90.0, 213.4] {
            let exact = |w: &[Wall]| {
                (
                    region_area(&room_regions(w, &[])[0]),
                    area(&footprint(w, &[])),
                )
            };
            let good = exact(&house(0.0, 0.0, t, deg));
            for up in [0.0, 0.5, 5.0, 20.0, 60.0, 100.0] {
                for left in [0.0, 0.5, 5.0, 20.0, 60.0, 100.0] {
                    let mut walls = house(up, left, t, deg);
                    for _ in 0..4 {
                        walls.rotate_left(1);
                        let case = format!("{t:?} {deg}° {up} {left}");
                        let rooms = room_regions(&walls, &[]);
                        assert_eq!(rooms.len(), 1, "{case}");
                        let found = exact(&walls);
                        assert!(
                            (found.0 - good.0).abs() < 100.0,
                            "{case} {found:?} {good:?}"
                        );
                        assert!(
                            (found.1 - good.1).abs() < 100.0,
                            "{case} {found:?} {good:?}"
                        );
                    }
                }
            }
        }
    }
}

/// Plus long que l'épaisseur du mur, le bout qui dépasse reste dessiné : l'autre mur s'arrête à sa face.
#[test]
fn un_mur_qui_traverse_reste_entier() {
    let walls = house(400.0, 0.0, [200.0, 200.0], 0.0);
    let rooms = room_regions(&walls, &[]);
    assert_eq!(rooms.len(), 1);
    assert_eq!(region_area(&rooms[0]), 7800.0 * 7800.0);
    assert_eq!(
        area(&footprint(&walls, &[])),
        8200.0 * 8200.0 + 200.0 * 300.0
    );
}

/// Deux cloisons dont les bouts se mêlent sur un mur qui passe s'arrêtent toutes deux à sa face.
#[test]
fn deux_bouts_sur_un_mur_qui_passe() {
    let mut walls = house(0.0, 0.0, [200.0, 200.0], 0.0);
    walls.push(wall(5, [4000.0, 4000.0], [30.0, 4000.0], 100.0));
    walls.push(wall(6, [2000.0, 6000.0], [10.0, 4010.0], 100.0));
    walls.push(wall(7, [2000.0, 6000.0], [4000.0, 4000.0], 100.0));
    assert_eq!(room_regions(&walls, &[]).len(), 2);
}
