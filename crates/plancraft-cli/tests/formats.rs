//! S12.8 : `plancraft-cli docs formats [--check]` écrit et contrôle `docs/formats.md`.

mod common;

use std::path::Path;

use assert_cmd::Command;
use common::TempDir;
use predicates::prelude::*;

fn cli() -> Command {
    Command::cargo_bin("plancraft-cli").unwrap()
}

/// REQ-03 : la commande écrit `formats.md` depuis le registre.
#[test]
fn req03_fichier_ecrit() {
    let d = TempDir::new("formats-ecrit");
    let dir = d.0.to_string_lossy().into_owned();
    cli()
        .args(["docs", "formats", "--dir", &dir])
        .assert()
        .success();
    let md = std::fs::read_to_string(d.0.join("formats.md")).unwrap();
    assert_eq!(md, plancraft_io::markdown());
    assert!(md.contains("glTF 2.0"));
}

/// REQ-04 : un fichier modifié à la main fait échouer `--check` en montrant la différence.
#[test]
fn req04_fichier_modifie_a_la_main_refuse() {
    let d = TempDir::new("formats-check");
    let dir = d.0.to_string_lossy().into_owned();
    cli()
        .args(["docs", "formats", "--dir", &dir])
        .assert()
        .success();
    cli()
        .args(["docs", "formats", "--check", "--dir", &dir])
        .assert()
        .success();
    let path = d.0.join("formats.md");
    let md = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, md.replace("glTF 2.0", "glTF 9.9")).unwrap();
    cli()
        .args(["docs", "formats", "--check", "--dir", &dir])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("n'est pas à jour"))
        .stderr(predicate::str::contains("glTF 9.9"));
    // Fichier absent : aussi une différence.
    std::fs::remove_file(&path).unwrap();
    cli()
        .args(["docs", "formats", "--check", "--dir", &dir])
        .assert()
        .code(1);
}

/// REQ-04 : la table du dépôt est à jour (même contrôle que la CI).
#[test]
fn req04_table_du_depot_a_jour() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs");
    cli()
        .args([
            "docs",
            "formats",
            "--check",
            "--dir",
            &dir.to_string_lossy(),
        ])
        .assert()
        .success();
}
