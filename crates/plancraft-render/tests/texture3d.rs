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
use plancraft_render::textures::Layer;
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
    let layers = texture_layers(&s, &Default::default(), Vec::new());
    assert_eq!(layers.len(), 1);
    assert_eq!(layers[0].key, "builtin:tile_ceramic");
    assert_eq!(layers[0].mips.len(), 9);
    // Couches envoyées : la finition est texturée ; aucune couche : couleur seule.
    let with = vertices(&s, &layers);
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

/// Lucarne sans matière propre : motif du toit et de la façade, réglages compris.
#[test]
fn req04_lucarne_suit_le_reglage_du_toit_et_du_mur() {
    let mut t = T::new();
    let level = t.ws.docs[&t.doc].project.levels[0].id.to_string();
    let walls = t.ok(
        "wall.create",
        json!({"level_id": level, "points": [[10000, 0], [18000, 0], [18000, 8000], [10000, 8000]],
               "closed": true, "thickness": 200, "height": 2500}),
    )["wall_ids"]
        .clone();
    let roof = t.ok(
        "roof.generate",
        json!({"level_id": level, "shape": "gable", "pitch_deg": 45}),
    )["roof_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let dormer = t.ok(
        "dormer.create",
        json!({"roof_id": roof, "plane_id": 0, "kind": "gable", "position": [14000, 0], "width_mm": 1200, "height_mm": 1000}),
    )["dormer_id"]
        .as_str()
        .unwrap()
        .to_owned();
    t.ok(
        "material.apply",
        json!({"material_id": "roof_flat_tile", "target": {"kind": "object", "id": roof}}),
    );
    for w in walls.as_array().unwrap() {
        for face in ["left", "right"] {
            t.ok(
                "material.apply",
                json!({"material_id": "brick", "target": {"kind": "face", "id": w, "face": face}}),
            );
        }
    }
    let before = t.scene();
    let (r0, w0) = (
        t.part(&before, "roof", &dormer),
        t.part(&before, "wall", &dormer),
    );
    assert!(r0.texture.is_some() && w0.texture.is_some());
    // Motif deux fois plus petit : toutes les longueurs doublent, sur le toit et la façade.
    t.ok(
        "material.texture.set",
        json!({"object_id": roof, "face": "covering", "scale_mm": 660}),
    );
    for w in walls.as_array().unwrap() {
        for face in ["left", "right"] {
            t.ok(
                "material.texture.set",
                json!({"object_id": w, "face": face, "scale_mm": 450}),
            );
        }
    }
    let after = t.scene();
    for (was, now) in [
        (r0, t.part(&after, "roof", &dormer)),
        (w0.clone(), t.part(&after, "wall", &dormer)),
    ] {
        for (a, b) in was.uvs.iter().zip(&now.uvs) {
            for k in 0..2 {
                assert!((2.0 * a[k] - b[k]).abs() < 0.01, "{a:?} {b:?}");
            }
        }
    }
}

/// Zone de revêtement (crédence) : motif visible et réglable.
#[test]
fn req03_zone_de_revetement_texturee() {
    let mut t = T::new();
    let w = t.walls[0].clone();
    let zone = t.ok(
        "wall.finish_zone.create",
        json!({"segments": [{"wall_id": w, "side": "left", "start": 1200, "end": 2100}],
               "bottom": 900, "top": 1500, "material_id": "wall_tile_white"}),
    )["zone_id"]
        .as_str()
        .unwrap()
        .to_owned();
    // Devant du carrelage : motif compté depuis le bord de la zone et le plancher.
    let check = |part: &Part, side: f64| {
        let mut seen = 0;
        for k in 0..part.triangles.len() {
            let [a, b, c] = part.triangle(k);
            let flat = |i: usize| (a[i] - b[i]).abs() < 1e-6 && (a[i] - c[i]).abs() < 1e-6;
            if flat(0) || flat(2) {
                continue;
            }
            for (i, q) in part.triangles[k].into_iter().zip([a, b, c]) {
                let uv = part.uvs[i as usize].map(f64::from);
                // Face à gauche du mur : l'image va vers le départ du tracé (#624).
                let left = (b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2]) > 0.0;
                let way = if left { -1.0 } else { 1.0 };
                assert!(
                    (uv[0] - way * (q[0] - 1200.0) / side).abs() < 1e-3,
                    "{uv:?} {q:?}"
                );
                assert!((uv[1] - q[2] / side).abs() < 1e-3, "{uv:?} {q:?}");
                seen += 1;
            }
        }
        assert!(seen > 0);
    };
    let part = t.part(&t.scene(), "finish_zone", &zone);
    check(&part, part.texture.as_ref().expect("motif").side_mm);
    let pick = t.ok("material.pick", json!({"object_id": zone}));
    assert_eq!(pick["textures"][0]["material_id"], "wall_tile_white");
    t.ok(
        "material.texture.set",
        json!({"object_id": zone, "face": "covering", "scale_mm": 300}),
    );
    check(&t.part(&t.scene(), "finish_zone", &zone), 300.0);
    // Mur coupé au milieu de la zone : le motif continue d'un morceau à l'autre.
    t.ok("wall.split", json!({"wall_id": w, "at": 1700}));
    let s = t.scene();
    let parts: Vec<&Part> = s
        .parts
        .iter()
        .filter(|p| p.category == "finish_zone")
        .collect();
    assert_eq!(parts.len(), 2);
    for p in parts {
        check(p, 300.0);
    }
    // Zone supprimée : son réglage part avec elle, et revient à l'annulation.
    let count = |t: &T| t.ws.docs[&t.doc].project.finishes.textures.len();
    assert_eq!(count(&t), 1);
    t.ok("wall.finish_zone.delete", json!({"zone_id": zone}));
    assert_eq!(count(&t), 0);
    t.ok("history.undo", json!({}));
    assert_eq!(count(&t), 1);
    check(&t.part(&t.scene(), "finish_zone", &zone), 300.0);
}

/// #624 : vue de face, l'image va de gauche à droite sur les deux faces d'un mur ; ses bords
/// restent où ils étaient.
#[test]
fn t624_image_a_l_endroit_sur_les_deux_faces() {
    let mut t = T::new();
    // Mur vers la droite : la face droite se regarde depuis le bas du plan (x va vers la droite),
    // la face gauche depuis le haut (x va vers la gauche).
    let w = t.walls[0].clone();
    for (face, right) in [("right", 1.0), ("left", -1.0)] {
        t.ok(
            "material.apply",
            json!({"material_id": "brick", "target": {"kind": "face", "id": w, "face": face}}),
        );
        t.ok(
            "material.texture.set",
            json!({"object_id": w, "face": face, "scale_mm": 1000, "offset_mm": [250, 0]}),
        );
        let s = t.scene();
        let film = s
            .parts
            .iter()
            .find(|p| p.category == "finish" && p.face == Some(face))
            .unwrap();
        for (q, uv) in film.positions.iter().zip(&film.uvs) {
            let u = right * (q[0] - 250.0) / 1000.0;
            assert!((f64::from(uv[0]) - u).abs() < 1e-3, "{face} {q:?} {uv:?}");
            assert!((f64::from(uv[1]) - q[2] / 1000.0).abs() < 1e-3);
        }
    }
}

/// Mur en brique au placement par défaut, coupé puis réuni : aucune couture, aucune entrée de trop.
#[test]
fn req03_mur_coupe_sans_couture() {
    let mut t = T::new();
    let w = t.walls[0].clone();
    t.ok(
        "material.apply",
        json!({"material_id": "brick", "target": {"kind": "face", "id": w, "face": "left"}}),
    );
    let check = |t: &T, count: usize| {
        let s = t.scene();
        let films: Vec<&Part> = s
            .parts
            .iter()
            .filter(|p| p.category == "finish" && p.face == Some("left") && p.texture.is_some())
            .collect();
        assert_eq!(films.len(), count);
        for p in films {
            for (q, uv) in p.positions.iter().zip(&p.uvs) {
                assert!(
                    (f64::from(uv[0]) + q[0] / 900.0).abs() < 1e-3,
                    "{uv:?} {q:?}"
                );
            }
        }
    };
    check(&t, 1);
    let b = t.ok("wall.split", json!({"wall_id": w, "at": 1100}))["wall_ids"][1].clone();
    check(&t, 2);
    t.ok("wall.join", json!({"wall_ids": [b, w]}));
    check(&t, 1);
    assert!(t.ws.docs[&t.doc].project.finishes.textures.is_empty());
}

/// Exports 3D : l'image d'une matière du projet est à l'endroit et garde ses proportions.
#[test]
fn req09_image_a_l_endroit_dans_les_exports() {
    let dir = std::env::temp_dir().join(format!("plancraft-s069-export-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = |n: &str| dir.join(n).to_str().unwrap().to_owned();
    // Image deux fois plus large que haute.
    let img = Image {
        width: 64,
        height: 32,
        rgba: [200, 30, 30, 255].repeat(64 * 32),
    };
    std::fs::write(file("bande.png"), img.to_png()).unwrap();
    let mut t = T::new();
    let mat = t.ok(
        "material.create",
        json!({"name": "Bande", "family": "tile", "color": "#00ff00",
               "texture_path": file("bande.png"), "texture_scale_mm": 5000,
               "license": {"spdx": "CC0-1.0", "author": "Essai", "source_url": ""}}),
    )["material_id"]
        .clone();
    let w = t.walls[0].clone();
    t.ok(
        "material.apply",
        json!({"material_id": mat, "target": {"kind": "face", "id": w, "face": "left"}}),
    );
    // Motif de 5 000 × 2 500 mm sur un mur de 2 500 : une seule fois l'image en hauteur.
    let input = serde_json::from_value(json!({"doc": t.doc, "path": file("m.glb")})).unwrap();
    let m = plancraft_render::export3d::model(&t.ws, &input).unwrap();
    let mut seen = 0;
    for prim in m.all_nodes().iter().flat_map(|n| &n.primitives) {
        for (q, uv) in prim.positions.iter().zip(&prim.uvs) {
            // glTF : hauteur en y (m), v = 0 en haut de l'image et 1 en bas, à un motif près.
            let v = 1.0 + uv[1];
            assert!((v - (1.0 - q[1] / 2.5)).abs() < 0.01, "{q:?} {uv:?}");
            seen += 1;
        }
    }
    assert!(seen > 0);
    // OBJ et USDZ : origine en bas, v monte avec la hauteur du mur.
    t.ok("export.obj", json!({"path": file("m.obj")}));
    let obj = std::fs::read_to_string(file("m.obj")).unwrap();
    let nums = |l: &str| -> Vec<f64> {
        l.split_whitespace()
            .skip(1)
            .filter_map(|x| x.parse().ok())
            .collect()
    };
    let vs: Vec<Vec<f64>> = obj
        .lines()
        .filter(|l| l.starts_with("v "))
        .map(nums)
        .collect();
    let vts: Vec<Vec<f64>> = obj
        .lines()
        .filter(|l| l.starts_with("vt "))
        .map(nums)
        .collect();
    let mut pairs = 0;
    for f in obj.lines().filter(|l| l.starts_with("f ")) {
        for c in f.split_whitespace().skip(1) {
            let i: Vec<usize> = c.split('/').filter_map(|x| x.parse().ok()).collect();
            if c.contains("//") || i.len() < 2 {
                continue;
            }
            let (q, vt) = (&vs[i[0] - 1], &vts[i[1] - 1]);
            let k = (vt[1] - q[1] / 2.5).rem_euclid(1.0);
            assert!(!(0.01..=0.99).contains(&k), "{q:?} {vt:?}");
            pairs += 1;
        }
    }
    assert!(pairs > 0);
    t.ok("export.usdz", json!({"path": file("m.usdz")}));
    let raw = std::fs::read(file("m.usdz")).unwrap();
    let text = String::from_utf8_lossy(&raw);
    let list = |from: &str, key: &str| -> Vec<Vec<f64>> {
        let a = from.find(key).unwrap() + key.len();
        from[a..a + from[a..].find(']').unwrap()]
            .split(')')
            .map(|x| {
                x.split(['(', ','])
                    .filter_map(|n| n.trim().parse().ok())
                    .collect::<Vec<f64>>()
            })
            .filter(|v| !v.is_empty())
            .collect()
    };
    let st = text.find("primvars:st").expect("coordonnées USD");
    let start = text[..st].rfind("point3f[] points = [").unwrap();
    let (pts, sts) = (list(&text[start..], "points = ["), list(&text[st..], "= ["));
    assert_eq!(pts.len(), sts.len());
    let top = pts.iter().map(|q| q[1]).fold(f64::MIN, f64::max);
    for (q, s) in pts.iter().zip(&sts) {
        let k = (s[1] - q[1] / top).rem_euclid(1.0);
        assert!(!(0.01..=0.99).contains(&k), "{q:?} {s:?}");
    }
    std::fs::remove_dir_all(&dir).ok();
}

/// Une couche déjà décodée est reprise ; une image large garde ses proportions.
#[test]
fn couches_reprises_et_proportions() {
    let wide = Image {
        width: 60,
        height: 20,
        rgba: vec![255; 60 * 20 * 4],
    };
    let l = Layer::decode("asset:x".into(), &wide.to_png()).unwrap();
    assert!((l.aspect - 3.0).abs() < 1e-6);
    let mut t = T::new();
    let room = t.room.clone();
    t.ok(
        "material.apply",
        json!({"material_id": "tile", "target": {"kind": "room", "id": room}}),
    );
    let s = t.scene();
    let mut first = texture_layers(&s, &Default::default(), Vec::new());
    first[0].aspect = 3.0;
    let first = texture_layers(&s, &Default::default(), first);
    assert_eq!(
        first[0].aspect, 3.0,
        "couche reprise, pas décodée de nouveau"
    );
    let (a, b) = (
        vertices(&s, &texture_layers(&s, &Default::default(), Vec::new())),
        vertices(&s, &first),
    );
    for (a, b) in a.iter().zip(&b).filter(|(a, _)| a.layer >= 0.0) {
        assert!((b.uv[1] - 3.0 * a.uv[1]).abs() < 1e-3 && a.uv[0] == b.uv[0]);
    }
}

/// Lucarne pendante, façade percée par la fenêtre du mur : le motif du mur continue sur les
/// morceaux de façade, les jouées et les tableaux, rangs à la même hauteur, à un étage.
#[test]
fn req03_lucarne_pendante_motif_continu() {
    let mut t = T::new();
    let level = t.ok(
        "level.create",
        json!({"name": "Combles", "kind": "storey", "elevation": 2730, "storey_height": 2700, "floor_thickness": 200}),
    )["level_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let walls = t.ok(
        "wall.create",
        json!({"level_id": level, "points": [[0, 0], [8000, 0], [8000, 8000], [0, 8000]],
               "closed": true, "thickness": 200, "height": 2500}),
    )["wall_ids"]
        .clone();
    let roof = t.ok(
        "roof.generate",
        json!({"level_id": level, "shape": "gable", "pitch_deg": 45, "ridge_direction_deg": 0, "base_height": 2500}),
    )["roof_id"]
        .clone();
    let dormer = t.ok(
        "dormer.create",
        json!({"roof_id": roof, "plane_id": 0, "kind": "gable", "position": [4000, 200], "width_mm": 1200, "height_mm": 1000}),
    )["dormer_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut front = t.ok(
        "wall.create",
        json!({"level_id": level, "points": [[3300, 0], [4700, 0]], "thickness": 200, "height": 3600}),
    )["wall_ids"][0]
        .clone();
    t.ok(
        "window.place",
        json!({"wall_id": front, "offset": 250, "width": 900, "height": 1900, "sill": 1400, "kind": "double"}),
    );
    for w in walls.as_array().unwrap().iter().chain([&front]) {
        for face in ["left", "right"] {
            t.ok(
                "material.apply",
                json!({"material_id": "brick", "target": {"kind": "face", "id": w, "face": face}}),
            );
        }
    }
    let s = t.scene();
    let part = t.part(&s, "wall", &dormer);
    let side = part.texture.as_ref().expect("motif").side_mm;
    // Mur dont la façade suit le tracé.
    let motif = part.motif.expect("réglage de la façade");
    front = json!(motif.object_id);
    let x0 = t.ws.docs[&t.doc].project.levels[1]
        .walls
        .iter()
        .find(|w| json!(w.id) == front)
        .unwrap()
        .start[0];
    let (mut facade, mut sides, mut widths) = (0, 0, [f64::MAX, f64::MIN]);
    for k in 0..part.triangles.len() {
        let q = part.triangle(k);
        let flat = |i: usize| (1..3).all(|j| (q[0][i] - q[j][i]).abs() < 1e-6);
        for (i, q) in part.triangles[k].into_iter().zip(q) {
            let uv = part.uvs[i as usize].map(f64::from);
            if flat(0) || flat(1) {
                assert!(
                    (uv[1] - (q[2] - 2730.0) / side).abs() < 1e-3,
                    "{uv:?} {q:?}"
                );
            }
            if flat(1) {
                assert!(
                    (uv[0].abs() - (q[0] - x0).abs() / side).abs() < 1e-3,
                    "{uv:?} {q:?}"
                );
                facade += 1;
                widths = [widths[0].min(q[0]), widths[1].max(q[0])];
            } else if flat(0) {
                sides += 1;
            }
        }
    }
    // Façade percée : plus de deux morceaux, sur toute la largeur ; jouées et tableaux.
    assert!(facade > 9 && sides > 6, "{facade} {sides}");
    assert!(widths[1] - widths[0] > 1100.0, "{widths:?}");
}
