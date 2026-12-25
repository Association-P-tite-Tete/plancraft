//! S15.5 : toiture en vue plan dans l'application de bureau (cas « test du bureau ») : sélection
//! d'un clic, poignées de pente, de débord et de faîtage glissées, saisie au clavier, bornes.

use std::sync::{Arc, Mutex, MutexGuard};

use plancraft_commands::SystemEnv;
use plancraft_desktop::handles::Handle;
use plancraft_desktop::{Desktop, Pointer};
use plancraft_model::ProjectId;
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

fn draw(d: &mut Desktop) {
    if let Err(e) = d.frame() {
        assert!(
            e.code == "render_unavailable" && std::env::var_os("PLANCRAFT_REQUIRE_GPU").is_none(),
            "rendu : {e:?}"
        );
    }
}

/// Maison 10 × 8 m, toit à deux pans à 35° sans débord, vue cadrée et dessinée.
fn app(dir: &Dir) -> (Desktop, String, ProjectId) {
    let env = Arc::new(SystemEnv::with_data_dir(dir.0.join("donnees")));
    let mut d = Desktop::with_adapter(env, "fr", Adapter::Software);
    d.resize(800, 600);
    d.new_project("Toit").unwrap();
    let doc = d.doc().unwrap().to_owned();
    let level = d.levels().unwrap()["active"].clone();
    d.execute(
        "wall.create",
        json!({ "doc": doc, "level_id": level,
                "points": [[100, 100], [9900, 100], [9900, 7900], [100, 7900]],
                "closed": true, "thickness": 200, "height": 2500 }),
    )
    .unwrap();
    let roof = d
        .execute(
            "roof.generate",
            json!({ "doc": doc, "level_id": level, "shape": "gable", "pitch_deg": 35,
                    "eave_overhang": 0, "verge_overhang": 0 }),
        )
        .unwrap()["roof_id"]
        .clone();
    d.fit().unwrap();
    draw(&mut d);
    (d, doc, serde_json::from_value(roof).unwrap())
}

fn roof(d: &mut Desktop, doc: &str) -> Value {
    d.execute("roof.list", json!({ "doc": doc })).unwrap()["roofs"][0]["roof"].clone()
}

/// Sélectionne la toiture d'un clic au centre de la maison (REQ-01).
fn select(d: &mut Desktop) {
    let px = d.to_screen([5000.0, 4000.0]).unwrap();
    d.pointer(Pointer::Move(px)).unwrap();
    d.pointer(Pointer::Click(px)).unwrap();
}

fn handle(d: &mut Desktop, role: &str, doc: &str, roof: ProjectId) -> Handle {
    let all = d
        .execute("roof.handles", json!({ "doc": doc, "roof_id": roof }))
        .unwrap();
    let h = all["handles"]
        .as_array()
        .unwrap()
        .iter()
        .find(|h| h["role"] == role && h["point"][1].as_f64().unwrap() < 4000.0 + 1.0)
        .unwrap_or_else(|| panic!("poignée {role} : {all}"))
        .clone();
    serde_json::from_value(h).unwrap()
}

/// Glisse la poignée `h` jusqu'au point `to` (mm) puis la relâche d'un clic.
fn drag(d: &mut Desktop, h: Handle, to: [f64; 2]) -> Result<(), plancraft_desktop::UiError> {
    let at = d.to_screen(h.point).unwrap();
    d.begin_handle(h, at).unwrap();
    let px = d.to_screen(to).unwrap();
    d.pointer(Pointer::Move(px)).unwrap();
    d.pointer(Pointer::Click(px))
}

/// REQ-01 : un clic dans l'emprise de la toiture (sur une pièce) la sélectionne ; ses poignées
/// sont alors celles de la toiture sélectionnée.
#[test]
fn req01_selection_au_clic() {
    let _g = gpu();
    let dir = Dir::new("clic");
    let (mut d, _doc, id) = app(&dir);
    assert!(d.roof_handles().is_empty(), "rien de sélectionné");
    select(&mut d);
    assert_eq!(d.selection().unwrap().object_ids, vec![id]);
    assert_eq!(d.roof_handles().len(), 2 + 4 + 1);
    draw(&mut d);
}

/// S24.21/REQ-05 : une toiture masquée ne se choisit plus d'un clic, la pièce dessous si.
#[test]
fn s24_21_toiture_masquee_ignoree_au_clic() {
    let _g = gpu();
    let dir = Dir::new("masquee");
    let (mut d, doc, id) = app(&dir);
    for (trades, roof) in [(json!(["rooms"]), false), (json!(["structure"]), true)] {
        d.execute(
            "view.visibility.set",
            json!({ "doc": doc, "view_id": "plan", "trades": trades }),
        )
        .unwrap();
        draw(&mut d);
        select(&mut d);
        assert_eq!(d.selection().unwrap().object_ids.contains(&id), roof);
    }
    // Masquée seule, depuis la liste des objets (S24.22/REQ-09).
    d.execute(
        "view.visibility.set",
        json!({ "doc": doc, "view_id": "plan", "hide": [id] }),
    )
    .unwrap();
    draw(&mut d);
    select(&mut d);
    assert!(!d.selection().unwrap().object_ids.contains(&id));
}

/// REQ-06, REQ-09 : poignée de pente glissée de +10° : une seule opération, annulée d'un coup.
#[test]
fn req06_req09_pente() {
    let _g = gpu();
    let dir = Dir::new("pente");
    let (mut d, doc, id) = app(&dir);
    let h = handle(&mut d, "slope", &doc, id);
    let axis = h.axis.unwrap();
    // 0,01° par mm : 1 000 mm vers le haut du pan = +10°.
    let to = [h.point[0] + axis[0] * 1003.0, h.point[1] + axis[1] * 1003.0];
    let before = d.history_len();
    let original = roof(&mut d, &doc);
    drag(&mut d, h, to).unwrap();
    assert_eq!(roof(&mut d, &doc)["pitch_deg"], 45.0);
    assert_eq!(d.history_len(), before + 1);
    d.execute("history.undo", json!({ "doc": doc })).unwrap();
    assert_eq!(roof(&mut d, &doc), original);
}

/// REQ-07 : poignée de débord glissée de 237 mm : débord de 240 mm.
#[test]
fn req07_debord() {
    let _g = gpu();
    let dir = Dir::new("debord");
    let (mut d, doc, id) = app(&dir);
    let h = handle(&mut d, "eave", &doc, id);
    let axis = h.axis.unwrap();
    let to = [h.point[0] + axis[0] * 237.0, h.point[1] + axis[1] * 237.0];
    drag(&mut d, h, to).unwrap();
    assert_eq!(roof(&mut d, &doc)["eave_overhang"], 240.0);
}

/// REQ-08 : poignée de faîtage tournée de 80° : direction 75°.
#[test]
fn req08_faitage() {
    let _g = gpu();
    let dir = Dir::new("faitage");
    let (mut d, doc, id) = app(&dir);
    let h = handle(&mut d, "ridge", &doc, id);
    let c = h.center.unwrap();
    let base = h.base.unwrap();
    let (v, a) = ([h.point[0] - c[0], h.point[1] - c[1]], 80f64.to_radians());
    let to = [
        c[0] + v[0] * a.cos() - v[1] * a.sin(),
        c[1] + v[0] * a.sin() + v[1] * a.cos(),
    ];
    drag(&mut d, h, to).unwrap();
    let got = roof(&mut d, &doc)["ridge_direction_deg"].as_f64().unwrap();
    assert!(
        ((got - base - 75.0).rem_euclid(360.0)).abs() < 1e-6,
        "{got}"
    );
}

/// REQ-10 : « 42 » tapé pendant le glissement : pente de 42°.
#[test]
fn req10_saisie() {
    let _g = gpu();
    let dir = Dir::new("saisie");
    let (mut d, doc, id) = app(&dir);
    let h = handle(&mut d, "slope", &doc, id);
    let at = d.to_screen(h.point).unwrap();
    d.begin_handle(h, at).unwrap();
    d.pointer(Pointer::Move([at[0] + 30.0, at[1]])).unwrap();
    for k in ["4", "2", "Enter"] {
        d.key(k).unwrap();
    }
    assert_eq!(roof(&mut d, &doc)["pitch_deg"], 42.0);
}

/// REQ-11 : pente tirée jusqu'à 80° : la pente reste à 75° et `invalid_slope` est signalé.
#[test]
fn req11_hors_limites() {
    let _g = gpu();
    let dir = Dir::new("borne");
    let (mut d, doc, id) = app(&dir);
    let h = handle(&mut d, "slope", &doc, id);
    let axis = h.axis.unwrap();
    let to = [h.point[0] + axis[0] * 4500.0, h.point[1] + axis[1] * 4500.0];
    let err = drag(&mut d, h, to).unwrap_err();
    assert_eq!(err.code, "invalid_slope");
    assert_eq!(roof(&mut d, &doc)["pitch_deg"], 75.0);
    assert!(d.dragging().is_none());
}

/// Maison d'exemple, au plan de toiture (S24.23).
fn townhouse(dir: &Dir) -> (Desktop, String) {
    let env = Arc::new(SystemEnv::with_data_dir(dir.0.join("donnees")));
    let mut d = Desktop::with_adapter(env, "fr", Adapter::Software);
    d.resize(800, 600);
    d.open(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/samples/maison-de-ville.plancraft"
    ))
    .unwrap();
    d.choose_level("roof").unwrap();
    draw(&mut d);
    let doc = d.doc().unwrap().to_owned();
    (d, doc)
}

/// Point du plus grand pan du toit porté par le niveau `level`.
fn on_pan(d: &mut Desktop, doc: &str, level: &str) -> (ProjectId, [f64; 2]) {
    let ws = d.shared_workspace();
    let ws = ws.lock().unwrap();
    let p = &ws.doc(doc).unwrap().project;
    let l = p.levels.iter().find(|l| l.name == level).unwrap();
    let g = plancraft_geom::roof::level_roofs(p, l).remove(0);
    (g.roof_id, g.pan_label_point(&g.pans[0]).unwrap())
}

/// S24.23/REQ-05 : dans le plan de toiture, un clic sur un pan choisit son toit, même porté par
/// un autre niveau.
#[test]
fn s24_23_req05_pan_choisi() {
    let _g = gpu();
    let dir = Dir::new("plan");
    let (mut d, doc) = townhouse(&dir);
    let levels = d.levels().unwrap();
    assert_eq!(levels["roof"], json!({ "available": true, "shown": true }));
    for level in ["Étage", "Toit buanderie", "Toit véranda"] {
        let (roof, at) = on_pan(&mut d, &doc, level);
        let px = d.to_screen(at).unwrap();
        d.pointer(Pointer::Click(px)).unwrap();
        assert_eq!(d.selection().unwrap().object_ids, vec![roof], "{level}");
        assert!(!d.roof_handles().is_empty(), "{level}");
    }
    let first = levels["levels"][0]["level_id"].as_str().unwrap().to_owned();
    d.choose_level(&first).unwrap();
    assert_eq!(d.levels().unwrap()["roof"]["shown"], false);
    // Le toit choisi n'est pas à ce niveau : rien à saisir.
    assert!(d.roof_handles().is_empty());
}

/// S24.23/REQ-06 : la fenêtre de toit et la lucarne se posent d'un clic sur un pan.
#[test]
fn s24_23_req06_outils_de_toiture() {
    let _g = gpu();
    let dir = Dir::new("outils");
    let (mut d, _doc, _) = app(&dir);
    d.choose_level("roof").unwrap();
    draw(&mut d);
    for (tool, at, list) in [
        ("roof-window", [2500.0, 2000.0], "windows"),
        ("dormer", [7000.0, 1000.0], "dormers"),
    ] {
        d.set_tool(tool).unwrap();
        // À côté du toit : rien n'est posé, un message le dit.
        let out = d.to_screen([-500.0, -500.0]).unwrap();
        assert_eq!(
            d.pointer(Pointer::Click(out)).unwrap_err().code,
            "no_roof_here"
        );
        let px = d.to_screen(at).unwrap();
        d.pointer(Pointer::Click(px)).unwrap();
        let doc = d.doc().unwrap().to_owned();
        assert_eq!(roof(&mut d, &doc)[list].as_array().unwrap().len(), 1);
    }
}
