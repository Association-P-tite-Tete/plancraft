//! Bordereau de prix unitaires (S17.4).
//!
//! Le projet garde une copie datée des prix qu'il utilise (`Project::prices`, REQ-03) : un prix
//! changé ensuite dans la bibliothèque de l'utilisateur ne change pas un projet déjà chiffré. Les
//! montants sont des centimes entiers ; aucun calcul monétaire en flottant (REQ-10).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Unité d'un prix, celle des lignes de métré auxquelles il s'applique.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum PriceUnit {
    /// Mètre carré.
    M2,
    /// Mètre linéaire.
    Ml,
    /// Mètre cube.
    M3,
    /// Unité.
    U,
}

impl PriceUnit {
    pub const ALL: [PriceUnit; 4] = [Self::M2, Self::Ml, Self::M3, Self::U];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::M2 => "m2",
            Self::Ml => "ml",
            Self::M3 => "m3",
            Self::U => "u",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|u| u.as_str() == s)
    }
}

/// Prix unitaire d'un bordereau (REQ-01).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Price {
    /// Code du prix, unique dans son bordereau.
    pub code: String,
    pub label: String,
    pub unit: PriceUnit,
    /// Prix unitaire hors taxes, en centimes.
    #[schemars(range(min = 0))]
    pub unit_price_cents: i64,
    /// Taux de TVA en pour cent (`20`, `10`, `5.5`), au centième au plus.
    #[schemars(range(min = 0.0, max = 100.0))]
    pub vat_rate: f64,
    /// Catégorie de métré à laquelle le prix s'applique (`partition`, `door`…).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    /// Restreint le prix aux lignes de ce matériau (couche, finition).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material_id: Option<String>,
    /// Restreint le prix aux lignes de cette sorte (type d'ouverture, d'appareil…).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// Date de la copie dans le projet (`AAAA-MM-JJ`) ; absente dans la bibliothèque.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copied_on: Option<String>,
}
