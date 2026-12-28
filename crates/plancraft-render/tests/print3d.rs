//! Tests de la story S12.17 : `export.print3d`, maquette imprimable en STL binaire ou en 3MF
//! (REQ-01 à REQ-05).

use std::collections::BTreeMap;
use std::io::Read;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use plancraft_commands::{CommandError, Env, IoError, Registry, Workspace};
use plancraft_io::print3d::{leaks, Mesh};
use plancraft_model::ProjectId;
use plancraft_render::print3d::{meshes, Print3dInput};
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

impl T {
    fn empty() -> Self {
        let reg = plancraft_render::command::registry();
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
        let rdc = ws.docs[&doc].project.levels[0].id;
        Self {
            reg,
            ws,
            env,
            doc,
            rdc,
        }
    }

    /// Maison R+1 de 6 × 4 m : porte, fenêtre, trémie à l'étage, toiture à deux pans.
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
        t.ok("roof.generate", json!({"level_id": r1, "shape": "gable"}));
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

    fn file(&self, path: &str) -> Vec<u8> {
        self.env.files.lock().unwrap()[path].clone()
    }

    fn meshes(&self, input: Value) -> Vec<Mesh> {
        let mut input = input;
        input["doc"] = self.doc.clone().into();
        input["path"] = "x".into();
        let input: Print3dInput = serde_json::from_value(input).unwrap();
        meshes(&self.ws, &input)
            .unwrap()
            .0
            .into_iter()
            .map(|(m, _)| m)
            .collect()
    }
}

#[test]
fn req01_req04_maison_en_3mf_trois_objets() {
    let mut t = T::house();
    let out = t.ok(
        "export.print3d",
        json!({"path": "/tmp/maison.3mf", "format": "3mf", "scale": 100}),
    );
    let objects = out["objects"].as_array().unwrap();
    assert_eq!(objects.len(), 3, "{out}");
    let kinds: Vec<&str> = objects
        .iter()
        .map(|o| o["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["level", "level", "roof"]);
    assert!(objects[2]["name"].as_str().unwrap().contains("R+1"));
    // Paquet 3MF lisible : types de contenu, relation, modèle en mm, un objet par élément.
    let bytes = t.file("/tmp/maison.3mf");
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    for name in ["[Content_Types].xml", "_rels/.rels"] {
        assert!(z.by_name(name).is_ok(), "{name}");
    }
    let mut model = String::new();
    z.by_name("3D/3dmodel.model")
        .unwrap()
        .read_to_string(&mut model)
        .unwrap();
    assert!(model.contains("unit=\"millimeter\""));
    assert_eq!(model.matches("<object ").count(), 3);
    assert_eq!(model.matches("<item ").count(), 3);
    let tris: u64 = objects
        .iter()
        .map(|o| o["triangles"].as_u64().unwrap())
        .sum();
    assert_eq!(model.matches("<triangle ").count() as u64, tris);
}

#[test]
fn req02_maillages_fermes_et_orientes() {
    let t = T::house();
    let ms = t.meshes(json!({"format": "stl", "scale": 100}));
    assert_eq!(ms.len(), 3);
    for m in &ms {
        assert!(!m.triangles.is_empty(), "{}", m.name);
        assert_eq!(leaks(m), Vec::new(), "{}", m.name);
        // Orientation vers l'extérieur : volume positif.
        assert!(m.volume() > 0.0, "{}", m.name);
    }
}

#[test]
fn req03_echelle_au_centieme() {
    let mut t = T::empty();
    t.ok(
        "wall.create",
        json!({"level_id": t.rdc, "points": [[0, 0], [5000, 0]], "thickness": 200}),
    );
    let out = t.ok(
        "export.print3d",
        json!({"path": "/tmp/mur.stl", "format": "stl", "scale": 100}),
    );
    let size = &out["objects"][0]["size_mm"];
    assert_eq!(size[0].as_f64().unwrap(), 50.0, "{out}");
    assert_eq!(size[1].as_f64().unwrap(), 2.0, "{out}");
    // STL binaire : 80 octets d'en-tête, nombre de triangles, 50 octets par triangle.
    let stl = t.file("/tmp/mur.stl");
    let n = u32::from_le_bytes(stl[80..84].try_into().unwrap()) as usize;
    assert_eq!(n, out["objects"][0]["triangles"].as_u64().unwrap() as usize);
    assert_eq!(stl.len(), 84 + 50 * n);
}

#[test]
fn req05_cloison_trop_fine_epaissie_et_signalee() {
    let mut t = T::empty();
    let id = t.ok(
        "wall.create",
        json!({"level_id": t.rdc, "points": [[0, 0], [3000, 0]], "thickness": 50}),
    )["wall_ids"][0]
        .clone();
    let out = t.ok(
        "export.print3d",
        json!({"path": "/tmp/c.3mf", "format": "3mf", "scale": 100, "min_wall_mm": 1.0}),
    );
    let w = &out["warnings"][0];
    assert_eq!(w["code"], "thickened", "{out}");
    assert_eq!(w["object_id"], id);
    assert_eq!(w["from_mm"].as_f64().unwrap(), 0.5);
    assert_eq!(w["to_mm"].as_f64().unwrap(), 1.0);
    assert_eq!(out["objects"][0]["size_mm"][1].as_f64().unwrap(), 1.0);
    // Assez épaisse : rien à signaler.
    let out = t.ok(
        "export.print3d",
        json!({"path": "/tmp/c.3mf", "format": "3mf", "scale": 20}),
    );
    assert!(out.get("warnings").is_none(), "{out}");
}

#[test]
fn niveaux_choisis_et_erreurs() {
    let mut t = T::house();
    let rdc = t.rdc;
    let out = t.ok(
        "export.print3d",
        json!({"path": "/tmp/r.stl", "format": "stl", "scale": 50, "levels": [rdc]}),
    );
    assert_eq!(out["objects"].as_array().unwrap().len(), 1);
    let e = t
        .run(
            "export.print3d",
            json!({"path": "/tmp/r.stl", "format": "stl", "scale": 0}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    let e = t
        .run(
            "export.print3d",
            json!({"path": "/tmp/r.stl", "format": "stl", "scale": 100, "levels": ["0193d2a0-0000-7000-8000-0000000000ff"]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "level_not_found");
    // Requête : le projet ne change pas, rien dans l'historique.
    let h = t.ok("history.list", json!({}));
    assert!(!h.to_string().contains("export.print3d"));
}

/// #757 : un mur attaché à la toiture la suit aussi dans la maquette, plus bas ou plus haut qu'elle,
/// percé ou non ; un mur sans attache garde sa hauteur.
#[test]
fn mur_attache_arase_et_eleve() {
    let volume = |t: &T| -> f64 {
        let input: Print3dInput = serde_json::from_value(
            json!({"doc": t.doc, "path": "/m.stl", "format": "stl", "scale": 1}),
        )
        .unwrap();
        let (items, _) = meshes(&t.ws, &input).unwrap();
        let (m, _) = items.iter().find(|(_, o)| o.kind == "level").unwrap();
        assert!(leaks(m).is_empty());
        let six: f64 = (m.triangles.iter())
            .map(|k| {
                let [a, b, c] = k.map(|i| m.vertices[i as usize]);
                a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
                    + a[2] * (b[0] * c[1] - b[1] * c[0])
            })
            .sum();
        six / 6e9
    };
    let lines = [
        json!([[3000, 200], [3000, 5800]]),
        json!([[1000, 1000], [7000, 5000]]),
        json!([[300, 1500], [9700, 1500]]),
    ];
    for (k, line) in lines.iter().enumerate() {
        for height in [2000, 2500, 3000, 4000, 9000] {
            for hole in [false, true] {
                let mut t = T::empty();
                t.ok(
                    "wall.create",
                    json!({"level_id": t.rdc, "points": [[100, 100], [9900, 100], [9900, 5900], [100, 5900]], "closed": true, "thickness": 200, "height": 2500}),
                );
                t.ok(
                    "roof.generate",
                    json!({"level_id": t.rdc, "shape": "hip", "pitch_deg": 45, "base_height": 2500, "eave_overhang": 300}),
                );
                let empty = volume(&t);
                let id = t.ok(
                    "wall.create",
                    json!({"level_id": t.rdc, "points": line, "thickness": 200, "height": height}),
                )["wall_ids"][0]
                    .clone();
                if hole {
                    t.ok(
                        "window.place",
                        json!({"wall_id": id, "offset": 1500, "width": 900, "height": 800, "sill": 900, "kind": "double"}),
                    );
                }
                let hole = if hole { 0.9 * 0.8 * 0.2 } else { 0.0 };
                let p = &t.ws.docs[&t.doc].project;
                let l = p.levels[0].walls.last().unwrap().length() / 1e3;
                let free = l * f64::from(height) / 1e3 * 0.2 - hole;
                let got = volume(&t) - empty;
                assert!(
                    (got - free).abs() < 1e-3,
                    "libre {k} {height} : {got} {free}"
                );
                t.ok("wall.attach_to_roof", json!({"wall_ids": [id]}));
                let p = &t.ws.docs[&t.doc].project;
                let (level, w) = (&p.levels[0], p.levels[0].walls.last().unwrap());
                let ring = plancraft_commands::wall_roof::outline(p, level, w).unwrap();
                let want = plancraft_geom::wall_roof::area(&ring) / 1e6 * 0.2 - hole;
                let got = volume(&t) - empty;
                // Le contour se lit sur l'axe du mur, d'où l'écart d'un millième à un arêtier.
                assert!(
                    (got / want - 1.0).abs() < 1e-3,
                    "attaché {k} {height} : {got} au lieu de {want}"
                );
            }
        }
    }
}

/// #761 : les parois de lucarne dont l'épaisseur est réglée s'impriment ; sans réglage, la maquette
/// ne change pas. Une paroi trop fine est épaissie et signalée.
#[test]
fn parois_de_lucarne_imprimees() {
    let mut t = T::empty();
    t.ok(
        "wall.create",
        json!({"level_id": t.rdc, "points": [[100, 100], [9900, 100], [9900, 9900], [100, 9900]], "closed": true, "thickness": 200, "height": 2500}),
    );
    let roof = t.ok(
        "roof.generate",
        json!({"level_id": t.rdc, "shape": "gable", "pitch_deg": 45, "ridge_direction_deg": 0, "thickness": 250}),
    )["roof_id"]
        .clone();
    let volume = |t: &T| -> f64 {
        let list = t.meshes(json!({"format": "stl", "scale": 1}));
        for m in &list {
            assert!(leaks(m).is_empty(), "{}", m.name);
        }
        list[1].volume() / 1e9
    };
    let bare = volume(&t);
    let id = t.ok(
        "dormer.create",
        json!({"roof_id": roof, "plane_id": 0, "kind": "shed", "position": [5000, 800], "width_mm": 1200, "height_mm": 1000}),
    )["dormer_id"]
        .clone();
    assert!((volume(&t) - bare).abs() < 1e-9);
    // Deux joues de 120 mm au-dessus du pan : triangles de 1 m sur 1 / (1 − tan 15°).
    t.ok(
        "dormer.update",
        json!({"dormer_id": id, "cheek_thickness_mm": 120}),
    );
    let cheeks = 0.12 / (1.0 - 15f64.to_radians().tan());
    assert!((volume(&t) - bare - cheeks).abs() < 1e-4);
    let out = t.ok(
        "export.print3d",
        json!({"path": "/tmp/lucarne.stl", "format": "stl", "scale": 200}),
    );
    assert_eq!(
        out["warnings"],
        json!([{"code": "thickened", "object_id": id, "from_mm": 0.6, "to_mm": 1.0}])
    );
}

/// Maison d'exemple de cinq niveaux : l'avancement ne déborde plus, les maillages sont fermés.
#[test]
fn maison_de_cinq_niveaux_imprimee() {
    let mut t = T::empty();
    let bytes = include_bytes!("../../../assets/samples/maison-de-ville.plancraft");
    t.env
        .write_file_atomic("m.plancraft", bytes)
        .expect("fichier en mémoire");
    let opened = t
        .reg
        .execute("project.open", json!({"path": "m.plancraft"}), &mut t.ws)
        .unwrap();
    t.doc = opened.output["doc"].as_str().unwrap().to_owned();
    assert!(t.ws.docs[&t.doc].project.levels.len() > 4);
    let ms = t.meshes(json!({"format": "stl", "scale": 100}));
    assert!(ms.len() > 4);
    for m in &ms {
        assert_eq!(leaks(m), Vec::new(), "{}", m.name);
        assert!(m.volume() > 0.0, "{}", m.name);
    }
}
