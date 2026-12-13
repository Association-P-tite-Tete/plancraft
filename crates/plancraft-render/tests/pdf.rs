//! Tests de la story S11.3 : export PDF vectoriel des feuilles, lu par une bibliothèque libre
//! d'analyse de PDF (pages, dimensions, tracés, images, polices, métadonnées).
//!
//! Aucun rendu GPU : le PDF se dessine depuis la scène de la feuille. Le texte extrait et la
//! validation PDF/A-2b sont contrôlés en plus par le job CI `pdf` (poppler, veraPDF).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use base64::Engine;
use hayro_syntax::content::ops::TypedInstruction;
use hayro_syntax::object::{Dict, Name, Object};
use hayro_syntax::Pdf;
use plancraft_commands::{Env, IoError, Registry, Workspace};
use plancraft_render::command::registry;
use serde_json::{json, Value};

const PT: f64 = 72.0 / 25.4;

/// Horloge fixe et fichiers en mémoire.
struct TestEnv {
    ids: AtomicU64,
    files: std::sync::Mutex<std::collections::BTreeMap<String, Vec<u8>>>,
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
    fn new() -> Self {
        let reg = registry();
        let env = Arc::new(TestEnv {
            ids: AtomicU64::new(1),
            files: Default::default(),
        });
        let mut ws = Workspace::new(env.clone());
        let doc = reg
            .execute("project.new", json!({"name": "Maison Martin"}), &mut ws)
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let level = ws.docs[&doc].project.levels[0].id.to_string();
        Self {
            reg,
            ws,
            env,
            doc,
            level,
        }
    }

    fn run(
        &mut self,
        name: &str,
        mut input: Value,
    ) -> Result<Value, plancraft_commands::CommandError> {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }

    fn ok(&mut self, name: &str, input: Value) -> Value {
        self.run(name, input)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
    }

    fn sheet(&mut self, name: &str, format: &str, orientation: &str) -> String {
        self.ok(
            "sheet.create",
            json!({"name": name, "format": format, "orientation": orientation}),
        )["sheet_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    /// Mur de 5 m sur l'axe x et vue enregistrée au 1:50 cadrée dessus.
    fn wall_view(&mut self) -> String {
        let l = self.level.clone();
        self.ok(
            "wall.create",
            json!({"level_id": l, "points": [[0, 0], [5000, 0]], "thickness": 200}),
        );
        self.ok(
            "view.save",
            json!({"name": "Plan RDC", "level_id": l, "scale": "1:50", "bbox": [0, -500, 5000, 500]}),
        )["view_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn export(&mut self, input: Value) -> (Value, Vec<u8>) {
        let mut input = input;
        input["path"] = json!("/sortie/plans.pdf");
        let out = self.ok("export.pdf", input);
        let bytes = self.env.files.lock().unwrap()["/sortie/plans.pdf"].clone();
        (out, bytes)
    }
}

/// Segments `[x1, y1, x2, y2]` tracés sur une page, en points de la page (transformations
/// appliquées).
fn segments(page: &hayro_syntax::page::Page<'_>) -> Vec<[f64; 4]> {
    type M = [f64; 6];
    let mul = |a: M, b: M| -> M {
        // a puis b : [a b c d e f] des matrices PDF.
        [
            a[0] * b[0] + a[1] * b[2],
            a[0] * b[1] + a[1] * b[3],
            a[2] * b[0] + a[3] * b[2],
            a[2] * b[1] + a[3] * b[3],
            a[4] * b[0] + a[5] * b[2] + b[4],
            a[4] * b[1] + a[5] * b[3] + b[5],
        ]
    };
    let apply = |m: M, x: f64, y: f64| [m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]];
    let mut ctm: M = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    let mut stack = Vec::new();
    let mut cur = [0.0; 2];
    let mut start = [0.0; 2];
    let mut out = Vec::new();
    let mut ops = page.typed_operations();
    while let Some(op) = ops.next() {
        match op {
            TypedInstruction::SaveState(_) => stack.push(ctm),
            TypedInstruction::RestoreState(_) => ctm = stack.pop().unwrap_or(ctm),
            TypedInstruction::Transform(t) => {
                let m = [
                    t.0.as_f64(),
                    t.1.as_f64(),
                    t.2.as_f64(),
                    t.3.as_f64(),
                    t.4.as_f64(),
                    t.5.as_f64(),
                ];
                ctm = mul(m, ctm);
            }
            TypedInstruction::MoveTo(m) => {
                cur = apply(ctm, m.0.as_f64(), m.1.as_f64());
                start = cur;
            }
            TypedInstruction::ClosePath(_) => {
                out.push([cur[0], cur[1], start[0], start[1]]);
                cur = start;
            }
            TypedInstruction::LineTo(l) => {
                let p = apply(ctm, l.0.as_f64(), l.1.as_f64());
                out.push([cur[0], cur[1], p[0], p[1]]);
                cur = p;
            }
            _ => {}
        }
    }
    out
}

fn len(s: &[f64; 4]) -> f64 {
    (s[2] - s[0]).hypot(s[3] - s[1])
}

/// Flux d'images du PDF : `(largeur, hauteur)` en pixels.
fn images(pdf: &Pdf) -> Vec<(i64, i64)> {
    pdf.objects()
        .into_iter()
        .filter_map(|o| match o {
            Object::Stream(s) => {
                let d: &Dict<'_> = s.dict();
                let sub = d.get::<Name<'_>>(b"Subtype".as_slice())?;
                (sub.as_ref() == b"Image").then(|| {
                    (
                        d.get::<i64>(b"Width".as_slice()).unwrap_or(0),
                        d.get::<i64>(b"Height".as_slice()).unwrap_or(0),
                    )
                })
            }
            _ => None,
        })
        .collect()
}

/// Dictionnaires de l'objet de type `kind` (`/Type /<kind>`) présents dans le PDF.
fn count_type(pdf: &Pdf, kind: &[u8]) -> usize {
    pdf.objects()
        .into_iter()
        .filter(|o| match o {
            Object::Dict(d) => d
                .get::<Name<'_>>(b"Type".as_slice())
                .is_some_and(|n| n.as_ref() == kind),
            _ => false,
        })
        .count()
}

/// REQ-01 : trois feuilles, trois pages ; une liste désignée, ses pages dans l'ordre demandé.
#[test]
fn req01_une_page_par_feuille() {
    let mut t = T::new();
    let a = t.sheet("RDC", "A4", "landscape");
    let b = t.sheet("Étage", "A3", "landscape");
    let _c = t.sheet("Coupes", "A4", "portrait");
    let (out, bytes) = t.export(json!({}));
    assert_eq!(out["pages"], 3);
    assert_eq!(out["bytes"], bytes.len());
    assert!(bytes.starts_with(b"%PDF-"));
    let pdf = Pdf::new(bytes).unwrap();
    assert_eq!(pdf.pages().len(), 3);
    let (_, bytes) = t.export(json!({"sheet_ids": [b, a]}));
    let pdf = Pdf::new(bytes).unwrap();
    assert_eq!(pdf.pages().len(), 2);
    // A3 paysage d'abord.
    let mb = pdf.pages()[0].media_box();
    assert!((mb.x1 - mb.x0 - 420.0 * PT).abs() < 0.01);
    // Erreurs : feuille inconnue, projet sans feuille.
    let e = t
        .run(
            "export.pdf",
            json!({"path": "/x.pdf", "sheet_ids": [a, "01900000-0000-7000-8000-0000000000ff"]}),
        )
        .unwrap_err();
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("sheet_not_found", "/sheet_ids/1")
    );
    let mut empty = T::new();
    let e = empty
        .run("export.pdf", json!({"path": "/x.pdf"}))
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

/// REQ-02 : la page a la taille exacte de sa feuille (A0 portrait : 841 × 1189 mm).
#[test]
fn req02_taille_de_page() {
    let mut t = T::new();
    t.sheet("Plan masse", "A0", "portrait");
    let (_, bytes) = t.export(json!({}));
    let pdf = Pdf::new(bytes).unwrap();
    let mb = pdf.pages()[0].media_box();
    assert!(((mb.x1 - mb.x0) / PT - 841.0).abs() < 0.01, "{mb:?}");
    assert!(((mb.y1 - mb.y0) / PT - 1189.0).abs() < 0.01, "{mb:?}");
}

/// REQ-03, REQ-04 : plan en tracés vectoriels, sans image ; le mur de 5 m au 1:50 mesure
/// 100 mm sur la page (± 0,5 mm), le cadre est à 10 mm des bords.
#[test]
fn req03_req04_vectoriel_a_l_echelle() {
    let mut t = T::new();
    let view = t.wall_view();
    let a3 = t.sheet("Plans", "A3", "landscape");
    t.ok(
        "viewport.add",
        json!({"sheet_id": a3, "view_id": view, "rect_mm": [20, 20, 200, 150]}),
    );
    let (_, bytes) = t.export(json!({}));
    let pdf = Pdf::new(bytes).unwrap();
    assert!(images(&pdf).is_empty(), "aucune image pour le plan");
    let segs = segments(&pdf.pages()[0]);
    // Cadre (4 traits) et contour du mur (4 traits).
    assert!(segs.len() >= 8, "{}", segs.len());
    let walls: Vec<f64> = segs
        .iter()
        .map(|s| len(s) / PT)
        .filter(|l| (l - 100.0).abs() < 2.0)
        .collect();
    assert!(!walls.is_empty(), "aucun trait de 100 mm");
    assert!(walls.iter().all(|l| (l - 100.0).abs() <= 0.5), "{walls:?}");
    // Cadre : traits verticaux à x = 10 mm, de 10 à 287 mm.
    assert!(segs.iter().any(|s| {
        (s[0] / PT - 10.0).abs() < 0.01
            && (s[2] / PT - 10.0).abs() < 0.01
            && (len(s) / PT - 277.0).abs() < 0.01
    }));
}

/// REQ-05 : police libre intégrée (fichier de police et table Unicode) pour les textes du
/// cartouche.
#[test]
fn req05_polices_integrees() {
    let mut t = T::new();
    let a = t.sheet("Plan du rez-de-chaussée", "A3", "landscape");
    t.ok(
        "titleblock.apply",
        json!({"titleblock_id": "compact", "sheet_ids": [a]}),
    );
    let (_, bytes) = t.export(json!({}));
    let pdf = Pdf::new(bytes).unwrap();
    assert!(count_type(&pdf, b"Font") >= 1);
    let descriptors: Vec<bool> = pdf
        .objects()
        .into_iter()
        .filter_map(|o| match o {
            Object::Dict(d)
                if d.get::<Name<'_>>(b"Type".as_slice())
                    .is_some_and(|n| n.as_ref() == b"FontDescriptor") =>
            {
                Some(
                    d.contains_key(b"FontFile2".as_slice())
                        || d.contains_key(b"FontFile3".as_slice()),
                )
            }
            _ => None,
        })
        .collect();
    assert!(!descriptors.is_empty() && descriptors.iter().all(|e| *e));
    // Texte écrit avec la police (dans un groupe transparent : ses traits restent visibles).
    let mut shown = 0;
    for o in pdf.objects() {
        if let Object::Stream(st) = o {
            let Ok(data) = st.decoded() else { continue };
            let mut ops = hayro_syntax::content::TypedIter::new(&data);
            while let Some(op) = ops.next() {
                if matches!(
                    op,
                    TypedInstruction::ShowText(_) | TypedInstruction::ShowTexts(_)
                ) {
                    shown += 1;
                }
            }
        }
    }
    assert!(shown > 10, "{shown}");
}

/// REQ-06 : logo intégré en image à la résolution demandée.
#[test]
fn req06_logo_a_la_resolution_reglee() {
    let mut t = T::new();
    let raster = plancraft_io::underlay::Raster {
        width: 800,
        height: 400,
        rgba: [200u8, 30, 30, 255].repeat(800 * 400),
    };
    let png = raster.to_png();
    let logo = t.ok(
        "asset.add",
        json!({"base64": base64::engine::general_purpose::STANDARD.encode(&png), "media_type": "image/png", "name": "logo.png"}),
    )["asset_id"]
        .clone();
    t.ok(
        "project.set_info",
        json!({"designer": {"company_name": "Atelier Exemple", "logo_asset_id": logo}}),
    );
    let a = t.sheet("Plans", "A3", "landscape");
    t.ok(
        "titleblock.apply",
        json!({"titleblock_id": "compact", "sheet_ids": [a]}),
    );
    // Zone du logo du modèle compact : 40 × 60 mm moins 1,5 mm de retrait et le libellé ;
    // largeur de l'image 37 mm → 37 / 25,4 × 200 ≈ 292 px.
    let (_, bytes) = t.export(json!({"image_dpi": 200}));
    let pdf = Pdf::new(bytes).unwrap();
    let imgs = images(&pdf);
    assert_eq!(imgs.len(), 1, "{imgs:?}");
    let (w, h) = imgs[0];
    assert!((w - 292).abs() <= 1, "{w}");
    assert_eq!(h, (w + 1) / 2);
    let (_, bytes) = t.export(json!({"image_dpi": 100}));
    let pdf = Pdf::new(bytes).unwrap();
    assert!((images(&pdf)[0].0 - 146).abs() <= 1);
}

/// REQ-07 : calques PDF pas encore pris en charge : refus explicite.
#[test]
fn req07_calques_refuses() {
    let mut t = T::new();
    t.sheet("Plans", "A4", "portrait");
    let e = t
        .run("export.pdf", json!({"path": "/x.pdf", "layers": true}))
        .unwrap_err();
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("invalid_input", "/layers")
    );
}

/// REQ-08 : titre = nom du projet, auteur = société, sujet et date renseignés.
#[test]
fn req08_metadonnees() {
    let mut t = T::new();
    t.ok(
        "project.set_info",
        json!({"designer": {"company_name": "Atelier Exemple"}}),
    );
    t.sheet("Plans", "A4", "portrait");
    let (_, bytes) = t.export(json!({}));
    let pdf = Pdf::new(bytes).unwrap();
    let m = pdf.metadata();
    // Chaînes PDF : UTF-16 avec BOM, ou octets simples.
    let s = |b: &Option<Box<[u8]>>| {
        let b = b.as_deref().unwrap_or(b"");
        match b {
            [0xFE, 0xFF, rest @ ..] => String::from_utf16_lossy(
                &rest
                    .chunks(2)
                    .map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)]))
                    .collect::<Vec<_>>(),
            ),
            _ => String::from_utf8_lossy(b).to_string(),
        }
    };
    assert_eq!(s(&m.title), "Maison Martin");
    assert_eq!(s(&m.author), "Atelier Exemple");
    assert!(s(&m.subject).contains("Maison Martin"), "{}", s(&m.subject));
    let d = m.creation_date.as_ref().expect("date");
    assert_eq!((d.year, d.month, d.day), (2026, 12, 13));
}

/// REQ-09 : commande longue (tâche MCP) ; le suivi bout à bout est testé dans plancraft-cli.
#[test]
fn req09_tache_longue() {
    assert!(registry().is_long_running("export.pdf"));
}

/// REQ-10 : projet de référence (maison de 10 × 9 m, cotes, cartouche) en A0 : moins de 20 Mo.
#[test]
fn req10_taille_du_fichier_a0() {
    let mut t = T::new();
    let l = t.level.clone();
    t.ok(
        "wall.create",
        json!({"level_id": l, "points": [[0, 0], [10000, 0], [10000, 9000], [0, 9000]], "closed": true, "thickness": 200}),
    );
    for x in [3000, 6500] {
        t.ok(
            "partition.create",
            json!({"level_id": l, "points": [[x, 100], [x, 8900]]}),
        );
    }
    t.ok("dimension.auto", json!({"view_id": "plan"}));
    let v50 = t.ok(
        "view.save",
        json!({"name": "Plan 1:50", "level_id": l, "scale": "1:50"}),
    )["view_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let v20 = t.ok(
        "view.save",
        json!({"name": "Détail 1:20", "level_id": l, "scale": "1:20", "bbox": [0, 0, 3000, 3000]}),
    )["view_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let a0 = t.sheet("Plans", "A0", "landscape");
    t.ok(
        "viewport.add",
        json!({"sheet_id": a0, "view_id": v50, "rect_mm": [20, 300, 600, 500]}),
    );
    t.ok(
        "viewport.add",
        json!({"sheet_id": a0, "view_id": v20, "rect_mm": [650, 300, 300, 300]}),
    );
    t.ok(
        "titleblock.apply",
        json!({"titleblock_id": "compact", "sheet_ids": [a0]}),
    );
    let (_, bytes) = t.export(json!({}));
    assert!(bytes.len() < 20 * 1024 * 1024, "{} octets", bytes.len());
    let pdf = Pdf::new(bytes.clone()).unwrap();
    assert!(segments(&pdf.pages()[0]).len() > 500);
    // Fichier de référence pour le job CI `pdf` (texte extrait, PDF/A-2b par veraPDF).
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"));
    std::fs::write(dir.join("plancraft-reference.pdf"), &bytes).unwrap();
    let (_, pdfa) = t.export(json!({"pdfa": true}));
    std::fs::write(dir.join("plancraft-reference-pdfa.pdf"), &pdfa).unwrap();
}

/// REQ-11 : `pdfa: true` produit un PDF/A-2b (déclaration XMP, profil de sortie) ; krilla
/// refuse d'écrire un PDF/A non conforme. Validation complète par veraPDF dans le job CI `pdf`.
#[test]
fn req11_pdfa() {
    let mut t = T::new();
    let a = t.sheet("Plans", "A3", "landscape");
    t.ok(
        "titleblock.apply",
        json!({"titleblock_id": "compact", "sheet_ids": [a]}),
    );
    let (_, bytes) = t.export(json!({"pdfa": true}));
    let text = String::from_utf8_lossy(&bytes);
    assert!(
        text.contains("pdfaid:part") || text.contains("pdfaid"),
        "XMP PDF/A"
    );
    let pdf = Pdf::new(bytes).unwrap();
    assert!(pdf
        .objects()
        .into_iter()
        .any(|o| matches!(o, Object::Dict(d) if d.get::<Name<'_>>(b"S".as_slice()).is_some_and(|n| n.as_ref() == b"GTS_PDFA1"))));
}
