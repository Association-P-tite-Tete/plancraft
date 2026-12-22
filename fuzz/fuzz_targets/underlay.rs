//! Calque PDF ou image : mêmes lectures que `underlay.import` (type, taille de la page, traits)
//! puis que l'affichage (décodage de l'image, textes du PDF pour le décalque) (S26.2/REQ-02).
#![no_main]
use libfuzzer_sys::fuzz_target;
use plancraft_io::underlay::{self as io, Kind};

fuzz_target!(|data: &[u8]| {
    match io::sniff(data) {
        Some(Kind::Pdf) => {
            let _ = io::pdf_page_count(data);
            let _ = io::pdf_page_size(data, 1);
            let _ = io::pdf_lines(data, 1);
            let _ = io::pdf_texts(data, 1);
        }
        Some(_) => {
            let _ = io::image_size(data);
            let _ = io::decode_image(data);
        }
        None => {}
    }
});
