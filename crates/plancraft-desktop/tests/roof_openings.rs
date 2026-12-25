//! S15.10 : lucarnes et fenêtres de toit posées à la souris, pilotées comme le fait la coquille.

use std::sync::{Arc, Mutex, MutexGuard};

use plancraft_commands::SystemEnv;
use plancraft_desktop::{Desktop, Pointer, UiError};
use plancraft_render::gpu::Adapter;
use serde_json::{json, Value};

fn gpu() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

struct Dir(std::path::PathBuf);
impl Dir {
    fn new(name: &str) -> Self {
        let d = std::env::temp_dir().join(format!("plancraft-toit-{name}-{}", std::process::id()));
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

/// Maison 10 × 10 m (faces extérieures), deux pans à 45°, égouts au sud et au nord ; `None` sans
/// moteur de rendu.
fn app(dir: &Dir) -> Option<(Desktop, String)> {
    let env = Arc::new(SystemEnv::with_data_dir(dir.0.join("donnees")));
    let mut d = Desktop::with_adapter(env, "fr", Adapter::Software);
    d.resize(800, 600);
    d.new_project("Toit").unwrap();
    let doc = d.doc().unwrap().to_owned();
    let level = d.levels().unwrap()["active"].clone();
    d.execute(
        "wall.create",
        json!({ "doc": doc, "level_id": level, "points": [[100, 100], [9900, 100], [9900, 9900], [100, 9900]], "closed": true, "thickness": 200, "height": 2500 }),
    )
    .unwrap();
    d.execute(
        "roof.generate",
        json!({ "doc": doc, "level_id": level, "shape": "gable", "pitch_deg": 45, "ridge_direction_deg": 0, "eave_overhang": 400, "thickness": 250 }),
    )
    .unwrap();
    d.execute("view.fit", json!({ "doc": doc })).ok();
    if let Err(e) = d.frame() {
        assert!(
            e.code == "render_unavailable" && std::env::var_os("PLANCRAFT_REQUIRE_GPU").is_none(),
            "rendu : {e:?}"
        );
        return None;
    }
    Some((d, doc))
}

fn hover(d: &mut Desktop, world: [f64; 2]) {
    let px = d.to_screen(world).unwrap();
    d.pointer(Pointer::Move(px)).unwrap();
}

fn click(d: &mut Desktop, world: [f64; 2]) -> Result<(), UiError> {
    let px = d.to_screen(world).unwrap();
    d.pointer(Pointer::Move(px))?;
    d.pointer(Pointer::Click(px))
}

fn placed(d: &mut Desktop, doc: &str, key: &str) -> Vec<Value> {
    d.execute("roof.list", json!({ "doc": doc })).unwrap()["roofs"][0]["roof"][key]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

/// REQ-01 : les deux outils sont dans la palette, en mode simple comme en mode avancé.
#[test]
fn req01_outils() {
    let _g = gpu();
    let dir = Dir::new("outils");
    let Some((mut d, _)) = app(&dir) else { return };
    for mode in ["simple", "advanced"] {
        d.set_mode(mode).unwrap();
        for tool in ["dormer", "roof-window"] {
            d.set_tool(tool).unwrap();
            assert_eq!(d.command_bar().unwrap().tool, tool, "{mode}");
        }
    }
}

/// REQ-04 à REQ-06 : capucine pendante choisie, emprise sous le pointeur, un clic la pose ;
/// l'outil reste actif et l'annulation la retire.
#[test]
fn req04_a_req06_lucarne() {
    let _g = gpu();
    let dir = Dir::new("lucarne");
    let Some((mut d, doc)) = app(&dir) else {
        return;
    };
    d.set_tool("dormer").unwrap();
    hover(&mut d, [15_000.0, 5000.0]);
    assert!(d.roof_preview().is_none(), "hors du toit");
    hover(&mut d, [5000.0, 1200.0]);
    let before = d.roof_preview().expect("emprise").aim.outlines.clone();
    d.set_tool_param("kind", json!("hip")).unwrap();
    d.set_tool_param("placement", json!("hanging")).unwrap();
    let p = d.roof_preview().expect("emprise").clone();
    assert_ne!(p.aim.outlines, before, "l'emprise suit le réglage");
    assert_eq!(p.aim.error, None);
    assert!(!d.roof_strokes().unwrap().0.is_empty());
    assert!(placed(&mut d, &doc, "dormers").is_empty());
    click(&mut d, [5000.0, 1200.0]).unwrap();
    let list = placed(&mut d, &doc, "dormers");
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["kind"], "hip");
    assert_eq!(list[0]["placement"], "hanging");
    assert_eq!(d.command_bar().unwrap().tool, "dormer");
    d.execute("history.undo", json!({ "doc": doc })).unwrap();
    assert!(placed(&mut d, &doc, "dormers").is_empty());
}

/// REQ-04 : à l'aplomb du mur, la façade se cale sur la face extérieure.
#[test]
fn req04_aplomb() {
    let _g = gpu();
    let dir = Dir::new("aplomb");
    let Some((mut d, doc)) = app(&dir) else {
        return;
    };
    d.set_tool("dormer").unwrap();
    d.set_tool_param("placement", json!("wall")).unwrap();
    click(&mut d, [5000.0, 1200.0]).unwrap();
    let list = placed(&mut d, &doc, "dormers");
    assert!(
        list[0]["position"][1].as_f64().unwrap().abs() < 0.01,
        "{list:?}"
    );
}

/// REQ-05, REQ-07 : une fenêtre de toit au clic ; au bord du toit et hors du toit, un message
/// traduit et rien de posé.
#[test]
fn req05_req07_fenetre_et_refus() {
    let _g = gpu();
    let dir = Dir::new("fenetre");
    let Some((mut d, doc)) = app(&dir) else {
        return;
    };
    d.set_tool("roof-window").unwrap();
    click(&mut d, [5000.0, 2500.0]).unwrap();
    let list = placed(&mut d, &doc, "windows");
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["operation"], "pivot");
    let e = click(&mut d, [5000.0, 4950.0]).unwrap_err();
    assert_eq!(e.code, "opening_out_of_plane");
    assert!(!e.message.contains("opening_out_of_plane"), "{}", e.message);
    let e = click(&mut d, [15_000.0, 5000.0]).unwrap_err();
    assert_eq!(e.code, "roof_opening_no_roof");
    assert_eq!(e.message, "Cliquez sur un pan de toiture.");
    assert_eq!(placed(&mut d, &doc, "windows").len(), 1);
    d.set_tool("dormer").unwrap();
    let e = click(&mut d, [200.0, 2500.0]).unwrap_err();
    assert_eq!(e.code, "dormer_out_of_plane");
}
