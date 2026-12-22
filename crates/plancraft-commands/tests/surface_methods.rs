//! S23.4 : méthodes de calcul de surfaces par pays (`surface.methods.list`, `surface.report`
//! avec `method`).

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
    fn read_file(&self, path: &str) -> Result<Vec<u8>, plancraft_commands::IoError> {
        std::fs::read(path).map_err(|e| plancraft_commands::IoError {
            code: "file_not_found",
            path: path.to_owned(),
            detail: e.to_string(),
        })
    }
}

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    doc: String,
}

impl T {
    fn new(country: &str, packs: &[String]) -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        for p in packs {
            reg.execute("rules.packs.load", json!({ "path": p }), &mut ws)
                .unwrap();
        }
        let doc = reg
            .execute(
                "project.new",
                json!({"name": "Maison", "country": country}),
                &mut ws,
            )
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let mut t = Self { reg, ws, doc };
        // Pièce de 5 × 4 m au nu intérieur.
        let level = t.ws.docs[&t.doc].project.levels[0].id.to_string();
        t.ok(
            "wall.create",
            json!({"level_id": level, "points": [[-100, -100], [5100, -100], [5100, 4100], [-100, 4100]], "closed": true, "thickness": 200}),
        );
        t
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
}

fn ids(list: &Value) -> Vec<&str> {
    list["methods"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["id"].as_str().unwrap())
        .collect()
}

#[test]
fn req01_methodes_du_pack_france() {
    let mut t = T::new("FR", &[]);
    let list = t.ok("surface.methods.list", json!({}));
    assert_eq!(ids(&list), ["fr.habitable", "fr.carrez", "fr.plancher"]);
    let m = &list["methods"][0];
    assert_eq!(m["default"], true);
    assert_eq!(m["label_key"], "surface-method-fr-habitable");
    assert!(m["reference"].as_str().unwrap().contains("R156-1"));
    assert_eq!(list["methods"][1]["default"], false);
}

#[test]
fn req02_methode_par_defaut_sans_regression() {
    let mut t = T::new("FR", &[]);
    let r = t.ok("surface.report", json!({}));
    assert_eq!(r["method"]["id"], "fr.habitable");
    assert_eq!(r["rule"]["id"], "fr.surface.habitable");
    let explicit = t.ok("surface.report", json!({"method": "fr.habitable"}));
    assert_eq!(r, explicit);
    assert!((r["totals"]["habitable_mm2"].as_f64().unwrap() - 20_000_000.0).abs() < 1.0);
}

#[test]
fn req03_methode_choisie_dans_le_rapport() {
    let mut t = T::new("FR", &[]);
    let r = t.ok("surface.report", json!({"method": "fr.carrez"}));
    assert_eq!(r["method"]["id"], "fr.carrez");
    assert_eq!(r["method"]["label_key"], "surface-method-fr-carrez");
    assert!(r["method"]["reference"]
        .as_str()
        .unwrap()
        .contains("67-223"));
    assert_eq!(r["rule"]["id"], "fr.surface.carrez");
}

#[test]
fn req04_methode_inconnue() {
    let mut t = T::new("FR", &[]);
    let e = t
        .run("surface.report", json!({"method": "ch.sia416"}))
        .unwrap_err();
    assert_eq!(e.code, "unknown_method");
    assert_eq!(e.path, "/method");
    assert_eq!(e.params["method"], "ch.sia416");
}

/// Pack CH fictif écrit à côté des données de test : une méthode décrite par paramètres,
/// sans aucun code propre au pays.
fn ch_pack() -> String {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("s23_4")
        .join("ch");
    std::fs::create_dir_all(&dir).unwrap();
    let src = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../plancraft-rules/tests/data/packs/ch/pack.json"
    );
    let mut pack: Value = serde_json::from_slice(&std::fs::read(src).unwrap()).unwrap();
    pack["domains"] = json!(["surface"]);
    pack["surface_methods"] = json!([{
        "id": "ch.sia416",
        "rule": "sia416",
        "reference": "Norme de test, surface utile principale",
        "default": true
    }]);
    std::fs::write(dir.join("pack.json"), pack.to_string()).unwrap();
    let rules = json!({"rules": [{
        "id": "ch.surface.sia416",
        "country": "CH",
        "domain": "surface",
        "summary": {"fr": "Règle de test : surface utile."},
        "versions": [{
            "valid_from": "2020-01-01",
            "parameters": {
                "min_height": {"value": 1000, "unit": "mm"},
                "excluded": {"value": ["garages"]}
            },
            "source": {"text": "Texte de test", "article": "1", "version": "2020", "url": "https://example.org/test"},
            "status": "unverified"
        }],
        "cases": [{"name": "valeurs", "date": "2026-12-12", "parameters": {"min_height": 1000}}]
    }]});
    std::fs::write(dir.join("surface.json"), rules.to_string()).unwrap();
    dir.to_string_lossy().into_owned()
}

#[test]
fn req05_pays_ajoute_par_un_pack() {
    let mut t = T::new("FR", &[ch_pack()]);
    t.ok("project.set_locale", json!({"jurisdiction": "CH"}));
    let list = t.ok("surface.methods.list", json!({}));
    assert_eq!(ids(&list), ["ch.sia416"]);
    let r = t.ok("surface.report", json!({}));
    assert_eq!(r["method"]["id"], "ch.sia416");
    assert_eq!(r["rule"]["id"], "ch.surface.sia416");
    let e = t
        .run("surface.report", json!({"method": "fr.carrez"}))
        .unwrap_err();
    assert_eq!(e.code, "unknown_method");
}
