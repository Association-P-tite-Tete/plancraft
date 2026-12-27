//! Réseaux sur les vues posées (S08.7) : cheminement électrique de principe et conduites, en plan
//! et sur les vues verticales d'une feuille.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{Env, Registry, Workspace};
use plancraft_model::{ProjectId, Sheet};
use plancraft_render::command::registry;
use plancraft_render::sheet::sheet_scene;
use plancraft_render::Scene;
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
    level: String,
}

impl T {
    fn new() -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg
            .execute("project.new", json!({"name": "Maison"}), &mut ws)
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let level = ws.docs[&doc].project.levels[0].id.to_string();
        Self {
            reg,
            ws,
            doc,
            level,
        }
    }

    fn ok(&mut self, name: &str, mut input: Value) -> Value {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute(name, input, &mut self.ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output
    }

    fn id(v: &Value) -> String {
        v.as_str().unwrap().to_owned()
    }

    fn err(&mut self, name: &str, mut input: Value) -> String {
        input["doc"] = self.doc.clone().into();
        match self.reg.execute(name, input, &mut self.ws) {
            Ok(_) => panic!("{name} : erreur attendue"),
            Err(e) => e.code.to_string(),
        }
    }

    fn sheet(&self) -> &Sheet {
        &self.ws.docs[&self.doc].project.sheets[0]
    }

    fn scene(&self) -> Scene {
        sheet_scene(&self.ws.docs[&self.doc].project, self.sheet()).unwrap()
    }
}

/// Maison de deux niveaux : tableau au RDC contre le mur sud, prise au RDC, lampe à l'étage,
/// colonne d'eau froide au nord, coupe vers le nord et feuille A1.
struct House {
    t: T,
    upper: String,
    socket: String,
    light: String,
    panel: String,
    circuits: [String; 2],
    section: String,
    sheet: String,
}

fn house() -> House {
    let mut t = T::new();
    let l = t.level.clone();
    let upper = T::id(&t.ok("level.create", json!({"name": "R+1", "kind": "storey", "elevation": 2700, "storey_height": 2700, "floor_thickness": 200}))["level_id"]);
    for level in [&l, &upper] {
        t.ok(
            "wall.create",
            json!({"level_id": level, "points": [[0, 0], [8000, 0], [8000, 6000], [0, 6000]], "closed": true, "thickness": 200}),
        );
    }
    let mut place = |level: &str, kind: &str, point: Value, height: i32| {
        T::id(
            &t.ok(
                "elec.place",
                json!({"level_id": level, "kind": kind, "point": point, "height": height}),
            )["device_id"],
        )
    };
    let socket = place(&l, "socket", json!([6000, 5900]), 300);
    let light = place(&upper, "wall_light", json!([3000, 5900]), 1800);
    let panel = T::id(
        &t.ok(
            "elec.panel.create",
            json!({"level_id": l, "point": [1000, 150]}),
        )["panel_id"],
    );
    let mut circuit = |usage: &str, device: &str| {
        let id = T::id(
            &t.ok(
                "elec.circuit.create",
                json!({"panel_id": panel, "usage": usage}),
            )["circuit_id"],
        );
        t.ok(
            "elec.circuit.assign",
            json!({"circuit_id": id, "device_ids": [device]}),
        );
        id
    };
    let circuits = [circuit("sockets", &socket), circuit("lighting", &light)];
    t.ok(
        "plumb.pipe.create",
        json!({"level_id": l, "network": "cold", "points": [[7000, 5800, 100], [7000, 5800, 2300]]}),
    );
    let section = T::id(
        &t.ok(
            "section.create",
            json!({"level_id": l, "line": [[-1000, 3000], [9000, 3000]], "look": "left", "name": "A"}),
        )["view_id"],
    );
    let sheet = T::id(
        &t.ok(
            "sheet.create",
            json!({"name": "Réseaux", "format": "A1", "orientation": "landscape"}),
        )["sheet_id"],
    );
    House {
        t,
        upper,
        socket,
        light,
        panel,
        circuits,
        section,
        sheet,
    }
}

fn routes(h: &mut House, input: Value) -> Vec<Value> {
    let out = h.t.ok("elec.route.list", input);
    assert_eq!(out["indicative"], true);
    out["routes"].as_array().unwrap().clone()
}

/// REQ-01, REQ-03, REQ-04 : un tracé par appareil, du tableau au point de pose ; il suit une
/// modification.
#[test]
fn req01_trace_du_tableau_aux_appareils() {
    let mut h = house();
    let all = routes(&mut h, json!({}));
    assert_eq!(all.len(), 2);
    let socket = &all[0];
    assert_eq!(socket["family"], "sockets");
    assert_eq!(socket["device_id"], h.socket.as_str());
    let points: Vec<[f64; 3]> = serde_json::from_value(socket["points"].clone()).unwrap();
    // Départ au tableau, montée, trajets d'équerre, descente à la prise.
    assert_eq!(points[0][2], 1400.0);
    let end = points[points.len() - 1];
    assert_eq!([end[0], end[1].round(), end[2]], [6000.0, 5900.0, 300.0]);
    for w in points.windows(2) {
        let moved = (0..3)
            .filter(|k| (w[0][*k] - w[1][*k]).abs() > 1e-6)
            .count();
        assert_eq!(moved, 1, "{w:?}");
    }
    let length: f64 = points
        .windows(2)
        .map(|w| (0..3).map(|k| (w[0][k] - w[1][k]).abs()).sum::<f64>())
        .sum();
    assert_eq!(socket["length_mm"], length.round());
    // La lampe est à l'étage : le tracé passe au-dessus du plancher.
    let light: Vec<[f64; 3]> = serde_json::from_value(all[1]["points"].clone()).unwrap();
    assert_eq!(light[light.len() - 1][2], 2700.0 + 1800.0);
    let socket_id = h.socket.clone();
    h.t.ok(
        "elec.update",
        json!({"device_id": socket_id, "height": 1100}),
    );
    let moved = routes(&mut h, json!({}));
    let points = moved[0]["points"].as_array().unwrap();
    assert_eq!(points[points.len() - 1][2], 1100.0);
}

/// REQ-02 : l'arrivée part du raccordement du terrain.
#[test]
fn req02_arrivee_depuis_le_raccordement() {
    let mut h = house();
    h.t.ok(
        "site.feature.place",
        json!({"kind": "electricity", "points": [[-600, -7000], [-600, -1500]]}),
    );
    let all = routes(&mut h, json!({}));
    assert_eq!(all.len(), 3);
    let supply = &all[0];
    assert_eq!(supply["family"], "supply");
    assert!(supply.get("device_id").is_none());
    let points: Vec<[f64; 3]> = serde_json::from_value(supply["points"].clone()).unwrap();
    assert_eq!(points[0], [-600.0, -7000.0, -600.0]);
    assert_eq!(points[points.len() - 1], [1000.0, 150.0, 1400.0]);
}

/// REQ-08 et filtres.
#[test]
fn req08_filtres_et_erreurs() {
    let mut h = house();
    let (panel, circuit, light) = (h.panel.clone(), h.circuits[1].clone(), h.light.clone());
    assert_eq!(routes(&mut h, json!({"panel_id": panel})).len(), 2);
    let one = routes(&mut h, json!({"circuit_id": circuit}));
    assert_eq!(one.len(), 1);
    assert_eq!(one[0]["device_id"], light.as_str());
    let nil = ProjectId::nil().to_string();
    assert_eq!(
        h.t.err("elec.route.list", json!({"panel_id": nil})),
        "panel_not_found"
    );
    assert_eq!(
        h.t.err("elec.route.list", json!({"circuit_id": nil})),
        "circuit_not_found"
    );
}

/// REQ-03, REQ-05, REQ-07 : la coupe posée montre conduites et tracés au-delà de son plan, à
/// leur altitude, le bâtiment en gris ; sans réseau demandé, rien ne change.
#[test]
fn req05_reseaux_sur_une_coupe() {
    let mut h = house();
    let input = json!({"sheet_id": h.sheet, "view_id": h.section, "rect_mm": [20, 100, 380, 400], "scale": "1:50"});
    let vp = h.t.ok("viewport.add", input)["viewport_id"].clone();
    let plain = h.t.scene();
    assert!(plain.items.iter().all(|it| !it.category.contains('/')));
    h.t.ok(
        "viewport.update",
        json!({"viewport_id": vp, "networks": ["plumbing", "electrical", "plumbing"]}),
    );
    let listed = h.t.ok("sheet.list", json!({}));
    assert_eq!(
        listed["sheets"][0]["viewports"][0]["networks"],
        json!(["electrical", "plumbing"])
    );
    let scene = h.t.scene();
    let find = |c: &str| {
        scene
            .items
            .iter()
            .filter(|it| it.category == c)
            .collect::<Vec<_>>()
    };
    // Conduite de 2,2 m au 1:50.
    let cold = find("plomberie/pipe_cold");
    assert_eq!(cold.len(), 1);
    let b = cold[0].bbox();
    assert!((b[3] - b[1] - 2200.0 / 50.0).abs() < 1e-6, "{b:?}");
    assert!(!find("electricite/route_socket").is_empty());
    assert!(!find("electricite/route_light").is_empty());
    assert!(!find("electricite/section_cut").is_empty() && find("section_cut").is_empty());
    let text = |x: &str| scene.items.iter().any(|it| it.text.as_deref() == Some(x));
    assert!(text("Électricité : cheminement de principe") && text("Eau et évacuations"));
    // Le tableau est derrière l'observateur : ni coffret, ni montée au-dessus de lui.
    assert!(find("electricite/electrical_board").is_empty());
    h.t.ok(
        "viewport.update",
        json!({"viewport_id": vp, "networks": []}),
    );
    assert_eq!(h.t.scene().items.len(), plain.items.len());
}

/// REQ-05 : une façade montre tout le cheminement par transparence, coffrets compris.
#[test]
fn req05_reseaux_sur_une_facade() {
    let mut h = house();
    let id = h.t.ok(
        "elevation.create",
        json!({"kind": "facade", "direction": "south"}),
    )["view_ids"][0]
        .clone();
    h.t.ok(
        "viewport.add",
        json!({"sheet_id": h.sheet, "view_id": id, "rect_mm": [20, 100, 380, 400], "networks": ["electrical"]}),
    );
    let scene = h.t.scene();
    let has = |c: &str| scene.items.iter().any(|it| it.category == c);
    assert!(has("electricite/electrical_board") && has("electricite/route_socket"));
    assert!(has("electricite/elevation") && !has("plomberie/pipe_cold"));
}

/// REQ-06 : un plan montre le cheminement qui dessert son niveau.
#[test]
fn req06_cheminement_en_plan() {
    let mut h = house();
    let level = h.upper.clone();
    let view = h.t.ok(
        "view.save",
        json!({"name": "Élec", "level_id": level, "scale": "1:50", "style_id": "electricite"}),
    )["view_id"]
        .clone();
    h.t.ok(
        "viewport.add",
        json!({"sheet_id": h.sheet, "view_id": view, "rect_mm": [20, 100, 380, 400], "networks": ["electrical"]}),
    );
    let scene = h.t.scene();
    let count = |c: &str| scene.items.iter().filter(|it| it.category == c).count();
    assert_eq!(count("electricite/route_light"), 1);
    assert_eq!(count("electricite/route_socket"), 0);
}

/// REQ-09 : une commande liée rejoint son point lumineux, une prise de communication part du
/// tableau faute de coffret.
#[test]
fn req09_commandes_et_communication() {
    let mut h = house();
    let (l, upper) = (h.t.level.clone(), h.upper.clone());
    let switch = T::id(
        &h.t.ok(
            "elec.place",
            json!({"level_id": upper, "kind": "switch", "point": [100, 3000], "height": 1100}),
        )["device_id"],
    );
    let light = h.light.clone();
    h.t.ok(
        "elec.link",
        json!({"control_id": switch, "target_ids": [light]}),
    );
    let rj = T::id(
        &h.t.ok(
            "elec.place",
            json!({"level_id": l, "kind": "rj45", "point": [7900, 4000], "height": 300}),
        )["device_id"],
    );
    let all = routes(&mut h, json!({}));
    let of = |family: &str| {
        let found: Vec<&Value> = all.iter().filter(|r| r["family"] == family).collect();
        assert_eq!(found.len(), 1, "{family}");
        found[0].clone()
    };
    let control = of("control");
    assert_eq!(control["device_id"], switch.as_str());
    assert_eq!(control["circuit_id"], h.circuits[1].as_str());
    let p = control["points"].as_array().unwrap();
    assert_eq!(p[0], json!([100.0, 3000.0, 3800.0]));
    assert_eq!(p[p.len() - 1], json!([3000.0, 5900.0, 4500.0]));
    let network = of("network");
    assert_eq!(network["device_id"], rj.as_str());
    let p = network["points"].as_array().unwrap();
    assert_eq!(p[0][2], 1400.0);
    assert_eq!(p[p.len() - 1], json!([7900.0, 4000.0, 300.0]));
}

/// REQ-10 : un parcours qui traverserait une trémie passe à côté.
#[test]
fn req10_trace_a_cote_de_la_tremie() {
    let mut h = house();
    let upper = h.upper.clone();
    let inside = |r: &Value| {
        let p: Vec<[f64; 3]> = serde_json::from_value(r["points"].clone()).unwrap();
        p.windows(2).any(|w| {
            (0..=100).any(|i| {
                let t = f64::from(i) / 100.0;
                let q = [
                    w[0][0] + t * (w[1][0] - w[0][0]),
                    w[0][1] + t * (w[1][1] - w[0][1]),
                ];
                q[0] > 5000.0 && q[0] < 7000.0 && q[1] > 2000.0 && q[1] < 4000.0
            })
        })
    };
    assert!(inside(&routes(&mut h, json!({}))[0]));
    h.t.ok(
        "slab_opening.create",
        json!({"level_id": upper, "polygon": [[5000, 2000], [7000, 2000], [7000, 4000], [5000, 4000]], "usage": "stairs"}),
    );
    let all = routes(&mut h, json!({}));
    assert!(!inside(&all[0]));
}
