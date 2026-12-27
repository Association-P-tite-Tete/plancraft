//! Désordres constatés en visite (S21.3) : repères numérotés posés sur le plan, avec type,
//! gravité, commentaire, photos et direction de prise de vue.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{ElecAnchor, ProjectId};

/// Type de désordre.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum DefectKind {
    /// Fissure.
    Crack,
    /// Humidité, infiltration, condensation.
    Damp,
    /// Défaut d'aplomb, de niveau ou de planéité.
    Alignment,
    /// Moisissures, champignons.
    Mould,
    /// Insectes xylophages, pourriture du bois.
    Wood,
    /// Équipement défectueux (électricité, plomberie, chauffage).
    Equipment,
    /// Autre.
    Other,
}

impl DefectKind {
    pub const ALL: [DefectKind; 7] = [
        Self::Crack,
        Self::Damp,
        Self::Alignment,
        Self::Mould,
        Self::Wood,
        Self::Equipment,
        Self::Other,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Crack => "crack",
            Self::Damp => "damp",
            Self::Alignment => "alignment",
            Self::Mould => "mould",
            Self::Wood => "wood",
            Self::Equipment => "equipment",
            Self::Other => "other",
        }
    }
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

/// Désordre repéré sur un niveau.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Defect {
    /// Identifiant stable (UUID v7).
    pub id: ProjectId,
    /// Numéro du repère, à partir de 1 : le plus grand du projet plus un.
    #[schemars(range(min = 1))]
    pub number: u32,
    pub level_id: ProjectId,
    /// Position en plan, en mm.
    pub position: [f64; 2],
    /// Mur auquel le désordre est rattaché (S24.19) : il le suit quand le mur bouge. Absent :
    /// désordre libre, qui garde sa position.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall: Option<ElecAnchor>,
    /// Distance entre la face du mur `wall` et le désordre, en mm : positive devant la face,
    /// négative dans l'épaisseur du mur.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub wall_gap: f64,
    pub kind: DefectKind,
    /// Gravité : 1 (mineure), 2 (moyenne), 3 (grave).
    #[schemars(range(min = 1, max = 3))]
    pub severity: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
    /// Photos : ressources du projet (empreintes SHA-256), dans l'ordre.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub photos: Vec<String>,
    /// Direction de prise de vue en plan, en degrés dans `[0, 360)`, sens trigonométrique depuis
    /// l'axe +X du plan.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0, max = 360.0))]
    pub view_dir_deg: Option<f64>,
}
