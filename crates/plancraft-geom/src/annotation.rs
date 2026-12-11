//! Cotes manuelles et repères d'altitude (S07.2).
//!
//! Une cote manuelle n'enregistre que ses accroches : un point d'un objet (`object_id` et `ref`)
//! ou un point libre. Valeur et position sont recalculées à chaque lecture depuis les objets
//! (REQ-04) ; un point libre ne bouge pas (REQ-06). Une accroche dont l'objet n'existe plus ne se
//! résout pas : la commande qui a supprimé l'objet supprime aussi la cote (REQ-05).

use plancraft_model::{
    Anchor, AnchorRef, DimensionOrientation, DimensionStyle, Level, LevelMark, ManualDimension,
    ManualDimensionKind, Project, ProjectId, Wall,
};

use crate::dimension::{
    add, chain_dimensions, label, len, place_labels, readable, sizes, text_width, Chain, Dimension,
    DimensionArc, DimensionKind, Dimensions, Label, Mark, Stop,
};
use crate::elevation::altitude;
use crate::{dot, Point, WallFrame};

/// Rayon d'une cote angulaire sans décalage, en mm papier.
const DEFAULT_ARC_MM: f64 = 10.0;

/// Vue où se résolvent les accroches : niveau en plan (objets et points), élévation (points
/// libres `[u, z]` seulement).
#[derive(Debug, Clone, Copy)]
pub enum Place<'a> {
    Plan(&'a Level),
    Elevation,
}

/// Mur et, pour une ouverture, l'ouverture visés par `id` sur le niveau.
fn wall_of(level: &Level, id: ProjectId) -> Option<(usize, &Wall, Option<usize>)> {
    level.walls.iter().enumerate().find_map(|(i, w)| {
        if w.id == id {
            return Some((i, w, None));
        }
        w.openings
            .iter()
            .position(|o| o.id == id)
            .map(|k| (i, w, Some(k)))
    })
}

/// Point d'une accroche dans la vue, s'il existe encore.
pub fn anchor_point(p: &Project, place: Place, a: &Anchor) -> Option<Point> {
    if let Some(pt) = a.point {
        return Some(pt);
    }
    let id = a.object_id?;
    let Place::Plan(level) = place else {
        return None;
    };
    if let Some((i, w, opening)) = wall_of(level, id) {
        let f = WallFrame::of(w, &p.wall_types);
        let l = w.length();
        if let Some(k) = opening {
            let o = &w.openings[k];
            let t = match a.reference {
                Some(AnchorRef::Start) => o.offset,
                Some(AnchorRef::End) => o.offset + o.width,
                _ => o.offset + o.width / 2.0,
            };
            return Some(f.at(t, (f.lo + f.hi) / 2.0));
        }
        let corner = |t: f64, o: f64| -> Point {
            let q = f.at(t, o);
            // Coin réel du mur raccordé : sommet de son contour le plus proche.
            let lw = crate::level_walls_typed(&level.walls, &p.wall_types);
            lw.pieces
                .get(i)
                .into_iter()
                .flatten()
                .flatten()
                .copied()
                .filter(|v| len(*v, q) <= (f.hi - f.lo).max(1.0) * 1.5)
                .min_by(|a, b| len(*a, q).total_cmp(&len(*b, q)))
                .unwrap_or(q)
        };
        return Some(match a.reference {
            Some(AnchorRef::Start) => w.start,
            Some(AnchorRef::End) => w.end,
            Some(AnchorRef::StartLeft) => corner(0.0, f.hi),
            Some(AnchorRef::StartRight) => corner(0.0, f.lo),
            Some(AnchorRef::EndLeft) => corner(l, f.hi),
            Some(AnchorRef::EndRight) => corner(l, f.lo),
            _ => [(w.start[0] + w.end[0]) / 2.0, (w.start[1] + w.end[1]) / 2.0],
        });
    }
    if let Some(s) = level.slabs.iter().find(|s| s.id == id) {
        return centroid(s.polygon.first()?);
    }
    if let Some(r) = level.rooms.iter().find(|r| r.id == id) {
        return centroid(r.polygon.first()?);
    }
    None
}

fn centroid(ring: &[Point]) -> Option<Point> {
    let n = ring.len() as f64;
    (n > 0.0).then(|| {
        [
            ring.iter().map(|q| q[0]).sum::<f64>() / n,
            ring.iter().map(|q| q[1]).sum::<f64>() / n,
        ]
    })
}

/// Ligne tracée du mur visé par une accroche (cote angulaire).
fn anchor_wall(place: Place, a: &Anchor) -> Option<(Point, Point)> {
    let Place::Plan(level) = place else {
        return None;
    };
    let (_, w, opening) = wall_of(level, a.object_id?)?;
    opening.is_none().then_some((w.start, w.end))
}

/// Altitude visée par un repère : dessus du plancher du niveau pour un point en plan, haut d'un
/// mur, allège ou linteau d'une ouverture, dessus d'un plancher ; `z` en élévation.
pub fn mark_elevation(place: Place, a: &Anchor) -> Option<f64> {
    let level = match place {
        Place::Elevation => return a.point.map(|q| q[1]),
        Place::Plan(level) => level,
    };
    let Some(id) = a.object_id else {
        return a.point.map(|_| level.elevation);
    };
    if let Some((_, w, opening)) = wall_of(level, id) {
        return Some(match (opening, a.reference) {
            (Some(k), Some(AnchorRef::Head)) => level.elevation + w.openings[k].head_height(),
            (Some(k), _) => level.elevation + w.openings[k].sill,
            (None, Some(AnchorRef::Top)) => level.elevation + w.height,
            (None, _) => level.elevation,
        });
    }
    if let Some(s) = level.slabs.iter().find(|s| s.id == id) {
        return Some(s.top(level));
    }
    level
        .rooms
        .iter()
        .any(|r| r.id == id)
        .then_some(level.elevation)
}

/// Toutes les accroches de la cote se résolvent encore.
pub fn resolves(p: &Project, place: Place, d: &ManualDimension) -> bool {
    match d.kind {
        ManualDimensionKind::Angular => d.anchors.iter().all(|a| anchor_wall(place, a).is_some()),
        _ => d
            .anchors
            .iter()
            .all(|a| anchor_point(p, place, a).is_some()),
    }
}

/// Le repère se résout encore.
pub fn mark_resolves(p: &Project, place: Place, m: &LevelMark) -> bool {
    mark_elevation(place, &m.anchor).is_some() && anchor_point(p, place, &m.anchor).is_some()
}

/// Angle en degrés au dixième, sans décimale s'il est entier.
pub fn format_angle(deg: f64, lang: &str) -> String {
    let r = (deg * 10.0).round() / 10.0;
    let s = if (r - r.round()).abs() < 1e-9 {
        format!("{:.0}°", r)
    } else {
        format!("{r:.1}°")
    };
    if lang.starts_with("fr") {
        s.replace('.', ",")
    } else {
        s
    }
}

/// Centre du cercle qui passe par trois points (`None` s'ils sont alignés).
pub fn circle(a: Point, b: Point, c: Point) -> Option<(Point, f64)> {
    let d = 2.0 * (a[0] * (b[1] - c[1]) + b[0] * (c[1] - a[1]) + c[0] * (a[1] - b[1]));
    if d.abs() < 1e-9 {
        return None;
    }
    let sq = |q: Point| q[0] * q[0] + q[1] * q[1];
    let ux = (sq(a) * (b[1] - c[1]) + sq(b) * (c[1] - a[1]) + sq(c) * (a[1] - b[1])) / d;
    let uy = (sq(a) * (c[0] - b[0]) + sq(b) * (a[0] - c[0]) + sq(c) * (b[0] - a[0])) / d;
    let center = [ux, uy];
    Some((center, len(center, a)))
}

fn force(l: &mut Label, text: &str) {
    l.text = text.to_owned();
    l.width = text_width(text, l.height);
    l.forced = true;
}

/// Cotes manuelles et repères d'une vue, textes posés sans recouvrir ceux de `fixed` (cotes
/// automatiques déjà posées).
#[allow(clippy::too_many_arguments)]
pub fn manual(
    p: &Project,
    place: Place,
    dims: &[ManualDimension],
    marks: &[LevelMark],
    style: &DimensionStyle,
    scale: u32,
    lang: &str,
    fixed: &Dimensions,
) -> Dimensions {
    let sz = sizes(style, scale);
    let k = f64::from(scale.max(1));
    let mut out = Vec::new();
    for d in dims {
        let objects: Vec<ProjectId> = d.anchors.iter().filter_map(|a| a.object_id).collect();
        let before = out.len();
        match d.kind {
            ManualDimensionKind::Linear => {
                let [a, b] =
                    [0, 1].map(|i| d.anchors.get(i).and_then(|x| anchor_point(p, place, x)));
                let (Some(a), Some(b)) = (a, b) else {
                    continue;
                };
                let t = match d.orientation {
                    DimensionOrientation::Aligned => {
                        let l = len(a, b);
                        if l < 1e-9 {
                            continue;
                        }
                        [(b[0] - a[0]) / l, (b[1] - a[1]) / l]
                    }
                    DimensionOrientation::Horizontal => [1.0, 0.0],
                    DimensionOrientation::Vertical => [0.0, 1.0],
                };
                let n = [-t[1], t[0]];
                let off = d.offset_mm * k;
                let (ha, hb) = (dot(a, n), dot(b, n));
                let h0 = if off >= 0.0 { ha.max(hb) } else { ha.min(hb) };
                chain_dimensions(
                    Chain {
                        kind: DimensionKind::Linear,
                        t,
                        n,
                        h: h0 + off,
                        stops: vec![
                            Stop {
                                s: dot(a, t),
                                at: a,
                                object: None,
                            },
                            Stop {
                                s: dot(b, t),
                                at: b,
                                object: None,
                            },
                        ],
                        objects: objects.clone(),
                    },
                    sz,
                    style,
                    lang,
                    &mut out,
                );
            }
            ManualDimensionKind::Angular => {
                let (Some(l1), Some(l2)) = (
                    d.anchors.first().and_then(|a| anchor_wall(place, a)),
                    d.anchors.get(1).and_then(|a| anchor_wall(place, a)),
                ) else {
                    continue;
                };
                let Some(c) = intersection(l1, l2) else {
                    continue;
                };
                let far = |(a, b): (Point, Point)| if len(a, c) >= len(b, c) { a } else { b };
                let (f1, f2) = (far(l1), far(l2));
                let (Some(d1), Some(d2)) = (unit(c, f1), unit(c, f2)) else {
                    continue;
                };
                let value = dot(d1, d2).clamp(-1.0, 1.0).acos().to_degrees();
                let r = if d.offset_mm.abs() > 1e-9 {
                    d.offset_mm.abs() * k
                } else {
                    DEFAULT_ARC_MM * k
                };
                let start = d1[1].atan2(d1[0]);
                let cross = d1[0] * d2[1] - d1[1] * d2[0];
                let sweep = value.to_radians() * if cross < 0.0 { -1.0 } else { 1.0 };
                let mid = start + sweep / 2.0;
                let bis = [mid.cos(), mid.sin()];
                let tangent = readable([-bis[1], bis[0]]);
                let up = [-tangent[1], tangent[0]];
                let side = if dot(up, bis) >= 0.0 { 1.0 } else { -1.0 };
                let on_arc = add(c, bis, r);
                let at = add(on_arc, up, side * sz.text * 0.9);
                let (la, lb) = (add(c, d1, r), add(c, d2, r));
                out.push(Dimension {
                    kind: DimensionKind::Angular,
                    a: la,
                    b: lb,
                    line: [la, lb],
                    value,
                    label: label(format_angle(value, lang), at, tangent, sz.text),
                    objects: objects.clone(),
                    id: None,
                    arc: Some(DimensionArc {
                        center: c,
                        radius: r,
                        start,
                        sweep,
                    }),
                });
            }
            ManualDimensionKind::Radius => {
                let pts: Vec<Point> = d
                    .anchors
                    .iter()
                    .filter_map(|a| anchor_point(p, place, a))
                    .collect();
                if pts.len() != 3 || d.anchors.len() != 3 {
                    continue;
                }
                let Some((c, r)) = circle(pts[0], pts[1], pts[2]) else {
                    continue;
                };
                let on = pts[1];
                let Some(dir) = unit(c, on) else {
                    continue;
                };
                let t = readable(dir);
                let up = [-t[1], t[0]];
                let mid = add(c, dir, r / 2.0);
                let text = format!("R {}", crate::dimension::format_value(r, style, lang));
                out.push(Dimension {
                    kind: DimensionKind::Radius,
                    a: c,
                    b: on,
                    line: [c, on],
                    value: r,
                    label: label(text, add(mid, up, sz.text * 0.9), dir, sz.text),
                    objects: objects.clone(),
                    id: None,
                    arc: None,
                });
            }
        }
        for dim in &mut out[before..] {
            dim.id = Some(d.id);
            if let Some(t) = &d.override_text {
                force(&mut dim.label, t);
            }
        }
    }
    let mut placed_marks = Vec::new();
    for m in marks {
        let (Some(z), Some(at)) = (
            mark_elevation(place, &m.anchor),
            anchor_point(p, place, &m.anchor),
        ) else {
            continue;
        };
        let text = altitude(z, lang);
        // Texte au-dessus du symbole, à droite du point visé.
        let w = text_width(&text, sz.text);
        let c = [at[0] + w / 2.0 + sz.text * 0.6, at[1] + sz.text * 1.4];
        placed_marks.push(Mark {
            id: m.id,
            at,
            elevation: z,
            label: label(text, c, [1.0, 0.0], sz.text),
        });
    }
    let mut d = Dimensions {
        dimensions: out,
        notes: Vec::new(),
        marks: placed_marks,
    };
    place_labels(&mut d, fixed.labels().cloned().collect());
    d
}

fn unit(a: Point, b: Point) -> Option<Point> {
    let l = len(a, b);
    (l > 1e-9).then(|| [(b[0] - a[0]) / l, (b[1] - a[1]) / l])
}

/// Intersection des droites portant deux segments (`None` si parallèles).
fn intersection((a, b): (Point, Point), (c, d): (Point, Point)) -> Option<Point> {
    let r = [b[0] - a[0], b[1] - a[1]];
    let s = [d[0] - c[0], d[1] - c[1]];
    let den = r[0] * s[1] - r[1] * s[0];
    if den.abs() < 1e-9 {
        return None;
    }
    let t = ((c[0] - a[0]) * s[1] - (c[1] - a[1]) * s[0]) / den;
    Some(add(a, r, t))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cercle_par_trois_points() {
        let (c, r) = circle([1000.0, 0.0], [0.0, 1000.0], [-1000.0, 0.0]).unwrap();
        assert!(len(c, [0.0, 0.0]) < 1e-9 && (r - 1000.0).abs() < 1e-9);
        assert!(circle([0.0, 0.0], [1.0, 1.0], [2.0, 2.0]).is_none());
    }

    #[test]
    fn angles() {
        assert_eq!(format_angle(120.0000001, "fr"), "120°");
        assert_eq!(format_angle(37.46, "fr"), "37,5°");
        assert_eq!(format_angle(37.46, "en"), "37.5°");
    }
}
