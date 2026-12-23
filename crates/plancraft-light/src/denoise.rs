//! Débruitage (REQ-11) : la lumière, séparée de la couleur des matières, est lissée par passes de
//! plus en plus larges, entre points de même orientation, de même plan et de même matière. La
//! force suit la variance mesurée : une zone sans bruit reste intacte.

use crate::math::V3;
use crate::par;

/// Image calculée et ses guides, une valeur par pixel.
#[derive(Debug, Clone, Default)]
pub struct Buffers {
    pub width: usize,
    pub height: usize,
    pub color: Vec<V3>,
    /// Variance de la moyenne de la lumière (couleur divisée par la matière).
    pub variance: Vec<f32>,
    pub albedo: Vec<V3>,
    pub normal: Vec<V3>,
    pub depth: Vec<f32>,
    pub alpha: Vec<f32>,
}

/// Passes de lissage ; la portée double à chaque passe.
const PASSES: usize = 6;
const KERNEL: [f32; 3] = [0.375, 0.25, 0.0625];

/// Plancher de la tolérance, en part de l'écart type de départ.
const FLOOR: f32 = 1.3;

/// Moyenne sur un carré de côté `2r + 1`.
fn blur(v: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let line = |v: &[f32], step: usize, n: usize, i: usize, at: usize| {
        let (a, b) = (at.saturating_sub(r), (at + r).min(n - 1));
        let first = i - at * step;
        (a..=b).map(|k| v[first + k * step]).sum::<f32>() / (b - a + 1) as f32
    };
    let rows = par::map(w * h, |i| line(v, 1, w, i, i % w));
    par::map(w * h, |i| line(&rows, w, h, i, i / w))
}

pub fn denoise(b: &Buffers) -> Vec<V3> {
    let (w, h) = (b.width, b.height);
    let mut light: Vec<V3> = b
        .color
        .iter()
        .zip(&b.albedo)
        .map(|(c, a)| crate::math::v3(c.x / a.x, c.y / a.y, c.z / a.z))
        .collect();
    let mut var = b.variance.clone();
    // Bruit de départ au voisinage : plancher de la tolérance des passes larges, où le bruit
    // restant s'étale en taches.
    let start = blur(&b.variance, w, h, 6);
    // Points brillants isolés : ramenés au plus clair de leurs voisins.
    let raw = light.clone();
    let n = par::map(w * h, |i| {
        let (x, y) = (i % w, i / w);
        let mut top = [0.0f32; 2];
        for dy in -1i64..=1 {
            for dx in -1i64..=1 {
                let (u, v) = (x as i64 + dx, y as i64 + dy);
                if (dx, dy) == (0, 0) || u < 0 || v < 0 || u >= w as i64 || v >= h as i64 {
                    continue;
                }
                let l = raw[v as usize * w + u as usize].lum();
                if l > top[0] {
                    top = [l, top[0]];
                } else if l > top[1] {
                    top[1] = l;
                }
            }
        }
        let l = raw[i].lum();
        if l > top[1] * 1.6 + 0.02 {
            raw[i] * ((top[1] * 1.6 + 0.02) / l)
        } else {
            raw[i]
        }
    });
    light = n;
    for pass in 0..PASSES {
        let step = 1i64 << pass;
        // Variance lissée : la mesure est elle-même bruitée.
        let r = if pass == 0 { 3 } else { 1 };
        let smooth = par::map(w * h, |i| {
            let (x, y) = ((i % w) as i64, (i / w) as i64);
            let (mut s, mut k) = (0.0, 0.0);
            for v in (y - r).max(0)..=(y + r).min(h as i64 - 1) {
                for u in (x - r).max(0)..=(x + r).min(w as i64 - 1) {
                    s += var[v as usize * w + u as usize];
                    k += 1.0;
                }
            }
            s / k
        });
        let next = par::map(w * h, |i| {
            if b.alpha[i] <= 0.0 || b.normal[i] == V3::ZERO {
                return (light[i], var[i]);
            }
            let (x, y) = ((i % w) as i64, (i / w) as i64);
            let sigma =
                (4.0 * smooth[i].max(0.0).sqrt()).max(FLOOR * start[i].max(0.0).sqrt()) + 1e-3;
            let (n0, z0, a0, l0) = (b.normal[i], b.depth[i], b.albedo[i], light[i].lum());
            // Pente de la profondeur au voisinage.
            let slope = |j: Option<usize>| {
                j.filter(|j| b.normal[*j].dot(n0) > 0.9)
                    .map_or(f32::INFINITY, |j| (b.depth[j] - z0).abs())
            };
            let gx = slope((x > 0).then(|| i - 1)).min(slope((x + 1 < w as i64).then_some(i + 1)));
            let gy = slope((y > 0).then(|| i - w)).min(slope((y + 1 < h as i64).then_some(i + w)));
            let (gx, gy) = (
                if gx.is_finite() { gx } else { 0.0 },
                if gy.is_finite() { gy } else { 0.0 },
            );
            let gather = |loose: bool| {
                let (mut c, mut v, mut k) = (V3::ZERO, 0.0, 0.0);
                for dy in -2i64..=2 {
                    for dx in -2i64..=2 {
                        let (u, t) = (x + dx * step, y + dy * step);
                        if u < 0 || t < 0 || u >= w as i64 || t >= h as i64 {
                            continue;
                        }
                        let j = t as usize * w + u as usize;
                        if b.alpha[j] <= 0.0 || b.normal[j] == V3::ZERO {
                            continue;
                        }
                        let far = (gx * (dx * step).unsigned_abs() as f32
                            + gy * (dy * step).unsigned_abs() as f32)
                            * 1.5
                            + if loose { 0.05 } else { 0.004 } * z0
                            + 1e-3;
                        let turn = n0.dot(b.normal[j]).max(0.0);
                        let wn = if loose { turn } else { turn.powi(64) };
                        let wz = (-(b.depth[j] - z0).abs() / far).exp();
                        let da = b.albedo[j] - a0;
                        let wa = if loose {
                            1.0
                        } else {
                            (-da.dot(da) / (0.02 * a0.dot(a0) + 1e-3)).exp()
                        };
                        let wl = (-(light[j].lum() - l0).abs() / sigma).exp();
                        let g =
                            KERNEL[dx.unsigned_abs() as usize] * KERNEL[dy.unsigned_abs() as usize];
                        let q = g * wn * wz * wa * wl;
                        c += light[j] * q;
                        v += var[j] * q * q;
                        k += q;
                    }
                }
                (c, v, k)
            };
            let (mut c, mut v, mut k) = gather(false);
            // Bord d'un objet : aucun voisin ne lui ressemble, on accepte les plus proches.
            if pass < 2 && k < 0.3 {
                (c, v, k) = gather(true);
            }
            if k > 1e-6 {
                (c / k, v / (k * k))
            } else {
                (light[i], var[i])
            }
        });
        for (i, (c, v)) in next.into_iter().enumerate() {
            light[i] = c;
            var[i] = v;
        }
    }
    light.iter().zip(&b.albedo).map(|(l, a)| *l * *a).collect()
}
