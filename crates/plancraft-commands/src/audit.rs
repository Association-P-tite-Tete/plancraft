//! Contrôle de complétude du registre (S26.5) : `command.audit`.
//!
//! Pour chaque commande publiée, le contrôle relève les manques à la définition de fait :
//!
//! - `example` : aucun exemple d'appel (REQ-01) ;
//! - `example_run` : un exemple rejoué échoue ou rend une sortie hors du schéma de sortie
//!   (REQ-02) ;
//! - `error_key` : un code d'erreur déclaré sans clé `error-<code>` en français ou en anglais
//!   (REQ-03) ;
//! - `mode` : commande absente de `data/modes/marks.json` (REQ-04) ;
//! - `inverse` : l'exemple d'une commande modifiante puis son inverse ne rendent pas le projet
//!   initial à l'identique (REQ-05) ;
//! - `summary` : résumé sans traduction française ou anglaise (REQ-06).
//!
//! Les manques acceptés sont listés, avec leur raison et leur story de suivi, dans
//! `data/registry/audit_exceptions.json` (REQ-09) ; un manque hors de cette liste fait échouer
//! la CI (`plancraft-cli docs audit --check`, REQ-08).

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::assistant::{
    AssistantAsk, AssistantProvider, Brief, Conversation, Reply, ToolCall, ToolResult, TEST_TEXT,
};
use crate::command::{CommandInfo, Kind};
use crate::error::{codes, message_key, CommandError};
use crate::registry::{Entry, Registry};
use crate::{Env, Origin, Workspace};

/// Contrôles, dans l'ordre du rapport.
pub const CHECKS: &[&str] = &[
    "example",
    "example_run",
    "error_key",
    "mode",
    "inverse",
    "summary",
];

/// Langues dont les résumés et les messages d'erreur sont exigés (REQ-03, REQ-06).
pub const LANGUAGES: &[&str] = &["fr", "en"];

/// Document ouvert pour les exemples.
pub const EXAMPLE_DOC: &str = "doc-1";

static EXCEPTIONS: &str = include_str!("../../../data/registry/audit_exceptions.json");

/// Image du projet des exemples qui visent une ressource : PNG gris de 2 × 2 pixels.
const EXAMPLE_IMAGE: &str = "iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAAAAABX3VL4AAAADklEQVR4nGNoaGBoaAAABgYCASzBUNcAAAAASUVORK5CYII=";

/// Environnement des exemples : instant et aléa fixes, pour des sorties toujours identiques
/// (S02.5/REQ-08).
pub struct ExampleEnv(AtomicU64);

impl Default for ExampleEnv {
    fn default() -> Self {
        Self(AtomicU64::new(1))
    }
}

impl Env for ExampleEnv {
    fn now_millis(&self) -> i64 {
        // 2026-12-07 08:00:00 UTC.
        1_796_630_400_000
    }
    fn random_bytes(&self) -> [u8; 10] {
        let mut b = [0u8; 10];
        b[2..].copy_from_slice(&self.0.fetch_add(1, Ordering::SeqCst).to_be_bytes());
        b
    }
    /// Un réglage est accepté puis oublié : chaque exemple part d'un hôte neuf.
    fn data_write(&self, _: &str, _: &[u8]) -> Result<(), crate::IoError> {
        Ok(())
    }
    /// Un fichier demandé est accepté puis oublié, comme un réglage.
    fn write_file_atomic(&self, _: &str, _: &[u8]) -> Result<(), crate::IoError> {
        Ok(())
    }
    fn data_delete(&self, _: &str) -> Result<(), crate::IoError> {
        Ok(())
    }
}

/// Assistant des exemples (S14.13) : sans fournisseur, il répond par la question de l'exemple, et
/// à l'essai de connexion (S14.25) par l'appel demandé.
struct ExampleAssistant {
    test: bool,
}

impl AssistantProvider for ExampleAssistant {
    fn start(&self, brief: Brief) -> Box<dyn Conversation> {
        Box::new(Self {
            test: brief.text == TEST_TEXT,
        })
    }
}

impl Conversation for ExampleAssistant {
    fn next(&mut self, _: &dyn Env, _: Vec<ToolResult>) -> Result<Reply, CommandError> {
        if self.test {
            return Ok(Reply {
                calls: vec![ToolCall {
                    id: "appel-1".to_owned(),
                    name: "describe_commands".to_owned(),
                    input: json!({"names": ["wall.create"]}),
                }],
                ..Reply::default()
            });
        }
        let example = AssistantAsk::EXAMPLES[0].output;
        let output: Value = serde_json::from_str(example).expect("exemple valide");
        Ok(Reply {
            text: output["question"].as_str().unwrap_or_default().to_owned(),
            ..Reply::default()
        })
    }
}

/// Espace de travail neuf des exemples ; une entrée qui vise le document `doc-1` le trouve
/// ouvert : projet « Maison » créé par `project.new`, avec une image, un calque, un mur, un radiateur, une
/// toiture ou une fenêtre de toit si l'exemple en vise un.
pub fn example_workspace(
    reg: &Registry<Workspace>,
    input: &Value,
) -> Result<Workspace, CommandError> {
    let mut ws = Workspace::new(Arc::new(ExampleEnv::default()));
    ws.autosave.enabled = false;
    ws.set_assistant(Some(Arc::new(ExampleAssistant { test: false })));
    if input.get("doc").is_some() {
        reg.execute_from(
            "project.new",
            json!({ "name": "Maison" }),
            &mut ws,
            Origin::Cli,
        )?;
        if input.get("asset_id").is_some() {
            reg.execute_from(
                "asset.add",
                json!({ "doc": EXAMPLE_DOC, "media_type": "image/png", "base64": EXAMPLE_IMAGE }),
                &mut ws,
                Origin::Cli,
            )?;
        }
        // Un calque à mettre à l'échelle : la même image, 4 m de côté, posée à l'origine.
        if input.get("distance_mm").is_some() {
            let level_id = ws.docs[EXAMPLE_DOC].project.levels[0].id;
            let asset = reg.execute_from(
                "asset.add",
                json!({ "doc": EXAMPLE_DOC, "media_type": "image/png", "base64": EXAMPLE_IMAGE }),
                &mut ws,
                Origin::Cli,
            )?;
            reg.execute_from(
                "underlay.import",
                json!({ "doc": EXAMPLE_DOC, "level_id": level_id, "mm_per_px": 2000,
                    "asset_id": asset.output["asset_id"] }),
                &mut ws,
                Origin::Cli,
            )?;
        }
        // Une face visée : un mur, premier objet créé après le niveau.
        if input.get("object_id").is_some() && input.get("face").is_some() {
            let level_id = ws.docs[EXAMPLE_DOC].project.levels[0].id;
            reg.execute_from(
                "wall.create",
                json!({ "doc": EXAMPLE_DOC, "level_id": level_id, "points": [[0, 0], [4000, 0]] }),
                &mut ws,
                Origin::Cli,
            )?;
        }
        // Une toiture visée, ou une fenêtre de toit, posée alors sous cet identifiant : une maison
        // sous un toit à deux pans.
        let window_id = input.get("window_id");
        if window_id.is_some() || input.get("roof_id").is_some() {
            let level_id = ws.docs[EXAMPLE_DOC].project.levels[0].id;
            reg.execute_from(
                "wall.create",
                json!({ "doc": EXAMPLE_DOC, "level_id": level_id, "points": [[0, 0], [8000, 0], [8000, 6000], [0, 6000]], "closed": true }),
                &mut ws,
                Origin::Cli,
            )?;
            let roof = reg.execute_from(
                "roof.generate",
                json!({ "doc": EXAMPLE_DOC, "level_id": level_id, "shape": "gable", "pitch_deg": 40, "ridge_direction_deg": 0 }),
                &mut ws,
                Origin::Cli,
            )?;
            if let Some(window_id) = window_id {
                reg.execute_from(
                    "roof_window.place",
                    json!({ "doc": EXAMPLE_DOC, "roof_id": roof.output["roof_id"], "plane_id": 0, "position": [4000, 1500], "width_mm": 780, "height_mm": 980, "window_id": window_id }),
                    &mut ws,
                    Origin::Cli,
                )?;
            }
        }
        // Toiture à poser : les murs d'une maison.
        if input.get("high_side").is_some() && input.get("roof_id").is_none() {
            let level_id = ws.docs[EXAMPLE_DOC].project.levels[0].id;
            let points = json!([[0, 0], [8000, 0], [8000, 6000], [0, 6000]]);
            reg.execute_from(
                "wall.create",
                json!({ "doc": EXAMPLE_DOC, "level_id": level_id, "points": points, "closed": true }),
                &mut ws,
                Origin::Cli,
            )?;
        }
        // Menuiserie ou pièce à renseigner : une pièce fermée et sa fenêtre, dont l'exemple vise
        // l'identifiant.
        if input.get("uw").is_some() || input.get("heated").is_some() {
            let level_id = ws.docs[EXAMPLE_DOC].project.levels[0].id;
            let walls = reg
                .execute_from(
                    "wall.create",
                    json!({ "doc": EXAMPLE_DOC, "level_id": level_id, "closed": true,
                        "points": [[0, 0], [4000, 0], [4000, 3000], [0, 3000]] }),
                    &mut ws,
                    Origin::Cli,
                )?
                .output;
            reg.execute_from(
                "window.place",
                json!({ "doc": EXAMPLE_DOC, "wall_id": walls["wall_ids"][0], "offset": 1000,
                    "width": 1200, "height": 1250, "sill": 950, "kind": "double" }),
                &mut ws,
                Origin::Cli,
            )?;
        }
        // Porte à détalonner : un mur et sa porte, dont l'exemple vise l'identifiant.
        if input.get("undercut_mm").is_some() {
            let level_id = ws.docs[EXAMPLE_DOC].project.levels[0].id;
            let walls = reg
                .execute_from(
                    "wall.create",
                    json!({ "doc": EXAMPLE_DOC, "level_id": level_id, "points": [[0, 0], [4000, 0]] }),
                    &mut ws,
                    Origin::Cli,
                )?
                .output;
            reg.execute_from(
                "door.place",
                json!({ "doc": EXAMPLE_DOC, "wall_id": walls["wall_ids"][0], "offset": 1000,
                    "width": 800, "height": 2040, "kind": "swing" }),
                &mut ws,
                Origin::Cli,
            )?;
        }
        // Un appareil de cuisine visé avec sa puissance : un four posé au sol, sous l'identifiant
        // demandé.
        if let (Some(id), true) = (input.get("appliance_id"), input.get("power_w").is_some()) {
            let level_id = ws.docs[EXAMPLE_DOC].project.levels[0].id;
            reg.execute_from(
                "kitchen.appliance.place",
                json!({ "doc": EXAMPLE_DOC, "kind": "oven", "appliance_id": id,
                    "level_id": level_id, "point": [2000, 1000] }),
                &mut ws,
                Origin::Cli,
            )?;
        }
        // Un relevé visé, premier objet créé après le niveau : une pièce de 3,20 × 2,57 m, ou son
        // seul premier mur quand l'exemple mesure le suivant.
        if input.get("survey_id").is_some() {
            let level_id = ws.docs[EXAMPLE_DOC].project.levels[0].id;
            let start = json!({ "doc": EXAMPLE_DOC, "level_id": level_id });
            let survey = reg.execute_from("survey.start", start, &mut ws, Origin::Cli)?;
            let lengths = [3200, 2570, 3200, 2570];
            let measured = match input.get("length_mm") {
                Some(_) => &lengths[..1],
                None => &lengths[..],
            };
            for length_mm in measured {
                let wall = json!({ "doc": EXAMPLE_DOC, "length_mm": length_mm,
                    "survey_id": survey.output["survey_id"] });
                reg.execute_from("survey.measure", wall, &mut ws, Origin::Cli)?;
            }
        }
        // Un équipement de chauffage visé : un radiateur au sol, sous l'identifiant demandé.
        if let Some(id) = input.get("equipment_id") {
            let level_id = ws.docs[EXAMPLE_DOC].project.levels[0].id;
            reg.execute_from(
                "hvac.place",
                json!({ "doc": EXAMPLE_DOC, "type": "radiator", "equipment_id": id,
                    "host": { "level_id": level_id }, "position": [2000, 1000] }),
                &mut ws,
                Origin::Cli,
            )?;
        }
    }
    Ok(ws)
}

/// Exécute un exemple sur un espace de travail neuf, avec l'origine `cli`.
pub fn run_example(
    reg: &Registry<Workspace>,
    name: &str,
    input: &Value,
) -> Result<Value, CommandError> {
    let mut ws = example_workspace(reg, input)?;
    reg.execute_from(name, input.clone(), &mut ws, Origin::Cli)
        .map(|o| o.output)
}

/// Exception admise : un manque connu, sa raison et la story qui le comblera (REQ-09).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Exception {
    pub name: String,
    pub check: String,
    pub reason: String,
    pub story: String,
}

/// Fichier `data/registry/audit_exceptions.json`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exceptions {
    #[serde(default)]
    pub comment: String,
    pub exceptions: Vec<Exception>,
}

impl Exceptions {
    /// Lit et valide un fichier d'exceptions : chaque exception nomme un contrôle connu et porte
    /// une raison et une story `Sxx.y` (REQ-09).
    pub fn parse(text: &str) -> Result<Self, String> {
        let file: Exceptions = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let mut seen = BTreeSet::new();
        for x in &file.exceptions {
            if !CHECKS.contains(&x.check.as_str()) {
                return Err(format!("{} : contrôle inconnu « {} »", x.name, x.check));
            }
            if x.reason.trim().is_empty() {
                return Err(format!("{} / {} : raison absente", x.name, x.check));
            }
            if !is_story_id(&x.story) {
                return Err(format!(
                    "{} / {} : story de suivi absente ou invalide « {} »",
                    x.name, x.check, x.story
                ));
            }
            if !seen.insert((x.name.as_str(), x.check.as_str())) {
                return Err(format!("{} / {} : exception en double", x.name, x.check));
            }
        }
        Ok(file)
    }

    fn covers(&self, name: &str, check: &str) -> bool {
        self.exceptions
            .iter()
            .any(|x| x.name == name && x.check == check)
    }
}

/// Identifiant de story `S<epique>.<numéro>` (`S26.5`).
fn is_story_id(s: &str) -> bool {
    let Some(rest) = s.strip_prefix('S') else {
        return false;
    };
    let Some((a, b)) = rest.split_once('.') else {
        return false;
    };
    !a.is_empty()
        && !b.is_empty()
        && a.chars().all(|c| c.is_ascii_digit())
        && b.chars().all(|c| c.is_ascii_digit())
}

/// Exceptions versionnées du dépôt, lues une fois.
pub fn exceptions() -> &'static Exceptions {
    static E: OnceLock<Exceptions> = OnceLock::new();
    E.get_or_init(|| {
        Exceptions::parse(EXCEPTIONS)
            .unwrap_or_else(|e| panic!("data/registry/audit_exceptions.json : {e}"))
    })
}

/// Entrée de `command.audit`.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AuditInput {
    /// Commandes contrôlées ; absentes : toutes.
    #[serde(default)]
    pub names: Option<Vec<String>>,
    /// Contrôles faits (`example`, `example_run`, `error_key`, `mode`, `inverse`, `summary`) ;
    /// absents : tous.
    #[serde(default)]
    pub checks: Option<Vec<String>>,
}

/// Manque d'une commande.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Missing {
    /// Contrôle en défaut.
    pub check: String,
    /// Précision : langue, code d'erreur, numéro d'exemple et cause.
    pub detail: String,
    /// Manque admis par `data/registry/audit_exceptions.json`.
    pub excepted: bool,
}

/// Manques d'une commande.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Audited {
    pub name: String,
    pub missing: Vec<Missing>,
}

/// Sortie de `command.audit`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AuditOutput {
    /// Une ligne par commande contrôlée, dans l'ordre des noms.
    pub commands: Vec<Audited>,
    /// Nombre de commandes contrôlées.
    pub total: usize,
    /// Commandes qui ont au moins un manque hors exceptions.
    pub failing: usize,
}

pub struct CommandAudit;
impl CommandInfo for CommandAudit {
    type Input = AuditInput;
    type Output = AuditOutput;
    const NAME: &'static str = "command.audit";
    const SUMMARY_KEY: &'static str = "command-audit-summary";
    const ERRORS: &'static [&'static str] = &[codes::COMMAND_NOT_FOUND];
    const EXAMPLES: &'static [crate::command::Example] = &[crate::command::Example {
        input: r#"{"names": ["command.list"], "checks": ["summary", "mode"]}"#,
        output: r#"{"commands": [{"name": "command.list", "missing": []}], "total": 1, "failing": 0}"#,
    }];
}

pub(crate) fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_builtin::<CommandAudit>(run)
}

fn run(reg: &Registry<Workspace>, input: Value) -> Result<Value, CommandError> {
    let input: AuditInput = serde_json::from_value(input)
        .map_err(|e| CommandError::new(codes::INVALID_INPUT).param("detail", e.to_string()))?;
    let out = audit(reg, &input, exceptions())?;
    Ok(serde_json::to_value(out).expect("rapport sérialisable"))
}

/// Contrôle les commandes de `reg` (REQ-07).
pub fn audit(
    reg: &Registry<Workspace>,
    input: &AuditInput,
    exceptions: &Exceptions,
) -> Result<AuditOutput, CommandError> {
    let checks: Vec<&str> = match &input.checks {
        None => CHECKS.to_vec(),
        Some(list) => {
            for c in list {
                if !CHECKS.contains(&c.as_str()) {
                    return Err(CommandError::new(codes::INVALID_INPUT)
                        .at("/checks")
                        .param("field", "/checks")
                        .param("detail", format!("contrôle inconnu : {c}")));
                }
            }
            CHECKS
                .iter()
                .copied()
                .filter(|c| list.iter().any(|x| x == c))
                .collect()
        }
    };
    let entries: Vec<&Entry<Workspace>> = match &input.names {
        None => reg.entries().collect(),
        Some(names) => {
            let mut v = names
                .iter()
                .map(|n| reg.entry(n))
                .collect::<Result<Vec<_>, _>>()?;
            v.sort_by_key(|e| e.name);
            v.dedup_by_key(|e| e.name);
            v
        }
    };
    let mut commands = Vec::with_capacity(entries.len());
    for e in entries {
        let mut missing = Vec::new();
        for check in &checks {
            for detail in check_one(reg, e, check) {
                missing.push(Missing {
                    check: (*check).to_owned(),
                    detail,
                    excepted: exceptions.covers(e.name, check),
                });
            }
        }
        commands.push(Audited {
            name: e.name.to_owned(),
            missing,
        });
    }
    let failing = commands
        .iter()
        .filter(|c| c.missing.iter().any(|m| !m.excepted))
        .count();
    Ok(AuditOutput {
        total: commands.len(),
        failing,
        commands,
    })
}

/// Manques d'une commande pour un contrôle : une précision par manque.
fn check_one(reg: &Registry<Workspace>, e: &Entry<Workspace>, check: &str) -> Vec<String> {
    match check {
        "example" => {
            if e.examples.is_empty() {
                vec!["aucun exemple".to_owned()]
            } else {
                Vec::new()
            }
        }
        "example_run" => examples(e)
            .iter()
            .enumerate()
            .filter_map(|(i, x)| {
                run_checked(reg, e, x)
                    .err()
                    .map(|d| format!("{} : {d}", i + 1))
            })
            .collect(),
        "error_key" => e
            .errors
            .iter()
            .flat_map(|code| {
                let key = message_key(code);
                LANGUAGES
                    .iter()
                    .filter(move |lang| !crate::i18n::has_key(lang, &key))
                    .map(move |lang| format!("{code} ({lang})"))
            })
            .collect(),
        "mode" => {
            if crate::mode::command_mark(e.name).is_none() {
                vec!["absente de data/modes/marks.json".to_owned()]
            } else {
                Vec::new()
            }
        }
        "inverse" if e.kind() == Kind::Write => examples(e)
            .iter()
            .enumerate()
            .filter_map(|(i, x)| {
                inverse_checked(reg, e, x)
                    .err()
                    .map(|d| format!("{} : {d}", i + 1))
            })
            .collect(),
        "summary" => LANGUAGES
            .iter()
            .filter(|lang| {
                !crate::i18n::has_key(lang, e.summary_key)
                    || crate::i18n::translate(lang, e.summary_key, &Default::default())
                        .trim()
                        .is_empty()
            })
            .map(|lang| (*lang).to_owned())
            .collect(),
        _ => Vec::new(),
    }
}

/// Entrées des exemples ; un exemple illisible est rendu en `null` (il échoue au rejeu).
fn examples(e: &Entry<Workspace>) -> Vec<Value> {
    e.examples
        .iter()
        .map(|x| serde_json::from_str(x.input).unwrap_or(Value::Null))
        .collect()
}

/// Rejoue un exemple et valide sa sortie contre le schéma de sortie (REQ-02).
fn run_checked(
    reg: &Registry<Workspace>,
    e: &Entry<Workspace>,
    input: &Value,
) -> Result<(), String> {
    let out = run_example(reg, e.name, input).map_err(|err| format!("erreur {}", err.code))?;
    let validator = jsonschema::draft202012::new(&e.output_schema)
        .map_err(|err| format!("schéma de sortie invalide : {err}"))?;
    let first = validator.iter_errors(&out).next().map(|err| {
        let path = err.instance_path().to_string();
        format!(
            "sortie hors schéma ({} : {err})",
            if path.is_empty() { "/" } else { &path }
        )
    });
    match first {
        None => Ok(()),
        Some(d) => Err(d),
    }
}

/// Rejoue l'exemple d'une commande modifiante puis son inverse ; le projet doit revenir à
/// l'identique (REQ-05).
fn inverse_checked(
    reg: &Registry<Workspace>,
    e: &Entry<Workspace>,
    input: &Value,
) -> Result<(), String> {
    let mut ws = example_workspace(reg, input).map_err(|err| format!("erreur {}", err.code))?;
    let before = snapshot(&ws);
    let outcome = reg
        .execute_from(e.name, input.clone(), &mut ws, Origin::Cli)
        .map_err(|err| format!("erreur {}", err.code))?;
    let inverse = outcome.inverse.ok_or("aucun inverse rendu")?;
    reg.undo(&inverse, &mut ws)
        .map_err(|err| format!("inverse {} : erreur {}", inverse.command, err.code))?;
    let after = snapshot(&ws);
    if before == after {
        Ok(())
    } else {
        Err(format!(
            "projet différent après {} : {}",
            inverse.command,
            first_difference(&before, &after, "")
        ))
    }
}

/// Projets ouverts, en JSON.
fn snapshot(ws: &Workspace) -> Value {
    Value::Object(
        ws.docs
            .iter()
            .map(|(id, d)| {
                (
                    id.clone(),
                    serde_json::to_value(&d.project).expect("projet sérialisable"),
                )
            })
            .collect(),
    )
}

/// Chemin JSON de la première différence entre deux valeurs.
fn first_difference(a: &Value, b: &Value, path: &str) -> String {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            for k in x.keys().chain(y.keys()) {
                let p = format!("{path}/{k}");
                match (x.get(k), y.get(k)) {
                    (Some(u), Some(v)) if u == v => {}
                    (Some(u), Some(v)) => return first_difference(u, v, &p),
                    _ => return p,
                }
            }
            path.to_owned()
        }
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => {
            for (i, (u, v)) in x.iter().zip(y).enumerate() {
                if u != v {
                    return first_difference(u, v, &format!("{path}/{i}"));
                }
            }
            path.to_owned()
        }
        _ => {
            if path.is_empty() {
                "/".to_owned()
            } else {
                path.to_owned()
            }
        }
    }
}
