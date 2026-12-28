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
    fn spill_write(&self, key: &str, bytes: &[u8]) -> Result<(), IoError> {
        self.write_file_atomic(&format!("spill/{key}"), bytes)
    }
    fn spill_read(&self, key: &str) -> Result<Vec<u8>, IoError> {
        self.read_file(&format!("spill/{key}"))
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
    assert_eq!(shown["photos"][1]["name"], "Désordre 1, photo 2.jpg");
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
                   "photos": ["/visite/gps.jpg"], "keep_gps": i == 1, "view_dir_deg": 45.0}),
        );
    }
    let out = t.ok("visit.report", json!({"path": "/visite/rapport.pdf"}));
    // Plan repéré puis trois fiches.
    assert_eq!(out["pages"], 4);
    assert!(out.get("photos_without_gps").is_none());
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
    let out = t.ok(
        "visit.report",
        json!({"path": "/visite/gps.pdf", "keep_gps": true}),
    );
    assert_eq!(out["photos_without_gps"], 2);
    let bytes = t.env.files.lock().unwrap()["/visite/gps.pdf"].clone();
    if let Some(text) = pdf_text(&bytes, "gps") {
        // Gardée pour une seule des trois photos.
        assert_eq!(text.matches("47.322000").count(), 1, "{text}");
        assert_eq!(text.matches("position GPS pas gardée").count(), 2, "{text}");
    }
}

/// La position, le nom du fichier et l'appareil ne restent pas dans le projet, sauf la position
/// quand on la demande ; ni dans son fichier, ni dans son historique.
#[test]
fn photo_jointe_sans_position_ni_nom() {
    let mut t = T::new();
    t.file(
        "/visite/12 rue des Lilas.jpg",
        photo(120, Some((47.322, 5.0415))),
    );
    let add = |keep: bool| {
        json!({"level_id": t.level, "position": [0.0, 0.0], "kind": "crack", "severity": 1,
               "photos": ["/visite/12 rue des Lilas.jpg"], "keep_gps": keep})
    };
    let (plain, kept) = (add(false), add(true));
    let id = |out: &Value| out["photos"][0].as_str().unwrap().to_owned();
    let plain = id(&t.ok("defect.add", plain));
    let bytes = |t: &T, id: &str| t.ws.docs[&t.doc].assets[id].clone();
    assert!(plancraft_io::photo::gps(&bytes(&t, &plain)).is_none());
    assert!(!bytes(&t, &plain).windows(4).any(|w| w == b"Exif"));
    assert_eq!(
        t.project().assets[&plain].name.as_deref(),
        Some("Désordre 1, photo 1.jpg")
    );
    t.ok("project.save", json!({"path": "/visite/projet.plancraft"}));
    let file = t.env.files.lock().unwrap()["/visite/projet.plancraft"].clone();
    let archive = plancraft_model::read_archive(&file).unwrap();
    let text = format!(
        "{:?}",
        archive
            .extra
            .values()
            .map(|b| String::from_utf8_lossy(b))
            .collect::<Vec<_>>()
    );
    assert!(text.contains("defect.add") && !text.contains("Lilas"));

    let kept = id(&t.ok("defect.add", kept));
    let (lat, lon) = plancraft_io::photo::gps(&bytes(&t, &kept)).unwrap();
    assert!((lat - 47.322).abs() < 1e-5 && (lon - 5.0415).abs() < 1e-5);
}

impl T {
    /// Photo du client, avec sa position, ajoutée au projet sans nom.
    fn client_photo(&mut self, shade: u8, keep_gps: bool) -> String {
        let out = self.ok("asset.add", self.client_input(shade, keep_gps));
        out["asset_id"].as_str().unwrap().to_owned()
    }

    fn client_input(&self, shade: u8, keep_gps: bool) -> Value {
        let path = "/visite/12 rue des Lilas.jpg";
        self.file(path, photo(shade, Some((47.322, 5.0415))));
        json!({"path": path, "media_type": "image/jpeg", "keep_gps": keep_gps})
    }

    /// Désordre à créer avec les ressources `ids`.
    fn with_assets(&self, ids: Value) -> Value {
        json!({"level_id": self.level, "position": [0.0, 0.0], "kind": "crack", "severity": 1,
               "asset_ids": ids})
    }

    /// Fichier enregistré, noms et contenus de l'archive mis bout à bout.
    fn saved(&mut self) -> Vec<u8> {
        self.ok("project.save", json!({"path": "/visite/p.plancraft"}));
        let file = self.env.files.lock().unwrap()["/visite/p.plancraft"].clone();
        let a = plancraft_model::read_archive(&file).unwrap();
        let mut all = plancraft_model::write_project(&a.project);
        a.assets.values().for_each(|b| all.extend(b.iter()));
        for (name, bytes) in &a.extra {
            all.extend(name.as_bytes());
            all.extend(bytes);
        }
        all
    }

    /// Ni la position, ni le chemin, ni l'empreinte de la photo d'origine dans le fichier.
    fn check_no_original(&mut self, case: &str) {
        let raw = plancraft_model::sha256_hex(&photo(120, Some((47.322, 5.0415))));
        let all = self.saved();
        for gone in ["Lilas", "Exif", raw.as_str()] {
            let found = all.windows(gone.len()).any(|w| w == gone.as_bytes());
            assert!(!found, "{gone} ({case})");
        }
    }

    fn undo(&mut self, n: usize) {
        (0..n).for_each(|_| drop(self.ok("history.undo", json!({}))));
    }

    fn redo(&mut self, n: usize) {
        (0..n).for_each(|_| drop(self.ok("history.redo", json!({}))));
    }

    fn replayed(&mut self) -> plancraft_model::Project {
        let copy = self.ok("history.replay", json!({}))["doc"].clone();
        self.ws.docs[copy.as_str().unwrap()].project.clone()
    }
}

/// Une photo ajoutée par `asset.add` n'a déjà plus sa position : l'original n'est ni dans le
/// projet, ni dans son historique, même si elle a été retirée puis remise. Jointe à un désordre,
/// elle prend un nom neutre, que l'annulation lui reprend.
#[test]
fn ressource_jointe_sans_original() {
    let mut t = T::new();
    let id = t.client_photo(120, false);
    t.ok("asset.remove", json!({"asset_id": id}));
    // Encore dans le document : jointe, elle prend aussi un nom neutre.
    t.ok("defect.add", t.with_assets(json!([id])));
    let name = t.project().assets[&id].name.clone();
    assert_eq!(name.as_deref(), Some("Désordre 1, photo 1.jpg"));
    t.undo(1);
    assert_eq!(t.client_photo(120, false), id);
    let out = t.ok("defect.add", t.with_assets(json!([])));
    let update = json!({"defect_id": out["defect_id"], "asset_ids": [id]});
    let out = t.ok("defect.update", update);
    assert_eq!(out["photos"], json!([id]));
    let name = |t: &T| t.project().assets[&id].name.clone();
    assert_eq!(name(&t).as_deref(), Some("Désordre 1, photo 1.jpg"));
    t.check_no_original("direct");
    let done = t.project().clone();
    let again = t.replayed();
    assert_eq!(
        (&again.defects, &again.assets),
        (&done.defects, &done.assets)
    );
    t.undo(1);
    assert_eq!(name(&t), None);
    t.undo(4);
    assert!(t.project().assets.is_empty() && t.project().defects.is_empty());
    t.redo(5);
    assert_eq!(t.project().defects, done.defects);
    assert_eq!(t.project().assets, done.assets);
    // Un nom choisi à l'ajout reste.
    let mut named = t.client_input(30, false);
    named["name"] = json!("fissure.jpg");
    let id = t.ok("asset.add", named)["asset_id"].clone();
    t.ok("defect.add", t.with_assets(json!([id])));
    let asset = &t.project().assets[id.as_str().unwrap()];
    assert_eq!(asset.name.as_deref(), Some("fissure.jpg"));
}

/// Une proposition qui ajoute une photo et la joint à deux désordres s'applique, et n'apporte
/// l'original ni au projet, ni à une variante tirée d'elle.
#[test]
fn ressource_jointe_par_une_proposition() {
    let id = {
        let mut t = T::new();
        t.client_photo(120, false)
    };
    for as_variant in [false, true] {
        let mut t = T::new();
        let add = json!({"command": "asset.add", "input": t.client_input(120, false)});
        let defect = json!({"command": "defect.add", "input": t.with_assets(json!([id]))});
        let steps = json!([add, defect, defect]);
        let out = t.ok(
            "proposal.create",
            json!({"title": "Photos", "steps": steps}),
        );
        let proposal = json!({"proposal_id": out["proposal_id"]});
        if as_variant {
            let mut input = proposal;
            input["name"] = json!("Photos");
            let variant = t.ok("variant.create", input)["variant_id"].clone();
            t.ok("variant.switch", json!({"variant_id": variant}));
        } else {
            t.ok("proposal.apply", proposal);
            let done = t.project().clone();
            assert_eq!(t.replayed().defects, done.defects);
            t.undo(1);
            assert!(t.project().defects.is_empty());
            t.redo(1);
            assert_eq!(t.project().defects, done.defects);
        }
        assert_eq!(t.project().defects.len(), 2, "{as_variant}");
        assert!(t.project().defects.iter().all(|d| d.photos == [id.clone()]));
        t.check_no_original(if as_variant {
            "variante"
        } else {
            "proposition"
        });
    }
}

/// `keep_gps` : la position est gardée ; une photo qui n'en a pas, ou d'un autre type que JPEG, est
/// comptée.
#[test]
fn position_gardee_sur_demande() {
    let mut t = T::new();
    let id = t.client_photo(120, true);
    let kept = plancraft_io::photo::gps(&t.ws.docs[&t.doc].assets[&id]);
    let (lat, lon) = kept.expect("position gardée");
    assert!((lat - 47.322).abs() < 1e-5 && (lon - 5.0415).abs() < 1e-5);
    let pixels = Raster {
        width: 16,
        height: 12,
        rgba: [9, 100, 50, 255].repeat(16 * 12),
    };
    t.file("/visite/p.png", encode_image(&pixels, Kind::Png));
    let mut input = t.with_assets(json!([id]));
    input["photos"] = json!(["/visite/p.png"]);
    input["keep_gps"] = json!(true);
    let out = t.ok("defect.add", input);
    assert_eq!(out["photos_without_gps"], 1);
    assert_eq!(out["photos"][0], json!(id));
}

/// Fond de plan, texture et rapport de diagnostic : ces images entrent sans métadonnées, à
/// l'endroit et à la même taille.
#[test]
fn autres_images_sans_original() {
    let mut t = T::new();
    t.client_input(120, false);
    t.file("/visite/plan.jpg", photo(120, Some((47.322, 5.0415))));
    let level = t.level.clone();
    t.ok(
        "underlay.import",
        json!({"level_id": level, "path": "/visite/plan.jpg"}),
    );
    t.ok(
        "material.create",
        json!({"name": "Mur", "family": "paint", "color": "#ffffff",
               "texture_path": "/visite/plan.jpg",
               "license": {"spdx": "CC0-1.0", "author": "Essai"}}),
    );
    t.ok(
        "diagnostic.add",
        json!({"type": "dpe", "date": "2026-01-02", "file_path": "/visite/plan.jpg"}),
    );
    // Une seule ressource pour les trois.
    assert_eq!(t.project().assets.len(), 1);
    let u = &t.project().levels[0].underlays[0];
    let raw = photo(120, Some((47.322, 5.0415)));
    let size = plancraft_io::underlay::image_size(&raw).unwrap();
    assert_eq!((u.width_px, u.height_px), size);
    t.check_no_original("images");
}

/// Image qui annonce une taille démesurée, HEIC renommé en JPEG ou photo coupée dans ses pixels :
/// refusés par chaque commande, le projet ne change pas.
#[test]
fn images_illisibles_ou_demesurees_refusees() {
    let mut t = T::new();
    let whole = photo(120, Some((47.322, 5.0415)));
    let sof = whole.windows(2).position(|w| w == [0xff, 0xc0]).unwrap();
    let files = [
        plancraft_io::underlay::oversized(Kind::Png),
        plancraft_io::underlay::oversized(Kind::Tiff),
        whole[..sof].to_vec(),
        whole[..whole.len() - 40].to_vec(),
        b"\0\0\0\x18ftypheic12 rue des Lilas".to_vec(),
    ];
    let before = t.project().clone();
    let path = "/visite/photo.jpg";
    let level = t.level.clone();
    let mut defect = t.with_assets(json!([]));
    defect["photos"] = json!([path]);
    let calls = [
        (
            "asset.add",
            json!({"path": path, "media_type": "image/jpeg"}),
        ),
        (
            "asset.add",
            json!({"path": path, "media_type": "image/png"}),
        ),
        ("defect.add", defect),
        ("underlay.import", json!({"level_id": level, "path": path})),
        (
            "diagnostic.add",
            json!({"type": "dpe", "date": "2026-01-02", "file_path": path}),
        ),
        (
            "material.create",
            json!({"name": "Mur", "family": "paint", "color": "#ffffff", "texture_path": path,
                   "license": {"spdx": "CC0-1.0", "author": "Essai"}}),
        ),
    ];
    for (i, file) in files.into_iter().enumerate() {
        t.file(path, file);
        for (command, input) in &calls {
            let e = t.run(command, input.clone()).unwrap_err();
            // Annoncée trop grande (les deux premiers fichiers) ou illisible : deux refus distincts.
            let known: &[&str] = match i {
                0 | 1 => &[
                    "image_too_many_pixels",
                    "texture_too_large",
                    "unsupported_media_type",
                    "unsupported_image",
                ],
                _ => &[
                    "unsupported_image",
                    "unsupported_media_type",
                    "invalid_underlay_file",
                    "texture_too_large",
                ],
            };
            if i == 0 && *command != "material.create" {
                assert_eq!(e.code, "image_too_many_pixels", "{command}");
            }
            assert!(known.contains(&e.code.as_str()), "{i} {command} : {e:?}");
        }
    }
    assert_eq!(*t.project(), before);
}

/// #564 : photos données par leur contenu, en une opération : une annulation les retire du projet,
/// et une photo refusée n'y laisse rien.
#[test]
fn photos_par_leur_contenu() {
    use base64::Engine;
    let mut t = T::new();
    let encode = |b: &[u8]| base64::engine::general_purpose::STANDARD.encode(b);
    let id = t.ok(
        "defect.add",
        json!({"level_id": t.level, "position": [0.0, 0.0], "kind": "crack", "severity": 1}),
    )["defect_id"]
        .clone();
    let (one, two) = (encode(&photo(10, None)), encode(&photo(200, None)));
    let bad = json!({"defect_id": id, "add_photos_base64": [one, encode(b"texte")]});
    let e = t.run("defect.update", bad).unwrap_err();
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("unsupported_image", "/add_photos_base64/1")
    );
    assert!(t.project().assets.is_empty());
    let out = t.ok(
        "defect.update",
        json!({"defect_id": id, "add_photos_base64": [one, two]}),
    );
    assert_eq!(out["photos"].as_array().unwrap().len(), 2);
    let names = |t: &T| {
        let mut names: Vec<_> = t
            .project()
            .assets
            .values()
            .map(|a| a.name.clone().unwrap())
            .collect();
        names.sort();
        names
    };
    let expected = ["Désordre 1, photo 1.jpg", "Désordre 1, photo 2.jpg"];
    assert_eq!(names(&t), expected);
    t.ok("history.undo", json!({}));
    assert!(t.project().assets.is_empty() && t.project().defects[0].photos.is_empty());
    t.ok("history.redo", json!({}));
    assert_eq!(names(&t), expected);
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
    let add = json!({"path": "/visite/coupee.png", "media_type": "image/png"});
    assert_eq!(
        t.run("asset.add", add).unwrap_err().code,
        "unsupported_image"
    );
    // Ressource admise par une version d'avant ce contrôle.
    let asset = t.client_photo(120, false);
    let d = t.ws.docs.get_mut(&t.doc).unwrap();
    d.assets.insert(asset.clone(), Arc::new(cut_png()));
    let input = |key: &str, v: serde_json::Value| {
        let mut i = json!({"level_id": t.level, "position": [0.0, 0.0], "kind": "other",
                           "severity": 1});
        i[key] = json!([v]);
        i
    };
    let (by_path, by_asset) = (
        input("photos", json!("/visite/coupee.png")),
        input("asset_ids", json!(asset)),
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

// --- S24.19 : désordre rattaché à un mur ---------------------------------------------------------

impl T {
    /// Mur seul de 200 mm d'épaisseur, tracé au milieu.
    fn wall(&mut self, a: [f64; 2], b: [f64; 2]) -> String {
        let input = json!({ "level_id": self.level, "points": [a, b], "closed": false,
                            "thickness": 200 });
        let out = self.ok("wall.create", input);
        out["wall_ids"][0].as_str().unwrap().to_owned()
    }

    /// Désordre au point `at` ; `extra` complète l'entrée.
    fn defect(&mut self, at: [f64; 2], extra: Value) -> Value {
        let mut input = json!({ "level_id": self.level, "position": at, "kind": "crack",
                                "severity": 2 });
        for (k, v) in extra.as_object().unwrap() {
            input[k] = v.clone();
        }
        self.ok("defect.add", input)
    }

    fn at(&self, i: usize) -> [f64; 2] {
        self.project().defects[i].position
    }

    fn host(&self, i: usize) -> Option<String> {
        let d = &self.project().defects[i];
        d.wall.as_ref().map(|a| a.wall_id.to_string())
    }

    /// Exécute `name`, contrôle `check`, puis annuler, rétablir et rejouer redonnent les mêmes
    /// désordres.
    fn followed(&mut self, name: &str, input: Value, check: impl Fn(&T)) {
        let before = self.project().defects.clone();
        self.ok(name, input);
        check(self);
        let after = self.project().defects.clone();
        self.ok("history.undo", json!({}));
        assert_eq!(self.project().defects, before, "annuler {name}");
        self.ok("history.redo", json!({}));
        assert_eq!(self.project().defects, after, "rétablir {name}");
        let copy = self.ok("history.replay", json!({}))["doc"].clone();
        let copy = &self.ws.docs[copy.as_str().unwrap()].project;
        assert_eq!(copy.defects, after, "rejouer {name}");
    }
}

fn near(a: [f64; 2], b: [f64; 2]) {
    let d = (a[0] - b[0]).hypot(a[1] - b[1]);
    assert!(d < 0.02, "{a:?} attendu {b:?}");
}

/// Le mur est pris dans son épaisseur ou à moins de 200 mm ; la position notée ne bouge pas.
#[test]
fn s24_19_rattachement() {
    let mut t = T::new();
    let w = t.wall([0.0, 0.0], [4000.0, 0.0]);
    for (at, extra, host) in [
        ([1000.0, 30.0], json!({}), true),
        ([1000.0, 250.0], json!({}), true),
        ([1000.0, 400.0], json!({}), false),
        ([1000.0, 400.0], json!({ "wall_id": w }), true),
        ([1000.0, 0.0], json!({ "wall_id": null }), false),
        ([-900.0, 0.0], json!({}), false),
    ] {
        let out = t.defect(at, extra.clone());
        let i = t.project().defects.len() - 1;
        assert_eq!(t.at(i), at);
        assert_eq!(t.host(i), host.then(|| w.clone()), "{at:?} {extra}");
        assert_eq!(out["wall_id"].as_str(), host.then_some(w.as_str()));
    }
    let list = t.ok("defect.list", json!({}))["defects"].clone();
    assert_eq!(list[0]["wall_id"], json!(w));
    assert!(list[2].get("wall_id").is_none());
    // Mur inconnu, ou point au-delà de ses bouts : refusé, rien n'est ajouté.
    let level = t.level.clone();
    let bad = |at: [f64; 2], wall: &str| {
        json!({ "level_id": level, "position": at, "kind": "crack", "severity": 1,
                "wall_id": wall })
    };
    let e = t.run("defect.add", bad([0.0, 0.0], &level)).unwrap_err();
    assert_eq!(e.code, "wall_not_found");
    let e = t.run("defect.add", bad([-900.0, 0.0], &w)).unwrap_err();
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("invalid_input", "/wall_id")
    );
    assert_eq!(t.project().defects.len(), 6);
    // Détacher, puis reposer contre le mur.
    let id = list[0]["defect_id"].clone();
    t.ok("defect.update", json!({ "defect_id": id, "wall_id": null }));
    assert_eq!(t.host(0), None);
    assert_eq!(t.at(0), [1000.0, 30.0]);
    t.ok("defect.update", json!({ "defect_id": id, "severity": 3 }));
    assert_eq!(t.host(0), None);
    t.ok(
        "defect.update",
        json!({ "defect_id": id, "position": [2000, 50] }),
    );
    assert_eq!(t.host(0), Some(w));
}

/// Déplacer, tourner, retourner, étirer, épaissir : le désordre suit son mur.
#[test]
fn s24_19_le_desordre_suit_son_mur() {
    let mut t = T::new();
    let w = t.wall([0.0, 0.0], [4000.0, 0.0]);
    // Sur la face gauche, en bout de mur (angle), et un désordre libre au même endroit.
    t.defect([1000.0, 100.0], json!({ "view_dir_deg": 270.0 }));
    t.defect([-80.0, 0.0], json!({}));
    t.defect([1000.0, 100.0], json!({ "wall_id": null }));
    t.followed(
        "edit.move",
        json!({ "ids": [w], "vector": [500, 300] }),
        |t| {
            near(t.at(0), [1500.0, 400.0]);
            near(t.at(1), [420.0, 300.0]);
            assert_eq!(t.at(2), [1000.0, 100.0]);
        },
    );
    t.followed(
        "edit.rotate",
        json!({ "ids": [w], "center": [500, 300], "angle_deg": 90 }),
        |t| {
            near(t.at(0), [400.0, 1300.0]);
            let dir = t.project().defects[0].view_dir_deg.unwrap();
            assert!(dir.abs() < 0.01 || (dir - 360.0).abs() < 0.01, "{dir}");
        },
    );
    t.followed(
        "edit.mirror",
        json!({ "ids": [w], "axis": [[0, 0], [0, 1000]], "copy": false }),
        |t| {
            near(t.at(0), [-400.0, 1300.0]);
            near(t.at(1), [-500.0, 220.0]);
            let dir = t.project().defects[0].view_dir_deg.unwrap();
            assert!((dir - 180.0).abs() < 0.01, "{dir}");
        },
    );
}

/// Mur pivoté par ses extrémités (`wall.update`) : la direction de la photo tourne avec lui ;
/// étiré dans son axe, elle ne change pas.
#[test]
fn s24_19_direction_de_photo_mur_pivote() {
    let mut t = T::new();
    let w = t.wall([0.0, 0.0], [4000.0, 0.0]);
    t.defect([1000.0, 100.0], json!({ "view_dir_deg": 270.0 }));
    t.defect(
        [1000.0, 100.0],
        json!({ "wall_id": null, "view_dir_deg": 270.0 }),
    );
    let dir = |t: &T, i: usize| t.project().defects[i].view_dir_deg.unwrap();
    t.followed(
        "wall.update",
        json!({ "wall_id": w, "end": [6000, 0] }),
        |t| assert_eq!(dir(t, 0), 270.0),
    );
    t.followed(
        "wall.update",
        json!({ "wall_id": w, "end": [0, 4000] }),
        |t| {
            near(t.at(0), [-100.0, 1000.0]);
            let d = dir(t, 0);
            assert!(d.min(360.0 - d) < 0.01, "{d}");
            assert_eq!(dir(t, 1), 270.0, "désordre libre");
        },
    );
    // Voisin entraîné par le décalage du mur auquel il tient par un angle : il pivote aussi.
    let mut t = T::new();
    let moved = t.wall([0.0, 0.0], [0.0, 3000.0]);
    let next = t.wall([0.0, 0.0], [4000.0, 0.0]);
    t.wall([0.0, 3000.0], [4000.0, 1000.0]);
    t.defect([2000.0, 2100.0], json!({ "view_dir_deg": 270.0 }));
    t.defect(
        [2000.0, 100.0],
        json!({ "wall_id": next, "view_dir_deg": 270.0 }),
    );
    let angle = |t: &T, i: usize| {
        let d = &t.project().defects[i];
        let id = d.wall.as_ref().unwrap().wall_id;
        let w = t.project().levels[0]
            .walls
            .iter()
            .find(|w| w.id == id)
            .unwrap()
            .clone();
        let a = (w.end[1] - w.start[1])
            .atan2(w.end[0] - w.start[0])
            .to_degrees();
        (d.view_dir_deg.unwrap() - a).rem_euclid(360.0)
    };
    let was = [angle(&t, 0), angle(&t, 1)];
    t.followed(
        "wall.offset",
        json!({ "wall_ids": [moved], "distance": 1000 }),
        |t| {
            assert_ne!(dir(t, 0), 270.0, "le voisin a pivoté");
            assert!((angle(t, 0) - was[0]).abs() < 0.01);
            assert!((angle(t, 1) - was[1]).abs() < 0.01);
        },
    );
}

/// Étirer : sans effet tant que le désordre reste sur le mur ; raccourci, il reste au bout, et
/// retrouve sa place si le mur est rallongé. Épaissi, le désordre reste sur la face.
#[test]
fn s24_19_mur_etire_ou_epaissi() {
    let mut t = T::new();
    let w = t.wall([0.0, 0.0], [4000.0, 0.0]);
    t.defect([3000.0, 100.0], json!({}));
    let end = |x: f64| json!({ "wall_id": w, "end": [x, 0.0] });
    t.followed("wall.update", end(6000.0), |t| {
        near(t.at(0), [3000.0, 100.0])
    });
    t.followed("wall.update", end(2000.0), |t| {
        near(t.at(0), [2200.0, 100.0])
    });
    t.followed("wall.update", end(5000.0), |t| {
        near(t.at(0), [3000.0, 100.0])
    });
    t.followed(
        "wall.update",
        json!({ "wall_id": w, "thickness": 400 }),
        |t| near(t.at(0), [3000.0, 200.0]),
    );
    // Prolongé par son départ jusqu'à un autre mur : la place dans le plan est gardée.
    let to = t.wall([-1000.0, -2000.0], [-1000.0, 2000.0]);
    t.followed(
        "wall.extend",
        json!({ "wall_id": w, "to_wall_id": to, "end": "start" }),
        |t| near(t.at(0), [3000.0, 200.0]),
    );
}

/// Couper donne le désordre au morceau qui le porte ; réunir le rend au mur gardé, même quand
/// le second mur est tracé dans l'autre sens.
#[test]
fn s24_19_mur_coupe_puis_reuni() {
    let mut t = T::new();
    let w = t.wall([0.0, 0.0], [4000.0, 0.0]);
    t.defect([1000.0, 100.0], json!({}));
    t.defect([3000.0, -130.0], json!({}));
    t.followed("wall.split", json!({ "wall_id": w, "at": 2000 }), |t| {
        near(t.at(0), [1000.0, 100.0]);
        near(t.at(1), [3000.0, -130.0]);
        assert_eq!(t.host(0), Some(w.clone()));
        assert!(t.host(1).is_some() && t.host(1) != t.host(0));
    });
    let second = t.host(1).unwrap();
    t.followed(
        "edit.move",
        json!({ "ids": [second], "vector": [0, 500] }),
        |t| {
            near(t.at(0), [1000.0, 100.0]);
            near(t.at(1), [3000.0, 370.0]);
        },
    );
    t.ok("edit.move", json!({ "ids": [second], "vector": [0, -500] }));
    t.followed("wall.join", json!({ "wall_ids": [w, second] }), |t| {
        near(t.at(1), [3000.0, -130.0]);
        assert_eq!(t.host(1), Some(w.clone()));
    });
    // Second mur tracé à l'envers.
    let back = t.wall([7000.0, 0.0], [4000.0, 0.0]);
    t.defect([5000.0, 110.0], json!({}));
    assert_eq!(t.host(2), Some(back.clone()));
    t.followed("wall.join", json!({ "wall_ids": [w, back] }), |t| {
        near(t.at(2), [5000.0, 110.0]);
        assert_eq!(t.host(2), Some(w.clone()));
    });
    t.followed(
        "edit.move",
        json!({ "ids": [w], "vector": [10, 20] }),
        |t| {
            near(t.at(2), [5010.0, 130.0]);
        },
    );
}

/// Mur supprimé : le désordre reste noté à sa place, libre ; annuler le rattache.
#[test]
fn s24_19_mur_supprime() {
    let mut t = T::new();
    let w = t.wall([0.0, 0.0], [4000.0, 0.0]);
    t.defect([1000.0, 100.0], json!({}));
    for (name, input) in [
        ("wall.delete", json!({ "wall_id": w })),
        ("edit.delete", json!({ "ids": [w] })),
    ] {
        t.followed(name, input, |t| {
            assert_eq!(t.at(0), [1000.0, 100.0]);
            assert_eq!(t.host(0), None);
            assert_eq!(t.project().defects[0].wall_gap, 0.0);
        });
        t.ok("history.undo", json!({}));
        assert_eq!(t.host(0), Some(w.clone()));
    }
}

/// Mur passé à un autre niveau : le désordre l'accompagne.
#[test]
fn s24_19_mur_change_de_niveau() {
    let mut t = T::new();
    let w = t.wall([0.0, 0.0], [4000.0, 0.0]);
    t.defect([1000.0, 100.0], json!({}));
    let up = t.ok(
        "level.create",
        json!({ "name": "Étage", "kind": "storey", "storey_height": 2700, "floor_thickness": 200 }),
    )["level_id"]
        .clone();
    t.followed(
        "edit.move",
        json!({ "ids": [w], "vector": [100, 0], "level_id": up }),
        |t| {
            near(t.at(0), [1100.0, 100.0]);
            assert_eq!(json!(t.project().defects[0].level_id), up);
            assert_eq!(t.host(0), Some(w.clone()));
        },
    );
}

/// Un désordre d'un projet v69 reste libre et garde sa position ; une opération enregistrée
/// avant le rattachement se rejoue de même.
#[test]
fn s24_19_ancien_projet() {
    let mut t = T::new();
    let w = t.wall([0.0, 0.0], [4000.0, 0.0]);
    t.defect([1000.0, 100.0], json!({ "wall_id": null }));
    let bytes = plancraft_model::write_project(t.project());
    let mut old: Value = serde_json::from_slice(&bytes).unwrap();
    old["schema_version"] = 69.into();
    let read = plancraft_model::read_project(&serde_json::to_vec(&old).unwrap()).unwrap();
    assert_eq!(&read, t.project());
    t.ok("edit.move", json!({ "ids": [w], "vector": [500, 0] }));
    assert_eq!(t.at(0), [1000.0, 100.0]);
}

/// Vignette d'une photo : proportions gardées, grand côté borné, image illisible refusée.
#[test]
fn s24_19_vignette() {
    let mut t = T::new();
    let raster = Raster {
        width: 400,
        height: 200,
        rgba: [200, 100, 50, 255].repeat(400 * 200),
    };
    t.file("/v/large.png", encode_image(&raster, Kind::Png));
    t.file("/v/petite.jpg", photo(10, None));
    let photos = t.defect(
        [0.0, 0.0],
        json!({ "photos": ["/v/large.png", "/v/petite.jpg"] }),
    )["photos"]
        .clone();
    let out = t.ok("asset.thumbnail", json!({ "asset_id": photos[0] }));
    assert_eq!((&out["width"], &out["height"]), (&json!(128), &json!(64)));
    assert!(out["png_base64"]
        .as_str()
        .unwrap()
        .starts_with("iVBORw0KGgo"));
    let out = t.ok(
        "asset.thumbnail",
        json!({ "asset_id": photos[0], "size_px": 64 }),
    );
    assert_eq!(out["width"], 64);
    let out = t.ok("asset.thumbnail", json!({ "asset_id": photos[1] }));
    assert_eq!((&out["width"], &out["height"]), (&json!(16), &json!(12)));
    let mut refused = |input: Value| t.run("asset.thumbnail", input).unwrap_err().code;
    assert_eq!(refused(json!({ "asset_id": "absent" })), "asset_not_found");
    assert_eq!(
        refused(json!({ "asset_id": photos[0], "size_px": 5000 })),
        "invalid_input"
    );
    let d = t.ws.docs.get_mut(&t.doc).unwrap();
    d.assets.insert("coupee".into(), Arc::new(cut_png()));
    let e = t
        .run("asset.thumbnail", json!({ "asset_id": "coupee" }))
        .unwrap_err();
    assert_eq!(e.code, "unsupported_image");
}
