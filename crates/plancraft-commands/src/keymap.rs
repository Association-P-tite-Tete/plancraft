//! Raccourcis clavier personnalisables (S25.3) : `keymap.get`, `keymap.set`, `keymap.reset`.
//! L'aide-mémoire PDF, `keymap.cheatsheet`, vit avec le rendu PDF (`plancraft-render`).
//!
//! Les actions viennent des outils déclarés au registre ([`crate::tools::TOOLS`], contexte
//! `plan`) et des entrées de menu ([`MENUS`], contexte `global`), sans autre liste (REQ-02). Les
//! surcharges de l'utilisateur sont la préférence `keymap` (`{action: raccourci | null}`, `null` :
//! aucun raccourci), dans le stockage de l'application et jamais dans le projet ; elles valent
//! dans le bureau comme dans le navigateur.
//!
//! Un raccourci s'écrit `CmdOrCtrl+Shift+Z` : modificateurs `CmdOrCtrl`, `Alt`, `Shift` dans cet
//! ordre, puis une touche (le caractère produit, en majuscule, ou un nom : `F1`…`F12`,
//! `Delete`, `Backspace`, `Enter`, `Escape`, `Tab`, `Space`, `Home`, `End`, `PageUp`,
//! `PageDown`, flèches). `CmdOrCtrl` s'affiche Cmd sous macOS et Ctrl ailleurs (REQ-09).

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::project::Workspace;
use crate::tools::ToolSpec;
use crate::{CommandError, CommandInfo, Example, Query, Registry, Session};

/// Préférence des surcharges.
pub const PREFERENCE: &str = "keymap";

/// Entrée de menu : identifiant (action de menu), clé du libellé, raccourci par défaut, menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuEntry {
    pub id: &'static str,
    pub label: &'static str,
    pub default: Option<&'static str>,
    /// Menu : `file`, `edit`, `view`, `prefs`, `help`.
    pub menu: &'static str,
}

const fn m(
    id: &'static str,
    label: &'static str,
    default: Option<&'static str>,
    menu: &'static str,
) -> MenuEntry {
    MenuEntry {
        id,
        label,
        default,
        menu,
    }
}

/// Entrées de menu de l'application, dans l'ordre des menus. Les menus du bureau sont construits
/// depuis cette table (raccourcis effectifs compris, REQ-07).
pub const MENUS: &[MenuEntry] = &[
    m("new", "menu-file-new", Some("CmdOrCtrl+N"), "file"),
    m("open", "menu-file-open", Some("CmdOrCtrl+O"), "file"),
    m("save", "menu-file-save", Some("CmdOrCtrl+S"), "file"),
    m(
        "save_as",
        "menu-file-save_as",
        Some("CmdOrCtrl+Shift+S"),
        "file",
    ),
    m("close", "menu-file-close", Some("CmdOrCtrl+W"), "file"),
    m("undo", "menu-edit-undo", Some("CmdOrCtrl+Z"), "edit"),
    m("redo", "menu-edit-redo", Some("CmdOrCtrl+Shift+Z"), "edit"),
    m("fit", "menu-view-fit", Some("CmdOrCtrl+0"), "view"),
    m("zoom_in", "menu-view-zoom_in", Some("CmdOrCtrl+="), "view"),
    m("zoom_out", "menu-view-zoom_out", Some("CmdOrCtrl+-"), "view"),
    m("prefs", "prefs-open", Some("CmdOrCtrl+,"), "prefs"),
    m("cheatsheet", "keymap-cheatsheet-menu", None, "help"),
];

/// Raccourcis réservés par les systèmes : jamais attribués (REQ-05). `Quitter` garde le sien.
pub const RESERVED: &[&str] = &[
    "CmdOrCtrl+Q",
    "Alt+F4",
    "CmdOrCtrl+Alt+Delete",
    "Alt+Tab",
    "CmdOrCtrl+Tab",
];

const NAMED: &[&str] = &[
    "F1",
    "F2",
    "F3",
    "F4",
    "F5",
    "F6",
    "F7",
    "F8",
    "F9",
    "F10",
    "F11",
    "F12",
    "Delete",
    "Backspace",
    "Enter",
    "Escape",
    "Tab",
    "Space",
    "Home",
    "End",
    "PageUp",
    "PageDown",
    "Up",
    "Down",
    "Left",
    "Right",
];

/// Forme canonique d'un raccourci (`ctrl+shift+z` → `CmdOrCtrl+Shift+Z`), `None` si illisible.
pub fn normalize(shortcut: &str) -> Option<String> {
    let parts: Vec<&str> = shortcut
        .split('+')
        .map(str::trim)
        .collect::<Vec<_>>()
        // `CmdOrCtrl++` : la touche est le signe plus.
        .into_iter()
        .collect();
    let (mods, key) = match parts.as_slice() {
        [.., "", ""] => (&parts[..parts.len() - 2], "+"),
        [mods @ .., key] => (mods, *key),
        [] => return None,
    };
    let (mut cmd, mut alt, mut shift) = (false, false, false);
    for md in mods {
        match md.to_ascii_lowercase().as_str() {
            "cmdorctrl" | "commandorcontrol" | "ctrl" | "control" | "cmd" | "command" | "meta"
            | "super" => cmd = true,
            "alt" | "option" => alt = true,
            "shift" => shift = true,
            _ => return None,
        }
    }
    let key = if key.chars().count() == 1 {
        let c = key.chars().next()?;
        if c.is_whitespace() || c.is_control() {
            return None;
        }
        c.to_uppercase().collect::<String>()
    } else {
        let k = match key.to_ascii_lowercase().as_str() {
            "del" | "suppr" => "Delete".to_owned(),
            "esc" => "Escape".to_owned(),
            "return" => "Enter".to_owned(),
            "arrowup" => "Up".to_owned(),
            "arrowdown" => "Down".to_owned(),
            "arrowleft" => "Left".to_owned(),
            "arrowright" => "Right".to_owned(),
            other => NAMED
                .iter()
                .find(|n| n.eq_ignore_ascii_case(other))?
                .to_string(),
        };
        k
    };
    let mut out = String::new();
    for (on, name) in [(cmd, "CmdOrCtrl"), (alt, "Alt"), (shift, "Shift")] {
        if on {
            out.push_str(name);
            out.push('+');
        }
    }
    out.push_str(&key);
    Some(out)
}

/// Raccourci tel que l'utilisateur le lit : `Cmd` sous macOS, `Ctrl` ailleurs (REQ-09).
pub fn display(shortcut: &str, macos: bool) -> String {
    shortcut.replace("CmdOrCtrl", if macos { "Cmd" } else { "Ctrl" })
}

/// Une action et ses raccourcis.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Action {
    /// `tool:<outil>` ou `menu:<entrée>`.
    pub id: String,
    /// `global` (menus) ou `plan` (outils du plan).
    pub context: String,
    /// Métier de l'outil, ou menu de l'entrée : sections de l'aide-mémoire.
    pub group: String,
    /// Clé du libellé traduit.
    pub label: String,
    /// Raccourci par défaut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
    /// Raccourci en vigueur (surcharge, sinon défaut) ; absent : aucun.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective: Option<String>,
}

/// Actions déclarées, raccourcis par défaut seuls (REQ-02).
pub fn declared(tools: &[ToolSpec], menus: &[MenuEntry]) -> Vec<Action> {
    let mut v: Vec<Action> = menus
        .iter()
        .map(|e| Action {
            id: format!("menu:{}", e.id),
            context: "global".into(),
            group: e.menu.into(),
            label: e.label.into(),
            default: e.default.map(str::to_owned),
            effective: e.default.map(str::to_owned),
        })
        .collect();
    let mut tools: Vec<&ToolSpec> = tools.iter().collect();
    tools.sort_by_key(|t| {
        (
            crate::tools::TRADES
                .iter()
                .position(|x| *x == t.trade)
                .unwrap_or(usize::MAX),
            t.rank,
        )
    });
    v.extend(tools.into_iter().map(|t| {
        let d = t.shortcut.and_then(normalize);
        Action {
            id: format!("tool:{}", t.id),
            context: "plan".into(),
            group: t.trade.into(),
            label: format!("tool-{}", t.id),
            effective: d.clone(),
            default: d,
        }
    }));
    v
}

/// Surcharges enregistrées.
pub fn overrides(ws: &Workspace) -> BTreeMap<String, Option<String>> {
    crate::prefs::stored_value(ws, PREFERENCE)
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
        .into_iter()
        .map(|(k, v)| (k, v.as_str().and_then(normalize)))
        .collect()
}

/// Actions avec la surcharge appliquée.
pub fn apply(mut actions: Vec<Action>, over: &BTreeMap<String, Option<String>>) -> Vec<Action> {
    for a in &mut actions {
        if let Some(o) = over.get(&a.id) {
            a.effective = o.clone();
        }
    }
    actions
}

/// Actions de l'application, raccourcis effectifs compris.
pub fn actions(ws: &Workspace) -> Vec<Action> {
    apply(declared(crate::tools::TOOLS, MENUS), &overrides(ws))
}

/// Deux contextes partagent-ils les mêmes touches ? Un raccourci global vaut partout.
fn overlaps(a: &str, b: &str) -> bool {
    a == b || a == "global" || b == "global"
}

/// Contrôle d'une attribution : réservé (REQ-05), puis conflit dans le même contexte (REQ-04).
pub fn check(actions: &[Action], action: &Action, shortcut: &str) -> Result<(), CommandError> {
    if RESERVED.contains(&shortcut) {
        return Err(CommandError::new("shortcut_reserved")
            .param("shortcut", shortcut.to_owned())
            .at("/shortcut"));
    }
    if let Some(other) = actions.iter().find(|o| {
        o.id != action.id
            && o.effective.as_deref() == Some(shortcut)
            && overlaps(&o.context, &action.context)
    }) {
        return Err(CommandError::new("shortcut_conflict")
            .param("shortcut", shortcut.to_owned())
            .param("action", other.id.clone())
            .at("/shortcut"));
    }
    Ok(())
}

fn not_found(action: &str, at: &str) -> CommandError {
    CommandError::new("action_not_found")
        .param("action", action.to_owned())
        .at(at)
}

fn save(ws: &Workspace, over: &BTreeMap<String, Option<String>>) -> Result<(), CommandError> {
    let map: Map<String, Value> = over
        .iter()
        .map(|(k, v)| (k.clone(), v.clone().map_or(Value::Null, Value::String)))
        .collect();
    let mut values = Map::new();
    values.insert(PREFERENCE.into(), Value::Object(map));
    crate::prefs::store(ws, &values)
}

// --- keymap.get ------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetInput {}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct GetOutput {
    pub actions: Vec<Action>,
}

/// `keymap.get` (REQ-01) : chaque action, son raccourci par défaut et son raccourci effectif.
pub struct KeymapGet;
impl CommandInfo for KeymapGet {
    type Input = GetInput;
    type Output = GetOutput;
    const NAME: &'static str = "keymap.get";
    const SUMMARY_KEY: &'static str = "keymap-get-summary";
}

impl Query<Workspace> for KeymapGet {
    fn run(&self, _: GetInput, ws: &Workspace) -> Result<GetOutput, CommandError> {
        Ok(GetOutput {
            actions: actions(ws),
        })
    }
}

// --- keymap.set ------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetInput {
    /// Action : `tool:<outil>` ou `menu:<entrée>`.
    pub action: String,
    /// Nouveau raccourci (`CmdOrCtrl+Shift+K`, `K`) ; `null` : aucun.
    pub shortcut: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct SetOutput {
    pub action: String,
    /// Raccourci désormais en vigueur ; absent : aucun.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective: Option<String>,
}

/// `keymap.set` (REQ-03 à REQ-05, REQ-10) : surcharge gardée dans les préférences, hors
/// historique et hors projet. Pour revenir en arrière : `keymap.reset` de l'action.
pub struct KeymapSet;
impl CommandInfo for KeymapSet {
    type Input = SetInput;
    type Output = SetOutput;
    const NAME: &'static str = "keymap.set";
    const SUMMARY_KEY: &'static str = "keymap-set-summary";
    const ERRORS: &'static [&'static str] = &[
        "shortcut_conflict",
        "shortcut_reserved",
        "action_not_found",
        "invalid_input",
        "storage_failed",
    ];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"action": "tool:wall", "shortcut": "W"}"#,
        output: r#"{"action": "tool:wall", "effective": "W"}"#,
    }];
}

impl Session<Workspace> for KeymapSet {
    fn run(&self, input: SetInput, ws: &mut Workspace) -> Result<SetOutput, CommandError> {
        let all = actions(ws);
        let action = all
            .iter()
            .find(|a| a.id == input.action)
            .ok_or_else(|| not_found(&input.action, "/action"))?;
        let shortcut = match &input.shortcut {
            None => None,
            Some(s) => Some(normalize(s).ok_or_else(|| {
                CommandError::new("invalid_input")
                    .param("command", Self::NAME)
                    .param("field", "shortcut")
                    .at("/shortcut")
            })?),
        };
        if let Some(s) = &shortcut {
            check(&all, action, s)?;
        }
        let mut over = overrides(ws);
        if shortcut == action.default {
            over.remove(&action.id);
        } else {
            over.insert(action.id.clone(), shortcut.clone());
        }
        save(ws, &over)?;
        Ok(SetOutput {
            action: action.id.clone(),
            effective: shortcut,
        })
    }
}

// --- keymap.reset ----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ResetInput {
    /// Actions à remettre par défaut ; absent : toutes (REQ-06).
    #[serde(default)]
    pub actions: Option<Vec<String>>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ResetOutput {
    /// Actions qui avaient une surcharge, retirée.
    pub reset: Vec<String>,
}

/// `keymap.reset` (REQ-06) : retire les surcharges demandées, ou toutes.
pub struct KeymapReset;
impl CommandInfo for KeymapReset {
    type Input = ResetInput;
    type Output = ResetOutput;
    const NAME: &'static str = "keymap.reset";
    const SUMMARY_KEY: &'static str = "keymap-reset-summary";
    const ERRORS: &'static [&'static str] = &["action_not_found", "storage_failed"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{}"#,
        output: r#"{"reset": []}"#,
    }];
}

impl Session<Workspace> for KeymapReset {
    fn run(&self, input: ResetInput, ws: &mut Workspace) -> Result<ResetOutput, CommandError> {
        let mut over = overrides(ws);
        let reset: Vec<String> = match input.actions {
            None => over.keys().cloned().collect(),
            Some(ids) => {
                let known = actions(ws);
                for (i, id) in ids.iter().enumerate() {
                    if !known.iter().any(|a| &a.id == id) {
                        return Err(not_found(id, &format!("/actions/{i}")));
                    }
                }
                ids.into_iter().filter(|id| over.contains_key(id)).collect()
            }
        };
        for id in &reset {
            over.remove(id);
        }
        save(ws, &over)?;
        Ok(ResetOutput { reset })
    }
}

/// Commandes qui écrivent les surcharges : CLI et interface, pas les agents MCP.
pub const WRITES: &[&str] = &["keymap.set", "keymap.reset"];

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(KeymapGet)?;
    reg.register_session(KeymapSet)?;
    reg.register_session(KeymapReset)
}
