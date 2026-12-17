//! Tests de la story S14.5 : bibliothèque de l'utilisateur (blocs), tableau « Vérification ».

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use plancraft_commands::{registry, CommandError, Env, IoError, Registry, Workspace};
use plancraft_io::mesh::{self, Material, Model3, Node, Primitive};
use serde_json::{json, Value};

/// Horloge fixe, identifiants par plage, fichiers et stockage de l'application en mémoire
/// (communs à plusieurs espaces de travail : la bibliothèque passe d'un projet à l'autre).
#[derive(Default)]
struct Store {
    files: Mutex<BTreeMap<String, Vec<u8>>>,
    data: Mutex<BTreeMap<String, Vec<u8>>>,
}

struct TestEnv {
    ids: AtomicU64,
    store: Arc<Store>,
}

fn missing(path: &str) -> IoError {
    IoError {
        code: "file_not_found",
        path: path.to_owned(),
        detail: String::new(),
    }
}

impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        1_797_500_000_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        let mut b = [0u8; 10];
        b[2..].copy_from_slice(&self.ids.fetch_add(1, Ordering::SeqCst).to_be_bytes());
        b
    }
    fn read_file(&self, path: &str) -> Result<Vec<u8>, IoError> {
        self.store
            .files
            .lock()
            .unwrap()
            .get(path)
            .cloned()
            .ok_or_else(|| missing(path))
    }
    fn write_file_atomic(&self, path: &str, bytes: &[u8]) -> Result<(), IoError> {
        self.store
            .files
            .lock()
            .unwrap()
            .insert(path.into(), bytes.to_vec());
        Ok(())
    }
    fn data_write(&self, key: &str, bytes: &[u8]) -> Result<(), IoError> {
        self.store
            .data
            .lock()
            .unwrap()
            .insert(key.into(), bytes.to_vec());
        Ok(())
    }
    fn data_read(&self, key: &str) -> Result<Vec<u8>, IoError> {
        self.store
            .data
            .lock()
            .unwrap()
            .get(key)
            .cloned()
            .ok_or_else(|| missing(key))
    }
    fn data_list(&self, prefix: &str) -> Result<Vec<(String, u64)>, IoError> {
        let dir = format!("{}/", prefix.trim_end_matches('/'));
        Ok(self
            .store
            .data
            .lock()
            .unwrap()
            .iter()
            .filter(|(k, _)| k.starts_with(&dir) && !k[dir.len()..].contains('/'))
            .map(|(k, v)| (k.clone(), v.len() as u64))
            .collect())
    }
    fn data_delete(&self, key: &str) -> Result<(), IoError> {
        self.store.data.lock().unwrap().remove(key);
        Ok(())
    }
}

static RUNS: AtomicU64 = AtomicU64::new(1);

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    doc: String,
    l0: String,
}

impl T {
    /// Projet vide ; `walls` : pièce de 3 × 3 m (faces intérieures en x, y = 0 et 3000).
    fn new(store: &Arc<Store>, walls: bool) -> Self {
        let reg = registry();
        // Une plage d'identifiants par projet : les tables d'objets importés sont communes.
        let run = RUNS.fetch_add(1, Ordering::SeqCst);
        let env = TestEnv {
            ids: AtomicU64::new((run << 32) + 1),
            store: store.clone(),
        };
        let mut ws = Workspace::new(Arc::new(env));
        let doc = reg
            .execute("project.new", json!({"name": "Blocs"}), &mut ws)
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let l0 = ws.docs[&doc].project.levels[0].id.to_string();
        let mut t = Self { reg, ws, doc, l0 };
        if walls {
            let l0 = t.l0.clone();
            t.run(
                "wall.create",
                json!({"level_id": l0, "points": [[-100, -100], [3100, -100], [3100, 3100], [-100, 3100]],
                       "closed": true, "thickness": 200}),
            );
        }
        t
    }

    fn input(&self, mut input: Value) -> Value {
        if input.get("doc").is_none() {
            input["doc"] = json!(self.doc);
        }
        input
    }

    fn try_run(&mut self, name: &str, input: Value) -> Result<Value, CommandError> {
        let input = self.input(input);
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }

    fn run(&mut self, name: &str, input: Value) -> Value {
        self.try_run(name, input.clone())
            .unwrap_or_else(|e| panic!("{name} {input} : {e:?}"))
    }

    fn lib(&mut self, name: &str, input: Value) -> Value {
        self.reg
            .execute(name, input, &mut self.ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output
    }

    fn level(&self) -> &plancraft_model::Level {
        &self.ws.docs[&self.doc].project.levels[0]
    }

    /// Salle d'eau type contre le mur du bas : objets, étagère murale, prise, meuble bas.
    fn bathroom(&mut self) -> Vec<String> {
        let l0 = self.l0.clone();
        let mut ids = Vec::new();
        let mut id = |v: Value, k: &str| ids.push(v[k].as_str().unwrap().to_owned());
        id(
            self.run(
                "library.place",
                json!({"item_id": "sofa-3", "level_id": l0, "point": [1500, 1500]}),
            ),
            "object_id",
        );
        id(
            self.run(
                "library.place",
                json!({"item_id": "shelf-wall", "level_id": l0, "point": [600, 100]}),
            ),
            "object_id",
        );
        id(
            self.run(
                "elec.place",
                json!({"level_id": l0, "kind": "socket", "point": [1200, 20]}),
            ),
            "device_id",
        );
        id(
            self.run(
                "kitchen.cabinet.place",
                json!({"level_id": l0, "kind": "base", "width_mm": 600, "point": [2200, 300]}),
            ),
            "cabinet_id",
        );
        ids
    }

    fn counts(&self) -> (usize, usize, usize) {
        let l = self.level();
        (
            l.objects.len(),
            l.electrical_devices.len(),
            l.cabinets.len(),
        )
    }
}

fn save(t: &mut T, ids: &[String], name: &str) -> String {
    let out = t.run(
        "block.save",
        json!({"object_ids": ids, "name": name, "insertion_point": [0, 0]}),
    );
    out["block_id"].as_str().unwrap().to_owned()
}

#[test]
fn req01_req02_req03_enregistrer_et_retrouver_dans_un_autre_projet() {
    let store = Arc::new(Store::default());
    let mut a = T::new(&store, true);
    let ids = a.bathroom();
    let before = a.ws.docs[&a.doc].project.clone();
    let out = a.run(
        "block.save",
        json!({"object_ids": ids, "name": "Salle d'eau type", "insertion_point": [0, 0]}),
    );
    assert_eq!(out["count"], 4);
    // Le projet ne change pas.
    assert_eq!(a.ws.docs[&a.doc].project, before);

    // REQ-02 : un autre espace de travail, un nouveau projet, la même bibliothèque.
    let mut b = T::new(&store, false);
    let list = b.lib("block.list", json!({}));
    let blocks = list["blocks"].as_array().unwrap();
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0]["name"], "Salle d'eau type");
    assert_eq!(blocks[0]["count"], 4);
    assert!(blocks[0]["thumbnail"].as_str().unwrap().starts_with("<svg"));
    assert_eq!(
        blocks[0]["thumbnail"]
            .as_str()
            .unwrap()
            .matches("<polygon")
            .count(),
        4
    );
    assert!(blocks[0]["created_at"].as_str().unwrap().ends_with('Z'));
}

#[test]
fn req04_req05_pose_independante_et_accroche() {
    let store = Arc::new(Store::default());
    let mut a = T::new(&store, true);
    let ids = a.bathroom();
    let block = save(&mut a, &ids, "Bloc");

    // Pose dans une pièce identique décalée : copies accrochées au mur, sans avertissement.
    let mut b = T::new(&store, true);
    let l0 = b.l0.clone();
    let out = b.run(
        "block.place",
        json!({"block_id": block, "level_id": l0, "point": [0, 0]}),
    );
    let placed: Vec<&str> = out["object_ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(placed.len(), 4);
    assert!(
        placed.iter().all(|id| !ids.contains(&id.to_string())),
        "nouveaux identifiants"
    );
    assert!(
        !out["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["code"] == "block_no_host"),
        "{out}"
    );
    assert_eq!(b.counts(), (2, 1, 1));
    let l = b.level();
    assert!(l
        .objects
        .iter()
        .find(|o| o.item_id == "shelf-wall")
        .unwrap()
        .wall
        .is_some());
    assert!(l.electrical_devices[0].wall.is_some());
    assert!(l.cabinets[0].wall.is_some());
    let sofa = l
        .objects
        .iter()
        .find(|o| o.item_id == "sofa-3")
        .unwrap()
        .clone();
    assert!((sofa.point[0] - 1500.0).abs() < 1e-6 && (sofa.point[1] - 1500.0).abs() < 1e-6);

    // REQ-04 : l'objet posé se modifie sans toucher le bloc.
    b.run(
        "object.move",
        json!({"object_ids": [sofa.id], "dx": 300, "dy": 0}),
    );
    let mut c = T::new(&store, true);
    let l0c = c.l0.clone();
    c.run(
        "block.place",
        json!({"block_id": block, "level_id": l0c, "point": [0, 0]}),
    );
    let sofa_c = c
        .level()
        .objects
        .iter()
        .find(|o| o.item_id == "sofa-3")
        .unwrap()
        .clone();
    assert!((sofa_c.point[0] - 1500.0).abs() < 1e-6);

    // Annulation : la pose entière disparaît.
    c.run("history.undo", json!({}));
    assert_eq!(c.counts(), (0, 0, 0));
    c.run("history.redo", json!({}));
    assert_eq!(c.counts(), (2, 1, 1));

    // REQ-05 : loin de tout mur, les éléments muraux sont signalés sans hôte.
    let mut d = T::new(&store, false);
    let l0d = d.l0.clone();
    let out = d.run(
        "block.place",
        json!({"block_id": block, "level_id": l0d, "point": [5000, 5000], "rotation_deg": 90}),
    );
    let no_host: Vec<&Value> = out["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|w| w["code"] == "block_no_host")
        .collect();
    let kinds: Vec<&str> = no_host
        .iter()
        .map(|w| w["params"]["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["object", "elec", "cabinet"], "{out}");
    // Rotation de 90° autour du point d'insertion : (1500, 1500) → (3500, 6500).
    let sofa_d = d
        .level()
        .objects
        .iter()
        .find(|o| o.item_id == "sofa-3")
        .unwrap()
        .clone();
    assert!(
        (sofa_d.point[0] - 3500.0).abs() < 1e-6,
        "{:?}",
        sofa_d.point
    );
    assert!(
        (sofa_d.point[1] - 6500.0).abs() < 1e-6,
        "{:?}",
        sofa_d.point
    );
    assert!((sofa_d.rotation_deg - 90.0).abs() < 1e-6);
}

fn chair() -> Model3 {
    let mut p = Primitive::default();
    let (lo, hi) = ([-0.2f32, 0.0, -0.2], [0.2f32, 0.9, 0.2]);
    for i in 0..8u32 {
        p.positions.push([
            if i & 1 == 0 { lo[0] } else { hi[0] },
            if i & 2 == 0 { lo[1] } else { hi[1] },
            if i & 4 == 0 { lo[2] } else { hi[2] },
        ]);
    }
    p.indices = vec![
        0, 1, 3, 0, 3, 2, 4, 6, 7, 4, 7, 5, 0, 4, 5, 0, 5, 1, 2, 3, 7, 2, 7, 6, 0, 2, 6, 0, 6, 4,
        1, 5, 7, 1, 7, 3,
    ];
    Model3 {
        nodes: vec![Node {
            name: "chaise".into(),
            primitives: vec![p],
            children: Vec::new(),
        }],
        materials: vec![Material {
            name: "bois".into(),
            base_color: [0.6, 0.4, 0.2, 1.0],
            roughness: 0.6,
            metallic: 0.0,
            texture: None,
        }],
        textures: Vec::new(),
    }
}

#[test]
fn req06_req07_ressources_embarquees_export_import() {
    let store = Arc::new(Store::default());
    let mut a = T::new(&store, false);
    store
        .files
        .lock()
        .unwrap()
        .insert("/m/chaise.glb".into(), mesh::write_glb(&chair()));
    let item = a.run(
        "import.model",
        json!({"path": "/m/chaise.glb", "name": "Chaise", "category": "dining",
               "license": {"spdx": "CC0-1.0", "author": "Test", "source_url": "https://example.org"}}),
    )["library_item_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let l0 = a.l0.clone();
    let obj = a.run(
        "library.place",
        json!({"item_id": item, "level_id": l0, "point": [100, 100]}),
    )["object_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let block = save(&mut a, &[obj], "Coin repas");

    // REQ-07 : export, suppression, import : bloc identique.
    let before = a.lib("block.list", json!({}));
    let out = a.lib(
        "block.export",
        json!({"block_id": block, "path": "/x/coin.plancraft-block"}),
    );
    assert!(out["bytes"].as_u64().unwrap() > 0);
    a.lib("block.delete", json!({"block_id": block}));
    assert_eq!(a.lib("block.list", json!({}))["blocks"], json!([]));
    let imp = a.lib("block.import", json!({"path": "/x/coin.plancraft-block"}));
    assert_eq!(imp["block_id"], json!(block));
    assert_eq!(a.lib("block.list", json!({})), before);

    // REQ-06 : un projet neuf reçoit l'objet importé et son maillage.
    let mut b = T::new(&store, false);
    let l0b = b.l0.clone();
    let out = b.run(
        "block.place",
        json!({"block_id": block, "level_id": l0b, "point": [0, 0]}),
    );
    let p = &b.ws.docs[&b.doc].project;
    assert_eq!(p.imported_items.len(), 1, "{out}");
    let asset = &p.imported_items[0].asset_id;
    assert!(b.ws.docs[&b.doc].assets.contains_key(asset));
    assert_eq!(p.levels[0].objects[0].item_id, p.imported_items[0].id);
    // Deuxième pose : l'objet importé est repris, pas doublé.
    b.run(
        "block.place",
        json!({"block_id": block, "level_id": l0b, "point": [2000, 0]}),
    );
    assert_eq!(b.ws.docs[&b.doc].project.imported_items.len(), 1);
    // Annuler les deux poses retire aussi l'objet importé ajouté.
    b.run("history.undo", json!({}));
    b.run("history.undo", json!({}));
    assert!(b.ws.docs[&b.doc].project.imported_items.is_empty());
    assert!(b.level().objects.is_empty());

    // Fichier qui n'est pas un bloc.
    store
        .files
        .lock()
        .unwrap()
        .insert("/x/faux.plancraft-block".into(), b"pas un zip".to_vec());
    let err = b
        .reg
        .execute(
            "block.import",
            json!({"path": "/x/faux.plancraft-block"}),
            &mut b.ws,
        )
        .unwrap_err();
    assert_eq!(err.code, "invalid_block");
}

#[test]
fn req08_suppression_sans_toucher_les_projets() {
    let store = Arc::new(Store::default());
    let mut a = T::new(&store, true);
    let ids = a.bathroom();
    let block = save(&mut a, &ids, "Bloc");
    let mut b = T::new(&store, true);
    let l0 = b.l0.clone();
    b.run(
        "block.place",
        json!({"block_id": block, "level_id": l0, "point": [0, 0]}),
    );
    let before = b.ws.docs[&b.doc].project.clone();
    b.lib("block.delete", json!({"block_id": block}));
    assert_eq!(b.ws.docs[&b.doc].project, before);
    let err = b
        .reg
        .execute("block.delete", json!({"block_id": block}), &mut b.ws)
        .unwrap_err();
    assert_eq!(err.code, "block_not_found");
    let err = b
        .try_run(
            "block.place",
            json!({"block_id": block, "level_id": l0, "point": [0, 0]}),
        )
        .unwrap_err();
    assert_eq!(err.code, "block_not_found");
}

#[test]
fn req09_nom_unique() {
    let store = Arc::new(Store::default());
    let mut a = T::new(&store, true);
    let ids = a.bathroom();
    let first = save(&mut a, &ids[..1], "Cuisine type");
    let err = a
        .try_run(
            "block.save",
            json!({"object_ids": ids, "name": " cuisine TYPE ", "insertion_point": [0, 0]}),
        )
        .unwrap_err();
    assert_eq!(err.code, "block_name_taken");
    assert_eq!(err.params["name"], "cuisine TYPE");
    // `overwrite` : le bloc est remplacé et garde son identifiant.
    let out = a.run(
        "block.save",
        json!({"object_ids": ids, "name": "Cuisine type", "insertion_point": [0, 0], "overwrite": true}),
    );
    assert_eq!(out["block_id"], json!(first));
    let list = a.lib("block.list", json!({}));
    assert_eq!(list["blocks"].as_array().unwrap().len(), 1);
    assert_eq!(list["blocks"][0]["count"], 4);

    // Élément inconnu ou qui n'est pas un objet (mur) : `object_not_found`.
    let wall = a.level().walls[0].id.to_string();
    let err = a
        .try_run(
            "block.save",
            json!({"object_ids": [wall], "name": "Mur", "insertion_point": [0, 0]}),
        )
        .unwrap_err();
    assert_eq!(err.code, "object_not_found");
    assert_eq!(err.path, "/object_ids/0");
}
