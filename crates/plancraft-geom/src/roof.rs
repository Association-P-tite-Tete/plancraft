//! Toitures simples (S15.4) : deux ou quatre pans plans posés sur le contour extérieur des murs
//! d'un niveau, avec débords d'égout et de rive, épaisseur de complexe et pignons.
//!
//! Seuls les paramètres de la toiture sont enregistrés ([`Roof`]) ; tout est recalculé ici depuis
//! les murs à chaque lecture : la toiture suit les murs extérieurs qui bougent (REQ-11) et la
//! hauteur des pignons reste liée à la toiture, jamais figée dans le mur (REQ-07).
//!
//! Méthode : le contour extérieur des murs (emprise, [`crate::slabs::footprint`]) est couvert par
//! son **rectangle englobant orienté** d'aire minimale (méthode classique des calipers sur
//! l'enveloppe convexe) ; s'il n'est pas lui-même un rectangle, la toiture est posée sur ce
//! rectangle et signalée simplifiée (REQ-08). Les pans sont des plans de même pente : deux pans
//! de part et d'autre d'un faîtage parallèle au grand côté (REQ-03), ou quatre pans dont les
//! arêtiers partent des angles à 45° en plan (croupes, REQ-02).
//!
//! Hauteurs : la sous-face des pans passe par la face extérieure des murs à la hauteur de base
//! (par défaut le haut du plus haut mur extérieur) ; le dessus est plus haut de l'épaisseur du
//! complexe mesurée à la verticale, `épaisseur / cos(pente)` (REQ-06). Longueurs en mm (INV-8).

use plancraft_model::{
    CeilingPlane, Level, Project, ProjectId, Roof, RoofShape, Wall, WallCategory,
};

use crate::{signed_area, Point, WallFrame};

/// Écart relatif d'aire sous lequel le contour est tenu pour le rectangle qui l'englobe.
pub const RECT_TOLERANCE: f64 = 0.005;
/// Angle sous lequel un mur est tenu pour perpendiculaire au faîtage (mur pignon), en degrés.
const GABLE_ANGLE_DEG: f64 = 2.0;
/// Marge, en plus de l'épaisseur du mur, pour reconnaître un mur au bout du rectangle, en mm.
const GABLE_MARGIN: f64 = 50.0;
/// Pignon le plus bas gardé (hauteur au-dessus du mur), en mm.
const MIN_GABLE: f64 = 1.0;

/// Point ou vecteur `[x, y, z]` en millimètres.
pub type P3 = [f64; 3];

/// Rectangle orienté : centre, axes unitaires `u` (longueur) et `v` (`u` tourné de 90° à gauche)
/// et demi-côtés.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OrientedRect {
    pub center: Point,
    pub u: Point,
    pub v: Point,
    pub half_u: f64,
    pub half_v: f64,
}

impl OrientedRect {
    /// Point de coordonnées locales `(a, b)`.
    pub fn at(&self, a: f64, b: f64) -> Point {
        [
            self.center[0] + self.u[0] * a + self.v[0] * b,
            self.center[1] + self.u[1] * a + self.v[1] * b,
        ]
    }

    /// Coordonnées locales `(a, b)` d'un point.
    pub fn local(&self, q: Point) -> (f64, f64) {
        let d = [q[0] - self.center[0], q[1] - self.center[1]];
        (
            d[0] * self.u[0] + d[1] * self.u[1],
            d[0] * self.v[0] + d[1] * self.v[1],
        )
    }

    /// Les quatre coins, sens trigonométrique.
    pub fn corners(&self) -> [Point; 4] {
        let (l, w) = (self.half_u, self.half_v);
        [
            self.at(-l, -w),
            self.at(l, -w),
            self.at(l, w),
            self.at(-l, w),
        ]
    }

    pub fn area(&self) -> f64 {
        4.0 * self.half_u * self.half_v
    }

    /// Même rectangle, axes échangés (`u` devient l'ancien `v`).
    fn turned(&self) -> Self {
        Self {
            center: self.center,
            u: self.v,
            v: [-self.u[0], -self.u[1]],
            half_u: self.half_v,
            half_v: self.half_u,
        }
    }
}

/// Enveloppe convexe, sens trigonométrique (chaîne monotone d'Andrew, 1979).
pub fn convex_hull(points: &[Point]) -> Vec<Point> {
    let mut pts: Vec<Point> = points
        .iter()
        .copied()
        .filter(|p| p[0].is_finite() && p[1].is_finite())
        .collect();
    pts.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    pts.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9);
    if pts.len() < 3 {
        return pts;
    }
    let cross = |o: Point, a: Point, b: Point| {
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    };
    let mut hull: Vec<Point> = Vec::with_capacity(2 * pts.len());
    for pass in 0..2 {
        let start = hull.len();
        let iter: Box<dyn Iterator<Item = &Point>> = if pass == 0 {
            Box::new(pts.iter())
        } else {
            Box::new(pts.iter().rev())
        };
        for &p in iter {
            while hull.len() >= start + 2
                && cross(hull[hull.len() - 2], hull[hull.len() - 1], p) <= 1e-9
            {
                hull.pop();
            }
            hull.push(p);
        }
        hull.pop();
    }
    hull
}

/// Rectangle aligné sur la direction `u` (unitaire) qui englobe les points.
fn rect_along(points: &[Point], u: Point) -> OrientedRect {
    let v = [-u[1], u[0]];
    let (mut a0, mut a1, mut b0, mut b1) = (
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
    );
    for q in points {
        let a = q[0] * u[0] + q[1] * u[1];
        let b = q[0] * v[0] + q[1] * v[1];
        a0 = a0.min(a);
        a1 = a1.max(a);
        b0 = b0.min(b);
        b1 = b1.max(b);
    }
    let (am, bm) = ((a0 + a1) / 2.0, (b0 + b1) / 2.0);
    OrientedRect {
        center: [u[0] * am + v[0] * bm, u[1] * am + v[1] * bm],
        u,
        v,
        half_u: (a1 - a0) / 2.0,
        half_v: (b1 - b0) / 2.0,
    }
}

/// Rectangle englobant orienté des points (REQ-08) : `u` suit `direction_deg` s'il est donné,
/// sinon c'est le rectangle d'aire minimale (un de ses côtés porte un côté de l'enveloppe
/// convexe) et `u` suit son plus grand côté (REQ-03). `None` sans trois points non alignés.
pub fn oriented_rect(points: &[Point], direction_deg: Option<f64>) -> Option<OrientedRect> {
    let hull = convex_hull(points);
    if hull.len() < 3 {
        return None;
    }
    if let Some(deg) = direction_deg {
        let r = deg.to_radians();
        return Some(rect_along(&hull, [r.cos(), r.sin()]));
    }
    let mut best: Option<OrientedRect> = None;
    let n = hull.len();
    for k in 0..n {
        let (a, b) = (hull[k], hull[(k + 1) % n]);
        let e = [b[0] - a[0], b[1] - a[1]];
        let l = e[0].hypot(e[1]);
        if l < 1e-9 {
            continue;
        }
        let r = rect_along(&hull, [e[0] / l, e[1] / l]);
        // Aire arrondie au mm² : des côtés d'équerre donnent le même rectangle, le premier gagne.
        if best.is_none_or(|b| r.area() < b.area() - 1.0) {
            best = Some(r);
        }
    }
    let r = best?;
    Some(if r.half_u + 1e-9 < r.half_v {
        r.turned()
    } else {
        r
    })
}

/// Pan de toiture : contour en plan du dessus (convexe, sens trigonométrique) et plan du dessus
/// `z = a·x + b·y + c`.
#[derive(Debug, Clone, PartialEq)]
pub struct Pan {
    pub outline: Vec<Point>,
    pub plane: [f64; 3],
}

impl Pan {
    /// Altitude du dessus au point `q`.
    pub fn top(&self, q: Point) -> f64 {
        self.plane[0] * q[0] + self.plane[1] * q[1] + self.plane[2]
    }

    /// Direction horizontale unitaire de la plus grande pente, vers le bas.
    pub fn downhill(&self) -> Point {
        let l = self.plane[0].hypot(self.plane[1]);
        if l < 1e-12 {
            [0.0, 0.0]
        } else {
            [-self.plane[0] / l, -self.plane[1] / l]
        }
    }
}

/// Mur pignon prolongé jusqu'au rampant (REQ-07) : partie au-dessus du haut du mur.
#[derive(Debug, Clone, PartialEq)]
pub struct Gable {
    pub wall_id: ProjectId,
    /// Repère du mur (faces `lo` et `hi`).
    pub frame: WallFrame,
    /// Contour dans le plan du mur, `[t, z]` : `t` le long du tracé depuis son départ, `z`
    /// altitude absolue ; convexe, sens trigonométrique.
    pub outline: Vec<Point>,
    /// Altitude du haut du mur (bas du pignon).
    pub base: f64,
}

impl Gable {
    /// Altitude du haut du pignon à l'abscisse `t` le long du tracé (bas du pignon hors de son
    /// étendue).
    pub fn top_at(&self, t: f64) -> f64 {
        let n = self.outline.len();
        let mut best = self.base;
        for k in 0..n {
            let (p, q) = (self.outline[k], self.outline[(k + 1) % n]);
            let (lo, hi) = (p[0].min(q[0]), p[0].max(q[0]));
            if t < lo - 1e-9 || t > hi + 1e-9 {
                continue;
            }
            let z = if (q[0] - p[0]).abs() < 1e-9 {
                p[1].max(q[1])
            } else {
                p[1] + (q[1] - p[1]) * (t - p[0]) / (q[0] - p[0])
            };
            best = best.max(z);
        }
        best
    }

    /// Faces planes du pignon en 3D (deux faces du mur et chants), chacune convexe, sommets
    /// tournés dans le sens trigonométrique vus de l'extérieur du solide.
    pub fn faces(&self) -> Vec<Vec<P3>> {
        let f = &self.frame;
        let pt = |t: f64, o: f64, z: f64| {
            let q = f.at(t, o);
            [q[0], q[1], z]
        };
        // Le contour (t, z) est trigonométrique vu depuis la face `lo` (normale −n) : la face
        // `hi` (normale n) le prend à rebours.
        let lo: Vec<P3> = self.outline.iter().map(|q| pt(q[0], f.lo, q[1])).collect();
        let mut hi: Vec<P3> = self.outline.iter().map(|q| pt(q[0], f.hi, q[1])).collect();
        hi.reverse();
        let mut out = vec![hi, lo];
        let n = self.outline.len();
        for k in 0..n {
            let (a, b) = (self.outline[k], self.outline[(k + 1) % n]);
            out.push(vec![
                pt(a[0], f.hi, a[1]),
                pt(b[0], f.hi, b[1]),
                pt(b[0], f.lo, b[1]),
                pt(a[0], f.lo, a[1]),
            ]);
        }
        out
    }
}

/// Toiture calculée.
#[derive(Debug, Clone, PartialEq)]
pub struct RoofGeometry {
    pub roof_id: ProjectId,
    pub level_id: ProjectId,
    /// Rectangle couvert : faces extérieures des murs, sans les débords.
    pub rect: OrientedRect,
    pub pans: Vec<Pan>,
    /// Épaisseur du complexe à la verticale, en mm.
    pub vertical_thickness: f64,
    /// Altitude de la sous-face au droit de la face extérieure des murs.
    pub eave_z: f64,
    /// Faîtage, sur le dessus des pans (un point pour une pyramide).
    pub ridge: [P3; 2],
    /// Pente en degrés.
    pub pitch_deg: f64,
    /// Contour non rectangulaire : toiture posée sur le rectangle englobant (REQ-08).
    pub simplified: bool,
    /// Murs pignons prolongés (deux pans seulement).
    pub gables: Vec<Gable>,
}

/// Toiture impossible à calculer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoofError {
    /// Aucun mur extérieur (hors cloisons) sur le niveau, ou contour dégénéré.
    NoExteriorWalls,
}

impl RoofGeometry {
    /// Altitude du dessus de la toiture au point `q` (plus bas des pans : arêtiers et faîtage
    /// tombent juste) ; `None` hors du contour des pans.
    pub fn top_at(&self, q: Point) -> Option<f64> {
        let inside = self.pans.iter().any(|p| contains(&p.outline, q));
        inside.then(|| {
            self.pans
                .iter()
                .map(|p| p.top(q))
                .fold(f64::INFINITY, f64::min)
        })
    }

    /// Altitude de la sous-face au point `q`.
    pub fn underside_at(&self, q: Point) -> Option<f64> {
        self.top_at(q).map(|z| z - self.vertical_thickness)
    }

    /// Faces planes de chaque pan en 3D (dessus, dessous, chants), chacune convexe, sommets dans
    /// le sens trigonométrique vus de l'extérieur : `(indice du pan, sommets)`.
    pub fn faces(&self) -> Vec<(usize, Vec<P3>)> {
        let mut out = Vec::new();
        let t = self.vertical_thickness;
        for (i, pan) in self.pans.iter().enumerate() {
            let top: Vec<P3> = pan
                .outline
                .iter()
                .map(|q| [q[0], q[1], pan.top(*q)])
                .collect();
            let mut bottom: Vec<P3> = top.iter().map(|p| [p[0], p[1], p[2] - t]).collect();
            bottom.reverse();
            let n = top.len();
            for k in 0..n {
                let (a, b) = (top[k], top[(k + 1) % n]);
                out.push((
                    i,
                    vec![[a[0], a[1], a[2] - t], [b[0], b[1], b[2] - t], b, a],
                ));
            }
            out.push((i, top));
            out.push((i, bottom));
        }
        out
    }

    /// Plans de plafond rampant dérivés de la sous-face des pans (REQ-10, S04.4) : hauteurs
    /// depuis le dessus du plancher du niveau `level`.
    pub fn ceiling_planes(&self, level: &Level) -> Vec<CeilingPlane> {
        let tan = self.pitch_deg.to_radians().tan();
        let c = self.rect.center;
        self.pans
            .iter()
            .map(|pan| {
                let down = pan.downhill();
                // Point de la ligne basse (sous-face à `eave_z`) sur la pente passant par le
                // centre.
                let h = pan.top(c) - self.vertical_thickness - self.eave_z;
                let d = if tan > 1e-12 { h / tan } else { 0.0 };
                let p0 = [c[0] + down[0] * d, c[1] + down[1] * d];
                // La hauteur croît vers la gauche de la ligne : direction = montée tournée de
                // −90°.
                let dir = [-down[1], down[0]];
                CeilingPlane {
                    low_line: [p0, [p0[0] + dir[0] * 1000.0, p0[1] + dir[1] * 1000.0]],
                    low_height: self.eave_z - level.elevation,
                    slope_deg: self.pitch_deg,
                }
            })
            .collect()
    }
}

/// Murs extérieurs d'un niveau : tous les murs hors cloisons.
pub fn exterior_walls(level: &Level) -> Vec<Wall> {
    level
        .walls
        .iter()
        .filter(|w| w.category == WallCategory::Wall)
        .map(|w| Wall {
            openings: Vec::new(),
            niches: Vec::new(),
            ..w.clone()
        })
        .collect()
}

/// Point dans un polygone (pair-impair, bord compris à 1e-6 près).
pub(crate) fn contains(poly: &[Point], q: Point) -> bool {
    let n = poly.len();
    if n < 3 {
        return false;
    }
    let mut inside = false;
    for k in 0..n {
        let (a, b) = (poly[k], poly[(k + 1) % n]);
        // Sur le bord.
        let e = [b[0] - a[0], b[1] - a[1]];
        let l = e[0].hypot(e[1]);
        if l > 0.0 {
            let t = ((q[0] - a[0]) * e[0] + (q[1] - a[1]) * e[1]) / (l * l);
            let cr = (e[0] * (q[1] - a[1]) - e[1] * (q[0] - a[0])) / l;
            if (-1e-9..=1.0 + 1e-9).contains(&t) && cr.abs() < 1e-6 {
                return true;
            }
        }
        if (a[1] > q[1]) != (b[1] > q[1]) {
            let x = a[0] + (q[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1]);
            if q[0] < x {
                inside = !inside;
            }
        }
    }
    inside
}

/// Plan monde d'un plan local `z = c0 + ka·a + kb·b`.
fn world_plane(r: &OrientedRect, c0: f64, ka: f64, kb: f64) -> [f64; 3] {
    let a = ka * r.u[0] + kb * r.v[0];
    let b = ka * r.u[1] + kb * r.v[1];
    [a, b, c0 - a * r.center[0] - b * r.center[1]]
}

fn dedup_ring(mut ring: Vec<Point>) -> Vec<Point> {
    ring.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6);
    if ring.len() > 1 {
        let (f, l) = (ring[0], ring[ring.len() - 1]);
        if (f[0] - l[0]).abs() < 1e-6 && (f[1] - l[1]).abs() < 1e-6 {
            ring.pop();
        }
    }
    ring
}

/// Calcule la toiture `roof` du niveau `level` (REQ-01 à REQ-08).
pub fn compute(p: &Project, level: &Level, roof: &Roof) -> Result<RoofGeometry, RoofError> {
    let walls = exterior_walls(level);
    if walls.is_empty() {
        return Err(RoofError::NoExteriorWalls);
    }
    let rings = crate::slabs::footprint(&walls, &p.wall_types);
    // Anneaux extérieurs seulement (les cours intérieures restent sous la toiture).
    let outer: Vec<&Vec<Point>> = rings
        .iter()
        .enumerate()
        .filter(|(k, r)| {
            !r.is_empty()
                && !rings
                    .iter()
                    .enumerate()
                    .any(|(j, o)| j != *k && crate::elevation::contains(o, r[0]))
        })
        .map(|(_, r)| r)
        .collect();
    let points: Vec<Point> = outer.iter().flat_map(|r| r.iter().copied()).collect();
    let rect =
        oriented_rect(&points, roof.ridge_direction_deg).ok_or(RoofError::NoExteriorWalls)?;
    let area: f64 = outer.iter().map(|r| signed_area(r).abs()).sum();
    let simplified = outer.len() != 1 || (rect.area() - area).abs() > RECT_TOLERANCE * rect.area();
    let base = roof
        .base_height
        .unwrap_or_else(|| walls.iter().map(|w| w.height).fold(0.0, f64::max));
    let pitch = roof.pitch_deg.to_radians();
    let tan = pitch.tan();
    let vt = roof.thickness / pitch.cos();
    let eave_z = level.elevation + base;
    let top0 = eave_z + vt;
    let e = roof.eave_overhang;
    let mut pans = Vec::new();
    let ridge;
    let mut gables = Vec::new();
    let geo_rect;
    match roof.shape {
        RoofShape::Gable => {
            let r = rect;
            let (l, w, g) = (r.half_u, r.half_v, roof.verge_overhang);
            let local = |pts: [(f64, f64); 4]| pts.map(|(a, b)| r.at(a, b)).to_vec();
            pans.push(Pan {
                outline: local([(-l - g, 0.0), (l + g, 0.0), (l + g, w + e), (-l - g, w + e)]),
                plane: world_plane(&r, top0 + w * tan, 0.0, -tan),
            });
            pans.push(Pan {
                outline: local([
                    (-l - g, -w - e),
                    (l + g, -w - e),
                    (l + g, 0.0),
                    (-l - g, 0.0),
                ]),
                plane: world_plane(&r, top0 + w * tan, 0.0, tan),
            });
            let a = r.at(-l - g, 0.0);
            let b = r.at(l + g, 0.0);
            let zr = top0 + w * tan;
            ridge = [[a[0], a[1], zr], [b[0], b[1], zr]];
            // Pignons : murs perpendiculaires au faîtage, aux deux bouts du rectangle.
            let sin_max = GABLE_ANGLE_DEG.to_radians().sin();
            for w0 in level
                .walls
                .iter()
                .filter(|x| x.category == WallCategory::Wall)
            {
                let len = w0.length();
                if len < 1e-6 {
                    continue;
                }
                let d = [
                    (w0.end[0] - w0.start[0]) / len,
                    (w0.end[1] - w0.start[1]) / len,
                ];
                if (d[0] * r.u[0] + d[1] * r.u[1]).abs() > sin_max {
                    continue;
                }
                let mid = [
                    (w0.start[0] + w0.end[0]) / 2.0,
                    (w0.start[1] + w0.end[1]) / 2.0,
                ];
                let (am, _) = r.local(mid);
                if am.abs() < l - w0.thickness - GABLE_MARGIN {
                    continue;
                }
                let wall_top = level.elevation + w0.height;
                let under = |t: f64| {
                    let q = [w0.start[0] + d[0] * t, w0.start[1] + d[1] * t];
                    let (_, b) = r.local(q);
                    eave_z + (w - b.abs()) * tan
                };
                let mut ts = vec![0.0, len];
                let (_, b0) = r.local(w0.start);
                let (_, b1) = r.local(w0.end);
                if (b0 > 0.0) != (b1 > 0.0) && (b1 - b0).abs() > 1e-9 {
                    ts.insert(1, b0 / (b0 - b1) * len);
                }
                // Contour : bas du mur de 0 à len, puis haut de len à 0 ; coupé à z ≥ haut du mur.
                let mut poly: Vec<Point> = vec![[0.0, wall_top], [len, wall_top]];
                for t in ts.iter().rev() {
                    poly.push([*t, under(*t)]);
                }
                let poly = dedup_ring(clip_above(&poly, wall_top));
                if poly.len() < 3 || poly.iter().all(|q| q[1] < wall_top + MIN_GABLE) {
                    continue;
                }
                let poly = if signed_area(&poly) < 0.0 {
                    poly.into_iter().rev().collect()
                } else {
                    poly
                };
                gables.push(Gable {
                    wall_id: w0.id,
                    frame: WallFrame::of(w0, &p.wall_types),
                    outline: poly,
                    base: wall_top,
                });
            }
            geo_rect = r;
        }
        RoofShape::Hip => {
            let r = if rect.half_u + 1e-9 < rect.half_v {
                rect.turned()
            } else {
                rect
            };
            let (l, w) = (r.half_u, r.half_v);
            let (lh, wh) = (l + e, w + e);
            let k = lh - wh;
            let local =
                |pts: &[(f64, f64)]| dedup_ring(pts.iter().map(|&(a, b)| r.at(a, b)).collect());
            pans.push(Pan {
                outline: local(&[(-k, 0.0), (k, 0.0), (lh, wh), (-lh, wh)]),
                plane: world_plane(&r, top0 + w * tan, 0.0, -tan),
            });
            pans.push(Pan {
                outline: local(&[(-lh, -wh), (lh, -wh), (k, 0.0), (-k, 0.0)]),
                plane: world_plane(&r, top0 + w * tan, 0.0, tan),
            });
            pans.push(Pan {
                outline: local(&[(lh, -wh), (lh, wh), (k, 0.0)]),
                plane: world_plane(&r, top0 + l * tan, -tan, 0.0),
            });
            pans.push(Pan {
                outline: local(&[(-lh, wh), (-lh, -wh), (-k, 0.0)]),
                plane: world_plane(&r, top0 + l * tan, tan, 0.0),
            });
            let a = r.at(-k, 0.0);
            let b = r.at(k, 0.0);
            let zr = top0 + w * tan;
            ridge = [[a[0], a[1], zr], [b[0], b[1], zr]];
            geo_rect = r;
        }
    }
    Ok(RoofGeometry {
        roof_id: roof.id,
        level_id: level.id,
        rect: geo_rect,
        pans,
        vertical_thickness: vt,
        eave_z,
        ridge,
        pitch_deg: roof.pitch_deg,
        simplified,
        gables,
    })
}

/// Polygone `[t, z]` coupé au demi-plan `z ≥ bound` (Sutherland et Hodgman).
fn clip_above(poly: &[Point], bound: f64) -> Vec<Point> {
    let n = poly.len();
    let mut out = Vec::new();
    for k in 0..n {
        let (a, b) = (poly[k], poly[(k + 1) % n]);
        let (ia, ib) = (a[1] >= bound - 1e-9, b[1] >= bound - 1e-9);
        if ia {
            out.push(a);
        }
        if ia != ib {
            let t = (bound - a[1]) / (b[1] - a[1]);
            out.push([a[0] + t * (b[0] - a[0]), bound]);
        }
    }
    out
}

/// Toitures calculables du niveau `level`.
pub fn level_roofs(p: &Project, level: &Level) -> Vec<RoofGeometry> {
    level
        .roofs
        .iter()
        .filter_map(|r| compute(p, level, r).ok())
        .collect()
}
