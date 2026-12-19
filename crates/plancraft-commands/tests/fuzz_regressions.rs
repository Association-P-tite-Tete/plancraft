//! S26.2/REQ-08 : entrées de régression du fuzzing relues par les lecteurs d'archive, de
//! `project.json` et de bloc ; garde-fou de taille des archives (REQ-05).

use std::io::Cursor;
use std::path::PathBuf;
use std::time::{Duration, Instant};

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
fn archive_regressions() {
    replay("archive", |b| {
        let _ = plancraft_model::read_archive(b);
    });
}

#[test]
fn project_json_regressions() {
    replay("project_json", |b| {
        let _ = plancraft_model::read_project(b);
    });
}

#[test]
fn block_regressions() {
    replay("block", |b| {
        let _ = plancraft_commands::block::read_block_file(b);
    });
}

/// Bombe ZIP versionnée : une entrée de 1 Gio + 1 octet de zéros (1 Mo compressé).
fn bomb(target: &str) -> Vec<u8> {
    inputs(target)
        .into_iter()
        .find(|(p, _)| p.to_string_lossy().contains("bombe-zip"))
        .expect("bombe ZIP de tests/fuzz-regressions")
        .1
}

/// REQ-05 : une entrée de plus de 1 Gio décompressée (bombe ZIP) est refusée par une erreur de
/// taille avant d'allouer, dans l'archive de projet comme dans le bloc.
#[test]
fn zip_bomb_is_refused() {
    let t = Instant::now();
    match plancraft_model::read_archive(&bomb("archive")) {
        Err(plancraft_model::ArchiveError::Corrupted(m)) => {
            assert!(m.contains("decompressed_too_large"), "{m}")
        }
        other => panic!("{other:?}"),
    }
    let err = plancraft_commands::block::read_block_file(&bomb("block")).unwrap_err();
    assert_eq!(err.code, "invalid_block");
    assert!(t.elapsed() < Duration::from_secs(2));
}

/// REQ-05 : la taille annoncée par l'en-tête est contrôlée avant d'allouer, et une entrée qui
/// ment sur sa taille est arrêtée à la limite.
#[test]
fn zip_entry_budget() {
    let mut budget = 10;
    let err = plancraft_model::read_zip_entry(&mut Cursor::new(vec![0u8; 4]), 11, &mut budget);
    assert!(err.is_err());
    let err = plancraft_model::read_zip_entry(&mut Cursor::new(vec![0u8; 11]), 4, &mut budget);
    assert!(err.is_err());
    let ok = plancraft_model::read_zip_entry(&mut Cursor::new(vec![0u8; 4]), 4, &mut budget);
    assert_eq!(ok.unwrap().len(), 4);
    assert_eq!(budget, 6);
}
