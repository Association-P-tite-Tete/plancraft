//! S24.9 : plomberie à la souris, pilotée comme le fait la coquille (pointeur en pixels,
//! clavier, barre de commande) : sanitaires, outil Réseau, pastilles et défauts.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use plancraft_commands::SystemEnv;
use plancraft_desktop::{Desktop, Pointer};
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
            std::env::temp_dir().join(format!("plancraft-plumb-ui-{name}-{}", std::process::id()));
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

/// Application avec un projet ouvert et un mur de 6 m sur l'axe x, mode avancé.
fn app(dir: &Dir) -> (Desktop, String, Value, Value) {
    let env = Arc::new(SystemEnv::with_data_dir(dir.0.join("donnees")));
    let mut d = Desktop::with_adapter(env, "fr", Adapter::Software);
    d.resize(800, 600);
    d.new_project("Plomberie").unwrap();
    d.set_mode("advanced").unwrap();
    let doc = d.doc().unwrap().to_owned();
    let level = d.levels().unwrap()["active"].clone();
    let out = d
        .execute(
            "wall.create",
            json!({ "doc": doc, "level_id": level, "points": [[0.0, 0.0], [6000.0, 0.0]] }),
        )
        .unwrap();
    let wall = out["wall_ids"][0].clone();
    d.execute("view.fit", json!({ "doc": doc })).ok();
    (d, doc, level, wall)
}

fn click(d: &mut Desktop, world: [f64; 2]) -> Result<(), plancraft_desktop::UiError> {
    let px = d.to_screen(world).unwrap();
    d.pointer(Pointer::Move(px))?;
    d.pointer(Pointer::Click(px))
}

fn fixtures(d: &mut Desktop, doc: &str) -> Vec<Value> {
    d.execute("plumb.fixture.list", json!({ "doc": doc }))
        .unwrap()["fixtures"]
        .as_array()
        .unwrap()
        .clone()
}

fn pipes(d: &mut Desktop, doc: &str) -> Vec<Value> {
    d.execute("plumb.pipe.list", json!({ "doc": doc })).unwrap()["pipes"]
        .as_array()
        .unwrap()
        .clone()
}

/// Face du mur côté y positif, en mm.
fn face(d: &mut Desktop, doc: &str) -> f64 {
    let walls = d.execute("wall.list", json!({ "doc": doc })).unwrap();
    walls["walls"][0]["thickness"].as_f64().unwrap() / 2.0
}

fn pt(v: &Value) -> [f64; 3] {
    let a = v.as_array().unwrap();
    [
        a[0].as_f64().unwrap(),
        a[1].as_f64().unwrap(),
        a.get(2).and_then(Value::as_f64).unwrap_or_default(),
    ]
}

/// REQ-01 : un outil `point` par type de sanitaire, et l'outil Réseau en polyligne.
#[test]
fn req01_outils_du_metier_eau() {
    let dir = Dir::new("outils");
    let (mut d, ..) = app(&dir);
    let out = d
        .execute("command.list", json!({ "tools": true, "trade": "water" }))
        .unwrap();
    let tools = out["tools"].as_array().unwrap();
    let data: Value =
        serde_json::from_str(include_str!("../../../data/plumbing/fixtures.json")).unwrap();
    for f in data["fixtures"].as_array().unwrap() {
        let t = tools
            .iter()
            .find(|t| t["command"] == "plumb.fixture.place" && t["defaults"]["kind"] == f["kind"])
            .unwrap_or_else(|| panic!("aucun outil pour {}", f["kind"]));
        assert_eq!(t["gesture"], "point", "{t}");
    }
    let net = tools.iter().find(|t| t["id"] == "plumb-network").unwrap();
    assert_eq!(net["command"], "plumb.pipe.create");
    assert_eq!(net["gesture"], "polyline");
    assert_eq!(net["shortcut"], "E");
}

/// REQ-02, REQ-03 : un WC posé à 120 mm d'un mur s'y adosse ; R tourne la pose de 90°.
#[test]
fn req02_req03_dos_au_mur_et_rotation() {
    let _g = gpu();
    let dir = Dir::new("pose");
    let (mut d, doc, _, wall) = app(&dir);
    let f = face(&mut d, &doc);
    d.set_tool("wc").unwrap();
    let depth = plancraft_commands::library::item("wc").unwrap().size[1];
    click(&mut d, [1000.0, f + depth / 2.0 + 120.0]).unwrap();
    let list = fixtures(&mut d, &doc);
    assert_eq!(list[0]["wall_id"], wall, "{list:?}");

    // R : l'aperçu tourne, la pose suivante reçoit rotation_deg 90.
    let px = d.to_screen([3000.0, 3000.0]).unwrap();
    d.pointer(Pointer::Move(px)).unwrap();
    let before = d.fixture_preview();
    d.key("r").unwrap();
    let after = d.fixture_preview();
    assert_eq!(before.len(), 5);
    assert_ne!(before, after, "aperçu tourné");
    click(&mut d, [3000.0, 3000.0]).unwrap();
    let list = fixtures(&mut d, &doc);
    assert_eq!(list[1]["rotation_deg"], 90.0, "{list:?}");
    assert!(list[1].get("wall_id").is_none());
}

/// REQ-04, REQ-05, REQ-06, REQ-12 : 3 clics puis Entrée font un seul `plumb.pipe.create` ;
/// l'aperçu prend la couleur du réseau ; le diamètre n'est passé que s'il est saisi ; un seul
/// point puis Entrée n'appelle rien.
#[test]
fn req04_req05_req06_req12_reseau() {
    let _g = gpu();
    let dir = Dir::new("reseau");
    let (mut d, doc, ..) = app(&dir);
    d.set_tool("plumb-network").unwrap();
    assert_eq!(d.preview_color(), plancraft_commands::view::PIPE_COLD);
    d.set_tool_param("network", json!("hot")).unwrap();
    assert_eq!(d.preview_color(), plancraft_commands::view::PIPE_HOT);

    // REQ-12.
    let before = d.history_len();
    click(&mut d, [1000.0, 2000.0]).unwrap();
    d.key("Enter").unwrap();
    assert_eq!(d.history_len(), before);
    d.key("Escape").unwrap();

    // REQ-04, REQ-06 sans diamètre.
    for p in [[1000.0, 2000.0], [2000.0, 2000.0], [2000.0, 3000.0]] {
        click(&mut d, p).unwrap();
    }
    d.key("Enter").unwrap();
    assert_eq!(d.history_len(), before + 1);
    let list = pipes(&mut d, &doc);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["network"], "hot");
    assert_eq!(list[0]["points"].as_array().unwrap().len(), 3);
    assert!(list[0].get("diameter_mm").is_none(), "{list:?}");

    // REQ-06 avec diamètre.
    d.set_tool_param("diameter_mm", json!("40")).unwrap();
    for p in [[3000.0, 2000.0], [4000.0, 2000.0]] {
        click(&mut d, p).unwrap();
    }
    d.key("Enter").unwrap();
    let list = pipes(&mut d, &doc);
    assert_eq!(list[1]["diameter_mm"], 40.0, "{list:?}");
}

/// REQ-07 : évacuation à 2 %, segment de 2 000 mm : le 2e point est 40 mm plus bas.
/// La hauteur de départ se tape dans l'unité du projet, en cm par défaut.
#[test]
fn req07_pente() {
    let _g = gpu();
    let dir = Dir::new("pente");
    let (mut d, doc, ..) = app(&dir);
    d.set_tool("plumb-network").unwrap();
    d.set_tool_param("network", json!("waste")).unwrap();
    d.set_tool_param("slope_pct", json!("2")).unwrap();
    d.set_tool_param("start_z", json!("30")).unwrap();
    let bar = d.command_bar().unwrap();
    assert!(bar
        .fields
        .iter()
        .any(|f| f.name == "slope_pct" && f.value == json!(2.0)));
    // La pente n'est pas un paramètre de la commande : l'outil actif partagé n'en a pas.
    assert!(d.execute("tool.get", json!({})).unwrap()["params"]
        .get("slope_pct")
        .is_none());
    click(&mut d, [1000.0, 2000.0]).unwrap();
    click(&mut d, [3000.0, 2000.0]).unwrap();
    d.key("Enter").unwrap();
    let list = pipes(&mut d, &doc);
    let a = pt(&list[0]["points"][0]);
    let b = pt(&list[0]["points"][1]);
    assert_eq!(a[2], 300.0);
    assert_eq!(b[2], 260.0, "{list:?}");
}

/// Pose un lavabo contre le mur et rend son raccord d'évacuation `[x, y, hauteur]`.
fn washbasin(d: &mut Desktop, doc: &str, level: &Value, x: f64) -> [f64; 3] {
    let out = d
        .execute(
            "plumb.fixture.place",
            json!({ "doc": doc, "level_id": level, "kind": "washbasin", "point": [x, 400.0] }),
        )
        .unwrap();
    let c = out["connections"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["kind"] == "waste")
        .unwrap()
        .clone();
    let p = pt(&c["point"]);
    [p[0], p[1], c["height"].as_f64().unwrap()]
}

/// REQ-08, REQ-09 : le curseur à 80 mm du raccord s'y accroche (et en prend la hauteur) ; le
/// lavabo raccordé reçoit une pastille.
#[test]
fn req08_req09_raccord() {
    let _g = gpu();
    let dir = Dir::new("raccord");
    let (mut d, doc, level, _) = app(&dir);
    let c = washbasin(&mut d, &doc, &level, 2000.0);
    d.set_tool("plumb-network").unwrap();
    d.set_tool_param("network", json!("waste")).unwrap();
    d.set_tool_param("slope_pct", json!("2")).unwrap();
    // À 80 mm devant le raccord d'évacuation (les arrivées sont à ±100 mm sur le côté).
    click(&mut d, [c[0], c[1] + 80.0]).unwrap();
    click(&mut d, [c[0] + 2000.0, c[1] + 1500.0]).unwrap();
    d.key("Enter").unwrap();
    let list = pipes(&mut d, &doc);
    let a = pt(&list[0]["points"][0]);
    assert!(
        (a[0] - c[0]).abs() < 1.0 && (a[1] - c[1]).abs() < 1.0,
        "{a:?} {c:?}"
    );
    assert_eq!(a[2], c[2], "hauteur du raccord");
    let view = d.plumb_view().unwrap();
    assert_eq!(view.connected.len(), 1, "{view:?}");
    let pos = pt(&fixtures(&mut d, &doc)[0]["point"]);
    assert!((view.connected[0][0] - pos[0]).abs() < 1.0);
}

/// REQ-10, REQ-11 : une évacuation qui remonte est signalée en contre-pente, en erreur, libellé
/// traduit, en moins de 300 ms.
#[test]
fn req10_req11_contre_pente() {
    let _g = gpu();
    let dir = Dir::new("contre-pente");
    let (mut d, doc, level, _) = app(&dir);
    let c = washbasin(&mut d, &doc, &level, 2000.0);
    d.set_tool("plumb-network").unwrap();
    d.set_tool_param("network", json!("waste")).unwrap();
    // Pente négative : chaque point plus haut que le précédent, en partant du raccord.
    d.set_tool_param("slope_pct", json!("-2")).unwrap();
    click(&mut d, [c[0], c[1]]).unwrap();
    click(&mut d, [c[0], c[1] + 2000.0]).unwrap();
    d.key("Enter").unwrap();
    assert_eq!(pipes(&mut d, &doc).len(), 1);
    let t0 = Instant::now();
    let view = d.plumb_view().unwrap();
    assert!(t0.elapsed() < Duration::from_millis(300));
    let issue = view
        .issues
        .iter()
        .find(|i| i.kind == "counter_slope")
        .unwrap_or_else(|| panic!("contre-pente attendue : {view:?}"));
    assert!(issue.error);
    assert_eq!(issue.points.len(), 2);
    assert!(issue.label.starts_with("Contre-pente"), "{}", issue.label);
    // Image : le segment est tracé en couleur d'erreur.
    if d.frame().is_ok() {
        let mid = d.to_screen([c[0], c[1] + 1000.0]).unwrap();
        let img = d.frame().unwrap().unwrap();
        let rgba = plancraft_desktop::plumb_ui::issue_rgba();
        let hit = (-3i32..=3).any(|dx| {
            let (x, y) = (mid[0] as i32 + dx, mid[1] as i32);
            let i = ((y as u32 * img.width + x as u32) * 4) as usize;
            img.rgba[i..i + 3] == rgba[..3]
        });
        assert!(hit, "segment en défaut non tracé");
    } else {
        assert!(std::env::var_os("PLANCRAFT_REQUIRE_GPU").is_none());
    }
}
