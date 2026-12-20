//! Langue de l'interface (S22.2) : `app.language.set`, `app.language.get`.
//!
//! La langue est une préférence de l'utilisateur, gardée dans le stockage de l'application et
//! jamais dans le projet (REQ-03). Sans choix, l'hôte fournit les langues du système
//! ([`Workspace::system_languages`]) : la plus proche des langues livrées est prise, sinon le
//! français (REQ-01). Les hôtes (bureau, navigateur, serveur MCP) relisent [`current`] à chaque
//! affichage : un changement s'applique sans redémarrer (REQ-02).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Example, Query, Registry, Session};

/// Clé du stockage de l'application où la langue choisie est gardée.
pub const PREFERENCE_KEY: &str = "preferences/language.json";

/// Préférence gardée.
#[derive(Debug, Serialize, Deserialize)]
struct Preference {
    lang: String,
}

/// Langue choisie et gardée, si elle est (encore) livrée.
fn preference(ws: &Workspace) -> Option<String> {
    let bytes = ws.env().data_read(PREFERENCE_KEY).ok()?;
    let p: Preference = serde_json::from_slice(&bytes).ok()?;
    plancraft_i18n::languages()
        .any(|l| l == p.lang)
        .then_some(p.lang)
}

/// Langue de l'interface : celle de la session, sinon la préférence gardée, sinon la langue
/// livrée la plus proche des langues du système, sinon le français.
pub fn current(ws: &Workspace) -> String {
    if let Some(l) = &ws.ui_language {
        return l.clone();
    }
    if let Some(l) = preference(ws) {
        return l;
    }
    let system: Vec<&str> = ws.system_languages.iter().map(String::as_str).collect();
    plancraft_i18n::negotiate(&system).to_owned()
}

/// Langues livrées, triées.
pub fn available() -> Vec<String> {
    let mut v: Vec<String> = plancraft_i18n::languages().map(str::to_owned).collect();
    v.sort();
    v
}

// --- app.language.set ------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetInput {
    /// Code de langue livrée (`fr`, `en`).
    pub lang: String,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct SetOutput {
    /// Langue désormais active.
    pub lang: String,
}

/// `app.language.set` (REQ-02, REQ-03, REQ-05) : préférence de l'utilisateur, hors historique
/// et hors projet. Pour revenir en arrière, rappeler la commande avec la langue précédente.
pub struct LanguageSet;
impl CommandInfo for LanguageSet {
    type Input = SetInput;
    type Output = SetOutput;
    const NAME: &'static str = "app.language.set";
    const SUMMARY_KEY: &'static str = "app-language-set-summary";
    const ERRORS: &'static [&'static str] = &["unknown_language"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"lang": "en"}"#,
        output: r#"{"lang": "en"}"#,
    }];
}

impl Session<Workspace> for LanguageSet {
    fn run(&self, input: SetInput, ws: &mut Workspace) -> Result<SetOutput, CommandError> {
        let lang = input.lang.trim().to_ascii_lowercase();
        if !plancraft_i18n::languages().any(|l| l == lang) {
            return Err(CommandError::new("unknown_language")
                .param("language", input.lang.clone())
                .param("allowed", available().join(", "))
                .at("/lang"));
        }
        let bytes = serde_json::to_vec(&Preference { lang: lang.clone() })
            .expect("préférence sérialisable");
        // Hôte sans stockage (navigateur sans persistance, tests) : la langue reste celle de la
        // session.
        let _ = ws.env().data_write(PREFERENCE_KEY, &bytes);
        ws.ui_language = Some(lang.clone());
        Ok(SetOutput { lang })
    }
}

// --- app.language.get ------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetInput {}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct GetOutput {
    /// Langue active de l'interface.
    pub lang: String,
    /// Langues livrées.
    pub available: Vec<String>,
}

/// `app.language.get` (REQ-06) : langue active et langues livrées.
pub struct LanguageGet;
impl CommandInfo for LanguageGet {
    type Input = GetInput;
    type Output = GetOutput;
    const NAME: &'static str = "app.language.get";
    const SUMMARY_KEY: &'static str = "app-language-get-summary";
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{}"#,
        output: r#"{"lang": "fr", "available": ["en", "fr"]}"#,
    }];
}

impl Query<Workspace> for LanguageGet {
    fn run(&self, _: GetInput, ws: &Workspace) -> Result<GetOutput, CommandError> {
        Ok(GetOutput {
            lang: current(ws),
            available: available(),
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_session(LanguageSet)?;
    reg.register_query(LanguageGet)
}
