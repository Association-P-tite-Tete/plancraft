//! Instantanés de métré et d'estimation (S17.8).
//!
//! Un instantané fige, à une date et sous un nom (« Devis signé »), les lignes d'estimation du
//! projet : quantités, prix, marges et totaux tels qu'ils étaient. Il ne dépend plus ensuite ni du
//! modèle ni des bordereaux (REQ-02). Les montants sont des centimes entiers.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{ProjectId, Timestamp};

/// Réglage d'estimation gardé avec l'instantané : marge d'une ligne ou d'un lot de travaux, prix
/// imposé à une ligne. Le même que celui de `estimate.build`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SnapshotOverride {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trade: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub margin_pct: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}

/// Ligne d'estimation figée.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SnapshotLine {
    /// Clé de comparaison : catégorie, code du prix (ou sorte et matériau), pièce, lot et phase.
    pub key: String,
    /// Ligne de métré d'origine.
    pub line_id: String,
    pub category: String,
    /// Clé de traduction du libellé de la catégorie.
    pub description_key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price_label: Option<String>,
    pub quantity: f64,
    pub unit: String,
    pub unit_price_cents: i64,
    pub margin_pct: f64,
    pub total_ht_cents: i64,
    pub vat_rate: f64,
    pub trade: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lot_id: Option<ProjectId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room_id: Option<ProjectId>,
}

/// TVA d'un taux, figée.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SnapshotVat {
    pub vat_rate: f64,
    pub base_ht_cents: i64,
    pub vat_cents: i64,
}

/// Totaux figés.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SnapshotTotals {
    pub ht_cents: i64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub vat_by_rate: Vec<SnapshotVat>,
    pub ttc_cents: i64,
}

/// Instantané de métré et d'estimation (REQ-01).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TakeoffSnapshot {
    pub id: ProjectId,
    /// Nom, unique dans le projet.
    pub name: String,
    pub created_at: Timestamp,
    /// Marge globale de l'estimation figée, en pour cent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub margin_pct: Option<f64>,
    /// Réglages par ligne ou lot de travaux de l'estimation figée.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overrides: Vec<SnapshotOverride>,
    pub lines: Vec<SnapshotLine>,
    pub totals: SnapshotTotals,
}
