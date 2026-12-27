//! S24.4 : ouvertures posées à la souris, pilotées comme le fait la coquille (pointeur en
//! pixels, clavier).

use std::sync::{Arc, Mutex, MutexGuard};

use plancraft_commands::SystemEnv;
use plancraft_desktop::handles::HandleKind;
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
        let d = std::env::temp_dir().join(format!(
            "plancraft-ouvertures-{name}-{}",
            std::process::id()
        ));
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

/// Application avec un projet ouvert (mode avancé), les murs `walls` tracés et la vue dessinée.
/// `None` sans rendu (pas d'interface graphique) : le pointage n'est pas possible.
fn app(dir: &Dir, walls: &[[[f64; 2]; 2]]) -> Option<(Desktop, String)> {
    let env = Arc::new(SystemEnv::with_data_dir(dir.0.join("donnees")));
    let mut d = Desktop::with_adapter(env, "fr", Adapter::Software);
    d.resize(800, 600);
    d.new_project("Ouvertures").unwrap();
    d.set_mode("advanced").unwrap();
    let doc = d.doc().unwrap().to_owned();
    let level = d.levels().unwrap()["active"].clone();
    for w in walls {
        d.execute(
            "wall.create",
            json!({ "doc": doc, "level_id": level, "points": w, "thickness": 200 }),
        )
        .unwrap();
    }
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

const WALL: [[f64; 2]; 2] = [[0.0, 0.0], [4000.0, 0.0]];

fn hover(d: &mut Desktop, world: [f64; 2]) {
    let px = d.to_screen(world).unwrap();
    d.pointer(Pointer::Move(px)).unwrap();
}

fn try_click(d: &mut Desktop, world: [f64; 2]) -> Result<(), plancraft_desktop::UiError> {
    let px = d.to_screen(world).unwrap();
    d.pointer(Pointer::Move(px))?;
    d.pointer(Pointer::Click(px))
}

fn click(d: &mut Desktop, world: [f64; 2]) {
    try_click(d, world).unwrap();
}

fn openings(d: &mut Desktop, doc: &str) -> Vec<Value> {
    d.execute("opening.list", json!({ "doc": doc })).unwrap()["openings"]
        .as_array()
        .unwrap()
        .clone()
}

fn near(v: &Value, x: f64) -> bool {
    (v.as_f64().unwrap() - x).abs() < 1.0
}

/// REQ-02, REQ-03 : curseur à 1 200 mm du départ d'un mur de 4 000 mm avec une porte de 830 :
/// aperçu coté 785 et 2 385 ; le clic pose la porte à 785 mm, en une opération.
#[test]
fn req02_req03_apercu_et_pose() {
    let _g = gpu();
    let dir = Dir::new("pose");
    let Some((mut d, doc)) = app(&dir, &[WALL]) else {
        return;
    };
    d.set_tool("door").unwrap();
    hover(&mut d, [1200.0, 0.0]);
    let p = d.opening_preview().expect("aperçu sur le mur").clone();
    let [a, b] = p.drawing.distances();
    assert!(
        (a - 785.0).abs() < 1.0 && (b - 2385.0).abs() < 1.0,
        "{a} {b}"
    );
    assert!(p.error.is_none());
    assert_eq!(p.input["width"], 830.0);
    let (strokes, _) = d.opening_strokes(1.0).unwrap();
    assert!(strokes.len() > 4, "contour, arc et cotes");
    let before = d.history_len();
    click(&mut d, [1200.0, 0.0]);
    let o = openings(&mut d, &doc);
    assert_eq!(o.len(), 1);
    assert!(near(&o[0]["offset"], 785.0), "{}", o[0]);
    assert_eq!(o[0]["width"], 830.0);
    assert_eq!(d.history_len(), before + 1);
}

/// REQ-04 : distance tapée depuis l'extrémité la plus proche du curseur, dans l'unité du projet
/// (gabarit français : centimètres, « 50 » = 500 mm).
#[test]
fn req04_position_tapee() {
    let _g = gpu();
    let dir = Dir::new("tapee");
    let Some((mut d, doc)) = app(&dir, &[WALL]) else {
        return;
    };
    d.set_tool("door").unwrap();
    hover(&mut d, [1000.0, 0.0]);
    for k in ["5", "0", "Enter"] {
        d.key(k).unwrap();
    }
    hover(&mut d, [3500.0, 0.0]);
    for k in ["5", "0", "Enter"] {
        d.key(k).unwrap();
    }
    let mut off: Vec<f64> = openings(&mut d, &doc)
        .iter()
        .map(|o| o["offset"].as_f64().unwrap())
        .collect();
    off.sort_by(f64::total_cmp);
    assert_eq!(off, [500.0, 4000.0 - 500.0 - 830.0]);
}

/// REQ-05 : fenêtre de 1 200 mm sur un mur de 1 000 mm : aperçu en erreur, clic refusé avec le
/// message traduit, sans appel.
#[test]
fn req05_ne_tient_pas() {
    let _g = gpu();
    let dir = Dir::new("tient");
    let Some((mut d, doc)) = app(&dir, &[[[0.0, 0.0], [1000.0, 0.0]]]) else {
        return;
    };
    d.set_tool("window").unwrap();
    d.set_tool_param("width", json!(1200.0)).unwrap();
    hover(&mut d, [700.0, 0.0]);
    let p = d.opening_preview().expect("aperçu").clone();
    assert!(p.drawing.error);
    assert_eq!(p.error.as_ref().unwrap().code, "opening_out_of_wall");
    let before = d.history_len();
    let e = try_click(&mut d, [700.0, 0.0]).unwrap_err();
    assert_eq!(e.code, "opening_out_of_wall");
    assert!(!e.message.is_empty() && !e.message.contains("opening_out_of_wall"));
    assert_eq!(d.history_len(), before);
    assert!(openings(&mut d, &doc).is_empty());
}

/// REQ-06, REQ-07 : F inverse le sens, G la main, dans l'appel.
#[test]
fn req06_req07_sens_et_main() {
    let _g = gpu();
    let dir = Dir::new("sens");
    let Some((mut d, doc)) = app(&dir, &[WALL]) else {
        return;
    };
    d.set_tool("door").unwrap();
    hover(&mut d, [2000.0, 0.0]);
    d.key("f").unwrap();
    d.key("g").unwrap();
    assert_eq!(d.opening_preview().unwrap().input["opens_to"], "right");
    click(&mut d, [2000.0, 0.0]);
    let o = &openings(&mut d, &doc)[0];
    assert_eq!(o["opens_to"], "right");
    assert_eq!(o["hinge_side"], "end");
}

/// REQ-08 à REQ-10 : poignées d'une porte sélectionnée ; glisser la poignée de position = un
/// seul `opening.update` ; cliquer la poignée de sens l'inverse.
#[test]
fn req08_req09_req10_poignees() {
    let _g = gpu();
    let dir = Dir::new("poignees");
    let Some((mut d, doc)) = app(&dir, &[WALL]) else {
        return;
    };
    d.set_tool("door").unwrap();
    click(&mut d, [1415.0, 0.0]);
    let id = openings(&mut d, &doc)[0]["opening_id"].clone();
    d.set_tool("select").unwrap();
    d.execute(
        "selection.set",
        json!({ "doc": doc, "object_ids": [id], "mode": "replace" }),
    )
    .unwrap();
    let handles = d.selection_handles();
    assert_eq!(handles.len(), 5);
    let slide = handles
        .iter()
        .find(|h| h.role.as_deref() == Some("slide"))
        .unwrap()
        .clone();
    let before = d.history_len();
    let at = d.to_screen(slide.point).unwrap();
    d.begin_handle(slide, at).unwrap();
    let to = d.to_screen([1715.0, 0.0]).unwrap();
    d.pointer(Pointer::Move(to)).unwrap();
    assert_eq!(d.history_len(), before, "rien avant le relâchement");
    d.pointer(Pointer::Click(to)).unwrap();
    assert!(near(&openings(&mut d, &doc)[0]["offset"], 1300.0));
    assert_eq!(d.history_len(), before + 1);
    d.undo().unwrap();
    assert!(near(&openings(&mut d, &doc)[0]["offset"], 1000.0));

    let swing = d
        .selection_handles()
        .into_iter()
        .find(|h| h.role.as_deref() == Some("swing"))
        .unwrap();
    assert_eq!(swing.kind, HandleKind::Toggle);
    let at = d.to_screen(swing.point).unwrap();
    d.begin_handle(swing, at).unwrap();
    assert_eq!(openings(&mut d, &doc)[0]["opens_to"], "right");
}

/// REQ-11 : la niche se creuse dans la face du mur du côté du curseur.
#[test]
fn req11_niche_face_du_curseur() {
    let _g = gpu();
    let dir = Dir::new("niche");
    let Some((mut d, doc)) = app(&dir, &[WALL]) else {
        return;
    };
    d.set_tool("niche").unwrap();
    click(&mut d, [1000.0, 60.0]);
    click(&mut d, [3000.0, -60.0]);
    let out = d.execute("niche.list", json!({ "doc": doc })).unwrap();
    let mut sides: Vec<(f64, String)> = out["niches"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| {
            (
                n["offset"].as_f64().unwrap(),
                n["side"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    sides.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert_eq!(sides[0].1, "left", "{out}");
    assert_eq!(sides[1].1, "right", "{out}");
}

/// REQ-12 : trois clics sur trois murs, trois portes, outil toujours actif.
#[test]
fn req12_repetition() {
    let _g = gpu();
    let dir = Dir::new("repetition");
    let walls = [
        [[0.0, 0.0], [4000.0, 0.0]],
        [[0.0, 2000.0], [4000.0, 2000.0]],
        [[0.0, 4000.0], [4000.0, 4000.0]],
    ];
    let Some((mut d, doc)) = app(&dir, &walls) else {
        return;
    };
    d.set_tool("door").unwrap();
    for y in [0.0, 2000.0, 4000.0] {
        click(&mut d, [2000.0, y]);
    }
    assert_eq!(openings(&mut d, &doc).len(), 3);
    assert_eq!(d.status().tool, "door");
}

/// Une porte se pose aussi sur une cloison, avec son aperçu.
#[test]
fn porte_sur_une_cloison() {
    let _g = gpu();
    let dir = Dir::new("cloison");
    let Some((mut d, doc)) = app(&dir, &[WALL]) else {
        return;
    };
    let level = d.levels().unwrap()["active"].clone();
    d.execute(
        "partition.create",
        json!({ "doc": doc, "level_id": level, "points": [[2000.0, 100.0], [2000.0, 3000.0]] }),
    )
    .unwrap();
    d.frame().unwrap();
    d.set_tool("door").unwrap();
    hover(&mut d, [2000.0, 1500.0]);
    assert!(d.opening_preview().is_some());
    try_click(&mut d, [2000.0, 1500.0]).unwrap();
    assert_eq!(openings(&mut d, &doc).len(), 1);
}

/// Échap range l'outil : l'aperçu ne reste pas dessiné sur l'ouverture posée.
#[test]
fn echap_efface_l_apercu() {
    let _g = gpu();
    let dir = Dir::new("echap");
    let Some((mut d, doc)) = app(&dir, &[WALL]) else {
        return;
    };
    d.set_tool("window").unwrap();
    hover(&mut d, [1200.0, 0.0]);
    try_click(&mut d, [1200.0, 0.0]).unwrap();
    assert_eq!(openings(&mut d, &doc).len(), 1);
    assert!(d.opening_preview().is_some());
    d.key("Escape").unwrap();
    assert!(d.opening_preview().is_none());
    assert!(d.opening_strokes(1.0).is_none());
}

/// Une fenêtre ou une porte s'ouvre vers la pièce, que le contour soit tracé dans un sens ou dans
/// l'autre ; F retourne le sens affiché ; la pose reprend l'aperçu.
#[test]
fn la_menuiserie_s_ouvre_vers_la_piece() {
    let _g = gpu();
    let (a, b, c, e) = ([0.0, 0.0], [4000.0, 0.0], [4000.0, 3000.0], [0.0, 3000.0]);
    for (name, walls, inside, outside) in [
        ("piece-g", [[a, b], [b, c], [c, e], [e, a]], "left", "right"),
        ("piece-d", [[b, a], [a, e], [e, c], [c, b]], "right", "left"),
    ] {
        for tool in ["window", "door", "frenchdoor"] {
            let dir = Dir::new(&format!("{name}-{tool}"));
            let Some((mut d, doc)) = app(&dir, &walls) else {
                return;
            };
            d.set_tool(tool).unwrap();
            for (x, key, side) in [(900.0, None, inside), (2900.0, Some("f"), outside)] {
                hover(&mut d, [x, 0.0]);
                if let Some(k) = key {
                    d.key(k).unwrap();
                }
                let shown = d.opening_preview().unwrap().clone();
                assert_eq!(shown.input["opens_to"], side, "{name} {tool} {x}");
                assert_eq!(shown.drawing.leaf.unwrap().0, side == "left");
                let before = openings(&mut d, &doc);
                click(&mut d, [x, 0.0]);
                let placed = openings(&mut d, &doc)
                    .into_iter()
                    .find(|o| !before.contains(o))
                    .unwrap();
                assert_eq!(placed["opens_to"], side, "{name} {tool} {x}");
            }
        }
    }
}

/// Sans pièce, ou entre deux pièces, l'ouvrant garde le sens par défaut ; un sens choisi dans la
/// barre ou donné à la commande n'est jamais changé.
#[test]
fn le_sens_choisi_ou_par_defaut_reste() {
    let _g = gpu();
    let dir = Dir::new("sens");
    let Some((mut d, doc)) = app(&dir, &[WALL]) else {
        return;
    };
    d.set_tool("window").unwrap();
    click(&mut d, [2000.0, 0.0]);
    assert_eq!(openings(&mut d, &doc)[0]["opens_to"], "left");

    let (a, b, c, e) = ([0.0, 0.0], [4000.0, 0.0], [4000.0, 3000.0], [0.0, 3000.0]);
    let split = [[2000.0, 0.0], [2000.0, 3000.0]];
    let dir = Dir::new("sens-cloison");
    let Some((mut d, doc)) = app(&dir, &[[b, a], [a, e], [e, c], [c, b], split]) else {
        return;
    };
    let level = d.levels().unwrap()["active"].clone();
    let rooms = d
        .execute("room.list", json!({ "doc": doc, "level_id": level }))
        .unwrap();
    assert_eq!(rooms["rooms"].as_array().unwrap().len(), 2, "{rooms}");
    d.set_tool("door").unwrap();
    click(&mut d, [2000.0, 1500.0]);
    assert_eq!(openings(&mut d, &doc)[0]["opens_to"], "left");

    // Appel direct sur le mur du bas, tracé avec la pièce à sa droite.
    let wall = d.execute("wall.list", json!({ "doc": doc })).unwrap()["walls"]
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["start"] == json!([4000.0, 0.0]) && w["end"] == json!([0.0, 0.0]))
        .unwrap()["wall_id"]
        .clone();
    for (offset, side, stored) in [(300.0, None, "left"), (2600.0, Some("left"), "left")] {
        let mut input = json!({ "doc": doc, "wall_id": wall, "offset": offset,
            "width": 600, "height": 1150, "kind": "double" });
        if let Some(side) = side {
            input["opens_to"] = json!(side);
        }
        let id = d.execute("window.place", input).unwrap()["opening_id"].clone();
        let o = openings(&mut d, &doc)
            .into_iter()
            .find(|o| o["opening_id"] == id)
            .unwrap();
        assert_eq!(o["opens_to"], stored);
    }
}
