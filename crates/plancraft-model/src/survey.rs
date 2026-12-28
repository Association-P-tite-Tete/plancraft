//! Relevé de chantier en cours (S14.19) : une pièce mesurée mur après mur, gardée dans le projet
//! pour survivre à une fermeture de l'application. Le plan ne change qu'à la fin du relevé.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ProjectId;

/// Sens dans lequel on fait le tour de la pièce, vu de dessus.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum SurveyDirection {
    /// Sens des aiguilles d'une montre.
    #[default]
    Cw,
    /// Sens inverse.
    Ccw,
}

/// Nature d'une ouverture relevée.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum SurveyOpeningKind {
    Door,
    Window,
}

/// Ouverture relevée sur un mur.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SurveyOpening {
    pub kind: SurveyOpeningKind,
    /// Distance en mm entre l'angle de départ du mur et l'ouverture, dans le sens du parcours.
    pub offset_mm: f64,
    /// Largeur en mm.
    pub width_mm: f64,
}

/// Mur mesuré, d'angle à angle, sur sa face intérieure.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SurveyWall {
    pub length_mm: f64,
    /// Angle intérieur de la pièce, en degrés, entre le mur précédent et celui-ci.
    pub angle_deg: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub openings: Vec<SurveyOpening>,
    /// Photos prises devant le mur (ressources du projet).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub photos: Vec<String>,
}

/// Relevé en cours.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Survey {
    pub id: ProjectId,
    /// Niveau qui recevra la pièce.
    pub level_id: ProjectId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room_name: Option<String>,
    pub direction: SurveyDirection,
    /// Épaisseur des murs à créer, en mm.
    pub wall_thickness_mm: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub walls: Vec<SurveyWall>,
}
