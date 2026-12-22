//! Tests de la story S21.1 : diagnostics rattachés au projet avec dates de validité (tableau
//! « Vérification », REQ-01 à REQ-07). L'horloge de test est réglable pour vérifier les alertes.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use plancraft_commands::{registry, CommandError, Env, IoError, Registry, Workspace};
use plancraft_model::sha256_hex;
use serde_json::{json, Value};

const DAY_MS: i64 = 86_400_000;
/// 2026-12-07 00:00 UTC.
const T0: i64 = 1_796_601_600_000;

struct TestEnv {
    ids: AtomicU64,
    now: AtomicI64,
    files: Mutex<BTreeMap<String, Vec<u8>>>,
}
impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        self.now.load(Ordering::SeqCst)
    }
    fn random_bytes(&self) -> [u8; 10] {
        let mut b = [0u8; 10];
        b[2..].copy_from_slice(&self.ids.fetch_add(1, Ordering::SeqCst).to_be_bytes());
        b
    }
    fn read_file(&self, path: &str) -> Result<Vec<u8>, IoError> {
        self.files
            .lock()
            .unwrap()
            .get(path)
            .cloned()
            .ok_or_else(|| IoError {
                code: "file_not_found",
                path: path.to_owned(),
                detail: String::new(),
            })
    }
}

fn pdf() -> Vec<u8> {
    b"%PDF-1.7\n1 0 obj << /Type /Catalog >> endobj\ntrailer << /Root 1 0 R >>\n%%EOF\n".to_vec()
}

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    env: Arc<TestEnv>,
    doc: String,
}

impl T {
    fn new() -> Self {
        let env = Arc::new(TestEnv {
            ids: AtomicU64::new(1),
            now: AtomicI64::new(T0),
            files: Mutex::new(BTreeMap::new()),
        });
        env.files
            .lock()
            .unwrap()
            .insert("/rapports/dpe.pdf".into(), pdf());
        env.files
            .lock()
            .unwrap()
            .insert("/rapports/notes.txt".into(), b"texte".to_vec());
        let reg = registry();
        let mut ws = Workspace::new(env.clone());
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
        Self { reg, ws, env, doc }
    }

    /// Règle l'horloge sur une date `AAAA-MM-JJ` (minuit UTC).
    fn set_today(&self, date: &str) {
        let d = |s: &str| -> i64 {
            let (y, m, d): (i64, i64, i64) = (
                s[..4].parse().unwrap(),
                s[5..7].parse().unwrap(),
                s[8..].parse().unwrap(),
            );
            let y = if m <= 2 { y - 1 } else { y };
            let era = y.div_euclid(400);
            let yoe = y - era * 400;
            let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
            era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
        };
        self.env.now.store(d(date) * DAY_MS, Ordering::SeqCst);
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

    fn add(&mut self, input: Value) -> String {
        self.run("diagnostic.add", input)["diagnostic_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn entry(&mut self, id: &str) -> Value {
        let l = self.run("diagnostic.list", json!({}));
        l["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .find(|d| d["id"] == id)
            .cloned()
            .unwrap()
    }
}

/// REQ-01 et REQ-06 : DPE avec son rapport PDF, rangé dans le paquet avec son empreinte.
#[test]
fn req01_req06_ajout_avec_rapport() {
    let mut t = T::new();
    let lot = t.run("lot.create", json!({"number": "1", "kind": "dwelling"}))["lot_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let out = t.run(
        "diagnostic.add",
        json!({"type": "dpe", "date": "2025-03-15", "result": "Classe D, 240 kWh/m².an",
               "lot_id": lot, "file_path": "/rapports/dpe.pdf"}),
    );
    assert_eq!(out["valid_until"], "2035-03-15");
    let hash = sha256_hex(&pdf());
    assert_eq!(out["file"], hash.as_str());
    let d = &t.ws.docs[&t.doc];
    let diag = &d.project.diagnostics[0];
    assert_eq!(diag.kind, plancraft_model::DiagnosticKind::Dpe);
    assert_eq!(diag.date, "2025-03-15");
    assert_eq!(diag.result.as_deref(), Some("Classe D, 240 kWh/m².an"));
    assert_eq!(diag.lot_id.map(|l| l.to_string()), Some(lot.clone()));
    assert_eq!(diag.file.as_deref(), Some(hash.as_str()));
    // REQ-06 : fichier dans le paquet, sous son empreinte.
    assert_eq!(d.project.assets[&hash].media_type, "application/pdf");
    assert_eq!(d.project.assets[&hash].name.as_deref(), Some("dpe.pdf"));
    assert_eq!(d.assets[&hash].as_slice(), pdf().as_slice());
    // Enregistré dans le paquet du projet.
    let bytes = plancraft_model::write_archive(
        &d.project,
        &d.assets,
        &BTreeMap::new(),
        "test",
        plancraft_model::Timestamp("2026-12-07T00:00:00Z".into()),
    );
    let back = plancraft_model::read_archive(&bytes).unwrap();
    assert_eq!(back.project.diagnostics, d.project.diagnostics);
    assert_eq!(back.assets[&hash].as_slice(), pdf().as_slice());
    // Annulation : plus de diagnostic ni de ressource ; rétablissement : les mêmes.
    let before = d.project.diagnostics.clone();
    t.run("history.undo", json!({}));
    assert!(t.ws.docs[&t.doc].project.diagnostics.is_empty());
    assert!(!t.ws.docs[&t.doc].project.assets.contains_key(&hash));
    t.run("history.redo", json!({}));
    assert_eq!(t.ws.docs[&t.doc].project.diagnostics, before);
    assert!(t.ws.docs[&t.doc].project.assets.contains_key(&hash));
}

/// REQ-02 : neuf types proposés, dans le schéma de la commande.
#[test]
fn req02_neuf_types() {
    let t = T::new();
    let schema = t.reg.input_schema("diagnostic.add").unwrap();
    let s = serde_json::to_string(&schema).unwrap();
    let types = [
        "asbestos",
        "lead",
        "termites",
        "electrical",
        "gas",
        "dpe",
        "risks",
        "sanitation",
        "measurement",
    ];
    for ty in types {
        assert!(s.contains(&format!("`{ty}`")), "{ty} absent du schéma");
    }
    assert_eq!(plancraft_model::DiagnosticKind::ALL.len(), 9);
    let mut t = T::new();
    for ty in types {
        t.add(json!({"type": ty, "date": "2026-11-01"}));
    }
    assert_eq!(
        t.run("diagnostic.list", json!({}))["diagnostics"]
            .as_array()
            .unwrap()
            .len(),
        9
    );
}

/// REQ-03 : fin de validité selon la règle, l'usage et le résultat.
#[test]
fn req03_validite() {
    let mut t = T::new();
    // Cas de la story : électricité du 2025-01-10 en vente, fin 2028-01-10.
    let out = t.run(
        "diagnostic.add",
        json!({"type": "electrical", "date": "2025-01-10", "usage": "sale"}),
    );
    assert_eq!(out["valid_until"], "2028-01-10");
    // Location : six ans.
    let out = t.run(
        "diagnostic.add",
        json!({"type": "electrical", "date": "2025-01-10", "usage": "rental"}),
    );
    assert_eq!(out["valid_until"], "2031-01-10");
    // Plomb : un an en vente, sans limite sous les seuils.
    let out = t.run(
        "diagnostic.add",
        json!({"type": "lead", "date": "2026-01-10"}),
    );
    assert_eq!(out["valid_until"], "2027-01-10");
    let id = t.add(json!({"type": "lead", "date": "2020-01-10", "below_threshold": true}));
    let e = t.entry(&id);
    assert_eq!(e["valid_until"], Value::Null);
    assert_eq!(e["status"], "valid");
    assert_eq!(e["note"], "below_threshold");
    // Termites en location : non exigé.
    let id = t.add(json!({"type": "termites", "date": "2026-03-01", "usage": "rental"}));
    assert_eq!(t.entry(&id)["status"], "not_required");
    // Ancien DPE (2019) : fin fixe au 1er janvier 2025, donc expiré.
    let id = t.add(json!({"type": "dpe", "date": "2019-05-02"}));
    let e = t.entry(&id);
    assert_eq!(e["valid_until"], "2025-01-01");
    assert_eq!(e["status"], "expired");
    // Amiante d'avant le 1er avril 2013 en vente : à refaire.
    let id = t.add(json!({"type": "asbestos", "date": "2012-06-01"}));
    let e = t.entry(&id);
    assert_eq!(e["status"], "expired");
    assert_eq!(e["note"], "renew_required");
    // Amiante récent, mesurage : sans terme.
    let id = t.add(json!({"type": "measurement", "date": "2024-06-01"}));
    assert_eq!(t.entry(&id)["status"], "valid");
    // Fin au mois calendaire : 31 août + 6 mois = 28 février.
    let out = t.run(
        "diagnostic.add",
        json!({"type": "termites", "date": "2026-08-31"}),
    );
    assert_eq!(out["valid_until"], "2027-02-28");
    // Pays sans règle : validité inconnue.
    t.run("project.set_locale", json!({"jurisdiction": "none"}));
    let id = t.add(json!({"type": "gas", "date": "2026-01-01"}));
    assert_eq!(t.entry(&id)["status"], "unknown");
}

/// REQ-04 : alerte à moins de 30 jours de la fin, et après la fin ; jamais le jour de la fin.
#[test]
fn req04_alerte() {
    let mut t = T::new();
    // État des risques du 2026-06-27 : fin 2026-12-27, soit 20 jours après le 2026-12-07.
    let id = t.add(json!({"type": "risks", "date": "2026-06-27"}));
    let l = t.run("diagnostic.list", json!({}));
    assert_eq!(l["today"], "2026-12-07");
    assert_eq!(l["diagnostics"][0]["status"], "expiring_soon");
    assert_eq!(l["diagnostics"][0]["days_left"], 20);
    assert_eq!(l["alerts"][0]["diagnostic_id"], id.as_str());
    // 31 jours avant : pas d'alerte ; 30 jours avant : pas encore (moins de 30 jours) ;
    // 29 jours avant : alerte.
    t.set_today("2026-11-26");
    assert_eq!(t.entry(&id)["status"], "valid");
    assert!(t.run("diagnostic.list", json!({}))["alerts"]
        .as_array()
        .unwrap()
        .is_empty());
    t.set_today("2026-11-27");
    assert_eq!(t.entry(&id)["status"], "valid");
    t.set_today("2026-11-28");
    assert_eq!(t.entry(&id)["status"], "expiring_soon");
    // Veille de la fin : encore valable ; jour de la fin : expiré (limite stricte).
    t.set_today("2026-12-26");
    assert_eq!(t.entry(&id)["status"], "expiring_soon");
    assert_eq!(t.entry(&id)["days_left"], 1);
    t.set_today("2026-12-27");
    assert_eq!(t.entry(&id)["status"], "expired");
    assert_eq!(
        t.run("diagnostic.list", json!({}))["alerts"][0]["status"],
        "expired"
    );
}

/// REQ-05 : trois diagnostics, trois statuts ; filtre par lot.
#[test]
fn req05_liste_et_statuts() {
    let mut t = T::new();
    let lot = t.run("lot.create", json!({"number": "2", "kind": "dwelling"}))["lot_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let valid = t.add(json!({"type": "dpe", "date": "2025-01-01", "lot_id": lot}));
    let soon = t.add(json!({"type": "risks", "date": "2026-06-20"}));
    let expired = t.add(json!({"type": "termites", "date": "2026-01-15"}));
    let other = t.run("lot.create", json!({"number": "3", "kind": "dwelling"}))["lot_id"]
        .as_str()
        .unwrap()
        .to_owned();
    t.add(json!({"type": "gas", "date": "2025-01-01", "lot_id": other}));
    assert_eq!(t.entry(&valid)["status"], "valid");
    assert_eq!(t.entry(&soon)["status"], "expiring_soon");
    assert_eq!(t.entry(&expired)["status"], "expired");
    let l = t.run("diagnostic.list", json!({"lot_id": lot}));
    let ids: Vec<&str> = l["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids.len(), 3, "le lot et tout le bien : {ids:?}");
    assert!(ids.contains(&valid.as_str()) && ids.contains(&soon.as_str()));
    for k in ["id", "type", "date", "valid_until", "status"] {
        assert!(l["diagnostics"][0].get(k).is_some(), "{k}");
    }
    assert_eq!(l["alerts"].as_array().unwrap().len(), 2);
}

/// REQ-07 et erreurs : type inconnu, diagnostic, lot ou fichier introuvable, date illisible.
#[test]
fn req07_refus() {
    let mut t = T::new();
    let e = t
        .exec(
            "diagnostic.add",
            json!({"type": "radon", "date": "2026-01-01"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "unknown_diagnostic_type");
    assert!(t.ws.docs[&t.doc].project.diagnostics.is_empty());
    let e = t
        .exec(
            "diagnostic.add",
            json!({"type": "gas", "date": "2026-02-30"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
    let e = t
        .exec(
            "diagnostic.add",
            json!({"type": "gas", "date": "2026-01-01", "file_path": "/rapports/notes.txt"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "unsupported_media_type");
    let e = t
        .exec(
            "diagnostic.add",
            json!({"type": "gas", "date": "2026-01-01", "file_path": "/absent.pdf"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "file_not_found");
    let e = t
        .exec(
            "diagnostic.add",
            json!({"type": "gas", "date": "2026-01-01", "lot_id": "01a24f84-4c00-7000-8000-0000000000ff"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "lot_not_found");
    let missing = "01a24f84-4c00-7000-8000-0000000000fe";
    let e = t
        .exec(
            "diagnostic.update",
            json!({"diagnostic_id": missing, "result": "x"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "diagnostic_not_found");
    let e = t
        .exec("diagnostic.delete", json!({"diagnostic_id": missing}))
        .unwrap_err();
    assert_eq!(e.code, "diagnostic_not_found");
    let id = t.add(json!({"type": "gas", "date": "2026-01-01"}));
    let e = t
        .exec(
            "diagnostic.update",
            json!({"diagnostic_id": id, "type": "radon"}),
        )
        .unwrap_err();
    assert_eq!(e.code, "unknown_diagnostic_type");
}

/// Modification, retrait et annulation ; le rejeu ne relit pas le fichier.
#[test]
fn modification_suppression_annulation() {
    let mut t = T::new();
    let id = t.add(json!({"type": "electrical", "date": "2025-01-10"}));
    t.run(
        "diagnostic.update",
        json!({"diagnostic_id": id, "usage": "rental", "result": "3 anomalies",
               "file_path": "/rapports/dpe.pdf"}),
    );
    let e = t.entry(&id);
    assert_eq!(e["usage"], "rental");
    assert_eq!(e["valid_until"], "2031-01-10");
    assert_eq!(e["result"], "3 anomalies");
    assert_eq!(e["file"], sha256_hex(&pdf()).as_str());
    t.run("history.undo", json!({}));
    let e = t.entry(&id);
    assert_eq!(e["usage"], "sale");
    assert!(e.get("file").is_none());
    // Rétablissement sans le fichier de l'hôte : rejoué depuis la ressource.
    t.env.files.lock().unwrap().clear();
    t.run("history.redo", json!({}));
    assert_eq!(t.entry(&id)["file"], sha256_hex(&pdf()).as_str());
    t.run(
        "diagnostic.update",
        json!({"diagnostic_id": id, "remove_file": true}),
    );
    assert!(t.entry(&id).get("file").is_none());
    t.run("diagnostic.delete", json!({"diagnostic_id": id}));
    assert!(t.ws.docs[&t.doc].project.diagnostics.is_empty());
    t.run("history.undo", json!({}));
    assert_eq!(t.ws.docs[&t.doc].project.diagnostics.len(), 1);
}

/// Vérification de la story : cinq diagnostics d'un lot, l'horloge avance, alertes aux bonnes
/// dates.
#[test]
fn cinq_diagnostics_horloge() {
    let mut t = T::new();
    let lot = t.run("lot.create", json!({"number": "4", "kind": "dwelling"}))["lot_id"]
        .as_str()
        .unwrap()
        .to_owned();
    for (ty, date) in [
        ("risks", "2026-11-01"),
        ("termites", "2026-10-01"),
        ("electrical", "2024-01-15"),
        ("gas", "2024-01-15"),
        ("dpe", "2025-01-01"),
    ] {
        t.add(json!({"type": ty, "date": date, "lot_id": lot}));
    }
    let alerts = |t: &mut T, date: &str| -> Vec<String> {
        t.set_today(date);
        let l = t.run("diagnostic.list", json!({"lot_id": lot}));
        l["alerts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| {
                format!(
                    "{}:{}",
                    a["type"].as_str().unwrap(),
                    a["status"].as_str().unwrap()
                )
            })
            .collect()
    };
    assert!(alerts(&mut t, "2026-12-07").is_empty());
    // Électricité et gaz : fin 2027-01-15.
    let a = alerts(&mut t, "2026-12-20");
    assert!(a.contains(&"electrical:expiring_soon".into()), "{a:?}");
    assert!(a.contains(&"gas:expiring_soon".into()), "{a:?}");
    // Termites : fin 2027-04-01 ; état des risques : fin 2027-05-01.
    let a = alerts(&mut t, "2027-04-05");
    assert!(a.contains(&"termites:expired".into()), "{a:?}");
    assert!(a.contains(&"risks:expiring_soon".into()), "{a:?}");
    assert!(a.contains(&"electrical:expired".into()), "{a:?}");
    assert!(!a.iter().any(|x| x.starts_with("dpe")), "{a:?}");
}
