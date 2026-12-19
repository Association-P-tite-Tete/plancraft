//! S02.5 : catalogue des commandes généré depuis le registre.

mod common;

use std::path::{Path, PathBuf};

use assert_cmd::Command;
use common::TempDir;
use plancraft_cli::catalogue::{self, check_examples, generate, Notes};
use plancraft_commands::{CommandError, CommandInfo, Example, Query, Workspace};
use plancraft_render::command::registry;
use predicates::prelude::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

fn repo_docs() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs")
}

fn cli() -> Command {
    Command::cargo_bin("plancraft-cli").unwrap()
}

fn generated() -> String {
    let notes = std::fs::read_to_string(repo_docs().join(catalogue::NOTES_FILE)).unwrap();
    generate(&registry(), &Notes::parse(&notes)).markdown
}

#[test]
fn req01_req06_ecrit_le_catalogue_et_les_schemas() {
    let d = TempDir::new("catalogue-ecrit");
    let dir = d.0.to_string_lossy().into_owned();
    cli()
        .args(["docs", "commands", "--dir", &dir])
        .assert()
        .success();
    let md = std::fs::read_to_string(d.0.join("commands.md")).unwrap();
    assert!(md.starts_with("# Catalogue des commandes\n"));
    let schema = std::fs::read_to_string(d.0.join("commands/level.create.schema.json")).unwrap();
    let schema: serde_json::Value = serde_json::from_str(&schema).unwrap();
    assert_eq!(schema["title"], "level.create");
    assert_eq!(schema["kind"], "write");
    assert!(schema["input"]["properties"]["storey_height"].is_object());
    assert!(schema["output"]["properties"]["level_id"].is_object());
    // Un schéma par commande, rien d'autre.
    let count = std::fs::read_dir(d.0.join("commands")).unwrap().count();
    assert_eq!(count, registry().names().len());
}

#[test]
fn req02_contenu_de_chaque_commande() {
    let md = generated();
    let section = md
        .split("### `command.list`")
        .nth(1)
        .and_then(|s| s.split("\n### ").next())
        .expect("section command.list");
    assert!(section.contains("**read** : Liste toutes les commandes du registre"));
    assert!(section.contains("| `trade` | texte ou `null` | non |"));
    assert!(section.contains("| `commands` | tableau de ListedCommand | oui |"));
    assert!(section.contains("Erreurs : `command_not_found`, `invalid_input`."));
    for name in registry().names() {
        assert!(md.contains(&format!("### `{name}`")), "{name} absent");
    }
}

#[test]
fn req03_domaines_tries() {
    let md = generated();
    let pos = |s: &str| md.find(s).unwrap_or_else(|| panic!("{s} absent"));
    assert!(pos("## Historique (`history.*`)") < pos("## Niveaux (`level.*`)"));
    assert!(pos("## Niveaux (`level.*`)") < pos("## Projet (`project.*`)"));
    assert!(pos("### `level.create`") < pos("### `level.delete`"));
    assert!(pos("### `level.list`") < pos("### `level.update`"));
    // Domaine sans texte tenu à la main : titre tiré du préfixe.
    let bare = generate(&registry(), &Notes::default()).markdown;
    assert!(bare.contains("## Level (`level.*`)"));
}

#[test]
fn req04_exemple_d_appel_et_sortie() {
    let md = generated();
    assert!(md.contains("plancraft-cli run --project maison.plancraft --command level.list '{}'"));
    assert!(md.contains("plancraft-cli run --command project.new '{\"name\":\"Maison\"}'"));
    assert!(md.contains("Sortie de la commande :\n\n```json\n{\n  \"doc\": \"doc-1\""));
}

#[test]
fn req05_catalogue_modifie_a_la_main_refuse() {
    let d = TempDir::new("catalogue-check");
    let dir = d.0.to_string_lossy().into_owned();
    cli()
        .args(["docs", "commands", "--dir", &dir])
        .assert()
        .success();
    cli()
        .args(["docs", "commands", "--check", "--dir", &dir])
        .assert()
        .success();
    let path = d.0.join("commands.md");
    let md = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, md.replace("Niveaux", "Etages")).unwrap();
    cli()
        .args(["docs", "commands", "--check", "--dir", &dir])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("n'est pas à jour"))
        .stderr(predicate::str::contains("Etages"));
    // Schéma d'une commande disparue.
    std::fs::write(&path, md).unwrap();
    std::fs::write(d.0.join("commands/wall.fly.schema.json"), "{}").unwrap();
    cli()
        .args(["docs", "commands", "--check", "--dir", &dir])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("wall.fly"));
}

#[test]
fn req05_catalogue_du_depot_a_jour() {
    let dir = repo_docs().to_string_lossy().into_owned();
    cli()
        .args(["docs", "commands", "--check", "--dir", &dir])
        .assert()
        .success();
}

#[test]
fn req07_en_francais() {
    let md = generated();
    assert!(md.contains("Ajoute un niveau (cave, sous-sol, rez-de-chaussée, étage, combles)"));
    assert!(md.contains("| Champ | Type | Obligatoire | Description |"));
}

/// Commande de test dont l'exemple annonce une sortie fausse.
#[derive(Deserialize, JsonSchema)]
struct EchoInput {
    value: u32,
}
#[derive(Serialize, JsonSchema)]
struct EchoOutput {
    value: u32,
}
struct Echo;
impl CommandInfo for Echo {
    type Input = EchoInput;
    type Output = EchoOutput;
    const NAME: &'static str = "test.echo";
    const SUMMARY_KEY: &'static str = "test-echo-summary";
    const EXAMPLES: &'static [Example] = &[
        Example {
            input: r#"{"value": 1}"#,
            output: r#"{"value": 1}"#,
        },
        Example {
            input: r#"{"value": 2}"#,
            output: r#"{"value": 3}"#,
        },
    ];
}
impl Query<Workspace> for Echo {
    fn run(&self, input: EchoInput, _ctx: &Workspace) -> Result<EchoOutput, CommandError> {
        Ok(EchoOutput { value: input.value })
    }
}

#[test]
fn req08_exemples_verifies() {
    assert_eq!(check_examples(&registry()), Vec::<String>::new());
    let mut reg = registry();
    reg.register_query(Echo).unwrap();
    let problems = check_examples(&reg);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].starts_with("test.echo, exemple 2"));
}

#[test]
fn notes_lues() {
    let n = Notes::parse(
        "<!-- c -->\n\n# En-tête\n\nDébut.\n\n## Conventions\n\n- a\n\n# Domaine level : Niveaux\n\nIntro.\n\n## level.create\n\nRemarque.\n",
    );
    assert_eq!(n.header, "Début.\n\n## Conventions\n\n- a");
    assert_eq!(n.domains["level"], ("Niveaux".into(), "Intro.".into()));
    assert_eq!(n.commands["level.create"], "Remarque.");
}
