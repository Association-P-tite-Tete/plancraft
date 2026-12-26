//! Tests de la story S10.2 : plan de travail, crédence, découpes évier et plaque (tableau
//! « Vérification »).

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
    /// Murs (bas, droite, haut, gauche) de la pièce intérieure 3470 × 2500 : faces intérieures
    /// en y = 0, x = 3470, y = 2500, x = 0. Le long du mur du bas, la face intérieure va de
    /// x = 0 (offset 100) à x = 3470 ; le long du mur de gauche, tracé de haut en bas depuis
    /// y = 2600.
    walls: Vec<String>,
}

impl T {
    fn new() -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg
            .execute("project.new", json!({"name": "Cuisine"}), &mut ws)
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
            json!({"level_id": l0, "points": [[-100, -100], [3570, -100], [3570, 2600], [-100, 2600]], "closed": true, "thickness": 200}),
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
    /// Meuble posé sur la face intérieure du mur `wall`, bord à `offset` le long du tracé.
    fn on_wall(&mut self, wall: usize, kind: &str, width: f64, offset: f64) -> Value {
        let w = self.walls[wall].clone();
        let l0 = self.l0.clone();
        self.run(
            "kitchen.cabinet.place",
            json!({"level_id": l0, "kind": kind, "width_mm": width, "wall_id": w, "side": "left", "offset": offset}),
        )["cabinet_id"]
            .clone()
    }
    /// Quatre meubles bas de 60 sur le mur du bas, de x = 0 à x = 2400.
    fn four(&mut self) -> Vec<Value> {
        (0..4)
            .map(|i| self.on_wall(0, "base", 600.0, 100.0 + 600.0 * i as f64))
            .collect()
    }
    fn worktop(&mut self, ids: &[Value], extra: Value) -> Value {
        let mut input = json!({"cabinet_ids": ids});
        for (k, v) in extra.as_object().unwrap() {
            input[k] = v.clone();
        }
        self.run("kitchen.worktop.create", input)
    }
    fn worktops(&mut self) -> Vec<Value> {
        self.run("kitchen.list", json!({}))["worktops"]
            .as_array()
            .unwrap()
            .clone()
    }
}

/// Boîte englobante d'un anneau `[[x, y], …]` : `[xmin, ymin, xmax, ymax]`.
fn bbox(ring: &Value) -> [f64; 4] {
    ring.as_array()
        .unwrap()
        .iter()
        .fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| {
            let (x, y) = (p[0].as_f64().unwrap(), p[1].as_f64().unwrap());
            [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)]
        })
}

fn near(a: [f64; 4], b: [f64; 4]) -> bool {
    a.iter().zip(&b).all(|(x, y)| (x - y).abs() < 0.05)
}

fn seg_len(j: &Value) -> f64 {
    let (a, b) = (&j["from"], &j["to"]);
    (a[0].as_f64().unwrap() - b[0].as_f64().unwrap())
        .hypot(a[1].as_f64().unwrap() - b[1].as_f64().unwrap())
}

/// REQ-01 : quatre meubles bas : un plan continu qui les couvre ; annulable.
#[test]
fn req01_plan_continu() {
    let mut t = T::new();
    let ids = t.four();
    let out = t.worktop(&ids, json!({}));
    assert_eq!(out["polygons"].as_array().unwrap().len(), 1, "{out}");
    assert_eq!(out["polygon"].as_array().unwrap().len(), 4, "{out}");
    assert!(
        near(bbox(&out["polygon"]), [0.0, 0.0, 2400.0, 620.0]),
        "{out}"
    );
    assert_eq!(out["joints"], json!([]));
    assert_eq!(out["warnings"], json!([]));
    assert_eq!(out["top"], 908.0, "870 + 38");
    t.run("history.undo", json!({}));
    assert!(t.worktops().is_empty());
    t.run("history.redo", json!({}));
    assert_eq!(t.worktops().len(), 1);
}

/// Supprimer le voisin d'un meuble couvert puis annuler : le plan de travail ne s'étend pas à lui.
#[test]
fn annuler_ne_change_pas_le_plan() {
    let mut t = T::new();
    let ids = t.four();
    t.worktop(&ids[..1], json!({}));
    let before = t.ws.docs[&t.doc].project.clone();
    t.run("edit.delete", json!({"ids": [ids[1]]}));
    t.run("history.undo", json!({}));
    assert!(t.ws.docs[&t.doc].project == before, "annulation inexacte");
}

/// REQ-02 : débord avant de 20 devant les façades ; débords latéraux aux bouts libres, coupés par
/// le mur de gauche.
#[test]
fn req02_debords() {
    let mut t = T::new();
    let ids = t.four();
    let out = t.worktop(
        &ids,
        json!({"front_overhang": 20, "side_overhangs": [30, 40]}),
    );
    assert!(
        near(bbox(&out["polygon"]), [0.0, 0.0, 2440.0, 620.0]),
        "{out}"
    );
    let id = out["worktop_id"].clone();
    let out = t.run(
        "kitchen.worktop.update",
        json!({"worktop_id": id, "front_overhang": 35, "side_overhangs": [0, 0]}),
    );
    assert!(
        near(bbox(&out["polygon"]), [0.0, 0.0, 2400.0, 635.0]),
        "{out}"
    );
    // Débord négatif refusé.
    let e = t
        .exec(
            "kitchen.worktop.update",
            json!({"worktop_id": id, "front_overhang": -5}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

/// Meubles en L : quatre sur le mur du bas, trois sur le mur de gauche (de y = 600 à 2400).
fn l_shape(t: &mut T) -> Vec<Value> {
    let mut ids = t.four();
    for o in [200.0, 800.0, 1400.0] {
        ids.push(t.on_wall(3, "base", 600.0, o));
    }
    ids
}

/// REQ-03 : meubles en L : un seul contour, un joint d'angle là où la branche courte bute.
#[test]
fn req03_angle() {
    let mut t = T::new();
    let ids = l_shape(&mut t);
    let out = t.worktop(&ids, json!({}));
    assert_eq!(out["polygons"].as_array().unwrap().len(), 1, "{out}");
    assert_eq!(out["polygon"].as_array().unwrap().len(), 6, "{out}");
    assert!(
        near(bbox(&out["polygon"]), [0.0, 0.0, 2400.0, 2400.0]),
        "{out}"
    );
    let joints = out["joints"].as_array().unwrap();
    assert_eq!(joints.len(), 1, "{out}");
    assert_eq!(joints[0]["kind"], "corner");
    assert!((seg_len(&joints[0]) - 620.0).abs() < 0.1, "{out}");
    for p in [&joints[0]["from"], &joints[0]["to"]] {
        assert!((p[1].as_f64().unwrap() - 620.0).abs() < 0.1, "{out}");
    }
}

/// REQ-04 : meuble ajouté au bout : plan prolongé ; supprimé : plan raccourci ; annulation.
#[test]
fn req04_mise_a_jour() {
    let mut t = T::new();
    let ids = t.four();
    t.worktop(&ids, json!({}));
    let extra = t.on_wall(0, "base", 600.0, 2500.0);
    let w = &t.worktops()[0];
    assert_eq!(w["cabinet_ids"].as_array().unwrap().len(), 5, "{w}");
    assert!(
        near(bbox(&w["polygons"][0]), [0.0, 0.0, 3000.0, 620.0]),
        "{w}"
    );
    // Un meuble haut au-dessus n'entre pas dans le plan.
    t.on_wall(0, "wall", 600.0, 100.0);
    assert_eq!(t.worktops()[0]["cabinet_ids"].as_array().unwrap().len(), 5);
    t.run("kitchen.cabinet.delete", json!({"cabinet_id": extra}));
    let w = &t.worktops()[0];
    assert_eq!(w["cabinet_ids"].as_array().unwrap().len(), 4, "{w}");
    assert!(
        near(bbox(&w["polygons"][0]), [0.0, 0.0, 2400.0, 620.0]),
        "{w}"
    );
    t.run("history.undo", json!({}));
    let w = &t.worktops()[0];
    assert!(
        near(bbox(&w["polygons"][0]), [0.0, 0.0, 3000.0, 620.0]),
        "{w}"
    );
    // Meuble couvert déplacé : le contour suit.
    t.run(
        "kitchen.cabinet.update",
        json!({"cabinet_id": ids[0], "depth": 650}),
    );
    let w = &t.worktops()[0];
    assert!(
        near(bbox(&w["polygons"][0]), [0.0, 0.0, 3000.0, 670.0]),
        "{w}"
    );
}

/// REQ-05 : évier 800 × 450 : la découpe est enregistrée et percée ; annulation.
#[test]
fn req05_decoupe() {
    let mut t = T::new();
    let ids = t.four();
    let wt = t.worktop(&ids, json!({}))["worktop_id"].clone();
    let out = t.run(
        "kitchen.cutout.add",
        json!({"worktop_id": wt, "kind": "sink", "center": [1200, 320], "width": 800, "depth": 450}),
    );
    assert_eq!(out["warnings"], json!([]), "{out}");
    assert!(
        near(bbox(&out["polygon"]), [800.0, 95.0, 1600.0, 545.0]),
        "{out}"
    );
    let w = &t.worktops()[0];
    assert_eq!(w["cutouts"][0]["kind"], "sink");
    assert_eq!(w["cutouts"][0]["width"], 800.0);
    t.run(
        "kitchen.cutout.add",
        json!({"worktop_id": wt, "kind": "hob", "center": [400, 320], "width": 560, "depth": 490}),
    );
    assert_eq!(t.worktops()[0]["cutouts"].as_array().unwrap().len(), 2);
    t.run("history.undo", json!({}));
    assert_eq!(t.worktops()[0]["cutouts"].as_array().unwrap().len(), 1);
    let cid = out["cutout_id"].clone();
    t.run("kitchen.cutout.delete", json!({"cutout_id": cid}));
    assert_eq!(t.worktops()[0]["cutouts"], json!([]));
    let e = t
        .exec("kitchen.cutout.delete", json!({"cutout_id": cid}))
        .unwrap_err();
    assert_eq!(e.code, "cutout_not_found");
}

/// REQ-06 : découpe à 30 du bord avant pour un minimum de 50 : `cutout_too_close_to_edge` ;
/// découpe hors du plan refusée.
#[test]
fn req06_decoupe_trop_pres() {
    let mut t = T::new();
    let ids = t.four();
    let wt = t.worktop(&ids, json!({"min_cutout_edge_mm": 50}))["worktop_id"].clone();
    let out = t.run(
        "kitchen.cutout.add",
        json!({"worktop_id": wt, "kind": "hob", "center": [1200, 335], "width": 600, "depth": 510}),
    );
    let w = &out["warnings"];
    assert_eq!(w.as_array().unwrap().len(), 1, "{out}");
    assert_eq!(w[0]["code"], "cutout_too_close_to_edge");
    assert_eq!(w[0]["distance"], 30.0);
    assert_eq!(w[0]["min"], 50.0);
    assert_eq!(
        t.worktops()[0]["warnings"][0]["code"],
        "cutout_too_close_to_edge"
    );
    // Minimum abaissé à 20 : plus d'avertissement.
    t.run(
        "kitchen.worktop.update",
        json!({"worktop_id": wt, "min_cutout_edge_mm": 20}),
    );
    assert!(t.worktops()[0].get("warnings").is_none());
    let e = t
        .exec(
            "kitchen.cutout.add",
            json!({"worktop_id": wt, "kind": "sink", "center": [2300, 300], "width": 600, "depth": 400}),
        )
        .unwrap_err();
    assert_eq!(e.code, "cutout_outside_worktop");
    let e = t
        .exec(
            "kitchen.cutout.add",
            json!({"worktop_id": ids[0], "kind": "sink", "center": [300, 300], "width": 400, "depth": 400}),
        )
        .unwrap_err();
    assert_eq!(e.code, "worktop_not_found");
}

/// REQ-07 : crédence entre le plan et les meubles hauts ; hauteur réglable.
#[test]
fn req07_credence() {
    let mut t = T::new();
    let ids = t.four();
    for i in 0..4 {
        t.on_wall(0, "wall", 600.0, 100.0 + 600.0 * i as f64);
    }
    let wt = t.worktop(&ids, json!({}))["worktop_id"].clone();
    let out = t.run("kitchen.backsplash.create", json!({"worktop_id": wt}));
    assert_eq!(out["height"], 542.0, "1450 - 908 : {out}");
    let segs = out["segments"].as_array().unwrap();
    // Le long du mur du bas (2400) et en retour contre le mur de gauche (620).
    let mut lens: Vec<f64> = segs
        .iter()
        .map(|s| {
            (s[0][0].as_f64().unwrap() - s[1][0].as_f64().unwrap())
                .hypot(s[0][1].as_f64().unwrap() - s[1][1].as_f64().unwrap())
        })
        .collect();
    lens.sort_by(f64::total_cmp);
    assert_eq!(lens.len(), 2, "{out}");
    assert!(
        (lens[0] - 620.0).abs() < 0.1 && (lens[1] - 2400.0).abs() < 0.1,
        "{lens:?}"
    );
    let out = t.run(
        "kitchen.backsplash.create",
        json!({"worktop_id": wt, "height_mm": 600, "material_id": "wall_tile_white"}),
    );
    assert_eq!(out["height"], 600.0);
    let w = &t.worktops()[0];
    assert_eq!(w["backsplash"]["height"], 600.0);
    assert_eq!(w["backsplash"]["material_id"], "wall_tile_white");
    t.run("history.undo", json!({}));
    assert_eq!(t.worktops()[0]["backsplash"]["height"], 542.0);
    t.run("kitchen.backsplash.delete", json!({"worktop_id": wt}));
    assert!(t.worktops()[0].get("backsplash").is_none());
}

/// REQ-08 : épaisseur et matériau enregistrés ; un nouveau matériau prend son épaisseur.
#[test]
fn req08_materiau_epaisseur() {
    let mut t = T::new();
    let ids = t.four();
    let wt = t.worktop(&ids, json!({"thickness_mm": 38, "material_id": "laminate"}))["worktop_id"]
        .clone();
    let w = &t.worktops()[0];
    assert_eq!(w["thickness"], 38.0);
    assert_eq!(w["material_id"], "laminate");
    t.run(
        "kitchen.worktop.update",
        json!({"worktop_id": wt, "material_id": "quartz"}),
    );
    let w = &t.worktops()[0];
    assert_eq!(w["thickness"], 20.0);
    assert_eq!(w["max_length"], 3000.0);
    let e = t
        .exec(
            "kitchen.worktop.update",
            json!({"worktop_id": wt, "material_id": "marbre-inconnu"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "material_not_found");
    let names = t.run("kitchen.list", json!({}))["worktop_materials"].clone();
    assert_eq!(names[0]["id"], "laminate");
    assert_eq!(names[0]["name"], "Stratifié");
}

/// REQ-09 : plan de 4500 pour une longueur maximale de 4100 : joint proposé et signalé.
#[test]
fn req09_longueur_maximale() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    // Îlot libre de 5 × 900, loin des murs.
    let ids: Vec<Value> = (0..5)
        .map(|i| {
            t.run(
                "kitchen.cabinet.place",
                json!({"level_id": l0, "kind": "base", "width_mm": 900, "point": [450 + 900 * i, 6000]}),
            )["cabinet_id"]
                .clone()
        })
        .collect();
    let out = t.worktop(&ids, json!({"front_overhang": 0}));
    assert!(
        near(bbox(&out["polygon"]), [0.0, 5700.0, 4500.0, 6300.0]),
        "{out}"
    );
    let w = &out["warnings"];
    assert_eq!(w.as_array().unwrap().len(), 1, "{out}");
    assert_eq!(w[0]["code"], "worktop_too_long");
    assert_eq!(w[0]["length"], 4500.0);
    assert_eq!(w[0]["max_length"], 4100.0);
    let joints = out["joints"].as_array().unwrap();
    assert_eq!(joints.len(), 1);
    assert_eq!(joints[0]["kind"], "length");
    assert_eq!(joints[0]["from"][0], 2250.0);
    assert!((seg_len(&joints[0]) - 600.0).abs() < 0.1);
    let wt = out["worktop_id"].clone();
    let out = t.run(
        "kitchen.worktop.update",
        json!({"worktop_id": wt, "max_length_mm": 5000}),
    );
    assert_eq!(out["warnings"], json!([]));
    assert_eq!(out["joints"], json!([]));
}

/// Contrôles d'entrée : meuble inconnu, meuble haut, meuble déjà couvert, plan inconnu.
#[test]
fn controles() {
    let mut t = T::new();
    let ids = t.four();
    let haut = t.on_wall(0, "wall", 600.0, 100.0);
    let e = t
        .exec(
            "kitchen.worktop.create",
            json!({"cabinet_ids": [ids[0], haut]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    let e = t
        .exec(
            "kitchen.worktop.create",
            json!({"cabinet_ids": ["0196a8f2-0000-7000-8000-00000000ffff"]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "cabinet_not_found");
    t.worktop(&ids[..2], json!({}));
    let e = t
        .exec(
            "kitchen.worktop.create",
            json!({"cabinet_ids": [ids[1], ids[2]]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    let e = t
        .exec("kitchen.worktop.delete", json!({"worktop_id": ids[0]}))
        .unwrap_err();
    assert_eq!(e.code, "worktop_not_found");
    let wt = t.worktops()[0]["worktop_id"].clone();
    t.run("kitchen.worktop.delete", json!({"worktop_id": wt}));
    assert!(t.worktops().is_empty());
    t.run("history.undo", json!({}));
    assert_eq!(t.worktops().len(), 1);
}
