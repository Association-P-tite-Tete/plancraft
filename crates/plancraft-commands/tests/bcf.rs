//! S12.11 : remarques et échanges BCF 3.0 (export, import d'un fichier d'un outil libre tiers,
//! point de vue, objet absent, aller-retour, annulation, version 2.1 refusée).

use std::collections::HashMap;
use std::io::{Cursor, Read, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use plancraft_commands::issue::ifc_guid;
use plancraft_commands::{registry, CommandError, Env, IoError, Registry, Workspace};
use serde_json::{json, Value};

/// Fichier écrit par une bibliothèque BCF libre tierce (`scripts/ci/check_bcf.py --make-fixture`).
const TIERS: &[u8] = include_bytes!("../../../tests/corpus/bcf/bcf-client-mur.bcf");

#[derive(Default)]
struct Files(Mutex<HashMap<String, Vec<u8>>>);

struct TestEnv {
    counter: AtomicU64,
    files: Arc<Files>,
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
            .0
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
    fn write_file_atomic(&self, path: &str, bytes: &[u8]) -> Result<(), IoError> {
        self.files
            .0
            .lock()
            .unwrap()
            .insert(path.to_owned(), bytes.to_vec());
        Ok(())
    }
}

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    files: Arc<Files>,
    doc: String,
    /// Murs créés : le premier a un GlobalId connu du fichier tiers.
    walls: Vec<String>,
}

impl T {
    fn new() -> Self {
        let files = Arc::new(Files::default());
        files
            .0
            .lock()
            .unwrap()
            .insert("/tiers.bcf".into(), TIERS.to_vec());
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv {
            counter: AtomicU64::new(1),
            files: files.clone(),
        }));
        let doc = reg
            .execute("project.new", json!({"name": "Maison"}), &mut ws)
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let mut t = Self {
            reg,
            ws,
            files,
            doc,
            walls: Vec::new(),
        };
        let level = t.ws.docs[&t.doc].project.levels[0].id.to_string();
        let out = t.ok(
            "wall.create",
            json!({"level_id": level, "points": [[0, 0], [5000, 0], [5000, 4000]], "thickness": 200}),
        );
        t.walls = out["wall_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|w| w.as_str().unwrap().to_owned())
            .collect();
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

    fn file(&self, path: &str) -> Vec<u8> {
        self.files.0.lock().unwrap()[path].clone()
    }

    fn guid(&self, k: usize) -> String {
        ifc_guid(self.walls[k].parse().unwrap())
    }
}

fn unzip(bytes: &[u8]) -> HashMap<String, String> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = HashMap::new();
    for k in 0..z.len() {
        let mut f = z.by_index(k).unwrap();
        let mut b = Vec::new();
        f.read_to_end(&mut b).unwrap();
        out.insert(
            f.name().unwrap().to_string(),
            String::from_utf8_lossy(&b).into_owned(),
        );
    }
    out
}

#[test]
fn req01_req02_export_bcf_3_0() {
    let mut t = T::new();
    let w0 = t.walls[0].clone();
    t.ok(
        "view.3d.set_camera",
        json!({"position": [-6000, -8000, 5000], "target": [2500, 2000, 1200]}),
    );
    let a = t.ok(
        "issue.create",
        json!({"title": "Linteau à reprendre", "object_ids": [w0], "comment": "Portée < 2 m & appui ?", "description": "Voir l'étude"}),
    );
    assert_eq!(a["ifc_guids"], json!([t.guid(0)]));
    t.ok("selection.set", json!({"object_ids": [t.walls[1]]}));
    t.ok("issue.create", json!({"title": "Hauteur sous plafond"}));
    let out = t.ok("bcf.export", json!({"path": "/r.bcf"}));
    assert_eq!(out["topics"], 2);
    let bytes = t.file("/r.bcf");
    let files = unzip(&bytes);
    assert!(files["bcf.version"].contains("VersionId=\"3.0\""));
    assert!(files.contains_key("extensions.xml"));
    let markups: Vec<&String> = files
        .iter()
        .filter(|(k, _)| k.ends_with("/markup.bcf"))
        .map(|(_, v)| v)
        .collect();
    assert_eq!(markups.len(), 2);
    let id = a["issue_id"].as_str().unwrap();
    let m = &files[&format!("{id}/markup.bcf")];
    assert!(m.contains("<Title>Linteau à reprendre</Title>"), "{m}");
    assert!(m.contains("Portée &lt; 2 m &amp; appui ?"), "{m}");
    // REQ-02 : le point de vue désigne le mur par son GlobalId IFC.
    let vp = files
        .iter()
        .find(|(k, _)| k.starts_with(id) && k.ends_with(".bcfv"))
        .unwrap()
        .1;
    assert!(
        vp.contains(&format!("<Component IfcGuid=\"{}\"/>", t.guid(0))),
        "{vp}"
    );
    assert!(vp.contains("<CameraViewPoint><X>-6</X><Y>-8</Y><Z>5</Z></CameraViewPoint>"));
    // Le même GlobalId que l'export IFC.
    t.ok("export.ifc", json!({"path": "/m.ifc"}));
    let ifc = String::from_utf8(t.file("/m.ifc")).unwrap();
    assert!(ifc.contains(&format!("IFCWALL('{}'", t.guid(0))));
    // Choix d'objets : seulement la remarque demandée.
    let out = t.ok("bcf.export", json!({"path": "/un.bcf", "topic_ids": [id]}));
    assert_eq!(out["topics"], 1);
    let e = t
        .run(
            "bcf.export",
            json!({"path": "/x.bcf", "topic_ids": ["0190f5d0-0000-7000-8000-000000000099"]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "issue_not_found");
    // Fichier de référence pour la validation XSD et la relecture tierce en CI.
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("plancraft-reference.bcf"), &bytes).unwrap();
}

#[test]
fn req03_req05_import_fichier_tiers() {
    let mut t = T::new();
    let out = t.ok("bcf.import", json!({"path": "/tiers.bcf"}));
    assert_eq!(out["topics"], 2, "{out}");
    assert_eq!(out["linked"], 1, "{out}");
    // REQ-05 : GlobalId inconnu : remarque gardée, avertissement.
    let w = out["warnings"].as_array().unwrap();
    assert_eq!(w.len(), 1, "{out}");
    assert_eq!(w[0]["code"], "object_not_found");
    assert_eq!(w[0]["ifc_guid"], "2O2Fr$t4X7Zf8NOew3FLOH");
    let list = t.ok("issue.list", json!({}));
    let issues = list["issues"].as_array().unwrap();
    assert_eq!(issues.len(), 2);
    let linked = issues
        .iter()
        .find(|i| i["title"] == "Fissure sur le mur")
        .unwrap();
    assert_eq!(linked["object_ids"], json!([t.walls[0]]));
    assert_eq!(linked["comments"], 1);
    let other = issues
        .iter()
        .find(|i| i["title"] == "Objet hors projet")
        .unwrap();
    assert_eq!(other["missing_guids"], json!(["2O2Fr$t4X7Zf8NOew3FLOH"]));
}

#[test]
fn req04_point_de_vue_ouvert() {
    let mut t = T::new();
    t.ok("bcf.import", json!({"path": "/tiers.bcf"}));
    let list = t.ok("issue.list", json!({}));
    let id = list["issues"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["title"] == "Fissure sur le mur")
        .unwrap()["issue_id"]
        .clone();
    let out = t.ok("issue.open", json!({"issue_id": id}));
    assert_eq!(out["camera"], true);
    assert_eq!(out["object_ids"], json!([t.walls[0]]));
    let v = t.ok("view.3d.get", json!({}));
    let pos = v["position"].as_array().unwrap();
    assert_eq!(v["auto"], false);
    assert!((v["fov_deg"].as_f64().unwrap() - 60.0).abs() < 1e-9);
    // Caméra du fichier tiers : (10 m, −5 m, 3 m).
    let p: Vec<f64> = pos.iter().map(|x| x.as_f64().unwrap()).collect();
    assert!(
        (p[0] - 10_000.0).abs() < 1e-6
            && (p[1] + 5_000.0).abs() < 1e-6
            && (p[2] - 3_000.0).abs() < 1e-6,
        "{v}"
    );
    let sel = t.ok("selection.get", json!({}));
    assert_eq!(sel["object_ids"], json!([t.walls[0]]));
    let e = t
        .run(
            "issue.open",
            json!({"issue_id": "0190f5d0-0000-7000-8000-000000000099"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "issue_not_found");
}

#[test]
fn req06_aller_retour() {
    let mut t = T::new();
    t.ok("bcf.import", json!({"path": "/tiers.bcf"}));
    let before = t.ws.docs[&t.doc].project.issues.clone();
    t.ok("bcf.export", json!({"path": "/aller.bcf"}));
    // Relu dans un projet neuf : sujets, commentaires, GlobalId et caméras identiques.
    let bytes = t.file("/aller.bcf");
    let mut u = T::new();
    u.files.0.lock().unwrap().insert("/aller.bcf".into(), bytes);
    u.ok("bcf.import", json!({"path": "/aller.bcf"}));
    let mut a = before;
    let mut b = u.ws.docs[&u.doc].project.issues.clone();
    a.sort_by_key(|i| i.id);
    b.sort_by_key(|i| i.id);
    assert_eq!(a, b);
    // La capture du fichier tiers est gardée comme ressource et réécrite.
    let snap = a
        .iter()
        .flat_map(|i| &i.viewpoints)
        .find_map(|v| v.snapshot_asset_id.clone())
        .expect("capture");
    assert!(u.ws.docs[&u.doc].assets.contains_key(&snap));
}

#[test]
fn req07_annulation() {
    let mut t = T::new();
    t.ok("issue.create", json!({"title": "Première"}));
    t.ok("bcf.import", json!({"path": "/tiers.bcf"}));
    assert_eq!(t.ws.docs[&t.doc].project.issues.len(), 3);
    t.ok("history.undo", json!({}));
    let issues = &t.ws.docs[&t.doc].project.issues;
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].title, "Première");
    t.ok("history.redo", json!({}));
    assert_eq!(t.ws.docs[&t.doc].project.issues.len(), 3);
    // Un second import du même fichier remplace les remarques de même GUID.
    t.ok("bcf.import", json!({"path": "/tiers.bcf"}));
    assert_eq!(t.ws.docs[&t.doc].project.issues.len(), 3);
}

/// Rétablir rend le signalement d'origine : mêmes identifiants, même date (#712).
#[test]
fn signalement_retabli_a_l_identique() {
    let mut t = T::new();
    let out = t.ok("issue.create", json!({"title": "Fissure"}));
    let made = t.ws.docs[&t.doc].project.issues.clone();
    assert_eq!(out["issue_id"], json!(made[0].id));
    t.ok("history.undo", json!({}));
    assert!(t.ws.docs[&t.doc].project.issues.is_empty());
    t.ok("history.redo", json!({}));
    assert_eq!(t.ws.docs[&t.doc].project.issues, made);
    // Le même signalement ne se crée pas deux fois.
    let e = t
        .run(
            "issue.create",
            json!({"title": "Fissure", "issue": made[0]}),
        )
        .unwrap_err();
    assert_eq!(e.path, "/issue/id");
}

#[test]
fn versions_et_fichiers_refuses() {
    let mut t = T::new();
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    z.start_file("bcf.version", zip::write::SimpleFileOptions::default())
        .unwrap();
    z.write_all(b"<?xml version=\"1.0\"?><Version VersionId=\"2.1\"><DetailedVersion>2.1</DetailedVersion></Version>")
        .unwrap();
    let old = z.finish().unwrap().into_inner();
    t.files.0.lock().unwrap().insert("/old.bcf".into(), old);
    let e = t
        .run("bcf.import", json!({"path": "/old.bcf"}))
        .unwrap_err();
    assert_eq!(e.code, "unsupported_version");
    t.files
        .0
        .lock()
        .unwrap()
        .insert("/bad.bcf".into(), b"pas une archive".to_vec());
    let e = t
        .run("bcf.import", json!({"path": "/bad.bcf"}))
        .unwrap_err();
    assert_eq!(e.code, "invalid_bcf");
    let e = t
        .run("bcf.import", json!({"path": "/absent.bcf"}))
        .unwrap_err();
    assert_eq!(e.code, "file_not_found");
    assert!(t.ws.docs[&t.doc].project.issues.is_empty());
}

/// GlobalId du premier mur du projet de test (sert à produire le fichier tiers).
#[test]
fn guid_du_mur_de_test() {
    let t = T::new();
    assert_eq!(t.guid(0), "01eb309s1m080000000003");
}
