//! S06.9 : coordonnées de texture des finitions, vue 3D texturée, repli sur la couleur.

mod gpu;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::view3d::View3d;
use plancraft_commands::{Env, IoError, Registry, Workspace};
use plancraft_geom::view3d::Camera3;
use plancraft_model::TextureTransform;
use plancraft_render::command::registry;
use plancraft_render::model3d::{face_coords, scene_3d, texture_uv, Part, Scene3d};
use plancraft_render::view3d::{texture_layers, vertices};
use plancraft_render::{Adapter, Image};
use serde_json::{json, Value};

struct TestEnv(AtomicU64);
impl Env for TestEnv {
    fn read_file(&self, path: &str) -> Result<Vec<u8>, IoError> {
        std::fs::read(path).map_err(|_| IoError::unsupported(path))
    }
    fn write_file_atomic(&self, path: &str, bytes: &[u8]) -> Result<(), IoError> {
        std::fs::write(path, bytes).map_err(|_| IoError::unsupported(path))
    }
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
    walls: Vec<String>,
    room: String,
}

impl T {
    /// Pièce de 3 × 3 m (axes), murs de 20 cm et 2,5 m, le premier de 4 m de long.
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
        let walls = reg
            .execute(
                "wall.create",
                json!({"doc": doc, "level_id": level,
                       "points": [[0, 0], [4000, 0], [4000, 3000], [1000, 3000], [1000, 0]],
                       "closed": false, "thickness": 200, "height": 2500}),
                &mut ws,
            )
            .unwrap()
            .output["wall_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect();
        let room = ws.docs[&doc].project.levels[0].rooms[0].id.to_string();
        Self {
            reg,
            ws,
            doc,
            walls,
            room,
        }
    }

    fn ok(&mut self, name: &str, mut input: Value) -> Value {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute(name, input, &mut self.ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output
    }

    fn scene(&self) -> Scene3d {
        scene_3d(&self.ws.docs[&self.doc].project, &View3d::default())
    }

    fn part(&self, s: &Scene3d, category: &str, object: &str) -> Part {
        s.parts
            .iter()
            .find(|p| p.category == category && p.object_id.to_string() == object)
            .unwrap_or_else(|| panic!("{category} {object}"))
            .clone()
    }
}

fn span(part: &Part, k: usize) -> [f32; 2] {
    let lo = part.uvs.iter().map(|u| u[k]).fold(f32::INFINITY, f32::min);
    let hi = part
        .uvs
        .iter()
        .map(|u| u[k])
        .fold(f32::NEG_INFINITY, f32::max);
    [lo, hi]
}

#[test]
fn req03_coordonnees_en_mm_sur_la_face_du_mur() {
    let mut t = T::new();
    let w = t.walls[0].clone();
    // Face gauche du premier mur (vers la pièce) : brique, motif de 900 mm.
    t.ok(
        "material.apply",
        json!({"material_id": "brick", "target": {"kind": "face", "id": w, "face": "left"}}),
    );
    let s = t.scene();
    let film = t.part(&s, "finish", &w);
    assert_eq!(film.uvs.len(), film.positions.len());
    let tex = film.texture.as_ref().expect("texture");
    assert_eq!(tex.texture_id, "brick_red");
    let p = &t.ws.docs[&t.doc].project;
    let level = &p.levels[0];
    let mm: Vec<[f64; 2]> = film
        .positions
        .iter()
        .map(|q| face_coords(level, &film, *q, &p.wall_types))
        .collect();
    let (u0, u1) = mm
        .iter()
        .fold((f64::MAX, f64::MIN), |a, c| (a.0.min(c[0]), a.1.max(c[0])));
    let (v0, v1) = mm
        .iter()
        .fold((f64::MAX, f64::MIN), |a, c| (a.0.min(c[1]), a.1.max(c[1])));
    assert!(u0.abs() < 1e-6 && (u1 - 4000.0).abs() < 1e-6, "{u0} {u1}");
    assert!(v0.abs() < 1e-6 && (v1 - 2500.0).abs() < 1e-6, "{v0} {v1}");
    // Motif de 900 mm : 4000 / 900 répétitions le long du mur.
    let [a, b] = span(&film, 0);
    assert!(((b - a) - 4000.0 / 900.0).abs() < 1e-4, "{a} {b}");
}

#[test]
fn req04_req05_echelle_rotation_decalage() {
    let mut t = T::new();
    let room = t.room.clone();
    t.ok(
        "material.apply",
        json!({"material_id": "oak_parquet", "target": {"kind": "face", "id": room, "face": "floor"}}),
    );
    t.ok(
        "material.texture.set",
        json!({"object_id": room, "face": "floor", "scale_mm": 300}),
    );
    let s = t.scene();
    let floor = t.part(&s, "floor", &room);
    // Pièce de 3 × 3 m (intérieur 2,8 m entre les faces) : 2800 / 300 motifs sur chaque axe.
    for k in 0..2 {
        let [a, b] = span(&floor, k);
        assert!(((b - a) - 2800.0 / 300.0).abs() < 1e-3, "{a} {b}");
    }
    // Rotation et décalage : le point décalé est l'origine du motif, l'axe tourne de 45°.
    let tr = TextureTransform {
        scale_mm: Some(300.0),
        rotation_deg: 45.0,
        offset_mm: [150.0, 0.0],
    };
    assert_eq!(texture_uv([150.0, 0.0], &tr, 1000.0), [0.0, 0.0]);
    let [u, v] = texture_uv(
        [150.0 + 300.0 * 2f64.sqrt() / 2.0, 300.0 * 2f64.sqrt() / 2.0],
        &tr,
        1000.0,
    );
    assert!((u - 1.0).abs() < 1e-5 && v.abs() < 1e-5, "{u} {v}");
    // Sans réglage : motif du matériau.
    assert_eq!(
        texture_uv([1200.0, 0.0], &TextureTransform::default(), 1200.0),
        [1.0, 0.0]
    );
}

#[test]
fn req11_sans_texture_couleur_de_base() {
    let mut t = T::new();
    let room = t.room.clone();
    t.ok(
        "material.apply",
        json!({"material_id": "tile", "target": {"kind": "room", "id": room}}),
    );
    let s = t.scene();
    let (keys, layers) = texture_layers(&s, &Default::default());
    assert_eq!(keys, vec!["builtin:tile_ceramic".to_owned()]);
    assert_eq!(layers[0].len(), 9);
    // Couches envoyées : la finition est texturée ; aucune couche : couleur seule.
    let with = vertices(&s, &keys);
    assert!(with.iter().any(|v| v.layer == 0.0));
    let without = vertices(&s, &[]);
    assert!(without.iter().all(|v| v.layer < 0.0));
    assert_eq!(with.len(), without.len());
}

/// Écart-type de la luminance sur un carré de `r` px autour de `c`.
fn spread(img: &Image, c: [u32; 2], r: u32) -> f64 {
    let mut l = Vec::new();
    for y in c[1] - r..c[1] + r {
        for x in c[0] - r..c[0] + r {
            let p = img.pixel(x, y);
            l.push(0.3 * f64::from(p[0]) + 0.59 * f64::from(p[1]) + 0.11 * f64::from(p[2]));
        }
    }
    let m = l.iter().sum::<f64>() / l.len() as f64;
    (l.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / l.len() as f64).sqrt()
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

#[test]
fn req07_vue_3d_texturee() {
    let Some(mut r) = gpu::open(Adapter::Auto) else {
        return;
    };
    let mut t = T::new();
    let room = t.room.clone();
    // Vue plongeante sur le sol de la pièce.
    let cam = Camera3 {
        position: [2500.0, 1400.0, 6000.0],
        target: [2500.0, 1500.0, 0.0],
        fov_deg: 40.0,
    };
    let at = cam.project([400, 300], [2500.0, 1500.0, 2.0]).unwrap();
    let center = [at[0] as u32, at[1] as u32];
    let view = View3d::default();
    // Couleur unie (sans finition) : sol uniforme.
    let plain = r.render_3d_with(&t.ws.docs[&t.doc].project, &view, &cam, [400, 300], false);
    t.ok(
        "material.apply",
        json!({"material_id": "terracotta_tile", "target": {"kind": "face", "id": room, "face": "floor"}}),
    );
    let textured = r.render_3d_with(&t.ws.docs[&t.doc].project, &view, &cam, [400, 300], false);
    let (a, b) = (spread(&plain, center, 30), spread(&textured, center, 30));
    assert!(b > a + 4.0, "motif attendu : {a:.1} puis {b:.1}");
    for wall in t.walls.clone() {
        t.ok(
            "material.apply",
            json!({"material_id": "facing_brick", "target": {"kind": "face", "id": wall, "face": "left"}}),
        );
    }
    t.ok(
        "material.texture.set",
        json!({"object_id": room, "face": "floor", "rotation_deg": 45, "scale_mm": 400}),
    );
    let cam = Camera3 {
        position: [2500.0, 150.0, 1700.0],
        target: [2500.0, 3000.0, 700.0],
        fov_deg: 75.0,
    };
    let img = r.render_3d_with(&t.ws.docs[&t.doc].project, &view, &cam, [640, 480], true);
    reference(&img, "s06-9-vue");
}

/// Toit à deux pans : le motif suit chaque pan, le long de l'égout et en montant la pente.
#[test]
fn req03_toiture_dans_le_plan_de_chaque_pan() {
    let mut t = T::new();
    let level = t.ws.docs[&t.doc].project.levels[0].id.to_string();
    t.ok(
        "roof.generate",
        json!({"level_id": level, "shape": "gable"}),
    );
    let roof = t.ws.docs[&t.doc].project.levels[0].roofs[0].id.to_string();
    t.ok(
        "material.apply",
        json!({"material_id": "roof_flat_tile", "target": {"kind": "object", "id": roof}}),
    );
    let s = t.scene();
    let parts: Vec<&Part> = s
        .parts
        .iter()
        .filter(|p| p.object_id.to_string() == roof && p.texture.is_some())
        .collect();
    assert!(!parts.is_empty());
    let mut slopes = 0;
    for part in parts {
        assert_eq!(part.uvs.len(), part.positions.len());
        for tri in &part.triangles {
            let [a, b, c] = tri.map(|i| (part.positions[i as usize], part.uvs[i as usize]));
            for (p, q) in [(a, b), (b, c), (c, a)] {
                let mm = (0..3)
                    .map(|k| (p.0[k] - q.0[k]).powi(2))
                    .sum::<f64>()
                    .sqrt();
                let uv = f64::from(p.1[0] - q.1[0]).hypot(f64::from(p.1[1] - q.1[1])) * 1320.0;
                // Aucune déformation : une longueur sur le toit est la même sur le motif.
                assert!((mm - uv).abs() < 2.0, "{mm} {uv}");
                let dz = p.0[2] - q.0[2];
                if dz.abs() > 200.0 && mm > dz.abs() * 1.01 {
                    // En montant, le motif monte aussi : le bas des tuiles reste en bas.
                    assert!(f64::from(p.1[1] - q.1[1]) * dz > 0.0);
                    slopes += 1;
                }
            }
        }
    }
    assert!(slopes > 0, "pans inclinés");
}

/// REQ-08, REQ-09 : `render.image` montre la même image que la vue, texture du projet comprise.
#[test]
fn req08_rendu_hd_comme_la_vue() {
    let Some(mut r) = gpu::open(Adapter::Auto) else {
        return;
    };
    let dir = std::env::temp_dir().join(format!("plancraft-s069-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let tile = dir.join("carreau.png");
    let mut pixels = Vec::new();
    for y in 0..64u32 {
        for x in 0..64u32 {
            let on = (x / 32 + y / 32) % 2 == 0;
            pixels.extend(if on {
                [200, 30, 30, 255]
            } else {
                [30, 30, 200, 255]
            });
        }
    }
    let img = Image {
        width: 64,
        height: 64,
        rgba: pixels,
    };
    std::fs::write(&tile, img.to_png()).unwrap();
    let mut t = T::new();
    let mat = t.ok(
        "material.create",
        json!({"name": "Damier", "family": "tile", "color": "#00ff00",
               "texture_path": tile.to_str().unwrap(), "texture_scale_mm": 800,
               "license": {"spdx": "CC0-1.0", "author": "Essai", "source_url": ""}}),
    )["material_id"]
        .clone();
    let room = t.room.clone();
    t.ok(
        "material.apply",
        json!({"material_id": mat, "target": {"kind": "face", "id": room, "face": "floor"}}),
    );
    let cam = Camera3 {
        position: [2500.0, 1400.0, 6000.0],
        target: [2500.0, 1500.0, 0.0],
        fov_deg: 40.0,
    };
    let out = dir.join("rendu.png");
    t.ok(
        "render.image",
        json!({"width_px": 640, "height_px": 480, "path": out.to_str().unwrap(),
               "camera": {"position": cam.position, "target": cam.target, "fov_deg": cam.fov_deg}}),
    );
    let hd = Image::from_png(&std::fs::read(&out).unwrap()).unwrap();
    let doc = &t.ws.docs[&t.doc];
    let view = View3d::default();
    r.scene_3d_with(&doc.project, &view, &doc.assets);
    let live = r.render_3d_with(&doc.project, &view, &cam, [640, 480], true);
    let mean = hd
        .rgba
        .iter()
        .zip(&live.rgba)
        .map(|(a, b)| f64::from(a.abs_diff(*b)))
        .sum::<f64>()
        / hd.rgba.len() as f64
        / 255.0;
    assert!(mean <= 0.02, "écart moyen {mean}");
    // La texture du projet est bien là : du rouge et du bleu, pas la couleur de base.
    let center = [320, 240];
    assert!(spread(&hd, center, 60) > 4.0);
    let green = hd
        .rgba
        .chunks_exact(4)
        .filter(|p| p[1] > 120 && p[0] < 60 && p[2] < 60)
        .count();
    assert_eq!(green, 0, "couleur de base visible");
    std::fs::remove_dir_all(&dir).ok();
}
