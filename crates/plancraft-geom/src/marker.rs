//! Repères de coupe et d'élévation en plan : leur place, et la taille de leur nom sur une feuille.

use plancraft_model::{Elevation, ElevationKind, Level, Project, ProjectId, Section, WallSide};

use crate::dimension::text_width;
use crate::elevation::azimuth_normal;
use crate::Point;

/// Hauteur de capitale du nom d'un repère d'élévation en plan, en mm du projet.
pub const ELEVATION_NAME_MM: f64 = 200.0;
/// Hauteur de capitale du nom d'un repère de coupe en plan, en mm du projet.
pub const SECTION_NAME_MM: f64 = 250.0;
/// Longueur de la flèche d'un repère de coupe, en mm.
pub const ARROW_MM: f64 = 600.0;
/// Interligne d'un nom sur plusieurs lignes, en hauteurs de capitale.
pub const LINE_PITCH: f64 = 1.6;
/// Distance d'un repère de façade au mur le plus avancé, en mm.
const FACADE_GAP: f64 = 1700.0;
/// Distance d'un repère d'élévation intérieure à la face du mur, en mm.
const INTERIOR_GAP: f64 = 700.0;
/// Échelle à laquelle la taille d'un nom en mm du projet est celle du papier.
const PAPER_SCALE: f64 = 50.0;
/// Marge libre autour d'un nom, en hauteurs de capitale.
const CLEARANCE: f64 = 0.3;

/// Position du repère et direction vers l'observateur.
pub fn elevation_place(p: &Project, level: &Level, e: &Elevation) -> Option<(Point, Point)> {
    match e.kind {
        ElevationKind::Facade => {
            if level.walls.is_empty() {
                return None;
            }
            let n = azimuth_normal(e.azimuth?);
            let pts: Vec<Point> = p
                .levels
                .iter()
                .flat_map(|l| &l.walls)
                .flat_map(|w| [w.start, w.end])
                .collect();
            let c = [
                pts.iter().map(|q| q[0]).sum::<f64>() / pts.len() as f64,
                pts.iter().map(|q| q[1]).sum::<f64>() / pts.len() as f64,
            ];
            let reach = pts
                .iter()
                .map(|q| (q[0] - c[0]) * n[0] + (q[1] - c[1]) * n[1])
                .fold(0.0, f64::max);
            let d = reach + FACADE_GAP;
            Some(([c[0] + n[0] * d, c[1] + n[1] * d], n))
        }
        ElevationKind::Interior => {
            let w = level.walls.iter().find(|w| Some(w.id) == e.wall_id)?;
            let len = w.length().max(f64::MIN_POSITIVE);
            let dir = [(w.end[0] - w.start[0]) / len, (w.end[1] - w.start[1]) / len];
            let left = [-dir[1], dir[0]];
            let bands = w.bands(&p.wall_types);
            let (n, off) = match e.side? {
                WallSide::Left => (left, bands[bands.len() - 1].hi),
                WallSide::Right => ([-left[0], -left[1]], bands[0].lo),
            };
            let mid = [(w.start[0] + w.end[0]) / 2.0, (w.start[1] + w.end[1]) / 2.0];
            // Devant la partie du mur que borde la pièce de l'élévation, à défaut au milieu.
            let face = e
                .room_id
                .and_then(|id| crate::elevation::room_on_wall(p, level, w, e.side?, id))
                .unwrap_or([mid[0] + left[0] * off, mid[1] + left[1] * off]);
            Some((
                [face[0] + n[0] * INTERIOR_GAP, face[1] + n[1] * INTERIOR_GAP],
                n,
            ))
        }
    }
}

/// Pointes des deux flèches d'une coupe et sens du regard.
pub fn section_tips(s: &Section) -> Option<([Point; 2], Point)> {
    let line = crate::section::clean_line(&s.line)?;
    let n = crate::section::look_direction(&line, s.look)?;
    let tip = |end: Point| [end[0] + n[0] * ARROW_MM, end[1] + n[1] * ARROW_MM];
    Some(([tip(line[0]), tip(line[line.len() - 1])], n))
}

/// Hauteur de capitale, en mm du projet, d'un nom de hauteur `height` en plan posé sur une
/// feuille au `1:scale` : la même sur le papier à toutes les échelles.
pub fn name_height(height: f64, scale: f64) -> f64 {
    height / PAPER_SCALE * scale
}

/// Demi-côtés, marge comprise, d'un nom en lignes `rows` de hauteur de capitale `h`.
pub fn name_half(rows: &[&str], h: f64) -> Point {
    let w = rows.iter().map(|r| text_width(r, h)).fold(0.0, f64::max);
    let tall = h * (1.0 + rows.len().saturating_sub(1) as f64 * LINE_PITCH);
    [w / 2.0 + CLEARANCE * h, tall / 2.0 + CLEARANCE * h]
}

/// Vrai si le point `q` est dans la partie `window` du dessin.
pub fn within(q: Point, window: [f64; 4]) -> bool {
    q[0] >= window[0] && q[0] <= window[2] && q[1] >= window[1] && q[1] <= window[3]
}

/// Objets dont un repère est dans la partie `window` d'une vue au `1:scale`, et dont le nom, même
/// sur plusieurs lignes, est plus grand qu'elle : ce nom n'est pas dessiné.
pub fn names_without_room(
    p: &Project,
    level: &Level,
    scale: f64,
    window: [f64; 4],
) -> Vec<(ProjectId, String)> {
    let fits = |name: &str, height: f64| {
        wraps(name).iter().any(|rows| {
            let half = name_half(rows, name_height(height, scale));
            2.0 * half[0] <= window[2] - window[0] && 2.0 * half[1] <= window[3] - window[1]
        })
    };
    let mut out = Vec::new();
    for e in &p.elevations {
        let shown = elevation_place(p, level, e).is_some_and(|(m, _)| within(m, window));
        if shown && !fits(&e.name, ELEVATION_NAME_MM) {
            out.push((e.id, e.name.clone()));
        }
    }
    for s in &p.sections {
        let shown = section_tips(s).is_some_and(|(t, _)| t.iter().any(|q| within(*q, window)));
        if shown && !fits(&s.name, SECTION_NAME_MM) {
            out.push((s.id, s.name.clone()));
        }
    }
    out
}

/// Découpes d'un nom entre ses mots : sur une ligne, puis sur deux et plus, la plus étroite de
/// chaque nombre de lignes.
pub fn wraps(name: &str) -> Vec<Vec<&str>> {
    let cuts: Vec<usize> = name
        .char_indices()
        .filter(|(i, c)| *c == ' ' && *i > 0)
        .map(|(i, _)| i)
        .collect();
    let mut out = vec![vec![name]];
    for lines in 2..=(cuts.len() + 1).min(3) {
        let mut best: Option<(usize, Vec<&str>)> = None;
        let mut pick = |at: &[usize]| {
            let mut rows = Vec::new();
            let mut from = 0;
            for c in at {
                rows.push(name[from..*c].trim());
                from = *c;
            }
            rows.push(name[from..].trim());
            let w = rows.iter().map(|r| r.chars().count()).max().unwrap_or(0);
            if best.as_ref().is_none_or(|b| w < b.0) {
                best = Some((w, rows));
            }
        };
        for (i, a) in cuts.iter().enumerate() {
            if lines == 2 {
                pick(&[*a]);
            } else {
                for b in &cuts[i + 1..] {
                    pick(&[*a, *b]);
                }
            }
        }
        out.extend(best.map(|b| b.1));
    }
    out
}
