//! S03.8 : garde-corps, rampes et clôtures paramétriques.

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
    l0: String,
}

impl T {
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
        Self { reg, ws, doc, l0 }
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
    fn railing(&mut self, extra: Value) -> Result<Value, CommandError> {
        let mut input = json!({"level_id": self.l0, "points": [[0, 0], [3000, 0]], "kind": "guard", "height_mm": 1000, "infill": {"type": "balusters", "spacing": 110}});
        for (k, v) in extra.as_object().unwrap() {
            input[k] = v.clone();
        }
        self.exec("railing.create", input)
    }
}

/// REQ-01, REQ-02, REQ-03 : tracé de 3 m, poteaux aux extrémités, 28 intervalles de 107,1 mm.
#[test]
fn req01_req03_trace_et_espacement() {
    let mut t = T::new();
    let out = t.railing(json!({})).unwrap();
    let l = &out["layout"];
    assert_eq!(l["length"], 3000.0);
    assert_eq!(l["posts"].as_array().unwrap().len(), 2);
    assert_eq!(l["infill"].as_array().unwrap().len(), 27);
    let s = l["spacing"].as_f64().unwrap();
    assert!((s - 3000.0 / 28.0).abs() < 1e-9, "{s}");
    assert!((l["gap"].as_f64().unwrap() - (s - 20.0)).abs() < 1e-9);
    assert_eq!(l["handrail"][1], json!([3000.0, 0.0, 1000.0]));
    let list = t.run("railing.list", json!({}));
    assert_eq!(list["railings"].as_array().unwrap().len(), 1);
}

/// REQ-04 : nombre imposé, espacement égal ; REQ-04 + REQ-03 ensemble : `conflicting_infill`.
#[test]
fn req04_nombre_impose_et_conflit() {
    let mut t = T::new();
    let out = t
        .railing(json!({"infill": {"type": "balusters", "count": 20}}))
        .unwrap();
    let xs: Vec<f64> = out["layout"]["infill"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p[0].as_f64().unwrap())
        .collect();
    assert_eq!(xs.len(), 20);
    let step = 3000.0 / 21.0;
    for (k, x) in xs.iter().enumerate() {
        assert!((x - step * (k + 1) as f64).abs() < 1e-9);
    }
    let e = t
        .railing(json!({"infill": {"type": "balusters", "count": 20, "spacing": 110}}))
        .unwrap_err();
    assert_eq!(e.code, "conflicting_infill");
    let e = t.railing(json!({"points": [[0, 0]]})).unwrap_err();
    assert_eq!(e.code, "invalid_path");
    let e = t.railing(json!({"points": [[0, 0], [0, 0]]})).unwrap_err();
    assert_eq!(e.code, "invalid_path");
}

/// REQ-05 : rampe attachée à un escalier droit, main courante parallèle à la pente.
#[test]
fn req05_suit_la_pente() {
    let mut t = T::new();
    let l0 = t.l0.clone();
    t.run(
        "level.update",
        json!({"level_id": l0, "storey_height": 2720}),
    );
    let up = t.run(
        "level.create",
        json!({"name": "R+1", "kind": "storey", "storey_height": 2700, "floor_thickness": 220}),
    )["level_id"]
        .clone();
    let stair = t.run(
        "stair.create",
        json!({"from_level_id": l0, "to_level_id": up, "shape": "straight", "origin": [1000, 500], "direction_deg": 0, "width": 900}),
    );
    let id = stair["stair_id"].clone();
    let run = stair["run"].as_f64().unwrap_or(0.0);
    let out = t
        .railing(json!({"kind": "handrail", "points": [[1000, 950], [1000.0 + run.max(2000.0), 950]], "host_id": id, "height_mm": 900}))
        .unwrap();
    let h = out["layout"]["handrail"].as_array().unwrap();
    let b = out["layout"]["base"].as_array().unwrap();
    let z = |v: &Value, i: usize| v[i].as_f64().unwrap();
    assert!(z(&b[0], 2) < z(&b[1], 2), "le pied monte avec la volée");
    // Main courante parallèle au pied : même pente.
    let slope = |p: &[Value]| (z(&p[1], 2) - z(&p[0], 2)) / (z(&p[1], 0) - z(&p[0], 0));
    assert!((slope(h) - slope(b)).abs() < 1e-9);
    assert!((z(&h[0], 2) - z(&b[0], 2) - 900.0).abs() < 1e-9);
    // Escalier inconnu.
    let e = t
        .railing(json!({"host_id": "019b0000-0000-7000-8000-000000000000"}))
        .unwrap_err();
    assert_eq!(e.code, "stair_not_found");
}

/// REQ-06 : garde-corps de mezzanine à 900 mm, règle à 1000 mm : écart signalé avec l'id de la
/// règle ; règles non vérifiées signalées (seule la règle des vides l'est encore). Vides trop grands : écart sur la règle des vides.
#[test]
fn req06_controle_par_le_referentiel() {
    let mut t = T::new();
    let low = t.railing(json!({"height_mm": 900})).unwrap()["railing_id"].clone();
    let r = t.run("railing.check", json!({"railing_id": low}));
    let f = r["findings"].as_array().unwrap();
    assert_eq!(f.len(), 1, "{r}");
    assert_eq!(f[0]["rule_id"], "fr.safety.guardrail_height");
    assert_eq!(f[0]["values"]["limit"], 1000.0);
    assert_eq!(f[0]["object_ids"][0], low);
    let w: Vec<&str> = r["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w["rule_id"].as_str().unwrap())
        .collect();
    // Hauteur vérifiée par Cédric (S18.6) ; règle des vides encore réservée.
    assert!(!w.contains(&"fr.safety.guardrail_height"));
    assert!(w.contains(&"fr.construction.guardrail_gaps"));
    // Barreaux à 150 mm d'entraxe : vide de 130 mm au-delà du petit gabarit.
    let wide = t
        .railing(json!({"infill": {"type": "balusters", "spacing": 150}}))
        .unwrap()["railing_id"]
        .clone();
    let r = t.run("railing.check", json!({"railing_id": wide}));
    let f = r["findings"].as_array().unwrap();
    assert_eq!(f.len(), 1, "{r}");
    assert_eq!(f[0]["rule_id"], "fr.construction.guardrail_gaps");
    assert_eq!(f[0]["message_key"], "finding-above-max");
    // Conforme : aucun écart.
    let ok = t.railing(json!({})).unwrap()["railing_id"].clone();
    let r = t.run("railing.check", json!({"railing_id": ok}));
    assert!(r["findings"].as_array().unwrap().is_empty(), "{r}");
    let e = t
        .exec(
            "railing.check",
            json!({"railing_id": "019b0000-0000-7000-8000-000000000000"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "railing_not_found");
}

/// REQ-07 : une clôture n'est pas contrôlée.
#[test]
fn req07_cloture_hors_controle() {
    let mut t = T::new();
    let id = t
        .railing(json!({"kind": "fence", "height_mm": 600, "infill": {"type": "panel"}}))
        .unwrap()["railing_id"]
        .clone();
    let r = t.run("railing.check", json!({"railing_id": id}));
    assert!(r["findings"].as_array().unwrap().is_empty());
    assert!(r["warnings"].as_array().unwrap().is_empty());
}

/// REQ-08 : métré en ml et poteaux en unités.
#[test]
fn req08_metres() {
    let mut t = T::new();
    let id = t.railing(json!({"post_spacing_mm": 1200})).unwrap()["railing_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let out = t.run("takeoff.compute", json!({}));
    let lines: Vec<&Value> = out["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["category"] == "railing")
        .collect();
    assert_eq!(lines.len(), 2);
    let ml = lines.iter().find(|l| l["unit"] == "ml").unwrap();
    assert_eq!(ml["quantity"], 3.0);
    assert_eq!(ml["object_ids"][0], id.as_str());
    let posts = lines.iter().find(|l| l["unit"] == "u").unwrap();
    assert_eq!(posts["quantity"], 4.0);
}

/// Mise à jour et suppression annulables.
#[test]
fn update_delete_annulation() {
    let mut t = T::new();
    let id = t.railing(json!({})).unwrap()["railing_id"].clone();
    t.run(
        "railing.update",
        json!({"railing_id": id, "height_mm": 1100}),
    );
    let h = |t: &T| t.ws.docs[&t.doc].project.levels[0].railings[0].height;
    assert_eq!(h(&t), 1100.0);
    t.run("history.undo", json!({}));
    assert_eq!(h(&t), 1000.0);
    t.run("railing.delete", json!({"railing_id": id}));
    assert!(t.ws.docs[&t.doc].project.levels[0].railings.is_empty());
    t.run("history.undo", json!({}));
    assert_eq!(t.ws.docs[&t.doc].project.levels[0].railings.len(), 1);
    let e = t
        .exec(
            "railing.delete",
            json!({"railing_id": "019b0000-0000-7000-8000-000000000000"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "railing_not_found");
}
