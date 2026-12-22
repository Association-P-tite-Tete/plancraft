//! Modes simple et avancé (S14.3) : `mode.set`, `mode.get`.
//!
//! Le mode est une affaire d'interface : il ne change ni le modèle ni les commandes (REQ-02),
//! et le serveur MCP expose toutes les commandes quel que soit le mode (REQ-08). Chaque commande
//! et chaque propriété de schéma porte une marque `x-plancraft-mode` (`simple` ou `advanced`),
//! lue dans `data/modes/marks.json` ; chaque mode est décrit par un profil en données
//! (`data/modes/profiles.json` : marques montrées, outils visibles, valeurs par défaut des
//! paramètres masqués, REQ-06). Le mode choisi est une préférence de l'utilisateur, gardée dans
//! le stockage de l'application, hors du fichier projet (REQ-07).

use std::collections::BTreeMap;
use std::sync::OnceLock;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Example, Query, Registry, Session};

/// Mot-clé des marques de mode dans les schémas.
pub const MARK: &str = "x-plancraft-mode";
/// Ancienne clé du stockage de l'application (avant S25.2), reprise par `prefs`.
pub const PREFERENCE_KEY: &str = "preferences/mode.json";

static MARKS: &str = include_str!("../../../data/modes/marks.json");
static PROFILES: &str = include_str!("../../../data/modes/profiles.json");

/// Mode de l'interface.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// Peu d'outils, paramètres avancés masqués et remplis par les valeurs du profil.
    Simple,
    /// Tous les outils et tous les paramètres.
    #[default]
    Advanced,
}

impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Simple => "simple",
            Self::Advanced => "advanced",
        }
    }
}

/// Marques des commandes et de leurs propriétés.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Marks {
    /// Marque de chaque commande publiée.
    pub commands: BTreeMap<String, Mode>,
    /// Propriétés marquées avancées, par commande ; les autres sont simples.
    pub properties: BTreeMap<String, BTreeMap<String, Mode>>,
}

/// Profil d'un mode, en données (REQ-06).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProfileData {
    /// Marques montrées par ce mode.
    pub marks: Vec<Mode>,
    /// Outils visibles, dans l'ordre de la barre d'outils.
    pub tools: Vec<String>,
    /// Valeurs transmises aux commandes pour les paramètres masqués, par commande (REQ-05).
    #[serde(default)]
    pub defaults: BTreeMap<String, Map<String, Value>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfilesFile {
    /// Commande de chaque outil (`null` : outil sans commande, la sélection).
    tools: BTreeMap<String, Option<String>>,
    profiles: BTreeMap<Mode, ProfileData>,
}

/// Marques lues une fois.
pub fn marks() -> &'static Marks {
    static M: OnceLock<Marks> = OnceLock::new();
    M.get_or_init(|| serde_json::from_str(MARKS).expect("data/modes/marks.json valide"))
}

fn profiles() -> &'static ProfilesFile {
    static P: OnceLock<ProfilesFile> = OnceLock::new();
    P.get_or_init(|| serde_json::from_str(PROFILES).expect("data/modes/profiles.json valide"))
}

/// Commande de l'outil `tool`, s'il en a une.
pub fn tool_command(tool: &str) -> Option<&'static str> {
    profiles().tools.get(tool)?.as_deref()
}

/// Outils connus (toutes les entrées de `tools`).
pub fn known_tools() -> Vec<&'static str> {
    profiles().tools.keys().map(String::as_str).collect()
}

/// Profil en données du mode.
pub fn profile_data(mode: Mode) -> &'static ProfileData {
    &profiles().profiles[&mode]
}

/// Marque de la commande `name` ; `None` : commande non marquée.
pub fn command_mark(name: &str) -> Option<Mode> {
    marks().commands.get(name).copied()
}

/// Marque de la propriété `property` de l'entrée de `command` (simple par défaut).
pub fn property_mark(command: &str, property: &str) -> Mode {
    marks()
        .properties
        .get(command)
        .and_then(|p| p.get(property))
        .copied()
        .unwrap_or(Mode::Simple)
}

/// Pose les marques sur le schéma d'entrée de `command` : à la racine et sur chaque propriété.
pub fn mark_schema(command: &str, schema: &mut Value) {
    let Some(root) = schema.as_object_mut() else {
        return;
    };
    if let Some(m) = command_mark(command) {
        root.insert(MARK.into(), m.name().into());
    }
    if let Some(props) = root.get_mut("properties").and_then(Value::as_object_mut) {
        for (name, prop) in props.iter_mut() {
            if let Some(p) = prop.as_object_mut() {
                p.insert(MARK.into(), property_mark(command, name).name().into());
            }
        }
    }
}

/// La marque est montrée par le mode.
pub fn shows(mode: Mode, mark: Mode) -> bool {
    profile_data(mode).marks.contains(&mark)
}

/// Profil complet d'un mode, tel que `mode.get` le rend (REQ-06).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Profile {
    pub mode: Mode,
    /// Marques montrées.
    pub marks: Vec<Mode>,
    /// Outils visibles, dans l'ordre de la barre d'outils.
    pub tools: Vec<String>,
    /// Outils masqués.
    pub hidden_tools: Vec<String>,
    /// Commandes masquées dans l'interface (toutes restent exposées par MCP et la CLI).
    pub hidden_commands: Vec<String>,
    /// Propriétés masquées par l'inspecteur, par commande.
    pub hidden_properties: BTreeMap<String, Vec<String>>,
    /// Valeurs transmises pour les paramètres masqués, par commande.
    pub defaults: BTreeMap<String, Map<String, Value>>,
}

/// Profil complet du mode.
pub fn profile(mode: Mode) -> Profile {
    let data = profile_data(mode);
    let m = marks();
    let hidden_commands = m
        .commands
        .iter()
        .filter(|(_, k)| !data.marks.contains(k))
        .map(|(n, _)| n.clone())
        .collect();
    let hidden_properties = m
        .properties
        .iter()
        .filter_map(|(c, props)| {
            let hidden: Vec<String> = props
                .iter()
                .filter(|(_, k)| !data.marks.contains(k))
                .map(|(p, _)| p.clone())
                .collect();
            (!hidden.is_empty()).then(|| (c.clone(), hidden))
        })
        .collect();
    Profile {
        mode,
        marks: data.marks.clone(),
        tools: data.tools.clone(),
        hidden_tools: known_tools()
            .into_iter()
            .filter(|t| !data.tools.iter().any(|v| v == t))
            .map(str::to_owned)
            .collect(),
        hidden_commands,
        hidden_properties,
        defaults: data.defaults.clone(),
    }
}

/// Mode choisi : celui de la session, sinon la préférence gardée, sinon avancé.
pub fn current(ws: &Workspace) -> Mode {
    if let Some(m) = ws.ui_mode {
        return m;
    }
    // Préférence commune (S25.2/REQ-07), anciens fichiers repris par `prefs`.
    crate::prefs::stored_value(ws, "mode")
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default()
}

// --- mode.set --------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetInput {
    /// `simple` ou `advanced`.
    pub mode: Mode,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct SetOutput {
    pub mode: Mode,
}

/// `mode.set` (REQ-01, REQ-07) : préférence de l'utilisateur, hors historique et hors projet.
pub struct ModeSet;
impl CommandInfo for ModeSet {
    type Input = SetInput;
    type Output = SetOutput;
    const NAME: &'static str = "mode.set";
    const SUMMARY_KEY: &'static str = "mode-set-summary";
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"mode": "simple"}"#,
        output: r#"{"mode": "simple"}"#,
    }];
}

impl Session<Workspace> for ModeSet {
    fn run(&self, input: SetInput, ws: &mut Workspace) -> Result<SetOutput, CommandError> {
        // Préférence commune (S25.2/REQ-07). Hôte sans stockage (navigateur sans persistance,
        // tests) : le mode reste celui de la session.
        let mut v = serde_json::Map::new();
        v.insert("mode".into(), input.mode.name().into());
        let _ = crate::prefs::store(ws, &v);
        ws.ui_mode = Some(input.mode);
        Ok(SetOutput { mode: input.mode })
    }
}

// --- mode.get --------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetInput {}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct GetOutput {
    pub mode: Mode,
    pub profile: Profile,
}

/// `mode.get` (REQ-06) : mode choisi et son profil complet.
pub struct ModeGet;
impl CommandInfo for ModeGet {
    type Input = GetInput;
    type Output = GetOutput;
    const NAME: &'static str = "mode.get";
    const SUMMARY_KEY: &'static str = "mode-get-summary";
}

impl Query<Workspace> for ModeGet {
    fn run(&self, _: GetInput, ws: &Workspace) -> Result<GetOutput, CommandError> {
        let mode = current(ws);
        Ok(GetOutput {
            mode,
            profile: profile(mode),
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_session(ModeSet)?;
    reg.register_query(ModeGet)
}
