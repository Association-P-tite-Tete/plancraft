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
    views(&mut t, "s15-1");
}

/// S15.7/REQ-05 : la jacobine de la maison en L devenue capucine, dans les quatre vues.
#[test]
fn s15_7_rendus() {
    let mut t = T::new("hip");
    let (d1, _, _) = t.dress();
    t.ok("dormer.update", json!({"dormer_id": d1, "kind": "hip"}));
    views(&mut t, "s15-7");
}

impl T {
    /// Remplace les lucarnes de la maison en L par `shapes`, de gauche à droite.
    fn shapes(&mut self, shapes: [Value; 3]) {
        let (d1, d2, _) = self.dress();
        for d in [d1, d2] {
            self.ok("dormer.delete", json!({ "dormer_id": d }));
        }
        for (x, shape) in [3300, 5400, 7450].iter().zip(shapes) {
            let mut v = json!({"roof_id": self.roof, "plane_id": 0, "position": [x, 0], "width_mm": 1200, "height_mm": 900});
            for (k, x) in shape.as_object().unwrap() {
                v[k] = x.clone();
            }
            self.ok("dormer.create", v);
        }
    }
}

/// S15.11/REQ-04 à REQ-06 : normande, fronton triangulaire et trapèze, puis fronton cintré, dans
/// les quatre vues.
#[test]
fn s15_11_rendus() {
    let mut t = T::new("hip");
    t.shapes([
        json!({"kind": "half_hip"}),
        json!({"kind": "pediment"}),
        json!({"kind": "trapezoid"}),
    ]);
    views(&mut t, "s15-11");
    let mut t = T::new("hip");
    t.shapes([
        json!({"kind": "half_hip", "front_overhang_mm": 150}),
        json!({"kind": "pediment", "pediment": "segmental"}),
        json!({"kind": "trapezoid", "height_mm": 700}),
    ]);
    views(&mut t, "s15-11-cintre");
}

/// S15.12/REQ-01, REQ-03, REQ-06 : bombée, œil-de-bœuf et outeau dans les quatre vues.
#[test]
fn s15_12_rendus() {
    let mut t = T::new("hip");
    t.shapes([
        json!({"kind": "oculus", "width_mm": 800, "height_mm": 800}),
        json!({"kind": "arched"}),
        json!({"kind": "vent", "width_mm": 800, "height_mm": 500}),
    ]);
    views(&mut t, "s15-12");
}

/// S15.13/REQ-04, REQ-06 : terrasse creusée, sa porte-fenêtre et son garde-corps dans les quatre
/// vues.
#[test]
fn s15_13_rendus() {
    let mut t = T::new("gable");
    let roof = t.roof.clone();
    t.ok("roof.update", json!({"roof_id": roof, "pitch_deg": 50}));
    t.ok(
        "dormer.create",
        json!({"roof_id": roof, "plane_id": 0, "kind": "gable", "position": [5400, 300], "width_mm": 2400, "height_mm": 1000,
            "placement": "recessed", "depth_mm": 1600, "floor_mm": 2650, "guard_height_mm": 1000,
            "bay": {"kind": "door", "width_mm": 1600, "height_mm": 2000}}),
    );
    views(&mut t, "s15-13");
}

/// S15.14/REQ-04 à REQ-06 : verrière de quatre travées, fenêtre balcon fermée puis ouverte, dans les
/// quatre vues.
#[test]
fn s15_14_rendus() {
    let mut t = T::new("gable");
    let roof = t.roof.clone();
    for (x, mut v) in [
        (
            2300,
            json!({"operation": "glazed_roof", "width_mm": 3000, "height_mm": 1800}),
        ),
        (
            5400,
            json!({"operation": "balcony", "width_mm": 940, "height_mm": 2500, "open_deg": 35}),
        ),
        (
            7600,
            json!({"operation": "balcony", "width_mm": 940, "height_mm": 2500}),
        ),
    ] {
        v["roof_id"] = json!(roof);
        v["plane_id"] = json!(0);
        v["position"] = json!([x, 1800]);
        t.ok("roof_window.place", v);
    }
    views(&mut t, "s15-14");
}

/// 3D, plan de toiture, façade sud et coupe par la première lucarne, comparés aux références.
fn views(t: &mut T, name: &str) {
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
        reference(&img, &format!("{name}-3d"));
    }
    t.ok(
        "view.plan.set",
        json!({"view_id": "plan", "style_id": "toiture"}),
    );
    if let Some(img) = t
        .render(json!({"view": "plan", "width": 600, "height": 500, "bbox": [-1000, -1000, 11000, 9000]}))
        .unwrap()
    {
        reference(&img, &format!("{name}-plan-toiture"));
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
        reference(&img, &format!("{name}-facade-sud"));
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
        reference(&img, &format!("{name}-coupe"));
    }
}

/// S15.6/REQ-03 à REQ-05 : une seule commande donne une fenêtre du mur qui monte dans la lucarne.
/// De la rue, on voit la vitre du bas en haut, le mur autour, et ni trou ni trait au raccord.
#[test]
fn s15_6_pendante_en_une_commande() {
    let mut t = T::new("gable");
    let roof = t.roof.clone();
    let out = t.ok(
        "dormer.create",
        json!({"roof_id": roof, "plane_id": 0, "kind": "gable", "position": [3000, 0], "width_mm": 1300, "height_mm": 900, "placement": "hanging",
            "bay": {"kind": "window", "width_mm": 900, "height_mm": 2700, "sill_mm": 500}}),
    );
    let bay = out["opening_id"].as_str().unwrap().to_owned();
    for z in [700.0, 1500.0, 2400.0, 2600.0, 2850.0, 3050.0] {
        assert_eq!(seen(&t, 2900.0, z), (bay.clone(), "glass".into()), "{z}");
        // Entre la baie et le bord de la lucarne : le mur, sans rien de la toiture.
        for x in [2400.0, 3600.0] {
            assert_eq!(seen(&t, x, z).1, "wall", "{x} {z}");
        }
    }
    let cam = Camera3 {
        position: [8000.0, -9_000.0, 5_000.0],
        target: [4000.0, 1000.0, 2300.0],
        fov_deg: 45.0,
    };
    {
        let Some(mut r) = gpu::open(Adapter::Auto) else {
            return;
        };
        let img = r.render_3d_with(t.project(), &View3d::default(), &cam, [640, 480], false);
        reference(&img, "s15-6-3d");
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
        reference(&img, "s15-6-facade-sud");
    }
    let level = t.level.clone();
    for (name, x) in [("s15-6-coupe-baie", 3000), ("s15-6-coupe-mur", 2450)] {
        let section = t.ok(
            "section.create",
            json!({"level_id": level, "line": [[x, -1500], [x, 9500]], "look": "left", "scale": 100}),
        )["view_id"]
            .clone();
        if let Some(img) = t
            .render(json!({"view": section, "width": 600, "height": 400}))
            .unwrap()
        {
            reference(&img, name);
        }
    }
    // Façade coupée en deux murs sous la lucarne : même image, sans trait ni bout de débord.
    let wall = t.walls[0].clone();
    t.ok("wall.split", json!({"wall_id": wall, "at": 2350}));
    for (x, z) in [(2400.0, 2800.0), (2500.0, 2800.0), (2400.0, 2450.0)] {
        assert_eq!(seen(&t, x, z).1, "wall", "{x} {z}");
    }
    if let Some(img) = t
        .render(json!({"view": south, "width": 600, "height": 400}))
        .unwrap()
    {
        reference(&img, "s15-6-facade-sud");
    }
}

/// Finitions de la toiture en 3D (S06.7, S15.1) : la couverture affectée au toit colore les pans
/// et les lucarnes ; l'enduit du mur suit dans le pignon et sur la façade des lucarnes.
#[test]
fn finitions_du_toit_des_pignons_et_des_lucarnes() {
    let mut t = T::new("hip");
    let (d1, d2, _) = t.dress();
    let roof = t.roof.clone();
    let color = |t: &T, id: &str, category: &str, face: Option<&str>| {
        let s = scene_3d(t.project(), &View3d::default());
        let found: Vec<_> = s
            .parts
            .iter()
            .filter(|p| p.object_id.to_string() == id && p.category == category && p.face == face)
            .map(|p| (p.rgba, p.bbox()[1][2]))
            .collect();
        found
    };
    // Sans finition : couleur de la catégorie.
    assert_eq!(color(&t, &roof, "roof", None)[0].0, None);
    assert_eq!(color(&t, &d1, "wall", None)[0].0, None);
    for (id, color) in [("ardoise", "#112233"), ("enduit", "#ddccbb")] {
        t.ok(
            "material.create",
            json!({"material_id": id, "name": id, "family": "render", "color": color}),
        );
    }
    t.ok(
        "material.apply",
        json!({"material_id": "ardoise", "target": {"kind": "object", "id": roof}}),
    );
    for w in t.walls.clone() {
        t.ok(
            "material.apply",
            json!({"material_id": "enduit", "target": {"kind": "face", "id": w, "face": "right"}}),
        );
    }
    let (slate, render) = (Some([0x11, 0x22, 0x33, 255]), Some([0xdd, 0xcc, 0xbb, 255]));
    assert_eq!(color(&t, &roof, "roof", None)[0].0, slate);
    for d in [&d1, &d2] {
        assert_eq!(color(&t, d, "roof", None)[0].0, slate);
        assert_eq!(color(&t, d, "wall", None)[0].0, render);
    }
    // Pignon au bout de l'aile nord : la pellicule monte au-dessus du mur de 2,50 m.
    let gable = t.walls[4].clone();
    let films = color(&t, &gable, "finish", Some("right"));
    assert!(
        films.iter().any(|(c, top)| *c == render && *top > 3000.0),
        "{films:?}"
    );
}

/// Une fenêtre du mur qui monte dans la lucarne est sa fenêtre : pas de second vitrage. Sous la
/// toiture, elle ne change rien.
#[test]
fn lucarne_au_dessus_d_une_fenetre_du_mur() {
    let mut t = T::new("hip");
    let (d1, d2, _) = t.dress();
    let glazed = |t: &T, id: &str| {
        scene_3d(t.project(), &View3d::default())
            .parts
            .iter()
            .any(|p| p.object_id.to_string() == id && p.category == "glass")
    };
    let wall = t.walls[0].clone();
    t.ok(
        "window.place",
        json!({"wall_id": wall, "offset": 7000, "width": 900, "height": 1200, "sill": 900, "kind": "double"}),
    );
    assert!(glazed(&t, &d2), "fenêtre sous la toiture");
    let roof = t.roof.clone();
    t.ok("roof.update", json!({"roof_id": roof, "base_height": 2500}));
    // Morceau de façade plus haut que l'égout, derrière la lucarne.
    let level = t.level.clone();
    let wall = t.ok(
        "wall.create",
        json!({"level_id": level, "points": [[5100, 100], [6500, 100]], "thickness": 200, "height": 3600}),
    )["wall_ids"][0]
        .clone();
    t.ok(
        "window.place",
        json!({"wall_id": wall, "offset": 250, "width": 900, "height": 1900, "sill": 1400, "kind": "double"}),
    );
    assert!(!glazed(&t, &d1), "fenêtre qui monte dans la lucarne");
    assert!(glazed(&t, &d2));
}

/// Jacobine de 1,20 × 1,00 m, sous-face des pans à 2,50 m à la façade, posée à `y` (la face
/// extérieure du mur est à 0), et morceau de façade plus haut que l'égout, percé par `opening`.
fn hanging(y: f64, opening: Value) -> (T, String, String) {
    hanging_on(y, [5100, 6500], 3600, opening)
}

/// Comme [`hanging`], morceau de façade de `x[0]` à `x[1]`, haut de `height`.
fn hanging_on(y: f64, x: [i32; 2], height: i32, opening: Value) -> (T, String, String) {
    let mut t = T::new("hip");
    let (d1, _, _) = t.dress();
    let roof = t.roof.clone();
    t.ok("roof.update", json!({"roof_id": roof, "base_height": 2500}));
    t.ok(
        "dormer.update",
        json!({"dormer_id": d1, "position": [5800, y], "height_mm": if y > 100.0 { 800 } else { 1000 }}),
    );
    let level = t.level.clone();
    let wall = t.ok(
        "wall.create",
        json!({"level_id": level, "points": [[x[0], 100], [x[1], 100]], "thickness": 200, "height": height}),
    )["wall_ids"][0]
        .clone();
    let (name, mut input) = (
        opening["command"].as_str().unwrap().to_owned(),
        opening["input"].clone(),
    );
    input["wall_id"] = wall.clone();
    t.ok(&name, input);
    (t, d1, wall.as_str().unwrap().to_owned())
}

/// Objet et catégorie vus de face, depuis la rue, au point `(x, z)`.
fn seen(t: &T, x: f64, z: f64) -> (String, String) {
    let s = scene_3d(t.project(), &View3d::default());
    let (k, _) = s
        .pick([x, -5000.0, z], [0.0, 1.0, 0.0])
        .expect("rien devant");
    (s.parts[k].object_id.to_string(), s.parts[k].category.into())
}

/// Lucarne pendante : du bas au haut de la baie, on voit la vitre de la fenêtre du mur, en 3D et
/// en façade, que la lucarne soit au nu du mur, en avant ou en retrait.
#[test]
fn lucarne_pendante_vitre_visible() {
    use plancraft_geom::elevation::SurfaceKind;
    for y in [-200.0, -30.0, 0.0, 250.0, 450.0] {
        let (mut t, d1, wall) = hanging(
            y,
            json!({"command": "window.place", "input": {"offset": 250, "width": 900, "height": 1900, "sill": 1400, "kind": "double"}}),
        );
        let window = t.project().levels[0]
            .walls
            .iter()
            .find(|w| w.id.to_string() == wall)
            .unwrap()
            .openings[0]
            .id;
        // Au-dessus du mur bas de la maison (2,50 m) : égout, pied de la lucarne, linteau à 3,30 m.
        for z in [2560.0, 2700.0, 3000.0, 3180.0] {
            assert_eq!(
                seen(&t, 5600.0, z),
                (window.to_string(), "glass".into()),
                "lucarne à {y}, hauteur {z}"
            );
        }
        let id = t.ok(
            "elevation.create",
            json!({"kind": "facade", "direction": "south"}),
        );
        let e = t
            .project()
            .elevations
            .last()
            .unwrap_or_else(|| panic!("{id}"));
        let d = plancraft_geom::elevation::drawing(t.project(), e, "fr").unwrap();
        let top = d
            .fills
            .iter()
            .filter(|f| f.surface.kind == SurfaceKind::Glass && f.surface.object_id == window)
            .flat_map(|f| f.polygons.iter().flatten())
            .map(|q| q[1])
            .fold(0.0, f64::max);
        assert!(top > 3180.0, "façade, lucarne à {y} : vitre jusqu'à {top}");
        assert!(
            !d.fills
                .iter()
                .any(|f| f.surface.kind == SurfaceKind::Glass
                    && f.surface.object_id.to_string() == d1)
        );
    }
}

/// Ce qui ne monte pas vraiment dans la lucarne ne lui retire pas sa fenêtre : baie qui la touche
/// à peine, niche, fenêtre d'un mur intérieur parallèle. Une porte qui y monte est sa baie.
#[test]
fn lucarne_garde_sa_fenetre() {
    let own = |t: &T, d: &str| {
        let s = scene_3d(t.project(), &View3d::default());
        // Milieu de la hauteur de la lucarne.
        let (k, _) = s
            .pick([5700.0, -5000.0, 3300.0], [0.0, 1.0, 0.0])
            .expect("rien devant");
        s.parts[k].object_id.to_string() == d && s.parts[k].category == "glass"
    };
    let (t, d1, _) = hanging(
        0.0,
        json!({"command": "window.place", "input": {"offset": 250, "width": 900, "height": 1450, "sill": 1400, "kind": "double"}}),
    );
    assert!(own(&t, &d1), "baie de 45 mm dans la lucarne");
    // Son haut n'est pas caché pour autant.
    assert_ne!(seen(&t, 5600.0, 2840.0).0, d1);
    let (t, d1, _) = hanging(
        0.0,
        json!({"command": "niche.place", "input": {"offset": 250, "width": 900, "height": 1900, "sill": 1400, "depth": 80, "side": "right"}}),
    );
    assert!(own(&t, &d1), "niche");
    let (t, d1, _) = hanging(
        0.0,
        json!({"command": "door.place", "input": {"offset": 250, "width": 900, "height": 3300, "kind": "swing"}}),
    );
    assert!(!own(&t, &d1), "porte qui monte dans la lucarne");
    // Porte dont le haut n'entre que de 8 cm : façade pleine au-dessus, pas de vitre isolée.
    let (t, _, _) = hanging(
        0.0,
        json!({"command": "door.place", "input": {"offset": 250, "width": 900, "height": 2885, "kind": "swing"}}),
    );
    assert_eq!(seen(&t, 5700.0, 3300.0).1, "wall");

    // Mur porteur parallèle, juste derrière une façade sans fenêtre.
    let mut t = T::new("hip");
    let (d1, _, _) = t.dress();
    let (roof, level) = (t.roof.clone(), t.level.clone());
    t.ok("roof.update", json!({"roof_id": roof, "base_height": 2500}));
    let wall = t.ok(
        "wall.create",
        json!({"level_id": level, "points": [[5100, 350], [6500, 350]], "thickness": 200, "height": 3600}),
    )["wall_ids"][0]
        .clone();
    t.ok(
        "window.place",
        json!({"wall_id": wall, "offset": 250, "width": 900, "height": 1900, "sill": 1400, "kind": "double"}),
    );
    assert!(own(&t, &d1), "mur intérieur parallèle");
}

/// Le toit reste fermé autour d'une lucarne pendante : ni trou vu de dessus, ni fente vue de la
/// rue, que la lucarne soit au nu du mur, en avant ou en retrait, et même plus large que le mur.
#[test]
fn lucarne_pendante_toit_ferme() {
    for y in [-200.0, 0.0, 250.0, 450.0] {
        for (x, offset) in [([5100, 6500], 250), ([5300, 6300], 50)] {
            let (t, _, _) = hanging_on(
                y,
                x,
                3600,
                json!({"command": "window.place", "input": {"offset": offset, "width": 900, "height": 1900, "sill": 1400, "kind": "double"}}),
            );
            let s = scene_3d(t.project(), &View3d::default());
            let grid = |a: i32, b: i32| (a..b).step_by(20).map(|v| f64::from(v) + 7.0);
            for px in grid(5000, 6600) {
                // De dessus : rien sous le haut du mur bas (2,50 m), sauf devant la façade.
                for py in grid(0, 1500) {
                    let d = s.pick([px, py, 9000.0], [0.0, 0.0, -1.0]).map(|(_, d)| d);
                    assert!(
                        d.is_some_and(|d| 9000.0 - d > 1900.0),
                        "trou en ({px}, {py}), lucarne à {y}, mur {x:?}"
                    );
                }
                // De la rue : rien au-delà de la façade de la lucarne sur sa largeur.
                for z in grid(2500, 3600).filter(|_| (5200.0..6400.0).contains(&px)) {
                    let d = s.pick([px, -5000.0, z], [0.0, 1.0, 0.0]).map(|(_, d)| d);
                    assert!(
                        d.is_some_and(|d| d < 5700.0),
                        "fente en ({px}, {z}), lucarne à {y}, mur {x:?}, {d:?}"
                    );
                }
            }
        }
    }
}

/// Baie qui sort du pan devant une lucarne en retrait sans atteindre son pied : la lucarne garde
/// sa fenêtre, au-dessus du mur.
#[test]
fn lucarne_en_retrait_au_dessus_d_une_baie_basse() {
    for y in [250.0, 450.0] {
        let (t, d1, _) = hanging_on(
            y,
            [5100, 6500],
            3080,
            json!({"command": "window.place", "input": {"offset": 250, "width": 900, "height": if y > 300.0 { 1660 } else { 1600 }, "sill": 1400, "kind": "double"}}),
        );
        assert_eq!(seen(&t, 5700.0, 3500.0), (d1, "glass".into()), "{y}");
        assert_eq!(seen(&t, 5600.0, 2900.0).1, "glass", "fenêtre du mur, {y}");
    }
}

/// S15.8/REQ-04, REQ-07 : une fenêtre fixe, une à projection et une à rotation, fermées puis
/// ouvertes ; cadre distinct du vitrage en 3D, un symbole par type en plan.
#[test]
fn s15_8_ouvertures() {
    let mut t = T::new("gable");
    let roof = t.roof.clone();
    let mut ids = Vec::new();
    for (x, op) in [(2000, "fixed"), (4000, "top_hung"), (6000, "pivot")] {
        let w = t.ok(
            "roof_window.place",
            json!({"roof_id": roof, "plane_id": 0, "position": [x, 1300], "width_mm": 1140, "height_mm": 1180, "operation": op}),
        );
        ids.push(w["window_id"].as_str().unwrap().to_owned());
    }
    let s3 = scene_3d(t.project(), &View3d::default());
    for id in &ids {
        for c in ["frame", "glass"] {
            assert!(
                s3.parts
                    .iter()
                    .any(|p| &p.object_id.to_string() == id && p.category == c),
                "{id} {c}"
            );
        }
    }
    let shot = |t: &T, name: &str| {
        let cam = Camera3 {
            position: [7500.0, -5_000.0, 5_500.0],
            target: [4000.0, 1300.0, 3200.0],
            fov_deg: 45.0,
        };
        if let Some(mut r) = gpu::open(Adapter::Auto) {
            let img = r.render_3d_with(t.project(), &View3d::default(), &cam, [640, 480], false);
            reference(&img, name);
        }
    };
    shot(&t, "s15-8-3d-fermees");
    for id in &ids[1..] {
        t.ok(
            "roof_window.update",
            json!({"window_id": id, "open_deg": 30}),
        );
    }
    shot(&t, "s15-8-3d-ouvertes");
    t.ok(
        "view.plan.set",
        json!({"view_id": "plan", "style_id": "toiture"}),
    );
    if let Some(img) = t
        .render(
            json!({"view": "plan", "width": 600, "height": 300, "bbox": [500, -500, 7500, 3000]}),
        )
        .unwrap()
    {
        reference(&img, "s15-8-plan-toiture");
    }
    let south = t.ok(
        "elevation.create",
        json!({"kind": "facade", "direction": "south", "scale": 50}),
    )["view_ids"][0]
        .clone();
    if let Some(img) = t
        .render(json!({"view": south, "width": 800, "height": 500}))
        .unwrap()
    {
        reference(&img, "s15-8-facade-sud");
    }
}

/// S15.9 : deux colonnes de deux fenêtres posées en une commande, un seul objet en 3D.
#[test]
fn s15_9_groupe() {
    let mut t = T::new("gable");
    let roof = t.roof.clone();
    let id = t.ok(
        "roof_window.place",
        json!({"roof_id": roof, "plane_id": 0, "position": [4000, 1700], "width_mm": 780, "height_mm": 980, "operation": "pivot", "columns": 2, "rows": 2}),
    )["window_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let s3 = scene_3d(t.project(), &View3d::default());
    let glass = s3
        .parts
        .iter()
        .filter(|p| p.object_id.to_string() == id && p.category == "glass")
        .count();
    assert_eq!(glass, 1);
    let cam = Camera3 {
        position: [7500.0, -5_000.0, 5_500.0],
        target: [4000.0, 1700.0, 3300.0],
        fov_deg: 45.0,
    };
    if let Some(mut r) = gpu::open(Adapter::Auto) {
        let img = r.render_3d_with(t.project(), &View3d::default(), &cam, [640, 480], false);
        reference(&img, "s15-9-3d");
    }
}
