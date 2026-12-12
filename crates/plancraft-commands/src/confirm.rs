//! Validation par l'utilisateur (S02.7) : une commande déclare ses points de validation et
//! demande une réponse par [`Workspace::ask`].
//!
//! Le mécanisme est le même pour toutes les entrées (INV-2) :
//! - sans réponse fournie et en mode [`ConfirmMode::Ask`], `ask` rend l'erreur
//!   `input_required` qui porte la question, les choix, le choix par défaut et l'aperçu ; la
//!   commande s'arrête et le registre remet l'espace de travail tel qu'avant l'appel ;
//! - l'appelant (serveur MCP, CLI, interface) pose la question, puis relance **la même commande
//!   depuis le début** avec la réponse ([`Confirmation::answers`]) : rien n'est gardé en mémoire
//!   entre les deux appels, ce qui permet au serveur MCP de rester sans état ;
//! - en mode [`ConfirmMode::Auto`] (défaut, et `confirm: "auto"` côté MCP), `ask` rend le choix par
//!   défaut sans rien demander. L'historique (annuler, rétablir, rejouer) travaille toujours en
//!   mode automatique.

use std::collections::BTreeMap;
use std::sync::Arc;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use plancraft_model::ProjectId;

use crate::{CommandError, Workspace};

/// Code de l'erreur rendue quand une réponse est attendue.
pub const INPUT_REQUIRED: &str = "input_required";
/// Code de l'erreur rendue quand l'utilisateur refuse la proposition (REQ-06).
pub const DECLINED: &str = "confirmation_declined";

/// Choix proposé à un point de validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConfirmChoice {
    /// Identifiant stable du choix (`delete`, `keep`).
    pub id: &'static str,
    /// Clé de traduction du libellé.
    pub label_key: &'static str,
}

/// Point de validation déclaré par une commande (REQ-08).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConfirmPoint {
    /// Identifiant stable du point, unique dans la commande.
    pub id: &'static str,
    /// Clé de traduction de la question.
    pub question_key: &'static str,
    pub choices: &'static [ConfirmChoice],
    /// Choix appliqué en mode automatique (REQ-09).
    pub default: &'static str,
    /// La demande porte une image de la vue avec la proposition (REQ-02).
    pub preview: bool,
}

/// Point de validation décrit par `command.describe`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct DescribedConfirm {
    pub id: String,
    pub question_key: String,
    pub choices: Vec<DescribedChoice>,
    pub default: String,
    pub preview: bool,
}

/// Choix décrit par `command.describe`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct DescribedChoice {
    pub id: String,
    pub label_key: String,
}

impl From<&ConfirmPoint> for DescribedConfirm {
    fn from(p: &ConfirmPoint) -> Self {
        Self {
            id: p.id.to_owned(),
            question_key: p.question_key.to_owned(),
            choices: p
                .choices
                .iter()
                .map(|c| DescribedChoice {
                    id: c.id.to_owned(),
                    label_key: c.label_key.to_owned(),
                })
                .collect(),
            default: p.default.to_owned(),
            preview: p.preview,
        }
    }
}

/// Mode de validation de l'espace de travail.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ConfirmMode {
    /// Choix par défaut appliqué sans demander (appels directs du registre, historique).
    #[default]
    Auto,
    /// Demande rendue par l'erreur `input_required` quand aucune réponse n'est fournie.
    Ask,
}

/// Réglage de validation de la prochaine commande : mode et réponses déjà données, par point.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Confirmation {
    pub mode: ConfirmMode,
    pub answers: BTreeMap<String, String>,
}

/// Rendu de l'aperçu : image PNG en base64 de la vue plan d'un document (niveau donné ou actif),
/// tel que l'espace de travail le montre. Branché par l'appelant qui sait rendre (S02.4) ; sans
/// rendu, la demande part sans image.
pub type Previewer =
    Arc<dyn Fn(&Workspace, &str, Option<ProjectId>) -> Option<String> + Send + Sync>;

/// Partie du projet à montrer dans l'aperçu.
#[derive(Debug, Clone, PartialEq)]
pub struct Preview {
    pub doc: String,
    pub level_id: Option<ProjectId>,
}

/// Demande de validation, lue dans les paramètres d'une erreur `input_required`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Request {
    /// Point de validation.
    pub point: String,
    pub question_key: String,
    /// Paramètres de la question (traduction).
    #[serde(default)]
    pub question_params: Map<String, Value>,
    pub choices: Vec<DescribedChoice>,
    pub default: String,
    /// Image PNG en base64 de la vue avec la proposition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview_png: Option<String>,
}

impl Request {
    /// Demande portée par une erreur `input_required`, sinon `None`.
    pub fn from_error(e: &CommandError) -> Option<Self> {
        if e.code != INPUT_REQUIRED {
            return None;
        }
        serde_json::from_value(Value::Object(e.params.clone())).ok()
    }
}

impl Workspace {
    /// Demande une réponse au point `point` (REQ-01). Rend la réponse fournie, le choix par
    /// défaut en mode automatique, sinon l'erreur `input_required` avec la demande. Une réponse
    /// qui n'est pas un des choix rend `invalid_input`.
    pub fn ask(
        &self,
        point: &ConfirmPoint,
        question_params: Map<String, Value>,
        preview: Option<Preview>,
    ) -> Result<&'static str, CommandError> {
        if let Some(answer) = self.confirmation().answers.get(point.id) {
            return point
                .choices
                .iter()
                .find(|c| c.id == answer)
                .map(|c| c.id)
                .ok_or_else(|| {
                    CommandError::new(crate::codes::INVALID_INPUT)
                        .param("field", format!("answers/{}", point.id))
                        .param("detail", format!("choix inconnu : {answer}"))
                });
        }
        if self.confirmation().mode == ConfirmMode::Auto {
            return Ok(point.default);
        }
        let preview_png = match (point.preview, preview, self.previewer()) {
            (true, Some(p), Some(render)) => render(self, &p.doc, p.level_id),
            _ => None,
        };
        let request = Request {
            point: point.id.to_owned(),
            question_key: point.question_key.to_owned(),
            question_params,
            choices: DescribedConfirm::from(point).choices,
            default: point.default.to_owned(),
            preview_png,
        };
        let Value::Object(params) = serde_json::to_value(request).expect("demande sérialisable")
        else {
            unreachable!("une demande est un objet")
        };
        let mut e = CommandError::new(INPUT_REQUIRED);
        e.params = params;
        Err(e)
    }
}
