//! S02.6 : progression et annulation coopérative des commandes longues, côté registre.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use plancraft_commands::{registry, testing, Env, Progress, Registry, Workspace};
use serde_json::json;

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
}

/// Note les progressions ; demande l'arrêt à partir de `cancel_at` pour cent.
struct Recorder {
    seen: Mutex<Vec<u8>>,
    cancel_at: Option<u8>,
    cancelled: AtomicBool,
}

impl Progress for Recorder {
    fn report(&self, percent: u8, message_key: &str) {
        assert_eq!(message_key, testing::PROGRESS_KEY);
        self.seen.lock().unwrap().push(percent);
        if self.cancel_at.is_some_and(|c| percent >= c) {
            self.cancelled.store(true, Ordering::SeqCst);
        }
    }
    fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
}

fn setup() -> (Registry<Workspace>, Workspace, String) {
    let mut reg = registry();
    testing::register(&mut reg).unwrap();
    let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
    let doc = reg
        .execute("project.new", json!({"name": "Maison"}), &mut ws)
        .unwrap()
        .output["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    (reg, ws, doc)
}

fn recorder(cancel_at: Option<u8>) -> Arc<Recorder> {
    Arc::new(Recorder {
        seen: Mutex::new(Vec::new()),
        cancel_at,
        cancelled: AtomicBool::new(false),
    })
}

#[test]
fn s02_6_req02_marquage_long_running() {
    let (reg, mut ws, _) = setup();
    assert!(reg.is_long_running("test.long_task"));
    assert!(!reg.is_long_running("project.new"));
    assert!(!reg.is_long_running("inconnue.commande"));
    let d = reg
        .execute(
            "command.describe",
            json!({"name": "test.long_task"}),
            &mut ws,
        )
        .unwrap()
        .output;
    assert_eq!(d["long_running"], true);
    // Commandes publiées longues : la demande à l'assistant intégré (S14.13), les exports (S12.2), l'import de fond de plan (S12.1),
    // l'import DXF et la conversion DWG (S12.4), l'import d'objets 3D (S12.5), l'import IFC
    // (S12.3), l'import .sh3d (S12.6), l'import de la parcelle depuis le cadastre en ligne (S20.2),
    // l'ouverture de tout fichier (S25.9), la validation IDS (S12.12) ; rendu HD et autres imports
    // viendront ensuite.
    let published = registry();
    let long: Vec<&str> = published
        .names()
        .into_iter()
        .filter(|n| published.is_long_running(n))
        .collect();
    assert_eq!(
        long,
        [
            "assistant.ask",
            "assistant.test",
            "export.ifc",
            "file.open_any",
            "ifc.validate",
            "import.dxf",
            "import.ifc",
            "import.model",
            "import.sh3d",
            "io.dwg.convert",
            "site.parcel.import_cadastre",
            "underlay.import"
        ]
    );
}

#[test]
fn s02_6_req04_progression_publiee() {
    let (reg, mut ws, _) = setup();
    let r = recorder(None);
    ws.set_progress(Some(r.clone()));
    reg.execute(
        "test.long_task",
        json!({"duration_ms": 0, "steps": 4}),
        &mut ws,
    )
    .unwrap();
    assert_eq!(*r.seen.lock().unwrap(), vec![0, 25, 50, 75, 100]);
}

#[test]
fn s02_6_req06_req09_annulation_laisse_le_projet_intact() {
    let (reg, mut ws, doc) = setup();
    let before = reg
        .execute("project.describe", json!({"doc": doc}), &mut ws)
        .unwrap()
        .output;
    let r = recorder(Some(50));
    ws.set_progress(Some(r.clone()));
    let e = reg
        .execute(
            "test.long_task",
            json!({"doc": doc, "rename": "Importé", "duration_ms": 0, "steps": 4}),
            &mut ws,
        )
        .unwrap_err();
    assert_eq!(e.code, "cancelled");
    // Arrêt à l'étape qui suit la demande : 75 % et 100 % jamais atteints.
    assert_eq!(*r.seen.lock().unwrap(), vec![0, 25, 50]);
    ws.set_progress(None);
    let after = reg
        .execute("project.describe", json!({"doc": doc}), &mut ws)
        .unwrap()
        .output;
    assert_eq!(before, after);
}

#[test]
fn s02_6_sans_recepteur_la_commande_aboutit() {
    let (reg, mut ws, doc) = setup();
    let out = reg
        .execute(
            "test.long_task",
            json!({"doc": doc, "rename": "Importé", "duration_ms": 0, "steps": 2}),
            &mut ws,
        )
        .unwrap();
    assert_eq!(out.output["steps_done"], 2);
    assert_eq!(ws.docs[&doc].project.name, "Importé");
    // L'inverse rend le nom d'avant.
    reg.undo(&out.inverse.unwrap(), &mut ws).unwrap();
    assert_eq!(ws.docs[&doc].project.name, "Maison");
}
