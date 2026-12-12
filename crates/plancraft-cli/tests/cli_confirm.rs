//! S02.7/REQ-10 : une commande qui demande une validation pose la question sur le terminal.

mod common;

use assert_cmd::Command;
use common::TempDir;
use predicates::prelude::*;
use serde_json::{json, Value};

fn script(d: &TempDir) -> String {
    let p = d.0.join("renommer.json");
    let s = json!({"version": 1, "steps": [
        {"id": "p", "command": "project.new", "input": {"name": "Maison"}},
        {"id": "c", "command": "test.confirm", "input": {"doc": "$ref:p.doc", "name": "Villa"}}
    ]});
    std::fs::write(&p, serde_json::to_vec(&s).unwrap()).unwrap();
    p.to_string_lossy().into_owned()
}

fn cli() -> Command {
    let mut c = Command::cargo_bin("plancraft-cli").unwrap();
    c.env("PLANCRAFT_TEST_COMMANDS", "1");
    c
}

fn report(out: &[u8]) -> Value {
    serde_json::from_slice(out).expect("rapport JSON")
}

/// Réponse « oui » (par identifiant) : question et choix affichés, commande appliquée.
#[test]
fn req10_question_sur_le_terminal_oui() {
    let d = TempDir::new("cli-confirm-oui");
    let out = cli()
        .args(["--format", "json", "run", &script(&d)])
        .write_stdin("yes\n")
        .assert()
        .success()
        .stderr(predicate::str::contains(
            "Renommer le projet en « Villa » ?",
        ))
        .stderr(predicate::str::contains("1. Oui (yes) *"))
        .stderr(predicate::str::contains("2. Non (no)"))
        .get_output()
        .stdout
        .clone();
    assert_eq!(report(&out)["results"][1]["output"]["choice"], "yes");
}

/// Réponse « 2 » (non) : refus, code d'erreur métier, rien d'appliqué.
#[test]
fn req10_refus_par_numero() {
    let d = TempDir::new("cli-confirm-non");
    let out = cli()
        .args(["--format", "json", "run", &script(&d)])
        .write_stdin("2\n")
        .assert()
        .failure()
        .get_output()
        .stdout
        .clone();
    assert_eq!(report(&out)["error"]["code"], "confirmation_declined");
}

/// Ligne vide : choix par défaut ; fin d'entrée : la demande reste l'erreur de l'étape.
#[test]
fn req10_defaut_et_fin_d_entree() {
    let d = TempDir::new("cli-confirm-defaut");
    let s = script(&d);
    let out = cli()
        .args(["--format", "json", "run", &s])
        .write_stdin("\n")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(report(&out)["results"][1]["output"]["choice"], "yes");
    let out = cli()
        .args(["--format", "json", "run", &s])
        .write_stdin("")
        .assert()
        .failure()
        .get_output()
        .stdout
        .clone();
    assert_eq!(report(&out)["error"]["code"], "input_required");
}

/// `--confirm auto` : aucune question, choix par défaut.
#[test]
fn req10_mode_automatique() {
    let d = TempDir::new("cli-confirm-auto");
    cli()
        .args(["--format", "json", "run", "--confirm", "auto", &script(&d)])
        .write_stdin("")
        .assert()
        .success()
        .stderr(predicate::str::contains("Renommer").not());
}
