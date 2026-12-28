//! Tests de la story S01.3 : historique d'opérations, annuler, rétablir, groupes, rejeu.

use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use base64::Engine;
use plancraft_commands::{
    i18n, registry, CommandError, CommandInfo, Done, Env, Inverse, IoError, Mutation, Origin,
    Registry, Workspace,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Horloge qui avance d'une seconde par lecture, fichiers et blocs d'historique en mémoire.
#[derive(Default)]
struct MemEnv {
    tick: AtomicU64,
    files: Mutex<HashMap<String, Vec<u8>>>,
    spilled: Mutex<HashMap<String, Vec<u8>>>,
}
impl Env for MemEnv {
    fn now_millis(&self) -> i64 {
        1_796_651_100_000 + 1000 * self.tick.fetch_add(1, Ordering::SeqCst) as i64
    }
    fn random_bytes(&self) -> [u8; 10] {
        let mut b = [0u8; 10];
        b[2..].copy_from_slice(&self.tick.fetch_add(1, Ordering::SeqCst).to_be_bytes());
        b
    }
    fn read_file(&self, path: &str) -> Result<Vec<u8>, IoError> {
        self.files
            .lock()
            .unwrap()
            .get(path)
            .cloned()
            .ok_or_else(|| IoError::unsupported(path))
    }
    fn write_file_atomic(&self, path: &str, bytes: &[u8]) -> Result<(), IoError> {
        self.files
            .lock()
            .unwrap()
            .insert(path.to_owned(), bytes.to_vec());
        Ok(())
    }
    fn spill_write(&self, key: &str, bytes: &[u8]) -> Result<(), IoError> {
        self.spilled
            .lock()
            .unwrap()
            .insert(key.to_owned(), bytes.to_vec());
        Ok(())
    }
    fn spill_read(&self, key: &str) -> Result<Vec<u8>, IoError> {
        self.spilled
            .lock()
            .unwrap()
            .get(key)
            .cloned()
            .ok_or_else(|| IoError::unsupported(key))
    }
}

// --- test.counter.add : compteur du projet, dans ses extensions -------------------------------

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct AddIn {
    doc: String,
    n: i64,
}
#[derive(Serialize, JsonSchema)]
struct AddOut {
    counter: i64,
}
struct CounterAdd;
impl CommandInfo for CounterAdd {
    type Input = AddIn;
    type Output = AddOut;
    const NAME: &'static str = "test.counter.add";
    const SUMMARY_KEY: &'static str = "test-counter-add-summary";
}
impl Mutation<Workspace> for CounterAdd {
    fn run(&self, input: AddIn, ws: &mut Workspace) -> Result<Done<AddOut>, CommandError> {
        let ext = &mut ws.doc_mut(&input.doc)?.project.extensions;
        let counter = ext.get("test.counter").and_then(Value::as_i64).unwrap_or(0) + input.n;
        // Compteur nul : clé retirée, pour que tout annuler rende le projet d'origine.
        if counter == 0 {
            ext.remove("test.counter");
        } else {
            ext.insert("test.counter".into(), counter.into());
        }
        Ok(Done {
            output: AddOut { counter },
            inverse: Inverse::new(
                Self::NAME,
                AddIn {
                    doc: input.doc,
                    n: -input.n,
                },
            ),
        })
    }
}

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    doc: String,
}

impl T {
    fn new() -> Self {
        Self::with_limit(plancraft_commands::history::DEFAULT_HISTORY_LIMIT)
    }
    fn with_limit(limit: usize) -> Self {
        let mut reg = registry();
        reg.register_mutation(CounterAdd).unwrap();
        let mut ws = Workspace::new(Arc::new(MemEnv::default()));
        ws.history_limit = limit;
        let doc = reg
            .execute("project.new", json!({"name": "Essai"}), &mut ws)
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        Self { reg, ws, doc }
    }
    fn run(&mut self, name: &str, input: Value) -> Value {
        self.reg
            .execute(name, input, &mut self.ws)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
            .output
    }
    fn err(&mut self, name: &str, input: Value) -> CommandError {
        self.reg.execute(name, input, &mut self.ws).unwrap_err()
    }
    fn add(&mut self, n: i64) {
        let doc = self.doc.clone();
        self.run("test.counter.add", json!({"doc": doc, "n": n}));
    }
    fn undo(&mut self) -> Result<Value, CommandError> {
        let doc = self.doc.clone();
        self.reg
            .execute("history.undo", json!({ "doc": doc }), &mut self.ws)
            .map(|o| o.output)
    }
    fn redo(&mut self) -> Result<Value, CommandError> {
        let doc = self.doc.clone();
        self.reg
            .execute("history.redo", json!({ "doc": doc }), &mut self.ws)
            .map(|o| o.output)
    }
    fn counter(&self) -> i64 {
        counter_of(&self.ws, &self.doc)
    }
    fn list(&mut self) -> Value {
        let doc = self.doc.clone();
        self.run("history.list", json!({ "doc": doc }))
    }
}

fn counter_of(ws: &Workspace, doc: &str) -> i64 {
    ws.docs[doc]
        .project
        .extensions
        .get("test.counter")
        .and_then(Value::as_i64)
        .unwrap_or(0)
}

#[test]
fn req01_enregistrement() {
    let mut t = T::new();
    t.add(2);
    let ops = t.list()["ops"].as_array().unwrap().clone();
    assert_eq!(ops.len(), 1);
    assert_eq!(ops[0]["command"], "test.counter.add");
    let h = &t.ws.docs[&t.doc].history;
    let op = &h.ops(t.ws.env()).unwrap()[0];
    assert_eq!(op.input["n"], 2);
    assert_eq!(op.inverse.command, "test.counter.add");
    assert_eq!(op.inverse.input["n"], -2);
}

#[test]
fn req02_req03_annuler_retablir() {
    let mut t = T::new();
    t.add(2);
    let op_id = t.list()["ops"][0]["op_id"].clone();
    assert_eq!(t.undo().unwrap(), json!({ "undone": [op_id] }));
    assert_eq!(t.counter(), 0);
    assert_eq!(t.list()["ops"][0]["undone"], true);
    assert_eq!(t.redo().unwrap(), json!({ "redone": op_id }));
    assert_eq!(t.counter(), 2);
    assert_eq!(t.list()["ops"][0]["undone"], false);
}

#[test]
fn req04_branche_coupee() {
    let mut t = T::new();
    t.add(2);
    t.undo().unwrap();
    t.add(5);
    assert_eq!(t.redo().unwrap_err().code, "nothing_to_redo");
    assert_eq!(t.counter(), 5);
    assert_eq!(t.list()["total"], 1);
}

#[test]
fn req05_rien_a_annuler() {
    let mut t = T::new();
    let e = t.undo().unwrap_err();
    assert_eq!(e.code, "nothing_to_undo");
    assert_eq!(e.message_key, "error-nothing-to-undo");
    assert!(i18n::has_key("fr", &e.message_key));
}

#[test]
fn req06_groupe() {
    let mut t = T::new();
    t.add(1);
    let doc = t.doc.clone();
    t.run(
        "history.begin_group",
        json!({"doc": doc, "label": "tracer 3 murs"}),
    );
    t.add(10);
    t.add(20);
    t.add(30);
    t.run("history.end_group", json!({ "doc": doc }));
    assert_eq!(t.counter(), 61);
    t.undo().unwrap();
    assert_eq!(t.counter(), 1, "le groupe entier est annulé");
    t.redo().unwrap();
    assert_eq!(t.counter(), 61, "le groupe entier est rétabli");
    let ops = t.list()["ops"].as_array().unwrap().clone();
    assert_eq!(ops[1]["group"]["label"], "tracer 3 murs");
    assert!(ops[0].get("group").is_none());
    assert_eq!(
        t.err("history.end_group", json!({ "doc": doc })).code,
        "no_open_group"
    );
    // Groupes imbriqués : un seul groupe, fermé au dernier end_group.
    t.run("history.begin_group", json!({"doc": doc, "label": "a"}));
    t.run("history.begin_group", json!({"doc": doc, "label": "b"}));
    t.add(100);
    t.run("history.end_group", json!({ "doc": doc }));
    t.add(200);
    t.run("history.end_group", json!({ "doc": doc }));
    t.add(400);
    t.undo().unwrap();
    assert_eq!(t.counter(), 361);
    t.undo().unwrap();
    assert_eq!(t.counter(), 61);
}

#[test]
fn req07_lecture_seule_exclue() {
    let mut t = T::new();
    t.add(1);
    let before = t.ws.docs[&t.doc].history.clone();
    t.run("command.list", json!({}));
    t.list();
    let doc = t.doc.clone();
    t.run("project.save", json!({"doc": doc, "path": "a.plancraft"}));
    assert_eq!(t.ws.docs[&t.doc].history, before);
}

fn archive_entries(bytes: &[u8]) -> HashMap<String, Vec<u8>> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = HashMap::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let mut buf = Vec::new();
        f.read_to_end(&mut buf).unwrap();
        out.insert(f.name().unwrap().into_owned(), buf);
    }
    out
}

#[test]
fn req08_persistance() {
    let mut t = T::new();
    t.add(1);
    t.add(2);
    t.add(3);
    t.undo().unwrap();
    let doc = t.doc.clone();
    t.run("project.save", json!({"doc": doc, "path": "p.plancraft"}));
    let bytes = t.ws.env().read_file("p.plancraft").unwrap();
    let entries = archive_entries(&bytes);
    let jsonl = String::from_utf8(entries["history.jsonl"].clone()).unwrap();
    let lines: Vec<Value> = jsonl
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lines.len(), 3, "une ligne par opération");
    assert_eq!(lines[2]["undone"], true);
    assert!(entries.contains_key("history-base.json"));

    // Réouverture : même historique, annuler et rétablir continuent de marcher.
    let reopened = t.run("project.open", json!({"path": "p.plancraft"}))["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    let list = t.run("history.list", json!({ "doc": reopened }));
    assert_eq!(list["total"], 3);
    assert_eq!(list["ops"][2]["undone"], true);
    t.doc = reopened;
    assert_eq!(t.counter(), 3);
    t.redo().unwrap();
    assert_eq!(t.counter(), 6);
    t.undo().unwrap();
    t.undo().unwrap();
    t.undo().unwrap();
    assert_eq!(t.counter(), 0);
}

#[test]
fn historique_illisible_refuse() {
    let mut t = T::new();
    t.add(1);
    t.undo().unwrap();
    t.add(2);
    let doc = t.doc.clone();
    t.run("project.save", json!({"doc": doc, "path": "p.plancraft"}));
    let bytes = t.ws.env().read_file("p.plancraft").unwrap();
    let entries = archive_entries(&bytes);
    // Ligne appliquée après une ligne annulée : incohérent.
    let mut op: Value = serde_json::from_slice(&entries["history.jsonl"]).unwrap();
    op["undone"] = true.into();
    let mut bad = serde_json::to_vec(&op).unwrap();
    bad.push(b'\n');
    op["undone"] = false.into();
    bad.extend(serde_json::to_vec(&op).unwrap());
    let project = t.ws.docs[&doc].project.clone();
    let base = plancraft_model::read_project(&entries["history-base.json"]).unwrap();
    let mut extra = std::collections::BTreeMap::new();
    extra.insert(
        "history-base.json".to_owned(),
        plancraft_model::write_project(&base),
    );
    extra.insert("history.jsonl".to_owned(), bad);
    let archive =
        plancraft_model::write_archive(&project, &Default::default(), &extra, "t", t.ws.now());
    t.ws.env()
        .write_file_atomic("bad.plancraft", &archive)
        .unwrap();
    let e = t.err("project.open", json!({"path": "bad.plancraft"}));
    assert_eq!(e.code, "file_corrupted");
}

/// Générateur pseudo-aléatoire déterministe (pas de dépendance de test en plus).
struct Lcg(u64);
impl Lcg {
    fn next(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % n
    }
}

/// Exécute `steps` commandes aléatoires : compteurs, ressources, annuler, rétablir, groupes.
fn random_steps(t: &mut T, seed: u64, steps: usize) {
    let mut rng = Lcg(seed);
    let doc = t.doc.clone();
    let mut assets: Vec<String> = Vec::new();
    let mut open = 0;
    for _ in 0..steps {
        match rng.next(8) {
            0..=2 => t.add(rng.next(100) as i64 - 50),
            3 => {
                let bytes = format!("ressource {}", rng.next(5)).into_bytes();
                let out = t.run(
                    "asset.add",
                    json!({
                        "doc": doc,
                        "media_type": "image/svg+xml",
                        "base64": base64::engine::general_purpose::STANDARD.encode(bytes),
                    }),
                );
                assets.push(out["asset_id"].as_str().unwrap().to_owned());
            }
            4 => {
                let _ = t.undo();
            }
            5 => {
                let _ = t.redo();
            }
            6 if !assets.is_empty() => {
                let id = assets[rng.next(assets.len() as u64) as usize].clone();
                let _ = t.reg.execute(
                    "asset.remove",
                    json!({"doc": doc, "asset_id": id}),
                    &mut t.ws,
                );
            }
            _ if open > 0 => {
                t.run("history.end_group", json!({ "doc": doc }));
                open -= 1;
            }
            _ => {
                t.run("history.begin_group", json!({"doc": doc, "label": "lot"}));
                open += 1;
            }
        }
    }
    for _ in 0..open {
        t.run("history.end_group", json!({ "doc": doc }));
    }
}

#[test]
fn req09_rejeu_egal_au_modele_enregistre() {
    for seed in 1..=20 {
        let mut t = T::new();
        random_steps(&mut t, seed, 50);
        let doc = t.doc.clone();
        t.run("project.save", json!({"doc": doc, "path": "r.plancraft"}));
        let reopened = t.run("project.open", json!({"path": "r.plancraft"}))["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        let replayed = t.run("history.replay", json!({ "doc": reopened }))["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        assert_eq!(
            t.ws.docs[&replayed].project, t.ws.docs[&doc].project,
            "graine {seed}"
        );
        // L'historique rejoué peut à son tour être tout annulé.
        t.doc = replayed;
        while t.undo().is_ok() {}
        assert_eq!(&t.ws.docs[&t.doc].project, t.ws.docs[&t.doc].history.base());
    }
}

#[test]
fn rejeu_jusqu_a_une_operation() {
    let mut t = T::new();
    t.add(1);
    t.add(2);
    t.add(4);
    let list = t.list();
    let second = list["ops"][1]["op_id"].clone();
    let doc = t.doc.clone();
    let replayed = t.run("history.replay", json!({"doc": doc, "until": second}))["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(counter_of(&t.ws, &replayed), 3);
    let e = t.err("history.replay", json!({"doc": doc, "until": "inconnue"}));
    assert_eq!(e.code, "replay_failed");
    assert_eq!(e.params["cause"], "op_not_found");
}

#[test]
fn rejeu_en_echec_nomme_l_operation() {
    let mut t = T::new();
    let doc = t.doc.clone();
    let id = t.run(
        "asset.add",
        json!({"doc": doc, "media_type": "image/svg+xml", "base64": "aGVsbG8="}),
    )["asset_id"]
        .clone();
    let op_id = t.list()["ops"][0]["op_id"].clone();
    // Contenu de la ressource perdu (ex. retiré puis archive enregistrée sans lui).
    t.ws.doc_mut(&doc).unwrap().assets.clear();
    let e = t.err("history.replay", json!({ "doc": doc }));
    assert_eq!(e.code, "replay_failed");
    assert_eq!(e.params["op_id"], op_id);
    assert_eq!(e.params["cause"], "asset_not_found");
    assert!(id.is_string());
    assert_eq!(t.ws.docs.len(), 1, "aucun document créé après un échec");
}

#[test]
fn propriete_tout_annuler_rend_le_projet_initial() {
    for seed in 100..120 {
        let mut t = T::new();
        let initial = t.ws.docs[&t.doc].project.clone();
        random_steps(&mut t, seed, 60);
        while t.undo().is_ok() {}
        assert_eq!(t.ws.docs[&t.doc].project, initial, "graine {seed}");
    }
}

#[test]
fn req10_liste() {
    let mut t = T::new();
    t.add(1);
    t.add(2);
    t.undo().unwrap();
    let list = t.list();
    let op = &list["ops"][0];
    for field in ["op_id", "at", "command", "origin", "undone"] {
        assert!(op.get(field).is_some(), "champ {field}");
    }
    assert_eq!(op["origin"], "ui");
    assert_ne!(list["ops"][0]["at"], list["ops"][1]["at"]);
    assert_eq!(list["ops"][1]["undone"], true);
    let doc = t.doc.clone();
    let page = t.run("history.list", json!({"doc": doc, "offset": 1, "limit": 5}));
    assert_eq!(page["ops"].as_array().unwrap().len(), 1);
    assert_eq!(page["total"], 2);
}

#[test]
fn req11_origine() {
    let mut t = T::new();
    let doc = t.doc.clone();
    for origin in [Origin::Cli, Origin::Mcp] {
        t.reg
            .execute_from(
                "test.counter.add",
                json!({"doc": doc, "n": 1}),
                &mut t.ws,
                origin,
            )
            .unwrap();
    }
    let list = t.list();
    assert_eq!(list["ops"][0]["origin"], "cli");
    assert_eq!(list["ops"][1]["origin"], "mcp");
    // Annuler ou rétablir n'ajoute pas d'opération.
    t.undo().unwrap();
    t.redo().unwrap();
    assert_eq!(t.list()["total"], 2);
}

#[test]
fn req12_limite_memoire() {
    let mut t = T::with_limit(100);
    for _ in 0..150 {
        t.add(1);
    }
    let h = &t.ws.docs[&t.doc].history;
    assert!(h.in_memory() <= 100, "en mémoire : {}", h.in_memory());
    assert_eq!(h.len(), 150);
    assert_eq!(t.list()["total"], 150);
    for _ in 0..150 {
        t.undo().unwrap();
    }
    assert_eq!(t.counter(), 0);
    assert_eq!(t.undo().unwrap_err().code, "nothing_to_undo");
    for _ in 0..150 {
        t.redo().unwrap();
    }
    assert_eq!(t.counter(), 150);
    // L'archive contient aussi les opérations sorties de la mémoire.
    let doc = t.doc.clone();
    t.run("project.save", json!({"doc": doc, "path": "l.plancraft"}));
    let bytes = t.ws.env().read_file("l.plancraft").unwrap();
    let jsonl = archive_entries(&bytes)["history.jsonl"].clone();
    assert_eq!(jsonl.iter().filter(|b| **b == b'\n').count(), 150);
}

/// Deux projets aux mêmes identifiants d'opération gardent chacun leur historique mis de côté.
#[test]
fn historiques_mis_de_cote_separes() {
    let mut t = T::with_limit(10);
    for _ in 0..8 {
        t.add(1);
    }
    let first = t.doc.clone();
    t.run("project.save", json!({"doc": first, "path": "a.plancraft"}));
    let bytes = t.ws.env().read_file("a.plancraft").unwrap();
    let mut a = plancraft_model::read_archive(&bytes).unwrap();
    let jsonl = String::from_utf8(a.extra["history.jsonl"].clone()).unwrap();
    assert!(jsonl.contains("\"n\":1"), "{jsonl}");
    let jsonl = jsonl.replace("\"n\":1", "\"n\":7");
    a.extra.insert("history.jsonl".into(), jsonl.into());
    let bytes = plancraft_model::write_archive(&a.project, &a.assets, &a.extra, "t", t.ws.now());
    t.ws.env().write_file_atomic("b.plancraft", &bytes).unwrap();
    for _ in 0..8 {
        t.add(1);
    }
    let second = t.run("project.open", json!({"path": "b.plancraft"}))["doc"].clone();
    t.doc = second.as_str().unwrap().to_owned();
    for _ in 0..8 {
        t.add(1);
    }
    let ops = t.ws.docs[&first].history.ops(t.ws.env()).unwrap();
    assert_eq!(ops.len(), 16);
    assert!(ops.iter().all(|o| o.input["n"] == 1));
}

#[test]
fn limite_sans_disque_garde_en_memoire() {
    /// Hôte sans stockage annexe (navigateur) : l'historique reste entier en mémoire.
    struct NoSpill(AtomicU64);
    impl Env for NoSpill {
        fn now_millis(&self) -> i64 {
            0
        }
        fn random_bytes(&self) -> [u8; 10] {
            let mut b = [0u8; 10];
            b[2..].copy_from_slice(&self.0.fetch_add(1, Ordering::SeqCst).to_be_bytes());
            b
        }
    }
    let mut reg = registry();
    reg.register_mutation(CounterAdd).unwrap();
    let mut ws = Workspace::new(Arc::new(NoSpill(AtomicU64::new(0))));
    ws.history_limit = 10;
    let doc = reg
        .execute("project.new", json!({"name": "x"}), &mut ws)
        .unwrap()
        .output["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    for _ in 0..30 {
        reg.execute("test.counter.add", json!({"doc": doc, "n": 1}), &mut ws)
            .unwrap();
    }
    assert_eq!(ws.docs[&doc].history.in_memory(), 30);
    for _ in 0..30 {
        reg.execute("history.undo", json!({ "doc": doc }), &mut ws)
            .unwrap();
    }
    assert_eq!(counter_of(&ws, &doc), 0);
}

#[test]
fn ressource_annulee_puis_retablie() {
    let mut t = T::new();
    let doc = t.doc.clone();
    let id = t.run(
        "asset.add",
        json!({"doc": doc, "media_type": "image/svg+xml", "base64": "aGVsbG8="}),
    )["asset_id"]
        .as_str()
        .unwrap()
        .to_owned();
    // L'historique garde l'empreinte, pas le contenu.
    let op = t.ws.docs[&doc].history.ops(t.ws.env()).unwrap()[0].clone();
    assert_eq!(op.input["blob"], id.as_str());
    assert!(op.input.get("base64").is_none());
    t.undo().unwrap();
    assert!(t.ws.docs[&doc].project.assets.is_empty());
    t.redo().unwrap();
    assert!(t.ws.docs[&doc].project.assets.contains_key(&id));
}

#[test]
fn commandes_historique_listees_et_traduites() {
    let mut t = T::new();
    let list = t.run("command.list", json!({}));
    let kinds: HashMap<String, String> = list["commands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            (
                c["name"].as_str().unwrap().to_owned(),
                c["kind"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    assert_eq!(kinds["history.undo"], "session");
    assert_eq!(kinds["history.redo"], "session");
    assert_eq!(kinds["history.replay"], "session");
    assert_eq!(kinds["history.list"], "read");
    assert_eq!(kinds["history.begin_group"], "session");
    assert_eq!(kinds["history.end_group"], "session");
    for code in [
        "nothing_to_undo",
        "nothing_to_redo",
        "replay_failed",
        "no_open_group",
    ] {
        let key = plancraft_commands::message_key(code);
        assert!(i18n::has_key("fr", &key), "{key}");
    }
}

#[test]
fn limite_avec_l_environnement_systeme() {
    let env = Arc::new(plancraft_commands::SystemEnv::new());
    let mut reg = registry();
    reg.register_mutation(CounterAdd).unwrap();
    let mut ws = Workspace::new(env);
    ws.history_limit = 4;
    let doc = reg
        .execute("project.new", json!({"name": "x"}), &mut ws)
        .unwrap()
        .output["doc"]
        .as_str()
        .unwrap()
        .to_owned();
    for _ in 0..20 {
        reg.execute("test.counter.add", json!({"doc": doc, "n": 1}), &mut ws)
            .unwrap();
    }
    assert!(ws.docs[&doc].history.in_memory() <= 4);
    for _ in 0..20 {
        reg.execute("history.undo", json!({ "doc": doc }), &mut ws)
            .unwrap();
    }
    assert_eq!(counter_of(&ws, &doc), 0);
}

// --- S14.11 : retour ciblé (`history.undo` avec `to`) -----------------------------------------

#[test]
fn s14_11_req04_retour_cible() {
    let mut t = T::new();
    for n in [1, 10, 100, 1000] {
        t.add(n);
    }
    let ids: Vec<Value> = t.list()["ops"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["op_id"].clone())
        .collect();
    let doc = t.doc.clone();
    let out = t.run("history.undo", json!({"doc": doc, "to": ids[1]}));
    // Opérations 3 et 4 annulées, de la plus récente à la plus ancienne.
    assert_eq!(out, json!({"undone": [ids[3], ids[2]]}));
    assert_eq!(t.counter(), 11);
    let undone: Vec<bool> = t.list()["ops"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["undone"].as_bool().unwrap())
        .collect();
    assert_eq!(undone, [false, false, true, true]);
    // Déjà à cette opération : rien à annuler.
    assert_eq!(
        t.err("history.undo", json!({"doc": doc, "to": ids[1]}))
            .code,
        "nothing_to_undo"
    );
    // Rétablir rejoue une opération à la fois.
    t.redo().unwrap();
    assert_eq!(t.counter(), 111);
    // Sans `to` : une seule opération (S01.3 inchangé).
    assert_eq!(t.undo().unwrap(), json!({"undone": [ids[2]]}));
}

#[test]
fn s14_11_req04_retour_cible_hors_memoire() {
    // Les opérations écrites hors mémoire sont ramenées pour être annulées.
    let mut t = T::with_limit(2);
    for _ in 0..7 {
        t.add(1);
    }
    let first = t.list()["ops"][0]["op_id"].clone();
    let doc = t.doc.clone();
    let out = t.run("history.undo", json!({"doc": doc, "to": first}));
    assert_eq!(out["undone"].as_array().unwrap().len(), 6);
    assert_eq!(t.counter(), 1);
}

#[test]
fn s14_11_req05_operation_inconnue() {
    let mut t = T::new();
    t.add(1);
    t.add(2);
    let before = t.list();
    let doc = t.doc.clone();
    let e = t.err("history.undo", json!({"doc": doc, "to": "inconnu"}));
    assert_eq!(e.code, "op_not_found");
    assert_eq!(e.path, "/to");
    assert_eq!(e.message_key, "error-op-not-found");
    assert_eq!(t.list(), before);
    assert_eq!(t.counter(), 3);
}
