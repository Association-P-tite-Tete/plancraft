//! S13.2 : boucle de proposition en ligne de commande (création, aperçu, validation sur le
//! terminal, application).

mod common;

use assert_cmd::Command;
use common::TempDir;
use predicates::prelude::*;
use serde_json::{json, Value};

fn script(d: &TempDir) -> String {
    let p = d.0.join("proposition.json");
    let s = json!({"version": 1, "steps": [
        {"id": "p", "command": "project.new", "input": {"name": "Maison"}},
        {"id": "n", "command": "level.list", "input": {"doc": "$ref:p.doc"}},
        {"id": "c", "command": "partition.create", "input": {"doc": "$ref:p.doc", "level_id": "$ref:n.levels.0.level_id", "points": [[0, 0], [4000, 0]]}},
        {"id": "pr", "command": "proposal.create", "input": {"doc": "$ref:p.doc", "title": "Retirer la cloison", "steps": [
            {"command": "wall.delete", "input": {"wall_id": "$ref:c.wall_ids.0"}}
        ]}},
        {"id": "a", "command": "proposal.apply", "input": {"doc": "$ref:p.doc", "proposal_id": "$ref:pr.proposal_id"}},
        {"id": "l", "command": "wall.list", "input": {"doc": "$ref:p.doc"}}
    ]});
    std::fs::write(&p, serde_json::to_vec(&s).unwrap()).unwrap();
    p.to_string_lossy().into_owned()
}

fn report(out: &[u8]) -> Value {
    serde_json::from_slice(out).expect("rapport JSON")
}

/// Question posée sur le terminal ; « apply » applique la proposition.
#[test]
fn proposition_validee_sur_le_terminal() {
    let d = TempDir::new("cli-proposition");
    let out = Command::cargo_bin("plancraft-cli")
        .unwrap()
        .args(["--format", "json", "run", &script(&d)])
        .write_stdin("apply\n")
        .assert()
        .success()
        .stderr(predicate::str::contains(
            "Appliquer la proposition « Retirer la cloison » (1 étape(s)) au projet ?",
        ))
        .get_output()
        .stdout
        .clone();
    let r = report(&out);
    assert_eq!(r["results"][4]["output"]["applied"], 1);
    assert_eq!(r["results"][5]["output"]["walls"], json!([]));
}

/// Refus sur le terminal : erreur `confirmation_declined`, rien d'appliqué.
#[test]
fn proposition_refusee_sur_le_terminal() {
    let d = TempDir::new("cli-proposition-refus");
    let out = Command::cargo_bin("plancraft-cli")
        .unwrap()
        .args(["--format", "json", "run", &script(&d)])
        .write_stdin("decline\n")
        .assert()
        .failure()
        .get_output()
        .stdout
        .clone();
    assert_eq!(report(&out)["error"]["code"], "confirmation_declined");
}
