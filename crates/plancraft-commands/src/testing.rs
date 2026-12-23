//! Commandes de test, absentes du registre publié (S02.6).
//!
//! `test.long_task` simule une commande longue (import, export) : elle avance par étapes,
//! publie sa progression et s'arrête dès que l'annulation est demandée. Le serveur MCP et la CLI
//! ne l'enregistrent que si la variable d'environnement [`TEST_COMMANDS_ENV`] est posée : elle
//! sert aux tests d'intégration des tâches MCP et de l'option `--progress`.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::confirm::{ConfirmChoice, ConfirmPoint, Preview};
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Registry, Workspace};

/// Variable d'environnement qui ajoute les commandes de test au registre.
pub const TEST_COMMANDS_ENV: &str = "PLANCRAFT_TEST_COMMANDS";

/// Clé de traduction du message de progression de `test.long_task`.
pub const PROGRESS_KEY: &str = "test-long-task-progress";

fn default_duration() -> u64 {
    3_000
}

fn default_steps() -> u32 {
    10
}

/// Entrée de `test.long_task`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LongTaskInput {
    /// Document modifié pendant le travail (avec `rename`), pour vérifier qu'une tâche annulée
    /// le laisse intact.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc: Option<String>,
    /// Nouveau nom du projet, posé au début du travail.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rename: Option<String>,
    /// Durée totale, en millisecondes.
    #[serde(default = "default_duration")]
    #[schemars(range(max = 60000))]
    pub duration_ms: u64,
    /// Nombre d'étapes ; la progression est publiée après chacune.
    #[serde(default = "default_steps")]
    #[schemars(range(min = 1, max = 100))]
    pub steps: u32,
    /// Étape à laquelle la commande échoue (code `test_failure`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fail_at: Option<u32>,
}

/// Sortie de `test.long_task`.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct LongTaskOutput {
    /// Étapes faites.
    pub steps_done: u32,
}

pub struct TestLongTask;
impl CommandInfo for TestLongTask {
    type Input = LongTaskInput;
    type Output = LongTaskOutput;
    const NAME: &'static str = "test.long_task";
    const SUMMARY_KEY: &'static str = "test-long-task-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "cancelled", "test_failure"];
    const LONG_RUNNING: bool = true;
}

impl Mutation<Workspace> for TestLongTask {
    fn run(
        &self,
        input: LongTaskInput,
        ws: &mut Workspace,
    ) -> Result<Done<LongTaskOutput>, CommandError> {
        let mut inverse = LongTaskInput {
            doc: None,
            rename: None,
            duration_ms: 0,
            steps: 1,
            fail_at: None,
        };
        if let (Some(doc), Some(name)) = (&input.doc, &input.rename) {
            let p = &mut ws.doc_mut(doc)?.project;
            inverse.doc = Some(doc.clone());
            inverse.rename = Some(std::mem::replace(&mut p.name, name.clone()));
        }
        let pause = input.duration_ms / u64::from(input.steps);
        for step in 1..=input.steps {
            // Jeton d'annulation vérifié avant chaque étape (annulation coopérative).
            ws.progress(percent(step - 1, input.steps), PROGRESS_KEY)?;
            pause_ms(pause);
            if input.fail_at == Some(step) {
                return Err(CommandError::new("test_failure").param("step", step));
            }
        }
        ws.progress(100, PROGRESS_KEY)?;
        Ok(Done {
            output: LongTaskOutput {
                steps_done: input.steps,
            },
            inverse: Inverse::new(Self::NAME, inverse),
        })
    }
}

fn percent(done: u32, total: u32) -> u8 {
    (u64::from(done) * 100 / u64::from(total.max(1))) as u8
}

#[cfg(not(target_arch = "wasm32"))]
fn pause_ms(ms: u64) {
    std::thread::sleep(std::time::Duration::from_millis(ms));
}

#[cfg(target_arch = "wasm32")]
fn pause_ms(_ms: u64) {}

/// Entrée de `test.confirm`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConfirmInput {
    pub doc: String,
    /// Nouveau nom du projet, posé seulement si la proposition est acceptée.
    pub name: String,
}

/// Sortie de `test.confirm`.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ConfirmOutput {
    /// Choix retenu.
    pub choice: String,
}

/// Point de validation de `test.confirm` : « appliquer ? », avec aperçu.
pub const APPLY: ConfirmPoint = ConfirmPoint {
    id: "apply",
    question_key: "confirm-test-apply",
    choices: &[
        ConfirmChoice {
            id: "yes",
            label_key: "confirm-choice-yes",
        },
        ConfirmChoice {
            id: "no",
            label_key: "confirm-choice-no",
        },
    ],
    default: "yes",
    preview: true,
};

/// `test.confirm` (S02.7) : renomme le projet après validation.
pub struct TestConfirm;
impl CommandInfo for TestConfirm {
    type Input = ConfirmInput;
    type Output = ConfirmOutput;
    const NAME: &'static str = "test.confirm";
    const SUMMARY_KEY: &'static str = "test-confirm-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        crate::confirm::INPUT_REQUIRED,
        crate::confirm::DECLINED,
    ];
    const CONFIRMS: &'static [ConfirmPoint] = &[APPLY];
}

impl Mutation<Workspace> for TestConfirm {
    fn run(
        &self,
        input: ConfirmInput,
        ws: &mut Workspace,
    ) -> Result<Done<ConfirmOutput>, CommandError> {
        // La proposition est posée sur la copie de travail, montrée, puis validée.
        let old = std::mem::replace(
            &mut ws.doc_mut(&input.doc)?.project.name,
            input.name.clone(),
        );
        let mut params = serde_json::Map::new();
        params.insert("name".into(), input.name.clone().into());
        let preview = Preview {
            doc: input.doc.clone(),
            level_id: None,
        };
        let choice = ws.ask(&APPLY, params, Some(preview))?;
        if choice == "no" {
            return Err(CommandError::new(crate::confirm::DECLINED).param("point", APPLY.id));
        }
        Ok(Done {
            output: ConfirmOutput {
                choice: choice.to_owned(),
            },
            // L'annulation repasse par la même commande, en mode automatique (historique).
            inverse: Inverse::new(
                Self::NAME,
                ConfirmInput {
                    doc: input.doc,
                    name: old,
                },
            ),
        })
    }
}

/// Ajoute les commandes de test au registre.
/// Entrée de `test.panic`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PanicInput {
    /// Message de la panne (le rapport d'incident doit le nettoyer, S25.10/REQ-07).
    #[serde(default)]
    pub message: String,
}

/// `test.panic` : provoque une panne du programme, pour essayer le rapport d'incident
/// (S25.10/REQ-06).
pub struct TestPanic;
impl CommandInfo for TestPanic {
    type Input = PanicInput;
    type Output = serde_json::Value;
    const NAME: &'static str = "test.panic";
    const SUMMARY_KEY: &'static str = "test-panic-summary";
}
impl crate::Session<Workspace> for TestPanic {
    fn run(&self, input: PanicInput, _: &mut Workspace) -> Result<serde_json::Value, CommandError> {
        panic!("test.panic : {}", input.message);
    }
}

/// Entrée de `test.check`, contrôle d'essai marqué pour `checks.run` (S24.13/REQ-03, REQ-06).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(extend("x-plancraft-check" = {"output": "findings"}))]
pub struct CheckInput {
    pub doc: String,
}

/// Contrôle d'essai : un conseil sur le projet ; échoue (`test_failure`) quand le nom du projet
/// commence par `fail`.
pub struct TestCheck;
impl CommandInfo for TestCheck {
    type Input = CheckInput;
    type Output = serde_json::Value;
    const NAME: &'static str = "test.check";
    const SUMMARY_KEY: &'static str = "test-check-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "test_failure"];
}
impl crate::Query<Workspace> for TestCheck {
    fn run(&self, input: CheckInput, ws: &Workspace) -> Result<serde_json::Value, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        if p.name.starts_with("fail") {
            return Err(CommandError::new("test_failure"));
        }
        Ok(serde_json::json!({ "findings": [{
            "rule_id": "test.rule",
            "severity": "info",
            "message_key": "test-check-finding",
            "object_ids": [],
            "values": {"property": "test", "value": 1.0, "limit": 2.0}
        }] }))
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_session(TestPanic)?;
    reg.register_mutation(TestLongTask)?;
    reg.register_mutation(TestConfirm)?;
    reg.register_query(TestCheck)
}

/// Vrai si la variable [`TEST_COMMANDS_ENV`] demande les commandes de test.
pub fn enabled() -> bool {
    std::env::var_os(TEST_COMMANDS_ENV).is_some_and(|v| !v.is_empty() && v != "0")
}
