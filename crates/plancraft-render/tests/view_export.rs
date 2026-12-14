//! Tests de la story S12.10 : `view.export`, vue en SVG à l'échelle ou en PNG haute définition.
//!
//! Chaque test passe par le registre complet ; les rendus PNG se sérialisent derrière un
//! verrou (lavapipe, voir tests/gpu/mod.rs) et sont sautés sans moteur de rendu, sauf si
//! `PLANCRAFT_REQUIRE_GPU` est posé.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use plancraft_commands::{CommandError, Env, IoError, Registry, Workspace};
use plancraft_render::command::registry;
use plancraft_render::Image;
use serde_json::{json, Value};

static GPU: Mutex<()> = Mutex::new(());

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
    /// Pièce de 5 × 4 m fermée par des murs de 20 cm, cotée automatiquement.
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
        let mut t = Self {
            reg,
            ws,
            env,
            doc,
            level: level.clone(),
        };
        t.ok(
            "wall.create",
            json!({"level_id": level, "points": [[0, 0], [5000, 0], [5000, 4000], [0, 4000]], "closed": true, "thickness": 200}),
        );
        t.ok("dimension.auto", json!({"view_id": "plan"}));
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

    fn svg(&mut self, input: Value) -> (Value, String) {
        let mut input = input;
        input["format"] = json!("svg");
        input["path"] = json!("/sortie/vue.svg");
        let out = self.ok("view.export", input);
        let svg = String::from_utf8(self.file("/sortie/vue.svg")).unwrap();
        (out, svg)
    }

    /// PNG exporté, ou `None` sans moteur de rendu (sauf si `PLANCRAFT_REQUIRE_GPU` est posé).
    fn png(&mut self, input: Value) -> Option<(Value, Image)> {
        let mut input = input;
        input["format"] = json!("png");
        input["path"] = json!("/sortie/vue.png");
        match self.run("view.export", input) {
            Ok(out) => {
                let img = Image::from_png(&self.file("/sortie/vue.png")).expect("PNG RGBA");
                Some((out, img))
            }
            Err(e)
                if e.code == "render_unavailable"
                    && std::env::var_os("PLANCRAFT_REQUIRE_GPU").is_none() =>
            {
                None
            }
            Err(e) => panic!("view.export : {e:?}"),
        }
    }
}

/// Attribut `name="…"` de la balise ouvrante `tag`.
fn attr(svg: &str, tag: &str, name: &str) -> String {
    let start = svg.find(&format!("<{tag} ")).expect("balise");
    let open = &svg[start..start + svg[start..].find('>').unwrap()];
    let key = format!(" {name}=\"");
    let at = open.find(&key).expect("attribut") + key.len();
    open[at..at + open[at..].find('"').unwrap()].to_owned()
}

/// Contenu du groupe `<g id="id">`.
fn group<'a>(svg: &'a str, id: &str) -> &'a str {
    let start = svg
        .find(&format!("<g id=\"{id}\">"))
        .unwrap_or_else(|| panic!("groupe {id}"));
    let end = start + svg[start..].find("</g>").unwrap();
    &svg[start..end]
}

/// Abscisses des points des tracés d'un morceau de SVG.
fn xs(part: &str) -> Vec<f64> {
    let mut out = Vec::new();
    for d in part.split(" d=\"").skip(1) {
        let d = &d[..d.find('"').unwrap()];
        for cmd in d.split(['M', 'L']).filter(|s| !s.is_empty()) {
            let x = cmd.trim_end_matches('Z').split(' ').next().unwrap();
            out.push(x.parse::<f64>().unwrap());
        }
    }
    out
}

fn dark_px(img: &Image) -> usize {
    img.rgba
        .chunks_exact(4)
        .filter(|p| p[3] > 128 && p[0] < 128 && p[1] < 128 && p[2] < 128)
        .count()
}

/// REQ-01 : plan du rez-de-chaussée en SVG vectoriel : murs et cotes en tracés, textes en
/// vrais textes (police déclarée), sans image.
#[test]
fn req01_svg_vectoriel() {
    let mut t = T::new();
    let (out, svg) = t.svg(json!({"view": "plan"}));
    assert_eq!(out["unit"], "mm");
    assert!(svg.starts_with("<?xml"));
    assert!(svg.contains("<svg xmlns=\"http://www.w3.org/2000/svg\""));
    assert!(group(&svg, "walls").contains("<path "));
    assert!(group(&svg, "dimensions").contains("<path "));
    assert!(svg.contains("<text "), "textes en vrais textes");
    assert!(svg.contains("font-family=\"DejaVu Sans, sans-serif\""));
    assert!(!svg.contains("<image"));
    // Texte d'une cote : 500 cm ou 5000 mm selon les unités, écrit en clair.
    let texts: Vec<&str> = svg
        .split("<text ")
        .skip(1)
        .map(|s| &s[s.find('>').unwrap() + 1..s.find("</text>").unwrap()])
        .collect();
    assert!(
        texts.iter().any(|s| s.chars().any(|c| c.is_ascii_digit())),
        "{texts:?}"
    );
}

/// REQ-02 : au 1:50, un mur de 5000 mm mesure 100 mm dans le SVG.
#[test]
fn req02_echelle() {
    let mut t = T::new();
    let (out, svg) = t.svg(json!({"view": "plan", "scale": "1:50"}));
    assert_eq!(out["scale"], "1:50");
    let width_mm: f64 = attr(&svg, "svg", "width")
        .trim_end_matches("mm")
        .parse()
        .unwrap();
    let view_box: Vec<f64> = attr(&svg, "svg", "viewBox")
        .split(' ')
        .map(|v| v.parse().unwrap())
        .collect();
    let mm_per_unit = width_mm / view_box[2];
    assert!((out["width"].as_f64().unwrap() - width_mm).abs() < 1e-3);
    // Contour des murs : de -100 à 5100 mm (nus extérieurs), soit 5200 mm ; axe de 5000 mm.
    let walls = xs(group(&svg, "walls"));
    let span = walls.iter().cloned().fold(f64::MIN, f64::max)
        - walls.iter().cloned().fold(f64::MAX, f64::min);
    assert!(
        (span * mm_per_unit - 104.0).abs() < 0.01,
        "{}",
        span * mm_per_unit
    );
    assert!((5000.0 * mm_per_unit - 100.0).abs() < 1e-9);
    // Au 1:100, deux fois plus petit.
    let (_, svg100) = t.svg(json!({"view": "plan", "scale": "1:100"}));
    let w100: f64 = attr(&svg100, "svg", "width")
        .trim_end_matches("mm")
        .parse()
        .unwrap();
    let vb100: f64 = attr(&svg100, "svg", "viewBox")
        .split(' ')
        .nth(2)
        .unwrap()
        .parse()
        .unwrap();
    assert!((5000.0 * w100 / vb100 - 50.0).abs() < 1e-9);
}

/// REQ-03 : éléments regroupés par catégorie dans des groupes nommés, chacun une seule fois.
#[test]
fn req03_groupes_par_categorie() {
    let mut t = T::new();
    let (_, svg) = t.svg(json!({"view": "plan"}));
    for id in ["walls", "dimensions", "labels"] {
        assert_eq!(svg.matches(&format!("<g id=\"{id}\">")).count(), 1, "{id}");
    }
    assert!(group(&svg, "walls").contains("<title>Murs</title>"));
    // Le nom de la pièce est un texte du groupe des étiquettes.
    assert!(group(&svg, "labels").contains("<text "));
}

/// REQ-01 : élévation et coupe aussi ; identifiant obligatoire.
#[test]
fn req01_elevation_et_coupe() {
    let mut t = T::new();
    let level = t.level.clone();
    let e = t.ok(
        "elevation.create",
        json!({"kind": "facade", "direction": "south", "scale": 100}),
    )["view_ids"][0]
        .clone();
    let (_, svg) = t.svg(json!({"view": "elevation", "view_id": e}));
    assert!(svg.contains("<path "));
    let s = t.ok(
        "section.create",
        json!({"level_id": level, "line": [[2500, -1000], [2500, 5000]], "look": "left"}),
    )["view_id"]
        .clone();
    let (_, svg) = t.svg(json!({"view": "section", "view_id": s}));
    assert!(svg.contains("<path "));
    let err = t
        .run(
            "view.export",
            json!({"view": "section", "format": "svg", "path": "/x.svg"}),
        )
        .unwrap_err();
    assert_eq!(
        (err.code.as_str(), err.path.as_str()),
        ("invalid_input", "/view_id")
    );
}

/// REQ-04 : PNG de la vue 3D à la résolution demandée.
#[test]
fn req04_png_3d_3840x2160() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = T::new();
    let Some((out, img)) = t.png(json!({"view": "3d", "width_px": 3840, "height_px": 2160})) else {
        return;
    };
    assert_eq!((img.width, img.height), (3840, 2160));
    assert_eq!(
        (out["width"].as_f64(), out["unit"].as_str()),
        (Some(3840.0), Some("px"))
    );
}

/// REQ-04 : PNG du plan aux proportions du dessin, et au-delà d'une tuile de rendu : image
/// assemblée sans raccord visible (les murs traversent la limite des tuiles).
#[test]
fn req04_png_plan_et_tuiles() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = T::new();
    let Some((_, img)) = t.png(json!({"view": "plan", "width_px": 1200})) else {
        return;
    };
    assert_eq!(img.width, 1200);
    assert!(img.height < 1200 && img.height > 600, "{}", img.height);
    assert!(dark_px(&img) > 1000);
    let Some((_, big)) = t.png(json!({"view": "plan", "width_px": 4600, "height_px": 4000})) else {
        return;
    };
    assert_eq!((big.width, big.height), (4600, 4000));
    // Colonnes de part et d'autre de la limite des tuiles (4096) : mêmes lignes sombres.
    let column = |x: u32| -> Vec<bool> {
        (0..big.height)
            .map(|y| {
                let p = big.pixel(x, y);
                p[0] < 128 && p[1] < 128 && p[2] < 128
            })
            .collect()
    };
    // Écart entre deux colonnes voisines : au raccord comme à l'intérieur d'une tuile (les
    // traits obliques décalent d'une colonne à l'autre).
    let diff = |x: u32| {
        let (a, b) = (column(x), column(x + 1));
        a.iter().zip(&b).filter(|(p, q)| p != q).count()
    };
    assert!(
        column(4095).iter().any(|d| *d),
        "trait attendu à la limite des tuiles"
    );
    assert!(
        diff(4095) <= diff(4094) + diff(4096) + 2,
        "raccord : {} pixels diffèrent, voisins {} et {}",
        diff(4095),
        diff(4094),
        diff(4096)
    );
}

/// REQ-05 : fond transparent (canal alpha nul hors du dessin) ou blanc (opaque partout).
#[test]
fn req05_fond_transparent_ou_blanc() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = T::new();
    let Some((_, img)) =
        t.png(json!({"view": "plan", "width_px": 600, "background": "transparent"}))
    else {
        return;
    };
    let alpha: Vec<u8> = img.rgba.chunks_exact(4).map(|p| p[3]).collect();
    assert_eq!(img.pixel(0, 0)[3], 0, "coin transparent");
    assert!(alpha.contains(&255), "dessin opaque");
    assert!(dark_px(&img) > 200);
    let Some((_, white)) = t.png(json!({"view": "plan", "width_px": 600, "background": "white"}))
    else {
        return;
    };
    assert!(white.rgba.chunks_exact(4).all(|p| p[3] == 255));
    assert_eq!(white.pixel(0, 0), [255, 255, 255, 255]);
    // Après un fond transparent, `view.render` garde son fond blanc.
    let out = t.ok("view.render", json!({"width": 200, "height": 150}))["png_base64"]
        .as_str()
        .unwrap()
        .to_owned();
    use base64::Engine;
    let img = Image::from_png(
        &base64::engine::general_purpose::STANDARD
            .decode(out)
            .unwrap(),
    )
    .unwrap();
    assert_eq!(img.pixel(0, 0)[3], 255);
    // SVG : rectangle de fond blanc, absent en transparent.
    let (_, svg) = t.svg(json!({"view": "plan"}));
    assert!(svg.contains("id=\"background\""));
    let (_, svg) = t.svg(json!({"view": "plan", "background": "transparent"}));
    assert!(!svg.contains("id=\"background\""));
}

/// REQ-06 : la vue 3D ne s'exporte pas en SVG.
#[test]
fn req06_3d_en_svg_refusee() {
    let mut t = T::new();
    let e = t
        .run(
            "view.export",
            json!({"view": "3d", "format": "svg", "path": "/x.svg"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "unsupported_view");
}

/// REQ-07 : au-delà de 16 384 pixels de côté, refus.
#[test]
fn req07_image_trop_grande() {
    let mut t = T::new();
    let e = t
        .run(
            "view.export",
            json!({"view": "3d", "format": "png", "path": "/x.png", "width_px": 20000, "height_px": 10000}),
        )
        .unwrap_err();
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("image_too_large", "/width_px")
    );
    assert!(t.env.files.lock().unwrap().is_empty());
}

/// Commande longue (tâche MCP) et inscrite au registre.
#[test]
fn commande_longue() {
    assert!(registry().is_long_running("view.export"));
}
