//! Types du projet sérialisés dans `project.json`.
//!
//! Règles de sérialisation (S01.1/REQ-06) : champs dans l'ordre de déclaration, jamais de
//! `HashMap` (ordre instable) ; les tables sont des `BTreeMap`.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

/// Identifiant stable d'un projet ou d'un objet : UUID v7 (ordonné dans le temps).
pub type ProjectId = Uuid;

/// Données d'outils tiers, conservées telles quelles à l'écriture (S01.1/REQ-10).
pub type Extensions = BTreeMap<String, Value>;

/// Instant en UTC au format RFC 3339, ex. `2026-12-07T13:45:00Z`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(transparent)]
pub struct Timestamp(
    #[schemars(regex(pattern = r"^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d+)?Z$"))] pub String,
);

/// Projet PlanCraft : contenu de `project.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(title = "Projet PlanCraft (project.json)")]
pub struct Project {
    /// Version du schéma de ce fichier, entier croissant (voir docs/format/README.md).
    pub schema_version: u32,
    /// Identifiant stable du projet (UUID v7).
    pub id: ProjectId,
    /// Nom du projet.
    #[schemars(length(min = 1))]
    pub name: String,
    /// Pays du projet, code ISO 3166-1 alpha-2 (ex. `FR`) : choisit le référentiel de règles.
    #[schemars(regex(pattern = r"^[A-Z]{2}$"))]
    pub country: String,
    /// Langue des documents produits, étiquette BCP 47 (ex. `fr-FR`).
    #[schemars(regex(pattern = r"^[a-z]{2,3}(-[A-Za-z0-9]{1,8})*$"))]
    pub language: String,
    /// Unités d'affichage ; le fichier stocke toujours des millimètres.
    pub display_units: DisplayUnits,
    /// Date de création (UTC).
    pub created_at: Timestamp,
    /// Date de dernière modification (UTC).
    pub modified_at: Timestamp,
    /// Niveaux du projet.
    pub levels: Vec<Level>,
    /// Ressources du projet (images, documents), par identifiant = empreinte SHA-256 du contenu
    /// en hexadécimal minuscule. Les octets sont dans `assets/` de l'archive `.plancraft`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub assets: BTreeMap<String, Asset>,
    /// Données d'outils tiers, conservées sans être interprétées.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extensions: Extensions,
}

/// Ressource référencée par le projet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Asset {
    /// Type de média (ex. `image/png`).
    pub media_type: String,
    /// Taille en octets.
    pub size: u64,
    /// Nom d'origine du fichier, pour l'affichage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// Unités d'affichage d'un projet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DisplayUnits {
    /// Unité des longueurs affichées et saisies.
    pub length: LengthUnit,
    /// Unité des surfaces affichées.
    pub area: AreaUnit,
}

/// Unité de longueur affichée.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LengthUnit {
    Millimeter,
    Centimeter,
    Meter,
    /// Pieds et pouces (12 pouces = 304,8 mm).
    FootInch,
}

/// Unité de surface affichée.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AreaUnit {
    SquareMeter,
    SquareFoot,
}

/// Niveau du projet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Level {
    /// Identifiant stable du niveau (UUID v7).
    pub id: ProjectId,
    /// Nom affiché, unique dans le projet (ex. `RDC`).
    #[schemars(length(min = 1))]
    pub name: String,
    /// Altitude du plancher en millimètres (négative pour un niveau enterré).
    pub elevation: f64,
    /// Hauteur d'étage en millimètres.
    #[schemars(range(min = 0.0))]
    pub height: f64,
}

impl Project {
    /// Nouveau projet d'un seul niveau `RDC` (altitude 0, hauteur 2 700 mm), aux préférences
    /// par défaut du pays (S01.1/REQ-11). Identifiants et instant fournis par l'appelant.
    pub fn new(
        id: ProjectId,
        rdc_id: ProjectId,
        name: impl Into<String>,
        country: &str,
        language: Option<&str>,
        now: Timestamp,
    ) -> Self {
        let (default_language, display_units) = country_defaults(country);
        Self {
            schema_version: crate::SCHEMA_VERSION,
            id,
            name: name.into(),
            country: country.to_owned(),
            language: language.unwrap_or(default_language).to_owned(),
            display_units,
            created_at: now.clone(),
            modified_at: now,
            levels: vec![Level {
                id: rdc_id,
                name: "RDC".to_owned(),
                elevation: 0.0,
                height: 2700.0,
            }],
            assets: BTreeMap::new(),
            extensions: Extensions::new(),
        }
    }
}

/// Langue et unités d'affichage par défaut d'un pays (préférences, pas des règles).
pub fn country_defaults(country: &str) -> (&'static str, DisplayUnits) {
    const METRIC: DisplayUnits = DisplayUnits {
        length: LengthUnit::Centimeter,
        area: AreaUnit::SquareMeter,
    };
    match country {
        "FR" => ("fr-FR", METRIC),
        "BE" => ("fr-BE", METRIC),
        "CH" => ("fr-CH", METRIC),
        "LU" => ("fr-LU", METRIC),
        "CA" => ("fr-CA", METRIC),
        "US" => (
            "en-US",
            DisplayUnits {
                length: LengthUnit::FootInch,
                area: AreaUnit::SquareFoot,
            },
        ),
        "GB" => ("en-GB", METRIC),
        _ => ("en", METRIC),
    }
}
