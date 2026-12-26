//! Tests de la story S08.6 : placement automatique des prises, points lumineux et commandes
//! (tableau « Vérification »), sur les règles du pack France (S18.5, série 2024).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{registry, CommandError, Env, Registry, Workspace};
use serde_json::{json, Value};

struct TestEnv(AtomicU64);
impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        1_796_651_100_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        let mut b = [0u8; 10];
        b[2..].copy_from_slice(&self.0.fetch_add(1, Ordering::SeqCst).to_be_bytes());
        b
    }
}

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    doc: String,
    l0: String,
    /// Murs (bas, droite, haut, gauche) de la pièce.
    walls: Vec<String>,
    room: Value,
}

impl T {
    /// Pièce intérieure `w` × `h` (faces en x = 0, x = w, y = 0, y = h), d'usage `usage` (vide : sans usage).
    fn new(w: f64, h: f64, usage: &str) -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg
            .execute(
                "project.new",
                json!({"name": "Maison", "country": "FR"}),
                &mut ws,
            )
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let l0 = ws.docs[&doc].project.levels[0].id.to_string();
        let mut t = Self {
            reg,
            ws,
            doc,
            l0: l0.clone(),
            walls: Vec::new(),
            room: Value::Null,
        };
        let out = t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[-100, -100], [w + 100.0, -100], [w + 100.0, h + 100.0], [-100, h + 100.0]], "closed": true, "thickness": 200}),
        );
        t.walls = out["wall_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect();
        t.room = t.run("room.list", json!({}))["rooms"][0]["room_id"].clone();
        let room = t.room.clone();
        if !usage.is_empty() {
            t.run("room.update", json!({"room_id": room, "usage": usage}));
        }
        t
    }
    fn exec(&mut self, name: &str, mut input: Value) -> Result<Value, CommandError> {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }
    fn run(&mut self, name: &str, input: Value) -> Value {
        self.exec(name, input)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
    }
    /// Porte de 830 sur le mur bas, à 500 mm de son départ, ouvrant vers la pièce, paumelles
    /// côté départ.
    fn door(&mut self) {
        let wall = self.walls[0].clone();
        self.run(
            "door.place",
            json!({"wall_id": wall, "offset": 500, "width": 830, "height": 2040, "kind": "swing", "hinge_side": "start", "opens_to": "left"}),
        );
    }
    /// Appareils du niveau tels qu'enregistrés (accroche comprise).
    fn devices(&mut self) -> Vec<Value> {
        serde_json::to_value(&self.ws.docs[&self.doc].project.levels[0].electrical_devices)
            .unwrap()
            .as_array()
            .unwrap()
            .clone()
    }
    fn autoplace(&mut self, input: Value) -> Value {
        self.run("elec.autoplace", input)
    }
}

fn of_type<'a>(placed: &'a Value, kind: &str) -> Vec<&'a Value> {
    placed["placed"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["type"] == kind)
        .collect()
}

/// REQ-01 : chambre vide → 3 prises, 1 point lumineux, 1 commande.
#[test]
fn req01_chambre_vide() {
    let mut t = T::new(3500.0, 3000.0, "bedroom");
    t.door();
    let out = t.autoplace(json!({}));
    assert_eq!(of_type(&out, "socket").len(), 3);
    assert_eq!(of_type(&out, "light").len(), 1);
    assert_eq!(of_type(&out, "switch").len(), 1);
    assert!(out["placed"]
        .as_array()
        .unwrap()
        .iter()
        .all(|p| p["room_id"] == t.room));
    let devices = t.devices();
    assert_eq!(devices.len(), 5);
    // Prises accrochées aux murs.
    assert!(devices
        .iter()
        .filter(|d| d["kind"] == "socket")
        .all(|d| d["wall"].is_object()));
}

/// REQ-02 : chambre avec 1 prise → 2 ajoutées ; un second appel ne pose rien.
#[test]
fn req02_existant() {
    let mut t = T::new(3500.0, 3000.0, "bedroom");
    t.door();
    let l0 = t.l0.clone();
    let mine = t.run(
        "elec.place",
        json!({"level_id": l0, "kind": "socket", "point": [3500, 1500]}),
    )["device_id"]
        .clone();
    let before = t.devices().into_iter().find(|d| d["id"] == mine).unwrap();
    let out = t.autoplace(json!({"kinds": ["socket"]}));
    assert_eq!(of_type(&out, "socket").len(), 2);
    let after = t.devices().into_iter().find(|d| d["id"] == mine).unwrap();
    assert_eq!(before, after, "appareil existant déplacé");
    let again = t.autoplace(json!({}));
    assert_eq!(of_type(&again, "socket").len(), 0);
}

/// REQ-03 : aucune prise dans le débattement de la porte ni devant une fenêtre.
#[test]
fn req03_emplacements() {
    let mut t = T::new(4000.0, 3000.0, "kitchen");
    t.door();
    let right = t.walls[1].clone();
    t.run(
        "window.place",
        json!({"wall_id": right, "offset": 1000, "width": 1200, "height": 1250, "kind": "single"}),
    );
    t.autoplace(json!({"kinds": ["socket"]}));
    let sockets: Vec<Value> = t
        .devices()
        .into_iter()
        .filter(|d| d["kind"] == "socket")
        .collect();
    assert_eq!(sockets.len(), 6);
    for s in &sockets {
        let w = s["wall"]["wall_id"].as_str().unwrap();
        let off = s["wall"]["offset"].as_f64().unwrap();
        if w == t.walls[0] {
            // Porte de 500 à 1330, vantail rabattu côté paumelles.
            assert!(
                !(-330.0..=1430.0).contains(&off),
                "prise dans le débattement : {off}"
            );
        }
        if w == t.walls[1] {
            assert!(
                !(900.0..=2300.0).contains(&off),
                "prise sous la fenêtre : {off}"
            );
        }
    }
    // Prises du plan de travail posées à 1 100 mm.
    let high = sockets
        .iter()
        .filter(|s| s["height"].as_f64().unwrap() >= 1000.0)
        .count();
    assert_eq!(high, 4);
    // Espacement.
    for (i, a) in sockets.iter().enumerate() {
        for b in &sockets[i + 1..] {
            let d = (a["point"][0].as_f64().unwrap() - b["point"][0].as_f64().unwrap())
                .hypot(a["point"][1].as_f64().unwrap() - b["point"][1].as_f64().unwrap());
            assert!(d >= 500.0 - 1e-6, "{d}");
        }
    }
}

/// REQ-04 : commande à moins de 300 mm de la porte, côté poignée, dans la pièce.
#[test]
fn req04_commande_pres_de_la_porte() {
    let mut t = T::new(3500.0, 3000.0, "bedroom");
    t.door();
    t.autoplace(json!({"kinds": ["switch"]}));
    let sw: Vec<Value> = t
        .devices()
        .into_iter()
        .filter(|d| d["kind"] == "switch")
        .collect();
    assert_eq!(sw.len(), 1);
    let s = &sw[0];
    assert_eq!(s["wall"]["wall_id"], json!(t.walls[0]));
    let off = s["wall"]["offset"].as_f64().unwrap();
    // Paumelles côté départ : la poignée est au bord 1 330.
    assert!(off > 1330.0 && off - 1330.0 < 300.0, "{off}");
    assert!(s["point"][1].as_f64().unwrap() >= 0.0 - 1e-6, "côté pièce");
}

/// REQ-05 : après le placement, `elec.check` ne signale plus d'écart de nombre.
#[test]
fn req05_controle_apres() {
    for usage in ["bedroom", "kitchen", "living", "office"] {
        let mut t = T::new(5000.0, 4500.0, usage);
        t.door();
        let keys = [
            "sockets",
            "worktop_sockets",
            "lights",
            "controls",
            "not_drawn",
        ];
        let before = t.run("elec.check", json!({}));
        assert_eq!(before["findings"][0]["key"], "not_drawn");
        t.autoplace(json!({}));
        let after = t.run("elec.check", json!({}));
        let left: Vec<&Value> = after["findings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|f| keys.contains(&f["key"].as_str().unwrap()))
            .collect();
        assert!(left.is_empty(), "{usage} : {left:?}");
    }
}

/// REQ-06 : une seule annulation retire tout ; le rejeu redonne les mêmes identifiants.
#[test]
fn req06_annulation() {
    let mut t = T::new(3500.0, 3000.0, "bedroom");
    t.door();
    let before = t.ws.docs[&t.doc].project.clone();
    let out = t.autoplace(json!({}));
    assert_eq!(out["placed"].as_array().unwrap().len(), 5);
    t.run("history.undo", json!({}));
    assert_eq!(t.ws.docs[&t.doc].project, before);
    t.run("history.redo", json!({}));
    let ids: Vec<Value> = t.devices().into_iter().map(|d| d["id"].clone()).collect();
    let placed: Vec<Value> = out["placed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["device_id"].clone())
        .collect();
    assert_eq!(ids, placed);
}

/// REQ-07 : pièce trop petite → ce qui tient et `insufficient_wall_space`.
#[test]
fn req07_mur_insuffisant() {
    let mut t = T::new(300.0, 300.0, "bedroom");
    let out = t.autoplace(json!({}));
    let w: Vec<&Value> = out["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|w| w["code"] == "insufficient_wall_space")
        .collect();
    assert_eq!(w.len(), 1);
    assert_eq!(w[0]["params"]["room_id"], t.room);
    assert!(of_type(&out, "socket").len() < 3);
    assert_eq!(of_type(&out, "light").len(), 1);
}

/// Résultat déterministe ; pièce inconnue refusée ; règle non vérifiée signalée.
#[test]
fn deterministe_et_erreurs() {
    let points = |t: &mut T| -> Vec<Value> {
        t.devices()
            .into_iter()
            .map(|d| d["point"].clone())
            .collect()
    };
    let mut a = T::new(4000.0, 3000.0, "living");
    a.door();
    let out = a.autoplace(json!({}));
    assert!(out["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w["code"] == "rule_unverified"));
    let mut b = T::new(4000.0, 3000.0, "living");
    b.door();
    b.autoplace(json!({}));
    assert_eq!(points(&mut a), points(&mut b));
    let e = a
        .exec(
            "elec.autoplace",
            json!({"room_ids": ["01900000-0000-7000-8000-0000000000ff"]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "room_not_found");
    assert_eq!(e.path, "/room_ids/0");
}

/// Une pièce à deux portes : une commande par porte, en va-et-vient.
#[test]
fn va_et_vient() {
    let mut t = T::new(4000.0, 3000.0, "living");
    t.door();
    let top = t.walls[2].clone();
    t.run(
        "door.place",
        json!({"wall_id": top, "offset": 500, "width": 830, "height": 2040, "kind": "swing", "hinge_side": "start", "opens_to": "right"}),
    );
    let out = t.autoplace(json!({"kinds": ["switch"]}));
    assert_eq!(of_type(&out, "switch").len(), 2);
    assert!(t.devices().iter().all(|d| d["kind"] == "two_way_switch"));
    // Les portes sont servies : un second appel ne pose rien.
    let again = t.autoplace(json!({"kinds": ["switch"]}));
    assert!(again["placed"].as_array().unwrap().is_empty());
}

/// Dans un couloir, une commande sert les portes voisines.
#[test]
fn couloir() {
    for (usage, n) in [("hallway", 1), ("living", 2)] {
        let mut t = T::new(4000.0, 1200.0, usage);
        t.door();
        let wall = t.walls[0].clone();
        t.run(
            "door.place",
            json!({"wall_id": wall, "offset": 2600, "width": 830, "height": 2040, "kind": "swing", "hinge_side": "start", "opens_to": "right"}),
        );
        let out = t.autoplace(json!({"kinds": ["switch"]}));
        assert_eq!(of_type(&out, "switch").len(), n, "{usage}");
    }
}

/// Les prises du plan de travail vont au-dessus des meubles bas ; rien derrière une colonne.
#[test]
fn cuisine_meublee() {
    let mut t = T::new(5000.0, 4000.0, "kitchen");
    t.door();
    let (l0, top) = (t.l0.clone(), t.walls[2].clone());
    for (kind, x, width) in [
        ("base", 1000, 1200),
        ("base", 2200, 1200),
        ("tall", 4000, 600),
    ] {
        t.run(
            "kitchen.cabinet.place",
            json!({"level_id": l0, "kind": kind, "point": [x, 4000], "width_mm": width}),
        );
    }
    t.autoplace(json!({"kinds": ["socket"]}));
    let mut above = 0;
    for d in t.devices() {
        let x = d["point"][0].as_f64().unwrap();
        let on_top = d["wall"]["wall_id"] == json!(top);
        if d["height"].as_f64().unwrap() >= 1000.0 {
            above += usize::from(on_top && (400.0..=2800.0).contains(&x));
        }
        assert!(
            !(on_top && (3700.0..=4300.0).contains(&x)),
            "derrière la colonne"
        );
    }
    assert_eq!(above, 4);
}

/// Un mur commun à deux pièces sert aux deux, chacune de son côté ; un mur démoli à aucune.
#[test]
fn cloison_et_mur_demoli() {
    let mut t = T::new(6000.0, 3000.0, "bedroom");
    t.door();
    let l0 = t.l0.clone();
    let mid = t.run(
        "wall.create",
        json!({"level_id": l0, "points": [[4000, 0], [4000, 3000]], "thickness": 100}),
    )["wall_ids"][0]
        .clone();
    let rooms = t.run("room.list", json!({}))["rooms"].clone();
    assert_eq!(rooms.as_array().unwrap().len(), 2);
    for r in rooms.as_array().unwrap() {
        t.run(
            "room.update",
            json!({"room_id": r["room_id"], "usage": "bedroom"}),
        );
    }
    t.run("phase.demolish", json!({"object_ids": [mid]}));
    let out = t.autoplace(json!({}));
    // Une seule chambre dans l'état projeté.
    assert_eq!(of_type(&out, "socket").len(), 3);
    assert!(t.devices().iter().all(|d| d["wall"]["wall_id"] != mid));
    t.run("history.undo", json!({}));
    t.run("history.undo", json!({}));
    let out = t.autoplace(json!({}));
    assert_eq!(of_type(&out, "socket").len(), 6);
    let after = t.run("elec.check", json!({}));
    assert!(after["findings"]
        .as_array()
        .unwrap()
        .iter()
        .all(|f| f["key"] != "sockets" && f["key"] != "controls"));
}

/// Avertissement `code` : ses paramètres.
fn noted<'a>(out: &'a Value, code: &str) -> Option<&'a Value> {
    out["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["code"] == code)
        .map(|w| &w["params"])
}

/// Murs doublés avant ou après la pose : toutes les prises sont proposées, et comptées ensuite.
#[test]
fn murs_doubles() {
    for before in [true, false] {
        let mut t = T::new(3500.0, 3000.0, "bedroom");
        t.door();
        let line = |t: &mut T| {
            for w in t.walls.clone() {
                t.run(
                    "lining.create",
                    json!({"wall_id": w, "side": "left", "mode": "glued", "insulation": 100, "board": 12.5}),
                );
            }
        };
        if before {
            line(&mut t);
        }
        let out = t.autoplace(json!({}));
        assert_eq!(of_type(&out, "socket").len(), 3, "{out}");
        assert_eq!(of_type(&out, "switch").len(), 1);
        if !before {
            line(&mut t);
        }
        assert!(t.autoplace(json!({}))["placed"]
            .as_array()
            .unwrap()
            .is_empty());
        let c = t.run("elec.check", json!({}));
        assert!(c["findings"]
            .as_array()
            .unwrap()
            .iter()
            .all(|f| f["key"] != "sockets" && f["key"] != "controls"));
    }
}

/// REQ-03 : rien derrière une bibliothèque ni derrière un meuble bas ; un meuble bas ne gêne pas
/// une commande posée plus haut.
#[test]
fn murs_libres_de_meubles() {
    let mut t = T::new(4000.0, 3000.0, "bedroom");
    t.door();
    let l0 = t.l0.clone();
    // Bibliothèque sur tout le mur du haut, meuble bas sur tout celui de gauche.
    for (item, point, rot, size) in [
        ("bookcase", [2000, 2850], 180, [3900, 300, 2000]),
        ("sideboard", [200, 1500], 270, [2900, 400, 800]),
    ] {
        let id = t.run(
            "library.place",
            json!({"level_id": l0, "item_id": item, "point": point, "rotation_deg": rot}),
        )["object_id"]
            .clone();
        t.run("object.resize", json!({"object_id": id, "size_mm": size}));
    }
    let out = t.autoplace(json!({}));
    assert_eq!(of_type(&out, "socket").len(), 3, "{out}");
    for d in t.devices().iter().filter(|d| d["kind"] == "socket") {
        let w = d["wall"]["wall_id"].as_str().unwrap();
        assert!(
            w == t.walls[0] || w == t.walls[1],
            "derrière un meuble : {d}"
        );
    }
}

/// Une colonne côté poignée : la commande n'est pas posée derrière elle.
#[test]
fn commande_pas_derriere_une_colonne() {
    let mut t = T::new(4000.0, 3000.0, "kitchen");
    t.door();
    let l0 = t.l0.clone();
    t.run(
        "kitchen.cabinet.place",
        json!({"level_id": l0, "kind": "tall", "point": [1700, 0], "width_mm": 600}),
    );
    let placed = t.ws.docs[&t.doc].project.levels[0].cabinets[0].clone();
    assert!(placed.wall.is_some(), "colonne adossée au mur de la porte");
    t.autoplace(json!({"kinds": ["switch"]}));
    let d = t.devices();
    assert_eq!(d.len(), 1);
    let x = d[0]["point"][0].as_f64().unwrap();
    let on_door_wall = d[0]["wall"]["wall_id"] == json!(t.walls[0]);
    assert!(
        !(on_door_wall && (1400.0..=2000.0).contains(&x)),
        "derrière la colonne : {x}"
    );
}

/// Identifiants imposés répétés ou déjà pris : refusés, rien n'est posé.
#[test]
fn identifiants_imposes() {
    let mut t = T::new(3500.0, 3000.0, "bedroom");
    let id = "01900000-0000-7000-8000-0000000000aa";
    let e = t
        .exec("elec.autoplace", json!({"device_ids": [id, id]}))
        .unwrap_err();
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("invalid_input", "/device_ids/1")
    );
    assert!(t.devices().is_empty());
    let taken = t.walls[0].clone();
    let e = t
        .exec("elec.autoplace", json!({"device_ids": [taken]}))
        .unwrap_err();
    assert_eq!(e.path, "/device_ids/0");
    t.autoplace(json!({"device_ids": [id], "kinds": ["light"]}));
    assert_eq!(t.devices()[0]["id"], id);
}

/// Pièce sans usage et salle d'eau : la réserve est dite au moment de proposer.
#[test]
fn reserves_dites() {
    let mut t = T::new(6000.0, 5000.0, "");
    let out = t.autoplace(json!({}));
    assert_eq!(of_type(&out, "socket").len(), 1);
    assert!(noted(&out, "room_usage_undefined").unwrap()["rooms"].is_string());
    assert!(noted(&out, "bathroom_zones_unchecked").is_none());
    let again = t.autoplace(json!({}));
    assert!(again["placed"].as_array().unwrap().is_empty());
    assert!(noted(&again, "room_usage_undefined").is_some());

    let mut t = T::new(3000.0, 2500.0, "shower_room");
    let out = t.autoplace(json!({}));
    assert!(noted(&out, "bathroom_zones_unchecked").is_some());
    assert!(noted(&out, "room_usage_undefined").is_none());
    // Rien de plus à poser : rien à vérifier.
    let again = t.autoplace(json!({}));
    assert!(noted(&again, "bathroom_zones_unchecked").is_none());
}

/// Cloison mince : les bibliothèques de la chambre voisine ne prennent pas l'autre face.
#[test]
fn meubles_de_la_piece_voisine() {
    for thickness in [50.0, 72.0] {
        let mut t = T::new(7000.0, 3000.0, "bedroom");
        t.door();
        let l0 = t.l0.clone();
        t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[3500, 0], [3500, 3000]], "thickness": thickness}),
        );
        for r in t.run("room.list", json!({}))["rooms"].as_array().unwrap() {
            t.run(
                "room.update",
                json!({"room_id": r["room_id"], "usage": "bedroom"}),
            );
        }
        // Dans la chambre de droite, une bibliothèque sur toute la longueur de la cloison.
        let x = 3500.0 + thickness / 2.0 + 150.0;
        let id = t.run(
            "library.place",
            json!({"level_id": l0, "item_id": "bookcase", "point": [x, 1500], "rotation_deg": 270}),
        )["object_id"]
            .clone();
        t.run(
            "object.resize",
            json!({"object_id": id, "size_mm": [2900, 300, 2000]}),
        );
        let out = t.autoplace(json!({"kinds": ["socket"]}));
        assert_eq!(of_type(&out, "socket").len(), 6, "{thickness} : {out}");
        assert!(noted(&out, "insufficient_wall_space").is_none());
        // La cloison : libre à gauche, derrière la bibliothèque à droite.
        let face = |side: f64| 3500.0 + side * thickness / 2.0;
        let on = |t: &mut T, x: f64| {
            t.devices()
                .iter()
                .filter(|d| (d["point"][0].as_f64().unwrap() - x).abs() < 1e-6)
                .count()
        };
        assert!(on(&mut t, face(-1.0)) > 0, "face libre inutilisée");
        assert_eq!(on(&mut t, face(1.0)), 0, "derrière la bibliothèque");
    }
}

/// REQ-04 : porte dans une cloison entre deux chambres. Les commandes sont dos à dos, chacune à
/// moins de 300 mm de la porte, posées ensemble ou l'une après l'autre.
#[test]
fn commandes_dos_a_dos() {
    for thickness in [72.0, 100.0] {
        for together in [true, false] {
            let mut t = T::new(7000.0, 3000.0, "bedroom");
            let l0 = t.l0.clone();
            let wall = t.run(
                "wall.create",
                json!({"level_id": l0, "points": [[3500, 0], [3500, 3000]], "thickness": thickness}),
            )["wall_ids"][0]
                .clone();
            t.run(
                "door.place",
                json!({"wall_id": wall, "offset": 500, "width": 830, "height": 2040, "kind": "swing", "hinge_side": "start", "opens_to": "left"}),
            );
            let rooms = t.run("room.list", json!({}))["rooms"].clone();
            let ids: Vec<Value> = rooms
                .as_array()
                .unwrap()
                .iter()
                .map(|r| r["room_id"].clone())
                .collect();
            for id in &ids {
                t.run("room.update", json!({"room_id": id, "usage": "bedroom"}));
            }
            if together {
                t.autoplace(json!({"kinds": ["switch"]}));
            } else {
                for id in &ids {
                    t.autoplace(json!({"kinds": ["switch"], "room_ids": [id]}));
                }
            }
            let sides: Vec<(Value, f64)> = t
                .devices()
                .iter()
                .map(|d| {
                    assert_eq!(d["wall"]["wall_id"], wall);
                    let off = d["wall"]["offset"].as_f64().unwrap();
                    (d["wall"]["side"].clone(), off - 1330.0)
                })
                .collect();
            assert_eq!(sides.len(), 2, "{thickness}");
            assert_ne!(sides[0].0, sides[1].0);
            assert!(
                sides.iter().all(|s| s.1 > 0.0 && s.1 < 300.0),
                "{thickness} {together} : {sides:?}"
            );
        }
    }
}
