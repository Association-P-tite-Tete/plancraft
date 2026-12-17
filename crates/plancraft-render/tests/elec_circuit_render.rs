//! Tests de rendu de la story S08.3 : schéma unifilaire d'un tableau (`view.render` sur
//! l'identifiant du tableau) et numéros de circuit près des appareils en plan.
//!
//! Images de référence : `PLANCRAFT_UPDATE_REFERENCES=1 cargo test -p plancraft-render --test
//! elec_circuit_render`.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use base64::Engine;
use plancraft_commands::{CommandError, Env, Registry, Workspace};
use plancraft_render::command::registry;
use plancraft_render::text::TEXT_ANCHOR;
use plancraft_render::{plan_scene, Image};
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
    level: String,
}

impl T {
    /// Pièce de 6000 × 4000 (murs de 200) : un tableau, un différentiel 30 mA type A, un
    /// parafoudre, trois circuits (prises, éclairage, plaque de cuisson) et leurs appareils.
    fn new() -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg
            .execute(
                "project.new",
                json!({"name": "Maison", "country": "FR"}),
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
            doc,
            level,
        };
        let l = t.level.clone();
        t.ok(
            "wall.create",
            json!({"level_id": l, "points": [[-100, -100], [6100, -100], [6100, 4100], [-100, 4100]], "closed": true, "thickness": 200}),
        );
        t
    }

    fn ok(&mut self, name: &str, mut input: Value) -> Value {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute(name, input, &mut self.ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output
    }

    fn place(&mut self, kind: &str, point: [f64; 2]) -> Value {
        let l = self.level.clone();
        self.ok(
            "elec.place",
            json!({"level_id": l, "kind": kind, "point": point}),
        )["device_id"]
            .clone()
    }

    fn panel(&mut self, point: [f64; 2]) -> Value {
        let l = self.level.clone();
        self.ok(
            "elec.panel.create",
            json!({"level_id": l, "point": point, "rows": 2, "gtl": true}),
        )["panel_id"]
            .clone()
    }

    fn circuit(&mut self, panel: &Value, usage: &str, rcd: Option<&Value>, devices: &[Value]) {
        let mut input = json!({"panel_id": panel, "usage": usage});
        if let Some(r) = rcd {
            input["rcd_id"] = r.clone();
        }
        let id = self.ok("elec.circuit.create", input)["circuit_id"].clone();
        if !devices.is_empty() {
            self.ok(
                "elec.circuit.assign",
                json!({"circuit_id": id, "device_ids": devices}),
            );
        }
    }

    /// Tableau complet ; renvoie son identifiant.
    fn equip(&mut self) -> Value {
        let panel = self.panel([5800.0, 2000.0]);
        let rcd = self.ok(
            "elec.panel.add_device",
            json!({"panel_id": panel, "kind": "rcd", "rcd_type": "A", "sensitivity_ma": 30}),
        )["equipment_id"]
            .clone();
        self.ok(
            "elec.panel.add_device",
            json!({"panel_id": panel, "kind": "surge"}),
        );
        let sockets: Vec<Value> = (0..3)
            .map(|i| self.place("socket", [800.0 + 1500.0 * f64::from(i), 0.0]))
            .collect();
        let light = self.place("ceiling_light", [3000.0, 2000.0]);
        let plate = self.place("hob", [0.0, 2500.0]);
        self.circuit(&panel, "sockets", Some(&rcd), &sockets);
        self.circuit(&panel, "lighting", Some(&rcd), &[light]);
        self.circuit(&panel, "cooking", None, &[plate]);
        panel
    }

    /// Rendu, ou `None` sans moteur de rendu (sauf si `PLANCRAFT_REQUIRE_GPU` est posé).
    fn render(&mut self, mut input: Value) -> Result<Option<(Value, Image)>, CommandError> {
        input["doc"] = self.doc.clone().into();
        match self.reg.execute("view.render", input, &mut self.ws) {
            Ok(o) => {
                let png = base64::engine::general_purpose::STANDARD
                    .decode(o.output["png_base64"].as_str().unwrap())
                    .unwrap();
                let img = Image::from_png(&png).expect("PNG valide");
                Ok(Some((o.output, img)))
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

    fn anchors(&self) -> Vec<String> {
        let p = &self.ws.docs[&self.doc].project;
        plan_scene(p)
            .items
            .iter()
            .filter(|i| i.category == TEXT_ANCHOR)
            .filter_map(|i| i.text.clone())
            .collect()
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

fn dark_px(img: &Image) -> usize {
    (0..img.height)
        .flat_map(|y| (0..img.width).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let p = img.pixel(x, y);
            p[0] < 128 && p[1] < 128 && p[2] < 128
        })
        .count()
}

/// REQ-07 : schéma unifilaire du tableau rendu en vue vectorielle (image de référence).
#[test]
fn s08_3_schema_unifilaire() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = T::new();
    let panel = t.equip();
    let Some((_, img)) = t
        .render(json!({"view": panel, "width": 700, "height": 500}))
        .unwrap()
    else {
        return;
    };
    assert!(dark_px(&img) > 100, "{}", dark_px(&img));
    reference(&img, "s08-3-schema");
}

/// REQ-08 : numéro de circuit près de chaque appareil rattaché, préfixé du rang du tableau quand
/// le projet en a plusieurs ; image de référence du plan.
#[test]
fn s08_3_reperage_en_plan() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = T::new();
    t.equip();
    let marks: Vec<String> = t
        .anchors()
        .into_iter()
        .filter(|s| s.starts_with('C'))
        .collect();
    assert_eq!(marks.iter().filter(|s| *s == "C1").count(), 3, "{marks:?}");
    assert_eq!(marks.iter().filter(|s| *s == "C2").count(), 1);
    assert_eq!(marks.iter().filter(|s| *s == "C3").count(), 1);
    let doc = t.doc.clone();
    let elec = t
        .reg
        .execute("view.list", json!({"doc": doc}), &mut t.ws)
        .unwrap()
        .output["views"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["builtin"] == "electrical")
        .unwrap()["view_id"]
        .clone();
    let rendered = t
        .render(json!({"view": elec, "width": 760, "height": 560}))
        .unwrap();
    if let Some((_, img)) = rendered {
        // Numéros en bleu.
        let blue = (0..img.height).any(|y| {
            (0..img.width).any(|x| {
                let q = img.pixel(x, y);
                q[2] > 120 && q[0] < 80 && q[1] < 120
            })
        });
        assert!(blue);
        reference(&img, "s08-3-plan");
    }
    // Second tableau : préfixe du rang.
    let second = t.panel([5800.0, 3500.0]);
    let s = t.place("socket", [5500.0, 4000.0]);
    t.circuit(&second, "sockets", None, &[s]);
    let anchors = t.anchors();
    assert!(anchors.iter().any(|s| s == "1.C1"), "{anchors:?}");
    assert!(anchors.iter().any(|s| s == "2.C1"), "{anchors:?}");
}
