//! S24.20 : chauffage, ventilation et thermique dans l'interface : outils d'équipements,
//! inspecteur et sections thermiques.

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
            std::env::temp_dir().join(format!("plancraft-energy-ui-{name}-{}", std::process::id()));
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

/// Application avec un projet ouvert et un mur de 4 m sur l'axe x, mode simple.
fn app(dir: &Dir) -> (Desktop, String, Value, Value) {
    let env = Arc::new(SystemEnv::with_data_dir(dir.0.join("donnees")));
    let mut d = Desktop::with_adapter(env, "fr", Adapter::Software);
    d.resize(800, 600);
    d.new_project("Énergie").unwrap();
    let doc = d.doc().unwrap().to_owned();
    let level = d.levels().unwrap()["active"].clone();
    let out = d
        .execute(
            "wall.create",
            json!({ "doc": doc, "level_id": level, "points": [[0.0, 0.0], [4000.0, 0.0]] }),
        )
        .unwrap();
    let wall = out["wall_ids"][0].clone();
    d.execute("view.fit", json!({ "doc": doc })).ok();
    (d, doc, level, wall)
}

/// La vue est dessinée (le choix d'un objet sous le pointeur en dépend) ; `false` sans GPU hors
/// CI.
fn draw(d: &mut Desktop) -> bool {
    match d.frame() {
        Ok(_) => true,
        Err(e) => {
            assert!(
                e.code == "render_unavailable"
                    && std::env::var_os("PLANCRAFT_REQUIRE_GPU").is_none(),
                "rendu : {e:?}"
            );
            false
        }
    }
}

fn click(d: &mut Desktop, world: [f64; 2]) -> Result<(), plancraft_desktop::UiError> {
    let px = d.to_screen(world).unwrap();
    d.pointer(Pointer::Move(px))?;
    d.pointer(Pointer::Click(px))
}

fn equipment(d: &mut Desktop, doc: &str) -> Vec<Value> {
    d.execute("hvac.list", json!({ "doc": doc })).unwrap()["equipment"]
        .as_array()
        .unwrap()
        .clone()
}

fn select(d: &mut Desktop, doc: &str, id: &Value) {
    d.execute("selection.set", json!({ "doc": doc, "object_ids": [id] }))
        .unwrap();
}

fn form(d: &mut Desktop) -> Value {
    serde_json::to_value(d.inspector().unwrap().expect("formulaire")).unwrap()
}

fn section<'a>(form: &'a Value, command: &str) -> Option<&'a Value> {
    form["sections"]
        .as_array()?
        .iter()
        .find(|s| s["command"] == command)
}

fn names(fields: &Value) -> Vec<&str> {
    fields
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["name"].as_str().unwrap())
        .collect()
}

/// REQ-01 : un outil par type de `data/hvac/types.json`, geste d'après son premier support.
#[test]
fn req01_un_outil_par_type_d_equipement() {
    let dir = Dir::new("outils");
    let (mut d, ..) = app(&dir);
    let out = d
        .execute("command.list", json!({ "tools": true, "trade": "hvac" }))
        .unwrap();
    let tools = out["tools"].as_array().unwrap();
    let data: Value = serde_json::from_str(include_str!("../../../data/hvac/types.json")).unwrap();
    let types = data["types"].as_array().unwrap();
    assert_eq!(tools.len(), types.len());
    for ty in types {
        let kind = &ty["kind"];
        let t = tools
            .iter()
            .find(|t| t["command"] == "hvac.place" && t["defaults"]["type"] == *kind)
            .unwrap_or_else(|| panic!("aucun outil pour {kind}"));
        let (gesture, fills) = match (kind.as_str().unwrap(), ty["mounts"][0].as_str().unwrap()) {
            ("underfloor_heating", _) => ("polygon", json!(["zone"])),
            (_, "wall") => ("host", json!(["host.wall_id", "position"])),
            _ => ("point", json!(["position"])),
        };
        assert_eq!(t["gesture"], gesture, "{t}");
        assert_eq!(t["fills"], fills, "{t}");
    }
}

/// REQ-02 : un radiateur cliqué sur un mur s'y accroche ; une unité extérieure se pose au sol, une
/// bouche au plafond, un plancher chauffant sur son contour. Chaque pose s'annule d'un coup.
#[test]
fn req02_pose_a_la_souris() {
    let _g = gpu();
    let dir = Dir::new("pose");
    let (mut d, doc, level, wall) = app(&dir);
    if !draw(&mut d) {
        return;
    }
    d.set_tool("hvac-radiator").unwrap();
    click(&mut d, [1500.0, 0.0]).unwrap();
    let list = equipment(&mut d, &doc);
    assert_eq!(list.len(), 1, "{list:?}");
    assert_eq!(list[0]["type"], "radiator");
    assert_eq!(list[0]["wall_id"], wall);
    assert!((list[0]["point"][0].as_f64().unwrap() - 1500.0).abs() < 30.0);

    d.set_tool("hvac-heat-pump-outdoor").unwrap();
    click(&mut d, [2000.0, 1200.0]).unwrap();
    d.set_tool("hvac-extract-vent").unwrap();
    click(&mut d, [3000.0, 1200.0]).unwrap();
    d.set_tool("hvac-underfloor-heating").unwrap();
    for p in [
        [500.0, 600.0],
        [1500.0, 600.0],
        [1500.0, 1400.0],
        [500.0, 600.0],
    ] {
        click(&mut d, p).unwrap();
    }
    let list = equipment(&mut d, &doc);
    let mounts: Vec<_> = list
        .iter()
        .map(|e| (e["type"].as_str().unwrap(), e["mount"].as_str().unwrap()))
        .collect();
    assert_eq!(
        mounts,
        [
            ("radiator", "wall"),
            ("heat_pump_outdoor", "floor"),
            ("extract_vent", "ceiling"),
            ("underfloor_heating", "floor")
        ]
    );
    assert!(list.iter().all(|e| e["level_id"] == level));
    for left in (0..4).rev() {
        d.execute("history.undo", json!({ "doc": doc })).unwrap();
        assert_eq!(equipment(&mut d, &doc).len(), left);
    }
}

/// REQ-03 : hors d'un mur, ou sur un support que le type refuse, message traduit et outil actif.
#[test]
fn req03_hote_refuse() {
    let _g = gpu();
    let dir = Dir::new("refus");
    let (mut d, doc, ..) = app(&dir);
    if !draw(&mut d) {
        return;
    }
    d.set_tool("hvac-air-inlet").unwrap();
    let e = click(&mut d, [2000.0, 1200.0]).unwrap_err();
    assert!(!e.message.is_empty() && e.message != "gesture-host-missing");
    assert_eq!(d.status().tool, "hvac-air-inlet");

    d.execute(
        "tool.set",
        json!({ "tool": "hvac-extract-vent", "params": { "host": { "surface": "floor" } } }),
    )
    .unwrap();
    let e = click(&mut d, [2000.0, 1200.0]).unwrap_err();
    assert_eq!(e.code, "invalid_host");
    assert!(!e.message.contains("error-"), "{}", e.message);
    assert_eq!(d.status().tool, "hvac-extract-vent");
    assert!(equipment(&mut d, &doc).is_empty());
}

/// REQ-04 : l'inspecteur montre les champs de `hvac.update`, avec les seules caractéristiques du
/// type, et chaque saisie appelle la commande.
#[test]
fn req04_inspecteur_d_un_equipement() {
    let dir = Dir::new("inspecteur");
    let (mut d, doc, _, wall) = app(&dir);
    let out = d
        .execute(
            "hvac.place",
            json!({ "doc": doc, "type": "radiator", "host": { "wall_id": wall },
                    "position": [1000.0, 0.0], "props": { "power_w": 1500 } }),
        )
        .unwrap();
    select(&mut d, &doc, &out["equipment_id"]);
    let f = form(&mut d);
    assert_eq!(f["command"], "hvac.update");
    let fields = names(&f["fields"]);
    for n in ["type", "elevation", "position", "props.power_w"] {
        assert!(fields.contains(&n), "{n} : {fields:?}");
    }
    assert!(!fields.contains(&"props.volume_l") && !fields.contains(&"zone"));
    let value = |f: &Value, n: &str| {
        f["fields"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["name"] == n)
            .unwrap()["value"]
            .clone()
    };
    assert_eq!(value(&f, "type"), "radiator");
    assert_eq!(value(&f, "props.power_w"), 1500.0);
    d.set_property("props.power_w", json!(2000)).unwrap();
    d.set_property("elevation", json!(200)).unwrap();
    let list = equipment(&mut d, &doc);
    assert_eq!(list[0]["power_w"], 2000.0);
    assert_eq!(list[0]["elevation"], 200.0);
    // Champ vidé : la valeur s'efface.
    d.set_property("props.power_w", Value::Null).unwrap();
    assert!(equipment(&mut d, &doc)[0].get("power_w").is_none());
}

/// REQ-05 : λ d'un matériau du mur choisi, par `material.set_thermal`.
#[test]
fn req05_materiau_d_une_paroi() {
    let dir = Dir::new("paroi");
    let (mut d, doc, _, wall) = app(&dir);
    d.execute(
        "lining.create",
        json!({ "doc": doc, "wall_id": wall, "side": "left", "mode": "glued", "insulation": 100, "board": 13 }),
    )
    .unwrap();
    select(&mut d, &doc, &wall);
    let f = form(&mut d);
    let s = section(&f, "material.set_thermal").expect("section Isolation");
    assert!(!s["name"].as_str().unwrap().is_empty());
    assert_eq!(
        names(&s["fields"]),
        ["lambda_w_mk", "r_m2k_w", "r_thickness_mm"]
    );
    let (id, material) = (
        s["id"].as_str().unwrap().to_owned(),
        s["input"]["material_id"].clone(),
    );
    d.set_property(&format!("{id}/lambda_w_mk"), json!(0.035))
        .unwrap();
    let f = form(&mut d);
    let s = f["sections"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["input"]["material_id"] == material)
        .unwrap();
    assert_eq!(s["fields"][0]["value"], 0.035);
    // R puis son épaisseur : chaque saisie garde les autres valeurs.
    d.set_property(&format!("{id}/r_m2k_w"), json!(2.8))
        .unwrap();
    d.set_property(&format!("{id}/r_thickness_mm"), json!(100))
        .unwrap();
    let kept = form(&mut d);
    let s = kept["sections"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["input"]["material_id"] == material)
        .unwrap();
    let values: Vec<&Value> = (0..3).map(|i| &s["fields"][i]["value"]).collect();
    assert_eq!(values, [&json!(0.035), &json!(2.8), &json!(100.0)]);
    for _ in 0..3 {
        d.execute("history.undo", json!({ "doc": doc })).unwrap();
    }
    let f = form(&mut d);
    let s = section(&f, "material.set_thermal").unwrap();
    assert!(s["fields"][0]["value"].is_null());
}

/// REQ-05 : une dalle propose les types de plancher par leur nom, puis λ des matériaux du sien ; un
/// λ trop grand pour un isolant est refusé avec sa limite.
#[test]
fn req05_materiau_d_une_dalle() {
    let dir = Dir::new("dalle");
    let (mut d, doc, level, _) = app(&dir);
    let ring = json!([[0, 1000], [3000, 1000], [3000, 4000], [0, 4000]]);
    let slab = d
        .execute(
            "slab.create",
            json!({ "doc": doc, "level_id": level, "polygon": ring }),
        )
        .unwrap()["slab_id"]
        .clone();
    select(&mut d, &doc, &slab);
    let f = form(&mut d);
    let fields = f["fields"].as_array().unwrap();
    d.execute(
        "view.fit",
        json!({ "doc": doc, "view_id": "plan", "object_ids": [slab] }),
    )
    .unwrap();
    let ty = fields.iter().find(|x| x["name"] == "floortype_id").unwrap();
    assert_eq!(ty["kind"], "choice");
    let wool = |d: &mut Desktop, id: &Value| {
        let ws = d.shared_workspace();
        let ws = ws.lock().unwrap();
        let p = &ws.docs[&doc].project;
        let t = p.floor_types.iter().find(|t| json!(t.id) == *id).unwrap();
        t.layers
            .iter()
            .find(|l| l.function == plancraft_model::LayerFunction::Insulation)
            .map(|l| l.material_id.clone())
    };
    let (ty, material) = ty["choices"]
        .as_array()
        .unwrap()
        .iter()
        .find_map(|c| Some((c["value"].clone(), wool(&mut d, &c["value"])?)))
        .expect("type isolé de la bibliothèque");
    d.set_property("floortype_id", ty).unwrap();
    let id = format!("material.set_thermal#{material}");
    d.set_property(&format!("{id}/lambda_w_mk"), json!(0.035))
        .unwrap();
    let f = form(&mut d);
    let all = f["sections"].as_array().unwrap();
    let s = all.iter().find(|s| s["id"] == id.as_str()).unwrap();
    assert_eq!(s["fields"][0]["value"], 0.035);
    assert_eq!(s["note"], "energy-material-shared");
    let e = d
        .set_property(&format!("{id}/lambda_w_mk"), json!(35))
        .unwrap_err();
    assert!(e.message.contains(" 1"), "{}", e.message);
}

/// REQ-06, REQ-07 : Uw et Sw d'une fenêtre ; Ud, détalonnage et grille d'une porte ; rien pour
/// une ouverture libre.
#[test]
fn req06_req07_menuiseries_et_portes() {
    let dir = Dir::new("menuiseries");
    let (mut d, doc, _, wall) = app(&dir);
    let place = |d: &mut Desktop, command: &str, offset: f64, more: Value| {
        let mut i =
            json!({ "doc": doc, "wall_id": wall, "offset": offset, "width": 800, "height": 1200 });
        i.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        d.execute(command, i).unwrap()["opening_id"].clone()
    };
    let window = place(
        &mut d,
        "window.place",
        200.0,
        json!({ "kind": "double", "sill": 900 }),
    );
    let door = place(
        &mut d,
        "door.place",
        1500.0,
        json!({ "kind": "swing", "height": 2040 }),
    );
    let free = place(&mut d, "opening.free.place", 2800.0, json!({}));

    let fit = json!({ "doc": doc, "view_id": "plan", "object_ids": [window] });
    d.execute("view.fit", fit).unwrap();
    select(&mut d, &doc, &window);
    let f = form(&mut d);
    let s = section(&f, "opening.set_thermal").unwrap();
    assert_eq!(names(&s["fields"]), ["sw", "uw"]);
    assert!(section(&f, "opening.set_air_transfer").is_none());
    d.set_property("opening.set_thermal/uw", json!(1.3))
        .unwrap();
    d.set_property("opening.set_thermal/sw", json!(0.4))
        .unwrap();
    let f = form(&mut d);
    let s = section(&f, "opening.set_thermal").unwrap();
    assert_eq!(s["fields"][0]["value"], 0.4);
    assert_eq!(s["fields"][1]["value"], 1.3);

    select(&mut d, &doc, &door);
    let f = form(&mut d);
    let s = section(&f, "opening.set_thermal").unwrap();
    assert_eq!(names(&s["fields"]), ["uw"]);
    let s = section(&f, "opening.set_air_transfer").unwrap();
    assert_eq!(names(&s["fields"]), ["grille", "undercut_mm"]);
    d.set_property("opening.set_air_transfer/undercut_mm", json!(10))
        .unwrap();
    d.set_property("opening.set_air_transfer/grille", json!(true))
        .unwrap();
    let f = form(&mut d);
    let s = section(&f, "opening.set_air_transfer").unwrap();
    assert_eq!(s["fields"][0]["value"], true);
    assert_eq!(s["fields"][1]["value"], 10.0);
    // Vidé, le détalonnage s'efface ; 5 000 mm est une erreur d'unité.
    let e = d.set_property("opening.set_air_transfer/undercut_mm", json!(5000));
    assert!(e.unwrap_err().message.contains("200"));
    d.set_property("opening.set_air_transfer/undercut_mm", Value::Null)
        .unwrap();
    let f = form(&mut d);
    let s = section(&f, "opening.set_air_transfer").unwrap();
    assert!(s["fields"][1]["value"].is_null());

    select(&mut d, &doc, &free);
    assert!(form(&mut d).get("sections").is_none());
}

/// REQ-06 : Uw d'une fenêtre de toit, choisie elle-même et non par sa toiture.
#[test]
fn req06_fenetre_de_toit() {
    let dir = Dir::new("toit");
    let (mut d, doc, level, _) = app(&dir);
    let ring = json!([[0, 1000], [6000, 1000], [6000, 6000], [0, 6000]]);
    d.execute(
        "wall.create",
        json!({ "doc": doc, "level_id": level, "points": ring, "closed": true }),
    )
    .unwrap();
    let roof = d
        .execute(
            "roof.generate",
            json!({ "doc": doc, "level_id": level, "shape": "gable", "pitch_deg": 45 }),
        )
        .unwrap()["roof_id"]
        .clone();
    let light = d
        .execute(
            "roof_window.place",
            json!({ "doc": doc, "roof_id": roof, "plane_id": 0, "position": [3000, 2200], "width_mm": 780, "height_mm": 980 }),
        )
        .unwrap()["window_id"]
        .clone();
    // REQ-11 : le panneau cadre la vue sur chacune de ses lignes.
    for id in [&light, &roof] {
        d.execute(
            "view.fit",
            json!({ "doc": doc, "view_id": "plan", "object_ids": [id] }),
        )
        .unwrap();
    }
    select(&mut d, &doc, &light);
    d.set_property("opening.set_thermal/uw", json!(1.3))
        .unwrap();
    let f = form(&mut d);
    let s = section(&f, "opening.set_thermal").unwrap();
    assert_eq!(names(&s["fields"]), ["sw", "uw"]);
    assert_eq!(s["fields"][1]["value"], 1.3);
}

/// REQ-08 : case Chauffée d'une pièce, par `room.set_heated`.
#[test]
fn req08_piece_chauffee() {
    let dir = Dir::new("piece");
    let (mut d, doc, level, _) = app(&dir);
    d.execute(
        "wall.create",
        json!({ "doc": doc, "level_id": level, "closed": true,
                "points": [[0.0, 5000.0], [4000.0, 5000.0], [4000.0, 8000.0], [0.0, 8000.0]] }),
    )
    .unwrap();
    d.execute("room.detect", json!({ "doc": doc, "level_id": level }))
        .unwrap();
    let rooms = d.execute("room.list", json!({ "doc": doc })).unwrap();
    let room = rooms["rooms"][0]["room_id"].clone();
    select(&mut d, &doc, &room);
    let heated = |d: &mut Desktop| {
        let f = form(d);
        section(&f, "room.set_heated").unwrap()["fields"][0].clone()
    };
    assert_eq!(heated(&mut d)["value"], true);
    d.set_property("room.set_heated/heated", json!(false))
        .unwrap();
    assert_eq!(heated(&mut d)["value"], false);
}

/// #696 : l'inspecteur d'un mur dit ce qu'il touche, et ce que le choix change au contrôle.
#[test]
fn contact_d_un_mur() {
    let dir = Dir::new("contact");
    let (mut d, doc, _, wall) = app(&dir);
    select(&mut d, &doc, &wall);
    let f = form(&mut d);
    assert!(!names(&f["fields"]).contains(&"contact"));
    let s = section(&f, "wall.update").expect("section du contact");
    assert_eq!(names(&s["fields"]), ["contact"]);
    assert_eq!(s["fields"][0]["value"], "open_air");
    assert_eq!(s["fields"][0]["choices"].as_array().unwrap().len(), 4);
    assert_eq!(s["note"], "energy-contact-open-air");
    d.set_property("wall.update/contact", json!("heated_building"))
        .unwrap();
    let f = form(&mut d);
    let s = section(&f, "wall.update").unwrap();
    assert_eq!(s["fields"][0]["value"], "heated_building");
    assert_eq!(s["note"], "energy-contact-heated-building");
}

/// #696 : l'isolant d'un faux plafond se corrige après la pose, et son λ se donne, depuis la pièce ou
/// le plancher du dessus.
#[test]
fn isolant_d_un_faux_plafond() {
    let dir = Dir::new("faux-plafond");
    let (mut d, doc, level, _) = app(&dir);
    let ring = json!([[0, 0], [4000, 0], [4000, 3000], [0, 3000]]);
    d.execute(
        "wall.create",
        json!({ "doc": doc, "level_id": level, "points": ring, "closed": true }),
    )
    .unwrap();
    let rooms = d.execute("room.list", json!({ "doc": doc })).unwrap();
    let room = rooms["rooms"][0]["room_id"].clone();
    d.execute(
        "room.set_heated",
        json!({ "doc": doc, "room_ids": [room], "heated": true }),
    )
    .unwrap();
    let by_id = |f: &Value, id: &str| {
        let all = f["sections"].as_array().unwrap();
        all.iter().find(|s| s["id"] == id).cloned()
    };
    let ceiling = d
        .execute(
            "dropceiling.create",
            json!({ "doc": doc, "room_id": room, "height": 2000 }),
        )
        .unwrap()["ceiling_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let id = format!("dropceiling.update#{ceiling}");
    let wool = "material.set_thermal#mineral_wool";
    select(&mut d, &doc, &room);
    let f = form(&mut d);
    let s = by_id(&f, &id).expect("section du faux plafond");
    assert_eq!(names(&s["fields"]), ["insulation"]);
    assert!(by_id(&f, wool).is_none(), "sans isolant, rien à saisir");
    d.set_property(&format!("{id}/insulation"), json!(150))
        .unwrap();
    let f = form(&mut d);
    assert_eq!(
        by_id(&f, &id).unwrap()["fields"][0]["value"].as_f64(),
        Some(150.0)
    );
    d.set_property(&format!("{wool}/lambda_w_mk"), json!(0.035))
        .unwrap();
    // La pièce et la hauteur distinguent deux faux plafonds.
    assert_eq!(by_id(&f, &id).unwrap()["name"], "Pièce 1, 200,0 cm");
    // Champ vidé : plus d'isolant.
    d.set_property(&format!("{id}/insulation"), Value::Null)
        .unwrap();
    let f = form(&mut d);
    assert_eq!(
        by_id(&f, &id).unwrap()["fields"][0]["value"].as_f64(),
        Some(0.0)
    );
    d.set_property(&format!("{id}/insulation"), json!(150))
        .unwrap();

    // Le plancher des combles montre les mêmes réglages.
    let up = d
        .execute(
            "level.create",
            json!({ "doc": doc, "name": "Combles", "kind": "attic", "elevation": 2700, "storey_height": 2700, "floor_thickness": 200 }),
        )
        .unwrap()["level_id"]
        .clone();
    let slab = d
        .execute(
            "slab.create",
            json!({ "doc": doc, "level_id": up, "polygon": [[-500, -500], [9000, -500], [9000, 9000], [-500, 9000]] }),
        )
        .unwrap()["slab_id"]
        .clone();
    select(&mut d, &doc, &slab);
    let f = form(&mut d);
    assert!(by_id(&f, &id).is_some(), "{f}");
    assert!(by_id(&f, wool).is_some());
}
