//! S13.1 : décalque assisté (segments détectés, candidats murs, cotes lues, comparaison,
//! appariement, fond non calé).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::fs::{io_error, write_atomic};
use plancraft_commands::{registry, CommandError, Env, IoError, Registry, Workspace};
use plancraft_io::underlay::{encode_image, minimal_pdf, minimal_pdf_with_font, Kind, Raster};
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
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("plancraft-s131-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = new_doc(&reg, &mut ws);
        let level = ws.docs[&doc].project.levels[0].id.to_string();
        Self {
            reg,
            ws,
            doc,
            level,
            dir,
        }
    }

    fn run_on(&mut self, doc: &str, name: &str, mut input: Value) -> Result<Value, CommandError> {
        input["doc"] = doc.into();
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }

    fn run(&mut self, name: &str, input: Value) -> Result<Value, CommandError> {
        let doc = self.doc.clone();
        self.run_on(&doc, name, input)
    }

    fn file(&self, name: &str, bytes: &[u8]) -> String {
        let p = self.dir.join(name);
        std::fs::write(&p, bytes).unwrap();
        p.to_string_lossy().into_owned()
    }

    fn import(&mut self, name: &str, bytes: &[u8]) -> String {
        let path = self.file(name, bytes);
        let level = self.level.clone();
        self.run("underlay.import", json!({"level_id": level, "path": path}))
            .unwrap()["underlay_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }
}

fn new_doc(reg: &Registry<Workspace>, ws: &mut Workspace) -> String {
    reg.execute("project.new", json!({"name": "Maison"}), ws)
        .unwrap()
        .output["doc"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// Image blanche `w × h` où `dark(x, y)` est noir.
fn png(w: u32, h: u32, dark: impl Fn(u32, u32) -> bool) -> Vec<u8> {
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let v = if dark(x, y) { 0 } else { 255 };
            rgba.extend_from_slice(&[v, v, v, 255]);
        }
    }
    encode_image(
        &Raster {
            width: w,
            height: h,
            rgba,
        },
        Kind::Png,
    )
}

/// Contour de rectangle `[x0, x1] × [y0, y1]` tracé d'un trait de `t` pixels.
fn on_outline(x: u32, y: u32, x0: u32, y0: u32, x1: u32, y1: u32, t: u32) -> bool {
    let inside = x >= x0 && x < x1 + t && y >= y0 && y < y1 + t;
    inside && (y < y0 + t || y >= y1 || x < x0 + t || x >= x1)
}

/// Plan d'un rectangle 10 × 8 m de murs de 200, au trait, à 20 mm par pixel.
fn rectangle_plan() -> Vec<u8> {
    png(620, 520, |x, y| {
        on_outline(x, y, 50, 50, 550, 450, 2) || on_outline(x, y, 60, 60, 540, 440, 2)
    })
}

fn calibrate_20mm(t: &mut T, id: &str) {
    // 500 pixels = 10 m, horizontaux.
    t.run(
        "underlay.calibrate",
        json!({"underlay_id": id, "p1_px": [50.0, 50.0], "p2_px": [550.0, 50.0],
               "distance_mm": 10000.0, "angle_deg": 0.0,
               "anchor": {"px": [50.0, 450.0], "at": [0.0, 0.0]}}),
    )
    .unwrap();
}

#[test]
fn req01_req02_segments_et_candidats_murs() {
    let mut t = T::new("req01");
    let id = t.import("plan.png", &rectangle_plan());
    calibrate_20mm(&mut t, &id);
    let out = t
        .run("underlay.detect_lines", json!({"underlay_id": id}))
        .unwrap();
    assert_eq!(out["source"], "raster");
    let segs = out["segments"].as_array().unwrap();
    assert_eq!(segs.len(), 8, "{out:#}");
    assert!(segs.iter().all(|s| s["kind"] == "stroke"));
    // Faces extérieures en x = 0 ou 10 000, y = 0 ou 8 000 (à 1 pixel près).
    let near = |v: f64, targets: &[f64]| targets.iter().any(|t| (v - t).abs() <= 25.0);
    let mut outer = 0;
    for s in segs {
        let (a, b) = (&s["a"], &s["b"]);
        let (ax, ay, bx, by) = (
            a[0].as_f64().unwrap(),
            a[1].as_f64().unwrap(),
            b[0].as_f64().unwrap(),
            b[1].as_f64().unwrap(),
        );
        if (near(ax, &[0.0, 10000.0]) && near(bx, &[0.0, 10000.0]) && (ax - bx).abs() < 25.0)
            || (near(ay, &[0.0, 8000.0]) && near(by, &[0.0, 8000.0]) && (ay - by).abs() < 25.0)
        {
            outer += 1;
        }
        assert!(s["confidence"].as_f64().unwrap() > 0.5, "{s}");
    }
    assert_eq!(outer, 4, "faces extérieures : {out:#}");

    let walls = out["wall_candidates"].as_array().unwrap();
    assert_eq!(walls.len(), 4, "{out:#}");
    for w in walls {
        let th = w["thickness_mm"].as_f64().unwrap();
        assert!((th - 200.0).abs() <= 10.0, "{w}");
    }
    // Axes joints aux coins : rectangle d'axe 9 800 × 7 800 (à 2 pixels près).
    let xs: Vec<f64> = walls
        .iter()
        .flat_map(|w| {
            [
                w["axis"][0][0].as_f64().unwrap(),
                w["axis"][1][0].as_f64().unwrap(),
            ]
        })
        .collect();
    let span =
        xs.iter().cloned().fold(f64::MIN, f64::max) - xs.iter().cloned().fold(f64::MAX, f64::min);
    assert!((span - 9800.0).abs() <= 40.0, "{span}");

    // Longueur minimale : tout filtré au-delà de 20 m.
    let out = t
        .run(
            "underlay.detect_lines",
            json!({"underlay_id": id, "min_length_mm": 20000.0}),
        )
        .unwrap();
    assert!(out["segments"].as_array().unwrap().is_empty());
}

#[test]
fn req01_traits_vectoriels_d_un_pdf() {
    let mut t = T::new("vector");
    // Rectangle 100 × 80 pt et rectangle intérieur décalé de 2 pt : un point = 100 mm.
    let pdf = minimal_pdf(&[([200.0, 200.0], "10 10 100 80 re S 12 12 96 76 re S")]);
    let id = t.import("plan.pdf", &pdf);
    let k = plancraft_io::underlay::pdf_px_per_pt();
    t.run(
        "underlay.calibrate",
        json!({"underlay_id": id, "p1_px": [0.0, 0.0], "p2_px": [k, 0.0], "distance_mm": 100.0}),
    )
    .unwrap();
    let out = t
        .run(
            "underlay.detect_lines",
            json!({"underlay_id": id, "angle_snap_deg": 90.0}),
        )
        .unwrap();
    assert_eq!(out["source"], "vector");
    assert_eq!(out["segments"].as_array().unwrap().len(), 8, "{out:#}");
    let walls = out["wall_candidates"].as_array().unwrap();
    assert_eq!(walls.len(), 4, "{out:#}");
    for w in walls {
        assert!(
            (w["thickness_mm"].as_f64().unwrap() - 200.0).abs() < 0.5,
            "{w}"
        );
        assert_eq!(w["confidence"], 1.0);
    }
}

#[test]
fn req10_fond_non_cale_refuse() {
    let mut t = T::new("req10");
    let id = t.import("plan.png", &rectangle_plan());
    let e = t
        .run("underlay.detect_lines", json!({"underlay_id": id}))
        .unwrap_err();
    assert_eq!(e.code, "underlay_not_calibrated");
    // Calé puis calage annulé : de nouveau refusé.
    calibrate_20mm(&mut t, &id);
    assert!(t
        .run("underlay.detect_lines", json!({"underlay_id": id}))
        .is_ok());
    let doc = t.doc.clone();
    t.reg
        .execute("history.undo", json!({"doc": doc}), &mut t.ws)
        .unwrap();
    let e = t
        .run("underlay.detect_lines", json!({"underlay_id": id}))
        .unwrap_err();
    assert_eq!(e.code, "underlay_not_calibrated");
    // Échelle donnée à l'import : calé.
    let path = t.file("plan2.png", &rectangle_plan());
    let level = t.level.clone();
    let id2 = t
        .run(
            "underlay.import",
            json!({"level_id": level, "path": path, "mm_per_px": 20.0}),
        )
        .unwrap()["underlay_id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(t
        .run("underlay.detect_lines", json!({"underlay_id": id2}))
        .is_ok());
    let e = t
        .run(
            "underlay.detect_lines",
            json!({"underlay_id": "00000000-0000-7000-8000-000000000000"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "underlay_not_found");
}

#[test]
fn req03_cotes_d_un_pdf_vectoriel() {
    let mut t = T::new("req03");
    let pdf = minimal_pdf_with_font(&[(
        [300.0, 200.0],
        "0 0 m 200 0 l S BT /F1 10 Tf 80 110 Td (4,25) Tj ET \
         BT /F1 10 Tf 20 30 Td (Chambre) Tj ET BT /F1 8 Tf 0 1 -1 0 250 50 Tm (315) Tj ET",
    )]);
    let id = t.import("plan.pdf", &pdf);
    let out = t
        .run("underlay.read_dimensions", json!({"underlay_id": id}))
        .unwrap();
    let dims = out["dimensions"].as_array().unwrap();
    assert_eq!(
        dims.len(),
        2,
        "le mot « Chambre » n'est pas une cote : {out:#}"
    );
    let d = &dims[0];
    assert_eq!(d["text"], "4,25");
    assert_eq!(d["value_mm"], 4250.0);
    let k = plancraft_io::underlay::pdf_px_per_pt();
    // Ligne de base à 110 pt du bas de la page de 200 pt.
    assert!(
        (d["position_px"][1].as_f64().unwrap() - 90.0 * k).abs() < 1.0,
        "{d}"
    );
    assert_eq!(d["angle_deg"], 0.0);
    // Entier sans unité : texte rendu, valeur ambiguë absente.
    assert_eq!(dims[1]["text"], "315");
    assert!(dims[1].get("value_mm").is_none());
    assert_eq!(dims[1]["angle_deg"], 90.0);

    // Image : pas de texte vectoriel.
    let img = t.import("plan.png", &rectangle_plan());
    let e = t
        .run("underlay.read_dimensions", json!({"underlay_id": img}))
        .unwrap_err();
    assert_eq!(e.code, "underlay_not_vector");
}

/// Projet de 4 murs (rectangle 6 × 4 m) décalé de `dx`, avec une porte et une fenêtre ;
/// `skip` murs omis à la fin.
fn house(t: &mut T, doc: &str, dx: f64, skip: usize) -> Vec<String> {
    let level = t.ws.docs[doc].project.levels[0].id.to_string();
    let pts = [[0.0, 0.0], [6000.0, 0.0], [6000.0, 4000.0], [0.0, 4000.0]];
    let mut ids = Vec::new();
    for i in 0..(4 - skip) {
        let (a, b) = (pts[i], pts[(i + 1) % 4]);
        let out = t
            .run_on(
                doc,
                "wall.create",
                json!({"level_id": level, "points": [[a[0] + dx, a[1]], [b[0] + dx, b[1]]],
                       "thickness": 200.0}),
            )
            .unwrap();
        ids.push(out["wall_ids"][0].as_str().unwrap().to_owned());
    }
    t.run_on(
        doc,
        "door.place",
        json!({"wall_id": ids[0], "offset": 1000.0, "width": 900.0, "height": 2150.0, "kind": "swing"}),
    )
    .unwrap();
    t.run_on(
        doc,
        "window.place",
        json!({"wall_id": ids[1], "offset": 1500.0, "width": 1200.0, "height": 1250.0, "kind": "double"}),
    )
    .unwrap();
    ids
}

fn save(t: &mut T, doc: &str, name: &str) -> String {
    let path = t.dir.join(name).to_string_lossy().into_owned();
    t.run_on(doc, "project.save", json!({"path": path}))
        .unwrap();
    path
}

#[test]
fn req04_ecart_de_position() {
    let mut t = T::new("req04");
    let reference = new_doc(&t.reg, &mut t.ws);
    house(&mut t, &reference, 0.0, 0);
    let path = save(&mut t, &reference, "reference.plancraft");
    let doc = t.doc.clone();
    house(&mut t, &doc, 15.0, 0);
    let out = t
        .run("model.compare", json!({"reference_path": path}))
        .unwrap();
    let pairs = out["pairs"].as_array().unwrap();
    assert_eq!(pairs.len(), 6, "{out:#}");
    for p in pairs {
        assert!(
            (p["max_deviation_mm"].as_f64().unwrap() - 15.0).abs() < 1e-6,
            "{p}"
        );
    }
    assert_eq!(pairs.iter().filter(|p| p["kind"] == "wall").count(), 4);
    assert_eq!(out["max_deviation_mm"], 15.0);
    assert!(out["unmatched"]["ours"].as_array().unwrap().is_empty());
    assert!(out["unmatched"]["reference"].as_array().unwrap().is_empty());

    // Lecture d'un project.json et niveau précis.
    let json_path = t.file(
        "reference.json",
        &plancraft_model::write_project(&t.ws.docs[&reference].project),
    );
    let level = t.level.clone();
    let out = t
        .run(
            "model.compare",
            json!({"reference_path": json_path, "level_id": level}),
        )
        .unwrap();
    assert_eq!(out["max_deviation_mm"], 15.0);
}

#[test]
fn req05_element_sans_correspondant() {
    let mut t = T::new("req05");
    let reference = new_doc(&t.reg, &mut t.ws);
    let ref_ids = house(&mut t, &reference, 0.0, 0);
    let path = save(&mut t, &reference, "reference.plancraft");
    let doc = t.doc.clone();
    house(&mut t, &doc, 0.0, 1);
    let out = t
        .run("model.compare", json!({"reference_path": path}))
        .unwrap();
    assert_eq!(
        out["unmatched"]["reference"],
        json!([ref_ids[3]]),
        "{out:#}"
    );
    assert!(out["unmatched"]["ours"].as_array().unwrap().is_empty());
    assert_eq!(out["max_deviation_mm"], 0.0);

    let e = t
        .run(
            "model.compare",
            json!({"reference_path": t.dir.join("absent.plancraft").to_string_lossy()}),
        )
        .unwrap_err();
    assert_eq!(e.code, "file_not_found");
    let bad = t.file("bad.plancraft", b"PK pas une archive");
    let e = t
        .run("model.compare", json!({"reference_path": bad}))
        .unwrap_err();
    assert_eq!(e.code, "file_corrupted");
}

#[test]
fn calage_annule_par_suppression_et_restauration() {
    let mut t = T::new("restore");
    let id = t.import("plan.png", &rectangle_plan());
    calibrate_20mm(&mut t, &id);
    t.run("underlay.delete", json!({"underlay_id": id}))
        .unwrap();
    let doc = t.doc.clone();
    t.reg
        .execute("history.undo", json!({"doc": doc}), &mut t.ws)
        .unwrap();
    let u = &t.ws.docs[&t.doc].project.levels[0].underlays[0];
    assert!(u.calibrated, "suppression annulée : calage gardé");
}
