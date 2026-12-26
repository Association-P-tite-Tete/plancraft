//! Tests de la story S15.8 : fenêtres de toit à rotation et à projection (tableau « Vérification »).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{registry, CommandError, Env, Registry, Workspace};
use plancraft_geom::roof::{level_roofs, RoofGeometry, WindowPart};
use plancraft_model::{Level, Project, ProjectId, RoofWindow, RoofWindowOperation};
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
    roof: Value,
}

impl T {
    /// Maison 10 × 10 m (faces extérieures), deux pans à 45°, débord de 400 mm,
    /// murs de 2,50 m.
    fn new() -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg
            .execute(
                "project.new",
                json!({"name": "Maison", "country": "FR"}),
                &mut ws,
            )
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let l0 = ws.docs[&doc].project.levels[0].id.to_string();
        let mut t = Self {
            reg,
            ws,
            doc,
            roof: Value::Null,
        };
        t.run(
            "wall.create",
            json!({"level_id": l0, "points": [[100, 100], [9900, 100], [9900, 9900], [100, 9900]], "closed": true, "thickness": 200, "height": 2500}),
        );
        t.roof = t.run(
            "roof.generate",
            json!({"level_id": l0, "shape": "gable", "pitch_deg": 45, "ridge_direction_deg": 0, "eave_overhang": 400, "thickness": 250, "verge_overhang": 0}),
        )["roof_id"]
            .clone();
        t
    }
    fn exec(&mut self, name: &str, mut input: Value) -> Result<Value, CommandError> {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }
    fn run(&mut self, name: &str, input: Value) -> Value {
        self.exec(name, input)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
    }
}

impl T {
    fn project(&self) -> &Project {
        &self.ws.docs[&self.doc].project
    }
    fn level(&self) -> &Level {
        &self.project().levels[0]
    }
    fn geometry(&self) -> RoofGeometry {
        level_roofs(self.project(), self.level()).remove(0)
    }
    fn window(&self) -> &RoofWindow {
        &self.level().roofs[0].windows[0]
    }
    fn place(&mut self, extra: Value) -> Result<Value, CommandError> {
        let mut v = json!({"roof_id": self.roof, "plane_id": 0, "position": [5000, 2500], "width_mm": 780, "height_mm": 980});
        for (k, x) in extra.as_object().unwrap() {
            v[k] = x.clone();
        }
        self.exec("roof_window.place", v)
    }
    /// Écarts au dessus du pan (positifs vers le ciel) des sommets de l'ouvrant, bas puis haut.
    fn sash(&self) -> [f64; 2] {
        let g = self.geometry();
        let w = &g.windows[0];
        let cos = g.pans[w.plane].slope_deg.to_radians().cos();
        let pts: Vec<[f64; 3]> = w
            .faces
            .iter()
            .filter(|(p, _)| *p == WindowPart::Sash)
            .flat_map(|(_, f)| f.clone())
            .collect();
        // Pan sud : le bas de la pente est au plus petit `y`.
        let off = |q: &[f64; 3]| (q[2] - g.pans[w.plane].top([q[0], q[1]])) * cos;
        // Position le long de la pente, depuis le centre du châssis.
        let center = |k: usize| w.outline.iter().map(|q| q[k]).sum::<f64>() / 4.0;
        let (cy, cz) = (center(1), center(2));
        let along = |q: &[f64; 3]| q[1] - cy + q[2] - cz;
        let far = |low: bool| {
            pts.iter()
                .filter(|q| (along(q) < 0.0) == low)
                .map(off)
                .max_by(|a, b| a.abs().total_cmp(&b.abs()))
                .unwrap()
        };
        [far(true), far(false)]
    }
}

/// REQ-01, REQ-02 : type relu dans `roof.list`, fixe par défaut.
#[test]
fn req01_req02_type() {
    let mut t = T::new();
    t.place(json!({})).unwrap();
    t.place(json!({"position": [2500, 2500], "operation": "pivot", "open_deg": 30}))
        .unwrap();
    let list = t.run("roof.list", json!({}));
    let windows = &list["roofs"][0]["computed"]["windows"];
    assert_eq!(windows[0]["operation"], "fixed");
    assert!(windows[0].get("open_deg").is_none());
    assert_eq!(windows[1]["operation"], "pivot");
    assert_eq!(windows[1]["open_deg"], 30.0);
    // Une fenêtre fixe n'a pas d'ouvrant et n'écrit rien de neuf dans le projet.
    let saved = serde_json::to_value(t.window()).unwrap();
    assert!(saved.get("operation").is_none() && saved.get("open_deg").is_none());
    let g = t.geometry();
    let has = |k: usize, part| g.windows[k].faces.iter().any(|(p, _)| *p == part);
    assert!(has(0, WindowPart::Frame) && has(0, WindowPart::Glass) && !has(0, WindowPart::Sash));
    assert!(has(1, WindowPart::Sash));
}

/// REQ-03 : largeur et type modifiés, puis annulés et rétablis.
#[test]
fn req03_modifier() {
    let mut t = T::new();
    let id = t.place(json!({})).unwrap()["window_id"].clone();
    let before = t.project().clone();
    let out = t.run(
        "roof_window.update",
        json!({"window_id": id, "width_mm": 1140, "operation": "top_hung", "open_deg": 20, "position": [4000, 3000]}),
    );
    assert_eq!(out["window_id"], id);
    let after = t.project().clone();
    let w = t.window();
    assert_eq!((w.width, w.height), (1140.0, 980.0));
    assert_eq!(w.position, [4000.0, 3000.0]);
    assert_eq!(w.operation, RoofWindowOperation::TopHung);
    assert_eq!(w.open_deg, Some(20.0));
    t.run("history.undo", json!({}));
    assert_eq!(t.project(), &before);
    t.run("history.redo", json!({}));
    assert_eq!(t.project(), &after);
    // 0° la referme ; devenue fixe, elle se referme aussi.
    t.run(
        "roof_window.update",
        json!({"window_id": id, "open_deg": 0}),
    );
    assert_eq!(t.window().open_deg, None);
    t.run(
        "roof_window.update",
        json!({"window_id": id, "open_deg": 20}),
    );
    t.run(
        "roof_window.update",
        json!({"window_id": id, "operation": "fixed"}),
    );
    assert_eq!(t.window().open_deg, None);
    // Autre pan : le même châssis passe au nord.
    t.run(
        "roof_window.update",
        json!({"window_id": id, "plane_id": 2, "position": [4000, 7000]}),
    );
    assert_eq!(t.geometry().windows[0].plane, 2);
}

/// REQ-05, REQ-06 : projection autour du haut, rotation autour du milieu ; le percement du pan ne
/// bouge pas.
#[test]
fn req05_req06_ouvrant() {
    let mut t = T::new();
    let id = t.place(json!({"operation": "top_hung"})).unwrap()["window_id"].clone();
    let closed = t.geometry().windows[0].footprint.clone();
    let [low, high] = t.sash();
    assert!(low.abs() < 51.0 && high.abs() < 51.0, "fermée {low} {high}");
    t.run(
        "roof_window.update",
        json!({"window_id": id, "open_deg": 30}),
    );
    // Ouvrant haut de 890 mm : son bas s'écarte de 890 · sin 30°.
    let [low, _] = t.sash();
    assert!(
        (low - (445.0 + 15.0 * 30f64.to_radians().cos())).abs() < 0.5,
        "{low}"
    );
    t.run(
        "roof_window.update",
        json!({"window_id": id, "operation": "pivot"}),
    );
    let [low, high] = t.sash();
    assert!(low > 222.0 && low < 240.0, "bas vers l'extérieur {low}");
    assert!(
        high < -222.0 && high > -270.0,
        "haut vers l'intérieur {high}"
    );
    assert_eq!(t.geometry().windows[0].footprint, closed);
}

/// REQ-08 : deux pivotantes et une fixe.
#[test]
fn req08_metres() {
    let mut t = T::new();
    t.place(json!({"operation": "pivot"})).unwrap();
    t.place(json!({"operation": "pivot", "position": [2500, 2500]}))
        .unwrap();
    t.place(json!({"position": [7500, 2500]})).unwrap();
    let out = t.run("takeoff.compute", json!({"categories": ["roof_window"]}));
    let totals: Vec<(&str, f64)> = out["totals"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| (t["kind"].as_str().unwrap(), t["quantity"].as_f64().unwrap()))
        .collect();
    assert_eq!(totals.len(), 2, "{totals:?}");
    assert!(totals.contains(&("pivot", 2.0)) && totals.contains(&("fixed", 1.0)));
    // Une autre taille fait une autre ligne.
    t.place(json!({"operation": "pivot", "position": [4000, 2500], "width_mm": 550}))
        .unwrap();
    let out = t.run("takeoff.compute", json!({"categories": ["roof_window"]}));
    assert_eq!(out["totals"].as_array().unwrap().len(), 3);
}

/// REQ-09, REQ-10 : refus, projet inchangé.
#[test]
fn req09_req10_refus() {
    let mut t = T::new();
    let id = t.place(json!({})).unwrap()["window_id"].clone();
    let before = t.project().clone();
    let mut refused = |input: Value, code: &str| {
        let e = t.exec("roof_window.update", input).unwrap_err();
        assert_eq!(e.code, code);
        assert_eq!(t.project(), &before);
    };
    for v in [
        json!({"window_id": id, "operation": "pivot", "open_deg": 60}),
        json!({"window_id": id, "operation": "pivot", "open_deg": -1}),
        json!({"window_id": id, "open_deg": 20}),
        json!({"window_id": id, "width_mm": 0}),
    ] {
        refused(v, "invalid_input");
    }
    refused(
        json!({"window_id": id, "position": [5000, 4900]}),
        "opening_out_of_plane",
    );
    refused(
        json!({"window_id": ProjectId::from_u128(9)}),
        "window_not_found",
    );
    assert_eq!(
        t.place(json!({"open_deg": 20})).unwrap_err().code,
        "invalid_input"
    );
}

impl T {
    /// Emprises des fenêtres calculées, dans le plan du pan (pente à 45°) : `[x0, x1, v0, v1]`.
    fn panes(&self) -> Vec<[f64; 4]> {
        let v = std::f64::consts::SQRT_2;
        self.geometry()
            .windows
            .iter()
            .map(|w| {
                let lo = |k: usize| w.footprint.iter().map(|q| q[k]).fold(f64::MAX, f64::min);
                let hi = |k: usize| w.footprint.iter().map(|q| q[k]).fold(f64::MIN, f64::max);
                [lo(0), hi(0), lo(1) * v, hi(1) * v]
            })
            .collect()
    }
    fn pan_area(&mut self) -> f64 {
        let out = self.run("takeoff.compute", json!({"categories": ["roofing"]}));
        out["totals"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["kind"] == "pan")
            .unwrap()["quantity"]
            .as_f64()
            .unwrap()
    }
}

/// S15.9/REQ-01 à REQ-04 : quatre fenêtres alignées autour de la position, écart de 100 mm par
/// défaut, une ouverture percée par fenêtre.
#[test]
fn s15_9_req01_a_req04_groupe() {
    let mut t = T::new();
    let gross = t.pan_area();
    let id = t.place(json!({"columns": 2, "rows": 2})).unwrap()["window_id"].clone();
    let p = t.panes();
    assert_eq!(p.len(), 4);
    let near = |a: f64, b: f64| assert!((a - b).abs() < 0.01, "{a} contre {b}");
    near(p[1][0] - p[0][1], 100.0);
    near(p[2][2] - p[0][3], 100.0);
    near(p[0][2], p[1][2]);
    near(p[0][0], p[2][0]);
    near((p[0][0] + p[3][1]) / 2.0, 5000.0);
    near((p[0][2] + p[3][3]) / 2.0, 2500.0 * std::f64::consts::SQRT_2);
    let net = t.pan_area();
    assert!(
        (gross - net - 4.0 * 0.78 * 0.98).abs() < 0.011,
        "{gross} {net}"
    );
    let list = t.run("roof.list", json!({}));
    let grid = &list["roofs"][0]["computed"]["windows"][3]["grid"];
    assert_eq!(grid, &json!({"columns": 2, "rows": 2, "gap": 100.0}));
    t.run(
        "roof_window.update",
        json!({"window_id": id, "gap_mm": 140}),
    );
    let p = t.panes();
    near(p[1][0] - p[0][1], 140.0);
    near(p[2][2] - p[0][3], 140.0);
}

/// S15.9/REQ-05, REQ-06 : le groupe se compte, se déplace et se supprime d'un bloc ; ramené à une
/// fenêtre, il n'écrit plus rien dans le projet.
#[test]
fn s15_9_req05_req06_un_seul_objet() {
    let mut t = T::new();
    let id = t.place(json!({"columns": 2, "rows": 2})).unwrap()["window_id"].clone();
    let out = t.run("takeoff.compute", json!({"categories": ["roof_window"]}));
    assert_eq!(out["totals"].as_array().unwrap().len(), 1);
    assert_eq!(out["totals"][0]["quantity"], 4.0);
    let before = t.panes();
    t.run(
        "roof_window.update",
        json!({"window_id": id, "position": [6000, 2500]}),
    );
    for (a, b) in before.iter().zip(t.panes()) {
        assert!((b[0] - a[0] - 1000.0).abs() < 1e-6 && (b[2] - a[2]).abs() < 1e-6);
    }
    t.run("history.undo", json!({}));
    assert_eq!(t.panes(), before);
    t.run(
        "roof_window.update",
        json!({"window_id": id, "columns": 1, "rows": 1}),
    );
    assert_eq!(t.window().grid, None);
    t.run("roof_window.update", json!({"window_id": id, "columns": 3}));
    assert_eq!(t.panes().len(), 3);
    t.run("roof_window.delete", json!({"window_id": id}));
    assert!(t.panes().is_empty());
    t.run("history.undo", json!({}));
    assert_eq!(t.panes().len(), 3);
}

/// S15.9/REQ-07, REQ-08 : le groupe entier est refusé, projet inchangé.
#[test]
fn s15_9_req07_req08_refus() {
    let mut t = T::new();
    let before = t.project().clone();
    let e = t
        .place(json!({"columns": 5, "position": [1500, 2500]}))
        .unwrap_err();
    assert_eq!(e.code, "opening_out_of_plane");
    for v in [
        json!({"columns": 0}),
        json!({"columns": 11}),
        json!({"rows": 0}),
        json!({"rows": 11}),
        json!({"columns": 2, "gap_mm": -1}),
        json!({"columns": 2, "gap_mm": 10_001}),
        // Écart sans groupe : dit, pas perdu.
        json!({"gap_mm": 140}),
    ] {
        assert_eq!(t.place(v).unwrap_err().code, "invalid_input");
    }
    assert_eq!(t.project(), &before);
}

/// Pose, réglages, murs déplacés, puis suppression : chaque état se remet à l'identique, une
/// opération après l'autre ou en groupe.
#[test]
fn annulation_a_l_identique() {
    for grouped in [false, true] {
        let mut t = T::new();
        let id = "01a24f84-4c00-7000-8000-0000000000f1";
        let wall = t.level().walls[0].id;
        let all: Vec<_> = t.level().walls.iter().map(|w| w.id).collect();
        let roof = t.roof.clone();
        let ops = [
            (
                "roof_window.place",
                json!({"roof_id": roof, "plane_id": 0, "position": [5000, 2500], "width_mm": 780, "height_mm": 980, "operation": "pivot", "open_deg": 30, "window_id": id}),
            ),
            (
                "roof_window.update",
                json!({"window_id": id, "operation": "top_hung", "width_mm": 1140}),
            ),
            (
                "wall.update",
                json!({"wall_id": wall, "start": [100, 500], "end": [9900, 500]}),
            ),
            ("edit.move", json!({"ids": all, "vector": [300, 200]})),
            (
                "roof_window.update",
                json!({"window_id": id, "open_deg": 45, "position": [4000, 3000]}),
            ),
            (
                "roof_window.update",
                json!({"window_id": id, "operation": "fixed"}),
            ),
            ("roof_window.delete", json!({"window_id": id})),
        ];
        let mut states = vec![t.level().clone()];
        if grouped {
            t.run("history.begin_group", json!({"label": "essai"}));
        }
        for (name, input) in ops {
            t.run(name, input);
            states.push(t.level().clone());
        }
        if grouped {
            t.run("history.end_group", json!({}));
            states = vec![states.remove(0), states.pop().unwrap()];
        }
        let last = states.pop().unwrap();
        for _ in 0..2 {
            for s in states.iter().rev() {
                t.run("history.undo", json!({}));
                assert_eq!(t.level(), s);
            }
            for _ in &states {
                t.run("history.redo", json!({}));
            }
            assert_eq!(t.level(), &last);
        }
    }
}
