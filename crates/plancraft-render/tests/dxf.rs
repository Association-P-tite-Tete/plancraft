//! Tests de la story S12.4 : `export.dxf` (REQ-01 à REQ-05, REQ-10 à REQ-12).
//!
//! Le DXF écrit est relu par le lecteur de `plancraft-io` et examiné en texte. Le fichier de
//! référence `target/tmp/plancraft-reference.dxf` est ensuite contrôlé en CI par une
//! bibliothèque DXF indépendante (`scripts/ci/check_dxf.py`).

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use plancraft_commands::{CommandError, Env, IoError, Registry, Workspace};
use plancraft_io::dxf;
use plancraft_render::command::registry;
use serde_json::{json, Value};

/// Horloge fixe et fichiers en mémoire.
struct TestEnv {
    ids: AtomicU64,
    files: Mutex<BTreeMap<String, Vec<u8>>>,
}
impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        1_797_242_400_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        let mut b = [0u8; 10];
        b[2..].copy_from_slice(&self.ids.fetch_add(1, Ordering::SeqCst).to_be_bytes());
        b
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
    ws: Workspace,
    env: Arc<TestEnv>,
    doc: String,
    level: String,
}

impl T {
    /// Pièce de 5 × 4 m fermée par des murs en briques doublées, cotée automatiquement, un mur
    /// isolé de 5 m et une cote manuelle de 400.
    fn new(language: &str) -> Self {
        let reg = registry();
        let env = Arc::new(TestEnv {
            ids: AtomicU64::new(1),
            files: Default::default(),
        });
        let mut ws = Workspace::new(env.clone());
        let doc = reg
            .execute(
                "project.new",
                json!({"name": "Maison Martin", "language": language}),
                &mut ws,
            )
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let level = ws.docs[&doc].project.levels[0].id.to_string();
        let mut t = Self {
            reg,
            ws,
            env,
            doc,
            level: level.clone(),
        };
        let room = t.ok(
            "wall.create",
            json!({"level_id": level, "points": [[0, 0], [5000, 0], [5000, 4000], [0, 4000]], "closed": true, "thickness": 200}),
        )["wall_ids"]
            .clone();
        // Murs en briques doublées : couches hachurées.
        t.ok(
            "wall.set_type",
            json!({"wall_ids": room, "walltype_id": "0193d2a0-0000-7000-8000-000000000004"}),
        );
        t.ok(
            "wall.create",
            json!({"level_id": level, "points": [[0, -3000], [5000, -3000]], "thickness": 200}),
        );
        t.ok("dimension.auto", json!({"view_id": "plan"}));
        t.ok(
            "dimension.create",
            json!({"view_id": "plan", "kind": "linear", "anchors": [{"point": [0, -6000]}, {"point": [400, -6000]}]}),
        );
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

    fn export(&mut self, mut input: Value) -> (Value, String) {
        input["path"] = json!("/sortie/plan.dxf");
        let out = self.ok("export.dxf", input);
        let text =
            String::from_utf8(self.env.files.lock().unwrap()["/sortie/plan.dxf"].clone()).unwrap();
        (out, text)
    }
}

/// Entités de la section ENTITIES, en paires (code, valeur) découpées par entité.
fn entities(text: &str) -> Vec<Vec<(i32, String)>> {
    let lines: Vec<&str> = text.lines().collect();
    let pairs: Vec<(i32, String)> = lines
        .chunks(2)
        .map(|c| (c[0].trim().parse().unwrap(), c[1].to_owned()))
        .collect();
    let start = pairs
        .windows(2)
        .position(|w| w[0] == (0, "SECTION".into()) && w[1] == (2, "ENTITIES".into()))
        .unwrap()
        + 2;
    let mut out: Vec<Vec<(i32, String)>> = Vec::new();
    for p in &pairs[start..] {
        if *p == (0, "ENDSEC".into()) {
            break;
        }
        if p.0 == 0 {
            out.push(vec![p.clone()]);
        } else {
            out.last_mut().unwrap().push(p.clone());
        }
    }
    out
}

fn get(e: &[(i32, String)], code: i32) -> Option<&str> {
    e.iter().find(|(c, _)| *c == code).map(|(_, v)| v.as_str())
}

fn kind(e: &[(i32, String)]) -> &str {
    &e[0].1
}

#[test]
fn s12_4_req01_req02_req03_req11_plan_en_dxf() {
    let mut t = T::new("fr");
    let (out, text) = t.export(json!({}));
    // REQ-11 : R2013 par défaut.
    assert!(text.contains("$ACADVER\n  1\nAC1027\n"));
    assert_eq!(out["version"], "AC1027");
    assert_eq!(out["units"], "mm");
    // REQ-01 : fichier lisible.
    let c = dxf::read(text.as_bytes(), None).unwrap();
    assert_eq!(c.insunits, Some(4));
    // REQ-02 : calques nommés, couleur et type de ligne.
    let layers: Vec<&str> = out["layers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l.as_str().unwrap())
        .collect();
    assert!(
        layers.contains(&"Murs") && layers.contains(&"Cotes"),
        "{layers:?}"
    );
    assert!(text.contains("\n  0\nLAYER\n") && text.contains("\n  6\nContinuous\n"));
    assert!(c
        .layers
        .iter()
        .any(|l| l.name == "Murs" && l.color.is_some()));
    // REQ-03 : le mur isolé de 5 m mesure 5000 unités.
    let murs = c.layers.iter().position(|l| l.name == "Murs").unwrap();
    let five = c.paths.iter().filter(|p| p.layer == murs).any(|p| {
        p.points
            .windows(2)
            .any(|w| ((w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]) - 5000.0).abs() < 1e-6)
    });
    assert!(five, "segment de 5000 sur le calque Murs");
    assert_eq!(out["entities"].as_u64().unwrap() as usize, {
        let all = entities(&text).len();
        // Entités des blocs de cote : entre BLOCK et ENDBLK, hors espaces objet et papier.
        let in_blocks = text
            .split("\n  0\nBLOCK\n")
            .skip(1)
            .map(|b| b.split("\n  0\nENDBLK\n").next().unwrap())
            .map(|b| b.matches("\n  8\n").count().saturating_sub(1))
            .sum::<usize>();
        all + in_blocks
    });
    // Niveau inconnu.
    let e = t
        .run(
            "export.dxf",
            json!({"path": "/x.dxf", "level_id": "0190f5d0-0000-7000-8000-000000000099"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "level_not_found");
    let e = t
        .run(
            "export.dxf",
            json!({"path": "/x.dxf", "view_id": "inconnue"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "view_not_found");
    // Fichier de référence pour le contrôle indépendant en CI.
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("plancraft-reference.dxf"), &text).unwrap();
}

#[test]
fn s12_4_req04_req05_textes_cotes_hachures() {
    let mut t = T::new("fr");
    let (_, text) = t.export(json!({}));
    let ents = entities(&text);
    // REQ-04 : cotes en entités cote, dont celle de 400, dessin dans un bloc anonyme.
    let dims: Vec<&Vec<(i32, String)>> = ents.iter().filter(|e| kind(e) == "DIMENSION").collect();
    assert!(dims.len() >= 3, "{} cotes", dims.len());
    let d400 = dims
        .iter()
        .find(|d| get(d, 42).and_then(|v| v.parse::<f64>().ok()) == Some(400.0))
        .expect("cote de 400");
    // Texte de la cote dans l'unité d'affichage du projet (centimètres).
    assert_eq!(get(d400, 1), Some("40"));
    let block = get(d400, 2).unwrap();
    assert!(block.starts_with("*D"));
    assert!(text.contains(&format!("\n  2\n{block}\n")));
    assert!(dims.iter().all(|d| get(d, 70) == Some("33")));
    // Textes : vraies entités texte (pas de traits de police dans les entités).
    assert!(text.contains("\n  0\nTEXT\n"));
    // REQ-05 : hachures (murs en maçonnerie hachurés, remplissages pleins).
    let hatches: Vec<&Vec<(i32, String)>> = ents.iter().filter(|e| kind(e) == "HATCH").collect();
    assert!(!hatches.is_empty());
    assert!(
        hatches.iter().any(|h| get(h, 2) == Some("_USER")),
        "hachure à lignes"
    );
}

#[test]
fn s12_4_req12_calques_en_anglais() {
    let mut t = T::new("en");
    let (out, _) = t.export(json!({}));
    let layers: Vec<&str> = out["layers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l.as_str().unwrap())
        .collect();
    assert!(
        layers.contains(&"Walls") && layers.contains(&"Dimensions"),
        "{layers:?}"
    );
    assert!(!layers.contains(&"Murs"));
}

#[test]
fn s12_4_req03_feuille_en_mm_papier() {
    let mut t = T::new("fr");
    let l = t.level.clone();
    let view = t.ok(
        "view.save",
        json!({"name": "Plan", "level_id": l, "scale": "1:50", "bbox": [-1000, -7000, 6000, 5000]}),
    )["view_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let sheet = t.ok(
        "sheet.create",
        json!({"name": "Planche", "format": "A3", "orientation": "landscape"}),
    )["sheet_id"]
        .as_str()
        .unwrap()
        .to_owned();
    t.ok(
        "viewport.add",
        json!({"sheet_id": sheet, "view_id": view, "rect_mm": [20, 20, 200, 150]}),
    );
    let (out, text) = t.export(json!({"sheet_id": sheet}));
    assert_eq!(out["units"], "paper_mm");
    // Tout tient dans la feuille A3 (420 × 297 mm).
    let c = dxf::read(text.as_bytes(), None).unwrap();
    for p in c.paths.iter().flat_map(|p| &p.points) {
        assert!(
            p[0] >= -1e-6 && p[0] <= 420.0 + 1e-6 && p[1] >= -1e-6 && p[1] <= 297.0 + 1e-6,
            "{p:?}"
        );
    }
    // Le mur isolé de 5 m mesure 100 mm à 1:50.
    let hundred = c.paths.iter().any(|p| {
        p.points
            .windows(2)
            .any(|w| ((w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]) - 100.0).abs() < 1e-6)
    });
    assert!(hundred);
    // La même feuille désignée par view_id.
    let (out2, _) = t.export(json!({"view_id": sheet}));
    assert_eq!(out2["entities"], out["entities"]);
}

#[test]
fn s12_4_req10_req11_dwg_sans_convertisseur_et_version() {
    let mut t = T::new("fr");
    let e = t
        .run("export.dxf", json!({"path": "/x.dwg", "format": "dwg"}))
        .unwrap_err();
    assert_eq!(e.code, "dwg_converter_missing");
    assert!(!t.env.files.lock().unwrap().contains_key("/x.dwg"));
    let e = t
        .run("export.dxf", json!({"path": "/x.dxf", "version": "R12"}))
        .unwrap_err();
    assert_eq!(e.code, "unsupported_version");
    assert_eq!(
        t.ok("export.dxf", json!({"path": "/x.dxf", "version": "r2013"}))["version"],
        "AC1027"
    );
}

#[test]
fn s12_4_req06_fond_vectoriel_accroche_et_dessine() {
    let mut t = T::new("fr");
    // Le DXF exporté réimporté comme fond d'un niveau : accrochable.
    let (_, text) = t.export(json!({}));
    let id = t.ws.docs[&t.doc].project.levels[0].id;
    let asset = plancraft_model::sha256_hex(text.as_bytes());
    t.ws.docs
        .get_mut(&t.doc)
        .unwrap()
        .assets
        .insert(asset.clone(), Arc::new(text.into_bytes()));
    let level = t.level.clone();
    t.ok("import.dxf", json!({"level_id": level, "asset_id": asset}));
    let p = &t.ws.docs[&t.doc].project;
    let targets = plancraft_render::tools::underlay_snap_targets(p, id);
    assert!(targets.iter().any(|s| matches!(s, plancraft_render::tools::SnapTarget::Point(q) if (q[0] - 5000.0).abs() < 1.0 && (q[1] + 2900.0).abs() < 1.0)));
    // Calque masqué : plus d'accroche sur ses traits.
    let u = p.levels[0].underlays[0].id;
    let names: BTreeMap<String, bool> = p.levels[0].underlays[0]
        .vector
        .as_ref()
        .unwrap()
        .layers
        .iter()
        .map(|l| (l.name.clone(), false))
        .collect();
    t.ok(
        "underlay.update",
        json!({"underlay_id": u, "layers": names}),
    );
    let p = &t.ws.docs[&t.doc].project;
    assert!(plancraft_render::tools::underlay_snap_targets(p, id).is_empty());
    // Traits du fond (calques affichés seulement) dans le maillage de la vue.
    let un = &p.levels[0].underlays[0];
    assert!(plancraft_render::underlay::vector_paths(un).is_empty());
}

#[test]
fn s12_13_req04_dxf_georeference() {
    let mut t = T::new("fr");
    // Sans géoréférence : refus explicite.
    let e = t
        .run(
            "export.dxf",
            json!({"path": "/x.dxf", "georeferenced": true}),
        )
        .unwrap_err();
    assert_eq!(e.code, "no_georef");
    t.ok(
        "site.georef.set",
        json!({"crs": "EPSG:2154", "base_point": {"e": 651200, "n": 6862300}, "true_north_deg": 90}),
    );
    let (out, text) = t.export(json!({"georeferenced": true}));
    assert_eq!(out["units"], "m");
    let c = dxf::read(text.as_bytes(), None).unwrap();
    assert_eq!(c.insunits, Some(6));
    // Le lecteur ramène les coordonnées en millimètres : on revient aux mètres.
    let m = |p: &[f64; 2]| [p[0] / 1000.0, p[1] / 1000.0];
    // Le mur isolé (0, −3000) → (5000, −3000), épais de 200, tourné de 90° : faces de 5 m
    // parallèles au nord, à E + 2,9 et E + 3,1, de N à N + 5.
    let murs = c.layers.iter().position(|l| l.name == "Murs").unwrap();
    let found = c.paths.iter().filter(|p| p.layer == murs).any(|p| {
        p.points.windows(2).any(|w| {
            let w = [m(&w[0]), m(&w[1])];
            let x = w[0][0] - 651200.0;
            (w[1][0] - w[0][0]).abs() < 1e-6
                && ((w[1][1] - w[0][1]).abs() - 5.0).abs() < 1e-6
                && (2.9 - 1e-6..=3.1 + 1e-6).contains(&x)
                && (w[0][1].min(w[1][1]) - 6862300.0).abs() < 1e-6
        })
    });
    assert!(found, "mur isolé en coordonnées projetées");
    // Toutes les coordonnées sont près du point de base.
    for p in c.paths.iter().flat_map(|p| &p.points).map(m) {
        assert!(
            (p[0] - 651200.0).abs() < 50.0 && (p[1] - 6862300.0).abs() < 50.0,
            "{p:?}"
        );
    }
    // Pas de géoréférence sur une feuille.
    let sheet = t.ok(
        "sheet.create",
        json!({"name": "Planche", "format": "A3", "orientation": "landscape"}),
    )["sheet_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let e = t
        .run(
            "export.dxf",
            json!({"path": "/x.dxf", "sheet_id": sheet, "georeferenced": true}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}
