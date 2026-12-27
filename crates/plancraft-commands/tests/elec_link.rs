//! Tests de la story S08.2 : liaisons de commande (tableau « Vérification »).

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
}

impl T {
    /// Couloir de 6000 × 1200 (murs de 200).
    fn new() -> Self {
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
        let mut t = Self { reg, ws, doc, l0 };
        let l0 = t.l0.clone();
        t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[-100, -100], [6100, -100], [6100, 1300], [-100, 1300]], "closed": true, "thickness": 200}),
        );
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
    fn place(&mut self, kind: &str, point: [f64; 2]) -> Value {
        let l0 = self.l0.clone();
        self.run(
            "elec.place",
            json!({"level_id": l0, "kind": kind, "point": point}),
        )["device_id"]
            .clone()
    }
    fn link(&mut self, control: &Value, targets: &[&Value]) -> Value {
        self.run(
            "elec.link",
            json!({"control_id": control, "target_ids": targets}),
        )
    }
    fn list(&mut self) -> Value {
        self.run("elec.list", json!({}))
    }
}

/// REQ-01 : interrupteur → point lumineux : liaison créée, montage simple.
#[test]
fn req01_liaison() {
    let mut t = T::new();
    let s = t.place("switch", [100.0, 50.0]);
    let light = t.place("ceiling_light", [3000.0, 600.0]);
    let out = t.link(&s, &[&light]);
    assert_eq!(out["assembly"], "simple");
    let ids = out["link_ids"].as_array().unwrap();
    assert_eq!(ids.len(), 1);
    let links = t.list()["links"].clone();
    assert_eq!(
        links,
        json!([{"link_id": ids[0], "control_id": s, "target_id": light, "assembly": "simple"}])
    );
    // Relier deux fois la même paire reprend la liaison existante.
    let again = t.link(&s, &[&light]);
    assert_eq!(again["link_ids"], json!([ids[0]]));
    assert_eq!(t.list()["links"].as_array().unwrap().len(), 1);
    // Une commande pilote plusieurs points en une fois ; annuler retire tout.
    let wall_light = t.place("wall_light", [5000.0, 50.0]);
    let socket = t.place("switched_socket", [5500.0, 50.0]);
    let out = t.link(&s, &[&wall_light, &socket]);
    assert_eq!(out["link_ids"].as_array().unwrap().len(), 2);
    assert_eq!(t.list()["links"].as_array().unwrap().len(), 3);
    t.run("history.undo", json!({}));
    assert_eq!(t.list()["links"].as_array().unwrap().len(), 1);
}

/// REQ-03 : deux va-et-vient → même point : montage `two_way` ; un permutateur s'y ajoute.
#[test]
fn req03_va_et_vient() {
    let mut t = T::new();
    let a = t.place("two_way_switch", [100.0, 50.0]);
    let b = t.place("two_way_switch", [5900.0, 50.0]);
    let light = t.place("ceiling_light", [3000.0, 600.0]);
    assert_eq!(t.link(&a, &[&light])["assembly"], "simple");
    assert_eq!(t.link(&b, &[&light])["assembly"], "two_way");
    let c = t.place("intermediate_switch", [3000.0, 50.0]);
    assert_eq!(t.link(&c, &[&light])["assembly"], "two_way");
    let links = t.list()["links"].as_array().unwrap().clone();
    assert_eq!(links.len(), 3);
    assert!(links.iter().all(|k| k["assembly"] == "two_way"));
}

/// REQ-04 : trois poussoirs → deux points : montage `impulse`.
#[test]
fn req04_telerupteur() {
    let mut t = T::new();
    let lights = [
        t.place("ceiling_light", [1500.0, 600.0]),
        t.place("ceiling_light", [4500.0, 600.0]),
    ];
    let targets: Vec<&Value> = lights.iter().collect();
    for x in [100.0, 3000.0, 5900.0] {
        let b = t.place("push_button", [x, 50.0]);
        assert_eq!(t.link(&b, &targets)["assembly"], "impulse");
    }
    let links = t.list()["links"].as_array().unwrap().clone();
    assert_eq!(links.len(), 6);
    assert!(links.iter().all(|k| k["assembly"] == "impulse"));
    // Un interrupteur ne rejoint pas un montage télérupteur.
    let s = t.place("switch", [200.0, 50.0]);
    let err = t
        .exec(
            "elec.link",
            json!({"control_id": s, "target_ids": [lights[0]]}),
        )
        .unwrap_err();
    assert_eq!(err.code, "elec_link_incompatible");
}

/// REQ-05 : interrupteur → détecteur de fumée, ou prise → point lumineux : refus.
#[test]
fn req05_incompatible() {
    let mut t = T::new();
    let s = t.place("switch", [100.0, 50.0]);
    let smoke = t.place("smoke_detector", [3000.0, 600.0]);
    let err = t
        .exec("elec.link", json!({"control_id": s, "target_ids": [smoke]}))
        .unwrap_err();
    assert_eq!(err.code, "elec_link_incompatible");
    assert_eq!(err.path, "/target_ids/0");
    let socket = t.place("socket", [1000.0, 50.0]);
    let light = t.place("ceiling_light", [3000.0, 600.0]);
    let err = t
        .exec(
            "elec.link",
            json!({"control_id": socket, "target_ids": [light]}),
        )
        .unwrap_err();
    assert_eq!(err.code, "elec_link_incompatible");
    assert_eq!(err.path, "/control_id");
    // Rien n'a été créé, même pour une cible valable suivie d'une invalide.
    let err = t
        .exec(
            "elec.link",
            json!({"control_id": s, "target_ids": [light, smoke]}),
        )
        .unwrap_err();
    assert_eq!(err.code, "elec_link_incompatible");
    assert!(t.list().get("links").is_none());
    // Appareil inconnu.
    let err = t
        .exec(
            "elec.link",
            json!({"control_id": s, "target_ids": ["019b0a1e-9f40-7000-8000-0000000000ff"]}),
        )
        .unwrap_err();
    assert_eq!(err.code, "device_not_found");
    // Changer le type d'un appareil relié en un type qui ne tient plus la liaison : refus.
    t.link(&s, &[&light]);
    let err = t
        .exec(
            "elec.update",
            json!({"device_id": light, "kind": "smoke_detector"}),
        )
        .unwrap_err();
    assert_eq!(err.code, "elec_link_incompatible");
    t.run(
        "elec.update",
        json!({"device_id": light, "kind": "spotlight"}),
    );
}

/// REQ-06 : point supprimé puis annulation : liaisons supprimées puis rétablies.
#[test]
fn req06_suppression() {
    let mut t = T::new();
    let a = t.place("two_way_switch", [100.0, 50.0]);
    let b = t.place("two_way_switch", [5900.0, 50.0]);
    let light = t.place("ceiling_light", [3000.0, 600.0]);
    t.link(&a, &[&light]);
    t.link(&b, &[&light]);
    let before = t.list()["links"].clone();
    t.run("elec.delete", json!({"device_id": light}));
    assert!(t.list().get("links").is_none());
    assert!(t.ws.docs[&t.doc].project.electrical_links.is_empty());
    t.run("history.undo", json!({}));
    assert_eq!(t.list()["links"], before);
    // Supprimer une commande ne retire que ses liaisons.
    t.run("elec.delete", json!({"device_id": a}));
    let links = t.list()["links"].as_array().unwrap().clone();
    assert_eq!(links.len(), 1);
    assert_eq!(links[0]["control_id"], b);
    assert_eq!(links[0]["assembly"], "simple");
    t.run("history.undo", json!({}));
    assert_eq!(t.list()["links"], before);
    t.run("history.redo", json!({}));
    assert_eq!(t.list()["links"].as_array().unwrap().len(), 1);
}

/// REQ-07 : point lumineux sans commande : avertissement de `elec.list`.
#[test]
fn req07_sans_commande() {
    let mut t = T::new();
    let light = t.place("ceiling_light", [3000.0, 600.0]);
    let socket = t.place("switched_socket", [1000.0, 50.0]);
    let _ = socket;
    let out = t.list();
    assert_eq!(
        out["warnings"],
        json!([{"code": "elec_light_without_control", "message_key": "warning-elec-light-without-control", "params": {"device_id": light}}])
    );
    let s = t.place("switch", [100.0, 50.0]);
    t.link(&s, &[&light]);
    assert!(t.list().get("warnings").is_none());
}

/// REQ-08 : `elec.unlink` retire la liaison ; annuler la recrée ; liaison inconnue refusée.
#[test]
fn req08_deliaison() {
    let mut t = T::new();
    let s = t.place("switch", [100.0, 50.0]);
    let light = t.place("ceiling_light", [3000.0, 600.0]);
    let id = t.link(&s, &[&light])["link_ids"][0].clone();
    t.run("elec.unlink", json!({"link_id": id}));
    assert!(t.list().get("links").is_none());
    t.run("history.undo", json!({}));
    assert_eq!(t.list()["links"][0]["link_id"], id);
    t.run("history.redo", json!({}));
    let err = t.exec("elec.unlink", json!({"link_id": id})).unwrap_err();
    assert_eq!(err.code, "link_not_found");
}

/// Va-et-vient d'escalier : une commande d'un niveau pilote un point d'un autre niveau.
#[test]
fn liaison_entre_niveaux() {
    let mut t = T::new();
    let l1 = t.run("level.create", json!({"name": "Étage", "kind": "storey", "elevation": 2700, "storey_height": 2700, "floor_thickness": 200}))["level_id"].clone();
    let a = t.place("two_way_switch", [100.0, 50.0]);
    let b = t.run(
        "elec.place",
        json!({"level_id": l1, "kind": "two_way_switch", "point": [100.0, 50.0]}),
    )["device_id"]
        .clone();
    let light = t.place("ceiling_light", [600.0, 600.0]);
    t.link(&a, &[&light]);
    assert_eq!(t.link(&b, &[&light])["assembly"], "two_way");
}

/// Le projet relu garde ses liaisons, et le rejeu redonne les mêmes identifiants.
#[test]
fn enregistrement_et_rejeu() {
    let mut t = T::new();
    let s = t.place("switch", [100.0, 50.0]);
    let light = t.place("ceiling_light", [3000.0, 600.0]);
    let id = t.link(&s, &[&light])["link_ids"][0].clone();
    let p = &t.ws.docs[&t.doc].project;
    let bytes = plancraft_model::write_project(p);
    let back = plancraft_model::read_project(&bytes).unwrap();
    assert_eq!(back.electrical_links, p.electrical_links);
    assert_eq!(
        back.electrical_links[0].id.to_string(),
        id.as_str().unwrap()
    );
}

/// #577 : une commande de volet ne pilote que la sortie de câble d'un volet, et réciproquement ;
/// un changement de type ne défait pas cette règle.
#[test]
fn commande_de_volet() {
    let mut t = T::new();
    let control = t.place("shutter_control", [1000.0, 0.0]);
    let switch = t.place("switch", [2000.0, 0.0]);
    let lamp = t.place("ceiling_light", [3000.0, 600.0]);
    let motor = t.place("cable_outlet", [4000.0, 0.0]);
    for (c, target) in [(&control, &lamp), (&switch, &motor)] {
        let e = t
            .exec(
                "elec.link",
                json!({"control_id": c, "target_ids": [target]}),
            )
            .unwrap_err();
        assert_eq!(e.code, "elec_link_incompatible");
    }
    let out = t.run(
        "elec.link",
        json!({"control_id": control, "target_ids": [motor]}),
    );
    assert_eq!(out["assembly"], "simple");
    for (device, kind) in [(&control, "switch"), (&motor, "switched_socket")] {
        let e = t
            .exec("elec.update", json!({"device_id": device, "kind": kind}))
            .unwrap_err();
        assert_eq!(e.code, "elec_link_incompatible");
    }
    // Volet et commande sur le même circuit : pas de parcours en plus pour la liaison.
    let level = t.l0.clone();
    let panel = t.run(
        "elec.panel.create",
        json!({"level_id": level, "point": [0.0, 600.0]}),
    )["panel_id"]
        .clone();
    let circuit = t.run(
        "elec.circuit.create",
        json!({"panel_id": panel, "usage": "shutters", "section_mm2": 1.5, "breaker_a": 16}),
    )["circuit_id"]
        .clone();
    let count = |t: &mut T, devices: Value| {
        t.run(
            "elec.circuit.assign",
            json!({"circuit_id": circuit, "device_ids": devices}),
        );
        t.run("elec.route.list", json!({}))["routes"]
            .as_array()
            .unwrap()
            .len()
    };
    assert_eq!(count(&mut t, json!([motor])), 2);
    assert_eq!(count(&mut t, json!([control])), 2);
}
