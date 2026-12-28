//! Images qui entrent dans un projet (S21.3) : ce que l'appareil ou le logiciel y a noté (position,
//! date, modèle, auteur, commentaire, miniature, données après la fin) est retiré sans toucher aux
//! pixels. Restent l'orientation, sans laquelle l'image tournerait, et ce qui décrit ses couleurs
//! et son échelle.

use crate::photo::{exif_block, exif_segment, gps};
use crate::underlay::{
    decode_image, encode_again, orientation, sniff, whole_jpeg, Kind, UnderlayError,
};

/// `bytes` sans métadonnées ; `keep_gps` garde la position d'un JPEG. Les pixels et leurs dimensions
/// ne changent pas. Un TIFF devient un PNG ; un fichier qui n'est pas une image matricielle est
/// rendu tel quel. Erreur : image illisible, coupée ou trop grande, à refuser.
pub fn strip(bytes: &[u8], keep_gps: bool) -> Result<Vec<u8>, UnderlayError> {
    let kind = match sniff(bytes) {
        Some(Kind::Pdf) | None => return Ok(bytes.to_vec()),
        Some(kind) => kind,
    };
    if kind == Kind::Jpeg {
        whole_jpeg(bytes)?;
    }
    let turn = orientation(bytes)
        .ok()
        .map(image::metadata::Orientation::to_exif)
        .filter(|o| *o != 1);
    let place = gps(bytes).filter(|_| keep_gps);
    let bare = match kind {
        Kind::Jpeg => jpeg(bytes, turn, place),
        Kind::Png => png(bytes, turn),
        Kind::Webp => webp(bytes, turn),
        Kind::Tiff | Kind::Pdf => None,
    };
    if let Some(bare) = bare.filter(|b| decode_image(b).is_ok()) {
        return Ok(bare);
    }
    // Structure inattendue : ses pixels, encodés de nouveau.
    let mut again = encode_again(bytes)?;
    if place.is_some() {
        again.splice(2..2, exif_segment(None, place));
    }
    Ok(again)
}

fn jpeg(bytes: &[u8], turn: Option<u8>, place: Option<(f64, f64)>) -> Option<Vec<u8>> {
    let mut out = bytes[..2].to_vec();
    if turn.is_some() || place.is_some() {
        out.extend(exif_segment(turn, place));
    }
    let mut at = 2;
    loop {
        // Octets parasites entre deux segments, ou `FF` de remplissage : sautés comme par les
        // lecteurs d'images.
        while *bytes.get(at)? != 0xff || matches!(*bytes.get(at + 1)?, 0x00 | 0xff) {
            at += 1;
        }
        let marker = bytes[at + 1];
        if marker == 0xd9 {
            out.extend([0xff, 0xd9]);
            return Some(out);
        }
        let size = usize::from(u16::from_be_bytes([
            *bytes.get(at + 2)?,
            *bytes.get(at + 3)?,
        ]));
        let segment = bytes.get(at..at + 2 + size)?;
        let body = segment.get(4..)?;
        match marker {
            // En-tête JFIF, sans sa miniature.
            0xe0 if body.starts_with(b"JFIF\0") && body.len() >= 14 => {
                out.extend([0xff, 0xe0, 0, 16]);
                out.extend(&body[..12]);
                out.extend([0, 0]);
            }
            // Profil de couleurs ; couleurs d'un JPEG à quatre encres.
            0xe2 if body.starts_with(b"ICC_PROFILE\0") => out.extend(segment),
            0xee if body.starts_with(b"Adobe") => out.extend(segment),
            0xc0..=0xcf | 0xda..=0xdf => out.extend(segment),
            _ => {}
        }
        at += 2 + size;
        if marker == 0xda {
            // Données de l'image, jusqu'à la marque suivante.
            let start = at;
            while let Some(pair) = bytes.get(at..at + 2) {
                if pair[0] == 0xff && !matches!(pair[1], 0x00 | 0xd0..=0xd7) {
                    break;
                }
                at += 1;
            }
            if at + 2 > bytes.len() {
                // Photo coupée : elle le reste.
                out.extend(&bytes[start..]);
                return Some(out);
            }
            out.extend(&bytes[start..at]);
        }
    }
}

fn png(bytes: &[u8], turn: Option<u8>) -> Option<Vec<u8>> {
    const KEPT: [&[u8]; 16] = [
        b"IHDR", b"PLTE", b"tRNS", b"IDAT", b"IEND", b"gAMA", b"cHRM", b"sRGB", b"iCCP", b"cICP",
        b"sBIT", b"bKGD", b"pHYs", b"acTL", b"fcTL", b"fdAT",
    ];
    let mut out = bytes.get(..8)?.to_vec();
    let mut at = 8;
    loop {
        let size = u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?) as usize;
        let kind = bytes.get(at + 4..at + 8)?;
        let end = at.checked_add(12)?.checked_add(size)?;
        let chunk = bytes.get(at..end)?;
        if KEPT.contains(&kind) {
            out.extend(chunk);
        }
        if let (b"IHDR", Some(turn)) = (kind, turn) {
            let mut body = b"eXIf".to_vec();
            body.extend(exif_block(Some(turn), None));
            out.extend(((body.len() - 4) as u32).to_be_bytes());
            out.extend(&body);
            out.extend(crc32(&body).to_be_bytes());
        }
        if kind == b"IEND" {
            return Some(out);
        }
        at = end;
    }
}

/// Somme de contrôle d'un bloc PNG (ISO 3309).
pub(crate) fn crc32(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(u32::MAX, |crc, b| {
        (0..8).fold(crc ^ u32::from(*b), |c, _| {
            (c >> 1) ^ (0xedb8_8320 & (c & 1).wrapping_neg())
        })
    })
}

fn webp(bytes: &[u8], turn: Option<u8>) -> Option<Vec<u8>> {
    /// Drapeaux de l'en-tête étendu : métadonnées EXIF et XMP présentes.
    const EXIF: u8 = 0x08;
    const XMP: u8 = 0x04;
    let mut chunks = Vec::new();
    let end = u32::from_le_bytes(bytes.get(4..8)?.try_into().ok()?) as usize;
    let end = end.checked_add(8).filter(|e| *e <= bytes.len())?;
    let mut at = 12;
    while at < end {
        let size = u32::from_le_bytes(bytes.get(at + 4..at + 8)?.try_into().ok()?) as usize;
        let next = at.checked_add(8)?.checked_add(size)?;
        let mut chunk = bytes.get(at..next)?.to_vec();
        match &chunk[..4] {
            b"VP8X" => {
                let flags = chunk.get_mut(8)?;
                *flags &= !(EXIF | XMP);
                if turn.is_some() {
                    *flags |= EXIF;
                }
            }
            b"VP8 " | b"VP8L" | b"ALPH" | b"ANIM" | b"ANMF" | b"ICCP" => {}
            _ => chunk.clear(),
        }
        chunks.extend(&chunk);
        // Taille impaire : un octet de remplissage.
        if chunk.len() % 2 == 1 {
            chunks.push(0);
        }
        at = next + size % 2;
    }
    if let Some(turn) = turn {
        let body = exif_block(Some(turn), None);
        chunks.extend(b"EXIF");
        chunks.extend((body.len() as u32).to_le_bytes());
        chunks.extend(&body);
    }
    let mut out = b"RIFF".to_vec();
    out.extend((chunks.len() as u32 + 4).to_le_bytes());
    out.extend(b"WEBP");
    out.extend(chunks);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::underlay::{encode_image, image_size, Raster};

    fn raster() -> Raster {
        Raster {
            width: 40,
            height: 20,
            rgba: (0..40 * 20 * 4)
                .map(|i| if i % 4 == 3 { 255 } else { (i * 7 % 251) as u8 })
                .collect(),
        }
    }

    fn has(bytes: &[u8], what: &str) -> bool {
        bytes.windows(what.len()).any(|w| w == what.as_bytes())
    }

    /// Mêmes pixels, même orientation, plus rien du texte ajouté ; un second passage ne change rien.
    fn check(dirty: &[u8], keep_gps: bool) -> Vec<u8> {
        assert!(has(dirty, "Lilas"));
        let clean = strip(dirty, keep_gps).unwrap();
        assert!(!has(&clean, "Lilas"));
        assert_eq!(decode_image(&clean), decode_image(dirty));
        assert_eq!(orientation(&clean), orientation(dirty));
        assert_eq!(strip(&clean, keep_gps).unwrap(), clean);
        clean
    }

    fn segment(marker: u8, body: &[u8]) -> Vec<u8> {
        let size = (body.len() as u16 + 2).to_be_bytes();
        [&[0xff, marker], &size[..], body].concat()
    }

    #[test]
    fn jpeg_sans_metadonnees() {
        let whole = encode_image(&raster(), Kind::Jpeg);
        assert_eq!(strip(&whole, false).unwrap(), whole);
        for turn in [None, Some(6)] {
            let mut dirty = whole[..2].to_vec();
            dirty.extend(exif_segment(turn, Some((47.322, 5.0415))));
            for (m, body) in [
                (0xe1, &b"http://ns.adobe.com/xap/1.0/\0Lilas"[..]),
                (0xed, b"Photoshop 3.0\0Lilas"),
                (0xfe, b"12 rue des Lilas"),
            ] {
                dirty.extend(segment(m, body));
            }
            dirty.extend(segment(0xe2, b"ICC_PROFILE\0\x01\x01profil"));
            dirty.extend(&whole[2..]);
            dirty.extend(b"video Lilas");
            let clean = check(&dirty, false);
            assert!(gps(&clean).is_none() && has(&clean, "profil"));
            assert_eq!(has(&clean, "Exif"), turn.is_some());
            let (lat, lon) = gps(&check(&dirty, true)).unwrap();
            assert!((lat - 47.322).abs() < 1e-5 && (lon - 5.0415).abs() < 1e-5);
            // Coupée au milieu de ses pixels : refusée, comme par `clean_photo`.
            assert!(strip(&dirty[..dirty.len() - 200], false).is_err());
        }
    }

    #[test]
    fn png_sans_metadonnees() {
        let whole = encode_image(&raster(), Kind::Png);
        assert_eq!(strip(&whole, false).unwrap(), whole);
        let chunk = |kind: &[u8], body: &[u8]| {
            let typed = [kind, body].concat();
            let size = (body.len() as u32).to_be_bytes();
            [&size[..], &typed, &crc32(&typed).to_be_bytes()].concat()
        };
        for turn in [None, Some(6)] {
            let mut dirty = whole[..33].to_vec();
            dirty.extend(chunk(b"pHYs", &[0, 0, 0x2e, 0x23, 0, 0, 0x2e, 0x23, 1]));
            if turn.is_some() {
                dirty.extend(chunk(b"eXIf", &exif_block(turn, Some((47.322, 5.0415)))));
            }
            dirty.extend(chunk(b"tEXt", b"Author\0Lilas"));
            dirty.extend(&whole[33..]);
            dirty.extend(b"Lilas");
            assert!(has(&check(&dirty, false), "pHYs"));
        }
    }

    #[test]
    fn webp_sans_metadonnees() {
        let whole = encode_image(&raster(), Kind::Webp);
        assert_eq!(strip(&whole, false).unwrap(), whole);
        for turn in [None, Some(6)] {
            let mut body = b"VP8X\x0a\0\0\0\x0c\0\0\0\x27\0\0\x13\0\0".to_vec();
            body.extend(&whole[12..]);
            let exif = exif_block(turn, Some((47.322, 5.0415)));
            for (kind, data) in [(b"EXIF", &exif[..]), (b"XMP ", b"<x>Lilas</x>")] {
                body.extend(kind);
                body.extend((data.len() as u32).to_le_bytes());
                body.extend(data);
            }
            let size = (body.len() as u32 + 4).to_le_bytes();
            let dirty = [b"RIFF", &size[..], b"WEBP", &body, b"Lilas"].concat();
            check(&dirty, false);
        }
    }

    #[test]
    fn autres_fichiers() {
        let tiff = encode_image(&raster(), Kind::Tiff);
        let png = strip(&tiff, false).unwrap();
        assert_eq!(sniff(&png), Some(Kind::Png));
        assert_eq!(image_size(&png), Ok((40, 20)));
        for other in [&b"texte"[..], b"%PDF-1.7", b""] {
            assert_eq!(strip(other, false).unwrap(), other);
        }
    }

    /// Octets parasites et `FF` de remplissage entre deux segments : les pixels restent à
    /// l'identique, et la position se lit.
    #[test]
    fn jpeg_mal_forme() {
        let whole = encode_image(&raster(), Kind::Jpeg);
        for stray in [&[0xff, 0xff][..], &[0x00], &[0x12, 0xff, 0x00]] {
            let mut dirty = whole[..2].to_vec();
            dirty.extend(segment(0xfe, b"Lilas"));
            dirty.extend(stray);
            dirty.extend(exif_segment(Some(6), Some((47.322, 5.0415))));
            dirty.extend(stray);
            dirty.extend(segment(0xe2, b"ICC_PROFILE\0\x01\x01profil"));
            dirty.extend(segment(0xfe, b"12 rue des Lilas"));
            dirty.extend(&whole[2..]);
            let clean = strip(&dirty, false).unwrap();
            assert!(has(&clean, "profil") && !has(&clean, "Lilas"));
            assert_eq!(decode_image(&clean), decode_image(&whole));
            assert!(gps(&clean).is_none());
            assert!(gps(&strip(&dirty, true).unwrap()).is_some(), "{stray:?}");
        }
    }

    /// Image coupée avant ses pixels, ou qui annonce une taille démesurée : refusée.
    #[test]
    fn image_illisible_refusee() {
        let jpeg = encode_image(&raster(), Kind::Jpeg);
        let sof = jpeg.windows(2).position(|w| w == [0xff, 0xc0]).unwrap();
        let huge = [Kind::Png, Kind::Tiff].map(crate::underlay::oversized);
        for bad in [&jpeg[..sof], b"\x89PNG\r\n\x1a\n123", &huge[0], &huge[1]] {
            assert!(strip(bad, false).is_err());
            assert!(decode_image(bad).is_err());
            assert!(crate::underlay::decode_upright(bad).is_err());
        }
    }
}
