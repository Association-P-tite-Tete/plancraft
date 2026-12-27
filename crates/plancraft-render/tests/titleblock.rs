//! Tests de rendu de la story S11.2 : cartouche dessiné sur la feuille (zones, libellés,
//! valeurs, indices) et logo posé dans sa zone.
//!
//! Les rendus passent par `gpu::open` (un seul rendu à la fois par binaire, voir
//! tests/gpu/mod.rs) ; les contrôles de la scène vectorielle ne demandent pas de GPU.

mod gpu;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use base64::Engine;
use plancraft_commands::{Env, Registry, Workspace};
use plancraft_model::{ProjectId, Sheet};
use plancraft_render::command::registry;
use plancraft_render::sheet::{render_sheet_with_logo, sheet_scene};
use plancraft_render::{Adapter, Image, Scene};
use serde_json::{json, Value};

struct TestEnv(AtomicU64);
impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        1_797_156_000_000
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
}

impl T {
    fn new(language: &str) -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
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
        Self { reg, ws, doc }
    }

    fn ok(&mut self, name: &str, mut input: Value) -> Value {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute(name, input, &mut self.ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output
    }

    /// Feuille A3 paysage avec le cartouche `template`.
    fn sheet(&mut self, template: &str) -> String {
        let id = self.ok(
            "sheet.create",
            json!({"name": "Plan RDC", "format": "A3", "orientation": "landscape"}),
        )["sheet_id"]
            .as_str()
            .unwrap()
            .to_owned();
        self.ok(
            "titleblock.apply",
            json!({"titleblock_id": template, "sheet_ids": [id]}),
        );
        id
    }

    fn get_sheet(&self, id: &str) -> Sheet {
        let id: ProjectId = id.parse().unwrap();
        self.ws.docs[&self.doc]
            .project
            .sheets
            .iter()
            .find(|s| s.id == id)
            .unwrap()
            .clone()
    }

    fn scene(&self, id: &str) -> Scene {
        sheet_scene(&self.ws.docs[&self.doc].project, &self.get_sheet(id)).unwrap()
    }
}

fn texts(s: &Scene) -> Vec<Vec<[f64; 2]>> {
    s.items
        .iter()
        .filter(|it| it.category == "text")
        .map(|it| it.shape.points().to_vec())
        .collect()
}

fn bbox(pts: impl Iterator<Item = [f64; 2]>) -> [f64; 4] {
    pts.fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| {
        [
            b[0].min(p[0]),
            b[1].min(p[1]),
            b[2].max(p[0]),
            b[3].max(p[1]),
        ]
    })
}

/// REQ-02, REQ-03 : le cartouche se dessine dans le coin bas droit du cadre, textes dedans.
#[test]
fn req03_cartouche_dans_le_coin_du_cadre() {
    let mut t = T::new("fr");
    let a = t.ok(
        "sheet.create",
        json!({"name": "Plan RDC", "format": "A3", "orientation": "landscape"}),
    )["sheet_id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(
        texts(&t.scene(&a)).is_empty(),
        "sans cartouche : aucun texte"
    );
    t.ok(
        "project.set_info",
        json!({"client": {"name": "M. Martin"}, "designer": {"company_name": "Atelier Exemple"}}),
    );
    t.ok(
        "titleblock.apply",
        json!({"titleblock_id": "compact", "sheet_ids": [a]}),
    );
    let s = t.scene(&a);
    let txt = texts(&s);
    assert!(txt.len() > 50);
    // A3 paysage 420 × 297, marges 10 : cadre [10, 10, 410, 287] ; cartouche 180 × 60 mm.
    let b = bbox(txt.iter().flatten().copied());
    assert!(b[0] >= 230.0 && b[2] <= 410.0, "{b:?}");
    assert!(b[1] >= 10.0 && b[3] <= 70.0, "{b:?}");
}

/// REQ-07 : un client renommé change le dessin du cartouche.
#[test]
fn req07_dessin_a_jour() {
    let mut t = T::new("fr");
    t.ok("project.set_info", json!({"client": {"name": "M. Martin"}}));
    let a = t.sheet("compact");
    let before = texts(&t.scene(&a));
    t.ok(
        "project.set_info",
        json!({"client": {"name": "Mme Durand-Lefebvre"}}),
    );
    let after = texts(&t.scene(&a));
    assert_ne!(before, after);
}

/// REQ-06 : le tableau des indices se dessine au-dessus du cartouche, une ligne par indice.
#[test]
fn req06_tableau_des_indices() {
    let mut t = T::new("fr");
    let a = t.sheet("column");
    let without = t.scene(&a);
    // Colonne 70 × 130 mm posée sur le bas du cadre (y = 10) : haut à 140 mm.
    let tb_top = bbox(
        without
            .items
            .iter()
            .filter(|it| it.category == "text")
            .flat_map(|it| it.shape.points().iter().copied()),
    )[3];
    assert!(tb_top <= 140.0);
    t.ok(
        "sheet.revision.add",
        json!({"sheet_ids": [a], "description": "Diffusion", "date": "2026-12-01"}),
    );
    t.ok(
        "sheet.revision.add",
        json!({"sheet_ids": [a], "description": "Cuisine", "date": "2026-12-13"}),
    );
    let with = t.scene(&a);
    let rev_texts = bbox(
        with.items
            .iter()
            .filter(|it| it.category == "text")
            .flat_map(|it| it.shape.points().iter().copied())
            .filter(|p| p[1] > 140.0),
    );
    // Deux indices et l'en-tête : trois lignes de 6 mm.
    assert!(
        rev_texts[3] > 152.0 && rev_texts[3] <= 158.0,
        "{rev_texts:?}"
    );
}

/// REQ-09 : libellés anglais dans un projet en anglais.
#[test]
fn req09_libelles_traduits() {
    let mut fr = T::new("fr");
    let a = fr.sheet("compact");
    let mut en = T::new("en");
    let b = en.sheet("compact");
    assert_ne!(texts(&fr.scene(&a)), texts(&en.scene(&b)));
}

fn red_in(img: &Image, x: std::ops::Range<u32>, y: std::ops::Range<u32>) -> usize {
    y.flat_map(|y| x.clone().map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let p = img.pixel(x, y);
            p[0] > 180 && p[1] < 80 && p[2] < 80
        })
        .count()
}

fn dark_in(img: &Image, x: std::ops::Range<u32>, y: std::ops::Range<u32>) -> usize {
    y.flat_map(|y| x.clone().map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let p = img.pixel(x, y);
            p[0] < 200 && p[1] < 200 && p[2] < 200
        })
        .count()
}

/// REQ-03, REQ-08 : image de la feuille ; textes dans le cartouche, logo dans sa zone, zone
/// vide sans logo.
#[test]
fn req03_req08_image_et_logo() {
    let mut t = T::new("fr");
    t.ok(
        "project.set_info",
        json!({"client": {"name": "M. Martin"}, "designer": {"company_name": "Atelier Exemple"}}),
    );
    let a = t.sheet("compact");
    let Some(mut g) = gpu::open(Adapter::Auto) else {
        return;
    };
    // 2 px par mm : 840 × 594. Cartouche x 230..410, y 10..70 mm → px x 460..820, y 454..574.
    let size = [840, 594];
    let p = t.ws.docs[&t.doc].project.clone();
    let img = render_sheet_with_logo(&mut *g, &p, &t.get_sheet(&a), size, None).unwrap();
    assert!(
        dark_in(&img, 545..815, 460..570) > 200,
        "textes du cartouche"
    );
    // Sans logo : zone du logo vide hors traits et libellé (REQ-08).
    assert_eq!(dark_in(&img, 466..534, 480..568), 0);
    // Logo rouge 40 × 20 px.
    let raster = plancraft_io::underlay::Raster {
        width: 40,
        height: 20,
        rgba: [220u8, 20, 20, 255].repeat(800),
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
    let p = t.ws.docs[&t.doc].project.clone();
    let with = render_sheet_with_logo(&mut *g, &p, &t.get_sheet(&a), size, Some(&png)).unwrap();
    assert!(
        red_in(&with, 462..538, 456..572) > 1000,
        "logo dans sa zone"
    );
    assert_eq!(
        red_in(&with, 545..820, 456..572),
        0,
        "logo hors des autres zones"
    );
}

/// Textes de la scène avec la position de leur repère `(texte, x, y)`.
fn anchored(s: &Scene) -> Vec<(String, f64, f64)> {
    s.items
        .iter()
        .filter_map(|it| {
            let p = it.shape.points().first()?;
            Some((it.text.clone()?, p[0], p[1]))
        })
        .collect()
}

/// S11.8/REQ-03 : le cartouche affiche le dernier indice (« Ind. B ») ; sa date suit.
#[test]
fn s11_8_req03_cartouche_ind_b() {
    let mut t = T::new("fr");
    let a = t.sheet("compact");
    for (d, date) in [("Diffusion", "2026-12-01"), ("Cuisine", "2026-12-13")] {
        t.ok(
            "sheet.revision.add",
            json!({"sheet_ids": [a], "description": d, "date": date}),
        );
    }
    let s = t.scene(&a);
    let txt = anchored(&s);
    // Cartouche compact 180 × 60 mm dans le coin bas droit (x 230..410, y 10..70).
    let inside = |x: f64, y: f64| (230.0..=410.0).contains(&x) && (10.0..=70.0).contains(&y);
    assert!(
        txt.iter().any(|(t, x, y)| t == "B" && inside(*x, *y)),
        "{txt:?}"
    );
    assert!(!txt.iter().any(|(t, x, y)| t == "A" && inside(*x, *y)));
    assert!(txt
        .iter()
        .any(|(t, x, y)| t == "2026-12-13" && inside(*x, *y)));
}

/// S11.8/REQ-04 : la table posée liste les indices du plus récent au plus ancien, sous son
/// en-tête, à partir de son coin haut gauche ; elle remplace le tableau au-dessus du cartouche.
#[test]
fn s11_8_req04_table_posee_b_puis_a() {
    let mut t = T::new("fr");
    let a = t.sheet("compact");
    t.ok(
        "sheet.revision.add",
        json!({"sheet_ids": [a], "description": "Diffusion", "author": "C. P.", "date": "2026-12-01"}),
    );
    t.ok(
        "sheet.revision.add",
        json!({"sheet_ids": [a], "description": "Cuisine déplacée", "date": "2026-12-13"}),
    );
    let above = anchored(&t.scene(&a));
    assert!(above.iter().any(|(s, _, y)| s == "Diffusion" && *y > 70.0));
    t.ok(
        "revision_table.place",
        json!({"sheet_id": a, "position": [20.0, 280.0]}),
    );
    let txt = anchored(&t.scene(&a));
    let y_of = |s: &str| {
        txt.iter()
            .filter(|(t, x, _)| t == s && *x < 160.0)
            .map(|(_, _, y)| *y)
            .next()
            .unwrap_or_else(|| panic!("{s} absent : {txt:?}"))
    };
    let (header, b, a_row) = (y_of("Ind."), y_of("Cuisine déplacée"), y_of("Diffusion"));
    assert!(header > b && b > a_row, "{header} {b} {a_row}");
    assert!(header < 280.0 && a_row > 280.0 - 3.0 * 6.0);
    // Colonne auteur, puisqu'un indice en a un.
    assert!(txt.iter().any(|(s, _, _)| s == "Auteur"));
    assert!(txt.iter().any(|(s, _, _)| s == "C. P."));
    // Plus de tableau au-dessus du cartouche.
    assert!(!txt.iter().any(|(s, x, _)| s == "Diffusion" && *x >= 230.0));
}
