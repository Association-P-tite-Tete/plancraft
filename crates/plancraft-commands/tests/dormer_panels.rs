//! Épaisseur des parois d'une lucarne (ticket #761) : réglages, coupes et métrés.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{registry, CommandError, Env, Registry, Workspace};
use plancraft_geom::roof::{level_roofs, DormerGeometry, DormerPanel, DormerSolid, RoofGeometry};
use plancraft_model::{Level, Project};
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
    fn empty() -> Self {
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
        Self {
            reg,
            ws,
            doc,
            roof: Value::Null,
        }
    }

    /// Maison 10 × 10 m (faces extérieures), deux pans à 45°, débord de 400 mm,
    /// murs de 2,50 m.
    fn new() -> Self {
        let mut t = Self::empty();
        let l0 = t.level().id;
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
    fn create(&mut self, extra: Value) -> Result<Value, CommandError> {
        let mut v = json!({"roof_id": self.roof, "plane_id": 0, "kind": "gable", "position": [5000, 800], "width_mm": 1200, "height_mm": 1000});
        for (k, x) in extra.as_object().unwrap() {
            v[k] = x.clone();
        }
        self.exec("dormer.create", v)
    }
    fn update(&mut self, id: &Value, extra: Value) -> Result<Value, CommandError> {
        let mut v = extra;
        v["dormer_id"] = id.clone();
        self.exec("dormer.update", v)
    }
    fn stored(&self) -> [Option<f64>; 3] {
        let d = &self.level().roofs[0].dormers[0];
        [d.cheek_thickness, d.front_thickness, d.roof_thickness]
    }
    /// Quantité des parois de lucarne par `(sorte, unité)`.
    fn panel(&mut self, kind: &str, unit: &str) -> Option<f64> {
        let v = self.run("takeoff.compute", json!({}));
        let mut lines = v["lines"].as_array().unwrap().iter();
        lines
            .find(|l| l["category"] == "dormer_panel" && l["kind"] == kind && l["unit"] == unit)
            .map(|l| l["quantity"].as_f64().unwrap())
    }
}

fn thick() -> Value {
    json!({"cheek_thickness_mm": 120, "front_thickness_mm": 150, "roof_thickness_mm": 200})
}

/// Saisies, gardées par une modification qui ne les donne pas, retirées par `null`, annulées d'un
/// coup ; rien de saisi : rien d'enregistré, et l'inspecteur ne montre aucune valeur.
#[test]
fn reglages_facultatifs() {
    let mut t = T::new();
    let id = t.create(json!({})).unwrap()["dormer_id"].clone();
    assert_eq!(t.stored(), [None; 3]);
    let saved = serde_json::to_string(&t.level().roofs[0]).unwrap();
    assert!(!saved.contains("_thickness"), "{saved}");
    let full = t.run("object.get", json!({"object_id": id}));
    assert!(
        full.to_string().contains("\"cheek_thickness_mm\":null"),
        "{full}"
    );
    let before = t.level().clone();
    t.update(&id, thick()).unwrap();
    assert_eq!(t.stored(), [Some(120.0), Some(150.0), Some(200.0)]);
    t.run("history.undo", json!({}));
    assert_eq!(t.level(), &before);
    t.run("history.redo", json!({}));
    t.update(&id, json!({"width_mm": 1400, "front_thickness_mm": null}))
        .unwrap();
    assert_eq!(t.stored(), [Some(120.0), None, Some(200.0)]);
    // Un trapèze n'a pas de joue : l'épaisseur part avec elle.
    t.update(&id, json!({"kind": "trapezoid"})).unwrap();
    assert_eq!(t.stored(), [None, None, Some(200.0)]);
}

/// Une épaisseur sans paroi, nulle ou qui remplirait la lucarne est refusée, sans rien changer.
#[test]
fn reglages_refuses() {
    let mut t = T::new();
    for (extra, path) in [
        (json!({"cheek_thickness_mm": 0}), "/cheek_thickness_mm"),
        (json!({"cheek_thickness_mm": 600}), "/cheek_thickness_mm"),
        (json!({"front_thickness_mm": 1001}), "/front_thickness_mm"),
        (json!({"roof_thickness_mm": 1000}), "/roof_thickness_mm"),
        (
            json!({"kind": "trapezoid", "cheek_thickness_mm": 100}),
            "/cheek_thickness_mm",
        ),
        (
            json!({"kind": "vent", "front_thickness_mm": 100}),
            "/front_thickness_mm",
        ),
        (
            json!({"placement": "recessed", "floor_mm": 500, "roof_thickness_mm": 100}),
            "/roof_thickness_mm",
        ),
    ] {
        let e = t.create(extra.clone()).unwrap_err();
        assert_eq!(e.code, "invalid_input", "{extra}");
        assert_eq!(e.path, path, "{extra}");
    }
    assert!(t.level().roofs[0].dormers.is_empty());
}

/// Rampante de 1,2 × 1 m sur un pan à 45°, joues de 120 : deux triangles sous le toit et la bande
/// dans l'épaisseur du pan, sans la façade ni le petit toit quand ils ne sont pas saisis.
#[test]
fn parois_dans_les_metres() {
    let mut t = T::new();
    let id = t.create(json!({"kind": "shed"})).unwrap()["dormer_id"].clone();
    for kind in ["cheek", "front", "roof"] {
        assert_eq!(t.panel(kind, "m2"), None);
    }
    let covering = |t: &mut T| {
        let v = t.run("takeoff.compute", json!({"categories": ["roofing"]}));
        v["lines"].clone()
    };
    let before = covering(&mut t);
    t.update(&id, json!({"cheek_thickness_mm": 120})).unwrap();
    let depth = 1.0 / (1.0 - 15f64.to_radians().tan());
    let area = 2.0 * (depth / 2.0 + depth * 0.25 * 2f64.sqrt());
    assert!((t.panel("cheek", "m2").unwrap() - area).abs() < 0.006);
    assert!((t.panel("cheek", "m3").unwrap() - area * 0.12).abs() < 0.0006);
    assert_eq!(
        (t.panel("front", "m2"), t.panel("roof", "m2")),
        (None, None)
    );
    // La couverture ne change pas.
    assert_eq!(covering(&mut t), before);
    // Façade de 1,2 × 1 m et bande du pan, moins la baie de 0,84 × 0,75 m.
    let thin = 0.001;
    t.update(
        &id,
        json!({"cheek_thickness_mm": null, "front_thickness_mm": 1}),
    )
    .unwrap();
    let front = 1.2 * (1.0 + 0.25 * 2f64.sqrt()) - 0.84 * 0.75;
    assert!((t.panel("front", "m2").unwrap() - front).abs() < 0.006 + thin);
}

fn ring_area(r: &[[f64; 2]]) -> f64 {
    plancraft_geom::signed_area(r).abs()
}

/// Coupe en long par l'axe : le petit toit est plein sur toute son épaisseur ; sans réglage, seuls
/// des traits.
#[test]
fn parois_pleines_en_coupe() {
    let cut = |extra: Value| {
        let mut t = T::new();
        t.create(extra).unwrap();
        let solids: Vec<DormerSolid> = t.geometry().dormers[0].solids.clone();
        let area = |k: DormerPanel| {
            let s = solids.iter().filter(|s| s.panel == k);
            s.filter_map(|s| s.slice([5000.0, -500.0], [5000.0, 5000.0]))
                .map(|r| ring_area(&r))
                .sum::<f64>()
        };
        [DormerPanel::Roof, DormerPanel::Front, DormerPanel::Cheek].map(area)
    };
    assert_eq!(cut(json!({"kind": "shed"})), [0.0; 3]);
    let [roof, front, cheek] = cut(
        json!({"kind": "shed", "roof_thickness_mm": 200, "front_thickness_mm": 100, "cheek_thickness_mm": 120}),
    );
    assert_eq!(cheek, 0.0, "la coupe passe entre les joues");
    // Rampant de 1 m / (cos 15° − sin 15°) sur 200 mm, biseauté en bas et arrêté au pan percé.
    let (sin, cos) = 15f64.to_radians().sin_cos();
    let run = 1000.0 / (cos - sin);
    assert!((roof - run * 200.0).abs() < 25e3, "{roof}");
    // Façade pleine au-dessus et au-dessous de la baie : 1 m et le pan, moins 0,75 m et le toit.
    let vt = 250.0 * 2f64.sqrt();
    let lintel = 200.0 / cos;
    assert!(
        front < (1000.0 + vt - lintel - 600.0) * 100.0 && front > 0.0,
        "{front}"
    );
}

/// Pendante : le mur prolongé tient déjà la place de la façade, et rien ne le recouvre ; il s'arrête
/// sous le petit toit.
#[test]
fn pendante_sans_recouvrement() {
    for kind in [
        "gable",
        "hip",
        "half_hip",
        "shed",
        "reverse",
        "pediment",
        "trapezoid",
        "arched",
        "oculus",
    ] {
        let mut t = T::new();
        let mut extra = thick();
        if kind == "trapezoid" {
            extra["cheek_thickness_mm"] = Value::Null;
        }
        extra["kind"] = json!(kind);
        extra["placement"] = json!("hanging");
        extra["position"] = json!([5000, 300]);
        extra["bay"] =
            json!({"kind": "window", "width_mm": 700, "height_mm": 2400, "sill_mm": 300});
        if kind == "oculus" {
            extra["bay"] = Value::Null;
        }
        t.create(extra).unwrap_or_else(|e| panic!("{kind} {e:?}"));
        let g = t.geometry();
        let (d, r) = (&g.dormers[0], &g.rises[0]);
        assert!(!d.solids.is_empty() && !r.pieces.is_empty(), "{kind}");
        let mut both = 0;
        for i in 0..30 {
            for (j, k) in (0..16).flat_map(|j| (0..36).map(move |k| (j, k))) {
                let q = [
                    4300.0 + 1400.0 * (f64::from(i) + 0.41) / 30.0,
                    600.0 * (f64::from(j) + 0.41) / 16.0,
                    2500.0 + 2500.0 * (f64::from(k) + 0.41) / 36.0,
                ];
                let inside = |faces: &[Vec<[f64; 3]>]| {
                    faces.iter().all(|f| {
                        let n = normal(f);
                        (0..3).map(|k| n[k] * (q[k] - f[0][k])).sum::<f64>() < 0.0
                    })
                };
                let walls = r.pieces.iter().filter(|x| inside(&x.faces())).count();
                let panels = d.solids.iter().filter(|s| inside(&s.faces)).count();
                assert!(walls + panels < 2, "{kind} {q:?} {walls} {panels}");
                both += usize::from(panels == 1);
            }
        }
        assert!(both > 20, "{kind}");
        // Dans l'épaisseur du mur, à côté de la baie : aucun vide entre son dessus et le petit toit.
        for (x, y) in (0..8).flat_map(|i| (0..5).map(move |j| (i, j))) {
            let side = if x < 4 { -1.0 } else { 1.0 };
            let x = 5000.0 + side * (365.0 + 28.0 * f64::from(x % 4));
            let y = 4.0 + 192.0 * f64::from(y) / 4.0;
            let full = |z: f64| {
                let q = [x, y, z];
                let inside = |faces: &[Vec<[f64; 3]>]| {
                    faces.iter().all(|f| {
                        let n = normal(f);
                        (0..3).map(|k| n[k] * (q[k] - f[0][k])).sum::<f64>() < 0.0
                    })
                };
                r.pieces.iter().any(|x| inside(&x.faces()))
                    || d.solids.iter().any(|s| inside(&s.faces))
            };
            let zs: Vec<f64> = (0..1000).map(|k| 2501.0 + 3.0 * f64::from(k)).collect();
            let last = zs.iter().rposition(|z| full(*z)).unwrap();
            let gap = zs[..last].iter().filter(|z| !full(**z)).count();
            assert!(gap < 3, "{kind} {x} {y} : vide de {} mm", 3 * gap);
        }
    }
}

/// Deux pendantes voisines, dans le même mur : chacune a les parois qu'elle a seule.
#[test]
fn lucarnes_voisines() {
    let volumes = |xs: &[f64]| {
        let mut t = T::new();
        for x in xs {
            let mut extra = thick();
            extra["kind"] = json!("shed");
            extra["placement"] = json!("hanging");
            extra["position"] = json!([x, 300]);
            t.create(extra).unwrap();
        }
        let g = t.geometry();
        let of = |d: &DormerGeometry| d.solids.iter().map(DormerSolid::volume).sum::<f64>();
        g.dormers.iter().map(of).collect::<Vec<_>>()
    };
    let both = volumes(&[4000.0, 5250.0]);
    let alone = [volumes(&[4000.0]), volumes(&[5250.0])].concat();
    for (a, b) in both.iter().zip(&alone) {
        assert!((a - b).abs() < 1e3, "{both:?} {alone:?}");
    }
    assert_eq!(both.len(), 2);
}

/// Le mur d'une pendante tient la place de la façade : aucun reste de façade dans les métrés.
#[test]
fn pendante_sans_reste_de_facade() {
    for kind in ["shed", "reverse", "hip", "gable"] {
        let mut t = T::new();
        let mut extra = thick();
        extra["kind"] = json!(kind);
        extra["placement"] = json!("hanging");
        extra["position"] = json!([5000, 300]);
        t.create(extra).unwrap();
        assert_eq!(
            (t.panel("front", "m2"), t.panel("front", "m3")),
            (None, None),
            "{kind} {:?}",
            t.geometry().dormers[0]
                .solids
                .iter()
                .filter(|s| s.panel == DormerPanel::Front)
                .map(|s| (s.volume(), s.faces.clone()))
                .collect::<Vec<_>>()
        );
        assert!(t.panel("roof", "m2").is_some(), "{kind}");
    }
}

/// Des parois qui ne laissent plus la place à la fenêtre sont refusées ; une baie saisie n'est jamais
/// retaillée. Une pente de toit changée ensuite est signalée.
#[test]
fn place_de_la_fenetre() {
    let mut t = T::new();
    for extra in [
        json!({"front_thickness_mm": 1000}),
        json!({"kind": "oculus", "width_mm": 900, "height_mm": 900, "cheek_thickness_mm": 350}),
        json!({"roof_thickness_mm": 700}),
    ] {
        let e = t.create(extra.clone()).unwrap_err();
        assert_eq!(e.code, "dormer_panels_too_thick", "{extra}");
    }
    let id = t
        .create(json!({"kind": "shed", "front_thickness_mm": 900}))
        .unwrap()["dormer_id"]
        .clone();
    let roof = t.roof.clone();
    let out = t.run("roof.update", json!({"roof_id": roof, "pitch_deg": 60}));
    let warnings = out["warnings"].as_array().unwrap();
    assert!(
        warnings.contains(&json!("dormer_panels_too_thick")),
        "{out}"
    );
    let e = t.update(&id, json!({"width_mm": 1300})).unwrap_err();
    assert_eq!(e.code, "dormer_panels_too_thick");
    t.update(&id, json!({"front_thickness_mm": 200})).unwrap();

    let mut t = T::new();
    let bay = json!({"kind": "window", "width_mm": 1100, "height_mm": 2400, "sill_mm": 300});
    let hung = json!({"placement": "hanging", "position": [5000, 300], "bay": bay});
    let mut tight = hung.clone();
    tight["cheek_thickness_mm"] = json!(100);
    let e = t.create(tight).unwrap_err();
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("bay_out_of_dormer", "/bay")
    );
    let id = t.create(hung).unwrap()["dormer_id"].clone();
    let before = t.level().clone();
    let e = t
        .update(&id, json!({"cheek_thickness_mm": 100}))
        .unwrap_err();
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("bay_out_of_dormer", "")
    );
    assert_eq!(t.level(), &before);
    t.update(&id, json!({"cheek_thickness_mm": 40})).unwrap();
    assert_eq!(t.level().walls, before.walls);
}

fn normal(f: &[[f64; 3]]) -> [f64; 3] {
    let mut n = [0.0; 3];
    for k in 0..f.len() {
        let (a, b) = (f[k], f[(k + 1) % f.len()]);
        n[0] += (a[1] - b[1]) * (a[2] + b[2]);
        n[1] += (a[2] - b[2]) * (a[0] + b[0]);
        n[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    n
}

/// Élargir ou glisser la baie d'une pendante derrière ses joues épaisses est refusé, comme à la
/// pose de la lucarne ; sans épaisseur saisie, toute la largeur reste permise.
#[test]
fn baie_elargie_entre_les_joues() {
    let bay = json!({"kind": "window", "width_mm": 900, "height_mm": 2400, "sill_mm": 300});
    let hung = json!({"placement": "hanging", "position": [5000, 300], "bay": bay});
    for (cheek, most) in [(None, 1200.0), (Some(20), 1160.0)] {
        let mut t = T::new();
        let mut v = hung.clone();
        v["cheek_thickness_mm"] = json!(cheek);
        let o = t.create(v).unwrap()["opening_id"].clone();
        let start = |w: f64| 5000.0 - 100.0 - w / 2.0;
        let set = |w: f64| json!({"opening_id": o, "width": w, "offset": start(w)});
        t.run("opening.update", set(most));
        let before = t.level().clone();
        let e = t.exec("opening.update", set(most + 30.0)).unwrap_err();
        let code = if cheek.is_some() {
            "bay_out_of_dormer"
        } else {
            "opening_too_high"
        };
        assert_eq!(e.code, code, "{e:?}");
        if cheek.is_some() {
            let moved = json!({"opening_id": o, "offset": start(most) + 15.0});
            let e = t.exec("opening.update", moved).unwrap_err();
            assert_eq!(e.code, "bay_out_of_dormer");
            let moved = json!({"ids": [o], "vector": [15, 0]});
            let e = t.exec("edit.move", moved).unwrap_err();
            assert_eq!(e.code, "bay_out_of_dormer");
        }
        assert_eq!(t.level(), &before);
        // Une baie qui reste sous le haut du mur n'est pas dans la lucarne.
        t.run(
            "opening.update",
            json!({"opening_id": o, "width": 2000, "offset": start(2000.0), "sill": 300, "height": 1500}),
        );
    }
}

/// Une fenêtre déjà derrière une joue épaisse, dans un ancien projet, se modifie encore tant qu'elle ne
/// passe pas plus loin derrière ; épaissir la joue devant une fenêtre dégagée est refusé.
#[test]
fn baie_deja_derriere_une_joue() {
    let mut t = T::new();
    let hung = json!({"placement": "hanging", "position": [5000, 300], "bay": null});
    let d = t.create(hung).unwrap()["dormer_id"].clone();
    let wall = t.level().walls[0].id;
    let o = t.run("window.place", json!({"wall_id": wall, "kind": "single", "offset": 4350, "width": 1100, "height": 2400, "sill": 300}))["opening_id"].clone();
    let before = t.level().clone();
    let e = t
        .update(&d, json!({"cheek_thickness_mm": 100}))
        .unwrap_err();
    assert_eq!(e.code, "bay_out_of_dormer");
    assert_eq!(t.level(), &before);
    // Comme l'enregistrait une version précédente.
    let doc = t.ws.docs.get_mut(&t.doc).unwrap();
    doc.project.levels[0].roofs[0].dormers[0].cheek_thickness = Some(100.0);
    for (what, v) in [
        ("type", json!({"kind": "double"})),
        ("hauteur", json!({"height": 2300})),
        ("place", json!({"offset": 4350})),
        ("largeur", json!({"width": 1050, "offset": 4375})),
    ] {
        let mut v = v;
        v["opening_id"] = o.clone();
        let done = t.exec("opening.update", v);
        assert!(done.is_ok(), "{what} : {done:?}");
    }
    let wider = json!({"opening_id": o, "width": 1100, "offset": 4350});
    let e = t.exec("opening.update", wider).unwrap_err();
    assert_eq!(e.code, "bay_out_of_dormer");
    let moved = json!({"ids": [o], "vector": [40, 0]});
    let e = t.exec("edit.move", moved).unwrap_err();
    assert_eq!(e.code, "bay_out_of_dormer");
}

/// Une cloison basse part de la façade dans l'axe de la lucarne : sa porte, plus haute qu'elle sous le
/// toit qu'elle suit, n'est pas derrière une joue.
#[test]
fn porte_d_une_cloison_dans_l_axe() {
    let mut t = T::new();
    let l0 = t.level().id;
    let wall = t.run("wall.create", json!({"level_id": l0, "points": [[5000, 200], [5000, 9800]], "closed": false, "thickness": 100, "height": 1500}))["wall_ids"][0].clone();
    let roof = t.roof.clone();
    t.run(
        "wall.attach_to_roof",
        json!({"wall_ids": [wall], "roof_id": roof}),
    );
    t.run(
        "door.place",
        json!({"wall_id": wall, "kind": "swing", "offset": 20, "width": 700, "height": 2040}),
    );
    let hung = json!({"placement": "hanging", "position": [5000, 300], "bay": null});
    let d = t.create(hung).unwrap()["dormer_id"].clone();
    t.update(&d, json!({"cheek_thickness_mm": 100})).unwrap();
}

/// Chien-assis : son toit descend vers l'intérieur ; la fenêtre reste sous lui aussi au nu intérieur
/// de la façade, que le petit toit soit épais ou non.
#[test]
fn chien_assis_sans_vitre_cachee() {
    for roof in [None, Some(150.0)] {
        let mut t = T::new();
        let mut v = json!({"kind": "reverse", "front_thickness_mm": 200});
        if let Some(r) = roof {
            v["roof_thickness_mm"] = json!(r);
        }
        t.create(v).unwrap();
        let g = t.geometry().dormers.remove(0);
        let highest = |k: plancraft_geom::roof::DormerPart| {
            let faces = g.faces.iter().filter(|(x, _)| *x == k);
            let z = faces.flat_map(|(_, f)| f).map(|q| q[2]);
            z.fold(f64::MIN, f64::max)
        };
        let slope = 15f64.to_radians();
        let outer = highest(plancraft_geom::roof::DormerPart::Roof);
        let under = outer - 200.0 * slope.tan() - roof.unwrap_or(0.0) / slope.cos();
        let head = highest(plancraft_geom::roof::DormerPart::Glass);
        assert!(head <= under + 1e-6, "{roof:?} : {head} {under}");
        assert!(head > under - 150.0, "{roof:?} : {head} {under}");
    }
}

/// Une vitre qui perd plus de la moitié de sa surface est signalée, sans refus.
#[test]
fn vitre_reduite_signalee() {
    let mut t = T::new();
    let id = t
        .create(json!({"kind": "oculus", "width_mm": 900, "height_mm": 900}))
        .unwrap()["dormer_id"]
        .clone();
    let roof = t.roof.clone();
    let warned = |t: &mut T, c: f64| {
        t.update(&id, json!({"cheek_thickness_mm": c})).unwrap();
        let out = t.run("roof.list", json!({}));
        let all = out.to_string();
        assert!(all.contains(roof.as_str().unwrap()), "{all}");
        all.contains("dormer_window_reduced")
    };
    assert!(!warned(&mut t, 50.0));
    assert!(warned(&mut t, 260.0));
    assert!(!warned(&mut t, 50.0));
}
