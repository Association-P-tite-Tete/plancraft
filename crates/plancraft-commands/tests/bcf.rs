//! S12.11 : remarques et échanges BCF 3.0 (export, import d'un fichier d'un outil libre tiers,
//! point de vue, objet absent, aller-retour, annulation, version 2.1 refusée).

use plancraft_model::sha256_hex;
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
    // S14.17 : texte à lire et niveau à montrer.
    assert!(linked["text"].as_str().is_some_and(|t| !t.is_empty()));
    assert_eq!(
        linked["level_id"],
        json!(t.ws.docs[&t.doc].project.levels[0].id)
    );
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

/// Archive à une remarque, caméra et sélection données.
fn archive(position: &str, fov: &str, selection: &str, extra: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let (topic, vp) = (
        "7b1c5a52-0000-4000-8000-000000000001",
        "7b1c5a52-0000-4000-8000-000000000002",
    );
    let markup = format!(
        "<Markup><Topic Guid=\"{topic}\"><Title>Ici</Title>\
         <CreationDate>2026-12-27T10:00:00Z</CreationDate><CreationAuthor>Camille</CreationAuthor>\
         <Viewpoints><ViewPoint Guid=\"{vp}\"><Viewpoint>v.bcfv</Viewpoint><Snapshot>s.png</Snapshot></ViewPoint></Viewpoints>\
         </Topic></Markup>"
    );
    let [x, y, z]: [&str; 3] = position.split(' ').collect::<Vec<_>>().try_into().unwrap();
    let view = format!(
        "<VisualizationInfo><Components><Selection>{selection}</Selection></Components><PerspectiveCamera>\
         <CameraViewPoint><X>{x}</X><Y>{y}</Y><Z>{z}</Z></CameraViewPoint>\
         <CameraDirection><X>0</X><Y>0</Y><Z>-1</Z></CameraDirection>\
         <CameraUpVector><X>0</X><Y>1</Y><Z>0</Z></CameraUpVector>\
         <FieldOfView>{fov}</FieldOfView><AspectRatio>1</AspectRatio></PerspectiveCamera></VisualizationInfo>"
    );
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut put = |name: &str, bytes: &[u8]| {
        z.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        z.write_all(bytes).unwrap();
    };
    put("bcf.version", b"<Version VersionId=\"3.0\"/>");
    put(&format!("{topic}/v.bcfv"), view.as_bytes());
    put(&format!("{topic}/markup.bcf"), markup.as_bytes());
    for (name, bytes) in extra {
        put(name, bytes);
    }
    z.finish().unwrap().into_inner()
}

impl T {
    fn import(&mut self, bytes: Vec<u8>) -> Result<Value, CommandError> {
        self.files.0.lock().unwrap().insert("/x.bcf".into(), bytes);
        self.run("bcf.import", json!({"path": "/x.bcf"}))
    }
}

/// S14.17 : un nombre non fini rendrait le projet enregistré illisible.
#[test]
fn nombres_non_finis_refuses() {
    let mut t = T::new();
    for (position, fov) in [
        ("NaN 1 2", "60"),
        ("1 inf 2", "60"),
        ("1 1 -infinity", "60"),
        // Fini en mètres, plus en millimètres.
        ("1e308 1 2", "60"),
        ("1 1 2", "NaN"),
    ] {
        let e = t.import(archive(position, fov, "", &[])).unwrap_err();
        assert_eq!(e.code, "invalid_bcf", "{position} {fov}");
    }
    assert!(t.ws.docs[&t.doc].project.issues.is_empty());
    t.import(archive("1 1 2", "60", "", &[])).unwrap();
    t.ok("project.save", json!({"path": "/x.plancraft"}));
    t.ok("history.undo", json!({}));
    t.ok("history.redo", json!({}));
    let out = t
        .reg
        .execute("project.open", json!({"path": "/x.plancraft"}), &mut t.ws)
        .unwrap()
        .output;
    let doc = out["doc"].as_str().unwrap();
    assert_eq!(t.ws.docs[doc].project.issues.len(), 1);
}

/// S14.17 : une archive piégée est refusée sans remplir la mémoire ni la pile.
#[test]
fn archives_piegees_refusees() {
    let mut t = T::new();
    let deep = "<a>".repeat(400_000) + &"</a>".repeat(400_000);
    let wide = format!("<Markup>{}</Markup>", "<a/>".repeat(300_000));
    for (name, bytes) in [
        ("p/markup.bcf", deep.into_bytes()),
        ("l/markup.bcf", wide.into_bytes()),
        ("gros/markup.bcf", vec![b' '; 17 << 20]),
        ("photo.png", vec![0; 257 << 20]),
    ] {
        let e = t
            .import(archive("1 1 2", "60", "", &[(name, bytes)]))
            .unwrap_err();
        assert_eq!(e.code, "bcf_too_large", "{name}");
    }
    // Bornes de toute l'archive : fichiers permis un par un, mais trop nombreux.
    let markup = |n: usize| {
        let title = "<Title>A</Title><CreationDate>2026-12-01T10:00:00Z</CreationDate>\
             <CreationAuthor>b</CreationAuthor>";
        format!(
            "<Markup><Topic Guid=\"0190f5d0-0000-7000-8000-{n:012x}\">{title}{}</Topic></Markup>",
            "<a/>".repeat(100_000)
        )
        .into_bytes()
    };
    let e = t
        .import(archive(
            "1 1 2",
            "60",
            "",
            &[("a/markup.bcf", markup(1)), ("b/markup.bcf", markup(2))],
        ))
        .unwrap_err();
    assert_eq!(e.code, "bcf_too_large");
    let wall = ifc_guid(t.walls[0].parse().unwrap());
    let selection = |n: usize| format!("<Component IfcGuid=\"{wall}\"/>").repeat(n);
    let e = t
        .import(archive("1 1 2", "60", &selection(50_001), &[]))
        .unwrap_err();
    assert_eq!(e.code, "bcf_too_large");
    assert!(t.ws.docs[&t.doc].project.issues.is_empty());
}

/// Capture reçue d'un tiers : sans ses métadonnées ; démesurée, elle est laissée de côté et la
/// remarque reste.
#[test]
fn capture_nettoyee_ou_laissee() {
    use plancraft_io::underlay::{encode_image, oversized, Kind, Raster};
    let one = Raster {
        width: 1,
        height: 1,
        rgba: vec![255; 4],
    };
    let mut dirty = encode_image(&one, Kind::Png);
    let clean = sha256_hex(&dirty);
    dirty.extend(b"12 rue des Lilas");
    let name = "7b1c5a52-0000-4000-8000-000000000001/s.png";
    for (bytes, kept) in [(dirty, Some(clean)), (oversized(Kind::Png), None)] {
        let mut t = T::new();
        let out = t
            .import(archive("1 1 2", "60", "", &[(name, bytes)]))
            .unwrap();
        assert_eq!(out["skipped_snapshots"], usize::from(kept.is_none()));
        let p = &t.ws.docs[&t.doc].project;
        let shot = &p.issues[0].viewpoints[0].snapshot_asset_id;
        assert_eq!(*shot, kept);
        assert_eq!(p.assets.keys().next().cloned(), kept);
    }
}

/// S14.17 : un objet cité des milliers de fois n'est lié qu'une fois, sans figer la page.
#[test]
fn objet_cite_des_milliers_de_fois() {
    let mut t = T::new();
    let wall = ifc_guid(t.walls[0].parse().unwrap());
    let mut selection = format!("<Component IfcGuid=\"{wall}\"/>").repeat(20_000);
    for n in 0..20_000_u64 {
        let id: plancraft_model::ProjectId =
            format!("0190f5d0-0000-7000-8000-{n:012x}").parse().unwrap();
        selection.push_str(&format!("<Component IfcGuid=\"{}\"/>", ifc_guid(id)));
    }
    let start = std::time::Instant::now();
    let out = t.import(archive("1 1 2", "60", &selection, &[])).unwrap();
    assert_eq!(out["linked"], 1);
    assert_eq!(out["warnings"].as_array().unwrap().len(), 20_000);
    let i = t.ok("issue.list", json!({}))["issues"][0].clone();
    assert_eq!(i["object_ids"], json!([t.walls[0]]));
    let opened = t.ok("issue.open", json!({ "issue_id": i["issue_id"] }));
    assert_eq!(opened["object_ids"], json!([t.walls[0]]));
    assert_eq!(
        t.ok("selection.get", json!({}))["object_ids"],
        json!([t.walls[0]])
    );
    // Borne large, pour une machine chargée : une recherche par GlobalId la dépasserait de loin.
    assert!(start.elapsed().as_secs() < 60, "{:?}", start.elapsed());
}

/// S14.17 : remarque sans objet, rattachée au niveau qu'elle désigne même si un autre niveau est
/// à la même altitude, avec l'endroit visé.
#[test]
fn remarque_sans_objet() {
    let mut t = T::new();
    let base = t.ws.docs[&t.doc].project.levels[0].clone();
    let mut twin = base.clone();
    twin.id = "0190f5d0-0000-7000-8000-0000000000aa".parse().unwrap();
    twin.walls.clear();
    let p = &mut t.ws.docs.get_mut(&t.doc).unwrap().project;
    p.levels.insert(0, twin.clone());
    for id in [base.id, twin.id] {
        let guid = plancraft_commands::issue::ifc_guid(id);
        let selection = format!("<Component IfcGuid=\"{guid}\"/>");
        let out = t
            .import(archive("1.5 -2 2.4", "90", &selection, &[]))
            .unwrap();
        assert_eq!(out["warnings"], json!([]), "{out}");
        let i = t.ok("issue.list", json!({}))["issues"][0].clone();
        assert_eq!(i["level_id"], json!(id));
        assert_eq!(
            (&i["object_ids"], &i["missing_guids"]),
            (&json!([]), &json!([]))
        );
        assert_eq!(i["point"], json!([1500.0, -2000.0]));
        let open = t.ok("issue.open", json!({"issue_id": i["issue_id"]}));
        assert_eq!(open["missing_guids"], json!([]));
        t.ok("history.undo", json!({}));
    }
    let fit = t.ok(
        "view.fit",
        json!({"view_id": "plan", "point": [1500.0, -2000.0]}),
    );
    assert_eq!(fit["bbox"], json!([-1500.0, -5000.0, 4500.0, 1000.0]));
}

/// GlobalId du premier mur du projet de test (sert à produire le fichier tiers).
#[test]
fn guid_du_mur_de_test() {
    let t = T::new();
    assert_eq!(t.guid(0), "01eb309s1m080000000003");
}
