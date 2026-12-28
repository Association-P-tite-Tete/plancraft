//! Historique des projets témoins du format (`tests/corpus/format`) : tout annuler rend le projet
//! de départ de l'historique, tout rétablir rend le projet du fichier. Les seuls écarts admis
//! sont nommés ici, et ne valent que pour d'anciens formats.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{registry, Env, IoError, Workspace};
use plancraft_model::Project;
use serde_json::{json, Value};

/// Formats dont l'historique crée des calques sans noter leur identifiant : rétablir s'arrête à
/// la première commande qui cite un de ces calques.
const LAYERS_WITHOUT_ID: std::ops::RangeInclusive<u32> = 13..=64;

/// Dernier témoin écrit avant que l'historique garde signalements, dates de copie et ressource
/// des modèles importés.
const BEFORE_EXACT: u32 = 78;

/// Écarts connus après avoir tout annulé, laissés par l'historique tel qu'il a été écrit.
fn forgive_undone(version: u32, base: &mut Project, empty: &mut Project) {
    // Vues prédéfinies réglées par la migration, sans opération dans l'historique.
    if (18..=32).contains(&version) {
        base.views = empty.views.clone();
    }
    // L'annulation de `import.model` n'enlevait pas la ressource du modèle.
    if (42..=BEFORE_EXACT).contains(&version) {
        assert!(empty.assets.len() <= 1, "v{version}");
        empty.assets = base.assets.clone();
    }
}

/// Relevés en cours et leurs photos (S14.19) : hors de l'historique par contrat, ils restent quand
/// on annule tout.
fn forgive_surveys(base: &Project, empty: &mut Project) {
    for survey in std::mem::take(&mut empty.surveys) {
        for id in survey.walls.iter().flat_map(|w| &w.photos) {
            if !base.assets.contains_key(id) {
                empty.assets.remove(id);
            }
        }
    }
}

/// Écarts connus après avoir tout rétabli.
fn forgive_redone(version: u32, file: &mut Project, redone: &mut Project) {
    // Identifiants et dates des signalements, date de copie des prix : pas notés jusque-là.
    if version <= BEFORE_EXACT {
        assert_eq!(file.issues.len(), redone.issues.len(), "v{version}");
        for (a, b) in file.issues.iter().zip(&mut redone.issues) {
            b.id = a.id;
            b.created_at = a.created_at.clone();
            for (a, b) in a.comments.iter().zip(&mut b.comments) {
                (b.id, b.viewpoint_id) = (a.id, a.viewpoint_id);
                b.date = a.date.clone();
            }
            for (a, b) in a.viewpoints.iter().zip(&mut b.viewpoints) {
                b.id = a.id;
            }
        }
        for (a, b) in file.prices.iter().zip(&mut redone.prices) {
            b.copied_on = a.copied_on.clone();
        }
    }
    for (a, b) in file.levels.iter().zip(&mut redone.levels) {
        // Depuis le format 76, la découpe d'un évier suit le doublage du mur.
        if version <= 75 {
            for (a, b) in a.worktops.iter().zip(&mut b.worktops) {
                for (a, b) in a.cutouts.iter().zip(&mut b.cutouts) {
                    b.center = a.center;
                }
            }
        }
        // Contour des pièces arrondi autrement.
        if version == 65 {
            for (a, b) in a.rooms.iter().zip(&mut b.rooms) {
                b.polygon = a.polygon.clone();
            }
        }
    }
}

struct TestEnv(AtomicU64);
impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        1_796_651_100_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        let mut b = [0u8; 10];
        b[2..].copy_from_slice(&self.0.fetch_add(1, Ordering::SeqCst).to_be_bytes());
        b
    }
    fn read_file(&self, path: &str) -> Result<Vec<u8>, IoError> {
        Ok(std::fs::read(path).unwrap())
    }
}

#[test]
fn tout_annuler_puis_retablir() {
    let reg = registry();
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/corpus/format");
    let (mut failed, mut wrong) = (Vec::new(), Vec::new());
    let mut seen = 0;
    for version in 1..=plancraft_model::SCHEMA_VERSION {
        let path = dir.join(format!("v{version:02}.plancraft"));
        if !path.exists() {
            continue; // absence contrôlée par `format_versions` (plancraft-model)
        }
        seen += 1;
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg
            .execute("project.open", json!({ "path": path }), &mut ws)
            .unwrap()
            .output["doc"]
            .clone();
        let name = doc.as_str().unwrap().to_owned();
        let mut file = ws.docs[&name].project.clone();
        let mut base = ws.docs[&name].history.base().clone();
        // Répète la commande jusqu'à ce qu'il n'y ait plus rien à faire.
        let mut all = |command: &str, end: &str| loop {
            match reg.execute(command, json!({ "doc": doc }), &mut ws) {
                Ok(_) => {}
                Err(e) if e.code == end => return ws.docs[&name].project.clone(),
                Err(e) => {
                    failed.push(format!("v{version} {command} : {} {:?}", e.code, e.params));
                    return ws.docs[&name].project.clone();
                }
            }
        };
        let mut empty = all("history.undo", "nothing_to_undo");
        forgive_surveys(&base, &mut empty);
        forgive_undone(version, &mut base, &mut empty);
        check(&mut wrong, format!("v{version} annulé"), &base, &empty);
        if LAYERS_WITHOUT_ID.contains(&version) {
            continue;
        }
        let mut redone = all("history.redo", "nothing_to_redo");
        // Les premiers formats n'ont pas tout ce que les commandes d'aujourd'hui ajoutent.
        if version > *LAYERS_WITHOUT_ID.end() {
            forgive_redone(version, &mut file, &mut redone);
            check(&mut wrong, format!("v{version} rétabli"), &file, &redone);
        }
        let mut empty = all("history.undo", "nothing_to_undo");
        forgive_surveys(&base, &mut empty);
        forgive_undone(version, &mut base, &mut empty);
        check(
            &mut wrong,
            format!("v{version} annulé de nouveau"),
            &base,
            &empty,
        );
    }
    failed.extend(wrong);
    assert!(seen > 0 && failed.is_empty(), "{seen} témoins, {failed:#?}");
}

/// Compare deux projets champ par champ, la date de modification mise à part.
fn check(wrong: &mut Vec<String>, what: String, want: &Project, got: &Project) {
    let fields = |p: &Project| match serde_json::to_value(p).unwrap() {
        Value::Object(m) => m,
        _ => unreachable!(),
    };
    let (want, got) = (fields(want), fields(got));
    let keys: std::collections::BTreeSet<_> = want.keys().chain(got.keys()).collect();
    for k in keys {
        if k != "modified_at" && want.get(k) != got.get(k) {
            wrong.push(format!("{what} : {k}"));
        }
    }
}
