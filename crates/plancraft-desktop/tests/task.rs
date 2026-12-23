//! S11.10 : lecture longue d'un panneau (aperçu, brochure), hors du fil de l'interface, et
//! réglages d'un panneau gardés par projet.

use std::sync::Arc;
use std::time::{Duration, Instant};

use plancraft_commands::SystemEnv;
use plancraft_desktop::export::{ExportState, ExportStatus};
use plancraft_desktop::Desktop;
use plancraft_render::gpu::Adapter;
use serde_json::{json, Value};

struct Dir(std::path::PathBuf);
impl Dir {
    fn new(name: &str) -> Self {
        let d = std::env::temp_dir().join(format!("plancraft-task-{name}-{}", std::process::id()));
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
    let mut d = Desktop::with_adapter(env, "fr", Adapter::Software);
    d.new_project("Maison").unwrap();
    d
}

fn wait(d: &Desktop) -> ExportStatus {
    let start = Instant::now();
    loop {
        let s = d.task_status();
        if s.state != ExportState::Running || start.elapsed() > Duration::from_secs(120) {
            return s;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn apercu_en_tache_puis_erreur_traduite() {
    let dir = Dir::new("apercu");
    let mut d = app(&dir);
    let ask = |page: u32| json!({ "sections": ["energy"], "energy_target": "B", "page": page });
    d.task_start("dossier.preview", ask(1)).unwrap();
    let s = wait(&d);
    assert_eq!(s.state, ExportState::Done, "{:?}", s.error);
    assert_eq!((s.percent, &s.output["title"]), (100, &json!("L'énergie")));
    assert!(s.output["image"].as_str().unwrap().len() > 1000);

    d.task_start("dossier.preview", ask(9)).unwrap();
    let s = wait(&d);
    assert_eq!(s.state, ExportState::Failed);
    let e = s.error.unwrap();
    assert_eq!(e.code, "page_not_found");
    assert!(!e.message.contains("error-"), "{}", e.message);
}

#[test]
fn annulation_et_une_seule_tache_a_la_fois() {
    let dir = Dir::new("annulation");
    let mut d = app(&dir);
    let doc = d.doc().unwrap().to_owned();
    let level = d.levels().unwrap()["active"].clone();
    d.execute(
        "wall.create",
        json!({ "doc": doc, "level_id": level,
                "points": [[0.0, 0.0], [6000.0, 0.0], [6000.0, 4000.0], [0.0, 4000.0]], "closed": true }),
    )
    .unwrap();
    let path = dir.0.join("b.pdf");
    let args = json!({ "template_id": "visit", "path": path.to_string_lossy(), "quality": "high" });
    d.task_start("dossier.generate", args.clone()).unwrap();
    assert_eq!(
        d.task_start("dossier.generate", args).unwrap_err().code,
        "export_running"
    );
    d.task_cancel();
    assert_eq!(wait(&d).state, ExportState::Cancelled);
    assert!(!path.exists());
}

#[test]
fn seulement_une_lecture_du_registre() {
    let dir = Dir::new("lecture");
    let mut d = app(&dir);
    for name in ["level.create", "absente.du.registre"] {
        assert_eq!(
            d.task_start(name, json!({})).unwrap_err().code,
            "command_not_found"
        );
    }
}

#[test]
fn reglages_d_un_panneau_gardes_par_projet() {
    let dir = Dir::new("memoire");
    let mut d = app(&dir);
    assert_eq!(d.panel_memory("dossier"), Value::Null);
    d.set_panel_memory("dossier", &json!({ "length": "short" }));
    assert_eq!(d.panel_memory("dossier")["length"], "short");
    // Un nom de panneau ne sort pas du dossier des réglages.
    d.set_panel_memory("../x", &json!(1));
    assert_eq!(d.panel_memory("../x"), Value::Null);
    d.new_project("Autre").unwrap();
    assert_eq!(d.panel_memory("dossier"), Value::Null);
}
