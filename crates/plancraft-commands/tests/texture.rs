//! S06.9 : textures de la bibliothèque, placement par face, image importée.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use plancraft_commands::{registry, CommandError, Env, IoError, Registry, Workspace};
use serde_json::{json, Value};

struct TestEnv {
    counter: AtomicU64,
    files: Mutex<BTreeMap<String, Vec<u8>>>,
}
impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        1_796_651_100_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        let mut b = [0u8; 10];
        b[2..].copy_from_slice(&self.counter.fetch_add(1, Ordering::SeqCst).to_be_bytes());
        b
    }
    fn read_file(&self, path: &str) -> Result<Vec<u8>, IoError> {
        self.files
            .lock()
            .unwrap()
            .get(path)
            .cloned()
            .ok_or_else(|| IoError {
                code: "file_not_found",
                path: path.to_owned(),
                detail: String::new(),
            })
    }
}

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    env: Arc<TestEnv>,
    doc: String,
    walls: Vec<String>,
    room: String,
}

impl T {
    fn new() -> Self {
        let reg = registry();
        let env = Arc::new(TestEnv {
            counter: AtomicU64::new(1),
            files: Mutex::new(BTreeMap::new()),
        });
        let mut ws = Workspace::new(env.clone());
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
            env,
            doc,
            walls: Vec::new(),
            room: String::new(),
        };
        t.walls = t.ok(
            "wall.create",
            json!({"level_id": level, "points": [[0, 0], [4000, 0], [4000, 3000], [0, 3000]],
                   "closed": true, "thickness": 200, "height": 2500}),
        )["wall_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect();
        t.room = t.ws.docs[&t.doc].project.levels[0].rooms[0].id.to_string();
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

    fn err(&mut self, name: &str, input: Value) -> CommandError {
        match self.run(name, input) {
            Ok(v) => panic!("{name} aurait dû échouer : {v}"),
            Err(e) => e,
        }
    }

    fn file(&self, path: &str, bytes: Vec<u8>) {
        self.env
            .files
            .lock()
            .unwrap()
            .insert(path.to_owned(), bytes);
    }
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for b in bytes {
        c ^= u32::from(*b);
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
    }
    !c
}

/// En-tête PNG seul (signature + IHDR + IDAT vide) : suffit à lire les dimensions.
fn png_header(width: u32, height: u32) -> Vec<u8> {
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = b"IHDR".to_vec();
    chunk.extend(width.to_be_bytes());
    chunk.extend(height.to_be_bytes());
    chunk.extend([8, 2, 0, 0, 0]);
    out.extend(13u32.to_be_bytes());
    out.extend(&chunk);
    out.extend(crc32(&chunk).to_be_bytes());
    // Un bloc IDAT (vide) : le lecteur s'arrête dessus après l'en-tête.
    out.extend(0u32.to_be_bytes());
    out.extend(b"IDAT");
    out.extend(crc32(b"IDAT").to_be_bytes());
    out
}

#[test]
fn req01_bibliotheque_texturee_par_famille() {
    let mut t = T::new();
    let mats = t.ok("material.list", json!({}))["materials"]
        .as_array()
        .unwrap()
        .clone();
    let textured: Vec<&Value> = mats.iter().filter(|m| !m["texture"].is_null()).collect();
    assert!(textured.len() >= 24, "{}", textured.len());
    let families: BTreeSet<&str> = textured
        .iter()
        .map(|m| m["texture"]["family"].as_str().unwrap())
        .collect();
    assert_eq!(
        families,
        BTreeSet::from([
            "brick", "carpet", "concrete", "parquet", "render", "stone", "tile", "wood"
        ])
    );
    for m in textured {
        assert_eq!(m["texture"]["source"], "builtin");
        assert!(m["texture"]["side_mm"].as_f64().unwrap() > 0.0);
        assert_eq!(m["texture"]["license"]["spdx"], "CC0-1.0");
    }
}

#[test]
fn req04_req05_req06_placement_par_face_et_annulation() {
    let mut t = T::new();
    let w = t.walls[0].clone();
    let out = t.ok(
        "material.texture.set",
        json!({"object_id": w, "face": "left", "scale_mm": 300, "rotation_deg": 45,
               "offset_mm": [150, 0]}),
    );
    assert_eq!(out["face"], "left");
    assert_eq!(out["texture"]["scale_mm"], 300.0);
    assert_eq!(out["texture"]["rotation_deg"], 45.0);
    assert_eq!(out["texture"]["offset_mm"], json!([150.0, 0.0]));
    // Un seul champ change ensuite : les autres sont gardés.
    let out = t.ok(
        "material.texture.set",
        json!({"object_id": w, "face": "left", "rotation_deg": -90}),
    );
    assert_eq!(out["texture"]["rotation_deg"], 270.0);
    assert_eq!(out["texture"]["scale_mm"], 300.0);
    let p = &t.ws.docs[&t.doc].project;
    assert_eq!(p.finishes.textures.len(), 1);
    // L'autre face n'est pas touchée.
    let room = t.room.clone();
    t.ok(
        "material.texture.set",
        json!({"object_id": room, "face": "floor", "scale_mm": 300}),
    );
    // Annulation : retour à l'état précédent, puis au projet vierge.
    t.ok("history.undo", json!({}));
    assert_eq!(t.ws.docs[&t.doc].project.finishes.textures.len(), 1);
    t.ok("history.undo", json!({}));
    t.ok("history.undo", json!({}));
    assert!(t.ws.docs[&t.doc].project.finishes.textures.is_empty());
    // Remise à zéro : l'entrée disparaît du fichier.
    t.ok(
        "material.texture.set",
        json!({"object_id": room, "face": "ceiling", "scale_mm": 500}),
    );
    t.ok(
        "material.texture.set",
        json!({"object_id": room, "face": "ceiling", "reset": true}),
    );
    assert!(t.ws.docs[&t.doc].project.finishes.textures.is_empty());
}

#[test]
fn req04_erreurs_de_placement() {
    let mut t = T::new();
    let w = t.walls[0].clone();
    let level = t.ws.docs[&t.doc].project.levels[0].id.to_string();
    let e = t.err(
        "material.texture.set",
        json!({"object_id": level, "face": "left"}),
    );
    assert_eq!(e.code, "object_not_found");
    let e = t.err(
        "material.texture.set",
        json!({"object_id": w, "face": "floor"}),
    );
    assert_eq!(e.code, "invalid_face");
    for bad in [json!(0), json!(-10)] {
        let e = t.err(
            "material.texture.set",
            json!({"object_id": w, "face": "left", "scale_mm": bad}),
        );
        assert_eq!(e.code, "invalid_input");
    }
    for code in ["invalid_face", "object_not_found"] {
        let key = format!("error-{}", code.replace('_', "-"));
        assert!(plancraft_commands::i18n::has_key("fr", &key), "{key}");
        assert!(plancraft_commands::i18n::has_key("en", &key), "{key}");
    }
}

#[test]
fn req09_material_create_avec_image_importee() {
    let mut t = T::new();
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/textures/brick_red.png"
    ))
    .unwrap();
    t.file("/photos/brique.png", bytes.clone());
    // Sans licence : refusé.
    let e = t.err(
        "material.create",
        json!({"name": "Brique", "family": "masonry", "color": "#9e4b33",
               "texture_path": "/photos/brique.png"}),
    );
    assert_eq!(e.code, "license_required");
    let out = t.ok(
        "material.create",
        json!({"name": "Brique", "family": "masonry", "color": "#9e4b33",
               "texture_path": "/photos/brique.png", "texture_scale_mm": 600,
               "license": {"spdx": "CC0-1.0", "author": "Cédric"}}),
    );
    let id = out["material_id"].as_str().unwrap().to_owned();
    let asset = out["texture_asset"].as_str().unwrap().to_owned();
    assert_eq!(*t.ws.docs[&t.doc].assets[&asset], bytes);
    let m = t.ok("material.list", json!({"family": "masonry"}))["materials"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["material_id"] == id.as_str())
        .unwrap()
        .clone();
    assert_eq!(m["texture"]["source"], "asset");
    assert_eq!(m["texture"]["texture_id"], asset.as_str());
    assert_eq!(m["texture"]["side_mm"], 600.0);
    // Annulation : matériau et ressource retirés ensemble.
    t.ok("history.undo", json!({}));
    let d = &t.ws.docs[&t.doc];
    assert!(d.project.materials.is_empty());
    assert!(!d.project.assets.contains_key(&asset));
    // Rétablir : rejoué depuis la ressource gardée.
    t.ok("history.redo", json!({}));
    assert!(t.ws.docs[&t.doc]
        .project
        .materials
        .iter()
        .any(|m| m.id == id));
    // Fichier absent.
    let e = t.err(
        "material.create",
        json!({"name": "X", "family": "masonry", "color": "#9e4b33",
               "texture_path": "/absent.png", "license": {"spdx": "CC0-1.0", "author": "C"}}),
    );
    assert_eq!(e.code, "file_not_found");
}

#[test]
fn req10_image_trop_grande_ou_illisible() {
    let mut t = T::new();
    t.file("/grande.png", png_header(5000, 5000));
    let e = t.err(
        "material.create",
        json!({"name": "X", "family": "masonry", "color": "#9e4b33",
               "texture_path": "/grande.png", "license": {"spdx": "CC0-1.0", "author": "C"}}),
    );
    assert_eq!(e.code, "texture_too_large");
    assert_eq!(e.params["width"], 5000);
    t.file("/texte.png", b"pas une image".to_vec());
    let e = t.err(
        "material.create",
        json!({"name": "X", "family": "masonry", "color": "#9e4b33",
               "texture_path": "/texte.png", "license": {"spdx": "CC0-1.0", "author": "C"}}),
    );
    assert_eq!(e.code, "unsupported_image");
    for code in ["texture_too_large", "unsupported_image"] {
        let key = format!("error-{}", code.replace('_', "-"));
        assert!(plancraft_commands::i18n::has_key("fr", &key), "{key}");
        assert!(plancraft_commands::i18n::has_key("en", &key), "{key}");
    }
    assert!(t.ws.docs[&t.doc].project.materials.is_empty());
}

#[test]
fn req03_req04_toiture_et_motifs_de_l_objet() {
    let mut t = T::new();
    let level = t.ws.docs[&t.doc].project.levels[0].id.to_string();
    t.ok(
        "roof.generate",
        json!({"level_id": level, "shape": "gable"}),
    );
    let roof = t.ws.docs[&t.doc].project.levels[0].roofs[0].id.to_string();
    let pick = |t: &mut T, id: &str| t.ok("material.pick", json!({"object_id": id}));
    assert!(pick(&mut t, &roof).get("textures").is_none());
    t.ok(
        "material.apply",
        json!({"material_id": "roof_flat_tile", "target": {"kind": "object", "id": roof}}),
    );
    t.ok(
        "material.texture.set",
        json!({"object_id": roof, "face": "covering", "scale_mm": 900}),
    );
    let out = pick(&mut t, &roof);
    assert_eq!(
        out["textures"],
        json!([{"face": "covering", "material_id": "roof_flat_tile", "side_mm": 1320.0,
                "scale_mm": 900.0, "rotation_deg": 0.0, "offset_mm": [0.0, 0.0]}])
    );
    assert_eq!(
        t.err(
            "material.texture.set",
            json!({"object_id": roof, "face": "left", "scale_mm": 900}),
        )
        .code,
        "invalid_face"
    );
    // Un mur : seulement sa face texturée.
    let w = t.walls[0].clone();
    t.ok(
        "material.apply",
        json!({"material_id": "brick", "target": {"kind": "face", "id": w, "face": "left"}}),
    );
    let out = pick(&mut t, &w);
    assert_eq!(out["textures"].as_array().unwrap().len(), 1);
    assert_eq!(out["textures"][0]["face"], "left");
}

#[test]
fn reglage_garde_en_scindant_joignant_et_copiant_un_mur() {
    let mut t = T::new();
    let w = t.walls[0].clone();
    t.ok(
        "material.texture.set",
        json!({"object_id": w, "face": "left", "scale_mm": 300, "offset_mm": [100, 20]}),
    );
    let faces = |t: &T| {
        let v = serde_json::to_value(&t.ws.docs[&t.doc].project.finishes.textures).unwrap();
        v.as_object().unwrap().clone()
    };
    // Copie : même réglage.
    t.ok("edit.duplicate", json!({"ids": [w], "offset": [0, 9000]}));
    let copied = faces(&t);
    assert_eq!(copied.len(), 2);
    assert!(copied.values().all(|f| f["left"]["scale_mm"] == 300.0));
    t.ok("history.undo", json!({}));
    // Coupe à 1 m : le motif reste en place, repéré depuis le nouveau départ.
    let ids = t.ok("wall.split", json!({"wall_id": w, "at": 1000}))["wall_ids"].clone();
    let b = ids[1].as_str().unwrap().to_owned();
    let cut = faces(&t);
    assert_eq!(cut[&w]["left"]["offset_mm"], json!([100.0, 20.0]));
    assert_eq!(cut[&b]["left"]["offset_mm"], json!([-900.0, 20.0]));
    // Réunion : le mur gardé retrouve son repère, rien ne reste du mur disparu.
    t.ok("wall.join", json!({"wall_ids": [b, w]}));
    let joined = faces(&t);
    assert_eq!(joined.len(), 1);
    assert_eq!(joined[&b]["left"]["offset_mm"], json!([100.0, 20.0]));
    // Annulations : les réglages reviennent tels quels.
    t.ok("history.undo", json!({}));
    assert_eq!(faces(&t), cut);
    t.ok("history.undo", json!({}));
    assert_eq!(faces(&t).len(), 1);
    assert_eq!(faces(&t)[&w]["left"]["offset_mm"], json!([100.0, 20.0]));
}
