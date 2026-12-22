//! S25.4/REQ-02 : la touche F1 ouvre le panneau Aide sur la page de l'outil actif, sinon du
//! panneau qui a le focus, sinon sur le sommaire, comme le fait la coquille.

use std::sync::{Arc, Mutex, MutexGuard};

use plancraft_commands::SystemEnv;
use plancraft_desktop::help::HELP_PANEL;
use plancraft_desktop::Desktop;
use plancraft_render::gpu::Adapter;
use serde_json::json;

fn gpu() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

struct Dir(std::path::PathBuf);
impl Dir {
    fn new(name: &str) -> Self {
        let d = std::env::temp_dir().join(format!("plancraft-aide-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Self(d)
    }
    fn app(&self) -> Desktop {
        let env = Arc::new(SystemEnv::with_data_dir(self.0.join("donnees")));
        let mut d = Desktop::with_adapter(env, "fr", Adapter::Software);
        d.resize(800, 600);
        d
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn req02_f1_ouvre_l_aide_du_contexte() {
    let _g = gpu();
    let dir = Dir::new("f1");
    let mut d = dir.app();
    d.new_project("Aide").unwrap();

    // Rien d'actif : sommaire ; le panneau Aide, fermé par défaut, est ouvert et actif.
    let r = d.help(None).unwrap();
    assert_eq!(r.help_id.as_deref(), Some("guide.index"));
    assert_eq!(r.seq, 1);
    let layout = d.layout().unwrap();
    assert!(
        layout["slots"]["right"]
            .as_array()
            .unwrap()
            .contains(&json!(HELP_PANEL)),
        "{layout}"
    );
    assert_eq!(layout["active"]["right"], HELP_PANEL);

    // Panneau qui a le focus.
    let r = d.help(Some("sheets")).unwrap();
    assert_eq!(r.help_id.as_deref(), Some("guide.sheets"));
    assert_eq!(r.topic.as_deref(), Some("panel:sheets"));

    // Outil Mur actif : sa page passe avant le panneau (critère REQ-02).
    d.set_tool("wall").unwrap();
    let r = d.help(Some("sheets")).unwrap();
    assert_eq!(r.help_id.as_deref(), Some("guide.walls"));
    assert_eq!(r.seq, 3);
    assert_eq!(d.help_state(), &r);
    // Le panneau n'est pas ajouté deux fois.
    let layout = d.layout().unwrap();
    let n = layout["slots"]["right"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|id| *id == HELP_PANEL)
        .count();
    assert_eq!(n, 1, "{layout}");
}
