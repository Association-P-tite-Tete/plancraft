//! Calepinage en plan et en 3D (S04.5/REQ-02 à REQ-04) : joints dessinés, rangées décalées,
//! pose diagonale, éléments posés au-dessus du sol.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::view3d::View3d;
use plancraft_commands::{Env, Registry, Workspace};
use plancraft_model::ProjectId;
use plancraft_render::command::registry;
use plancraft_render::model3d::scene_3d;
use plancraft_render::plan_scene;
use plancraft_render::scene::Shape;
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
    room: String,
}

impl T {
    fn new() -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg
            .execute("project.new", json!({"name": "Calepinage"}), &mut ws)
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let level = ws.docs[&doc].project.levels[0].id.to_string();
        reg.execute(
            "wall.create",
            json!({"doc": doc, "level_id": level,
                   "points": [[0, 0], [3000, 0], [3000, 2000], [0, 2000]],
                   "closed": true, "thickness": 200, "height": 2500, "alignment": "left"}),
            &mut ws,
        )
        .unwrap();
        let room = ws.docs[&doc].project.levels[0].rooms[0].id.to_string();
        Self { reg, ws, doc, room }
    }

    fn set(&mut self, extra: Value) -> ProjectId {
        let mut input = json!({"doc": self.doc, "room_id": self.room, "material_id": "tile",
                               "tile": {"w": 600, "h": 600}, "joint": 3, "origin": [0, 0]});
        for (k, v) in extra.as_object().unwrap() {
            input[k] = v.clone();
        }
        let out = self
            .reg
            .execute("floor.layout.set", input, &mut self.ws)
            .unwrap()
            .output;
        serde_json::from_value(out["layout_id"].clone()).unwrap()
    }

    /// Anneaux des éléments dessinés en plan.
    fn rings(&self, id: ProjectId) -> Vec<Vec<[f64; 2]>> {
        let scene = plan_scene(&self.ws.docs[&self.doc].project);
        scene
            .items
            .iter()
            .filter(|i| i.object_id == id)
            .map(|i| {
                assert_eq!(i.category, "floor_layout");
                match &i.shape {
                    Shape::Polygon(p) => p.clone(),
                    Shape::Polyline(p) => p.clone(),
                }
            })
            .collect()
    }
}

fn min_x(ring: &[[f64; 2]]) -> f64 {
    ring.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min)
}

#[test]
fn req04_joints_en_plan_et_elements_en_3d() {
    let mut t = T::new();
    let id = t.set(json!({}));
    let rings = t.rings(id);
    // 5 colonnes × 4 rangées (la dernière coupée) ; joints de 3 mm entre éléments.
    assert_eq!(rings.len(), 20, "{}", rings.len());
    let mut xs: Vec<i64> = rings.iter().map(|r| min_x(r).round() as i64).collect();
    xs.sort_unstable();
    xs.dedup();
    assert_eq!(xs, vec![0, 603, 1206, 1809, 2412]);

    let s = scene_3d(&t.ws.docs[&t.doc].project, &View3d::default());
    let part = s
        .parts
        .iter()
        .find(|p| p.object_id == id)
        .expect("éléments en 3D");
    assert_eq!(part.category, "floor_layout");
    let [lo, hi] = s.object_bbox(id).unwrap();
    assert!(lo[2] > 0.0 && (hi[2] - lo[2]).abs() < 1e-9, "{lo:?} {hi:?}");
}

#[test]
fn req02_rangees_decalees() {
    let mut t = T::new();
    let id = t.set(json!({"pattern": "offset", "joint": 0}));
    // Rangée 2 (y de 600 à 1200) : coupes de 300 mm aux deux bouts.
    let row: Vec<f64> = t
        .rings(id)
        .iter()
        .filter(|r| r.iter().all(|p| p[1] >= 599.0 && p[1] <= 1201.0))
        .map(|r| min_x(r))
        .collect();
    assert!(row.iter().any(|x| (x - 300.0).abs() < 1e-6), "{row:?}");
}

#[test]
fn req03_pose_diagonale() {
    let mut t = T::new();
    let id = t.set(json!({"pattern": "diagonal", "joint": 0}));
    let diagonal = t.rings(id).iter().any(|r| {
        r.windows(2).any(|w| {
            let (dx, dy) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
            dx.abs() > 1.0 && (dx.abs() - dy.abs()).abs() < 1e-6
        })
    });
    assert!(diagonal, "arêtes à 45°");
}
