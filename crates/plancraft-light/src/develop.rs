//! Développement : la lumière calculée devient une image affichable (exposition, contraste doux
//! des hautes lumières, sRGB).

use crate::math::{v3, V3};

/// Exposition automatique : place la luminance typique de l'image au gris moyen.
pub fn exposure(color: &[V3], alpha: &[f32]) -> f32 {
    let mut l: Vec<f32> = color
        .iter()
        .zip(alpha)
        .filter(|(_, a)| **a > 0.5)
        .map(|(c, _)| c.lum())
        .filter(|l| *l > 1e-5 && l.is_finite())
        .collect();
    if l.is_empty() {
        return 1.0;
    }
    l.sort_by(f32::total_cmp);
    // Extrêmes écartés : fenêtre brûlée, coin noir.
    let k = &l[l.len() / 10..(l.len() * 9 / 10).max(l.len() / 10 + 1)];
    let mean = (k.iter().map(|x| x.ln()).sum::<f32>() / k.len() as f32).exp();
    0.32 / mean
}

/// Courbe douce : presque droite dans les tons moyens, épaule longue vers le blanc.
fn curve(x: f32) -> f32 {
    let x = x.max(0.0);
    // Pied léger pour le contraste, épaule de type Hill.
    let y = x.powf(1.18);
    y / (y + 0.62) * 1.02
}

/// Couleur affichable (sRGB, 8 bits) de la lumière `c`.
pub fn develop(c: V3, exposure: f32) -> [u8; 3] {
    let c = c * exposure;
    // Les tons très clairs perdent leur couleur, comme sur un film.
    let l = c.lum();
    let c = c.lerp(V3::splat(l), (l / (l + 6.0)).clamp(0.0, 0.6));
    let c = v3(curve(c.x), curve(c.y), curve(c.z)).map(|x| x.clamp(0.0, 1.0));
    [c.x, c.y, c.z].map(|x| {
        let s = if x <= 0.003_130_8 {
            12.92 * x
        } else {
            1.055 * x.powf(1.0 / 2.4) - 0.055
        };
        (s * 255.0 + 0.5) as u8
    })
}
