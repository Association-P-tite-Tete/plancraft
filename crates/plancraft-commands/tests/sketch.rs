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
