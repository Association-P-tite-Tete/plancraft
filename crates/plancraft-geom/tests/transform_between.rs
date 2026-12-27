//! `Transform::between` : isométrie entre deux états des mêmes segments.

use plancraft_geom::transform::Transform;

type Segment = [[f64; 2]; 2];

const HOUSE: [Segment; 3] = [
    [[0.0, 0.0], [9000.0, 0.0]],
    [[9000.0, 0.0], [9000.0, 5000.0]],
    [[9000.0, 5000.0], [0.0, 5000.0]],
];

fn moved(t: &Transform, reversed: bool) -> Vec<(Segment, Segment)> {
    let image = |[a, b]: Segment| {
        let (a, b) = (t.point(a), t.point(b));
        if reversed {
            [b, a]
        } else {
            [a, b]
        }
    };
    HOUSE.iter().map(|&s| (s, image(s))).collect()
}

#[test]
fn retrouve_le_mouvement() {
    for (t, reversed) in [
        (Transform::translation([1234.5, -80.0]), false),
        (Transform::rotation([400.0, 900.0], 90.0), false),
        (Transform::rotation([400.0, 900.0], 180.0), false),
        (Transform::rotation([400.0, 900.0], 33.3), false),
        (Transform::rotation([400.0, 900.0], 33.3), true),
        (Transform::mirror([0.0, 0.0], [10.0, 7.0]).unwrap(), true),
        (Transform::mirror([0.0, 0.0], [10.0, 7.0]).unwrap(), false),
    ] {
        let fits = Transform::between(&moved(&t, reversed), 0.1);
        assert_eq!(fits.len(), 1);
        let found = fits[0];
        assert_eq!(found.is_reflection(), t.is_reflection());
        let (a, b) = (found.point([3000.0, 2000.0]), t.point([3000.0, 2000.0]));
        assert!((a[0] - b[0]).hypot(a[1] - b[1]) < 0.05, "{a:?} {b:?}");
    }
}

/// Un segment resté en place, ou un segment nul : pas de mouvement d'un bloc.
#[test]
fn refuse_un_mouvement_partiel() {
    let mut s = moved(&Transform::translation([500.0, 0.0]), false);
    s[1].1 = s[1].0;
    assert_eq!(Transform::between(&s, 0.1), []);
    assert_eq!(Transform::between(&[], 0.1), []);
    let point = [[1.0, 1.0], [1.0, 1.0]];
    assert_eq!(Transform::between(&[(point, point)], 0.1), []);
}

/// Deux segments parallèles égaux : un déplacement et une symétrie les portent au même endroit.
#[test]
fn deux_paralleles_ambigus() {
    let t = Transform::translation([500.0, 0.0]);
    let pair = [
        [[0.0, 0.0], [0.0, 8000.0]],
        [[12000.0, 0.0], [12000.0, 8000.0]],
    ];
    let s = pair.map(|[a, b]| ([a, b], [t.point(a), t.point(b)]));
    let fits = Transform::between(&s, 0.1);
    assert_eq!(fits.len(), 2);
    assert!(fits[0].is_translation() && fits[1].is_reflection());
}
