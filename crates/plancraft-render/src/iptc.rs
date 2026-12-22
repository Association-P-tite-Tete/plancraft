//! Métadonnées IPTC des images (S06.5) : lecture du type de source, aussi pour le navigateur.

/// Type de source IPTC écrit dans un PNG, s'il y en a un.
pub fn ai_source_type(png_bytes: &[u8]) -> Option<String> {
    let decoder = png::Decoder::new(std::io::Cursor::new(png_bytes));
    let reader = decoder.read_info().ok()?;
    let info = reader.info();
    info.utf8_text.iter().find_map(|t| {
        let text = t.get_text().ok()?;
        let at = text.find("DigitalSourceType=\"")? + "DigitalSourceType=\"".len();
        let end = text[at..].find('"')?;
        Some(text[at..at + end].to_owned())
    })
}
