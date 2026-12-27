//! `plancraft-cli dev corpus-format` (S26.4/REQ-07) : le témoin reconstruit depuis l'historique
//! git est identique au fichier versionné.
//!
//! Ignoré par défaut : il compile la CLI d'un ancien commit (environ une minute) et demande un
//! clone complet (`git fetch --unshallow`). À lancer avec
//! `cargo test -p plancraft-cli --test corpus_format -- --ignored`.

use assert_cmd::Command;

#[test]
#[ignore = "compile un ancien commit ; historique git complet requis"]
fn req07_temoin_v20_reconstruit_identique() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    Command::cargo_bin("plancraft-cli")
        .unwrap()
        .args([
            "dev",
            "corpus-format",
            "--version",
            "20",
            "--check",
            "--repo",
            root,
        ])
        .assert()
        .success();
}

#[test]
fn version_inconnue_refusee() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    Command::cargo_bin("plancraft-cli")
        .unwrap()
        .args(["dev", "corpus-format", "--version", "999", "--repo", root])
        .assert()
        .failure();
}
