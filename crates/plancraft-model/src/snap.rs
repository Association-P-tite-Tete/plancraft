//! Accrochages et repères de construction (S24.18) : réglages d'accrochage du projet
//! (`Project.snap`) et repères des niveaux (`Level.guides`).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ProjectId;

/// Pas de grille par défaut, en millimètres.
pub const DEFAULT_GRID_MM: f64 = 100.0;
/// Pas d'angle par défaut, en degrés.
pub const DEFAULT_ANGLE_DEG: f64 = 15.0;

fn yes() -> bool {
    true
}

/// Modes d'accrochage actifs (REQ-01) ; par défaut tous sauf la grille.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SnapModes {
    #[serde(default = "yes")]
    pub endpoint: bool,
    #[serde(default = "yes")]
    pub midpoint: bool,
    #[serde(default = "yes")]
    pub perpendicular: bool,
    #[serde(default = "yes")]
    pub intersection: bool,
    #[serde(default)]
    pub grid: bool,
    #[serde(default = "yes")]
    pub angle: bool,
    #[serde(default = "yes")]
    pub guide: bool,
    #[serde(default = "yes")]
    pub ghost: bool,
}

impl Default for SnapModes {
    fn default() -> Self {
        Self {
            endpoint: true,
            midpoint: true,
            perpendicular: true,
            intersection: true,
            grid: false,
            angle: true,
            guide: true,
            ghost: true,
        }
    }
}

fn grid_default() -> f64 {
    DEFAULT_GRID_MM
}
fn angle_default() -> f64 {
    DEFAULT_ANGLE_DEG
}

/// Réglages d'accrochage du projet (REQ-02, REQ-12).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SnapSettings {
    #[serde(default)]
    pub modes: SnapModes,
    /// Pas de la grille, en millimètres (au moins 1 mm).
    #[serde(default = "grid_default")]
    #[schemars(range(min = 1.0))]
    pub grid_mm: f64,
    /// Pas des angles contraints, en degrés (1 à 90).
    #[serde(default = "angle_default")]
    #[schemars(range(min = 1.0, max = 90.0))]
    pub angle_deg: f64,
    /// La vue dessine la grille.
    #[serde(default)]
    pub grid_visible: bool,
}

impl Default for SnapSettings {
    fn default() -> Self {
        Self {
            modes: SnapModes::default(),
            grid_mm: DEFAULT_GRID_MM,
            angle_deg: DEFAULT_ANGLE_DEG,
            grid_visible: false,
        }
    }
}

impl SnapSettings {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// Repère de construction (REQ-08) : droite infinie passant par `from`, de direction unitaire
/// `direction`. Jamais imprimé ni exporté (REQ-09).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Guide {
    pub id: ProjectId,
    /// Point de passage `[x, y]`, en millimètres dans le repère du niveau.
    pub from: [f64; 2],
    /// Direction unitaire `[dx, dy]`.
    pub direction: [f64; 2],
}
