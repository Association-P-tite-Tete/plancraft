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
    // Relues sur le texte officiel en S18.2 (Carrez : S05.6).
    let verified = run(&reg, &mut ws, "rules.list", json!({"status": "verified"}));
    let ids: Vec<&str> = verified["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].as_str().unwrap())
        .filter(|id| id.starts_with("fr.surface."))
        .collect();
    assert_eq!(
        ids,
        [
            "fr.surface.carrez",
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
    // Projet vide, sans profil réglementaire : toutes les règles, avec `profile_missing`
    // (S18.9/REQ-05), et rien à comparer au projet, ce que le résultat dit (#570).
    let out = run(&reg, &mut ws, "rules.check", json!({"doc": doc}));
    assert_eq!(out["findings"], json!([]));
    assert_eq!(
        out["warnings"],
        json!([{"code": "profile_missing"}, {"code": "nothing_evaluated"}])
    );
}

// --- S23.1 : packs de règles par juridiction ---------------------------------------------------

/// Environnement qui lit les fichiers de l'hôte (chargement de packs).
struct FsEnv;
impl Env for FsEnv {
    fn now_millis(&self) -> i64 {
        1_796_651_100_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        [0; 10]
    }
    fn read_file(&self, path: &str) -> Result<Vec<u8>, plancraft_commands::IoError> {
        std::fs::read(path).map_err(|e| plancraft_commands::IoError {
            code: if e.kind() == std::io::ErrorKind::NotFound {
                "file_not_found"
            } else {
                "io_error"
            },
            path: path.to_owned(),
            detail: e.to_string(),
        })
    }
}

fn test_pack(name: &str) -> String {
    format!(
        "{}/../plancraft-rules/tests/data/packs/{name}",
        env!("CARGO_MANIFEST_DIR")
    )
}

#[test]
fn s23_1_req06_get_sert_le_pack_fr_avec_sa_juridiction() {
    let (reg, mut ws) = setup();
    let out = run(
        &reg,
        &mut ws,
        "rules.get",
        json!({"id": "fr.surface.habitable"}),
    );
    assert_eq!(out["rule"]["jurisdiction"], "FR");
    assert_eq!(out["rule"]["id"], "fr.surface.habitable");
    assert_eq!(
        out["rule"]["parameters"]["min_height"],
        json!({"value": 1800, "unit": "mm"})
    );
    // Juridiction régionale sans pack : les règles du pays.
    let out = run(
        &reg,
        &mut ws,
        "rules.get",
        json!({"id": "fr.surface.habitable", "jurisdiction": "FR-75"}),
    );
    assert_eq!(out["rule"]["jurisdiction"], "FR");
    let out = run(
        &reg,
        &mut ws,
        "rules.explain",
        json!({"id": "fr.surface.habitable"}),
    );
    assert_eq!(out["jurisdiction"], "FR");
    let e = reg
        .execute(
            "rules.get",
            json!({"id": "fr.surface.habitable", "jurisdiction": "fr"}),
            &mut ws,
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_input");
}

#[test]
fn s23_1_req10_liste_des_packs() {
    let (reg, mut ws) = setup();
    let out = run(&reg, &mut ws, "rules.packs.list", json!({}));
    let packs = out["packs"].as_array().unwrap();
    // France et pack sans pays (S23.3).
    assert_eq!(packs.len(), 2);
    let fr = &packs[0];
    assert_eq!(packs[1]["jurisdiction"], "ZZ");
    assert_eq!(packs[1]["alias"], "none");
    assert_eq!(fr["jurisdiction"], "FR");
    assert!(fr.get("parent").is_none());
    assert_eq!(fr["version"], "1.0.0");
    assert_eq!(fr["published_on"], "2026-12-12");
    assert_eq!(fr["rules"], 54);
    let verified = fr["verified"].as_u64().unwrap();
    assert!((1..54).contains(&verified), "{verified}");
}

#[test]
fn s23_1_req07_chargement_a_chaud() {
    let reg = registry();
    let mut ws = Workspace::new(Arc::new(FsEnv));
    let out = run(
        &reg,
        &mut ws,
        "rules.packs.load",
        json!({"path": test_pack("ch")}),
    );
    assert_eq!(out, json!({"jurisdiction": "CH", "rules": 2}));
    // Chemin terminé par une barre oblique : accepté.
    let out = run(
        &reg,
        &mut ws,
        "rules.packs.load",
        json!({"path": format!("{}/", test_pack("ch-vd"))}),
    );
    assert_eq!(out["jurisdiction"], "CH-VD");
    let listed = run(&reg, &mut ws, "rules.list", json!({"country": "CH"}));
    let rows: Vec<(String, String)> = listed["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["id"].as_str().unwrap().to_owned(),
                r["jurisdiction"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    assert!(rows.contains(&("ch.stairs.min_width".into(), "CH-VD".into())));
    assert!(rows.contains(&("ch.ventilation.window_area".into(), "CH".into())));
    // REQ-04 par les commandes : CH-VD hérite de l'aération de CH.
    let got = run(
        &reg,
        &mut ws,
        "rules.get",
        json!({"id": "ch.ventilation.window_area", "jurisdiction": "CH-VD"}),
    );
    assert_eq!(got["rule"]["jurisdiction"], "CH");
    let got = run(
        &reg,
        &mut ws,
        "rules.get",
        json!({"id": "ch.stairs.min_width", "jurisdiction": "CH-VD"}),
    );
    assert_eq!(got["rule"]["parameters"]["min_width"]["value"], 1000);
    let packs = run(&reg, &mut ws, "rules.packs.list", json!({}));
    let names: Vec<&str> = packs["packs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["jurisdiction"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["CH", "CH-VD", "FR", "ZZ"]);
    // Conflit : même juridiction chargée deux fois.
    let e = reg
        .execute(
            "rules.packs.load",
            json!({"path": test_pack("ch")}),
            &mut ws,
        )
        .unwrap_err();
    assert_eq!(e.code, "pack_conflict");
    assert_eq!(e.params["jurisdiction"], "CH");
}

#[test]
fn s23_1_req08_pack_invalide() {
    let reg = registry();
    let mut ws = Workspace::new(Arc::new(FsEnv));
    let dir = std::env::temp_dir().join(format!("plancraft-s23-1-{}", std::process::id()));
    let pack = dir.join("xx");
    std::fs::create_dir_all(&pack).unwrap();
    let src = test_pack("xx");
    std::fs::copy(format!("{src}/pack.json"), pack.join("pack.json")).unwrap();
    let mut rules: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{src}/surface.json")).unwrap())
            .unwrap();
    rules["rules"][0]["versions"][0]
        .as_object_mut()
        .unwrap()
        .remove("source");
    std::fs::write(pack.join("surface.json"), rules.to_string()).unwrap();
    let e = reg
        .execute(
            "rules.packs.load",
            json!({"path": pack.to_string_lossy()}),
            &mut ws,
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_pack");
    assert_eq!(e.params["pointer"], "/rules/0/versions/0");
    assert!(e.params["file"].as_str().unwrap().ends_with("surface.json"));
    // Pack refusé : rien n'est chargé (restent les packs embarqués FR et ZZ).
    let packs = run(&reg, &mut ws, "rules.packs.list", json!({}));
    assert_eq!(packs["packs"].as_array().unwrap().len(), 2);
    // Dossier qui ne porte pas le nom de sa juridiction.
    let other = dir.join("yy");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::copy(format!("{src}/pack.json"), other.join("pack.json")).unwrap();
    std::fs::copy(format!("{src}/surface.json"), other.join("surface.json")).unwrap();
    let e = reg
        .execute(
            "rules.packs.load",
            json!({"path": other.to_string_lossy()}),
            &mut ws,
        )
        .unwrap_err();
    assert_eq!(e.code, "invalid_pack");
    assert_eq!(e.params["pointer"], "/jurisdiction");
    // Dossier sans manifeste.
    let e = reg
        .execute(
            "rules.packs.load",
            json!({"path": dir.join("absent").to_string_lossy()}),
            &mut ws,
        )
        .unwrap_err();
    assert_eq!(e.code, "file_not_found");
    let _ = std::fs::remove_dir_all(&dir);
}
