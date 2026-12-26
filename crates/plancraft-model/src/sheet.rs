//! Feuilles de mise en page (S11.1) : planches de format ISO 216 (A4 à A0) ou personnalisé, avec
//! marges, cadre et fenêtres de vue à l'échelle.
//!
//! Les coordonnées d'une feuille sont des millimètres papier, origine au coin bas gauche, `y`
//! vers le haut (comme le modèle et le PDF). Une fenêtre de vue ne garde que la vue posée, son
//! cadre, son échelle et son centrage : le dessin est recalculé depuis le modèle à chaque
//! lecture (REQ-10).

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ProjectId;

/// Marges par défaut d'une feuille, en mm.
pub const DEFAULT_SHEET_MARGIN: f64 = 10.0;

/// Format de papier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum PaperFormat {
    A4,
    A3,
    A2,
    A1,
    A0,
    /// Format personnalisé : dimensions dans `size_mm`.
    #[serde(rename = "custom")]
    Custom,
}

impl PaperFormat {
    /// Formats de la série A (ISO 216), du plus petit au plus grand.
    pub const ISO: [PaperFormat; 5] = [Self::A4, Self::A3, Self::A2, Self::A1, Self::A0];

    /// Dimensions ISO 216 en portrait `[largeur, hauteur]` en mm ; aucune pour `custom`.
    pub fn iso_size(self) -> Option<[f64; 2]> {
        match self {
            Self::A4 => Some([210.0, 297.0]),
            Self::A3 => Some([297.0, 420.0]),
            Self::A2 => Some([420.0, 594.0]),
            Self::A1 => Some([594.0, 841.0]),
            Self::A0 => Some([841.0, 1189.0]),
            Self::Custom => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::A4 => "A4",
            Self::A3 => "A3",
            Self::A2 => "A2",
            Self::A1 => "A1",
            Self::A0 => "A0",
            Self::Custom => "custom",
        }
    }
}

/// Orientation d'une feuille.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Orientation {
    /// Grand côté vertical.
    Portrait,
    /// Grand côté horizontal.
    Landscape,
}

/// Feuille de mise en page (S11.1). Son numéro est sa place dans `Project::sheets`, à partir
/// de 1 (REQ-11).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Sheet {
    /// Identifiant stable (UUID v7), qui sert aussi d'identifiant de vue (`view.render`).
    pub id: ProjectId,
    /// Nom affiché.
    #[schemars(length(min = 1))]
    pub name: String,
    /// Format de papier.
    pub format: PaperFormat,
    /// Dimensions d'un format personnalisé `[largeur, hauteur]` en mm, rangées ensuite selon
    /// l'orientation ; absentes pour un format ISO.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_mm: Option<[f64; 2]>,
    /// Orientation.
    pub orientation: Orientation,
    /// Marges `[haut, droite, bas, gauche]` en mm ; le cadre est tracé à cette distance des
    /// bords (REQ-03).
    pub margins_mm: [f64; 4],
    /// Fenêtres de vue, dans l'ordre de dessin.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub viewports: Vec<Viewport>,
    /// Cartouche posé (S11.2) ; absent : feuille sans cartouche.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub titleblock: Option<SheetTitleblock>,
    /// Tableau des indices (S11.2/REQ-06), du plus ancien au plus récent.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub revisions: Vec<Revision>,
    /// Suite des indices (S11.8/REQ-02) : lettres par défaut.
    #[serde(default, skip_serializing_if = "RevisionScheme::is_default")]
    pub revision_scheme: RevisionScheme,
    /// Tables des révisions posées (S11.8/REQ-04). Sans table posée, le tableau des indices se
    /// dessine au-dessus du cartouche (S11.2).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub revision_tables: Vec<RevisionTable>,
    /// Nomenclatures posées (S17.3/REQ-08), dans l'ordre de dessin.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tables: Vec<crate::SheetTable>,
}

/// Cartouche d'une feuille (S11.2) : modèle choisi et valeurs des champs libres. Les champs
/// automatiques (société, client, échelle…) ne sont pas stockés : ils sont lus dans le projet à
/// chaque dessin (REQ-07).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SheetTitleblock {
    /// Modèle de cartouche (identifiant d'un modèle fourni).
    #[schemars(length(min = 1))]
    pub template_id: String,
    /// Champs libres remplis, par nom.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fields: BTreeMap<String, String>,
}

/// Indice de révision d'une feuille (S11.2/REQ-06, S11.8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Revision {
    /// Indice : `A`, `B`… `Z`, puis `AA` ; ou `01`, `02`… selon la suite de la feuille.
    #[schemars(regex(pattern = r"^([A-Z]+|[0-9]{2,})$"))]
    pub index: String,
    /// Date `AAAA-MM-JJ`.
    #[schemars(regex(pattern = r"^[0-9]{4}-[0-9]{2}-[0-9]{2}$"))]
    pub date: String,
    /// Objet de la modification.
    pub description: String,
    /// Auteur de la modification (S11.8/REQ-01).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
}

/// Suite des indices de révision d'une feuille (S11.8/REQ-02).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RevisionScheme {
    /// `A`, `B`… `Z`, `AA`…
    #[default]
    Letters,
    /// `01`, `02`… `99`, `100`…
    Numbers,
}

impl RevisionScheme {
    pub fn is_default(&self) -> bool {
        *self == Self::Letters
    }

    /// Indice de rang `n` (à partir de 0).
    pub fn index(self, n: usize) -> String {
        match self {
            Self::Numbers => format!("{:02}", n + 1),
            Self::Letters => {
                let mut n = n + 1;
                let mut out = Vec::new();
                while n > 0 {
                    n -= 1;
                    out.push(b'A' + (n % 26) as u8);
                    n /= 26;
                }
                out.reverse();
                String::from_utf8(out).expect("lettres ASCII")
            }
        }
    }
}

/// Table des révisions posée sur une feuille (S11.8/REQ-04), redessinée depuis les indices à
/// chaque lecture.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RevisionTable {
    /// Identifiant stable (UUID v7).
    pub id: ProjectId,
    /// Coin haut gauche de la table sur la feuille, en mm.
    pub position_mm: [f64; 2],
}

impl Sheet {
    /// Dimensions de la feuille `[largeur, hauteur]` en mm, orientation appliquée.
    pub fn size(&self) -> [f64; 2] {
        let [a, b] = self
            .format
            .iso_size()
            .or(self.size_mm)
            .unwrap_or([210.0, 297.0]);
        let (short, long) = (a.min(b), a.max(b));
        match self.orientation {
            Orientation::Portrait => [short, long],
            Orientation::Landscape => [long, short],
        }
    }

    /// Cadre de la feuille `[xmin, ymin, xmax, ymax]` en mm : bords moins les marges.
    pub fn frame(&self) -> [f64; 4] {
        let [w, h] = self.size();
        let [top, right, bottom, left] = self.margins_mm;
        [left, bottom, w - right, h - top]
    }
}

/// Réseau dessiné sur une vue posée (S08.7).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum ViewNetwork {
    /// Cheminement électrique de principe : arrivée, tableau, appareils des circuits.
    Electrical,
    /// Conduites d'eau et d'évacuation.
    Plumbing,
}

/// Fenêtre de vue (S11.1) : une vue posée dans un cadre de la feuille.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Viewport {
    /// Identifiant stable (UUID v7).
    pub id: ProjectId,
    /// Vue posée : vue enregistrée (S06.6), élévation (S06.3) ou coupe (S06.4).
    pub view_id: ProjectId,
    /// Cadre `[x, y, largeur, hauteur]` en mm sur la feuille, coin bas gauche en `x, y`.
    pub rect_mm: [f64; 4],
    /// Dénominateur de l'échelle (50 pour 1:50) ; absent : celle de la vue posée.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1, max = 100_000))]
    pub scale: Option<u32>,
    /// Point du modèle au centre du cadre, en mm ; absent : centre du dessin de la vue, recalculé
    /// à chaque lecture.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub center: Option<[f64; 2]>,
    /// Réseaux dessinés par-dessus la vue (S08.7), le reste en gris ; vide : aucun.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub networks: Vec<ViewNetwork>,
}
