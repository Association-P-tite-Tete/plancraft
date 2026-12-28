//! Tests de la story S24.13 : contrôles réunis par `checks.run` (tableau « Vérification »).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{registry, testing, CommandError, Env, Registry, Workspace};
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
        Self::with(registry(), "Maison", "FR")
    }
    fn with(reg: Registry<Workspace>, name: &str, country: &str) -> Self {
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg
            .execute(
                "project.new",
                json!({"name": name, "country": country}),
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
}

impl T {
    /// R+1 au sol fini 2720 (hauteur d'étage 2720, plancher 220), murs 6200 × 4200.
    fn upper(&mut self) -> String {
        let l0 = self.l0.clone();
        self.run(
            "level.update",
            json!({"level_id": l0, "storey_height": 2720}),
        );
        let up = self.run(
            "level.create",
            json!({"name": "R+1", "kind": "storey", "storey_height": 2700, "floor_thickness": 220}),
        )["level_id"]
            .as_str()
            .unwrap()
            .to_owned();
        for l in [l0, up.clone()] {
            self.run(
                "wall.create",
                json!({"level_id": l, "points": [[-100, -100], [6100, -100], [6100, 4100], [-100, 4100]], "closed": true, "thickness": 200}),
            );
        }
        up
    }
    fn stair(&mut self, up: &str, extra: Value) -> Value {
        let l0 = self.l0.clone();
        let mut input = json!({"from_level_id": l0, "to_level_id": up, "shape": "straight", "origin": [1000, 500], "direction_deg": 0, "width": 900});
        for (k, v) in extra.as_object().unwrap() {
            input[k] = v.clone();
        }
        self.run("stair.create", input)
    }
}

fn with_test_check(name: &str) -> T {
    let mut reg = registry();
    testing::register(&mut reg).unwrap();
    T::with(reg, name, "FR")
}

fn ran(out: &Value) -> Vec<&str> {
    out["ran"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r.as_str().unwrap())
        .collect()
}

fn findings<'a>(out: &'a Value, source: &str) -> Vec<&'a Value> {
    out["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["source"] == source)
        .collect()
}

/// REQ-01, REQ-03 : contrôles découverts par leur marque, résultats dans une liste commune ;
/// une commande marquée de plus est exécutée sans changer `checks.rs`.
#[test]
fn req01_req03_decouverte() {
    let mut t = T::new();
    let up = t.upper();
    t.stair(&up, json!({"going": 220}));
    let out = t.run("checks.run", json!({}));
    assert_eq!(
        ran(&out),
        [
            "ceiling.check",
            "elec.check",
            "kitchen.check",
            "lining.check",
            "plumb.check",
            "roof.check",
            "rules.check",
            "stair.check"
        ]
    );
    assert!(!findings(&out, "stair.check").is_empty());
    assert_eq!(out["failed_checks"], json!([]));
    let schema = t.reg.input_schema("stair.check").unwrap();
    assert_eq!(schema["x-plancraft-check"]["each"], "stair_id");

    let mut t = with_test_check("Maison");
    let out = t.run("checks.run", json!({}));
    assert!(ran(&out).contains(&"test.check"));
    let f = findings(&out, "test.check");
    assert_eq!(f.len(), 1);
    assert_eq!(f[0]["severity"], "advice");
    assert_eq!(f[0]["value"], json!(1.0));
    assert_eq!(f[0]["limit"], json!(2.0));
}

/// REQ-02 : chaque résultat porte source, gravité, clé de message, paramètres et objets.
#[test]
fn req02_format_commun() {
    let mut t = T::new();
    let up = t.upper();
    t.stair(&up, json!({"going": 220}));
    let out = t.run("checks.run", json!({}));
    let all = out["findings"].as_array().unwrap();
    assert!(!all.is_empty());
    for f in all {
        for k in ["source", "severity", "message_key", "params", "object_ids"] {
            assert!(f.get(k).is_some(), "{k} absent : {f}");
        }
        assert!(["advice", "warning", "error"].contains(&f["severity"].as_str().unwrap()));
    }
    let blondel = all
        .iter()
        .find(|f| f["message_key"] == "checks-stair-blondel-out-of-range")
        .unwrap();
    assert_eq!(blondel["rule_id"], "fr.stairs.blondel");
    assert_eq!(blondel["unit"], "mm");
    assert!(blondel["level_id"].is_string());
}

/// REQ-04 : `stair.check` pour chaque escalier ; seul l'escalier trop raide a l'écart Blondel.
#[test]
fn req04_chaque_escalier() {
    let mut t = T::new();
    let up = t.upper();
    let good = t.stair(&up, json!({"going": 260}))["stair_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let steep = t.stair(&up, json!({"going": 220, "origin": [3500, 500]}))["stair_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let out = t.run("checks.run", json!({"sources": ["stair.check"]}));
    let blondel: Vec<&Value> = findings(&out, "stair.check")
        .into_iter()
        .filter(|f| f["message_key"] == "checks-stair-blondel-out-of-range")
        .collect();
    assert_eq!(blondel.len(), 1);
    assert_eq!(blondel[0]["object_ids"], json!([steep]));
    assert!(findings(&out, "stair.check")
        .iter()
        .all(|f| f["message_key"] != "checks-stair-blondel-out-of-range"
            || f["object_ids"] != json!([good])));
}

/// REQ-05 : filtres par source et par gravité.
#[test]
fn req05_filtres() {
    let mut t = with_test_check("Maison");
    let up = t.upper();
    t.stair(&up, json!({"going": 220}));
    let out = t.run("checks.run", json!({"severity_min": "error"}));
    assert!(!out["findings"].as_array().unwrap().is_empty());
    assert!(out["findings"]
        .as_array()
        .unwrap()
        .iter()
        .all(|f| f["severity"] == "error"));
    let out = t.run("checks.run", json!({"sources": ["test.check"]}));
    assert_eq!(ran(&out), ["test.check"]);
    assert!(out["findings"]
        .as_array()
        .unwrap()
        .iter()
        .all(|f| f["source"] == "test.check"));
    let e = t
        .exec("checks.run", json!({"severity_min": "fatal"}))
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

/// REQ-06 : un contrôle en erreur est signalé, les autres résultats restent.
#[test]
fn req06_controle_en_echec() {
    let mut t = with_test_check("fail on purpose");
    let up = t.upper();
    t.stair(&up, json!({"going": 220}));
    let out = t.run("checks.run", json!({}));
    assert_eq!(
        out["failed_checks"],
        json!([{"source": "test.check", "code": "test_failure"}])
    );
    assert!(!findings(&out, "stair.check").is_empty());
}

/// REQ-07 : statut de la règle citée, lu au référentiel.
#[test]
fn req07_statut_de_la_regle() {
    let mut t = T::new();
    let up = t.upper();
    t.stair(&up, json!({"going": 220, "risers": 10}));
    let out = t.run("checks.run", json!({}));
    let listed = t
        .reg
        .execute("rules.list", json!({}), &mut t.ws)
        .unwrap()
        .output;
    // Hauteur de marche et relation de Blondel : deux règles citées, de statuts qui évoluent
    // avec la relecture du pack ; seul l'accord avec le référentiel est vérifié.
    let mut cited = Vec::new();
    for f in out["findings"].as_array().unwrap() {
        let Some(rule) = f["rule_id"].as_str() else {
            continue;
        };
        let status = listed["rules"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == rule)
            .map(|r| r["status"].clone());
        assert_eq!(Some(f["rule_status"].clone()), status, "{rule}");
        cited.push(rule);
    }
    for rule in ["fr.stairs.riser_height", "fr.stairs.blondel"] {
        assert!(cited.contains(&rule), "{rule} absente : {cited:?}");
    }
}

/// REQ-13 : juridiction sans règle : avertissement `no_regulatory_check` ; filtre par niveau.
#[test]
fn req13_sans_regles_et_niveau() {
    let mut t = T::with(registry(), "Haus", "DE");
    let out = t.run("checks.run", json!({}));
    assert_eq!(out["warnings"][0]["code"], "no_regulatory_check");
    let mut t = T::new();
    // Projet français vide : les règles existent, mais rien ne leur est comparé (#570).
    let out = t.run("checks.run", json!({}));
    assert_eq!(out["warnings"], json!([{"code": "nothing_evaluated"}]));
    let up = t.upper();
    t.stair(&up, json!({"going": 220}));
    let l0 = t.l0.clone();
    let out = t.run("checks.run", json!({"level_id": up}));
    assert!(
        findings(&out, "stair.check").is_empty(),
        "escalier posé sur {l0}"
    );
    let out = t.run("checks.run", json!({"level_id": l0}));
    assert!(!findings(&out, "stair.check").is_empty());
}
