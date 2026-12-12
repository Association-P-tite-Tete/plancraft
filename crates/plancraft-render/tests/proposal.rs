//! Tests de rendu de la story S13.2 : `proposal.preview` (REQ-02, REQ-03).
//!
//! Maison 8 × 6 m coupée en deux par une cloison en x = 4 m ; la proposition supprime la
//! cloison. Les rendus passent par le registre complet, derrière le verrou de tests/gpu/mod.rs.

mod gpu;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use base64::Engine;
use plancraft_commands::{Env, Registry, Workspace};
use plancraft_render::command::registry;
use plancraft_render::proposal::side_by_side;
use plancraft_render::{Adapter, Image};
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
    partition: String,
    proposal: String,
}

impl T {
    fn new() -> Self {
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
        reg.execute(
            "wall.create",
            json!({"doc": doc, "level_id": level, "points": [[0, 0], [8000, 0], [8000, 6000], [0, 6000]], "closed": true, "thickness": 200}),
            &mut ws,
        )
        .unwrap();
        let partition = reg
            .execute(
                "partition.create",
                json!({"doc": doc, "level_id": level, "points": [[4000, 100], [4000, 5900]]}),
                &mut ws,
            )
            .unwrap()
            .output["wall_ids"][0]
            .as_str()
            .unwrap()
            .to_owned();
        let proposal = reg
            .execute(
                "proposal.create",
                json!({"doc": doc, "title": "Ouvrir la cuisine", "steps": [{"command": "wall.delete", "input": {"wall_id": partition}}]}),
                &mut ws,
            )
            .unwrap()
            .output["proposal_id"]
            .as_str()
            .unwrap()
            .to_owned();
        Self {
            reg,
            ws,
            doc,
            partition,
            proposal,
        }
    }

    fn preview(&mut self, mut input: Value) -> (Value, Image) {
        input["doc"] = self.doc.clone().into();
        input["proposal_id"] = self.proposal.clone().into();
        let out = self
            .reg
            .execute("proposal.preview", input, &mut self.ws)
            .unwrap()
            .output;
        let png = base64::engine::general_purpose::STANDARD
            .decode(out["png_base64"].as_str().unwrap())
            .unwrap();
        (out, Image::from_png(&png).expect("PNG valide"))
    }
}

fn dark(p: [u8; 4]) -> bool {
    p[0] < 128 && p[1] < 128 && p[2] < 128
}

/// Pixels sombres d'une bande verticale centrée en `x`, entre 20 % et 35 % de la hauteur (au
/// nord de la maison, loin des noms des pièces).
fn dark_band(img: &Image, x: u32) -> usize {
    let (y0, y1) = (img.height / 5, img.height * 35 / 100);
    (x.saturating_sub(3)..=x + 3)
        .flat_map(|x| (y0..y1).map(move |y| (x, y)))
        .filter(|(x, y)| dark(img.pixel(*x, *y)))
        .count()
}

#[test]
fn req02_apercu_et_differences() {
    let Some(_gpu) = gpu::open(Adapter::Auto) else {
        return;
    };
    let mut t = T::new();
    let (out, img) = t.preview(json!({}));
    assert_eq!((img.width, img.height), (1024, 768));
    assert_eq!(out["compare"], false);
    let removed: Vec<&str> = out["diff"]["removed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["id"].as_str().unwrap())
        .collect();
    assert!(removed.contains(&t.partition.as_str()), "{out:?}");
    // L'image montre la proposition : plus de cloison au milieu de la maison.
    assert_eq!(dark_band(&img, img.width / 2), 0);
    // L'original est intact et la cloison y est dessinée.
    let current = t
        .reg
        .execute(
            "view.render",
            json!({"doc": t.doc, "view": "plan"}),
            &mut t.ws,
        )
        .unwrap()
        .output;
    let png = base64::engine::general_purpose::STANDARD
        .decode(current["png_base64"].as_str().unwrap())
        .unwrap();
    let before = Image::from_png(&png).unwrap();
    assert!(dark_band(&before, before.width / 2) > 0);
}

#[test]
fn req03_avant_apres() {
    let Some(_gpu) = gpu::open(Adapter::Auto) else {
        return;
    };
    let mut t = T::new();
    let (out, img) = t.preview(json!({"compare": true, "width": 400, "height": 300}));
    assert_eq!(out["compare"], true);
    assert_eq!((img.width, img.height), (804, 300));
    // À gauche l'état actuel (cloison), à droite l'état proposé (sans cloison), même cadrage.
    assert!(dark_band(&img, 200) > 0, "cloison à gauche");
    assert_eq!(dark_band(&img, 604), 0, "pas de cloison à droite");
    // Les murs extérieurs sont aux mêmes places des deux côtés.
    let row = img.height / 4;
    let left: Vec<bool> = (0..400).map(|x| dark(img.pixel(x, row))).collect();
    let right: Vec<bool> = (404..804).map(|x| dark(img.pixel(x, row))).collect();
    let walls = |v: &[bool]| (v.iter().position(|d| *d), v.iter().rposition(|d| *d));
    assert_eq!(walls(&left), walls(&right));
    // Trop large une fois doublée.
    let e = t
        .reg
        .execute(
            "proposal.preview",
            json!({"doc": t.doc, "proposal_id": t.proposal, "compare": true, "width": 3000}),
            &mut t.ws,
        )
        .unwrap_err();
    assert_eq!(e.code, "image_too_large");
}

#[test]
fn proposition_inconnue() {
    let mut t = T::new();
    let e = t
        .reg
        .execute(
            "proposal.preview",
            json!({"doc": t.doc, "proposal_id": "inconnue"}),
            &mut t.ws,
        )
        .unwrap_err();
    assert_eq!(e.code, "proposal_not_found");
}

#[test]
fn cote_a_cote() {
    let a = Image {
        width: 2,
        height: 1,
        rgba: vec![0, 0, 0, 255, 0, 0, 0, 255],
    };
    let b = Image {
        width: 1,
        height: 2,
        rgba: vec![10, 10, 10, 255, 20, 20, 20, 255],
    };
    let c = side_by_side(&a, &b);
    assert_eq!((c.width, c.height), (7, 2));
    assert_eq!(c.pixel(0, 0), [0, 0, 0, 255]);
    assert_eq!(c.pixel(1, 1), [255, 255, 255, 255]);
    assert_eq!(c.pixel(3, 1), [96, 96, 96, 255]);
    assert_eq!(c.pixel(6, 1), [20, 20, 20, 255]);
}
