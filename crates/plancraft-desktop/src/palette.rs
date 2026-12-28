//! Rail des métiers et palettes d'outils (S14.9), générés depuis les outils déclarés au
//! registre : aucun outil n'existe seulement dans l'interface (REQ-08).

use plancraft_commands::keymap::{self, Action};
use plancraft_commands::mode::Mode;
use plancraft_commands::tools::{trade_icon, Gesture, Tool, ToolSpec, TRADES};
use plancraft_commands::{Registry, Workspace};
use serde::Serialize;

/// Outil déclaré `name`, en code.
fn spec(name: &str) -> Option<&'static ToolSpec> {
    plancraft_commands::tools::TOOLS
        .iter()
        .find(|t| t.id == name)
}

/// L'application sait conduire l'outil à la souris : chaque outil déclaré a un geste
/// (S24.1/REQ-01) ; un outil inconnu ne l'est pas.
pub fn interactive(name: &str) -> bool {
    spec(name).is_some()
}

/// Outil `name` exécuté sur la sélection (geste `apply`, voir `ApplyTool`) : identifiant et
/// commande, statiques.
pub fn apply_tool(name: &str) -> Option<(&'static str, &'static str)> {
    spec(name)
        .filter(|t| t.gesture == Gesture::Apply)
        .map(|t| (t.id, t.command))
}

/// Outil `name` conduit par un geste de saisie (S24.1) : identifiant, commande, geste et hôte.
/// Mur et Cloison gardent leur outil propre (accrochage, fermeture, épaisseur), Croquis aussi.
pub fn gesture_tool(
    name: &str,
) -> Option<(&'static str, &'static str, Gesture, Option<&'static str>)> {
    spec(name)
        .filter(|t| {
            t.gesture != Gesture::Apply
                && !matches!(t.id, "wall" | "partition" | crate::sketch_ui::SKETCH_TOOL)
                && crate::annotate::Kind::of(t.id).is_none()
        })
        .map(|t| (t.id, t.command, t.gesture, t.host))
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
pub fn palette(reg: &Registry<Workspace>, keymap: &[Action], mode: Mode, lang: &str) -> Vec<Trade> {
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
                    shortcut: shortcut(keymap, &t.id).map(str::to_owned),
                    available: interactive(&t.id),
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

/// Raccourci en vigueur de l'outil `id` (S25.3).
fn shortcut<'a>(keymap: &'a [Action], id: &str) -> Option<&'a str> {
    keymap
        .iter()
        .find(|a| a.id.strip_prefix(keymap::TOOL) == Some(id))
        .and_then(|a| a.effective.as_deref())
}

/// Outil dont le raccourci en vigueur est `key` (majuscule ou minuscule), parmi ceux que le mode
/// montre et que l'application conduit.
pub fn by_shortcut(
    reg: &Registry<Workspace>,
    keymap: &[Action],
    mode: Mode,
    key: &str,
) -> Option<String> {
    let key = keymap::normalize(key)?;
    reg.tools()
        .find(|(_, t)| {
            shortcut(keymap, &t.id) == Some(&key) && shown(t.level, mode) && interactive(&t.id)
        })
        .map(|(_, t)| t.id.clone())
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
    if !interactive(id) {
        return Err("tool_unavailable");
    }
    Ok(())
}
