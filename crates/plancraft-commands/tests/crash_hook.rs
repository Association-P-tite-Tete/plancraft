//! S25.10/REQ-06, REQ-07 : une vraie panne écrit un rapport local filtré (crochet de panique).

use std::panic::AssertUnwindSafe;
use std::sync::Arc;

use plancraft_commands::recovery::{install_panic_hook, CRASH_DIR};
use plancraft_commands::{registry, testing, SystemEnv, Workspace};
use serde_json::json;

#[test]
fn req06_panique_provoquee_ecrit_un_rapport() {
    let dir = std::env::temp_dir().join(format!("plancraft-s2510-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    install_panic_hook(dir.clone(), "0.0.1-essai", None);
    let mut reg = registry();
    testing::register(&mut reg).unwrap();
    let mut ws = Workspace::new(Arc::new(SystemEnv::with_data_dir(&dir)));
    reg.execute("project.new", json!({"name": "Dupont"}), &mut ws)
        .unwrap();
    let r = std::panic::catch_unwind(AssertUnwindSafe(|| {
        reg.execute(
            "test.panic",
            json!({"message": "projet \"Dupont\" dans /home/x/Dupont.plancraft"}),
            &mut ws,
        )
    }));
    assert!(r.is_err(), "panne attendue");
    let reports: Vec<_> = std::fs::read_dir(dir.join(CRASH_DIR))
        .unwrap()
        .flatten()
        .collect();
    assert_eq!(reports.len(), 1);
    let text = std::fs::read_to_string(reports[0].path()).unwrap();
    assert!(text.contains("version: 0.0.1-essai"), "{text}");
    assert!(text.contains("backtrace:"), "{text}");
    assert!(text.contains("  project.new\n"), "{text}");
    assert!(text.contains("  test.panic\n"), "{text}");
    assert!(!text.contains("Dupont"), "{text}");
    assert!(!text.contains("/home/x"), "{text}");
    // Listé par crash.report.
    let out = reg
        .execute("crash.report", json!({}), &mut ws)
        .unwrap()
        .output;
    assert_eq!(out["reports"][0]["version"], "0.0.1-essai");
    let _ = std::fs::remove_dir_all(&dir);
}
