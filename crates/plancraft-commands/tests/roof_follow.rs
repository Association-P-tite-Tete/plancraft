//! Toiture d'une maison déplacée, tournée ou retournée d'un bloc : pans réglés, lucarnes et fenêtres
//! de toit restent au même endroit de la maison (#702, #707, #718).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{registry, Env, Registry, Workspace};
use plancraft_geom::roof::{level_roofs, RoofGeometry};
use plancraft_geom::transform::Transform;
use plancraft_model::{Level, ProjectId, RoofEdgeKind};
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

const RECT: &[[f64; 2]] = &[[0.0, 0.0], [12e3, 0.0], [12e3, 8e3], [0.0, 8e3]];
const SQUARE: &[[f64; 2]] = &[[0.0, 0.0], [1e4, 0.0], [1e4, 1e4], [0.0, 1e4]];
const EL: &[[f64; 2]] = &[
    [0.0, 0.0],
    [14e3, 0.0],
    [14e3, 6e3],
    [6e3, 6e3],
    [6e3, 12e3],
    [0.0, 12e3],
];

impl T {
    fn new(points: &[[f64; 2]], roof: Value) -> Self {
        let mut t = Self {
            reg: registry(),
            ws: Workspace::new(Arc::new(TestEnv(AtomicU64::new(1)))),
            doc: String::new(),
            roof: Value::Null,
        };
        let new = json!({"name": "Maison", "country": "FR"});
        let out = t.reg.execute("project.new", new, &mut t.ws).unwrap().output;
        t.doc = out["doc"].as_str().unwrap().to_owned();
        let l0 = t.level().id;
        t.run("wall.create", json!({"level_id": l0, "points": points, "closed": true, "thickness": 200, "height": 2500}));
        let mut v = json!({"level_id": l0, "shape": "gable", "pitch_deg": 45, "eave_overhang": 400, "thickness": 250, "verge_overhang": 0});
        for (k, x) in roof.as_object().unwrap() {
            v[k] = x.clone();
        }
        t.roof = t.run("roof.generate", v)["roof_id"].clone();
        t
    }
    fn run(&mut self, name: &str, mut input: Value) -> Value {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute(name, input, &mut self.ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output
    }
    fn level(&self) -> &Level {
        &self.ws.docs[&self.doc].project.levels[0]
    }
    fn geometry(&self) -> RoofGeometry {
        level_roofs(&self.ws.docs[&self.doc].project, self.level()).remove(0)
    }
    fn walls(&self) -> Vec<ProjectId> {
        self.level().walls.iter().map(|w| w.id).collect()
    }
    /// Une lucarne et une fenêtre de toit sur chaque pan ; rend leur nombre.
    fn furnish(&mut self) -> usize {
        let g = self.geometry();
        for pan in &g.pans {
            let e = &g.outline[pan.edge];
            let (d, n) = e.frame();
            let l = (e.b[0] - e.a[0]).hypot(e.b[1] - e.a[1]);
            let at = |s: f64, h: f64| [0, 1].map(|k| e.a[k] + d[k] * s + n[k] * h);
            self.run("dormer.create", json!({"roof_id": self.roof, "plane_id": pan.edge, "kind": "shed", "position": at(l * 0.45, 1000.0), "width_mm": 900, "height_mm": 600, "slope_deg": 10}));
            self.run("roof_window.place", json!({"roof_id": self.roof, "plane_id": pan.edge, "position": at(l * 0.62, 900.0), "width_mm": 600, "height_mm": 700}));
        }
        g.pans.len()
    }
}

/// Mouvements d'essai : commande, paramètres, isométrie attendue.
fn motions() -> Vec<(&'static str, Value, Transform)> {
    let c = [3000.0, 1000.0];
    let mut out = vec![(
        "edit.move",
        json!({"vector": [4321, -2500]}),
        Transform::translation([4321.0, -2500.0]),
    )];
    for a in [90.0, 180.0, 270.0, 17.3, 45.0, 100.0, -30.0] {
        out.push((
            "edit.rotate",
            json!({"center": c, "angle_deg": a}),
            Transform::rotation(c, a),
        ));
    }
    for (a, b) in [([0.0, 0.0], [0.0, 1000.0]), ([0.0, 0.0], [1000.0, 700.0])] {
        out.push((
            "edit.mirror",
            json!({"axis": [a, b]}),
            Transform::mirror(a, b).unwrap(),
        ));
    }
    out
}

/// Points extrêmes : même dessin, à l'isométrie près.
fn same(a: impl Iterator<Item = [f64; 2]>, b: impl Iterator<Item = [f64; 2]>, t: &Transform) {
    let b: Vec<[f64; 2]> = b.collect();
    let mut n = 0;
    for q in a {
        n += 1;
        let q = t.point(q);
        let gap = b
            .iter()
            .map(|x| (x[0] - q[0]).hypot(x[1] - q[1]))
            .fold(f64::INFINITY, f64::min);
        assert!(gap < 0.5, "{q:?} : {gap} mm");
    }
    assert_eq!(n, b.len());
}

/// La toiture suit la maison dans chaque mouvement, puis une annulation remet tout, et refaire
/// redonne le même état.
fn follows(mut t: T) {
    let count = t.furnish();
    let before = t.level().clone();
    let g0 = t.geometry();
    assert_eq!((g0.dormers.len(), g0.windows.len()), (count, count));
    for (name, input, motion) in motions() {
        let label = format!("{name} {input}");
        let mut input = input;
        input["ids"] = json!(t.walls());
        t.run(name, input);
        let g = t.geometry();
        assert_eq!(
            (g.dormers.len(), g.windows.len()),
            (count, count),
            "{label}"
        );
        for (a, b) in g0.dormers.iter().zip(&g.dormers) {
            assert_eq!(a.id, b.id);
            same(
                a.footprint.iter().copied(),
                b.footprint.iter().copied(),
                &motion,
            );
        }
        for (a, b) in g0.windows.iter().zip(&g.windows) {
            assert_eq!(a.id, b.id);
            same(
                a.footprint.iter().copied(),
                b.footprint.iter().copied(),
                &motion,
            );
        }
        let ends = |g: &RoofGeometry| {
            let pts = g.lines.iter().flat_map(|l| [l.a, l.b]);
            pts.map(|p| [p[0], p[1]]).collect::<Vec<_>>()
        };
        same(ends(&g0).into_iter(), ends(&g).into_iter(), &motion);
        let after = t.level().clone();
        t.run("history.undo", json!({}));
        assert_eq!(t.level(), &before, "{label}");
        t.run("history.redo", json!({}));
        assert_eq!(t.level(), &after, "{label}");
        t.run("history.undo", json!({}));
    }
}

#[test]
fn deux_pans() {
    follows(T::new(RECT, json!({})));
}

#[test]
fn deux_pans_faitage_impose() {
    follows(T::new(RECT, json!({"ridge_direction_deg": 90})));
}

/// Maison carrée : le faîtage automatique ne change pas de sens.
#[test]
fn maison_carree() {
    follows(T::new(SQUARE, json!({})));
}

#[test]
fn quatre_pans() {
    follows(T::new(RECT, json!({"shape": "hip"})));
}

/// Plan en L réglé par côté : chaque côté garde son type, sa pente et son débord.
#[test]
fn plan_en_l_regle_par_cote() {
    let mut t = T::new(EL, json!({}));
    let roof = t.roof.clone();
    t.run(
        "roof.plane.update",
        json!({"roof_id": roof, "plane_id": 0, "slope_deg": 38, "eave_overhang_mm": 650}),
    );
    let gables = |t: &T| {
        let edges = &t.level().roofs[0].edges;
        edges
            .iter()
            .filter(|e| e.kind == RoofEdgeKind::Gable)
            .count()
    };
    assert_eq!(gables(&t), 3);
    follows(t);
}

/// Plan en L sans réglage par côté : la toiture couvre son rectangle englobant.
#[test]
fn plan_en_l_simplifie() {
    follows(T::new(EL, json!({})));
}

/// Lucarne pendante et sa baie dans la maison tournée ou retournée : toujours au milieu de la baie,
/// sur la face extérieure, et le mur monte jusqu'à elle.
#[test]
fn lucarne_pendante_et_sa_baie() {
    for (name, input, motion) in motions() {
        let mut t = T::new(SQUARE, json!({"ridge_direction_deg": 0}));
        let roof = t.roof.clone();
        t.run("dormer.create", json!({"roof_id": roof, "plane_id": 0, "kind": "gable", "position": [4000, 300], "width_mm": 1200, "height_mm": 900, "placement": "hanging", "bay": {"kind": "window", "width_mm": 900, "height_mm": 2900, "sill_mm": 300}}));
        let label = format!("{name} {input}");
        let mut input = input;
        input["ids"] = json!(t.walls());
        t.run(name, input);
        let d = &t.level().roofs[0].dormers[0];
        let q = motion.point([4000.0, -100.0]);
        let gap = (d.position[0] - q[0]).hypot(d.position[1] - q[1]);
        assert!(gap < 0.03, "{label} : {gap} mm");
        let g = t.geometry();
        assert_eq!((g.dormers.len(), g.rises.len()), (1, 1), "{label}");
    }
}

/// Un muret détaché qui reste en place n'empêche pas la toiture par pans de suivre la maison.
#[test]
fn muret_laisse_en_place() {
    let mut t = T::new(EL, json!({}));
    let roof = t.roof.clone();
    t.run(
        "roof.plane.update",
        json!({"roof_id": roof, "plane_id": 0, "slope_deg": 40}),
    );
    let house = t.walls();
    let l0 = t.level().id;
    t.run(
        "wall.create",
        json!({"level_id": l0, "points": [[-40000, -30000], [-36000, -30000]], "thickness": 200, "height": 1200}),
    );
    let count = t.furnish();
    t.run(
        "edit.rotate",
        json!({"ids": house, "center": [0, 0], "angle_deg": 90}),
    );
    let g = t.geometry();
    assert_eq!((g.dormers.len(), g.windows.len()), (count, count));
}

/// Lucarne pendante : la position enregistrée reste sur la face extérieure de la façade retournée
/// seule, autour de son milieu ou d'un autre point, ou inversée et décalée (#707).
#[test]
fn facade_retournee_seule() {
    let house = || {
        let mut t = T::new(SQUARE, json!({"ridge_direction_deg": 0}));
        let roof = t.roof.clone();
        t.run("dormer.create", json!({"roof_id": roof, "plane_id": 0, "kind": "gable", "position": [5000, 300], "width_mm": 1200, "height_mm": 900, "placement": "hanging", "bay": {"kind": "window", "width_mm": 900, "height_mm": 2900, "sill_mm": 300}}));
        assert_eq!(t.level().roofs[0].dormers[0].position, [5000.0, -100.0]);
        t
    };
    for center in [[5000.0, 0.0], [5200.0, 0.0], [4900.0, 60.0]] {
        let mut t = house();
        let wall = t.walls()[0];
        t.run(
            "edit.rotate",
            json!({"ids": [wall], "center": center, "angle_deg": 180}),
        );
        let y = t.level().walls[0].start[1];
        let d = t.level().roofs[0].dormers[0].position;
        assert_eq!(d, [2.0 * center[0] - 5000.0, y - 100.0], "{center:?}");
    }
    let mut t = house();
    let wall = t.walls()[0];
    t.run(
        "wall.update",
        json!({"wall_id": wall, "start": [10000, -200], "end": [0, -200]}),
    );
    assert_eq!(t.level().roofs[0].dormers[0].position[1], -300.0);
}

/// Mur intérieur porteur, cloison ou muret détaché oublié dans la sélection : la maison emporte
/// quand même ses lucarnes et ses fenêtres, avec ou sans réglage par côté.
#[test]
fn mur_oublie_dans_la_selection() {
    let inner = json!({"points": [[7000, 0], [7000, 8000]], "thickness": 200, "height": 2500});
    let garden = json!({"points": [[2000, 9000], [9000, 9000]], "thickness": 200, "height": 1200});
    for by_sides in [false, true] {
        for left in [&inner, &garden] {
            let mut t = T::new(RECT, json!({}));
            let house = t.walls();
            let mut wall = left.clone();
            wall["level_id"] = json!(t.level().id);
            t.run("wall.create", wall);
            if by_sides {
                let roof = t.roof.clone();
                t.run(
                    "roof.plane.update",
                    json!({"roof_id": roof, "plane_id": 0, "slope_deg": 40}),
                );
            }
            let count = t.furnish();
            let d0 = t.level().roofs[0].dormers.clone();
            for (name, input, motion) in [
                (
                    "edit.rotate",
                    json!({"center": [6000, 4000], "angle_deg": 90}),
                    Transform::rotation([6000.0, 4000.0], 90.0),
                ),
                (
                    "edit.move",
                    json!({"vector": [300, -80]}),
                    Transform::translation([300.0, -80.0]),
                ),
            ] {
                let label = format!("{name} {by_sides} {left}");
                let mut input = input;
                input["ids"] = json!(house);
                t.run(name, input);
                let (g, d) = (t.geometry(), &t.level().roofs[0].dormers);
                for (a, b) in d0.iter().zip(d) {
                    let q = motion.point(a.position);
                    let gap = (q[0] - b.position[0]).hypot(q[1] - b.position[1]);
                    assert!(gap < 0.1, "{label} : {gap} mm");
                }
                assert_eq!(
                    (g.dormers.len(), g.windows.len()),
                    (count, count),
                    "{label}"
                );
                t.run("history.undo", json!({}));
            }
        }
    }
}

/// Deux pignons égaux seuls : une baie dit s'ils ont été retournés ; sans elle, un déplacement est
/// suivi, et une symétrie qui pourrait être un demi-tour ne déplace rien au hasard.
#[test]
fn deux_pignons_seuls() {
    let build = |bay: bool| {
        let mut t = T::new(RECT, json!({"ridge_direction_deg": 0}));
        let walls = t.walls();
        for w in [walls[0], walls[2]] {
            t.run("wall.delete", json!({"wall_id": w}));
        }
        if bay {
            t.run("window.place", json!({"wall_id": walls[1], "kind": "single", "offset": 1000, "width": 900, "height": 1200, "sill": 900}));
        }
        let count = t.furnish();
        assert_eq!(count, 2);
        t
    };
    let mirror = Transform::mirror([20e3, 0.0], [20e3, 1e3]).unwrap();
    for (bay, name, input, motion) in [
        (
            false,
            "edit.move",
            json!({"vector": [700, 300]}),
            Some(Transform::translation([700.0, 300.0])),
        ),
        (
            true,
            "edit.mirror",
            json!({"axis": [[20000, 0], [20000, 1000]]}),
            Some(mirror),
        ),
        (
            true,
            "edit.rotate",
            json!({"center": [6000, 9000], "angle_deg": 180}),
            Some(Transform::rotation([6000.0, 9000.0], 180.0)),
        ),
        (
            false,
            "edit.mirror",
            json!({"axis": [[20000, 0], [20000, 1000]]}),
            None,
        ),
    ] {
        let mut t = build(bay);
        let before = t.level().roofs.clone();
        let label = format!("{name} {bay}");
        let mut input = input;
        input["ids"] = json!(t.walls());
        t.run(name, input);
        let Some(motion) = motion else {
            assert_eq!(t.level().roofs, before, "{label}");
            continue;
        };
        for (a, b) in before[0].dormers.iter().zip(&t.level().roofs[0].dormers) {
            let q = motion.point(a.position);
            let gap = (q[0] - b.position[0]).hypot(q[1] - b.position[1]);
            assert!(gap < 0.1, "{label} : {gap} mm");
        }
        assert_eq!(t.geometry().dormers.len(), 2, "{label}");
    }
}

/// Le faîtage fixé par une rotation est un angle propre, dans `[0, 180)`.
#[test]
fn faitage_propre() {
    for (from, turn, to) in [
        (90, 90.0, 0.0),
        (0, 180.0, 0.0),
        (90, -90.0, 0.0),
        (30, 17.3, 47.3),
        (120, 100.0, 40.0),
    ] {
        let mut t = T::new(RECT, json!({"ridge_direction_deg": from}));
        let ids = t.walls();
        t.run(
            "edit.rotate",
            json!({"ids": ids, "center": [3000, 1000], "angle_deg": turn}),
        );
        let d = t.level().roofs[0].ridge_direction_deg.unwrap();
        assert_eq!(d, to);
        assert!(d.is_sign_positive());
    }
}
