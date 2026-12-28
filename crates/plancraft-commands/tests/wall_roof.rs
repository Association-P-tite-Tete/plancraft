//! S03.10 : murs rampants et pignons qui suivent la toiture.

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
    /// Murs : façade sud (y = 100), pignon est (x = 9900), façade nord, pignon ouest.
    walls: Vec<String>,
    roof: Value,
}

impl T {
    /// Maison de 10 × 8 m hors tout (axes à 100 mm des faces), murs de 2500, toit à deux pans
    /// à 45°, faîtage selon x, sous-face à 2500 au droit des faces extérieures, sans débords.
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
            l0,
            walls: Vec::new(),
            roof: Value::Null,
        };
        let l0 = t.l0.clone();
        t.walls = t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[100, 100], [9900, 100], [9900, 7900], [100, 7900]], "closed": true, "thickness": 200, "height": 2500}),
        )["wall_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect();
        t.roof = t.run(
            "roof.generate",
            json!({"level_id": l0, "shape": "gable", "pitch_deg": 45, "ridge_direction_deg": 0,
                   "eave_overhang": 0, "verge_overhang": 0, "thickness": 250, "base_height": 2500}),
        )["roof_id"]
            .clone();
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
    fn outline(&mut self, wall: usize) -> Value {
        let id = self.walls[wall].clone();
        self.run("wall.roof_outline", json!({"wall_id": id}))
    }
}

fn f(v: &Value) -> f64 {
    v.as_f64().unwrap()
}

/// Altitude du haut du contour à l'abscisse `t`.
fn top_at(outline: &Value, t: f64) -> f64 {
    outline
        .as_array()
        .unwrap()
        .iter()
        .skip(2)
        .filter(|q| (f(&q[0]) - t).abs() < 0.01)
        .map(|q| f(&q[1]))
        .fold(f64::MIN, f64::max)
}

/// REQ-01 : façade plus haute que la sous-face du pan, haut découpé par le pan.
#[test]
fn req01_facade_decoupee() {
    let mut t = T::new();
    let south = t.walls[0].clone();
    t.run("wall.update", json!({"wall_id": south, "height": 3000}));
    let out = t.run("wall.attach_to_roof", json!({"wall_ids": [south]}));
    let a = &out["attached"][0];
    assert_eq!(a["roof_id"], t.roof);
    // Axe à 100 mm de la face extérieure : sous-face à 2500 + 100 × tan 45°.
    assert!((f(&a["top_mm"]) - 2600.0).abs() < 0.01, "{a}");
    assert!((f(&a["area_mm2"]) - 9800.0 * 2600.0).abs() < 1.0);
}

/// REQ-02, REQ-05 : pignon de 8 m hors tout, sommet à 6500, surface du contour au métré.
#[test]
fn req02_req05_pignon_et_metre() {
    let mut t = T::new();
    let east = t.walls[1].clone();
    let out = t.run("wall.attach_to_roof", json!({"wall_ids": [east]}));
    let o = &out["attached"][0]["outline"];
    assert!((top_at(o, 3900.0) - 6500.0).abs() < 0.01, "{o}");
    assert!((top_at(o, 0.0) - 2600.0).abs() < 0.01);
    // Le long de l'axe (7,8 m) : 7,8 × 2,5 + 2 × ∫ y dy de 100 à 4000 mm.
    let area = 7800.0 * 2500.0 + (4000.0f64.powi(2) - 100.0f64.powi(2));
    assert!((f(&out["attached"][0]["area_mm2"]) - area).abs() < 1.0);
    let lines = t.run("takeoff.compute", json!({}))["lines"].clone();
    let q: Vec<f64> = lines
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["category"] == "wall_layer" && l["object_ids"][0] == east.as_str())
        .map(|l| f(&l["quantity"]))
        .collect();
    assert!(!q.is_empty());
    for x in q {
        assert!(
            (x - (area / 1e6 * 100.0).round() / 100.0).abs() < 1e-9,
            "{x}"
        );
    }
}

/// REQ-03 : pente passée à 35°, pignon recalculé ; REQ-04 : détaché, hauteur d'origine.
#[test]
fn req03_req04_suivi_et_detache() {
    let mut t = T::new();
    let east = t.walls[1].clone();
    t.run("wall.attach_to_roof", json!({"wall_ids": [east]}));
    let roof = t.roof.clone();
    t.run("roof.update", json!({"roof_id": roof, "pitch_deg": 35}));
    let o = t.outline(1);
    let apex = 2500.0 + 4000.0 * 35f64.to_radians().tan();
    assert!((top_at(&o["outline"], 3900.0) - apex).abs() < 0.01, "{o}");
    let out = t.run("wall.detach_from_roof", json!({"wall_ids": [east]}));
    assert_eq!(out["detached"][0], east.as_str());
    let o = t.outline(1);
    assert!(o.get("roof_id").is_none());
    assert_eq!(o["top_mm"], 2500.0);
    // Annulation : rattaché.
    t.run("history.undo", json!({}));
    assert_eq!(t.outline(1)["roof_id"], roof);
    t.run("history.undo", json!({}));
    t.run("history.undo", json!({}));
    assert!(t.outline(1).get("roof_id").is_none());
}

/// REQ-06 : mur de clôture hors de la toiture.
#[test]
fn req06_hors_toit() {
    let mut t = T::new();
    // Sur un autre niveau, pour ne pas changer le contour qui porte la toiture.
    let up = t.run(
        "level.create",
        json!({"name": "Annexe", "kind": "storey", "storey_height": 2500, "floor_thickness": 200}),
    )["level_id"]
        .clone();
    let garden = t.run(
        "wall.create",
        json!({"level_id": up, "points": [[20000, 0], [25000, 0]], "thickness": 200, "height": 1800}),
    )["wall_ids"][0]
        .clone();
    let e = t
        .exec("wall.attach_to_roof", json!({"wall_ids": [garden]}))
        .unwrap_err();
    assert_eq!(e.code, "no_roof_above");
    assert_eq!(e.path, "/wall_ids/0");
    let e = t
        .exec(
            "wall.attach_to_roof",
            json!({"wall_ids": ["019b0000-0000-7000-8000-000000000000"]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "wall_not_found");
}

/// REQ-05 et S03.7/REQ-06 : la face d'un mur attaché dont un côté a du fruit compte le contour
/// découpé par la toiture, à sa hauteur inclinée réelle.
#[test]
fn req05_face_inclinee_sous_toiture() {
    use plancraft_commands::material::{face_area, faces, roofs, Holder};
    let mut t = T::new();
    let south = t.walls[0].clone();
    t.run(
        "wall.update",
        json!({"wall_id": south, "height": 3000, "batter": {"left": 60}}),
    );
    t.run("wall.attach_to_roof", json!({"wall_ids": [south]}));
    let p = &t.ws.docs[&t.doc].project;
    let area = |side: &str| {
        faces(p)
            .iter()
            .find(|r| {
                r.face == side
                    && matches!(r.holder, Holder::Wall(_, w) if w.id.to_string() == south)
            })
            .map(|r| face_area(p, r, &roofs(p)))
            .unwrap()
    };
    let cut = 9800.0 * 2600.0 / 1e6;
    let slope = 3000.0f64.hypot(60.0) / 3000.0;
    assert!((area("right") - cut).abs() < 1e-6, "{}", area("right"));
    assert!(
        (area("left") - cut * slope).abs() < 1e-6,
        "{}",
        area("left")
    );
}
