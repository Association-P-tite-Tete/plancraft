//! Tests de la story S18.1 au niveau des commandes (CLI, MCP) : `rules.*`.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::{registry, Env, Registry, Workspace};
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

fn setup() -> (Registry<Workspace>, Workspace) {
    (
        registry(),
        Workspace::new(Arc::new(TestEnv(AtomicU64::new(1)))),
    )
}

fn run(reg: &Registry<Workspace>, ws: &mut Workspace, name: &str, input: Value) -> Value {
    reg.execute(name, input, ws)
        .unwrap_or_else(|e| panic!("{name} : {e:?}"))
        .output
}

#[test]
fn req08_explain_resume_source_lien() {
    let (reg, mut ws) = setup();
    let out = run(
        &reg,
        &mut ws,
        "rules.explain",
        json!({"id": "fr.surface.habitable"}),
    );
    assert_eq!(out["id"], "fr.surface.habitable");
    assert_eq!(out["language"], "fr");
    assert!(out["summary"]
        .as_str()
        .unwrap()
        .contains("hauteur sous plafond"));
    assert_eq!(
        out["parameters"]["min_height"],
        json!({"value": 1800, "unit": "mm"})
    );
    assert_eq!(out["source"]["article"], "R156-1");
    assert!(out["source"]["url"]
        .as_str()
        .unwrap()
        .starts_with("https://www.legifrance.gouv.fr/"));
    // Relue sur le texte officiel en S18.2.
    assert_eq!(out["status"], "verified");
    assert_eq!(out["verified_on"], "2026-12-11");
    assert_eq!(out["warnings"], json!([]));
}

#[test]
fn req11_resume_traduit_ou_repli_signale() {
    let (reg, mut ws) = setup();
    let en = run(
        &reg,
        &mut ws,
        "rules.explain",
        json!({"id": "fr.surface.carrez", "language": "en-GB"}),
    );
    assert_eq!(en["language"], "en");
    assert!(en["summary"].as_str().unwrap().contains("co-ownership"));
    let de = run(
        &reg,
        &mut ws,
        "rules.explain",
        json!({"id": "fr.surface.carrez", "language": "de"}),
    );
    assert_eq!(de["language"], "fr");
    assert!(de["warnings"]
        .as_array()
        .unwrap()
        .contains(&json!({"code": "translation_missing", "rule_id": "fr.surface.carrez"})));
}

#[test]
fn list_get_et_erreurs() {
    let (reg, mut ws) = setup();
    let all = run(
        &reg,
        &mut ws,
        "rules.list",
        json!({"country": "FR", "domain": "surface"}),
    );
    let ids: Vec<&str> = all["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        [
            "fr.surface.carrez",
            "fr.surface.carrez_tolerance",
            "fr.surface.floor_area",
            "fr.surface.footprint",
            "fr.surface.habitable",
            "fr.surface.habitable_minimum",
        ]
    );
    // Relues sur le texte officiel en S18.2.
    let verified = run(&reg, &mut ws, "rules.list", json!({"status": "verified"}));
    let ids: Vec<&str> = verified["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        [
            "fr.surface.carrez_tolerance",
            "fr.surface.floor_area",
            "fr.surface.habitable",
            "fr.surface.habitable_minimum",
        ]
    );
    let got = run(
        &reg,
        &mut ws,
        "rules.get",
        json!({"id": "fr.surface.carrez", "date": "2024-06-01"}),
    );
    assert_eq!(
        got["rule"]["parameters"]["min_height"]["value"],
        json!(1800)
    );
    // Avant la première version : pas de valeur par défaut.
    let e = reg
        .execute(
            "rules.get",
            json!({"id": "fr.surface.carrez", "date": "1990-01-01"}),
            &mut ws,
        )
        .unwrap_err();
    assert_eq!(e.code, "rule_missing_for_country");
    let e = reg
        .execute(
            "rules.explain",
            json!({"id": "xx.surface.habitable"}),
            &mut ws,
        )
        .unwrap_err();
    assert_eq!(e.code, "rule_not_found");
    assert!(e.message("fr").contains("xx.surface.habitable"));
}

#[test]
fn req07_check_sur_un_projet() {
    let (reg, mut ws) = setup();
    let doc = run(
        &reg,
        &mut ws,
        "project.new",
        json!({"name": "Maison", "country": "FR"}),
    )["doc"]
        .clone();
    // Le pack France n'a pas encore de contrôle : aucun écart ; projet sans profil
    // réglementaire : toutes les règles, avec `profile_missing` (S18.9/REQ-05).
    let out = run(&reg, &mut ws, "rules.check", json!({"doc": doc}));
    assert_eq!(
        out,
        json!({"findings": [], "warnings": [{"code": "profile_missing"}]})
    );
}
