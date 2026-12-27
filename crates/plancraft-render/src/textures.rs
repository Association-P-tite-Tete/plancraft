//! Textures de la vue 3D (S06.9) : images de la bibliothèque fournie (`assets/textures`) et des
//! ressources du projet, ramenées à un carré de [`LAYER`] px avec leurs mipmaps (REQ-07).
//!
//! Chaque texture devient une couche d'un tableau de textures (limites WebGL2) ; une texture
//! illisible ou en surnombre est remplacée par la couleur de base du matériau (REQ-11).

use plancraft_commands::material::{TextureInfo, TextureSource};

/// Côté d'une couche du tableau de textures, en pixels.
pub const LAYER: u32 = 256;
/// Nombre de couches au plus (limite WebGL2 : 256).
pub const MAX_LAYERS: usize = 256;

/// Images de la bibliothèque fournie, par identifiant du manifeste.
static BUILTIN: &[(&str, &[u8])] = &[
    (
        "tile_white_wall",
        include_bytes!("../../../assets/textures/tile_white_wall.png"),
    ),
    (
        "tile_grey_floor",
        include_bytes!("../../../assets/textures/tile_grey_floor.png"),
    ),
    (
        "tile_terracotta",
        include_bytes!("../../../assets/textures/tile_terracotta.png"),
    ),
    (
        "tile_ceramic",
        include_bytes!("../../../assets/textures/tile_ceramic.png"),
    ),
    (
        "parquet_oak",
        include_bytes!("../../../assets/textures/parquet_oak.png"),
    ),
    (
        "parquet_walnut",
        include_bytes!("../../../assets/textures/parquet_walnut.png"),
    ),
    (
        "parquet_planks",
        include_bytes!("../../../assets/textures/parquet_planks.png"),
    ),
    (
        "brick_red",
        include_bytes!("../../../assets/textures/brick_red.png"),
    ),
    (
        "brick_facing",
        include_bytes!("../../../assets/textures/brick_facing.png"),
    ),
    (
        "block_concrete",
        include_bytes!("../../../assets/textures/block_concrete.png"),
    ),
    (
        "block_hollow",
        include_bytes!("../../../assets/textures/block_hollow.png"),
    ),
    (
        "stone_rubble",
        include_bytes!("../../../assets/textures/stone_rubble.png"),
    ),
    (
        "stone_facing",
        include_bytes!("../../../assets/textures/stone_facing.png"),
    ),
    (
        "stone_slate",
        include_bytes!("../../../assets/textures/stone_slate.png"),
    ),
    (
        "roof_flat_tile",
        include_bytes!("../../../assets/textures/roof_flat_tile.png"),
    ),
    (
        "roof_interlocking_tile",
        include_bytes!("../../../assets/textures/roof_interlocking_tile.png"),
    ),
    (
        "roof_slate",
        include_bytes!("../../../assets/textures/roof_slate.png"),
    ),
    (
        "render_cement",
        include_bytes!("../../../assets/textures/render_cement.png"),
    ),
    (
        "render_lime",
        include_bytes!("../../../assets/textures/render_lime.png"),
    ),
    (
        "concrete_raw",
        include_bytes!("../../../assets/textures/concrete_raw.png"),
    ),
    (
        "concrete_polished",
        include_bytes!("../../../assets/textures/concrete_polished.png"),
    ),
    (
        "concrete_screed",
        include_bytes!("../../../assets/textures/concrete_screed.png"),
    ),
    (
        "wood_osb",
        include_bytes!("../../../assets/textures/wood_osb.png"),
    ),
    (
        "wood_cladding",
        include_bytes!("../../../assets/textures/wood_cladding.png"),
    ),
    (
        "wood_timber",
        include_bytes!("../../../assets/textures/wood_timber.png"),
    ),
    (
        "carpet_grey",
        include_bytes!("../../../assets/textures/carpet_grey.png"),
    ),
    (
        "carpet_beige",
        include_bytes!("../../../assets/textures/carpet_beige.png"),
    ),
];

/// Image (PNG) de la texture fournie `id`.
pub fn builtin_bytes(id: &str) -> Option<&'static [u8]> {
    BUILTIN.iter().find(|(k, _)| *k == id).map(|(_, b)| *b)
}

/// Clé d'une texture : sa source et son identifiant.
pub fn key(t: &TextureInfo) -> String {
    match t.source {
        TextureSource::Builtin => format!("builtin:{}", t.texture_id),
        TextureSource::Asset => format!("asset:{}", t.texture_id),
    }
}

/// Octets de l'image d'une texture : bibliothèque, ou ressource du projet.
pub fn bytes<'a>(
    t: &TextureInfo,
    assets: &'a plancraft_commands::template::Assets,
) -> Option<&'a [u8]> {
    match t.source {
        TextureSource::Builtin => builtin_bytes(&t.texture_id),
        TextureSource::Asset => assets.get(&t.texture_id).map(|b| b.as_slice()),
    }
}

/// Couche du tableau de textures : clé de la texture ([`key`]), proportions de l'image
/// (largeur / hauteur) et niveaux de mipmap.
pub struct Layer {
    pub key: String,
    pub aspect: f32,
    pub mips: Vec<Vec<u8>>,
}

impl Layer {
    /// Couche de l'image `bytes`, si elle est lisible.
    pub fn decode(key: String, bytes: &[u8]) -> Option<Self> {
        Some(Self {
            key,
            aspect: aspect(bytes)?,
            mips: mips(layer_rgba(bytes)?, LAYER),
        })
    }
}

/// Largeur divisée par hauteur d'une image redressée (EXIF), lues dans son en-tête.
pub fn aspect(bytes: &[u8]) -> Option<f32> {
    let (w, h) = plancraft_io::underlay::upright_size(bytes).ok()?;
    (w > 0 && h > 0).then(|| w as f32 / h as f32)
}

/// Image décodée, redressée (EXIF) et ramenée à [`LAYER`] × [`LAYER`] px RGBA (moyenne des pixels couverts).
pub fn layer_rgba(bytes: &[u8]) -> Option<Vec<u8>> {
    let r = plancraft_io::underlay::decode_upright(bytes).ok()?;
    if r.width == 0 || r.height == 0 {
        return None;
    }
    let n = LAYER as usize;
    let mut out = vec![0u8; n * n * 4];
    let (w, h) = (r.width as usize, r.height as usize);
    for y in 0..n {
        let (y0, y1) = (y * h / n, ((y + 1) * h / n).max(y * h / n + 1).min(h));
        for x in 0..n {
            let (x0, x1) = (x * w / n, ((x + 1) * w / n).max(x * w / n + 1).min(w));
            let mut sum = [0u32; 4];
            for yy in y0..y1 {
                for xx in x0..x1 {
                    let i = (yy * w + xx) * 4;
                    for (acc, v) in sum.iter_mut().zip(&r.rgba[i..i + 4]) {
                        *acc += u32::from(*v);
                    }
                }
            }
            let k = ((y1 - y0) * (x1 - x0)) as u32;
            let o = (y * n + x) * 4;
            for (dst, acc) in out[o..o + 4].iter_mut().zip(sum) {
                *dst = (acc / k) as u8;
            }
        }
    }
    Some(out)
}

/// Niveaux de mipmap d'une couche carrée de côté `side` (puissance de deux) : moyenne 2 × 2,
/// du niveau 0 (l'image) jusqu'à 1 px.
pub fn mips(level0: Vec<u8>, side: u32) -> Vec<Vec<u8>> {
    let mut out = vec![level0];
    let mut s = side as usize;
    while s > 1 {
        let prev = out.last().expect("niveau");
        let h = s / 2;
        let mut next = vec![0u8; h * h * 4];
        for y in 0..h {
            for x in 0..h {
                for c in 0..4 {
                    let at = |xx: usize, yy: usize| u32::from(prev[(yy * s + xx) * 4 + c]);
                    let v = at(2 * x, 2 * y)
                        + at(2 * x + 1, 2 * y)
                        + at(2 * x, 2 * y + 1)
                        + at(2 * x + 1, 2 * y + 1);
                    next[(y * h + x) * 4 + c] = ((v + 2) / 4) as u8;
                }
            }
        }
        out.push(next);
        s = h;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toutes_les_textures_du_manifeste_sont_embarquees() {
        for m in plancraft_commands::material::texture_manifest()
            .iter()
            .map(|e| e.id.clone())
            .collect::<Vec<_>>()
        {
            let b = builtin_bytes(&m).unwrap_or_else(|| panic!("{m}"));
            assert_eq!(
                layer_rgba(b).map(|v| v.len()),
                Some((LAYER * LAYER * 4) as usize)
            );
        }
        assert_eq!(
            BUILTIN.len(),
            plancraft_commands::material::texture_manifest()
                .iter()
                .map(|e| e.id.clone())
                .collect::<Vec<_>>()
                .len()
        );
    }

    #[test]
    fn mipmaps_jusqu_a_un_pixel() {
        let m = mips(vec![255; (LAYER * LAYER * 4) as usize], LAYER);
        assert_eq!(m.len(), 9);
        assert_eq!(m[8], vec![255; 4]);
    }
}
