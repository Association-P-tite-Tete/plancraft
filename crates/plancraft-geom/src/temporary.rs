//! Cotes temporaires (S07.4) : cotes provisoires de l'objet sélectionné, calculées à la lecture
//! et jamais enregistrées. Un mur montre sa longueur et ses distances aux murs parallèles voisins
//! (REQ-02) ; une ouverture montre sa largeur et ses distances aux extrémités du mur (REQ-03).

use plancraft_model::{DimensionStyle, Project, ProjectId, WallType};
use serde::Serialize;

use crate::dimension::{add, label, len, sizes, Dimension, DimensionKind, Dimensions};
use crate::{Point, WallFrame};

/// Sinus sous lequel deux murs sont parallèles (environ 0,6°).
const PARALLEL_SIN: f64 = 0.01;
/// Recouvrement minimal, en mm, le long du mur pour qu'un mur parallèle soit un voisin.
const MIN_OVERLAP_MM: f64 = 1.0;

/// Cote temporaire pilotable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TemporaryId {
    /// Longueur du mur (ligne tracée).
    Length,
    /// Distance libre au mur parallèle voisin, à gauche du tracé.
    NeighborLeft,
    /// Distance libre au mur parallèle voisin, à droite du tracé.
    NeighborRight,
    /// Largeur de tableau de l'ouverture.
    Width,
    /// Distance du début du mur au tableau.
    OffsetStart,
    /// Distance du tableau à la fin du mur.
    OffsetEnd,
}

/// Cote temporaire : valeur en mm entre deux points mesurés (`from`, `to`, mm du niveau).
#[derive(Debug, Clone, PartialEq, Serialize, schemars::JsonSchema)]
pub struct TemporaryDimension {
    pub id: TemporaryId,
    pub value: f64,
    pub from: Point,
    pub to: Point,
    /// Mur voisin mesuré (distances aux murs parallèles).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub other_id: Option<ProjectId>,
    /// Sens dans lequel la ligne de cote est décalée (vecteur nul : ligne sur les points).
    #[serde(skip)]
    #[schemars(skip)]
    pub side: Point,
}

/// Objet sélectionné et ses cotes temporaires.
#[derive(Debug, Clone, PartialEq, Serialize, schemars::JsonSchema)]
pub struct Temporary {
    /// Niveau de l'objet.
    pub level_id: ProjectId,
    pub dimensions: Vec<TemporaryDimension>,
}

/// Cotes temporaires de l'objet `id` (mur ou ouverture) ; `None` si aucun objet coté n'a cet id.
pub fn temporary(p: &Project, id: ProjectId) -> Option<Temporary> {
    for l in &p.levels {
        for w in &l.walls {
            let f = WallFrame::of(w, &p.wall_types);
            let length = w.length();
            if w.id == id {
                let mut dims = vec![TemporaryDimension {
                    id: TemporaryId::Length,
                    value: length,
                    from: f.at(0.0, f.hi),
                    to: f.at(length, f.hi),
                    other_id: None,
                    side: f.n,
                }];
                dims.extend(neighbors(l.walls.iter(), w.id, &f, length, &p.wall_types));
                return Some(Temporary {
                    level_id: l.id,
                    dimensions: dims,
                });
            }
            if let Some(o) = w.openings.iter().find(|o| o.id == id) {
                let [a, b] = o.span();
                let at = |t: f64| f.at(t, f.hi);
                let dim = |id, from: f64, to: f64| TemporaryDimension {
                    id,
                    value: to - from,
                    from: at(from),
                    to: at(to),
                    other_id: None,
                    side: f.n,
                };
                return Some(Temporary {
                    level_id: l.id,
                    dimensions: vec![
                        dim(TemporaryId::Width, a, b),
                        dim(TemporaryId::OffsetStart, 0.0, a),
                        dim(TemporaryId::OffsetEnd, b, length),
                    ],
                });
            }
        }
    }
    None
}

/// Distances libres aux murs parallèles les plus proches de chaque côté, au milieu de la partie
/// commune des deux murs le long du tracé.
fn neighbors<'a>(
    walls: impl Iterator<Item = &'a plancraft_model::Wall>,
    id: ProjectId,
    f: &WallFrame,
    length: f64,
    types: &[WallType],
) -> Vec<TemporaryDimension> {
    // (distance, milieu du recouvrement, mur) pour chaque côté.
    let mut left: Option<(f64, f64, ProjectId)> = None;
    let mut right: Option<(f64, f64, ProjectId)> = None;
    for o in walls.filter(|o| o.id != id) {
        let g = WallFrame::of(o, types);
        let cross = f.d[0] * g.d[1] - f.d[1] * g.d[0];
        if cross.abs() > PARALLEL_SIN || o.length() < 1e-9 {
            continue;
        }
        // Recouvrement le long du tracé.
        let t = |q: Point| crate::dot([q[0] - f.origin[0], q[1] - f.origin[1]], f.d);
        let (t1, t2) = {
            let (a, b) = (t(o.start), t(o.end));
            (a.min(b).max(0.0), a.max(b).min(length))
        };
        if t2 - t1 < MIN_OVERLAP_MM {
            continue;
        }
        // Faces du voisin le long de la normale du mur sélectionné.
        let off = crate::dot([o.start[0] - f.origin[0], o.start[1] - f.origin[1]], f.n);
        let same = crate::dot(f.n, g.n) > 0.0;
        let (lo, hi) = if same {
            (off + g.lo, off + g.hi)
        } else {
            (off - g.hi, off - g.lo)
        };
        let mid = (t1 + t2) / 2.0;
        if lo >= f.hi - 1e-6 {
            let d = lo - f.hi;
            if left.is_none_or(|(b, ..)| d < b) {
                left = Some((d, mid, o.id));
            }
        } else if hi <= f.lo + 1e-6 {
            let d = f.lo - hi;
            if right.is_none_or(|(b, ..)| d < b) {
                right = Some((d, mid, o.id));
            }
        }
    }
    let mut out = Vec::new();
    if let Some((d, t, other)) = left {
        out.push(TemporaryDimension {
            id: TemporaryId::NeighborLeft,
            value: d,
            from: f.at(t, f.hi),
            to: f.at(t, f.hi + d),
            other_id: Some(other),
            side: [0.0, 0.0],
        });
    }
    if let Some((d, t, other)) = right {
        out.push(TemporaryDimension {
            id: TemporaryId::NeighborRight,
            value: d,
            from: f.at(t, f.lo),
            to: f.at(t, f.lo - d),
            other_id: Some(other),
            side: [0.0, 0.0],
        });
    }
    out
}

/// Dessin des cotes temporaires dans le style de la vue (REQ-01) ; `edit` : cote en cours de
/// saisie et texte tapé, montré à la place de la valeur (souligné).
pub fn drawing(
    dims: &[TemporaryDimension],
    style: &DimensionStyle,
    scale: u32,
    lang: &str,
    edit: Option<(TemporaryId, &str)>,
) -> Dimensions {
    let s = sizes(style, scale);
    let mut out = Dimensions::default();
    for t in dims {
        let line = [add(t.from, t.side, s.offset), add(t.to, t.side, s.offset)];
        let l = len(line[0], line[1]);
        let dir = if l > 1e-9 {
            [(line[1][0] - line[0][0]) / l, (line[1][1] - line[0][1]) / l]
        } else {
            [1.0, 0.0]
        };
        // Texte au-dessus de la ligne, du côté du décalage (sinon à gauche de la ligne).
        let mut n = [-dir[1], dir[0]];
        if crate::dot(n, t.side) < 0.0 {
            n = [-n[0], -n[1]];
        }
        let mid = [
            (line[0][0] + line[1][0]) / 2.0,
            (line[0][1] + line[1][1]) / 2.0,
        ];
        let at = add(mid, n, s.text * (0.5 + 0.4));
        let (text, forced) = match edit {
            Some((id, typed)) if id == t.id => (format!("{typed}_"), true),
            _ => (crate::dimension::format_value(t.value, style, lang), false),
        };
        let mut lab = label(text, at, dir, s.text);
        lab.forced = forced;
        out.dimensions.push(Dimension {
            kind: DimensionKind::Linear,
            a: t.from,
            b: t.to,
            line,
            value: t.value,
            label: lab,
            objects: t.other_id.into_iter().collect(),
            id: None,
            arc: None,
        });
    }
    out
}
