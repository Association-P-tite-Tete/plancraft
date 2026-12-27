//! S25.3/REQ-08, REQ-09 : aide-mémoire des raccourcis en PDF.

use std::sync::Arc;

use plancraft_commands::{Env, IoError, Workspace};
use plancraft_render::command::registry;
use serde_json::{json, Value};

/// Préférences et fichiers en mémoire.
#[derive(Default, Clone)]
struct TestEnv(Arc<std::sync::Mutex<std::collections::BTreeMap<String, Vec<u8>>>>);

impl TestEnv {
    fn read(&self, key: &str) -> Result<Vec<u8>, IoError> {
        let all = self.0.lock().unwrap();
        all.get(key).cloned().ok_or_else(|| IoError {
            code: "file_not_found",
            path: key.into(),
            detail: String::new(),
        })
    }
}
impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        1_797_500_000_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        [7; 10]
    }
    fn data_write(&self, key: &str, bytes: &[u8]) -> Result<(), IoError> {
        self.0.lock().unwrap().insert(key.into(), bytes.to_vec());
        Ok(())
    }
    fn data_read(&self, key: &str) -> Result<Vec<u8>, IoError> {
        self.read(key)
    }
    fn write_file_atomic(&self, path: &str, bytes: &[u8]) -> Result<(), IoError> {
        if path.starts_with("/absent/") {
            return Err(IoError::unsupported(path));
        }
        self.data_write(path, bytes)
    }
}

/// Texte sélectionnable du PDF, par `pdftotext` ; `None` sans l'outil.
fn text(bytes: &[u8]) -> Option<String> {
    let dir = std::env::temp_dir().join(format!("plancraft-keymap-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("raccourcis.pdf");
    std::fs::write(&file, bytes).unwrap();
    let out = std::process::Command::new("pdftotext")
        .args(["-enc", "UTF-8", "-layout"])
        .arg(&file)
        .arg("-")
        .output()
        .ok()?;
    let _ = std::fs::remove_dir_all(&dir);
    Some(String::from_utf8(out.stdout).unwrap())
}

#[test]
fn req08_pdf_par_metier_avec_les_raccourcis_choisis() {
    let env = TestEnv::default();
    let mut ws = Workspace::new(Arc::new(env.clone()));
    let reg = registry();
    let mut run = |name: &str, input: Value| reg.execute(name, input, &mut ws).map(|o| o.output);
    run(
        "keymap.set",
        json!({ "action": "tool:wall", "shortcut": "CmdOrCtrl+K" }),
    )
    .unwrap();
    let out = run(
        "keymap.cheatsheet",
        json!({ "path": "a.pdf", "language": "fr", "platform": "mac" }),
    )
    .unwrap();
    assert_eq!(out, json!({ "path": "a.pdf", "pages": 1 }));
    run(
        "keymap.cheatsheet",
        json!({ "path": "b.pdf", "language": "en", "platform": "other" }),
    )
    .unwrap();
    let mac = env.read("a.pdf").unwrap();
    assert!(mac.starts_with(b"%PDF"));
    if let Some(t) = text(&mac) {
        for s in ["Structure", "Mur", "Cmd+K", "Cmd+Maj+S", "Suppr"] {
            assert!(t.contains(s), "« {s} » absent :\n{t}");
        }
        // Seul Ctrl+Tab garde Ctrl sur Mac : Cmd+Tab appartient au système.
        assert!(t.contains("Ctrl+Tab"), "{t}");
        let others = t.replace("Ctrl+Tab", "");
        assert!(!t.contains("keymap-") && !others.contains("Ctrl"), "{t}");
        let t = text(&env.read("b.pdf").unwrap()).unwrap();
        assert!(t.contains("Ctrl+K") && t.contains("Ctrl+Shift+S"), "{t}");
        // Barre oblique inversée comprise.
        assert!(t.contains("Ctrl+\\"), "{t}");
    }
    let e = run("keymap.cheatsheet", json!({ "path": "/absent/a.pdf" })).unwrap_err();
    assert_eq!(e.code, "write_failed");
    let e = run(
        "keymap.cheatsheet",
        json!({ "path": "a.pdf", "language": "xx" }),
    )
    .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}
