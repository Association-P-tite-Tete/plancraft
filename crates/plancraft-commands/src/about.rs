//! À propos de PlanCraft : `app.about`. Le numéro de version à joindre à un signalement, l'éditeur,
//! la licence et le site, les mêmes dans l'application, dans la page web et en ligne de commande.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Example, Query, Registry};

/// Nom du logiciel.
const NAME: &str = "PlanCraft";
/// Association qui édite le logiciel.
const PUBLISHER: &str = "P'tite Tête";

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AboutInput {}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct AboutOutput {
    /// Nom du logiciel.
    pub name: String,
    /// Numéro de version.
    pub version: String,
    /// Système et processeur ; absent dans un navigateur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<String>,
    /// Ligne à copier dans un signalement : nom, version et système.
    pub summary: String,
    /// Association qui édite le logiciel.
    pub publisher: String,
    /// Licence, au format SPDX.
    pub license: String,
    /// Adresse du site.
    pub site: String,
}

/// `app.about` : version, éditeur, licence et site.
pub struct About;
impl CommandInfo for About {
    type Input = AboutInput;
    type Output = AboutOutput;
    const NAME: &'static str = "app.about";
    const SUMMARY_KEY: &'static str = "app-about-summary";
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{}"#,
        output: concat!(
            r#"{"name": "PlanCraft", "version": ""#,
            env!("CARGO_PKG_VERSION"),
            r#"", "summary": "PlanCraft "#,
            env!("CARGO_PKG_VERSION"),
            r#"", "publisher": "P'tite Tête", "license": "MIT OR Apache-2.0", "site": "https://plancraft.ptitetete.org"}"#
        ),
    }];
}

impl Query<Workspace> for About {
    fn run(&self, _: AboutInput, ws: &Workspace) -> Result<AboutOutput, CommandError> {
        let version = env!("CARGO_PKG_VERSION");
        let system = ws.system();
        let summary = match &system {
            Some(s) => format!("{NAME} {version} ({s})"),
            None => format!("{NAME} {version}"),
        };
        Ok(AboutOutput {
            name: NAME.into(),
            version: version.into(),
            system,
            summary,
            publisher: PUBLISHER.into(),
            license: env!("CARGO_PKG_LICENSE").into(),
            site: crate::help::ONLINE.into(),
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(About)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::SystemEnv;
    use std::sync::Arc;

    #[test]
    fn version_a_copier_avec_le_systeme() {
        let about = |ws: &Workspace| About.run(AboutInput {}, ws).unwrap();
        let out = about(&Workspace::new(Arc::new(SystemEnv::new())));
        let system = format!("{} {}", std::env::consts::OS, std::env::consts::ARCH);
        assert_eq!(out.summary, format!("PlanCraft {} ({system})", out.version));
        assert_eq!(out.system, Some(system));
    }
}
