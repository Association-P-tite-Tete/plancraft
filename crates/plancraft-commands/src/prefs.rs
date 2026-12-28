//! Préférences de l'application (S25.2) : `prefs.schema`, `prefs.get`, `prefs.set`,
//! `prefs.reset`.
//!
//! Toutes les préférences du poste de travail (langue, unités par défaut, thème, mode, sauvegarde
//! automatique, accrochages, grille, fichiers) sont décrites par un schéma unique ([`DEFS`]) et
//! rangées dans une seule entrée du stockage de l'application, `preferences/app.json`
//! (`{version: 1, values: {...}}`), jamais dans le projet (REQ-09). Une valeur absente vaut sa
//! valeur par défaut. `mode.*`, `theme.*` et `app.language.*` lisent et écrivent les mêmes
//! valeurs (REQ-07) ; les anciens fichiers `preferences/mode.json`, `theme.json` et
//! `language.json` sont repris une fois quand `app.json` n'existe pas encore (REQ-08). Une
//! préférence inconnue lue dans un fichier plus récent est gardée telle quelle.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::OnceLock;

use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Example, Query, Registry, Session};

/// Commandes qui règlent le poste de l'utilisateur : offertes à l'interface et à la CLI, pas aux
/// agents MCP, qui lisent les préférences sans les régler (décision du 2026-12-19).
pub const INTERFACE_ONLY: &[&str] = &["prefs.set", "prefs.reset", "recent.forget"];

/// Entrée du stockage de l'application.
pub const PREFERENCE_KEY: &str = "preferences/app.json";
/// Version du fichier.
pub const VERSION: u32 = 1;
/// Anciens fichiers repris au premier lancement (REQ-08) : clé, préférence, champ.
const LEGACY: &[(&str, &str, &str)] = &[
    (crate::mode::PREFERENCE_KEY, "mode", "mode"),
    (crate::theme::PREFERENCE_KEY, "theme", "theme"),
    (crate::language::PREFERENCE_KEY, "language", "lang"),
];

/// Groupe de la fenêtre Préférences.
pub struct Group {
    pub id: &'static str,
    pub keys: &'static [&'static str],
}

/// Groupes, dans l'ordre de la fenêtre.
pub const GROUPS: &[Group] = &[
    Group {
        id: "general",
        keys: &["language", "mode", "country"],
    },
    Group {
        id: "units",
        keys: &["units.length", "units.area"],
    },
    Group {
        id: "appearance",
        keys: &["theme"],
    },
    Group {
        id: "autosave",
        keys: &[
            "autosave.enabled",
            "autosave.interval_s",
            "autosave.keep_archives",
        ],
    },
    Group {
        id: "drawing",
        keys: &[
            "snap.enabled",
            "snap.tolerance_px",
            "snap.angle_step_deg",
            "grid.visible",
            "grid.step_mm",
        ],
    },
    Group {
        id: "files",
        keys: &["files.default_dir", "files.recent_max"],
    },
    Group {
        id: "updates",
        keys: &["updates.check"],
    },
];

/// Schéma de chaque préférence (`default` compris), par clé.
pub fn defs() -> &'static BTreeMap<&'static str, Value> {
    static DEFS: OnceLock<BTreeMap<&'static str, Value>> = OnceLock::new();
    DEFS.get_or_init(|| {
        let languages: Vec<String> = crate::language::available();
        let int = |min: u32, max: u32, default: u32| {
            json!({"type": "integer", "minimum": min, "maximum": max, "default": default})
        };
        let boolean = |default: bool| json!({"type": "boolean", "default": default});
        let auto = crate::autosave::AutosaveSettings::default();
        [
            (
                "language",
                json!({"type": "string", "enum": languages, "default": "fr"}),
            ),
            // Pays des nouveaux projets (S25.1/REQ-10) : prérempli dans l'assistant.
            (
                "country",
                json!({"type": "string", "pattern": "^[A-Z]{2}$", "default": "FR"}),
            ),
            (
                "units.length",
                json!({"type": "string", "enum": ["mm", "cm", "m", "in", "ft-in"], "default": "mm"}),
            ),
            (
                "units.area",
                json!({"type": "string", "enum": ["m2", "ft2"], "default": "m2"}),
            ),
            (
                "theme",
                json!({"type": "string", "enum": ["light", "dark", "system"], "default": "system"}),
            ),
            (
                "mode",
                json!({"type": "string", "enum": ["simple", "advanced"], "default": "advanced"}),
            ),
            ("autosave.enabled", boolean(auto.enabled)),
            ("autosave.interval_s", int(30, 3600, auto.interval_s)),
            ("autosave.keep_archives", int(0, 1000, auto.keep_archives)),
            ("snap.enabled", boolean(true)),
            ("snap.tolerance_px", int(2, 30, 8)),
            ("snap.angle_step_deg", int(1, 90, 15)),
            ("grid.visible", boolean(true)),
            ("grid.step_mm", int(10, 10_000, 100)),
            (
                "files.default_dir",
                json!({"type": "string", "default": ""}),
            ),
            ("files.recent_max", int(0, 50, 10)),
            // Recherche d'une nouvelle version au démarrage (S25.8/REQ-01, REQ-02).
            ("updates.check", boolean(true)),
        ]
        .into_iter()
        .map(|(k, mut v)| {
            v["x-plancraft-label"] = label_key(k).into();
            (k, v)
        })
        .collect()
    })
}

/// Clé de libellé d'une préférence : `prefs-<clé>` (points et soulignés en tirets).
pub fn label_key(key: &str) -> String {
    format!("prefs-{}", key.replace(['.', '_'], "-"))
}

/// Valeur par défaut d'une préférence.
pub fn default_value(key: &str) -> Value {
    defs()
        .get(key)
        .map_or(Value::Null, |d| d["default"].clone())
}

/// Schéma JSON de toutes les préférences (objet, une propriété par clé).
pub fn schema() -> Value {
    json!({
        "type": "object",
        "properties": defs().iter().map(|(k, v)| (k.to_string(), v.clone())).collect::<Map<_, _>>(),
        "additionalProperties": false,
    })
}

/// Fichier `preferences/app.json`.
#[derive(Debug, Default, Serialize, Deserialize)]
struct File {
    version: u32,
    #[serde(default)]
    values: Map<String, Value>,
}

/// Valeurs enregistrées (sans les valeurs par défaut) ; reprend les anciens fichiers et crée
/// `app.json` quand il n'existe pas encore (REQ-08).
pub fn stored(ws: &Workspace) -> Map<String, Value> {
    let env = ws.env();
    if let Ok(bytes) = env.data_read(PREFERENCE_KEY) {
        return serde_json::from_slice::<File>(&bytes)
            .map(|f| f.values)
            .unwrap_or_default();
    }
    let mut values = Map::new();
    for (file, key, field) in LEGACY {
        let v = env
            .data_read(file)
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .and_then(|v| v.get(*field).cloned());
        if let Some(v) = v.filter(|v| valid(key, v)) {
            values.insert((*key).to_owned(), v);
        }
    }
    if !values.is_empty() {
        let _ = write(ws, &values);
    }
    values
}

/// Valeur par défaut d'une préférence pour ce poste : la langue par défaut est la langue livrée
/// la plus proche des langues du système.
fn default_for(ws: &Workspace, key: &str) -> Value {
    if key == "language" {
        let system: Vec<&str> = ws.system_languages.iter().map(String::as_str).collect();
        return plancraft_i18n::negotiate(&system).into();
    }
    default_value(key)
}

/// Valeur d'une préférence : enregistrée, sinon par défaut.
pub fn value(ws: &Workspace, key: &str) -> Value {
    stored_value(ws, key).unwrap_or_else(|| default_for(ws, key))
}

/// Valeur enregistrée seulement (pas la valeur par défaut).
pub fn stored_value(ws: &Workspace, key: &str) -> Option<Value> {
    stored(ws).get(key).filter(|v| valid(key, v)).cloned()
}

fn valid(key: &str, v: &Value) -> bool {
    defs()
        .get(key)
        .and_then(|s| jsonschema::draft202012::new(s).ok())
        .is_some_and(|val| val.is_valid(v))
}

fn write(ws: &Workspace, values: &Map<String, Value>) -> Result<(), CommandError> {
    let file = File {
        version: VERSION,
        values: values.clone(),
    };
    let bytes = serde_json::to_vec_pretty(&file).expect("préférences sérialisables");
    ws.env()
        .data_write(PREFERENCE_KEY, &bytes)
        .map_err(|e| CommandError::new("storage_failed").param("path", e.path))
}

/// Enregistre des valeurs déjà validées ; les autres préférences enregistrées sont gardées.
pub fn store(ws: &Workspace, values: &Map<String, Value>) -> Result<(), CommandError> {
    let mut all = stored(ws);
    for (k, v) in values {
        all.insert(k.clone(), v.clone());
    }
    write(ws, &all)
}

/// Range `value` sous une clé hors du schéma (raccourcis, S25.3) ; `None` la retire.
pub(crate) fn store_raw(
    ws: &Workspace,
    key: &str,
    value: Option<Value>,
) -> Result<(), CommandError> {
    let mut all = stored(ws);
    match value {
        Some(v) => all.insert(key.to_owned(), v),
        None => all.remove(key),
    };
    write(ws, &all)
}

/// Toutes les préférences, valeurs par défaut comprises.
fn all_values(ws: &Workspace) -> (Map<String, Value>, Vec<String>) {
    let stored = stored(ws);
    let mut values = Map::new();
    let mut defaults = Vec::new();
    for k in defs().keys() {
        match stored.get(*k).filter(|v| valid(k, v)) {
            Some(v) => {
                values.insert((*k).to_owned(), v.clone());
            }
            None => {
                values.insert((*k).to_owned(), default_for(ws, k));
                defaults.push((*k).to_owned());
            }
        }
    }
    (values, defaults)
}

/// Applique à la session les préférences qui la règlent : sauvegarde automatique (REQ-10). Appelé
/// par les hôtes au démarrage, avant d'afficher la fenêtre (REQ-04).
pub fn apply_startup(ws: &mut Workspace) {
    let int = |ws: &Workspace, k: &str| value(ws, k).as_u64().map(|v| v as u32);
    if let Some(b) = value(ws, "autosave.enabled").as_bool() {
        ws.autosave.enabled = b;
    }
    if let Some(v) = int(ws, "autosave.interval_s") {
        ws.autosave.interval_s = v;
    }
    if let Some(v) = int(ws, "autosave.keep_archives") {
        ws.autosave.keep_archives = v;
    }
}

/// Après un changement : la session suit les préférences de mode, thème et langue.
fn sync_session(ws: &mut Workspace, changed: &Map<String, Value>) {
    if changed.contains_key("mode") {
        ws.ui_mode = stored_value(ws, "mode").and_then(|v| serde_json::from_value(v).ok());
    }
    if changed.contains_key("theme") {
        ws.ui_theme = stored_value(ws, "theme").and_then(|v| serde_json::from_value(v).ok());
    }
    if changed.contains_key("language") {
        ws.ui_language = stored_value(ws, "language").and_then(|v| v.as_str().map(str::to_owned));
    }
    if changed.keys().any(|k| k.starts_with("autosave.")) {
        apply_startup(ws);
    }
}

// --- Types des entrées -----------------------------------------------------------------------

/// Valeurs de préférences, une propriété par clé (schéma de chacune).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Values(pub Map<String, Value>);

impl JsonSchema for Values {
    fn schema_name() -> Cow<'static, str> {
        "PrefValues".into()
    }
    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        Schema::try_from(schema()).expect("schéma objet")
    }
}

/// Clé de préférence.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Key(pub String);

impl JsonSchema for Key {
    fn schema_name() -> Cow<'static, str> {
        "PrefKey".into()
    }
    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        let keys: Vec<&str> = defs().keys().copied().collect();
        Schema::try_from(json!({"type": "string", "enum": keys})).expect("schéma objet")
    }
}

// --- prefs.schema ----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SchemaInput {}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct GroupOut {
    pub id: String,
    pub label_key: String,
    pub keys: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct SchemaOutput {
    /// Schéma JSON de toutes les préférences : `default` et `x-plancraft-label` sur chacune.
    pub schema: Value,
    /// Groupes de la fenêtre Préférences, dans l'ordre.
    pub groups: Vec<GroupOut>,
}

/// `prefs.schema` (REQ-01).
pub struct PrefsSchema;
impl CommandInfo for PrefsSchema {
    type Input = SchemaInput;
    type Output = SchemaOutput;
    const NAME: &'static str = "prefs.schema";
    const SUMMARY_KEY: &'static str = "prefs-schema-summary";
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{}"#,
        output: r#"{"groups":[{"id":"general","keys":["language","mode","country"],"label_key":"prefs-group-general"},{"id":"units","keys":["units.length","units.area"],"label_key":"prefs-group-units"},{"id":"appearance","keys":["theme"],"label_key":"prefs-group-appearance"},{"id":"autosave","keys":["autosave.enabled","autosave.interval_s","autosave.keep_archives"],"label_key":"prefs-group-autosave"},{"id":"drawing","keys":["snap.enabled","snap.tolerance_px","snap.angle_step_deg","grid.visible","grid.step_mm"],"label_key":"prefs-group-drawing"},{"id":"files","keys":["files.default_dir","files.recent_max"],"label_key":"prefs-group-files"},{"id":"updates","keys":["updates.check"],"label_key":"prefs-group-updates"}],"schema":{"additionalProperties":false,"properties":{"autosave.enabled":{"default":true,"type":"boolean","x-plancraft-label":"prefs-autosave-enabled"},"autosave.interval_s":{"default":120,"maximum":3600,"minimum":30,"type":"integer","x-plancraft-label":"prefs-autosave-interval-s"},"autosave.keep_archives":{"default":10,"maximum":1000,"minimum":0,"type":"integer","x-plancraft-label":"prefs-autosave-keep-archives"},"country":{"default":"FR","pattern":"^[A-Z]{2}$","type":"string","x-plancraft-label":"prefs-country"},"files.default_dir":{"default":"","type":"string","x-plancraft-label":"prefs-files-default-dir"},"files.recent_max":{"default":10,"maximum":50,"minimum":0,"type":"integer","x-plancraft-label":"prefs-files-recent-max"},"grid.step_mm":{"default":100,"maximum":10000,"minimum":10,"type":"integer","x-plancraft-label":"prefs-grid-step-mm"},"grid.visible":{"default":true,"type":"boolean","x-plancraft-label":"prefs-grid-visible"},"language":{"default":"fr","enum":["en","fr"],"type":"string","x-plancraft-label":"prefs-language"},"mode":{"default":"advanced","enum":["simple","advanced"],"type":"string","x-plancraft-label":"prefs-mode"},"snap.angle_step_deg":{"default":15,"maximum":90,"minimum":1,"type":"integer","x-plancraft-label":"prefs-snap-angle-step-deg"},"snap.enabled":{"default":true,"type":"boolean","x-plancraft-label":"prefs-snap-enabled"},"snap.tolerance_px":{"default":8,"maximum":30,"minimum":2,"type":"integer","x-plancraft-label":"prefs-snap-tolerance-px"},"theme":{"default":"system","enum":["light","dark","system"],"type":"string","x-plancraft-label":"prefs-theme"},"units.area":{"default":"m2","enum":["m2","ft2"],"type":"string","x-plancraft-label":"prefs-units-area"},"units.length":{"default":"mm","enum":["mm","cm","m","in","ft-in"],"type":"string","x-plancraft-label":"prefs-units-length"},"updates.check":{"default":true,"type":"boolean","x-plancraft-label":"prefs-updates-check"}},"type":"object"}}"#,
    }];
}

impl Query<Workspace> for PrefsSchema {
    fn run(&self, _: SchemaInput, _: &Workspace) -> Result<SchemaOutput, CommandError> {
        Ok(SchemaOutput {
            schema: schema(),
            groups: GROUPS
                .iter()
                .map(|g| GroupOut {
                    id: g.id.to_owned(),
                    label_key: format!("prefs-group-{}", g.id),
                    keys: g.keys.iter().map(|k| (*k).to_owned()).collect(),
                })
                .collect(),
        })
    }
}

// --- prefs.get -------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetInput {
    /// Clés voulues ; absentes : toutes.
    #[serde(default)]
    pub keys: Option<Vec<Key>>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ValuesOutput {
    /// Valeur de chaque préférence demandée.
    pub values: Map<String, Value>,
    /// Préférences qui ont leur valeur par défaut.
    pub defaults: Vec<String>,
}

/// `prefs.get` (REQ-02).
pub struct PrefsGet;
impl CommandInfo for PrefsGet {
    type Input = GetInput;
    type Output = ValuesOutput;
    const NAME: &'static str = "prefs.get";
    const SUMMARY_KEY: &'static str = "prefs-get-summary";
    const ERRORS: &'static [&'static str] = &["invalid_input"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"keys": ["units.length"]}"#,
        output: r#"{"values": {"units.length": "mm"}, "defaults": ["units.length"]}"#,
    }];
}

fn select(ws: &Workspace, keys: Option<&[Key]>) -> ValuesOutput {
    let (mut values, mut defaults) = all_values(ws);
    if let Some(keys) = keys {
        values.retain(|k, _| keys.iter().any(|x| &x.0 == k));
        defaults.retain(|k| keys.iter().any(|x| &x.0 == k));
    }
    ValuesOutput { values, defaults }
}

impl Query<Workspace> for PrefsGet {
    fn run(&self, input: GetInput, ws: &Workspace) -> Result<ValuesOutput, CommandError> {
        Ok(select(ws, input.keys.as_deref()))
    }
}

// --- prefs.set -------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetInput {
    /// Valeurs à enregistrer, par clé.
    pub values: Values,
}

/// `prefs.set` (REQ-03, REQ-05) : préférence de l'utilisateur, hors historique et hors projet.
/// Une valeur hors schéma est refusée par la validation d'entrée (`invalid_input`) : rien n'est
/// enregistré.
pub struct PrefsSet;
impl CommandInfo for PrefsSet {
    type Input = SetInput;
    type Output = ValuesOutput;
    const NAME: &'static str = "prefs.set";
    const SUMMARY_KEY: &'static str = "prefs-set-summary";
    const ERRORS: &'static [&'static str] = &["invalid_input", "storage_failed"];
}

impl Session<Workspace> for PrefsSet {
    fn run(&self, input: SetInput, ws: &mut Workspace) -> Result<ValuesOutput, CommandError> {
        let values = input.values.0;
        store(ws, &values)?;
        sync_session(ws, &values);
        let keys: Vec<Key> = values.keys().map(|k| Key(k.clone())).collect();
        Ok(select(ws, Some(&keys)))
    }
}

// --- prefs.reset -----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ResetInput {
    /// Clés à remettre à leur valeur par défaut ; absentes ou vides : toutes.
    #[serde(default)]
    pub keys: Option<Vec<Key>>,
}

/// `prefs.reset` (REQ-06).
pub struct PrefsReset;
impl CommandInfo for PrefsReset {
    type Input = ResetInput;
    type Output = ValuesOutput;
    const NAME: &'static str = "prefs.reset";
    const SUMMARY_KEY: &'static str = "prefs-reset-summary";
    const ERRORS: &'static [&'static str] = &["invalid_input", "storage_failed"];
}

impl Session<Workspace> for PrefsReset {
    fn run(&self, input: ResetInput, ws: &mut Workspace) -> Result<ValuesOutput, CommandError> {
        let keys: Vec<Key> = match input.keys {
            Some(k) if !k.is_empty() => k,
            _ => defs().keys().map(|k| Key((*k).to_owned())).collect(),
        };
        let mut all = stored(ws);
        let mut changed = Map::new();
        for k in &keys {
            all.remove(&k.0);
            changed.insert(k.0.clone(), Value::Null);
        }
        write(ws, &all)?;
        sync_session(ws, &changed);
        Ok(select(ws, Some(&keys)))
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(PrefsSchema)?;
    reg.register_query(PrefsGet)?;
    reg.register_session(PrefsSet)?;
    reg.register_session(PrefsReset)
}
