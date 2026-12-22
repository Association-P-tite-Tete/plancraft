//! S11.8 : indices de révision (`sheet.revision.add`, `sheet.revision.list`) et table des
//! révisions (`revision_table.place`).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{registry, CommandError, Env, Registry, Workspace};
use serde_json::{json, Value};

struct TestEnv(AtomicU64);
impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        // 2026-12-19 10:00 UTC.
        1_797_674_400_000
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
}

impl T {
    fn new() -> Self {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(TestEnv(AtomicU64::new(1))));
        let doc = reg
            .execute("project.new", json!({"name": "Maison Martin"}), &mut ws)
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        Self { reg, ws, doc }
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

    fn err(&mut self, name: &str, input: Value) -> CommandError {
        self.run(name, input).expect_err("erreur attendue")
    }

    fn sheet(&mut self, name: &str) -> String {
        let id = self.ok(
            "sheet.create",
            json!({"name": name, "format": "A3", "orientation": "landscape"}),
        )["sheet_id"]
            .as_str()
            .unwrap()
            .to_owned();
        self.ok(
            "titleblock.apply",
            json!({"titleblock_id": "compact", "sheet_ids": [id]}),
        );
        id
    }

    fn titleblock_revision(&mut self, id: &str) -> String {
        let out = self.ok("sheet.list", json!({}));
        let s = out["sheets"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["sheet_id"] == id)
            .unwrap()
            .clone();
        s["titleblock"]["fields"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["name"] == "revision")
            .unwrap()["value"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn add(&mut self, ids: &[&str], description: &str) -> Value {
        self.ok(
            "sheet.revision.add",
            json!({"sheet_ids": ids, "description": description, "author": "C. Petitcuenot"}),
        )
    }
}

/// REQ-01 : l'indice porte date, auteur et objet.
#[test]
fn req01_indice_date_auteur_objet() {
    let mut t = T::new();
    let a = t.sheet("Plans");
    let out = t.add(&[&a], "Cuisine déplacée");
    assert_eq!(out["revisions"][0]["index"], "A");
    assert_eq!(out["revisions"][0]["sheet_id"], a.as_str());
    assert_eq!(out["date"], "2026-12-19");
    let list = t.ok("sheet.revision.list", json!({"sheet_id": a}));
    let r = &list["revisions"][0];
    assert_eq!(r["date"], "2026-12-19");
    assert_eq!(r["author"], "C. Petitcuenot");
    assert_eq!(r["description"], "Cuisine déplacée");
}

/// REQ-02 : la suite s'incrémente selon le schéma choisi.
#[test]
fn req02_suite_lettres_ou_numeros() {
    let mut t = T::new();
    let a = t.sheet("Plans");
    t.add(&[&a], "Diffusion");
    assert_eq!(t.add(&[&a], "Cuisine")["revisions"][0]["index"], "B");
    let b = t.sheet("Façades");
    let out = t.ok(
        "sheet.revision.add",
        json!({"sheet_ids": [b], "description": "Diffusion", "scheme": "numbers"}),
    );
    assert_eq!(out["revisions"][0]["index"], "01");
    assert_eq!(t.add(&[&b], "Fenêtres")["revisions"][0]["index"], "02");
    let list = t.ok("sheet.revision.list", json!({"sheet_id": b}));
    assert_eq!(list["scheme"], "numbers");
    // Une feuille qui a déjà des indices garde sa suite.
    let e = t.err(
        "sheet.revision.add",
        json!({"sheet_ids": [a], "description": "x", "scheme": "numbers"}),
    );
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("revision_scheme_locked", "/scheme")
    );
}

/// REQ-03 : le cartouche affiche le dernier indice.
#[test]
fn req03_cartouche_dernier_indice() {
    let mut t = T::new();
    let a = t.sheet("Plans");
    assert_eq!(t.titleblock_revision(&a), "");
    t.add(&[&a], "Diffusion");
    t.add(&[&a], "Cuisine déplacée");
    assert_eq!(t.titleblock_revision(&a), "B");
}

/// REQ-04 : la table posée est rangée sur la feuille ; l'annulation la retire.
#[test]
fn req04_table_posee() {
    let mut t = T::new();
    let a = t.sheet("Plans");
    let out = t.ok(
        "revision_table.place",
        json!({"sheet_id": a, "position": [20.0, 280.0]}),
    );
    let id = out["table_id"].as_str().unwrap().to_owned();
    let sheet = &t.ws.docs[&t.doc].project.sheets[0];
    assert_eq!(sheet.revision_tables.len(), 1);
    assert_eq!(sheet.revision_tables[0].id.to_string(), id);
    assert_eq!(sheet.revision_tables[0].position_mm, [20.0, 280.0]);
    t.ok("history.undo", json!({}));
    assert!(t.ws.docs[&t.doc].project.sheets[0]
        .revision_tables
        .is_empty());
    let e = t.err(
        "revision_table.place",
        json!({"sheet_id": "01900000-0000-7000-8000-0000000000ff", "position": [0, 0]}),
    );
    assert_eq!(e.code, "sheet_not_found");
}

/// REQ-05 : le même indice sur plusieurs planches en une commande, annulé d'un coup.
#[test]
fn req05_plusieurs_planches() {
    let mut t = T::new();
    let ids: Vec<String> = (1..=5).map(|i| t.sheet(&format!("Planche {i}"))).collect();
    let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
    // La première a déjà un indice : chacune suit sa propre suite.
    t.add(&refs[..1], "Diffusion");
    let out = t.add(&refs, "Cuisine déplacée");
    let got: Vec<&str> = out["revisions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["index"].as_str().unwrap())
        .collect();
    assert_eq!(got, ["B", "A", "A", "A", "A"]);
    for id in &ids {
        let list = t.ok("sheet.revision.list", json!({"sheet_id": id}));
        assert_eq!(
            list["revisions"].as_array().unwrap().last().unwrap()["description"],
            "Cuisine déplacée"
        );
    }
    t.ok("history.undo", json!({}));
    for (i, id) in ids.iter().enumerate() {
        let list = t.ok("sheet.revision.list", json!({"sheet_id": id}));
        assert_eq!(
            list["revisions"].as_array().unwrap().len(),
            usize::from(i == 0)
        );
    }
    // Une feuille inconnue n'ajoute rien et désigne son rang.
    let e = t.err(
        "sheet.revision.add",
        json!({"sheet_ids": [ids[0], "01900000-0000-7000-8000-0000000000ff"], "description": "x"}),
    );
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        ("sheet_not_found", "/sheet_ids/1")
    );
}

/// REQ-06 : l'historique, du plus ancien au plus récent.
#[test]
fn req06_historique() {
    let mut t = T::new();
    let a = t.sheet("Plans");
    t.add(&[&a], "Diffusion");
    t.add(&[&a], "Cuisine déplacée");
    let list = t.ok("sheet.revision.list", json!({"sheet_id": a}));
    let idx: Vec<&str> = list["revisions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["index"].as_str().unwrap())
        .collect();
    assert_eq!(idx, ["A", "B"]);
    assert_eq!(list["current"], "B");
    let e = t.err(
        "sheet.revision.list",
        json!({"sheet_id": "01900000-0000-7000-8000-0000000000ff"}),
    );
    assert_eq!(e.code, "sheet_not_found");
}

/// REQ-07 : objet vide refusé.
#[test]
fn req07_objet_vide() {
    let mut t = T::new();
    let a = t.sheet("Plans");
    for d in ["", "   "] {
        let e = t.err(
            "sheet.revision.add",
            json!({"sheet_ids": [a], "description": d}),
        );
        assert_eq!(
            (e.code.as_str(), e.path.as_str()),
            ("revision_description_required", "/description")
        );
    }
    let list = t.ok("sheet.revision.list", json!({"sheet_id": a}));
    assert!(list["revisions"].as_array().unwrap().is_empty());
}
