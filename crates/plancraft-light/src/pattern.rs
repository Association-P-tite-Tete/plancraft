//! Motifs calculés des matières de construction : parquet, carrelage, brique, pierre, tuiles.
//! Chacun module la couleur et donne un relief au point voulu : aucune image à fournir, aucune
//! répétition visible, même netteté de près et de loin.

use crate::math::{mix, v3, V3};
use crate::sky::{fbm, noise};

/// Motif calculé qui module la couleur de base. Longueurs en mètres.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Pattern {
    #[default]
    None,
    /// Pelouse : taches de vert, brins.
    Lawn,
    /// Enduit ou peinture : grain fin.
    Plaster,
    /// Crépi : grain marqué.
    Roughcast,
    /// Béton : nuages clairs et sombres.
    Concrete,
    /// Bois massif sans joint : veines.
    Wood,
    /// Lames de bois de largeur et longueur données.
    Planks { width: f32, length: f32 },
    /// Carreaux carrés de côté donné.
    Tiles { size: f32 },
    /// Briques et joints.
    Brick,
    /// Moellons de pierre.
    Stone,
    /// Rangs de tuiles galbées, le long de la pente.
    RoofTiles,
    /// Petites pièces plates à recouvrement, joints décalés : tuiles plates ou ardoises, de
    /// largeur et de pureau donnés.
    Shingles { width: f32, height: f32 },
    /// Moquette ou tissu.
    Fabric,
}

/// Couleur (facteur) et hauteur du relief, en mètres.
pub(crate) type Look = (V3, f32);

fn hash(x: i32, y: i32, k: u64) -> f32 {
    let h = mix(((x as u32 as u64) << 32 | y as u32 as u64) ^ k.wrapping_mul(0x9e37_79b9));
    (h >> 40) as f32 / (1u64 << 24) as f32
}

fn step(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Pavé d'un appareil à joints : `(colonne, rang)`, distance au bord le plus proche.
fn cell(u: f32, v: f32, w: f32, h: f32, shift: impl Fn(i32) -> f32) -> (i32, i32, f32) {
    let row = (v / h).floor();
    let x = u / w + shift(row as i32);
    let col = x.floor();
    let du = (x - col).min(1.0 - (x - col)) * w;
    let dv = (v / h - row).min(1.0 - (v / h - row)) * h;
    (col as i32, row as i32, du.min(dv))
}

/// Veines du bois le long de `u`.
fn grain(u: f32, v: f32, seed: f32) -> f32 {
    let warp = fbm(u * 1.3 + seed, v * 7.0, 3) * 0.6;
    let rings = ((v * 46.0 + warp * 7.0 + seed * 3.0).sin() * 0.5 + 0.5) * 0.35;
    let fine = fbm(u * 7.0 + seed, v * 210.0, 3);
    let long = fbm(u * 1.1 - seed, v * 24.0, 3);
    0.35 * fine + 0.45 * long + 0.2 * rings
}

impl Pattern {
    pub(crate) fn flat(self) -> bool {
        self == Pattern::None
    }

    /// Couleur et relief au point `(u, v)` de la face, en mètres (`v` vers le haut ou la pente).
    pub(crate) fn at(self, u: f32, v: f32) -> Look {
        let grey = |k: f32, h: f32| (V3::splat(k), h);
        match self {
            Pattern::None => (V3::ONE, 0.0),
            Pattern::Lawn => {
                let big = fbm(u * 0.23, v * 0.23, 4);
                let mid = fbm(u * 2.1, v * 2.1, 3);
                let fine = noise(u * 95.0, v * 95.0);
                let k = 0.45 + 0.35 * big + 0.35 * mid + 0.45 * fine;
                let dry = step(0.5, 0.8, big);
                (
                    v3(1.0 + 0.35 * dry, 1.0 + 0.06 * dry, 1.0) * k,
                    0.012 * fine + 0.01 * mid,
                )
            }
            Pattern::Plaster => {
                let n = fbm(u * 60.0, v * 60.0, 3);
                grey(0.985 + 0.03 * fbm(u * 1.7, v * 1.7, 3), 0.000_08 * n)
            }
            Pattern::Roughcast => {
                let n = fbm(u * 130.0, v * 130.0, 3);
                let wide = fbm(u * 0.8, v * 0.8, 4);
                grey(0.88 + 0.12 * wide + 0.12 * n, 0.001_2 * n)
            }
            Pattern::Concrete => {
                let n = fbm(u * 2.2, v * 2.2, 5);
                grey(0.82 + 0.32 * n, 0.000_1 * fbm(u * 80.0, v * 80.0, 2))
            }
            Pattern::Wood => {
                let g = grain(u, v, 0.0);
                (wood(g), 0.000_12 * g)
            }
            Pattern::Planks { width, length } => {
                let (c, r, edge) = cell(u, v, length, width, |r| hash(r, 0, 1));
                let seed = 40.0 * hash(c, r, 2);
                let g = grain(u + seed, v, seed);
                let tone = 0.86 + 0.28 * hash(c, r, 3);
                let warm = 0.05 * (hash(c, r, 4) - 0.5);
                let joint = step(0.000_3, 0.002_2, edge);
                let c = wood(g) * tone * v3(1.0 + warm, 1.0, 1.0 - warm);
                (c * (0.30 + 0.70 * joint), 0.000_9 * joint + 0.000_1 * g)
            }
            Pattern::Tiles { size } => {
                let (c, r, edge) = cell(u, v, size, size, |_| 0.0);
                let j = step(0.001_2, 0.002_6, edge);
                let cloud = fbm(u * 3.0 + 9.0 * hash(c, r, 5), v * 3.0, 4);
                let tone = 0.96 + 0.06 * hash(c, r, 6) + 0.10 * (cloud - 0.5);
                grey(tone * j + 0.62 * (1.0 - j), 0.001_2 * j)
            }
            Pattern::Brick => {
                let (c, r, edge) = cell(u, v, 0.23, 0.075, |r| 0.5 * (r & 1) as f32);
                let n = fbm(u * 70.0, v * 70.0, 3);
                let j = step(0.004, 0.007, edge + 0.002 * (n - 0.5));
                let t = hash(c, r, 7);
                let brick = v3(0.80 + 0.40 * t, 0.74 + 0.42 * t, 0.72 + 0.40 * t) * (0.8 + 0.4 * n);
                (
                    brick.lerp(v3(1.55, 2.6, 3.3) * (0.85 + 0.3 * n), 1.0 - j),
                    0.006 * j + 0.001_5 * n,
                )
            }
            Pattern::Stone => {
                // Rangs de hauteur variable, moellons de longueur variable.
                let v = v + 0.03 * (fbm(u * 1.8, v * 1.8, 2) - 0.5);
                let (_, r, _) = cell(u, v, 1.0, 0.21, |_| 0.0);
                let w = 0.26 + 0.22 * hash(r, 1, 8);
                let x = u + 0.05 * (noise(u * 3.0, v * 6.0) - 0.5);
                let (c, r, edge) = cell(x, v, w, 0.21, |r| hash(r, 2, 9));
                let n = fbm(u * 24.0, v * 24.0, 4);
                let j = step(0.006, 0.018, edge + 0.012 * (n - 0.5));
                let t = hash(c, r, 10);
                let s = v3(0.82 + 0.34 * t, 0.80 + 0.32 * t, 0.78 + 0.30 * t) * (0.75 + 0.5 * n);
                (s.lerp(v3(1.12, 1.12, 1.1), 1.0 - j), 0.012 * j + 0.006 * n)
            }
            Pattern::RoofTiles => {
                const W: f32 = 0.21;
                const H: f32 = 0.34;
                let row = (v / H).floor();
                let x = u / W + 0.5 * (row as i32 & 1) as f32;
                let col = x.floor();
                let (fx, fy) = (x - col, v / H - row);
                let t = hash(col as i32, row as i32, 11);
                let n = fbm(u * 22.0, v * 22.0, 4);
                // Bord bas de la tuile dans l'ombre du rang du dessus, joint latéral creux.
                let side = step(0.0, 0.05, fx.min(1.0 - fx));
                let low = step(0.0, 0.06, 1.0 - fy);
                let tone = (0.72 + 0.42 * t) * (0.72 + 0.5 * n);
                let wear = 0.9 + 0.2 * fbm(u * 0.6, v * 0.6, 3);
                (
                    v3(tone, tone * (0.97 + 0.05 * t), tone) * (wear * (0.4 + 0.6 * side * low)),
                    // Chaque tuile s'incline : plus haute en bas de pente.
                    0.022 * (1.0 - fy) + 0.006 * side,
                )
            }
            Pattern::Shingles { width, height } => {
                let row = (v / height).floor();
                let x = u / width + 0.5 * (row as i32 & 1) as f32;
                let col = x.floor();
                let (fx, fy) = (x - col, v / height - row);
                let t = hash(col as i32, row as i32, 12);
                let n = fbm(u * 30.0, v * 30.0, 4);
                let side = step(0.001, 0.004, fx.min(1.0 - fx) * width);
                // Le bas de chaque pièce fait une ombre fine sur le rang du dessous.
                let low = step(0.0, 0.010, (1.0 - fy) * height);
                let tone = (0.80 + 0.36 * t) * (0.80 + 0.40 * n);
                (
                    V3::splat(tone * (0.45 + 0.55 * side * low)),
                    0.008 * (1.0 - fy) + 0.002 * side,
                )
            }
            Pattern::Fabric => {
                let n = noise(u * 420.0, v * 420.0);
                let m = fbm(u * 5.0, v * 5.0, 3);
                grey(0.80 + 0.22 * n + 0.14 * m, 0.000_8 * n)
            }
        }
    }
}

fn wood(g: f32) -> V3 {
    let d = 1.0 - g;
    v3(1.22 - 0.42 * d, 1.24 - 0.50 * d, 1.26 - 0.60 * d)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Pattern; 12] = [
        Pattern::Lawn,
        Pattern::Plaster,
        Pattern::Roughcast,
        Pattern::Concrete,
        Pattern::Wood,
        Pattern::Planks {
            width: 0.14,
            length: 1.4,
        },
        Pattern::Tiles { size: 0.45 },
        Pattern::Brick,
        Pattern::Stone,
        Pattern::RoofTiles,
        Pattern::Shingles {
            width: 0.165,
            height: 0.11,
        },
        Pattern::Fabric,
    ];

    /// Un motif garde la couleur choisie par la personne : facteur moyen proche de 1.
    #[test]
    fn a_pattern_keeps_the_chosen_colour() {
        for p in ALL {
            let mut sum = 0.0;
            for i in 0..100 {
                for j in 0..100 {
                    let (c, h) = p.at(i as f32 * 0.037 - 1.5, j as f32 * 0.0291 - 1.2);
                    assert!(c.x >= 0.0 && c.y >= 0.0 && c.z >= 0.0, "{p:?}");
                    assert!(h.is_finite() && h.abs() < 0.05, "{p:?}");
                    sum += c.lum();
                }
            }
            let mean = sum / 10_000.0;
            assert!((0.7..1.35).contains(&mean), "{p:?} : {mean}");
        }
    }
}
