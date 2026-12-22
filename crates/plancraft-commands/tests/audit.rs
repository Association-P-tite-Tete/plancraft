//! Tests de la story S26.5 : contrôle de complétude du registre (`command.audit`).

use plancraft_commands::audit::{audit, AuditInput, ExampleEnv, Exceptions};
use plancraft_commands::{
    registry, CommandError, CommandInfo, Done, Inverse, Mutation, Registry, Workspace,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

// --- test.audit.bare : commande sans exemple, sans traductions ni mode -----------------------

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct DocIn {
    doc: String,
}
#[derive(Serialize, JsonSchema)]
struct Empty {}

struct Bare;
impl CommandInfo for Bare {
    type Input = DocIn;
    type Output = Empty;
    const NAME: &'static str = "test.audit.bare";
    const SUMMARY_KEY: &'static str = "test-audit-bare-summary";
    const ERRORS: &'static [&'static str] = &["test_missing_key"];
}
impl Mutation<Workspace> for Bare {
    fn run(&self, input: DocIn, _ws: &mut Workspace) -> Result<Done<Empty>, CommandError> {
        Ok(Done {
            output: Empty {},
            inverse: Inverse::new(Self::NAME, input),
        })
    }
}

// --- test.audit.bad_inverse : exemple valide, inverse qui ne rend pas le projet d'origine ----

struct BadInverse;
impl CommandInfo for BadInverse {
    type Input = DocIn;
    type Output = Empty;
    const NAME: &'static str = "test.audit.bad_inverse";
    const SUMMARY_KEY: &'static str = "test-audit-bad-inverse-summary";
    const EXAMPLES: &'static [plancraft_commands::Example] = &[plancraft_commands::Example {
        input: r#"{"doc": "doc-1"}"#,
        output: "{}",
    }];
}
impl Mutation<Workspace> for BadInverse {
    fn run(&self, input: DocIn, ws: &mut Workspace) -> Result<Done<Empty>, CommandError> {
        let ext = &mut ws.doc_mut(&input.doc)?.project.extensions;
        let n = ext.get("test.n").and_then(Value::as_i64).unwrap_or(0) + 1;
        ext.insert("test.n".into(), n.into());
        // L'« inverse » rejoue la commande : le compteur monte encore.
        Ok(Done {
            output: Empty {},
            inverse: Inverse::new(Self::NAME, input),
        })
    }
}

fn reg() -> Registry<Workspace> {
    let mut reg = registry();
    reg.register_mutation(Bare).unwrap();
    reg.register_mutation(BadInverse).unwrap();
    reg
}

fn missing(reg: &Registry<Workspace>, name: &str, checks: &[&str]) -> Vec<(String, String)> {
    let input = AuditInput {
        names: Some(vec![name.to_owned()]),
        checks: Some(checks.iter().map(|c| (*c).to_owned()).collect()),
    };
    let out = audit(reg, &input, &Exceptions::default()).unwrap();
    out.commands[0]
        .missing
        .iter()
        .map(|m| (m.check.clone(), m.detail.clone()))
        .collect()
}

/// REQ-01, REQ-03, REQ-04, REQ-06 : chaque manque de la commande témoin est nommé.
#[test]
fn incomplete_command_reports_each_gap() {
    let reg = reg();
    let m = missing(
        &reg,
        "test.audit.bare",
        &["example", "error_key", "mode", "summary"],
    );
    let has = |check: &str, detail: &str| m.iter().any(|(c, d)| c == check && d.contains(detail));
    assert!(has("example", "aucun exemple"), "{m:?}");
    assert!(has("error_key", "test_missing_key (fr)"), "{m:?}");
    assert!(has("error_key", "test_missing_key (en)"), "{m:?}");
    assert!(has("mode", "marks.json"), "{m:?}");
    assert!(has("summary", "fr") && has("summary", "en"), "{m:?}");
}

/// REQ-02 : l'exemple de `wall.create` s'exécute et sa sortie respecte le schéma.
#[test]
fn wall_create_example_runs_and_matches_schema() {
    let reg = reg();
    assert!(missing(&reg, "wall.create", &["example", "example_run"]).is_empty());
}

/// REQ-05 : l'exemple de `wall.create` puis son inverse rendent le projet d'origine.
#[test]
fn wall_create_inverse_restores_project() {
    let reg = reg();
    assert!(missing(&reg, "wall.create", &["inverse"]).is_empty());
}

/// REQ-05 : un inverse faux est détecté, avec la première différence.
#[test]
fn wrong_inverse_is_reported() {
    let reg = reg();
    let m = missing(&reg, "test.audit.bad_inverse", &["inverse"]);
    assert_eq!(m.len(), 1, "{m:?}");
    assert!(m[0].1.contains("projet différent"), "{m:?}");
    assert!(m[0].1.contains("/doc-1/extensions"), "{m:?}");
}

/// REQ-07 : `command.audit` ne contrôle que les commandes demandées.
#[test]
fn names_filter_limits_the_report() {
    let mut ws = Workspace::new(std::sync::Arc::new(ExampleEnv::default()));
    let out = reg()
        .execute(
            "command.audit",
            json!({"names": ["wall.create", "command.list"], "checks": ["summary"]}),
            &mut ws,
        )
        .unwrap()
        .output;
    assert_eq!(out["total"], 2);
    assert_eq!(out["commands"][0]["name"], "command.list");
    assert_eq!(out["commands"][1]["name"], "wall.create");
    assert_eq!(out["failing"], 0);
}

/// Un contrôle inconnu est refusé ; une commande inconnue aussi.
#[test]
fn unknown_check_or_command_is_refused() {
    let mut ws = Workspace::new(std::sync::Arc::new(ExampleEnv::default()));
    let reg = reg();
    let err = reg
        .execute("command.audit", json!({"checks": ["nope"]}), &mut ws)
        .unwrap_err();
    assert_eq!(err.code, "invalid_input");
    let err = reg
        .execute("command.audit", json!({"names": ["nope.nope"]}), &mut ws)
        .unwrap_err();
    assert_eq!(err.code, "command_not_found");
}

/// REQ-08 : une exception couvre le manque ; la commande n'est plus en échec.
#[test]
fn exception_covers_gap() {
    let reg = reg();
    let ex = Exceptions::parse(
        r#"{"exceptions": [{"name": "test.audit.bare", "check": "example",
            "reason": "test", "story": "S26.5"}]}"#,
    )
    .unwrap();
    let input = AuditInput {
        names: Some(vec!["test.audit.bare".into()]),
        checks: Some(vec!["example".into()]),
    };
    let out = audit(&reg, &input, &ex).unwrap();
    assert_eq!(out.failing, 0);
    assert!(out.commands[0].missing[0].excepted);
}

/// REQ-09 : une exception sans story, sans raison ou d'un contrôle inconnu est refusée.
#[test]
fn exception_without_story_is_rejected() {
    for (bad, what) in [
        (
            r#"{"name": "a.b", "check": "example", "reason": "r", "story": ""}"#,
            "story",
        ),
        (
            r#"{"name": "a.b", "check": "example", "reason": "r", "story": "plus tard"}"#,
            "story",
        ),
        (
            r#"{"name": "a.b", "check": "example", "reason": " ", "story": "S1.2"}"#,
            "raison",
        ),
        (
            r#"{"name": "a.b", "check": "nope", "reason": "r", "story": "S1.2"}"#,
            "contrôle",
        ),
    ] {
        let err = Exceptions::parse(&format!(r#"{{"exceptions": [{bad}]}}"#)).unwrap_err();
        assert!(err.contains(what), "{err}");
    }
    let err = Exceptions::parse(
        r#"{"exceptions": [{"name": "a.b", "check": "example", "reason": "r"}]}"#,
    )
    .unwrap_err();
    assert!(err.contains("story"), "{err}");
}

/// REQ-08 : le registre complet n'a aucun manque hors exceptions, et les exceptions du dépôt
/// sont valides.
#[test]
fn full_registry_has_no_gap_outside_exceptions() {
    let reg = registry();
    let out = audit(
        &reg,
        &AuditInput::default(),
        plancraft_commands::audit::exceptions(),
    )
    .unwrap();
    let failing: Vec<_> = out
        .commands
        .iter()
        .filter(|c| c.missing.iter().any(|m| !m.excepted))
        .collect();
    assert!(failing.is_empty(), "{failing:#?}");
}
