//! Calculs de la vue 3D (S06.2) : caméra orbite et visite, matrices de projection, rayon sous un
//! pixel, collisions de la visite avec les murs.
//!
//! Repère du projet en millimètres : x vers l'est, y vers le nord, z vers le haut (altitude
//! absolue). Matrices en lignes (`m[ligne][colonne]`, un point est une colonne) ; profondeur de
//! 0 (près) à 1 (loin), comme WebGPU. Méthodes classiques et publiques : matrice « regarder
//! vers », perspective et projection orthographique de la littérature graphique, intersection
//! rayon-triangle de Möller et Trumbore (1997).

use plancraft_model::{Level, Wall, WallType};

use crate::rooms::Region;
use crate::{Point, WallFrame};

/// Point ou vecteur `[x, y, z]` en millimètres.
pub type P3 = [f64; 3];
/// Matrice 4 × 4 en lignes.
pub type Mat4 = [[f64; 4]; 4];

/// Élévation maximale de la caméra en orbite, en degrés : jamais à la verticale exacte (le haut de
/// l'image resterait indéfini).
pub const MAX_PITCH_DEG: f64 = 85.0;
/// Distance minimale entre la caméra et le point visé en orbite, en mm.
pub const MIN_DISTANCE: f64 = 100.0;
/// Rayon du corps du visiteur pour les collisions, en mm.
pub const WALK_RADIUS: f64 = 250.0;
/// Hauteur d'allège au-dessous de laquelle une baie se franchit en visite (porte, porte-fenêtre),
/// en mm.
pub const STEP_OVER: f64 = 200.0;

pub fn add(a: P3, b: P3) -> P3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn sub(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn scale(a: P3, k: f64) -> P3 {
    [a[0] * k, a[1] * k, a[2] * k]
}

pub fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross(a: P3, b: P3) -> P3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub fn length(a: P3) -> f64 {
    dot(a, a).sqrt()
}

/// Vecteur unitaire ; le vecteur nul reste nul.
pub fn normalize(a: P3) -> P3 {
    let l = length(a);
    if l < 1e-12 {
        [0.0; 3]
    } else {
        scale(a, 1.0 / l)
    }
}

/// Caméra perspective : position, point visé, angle de champ vertical.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera3 {
    pub position: P3,
    pub target: P3,
    pub fov_deg: f64,
}

/// Repère de la caméra : avant, droite, haut (unitaires).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Basis {
    pub forward: P3,
    pub right: P3,
    pub up: P3,
}

impl Camera3 {
    /// Repère de la caméra, le haut tourné vers `+z`.
    pub fn basis(&self) -> Basis {
        let forward = normalize(sub(self.target, self.position));
        let mut right = normalize(cross(forward, [0.0, 0.0, 1.0]));
        if length(right) < 0.5 {
            // Regard vertical : la droite suit `+x`.
            right = [1.0, 0.0, 0.0];
        }
        let up = cross(right, forward);
        Basis { forward, right, up }
    }

    /// Distance de la caméra au point visé.
    pub fn distance(&self) -> f64 {
        length(sub(self.position, self.target))
    }

    /// Tourne la caméra autour du point visé (REQ-03) : `yaw_deg` autour de la verticale (positif :
    /// sens trigonométrique vu de dessus), `pitch_deg` en élévation (positif : vers le haut),
    /// bornée à ±[`MAX_PITCH_DEG`]. La distance et le point visé ne changent pas.
    pub fn orbit(&self, yaw_deg: f64, pitch_deg: f64) -> Self {
        let v = sub(self.position, self.target);
        let r = length(v).max(MIN_DISTANCE);
        let az = v[1].atan2(v[0]) + yaw_deg.to_radians();
        let el = ((v[2] / r).clamp(-1.0, 1.0).asin() + pitch_deg.to_radians())
            .clamp(-MAX_PITCH_DEG.to_radians(), MAX_PITCH_DEG.to_radians());
        Self {
            position: add(
                self.target,
                [
                    r * el.cos() * az.cos(),
                    r * el.cos() * az.sin(),
                    r * el.sin(),
                ],
            ),
            ..*self
        }
    }

    /// Rapproche (`factor` < 1) ou éloigne la caméra du point visé, sans descendre sous
    /// [`MIN_DISTANCE`].
    pub fn dolly(&self, factor: f64) -> Self {
        let v = sub(self.position, self.target);
        let r = length(v);
        if r < 1e-9 {
            return *self;
        }
        let k = (r * factor).max(MIN_DISTANCE) / r;
        Self {
            position: add(self.target, scale(v, k)),
            ..*self
        }
    }

    /// Direction horizontale du regard (unitaire) ; `+y` si le regard est vertical.
    pub fn heading(&self) -> Point {
        let f = sub(self.target, self.position);
        let l = f[0].hypot(f[1]);
        if l < 1e-9 {
            [0.0, 1.0]
        } else {
            [f[0] / l, f[1] / l]
        }
    }

    /// Matrice de vue (repère du monde → repère de la caméra, regard vers `-z`).
    pub fn view(&self) -> Mat4 {
        look_at(self.position, self.target)
    }

    /// Matrice vue-projection pour une image de rapport `aspect` (largeur / hauteur).
    pub fn view_proj(&self, aspect: f64, near: f64, far: f64) -> Mat4 {
        mul(&perspective(self.fov_deg, aspect, near, far), &self.view())
    }

    /// Rayon partant de la caméra et passant par le pixel `px` (origine en haut à gauche) d'une
    /// image `viewport` : origine et direction unitaire (sélection, REQ-10).
    pub fn ray(&self, viewport: [u32; 2], px: [f64; 2]) -> (P3, P3) {
        let (w, h) = (f64::from(viewport[0].max(1)), f64::from(viewport[1].max(1)));
        let x = 2.0 * px[0] / w - 1.0;
        let y = 1.0 - 2.0 * px[1] / h;
        let t = (self.fov_deg.to_radians() / 2.0).tan();
        let b = self.basis();
        let dir = add(
            b.forward,
            add(scale(b.right, x * t * w / h), scale(b.up, y * t)),
        );
        (self.position, normalize(dir))
    }

    /// Pixel où se projette `p` ; `None` derrière la caméra.
    pub fn project(&self, viewport: [u32; 2], p: P3) -> Option<[f64; 2]> {
        let (w, h) = (f64::from(viewport[0].max(1)), f64::from(viewport[1].max(1)));
        let b = self.basis();
        let v = sub(p, self.position);
        let z = dot(v, b.forward);
        if z <= 1e-9 {
            return None;
        }
        let t = (self.fov_deg.to_radians() / 2.0).tan();
        let x = dot(v, b.right) / (z * t * w / h);
        let y = dot(v, b.up) / (z * t);
        Some([(x + 1.0) * w / 2.0, (1.0 - y) * h / 2.0])
    }
}

/// Produit de matrices `a · b`.
pub fn mul(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut m = [[0.0; 4]; 4];
    for (i, row) in m.iter_mut().enumerate() {
        for (j, v) in row.iter_mut().enumerate() {
            *v = (0..4).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    m
}

/// Transforme un point (coordonnées homogènes, `w` = 1) et divise par `w`.
pub fn transform(m: &Mat4, p: P3) -> P3 {
    let v = [p[0], p[1], p[2], 1.0];
    let r: Vec<f64> = (0..4)
        .map(|i| (0..4).map(|k| m[i][k] * v[k]).sum())
        .collect();
    [r[0] / r[3], r[1] / r[3], r[2] / r[3]]
}

/// Matrice « regarder vers » (main droite, le haut tourné vers `+z`).
pub fn look_at(eye: P3, target: P3) -> Mat4 {
    let b = Camera3 {
        position: eye,
        target,
        fov_deg: 60.0,
    }
    .basis();
    let (s, u, f) = (b.right, b.up, b.forward);
    [
        [s[0], s[1], s[2], -dot(s, eye)],
        [u[0], u[1], u[2], -dot(u, eye)],
        [-f[0], -f[1], -f[2], dot(f, eye)],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

/// Perspective (main droite, profondeur de 0 à 1) ; `fov_deg` vertical.
pub fn perspective(fov_deg: f64, aspect: f64, near: f64, far: f64) -> Mat4 {
    let f = 1.0 / (fov_deg.to_radians() / 2.0).tan();
    [
        [f / aspect, 0.0, 0.0, 0.0],
        [0.0, f, 0.0, 0.0],
        [0.0, 0.0, far / (near - far), near * far / (near - far)],
        [0.0, 0.0, -1.0, 0.0],
    ]
}

/// Projection orthographique (main droite, profondeur de 0 à 1) : boîte `[l, r] × [b, t]`,
/// profondeurs `near` à `far` devant l'œil.
pub fn orthographic(l: f64, r: f64, b: f64, t: f64, near: f64, far: f64) -> Mat4 {
    [
        [2.0 / (r - l), 0.0, 0.0, -(r + l) / (r - l)],
        [0.0, 2.0 / (t - b), 0.0, -(t + b) / (t - b)],
        [0.0, 0.0, 1.0 / (near - far), near / (near - far)],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

/// Matrice en colonnes et en `f32` (uniformes WGSL), relative à `origin` : le monde est d'abord
/// décalé de `origin` (sommets envoyés au GPU relatifs à l'origine de la scène, précision `f32`).
pub fn to_gpu(m: &Mat4, origin: P3) -> [[f32; 4]; 4] {
    let shift: Mat4 = [
        [1.0, 0.0, 0.0, origin[0]],
        [0.0, 1.0, 0.0, origin[1]],
        [0.0, 0.0, 1.0, origin[2]],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let m = mul(m, &shift);
    let mut out = [[0.0f32; 4]; 4];
    for (j, col) in out.iter_mut().enumerate() {
        for (i, v) in col.iter_mut().enumerate() {
            *v = m[i][j] as f32;
        }
    }
    out
}

/// Distance le long du rayon `o + t·d` jusqu'au triangle `abc` (Möller-Trumbore), `t` > 0.
pub fn ray_triangle(o: P3, d: P3, a: P3, b: P3, c: P3) -> Option<f64> {
    let e1 = sub(b, a);
    let e2 = sub(c, a);
    let p = cross(d, e2);
    let det = dot(e1, p);
    if det.abs() < 1e-12 {
        return None;
    }
    let inv = 1.0 / det;
    let s = sub(o, a);
    let u = dot(s, p) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = cross(s, e1);
    let v = dot(d, q) * inv;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = dot(e2, q) * inv;
    (t > 1e-6).then_some(t)
}

/// Le rayon `o + t·d` traverse la boîte `[min, max]` (méthode des tranches).
pub fn ray_box(o: P3, d: P3, min: P3, max: P3) -> bool {
    let (mut t0, mut t1) = (0.0f64, f64::INFINITY);
    for k in 0..3 {
        if d[k].abs() < 1e-12 {
            if o[k] < min[k] || o[k] > max[k] {
                return false;
            }
            continue;
        }
        let (a, b) = ((min[k] - o[k]) / d[k], (max[k] - o[k]) / d[k]);
        t0 = t0.max(a.min(b));
        t1 = t1.min(a.max(b));
        if t0 > t1 {
            return false;
        }
    }
    true
}

// --- Visite : collisions ---------------------------------------------------------------------

/// Obstacles de la visite sur un niveau (REQ-05) : chaque mur, privé de ses baies qui descendent
/// presque au sol (allège ≤ [`STEP_OVER`] : portes, portes-fenêtres). Une région par mur.
pub fn walk_obstacles(level: &Level, types: &[WallType]) -> Vec<Region> {
    // Contours des murs pleins : le plan coupe les baies, ici seules les portes s'ouvrent.
    let geom = crate::level_walls_typed(&solid_walls(&level.walls), types);
    level
        .walls
        .iter()
        .zip(&geom.pieces)
        .map(|(w, pieces)| {
            let region: Region = pieces
                .iter()
                .flat_map(|p| crate::slabs::ring_region(p))
                .collect();
            let f = WallFrame::of(w, types);
            let doors: Vec<Region> = w
                .openings
                .iter()
                .filter(|o| o.sill <= STEP_OVER)
                .map(|o| {
                    let [s, e] = o.span();
                    crate::slabs::ring_region(&f.rect(s, e, f.lo - 10.0, f.hi + 10.0))
                })
                .collect();
            if doors.is_empty() {
                region
            } else {
                crate::slabs::difference(&region, &crate::slabs::union(&doors))
            }
        })
        .collect()
}

/// Murs sans leurs ouvertures (contours pleins, percés ensuite à la hauteur de chaque baie).
pub fn solid_walls(walls: &[Wall]) -> Vec<Wall> {
    walls
        .iter()
        .map(|w| Wall {
            openings: Vec::new(),
            niches: Vec::new(),
            contact: Default::default(),
            photos: Vec::new(),
            ..w.clone()
        })
        .collect()
}

fn inside(region: &Region, p: Point) -> bool {
    let mut c = false;
    for ring in region {
        let n = ring.len();
        for i in 0..n {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            if (a[1] > p[1]) != (b[1] > p[1])
                && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0])
            {
                c = !c;
            }
        }
    }
    c
}

fn segment_distance(p: Point, a: Point, b: Point) -> f64 {
    let ab = [b[0] - a[0], b[1] - a[1]];
    let l2 = ab[0] * ab[0] + ab[1] * ab[1];
    let t = if l2 < 1e-12 {
        0.0
    } else {
        (((p[0] - a[0]) * ab[0] + (p[1] - a[1]) * ab[1]) / l2).clamp(0.0, 1.0)
    };
    (p[0] - a[0] - t * ab[0]).hypot(p[1] - a[1] - t * ab[1])
}

/// Le disque de centre `p` et de rayon `radius` touche un obstacle.
pub fn collides(obstacles: &[Region], p: Point, radius: f64) -> bool {
    obstacles.iter().any(|r| {
        inside(r, p)
            || r.iter().any(|ring| {
                let n = ring.len();
                (0..n).any(|i| segment_distance(p, ring[i], ring[(i + 1) % n]) < radius)
            })
    })
}

/// Longueur libre devant `from` dans la direction unitaire `dir`, en plan, jusqu'au premier
/// obstacle ; infinie si rien n'est devant (regard à l'entrée d'une visite, S24.24).
pub fn free_ahead(obstacles: &[Region], from: Point, dir: Point) -> f64 {
    let mut best = f64::INFINITY;
    for ring in obstacles.iter().flatten() {
        let n = ring.len();
        for i in 0..n {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            let e = [b[0] - a[0], b[1] - a[1]];
            let det = dir[0] * e[1] - dir[1] * e[0];
            if det.abs() < 1e-9 {
                continue;
            }
            let d = [a[0] - from[0], a[1] - from[1]];
            let t = (d[0] * e[1] - d[1] * e[0]) / det;
            let u = (d[0] * dir[1] - d[1] * dir[0]) / det;
            if t > 0.0 && (0.0..=1.0).contains(&u) {
                best = best.min(t);
            }
        }
    }
    best
}

/// Déplacement de la visite de `from` de `delta` (mm, en plan) sans traverser les obstacles
/// (REQ-05) : par petits pas ; un pas bloqué glisse le long des axes s'il le peut, sinon la
/// marche s'arrête devant l'obstacle. Rend la position atteinte et vrai si un obstacle a arrêté
/// ou dévié la marche. Partant d'une position déjà dans un mur, la marche est libre (pour en
/// sortir).
pub fn walk_step(obstacles: &[Region], from: Point, delta: Point, radius: f64) -> (Point, bool) {
    if collides(obstacles, from, radius) {
        return ([from[0] + delta[0], from[1] + delta[1]], false);
    }
    let len = delta[0].hypot(delta[1]);
    let n = (len / (radius / 4.0).max(1.0)).ceil().max(1.0) as usize;
    let step = [delta[0] / n as f64, delta[1] / n as f64];
    let mut p = from;
    let mut blocked = false;
    for _ in 0..n {
        let full = [p[0] + step[0], p[1] + step[1]];
        if !collides(obstacles, full, radius) {
            p = full;
            continue;
        }
        blocked = true;
        let x = [p[0] + step[0], p[1]];
        let y = [p[0], p[1] + step[1]];
        if step[0].abs() > 1e-9 && !collides(obstacles, x, radius) {
            p = x;
        } else if step[1].abs() > 1e-9 && !collides(obstacles, y, radius) {
            p = y;
        } else {
            break;
        }
    }
    (p, blocked)
}
