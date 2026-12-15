//! S12.4 : import DXF en fond vectoriel (REQ-06 à REQ-08), convertisseur DWG externe (REQ-09,
//! REQ-10), annulation.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::fs::{io_error, write_atomic};
use plancraft_commands::{registry, CommandError, Env, IoError, Registry, Workspace};
use plancraft_model::Underlay;
use serde_json::{json, Value};

/// Instant fixe, aléa compté, vrais fichiers ; sans convertisseur DWG.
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
    doc: String,
    level: String,
    dir: PathBuf,
}

impl T {
    fn with_env(name: &str, env: Arc<dyn Env>) -> Self {
        let dir =
            std::env::temp_dir().join(format!("plancraft-s124-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let reg = registry();
        let mut ws = Workspace::new(env);
        let doc = reg
            .execute("project.new", json!({"name": "Maison"}), &mut ws)
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let level = ws.docs[&doc].project.levels[0].id.to_string();
        Self {
            reg,
            ws,
            doc,
            level,
            dir,
        }
    }

    fn new(name: &str) -> Self {
        Self::with_env(name, Arc::new(TestEnv(AtomicU64::new(1))))
    }

    fn run(&mut self, name: &str, mut input: Value) -> Result<Value, CommandError> {
        if name != "io.dwg.convert" {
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

    fn err(&mut self, name: &str, input: Value) -> CommandError {
        self.run(name, input).expect_err("erreur attendue")
    }

    fn file(&self, name: &str, bytes: &[u8]) -> String {
        let p = self.dir.join(name);
        std::fs::write(&p, bytes).unwrap();
        p.display().to_string()
    }

    fn underlays(&self) -> Vec<Underlay> {
        self.ws.docs[&self.doc].project.levels[0].underlays.clone()
    }
}

/// DXF minimal : unités `$INSUNITS` `units`, calques `layers` (nom, couleur ; négative : éteint),
/// puis les entités données (texte DXF brut).
fn dxf(units: i32, layers: &[(&str, i32)], entities: &str) -> String {
    let mut s = format!(
        "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1027\n9\n$INSUNITS\n70\n{units}\n0\nENDSEC\n"
    );
    s.push_str("0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n70\n1\n");
    for (name, color) in layers {
        s.push_str(&format!(
            "0\nLAYER\n2\n{name}\n70\n0\n62\n{color}\n6\nContinuous\n"
        ));
    }
    s.push_str("0\nENDTAB\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");
    s.push_str(entities);
    s.push_str("0\nENDSEC\n0\nEOF\n");
    s
}

fn line(layer: &str, a: [f64; 2], b: [f64; 2]) -> String {
    format!(
        "0\nLINE\n8\n{layer}\n10\n{}\n20\n{}\n30\n0\n11\n{}\n21\n{}\n31\n0\n",
        a[0], a[1], b[0], b[1]
    )
}

/// Points d'un trait du fond, dans le repère du projet.
fn project_points(u: &Underlay, layer: usize, path: usize) -> Vec<[f64; 2]> {
    u.vector.as_ref().unwrap().layers[layer].paths[path]
        .points
        .iter()
        .map(|p| u.to_project(*p))
        .collect()
}

fn close(a: [f64; 2], b: [f64; 2]) -> bool {
    (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6
}

#[test]
fn s12_4_req06_import_en_fond_vectoriel() {
    let mut t = T::new("req06");
    let text = dxf(
        4,
        &[("MURS", 1), ("PORTES", 3)],
        &(line("MURS", [0.0, 0.0], [5000.0, 0.0])
            + &line("MURS", [5000.0, 0.0], [5000.0, 4000.0])
            + "0\nCIRCLE\n8\nPORTES\n10\n1000\n20\n1000\n30\n0\n40\n450\n"
            + "0\nTEXT\n8\nMURS\n10\n0\n20\n0\n40\n100\n1\nSalon\n"),
    );
    let path = t.file("plan.dxf", text.as_bytes());
    let out = t.ok("import.dxf", json!({"level_id": t.level, "path": path}));
    assert_eq!(out["entities"], 3);
    assert_eq!(out["skipped"], json!({"TEXT": 1}));
    assert_eq!(out["mm_per_unit"], 1.0);
    assert_eq!(
        out["layers"][0],
        json!({"name": "MURS", "visible": true, "paths": 2})
    );
    let u = &t.underlays()[0];
    assert_eq!(u.name.as_deref(), Some("plan.dxf"));
    assert!(u.page.is_none() && u.lines.is_empty());
    // Le dessin garde ses coordonnées : le mur de 5 m est sur l'axe x du projet.
    let pts = project_points(u, 0, 0);
    assert!(
        close(pts[0], [0.0, 0.0]) && close(pts[1], [5000.0, 0.0]),
        "{pts:?}"
    );
    assert_eq!(
        u.vector.as_ref().unwrap().layers[0].color.as_deref(),
        Some("#ff0000")
    );
    // Le DXF est une ressource du projet.
    let asset = &t.ws.docs[&t.doc].project.assets[&u.asset_id];
    assert_eq!(asset.media_type, "image/vnd.dxf");
    // Annuler retire le fond ; rétablir le remet à l'identique.
    let saved = u.clone();
    t.ok("history.undo", json!({}));
    assert!(t.underlays().is_empty());
    t.ok("history.redo", json!({}));
    assert_eq!(t.underlays(), vec![saved.clone()]);
    // Suppression puis annulation : le fond vectoriel revient tel quel (calques compris).
    t.ok(
        "underlay.update",
        json!({"underlay_id": saved.id, "layers": {"PORTES": false}, "offset": [10.0, 20.0]}),
    );
    let before = t.underlays()[0].clone();
    t.ok("underlay.delete", json!({"underlay_id": saved.id}));
    assert!(t.underlays().is_empty());
    t.ok("history.undo", json!({}));
    assert_eq!(t.underlays(), vec![before]);
    // Fichier illisible.
    let bad = t.file("bad.dxf", b"0\nSECTION\nxx\n");
    let e = t.err("import.dxf", json!({"level_id": t.level, "path": bad}));
    assert_eq!(e.code, "invalid_dxf");
    assert_eq!(e.path, "/path");
}

#[test]
fn s12_4_req07_unites_converties_en_mm() {
    let mut t = T::new("req07");
    // Dessin en mètres : un mur de 5 m.
    let text = dxf(6, &[("A", 7)], &line("A", [1.0, 2.0], [6.0, 2.0]));
    let path = t.file("m.dxf", text.as_bytes());
    let out = t.ok("import.dxf", json!({"level_id": t.level, "path": path}));
    assert_eq!(out["mm_per_unit"], 1000.0);
    let pts = project_points(&t.underlays()[0], 0, 0);
    assert!(
        close(pts[0], [1000.0, 2000.0]) && close(pts[1], [6000.0, 2000.0]),
        "{pts:?}"
    );
    // Sans unité déclarée : l'unité imposée (centimètres).
    let text = dxf(0, &[("A", 7)], &line("A", [0.0, 0.0], [500.0, 0.0]));
    let path = t.file("cm.dxf", text.as_bytes());
    let out = t.ok(
        "import.dxf",
        json!({"level_id": t.level, "path": path, "units": "cm"}),
    );
    assert_eq!(out["mm_per_unit"], 10.0);
    let pts = project_points(&t.underlays()[1], 0, 0);
    assert!(close(pts[1], [5000.0, 0.0]), "{pts:?}");
}

#[test]
fn s12_4_req08_cinq_calques_masquables() {
    let mut t = T::new("req08");
    let names = ["MURS", "COTES", "AXES", "MOBILIER", "TEXTES"];
    let layers: Vec<(&str, i32)> = names
        .iter()
        .enumerate()
        .map(|(i, n)| (*n, if i == 2 { -5 } else { i as i32 + 1 }))
        .collect();
    let entities: String = names
        .iter()
        .enumerate()
        .map(|(i, n)| line(n, [0.0, i as f64 * 100.0], [1000.0, i as f64 * 100.0]))
        .collect();
    let path = t.file("cinq.dxf", dxf(4, &layers, &entities).as_bytes());
    let out = t.ok("import.dxf", json!({"level_id": t.level, "path": path}));
    let got: Vec<(&str, bool)> = out["layers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| (l["name"].as_str().unwrap(), l["visible"].as_bool().unwrap()))
        .collect();
    // Les 5 calques gardés ; celui éteint dans le fichier arrive masqué.
    assert_eq!(
        got,
        [
            ("MURS", true),
            ("COTES", true),
            ("AXES", false),
            ("MOBILIER", true),
            ("TEXTES", true)
        ]
    );
    let id = t.underlays()[0].id;
    t.ok(
        "underlay.update",
        json!({"underlay_id": id, "layers": {"MURS": false, "AXES": true}}),
    );
    let vis = |t: &T| -> Vec<bool> {
        t.underlays()[0]
            .vector
            .as_ref()
            .unwrap()
            .layers
            .iter()
            .map(|l| l.visible)
            .collect()
    };
    assert_eq!(vis(&t), [false, true, true, true, true]);
    t.ok("history.undo", json!({}));
    assert_eq!(vis(&t), [true, true, false, true, true]);
    // Calque inconnu : rien ne change.
    let e = t.err(
        "underlay.update",
        json!({"underlay_id": id, "layers": {"MURS": false, "INCONNU": false}}),
    );
    assert_eq!(e.code, "underlay_layer_not_found");
    assert_eq!(e.params["layer"], "INCONNU");
    assert_eq!(vis(&t), [true, true, false, true, true]);
    // Masqués dès l'import.
    let out = t.ok(
        "import.dxf",
        json!({"level_id": t.level, "path": path, "hidden_layers": ["MURS"]}),
    );
    assert_eq!(out["layers"][0]["visible"], false);
    assert_eq!(out["layers"][2]["visible"], true);
}

#[test]
fn s12_4_req10_sans_convertisseur() {
    let mut t = T::new("req10");
    let path = t.file("plan.dwg", b"AC1032\0\0\0\0");
    let e = t.err("import.dxf", json!({"level_id": t.level, "path": path}));
    assert_eq!(e.code, "dwg_converter_missing");
    assert_eq!(e.params["variable"], "PLANCRAFT_DWG_CONVERTER");
    assert!(
        e.message("fr").contains("PLANCRAFT_DWG_CONVERTER"),
        "{}",
        e.message("fr")
    );
    assert!(t.underlays().is_empty());
    let out = t.dir.join("x.dxf").display().to_string();
    let e = t.err("io.dwg.convert", json!({"input": path, "output": out}));
    assert_eq!(e.code, "dwg_converter_missing");
}

/// Faux convertisseur : copie l'entrée vers la sortie et note son appel.
#[cfg(unix)]
fn fake_converter(dir: &Path, body: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let p = dir.join("convert.sh");
    std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    p
}

#[cfg(unix)]
#[test]
fn s12_4_req09_convertisseur_en_processus_separe() {
    use plancraft_commands::dxf::{run_converter, CadFormat};
    use plancraft_commands::project::SystemEnv;
    let dir = std::env::temp_dir().join(format!("plancraft-s124-conv-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let log = dir.join("calls.txt");
    let conv = fake_converter(
        &dir,
        &format!("echo \"$$ $1 $2\" >> {}\ncp \"$1\" \"$2\"", log.display()),
    );
    let env = SystemEnv::with_data_dir(dir.join("data")).with_dwg_converter(&conv);
    let mut t = T::with_env("req09", Arc::new(env));
    // Le « DWG » de test est un DXF : le faux convertisseur le recopie.
    let text = dxf(4, &[("A", 7)], &line("A", [0.0, 0.0], [5000.0, 0.0]));
    let path = t.file("plan.dwg", text.as_bytes());
    let out = t.ok("import.dxf", json!({"level_id": t.level, "path": path}));
    assert_eq!(out["entities"], 1);
    assert_eq!(t.underlays()[0].name.as_deref(), Some("plan.dxf"));
    // Appel en processus séparé : autre identifiant de processus, entrée et sortie temporaires.
    let calls = std::fs::read_to_string(&log).unwrap();
    let call: Vec<&str> = calls.lines().next().unwrap().split(' ').collect();
    assert_ne!(call[0], std::process::id().to_string());
    assert!(
        call[1].ends_with("input.dwg") && call[2].ends_with("output.dxf"),
        "{calls}"
    );
    // io.dwg.convert : DXF vers DWG.
    let out_path = t.dir.join("sortie.dwg").display().to_string();
    let dxf_path = t.file("source.dxf", text.as_bytes());
    let out = t.ok(
        "io.dwg.convert",
        json!({"input": dxf_path, "output": out_path}),
    );
    assert_eq!(out["bytes"], text.len() as u64);
    assert_eq!(std::fs::read_to_string(&out_path).unwrap(), text);
    // Échec, sortie absente, délai dépassé.
    let failing = fake_converter(&dir, "exit 3");
    let e = run_converter(
        &failing,
        b"x",
        CadFormat::Dxf,
        std::time::Duration::from_secs(5),
    )
    .unwrap_err();
    assert_eq!(
        (e.code.as_str(), &e.params["reason"]),
        ("dwg_conversion_failed", &json!("exit_status"))
    );
    assert_eq!(e.params["detail"], 3);
    let silent = fake_converter(&dir, "exit 0");
    let e = run_converter(
        &silent,
        b"x",
        CadFormat::Dxf,
        std::time::Duration::from_secs(5),
    )
    .unwrap_err();
    assert_eq!(e.params["reason"], "no_output");
    let slow = fake_converter(&dir, "sleep 5");
    let start = std::time::Instant::now();
    let e = run_converter(
        &slow,
        b"x",
        CadFormat::Dxf,
        std::time::Duration::from_millis(200),
    )
    .unwrap_err();
    assert_eq!(e.params["reason"], "timeout");
    assert!(start.elapsed() < std::time::Duration::from_secs(4));
    let _ = std::fs::remove_dir_all(&dir);
}
