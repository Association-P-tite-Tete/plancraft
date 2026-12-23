//! S24.5 : planchers, trémies et escaliers à la souris, pilotés comme le fait la coquille
//! (pointeur en pixels, clavier, touche Maj).

use std::sync::{Arc, Mutex, MutexGuard};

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
            std::env::temp_dir().join(format!("plancraft-structure-{name}-{}", std::process::id()));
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

/// Application avec un projet ouvert (mode avancé) ; `room` : pièce fermée de 4 × 3 m ;
/// `upper` : un étage au-dessus. `None` sans rendu.
fn app(dir: &Dir, room: bool, upper: bool) -> Option<(Desktop, String, Value)> {
    let env = Arc::new(SystemEnv::with_data_dir(dir.0.join("donnees")));
    let mut d = Desktop::with_adapter(env, "fr", Adapter::Software);
    d.resize(800, 600);
    d.new_project("Structure").unwrap();
    d.set_mode("advanced").unwrap();
    let doc = d.doc().unwrap().to_owned();
    let level = d.levels().unwrap()["active"].clone();
    if room {
        d.execute(
            "wall.create",
            json!({ "doc": doc, "level_id": level, "thickness": 200, "closed": true,
                    "points": [[0.0, 0.0], [4000.0, 0.0], [4000.0, 3000.0], [0.0, 3000.0]] }),
        )
        .unwrap();
    }
    if upper {
        d.execute(
            "level.create",
            json!({ "doc": doc, "name": "R+1", "kind": "storey", "storey_height": 2700.0,
                    "floor_thickness": 220.0 }),
        )
        .unwrap();
    }
    d.execute(
        "view.zoom_to",
        json!({ "doc": doc, "bbox": [[-1000.0, -1000.0], [6000.0, 5000.0]] }),
    )
    .ok();
    d.execute("view.fit", json!({ "doc": doc })).ok();
    if let Err(e) = d.frame() {
        assert!(
            e.code == "render_unavailable" && std::env::var_os("PLANCRAFT_REQUIRE_GPU").is_none(),
            "rendu : {e:?}"
        );
        return None;
    }
    Some((d, doc, level))
}

fn try_click(d: &mut Desktop, world: [f64; 2]) -> Result<(), plancraft_desktop::UiError> {
    let px = d.to_screen(world).unwrap();
    d.pointer(Pointer::Move(px))?;
    d.pointer(Pointer::Click(px))
}

fn click(d: &mut Desktop, world: [f64; 2]) {
    try_click(d, world).unwrap();
}

fn hover(d: &mut Desktop, world: [f64; 2]) {
    let px = d.to_screen(world).unwrap();
    d.pointer(Pointer::Move(px)).unwrap();
}

fn slabs(d: &mut Desktop, doc: &str) -> Vec<Value> {
    d.execute("slab.list", json!({ "doc": doc })).unwrap()["slabs"]
        .as_array()
        .unwrap()
        .clone()
}

/// REQ-02, REQ-04 : Maj+clic dans la pièce de 4 × 3 m avec l'outil Plancher crée un plancher
/// sur son contour, en une opération ; sans Maj, quatre clics et la fermeture font de même.
#[test]
fn req02_req04_plancher_par_le_contour_d_une_piece() {
    let _g = gpu();
    let dir = Dir::new("contour");
    let Some((mut d, doc, level)) = app(&dir, true, false) else {
        return;
    };
    d.set_tool("slab").unwrap();
    assert_eq!(
        d.command_bar().unwrap().hint.as_deref(),
        Some("structure-hint-shift")
    );
    let before_slabs = slabs(&mut d, &doc).len();
    let before = d.history_len();
    d.set_shift(true);
    click(&mut d, [2000.0, 1500.0]);
    d.set_shift(false);
    let all = slabs(&mut d, &doc);
    assert_eq!(all.len(), before_slabs + 1, "{all:?}");
    assert_eq!(d.history_len(), before + 1);
    let added = all.last().unwrap();
    assert_eq!(added["level_id"], level);
    assert_eq!(d.status().tool, "slab", "outil gardé");

    // Contour tracé point par point (REQ-04).
    for p in [
        [5000.0, 0.0],
        [6000.0, 0.0],
        [6000.0, 1000.0],
        [5000.0, 1000.0],
        [5000.0, 0.0],
    ] {
        click(&mut d, p);
    }
    assert_eq!(slabs(&mut d, &doc).len(), before_slabs + 2);
}

/// REQ-03 : Maj+clic hors de toute pièce : `structure-no-room`, aucun appel.
#[test]
fn req03_aucune_piece() {
    let _g = gpu();
    let dir = Dir::new("sans-piece");
    let Some((mut d, _, _)) = app(&dir, true, false) else {
        return;
    };
    d.set_tool("slab").unwrap();
    let before = d.history_len();
    d.set_shift(true);
    let e = try_click(&mut d, [5500.0, 1500.0]).unwrap_err();
    assert_eq!(e.code, "structure_no_room");
    assert!(
        e.message.starts_with("Aucune pièce fermée"),
        "{}",
        e.message
    );
    assert_eq!(d.history_len(), before);
}

/// REQ-05 : outil Trémie, usage « escalier » (`stairs`) choisi dans la barre.
#[test]
fn req05_tremie_usage_choisi() {
    let _g = gpu();
    let dir = Dir::new("tremie");
    let Some((mut d, doc, level)) = app(&dir, false, false) else {
        return;
    };
    d.execute(
        "slab.create",
        json!({ "doc": doc, "level_id": level,
                "polygon": [[0.0, 0.0], [4000.0, 0.0], [4000.0, 3000.0], [0.0, 3000.0]] }),
    )
    .unwrap();
    d.set_tool("shaft").unwrap();
    d.set_tool_param("usage", json!("stairs")).unwrap();
    for p in [
        [1000.0, 1000.0],
        [2000.0, 1000.0],
        [2000.0, 2000.0],
        [1000.0, 2000.0],
        [1000.0, 1000.0],
    ] {
        click(&mut d, p);
    }
    let out = d
        .execute("slab_opening.list", json!({ "doc": doc }))
        .unwrap();
    let o = &out["openings"][0];
    assert_eq!(o["usage"], "stairs", "{out}");
}

/// REQ-06, REQ-07, REQ-08 : escalier du niveau actif au niveau supérieur, origine au premier
/// point et direction vers le second ; pendant l'aperçu, la barre montre la hauteur de marche
/// de `stair.check`.
#[test]
fn req06_req07_req08_escalier() {
    let _g = gpu();
    let dir = Dir::new("escalier");
    let Some((mut d, doc, level)) = app(&dir, false, true) else {
        return;
    };
    let levels = d.execute("level.list", json!({ "doc": doc })).unwrap();
    let upper = levels["levels"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["level_id"] != level)
        .unwrap()["level_id"]
        .clone();
    d.set_tool("stair").unwrap();
    let got = d.execute("tool.get", json!({})).unwrap();
    assert_eq!(got["params"]["from_level_id"], level, "{got}");
    assert_eq!(got["params"]["to_level_id"], upper, "{got}");

    click(&mut d, [0.0, 0.0]);
    hover(&mut d, [0.0, 3000.0]);
    let check = d.stair_check().expect("contrôle en aperçu").clone();
    let riser = check["riser_height"].as_f64().unwrap();
    let bar = d.command_bar().unwrap();
    assert!(
        bar.note.as_deref().unwrap().starts_with("Marche"),
        "{bar:?}"
    );

    click(&mut d, [0.0, 3000.0]);
    let out = d.execute("stair.list", json!({ "doc": doc })).unwrap();
    let s = &out["stairs"][0];
    let o = &s["stair"]["origin"];
    assert!(
        o[0].as_f64().unwrap().abs() < 1e-6 && o[1].as_f64().unwrap().abs() < 1e-6,
        "{out}"
    );
    assert!((s["stair"]["direction_deg"].as_f64().unwrap() - 90.0).abs() < 1e-6);
    assert_eq!(s["computed"]["riser_height"].as_f64().unwrap(), riser);
    assert!(d.stair_check().is_none(), "aperçu effacé après la pose");
}

/// REQ-09 : escalier hors règle (hauteur de marche trop grande) : avertissement, pose possible.
#[test]
fn req09_escalier_hors_regle() {
    let _g = gpu();
    let dir = Dir::new("hors-regle");
    let Some((mut d, doc, _)) = app(&dir, false, true) else {
        return;
    };
    d.set_tool("stair").unwrap();
    d.set_tool_param("risers", json!(13)).unwrap();
    click(&mut d, [0.0, 0.0]);
    hover(&mut d, [3000.0, 0.0]);
    assert!(d.command_bar().unwrap().warning, "{:?}", d.stair_check());
    click(&mut d, [3000.0, 0.0]);
    let out = d.execute("stair.list", json!({ "doc": doc })).unwrap();
    assert_eq!(out["stairs"].as_array().unwrap().len(), 1);
}

/// REQ-14 : niveau actif le plus haut : `structure-no-upper-level`, aucun appel.
#[test]
fn req14_sans_niveau_superieur() {
    let _g = gpu();
    let dir = Dir::new("dernier");
    let Some((mut d, _, _)) = app(&dir, false, false) else {
        return;
    };
    d.set_tool("stair").unwrap();
    let before = d.history_len();
    let e = try_click(&mut d, [0.0, 0.0]).unwrap_err();
    assert_eq!(e.code, "structure_no_upper_level");
    assert_eq!(d.history_len(), before);
}

fn one(d: &mut Desktop, command: &str, doc: &str, list: &str) -> Value {
    let out = d.execute(command, json!({ "doc": doc })).unwrap();
    let all = out[list].as_array().unwrap().clone();
    assert_eq!(all.len(), 1, "{out}");
    all[0].clone()
}

/// REQ-01 : les six outils du métier Structure et leur geste.
#[test]
fn req01_outils_et_gestes() {
    use plancraft_commands::tools::{Gesture, TOOLS};
    for (command, gesture) in [
        ("slab.create", Gesture::Polygon),
        ("slab_opening.create", Gesture::Polygon),
        ("dropceiling.create", Gesture::Polygon),
        ("boxing.create", Gesture::Polyline),
        ("stair.create", Gesture::Segment),
        ("railing.create", Gesture::Polyline),
    ] {
        let t = TOOLS.iter().find(|t| t.command == command).unwrap();
        assert_eq!((t.trade, t.gesture), ("structure", gesture), "{command}");
    }
}

/// REQ-10, REQ-02 : faux plafond par contour, puis sur le contour d'une pièce, à la hauteur de
/// la barre.
#[test]
fn req10_faux_plafond() {
    let _g = gpu();
    let dir = Dir::new("faux-plafond");
    let Some((mut d, doc, _)) = app(&dir, true, false) else {
        return;
    };
    d.set_tool("dropceiling").unwrap();
    d.set_tool_param("height", json!("2300 mm")).unwrap();
    let before = d.history_len();
    d.set_shift(true);
    click(&mut d, [2000.0, 1500.0]);
    d.set_shift(false);
    assert_eq!(d.history_len(), before + 1);
    let c = one(&mut d, "dropceiling.list", &doc, "ceilings");
    assert!(c.to_string().contains("2300"), "{c}");
    d.undo().unwrap();
    for p in [
        [500.0, 500.0],
        [2500.0, 500.0],
        [2500.0, 2500.0],
        [500.0, 2500.0],
        [500.0, 500.0],
    ] {
        click(&mut d, p);
    }
    one(&mut d, "dropceiling.list", &doc, "ceilings");
}

/// REQ-11 : coffrage par deux points, section et appui choisis dans la barre.
#[test]
fn req11_coffrage() {
    let _g = gpu();
    let dir = Dir::new("coffrage");
    let Some((mut d, doc, _)) = app(&dir, false, false) else {
        return;
    };
    d.set_tool("boxing").unwrap();
    let bar = d.command_bar().unwrap();
    assert!(bar.lengths.contains(&"section.width".to_owned()), "{bar:?}");
    d.set_tool_param("section.width", json!("30 cm")).unwrap();
    d.set_tool_param("against", json!("ceiling")).unwrap();
    click(&mut d, [0.0, 0.0]);
    click(&mut d, [3000.0, 0.0]);
    d.key("Enter").unwrap();
    let b = one(&mut d, "boxing.list", &doc, "boxings");
    let s = b.to_string();
    assert!(
        s.contains("300.0") && s.contains("200.0") && s.contains("ceiling"),
        "{s}"
    );
}

/// REQ-12 : garde-corps par trois points et Entrée, hauteur et remplissage choisis.
#[test]
fn req12_garde_corps() {
    let _g = gpu();
    let dir = Dir::new("garde-corps");
    let Some((mut d, doc, _)) = app(&dir, false, false) else {
        return;
    };
    d.set_tool("railing").unwrap();
    d.set_tool_param("height_mm", json!("1,1 m")).unwrap();
    // Un nombre imposé remplace l'entraxe ; l'effacer rend l'entraxe de l'outil.
    d.set_tool_param("infill.count", json!("12")).unwrap();
    let infill =
        |d: &mut Desktop| d.execute("tool.get", json!({})).unwrap()["params"]["infill"].clone();
    assert_eq!(infill(&mut d), json!({ "type": "balusters", "count": 12 }));
    d.set_tool_param("infill.count", json!("")).unwrap();
    assert_eq!(
        infill(&mut d),
        json!({ "type": "balusters", "spacing": 110.0 })
    );
    d.set_tool_param("infill.type", json!("rails")).unwrap();
    let before = d.history_len();
    for p in [[0.0, 0.0], [3000.0, 0.0], [3000.0, 2000.0]] {
        click(&mut d, p);
    }
    d.key("Enter").unwrap();
    assert_eq!(d.history_len(), before + 1);
    let r = one(&mut d, "railing.list", &doc, "railings");
    assert_eq!(r["railing"]["points"].as_array().unwrap().len(), 3);
    assert_eq!(r["railing"]["height"], 1100.0);
    assert_eq!(r["railing"]["infill"]["type"], "rails");
}

/// REQ-13 : Maj+clic près du bord d'une trémie : ce bord devient le garde-corps ; loin de tout
/// bord, refus sans appel.
#[test]
fn req13_garde_corps_sur_tremie() {
    let _g = gpu();
    let dir = Dir::new("bord-tremie");
    let Some((mut d, doc, level)) = app(&dir, false, false) else {
        return;
    };
    let ring = [[0.0, 0.0], [4000.0, 0.0], [4000.0, 3000.0], [0.0, 3000.0]];
    d.execute(
        "slab.create",
        json!({ "doc": doc, "level_id": level, "polygon": ring }),
    )
    .unwrap();
    d.execute(
        "slab_opening.create",
        json!({ "doc": doc, "level_id": level, "usage": "stairs",
                "polygon": [[1000.0, 1000.0], [2500.0, 1000.0], [2500.0, 2000.0], [1000.0, 2000.0]] }),
    )
    .unwrap();
    d.set_tool("railing").unwrap();
    assert_eq!(
        d.command_bar().unwrap().hint.as_deref(),
        Some("structure-hint-shift-edge")
    );
    let before = d.history_len();
    d.set_shift(true);
    let e = try_click(&mut d, [3500.0, 2800.0]).unwrap_err();
    assert_eq!(e.code, "structure_no_opening_edge");
    assert_eq!(d.history_len(), before);
    click(&mut d, [1700.0, 1010.0]);
    d.set_shift(false);
    assert_eq!(d.history_len(), before + 1);
    let r = one(&mut d, "railing.list", &doc, "railings");
    assert_eq!(
        r["railing"]["points"],
        json!([[1000.0, 1000.0], [2500.0, 1000.0]])
    );
}
