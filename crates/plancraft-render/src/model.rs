//! Traduction du modèle en scène de vue plan (S03.1 pour les murs).

use plancraft_model::{Project, ProjectId};

use crate::scene::{Item, Point, Scene, Shape};

/// Scène de tous les niveaux du projet : pour chaque niveau, les morceaux de murs (remplis, sans
/// contour), puis le contour d'ensemble des murs raccordés (identifiant nul, non sélectionnable).
pub fn plan_scene(p: &Project) -> Scene {
    let mut items = Vec::new();
    for level in &p.levels {
        let geom = plancraft_geom::level_walls(&level.walls);
        for (wall, pieces) in level.walls.iter().zip(&geom.pieces) {
            for piece in pieces {
                items.push(Item {
                    object_id: wall.id,
                    level_id: level.id,
                    category: "wall".into(),
                    version: fingerprint(piece),
                    shape: Shape::Polygon(piece.clone()),
                    // Composition des murs : S03.2 (une couche hachurée par matériau).
                    layers: Vec::new(),
                    stroke: false,
                });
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
