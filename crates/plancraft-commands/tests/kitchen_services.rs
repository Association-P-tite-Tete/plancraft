//! Tests de la story S10.4 : élévations de cuisine cotées et liaison élec/plomberie (tableau
//! « Vérification »).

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
    /// Murs (bas, droite, haut, gauche) de la pièce intérieure 3470 × 2500 : faces intérieures
    /// en y = 0, x = 3470, y = 2500, x = 0. Le mur de gauche est tracé de haut en bas depuis
    /// y = 2600.
    walls: Vec<String>,
}

impl T {
    fn new() -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg
            .execute("project.new", json!({"name": "Cuisine"}), &mut ws)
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
        };
        let out = t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[-100, -100], [3570, -100], [3570, 2600], [-100, 2600]], "closed": true, "thickness": 200}),
        );
        t.walls = out["wall_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect();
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
    fn on_wall(&mut self, wall: usize, kind: &str, width: f64, offset: f64) -> Value {
        let w = self.walls[wall].clone();
        let l0 = self.l0.clone();
        self.run(
            "kitchen.cabinet.place",
            json!({"level_id": l0, "kind": kind, "width_mm": width, "wall_id": w, "side": "left", "offset": offset}),
        )["cabinet_id"]
            .clone()
    }
    /// Quatre meubles bas de 60 sur le mur du bas, de x = 0 à x = 2400.
    fn four(&mut self) -> Vec<Value> {
        (0..4)
            .map(|i| self.on_wall(0, "base", 600.0, 100.0 + 600.0 * i as f64))
            .collect()
    }
    fn elevations(&mut self) -> Value {
        let l0 = self.l0.clone();
        self.run("kitchen.elevations", json!({"level_id": l0}))
    }
    fn sync(&mut self, extra: Value) -> Value {
        let mut input = json!({"level_id": self.l0.clone()});
        for (k, v) in extra.as_object().unwrap() {
            input[k] = v.clone();
        }
        self.run("kitchen.services.sync", input)
    }
    fn socket(&mut self, point: [f64; 2], height: f64) -> Value {
        let l0 = self.l0.clone();
        self.run(
            "elec.place",
            json!({"level_id": l0, "kind": "socket", "point": point, "height": height}),
        )["device_id"]
            .clone()
    }
    fn dims(&mut self, view: &Value) -> Vec<Value> {
        self.run("dimension.list", json!({"view_id": view}))["dimensions"]["dimensions"]
            .as_array()
            .unwrap()
            .clone()
    }
    fn lines_of(&mut self, view: &Value, id: &Value) -> Vec<Value> {
        self.run("elevation.drawing", json!({"view_id": view}))["drawing"]["lines"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|l| &l["object_id"] == id)
            .cloned()
            .collect()
    }
    fn devices(&mut self) -> Vec<Value> {
        self.run("elec.list", json!({}))["devices"]
            .as_array()
            .unwrap()
            .clone()
    }
}

fn values(dims: &[Value], kind: &str) -> Vec<f64> {
    dims.iter()
        .filter(|d| d["kind"] == kind)
        .map(|d| d["value"].as_f64().unwrap())
        .collect()
}

fn min_u(lines: &[Value]) -> f64 {
    lines
        .iter()
        .flat_map(|l| [l["a"][0].as_f64().unwrap(), l["b"][0].as_f64().unwrap()])
        .fold(f64::INFINITY, f64::min)
}

/// REQ-01 : cuisine en L : deux élévations, gardées au second appel ; l'annulation les retire.
#[test]
fn req01_cuisine_en_l_deux_elevations() {
    let mut t = T::new();
    t.four();
    t.on_wall(3, "base", 600.0, 100.0);
    t.on_wall(3, "base", 600.0, 700.0);
    let out = t.elevations();
    assert_eq!(out["view_ids"].as_array().unwrap().len(), 2, "{out}");
    assert_eq!(out["created"], out["view_ids"]);
    let list = t.run("elevation.list", json!({}));
    let walls: Vec<&Value> = list["elevations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| &e["wall_id"])
        .collect();
    assert!(walls.contains(&&json!(t.walls[0])), "{list}");
    assert!(walls.contains(&&json!(t.walls[3])), "{list}");
    assert_eq!(
        list["elevations"][0]["name"], "Élévation cuisine 1",
        "{list}"
    );
    // Second appel : rien de plus.
    let again = t.elevations();
    assert_eq!(again["view_ids"], out["view_ids"]);
    assert_eq!(again["created"], json!([]));
    t.run("history.undo", json!({}));
    t.run("history.undo", json!({}));
    let list = t.run("elevation.list", json!({}));
    assert_eq!(list["elevations"], json!([]), "{list}");
    // Niveau inconnu.
    let e = t
        .exec(
            "kitchen.elevations",
            json!({"level_id": "019bf000-0000-7000-8000-000000000000"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "level_not_found");
}

/// REQ-02 : cotes des modules et des hauteurs (plan de travail, crédence, meubles hauts).
#[test]
fn req02_cotes_modules_et_hauteurs() {
    let mut t = T::new();
    let ids = t.four();
    for i in 0..4 {
        t.on_wall(0, "wall", 600.0, 100.0 + 600.0 * i as f64);
    }
    let wt = t.run("kitchen.worktop.create", json!({"cabinet_ids": ids}))["worktop_id"].clone();
    t.run("kitchen.backsplash.create", json!({"worktop_id": wt}));
    let view = t.elevations()["view_ids"][0].clone();
    let dims = t.dims(&view);
    let widths = values(&dims, "module_widths");
    assert_eq!(
        widths.iter().filter(|w| **w == 600.0).count(),
        8,
        "{widths:?}"
    );
    let heights = values(&dims, "fitting_heights");
    assert!(
        heights.contains(&908.0),
        "sol → dessus du plan : {heights:?}"
    );
    assert!(heights.contains(&542.0), "crédence : {heights:?}");
    assert!(
        heights
            .iter()
            .any(|h| *h > 500.0 && *h < 1000.0 && *h != 908.0),
        "meuble haut : {heights:?}"
    );
    // Le dessin montre meubles, plan et crédence.
    assert!(!t.lines_of(&view, &ids[0]).is_empty());
    assert!(!t.lines_of(&view, &wt).is_empty());
}

/// REQ-03 : prise à 1100 au-dessus du sol, contre le mur : reportée et cotée à 1100.
#[test]
fn req03_prise_cotee() {
    let mut t = T::new();
    let ids = t.four();
    t.run("kitchen.worktop.create", json!({"cabinet_ids": ids}));
    let dev = t.socket([300.0, 0.0], 1100.0);
    let view = t.elevations()["view_ids"][0].clone();
    assert!(!t.lines_of(&view, &dev).is_empty(), "prise dessinée");
    let dims = t.dims(&view);
    let service: Vec<&Value> = dims
        .iter()
        .filter(|d| {
            d["kind"] == "service_height" && d["objects"].as_array().unwrap().contains(&dev)
        })
        .collect();
    assert_eq!(service.len(), 1, "{dims:?}");
    assert_eq!(service[0]["value"], 1100.0);
}

/// REQ-04 : four sans sortie dédiée : besoin listé ; rien n'est créé sans `create`.
#[test]
fn req04_besoin_non_couvert() {
    let mut t = T::new();
    let col = t.on_wall(0, "tall", 600.0, 100.0);
    let oven = t.run(
        "kitchen.appliance.place",
        json!({"kind": "oven", "host_cabinet_id": col}),
    )["appliance_id"]
        .clone();
    let out = t.sync(json!({}));
    assert_eq!(out["missing"].as_array().unwrap().len(), 1, "{out}");
    let m = &out["missing"][0];
    assert_eq!(m["appliance_id"], oven);
    assert_eq!(m["need"]["kind"], "electrical");
    assert_eq!(m["need"]["device"], "oven");
    assert_eq!(out["created"], json!([]));
    assert!(t.devices().is_empty());
    // Une sortie four proche couvre le besoin.
    let l0 = t.l0.clone();
    t.run(
        "elec.place",
        json!({"level_id": l0, "kind": "oven", "point": [400, 0], "height": 150}),
    );
    assert_eq!(t.sync(json!({}))["missing"], json!([]));
    // worktop_outlets sans create : refusé.
    let e = t
        .exec(
            "kitchen.services.sync",
            json!({"level_id": t.l0.clone(), "worktop_outlets": 2}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

/// REQ-05 : `create` pose la sortie four au dos de l'appareil, à sa hauteur par défaut, et
/// l'arrivée d'eau de l'évier ; une seule annulation retire tout.
#[test]
fn req05_creation_des_points() {
    let mut t = T::new();
    let ids = t.four();
    let col = t.on_wall(0, "tall", 600.0, 2500.0);
    t.run(
        "kitchen.appliance.place",
        json!({"kind": "oven", "host_cabinet_id": col}),
    );
    let wt = t.run("kitchen.worktop.create", json!({"cabinet_ids": ids}))["worktop_id"].clone();
    t.run(
        "kitchen.appliance.place",
        json!({"kind": "sink", "worktop_id": wt}),
    );
    let out = t.sync(json!({"create": true}));
    assert_eq!(out["created"].as_array().unwrap().len(), 2, "{out}");
    assert_eq!(out["missing"], json!([]), "{out}");
    let devs = t.devices();
    assert_eq!(devs.len(), 1);
    assert_eq!(devs[0]["kind"], "oven");
    assert_eq!(devs[0]["height"], 150.0);
    assert_eq!(
        devs[0]["wall_id"],
        json!(t.walls[0]),
        "accrochée au mur : {devs:?}"
    );
    let fixtures = t.run("plumb.fixture.list", json!({}));
    assert_eq!(
        fixtures["fixtures"].as_array().unwrap().len(),
        1,
        "{fixtures}"
    );
    // Second appel : rien à créer.
    assert_eq!(t.sync(json!({"create": true}))["created"], json!([]));
    t.run("history.undo", json!({}));
    t.run("history.undo", json!({}));
    assert!(t.devices().is_empty());
    let fixtures = t.run("plumb.fixture.list", json!({}));
    assert_eq!(fixtures["fixtures"], json!([]), "{fixtures}");
}

/// Lave-vaisselle près d'un angle (#517) : son point d'eau est contre le mur de son dos, à sa place et
/// à son orientation, dans les quatre sens ; en îlot, il n'est accroché à aucun mur.
#[test]
fn point_d_eau_dans_un_angle() {
    // Centre, orientation, mur au dos ; appareil de 600 × 570 mm, un autre mur à 15 mm ou moins.
    let cases = [
        ([3185.0, 300.0], 90.0, Some(1)),
        ([3185.0, 2215.0], 90.0, Some(1)),
        ([300.0, 285.0], 0.0, Some(0)),
        ([285.0, 285.0], 270.0, Some(3)),
        ([300.0, 2215.0], 180.0, Some(2)),
        ([1700.0, 350.0], 180.0, None),
    ];
    for (point, rotation, wall) in cases {
        let mut t = T::new();
        let l0 = t.l0.clone();
        t.run(
            "kitchen.appliance.place",
            json!({"level_id": l0, "kind": "dishwasher", "point": point, "rotation_deg": rotation}),
        );
        let out = t.sync(json!({"create": true}));
        assert_eq!(out["missing"], json!([]), "{out}");
        let list = t.run("plumb.fixture.list", json!({}));
        let f = &list["fixtures"][0];
        let id = f["fixture_id"].as_str().unwrap();
        let level = &t.ws.docs[&t.doc].project.levels[0];
        let o = level.objects.iter().find(|o| o.id.to_string() == id);
        let o = o.unwrap().clone();
        assert_eq!((o.point, o.rotation_deg), (point, rotation), "{o:?}");
        let on = o.wall.map(|a| a.wall_id.to_string());
        assert_eq!(on, wall.map(|k: usize| t.walls[k].clone()), "{point:?}");
        t.run("history.undo", json!({}));
        t.run("history.redo", json!({}));
        assert_eq!(t.run("plumb.fixture.list", json!({})), list);
    }
}

/// REQ-06 : quatre prises au-dessus du plan de travail ; celles déjà posées comptent.
#[test]
fn req06_prises_de_plan() {
    let mut t = T::new();
    let ids = t.four();
    t.run("kitchen.worktop.create", json!({"cabinet_ids": ids}));
    let out = t.sync(json!({"create": true, "worktop_outlets": 4}));
    assert_eq!(out["created"].as_array().unwrap().len(), 4, "{out}");
    let devs = t.devices();
    assert_eq!(devs.len(), 4);
    for d in &devs {
        assert_eq!(d["kind"], "socket");
        assert_eq!(d["height"], 1100.0);
        assert!(d["wall_id"].is_string(), "contre le mur : {d}");
    }
    let again = t.sync(json!({"create": true, "worktop_outlets": 4}));
    assert_eq!(again["created"], json!([]), "{again}");
    let more = t.sync(json!({"create": true, "worktop_outlets": 5}));
    assert_eq!(more["created"].as_array().unwrap().len(), 1, "{more}");
}

/// REQ-07 : meuble déplacé : élévation et besoins à jour.
#[test]
fn req07_mise_a_jour() {
    let mut t = T::new();
    let col = t.on_wall(0, "tall", 600.0, 100.0);
    t.run(
        "kitchen.appliance.place",
        json!({"kind": "oven", "host_cabinet_id": col}),
    );
    t.sync(json!({"create": true}));
    let view = t.elevations()["view_ids"][0].clone();
    let before = min_u(&t.lines_of(&view, &col));
    assert_eq!(t.sync(json!({}))["missing"], json!([]));
    // La colonne part à l'autre bout du mur : la sortie four n'est plus à portée.
    let w = t.walls[0].clone();
    t.run(
        "kitchen.cabinet.update",
        json!({"cabinet_id": col, "wall_id": w, "side": "left", "offset": 2900}),
    );
    let after = min_u(&t.lines_of(&view, &col));
    assert!(
        ((before - after).abs() - 2800.0).abs() < 1.0,
        "{before} → {after}"
    );
    let out = t.sync(json!({}));
    assert_eq!(out["missing"].as_array().unwrap().len(), 1, "{out}");
}

/// REQ-08 : prise derrière un meuble haut, prise dans une découpe : conflits signalés.
#[test]
fn req08_conflits() {
    let mut t = T::new();
    let ids = t.four();
    let haut = t.on_wall(0, "wall", 600.0, 100.0);
    let wt = t.run("kitchen.worktop.create", json!({"cabinet_ids": ids}))["worktop_id"].clone();
    t.run(
        "kitchen.appliance.place",
        json!({"kind": "sink", "worktop_id": wt, "point": [1500, 310]}),
    );
    let ok = t.socket([1000.0, 0.0], 1100.0);
    let cachee = t.socket([300.0, 0.0], 1600.0);
    let l0 = t.l0.clone();
    let dans = t.run(
        "elec.place",
        json!({"level_id": l0, "kind": "socket", "point": [1500, 310], "height": 900}),
    )["device_id"]
        .clone();
    let out = t.sync(json!({}));
    let c = out["conflicts"].as_array().unwrap();
    assert_eq!(c.len(), 2, "{out}");
    assert!(c.iter().any(|c| c["kind"] == "behind_wall_cabinet"
        && c["object_id"] == cachee
        && c["obstacle_id"] == haut));
    assert!(c.iter().any(|c| c["kind"] == "in_cutout"
        && c["object_id"] == dans
        && c["obstacle_id"] == wt
        && c["cutout_id"].is_string()));
    assert!(!c.iter().any(|c| c["object_id"] == ok));
}

/// #514 : un mur qui borde deux pièces du même côté a une élévation par pièce meublée, chacune
/// avec ses meubles seulement ; elle suit sa pièce quand le mur est coupé.
#[test]
fn elevation_par_piece_d_un_mur_commun() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    // Cloison à x = 2 000 : le milieu du mur du bas (x = 1 735) est dans la pièce de gauche.
    let bottom = t.walls[0].clone();
    t.run(
        "wall.create",
        json!({"level_id": l0, "points": [[2000, -100], [2000, 2600]], "thickness": 100}),
    );
    let rooms = t.run("room.list", json!({"level_id": l0}));
    assert_eq!(rooms["rooms"].as_array().unwrap().len(), 2, "{rooms}");
    let right = t.on_wall(0, "base", 600.0, 2500.0);
    // Une pièce qui ne borde pas ce côté du mur est refusée.
    let e = t
        .exec(
            "elevation.create",
            json!({"kind": "interior", "wall_id": bottom, "side": "right", "room_id": rooms["rooms"][0]["room_id"]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    let out = t.elevations();
    let views = out["view_ids"].as_array().unwrap().clone();
    assert_eq!(views.len(), 1, "{out}");
    assert!(!t.lines_of(&views[0], &right).is_empty());
    let left = t.on_wall(0, "base", 600.0, 600.0);
    let out = t.elevations();
    assert_eq!(out["view_ids"].as_array().unwrap().len(), 2, "{out}");
    assert_eq!(out["created"].as_array().unwrap().len(), 1);
    let other = out["created"][0].clone();
    assert!(t.lines_of(&other, &right).is_empty());
    assert!(!t.lines_of(&other, &left).is_empty());
    assert!(t.lines_of(&views[0], &left).is_empty());
    assert_eq!(values(&t.dims(&other), "module_widths"), vec![600.0]);
    assert_eq!(t.elevations()["created"], json!([]));
    // Mur coupé au droit de la cloison : chaque élévation garde sa pièce.
    t.run("wall.split", json!({"wall_id": bottom, "at": 2100}));
    assert!(!t.lines_of(&views[0], &right).is_empty());
    assert!(!t.lines_of(&other, &left).is_empty());
    assert_eq!(t.elevations()["created"], json!([]));
}

/// #514 : pièces réunies puis recoupées : l'élévation dit que sa pièce a disparu, et
/// `kitchen.elevations` la répare au lieu d'en créer un doublon.
#[test]
fn elevation_dont_la_piece_a_disparu() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    let partition =
        json!({"level_id": l0, "points": [[2000, -100], [2000, 2600]], "thickness": 100});
    let wall = t.run("wall.create", partition.clone())["wall_ids"][0].clone();
    let right = t.on_wall(0, "base", 600.0, 2500.0);
    let view = t.elevations()["view_ids"][0].clone();
    let note = |t: &mut T| {
        let d = t.run("elevation.drawing", json!({"view_id": view}));
        !d["drawing"]["texts"].as_array().unwrap().is_empty()
    };
    assert!(!note(&mut t));
    t.run("wall.delete", json!({"wall_id": wall}));
    // Une seule pièce devant le mur : rien à dire.
    assert!(!note(&mut t));
    t.run("wall.create", partition);
    if t.lines_of(&view, &right).is_empty() {
        assert!(note(&mut t));
    }
    let out = t.elevations();
    assert_eq!(out["view_ids"], json!([view]), "{out}");
    assert_eq!(out["created"], json!([]));
    assert!(!note(&mut t));
    assert!(!t.lines_of(&view, &right).is_empty());
}

/// #514 : un ancien historique n'a qu'un identifiant par mur ; la seconde élévation en reçoit un.
#[test]
fn ancien_historique_un_identifiant_par_mur() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    t.run(
        "wall.create",
        json!({"level_id": l0, "points": [[2000, -100], [2000, 2600]], "thickness": 100}),
    );
    t.on_wall(0, "base", 600.0, 600.0);
    t.on_wall(0, "base", 600.0, 2500.0);
    let id = "01a24f84-4c00-7000-8000-00000000abcd";
    let out = t.run("kitchen.elevations", json!({"level_id": l0, "ids": [id]}));
    let views = out["view_ids"].as_array().unwrap();
    assert_eq!(views.len(), 2, "{out}");
    assert_eq!(views[0], id);
}
