//! Tests de la story S04.4 : plafonds rampants (tableau « Vérification »).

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
    fn run_raw(&mut self, name: &str, input: Value) -> Value {
        let out = self.reg.execute(name, input, &mut self.ws);
        out.unwrap_or_else(|e| panic!("{name} : {e:?}")).output
    }
    fn run(&mut self, name: &str, input: Value) -> Value {
        self.exec(name, input)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
    }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn bbox(rings: &Value) -> [f64; 4] {
    let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for ring in rings.as_array().unwrap() {
        for q in ring.as_array().unwrap() {
            let (x, y) = (q[0].as_f64().unwrap(), q[1].as_f64().unwrap());
            b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
        }
    }
    b
}

impl T {
    /// Combles 5000 × 4000 (intérieur), murs de 200 ; renvoie la pièce.
    fn attic(&mut self) -> Value {
        let l0 = self.l0.clone();
        self.run(
            "wall.create",
            json!({"level_id": l0, "points": [[-100, -100], [5100, -100], [5100, 4100], [-100, 4100]], "closed": true, "thickness": 200}),
        );
        self.run("room.list", json!({}))["rooms"][0]["room_id"].clone()
    }
    fn h(&mut self, room: &Value, x: f64, y: f64) -> f64 {
        self.run(
            "ceiling.height_at",
            json!({"room_id": room, "point": [x, y]}),
        )["height"]
            .as_f64()
            .unwrap()
    }
    /// Rampant REQ-02 : bas 1000 le long de y = 0, haut 2600 à 4000.
    fn ramp(&mut self, room: &Value) -> Value {
        self.run(
            "ceiling.set",
            json!({"room_id": room, "planes": [{"low_line": [[0, 0], [5000, 0]], "low_height": 1000, "high_height": 2600, "high_line_offset": 4000}]}),
        )
    }
}

#[test]
fn req01_plafond_plat_du_niveau() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    t.run(
        "level.update",
        json!({"level_id": l0, "storey_height": 2500}),
    );
    let room = t.attic();
    for (x, y) in [(10.0, 10.0), (2500.0, 2000.0), (4990.0, 3990.0)] {
        assert_eq!(t.h(&room, x, y), 2500.0);
    }
}

#[test]
fn req02_req06_rampant_par_deux_hauteurs() {
    let mut t = T::new();
    let room = t.attic();
    let out = t.ramp(&room);
    assert!(close(out["min_height"].as_f64().unwrap(), 1000.0));
    assert!(close(out["max_height"].as_f64().unwrap(), 2600.0));
    assert!(close(t.h(&room, 2500.0, 2000.0), 1800.0));
    assert!(close(t.h(&room, 100.0, 0.0), 1000.0));
    // Hors de la pièce (REQ-06).
    let e = t
        .exec(
            "ceiling.height_at",
            json!({"room_id": room, "point": [6000, 2000]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "point_outside_room");
    // Annuler remet le plafond plat.
    t.run("history.undo", json!({}));
    assert_eq!(t.h(&room, 2500.0, 2000.0), 2700.0);
    t.run("history.redo", json!({}));
    assert!(close(t.h(&room, 2500.0, 2000.0), 1800.0));
}

#[test]
fn req03_rampant_par_pente() {
    let mut t = T::new();
    let room = t.attic();
    t.run(
        "ceiling.set",
        json!({"room_id": room, "planes": [{"low_line": [[0, 0], [5000, 0]], "low_height": 1000, "slope_deg": 45}]}),
    );
    assert!(close(t.h(&room, 1000.0, 500.0), 1500.0));
}

#[test]
fn req04_deux_pans_symetriques() {
    let mut t = T::new();
    let room = t.attic();
    // Bas 1000 sur les longs côtés, pente 45° : faîtage au milieu (y = 2000), 3000.
    let out = t.run(
        "ceiling.set",
        json!({"room_id": room, "planes": [
            {"low_line": [[0, 0], [5000, 0]], "low_height": 1000, "slope_deg": 45},
            {"low_line": [[5000, 4000], [0, 4000]], "low_height": 1000, "slope_deg": 45}
        ]}),
    );
    assert!(close(out["max_height"].as_f64().unwrap(), 3000.0));
    assert!(close(t.h(&room, 2500.0, 2000.0), 3000.0));
    assert!(close(t.h(&room, 2500.0, 500.0), 1500.0));
    assert!(close(t.h(&room, 2500.0, 3500.0), 1500.0));
    assert!(close(
        t.h(&room, 2500.0, 1000.0),
        t.h(&room, 2500.0, 3000.0)
    ));
}

#[test]
fn req05_partie_plate() {
    let mut t = T::new();
    let room = t.attic();
    let out = t.run(
        "ceiling.set",
        json!({"room_id": room, "max_height": 2300, "planes": [{"low_line": [[0, 0], [5000, 0]], "low_height": 1000, "high_height": 2600, "high_line_offset": 4000}]}),
    );
    assert_eq!(out["max_height"], json!(2300.0));
    for y in [0.0, 1000.0, 2000.0, 3000.0, 3250.0, 3999.0] {
        assert!(t.h(&room, 2500.0, y) <= 2300.0);
    }
    assert_eq!(t.h(&room, 2500.0, 3999.0), 2300.0);
}

#[test]
fn req07_req09_zone_sous_le_seuil() {
    let mut t = T::new();
    let room = t.attic();
    t.ramp(&room);
    let out = t.run("ceiling.below", json!({"room_id": room}));
    // Seuil du référentiel (règle française, vérifiée sur R156-1 en S18.2).
    assert_eq!(out["threshold"], json!(1800.0));
    assert_eq!(out["rule_id"], json!("fr.surface.habitable"));
    assert_eq!(out["warnings"], json!([]));
    let b = bbox(&out["polygon"]);
    for (got, want) in b.iter().zip([0.0, 0.0, 5000.0, 2000.0]) {
        assert!((got - want).abs() < 1e-6, "{b:?}");
    }
    assert!((out["area"].as_f64().unwrap() - 10_000_000.0).abs() < 1.0);
    // Même polygone pour un appelant qui donne le seuil (S05.2, S05.6).
    let same = t.run("ceiling.below", json!({"room_id": room, "threshold": 1800}));
    assert_eq!(same["polygon"], out["polygon"]);
    // Plafond plat de 2700 : rien sous 1800, toute la pièce sous 3000.
    t.run("ceiling.set", json!({"room_id": room, "planes": []}));
    assert_eq!(
        t.run("ceiling.below", json!({"room_id": room}))["polygon"],
        json!([])
    );
    let all = t.run("ceiling.below", json!({"room_id": room, "threshold": 3000}));
    assert!((all["area"].as_f64().unwrap() - 20_000_000.0).abs() < 1.0);
}

#[test]
fn req07_deux_pans_zone_sur_les_deux_bords() {
    let mut t = T::new();
    let room = t.attic();
    t.run(
        "ceiling.set",
        json!({"room_id": room, "planes": [
            {"low_line": [[0, 0], [5000, 0]], "low_height": 1000, "slope_deg": 45},
            {"low_line": [[5000, 4000], [0, 4000]], "low_height": 1000, "slope_deg": 45}
        ]}),
    );
    let out = t.run("ceiling.below", json!({"room_id": room, "threshold": 1800}));
    // Deux bandes de 800 de large le long des longs côtés.
    assert!((out["area"].as_f64().unwrap() - 2.0 * 5000.0 * 800.0).abs() < 1.0);
}

#[test]
fn req10_valeurs_refusees() {
    let mut t = T::new();
    let room = t.attic();
    let line = json!([[0, 0], [5000, 0]]);
    for (plane, field) in [
        (
            json!({"low_line": line, "low_height": 1000, "slope_deg": 95}),
            "/planes/0/slope_deg",
        ),
        (
            json!({"low_line": line, "low_height": 1000, "slope_deg": -5}),
            "/planes/0/slope_deg",
        ),
        (
            json!({"low_line": line, "low_height": -10, "slope_deg": 30}),
            "/planes/0/low_height",
        ),
        (
            json!({"low_line": line, "low_height": 1000, "high_height": -1, "high_line_offset": 100}),
            "/planes/0/high_height",
        ),
        (
            json!({"low_line": line, "low_height": 1000}),
            "/planes/0/slope_deg",
        ),
        (
            json!({"low_line": [[0, 0], [0, 0]], "low_height": 1000, "slope_deg": 30}),
            "/planes/0/low_line",
        ),
    ] {
        let e = t
            .exec("ceiling.set", json!({"room_id": room, "planes": [plane]}))
            .unwrap_err();
        assert_eq!(
            (e.code.as_str(), e.path.as_str()),
            ("invalid_input", field),
            "{plane}"
        );
    }
    let e = t
        .exec(
            "ceiling.set",
            json!({"room_id": room, "planes": [], "max_height": -1}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    let e = t
        .exec(
            "ceiling.set",
            json!({"room_id": t.l0.clone(), "planes": []}),
        )
        .unwrap_err();
    assert_eq!(e.code, "room_not_found");
}

#[test]
fn plafond_garde_quand_les_murs_bougent() {
    let mut t = T::new();
    let room = t.attic();
    t.ramp(&room);
    let l0 = t.l0.clone();
    t.run(
        "partition.create",
        json!({"level_id": l0, "points": [[4000, 0], [4000, 4000]]}),
    );
    // La grande partie garde son identifiant et son plafond.
    assert!(close(t.h(&room, 2000.0, 2000.0), 1800.0));
}

/// `(haut de l'ouverture, plafond, objet)` de `ceiling.check`.
fn cuts(t: &mut T) -> Vec<(f64, f64, String)> {
    let out = t.run("ceiling.check", json!({}));
    let one = |i: &Value| {
        let n = |k: &str| i[k].as_f64().unwrap();
        let id = i["object_ids"][0].as_str().unwrap().to_owned();
        (n("value"), n("limit"), id)
    };
    let issues = out["issues"].as_array().unwrap().iter();
    issues
        .filter(|i| i["kind"] == "opening_cut")
        .map(one)
        .collect()
}

/// Pièce de 10 × 8 m aux murs de 1,20 m, sous un toit à deux pentes de 45° : murs, toit, pièce.
fn under_roof(t: &mut T) -> (Value, String, String) {
    let l0 = t.l0.clone();
    let pts = json!([[0, 0], [10000, 0], [10000, 8000], [0, 8000]]);
    let walls = t.run(
        "wall.create",
        json!({"level_id": l0, "points": pts, "closed": true, "thickness": 200, "height": 1200}),
    )["wall_ids"]
        .clone();
    let roof = t.run("roof.generate", json!({"level_id": l0, "shape": "gable", "pitch_deg": 45, "ridge_direction_deg": 0, "thickness": 200}))["roof_id"].as_str().unwrap().to_owned();
    let room = t.ws.docs[&t.doc].project.levels[0].rooms[0].id.to_string();
    (walls, roof, room)
}

/// Plafond suivant la sous-face du toit, avec ou sans partie plate.
fn follow(t: &mut T, room: &str, max: Option<f64>) {
    let l = &t.ws.docs[&t.doc].project.levels[0];
    let g = plancraft_geom::roof::compute(&t.ws.docs[&t.doc].project, l, &l.roofs[0]).unwrap();
    let planes = g.ceiling_planes(l);
    let mut i = json!({"room_id": room, "planes": planes});
    if let Some(m) = max {
        i["max_height"] = json!(m);
    }
    t.run("ceiling.set", i);
}

/// Une fenêtre plus haute que le plafond est signalée avec la hauteur qui la dégage ; un faux
/// plafond compte comme un plafond ; le plafond ne bouge pas de lui-même.
#[test]
fn fenetre_coupee_par_un_plafond_plat() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    t.run(
        "level.update",
        json!({"level_id": l0, "storey_height": 2600}),
    );
    let pts = json!([[0, 0], [5000, 0], [5000, 4000], [0, 4000]]);
    let walls = t.run(
        "wall.create",
        json!({"level_id": l0, "points": pts, "closed": true, "thickness": 200, "height": 3000}),
    )["wall_ids"]
        .clone();
    let w = t.run("window.place", json!({"wall_id": walls[0], "kind": "double", "offset": 1500, "width": 1200, "height": 1820, "sill": 900}))["opening_id"].as_str().unwrap().to_owned();
    assert_eq!(cuts(&mut t), [(2720.0, 2600.0, w.clone())]);
    let all = t.run("checks.run", json!({}));
    let mut found = all["findings"].as_array().unwrap().iter();
    let f = found.find(|f| f["source"] == "ceiling.check").unwrap();
    assert_eq!(f["message_key"], "checks-ceiling-opening-cut");
    assert_eq!(f["params"]["value"], 2720.0);
    assert_eq!(f["params"]["limit"], 2600.0);

    t.run(
        "level.update",
        json!({"level_id": l0, "storey_height": 2720}),
    );
    assert_eq!(cuts(&mut t), []);
    let room = t.ws.docs[&t.doc].project.levels[0].rooms[0].id.to_string();
    t.run(
        "dropceiling.create",
        json!({"level_id": l0, "room_id": room, "height": 2500}),
    );
    assert_eq!(cuts(&mut t), [(2720.0, 2500.0, w)]);
}

/// Sous un toit, un plafond en pente s'arrête à la lucarne pendante et sa fenêtre est dégagée, tant
/// que la partie plate passe au-dessus d'elle.
#[test]
fn lucarne_sous_un_plafond_en_pente() {
    let mut t = T::new();
    let (walls, roof, room) = under_roof(&mut t);
    follow(&mut t, &room, Some(2500.0));
    let bay = json!({"kind": "window", "width_mm": 900, "height_mm": 1500, "sill_mm": 600});
    let d = json!({"roof_id": roof, "plane_id": 0, "kind": "gable", "position": [5000, 500], "width_mm": 1300, "height_mm": 1000, "placement": "hanging", "bay": bay});
    t.run("dormer.create", d);
    let w = &t.ws.docs[&t.doc].project.levels[0].walls;
    let w = w.iter().find(|w| !w.openings.is_empty()).unwrap();
    assert_eq!(json!(w.id), walls[0]);
    let id = w.openings[0].id.to_string();
    assert_eq!(cuts(&mut t), []);
    follow(&mut t, &room, Some(2000.0));
    assert_eq!(cuts(&mut t), [(2100.0, 2000.0, id)]);
}

/// Une fenêtre de toit à cheval sur la partie plate est signalée, et dégagée par un plafond qui suit
/// le toit jusqu'en haut.
#[test]
fn fenetre_de_toit_et_partie_plate() {
    let mut t = T::new();
    let (_, roof, room) = under_roof(&mut t);
    let i = json!({"roof_id": roof, "plane_id": 0, "position": [5000, 1500], "width_mm": 1140, "height_mm": 1180});
    let id = t.run("roof_window.place", i)["window_id"].clone();
    follow(&mut t, &room, None);
    assert_eq!(cuts(&mut t), []);
    follow(&mut t, &room, Some(2500.0));
    let found = cuts(&mut t);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].0 > 2500.0 && found[0].1 == 2500.0, "{found:?}");
    assert_eq!(json!(found[0].2), id);
    follow(&mut t, &room, Some(found[0].0));
    assert_eq!(cuts(&mut t), []);
}

/// Une fenêtre de toit tout entière au-dessus de la partie plate est signalée aussi, et dégagée à la
/// hauteur donnée ; au-dessus d'un plafond tout plat, elle éclaire les combles.
#[test]
fn fenetre_de_toit_au_dessus_de_la_partie_plate() {
    let mut t = T::new();
    let (_, roof, room) = under_roof(&mut t);
    let i = json!({"roof_id": roof, "plane_id": 0, "position": [5000, 2500], "width_mm": 780, "height_mm": 980});
    let id = t.run("roof_window.place", i)["window_id"].clone();
    follow(&mut t, &room, Some(2200.0));
    let found = cuts(&mut t);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!((found[0].1, json!(found[0].2)), (2200.0, id));
    follow(&mut t, &room, Some(found[0].0));
    assert_eq!(cuts(&mut t), []);
    t.run("ceiling.set", json!({"room_id": room, "planes": []}));
    assert_eq!(cuts(&mut t), []);
}

/// Une lucarne tout entière au-dessus de la partie plate est signalée si elle perce la partie en
/// pente, et dégagée à la hauteur donnée ; au-dessus d'un plafond tout plat, c'est un choix.
#[test]
fn lucarne_au_dessus_de_la_partie_plate() {
    let mut t = T::new();
    let (_, roof, room) = under_roof(&mut t);
    let d = json!({"roof_id": roof, "plane_id": 0, "kind": "gable", "position": [5000, 1100], "width_mm": 1200, "height_mm": 1000});
    let id = t.run("dormer.create", d)["dormer_id"].clone();
    follow(&mut t, &room, Some(2600.0));
    let found = cuts(&mut t);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!((found[0].1, json!(found[0].2)), (2600.0, id));
    follow(&mut t, &room, Some(found[0].0));
    assert_eq!(cuts(&mut t), []);
    t.run("ceiling.set", json!({"room_id": room, "planes": []}));
    assert_eq!(cuts(&mut t), []);
}

/// Le toit rangé dans un niveau à lui compte comme celui du niveau : sa fenêtre est signalée. Avec un
/// étage entre les deux, elle ne donne plus dans la pièce.
#[test]
fn fenetre_d_un_toit_d_un_autre_niveau() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    let pts = json!([[0, 0], [10000, 0], [10000, 8000], [0, 8000]]);
    t.run(
        "wall.create",
        json!({"level_id": l0, "points": pts, "closed": true, "thickness": 200, "height": 2500}),
    );
    let room = t.ws.docs[&t.doc].project.levels[0].rooms[0].id;
    t.run(
        "level.update",
        json!({"level_id": l0, "storey_height": 2510}),
    );
    let top = t.run("level.create", json!({"name": "Toit", "kind": "storey", "elevation": 2510, "storey_height": 2500, "floor_thickness": 4}))["level_id"].clone();
    t.run(
        "wall.create",
        json!({"level_id": top, "points": pts, "closed": true, "thickness": 200, "height": 10}),
    );
    let roof = t.run("roof.generate", json!({"level_id": top, "shape": "gable", "pitch_deg": 30, "ridge_direction_deg": 0, "thickness": 200}))["roof_id"].clone();
    let id = t.run("roof_window.place", json!({"roof_id": roof, "plane_id": 0, "position": [5000, 500], "width_mm": 780, "height_mm": 980}))["window_id"].clone();
    let planes = json!([
        {"low_line": [[0, 100], [10000, 100]], "low_height": 2400, "slope_deg": 30},
        {"low_line": [[10000, 7900], [0, 7900]], "low_height": 2400, "slope_deg": 30},
    ]);
    t.run(
        "ceiling.set",
        json!({"room_id": room, "planes": planes, "max_height": 2700}),
    );
    let found = cuts(&mut t);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(json!(found[0].2), id);
    // Haut de la fenêtre dans le plafond en pente, sous le toit : 2 400 + 824 × tan 30°.
    assert!((found[0].0 - 2876.0).abs() < 1.0, "{found:?}");
    let level = t.ws.docs[&t.doc].project.levels[0].clone();
    let p = &t.ws.docs[&t.doc].project;
    let all = plancraft_geom::roof::level_roofs(p, &p.levels[1]);
    let over = |p: &_| plancraft_geom::ceiling_roof::over(p, &level, &all).len();
    assert_eq!(over(p), 1);
    let mut p = p.clone();
    p.levels[1].elevation -= 900.0;
    assert_eq!(over(&p), 0, "étage habité entre la pièce et le toit");
}

/// Un plafond plat qui sort du toit est signalé avec la hauteur du toit à cet endroit ; un plafond qui
/// suit le toit ne l'est pas, partie plate et lucarne comprises.
#[test]
fn plafond_au_dessus_du_toit() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    let (_, roof, room) = under_roof(&mut t);
    t.run(
        "level.update",
        json!({"level_id": l0, "storey_height": 2600}),
    );
    let out = t.run("ceiling.check", json!({}))["issues"].clone();
    assert_eq!(out.as_array().unwrap().len(), 1, "{out}");
    let i = &out[0];
    assert_eq!(i["kind"], "above_roof");
    assert_eq!(
        (&i["object_ids"], &i["room_id"]),
        (&json!([roof]), &json!(room))
    );
    // Le toit est au plus bas au nu intérieur des murs qui portent l'égout.
    let under = {
        let p = &t.ws.docs[&t.doc].project;
        let g = plancraft_geom::roof::level_roofs(p, &p.levels[0]).remove(0);
        let ring = &p.levels[0].rooms[0].polygon[0];
        let z = ring.iter().map(|q| g.underside_at(*q).unwrap());
        z.fold(f64::INFINITY, f64::min)
    };
    assert_eq!(i["value"], 2600.0);
    assert!(
        (i["limit"].as_f64().unwrap() - under).abs() <= 1.0,
        "{under} {i}"
    );
    let all = t.run("checks.run", json!({}));
    let mut found = all["findings"].as_array().unwrap().iter();
    assert!(found.any(|f| f["message_key"] == "checks-ceiling-above-roof"));

    follow(&mut t, &room, Some(2500.0));
    let d = json!({"roof_id": roof, "plane_id": 0, "kind": "shed", "position": [5000, 1500], "width_mm": 1300, "height_mm": 1000});
    t.run("dormer.create", d);
    assert_eq!(cuts(&mut t), []);
}

/// Les deux projets d'exemple n'ont ni ouverture coupée par un plafond, ni plafond au-dessus d'un toit.
#[test]
fn exemples_sans_fenetre_coupee() {
    let mut t = T::new();
    for sample in ["townhouse", "single_storey"] {
        let out = t.run_raw("sample.open", json!({"sample": sample}));
        t.doc = out["doc"].as_str().unwrap().to_owned();
        let issues = t.run("ceiling.check", json!({}))["issues"].clone();
        assert_eq!(issues, json!([]), "{sample}");
    }
}
