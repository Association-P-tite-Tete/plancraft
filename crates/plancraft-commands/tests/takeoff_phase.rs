//! S16.3 : métrés séparés existant conservé / démoli / neuf (`takeoff.compute`).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{registry, Env, Registry, Workspace};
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
            .map(|o| o.output)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
    }

    fn walls(&mut self, name: &str, points: Value, closed: bool) -> Vec<String> {
        let level = self.level.clone();
        let mut input = json!({"level_id": level, "points": points, "closed": closed,
                               "height": 2500});
        if name == "wall.create" {
            input["thickness"] = json!(200);
        }
        self.ok(name, input)["wall_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect()
    }

    /// Rectangle 5 × 4 m de murs existants.
    fn existing_rect(&mut self) -> Vec<String> {
        let w = self.walls(
            "wall.create",
            json!([[0, 0], [5000, 0], [5000, 4000], [0, 4000]]),
            true,
        );
        self.ok("phase.set", json!({"object_ids": w, "created": "existing"}));
        w
    }

    fn door(&mut self, wall: &str) -> String {
        self.ok(
            "door.place",
            json!({"wall_id": wall, "offset": 1000, "width": 830, "height": 2040, "kind": "swing"}),
        )["opening_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn window(&mut self, wall: &str) -> String {
        self.ok(
            "window.place",
            json!({"wall_id": wall, "offset": 1000, "width": 1200, "height": 1250, "sill": 950,
                   "kind": "double"}),
        )["opening_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn compute(&mut self, input: Value) -> Value {
        self.ok("takeoff.compute", input)
    }

    fn lines(&mut self, input: Value) -> Vec<Value> {
        self.compute(input)["lines"].as_array().unwrap().clone()
    }
}

fn phase_of(lines: &[Value], object: &str) -> Vec<String> {
    let mut v: Vec<String> = lines
        .iter()
        .filter(|l| l["object_ids"][0] == object)
        .map(|l| l["phase"].as_str().unwrap_or("-").to_owned())
        .collect();
    v.dedup();
    v
}

#[test]
fn req01_phase_par_ligne() {
    let mut t = T::new();
    let w = t.existing_rect();
    t.ok("phase.demolish", json!({"object_ids": [w[2]]}));
    let part = t.walls(
        "partition.create",
        json!([[2500, 100], [2500, 3900]]),
        false,
    );
    let lines = t.lines(json!({}));
    assert_eq!(phase_of(&lines, &w[0]), ["kept"]);
    assert_eq!(phase_of(&lines, &w[2]), ["demolished"]);
    assert_eq!(phase_of(&lines, &part[0]), ["new"]);
    // Lignes sans phase : pièces (sols, plafonds, plinthes).
    assert!(lines
        .iter()
        .any(|l| l["category"] == "floor_covering" && l.get("phase").is_none()));
}

#[test]
fn req02_demolition_partielle() {
    let mut t = T::new();
    let w = t.existing_rect();
    // Porte neuve 0,83 × 2,04 dans un mur existant de 0,20.
    let door = t.door(&w[0]);
    let lines = t.lines(json!({"categories": ["partial_demolition", "door"]}));
    let demo: Vec<&Value> = lines
        .iter()
        .filter(|l| l["category"] == "partial_demolition")
        .collect();
    assert_eq!(demo.len(), 1);
    assert_eq!(demo[0]["phase"], "demolished");
    assert_eq!(demo[0]["unit"], "m3");
    assert_eq!(demo[0]["trade"], "demolition");
    assert_eq!(demo[0]["quantity"], 0.339);
    assert_eq!(demo[0]["object_ids"], json!([door, w[0]]));
    // La porte elle-même est neuve.
    let d: Vec<&Value> = lines.iter().filter(|l| l["category"] == "door").collect();
    assert_eq!(d[0]["phase"], "new");
    // Mur passé neuf : plus de démolition partielle.
    t.ok("phase.set", json!({"object_ids": [w[0]], "created": "new"}));
    assert!(t
        .lines(json!({"categories": ["partial_demolition"]}))
        .is_empty());
}

#[test]
fn req03_rebouchage() {
    let mut t = T::new();
    let w = t.existing_rect();
    let win = t.window(&w[1]);
    t.ok(
        "phase.set",
        json!({"object_ids": [win], "created": "existing"}),
    );
    assert!(t.lines(json!({"categories": ["infill"]})).is_empty());
    t.ok("phase.demolish", json!({"object_ids": [win]}));
    let lines = t.lines(json!({"categories": ["infill", "window"]}));
    let infill: Vec<&Value> = lines.iter().filter(|l| l["category"] == "infill").collect();
    assert_eq!(infill.len(), 1);
    assert_eq!(infill[0]["phase"], "new");
    // 1,20 × 1,25 × 0,20 = 0,3 m³.
    assert_eq!(infill[0]["quantity"], 0.3);
    assert_eq!(infill[0]["object_ids"], json!([win, w[1]]));
    let window: Vec<&Value> = lines.iter().filter(|l| l["category"] == "window").collect();
    assert_eq!(window[0]["phase"], "demolished");
}

/// Projet mêlant les trois états : murs conservés, un mur démoli, une cloison neuve, une porte
/// neuve (démolition partielle).
fn mixed() -> (T, Vec<String>) {
    let mut t = T::new();
    let w = t.existing_rect();
    t.ok("phase.demolish", json!({"object_ids": [w[2]]}));
    t.walls(
        "partition.create",
        json!([[2500, 100], [2500, 3900]]),
        false,
    );
    t.door(&w[0]);
    (t, w)
}

#[test]
fn req04_totaux_par_phase() {
    let (mut t, _) = mixed();
    let out = t.compute(json!({"group_by": ["phase"]}));
    let mut phases: Vec<String> = out["totals"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|x| x["group"]["phase"].as_str().map(str::to_owned))
        .collect();
    phases.sort();
    phases.dedup();
    assert_eq!(phases, ["demolished", "kept", "new"]);
    // Les totaux d'un état additionnent ses lignes.
    let lines = out["lines"].as_array().unwrap();
    for ph in ["kept", "demolished", "new"] {
        for unit in ["m2", "m3", "u"] {
            let sum: f64 = lines
                .iter()
                .filter(|l| l["phase"] == ph && l["unit"] == unit)
                .map(|l| l["quantity"].as_f64().unwrap())
                .sum();
            let tot: f64 = out["totals"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|x| x["group"]["phase"] == ph && x["unit"] == unit)
                .map(|x| x["quantity"].as_f64().unwrap())
                .sum();
            assert!((sum - tot).abs() < 0.02, "{ph} {unit} : {sum} ≠ {tot}");
        }
    }
}

#[test]
fn req05_totaux_phase_et_lot() {
    let (mut t, _) = mixed();
    let out = t.compute(json!({"group_by": ["phase", "trade"]}));
    let groups: std::collections::BTreeSet<(String, String)> = out["totals"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|x| {
            Some((
                x["group"]["phase"].as_str()?.to_owned(),
                x["group"]["trade"].as_str()?.to_owned(),
            ))
        })
        .collect();
    for g in [
        ("kept", "structure"),
        ("demolished", "structure"),
        ("demolished", "demolition"),
        ("new", "drywall"),
        ("new", "joinery"),
    ] {
        assert!(
            groups.contains(&(g.0.to_owned(), g.1.to_owned())),
            "{g:?} absent de {groups:?}"
        );
    }
}

#[test]
fn req06_filtre_d_etat() {
    let (mut t, _) = mixed();
    let lines = t.lines(json!({"phase_filter": ["demolished"]}));
    assert!(!lines.is_empty());
    assert!(lines.iter().all(|l| l["phase"] == "demolished"));
    assert!(lines.iter().any(|l| l["category"] == "partial_demolition"));
    let out = t.compute(json!({"phase_filter": ["kept", "new"], "group_by": ["phase"]}));
    assert!(out["lines"]
        .as_array()
        .unwrap()
        .iter()
        .all(|l| l["phase"] == "kept" || l["phase"] == "new"));
    assert!(out["totals"]
        .as_array()
        .unwrap()
        .iter()
        .all(|x| x["group"]["phase"] != "demolished"));
    // État inconnu refusé.
    let mut input = json!({"phase_filter": ["ruined"]});
    input["doc"] = t.doc.clone().into();
    let e = t
        .reg
        .execute("takeoff.compute", input, &mut t.ws)
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

#[test]
fn req07_provisoire_compte_a_part() {
    let mut t = T::new();
    t.existing_rect();
    // Étaiement : mur provisoire neuf.
    let shoring = t.walls("wall.create", json!([[1000, 1000], [3000, 1000]]), false);
    t.ok(
        "phase.set",
        json!({"object_ids": shoring, "created": "new", "temporary": true}),
    );
    let lines = t.lines(json!({}));
    assert_eq!(phase_of(&lines, &shoring[0]), ["temporary"]);
    let only = t.lines(json!({"phase_filter": ["temporary"]}));
    assert!(!only.is_empty());
    assert!(only.iter().all(|l| l["object_ids"][0] == shoring[0]));
    let out = t.compute(json!({"group_by": ["phase"]}));
    let tmp: Vec<&Value> = out["totals"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|x| x["group"]["phase"] == "temporary")
        .collect();
    assert!(!tmp.is_empty());
    assert!(tmp.iter().all(|x| x["object_ids"] == json!([shoring[0]])));
}
