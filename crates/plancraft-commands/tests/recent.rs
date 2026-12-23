//! Tests de la story S25.1 côté commandes : projets récents, vignette, `project.new` étendu.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use base64::Engine;
use plancraft_commands::fs::{io_error, write_atomic};
use plancraft_commands::{prefs, recent, registry, Env, IoError, Registry, Workspace};
use serde_json::{json, Value};

/// Horloge qui avance d'une seconde à chaque lecture, vrais fichiers, stockage en mémoire.
#[derive(Default)]
struct TestEnv {
    clock: AtomicU64,
    ids: AtomicU64,
    data: Mutex<BTreeMap<String, Vec<u8>>>,
}
impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        1_797_500_000_000 + 1000 * self.clock.fetch_add(1, Ordering::SeqCst) as i64
    }
    fn random_bytes(&self) -> [u8; 10] {
        let mut b = [0u8; 10];
        b[2..].copy_from_slice(&self.ids.fetch_add(1, Ordering::SeqCst).to_be_bytes());
        b
    }
    fn read_file(&self, path: &str) -> Result<Vec<u8>, IoError> {
        std::fs::read(path).map_err(|e| io_error(path, &e))
    }
    fn write_file_atomic(&self, path: &str, bytes: &[u8]) -> Result<(), IoError> {
        write_atomic(Path::new(path), bytes).map_err(|e| io_error(path, &e))
    }
    fn data_write(&self, key: &str, bytes: &[u8]) -> Result<(), IoError> {
        self.data.lock().unwrap().insert(key.into(), bytes.to_vec());
        Ok(())
    }
    fn data_read(&self, key: &str) -> Result<Vec<u8>, IoError> {
        self.data
            .lock()
            .unwrap()
            .get(key)
            .cloned()
            .ok_or_else(|| IoError {
                code: "file_not_found",
                path: key.into(),
                detail: String::new(),
            })
    }
    fn data_delete(&self, key: &str) -> Result<(), IoError> {
        self.data.lock().unwrap().remove(key);
        Ok(())
    }
}

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    env: Arc<TestEnv>,
    dir: PathBuf,
}

impl T {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("plancraft-s251-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let env = Arc::new(TestEnv::default());
        Self {
            reg: registry(),
            ws: Workspace::new(env.clone()),
            env,
            dir,
        }
    }
    fn run(&mut self, name: &str, input: Value) -> Value {
        self.reg
            .execute(name, input, &mut self.ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output
    }
    fn path(&self, f: &str) -> String {
        self.dir.join(f).to_string_lossy().into_owned()
    }
    /// Projet neuf nommé `name`, enregistré sous `<name>.plancraft` puis fermé ; rend le chemin.
    fn saved(&mut self, name: &str) -> String {
        let doc = self.run("project.new", json!({ "name": name }))["doc"].clone();
        let path = self.path(&format!("{name}.plancraft"));
        self.run("project.save", json!({"doc": doc, "path": path}));
        self.run("project.close", json!({ "doc": doc }));
        path
    }
    fn recents(&mut self) -> Vec<Value> {
        self.run("recent.list", json!({}))["items"]
            .as_array()
            .unwrap()
            .clone()
    }
}

fn paths(items: &[Value]) -> Vec<String> {
    items
        .iter()
        .map(|i| i["path"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn req02_vingt_recents_le_dernier_en_tete() {
    let mut t = T::new("vingt");
    let files: Vec<String> = (0..25).map(|i| t.saved(&format!("p{i:02}"))).collect();
    // Les 25 projets sont rouverts tour à tour.
    for f in &files {
        let doc = t.run("project.open", json!({ "path": f }))["doc"].clone();
        t.run("project.close", json!({ "doc": doc }));
    }
    let items = t.recents();
    assert_eq!(items.len(), recent::MAX);
    let expected: Vec<String> = files.iter().rev().take(20).cloned().collect();
    assert_eq!(paths(&items), expected);
    assert_eq!(items[0]["name"], "p24");
    assert!(items[0]["exists"].as_bool().unwrap());
    let dates: Vec<&str> = items
        .iter()
        .map(|i| i["opened_at"].as_str().unwrap())
        .collect();
    assert!(dates.windows(2).all(|w| w[0] >= w[1]), "{dates:?}");
    // Vignettes des projets sortis de la liste retirées du stockage.
    let thumbs = t
        .env
        .data
        .lock()
        .unwrap()
        .keys()
        .filter(|k| k.starts_with(recent::THUMBNAIL_DIR) && k.ends_with(".png"))
        .count();
    assert_eq!(thumbs, recent::MAX);
}

#[test]
fn req03_meme_projet_une_seule_entree_en_tete() {
    let mut t = T::new("doublon");
    let a = t.saved("a");
    let b = t.saved("b");
    assert_eq!(paths(&t.recents()), [b.clone(), a.clone()]);
    for _ in 0..2 {
        let doc = t.run("project.open", json!({ "path": a }))["doc"].clone();
        t.run("project.close", json!({ "doc": doc }));
    }
    assert_eq!(paths(&t.recents()), [a, b]);
}

#[test]
fn req04_fichier_disparu() {
    let mut t = T::new("disparu");
    let a = t.saved("a");
    std::fs::remove_file(&a).unwrap();
    let items = t.recents();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["exists"], false);
}

#[test]
fn req05_oublier() {
    let mut t = T::new("oublier");
    let a = t.saved("a");
    let b = t.saved("b");
    assert_eq!(
        t.run("recent.forget", json!({ "path": a })),
        json!({"removed": true})
    );
    assert_eq!(paths(&t.recents()), [b]);
    assert_eq!(
        t.run("recent.forget", json!({ "path": a })),
        json!({"removed": false})
    );
    let e = t
        .reg
        .execute("recent.forget", json!({"path": ""}), &mut t.ws)
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    // Préférence du poste : jamais offerte aux agents MCP.
    assert!(prefs::INTERFACE_ONLY.contains(&"recent.forget"));
    assert!(!prefs::INTERFACE_ONLY.contains(&"recent.list"));
}

#[test]
fn req06_vignette_dans_l_archive_et_les_recents() {
    let mut t = T::new("vignette");
    let doc = t.run("project.new", json!({"name": "Plan"}))["doc"].clone();
    let level = t.run("level.list", json!({ "doc": doc }))["levels"][0]["level_id"].clone();
    t.run(
        "wall.create",
        json!({"doc": doc, "level_id": level, "closed": true,
               "points": [[0, 0], [6000, 0], [6000, 4000], [0, 4000]]}),
    );
    let path = t.path("plan.plancraft");
    let started = std::time::Instant::now();
    t.run("project.save", json!({"doc": doc, "path": path}));
    let took = started.elapsed();
    // Piège connu : la vignette ne ralentit pas l'enregistrement (mesure large en debug).
    assert!(took.as_millis() < 2000, "{took:?}");

    // Dans l'archive.
    let bytes = std::fs::read(&path).unwrap();
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut png = Vec::new();
    std::io::Read::read_to_end(&mut zip.by_name("thumbnail.png").unwrap(), &mut png).unwrap();
    let size = |png: &[u8]| {
        let d = png::Decoder::new(std::io::Cursor::new(png.to_vec()));
        let r = d.read_info().unwrap();
        (r.info().width, r.info().height)
    };
    assert_eq!(size(&png), (256, 192));
    // Le plan est dessiné : pixels de murs (sombres) présents.
    let mut r = png::Decoder::new(std::io::Cursor::new(png.clone()))
        .read_info()
        .unwrap();
    let mut buf = vec![0; r.output_buffer_size().unwrap()];
    r.next_frame(&mut buf).unwrap();
    assert!(buf.chunks(4).any(|p| p[0] < 80 && p[3] == 255));

    // Dans les récents.
    let items = t.recents();
    let b64 = items[0]["thumbnail"].as_str().unwrap();
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(b64)
        .unwrap();
    assert_eq!(decoded, png);

    // Réouverture : la vignette de l'archive reste celle des récents ; le projet est intact.
    t.run("project.close", json!({ "doc": doc }));
    t.run("recent.forget", json!({ "path": path }));
    let doc = t.run("project.open", json!({ "path": path }))["doc"].clone();
    assert_eq!(t.recents()[0]["thumbnail"].as_str(), Some(b64));
    let walls = t.run("wall.list", json!({"doc": doc, "level_id": level}));
    assert_eq!(walls["walls"].as_array().unwrap().len(), 4);
}

#[test]
fn req11_niveaux_avec_cave() {
    let mut t = T::new("niveaux");
    let doc = t.run(
        "project.new",
        json!({"name": "Essai", "levels": {"count": 2, "basement": true}}),
    )["doc"]
        .clone();
    let levels = t.run("level.list", json!({ "doc": doc }))["levels"]
        .as_array()
        .unwrap()
        .clone();
    let names: Vec<&str> = levels.iter().map(|l| l["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["Cave", "RDC", "R+1"]);
    let kinds: Vec<&str> = levels.iter().map(|l| l["kind"].as_str().unwrap()).collect();
    assert_eq!(kinds, ["cellar", "ground_floor", "storey"]);
    assert_eq!(levels[0]["elevation"], -2700.0);
    assert_eq!(levels[2]["elevation"], 2700.0);

    // Un seul niveau par défaut, contrat d'origine inchangé.
    let doc = t.run("project.new", json!({"name": "Seul"}))["doc"].clone();
    let one = t.run("level.list", json!({ "doc": doc }));
    assert_eq!(one["levels"].as_array().unwrap().len(), 1);

    // Bornes : 0 ou 6 niveaux refusés.
    for count in [0, 6] {
        let e = t
            .reg
            .execute(
                "project.new",
                json!({"name": "X", "levels": {"count": count, "basement": false}}),
                &mut t.ws,
            )
            .unwrap_err();
        assert_eq!(e.code, "invalid_input", "{count}");
    }

    // Projet anglais : noms dans la langue des documents.
    let doc = t.run(
        "project.new",
        json!({"name": "House", "country": "GB", "levels": {"count": 3, "basement": true}}),
    )["doc"]
        .clone();
    let levels = t.run("level.list", json!({ "doc": doc }))["levels"].clone();
    let names: Vec<&str> = levels
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Cellar", "RDC", "Floor 1", "Floor 2"]);
}

#[test]
fn req08_unites_d_affichage() {
    let mut t = T::new("unites");
    let doc = t.run(
        "project.new",
        json!({"name": "Essai", "country": "BE", "units": {"length": "meter"}}),
    )["doc"]
        .clone();
    let p = &t.ws.docs[doc.as_str().unwrap()].project;
    assert_eq!(
        serde_json::to_value(p.display_units).unwrap(),
        json!({"length": "meter", "area": "square_meter"})
    );
}
