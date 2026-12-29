//! S24.2 : appel générique des panneaux (`ui_call`) et disposition des panneaux, pilotés comme
//! le fait la coquille.

use std::sync::{Arc, Mutex, MutexGuard};

use plancraft_commands::SystemEnv;
use plancraft_desktop::Desktop;
use plancraft_render::gpu::Adapter;
use serde_json::{json, Value};

fn gpu() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

struct Dir(std::path::PathBuf);
impl Dir {
    fn new(name: &str) -> Self {
        let d =
            std::env::temp_dir().join(format!("plancraft-panneaux-{name}-{}", std::process::id()));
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

/// REQ-04 : `ui_call("level.list")` rend la sortie de la commande du registre, document ouvert
/// ajouté à l'entrée.
#[test]
fn req04_appel_generique() {
    let _g = gpu();
    let dir = Dir::new("appel");
    let mut d = dir.app();
    d.new_project("Panneaux").unwrap();
    let doc = d.doc().unwrap().to_owned();
    let direct = d.execute("level.list", json!({ "doc": doc })).unwrap();
    assert_eq!(d.ui_call("level.list", json!({})).unwrap(), direct);
    assert_eq!(
        d.ui_call("level.list", json!({ "doc": doc })).unwrap(),
        direct
    );
    // Lecture : pas de rafraîchissement ; écriture : rafraîchissement (REQ-07).
    assert!(!d.writes("level.list"));
    assert!(d.writes("wall.create"));
}

/// REQ-06 : erreur `{code, message}` traduite dans la langue de l'interface.
#[test]
fn req06_erreur_traduite() {
    let _g = gpu();
    let dir = Dir::new("erreur");
    let mut d = dir.app();
    d.new_project("Panneaux").unwrap();
    let e = d
        .ui_call(
            "wall.delete",
            json!({ "wall_id": "00000000-0000-0000-0000-000000000000" }),
        )
        .unwrap_err();
    assert_eq!(e.code, "wall_not_found");
    assert!(
        !e.message.is_empty() && !e.message.starts_with("error-"),
        "{}",
        e.message
    );
    let v = serde_json::to_value(&e).unwrap();
    assert!(v.get("code").is_some() && v.get("message").is_some());
    // Les commandes d'essai ne sont pas joignables depuis un panneau.
    let e = d.ui_call("test.confirm", json!({})).unwrap_err();
    assert_eq!(e.code, "command_not_found");
}

/// REQ-02, REQ-09, REQ-10 : panneaux visibles, fermeture du Journal gardée au redémarrage.
#[test]
fn req09_req10_disposition_gardee() {
    let _g = gpu();
    let dir = Dir::new("disposition");
    let mut d = dir.app();
    d.set_mode("simple").unwrap();
    let panels = d.panels().unwrap();
    let ids: Vec<&str> = panels
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        [
            "outline",
            "inspector",
            "library",
            "journal",
            "levels",
            "materials",
            "sheets",
            "diagnostics",
            "defects",
            "issues",
            "dossier",
            "rooms",
            "takeoff",
            "checks",
            "help",
            "assistant",
            "energy",
            "site"
        ]
    );
    d.ui_call(
        "ui.layout.set",
        json!({ "slots": { "left": [], "right": ["inspector", "library"], "bottom": [] } }),
    )
    .unwrap();
    drop(d);
    let mut again = dir.app();
    let layout: Value = again.layout().unwrap();
    assert_eq!(layout["slots"]["right"], json!(["inspector", "library"]));
}

/// S24.15 : le panneau Terrain règle le nord, l'altitude et le soleil par `ui_call` (REQ-05,
/// REQ-06, REQ-10), et un outil du métier Terrain pose un élément au point cliqué (REQ-09).
#[test]
fn s24_15_panneau_terrain() {
    use plancraft_desktop::Pointer;
    let _g = gpu();
    let dir = Dir::new("terrain");
    let mut d = dir.app();
    d.new_project("Terrain").unwrap();
    d.ui_call("site.set_north", json!({ "angle_deg": 15.0 }))
        .unwrap();
    d.ui_call("site.set_altitude", json!({ "ground_ngf_m": 251.4 }))
        .unwrap();
    let site = d.ui_call("site.get", json!({})).unwrap();
    assert_eq!(site["north_deg"], json!(15.0));
    assert_eq!(site["ground_ngf_m"], json!(251.4));
    assert!(d.writes("site.set_north"));
    // Soleil : sans position géographique, erreur traduite ; avec, réglé.
    let e = d
        .ui_call("sun.set", json!({ "datetime": "2026-06-21T14:00" }))
        .unwrap_err();
    assert_eq!(e.code, "location_missing");
    d.ui_call("site.set_location", json!({ "lat": 47.32, "lon": 5.0 }))
        .unwrap();
    d.ui_call("sun.set", json!({ "datetime": "2026-06-21T14:00" }))
        .unwrap();
    // REQ-09 : outil Arbre, un clic.
    d.set_tool("site-tree").unwrap();
    d.pointer(Pointer::Click([400.0, 300.0])).unwrap();
    let site = d.ui_call("site.get", json!({})).unwrap();
    let features = site["features"].as_array().unwrap();
    assert_eq!(features.len(), 1, "{site}");
    assert_eq!(features[0]["kind"], "tree");
}

/// Tout texte écrit en clair dans l'interface lui est bien envoyé : sinon elle affiche sa clé.
#[test]
fn textes_de_l_interface_envoyes() {
    fn files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let path = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            if path.is_dir() {
                files(&path, out);
            } else if (name.ends_with(".svelte") || name.ends_with(".js"))
                && !name.ends_with(".test.js")
            {
                out.push(path);
            }
        }
    }
    let apps = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps");
    let mut sources = Vec::new();
    for dir in ["shared/ui", "web/src", "desktop/ui/src"] {
        files(&apps.join(dir), &mut sources);
    }
    let strings = plancraft_desktop::ui_strings("fr");
    let mut missing = Vec::new();
    let mut read = 0;
    for path in &sources {
        let text = std::fs::read_to_string(path).unwrap();
        for (at, _) in text.match_indices("t(\"") {
            // `t(` seul, pas la fin d'un autre nom de fonction.
            let before = text[..at].chars().next_back();
            if before.is_some_and(|c| c.is_alphanumeric() || "_.$".contains(c)) {
                continue;
            }
            let key = text[at + 3..].split('"').next().unwrap_or_default();
            read += 1;
            if !strings.contains_key(key) {
                missing.push(format!("{} : {key}", path.display()));
            }
        }
    }
    assert!(read > 300, "{read}");
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}
