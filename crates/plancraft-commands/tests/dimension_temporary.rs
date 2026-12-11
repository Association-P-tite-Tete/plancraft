//! S07.4 : cotes temporaires (`dimension.temporary`, lecture seule).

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

    fn run(&mut self, name: &str, mut input: Value) -> Result<Value, CommandError> {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }

    fn ok(&mut self, name: &str, input: Value) -> Value {
        self.run(name, input)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
    }

    /// Mur droit de 200 mm d'épaisseur, axe sur la ligne tracée.
    fn wall(&mut self, a: [f64; 2], b: [f64; 2]) -> String {
        let level = self.level.clone();
        self.ok(
            "wall.create",
            json!({"level_id": level, "points": [a, b], "thickness": 200}),
        )["wall_ids"][0]
            .as_str()
            .unwrap()
            .to_owned()
    }

    /// Cotes temporaires : `id → (valeur, voisin)`.
    fn temporary(&mut self, id: &str) -> Vec<(String, f64, Value)> {
        let out = self.ok("dimension.temporary", json!({"object_id": id}));
        out["dimensions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| {
                (
                    d["id"].as_str().unwrap().to_owned(),
                    d["value"].as_f64().unwrap(),
                    d.get("other_id").cloned().unwrap_or(Value::Null),
                )
            })
            .collect()
    }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn req02_mur_entre_deux_murs_paralleles() {
    let mut t = T::new();
    let south = t.wall([0.0, 0.0], [5000.0, 0.0]);
    // Plus loin à droite : pas le plus proche.
    t.wall([0.0, -3000.0], [5000.0, -3000.0]);
    let selected = t.wall([0.0, 3000.0], [5000.0, 3000.0]);
    // Tracé dans l'autre sens : voisin quand même.
    let north = t.wall([4000.0, 5000.0], [1000.0, 5000.0]);
    // Parallèle mais sans partie commune, et perpendiculaire : ignorés.
    t.wall([6000.0, 4000.0], [8000.0, 4000.0]);
    t.wall([2500.0, 3500.0], [2500.0, 4500.0]);
    let dims = t.temporary(&selected);
    assert_eq!(dims.len(), 3, "{dims:?}");
    assert_eq!(dims[0].0, "length");
    assert!(close(dims[0].1, 5000.0));
    let left = dims.iter().find(|d| d.0 == "neighbor_left").unwrap();
    assert!(close(left.1, 1800.0), "{left:?}");
    assert_eq!(left.2, json!(north));
    let right = dims.iter().find(|d| d.0 == "neighbor_right").unwrap();
    assert!(close(right.1, 2800.0), "{right:?}");
    assert_eq!(right.2, json!(south));
    // Points mesurés : faces au milieu de la partie commune (x = 2500 pour le voisin nord).
    let out = t.ok("dimension.temporary", json!({"object_id": selected}));
    let d = out["dimensions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["id"] == "neighbor_left")
        .unwrap();
    assert_eq!(d["from"], json!([2500.0, 3100.0]));
    assert_eq!(d["to"], json!([2500.0, 4900.0]));
}

#[test]
fn req03_porte_dans_un_mur_de_5000() {
    let mut t = T::new();
    let w = t.wall([0.0, 0.0], [5000.0, 0.0]);
    let door = t.ok(
        "door.place",
        json!({"wall_id": w, "offset": 1000, "width": 830, "height": 2040, "kind": "swing"}),
    )["opening_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let dims = t.temporary(&door);
    let values: Vec<(&str, f64)> = dims.iter().map(|d| (d.0.as_str(), d.1)).collect();
    assert_eq!(
        values,
        [
            ("width", 830.0),
            ("offset_start", 1000.0),
            ("offset_end", 3170.0)
        ]
    );
}

#[test]
fn objet_inconnu_et_lecture_seule() {
    let mut t = T::new();
    let w = t.wall([0.0, 0.0], [5000.0, 0.0]);
    let before = serde_json::to_value(&t.ws.docs[&t.doc].project).unwrap();
    t.temporary(&w);
    assert_eq!(
        serde_json::to_value(&t.ws.docs[&t.doc].project).unwrap(),
        before
    );
    let level = t.level.clone();
    let e = t
        .run("dimension.temporary", json!({"object_id": level}))
        .unwrap_err();
    assert_eq!(e.code, "object_not_found");
}
