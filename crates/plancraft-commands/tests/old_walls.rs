//! S03.7 : existant ancien (murs d'épaisseur variable, angles quelconques, faux aplombs).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{registry, CommandError, Env, Registry, Workspace};
use plancraft_geom::rooms::region_area;
use plancraft_geom::Point;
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
}

impl T {
    fn new() -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg
            .execute("project.new", json!({"name": "Ancien"}), &mut ws)
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let level = ws.docs[&doc].project.levels[0].id.to_string();
        Self {
            reg,
            ws,
            doc,
            level,
        }
    }

    fn run(&mut self, name: &str, mut input: Value) -> Result<Value, CommandError> {
        input["doc"] = self.doc.clone().into();
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }

    fn ok(&mut self, name: &str, input: Value) -> Value {
        self.run(name, input)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
    }

    fn walls(&mut self, points: Value, closed: bool, thickness: f64) -> Vec<String> {
        let level = self.level.clone();
        self.ok(
            "wall.create",
            json!({"level_id": level, "points": points, "closed": closed,
                   "thickness": thickness, "height": 2500, "alignment": "left"}),
        )["wall_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect()
    }

    fn listed(&mut self, id: &str) -> Value {
        let out = self.ok("wall.list", json!({}));
        out["walls"]
            .as_array()
            .unwrap()
            .iter()
            .find(|w| w["wall_id"] == id)
            .unwrap()
            .clone()
    }
}

fn ring(v: &Value) -> Vec<Point> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
        .collect()
}

/// Épaisseur d'un contour de mur horizontal (axe x) à l'abscisse `x`.
fn width_at(poly: &[Point], x: f64) -> f64 {
    let mut ys = Vec::new();
    for k in 0..poly.len() {
        let (a, b) = (poly[k], poly[(k + 1) % poly.len()]);
        if (a[0] - x) * (b[0] - x) <= 0.0 && (a[0] - b[0]).abs() > 1e-9 {
            let t = (x - a[0]) / (b[0] - a[0]);
            ys.push(a[1] + t * (b[1] - a[1]));
        }
    }
    let lo = ys.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = ys.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    hi - lo
}

fn shoelace(p: &[Point]) -> f64 {
    let n = p.len();
    (0..n)
        .map(|k| p[k][0] * p[(k + 1) % n][1] - p[(k + 1) % n][0] * p[k][1])
        .sum::<f64>()
        .abs()
        / 2.0
}

/// Quadrilatère à angles 87°, 93°, 88°, 92° (sens trigonométrique) : sommets par cotes.
fn quad() -> Vec<Point> {
    let deg = |d: f64| d.to_radians();
    let a = [0.0, 0.0];
    let b = [4000.0, 0.0];
    // En B, angle intérieur 93° : direction de BC à 180 - 93 = 87° de l'axe x.
    let c = [
        b[0] + 3000.0 * deg(87.0).cos(),
        b[1] + 3000.0 * deg(87.0).sin(),
    ];
    // En A, angle intérieur 87° : direction de AD à 87°.
    let ad = [deg(87.0).cos(), deg(87.0).sin()];
    // D sur la droite issue de A telle que l'angle en D soit 92° : on coupe la droite AD par
    // la droite issue de C de direction 87 + 180 - 88 = 179° (angle en C de 88°).
    let cd = [deg(179.0).cos(), deg(179.0).sin()];
    let cross = |u: Point, v: Point| u[0] * v[1] - u[1] * v[0];
    let t = cross([c[0] - a[0], c[1] - a[1]], cd) / cross(ad, cd);
    let d = [a[0] + ad[0] * t, a[1] + ad[1] * t];
    vec![a, b, c, d]
}

#[test]
fn req01_epaisseur_variable_interpolee() {
    let mut t = T::new();
    let level = t.level.clone();
    let w = t.ok(
        "wall.create",
        json!({"level_id": level, "points": [[0, 0], [5000, 0]], "thickness": 500,
               "height": 2500}),
    )["wall_ids"][0]
        .as_str()
        .unwrap()
        .to_owned();
    t.ok("wall.update", json!({"wall_id": w, "thickness_end": 400}));
    let l = t.listed(&w);
    assert_eq!(l["thickness"], 500.0);
    assert_eq!(l["thickness_end"], 400.0);
    let outline = ring(&l["outline"][0]);
    assert!(
        (width_at(&outline, 2500.0) - 450.0).abs() < 1e-6,
        "{outline:?}"
    );
    assert!((width_at(&outline, 1.0) - 499.98).abs() < 1e-6);
    let p = &t.ws.docs[&t.doc].project;
    let wall = &p.levels[0].walls[0];
    assert!((wall.thickness_at(&p.wall_types, 2500.0) - 450.0).abs() < 1e-9);
}

#[test]
fn req02_req03_req05_angles_quelconques_et_piece() {
    let mut t = T::new();
    let q = quad();
    let pts: Vec<Value> = q.iter().map(|p| json!(p)).collect();
    let ids = t.walls(json!(pts), true, 450.0);
    // Épaisseurs variables sur deux murs.
    t.ok(
        "wall.update",
        json!({"wall_id": ids[0], "thickness_end": 600}),
    );
    t.ok(
        "wall.update",
        json!({"wall_id": ids[2], "thickness_end": 300}),
    );
    // Raccords sans recouvrement ni trou : aire de l'union = somme des aires.
    let out = t.ok("wall.list", json!({}));
    let mut sum = 0.0;
    let mut all: Vec<Vec<Point>> = Vec::new();
    for w in out["walls"].as_array().unwrap() {
        for poly in w["outline"].as_array().unwrap() {
            let r = ring(poly);
            sum += shoelace(&r);
            all.push(r);
        }
    }
    let union =
        plancraft_geom::slabs::union(&all.iter().map(|r| vec![r.clone()]).collect::<Vec<_>>());
    let outer: f64 = union
        .iter()
        .map(|r| plancraft_geom::signed_area(r))
        .sum::<f64>()
        .abs();
    assert!(
        (sum - outer).abs() < 1.0,
        "recouvrement : {sum} contre {outer}"
    );
    // Pièce détectée, au nu intérieur (le tracé, murs à gauche du sens trigonométrique).
    let room = &t.ws.docs[&t.doc].project.levels[0].rooms;
    assert_eq!(room.len(), 1, "pièce détectée");
    let area = region_area(&room[0].polygon);
    assert!(
        (area - shoelace(&q)).abs() < 100.0,
        "{area} contre {}",
        shoelace(&q)
    );
    // Angles conservés (REQ-07) : pas d'orthogonalisation.
    let w0 = t.listed(&ids[1]);
    let s = ring(&json!([w0["start"], w0["end"]]));
    let ang = (s[1][1] - s[0][1]).atan2(s[1][0] - s[0][0]).to_degrees();
    assert!((ang - 87.0).abs() < 1e-9, "{ang}");
}

#[test]
fn req07_saisie_par_cotes_a_88_degres() {
    let mut t = T::new();
    let a = 88f64.to_radians();
    let end = [4000.0 * a.cos(), 4000.0 * a.sin()];
    let w = t.walls(json!([[0, 0], end]), false, 200.0);
    let l = t.listed(&w[0]);
    assert!((l["length"].as_f64().unwrap() - 4000.0).abs() < 1e-9);
    let e = ring(&json!([l["end"]]))[0];
    assert!((e[1].atan2(e[0]).to_degrees() - 88.0).abs() < 1e-9);
}

#[test]
fn req04_req06_faux_aplomb_et_surface_de_face() {
    let mut t = T::new();
    let w = t.walls(json!([[0, 0], [4000, 0]]), false, 500.0);
    t.ok(
        "wall.update",
        json!({"wall_id": w[0], "batter": {"left": 30}}),
    );
    let l = t.listed(&w[0]);
    assert_eq!(l["batter"], json!([30.0, 0.0]));
    // Surface de face réelle : 4 m × hypot(2,5 m ; 30 mm).
    t.ok(
        "material.apply",
        json!({"material_id": "paint_white", "target": {"kind": "object", "id": w[0]}}),
    );
    let out = t.ok("takeoff.compute", json!({}));
    let left: f64 = out["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["category"] == "finish" && l["line_id"].as_str().unwrap().ends_with(":left"))
        .map(|l| l["quantity"].as_f64().unwrap())
        .sum();
    let expected = 4.0 * 2.5f64.hypot(0.03);
    assert!((left - expected).abs() < 0.01, "{left} contre {expected}");

    // Coupe perpendiculaire au mur : contour incliné (un côté non vertical).
    let level = t.level.clone();
    let view = t.ok(
        "section.create",
        json!({"level_id": level, "line": [[2000, -1000], [2000, 1000]], "look": "left"}),
    )["view_id"]
        .clone();
    let d = t.ok("section.drawing", json!({"view_id": view}))["drawing"].clone();
    let cuts: Vec<&Value> = d["cuts"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["object_id"] == w[0].as_str())
        .collect();
    assert!(!cuts.is_empty(), "{d}");
    let poly = ring(&cuts[0]["polygon"]);
    let slanted = (0..poly.len()).any(|k| {
        let (a, b) = (poly[k], poly[(k + 1) % poly.len()]);
        (a[0] - b[0]).abs() > 1.0 && (a[1] - b[1]).abs() > 1.0
    });
    assert!(slanted, "{poly:?}");
    let us: Vec<f64> = poly.iter().map(|p| p[0]).collect();
    let span = us.iter().copied().fold(f64::NEG_INFINITY, f64::max)
        - us.iter().copied().fold(f64::INFINITY, f64::min);
    assert!((span - 500.0).abs() < 1e-6, "pied de 500 mm : {span}");
}

#[test]
fn req08_epaisseur_nulle_refusee_et_annulation() {
    let mut t = T::new();
    let w = t.walls(json!([[0, 0], [4000, 0]]), false, 300.0);
    for input in [
        json!({"wall_id": w[0], "thickness_end": 0}),
        json!({"wall_id": w[0], "thickness_end": -50}),
        json!({"wall_id": w[0], "batter": {"left": 200, "right": 100}}),
    ] {
        let e = t.run("wall.update", input.clone()).unwrap_err();
        assert_eq!(e.code, "invalid_thickness", "{input}");
    }
    assert!(t.ws.docs[&t.doc].project.levels[0].walls[0].shape.is_none());
    t.ok(
        "wall.update",
        json!({"wall_id": w[0], "thickness_end": 450, "batter": {"right": 20}}),
    );
    assert!(t.ws.docs[&t.doc].project.levels[0].walls[0].shape.is_some());
    t.ok("history.undo", json!({}));
    assert!(t.ws.docs[&t.doc].project.levels[0].walls[0].shape.is_none());
    // Retour à un mur droit par la forme vide.
    t.ok(
        "wall.update",
        json!({"wall_id": w[0], "thickness_end": 450}),
    );
    t.ok("wall.update", json!({"wall_id": w[0], "shape": {}}));
    assert!(t.ws.docs[&t.doc].project.levels[0].walls[0].shape.is_none());
}
