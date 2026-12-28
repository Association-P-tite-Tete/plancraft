//! S12.1 : calques de fond calés à l'échelle (import, formats, calage, orientation, ancre,
//! verrou, stockage, calage invalide, traits vectoriels, annulation).

use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::fs::{io_error, write_atomic};
use plancraft_commands::{registry, CommandError, Env, IoError, Registry, Workspace};
use plancraft_io::underlay::{encode_image, minimal_pdf, Kind, Raster};
use plancraft_model::Underlay;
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
    doc: String,
    level: String,
    dir: PathBuf,
}

/// Image grise `w × h`.
fn raster(w: u32, h: u32) -> Raster {
    Raster {
        width: w,
        height: h,
        rgba: [128, 128, 128, 255].repeat((w * h) as usize),
    }
}

impl T {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("plancraft-s121-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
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
        self.run(name, input).expect_err(name)
    }

    fn file(&self, name: &str, bytes: &[u8]) -> String {
        let p = self.dir.join(name);
        std::fs::write(&p, bytes).unwrap();
        p.to_string_lossy().into_owned()
    }

    /// Importe un fichier sous le niveau ; renvoie la sortie.
    fn import(&mut self, name: &str, bytes: &[u8], extra: Value) -> Value {
        let path = self.file(name, bytes);
        let mut input = json!({"level_id": self.level, "path": path});
        for (k, v) in extra.as_object().unwrap() {
            input[k] = v.clone();
        }
        self.ok("underlay.import", input)
    }

    fn png(&mut self, w: u32, h: u32) -> String {
        self.import(
            "plan.png",
            &encode_image(&raster(w, h), Kind::Png),
            json!({}),
        )["underlay_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn underlays(&self) -> &[Underlay] {
        &self.ws.docs[&self.doc].project.levels[0].underlays
    }
}

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn s12_1_req01_import_png_sous_le_niveau() {
    let mut t = T::new("req01");
    let before = t.ws.docs[&t.doc].project.levels[0].clone();
    let out = t.import(
        "plan.png",
        &encode_image(&raster(40, 20), Kind::Png),
        json!({"opacity": 0.4}),
    );
    assert_eq!(out["width_px"], 40);
    assert_eq!(out["height_px"], 20);
    let u = &t.underlays()[0];
    assert_eq!(u.id.to_string(), out["underlay_id"].as_str().unwrap());
    assert_eq!(u.name.as_deref(), Some("plan.png"));
    assert_eq!(u.opacity, 0.4);
    assert!(u.visible && !u.locked && u.page.is_none());
    // Les objets du niveau ne changent pas.
    let after = &t.ws.docs[&t.doc].project.levels[0];
    assert_eq!(after.walls, before.walls);
    assert_eq!(after.slabs, before.slabs);
    // Annuler retire le calque et sa ressource ; rétablir les remet à l'identique.
    let saved = t.underlays()[0].clone();
    t.ok("history.undo", json!({}));
    assert!(t.underlays().is_empty());
    assert!(t.ws.docs[&t.doc].project.assets.is_empty());
    t.ok("history.redo", json!({}));
    assert_eq!(t.underlays(), std::slice::from_ref(&saved));
    assert!(t.ws.docs[&t.doc]
        .project
        .assets
        .contains_key(&saved.asset_id));
}

#[test]
fn s12_1_req02_formats_acceptes_gif_refuse() {
    let mut t = T::new("req02");
    for (kind, name, media) in [
        (Kind::Png, "a.png", "image/png"),
        (Kind::Jpeg, "a.jpg", "image/jpeg"),
        (Kind::Webp, "a.webp", "image/webp"),
        // TIFF : stocké converti en PNG.
        (Kind::Tiff, "a.tif", "image/png"),
    ] {
        let out = t.import(name, &encode_image(&raster(6, 4), kind), json!({}));
        assert_eq!(
            (out["width_px"].as_u64(), out["height_px"].as_u64()),
            (Some(6), Some(4))
        );
        let asset = out["asset_id"].as_str().unwrap();
        assert_eq!(
            t.ws.docs[&t.doc].project.assets[asset].media_type, media,
            "{name}"
        );
    }
    // PDF : page choisie, mesurée à 150 points par pouce.
    let pdf = minimal_pdf(&[([72.0, 72.0], ""), ([144.0, 72.0], "")]);
    let out = t.import("plan.pdf", &pdf, json!({"page": 2}));
    assert_eq!(
        (out["width_px"].as_u64(), out["height_px"].as_u64()),
        (Some(300), Some(150))
    );
    assert_eq!(t.underlays().last().unwrap().page, Some(2));
    let path = t.file("plan.pdf", &pdf);
    let e = t.err(
        "underlay.import",
        json!({"level_id": t.level, "path": path, "page": 3}),
    );
    assert_eq!(e.code, "page_not_found");
    assert_eq!(e.params["pages"], 2);
    // GIF refusé.
    let gif = t.file("a.gif", b"GIF89a\x01\x00\x01\x00\x00\x00\x00;");
    let e = t.err("underlay.import", json!({"level_id": t.level, "path": gif}));
    assert_eq!(e.code, "unsupported_media_type");
    assert_eq!(e.params["media_type"], "image/gif");
    assert_eq!(t.underlays().len(), 5);
}

#[test]
fn s12_1_req03_calage_dix_mm_par_pixel() {
    let mut t = T::new("req03");
    let id = t.png(1000, 800);
    let out = t.ok(
        "underlay.calibrate",
        json!({"underlay_id": id, "p1_px": [100, 300], "p2_px": [600, 300], "distance_mm": 5000}),
    );
    assert_eq!(out["mm_per_px"], 10.0);
    let u = &t.underlays()[0];
    assert_eq!(u.mm_per_px, 10.0);
    // p2 à 5 m de p1 dans le projet.
    let (a, b) = (u.to_project([100.0, 300.0]), u.to_project([600.0, 300.0]));
    assert!(close((b[0] - a[0]).hypot(b[1] - a[1]), 5000.0, 1e-9));
    // Annuler remet l'échelle et la position d'avant.
    t.ok("history.undo", json!({}));
    let u = &t.underlays()[0];
    assert_eq!(u.mm_per_px, plancraft_commands::underlay::DEFAULT_MM_PER_PX);
    assert_eq!(u.offset, [0.0, 8000.0]);
}

#[test]
fn s12_1_req04_orientation() {
    let mut t = T::new("req04");
    let id = t.png(1000, 800);
    // Segment montant à 3° dans l'image (v vers le bas).
    let a = 3f64.to_radians();
    let p2 = [100.0 + 500.0 * a.cos(), 400.0 - 500.0 * a.sin()];
    t.ok(
        "underlay.calibrate",
        json!({"underlay_id": id, "p1_px": [100, 400], "p2_px": p2, "distance_mm": 5000, "angle_deg": 0}),
    );
    let u = &t.underlays()[0];
    assert!(close(u.rotation_deg, -3.0, 1e-9), "{}", u.rotation_deg);
    let (q1, q2) = (u.to_project([100.0, 400.0]), u.to_project(p2));
    // Segment horizontal dans le projet, long de 5 m.
    assert!(close(q1[1], q2[1], 1e-6));
    assert!(close(q2[0] - q1[0], 5000.0, 1e-6));
}

#[test]
fn s12_1_req05_ancre() {
    let mut t = T::new("req05");
    let id = t.png(1000, 800);
    t.ok(
        "underlay.calibrate",
        json!({"underlay_id": id, "p1_px": [0, 0], "p2_px": [0, 200], "distance_mm": 4000,
               "angle_deg": 90, "anchor": {"px": [250, 125], "at": [1200, -3400]}}),
    );
    let u = &t.underlays()[0];
    let q = u.to_project([250.0, 125.0]);
    assert!(
        close(q[0], 1200.0, 1e-6) && close(q[1], -3400.0, 1e-6),
        "{q:?}"
    );
    assert_eq!(u.mm_per_px, 20.0);
    // Segment p1 → p2 (vers le bas de l'image) tourné vers +y.
    let (a, b) = (u.to_project([0.0, 0.0]), u.to_project([0.0, 200.0]));
    assert!(close(b[0], a[0], 1e-6) && close(b[1] - a[1], 4000.0, 1e-6));
    // Sans ancre : p1 garde sa position.
    let before = u.to_project([10.0, 10.0]);
    t.ok(
        "underlay.calibrate",
        json!({"underlay_id": id, "p1_px": [10, 10], "p2_px": [20, 10], "distance_mm": 100}),
    );
    let after = t.underlays()[0].to_project([10.0, 10.0]);
    assert!(close(before[0], after[0], 1e-6) && close(before[1], after[1], 1e-6));
}

#[test]
fn s12_1_req06_req07_opacite_verrou_visibilite() {
    let mut t = T::new("req07");
    let id = t.png(100, 100);
    t.ok(
        "underlay.update",
        json!({"underlay_id": id, "opacity": 0.25, "locked": true, "visible": false}),
    );
    let u = t.underlays()[0].clone();
    assert_eq!((u.opacity, u.locked, u.visible), (0.25, true, false));
    // Verrouillé : ni déplacement ni calage.
    let e = t.err(
        "underlay.update",
        json!({"underlay_id": id, "offset": [5, 5]}),
    );
    assert_eq!(e.code, "underlay_locked");
    let e = t.err(
        "underlay.calibrate",
        json!({"underlay_id": id, "p1_px": [0, 0], "p2_px": [10, 0], "distance_mm": 100}),
    );
    assert_eq!(e.code, "underlay_locked");
    assert_eq!(t.underlays()[0], u);
    // Déverrouiller et déplacer dans le même appel.
    t.ok(
        "underlay.update",
        json!({"underlay_id": id, "locked": false, "offset": [5, 5]}),
    );
    assert_eq!(t.underlays()[0].offset, [5.0, 5.0]);
    t.ok("history.undo", json!({}));
    assert_eq!(t.underlays()[0], u);
    // Opacité hors bornes refusée par le schéma.
    let e = t.err(
        "underlay.update",
        json!({"underlay_id": id, "opacity": 1.5}),
    );
    assert_eq!(e.code, "invalid_input");
}

#[test]
fn s12_1_req08_image_dans_les_ressources() {
    let mut t = T::new("req08");
    t.png(30, 10);
    let asset = t.underlays()[0].asset_id.clone();
    let path = t
        .dir
        .join("maison.plancraft")
        .to_string_lossy()
        .into_owned();
    t.ok("project.save", json!({"path": path}));
    let mut zip = zip::ZipArchive::new(Cursor::new(std::fs::read(&path).unwrap())).unwrap();
    let mut bytes = Vec::new();
    zip.by_name(&format!("assets/{asset}.png"))
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    assert_eq!(plancraft_model::sha256_hex(&bytes), asset);
    // Réouvert : le calque et son image sont là.
    let saved = t.underlays()[0].clone();
    let out = t
        .reg
        .execute("project.open", json!({"path": path}), &mut t.ws)
        .unwrap()
        .output;
    let doc = out["doc"].as_str().unwrap();
    let d = &t.ws.docs[doc];
    assert_eq!(d.project.levels[0].underlays, [saved]);
    assert!(d.assets.contains_key(&asset));
}

#[test]
fn s12_1_req10_points_confondus() {
    let mut t = T::new("req10");
    let id = t.png(100, 100);
    let e = t.err(
        "underlay.calibrate",
        json!({"underlay_id": id, "p1_px": [40, 40], "p2_px": [40, 40], "distance_mm": 1000}),
    );
    assert_eq!(e.code, "calibration_points_identical");
    assert_eq!(e.message_key, "error-calibration-points-identical");
    let e = t.err(
        "underlay.calibrate",
        json!({"underlay_id": "01a24f84-4c00-7000-8000-0000000000ff", "p1_px": [0, 0], "p2_px": [1, 0], "distance_mm": 1}),
    );
    assert_eq!(e.code, "underlay_not_found");
}

#[test]
fn s12_1_req12_traits_vectoriels_du_pdf() {
    let mut t = T::new("req12");
    // Page de 1 × 1 pouce : un trait horizontal à mi-hauteur.
    let pdf = minimal_pdf(&[([72.0, 72.0], "0 36 m 72 36 l S")]);
    t.import("plan.pdf", &pdf, json!({"lines": true}));
    let u = t.underlays()[0].clone();
    assert_eq!(u.lines.len(), 1);
    let [a, b] = u.lines[0];
    assert!(close(a[0], 0.0, 1e-6) && close(a[1], 75.0, 1e-6), "{a:?}");
    assert!(close(b[0], 150.0, 1e-6) && close(b[1], 75.0, 1e-6), "{b:?}");
    // Option refusée pour une image.
    let path = t.file("a.png", &encode_image(&raster(4, 4), Kind::Png));
    let e = t.err(
        "underlay.import",
        json!({"level_id": t.level, "path": path, "lines": true}),
    );
    assert_eq!(e.code, "invalid_input");
}

#[test]
fn s12_1_suppression_et_annulation() {
    let mut t = T::new("delete");
    let id = t.png(50, 40);
    t.ok(
        "underlay.calibrate",
        json!({"underlay_id": id, "p1_px": [0, 0], "p2_px": [50, 0], "distance_mm": 1000, "angle_deg": 30}),
    );
    t.ok(
        "underlay.update",
        json!({"underlay_id": id, "locked": true}),
    );
    let saved = t.underlays()[0].clone();
    t.ok("underlay.delete", json!({"underlay_id": id}));
    assert!(t.underlays().is_empty());
    assert!(t.ws.docs[&t.doc].project.assets.is_empty());
    t.ok("history.undo", json!({}));
    assert_eq!(t.underlays(), std::slice::from_ref(&saved));
    assert!(t.ws.docs[&t.doc]
        .project
        .assets
        .contains_key(&saved.asset_id));
    let e = t.err(
        "underlay.delete",
        json!({"underlay_id": "01a24f84-4c00-7000-8000-0000000000ff"}),
    );
    assert_eq!(e.code, "underlay_not_found");
    // Niveau supprimé puis rétabli : son calque revient.
    let level = t.level.clone();
    t.ok(
        "level.create",
        json!({"name": "R+1", "kind": "storey", "storey_height": 2700, "floor_thickness": 200}),
    );
    t.ok("level.delete", json!({"level_id": level}));
    t.ok("history.undo", json!({}));
    let l = t.ws.docs[&t.doc]
        .project
        .levels
        .iter()
        .find(|l| l.id.to_string() == level)
        .unwrap();
    assert_eq!(l.underlays, [saved]);
}

/// Fond importé depuis une ressource déjà là, ou qui sert aussi de texture : rien ne se perd, et
/// tout l'historique s'annule (#712).
#[test]
fn ressource_partagee() {
    let mut t = T::new("shared");
    let path = t.file("origine.png", &encode_image(&raster(8, 8), Kind::Png));
    let level = t.level.clone();
    let asset = t.ok(
        "asset.add",
        json!({"path": path, "media_type": "image/png", "name": "origine.png"}),
    )["asset_id"]
        .clone();
    let key = asset.as_str().unwrap().to_owned();
    let added = t.ws.docs[&t.doc].project.clone();
    t.ok(
        "underlay.import",
        json!({"level_id": level, "asset_id": asset}),
    );
    let imported = t.ws.docs[&t.doc].project.clone();
    // Un fond de plan se sert de la ressource.
    let e = t.err("asset.remove", json!({"asset_id": asset}));
    assert_eq!(e.code, "asset_in_use");
    // Annuler l'import garde la ressource d'avant.
    t.ok("history.undo", json!({}));
    assert_eq!(t.ws.docs[&t.doc].project.assets, added.assets);
    t.ok("history.redo", json!({}));
    // Le fond supprimé emporte la ressource ; annuler la rend avec son nom d'origine.
    let id = t.underlays()[0].id.to_string();
    t.ok("underlay.delete", json!({"underlay_id": id}));
    assert!(t.ws.docs[&t.doc].project.assets.is_empty());
    t.ok("history.undo", json!({}));
    assert_eq!(t.ws.docs[&t.doc].project.assets, imported.assets);
    assert_eq!(t.underlays(), imported.levels[0].underlays);
    // Même image en texture d'un matériau : supprimer le fond la laisse.
    t.ok(
        "material.create",
        json!({"name": "Dalle", "family": "tile", "color": "#808080", "texture_asset": asset,
            "license": {"spdx": "CC0-1.0", "author": "Essai"}}),
    );
    t.ok("underlay.delete", json!({"underlay_id": id}));
    assert!(t.ws.docs[&t.doc].project.assets.contains_key(&key));
    while !t.ws.docs[&t.doc].project.assets.is_empty() {
        t.ok("history.undo", json!({}));
    }
    assert!(t.underlays().is_empty());
}

/// Vérification de la story : plan scanné au 1:100, calé sur une cote connue de 5 m ; un mur
/// tracé sur une autre cote connue a la bonne longueur à 2 cm près.
#[test]
fn s12_1_verification_plan_scanne_au_centieme() {
    let mut t = T::new("verif");
    // Scan à 150 points par pouce d'un plan au 1:100 : 1 px = 25,4 / 150 × 100 mm.
    let mm_per_px = 25.4 / 150.0 * 100.0;
    let px = |mm: f64| mm / mm_per_px;
    let id = t.png(1800, 1200);
    // Cote de 5 m (façade) de (200, 900) à (200 + 5000 mm, 900), légèrement penchée au scan.
    let tilt = 1.2f64.to_radians();
    let at = |x: f64, y: f64| {
        // Point du plan réel (mm) vers pixel du scan penché.
        let (u, v) = (
            x * tilt.cos() - y * tilt.sin(),
            x * tilt.sin() + y * tilt.cos(),
        );
        [200.0 + px(u), 900.0 - px(v)]
    };
    let (p1, p2) = (at(0.0, 0.0), at(5000.0, 0.0));
    // Pointage à un demi-pixel près.
    let p2c = [p2[0].round(), p2[1].round()];
    t.ok(
        "underlay.calibrate",
        json!({"underlay_id": id, "p1_px": [p1[0].round(), p1[1].round()], "p2_px": p2c, "distance_mm": 5000,
               "angle_deg": 0, "anchor": {"px": [p1[0].round(), p1[1].round()], "at": [0, 0]}}),
    );
    // Autre cote connue : pignon de 7,30 m.
    let (q1, q2) = (at(0.0, 0.0), at(0.0, 7300.0));
    let u = t.underlays()[0].clone();
    let (a, b) = (
        u.to_project([q1[0].round(), q1[1].round()]),
        u.to_project([q2[0].round(), q2[1].round()]),
    );
    let walls = t.ok(
        "wall.create",
        json!({"level_id": t.level, "points": [a, b], "thickness": 200}),
    )["wall_ids"]
        .clone();
    let w = &t.ws.docs[&t.doc].project.levels[0].walls[0];
    assert_eq!(walls[0].as_str().unwrap(), w.id.to_string());
    let len = (w.end[0] - w.start[0]).hypot(w.end[1] - w.start[1]);
    assert!(close(len, 7300.0, 20.0), "{len}");
}

/// #606 : deux points de la vue et leur longueur réelle mettent le fond affiché à l'échelle ;
/// l'historique retient le calque trouvé, et l'annulation rend l'échelle d'avant.
#[test]
fn t606_mise_a_l_echelle_depuis_la_vue() {
    let mut t = T::new("scale");
    let id = t.png(400, 300);
    let scale = |a: [f64; 2], b: [f64; 2]| json!({"level_id": "", "start": a, "end": b, "distance_mm": 5000});
    let level = t.level.clone();
    let with = move |mut v: Value| {
        v["level_id"] = level.clone().into();
        v
    };
    // Image de 4 × 3 m à l'échelle provisoire : 1 m à l'écran pour 5 m réels.
    let before = t.underlays()[0].clone();
    let out = t.ok(
        "underlay.scale",
        with(scale([1000.0, 1000.0], [2000.0, 1000.0])),
    );
    assert_eq!(out["underlay_id"], json!(id));
    let u = t.underlays()[0].clone();
    assert!(close(u.mm_per_px, 50.0, 1e-9) && u.calibrated);
    let [x, y] = u.to_project(before.to_px([1000.0, 1000.0]));
    assert!(close(x, 1000.0, 1e-6) && close(y, 1000.0, 1e-6), "{x} {y}");
    t.ok("history.undo", json!({}));
    assert_eq!(t.underlays()[0], before);
    // Hors de l'image, sur un calque verrouillé, deux points confondus.
    let e = t.err("underlay.scale", with(scale([-500.0, 0.0], [0.0, 0.0])));
    assert_eq!(e.code, "no_underlay_here");
    let e = t.err(
        "underlay.scale",
        with(scale([1000.0, 1000.0], [1000.0, 1000.0])),
    );
    assert_eq!(e.code, "calibration_points_identical");
    t.ok(
        "underlay.update",
        json!({"underlay_id": id, "locked": true}),
    );
    let e = t.err(
        "underlay.scale",
        with(scale([1000.0, 1000.0], [2000.0, 1000.0])),
    );
    assert_eq!(e.code, "underlay_locked");
    // Un second calque dessus, tourné : il est pris, l'autre ne bouge pas.
    let top = t.png(200, 100);
    t.ok(
        "underlay.update",
        json!({"underlay_id": top, "rotation_deg": 30}),
    );
    let out = t.ok(
        "underlay.scale",
        with(scale([500.0, 1000.0], [900.0, 1000.0])),
    );
    assert_eq!(out["underlay_id"], json!(top));
    assert!(
        close(out["mm_per_px"].as_f64().unwrap(), 125.0, 1e-6),
        "{out}"
    );
}

/// Photo JPEG 40 × 20 avec l'orientation EXIF `turn`.
fn turned_photo(turn: u8) -> Vec<u8> {
    let jpeg = encode_image(&raster(40, 20), Kind::Jpeg);
    let mut exif =
        b"\xff\xe1\x00\x22Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0".to_vec();
    exif.extend([turn, 0, 0, 0, 0, 0, 0]);
    [&jpeg[..2], &exif, &jpeg[2..]].concat()
}

/// #626 : photo prise téléphone debout (orientation EXIF) : enregistrée à l'endroit, et rétablie
/// à l'identique sans son fichier.
#[test]
fn t626_photo_importee_a_l_endroit() {
    let mut t = T::new("exif");
    t.import("photo.jpg", &turned_photo(6), json!({}));
    let u = t.underlays()[0].clone();
    assert_eq!((u.width_px, u.height_px), (20, 40));
    std::fs::remove_file(t.dir.join("photo.jpg")).unwrap();
    t.ok("history.undo", json!({}));
    t.ok("history.redo", json!({}));
    assert_eq!(t.underlays()[0], u);
}

/// Photo de 200 millions de pixels prise debout, déjà dans un ancien projet : ni posée en fond de
/// plan couchée, ni montrée en vignette ; le message donne la taille admise. L'historique qui l'a
/// déjà posée se rejoue.
#[test]
fn photo_trop_grande_d_un_ancien_projet() {
    let mut huge = turned_photo(6);
    let sof = huge.windows(2).position(|w| w == [0xff, 0xc0]).unwrap();
    huge[sof + 5..sof + 7].copy_from_slice(&12_500u16.to_be_bytes());
    huge[sof + 7..sof + 9].copy_from_slice(&16_000u16.to_be_bytes());
    let mut t = T::new("trop-grande");
    t.import("photo.jpg", &turned_photo(6), json!({}));
    let u = t.underlays()[0].clone();
    let doc = t.ws.docs.get_mut(&t.doc).unwrap();
    doc.assets.insert(u.asset_id.clone(), Arc::new(huge));
    for (command, input) in [
        (
            "underlay.import",
            json!({"level_id": t.level, "asset_id": u.asset_id}),
        ),
        ("asset.thumbnail", json!({"asset_id": u.asset_id})),
    ] {
        let mut input = input;
        input["doc"] = json!(t.doc);
        let e = t.reg.execute(command, input, &mut t.ws).unwrap_err();
        assert_eq!(
            (e.code.as_str(), e.path.as_str()),
            ("image_too_many_pixels", "/asset_id")
        );
        assert_eq!(e.params["max_megapixels"], 178);
        for lang in ["fr", "en"] {
            let text = e.message(lang);
            assert!(text.contains("178") && text.contains("16000"), "{text}");
            // La photo est nommée, jamais par son empreinte.
            assert!(
                text.contains("photo.jpg") && !text.contains(&u.asset_id),
                "{text}"
            );
        }
    }
    assert_eq!(t.underlays().len(), 1);
    t.ok("history.undo", json!({}));
    t.ok("history.redo", json!({}));
    assert_eq!(t.underlays()[0].id, u.id);
}
