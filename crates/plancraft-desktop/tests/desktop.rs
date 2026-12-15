//! S14.1 : cœur de l'application de bureau, piloté comme le fait la coquille (souris, clavier,
//! menus). Le rendu passe par l'adaptateur logiciel ; les tests de rendu sont sérialisés.

use std::sync::{Arc, Mutex, MutexGuard};

use plancraft_commands::SystemEnv;
use plancraft_desktop::inspector::FieldKind;
use plancraft_desktop::lang::ui_language;
use plancraft_desktop::log::LogOrigin;
use plancraft_desktop::{ui_strings, Desktop, Pointer};
use plancraft_render::gpu::Adapter;
use serde_json::{json, Value};

/// Un seul rendu à la fois (pilote logiciel sensible aux accès concurrents).
fn gpu() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

struct Dir(std::path::PathBuf);
impl Dir {
    fn new(name: &str) -> Self {
        let d =
            std::env::temp_dir().join(format!("plancraft-desktop-{name}-{}", std::process::id()));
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
    d.resize(800, 600);
    d
}

/// Rendu de la vue, ou `None` quand la machine n'a aucun adaptateur (runner macOS virtualisé
/// sans Metal). En CI Linux, `PLANCRAFT_REQUIRE_GPU=1` rend l'adaptateur obligatoire.
fn render(d: &mut Desktop) -> Option<plancraft_render::Image> {
    match d.frame() {
        Ok(img) => Some(img.expect("image").clone()),
        Err(e)
            if e.code == "render_unavailable"
                && std::env::var_os("PLANCRAFT_REQUIRE_GPU").is_none() =>
        {
            eprintln!("rendu ignoré, aucun adaptateur : {e:?}");
            None
        }
        Err(e) => panic!("rendu : {e:?}"),
    }
}

fn walls(d: &mut Desktop) -> Vec<Value> {
    let doc = d.doc().unwrap().to_owned();
    let out = d
        .execute("wall.list", json!({ "doc": doc }))
        .expect("wall.list");
    out["walls"].as_array().cloned().unwrap_or_default()
}

/// Trace un mur de 4 m avec l'outil Mur, à l'écran, comme l'utilisateur (REQ-04).
fn draw_wall(d: &mut Desktop) {
    d.new_project("Essai").unwrap();
    // Vue 1:50 à 100 % : 1 mm papier = 3,78 px environ ; on part d'une vue centrée sur 0.
    d.set_tool("wall").unwrap();
    d.pointer(Pointer::Click([200.0, 300.0])).unwrap();
    d.pointer(Pointer::Move([600.0, 300.0])).unwrap();
    d.pointer(Pointer::Click([600.0, 300.0])).unwrap();
    d.key("Enter").unwrap();
}

#[test]
fn req03_opens_a_file_with_project_open() {
    let _g = gpu();
    let dir = Dir::new("ouvrir");
    let path = dir.0.join("maison.plancraft");
    let mut d = app(&dir);
    d.new_project("Maison").unwrap();
    d.save(Some(path.to_str().unwrap())).unwrap();
    d.close().unwrap();
    assert!(d.doc().is_none());
    d.open(path.to_str().unwrap()).unwrap();
    assert_eq!(d.status().project.as_deref(), Some("Maison"));
    // REQ-12 : un projet juste ouvert n'est pas modifié.
    assert!(!d.modified());
    let commands: Vec<String> = d.log_rows(0, 100).into_iter().map(|e| e.command).collect();
    assert!(
        commands.contains(&"project.open".to_owned()),
        "{commands:?}"
    );
    // REQ-02 : une image de la vue centrale est rendue pour le projet ouvert.
    if let Some(img) = render(&mut d) {
        assert_eq!((img.width, img.height), (800, 600));
    }
}

#[test]
fn req04_wall_tool_runs_wall_create() {
    let _g = gpu();
    let dir = Dir::new("outil");
    let mut d = app(&dir);
    draw_wall(&mut d);
    let w = walls(&mut d);
    assert_eq!(w.len(), 1, "{w:?}");
    let last = d.log_rows(0, 100).pop().unwrap();
    assert_eq!(last.command, "wall.create");
    assert_eq!(last.origin, LogOrigin::Ui);
    assert!(last.error.is_none());
    // REQ-12 : projet modifié, puis enregistré.
    assert!(d.modified());
    d.save(Some(dir.0.join("m.plancraft").to_str().unwrap()))
        .unwrap();
    assert!(!d.modified());
}

#[test]
fn req05_req06_inspector_edits_through_update_command() {
    let _g = gpu();
    let dir = Dir::new("inspecteur");
    let mut d = app(&dir);
    draw_wall(&mut d);
    d.set_tool("select").unwrap();
    // Le rendu sert au clic : le mur est sous le milieu du tracé.
    if render(&mut d).is_none() {
        return;
    }
    d.pointer(Pointer::Click([400.0, 300.0])).unwrap();
    let sel = d.selection().unwrap();
    assert_eq!(sel.object_ids.len(), 1, "mur sélectionné par clic");
    let form = d.inspector().unwrap().expect("formulaire");
    assert_eq!(form.command, "wall.update");
    assert_eq!(form.id_field, "wall_id");
    let field = |n: &str| form.fields.iter().find(|f| f.name == n).cloned().unwrap();
    assert_eq!(field("thickness").kind, FieldKind::Number);
    assert!(field("thickness").editable);
    assert!(field("thickness").exclusive_minimum);
    assert_eq!(field("height").kind, FieldKind::Number);
    let align = field("alignment");
    assert_eq!(align.kind, FieldKind::Choice);
    let values: Vec<Value> = align.choices.iter().map(|c| c.value.clone()).collect();
    assert_eq!(values, vec![json!("center"), json!("left"), json!("right")]);
    assert_eq!(field("start").kind, FieldKind::Point);
    let before = field("thickness").value.as_f64().unwrap();
    assert!(before > 0.0);

    d.set_property("thickness", json!(300.0)).unwrap();
    let last = d.log_rows(0, 100).pop().unwrap();
    assert_eq!(last.command, "wall.update");
    let form = d.inspector().unwrap().unwrap();
    let t = form.fields.iter().find(|f| f.name == "thickness").unwrap();
    assert_eq!(t.value, json!(300.0));
    // Valeur refusée par le schéma : erreur traduite, rien de changé.
    let err = d.set_property("thickness", json!(-5.0)).unwrap_err();
    assert_eq!(err.code, "invalid_input");
    assert!(!err.message.is_empty());
}

#[test]
fn req07_selection_is_drawn_in_the_view() {
    let _g = gpu();
    let dir = Dir::new("selection");
    let mut d = app(&dir);
    draw_wall(&mut d);
    d.set_tool("select").unwrap();
    let id = walls(&mut d)[0]["wall_id"].clone();
    let blue = |img: &plancraft_render::Image| {
        (0..img.height)
            .flat_map(|y| (0..img.width).map(move |x| (x, y)))
            .filter(|&(x, y)| img.pixel(x, y) == plancraft_render::interactive::SELECTION_RGBA)
            .count()
    };
    let Some(before) = render(&mut d) else {
        return;
    };
    let none = blue(&before);
    let doc = d.doc().unwrap().to_owned();
    d.execute("selection.set", json!({ "doc": doc, "object_ids": [id] }))
        .unwrap();
    let some = blue(&render(&mut d).expect("image"));
    assert_eq!(none, 0);
    assert!(some > 100, "{some} pixels de sélection");
    // Échap vide la sélection.
    d.key("Escape").unwrap();
    assert!(d.selection().unwrap().object_ids.is_empty());
}

#[test]
fn req10_language_of_the_system_or_french() {
    assert_eq!(ui_language(Some("en-US")), "en");
    assert_eq!(ui_language(Some("en_GB.UTF-8")), "en");
    assert_eq!(ui_language(Some("fr-FR")), "fr");
    assert_eq!(ui_language(Some("de-DE")), "fr");
    assert_eq!(ui_language(None), "fr");
    let en = ui_strings("en");
    let fr = ui_strings("fr");
    assert_eq!(en["menu-file"], "File");
    assert_eq!(fr["menu-file"], "Fichier");
    assert_eq!(fr["dialog-unsaved-discard"], "Ne pas enregistrer");
    // Mêmes clés dans les deux langues, et seulement celles de l'interface.
    assert_eq!(en.keys().collect::<Vec<_>>(), fr.keys().collect::<Vec<_>>());
    assert!(fr.keys().all(|k| plancraft_desktop::UI_PREFIXES
        .iter()
        .any(|p| k.starts_with(p))));
}

#[test]
fn req13_log_rows_are_read_by_window() {
    let mut log = plancraft_desktop::log::CommandLog::default();
    for i in 0..(plancraft_desktop::log::LOG_MAX + 5) {
        log.push(&format!("c{i}"), LogOrigin::Ui, None);
    }
    assert_eq!(log.len(), plancraft_desktop::log::LOG_MAX);
    let rows = log.rows(100, 140);
    assert_eq!(rows.len(), 40);
    assert_eq!(rows[0].seq, 106);
    assert!(log.rows(9_990, 20_000).len() == 10);
}

#[test]
fn req14_assistant_calls_reach_the_log_and_the_view() {
    let _g = gpu();
    let dir = Dir::new("assistant");
    let mut d = app(&dir);
    d.new_project("Partagé").unwrap();
    let doc = d.doc().unwrap().to_owned();
    let level = d.levels().unwrap()["active"].clone();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let bridge = d.start_bridge(runtime.handle()).unwrap();
    let g0 = d.generation();
    let meta = json!({
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientCapabilities": {},
        "io.modelcontextprotocol/clientInfo": { "name": "essai", "version": "0" }
    });
    let call = json!({
        "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": {
            "name": "wall.create",
            "arguments": { "doc": doc, "level_id": level, "points": [[0, 0], [3000, 0]] },
            "_meta": meta,
        }
    });
    let mut out = Vec::new();
    runtime
        .block_on(plancraft_mcp::bridge::relay(
            &bridge.info,
            format!("{call}\n").as_bytes(),
            &mut out,
        ))
        .unwrap();
    let reply: Value = serde_json::from_slice(&out).expect("réponse");
    assert!(
        reply["result"]["structuredContent"]["wall_ids"].is_array(),
        "{reply}"
    );
    assert_eq!(walls(&mut d).len(), 1);
    let last = d.log_rows(0, 100).pop().unwrap();
    assert_eq!(
        (last.command.as_str(), last.origin),
        ("wall.create", LogOrigin::Mcp)
    );
    assert!(d.generation() > g0);
    d.stop_bridge(bridge);
}

#[test]
fn opening_a_missing_file_gives_a_translated_error() {
    let dir = Dir::new("absent");
    let mut d = app(&dir);
    let e = d
        .open(dir.0.join("absent.plancraft").to_str().unwrap())
        .unwrap_err();
    assert_eq!(e.code, "file_not_found");
    assert!(e.message.contains("absent.plancraft"), "{}", e.message);
    assert!(d.doc().is_none());
}
