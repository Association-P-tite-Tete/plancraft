//! Tests de la story S23.10 : gabarit de pack et pack d'exemple `XX` chargés comme un
//! contributeur le ferait, sans recompiler (`rules.packs.load`).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use plancraft_commands::{registry, Env, IoError, Workspace};
use serde_json::{json, Value};

struct FsEnv;
impl Env for FsEnv {
    fn now_millis(&self) -> i64 {
        1_797_600_000_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        [0; 10]
    }
    fn read_file(&self, path: &str) -> Result<Vec<u8>, IoError> {
        std::fs::read(path).map_err(|e| IoError {
            code: if e.kind() == std::io::ErrorKind::NotFound {
                "file_not_found"
            } else {
                "io_error"
            },
            path: path.to_owned(),
            detail: e.to_string(),
        })
    }
}

fn rules_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/rules")
}

fn run(ws: &mut Workspace, name: &str, input: Value) -> Value {
    registry()
        .execute(name, input, ws)
        .unwrap_or_else(|e| panic!("{name} : {e:?}"))
        .output
}

fn jurisdictions(ws: &mut Workspace) -> Vec<String> {
    run(ws, "rules.packs.list", json!({}))["packs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["jurisdiction"].as_str().unwrap().to_owned())
        .collect()
}

/// REQ-05 et piège connu : le pack `XX` n'est jamais chargé par défaut ; chargé à la main, ses
/// règles et leurs cas passent.
#[test]
fn req05_pack_exemple_xx() {
    let mut ws = Workspace::new(Arc::new(FsEnv));
    assert!(!jurisdictions(&mut ws).iter().any(|j| j == "XX"));
    let path = rules_dir().join("xx");
    let out = run(
        &mut ws,
        "rules.packs.load",
        json!({ "path": path.to_string_lossy() }),
    );
    assert_eq!(out, json!({ "jurisdiction": "XX", "rules": 4 }));
    assert!(jurisdictions(&mut ws).iter().any(|j| j == "XX"));
    let listed = run(&mut ws, "rules.list", json!({ "country": "XX" }));
    assert_eq!(listed["rules"].as_array().unwrap().len(), 4);
}

/// REQ-02 et vérification de la story : le gabarit copié en `data/rules/yy/` (code remplacé) se
/// charge sans erreur et exécute son cas de test.
#[test]
fn req02_gabarit_copie_et_charge() {
    let dir = std::env::temp_dir().join(format!("plancraft-s23-10-{}", std::process::id()));
    let yy = dir.join("yy");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&yy).unwrap();
    for e in std::fs::read_dir(rules_dir().join("_template")).unwrap() {
        let p = e.unwrap().path();
        let text = std::fs::read_to_string(&p)
            .unwrap()
            .replace("\"XY\"", "\"YY\"")
            .replace("xy.", "yy.");
        std::fs::write(yy.join(p.file_name().unwrap()), text).unwrap();
    }
    let mut ws = Workspace::new(Arc::new(FsEnv));
    let out = run(
        &mut ws,
        "rules.packs.load",
        json!({ "path": yy.to_string_lossy() }),
    );
    assert_eq!(out, json!({ "jurisdiction": "YY", "rules": 1 }));
    // Un cas de test faux est refusé au chargement.
    let mut ws = Workspace::new(Arc::new(FsEnv));
    let surface = yy.join("surface.json");
    let text = std::fs::read_to_string(&surface).unwrap();
    std::fs::write(
        &surface,
        text.replace("\"min_height\": 1800\n", "\"min_height\": 1700\n"),
    )
    .unwrap();
    let e = registry()
        .execute(
            "rules.packs.load",
            json!({ "path": yy.to_string_lossy() }),
            &mut ws,
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_pack");
    let _ = std::fs::remove_dir_all(&dir);
}
