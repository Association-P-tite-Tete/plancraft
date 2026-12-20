//! S26.2/REQ-08 : entrées de régression du fuzzing relues par les lecteurs de `plancraft-io`.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use plancraft_io::underlay::{self as io, Kind};
use plancraft_io::{dxf, mesh};

/// Entrées de `tests/fuzz-regressions/<cible>`, sans le LISEZMOI.
fn inputs(target: &str) -> Vec<(PathBuf, Vec<u8>)> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fuzz-regressions")
        .join(target);
    let Ok(rd) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut v: Vec<_> = rd
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_none_or(|e| e != "md"))
        .map(|p| {
            let b = std::fs::read(&p).unwrap();
            (p, b)
        })
        .collect();
    v.sort();
    v
}

/// Lit chaque entrée sans panique et en moins de 10 s (REQ-04).
fn replay(target: &str, read: impl Fn(&[u8])) {
    for (path, bytes) in inputs(target) {
        let t = Instant::now();
        read(&bytes);
        assert!(
            t.elapsed() < Duration::from_secs(10),
            "{} : lecture trop longue",
            path.display()
        );
    }
}

#[test]
fn dxf_regressions() {
    replay("dxf", |b| {
        let _ = dxf::read(b, None);
    });
}

#[test]
fn gltf_regressions() {
    replay("gltf", |b| {
        let _ = mesh::read_gltf(b, &mut |_| None);
    });
}

#[test]
fn obj_regressions() {
    replay("obj", |b| {
        let _ = mesh::read_obj(b, &mut |_| None);
    });
}

#[test]
fn underlay_regressions() {
    replay("underlay", |b| match io::sniff(b) {
        Some(Kind::Pdf) => {
            let _ = io::pdf_page_count(b);
            let _ = io::pdf_page_size(b, 1);
            let _ = io::pdf_lines(b, 1);
            let _ = io::pdf_texts(b, 1);
        }
        Some(_) => {
            let _ = io::image_size(b);
            let _ = io::decode_image(b);
        }
        None => {}
    });
}

/// S26.2/REQ-05 : un DXF dont les blocs s'insèrent en cascade (10 insertions par niveau, 8
/// niveaux : 10⁸ lignes) est refusé par une erreur de taille, vite et sans épuiser la mémoire.
#[test]
fn dxf_insert_cascade_is_too_large() {
    let mut s = String::from("0\nSECTION\n2\nBLOCKS\n");
    s.push_str(
        "0\nBLOCK\n2\nB0\n10\n0\n20\n0\n0\nLINE\n8\n0\n10\n0\n20\n0\n11\n1\n21\n1\n0\nENDBLK\n",
    );
    for level in 1..=8 {
        s.push_str(&format!("0\nBLOCK\n2\nB{level}\n10\n0\n20\n0\n"));
        for _ in 0..10 {
            s.push_str(&format!(
                "0\nINSERT\n8\n0\n2\nB{}\n10\n0\n20\n0\n",
                level - 1
            ));
        }
        s.push_str("0\nENDBLK\n");
    }
    s.push_str("0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nINSERT\n8\n0\n2\nB8\n10\n0\n20\n0\n0\nENDSEC\n0\nEOF\n");
    let t = Instant::now();
    let r = dxf::read(s.as_bytes(), None);
    assert!(matches!(r, Err(dxf::DxfError::TooLarge)), "{r:?}");
    assert!(t.elapsed() < Duration::from_secs(10));
}
