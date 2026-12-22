//! Tests de rendu de la story S06.4 : coupes (`view.render` sur l'identifiant d'une coupe) et
//! repère de coupe en plan.
//!
//! Chaque test passe par le registre complet ; le verrou sérialise les rendus du binaire
//! (lavapipe, voir tests/gpu/mod.rs).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use base64::Engine;
use plancraft_commands::{CommandError, Env, Registry, Workspace};
use plancraft_render::command::registry;
use plancraft_render::Image;
use serde_json::{json, Value};

static GPU: Mutex<()> = Mutex::new(());

/// Type de mur de la bibliothèque : parpaing 20, laine minérale 100, plaque 12,5.
const PARPAING_DOUBLAGE: &str = "0193d2a0-0000-7000-8000-000000000002";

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
    fn write_file_atomic(
        &self,
        path: &str,
        bytes: &[u8],
    ) -> Result<(), plancraft_commands::IoError> {
        std::fs::write(path, bytes).map_err(|e| plancraft_commands::IoError {
            code: "io_error",
            path: path.to_owned(),
            detail: e.to_string(),
        })
    }
}

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    doc: String,
    level: String,
}

impl T {
    /// Maison R+1 de 8 × 6 m en parpaing doublé, une fenêtre au sud au rez-de-chaussée, murs
    /// identiques à l'étage.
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
        let mut t = Self {
            reg,
            ws,
            doc,
            level: level.clone(),
        };
        let upper = t.ok(
            "level.create",
            json!({"name": "R+1", "kind": "storey", "storey_height": 2700, "floor_thickness": 200}),
        )["level_id"]
            .as_str()
            .unwrap()
            .to_owned();
        for l in [&level, &upper] {
            let walls = t.ok(
                "wall.create",
                json!({"level_id": l, "points": [[0, 0], [8000, 0], [8000, 6000], [0, 6000]], "closed": true, "thickness": 200}),
            )["wall_ids"]
                .clone();
            t.ok(
                "wall.set_type",
                json!({"wall_ids": walls, "walltype_id": PARPAING_DOUBLAGE}),
            );
            if l == &level {
                t.ok(
                    "window.place",
                    json!({"wall_id": walls[0], "offset": 2000, "width": 1200, "height": 1250, "sill": 950, "kind": "double"}),
                );
            }
        }
        t
    }

    fn ok(&mut self, name: &str, mut input: Value) -> Value {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute(name, input, &mut self.ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output
    }

    fn section(&mut self, line: Value) -> Value {
        let level = self.level.clone();
        self.ok(
            "section.create",
            json!({"level_id": level, "line": line, "look": "left"}),
        )["view_id"]
            .clone()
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
}

fn reference(img: &Image, name: &str) {
    let path = format!("{}/tests/references/{name}.png", env!("CARGO_MANIFEST_DIR"));
    if std::env::var_os("PLANCRAFT_UPDATE_REFERENCES").is_some() {
        std::fs::write(&path, img.to_png()).unwrap();
        return;
    }
    let expected = Image::from_png(&std::fs::read(&path).expect("image de référence")).unwrap();
    let d = img.difference(&expected, 64);
    assert!(
        d <= 0.01,
        "{name} : {:.2} % des pixels diffèrent",
        d * 100.0
    );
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

/// REQ-01, REQ-03, REQ-04, REQ-06 : coupe à travers la maison R+1 : murs et planchers coupés
/// en trait fort et hachurés par couche, traits de niveau et altitudes.
#[test]
fn s06_4_coupe_rendue() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = T::new();
    let view = t.section(json!([[4000, -1000], [4000, 7000]]));
    let Some((out, img)) = t
        .render(json!({"view": view, "width": 600, "height": 400}))
        .unwrap()
    else {
        return;
    };
    assert_eq!(out["scale"], "1:50");
    assert!(dark_px(&img) > 1000, "{}", dark_px(&img));
    reference(&img, "s06-4-coupe");
}

/// REQ-02 : coupe brisée, plan sud à travers la fenêtre, plan nord décalé.
#[test]
fn s06_4_coupe_brisee_rendue() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = T::new();
    let straight = t.section(json!([[5500, -1000], [5500, 7000]]));
    let broken = t.section(json!([
        [2500, -1000],
        [2500, 3000],
        [5500, 3000],
        [5500, 7000]
    ]));
    let input = |v: &Value| json!({"view": v, "width": 600, "height": 400});
    let Some((_, a)) = t.render(input(&straight)).unwrap() else {
        return;
    };
    let (_, b) = t.render(input(&broken)).unwrap().unwrap();
    // La fenêtre coupée change le dessin.
    assert_ne!(a, b);
    reference(&b, "s06-4-coupe-brisee");
}

/// REQ-07 : ligne de coupe, flèches et nom « A » sur le plan.
#[test]
fn s06_4_repere_en_plan() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = T::new();
    let input = json!({"width": 400, "height": 400, "bbox": [-1500, -1500, 9500, 7500]});
    let Some((_, before)) = t.render(input.clone()).unwrap() else {
        return;
    };
    t.section(json!([[4000, -1000], [4000, 7000]]));
    let (_, after) = t.render(input).unwrap().unwrap();
    reference(&after, "s06-4-repere-plan");
    let changed = |x0: u32, x1: u32, y0: u32, y1: u32| {
        (y0..y1)
            .flat_map(|y| (x0..x1).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                let (a, b) = (after.pixel(x, y), before.pixel(x, y));
                a.iter().zip(b.iter()).any(|(p, q)| p.abs_diff(*q) > 32)
            })
            .count()
    };
    // Ligne au milieu, flèches et noms à l'ouest des deux bouts (haut et bas de l'image).
    let w = after.width;
    let h = after.height;
    assert!(changed(w / 3, w / 2 + 10, h / 10, h / 4) > 30, "bout nord");
    assert!(
        changed(w / 3, w / 2 + 10, h * 3 / 4, h * 9 / 10) > 30,
        "bout sud"
    );
    // Rien à l'est de la ligne.
    assert_eq!(changed(w * 3 / 4, w, 0, h), 0);
}

/// Piège de la story : au 1:100, la plaque de 12,5 mm est remplie sans hachure ; au 1:50 aussi
/// (0,25 mm papier), mais l'isolant de 100 mm reste hachuré aux deux échelles.
#[test]
fn s06_4_couches_minces_sans_hachure() {
    let mut t = T::new();
    let view = t.section(json!([[4000, -1000], [4000, 7000]]));
    let id: plancraft_model::ProjectId = view.as_str().unwrap().parse().unwrap();
    let count = |t: &T, cat: &str, hatched: bool| {
        let p = &t.ws.docs[&t.doc].project;
        let s = p.sections.iter().find(|s| s.id == id).unwrap();
        let (scene, _) = plancraft_render::section::section_scene(p, s).unwrap();
        scene
            .items
            .iter()
            .filter(|i| i.category == cat && i.layers.is_empty() != hatched)
            .count()
    };
    // Murs sud et nord, deux niveaux : 4 plaques minces, 4 parpaings et 4 isolants hachurés.
    assert_eq!(count(&t, "section_thin", false), 4);
    assert_eq!(count(&t, "section_cut", true), 8);
    assert_eq!(count(&t, "section_cut", false), 2);
    t.ok("section.update", json!({"view_id": view, "scale": 20}));
    assert_eq!(count(&t, "section_thin", false), 0);
}

/// S06.10 REQ-05, REQ-09 : cuisine dans la profondeur de la coupe : meubles vus en trait fin
/// (calque Mobilier), meuble coupé en silhouette ; mêmes calques dans le SVG et le DXF.
#[test]
fn s06_10_coupe_avec_meubles() {
    let _g = GPU.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = T::new();
    let level = t.level.clone();
    let north = t.ws.docs[&t.doc].project.levels[0].walls[2].id.to_string();
    for (kind, offset) in [
        ("base", 2900),
        ("base", 3500),
        ("sink", 4100),
        ("tall", 4900),
    ] {
        t.ok(
            "kitchen.cabinet.place",
            json!({"level_id": level, "kind": kind, "width_mm": 600,
                   "wall_id": north, "side": "left", "offset": offset}),
        );
    }
    // Ligne qui traverse le meuble de 4 100 à 4 500 (offset 3 500) ; les autres sont vus.
    let view = t.section(json!([[4200, -1000], [4200, 7000]]));
    let p = t.ws.docs[&t.doc].project.clone();
    let s = p
        .sections
        .iter()
        .find(|s| s.id.to_string() == view.as_str().unwrap())
        .unwrap()
        .clone();
    let (scene, _) = plancraft_render::section::section_scene(&p, &s).unwrap();
    let cats: std::collections::BTreeSet<&str> =
        scene.items.iter().map(|i| i.category.as_str()).collect();
    for c in [
        "section_furniture",
        "furniture_cut",
        "furniture_seen",
        "section_cut",
    ] {
        assert!(cats.contains(c), "{c} absent de {cats:?}");
    }
    // Un meuble coupé n'est pas hachuré.
    assert!(scene
        .items
        .iter()
        .filter(|i| i.category == "section_furniture")
        .all(|i| i.layers.is_empty()));
    // Exports : même calque Mobilier que la coupe affichée.
    let dir = std::env::temp_dir().join(format!("plancraft-s06-10-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let svg = dir.join("coupe.svg");
    t.ok(
        "view.export",
        json!({"view": "section", "view_id": view, "format": "svg", "path": svg.to_str().unwrap()}),
    );
    let text = std::fs::read_to_string(&svg).unwrap();
    assert!(text.contains("id=\"furniture\""), "groupe Mobilier attendu");
    assert!(text.contains("id=\"sections\""));
    let dxf = dir.join("coupe.dxf");
    t.ok(
        "export.dxf",
        json!({"view_id": view, "path": dxf.to_str().unwrap()}),
    );
    let text = std::fs::read_to_string(&dxf).unwrap();
    assert!(
        text.contains("Mobilier") || text.contains("Furniture"),
        "calque Mobilier attendu"
    );
    let _ = std::fs::remove_dir_all(&dir);
    let Some((_, img)) = t
        .render(json!({"view": view, "width": 600, "height": 400}))
        .unwrap()
    else {
        return;
    };
    reference(&img, "s06-10-coupe");
}
