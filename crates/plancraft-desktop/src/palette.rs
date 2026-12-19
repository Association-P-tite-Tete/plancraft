//! Rail des métiers et palettes d'outils (S14.9), générés depuis les outils déclarés au
//! registre : aucun outil n'existe seulement dans l'interface (REQ-08).

use plancraft_commands::mode::Mode;
use plancraft_commands::tools::{trade_icon, Tool, TRADES};
use plancraft_commands::{Registry, Workspace};
use serde::Serialize;

/// Outils que l'application sait conduire à la souris ; les autres sont montrés, mais grisés
/// (ils restent accessibles par la ligne de commande et par un assistant).
pub const INTERACTIVE: &[&str] = &[
    "wall",
    "partition",
    "worktop",
    "cutout",
    "backsplash",
    "roof",
];

/// Outils exécutés d'un geste (voir `ApplyTool`), avec leur commande.
pub const APPLY: &[&str] = &["worktop", "cutout", "backsplash", "roof"];

/// Outil `name` exécuté d'un geste : identifiant et commande, statiques.
pub fn apply_tool(name: &str) -> Option<(&'static str, &'static str)> {
    APPLY.contains(&name).then_some(())?;
    plancraft_commands::tools::TOOLS
        .iter()
        .find(|t| t.id == name)
        .map(|t| (t.id, t.command))
}

/// Un outil de la palette.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PaletteTool {
    /// Identifiant ; nom traduit : clé `tool-<id>`.
    pub id: String,
    /// Commande exécutée.
    pub command: &'static str,
    pub icon: String,
    pub rank: u32,
    /// `simple` ou `advanced`.
    pub level: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shortcut: Option<String>,
    /// L'application sait conduire l'outil à la souris.
    pub available: bool,
    /// Page d'aide de l'outil (S25.4).
    pub help_id: &'static str,
    /// Première phrase de cette page, pour l'infobulle (S25.4/REQ-09).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
}

/// Un métier du rail et sa palette.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Trade {
    /// Identifiant ; nom traduit : clé `trade-<id>` ; couleur : jeton `trade.<id>`.
    pub id: &'static str,
    /// Pastille du rail : icône du manifeste.
    pub icon: &'static str,
    pub tools: Vec<PaletteTool>,
}

/// Outil `id` du registre, avec sa commande.
pub fn tool<'a>(reg: &'a Registry<Workspace>, id: &str) -> Option<(&'static str, &'a Tool)> {
    reg.tools().find(|(_, t)| t.id == id)
}

/// Le mode montre l'outil : le mode simple masque les outils avancés (REQ-05).
pub fn shown(level: Mode, mode: Mode) -> bool {
    mode == Mode::Advanced || level == Mode::Simple
}

/// Rail du mode `mode` : métiers dans l'ordre des jetons, ceux sans outil montré omis (REQ-03) ;
/// outils triés par rang (REQ-04). Filtrer ne réordonne pas : un outil garde sa place relative.
pub fn palette(reg: &Registry<Workspace>, mode: Mode, lang: &str) -> Vec<Trade> {
    TRADES
        .iter()
        .filter_map(|&trade| {
            let mut tools: Vec<PaletteTool> = reg
                .tools()
                .filter(|(_, t)| t.trade == trade && shown(t.level, mode))
                .map(|(command, t)| PaletteTool {
                    id: t.id.clone(),
                    command,
                    icon: t.icon.clone(),
                    rank: t.rank,
                    level: t.level.name(),
                    shortcut: t.shortcut.clone(),
                    available: INTERACTIVE.contains(&t.id.as_str()),
                    help_id: plancraft_commands::help::help_id_of(&t.id, trade),
                    help: plancraft_commands::help::summary_of(&t.id, trade, lang),
                })
                .collect();
            tools.sort_by(|a, b| a.rank.cmp(&b.rank).then_with(|| a.id.cmp(&b.id)));
            (!tools.is_empty()).then(|| Trade {
                id: trade,
                icon: trade_icon(trade).expect("pastille de chaque métier"),
                tools,
            })
        })
        .collect()
}

/// Peut-on prendre l'outil `id` dans le mode `mode` ? Code d'erreur sinon : `tool_hidden`
/// (outil avancé en mode simple) ou `tool_unavailable` (pas encore conduit à la souris).
pub fn check(reg: &Registry<Workspace>, id: &str, mode: Mode) -> Result<(), &'static str> {
    let Some((_, t)) = tool(reg, id) else {
        return Err("tool_unavailable");
    };
    if !shown(t.level, mode) {
        return Err("tool_hidden");
    }
    if !INTERACTIVE.contains(&id) {
        return Err("tool_unavailable");
    }
    Ok(())
}
