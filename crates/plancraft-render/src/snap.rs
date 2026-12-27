//! Moteur d'accrochage réglable (S24.18), partagé par le bureau et le navigateur (INV-2).
//!
//! Modes : extrémité, milieu, perpendiculaire, intersection, grille, angle, repère (et objets
//! du niveau fantôme, fournis par l'appelant parmi les cibles). Quand plusieurs accroches sont
//! à portée, la priorité est extrémité, intersection, milieu, perpendiculaire, repère, grille
//! (REQ-03) ; à priorité égale, la plus proche. Sans accroche, l'angle contraint la direction
//! depuis le point précédent (REQ-05). [`crate::tools::snap`] reste l'accrochage historique des
//! outils existants (S03.1, S01.8).

use plancraft_model::snap::SnapSettings;

use crate::scene::Point;
use crate::tools::SnapTarget;

/// Mode d'accroche retenu, dessiné au point accroché (REQ-04).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SnapKind {
    Endpoint,
    Intersection,
    Midpoint,
    Perpendicular,
    Guide,
    Grid,
    /// Direction contrainte au pas d'angle.
    Angle,
    /// Point le plus proche d'une face (accrochage historique des murs).
    Nearest,
}

impl SnapKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Endpoint => "endpoint",
            Self::Intersection => "intersection",
            Self::Midpoint => "midpoint",
            Self::Perpendicular => "perpendicular",
            Self::Guide => "guide",
            Self::Grid => "grid",
            Self::Angle => "angle",
            Self::Nearest => "nearest",
        }
    }
}

/// Repère de construction : droite par `from`, direction unitaire `direction`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GuideLine {
    pub from: Point,
    pub direction: [f64; 2],
}

/// Résultat d'un accrochage.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Snapped {
    pub point: Point,
    /// Mode retenu ; `None` : point brut.
    pub kind: Option<SnapKind>,
}

impl Snapped {
    fn raw(p: Point) -> Self {
        Self {
            point: p,
            kind: None,
        }
    }
}

/// Données d'un accrochage.
#[derive(Debug, Clone, Copy)]
pub struct SnapInput<'a> {
    pub settings: &'a SnapSettings,
    pub targets: &'a [SnapTarget],
    pub guides: &'a [GuideLine],
    /// Portée en mm (tolérance en pixels convertie selon le zoom).
    pub tolerance: f64,
    /// Point précédent du geste : origine des angles et des perpendiculaires.
    pub origin: Option<Point>,
    /// Alt maintenu : aucun accrochage (REQ-07).
    pub suspended: bool,
}

fn dist(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn segments<'a>(targets: &'a [SnapTarget]) -> impl Iterator<Item = (Point, Point)> + 'a {
    targets.iter().filter_map(|t| match t {
        SnapTarget::Segment(a, b) => Some((*a, *b)),
        SnapTarget::Point(_) => None,
    })
}

/// Pied de la perpendiculaire de `p` sur la droite `(a, b)`, paramètre `t` (0 en `a`, 1 en `b`).
fn foot(p: Point, a: Point, b: Point) -> Option<(Point, f64)> {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l2 = dx * dx + dy * dy;
    if l2 < 1e-12 {
        return None;
    }
    let t = ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2;
    Some(([a[0] + t * dx, a[1] + t * dy], t))
}

/// Distance de `p` au segment `(a, b)`.
fn seg_dist(p: Point, a: Point, b: Point) -> f64 {
    match foot(p, a, b) {
        Some((_, t)) => {
            let t = t.clamp(0.0, 1.0);
            dist(p, [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])])
        }
        None => dist(p, a),
    }
}

/// Intersection des segments `(a, b)` et `(c, d)`, s'ils se coupent.
fn intersect(a: Point, b: Point, c: Point, d: Point) -> Option<Point> {
    let r = [b[0] - a[0], b[1] - a[1]];
    let s = [d[0] - c[0], d[1] - c[1]];
    let den = r[0] * s[1] - r[1] * s[0];
    if den.abs() < 1e-12 {
        return None;
    }
    let q = [c[0] - a[0], c[1] - a[1]];
    let t = (q[0] * s[1] - q[1] * s[0]) / den;
    let u = (q[0] * r[1] - q[1] * r[0]) / den;
    let eps = 1e-9;
    ((-eps..=1.0 + eps).contains(&t) && (-eps..=1.0 + eps).contains(&u))
        .then(|| [a[0] + t * r[0], a[1] + t * r[1]])
}

/// Direction contrainte au multiple du pas `step_deg` le plus proche (REQ-05) : point à la même
/// distance de `origin`.
pub fn constrain_angle(origin: Point, p: Point, step_deg: f64) -> Point {
    let (dx, dy) = (p[0] - origin[0], p[1] - origin[1]);
    let l = dx.hypot(dy);
    if l < 1e-9 || step_deg <= 0.0 {
        return p;
    }
    let step = step_deg.to_radians();
    let a = (dy.atan2(dx) / step).round() * step;
    let round = |v: f64| (v * 1e9).round() / 1e9;
    [
        round(origin[0] + l * a.cos()),
        round(origin[1] + l * a.sin()),
    ]
}

/// Point de grille le plus proche.
pub fn grid_point(p: Point, step: f64) -> Point {
    [(p[0] / step).round() * step, (p[1] / step).round() * step]
}

/// Accroche `p` selon les réglages (REQ-01, REQ-03, REQ-05, REQ-07).
pub fn snap(p: Point, input: &SnapInput<'_>) -> Snapped {
    if input.suspended {
        return Snapped::raw(p);
    }
    let m = &input.settings.modes;
    let tol = input.tolerance;
    let mut best: Option<(SnapKind, f64, Point)> = None;
    let mut offer = |kind: SnapKind, q: Point| {
        let d = dist(p, q);
        if d > tol {
            return;
        }
        let better = match best {
            None => true,
            Some((k, bd, _)) => kind < k || (kind == k && d < bd),
        };
        if better {
            best = Some((kind, d, q));
        }
    };
    // Segments à portée : les seuls qui comptent pour les intersections (pas de O(n²) sur
    // toute la scène).
    let near: Vec<(Point, Point)> = segments(input.targets)
        .filter(|(a, b)| seg_dist(p, *a, *b) <= tol)
        .collect();
    if m.endpoint {
        for t in input.targets {
            match t {
                SnapTarget::Point(q) => offer(SnapKind::Endpoint, *q),
                SnapTarget::Segment(a, b) => {
                    offer(SnapKind::Endpoint, *a);
                    offer(SnapKind::Endpoint, *b);
                }
            }
        }
    }
    if m.intersection {
        for (i, (a, b)) in near.iter().enumerate() {
            for (c, d) in &near[i + 1..] {
                if let Some(q) = intersect(*a, *b, *c, *d) {
                    offer(SnapKind::Intersection, q);
                }
            }
        }
    }
    if m.midpoint {
        for (a, b) in &near {
            offer(
                SnapKind::Midpoint,
                [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0],
            );
        }
    }
    if m.perpendicular {
        if let Some(o) = input.origin {
            for (a, b) in &near {
                if let Some((q, t)) = foot(o, *a, *b) {
                    if (0.0..=1.0).contains(&t) {
                        offer(SnapKind::Perpendicular, q);
                    }
                }
            }
        }
    }
    if m.guide {
        for g in input.guides {
            let b = [g.from[0] + g.direction[0], g.from[1] + g.direction[1]];
            if let Some((q, _)) = foot(p, g.from, b) {
                offer(SnapKind::Guide, q);
            }
        }
    }
    if m.grid {
        offer(SnapKind::Grid, grid_point(p, input.settings.grid_mm));
    }
    if let Some((kind, _, q)) = best {
        return Snapped {
            point: q,
            kind: Some(kind),
        };
    }
    // Aucune accroche : direction contrainte, sinon point le plus proche d'une face.
    if m.angle {
        if let Some(o) = input.origin {
            let q = constrain_angle(o, p, input.settings.angle_deg);
            // Face à portée : le tracé contraint s'arrête dessus, sans jour ni débord.
            let far = [o[0] + 2.0 * (q[0] - o[0]), o[1] + 2.0 * (q[1] - o[1])];
            let stop = near
                .iter()
                .filter_map(|(a, b)| intersect(o, far, *a, *b))
                .map(|x| (dist(q, x), x))
                .filter(|(d, _)| *d <= 2.0 * tol)
                .min_by(|x, y| x.0.total_cmp(&y.0));
            return Snapped {
                point: stop.map_or(q, |(_, x)| x),
                kind: Some(SnapKind::Angle),
            };
        }
    }
    near.iter()
        .filter_map(|(a, b)| {
            let (q, t) = foot(p, *a, *b)?;
            let t = t.clamp(0.0, 1.0);
            let q = if (0.0..=1.0).contains(&t) {
                q
            } else {
                [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]
            };
            Some((dist(p, q), q))
        })
        .min_by(|x, y| x.0.total_cmp(&y.0))
        .map(|(_, q)| Snapped {
            point: q,
            kind: Some(SnapKind::Nearest),
        })
        .unwrap_or_else(|| Snapped::raw(p))
}

/// Pas de grille dessiné (REQ-06) : le pas réglé, multiplié par 10 tant que deux traits sont à
/// moins de `min_px` pixels à l'échelle `px_per_mm`.
pub fn visible_grid_step(step_mm: f64, px_per_mm: f64, min_px: f64) -> Option<f64> {
    if step_mm <= 0.0 || px_per_mm <= 0.0 {
        return None;
    }
    let mut step = step_mm;
    for _ in 0..12 {
        if step * px_per_mm >= min_px {
            return Some(step);
        }
        step *= 10.0;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input<'a>(s: &'a SnapSettings, t: &'a [SnapTarget], tol: f64) -> SnapInput<'a> {
        SnapInput {
            settings: s,
            targets: t,
            guides: &[],
            tolerance: tol,
            origin: None,
            suspended: false,
        }
    }

    #[test]
    fn intersection_de_deux_segments() {
        assert_eq!(
            intersect([0.0, 0.0], [10.0, 0.0], [5.0, -5.0], [5.0, 5.0]),
            Some([5.0, 0.0])
        );
        assert_eq!(
            intersect([0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]),
            None
        );
    }

    #[test]
    fn grille_visible() {
        // 100 mm au 1/500 sur un écran à ~3,78 px/mm : 0,76 px → 1 m (7,6 px).
        let px_per_mm = 3.78 / 500.0;
        assert_eq!(visible_grid_step(100.0, px_per_mm, 6.0), Some(1000.0));
        assert_eq!(visible_grid_step(100.0, 1.0, 6.0), Some(100.0));
    }

    #[test]
    fn suspendu_et_sans_cible() {
        let s = SnapSettings::default();
        let mut i = input(&s, &[], 10.0);
        assert_eq!(snap([1.0, 2.0], &i).kind, None);
        i.suspended = true;
        assert_eq!(snap([1.0, 2.0], &i).point, [1.0, 2.0]);
    }
}

#[cfg(test)]
mod req_tests {
    use super::*;

    fn settings() -> SnapSettings {
        SnapSettings::default()
    }

    /// REQ-03 : extrémité à 5 px et milieu à 3 px : l'extrémité est retenue.
    #[test]
    fn req03_priorite_extremite() {
        let s = settings();
        // 1 px = 10 mm : tolérance 8 px = 80 mm.
        let targets = [SnapTarget::Segment([0.0, 0.0], [100.0, 0.0])];
        // Curseur à 50 mm de l'extrémité (5 px) et 30 mm du milieu (3 px).
        let p = [80.0, 40.0];
        let got = snap(
            p,
            &SnapInput {
                settings: &s,
                targets: &targets,
                guides: &[],
                tolerance: 80.0,
                origin: None,
                suspended: false,
            },
        );
        assert_eq!(got.kind, Some(SnapKind::Endpoint));
        assert_eq!(got.point, [100.0, 0.0]);
    }

    /// REQ-03 : ordre complet des priorités.
    #[test]
    fn req03_ordre_des_modes() {
        use SnapKind::*;
        let mut v = vec![Grid, Guide, Perpendicular, Midpoint, Intersection, Endpoint];
        v.sort();
        assert_eq!(
            v,
            [Endpoint, Intersection, Midpoint, Perpendicular, Guide, Grid]
        );
    }

    /// REQ-05 : direction à 37° placée à 30° au pas de 15°.
    #[test]
    fn req05_angle_contraint() {
        let s = settings();
        let a = 37f64.to_radians();
        let p = [1000.0 * a.cos(), 1000.0 * a.sin()];
        let got = snap(
            p,
            &SnapInput {
                settings: &s,
                targets: &[],
                guides: &[],
                tolerance: 10.0,
                origin: Some([0.0, 0.0]),
                suspended: false,
            },
        );
        assert_eq!(got.kind, Some(SnapKind::Angle));
        let deg = got.point[1].atan2(got.point[0]).to_degrees();
        assert!((deg - 30.0).abs() < 1e-6, "{deg}");
        assert!(((got.point[0]).hypot(got.point[1]) - 1000.0).abs() < 1e-6);
    }

    /// REQ-01 : intersection, perpendiculaire, repère et grille.
    #[test]
    fn req01_autres_modes() {
        let mut s = settings();
        let cross = [
            SnapTarget::Segment([0.0, 0.0], [1000.0, 0.0]),
            SnapTarget::Segment([500.0, -500.0], [500.0, 500.0]),
        ];
        let at =
            |s: &SnapSettings, p: Point, targets: &[SnapTarget], guides: &[GuideLine], origin| {
                snap(
                    p,
                    &SnapInput {
                        settings: s,
                        targets,
                        guides,
                        tolerance: 30.0,
                        origin,
                        suspended: false,
                    },
                )
            };
        let i = at(&s, [510.0, 10.0], &cross, &[], None);
        assert_eq!(
            (i.kind, i.point),
            (Some(SnapKind::Intersection), [500.0, 0.0])
        );
        let seg = [SnapTarget::Segment([0.0, 0.0], [1000.0, 0.0])];
        let perp = at(&s, [310.0, 5.0], &seg, &[], Some([300.0, 800.0]));
        assert_eq!(
            (perp.kind, perp.point),
            (Some(SnapKind::Perpendicular), [300.0, 0.0])
        );
        let g = [GuideLine {
            from: [0.0, 2000.0],
            direction: [1.0, 0.0],
        }];
        let on = at(&s, [123.0, 2010.0], &[], &g, None);
        assert_eq!(
            (on.kind, on.point),
            (Some(SnapKind::Guide), [123.0, 2000.0])
        );
        s.modes.grid = true;
        s.grid_mm = 250.0;
        let grid = at(&s, [740.0, 260.0], &[], &[], None);
        assert_eq!(
            (grid.kind, grid.point),
            (Some(SnapKind::Grid), [750.0, 250.0])
        );
        // Mode désactivé : ignoré.
        s.modes.intersection = false;
        s.modes.grid = false;
        let i = at(&s, [510.0, 10.0], &cross, &[], None);
        assert_ne!(i.kind, Some(SnapKind::Intersection));
    }
}
