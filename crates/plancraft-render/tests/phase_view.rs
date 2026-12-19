//! Tests de rendu de la story S16.1 : vues de phase (REQ-02 à REQ-05, REQ-07, REQ-08).
//!
//! Maison existante 8 × 6 m, refend existant démoli en x = 4 m, cloison neuve en y = 3 m dans
//! la moitié est. Le verrou sérialise les rendus du binaire (lavapipe, voir tests/gpu/mod.rs).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use base64::Engine;
use plancraft_commands::{CommandError, Env, Registry, Workspace};
use plancraft_model::ViewPhase;
use plancraft_render::command::registry;
use plancraft_render::{Adapter, Image, PlanRenderer};
use serde_json::{json, Value};

static GPU: Mutex<()> = Mutex::new(());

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
}

/// Image et partie du projet montrée.
struct Shot {
    img: Image,
    bbox: [f64; 4],
}

impl Shot {
    /// Pixels de la fenêtre de `r` pixels autour du point `p` (mm) qui vérifient `f`.
    fn near(&self, p: [f64; 2], r: i64, f: impl Fn([u8; 4]) -> bool) -> usize {
        let b = self.bbox;
        let (w, h) = (self.img.width as f64, self.img.height as f64);
        let x = ((p[0] - b[0]) / (b[2] - b[0]) * w) as i64;
        let y = ((b[3] - p[1]) / (b[3] - b[1]) * h) as i64;
        let mut n = 0;
        for yy in (y - r).max(0)..(y + r).min(h as i64) {
            for xx in (x - r).max(0)..(x + r).min(w as i64) {
                if f(self.img.pixel(xx as u32, yy as u32)) {
                    n += 1;
                }
            }
        }
        n
    }

    fn count(&self, f: impl Fn([u8; 4]) -> bool) -> usize {
        let mut n = 0;
        for y in 0..self.img.height {
            for x in 0..self.img.width {
                if f(self.img.pixel(x, y)) {
                    n += 1;
                }
            }
        }
        n
    }
}

/// Teinte en degrés d'une couleur franche (saturation et valeur suffisantes), sinon `None`.
fn hue(c: [u8; 4]) -> Option<f64> {
    let [r, g, b] = [c[0], c[1], c[2]].map(|v| f64::from(v) / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    if max < 0.4 || d / max < 0.45 {
        return None;
    }
    let h = if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    Some(h)
}

/// Jaune du code français et ses mélanges.
fn yellow(c: [u8; 4]) -> bool {
    hue(c).is_some_and(|h| (44.0..70.0).contains(&h))
}

/// Rouge du code français et ses mélanges.
fn red(c: [u8; 4]) -> bool {
    hue(c).is_some_and(|h| !(12.0..345.0).contains(&h))
}

/// Orange (#FF8000).
fn orange(c: [u8; 4]) -> bool {
    hue(c).is_some_and(|h| (22.0..40.0).contains(&h))
}

fn dark(c: [u8; 4]) -> bool {
    c[0] < 90 && c[1] < 90 && c[2] < 90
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
        let mut t = Self { reg, ws, doc };
        let level = t.ws.docs[&t.doc].project.levels[0].id.to_string();
        let mut existing = t.ok(
            "wall.create",
            json!({"level_id": level, "points": [[0, 0], [8000, 0], [8000, 6000], [0, 6000]], "closed": true, "thickness": 200}),
        )["wall_ids"]
            .as_array()
            .unwrap()
            .clone();
        let refend = t.ok(
            "wall.create",
            json!({"level_id": level, "points": [[4000, 0], [4000, 6000]], "thickness": 200}),
        )["wall_ids"][0]
            .clone();
        existing.push(refend.clone());
        t.ok(
            "phase.set",
            json!({"object_ids": existing, "created": "existing"}),
        );
        t.ok("phase.demolish", json!({"object_ids": [refend]}));
        t.ok(
            "wall.create",
            json!({"level_id": level, "points": [[4000, 3000], [8000, 3000]], "thickness": 100}),
        );
        t.ok("view.plan.set", json!({"view_id": "plan", "grid": false}));
        t
    }

    fn ok(&mut self, name: &str, mut input: Value) -> Value {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute(name, input, &mut self.ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output
    }

    fn render(&mut self) -> Result<Option<Shot>, CommandError> {
        let input =
            json!({"doc": self.doc, "width": 900, "height": 700, "bbox": [-500, -500, 8500, 6500]});
        match self.reg.execute("view.render", input, &mut self.ws) {
            Ok(o) => {
                let png = base64::engine::general_purpose::STANDARD
                    .decode(o.output["png_base64"].as_str().unwrap())
                    .unwrap();
                let b = &o.output["bbox"];
                Ok(Some(Shot {
                    img: Image::from_png(&png).expect("PNG valide"),
                    bbox: [0, 1, 2, 3].map(|i| b[i].as_f64().unwrap()),
                }))
            }
            Err(e)
                if e.code == "render_unavailable"
                    && std::env::var_os("PLANCRAFT_REQUIRE_GPU").is_none() =>
            {
                Ok(None)
            }
            Err(e) => Err(e),
        }
    }

    fn phase(&mut self, phase: &str) -> Option<Shot> {
        self.ok("phase.view", json!({"view_id": "plan", "phase": phase}));
        self.render().unwrap()
    }
}

/// Milieu du refend démoli et point de la cloison neuve, à l'écart de l'étiquette de la pièce de
/// droite (S05.3), posée au centre de la pièce en (6 000, 3 000).
const REFEND: [f64; 2] = [4000.0, 1500.0];
const CLOISON: [f64; 2] = [7200.0, 3000.0];

#[test]
fn req02_etat_des_lieux() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = T::new();
    let Some(s) = t.phase("existing") else {
        return;
    };
    // Refend démoli dessiné comme existant, cloison neuve absente, sans code couleur.
    assert!(s.near(REFEND, 14, dark) > 0);
    assert_eq!(s.near(CLOISON, 4, dark), 0);
    assert_eq!(s.count(yellow), 0);
    assert_eq!(s.count(red), 0);
}

#[test]
fn req03_demolition() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = T::new();
    let Some(s) = t.phase("demolition") else {
        return;
    };
    assert!(s.near(REFEND, 8, yellow) > 5, "refend démoli en jaune");
    assert_eq!(s.count(red), 0, "pas de neuf en démolition");
    assert!(
        s.near([0.0, 3000.0], 14, dark) > 0,
        "existant conservé en noir"
    );
}

#[test]
fn req04_projet() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = T::new();
    let Some(s) = t.phase("project") else {
        return;
    };
    assert!(s.near(CLOISON, 8, red) > 5, "cloison neuve en rouge");
    assert_eq!(s.count(yellow), 0, "démolis absents");
    assert_eq!(s.near(REFEND, 4, dark), 0, "refend démoli absent");
}

#[test]
fn req05_superpose() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = T::new();
    let Some(s) = t.phase("overlay") else {
        return;
    };
    assert!(s.near(REFEND, 8, yellow) > 5);
    assert!(s.near(CLOISON, 8, red) > 5);
    assert!(s.near([0.0, 3000.0], 14, dark) > 0);
}

#[test]
fn req07_style_demoli_orange_tirete() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = T::new();
    t.ok(
        "phase.style",
        json!({"state": "demolished", "color": "#FF8000", "line": "dashed"}),
    );
    let Some(s) = t.phase("demolition") else {
        return;
    };
    assert!(s.near(REFEND, 8, orange) > 5);
    assert_eq!(s.count(yellow), 0);
}

#[test]
fn req08_legende_des_phases() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let t = T::new();
    let p = &t.ws.docs[&t.doc].project;
    let level = p.levels[0].id;
    let scene = plancraft_render::phase::legend(p, ViewPhase::Overlay, [0.0, 0.0], 50.0, level);
    // Titre, trois pastilles (une par état) et leurs noms.
    let swatches: Vec<&str> = scene
        .items
        .iter()
        .filter(|i| i.category.starts_with("wall@"))
        .map(|i| i.category.as_str())
        .collect();
    assert_eq!(swatches, ["wall@kept", "wall@demolished", "wall@new"]);
    assert!(scene.items.iter().filter(|i| i.category == "text").count() > 10);
    let demolition =
        plancraft_render::phase::legend(p, ViewPhase::Demolition, [0.0, 0.0], 50.0, level);
    assert_eq!(
        demolition
            .items
            .iter()
            .filter(|i| i.category.starts_with("wall@"))
            .count(),
        2
    );
    let mut r = match PlanRenderer::new(Adapter::Auto) {
        Ok(r) => r,
        Err(_) if std::env::var_os("PLANCRAFT_REQUIRE_GPU").is_none() => return,
        Err(e) => panic!("{e:?}"),
    };
    let mut v = plancraft_commands::view::PlanView {
        viewport: [600, 400],
        grid: false,
        ..Default::default()
    };
    let b = plancraft_render::scene::bbox(scene.items.iter().flat_map(|i| i.shape.points().iter()));
    v.fit(b);
    let img = r.render(&scene, &v, Some(level));
    let s = Shot {
        bbox: v.visible(),
        img,
    };
    assert!(s.count(yellow) > 20);
    assert!(s.count(red) > 20);
    assert!(s.count(dark) > 20);
}

/// Luminance (niveaux de gris d'une impression noir et blanc).
fn luma(c: [u8; 4]) -> f64 {
    0.299 * f64::from(c[0]) + 0.587 * f64::from(c[1]) + 0.114 * f64::from(c[2])
}

/// Part des points du segment `a`–`b` (pas de 20 mm) où le trait est foncé en niveaux de gris.
fn dark_share(s: &Shot, a: [f64; 2], b: [f64; 2]) -> f64 {
    let n = 200;
    let hits = (0..=n)
        .filter(|i| {
            let t = f64::from(*i) / f64::from(n);
            let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            s.near(p, 1, |c| luma(c) < 120.0) > 0
        })
        .count();
    hits as f64 / f64::from(n + 1)
}

#[test]
fn s14_12_req02_trois_traits_en_noir_et_blanc() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = T::new();
    let Some(s) = t.phase("overlay") else {
        return;
    };
    // Existant conservé : trait plein foncé (face intérieure du mur ouest).
    let kept = dark_share(&s, [100.0, 600.0], [100.0, 5400.0]);
    // Démoli : contour tireté foncé (jaune trop clair en gris) : traits et vides.
    let demolished = dark_share(&s, [3900.0, 600.0], [3900.0, 5400.0]);
    // Neuf : trait plein (rouge, foncé en gris) sur aplat.
    let new = dark_share(&s, [4600.0, 3050.0], [7400.0, 3050.0]);
    assert!(kept > 0.95, "existant plein : {kept}");
    assert!(new > 0.95, "neuf plein : {new}");
    assert!(
        demolished > 0.25 && demolished < 0.85,
        "démoli tireté et foncé : {demolished}"
    );
    // Aplat du neuf et hachures du démoli : gris distincts du blanc et du trait.
    let fill_new = s.near([6000.0, 3000.0], 1, |c| (150.0..250.0).contains(&luma(c)));
    assert!(fill_new > 0, "aplat du neuf visible en gris");
}
