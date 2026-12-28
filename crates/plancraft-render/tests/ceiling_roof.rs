//! Plafond en pente au droit des lucarnes et des fenêtres de toit : depuis la pièce, un regard vers
//! le haut rencontre le plafond, l'habillage de la trémie, un mur ou la fenêtre, jamais le dessous
//! de la couverture ni le ciel.

use plancraft_commands::{view3d::View3d, Env, Workspace};
use plancraft_geom::roof::{level_roofs, RoofGeometry};
use plancraft_render::model3d::{scene_3d, Scene3d};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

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

type P3 = [f64; 3];

struct T {
    reg: plancraft_commands::Registry<Workspace>,
    ws: Workspace,
    doc: String,
    roof: String,
    room: String,
    turn: f64,
}

impl T {
    fn run(&mut self, n: &str, mut i: Value) -> Value {
        i["doc"] = self.doc.clone().into();
        self.reg
            .execute(n, i, &mut self.ws)
            .unwrap_or_else(|e| panic!("{n} : {e:?}"))
            .output
    }

    fn at(&self, q: [f64; 2]) -> [f64; 2] {
        let (s, c) = self.turn.to_radians().sin_cos();
        [q[0] * c - q[1] * s, q[0] * s + q[1] * c]
    }

    /// Combles de 10 × 8 m sous un toit à deux pentes de 45°, murs de 1,20 m, maison tournée de
    /// `turn` degrés, plafond suivant le toit 300 mm dessous, avec ou sans partie plate.
    fn new(turn: f64, max: Option<f64>) -> Self {
        let reg = plancraft_render::command::registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let new = reg.execute("project.new", json!({"name": "M"}), &mut ws);
        let doc = new.unwrap().output["doc"].as_str().unwrap().to_owned();
        let level = ws.docs[&doc].project.levels[0].id.to_string();
        let mut t = T {
            reg,
            ws,
            doc,
            roof: String::new(),
            room: String::new(),
            turn,
        };
        let pts = [[0.0, 0.0], [10000.0, 0.0], [10000.0, 8000.0], [0.0, 8000.0]].map(|q| t.at(q));
        t.run("wall.create", json!({"level_id": level, "points": pts, "closed": true, "thickness": 200, "height": 1200}));
        let roof = t.run("roof.generate", json!({"level_id": level, "shape": "gable", "pitch_deg": 45, "ridge_direction_deg": turn, "thickness": 200}));
        t.roof = roof["roof_id"].as_str().unwrap().to_owned();
        let p = &t.ws.docs[&t.doc].project;
        t.room = p.levels[0].rooms[0].id.to_string();
        let (_, mut planes) = t.geometry();
        for x in planes.as_array_mut().unwrap() {
            x["low_height"] = json!(x["low_height"].as_f64().unwrap() - 300.0);
        }
        let mut i = json!({"room_id": t.room, "planes": planes});
        if let Some(m) = max {
            i["max_height"] = json!(m);
        }
        t.run("ceiling.set", i);
        t
    }

    fn scene(&self) -> Scene3d {
        scene_3d(&self.ws.docs[&self.doc].project, &View3d::default())
    }

    /// Toiture calculée et plans de plafond qui en suivent la sous-face.
    fn geometry(&self) -> (RoofGeometry, Value) {
        let p = &self.ws.docs[&self.doc].project;
        let g = level_roofs(p, &p.levels[0]).remove(0);
        let planes = serde_json::to_value(g.ceiling_planes(&p.levels[0])).unwrap();
        (g, planes)
    }

    /// Côté du pan qui part du mur `y = 0`.
    fn plane(&self) -> usize {
        let (g, _) = self.geometry();
        let far = self.at([5000.0, 0.0]);
        let off = |k: usize| {
            let (a, b) = (g.outline[k].a, g.outline[k].b);
            ((a[0] + b[0]) / 2.0 - far[0]).hypot((a[1] + b[1]) / 2.0 - far[1])
        };
        let edges = g.pans.iter().map(|p| p.edge);
        edges.min_by(|a, b| off(*a).total_cmp(&off(*b))).unwrap()
    }
}

/// Premier morceau rencontré par le rayon ; un morceau à un seul côté visible ne l'arrête que de ce
/// côté.
fn hit(s: &Scene3d, o: P3, d: P3) -> Option<(&'static str, f64)> {
    let sub = |a: P3, b: P3| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let dot = |a: P3, b: P3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let cross = |a: P3, b: P3| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let mut best: Option<(&'static str, f64)> = None;
    for part in &s.parts {
        for t in &part.triangles {
            let [a, b, c] = t.map(|i| part.positions[i as usize].map(f64::from));
            let (e1, e2) = (sub(b, a), sub(c, a));
            let n = cross(e1, e2);
            let den = dot(n, d);
            if den.abs() < 1e-9 || (part.one_sided && den > 0.0) {
                continue;
            }
            let r = dot(n, sub(a, o)) / den;
            if r <= 1.0 || best.is_some_and(|(_, x)| x <= r) {
                continue;
            }
            let q = [o[0] + r * d[0], o[1] + r * d[1], o[2] + r * d[2]];
            // Distance au côté, positive à l'intérieur : le joint entre deux triangles, en
            // simple précision, n'est pas un trou.
            let side = |u: P3, v: P3| {
                let e = sub(v, u);
                dot(cross(e, sub(q, u)), n) / (dot(n, n) * dot(e, e)).sqrt()
            };
            if side(a, b) > -0.1 && side(b, c) > -0.1 && side(c, a) > -0.1 {
                best = Some((part.category, r));
            }
        }
    }
    best
}

/// Regards vers le haut depuis une grille de points de la pièce, à 1 m du sol.
fn look_up(t: &T, x: [f64; 2]) -> Vec<(P3, P3, Option<&'static str>)> {
    let s = t.scene();
    let mut bad = Vec::new();
    for i in 0..5 {
        for j in 0..3 {
            let q = t.at([
                x[0] + (x[1] - x[0]) * (f64::from(i) + 0.47) / 5.0,
                700.0 + 1300.0 * f64::from(j),
            ]);
            for k in 0..96 {
                let (az, el) = (
                    f64::from(k % 24) * 15.0 + 3.1,
                    20.0 + f64::from(k / 24) * 19.0,
                );
                let ((sa, ca), (se, ce)) = (az.to_radians().sin_cos(), el.to_radians().sin_cos());
                let d = [ce * ca, ce * sa, se];
                let o = [q[0], q[1], 1000.0];
                let h = hit(&s, o, d).map(|h| h.0);
                if !matches!(h, Some("ceiling" | "wall" | "frame" | "glass" | "lining")) {
                    bad.push((o, d, h));
                }
            }
        }
    }
    bad
}

#[test]
fn la_couverture_ne_se_voit_pas_depuis_la_piece() {
    let shapes = [
        json!({"kind": "gable"}),
        json!({"kind": "shed"}),
        json!({"kind": "reverse"}),
        json!({"kind": "hip"}),
        json!({"kind": "half_hip"}),
        json!({"kind": "trapezoid"}),
        json!({"kind": "pediment"}),
        json!({"kind": "arched"}),
        json!({"kind": "oculus", "width_mm": 900, "height_mm": 900}),
        json!({"kind": "vent"}),
        json!({"kind": "gable", "placement": "hanging"}),
    ];
    let mut wrong = Vec::new();
    for (turn, max) in [(0.0, None), (0.0, Some(2500.0)), (33.0, Some(2500.0))] {
        for shape in &shapes {
            let mut t = T::new(turn, max);
            let mut i = json!({"roof_id": t.roof, "plane_id": t.plane(), "position": t.at([5000.0, 900.0]), "width_mm": 1200, "height_mm": 1000});
            for (k, v) in shape.as_object().unwrap() {
                i[k] = v.clone();
            }
            t.run("dormer.create", i);
            let mut bad = look_up(&t, [3500.0, 6500.0]);
            // Un outeau n'a pas de façade : on voit dehors quand rien ne le ferme.
            if shape["kind"] == "vent" && max.is_none() {
                bad.retain(|b| b.2.is_some());
            }
            if !bad.is_empty() {
                wrong.push(format!(
                    "{turn} {max:?} {shape} : {} {:?}",
                    bad.len(),
                    bad[0]
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Fenêtre de toit dans la partie en pente, ou à cheval sur la partie plate du plafond.
#[test]
fn fenetre_de_toit_degagee() {
    let mut wrong = Vec::new();
    for (turn, max) in [(0.0, None), (0.0, Some(2500.0)), (33.0, Some(2500.0))] {
        for y in [900.0, 1300.0] {
            let mut t = T::new(turn, max);
            let i = json!({"roof_id": t.roof, "plane_id": t.plane(), "position": t.at([5000.0, y]), "width_mm": 1140, "height_mm": 1180});
            t.run("roof_window.place", i);
            let bad = look_up(&t, [3500.0, 6500.0]);
            if !bad.is_empty() {
                wrong.push(format!("{turn} {max:?} {y} : {} {:?}", bad.len(), bad[0]));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
