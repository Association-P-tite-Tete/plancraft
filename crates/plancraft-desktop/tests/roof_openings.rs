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

/// REQ-05, REQ-07 : une fenêtre de toit au clic ; sur une autre, trop grande pour le pan et hors du
/// toit, un message traduit et rien de posé. Au bord du pan, la lucarne glisse à la place voisine
/// (ticket 652).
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
    let e = click(&mut d, [5000.0, 2500.0]).unwrap_err();
    assert_eq!(e.code, "roof_opening_overlap");
    d.set_tool_param("height_mm", json!(9000)).unwrap();
    let e = click(&mut d, [5000.0, 2500.0]).unwrap_err();
    assert_eq!(e.code, "opening_out_of_plane");
    assert!(!e.message.contains("opening_out_of_plane"), "{}", e.message);
    let e = click(&mut d, [15_000.0, 5000.0]).unwrap_err();
    assert_eq!(e.code, "no_roof_here");
    assert_eq!(e.message, "Cliquez sur un pan de toiture.");
    assert_eq!(placed(&mut d, &doc, "windows").len(), 1);
    d.set_tool("dormer").unwrap();
    click(&mut d, [200.0, 2500.0]).unwrap();
    let list = placed(&mut d, &doc, "dormers");
    assert!(list[0]["position"][0].as_f64().unwrap() > 200.0, "{list:?}");
}

/// REQ-08, REQ-09 : un clic sur une lucarne la choisit, pas sa toiture ; son type et ses dimensions
/// se changent dans l'inspecteur, chacun annulable ; Supprimer la retire.
#[test]
fn req08_req09_lucarne_choisie() {
    let _g = gpu();
    let dir = Dir::new("choisie");
    let Some((mut d, doc)) = app(&dir) else {
        return;
    };
    d.set_tool("dormer").unwrap();
    click(&mut d, [5000.0, 1200.0]).unwrap();
    d.set_tool("roof-window").unwrap();
    click(&mut d, [2500.0, 2500.0]).unwrap();
    d.set_tool("select").unwrap();
    for roof_plan in [false, true] {
        if roof_plan {
            d.show_roof_plan().unwrap();
        }
        d.frame().unwrap();
        click(&mut d, [8000.0, 2500.0]).unwrap();
        assert_eq!(d.selection().unwrap().selection[0].category, "roof");
        click(&mut d, [5000.0, 1500.0]).unwrap();
        assert_eq!(d.selection().unwrap().selection[0].category, "dormer");
        assert!(d.roof_handles().is_empty(), "pas les poignées du toit");
    }
    let form = d.inspector().unwrap().unwrap();
    assert_eq!(form.command, "dormer.update");
    let value = |f: &plancraft_desktop::inspector::Form, k: &str| {
        let x = f.fields.iter().find(|x| x.name == k);
        x.map(|x| x.value.clone()).unwrap_or(Value::Null)
    };
    assert_eq!(value(&form, "kind"), "gable");
    assert_eq!(value(&form, "slope_deg"), 45.0);
    assert!(form.fields.iter().all(|f| f.name != "plane_id"));
    let id = form.object_id.clone();
    d.set_property("kind", json!("hip")).unwrap();
    d.set_property("width_mm", json!(1400)).unwrap();
    d.set_property("slope_deg", json!(40)).unwrap();
    let list = placed(&mut d, &doc, "dormers");
    assert_eq!(
        (&list[0]["id"], &list[0]["kind"], &list[0]["width"]),
        (&json!(id), &json!("hip"), &json!(1400.0))
    );
    assert_eq!(d.selection().unwrap().object_ids.len(), 1, "reste choisie");
    d.execute("history.undo", json!({ "doc": doc })).unwrap();
    d.execute("history.undo", json!({ "doc": doc })).unwrap();
    assert_eq!(placed(&mut d, &doc, "dormers")[0]["width"], 1200.0);
    d.execute("edit.delete", json!({ "doc": doc, "ids": [id] }))
        .unwrap();
    assert!(placed(&mut d, &doc, "dormers").is_empty());
    assert_eq!(placed(&mut d, &doc, "windows").len(), 1);

    click(&mut d, [2500.0, 2500.0]).unwrap();
    let form = d.inspector().unwrap().unwrap();
    assert_eq!(form.command, "roof_window.update");
    assert_eq!(value(&form, "operation"), "pivot");
    assert!(form.fields.iter().any(|f| f.name == "open_deg"));
    d.set_property("operation", json!("fixed")).unwrap();
    let form = d.inspector().unwrap().unwrap();
    for hidden in ["open_deg", "gap_mm"] {
        assert!(form.fields.iter().all(|f| f.name != hidden), "{hidden}");
    }
}

/// Hauteur d'une lucarne pendante : l'inspecteur dit qu'elle suit la fenêtre ; une valeur saisie la
/// fixe, le champ vidé la remet au-dessus de la fenêtre.
#[test]
fn hauteur_automatique_dite() {
    let _g = gpu();
    let dir = Dir::new("hauteur");
    let Some((mut d, doc)) = app(&dir) else {
        return;
    };
    let roof =
        d.execute("roof.list", json!({ "doc": doc })).unwrap()["roofs"][0]["roof"]["id"].clone();
    let made = d.execute(
        "dormer.create",
        json!({ "doc": doc, "roof_id": roof, "plane_id": 0, "kind": "gable", "position": [5000, 300], "width_mm": 1400, "placement": "hanging", "bay": { "kind": "window", "width_mm": 900, "height_mm": 3000, "sill_mm": 300 } }),
    );
    let id = made.unwrap()["dormer_id"].clone();
    let select = json!({ "doc": doc, "object_ids": [id], "mode": "replace" });
    d.execute("selection.set", select).unwrap();
    let height = |d: &mut Desktop| {
        let form = d.inspector().unwrap().unwrap();
        assert!(form.fields.iter().all(|f| f.name != "height_follows_bay"));
        let f = form.fields.iter().find(|f| f.name == "height_mm").unwrap();
        (f.value.as_f64().unwrap(), f.note)
    };
    let auto = height(&mut d);
    assert_eq!(auto.1, Some("inspector-note-dormer-height-auto"));
    d.set_property("height_mm", json!(auto.0 + 150.0)).unwrap();
    let set = Some("inspector-note-dormer-height-set");
    assert_eq!(height(&mut d), (auto.0 + 150.0, set));
    d.set_property("height_mm", Value::Null).unwrap();
    assert_eq!(height(&mut d), auto);
    // Sur le toit, rien à suivre.
    d.set_property("placement", json!("roof")).unwrap();
    assert_eq!(height(&mut d).1, None);
}

/// #726 : un auvent accolé à la maison est proposé pour le toit choisi, et seulement lui.
#[test]
fn murs_accoles_proposes() {
    let _g = gpu();
    let dir = Dir::new("auvent");
    let Some((mut d, doc)) = app(&dir) else {
        return;
    };
    let list = d.execute("level.list", json!({ "doc": doc })).unwrap();
    let level = list["levels"][0]["level_id"].clone();
    let roof = d.execute("roof.list", json!({ "doc": doc })).unwrap()["roofs"][0].clone();
    let corner = &roof["roof"]["place"];
    assert_eq!(*corner, Value::Null);
    assert_eq!(d.levels().unwrap()["roof"]["choices"], Value::Null);
    let select = json!({ "doc": doc, "object_ids": [roof["roof"]["id"]], "mode": "replace" });
    d.execute("selection.set", select).unwrap();
    assert_eq!(d.levels().unwrap()["roof"]["choices"], json!([]));
    let walls = d
        .execute("wall.list", json!({ "doc": doc, "level_id": level }))
        .unwrap();
    let end = walls["walls"][0]["end"].clone();
    let (x, y) = (end[0].as_f64().unwrap(), end[1].as_f64().unwrap());
    let porch = json!({ "doc": doc, "level_id": level, "points": [[x, y], [x + 4000.0, y], [x + 4000.0, y + 2000.0]], "thickness": 200, "height": 2500 });
    d.execute("wall.create", porch).unwrap();
    let choice = d.levels().unwrap()["roof"]["choices"][0].clone();
    assert_eq!(choice["key"], "attached");
    let cover = json!({ "doc": doc, "roof_id": choice["roof_id"], "wall_ids": choice["wall_ids"] });
    d.execute("roof.update", cover).unwrap();
    assert_eq!(d.levels().unwrap()["roof"]["choices"], json!([]));
}

/// Une fenêtre sortie de son pan se choisit encore : ses réglages sont refusés et l'inspecteur le
/// dit, tant qu'elle ne tient pas dans un pan (ticket 719).
#[test]
fn fenetre_sortie_de_son_pan() {
    let _g = gpu();
    let dir = Dir::new("sortie");
    let Some((mut d, doc)) = app(&dir) else {
        return;
    };
    d.set_tool("roof-window").unwrap();
    click(&mut d, [5000.0, 2500.0]).unwrap();
    d.set_tool("select").unwrap();
    let id = placed(&mut d, &doc, "windows")[0]["id"].clone();
    let select = json!({ "doc": doc, "object_ids": [id], "mode": "replace" });
    d.execute("selection.set", select).unwrap();
    assert_eq!(d.levels().unwrap()["roof"]["undrawn"], Value::Null);
    // Le toit perd ce pan : il est remplacé par des pignons au sud et au nord.
    let roof =
        d.execute("roof.list", json!({ "doc": doc })).unwrap()["roofs"][0]["roof"]["id"].clone();
    let turn = json!({ "doc": doc, "roof_id": roof, "ridge_direction_deg": 90 });
    d.execute("roof.update", turn).unwrap();
    assert_eq!(d.levels().unwrap()["roof"]["undrawn"], "window");
    let e = d.set_property("operation", json!("fixed")).unwrap_err();
    assert_eq!(e.code, "opening_out_of_plane");
    d.execute("history.undo", json!({ "doc": doc })).unwrap();
    assert_eq!(d.levels().unwrap()["roof"]["undrawn"], Value::Null);
    d.set_property("operation", json!("fixed")).unwrap();
}

/// Le nombre de rangs a son nom à lui, aussi dans le message d'une saisie refusée : « Rangées de
/// modules » est celui du tableau électrique.
#[test]
fn rangs_du_groupe_nommes() {
    let _g = gpu();
    let dir = Dir::new("rangs");
    let Some((mut d, _)) = app(&dir) else {
        return;
    };
    d.set_tool("roof-window").unwrap();
    let e = d.set_tool_param("rows", json!("deux")).unwrap_err();
    assert_eq!(e.message, "Superposées : un nombre entier, comme 3.");
}

/// Une largeur de 0 ou -5 et une pente de 95° sont refusées à la saisie, dans l'outil comme dans
/// l'inspecteur, avec le nom du réglage ; aucun refus ne montre d'identifiant. Une pente vidée
/// revient à celle d'office (REQ-07, REQ-09).
#[test]
fn refus_lisibles() {
    let _g = gpu();
    let dir = Dir::new("refus");
    let Some((mut d, doc)) = app(&dir) else {
        return;
    };
    d.set_tool("dormer").unwrap();
    let bad = [
        ("width_mm", json!(0), "Largeur"),
        ("width_mm", json!(-5), "Largeur"),
        ("slope_deg", json!(95), "Pente du toit"),
    ];
    for (field, value, name) in &bad {
        let e = d.set_tool_param(field, value.clone()).unwrap_err();
        assert!(e.message.starts_with(name), "{}", e.message);
    }
    click(&mut d, [5000.0, 1200.0]).unwrap();
    d.set_tool("select").unwrap();
    click(&mut d, [5000.0, 1500.0]).unwrap();
    for (field, value, name) in &bad {
        let e = d.set_property(field, value.clone()).unwrap_err();
        assert!(e.message.starts_with(name), "{}", e.message);
    }
    d.set_property("slope_deg", json!(50)).unwrap();
    d.set_property("slope_deg", Value::Null).unwrap();
    assert_eq!(placed(&mut d, &doc, "dormers")[0]["slope_deg"], Value::Null);
    let e = d.set_property("width_mm", json!(20_000)).unwrap_err();
    assert_eq!(e.code, "dormer_out_of_plane");
    assert!(e.message.starts_with("Cette lucarne sort de son pan"));
    assert!(e.message.contains("pente"), "{}", e.message);
}

/// L'emprise ne reste pas quand on change de niveau (REQ-06).
#[test]
fn emprise_effacee_au_changement_de_niveau() {
    let _g = gpu();
    let dir = Dir::new("niveau");
    let Some((mut d, _)) = app(&dir) else {
        return;
    };
    let level = d.levels().unwrap()["active"].as_str().unwrap().to_owned();
    d.set_tool("dormer").unwrap();
    for shown in [false, true] {
        hover(&mut d, [5000.0, 1200.0]);
        if shown {
            assert!(d.roof_strokes().is_some());
        }
        d.show_roof_plan().unwrap();
        assert!(
            d.roof_strokes().is_none(),
            "emprise déjà dessinée : {shown}"
        );
        d.choose_level(&level).unwrap();
        assert!(d.roof_strokes().is_none());
    }
}
