//! S25.9 : reconnaissance du format par le contenu (REQ-06, REQ-09).

use std::path::PathBuf;

use plancraft_io::registry::{detect, sniff};

fn corpus() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/corpus")
}

fn read(rel: &str) -> Vec<u8> {
    std::fs::read(corpus().join(rel)).unwrap_or_else(|e| panic!("{rel} : {e}"))
}

#[test]
fn req06_corpus_reconnu_par_le_contenu() {
    let cases = [
        ("reference/appartement.plancraft", "plancraft"),
        ("reference/maison-plain-pied.plancraft", "plancraft"),
        ("plancraft_block/salon.plancraft-block", "plancraft_block"),
        ("project_json/appartement.json", "project_json"),
        ("pdf_underlay/imagemagick-plan.png", "pdf_underlay"),
        ("pdf_underlay/imagemagick-plan.jpg", "pdf_underlay"),
        ("bcf/plancraft-deux-remarques.bcf", "bcf"),
        ("gltf/khronos-box.glb", "gltf"),
        ("gltf/Triangle.gltf", "gltf"),
        ("obj/cube-quadrangles.obj", "obj"),
        ("obj/plancraft-maison-plain-pied.obj", "obj"),
        ("obj/tabouret-indices-negatifs.obj", "obj"),
    ];
    for (rel, want) in cases {
        assert_eq!(sniff(&read(rel)), Some(want), "{rel}");
    }
    for entry in std::fs::read_dir(corpus().join("dxf")).unwrap() {
        let path = entry.unwrap().path();
        assert_eq!(
            sniff(&std::fs::read(&path).unwrap()),
            Some("dxf"),
            "{path:?}"
        );
    }
}

#[test]
fn req06_dxf_renomme_en_txt() {
    let bytes = read("dxf/ezdxf-dxflib.dxf");
    assert_eq!(detect(&bytes, "plan.txt"), Some("dxf"));
    // Le contenu l'emporte sur l'extension.
    assert_eq!(
        detect(&read("pdf_underlay/imagemagick-plan.png"), "plan.dxf"),
        Some("pdf_underlay")
    );
}

#[test]
fn signatures_binaires() {
    assert_eq!(sniff(b"%PDF-1.7\n"), Some("pdf_underlay"));
    assert_eq!(sniff(b"II*\0\x08\0\0\0"), Some("pdf_underlay"));
    assert_eq!(sniff(b"RIFF\x10\0\0\0WEBPVP8 "), Some("pdf_underlay"));
    assert_eq!(sniff(b"AC1027\0\0\0"), Some("dwg"));
    assert_eq!(sniff(b"ISO-10303-21;\nHEADER;\n"), Some("ifc4_import"));
    assert_eq!(sniff(b"ASTM-E57\0\0"), Some("e57"));
}

#[test]
fn req09_binaire_aleatoire_inconnu() {
    // Suite pseudo-aléatoire fixe (générateur congruentiel).
    let mut x: u32 = 0x2545_f491;
    let bytes: Vec<u8> = (0..4096)
        .map(|_| {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (x >> 24) as u8
        })
        .collect();
    assert_eq!(sniff(&bytes), None);
    assert_eq!(detect(&bytes, "bruit.dxf"), None);
    assert_eq!(detect(&bytes, "bruit.bin"), None);
    assert_eq!(detect(b"", "vide.obj"), None);
    // Texte quelconque : reconnu seulement par une extension de format texte.
    assert_eq!(detect(b"bonjour\n", "note.txt"), None);
    assert_eq!(detect(b"PK\x03\x04autre", "x.zip"), None);
}
