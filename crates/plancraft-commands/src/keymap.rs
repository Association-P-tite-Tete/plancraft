//! Raccourcis clavier (S25.3) : `keymap.get`, `keymap.set`, `keymap.reset`.
//!
//! Les actions viennent des outils déclarés au registre (S14.9) et des entrées de menu
//! ([`MENUS`]), sans autre liste (REQ-02). L'utilisateur ne change que la surcharge, gardée sous
//! la clé `keymap` de ses préférences ; les raccourcis par défaut restent dans les déclarations.
//! Un raccourci s'écrit toujours de la même façon : `M`, `F2`, `CmdOrCtrl+Shift+S`. `CmdOrCtrl` se
//! lit Cmd sur macOS et Ctrl ailleurs (REQ-09). La touche est le caractère produit, pas sa place
//! sur le clavier.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Example, Kind, Registry};

/// Commandes qui règlent le poste de l'utilisateur : offertes à l'interface et à la CLI, pas aux
/// agents MCP, comme `prefs.set`.
pub const INTERFACE_ONLY: &[&str] = &["keymap.set", "keymap.reset"];

/// Clé des surcharges dans les préférences (`preferences/app.json`).
pub const PREFERENCE: &str = "keymap";
/// Préfixes des identifiants d'action.
pub const TOOL: &str = "tool:";
pub const MENU: &str = "menu:";

/// Entrée de menu : action, clé du libellé, raccourci par défaut.
pub type MenuItem = (&'static str, &'static str, Option<&'static str>);

pub const FILE: &[MenuItem] = &[
    ("new", "menu-file-new", Some("CmdOrCtrl+N")),
    ("open", "menu-file-open", Some("CmdOrCtrl+O")),
    ("save", "menu-file-save", Some("CmdOrCtrl+S")),
    ("save_as", "menu-file-save_as", Some("CmdOrCtrl+Shift+S")),
    ("export", "menu-file-export", Some("CmdOrCtrl+E")),
    ("print", "menu-file-print", Some("CmdOrCtrl+P")),
    ("close_tab", "menu-file-close_tab", Some("CmdOrCtrl+W")),
    ("close", "menu-file-close", None),
    ("quit", "menu-file-quit", Some("CmdOrCtrl+Q")),
];
pub const EDIT: &[MenuItem] = &[
    ("undo", "menu-edit-undo", Some("CmdOrCtrl+Z")),
    ("redo", "menu-edit-redo", Some("CmdOrCtrl+Shift+Z")),
];
pub const VIEW: &[MenuItem] = &[
    ("fit", "menu-view-fit", Some("CmdOrCtrl+0")),
    ("zoom_in", "menu-view-zoom_in", Some("CmdOrCtrl+=")),
    ("zoom_out", "menu-view-zoom_out", Some("CmdOrCtrl+-")),
    ("compare_variants", "menu-view-compare_variants", None),
];
/// Thèmes du menu Affichage > Thème (S14.7) : action `theme:<thème>`.
pub const THEMES: &[MenuItem] = &[
    ("theme:light", "theme-light", None),
    ("theme:dark", "theme-dark", None),
    ("theme:system", "theme-system", None),
];
pub const PREFS: &[MenuItem] = &[("prefs", "prefs-open", Some("CmdOrCtrl+,"))];
/// Langues du menu Préférences > Langue (S22.2) : action `language:<langue>`, chaque langue
/// écrite dans sa propre langue.
pub const LANGUAGES: &[MenuItem] = &[
    ("language:fr", "prefs-language-name-fr", None),
    ("language:en", "prefs-language-name-en", None),
];
/// Menu Aide : guide embarqué (S25.4 ; F1 est lue par la vue et les panneaux, qui donnent le
/// contexte), aide-mémoire des raccourcis (S25.3), rapports d'incident (S25.10), À propos. Sous macOS,
/// À propos est dans le menu de l'application.
pub const HELP: &[MenuItem] = &[
    ("help", "menu-help-guide", None),
    ("cheatsheet", "keymap-cheatsheet", None),
    ("crash_reports", "crash-menu", None),
    ("about", "about-menu", None),
];

/// Entrées de menu par rubrique (clé du titre), dans l'ordre des menus.
pub const MENUS: &[(&str, &[MenuItem])] = &[
    ("menu-file", FILE),
    ("menu-edit", EDIT),
    ("menu-view", VIEW),
    ("menu-view-theme", THEMES),
    ("prefs-title", PREFS),
    ("prefs-language-title", LANGUAGES),
    ("menu-help", HELP),
];

/// Touches fixes de l'application, clé de leur effet : elles ne se changent pas et figurent dans
/// l'aide-mémoire.
pub const FIXED: &[(&str, &str)] = &[
    ("CmdOrCtrl+C", "keymap-fixed-copy"),
    ("CmdOrCtrl+V", "keymap-fixed-paste"),
    ("CmdOrCtrl+D", "keymap-fixed-duplicate"),
    ("R", "keymap-fixed-rotate"),
    ("Delete", "keymap-fixed-delete"),
    ("Escape", "keymap-fixed-escape"),
    // Ctrl partout : macOS garde Cmd+Tab.
    ("Ctrl+Tab", "keymap-fixed-next-view"),
    ("CmdOrCtrl+\\", "keymap-fixed-split"),
    ("F1", "keymap-fixed-help"),
    ("F6", "keymap-fixed-region"),
    ("F9", "keymap-fixed-grid"),
    ("F10", "keymap-fixed-angles"),
];
/// Raccourcis tenus par le système ou par tout champ de texte (REQ-05). Les touches [`FIXED`] et
/// [`FIXED_KEYS`] le sont aussi.
const RESERVED: &[&str] = &[
    "CmdOrCtrl+Q",
    "Alt+F4",
    "CmdOrCtrl+Alt+Delete",
    "CmdOrCtrl+H",
    "CmdOrCtrl+A",
    "CmdOrCtrl+X",
    // macOS : réduire la fenêtre, passer à la suivante.
    "CmdOrCtrl+M",
    "CmdOrCtrl+`",
];
/// Touches du tracé, de la sélection, du focus et de l'aide, avec ou sans modificateur.
const FIXED_KEYS: &[&str] = &[
    "Enter",
    "Escape",
    "Tab",
    "Space",
    "Backspace",
    "Delete",
    "ArrowLeft",
    "ArrowRight",
    "ArrowUp",
    "ArrowDown",
    "F1",
    "F6",
    "F9",
    "F10",
];
/// Signes admis derrière Ctrl ou Cmd : les menus de chaque système les connaissent.
const SIGNS: &str = ",-./;'=[]`\\";

/// Où un raccourci agit. Un raccourci `global` gêne ceux de tous les contextes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Context {
    /// Toute l'application (menus).
    Global,
    /// Vue de dessin (outils).
    Plan,
}

impl Context {
    fn meets(self, other: Context) -> bool {
        self == other || self == Context::Global || other == Context::Global
    }
}

/// Une action et ses raccourcis.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Action {
    /// `tool:<outil>` ou `menu:<entrée>`.
    pub id: String,
    pub context: Context,
    /// Clé du nom traduit.
    pub label_key: String,
    /// Clé du titre de la rubrique : métier de l'outil ou menu.
    pub group_key: String,
    /// Raccourci déclaré par l'outil ou le menu.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
    /// Raccourci en vigueur ; absent : aucun.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective: Option<String>,
}

/// Forme unique d'un raccourci ; `None` s'il ne peut pas en être un.
///
/// Une lettre seule, `F1` à `F12` avec ou sans Maj, ou Ctrl/Cmd avec une lettre, un chiffre ou un
/// signe. Alt n'est admis que pour reconnaître les raccourcis du système ([`reserved`]).
pub fn normalize(text: &str) -> Option<String> {
    let mut parts: Vec<&str> = text.split('+').map(str::trim).collect();
    let key = parts.pop()?;
    let (mut ctrl, mut alt, mut shift) = (false, false, false);
    for m in parts {
        let slot = match m.to_ascii_lowercase().as_str() {
            "cmdorctrl" | "commandorcontrol" | "ctrl" | "control" | "cmd" | "command" => &mut ctrl,
            "alt" | "option" => &mut alt,
            "shift" => &mut shift,
            _ => return None,
        };
        *slot = true;
    }
    let mut chars = key.chars();
    let key = match (chars.next(), chars.next()) {
        (None, _) => return None,
        (Some(c), None) if c.is_alphabetic() => c.to_uppercase().collect(),
        // Maj sert à produire le signe ou le chiffre sur certains claviers : elle n'en fait pas
        // partie.
        (Some(c), None) if c.is_ascii_digit() || SIGNS.contains(c) => {
            if shift {
                return None;
            }
            c.to_string()
        }
        (Some(_), None) => return None,
        _ => FIXED_KEYS
            .iter()
            .find(|k| k.eq_ignore_ascii_case(key))
            .map(|k| (*k).to_owned())
            .or_else(|| {
                let n: u8 = key.strip_prefix(['F', 'f'])?.parse().ok()?;
                (1..=12).contains(&n).then(|| format!("F{n}"))
            })?,
    };
    let mut out = String::new();
    for (on, name) in [(ctrl, "CmdOrCtrl+"), (alt, "Alt+"), (shift, "Shift+")] {
        if on {
            out.push_str(name);
        }
    }
    out.push_str(&key);
    Some(out)
}

/// Raccourci (forme unique) tenu par le système ou par une touche fixe de l'application.
pub fn reserved(shortcut: &str) -> bool {
    let key = shortcut.rsplit('+').next().unwrap_or(shortcut);
    RESERVED.contains(&shortcut)
        || FIXED_KEYS.contains(&key)
        || FIXED.iter().any(|(k, _)| *k == shortcut)
}

/// Raccourci (forme unique) que l'action peut prendre : une lettre seule sert les outils, un
/// menu veut Ctrl, Cmd ou une touche de fonction. Un chiffre ou un signe avec Ctrl ne va qu'aux
/// menus : la vue de dessin ne reçoit pas ces touches. `combo_key` (bureau) et `isCombo`
/// (navigateur) transmettent aux outils les raccourcis admis ici, listés dans
/// `tests/fixtures/tool_shortcuts.json`.
fn allowed(shortcut: &str, context: Context) -> bool {
    if shortcut.contains("Alt+") {
        return false;
    }
    let key = shortcut.rsplit('+').next().unwrap_or(shortcut);
    let function = key.len() > 1 && key.starts_with('F');
    let letter = key.chars().all(char::is_alphabetic);
    let accent = !key.is_ascii();
    if shortcut.starts_with("CmdOrCtrl+") {
        return !accent && (letter || function || context == Context::Global);
    }
    function || (context == Context::Plan && letter && !shortcut.contains('+'))
}

fn text(lang: &str, key: &str) -> String {
    crate::i18n::translate(lang, key, &Map::new())
}

/// Texte d'un raccourci pour l'utilisateur (REQ-09) : Cmd sur macOS, Ctrl ailleurs, Maj traduite.
pub fn display(shortcut: &str, lang: &str, mac: bool) -> String {
    shortcut
        .split('+')
        .map(|k| match k {
            "CmdOrCtrl" if mac => "Cmd".to_owned(),
            "CmdOrCtrl" => "Ctrl".to_owned(),
            "Shift" => text(lang, "keymap-key-shift"),
            "Delete" => text(lang, "keymap-key-delete"),
            "Escape" => text(lang, "keymap-key-escape"),
            k => k.to_owned(),
        })
        .collect::<Vec<_>>()
        .join("+")
}

/// Actions, raccourcis par défaut seulement : outils dans l'ordre du rail, puis menus.
fn declared(reg: &Registry<Workspace>) -> Vec<Action> {
    let mut tools: Vec<_> = reg.tools().map(|(_, t)| t).collect();
    let rail = |trade: &str| crate::tools::TRADES.iter().position(|t| *t == trade);
    tools.sort_by(|a, b| (rail(&a.trade), a.rank, &a.id).cmp(&(rail(&b.trade), b.rank, &b.id)));
    let of_tool = tools.into_iter().map(|t| Action {
        id: format!("{TOOL}{}", t.id),
        context: Context::Plan,
        label_key: format!("tool-{}", t.id),
        group_key: format!("trade-{}", t.trade),
        default: t.shortcut.as_deref().and_then(normalize),
        effective: None,
    });
    let of_menu = MENUS.iter().flat_map(|(group, items)| {
        items.iter().map(move |(id, key, shortcut)| Action {
            id: format!("{MENU}{id}"),
            context: Context::Global,
            label_key: (*key).to_owned(),
            group_key: (*group).to_owned(),
            default: shortcut.and_then(normalize),
            effective: None,
        })
    });
    of_tool.chain(of_menu).collect()
}

/// Surcharges enregistrées, telles quelles.
fn overrides(ws: &Workspace) -> Map<String, Value> {
    match crate::prefs::stored(ws).get(PREFERENCE) {
        Some(Value::Object(m)) => m.clone(),
        _ => Map::new(),
    }
}

/// Surcharge utilisable de l'action : `Some(None)`, sans raccourci. Une valeur que l'application
/// n'aurait pas acceptée (fichier retouché à la main) est ignorée.
fn chosen(a: &Action, overrides: &Map<String, Value>) -> Option<Option<String>> {
    match overrides.get(&a.id)? {
        Value::Null => Some(None),
        Value::String(s) => {
            let s = normalize(s)?;
            (allowed(&s, a.context) && !reserved(&s)).then_some(Some(s))
        }
        _ => None,
    }
}

/// Une autre action tient déjà `shortcut` dans un contexte qui rencontre `context`.
fn holder<'a>(
    actions: &'a [Action],
    id: &str,
    context: Context,
    shortcut: &str,
) -> Option<&'a Action> {
    actions.iter().find(|a| {
        a.id != id && a.context.meets(context) && a.effective.as_deref() == Some(shortcut)
    })
}

fn resolve(reg: &Registry<Workspace>, overrides: &Map<String, Value>) -> Vec<Action> {
    let mut actions = declared(reg);
    let picked: Vec<_> = actions.iter().map(|a| chosen(a, overrides)).collect();
    // Les choix de l'utilisateur d'abord : un raccourci par défaut ajouté par une version plus
    // récente ne prend pas la touche d'une surcharge.
    for choices in [true, false] {
        for i in 0..actions.len() {
            let wanted = match &picked[i] {
                Some(s) if choices => s.clone(),
                None if !choices => actions[i].default.clone(),
                _ => continue,
            };
            let free = wanted
                .filter(|s| holder(&actions, &actions[i].id, actions[i].context, s).is_none());
            actions[i].effective = free;
        }
    }
    actions
}

/// Toutes les actions et leur raccourci en vigueur.
pub fn actions(reg: &Registry<Workspace>, ws: &Workspace) -> Vec<Action> {
    resolve(reg, &overrides(ws))
}

fn action_not_found(id: &str, at: String) -> CommandError {
    CommandError::new("action_not_found")
        .param("action", id)
        .at(at)
}

fn conflict(ws: &Workspace, shortcut: &str, holder: &Action) -> CommandError {
    let lang = crate::language::current(ws);
    CommandError::new("shortcut_conflict")
        .param("shortcut", shortcut)
        .param("action", holder.id.clone())
        .param("name", text(&lang, &holder.label_key))
}

fn read<T: serde::de::DeserializeOwned>(name: &str, input: Value) -> Result<T, CommandError> {
    serde_json::from_value(input).map_err(|e| {
        CommandError::new("invalid_input")
            .param("command", name)
            .param("field", "/")
            .param("detail", e.to_string())
    })
}

fn output<T: Serialize>(out: &T) -> Result<Value, CommandError> {
    Ok(serde_json::to_value(out).expect("sortie sérialisable"))
}

// --- keymap.get ------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetInput {
    /// Actions voulues ; absentes : toutes.
    #[serde(default)]
    pub actions: Option<Vec<String>>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct GetOutput {
    /// Outils dans l'ordre du rail, puis entrées de menu.
    pub actions: Vec<Action>,
}

/// `keymap.get` (REQ-01).
pub struct KeymapGet;
impl CommandInfo for KeymapGet {
    type Input = GetInput;
    type Output = GetOutput;
    const NAME: &'static str = "keymap.get";
    const SUMMARY_KEY: &'static str = "keymap-get-summary";
    const ERRORS: &'static [&'static str] = &["action_not_found"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"actions": ["tool:wall", "menu:undo"]}"#,
        output: r#"{"actions": [{"id": "tool:wall", "context": "plan", "label_key": "tool-wall", "group_key": "trade-structure", "default": "M", "effective": "M"}, {"id": "menu:undo", "context": "global", "label_key": "menu-edit-undo", "group_key": "menu-edit", "default": "CmdOrCtrl+Z", "effective": "CmdOrCtrl+Z"}]}"#,
    }];
}

fn get(reg: &Registry<Workspace>, input: Value, ws: &mut Workspace) -> Result<Value, CommandError> {
    let input: GetInput = read(KeymapGet::NAME, input)?;
    let mut actions = actions(reg, ws);
    if let Some(ids) = &input.actions {
        for (i, id) in ids.iter().enumerate() {
            if !actions.iter().any(|a| &a.id == id) {
                return Err(action_not_found(id, format!("/actions/{i}")));
            }
        }
        actions.retain(|a| ids.contains(&a.id));
    }
    output(&GetOutput { actions })
}

// --- keymap.set ------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetInput {
    /// Action : `tool:<outil>` ou `menu:<entrée>`, lue par `keymap.get`.
    pub action: String,
    /// Nouveau raccourci (`M`, `F2`, `CmdOrCtrl+Shift+S`) ; `null` : l'action n'en a plus.
    pub shortcut: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct SetOutput {
    pub action: String,
    /// Raccourci en vigueur, dans sa forme unique ; `null` : aucun.
    pub effective: Option<String>,
}

/// `keymap.set` (REQ-03 à REQ-05, REQ-10) : préférence de l'utilisateur, hors historique et hors
/// projet.
pub struct KeymapSet;
impl CommandInfo for KeymapSet {
    type Input = SetInput;
    type Output = SetOutput;
    const NAME: &'static str = "keymap.set";
    const SUMMARY_KEY: &'static str = "keymap-set-summary";
    const ERRORS: &'static [&'static str] = &[
        "action_not_found",
        "invalid_input",
        "shortcut_conflict",
        "shortcut_reserved",
        "storage_failed",
    ];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"action": "tool:wall", "shortcut": "K"}"#,
        output: r#"{"action": "tool:wall", "effective": "K"}"#,
    }];
}

fn set(reg: &Registry<Workspace>, input: Value, ws: &mut Workspace) -> Result<Value, CommandError> {
    let SetInput { action, shortcut } = read(KeymapSet::NAME, input)?;
    let mut saved = overrides(ws);
    let actions = resolve(reg, &saved);
    let a = actions
        .iter()
        .find(|a| a.id == action)
        .ok_or_else(|| action_not_found(&action, "/action".into()))?;
    let effective = match shortcut {
        None => None,
        Some(text) => {
            let s = normalize(&text).ok_or_else(|| unusable(&text))?;
            // Reprendre son propre raccourci par défaut (Quitter) n'est pas un choix à refuser.
            if a.default.as_deref() != Some(&s) {
                if reserved(&s) {
                    return Err(CommandError::new("shortcut_reserved")
                        .param("shortcut", s)
                        .at("/shortcut"));
                }
                if !allowed(&s, a.context) {
                    return Err(unusable(&text));
                }
            }
            if let Some(h) = holder(&actions, &a.id, a.context, &s) {
                return Err(conflict(ws, &s, h).at("/shortcut"));
            }
            Some(s)
        }
    };
    if effective == a.default {
        saved.remove(&action);
    } else {
        saved.insert(
            action.clone(),
            effective.clone().map_or(Value::Null, Value::String),
        );
    }
    store(ws, saved)?;
    output(&SetOutput { action, effective })
}

/// Texte qui n'est pas un raccourci, ou que l'action ne peut pas prendre : `invalid_input`, avec
/// un message qui dit ce qui est admis.
fn unusable(text: &str) -> CommandError {
    let mut e = CommandError::new("invalid_input")
        .param("command", KeymapSet::NAME)
        .param("field", "/shortcut")
        .param("shortcut", text)
        .at("/shortcut");
    e.message_key = "error-shortcut-invalid".into();
    e
}

fn store(ws: &Workspace, saved: Map<String, Value>) -> Result<(), CommandError> {
    let value = (!saved.is_empty()).then_some(Value::Object(saved));
    crate::prefs::store_raw(ws, PREFERENCE, value)
}

// --- keymap.reset ----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ResetInput {
    /// Actions à remettre à leur raccourci par défaut ; absentes ou vides : toutes.
    #[serde(default)]
    pub actions: Option<Vec<String>>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ResetOutput {
    /// Actions dont la surcharge a été retirée.
    pub reset: Vec<String>,
}

/// `keymap.reset` (REQ-06).
pub struct KeymapReset;
impl CommandInfo for KeymapReset {
    type Input = ResetInput;
    type Output = ResetOutput;
    const NAME: &'static str = "keymap.reset";
    const SUMMARY_KEY: &'static str = "keymap-reset-summary";
    const ERRORS: &'static [&'static str] =
        &["action_not_found", "shortcut_conflict", "storage_failed"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{}"#,
        output: r#"{"reset": []}"#,
    }];
}

fn reset(
    reg: &Registry<Workspace>,
    input: Value,
    ws: &mut Workspace,
) -> Result<Value, CommandError> {
    let ids = read::<ResetInput>(KeymapReset::NAME, input)?
        .actions
        .unwrap_or_default();
    let mut saved = overrides(ws);
    if ids.is_empty() {
        let reset = saved.keys().cloned().collect();
        store(ws, Map::new())?;
        return output(&ResetOutput { reset });
    }
    let known = declared(reg);
    for (i, id) in ids.iter().enumerate() {
        if !known.iter().any(|a| &a.id == id) {
            return Err(action_not_found(id, format!("/actions/{i}")));
        }
    }
    let mut reset = Vec::new();
    for id in &ids {
        if saved.remove(id).is_some() {
            reset.push(id.clone());
        }
    }
    // Le raccourci par défaut a pu être donné à une autre action entre-temps : la nommer plutôt
    // que de rendre une action sans raccourci.
    let actions = resolve(reg, &saved);
    for a in actions.iter().filter(|a| ids.contains(&a.id)) {
        let Some(s) = a.default.as_deref() else {
            continue;
        };
        if let Some(h) = holder(&actions, &a.id, a.context, s) {
            return Err(conflict(ws, s, h).at("/actions"));
        }
    }
    store(ws, saved)?;
    output(&ResetOutput { reset })
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_meta::<KeymapGet>(Kind::Read, get)?;
    reg.register_meta::<KeymapSet>(Kind::Session, set)?;
    reg.register_meta::<KeymapReset>(Kind::Session, reset)
}
