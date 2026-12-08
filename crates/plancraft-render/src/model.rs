//! Traduction du modèle en scène de vue plan (S03.1 pour les murs, S03.3 pour les doublages).

use plancraft_model::{Project, ProjectId};

use crate::scene::{Item, Layer, Point, Scene, Shape};

/// Scène de tous les niveaux du projet : pour chaque niveau, les morceaux de murs (remplis, sans
/// contour), les doublages (contour tracé), puis le contour d'ensemble des murs raccordés (identifiant nul, non sélectionnable).
pub fn plan_scene(p: &Project) -> Scene {
    let mut items = Vec::new();
    for level in &p.levels {
        let geom = plancraft_geom::level_walls_typed(&level.walls, &p.wall_types);
        for ((wall, pieces), layers) in level.walls.iter().zip(&geom.pieces).zip(&geom.layers) {
            // Couches hachurées selon leur matériau (S03.2) ; un mur simple n'a pas de hachure.
            let hatched = hatched_layers(layers);
            // Empreinte des couches : un type modifié refait le pavage même à contour égal.
            let layers_fp = layers_fingerprint(&hatched);
            for (k, piece) in pieces.iter().enumerate() {
                items.push(Item {
                    object_id: wall.id,
                    level_id: level.id,
                    category: "wall".into(),
                    version: fingerprint(piece) ^ layers_fp,
                    shape: Shape::Polygon(piece.clone()),
                    // Les couches vont avec le premier morceau (elles couvrent tous les morceaux).
                    layers: if k == 0 { hatched.clone() } else { Vec::new() },
                    stroke: false,
                });
            }
        }
        // Doublages (S03.3) : contour tracé, isolant hachuré ; ils suivent leur mur hôte.
        if level.walls.iter().any(|w| !w.linings.is_empty()) {
            for s in plancraft_geom::level_linings(&level.walls, &p.wall_types, &geom, &[]) {
                let lining = &level.walls[s.wall].linings[s.lining];
                let hatched = hatched_layers(&s.layers);
                let layers_fp = layers_fingerprint(&hatched);
                for (k, piece) in s.polygons.iter().enumerate() {
                    items.push(Item {
                        object_id: lining.id,
                        level_id: level.id,
                        category: "lining".into(),
                        version: fingerprint(piece) ^ layers_fp,
                        shape: Shape::Polygon(piece.clone()),
                        layers: if k == 0 { hatched.clone() } else { Vec::new() },
                        stroke: true,
                    });
                }
            }
        }
        for ring in &geom.outline {
            let mut closed = ring.clone();
            if let Some(first) = ring.first() {
                closed.push(*first);
            }
            items.push(Item {
                object_id: ProjectId::nil(),
                level_id: level.id,
                category: "wall".into(),
                version: fingerprint(ring),
                shape: Shape::Polyline(closed),
                layers: Vec::new(),
                stroke: true,
            });
        }
    }
    Scene { items }
}

/// Couches hachurées selon leur matériau ; les matériaux sans hachure sont omis.
fn hatched_layers(layers: &[plancraft_geom::LayerShape]) -> Vec<Layer> {
    layers
        .iter()
        .filter_map(|l| {
            let hatch = l.material_id.as_deref().and_then(hatch_family)?;
            Some(l.polygons.iter().map(move |poly| Layer {
                polygon: poly.clone(),
                material: hatch.to_owned(),
            }))
        })
        .flatten()
        .collect()
}

fn layers_fingerprint(hatched: &[Layer]) -> u64 {
    hatched.iter().fold(0u64, |h, l| {
        h.rotate_left(5) ^ fingerprint(&l.polygon) ^ fingerprint_str(&l.material)
    })
}

fn fingerprint_str(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Famille de hachure d'un matériau de couche ; `None` sans hachure (plâtre, enduit, air).
fn hatch_family(material_id: &str) -> Option<&'static str> {
    plancraft_commands::walltype::material(material_id)?
        .hatch
        .as_deref()
}

/// Empreinte d'une forme (FNV-1a des coordonnées) : le pavage en cache est refait quand la
/// géométrie change, y compris par un raccord avec un mur voisin.
fn fingerprint(points: &[Point]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for p in points {
        for v in p {
            for b in v.to_bits().to_le_bytes() {
                h ^= u64::from(b);
                h = h.wrapping_mul(0x0100_0000_01b3);
            }
        }
    }
    h
}
