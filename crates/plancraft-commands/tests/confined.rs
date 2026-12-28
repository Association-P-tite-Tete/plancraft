//! Annuler, rétablir, rejouer, suivre une suite ou essayer une proposition ne sort pas du projet.

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use plancraft_commands::dxf::CadFormat;
use plancraft_commands::{i18n, registry, CommandError, Env, IoError, Workspace};
use serde_json::{json, Value};

use plancraft_commands::pricebook::USER_PRICES_KEY as PRICES;

/// Poste simulé : fichiers, données de l'application et nombre de conversions demandées.
#[derive(Default)]
struct Host {
    ids: AtomicU64,
    files: Mutex<HashMap<String, Vec<u8>>>,
    data: Mutex<HashMap<String, Vec<u8>>>,
    reads: AtomicU64,
    conversions: AtomicU64,
}

fn find(map: &Mutex<HashMap<String, Vec<u8>>>, key: &str) -> Result<Vec<u8>, IoError> {
    let map = map.lock().unwrap();
    map.get(key)
        .cloned()
        .ok_or_else(|| IoError::unsupported(key))
}

impl Env for Host {
    fn now_millis(&self) -> i64 {
        1_796_651_100_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        let mut b = [0; 10];
        b[2..].copy_from_slice(&self.ids.fetch_add(1, Ordering::SeqCst).to_be_bytes());
        b
    }
    fn read_file(&self, path: &str) -> Result<Vec<u8>, IoError> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        find(&self.files, path)
    }
    fn write_file_atomic(&self, path: &str, bytes: &[u8]) -> Result<(), IoError> {
        self.files.lock().unwrap().insert(path.into(), bytes.into());
        Ok(())
    }
    fn data_write(&self, key: &str, bytes: &[u8]) -> Result<(), IoError> {
        self.data.lock().unwrap().insert(key.into(), bytes.into());
        Ok(())
    }
    fn data_read(&self, key: &str) -> Result<Vec<u8>, IoError> {
        find(&self.data, key)
    }
    fn data_delete(&self, key: &str) -> Result<(), IoError> {
        self.data.lock().unwrap().remove(key);
        Ok(())
    }
    fn convert_dwg(&self, _: &[u8], _: CadFormat) -> Result<Vec<u8>, CommandError> {
        self.conversions.fetch_add(1, Ordering::SeqCst);
        Err(CommandError::new("dwg_converter_missing"))
    }
}

struct T {
    host: Arc<Host>,
    ws: Workspace,
    doc: Value,
    level: Value,
}

impl T {
    /// Projet d'un niveau, un prix au bordereau personnel, une photo et un dessin sur le poste.
    fn new() -> T {
        let host = Arc::new(Host::default());
        host.write_file_atomic("photo.png", b"\x89PNG\r\n\x1a\nprive")
            .unwrap();
        host.write_file_atomic("plan.dwg", b"AC1032 prive").unwrap();
        let mut t = T {
            ws: Workspace::new(host.clone()),
            host,
            doc: Value::Null,
            level: Value::Null,
        };
        t.doc = t.run("project.new", json!({ "name": "Essai" })).unwrap()["doc"].clone();
        t.level =
            t.run("level.list", json!({ "doc": t.doc })).unwrap()["levels"][0]["level_id"].clone();
        t.run(
            "pricebook.set",
            json!({ "scope": "user", "code": "MIEN", "label": "Mien", "unit": "m2",
                "unit_price_cents": 100, "vat_rate": 20 }),
        )
        .unwrap();
        // Presse-papiers rempli depuis un autre projet.
        let other = t.run("project.new", json!({ "name": "Autre" })).unwrap()["doc"].clone();
        let level =
            t.run("level.list", json!({ "doc": other })).unwrap()["levels"][0]["level_id"].clone();
        let walls = t
            .run(
                "wall.create",
                json!({ "doc": other, "level_id": level, "points": [[0, 0], [3000, 0]] }),
            )
            .unwrap()["wall_ids"]
            .clone();
        t.run("edit.copy", json!({ "doc": other, "ids": walls }))
            .unwrap();
        t
    }
    fn run(&mut self, name: &str, input: Value) -> Result<Value, CommandError> {
        registry()
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }
    fn on_doc(&mut self, name: &str) -> Result<Value, CommandError> {
        self.run(name, json!({ "doc": self.doc }))
    }
    /// État du poste : ce que rien ne doit changer.
    fn host(&self) -> (Vec<u8>, u64) {
        (
            self.host.data_read(PRICES).unwrap_or_default(),
            self.host.conversions.load(Ordering::SeqCst),
        )
    }
    /// Commandes qui agissent hors du projet.
    fn outside(&self) -> [(&'static str, Value); 7] {
        [
            (
                "pricebook.restore",
                json!({ "doc": self.doc, "scope": "user", "prices": [] }),
            ),
            (
                "asset.add",
                json!({ "doc": self.doc, "path": "photo.png", "media_type": "image/png" }),
            ),
            (
                "import.dxf",
                json!({ "doc": self.doc, "level_id": self.level, "path": "plan.dwg" }),
            ),
            (
                "pricebook.set",
                json!({ "doc": self.doc, "scope": "project", "code": "MIEN" }),
            ),
            (
                "pricebook.freeze",
                json!({ "doc": self.doc, "codes": ["MIEN"] }),
            ),
            (
                "block.place",
                json!({ "doc": self.doc, "level_id": self.level, "point": [0, 0],
                    "block_id": "00000000-0000-7000-8000-000000000001" }),
            ),
            ("edit.paste", json!({ "doc": self.doc })),
        ]
    }

    /// Ouvre une copie du projet dont la dernière opération, renommer un niveau, porte `command`
    /// là où `relaunch` (annuler, rétablir ou rejouer) la lit.
    fn open_with(&mut self, command: &str, input: &Value, relaunch: &str) {
        let doc = self.doc.as_str().unwrap().to_owned();
        self.run(
            "level.update",
            json!({ "doc": doc, "level_id": self.level, "name": "Bas" }),
        )
        .unwrap();
        let d = &self.ws.docs[&doc];
        let mut op = serde_json::to_value(&d.history.ops(self.ws.env()).unwrap()[0]).unwrap();
        let steps = json!({ "doc": doc, "steps": [{ "command": command, "input": input }] });
        let call = json!({ "command": "command.sequence", "input": steps });
        if relaunch == "history.undo" {
            op["inverse"] = call;
        } else {
            op["command"] = call["command"].clone();
            op["input"] = call["input"].clone();
        }
        op["undone"] = (relaunch == "history.redo").into();
        let base = plancraft_model::write_project(d.history.base());
        let extra = BTreeMap::from([
            ("history-base.json".to_owned(), base),
            ("history.jsonl".to_owned(), serde_json::to_vec(&op).unwrap()),
        ]);
        let now = self.ws.now();
        let bytes =
            plancraft_model::write_archive(&d.project, &Default::default(), &extra, "t", now);
        self.host
            .write_file_atomic("recu.plancraft", &bytes)
            .unwrap();
        self.doc = self
            .run("project.open", json!({ "path": "recu.plancraft" }))
            .unwrap()["doc"]
            .clone();
    }
}

#[test]
fn historique_d_un_fichier_reste_dans_le_projet() {
    for relaunch in ["history.undo", "history.redo", "history.replay"] {
        for i in 0..7 {
            let mut t = T::new();
            let (command, input) = t.outside()[i].clone();
            let before = t.host();
            t.open_with(command, &input, relaunch);
            let doc = t.doc.as_str().unwrap().to_owned();
            let project = t.ws.docs[&doc].project.clone();
            let reads = t.host.reads.load(Ordering::SeqCst);
            let e = t.on_doc(relaunch).unwrap_err();
            match relaunch {
                "history.replay" => assert_eq!(e.params["cause"], "outside_project", "{command}"),
                _ => assert_eq!(e.code, "outside_project", "{relaunch} {command}"),
            }
            assert_eq!(t.host(), before, "{relaunch} {command}");
            assert_eq!(t.host.reads.load(Ordering::SeqCst), reads, "{command}");
            assert_eq!(t.ws.docs[&doc].project, project, "{relaunch} {command}");
            assert_eq!(t.ws.docs.len(), 3, "{relaunch} {command}");
            assert!(t.ws.clipboard.is_some(), "{relaunch} {command}");
        }
    }
}

#[test]
fn proposition_ne_change_rien_avant_accord() {
    let mut t = T::new();
    let before = t.host();
    for i in [0, 2] {
        let (command, input) = t.outside()[i].clone();
        let doc = t.doc.clone();
        let steps = json!([{ "command": command, "input": input }]);
        let e = t
            .run(
                "proposal.create",
                json!({ "doc": doc, "title": "P", "steps": steps }),
            )
            .unwrap_err();
        assert_eq!(e.code, "step_failed", "{command}");
        assert_eq!(e.params["cause"], "outside_project", "{command}");
        assert_eq!(t.host(), before, "{command}");
    }
}

#[test]
fn annuler_dans_la_session_garde_le_bordereau_personnel() {
    let mut t = T::new();
    let before = t.host();
    let (command, input) = t.outside()[0].clone();
    t.run(command, input).unwrap();
    let emptied = t.host();
    assert_ne!(emptied, before);
    t.on_doc("history.undo").unwrap();
    assert_eq!(t.host(), before);
    t.on_doc("history.redo").unwrap();
    assert_eq!(t.host(), emptied);
}

#[test]
fn historique_ne_lance_ni_session_ni_commande_reservee() {
    for command in [
        "project.save",
        "prefs.set",
        "assistant.configure",
        "history.undo",
    ] {
        let mut t = T::new();
        t.open_with(command, &json!({}), "history.redo");
        let e = t.on_doc("history.redo").unwrap_err();
        assert_eq!(e.code, "step_not_allowed", "{command}");
        assert_eq!(e.params["command"], command);
    }
}

#[test]
fn message_clair_dans_les_deux_langues() {
    let e = CommandError::new("outside_project").param("command", "asset.add");
    for (lang, word) in [("fr", "hors du projet"), ("en", "outside the project")] {
        let text = i18n::translate(lang, &e.message_key, &e.params);
        assert!(text.contains(word), "{text}");
    }
}

/// Enregistre le projet, le rouvre et rend son nouveau document.
fn reopen(t: &mut T) {
    t.run(
        "project.save",
        json!({ "doc": t.doc, "path": "p.plancraft" }),
    )
    .unwrap();
    t.run("project.close", json!({ "doc": t.doc })).unwrap();
    t.doc = t
        .run("project.open", json!({ "path": "p.plancraft" }))
        .unwrap()["doc"]
        .clone();
}

#[test]
fn prix_du_projet_et_collage_retablis_apres_reouverture() {
    let mut t = T::new();
    let set = json!({ "doc": t.doc, "scope": "project", "code": "MIEN" });
    let freeze = json!({ "doc": t.doc, "codes": ["MIEN"] });
    let paste = json!({ "doc": t.doc });
    for (command, input) in [
        ("pricebook.set", set),
        ("pricebook.freeze", freeze),
        ("edit.paste", paste),
    ] {
        t.run(command, input).unwrap();
    }
    let done = t.ws.docs[t.doc.as_str().unwrap()].project.clone();
    for _ in 0..3 {
        t.on_doc("history.undo").unwrap();
    }
    reopen(&mut t);
    // Ni la bibliothèque ni le presse-papiers ne servent plus.
    t.ws.clipboard = None;
    t.host.data_delete(PRICES).unwrap();
    for _ in 0..3 {
        t.on_doc("history.redo").unwrap();
    }
    let project = &t.ws.docs[t.doc.as_str().unwrap()].project;
    assert_eq!(project.prices, done.prices);
    assert_eq!(project.levels, done.levels);
}
