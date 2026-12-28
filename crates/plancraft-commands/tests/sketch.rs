//! Tests de la story S13.6 : esquisse par blocs de pièces convertis en murs (tableau
//! « Vérification »). Les commandes s'appellent `sketch.*` : `block.*` est la bibliothèque de
//! l'utilisateur (S14.5).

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
    fn block(&mut self, name: &str, usage: &str, x: f64, y: f64, w: f64, h: f64) -> String {
        let l0 = self.l0.clone();
        self.run(
            "sketch.create",
            json!({"level_id": l0, "name": name, "usage": usage, "snap": 0,
                   "points": [[x, y], [x + w, y], [x + w, y + h], [x, y + h]]}),
        )["block_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }
    fn blocks(&mut self) -> Vec<Value> {
        self.run("sketch.list", json!({}))["blocks"]
            .as_array()
            .unwrap()
            .clone()
    }
    fn walls(&self) -> usize {
        self.ws.docs[&self.doc].project.levels[0].walls.len()
    }
    fn rooms(&mut self) -> Vec<Value> {
        self.run("room.list", json!({}))["rooms"]
            .as_array()
            .unwrap()
            .clone()
    }
    fn walltype(&mut self, material: &str, thickness: f64) -> String {
        self.run(
            "walltype.create",
            json!({"name": format!("{material} {thickness}"), "layers": [
                {"material_id": material, "thickness": thickness, "function": "structure",
                 "load_bearing": false}
            ]}),
        )["walltype_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }
    /// Séjour 5 × 4 m, chambre 3 × 4 m à sa droite, salle d'eau 3 × 2,5 m au-dessus du séjour.
    fn house(&mut self) -> [String; 3] {
        [
            self.block("Séjour", "living", 0.0, 0.0, 5000.0, 4000.0),
            self.block("Chambre", "bedroom", 5000.0, 0.0, 3000.0, 4000.0),
            self.block("Salle d'eau", "bathroom", 0.0, 4000.0, 3000.0, 2500.0),
        ]
    }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1.0
}

fn bbox(poly: &Value) -> [f64; 4] {
    let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for p in poly.as_array().unwrap() {
        let (x, y) = (p[0].as_f64().unwrap(), p[1].as_f64().unwrap());
        b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
    }
    b
}

fn room<'a>(rooms: &'a [Value], name: &str) -> &'a Value {
    rooms
        .iter()
        .find(|r| r["name"] == json!(name))
        .unwrap_or_else(|| panic!("pièce {name} absente : {rooms:?}"))
}

#[test]
fn req01_bloc_nomme() {
    let mut t = T::new();
    let id = t.block("Séjour", "living", 0.0, 0.0, 5000.0, 4000.0);
    let blocks = t.blocks();
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0]["block_id"], json!(id));
    assert_eq!(blocks[0]["name"], json!("Séjour"));
    assert_eq!(blocks[0]["usage"], json!("living"));
    assert!(close(blocks[0]["area_mm2"].as_f64().unwrap(), 20_000_000.0));
    // Annulation : le bloc disparaît.
    t.run("history.undo", json!({}));
    assert!(t.blocks().is_empty());
    // Contour oblique refusé.
    let l0 = t.l0.clone();
    let e = t
        .exec(
            "sketch.create",
            json!({"level_id": l0, "name": "X", "points": [[0, 0], [100, 50], [0, 100], [-50, 50]]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_polygon");
    // Nom fait d'espaces refusé, à la création comme à la modification.
    let e = t
        .exec(
            "sketch.create",
            json!({"level_id": l0, "name": "   ", "points": [[0, 0], [100, 0], [100, 100], [0, 100]]}),
        )
        .unwrap_err();
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("invalid_input", "/name")
    );
    let id = t.block("Séjour", "living", 0.0, 0.0, 5000.0, 4000.0);
    let e = t
        .exec("sketch.update", json!({"block_id": id, "name": " "}))
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    assert_eq!(t.blocks()[0]["name"], json!("Séjour"));
}

#[test]
fn req02_surface_au_redimensionnement() {
    let mut t = T::new();
    let id = t.block("Séjour", "living", 0.0, 0.0, 5000.0, 4000.0);
    let out = t.run(
        "sketch.update",
        json!({"block_id": id, "points": [[0, 0], [5000, 0], [5000, 5000], [0, 5000]]}),
    );
    assert!(close(out["area_mm2"].as_f64().unwrap(), 25_000_000.0));
    assert!(close(
        t.run("sketch.list", json!({}))["total_mm2"]
            .as_f64()
            .unwrap(),
        25_000_000.0
    ));
    t.run(
        "sketch.update",
        json!({"block_id": id, "name": "Salon", "usage": null}),
    );
    let b = &t.blocks()[0];
    assert_eq!(b["name"], json!("Salon"));
    assert!(b.get("usage").is_none());
    t.run("sketch.delete", json!({"block_id": id}));
    assert!(t.blocks().is_empty());
    t.run("history.undo", json!({}));
    assert_eq!(t.blocks().len(), 1);
}

#[test]
fn req03_accrochage_a_50_mm() {
    let mut t = T::new();
    t.block("Séjour", "living", 0.0, 0.0, 5000.0, 4000.0);
    let l0 = t.l0.clone();
    // Chambre approchée à 50 mm du séjour, décalée de 30 mm en hauteur.
    let out = t.run(
        "sketch.create",
        json!({"level_id": l0, "name": "Chambre",
               "points": [[5050, 30], [8050, 30], [8050, 4030], [5050, 4030]]}),
    );
    assert_eq!(
        bbox(&out["points"]),
        [5000.0, 0.0, 8000.0, 4000.0],
        "côtés posés sur ceux du séjour"
    );
    // Sans accrochage, le bloc reste où il est posé.
    let out = t.run(
        "sketch.create",
        json!({"level_id": l0, "name": "Cellier", "snap": 0,
               "points": [[0, 4050], [2000, 4050], [2000, 6050], [0, 6050]]}),
    );
    assert_eq!(bbox(&out["points"]), [0.0, 4050.0, 2000.0, 6050.0]);
}

#[test]
fn req04_conversion_murs_cloisons_pieces() {
    let mut t = T::new();
    t.house();
    let l0 = t.l0.clone();
    let out = t.run("sketch.convert", json!({"level_id": l0}));
    let walls = &t.ws.docs[&t.doc].project.levels[0].walls;
    let partitions = walls
        .iter()
        .filter(|w| w.category == plancraft_model::WallCategory::Partition)
        .count();
    assert_eq!(partitions, 2, "2 cloisons");
    assert!(walls.len() > partitions, "murs extérieurs créés");
    assert_eq!(out["walls"].as_array().unwrap().len(), walls.len());
    assert_eq!(out["rooms"].as_array().unwrap().len(), 3);
    let rooms = t.rooms();
    assert_eq!(rooms.len(), 3);
    assert_eq!(room(&rooms, "Séjour")["usage"], json!("living"));
    assert_eq!(room(&rooms, "Chambre")["usage"], json!("bedroom"));
    assert_eq!(room(&rooms, "Salle d'eau")["usage"], json!("bathroom"));
    assert!(
        t.blocks().is_empty(),
        "blocs convertis retirés de l'esquisse"
    );
}

#[test]
fn req05_epaisseurs_et_interieur_conserve() {
    let mut t = T::new();
    t.house();
    let ext = t.walltype("brick", 300.0);
    let cloison = t.walltype("plasterboard", 70.0);
    let l0 = t.l0.clone();
    t.run(
        "sketch.convert",
        json!({"level_id": l0, "exterior_type_id": ext, "partition_type_id": cloison}),
    );
    let level = &t.ws.docs[&t.doc].project.levels[0];
    for w in &level.walls {
        let expected = if w.category == plancraft_model::WallCategory::Partition {
            (&cloison, 70.0)
        } else {
            (&ext, 300.0)
        };
        assert_eq!(
            w.walltype_id.map(|i| i.to_string()).as_ref(),
            Some(expected.0)
        );
        assert!(close(w.thickness, expected.1), "épaisseur {}", w.thickness);
    }
    let rooms = t.rooms();
    for (name, w, h) in [
        ("Séjour", 5000.0, 4000.0),
        ("Chambre", 3000.0, 4000.0),
        ("Salle d'eau", 3000.0, 2500.0),
    ] {
        let b = bbox(&room(&rooms, name)["polygon"][0]);
        assert!(
            close(b[2] - b[0], w) && close(b[3] - b[1], h),
            "{name} : {b:?}"
        );
    }
    // Surfaces des pièces = surfaces des blocs.
    let report = t.run("surface.report", json!({}));
    let total = report["totals"]["floor_mm2"].as_f64().unwrap();
    assert!(close(total, 20e6 + 12e6 + 7.5e6), "surfaces : {total}");
}

#[test]
fn req06_chevauchement_refuse() {
    let mut t = T::new();
    let a = t.block("Séjour", "living", 0.0, 0.0, 5000.0, 4000.0);
    let b = t.block("Chambre", "bedroom", 4000.0, 0.0, 3000.0, 4000.0);
    let l0 = t.l0.clone();
    let e = t
        .exec("sketch.convert", json!({"level_id": l0}))
        .unwrap_err();
    assert_eq!(e.code, "blocks_overlap");
    let ids = e.params["block_ids"].as_str().unwrap();
    assert!(ids.contains(&a) && ids.contains(&b), "{ids}");
    assert_eq!(t.walls(), 0, "rien n'est créé");
    assert_eq!(t.blocks().len(), 2);
}

#[test]
fn req07_annulation_rend_les_blocs() {
    let mut t = T::new();
    // Un mur déjà présent ne change pas.
    let l0 = t.l0.clone();
    t.run(
        "wall.create",
        json!({"level_id": l0, "points": [[20000, 0], [25000, 0]]}),
    );
    let before = t.ws.docs[&t.doc].project.levels[0].walls.clone();
    t.house();
    let blocks = t.blocks();
    t.run("sketch.convert", json!({"level_id": l0}));
    assert!(t.walls() > 1);
    t.run("history.undo", json!({}));
    assert_eq!(t.blocks(), blocks, "blocs rendus en une étape");
    let level = &t.ws.docs[&t.doc].project.levels[0];
    assert_eq!(level.walls, before);
    assert!(level.rooms.is_empty());
    // Rétablir : mêmes murs, mêmes pièces.
    t.run("history.redo", json!({}));
    assert_eq!(t.rooms().len(), 3);
    assert!(t.blocks().is_empty());
}

// --- S14.16 : trait à main levée reconnu ---------------------------------------------------------

/// Trait de `len` mm depuis `from`, à `deg` degrés, avec un tremblement.
fn stroke(from: [f64; 2], deg: f64, len: f64) -> Vec<[f64; 2]> {
    let (s, c) = deg.to_radians().sin_cos();
    (0..=60)
        .map(|k| {
            let k = f64::from(k);
            let (t, shake) = (len * k / 60.0, 6.0 * (k * 1.3).sin());
            [from[0] + t * c - shake * s, from[1] + t * s + shake * c]
        })
        .collect()
}

fn ends(out: &Value) -> [[f64; 2]; 2] {
    serde_json::from_value(out["input"]["points"].clone()).unwrap()
}

/// Angle du segment proposé, en degrés.
fn heading(out: &Value) -> f64 {
    let [a, b] = ends(out);
    (b[1] - a[1]).atan2(b[0] - a[0]).to_degrees()
}

impl T {
    fn recognize(&mut self, points: &[[f64; 2]]) -> Value {
        let l0 = self.l0.clone();
        self.run(
            "sketch.recognize",
            json!({"level_id": l0, "points": points}),
        )
    }
    fn wall(&mut self, a: [f64; 2], b: [f64; 2]) {
        let l0 = self.l0.clone();
        self.run("wall.create", json!({"level_id": l0, "points": [a, b]}));
    }
}

#[test]
fn s14_16_req01_trait_tremble_redresse() {
    let mut t = T::new();
    let out = t.recognize(&stroke([300.0, 200.0], 1.5, 2500.0));
    assert_eq!(out["command"], "wall.create");
    assert!((out["length_mm"].as_f64().unwrap() - 2500.0).abs() <= 10.0);
    assert_eq!(out["snapped"], json!({"start": false, "end": false}));
    assert_eq!(heading(&out), 0.0);
}

#[test]
fn s14_16_req02_angle() {
    let mut t = T::new();
    // Magnétisme actif : toujours l'angle prévu le plus proche.
    let check = |t: &mut T, deg: f64, want: f64, tolerance: f64| {
        let out = t.recognize(&stroke([0.0, 0.0], deg, 3000.0));
        let got = heading(&out);
        let gap = (got - want + 540.0).rem_euclid(360.0) - 180.0;
        assert!(gap.abs() < tolerance, "{deg} → {got}");
    };
    for (deg, want) in [
        (87.0, 90.0),
        (80.0, 75.0),
        (37.4, 30.0),
        (37.6, 45.0),
        (-178.0, 180.0),
        (-93.0, -90.0),
    ] {
        check(&mut t, deg, want, 1e-3);
    }
    // Le pas est celui du projet.
    t.run("snap.set", json!({"angle_deg": 20}));
    check(&mut t, 87.0, 80.0, 1e-3);
    // Coupé, ou suspendu pour ce trait : un segment droit, à l'angle tracé.
    let l0 = t.l0.clone();
    let points = stroke([0.0, 0.0], 80.0, 3000.0);
    let out = t.run(
        "sketch.recognize",
        json!({"level_id": l0, "points": points, "snap": 0}),
    );
    assert!((heading(&out) - 80.0).abs() < 0.3);
    t.run("snap.set", json!({"modes": {"angle": false}}));
    for deg in [80.0, 87.0, 37.4, -178.0] {
        check(&mut t, deg, deg, 0.3);
    }
}

/// Un long trait parti d'un coin y reste accroché : l'angle tourne autour de lui.
#[test]
fn s14_16_req03_long_trait_depuis_un_coin() {
    let mut t = T::new();
    t.wall([0.0, 0.0], [0.0, 4000.0]);
    for (deg, len) in [(6.0, 3500.0), (5.0, 5000.0), (-6.0, 9000.0)] {
        let out = t.recognize(&stroke([0.0, 0.0], deg, len));
        assert_eq!(
            out["snapped"],
            json!({"start": true, "end": false}),
            "{deg}"
        );
        assert_eq!(ends(&out)[0], [0.0, 0.0]);
        assert_eq!(heading(&out), 0.0);
        // Tracé dans l'autre sens, c'est l'arrivée qui tient.
        let mut back = stroke([0.0, 0.0], deg, len);
        back.reverse();
        let out = t.recognize(&back);
        assert_eq!(
            out["snapped"],
            json!({"start": false, "end": true}),
            "{deg}"
        );
        assert_eq!(ends(&out)[1], [0.0, 0.0]);
    }
    // Aimant coupé : ni coin ni angle, le segment suit le trait.
    let free = json!({"start": false, "end": false});
    t.run("snap.set", json!({"modes": {"angle": false}}));
    let out = t.recognize(&stroke([60.0, 40.0], 5.0, 5000.0));
    assert_eq!(out["snapped"], free);
    assert!((heading(&out) - 5.0).abs() < 0.3);
    let start = ends(&out)[0];
    assert!((start[0] - 60.0).hypot(start[1] - 40.0) < 30.0, "{start:?}");
    // Aimant en marche, accroche aux extrémités coupée dans le projet : l'angle seul.
    let modes = json!({"modes": {"angle": true, "endpoint": false}});
    t.run("snap.set", modes);
    let out = t.recognize(&stroke([0.0, 0.0], 5.0, 5000.0));
    assert_eq!(out["snapped"], free);
    assert_eq!(heading(&out), 0.0);
}

/// Un mur que le plan ne montre pas n'attire pas le trait.
#[test]
fn s14_16_mur_masque_sans_accroche() {
    let mut t = T::new();
    t.wall([0.0, 0.0], [0.0, 4000.0]);
    let near = stroke([80.0, 60.0], 0.0, 2500.0);
    assert_eq!(t.recognize(&near)["snapped"]["start"], true);
    let layers = t.run("layer.list", json!({}));
    let walls = layers["layers"].as_array().unwrap().iter();
    let layer = walls
        .filter(|l| l["default_for"] == "wall")
        .map(|l| l["layer_id"].clone())
        .next()
        .unwrap();
    for shown in [false, true] {
        let visibility = json!({"layer_id": layer, "visibility": {"plan": shown}});
        t.run("layer.update", visibility);
        assert_eq!(t.recognize(&near)["snapped"]["start"], shown);
    }
}

#[test]
fn s14_16_req03_accroche_aux_extremites() {
    let mut t = T::new();
    t.wall([0.0, 0.0], [0.0, 4000.0]);
    let out = t.recognize(&stroke([80.0, 60.0], 2.0, 2500.0));
    assert_eq!(out["snapped"], json!({"start": true, "end": false}));
    let [a, b] = ends(&out);
    assert_eq!(a, [0.0, 0.0]);
    // Accroche après l'angle : le mur reste d'aplomb et sa longueur ronde.
    assert_eq!(b, [out["length_mm"].as_f64().unwrap(), 0.0]);
    // Tracé vers le mur : c'est l'arrivée qui rejoint le coin.
    let out = t.recognize(&stroke([2600.0, 4050.0], 181.0, 2520.0));
    assert_eq!(out["snapped"], json!({"start": false, "end": true}));
    assert_eq!(ends(&out)[1], [0.0, 4000.0]);
    // Les deux bouts : la distance exacte entre les deux murs.
    t.wall([3003.0, 0.0], [3003.0, 4000.0]);
    let out = t.recognize(&stroke([70.0, 40.0], 0.0, 2900.0));
    assert_eq!(out["snapped"], json!({"start": true, "end": true}));
    assert_eq!(ends(&out), [[0.0, 0.0], [3003.0, 0.0]]);
    assert_eq!(out["length_mm"], 3003.0);
    // À plus de 150 mm, ou accroche réduite : rien.
    let out = t.recognize(&stroke([400.0, 200.0], 0.0, 1500.0));
    assert_eq!(out["snapped"], json!({"start": false, "end": false}));
    let l0 = t.l0.clone();
    let near = stroke([80.0, 60.0], 2.0, 2500.0);
    let out = t.run(
        "sketch.recognize",
        json!({"level_id": l0, "points": near, "snap": 20}),
    );
    assert_eq!(out["snapped"], json!({"start": false, "end": false}));
}

#[test]
fn s14_16_req04_longueur_au_centimetre() {
    let mut t = T::new();
    let points: Vec<[f64; 2]> =
        serde_json::from_str(include_str!("../../../tests/fixtures/sketch/trait-1.json")).unwrap();
    let out = t.recognize(&points);
    assert_eq!(out["length_mm"], 2570.0);
    assert_eq!(heading(&out), 90.0);
}

#[test]
fn s14_16_req05_projet_inchange_et_req06_proposition_creee_telle_quelle() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    let before = t.run("history.list", json!({}));
    for (kind, command) in [("wall", "wall.create"), ("partition", "partition.create")] {
        let y = if kind == "wall" { 0.0 } else { 900.0 };
        let out = t.run(
            "sketch.recognize",
            json!({"level_id": l0, "points": stroke([20.0, y], 0.0, 2000.0), "kind": kind}),
        );
        assert_eq!(out["command"], command);
        if kind == "wall" {
            assert_eq!(t.run("history.list", json!({})), before);
        }
        let made = t.run(command, out["input"].clone());
        let id = made["wall_ids"][0].as_str().unwrap().to_owned();
        let level = &t.ws.docs[&t.doc].project.levels[0];
        let w = level.walls.iter().find(|w| w.id.to_string() == id).unwrap();
        assert_eq!([w.start, w.end], ends(&out));
    }
}

#[test]
fn s14_16_req08_non_reconnu() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    let circle: Vec<[f64; 2]> = (0..=40)
        .map(|k| (f64::from(k) * 9.0).to_radians())
        .map(|a| [900.0 * a.cos(), 900.0 * a.sin()])
        .collect();
    for points in [
        stroke([0.0, 0.0], 0.0, 50.0),
        circle,
        vec![],
        vec![[1.0, 2.0]],
    ] {
        let e = t
            .exec(
                "sketch.recognize",
                json!({"level_id": l0, "points": points}),
            )
            .unwrap_err();
        assert_eq!(
            (e.code.as_str(), e.path.as_str()),
            ("not_recognized", "/points")
        );
    }
    let e = t
        .exec(
            "sketch.recognize",
            json!({"level_id": "01a24f84-4c00-7000-8000-0000000000ff", "points": []}),
        )
        .unwrap_err();
    assert_eq!(e.code, "level_not_found");
}
