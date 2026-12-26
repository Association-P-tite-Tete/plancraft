//! Historique des projets témoins du format (`tests/corpus/format`) : tout annuler aboutit
//! toujours, tout rétablir aussi, et recommencer rend le même projet. Le projet rétabli n'est pas
//! comparé au fichier : une commande enregistrée par une version ancienne se rejoue avec les
//! suites automatiques d'aujourd'hui (découpe d'évier qui suit le mur, par exemple).

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{registry, Env, IoError, Workspace};
use serde_json::json;

/// Premier format dont l'historique garde l'identifiant de chaque calque créé.
const LAYER_IDS: u32 = 65;
/// Premier format dont l'historique garde les remarques telles que créées.
const ISSUES: u32 = 76;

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
    let mut failed = Vec::new();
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
        let empty = all("history.undo", "nothing_to_undo");
        assert!(
            empty.levels.iter().all(|l| l.walls.is_empty()),
            "v{version}"
        );
        if version < LAYER_IDS {
            continue;
        }
        let mut first = all("history.redo", "nothing_to_redo");
        let again = all("history.undo", "nothing_to_undo");
        let mut second = all("history.redo", "nothing_to_redo");
        if version < ISSUES {
            first.issues.clear();
            second.issues.clear();
        }
        // La date de modification seule bouge à chaque passage.
        second.modified_at = first.modified_at.clone();
        if first != second {
            failed.push(format!("v{version} : rétabli deux fois, deux projets"));
        }
        if again.levels != empty.levels {
            failed.push(format!("v{version} : annulé deux fois, deux projets"));
        }
    }
    assert!(seen > 0 && failed.is_empty(), "{seen} témoins, {failed:#?}");
}
