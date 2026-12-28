//! Aide contextuelle (S25.4/REQ-02) : la touche F1 demande au registre la page du contexte
//! (`help.context` : outil actif, sinon panneau qui a le focus, sinon sommaire), puis ouvre le
//! panneau Aide sur cette page.

use serde::Serialize;
use serde_json::{json, Value};

use crate::{Desktop, UiError};

/// Panneau déclaré qui affiche l'aide (`data/ui/panels.json`).
pub const HELP_PANEL: &str = "help";

/// Page demandée au panneau Aide ; `seq` change à chaque F1 pour que le panneau la recharge
/// même si la page est la même.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct HelpRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub topic: Option<String>,
    pub seq: u64,
}

impl Desktop {
    /// F1 : page d'aide du contexte, `panel` étant le panneau qui a le focus s'il y en a un ;
    /// le panneau Aide est ouvert (ou mis en avant) sur cette page.
    pub fn help(&mut self, panel: Option<&str>) -> Result<HelpRequest, UiError> {
        let lang = self.lang.clone();
        let mut input = json!({ "language": lang });
        if let Some(p) = panel.filter(|p| !p.is_empty()) {
            input["panel"] = Value::String(p.to_owned());
        }
        let out = self.execute("help.context", input)?;
        self.help = HelpRequest {
            help_id: out["help_id"].as_str().map(str::to_owned),
            topic: out["topic"].as_str().map(str::to_owned),
            seq: self.help.seq + 1,
        };
        self.show_panel(HELP_PANEL)?;
        Ok(self.help.clone())
    }

    /// Dernière page demandée au panneau Aide.
    pub fn help_state(&self) -> &HelpRequest {
        &self.help
    }

    /// Ouvre le panneau `panel` dans son emplacement s'il est fermé, et l'active.
    pub(crate) fn show_panel(&mut self, panel: &str) -> Result<(), UiError> {
        let mut layout = self.execute("ui.layout.get", json!({}))?;
        let slot = layout["slots"]
            .as_object()
            .and_then(|slots| {
                slots.iter().find_map(|(s, ids)| {
                    ids.as_array()?
                        .iter()
                        .any(|id| id == panel)
                        .then(|| s.clone())
                })
            })
            .unwrap_or_else(|| "right".to_owned());
        let ids = &mut layout["slots"][&slot];
        if !ids.is_array() {
            *ids = json!([]);
        }
        if let Some(list) = ids.as_array_mut() {
            if !list.iter().any(|id| id == panel) {
                list.push(json!(panel));
            }
        }
        layout["active"][&slot] = json!(panel);
        self.execute("ui.layout.set", layout).map(|_| ())
    }
}
