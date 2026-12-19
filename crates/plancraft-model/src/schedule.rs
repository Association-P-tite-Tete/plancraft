//! Nomenclatures (S17.3) : tableaux des pièces, portes, fenêtres, appareils électriques,
//! sanitaires ou meubles du projet, avec les colonnes choisies.
//!
//! Une nomenclature ne garde que ses réglages (catégorie, colonnes, tri, regroupement, niveaux,
//! modèle de numérotation) : ses lignes sont recalculées depuis le modèle à chaque lecture
//! (REQ-07). Les repères des objets (`P001`…) sont rangés dans `Project::marks` : ils gardent leurs
//! trous après une suppression, la renumérotation est une commande explicite.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ProjectId;

/// Catégorie d'objets d'une nomenclature (REQ-02).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum ScheduleCategory {
    Rooms,
    Doors,
    Windows,
    Electrical,
    Plumbing,
    Furniture,
    /// Électroménager (S17.9).
    Appliances,
    /// Équipements de chauffage et de ventilation (S17.9).
    Hvac,
}

impl ScheduleCategory {
    pub const ALL: [ScheduleCategory; 8] = [
        Self::Rooms,
        Self::Doors,
        Self::Windows,
        Self::Electrical,
        Self::Plumbing,
        Self::Furniture,
        Self::Appliances,
        Self::Hvac,
    ];

    /// Nom en `snake_case`, tel qu'écrit dans le fichier.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Rooms => "rooms",
            Self::Doors => "doors",
            Self::Windows => "windows",
            Self::Electrical => "electrical",
            Self::Plumbing => "plumbing",
            Self::Furniture => "furniture",
            Self::Appliances => "appliances",
            Self::Hvac => "hvac",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.as_str() == s)
    }
}

/// Colonne d'une nomenclature : propriété de la catégorie et libellé saisi.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ScheduleColumn {
    /// Propriété (ex. `width`).
    #[schemars(length(min = 1))]
    pub prop: String,
    /// Libellé affiché ; absent : celui de la propriété, dans la langue du projet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// Clé de tri d'une nomenclature.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ScheduleSort {
    /// Propriété triée.
    #[schemars(length(min = 1))]
    pub prop: String,
    /// Ordre décroissant.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub descending: bool,
}

/// Numérotation des objets (REQ-06) : modèle avec `{level}` (numéro du niveau, 0 pour le
/// rez-de-chaussée) et `{n}` ou `{n:02}` (compteur, sur 2 chiffres), ex. `P{level}{n:02}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ScheduleNumbering {
    #[schemars(length(min = 1))]
    pub pattern: String,
}

/// Nomenclature (S17.3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Schedule {
    /// Identifiant stable (UUID v7).
    pub id: ProjectId,
    /// Nom affiché (titre du tableau).
    #[schemars(length(min = 1))]
    pub name: String,
    pub category: ScheduleCategory,
    /// Colonnes, dans l'ordre ; vides : colonnes par défaut de la catégorie.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub columns: Vec<ScheduleColumn>,
    /// Tri, clé par clé ; vide : par repère, puis niveau.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sort: Vec<ScheduleSort>,
    /// Objets identiques (mêmes valeurs affichées hors repère) fusionnés, avec leur quantité.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub group: bool,
    /// Niveaux retenus ; absents : tous.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_ids: Option<Vec<ProjectId>>,
    /// Numérotation des objets ; absente : pas de repère.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub numbering: Option<ScheduleNumbering>,
}

/// Nomenclature posée sur une feuille (S17.3/REQ-08), redessinée depuis le modèle à chaque
/// lecture.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SheetTable {
    /// Identifiant stable (UUID v7).
    pub id: ProjectId,
    pub schedule_id: ProjectId,
    /// Coin haut gauche du tableau sur la feuille, en mm.
    pub position_mm: [f64; 2],
    /// Hauteur des textes, en mm papier.
    #[schemars(range(min = 0.5, max = 20.0))]
    pub text_mm: f64,
}
