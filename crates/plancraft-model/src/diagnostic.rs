//! Diagnostics immobiliers rattachés au projet (S21.1) : type, date de réalisation, usage (vente
//! ou location), résultat résumé, lot et rapport joint. La fin de validité n'est pas enregistrée :
//! elle se calcule à la lecture depuis le référentiel de règles (INV-7).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ProjectId;

/// Type de diagnostic (S21.1/REQ-02).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticKind {
    /// Amiante.
    Asbestos,
    /// Plomb (constat de risque d'exposition).
    Lead,
    /// Termites.
    Termites,
    /// Installation intérieure d'électricité.
    Electrical,
    /// Installation intérieure de gaz.
    Gas,
    /// Performance énergétique.
    Dpe,
    /// État des risques.
    Risks,
    /// Assainissement non collectif.
    Sanitation,
    /// Mesurage (surface privative ou habitable).
    Measurement,
}

impl DiagnosticKind {
    pub const ALL: [DiagnosticKind; 9] = [
        Self::Asbestos,
        Self::Lead,
        Self::Termites,
        Self::Electrical,
        Self::Gas,
        Self::Dpe,
        Self::Risks,
        Self::Sanitation,
        Self::Measurement,
    ];

    /// Nom du type, aussi nom de la règle du domaine `diagnostics` du référentiel.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Asbestos => "asbestos",
            Self::Lead => "lead",
            Self::Termites => "termites",
            Self::Electrical => "electrical",
            Self::Gas => "gas",
            Self::Dpe => "dpe",
            Self::Risks => "risks",
            Self::Sanitation => "sanitation",
            Self::Measurement => "measurement",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.as_str() == s)
    }
}

/// Usage pour lequel le diagnostic est produit : les durées diffèrent.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticUsage {
    /// Vente.
    #[default]
    Sale,
    /// Location.
    Rental,
}

impl DiagnosticUsage {
    pub fn is_sale(&self) -> bool {
        *self == Self::Sale
    }
}

/// Diagnostic rattaché au projet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Diagnostic {
    /// Identifiant stable (UUID v7).
    pub id: ProjectId,
    #[serde(rename = "type")]
    pub kind: DiagnosticKind,
    /// Date de réalisation `AAAA-MM-JJ`.
    #[schemars(regex(pattern = r"^\d{4}-\d{2}-\d{2}$"))]
    pub date: String,
    /// Usage ; absent : vente.
    #[serde(default, skip_serializing_if = "DiagnosticUsage::is_sale")]
    pub usage: DiagnosticUsage,
    /// Résultat résumé, en texte libre.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<String>,
    /// Aucune valeur au-dessus des seuils (plomb : réutilisable sans limite de durée).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub below_threshold: bool,
    /// Lot concerné (S05.5) ; absent : tout le bien.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lot_id: Option<ProjectId>,
    /// Rapport joint : ressource du projet (empreinte SHA-256).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
}
