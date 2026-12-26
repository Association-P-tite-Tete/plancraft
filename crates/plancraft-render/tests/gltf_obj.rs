//! Tests de la story S12.5 : `export.gltf`, `export.obj` et `import.model` (REQ-01 à REQ-11).
//!
//! Le `.glb` exporté est relu par la bibliothèque `gltf` (validation de la structure) puis écrit
//! dans `target/tmp/plancraft-reference.glb`, contrôlé en CI par le validateur glTF officiel de
//! Khronos (`scripts/ci/check_gltf.py`). La chaise importée est un modèle fait par le test
//! (CC0) : pieds, assise, dossier, bois texturé.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use plancraft_commands::view3d::View3d;
use plancraft_commands::{CommandError, Env, IoError, Registry, Workspace};
use plancraft_io::mesh::{self, Material, Model3, Node, Primitive, Texture};
use plancraft_model::{Project, ProjectId};
use plancraft_render::model3d::{scene_3d, Look};
use serde_json::{json, Value};

/// Horloge fixe et fichiers en mémoire.
struct TestEnv {
    ids: AtomicU64,
    files: Mutex<BTreeMap<String, Vec<u8>>>,
}
impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        1_797_328_800_000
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
    fn read_file(&self, path: &str) -> Result<Vec<u8>, IoError> {
        self.files
            .lock()
            .unwrap()
            .get(path)
            .cloned()
            .ok_or_else(|| IoError {
                code: "file_not_found",
                path: path.to_owned(),
                detail: String::new(),
            })
    }
}

/// Image PNG de `w × h` pixels aux veines de bois.
fn wood_png(w: u32, h: u32) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut e = png::Encoder::new(&mut out, w, h);
        e.set_color(png::ColorType::Rgb);
        e.set_depth(png::BitDepth::Eight);
        let mut wr = e.write_header().unwrap();
        let data: Vec<u8> = (0..w * h)
            .flat_map(|i| {
                let v = if (i % w) % 4 < 2 { 150 } else { 120 };
                [v, (v as f32 * 0.7) as u8, (v as f32 * 0.45) as u8]
            })
            .collect();
        wr.write_image_data(&data).unwrap();
    }
    out
}

/// Pavé `[lo, hi]` en mètres (convention glTF : +y vertical), avec coordonnées de texture.
fn cube(p: &mut Primitive, lo: [f32; 3], hi: [f32; 3]) {
    let v = |x: usize, y: usize, z: usize| {
        [
            if x == 0 { lo[0] } else { hi[0] },
            if y == 0 { lo[1] } else { hi[1] },
            if z == 0 { lo[2] } else { hi[2] },
        ]
    };
    // Faces sortantes, sens trigonométrique vu de l'extérieur.
    let faces = [
        [v(0, 0, 1), v(1, 0, 1), v(1, 1, 1), v(0, 1, 1)],
        [v(1, 0, 0), v(0, 0, 0), v(0, 1, 0), v(1, 1, 0)],
        [v(0, 0, 0), v(0, 0, 1), v(0, 1, 1), v(0, 1, 0)],
        [v(1, 0, 1), v(1, 0, 0), v(1, 1, 0), v(1, 1, 1)],
        [v(0, 1, 1), v(1, 1, 1), v(1, 1, 0), v(0, 1, 0)],
        [v(0, 0, 0), v(1, 0, 0), v(1, 0, 1), v(0, 0, 1)],
    ];
    for f in faces {
        let base = p.positions.len() as u32;
        p.positions.extend(f);
        p.uvs
            .extend([[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]]);
        p.indices
            .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
}

/// Chaise de 450 × 500 × 900 mm : quatre pieds, assise et dossier en bois texturé, patins
/// métalliques. Faite pour le test, versée au domaine public (CC0).
fn chair() -> Model3 {
    let mut wood = Primitive::default();
    for (x, z) in [(-0.2, -0.22), (0.17, -0.22), (-0.2, 0.2), (0.17, 0.2)] {
        cube(&mut wood, [x, 0.02, z], [x + 0.03, 0.45, z + 0.03]);
    }
    cube(&mut wood, [-0.225, 0.45, -0.25], [0.225, 0.49, 0.25]);
    cube(&mut wood, [-0.225, 0.49, -0.25], [0.225, 0.9, -0.22]);
    let mut feet = Primitive {
        material: 1,
        ..Primitive::default()
    };
    for (x, z) in [(-0.2, -0.22), (0.17, -0.22), (-0.2, 0.2), (0.17, 0.2)] {
        cube(&mut feet, [x, 0.0, z], [x + 0.03, 0.02, z + 0.03]);
    }
    Model3 {
        nodes: vec![Node {
            name: "chaise".into(),
            primitives: vec![wood, feet],
            children: Vec::new(),
        }],
        materials: vec![
            Material {
                name: "chene".into(),
                base_color: [1.0, 1.0, 1.0, 1.0],
                roughness: 0.65,
                metallic: 0.0,
                texture: Some(0),
            },
            Material {
                name: "patin".into(),
                base_color: [0.3, 0.3, 0.32, 1.0],
                roughness: 0.3,
                metallic: 1.0,
                texture: None,
            },
        ],
        textures: vec![Texture {
            name: "chene.png".into(),
            media_type: "image/png".into(),
            bytes: wood_png(8, 8),
        }],
    }
}

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    env: Arc<TestEnv>,
    doc: String,
    rdc: ProjectId,
}

fn pid(v: &Value) -> ProjectId {
    v.as_str().unwrap().parse().unwrap()
}

const CC0: &str = r#"{"spdx": "CC0-1.0", "author": "Projet PlanCraft (test)", "source_url": "https://example.org/chaise"}"#;

impl T {
    fn empty() -> Self {
        let reg = plancraft_render::command::registry();
        // Une plage d'identifiants par test : la table des objets importés est commune au
        // processus, deux tests parallèles ne doivent pas y produire le même identifiant.
        static RUNS: AtomicU64 = AtomicU64::new(0);
        let run = RUNS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let env = Arc::new(TestEnv {
            ids: AtomicU64::new((run << 32) + 1),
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
        let rdc = ws.docs[&doc].project.levels[0].id;
        Self {
            reg,
            ws,
            env,
            doc,
            rdc,
        }
    }

    /// Maison de 6 × 4 m : porte, fenêtre, étage avec trémie et escalier, canapé du catalogue.
    fn house() -> Self {
        let mut t = Self::empty();
        let rect = json!([[0, 0], [6000, 0], [6000, 4000], [0, 4000]]);
        let walls = t.ok(
            "wall.create",
            json!({"level_id": t.rdc, "points": rect, "closed": true, "thickness": 200}),
        )["wall_ids"]
            .clone();
        t.ok(
            "door.place",
            json!({"wall_id": walls[0], "offset": 1000, "width": 900, "height": 2100, "kind": "swing"}),
        );
        t.ok(
            "window.place",
            json!({"wall_id": walls[1], "offset": 1500, "width": 1200, "height": 1200, "sill": 900, "kind": "double"}),
        );
        let r1 = pid(&t.ok(
            "level.create",
            json!({"name": "R+1", "kind": "storey", "storey_height": 2700, "floor_thickness": 200}),
        )["level_id"]);
        t.ok(
            "wall.create",
            json!({"level_id": r1, "points": rect, "closed": true, "thickness": 200}),
        );
        t.ok(
            "slab_opening.create",
            json!({"level_id": r1, "polygon": [[4500, 900], [5700, 900], [5700, 3800], [4500, 3800]], "usage": "stairs"}),
        );
        t.ok(
            "stair.create",
            json!({"from_level_id": t.rdc, "to_level_id": r1, "shape": "straight", "origin": [5100, 1000], "direction_deg": 90, "width": 1000}),
        );
        t.ok("room.detect", json!({"level_id": t.rdc}));
        t.ok(
            "library.place",
            json!({"item_id": "sofa-3", "level_id": t.rdc, "point": [2000, 2500]}),
        );
        t
    }

    fn run(&mut self, name: &str, mut input: Value) -> Result<Value, CommandError> {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|r| r.output)
    }

    fn ok(&mut self, name: &str, input: Value) -> Value {
        self.run(name, input)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
    }

    fn err(&mut self, name: &str, input: Value) -> CommandError {
        self.run(name, input).expect_err(name)
    }

    fn put(&self, path: &str, bytes: Vec<u8>) {
        self.env.files.lock().unwrap().insert(path.into(), bytes);
    }

    fn file(&self, path: &str) -> Vec<u8> {
        self.env.files.lock().unwrap()[path].clone()
    }

    fn project(&self) -> &Project {
        &self.ws.docs[&self.doc].project
    }

    /// Importe la chaise (glb) et rend son identifiant de bibliothèque.
    fn import_chair(&mut self) -> String {
        self.put("/modeles/chaise.glb", mesh::write_glb(&chair()));
        let out = self.ok(
            "import.model",
            json!({"path": "/modeles/chaise.glb", "name": "Chaise en chêne", "category": "dining",
                   "license": serde_json::from_str::<Value>(CC0).unwrap()}),
        );
        out["library_item_id"].as_str().unwrap().to_owned()
    }
}

fn reference_path(name: &str) -> std::path::PathBuf {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp");
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

fn all_positions(n: &Node) -> Vec<[f32; 3]> {
    let mut out: Vec<[f32; 3]> = n
        .primitives
        .iter()
        .flat_map(|p| p.positions.clone())
        .collect();
    for c in &n.children {
        out.extend(all_positions(c));
    }
    out
}

#[test]
fn req01_req03_req04_req11_export_gltf() {
    let mut t = T::house();
    let chair_id = t.import_chair();
    let rdc = t.rdc;
    t.ok(
        "library.place",
        json!({"item_id": chair_id, "level_id": rdc, "point": [4000, 1500]}),
    );
    // Bois texturé du projet sur les murs de la pièce (REQ-11).
    let png = base64_png();
    let asset = t.ok(
        "asset.add",
        json!({"media_type": "image/png", "base64": png, "name": "lambris.png"}),
    )["asset_id"]
        .clone();
    let wood = t.ok(
        "material.create",
        json!({"name": "Lambris", "family": "wood", "color": "#b08050", "texture_asset": asset,
               "texture_scale_mm": 500, "roughness": 0.55,
               "license": {"spdx": "CC0-1.0", "author": "Projet PlanCraft (test)"}}),
    )["material_id"]
        .clone();
    let room = t.project().levels[0].rooms[0].id;
    t.ok(
        "material.apply",
        json!({"material_id": wood, "target": {"kind": "room", "id": room}}),
    );
    let out = t.ok("export.gltf", json!({"path": "/sortie/maison.glb"}));
    let bytes = t.file("/sortie/maison.glb");
    assert_eq!(out["bytes"], bytes.len());
    assert!(out["nodes"].as_u64().unwrap() >= 2 + 5);
    std::fs::write(reference_path("plancraft-reference.glb"), &bytes).unwrap();

    // REQ-01 : glTF 2.0 binaire, relu et validé par la bibliothèque gltf.
    assert_eq!(&bytes[..4], b"glTF");
    assert_eq!(u32::from_le_bytes(bytes[4..8].try_into().unwrap()), 2);
    let g = gltf::Gltf::from_slice(&bytes).expect("glTF valide");
    assert_eq!(g.document.as_json().asset.version, "2.0");

    // REQ-04 : un nœud racine par niveau, nommé, puis un nœud par catégorie.
    let scene = g.default_scene().unwrap();
    let roots: Vec<String> = scene
        .nodes()
        .map(|n| n.name().unwrap().to_owned())
        .collect();
    let levels: Vec<String> = t.project().levels.iter().map(|l| l.name.clone()).collect();
    assert_eq!(roots, levels);
    let rdc_node = scene.nodes().next().unwrap();
    let categories: Vec<String> = rdc_node
        .children()
        .map(|n| n.name().unwrap().to_owned())
        .collect();
    // REQ-03 : murs, menuiseries, planchers, escalier, mobilier.
    for c in [
        "wall",
        "frame",
        "glass",
        "door",
        "slab",
        "stair",
        "furniture",
    ] {
        assert!(
            categories.iter().any(|x| x == c),
            "{c} absent de {categories:?}"
        );
    }
    assert!(rdc_node.children().all(|n| n.mesh().is_some()));

    // REQ-11 : matériaux PBR, texture et rugosité du bois ; texture de la chaise importée.
    let m = mesh::read_gltf(&bytes, &mut |_| None).unwrap();
    let lambris = m.materials.iter().find(|x| x.name == "Lambris").unwrap();
    assert!((lambris.roughness - 0.55).abs() < 1e-3);
    assert!(lambris.texture.is_some());
    let chene = m.materials.iter().find(|x| x.name == "chene").unwrap();
    assert!((chene.roughness - 0.65).abs() < 1e-3);
    let tex = &m.textures[chene.texture.unwrap()];
    assert_eq!(tex.bytes, wood_png(8, 8));
    let patin = m.materials.iter().find(|x| x.name == "patin").unwrap();
    assert!((patin.metallic - 1.0).abs() < 1e-6);
    assert_eq!(g.images().count(), 2);
    // Chaque primitive texturée a ses coordonnées de texture.
    for mesh in g.meshes() {
        for p in mesh.primitives() {
            if p.material()
                .pbr_metallic_roughness()
                .base_color_texture()
                .is_some()
            {
                assert!(p.get(&gltf::Semantic::TexCoords(0)).is_some());
            }
        }
    }
}

fn base64_png() -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(wood_png(16, 16))
}

#[test]
fn req02_export_obj_et_mtl_lisibles() {
    let mut t = T::house();
    let chair_id = t.import_chair();
    let rdc = t.rdc;
    t.ok(
        "library.place",
        json!({"item_id": chair_id, "level_id": rdc, "point": [4000, 1500]}),
    );
    let out = t.ok("export.obj", json!({"path": "/sortie/maison.obj"}));
    assert_eq!(out["mtl_path"], "/sortie/maison.mtl");
    let obj = t.file("/sortie/maison.obj");
    let mtl = String::from_utf8(t.file("/sortie/maison.mtl")).unwrap();
    assert!(String::from_utf8_lossy(&obj).contains("mtllib maison.mtl"));
    assert!(mtl.contains("map_Kd texture-1.png"));
    assert!(mtl.contains("Pm 1"));
    let env = t.env.clone();
    let back = mesh::read_obj(&obj, &mut |n| env.read_file(&format!("/sortie/{n}")).ok()).unwrap();
    let exported = mesh::read_gltf(
        &{
            t.ok("export.gltf", json!({"path": "/sortie/m.glb"}));
            t.file("/sortie/m.glb")
        },
        &mut |_| None,
    )
    .unwrap();
    assert_eq!(back.triangles(), exported.triangles());
    // Groupes nommés niveau/catégorie.
    assert!(back
        .nodes
        .iter()
        .any(|n| n.name == "Rez-de-chaussée/wall" || n.name.ends_with("/wall")));
    assert!(back.textures.iter().any(|x| x.bytes == wood_png(8, 8)));
}

#[test]
fn req05_metres_axe_vertical_y() {
    let mut t = T::empty();
    let rdc = t.rdc;
    t.ok(
        "wall.create",
        json!({"level_id": rdc, "points": [[0, 0], [5000, 0]], "thickness": 200}),
    );
    t.ok("export.gltf", json!({"path": "/m.glb"}));
    let m = mesh::read_gltf(&t.file("/m.glb"), &mut |_| None).unwrap();
    // Nœud des murs (le plancher du niveau est à part), mis à plat à la lecture.
    let pts: Vec<[f32; 3]> = m
        .nodes
        .iter()
        .filter(|n| n.name == "wall")
        .flat_map(all_positions)
        .collect();
    let span = |k: usize| {
        let lo = pts.iter().map(|q| q[k]).fold(f32::INFINITY, f32::min);
        let hi = pts.iter().map(|q| q[k]).fold(f32::NEG_INFINITY, f32::max);
        (lo, hi)
    };
    // Mur de 5000 mm : 5,0 unités le long de x.
    let (x0, x1) = span(0);
    assert!((x1 - x0 - 5.0).abs() < 1e-4, "{x0} {x1}");
    // Hauteur sur +y, depuis le sol.
    let (y0, y1) = span(1);
    let h = t.project().levels[0].walls[0].height;
    assert!(y0.abs() < 1e-4);
    assert!((f64::from(y1) - h / 1000.0).abs() < 1e-3, "{y1} {h}");
    // Épaisseur 200 mm le long de z (−y du projet).
    let (z0, z1) = span(2);
    assert!((z1 - z0 - 0.2).abs() < 1e-4);
}

#[test]
fn req06_import_glb_objet_de_bibliotheque() {
    let mut t = T::empty();
    let id = t.import_chair();
    assert!(id.starts_with("imported-"));
    let p = t.project();
    let item = &p.imported_items[0];
    assert_eq!(item.name, "Chaise en chêne");
    assert_eq!(item.size, [450.0, 500.0, 900.0]);
    assert_eq!(item.triangles, 10 * 12);
    assert_eq!(item.license.spdx, "CC0-1.0");
    assert_eq!(p.assets[&item.asset_id].media_type, "model/gltf-binary");
    // Dans la bibliothèque du document, posable.
    let list = t.ok("library.list", json!({"category": "dining"}));
    let listed = list["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["item_id"] == id.as_str())
        .unwrap()
        .clone();
    assert_eq!(listed["name"], "Chaise en chêne");
    assert_eq!(listed["license"], "CC0-1.0");
    assert!(listed["thumbnail"].as_str().unwrap().starts_with("<svg"));
    let rdc = t.rdc;
    let placed = t.ok(
        "library.place",
        json!({"item_id": id, "level_id": rdc, "point": [1000, 1000], "rotation_deg": 90}),
    );
    assert_eq!(placed["size"], json!([450.0, 500.0, 900.0]));
    let object = pid(&placed["object_id"]);
    let s = scene_3d(t.project(), &View3d::default());
    let parts: Vec<_> = s.parts.iter().filter(|p| p.object_id == object).collect();
    assert_eq!(parts.len(), 2);
    assert!(parts.iter().any(|p| p.uvs.len() == p.positions.len()));
    assert!(matches!(parts[0].look, Some(Look::Imported { .. })));
    // Tourné de 90° : la profondeur (500) est le long de x.
    let b = s.object_bbox(object).unwrap();
    assert!((b[1][0] - b[0][0] - 500.0).abs() < 0.5);
    assert!((b[1][1] - b[0][1] - 450.0).abs() < 0.5);
    assert!((b[1][2] - 900.0).abs() < 0.5);
    // Annulation : l'objet posé puis l'objet de bibliothèque disparaissent ; rétablissement.
    t.ok("history.undo", json!({}));
    t.ok("history.undo", json!({}));
    assert!(t.project().imported_items.is_empty());
    t.ok("history.redo", json!({}));
    assert_eq!(t.project().imported_items[0].id, id);
    // Retrait direct refusé tant qu'un objet est posé.
    t.ok("history.redo", json!({}));
    let e = t.err("library.imported.delete", json!({"library_item_id": id}));
    assert_eq!(e.code, "item_in_use");
}

#[test]
fn req06_import_obj_mtl_texture_et_enregistrement() {
    let mut t = T::empty();
    let (obj, mtl) = mesh::write_obj(&chair(), "chaise.mtl");
    t.put("/m/chaise.obj", obj.into_bytes());
    t.put("/m/chaise.mtl", mtl.into_bytes());
    t.put("/m/chene.png", wood_png(8, 8));
    let out = t.ok(
        "import.model",
        json!({"path": "/m/chaise.obj", "name": "Chaise OBJ", "category": "dining",
               "license": serde_json::from_str::<Value>(CC0).unwrap()}),
    );
    assert_eq!(out["size_mm"], json!([450.0, 500.0, 900.0]));
    let id = out["library_item_id"].as_str().unwrap().to_owned();
    let asset = t.project().imported_items[0].asset_id.clone();
    let glb = t.ws.docs[&t.doc].assets[&asset].clone();
    let m = mesh::read_gltf(&glb, &mut |_| None).unwrap();
    assert_eq!(m.textures.len(), 1);
    assert_eq!(m.textures[0].bytes, wood_png(8, 8));
    // Fichier voisin manquant : erreur claire.
    t.put("/n/chaise.obj", t.file("/m/chaise.obj"));
    t.put("/n/chaise.mtl", t.file("/m/chaise.mtl"));
    let e = t.err(
        "import.model",
        json!({"path": "/n/chaise.obj", "name": "X", "category": "dining",
               "license": serde_json::from_str::<Value>(CC0).unwrap()}),
    );
    assert_eq!(e.code, "file_not_found");
    // Enregistré puis rouvert : l'objet importé se dessine toujours.
    let rdc = t.rdc;
    let object = pid(&t.ok(
        "library.place",
        json!({"item_id": id, "level_id": rdc, "point": [0, 0]}),
    )["object_id"]);
    t.ok("project.save", json!({"path": "/p/maison.plancraft"}));
    let opened = t
        .reg
        .execute(
            "project.open",
            json!({"path": "/p/maison.plancraft"}),
            &mut t.ws,
        )
        .unwrap()
        .output["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let p = &t.ws.docs[&opened].project;
    assert_eq!(p.imported_items[0].id, id);
    let s = scene_3d(p, &View3d::default());
    assert!(s.object_bbox(object).is_some());
}

#[test]
fn req07_redimensionner_proportionnellement_ou_par_axe() {
    let mut t = T::empty();
    let id = t.import_chair();
    let rdc = t.rdc;
    let placed = t.ok(
        "library.place",
        json!({"item_id": id, "level_id": rdc, "point": [0, 0], "scale": 1.2}),
    );
    assert_eq!(placed["size"], json!([540.0, 600.0, 1080.0]));
    let object = pid(&placed["object_id"]);
    t.ok(
        "object.resize",
        json!({"object_id": object, "size_mm": [540.0, 500.0, 900.0]}),
    );
    let s = scene_3d(t.project(), &View3d::default());
    let b = s.object_bbox(object).unwrap();
    assert!((b[1][0] - b[0][0] - 540.0).abs() < 0.5);
    assert!((b[1][1] - b[0][1] - 500.0).abs() < 0.5);
    assert!((b[1][2] - b[0][2] - 900.0).abs() < 0.5);
}

#[test]
fn req08_contour_vu_de_dessus() {
    let mut t = T::empty();
    let id = t.import_chair();
    let outline = t.project().imported_items[0].outline.clone();
    // Enveloppe convexe de la chaise : son emprise de 450 × 500.
    let xs: Vec<f64> = outline.iter().map(|q| q[0]).collect();
    let ys: Vec<f64> = outline.iter().map(|q| q[1]).collect();
    let span = |v: &[f64]| {
        v.iter().cloned().fold(f64::MIN, f64::max) - v.iter().cloned().fold(f64::MAX, f64::min)
    };
    assert!((span(&xs) - 450.0).abs() < 0.2);
    assert!((span(&ys) - 500.0).abs() < 0.2);
    let rdc = t.rdc;
    t.ok(
        "library.place",
        json!({"item_id": id, "level_id": rdc, "point": [1000, 2000], "scale": [2.0, 1.0, 1.0]}),
    );
    let o = &t.project().levels[0].objects[0];
    let strokes = plancraft_render::object::strokes(o);
    assert_eq!(strokes.len(), 1);
    let line = &strokes[0];
    assert_eq!(line.first(), line.last());
    let lx: Vec<f64> = line.iter().map(|q| q[0]).collect();
    assert!((span(&lx) - 900.0).abs() < 0.5);
    assert!(lx.iter().all(|x| (550.0..=1450.0).contains(x)));
}

#[test]
fn req09_licence_obligatoire() {
    let mut t = T::empty();
    t.put("/c.glb", mesh::write_glb(&chair()));
    for license in [
        Value::Null,
        json!({"spdx": "", "author": "X"}),
        json!({"spdx": "CC0-1.0", "author": ""}),
        json!({"spdx": "CC-BY-NC-4.0", "author": "X"}),
    ] {
        let mut input = json!({"path": "/c.glb", "name": "Chaise", "category": "dining"});
        if !license.is_null() {
            input["license"] = license;
        }
        let e = t.err("import.model", input);
        assert_eq!(e.code, "license_required");
        assert!(plancraft_commands::i18n::has_key("fr", &e.message_key));
        assert!(plancraft_commands::i18n::has_key("en", &e.message_key));
    }
    assert!(t.project().imported_items.is_empty());
    // Autres refus : format inconnu, catégorie inconnue.
    t.put("/c.txt", b"bonjour".to_vec());
    let e = t.err(
        "import.model",
        json!({"path": "/c.txt", "name": "X", "category": "dining",
               "license": serde_json::from_str::<Value>(CC0).unwrap()}),
    );
    assert_eq!(e.code, "unsupported_media_type");
    let e = t.err(
        "import.model",
        json!({"path": "/c.glb", "name": "X", "category": "garage_inconnu",
               "license": serde_json::from_str::<Value>(CC0).unwrap()}),
    );
    assert_eq!(e.code, "invalid_input");
}

#[test]
fn req10_modele_trop_complexe() {
    let mut t = T::empty();
    assert_eq!(t.ws.max_model_triangles, 200_000);
    // 2 millions de triangles (dégénérés) sur trois sommets.
    let n = 2_000_000usize;
    let big = Model3 {
        nodes: vec![Node {
            name: "gros".into(),
            primitives: vec![Primitive {
                material: 0,
                positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
                uvs: Vec::new(),
                indices: (0..n).flat_map(|_| [0u32, 1, 2]).collect(),
            }],
            children: Vec::new(),
        }],
        materials: vec![Material::default()],
        textures: Vec::new(),
    };
    t.put("/gros.glb", mesh::write_glb(&big));
    let e = t.err(
        "import.model",
        json!({"path": "/gros.glb", "name": "Gros", "category": "living",
               "license": serde_json::from_str::<Value>(CC0).unwrap()}),
    );
    assert_eq!(e.code, "model_too_complex");
    assert_eq!(e.params["triangles"], 2_000_000);
    assert_eq!(e.params["max"], 200_000);
    assert!(t.project().imported_items.is_empty());
}

#[test]
fn export_par_niveau_et_phase() {
    let mut t = T::house();
    let rdc = t.rdc;
    t.ok(
        "export.gltf",
        json!({"path": "/rdc.glb", "levels": [rdc], "phase": "project"}),
    );
    let g = gltf::Gltf::from_slice(&t.file("/rdc.glb")).unwrap();
    assert_eq!(g.default_scene().unwrap().nodes().count(), 1);
    let e = t.err(
        "export.gltf",
        json!({"path": "/x.glb", "levels": [ProjectId::nil()]}),
    );
    assert_eq!(e.code, "level_not_found");
}

/// Image PNG de `side` pixels au grain irrégulier (peu compressible).
fn grain_png(side: u32) -> Vec<u8> {
    let mut seed = 0x2545_f491_u32;
    let data: Vec<u8> = (0..side * side * 3)
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            (seed >> 24) as u8
        })
        .collect();
    let mut out = Vec::new();
    {
        let mut e = png::Encoder::new(&mut out, side, side);
        e.set_color(png::ColorType::Rgb);
        e.set_depth(png::BitDepth::Eight);
        e.write_header().unwrap().write_image_data(&data).unwrap();
    }
    out
}

/// Maison avec un lambris texturé de `side` pixels sur les murs de la pièce.
fn house_textured(side: u32) -> T {
    use base64::Engine as _;
    let mut t = T::house();
    let png = base64::engine::general_purpose::STANDARD.encode(grain_png(side));
    let asset = t.ok(
        "asset.add",
        json!({"media_type": "image/png", "base64": png, "name": "parquet.png"}),
    )["asset_id"]
        .clone();
    let wood = t.ok(
        "material.create",
        json!({"name": "Parquet", "family": "wood", "color": "#b08050", "texture_asset": asset,
               "texture_scale_mm": 500, "roughness": 0.55,
               "license": {"spdx": "CC0-1.0", "author": "Projet PlanCraft (test)"}}),
    )["material_id"]
        .clone();
    let room = t.project().levels[0].rooms[0].id;
    t.ok(
        "material.apply",
        json!({"material_id": wood, "target": {"kind": "room", "id": room}}),
    );
    t
}

/// S12.14 REQ-01, REQ-05 : paquet USDZ valide, matériaux PBR et texture du parquet.
#[test]
fn s12_14_req01_req05_export_usdz() {
    let mut t = house_textured(64);
    let out = t.ok("export.usdz", json!({"path": "/sortie/maison.usdz"}));
    let bytes = t.file("/sortie/maison.usdz");
    assert_eq!(out["bytes"], bytes.len());
    assert!(out.get("texture_reductions").is_none());
    let names = plancraft_io::usdz::check(&bytes).expect("USDZ valide");
    assert_eq!(names[0], "scene.usda");
    assert!(
        names.iter().any(|n| n.starts_with("textures/")),
        "{names:?}"
    );
    std::fs::write(reference_path("plancraft-reference.usdz"), &bytes).unwrap();
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut usda = String::new();
    std::io::Read::read_to_string(&mut z.by_name("scene.usda").unwrap(), &mut usda).unwrap();
    assert!(usda.contains("UsdPreviewSurface"));
    assert!(usda.contains("UsdUVTexture"));
    assert!(usda.contains("float inputs:roughness = 0.55"));
    assert!(usda.contains("texCoord2f[] primvars:st"));
}

/// S12.14 REQ-03 : maison de 6 m au 1:50 → 12 cm.
#[test]
fn s12_14_req03_echelle_de_maquette() {
    let mut t = T::house();
    t.ok("export.usdz", json!({"path": "/m.usdz", "scale": 50}));
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(t.file("/m.usdz"))).unwrap();
    let mut usda = String::new();
    std::io::Read::read_to_string(&mut z.by_name("scene.usda").unwrap(), &mut usda).unwrap();
    let xs: Vec<f64> = usda
        .lines()
        .filter_map(|l| l.trim().strip_prefix("point3f[] points = ["))
        .flat_map(|l| {
            l.trim_end_matches(']')
                .split("), (")
                .map(|p| {
                    p.trim_matches(['(', ')'])
                        .split(", ")
                        .next()
                        .unwrap()
                        .parse::<f64>()
                        .unwrap()
                })
                .collect::<Vec<_>>()
        })
        .collect();
    let width =
        xs.iter().cloned().fold(f64::MIN, f64::max) - xs.iter().cloned().fold(f64::MAX, f64::min);
    // Murs extérieurs de 6 m d'axe en axe, 200 mm d'épaisseur : 6,2 m hors tout.
    assert!((width - 6.2 / 50.0).abs() < 1e-3, "{width}");
}

/// S12.14 REQ-04, REQ-06 : textures réduites sous la taille maximale, sinon refus.
#[test]
fn s12_14_req04_req06_taille_maximale() {
    let mut t = house_textured(1024);
    let full = t.ok("export.usdz", json!({"path": "/a.usdz"}))["bytes"]
        .as_u64()
        .unwrap();
    let max = full / 3;
    let out = t.ok("export.usdz", json!({"path": "/b.usdz", "max_bytes": max}));
    assert!(out["bytes"].as_u64().unwrap() <= max, "{out}");
    assert!(out["texture_reductions"].as_u64().unwrap() >= 1);
    plancraft_io::usdz::check(&t.file("/b.usdz")).unwrap();
    let e = t.err("export.usdz", json!({"path": "/c.usdz", "max_bytes": 1000}));
    assert_eq!(e.code, "export_too_large");
    assert_eq!(e.path, "/max_bytes");
    let e = t.err("export.usdz", json!({"path": "/c.usdz", "scale": 0}));
    assert_eq!(e.code, "invalid_input");
}
