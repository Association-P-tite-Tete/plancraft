//! Tests de la story S14.19 : relevé de chantier guidé mur par mur (tableau « Vérification »).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use base64::Engine as _;
use plancraft_commands::{registry, CommandError, Env, Registry, Workspace};
use plancraft_model::{Project, Wall};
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
}

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    doc: String,
    l0: String,
}

impl T {
    fn new() -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let new = json!({"name": "Maison", "country": "FR"});
        let out = reg.execute("project.new", new, &mut ws).unwrap().output;
        let doc = out["doc"].as_str().unwrap().to_owned();
        let l0 = ws.docs[&doc].project.levels[0].id.to_string();
        Self { reg, ws, doc, l0 }
    }
    fn exec(&mut self, name: &str, mut input: Value) -> Result<Value, CommandError> {
        input["doc"] = self.doc.clone().into();
        let out = self.reg.execute(name, input, &mut self.ws);
        out.map(|o| o.output)
    }
    fn run(&mut self, name: &str, input: Value) -> Value {
        let out = self.exec(name, input);
        out.unwrap_or_else(|e| panic!("{name} : {e:?}"))
    }
    fn project(&self) -> &Project {
        &self.ws.docs[&self.doc].project
    }
    fn walls(&self) -> &[Wall] {
        &self.project().levels[0].walls
    }
    fn start(&mut self, more: Value) -> String {
        let mut input = json!({"level_id": self.l0});
        for (k, v) in more.as_object().unwrap() {
            input[k] = v.clone();
        }
        let out = self.run("survey.start", input);
        out["survey_id"].as_str().unwrap().to_owned()
    }
    fn measure(&mut self, id: &str, length: f64, more: Value) -> Value {
        let mut input = json!({"survey_id": id, "length_mm": length});
        for (k, v) in more.as_object().unwrap() {
            input[k] = v.clone();
        }
        self.run("survey.measure", input)
    }
    fn survey(&mut self, lengths: &[f64]) -> String {
        let id = self.start(json!({"direction": "cw"}));
        for l in lengths {
            self.measure(&id, *l, json!({}));
        }
        id
    }
    fn finish(&mut self, id: &str) -> Result<Value, CommandError> {
        self.exec("survey.finish", json!({"survey_id": id}))
    }
    fn operations(&mut self) -> usize {
        let out = self.run("history.list", json!({}));
        out["total"].as_u64().unwrap() as usize
    }
    /// Surface de chaque pièce en m², au centième.
    fn areas(&self) -> Vec<f64> {
        let rooms = self.project().levels[0].rooms.iter();
        let areas = rooms.map(|r| plancraft_geom::rooms::region_area(&r.polygon));
        areas.map(|a| (a / 1e4).round() / 100.0).collect()
    }
}

fn png() -> String {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, 2, 2);
    encoder.set_color(png::ColorType::Rgb);
    let mut w = encoder.write_header().unwrap();
    w.write_image_data(&[90; 12]).unwrap();
    w.finish().unwrap();
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// REQ-01, REQ-02 : un relevé s'ouvre ; deux mesures donnent deux murs, d'équerre par défaut.
#[test]
fn req01_req02_debut_et_mesures() {
    let mut t = T::new();
    let id = t.start(json!({"direction": "cw", "room_name": "  Chambre "}));
    let one = t.measure(&id, 3200.0, json!({}));
    assert_eq!(one, json!({"wall_index": 0, "closure_gap_mm": 3200.0}));
    assert_eq!(t.measure(&id, 2570.0, json!({}))["wall_index"], 1);
    let s = &t.run("survey.list", json!({}))["surveys"][0];
    assert_eq!(s["room_name"], "Chambre");
    assert_eq!(s["walls"][1]["angle_deg"], 90.0);
    // Sens horaire vu de dessus : on part vers la droite, puis on tourne vers le bas.
    assert_eq!(s["walls"][0]["end"], json!([3200.0, 0.0]));
    assert_eq!(s["walls"][1]["end"], json!([3200.0, -2570.0]));
    assert_eq!(s["can_finish"], false);
    assert!(t.walls().is_empty());
}

#[test]
fn entrees_refusees() {
    let mut t = T::new();
    let unknown = "01a24f84-4c00-7000-8000-0000000000ff";
    let e = t.exec("survey.start", json!({"level_id": unknown}));
    assert_eq!(e.unwrap_err().code, "level_not_found");
    for name in ["survey.finish", "survey.cancel", "survey.retake"] {
        let e = t.exec(name, json!({"survey_id": unknown})).unwrap_err();
        assert_eq!(e.code, "survey_not_found", "{name}");
    }
    let id = t.start(json!({}));
    let e = t.exec("survey.retake", json!({"survey_id": id}));
    assert_eq!(e.unwrap_err().code, "survey_empty");
    let bad = [
        (json!({"length_mm": 0}), "invalid_input"),
        (json!({"length_mm": 1e9}), "invalid_input"),
        (json!({"length_mm": 900, "angle_deg": 90}), "invalid_input"),
        (
            json!({"length_mm": 900, "photo_base64": "AAAA"}),
            "unsupported_image",
        ),
        (
            json!({"length_mm": 900, "openings": [{"kind": "door", "offset_mm": 200, "width_mm": 830}]}),
            "opening_out_of_wall",
        ),
        (
            json!({"length_mm": 3000, "openings": [
                {"kind": "door", "offset_mm": 200, "width_mm": 830},
                {"kind": "window", "offset_mm": 1000, "width_mm": 900},
            ]}),
            "opening_overlap",
        ),
    ];
    for (mut input, code) in bad {
        input["survey_id"] = id.clone().into();
        let e = t.exec("survey.measure", input.clone()).unwrap_err();
        assert_eq!(e.code, code, "{input}");
    }
    assert!(t.project().surveys[0].walls.is_empty());
    assert!(t.project().assets.is_empty());
}

/// REQ-04, REQ-06 : quatre murs, leurs ouvertures et la pièce en une opération, annulée en une
/// fois ; le relevé redevient alors en cours, et rétablir recrée les mêmes éléments.
#[test]
fn req04_req06_piece_creee_en_une_operation() {
    let mut t = T::new();
    let before = t.operations();
    let id = t.start(json!({"direction": "cw", "room_name": "Chambre"}));
    t.measure(&id, 3200.0, json!({}));
    let door = json!({"openings": [{"kind": "door", "offset_mm": 400, "width_mm": 830}]});
    t.measure(&id, 2570.0, door);
    let window = json!({"openings": [{"kind": "window", "offset_mm": 1000, "width_mm": 1200}]});
    t.measure(&id, 3200.0, window);
    t.measure(&id, 2570.0, json!({}));
    assert_eq!(
        t.operations(),
        before,
        "un relevé en cours n'est pas une opération"
    );
    let draft = t.project().surveys.clone();
    let blank = t.project().levels.clone();

    let out = t.finish(&id).unwrap();
    assert_eq!(out["wall_ids"].as_array().unwrap().len(), 4);
    assert_eq!(t.operations(), before + 1);
    assert_eq!(t.areas(), [8.22]);
    let room = &t.project().levels[0].rooms[0];
    assert_eq!(room.name, "Chambre");
    assert_eq!(json!(room.id), out["room_id"]);
    assert!(t.project().surveys.is_empty());
    let walls = t.walls();
    assert_eq!(walls[1].openings[0].offset, 400.0);
    assert_eq!(walls[1].openings[0].width, 830.0);
    assert!(!walls[1].openings[0].kind.is_window());
    assert!(walls[2].openings[0].kind.is_window());

    let done = t.project().levels.clone();
    t.run("history.undo", json!({}));
    assert_eq!(t.project().levels, blank);
    assert_eq!(t.project().surveys, draft);
    t.run("history.redo", json!({}));
    assert_eq!(t.project().levels, done);
    assert!(t.project().surveys.is_empty());
}

/// Relevé abandonné après l'annulation : rétablir recrée quand même la pièce et ses photos.
#[test]
fn retablir_sans_le_releve() {
    let mut t = T::new();
    let id = t.start(json!({}));
    let photo = json!({"photo_base64": png()});
    t.measure(&id, 3200.0, photo);
    for l in [2570.0, 3200.0, 2570.0] {
        t.measure(&id, l, json!({}));
    }
    t.finish(&id).unwrap();
    let done = t.project().clone();
    assert_eq!(done.assets.len(), 1);
    t.run("history.undo", json!({}));
    t.run("survey.cancel", json!({"survey_id": id}));
    assert!(t.project().assets.is_empty());
    t.run("history.redo", json!({}));
    assert_eq!(t.project().levels, done.levels);
    assert_eq!(t.project().assets, done.assets);
}

/// REQ-05 : la photo est une ressource du projet, liée à son mur, qu'on ne peut plus retirer.
#[test]
fn req05_photo_liee_au_mur() {
    let mut t = T::new();
    let id = t.start(json!({}));
    t.measure(&id, 3200.0, json!({}));
    let photo = json!({"photo_base64": png()});
    t.measure(&id, 2570.0, photo.clone());
    let asset = t.project().surveys[0].walls[1].photos[0].clone();
    let name = t.project().assets[&asset].name.as_deref();
    assert_eq!(name, Some("mur-2.png"));
    // Mesure reprise : sa photo part avec elle.
    t.run("survey.retake", json!({"survey_id": id}));
    assert!(t.project().assets.is_empty());
    t.measure(&id, 2570.0, photo);
    t.measure(&id, 3200.0, json!({}));
    t.measure(&id, 2570.0, json!({}));
    t.finish(&id).unwrap();
    assert_eq!(t.walls()[1].photos, std::slice::from_ref(&asset));
    assert!(t.walls()[0].photos.is_empty());
    let e = t.exec("asset.remove", json!({"asset_id": asset}));
    assert_eq!(e.unwrap_err().code, "asset_in_use");
}

/// Position GPS et nom du fichier ne restent nulle part dans le projet enregistré ; l'image reste.
#[test]
fn req05_photo_sans_position_ni_nom() {
    use plancraft_io::{photo, underlay};
    let raster = underlay::Raster {
        width: 16,
        height: 12,
        rgba: [120, 100, 50, 255].repeat(16 * 12),
    };
    let jpeg = underlay::encode_image(&raster, underlay::Kind::Jpeg);
    let mut bytes = jpeg[..2].to_vec();
    bytes.extend(photo::exif_gps_segment(47.322, 5.0415));
    bytes.extend(&jpeg[2..]);
    assert!(photo::gps(&bytes).is_some());
    let path = std::env::temp_dir().join(format!("12-rue-du-Client-{}.jpg", std::process::id()));
    std::fs::write(&path, &bytes).unwrap();

    let mut t = T::new();
    t.ws = Workspace::new(Arc::new(plancraft_commands::SystemEnv::new()));
    let new = t
        .reg
        .execute("project.new", json!({"name": "Maison"}), &mut t.ws);
    t.doc = new.unwrap().output["doc"].as_str().unwrap().to_owned();
    t.l0 = t.project().levels[0].id.to_string();
    let id = t.start(json!({}));
    t.measure(&id, 3200.0, json!({ "photo": path }));
    std::fs::remove_file(&path).unwrap();
    let base64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    t.measure(&id, 2570.0, json!({ "photo_base64": base64 }));

    let d = &t.ws.docs[&t.doc];
    let names: Vec<_> = d.project.assets.values().map(|a| a.name.clone()).collect();
    assert_eq!(names, [Some("mur-1.jpg".to_owned())]);
    let kept = d.assets.values().next().unwrap();
    assert!(photo::gps(kept).is_none());
    assert_eq!(underlay::image_size(kept).unwrap(), (16, 12));
    let saved = serde_json::to_string(&d.project).unwrap();
    assert!(!saved.contains("Client"), "{saved}");
}

/// Un fichier qui n'est pas une image, ou trop lourd, est refusé avant d'entrer dans le projet.
#[test]
fn photo_refusee() {
    let mut t = T::new();
    let id = t.start(json!({}));
    let mut refused = |bytes: &[u8]| {
        let base64 = base64::engine::general_purpose::STANDARD.encode(bytes);
        let input = json!({"survey_id": id, "length_mm": 3200, "photo_base64": base64});
        t.exec("survey.measure", input).unwrap_err().code
    };
    assert_eq!(refused(b"texte"), "unsupported_image");
    assert_eq!(refused(b"%PDF-1.4"), "unsupported_image");
    // Photo coupée pendant l'envoi.
    let whole = base64::engine::general_purpose::STANDARD
        .decode(png())
        .unwrap();
    assert_eq!(refused(&whole[..whole.len() / 2]), "unsupported_image");
    // Format de téléphone non lu : le message nomme une photo, jamais un nom vide.
    let heic =
        base64::engine::general_purpose::STANDARD.encode(b"\0\0\0\x18ftypheic\0\0\0\0mif1heic");
    let input = json!({"survey_id": id, "length_mm": 3200, "photo_base64": heic});
    let e = t.exec("survey.measure", input).unwrap_err();
    assert_eq!(e.code, "unsupported_image");
    assert!(
        e.params["path"].as_str().is_some_and(|p| p.len() > 3),
        "{:?}",
        e.params
    );
    t.ws.max_asset_bytes = 10;
    let input = json!({"survey_id": id, "length_mm": 3200, "photo_base64": png()});
    let e = t.exec("survey.measure", input).unwrap_err();
    assert_eq!(e.code, "asset_too_large");
    assert!(t.project().assets.is_empty());
}

/// Tour fermé : un mur de plus est refusé, la dernière mesure se reprend.
#[test]
fn mur_de_trop() {
    let mut t = T::new();
    let id = t.survey(&[3200.0, 2570.0, 3200.0, 2570.0]);
    let more = json!({"survey_id": id, "length_mm": 1000});
    let e = t.exec("survey.measure", more.clone()).unwrap_err();
    assert_eq!(e.code, "survey_closed");
    t.run("survey.retake", json!({"survey_id": id}));
    t.run("survey.measure", more);
}

/// Un niveau dont une pièce est en cours de relevé n'est pas vide.
#[test]
fn niveau_en_cours_de_releve() {
    let mut t = T::new();
    let level = t.run(
        "level.create",
        json!({"name": "Étage", "kind": "storey", "storey_height": 2700, "floor_thickness": 200}),
    );
    let id = level["level_id"].clone();
    t.run("survey.start", json!({"level_id": id}));
    let e = t.exec("level.delete", json!({"level_id": id})).unwrap_err();
    assert_eq!(e.code, "level_not_empty");
    assert_eq!(e.params["objects"], 1);
}

/// Annuler l'ajout d'un désordre remet les ressources d'avant lui : la photo d'un relevé commencé
/// depuis reste.
#[test]
fn photo_gardee_quand_on_annule_autre_chose() {
    let mut t = T::new();
    let defect = json!({"level_id": t.l0, "position": [0, 0], "kind": "crack", "severity": 1});
    t.run("defect.add", defect);
    let id = t.start(json!({}));
    t.measure(&id, 3200.0, json!({"photo_base64": png()}));
    let photos = t.project().assets.clone();
    t.run("history.undo", json!({}));
    assert!(t.project().defects.is_empty());
    assert_eq!(t.project().assets, photos);
    assert_eq!(photos.len(), 1);
}

/// REQ-07 : un mur 100 mm trop court ; rien n'est créé et l'écart est donné.
#[test]
fn req07_ecart_trop_grand() {
    let mut t = T::new();
    let id = t.survey(&[3200.0, 2570.0, 3100.0, 2570.0]);
    let e = t.finish(&id).unwrap_err();
    assert_eq!(e.code, "survey_not_closed");
    assert_eq!(e.params["gap_mm"], 100.0);
    assert!(t.walls().is_empty());
    assert_eq!(t.project().surveys.len(), 1);
}

/// REQ-08 : 10 mm d'écart répartis au prorata, sans toucher aux angles ni aux autres murs.
#[test]
fn req08_petit_ecart_reparti() {
    let mut t = T::new();
    let id = t.survey(&[3200.0, 2570.0, 3210.0, 2570.0]);
    let out = t.finish(&id).unwrap();
    assert_eq!(out["closure_gap_mm"], 10.0);
    let lengths: Vec<f64> = t.walls().iter().map(Wall::length).collect();
    for (l, want) in lengths.iter().zip([3204.992, 2570.0, 3204.992, 2570.0]) {
        assert!((l - want).abs() < 0.01, "{lengths:?}");
    }
    // À 20 mm on corrige encore, au-delà on refuse.
    let id = t.survey(&[3200.0, 2570.0, 3220.0, 2570.0]);
    t.finish(&id).unwrap();
    let id = t.survey(&[3200.0, 2570.0, 3221.0, 2570.0]);
    assert_eq!(t.finish(&id).unwrap_err().code, "survey_not_closed");
}

/// Une porte mesurée jusqu'au bout d'un mur un peu trop long reste dans le mur corrigé.
#[test]
fn ouverture_au_bout_d_un_mur_corrige() {
    let mut t = T::new();
    let id = t.start(json!({}));
    let door = json!({"openings": [{"kind": "door", "offset_mm": 2390, "width_mm": 830}]});
    t.measure(&id, 3220.0, door);
    for l in [2570.0, 3200.0, 2570.0] {
        t.measure(&id, l, json!({}));
    }
    t.finish(&id).unwrap();
    let w = &t.walls()[0];
    assert_eq!(w.openings[0].width, 830.0);
    assert!(w.openings[0].offset + 830.0 <= w.length() + 1e-6);
}

/// REQ-10 : trois mesures puis l'abandon ; le plan et l'historique n'ont pas bougé.
#[test]
fn req10_abandon() {
    let mut t = T::new();
    let (before, history) = (t.project().clone(), t.run("history.list", json!({})));
    let id = t.survey(&[3200.0, 2570.0]);
    t.measure(&id, 3200.0, json!({"photo_base64": png()}));
    t.run("survey.cancel", json!({"survey_id": id}));
    assert_eq!(t.project(), &before);
    assert_eq!(t.run("history.list", json!({})), history);
}

/// Pièce en L relevée dans les deux sens, à côté des murs déjà là : même surface intérieure, et
/// les pièces d'avant ne changent pas.
#[test]
fn piece_en_l_dans_les_deux_sens() {
    let mut t = T::new();
    for direction in ["cw", "ccw"] {
        let id = t.start(json!({"direction": direction, "wall_thickness_mm": 100}));
        // L de 5 × 4 m, coin de 2 × 2 m en moins : 16 m².
        let l = [
            (5000.0, 90.0),
            (4000.0, 90.0),
            (3000.0, 90.0),
            (2000.0, 90.0),
            (2000.0, 270.0),
            (2000.0, 90.0),
        ];
        for (i, (length, angle)) in l.into_iter().enumerate() {
            let more = match i {
                0 => json!({}),
                _ => json!({"angle_deg": angle}),
            };
            t.measure(&id, length, more);
        }
        t.finish(&id).unwrap();
    }
    assert_eq!(t.areas(), [16.0, 16.0]);
    let id = t.survey(&[3200.0, 2570.0, 3200.0, 2570.0]);
    t.finish(&id).unwrap();
    assert_eq!(t.areas(), [16.0, 16.0, 8.22]);
}

/// Angles relevés du mauvais côté : le tour se ferme, mais pas dans le sens annoncé.
#[test]
fn angles_du_mauvais_cote() {
    let mut t = T::new();
    let id = t.start(json!({"direction": "cw"}));
    t.measure(&id, 3200.0, json!({}));
    for l in [2570.0, 3200.0, 2570.0] {
        t.measure(&id, l, json!({"angle_deg": 270}));
    }
    assert_eq!(t.finish(&id).unwrap_err().code, "survey_crosses");
    assert_eq!(
        t.run("survey.list", json!({}))["surveys"][0]["can_finish"],
        false
    );
}

/// Le relevé en cours survit à une fermeture : il est dans le fichier du projet.
#[test]
fn releve_garde_a_la_reouverture() {
    let mut t = T::new();
    let id = t.survey(&[3200.0, 2570.0]);
    let json = serde_json::to_string(t.project()).unwrap();
    let back: Project = serde_json::from_str(&json).unwrap();
    assert_eq!(back.surveys[0].id.to_string(), id);
    // Un gabarit tiré du projet n'emporte ni le relevé ni les photos.
    let template = plancraft_commands::template::as_template(&back, true);
    assert!(template.surveys.is_empty());
}

/// REQ-09 : longueurs et mots dictés, dans la langue demandée.
#[test]
fn req09_texte_dicte() {
    let mut t = T::new();
    let cases = [
        // Sans unité, le mètre, même dans un projet en centimètres.
        ("3,20", json!({"length_mm": 3200.0})),
        ("3", json!({"length_mm": 3000.0})),
        ("0,83", json!({"length_mm": 830.0})),
        (
            "3,20 suivant",
            json!({"length_mm": 3200.0, "action": "accept"}),
        ),
        ("10 pieds", json!({"length_mm": 3048.0})),
        ("3,20 m", json!({"length_mm": 3200.0})),
        ("3 m 20", json!({"length_mm": 3200.0})),
        ("3m05", json!({"length_mm": 3050.0})),
        (
            "3 mètres 20 valider",
            json!({"length_mm": 3200.0, "action": "accept"}),
        ),
        (
            "320 cm suivant.",
            json!({"length_mm": 3200.0, "action": "accept"}),
        ),
        ("Reprendre", json!({"action": "retake"})),
        // Ambigu, incomplet ou étranger : rien n'est deviné.
        ("3 m 5", json!({})),
        ("3 m 200 m", json!({})),
        ("dévalider", json!({})),
        ("bonjour", json!({})),
        ("", json!({})),
    ];
    for (text, want) in cases {
        let got = t.run("survey.interpret", json!({"text": text, "language": "fr"}));
        assert_eq!(got, want, "{text}");
    }
    let en = json!({"text": "3.2 meters next", "language": "en"});
    let want = json!({"length_mm": 3200.0, "action": "accept"});
    assert_eq!(t.run("survey.interpret", en), want);
    assert_eq!(t.run("survey.list", json!({}))["unit"], "m");
    // Projet en pieds et pouces : le pied.
    let new = json!({"name": "House", "country": "US"});
    let new = t.reg.execute("project.new", new, &mut t.ws).unwrap().output;
    t.doc = new["doc"].as_str().unwrap().to_owned();
    assert_eq!(t.run("survey.list", json!({}))["unit"], "ft");
    let got = t.run("survey.interpret", json!({"text": "10.5"}));
    assert_eq!(got["length_mm"], 3200.4);
}
