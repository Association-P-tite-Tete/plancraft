//! Index spatial des éléments d'un niveau (REQ-14) : éléments visibles et élément survolé sans
//! parcourir toute la scène.

use rstar::primitives::{GeomWithData, Rectangle};
use rstar::{RTree, AABB};

use crate::dimension::{DIMENSION_END, DIMENSION_START};
use crate::scene::{contains, plain_category, segment_distance, Item, Point, Scene, Shape};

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
    /// dont la forme contient le point ou passe assez près. À l'intérieur d'un meuble ou d'un
    /// appareil posé dans une pièce, c'est lui, et non le fond de la pièce : le plus petit gagne.
    pub fn pick(&self, scene: &Scene, p: Point, tolerance: f64) -> Option<usize> {
        let area = AABB::from_corners(
            [p[0] - tolerance, p[1] - tolerance],
            [p[0] + tolerance, p[1] + tolerance],
        );
        let near: Vec<usize> = self
            .tree
            .locate_in_envelope_intersecting(area)
            .map(|e| e.data)
            .filter(|&i| !scene.items[i].object_id.is_nil())
            .filter(|&i| !bounds(&scene.items[i]))
            .collect();
        let direct = near
            .iter()
            .copied()
            .filter(|&i| hit(&scene.items[i].shape, p, tolerance))
            .max();
        if direct.is_some_and(|i| !ground(&scene.items[i])) {
            return direct;
        }
        near.into_iter()
            .filter(|&i| placed(&scene.items[i]) && inside(&scene.items[i].shape, p))
            .min_by(|&a, &b| {
                area_of(&scene.items[a])
                    .total_cmp(&area_of(&scene.items[b]))
                    .then(b.cmp(&a))
            })
            .or(direct)
    }
}

/// Bornes du dessin d'une cote : rien n'est tracé là, rien ne s'y touche.
fn bounds(item: &Item) -> bool {
    [DIMENSION_START, DIMENSION_END].contains(&item.category.as_str())
}

/// Fond d'une pièce ou d'un plancher : ce qui est posé dessus passe avant.
pub(crate) fn ground(item: &Item) -> bool {
    matches!(
        plain_category(&item.category),
        "room" | "room_not_closed" | "slab" | "floor_layout"
    )
}

/// Meuble ou appareil dessiné par ses seuls contours.
fn placed(item: &Item) -> bool {
    let c = plain_category(&item.category);
    matches!(
        c,
        "furniture"
            | "plumbing"
            | "cabinet"
            | "cabinet_wall"
            | "worktop"
            | "appliance"
            | "appliance_wall"
            | "hvac"
    ) || c.starts_with("electrical")
}

/// Le contour fermé `shape` entoure-t-il `p` ?
fn inside(shape: &Shape, p: Point) -> bool {
    let pts = shape.points();
    match (pts.first(), pts.last()) {
        (Some(a), Some(b)) if pts.len() > 3 => {
            (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-6 && contains(pts, p)
        }
        _ => false,
    }
}

fn area_of(item: &Item) -> f64 {
    let b = item.bbox();
    (b[2] - b[0]) * (b[3] - b[1])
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
