//! Tests de la story S01.1 côté commandes (`project.new`, `project.describe_schema`).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use plancraft_commands::project::format_error;
use plancraft_commands::{codes, i18n, registry, Env, Kind, Workspace};
use plancraft_model::{read_project, write_project, FormatError, LengthUnit, SCHEMA_VERSION};
use serde_json::{json, Value};

/// Environnement déterministe : instant fixe, aléa compté.
struct FixedEnv(AtomicU64);
impl Env for FixedEnv {
    fn now_millis(&self) -> i64 {
        1_796_651_100_000 // 2026-12-07T13:45:00Z
    }
    fn random_bytes(&self) -> [u8; 10] {
        let n = self.0.fetch_add(1, Ordering::SeqCst);
        let mut b = [0u8; 10];
        b[2..].copy_from_slice(&n.to_be_bytes());
        b
    }
}

fn workspace() -> Workspace {
    Workspace::new(Arc::new(FixedEnv(AtomicU64::new(1))))
}

fn new_project(ws: &mut Workspace, input: Value) -> Value {
    registry().execute("project.new", input, ws).unwrap().output
}

#[test]
fn req04_req11_nouveau_projet_france() {
    let mut ws = workspace();
    let out = new_project(&mut ws, json!({"name": "Essai", "country": "FR"}));
    assert_eq!(out["doc"], "doc-1");
    let p = &ws.docs["doc-1"].project;
    assert_eq!(out["project_id"], json!(p.id));
    assert_eq!(p.id.get_version_num(), 7, "identifiant UUID v7");
    assert_eq!(p.levels.len(), 1);
    assert_eq!(p.levels[0].name, "RDC");
    assert_eq!(p.levels[0].elevation, 0.0);
    assert_eq!(p.language, "fr-FR");
    assert_eq!(p.display_units.length, LengthUnit::Centimeter);
    assert_eq!(
        serde_json::to_value(p.display_units.area).unwrap(),
        "square_meter"
    );
    assert_eq!(p.created_at.0, "2026-12-07T13:45:00Z");
    assert_eq!(p.schema_version, SCHEMA_VERSION);
    // Écrit, il contient les champs du projet et les niveaux, et se relit à l'identique
    let bytes = write_project(p);
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    for key in [
        "schema_version",
        "id",
        "name",
        "country",
        "language",
        "display_units",
        "created_at",
        "modified_at",
        "levels",
    ] {
        assert!(v.get(key).is_some(), "{key}");
    }
    assert_eq!(&read_project(&bytes).unwrap(), p);
}

#[test]
fn req11_defauts_et_documents_distincts() {
    let mut ws = workspace();
    new_project(&mut ws, json!({"name": "Sans pays"}));
    assert_eq!(ws.docs["doc-1"].project.country, "FR");
    let out = new_project(
        &mut ws,
        json!({"name": "US", "country": "US", "language": "en-US"}),
    );
    assert_eq!(out["doc"], "doc-2");
    let us = &ws.docs["doc-2"].project;
    assert_eq!(us.display_units.length, LengthUnit::FootInch);
    assert_ne!(us.id, ws.docs["doc-1"].project.id);
    assert_ne!(us.levels[0].id, us.id);
}

#[test]
fn project_new_entrees_refusees() {
    let reg = registry();
    let mut ws = workspace();
    for (input, path) in [
        (json!({"name": ""}), "/name"),
        (json!({"name": "a", "country": "France"}), "/country"),
        (json!({"name": "a", "langue": "fr"}), ""),
    ] {
        let e = reg.execute("project.new", input, &mut ws).unwrap_err();
        assert_eq!(
            (e.code.as_str(), e.path.as_str()),
            (codes::INVALID_INPUT, path)
        );
    }
    let e = reg
        .execute(
            "project.new",
            json!({"name": "a", "template_id": "t1"}),
            &mut ws,
        )
        .unwrap_err();
    assert_eq!(e.code, "template_not_found");
    assert!(ws.docs.is_empty(), "aucun document créé sur erreur");
}

#[test]
fn req12_schema_consultable() {
    let reg = registry();
    let out = reg
        .execute("project.describe_schema", json!({}), &mut workspace())
        .unwrap()
        .output;
    assert_eq!(out["schema_version"], json!(SCHEMA_VERSION));
    assert_eq!(
        out["schema"]["$schema"],
        "https://json-schema.org/draft/2020-12/schema"
    );
    assert_eq!(out["schema"], plancraft_model::project_schema());
}

#[test]
fn natures_et_messages() {
    let reg = registry();
    let list = reg
        .execute("command.list", json!({}), &mut workspace())
        .unwrap()
        .output;
    let kind = |n: &str| {
        list["commands"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["name"] == n)
            .unwrap()["kind"]
            .clone()
    };
    assert_eq!(kind("project.new"), json!(Kind::Session));
    assert_eq!(kind("project.describe_schema"), "read");
    for key in [
        "project-new-summary",
        "project-describe-schema-summary",
        "error-schema-too-new",
        "error-invalid-project",
        "error-template-not-found",
    ] {
        assert!(i18n::has_key("fr", key), "{key}");
    }
}

#[test]
fn erreurs_de_format_traduites() {
    let e = format_error(FormatError {
        code: FormatError::SCHEMA_TOO_NEW,
        path: "/schema_version".into(),
        detail: String::new(),
        found_version: Some(9),
    });
    assert_eq!(e.code, "schema_too_new");
    let msg = e.message("fr");
    assert!(
        msg.contains('9') && msg.contains(&SCHEMA_VERSION.to_string()),
        "{msg}"
    );
    let bad = read_project(br#"{"schema_version": 1, "levels": "x"}"#).unwrap_err();
    let e = format_error(bad);
    assert_eq!(e.code, "invalid_project");
    assert!(!e.message("fr").contains("{ $"));
}
