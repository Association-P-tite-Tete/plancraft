//! Index spatial des éléments d'un niveau (REQ-14) : éléments visibles et élément survolé sans
//! parcourir toute la scène.

use rstar::primitives::{GeomWithData, Rectangle};
use rstar::{RTree, AABB};

use crate::scene::{contains, segment_distance, Point, Scene, Shape};

type Entry = GeomWithData<Rectangle<[f64; 2]>, usize>;

/// Arbre R* des rectangles englobants, valeur = indice de l'élément dans la scène.
pub struct SpatialIndex {
    tree: RTree<Entry>,
}

impl SpatialIndex {
    /// Index des éléments `indices` de la scène.
    pub fn new(scene: &Scene, indices: impl Iterator<Item = usize>) -> Self {
        let entries = indices
            .map(|i| {
                let b = scene.items[i].bbox();
                GeomWithData::new(Rectangle::from_corners([b[0], b[1]], [b[2], b[3]]), i)
            })
            .collect();
        Self {
            tree: RTree::bulk_load(entries),
        }
    }

    pub fn len(&self) -> usize {
        self.tree.size()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Éléments dont le rectangle touche `bbox`, triés par indice (ordre de dessin stable).
    pub fn visible(&self, bbox: [f64; 4]) -> Vec<usize> {
        let area = AABB::from_corners([bbox[0], bbox[1]], [bbox[2], bbox[3]]);
        let mut v: Vec<usize> = self
            .tree
            .locate_in_envelope_intersecting(area)
            .map(|e| e.data)
            .collect();
        v.sort_unstable();
        v
    }

    /// Élément sous le point `p`, à `tolerance` mm près : le plus récent (indice le plus grand)
    /// dont la forme contient le point ou passe assez près.
    pub fn pick(&self, scene: &Scene, p: Point, tolerance: f64) -> Option<usize> {
        let area = AABB::from_corners(
            [p[0] - tolerance, p[1] - tolerance],
            [p[0] + tolerance, p[1] + tolerance],
        );
        self.tree
            .locate_in_envelope_intersecting(area)
            .map(|e| e.data)
            .filter(|&i| !scene.items[i].object_id.is_nil())
            .filter(|&i| hit(&scene.items[i].shape, p, tolerance))
            .max()
    }
}

fn hit(shape: &Shape, p: Point, tolerance: f64) -> bool {
    let pts = shape.points();
    let near = |closed: bool| {
        let n = pts.len();
        let edges = if closed { n } else { n.saturating_sub(1) };
        (0..edges).any(|i| segment_distance(p, pts[i], pts[(i + 1) % n]) <= tolerance)
    };
    match shape {
        Shape::Polygon(poly) => contains(poly, p) || near(true),
        Shape::Polyline(_) => near(false),
    }
}
