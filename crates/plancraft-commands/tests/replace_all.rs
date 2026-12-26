//! Tests de la story S14.6 : remplacer un modèle partout (`object.replace_all`).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{registry, CommandError, Env, Registry, Workspace};
use serde_json::{json, Value};

struct TestEnv(AtomicU64);
impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        1_797_500_000_000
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

const A: &str = "opening:swing:830x2040";
const B: &str = "opening:swing:930x2040";

impl T {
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
        Self { reg, ws, doc, l0 }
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
    fn wall(&mut self, level: &str, points: Value) -> String {
        self.run(
            "wall.create",
            json!({"level_id": level, "points": points, "thickness": 200}),
        )["wall_ids"][0]
            .as_str()
            .unwrap()
            .to_owned()
    }
    fn door(&mut self, wall: &str, offset: f64) -> String {
        self.run(
            "door.place",
            json!({"wall_id": wall, "offset": offset, "width": 830, "height": 2040,
                   "kind": "swing", "hinge_side": "end", "opens_to": "left"}),
        )["opening_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }
    fn openings(&mut self) -> Vec<Value> {
        self.run("opening.list", json!({}))["openings"]
            .as_array()
            .unwrap()
            .clone()
    }
    fn replace(
        &mut self,
        source: &str,
        target: &str,
        scope: Option<Value>,
    ) -> Result<Value, CommandError> {
        let mut input = json!({"source_model_id": source, "target_model_id": target});
        if let Some(s) = scope {
            input["scope"] = s;
        }
        self.exec("object.replace_all", input)
    }
    fn objects(&self) -> Vec<plancraft_model::PlacedObject> {
        self.ws.docs[&self.doc]
            .project
            .levels
            .iter()
            .flat_map(|l| l.objects.clone())
            .collect()
    }
}

fn widths(openings: &[Value]) -> Vec<f64> {
    openings
        .iter()
        .map(|o| o["width"].as_f64().unwrap())
        .collect()
}

/// Huit portes A sur un mur de 20 m.
fn eight_doors(t: &mut T) -> String {
    let l0 = t.l0.clone();
    let wall = t.wall(&l0, json!([[0, 0], [20000, 0]]));
    for i in 0..8 {
        t.door(&wall, 500.0 + 2400.0 * f64::from(i));
    }
    wall
}

#[test]
fn req01_req02_req05_huit_portes_puis_annulation() {
    let mut t = T::new();
    eight_doors(&mut t);
    let before = t.openings();
    let out = t.replace(A, B, None).unwrap();
    assert_eq!(out["replaced"], 8);
    assert_eq!(out["skipped"], json!([]));
    let after = t.openings();
    assert_eq!(widths(&after), vec![930.0; 8]);
    for (a, b) in before.iter().zip(&after) {
        // REQ-02 : même mur, même centre, même sens.
        assert_eq!(a["opening_id"], b["opening_id"]);
        assert_eq!(a["host_wall_id"], b["host_wall_id"]);
        let center = |o: &Value| o["offset"].as_f64().unwrap() + o["width"].as_f64().unwrap() / 2.0;
        assert!((center(a) - center(b)).abs() < 1e-6);
        assert_eq!(a["hinge_side"], b["hinge_side"]);
        assert_eq!(a["opens_to"], b["opens_to"]);
    }
    // REQ-05 : une seule annulation remet les huit portes A.
    t.run("history.undo", json!({}));
    assert_eq!(t.openings(), before);
    t.run("history.redo", json!({}));
    assert_eq!(widths(&t.openings()), vec![930.0; 8]);
}

#[test]
fn req03_portee_niveau() {
    let mut t = T::new();
    eight_doors(&mut t);
    let r1 = t.run(
        "level.create",
        json!({"name": "R+1", "kind": "storey", "storey_height": 2700, "floor_thickness": 200}),
    )["level_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let wall = t.wall(&r1, json!([[0, 0], [6000, 0]]));
    t.door(&wall, 500.0);
    t.door(&wall, 3000.0);
    let out = t.replace(A, B, Some(json!({"level_id": r1}))).unwrap();
    assert_eq!(out["replaced"], 2);
    let upstairs: Vec<f64> = t
        .openings()
        .iter()
        .map(|o| {
            (
                o["host_wall_id"] == json!(wall),
                o["width"].as_f64().unwrap(),
            )
        })
        .map(|(up, w)| if up { w } else { -w })
        .collect();
    assert_eq!(upstairs.iter().filter(|w| **w == 930.0).count(), 2);
    assert_eq!(upstairs.iter().filter(|w| **w == -830.0).count(), 8);
}

#[test]
fn req03_portee_selection_et_piece() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    // Pièce fermée de 6 × 4 m ; un canapé dedans, deux dehors.
    t.wall(
        &l0,
        json!([[0, 0], [6000, 0], [6000, 4000], [0, 4000], [0, 0]]),
    );
    let room = t.run("room.list", json!({}))["rooms"][0]["room_id"].clone();
    let mut sofas = Vec::new();
    for point in [[3000, 2000], [9000, 2000], [12000, 2000]] {
        let out = t.run(
            "library.place",
            json!({"level_id": l0, "item_id": "sofa-3", "point": point}),
        );
        sofas.push(out["object_id"].as_str().unwrap().to_owned());
    }
    let out = t
        .replace("sofa-3", "sofa-2", Some(json!({"room_id": room})))
        .unwrap();
    assert_eq!(out["replaced"], 1);
    let out = t
        .replace("sofa-3", "sofa-2", Some(json!({"object_ids": [sofas[2]]})))
        .unwrap();
    assert_eq!(out["replaced"], 1);
    let items: Vec<(String, String, [f64; 2], [f64; 3])> = t
        .objects()
        .into_iter()
        .map(|o| (o.id.to_string(), o.item_id, o.point, o.size))
        .collect();
    assert_eq!(items[0].1, "sofa-2");
    assert_eq!(items[0].2, [3000.0, 2000.0], "position gardée");
    assert_eq!(items[0].3, [1600.0, 900.0, 850.0], "taille du modèle cible");
    assert_eq!(items[1].1, "sofa-3");
    assert_eq!(items[2].1, "sofa-2");
}

#[test]
fn req04_cible_trop_large_sautee() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    let short = t.wall(&l0, json!([[0, 0], [1000, 0]]));
    let narrow = t.door(&short, 85.0);
    let long = t.wall(&l0, json!([[0, 3000], [8000, 3000]]));
    t.door(&long, 2000.0);
    let out = t.replace(A, "opening:swing:1200x2040", None).unwrap();
    assert_eq!(out["replaced"], 1);
    assert_eq!(
        out["skipped"],
        json!([{"object_id": narrow, "reason": "does_not_fit"}])
    );

    // Meuble haut accroché à un mur de 600 : le modèle de 800 ne tient pas.
    let wall = t.wall(&l0, json!([[0, 6000], [600, 6000]]));
    let out = t.run(
        "library.place",
        json!({"level_id": l0, "item_id": "kitchen-wall-400", "point": [300, 6100], "wall_id": wall}),
    );
    let cabinet = out["object_id"].clone();
    let out = t
        .replace("kitchen-wall-400", "kitchen-wall-800", None)
        .unwrap();
    assert_eq!(out["replaced"], 0);
    assert_eq!(
        out["skipped"],
        json!([{"object_id": cabinet, "reason": "does_not_fit"}])
    );
}

#[test]
fn req06_categories_differentes_refusees() {
    let mut t = T::new();
    eight_doors(&mut t);
    let e = t.replace(A, "bed-double", None).unwrap_err();
    assert_eq!(e.code, "category_mismatch");
    assert_eq!(e.path, "/target_model_id");
    // Porte → fenêtre : autre catégorie aussi.
    let e = t.replace(A, "opening:double:1200x1250", None).unwrap_err();
    assert_eq!(e.code, "category_mismatch");
    // Modèle inconnu.
    let e = t.replace("pas-un-objet", "sofa-2", None).unwrap_err();
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("item_not_found", "/source_model_id")
    );
    assert_eq!(widths(&t.openings()), vec![830.0; 8], "rien n'a changé");
}
