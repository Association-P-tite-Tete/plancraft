//! S25.8 : mises à jour signées, avec un serveur de mise à jour simulé (aucune requête réelle).

use std::sync::{Arc, Mutex};
use std::time::Duration;

use plancraft_commands::update::Updater;
use plancraft_commands::{CommandError, SystemEnv};
use plancraft_desktop::update::{
    is_newer, platform_key, user_agent, verify, Installer, ManifestUpdater, Transport,
    TransportError, ENDPOINT,
};
use plancraft_desktop::Desktop;
use plancraft_render::gpu::Adapter;
use serde_json::{json, Value};

const FIX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/update/");

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!("{FIX}{name}")).unwrap()
}
fn package() -> Vec<u8> {
    std::fs::read(format!("{FIX}package.bin")).unwrap()
}

/// Requête reçue par le serveur simulé : adresse, en-têtes, délai.
type Request = (String, Vec<(String, String)>, Duration);

/// Serveur simulé : manifeste et paquet ; journal des requêtes.
#[derive(Clone)]
struct Server {
    manifest: Option<Value>,
    package_sig: String,
    log: Arc<Mutex<Vec<Request>>>,
}

impl Server {
    fn announcing(version: &str, sig: &str) -> Self {
        let here = platform_key(std::env::consts::OS, std::env::consts::ARCH);
        Self {
            manifest: Some(json!({
                "version": version,
                "notes": "Notes",
                "pub_date": "2026-12-19T00:00:00Z",
                "platforms": { here: {
                    "url": "https://example.invalid/PlanCraft.tar.gz",
                    "signature": fixture(sig),
                } },
            })),
            package_sig: sig.into(),
            log: Arc::default(),
        }
    }
    fn mute() -> Self {
        Self {
            manifest: None,
            package_sig: String::new(),
            log: Arc::default(),
        }
    }
    fn requests(&self) -> Vec<Request> {
        self.log.lock().unwrap().clone()
    }
}

impl Transport for Server {
    fn get(
        &self,
        url: &str,
        headers: &[(&str, String)],
        timeout: Duration,
    ) -> Result<Vec<u8>, TransportError> {
        self.log.lock().unwrap().push((
            url.to_owned(),
            headers
                .iter()
                .map(|(k, v)| (k.to_string(), v.clone()))
                .collect(),
            timeout,
        ));
        let Some(m) = &self.manifest else {
            // REQ-09 : serveur muet, la requête expire au bout du délai.
            return Err(TransportError::Timeout);
        };
        if url == ENDPOINT {
            Ok(serde_json::to_vec(m).unwrap())
        } else {
            let _ = &self.package_sig;
            Ok(package())
        }
    }
}

#[derive(Clone, Default)]
struct Recorder(Arc<Mutex<Vec<Vec<u8>>>>);
impl Installer for Recorder {
    fn install(&self, package: &[u8]) -> Result<bool, CommandError> {
        self.0.lock().unwrap().push(package.to_vec());
        Ok(true)
    }
}

fn updater(server: &Server, installed: &Recorder) -> Arc<dyn Updater> {
    Arc::new(ManifestUpdater::new(
        server.clone(),
        installed.clone(),
        &fixture("test.pub.b64"),
        "0.1.0",
    ))
}

struct Dir(std::path::PathBuf);
impl Dir {
    fn new(name: &str) -> Self {
        let d =
            std::env::temp_dir().join(format!("plancraft-update-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Self(d)
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn app(dir: &Dir) -> Desktop {
    let env = Arc::new(SystemEnv::with_data_dir(dir.0.join("donnees")));
    Desktop::with_adapter(env, "fr", Adapter::Software)
}

#[test]
fn versions_comparees() {
    assert!(is_newer("0.2.0", "0.1.0"));
    assert!(is_newer("0.10.0", "0.9.9"));
    assert!(is_newer("0.2.0", "0.2.0-rc.1"));
    assert!(is_newer("0.2.0-rc.2", "0.2.0-rc.1"));
    assert!(!is_newer("0.1.0", "0.1.0"));
    assert!(!is_newer("0.1.0", "0.2.0"));
    assert!(!is_newer("n'importe", "0.1.0"));
}

#[test]
fn req05_signature_verifiee() {
    let key = fixture("test.pub.b64");
    verify(&package(), &fixture("package.sig.b64"), &key).unwrap();
    let e = verify(&package(), &fixture("package.other.sig.b64"), &key).unwrap_err();
    assert_eq!(e.code, "update_signature_invalid");
    let mut altered = package();
    altered[0] ^= 1;
    let e = verify(&altered, &fixture("package.sig.b64"), &key).unwrap_err();
    assert_eq!(e.code, "update_signature_invalid");
}

#[test]
fn req01_req03_req04_une_requete_anonyme_au_demarrage_et_bandeau() {
    let dir = Dir::new("req01");
    let server = Server::announcing("0.2.0", "package.sig.b64");
    let mut d = app(&dir);
    d.set_updater(updater(&server, &Recorder::default()));
    let found = d.startup_update_check().expect("version annoncée");
    assert_eq!(found.version, "0.2.0");
    assert!(found.notes_url.ends_with("/releases/tag/v0.2.0"));
    assert_eq!(d.status().update, Some(found));
    let req = server.requests();
    assert_eq!(req.len(), 1, "une seule requête");
    let (url, headers, timeout) = &req[0];
    // REQ-03 : adresse fixe sans paramètre, un seul en-tête : version, système, architecture.
    assert_eq!(url, ENDPOINT);
    assert!(!url.contains('?'));
    assert_eq!(
        headers,
        &vec![(
            "User-Agent".to_owned(),
            user_agent("0.1.0", std::env::consts::OS, std::env::consts::ARCH)
        )]
    );
    // REQ-09 : délai de 10 s.
    assert_eq!(*timeout, Duration::from_secs(10));
}

#[test]
fn req02_preference_inactive_aucune_requete() {
    let dir = Dir::new("req02");
    let server = Server::announcing("0.2.0", "package.sig.b64");
    let mut d = app(&dir);
    d.set_updater(updater(&server, &Recorder::default()));
    d.set_pref("updates.check", json!(false)).unwrap();
    assert_eq!(d.startup_update_check(), None);
    assert!(server.requests().is_empty());
    // Préférence active par défaut, décrite dans le schéma.
    assert_eq!(
        plancraft_commands::prefs::default_value("updates.check"),
        json!(true)
    );
}

#[test]
fn req06_aucun_telechargement_sans_clic_puis_installation() {
    let dir = Dir::new("req06");
    let server = Server::announcing("0.2.0", "package.sig.b64");
    let installed = Recorder::default();
    let mut d = app(&dir);
    d.set_updater(updater(&server, &installed));
    d.startup_update_check().unwrap();
    // Annonce seule : le paquet n'est pas demandé.
    assert!(server.requests().iter().all(|(u, _, _)| u == ENDPOINT));
    assert!(installed.0.lock().unwrap().is_empty());
    // Clic sur Installer.
    let out = d.install_update().unwrap();
    assert_eq!(out, json!({ "installed": true, "restart_required": true }));
    assert_eq!(installed.0.lock().unwrap().as_slice(), &[package()]);
    assert_eq!(d.status().update, None);
}

#[test]
fn req05_paquet_d_une_autre_cle_refuse() {
    let dir = Dir::new("req05");
    let server = Server::announcing("0.2.0", "package.other.sig.b64");
    let installed = Recorder::default();
    let mut d = app(&dir);
    d.set_updater(updater(&server, &installed));
    d.check_updates().unwrap();
    let e = d.install_update().unwrap_err();
    assert_eq!(e.code, "update_signature_invalid");
    assert!(installed.0.lock().unwrap().is_empty(), "rien d'installé");
}

#[test]
fn req07_projet_modifie_refuse() {
    let dir = Dir::new("req07");
    let server = Server::announcing("0.2.0", "package.sig.b64");
    let installed = Recorder::default();
    let mut d = app(&dir);
    d.set_updater(updater(&server, &installed));
    d.new_project("Maison").unwrap();
    let level = d.levels().unwrap()["active"].clone();
    d.execute(
        "wall.create",
        json!({ "doc": d.doc().unwrap(), "level_id": level,
                "points": [[0, 0], [4000, 0]], "thickness": 200 }),
    )
    .unwrap();
    assert!(d.modified());
    let e = d
        .execute("update.install", json!({ "version": "0.2.0" }))
        .unwrap_err();
    assert_eq!(e.code, "unsaved_changes");
    assert!(installed.0.lock().unwrap().is_empty());
    assert!(server.requests().is_empty());
}

#[test]
fn req09_serveur_muet_abandon_sans_message() {
    let dir = Dir::new("req09");
    let server = Server::mute();
    let mut d = app(&dir);
    d.set_updater(updater(&server, &Recorder::default()));
    assert_eq!(d.startup_update_check(), None);
    assert_eq!(server.requests().len(), 1);
    // Menu Aide : l'erreur est rendue, l'application reste utilisable.
    let e = d.check_updates().unwrap_err();
    assert_eq!(e.code, "update_unreachable");
    d.new_project("Après").unwrap();
}

#[test]
fn pas_de_version_plus_recente() {
    let dir = Dir::new("a-jour");
    let server = Server::announcing("0.1.0", "package.sig.b64");
    let mut d = app(&dir);
    d.set_updater(updater(&server, &Recorder::default()));
    assert_eq!(d.check_updates().unwrap(), json!({ "available": false }));
    assert_eq!(d.status().update, None);
}

#[test]
fn req10_sans_hote_de_mise_a_jour_non_applicable() {
    let dir = Dir::new("req10");
    let mut d = app(&dir);
    let e = d.execute("update.check", json!({})).unwrap_err();
    assert_eq!(e.code, "not_applicable");
    assert_eq!(d.startup_update_check(), None);
}
