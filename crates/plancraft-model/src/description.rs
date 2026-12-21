//! Descriptif des travaux (S11.5) : texte structuré par niveau et par pièce, généré depuis le
//! modèle par gabarits de phrases et corrigé par l'utilisateur.
//!
//! Chaque paragraphe garde le texte généré et l'empreinte de sa source ; un paragraphe corrigé
//! est conservé à la régénération et signalé (`stale`) si sa source a changé depuis.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ProjectId;

/// Rubrique d'un paragraphe.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum DescriptionRubric {
    Floor,
    Walls,
    Ceiling,
    Equipment,
    Works,
    /// Pièce sans finition ni travaux (REQ-07).
    Empty,
}

impl DescriptionRubric {
    pub const ALL: [DescriptionRubric; 6] = [
        Self::Floor,
        Self::Walls,
        Self::Ceiling,
        Self::Equipment,
        Self::Works,
        Self::Empty,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Floor => "floor",
            Self::Walls => "walls",
            Self::Ceiling => "ceiling",
            Self::Equipment => "equipment",
            Self::Works => "works",
            Self::Empty => "empty",
        }
    }
}

/// Phase décrite.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DescriptionPhase {
    /// État avant travaux : objets existants, sans rubrique travaux.
    Existing,
    /// État projeté, avec les travaux (démolitions, ouvrages neufs).
    #[default]
    Projected,
}

/// Paragraphe du descriptif.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DescriptionParagraph {
    /// Identifiant stable : `<pièce>/<rubrique>`.
    #[schemars(length(min = 1))]
    pub paragraph_id: String,
    pub level_id: ProjectId,
    pub room_id: ProjectId,
    pub rubric: DescriptionRubric,
    /// Texte affiché (corrigé ou généré).
    pub text: String,
    /// Dernier texte généré.
    pub generated: String,
    /// Empreinte de la source au dernier passage (hexadécimal).
    #[schemars(regex(pattern = r"^[0-9a-f]{16}$"))]
    pub source: String,
    /// Corrigé par l'utilisateur (REQ-04).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub edited: bool,
    /// Corrigé, mais sa source a changé depuis (REQ-05) : à relire.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stale: bool,
}

/// Descriptif du projet (S11.5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Description {
    /// Langue des phrases générées (`fr`, `en`).
    #[schemars(length(min = 2))]
    pub language: String,
    pub phase: DescriptionPhase,
    /// Paragraphes dans l'ordre des niveaux, des pièces, puis des rubriques.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub paragraphs: Vec<DescriptionParagraph>,
}
