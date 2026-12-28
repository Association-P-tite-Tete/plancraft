//! Tests de la story S15.3 : métrés de toiture et de charpente (tableau « Vérification »).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{registry, CommandError, Env, Registry, Workspace};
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
    /// Maison 10 × 10 m (faces extérieures), deux pans à 45° sans débord : chaque pan fait
    /// 10 × 5 m en plan.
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
            json!({"level_id": l0, "shape": "gable", "pitch_deg": 45, "ridge_direction_deg": 0, "eave_overhang": 0, "verge_overhang": 0}),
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
    /// Totaux d'une catégorie : (sorte, unité) → quantité.
    fn totals(&mut self, category: &str, rules: Value) -> Vec<(String, String, f64)> {
        let out = self.run(
            "takeoff.compute",
            json!({"categories": [category], "rules": rules}),
        );
        out["totals"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| {
                (
                    t["kind"].as_str().unwrap_or_default().to_owned(),
                    t["unit"].as_str().unwrap().to_owned(),
                    t["quantity"].as_f64().unwrap(),
                )
            })
            .collect()
    }
}

fn get(v: &[(String, String, f64)], kind: &str, unit: &str) -> f64 {
    v.iter()
        .find(|(k, u, _)| k == kind && u == unit)
        .map(|x| x.2)
        .unwrap_or_else(|| panic!("{kind} {unit} absent de {v:?}"))
}

/// REQ-01, REQ-06 : 2 × 70,71 m² de couverture, lot couverture.
#[test]
fn req01_req06_couverture() {
    let mut t = T::new();
    let out = t.run("takeoff.compute", json!({"categories": ["roofing"]}));
    let pans: Vec<&Value> = out["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["kind"] == "pan")
        .collect();
    assert_eq!(pans.len(), 2);
    for l in &pans {
        assert_eq!(l["quantity"], 70.71);
        assert_eq!(l["trade"], "roofing");
        assert_eq!(l["unit"], "m2");
    }
    assert_eq!(get(&t.totals("roofing", json!([])), "pan", "m2"), 141.42);
}

/// REQ-01 : fenêtre de toit 780 × 980 déduite de son pan.
#[test]
fn req01_ouvertures_deduites() {
    let mut t = T::new();
    let roof = t.roof.clone();
    t.run(
        "roof_window.place",
        json!({"roof_id": roof, "plane_id": 0, "position": [5000, 2500], "width_mm": 780, "height_mm": 980}),
    );
    let pan = get(&t.totals("roofing", json!([])), "pan", "m2");
    assert!((pan - (141.42 - 0.78 * 0.98)).abs() < 0.011, "{pan}");
    // Seuil de déduction au-delà de la fenêtre : rien n'est déduit.
    let rules = json!([{"category": "roofing", "deduct_openings_over_m2": 1.0}]);
    assert_eq!(get(&t.totals("roofing", rules), "pan", "m2"), 141.42);
}

/// REQ-02 : faîtage 10 m, égouts 20 m, rives 4 × 7,07 m.
#[test]
fn req02_lineaires() {
    let mut t = T::new();
    let v = t.totals("roofing", json!([]));
    assert_eq!(get(&v, "ridge", "ml"), 10.0);
    assert_eq!(get(&v, "eave", "ml"), 20.0);
    assert_eq!(get(&v, "rake", "ml"), 28.28);
}

/// REQ-03 : gouttières 20 ml ; descentes : une par égout de 10 m (une tous les 12 m), deux tous
/// les 6 m.
#[test]
fn req03_zinguerie() {
    let mut t = T::new();
    let v = t.totals("flashing", json!([]));
    assert_eq!(get(&v, "gutter", "ml"), 20.0);
    assert_eq!(get(&v, "downpipe", "u"), 2.0);
    let v = t.totals(
        "flashing",
        json!([{"category": "flashing", "downpipe_every_m": 6}]),
    );
    assert_eq!(get(&v, "downpipe", "u"), 4.0);
    let e = t
        .exec(
            "takeoff.compute",
            json!({"rules": [{"category": "flashing", "downpipe_every_m": 0}]}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

/// REQ-04 : tuile à 10 u/m² : 1 415 tuiles ; sans produit choisi, pas de ligne.
#[test]
fn req04_elements() {
    let mut t = T::new();
    assert!(!t
        .totals("roofing", json!([]))
        .iter()
        .any(|x| x.0 == "element"));
    let v = t.totals(
        "roofing",
        json!([{"category": "roofing", "units_per_m2": 10}]),
    );
    assert_eq!(get(&v, "element", "u"), 1415.0);
}

/// REQ-05, REQ-06 : charpente en ml par section et en m³, lot charpente ; volumes = nomenclature.
#[test]
fn req05_req06_bois() {
    let mut t = T::new();
    let roof = t.roof.clone();
    t.run(
        "framing.generate",
        json!({"roof_id": roof, "system": "traditional", "spacing_mm": 600, "sections": {"rafter": {"w_mm": 63, "h_mm": 175}}}),
    );
    let out = t.run("takeoff.compute", json!({"categories": ["framing"]}));
    let lines = out["lines"].as_array().unwrap();
    assert!(lines.iter().all(|l| l["trade"] == "framing"));
    let v = t.totals("framing", json!([]));
    let rafter_ml = get(&v, "rafter:63x175", "ml");
    let bom = t.run("framing.bom", json!({}));
    let bom_rafter: f64 = bom["members"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["type"] == "rafter")
        .map(|l| l["length_mm"].as_f64().unwrap() * l["qty"].as_f64().unwrap())
        .sum::<f64>()
        / 1000.0;
    assert!(
        (rafter_ml - bom_rafter).abs() < 0.05,
        "{rafter_ml} {bom_rafter}"
    );
    let m3: f64 = v.iter().filter(|x| x.1 == "m3").map(|x| x.2).sum();
    let bom_m3 = bom["volume_mm3"].as_f64().unwrap() / 1e9;
    assert!((m3 - bom_m3).abs() < 0.01, "{m3} {bom_m3}");
}

/// Lucarne à cheval : une fenêtre du mur monte dans la lucarne. Une seule baie, sans joint ni
/// vitrage en double ; débord, égout, gouttière et sablière s'arrêtent de part et d'autre.
#[test]
fn lucarne_a_cheval_sur_l_egout() {
    use plancraft_geom::framing::MemberKind;
    use plancraft_geom::roof::DormerPart;
    let mut t = T::new();
    let roof = t.roof.clone();
    // Sous-face des pans à 2,50 m à la façade, débord de 400 mm.
    t.run(
        "roof.update",
        json!({"roof_id": roof, "base_height": 2500, "eave_overhang": 400}),
    );
    t.run(
        "framing.generate",
        json!({"roof_id": roof, "system": "traditional", "spacing_mm": 600}),
    );
    t.run(
        "dormer.create",
        json!({"roof_id": roof, "plane_id": 0, "kind": "gable", "position": [5000, -30], "width_mm": 1200, "height_mm": 900}),
    );
    let geometry = |t: &T| {
        let p = &t.ws.docs[&t.doc].project;
        plancraft_geom::roof::level_roofs(p, &p.levels[0]).remove(0)
    };
    // Lucarne posée sur le pan : l'égout continue devant elle.
    let g = geometry(&t);
    assert!(!g.dormers[0].breaks_eave());
    assert_eq!(get(&t.totals("flashing", json!([])), "gutter", "ml"), 20.0);
    let pan = get(&t.totals("roofing", json!([])), "pan", "m2");

    // Morceau de façade plus haut que l'égout, percé d'une fenêtre de 1,00 à 3,20 m.
    let level = t.ws.docs[&t.doc].project.levels[0].id.to_string();
    let wall = t.run(
        "wall.create",
        json!({"level_id": level, "points": [[4400, 100], [5600, 100]], "thickness": 200, "height": 3400}),
    )["wall_ids"][0]
        .clone();
    t.run(
        "window.place",
        json!({"wall_id": wall, "offset": 150, "width": 900, "height": 2200, "sill": 1000, "kind": "double"}),
    );
    let g = geometry(&t);
    let d = &g.dormers[0];
    assert!(d.breaks_eave());
    let z0 = t.ws.docs[&t.doc].project.levels[0].elevation;
    // Aucune face de la lucarne devant la baie, aucun vitrage propre.
    assert!(d.faces.iter().all(|(k, _)| *k != DormerPart::Glass));
    let front: Vec<_> = d
        .faces
        .iter()
        .filter(|(_, f)| f.iter().all(|q| (q[1] + 30.0).abs() < 1e-6))
        .collect();
    let covered = |x: f64, z: f64| {
        front.iter().any(|(_, f)| {
            let n = f.len();
            (0..n).all(|k| {
                let (a, b) = (f[k], f[(k + 1) % n]);
                (b[0] - a[0]) * (z - a[2]) - (b[2] - a[2]) * (x - a[0]) >= -1e-6
            })
        })
    };
    assert!(!covered(5000.0, z0 + 3190.0), "baie masquée");
    assert!(covered(5000.0, z0 + 3210.0), "façade au-dessus de la baie");
    assert!(covered(4480.0, z0 + 3190.0), "façade à côté de la baie");
    // Tableaux de la lucarne à la face du mur, 30 mm derrière : deux côtés et le linteau, tournés
    // vers le vide de la baie.
    let reveals: Vec<_> = d
        .faces
        .iter()
        .filter(|(_, f)| f.len() == 4 && f.iter().all(|q| q[1] > -31.0 && q[1] < 1.0))
        .filter(|(_, f)| f.iter().any(|q| q[1].abs() < 1e-6))
        .collect();
    assert_eq!(reveals.len(), 3);
    for (_, f) in reveals {
        let (u, v) = (
            [f[1][0] - f[0][0], f[1][1] - f[0][1], f[1][2] - f[0][2]],
            [f[2][0] - f[1][0], f[2][1] - f[1][1], f[2][2] - f[1][2]],
        );
        let n = [u[1] * v[2] - u[2] * v[1], u[0] * v[1] - u[1] * v[0]];
        let to = [5000.0 - f[0][0], z0 + 2000.0 - f[0][2]];
        assert!(n[0] * to[0] + n[1] * to[1] > 0.0, "tableau à l'envers");
    }
    // Pas de trait de joint : le long des jambages prolongés, rien au-dessus de la baie.
    assert!(!d.edges.iter().any(|[a, b]| {
        (a[1] + 30.0).abs() < 1e-6
            && (a[0] - b[0]).abs() < 1e-6
            && (a[0] - 4550.0).abs() < 1e-6
            && a[2].max(b[2]) > z0 + 3201.0
    }));
    // Débord et égout interrompus sur la largeur de la lucarne : 20 - 1,2 m ; trois tranches.
    assert!(g.covers([4300.0, -200.0]) && !g.covers([5000.0, -200.0]));
    let v = t.totals("flashing", json!([]));
    assert_eq!(get(&v, "gutter", "ml"), 18.8);
    assert_eq!(get(&v, "downpipe", "u"), 3.0);
    let v = t.totals("roofing", json!([]));
    // Égout de la toiture coupé, plus les deux de la lucarne : 900 mm de haut sur un pan à 45°.
    assert_eq!(get(&v, "eave", "ml"), 18.8 + 2.0 * 0.9);
    // 1,2 m × 370 mm de débord en moins, sur la pente.
    let less = 1.2 * 0.37 * 2f64.sqrt();
    assert!((pan - get(&v, "pan", "m2") - less).abs() < 0.011);
    // Lucarne en deçà du débord, puis posée au bord même de l'égout : sablière coupée, et rien ne
    // passe devant la baie.
    for overhang in [400, 30] {
        t.run(
            "roof.update",
            json!({"roof_id": roof, "eave_overhang": overhang}),
        );
        let g = geometry(&t);
        assert!(g.dormers[0].breaks_eave(), "débord {overhang}");
        let framing = t.ws.docs[&t.doc].project.levels[0].roofs[0]
            .framing
            .clone()
            .unwrap();
        let members = plancraft_geom::framing::compute(&g, &framing).members;
        let plates = members.iter().filter(|m| m.kind == MemberKind::WallPlate);
        assert_eq!(plates.count(), 3, "débord {overhang}");
        let across = members.iter().find(|m| {
            m.a[1].max(m.b[1]) < 300.0 && m.a[0].min(m.b[0]) < 5000.0 && m.a[0].max(m.b[0]) > 5000.0
        });
        assert!(across.is_none(), "débord {overhang} : {across:?}");
    }
}

/// S15.7/REQ-06 : capucine 1200 × 1000 à 45° sur un pan à 45°. Ses trois pans remplacent la part
/// percée (1,56 m² en plan) ; un mètre de faîtage et deux arêtiers de 0,6 · √3 m en plus.
#[test]
fn capucine_dans_les_metres() {
    let mut t = T::new();
    let roof = t.roof.clone();
    let rules = json!([{"category": "roofing", "deduct_openings_over_m2": 0.5}]);
    let ridge = get(&t.totals("roofing", rules.clone()), "ridge", "ml");
    let d = t.run(
        "dormer.create",
        json!({"roof_id": roof, "plane_id": 0, "kind": "hip", "position": [5000, 1000], "width_mm": 1200, "height_mm": 1000}),
    )["dormer_id"]
        .clone();
    let out = t.run(
        "takeoff.compute",
        json!({"categories": ["roofing"], "rules": rules}),
    );
    let own: Vec<f64> = out["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["line_id"].as_str().unwrap().contains("dormer"))
        .map(|l| l["quantity"].as_f64().unwrap())
        .collect();
    assert_eq!(own, [2.21]);
    let v = t.totals("roofing", rules.clone());
    assert!((get(&v, "pan", "m2") - 141.42).abs() < 0.011);
    assert!((get(&v, "ridge", "ml") - ridge - 1.0).abs() < 1e-6);
    assert!((get(&v, "hip", "ml") - 1.2 * 3f64.sqrt()).abs() < 0.006);
    // Seuil plus grand que le percement : le pan reste plein, le toit de la lucarne ne s'ajoute pas.
    let high = json!([{"category": "roofing", "deduct_openings_over_m2": 3}]);
    let v = t.totals("roofing", high);
    assert!((get(&v, "pan", "m2") - 141.42).abs() < 0.011);
    t.run("dormer.delete", json!({"dormer_id": d}));
    let v = t.totals("roofing", rules);
    assert_eq!(get(&v, "ridge", "ml"), ridge);
}

/// #688 : jacobine, rampante et chien-assis 1200 × 1000 sur un pan à 45° : leur toit s'ajoute quand
/// leur percement est déduit, avec le faîtage de la jacobine.
#[test]
fn toit_de_chaque_lucarne_dans_les_metres() {
    let mut t = T::new();
    let roof = t.roof.clone();
    let rules = json!([{"category": "roofing", "deduct_openings_over_m2": 0.5}]);
    let ridge = get(&t.totals("roofing", rules.clone()), "ridge", "ml");
    let d = t.run(
        "dormer.create",
        json!({"roof_id": roof, "plane_id": 0, "kind": "gable", "position": [5000, 1000], "width_mm": 1200, "height_mm": 1000}),
    )["dormer_id"]
        .clone();
    let (sin, cos) = 15f64.to_radians().sin_cos();
    let deep = |tan: f64| 1.2 / (1.0 + tan);
    // Percement en plan, toit de la lucarne, faîtage.
    for (kind, hole, own, top) in [
        ("gable", 1.56, 1.56 * 2f64.sqrt(), 1.6),
        ("shed", deep(-sin / cos), deep(-sin / cos) / cos, 0.0),
        ("reverse", deep(sin / cos), deep(sin / cos) / cos, 0.0),
    ] {
        t.run("dormer.update", json!({"dormer_id": d, "kind": kind}));
        let v = t.totals("roofing", rules.clone());
        let pan = get(&v, "pan", "m2");
        let expected = 200.0 / 2f64.sqrt() - hole * 2f64.sqrt() + own;
        assert!((pan - expected).abs() < 0.016, "{kind} : {pan} {expected}");
        assert!(
            (get(&v, "ridge", "ml") - ridge - top).abs() < 1e-6,
            "{kind}"
        );
    }
}

/// S15.11/REQ-06 : surfaces de couverture calculées à la main sur un pan à 45°. Normande
/// 1200 × 1000 : 2 × (1,3 + 1,9) / 2 × 0,6 m en plan, à 45°. Trapèze 1200 × 900 : un pan de
/// 1,2 × 1,2294 m en plan à 15° et deux joues de 0,6445 m². À fronton 1200 × 1200 :
/// 2 × (1,0 + 1,3464) / 2 × 0,6 m en plan, à 30°.
/// S15.12/REQ-06, surface développée : bombée 1200 × 900, flèche 300, arc de rayon 750 : 1,526 m² ;
/// œil-de-bœuf de 600, demi-cercle de rayon 400 : 0,823 m² ; outeau 600 × 400 : 2 × 0,5 × 0,4 / 2.
#[test]
fn s15_11_s15_12_dans_les_metres() {
    for (kind, height, area) in [
        ("half_hip", 1000, 2.72),
        ("trapezoid", 900, 2.82),
        ("pediment", 1200, 1.63),
        ("arched", 900, 1.526),
        ("oculus", 600, 0.823),
        ("vent", 400, 0.2),
    ] {
        let mut t = T::new();
        let roof = t.roof.clone();
        let width = if matches!(kind, "oculus" | "vent") {
            600
        } else {
            1200
        };
        t.run(
            "dormer.create",
            json!({"roof_id": roof, "plane_id": 0, "kind": kind, "position": [5000, 1000], "width_mm": width, "height_mm": height}),
        );
        let out = t.run("takeoff.compute", json!({"categories": ["roofing"]}));
        let own: Vec<f64> = out["lines"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|l| l["line_id"].as_str().unwrap().contains("dormer"))
            .map(|l| l["quantity"].as_f64().unwrap())
            .collect();
        // Facettes à 5 mm près de l'arc, quantités arrondies au centième.
        assert_eq!(own.len(), 1, "{kind}");
        assert!((own[0] - area).abs() < 0.011, "{kind} {own:?}");
    }
}

/// S15.13/REQ-07 : terrasse 2 × 1,5 m sur un pan à 45°, sol à 1 m : ouverture de 3 m² en plan
/// déduite, sol de 3 m², deux joues entre le sol et la sous-face du pan, garde-corps de 2 m.
#[test]
fn s15_13_dans_les_metres() {
    let mut t = T::new();
    let roof = t.roof.clone();
    let before = get(&t.totals("roofing", json!([])), "pan", "m2");
    let d = t.run(
        "dormer.create",
        json!({"roof_id": roof, "plane_id": 0, "kind": "hip", "position": [5000, 1000], "width_mm": 2000, "height_mm": 1000,
            "placement": "recessed", "depth_mm": 1500, "floor_mm": 1000, "guard_height_mm": 1000}),
    )["dormer_id"]
        .clone();
    let rules = json!([{"category": "roofing", "deduct_openings_over_m2": 0.5}]);
    let v = t.totals("roofing", rules);
    assert!((before - get(&v, "pan", "m2") - 3.0 * 2f64.sqrt()).abs() < 0.011);
    let v = t.totals("roof_terrace", json!([]));
    assert_eq!(get(&v, "floor", "m2"), 3.0);
    // Sous-face du pan au bord bas de l'ouverture, d'après la toiture.
    let low = {
        let p = &t.ws.docs[&t.doc].project;
        let g = plancraft_geom::roof::level_roofs(p, &p.levels[0]).remove(0);
        g.underside_at([5000.0, 1000.0]).unwrap() - 1000.0
    };
    let cheeks = 2.0 * 1.5 * (low / 1000.0 + 0.75);
    assert!((get(&v, "cheek", "m2") - cheeks).abs() < 0.006);
    let v = t.totals("railing", json!([]));
    assert_eq!(get(&v, "terrace", "ml"), 2.0);
    t.run(
        "dormer.update",
        json!({"dormer_id": d, "guard_height_mm": 0}),
    );
    assert!(t.totals("railing", json!([])).is_empty());
}

/// #728 : lignes du toit de chaque lucarne calculées à la main sur un pan à 45°, en mètres :
/// faîtage, arêtiers, noues (le long du pan), rives, égouts. Une arête qui avance et monte d'autant
/// qu'elle s'écarte mesure √3 fois son écart ; pentes propres de 45°, 15° (rampante, chien-assis,
/// trapèze), 30° (à fronton) et 60° (joues du trapèze). Pendante, la lucarne coupe 1,20 m d'égout.
#[test]
fn bords_du_toit_des_lucarnes_dans_les_metres() {
    const NAMES: [&str; 5] = ["ridge", "hip", "valley", "rake", "eave"];
    let r2 = 2f64.sqrt();
    let r3 = 3f64.sqrt();
    let (sin15, cos15) = 15f64.to_radians().sin_cos();
    let tan15 = sin15 / cos15;
    // Longueur d'un quart de tour de rayon 1 projeté sur le pan à 45° : √(cos² + 2 sin²) intégré.
    let onto_pan = |angle: f64| {
        let n = 1000;
        let step = angle / f64::from(n);
        let at = |k: i32| (1.0 + ((f64::from(k) + 0.5) * step).sin().powi(2)).sqrt();
        (0..n).map(at).sum::<f64>() * step
    };
    let arch = 0.8f64.asin();
    let bay = json!({"kind": "window", "width_mm": 900, "height_mm": 2900, "sill_mm": 300});
    let hanging = json!({"position": [5000, 300], "placement": "hanging", "bay": bay});
    let on_roof = json!({});
    let gable = [1.6, 0.0, 1.2 * r3, 1.2 * r2, 2.0];
    let shed = |h: f64| [0.0, 0.0, 1.2, 2.0 * h / (1.0 - tan15) / cos15, 1.2];
    let back = 2.0 / (1.0 + tan15) / cos15;
    let deep = 0.9 / (1.0 - tan15);
    let cheek = 0.9 / r3;
    let trapezoid = [
        0.0,
        2.0 * (deep / cos15),
        2.0 * (cheek * cheek + 2.0 * deep * deep).sqrt() + 1.2,
        2.0 * cheek.hypot(0.9),
        1.2,
    ];
    let pediment = [
        1.0 + 0.6 / r3,
        0.0,
        2.0 * (0.36 + 2.0 * 0.12f64).sqrt(),
        2.0 * 0.6 / (r3 / 2.0),
        2.0,
    ];
    let cases = [
        ("gable", 1200, 1000, &on_roof, gable),
        ("shed", 1200, 1000, &on_roof, shed(1.0)),
        (
            "reverse",
            1200,
            1000,
            &on_roof,
            [0.0, 0.0, 1.2, back + 1.2, 0.0],
        ),
        (
            "hip",
            1200,
            1000,
            &on_roof,
            [1.0, 1.2 * r3, 1.2 * r3, 0.0, 3.2],
        ),
        (
            "half_hip",
            1200,
            1000,
            &on_roof,
            [1.6, 0.6 * r3, 1.2 * r3, 0.6 * r2, 2.6 + 0.6],
        ),
        ("trapezoid", 1200, 900, &on_roof, trapezoid),
        ("pediment", 1200, 1200, &on_roof, pediment),
        (
            "arched",
            1200,
            900,
            &on_roof,
            [0.0, 0.0, 1.5 * onto_pan(arch), 1.5 * arch, 1.8],
        ),
        (
            "oculus",
            600,
            600,
            &on_roof,
            [
                0.0,
                0.0,
                0.8 * onto_pan(std::f64::consts::FRAC_PI_2),
                0.4 * std::f64::consts::PI,
                0.8,
            ],
        ),
        (
            "vent",
            600,
            400,
            &on_roof,
            [0.4, 0.0, 2.0 * (0.09 + 0.32f64).sqrt(), 1.0, 0.0],
        ),
        (
            "gable",
            1200,
            900,
            &hanging,
            [1.5, 0.0, 1.2 * r3, 1.2 * r2, 1.8 - 1.2],
        ),
        ("shed", 1200, 900, &hanging, {
            let mut x = shed(0.9);
            x[4] -= 1.2;
            x
        }),
    ];
    for (kind, width, height, extra, expected) in cases {
        let mut t = T::new();
        let roof = t.roof.clone();
        let read = |t: &mut T| {
            let v = t.totals("roofing", json!([]));
            NAMES.map(|k| v.iter().find(|x| x.0 == k).map_or(0.0, |x| x.2))
        };
        let before = read(&mut t);
        let mut input = json!({"roof_id": roof, "plane_id": 0, "kind": kind, "position": [5000, 1000], "width_mm": width, "height_mm": height});
        for (k, v) in extra.as_object().unwrap() {
            input[k] = v.clone();
        }
        t.run("dormer.create", input);
        let after = read(&mut t);
        for k in 0..NAMES.len() {
            // Deux quantités arrondies au centième, arcs en facettes à 5 mm près.
            let (got, want) = (after[k] - before[k], expected[k]);
            let label = format!("{kind} {extra} {} : {got} {want}", NAMES[k]);
            assert!((got - want).abs() < 0.0151, "{label}");
        }
    }
}

/// Corps de 14 × 4 m et aile de 6 × 8 m sous un toit à 45°, débord de rive `verge` ; la toiture.
fn winged(t: &mut T, verge: i32) -> Value {
    let id = t.roof.clone();
    t.run("roof.delete", json!({"roof_id": id}));
    let level = &t.ws.docs[&t.doc].project.levels[0];
    let l = level.id;
    let old: Vec<Value> = level.walls.iter().map(|w| json!(w.id)).collect();
    t.run("wall.delete", json!({"wall_ids": old}));
    let points = json!([
        [100, 100],
        [13_900, 100],
        [13_900, 3900],
        [9900, 3900],
        [9900, 7900],
        [4100, 7900],
        [4100, 3900],
        [100, 3900]
    ]);
    t.run(
        "wall.create",
        json!({"level_id": l, "points": points, "closed": true, "thickness": 200, "height": 2500}),
    );
    let r = t.run(
        "roof.generate",
        json!({"level_id": l, "shape": "hip", "pitch_deg": 45, "eave_overhang": 0, "verge_overhang": verge, "thickness": 250}),
    )["roof_id"]
        .clone();
    for k in 0..8 {
        let kind = if k % 2 == 1 { "gable" } else { "eave" };
        t.run(
            "roof.edge.set",
            json!({"roof_id": r, "edge_index": k, "kind": kind}),
        );
    }
    r
}

/// #748 : le toit d'une aile continue sous le débord de rive d'un corps plus haut, jusqu'à son mur.
/// Corps de 14 × 4 m et aile de 6 × 8 m à 45° : 80 m² en plan sans débord ; un débord `v` ajoute 16 v
/// aux rives, et 2 v (2 − h / 2) sous elles, `h` = 250 √2 mm étant l'épaisseur verticale du toit.
#[test]
fn bande_de_toit_sous_un_debord() {
    for verge in [0, 200, 400] {
        let mut t = T::new();
        winged(&mut t, verge);
        let v = f64::from(verge) / 1000.0;
        let h = 0.25 * 2f64.sqrt();
        let want = (80.0 + 16.0 * v + 2.0 * v * (2.0 - h / 2.0)) * 2f64.sqrt();
        let got = get(&t.totals("roofing", json!([])), "pan", "m2");
        assert!(
            (got - want).abs() < 0.02,
            "{verge} : {got} au lieu de {want}"
        );
        let roofs = t.run("roof.list", json!({}));
        let pans = roofs["roofs"][0]["computed"]["pans"].as_array().unwrap();
        let bands = pans.iter().filter(|p| p.get("tucked").is_some()).count();
        assert_eq!(bands, if verge == 0 { 0 } else { 2 }, "{verge}");
    }
}

/// Surface des murs, en m² ; les murs n'ont qu'une couche.
fn walls_m2(t: &mut T) -> f64 {
    get(&t.totals("wall_layer", json!([])), "", "m2")
}

/// #755 : un mur pignon compte jusqu'au rampant dans les métrés, sans être attaché, et l'attacher
/// n'ajoute rien en double. La finition ne compte le pignon que dehors, ou des
/// deux côtés d'un mur attaché.
#[test]
fn pignon_compte_dans_les_surfaces_de_mur() {
    let mut t = T::new();
    let level = &t.ws.docs[&t.doc].project.levels[0];
    let ids: Vec<Value> = level.walls.iter().map(|w| json!(w.id)).collect();
    // Quatre murs de 9,8 × 2,5 m ; chaque pignon monte de 0,1 à 5 m au-dessus, sur deux fois 4,9 m.
    let gable = (0.1 + 5.0) * 4.9;
    let want = 4.0 * 9.8 * 2.5 + 2.0 * gable;
    let got = walls_m2(&mut t);
    assert!((got - want).abs() < 0.03, "{got} au lieu de {want}");
    let paint = |t: &mut T, face: &str| {
        t.run(
            "material.apply",
            json!({"material_id": "paint_sage", "target": {"kind": "face", "id": ids[1], "face": face}}),
        );
        let areas = t.run("material.areas", json!({}))["materials"].clone();
        t.run("history.undo", json!({}));
        areas[0]["area_m2"].as_f64().unwrap()
    };
    // Mur tracé dans le sens trigonométrique : la maison est à sa gauche.
    for (face, want) in [("left", 24.5), ("right", 24.5 + gable)] {
        let got = paint(&mut t, face);
        assert!((got - want).abs() < 0.006, "{face} {got} au lieu de {want}");
    }
    // Murs de rive attachés : même contour. Ceux d'égout gagnent 0,1 m jusqu'au rampant.
    t.run("wall.attach_to_roof", json!({"wall_ids": ids}));
    let got = walls_m2(&mut t);
    let want = want + 2.0 * 0.98;
    assert!((got - want).abs() < 0.03, "{got} au lieu de {want}");
    for face in ["left", "right"] {
        let (got, want) = (paint(&mut t, face), 24.5 + gable);
        assert!((got - want).abs() < 0.006, "{face} {got} au lieu de {want}");
    }
}

/// #755 : le mur du corps haut, prolongé au-dessus des ailes, compte pour ce qui dépasse de leur toit.
/// Même maison que #748 : murs de 43,2 m de tracé, hauts de 2,5 m.
#[test]
fn mur_au_dessus_des_ailes_compte_dans_les_surfaces() {
    for verge in [0, 300] {
        let mut t = T::new();
        let roof = winged(&mut t, verge);
        // Pignons du corps : 3,9 à 4 m sur 0,1 m puis jusqu'à 0,1 m sur 3,9 m. Pignons des ailes : de
        // 0,1 à 2 m, deux fois 1,9 m.
        let gables = 2.0 * (7.9 / 2.0 * 0.1 + 4.1 / 2.0 * 3.9 + 2.1 * 1.9);
        // Au-dessus d'une aile, le mur monte de 2 m par mètre depuis le croisement des deux toits.
        let h = 0.25 * 2f64.sqrt();
        let over = 2.0 * (3.9 - 2.0 - h / 2.0f64).powi(2);
        let want = 43.2 * 2.5 + gables + over;
        let got = walls_m2(&mut t);
        assert!(
            (got - want).abs() < 0.05,
            "{verge} : {got} au lieu de {want}"
        );
        // Sans le toit, il ne reste que les murs.
        t.run("roof.delete", json!({"roof_id": roof}));
        let got = walls_m2(&mut t);
        assert!((got - 43.2 * 2.5).abs() < 0.03, "{verge} : {got} sans toit");
    }
}
