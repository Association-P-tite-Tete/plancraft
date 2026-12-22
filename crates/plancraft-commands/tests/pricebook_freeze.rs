//! S24.12 : `pricebook.freeze`, figer en une opération les prix utilisés par l'estimation.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use plancraft_commands::{registry, CommandError, Env, IoError, Registry, Workspace};
use serde_json::{json, Value};

/// Environnement de test : stockage de l'application et fichiers en mémoire.
#[derive(Default)]
struct TestEnv {
    counter: AtomicU64,
    data: Mutex<BTreeMap<String, Vec<u8>>>,
}

impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        1_796_651_100_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        let mut b = [0u8; 10];
        b[2..].copy_from_slice(&self.counter.fetch_add(1, Ordering::SeqCst).to_be_bytes());
        b
    }
    fn data_write(&self, key: &str, bytes: &[u8]) -> Result<(), IoError> {
        self.data
            .lock()
            .unwrap()
            .insert(key.to_owned(), bytes.to_vec());
        Ok(())
    }
    fn data_read(&self, key: &str) -> Result<Vec<u8>, IoError> {
        self.data
            .lock()
            .unwrap()
            .get(key)
            .cloned()
            .ok_or_else(|| IoError::unsupported(key))
    }
    fn read_file(&self, path: &str) -> Result<Vec<u8>, IoError> {
        self.data_read(&format!("files/{}", path.trim_start_matches('/')))
    }
}

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    _env: Arc<TestEnv>,
    doc: String,
    level: String,
}

impl T {
    fn new() -> Self {
        let env = Arc::new(TestEnv::default());
        let reg = registry();
        let mut ws = Workspace::new(env.clone());
        let doc = Self::new_doc(&reg, &mut ws);
        let level = ws.docs[&doc].project.levels[0].id.to_string();
        Self {
            reg,
            ws,
            _env: env,
            doc,
            level,
        }
    }

    fn new_doc(reg: &Registry<Workspace>, ws: &mut Workspace) -> String {
        reg.execute("project.new", json!({"name": "Maison"}), ws)
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn run(&mut self, name: &str, mut input: Value) -> Result<Value, CommandError> {
        if input.get("doc").is_none() && input.get("scope") != Some(&json!("user")) {
            input["doc"] = self.doc.clone().into();
        }
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }

    fn ok(&mut self, name: &str, input: Value) -> Value {
        self.run(name, input)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
    }

    /// Cloison de `len` mm, 2,50 m de haut.
    fn partition(&mut self, len: i64) -> String {
        let level = self.level.clone();
        self.ok(
            "partition.create",
            json!({"level_id": level, "points": [[0, 0], [len, 0]], "closed": false,
                   "height": 2500}),
        )["wall_ids"][0]
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn placo(&mut self, scope: &str, cents: i64) -> Value {
        self.ok(
            "pricebook.set",
            json!({"scope": scope, "code": "CLO-BA13", "label": "Placo BA13", "unit": "m2",
                   "unit_price_cents": cents, "vat_rate": 10, "category": "partition"}),
        )
    }
}

fn codes(v: &Value, key: &str) -> Vec<String> {
    v[key]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            c.as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| c["code"].as_str().unwrap().to_owned())
        })
        .collect()
}

fn user_price(t: &mut T, code: &str, cents: i64) {
    t.ok(
        "pricebook.set",
        json!({"scope": "user", "code": code, "label": code, "unit": "u",
               "unit_price_cents": cents, "vat_rate": 20}),
    );
}

fn history_len(t: &mut T) -> usize {
    t.ok("history.list", json!({}))["ops"]
        .as_array()
        .unwrap()
        .len()
}

/// REQ-07 : codes donnés, 4 avec un prix de bibliothèque, 1 sans : 4 copiés datés du jour.
#[test]
fn req07_codes_donnes() {
    let mut t = T::new();
    for (i, c) in ["A1", "A2", "A3", "A4"].iter().enumerate() {
        user_price(&mut t, c, 1000 + i as i64);
    }
    let out = t.ok(
        "pricebook.freeze",
        json!({"codes": ["A1", "A2", "A3", "A4", "SANS"]}),
    );
    assert_eq!(codes(&out, "frozen"), ["A1", "A2", "A3", "A4"]);
    assert_eq!(codes(&out, "skipped"), ["SANS"]);
    assert_eq!(out["frozen"][1]["unit_price_cents"], 1001);
    let day = out["frozen"][0]["copied_on"].as_str().unwrap().to_owned();
    assert_eq!(day.len(), 10);
    let listed = t.ok("pricebook.list", json!({"scope": "project"}));
    let items = listed["items"].as_array().unwrap();
    assert_eq!(items.len(), 4);
    assert!(items.iter().all(|p| p["copied_on"] == day.as_str()));
}

/// REQ-07 : sans `codes`, les codes cités par `estimate.build` ; la ligne passe en prix du projet.
#[test]
fn req07_codes_de_l_estimation() {
    let mut t = T::new();
    t.partition(4000);
    t.placo("user", 2500);
    user_price(&mut t, "INUTILE", 10);
    let before = t.ok("estimate.build", json!({}));
    assert!(before["lines"]
        .as_array()
        .unwrap()
        .iter()
        .any(|l| l["price_source"] == "user"));
    let out = t.ok("pricebook.freeze", json!({}));
    assert_eq!(codes(&out, "frozen"), ["CLO-BA13"]);
    assert!(codes(&out, "skipped").is_empty());
    let after = t.ok("estimate.build", json!({}));
    let priced: Vec<&Value> = after["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["code"] == "CLO-BA13")
        .collect();
    assert!(!priced.is_empty());
    assert!(priced.iter().all(|l| l["price_source"] == "project"));
    // Un prix de bibliothèque changé ensuite ne change pas le prix figé.
    t.placo("user", 9900);
    let later = t.ok("estimate.build", json!({}));
    let line = later["lines"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["code"] == "CLO-BA13")
        .unwrap()
        .clone();
    assert_eq!(line["unit_price_cents"], 2500);
}

/// REQ-08 : une seule entrée d'historique ; l'annulation retire les prix du projet.
#[test]
fn req08_une_operation() {
    let mut t = T::new();
    user_price(&mut t, "A1", 100);
    user_price(&mut t, "A2", 200);
    let n = history_len(&mut t);
    t.ok("pricebook.freeze", json!({"codes": ["A1", "A2"]}));
    assert_eq!(history_len(&mut t), n + 1);
    t.ok("history.undo", json!({}));
    let listed = t.ok("pricebook.list", json!({"scope": "project"}));
    assert_eq!(listed["items"], json!([]));
}

/// Rejouer l'opération rend les prix figés à l'origine, même si la bibliothèque a changé.
#[test]
fn req07_refaire_garde_les_prix_figes() {
    let mut t = T::new();
    user_price(&mut t, "A1", 100);
    t.ok("pricebook.freeze", json!({"codes": ["A1", "X"]}));
    let before = t.ok("pricebook.list", json!({"scope": "project"}));
    t.ok("history.undo", json!({}));
    user_price(&mut t, "A1", 999);
    t.ok("history.redo", json!({}));
    let after = t.ok("pricebook.list", json!({"scope": "project"}));
    assert_eq!(after["items"][0]["unit_price_cents"], 100);
    assert_eq!(after, before);
}

/// REQ-10 : rien à figer : erreur `nothing_to_freeze`, projet et historique inchangés.
#[test]
fn req10_rien_a_figer() {
    let mut t = T::new();
    t.partition(3000);
    let n = history_len(&mut t);
    let e = t.run("pricebook.freeze", json!({})).unwrap_err();
    assert_eq!(e.code, "nothing_to_freeze");
    let e = t
        .run("pricebook.freeze", json!({"codes": ["X"]}))
        .unwrap_err();
    assert_eq!(e.code, "nothing_to_freeze");
    assert_eq!(history_len(&mut t), n);
    let listed = t.ok("pricebook.list", json!({"scope": "project"}));
    assert_eq!(listed["items"], json!([]));
    let e = t
        .run("pricebook.freeze", json!({"doc": "inconnu"}))
        .unwrap_err();
    assert_eq!(e.code, "doc_not_found");
}
