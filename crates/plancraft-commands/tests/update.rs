//! S25.8 : `update.check` et `update.install` sur un service de mise à jour simulé.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use plancraft_commands::update::{self, Installed, Updater};
use plancraft_commands::{interface_only, registry, CommandError, Env, IoError, Workspace};
use serde_json::{json, Value};

#[derive(Default)]
struct TestEnv(Mutex<BTreeMap<String, Vec<u8>>>);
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
        let data = self.0.lock().unwrap();
        data.get(key).cloned().ok_or(IoError {
            code: "file_not_found",
            path: key.into(),
            detail: String::new(),
        })
    }
}

/// Service simulé : note ce qu'on lui demande.
#[derive(Default)]
struct Service {
    published: Option<&'static str>,
    error: Option<&'static str>,
    calls: Mutex<Vec<String>>,
}
impl Updater for Service {
    fn check(&self) -> Result<Option<String>, CommandError> {
        self.calls.lock().unwrap().push("check".into());
        Ok(self.published.map(str::to_owned))
    }
    fn install(
        &self,
        version: &str,
        ready: &dyn Fn() -> Result<(), CommandError>,
    ) -> Result<Installed, CommandError> {
        self.calls
            .lock()
            .unwrap()
            .push(format!("install {version}"));
        if let Some(code) = self.error {
            return Err(CommandError::new(code));
        }
        ready()?;
        Ok(Installed {
            restart_required: true,
        })
    }
}

fn workspace(service: Service) -> (Workspace, Arc<Service>) {
    let service = Arc::new(service);
    let mut ws = Workspace::new(Arc::new(TestEnv::default()));
    ws.set_updater(Some(service.clone()));
    (ws, service)
}

fn run(ws: &mut Workspace, name: &str, input: Value) -> Result<Value, CommandError> {
    registry().execute(name, input, ws).map(|o| o.output)
}

fn calls(s: &Service) -> Vec<String> {
    s.calls.lock().unwrap().clone()
}

#[test]
fn req04_version_et_notes() {
    let (mut ws, _) = workspace(Service {
        published: Some("0.2.0"),
        ..Default::default()
    });
    let out = run(&mut ws, "update.check", json!({})).unwrap();
    assert_eq!(out["available"], true);
    assert_eq!(out["version"], "0.2.0");
    assert_eq!(out["notes_url"], update::notes_url("0.2.0"));
    let (mut ws, _) = workspace(Service::default());
    let out = run(&mut ws, "update.check", json!({})).unwrap();
    assert_eq!(out, json!({ "available": false }));
}

#[test]
fn req02_preference_inactive_aucun_appel() {
    let (mut ws, service) = workspace(Service {
        published: Some("0.2.0"),
        ..Default::default()
    });
    let off = json!({ "values": { "updates.check": false } });
    run(&mut ws, "prefs.set", off).unwrap();
    for (name, input) in [
        ("update.check", json!({})),
        ("update.install", json!({ "version": "0.2.0" })),
    ] {
        let e = run(&mut ws, name, input).unwrap_err();
        assert_eq!(e.code, "not_applicable");
        assert!(
            e.message("fr").contains("Préférences"),
            "{}",
            e.message("fr")
        );
    }
    assert!(calls(&service).is_empty());
}

#[test]
fn req03_en_tete_sans_identifiant() {
    let expected = format!(
        "PlanCraft/{} ({}; {})",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    assert_eq!(update::user_agent(), expected);
}

#[test]
fn req05_signature_refusee() {
    let (mut ws, _) = workspace(Service {
        error: Some("update_signature_invalid"),
        ..Default::default()
    });
    let e = run(&mut ws, "update.install", json!({ "version": "0.2.0" })).unwrap_err();
    assert_eq!(e.code, "update_signature_invalid");
    assert!(e.message("fr").contains("Rien n'a été installé"));
}

#[test]
fn req07_projet_non_enregistre() {
    let (mut ws, service) = workspace(Service::default());
    let doc = run(&mut ws, "project.new", json!({ "name": "Maison" })).unwrap()["doc"].clone();
    let change = json!({ "doc": doc, "client": { "name": "Essai" } });
    run(&mut ws, "project.set_info", change).unwrap();
    let install = json!({ "version": "0.2.0" });
    let e = run(&mut ws, "update.install", install.clone()).unwrap_err();
    assert_eq!(e.code, "unsaved_changes");
    assert!(e.message("fr").contains("Maison"));
    assert!(calls(&service).is_empty(), "rien n'est téléchargé");
    run(&mut ws, "project.close", json!({ "doc": doc })).unwrap();
    let out = run(&mut ws, "update.install", install).unwrap();
    assert_eq!(out, json!({ "installed": true, "restart_required": true }));
}

#[test]
fn req10_sans_service_non_applicable() {
    let mut ws = Workspace::new(Arc::new(TestEnv::default()));
    for (name, input) in [
        ("update.check", json!({})),
        ("update.install", json!({ "version": "0.2.0" })),
    ] {
        let e = run(&mut ws, name, input).unwrap_err();
        assert_eq!(e.code, "not_applicable");
        for lang in ["fr", "en"] {
            assert!(e.message(lang).contains("PlanCraft"));
        }
    }
}

#[test]
fn reservees_a_l_interface_et_a_la_cli() {
    assert!(interface_only("update.check") && interface_only("update.install"));
}

/// Adresse de la CLI et du bureau : la même.
#[test]
fn adresse_du_manifeste_unique() {
    let conf: Value =
        serde_json::from_str(include_str!("../../../apps/desktop/tauri.conf.json")).unwrap();
    let updater = &conf["plugins"]["updater"];
    assert_eq!(updater["endpoints"], json!([update::MANIFEST_URL]));
    assert_eq!(updater["requireSignedVersion"], true);
}
