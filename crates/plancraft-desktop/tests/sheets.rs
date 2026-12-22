//! S24.11 : éditeur de feuilles dans l'onglet d'une feuille, piloté comme le fait la coquille
//! (pointeur en pixels de la zone de dessin).

use std::sync::{Arc, Mutex, MutexGuard};

use plancraft_commands::SystemEnv;
use plancraft_desktop::sheet_editor::{Paper, Placing, ALERT};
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
            std::env::temp_dir().join(format!("plancraft-feuilles-{name}-{}", std::process::id()));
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

/// Projet avec une feuille A3 paysage ouverte en onglet ; renvoie (doc, feuille, vue « RDC »).
fn app(dir: &Dir) -> (Desktop, String, String, String) {
    let env = Arc::new(SystemEnv::with_data_dir(dir.0.join("donnees")));
    let mut d = Desktop::with_adapter(env, "fr", Adapter::Software);
    d.resize(800, 600);
    d.new_project("Feuilles").unwrap();
    let doc = d.doc().unwrap().to_owned();
    let level = d.levels().unwrap()["active"].clone();
    d.execute(
        "wall.create",
        json!({ "doc": doc, "level_id": level, "points": [[0.0, 0.0], [4000.0, 0.0], [4000.0, 3000.0]] }),
    )
    .unwrap();
    let sheet = d
        .execute(
            "sheet.create",
            json!({ "doc": doc, "name": "Plans", "format": "A3", "orientation": "landscape" }),
        )
        .unwrap()["sheet_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let view = d.execute("view.list", json!({ "doc": doc })).unwrap()["views"][0]["view_id"]
        .as_str()
        .unwrap()
        .to_owned();
    d.execute(
        "ui.views.open",
        json!({ "doc": doc, "view": { "kind": "sheet", "id": sheet } }),
    )
    .unwrap();
    (d, doc, sheet, view)
}

/// Pixel de la zone de dessin du point `mm` de la feuille ouverte.
fn px(d: &Desktop, mm: [f64; 2]) -> [f64; 2] {
    let pane = d.panes().into_iter().next().unwrap();
    let p = Paper::new([420.0, 297.0], [pane.width, 600]).to_px(mm);
    [p[0] + pane.x as f64, p[1]]
}

fn click(d: &mut Desktop, mm: [f64; 2]) {
    let p = px(d, mm);
    d.pointer(Pointer::Move(p)).unwrap();
    d.pointer(Pointer::Click(p)).unwrap();
}

fn sheet0(d: &mut Desktop, doc: &str) -> Value {
    d.execute("sheet.list", json!({ "doc": doc })).unwrap()["sheets"][0].clone()
}

fn close(a: &Value, b: [f64; 4]) -> bool {
    (0..4).all(|i| (a[i].as_f64().unwrap() - b[i]).abs() < 0.5)
}

/// REQ-04, REQ-07, REQ-08 : vue posée au point cliqué (coin bas gauche), glissée de 20 mm vers
/// la droite en un seul appel, cadre d'alerte quand elle rogne sa vue.
#[test]
fn req04_req07_req08_fenetre_de_vue() {
    let _g = gpu();
    let dir = Dir::new("vue");
    let (mut d, doc, _, view) = app(&dir);
    let before = d.history_len();
    d.sheet_place(Some(Placing::View(view)));
    click(&mut d, [100.0, 80.0]);
    let s = sheet0(&mut d, &doc);
    let vp = &s["viewports"][0];
    assert!(close(&vp["rect_mm"], [100.0, 80.0, 120.0, 90.0]), "{s}");
    assert_eq!(d.history_len(), before + 1);

    // Prendre (clic dans le cadre), promener, poser : un seul viewport.update.
    click(&mut d, [150.0, 120.0]);
    let p = px(&d, [170.0, 120.0]);
    d.pointer(Pointer::Move(p)).unwrap();
    assert_eq!(
        d.history_len(),
        before + 1,
        "aperçu local pendant le glisser"
    );
    d.pointer(Pointer::Click(p)).unwrap();
    let s = sheet0(&mut d, &doc);
    assert!(
        close(&s["viewports"][0]["rect_mm"], [120.0, 80.0, 120.0, 90.0]),
        "{s}"
    );
    assert_eq!(d.history_len(), before + 2);

    // REQ-08 : à 1:1, le dessin déborde ; le cadre est en couleur d'alerte.
    let id = s["viewports"][0]["viewport_id"].clone();
    let out = d
        .execute(
            "viewport.update",
            json!({ "doc": doc, "viewport_id": id, "scale": 1 }),
        )
        .unwrap();
    assert_eq!(out["warnings"][0]["code"], "viewport_clipped", "{out}");
    let pane = d.panes().into_iter().next().unwrap();
    assert!(d.sheet_overlay(&pane).iter().any(|(_, c)| *c == ALERT));
}

/// REQ-09, REQ-10 : nomenclature posée au clic, tableau glissé par `sheet.table.move` ; Échap
/// abandonne une pose.
#[test]
fn req09_req10_tableau() {
    let _g = gpu();
    let dir = Dir::new("tableau");
    let (mut d, doc, _, _) = app(&dir);
    let schedule = d
        .execute(
            "schedule.create",
            json!({ "doc": doc, "category": "doors" }),
        )
        .unwrap()["schedule_id"]
        .as_str()
        .unwrap()
        .to_owned();
    d.sheet_place(Some(Placing::Schedule(schedule.clone())));
    d.key("Escape").unwrap();
    click(&mut d, [30.0, 250.0]);
    assert!(sheet0(&mut d, &doc)["viewports"]
        .as_array()
        .unwrap()
        .is_empty());
    assert!(d.sheet_state()["placing"].is_null());

    d.sheet_place(Some(Placing::Schedule(schedule)));
    click(&mut d, [30.0, 250.0]);
    let state = d.sheet_state();
    let table = state["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["kind"] == "table")
        .cloned()
        .expect("tableau posé");
    let r: Vec<f64> = table["rect"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap())
        .collect();
    let inside = [r[0] + r[2] / 2.0, r[1] + r[3] / 2.0];
    let before = d.history_len();
    click(&mut d, inside);
    let p = px(&d, [inside[0] + 40.0, inside[1] - 10.0]);
    d.pointer(Pointer::Move(p)).unwrap();
    d.pointer(Pointer::Click(p)).unwrap();
    assert_eq!(d.history_len(), before + 1);
    let journal = d.log_rows(0, 1000);
    assert_eq!(journal.last().unwrap().command, "sheet.table.move");
    let state = d.sheet_state();
    let moved = state["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["kind"] == "table")
        .unwrap()["rect"]
        .clone();
    assert!(
        (moved[0].as_f64().unwrap() - (r[0] + 40.0)).abs() < 0.5,
        "{moved}"
    );
    assert!(
        (moved[1].as_f64().unwrap() - (r[1] - 10.0)).abs() < 0.5,
        "{moved}"
    );
}

/// REQ-15 : sans sélection, l'onglet de la feuille montre exactement l'image de la feuille
/// (rendu partagé avec `export.pdf`, scène de feuille commune).
#[test]
fn req15_apercu_papier() {
    let _g = gpu();
    let dir = Dir::new("apercu");
    let (mut d, doc, sheet, _) = app(&dir);
    let img = match d.frame() {
        Ok(Some(i)) => i.clone(),
        Ok(None) => panic!("image"),
        Err(e) => {
            assert!(
                e.code == "render_unavailable"
                    && std::env::var_os("PLANCRAFT_REQUIRE_GPU").is_none()
            );
            return;
        }
    };
    let out = d
        .execute(
            "view.render",
            json!({ "doc": doc, "view": sheet, "width": 800, "height": 600 }),
        )
        .unwrap();
    use base64::Engine;
    let png = base64::engine::general_purpose::STANDARD
        .decode(out["png_base64"].as_str().unwrap())
        .unwrap();
    let want = plancraft_render::Image::from_png(&png).unwrap();
    assert_eq!((img.width, img.height), (want.width, want.height));
    assert!(
        img.rgba == want.rgba,
        "l'onglet montre la feuille telle quelle"
    );
}
