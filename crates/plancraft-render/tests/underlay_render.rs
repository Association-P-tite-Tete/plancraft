//! Tests de rendu de la story S12.1 : calque de fond sous les murs à son opacité (REQ-06), page
//! de PDF rasterisée à la finesse du zoom (REQ-09), calque dans `view.render` (REQ-11), traits
//! vectoriels accrochables (REQ-12).
//!
//! Les rendus passent par `gpu::open` (un seul périphérique au travail à la fois, voir
//! tests/gpu/mod.rs).

mod gpu;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use base64::Engine;
use plancraft_commands::view::PlanView;
use plancraft_commands::{CommandError, Env, Registry, Workspace};
use plancraft_io::underlay::{encode_image, minimal_pdf, Kind, Raster};
use plancraft_render::command::registry;
use plancraft_render::tools::{snap, underlay_snap_targets};
use plancraft_render::{plan_scene, Adapter, Image, UnderlayLayer};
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
    level: String,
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
        Self {
            reg,
            ws,
            doc,
            level,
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

    /// Ajoute `bytes` aux ressources puis l'importe en calque ; renvoie son identifiant.
    fn underlay(&mut self, bytes: &[u8], media_type: &str, extra: Value) -> String {
        let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
        let asset = self.ok(
            "asset.add",
            json!({"base64": b64, "media_type": media_type}),
        )["asset_id"]
            .clone();
        let mut input = json!({"level_id": self.level, "asset_id": asset});
        for (k, v) in extra.as_object().unwrap() {
            input[k] = v.clone();
        }
        self.ok("underlay.import", input)["underlay_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }
}

/// Image rouge opaque `w × h`, en PNG.
fn red_png(w: u32, h: u32) -> Vec<u8> {
    encode_image(
        &Raster {
            width: w,
            height: h,
            rgba: [255, 0, 0, 255].repeat((w * h) as usize),
        },
        Kind::Png,
    )
}

fn near(p: [u8; 4], q: [u8; 4], tol: u8) -> bool {
    p.iter().zip(q.iter()).all(|(a, b)| a.abs_diff(*b) <= tol)
}

fn pixel(img: &Image, v: &PlanView, at: [f64; 2]) -> [u8; 4] {
    let s = v.to_screen(at);
    img.pixel(s[0] as u32, s[1] as u32)
}

#[test]
fn s12_1_req06_opacite_sous_les_murs() {
    let mut t = T::new();
    t.ok(
        "wall.create",
        json!({"level_id": t.level, "points": [[0, 0], [4000, 0]], "thickness": 200}),
    );
    // Image de 100 px à 40 mm par pixel : x de −1000 à 3000, y de −3000 à 1000.
    let id = t.underlay(&red_png(100, 100), "image/png", json!({"opacity": 0.5}));
    t.ok(
        "underlay.update",
        json!({"underlay_id": id, "offset": [-1000, 1000], "mm_per_px": 40}),
    );
    let Some(mut r) = gpu::open(Adapter::Auto) else {
        return;
    };
    let d = &t.ws.docs[&t.doc];
    let p = &d.project;
    let u = &p.levels[0].underlays[0];
    let layers = [UnderlayLayer {
        underlay: u,
        bytes: d.assets[&u.asset_id].as_slice(),
    }];
    let scene = plan_scene(p);
    let mut v = PlanView {
        viewport: [300, 300],
        grid: false,
        ..PlanView::default()
    };
    v.fit([-1000.0, -3000.0, 3000.0, 1000.0]);
    let level = Some(p.levels[0].id);
    let plain = r.render_full(&scene, &v, level, None, &[]);
    let img = r.render_full(&scene, &v, level, None, &layers);
    // Hors des murs : rouge à 50 % sur le blanc.
    let empty = pixel(&img, &v, [1500.0, -1500.0]);
    assert!(near(empty, [255, 128, 128, 255], 3), "{empty:?}");
    assert_eq!(pixel(&plain, &v, [1500.0, -1500.0]), [255, 255, 255, 255]);
    // Sur le mur : son remplissage opaque, dessiné par-dessus le calque, inchangé (sans teinte
    // rouge).
    let wall = pixel(&plain, &v, [2000.0, 0.0]);
    assert_eq!(pixel(&img, &v, [2000.0, 0.0]), wall);
    // Hors du calque (dans la marge de cadrage) : blanc.
    assert_eq!(pixel(&img, &v, [3150.0, -1500.0]), [255, 255, 255, 255]);
    assert_eq!(r.underlay_textures, [[100, 100]]);
}

#[test]
fn s12_1_req09_pdf_vectoriel_net_au_zoom() {
    let mut t = T::new();
    // Page de 2 × 1 pouces, un trait fin en diagonale : 300 × 150 px de référence.
    let pdf = minimal_pdf(&[([144.0, 72.0], "0.5 w 0 0 m 144 72 l S")]);
    t.underlay(&pdf, "application/pdf", json!({"opacity": 1.0}));
    let Some(mut r) = gpu::open(Adapter::Auto) else {
        return;
    };
    let d = &t.ws.docs[&t.doc];
    let p = &d.project;
    let u = &p.levels[0].underlays[0];
    assert_eq!((u.width_px, u.height_px), (300, 150));
    let layers = [UnderlayLayer {
        underlay: u,
        bytes: d.assets[&u.asset_id].as_slice(),
    }];
    let scene = plan_scene(p);
    let level = Some(p.levels[0].id);
    let mut v = PlanView {
        viewport: [300, 150],
        grid: false,
        ..PlanView::default()
    };
    // Page entière à l'écran : environ un pixel d'écran par pixel de référence.
    v.fit(u.bbox());
    let k1 = v.px_per_mm() * u.mm_per_px;
    let img = r.render_full(&scene, &v, level, None, &layers);
    let base = r.underlay_textures[0];
    assert!(f64::from(base[0]) / f64::from(u.width_px) >= k1, "{base:?}");
    // Le trait est visible.
    let mid = pixel(&img, &v, u.to_project([150.0, 75.0]));
    assert!(mid[0] < 200, "{mid:?}");
    // Zoom ×4 : la page est rasterisée au moins quatre fois plus fin, toujours au moins un pixel
    // de texture par pixel d'écran.
    let c = u.to_project([150.0, 75.0]);
    v.zoom_at(4.0, c);
    let k4 = v.px_per_mm() * u.mm_per_px;
    let img = r.render_full(&scene, &v, level, None, &layers);
    let fine = r.underlay_textures[0];
    assert!(fine[0] >= 4 * base[0], "{fine:?} / {base:?}");
    assert!(f64::from(fine[0]) / f64::from(u.width_px) >= k4);
    // Rendu net : la largeur du trait à l'écran reste fine (pas de flou de quatre pixels
    // agrandi) ; on compte les pixels sombres sur la colonne du centre.
    let s = v.to_screen(c);
    let dark = (0..img.height)
        .filter(|&y| img.pixel(s[0] as u32, y)[0] < 160)
        .count();
    assert!((1..=8).contains(&dark), "{dark} pixels sombres");
}

#[test]
fn s12_1_req11_view_render_montre_le_calque() {
    let mut t = T::new();
    let id = t.underlay(&red_png(64, 48), "image/png", json!({"opacity": 1.0}));
    // Un seul rendu à la fois dans ce binaire de test : le verrou est tenu pendant le rendu
    // du registre.
    let Some(_gpu) = gpu::open(Adapter::Auto) else {
        return;
    };
    let render = |t: &mut T| -> Image {
        let out = t.ok("view.render", json!({"width": 160, "height": 120}));
        let png = base64::engine::general_purpose::STANDARD
            .decode(out["png_base64"].as_str().unwrap())
            .unwrap();
        Image::from_png(&png).unwrap()
    };
    // Niveau sans objet : la vue cadre le calque, rouge au centre.
    let img = render(&mut t);
    assert!(
        near(img.pixel(80, 60), [255, 0, 0, 255], 2),
        "{:?}",
        img.pixel(80, 60)
    );
    // Calque masqué : plus de rouge.
    t.ok(
        "underlay.update",
        json!({"underlay_id": id, "visible": false}),
    );
    let img = render(&mut t);
    assert!(img
        .rgba
        .chunks_exact(4)
        .all(|p| !(p[0] > 200 && p[1] < 50 && p[2] < 50)));
}

#[test]
fn s12_1_req12_traits_accrochables() {
    let mut t = T::new();
    // Trait horizontal à mi-hauteur d'une page de 1 × 1 pouce.
    let pdf = minimal_pdf(&[([72.0, 72.0], "0 36 m 72 36 l S")]);
    let id = t.underlay(&pdf, "application/pdf", json!({"lines": true}));
    t.ok(
        "underlay.calibrate",
        json!({"underlay_id": id, "p1_px": [0, 75], "p2_px": [150, 75], "distance_mm": 3000,
               "angle_deg": 0, "anchor": {"px": [0, 75], "at": [1000, 2000]}}),
    );
    let p = &t.ws.docs[&t.doc].project;
    let targets = underlay_snap_targets(p, p.levels[0].id);
    assert_eq!(targets.len(), 3);
    // Un clic à 30 mm du trait s'accroche dessus ; près de l'extrémité, sur l'extrémité.
    let q = snap([2500.0, 2030.0], &targets, 50.0);
    assert!(
        (q[0] - 2500.0).abs() < 1e-6 && (q[1] - 2000.0).abs() < 1e-6,
        "{q:?}"
    );
    let q = snap([3990.0, 2010.0], &targets, 50.0);
    assert!(
        (q[0] - 4000.0).abs() < 1e-6 && (q[1] - 2000.0).abs() < 1e-6,
        "{q:?}"
    );
}
