//! Catalogue de messages d'une langue (S22.1/REQ-08) : `i18n.catalog`.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Query, Registry};

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CatalogInput {
    /// Langue du catalogue (`fr`, `en`).
    pub lang: String,
}

/// Sortie de `i18n.catalog`.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct CatalogOutput {
    pub lang: String,
    /// Clé → texte, variables laissées sous la forme `{$nom}`.
    pub messages: BTreeMap<String, String>,
    /// Part des clés de la langue source (français) traduites, entre 0 et 1.
    pub completeness: f64,
}

pub struct I18nCatalog;
impl CommandInfo for I18nCatalog {
    type Input = CatalogInput;
    type Output = CatalogOutput;
    const NAME: &'static str = "i18n.catalog";
    const SUMMARY_KEY: &'static str = "i18n-catalog-summary";
    const ERRORS: &'static [&'static str] = &["unknown_language"];
}

impl Query<Workspace> for I18nCatalog {
    fn run(&self, input: CatalogInput, _: &Workspace) -> Result<CatalogOutput, CommandError> {
        let (Some(messages), Some(completeness)) = (
            crate::i18n::messages(&input.lang),
            crate::i18n::completeness(&input.lang),
        ) else {
            return Err(CommandError::new("unknown_language")
                .param("language", input.lang.clone())
                .param(
                    "allowed",
                    crate::i18n::languages().collect::<Vec<_>>().join(", "),
                )
                .at("/lang"));
        };
        Ok(CatalogOutput {
            lang: input.lang,
            messages,
            completeness,
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(I18nCatalog)
}
