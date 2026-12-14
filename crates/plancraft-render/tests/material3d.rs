//! S06.7 : finitions dans la vue 3D, pipette et pinceau (REQ-03, REQ-05, REQ-06).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::view3d::View3d;
use plancraft_commands::{Env, Registry, Workspace};
use plancraft_render::command::registry;
use plancraft_render::material::{face_at, pick_input, BrushTool, FaceHit};
use plancraft_render::model3d::{color, scene_3d, Scene3d};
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
    walls: Vec<String>,
    room: String,
}

impl T {
    /// Pièce de 4 × 3 m (axes), murs de 20 cm et 2,5 m tracés dans le sens trigonométrique.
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
                       "points": [[0, 0], [4000, 0], [4000, 3000], [0, 3000]],
                       "closed": true, "thickness": 200, "height": 2500}),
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

    fn hit(&self, o: [f64; 3], d: [f64; 3]) -> FaceHit {
        face_at(&self.ws.docs[&self.doc].project, &self.scene(), o, d).expect("face touchée")
    }
}

/// Œil au milieu de la pièce, à 1,5 m.
const EYE: [f64; 3] = [2000.0, 1500.0, 1500.0];

#[test]
fn sans_finition_scene_inchangee() {
    let t = T::new();
    let s = t.scene();
    assert!(s.parts.iter().all(|p| p.rgba.is_none()));
    assert!(!s
        .parts
        .iter()
        .any(|p| p.category == "finish" || p.category == "floor"));
}

#[test]
fn req03_finitions_visibles_en_3d() {
    let mut t = T::new();
    let room = t.room.clone();
    t.ok(
        "material.apply",
        json!({"material_id": "tile", "target": {"kind": "room", "id": room}}),
    );
    let s = t.scene();
    // Sol fini, plafond teinté, 4 pellicules sur les faces intérieures des murs.
    let floor = s
        .parts
        .iter()
        .find(|p| p.category == "floor")
        .expect("sol fini");
    assert_eq!(floor.object_id.to_string(), room);
    let tile = [0xd9, 0xd2, 0xc5, 0xff];
    assert_eq!(floor.rgba, Some(tile));
    assert_eq!(
        color(floor),
        [217.0 / 255.0, 210.0 / 255.0, 197.0 / 255.0, 1.0]
    );
    let ceiling = s.parts.iter().find(|p| p.category == "ceiling").unwrap();
    assert_eq!(ceiling.rgba, Some(tile));
    let films: Vec<_> = s.parts.iter().filter(|p| p.category == "finish").collect();
    assert_eq!(films.len(), 4);
    assert!(films
        .iter()
        .all(|p| p.face == Some("left") && p.rgba == Some(tile)));
}

#[test]
fn req05_faces_reconnues_au_rayon() {
    let mut t = T::new();
    let w0 = t.walls[0].clone();
    let room = t.room.clone();
    // Sans finition : la normale du mur donne la face ; vers le bas, le sol ; vers le haut, le
    // plafond.
    let h = t.hit(EYE, [0.0, -1.0, 0.0]);
    assert_eq!(h.object_id.to_string(), w0);
    assert_eq!(h.face, Some("left"));
    let h = t.hit(EYE, [0.0, 0.0, -1.0]);
    assert_eq!(
        (h.object_id.to_string(), h.face),
        (room.clone(), Some("floor"))
    );
    let h = t.hit(EYE, [0.0, 0.0, 1.0]);
    assert_eq!(
        (h.object_id.to_string(), h.face),
        (room.clone(), Some("ceiling"))
    );
    // De l'extérieur : face droite.
    let h = t.hit([2000.0, -5000.0, 1500.0], [0.0, 1.0, 0.0]);
    assert_eq!(
        (h.object_id.to_string(), h.face),
        (w0.clone(), Some("right"))
    );
    // Avec une pellicule de finition : même face ; la pipette la lit.
    t.ok(
        "material.apply",
        json!({"material_id": "facing_brick",
               "target": {"kind": "face", "id": w0, "face": "left"}}),
    );
    let h = t.hit(EYE, [0.0, -1.0, 0.0]);
    assert_eq!(h.face, Some("left"));
    let out = t.ok("material.pick", pick_input(&h));
    assert_eq!(out["material_id"], "facing_brick");
    assert_eq!(out["source"], "face");
}

#[test]
fn req06_pinceau_sur_trois_faces() {
    let mut t = T::new();
    let mut brush = BrushTool::new("paint_sage");
    for d in [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0]] {
        let input = {
            let p = &t.ws.docs[&t.doc].project;
            brush
                .click(p, &t.scene(), EYE, d)
                .expect("face sous le pinceau")
        };
        let out = t.ok("material.apply", input);
        assert_eq!(out["faces_changed"], 1);
    }
    let p = &t.ws.docs[&t.doc].project;
    let n: usize = p.finishes.faces.values().map(|f| f.len()).sum();
    assert_eq!(n, 3);
    // Pipette puis pinceau : le matériau repris devient le matériau courant.
    let w0 = t.walls[0].clone();
    let picked = t.ok("material.pick", json!({"object_id": w0, "face": "left"}));
    brush.take(picked["material_id"].as_str().unwrap());
    assert_eq!(brush.material_id, "paint_sage");
    // Hors du bâtiment : rien.
    let p = &t.ws.docs[&t.doc].project;
    let none = brush.click(p, &t.scene(), [0.0, 0.0, 100_000.0], [0.0, 0.0, 1.0]);
    assert!(none.is_none());
}
