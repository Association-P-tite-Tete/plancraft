//! Tests de la story S06.5 : rendus haute définition (`render.image`) et panoramas 360°
//! (`render.panorama`), marquage des images touchées par un modèle génératif.
//!
//! Les rendus se sérialisent derrière un verrou (lavapipe, voir tests/gpu/mod.rs) et sont
//! sautés sans moteur de rendu, sauf si `PLANCRAFT_REQUIRE_GPU` est posé.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use plancraft_commands::{CommandError, Env, IoError, Registry, Workspace};
use plancraft_render::command::registry;
use plancraft_render::hd::{ai_source_type, png_with_metadata, AiInvolvement, IPTC_SOURCE_TYPES};
use plancraft_render::Image;
use serde_json::{json, Value};

static GPU: Mutex<()> = Mutex::new(());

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

/// Caméra de trois quarts sur la façade sud.
fn camera() -> Value {
    json!({"position": [-6000.0, -9000.0, 6000.0], "target": [4000.0, 3000.0, 1200.0], "fov_deg": 45.0})
}

impl T {
    /// Maison de 8 × 6 m, murs de 20 cm, une porte et une fenêtre au sud.
    fn new() -> Self {
        let reg = registry();
        let env = Arc::new(TestEnv {
            ids: AtomicU64::new(1),
            files: Default::default(),
        });
        let mut ws = Workspace::new(env.clone());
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
            env,
            doc,
            level: level.clone(),
        };
        t.ok(
            "wall.create",
            json!({"level_id": level, "points": [[0, 0], [8000, 0], [8000, 6000], [0, 6000]], "closed": true, "thickness": 200}),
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

    fn file(&self, path: &str) -> Vec<u8> {
        self.env.files.lock().unwrap()[path].clone()
    }

    /// Rendu par `name`, ou `None` sans moteur de rendu.
    fn render(&mut self, name: &str, input: Value) -> Option<(Value, Vec<u8>)> {
        let path = input["path"].as_str().unwrap().to_owned();
        match self.run(name, input) {
            Ok(out) => Some((out, self.file(&path))),
            Err(e)
                if e.code == "render_unavailable"
                    && std::env::var_os("PLANCRAFT_REQUIRE_GPU").is_none() =>
            {
                eprintln!("rendu ignoré : {e:?}");
                None
            }
            Err(e) => panic!("{name} : {e:?}"),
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

/// Moyenne des trois canaux d'une zone `[x, y, largeur, hauteur]`.
fn mean(img: &Image, r: [u32; 4]) -> f64 {
    let mut sum = 0.0;
    for y in r[1]..r[1] + r[3] {
        for x in r[0]..r[0] + r[2] {
            let p = img.pixel(x, y);
            sum += f64::from(p[0]) + f64::from(p[1]) + f64::from(p[2]);
        }
    }
    sum / (3.0 * f64::from(r[2] * r[3]))
}

#[test]
fn req01_image_8k() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = T::new();
    let Some((out, png)) = t.render(
        "render.image",
        json!({"camera": camera(), "width_px": 7680, "height_px": 4320, "path": "/r/8k.png"}),
    ) else {
        return;
    };
    assert_eq!(out["width_px"], 7680);
    let img = Image::from_png(&png).unwrap();
    assert_eq!((img.width, img.height), (7680, 4320));
}

#[test]
fn req02_req06_rendu_de_reference_sans_ia() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = T::new();
    let Some((out, png)) = t.render(
        "render.image",
        json!({"camera": camera(), "width_px": 640, "height_px": 360, "path": "/r/ref.png"}),
    ) else {
        return;
    };
    assert_eq!(out["ai_generated"], false);
    assert_eq!(ai_source_type(&png), None, "aucune métadonnée IA");
    let img = Image::from_png(&png).unwrap();
    reference(&img, "s06-5-rendu");
}

#[test]
fn req03_panorama_equirectangulaire() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = T::new();
    let level = t.level.clone();
    let Some((out, png)) = t.render(
        "render.panorama",
        json!({"position": [4000.0, 3000.0], "level_id": level, "width_px": 8192, "path": "/r/pano.png"}),
    ) else {
        return;
    };
    assert_eq!(
        (out["width_px"].clone(), out["height_px"].clone()),
        (json!(8192), json!(4096))
    );
    let img = Image::from_png(&png).unwrap();
    assert_eq!((img.width, img.height), (8192, 4096));
    // Sans couture : les bords gauche et droit se rejoignent, et le passage d'une face à la
    // suivante (45° de part et d'autre du milieu) ne fait pas de saut.
    let rows = [1500, 2048, 2600];
    for y in rows {
        let (a, b) = (img.pixel(0, y), img.pixel(img.width - 1, y));
        for k in 0..3 {
            assert!(
                (i32::from(a[k]) - i32::from(b[k])).abs() <= 12,
                "bord {y} : {a:?} {b:?}"
            );
        }
        let seam = img.width / 2 + img.width / 8;
        let (a, b) = (img.pixel(seam - 1, y), img.pixel(seam, y));
        for k in 0..3 {
            assert!(
                (i32::from(a[k]) - i32::from(b[k])).abs() <= 12,
                "face {y} : {a:?} {b:?}"
            );
        }
    }
    // Petit panorama de référence, dehors au sud-ouest : ciel, sol et maison au nord-est.
    let level = t.level.clone();
    if let Some((_, png)) = t.render(
        "render.panorama",
        json!({"position": [-3000.0, -4000.0], "level_id": level, "width_px": 1024, "path": "/r/pano-ref.png"}),
    ) {
        reference(&Image::from_png(&png).unwrap(), "s06-5-panorama");
    }
}

#[test]
fn req04_metadonnee_ia_presente() {
    let img = Image {
        width: 4,
        height: 2,
        rgba: vec![200; 4 * 2 * 4],
    };
    let generated = png_with_metadata(&img, Some((AiInvolvement::Generated, "Modèle d'essai")));
    assert_eq!(
        ai_source_type(&generated).as_deref(),
        Some(format!("{IPTC_SOURCE_TYPES}trainedAlgorithmicMedia").as_str())
    );
    let retouched = png_with_metadata(&img, Some((AiInvolvement::Retouched, "Modèle d'essai")));
    assert!(ai_source_type(&retouched)
        .unwrap()
        .ends_with("compositeWithTrainedAlgorithmicMedia"));
    // L'image reste lisible et identique.
    assert_eq!(Image::from_png(&generated).unwrap().rgba, img.rgba);
    assert_eq!(ai_source_type(&png_with_metadata(&img, None)), None);
}

#[test]
fn req05_mention_image_non_contractuelle() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = T::new();
    let base = json!({"camera": camera(), "width_px": 640, "height_px": 360});
    let mut plain = base.clone();
    plain["path"] = json!("/r/sans.png");
    let Some((_, without)) = t.render("render.image", plain) else {
        return;
    };
    let mut marked = base;
    marked["path"] = json!("/r/avec.png");
    marked["watermark"] = json!(true);
    let (_, with) = t.render("render.image", marked).unwrap();
    let (a, b) = (
        Image::from_png(&without).unwrap(),
        Image::from_png(&with).unwrap(),
    );
    // Coin bas droit changé, coin haut gauche intact.
    let corner = [640 - 200, 360 - 20, 190, 14];
    assert!((mean(&a, corner) - mean(&b, corner)).abs() > 5.0);
    assert_eq!(mean(&a, [0, 0, 100, 60]), mean(&b, [0, 0, 100, 60]));
    reference(&b, "s06-5-mention");
}

#[test]
fn req07_taille_excessive_refusee() {
    let mut t = T::new();
    let e = t
        .run(
            "render.image",
            json!({"camera": camera(), "width_px": 10000, "height_px": 10000, "path": "/r/x.png"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "render_too_large");
    // Portrait accepté dans les mêmes bornes, mais pas au-delà.
    let e = t
        .run(
            "render.image",
            json!({"width_px": 4321, "height_px": 7680, "path": "/r/x.png"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "render_too_large");
    let e = t
        .run(
            "render.panorama",
            json!({"position": [0.0, 0.0], "width_px": 16384, "path": "/r/x.png"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "render_too_large");
}
