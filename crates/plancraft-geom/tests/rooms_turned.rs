//! Ticket #772 : une cloison ou un mur qui s'arrête sur un mur de biais ferme toujours sa pièce.

use plancraft_geom::rooms::{region_area, room_regions};
use plancraft_geom::signed_area;
use plancraft_geom::slabs::footprint;
use plancraft_model::{ProjectId, Wall, WallAlignment};

type Point = [f64; 2];

fn wall(n: u128, a: Point, b: Point) -> Wall {
    Wall {
        id: ProjectId::from_u128(n),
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
        shape: None,
        contact: Default::default(),
        photos: Default::default(),
    }
}

/// Maison de 9,6 × 7,6 m dedans, garage de 3,8 × 5,6 m accolé à un mur sans toucher ses angles.
const LINES: [(Point, Point); 7] = [
    ([100.0, 100.0], [9900.0, 100.0]),
    ([9900.0, 100.0], [9900.0, 7900.0]),
    ([9900.0, 7900.0], [100.0, 7900.0]),
    ([100.0, 7900.0], [100.0, 100.0]),
    ([9900.0, 1100.0], [13_900.0, 1100.0]),
    ([13_900.0, 1100.0], [13_900.0, 6900.0]),
    ([13_900.0, 6900.0], [9900.0, 6900.0]),
];

/// Tournée de n'importe quel angle, coordonnées exactes ou arrondies au centième comme par
/// `edit.rotate`, la maison garde ses deux pièces, leurs surfaces et leurs quatre angles.
#[test]
fn une_maison_tournee_garde_ses_pieces() {
    for deg in 0..360 {
        let (s, c) = (deg as f64 + 0.37).to_radians().sin_cos();
        for step in [None, Some(100.0)] {
            let at = |q: Point| {
                let q = [q[0] * c - q[1] * s, q[0] * s + q[1] * c];
                q.map(|v| step.map_or(v, |k| (v * k).round() / k))
            };
            let walls: Vec<Wall> = (LINES.iter().enumerate())
                .map(|(k, (a, b))| wall(k as u128 + 1, at(*a), at(*b)))
                .collect();
            let rooms = room_regions(&walls, &[]);
            let mut areas: Vec<f64> = rooms.iter().map(|r| region_area(r) / 1e6).collect();
            areas.sort_by(f64::total_cmp);
            assert_eq!(rooms.len(), 2, "{deg}°, arrondi {step:?}");
            assert!((areas[0] - 3.8 * 5.6).abs() < 1e-3, "{deg}° : {areas:?}");
            assert!((areas[1] - 9.6 * 7.6).abs() < 1e-3, "{deg}° : {areas:?}");
            let corners: Vec<usize> = rooms.iter().map(|r| r[0].len()).collect();
            assert_eq!(corners, [4, 4], "{deg}°, arrondi {step:?}");
        }
    }
}

/// Quatre murs de biais d'épaisseurs différentes, qui ne se rejoignent pas tous à leurs bouts : l'emprise
/// suit les mêmes bords que la pièce, elle ne garde aucune fente entre deux murs.
#[test]
fn l_emprise_suit_les_bords_des_pieces() {
    let walls: Vec<Wall> = [
        ([0.0, 0.0], [-6231.179, 6920.426], 200.0),
        ([8485.281, 8485.281], [2254.102, 15405.707], 200.0),
        ([0.0, 0.0], [8485.281, 8485.281], 300.0),
        ([-6030.44, 6697.482], [2454.841, 15182.763], 365.0),
    ]
    .into_iter()
    .zip(1..)
    .map(|((a, b, thickness), n)| Wall {
        thickness,
        ..wall(n, a, b)
    })
    .collect();
    let rooms = room_regions(&walls, &[]);
    assert_eq!(rooms.len(), 1);
    let rings = footprint(&walls, &[]);
    assert_eq!(rings.len(), 1, "{rings:?}");
    // Pièce, plus les quatre murs autour.
    let net = signed_area(&rings[0]).abs() - region_area(&rooms[0]);
    assert!((net / 1e6 - 11.632).abs() < 1e-3, "{net}");
}
