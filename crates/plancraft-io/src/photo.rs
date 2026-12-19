//! Photos de visite (S21.3) : position GPS lue dans les métadonnées EXIF d'un JPEG (CIPA
//! DC-008, Exif 2.3 : segment APP1 « Exif », structure TIFF, sous-répertoire GPS 0x8825).
//!
//! Les photos sont gardées telles quelles dans le paquet du projet ; les exports n'en reprennent
//! que les pixels, la position n'y est écrite que sur demande.

/// Position GPS `(latitude, longitude)` en degrés décimaux (sud et ouest négatifs) d'une photo
/// JPEG ; aucune sans métadonnées GPS lisibles.
pub fn gps(bytes: &[u8]) -> Option<(f64, f64)> {
    let tiff = exif_tiff(bytes)?;
    let le = match tiff.get(0..2)? {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    // Décalages lus dans le fichier : toute addition est vérifiée (fichier forgé, wasm32).
    let u16_at = |o: usize| -> Option<u16> {
        let b = tiff.get(o..o.checked_add(2)?)?;
        Some(if le {
            u16::from_le_bytes([b[0], b[1]])
        } else {
            u16::from_be_bytes([b[0], b[1]])
        })
    };
    let u32_at = |o: usize| -> Option<u32> {
        let b = tiff.get(o..o.checked_add(4)?)?;
        let a = [b[0], b[1], b[2], b[3]];
        Some(if le {
            u32::from_le_bytes(a)
        } else {
            u32::from_be_bytes(a)
        })
    };
    // Entrée `tag` d'un répertoire : position de sa valeur (ou de son décalage).
    let entry = |ifd: usize, tag: u16| -> Option<usize> {
        let n = usize::from(u16_at(ifd)?);
        (0..n)
            .map_while(|i| ifd.checked_add(2)?.checked_add(i.checked_mul(12)?))
            .find(|e| u16_at(*e) == Some(tag))
            .and_then(|e| e.checked_add(8))
    };
    let ifd0 = u32_at(4)? as usize;
    let gps_ifd = u32_at(entry(ifd0, 0x8825)?)? as usize;
    let rationals = |tag: u16| -> Option<f64> {
        let at = u32_at(entry(gps_ifd, tag)?)? as usize;
        let mut deg = 0.0;
        for (i, div) in [1.0, 60.0, 3600.0].into_iter().enumerate() {
            let o = at.checked_add(i * 8)?;
            let n = f64::from(u32_at(o)?);
            let d = f64::from(u32_at(o.checked_add(4)?)?);
            if d == 0.0 {
                return None;
            }
            deg += n / d / div;
        }
        Some(deg)
    };
    let reference = |tag: u16| -> Option<u8> { tiff.get(entry(gps_ifd, tag)?).copied() };
    let mut lat = rationals(2)?;
    let mut lon = rationals(4)?;
    if reference(1) == Some(b'S') {
        lat = -lat;
    }
    if reference(3) == Some(b'W') {
        lon = -lon;
    }
    Some((lat, lon))
}

/// Données TIFF du segment APP1 « Exif » d'un JPEG.
fn exif_tiff(bytes: &[u8]) -> Option<&[u8]> {
    if !bytes.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    let mut i: usize = 2;
    while i.checked_add(4).is_some_and(|e| e <= bytes.len()) {
        if bytes[i] != 0xFF {
            return None;
        }
        let marker = bytes[i + 1];
        // Début des données de l'image : plus de métadonnées après.
        if marker == 0xDA || marker == 0xD9 {
            return None;
        }
        let len = usize::from(u16::from_be_bytes([bytes[i + 2], bytes[i + 3]]));
        let body = bytes.get(i + 4..i.checked_add(2 + len)?)?;
        if marker == 0xE1 && body.starts_with(b"Exif\0\0") {
            return Some(&body[6..]);
        }
        i = i.checked_add(2 + len)?;
    }
    None
}

/// Segment APP1 « Exif » minimal portant une position GPS, à insérer après le marqueur SOI d'un
/// JPEG (tests et exemples).
pub fn exif_gps_segment(lat: f64, lon: f64) -> Vec<u8> {
    fn dms(v: f64) -> [u32; 6] {
        let v = v.abs();
        let d = v.floor();
        let m = ((v - d) * 60.0).floor();
        let s = ((v - d) * 60.0 - m) * 60.0;
        [d as u32, 1, m as u32, 1, (s * 100.0).round() as u32, 100]
    }
    let mut t: Vec<u8> = Vec::new();
    t.extend_from_slice(b"II*\0");
    t.extend_from_slice(&8u32.to_le_bytes());
    // IFD0 : une entrée, GPSInfo → 26.
    t.extend_from_slice(&1u16.to_le_bytes());
    t.extend_from_slice(&0x8825u16.to_le_bytes());
    t.extend_from_slice(&4u16.to_le_bytes());
    t.extend_from_slice(&1u32.to_le_bytes());
    t.extend_from_slice(&26u32.to_le_bytes());
    t.extend_from_slice(&0u32.to_le_bytes());
    // IFD GPS à 26 : quatre entrées, valeurs à 26 + 2 + 48 + 4 = 80.
    let values = 80u32;
    t.extend_from_slice(&4u16.to_le_bytes());
    let entries: [(u16, u16, u32, u32); 4] = [
        (1, 2, 2, u32::from(if lat < 0.0 { b'S' } else { b'N' })),
        (2, 5, 3, values),
        (3, 2, 2, u32::from(if lon < 0.0 { b'W' } else { b'E' })),
        (4, 5, 3, values + 24),
    ];
    for (tag, kind, count, value) in entries {
        t.extend_from_slice(&tag.to_le_bytes());
        t.extend_from_slice(&kind.to_le_bytes());
        t.extend_from_slice(&count.to_le_bytes());
        t.extend_from_slice(&value.to_le_bytes());
    }
    t.extend_from_slice(&0u32.to_le_bytes());
    for v in dms(lat).into_iter().chain(dms(lon)) {
        t.extend_from_slice(&v.to_le_bytes());
    }
    let mut seg = vec![0xFF, 0xE1];
    seg.extend_from_slice(&((t.len() + 8) as u16).to_be_bytes());
    seg.extend_from_slice(b"Exif\0\0");
    seg.extend_from_slice(&t);
    seg
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn position_relue() {
        let mut jpeg = vec![0xFF, 0xD8];
        jpeg.extend(exif_gps_segment(47.3220, -5.0415));
        jpeg.extend([0xFF, 0xD9]);
        let (lat, lon) = gps(&jpeg).unwrap();
        // Décalages forgés au bord de l'espace d'adresses : aucune position, pas de panique.
        for at in [4usize, 10, 22] {
            let mut forged = jpeg.clone();
            let tiff = forged.windows(6).position(|w| w == b"Exif\0\0").unwrap() + 6;
            forged[tiff + at..tiff + at + 4].copy_from_slice(&[0xFF; 4]);
            let _ = gps(&forged);
        }
        assert!((lat - 47.3220).abs() < 1e-5, "{lat}");
        assert!((lon + 5.0415).abs() < 1e-5, "{lon}");
        assert_eq!(gps(&[0xFF, 0xD8, 0xFF, 0xD9]), None);
        assert_eq!(gps(b"pas une image"), None);
    }
}
