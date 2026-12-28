//! S25.8 : bandeau de mise à jour du cœur de l'application, sur un service simulé.

use std::sync::{Arc, Condvar, Mutex};

use plancraft_commands::update::{Installed, Updater};
use plancraft_commands::{CommandError, SystemEnv};
use plancraft_desktop::update::{Notice, NoticeState};
use plancraft_desktop::Desktop;
use plancraft_render::gpu::Adapter;
use serde_json::json;

const WAIT_MS: u64 = 20_000;

/// Service simulé ; `hold` retient la réponse ou le téléchargement en cours.
#[derive(Default)]
struct Service {
    published: Option<&'static str>,
    offline: bool,
    manual: bool,
    /// Comme sous Windows : l'installation arrête l'application, ou échoue (`install_fails`).
    stops: bool,
    install_fails: bool,
    install_panics: bool,
    /// Retient l'installation, une fois `ready` accepté.
    hold_install: Mutex<bool>,
    hold: Mutex<bool>,
    released: Condvar,
    calls: Mutex<Vec<String>>,
}
impl Service {
    fn wait(&self) {
        let mut hold = self.hold.lock().unwrap();
        while *hold {
            hold = self.released.wait(hold).unwrap();
        }
    }
    fn set_hold(&self, on: bool) {
        *self.hold.lock().unwrap() = on;
        self.released.notify_all();
    }
    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}
impl Updater for Service {
    fn check(&self) -> Result<Option<String>, CommandError> {
        self.calls.lock().unwrap().push("check".into());
        self.wait();
        if self.offline {
            return Err(CommandError::new("update_unreachable"));
        }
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
            .push(format!("download {version}"));
        self.wait();
        ready()?;
        self.calls
            .lock()
            .unwrap()
            .push(format!("install {version}"));
        while *self.hold_install.lock().unwrap() {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert!(!self.install_panics, "panique d'essai");
        if self.install_fails {
            return Err(CommandError::new("update_unreachable"));
        }
        Ok(Installed {
            restart_required: true,
        })
    }
    fn can_install(&self) -> bool {
        !self.manual
    }
    fn stops_application(&self) -> bool {
        self.stops
    }
}

fn app(service: Service) -> (Desktop, Arc<Service>, tempdir::Dir) {
    let dir = tempdir::Dir::new();
    let env = Arc::new(SystemEnv::with_data_dir(dir.0.clone()));
    let mut d = Desktop::with_adapter(env, "fr", Adapter::Software);
    let service = Arc::new(service);
    d.set_updater(service.clone());
    (d, service, dir)
}

mod tempdir {
    use std::sync::atomic::{AtomicU32, Ordering};
    pub struct Dir(pub std::path::PathBuf);
    impl Dir {
        pub fn new() -> Self {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let n = NEXT.fetch_add(1, Ordering::SeqCst);
            let name = format!("plancraft-update-{}-{n}", std::process::id());
            let dir = std::env::temp_dir().join(name);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

fn published() -> Service {
    Service {
        published: Some("9.2.0"),
        ..Default::default()
    }
}

fn state(n: &Option<Notice>) -> Option<NoticeState> {
    n.as_ref().map(|n| n.state)
}

#[test]
fn req01_req04_annonce_au_demarrage() {
    let (mut d, service, _dir) = app(published());
    let before = d.generation();
    d.update_check(false);
    let n = d.update_wait(WAIT_MS).expect("bandeau");
    assert_eq!(n.state, NoticeState::Available);
    assert_eq!(n.version.as_deref(), Some("9.2.0"));
    assert!(n.notes_url.unwrap().ends_with("/releases/tag/v9.2.0"));
    assert!(n.can_install);
    assert!(d.update_height() > 0.0);
    assert!(d.generation() > before, "la fenêtre est prévenue");
    // REQ-06 : rien n'est téléchargé sans clic.
    assert_eq!(service.calls(), ["check"]);
    d.update_later();
    assert_eq!(d.update_notice(), None);
    assert_eq!(d.update_height(), 0.0);
}

#[test]
fn req02_preference_inactive() {
    let (mut d, service, _dir) = app(published());
    d.set_pref("updates.check", json!(false)).unwrap();
    d.update_check(false);
    assert_eq!(d.update_wait(WAIT_MS), None);
    // Depuis le menu : la raison est dite, toujours sans requête.
    d.update_check(true);
    let n = d.update_wait(WAIT_MS).unwrap();
    assert_eq!(n.state, NoticeState::Failed);
    assert!(n.error.unwrap().contains("Préférences"));
    assert!(service.calls().is_empty());
}

#[test]
fn req09_hors_ligne_sans_message_au_demarrage() {
    let (mut d, _, _dir) = app(Service {
        offline: true,
        ..Default::default()
    });
    d.update_check(false);
    assert_eq!(d.update_wait(WAIT_MS), None);
    d.update_check(true);
    assert_eq!(state(&d.update_wait(WAIT_MS)), Some(NoticeState::Failed));
}

/// Serveur lent : l'application répond pendant la recherche, et le menu montre sa réponse.
#[test]
fn req09_application_utilisable_pendant_la_recherche() {
    let (mut d, service, _dir) = app(Service::default());
    service.set_hold(true);
    d.update_check(false);
    d.new_project("Maison").unwrap();
    assert_eq!(d.update_notice(), None);
    d.update_check(true);
    assert_eq!(state(&d.update_notice()), Some(NoticeState::Checking));
    service.set_hold(false);
    assert_eq!(state(&d.update_wait(WAIT_MS)), Some(NoticeState::UpToDate));
    assert_eq!(service.calls(), ["check"], "une seule requête");
}

#[test]
fn req06_installation_au_clic() {
    let (mut d, service, _dir) = app(published());
    d.update_install().unwrap();
    assert!(service.calls().is_empty(), "aucune version annoncée");
    d.update_check(false);
    d.update_wait(WAIT_MS);
    d.update_install().unwrap();
    let n = d.update_wait(WAIT_MS).unwrap();
    assert_eq!(n.state, NoticeState::Restart);
    assert_eq!(
        service.calls(),
        ["check", "download 9.2.0", "install 9.2.0"]
    );
    // Déjà installée : une nouvelle recherche ne la repropose pas.
    d.update_check(true);
    assert_eq!(state(&d.update_wait(WAIT_MS)), Some(NoticeState::Restart));
}

#[test]
fn req07_modifie_avant_ou_pendant_le_telechargement() {
    let (mut d, service, dir) = app(published());
    d.update_check(false);
    d.update_wait(WAIT_MS);
    let doc = d.new_project("Maison").unwrap();
    let path = dir.0.join("maison.plancraft");
    d.save(Some(&path.to_string_lossy())).unwrap();
    let change = |d: &mut Desktop, name: &str| {
        let input = json!({ "doc": doc, "client": { "name": name } });
        d.execute("project.set_info", input).unwrap();
    };
    change(&mut d, "Avant");
    d.update_install().unwrap();
    let n = d.update_wait(WAIT_MS).unwrap();
    assert_eq!(n.state, NoticeState::Available, "proposée de nouveau");
    assert!(n.error.unwrap().contains("Maison"));
    assert_eq!(service.calls(), ["check"]);
    // Enregistré, puis modifié pendant le téléchargement : rien n'est remplacé.
    d.save(None).unwrap();
    service.set_hold(true);
    d.update_install().unwrap();
    while service.calls().len() < 2 {
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    change(&mut d, "Pendant");
    // Plus tard, pendant l'installation : le bandeau reste.
    d.update_later();
    assert_eq!(state(&d.update_notice()), Some(NoticeState::Installing));
    service.set_hold(false);
    let n = d.update_wait(WAIT_MS).unwrap();
    assert!(n.error.unwrap().contains("Maison"));
    assert_eq!(service.calls(), ["check", "download 9.2.0"]);
}

fn wait_calls(service: &Service, n: usize) {
    let start = std::time::Instant::now();
    while service.calls().len() < n {
        assert!(start.elapsed().as_millis() < u128::from(WAIT_MS));
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

/// Seul le bandeau lance une recherche ou une installation : un panneau n'y arrive pas.
#[test]
fn commandes_refusees_aux_panneaux() {
    let (mut d, service, dir) = app(published());
    d.update_check(false);
    d.update_wait(WAIT_MS);
    for (name, input) in [
        ("update.install", json!({ "version": "9.2.0" })),
        ("update.check", json!({})),
    ] {
        let e = d.ui_call(name, input.clone()).unwrap_err();
        assert_eq!(e.code, "command_not_found");
        assert_eq!(
            d.execute(name, input).unwrap_err().code,
            "command_not_found"
        );
    }
    assert_eq!(service.calls(), ["check"]);
    // REQ-10 : sans service, comme dans le navigateur.
    let env = Arc::new(SystemEnv::with_data_dir(dir.0.join("sans")));
    let mut d = Desktop::with_adapter(env, "fr", Adapter::Software);
    let e = d.ui_call("update.check", json!({})).unwrap_err();
    assert_eq!(e.code, "not_applicable");
}

/// Windows : une modification demandée pendant l'installation attend sa fin. Si l'installateur ne
/// démarre pas, elle se fait et l'application continue.
#[test]
fn req07_modification_retenue_pendant_l_installation() {
    let (mut d, service, _dir) = app(Service {
        stops: true,
        install_fails: true,
        hold_install: Mutex::new(true),
        ..published()
    });
    d.update_check(false);
    d.update_wait(WAIT_MS);
    d.update_install().unwrap();
    wait_calls(&service, 3);
    assert!(d.update_writing());
    let edit = std::thread::spawn(move || {
        d.new_project("Maison").unwrap();
        d
    });
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert!(!edit.is_finished(), "la modification attend");
    *service.hold_install.lock().unwrap() = false;
    let d = edit.join().unwrap();
    assert_eq!(state(&d.update_wait(WAIT_MS)), Some(NoticeState::Available));
    assert!(!d.update_writing());
}

/// Fermer l'application attend la fin du remplacement, et n'en laisse pas commencer un autre.
#[test]
fn fermeture_pendant_l_installation() {
    let (mut d, service, _dir) = app(Service {
        hold_install: Mutex::new(true),
        ..published()
    });
    d.update_check(false);
    d.update_wait(WAIT_MS);
    d.update_install().unwrap();
    wait_calls(&service, 3);
    let end = std::thread::spawn(move || {
        d.end_session();
        d
    });
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert!(!end.is_finished(), "la fermeture attend");
    *service.hold_install.lock().unwrap() = false;
    end.join().unwrap();

    let (mut d, service, _dir) = app(published());
    d.update_check(false);
    d.update_wait(WAIT_MS);
    service.set_hold(true);
    d.update_install().unwrap();
    wait_calls(&service, 2);
    d.end_session();
    service.set_hold(false);
    d.update_wait(WAIT_MS);
    assert_eq!(service.calls(), ["check", "download 9.2.0"]);
}

/// Une panique pendant l'installation est un refus : l'application continue et se ferme.
#[test]
fn panique_pendant_l_installation() {
    let (mut d, _, _dir) = app(Service {
        stops: true,
        install_panics: true,
        ..published()
    });
    d.update_check(false);
    d.update_wait(WAIT_MS);
    d.update_install().unwrap();
    let n = d.update_wait(WAIT_MS).unwrap();
    assert_eq!(n.state, NoticeState::Available);
    assert!(n.error.is_some());
    assert!(!d.update_writing());
    d.new_project("Maison").unwrap();
    let start = std::time::Instant::now();
    d.end_session();
    assert!(start.elapsed().as_secs() < 10, "rien à attendre");
}

/// L'installateur n'a pas démarré : un arrêt brutal est de nouveau reconnu au démarrage suivant.
#[test]
fn session_reprise_apres_un_echec() {
    let (mut d, _, dir) = app(published());
    let start = || {
        let env = Arc::new(SystemEnv::with_data_dir(dir.0.clone()));
        Desktop::with_adapter(env, "fr", Adapter::Software).begin_session()
    };
    assert!(!d.begin_session());
    let mark = d.session_mark();
    mark.lift();
    mark.put_back();
    assert!(start(), "arrêt brutal reconnu");
    mark.lift();
    assert!(!start(), "arrêt voulu");
}

/// Un export serait coupé par l'arrêt de l'application : l'installation attend.
#[test]
fn installation_refusee_pendant_un_export() {
    let (mut d, service, dir) = app(published());
    d.update_check(false);
    d.update_wait(WAIT_MS);
    d.new_project("Maison").unwrap();
    d.save(Some(&dir.0.join("m.plancraft").to_string_lossy()))
        .unwrap();
    let request = serde_json::from_value(json!({
        "format": "dxf",
        "path": dir.0.join("sortie.dxf").to_string_lossy(),
    }))
    .unwrap();
    d.export_detach(&request).unwrap();
    let e = d.update_install().unwrap_err();
    assert_eq!(e.code, "not_applicable");
    assert!(e.message.contains("export"), "{}", e.message);
    assert_eq!(service.calls(), ["check"]);
    d.export_cancel();
    d.update_install().unwrap();
    assert_eq!(state(&d.update_wait(WAIT_MS)), Some(NoticeState::Restart));
}

/// Paquet DEB : la version est annoncée, seules ses notes sont proposées.
#[test]
fn installation_a_la_main() {
    let (mut d, service, _dir) = app(Service {
        manual: true,
        ..published()
    });
    d.update_check(false);
    assert!(!d.update_wait(WAIT_MS).unwrap().can_install);
    d.update_install().unwrap();
    d.update_wait(WAIT_MS);
    assert_eq!(service.calls(), ["check"]);
}

/// Sans service de mise à jour (navigateur), la préférence n'est pas montrée.
#[test]
fn preference_montree_au_bureau_seulement() {
    let has = |d: &mut Desktop| {
        let form = d.prefs().unwrap();
        let groups = form["groups"].as_array().unwrap().clone();
        groups.iter().any(|g| g["id"] == "updates")
    };
    let (mut d, _, dir) = app(Service::default());
    assert!(has(&mut d));
    let env = Arc::new(SystemEnv::with_data_dir(dir.0.clone()));
    assert!(!has(&mut Desktop::with_adapter(
        env,
        "fr",
        Adapter::Software
    )));
}
