//! Tests de la story S01.2 côté commandes (`project.open/save/close`, `asset.add/remove`).

use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use base64::Engine;
use plancraft_commands::fs::{io_error, write_atomic, write_atomic_with};
use plancraft_commands::{codes, i18n, registry, Env, IoError, Registry, Workspace};
use plancraft_model::sha256_hex;
use serde_json::{json, Value};

/// Instant fixe, aléa compté, vrais fichiers.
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
    fn read_file(&self, path: &str) -> Result<Vec<u8>, IoError> {
        std::fs::read(path).map_err(|e| io_error(path, &e))
    }
    fn write_file_atomic(&self, path: &str, bytes: &[u8]) -> Result<(), IoError> {
        write_atomic(Path::new(path), bytes).map_err(|e| io_error(path, &e))
    }
}

const PNG: &[u8] = b"\x89PNG\x0d\x0a\x1a\x0a\x00\x00\x00\x0dIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x00\x00\x00\x00:~\x9bU\x00\x00\x00\x0aIDATx\x9cc`\x00\x00\x00\x02\x00\x01H\xaf\xa4q\x00\x00\x00\x00IEND\xaeB`\x82";

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    dir: PathBuf,
}

impl T {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("plancraft-s012-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self {
            reg: registry(),
            ws: Workspace::new(Arc::new(TestEnv(AtomicU64::new(1)))),
            dir,
        }
    }
    fn run(&mut self, name: &str, input: Value) -> Value {
        self.reg
            .execute(name, input, &mut self.ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output
    }
    fn err(&mut self, name: &str, input: Value) -> plancraft_commands::CommandError {
        self.reg.execute(name, input, &mut self.ws).unwrap_err()
    }
    fn path(&self, f: &str) -> String {
        self.dir.join(f).to_string_lossy().into_owned()
    }
    /// Projet neuf avec une photo, enregistré ; renvoie (doc, chemin, asset_id).
    fn saved_with_photo(&mut self) -> (String, String, String) {
        let doc = self.run("project.new", json!({"name": "Essai"}))["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let photo = self.path("photo.png");
        std::fs::write(&photo, PNG).unwrap();
        let id = self.run(
            "asset.add",
            json!({"doc": doc, "path": photo, "media_type": "image/png", "name": "photo.png"}),
        )["asset_id"]
            .as_str()
            .unwrap()
            .to_owned();
        let path = self.path("maison.plancraft");
        self.run("project.save", json!({"doc": doc, "path": path}));
        (doc, path, id)
    }
}

impl Drop for T {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn zip_names(path: &str) -> Vec<String> {
    let z = zip::ZipArchive::new(Cursor::new(std::fs::read(path).unwrap())).unwrap();
    let mut n: Vec<String> = z.file_names().map(|n| n.unwrap().into_owned()).collect();
    n.sort();
    n
}

#[test]
fn req01_req02_req03_enregistrement() {
    let mut t = T::new("save");
    let (_, path, id) = t.saved_with_photo();
    assert_eq!(id, sha256_hex(PNG));
    assert_eq!(
        zip_names(&path),
        [
            format!("assets/{id}.png"),
            "history-base.json".into(),
            "history.jsonl".into(),
            "manifest.json".into(),
            "project.json".into(),
            // Vignette du plan pour l'écran d'accueil (S25.1/REQ-06).
            "thumbnail.png".into()
        ]
    );
    let mut z = zip::ZipArchive::new(Cursor::new(std::fs::read(&path).unwrap())).unwrap();
    let mut m = String::new();
    z.by_name("manifest.json")
        .unwrap()
        .read_to_string(&mut m)
        .unwrap();
    let m: Value = serde_json::from_str(&m).unwrap();
    assert!(m["application"].as_str().unwrap().starts_with("PlanCraft "));
    assert_eq!(m["saved_at"], "2026-12-07T13:45:00Z");
    assert_eq!(m["files"].as_array().unwrap().len(), 5);
}

#[test]
fn req04_req05_ouverture_et_identifiant() {
    let mut t = T::new("open");
    let (_, path, id) = t.saved_with_photo();
    let out = t.run("project.open", json!({"path": path}));
    let doc = out["doc"].as_str().unwrap();
    assert_eq!(doc, "doc-2");
    assert_eq!(out["warnings"], json!([]));
    assert_eq!(t.ws.docs[doc].project.name, "Essai");
    assert_eq!(t.ws.docs[doc].assets[&id].as_slice(), PNG);
    // REQ-05 : une commande sur un projet sans `doc` est refusée
    let e = t.err("project.save", json!({"path": t.path("x.plancraft")}));
    assert_eq!(e.code, codes::INVALID_INPUT);
    let e = t.err("asset.remove", json!({"asset_id": id}));
    assert_eq!(e.code, codes::INVALID_INPUT);
    // Enregistrer sans chemin réutilise celui du document
    assert_eq!(t.run("project.save", json!({"doc": doc}))["path"], path);
}

#[test]
fn req06_ecriture_sure() {
    let t = T::new("atomic");
    let target = t.dir.join("maison.plancraft");
    std::fs::write(&target, b"version precedente").unwrap();
    // Arrêt simulé juste avant le renommage : la cible est intacte, pas de fichier temporaire.
    let r = write_atomic_with(&target, b"nouvelle version", |_| {
        Err(std::io::Error::other("arrêt simulé"))
    });
    assert!(r.is_err());
    assert_eq!(std::fs::read(&target).unwrap(), b"version precedente");
    assert_eq!(
        std::fs::read_dir(&t.dir).unwrap().count(),
        1,
        "fichier temporaire laissé"
    );
    write_atomic(&target, b"nouvelle version").unwrap();
    assert_eq!(std::fs::read(&target).unwrap(), b"nouvelle version");
    assert_eq!(std::fs::read_dir(&t.dir).unwrap().count(), 1);
}

#[test]
fn req07_archive_corrompue() {
    let mut t = T::new("corrupt");
    let (_, path, _) = t.saved_with_photo();
    let mut bytes = std::fs::read(&path).unwrap();
    // Modifie un octet du contenu de la photo (stockée sans compression)
    let i = bytes.windows(4).position(|w| w == b"IDAT").unwrap();
    bytes[i] ^= 0x20;
    let bad = t.path("abime.plancraft");
    std::fs::write(&bad, bytes).unwrap();
    let e = t.err("project.open", json!({"path": bad}));
    assert_eq!(e.code, "file_corrupted");
    assert!(!e.message("fr").contains("{ $"));
    assert_eq!(
        t.err("project.open", json!({"path": t.path("absent.plancraft")}))
            .code,
        "file_not_found"
    );
}

#[test]
fn req08_ressource_absente_signalee() {
    let mut t = T::new("missing");
    let (_, path, id) = t.saved_with_photo();
    // Archive sans la photo : on réécrit le ZIP sans l'entrée assets/
    let src = std::fs::read(&path).unwrap();
    let mut z = zip::ZipArchive::new(Cursor::new(src)).unwrap();
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..z.len() {
        let f = z.by_index_raw(i).unwrap();
        if !f.name().unwrap().starts_with("assets/") {
            w.raw_copy_file(f).unwrap();
        }
    }
    let stripped = t.path("sans-photo.plancraft");
    std::fs::write(&stripped, w.finish().unwrap().into_inner()).unwrap();
    let out = t.run("project.open", json!({"path": stripped}));
    let warnings = out["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0]["code"], "asset_missing");
    assert_eq!(warnings[0]["params"]["asset_id"], json!(id));
    assert!(i18n::has_key(
        "fr",
        warnings[0]["message_key"].as_str().unwrap()
    ));
}

#[test]
fn req09_dedoublonnage() {
    let mut t = T::new("dedup");
    let (doc, path, id) = t.saved_with_photo();
    let b64 = base64::engine::general_purpose::STANDARD.encode(PNG);
    let out = t.run(
        "asset.add",
        json!({"doc": doc, "base64": b64, "media_type": "image/png"}),
    );
    assert_eq!(out["asset_id"], json!(id));
    assert_eq!(t.ws.docs[&doc].project.assets.len(), 1);
    t.run("project.save", json!({"doc": doc}));
    assert_eq!(
        zip_names(&path)
            .iter()
            .filter(|n| n.starts_with("assets/"))
            .count(),
        1
    );
}

#[test]
fn req10_ressource_retiree_non_enregistree_et_annulation() {
    let mut t = T::new("orphan");
    let (doc, path, id) = t.saved_with_photo();
    let out = t
        .reg
        .execute(
            "asset.remove",
            json!({"doc": doc, "asset_id": id}),
            &mut t.ws,
        )
        .unwrap();
    t.run("project.save", json!({"doc": doc}));
    assert!(zip_names(&path).iter().all(|n| !n.starts_with("assets/")));
    // Annulation du retrait : la ressource revient et se réenregistre
    t.reg.undo(&out.inverse.unwrap(), &mut t.ws).unwrap();
    assert_eq!(
        t.ws.docs[&doc].project.assets[&id].name.as_deref(),
        Some("photo.png")
    );
    t.run("project.save", json!({"doc": doc}));
    assert_eq!(
        zip_names(&path)
            .iter()
            .filter(|n| n.starts_with("assets/"))
            .count(),
        1
    );
    // Annulation d'un ajout : la référence disparaît
    let b64 = base64::engine::general_purpose::STANDARD.encode(b"<svg/>");
    let add = t
        .reg
        .execute(
            "asset.add",
            json!({"doc": doc, "base64": b64, "media_type": "image/svg+xml"}),
            &mut t.ws,
        )
        .unwrap();
    assert_eq!(t.ws.docs[&doc].project.assets.len(), 2);
    t.reg.undo(&add.inverse.unwrap(), &mut t.ws).unwrap();
    assert_eq!(t.ws.docs[&doc].project.assets.len(), 1);
    assert_eq!(
        t.err("asset.remove", json!({"doc": doc, "asset_id": "inconnu"}))
            .code,
        "asset_not_found"
    );
}

#[test]
fn req11_fermeture() {
    let mut t = T::new("close");
    let (doc, _, _) = t.saved_with_photo();
    assert_eq!(t.run("project.close", json!({"doc": doc})), json!({}));
    for (name, input) in [
        ("project.save", json!({"doc": doc})),
        ("project.close", json!({"doc": doc})),
        (
            "asset.add",
            json!({"doc": doc, "base64": "AA==", "media_type": "image/png"}),
        ),
    ] {
        let e = t.err(name, input);
        assert_eq!(
            (e.code.as_str(), e.path.as_str()),
            ("doc_not_found", "/doc"),
            "{name}"
        );
    }
}

#[test]
fn req12_taille_et_type() {
    let mut t = T::new("limits");
    let doc = t.run("project.new", json!({"name": "a"}))["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    t.ws.max_asset_bytes = 8; // limite réglée basse pour le test (200 Mio par défaut)
    let b64 = base64::engine::general_purpose::STANDARD.encode(PNG);
    let e = t.err(
        "asset.add",
        json!({"doc": doc, "base64": b64, "media_type": "image/png"}),
    );
    assert_eq!(e.code, "asset_too_large");
    assert!(t.ws.docs[&doc].project.assets.is_empty());
    let e = t.err(
        "asset.add",
        json!({"doc": doc, "base64": "AA==", "media_type": "application/x-msdownload"}),
    );
    assert_eq!(e.code, "unsupported_media_type");
    let e = t.err("asset.add", json!({"doc": doc, "media_type": "image/png"}));
    assert_eq!(e.code, codes::INVALID_INPUT);
    assert_eq!(
        plancraft_commands::project::DEFAULT_MAX_ASSET_BYTES,
        200 * 1024 * 1024
    );
}

#[test]
fn natures_et_traductions() {
    let reg = registry();
    let list = reg
        .execute(
            "command.list",
            json!({}),
            &mut Workspace::new(Arc::new(TestEnv(AtomicU64::new(1)))),
        )
        .unwrap()
        .output;
    let kind = |n: &str| {
        list["commands"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["name"] == n)
            .unwrap()["kind"]
            .clone()
    };
    for (n, k) in [
        ("project.open", "session"),
        ("project.save", "session"),
        ("project.close", "session"),
        ("asset.add", "write"),
        ("asset.remove", "write"),
    ] {
        assert_eq!(kind(n), k, "{n}");
    }
    for c in list["commands"].as_array().unwrap() {
        assert!(
            i18n::has_key("fr", c["summary_key"].as_str().unwrap()),
            "{}",
            c["name"]
        );
    }
}
