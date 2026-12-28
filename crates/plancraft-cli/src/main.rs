//! `plancraft-cli` : exécuter les commandes du registre et des scripts depuis un terminal
//! (S02.2). Rien d'autre que le document de résultat sur la sortie standard ; les journaux vont
//! sur la sortie d'erreur.

use std::io::Read;
use std::process::ExitCode;
use std::sync::Arc;

use clap::{Parser, Subcommand, ValueEnum};
use plancraft_cli::{exit, run_steps, Report, RunError, Script, Step};
use plancraft_commands::{i18n, CommandError, Progress, SystemEnv, Workspace};
use plancraft_render::command::registry;
use serde_json::{json, Value};

#[derive(Parser)]
#[command(
    name = "plancraft-cli",
    version,
    about = "PlanCraft en ligne de commande"
)]
struct Cli {
    /// Format de sortie.
    #[arg(long, value_enum, global = true, default_value = "json")]
    format: Format,
    /// Langue des messages (BCP 47 court : fr, en).
    #[arg(long, global = true, default_value = i18n::DEFAULT_LANG)]
    lang: String,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Format {
    Json,
    Text,
}

#[derive(Subcommand)]
enum Cmd {
    /// Exécute une commande (--command NOM ENTRÉE) ou un script (SCRIPT) ; `-` lit l'entrée
    /// standard.
    Run {
        /// Projet `.plancraft` ouvert avant l'exécution ; son document est passé aux commandes.
        #[arg(long)]
        project: Option<String>,
        /// Enregistre le projet après une exécution entièrement réussie.
        #[arg(long, requires = "project")]
        save: bool,
        /// Affiche la progression des commandes longues sur la sortie d'erreur.
        #[arg(long)]
        progress: bool,
        /// Validations demandées par les commandes : `ask` pose la question sur le terminal,
        /// `auto` applique le choix par défaut sans demander.
        #[arg(long, value_enum, default_value = "ask")]
        confirm: ConfirmArg,
        /// Nom de la commande à exécuter ; l'argument est alors son entrée JSON (défaut `{}`).
        #[arg(long)]
        command: Option<String>,
        /// Entrée JSON (avec --command) ou fichier de script ; `-` pour l'entrée standard.
        arg: Option<String>,
    },
    /// Liste les commandes du registre avec leur résumé traduit.
    Commands,
    /// Décrit une commande : schémas d'entrée et de sortie, erreurs.
    Describe {
        /// Nom de la commande.
        name: String,
    },
    /// Documentation générée depuis le registre.
    Docs {
        #[command(subcommand)]
        what: DocsCmd,
    },
    /// Outils de développement (S26.4).
    #[command(hide = true)]
    Dev {
        #[command(subcommand)]
        what: DevCmd,
    },
    /// Serveur MCP (spécification 2026-07-28) : stdio par défaut, Streamable HTTP avec --http,
    /// application de bureau ouverte avec --connect.
    Mcp {
        /// Adresse d'écoute HTTP (`127.0.0.1:8765`) ; sans elle, dialogue sur stdio.
        #[arg(long, value_name = "ADRESSE:PORT", conflicts_with = "connect")]
        http: Option<String>,
        /// Mode distant (S02.9) : émetteur des jetons d'accès (serveur d'autorisation OAuth,
        /// `https://auth.example.org`). Sans lui, l'écoute HTTP reste sur la boucle locale.
        #[arg(long, value_name = "URL", requires = "http")]
        auth: Option<String>,
        /// URL publique de la ressource MCP, audience des jetons (`https://plans.example.org/mcp`) ;
        /// par défaut `http://<ADRESSE:PORT>/mcp`.
        #[arg(long, value_name = "URL", requires = "auth")]
        resource: Option<String>,
        /// Relaie stdio vers l'application de bureau ouverte : l'assistant travaille sur les
        /// projets affichés (S14.1/REQ-14).
        #[arg(long)]
        connect: bool,
    },
}

/// Mode de validation de `run` (S02.7).
#[derive(Clone, Copy, Debug, clap::ValueEnum)]
enum ConfirmArg {
    Ask,
    Auto,
}

#[derive(Subcommand)]
enum DevCmd {
    /// Écrit le projet témoin `tests/corpus/format/vNN.plancraft` depuis l'historique git ; avec
    /// --check, vérifie seulement qu'il est identique au fichier versionné (code 1 sinon).
    CorpusFormat {
        /// Version du format.
        #[arg(long)]
        version: u32,
        /// Vérifie sans rien écrire.
        #[arg(long)]
        check: bool,
        /// Racine du dépôt.
        #[arg(long, default_value = ".")]
        repo: String,
    },
}

#[derive(Subcommand)]
enum DocsCmd {
    /// Écrit le catalogue `commands.md` et les schémas `commands/*.schema.json` ; avec --check,
    /// vérifie seulement qu'ils sont à jour et que les exemples donnent leur sortie (code 1 sinon).
    Commands {
        /// Vérifie sans rien écrire ; affiche les différences.
        #[arg(long)]
        check: bool,
        /// Dossier de la documentation.
        #[arg(long, default_value = "docs")]
        dir: String,
    },
    /// Contrôle la complétude du registre (S26.5) : exemples, exemples rejoués, erreurs
    /// traduites, mode, annulation, résumés. Avec --check, code 1 si une commande a un manque
    /// absent de `data/registry/audit_exceptions.json`.
    Audit {
        /// Échoue (code 1) sur un manque hors exceptions.
        #[arg(long)]
        check: bool,
        /// Affiche aussi les manques admis par les exceptions.
        #[arg(long)]
        all: bool,
    },
    /// Écrit la table des formats `formats.md` depuis le registre de plancraft-io (S12.8) ; avec
    /// --check, vérifie seulement qu'elle est à jour (code 1 sinon, différence affichée).
    Formats {
        /// Vérifie sans rien écrire ; affiche la différence.
        #[arg(long)]
        check: bool,
        /// Dossier de la documentation.
        #[arg(long, default_value = "docs")]
        dir: String,
    },
}

fn read_source(arg: &str) -> Result<String, CommandError> {
    if arg == "-" {
        let mut s = String::new();
        std::io::stdin().read_to_string(&mut s).map_err(|e| {
            CommandError::new("io_error")
                .param("path", "-")
                .param("detail", e.to_string())
        })?;
        Ok(s)
    } else {
        std::fs::read_to_string(arg).map_err(|e| {
            let code = if e.kind() == std::io::ErrorKind::NotFound {
                "file_not_found"
            } else {
                "io_error"
            };
            CommandError::new(code)
                .param("path", arg.to_owned())
                .param("detail", e.to_string())
        })
    }
}

fn parse_json(text: &str) -> Result<Value, CommandError> {
    serde_json::from_str(text)
        .map_err(|e| CommandError::new("invalid_json").param("detail", e.to_string()))
}

fn steps_of(command: Option<String>, arg: Option<String>) -> Result<Vec<Step>, CommandError> {
    match command {
        Some(command) => {
            let input = match arg.as_deref() {
                None => json!({}),
                Some(a) if a == "-" => parse_json(&read_source(a)?)?,
                Some(a) => parse_json(a)?,
            };
            Ok(vec![Step {
                id: None,
                command,
                input,
            }])
        }
        None => {
            let path = arg.ok_or_else(|| {
                CommandError::new("invalid_script").param("detail", "script ou --command attendu")
            })?;
            let value = parse_json(&read_source(&path)?)?;
            let script: Script = serde_json::from_value(value)
                .map_err(|e| CommandError::new("invalid_script").param("detail", e.to_string()))?;
            if script.version != plancraft_cli::SCRIPT_VERSION {
                return Err(CommandError::new("invalid_script").param(
                    "detail",
                    format!("version {} non prise en charge", script.version),
                ));
            }
            Ok(script.steps)
        }
    }
}

/// Progression des commandes longues, une ligne par étape sur la sortie d'erreur (S02.6/REQ-11).
struct StderrProgress {
    lang: String,
}

impl Progress for StderrProgress {
    fn report(&self, percent: u8, message_key: &str) {
        let message = i18n::translate(&self.lang, message_key, &Default::default());
        eprintln!("progression {percent} % {message}");
    }
}

fn run(
    lang: &str,
    project: Option<String>,
    save: bool,
    progress: bool,
    confirm: ConfirmArg,
    command: Option<String>,
    arg: Option<String>,
) -> Report {
    let failed = |e: CommandError, step: Option<usize>| Report {
        ok: false,
        results: Vec::new(),
        error: Some(RunError::new(e, step, None, lang)),
    };
    let steps = match steps_of(command, arg) {
        Ok(s) => s,
        Err(e) => return failed(e, None),
    };
    let reg = registry();
    let mut ws = Workspace::new(Arc::new(SystemEnv::new()));
    // Pas de sauvegarde de récupération pour une exécution en ligne de commande.
    ws.autosave.enabled = false;
    // `update.check` : vérification seulement (S25.8).
    ws.set_updater(Some(Arc::new(plancraft_commands::update::ManifestUpdater)));
    if progress {
        ws.set_progress(Some(Arc::new(StderrProgress {
            lang: lang.to_owned(),
        })));
    }
    let doc = match &project {
        Some(path) => match reg.execute("project.open", json!({ "path": path }), &mut ws) {
            Ok(o) => {
                for w in o.output["warnings"].as_array().into_iter().flatten() {
                    eprintln!("avertissement : {}", w["code"]);
                }
                o.output["doc"].as_str().map(str::to_owned)
            }
            Err(e) => return failed(e, None),
        },
        None => None,
    };
    // Validations (S02.7/REQ-10) : question sur le terminal, ou choix par défaut.
    let mut report = match confirm {
        ConfirmArg::Auto => run_steps(&reg, &mut ws, &steps, doc.as_deref(), lang),
        ConfirmArg::Ask => {
            ws.set_confirmation(plancraft_commands::confirm::Confirmation {
                mode: plancraft_commands::confirm::ConfirmMode::Ask,
                answers: Default::default(),
            });
            let stdin = std::io::stdin();
            let mut ask = |r: &plancraft_commands::confirm::Request| {
                plancraft_cli::ask_on(lang, r, &mut stdin.lock(), &mut std::io::stderr())
            };
            plancraft_cli::run_steps_with(
                &reg,
                &mut ws,
                &steps,
                doc.as_deref(),
                lang,
                Some(&mut ask),
            )
        }
    };
    // REQ-03, REQ-06 : enregistrement seulement après un succès complet.
    if report.ok && save {
        if let Some(doc) = &doc {
            if let Err(e) = reg.execute("project.save", json!({ "doc": doc }), &mut ws) {
                report.ok = false;
                report.error = Some(RunError::new(e, None, None, lang));
            }
        }
    }
    report
}

fn emit(format: Format, lang: &str, value: &Value, report: Option<&Report>) {
    match (format, report) {
        (Format::Text, Some(r)) => print!("{}", r.to_text(lang)),
        _ => println!(
            "{}",
            serde_json::to_string_pretty(value).expect("JSON sérialisable")
        ),
    }
}

fn main() -> ExitCode {
    // Rapport d'incident local en cas de panne (S25.10/REQ-06), jamais envoyé.
    if let Some(dir) = plancraft_commands::SystemEnv::default_data_dir() {
        plancraft_commands::recovery::install_panic_hook(dir, env!("CARGO_PKG_VERSION"), None);
    }
    let cli = Cli::parse();
    let lang = cli.lang.as_str();
    let code = match cli.cmd {
        Cmd::Run {
            project,
            save,
            progress,
            confirm,
            command,
            arg,
        } => {
            let report = run(lang, project, save, progress, confirm, command, arg);
            let value = serde_json::to_value(&report).expect("rapport sérialisable");
            emit(cli.format, lang, &value, Some(&report));
            report.exit_code()
        }
        Cmd::Commands => {
            let reg = registry();
            let mut ws = Workspace::new(Arc::new(SystemEnv::new()));
            let list = reg
                .execute("command.list", json!({}), &mut ws)
                .expect("command.list")
                .output;
            let commands: Vec<Value> = list["commands"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|c| {
                    let key = c["summary_key"].as_str().unwrap_or_default();
                    json!({
                        "name": c["name"],
                        "kind": c["kind"],
                        "summary": i18n::translate(lang, key, &Default::default()),
                    })
                })
                .collect();
            if cli.format == Format::Text {
                for c in &commands {
                    println!(
                        "{:<24} {:<8} {}",
                        c["name"].as_str().unwrap_or_default(),
                        c["kind"].as_str().unwrap_or_default(),
                        c["summary"].as_str().unwrap_or_default()
                    );
                }
            } else {
                emit(cli.format, lang, &json!({ "commands": commands }), None);
            }
            exit::OK
        }
        Cmd::Describe { name } => {
            let reg = registry();
            let mut ws = Workspace::new(Arc::new(SystemEnv::new()));
            let report = run_steps(
                &reg,
                &mut ws,
                &[Step {
                    id: None,
                    command: "command.describe".into(),
                    input: json!({ "name": name }),
                }],
                None,
                lang,
            );
            let value = match &report.results.first() {
                Some(r) => r.output.clone(),
                None => serde_json::to_value(&report).expect("rapport sérialisable"),
            };
            if cli.format == Format::Text && report.error.is_some() {
                print!("{}", report.to_text(lang));
            } else {
                emit(Format::Json, lang, &value, None);
            }
            report.exit_code()
        }
        Cmd::Mcp {
            http,
            auth,
            resource,
            connect,
        } => {
            if connect {
                mcp_connect(lang)
            } else {
                mcp(lang, http, auth, resource)
            }
        }
        Cmd::Docs {
            what: DocsCmd::Commands { check, dir },
        } => docs_commands(&dir, check),
        Cmd::Docs {
            what: DocsCmd::Formats { check, dir },
        } => docs_formats(&dir, check),
        Cmd::Dev {
            what:
                DevCmd::CorpusFormat {
                    version,
                    check,
                    repo,
                },
        } => match plancraft_cli::dev::corpus_format(std::path::Path::new(&repo), version, check) {
            Ok(path) => {
                eprintln!("{}", path.display());
                exit::OK
            }
            Err(e) => {
                eprintln!("{e}");
                1
            }
        },
        Cmd::Docs {
            what: DocsCmd::Audit { check, all },
        } => docs_audit(check, all),
    };
    ExitCode::from(code as u8)
}

/// `plancraft-cli mcp` : la sortie standard est réservée au protocole, les journaux vont sur la
/// sortie d'erreur.
fn mcp(lang: &str, http: Option<String>, auth: Option<String>, resource: Option<String>) -> i32 {
    // Mode distant (S02.9) : ressource protégée par l'émetteur donné.
    let auth = match (&http, auth) {
        (Some(address), Some(issuer)) => {
            let resource = resource.unwrap_or_else(|| format!("http://{address}/mcp"));
            match plancraft_mcp::auth::server::AuthConfig::new(&issuer, &resource) {
                Ok(c) => Some(c),
                Err(e) => {
                    eprintln!("serveur MCP : {e}");
                    return exit::INVALID_INPUT;
                }
            }
        }
        _ => None,
    };
    let server = plancraft_mcp::PlanCraftServer::new(Arc::new(SystemEnv::new()), lang);
    let runtime = match tokio::runtime::Runtime::new() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("serveur MCP : {e}");
            return exit::FILE;
        }
    };
    let result = runtime.block_on(async move {
        match http {
            Some(address) => plancraft_mcp::serve_http_auth(server, &address, auth).await,
            None => plancraft_mcp::serve_stdio(server).await,
        }
    });
    match result {
        Ok(()) => exit::OK,
        Err(e) => {
            eprintln!("serveur MCP : {e}");
            exit::FILE
        }
    }
}

/// `plancraft-cli mcp --connect` (S14.1/REQ-14) : relais vers l'application de bureau ouverte.
/// Sans application ouverte : message sur la sortie d'erreur, code 5.
fn mcp_connect(lang: &str) -> i32 {
    let env = SystemEnv::new();
    let Some(info) = plancraft_mcp::bridge::read_info(&env) else {
        let e = plancraft_commands::CommandError::new("desktop_not_running");
        eprintln!(
            "{}",
            plancraft_commands::i18n::translate(lang, &e.message_key, &e.params)
        );
        return exit::FILE;
    };
    let runtime = match tokio::runtime::Runtime::new() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("mcp --connect : {e}");
            return exit::FILE;
        }
    };
    match runtime.block_on(plancraft_mcp::bridge::connect_stdio(&info)) {
        Ok(()) => exit::OK,
        Err(_) => {
            let err = plancraft_commands::CommandError::new("desktop_not_running");
            eprintln!(
                "{}",
                plancraft_commands::i18n::translate(lang, &err.message_key, &err.params)
            );
            exit::FILE
        }
    }
}

/// `plancraft-cli docs audit [--check] [--all]` (S26.5). Codes : 0 sans manque hors exceptions
/// (ou sans --check), 1 sinon.
fn docs_audit(check: bool, all: bool) -> i32 {
    let reg = registry();
    let mut ws = plancraft_commands::Workspace::new(std::sync::Arc::new(
        plancraft_commands::audit::ExampleEnv::default(),
    ));
    let out = match reg.execute("command.audit", serde_json::json!({}), &mut ws) {
        Ok(o) => o.output,
        Err(e) => {
            eprintln!("command.audit : {}", e.code);
            return 1;
        }
    };
    let report: plancraft_commands::audit::AuditOutput =
        serde_json::from_value(out).expect("rapport de command.audit");
    let mut excepted = 0;
    for c in &report.commands {
        for m in &c.missing {
            if m.excepted {
                excepted += 1;
                if !all {
                    continue;
                }
            }
            let tag = if m.excepted { " (exception)" } else { "" };
            eprintln!("{} : {} — {}{tag}", c.name, m.check, m.detail);
        }
    }
    let failing: usize = report
        .commands
        .iter()
        .map(|c| c.missing.iter().filter(|m| !m.excepted).count())
        .sum();
    println!(
        "{} commandes contrôlées, {failing} manque(s) hors exceptions, {excepted} admis par les exceptions",
        report.total
    );
    if failing == 0 {
        println!("0 manque hors exceptions");
    }
    if check && failing > 0 {
        1
    } else {
        exit::OK
    }
}

/// `plancraft-cli docs formats [--check]` (S12.8). Codes : 0 à jour ou écrit, 1 différence, 5
/// erreur de fichier.
fn docs_formats(dir: &str, check: bool) -> i32 {
    use plancraft_cli::catalogue;
    let path = std::path::Path::new(dir).join("formats.md");
    let text = plancraft_io::markdown();
    if check {
        let current = std::fs::read_to_string(&path)
            .map(|t| catalogue::normalize(&t))
            .unwrap_or_default();
        if current != text {
            eprintln!(
                "{} n'est pas à jour (lancer `plancraft-cli docs formats`) :",
                path.display()
            );
            eprint!("{}", catalogue::diff(&text, &current));
            return 1;
        }
        return exit::OK;
    }
    match std::fs::write(&path, text) {
        Ok(()) => exit::OK,
        Err(e) => {
            eprintln!("{} : {e}", path.display());
            exit::FILE
        }
    }
}

/// `plancraft-cli docs commands [--check]` (S02.5). Codes : 0 à jour ou écrit, 1 différence ou
/// exemple faux, 5 erreur de fichier.
fn docs_commands(dir: &str, check: bool) -> i32 {
    use plancraft_cli::catalogue::{self, Notes};
    use std::path::Path;
    let dir = Path::new(dir);
    let notes = match std::fs::read_to_string(dir.join(catalogue::NOTES_FILE)) {
        Ok(t) => Notes::parse(&t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Notes::default(),
        Err(e) => {
            eprintln!("{} : {e}", catalogue::NOTES_FILE);
            return exit::FILE;
        }
    };
    let reg = registry();
    let problems = catalogue::check_examples(&reg);
    for p in &problems {
        eprintln!("exemple faux : {p}");
    }
    let generated = catalogue::generate(&reg, &notes);
    let schema_dir = dir.join(catalogue::SCHEMA_DIR);
    let mut files: Vec<(std::path::PathBuf, String)> =
        vec![(dir.join(catalogue::CATALOGUE_FILE), generated.markdown)];
    files.extend(
        generated
            .schemas
            .into_iter()
            .map(|(name, text)| (schema_dir.join(name), text)),
    );
    // Schémas d'une commande disparue.
    let stale: Vec<std::path::PathBuf> = std::fs::read_dir(&schema_dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.to_string_lossy().ends_with(".schema.json") && !files.iter().any(|(f, _)| f == p)
        })
        .collect();
    if check {
        let mut stale_files = false;
        for (path, text) in &files {
            let current = std::fs::read_to_string(path)
                .map(|t| catalogue::normalize(&t))
                .unwrap_or_default();
            if &current != text {
                stale_files = true;
                eprintln!(
                    "{} n'est pas à jour (lancer `plancraft-cli docs commands`) :",
                    path.display()
                );
                eprint!("{}", catalogue::diff(text, &current));
            }
        }
        for p in &stale {
            stale_files = true;
            eprintln!("{} : commande inconnue du registre", p.display());
        }
        return if stale_files || !problems.is_empty() {
            1
        } else {
            exit::OK
        };
    }
    if let Err(e) = std::fs::create_dir_all(&schema_dir) {
        eprintln!("{} : {e}", schema_dir.display());
        return exit::FILE;
    }
    for (path, text) in &files {
        if let Err(e) = std::fs::write(path, text) {
            eprintln!("{} : {e}", path.display());
            return exit::FILE;
        }
    }
    for p in &stale {
        let _ = std::fs::remove_file(p);
    }
    if problems.is_empty() {
        exit::OK
    } else {
        1
    }
}
