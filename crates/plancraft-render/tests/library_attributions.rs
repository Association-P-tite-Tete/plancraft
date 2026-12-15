//! S14.4/REQ-11 : un objet sous licence CC-BY utilisé dans le projet figure dans la page
//! d'attributions de l'export PDF.
//!
//! Le catalogue publié n'a que des objets du projet (MIT OR Apache-2.0) : l'objet de test sous
//! CC-BY n'entre au catalogue qu'avec `PLANCRAFT_TEST_COMMANDS`, posée au début de ce binaire de
//! test, avant toute lecture du catalogue.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use hayro_syntax::Pdf;
use plancraft_commands::{library, Env, IoError, Workspace};
use plancraft_render::command::registry;
use serde_json::{json, Value};

struct TestEnv {
    ids: AtomicU64,
    files: std::sync::Mutex<std::collections::BTreeMap<String, Vec<u8>>>,
}
impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        1_797_156_000_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        let mut b = [0u8; 10];
        b[2..].copy_from_slice(&self.ids.fetch_add(1, Ordering::SeqCst).to_be_bytes());
        b
    }
    fn write_file_atomic(&self, path: &str, bytes: &[u8]) -> Result<(), IoError> {
        self.files
            .lock()
            .unwrap()
            .insert(path.to_owned(), bytes.to_vec());
        Ok(())
    }
}

#[test]
fn req11_page_d_attributions() {
    std::env::set_var(plancraft_commands::testing::TEST_COMMANDS_ENV, "1");
    let reg = registry();
    let env = Arc::new(TestEnv {
        ids: AtomicU64::new(1),
        files: Default::default(),
    });
    let mut ws = Workspace::new(env.clone());
    let mut run = |name: &str, mut input: Value, ws: &mut Workspace, doc: &str| {
        if !doc.is_empty() {
            input["doc"] = json!(doc);
        }
        reg.execute(name, input, ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output
    };
    let doc = run("project.new", json!({"name": "Séjour"}), &mut ws, "")["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let level = ws.docs[&doc].project.levels[0].id.to_string();
    run(
        "sheet.create",
        json!({"name": "Plan", "format": "A4", "orientation": "landscape"}),
        &mut ws,
        &doc,
    );
    let export =
        |ws: &mut Workspace, run: &mut dyn FnMut(&str, Value, &mut Workspace, &str) -> Value| {
            let out = run("export.pdf", json!({"path": "/sortie/plan.pdf"}), ws, &doc);
            let bytes = env.files.lock().unwrap()["/sortie/plan.pdf"].clone();
            (out, bytes)
        };
    // Objets du projet seulement : pas de page d'attributions.
    run(
        "library.place",
        json!({"level_id": level, "item_id": "sofa-3", "point": [0, 0]}),
        &mut ws,
        &doc,
    );
    let (out, bytes) = export(&mut ws, &mut run);
    assert_eq!(out["pages"], 1);
    assert_eq!(Pdf::new(bytes).unwrap().pages().len(), 1);
    // Objet sous CC-BY : une page de plus, qui le cite.
    run(
        "library.place",
        json!({"level_id": level, "item_id": "test-cc-by-cube", "point": [2000, 0]}),
        &mut ws,
        &doc,
    );
    let credits = library::attributions(&ws.docs[&doc].project, "fr");
    assert_eq!(credits.len(), 1);
    assert_eq!(credits[0].author, "Fixture de test");
    assert_eq!(credits[0].name, "test-cc-by-cube");
    for line in plancraft_render::pdf::attribution_lines(&credits[0]) {
        assert!(plancraft_render::text::drawable(&line), "{line}");
    }
    let (out, bytes) = export(&mut ws, &mut run);
    assert_eq!(out["pages"], 2);
    assert_eq!(Pdf::new(bytes.clone()).unwrap().pages().len(), 2);
    // Texte extrait de la dernière page, quand poppler est installé (job CI `pdf`).
    let path = std::env::temp_dir().join("plancraft-s14-4-attributions.pdf");
    std::fs::write(&path, &bytes).unwrap();
    if let Ok(o) = std::process::Command::new("pdftotext")
        .args(["-f", "2", "-l", "2"])
        .arg(&path)
        .arg("-")
        .output()
    {
        let text = String::from_utf8_lossy(&o.stdout);
        for want in [
            "Attributions",
            "Fixture de test",
            "CC-BY-4.0",
            "https://example.org/plancraft-fixture",
        ] {
            assert!(text.contains(want), "{want} absent de : {text}");
        }
    }
}
