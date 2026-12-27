//! Tests de la story S15.1 : toitures par pans (tableau « Vérification »).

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
    /// Murs de 200 dont les faces extérieures font le rectangle 10 × 8 m ; identifiants des murs
    /// sud, est, nord, ouest.
    fn house(&mut self) -> Vec<String> {
        let l0 = self.l0.clone();
        self.run(
            "wall.create",
            json!({"level_id": l0, "points": [[100, 100], [9900, 100], [9900, 7900], [100, 7900]], "closed": true, "thickness": 200, "height": 2500}),
        )["wall_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect()
    }
    fn generate(&mut self, extra: Value) -> Value {
        let mut input = json!({"level_id": self.l0, "shape": "gable", "pitch_deg": 35,
            "eave_overhang": 0, "verge_overhang": 0, "thickness": 250});
        for (k, v) in extra.as_object().unwrap() {
            input[k] = v.clone();
        }
        self.run("roof.generate", input)
    }
    fn listed(&mut self) -> Value {
        self.run("roof.list", json!({}))["roofs"].clone()
    }
}

fn close(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() < eps
}

fn f(v: &Value) -> f64 {
    v.as_f64().unwrap()
}

fn extent(pans: &Value, axis: usize) -> (f64, f64) {
    let vals: Vec<f64> = pans
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|p| p["pieces"].as_array().unwrap().iter())
        .flat_map(|piece| {
            piece["outline"]
                .as_array()
                .unwrap()
                .iter()
                .map(move |q| f(&q[axis]))
        })
        .collect();
    (
        vals.iter().copied().fold(f64::INFINITY, f64::min),
        vals.iter().copied().fold(f64::NEG_INFINITY, f64::max),
    )
}

fn code(e: CommandError) -> String {
    e.code.to_string()
}

impl T {
    /// Maison en L : faces extérieures (0,0) (10 000,0) (10 000,5 000) (5 000,5 000)
    /// (5 000,8 000) (0,8 000).
    fn ell(&mut self) {
        let l0 = self.l0.clone();
        self.run(
            "wall.create",
            json!({"level_id": l0, "points": [[100, 100], [9900, 100], [9900, 4900], [4900, 4900], [4900, 7900], [100, 7900]], "closed": true, "thickness": 200, "height": 2500}),
        );
    }
    fn computed(&mut self) -> Value {
        self.listed()[0]["computed"].clone()
    }
}

fn kinds(c: &Value, kind: &str) -> usize {
    c["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["kind"] == kind)
        .count()
}

/// REQ-01 : pan sud passé de 35° à 45°, faîtage déplacé vers le sud ; annulation.
#[test]
fn req01_pente_par_pan() {
    let mut t = T::new();
    t.house();
    let id = t.generate(json!({}))["roof_id"].clone();
    let before = t.computed()["ridge"].clone();
    assert!(close(f(&before[0][1]), 4000.0, 1e-6));
    t.run(
        "roof.plane.update",
        json!({"roof_id": id, "plane_id": 0, "slope_deg": 45}),
    );
    let c = t.computed();
    assert!(f(&c["ridge"][0][1]) < 3300.0, "{}", c["ridge"]);
    assert_eq!(c["edges"][0]["slope_deg"], 45.0);
    assert_eq!(c["edges"].as_array().unwrap().len(), 4);
    t.run("history.undo", json!({}));
    assert_eq!(t.computed()["ridge"], before);
    assert!(
        t.listed()[0]["roof"].get("edges").is_none(),
        "redevenue simple"
    );
}

/// REQ-02 : côté est en croupe, deux arêtiers ; côté inconnu refusé.
#[test]
fn req02_type_de_cote() {
    let mut t = T::new();
    t.house();
    let id = t.generate(json!({}))["roof_id"].clone();
    assert_eq!(kinds(&t.computed(), "hip"), 0);
    t.run(
        "roof.edge.set",
        json!({"roof_id": id, "edge_index": 1, "kind": "hip"}),
    );
    let c = t.computed();
    assert_eq!(kinds(&c, "hip"), 2);
    assert_eq!(c["edges"][1]["kind"], "hip");
    assert_eq!(c["gables"].as_array().unwrap().len(), 1);
    let e = t
        .exec(
            "roof.edge.set",
            json!({"roof_id": id, "edge_index": 9, "kind": "gable"}),
        )
        .unwrap_err();
    assert_eq!(code(e), "edge_not_found");
}

/// REQ-03 : débord d'égout de 500 et de rive de 200 sur le pan sud.
#[test]
fn req03_debords_par_pan() {
    let mut t = T::new();
    t.house();
    let id = t.generate(json!({}))["roof_id"].clone();
    t.run(
        "roof.plane.update",
        json!({"roof_id": id, "plane_id": 0, "eave_overhang_mm": 500, "verge_overhang_mm": 200}),
    );
    let c = t.computed();
    assert_eq!(extent(&c["pans"], 1), (-500.0, 8000.0));
    assert_eq!(extent(&c["pans"], 0), (-200.0, 10_200.0));
}

/// REQ-04 : plan en L, croupes partout puis pignons au bout des ailes : deux faîtages, une noue.
#[test]
fn req04_plan_en_l() {
    let mut t = T::new();
    t.ell();
    let id = t.generate(json!({"shape": "hip"}))["roof_id"].clone();
    assert_eq!(t.computed()["warnings"], json!(["roof_simplified"]));
    // Égouts partout (le côté 1 et le côté 4 sont les bouts des ailes).
    for k in 0..6 {
        t.run(
            "roof.edge.set",
            json!({"roof_id": id, "edge_index": k, "kind": "eave"}),
        );
    }
    let c = t.computed();
    assert_eq!(c["warnings"], json!([]));
    assert_eq!(kinds(&c, "valley"), 1);
    for k in [1, 4] {
        t.run(
            "roof.edge.set",
            json!({"roof_id": id, "edge_index": k, "kind": "gable"}),
        );
    }
    let c = t.computed();
    assert_eq!(kinds(&c, "ridge"), 2);
    assert_eq!(kinds(&c, "valley"), 1);
}

/// REQ-05 : jacobine 1200 × 1400 perçant le pan sud ; modification, hors du pan refusée,
/// suppression et annulation.
#[test]
fn req05_lucarne() {
    let mut t = T::new();
    t.house();
    let id = t.generate(json!({}))["roof_id"].clone();
    let d = t.run(
        "dormer.create",
        json!({"roof_id": id, "plane_id": 0, "kind": "gable", "position": [5000, 800], "width_mm": 1200, "height_mm": 1400}),
    )["dormer_id"]
        .clone();
    let c = t.computed();
    assert_eq!(c["dormers"][0]["id"], d);
    assert_eq!(c["dormers"][0]["footprint"].as_array().unwrap().len(), 5);
    t.run(
        "dormer.update",
        json!({"dormer_id": d, "kind": "shed", "height_mm": 1000}),
    );
    assert_eq!(
        t.computed()["dormers"][0]["footprint"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    let e = t
        .exec(
            "dormer.update",
            json!({"dormer_id": d, "position": [9900, 800]}),
        )
        .unwrap_err();
    assert_eq!(code(e), "dormer_out_of_plane");
    let e = t
        .exec(
            "dormer.create",
            json!({"roof_id": id, "plane_id": 0, "kind": "reverse", "position": [5000, 3500], "width_mm": 1200, "height_mm": 1400}),
        )
        .unwrap_err();
    assert_eq!(code(e), "dormer_out_of_plane");
    t.run("dormer.delete", json!({"dormer_id": d}));
    assert_eq!(t.computed()["dormers"], json!([]));
    let e = t
        .exec("dormer.delete", json!({"dormer_id": d}))
        .unwrap_err();
    assert_eq!(code(e), "dormer_not_found");
    t.run("history.undo", json!({}));
    assert_eq!(t.computed()["dormers"][0]["id"], d);
}

/// S15.7/REQ-07, REQ-08 : une jacobine devient capucine sans changer de place ni de taille ;
/// trop haute pour le pan, elle est refusée.
#[test]
fn s15_7_capucine() {
    let mut t = T::new();
    t.house();
    let id = t.generate(json!({}))["roof_id"].clone();
    let d = t.run(
        "dormer.create",
        json!({"roof_id": id, "plane_id": 0, "kind": "gable", "position": [5000, 800], "width_mm": 1200, "height_mm": 1000}),
    )["dormer_id"]
        .clone();
    let stored = |t: &T| t.ws.docs[&t.doc].project.levels[0].roofs[0].dormers[0].clone();
    let before = stored(&t);
    t.run("dormer.update", json!({"dormer_id": d, "kind": "hip"}));
    let after = stored(&t);
    assert_eq!(after.kind, plancraft_model::DormerKind::Hip);
    assert_eq!(
        (after.position, after.width, after.height),
        (before.position, before.width, before.height)
    );
    let e = t
        .exec("dormer.update", json!({"dormer_id": d, "height_mm": 3000}))
        .unwrap_err();
    assert_eq!(code(e), "dormer_out_of_plane");
    assert_eq!(stored(&t), after);
    t.run("history.undo", json!({}));
    assert_eq!(stored(&t), before);
}

/// S15.11/REQ-02, REQ-05, REQ-08 : débord et fronton enregistrés, refusés pour une autre forme,
/// effacés avec la forme ; hors du pan refusée.
#[test]
fn s15_11_reglages_propres_a_une_forme() {
    let mut t = T::new();
    t.house();
    let id = t.generate(json!({}))["roof_id"].clone();
    let input = |kind: &str| json!({"roof_id": id, "plane_id": 0, "kind": kind, "position": [5000, 800], "width_mm": 1200, "height_mm": 1000});
    for (kind, key, value) in [
        ("gable", "front_overhang_mm", json!(200)),
        ("half_hip", "front_overhang_mm", json!(-1)),
        ("half_hip", "front_overhang_mm", json!(2001)),
        ("half_hip", "pediment", json!("segmental")),
        // S15.12/REQ-08 : flèche au plus du demi-cercle ; pas de pente pour un toit courbe.
        ("arched", "rise_mm", json!(700)),
        ("arched", "rise_mm", json!(0)),
        ("gable", "rise_mm", json!(200)),
        ("oculus", "slope_deg", json!(30)),
    ] {
        let mut v = input(kind);
        v[key] = value;
        assert_eq!(
            code(t.exec("dormer.create", v).unwrap_err()),
            "invalid_input",
            "{kind} {key}"
        );
    }
    let mut v = input("trapezoid");
    v["width_mm"] = json!(9800);
    assert_eq!(
        code(t.exec("dormer.create", v).unwrap_err()),
        "dormer_out_of_plane"
    );
    let mut v = input("half_hip");
    v["front_overhang_mm"] = json!(200);
    let d = t.run("dormer.create", v)["dormer_id"].clone();
    let stored = |t: &T| {
        let d = &t.ws.docs[&t.doc].project.levels[0].roofs[0].dormers[0];
        (d.front_overhang, d.pediment)
    };
    assert_eq!(stored(&t), (Some(200.0), None));
    t.run(
        "dormer.update",
        json!({"dormer_id": d, "kind": "pediment", "pediment": "segmental"}),
    );
    assert_eq!(
        stored(&t),
        (None, Some(plancraft_model::PedimentShape::Segmental))
    );
    t.run("history.undo", json!({}));
    assert_eq!(stored(&t), (Some(200.0), None));
    // Bombée : la flèche suit la forme ; trop haute pour une nouvelle largeur, elle est refusée.
    let rise = |t: &T| t.ws.docs[&t.doc].project.levels[0].roofs[0].dormers[0].rise;
    t.run(
        "dormer.update",
        json!({"dormer_id": d, "kind": "arched", "rise_mm": 600}),
    );
    assert_eq!((rise(&t), stored(&t)), (Some(600.0), (None, None)));
    let e = t
        .exec("dormer.update", json!({"dormer_id": d, "width_mm": 1000}))
        .unwrap_err();
    assert_eq!(code(e), "invalid_input");
    t.run("dormer.update", json!({"dormer_id": d, "kind": "gable"}));
    assert_eq!(rise(&t), None);
}

/// S15.13 : terrasse creusée : réglages enregistrés, refusés pour une autre pose, effacés avec elle ;
/// trop profonde ou baie trop haute refusée.
#[test]
fn s15_13_terrasse() {
    let mut t = T::new();
    t.house();
    let id = t.generate(json!({}))["roof_id"].clone();
    let with = |extra: Value| {
        let mut v = json!({"roof_id": id, "plane_id": 0, "kind": "gable", "position": [5000, 800], "width_mm": 2000, "height_mm": 1000, "placement": "recessed"});
        for (k, x) in extra.as_object().unwrap() {
            v[k] = x.clone();
        }
        v
    };
    let door = |w: f64, h: f64| json!({"kind": "door", "width_mm": w, "height_mm": h});
    for (extra, want) in [
        (json!({"depth_mm": 6000}), "dormer_out_of_plane"),
        (json!({"bay": door(1600.0, 4500.0)}), "dormer_out_of_plane"),
        (json!({"bay": door(2100.0, 2100.0)}), "bay_out_of_dormer"),
        (json!({"depth_mm": 0}), "invalid_input"),
        (json!({"floor_mm": -1}), "invalid_input"),
        (
            json!({"placement": "roof", "depth_mm": 1500}),
            "invalid_input",
        ),
        (
            json!({"placement": "hanging", "guard_height_mm": 1000}),
            "invalid_input",
        ),
    ] {
        let e = t.exec("dormer.create", with(extra.clone())).unwrap_err();
        assert_eq!(code(e), want, "{extra}");
    }
    let d = t.run(
        "dormer.create",
        with(json!({"floor_mm": 150, "guard_height_mm": 1000, "bay": door(1600.0, 2100.0)})),
    )["dormer_id"]
        .clone();
    let stored = |t: &T| {
        t.ws.docs[&t.doc].project.levels[0].roofs[0].dormers[0]
            .recess
            .clone()
    };
    let first = stored(&t).unwrap();
    assert_eq!((first.depth, first.floor), (1500.0, 150.0));
    assert_eq!(first.bay.as_ref().unwrap().width, 1600.0);
    // Une vraie ouverture du mur n'est pas créée.
    let walls = &t.ws.docs[&t.doc].project.levels[0].walls;
    assert!(walls.iter().all(|w| w.openings.is_empty()));
    t.run("dormer.update", json!({"dormer_id": d, "depth_mm": 1800}));
    let deeper = stored(&t).unwrap();
    assert_eq!((deeper.depth, deeper.bay), (1800.0, first.bay.clone()));
    t.run(
        "dormer.update",
        json!({"dormer_id": d, "placement": "roof"}),
    );
    assert_eq!(stored(&t), None);
    t.run("history.undo", json!({}));
    t.run("history.undo", json!({}));
    assert_eq!(stored(&t), Some(first));
}

/// REQ-06 : fenêtre de toit 780 × 980 sur le pan nord ; hors du pan refusée ; retrait.
#[test]
fn req06_fenetre_de_toit() {
    let mut t = T::new();
    t.house();
    let id = t.generate(json!({}))["roof_id"].clone();
    let w = t.run(
        "roof_window.place",
        json!({"roof_id": id, "plane_id": 2, "position": [5000, 6000], "width_mm": 780, "height_mm": 980}),
    )["window_id"]
        .clone();
    let c = t.computed();
    let fp = c["windows"][0]["footprint"].as_array().unwrap();
    let xs: Vec<f64> = fp.iter().map(|q| f(&q[0])).collect();
    let width = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max)
        - xs.iter().copied().fold(f64::INFINITY, f64::min);
    assert!(close(width, 780.0, 1e-6));
    let e = t
        .exec(
            "roof_window.place",
            json!({"roof_id": id, "plane_id": 2, "position": [5000, 4100], "width_mm": 780, "height_mm": 980}),
        )
        .unwrap_err();
    assert_eq!(code(e), "opening_out_of_plane");
    t.run("roof_window.delete", json!({"window_id": w}));
    assert_eq!(t.computed()["windows"], json!([]));
    let e = t
        .exec("roof_window.delete", json!({"window_id": w}))
        .unwrap_err();
    assert_eq!(code(e), "opening_not_found");
}

/// REQ-08 : pente de 80° (ou 0°) refusée avec `invalid_slope`.
#[test]
fn req08_pente_invalide() {
    let mut t = T::new();
    t.house();
    let id = t.generate(json!({}))["roof_id"].clone();
    for s in [80.0, 0.0, -5.0] {
        let e = t
            .exec(
                "roof.plane.update",
                json!({"roof_id": id, "plane_id": 0, "slope_deg": s}),
            )
            .unwrap_err();
        assert_eq!(code(e), "invalid_slope", "{s}");
    }
    t.run(
        "roof.plane.update",
        json!({"roof_id": id, "plane_id": 0, "slope_deg": 75}),
    );
}

/// Une lucarne écartée par un changement de pente est signalée.
#[test]
fn lucarne_ecartee_signalee() {
    let mut t = T::new();
    t.house();
    let id = t.generate(json!({}))["roof_id"].clone();
    t.run(
        "dormer.create",
        json!({"roof_id": id, "plane_id": 0, "kind": "shed", "position": [5000, 300], "width_mm": 1000, "height_mm": 1500}),
    );
    let out = t.run(
        "roof.plane.update",
        json!({"roof_id": id, "plane_id": 0, "slope_deg": 20}),
    );
    assert_eq!(out["warnings"], json!(["dormer_out_of_plane"]));
    assert_eq!(t.computed()["dormers"], json!([]));
}
