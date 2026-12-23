//! S21.3 : photos et désordres placés dans le plan (repère numéroté, photos dans le paquet,
//! ouverture, flèche de prise de vue, rapport de visite, retrait du GPS, image refusée).

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use hayro_syntax::Pdf;
use plancraft_commands::{CommandError, Env, IoError, Registry, Workspace};
use plancraft_io::underlay::{encode_image, Kind, Raster};
use plancraft_render::command::registry;
use plancraft_render::Shape;
use serde_json::{json, Value};

/// Instant fixe, aléa compté, fichiers en mémoire.
struct TestEnv {
    ids: AtomicU64,
    files: Mutex<BTreeMap<String, Vec<u8>>>,
}
impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        1_797_156_000_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        let mut b = [0u8; 10];
        b[2..].copy_from_slice(&self.ids.fetch_add(1, Ordering::SeqCst).to_be_bytes());
        b
    }
    fn read_file(&self, path: &str) -> Result<Vec<u8>, IoError> {
        self.files
            .lock()
            .unwrap()
            .get(path)
            .cloned()
            .ok_or_else(|| IoError {
                code: "file_not_found",
                path: path.into(),
                detail: String::new(),
            })
    }
    fn write_file_atomic(&self, path: &str, bytes: &[u8]) -> Result<(), IoError> {
        self.files
            .lock()
            .unwrap()
            .insert(path.to_owned(), bytes.to_vec());
        Ok(())
    }
}

struct T {
    reg: Registry<Workspace>,
    env: Arc<TestEnv>,
    ws: Workspace,
    doc: String,
    level: String,
}

/// Photo JPEG `w × h` d'une teinte ; avec `gps`, un segment EXIF de position après SOI.
fn photo(shade: u8, gps: Option<(f64, f64)>) -> Vec<u8> {
    let raster = Raster {
        width: 16,
        height: 12,
        rgba: [shade, 100, 50, 255].repeat(16 * 12),
    };
    let jpeg = encode_image(&raster, Kind::Jpeg);
    match gps {
        None => jpeg,
        Some((lat, lon)) => {
            let mut out = jpeg[..2].to_vec();
            out.extend(plancraft_io::photo::exif_gps_segment(lat, lon));
            out.extend(&jpeg[2..]);
            out
        }
    }
}

impl T {
    fn new() -> Self {
        let reg = registry();
        let env = Arc::new(TestEnv {
            ids: AtomicU64::new(1),
            files: Mutex::new(BTreeMap::new()),
        });
        let mut ws = Workspace::new(env.clone());
        let doc = reg
            .execute("project.new", json!({"name": "Visite"}), &mut ws)
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let level = ws.docs[&doc].project.levels[0].id.to_string();
        Self {
            reg,
            env,
            ws,
            doc,
            level,
        }
    }

    fn file(&self, path: &str, bytes: Vec<u8>) {
        self.env.files.lock().unwrap().insert(path.into(), bytes);
    }

    fn run(&mut self, name: &str, mut input: Value) -> Result<Value, CommandError> {
        if input.get("doc").is_none() {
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

    fn project(&self) -> &plancraft_model::Project {
        &self.ws.docs[&self.doc].project
    }
}

#[test]
fn req01_repere_numerote() {
    let mut t = T::new();
    let out = t.ok(
        "defect.add",
        json!({"level_id": t.level, "position": [1500.0, 2000.0], "kind": "crack",
               "severity": 2, "comment": "  Fissure en escalier sous l'appui  "}),
    );
    assert_eq!(out["number"], 1);
    let d = &t.project().defects[0];
    assert_eq!(d.number, 1);
    assert_eq!(d.position, [1500.0, 2000.0]);
    assert_eq!(d.severity, 2);
    assert_eq!(
        d.comment.as_deref(),
        Some("Fissure en escalier sous l'appui")
    );
    // Numéro suivant le plus grand : le dernier retiré est repris, les autres restent.
    let second = t.ok(
        "defect.add",
        json!({"level_id": t.level, "position": [0.0, 0.0], "kind": "damp", "severity": 1}),
    );
    assert_eq!(second["number"], 2);
    t.ok("defect.delete", json!({"defect_id": second["defect_id"]}));
    let third = t.ok(
        "defect.add",
        json!({"level_id": t.level, "position": [0.0, 0.0], "kind": "damp", "severity": 3}),
    );
    assert_eq!(third["number"], 2);
    // Gravité hors de 1 à 3 refusée.
    let e = t
        .run(
            "defect.add",
            json!({"level_id": t.level, "position": [0.0, 0.0], "kind": "damp", "severity": 4}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    // Annulation : le repère disparaît.
    t.ok("history.undo", json!({}));
    assert_eq!(t.project().defects.len(), 1);
}

#[test]
fn req02_req03_photos_jointes_et_ouverture() {
    let mut t = T::new();
    t.file("/visite/p1.jpg", photo(200, None));
    t.file("/visite/p2.jpg", photo(30, None));
    let out = t.ok(
        "defect.add",
        json!({"level_id": t.level, "position": [0.0, 0.0], "kind": "damp", "severity": 2,
               "comment": "Traces sous la fenêtre",
               "photos": ["/visite/p1.jpg", "/visite/p2.jpg"]}),
    );
    let ids: Vec<String> = serde_json::from_value(out["photos"].clone()).unwrap();
    assert_eq!(ids.len(), 2);
    let d = &t.ws.docs[&t.doc];
    for id in &ids {
        assert_eq!(d.project.assets[id].media_type, "image/jpeg");
        assert!(d.assets.contains_key(id), "octets dans le paquet");
    }
    // Ouverture d'un repère : photos et commentaire.
    let list = t.ok("defect.list", json!({}));
    let shown = &list["defects"][0];
    assert_eq!(shown["comment"], "Traces sous la fenêtre");
    assert_eq!(shown["kind_label"], "Humidité");
    assert_eq!(shown["photos"][1]["name"], "p2.jpg");
    // Une photo de plus, puis retrait de la première.
    t.file("/visite/p3.jpg", photo(90, None));
    let id = out["defect_id"].clone();
    t.ok(
        "defect.update",
        json!({"defect_id": id, "add_photos": ["/visite/p3.jpg"], "remove_photos": [ids[0]]}),
    );
    assert_eq!(t.project().defects[0].photos.len(), 2);
    t.ok("history.undo", json!({}));
    assert_eq!(t.project().defects[0].photos, ids);
    // Désordre inconnu.
    let e = t
        .run(
            "defect.update",
            json!({"defect_id": "00000000-0000-7000-8000-000000000000", "severity": 1}),
        )
        .unwrap_err();
    assert_eq!(e.code, "defect_not_found");
}

#[test]
fn req04_fleche_de_prise_de_vue() {
    let mut t = T::new();
    t.ok(
        "defect.add",
        json!({"level_id": t.level, "position": [1000.0, 1000.0], "kind": "crack",
               "severity": 1, "view_dir_deg": 90.0}),
    );
    let items = plancraft_render::defect::plan_items(t.project(), 50);
    let head = items
        .iter()
        .find(|it| it.category == plancraft_render::defect::MARK)
        .expect("pointe de flèche");
    let Shape::Polygon(pts) = &head.shape else {
        panic!("pointe pleine attendue")
    };
    // 90° : flèche vers +Y, pointe au-dessus du repère.
    assert!((pts[0][0] - 1000.0).abs() < 1e-6, "{pts:?}");
    assert!(pts[0][1] > 1000.0 + plancraft_render::defect::RADIUS_MM * 50.0);
    // Numéro écrit, sélectionnable.
    assert!(items.iter().any(|it| it.text.as_deref() == Some("1")));
    // Sans direction : pas de flèche.
    let id = t.project().defects[0].id.to_string();
    t.ok(
        "defect.update",
        json!({"defect_id": id, "view_dir_deg": null}),
    );
    let items = plancraft_render::defect::plan_items(t.project(), 50);
    assert!(!items
        .iter()
        .any(|it| it.category == plancraft_render::defect::MARK));
}

fn pdf_text(bytes: &[u8], name: &str) -> Option<String> {
    let path = std::env::temp_dir().join(format!("plancraft-s21-3-{name}.pdf"));
    std::fs::write(&path, bytes).unwrap();
    // UTF-8 imposé : la sortie par défaut suit la page de codes du système (Windows).
    std::process::Command::new("pdftotext")
        .args(["-enc", "UTF-8"])
        .arg(&path)
        .arg("-")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
}

#[test]
fn req05_req06_rapport_de_visite_sans_gps() {
    let mut t = T::new();
    t.file("/visite/gps.jpg", photo(120, Some((47.322, 5.0415))));
    for (i, kind) in ["crack", "damp", "alignment"].iter().enumerate() {
        t.ok(
            "defect.add",
            json!({"level_id": t.level, "position": [1000.0 * i as f64, 500.0], "kind": kind,
                   "severity": 1 + i, "comment": format!("Constat {}", i + 1),
                   "photos": ["/visite/gps.jpg"], "view_dir_deg": 45.0}),
        );
    }
    let out = t.ok("visit.report", json!({"path": "/visite/rapport.pdf"}));
    // Plan repéré puis trois fiches.
    assert_eq!(out["pages"], 4);
    let bytes = t.env.files.lock().unwrap()["/visite/rapport.pdf"].clone();
    assert_eq!(Pdf::new(bytes.clone()).unwrap().pages().len(), 4);
    // Les photos ne sont reprises que par leurs pixels : aucun segment EXIF dans le PDF.
    assert!(!bytes.windows(6).any(|w| w == b"Exif\0\0"));
    if let Some(text) = pdf_text(&bytes, "sans-gps") {
        for want in ["Désordre n° 1", "Désordre n° 3", "Fissure", "Constat 2"] {
            assert!(text.contains(want), "{want} absent : {text}");
        }
        assert!(!text.contains("GPS"), "{text}");
    }
    // Sur demande, la position est écrite sur les fiches.
    t.ok(
        "visit.report",
        json!({"path": "/visite/gps.pdf", "keep_gps": true}),
    );
    let bytes = t.env.files.lock().unwrap()["/visite/gps.pdf"].clone();
    if let Some(text) = pdf_text(&bytes, "gps") {
        assert!(text.contains("47.322000"), "{text}");
    }
}

#[test]
fn req07_fichier_non_image_refuse() {
    let mut t = T::new();
    t.file("/visite/notes.txt", b"pas une image".to_vec());
    let e = t
        .run(
            "defect.add",
            json!({"level_id": t.level, "position": [0.0, 0.0], "kind": "other",
                   "severity": 1, "photos": ["/visite/notes.txt"]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "unsupported_image");
    assert_eq!(e.path, "/photos/0");
    assert!(t.project().defects.is_empty());
}

/// PNG reconnu à son en-tête mais coupé au milieu de ses pixels.
fn cut_png() -> Vec<u8> {
    let raster = Raster {
        width: 16,
        height: 12,
        rgba: (0..16 * 12 * 4).map(|i| (i * 37 % 251) as u8).collect(),
    };
    let mut png = encode_image(&raster, Kind::Png);
    png.truncate(png.len() / 2);
    png
}

/// S24.19 : une image illisible, reconnue à son en-tête, est refusée à l'ajout (par fichier ou par
/// ressource) au lieu de manquer au rapport.
#[test]
fn s24_19_photo_coupee_refusee() {
    let mut t = T::new();
    t.file("/visite/coupee.png", cut_png());
    let asset = t.ok(
        "asset.add",
        json!({"path": "/visite/coupee.png", "media_type": "image/png"}),
    )["asset_id"]
        .clone();
    let input = |key: &str, v: serde_json::Value| {
        let mut i = json!({"level_id": t.level, "position": [0.0, 0.0], "kind": "other",
                           "severity": 1});
        i[key] = json!([v]);
        i
    };
    let (by_path, by_asset) = (
        input("photos", json!("/visite/coupee.png")),
        input("asset_ids", asset),
    );
    for (i, at) in [(by_path, "/photos/0"), (by_asset, "/asset_ids/0")] {
        let e = t.run("defect.add", i).unwrap_err();
        assert_eq!(
            (e.code.as_str(), e.path.as_str()),
            ("unsupported_image", at)
        );
    }
    assert!(t.project().defects.is_empty());
}

/// S24.19 : un projet d'avant ce contrôle garde sa photo illisible ; annuler, rétablir et rejouer
/// ne perdent ni le désordre ni les suivants. Après quoi un ajout direct est encore contrôlé.
#[test]
fn s24_19_rejeu_d_une_photo_admise_avant_le_controle() {
    let mut t = T::new();
    t.file("/visite/p.jpg", photo(10, None));
    let add = |photos: Value| {
        json!({"level_id": t.level, "position": [0.0, 0.0], "kind": "wood", "severity": 3,
               "photos": photos})
    };
    let (first, second) = (add(json!(["/visite/p.jpg"])), add(json!([])));
    let id = t.ok("defect.add", first)["photos"][0].clone();
    let id = id.as_str().unwrap().to_owned();
    t.ok("defect.add", second);
    let d = t.ws.docs.get_mut(&t.doc).unwrap();
    d.assets.insert(id.clone(), Arc::new(cut_png()));
    t.ok("history.undo", json!({}));
    t.ok("history.undo", json!({}));
    t.ok("history.redo", json!({}));
    t.ok("history.redo", json!({}));
    assert_eq!(t.project().defects.len(), 2);
    assert_eq!(t.project().defects[0].photos, std::slice::from_ref(&id));
    let copy = t.ok("history.replay", json!({}))["doc"].clone();
    let copy = &t.ws.docs[copy.as_str().unwrap()].project;
    assert_eq!(copy.defects, t.project().defects);
    t.ok("history.undo", json!({}));
    t.ok("history.undo", json!({}));
    let direct = json!({"level_id": t.level, "position": [0.0, 0.0], "kind": "wood",
                        "severity": 3, "asset_ids": [id]});
    let e = t.run("defect.add", direct).unwrap_err();
    assert_eq!(e.code, "unsupported_image");
}

#[test]
fn rejeu_sans_relire_les_photos() {
    let mut t = T::new();
    t.file("/visite/p.jpg", photo(10, None));
    t.ok(
        "defect.add",
        json!({"level_id": t.level, "position": [0.0, 0.0], "kind": "wood", "severity": 3,
               "photos": ["/visite/p.jpg"]}),
    );
    // Le fichier n'existe plus : refaire après annulation passe par la ressource.
    t.env.files.lock().unwrap().remove("/visite/p.jpg");
    t.ok("history.undo", json!({}));
    assert!(t.project().defects.is_empty());
    t.ok("history.redo", json!({}));
    assert_eq!(t.project().defects[0].photos.len(), 1);
}

/// S24.19/REQ-09, REQ-10 : pièce déduite de la position (repère dans la pièce, sur son mur, loin
/// dehors) ; un repère se sélectionne et se cadre ; retiré, il sort de la sélection.
#[test]
fn s24_19_piece_selection_et_cadrage() {
    let mut t = T::new();
    let level = t.level.clone();
    t.run(
        "wall.create",
        json!({ "level_id": level, "points": [[0, 0], [4000, 0], [4000, 3000], [0, 3000]],
                "closed": true, "thickness": 200 }),
    )
    .unwrap();
    let mut ids = Vec::new();
    for at in [[1000, 1000], [2000, 0], [2000, -5000]] {
        let out = t
            .run(
                "defect.add",
                json!({ "level_id": level, "position": at, "kind": "crack", "severity": 1 }),
            )
            .unwrap();
        ids.push(out["defect_id"].clone());
    }
    let list = t.run("defect.list", json!({})).unwrap()["defects"].clone();
    assert!(list[0]["room_name"].is_string(), "{list}");
    assert_eq!(list[1]["room_id"], list[0]["room_id"]);
    assert!(list[2]["room_id"].is_null() && list[2]["room_name"].is_null());
    let sel = t
        .run("selection.set", json!({ "object_ids": [ids[2]] }))
        .unwrap();
    assert_eq!(sel["selection"][0]["category"], "defect");
    assert_eq!(sel["selection"][0]["update_command"], "defect.update");
    let fit = t
        .run(
            "view.fit",
            json!({ "view_id": "plan", "object_ids": [ids[2]] }),
        )
        .unwrap();
    assert_eq!(fit["bbox"], json!([0.0, -7000.0, 4000.0, -3000.0]));
    // Un repère n'est pas un élément du bâtiment : la description du projet n'en compte pas.
    let d = t.run("project.describe", json!({})).unwrap();
    assert!(!d.to_string().contains("\"defect\""));
    t.run("defect.delete", json!({ "defect_id": ids[2] }))
        .unwrap();
    let sel = t.run("selection.get", json!({})).unwrap();
    assert_eq!(sel["object_ids"], json!([]));
}
