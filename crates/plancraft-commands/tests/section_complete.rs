//! S06.10 : coupes et élévations complètes (doublages, garde-corps, meubles, hachures).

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

/// Type de mur de la bibliothèque : parpaing 20 seul.
const PARPAING: &str = "0193d2a0-0000-7000-8000-000000000001";
/// Type de plancher de la bibliothèque : carrelage, chape, dalle béton.
const DALLE_CHAPE: &str = "0193d2a1-0000-7000-8000-000000000002";

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    doc: String,
    level: String,
    walls: Vec<String>,
    lining: String,
    cabinet: String,
}

impl T {
    /// Maison 8 × 6 m en parpaing ; doublage collé 100 + 12,5 sur la face intérieure du mur
    /// sud ; meuble bas de cuisine contre le mur nord, de x = 3 900 à 4 500 ; étage R+1.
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
        let mut t = Self {
            reg,
            ws,
            doc,
            level: level.clone(),
            walls: Vec::new(),
            lining: String::new(),
            cabinet: String::new(),
        };
        t.walls = t.ok(
            "wall.create",
            json!({"level_id": level, "points": [[0, 0], [8000, 0], [8000, 6000], [0, 6000]],
                   "closed": true, "thickness": 200, "height": 2500}),
        )["wall_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect();
        let walls = t.walls.clone();
        t.ok(
            "wall.set_type",
            json!({"wall_ids": walls, "walltype_id": PARPAING}),
        );
        t.lining = t.ok(
            "lining.create",
            json!({"wall_id": t.walls[0], "side": "left", "mode": "glued",
                   "insulation": 100, "board": 12.5}),
        )["lining_id"]
            .as_str()
            .unwrap()
            .to_owned();
        t.cabinet = t.ok(
            "kitchen.cabinet.place",
            json!({"level_id": level, "kind": "base", "width_mm": 600,
                   "wall_id": t.walls[2], "side": "left", "offset": 3500}),
        )["cabinet_id"]
            .as_str()
            .unwrap()
            .to_owned();
        t.ok(
            "level.create",
            json!({"name": "R+1", "kind": "storey", "storey_height": 2700, "floor_thickness": 200}),
        );
        t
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

    fn section(&mut self, line: Value, look: &str) -> Value {
        let view = self.ok(
            "section.create",
            json!({"level_id": self.level, "line": line, "look": look}),
        )["view_id"]
            .clone();
        self.ok("section.drawing", json!({"view_id": view}))["drawing"].clone()
    }
}

fn cuts<'a>(d: &'a Value, category: &str) -> Vec<&'a Value> {
    d["cuts"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["category"] == category)
        .collect()
}

fn lines_of<'a>(d: &'a Value, id: &str, kind: &str) -> Vec<&'a Value> {
    d["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["object_id"] == id && l["kind"] == kind)
        .collect()
}

fn hatches(cuts: &[&Value]) -> Vec<String> {
    let mut h: Vec<String> = cuts
        .iter()
        .map(|c| c["hatch"].as_str().unwrap_or("-").to_owned())
        .collect();
    h.sort();
    h.dedup();
    h
}

fn zs(c: &Value) -> [f64; 2] {
    let z: Vec<f64> = c["polygon"]
        .as_array()
        .unwrap()
        .iter()
        .map(|q| q[1].as_f64().unwrap())
        .collect();
    [
        z.iter().copied().fold(f64::INFINITY, f64::min),
        z.iter().copied().fold(f64::NEG_INFINITY, f64::max),
    ]
}

#[test]
fn req01_req07_doublage_et_hachures_par_materiau() {
    let mut t = T::new();
    let d = t.section(json!([[2000, -1000], [2000, 7000]]), "left");
    // Mur parpaing : hachure maçonnerie ; doublage : isolant hachuré, plaque sans hachure.
    let walls = cuts(&d, "wall");
    assert!(walls
        .iter()
        .any(|c| c["object_id"] == t.walls[0].as_str() && c["hatch"] == "masonry"));
    let lining = cuts(&d, "lining");
    assert_eq!(lining.len(), 2, "{lining:?}");
    assert!(lining.iter().all(|c| c["object_id"] == t.lining.as_str()));
    assert_eq!(hatches(&lining), ["-", "insulation"]);
    let thick: Vec<f64> = lining
        .iter()
        .map(|c| c["thickness"].as_f64().unwrap())
        .collect();
    assert!(thick.iter().any(|x| (x - 100.0).abs() < 1e-6), "{thick:?}");
    assert!(thick.iter().any(|x| (x - 12.5).abs() < 1e-6), "{thick:?}");
    // Le doublage s'arrête sous le plancher de l'étage (2 500 mm).
    for c in &lining {
        let [z0, z1] = zs(c);
        assert!(z0.abs() < 1e-6 && z1 <= 2500.0 + 1e-6, "{z0} {z1}");
    }
    // Plancher en dalle béton + chape + carrelage : béton hachuré, carrelage sans hachure.
    let slab = t.ws.docs[&t.doc].project.levels[0].slabs[0].id.to_string();
    t.ok(
        "slab.update",
        json!({"slab_id": slab, "floortype_id": DALLE_CHAPE}),
    );
    let d = t.section(json!([[2000, -1000], [2000, 7000]]), "left");
    let slabs: Vec<&Value> = cuts(&d, "slab")
        .into_iter()
        .filter(|c| c["object_id"] == slab.as_str())
        .collect();
    assert_eq!(hatches(&slabs), ["-", "concrete"]);
    assert!(slabs
        .iter()
        .any(|c| c["material_id"] == "concrete" && c["hatch"] == "concrete"));
}

#[test]
fn req05_req06_meuble_coupe_ou_vu() {
    let mut t = T::new();
    let cab = t.cabinet.clone();
    // Ligne qui traverse le meuble : silhouette coupée, sans hachure.
    let d = t.section(json!([[4200, -1000], [4200, 7000]]), "left");
    let f = cuts(&d, "furniture");
    assert_eq!(f.len(), 1, "{f:?}");
    assert_eq!(f[0]["object_id"], cab.as_str());
    assert!(f[0].get("hatch").is_none());
    assert!(f[0].get("material_id").is_none());
    let [z0, z1] = zs(f[0]);
    assert!(z0 >= -1e-6 && z1 > 500.0, "{z0} {z1}");
    assert!(!lines_of(&d, &cab, "cut").is_empty());
    // Ligne à côté, regard vers le meuble (vers -x) : traits vus, aucune partie coupée.
    let d = t.section(json!([[6000, -1000], [6000, 7000]]), "left");
    assert!(cuts(&d, "furniture").is_empty());
    assert!(!lines_of(&d, &cab, "visible").is_empty());
    // Regard dans l'autre sens : le meuble n'est pas dans la profondeur de vue.
    let d = t.section(json!([[6000, -1000], [6000, 7000]]), "right");
    assert!(lines_of(&d, &cab, "visible").is_empty());
}

#[test]
fn req08_meuble_cache_par_un_mur_coupe() {
    let mut t = T::new();
    let cab = t.cabinet.clone();
    // Ligne dans l'axe du mur nord, regard vers le sud : le mur coupé cache le meuble.
    let d = t.section(json!([[9000, 6000], [-1000, 6000]]), "left");
    assert!(!cuts(&d, "wall").is_empty());
    assert!(lines_of(&d, &cab, "visible").is_empty());
    // Ligne devant le mur, côté pièce : le meuble est vu.
    let d = t.section(json!([[9000, 5000], [-1000, 5000]]), "right");
    assert!(!lines_of(&d, &cab, "visible").is_empty());
}

#[test]
fn req04_garde_corps_coupe_et_vu() {
    let mut t = T::new();
    // Trémie du plancher du rez-de-chaussée (vers une cave), bordée sur trois côtés.
    let r1 = t.level.clone();
    let opening = t.ok(
        "slab_opening.create",
        json!({"level_id": r1, "polygon": [[1000, 2000], [3000, 2000], [3000, 3000], [1000, 3000]],
               "usage": "stairs", "guard": {"sides": [0, 1, 2]}}),
    )["opening_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let z_r1 = t.ws.docs[&t.doc].project.levels[0].elevation;
    // Coupe en travers de la trémie : les lisses des côtés 0 et 2 sont coupées.
    let d = t.section(json!([[2000, -1000], [2000, 7000]]), "left");
    let rail = cuts(&d, "railing");
    assert_eq!(rail.len(), 2, "{rail:?}");
    assert!(rail.iter().all(|c| c["object_id"] == opening.as_str()));
    for c in &rail {
        let [z0, z1] = zs(c);
        assert!((z0 - z_r1).abs() < 1e-6 && z1 > z_r1 + 900.0, "{z0} {z1}");
        assert!(c.get("hatch").is_none());
    }
    // Coupe à côté, garde-corps dans la profondeur : vu au-delà, au-dessus du plancher.
    let d = t.section(json!([[500, -1000], [500, 7000]]), "right");
    assert!(cuts(&d, "railing").is_empty());
    let high = lines_of(&d, &opening, "visible")
        .into_iter()
        .any(|l| l["a"][1].as_f64().unwrap() > z_r1 + 500.0);
    assert!(high, "garde-corps vu attendu");
}

#[test]
fn req10_elevation_interieure_avec_doublage_et_meubles() {
    let mut t = T::new();
    let views = t.ok(
        "elevation.create",
        json!({"kind": "interior", "wall_id": t.walls[0], "side": "left"}),
    )["view_ids"]
        .clone();
    let d = t.ok("elevation.drawing", json!({"view_id": views[0]}))["drawing"].clone();
    let lining = t.lining.clone();
    let seen = d["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["object_id"] == lining.as_str())
        .count();
    assert!(seen > 0, "doublage attendu dans l'élévation intérieure");
    // Mur nord : le meuble bas posé devant est dessiné.
    let views = t.ok(
        "elevation.create",
        json!({"kind": "interior", "wall_id": t.walls[2], "side": "left"}),
    )["view_ids"]
        .clone();
    let d = t.ok("elevation.drawing", json!({"view_id": views[0]}))["drawing"].clone();
    let cab = t.cabinet.clone();
    assert!(d["lines"]
        .as_array()
        .unwrap()
        .iter()
        .any(|l| l["object_id"] == cab.as_str()));
}

#[test]
fn req11_temps_de_calcul() {
    let mut t = T::new();
    let view = t.ok(
        "section.create",
        json!({"level_id": t.level, "line": [[4200, -1000], [4200, 7000]], "look": "left"}),
    )["view_id"]
        .clone();
    let start = std::time::Instant::now();
    t.ok("section.drawing", json!({"view_id": view}));
    let ms = start.elapsed().as_secs_f64() * 1000.0;
    // Budget de la story mesuré en version optimisée ; marge en version de test.
    let budget = if cfg!(debug_assertions) {
        2000.0
    } else {
        200.0
    };
    assert!(ms < budget, "{ms:.1} ms");
}

#[test]
fn req02_faux_plafond_et_coffrage_coupes() {
    let mut t = T::new();
    let room = t.ok("room.list", json!({}))["rooms"][0]["room_id"].clone();
    let ceiling = t.ok(
        "dropceiling.create",
        json!({"room_id": room, "height": 2400, "thickness": 50}),
    )["ceiling_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let d = t.section(json!([[2000, -1000], [2000, 7000]]), "left");
    let cut = cuts(&d, "drop_ceiling");
    assert!(!cut.is_empty(), "{:?}", d["cuts"]);
    for c in &cut {
        assert_eq!(c["object_id"], ceiling.as_str());
        let [z0, z1] = zs(c);
        assert!(
            (z0 - 2400.0).abs() < 1e-6 && (z1 - 2450.0).abs() < 1e-6,
            "{z0} {z1}"
        );
    }
}
