//! Scène à rendre : maillages, matières, textures, lampes, caméra.

use crate::bvh::{Bvh, Hit, Tri};
use crate::math::{v3, Rng, V3};
pub use crate::pattern::Pattern;
use crate::sky::Sky;

/// Image de couleur (sRGB) répétée sur une face.
#[derive(Debug, Clone, PartialEq)]
pub struct Texture {
    pub width: u32,
    pub height: u32,
    /// Pixels RGBA, 4 octets chacun, première ligne en haut.
    pub rgba: Vec<u8>,
}

/// Valeur linéaire d'un octet sRGB.
pub fn linear(c: u8) -> f32 {
    let x = f32::from(c) / 255.0;
    if x <= 0.040_45 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}

fn table() -> &'static [f32; 256] {
    static T: std::sync::OnceLock<[f32; 256]> = std::sync::OnceLock::new();
    T.get_or_init(|| std::array::from_fn(|i| linear(i as u8)))
}

impl Texture {
    fn pixel(&self, x: i64, y: i64) -> &[u8] {
        let (w, h) = (i64::from(self.width), i64::from(self.height));
        let i = ((y.rem_euclid(h) * w + x.rem_euclid(w)) * 4) as usize;
        &self.rgba[i..i + 4]
    }
    fn texel(&self, x: i64, y: i64) -> [f32; 4] {
        let p = self.pixel(x, y);
        let t = table();
        [
            t[p[0] as usize],
            t[p[1] as usize],
            t[p[2] as usize],
            f32::from(p[3]) / 255.0,
        ]
    }
    /// Opacité du pixel le plus proche, de 0 à 255.
    fn alpha(&self, u: f32, v: f32) -> u8 {
        let x = f64::from(u) * f64::from(self.width);
        let y = f64::from(v) * f64::from(self.height);
        self.pixel(x.floor() as i64, y.floor() as i64)[3]
    }
    /// Couleur linéaire et opacité au point `(u, v)`, interpolées.
    pub fn at(&self, u: f32, v: f32) -> [f32; 4] {
        if self.width == 0 || self.height == 0 {
            return [1.0; 4];
        }
        let x = f64::from(u) * f64::from(self.width) - 0.5;
        let y = f64::from(v) * f64::from(self.height) - 0.5;
        let (ix, iy) = (x.floor(), y.floor());
        let (fx, fy) = ((x - ix) as f32, (y - iy) as f32);
        let (ix, iy) = (ix as i64, iy as i64);
        let c = [
            self.texel(ix, iy),
            self.texel(ix + 1, iy),
            self.texel(ix, iy + 1),
            self.texel(ix + 1, iy + 1),
        ];
        std::array::from_fn(|k| {
            (c[0][k] * (1.0 - fx) + c[1][k] * fx) * (1.0 - fy)
                + (c[2][k] * (1.0 - fx) + c[3][k] * fx) * fy
        })
    }
}

/// Matière (REQ-05, REQ-06).
#[derive(Debug, Clone, PartialEq)]
pub struct Material {
    /// Couleur de base, linéaire.
    pub base: V3,
    pub roughness: f32,
    pub metallic: f32,
    /// Lumière émise, vue de la caméra et dans les reflets.
    pub emission: V3,
    /// Vitrage fin : laisse passer la lumière, reflète aux angles rasants.
    pub glass: bool,
    /// Texture multipliée par la couleur de base.
    pub texture: Option<usize>,
    pub pattern: Pattern,
}

impl Default for Material {
    fn default() -> Self {
        Material {
            base: v3(0.7, 0.7, 0.7),
            roughness: 0.8,
            metallic: 0.0,
            emission: V3::ZERO,
            glass: false,
            texture: None,
            pattern: Pattern::None,
        }
    }
}

/// Maillage d'une matière, en mètres, z vers le haut.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mesh {
    pub material: usize,
    pub positions: Vec<V3>,
    pub triangles: Vec<[u32; 3]>,
    /// Normales lissées par sommet ; vide : faces planes.
    pub normals: Vec<V3>,
    /// Coordonnées de texture par sommet, `v` vers le bas de l'image ; en mètres et `v` vers le
    /// haut pour une matière à motif calculé. Vide : aucune, le motif suit le plan de la face.
    pub uvs: Vec<[f32; 2]>,
    /// Visible du seul côté de sa normale.
    pub one_sided: bool,
    /// Ne fait pas d'ombre : abat-jour qui laisse passer la lumière de sa lampe, plafond couvert.
    pub shade: bool,
}

/// Lampe : petite sphère lumineuse (REQ-04).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lamp {
    pub at: V3,
    pub radius: f32,
    /// Intensité dans chaque direction.
    pub intensity: V3,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Camera {
    /// Perspective : angle de vue vertical ; `shift` décale l'image vers le haut (part de sa
    /// hauteur) sans pencher les verticales.
    Perspective {
        eye: V3,
        target: V3,
        fov_deg: f32,
        shift: f32,
    },
    /// Vue de dessus à l'échelle : centre, largeur couverte, hauteur de départ des rayons.
    Top {
        center: [f32; 2],
        width: f32,
        z: f32,
    },
}

impl Camera {
    /// Rayon du point `(x, y)` de l'image, en parts de sa largeur et de sa hauteur (haut : 0).
    pub fn ray(&self, x: f32, y: f32, aspect: f32) -> (V3, V3) {
        match *self {
            Camera::Perspective {
                eye,
                target,
                fov_deg,
                shift,
            } => {
                let f = (target - eye).unit();
                let up = if f.z.abs() > 0.999 {
                    v3(0.0, 1.0, 0.0)
                } else {
                    v3(0.0, 0.0, 1.0)
                };
                let r = f.cross(up).unit();
                let u = r.cross(f);
                let h = (fov_deg.to_radians() / 2.0).tan();
                let d = f
                    + r * ((2.0 * x - 1.0) * h * aspect)
                    + u * ((1.0 - 2.0 * y + 2.0 * shift) * h);
                (eye, d.unit())
            }
            Camera::Top { center, width, z } => (
                v3(
                    center[0] + (x - 0.5) * width,
                    center[1] + (0.5 - y) * width / aspect,
                    z,
                ),
                v3(0.0, 0.0, -1.0),
            ),
        }
    }
}

/// Fenêtre de ciel : rectangle d'un vitrage par où entre la lumière du jour (REQ-03).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Portal {
    pub at: V3,
    pub u: V3,
    pub v: V3,
    /// Normale vers l'extérieur.
    pub n: V3,
    pub area: f32,
}

/// Tache de soleil dans la maison, vue comme une petite source : le soleil entré par une fenêtre
/// et renvoyé une première fois.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Spot {
    pub at: V3,
    pub n: V3,
    /// Lumière renvoyée, à multiplier par le cosinus au départ.
    pub power: V3,
}

/// Taches de soleil calculées par scène.
const SPOTS: usize = 4096;

/// Repère d'une face : coordonnées du point et axes, le premier horizontal, le second vers le haut
/// de la pente. Au sol : les axes du plan.
fn plane(s: &Surface) -> (f32, f32, V3, V3) {
    if let (Some([u, v]), Some([x, y])) = (s.uv, s.axes) {
        return (u, v, x, y);
    }
    let n = s.ng;
    let (x, y) = if n.z.abs() > 0.995 {
        (v3(1.0, 0.0, 0.0), v3(0.0, 1.0, 0.0))
    } else {
        let x = v3(-n.y, n.x, 0.0).unit();
        let y = n.cross(x);
        (x, if y.z < 0.0 { -y } else { y })
    };
    (s.at.dot(x), s.at.dot(y), x, y)
}

/// Scène prête au calcul.
pub struct Scene {
    pub(crate) meshes: Vec<Mesh>,
    pub(crate) materials: Vec<Material>,
    pub(crate) textures: Vec<Texture>,
    pub(crate) lamps: Vec<Lamp>,
    pub(crate) sky: Sky,
    pub(crate) portals: Vec<Portal>,
    pub(crate) spots: Vec<Spot>,
    bvh: Bvh,
    /// Maillage et triangle d'origine de chaque triangle de l'arbre.
    owner: Vec<(u32, u32)>,
    /// Texture à trous de chaque matière.
    cut: Vec<Option<usize>>,
}

/// Point d'une surface.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Surface {
    pub at: V3,
    /// Normale géométrique et normale lissée, tournées vers le rayon.
    pub ng: V3,
    pub n: V3,
    pub material: usize,
    pub uv: Option<[f32; 2]>,
    /// Directions de `u` et de `v` sur la face, pour un motif calculé placé par `uv`.
    pub axes: Option<[V3; 2]>,
}

/// Part réfléchie par un vitrage ou une surface non métallique (approximation de Schlick).
pub fn fresnel(f0: f32, cos: f32) -> f32 {
    f0 + (1.0 - f0) * (1.0 - cos.clamp(0.0, 1.0)).powi(5)
}

/// Part réfléchie en incidence normale : verre, peinture, bois.
pub const DIELECTRIC: f32 = 0.04;

impl Scene {
    /// Nombre de triangles de la scène.
    pub fn triangle_count(&self) -> usize {
        self.owner.len()
    }

    pub fn new(
        meshes: Vec<Mesh>,
        materials: Vec<Material>,
        textures: Vec<Texture>,
        lamps: Vec<Lamp>,
        sky: Sky,
    ) -> Self {
        let mut tris = Vec::new();
        let mut owner = Vec::new();
        for (m, mesh) in meshes.iter().enumerate() {
            for (k, t) in mesh.triangles.iter().enumerate() {
                let [a, b, c] = t.map(|i| mesh.positions[i as usize]);
                let tri = Tri {
                    a,
                    e1: b - a,
                    e2: c - a,
                };
                if tri.e1.cross(tri.e2).length() < 1e-12 {
                    continue;
                }
                tris.push(tri);
                owner.push((m as u32, k as u32));
            }
        }
        let bvh = Bvh::build(tris);
        let holed: Vec<bool> = textures
            .iter()
            .map(|t| t.width > 0 && t.rgba.chunks_exact(4).any(|p| p[3] < 128))
            .collect();
        let cut = materials
            .iter()
            .map(|m| m.texture.filter(|x| holed[*x]))
            .collect();
        let mut s = Scene {
            meshes,
            materials,
            textures,
            lamps,
            sky,
            portals: Vec::new(),
            spots: Vec::new(),
            bvh,
            owner,
            cut,
        };
        s.portals = s.find_portals();
        s.spots = s.find_spots();
        s
    }

    /// Suit le soleil à travers les fenêtres jusqu'à la première surface touchée.
    fn find_spots(&self) -> Vec<Spot> {
        let sun = self.sky.sun;
        let facing = |w: &Portal| w.area * w.n.dot(sun).max(0.0);
        let total: f32 = self.portals.iter().map(facing).sum();
        if total <= 0.0 || self.sky.sun_power.max_part() <= 0.0 {
            return Vec::new();
        }
        let mut rng = Rng::new(0x5a07);
        let mut out = Vec::new();
        for _ in 0..SPOTS {
            let mut x = rng.next() * total;
            let mut w = &self.portals[0];
            for p in &self.portals {
                if facing(p) > 0.0 {
                    w = p;
                    if x < facing(p) {
                        break;
                    }
                    x -= facing(p);
                }
            }
            let start =
                w.at + w.u * (2.0 * rng.next() - 1.0) + w.v * (2.0 * rng.next() - 1.0) + w.n * 0.05;
            let mut k = self.through(start, sun, f32::INFINITY);
            let mut o = start;
            // Au plus quelques vitres avant la surface éclairée.
            for _ in 0..12 {
                if k <= 0.0 {
                    break;
                }
                let Some(s) = self.closest(o, -sun) else {
                    break;
                };
                let m = &self.materials[s.material];
                if m.glass {
                    k *= 1.0 - fresnel(DIELECTRIC, s.ng.dot(sun).abs());
                    o = s.at - sun * 1e-3;
                    continue;
                }
                let albedo = self.base(&s) * (1.0 - m.metallic);
                out.push(Spot {
                    at: s.at + s.ng * 1e-3,
                    n: s.ng,
                    power: albedo
                        * self.sky.sun_power
                        * (k * total / SPOTS as f32 / std::f32::consts::PI),
                });
                break;
            }
        }
        out
    }

    /// Le soleil arrive-t-il au point `p` par une fenêtre ?
    pub(crate) fn sun_by_window(&self, p: V3, l: V3) -> bool {
        self.portals.iter().any(|w| {
            let c = l.dot(w.n);
            if c <= 1e-4 {
                return false;
            }
            let t = (w.at - p).dot(w.n) / c;
            let q = p + l * t - w.at;
            t > 0.0 && q.dot(w.u).abs() <= w.u.dot(w.u) && q.dot(w.v).abs() <= w.v.dot(w.v)
        })
    }

    /// Nombre de fenêtres qui éclairent l'intérieur.
    pub fn windows(&self) -> usize {
        self.portals.len()
    }

    fn triangle(&self, tri: u32) -> (&Mesh, [u32; 3]) {
        let (m, k) = self.owner[tri as usize];
        let mesh = &self.meshes[m as usize];
        (mesh, mesh.triangles[k as usize])
    }

    fn uv(mesh: &Mesh, t: [u32; 3], h: &Hit) -> Option<[f32; 2]> {
        if mesh.uvs.is_empty() {
            return None;
        }
        let [a, b, c] = t.map(|i| mesh.uvs[i as usize]);
        let w = 1.0 - h.u - h.v;
        Some([
            a[0] * w + b[0] * h.u + c[0] * h.v,
            a[1] * w + b[1] * h.u + c[1] * h.v,
        ])
    }

    /// Directions de `u` et de `v` dans le plan du triangle ; aucune si ses coordonnées sont
    /// confondues.
    fn axes(mesh: &Mesh, t: [u32; 3]) -> Option<[V3; 2]> {
        if mesh.uvs.is_empty() {
            return None;
        }
        let [a, b, c] = t.map(|i| mesh.positions[i as usize]);
        let [p, q, r] = t.map(|i| mesh.uvs[i as usize]);
        let (e, f) = (b - a, c - a);
        let (du1, dv1) = (q[0] - p[0], q[1] - p[1]);
        let (du2, dv2) = (r[0] - p[0], r[1] - p[1]);
        let det = du1 * dv2 - du2 * dv1;
        if det.abs() < 1e-12 {
            return None;
        }
        let k = 1.0 / det;
        Some([
            ((e * dv2 - f * dv1) * k).unit(),
            ((f * du1 - e * du2) * k).unit(),
        ])
    }

    /// Le rayon traverse-t-il ce triangle (dos d'une face à un côté, trou d'une texture) ?
    fn skipped(&self, h: &Hit, d: V3) -> bool {
        let (mesh, t) = self.triangle(h.tri);
        if mesh.one_sided {
            let [a, b, c] = t.map(|i| mesh.positions[i as usize]);
            if (b - a).cross(c - a).dot(d) > 0.0 {
                return true;
            }
        }
        if let Some(x) = self.cut[mesh.material] {
            if let Some([u, v]) = Self::uv(mesh, t, h) {
                return self.textures[x].alpha(u, v) < 128;
            }
        }
        false
    }

    /// Première surface touchée par le rayon.
    pub(crate) fn closest(&self, o: V3, d: V3) -> Option<Surface> {
        let mut best: Option<Hit> = None;
        let mut far = f32::INFINITY;
        self.bvh.walk(o, d, f32::INFINITY, |h| {
            if !self.skipped(&h, d) {
                best = Some(h);
                far = h.t;
            }
            far
        });
        let h = best?;
        let (mesh, t) = self.triangle(h.tri);
        let [a, b, c] = t.map(|i| mesh.positions[i as usize]);
        let w = 1.0 - h.u - h.v;
        let mut ng = (b - a).cross(c - a).unit();
        let mut n = if mesh.normals.is_empty() {
            ng
        } else {
            let [x, y, z] = t.map(|i| mesh.normals[i as usize]);
            let s = (x * w + y * h.u + z * h.v).unit();
            if s.length() > 0.5 {
                s
            } else {
                ng
            }
        };
        if ng.dot(d) > 0.0 {
            ng = -ng;
        }
        if n.dot(ng) < 0.0 {
            n = -n;
        }
        if n.dot(d) > -0.01 {
            n = (n + ng * 0.5).unit();
            if n.dot(d) > -0.01 {
                n = ng;
            }
        }
        Some(Surface {
            // Point recalculé sur le triangle : plus précis que `o + d·t`.
            at: a * w + b * h.u + c * h.v,
            ng,
            n,
            material: mesh.material,
            uv: Self::uv(mesh, t, &h),
            axes: (!self.materials[mesh.material].pattern.flat())
                .then(|| Self::axes(mesh, t))
                .flatten(),
        })
    }

    /// Part de lumière qui passe du point `o` vers `d` sur la distance `far` : 0 derrière une
    /// surface pleine, atténuée par les vitrages.
    pub(crate) fn through(&self, o: V3, d: V3, far: f32) -> f32 {
        let mut k = 1.0;
        self.bvh.walk(o, d, far, |h| {
            if self.skipped(&h, d) {
                return far;
            }
            let (mesh, t) = self.triangle(h.tri);
            if mesh.shade {
                return far;
            }
            if self.materials[mesh.material].glass {
                let [a, b, c] = t.map(|i| mesh.positions[i as usize]);
                let n = (b - a).cross(c - a).unit();
                k *= 1.0 - fresnel(DIELECTRIC, n.dot(d).abs());
                far
            } else {
                k = 0.0;
                -1.0
            }
        });
        k
    }

    /// Normale inclinée par le relief du motif.
    pub(crate) fn relief(&self, s: &Surface, d: V3) -> V3 {
        let p = self.materials[s.material].pattern;
        if p.flat() {
            return s.n;
        }
        const E: f32 = 0.000_8;
        let (u, v, x, y) = plane(s);
        let h = p.at(u, v).1;
        let (du, dv) = ((p.at(u + E, v).1 - h) / E, (p.at(u, v + E).1 - h) / E);
        let n = (s.n - x * du.clamp(-1.0, 1.0) - y * dv.clamp(-1.0, 1.0)).unit();
        if n.dot(d) < -0.02 {
            n
        } else {
            s.n
        }
    }

    /// Couleur de base au point `s`.
    pub(crate) fn base(&self, s: &Surface) -> V3 {
        let m = &self.materials[s.material];
        let mut c = m.base;
        if let (Some(x), Some([u, v])) = (m.texture, s.uv) {
            let t = self.textures[x].at(u, v);
            c *= v3(t[0], t[1], t[2]);
        }
        if !m.pattern.flat() {
            let (u, v, _, _) = plane(s);
            c *= m.pattern.at(u, v).0;
        }
        c
    }

    /// Rectangles des vitrages qui séparent un dedans d'un dehors.
    fn find_portals(&self) -> Vec<Portal> {
        let mut out: Vec<Portal> = Vec::new();
        for mesh in &self.meshes {
            if !self.materials[mesh.material].glass {
                continue;
            }
            for f in planes(mesh) {
                let Some(mut p) = rectangle(mesh, &f) else {
                    continue;
                };
                // Deux faces d'une même vitre : une seule fenêtre.
                if out
                    .iter()
                    .any(|q| (q.at - p.at).length() < 0.08 && q.n.dot(p.n).abs() > 0.95)
                {
                    continue;
                }
                let (front, back) = (self.open(&p, p.n), self.open(&p, -p.n));
                if (front - back).abs() < 0.12 {
                    continue;
                }
                if back > front {
                    p.n = -p.n;
                }
                out.push(p);
            }
        }
        out
    }

    /// Part des directions du côté `n` d'où l'on voit le ciel.
    fn open(&self, p: &Portal, n: V3) -> f32 {
        let (a, b) = n.frame();
        let mut seen = 0;
        const N: u32 = 64;
        for i in 0..N {
            let r = ((i as f32 + 0.5) / N as f32).sqrt();
            let t = i as f32 * 2.399_963;
            let d = a * (r * t.cos()) + b * (r * t.sin()) + n * (1.0 - r * r).max(0.0).sqrt();
            if d.z < 0.05 {
                continue;
            }
            let o = p.at + n * 0.05;
            if self.through(o, d, f32::INFINITY) > 0.0 {
                seen += 1;
            }
        }
        seen as f32 / N as f32
    }
}

/// Groupes de triangles coplanaires d'un maillage de vitrage.
fn planes(mesh: &Mesh) -> Vec<(V3, Vec<u32>)> {
    let mut out: Vec<(V3, f32, Vec<u32>)> = Vec::new();
    for t in &mesh.triangles {
        let [a, b, c] = t.map(|i| mesh.positions[i as usize]);
        let x = (b - a).cross(c - a);
        // Chant d'une vitre : trop étroit pour éclairer.
        let long = (b - a).length().max((c - a).length()).max((c - b).length());
        if x.length() / long.max(1e-9) < 0.1 {
            continue;
        }
        let n = x.unit();
        let k = n.dot(a);
        match out
            .iter_mut()
            .find(|(m, l, _)| m.dot(n) > 0.999 && (l - k).abs() < 1e-3)
        {
            Some(g) => g.2.extend(t),
            None => out.push((n, k, t.to_vec())),
        }
    }
    out.into_iter().map(|(n, _, v)| (n, v)).collect()
}

fn rectangle(mesh: &Mesh, (n, ids): &(V3, Vec<u32>)) -> Option<Portal> {
    let up = if n.z.abs() > 0.99 {
        v3(0.0, 1.0, 0.0)
    } else {
        v3(0.0, 0.0, 1.0)
    };
    let u = up.cross(*n).unit();
    let v = n.cross(u);
    let mut lo = [f32::INFINITY; 2];
    let mut hi = [f32::NEG_INFINITY; 2];
    for i in ids {
        let p = mesh.positions[*i as usize];
        for (k, a) in [u, v].into_iter().enumerate() {
            lo[k] = lo[k].min(p.dot(a));
            hi[k] = hi[k].max(p.dot(a));
        }
    }
    let (w, h) = (hi[0] - lo[0], hi[1] - lo[1]);
    if w < 0.1 || h < 0.1 {
        return None;
    }
    let at = u * ((lo[0] + hi[0]) / 2.0)
        + v * ((lo[1] + hi[1]) / 2.0)
        + *n * n.dot(mesh.positions[ids[0] as usize]);
    Some(Portal {
        at,
        u: u * (w / 2.0),
        v: v * (h / 2.0),
        n: *n,
        area: w * h,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un motif tourné d'un quart de tour garde un relief dans le bon sens.
    #[test]
    fn motif_axes_follow_the_coordinates() {
        let mesh = Mesh {
            positions: vec![v3(0.0, 0.0, 0.0), v3(2.0, 0.0, 0.0), v3(2.0, 0.0, 3.0)],
            triangles: vec![[0, 1, 2]],
            // `u` monte, `v` va vers les x négatifs.
            uvs: vec![[0.0, 0.0], [0.0, -2.0], [3.0, -2.0]],
            ..Mesh::default()
        };
        let [x, y] = Scene::axes(&mesh, [0, 1, 2]).unwrap();
        assert!((x - v3(0.0, 0.0, 1.0)).length() < 1e-5);
        assert!((y - v3(-1.0, 0.0, 0.0)).length() < 1e-5);
        let flat = Mesh {
            uvs: vec![[1.0, 1.0]; 3],
            ..mesh
        };
        assert!(Scene::axes(&flat, [0, 1, 2]).is_none());
    }
}
