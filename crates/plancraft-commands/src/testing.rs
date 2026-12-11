//! Commandes de test, absentes du registre publié (S02.6).
//!
//! `test.long_task` simule une commande longue (import, export) : elle avance par étapes,
//! publie sa progression et s'arrête dès que l'annulation est demandée. Le serveur MCP et la CLI
//! ne l'enregistrent que si la variable d'environnement [`TEST_COMMANDS_ENV`] est posée : elle
//! sert aux tests d'intégration des tâches MCP et de l'option `--progress`.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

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

/// Ajoute les commandes de test au registre.
pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(TestLongTask)
}

/// Vrai si la variable [`TEST_COMMANDS_ENV`] demande les commandes de test.
pub fn enabled() -> bool {
    std::env::var_os(TEST_COMMANDS_ENV).is_some_and(|v| !v.is_empty() && v != "0")
}
