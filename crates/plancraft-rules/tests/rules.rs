//! Tests de la story S18.1 : référentiel de règles sourcées (tableau « Vérification »).

use std::path::{Path, PathBuf};

use plancraft_model::{
    HingeSide, Opening, OpeningKind, Project, Timestamp, Wall, WallAlignment, WallSide,
};
use plancraft_rules::{check, Referential, RuleError, Status, BUILTIN_FILES};
use serde_json::{json, Value};

const TEST: &str = include_str!("data/test.json");

fn test_ref() -> Referential {
    Referential::load(&[("test.json", TEST)]).unwrap()
}

fn one_rule(rule: Value) -> Result<Referential, RuleError> {
    let text = json!({ "rules": [rule] }).to_string();
    Referential::load(&[("x.json", &text)])
}

fn rule() -> Value {
    json!({
        "id": "fr.surface.test",
        "country": "FR",
        "domain": "surface",
        "summary": {"fr": "Règle de test."},
        "versions": [{
            "valid_from": "2020-01-01",
            "parameters": {"min_height": {"value": 1800, "unit": "mm"}},
            "source": {"text": "Texte", "article": "1", "version": "2020"},
            "status": "unverified"
        }],
        "cases": [{"name": "valeur", "date": "2026-12-12", "parameters": {"min_height": 1800}}]
    })
}

#[test]
fn req01_req02_fichier_valide_et_source_obligatoire() {
    let r = one_rule(rule()).unwrap();
    assert_eq!(r.rules().count(), 1);
    let mut no_source = rule();
    no_source["versions"][0]
        .as_object_mut()
        .unwrap()
        .remove("source");
    let e = one_rule(no_source).unwrap_err();
    assert_eq!(e.code, "invalid_rule_file");
    let mut no_article = rule();
    no_article["versions"][0]["source"]
        .as_object_mut()
        .unwrap()
        .remove("article");
    assert!(one_rule(no_article).is_err());
    // Identifiant qui ne suit pas pays.domaine.nom.
    let mut bad_id = rule();
    bad_id["id"] = json!("fr.electricity.test");
    assert!(one_rule(bad_id).is_err());
}

#[test]
fn req03_regle_verifiee_sans_verificateur() {
    let mut r = rule();
    r["versions"][0]["status"] = json!("verified");
    r["versions"][0]["verified_on"] = json!("2026-12-09");
    r["versions"][0]["source"]["url"] = json!("https://example.org/t");
    assert_eq!(one_rule(r.clone()).unwrap_err().code, "invalid_rule_file");
    r["versions"][0]["verified_by"] = json!("Cédric");
    let ok = one_rule(r.clone()).unwrap();
    assert_eq!(
        ok.rules().next().unwrap().versions[0].status,
        Status::Verified
    );
    // Vérifiée sans lien vers le texte : refusée.
    r["versions"][0]["source"]
        .as_object_mut()
        .unwrap()
        .remove("url");
    assert!(one_rule(r).is_err());
}

#[test]
fn req04_version_par_date() {
    let r = test_ref();
    let id = "fr.accessibility.door_width_test";
    assert_eq!(
        r.get(id, "2024-06-01").unwrap().number("min_width"),
        Some(800.0)
    );
    assert_eq!(
        r.get(id, "2022-12-31").unwrap().number("min_width"),
        Some(770.0)
    );
    // Bornes : début inclus, fin exclue.
    assert_eq!(
        r.get(id, "2023-01-01").unwrap().number("min_width"),
        Some(800.0)
    );
    assert_eq!(
        r.get(id, "2015-01-01").unwrap().number("min_width"),
        Some(770.0)
    );
    assert_eq!(
        r.get(id, "2014-12-31").unwrap_err().code,
        "rule_missing_for_country"
    );
    // Versions qui se chevauchent : fichier refusé.
    let mut two = rule();
    let v = two["versions"][0].clone();
    two["versions"].as_array_mut().unwrap().push(v);
    assert!(one_rule(two).is_err());
}

#[test]
fn req05_regle_non_verifiee_signalee() {
    let r = test_ref();
    let id = "fr.accessibility.door_width_test";
    let w = r.get(id, "2024-06-01").unwrap().warning().unwrap();
    assert_eq!(
        (w.code.as_str(), w.rule_id.as_str()),
        ("rule_unverified", id)
    );
    assert!(r.get(id, "2020-06-01").unwrap().warning().is_none());
}

#[test]
fn req06_pays_sans_regle() {
    let r = Referential::builtin();
    let e = r
        .find("XX", "surface", "habitable", "2026-12-09")
        .unwrap_err();
    assert_eq!(e.code, "rule_missing_for_country");
    assert_eq!(e.params["country"], json!("XX"));
    assert_eq!(
        r.get("xx.surface.habitable", "2026-12-09")
            .unwrap_err()
            .code,
        "rule_not_found"
    );
}

fn door(width: f64) -> Opening {
    Opening {
        id: plancraft_model::ProjectId::from_u128(0x0193_d2a0_0000_7000_8000_0000_0000_0042),
        kind: OpeningKind::Swing,
        offset: 500.0,
        width,
        height: 2040.0,
        hinge_side: HingeSide::Start,
        opens_to: WallSide::Left,
        frame: 0.0,
        sill: 0.0,
        shutter: None,
        setting: None,
        arch: None,
        lintel: None,
    }
}

fn project_with(openings: Vec<Opening>) -> Project {
    let mut p = Project::new(
        plancraft_model::ProjectId::from_u128(1),
        plancraft_model::ProjectId::from_u128(2),
        "Essai",
        "FR",
        None,
        Timestamp("2026-12-09T10:00:00Z".into()),
    );
    p.levels[0].walls.push(Wall {
        id: plancraft_model::ProjectId::from_u128(3),
        start: [0.0, 0.0],
        end: [4000.0, 0.0],
        thickness: 200.0,
        height: 2500.0,
        alignment: WallAlignment::Center,
        walltype_id: None,
        reference: None,
        category: Default::default(),
        linings: Vec::new(),
        openings,
        shape: None,
        niches: Vec::new(),
        contact: Default::default(),
        photos: Vec::new(),
    });
    p
}

#[test]
fn req07_controle_largeur_de_porte() {
    let r = test_ref();
    let p = project_with(vec![door(730.0)]);
    let report = check(&r, &p, None, "2024-06-01");
    assert_eq!(report.findings.len(), 1);
    let f = &report.findings[0];
    assert_eq!(f.rule_id, "fr.accessibility.door_width_test");
    assert_eq!(f.object_ids, vec![p.levels[0].walls[0].openings[0].id]);
    assert_eq!(f.message_key, "finding-below-min");
    assert_eq!(
        f.values,
        json!({"property": "clear_width", "value": 730.0, "limit": 800.0, "unit": "mm"})
    );
    // Règle non vérifiée à cette date : le résultat le dit (REQ-05).
    assert_eq!(report.warnings.len(), 1);
    // Porte assez large, autre domaine, autre pays : aucun écart.
    assert!(
        check(&r, &project_with(vec![door(900.0)]), None, "2024-06-01")
            .findings
            .is_empty()
    );
    assert!(check(&r, &p, Some(&["surface".to_owned()]), "2024-06-01")
        .findings
        .is_empty());
    let mut be = p.clone();
    be.country = "BE".into();
    assert!(check(&r, &be, None, "2024-06-01").findings.is_empty());
    // Avant 2023, la limite était 770 : toujours un écart, règle vérifiée.
    let old = check(&r, &p, None, "2020-01-01");
    assert_eq!(old.findings[0].values["limit"], json!(770.0));
    assert!(old.warnings.is_empty());
}

fn rules_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/rules")
}

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            files(&p, out);
        } else if p.extension().is_some_and(|x| x == "json")
            && p.file_name().unwrap() != "schema.json"
            && p.file_name().unwrap() != "pack.schema.json"
        {
            out.push(p);
        }
    }
}

/// REQ-10 : tout fichier de `data/rules/` est valide et embarqué (la CI échoue sinon).
#[test]
fn req10_tous_les_fichiers_de_regles_sont_valides_et_embarques() {
    let root = rules_dir();
    let mut all = Vec::new();
    files(&root, &mut all);
    // Gabarit et exemple (S23.10) : contrôlés par tests/packs.rs et tests/country_guide.rs.
    all.retain(|p| {
        let rel = p.strip_prefix(&root).unwrap();
        let top = rel
            .components()
            .next()
            .unwrap()
            .as_os_str()
            .to_string_lossy();
        !plancraft_rules::NOT_SHIPPED.contains(&top.as_ref())
    });
    assert!(!all.is_empty());
    for path in &all {
        let rel = path
            .strip_prefix(&root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let text = std::fs::read_to_string(path).unwrap();
        let embedded = BUILTIN_FILES.iter().find(|(n, _)| *n == rel);
        // Manifeste de pack (S23.1) : contrôlé par tests/packs.rs.
        if rel.ends_with("/pack.json") {
            assert_eq!(embedded.map(|e| e.1), Some(text.as_str()), "{rel}");
            continue;
        }
        Referential::load(&[(rel.as_str(), text.as_str())])
            .unwrap_or_else(|e| panic!("{rel} : {:?}", e.params));
        let embedded = BUILTIN_FILES.iter().find(|(n, _)| *n == rel);
        assert_eq!(
            embedded.map(|e| e.1),
            Some(text.as_str()),
            "{rel} non embarqué"
        );
        // Rangé dans le dossier de son pays : data/rules/<pays>/<domaine>.json.
        let v: Value = serde_json::from_str(&text).unwrap();
        for r in v["rules"].as_array().unwrap() {
            let country = r["country"].as_str().unwrap().to_lowercase();
            let domain = r["domain"].as_str().unwrap();
            assert_eq!(rel, format!("{country}/{domain}.json"), "{}", r["id"]);
        }
    }
    assert_eq!(BUILTIN_FILES.len(), all.len());
}

#[test]
fn req12_pack_france() {
    let r = Referential::builtin();
    for name in ["habitable", "carrez"] {
        let found = r.find("FR", "surface", name, "2026-12-09").unwrap();
        assert_eq!(found.number("min_height"), Some(1800.0));
        assert_eq!(
            found.version.parameters["min_height"].unit.as_deref(),
            Some("mm")
        );
    }
    // Surface habitable relue sur R156-1 (S18.2) ; Carrez relue sur le décret n° 67-223
    // (S05.6).
    let habitable = r.find("FR", "surface", "habitable", "2026-12-09").unwrap();
    assert!(habitable.warning().is_none());
    assert_eq!(
        habitable.version.verified_by.as_deref(),
        Some("Association P'tite Tête")
    );
    let carrez = r.find("FR", "surface", "carrez", "2026-12-09").unwrap();
    assert!(carrez.warning().is_none());
    // Tolérance Carrez : version de 2014 relue, version antérieure non vérifiée.
    let t = "fr.surface.carrez_tolerance";
    assert!(r.get(t, "2026-12-09").unwrap().warning().is_none());
    assert!(r.get(t, "2010-01-01").unwrap().warning().is_some());
    assert!(r.in_force("FR", None, "2026-12-09").count() >= 2);
}

/// Paramètre liste d'une règle.
fn codes(r: &plancraft_rules::Resolved<'_>, name: &str) -> Vec<String> {
    r.version
        .parameters
        .get(name)
        .and_then(|p| p.value.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

/// Calcul de référence d'un cas chiffré, d'après les seuls paramètres de la règle.
fn evaluate(r: &plancraft_rules::Resolved<'_>, case: &Value) -> Value {
    let id = r.rule.id.as_str();
    let num = |v: &Value, k: &str| v[k].as_f64().unwrap();
    match id {
        "fr.surface.carrez_tolerance" => {
            let (stated, actual) = (num(case, "stated"), num(case, "actual"));
            json!((stated - actual) / stated > r.number("max_shortfall_ratio").unwrap() + 1e-12)
        }
        "fr.surface.habitable_minimum" => {
            let n = num(case, "occupants");
            let first = r.number("first_occupants").unwrap();
            let (a1, v1) = (
                r.number("area_per_first_occupant").unwrap(),
                r.number("volume_per_first_occupant").unwrap(),
            );
            let (a2, v2) = (
                r.number("area_per_extra_occupant").unwrap(),
                r.number("volume_per_extra_occupant").unwrap(),
            );
            let (area, volume) = if n <= first {
                (n * a1, n * v1)
            } else {
                (first * a1 + (n - first) * a2, first * v1 + (n - first) * v2)
            };
            json!([area, volume])
        }
        "fr.decence.main_room" => json!(case["rooms"].as_array().unwrap().iter().any(|room| {
            let (a, h) = (num(room, "area"), num(room, "height"));
            (a >= r.number("min_area").unwrap() && h >= r.number("min_ceiling_height").unwrap())
                || a * h / 1000.0 >= r.number("min_volume").unwrap() - 1e-9
        })),
        _ => {
            let skip: Vec<String> = [codes(r, "excluded"), codes(r, "deductions")].concat();
            let min = r.number("min_height");
            let inclusive = r
                .version
                .parameters
                .get("threshold_inclusive")
                .and_then(|p| p.value.as_bool())
                .unwrap_or(false);
            let total: f64 = case["zones"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|z| {
                    z["kind"]
                        .as_str()
                        .is_none_or(|k| !skip.iter().any(|s| s == k))
                })
                .filter(|z| match (min, z["height"].as_f64()) {
                    (Some(m), Some(h)) => {
                        if inclusive {
                            h > m
                        } else {
                            h >= m
                        }
                    }
                    _ => true,
                })
                .map(|z| num(z, "area"))
                .sum();
            match r.number("min_lot_area") {
                Some(m) if total < m => json!(0.0),
                _ => json!(total),
            }
        }
    }
}

/// S18.2/REQ-06 : au moins trois cas chiffrés par règle, dont un au seuil, tous justes avec les
/// paramètres saisis.
#[test]
fn s18_2_cas_chiffres() {
    let path = format!(
        "{}/tests/data/fr-cas-chiffres.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let data: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let r = Referential::builtin();
    let mut counts = std::collections::BTreeMap::new();
    for case in data["cases"].as_array().unwrap() {
        let id = case["rule"].as_str().unwrap();
        let rule = r.get(id, "2026-12-10").unwrap();
        let got = evaluate(&rule, case);
        let expected = &case["expected"];
        let ok = match (got.as_f64(), expected.as_f64()) {
            (Some(g), Some(e)) => (g - e).abs() < 1e-9,
            _ => &got == expected,
        };
        assert!(
            ok,
            "{id} « {} » : {got} au lieu de {expected}",
            case["name"]
        );
        *counts.entry(id.to_owned()).or_insert(0) += 1;
    }
    let ids: Vec<String> = r
        .in_force("FR", None, "2026-12-10")
        .filter(|x| ["surface", "decence"].contains(&x.rule.domain.as_str()))
        .map(|x| x.rule.id.clone())
        .collect();
    assert_eq!(ids.len(), 7, "{ids:?}");
    for id in ids {
        assert!(
            counts.get(&id).copied().unwrap_or(0) >= 3,
            "{id} : moins de 3 cas"
        );
    }
}
