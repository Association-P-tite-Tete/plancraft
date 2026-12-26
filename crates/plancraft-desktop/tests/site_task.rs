//! S24.15 : tâches longues du panneau Terrain (`ui_task_*`) : recherche et import du cadastre
//! sur des réponses enregistrées (`plancraft-commands/tests/fixtures/cadastre`), progression,
//! annulation, plan de masse en onglet, étude d'ensoleillement.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use plancraft_commands::{Env, IoError, SystemEnv};
use plancraft_desktop::task::TaskState;
use plancraft_desktop::Desktop;
use plancraft_render::gpu::Adapter;
use serde_json::{json, Value};

const PARCEL: &str = "21617000BE0312";
const WAIT_MS: u64 = 60_000;

fn gpu() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// Hôte de test : réponses enregistrées, réseau coupé ou suspendu à la demande.
struct FixtureEnv {
    system: SystemEnv,
    index: BTreeMap<String, String>,
    offline: AtomicBool,
    /// Requête retenue tant que ce drapeau est levé.
    hold: AtomicBool,
    requests: AtomicUsize,
}

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../plancraft-commands/tests/fixtures/cadastre")
}

impl Env for FixtureEnv {
    fn now_millis(&self) -> i64 {
        self.system.now_millis()
    }
    fn random_bytes(&self) -> [u8; 10] {
        self.system.random_bytes()
    }
    fn write_file_atomic(&self, path: &str, bytes: &[u8]) -> Result<(), IoError> {
        self.system.write_file_atomic(path, bytes)
    }
    fn http_get(&self, url: &str) -> Result<Vec<u8>, IoError> {
        self.requests.fetch_add(1, Ordering::SeqCst);
        while self.hold.load(Ordering::SeqCst) {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        if self.offline.load(Ordering::SeqCst) {
            return Err(IoError {
                code: "io_error",
                path: url.to_owned(),
                detail: "réseau coupé (test)".into(),
            });
        }
        let file = self
            .index
            .get(url)
            .unwrap_or_else(|| panic!("réponse non enregistrée : {url}"));
        Ok(std::fs::read(fixtures().join(file)).unwrap())
    }
}

fn app() -> (Desktop, Arc<FixtureEnv>) {
    let index = std::fs::read(fixtures().join("index.json")).unwrap();
    let env = Arc::new(FixtureEnv {
        system: SystemEnv::default(),
        index: serde_json::from_slice(&index).unwrap(),
        offline: AtomicBool::new(false),
        hold: AtomicBool::new(false),
        requests: AtomicUsize::new(0),
    });
    let mut d = Desktop::with_adapter(env.clone(), "fr", Adapter::Software);
    d.resize(800, 600);
    d.new_project("Terrain").unwrap();
    (d, env)
}

fn import(d: &mut Desktop) {
    let input = json!({ "parcel_id": PARCEL, "buildings": true });
    d.task_start("site.parcel.import_cadastre", input).unwrap();
}

fn site(d: &mut Desktop) -> Value {
    d.ui_call("site.get", json!({})).unwrap()
}

/// REQ-01, REQ-02 : recherche puis import en tâche ; la parcelle arrive dans le projet ouvert,
/// s'annule et se rétablit sans nouvelle requête.
#[test]
fn req01_req02_recherche_et_import() {
    let _g = gpu();
    let (mut d, env) = app();
    d.task_start(
        "cadastre.search",
        json!({ "query": "1 Place de la Mairie 21240 Talant" }),
    )
    .unwrap();
    let s = d.task_wait(WAIT_MS);
    assert_eq!(s.state, TaskState::Done, "{s:?}");
    assert_eq!(s.output["parcels"].as_array().unwrap().len(), 5);
    assert!(!s.applied);

    import(&mut d);
    let s = d.task_wait(WAIT_MS);
    assert_eq!(s.state, TaskState::Done, "{s:?}");
    assert!(s.applied);
    let requests = env.requests.load(Ordering::SeqCst);
    let after = site(&mut d);
    assert_eq!(after["parcel"]["source"]["reference"], PARCEL);
    assert_eq!(after["parcel"]["source"]["contenance_m2"], 740.0);

    // La position du soleil vient de la parcelle, et la vue se cadre dessus.
    assert_eq!(after["location"]["timezone"], "Europe/Paris");
    assert!((after["location"]["lat"].as_f64().unwrap() - 47.3357).abs() < 1e-3);
    d.fit().unwrap();
    let ids = json!([after["parcel"]["id"]]);
    let fit = d
        .ui_call("view.fit", json!({ "view_id": "plan", "object_ids": ids }))
        .unwrap();
    assert!(fit["bbox"][2].as_f64().unwrap() - fit["bbox"][0].as_f64().unwrap() > 15_000.0);

    d.ui_call("history.undo", json!({})).unwrap();
    assert!(site(&mut d)["parcel"].is_null());
    assert!(site(&mut d)["location"].is_null());
    d.ui_call("history.redo", json!({})).unwrap();
    assert_eq!(site(&mut d)["parcel"], after["parcel"]);
    assert_eq!(env.requests.load(Ordering::SeqCst), requests);
}

/// REQ-02 : la fenêtre reste libre pendant la requête, l'étape est traduite ; annulée, la tâche
/// s'arrête tout de suite et son résultat tardif est ignoré.
#[test]
fn req02_progression_et_annulation() {
    let _g = gpu();
    let (mut d, env) = app();
    env.hold.store(true, Ordering::SeqCst);
    import(&mut d);
    let start = std::time::Instant::now();
    while d.task_status().message.is_empty() && start.elapsed().as_secs() < 20 {
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let s = d.task_status();
    assert_eq!(s.state, TaskState::Running);
    assert_eq!(s.message, "Lecture du contour de la parcelle…");
    // Une autre commande passe pendant ce temps ; une autre tâche attend.
    d.ui_call("site.set_north", json!({ "angle_deg": 12.0 }))
        .unwrap();
    let e = d
        .task_start("cadastre.search", json!({ "query": PARCEL }))
        .unwrap_err();
    assert_eq!(e.code, "task_running");
    d.task_cancel();
    let s = d.task_status();
    assert_eq!(s.state, TaskState::Cancelled);
    assert_eq!(s.error.unwrap().code, "cancelled");
    env.hold.store(false, Ordering::SeqCst);
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert_eq!(d.task_status().state, TaskState::Cancelled);
    assert!(site(&mut d)["parcel"].is_null());
    // La suivante part normalement et garde le nord réglé entre-temps.
    import(&mut d);
    assert_eq!(d.task_wait(WAIT_MS).state, TaskState::Done);
    assert_eq!(site(&mut d)["north_deg"], 12.0);
}

/// REQ-03 : service muet, erreur du registre et projet intact.
#[test]
fn req03_hors_ligne() {
    let _g = gpu();
    let (mut d, env) = app();
    env.offline.store(true, Ordering::SeqCst);
    import(&mut d);
    let s = d.task_wait(WAIT_MS);
    assert_eq!(s.state, TaskState::Failed);
    assert_eq!(s.error.unwrap().code, "cadastre_unreachable");
    assert!(site(&mut d)["parcel"].is_null());
}

/// Une commande de session n'est pas une tâche : son effet resterait sur la copie.
#[test]
fn commande_de_session_refusee() {
    let _g = gpu();
    let (mut d, _) = app();
    assert!(d.task_start("ui.views.split", json!({})).is_err());
    assert_eq!(d.task_status().state, TaskState::Idle);
}

/// REQ-07 : le plan de masse créé s'ouvre en onglet et se dessine ; supprimé, son onglet part.
#[test]
fn req07_plan_de_masse_en_onglet() {
    let _g = gpu();
    let (mut d, _) = app();
    import(&mut d);
    d.task_wait(WAIT_MS);
    let id = d.ui_call("siteplan.create", json!({})).unwrap()["view_id"].clone();
    let view = json!({ "kind": "site_plan", "id": id });
    d.ui_call("ui.views.open", json!({ "view": view })).unwrap();
    let tabs = d.view_tabs().unwrap();
    assert_eq!(json!(tabs.active.left), id);
    assert_eq!(tabs.tabs[1].title, "Plan de masse");
    let frame = d.frame().unwrap().unwrap();
    let first = &frame.rgba[..4];
    assert!(
        frame.rgba.chunks(4).any(|p| p != first),
        "plan de masse vide"
    );
    d.ui_call("history.undo", json!({})).unwrap();
    assert_eq!(d.view_tabs().unwrap().tabs.len(), 1);
}

/// REQ-11 : étude annulée, aucune image ; sinon une image par pas.
#[test]
fn req11_etude_annulable() {
    let _g = gpu();
    let (mut d, _) = app();
    d.ui_call("site.set_location", json!({ "lat": 47.32, "lon": 5.0 }))
        .unwrap();
    let dir = std::env::temp_dir().join(format!("plancraft-etude-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let study = |from: &str, to: &str, step: u32| {
        json!({ "date": "2026-06-21", "from": from, "to": to, "step_min": step, "dir": dir.to_str(),
                "width_px": 160, "height_px": 90 })
    };
    let count = || std::fs::read_dir(&dir).unwrap().count();
    d.task_start("sun.study", study("06:00", "20:00", 5))
        .unwrap();
    d.task_cancel();
    assert_eq!(d.task_status().state, TaskState::Cancelled);
    d.task_start("sun.study", study("12:00", "13:00", 60))
        .unwrap();
    let s = d.task_wait(WAIT_MS);
    assert_eq!(s.state, TaskState::Done, "{s:?}");
    assert_eq!(s.output["images"].as_array().unwrap().len(), 2);
    assert_eq!(count(), 2, "l'étude annulée a laissé des images");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Deux projets de même nom, sans opération : l'état les distingue par leur document, le panneau
/// Terrain relit alors le terrain au lieu de garder celui du précédent.
#[test]
fn etat_distingue_deux_projets_de_meme_nom() {
    let _g = gpu();
    let (mut d, _env) = app();
    let first = d.status();
    d.new_project("Terrain").unwrap();
    let second = d.status();
    assert_eq!(first.project, second.project);
    assert!(first.doc.is_some());
    assert_ne!(first.doc, second.doc);
}
