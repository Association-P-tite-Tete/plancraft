//! Plan de toiture (S24.23) : tous les toits du projet vus de dessus, quel que soit leur niveau,
//! sur les murs qu'ils couvrent, en gris.

use plancraft_geom::roof::{level_roofs, RoofGeometry};
use plancraft_model::{Level, Project, ProjectId, Wall};

use crate::model::{fingerprint, roof_items, slope_items, SlopeUnit};
use crate::scene::{Item, Scene, Shape};

/// Contour des murs couverts, sans identifiant : un repère, pas un objet à choisir.
fn covered_walls(
    p: &Project,
    level: &Level,
    own: &[RoofGeometry],
    higher: &[RoofGeometry],
) -> Vec<Item> {
    let walls: Vec<Wall> = level
        .walls
        .iter()
        .filter(|w| {
            let m = [(w.start[0] + w.end[0]) / 2.0, (w.start[1] + w.end[1]) / 2.0];
            own.iter().any(|g| g.covers(m)) && !higher.iter().any(|g| g.covers(m))
        })
        .cloned()
        .collect();
    plancraft_geom::level_walls_typed(&walls, &p.wall_types)
        .outline
        .into_iter()
        .map(|mut ring| {
            ring.extend(ring.first().copied());
            Item {
                text: None,
                object_id: ProjectId::nil(),
                level_id: level.id,
                category: "wall".into(),
                version: fingerprint(&ring),
                shape: Shape::Polyline(ring),
                layers: Vec::new(),
                stroke: true,
            }
        })
        .collect()
}

/// Scène du plan de toiture, du toit le plus bas au plus haut, rangée au niveau `shown` de la vue.
pub fn scene(p: &Project, shown: Option<ProjectId>) -> Scene {
    let mut levels: Vec<(&Level, Vec<RoofGeometry>)> = p
        .levels
        .iter()
        .map(|l| (l, level_roofs(p, l)))
        .filter(|(_, roofs)| !roofs.is_empty())
        .collect();
    let height =
        |roofs: &[RoofGeometry]| roofs.iter().map(|g| g.ridge[0][2]).fold(f64::MIN, f64::max);
    levels.sort_by(|a, b| height(&a.1).total_cmp(&height(&b.1)));
    let mut items = Vec::new();
    for (i, (level, own)) in levels.iter().enumerate() {
        let higher: Vec<RoofGeometry> = levels[i + 1..]
            .iter()
            .flat_map(|(_, r)| r.clone())
            .collect();
        items.extend(covered_walls(p, level, own, &higher));
    }
    for (level, own) in &levels {
        items.extend(roof_items(p, level));
        items.extend(
            own.iter()
                .flat_map(|g| slope_items(g, level.id, SlopeUnit::Both)),
        );
    }
    if let Some(id) = shown {
        items.iter_mut().for_each(|it| it.level_id = id);
    }
    Scene {
        items,
        ..Default::default()
    }
}
