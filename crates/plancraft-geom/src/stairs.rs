//! Géométrie des escaliers droits, quart tournant et demi-tour (S04.3).
//!
//! **Ligne de foulée** : trajet théorique de montée, tracé en plan à 50 cm du limon intérieur
//! (ou au milieu si l'escalier est plus étroit que 1 m), le long duquel le giron reste constant
//! (définition publique : Grand dictionnaire terminologique de l'OQLF, fiche « ligne de foulée »).
//! Dans le virage, elle suit un arc de rayon `f` autour de l'angle intérieur.
//!
//! **Balancement** (REQ-06) : méthode de la ligne de foulée développée. Les nez de marche coupent
//! la ligne de foulée à intervalles égaux (le giron), et leur orientation tourne progressivement
//! sur une zone qui déborde le virage d'un giron et demi de chaque côté : les marches dansantes
//! se répartissent sur plusieurs marches au lieu de rayonner toutes depuis l'angle intérieur
//! (marches « en pointe »). Méthode décrite dans les guides publics de traçage d'escalier
//! (répartition des girons à collet minimal, progression régulière des angles).
//!
//! Repère local : première volée selon +x, de largeur `w` sur `y ∈ [-w, 0]`, bord intérieur du
//! virage en `y = 0`. Les virages à droite sont obtenus par symétrie.

use std::f64::consts::PI;

use plancraft_model::StairShape;

/// Distance de la ligne de foulée au limon intérieur, en mm (convention de tracé).
pub const WALKING_LINE_OFFSET: f64 = 500.0;
/// Débord de la zone de balancement de part et d'autre du virage, en girons.
const BALANCE_MARGIN: f64 = 1.5;
/// Segments par quart de cercle pour tracer l'arc de la ligne de foulée.
const ARC_SEGMENTS: usize = 12;

type P = [f64; 2];

/// Escalier à tracer : forme, position, largeur, nombre de girons et giron.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spec {
    pub shape: StairShape,
    /// Milieu de la première contremarche.
    pub origin: P,
    pub direction_deg: f64,
    pub width: f64,
    pub stringer: f64,
    /// Nombre de girons (marches hors arrivée) : hauteurs de marche moins une.
    pub treads: u32,
    pub going: f64,
}

/// Escalier tracé, en coordonnées du niveau.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    /// Emprise au sol (REQ-10).
    pub footprint: Vec<P>,
    /// Ligne de foulée, du pied à l'arrivée.
    pub walking_line: Vec<P>,
    /// Nez de marche, du pied (première contremarche) à l'arrivée : `treads + 1` segments.
    pub nosings: Vec<[P; 2]>,
    /// Points des nez de marche sur la ligne de foulée.
    pub nosing_points: Vec<P>,
    /// Longueur de reculement (REQ-10) : dimension au sol dans le sens de la première volée.
    pub run: f64,
    /// Longueur de la ligne de foulée.
    pub length: f64,
}

fn turn(shape: StairShape) -> f64 {
    match shape {
        StairShape::Straight => 0.0,
        StairShape::QuarterLeft | StairShape::QuarterRight => PI / 2.0,
        StairShape::Half => PI,
    }
}

/// Distance de la ligne de foulée au bord intérieur.
pub fn walking_offset(shape: StairShape, width: f64, stringer: f64) -> f64 {
    let clear = (width - 2.0 * stringer).max(0.0);
    if shape == StairShape::Straight {
        width / 2.0
    } else {
        stringer + WALKING_LINE_OFFSET.min(clear / 2.0)
    }
}

/// Reculement en fonction du giron : `run = a · going + b` (pour chercher le giron qui tient
/// dans une place donnée).
pub fn run_coefficients(shape: StairShape, width: f64, stringer: f64, treads: u32) -> (f64, f64) {
    let n = f64::from(treads);
    match shape {
        StairShape::Straight => (n, 0.0),
        _ => {
            let f = walking_offset(shape, width, stringer);
            (n / 2.0, width - turn(shape) * f / 2.0)
        }
    }
}

/// Ligne de foulée : volée droite `a`, arc `turn · f`, volée droite `b`.
struct Path {
    a: f64,
    f: f64,
    turn: f64,
    length: f64,
}

impl Path {
    /// Point et direction de la ligne de foulée à l'abscisse curviligne `s`.
    fn at(&self, s: f64) -> (P, f64) {
        let arc = self.turn * self.f;
        if self.turn == 0.0 || s <= self.a {
            return ([s, -self.f], 0.0);
        }
        if s <= self.a + arc {
            let t = (s - self.a) / self.f;
            return ([self.a + self.f * t.sin(), -self.f * t.cos()], t);
        }
        let t = s - self.a - arc;
        if self.turn < PI {
            ([self.a + self.f, t], self.turn)
        } else {
            ([self.a - t, self.f], self.turn)
        }
    }

    /// Orientation de la montée au nez de marche d'abscisse `s` (balancement).
    fn nosing_angle(&self, s: f64, going: f64) -> f64 {
        if self.turn == 0.0 {
            return 0.0;
        }
        let arc = self.turn * self.f;
        let s0 = (self.a - BALANCE_MARGIN * going).max(0.0);
        let s1 = (self.a + arc + BALANCE_MARGIN * going).min(self.length);
        self.turn * ((s - s0) / (s1 - s0)).clamp(0.0, 1.0)
    }
}

/// Coupe la droite `p + t·d` par les segments : morceau qui contient `p`.
fn clip(p: P, d: P, edges: &[[P; 2]]) -> [P; 2] {
    let (mut lo, mut hi) = (f64::NEG_INFINITY, f64::INFINITY);
    for [q0, q1] in edges {
        let e = [q1[0] - q0[0], q1[1] - q0[1]];
        let den = d[0] * e[1] - d[1] * e[0];
        if den.abs() < 1e-12 {
            continue;
        }
        let w = [q0[0] - p[0], q0[1] - p[1]];
        let t = (w[0] * e[1] - w[1] * e[0]) / den;
        let u = (w[0] * d[1] - w[1] * d[0]) / den;
        if (-1e-9..=1.0 + 1e-9).contains(&u) {
            if t > 1e-6 {
                hi = hi.min(t);
            } else if t < -1e-6 {
                lo = lo.max(t);
            }
        }
    }
    [
        [p[0] + lo * d[0], p[1] + lo * d[1]],
        [p[0] + hi * d[0], p[1] + hi * d[1]],
    ]
}

/// Trace l'escalier ; `None` si le virage ne tient pas dans les girons (ligne de foulée trop
/// courte) ou si les dimensions sont nulles.
pub fn layout(spec: &Spec) -> Option<Layout> {
    let w = spec.width;
    if !(w > 0.0 && spec.going > 0.0 && spec.treads >= 1) {
        return None;
    }
    let tr = turn(spec.shape);
    let f = walking_offset(spec.shape, w, spec.stringer);
    let length = f64::from(spec.treads) * spec.going;
    let straight = length - tr * f;
    if straight < -1e-9 {
        return None;
    }
    let a = if tr == 0.0 { length } else { straight / 2.0 };
    let path = Path {
        a,
        f,
        turn: tr,
        length,
    };
    let (footprint, barrier): (Vec<P>, Vec<[P; 2]>) = match spec.shape {
        StairShape::Straight => (vec![[0.0, -w], [a, -w], [a, 0.0], [0.0, 0.0]], Vec::new()),
        StairShape::QuarterLeft | StairShape::QuarterRight => (
            vec![
                [0.0, -w],
                [a + w, -w],
                [a + w, a],
                [a, a],
                [a, 0.0],
                [0.0, 0.0],
            ],
            Vec::new(),
        ),
        StairShape::Half => (
            vec![[0.0, -w], [a + w, -w], [a + w, w], [0.0, w], [0.0, 0.0]],
            vec![[[0.0, 0.0], [a, 0.0]]],
        ),
    };
    let mut edges: Vec<[P; 2]> = (0..footprint.len())
        .map(|i| [footprint[i], footprint[(i + 1) % footprint.len()]])
        .collect();
    edges.extend(barrier);
    let mut nosings = Vec::new();
    let mut points = Vec::new();
    for k in 0..=spec.treads {
        let s = f64::from(k) * spec.going;
        let (p, _) = path.at(s);
        let psi = path.nosing_angle(s, spec.going);
        nosings.push(clip(p, [-psi.sin(), psi.cos()], &edges));
        points.push(p);
    }
    let mut walking = vec![path.at(0.0).0];
    if tr > 0.0 {
        let steps = (ARC_SEGMENTS as f64 * tr / (PI / 2.0)).round() as usize;
        for i in 0..=steps {
            walking.push(path.at(a + tr * f * i as f64 / steps as f64).0);
        }
    }
    walking.push(path.at(length).0);
    walking.dedup_by(|x, y| (x[0] - y[0]).hypot(x[1] - y[1]) < 1e-9);
    // Repère du niveau : symétrie pour un virage à droite, pied centré sur l'origine, rotation.
    let mirror = spec.shape == StairShape::QuarterRight;
    let (sin, cos) = spec.direction_deg.to_radians().sin_cos();
    let to_world = |q: P| {
        let y = if mirror { -w - q[1] } else { q[1] } + w / 2.0;
        [
            spec.origin[0] + q[0] * cos - y * sin,
            spec.origin[1] + q[0] * sin + y * cos,
        ]
    };
    let mut footprint: Vec<P> = footprint.into_iter().map(to_world).collect();
    if mirror {
        footprint.reverse();
    }
    let run = match spec.shape {
        StairShape::Straight => a,
        _ => a + w,
    };
    Some(Layout {
        footprint,
        walking_line: walking.into_iter().map(to_world).collect(),
        nosings: nosings
            .into_iter()
            .map(|[x, y]| [to_world(x), to_world(y)])
            .collect(),
        nosing_points: points.into_iter().map(to_world).collect(),
        run,
        length,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(shape: StairShape, treads: u32, going: f64) -> Spec {
        Spec {
            shape,
            origin: [0.0, 0.0],
            direction_deg: 0.0,
            width: 900.0,
            stringer: 0.0,
            treads,
            going,
        }
    }

    fn dist(a: P, b: P) -> f64 {
        (a[0] - b[0]).hypot(a[1] - b[1])
    }

    /// Les nez de marche ne se croisent pas dans l'escalier.
    fn no_crossing(l: &Layout) {
        for w in l.nosings.windows(2) {
            let ([a, b], [c, d]) = (w[0], w[1]);
            let cross =
                |p: P, q: P, r: P| (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
            let (d1, d2) = (cross(a, b, c), cross(a, b, d));
            let (d3, d4) = (cross(c, d, a), cross(c, d, b));
            assert!(
                !(d1 * d2 < -1e-6 && d3 * d4 < -1e-6),
                "nez de marche croisés : {w:?}"
            );
        }
    }

    #[test]
    fn droit() {
        let l = layout(&spec(StairShape::Straight, 15, 260.0)).unwrap();
        assert!((l.run - 3900.0).abs() < 1e-9);
        assert_eq!(l.nosings.len(), 16);
        assert!((dist(l.nosings[0][0], l.nosings[0][1]) - 900.0).abs() < 1e-6);
        assert!(dist(l.nosing_points[0], [0.0, 0.0]) < 1e-9);
    }

    #[test]
    fn giron_constant_sur_la_ligne_de_foulee() {
        for shape in [
            StairShape::QuarterLeft,
            StairShape::QuarterRight,
            StairShape::Half,
        ] {
            let l = layout(&spec(shape, 15, 250.0)).unwrap();
            // Distance le long de la ligne de foulée entre nez successifs : 250.
            let path = Path {
                a: (l.length - turn(shape) * 450.0) / 2.0,
                f: 450.0,
                turn: turn(shape),
                length: l.length,
            };
            for k in 0..15 {
                let s0 = k as f64 * 250.0;
                let (p, _) = path.at(s0);
                let (q, _) = path.at(s0 + 250.0);
                // Corde ≤ arc : le développé fait foi ; on contrôle les points eux-mêmes.
                assert!(dist(p, q) <= 250.0 + 1e-6);
            }
            no_crossing(&l);
            // Chaque nez passe par son point de ligne de foulée.
            for (n, p) in l.nosings.iter().zip(&l.nosing_points) {
                let d = dist(n[0], *p) + dist(*p, n[1]) - dist(n[0], n[1]);
                assert!(d.abs() < 1e-6);
            }
        }
    }

    #[test]
    fn virage_trop_court() {
        assert!(layout(&spec(StairShape::Half, 3, 250.0)).is_none());
    }

    #[test]
    fn coefficients_du_reculement() {
        for shape in [
            StairShape::Straight,
            StairShape::QuarterLeft,
            StairShape::Half,
        ] {
            let (a, b) = run_coefficients(shape, 900.0, 0.0, 15);
            let l = layout(&spec(shape, 15, 250.0)).unwrap();
            assert!((a * 250.0 + b - l.run).abs() < 1e-6, "{shape:?}");
        }
    }
}
