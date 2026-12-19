//! Tests de la story S15.4 : toiture simple générée (tableau « Vérification »).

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

/// REQ-01, REQ-03 : rectangle 10 × 8 m, toiture qui le couvre, faîtage parallèle au côté de
/// 10 m ; annulation et rétablissement.
#[test]
fn req01_req03_generation_et_annulation() {
    let mut t = T::new();
    t.house();
    let out = t.generate(json!({}));
    assert_eq!(out["warnings"], json!([]));
    let roofs = t.listed();
    assert_eq!(roofs.as_array().unwrap().len(), 1);
    let c = &roofs[0]["computed"];
    assert_eq!(extent(&c["pans"], 0), (0.0, 10_000.0));
    assert_eq!(extent(&c["pans"], 1), (0.0, 8_000.0));
    let ridge = &c["ridge"];
    assert!(close(f(&ridge[0][1]), 4000.0, 1e-6) && close(f(&ridge[1][1]), 4000.0, 1e-6));
    assert!(close(
        (f(&ridge[1][0]) - f(&ridge[0][0])).abs(),
        10_000.0,
        1e-6
    ));
    t.run("history.undo", json!({}));
    assert_eq!(t.listed(), json!([]));
    t.run("history.redo", json!({}));
    assert_eq!(t.listed()[0]["roof_id"], out["roof_id"]);
}

/// REQ-02 : quatre pans.
#[test]
fn req02_quatre_pans() {
    let mut t = T::new();
    t.house();
    t.generate(json!({"shape": "hip"}));
    let c = &t.listed()[0]["computed"];
    assert_eq!(c["pans"].as_array().unwrap().len(), 4);
    assert_eq!(c["gables"], json!([]));
}

/// REQ-04 : 35° sur 8 m sans débord, faîtage 2,80 m au-dessus de l'égout ; la pente en
/// pourcentage donne la même toiture.
#[test]
fn req04_pente() {
    let mut t = T::new();
    t.house();
    t.generate(json!({}));
    let c = &t.listed()[0]["computed"];
    let eave_top = f(&c["eave_z"]) + f(&c["vertical_thickness"]);
    let rise = f(&c["ridge"][0][2]) - eave_top;
    assert!(
        close(rise, 4000.0 * 35f64.to_radians().tan(), 1e-6),
        "{rise}"
    );
    assert!(close(rise, 2800.0, 1.0));
    let mut t2 = T::new();
    t2.house();
    let pct = 35f64.to_radians().tan() * 100.0;
    t2.generate(json!({"pitch_deg": null, "pitch_pct": pct}));
    let r = &t2.listed()[0];
    assert!(close(f(&r["roof"]["pitch_deg"]), 35.0, 1e-9));
    // Les deux formes à la fois : refusé.
    let e = t2
        .exec(
            "roof.generate",
            json!({"level_id": t2.l0, "shape": "gable", "pitch_deg": 30, "pitch_pct": 50}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

/// REQ-05 : débord d'égout 400 (et de rive 300).
#[test]
fn req05_debords() {
    let mut t = T::new();
    t.house();
    t.generate(json!({"eave_overhang": 400, "verge_overhang": 300}));
    let c = &t.listed()[0]["computed"];
    assert_eq!(extent(&c["pans"], 1), (-400.0, 8_400.0));
    assert_eq!(extent(&c["pans"], 0), (-300.0, 10_300.0));
}

/// REQ-06 : complexe de 250 mm (épaisseur perpendiculaire au pan).
#[test]
fn req06_epaisseur() {
    let mut t = T::new();
    t.house();
    t.generate(json!({"thickness": 250}));
    let c = &t.listed()[0]["computed"];
    assert!(close(
        f(&c["vertical_thickness"]) * 35f64.to_radians().cos(),
        250.0,
        1e-9
    ));
    let id = t.listed()[0]["roof_id"].clone();
    t.run("roof.update", json!({"roof_id": id, "thickness": 300}));
    assert_eq!(t.listed()[0]["roof"]["thickness"], json!(300.0));
    t.run("history.undo", json!({}));
    assert_eq!(t.listed()[0]["roof"]["thickness"], json!(250.0));
}

/// REQ-07 : les murs pignons montent au rampant, sans que les murs changent ; supprimer la
/// toiture les rend à leur hauteur.
#[test]
fn req07_pignons_reversibles() {
    let mut t = T::new();
    let walls = t.house();
    let before = t.ws.docs[&t.doc].project.levels[0].walls.clone();
    let id = t.generate(json!({}))["roof_id"].clone();
    let c = &t.listed()[0]["computed"];
    let mut gables: Vec<String> = c["gables"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["wall_id"].as_str().unwrap().to_owned())
        .collect();
    gables.sort();
    let mut expected = vec![walls[1].clone(), walls[3].clone()];
    expected.sort();
    assert_eq!(gables, expected, "murs est et ouest");
    for g in c["gables"].as_array().unwrap() {
        assert!(close(f(&g["base"]), 2500.0, 1e-9));
        assert!(close(
            f(&g["top"]),
            2500.0 + 4000.0 * 35f64.to_radians().tan(),
            1e-6
        ));
    }
    assert_eq!(
        t.ws.docs[&t.doc].project.levels[0].walls, before,
        "murs inchangés"
    );
    t.run("roof.delete", json!({"roof_id": id}));
    assert_eq!(t.listed(), json!([]));
    t.run("history.undo", json!({}));
    assert_eq!(t.listed()[0]["roof_id"], id);
}

/// REQ-08 : maison en L, toiture rectangulaire signalée `roof_simplified`.
#[test]
fn req08_maison_en_l() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    t.run(
        "wall.create",
        json!({"level_id": l0, "points": [[100, 100], [9900, 100], [9900, 4900], [5100, 4900], [5100, 7900], [100, 7900]], "closed": true, "thickness": 200}),
    );
    let out = t.generate(json!({}));
    assert_eq!(out["warnings"], json!(["roof_simplified"]));
    let c = &t.listed()[0]["computed"];
    assert_eq!(c["warnings"], json!(["roof_simplified"]));
    assert_eq!(c["rectangle"].as_array().unwrap().len(), 4);
    assert_eq!(extent(&c["pans"], 0), (0.0, 10_000.0));
}

/// Erreurs : niveau inconnu, aucun mur extérieur, toiture inconnue, pente hors plage.
#[test]
fn erreurs() {
    let mut t = T::new();
    let e = t
        .exec("roof.generate", json!({"level_id": t.l0, "shape": "hip"}))
        .unwrap_err();
    assert_eq!(e.code, "no_exterior_walls");
    let e = t
        .exec(
            "roof.generate",
            json!({"level_id": "00000000-0000-0000-0000-000000000001", "shape": "hip"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "level_not_found");
    let e = t
        .exec(
            "roof.delete",
            json!({"roof_id": "00000000-0000-0000-0000-000000000002"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "roof_not_found");
    t.house();
    let e = t
        .exec(
            "roof.generate",
            json!({"level_id": t.l0, "shape": "gable", "pitch_deg": 85}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

/// REQ-10 : combles, plafond rampant dérivé de la sous-face et posé par `ceiling.set`.
#[test]
fn req10_plafond_rampant_derive() {
    let mut t = T::new();
    t.house();
    t.generate(json!({"base_height": 1000}));
    let planes = t.listed()[0]["computed"]["ceiling_planes"].clone();
    assert_eq!(planes.as_array().unwrap().len(), 2);
    let room = t.run("room.list", json!({}))["rooms"][0]["room_id"].clone();
    t.run("ceiling.set", json!({"room_id": room, "planes": planes}));
    let tan = 35f64.to_radians().tan();
    // Le long des murs sud (face intérieure à 200 de la face extérieure) et au faîtage.
    let h = |t: &mut T, x: f64, y: f64| {
        f(&t.run(
            "ceiling.height_at",
            json!({"room_id": room, "point": [x, y]}),
        )["height"])
    };
    assert!(close(h(&mut t, 5000.0, 200.0), 1000.0 + 200.0 * tan, 1e-6));
    assert!(close(
        h(&mut t, 5000.0, 4000.0),
        1000.0 + 4000.0 * tan,
        1e-6
    ));
    assert!(close(
        h(&mut t, 3000.0, 7000.0),
        1000.0 + 1000.0 * tan,
        1e-6
    ));
}

/// REQ-11 : mur est allongé de 1 m, toiture régénérée avec ses paramètres.
#[test]
fn req11_suit_les_murs() {
    let mut t = T::new();
    let w = t.house();
    t.generate(json!({"eave_overhang": 400}));
    let before = t.listed()[0]["roof"].clone();
    // Mur est déplacé de 1 m vers l'est ; murs sud et nord prolongés.
    t.run(
        "wall.update",
        json!({"wall_id": w[1], "start": [10_900, 100], "end": [10_900, 7900]}),
    );
    t.run(
        "wall.update",
        json!({"wall_id": w[0], "end": [10_900, 100]}),
    );
    t.run(
        "wall.update",
        json!({"wall_id": w[2], "start": [10_900, 7900]}),
    );
    let r = &t.listed()[0];
    assert_eq!(r["roof"], before, "paramètres gardés");
    let c = &r["computed"];
    assert_eq!(extent(&c["pans"], 0), (0.0, 11_000.0), "11 m");
    assert_eq!(extent(&c["pans"], 1), (-400.0, 8_400.0));
    // Tous les murs supprimés : la toiture reste, sans calcul.
    for id in &w {
        t.run("wall.delete", json!({"wall_id": id}));
    }
    let r = &t.listed()[0];
    assert_eq!(r["error"], json!("no_exterior_walls"));
    assert!(r.get("computed").is_none());
}
