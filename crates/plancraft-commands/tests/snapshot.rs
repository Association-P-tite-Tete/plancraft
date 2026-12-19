//! S17.8 : instantanés de métré comparables (`takeoff.snapshot.*`).

use std::collections::BTreeMap;
use std::io::Read;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use plancraft_commands::{registry, CommandError, Env, IoError, Registry, Workspace};
use serde_json::{json, Value};

/// Environnement de test : horloge réglable, fichiers en mémoire.
struct TestEnv {
    counter: AtomicU64,
    now: AtomicU64,
    files: Mutex<BTreeMap<String, Vec<u8>>>,
}

impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        self.now.load(Ordering::SeqCst) as i64
    }
    fn random_bytes(&self) -> [u8; 10] {
        let mut b = [0u8; 10];
        b[2..].copy_from_slice(&self.counter.fetch_add(1, Ordering::SeqCst).to_be_bytes());
        b
    }
    fn write_file_atomic(&self, path: &str, bytes: &[u8]) -> Result<(), IoError> {
        self.files
            .lock()
            .unwrap()
            .insert(path.to_owned(), bytes.to_vec());
        Ok(())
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
    /// Projet avec une porte posée dans une cloison de 4 m × 2,50 m ; prix au projet : cloison
    /// 34,50 €/m² (TVA 10 %), porte 250 € (TVA 20 %).
    fn new() -> Self {
        let env = Arc::new(TestEnv {
            counter: AtomicU64::new(0),
            // 2026-12-19T10:00:00Z
            now: AtomicU64::new(1_797_674_400_000),
            files: Mutex::default(),
        });
        let reg = registry();
        let mut ws = Workspace::new(env.clone());
        let doc = reg
            .execute("project.new", json!({"name": "Maison"}), &mut ws)
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let level = ws.docs[&doc].project.levels[0].id.to_string();
        let mut t = Self {
            reg,
            ws,
            env,
            doc,
            level,
        };
        let wall = t.partition(0);
        t.ok(
            "door.place",
            json!({"wall_id": wall, "offset": 1000, "width": 830, "height": 2040, "kind": "swing"}),
        );
        t.price("CLO", "m2", 3450, 10, "partition");
        t.price("PORTE", "u", 25000, 20, "door");
        t
    }

    fn price(&mut self, code: &str, unit: &str, cents: i64, vat: i64, category: &str) {
        self.ok(
            "pricebook.set",
            json!({"scope": "project", "code": code, "label": code, "unit": unit,
                   "unit_price_cents": cents, "vat_rate": vat, "category": category}),
        );
    }

    /// Cloison de 4 m × 2,50 m à l'ordonnée `y` ; rend son identifiant.
    fn partition(&mut self, y: i64) -> String {
        let level = self.level.clone();
        self.ok(
            "partition.create",
            json!({"level_id": level, "points": [[0, y], [4000, y]], "closed": false,
                   "height": 2500}),
        )["wall_ids"][0]
            .as_str()
            .unwrap()
            .to_owned()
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

    fn snapshot(&mut self, name: &str) -> String {
        self.ok("takeoff.snapshot.create", json!({"name": name}))["snapshot_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn estimate(&mut self) -> Value {
        self.ok("estimate.build", json!({}))
    }

    fn sum(est: &Value, category: &str, field: &str) -> f64 {
        est["lines"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|l| l["category"] == category)
            .map(|l| l[field].as_f64().unwrap())
            .sum()
    }
}

fn lines(diff: &Value) -> &Vec<Value> {
    diff["lines"].as_array().unwrap()
}

#[test]
fn req01_instantane_date_et_nomme() {
    let mut t = T::new();
    let est = t.estimate();
    let out = t.ok("takeoff.snapshot.create", json!({"name": "Devis signé"}));
    assert_eq!(out["created_at"], "2026-12-19T10:00:00Z");
    assert_eq!(out["lines"], est["lines"].as_array().unwrap().len());
    assert_eq!(out["totals"], est["totals"]);
    let list = t.ok("takeoff.snapshot.list", json!({}));
    let s = &list["snapshots"][0];
    assert_eq!(s["name"], "Devis signé");
    assert_eq!(s["snapshot_id"], out["snapshot_id"]);
    assert_eq!(s["totals"]["ttc_cents"], est["totals"]["ttc_cents"]);
    // Enregistré dans le projet, avec les lignes et leurs prix.
    let p = &t.ws.docs[&t.doc].project;
    assert_eq!(p.takeoff_snapshots.len(), 1);
    let snap = &p.takeoff_snapshots[0];
    assert!(snap
        .lines
        .iter()
        .any(|l| l.code.as_deref() == Some("CLO") && l.unit_price_cents == 3450));
    // Annulable.
    t.ok("history.undo", json!({}));
    assert!(t.ws.docs[&t.doc].project.takeoff_snapshots.is_empty());
}

#[test]
fn req02_instantane_fige() {
    let mut t = T::new();
    let id = t.snapshot("Devis signé");
    let before = t.ws.docs[&t.doc].project.takeoff_snapshots[0].clone();
    t.partition(2000);
    t.price("CLO", "m2", 4000, 10, "partition");
    let after = &t.ws.docs[&t.doc].project.takeoff_snapshots[0];
    assert_eq!(after, &before);
    // Comparer l'instantané avec lui-même : aucun écart.
    let d = t.ok("takeoff.snapshot.diff", json!({"from": id, "to": id}));
    assert!(lines(&d).is_empty());
    assert_eq!(d["totals"]["dht_cents"], 0);
}

#[test]
fn req03_ecart_avec_l_etat_courant() {
    let mut t = T::new();
    let id = t.snapshot("Devis signé");
    let before = t.estimate();
    t.partition(2000);
    let after = t.estimate();
    let dq = T::sum(&after, "partition", "quantity") - T::sum(&before, "partition", "quantity");
    let dcost = T::sum(&after, "partition", "total_ht_cents")
        - T::sum(&before, "partition", "total_ht_cents");
    let d = t.ok("takeoff.snapshot.diff", json!({"from": id}));
    let changed: Vec<&Value> = lines(&d)
        .iter()
        .filter(|l| l["category"] == "partition")
        .collect();
    assert_eq!(changed.len(), 1, "{d:#}");
    let l = changed[0];
    assert_eq!(l["status"], "changed");
    assert_eq!(l["code"], "CLO");
    assert!((l["dq"].as_f64().unwrap() - dq).abs() < 1e-9);
    assert_eq!(l["dcost_cents"].as_f64().unwrap(), dcost);
    // Une cloison de 4 m × 2,50 m = 10 m² par face, à 34,50 € : 345,00 € par face.
    assert_eq!(dq % 10.0, 0.0, "dq = {dq}");
    assert_eq!(
        l["dcost_cents"].as_i64().unwrap(),
        (dq / 10.0) as i64 * 34_500
    );
    // `to` explicite `current` : même résultat.
    let d2 = t.ok(
        "takeoff.snapshot.diff",
        json!({"from": id, "to": "current"}),
    );
    assert_eq!(d2["lines"], d["lines"]);
}

#[test]
fn req04_lignes_ajoutees_et_supprimees() {
    let mut t = T::new();
    let first = t.snapshot("Avant");
    // Sans porte, avec un nouvel ouvrage.
    let door = t.ws.docs[&t.doc].project.levels[0].walls[0].openings[0].id;
    t.ok("opening.delete", json!({"opening_id": door.to_string()}));
    let level = t.level.clone();
    t.ok(
        "takeoff.shape.create",
        json!({"level_id": level, "points": [[0, 0], [2000, 0], [2000, 1000], [0, 1000]],
               "closed": true, "name": "Ragréage", "category": "screed"}),
    );
    let second = t.snapshot("Après");
    let d = t.ok(
        "takeoff.snapshot.diff",
        json!({"from": first, "to": second}),
    );
    let status = |cat: &str| {
        lines(&d)
            .iter()
            .find(|l| l["category"] == cat)
            .map(|l| l["status"].as_str().unwrap().to_owned())
    };
    assert_eq!(status("door").as_deref(), Some("removed"), "{d:#}");
    assert_eq!(status("screed").as_deref(), Some("added"), "{d:#}");
    let removed = lines(&d).iter().find(|l| l["category"] == "door").unwrap();
    assert_eq!(removed["to_quantity"], 0.0);
    assert_eq!(removed["dcost_cents"], -25_000);
}

#[test]
fn req05_ecart_des_totaux_ht_et_ttc() {
    let mut t = T::new();
    let id = t.snapshot("Devis signé");
    let before = t.estimate()["totals"].clone();
    t.partition(2000);
    let after = t.estimate()["totals"].clone();
    let d = t.ok("takeoff.snapshot.diff", json!({"from": id}));
    let dht = after["ht_cents"].as_i64().unwrap() - before["ht_cents"].as_i64().unwrap();
    let dttc = after["ttc_cents"].as_i64().unwrap() - before["ttc_cents"].as_i64().unwrap();
    assert!(dht > 0);
    assert_eq!(d["totals"]["dht_cents"], dht);
    assert_eq!(d["totals"]["dttc_cents"], dttc);
    // TVA à 10 % sur la cloison ajoutée.
    assert_eq!(dttc, dht + dht / 10);
    assert_eq!(d["totals"]["from"], before);
    assert_eq!(d["totals"]["to"], after);
    // L'écart des lignes égale l'écart HT.
    let sum: i64 = lines(&d)
        .iter()
        .map(|l| l["dcost_cents"].as_i64().unwrap())
        .sum();
    assert_eq!(sum, dht);
}

#[test]
fn req06_export_xlsx() {
    let mut t = T::new();
    let id = t.snapshot("Devis signé");
    t.partition(2000);
    let out = t.ok(
        "takeoff.snapshot.diff",
        json!({"from": id, "path": "/tmp/ecarts.xlsx"}),
    );
    assert_eq!(out["path"], "/tmp/ecarts.xlsx");
    let bytes = t.env.files.lock().unwrap()["/tmp/ecarts.xlsx"].clone();
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut wb = String::new();
    z.by_name("xl/workbook.xml")
        .unwrap()
        .read_to_string(&mut wb)
        .unwrap();
    assert!(wb.contains("Comparaison"), "{wb}");
    let mut strings = String::new();
    z.by_name("xl/sharedStrings.xml")
        .map(|mut f| f.read_to_string(&mut strings).unwrap())
        .ok();
    let mut sheet = String::new();
    z.by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    let all = format!("{strings}{sheet}");
    assert!(all.contains("Devis signé"), "{all}");
    assert!(all.contains("Modifiée"), "{all}");
    assert!(sheet.contains("<f>"), "formules d'écart");
    // CSV aussi.
    t.ok(
        "takeoff.snapshot.diff",
        json!({"from": id, "path": "/tmp/ecarts.csv", "format": "csv"}),
    );
    assert!(t.env.files.lock().unwrap().contains_key("/tmp/ecarts.csv"));
}

#[test]
fn req07_nom_deja_pris() {
    let mut t = T::new();
    t.snapshot("Devis signé");
    let e = t
        .run("takeoff.snapshot.create", json!({"name": "Devis signé"}))
        .unwrap_err();
    assert_eq!(e.code, "snapshot_name_taken");
    assert_eq!(t.ws.docs[&t.doc].project.takeoff_snapshots.len(), 1);
}

#[test]
fn suppression_annulable_et_introuvable() {
    let mut t = T::new();
    let id = t.snapshot("Devis signé");
    t.ok("takeoff.snapshot.delete", json!({"snapshot_id": id}));
    assert!(t.ws.docs[&t.doc].project.takeoff_snapshots.is_empty());
    let e = t
        .run("takeoff.snapshot.delete", json!({"snapshot_id": id}))
        .unwrap_err();
    assert_eq!(e.code, "snapshot_not_found");
    let e = t
        .run("takeoff.snapshot.diff", json!({"from": "inconnu"}))
        .unwrap_err();
    assert_eq!(e.code, "snapshot_not_found");
    t.ok("history.undo", json!({}));
    assert_eq!(t.ws.docs[&t.doc].project.takeoff_snapshots.len(), 1);
}

#[test]
fn marge_de_l_instantane_reprise_pour_l_etat_courant() {
    let mut t = T::new();
    let id = t.ok(
        "takeoff.snapshot.create",
        json!({"name": "Avec marge", "margin_pct": 15}),
    )["snapshot_id"]
        .as_str()
        .unwrap()
        .to_owned();
    // Rien n'a changé : aucun écart, la marge de 15 % est reprise.
    let d = t.ok("takeoff.snapshot.diff", json!({"from": id}));
    assert!(lines(&d).is_empty(), "{d:#}");
    assert_eq!(d["totals"]["dttc_cents"], 0);
}
