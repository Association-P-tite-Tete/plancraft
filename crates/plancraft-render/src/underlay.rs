//! Calques de fond dans la vue plan (S12.1) : image ou page de PDF posée sous les objets du
//! niveau, avec son opacité (REQ-06).
//!
//! Une page de PDF est rasterisée à la finesse du zoom (REQ-09) : la résolution suit, par
//! puissances de deux, le nombre de pixels d'écran par pixel de référence de la page, de 1 à 16
//! fois la résolution de référence (150 points par pouce). Une image trop grande pour l'écran
//! est réduite de même avant l'envoi au GPU.

use plancraft_io::underlay::{decode_image, rasterize_pdf, Raster, UnderlayError};
use plancraft_model::Underlay;

/// Calque de fond à dessiner : sa définition et les octets de sa ressource.
#[derive(Debug, Clone, Copy)]
pub struct UnderlayLayer<'a> {
    pub underlay: &'a Underlay,
    pub bytes: &'a [u8],
}

/// Finesse de rasterisation `e` (2^e pixels de texture par pixel de référence) pour une vue de
/// `px_per_mm` pixels d'écran par mm : la plus petite puissance de deux qui donne au moins un
/// pixel de texture par pixel d'écran, de 2^0 à 2^4 pour une page de PDF, de 2^−8 à 2^0 pour
/// une image (jamais agrandie).
pub fn raster_exponent(u: &Underlay, px_per_mm: f64) -> i32 {
    let needed = px_per_mm * u.mm_per_px;
    let e = if needed > 0.0 && needed.is_finite() {
        needed.log2().ceil() as i32
    } else {
        0
    };
    if u.page.is_some() {
        e.clamp(0, 4)
    } else {
        e.clamp(-8, 0)
    }
}

/// Image du calque à la finesse `e`, côté limité à `max_side`.
pub fn raster(layer: &UnderlayLayer<'_>, e: i32, max_side: u32) -> Result<Raster, UnderlayError> {
    let u = layer.underlay;
    let factor = 2f64.powi(e);
    let r = match u.page {
        Some(page) => rasterize_pdf(layer.bytes, page, factor)?,
        None => {
            let r = decode_image(layer.bytes)?;
            let side = r.width.max(r.height);
            let target = ((f64::from(side) * factor).ceil() as u32).max(1);
            r.fit(target)
        }
    };
    Ok(r.fit(max_side))
}

#[cfg(test)]
mod tests {
    use super::*;
    use plancraft_model::ProjectId;

    fn underlay(page: Option<u32>, mm_per_px: f64) -> Underlay {
        Underlay {
            id: ProjectId::nil(),
            name: None,
            asset_id: String::new(),
            page,
            width_px: 100,
            height_px: 100,
            mm_per_px,
            rotation_deg: 0.0,
            offset: [0.0, 0.0],
            opacity: 1.0,
            locked: false,
            visible: true,
            lines: Vec::new(),
        }
    }

    #[test]
    fn finesse_suit_le_zoom() {
        let pdf = underlay(Some(1), 10.0);
        // 1:100 sur un écran à 96 ppp : 0,0378 px par mm → page de référence suffisante.
        assert_eq!(raster_exponent(&pdf, 0.0378), 0);
        // Zoom ×4 : 2,5 px d'écran par pixel de page → 4 fois plus fin.
        assert_eq!(raster_exponent(&pdf, 0.25), 2);
        assert_eq!(raster_exponent(&pdf, 100.0), 4);
        let img = underlay(None, 10.0);
        assert_eq!(raster_exponent(&img, 1.0), 0);
        assert_eq!(raster_exponent(&img, 0.02), -2);
    }
}
