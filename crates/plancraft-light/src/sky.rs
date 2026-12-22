//! Ciel et soleil : dégradé du zénith à l'horizon, halo autour du soleil, nuages clairs visibles
//! de la caméra et des reflets.

use crate::math::{v3, V3};

/// Soleil et ciel de même position (REQ-02).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sky {
    /// Direction du soleil, longueur 1 (z vers le haut).
    pub sun: V3,
    /// Éclairement du soleil sur une face qui lui est perpendiculaire.
    pub sun_power: V3,
    /// Rayon apparent du soleil, en radians ; règle la douceur des ombres.
    pub sun_radius: f32,
    /// Part de ciel couverte par les nuages, de 0 à 1.
    pub clouds: f32,
    /// Facteur du ciel ; 0 : nuit.
    pub power: f32,
    /// Rideau d'arbres à l'horizon (REQ-16).
    pub trees: bool,
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn hash(x: i32, y: i32) -> f32 {
    let h = crate::math::mix(((x as u32 as u64) << 32) | y as u32 as u64);
    (h >> 40) as f32 / (1u64 << 24) as f32
}

/// Bruit de valeur lissé.
pub fn noise(x: f32, y: f32) -> f32 {
    let (fx, fy) = (x.floor(), y.floor());
    let (tx, ty) = (smooth(0.0, 1.0, x - fx), smooth(0.0, 1.0, y - fy));
    let (ix, iy) = (fx as i32, fy as i32);
    let a = hash(ix, iy) * (1.0 - tx) + hash(ix.wrapping_add(1), iy) * tx;
    let b = hash(ix, iy.wrapping_add(1)) * (1.0 - tx)
        + hash(ix.wrapping_add(1), iy.wrapping_add(1)) * tx;
    a * (1.0 - ty) + b * ty
}

/// Somme de bruits de plus en plus fins, de 0 à 1.
pub fn fbm(x: f32, y: f32, octaves: u32) -> f32 {
    let (mut s, mut a, mut f, mut n) = (0.0, 0.5, 1.0, 0.0);
    for k in 0..octaves {
        s += a * noise(x * f + k as f32 * 17.3, y * f - k as f32 * 9.1);
        n += a;
        a *= 0.5;
        f *= 2.03;
    }
    s / n
}

impl Sky {
    /// Soleil à l'azimut `azimuth_deg` (depuis le nord `+y`, sens horaire) et à la hauteur
    /// `altitude_deg`.
    pub fn at(azimuth_deg: f32, altitude_deg: f32) -> Self {
        let (a, h) = (azimuth_deg.to_radians(), altitude_deg.to_radians());
        let sun = v3(a.sin() * h.cos(), a.cos() * h.cos(), h.sin());
        // Près de l'horizon, l'air absorbe le bleu : soleil plus chaud et plus faible.
        let air = 1.0 / (h.sin().max(0.0) + 0.12);
        let k = v3(0.055, 0.115, 0.235);
        let up = smooth(-2.0, 6.0, altitude_deg);
        let sun_power = k.map(|c| (-c * air).exp()) * (9.5 * up);
        Sky {
            sun,
            sun_power,
            sun_radius: 0.018,
            clouds: 0.35,
            power: 0.12 + 0.88 * smooth(-6.0, 12.0, altitude_deg),
            trees: false,
        }
    }

    /// Rayonnement du ciel sans nuage dans la direction `d` (longueur 1).
    pub fn radiance(&self, d: V3) -> V3 {
        let up = d.z.max(0.0);
        let low = smooth(0.45, 0.02, self.sun.z);
        let zenith = v3(0.17, 0.36, 0.86).lerp(v3(0.22, 0.34, 0.62), low);
        let horizon = v3(0.86, 1.0, 1.18).lerp(v3(1.25, 1.02, 0.85), low);
        let c = horizon.lerp(zenith, up.powf(0.42));
        let g = d.dot(self.sun).max(0.0);
        let halo = v3(1.0, 0.86, 0.66) * (0.55 * g.powi(8) + 1.6 * g.powi(90));
        let c = (c + halo * smooth(-0.05, 0.1, self.sun.z)) * self.power;
        if d.z < 0.0 {
            // Sous l'horizon : terre éclairée.
            c.lerp(v3(0.30, 0.31, 0.27) * self.power, smooth(0.0, -0.06, d.z))
        } else {
            c
        }
    }

    /// Ciel vu de la caméra ou dans un reflet : avec les nuages.
    pub fn seen(&self, d: V3) -> V3 {
        if self.trees && d.z < 0.2 {
            let (c, a) = self.wood(d);
            if a >= 1.0 {
                return c;
            }
            return self.clear(d).lerp(c, a);
        }
        self.clear(d)
    }

    /// Lisière d'arbres : couleur et opacité dans la direction `d`.
    fn wood(&self, d: V3) -> (V3, f32) {
        let turn = d.y.atan2(d.x);
        // Tour d'horizon sans raccord : le bruit suit un cercle.
        let (x, y) = (turn.cos(), turn.sin());
        let crown = |r: f32, k: f32| {
            let big = fbm(x * r + k, y * r - k, 3);
            let leaf = fbm(x * r * 9.0, y * r * 9.0 + k, 4);
            0.022 + 0.085 * smooth(0.25, 0.85, big) + 0.016 * leaf
        };
        let light = self.sun_power * 0.06 + v3(0.30, 0.38, 0.46) * self.power;
        let mist = v3(0.62, 0.74, 0.86) * self.power;
        let (far, near) = (crown(7.0, 31.0) + 0.012, crown(11.0, 5.0) * 0.8);
        let leaf = fbm(turn * 95.0, d.z * 95.0, 4);
        let shade = 0.45 + 0.9 * leaf;
        let edge = 0.004;
        let a_near = smooth(near + edge, near - edge, d.z);
        let a_far = smooth(far + edge, far - edge, d.z);
        let near_c = v3(0.22, 0.30, 0.10) * light * shade;
        let far_c = (v3(0.20, 0.28, 0.12) * light * shade).lerp(mist, 0.35);
        (far_c.lerp(near_c, a_near), a_near.max(a_far))
    }

    fn clear(&self, d: V3) -> V3 {
        let c = self.radiance(d);
        if d.z <= 0.01 || self.clouds <= 0.0 {
            return c;
        }
        let k = 1.0 / (d.z + 0.12);
        let (x, y) = (d.x * k * 1.15, d.y * k * 1.15);
        let warp = fbm(x * 1.7 + 5.0, y * 1.7, 3) - 0.5;
        let n = fbm(x + warp * 0.8 + 3.7, y + warp * 0.8 + 1.9, 7);
        let edge = 0.72 - 0.42 * self.clouds;
        let a = smooth(edge, edge + 0.22, n) * smooth(0.01, 0.12, d.z);
        // Dessous plus gris que les bords éclairés.
        let light = self.sun_power * 0.17 + v3(0.62, 0.70, 0.84) * self.power;
        let shade = 1.0 - 0.45 * smooth(edge + 0.1, edge + 0.42, n);
        c.lerp(light * shade, a * 0.92)
    }
}
