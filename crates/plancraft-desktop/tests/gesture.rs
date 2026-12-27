//! S24.1 : gestes génériques des outils déclarés au registre, pilotés comme le fait la coquille
//! (pointeur en pixels, clavier).

use std::sync::{Arc, Mutex, MutexGuard};

use plancraft_commands::SystemEnv;
use plancraft_desktop::gesture::{GestureTool, Input, Step};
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
        let d = std::env::temp_dir().join(format!("plancraft-geste-{name}-{}", std::process::id()));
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

/// Application avec un projet ouvert, mode avancé (tous les outils), vue dessinée une fois.
fn app(dir: &Dir) -> (Desktop, String, Value) {
    let env = Arc::new(SystemEnv::with_data_dir(dir.0.join("donnees")));
    let mut d = Desktop::with_adapter(env, "fr", Adapter::Software);
    d.resize(800, 600);
    d.new_project("Gestes").unwrap();
    d.set_mode("advanced").unwrap();
    let doc = d.doc().unwrap().to_owned();
    let level = d.levels().unwrap()["active"].clone();
    (d, doc, level)
}

fn draw(d: &mut Desktop) {
    if let Err(e) = d.frame() {
        assert!(
            e.code == "render_unavailable" && std::env::var_os("PLANCRAFT_REQUIRE_GPU").is_none(),
            "rendu : {e:?}"
        );
    }
}

/// Clic au point `world` du projet (mm).
fn click(d: &mut Desktop, world: [f64; 2]) {
    let px = d.to_screen(world).unwrap();
    d.pointer(Pointer::Move(px)).unwrap();
    d.pointer(Pointer::Click(px)).unwrap();
}

fn try_click(d: &mut Desktop, world: [f64; 2]) -> Result<(), plancraft_desktop::UiError> {
    let px = d.to_screen(world).unwrap();
    d.pointer(Pointer::Move(px))?;
    d.pointer(Pointer::Click(px))
}

fn close(a: &Value, b: [f64; 2]) -> bool {
    (a[0].as_f64().unwrap() - b[0]).abs() < 1.0 && (a[1].as_f64().unwrap() - b[1]).abs() < 1.0
}

/// REQ-03 : un clic avec l'outil Prise appelle `elec.place` avec le point cliqué, en mm.
#[test]
fn req03_point() {
    let _g = gpu();
    let dir = Dir::new("point");
    let (mut d, doc, level) = app(&dir);
    d.set_tool("outlet").unwrap();
    assert_eq!(
        d.execute("tool.get", json!({})).unwrap()["gesture"],
        "point"
    );
    click(&mut d, [1000.0, 2000.0]);
    let out = d
        .execute("elec.list", json!({ "doc": doc, "level_id": level }))
        .unwrap();
    let devices = out["devices"].as_array().unwrap();
    assert_eq!(devices.len(), 1);
    assert_eq!(devices[0]["kind"], "socket");
    assert!(close(&devices[0]["point"], [1000.0, 2000.0]), "{out}");
    assert_eq!(
        d.status().tool,
        "outlet",
        "outil gardé pour la pose suivante"
    );
}

/// REQ-04, REQ-05 : un clic sur un mur pose la porte à la position cliquée le long du mur ; un
/// clic dans le vide affiche `gesture-host-missing` sans rien changer.
#[test]
fn req04_req05_hote() {
    let _g = gpu();
    let dir = Dir::new("hote");
    let (mut d, doc, level) = app(&dir);
    d.execute(
        "wall.create",
        json!({ "doc": doc, "level_id": level, "points": [[0.0, 0.0], [4000.0, 0.0]] }),
    )
    .unwrap();
    d.execute("view.fit", json!({ "doc": doc })).ok();
    draw(&mut d);
    d.set_tool("door").unwrap();
    let before = d.history_len();
    let e = try_click(&mut d, [2000.0, 2500.0]).unwrap_err();
    assert_eq!(e.code, "gesture_host_missing");
    assert_eq!(e.message, "Cliquer sur un objet hôte pour poser cet outil.");
    assert_eq!(d.history_len(), before);

    click(&mut d, [1500.0, 0.0]);
    let out = d.execute("opening.list", json!({ "doc": doc })).unwrap();
    let o = &out["openings"][0];
    assert!(
        // S24.4 : le curseur vise le milieu de la porte (830 mm), l'offset en est le bord.
        (o["offset"].as_f64().unwrap() - (1500.0 - 415.0)).abs() < 5.0,
        "{out}"
    );
    assert_eq!(d.history_len(), before + 1);
}

/// REQ-06 : deux clics avec l'outil Coupe, un seul `section.create`.
#[test]
fn req06_segment() {
    let _g = gpu();
    let dir = Dir::new("segment");
    let (mut d, doc, _) = app(&dir);
    d.set_tool("section").unwrap();
    let before = d.history_len();
    click(&mut d, [0.0, 1000.0]);
    assert_eq!(d.history_len(), before);
    click(&mut d, [3000.0, 1000.0]);
    let out = d.execute("section.list", json!({ "doc": doc })).unwrap();
    assert_eq!(out["sections"].as_array().unwrap().len(), 1, "{out}");
    assert_eq!(d.history_len(), before + 1);
}

/// REQ-07, REQ-14, REQ-15 : polyligne de 4 points terminée par Entrée, un seul appel ; Retour
/// arrière retire le dernier point.
#[test]
fn req07_req14_polyligne() {
    let _g = gpu();
    let dir = Dir::new("polyligne");
    let (mut d, doc, _) = app(&dir);
    d.set_tool("drop").unwrap();
    let before = d.history_len();
    for p in [
        [0.0, 0.0],
        [1000.0, 0.0],
        [1000.0, 1000.0],
        [2000.0, 1000.0],
    ] {
        click(&mut d, p);
    }
    click(&mut d, [3000.0, 3000.0]);
    d.key("Backspace").unwrap();
    assert_eq!(
        d.execute("tool.get", json!({})).unwrap()["points"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    d.key("Enter").unwrap();
    let out = d.execute("plumb.pipe.list", json!({ "doc": doc })).unwrap();
    let pipes = out["pipes"].as_array().unwrap();
    assert_eq!(pipes.len(), 1);
    assert_eq!(pipes[0]["points"].as_array().unwrap().len(), 4, "{out}");
    assert_eq!(d.history_len(), before + 1);
}

/// REQ-08, REQ-15 : contour de 4 sommets fermé en recliquant le premier point ; Ctrl+Z
/// l'enlève en une fois.
#[test]
fn req08_req15_contour() {
    let _g = gpu();
    let dir = Dir::new("contour");
    let (mut d, doc, _) = app(&dir);
    d.set_tool("slab").unwrap();
    let before = d.history_len();
    // Sens horaire : le contour est rendu dans le sens trigonométrique.
    for p in [
        [0.0, 0.0],
        [0.0, 3000.0],
        [4000.0, 3000.0],
        [4000.0, 0.0],
        [0.0, 0.0],
    ] {
        click(&mut d, p);
    }
    let slabs = |d: &mut Desktop| {
        d.execute("slab.list", json!({ "doc": doc })).unwrap()["slabs"]
            .as_array()
            .cloned()
            .unwrap_or_default()
    };
    let count = slabs(&mut d).len();
    assert!(count >= 1);
    assert_eq!(d.history_len(), before + 1);
    d.undo().unwrap();
    assert_eq!(slabs(&mut d).len(), count - 1);
}

/// REQ-09, REQ-13 : contour refusé à 2 sommets ; Échap abandonne sans rien changer.
#[test]
fn req09_req13_contour_invalide_et_echap() {
    let _g = gpu();
    let dir = Dir::new("invalide");
    let (mut d, _, _) = app(&dir);
    d.set_tool("slab").unwrap();
    let before = d.history_len();
    click(&mut d, [0.0, 0.0]);
    click(&mut d, [1000.0, 0.0]);
    let e = try_click(&mut d, [0.0, 0.0]).unwrap_err();
    assert_eq!(e.code, "gesture_polygon_invalid");
    d.key("Escape").unwrap();
    assert!(d
        .execute("tool.get", json!({}))
        .unwrap()
        .get("points")
        .is_none());
    assert_eq!(d.history_len(), before);
    assert_eq!(d.status().tool, "slab");
    // Second Échap, geste vide : retour à la sélection.
    d.key("Escape").unwrap();
    assert_eq!(d.status().tool, "select");
}

/// REQ-11 : longueur tapée dans l'unité du projet, ou avec son unité, curseur vers l'est.
#[test]
fn req11_longueur_au_clavier() {
    let _g = gpu();
    let dir = Dir::new("longueur");
    let (mut d, _, _) = app(&dir);
    d.set_tool("drain").unwrap();
    click(&mut d, [0.0, 0.0]);
    let px = d.to_screen([1000.0, 0.0]).unwrap();
    d.pointer(Pointer::Move(px)).unwrap();
    d.type_length("2,5").unwrap();
    let got = d.execute("tool.get", json!({})).unwrap();
    let pts = got["points"].as_array().unwrap();
    assert_eq!(pts.len(), 2);
    let x = pts[1][0].as_f64().unwrap();
    // Gabarit français : longueurs affichées en centimètres, « 2,5 » = 25 mm.
    assert!((x - 25.0).abs() < 1e-6, "{got}");
    // Avec l'unité : 2,5 m vers l'est depuis le 2e point.
    d.type_length("2,5 m").unwrap();
    let got = d.execute("tool.get", json!({})).unwrap();
    let x3 = got["points"][2][0].as_f64().unwrap();
    assert!((x3 - x - 2500.0).abs() < 1e-6, "{got}");
}

/// REQ-16 : la commande refuse l'appel ; le geste est gardé, le message traduit.
#[test]
fn req16_erreur_de_commande() {
    let _g = gpu();
    let dir = Dir::new("erreur");
    let (mut d, doc, _) = app(&dir);
    // S24.5 : sans niveau supérieur, l'outil refuse dès le premier clic ; on donne un étage et
    // un nombre de marches que la commande refuse (marches trop hautes).
    d.execute(
        "level.create",
        json!({ "doc": doc, "name": "R+1", "kind": "storey", "storey_height": 2700.0,
                "floor_thickness": 220.0 }),
    )
    .unwrap();
    d.set_tool("stair").unwrap();
    d.set_tool_param("risers", json!(6)).unwrap();
    click(&mut d, [0.0, 0.0]);
    let e = try_click(&mut d, [3000.0, 0.0]).unwrap_err();
    assert!(!e.message.is_empty() && e.message != e.code, "{e:?}");
    let got = d.execute("tool.get", json!({})).unwrap();
    assert_eq!(
        got["points"].as_array().unwrap().len(),
        2,
        "geste gardé : {got}"
    );
}

/// REQ-10 et moteur seul : rectangle de coins (0,0) et (3 000, 2 000) donné dans l'ordre
/// trigonométrique ; même appel quel que soit l'ordre des coins (REQ-17 : moteur pur, sans
/// dépendance au rendu, compilé tel quel en wasm32).
#[test]
fn req10_rectangle() {
    use plancraft_commands::tools::Gesture;
    let mut t = GestureTool::new(
        "zone",
        "takeoff.shape.create",
        Gesture::Rectangle,
        vec!["points".into()],
    );
    t.snap_tolerance = 0.0;
    t.handle(Input::Click([3000.0, 2000.0], None));
    let Step::Call(m) = t.handle(Input::Click([0.0, 0.0], None)) else {
        panic!("appel attendu")
    };
    assert_eq!(
        m["points"],
        json!([[0.0, 0.0], [3000.0, 0.0], [3000.0, 2000.0], [0.0, 2000.0]])
    );
}

/// REQ-19, REQ-20 : une poignée glissée puis relâchée appelle une fois sa commande avec la
/// valeur de son champ ; une longueur tapée remplace le pointeur.
#[test]
fn req19_req20_poignee_generique() {
    use plancraft_desktop::handles::{Handle, HandleKind};
    let _g = gpu();
    let dir = Dir::new("poignee");
    let (mut d, doc, level) = app(&dir);
    let out = d
        .execute(
            "wall.create",
            json!({ "doc": doc, "level_id": level, "points": [[0.0, 0.0], [4000.0, 0.0]] }),
        )
        .unwrap();
    let wall = out["wall_ids"][0].clone();
    let handle = Handle {
        kind: HandleKind::Slide,
        point: [2000.0, 0.0],
        axis: Some([0.0, 1.0]),
        command: "wall.update".into(),
        field: "height".into(),
        role: None,
        value: None,
        also: None,
        step: None,
        input: json!({ "doc": doc, "wall_id": wall })
            .as_object()
            .cloned()
            .unwrap(),
        center: None,
        base: None,
        scale: None,
        range: None,
        range_error: None,
        unit: Default::default(),
        relative: false,
    };
    let height = |d: &mut Desktop| {
        d.execute("wall.list", json!({ "doc": doc })).unwrap()["walls"][0]["height"]
            .as_f64()
            .unwrap()
    };
    let before = d.history_len();
    let at = d.to_screen([2000.0, 0.0]).unwrap();
    d.begin_handle(handle.clone(), at).unwrap();
    let to = d.to_screen([2000.0, 2500.0]).unwrap();
    d.pointer(Pointer::Move(to)).unwrap();
    assert_eq!(d.history_len(), before, "rien avant le relâchement");
    d.pointer(Pointer::Click(to)).unwrap();
    assert!((height(&mut d) - 2500.0).abs() < 1.0);
    assert_eq!(d.history_len(), before + 1);
    assert!(d.dragging().is_none());

    // Saisie au clavier pendant le glissement : « 1,20 m ».
    d.begin_handle(handle, at).unwrap();
    d.pointer(Pointer::Move(to)).unwrap();
    for k in ["1", ",", "2", "0", " ", "m"] {
        d.key(k).unwrap();
    }
    d.key("Enter").unwrap();
    assert!((height(&mut d) - 1200.0).abs() < 1e-6);
    assert_eq!(d.history_len(), before + 2);
}

/// #603 : Doublage se pose d'un clic sur la face du mur visée.
#[test]
fn t603_doublage_sur_la_face_cliquee() {
    let _g = gpu();
    let dir = Dir::new("doublage");
    let (mut d, doc, level) = app(&dir);
    d.execute(
        "wall.create",
        json!({ "doc": doc, "level_id": level, "thickness": 300.0,
                "points": [[0.0, 0.0], [4000.0, 0.0]] }),
    )
    .unwrap();
    d.execute("view.fit", json!({ "doc": doc })).ok();
    draw(&mut d);
    d.set_tool("lining").unwrap();
    let bar = d.status().command_bar.unwrap();
    assert_eq!(bar.hint.as_deref(), Some("gesture-hint-side"));
    click(&mut d, [2000.0, 100.0]);
    click(&mut d, [2000.0, -100.0]);
    let out = d.execute("lining.list", json!({ "doc": doc })).unwrap();
    let sides: Vec<&Value> = out["linings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| &l["side"])
        .collect();
    assert_eq!(sides, ["left", "right"], "{out}");
}

/// #603 : l'élévation montre le côté cliqué ; au clavier, un mur choisi puis Appliquer suffit, le
/// côté se règle alors dans la barre.
#[test]
fn t603_elevation_et_doublage_au_clavier() {
    let _g = gpu();
    let dir = Dir::new("cote-du-mur");
    let (mut d, doc, level) = app(&dir);
    let wall = d
        .execute(
            "wall.create",
            json!({ "doc": doc, "level_id": level, "thickness": 300.0,
                    "points": [[0.0, 0.0], [4000.0, 0.0]] }),
        )
        .unwrap()["wall_ids"][0]
        .clone();
    d.execute("view.fit", json!({ "doc": doc })).ok();
    draw(&mut d);
    let shown = |d: &Desktop| {
        let bar = d.status().command_bar.unwrap();
        (bar.fields.iter().any(|f| f.name == "side"), bar.apply)
    };
    d.set_tool("elevation").unwrap();
    assert_eq!(
        d.status().command_bar.unwrap().hint.as_deref(),
        Some("gesture-hint-elevation")
    );
    assert_eq!(shown(&d), (false, None));
    click(&mut d, [2000.0, 100.0]);
    // L'élévation s'est ouverte : retour au plan.
    d.execute(
        "ui.views.open",
        json!({ "doc": doc, "view": { "kind": "plan" } }),
    )
    .unwrap();
    draw(&mut d);
    d.set_tool("elevation").unwrap();
    click(&mut d, [2000.0, -100.0]);
    let list = d.execute("elevation.list", json!({ "doc": doc })).unwrap();
    let sides: Vec<&Value> = list["elevations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| &e["side"])
        .collect();
    assert_eq!(sides, ["left", "right"], "{list}");

    d.execute("selection.set", json!({ "doc": doc, "object_ids": [wall] }))
        .unwrap();
    d.set_tool("lining").unwrap();
    assert_eq!(shown(&d), (true, Some(true)));
    let e = d.apply_tool().unwrap_err();
    assert_eq!(e.message, "Renseignez d'abord : Côté du mur.");
    d.set_tool_param("side", json!("right")).unwrap();
    d.key("Enter").unwrap();
    let out = d.execute("lining.list", json!({ "doc": doc })).unwrap();
    assert_eq!(out["linings"][0]["side"], "right", "{out}");
}

/// #610 : la barre dit qu'une plaque a été réduite faute de place, jusqu'à la pose suivante.
#[test]
fn t610_plaque_reduite_annoncee() {
    let _g = gpu();
    let dir = Dir::new("plaque-reduite");
    let (mut d, doc, level) = app(&dir);
    let c = d
        .execute(
            "kitchen.cabinet.place",
            json!({ "doc": doc, "level_id": level, "kind": "base", "width_mm": 600.0, "point": [0.0, 0.0] }),
        )
        .unwrap()["cabinet_id"]
        .clone();
    d.execute(
        "kitchen.worktop.create",
        json!({ "doc": doc, "cabinet_ids": [c] }),
    )
    .unwrap();
    d.execute("view.fit", json!({ "doc": doc })).ok();
    draw(&mut d);
    d.set_tool("kitchen").unwrap();
    click(&mut d, [0.0, 0.0]);
    let bar = d.status().command_bar.unwrap();
    assert!(bar.warning);
    assert_eq!(
        bar.note.as_deref(),
        Some("Découpe réduite faute de place : 500 × 490 mm au lieu de 560 × 490 mm.")
    );
    d.set_tool("wall").unwrap();
    assert_eq!(d.status().command_bar.unwrap().note, None);
}

/// #603, #610 : un outil qui agit sur la sélection la complète par Maj+clic, dit quoi cliquer et
/// nomme le réglage qui manque ; jamais de clé de traduction à l'écran.
#[test]
fn t603_outils_sur_la_selection() {
    let _g = gpu();
    let dir = Dir::new("selection-outil");
    let (mut d, doc, level) = app(&dir);
    for x in [500.0, 1500.0, 2500.0] {
        d.execute(
            "kitchen.cabinet.place",
            json!({ "doc": doc, "level_id": level, "kind": "base", "width_mm": 600.0, "point": [x, 0.0] }),
        )
        .unwrap();
    }
    d.execute("view.fit", json!({ "doc": doc })).ok();
    draw(&mut d);
    d.set_tool("worktop").unwrap();
    let bar = d.status().command_bar.unwrap();
    assert_eq!(bar.hint.as_deref(), Some("gesture-hint-apply-many"));
    for (i, x) in [500.0, 1500.0, 2500.0].into_iter().enumerate() {
        let px = d.to_screen([x, 0.0]).unwrap();
        d.press(px).unwrap();
        d.release(px, i > 0).unwrap();
    }
    assert_eq!(d.selection().unwrap().selection.len(), 3);
    d.apply_tool().unwrap();
    let list = d.execute("kitchen.list", json!({ "doc": doc })).unwrap();
    assert_eq!(
        list["worktops"][0]["cabinet_ids"].as_array().unwrap().len(),
        3
    );

    for tool in d.status().palette.iter().flat_map(|t| &t.tools) {
        d.execute("selection.set", json!({ "doc": doc, "object_ids": [] }))
            .unwrap();
        d.set_tool(&tool.id).unwrap();
        if d.status().command_bar.is_none_or(|b| b.apply != Some(true)) {
            continue;
        }
        if let Err(e) = d.apply_tool() {
            assert!(
                !e.message.contains("inspector-"),
                "{} : {}",
                tool.id,
                e.message
            );
        }
    }
    d.set_tool("sheet").unwrap();
    let e = d.apply_tool().unwrap_err();
    assert_eq!(e.message, "Renseignez d'abord : Nom.");
    d.set_tool_param("name", json!("Rez-de-chaussée")).unwrap();
    d.apply_tool().unwrap();
    // Tableau de surfaces : la liste des sortes se choisit, les pièces par défaut.
    d.set_tool("table").unwrap();
    let bar = d.status().command_bar.unwrap();
    let category = bar.fields.iter().find(|f| f.name == "category").unwrap();
    assert_eq!(
        (category.value.as_str(), category.choices.len()),
        (Some("rooms"), 6)
    );
    d.apply_tool().unwrap();
}

/// #610 : un meuble de cuisine se règle dans l'inspecteur, sans sa place le long du mur.
#[test]
fn t610_meuble_dans_l_inspecteur() {
    let dir = Dir::new("meuble");
    let (mut d, doc, level) = app(&dir);
    let c = d
        .execute(
            "kitchen.cabinet.place",
            json!({ "doc": doc, "level_id": level, "kind": "base", "width_mm": 600.0, "point": [0.0, 0.0] }),
        )
        .unwrap()["cabinet_id"]
        .clone();
    d.execute("selection.set", json!({ "doc": doc, "object_ids": [c] }))
        .unwrap();
    let form = d.inspector().unwrap().unwrap();
    let width = form.fields.iter().find(|f| f.name == "width_mm").unwrap();
    assert_eq!(width.value, 600.0);
    for name in ["wall_id", "side", "offset"] {
        assert!(!form.fields.iter().any(|f| f.name == name), "{name}");
    }
    d.set_property("width_mm", json!(800.0)).unwrap();
    d.set_property("kind", json!("wall")).unwrap();
    let out = d.execute("kitchen.list", json!({ "doc": doc })).unwrap();
    assert_eq!(out["cabinets"][0]["width"], 800.0, "{out}");
}
