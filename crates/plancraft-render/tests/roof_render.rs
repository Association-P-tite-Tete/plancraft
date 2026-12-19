//! Toitures simples (S15.4/REQ-09) : pans et pignons en 3D, en façade et en coupe ; maison
//! 10 × 8 m, deux pans à 35°, débords de 400 (égout) et 300 (rive).
//!
//! Images de référence : `PLANCRAFT_UPDATE_REFERENCES=1 cargo test -p plancraft-render --test
//! roof_render`.

mod gpu;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use base64::Engine;
use plancraft_commands::view3d::View3d;
use plancraft_commands::{CommandError, Env, Registry, Workspace};
use plancraft_geom::view3d::Camera3;
use plancraft_model::Project;
use plancraft_render::model3d::scene_3d;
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
    level: String,
    roof: String,
    walls: Vec<String>,
}

impl T {
    /// Maison de référence : faces extérieures 10 × 8 m, murs de 2,50 m, toiture deux pans.
    fn new(shape: &str) -> Self {
        let reg = plancraft_render::command::registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg
            .execute("project.new", json!({"name": "Maison"}), &mut ws)
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let level = ws.docs[&doc].project.levels[0].id.to_string();
        let mut t = Self {
            reg,
            ws,
            doc,
            level,
            roof: String::new(),
            walls: Vec::new(),
        };
        let level = t.level.clone();
        t.walls = t.ok(
            "wall.create",
            json!({"level_id": level, "points": [[100, 100], [9900, 100], [9900, 7900], [100, 7900]], "closed": true, "thickness": 200, "height": 2500}),
        )["wall_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect();
        t.roof = t.ok(
            "roof.generate",
            json!({"level_id": level, "shape": shape, "pitch_deg": 35, "eave_overhang": 400, "verge_overhang": 300, "thickness": 250}),
        )["roof_id"]
            .as_str()
            .unwrap()
            .to_owned();
        t
    }

    fn ok(&mut self, name: &str, mut input: Value) -> Value {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute(name, input, &mut self.ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output
    }

    fn project(&self) -> &Project {
        &self.ws.docs[&self.doc].project
    }

    /// Rendu, ou `None` sans moteur de rendu (sauf si `PLANCRAFT_REQUIRE_GPU` est posé).
    fn render(&mut self, mut input: Value) -> Result<Option<Image>, CommandError> {
        input["doc"] = self.doc.clone().into();
        match self.reg.execute("view.render", input, &mut self.ws) {
            Ok(o) => {
                let png = base64::engine::general_purpose::STANDARD
                    .decode(o.output["png_base64"].as_str().unwrap())
                    .unwrap();
                Ok(Some(Image::from_png(&png).expect("PNG valide")))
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
}

fn reference(img: &Image, name: &str) {
    let path = format!("{}/tests/references/{name}.png", env!("CARGO_MANIFEST_DIR"));
    if std::env::var_os("PLANCRAFT_UPDATE_REFERENCES").is_some() {
        std::fs::write(&path, img.to_png()).unwrap();
        return;
    }
    let expected = Image::from_png(&std::fs::read(&path).expect("image de référence")).unwrap();
    let d = img.difference(&expected, 64);
    if d > 0.01 {
        let out = std::env::temp_dir().join(format!("plancraft-{name}-obtenu.png"));
        std::fs::write(&out, img.to_png()).unwrap();
        panic!(
            "{name} : {:.2} % des pixels diffèrent (image obtenue : {})",
            d * 100.0,
            out.display()
        );
    }
}

/// 3D : la toiture couvre le rectangle et ses débords, son faîtage au bon niveau ; les murs
/// pignons ont un morceau au-dessus de 2,50 m ; quatre pans sans pignon.
#[test]
fn s15_4_toiture_en_3d() {
    let t = T::new("gable");
    let s3 = scene_3d(t.project(), &View3d::default());
    let roof: Vec<_> = s3
        .parts
        .iter()
        .filter(|p| p.category == "roof" && p.object_id.to_string() == t.roof)
        .collect();
    assert_eq!(roof.len(), 1);
    let [lo, hi] = roof[0].bbox();
    assert!((lo[0] + 300.0).abs() < 1e-6 && (hi[0] - 10_300.0).abs() < 1e-6);
    assert!((lo[1] + 400.0).abs() < 1e-6 && (hi[1] - 8_400.0).abs() < 1e-6);
    let tan = 35f64.to_radians().tan();
    let top = 2500.0 + 250.0 / 35f64.to_radians().cos() + 4000.0 * tan;
    assert!((hi[2] - top).abs() < 1e-6);
    assert!(
        (lo[2] - (2500.0 - 400.0 * tan)).abs() < 1e-6,
        "égout sous le haut des murs"
    );
    for w in [&t.walls[1], &t.walls[3]] {
        let up = s3
            .parts
            .iter()
            .filter(|p| p.category == "wall" && &p.object_id.to_string() == w)
            .map(|p| p.bbox()[1][2])
            .fold(0.0, f64::max);
        assert!((up - (2500.0 + 4000.0 * tan)).abs() < 1e-6, "pignon {up}");
    }
    let t = T::new("hip");
    let s3 = scene_3d(t.project(), &View3d::default());
    let up = s3
        .parts
        .iter()
        .filter(|p| p.category == "wall")
        .map(|p| p.bbox()[1][2])
        .fold(0.0, f64::max);
    assert!((up - 2500.0).abs() < 1e-6, "pas de pignon");
}

/// Vérification de la story : vue 3D (débords), façade pignon (pente) et coupe transversale.
#[test]
fn s15_4_rendus() {
    let mut t = T::new("gable");
    let cam = Camera3 {
        position: [17_000.0, -9_000.0, 9_000.0],
        target: [5000.0, 4000.0, 2500.0],
        fov_deg: 50.0,
    };
    {
        let Some(mut r) = gpu::open(Adapter::Auto) else {
            return;
        };
        let img = r.render_3d_with(t.project(), &View3d::default(), &cam, [640, 480], false);
        reference(&img, "s15-4-3d");
    }
    let east = t.ok(
        "elevation.create",
        json!({"kind": "facade", "direction": "east", "scale": 100}),
    )["view_ids"][0]
        .clone();
    if let Some(img) = t
        .render(json!({"view": east, "width": 600, "height": 400}))
        .unwrap()
    {
        reference(&img, "s15-4-facade-pignon");
    }
    let level = t.level.clone();
    let section = t.ok(
        "section.create",
        json!({"level_id": level, "line": [[5000, -1500], [5000, 9500]], "look": "left", "scale": 100}),
    )["view_id"]
        .clone();
    if let Some(img) = t
        .render(json!({"view": section, "width": 600, "height": 400}))
        .unwrap()
    {
        reference(&img, "s15-4-coupe");
    }
}
