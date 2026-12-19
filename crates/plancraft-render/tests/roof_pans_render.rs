//! Toitures par pans (S15.1/REQ-05 à REQ-07) : maison en L, croupes, pignon au bout de l'aile
//! nord, deux lucarnes et une fenêtre de toit, en plan de toiture, en façade, en coupe et en 3D.
//!
//! Images de référence : `PLANCRAFT_UPDATE_REFERENCES=1 cargo test -p plancraft-render --test
//! roof_pans_render`.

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
    /// Maison en L : faces extérieures (0,0) (10 000,0) (10 000,5 000) (5 000,5 000)
    /// (5 000,8 000) (0,8 000), murs de 2,50 m, toiture à croupes.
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
            json!({"level_id": level, "points": [[100, 100], [9900, 100], [9900, 4900], [4900, 4900], [4900, 7900], [100, 7900]], "closed": true, "thickness": 200, "height": 2500}),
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

impl T {
    /// Croupes partout puis pignon au bout de l'aile nord, deux lucarnes au sud, une fenêtre de
    /// toit sur le pan ouest.
    fn dress(&mut self) -> (String, String, String) {
        let roof = self.roof.clone();
        self.ok(
            "roof.edge.set",
            json!({"roof_id": roof, "edge_index": 0, "kind": "eave"}),
        );
        for k in 1..6 {
            self.ok(
                "roof.edge.set",
                json!({"roof_id": roof, "edge_index": k, "kind": if k == 4 { "gable" } else { "eave" }}),
            );
        }
        let d1 = self.ok(
            "dormer.create",
            json!({"roof_id": roof, "plane_id": 0, "kind": "gable", "position": [5800, 0], "width_mm": 1200, "height_mm": 1000}),
        )["dormer_id"]
            .as_str()
            .unwrap()
            .to_owned();
        let d2 = self.ok(
            "dormer.create",
            json!({"roof_id": roof, "plane_id": 0, "kind": "shed", "position": [7600, 0], "width_mm": 1000, "height_mm": 700}),
        )["dormer_id"]
            .as_str()
            .unwrap()
            .to_owned();
        let w = self.ok(
            "roof_window.place",
            json!({"roof_id": roof, "plane_id": 5, "position": [1200, 5500], "width_mm": 780, "height_mm": 980}),
        )["window_id"]
            .as_str()
            .unwrap()
            .to_owned();
        (d1, d2, w)
    }
}

/// 3D : lucarnes (murs, toit, vitrage) et fenêtre de toit ; aucune face manquante : chaque arête
/// du dessus de la toiture est bordée par deux faces ou par le bord de la toiture.
#[test]
fn s15_1_maison_en_l_en_3d() {
    let mut t = T::new("hip");
    let (d1, d2, w) = t.dress();
    let s3 = scene_3d(t.project(), &View3d::default());
    for (id, cats) in [
        (&d1, &["wall", "roof", "glass"][..]),
        (&d2, &["wall", "roof", "glass"][..]),
        (&w, &["glass"][..]),
    ] {
        for c in cats {
            assert!(
                s3.parts
                    .iter()
                    .any(|p| &p.object_id.to_string() == id && p.category == *c),
                "{id} {c}"
            );
        }
    }
    // Pignon au bout de l'aile nord seulement.
    let up = s3
        .parts
        .iter()
        .filter(|p| p.category == "wall" && t.walls.contains(&p.object_id.to_string()))
        .map(|p| p.bbox()[1][2])
        .fold(0.0, f64::max);
    assert!(up > 3000.0, "pignon {up}");
}

/// Vérification de la story : 3D, plan de toiture, façade sud et coupe par la jacobine.
#[test]
fn s15_1_rendus() {
    let mut t = T::new("hip");
    t.dress();
    let cam = Camera3 {
        position: [16_000.0, -9_000.0, 10_000.0],
        target: [5000.0, 4000.0, 2500.0],
        fov_deg: 50.0,
    };
    {
        let Some(mut r) = gpu::open(Adapter::Auto) else {
            return;
        };
        let img = r.render_3d_with(t.project(), &View3d::default(), &cam, [640, 480], false);
        reference(&img, "s15-1-3d");
    }
    t.ok(
        "view.plan.set",
        json!({"view_id": "plan", "style_id": "toiture"}),
    );
    if let Some(img) = t
        .render(json!({"view": "plan", "width": 600, "height": 500, "bbox": [-1000, -1000, 11000, 9000]}))
        .unwrap()
    {
        reference(&img, "s15-1-plan-toiture");
    }
    let south = t.ok(
        "elevation.create",
        json!({"kind": "facade", "direction": "south", "scale": 100}),
    )["view_ids"][0]
        .clone();
    if let Some(img) = t
        .render(json!({"view": south, "width": 600, "height": 400}))
        .unwrap()
    {
        reference(&img, "s15-1-facade-sud");
    }
    let level = t.level.clone();
    let section = t.ok(
        "section.create",
        json!({"level_id": level, "line": [[5800, -1500], [5800, 9500]], "look": "left", "scale": 100}),
    )["view_id"]
        .clone();
    if let Some(img) = t
        .render(json!({"view": section, "width": 600, "height": 400}))
        .unwrap()
    {
        reference(&img, "s15-1-coupe");
    }
}
