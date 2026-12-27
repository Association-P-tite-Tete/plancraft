//! S24.3 : onglets de vues de la zone de dessin, pilotés comme le fait la coquille (pointeur en
//! pixels, outils Coupe et Élévation).

use std::sync::{Arc, Mutex, MutexGuard};

use base64::Engine;
use plancraft_commands::{ui_views::ViewKind, SystemEnv};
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
            std::env::temp_dir().join(format!("plancraft-onglets-{name}-{}", std::process::id()));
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

/// Application avec un projet ouvert et un mur de 4 m, mode avancé.
fn app(dir: &Dir) -> (Desktop, String, Value, String) {
    let env = Arc::new(SystemEnv::with_data_dir(dir.0.join("donnees")));
    let mut d = Desktop::with_adapter(env, "fr", Adapter::Software);
    d.resize(800, 600);
    d.new_project("Onglets").unwrap();
    d.set_mode("advanced").unwrap();
    let doc = d.doc().unwrap().to_owned();
    let level = d.levels().unwrap()["active"].clone();
    let out = d
        .execute(
            "wall.create",
            json!({ "doc": doc, "level_id": level, "points": [[0.0, 0.0], [4000.0, 0.0]] }),
        )
        .unwrap();
    let wall = out["wall_ids"][0].as_str().unwrap().to_owned();
    d.execute("view.fit", json!({ "doc": doc })).ok();
    (d, doc, level, wall)
}

/// Image de la zone de dessin ; `None` sans pilote graphique (sauf PLANCRAFT_REQUIRE_GPU).
fn frame(d: &mut Desktop) -> Option<Vec<u8>> {
    match d.frame() {
        Ok(img) => img.map(|i| i.rgba.clone()),
        Err(e) => {
            assert!(
                e.code == "render_unavailable"
                    && std::env::var_os("PLANCRAFT_REQUIRE_GPU").is_none(),
                "rendu : {e:?}"
            );
            None
        }
    }
}

fn click(d: &mut Desktop, world: [f64; 2]) {
    let px = d.to_screen(world).unwrap();
    d.pointer(Pointer::Move(px)).unwrap();
    d.pointer(Pointer::Click(px)).unwrap();
}

fn active(d: &mut Desktop, doc: &str) -> Value {
    d.execute("ui.views.list", json!({ "doc": doc })).unwrap()["active"].clone()
}

/// REQ-01, REQ-02, REQ-07 : plan seul sur toute la zone ; la 3D ouverte à droite partage la
/// zone selon le ratio, et l'image change.
#[test]
fn req02_req07_moities() {
    let _g = gpu();
    let dir = Dir::new("moities");
    let (mut d, doc, _, _) = app(&dir);
    let panes = d.panes();
    assert_eq!(panes.len(), 1);
    assert_eq!((panes[0].x, panes[0].width), (0, 800));
    let plan = frame(&mut d);
    d.execute(
        "ui.views.open",
        json!({ "doc": doc, "view": { "kind": "3d" }, "pane": "right" }),
    )
    .unwrap();
    d.execute(
        "ui.views.split",
        json!({ "doc": doc, "split": true, "ratio": 0.5 }),
    )
    .unwrap();
    let panes = d.panes();
    assert_eq!(panes.len(), 2);
    assert_eq!((panes[0].x, panes[0].width), (0, 400));
    assert_eq!((panes[1].x, panes[1].width), (400, 400));
    // Le plan occupe la moitié gauche : son point (0, 0) y reste visible.
    let p = d.to_screen([0.0, 0.0]).unwrap();
    assert!(p[0] < 400.0, "{p:?}");
    if let (Some(plan), Some(both)) = (plan, frame(&mut d)) {
        assert_eq!(both.len(), 800 * 600 * 4);
        assert_ne!(plan, both, "la 3D s'affiche à droite");
    }
}

/// La 3D à l'écran, dessinée sans passer par un PNG (#674), est celle de `view.render`, soleil en
/// cours de réglage compris.
#[test]
fn image_3d_a_l_ecran_comme_view_render() {
    let _g = gpu();
    let dir = Dir::new("image-3d");
    let (mut d, doc, _, _) = app(&dir);
    let lieu = json!({ "lat": 47.0, "lon": 3.0 });
    d.ui_call("site.set_location", lieu).unwrap();
    let tab = json!({ "doc": doc, "view": { "kind": "3d" } });
    d.execute("ui.views.open", tab).unwrap();
    let mut seen = Vec::new();
    for hour in ["08", "18"] {
        let instant = format!("2026-06-21T{hour}:00");
        let step = json!({ "doc": doc, "view_id": "3d", "sun_preview": instant });
        d.ui_call("view.3d.mode", step).unwrap();
        let Some(screen) = frame(&mut d) else { return };
        let render = json!({ "doc": doc, "view": "3d", "width": 800, "height": 600 });
        let out = d.execute("view.render", render).unwrap();
        let png = base64::engine::general_purpose::STANDARD
            .decode(out["png_base64"].as_str().unwrap())
            .unwrap();
        let image = plancraft_render::Image::from_png(&png).unwrap();
        assert!(screen == image.rgba, "{hour} h");
        seen.push(screen);
    }
    assert!(seen[0] != seen[1], "le soleil a tourné");
}

/// REQ-06 : glisser dans l'onglet 3D fait tourner la caméra, sans historique.
#[test]
fn req06_navigation_3d() {
    let _g = gpu();
    let dir = Dir::new("orbite");
    let (mut d, doc, _, _) = app(&dir);
    d.execute(
        "ui.views.open",
        json!({ "doc": doc, "view": { "kind": "3d" } }),
    )
    .unwrap();
    let before = d.execute("view.3d.get", json!({ "doc": doc })).unwrap();
    let history = d.history_len();
    d.pointer(Pointer::Move([400.0, 300.0])).unwrap();
    d.pan_px(100.0, 0.0).unwrap();
    let after = d.execute("view.3d.get", json!({ "doc": doc })).unwrap();
    assert_ne!(before["position"], after["position"], "{after}");
    d.zoom_at(2.0, [400.0, 300.0]).unwrap();
    let zoomed = d.execute("view.3d.get", json!({ "doc": doc })).unwrap();
    assert_ne!(after["position"], zoomed["position"]);
    assert_eq!(d.history_len(), history);
}

/// REQ-09 : deux clics avec l'outil Coupe créent la coupe et l'ouvrent en onglet actif.
#[test]
fn req09_coupe_depuis_le_plan() {
    let _g = gpu();
    let dir = Dir::new("coupe");
    let (mut d, doc, _, _) = app(&dir);
    d.set_tool("section").unwrap();
    click(&mut d, [2000.0, -1000.0]);
    click(&mut d, [2000.0, 1000.0]);
    let out = d.execute("section.list", json!({ "doc": doc })).unwrap();
    let id = out["sections"][0]["id"].clone();
    assert!(id.is_string(), "{out}");
    assert_eq!(active(&mut d, &doc)["left"], id);
}

/// REQ-10 : un clic sur un mur avec l'outil Élévation crée l'élévation de ce mur et l'ouvre.
#[test]
fn req10_elevation_depuis_le_plan() {
    let _g = gpu();
    let dir = Dir::new("elevation");
    let (mut d, doc, _, wall) = app(&dir);
    frame(&mut d);
    d.set_tool("elevation").unwrap();
    click(&mut d, [2000.0, 0.0]);
    let out = d.execute("elevation.list", json!({ "doc": doc })).unwrap();
    let e = &out["elevations"][0];
    assert_eq!(e["wall_id"], json!(wall), "{out}");
    assert_eq!(active(&mut d, &doc)["left"], e["id"]);
}

/// #514 : sur un mur qui borde deux pièces du même côté, l'élévation montre celle où l'on clique.
#[test]
fn t514_elevation_de_la_piece_cliquee() {
    let _g = gpu();
    let dir = Dir::new("elevation-piece");
    let (mut d, doc, level, _) = app(&dir);
    let walls = d
        .execute(
            "wall.create",
            json!({ "doc": doc, "level_id": level, "thickness": 200.0, "closed": true,
                    "points": [[0.0, 3000.0], [6000.0, 3000.0], [6000.0, 7000.0], [0.0, 7000.0]] }),
        )
        .unwrap()["wall_ids"]
        .clone();
    d.execute(
        "wall.create",
        json!({ "doc": doc, "level_id": level, "thickness": 100.0,
                "points": [[4500.0, 3000.0], [4500.0, 7000.0]] }),
    )
    .unwrap();
    let rooms = d
        .execute("room.list", json!({ "doc": doc, "level_id": level }))
        .unwrap();
    let mut shown = Vec::new();
    for x in [1000.0, 5200.0] {
        d.execute(
            "ui.views.open",
            json!({ "doc": doc, "view": { "kind": "plan" } }),
        )
        .unwrap();
        d.execute("view.fit", json!({ "doc": doc })).ok();
        frame(&mut d);
        d.set_tool("elevation").unwrap();
        click(&mut d, [x, 3060.0]);
        let out = d.execute("elevation.list", json!({ "doc": doc })).unwrap();
        let e = out["elevations"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()
            .clone();
        assert_eq!(e["wall_id"], walls[0], "{out}");
        shown.push(e["room_id"].clone());
    }
    assert_ne!(shown[0], shown[1], "{rooms}");
    assert!(shown.iter().all(Value::is_string));
}

/// #605 : avec l'outil Façade, un clic sur un mur montre son dehors, même cliqué du côté de la
/// pièce ; la case « Les quatre façades » les crée toutes.
#[test]
fn t605_facade_depuis_le_plan() {
    let _g = gpu();
    let dir = Dir::new("facade");
    let (mut d, doc, level, wall) = app(&dir);
    d.execute(
        "wall.create",
        json!({ "doc": doc, "level_id": level, "points": [[0, 3000], [4000, 3000]], "thickness": 200 }),
    )
    .unwrap();
    frame(&mut d);
    d.set_tool("facade").unwrap();
    let shown: Vec<String> = d
        .command_bar()
        .unwrap()
        .fields
        .iter()
        .map(|f| f.name.clone())
        .collect();
    assert!(shown.contains(&"all_facades".to_owned()), "{shown:?}");
    assert!(!shown.contains(&"kind".to_owned()), "{shown:?}");
    click(&mut d, [2000.0, 40.0]);
    let list = |d: &mut plancraft_desktop::Desktop| {
        d.execute("elevation.list", json!({ "doc": doc })).unwrap()["elevations"].clone()
    };
    let e = list(&mut d)[0].clone();
    assert_eq!(
        (&e["kind"], &e["name"]),
        (&json!("facade"), &json!("Façade sud")),
        "{wall}"
    );
    assert_eq!(e["azimuth"], 180.0);
    assert_eq!(active(&mut d, &doc)["left"], e["id"]);
    d.execute(
        "ui.views.open",
        json!({ "doc": doc, "view": { "kind": "plan" } }),
    )
    .unwrap();
    d.set_tool("facade").unwrap();
    d.set_tool_param("all_facades", json!(true)).unwrap();
    click(&mut d, [2000.0, 3000.0]);
    assert_eq!(list(&mut d).as_array().unwrap().len(), 5);
}

/// REQ-11, REQ-12 : la coupe affichée se redessine après une écriture ; supprimée, son
/// onglet se ferme et le plan revient.
#[test]
fn req11_req12_mise_a_jour() {
    let _g = gpu();
    let dir = Dir::new("maj");
    let (mut d, doc, level, wall) = app(&dir);
    let section = d
        .execute(
            "section.create",
            json!({ "doc": doc, "level_id": level, "line": [[2000, -1000], [2000, 1000]], "look": "left" }),
        )
        .unwrap()["view_id"]
        .clone();
    d.execute(
        "ui.views.open",
        json!({ "doc": doc, "view": { "kind": "section", "id": section } }),
    )
    .unwrap();
    let before = frame(&mut d);
    d.execute(
        "wall.update",
        json!({ "doc": doc, "wall_id": wall, "height": 3500 }),
    )
    .unwrap();
    if let (Some(a), Some(b)) = (before, frame(&mut d)) {
        assert_ne!(a, b, "coupe redessinée");
    }
    d.execute("section.delete", json!({ "doc": doc, "view_id": section }))
        .unwrap();
    assert_eq!(active(&mut d, &doc)["left"], "plan");
    assert_eq!(d.panes().len(), 1);
}

/// Raccourcis : Ctrl+Tab passe à l'onglet suivant, Ctrl+W ferme l'onglet actif sauf le plan,
/// Ctrl+\ partage la zone.
#[test]
fn raccourcis_des_onglets() {
    let _g = gpu();
    let dir = Dir::new("raccourcis");
    let (mut d, doc, _, _) = app(&dir);
    d.execute(
        "ui.views.open",
        json!({ "doc": doc, "view": { "kind": "3d" } }),
    )
    .unwrap();
    d.view_shortcut("next").unwrap();
    assert_eq!(active(&mut d, &doc)["left"], "plan");
    // Sur le plan, une autre vue ouverte : rien ne se ferme, ni l'onglet ni le projet.
    assert!(!d.close_tab().unwrap());
    d.view_shortcut("next").unwrap();
    assert_eq!(active(&mut d, &doc)["left"], "3d");
    // Partage depuis la 3D : le plan à gauche, la 3D à droite.
    d.view_shortcut("split").unwrap();
    let panes = d.panes();
    assert_eq!(panes.len(), 2);
    assert_eq!(panes[1].tab.tab_id, "3d");
    d.view_shortcut("split").unwrap();
    d.view_shortcut("next").unwrap();
    assert!(!d.close_tab().unwrap());
    let l = d.execute("ui.views.list", json!({ "doc": doc })).unwrap();
    assert_eq!(l["tabs"].as_array().unwrap().len(), 1, "{l}");
    // Il ne reste que le plan : au tour du projet.
    assert!(d.close_tab().unwrap());
}

/// S24.24 : outils de la vue 3D. Bande du soleil sous la vue, visite aux flèches, image HD.
#[test]
fn s24_24_outils_de_la_vue_3d() {
    let dir = Dir::new("outils-3d");
    let (mut d, doc, ..) = app(&dir);
    let plan_only = d.band_height();
    assert!(d.views_state()["view3d"].is_null());
    // Une flèche hors de la 3D ne fait pas marcher.
    d.key("ArrowUp").unwrap();
    d.execute(
        "ui.views.open",
        json!({ "doc": doc, "view": { "kind": "3d" } }),
    )
    .unwrap();
    let state = d.views_state()["view3d"].clone();
    assert_eq!(state["mode"], "orbit");
    assert_eq!(state["show_roof"], true);
    assert_eq!(state["located"], false);
    assert!(d.band_height() > plan_only);

    // REQ-05 : Visiter puis flèche haut, la caméra avance à hauteur d'œil.
    let outside = d.execute("view.3d.get", json!({ "doc": doc })).unwrap();
    let ops = d.status().history_len;
    d.execute("view.3d.mode", json!({ "doc": doc, "mode": "walk" }))
        .unwrap();
    let at = |d: &mut Desktop| d.execute("view.3d.get", json!({ "doc": doc })).unwrap();
    let (start, z) = (at(&mut d), 2);
    d.key("ArrowDown").unwrap();
    let back = at(&mut d);
    assert_ne!(back["position"], start["position"]);
    assert_eq!(back["position"][z], start["position"][z]);
    d.key("ArrowLeft").unwrap();
    let turned = at(&mut d);
    assert_eq!(turned["position"], back["position"]);
    assert_ne!(turned["target"], back["target"]);
    // Sortir de la visite : la vue d'avant, sans rien dans l'historique.
    d.execute("view.3d.mode", json!({ "doc": doc, "mode": "orbit" }))
        .unwrap();
    assert_eq!(at(&mut d), outside);
    assert_eq!(d.status().history_len, ops);

    // Vue partagée, pointeur passé en dernier sur le plan : Visiter donne les flèches à la 3D.
    d.execute(
        "ui.views.open",
        json!({ "doc": doc, "view": { "kind": "plan" } }),
    )
    .unwrap();
    d.execute("ui.views.split", json!({ "doc": doc, "split": true }))
        .unwrap();
    let rect = |d: &Desktop, kind| {
        let p = d.panes().into_iter().find(|p| p.tab.kind == kind).unwrap();
        [p.x as f64 + p.width as f64 / 2.0, 100.0]
    };
    let (plan, view) = (rect(&d, ViewKind::Plan), rect(&d, ViewKind::View3d));
    d.pointer(Pointer::Move(plan)).unwrap();
    assert!(!d.walking_at(view));
    d.execute("view.3d.mode", json!({ "doc": doc, "mode": "walk" }))
        .unwrap();
    assert!(d.walking_at(view) && !d.walking_at(plan));
    let before = at(&mut d);
    d.key("ArrowDown").unwrap();
    assert_ne!(at(&mut d)["position"], before["position"]);
    d.execute("view.3d.mode", json!({ "doc": doc, "mode": "orbit" }))
        .unwrap();

    // REQ-09 : le dialogue Exporter s'ouvre sur une image de la vue 3D, tous niveaux compris,
    // même si le dernier export 3D n'en montrait qu'un.
    d.prepare_hd_image().unwrap();
    let folder = dir.0.join("donnees/export");
    let kept = std::fs::read_dir(folder)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let mut memory: Value = serde_json::from_slice(&std::fs::read(&kept).unwrap()).unwrap();
    let levels = d.execute("level.list", json!({ "doc": doc })).unwrap();
    memory["options"]["png_view"]["level_id"] = levels["levels"][0]["level_id"].clone();
    std::fs::write(&kept, memory.to_string()).unwrap();
    d.prepare_hd_image().unwrap();
    let dialog = d.export_dialog().unwrap();
    assert_eq!(dialog.format.as_deref(), Some("png_view"));
    let png = dialog.formats.iter().find(|f| f.id == "png_view").unwrap();
    let value = |name: &str| {
        png.options
            .iter()
            .find(|o| o.name == name)
            .unwrap()
            .value
            .clone()
    };
    assert_eq!(value("view"), "3d");
    assert_eq!(value("width_px"), 3840);
    assert!(value("level_id").is_null());
}

/// Projet avec un lieu, un mur et le soleil à 8 h ; le premier pas de la bande du soleil est fait.
fn sun_step(dir: &Dir) -> (Desktop, String, String) {
    let (mut d, doc, _, wall) = app(dir);
    d.ui_call("site.set_location", json!({ "lat": 47.32, "lon": 5.0 }))
        .unwrap();
    d.ui_call("sun.set", json!({ "datetime": "2026-06-21T08:00" }))
        .unwrap();
    step(&mut d, &doc, "2026-06-21T08:05");
    (d, doc, wall)
}

fn step(d: &mut Desktop, doc: &str, instant: impl Into<Value>) {
    let input = json!({ "doc": doc, "view_id": "3d", "sun_preview": instant.into() });
    d.ui_call("view.3d.mode", input).unwrap();
}

fn sun(d: &mut Desktop, doc: &str) -> Value {
    d.execute("site.get", json!({ "doc": doc })).unwrap()["sun"].clone()
}

fn preview(d: &mut Desktop, doc: &str) -> Value {
    d.execute("view.3d.get", json!({ "doc": doc })).unwrap()["sun_preview"].clone()
}

fn walls(d: &mut Desktop) -> usize {
    let doc = d.doc().unwrap().to_owned();
    let out = d.execute("wall.list", json!({ "doc": doc })).unwrap();
    out["walls"].as_array().unwrap().len()
}

/// S24.24/REQ-07 : plusieurs pas, une écriture à la fin du geste ; ramené à son départ, rien.
#[test]
fn s24_24_soleil_ecrit_une_fois() {
    let dir = Dir::new("soleil-une-fois");
    let (mut d, doc, _) = sun_step(&dir);
    let before = d.history_len();
    step(&mut d, &doc, "2026-06-21T08:10");
    assert!(sun(&mut d, &doc).to_string().contains("T08:00"));
    assert_eq!(d.history_len(), before);
    step(&mut d, &doc, Value::Null);
    assert!(sun(&mut d, &doc).to_string().contains("T08:10"));
    assert_eq!(d.history_len(), before + 1);
    assert!(preview(&mut d, &doc).is_null());
    // Fin répétée, ou curseur ramené à son départ.
    step(&mut d, &doc, Value::Null);
    step(&mut d, &doc, "2026-06-21T08:15");
    step(&mut d, &doc, "2026-06-21T08:10");
    step(&mut d, &doc, Value::Null);
    assert_eq!(d.history_len(), before + 1);
}

/// Flèche puis Annuler aussitôt : le soleil revient, le mur reste ; Rétablir le remet, et la fin
/// du geste arrivée après coup n'écrit rien.
#[test]
fn s24_24_soleil_puis_annuler() {
    let dir = Dir::new("soleil-annuler");
    let (mut d, doc, _) = sun_step(&dir);
    d.undo().unwrap();
    assert!(sun(&mut d, &doc).to_string().contains("T08:00"));
    assert!(preview(&mut d, &doc).is_null());
    assert_eq!(walls(&mut d), 1);
    let len = d.history_len();
    step(&mut d, &doc, Value::Null);
    assert_eq!(d.history_len(), len);
    d.redo().unwrap();
    assert!(sun(&mut d, &doc).to_string().contains("T08:05"));
    // Un mur dessiné juste après un pas vient après le soleil dans l'historique.
    step(&mut d, &doc, "2026-06-21T09:00");
    let level = d.levels().unwrap()["active"].clone();
    d.execute(
        "wall.create",
        json!({ "doc": doc, "level_id": level, "points": [[0.0, 3000.0], [4000.0, 3000.0]] }),
    )
    .unwrap();
    d.undo().unwrap();
    assert_eq!(walls(&mut d), 1);
    assert!(sun(&mut d, &doc).to_string().contains("T09:00"));
}

/// Flèche puis Enregistrer : le fichier contient l'heure. Flèche puis autre projet : l'heure
/// reste dans le sien, et la fin du geste arrivée après coup est sans effet.
#[test]
fn s24_24_soleil_puis_enregistrer_ou_autre_projet() {
    let dir = Dir::new("soleil-fichier");
    let (mut d, doc, _) = sun_step(&dir);
    let path = dir.0.join("soleil.plancraft");
    let path = path.to_str().unwrap();
    d.save(Some(path)).unwrap();
    assert!(!d.modified());
    step(&mut d, &doc, "2026-06-21T08:30");
    assert!(d.modified(), "le soleil en attente est une modification");
    d.save(None).unwrap();
    step(&mut d, &doc, "2026-06-21T10:00");
    let other = d.new_project("Autre").unwrap();
    d.ui_call("site.set_location", json!({ "lat": 47.32, "lon": 5.0 }))
        .unwrap();
    let len = d.history_len();
    step(&mut d, &doc, "2026-06-21T10:05");
    step(&mut d, &doc, Value::Null);
    assert_eq!(d.history_len(), len);
    assert!(sun(&mut d, &other).is_null());
    d.open(path).unwrap();
    let doc = d.doc().unwrap().to_owned();
    assert!(sun(&mut d, &doc).to_string().contains("T08:30"));
}

/// Cliquer partout dans la 3D de la maison d'exemple ne donne jamais d'erreur : en visite, un mur
/// peint choisit le mur ; une lucarne, sans fiche, ne choisit rien.
#[test]
fn s24_24_cliquer_dans_la_3d() {
    let dir = Dir::new("clic-3d");
    let (mut d, _, _, _) = app(&dir);
    d.open(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/samples/maison-de-ville.plancraft"
    ))
    .unwrap();
    let doc = d.doc().unwrap().to_owned();
    d.execute(
        "ui.views.open",
        json!({ "doc": doc, "view": { "kind": "3d" } }),
    )
    .unwrap();
    for mode in ["orbit", "walk"] {
        d.execute("view.3d.mode", json!({ "doc": doc, "mode": mode }))
            .unwrap();
        let mut walls = 0;
        for x in (50..800).step_by(100) {
            for y in [150.0, 250.0, 300.0, 400.0] {
                d.pointer(Pointer::Click([f64::from(x), y])).unwrap();
                let s = d.execute("selection.get", json!({ "doc": doc })).unwrap();
                walls += usize::from(s.to_string().contains("\"wall\""));
            }
        }
        assert!(walls > 0, "{mode} : aucun mur choisi");
    }
}
