//! S25.9 : `file.open_any` ouvre ou importe selon le format reconnu (REQ-04, REQ-05, REQ-06,
//! REQ-08, REQ-09).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::fs::{io_error, write_atomic};
use plancraft_commands::{registry, Env, IoError, Registry, Workspace};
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

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    dir: PathBuf,
}

impl T {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("plancraft-s259-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self {
            reg: registry(),
            ws: Workspace::new(Arc::new(TestEnv(AtomicU64::new(1)))),
            dir,
        }
    }

    fn run(&mut self, name: &str, input: Value) -> Result<Value, plancraft_commands::CommandError> {
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }

    fn ok(&mut self, name: &str, input: Value) -> Value {
        self.run(name, input.clone())
            .unwrap_or_else(|e| panic!("{name} {input} : {e:?}"))
    }

    /// Copie un fichier du corpus sous un autre nom.
    fn copy(&self, rel: &str, as_name: &str) -> String {
        let src = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/corpus")
            .join(rel);
        let dst = self.dir.join(as_name);
        std::fs::copy(&src, &dst).unwrap();
        dst.to_string_lossy().into_owned()
    }

    fn new_doc(&mut self) -> String {
        self.ok("project.new", json!({"name": "Maison"}))["doc"]
            .as_str()
            .unwrap()
            .to_owned()
    }
}

#[test]
fn req05_dxf_importe_dans_le_projet_ouvert() {
    let mut t = T::new("dxf");
    let doc = t.new_doc();
    let path = t.copy("dxf/ezdxf-small-r14.dxf", "plan.dxf");
    let out = t.ok("file.open_any", json!({"path": path, "doc": doc}));
    assert_eq!(out["action"], "imported");
    assert_eq!(out["command"], "import.dxf");
    assert_eq!(out["format_id"], "dxf");
    assert_eq!(out["doc"], doc.as_str());
    assert!(out.get("created").is_none());
    assert_eq!(t.ws.docs[&doc].project.levels[0].underlays.len(), 1);
    // Annulation : celle de l'import (l'appel est enregistré dans l'historique).
    t.ok("history.undo", json!({"doc": doc}));
    assert!(t.ws.docs[&doc].project.levels[0].underlays.is_empty());
}

#[test]
fn req06_dxf_renomme_en_txt() {
    let mut t = T::new("txt");
    let doc = t.new_doc();
    let path = t.copy("dxf/ezdxf-dxflib.dxf", "releve.txt");
    let out = t.ok("file.open_any", json!({"path": path, "doc": doc}));
    assert_eq!(out["format_id"], "dxf");
    assert_eq!(out["command"], "import.dxf");
}

#[test]
fn req08_image_en_calque_et_projet_cree_sans_projet() {
    let mut t = T::new("img");
    let path = t.copy("pdf_underlay/imagemagick-plan.png", "Rez-de-chaussée.png");
    let out = t.ok("file.open_any", json!({"path": path}));
    assert_eq!(out["action"], "imported");
    assert_eq!(out["command"], "underlay.import");
    assert_eq!(out["created"], true);
    let doc = out["doc"].as_str().unwrap();
    assert_eq!(t.ws.docs[doc].project.name, "Rez-de-chaussée");
    assert_eq!(t.ws.docs[doc].project.levels[0].underlays.len(), 1);
}

#[test]
fn req04_projet_ouvert_une_seule_fois() {
    let mut t = T::new("plancraft");
    let path = t.copy("reference/appartement.plancraft", "appartement.plancraft");
    let first = t.ok("file.open_any", json!({"path": path}));
    assert_eq!(first["action"], "opened");
    assert_eq!(first["command"], "project.open");
    assert_eq!(first["format_id"], "plancraft");
    let again = t.ok("file.open_any", json!({"path": path}));
    assert_eq!(again["doc"], first["doc"]);
    assert_eq!(again["already_open"], true);
    assert_eq!(t.ws.docs.len(), 1);
}

#[test]
fn req09_format_inconnu_avec_le_nom() {
    let mut t = T::new("bruit");
    let path = t.dir.join("bruit.bin");
    let bytes: Vec<u8> = (0u32..2048)
        .map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8)
        .collect();
    std::fs::write(&path, bytes).unwrap();
    let e = t
        .run("file.open_any", json!({"path": path.to_string_lossy()}))
        .unwrap_err();
    assert_eq!(e.code, "format_unknown");
    assert_eq!(e.params["name"], "bruit.bin");
    assert!(t.ws.docs.is_empty(), "aucun projet créé");

    let e = t
        .run(
            "file.open_any",
            json!({"path": t.dir.join("absent.dxf").to_string_lossy()}),
        )
        .unwrap_err();
    assert_eq!(e.code, "file_not_found");
}

#[test]
fn format_reconnu_sans_lecture_livree() {
    let mut t = T::new("ifc");
    let path = t.dir.join("maison.ifc");
    std::fs::write(&path, "ISO-10303-21;\nHEADER;\nENDSEC;\n").unwrap();
    let e = t
        .run("file.open_any", json!({"path": path.to_string_lossy()}))
        .unwrap_err();
    assert_eq!(e.code, "format_not_supported");
    assert_eq!(e.params["format_id"], "ifc4_import");
}

/// S14.17/REQ-06 : un fichier de remarques déposé va dans le projet ouvert.
#[test]
fn remarques_bcf_dans_le_projet_ouvert() {
    let mut t = T::new("bcf");
    let doc = t.new_doc();
    let path = t.copy("bcf/plancraft-deux-remarques.bcf", "remarques.bcf");
    let out = t.ok("file.open_any", json!({"path": path, "doc": doc}));
    assert_eq!(out["command"], "bcf.import");
    assert_eq!(out["action"], "imported");
    assert_eq!(t.ws.docs[&doc].project.issues.len(), 2);
    // Le même fichier ouvert deux fois ne double rien.
    t.ok("file.open_any", json!({"path": path, "doc": doc}));
    assert_eq!(t.ws.docs[&doc].project.issues.len(), 2);
}
