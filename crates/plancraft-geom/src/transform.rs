//! Transformations affines du plan (S01.9) : translation, rotation et symétrie axiale, pour
//! copier, retourner ou répéter des éléments d'un niveau.
//!
//! Une transformation garde les longueurs ; une symétrie retourne en plus le sens de parcours.
//! Les coordonnées obtenues sont arrondies au centième de millimètre, pour qu'un rejeu de
//! l'historique redonne exactement les mêmes nombres.

use plancraft_model::{HingeSide, Wall};

use crate::Point;

/// Isométrie du plan : `p ↦ M·p + t`, avec `M` orthogonale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transform {
    /// Matrice `[[a, b], [c, d]]` : `x' = a·x + b·y + tx`, `y' = c·x + d·y + ty`.
    pub m: [[f64; 2]; 2],
    pub t: [f64; 2],
}

/// Arrondi au centième de millimètre (et sans zéro négatif).
pub fn round(v: f64) -> f64 {
    let r = (v * 100.0).round() / 100.0;
    if r == 0.0 {
        0.0
    } else {
        r
    }
}

impl Transform {
    /// Transformation identique.
    pub const IDENTITY: Transform = Transform {
        m: [[1.0, 0.0], [0.0, 1.0]],
        t: [0.0, 0.0],
    };

    /// Translation du vecteur `v`, en mm.
    pub fn translation(v: [f64; 2]) -> Self {
        Self {
            t: v,
            ..Self::IDENTITY
        }
    }

    /// Rotation de `angle_deg` degrés (sens trigonométrique) autour de `center`.
    pub fn rotation(center: Point, angle_deg: f64) -> Self {
        let (s, c) = angle_deg.to_radians().sin_cos();
        let m = [[c, -s], [s, c]];
        Self {
            m,
            t: [
                center[0] - (c * center[0] - s * center[1]),
                center[1] - (s * center[0] + c * center[1]),
            ],
        }
    }

    /// Symétrie par rapport à la droite qui passe par `a` et `b` ; `None` si les deux points
    /// sont confondus.
    pub fn mirror(a: Point, b: Point) -> Option<Self> {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len2 = dx * dx + dy * dy;
        if len2 < 1e-6 {
            return None;
        }
        // Réflexion : 2·u·uᵀ − I, u unitaire porté par l'axe.
        let (ux, uy) = (dx * dx / len2, dy * dy / len2);
        let uxy = dx * dy / len2;
        let m = [[2.0 * ux - 1.0, 2.0 * uxy], [2.0 * uxy, 2.0 * uy - 1.0]];
        Some(Self {
            m,
            t: [
                a[0] - (m[0][0] * a[0] + m[0][1] * a[1]),
                a[1] - (m[1][0] * a[0] + m[1][1] * a[1]),
            ],
        })
    }

    /// Isométries qui portent chaque segment `avant` sur son segment `après`, à `tolerance` mm
    /// près ; aucune s'ils n'ont pas bougé d'un bloc, deux s'ils sont parallèles et de même
    /// milieu le long de leur direction. Un segment peut changer de sens : une symétrie
    /// retourne les murs ([`Transform::wall`]).
    pub fn between(segments: &[([Point; 2], [Point; 2])], tolerance: f64) -> Vec<Self> {
        let length = |[a, b]: [Point; 2]| (b[0] - a[0]).hypot(b[1] - a[1]);
        // Le plus long segment donne l'angle le plus juste.
        let longest = segments
            .iter()
            .max_by(|x, y| length(x.0).total_cmp(&length(y.0)));
        let Some(&(from, to)) = longest else {
            return Vec::new();
        };
        if length(from) < 1.0 || length(to) < 1.0 {
            return Vec::new();
        }
        let unit = |s: [Point; 2]| {
            let l = length(s);
            [(s[1][0] - s[0][0]) / l, (s[1][1] - s[0][1]) / l]
        };
        let mid = |[a, b]: [Point; 2]| [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
        let near = |a: Point, b: Point| (a[0] - b[0]).hypot(a[1] - b[1]) <= tolerance;
        let u = unit(from);
        [(false, false), (true, true), (true, false), (false, true)]
            .into_iter()
            .map(|(reflected, reversed)| {
                let v = unit(if reversed { [to[1], to[0]] } else { to });
                let m = if reflected {
                    let (c, s) = (u[0] * v[0] - u[1] * v[1], u[0] * v[1] + u[1] * v[0]);
                    [[c, s], [s, -c]]
                } else {
                    let (c, s) = (u[0] * v[0] + u[1] * v[1], u[0] * v[1] - u[1] * v[0]);
                    [[c, -s], [s, c]]
                };
                let mut t = Self { m, t: [0.0, 0.0] };
                let (a, b) = (t.point_raw(mid(from)), mid(to));
                t.t = [b[0] - a[0], b[1] - a[1]];
                t
            })
            .filter(|t| {
                segments.iter().all(|([a, b], [c, d])| {
                    let (a, b) = (t.point_raw(*a), t.point_raw(*b));
                    (near(a, *c) && near(b, *d)) || (near(a, *d) && near(b, *c))
                })
            })
            .collect()
    }

    /// Simple déplacement, sans rotation ni symétrie.
    pub fn is_translation(&self) -> bool {
        let [[a, b], [c, d]] = self.m;
        [a - 1.0, b, c, d - 1.0].iter().all(|x| x.abs() < 1e-6)
    }

    /// Composition : `self` puis `then`.
    pub fn then(&self, then: &Transform) -> Transform {
        let a = &then.m;
        let b = &self.m;
        Transform {
            m: [
                [
                    a[0][0] * b[0][0] + a[0][1] * b[1][0],
                    a[0][0] * b[0][1] + a[0][1] * b[1][1],
                ],
                [
                    a[1][0] * b[0][0] + a[1][1] * b[1][0],
                    a[1][0] * b[0][1] + a[1][1] * b[1][1],
                ],
            ],
            t: then.point_raw(self.t),
        }
    }

    fn point_raw(&self, p: Point) -> Point {
        [
            self.m[0][0] * p[0] + self.m[0][1] * p[1] + self.t[0],
            self.m[1][0] * p[0] + self.m[1][1] * p[1] + self.t[1],
        ]
    }

    /// Image d'un point, arrondie au centième de mm.
    pub fn point(&self, p: Point) -> Point {
        let q = self.point_raw(p);
        [round(q[0]), round(q[1])]
    }

    /// Image d'un vecteur (sans la translation).
    pub fn vector(&self, v: [f64; 2]) -> [f64; 2] {
        [
            self.m[0][0] * v[0] + self.m[0][1] * v[1],
            self.m[1][0] * v[0] + self.m[1][1] * v[1],
        ]
    }

    /// Vrai pour une symétrie (déterminant négatif) : le sens de parcours s'inverse.
    pub fn is_reflection(&self) -> bool {
        self.m[0][0] * self.m[1][1] - self.m[0][1] * self.m[1][0] < 0.0
    }

    /// Orientation d'un élément dont le devant regarde vers `(-sin r, cos r)` (convention des
    /// objets et des appareils), après transformation : le devant est transformé comme un
    /// vecteur. Degrés dans `[0, 360)`, au millième.
    pub fn rotation_deg(&self, r: f64) -> f64 {
        let t = r.to_radians();
        let f = self.vector([-t.sin(), t.cos()]);
        // Devant (-sin r', cos r') : r' = atan2(-fx, fy).
        let a = (-f[0]).atan2(f[1]).to_degrees();
        let a = ((a * 1000.0).round() / 1000.0 + 360.0) % 360.0;
        if a.abs() < 1e-9 || (a - 360.0).abs() < 1e-9 {
            0.0
        } else {
            a
        }
    }

    /// Distance le long d'un mur après transformation : une symétrie retourne le mur
    /// ([`Transform::wall`]), donc une position à `offset` du départ passe à `length − offset`.
    pub fn along(&self, length: f64, offset: f64) -> f64 {
        if self.is_reflection() {
            round(length - offset)
        } else {
            offset
        }
    }

    /// Mur transformé, baies, niches et doublages compris. Une symétrie inverse le départ et
    /// la fin pour garder l'extérieur à droite du tracé (S03.2) : les faces gauche et droite
    /// restent les mêmes, les positions le long du tracé se mesurent depuis le nouveau départ
    /// et les paumelles passent à l'autre bord du tableau (S01.9/REQ-06).
    pub fn wall(&self, w: &Wall) -> Wall {
        let mut out = w.clone();
        let (s, e) = (self.point(w.start), self.point(w.end));
        if !self.is_reflection() {
            out.start = s;
            out.end = e;
            return out;
        }
        out.start = e;
        out.end = s;
        let len = w.length();
        for o in out.openings.iter_mut() {
            o.offset = round((len - o.offset - o.width).max(0.0));
            o.hinge_side = match o.hinge_side {
                HingeSide::Start => HingeSide::End,
                HingeSide::End => HingeSide::Start,
            };
        }
        for n in out.niches.iter_mut() {
            n.offset = round((len - n.offset - n.width).max(0.0));
        }
        for l in out.linings.iter_mut() {
            let (from, to) = (l.from, l.to);
            l.from = to.map(|t| round((len - t).max(0.0)));
            l.to = from.map(|f| round((len - f).max(0.0)));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: Point, b: Point) -> bool {
        (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6
    }

    #[test]
    fn rotation_et_symetrie() {
        let r = Transform::rotation([0.0, 0.0], 90.0);
        assert!(near(r.point([1000.0, 0.0]), [0.0, 1000.0]));
        assert!(!r.is_reflection());
        let m = Transform::mirror([0.0, 0.0], [0.0, 1.0]).unwrap();
        assert!(near(m.point([1000.0, 250.0]), [-1000.0, 250.0]));
        assert!(m.is_reflection());
        assert!(Transform::mirror([1.0, 1.0], [1.0, 1.0]).is_none());
        // Axe oblique y = x.
        let d = Transform::mirror([0.0, 0.0], [5.0, 5.0]).unwrap();
        assert!(near(d.point([3.0, 1.0]), [1.0, 3.0]));
        // Composition.
        let c = Transform::translation([10.0, 0.0]).then(&r);
        assert!(near(c.point([0.0, 0.0]), [0.0, 10.0]));
    }

    #[test]
    fn orientation() {
        // Devant vers +y (0°), symétrie d'axe vertical : devant toujours vers +y.
        let m = Transform::mirror([0.0, 0.0], [0.0, 1.0]).unwrap();
        assert_eq!(m.rotation_deg(0.0), 0.0);
        // Devant vers -x (90°) : retourné vers +x (270°).
        assert_eq!(m.rotation_deg(90.0), 270.0);
        let r = Transform::rotation([0.0, 0.0], 60.0);
        assert_eq!(r.rotation_deg(330.0), 30.0);
    }
}
