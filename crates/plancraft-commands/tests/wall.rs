//! Tests de la story S03.1 : commandes des murs (tableau « Vérification »).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{registry, CommandError, Env, Registry, Workspace};
use plancraft_model::{read_project, write_project};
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
    /// Projet neuf ; le niveau `RDC` (hauteur d'étage 2 700) sert de `L0`.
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
    fn create(&mut self, points: Value) -> Vec<String> {
        let l0 = self.l0.clone();
        let out = self.run("wall.create", json!({"level_id": l0, "points": points}));
        out["wall_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect()
    }
    fn walls(&mut self) -> Vec<Value> {
        self.run("wall.list", json!({}))["walls"]
            .as_array()
            .unwrap()
            .clone()
    }
    fn outline(&mut self, i: usize) -> Vec<Vec<[f64; 2]>> {
        serde_json::from_value(self.walls()[i]["outline"].clone()).unwrap()
    }
}

fn has(ring: &[[f64; 2]], p: [f64; 2]) -> bool {
    ring.iter()
        .any(|q| (q[0] - p[0]).abs() < 1e-6 && (q[1] - p[1]).abs() < 1e-6)
}

const RECT: [[f64; 2]; 4] = [
    [0.0, -100.0],
    [5000.0, -100.0],
    [5000.0, 100.0],
    [0.0, 100.0],
];

fn is_rect(rings: &[Vec<[f64; 2]>]) -> bool {
    rings.len() == 1 && rings[0].len() == 4 && RECT.iter().all(|p| has(&rings[0], *p))
}

#[test]
fn req01_req04_req05_mur_droit_et_valeurs_par_defaut() {
    let mut t = T::new();
    let ids = t.create(json!([[0, 0], [5000, 0]]));
    assert_eq!(ids.len(), 1);
    let w = &t.walls()[0];
    assert_eq!(w["thickness"], json!(200.0));
    assert_eq!(w["height"], json!(2700.0));
    assert_eq!(w["alignment"], json!("center"));
    assert_eq!(w["level_id"], json!(t.l0));
    assert!(is_rect(&t.outline(0)));
    // Préférence du projet changée à la main : nouvelle épaisseur par défaut.
    t.ws.docs
        .get_mut(&t.doc)
        .unwrap()
        .project
        .preferences
        .wall_thickness = 150.0;
    t.create(json!([[0, 3000], [5000, 3000]]));
    assert_eq!(t.walls()[1]["thickness"], json!(150.0));
}

#[test]
fn req02_req07_chaine_et_raccord_en_l() {
    let mut t = T::new();
    let ids = t.create(json!([[0, 0], [5000, 0], [5000, 4000]]));
    assert_eq!(ids.len(), 2);
    for i in 0..2 {
        let o = t.outline(i);
        assert!(has(&o[0], [5100.0, -100.0]) && has(&o[0], [4900.0, 100.0]));
    }
}

#[test]
fn req03_chaine_fermee() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    let out = t.run(
        "wall.create",
        json!({"level_id": l0, "points": [[0, 0], [5000, 0], [5000, 4000], [0, 4000]], "closed": true}),
    );
    assert_eq!(out["wall_ids"].as_array().unwrap().len(), 4);
    let corners = [
        [-100.0, -100.0],
        [5100.0, -100.0],
        [5100.0, 4100.0],
        [-100.0, 4100.0],
    ];
    let all: Vec<[f64; 2]> = (0..4).flat_map(|i| t.outline(i).concat()).collect();
    for c in corners {
        assert!(has(&all, c), "angle {c:?}");
    }
    // Dernier point posé sur le premier : toujours 4 murs.
    let mut t = T::new();
    let l0 = t.l0.clone();
    let out = t.run(
        "wall.create",
        json!({"level_id": l0, "points": [[0, 0], [5000, 0], [5000, 4000], [0, 4000], [0, 0]], "closed": true}),
    );
    assert_eq!(out["wall_ids"].as_array().unwrap().len(), 4);
    // Chaîne de deux points fermée : refusée.
    let e = t
        .exec(
            "wall.create",
            json!({"level_id": l0, "points": [[0, 0], [5000, 0]], "closed": true}),
        )
        .unwrap_err();
    assert_eq!(
        (e.code.as_str(), Some(e.path.as_str())),
        ("invalid_input", Some("/closed"))
    );
}

#[test]
fn req06_alignement() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    t.run(
        "wall.create",
        json!({"level_id": l0, "points": [[0, 0], [5000, 0]], "alignment": "left"}),
    );
    let o = t.outline(0);
    assert!(has(&o[0], [0.0, -200.0]) && has(&o[0], [5000.0, 0.0]));
}

#[test]
fn req08_req09_raccord_en_t_et_req15_annulation() {
    let mut t = T::new();
    t.create(json!([[0, 0], [5000, 0]]));
    t.create(json!([[2500, 0], [2500, 3000]]));
    assert_eq!(t.walls().len(), 2);
    assert!(is_rect(&t.outline(0)), "A reste un seul mur de 5000");
    let b = t.outline(1);
    assert!(has(&b[0], [2400.0, 100.0]) && has(&b[0], [2600.0, 100.0]));
    t.run("history.undo", json!({}));
    assert_eq!(t.walls().len(), 1);
    assert!(is_rect(&t.outline(0)));
    t.run("history.redo", json!({}));
    assert_eq!(t.walls().len(), 2);
}

#[test]
fn req10_croisement() {
    let mut t = T::new();
    t.create(json!([[0, 0], [5000, 0]]));
    t.create(json!([[2500, -2000], [2500, 2000]]));
    assert_eq!(t.walls().len(), 2);
    assert_eq!(t.outline(0).len(), 1);
    assert_eq!(
        t.outline(1).len(),
        2,
        "le mur récent est coupé, pas dupliqué"
    );
}

#[test]
fn req11_req17_suppression_recalcule_les_raccords() {
    let mut t = T::new();
    let ids = t.create(json!([[0, 0], [5000, 0], [5000, 4000]]));
    t.run("wall.delete", json!({"wall_id": ids[1]}));
    assert_eq!(t.walls().len(), 1);
    assert!(is_rect(&t.outline(0)));
    // Annuler remet le mur avec son identifiant, et le raccord.
    t.run("history.undo", json!({}));
    let walls = t.walls();
    assert_eq!(walls[1]["wall_id"], json!(ids[1]));
    assert!(has(&t.outline(0)[0], [5100.0, -100.0]));
}

#[test]
fn req12_mur_trop_court() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    let before = t.ws.docs[&t.doc].project.clone();
    let e = t
        .exec(
            "wall.create",
            json!({"level_id": l0, "points": [[0, 0], [0.5, 0]]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "wall_too_short");
    assert_eq!(Some(e.path.as_str()), Some("/points/1"));
    assert_eq!(t.ws.docs[&t.doc].project, before, "projet inchangé");
    // Le second segment d'une chaîne.
    let e = t
        .exec(
            "wall.create",
            json!({"level_id": l0, "points": [[0, 0], [3000, 0], [3000, 0.2]]}),
        )
        .unwrap_err();
    assert_eq!(Some(e.path.as_str()), Some("/points/2"));
    assert!(t.walls().is_empty());
}

#[test]
fn req13_req14_req18_refus() {
    let mut t = T::new();
    let e = t
        .exec(
            "wall.create",
            json!({"level_id": "019b0a1e-9f40-7000-8000-00000000ffff", "points": [[0, 0], [5000, 0]]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "level_not_found");
    let e = t
        .exec(
            "wall.create",
            json!({"level_id": "X", "points": [[0, 0], [5000, 0]]}),
        )
        .unwrap_err();
    assert_eq!(
        e.code, "invalid_input",
        "identifiant mal formé : refusé par le schéma"
    );
    let l0 = t.l0.clone();
    for field in ["thickness", "height"] {
        for v in [0.0, -10.0] {
            let mut input = json!({"level_id": l0, "points": [[0, 0], [5000, 0]]});
            input[field] = v.into();
            let e = t.exec("wall.create", input).unwrap_err();
            assert_eq!(e.code, "invalid_input");
            assert_eq!(Some(e.path.as_str()), Some(format!("/{field}").as_str()));
        }
    }
    let absent = "019b0a1e-9f40-7000-8000-00000000eeee";
    let e = t
        .exec("wall.delete", json!({"wall_id": absent}))
        .unwrap_err();
    assert_eq!(e.code, "wall_not_found");
    let e = t
        .exec("wall.update", json!({"wall_id": absent, "height": 2000}))
        .unwrap_err();
    assert_eq!(e.code, "wall_not_found");
    let e = t.exec("wall.delete", json!({})).unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

#[test]
fn req16_modification() {
    let mut t = T::new();
    let ids = t.create(json!([[0, 0], [5000, 0]]));
    t.run("wall.update", json!({"wall_id": ids[0], "thickness": 300}));
    let w = &t.walls()[0];
    assert_eq!(w["thickness"], json!(300.0));
    assert_eq!(w["start"], json!([0.0, 0.0]));
    assert_eq!(w["end"], json!([5000.0, 0.0]));
    assert_eq!(w["height"], json!(2700.0));
    let e = t
        .exec("wall.update", json!({"wall_id": ids[0], "end": [0.3, 0]}))
        .unwrap_err();
    assert_eq!(
        (e.code.as_str(), Some(e.path.as_str())),
        ("wall_too_short", Some("/end"))
    );
    t.run("history.undo", json!({}));
    assert_eq!(t.walls()[0]["thickness"], json!(200.0));
}

#[test]
fn niveau_avec_murs() {
    let mut t = T::new();
    let level = t.run(
        "level.create",
        json!({"name": "R+1", "kind": "storey", "storey_height": 2500, "floor_thickness": 200}),
    )["level_id"]
        .clone();
    t.run(
        "wall.create",
        json!({"level_id": level, "points": [[0, 0], [4000, 0]]}),
    );
    assert_eq!(
        t.walls()[0]["height"],
        json!(2500.0),
        "REQ-05 : hauteur d'étage du niveau"
    );
    let e = t
        .exec("level.delete", json!({ "level_id": level }))
        .unwrap_err();
    assert_eq!(e.code, "level_not_empty");
    let before = t.walls();
    t.run("level.delete", json!({"level_id": level, "force": true}));
    assert!(t.walls().is_empty());
    t.run("history.undo", json!({}));
    assert_eq!(t.walls(), before, "murs remis avec le niveau");
}

#[test]
fn aller_retour_et_rejeu() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    t.run(
        "wall.create",
        json!({"level_id": l0, "points": [[0, 0], [5000, 0], [5000, 4000], [0, 4000]], "closed": true}),
    );
    let walls = t.walls();
    let p = t.ws.docs[&t.doc].project.clone();
    let back = read_project(&write_project(&p)).unwrap();
    assert_eq!(back, p);
    let replayed = t.run("history.replay", json!({}))["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(t.ws.docs[&replayed].project.levels, p.levels);
    assert_eq!(walls.len(), 4);
}

#[test]
fn vue_cadre_les_murs() {
    let mut t = T::new();
    let ids = t.create(json!([[0, 0], [5000, 0], [5000, 4000]]));
    let out = t.run("view.fit", json!({"view_id": "plan"}));
    assert_eq!(out["bbox"], json!([0.0, -100.0, 5100.0, 4000.0]));
    let out = t.run(
        "view.fit",
        json!({"view_id": "plan", "object_ids": [ids[1]]}),
    );
    assert_eq!(out["bbox"], json!([4900.0, 0.0, 5100.0, 4000.0]));
}

#[test]
fn propriete_tout_annuler() {
    // Suites de créations, modifications et suppressions, puis tout annuler : projet de départ.
    let mut t = T::new();
    let start = t.ws.docs[&t.doc].project.clone();
    let mut seed = 7u64;
    let mut next = |m: u64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 33) % m
    };
    let mut done = 0;
    for _ in 0..60 {
        let ids: Vec<String> = t
            .walls()
            .iter()
            .map(|w| w["wall_id"].as_str().unwrap().to_owned())
            .collect();
        let r = match next(3) {
            0 | 1 if ids.is_empty() || next(2) == 0 => {
                let (x, y) = (next(8) as f64 * 1000.0, next(8) as f64 * 1000.0);
                let l0 = t.l0.clone();
                t.exec(
                    "wall.create",
                    json!({"level_id": l0, "points": [[x, y], [x + 3000.0, y], [x + 3000.0, y + 2000.0]]}),
                )
            }
            0 | 1 => {
                let id = &ids[next(ids.len() as u64) as usize];
                t.exec(
                    "wall.update",
                    json!({"wall_id": id, "thickness": 100 + next(3) * 50}),
                )
            }
            _ if !ids.is_empty() => {
                let id = &ids[next(ids.len() as u64) as usize];
                t.exec("wall.delete", json!({ "wall_id": id }))
            }
            _ => continue,
        };
        if r.is_ok() {
            done += 1;
        }
    }
    assert!(done > 30);
    while t.exec("history.undo", json!({})).is_ok() {}
    assert_eq!(t.ws.docs[&t.doc].project.levels, start.levels);
}
