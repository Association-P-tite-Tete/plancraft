//! Tests de la story S09.1 : appareils sanitaires et points d'eau (tableau « Vérification »).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::plumbing::{self, ConnectionKind, FixtureKind};
use plancraft_commands::{library, registry, CommandError, Env, Registry, Workspace};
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
    /// Murs (bas, droite, haut, gauche) de la pièce intérieure 3000 × 2500 : faces intérieures
    /// en y = 0, x = 3000, y = 2500, x = 0.
    walls: Vec<String>,
}

impl T {
    fn new() -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg
            .execute("project.new", json!({"name": "Salle d'eau"}), &mut ws)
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
            json!({"level_id": l0, "points": [[-100, -100], [3100, -100], [3100, 2600], [-100, 2600]], "closed": true, "thickness": 200}),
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
    fn place(&mut self, kind: &str, point: [f64; 2], extra: Value) -> Value {
        let mut input = json!({"level_id": self.l0, "kind": kind, "point": point});
        if let Some(m) = extra.as_object() {
            for (k, v) in m {
                input[k] = v.clone();
            }
        }
        self.run("plumb.fixture.place", input)
    }
    fn list(&mut self, filter: Value) -> Vec<Value> {
        self.run("plumb.fixture.list", filter)["fixtures"]
            .as_array()
            .unwrap()
            .clone()
    }
}

fn near(a: &Value, b: [f64; 2]) -> bool {
    (a[0].as_f64().unwrap() - b[0]).abs() < 1e-6 && (a[1].as_f64().unwrap() - b[1]).abs() < 1e-6
}

/// REQ-01 : lavabo posé à (1000, 1200), orientation 0, loin des murs : à son point.
#[test]
fn req01_pose() {
    let mut t = T::new();
    let out = t.place("washbasin", [1000.0, 1200.0], json!({"rotation_deg": 0}));
    assert!(near(&out["point"], [1000.0, 1200.0]), "{out}");
    assert_eq!(out["rotation_deg"], 0.0);
    assert_eq!(out["item_id"], "washbasin");
    let listed = t.list(json!({}));
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0]["fixture_id"], out["fixture_id"]);
    assert_eq!(listed[0]["kind"], "washbasin");
    // Annuler la pose la retire.
    t.run("history.undo", json!({}));
    assert!(t.list(json!({})).is_empty());
    // Niveau inconnu, type inconnu.
    let e = t
        .exec(
            "plumb.fixture.place",
            json!({"level_id": "01900000-0000-7000-8000-0000000000ff", "kind": "wc", "point": [0, 0]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "level_not_found");
    let e = t
        .exec(
            "plumb.fixture.place",
            json!({"level_id": t.l0, "kind": "jacuzzi", "point": [0, 0]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

/// REQ-02 : chaque type est au catalogue, son article est dans la bibliothèque (calque
/// Plomberie), et la pose l'accepte.
#[test]
fn req02_types() {
    assert_eq!(plumbing::catalog().len(), FixtureKind::ALL.len());
    for kind in FixtureKind::ALL {
        let s = plumbing::spec(kind);
        for id in std::iter::once(&s.item).chain(&s.items) {
            let item = library::item(id).unwrap_or_else(|| panic!("{kind:?} : {id}"));
            assert_eq!(
                plumbing::fixture_of_item(id).map(|f| f.kind),
                Some(kind),
                "{id} : un seul type"
            );
            assert_eq!(item.layer.kind(), "plumbing", "{id}");
        }
        assert!(!s.connections.is_empty(), "{kind:?}");
        assert!(plancraft_commands::i18n::has_key(
            "fr",
            &format!("plumb-fixture-kind-{}", kind.name())
        ));
    }
    let mut t = T::new();
    for (i, kind) in FixtureKind::ALL.iter().enumerate() {
        let x = 300.0 + 200.0 * i as f64;
        t.place(&kind.name(), [x, 1250.0], json!({}));
    }
    assert_eq!(t.list(json!({})).len(), FixtureKind::ALL.len());
}

/// REQ-03 : un lavabo a trois raccordements (EF, EC, évacuation), au dos, avec leur hauteur.
#[test]
fn req03_raccordements() {
    let mut t = T::new();
    let out = t.place("washbasin", [1500.0, 1200.0], json!({}));
    let c = out["connections"].as_array().unwrap();
    let kinds: Vec<&str> = c.iter().map(|c| c["kind"].as_str().unwrap()).collect();
    assert_eq!(kinds, ["cold", "hot", "waste"]);
    // Lavabo libre, devant vers +y : le dos est en y = 1200 - 225.
    let back = 1200.0 - library::item("washbasin").unwrap().size[1] / 2.0;
    assert!(near(&c[0]["point"], [1400.0, back]), "{}", c[0]);
    assert!(near(&c[1]["point"], [1600.0, back]), "{}", c[1]);
    assert_eq!(c[0]["height"], 550.0);
    assert_eq!(c[2]["height"], 450.0);
    // Les raccordements tournent avec l'appareil.
    let id = out["fixture_id"].clone();
    let up = t.run(
        "plumb.fixture.update",
        json!({"fixture_id": id, "rotation_deg": 90}),
    );
    let c = &up["connections"];
    assert!(
        near(&c[0]["point"], [1500.0 + 225.0, 1200.0 - 100.0]),
        "{c}"
    );
    // Lave-linge : eau froide et évacuation, pas d'eau chaude.
    let wm = t.place("washing_machine", [600.0, 1500.0], json!({}));
    let kinds: Vec<&str> = wm["connections"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["cold", "waste"]);
    // Douche : bonde au centre du receveur.
    let sh = t.place("shower", [1500.0, 2000.0], json!({}));
    let waste = sh["connections"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["kind"] == "waste")
        .unwrap()
        .clone();
    assert!(near(&waste["point"], [1500.0, 2500.0 - 450.0]), "{sh}");
    let _ = ConnectionKind::Cold;
}

/// REQ-04 : WC posé à 40 mm d'un mur : dos au mur, devant vers la pièce ; idem contre le mur de
/// droite, tourné.
#[test]
fn req04_accroche() {
    let mut t = T::new();
    let wc = library::item("wc").unwrap();
    let d = wc.size[1];
    let out = t.place("wc", [800.0, 40.0 + d / 2.0], json!({"rotation_deg": 30}));
    assert_eq!(out["wall_id"], json!(t.walls[0]));
    assert!(near(&out["point"], [800.0, d / 2.0]), "{out}");
    assert_eq!(out["rotation_deg"], 0.0);
    let right = t.place("wc", [3000.0 - 40.0 - d / 2.0, 1200.0], json!({}));
    assert_eq!(right["wall_id"], json!(t.walls[1]));
    assert!(near(&right["point"], [3000.0 - d / 2.0, 1200.0]), "{right}");
    assert_eq!(right["rotation_deg"], 90.0);
    // Mur imposé, quelle que soit la distance.
    let far = t.place("bidet", [1500.0, 1250.0], json!({"wall_id": t.walls[2]}));
    assert_eq!(far["wall_id"], json!(t.walls[2]));
    // Le mur bouge : l'appareil suit (suivi des objets accrochés, S14.4).
    let bottom = t.walls[0].clone();
    t.run(
        "wall.update",
        json!({"wall_id": bottom, "start": [-100, 0], "end": [3100, 0]}),
    );
    let listed = t.list(json!({}));
    let moved = listed
        .iter()
        .find(|f| f["fixture_id"] == out["fixture_id"])
        .unwrap();
    assert!(near(&moved["point"], [800.0, 100.0 + d / 2.0]), "{moved}");
}

/// REQ-05 : douche sans dimensions : 900 × 900 ; dimensions modifiables à la pose et ensuite.
#[test]
fn req05_dimensions() {
    let mut t = T::new();
    let out = t.place("shower", [1500.0, 1250.0], json!({}));
    assert_eq!(out["size"][0], 900.0);
    assert_eq!(out["size"][1], 900.0);
    let big = t.place(
        "bathtub",
        [1500.0, 1250.0],
        json!({"width": 1800, "depth": 800}),
    );
    assert_eq!(big["size"], json!([1800.0, 800.0, 580.0]));
    let up = t.run(
        "plumb.fixture.update",
        json!({"fixture_id": out["fixture_id"], "width": 1200}),
    );
    assert_eq!(up["fixture_id"], out["fixture_id"]);
    let f = t
        .list(json!({}))
        .into_iter()
        .find(|f| f["fixture_id"] == out["fixture_id"])
        .unwrap();
    assert_eq!(f["size"][0], 1200.0);
    t.run("history.undo", json!({}));
    let f = t
        .list(json!({}))
        .into_iter()
        .find(|f| f["fixture_id"] == out["fixture_id"])
        .unwrap();
    assert_eq!(f["size"][0], 900.0);
    let e = t
        .exec(
            "plumb.fixture.place",
            json!({"level_id": t.l0, "kind": "shower", "point": [0, 0], "width": 0}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    // Changer de type : article et taille du nouveau type.
    t.run(
        "plumb.fixture.update",
        json!({"fixture_id": out["fixture_id"], "kind": "shower_tray"}),
    );
    let f = t
        .list(json!({}))
        .into_iter()
        .find(|f| f["fixture_id"] == out["fixture_id"])
        .unwrap();
    assert_eq!(f["kind"], "shower_tray");
    assert_eq!(f["item_id"], "shower-tray-90");
}

/// REQ-07 : lavabo dans la salle de bains : `room_id` = la pièce ; filtre par pièce.
#[test]
fn req07_piece() {
    let mut t = T::new();
    let rooms = t.run("room.list", json!({}));
    let room = rooms["rooms"][0]["room_id"].clone();
    assert!(room.is_string(), "{rooms}");
    let out = t.place("washbasin", [1500.0, 300.0], json!({}));
    assert_eq!(out["room_id"], room);
    let outside = t.place("outdoor_tap", [5000.0, 5000.0], json!({}));
    assert!(outside.get("room_id").is_none());
    assert_eq!(t.list(json!({"room_id": room})).len(), 1);
    assert_eq!(t.list(json!({"level_id": t.l0})).len(), 2);
}

/// REQ-08 : la liste donne type, pièce, raccordements ; suppression et annulation.
#[test]
fn req08_liste_et_suppression() {
    let mut t = T::new();
    let a = t.place("wc", [800.0, 300.0], json!({}));
    t.place("sink", [2000.0, 300.0], json!({}));
    let listed = t.list(json!({}));
    assert_eq!(listed.len(), 2);
    for f in &listed {
        assert!(f["room_id"].is_string());
        assert!(!f["connections"].as_array().unwrap().is_empty());
    }
    // Un article de la bibliothèque d'un type sanitaire est un appareil ; un meuble n'en est pas.
    t.run(
        "library.place",
        json!({"level_id": t.l0, "item_id": "shower-120", "point": [1500, 1500]}),
    );
    t.run(
        "library.place",
        json!({"level_id": t.l0, "item_id": "sofa-2", "point": [1500, 1500]}),
    );
    let kinds: Vec<Value> = t
        .list(json!({}))
        .iter()
        .map(|f| f["kind"].clone())
        .collect();
    assert_eq!(kinds, [json!("wc"), json!("sink"), json!("shower")]);
    t.run(
        "plumb.fixture.delete",
        json!({"fixture_id": a["fixture_id"]}),
    );
    assert_eq!(t.list(json!({})).len(), 2);
    t.run("history.undo", json!({}));
    assert_eq!(t.list(json!({}))[0]["fixture_id"], a["fixture_id"]);
    let ghost = "01900000-0000-7000-8000-0000000000ff";
    let e = t
        .exec("plumb.fixture.delete", json!({"fixture_id": ghost}))
        .unwrap_err();
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("fixture_not_found", "/fixture_id")
    );
    // Un meuble n'est pas un appareil sanitaire.
    let sofa = t.ws.docs[&t.doc].project.levels[0]
        .objects
        .iter()
        .find(|o| o.item_id == "sofa-2")
        .unwrap()
        .id;
    let e = t
        .exec(
            "plumb.fixture.update",
            json!({"fixture_id": sofa, "width": 500}),
        )
        .unwrap_err();
    assert_eq!(e.code, "fixture_not_found");
}

/// REQ-09 : lavabo adossé au mur du bas dans l'angle, à cheval sur le mur de gauche : posé quand même,
/// `fixture_overlaps_wall` ; adossé au milieu d'un mur, aucun avertissement.
#[test]
fn req09_chevauchement() {
    let mut t = T::new();
    let ok = t.place("washbasin", [1500.0, 300.0], json!({}));
    assert!(ok["warnings"].as_array().unwrap().is_empty(), "{ok}");
    let bottom = t.walls[0].clone();
    let out = t.place("washbasin", [100.0, 300.0], json!({"wall_id": bottom}));
    assert_eq!(out["wall_id"], json!(t.walls[0]));
    let w = out["warnings"].as_array().unwrap();
    assert_eq!(w.len(), 1, "{out}");
    assert_eq!(w[0]["code"], "fixture_overlaps_wall");
    assert_eq!(w[0]["params"]["wall_id"], json!(t.walls[3]));
    assert_eq!(t.list(json!({})).len(), 2);
    // Déplacé loin de l'angle : plus d'avertissement.
    let up = t.run(
        "plumb.fixture.update",
        json!({"fixture_id": out["fixture_id"], "point": [1000, 300]}),
    );
    assert!(up["warnings"].as_array().unwrap().is_empty(), "{up}");
}
