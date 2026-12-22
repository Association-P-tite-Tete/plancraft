//! Thème de l'interface et jetons de design (S14.7) : `theme.set`, `theme.get`.
//!
//! Les jetons viennent du fichier unique `design/tokens.json` (couleurs claires et sombres des
//! métiers, des phases, de l'encre, de la sélection, des surfaces ; polices ; rayons ;
//! espacements). Le thème est une préférence de l'utilisateur, gardée hors du projet, comme le
//! mode (S14.3).

use std::sync::OnceLock;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::command::{CommandInfo, Example, Query, Session};
use crate::{CommandError, Registry, Workspace};

static TOKENS: &str = include_str!("../../../design/tokens.json");

/// Ancienne clé du stockage de l'application (avant S25.2), reprise par `prefs`.
pub const PREFERENCE_KEY: &str = "preferences/theme.json";

/// Thème choisi.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    Light,
    Dark,
    /// Celui du système.
    #[default]
    System,
}

impl Theme {
    pub fn name(self) -> &'static str {
        match self {
            Theme::Light => "light",
            Theme::Dark => "dark",
            Theme::System => "system",
        }
    }
}

/// Thème appliqué : clair ou sombre.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Resolved {
    Light,
    Dark,
}

impl Resolved {
    fn key(self) -> &'static str {
        match self {
            Resolved::Light => "light",
            Resolved::Dark => "dark",
        }
    }
}

/// Fichier de jetons, tel qu'écrit.
pub fn raw() -> &'static Value {
    static RAW: OnceLock<Value> = OnceLock::new();
    RAW.get_or_init(|| serde_json::from_str(TOKENS).expect("design/tokens.json valide"))
}

fn is_color(v: &Value) -> bool {
    v.as_object()
        .is_some_and(|o| o.len() == 2 && o.contains_key("light") && o.contains_key("dark"))
}

fn resolve(v: &Value, theme: Resolved) -> Value {
    if is_color(v) {
        return v[theme.key()].clone();
    }
    match v {
        Value::Object(o) => Value::Object(
            o.iter()
                .filter(|(k, _)| !k.starts_with('$') && *k != "contrast" && *k != "version")
                .map(|(k, v)| {
                    // Polices : famille seulement (les fichiers sont embarqués par l'interface).
                    let v = match v.get("family") {
                        Some(f) if v.get("file").is_some() => f.clone(),
                        _ => resolve(v, theme),
                    };
                    (k.clone(), v)
                })
                .collect::<Map<_, _>>(),
        ),
        other => other.clone(),
    }
}

/// Jetons du thème `theme` : même arbre que `design/tokens.json`, une valeur par couleur.
pub fn tokens(theme: Resolved) -> Value {
    resolve(raw(), theme)
}

/// Couleur du jeton `path` (`trade.water`, `selection`…) en RGBA 8 bits, pour le rendu.
pub fn rgba(path: &str, theme: Resolved) -> Option<[u8; 4]> {
    let mut v = raw();
    for k in path.split('.') {
        v = v.get(k)?;
    }
    let h = v.get(theme.key())?.as_str()?.strip_prefix('#')?;
    let c = |i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok();
    Some([c(0)?, c(2)?, c(4)?, 255])
}

/// Thème choisi : celui de la session, sinon la préférence gardée, sinon celui du système.
pub fn current(ws: &Workspace) -> Theme {
    if let Some(t) = ws.ui_theme {
        return t;
    }
    // Préférence commune (S25.2/REQ-07), anciens fichiers repris par `prefs`.
    crate::prefs::stored_value(ws, "theme")
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default()
}

/// Thème appliqué.
pub fn resolved(ws: &Workspace) -> Resolved {
    match current(ws) {
        Theme::Light => Resolved::Light,
        Theme::Dark => Resolved::Dark,
        Theme::System if ws.system_dark => Resolved::Dark,
        Theme::System => Resolved::Light,
    }
}

// --- theme.set -------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetInput {
    /// `light`, `dark` ou `system`.
    pub theme: Theme,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct SetOutput {
    pub theme: Theme,
}

/// `theme.set` (REQ-06 à REQ-08) : préférence de l'utilisateur, hors historique et hors projet.
pub struct ThemeSet;
impl CommandInfo for ThemeSet {
    type Input = SetInput;
    type Output = SetOutput;
    const NAME: &'static str = "theme.set";
    const SUMMARY_KEY: &'static str = "theme-set-summary";
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"theme": "dark"}"#,
        output: r#"{"theme": "dark"}"#,
    }];
}

impl Session<Workspace> for ThemeSet {
    fn run(&self, input: SetInput, ws: &mut Workspace) -> Result<SetOutput, CommandError> {
        // Préférence commune (S25.2/REQ-07). Hôte sans stockage : le thème reste celui de la
        // session.
        let mut v = serde_json::Map::new();
        v.insert("theme".into(), input.theme.name().into());
        let _ = crate::prefs::store(ws, &v);
        ws.ui_theme = Some(input.theme);
        Ok(SetOutput { theme: input.theme })
    }
}

// --- theme.get -------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetInput {}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct GetOutput {
    pub theme: Theme,
    pub resolved: Resolved,
    /// Jetons du thème appliqué : `trade.*`, `phase.*`, `ink`, `selection`, `surface.*`,
    /// `font.*` (familles), `radius.*`, `space.*`.
    pub tokens: Value,
}

/// `theme.get` : thème choisi, thème appliqué et jetons de design.
pub struct ThemeGet;
impl CommandInfo for ThemeGet {
    type Input = GetInput;
    type Output = GetOutput;
    const NAME: &'static str = "theme.get";
    const SUMMARY_KEY: &'static str = "theme-get-summary";
}

impl Query<Workspace> for ThemeGet {
    fn run(&self, _: GetInput, ws: &Workspace) -> Result<GetOutput, CommandError> {
        let r = resolved(ws);
        Ok(GetOutput {
            theme: current(ws),
            resolved: r,
            tokens: tokens(r),
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_session(ThemeSet)?;
    reg.register_query(ThemeGet)
}
