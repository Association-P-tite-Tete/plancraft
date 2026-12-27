//! Vecteurs à trois composantes et tirages pseudo-aléatoires.

use std::ops::{Add, AddAssign, Div, Index, Mul, MulAssign, Neg, Sub};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct V3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

pub const fn v3(x: f32, y: f32, z: f32) -> V3 {
    V3 { x, y, z }
}

impl V3 {
    pub const ZERO: V3 = v3(0.0, 0.0, 0.0);
    pub const ONE: V3 = v3(1.0, 1.0, 1.0);

    pub fn splat(a: f32) -> V3 {
        v3(a, a, a)
    }
    pub fn dot(self, o: V3) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    pub fn cross(self, o: V3) -> V3 {
        v3(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }
    pub fn length(self) -> f32 {
        self.dot(self).sqrt()
    }
    /// Vecteur de longueur 1 ; nul si la longueur est nulle.
    pub fn unit(self) -> V3 {
        let l = self.length();
        if l > 0.0 {
            self / l
        } else {
            V3::ZERO
        }
    }
    pub fn min(self, o: V3) -> V3 {
        v3(self.x.min(o.x), self.y.min(o.y), self.z.min(o.z))
    }
    pub fn max(self, o: V3) -> V3 {
        v3(self.x.max(o.x), self.y.max(o.y), self.z.max(o.z))
    }
    pub fn lerp(self, o: V3, t: f32) -> V3 {
        self * (1.0 - t) + o * t
    }
    pub fn map(self, f: impl Fn(f32) -> f32) -> V3 {
        v3(f(self.x), f(self.y), f(self.z))
    }
    pub fn max_part(self) -> f32 {
        self.x.max(self.y).max(self.z)
    }
    /// Luminance (primaires sRGB linéaires, Rec. 709).
    pub fn lum(self) -> f32 {
        0.2126 * self.x + 0.7152 * self.y + 0.0722 * self.z
    }
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }
    /// Deux directions qui forment un repère orthonormé avec `self` (longueur 1).
    pub fn frame(self) -> (V3, V3) {
        let s = if self.z >= 0.0 { 1.0 } else { -1.0 };
        let a = -1.0 / (s + self.z);
        let b = self.x * self.y * a;
        (
            v3(1.0 + s * self.x * self.x * a, s * b, -s * self.x),
            v3(b, s + self.y * self.y * a, -self.y),
        )
    }
}

impl From<[f32; 3]> for V3 {
    fn from(a: [f32; 3]) -> Self {
        v3(a[0], a[1], a[2])
    }
}

impl Index<usize> for V3 {
    type Output = f32;
    fn index(&self, i: usize) -> &f32 {
        match i {
            0 => &self.x,
            1 => &self.y,
            _ => &self.z,
        }
    }
}

impl Add for V3 {
    type Output = V3;
    fn add(self, o: V3) -> V3 {
        v3(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}
impl AddAssign for V3 {
    fn add_assign(&mut self, o: V3) {
        *self = *self + o;
    }
}
impl Sub for V3 {
    type Output = V3;
    fn sub(self, o: V3) -> V3 {
        v3(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}
impl Mul for V3 {
    type Output = V3;
    fn mul(self, o: V3) -> V3 {
        v3(self.x * o.x, self.y * o.y, self.z * o.z)
    }
}
impl Mul<f32> for V3 {
    type Output = V3;
    fn mul(self, a: f32) -> V3 {
        v3(self.x * a, self.y * a, self.z * a)
    }
}
impl MulAssign<f32> for V3 {
    fn mul_assign(&mut self, a: f32) {
        *self = *self * a;
    }
}
impl MulAssign for V3 {
    fn mul_assign(&mut self, a: V3) {
        *self = *self * a;
    }
}
impl Div<f32> for V3 {
    type Output = V3;
    fn div(self, a: f32) -> V3 {
        self * (1.0 / a)
    }
}
impl Neg for V3 {
    type Output = V3;
    fn neg(self) -> V3 {
        v3(-self.x, -self.y, -self.z)
    }
}

/// Mélange de bits d'un entier de 64 bits.
pub fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// Suite pseudo-aléatoire d'un pixel : ne dépend que du pixel, donc la même image sort quel que
/// soit le nombre de cœurs (REQ-13).
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(mix(seed.wrapping_add(0x9e37_79b9_7f4a_7c15)))
    }
    /// Nombre de `[0, 1[`.
    pub fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        (mix(self.0) >> 40) as f32 / (1u64 << 24) as f32
    }
}
