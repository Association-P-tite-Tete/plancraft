//! S17.4 : bordereau de prix unitaires et estimation (`pricebook.*`, `estimate.build`).

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use plancraft_commands::estimate::{line_total_cents, vat_cents};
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
    env: Arc<TestEnv>,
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
            env,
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

    fn estimate(&mut self, input: Value) -> Value {
        self.ok("estimate.build", input)
    }
}

fn of<'a>(out: &'a Value, category: &str) -> Vec<&'a Value> {
    out["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["category"] == category)
        .collect()
}

#[test]
fn req01_bordereau() {
    let mut t = T::new();
    let out = t.placo("user", 3200);
    assert_eq!(out["code"], "CLO-BA13");
    let items = t.ok("pricebook.list", json!({"scope": "user"}))["items"].clone();
    assert_eq!(items.as_array().unwrap().len(), 1);
    let p = &items[0];
    assert_eq!(
        (
            p["label"].as_str(),
            p["unit"].as_str(),
            p["unit_price_cents"].as_i64()
        ),
        (Some("Placo BA13"), Some("m2"), Some(3200))
    );
    assert_eq!(p["vat_rate"], 10.0);
    assert_eq!(p["category"], "partition");
    // Filtre par catégorie.
    let none = t.ok(
        "pricebook.list",
        json!({"scope": "user", "category": "door"}),
    );
    assert!(none["items"].as_array().unwrap().is_empty());
    // Nouveau prix incomplet ; taux invalide.
    let e = t
        .run(
            "pricebook.set",
            json!({"scope": "user", "code": "X", "label": "X"}),
        )
        .unwrap_err();
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("invalid_input", "/unit")
    );
    let e = t
        .run(
            "pricebook.set",
            json!({"scope": "user", "code": "CLO-BA13", "vat_rate": 5.555}),
        )
        .unwrap_err();
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("invalid_input", "/vat_rate")
    );
}

#[test]
fn req02_bibliotheque_hors_du_projet() {
    let mut t = T::new();
    t.placo("user", 3200);
    // Rangée dans le stockage de l'application, pas dans le projet.
    assert!(t
        .env
        .data
        .lock()
        .unwrap()
        .contains_key("pricebook/prices.json"));
    assert!(t.ws.docs[&t.doc].project.prices.is_empty());
    // Un nouveau projet la voit, et l'estimation s'en sert.
    let doc2 = T::new_doc(&t.reg, &mut t.ws);
    t.doc = doc2.clone();
    t.level = t.ws.docs[&doc2].project.levels[0].id.to_string();
    t.partition(4400);
    let out = t.estimate(json!({}));
    let l = of(&out, "partition")[0];
    assert_eq!(l["code"], "CLO-BA13");
    assert_eq!(l["price_source"], "user");
    assert!(out["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w["code"] == "price_from_library" && w["price_code"] == "CLO-BA13"));
    // Annulation d'un prix de la bibliothèque : l'inverse remet le bordereau précédent.
    let o = t
        .reg
        .execute(
            "pricebook.set",
            json!({"scope": "user", "code": "CLO-BA13", "unit_price_cents": 9900}),
            &mut t.ws,
        )
        .unwrap();
    let inv = o.inverse.unwrap();
    t.reg.execute(&inv.command, inv.input, &mut t.ws).unwrap();
    let items = t.ok("pricebook.list", json!({"scope": "user"}))["items"].clone();
    assert_eq!(items[0]["unit_price_cents"], 3200);
}

#[test]
fn req03_copie_datee_dans_le_projet() {
    let mut t = T::new();
    t.placo("user", 3200);
    t.partition(4400);
    // Le projet utilise le prix : copie datée.
    let out = t.ok(
        "pricebook.set",
        json!({"scope": "project", "code": "CLO-BA13"}),
    );
    assert_eq!(out["price"]["unit_price_cents"], 3200);
    assert_eq!(out["price"]["copied_on"], "2026-12-07");
    // La bibliothèque passe à 35 € : le projet garde 32 €.
    t.placo("user", 3500);
    let est = t.estimate(json!({}));
    let l = of(&est, "partition")[0];
    assert_eq!(l["unit_price_cents"], 3200);
    assert_eq!(l["price_source"], "project");
    assert!(est["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .all(|w| w["code"] != "price_from_library"));
    // Copie annulable par l'historique du projet.
    t.ok("history.undo", json!({}));
    assert!(t.ws.docs[&t.doc].project.prices.is_empty());
    t.ok("history.redo", json!({}));
    assert_eq!(t.ws.docs[&t.doc].project.prices.len(), 1);
    // Un code inconnu de la bibliothèque n'est pas un prix complet.
    let e = t
        .run(
            "pricebook.set",
            json!({"scope": "project", "code": "INCONNU"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

#[test]
fn req04_ligne_estimee() {
    let mut t = T::new();
    t.placo("project", 3200);
    t.partition(4400);
    let out = t.estimate(json!({}));
    let parts = of(&out, "partition");
    assert!(!parts.is_empty());
    for l in parts {
        assert_eq!(l["quantity"], 11.0);
        assert_eq!(l["unit"], "m2");
        assert_eq!(l["unit_price_cents"], 3200);
        assert_eq!(l["margin_pct"], 0.0);
        assert_eq!(l["total_ht_cents"], 35200);
        assert!(l["line_id"].as_str().unwrap().starts_with("partition:"));
    }
}

#[test]
fn req05_marge_globale_et_par_ligne() {
    let mut t = T::new();
    t.placo("project", 3200);
    t.partition(4400);
    let first = of(&t.estimate(json!({})), "partition")[0]["line_id"].clone();
    let out = t.estimate(json!({
        "margin_pct": 15,
        "overrides": [{"line_id": first, "margin_pct": 20}]
    }));
    let parts = of(&out, "partition");
    let line = parts.iter().find(|l| l["line_id"] == first).unwrap();
    assert_eq!(line["margin_pct"], 20.0);
    assert_eq!(line["total_ht_cents"], 42240);
    for l in parts.iter().filter(|l| l["line_id"] != first) {
        assert_eq!(l["total_ht_cents"], 40480);
    }
    // Marge par lot de travaux, sous la marge de ligne.
    let out = t.estimate(json!({
        "margin_pct": 15,
        "overrides": [{"trade": "drywall", "margin_pct": 10}, {"line_id": first, "margin_pct": 20}]
    }));
    let parts = of(&out, "partition");
    assert_eq!(
        parts.iter().find(|l| l["line_id"] == first).unwrap()["total_ht_cents"],
        42240
    );
    for l in parts.iter().filter(|l| l["line_id"] != first) {
        assert_eq!(l["total_ht_cents"], 38720);
    }
    // Réglage sans cible refusé.
    let e = t
        .run("estimate.build", json!({"overrides": [{"margin_pct": 5}]}))
        .unwrap_err();
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("invalid_input", "/overrides/0")
    );
}

#[test]
fn req06_totaux_ht_tva_ttc() {
    let mut t = T::new();
    t.placo("project", 3200);
    let wall = t.partition(4400);
    t.ok(
        "door.place",
        json!({"wall_id": wall, "offset": 1000, "width": 830, "height": 2040, "kind": "swing"}),
    );
    t.ok(
        "pricebook.set",
        json!({"scope": "project", "code": "PORTE", "label": "Bloc-porte", "unit": "u",
               "unit_price_cents": 25000, "vat_rate": 20, "category": "door"}),
    );
    let out = t.estimate(json!({"group_by": ["trade", "phase"]}));
    let lines = out["lines"].as_array().unwrap();
    let ht = |rate: f64| -> i64 {
        lines
            .iter()
            .filter(|l| l["vat_rate"] == rate && l["code"].is_string())
            .map(|l| l["total_ht_cents"].as_i64().unwrap())
            .sum()
    };
    let (ht10, ht20) = (ht(10.0), ht(20.0));
    assert_eq!(ht20, 25000);
    assert!(ht10 > 0);
    let totals = &out["totals"];
    let rates = totals["vat_by_rate"].as_array().unwrap();
    let r10 = rates.iter().find(|r| r["vat_rate"] == 10.0).unwrap();
    let r20 = rates.iter().find(|r| r["vat_rate"] == 20.0).unwrap();
    assert_eq!(r10["base_ht_cents"], ht10);
    assert_eq!(r10["vat_cents"], (ht10 + 5) / 10);
    assert_eq!(r20["vat_cents"], 5000);
    let all_ht: i64 = lines
        .iter()
        .map(|l| l["total_ht_cents"].as_i64().unwrap())
        .sum();
    assert_eq!(totals["ht_cents"], all_ht);
    let vat: i64 = rates.iter().map(|r| r["vat_cents"].as_i64().unwrap()).sum();
    assert_eq!(totals["ttc_cents"], all_ht + vat);
    // Totaux par lot de travaux et phase : la menuiserie neuve seule.
    let groups = out["groups"].as_array().unwrap();
    let joinery = groups
        .iter()
        .find(|g| g["group"]["trade"] == "joinery" && g["group"]["phase"] == "new")
        .unwrap();
    assert_eq!(joinery["totals"]["ht_cents"], 25000);
    assert_eq!(joinery["totals"]["ttc_cents"], 30000);
    let sum: i64 = groups
        .iter()
        .map(|g| g["totals"]["ht_cents"].as_i64().unwrap())
        .sum();
    assert_eq!(sum, all_ht);
    // Arrondi de la TVA au centime : 0,05 € à 5,5 % → 0,00 € ; 0,10 € → 0,01 €.
    assert_eq!(vat_cents(5, 550), 0);
    assert_eq!(vat_cents(10, 550), 1);
}

#[test]
fn req07_prix_manquant() {
    let mut t = T::new();
    t.partition(4400);
    let out = t.estimate(json!({}));
    let l = of(&out, "partition")[0];
    assert_eq!(l["total_ht_cents"], 0);
    assert!(l.get("code").is_none());
    assert!(out["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w["code"] == "price_missing" && w["line_id"] == l["line_id"]));
    assert_eq!(out["totals"]["ht_cents"], 0);
    // Code demandé inconnu.
    let id = l["line_id"].clone();
    let out = t.estimate(json!({"overrides": [{"line_id": id, "code": "NOPE"}]}));
    assert!(out["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w["code"] == "price_not_found" && w["price_code"] == "NOPE"));
}

#[test]
fn req08_unites_incompatibles() {
    let mut t = T::new();
    // Prix en m² sur les plinthes, métrées en ml.
    let e = t
        .run(
            "pricebook.set",
            json!({"scope": "user", "code": "PLI", "label": "Plinthe", "unit": "m2",
                   "unit_price_cents": 800, "vat_rate": 10, "category": "skirting"}),
        )
        .unwrap_err();
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("unit_mismatch", "/unit")
    );
    assert_eq!(e.params["takeoff_unit"], "ml");
    // Prix demandé pour une ligne d'une autre unité : ligne à zéro, avertissement.
    t.ok(
        "pricebook.set",
        json!({"scope": "project", "code": "PLI", "label": "Plinthe", "unit": "ml",
               "unit_price_cents": 800, "vat_rate": 10}),
    );
    t.partition(4400);
    let id = of(&t.estimate(json!({})), "partition")[0]["line_id"].clone();
    let out = t.estimate(json!({"overrides": [{"line_id": id, "code": "PLI"}]}));
    let l = of(&out, "partition")
        .into_iter()
        .find(|l| l["line_id"] == id)
        .unwrap();
    assert_eq!(l["total_ht_cents"], 0);
    assert!(out["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w["code"] == "unit_mismatch" && w["line_id"] == id));
}

#[test]
fn req09_import_csv() {
    let mut t = T::new();
    let mut csv = String::from("code;libellé;unité;prix_ht;tva;catégorie\n");
    for i in 1..=50 {
        match i {
            17 => csv.push_str("P17;Prix 17;kg;12,00;20;\n"),
            33 => csv.push_str("P33;Prix 33;m2;douze;20;\n"),
            _ => csv.push_str(&format!("P{i:02};\"Prix; {i}\";m²;{i},50 €;5,5 %;\n")),
        }
    }
    t.env.data_write("files/prix.csv", csv.as_bytes()).unwrap();
    let out = t.ok(
        "pricebook.import",
        json!({"scope": "user", "path": "/prix.csv"}),
    );
    assert_eq!(out["created"], 48);
    assert_eq!(out["updated"], 0);
    assert_eq!(
        out["rejected"],
        json!([{"line": 18, "code": "invalid_unit"}, {"line": 34, "code": "invalid_price"}])
    );
    let items = t.ok("pricebook.list", json!({"scope": "user"}))["items"].clone();
    let p = items
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["code"] == "P05")
        .unwrap()
        .clone();
    assert_eq!(p["label"], "Prix; 5");
    assert_eq!(p["unit_price_cents"], 550);
    assert_eq!(p["vat_rate"], 5.5);
    // Réimport : mise à jour par code, dans le projet avec la date ; annulable.
    let out = t.ok(
        "pricebook.import",
        json!({"scope": "project",
               "content": "code,label,unit,unit_price,vat_rate\nP05,Prix 5,m2,6.00,10\n"}),
    );
    assert_eq!(
        (out["created"].as_i64(), out["updated"].as_i64()),
        (Some(1), Some(0))
    );
    assert_eq!(
        t.ws.docs[&t.doc].project.prices[0].copied_on.as_deref(),
        Some("2026-12-07")
    );
    t.ok("history.undo", json!({}));
    assert!(t.ws.docs[&t.doc].project.prices.is_empty());
    // En-tête sans colonne de prix.
    let e = t
        .run(
            "pricebook.import",
            json!({"scope": "user", "content": "code;label;unit;vat_rate\nA;B;u;20\n"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_csv");
    // Prix lié à une catégorie d'une autre unité : refusé à l'import.
    let out = t.ok(
        "pricebook.import",
        json!({"scope": "user",
               "content": "code;label;unit;unit_price;vat_rate;category\nPLI;Plinthe;m2;8;10;skirting\n"}),
    );
    assert_eq!(
        out["rejected"],
        json!([{"line": 2, "code": "unit_mismatch"}])
    );
}

#[test]
fn req10_calcul_en_centimes() {
    // 3,333 m² × 10,00 € = 33,33 €.
    assert_eq!(line_total_cents(3.333, 1000, 0), 3333);
    // Marge appliquée avant l'arrondi de la ligne : 11 × 32 € × 1,20 = 422,40 €.
    assert_eq!(line_total_cents(11.0, 3200, 2000), 42240);
    // 1,005 m² × 1,00 € = 1,005 → 1,01 € (moitié vers le haut).
    assert_eq!(line_total_cents(1.005, 100, 0), 101);
    // 3 u × 0,33 € × 1,155 = 1,14345 → 1,14 €.
    assert_eq!(line_total_cents(3.0, 33, 1550), 114);
}

#[test]
fn req11_mise_a_jour_avec_le_metre() {
    let mut t = T::new();
    t.placo("project", 3200);
    let wall = t.partition(4400);
    let before = t.estimate(json!({}))["totals"]["ht_cents"]
        .as_i64()
        .unwrap();
    t.ok("wall.update", json!({"wall_id": wall, "end": [6000, 0]}));
    let out = t.estimate(json!({}));
    let l = of(&out, "partition")[0];
    assert_eq!(l["quantity"], 15.0);
    assert_eq!(l["total_ht_cents"], 48000);
    assert!(out["totals"]["ht_cents"].as_i64().unwrap() > before);
}
