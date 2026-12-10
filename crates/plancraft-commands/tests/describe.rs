//! Tests de la story S02.4 : `project.describe` et `object.get` (tableau « Vérification »).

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
    l1: String,
}

impl T {
    /// Deux niveaux, trois murs chacun (6 murs), une porte au RDC.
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
        let mut t = Self {
            reg,
            ws,
            doc,
            l0: l0.clone(),
            l1: String::new(),
        };
        t.l1 = t.run(
            "level.create",
            json!({"name": "R+1", "kind": "storey", "storey_height": 2700, "floor_thickness": 200}),
        )["level_id"]
            .as_str()
            .unwrap()
            .to_owned();
        for l in [l0, t.l1.clone()] {
            t.run(
                "wall.create",
                json!({"level_id": l, "points": [[0, 0], [5000, 0], [5000, 4000], [0, 4000]], "thickness": 200}),
            );
        }
        let w = t.walls(&t.l0.clone())[0]["id"].clone();
        t.run(
            "door.place",
            json!({"wall_id": w, "offset": 1000, "width": 830, "height": 2040, "kind": "swing"}),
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
    fn walls(&mut self, level: &str) -> Vec<Value> {
        self.run(
            "project.describe",
            json!({"level_ids": [level], "categories": ["wall"]}),
        )["objects"]
            .as_array()
            .unwrap()
            .clone()
    }
}

#[test]
fn req01_req11_description_complete() {
    let mut t = T::new();
    let d = t.run("project.describe", json!({}));
    assert_eq!(d["units"], "mm");
    assert_eq!(d["project"]["name"], "Maison");
    assert_eq!(d["levels"].as_array().unwrap().len(), 2);
    let objects = d["objects"].as_array().unwrap();
    let walls: Vec<_> = objects.iter().filter(|o| o["category"] == "wall").collect();
    assert_eq!(walls.len(), 6);
    for w in &walls {
        assert!(w["id"].is_string() && w["short_id"].as_str().unwrap().len() == 6);
        assert!(w["props"]["thickness"].is_number());
        assert!(w["props"]["length"].is_number());
    }
    assert_eq!(
        objects.iter().filter(|o| o["category"] == "door").count(),
        1
    );
    assert_eq!(d["levels"][0]["counts"]["wall"], 3);
    assert_eq!(d["totals"]["objects"], objects.len());
    assert!(d.get("next_cursor").is_none());
}

#[test]
fn req02_filtres() {
    let mut t = T::new();
    let l1 = t.l1.clone();
    let d = t.run(
        "project.describe",
        json!({"categories": ["wall"], "level_ids": [l1]}),
    );
    let objects = d["objects"].as_array().unwrap();
    assert_eq!(objects.len(), 3);
    assert!(objects
        .iter()
        .all(|o| o["category"] == "wall" && o["level_id"] == json!(l1)));
    assert_eq!(d["levels"].as_array().unwrap().len(), 1);
    // Zone : seul le mur du bas (y = 0) et la porte touchent la bande y ∈ [-50, 50], x ∈ [2000, 3000].
    let d = t.run(
        "project.describe",
        json!({"bbox": [2000, -50, 3000, 50], "level_ids": [t.l0.clone()], "categories": ["wall", "door"]}),
    );
    assert_eq!(d["objects"].as_array().unwrap().len(), 1);
    let e = t
        .exec("project.describe", json!({"categories": ["chimney"]}))
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    let e = t
        .exec(
            "project.describe",
            json!({"level_ids": ["01a24f84-4c00-7000-8000-00000000ffff"]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "level_not_found");
}

#[test]
fn req03_resume() {
    let mut t = T::new();
    let d = t.run("project.describe", json!({"detail": "summary"}));
    assert!(d.get("objects").is_none());
    assert_eq!(d["levels"][1]["counts"]["wall"], 3);
    // Murs ouverts (3 côtés) : pas de pièce fermée, surface nulle.
    assert_eq!(d["totals"]["room_area_mm2"], json!(0.0));
    let l0 = t.l0.clone();
    t.run(
        "wall.create",
        json!({"level_id": l0, "points": [[0, 4000], [0, 0]], "thickness": 200}),
    );
    let d = t.run("project.describe", json!({"detail": "summary"}));
    assert_eq!(d["levels"][0]["counts"]["room"], 1);
    assert!((d["totals"]["room_area_mm2"].as_f64().unwrap() - 4800.0 * 3800.0).abs() < 1.0);
}

#[test]
fn req04_pagination() {
    let mut t = T::new();
    let mut seen = Vec::new();
    let mut cursor: Option<String> = None;
    loop {
        let mut input = json!({"categories": ["wall"], "limit": 2});
        if let Some(c) = &cursor {
            input["cursor"] = json!(c);
        }
        let d = t.run("project.describe", input);
        let page = d["objects"].as_array().unwrap();
        assert!(page.len() <= 2);
        seen.extend(page.iter().map(|o| o["id"].clone()));
        match d["next_cursor"].as_str() {
            Some(c) => cursor = Some(c.to_owned()),
            None => break,
        }
    }
    assert_eq!(seen.len(), 6);
    let e = t
        .exec("project.describe", json!({"cursor": "abc"}))
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

#[test]
fn req05_objet() {
    let mut t = T::new();
    let w = t.walls(&t.l0.clone())[0].clone();
    let o = t.run("object.get", json!({"object_id": w["id"]}));
    assert_eq!(o["units"], "mm");
    let obj = &o["object"];
    assert_eq!(obj["category"], "wall");
    assert_eq!(obj["short_id"], w["short_id"]);
    for k in ["start", "end", "thickness", "height", "alignment"] {
        assert!(obj["properties"].get(k).is_some(), "{k}");
    }
    assert!(obj["properties"].get("openings").is_none());
    assert_eq!(obj["computed"]["length"], json!(5000.0));
    let door =
        t.run("project.describe", json!({"categories": ["door"]}))["objects"][0]["id"].clone();
    let d = t.run("object.get", json!({"object_id": door}));
    assert_eq!(d["object"]["properties"]["wall_id"], w["id"]);
    assert_eq!(d["object"]["properties"]["width"], json!(830.0));
    let e = t
        .exec(
            "object.get",
            json!({"object_id": "01a24f84-4c00-7000-8000-00000000ffff"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "object_not_found");
}
