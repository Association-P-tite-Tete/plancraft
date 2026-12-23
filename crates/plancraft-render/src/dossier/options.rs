//! Réglages de la brochure de visite (S11.10), communs au bureau et au navigateur : seuls leurs
//! types sont compilés partout, pour que le schéma des commandes soit le même.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Version de la brochure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Length {
    /// Quatre pages.
    Short,
    #[default]
    Full,
}

/// Classe d'énergie visée par le vendeur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum EnergyClass {
    A,
    B,
    C,
    D,
    E,
    F,
    G,
}

/// Contact imprimé en dernière page.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Contact {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phone: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
}

/// État des équipements, que le projet ne range pas par phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Equipment {
    /// Déjà en place.
    Kept,
    /// Prévus dans le projet.
    New,
}

/// Image choisie pour une page : vue 3D du projet, ou fichier image de l'hôte.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum ImageChoice {
    View {
        /// Vue 3D ouverte ou enregistrée.
        view_id: String,
    },
    File {
        /// Fichier PNG, JPEG ou WebP.
        path: String,
    },
}

/// Qualité du calcul (REQ-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Quality {
    /// Essai rapide.
    Draft,
    #[default]
    Standard,
    /// Impression en grand format.
    High,
}
