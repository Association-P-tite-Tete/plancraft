//! Tests de la story S23.3 : pack « sans pays » (tableau « Vérification »).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{registry, CommandError, Env, Registry, Workspace};
use plancraft_rules::{Referential, Severity, NO_JURISDICTION};
use serde_json::{json, Value};

struct TestEnv(AtomicU64);
impl Env for TestEnv {
    fn now_millis(&self) -> i64 {
        // 2026-12-18T12:00:00Z
        1_797_595_200_000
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
            .execute("project.new", json!({"name": "Maison"}), &mut ws)
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        Self { reg, ws, doc }
    }
    fn exec(&mut self, name: &str, mut input: Value) -> Result<Value, CommandError> {
        // Les commandes du référentiel ne visent aucun document.
        if !name.starts_with("rules.") || name == "rules.check" {
            input["doc"] = self.doc.clone().into();
        }
        self.reg
            .execute(name, input, &mut self.ws)
            .map(|o| o.output)
    }
    fn run(&mut self, name: &str, input: Value) -> Value {
        self.exec(name, input)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"))
    }
    /// Mur de 5 m et une porte étroite et basse (70 × 190 cm).
    fn narrow_door(&mut self) {
        let l0 = self.ws.docs[&self.doc].project.levels[0].id.to_string();
        let wall = self.run(
            "wall.create",
            json!({"level_id": l0, "points": [[0, 0], [5000, 0]], "thickness": 200}),
        )["wall_ids"][0]
            .as_str()
            .unwrap()
            .to_owned();
        self.run(
            "door.place",
            json!({"wall_id": wall, "offset": 1000, "width": 700, "height": 1900, "kind": "swing"}),
        );
    }
}

/// REQ-01 : pack `none` livré et listé, conseils d'ergonomie seulement.
#[test]
fn req01_pack_none_liste() {
    let mut t = T::new();
    let packs = t.run("rules.packs.list", json!({}))["packs"].clone();
    let none = packs
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["alias"] == "none")
        .expect("pack none listé");
    assert_eq!(none["jurisdiction"], NO_JURISDICTION);
    assert!(none["rules"].as_u64().unwrap() > 0);
    let pack = Referential::builtin().pack(NO_JURISDICTION).unwrap();
    for r in pack.rules() {
        assert_eq!(r.nature, plancraft_rules::Nature::Practice, "{}", r.id);
    }
    // Les règles du pack se lisent aussi par l'alias.
    let listed = t.run("rules.list", json!({"jurisdiction": "none"}))["rules"].clone();
    assert_eq!(listed.as_array().unwrap().len(), pack.rules().len());
}

/// REQ-02 et REQ-03 : sur un projet sans pays, `rules.check` ne rend que des conseils, avec
/// l'avertissement `no_regulatory_check`.
#[test]
fn req02_req03_conseils_et_avertissement() {
    let mut t = T::new();
    t.narrow_door();
    // Projet français : pas d'avertissement.
    let fr = t.run("rules.check", json!({}));
    assert!(!fr["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w["code"] == "no_regulatory_check"));
    let locale = t.run("project.set_locale", json!({"jurisdiction": "none"}))["locale"].clone();
    assert_eq!(locale["jurisdiction"], NO_JURISDICTION);
    let out = t.run("rules.check", json!({}));
    let findings = out["findings"].as_array().unwrap();
    let ids: Vec<&str> = findings
        .iter()
        .map(|f| f["rule_id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        [
            "zz.ergonomics.door_clear_width",
            "zz.ergonomics.door_height"
        ]
    );
    assert!(findings.iter().all(|f| f["severity"] == "advice"), "{out}");
    let codes: Vec<&str> = out["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w["code"].as_str().unwrap())
        .collect();
    assert!(codes.contains(&"no_regulatory_check"), "{codes:?}");
    // Message traduit.
    let msg = plancraft_commands::i18n::translate(
        "fr",
        "warning-no-regulatory-check",
        &Default::default(),
    );
    assert!(msg.contains("aucune règle réglementaire"), "{msg}");
    // Les escaliers se calculent avec les conseils du pack (mêmes noms de règles).
    for name in ["blondel", "riser_height", "headroom"] {
        let r = Referential::builtin()
            .find(NO_JURISDICTION, "stairs", name, "2026-12-18")
            .unwrap_or_else(|e| panic!("{name} : {e:?}"));
        assert!(r.rule.id.starts_with("zz.stairs."));
    }
}

/// REQ-02 (données) : dans tout le pack, aucun contrôle d'une autre sévérité qu'`advice`.
#[test]
fn req02_severites_du_pack() {
    let pack = Referential::builtin().pack(NO_JURISDICTION).unwrap();
    let checks: Vec<Severity> = pack
        .rules()
        .iter()
        .filter_map(|r| r.check.as_ref().map(|c| c.severity))
        .collect();
    assert!(!checks.is_empty());
    assert!(checks.iter().all(|s| *s == Severity::Advice));
}

/// REQ-05 : chaque recommandation cite une source publique ou est marquée « recommandation du
/// projet ».
#[test]
fn req05_sources() {
    let pack = Referential::builtin().pack(NO_JURISDICTION).unwrap();
    for r in pack.rules() {
        for v in &r.versions {
            assert!(
                v.source.url.is_some() || v.source.project_recommendation,
                "{}",
                r.id
            );
            assert!(!v.source.text.is_empty(), "{}", r.id);
        }
    }
}

/// Un pack sans pays qui contiendrait une erreur réglementaire est refusé au chargement.
#[test]
fn req02_pack_sans_pays_refuse_une_erreur() {
    let manifest = include_str!("../../../data/rules/zz/pack.json");
    let ergonomics = include_str!("../../../data/rules/zz/ergonomics.json").replacen(
        "\"severity\": \"advice\"",
        "\"severity\": \"error\"",
        1,
    );
    let stairs = include_str!("../../../data/rules/zz/stairs.json");
    let e = Referential::from_files(&[
        ("zz/pack.json", manifest),
        ("zz/ergonomics.json", &ergonomics),
        ("zz/stairs.json", stairs),
    ])
    .unwrap_err();
    assert_eq!(e.code, "invalid_pack");
    let detail = e.params["detail"].as_str().unwrap_or_default().to_owned();
    assert!(detail.contains("advice"), "{e:?}");
}
