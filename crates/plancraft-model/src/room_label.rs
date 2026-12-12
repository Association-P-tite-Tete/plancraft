//! Style des étiquettes de pièces (S05.3).
//!
//! Le texte d'une étiquette n'est pas enregistré : il est calculé à chaque lecture depuis la
//! pièce (nom, surfaces, hauteur), donc toujours à jour. Seuls le style de chaque vue plan et la
//! position d'une étiquette déplacée à la main (`Room::label_point`) sont enregistrés.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Champ affiché dans une étiquette de pièce, une ligne par champ, dans l'ordre du style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RoomLabelField {
    /// Nom de la pièce.
    Name,
    /// Surface au sol (S05.2).
    FloorArea,
    /// Surface habitable selon la règle du pays (S05.2) ; ligne omise sans règle.
    HabitableArea,
    /// Hauteur sous plafond ; minimale et maximale sous un plafond rampant.
    Height,
}

/// Police des étiquettes : police à traits du projet, normale ou grasse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RoomLabelFont {
    #[default]
    Regular,
    Bold,
}

/// Style des étiquettes de pièces d'une vue plan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RoomLabelStyle {
    /// Champs affichés, une ligne chacun, sans doublon.
    #[schemars(length(min = 1))]
    pub fields: Vec<RoomLabelField>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub font: RoomLabelFont,
    /// Hauteur des capitales en mm sur le papier, quelle que soit l'échelle.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub size_mm: f64,
    /// Cadre autour de l'étiquette.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub frame: bool,
}

fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

/// Hauteur des textes d'étiquette par défaut, en mm papier.
pub const DEFAULT_ROOM_LABEL_MM: f64 = 2.5;

impl Default for RoomLabelStyle {
    /// Nom et surface au sol, police normale, 2,5 mm, sans cadre.
    fn default() -> Self {
        Self {
            fields: vec![RoomLabelField::Name, RoomLabelField::FloorArea],
            font: RoomLabelFont::Regular,
            size_mm: DEFAULT_ROOM_LABEL_MM,
            frame: false,
        }
    }
}
