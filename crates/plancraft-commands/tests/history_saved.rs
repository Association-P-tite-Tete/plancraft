//! Annuler et rétablir après enregistrement et réouverture : l'archive garde les ressources que
//! seul l'historique cite encore (#712).

use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use plancraft_commands::{registry, CommandError, Env, IoError, Registry, Workspace};
use plancraft_io::underlay::{encode_image, Kind, Raster};
use plancraft_model::Project;
use serde_json::{json, Value};

/// Horloge qu'on avance, aléa compté, fichiers en mémoire.
struct TestEnv {
    now: AtomicI64,
    count: AtomicU64,
    /// Fichiers, et sous `data:` le stockage de l'application.
    files: Mutex<HashMap<String, Vec<u8>>>,
}
impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        self.now.load(Ordering::SeqCst)
    }
    fn random_bytes(&self) -> [u8; 10] {
        let mut b = [0u8; 10];
        b[2..].copy_from_slice(&self.count.fetch_add(1, Ordering::SeqCst).to_be_bytes());
        b
    }
    fn read_file(&self, path: &str) -> Result<Vec<u8>, IoError> {
        let files = self.files.lock().unwrap();
        files
            .get(path)
            .cloned()
            .ok_or_else(|| IoError::unsupported(path))
    }
    fn write_file_atomic(&self, path: &str, bytes: &[u8]) -> Result<(), IoError> {
        let mut files = self.files.lock().unwrap();
        files.insert(path.into(), bytes.to_vec());
        Ok(())
    }
    fn data_read(&self, key: &str) -> Result<Vec<u8>, IoError> {
        self.read_file(&format!("data:{key}"))
    }
    fn data_list(&self, prefix: &str) -> Result<Vec<(String, u64)>, IoError> {
        let files = self.files.lock().unwrap();
        let kept = files.iter().filter_map(|(k, v)| {
            let key = k.strip_prefix("data:")?;
            Some((key.starts_with(prefix), key.to_owned(), v.len() as u64))
        });
        Ok(kept.filter(|k| k.0).map(|(_, k, n)| (k, n)).collect())
    }
    fn data_write(&self, key: &str, bytes: &[u8]) -> Result<(), IoError> {
        self.write_file_atomic(&format!("data:{key}"), bytes)
    }
}

struct T {
    reg: Registry<Workspace>,
    env: Arc<TestEnv>,
    ws: Workspace,
    doc: String,
    level: String,
}

impl T {
    fn new() -> Self {
        let png = |v: u8| {
            let raster = Raster {
                width: 8,
                height: 8,
                rgba: [v, v, v, 255].repeat(64),
            };
            encode_image(&raster, Kind::Png)
        };
        let dxf = "0\nSECTION\n2\nENTITIES\n0\nLINE\n8\nMURS\n10\n0\n20\n0\n11\n5000\n21\n0\n0\nENDSEC\n0\nEOF\n";
        let obj = "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n";
        let files = HashMap::from([
            ("/plan.png".to_owned(), png(128)),
            ("/photo.png".to_owned(), png(200)),
            ("/plan.dxf".to_owned(), dxf.into()),
            ("/modele.obj".to_owned(), obj.into()),
        ]);
        let env = Arc::new(TestEnv {
            now: AtomicI64::new(1_796_651_100_000),
            count: AtomicU64::new(1),
            files: Mutex::new(files),
        });
        let mut t = Self {
            reg: registry(),
            ws: Workspace::new(env.clone()),
            env,
            doc: String::new(),
            level: String::new(),
        };
        t.fresh();
        t
    }

    /// Passe à un projet neuf.
    fn fresh(&mut self) {
        let out = self.ok("project.new", json!({"name": "Maison"}));
        self.doc = out["doc"].as_str().unwrap().to_owned();
        self.level = self.project().levels[0].id.to_string();
    }

    /// Prépare, depuis un autre projet, le fichier ou le bloc que `import` va lire.
    fn prepare(&mut self, what: &str) -> Value {
        let made = match what {
            "bcf" => {
                let id = self.ok(
                    "asset.add",
                    json!({"path": "/photo.png", "media_type": "image/png"}),
                )["asset_id"]
                    .clone();
                self.ok(
                    "issue.create",
                    json!({"title": "Fissure", "snapshot_asset_id": id}),
                );
                self.ok("bcf.export", json!({"path": "/remarques.bcf"}));
                Value::Null
            }
            "bloc" => {
                let (name, input) = self.import("modèle");
                let item = self.ok(name, input)["library_item_id"].clone();
                let place = json!({"item_id": item, "level_id": self.level, "point": [100, 100]});
                let id = self.ok("library.place", place)["object_id"].clone();
                let save = json!({"object_ids": [id], "name": "Coin", "insertion_point": [0, 0]});
                self.ok("block.save", save)["block_id"].clone()
            }
            _ => return Value::Null,
        };
        self.fresh();
        made
    }

    fn run(&mut self, name: &str, mut input: Value) -> Result<Value, CommandError> {
        if !name.starts_with("project.") {
            input["doc"] = self.doc.clone().into();
        }
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }

    fn ok(&mut self, name: &str, input: Value) -> Value {
        self.run(name, input)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
    }

    fn undo(&mut self) {
        self.ok("history.undo", json!({}));
    }

    fn redo(&mut self) {
        self.ok("history.redo", json!({}));
    }

    /// Projet, date de modification mise à part.
    fn project(&self) -> Project {
        let mut p = self.ws.docs[&self.doc].project.clone();
        p.modified_at = p.created_at.clone();
        p
    }

    /// Enregistre, puis rouvre dans un espace de travail neuf, un jour plus tard. Les fichiers
    /// d'origine ne sont plus là.
    fn reopen(&mut self) {
        let before = self.project();
        self.ok(
            "project.save",
            json!({"doc": self.doc, "path": "/maison.plancraft"}),
        );
        self.env
            .files
            .lock()
            .unwrap()
            .retain(|k, _| k == "/maison.plancraft");
        self.env.now.fetch_add(86_400_000, Ordering::SeqCst);
        self.ws = Workspace::new(self.env.clone());
        let out = self.ok("project.open", json!({"path": "/maison.plancraft"}));
        assert_eq!(out["warnings"], json!([]));
        self.doc = out["doc"].as_str().unwrap().to_owned();
        assert_eq!(self.project(), before);
    }

    /// Import qui ajoute une ressource : nom de la commande et entrée.
    fn import(&self, what: &str) -> (&'static str, Value) {
        let level = &self.level;
        match what {
            "image" => (
                "underlay.import",
                json!({"level_id": level, "path": "/plan.png"}),
            ),
            "dxf" => (
                "import.dxf",
                json!({"level_id": level, "path": "/plan.dxf"}),
            ),
            "photo" => (
                "defect.add",
                json!({"level_id": level, "kind": "crack", "severity": 2,
                    "position": [1000, 1000], "photos": ["/photo.png"]}),
            ),
            "bcf" => ("bcf.import", json!({"path": "/remarques.bcf"})),
            "bloc" => ("block.place", json!({"level_id": level, "point": [0, 0]})),
            _ => (
                "import.model",
                json!({"path": "/modele.obj", "name": "Triangle", "category": "living",
                    "license": {"spdx": "CC0-1.0", "author": "Essai"}}),
            ),
        }
    }
}

#[test]
fn import_annule_puis_rouvert() {
    for what in ["image", "dxf", "photo", "modèle", "bcf", "bloc"] {
        let mut t = T::new();
        let block = t.prepare(what);
        let start = t.project();
        let (name, mut input) = t.import(what);
        if what == "bloc" {
            input["block_id"] = block;
        }
        t.ok(name, input);
        let made = t.project();
        assert_eq!(made.assets.len(), 1, "{what}");
        t.undo();
        assert_eq!(t.project(), start, "{what}");
        t.reopen();
        t.redo();
        assert_eq!(t.project(), made, "{what}");
        t.reopen();
        t.undo();
        assert_eq!(t.project(), start, "{what}");
    }
}

#[test]
fn fond_supprime_puis_rouvert() {
    for what in ["image", "dxf"] {
        let mut t = T::new();
        let start = t.project();
        let (name, input) = t.import(what);
        let id = t.ok(name, input)["underlay_id"].clone();
        let made = t.project();
        t.ok("underlay.delete", json!({"underlay_id": id}));
        assert!(t.project().assets.is_empty(), "{what}");
        t.reopen();
        t.undo();
        assert_eq!(t.project(), made, "{what}");
        t.undo();
        assert_eq!(t.project(), start, "{what}");
    }
}

/// Une photo ajoutée ou retirée après coup garde son nom de fichier.
#[test]
fn photo_ajoutee_apres_coup() {
    let mut t = T::new();
    let add = json!({"level_id": t.level, "kind": "crack", "severity": 2, "position": [0, 0]});
    let id = t.ok("defect.add", add)["defect_id"].clone();
    let start = t.project();
    t.ok(
        "defect.update",
        json!({"defect_id": id, "add_photos": ["/photo.png"]}),
    );
    let made = t.project();
    let name = made.assets.values().next().unwrap().name.as_deref();
    assert_eq!(name, Some("photo.png"));
    t.undo();
    assert_eq!(t.project(), start);
    t.reopen();
    t.redo();
    assert_eq!(t.project(), made);
}

/// Annuler un import ne retire pas une ressource que le projet avait déjà.
#[test]
fn ressource_deja_la() {
    for what in ["bcf", "bloc"] {
        let mut t = T::new();
        let block = t.prepare(what);
        if what == "bcf" {
            let add = json!({"path": "/photo.png", "media_type": "image/png", "name": "vue"});
            t.ok("asset.add", add);
        } else {
            // Le même modèle, sous une autre fiche de bibliothèque.
            let (name, mut input) = t.import("modèle");
            input["name"] = json!("Autre");
            t.ok(name, input);
        }
        let start = t.project();
        assert_eq!(start.assets.len(), 1, "{what}");
        let (name, mut input) = t.import(what);
        if what == "bloc" {
            input["block_id"] = block;
        }
        t.ok(name, input);
        t.undo();
        assert_eq!(t.project(), start, "{what}");
    }
}

/// Le signalement rétabli ne dépend ni de la sélection du moment, ni des objets d'aujourd'hui.
#[test]
fn signalement_retabli_sans_la_selection() {
    let mut t = T::new();
    t.ok("issue.create", json!({"title": "Fissure"}));
    let made = t.project();
    assert!(made.issues[0].viewpoints[0].ifc_guids.is_empty());
    let wall = t.ok(
        "wall.create",
        json!({"level_id": t.level, "points": [[0, 0], [4000, 0]], "thickness": 200}),
    )["wall_ids"][0]
        .clone();
    // Sélection qui cite un mur créé après le signalement, absent au moment de rétablir.
    t.ok("selection.set", json!({"object_ids": [wall]}));
    t.undo();
    t.undo();
    t.redo();
    assert_eq!(t.project(), made);
}

/// La date de copie d'un prix reste celle du jour où il a été copié.
#[test]
fn date_de_copie_retablie() {
    let csv = "code;label;unit;unit_price;vat_rate\nA1;Enduit;m2;15,00;10\n";
    for (name, input) in [
        (
            "pricebook.set",
            json!({"scope": "project", "code": "A1", "label": "Enduit", "unit": "m2",
                "unit_price_cents": 1500, "vat_rate": 10}),
        ),
        (
            "pricebook.import",
            json!({"scope": "project", "content": csv}),
        ),
        (
            "pricebook.import",
            json!({"scope": "project", "path": "/prix.csv"}),
        ),
    ] {
        let mut t = T::new();
        t.env
            .write_file_atomic("/prix.csv", csv.as_bytes())
            .unwrap();
        t.ok(name, input.clone());
        let made = t.project();
        assert_eq!(made.prices.len(), 1, "{name}");
        t.undo();
        t.reopen();
        t.redo();
        assert_eq!(t.project(), made, "{name}");
        let mut wrong = input;
        t.env
            .write_file_atomic("/prix.csv", csv.as_bytes())
            .unwrap();
        wrong["copied_on"] = json!("hier");
        assert_eq!(t.run(name, wrong).unwrap_err().path, "/copied_on");
    }
}
