//! Traits du dessin : des bords détectés ([`crate::lsd`]) ou des traits vectoriels aux lignes
//! du plan.
//!
//! - Un trait noir fin donne deux bords de sens opposés, côtés sombres face à face, à moins de
//!   [`LineParams::max_stroke`] : ils sont réunis en un [`LineKind::Stroke`] centré, de la
//!   largeur du trait.
//! - Un bord seul (limite d'une zone pochée, d'un remplissage) reste un [`LineKind::Edge`], avec
//!   son côté sombre.
//! - Les morceaux alignés (bruit d'un scan, traits doublés d'un PDF) sont fusionnés.

use crate::lsd::EdgeSegment;
use crate::{add, cross, dist, dot, left, norm, scale, sub, unit, Point};

/// Nature d'une ligne.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    /// Axe d'un trait dessiné (deux bords réunis, ou trait vectoriel).
    Stroke,
    /// Bord seul entre une zone sombre et une zone claire.
    Edge,
}

/// Ligne du dessin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    pub a: Point,
    pub b: Point,
    pub kind: LineKind,
    /// Largeur du trait (0 pour un trait vectoriel ou un bord).
    pub width: f64,
    /// Côté sombre d'un bord : normale unitaire ; `None` pour un trait.
    pub dark: Option<Point>,
    /// Confiance de 0 à 1.
    pub confidence: f64,
}

impl Line {
    pub fn length(&self) -> f64 {
        dist(self.a, self.b)
    }

    pub fn dir(&self) -> Point {
        unit(sub(self.b, self.a))
    }

    pub fn mid(&self) -> Point {
        scale(add(self.a, self.b), 0.5)
    }

    /// Angle de la ligne en degrés, dans `[0, 180[` (sans sens).
    pub fn angle_deg(&self) -> f64 {
        let d = sub(self.b, self.a);
        d[1].atan2(d[0]).to_degrees().rem_euclid(180.0)
    }
}

/// Réglages, en unités de l'espace des lignes (pixels de l'image avant [`to_project`]).
#[derive(Debug, Clone, Copy)]
pub struct LineParams {
    /// Largeur maximale d'un trait dont les deux bords sont réunis.
    pub max_stroke: f64,
    /// Écart latéral maximal entre deux morceaux d'une même ligne.
    pub lateral: f64,
    /// Interruption maximale entre deux morceaux d'une même ligne.
    pub gap: f64,
    /// Écart d'angle maximal, en degrés.
    pub angle_deg: f64,
}

impl Default for LineParams {
    fn default() -> Self {
        Self {
            max_stroke: 6.0,
            lateral: 2.0,
            gap: 12.0,
            angle_deg: 2.0,
        }
    }
}

/// Intervalle de `l` projeté sur l'axe `(o, d)`.
fn project(o: Point, d: Point, l: &Line) -> (f64, f64) {
    let (t1, t2) = (dot(sub(l.a, o), d), dot(sub(l.b, o), d));
    (t1.min(t2), t1.max(t2))
}

fn parallel(d1: Point, d2: Point, angle_deg: f64) -> bool {
    cross(d1, d2).abs() <= angle_deg.to_radians().sin()
}

/// Fusionne les lignes alignées de même nature (et de même côté sombre pour les bords) dont
/// les morceaux se touchent à `gap` près. La plus longue donne l'axe ; la confiance est la
/// moyenne pondérée par les longueurs.
pub fn merge_collinear(lines: Vec<Line>, p: &LineParams) -> Vec<Line> {
    let mut lines = lines;
    lines.sort_by(|x, y| y.length().total_cmp(&x.length()));
    let mut out: Vec<Line> = Vec::new();
    let mut taken = vec![false; lines.len()];
    for i in 0..lines.len() {
        if taken[i] {
            continue;
        }
        taken[i] = true;
        let mut base = lines[i];
        let mut changed = true;
        while changed {
            changed = false;
            let o = base.a;
            let d = base.dir();
            let n = left(d);
            let (mut lo, mut hi) = (0.0, base.length());
            let mut conf = base.confidence * base.length();
            let mut weight = base.length();
            let mut width = base.width * base.length();
            // Décalage latéral moyen des morceaux (pondéré par leur longueur).
            let mut shift = 0.0;
            for j in 0..lines.len() {
                if taken[j] {
                    continue;
                }
                let l = &lines[j];
                if l.kind != base.kind || !parallel(d, l.dir(), p.angle_deg) {
                    continue;
                }
                if let (Some(a), Some(b)) = (base.dark, l.dark) {
                    if dot(a, b) <= 0.0 {
                        continue;
                    }
                }
                if dot(sub(l.a, o), n).abs() > p.lateral || dot(sub(l.b, o), n).abs() > p.lateral {
                    continue;
                }
                let (t1, t2) = project(o, d, l);
                if t1 > hi + p.gap || t2 < lo - p.gap {
                    continue;
                }
                taken[j] = true;
                changed = true;
                shift += dot(sub(l.mid(), o), n) * l.length();
                lo = lo.min(t1);
                hi = hi.max(t2);
                conf += l.confidence * l.length();
                width += l.width * l.length();
                weight += l.length();
            }
            if changed {
                let o = add(o, scale(n, shift / weight));
                base = Line {
                    a: add(o, scale(d, lo)),
                    b: add(o, scale(d, hi)),
                    width: width / weight,
                    confidence: conf / weight,
                    ..base
                };
            }
        }
        out.push(base);
    }
    out
}

/// Lignes d'un dessin matriciel, depuis ses bords détectés : bords alignés fusionnés, paires de
/// bords d'un même trait réunies, puis traits alignés fusionnés.
pub fn from_edges(edges: &[EdgeSegment], p: &LineParams) -> Vec<Line> {
    let raw: Vec<Line> = edges
        .iter()
        .map(|e| Line {
            a: e.a,
            b: e.b,
            kind: LineKind::Edge,
            width: 0.0,
            dark: Some(e.dark),
            confidence: e.density.clamp(0.0, 1.0),
        })
        .collect();
    let edges = merge_collinear(raw, p);

    // Paires de bords d'un même trait, les plus serrées d'abord.
    let mut pairs = Vec::new();
    for i in 0..edges.len() {
        for j in (i + 1)..edges.len() {
            let (ei, ej) = (&edges[i], &edges[j]);
            let (di, dj) = (ei.dir(), ej.dir());
            if dot(di, dj) > -(p.angle_deg * 1.5).to_radians().cos() {
                continue;
            }
            let (Some(ki), Some(kj)) = (ei.dark, ej.dark) else {
                continue;
            };
            // Chacun du côté sombre de l'autre.
            let si = dot(sub(ej.mid(), ei.a), ki);
            let sj = dot(sub(ei.mid(), ej.a), kj);
            if si <= 0.0 || sj <= 0.0 || si > p.max_stroke || sj > p.max_stroke {
                continue;
            }
            let (t1, t2) = project(ei.a, di, ej);
            let overlap = t2.min(ei.length()) - t1.max(0.0);
            if overlap < 0.5 * ei.length().min(ej.length()) {
                continue;
            }
            pairs.push((si.max(sj), i, j));
        }
    }
    pairs.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut used = vec![false; edges.len()];
    let mut lines = Vec::new();
    for (_, i, j) in pairs {
        if used[i] || used[j] {
            continue;
        }
        used[i] = true;
        used[j] = true;
        let (ei, ej) = (&edges[i], &edges[j]);
        let d = ei.dir();
        let k = ei.dark.expect("bord");
        let s = dot(sub(ej.mid(), ei.a), k);
        let (t1, t2) = project(ei.a, d, ej);
        let (lo, hi) = ((0.0 + t1) / 2.0, (ei.length() + t2) / 2.0);
        let o = add(ei.a, scale(k, s / 2.0));
        lines.push(Line {
            a: add(o, scale(d, lo)),
            b: add(o, scale(d, hi)),
            kind: LineKind::Stroke,
            width: s,
            dark: None,
            confidence: ei.confidence.min(ej.confidence),
        });
    }
    lines.extend(
        edges
            .iter()
            .zip(&used)
            .filter(|(_, u)| !**u)
            .map(|(e, _)| *e),
    );
    merge_collinear(
        lines,
        &LineParams {
            lateral: p.lateral.max(1.0),
            ..*p
        },
    )
}

/// Lignes d'un dessin vectoriel : traits doublés ou coupés fusionnés.
pub fn from_vector(segments: &[[Point; 2]], p: &LineParams) -> Vec<Line> {
    let raw = segments
        .iter()
        .filter(|s| dist(s[0], s[1]) > 1e-9)
        .map(|s| Line {
            a: s[0],
            b: s[1],
            kind: LineKind::Stroke,
            width: 0.0,
            dark: None,
            confidence: 1.0,
        })
        .collect();
    merge_collinear(raw, p)
}

/// Lignes passées dans l'espace du projet par `f` (similitude de rapport `k`) : extrémités,
/// côté sombre et largeur.
pub fn to_project(lines: &[Line], f: impl Fn(Point) -> Point, k: f64) -> Vec<Line> {
    lines
        .iter()
        .map(|l| {
            let a = f(l.a);
            Line {
                a,
                b: f(l.b),
                width: l.width * k,
                dark: l.dark.map(|n| unit(sub(f(add(l.a, n)), a))),
                ..*l
            }
        })
        .collect()
}

/// Aligne les lignes presque orientées sur un multiple de `step_deg` (à moins de
/// `min(step / 2, 5°)`), en tournant autour de leur milieu.
pub fn snap_angles(lines: &mut [Line], step_deg: f64) {
    if step_deg <= 0.0 {
        return;
    }
    let tol = (step_deg / 2.0).min(5.0);
    for l in lines {
        let d = sub(l.b, l.a);
        let ang = d[1].atan2(d[0]).to_degrees();
        let snapped = (ang / step_deg).round() * step_deg;
        if (ang - snapped).abs() > tol || (ang - snapped).abs() < 1e-12 {
            continue;
        }
        let half = norm(d) / 2.0;
        let m = l.mid();
        let u = [snapped.to_radians().cos(), snapped.to_radians().sin()];
        l.a = sub(m, scale(u, half));
        l.b = add(m, scale(u, half));
        if let Some(n) = l.dark {
            // Côté sombre gardé, perpendiculaire au nouvel axe.
            let nl = left(u);
            l.dark = Some(if dot(n, nl) >= 0.0 {
                nl
            } else {
                scale(nl, -1.0)
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deux_bords_d_un_trait_reunis() {
        // Trait horizontal de 3 px d'épaisseur entre v = 10 et v = 13 : bord du haut (sombre
        // dessous, +v), bord du bas (sombre dessus).
        let top = EdgeSegment {
            a: [0.0, 10.0],
            b: [100.0, 10.0],
            width: 1.0,
            dark: [0.0, 1.0],
            density: 1.0,
            log_nfa: 50.0,
        };
        let bottom = EdgeSegment {
            a: [100.0, 13.0],
            b: [0.0, 13.0],
            dark: [0.0, -1.0],
            ..top
        };
        let lines = from_edges(&[top, bottom], &LineParams::default());
        assert_eq!(lines.len(), 1, "{lines:?}");
        let l = lines[0];
        assert_eq!(l.kind, LineKind::Stroke);
        assert!(
            (l.a[1] - 11.5).abs() < 1e-9 && (l.width - 3.0).abs() < 1e-9,
            "{l:?}"
        );
    }

    #[test]
    fn interstice_clair_pas_reuni() {
        // Deux bords face à face mais côté clair entre eux : deux zones sombres séparées.
        let a = EdgeSegment {
            a: [0.0, 10.0],
            b: [100.0, 10.0],
            width: 1.0,
            dark: [0.0, -1.0],
            density: 1.0,
            log_nfa: 50.0,
        };
        let b = EdgeSegment {
            a: [100.0, 13.0],
            b: [0.0, 13.0],
            dark: [0.0, 1.0],
            ..a
        };
        let lines = from_edges(&[a, b], &LineParams::default());
        assert_eq!(lines.len(), 2);
        assert!(lines.iter().all(|l| l.kind == LineKind::Edge));
    }

    #[test]
    fn traits_vectoriels_doubles_fusionnes() {
        let lines = from_vector(
            &[
                [[0.0, 0.0], [50.0, 0.0]],
                [[50.0, 0.0], [100.0, 0.0]],
                [[100.0, 0.0], [0.0, 0.0]],
                [[0.0, 20.0], [100.0, 20.0]],
            ],
            &LineParams::default(),
        );
        assert_eq!(lines.len(), 2, "{lines:?}");
    }

    #[test]
    fn accrochage_d_angle() {
        let mut l = vec![Line {
            a: [0.0, 0.0],
            b: [100.0, 2.0],
            kind: LineKind::Stroke,
            width: 0.0,
            dark: None,
            confidence: 1.0,
        }];
        snap_angles(&mut l, 90.0);
        assert!((l[0].a[1] - l[0].b[1]).abs() < 1e-9, "{l:?}");
    }
}
