//! S24.8 : électricité à la souris, pilotée comme le fait la coquille (pointeur en pixels,
//! clavier) : outils d'appareils, accroche, hauteur tapée, outil Liaison, survol d'un circuit.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use plancraft_commands::SystemEnv;
use plancraft_desktop::{Desktop, Pointer, Tool};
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
            std::env::temp_dir().join(format!("plancraft-elec-ui-{name}-{}", std::process::id()));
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

/// Application avec un projet ouvert et un mur de 4 m sur l'axe x, mode avancé.
fn app(dir: &Dir) -> (Desktop, String, Value, Value) {
    let env = Arc::new(SystemEnv::with_data_dir(dir.0.join("donnees")));
    let mut d = Desktop::with_adapter(env, "fr", Adapter::Software);
    d.resize(800, 600);
    d.new_project("Électricité").unwrap();
    d.set_mode("advanced").unwrap();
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

fn devices(d: &mut Desktop, doc: &str) -> Vec<Value> {
    d.execute("elec.list", json!({ "doc": doc })).unwrap()["devices"]
        .as_array()
        .unwrap()
        .clone()
}

/// Face du mur côté y positif (demi-épaisseur), en mm.
fn face(d: &mut Desktop, doc: &str) -> f64 {
    let walls = d.execute("wall.list", json!({ "doc": doc })).unwrap();
    walls["walls"][0]["thickness"].as_f64().unwrap() / 2.0
}

/// REQ-01 : un outil `point` par type d'appareil de data/elec/, appelant `elec.place` avec sa
/// sorte.
#[test]
fn req01_un_outil_par_type_d_appareil() {
    let dir = Dir::new("outils");
    let (mut d, ..) = app(&dir);
    let out = d
        .execute(
            "command.list",
            json!({ "tools": true, "trade": "electricity" }),
        )
        .unwrap();
    let tools = out["tools"].as_array().unwrap();
    let data: Value =
        serde_json::from_str(include_str!("../../../data/elec/devices.json")).unwrap();
    for dev in data["devices"].as_array().unwrap() {
        let kind = &dev["kind"];
        let t = tools
            .iter()
            .find(|t| t["command"] == "elec.place" && t["defaults"]["kind"] == *kind)
            .unwrap_or_else(|| panic!("aucun outil pour {kind}"));
        assert_eq!(t["gesture"], "point", "{t}");
        assert_eq!(t["trade"], "electricity");
        assert_eq!(t["fills"], json!(["point"]));
    }
    let link = tools.iter().find(|t| t["id"] == "elec-link").unwrap();
    assert_eq!(link["command"], "elec.link");
    assert_eq!(link["shortcut"], "L");
}

/// REQ-02 : une prise cliquée à 150 mm d'un mur est posée avec ce mur.
#[test]
fn req02_accroche_a_moins_de_200_mm() {
    let _g = gpu();
    let dir = Dir::new("accroche");
    let (mut d, doc, _, wall) = app(&dir);
    let y = face(&mut d, &doc) + 150.0;
    d.set_tool("outlet").unwrap();
    click(&mut d, [1000.0, y]).unwrap();
    let list = devices(&mut d, &doc);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["wall_id"], wall, "{list:?}");
}

/// REQ-03 : curseur à 350 mm d'un mur : l'accroche proposée est montrée en aperçu, du curseur à
/// la face ; à 800 mm, rien.
#[test]
fn req03_suggestion_entre_200_et_500_mm() {
    let _g = gpu();
    let dir = Dir::new("suggestion");
    let (mut d, doc, _, _) = app(&dir);
    let f = face(&mut d, &doc);
    d.set_tool("outlet").unwrap();
    let px = d.to_screen([1000.0, f + 350.0]).unwrap();
    d.pointer(Pointer::Move(px)).unwrap();
    let s = d.elec_suggestion().expect("accroche proposée");
    assert_eq!(s.len(), 2);
    assert!((s[0][1] - (f + 350.0)).abs() < 5.0, "{s:?}");
    assert!((s[1][1] - f).abs() < 1.0, "pied sur la face : {s:?}");
    if draw(&mut d) {
        // Le tireté est tracé à mi-chemin, en couleur d'aperçu.
        let mid = d.to_screen([s[1][0], f + 175.0]).unwrap();
        let img = d.frame().unwrap().unwrap();
        let rgba = plancraft_render::interactive::preview_rgba();
        let near = (-3i32..=3).any(|dy| {
            (-3i32..=3).any(|dx| {
                let (x, y) = (mid[0] as i32 + dx, mid[1] as i32 + dy);
                let i = ((y as u32 * img.width + x as u32) * 4) as usize;
                img.rgba[i..i + 3] == rgba[..3]
            })
        });
        assert!(near, "tireté d'aperçu absent");
    }
    let px = d.to_screen([1000.0, f + 800.0]).unwrap();
    d.pointer(Pointer::Move(px)).unwrap();
    assert!(d.elec_suggestion().is_none());
    // Un appareil au plafond n'est jamais accroché.
    d.set_tool("light").unwrap();
    let px = d.to_screen([1000.0, f + 350.0]).unwrap();
    d.pointer(Pointer::Move(px)).unwrap();
    assert!(d.elec_suggestion().is_none());
}

/// REQ-04 : « 1100 mm » tapé puis clic : la prise est posée à 1 100 mm ; au plafond, la valeur
/// tapée est la suspension.
#[test]
fn req04_hauteur_tapee() {
    let _g = gpu();
    let dir = Dir::new("hauteur");
    let (mut d, doc, ..) = app(&dir);
    d.set_tool("outlet").unwrap();
    d.type_length("1100mm").unwrap();
    click(&mut d, [1000.0, 2000.0]).unwrap();
    let list = devices(&mut d, &doc);
    assert_eq!(list[0]["height"], 1100.0, "{list:?}");
    // La valeur ne sert qu'au clic suivant.
    click(&mut d, [2000.0, 2000.0]).unwrap();
    let list = devices(&mut d, &doc);
    assert_eq!(list[1]["height"], 300.0, "hauteur du type : {list:?}");
    d.set_tool("light").unwrap();
    for c in "250mm".chars() {
        d.key(&c.to_string()).unwrap();
    }
    click(&mut d, [2000.0, 3000.0]).unwrap();
    let list = devices(&mut d, &doc);
    assert_eq!(list[2]["suspension"], 250.0, "{list:?}");
}

/// Pose un appareil `kind` au point `p` et rend son identifiant.
fn place(d: &mut Desktop, doc: &str, level: &Value, kind: &str, p: [f64; 2]) -> Value {
    d.execute(
        "elec.place",
        json!({ "doc": doc, "level_id": level, "kind": kind, "point": p }),
    )
    .unwrap()["device_id"]
        .clone()
}

/// REQ-05, REQ-06, REQ-07 : interrupteur puis deux points lumineux, Entrée : un seul
/// `elec.link` ; une prise choisie comme cible est refusée et la commande reste choisie ; les
/// liaisons sont tracées en arcs tant que l'outil est actif.
#[test]
fn req05_req06_req07_liaison() {
    let _g = gpu();
    let dir = Dir::new("liaison");
    let (mut d, doc, level, _) = app(&dir);
    let sw = place(&mut d, &doc, &level, "switch", [500.0, 200.0]);
    let l1 = place(&mut d, &doc, &level, "ceiling_light", [1500.0, 1500.0]);
    let l2 = place(&mut d, &doc, &level, "ceiling_light", [3000.0, 1500.0]);
    let so = place(&mut d, &doc, &level, "socket", [3500.0, 200.0]);
    d.execute("view.fit", json!({ "doc": doc })).ok();
    d.set_tool("elec-link").unwrap();
    assert_eq!(d.status().tool, "elec-link");
    assert!(matches!(d.tool(), Tool::Link(_)));
    if !draw(&mut d) {
        return;
    }
    let pos = |id: &Value, d: &mut Desktop| {
        let list = devices(d, &doc);
        let p = &list.iter().find(|x| x["device_id"] == *id).unwrap()["point"];
        [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()]
    };

    // REQ-06 : la prise comme cible est refusée, l'interrupteur reste choisi.
    let (psw, pso) = (pos(&sw, &mut d), pos(&so, &mut d));
    click(&mut d, psw).unwrap();
    click(&mut d, pso).unwrap();
    let before = d.history_len();
    let e = d.key("Enter").unwrap_err();
    assert_eq!(e.code, "elec_link_incompatible");
    assert!(e.message.contains("ne peut pas commander"), "{}", e.message);
    assert_eq!(d.history_len(), before);
    let Tool::Link(t) = d.tool() else {
        panic!("outil Liaison")
    };
    assert_eq!(
        t.control.map(|c| c.to_string()),
        sw.as_str().map(str::to_owned)
    );
    assert!(t.targets.is_empty());

    // REQ-05 : deux points lumineux, Entrée : une seule opération.
    let (p1, p2) = (pos(&l1, &mut d), pos(&l2, &mut d));
    click(&mut d, p1).unwrap();
    click(&mut d, p2).unwrap();
    d.key("Enter").unwrap();
    assert_eq!(d.history_len(), before + 1);
    let out = d.execute("elec.list", json!({ "doc": doc })).unwrap();
    let links = out["links"].as_array().unwrap();
    assert_eq!(links.len(), 2, "{out}");
    assert!(links.iter().all(|k| k["control_id"] == sw));

    // REQ-07 : arcs tracés, outil actif ; plus rien avec la sélection.
    assert_eq!(d.link_arcs().len(), 2);
    d.key("Escape").unwrap();
    d.key("Escape").unwrap();
    assert_eq!(d.status().tool, "select");
    assert!(d.link_arcs().is_empty());
}

/// REQ-13 : le survol d'un circuit surligne ses appareils en moins de 100 ms.
#[test]
fn req13_survol_d_un_circuit() {
    let _g = gpu();
    let dir = Dir::new("survol");
    let (mut d, doc, level, _) = app(&dir);
    let a = place(&mut d, &doc, &level, "socket", [500.0, 200.0]);
    let b = place(&mut d, &doc, &level, "socket", [1500.0, 200.0]);
    let panel = d
        .ui_call(
            "elec.panel.create",
            json!({ "level_id": level, "point": [100.0, 100.0] }),
        )
        .unwrap()["panel_id"]
        .clone();
    let c = d
        .ui_call(
            "elec.circuit.create",
            json!({ "panel_id": panel, "usage": "sockets" }),
        )
        .unwrap()["circuit_id"]
        .clone();
    d.ui_call(
        "elec.circuit.assign",
        json!({ "circuit_id": c, "device_ids": [a, b] }),
    )
    .unwrap();
    let list = d.ui_call("elec.circuit.list", json!({})).unwrap();
    let ids: Vec<plancraft_model::ProjectId> =
        serde_json::from_value(list["circuits"][0]["devices"].clone()).unwrap();
    assert_eq!(ids.len(), 2);
    let t0 = Instant::now();
    d.hover_ids(ids.clone());
    assert!(t0.elapsed() < Duration::from_millis(100));
    assert_eq!(d.hovered(), ids.as_slice());
    draw(&mut d);
    d.hover_ids(Vec::new());
    assert!(d.hovered().is_empty());
}

/// Vérification de la story : deux prises posées, un tableau, un circuit Prises, les prises
/// déposées : `elec.circuit.list` donne le circuit avec 2 appareils.
#[test]
fn verification_circuit_prises() {
    let dir = Dir::new("verif");
    let (mut d, doc, level, _) = app(&dir);
    let a = place(&mut d, &doc, &level, "socket", [500.0, 200.0]);
    let b = place(&mut d, &doc, &level, "socket", [1500.0, 200.0]);
    let panel = d
        .ui_call(
            "elec.panel.create",
            json!({ "level_id": level, "point": [100.0, 100.0] }),
        )
        .unwrap()["panel_id"]
        .clone();
    let c = d
        .ui_call(
            "elec.circuit.create",
            json!({ "panel_id": panel, "usage": "sockets" }),
        )
        .unwrap();
    assert!(c.get("circuit_id").is_some());
    d.ui_call(
        "elec.circuit.assign",
        json!({ "circuit_id": c["circuit_id"], "device_ids": [a, b] }),
    )
    .unwrap();
    let list = d.ui_call("elec.circuit.list", json!({})).unwrap();
    assert_eq!(list["circuits"][0]["devices"].as_array().unwrap().len(), 2);
    assert_eq!(list["circuits"][0]["usage"], "sockets");
}

/// S24.21/REQ-05, REQ-06 : une prise masquée ne se choisit plus au clic ; choisir un outil
/// montre de nouveau son métier.
#[test]
fn s24_21_metier_masque_au_clic_et_a_l_outil() {
    let _g = gpu();
    let dir = Dir::new("visibilite");
    let (mut d, doc, level, _) = app(&dir);
    let y = face(&mut d, &doc);
    let out = d
        .execute(
            "elec.place",
            json!({ "doc": doc, "level_id": level, "kind": "socket", "point": [2000.0, y] }),
        )
        .unwrap();
    let socket = out["device_id"].as_str().unwrap().to_owned();
    if !draw(&mut d) {
        return;
    }
    let selected = |d: &mut Desktop| {
        d.execute("selection.get", json!({ "doc": doc })).unwrap()["object_ids"].clone()
    };
    let hit = |d: &mut Desktop| {
        for dy in [40.0, 80.0, 120.0, 160.0] {
            for s in [1.0, -1.0] {
                click(d, [2000.0, s * (y + dy)]).unwrap();
                if selected(d) == json!([socket]) {
                    return true;
                }
            }
        }
        false
    };
    assert!(hit(&mut d));
    d.execute(
        "view.visibility.set",
        json!({ "doc": doc, "view_id": "plan", "trades": ["structure", "rooms"] }),
    )
    .unwrap();
    draw(&mut d);
    assert!(!hit(&mut d));
    let shown = |d: &Desktop| -> Vec<String> {
        let v = d.views_state();
        let on = v["trades"].as_array().unwrap().iter();
        on.filter(|t| t["visible"] == true)
            .map(|t| t["id"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(shown(&d), ["structure", "rooms"]);
    d.set_tool("plumb-network").unwrap();
    assert_eq!(shown(&d), ["structure", "rooms", "water"]);
    d.set_tool("outlet").unwrap();
    assert_eq!(shown(&d), ["structure", "rooms", "electricity", "water"]);
    d.set_tool("place:sofa-3").unwrap();
    assert_eq!(
        shown(&d),
        ["structure", "rooms", "electricity", "water", "kitchen_bath"]
    );
    // Un métier déjà montré, ou l'outil de sélection : rien ne change.
    d.set_tool("wall").unwrap();
    d.set_tool("select").unwrap();
    assert_eq!(shown(&d).len(), 5);
}
