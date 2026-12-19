//! Tests de la story S02.1 (tableau « Vérification »). Les commandes `test.*` n'existent que ici.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use plancraft_commands::{
    codes, i18n, CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry, Session,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Contexte d'essai : un compteur et un journal.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
struct Ctx {
    counter: i64,
    log: Vec<String>,
}

// --- test.echo (lecture) -------------------------------------------------------------------

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct EchoIn {
    text: String,
}
#[derive(Serialize, JsonSchema)]
struct EchoOut {
    text: String,
}
struct Echo(Arc<AtomicUsize>);
impl CommandInfo for Echo {
    type Input = EchoIn;
    type Output = EchoOut;
    const NAME: &'static str = "test.echo";
    const SUMMARY_KEY: &'static str = "test-echo-summary";
}
impl Query<Ctx> for Echo {
    fn run(&self, input: EchoIn, _: &Ctx) -> Result<EchoOut, CommandError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(EchoOut { text: input.text })
    }
}

// --- test.counter.add (modifiante) ---------------------------------------------------------

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct AddIn {
    n: i64,
}
#[derive(Serialize, JsonSchema)]
struct AddOut {
    counter: i64,
}
struct Add;
impl CommandInfo for Add {
    type Input = AddIn;
    type Output = AddOut;
    const NAME: &'static str = "test.counter.add";
    const SUMMARY_KEY: &'static str = "test-counter-add-summary";
    const ERRORS: &'static [&'static str] = &["counter_overflow"];
}
impl Mutation<Ctx> for Add {
    fn run(&self, input: AddIn, ctx: &mut Ctx) -> Result<Done<AddOut>, CommandError> {
        ctx.counter = ctx
            .counter
            .checked_add(input.n)
            .ok_or_else(|| CommandError::new("counter_overflow").at("/n"))?;
        Ok(Done {
            output: AddOut {
                counter: ctx.counter,
            },
            inverse: Inverse::new(Self::NAME, AddIn { n: -input.n }),
        })
    }
}

// --- test.fail_after_write (modifie puis échoue) -------------------------------------------

#[derive(Deserialize, JsonSchema)]
struct Empty {}
struct FailAfterWrite;
impl CommandInfo for FailAfterWrite {
    type Input = Empty;
    type Output = AddOut;
    const NAME: &'static str = "test.fail_after_write";
    const SUMMARY_KEY: &'static str = "test-fail-summary";
    const ERRORS: &'static [&'static str] = &["test_failure"];
}
impl Mutation<Ctx> for FailAfterWrite {
    fn run(&self, _: Empty, ctx: &mut Ctx) -> Result<Done<AddOut>, CommandError> {
        ctx.counter += 1000;
        ctx.log.push("écrit avant l'échec".into());
        Err(CommandError::new("test_failure"))
    }
}

// --- test.session.reset (session : sans inverse) ------------------------------------------

struct Reset;
impl CommandInfo for Reset {
    type Input = Empty;
    type Output = AddOut;
    const NAME: &'static str = "test.session.reset";
    const SUMMARY_KEY: &'static str = "test-reset-summary";
}
impl Session<Ctx> for Reset {
    fn run(&self, _: Empty, ctx: &mut Ctx) -> Result<AddOut, CommandError> {
        if !ctx.log.is_empty() {
            ctx.counter = 0;
            return Err(CommandError::new("test_failure"));
        }
        ctx.counter = 0;
        Ok(AddOut { counter: 0 })
    }
}

/// Commande factice pour tester les noms refusés.
macro_rules! named {
    ($ty:ident, $name:expr) => {
        struct $ty;
        impl CommandInfo for $ty {
            type Input = Empty;
            type Output = AddOut;
            const NAME: &'static str = $name;
            const SUMMARY_KEY: &'static str = "x";
        }
        impl Query<Ctx> for $ty {
            fn run(&self, _: Empty, ctx: &Ctx) -> Result<AddOut, CommandError> {
                Ok(AddOut {
                    counter: ctx.counter,
                })
            }
        }
    };
}
named!(BadCase, "Wall.Create");
named!(OneSegment, "wall");
named!(DigitDomain, "3d.view");
named!(Zeta, "zeta.read");
named!(Alpha, "alpha.read");

fn registry() -> (Registry<Ctx>, Arc<AtomicUsize>) {
    let calls = Arc::new(AtomicUsize::new(0));
    let mut reg = Registry::new();
    reg.register_query(Echo(calls.clone())).unwrap();
    reg.register_mutation(Add).unwrap();
    reg.register_mutation(FailAfterWrite).unwrap();
    (reg, calls)
}

fn err(reg: &Registry<Ctx>, name: &str, input: Value) -> CommandError {
    reg.execute(name, input, &mut Ctx::default()).unwrap_err()
}

#[test]
fn req01_nom_domaine_verbe() {
    let mut reg = Registry::<Ctx>::new();
    assert_eq!(
        reg.register_query(BadCase).unwrap_err().code,
        codes::INVALID_COMMAND_NAME
    );
    assert_eq!(
        reg.register_query(OneSegment).unwrap_err().code,
        codes::INVALID_COMMAND_NAME
    );
    assert!(!reg.names().contains(&"Wall.Create"));
    // Un segment après le domaine peut commencer par un chiffre (`view.3d.set_camera`, S06.2),
    // pas le domaine.
    assert_eq!(
        reg.register_query(DigitDomain).unwrap_err().code,
        codes::INVALID_COMMAND_NAME
    );
    assert!(plancraft_commands::is_valid_name("view.3d.set_camera"));
}

#[test]
fn req02_nom_unique() {
    let (mut reg, calls) = registry();
    let e = reg.register_query(Echo(calls)).unwrap_err();
    assert_eq!(e.code, codes::COMMAND_DUPLICATE);
    assert_eq!(e.params["name"], "test.echo");
}

#[test]
fn req03_schemas_2020_12() {
    let (reg, _) = registry();
    let out = reg
        .execute(
            "command.describe",
            json!({"name": "test.echo"}),
            &mut Ctx::default(),
        )
        .unwrap()
        .output;
    for key in ["input_schema", "output_schema"] {
        assert_eq!(
            out[key]["$schema"], "https://json-schema.org/draft/2020-12/schema",
            "{key}"
        );
    }
    assert_eq!(out["input_schema"]["properties"]["text"]["type"], "string");
}

#[test]
fn req04_req05_entree_invalide_avant_appel() {
    let (reg, calls) = registry();
    let e = err(&reg, "test.echo", json!({"text": 42}));
    assert_eq!(e.code, codes::INVALID_INPUT);
    assert_eq!(e.path, "/text");
    assert_eq!(
        calls.load(Ordering::SeqCst),
        0,
        "commande appelée malgré une entrée invalide"
    );
    // Champ manquant : chemin racine, champ inconnu refusé
    assert_eq!(err(&reg, "test.echo", json!({})).code, codes::INVALID_INPUT);
    assert_eq!(
        err(&reg, "test.echo", json!({"text": "a", "x": 1})).code,
        codes::INVALID_INPUT
    );
    // Entrée valide : appelée une fois
    reg.execute("test.echo", json!({"text": "a"}), &mut Ctx::default())
        .unwrap();
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[test]
fn req06_projet_intact_apres_echec() {
    let (reg, _) = registry();
    let mut ctx = Ctx {
        counter: 7,
        log: vec!["initial".into()],
    };
    let before = serde_json::to_vec(&ctx).unwrap();
    let e = reg
        .execute("test.fail_after_write", json!({}), &mut ctx)
        .unwrap_err();
    assert_eq!(e.code, "test_failure");
    assert_eq!(serde_json::to_vec(&ctx).unwrap(), before);
    // Même garantie pour une erreur métier d'une commande modifiante
    let mut ctx = Ctx {
        counter: i64::MAX,
        log: vec![],
    };
    let before = serde_json::to_vec(&ctx).unwrap();
    assert_eq!(
        reg.execute("test.counter.add", json!({"n": 1}), &mut ctx)
            .unwrap_err()
            .code,
        "counter_overflow"
    );
    assert_eq!(serde_json::to_vec(&ctx).unwrap(), before);
}

#[test]
fn req07_req13_liste_avec_nature() {
    let (reg, _) = registry();
    let out = reg
        .execute("command.list", json!({}), &mut Ctx::default())
        .unwrap()
        .output;
    let kind = |name: &str| {
        out["commands"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["name"] == name)
            .unwrap()["kind"]
            .clone()
    };
    assert_eq!(kind("test.echo"), "read");
    assert_eq!(kind("test.counter.add"), "write");
    assert_eq!(kind("command.list"), "read");
    assert_eq!(kind("command.describe"), "read");
}

#[test]
fn req08_inverse_restaure() {
    let (reg, _) = registry();
    let mut ctx = Ctx {
        counter: 10,
        log: vec![],
    };
    let outcome = reg
        .execute("test.counter.add", json!({"n": 3}), &mut ctx)
        .unwrap();
    assert_eq!(ctx.counter, 13);
    assert_eq!(outcome.output, json!({"counter": 13}));
    let inverse = outcome
        .inverse
        .expect("une commande modifiante rend son inverse");
    let undo = reg.undo(&inverse, &mut ctx).unwrap();
    assert_eq!(ctx.counter, 10);
    // L'inverse de l'inverse rétablit
    reg.undo(&undo.inverse.unwrap(), &mut ctx).unwrap();
    assert_eq!(ctx.counter, 13);
    // Une lecture ne rend pas d'inverse
    assert!(reg
        .execute("test.echo", json!({"text": "a"}), &mut ctx)
        .unwrap()
        .inverse
        .is_none());
}

#[test]
fn req09_commande_inconnue() {
    let (reg, _) = registry();
    let e = err(&reg, "nope.nope", json!({}));
    assert_eq!(e.code, codes::COMMAND_NOT_FOUND);
    assert_eq!(e.params["name"], "nope.nope");
    let e = err(&reg, "command.describe", json!({"name": "nope.nope"}));
    assert_eq!(e.code, codes::COMMAND_NOT_FOUND);
}

#[test]
fn req10_erreur_structuree() {
    let (reg, _) = registry();
    for e in [
        err(&reg, "nope.nope", json!({})),
        err(&reg, "test.echo", json!({"text": 42})),
        err(&reg, "test.fail_after_write", json!({})),
    ] {
        let v = serde_json::to_value(&e).unwrap();
        let mut keys: Vec<_> = v.as_object().unwrap().keys().cloned().collect();
        keys.sort();
        assert_eq!(keys, ["code", "message_key", "params", "path"]);
        assert!(v["params"].is_object());
    }
}

#[test]
fn req11_message_francais() {
    let (reg, _) = registry();
    let e = err(&reg, "test.echo", json!({"text": 42}));
    assert_eq!(e.message_key, "error-invalid-input");
    let msg = e.message("fr");
    assert!(!msg.is_empty());
    assert!(
        !msg.contains("error-") && !msg.contains("{ $"),
        "clé ou variable brute : {msg}"
    );
    assert!(msg.contains("test.echo") && msg.contains("/text"), "{msg}");
    // Toutes les erreurs du registre ont un message français
    for code in [
        codes::COMMAND_NOT_FOUND,
        codes::COMMAND_DUPLICATE,
        codes::INVALID_COMMAND_NAME,
        codes::INVALID_INPUT,
        codes::INVALID_OUTPUT,
    ] {
        assert!(
            i18n::has_key("fr", &plancraft_commands::message_key(code)),
            "{code}"
        );
    }
    assert!(i18n::has_key("fr", "command-list-summary"));
    assert!(i18n::has_key("fr", "command-describe-summary"));
}

#[test]
fn req12_repli_francais() {
    let (reg, _) = registry();
    let e = err(&reg, "test.echo", json!({"text": 42}));
    // Clé absente en anglais : texte français (les erreurs sont toutes traduites depuis S26.5,
    // le repli se vérifie sur un avertissement).
    let fr_only = "warning-archive-failed";
    assert!(
        !i18n::has_key("en", fr_only),
        "le test suppose la clé absente en anglais"
    );
    let args = serde_json::Map::new();
    assert_eq!(
        i18n::translate("en", fr_only, &args),
        i18n::translate("fr", fr_only, &args)
    );
    // Langue inconnue : français aussi ; clé traduite : anglais
    assert_eq!(e.message("xx"), e.message("fr"));
    let nf = err(&reg, "nope.nope", json!({}));
    assert_ne!(nf.message("en"), nf.message("fr"));
}

#[test]
fn req13_liste_triee() {
    let mut reg = Registry::<Ctx>::new();
    reg.register_query(Zeta).unwrap();
    reg.register_mutation(Add).unwrap();
    reg.register_query(Alpha).unwrap();
    let out = reg
        .execute("command.list", json!({}), &mut Ctx::default())
        .unwrap()
        .output;
    let names: Vec<_> = out["commands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "alpha.read",
            "command.describe",
            "command.list",
            "test.counter.add",
            "zeta.read"
        ]
    );
    assert!(out["commands"][0]["summary_key"].is_string());
}

#[test]
fn req14_description() {
    let (reg, _) = registry();
    let out = reg
        .execute(
            "command.describe",
            json!({"name": "test.counter.add"}),
            &mut Ctx::default(),
        )
        .unwrap()
        .output;
    assert_eq!(out["name"], "test.counter.add");
    assert_eq!(out["kind"], "write");
    assert_eq!(out["input_schema"]["properties"]["n"]["type"], "integer");
    assert_eq!(
        out["output_schema"]["properties"]["counter"]["type"],
        "integer"
    );
    let errors: Vec<_> = out["errors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e.as_str().unwrap())
        .collect();
    assert!(errors.contains(&"counter_overflow"));
    assert!(errors.contains(&codes::INVALID_INPUT));
}

#[test]
fn schemas_stables() {
    // S02.5 compare les schémas en CI : deux générations doivent être identiques à l'octet.
    let (a, _) = registry();
    let (b, _) = registry();
    let d = |r: &Registry<Ctx>| {
        serde_json::to_string(
            &r.execute(
                "command.describe",
                json!({"name": "test.counter.add"}),
                &mut Ctx::default(),
            )
            .unwrap()
            .output,
        )
        .unwrap()
    };
    assert_eq!(d(&a), d(&b));
}

#[test]
fn commande_de_session_sans_inverse_et_transactionnelle() {
    let mut reg = Registry::<Ctx>::new();
    reg.register_session(Reset).unwrap();
    let mut ctx = Ctx {
        counter: 5,
        log: vec![],
    };
    let out = reg
        .execute("test.session.reset", json!({}), &mut ctx)
        .unwrap();
    assert!(out.inverse.is_none());
    assert_eq!(ctx.counter, 0);
    let mut ctx = Ctx {
        counter: 5,
        log: vec!["x".into()],
    };
    assert!(reg
        .execute("test.session.reset", json!({}), &mut ctx)
        .is_err());
    assert_eq!(ctx.counter, 5);
    let list = reg
        .execute("command.list", json!({}), &mut ctx)
        .unwrap()
        .output;
    let c = list["commands"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "test.session.reset")
        .unwrap()
        .clone();
    assert_eq!(c["kind"], "session");
}
