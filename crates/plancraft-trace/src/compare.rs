//! Comparaison de deux projets : murs et ouvertures appariés et écarts (S13.1/REQ-04, REQ-05).
//!
//! - Murs : comparés par l'axe de leur corps (milieu entre leurs faces, quel que soit le côté
//!   tracé). Deux murs se correspondent s'ils sont parallèles (5°), si leurs axes sont à moins
//!   d'une épaisseur l'un de l'autre et s'ils se recouvrent sur au moins la moitié du plus court.
//!   Les paires au plus grand recouvrement passent d'abord, chaque mur sert une fois. Écart :
//!   la plus grande distance entre extrémités homologues de l'axe, ou l'écart d'épaisseur s'il
//!   est plus grand.
//! - Ouvertures : même famille (porte ou fenêtre), centres en plan à moins de la plus grande des
//!   deux largeurs ; les plus proches d'abord. Écart : la distance des centres ou l'écart de
//!   largeur. L'écart de hauteur est rendu à part (un plan ne la donne pas toujours).
//! - Niveaux : le niveau de référence est celui de même altitude, sinon celui de même rang.

use plancraft_geom::WallFrame;
use plancraft_model::{Level, Project, ProjectId, Wall};

use crate::{add, cross, dist, dot, scale, sub, unit, Point};

/// Nature d'un objet apparié.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectKind {
    Wall,
    Opening,
}

/// Objet du projet et son homologue de référence.
#[derive(Debug, Clone, PartialEq)]
pub struct Pair {
    pub kind: ObjectKind,
    pub object_id: ProjectId,
    pub reference_id: ProjectId,
    /// Écart de position (et de cote), en mm.
    pub max_deviation_mm: f64,
    /// Ouvertures : écart de hauteur, en mm.
    pub height_deviation_mm: Option<f64>,
}

/// Résultat de la comparaison.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Comparison {
    pub pairs: Vec<Pair>,
    /// Objets du projet sans homologue.
    pub unmatched_ours: Vec<ProjectId>,
    /// Objets de la référence sans homologue.
    pub unmatched_reference: Vec<ProjectId>,
    /// Plus grand écart des paires (0 sans paire).
    pub max_deviation_mm: f64,
}

/// Axe du corps d'un mur.
pub fn body_axis(w: &Wall, p: &Project) -> [Point; 2] {
    let f = WallFrame::of(w, &p.wall_types);
    let c = (f.lo + f.hi) / 2.0;
    let len = dist(w.start, w.end);
    [f.at(0.0, c), f.at(len, c)]
}

struct WallInfo {
    id: ProjectId,
    axis: [Point; 2],
    thickness: f64,
}

struct OpeningInfo {
    id: ProjectId,
    window: bool,
    center: Point,
    width: f64,
    height: f64,
}

fn walls_of(level: &Level, p: &Project) -> Vec<WallInfo> {
    level
        .walls
        .iter()
        .map(|w| {
            let f = WallFrame::of(w, &p.wall_types);
            WallInfo {
                id: w.id,
                axis: body_axis(w, p),
                thickness: f.hi - f.lo,
            }
        })
        .collect()
}

fn openings_of(level: &Level, p: &Project) -> Vec<OpeningInfo> {
    let mut out = Vec::new();
    for w in &level.walls {
        let f = WallFrame::of(w, &p.wall_types);
        let c = (f.lo + f.hi) / 2.0;
        for o in &w.openings {
            out.push(OpeningInfo {
                id: o.id,
                window: o.kind.is_window(),
                center: f.at(o.offset + o.width / 2.0, c),
                width: o.width,
                height: o.height,
            });
        }
    }
    out
}

fn wall_pair(a: &WallInfo, b: &WallInfo) -> Option<(f64, f64)> {
    let da = unit(sub(a.axis[1], a.axis[0]));
    let db = unit(sub(b.axis[1], b.axis[0]));
    if cross(da, db).abs() > 5f64.to_radians().sin() {
        return None;
    }
    let la = dist(a.axis[0], a.axis[1]);
    let lb = dist(b.axis[0], b.axis[1]);
    let mid_b = scale(add(b.axis[0], b.axis[1]), 0.5);
    let lateral = cross(da, sub(mid_b, a.axis[0])).abs();
    if lateral > a.thickness.max(b.thickness).max(50.0) {
        return None;
    }
    let (t1, t2) = {
        let (x, y) = (
            dot(sub(b.axis[0], a.axis[0]), da),
            dot(sub(b.axis[1], a.axis[0]), da),
        );
        (x.min(y), x.max(y))
    };
    let overlap = t2.min(la) - t1.max(0.0);
    if overlap < 0.5 * la.min(lb) {
        return None;
    }
    let direct = dist(a.axis[0], b.axis[0]).max(dist(a.axis[1], b.axis[1]));
    let reversed = dist(a.axis[0], b.axis[1]).max(dist(a.axis[1], b.axis[0]));
    let dev = direct.min(reversed).max((a.thickness - b.thickness).abs());
    Some((overlap / la.max(lb).max(1e-9), dev))
}

fn reference_level<'a>(ours: &Project, level: &Level, reference: &'a Project) -> Option<&'a Level> {
    reference
        .levels
        .iter()
        .find(|r| (r.elevation - level.elevation).abs() < 1.0)
        .or_else(|| {
            let i = ours.levels.iter().position(|l| l.id == level.id)?;
            reference.levels.get(i)
        })
}

fn round(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

/// Compare `ours` à `reference`, sur le niveau `level_id` (tous les niveaux si `None`).
pub fn compare(ours: &Project, reference: &Project, level_id: Option<ProjectId>) -> Comparison {
    let mut out = Comparison::default();
    let mut reference_seen = Vec::new();
    for level in ours
        .levels
        .iter()
        .filter(|l| level_id.is_none_or(|id| l.id == id))
    {
        let ref_level = reference_level(ours, level, reference);
        if let Some(r) = ref_level {
            reference_seen.push(r.id);
        }
        let (ref_walls, ref_openings) = match ref_level {
            Some(r) => (walls_of(r, reference), openings_of(r, reference)),
            None => (Vec::new(), Vec::new()),
        };
        compare_level(
            &walls_of(level, ours),
            &ref_walls,
            &openings_of(level, ours),
            &ref_openings,
            &mut out,
        );
    }
    if level_id.is_none() {
        // Niveaux de référence sans homologue : tout leur contenu manque.
        for r in reference
            .levels
            .iter()
            .filter(|r| !reference_seen.contains(&r.id))
        {
            out.unmatched_reference
                .extend(walls_of(r, reference).iter().map(|w| w.id));
            out.unmatched_reference
                .extend(openings_of(r, reference).iter().map(|o| o.id));
        }
    }
    out.max_deviation_mm = round(
        out.pairs
            .iter()
            .map(|p| p.max_deviation_mm)
            .fold(0.0, f64::max),
    );
    out
}

fn compare_level(
    ours: &[WallInfo],
    refs: &[WallInfo],
    our_openings: &[OpeningInfo],
    ref_openings: &[OpeningInfo],
    out: &mut Comparison,
) {
    let mut cands = Vec::new();
    for (i, a) in ours.iter().enumerate() {
        for (j, b) in refs.iter().enumerate() {
            if let Some((ratio, dev)) = wall_pair(a, b) {
                cands.push((ratio, dev, i, j));
            }
        }
    }
    cands.sort_by(|x, y| y.0.total_cmp(&x.0).then(x.1.total_cmp(&y.1)));
    let (mut used_a, mut used_b) = (vec![false; ours.len()], vec![false; refs.len()]);
    for (_, dev, i, j) in cands {
        if used_a[i] || used_b[j] {
            continue;
        }
        used_a[i] = true;
        used_b[j] = true;
        out.pairs.push(Pair {
            kind: ObjectKind::Wall,
            object_id: ours[i].id,
            reference_id: refs[j].id,
            max_deviation_mm: round(dev),
            height_deviation_mm: None,
        });
    }
    out.unmatched_ours.extend(
        ours.iter()
            .zip(&used_a)
            .filter(|(_, u)| !**u)
            .map(|(w, _)| w.id),
    );
    out.unmatched_reference.extend(
        refs.iter()
            .zip(&used_b)
            .filter(|(_, u)| !**u)
            .map(|(w, _)| w.id),
    );

    let mut cands = Vec::new();
    for (i, a) in our_openings.iter().enumerate() {
        for (j, b) in ref_openings.iter().enumerate() {
            let d = dist(a.center, b.center);
            if a.window == b.window && d <= a.width.max(b.width) {
                cands.push((d, i, j));
            }
        }
    }
    cands.sort_by(|x, y| x.0.total_cmp(&y.0));
    let (mut used_a, mut used_b) = (
        vec![false; our_openings.len()],
        vec![false; ref_openings.len()],
    );
    for (d, i, j) in cands {
        if used_a[i] || used_b[j] {
            continue;
        }
        used_a[i] = true;
        used_b[j] = true;
        let (a, b) = (&our_openings[i], &ref_openings[j]);
        out.pairs.push(Pair {
            kind: ObjectKind::Opening,
            object_id: a.id,
            reference_id: b.id,
            max_deviation_mm: round(d.max((a.width - b.width).abs())),
            height_deviation_mm: Some(round((a.height - b.height).abs())),
        });
    }
    out.unmatched_ours.extend(
        our_openings
            .iter()
            .zip(&used_a)
            .filter(|(_, u)| !**u)
            .map(|(o, _)| o.id),
    );
    out.unmatched_reference.extend(
        ref_openings
            .iter()
            .zip(&used_b)
            .filter(|(_, u)| !**u)
            .map(|(o, _)| o.id),
    );
}
