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

/// Remarque liée aux objets (S12.11) : sujet BCF 3.0 avec ses commentaires et points de vue.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Issue {
    /// Identifiant stable, aussi GUID du sujet BCF.
    pub id: ProjectId,
    pub title: String,
    /// Type du sujet (`Issue`, `Request`, `Comment`… : texte libre du BCF).
    pub topic_type: String,
    /// Statut (`Open`, `Closed`… : texte libre du BCF).
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub labels: Vec<String>,
    /// Date de création (date et heure ISO 8601, telle qu'écrite par l'auteur).
    pub created_at: String,
    pub author: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modified_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modified_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assigned_to: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comments: Vec<IssueComment>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub viewpoints: Vec<IssueViewpoint>,
}

/// Commentaire d'une remarque.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct IssueComment {
    pub id: ProjectId,
    /// Date et heure ISO 8601.
    pub date: String,
    pub author: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Point de vue de la remarque auquel le commentaire renvoie.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub viewpoint_id: Option<ProjectId>,
}

/// Point de vue d'une remarque : caméra, objets sélectionnés, capture.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct IssueViewpoint {
    pub id: ProjectId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera: Option<IssueCamera>,
    /// Objets sélectionnés, par GlobalId IFC (22 caractères) : ceux du projet sont ses objets
    /// exportés en IFC, les autres sont gardés tels quels.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ifc_guids: Vec<String>,
    /// Capture : ressource du projet (PNG ou JPEG).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snapshot_asset_id: Option<String>,
}

/// Caméra d'un point de vue, dans le repère du projet (mm, z altitude absolue).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct IssueCamera {
    pub position: [f64; 3],
    /// Direction de visée (vecteur unitaire).
    pub direction: [f64; 3],
    /// Haut de l'image (vecteur unitaire).
    pub up: [f64; 3],
    /// Angle de champ vertical en degrés ; absent : caméra orthogonale.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fov_deg: Option<f64>,
    /// Caméra orthogonale : hauteur de la vue en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view_height: Option<f64>,
    /// Rapport largeur / hauteur de l'image.
    pub aspect_ratio: f64,
}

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
    /// Profil pays (S23.2) : juridiction, langue des documents, locale, unités, papier, monnaie,
    /// TVA et conventions graphiques ; `country` et `language` en sont dérivés.
    pub locale: crate::LocaleProfile,
    /// Valeurs par défaut des outils de dessin (préférences, pas des règles).
    pub preferences: Preferences,
    /// Types de murs du projet (S03.2) : bibliothèque du pays à la création, puis ceux du projet.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wall_types: Vec<WallType>,
    /// Types de planchers du projet (S04.1) : bibliothèque du pays à la création, puis ceux du
    /// projet.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub floor_types: Vec<FloorType>,
    /// Date de création (UTC).
    pub created_at: Timestamp,
    /// Date de dernière modification (UTC).
    pub modified_at: Timestamp,
    /// Niveaux du projet.
    pub levels: Vec<Level>,
    /// Fiche du projet (S01.6) : client, concepteur, adresse du chantier.
    #[serde(default, skip_serializing_if = "ProjectInfo::is_empty")]
    pub info: ProjectInfo,
    /// Terrain du projet (S20.1) : contour de la parcelle, nord, altitudes NGF ; absent : aucun
    /// terrain saisi.
    #[serde(default, skip_serializing_if = "Site::is_empty")]
    pub site: Site,
    /// Calques du projet (S01.5) : un calque par défaut par catégorie d'objets, puis ceux créés
    /// par l'utilisateur.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<DrawingLayer>,
    /// Calque des objets rangés ailleurs que dans le calque par défaut de leur catégorie
    /// (identifiant d'objet → identifiant de calque) ; absent : calque par défaut.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub object_layers: BTreeMap<ProjectId, ProjectId>,
    /// Élévations du projet (S06.3) : façades et élévations intérieures, recalculées depuis le
    /// modèle à chaque lecture.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub elevations: Vec<Elevation>,
    /// Coupes du projet (S06.4) : ligne de coupe tracée en plan et sens de vue ; le dessin est
    /// recalculé depuis le modèle à chaque lecture.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sections: Vec<Section>,
    /// Cotation des vues (S07.1), par niveau (vue plan) ou élévation : options de la cotation
    /// automatique et style des cotes. Les cotes automatiques sont recalculées depuis le modèle
    /// à chaque lecture : elles suivent toujours les murs et les ouvertures (REQ-06).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub dimensions: BTreeMap<ProjectId, ViewDimensions>,
    /// Style des étiquettes de pièces des vues plan (S05.3), par niveau ; absent : nom et
    /// surface au sol en 2,5 mm. Le texte des étiquettes est recalculé à chaque lecture.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub room_labels: BTreeMap<ProjectId, crate::RoomLabelStyle>,
    /// Vues enregistrées (S06.6) : niveau, calques visibles, phase, échelle, style et cadrage,
    /// réappliqués à la demande ; elles dessinent toujours l'état courant du modèle (REQ-07).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub views: Vec<SavedView>,
    /// Feuilles de mise en page (S11.1), dans l'ordre de leur numéro : format, marges et
    /// fenêtres de vue à l'échelle, dessinées depuis l'état courant du modèle.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sheets: Vec<crate::Sheet>,
    /// Phases des objets (S16.2), par identifiant d'objet ; absent : objet neuf, ni démoli ni
    /// provisoire.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub phases: BTreeMap<ProjectId, ObjectPhase>,
    /// Styles de phase propres au projet (S16.1/REQ-07), par état ; ce qui n'y est pas vient du
    /// code graphique du pack pays (REQ-10), à défaut de l'usage français (REQ-06).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub phase_styles: BTreeMap<PhaseState, PhaseStyle>,
    /// Lots du projet (S05.5) : appartements, caves, parkings, parties communes. Le rattachement
    /// d'une pièce à un lot est porté par la pièce (`Room::lot_id`), une pièce n'est donc que
    /// dans un seul lot.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lots: Vec<Lot>,
    /// Pondération des surfaces (S05.8) : coefficients propres au projet par usage de pièce et
    /// coefficients de situation par lot ; ce qui n'y est pas vient des valeurs indicatives
    /// fournies (`data/lots/weighting.json`).
    #[serde(default, skip_serializing_if = "Weighting::is_empty")]
    pub weighting: Weighting,
    /// Diagnostics immobiliers (S21.1).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub diagnostics: Vec<crate::Diagnostic>,
    /// Liaisons de commande (S08.2) : quelle commande (interrupteur, va-et-vient,
    /// bouton-poussoir…) pilote quel point (point lumineux, prise commandée). Au niveau du projet,
    /// car un va-et-vient d'escalier relie deux niveaux. Une liaison dont un appareil n'existe
    /// plus (niveau supprimé) est ignorée.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub electrical_links: Vec<ElecLink>,
    /// Tableaux électriques (S08.3) : équipements (différentiels, parafoudre…) et circuits. Au
    /// niveau du projet, car un tableau dessert tous les niveaux.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub electrical_panels: Vec<ElecPanel>,
    /// Annotations des vues (S07.3) : textes, repères fléchés et légendes, par niveau (vue plan),
    /// élévation ou coupe. Tailles en mm papier ; champs, pointes accrochées et entrées de
    /// légende recalculés à chaque lecture.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub annotations: BTreeMap<ProjectId, ViewAnnotations>,
    /// Matériaux propres au projet (S06.7), en plus de la bibliothèque fournie ; texture en
    /// ressource, licence déclarée.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub materials: Vec<ProjectMaterial>,
    /// Finitions (S06.7) : matériau affecté au projet, à un niveau, une pièce, un objet ou une
    /// face d'objet ; la cible la plus précise l'emporte.
    #[serde(default, skip_serializing_if = "Finishes::is_empty")]
    pub finishes: Finishes,
    /// Nomenclatures du projet (S17.3) : réglages seulement, lignes recalculées à chaque lecture.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub schedules: Vec<crate::Schedule>,
    /// Repères des objets numérotés par une nomenclature (S17.3/REQ-06), par identifiant d'objet
    /// (`P001`…). Ils gardent leurs trous après une suppression.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub marks: BTreeMap<ProjectId, String>,
    /// Prix copiés dans le projet (S17.4/REQ-03), triés par code, avec leur date de copie.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prices: Vec<crate::Price>,
    /// Objets 3D importés (S12.5) : modèles glTF ou OBJ ajoutés à la bibliothèque du projet,
    /// posables comme les objets du catalogue ; le maillage est une ressource `.glb` normalisée.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub imported_items: Vec<ImportedItem>,
    /// Remarques liées aux objets (S12.11), échangées en BCF 3.0.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub issues: Vec<Issue>,
    /// Ressources du projet (images, documents), par identifiant = empreinte SHA-256 du contenu
    /// en hexadécimal minuscule. Les octets sont dans `assets/` de l'archive `.plancraft`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub assets: BTreeMap<String, Asset>,
    /// Variantes d'aménagement (S13.3) : différences des autres variantes avec la principale ;
    /// le reste du projet est la variante courante.
    #[serde(default, skip_serializing_if = "crate::variant::Variants::is_empty")]
    pub variants: crate::variant::Variants,
    /// Désordres constatés en visite (S21.3), repérés sur le plan des niveaux.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub defects: Vec<crate::Defect>,
    /// Relevés de chantier en cours (S14.19) ; un relevé terminé devient une pièce.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub surveys: Vec<crate::Survey>,
    /// Descriptif des travaux (S11.5) ; absent : jamais généré.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<crate::Description>,
    /// Réglages d'accrochage (S24.18) : modes actifs, pas de grille et d'angle.
    #[serde(default, skip_serializing_if = "crate::snap::SnapSettings::is_default")]
    pub snap: crate::snap::SnapSettings,
    /// Données thermiques (S19.3) : conductivités des matériaux, menuiseries, pièces chauffées.
    #[serde(default, skip_serializing_if = "Thermal::is_empty")]
    pub thermal: Thermal,
    /// Données de ventilation (S19.2) : passages de transit d'air des portes.
    #[serde(default, skip_serializing_if = "Ventilation::is_empty")]
    pub ventilation: Ventilation,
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

/// Valeurs par défaut des outils de dessin d'un projet.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Preferences {
    /// Épaisseur d'un mur tracé sans épaisseur, en millimètres (S03.1/REQ-04).
    #[schemars(range(min = 1.0))]
    pub wall_thickness: f64,
}

/// Épaisseur de mur par défaut, en millimètres (parpaing de 20 cm).
pub const DEFAULT_WALL_THICKNESS: f64 = 200.0;

impl Default for Preferences {
    fn default() -> Self {
        Self {
            wall_thickness: DEFAULT_WALL_THICKNESS,
        }
    }
}

/// Position du corps d'un mur par rapport à la ligne tracée (S03.1/REQ-06).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WallAlignment {
    /// La ligne tracée est l'axe du mur.
    #[default]
    Center,
    /// La ligne tracée est la face gauche du mur : corps à droite dans le sens du tracé.
    Left,
    /// La ligne tracée est la face droite du mur : corps à gauche dans le sens du tracé.
    Right,
}

/// Mur droit (S03.1). Seuls ses paramètres sont enregistrés : contour et raccords avec les murs
/// voisins sont calculés (`plancraft-geom`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Wall {
    /// Identifiant stable du mur (UUID v7).
    pub id: ProjectId,
    /// Début de la ligne tracée `[x, y]`, en millimètres dans le repère du niveau.
    pub start: [f64; 2],
    /// Fin de la ligne tracée `[x, y]`.
    pub end: [f64; 2],
    /// Épaisseur en millimètres.
    #[schemars(range(min = 0.001))]
    pub thickness: f64,
    /// Hauteur en millimètres depuis le dessus du plancher du niveau.
    #[schemars(range(min = 0.001))]
    pub height: f64,
    /// Position du corps par rapport à la ligne tracée (mur sans type, ou type sans référence).
    pub alignment: WallAlignment,
    /// Type de mur multicouche (S03.2) ; absent : mur simple d'une couche de son épaisseur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub walltype_id: Option<ProjectId>,
    /// Ligne de référence sur la partie porteuse du type (S03.2/REQ-08) ; prime sur `alignment`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<CoreReference>,
    /// Catégorie : mur (défaut) ou cloison (S03.3).
    #[serde(default, skip_serializing_if = "is_default")]
    pub category: WallCategory,
    /// Doublages posés contre ses faces (S03.3) : ils suivent le mur et disparaissent avec lui.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub linings: Vec<Lining>,
    /// Ouvertures percées dans le mur (S03.4), repérées depuis son extrémité de départ : elles
    /// suivent le mur et disparaissent avec lui.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub openings: Vec<Opening>,
    /// Forme d'un mur ancien (S03.7) : épaisseur variable, faux aplombs ; absente : mur droit
    /// d'épaisseur constante.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<WallShape>,
    /// Niches creusées dans une face du mur (S03.6), repérées comme les ouvertures.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub niches: Vec<Niche>,
    /// Ce que l'utilisateur dit de l'autre côté du mur, là où aucune pièce n'est dessinée (#696).
    #[serde(default, skip_serializing_if = "is_default")]
    pub contact: WallContact,
    /// Photos prises devant le mur pendant un relevé (S14.19), ressources du projet.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub photos: Vec<String>,
}

/// Ce qui touche un mur du côté où aucune pièce n'est dessinée (#696) : donné par l'utilisateur,
/// jamais déduit du dessin. Pour une partie d'un mur, couper le mur d'abord (`wall.split`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WallContact {
    /// L'air extérieur (défaut) : le mur est déperditif.
    #[default]
    OpenAir,
    /// Un bâtiment voisin chauffé (mur mitoyen) : ni perte comptée, ni exigence contrôlée.
    HeatedBuilding,
    /// Un bâtiment voisin non chauffé (garage, grange) : contrôlé comme sur un local non chauffé.
    UnheatedBuilding,
    /// La terre (mur enterré) : résistance donnée sans U, laissé à l'examen du contrôle.
    Ground,
}

/// Forme irrégulière d'un mur existant (S03.7).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WallShape {
    /// Épaisseur à l'extrémité de fin, en mm (mur simple) : l'épaisseur varie linéairement
    /// depuis `thickness` au départ ; absente : constante.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.001))]
    pub thickness_end: Option<f64>,
    /// Fruit de la face gauche : retrait horizontal de la face en tête de mur, en mm (positif :
    /// la face penche vers l'intérieur du mur).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub batter_left: f64,
    /// Fruit de la face droite.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub batter_right: f64,
}

/// Épaisseur de mur minimale pour loger une porte à galandage, en mm (S03.4/REQ-08).
pub const MIN_POCKET_WALL: f64 = 100.0;

/// Type d'ouverture : portes (S03.4) et fenêtres (S03.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OpeningKind {
    /// Porte battante à un vantail.
    Swing,
    /// Porte battante à deux vantaux égaux.
    DoubleSwing,
    /// Porte coulissante en applique, le vantail glisse le long d'une face du mur.
    SlidingSurface,
    /// Porte à galandage, le vantail rentre dans un logement du mur.
    Pocket,
    /// Fenêtre à un vantail (S03.5).
    Single,
    /// Fenêtre à deux vantaux.
    Double,
    /// Fenêtre oscillo-battante (un vantail).
    TiltTurn,
    /// Fenêtre coulissante (deux vantaux).
    Sliding,
    /// Châssis fixe.
    Fixed,
    /// Porte-fenêtre à deux vantaux, allège nulle.
    FrenchDoor,
    /// Ouverture libre, sans menuiserie (S03.6) : passage, baie de mur porteur, trémie murale.
    Free,
}

impl OpeningKind {
    /// Ouverture libre (S03.6), sans menuiserie.
    pub fn is_free(self) -> bool {
        self == Self::Free
    }

    /// Type de fenêtre (S03.5) plutôt que de porte (S03.4).
    pub fn is_window(self) -> bool {
        matches!(
            self,
            Self::Single
                | Self::Double
                | Self::TiltTurn
                | Self::Sliding
                | Self::Fixed
                | Self::FrenchDoor
        )
    }
}

/// Position de la menuiserie d'une fenêtre dans l'épaisseur du mur (S03.5/REQ-09). L'intérieur
/// est la face gauche du tracé, l'extérieur la face droite.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WindowSetting {
    /// Au nu intérieur.
    Inner,
    /// Au nu extérieur.
    Outer,
    /// En tableau, au milieu de l'épaisseur.
    #[default]
    Middle,
}

/// Type de volet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ShutterKind {
    /// Volet roulant à coffre.
    #[default]
    Roller,
}

/// Position du coffre de volet roulant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ShutterBox {
    /// Coffre intérieur, pris dans la hauteur de la baie.
    Inside,
    /// Coffre extérieur, au-dessus du linteau.
    Outside,
}

/// Volet roulant d'une fenêtre (S03.5/REQ-07).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Shutter {
    #[serde(default)]
    pub kind: ShutterKind,
    #[serde(rename = "box")]
    pub box_side: ShutterBox,
    /// Hauteur du coffre en mm.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub box_height: f64,
}

/// Extrémité du tableau côté paumelles (ou côté logement d'une porte à galandage).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum HingeSide {
    /// Bord du tableau le plus proche du départ du mur.
    #[default]
    Start,
    /// Bord le plus proche de la fin du mur.
    End,
}

/// Ouverture percée dans un mur (S03.4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Opening {
    /// Identifiant stable (UUID v7).
    pub id: ProjectId,
    pub kind: OpeningKind,
    /// Distance en mm entre le départ de la ligne tracée du mur et le bord du tableau.
    #[schemars(range(min = 0.0))]
    pub offset: f64,
    /// Largeur de tableau en mm.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub width: f64,
    /// Hauteur de tableau en mm.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub height: f64,
    /// Côté des paumelles (ou du logement d'une porte à galandage).
    #[serde(default, skip_serializing_if = "is_default")]
    pub hinge_side: HingeSide,
    /// Face vers laquelle la porte s'ouvre ou contre laquelle elle coulisse, dans le sens du tracé.
    pub opens_to: WallSide,
    /// Épaisseur d'huisserie en mm, de chaque côté du tableau (0 : sans huisserie).
    #[serde(default, skip_serializing_if = "is_zero")]
    #[schemars(range(min = 0.0))]
    pub frame: f64,
    /// Hauteur d'allège en mm depuis le plancher fini du niveau (fenêtres ; 0 pour une porte).
    #[serde(default, skip_serializing_if = "is_zero")]
    #[schemars(range(min = 0.0))]
    pub sill: f64,
    /// Volet roulant (fenêtres).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shutter: Option<Shutter>,
    /// Position de la menuiserie dans le mur (fenêtres ; absent : en tableau).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setting: Option<WindowSetting>,
    /// Haut cintré (S03.6/REQ-02) ; absent : rectangulaire.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arch: Option<Arch>,
    /// Linteau dessiné en coupe et en élévation (S03.6/REQ-04).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lintel: Option<Lintel>,
}

/// Haut cintré d'une ouverture (S03.6) : arc de cercle passant par les deux bords du tableau à la
/// hauteur `height - rise` et par le sommet à `height`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Arch {
    /// Flèche en mm : hauteur de l'arc au-dessus des naissances (au plus la demi-largeur).
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub rise: f64,
}

/// Linteau au-dessus d'une ouverture (S03.6/REQ-04), sur toute l'épaisseur du mur.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Lintel {
    /// Hauteur du linteau en mm.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub height: f64,
    /// Appui en mm de chaque côté du tableau.
    #[schemars(range(min = 0.0))]
    pub bearing: f64,
}

/// Niche creusée dans une face de mur (S03.6/REQ-03), sur une profondeur inférieure à
/// l'épaisseur du mur.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Niche {
    /// Identifiant stable (UUID v7).
    pub id: ProjectId,
    /// Face creusée, dans le sens du tracé.
    pub side: WallSide,
    /// Distance en mm entre le départ de la ligne tracée du mur et le bord de la niche.
    #[schemars(range(min = 0.0))]
    pub offset: f64,
    /// Largeur en mm.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub width: f64,
    /// Hauteur en mm.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub height: f64,
    /// Hauteur du fond de niche en mm depuis le plancher fini du niveau.
    #[serde(default, skip_serializing_if = "is_zero")]
    #[schemars(range(min = 0.0))]
    pub sill: f64,
    /// Profondeur en mm depuis la face du mur.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub depth: f64,
}

impl Niche {
    /// Intervalle `[début, fin]` le long de la ligne tracée du mur.
    pub fn span(&self) -> [f64; 2] {
        [self.offset, self.offset + self.width]
    }

    /// Surface de face en mm².
    pub fn face_area(&self) -> f64 {
        self.width * self.height
    }
}

impl Arch {
    /// Rayon en mm de l'arc de corde `width`.
    pub fn radius(&self, width: f64) -> f64 {
        (width * width / 4.0 + self.rise * self.rise) / (2.0 * self.rise)
    }

    /// Surface en mm² du segment de cercle entre la corde `width` et l'arc.
    pub fn segment_area(&self, width: f64) -> f64 {
        let r = self.radius(width);
        let d = r - self.rise;
        r * r * (d / r).clamp(-1.0, 1.0).acos() - d * (width / 2.0)
    }
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

impl Opening {
    /// Passage libre en mm : largeur de tableau moins l'huisserie des deux côtés (REQ-06).
    pub fn clear_width(&self) -> f64 {
        (self.width - 2.0 * self.frame).max(0.0)
    }

    /// Largeur d'un vantail en mm (la moitié du passage pour une porte double).
    pub fn leaf_width(&self) -> f64 {
        match self.kind {
            OpeningKind::DoubleSwing
            | OpeningKind::Double
            | OpeningKind::Sliding
            | OpeningKind::FrenchDoor => self.clear_width() / 2.0,
            _ => self.clear_width(),
        }
    }

    /// Hauteur du linteau en mm : allège plus hauteur de la baie (S03.5/REQ-05).
    pub fn head_height(&self) -> f64 {
        self.sill + self.height
    }

    /// Hauteur occupée dans le mur : linteau, plus un coffre de volet extérieur posé au-dessus.
    pub fn top(&self) -> f64 {
        match self.shutter {
            Some(Shutter {
                box_side: ShutterBox::Outside,
                box_height,
                ..
            }) => self.head_height() + box_height,
            _ => self.head_height(),
        }
    }

    /// Hauteur de baie visible : la hauteur moins un coffre intérieur (S03.5/REQ-08).
    pub fn visible_height(&self) -> f64 {
        match self.shutter {
            Some(Shutter {
                box_side: ShutterBox::Inside,
                box_height,
                ..
            }) => self.height - box_height,
            _ => self.height,
        }
    }

    /// Intervalle `[début, fin]` du tableau le long de la ligne tracée du mur.
    pub fn span(&self) -> [f64; 2] {
        [self.offset, self.offset + self.width]
    }

    /// Surface de la baie en mm² : rectangle, moins les écoinçons d'un haut cintré (S03.6).
    pub fn face_area(&self) -> f64 {
        match self.arch {
            Some(a) => self.width * (self.height - a.rise) + a.segment_area(self.width),
            None => self.width * self.height,
        }
    }

    /// Hauteur des naissances d'un haut cintré (ou du linteau), depuis le plancher.
    pub fn springing(&self) -> f64 {
        self.head_height() - self.arch.map_or(0.0, |a| a.rise)
    }

    /// Profil de la baie dans le plan du mur : points `[s, z]` (s le long du tracé, z depuis
    /// le plancher), sens trigonométrique, l'arc découpé en `n` segments.
    pub fn profile(&self, n: usize) -> Vec<[f64; 2]> {
        let [a, b] = self.span();
        let (z0, z1) = (self.sill, self.head_height());
        match self.arch {
            None => vec![[a, z0], [b, z0], [b, z1], [a, z1]],
            Some(arch) => {
                let r = arch.radius(self.width);
                let (cs, cz) = ((a + b) / 2.0, z1 - r);
                let half = (self.width / 2.0 / r).clamp(-1.0, 1.0).asin();
                let mut pts = vec![[a, z0], [b, z0]];
                let n = n.max(2);
                for k in 0..=n {
                    // de la naissance droite à la naissance gauche, en passant par le sommet
                    let t =
                        std::f64::consts::FRAC_PI_2 - half + 2.0 * half * (k as f64) / (n as f64);
                    pts.push([cs + r * t.cos(), cz + r * t.sin()]);
                }
                pts
            }
        }
    }

    /// Intervalle `[début, fin]` du linteau le long du tracé, appuis compris.
    pub fn lintel_span(&self) -> Option<[f64; 2]> {
        self.lintel.map(|l| {
            [
                self.offset - l.bearing,
                self.offset + self.width + l.bearing,
            ]
        })
    }
}

fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

/// Catégorie d'un mur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WallCategory {
    #[default]
    Wall,
    /// Cloison de distribution (plaques sur ossature).
    Partition,
}

/// Face d'un mur, dans le sens du tracé.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WallSide {
    #[default]
    Left,
    Right,
}

/// Mode de pose d'un doublage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LiningMode {
    /// Complexe isolant collé contre le mur.
    Glued,
    /// Plaque sur ossature métallique, avec lame d'air contre le mur ; l'ossature est dans
    /// l'épaisseur de l'isolant.
    Framed,
}

/// Doublage plaqué contre une face de mur (S03.3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Lining {
    /// Identifiant stable (UUID v7).
    pub id: ProjectId,
    /// Face du mur hôte, dans le sens de son tracé.
    pub side: WallSide,
    /// Début et fin le long de la ligne tracée du mur, en mm depuis son début ; absents : toute
    /// la longueur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<f64>,
    pub mode: LiningMode,
    /// Épaisseur d'isolant en mm (0 : sans isolant).
    #[schemars(range(min = 0.0))]
    pub insulation: f64,
    /// Lame d'air entre le mur et l'ossature, en mm (pose sur ossature).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub air_gap: Option<f64>,
    /// Épaisseur de plaque en mm.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub board: f64,
}

impl Lining {
    /// Couches depuis la face du mur : lame d'air (sur ossature), isolant, plaque.
    pub fn layers(&self) -> Vec<(&'static str, f64)> {
        let mut v = Vec::new();
        if self.mode == LiningMode::Framed {
            if let Some(a) = self.air_gap.filter(|a| *a > 0.0) {
                v.push(("air", a));
            }
        }
        if self.insulation > 0.0 {
            v.push(("mineral_wool", self.insulation));
        }
        v.push(("plasterboard", self.board));
        v
    }

    /// Épaisseur totale (REQ-06, REQ-07).
    pub fn thickness(&self) -> f64 {
        self.layers().iter().map(|l| l.1).sum()
    }
}

/// Ligne de référence d'un mur typé : face ou milieu de sa partie porteuse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CoreReference {
    /// La ligne tracée est la face extérieure de la partie porteuse.
    CoreExterior,
    /// La ligne tracée est la face intérieure de la partie porteuse.
    CoreInterior,
    /// La ligne tracée est le milieu de la partie porteuse.
    Center,
}

/// Fonction d'une couche de mur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LayerFunction {
    /// Structure (maçonnerie, béton, ossature, contreventement).
    Structure,
    /// Isolant.
    Insulation,
    /// Parement ou finition (plaque, enduit, bardage).
    Finish,
    /// Lame d'air.
    Air,
}

/// Couche d'un type de mur ou de plancher (modèle commun, S03.2 et S04.1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    /// Matériau (identifiant de la liste des matériaux, ex. `concrete_block`).
    pub material_id: String,
    /// Épaisseur en millimètres.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub thickness: f64,
    pub function: LayerFunction,
    /// Couche porteuse.
    pub load_bearing: bool,
}

/// Couche d'un type de mur (nom historique de [`Layer`]).
pub type WallLayer = Layer;

/// Type de mur : couches de l'extérieur vers l'intérieur (S03.2). L'extérieur est à droite du
/// sens du tracé : un contour tracé dans le sens trigonométrique a son extérieur dehors.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WallType {
    /// Identifiant stable ; ceux de la bibliothèque sont fixes d'un projet à l'autre.
    pub id: ProjectId,
    /// Nom affiché.
    #[schemars(length(min = 1))]
    pub name: String,
    /// Clé de traduction du nom (types de la bibliothèque).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_key: Option<String>,
    /// Couches, de l'extérieur vers l'intérieur.
    #[schemars(length(min = 1))]
    pub layers: Vec<WallLayer>,
}

impl WallType {
    /// Épaisseur totale : somme des couches (REQ-03).
    pub fn thickness(&self) -> f64 {
        self.layers.iter().map(|l| l.thickness).sum()
    }

    /// Étendue `[début, fin]` de la partie porteuse, depuis la face extérieure : de la première à
    /// la dernière couche porteuse ; sans couche porteuse, tout le mur.
    pub fn core(&self) -> [f64; 2] {
        let mut depth = 0.0;
        let mut core: Option<[f64; 2]> = None;
        for l in &self.layers {
            if l.load_bearing {
                core = Some(match core {
                    None => [depth, depth + l.thickness],
                    Some([a, _]) => [a, depth + l.thickness],
                });
            }
            depth += l.thickness;
        }
        core.unwrap_or([0.0, depth])
    }
}

/// Couche d'un mur placée : décalages `[bas, haut]` le long de la normale gauche du tracé.
#[derive(Debug, Clone, PartialEq)]
pub struct Band {
    pub lo: f64,
    pub hi: f64,
    /// Matériau ; `None` pour un mur simple.
    pub material_id: Option<String>,
    pub load_bearing: bool,
}

impl Wall {
    /// Longueur de la ligne tracée.
    pub fn length(&self) -> f64 {
        (self.end[0] - self.start[0]).hypot(self.end[1] - self.start[1])
    }

    /// Rapport des décalages de faces entre la fin et le départ (S03.7) : 1 pour un mur
    /// d'épaisseur constante ou typé (l'épaisseur variable ne vaut que pour un mur simple).
    pub fn end_scale(&self, types: &[WallType]) -> f64 {
        let typed = self
            .walltype_id
            .is_some_and(|id| types.iter().any(|t| t.id == id));
        match self.shape.as_ref().and_then(|s| s.thickness_end) {
            Some(e) if !typed && self.thickness > 0.0 => e / self.thickness,
            _ => 1.0,
        }
    }

    /// Épaisseur à `t` mm du départ le long du tracé (S03.7/REQ-01).
    pub fn thickness_at(&self, types: &[WallType], t: f64) -> f64 {
        let b = self.bands(types);
        let total = b[b.len() - 1].hi - b[0].lo;
        let f = (t / self.length().max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
        total * (1.0 + (self.end_scale(types) - 1.0) * f)
    }

    /// Fruit d'une face en mm (S03.7/REQ-04).
    pub fn batter(&self, side: WallSide) -> f64 {
        self.shape.as_ref().map_or(0.0, |s| match side {
            WallSide::Left => s.batter_left,
            WallSide::Right => s.batter_right,
        })
    }

    /// Longueur réelle d'une face au pied du mur (face oblique d'un mur d'épaisseur variable).
    pub fn face_length(&self, types: &[WallType], side: WallSide) -> f64 {
        let b = self.bands(types);
        let o = match side {
            WallSide::Left => b[b.len() - 1].hi,
            WallSide::Right => b[0].lo,
        };
        let shift = o * (self.end_scale(types) - 1.0);
        self.length().hypot(shift)
    }

    /// Hauteur réelle d'une face, le long de sa pente (faux aplomb).
    pub fn face_height(&self, side: WallSide) -> f64 {
        self.height.hypot(self.batter(side))
    }

    /// Décalages des deux faces d'un mur simple par rapport à la ligne tracée, le long de sa
    /// normale gauche (`[droite, gauche]`, la première ≤ la seconde).
    pub fn face_offsets(&self) -> [f64; 2] {
        let b = self.bands(&[]);
        [b[0].lo, b[b.len() - 1].hi]
    }

    /// Couches placées, de l'extérieur (à droite du tracé, décalages bas) vers l'intérieur. Mur
    /// sans type, ou type introuvable : une couche de son épaisseur (REQ-12).
    pub fn bands(&self, types: &[WallType]) -> Vec<Band> {
        let ty = self
            .walltype_id
            .and_then(|id| types.iter().find(|t| t.id == id));
        let Some(ty) = ty else {
            let t = self.thickness;
            let lo = match self.alignment {
                WallAlignment::Center => -t / 2.0,
                WallAlignment::Left => -t,
                WallAlignment::Right => 0.0,
            };
            return vec![Band {
                lo,
                hi: lo + t,
                material_id: None,
                load_bearing: true,
            }];
        };
        let total = ty.thickness();
        let [c0, c1] = ty.core();
        let start = match (self.reference, self.alignment) {
            (Some(CoreReference::CoreExterior), _) => -c0,
            (Some(CoreReference::CoreInterior), _) => -c1,
            (Some(CoreReference::Center), _) => -(c0 + c1) / 2.0,
            (None, WallAlignment::Center) => -total / 2.0,
            (None, WallAlignment::Left) => -total,
            (None, WallAlignment::Right) => 0.0,
        };
        let mut lo = start;
        ty.layers
            .iter()
            .map(|l| {
                let b = Band {
                    lo,
                    hi: lo + l.thickness,
                    material_id: Some(l.material_id.clone()),
                    load_bearing: l.load_bearing,
                };
                lo += l.thickness;
                b
            })
            .collect()
    }
}

/// Épaisseur de plancher par défaut, en millimètres (dalle courante de 20 cm, S01.4).
pub const DEFAULT_FLOOR_THICKNESS: f64 = 200.0;

/// Type de niveau (S01.4/REQ-05).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LevelKind {
    /// Cave.
    Cellar,
    /// Sous-sol (garage, pièces semi-enterrées).
    Basement,
    /// Rez-de-chaussée.
    GroundFloor,
    /// Étage.
    Storey,
    /// Combles.
    Attic,
}

/// Niveau du projet. Un demi-niveau est un niveau ordinaire à altitude intermédiaire.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Level {
    /// Identifiant stable du niveau (UUID v7).
    pub id: ProjectId,
    /// Nom affiché, unique dans le projet (ex. `RDC`).
    #[schemars(length(min = 1))]
    pub name: String,
    /// Type de niveau.
    pub kind: LevelKind,
    /// Altitude du dessus du plancher en millimètres (négative pour un niveau enterré).
    pub elevation: f64,
    /// Hauteur d'étage en millimètres : du dessus de ce plancher au dessus du plancher suivant.
    #[schemars(range(min = 1.0))]
    pub storey_height: f64,
    /// Épaisseur du plancher de ce niveau, en millimètres.
    #[schemars(range(min = 0.0))]
    pub floor_thickness: f64,
    /// Murs du niveau, dans l'ordre de création (S03.1). À un croisement, le mur le plus
    /// ancien reste entier.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub walls: Vec<Wall>,
    /// Pièces du niveau (S05.1), recalculées depuis les murs ; nom, usage et couleur sont
    /// saisis.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rooms: Vec<Room>,
    /// Nombre de pièces créées sur ce niveau : numéro de la prochaine « Pièce N » et graine des
    /// identifiants de pièces (déterministes, pour que rétablir et rejouer redonnent les mêmes).
    #[serde(default, skip_serializing_if = "is_default")]
    pub room_counter: u32,
    /// Planchers du niveau (S04.1) : celui du niveau, sous l'emprise des murs, puis ceux posés
    /// par pièce ou par contour.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub slabs: Vec<Slab>,
    /// Trémies du niveau (S04.2) : elles percent toutes les couches de tous les planchers du
    /// niveau qu'elles recouvrent.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub slab_openings: Vec<SlabOpening>,
    /// Escaliers qui partent de ce niveau (S04.3).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stairs: Vec<Stair>,
    /// Appareils électriques du niveau (S08.1) : prises, commandes, points lumineux, points
    /// spécialisés.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub electrical_devices: Vec<ElecDevice>,
    /// Objets de bibliothèque posés sur le niveau (S14.4) : meubles, sanitaires, électroménager,
    /// luminaires, végétation.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub objects: Vec<PlacedObject>,
    /// Calques de fond (décalque, S12.1) : images ou pages de PDF calées à l'échelle, dessinées
    /// sous les objets du niveau, dans l'ordre (le premier tout en dessous).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub underlays: Vec<Underlay>,
    /// Repères de construction (S24.18) : droites d'aide au dessin, jamais imprimées.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub guides: Vec<crate::snap::Guide>,
    /// Formes de métré du niveau (S17.2) : surfaces et longueurs dessinées pour métrer ce que le
    /// modèle ne contient pas (ragréage, saignée, tranchée). Elles ne sont pas des objets du
    /// bâtiment : seuls les métrés et la vue Métrés les montrent.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub takeoff_shapes: Vec<TakeoffShape>,
    /// Tronçons des réseaux de plomberie du niveau (S09.2) : eau froide, eau chaude, évacuation.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pipes: Vec<Pipe>,
    /// Meubles de cuisine du niveau (S10.1) : caissons paramétriques et fileurs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cabinets: Vec<Cabinet>,
    /// Garde-corps, rampes et clôtures du niveau (S03.8) : tracé et paramètres ; poteaux et
    /// barreaux sont répartis à la lecture.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub railings: Vec<Railing>,
    /// Toitures posées sur les murs extérieurs du niveau (S15.4) : paramètres seuls ; pans,
    /// débords et pignons sont recalculés depuis les murs à chaque lecture.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub roofs: Vec<Roof>,
    /// Murs du niveau qui suivent une toiture (S03.10) : haut découpé ou élevé jusqu'à la
    /// sous-face des pans, recalculé à chaque lecture.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub roof_attachments: Vec<RoofAttachment>,
    /// Blocs de pièces de l'esquisse (S13.6) : contours intérieurs, à convertir en murs et
    /// pièces par `sketch.convert`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sketch_blocks: Vec<SketchBlock>,
    /// Plans de travail du niveau (S10.2), avec leurs découpes et leur crédence.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub worktops: Vec<Worktop>,
    /// Électroménager du niveau (S10.3) : dans un meuble, sur un plan de travail ou en pose libre.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub appliances: Vec<Appliance>,
    /// Calepinages des sols (S04.5), un par pièce : paramètres seuls, les carreaux sont
    /// recalculés depuis le contour de la pièce à chaque lecture.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub floor_layouts: Vec<FloorLayout>,
    /// Zones de revêtement mural (S03.9) : faïence, crédence, soubassement.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wall_finish_zones: Vec<WallFinishZone>,
    /// Faux plafonds du niveau (S04.6).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub drop_ceilings: Vec<DropCeiling>,
    /// Coffrages et retombées du niveau (S04.6).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub boxings: Vec<Boxing>,
    /// Équipements de chauffage et de ventilation du niveau (S19.1).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hvac: Vec<HvacEquipment>,
}

/// Morceau d'une zone de revêtement sur une face de mur (S03.9/REQ-02).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ZoneSegment {
    pub wall_id: ProjectId,
    /// Face revêtue, dans le sens du tracé.
    pub side: WallSide,
    /// Début et fin en mm le long de la ligne tracée du mur, depuis son départ (hors face :
    /// `zone_out_of_wall`).
    pub start: f64,
    pub end: f64,
}

/// Zone de revêtement mural (S03.9) : un matériau posé par-dessus la finition du mur, entre deux
/// hauteurs, sur un ou plusieurs murs contigus.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WallFinishZone {
    /// Identifiant stable (UUID v7).
    pub id: ProjectId,
    #[schemars(length(min = 1))]
    pub segments: Vec<ZoneSegment>,
    /// Hauteur basse en mm depuis le plancher fini.
    pub bottom: f64,
    /// Hauteur haute en mm depuis le plancher fini.
    pub top: f64,
    /// Matériau posé (liste des matériaux).
    pub material_id: String,
}

/// Épaisseur par défaut d'un faux plafond (plaque et ossature), en mm.
pub const DEFAULT_DROP_CEILING_THICKNESS: f64 = 50.0;

/// Faux plafond (S04.6/REQ-01) : surface horizontale suspendue à `height` au-dessus du plancher
/// fini, sur une pièce (contour suivi) ou un contour libre.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DropCeiling {
    /// Identifiant stable (UUID v7).
    pub id: ProjectId,
    /// Pièce couverte : le contour suit la pièce tant qu'elle existe.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room_id: Option<ProjectId>,
    /// Contour couvert (anneaux remplis pair-impair), en mm dans le repère du niveau ; pour une
    /// pièce, copie de son contour à la dernière modification.
    pub polygon: Vec<Vec<[f64; 2]>>,
    /// Hauteur de la sous-face en mm depuis le plancher fini (hauteur sous plafond de la zone).
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub height: f64,
    /// Épaisseur en mm (plaque et ossature).
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub thickness: f64,
    /// Matériau de la sous-face (liste des matériaux) ; absent : plaque de plâtre.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub type_id: Option<String>,
    /// Épaisseur en mm d'isolant (laine minérale) posé sur le faux plafond (#696) ; 0 : aucun.
    #[serde(default, skip_serializing_if = "is_zero")]
    #[schemars(range(min = 0.0))]
    pub insulation: f64,
}

/// Appui d'un coffrage (S04.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BoxingAgainst {
    /// Dans l'angle d'un mur et du plafond : le tracé suit la face du mur, le coffrage est à sa
    /// gauche ; deux faces vues (dessous et côté).
    Wall,
    /// Sous le plafond, centré sur le tracé (retombée) ; trois faces vues.
    Ceiling,
}

/// Coffrage ou retombée de plafond (S04.6/REQ-03, REQ-04) : section rectangulaire `width` ×
/// `height` filée le long d'un tracé, sous le plafond porteur.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Boxing {
    /// Identifiant stable (UUID v7).
    pub id: ProjectId,
    /// Tracé en mm dans le repère du niveau (au moins deux points).
    #[schemars(length(min = 2))]
    pub points: Vec<[f64; 2]>,
    /// Largeur de la section en mm (en plan).
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub width: f64,
    /// Hauteur de la section en mm (retombée sous le plafond).
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub height: f64,
    pub against: BoxingAgainst,
}

impl Boxing {
    /// Longueur du tracé en mm.
    pub fn length(&self) -> f64 {
        self.points
            .windows(2)
            .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
            .sum()
    }

    /// Développé des faces vues de la section, en mm : dessous et côté(s).
    pub fn face_width(&self) -> f64 {
        match self.against {
            BoxingAgainst::Wall => self.width + self.height,
            BoxingAgainst::Ceiling => self.width + 2.0 * self.height,
        }
    }

    /// Décalages `[o1, o2]` de la section à gauche du tracé (normale gauche), en mm.
    pub fn band(&self) -> [f64; 2] {
        match self.against {
            BoxingAgainst::Wall => [0.0, self.width],
            BoxingAgainst::Ceiling => [-self.width / 2.0, self.width / 2.0],
        }
    }
}

/// Motif de pose d'un calepinage (S04.5).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LayoutPattern {
    /// Pose droite, joints alignés.
    #[default]
    Straight,
    /// Rangées décalées d'une fraction de la longueur du carreau (`offset_ratio`).
    Offset,
    /// Pose droite tournée de 45° en plus de l'angle de pose.
    Diagonal,
    /// Chevrons à angle droit : lames alternées dans les deux sens.
    Herringbone,
}

/// Calepinage du sol d'une pièce (S04.5) : format et joint, motif, origine et angle de pose.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FloorLayout {
    pub id: ProjectId,
    /// Pièce calepinée.
    pub room_id: ProjectId,
    /// Matériau posé (carrelage, parquet).
    pub material_id: String,
    /// Longueur et largeur d'un élément en mm.
    pub tile: [f64; 2],
    /// Largeur du joint en mm.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub joint: f64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub pattern: LayoutPattern,
    /// Décalage des rangées en fraction de la longueur (pose décalée), 0,5 par défaut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset_ratio: Option<f64>,
    /// Coin d'un élément, en mm dans le repère du niveau ; absent : un élément centré sur la
    /// pièce.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<[f64; 2]>,
    /// Angle de pose en degrés, sens trigonométrique.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub angle_deg: f64,
    /// Réemploi des chutes pour les coupes suivantes.
    #[serde(default, skip_serializing_if = "is_default")]
    pub reuse_offcuts: bool,
    /// Largeur sous laquelle une coupe est signalée, en mm (50 par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_cut: Option<f64>,
}

/// Largeur minimale d'une coupe de calepinage par défaut, en mm (S04.5/REQ-08).
pub const DEFAULT_MIN_CUT: f64 = 50.0;

/// Forme d'une toiture simple (S15.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RoofShape {
    /// Deux pans, faîtage dans la longueur, murs pignons aux deux bouts.
    Gable,
    /// Quatre pans (croupes aux deux bouts), sans pignon.
    Hip,
    /// Une seule pente, sur le vrai contour des murs : appentis, garage accolé (S15.15).
    Shed,
}

/// Sens de la pente d'un toit d'annexe à une pente (S15.15).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum RoofFall {
    /// L'eau s'éloigne de la maison : le toit est haut contre elle.
    #[default]
    Outward,
    /// L'eau coule vers la maison : la façade est plus haute que le raccord.
    Inward,
}

/// Toiture simple d'un niveau (S15.4) : elle couvre le contour extérieur des murs du niveau
/// (ou son rectangle englobant orienté s'il n'est pas rectangulaire). Longueurs en mm.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Roof {
    /// Identifiant stable (UUID v7).
    pub id: ProjectId,
    pub shape: RoofShape,
    /// Pente de chaque pan, en degrés.
    #[schemars(range(min = 1.0, max = 80.0))]
    pub pitch_deg: f64,
    /// Direction du faîtage en degrés (trigonométrique depuis +x) ; absente : parallèle au plus
    /// grand côté.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ridge_direction_deg: Option<f64>,
    /// Débord d'égout : avancée des pans au-delà de la face extérieure des murs, à l'horizontale.
    #[schemars(range(min = 0.0))]
    pub eave_overhang: f64,
    /// Débord de rive : avancée des pans au-delà des pignons (deux pans seulement).
    #[schemars(range(min = 0.0))]
    pub verge_overhang: f64,
    /// Épaisseur du complexe de toiture, perpendiculaire au pan.
    #[schemars(range(min = 1.0))]
    pub thickness: f64,
    /// Hauteur de la sous-face des pans au droit de la face extérieure des murs, depuis le dessus
    /// du plancher du niveau ; absente : hauteur du plus haut mur extérieur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_height: Option<f64>,
    /// Murs du bâtiment couvert, retenus à la pose pour que la toiture le garde ; vide (projets
    /// d'avant) : tous les murs extérieurs du niveau.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub walls: Vec<ProjectId>,
    /// Point du bâtiment couvert, en plan, retenu quand ses murs ne le ferment plus : s'ils sont
    /// supprimés, la toiture n'est plus dessinée et attend une maison refermée à cet endroit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<[f64; 2]>,
    /// Pièces couvertes par un toit d'annexe (S15.15) : le toit s'arrête contre le reste du niveau.
    /// Vide : la toiture couvre le bâtiment de `walls`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rooms: Vec<ProjectId>,
    /// Sens de la pente d'un toit d'annexe à une pente (`shape: "shed"`).
    #[serde(default, skip_serializing_if = "is_default")]
    pub fall: RoofFall,
    /// Réglages par côté (S15.1) : présents, la toiture suit le vrai contour des murs (plan en L,
    /// en T…) au lieu de son rectangle englobant, un côté par entrée, dans l'ordre du contour
    /// (sens trigonométrique, depuis le sommet le plus bas puis le plus à gauche).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edges: Vec<RoofEdge>,
    /// Lucarnes (S15.1).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dormers: Vec<Dormer>,
    /// Fenêtres de toit (S15.1).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub windows: Vec<RoofWindow>,
    /// Charpente (S15.2) : paramètres seuls, pièces calculées à la lecture.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub framing: Option<Framing>,
}

/// Mur attaché à une toiture (S03.10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RoofAttachment {
    pub wall_id: ProjectId,
    /// Toiture suivie (sur ce niveau ou un autre).
    pub roof_id: ProjectId,
}

/// Type d'un côté de toiture (S15.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RoofEdgeKind {
    /// Égout : le pan monte depuis ce côté.
    Eave,
    /// Pignon : le mur monte jusqu'au rampant, pas de pan.
    Gable,
    /// Croupe : pan d'about, comme un égout sur un petit côté.
    Hip,
}

/// Réglages d'un côté de toiture et de son pan (S15.1) ; absent : valeur de la toiture.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RoofEdge {
    pub kind: RoofEdgeKind,
    /// Pente du pan, en degrés.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slope_deg: Option<f64>,
    /// Débord d'égout du pan, en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eave_overhang: Option<f64>,
    /// Débord de rive du pan au-delà des pignons voisins, en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verge_overhang: Option<f64>,
}

/// Forme d'une lucarne (S15.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DormerKind {
    /// Jacobine : toit à deux pans, faîtage perpendiculaire à l'égout, pignon en façade.
    Gable,
    /// Rampante : toit à un pan dans le sens du pan, moins pentu.
    Shed,
    /// Chien-assis : toit à un pan en pente inverse de celle du toit.
    Reverse,
    /// Capucine : toit à trois pans, une croupe au-dessus de la façade (S15.7).
    Hip,
    /// Normande : deux versants et une demi-croupe qui déborde de la façade (S15.11).
    HalfHip,
    /// Trapèze : toit à un pan entre deux joues inclinées, couvertes comme lui (S15.11).
    Trapezoid,
    /// À fronton : façade maçonnée qui monte plus haut que ses deux versants (S15.11).
    Pediment,
    /// Bombée : toit en arc de cercle au-dessus d'une façade verticale (S15.12).
    Arched,
    /// Œil-de-bœuf : baie ronde ou ovale, aux dimensions de la lucarne (S15.12).
    Oculus,
    /// Outeau : petite ouverture triangulaire sans vitrage, sous deux versants (S15.12).
    Vent,
}

/// Fronton d'une lucarne (S15.11).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PedimentShape {
    /// Triangulaire.
    #[default]
    Triangular,
    /// Cintré : en arc de cercle.
    Segmental,
}

/// Pose d'une lucarne (S15.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DormerPlacement {
    /// Posée sur le pan, à sa position.
    #[default]
    Roof,
    /// Pendante : façade au nu extérieur du mur de façade, qui monte jusqu'à elle.
    Hanging,
    /// Rentrante : terrasse creusée dans le pan, façade au fond (S15.13). La forme et la hauteur
    /// de la lucarne sont sans effet.
    Recessed,
}

/// Terrasse d'une lucarne rentrante (S15.13) : elle part de la position de la lucarne, côté
/// égout, et monte vers le haut du pan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Recess {
    /// Profondeur en plan, en mm.
    #[schemars(range(min = 1.0))]
    pub depth: f64,
    /// Dessus du sol au-dessus du plancher du niveau, en mm.
    #[serde(default, skip_serializing_if = "is_default")]
    pub floor: f64,
    /// Hauteur du garde-corps au-dessus du sol, en mm ; absente : pas de garde-corps.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1.0))]
    pub guard_height: Option<f64>,
    /// Baie de la façade du fond, au milieu ; absente : un vitrage simple.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bay: Option<RecessBay>,
}

/// Baie de la façade du fond d'une lucarne rentrante, en mm (S15.13).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RecessBay {
    #[schemars(range(min = 1.0))]
    pub width: f64,
    #[schemars(range(min = 1.0))]
    pub height: f64,
    /// Allège depuis le sol de la terrasse ; 0 pour une porte-fenêtre.
    #[serde(default, skip_serializing_if = "is_default")]
    #[schemars(range(min = 0.0))]
    pub sill: f64,
}

/// Lucarne (S15.1) : façade verticale parallèle à l'égout du pan, posée sur le pan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Dormer {
    pub id: ProjectId,
    /// Pan percé : rang du côté de la toiture qui le porte.
    pub plane: u32,
    pub kind: DormerKind,
    /// Milieu du pied de la façade, en plan `[x, y]` (mm).
    pub position: [f64; 2],
    /// Largeur de la façade, en mm.
    #[schemars(range(min = 1.0))]
    pub width: f64,
    /// Hauteur de la façade au-dessus du pan, en mm.
    #[schemars(range(min = 1.0))]
    pub height: f64,
    /// Hauteur pas saisie : pendante, la lucarne monte juste au-dessus de sa fenêtre et la suit.
    #[serde(default, skip_serializing_if = "is_default")]
    pub height_follows_bay: bool,
    /// Pente du toit de la lucarne, en degrés ; absente : 45° (jacobine, capucine, normande), 30°
    /// (à fronton), un tiers de celle du pan (rampante, trapèze), 15° (chien-assis). Sans objet pour les autres formes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slope_deg: Option<f64>,
    /// Sur le pan, pendante (S15.6) ou rentrante (S15.13).
    #[serde(default, skip_serializing_if = "is_default")]
    pub placement: DormerPlacement,
    /// Baie du mur créée avec la lucarne pendante (S15.6) : elle la suit et disparaît avec elle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opening_id: Option<ProjectId>,
    /// Débord du toit d'une normande devant sa façade, en mm (S15.11) ; absent : 300.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub front_overhang: Option<f64>,
    /// Forme du fronton (S15.11) ; absente : triangulaire.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pediment: Option<PedimentShape>,
    /// Flèche du toit d'une lucarne bombée, en mm (S15.12) ; absente : un quart de la largeur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub rise: Option<f64>,
    /// Terrasse d'une lucarne rentrante (S15.13).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recess: Option<Recess>,
    /// Épaisseur des joues, en mm, prise vers l'intérieur de la lucarne (#761) ; absente : une
    /// surface sans épaisseur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1.0, max = 1000.0))]
    pub cheek_thickness: Option<f64>,
    /// Épaisseur de la façade, en mm, prise vers l'intérieur (#761) ; absente : une surface.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1.0, max = 1000.0))]
    pub front_thickness: Option<f64>,
    /// Épaisseur du petit toit, en mm, perpendiculaire à ses pans (#761) ; absente : une surface.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1.0, max = 1000.0))]
    pub roof_thickness: Option<f64>,
}

/// Ouverture d'une fenêtre de toit (S15.8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RoofWindowOperation {
    /// Fixe : ne s'ouvre pas.
    #[default]
    Fixed,
    /// À rotation : l'ouvrant tourne autour de son axe à mi-hauteur.
    Pivot,
    /// À projection : l'ouvrant tourne autour de son bord haut.
    TopHung,
    /// Verrière : un seul vitrage fixe, en travées séparées par des montants (S15.14).
    GlazedRoof,
    /// Fenêtre balcon : partie haute à projection, partie basse relevée en garde-corps (S15.14).
    Balcony,
}

/// Fenêtre de toit (S15.1) : châssis dans le plan du pan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RoofWindow {
    pub id: ProjectId,
    /// Pan percé : rang du côté de la toiture qui le porte.
    pub plane: u32,
    /// Centre de la fenêtre, en plan `[x, y]` (mm).
    pub position: [f64; 2],
    /// Largeur le long de l'égout, en mm.
    #[schemars(range(min = 1.0))]
    pub width: f64,
    /// Hauteur dans la pente, en mm.
    #[schemars(range(min = 1.0))]
    pub height: f64,
    /// Façon de s'ouvrir (S15.8).
    #[serde(default, skip_serializing_if = "is_default")]
    pub operation: RoofWindowOperation,
    /// Angle de l'ouvrant dessiné ouvert, en degrés ; absent : fermé (S15.8).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0, max = 45.0))]
    pub open_deg: Option<f64>,
    /// Fenêtres identiques groupées autour de `position` ; absent : une seule (S15.9). Pour une
    /// verrière, les colonnes sont ses travées.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grid: Option<RoofWindowGrid>,
    /// Largeur des montants d'une verrière, en mm (S15.14) ; absente : 50.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1.0))]
    pub mullion: Option<f64>,
}

/// Groupe de fenêtres de toit identiques et alignées (S15.9).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RoofWindowGrid {
    /// Fenêtres côte à côte, le long de l'égout.
    #[schemars(range(min = 1, max = 10))]
    pub columns: u32,
    /// Fenêtres superposées, dans la pente.
    #[schemars(range(min = 1, max = 10))]
    pub rows: u32,
    /// Écart entre deux cadres, mesuré dans le plan du pan, en mm.
    #[schemars(range(min = 0.0, max = 10000.0))]
    pub gap: f64,
}

/// Système de charpente (S15.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FramingSystem {
    /// Traditionnelle : sablières, faîtière, pannes intermédiaires, chevrons.
    Traditional,
    /// Fermettes industrielles en W.
    Trusses,
}

/// Section d'une pièce de bois, en mm : largeur (épaisseur vue de dessus) et hauteur.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TimberSection {
    #[schemars(range(min = 1.0))]
    pub width: f64,
    #[schemars(range(min = 1.0))]
    pub height: f64,
}

/// Sections saisies par type de pièce (S15.2) ; absente : section par défaut du logiciel (non
/// dimensionnée).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FramingSections {
    /// Sablière.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall_plate: Option<TimberSection>,
    /// Faîtière.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ridge: Option<TimberSection>,
    /// Panne intermédiaire.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purlin: Option<TimberSection>,
    /// Chevron.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rafter: Option<TimberSection>,
    /// Arêtier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hip: Option<TimberSection>,
    /// Noue.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valley: Option<TimberSection>,
    /// Chevêtre.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trimmer: Option<TimberSection>,
    /// Arbalétrier de fermette.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_chord: Option<TimberSection>,
    /// Entrait de fermette.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bottom_chord: Option<TimberSection>,
    /// Diagonale de fermette.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub web: Option<TimberSection>,
}

/// Charpente d'une toiture (S15.2). Aucune section n'est dimensionnée par le logiciel : elles
/// doivent être validées par un professionnel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Framing {
    /// Identifiant stable (UUID v7).
    pub id: ProjectId,
    pub system: FramingSystem,
    /// Entraxe des chevrons ou des fermettes, en mm.
    #[schemars(range(min = 1.0))]
    pub spacing: f64,
    /// Portée horizontale maximale des chevrons entre deux appuis (sablière, pannes, faîtière),
    /// en mm ; absente : 3 000.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purlin_span: Option<f64>,
    #[serde(default)]
    pub sections: FramingSections,
}

/// Forme de métré (S17.2) : polygone fermé (surface en m²) ou polyligne ouverte (longueur en ml,
/// et surface verticale si une hauteur est donnée). La pièce qui la contient est retrouvée à
/// chaque calcul.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TakeoffShape {
    /// Identifiant stable (UUID v7).
    pub id: ProjectId,
    /// Nom de l'ouvrage (ex. `Ragréage`).
    #[schemars(length(min = 1))]
    pub name: String,
    /// Catégorie d'ouvrage du moteur de métrés (ex. `floor_covering`) ou catégorie libre.
    #[schemars(length(min = 1))]
    pub category: String,
    /// Lot de travaux ; absent : celui de la règle de la catégorie, sinon `other`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trade: Option<String>,
    /// Sommets en mm dans le repère du niveau, sans répéter le premier pour un polygone.
    #[schemars(length(min = 2))]
    pub points: Vec<[f64; 2]>,
    /// Polygone fermé (surface) ; sinon polyligne (longueur).
    #[serde(default, skip_serializing_if = "is_default")]
    pub closed: bool,
    /// Hauteur d'une longueur, en mm : donne aussi la surface verticale (saignée, soubassement).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub height: Option<f64>,
    /// Lot du projet (S05.5) ; absent : celui de la pièce qui contient la forme.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lot_id: Option<ProjectId>,
    /// Phase de l'ouvrage (E16) ; absente : sans phase.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<PhaseState>,
}

fn default_true() -> bool {
    true
}

fn is_true(v: &bool) -> bool {
    *v
}

/// Calque de fond d'un niveau (S12.1) : image ou page de PDF stockée dans les ressources du
/// projet, posée dans le plan par une similitude (échelle, rotation, translation).
///
/// Un point `(u, v)` de l'image, en pixels (u vers la droite, v vers le bas, origine au coin
/// haut gauche), est au point du projet `offset + mm_per_px · R(rotation_deg) · (u, −v)`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Underlay {
    /// Identifiant stable (UUID v7).
    pub id: ProjectId,
    /// Nom affiché (nom du fichier d'origine).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Ressource du projet (empreinte SHA-256) : image PNG, JPEG, WebP ou document PDF.
    pub asset_id: String,
    /// Page du PDF, à partir de 1 ; absent pour une image.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1))]
    pub page: Option<u32>,
    /// Largeur de l'image en pixels (page de PDF : à 150 points par pouce).
    #[schemars(range(min = 1))]
    pub width_px: u32,
    /// Hauteur de l'image en pixels.
    #[schemars(range(min = 1))]
    pub height_px: u32,
    /// Échelle : millimètres du projet par pixel de l'image.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub mm_per_px: f64,
    /// Rotation en degrés, sens trigonométrique.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub rotation_deg: f64,
    /// Position du coin haut gauche de l'image dans le projet, en mm.
    pub offset: [f64; 2],
    /// Opacité d'affichage, de 0 (invisible) à 1 (opaque).
    #[schemars(range(min = 0.0, max = 1.0))]
    pub opacity: f64,
    /// Verrouillé : ni calage ni déplacement.
    #[serde(default, skip_serializing_if = "is_default")]
    pub locked: bool,
    /// Affiché dans les vues.
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub visible: bool,
    /// Traits de la page de PDF vectorielle (option d'import), en pixels de l'image : segments
    /// `[[u1, v1], [u2, v2]]` accrochables (S12.1/REQ-12).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<[[f64; 2]; 2]>,
    /// Fond vectoriel importé d'un DXF (S12.4) : ses calques et leurs traits, en pixels de
    /// l'image (un pixel = un millimètre du dessin). Absent pour une image ou un PDF.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vector: Option<VectorUnderlay>,
    /// Calé à l'échelle (S13.1) : par `underlay.calibrate`, par une échelle donnée à l'import ou
    /// à la mise à jour, ou fond vectoriel DXF (mis à l'échelle par ses unités). Un fond non calé
    /// ne se décalque pas.
    #[serde(default, skip_serializing_if = "is_default")]
    pub calibrated: bool,
}

/// Contenu d'un fond vectoriel (S12.4/REQ-06).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct VectorUnderlay {
    /// Millimètres par unité du fichier appliqués à l'import (`$INSUNITS` ou unité imposée).
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub mm_per_unit: f64,
    /// Calques du fichier, dans leur ordre (REQ-08).
    pub layers: Vec<VectorLayer>,
}

/// Calque d'un fond vectoriel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct VectorLayer {
    /// Nom du calque dans le fichier.
    pub name: String,
    /// Affiché (masquable un à un, REQ-08).
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub visible: bool,
    /// Couleur `#rrggbb` du calque dans le fichier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// Traits du calque, en pixels de l'image du fond.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub paths: Vec<VectorPath>,
}

/// Trait d'un fond vectoriel : polyligne, fermée ou non.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct VectorPath {
    pub points: Vec<[f64; 2]>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub closed: bool,
}

impl Underlay {
    /// Calé à l'échelle : calage explicite ou fond vectoriel (S13.1/REQ-10).
    pub fn is_calibrated(&self) -> bool {
        self.calibrated || self.vector.is_some()
    }

    /// Point du projet (mm) du pixel `px = [u, v]` de l'image.
    pub fn to_project(&self, px: [f64; 2]) -> [f64; 2] {
        let (s, c) = self.rotation_deg.to_radians().sin_cos();
        let (x, y) = (px[0] * self.mm_per_px, -px[1] * self.mm_per_px);
        [
            self.offset[0] + c * x - s * y,
            self.offset[1] + s * x + c * y,
        ]
    }

    /// Pixel `[u, v]` de l'image au point `at` du projet (mm) : inverse de [`Self::to_project`].
    pub fn to_px(&self, at: [f64; 2]) -> [f64; 2] {
        let (s, c) = self.rotation_deg.to_radians().sin_cos();
        let (x, y) = (at[0] - self.offset[0], at[1] - self.offset[1]);
        [
            (c * x + s * y) / self.mm_per_px,
            (s * x - c * y) / self.mm_per_px,
        ]
    }

    /// Le point `at` du projet (mm) est sur l'image.
    pub fn covers(&self, at: [f64; 2]) -> bool {
        let [u, v] = self.to_px(at);
        (0.0..=f64::from(self.width_px)).contains(&u)
            && (0.0..=f64::from(self.height_px)).contains(&v)
    }

    /// Coins de l'image dans le projet : haut gauche, haut droit, bas droit, bas gauche.
    pub fn corners(&self) -> [[f64; 2]; 4] {
        let (w, h) = (f64::from(self.width_px), f64::from(self.height_px));
        [
            self.to_project([0.0, 0.0]),
            self.to_project([w, 0.0]),
            self.to_project([w, h]),
            self.to_project([0.0, h]),
        ]
    }

    /// Emprise dans le projet `[xmin, ymin, xmax, ymax]`, en mm.
    pub fn bbox(&self) -> [f64; 4] {
        let c = self.corners();
        let mut b = [c[0][0], c[0][1], c[0][0], c[0][1]];
        for p in &c[1..] {
            b = [
                b[0].min(p[0]),
                b[1].min(p[1]),
                b[2].max(p[0]),
                b[3].max(p[1]),
            ];
        }
        b
    }
}

/// Forme d'escalier (S04.3/REQ-02). Gauche ou droite : sens du virage en montant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum StairShape {
    /// Droit, une seule volée.
    Straight,
    /// Quart tournant à gauche (virage de 90° balancé).
    QuarterLeft,
    /// Quart tournant à droite.
    QuarterRight,
    /// Demi-tour (virage de 180° balancé, vers la gauche ; le miroir s'obtient en retournant
    /// la direction).
    Half,
}

/// Escalier paramétrique entre deux niveaux (S04.3). Seuls les paramètres sont enregistrés :
/// hauteur à monter, marches et contrôles se recalculent quand les niveaux bougent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Stair {
    /// Identifiant stable (UUID v7).
    pub id: ProjectId,
    /// Niveau d'arrivée.
    pub to_level_id: ProjectId,
    pub shape: StairShape,
    /// Milieu de la première contremarche (pied de l'escalier), en mm.
    pub origin: [f64; 2],
    /// Direction de montée de la première volée, en degrés (0 = +x, sens trigonométrique).
    pub direction_deg: f64,
    /// Largeur de l'escalier, limons compris, en mm.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub width: f64,
    /// Nombre de hauteurs de marche imposé ; absent : choisi au plus près de la hauteur visée.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 2))]
    pub risers: Option<u32>,
    /// Giron imposé en mm ; absent : déduit de la loi de Blondel (et de `max_run`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub going: Option<f64>,
    /// Épaisseur des limons en mm.
    #[serde(default, skip_serializing_if = "is_default")]
    #[schemars(range(min = 0.0))]
    pub stringer: f64,
    /// Longueur de reculement disponible en mm (place au sol dans le sens de montée).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub max_run: Option<f64>,
}

/// Usage d'une trémie (S04.2/REQ-03).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SlabOpeningUsage {
    /// Trémie d'escalier.
    Stairs,
    /// Gaine technique.
    Shaft,
    /// Conduit de fumée.
    Flue,
    /// Vide sur le niveau inférieur (mezzanine, double hauteur).
    Void,
}

/// Garde-corps simple le long de côtés d'une trémie (S04.2/REQ-06), en attendant S03.8.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Guard {
    /// Côtés protégés : le côté `i` va du sommet `i` au sommet `i + 1`.
    #[schemars(length(min = 1))]
    pub sides: Vec<usize>,
    /// Hauteur en mm, prise dans le référentiel de règles à la pose (REQ-07).
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub height: f64,
}

/// Type de garde-corps (S03.8/REQ-07).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RailingKind {
    /// Garde-corps : protège d'une chute, contrôlé par les règles du référentiel.
    Guard,
    /// Rampe d'escalier : suit la volée ; vides contrôlés.
    Handrail,
    /// Clôture posée sur le terrain, hors contrôle de garde-corps.
    Fence,
}

/// Remplissage entre poteaux (S03.8/REQ-02).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum InfillKind {
    /// Barreaux verticaux.
    Balusters,
    /// Lisses horizontales.
    Rails,
    /// Panneau plein (verre, tôle, bois).
    Panel,
}

/// Remplissage : un espacement maximal ou un nombre d'éléments, jamais les deux (REQ-03, REQ-04).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RailingInfill {
    #[serde(rename = "type")]
    pub kind: InfillKind,
    /// Entraxe maximal des barreaux (ou des lisses) en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub spacing: Option<f64>,
    /// Nombre de barreaux (ou de lisses) imposé, répartis à espacement égal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1))]
    pub count: Option<u32>,
    /// Section d'un barreau ou d'une lisse en mm ; absente : 20 mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub bar: Option<f64>,
}

/// Garde-corps, rampe ou clôture le long d'un tracé (S03.8).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Railing {
    /// Identifiant stable (UUID v7).
    pub id: ProjectId,
    /// Tracé `[[x, y]…]` en mm dans le repère du niveau, au moins deux points.
    #[schemars(length(min = 2))]
    pub points: Vec<[f64; 2]>,
    pub kind: RailingKind,
    /// Hauteur en mm, du sol (ou du nez de marche) au-dessus de la main courante.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub height: f64,
    pub infill: RailingInfill,
    /// Entraxe maximal des poteaux en mm ; absent : poteaux aux sommets du tracé seulement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub post_spacing: Option<f64>,
    /// Escalier porteur (REQ-05) : la main courante suit la pente de sa volée.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host_id: Option<ProjectId>,
}

/// Trémie : ouverture dans les planchers d'un niveau (S04.2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SlabOpening {
    /// Identifiant stable (UUID v7).
    pub id: ProjectId,
    /// Contour `[[x, y]…]` en mm dans le repère du niveau.
    #[schemars(length(min = 3))]
    pub polygon: Vec<[f64; 2]>,
    pub usage: SlabOpeningUsage,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guard: Option<Guard>,
}

/// Type d'appareil électrique (S08.1/REQ-02, REQ-03) ; libellés traduits par
/// `elec-kind-<type>`, hauteur par défaut et pose (murale ou au plafond) dans le catalogue
/// `data/elec/devices.json`.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum ElecKind {
    /// Prise de courant 16 A.
    Socket,
    /// Prise commandée (par un interrupteur).
    SwitchedSocket,
    /// Prise 32 A.
    Socket32a,
    /// Interrupteur simple.
    Switch,
    /// Va-et-vient.
    TwoWaySwitch,
    /// Bouton-poussoir.
    PushButton,
    /// Point lumineux au plafond.
    CeilingLight,
    /// Applique murale.
    WallLight,
    /// Sortie de câble.
    CableOutlet,
    /// Prise de communication RJ45.
    Rj45,
    /// Détecteur de fumée.
    SmokeDetector,
    /// Point spécialisé plaque de cuisson.
    Hob,
    /// Point spécialisé four.
    Oven,
    /// Point spécialisé lave-linge.
    WashingMachine,
    /// Point spécialisé lave-vaisselle.
    Dishwasher,
    /// Point spécialisé sèche-linge.
    Dryer,
    /// Point spécialisé chauffe-eau.
    WaterHeater,
    /// Borne ou prise de recharge de véhicule électrique.
    EvCharger,
    /// Interrupteur double allumage (deux circuits d'éclairage depuis un même boîtier).
    DoubleSwitch,
    /// Permutateur (troisième point de commande ou plus d'un va-et-vient).
    IntermediateSwitch,
    /// Interrupteur à voyant lumineux.
    PilotLightSwitch,
    /// Interrupteur variateur.
    Dimmer,
    /// Commande de volet roulant (montée, arrêt, descente).
    ShutterControl,
    /// Spot encastré ou projecteur.
    Spotlight,
    /// Réglette ou tube lumineux (éclairage linéaire).
    BattenLight,
    /// Luminaire étanche.
    WaterproofLight,
    /// Prise étanche (à clapet).
    WaterproofSocket,
    /// Prise TV / antenne (coaxiale).
    TvSocket,
    /// Prise chargeur USB.
    UsbSocket,
    /// Sortie de câble chauffage (radiateur électrique à fil pilote).
    HeatingOutlet,
    /// Tableau électrique général (gaine technique logement).
    DistributionBoard,
    /// Coffret de communication.
    CommunicationBox,
    /// Boîte de dérivation ou de connexion.
    JunctionBox,
    /// Bouche ou groupe de ventilation mécanique contrôlée.
    Ventilation,
    /// Prise de terre (mise à la terre de l'installation).
    EarthElectrode,
}

impl ElecKind {
    /// Tous les types, dans l'ordre de la palette (celui de la légende française : commandes,
    /// éclairage, prises et courant faible, circuits spécialisés, distribution et sécurité).
    pub const ALL: [ElecKind; 35] = [
        Self::Switch,
        Self::DoubleSwitch,
        Self::TwoWaySwitch,
        Self::IntermediateSwitch,
        Self::PilotLightSwitch,
        Self::PushButton,
        Self::Dimmer,
        Self::ShutterControl,
        Self::CeilingLight,
        Self::WallLight,
        Self::Spotlight,
        Self::BattenLight,
        Self::WaterproofLight,
        Self::Socket,
        Self::SwitchedSocket,
        Self::WaterproofSocket,
        Self::Rj45,
        Self::TvSocket,
        Self::UsbSocket,
        Self::CableOutlet,
        Self::Socket32a,
        Self::Hob,
        Self::Oven,
        Self::WashingMachine,
        Self::Dishwasher,
        Self::Dryer,
        Self::WaterHeater,
        Self::HeatingOutlet,
        Self::EvCharger,
        Self::DistributionBoard,
        Self::CommunicationBox,
        Self::JunctionBox,
        Self::Ventilation,
        Self::SmokeDetector,
        Self::EarthElectrode,
    ];
}

/// Accroche d'un appareil mural (S08.1/REQ-04) ou d'un objet de bibliothèque mural (S14.4) à une
/// face de mur : il suit le mur quand il bouge (REQ-09).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ElecAnchor {
    pub wall_id: ProjectId,
    /// Distance le long du tracé du mur depuis son extrémité de départ, en mm.
    pub offset: f64,
    /// Face du mur portant l'appareil (gauche ou droite du tracé) ; l'appareil regarde du côté
    /// de cette face.
    pub side: WallSide,
}

fn is_one(v: &u32) -> bool {
    *v == 1
}

fn one() -> u32 {
    1
}

/// Tableau électrique (S08.3) : position en plan, gaine technique, rangées, équipements et
/// circuits.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ElecPanel {
    /// Identifiant stable (UUID v7) ; il sert aussi d'identifiant de vue au schéma unifilaire.
    pub id: ProjectId,
    /// Nom affiché (ex. `Tableau principal`).
    #[schemars(length(min = 1))]
    pub name: String,
    /// Niveau où le tableau est posé.
    pub level_id: ProjectId,
    /// Position en plan, en mm dans le repère du niveau.
    pub point: [f64; 2],
    /// Nombre de rangées de modules.
    #[schemars(range(min = 1))]
    pub rows: u32,
    /// Tableau dans une gaine technique logement (GTL).
    #[serde(default, skip_serializing_if = "is_default")]
    pub gtl: bool,
    /// Équipements du tableau : interrupteurs différentiels, parafoudre, protection de recharge,
    /// contacteur jour/nuit, coffret de communication.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub equipment: Vec<PanelEquipment>,
    /// Circuits, dans l'ordre de création.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub circuits: Vec<ElecCircuit>,
    /// Numéros de circuit déjà donnés : le prochain circuit prend le suivant, et un numéro n'est
    /// jamais redonné après une suppression.
    #[serde(default, skip_serializing_if = "is_default")]
    pub circuit_counter: u32,
}

/// Sorte d'équipement d'un tableau (S08.3/REQ-05, REQ-06).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PanelEquipmentKind {
    /// Interrupteur différentiel : les circuits s'y rattachent.
    Rcd,
    /// Parafoudre.
    Surge,
    /// Protection d'un point de recharge de véhicule électrique.
    Ev,
    /// Contacteur jour/nuit (heures creuses).
    Contactor,
    /// Coffret de communication.
    Comm,
}

/// Type d'un interrupteur différentiel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum RcdType {
    #[serde(rename = "AC")]
    Ac,
    A,
    F,
}

/// Équipement d'un tableau.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PanelEquipment {
    /// Identifiant stable (UUID v7).
    pub id: ProjectId,
    pub kind: PanelEquipmentKind,
    /// Type d'un différentiel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rcd_type: Option<RcdType>,
    /// Sensibilité d'un différentiel, en mA.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1))]
    pub sensitivity_ma: Option<u32>,
    /// Calibre en A.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.1))]
    pub rating_a: Option<f64>,
    /// Repère libre.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// Usage d'un circuit (S08.3/REQ-02) : il choisit la section et le calibre proposés.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum CircuitUsage {
    Lighting,
    Sockets,
    /// Prises du plan de travail de la cuisine.
    WorktopSockets,
    /// Plaque de cuisson ou cuisinière.
    Cooking,
    Oven,
    WashingMachine,
    Dishwasher,
    Dryer,
    Freezer,
    WaterHeater,
    Heating,
    /// Recharge de véhicule électrique.
    EvCharging,
    Shutters,
    Ventilation,
    Other,
}

/// Circuit d'un tableau (S08.3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ElecCircuit {
    /// Identifiant stable (UUID v7).
    pub id: ProjectId,
    /// Numéro du circuit dans son tableau, à partir de 1, jamais redonné (REQ-08).
    #[schemars(range(min = 1))]
    pub number: u32,
    pub usage: CircuitUsage,
    /// Section des conducteurs en mm².
    #[schemars(range(min = 0.1))]
    pub section_mm2: f64,
    /// Calibre du disjoncteur en A.
    #[schemars(range(min = 0.1))]
    pub breaker_a: f64,
    /// Interrupteur différentiel du tableau qui protège le circuit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rcd_id: Option<ProjectId>,
    /// Appareils électriques rattachés (S08.1), sur n'importe quel niveau.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub devices: Vec<ProjectId>,
    /// Repère libre (ex. `Chambres`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// Liaison de commande (S08.2) : la commande `control_id` pilote l'appareil `target_id`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ElecLink {
    /// Identifiant stable (UUID v7).
    pub id: ProjectId,
    /// Appareil de commande (interrupteur, va-et-vient, permutateur, bouton-poussoir…).
    pub control_id: ProjectId,
    /// Appareil commandé (point lumineux, prise commandée).
    pub target_id: ProjectId,
}

/// Appareil électrique posé en plan (S08.1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ElecDevice {
    /// Identifiant stable (UUID v7).
    pub id: ProjectId,
    pub kind: ElecKind,
    /// Position en plan, en mm dans le repère du niveau : sur la face du mur pour un appareil
    /// accroché, recalculée quand le mur bouge.
    pub point: [f64; 2],
    /// Hauteur de pose en mm au-dessus du sol fini (axe de l'appareil). Au plafond : hauteur du
    /// plafond au point de l'appareil (pente d'un plafond rampant comprise) moins la suspension,
    /// recalculée quand le plafond ou l'appareil bouge.
    #[schemars(range(min = 0.0))]
    pub height: f64,
    /// Suspension d'un appareil au plafond (luminaire suspendu, tige) : décalage vers le bas
    /// depuis le plafond, en mm.
    #[serde(default, skip_serializing_if = "is_default")]
    #[schemars(range(min = 0.0))]
    pub suspension: f64,
    /// Nombre de postes d'un bloc (prises multiples sous un seul symbole, REQ-06).
    #[serde(default = "one", skip_serializing_if = "is_one")]
    #[schemars(range(min = 1))]
    pub quantity: u32,
    /// Orientation du symbole d'un appareil libre, en degrés (sens trigonométrique) ; un
    /// appareil accroché suit la face de son mur.
    #[serde(default, skip_serializing_if = "is_default")]
    pub rotation_deg: f64,
    /// Accroche au mur ; absente : appareil libre (plafond, ou mural loin de tout mur).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall: Option<ElecAnchor>,
}

/// Réseau d'un tronçon de plomberie (S09.2).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum PipeNetwork {
    /// Eau froide.
    Cold,
    /// Eau chaude.
    Hot,
    /// Évacuation des eaux usées et des eaux vannes.
    Waste,
}

/// Tronçon d'un réseau de plomberie (S09.2) : polyligne en 3D. Les raccordements aux appareils et
/// aux autres tronçons, le sens d'écoulement, les pentes et les traversées sont recalculés à la
/// lecture.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Pipe {
    /// Identifiant stable (UUID v7).
    pub id: ProjectId,
    pub network: PipeNetwork,
    /// Points du tracé `[x, y, z]` en mm : `x`, `y` dans le repère du niveau, `z` altitude de
    /// l'axe du tube au-dessus du dessus du plancher du niveau (négative en dessous).
    #[schemars(length(min = 2))]
    pub points: Vec<[f64; 3]>,
    /// Diamètre extérieur en mm ; absent : non précisé.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1.0))]
    pub diameter_mm: Option<f64>,
    /// Matériau (texte libre : `PVC`, `PER`, `multicouche`, `cuivre`…).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<String>,
}

/// Type d'équipement de chauffage ou de ventilation (S19.1/REQ-02).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum HvacKind {
    /// Radiateur (électrique ou à eau), sèche-serviettes.
    Radiator,
    /// Plancher chauffant : zone au sol.
    UnderfloorHeating,
    /// Unité intérieure de pompe à chaleur (murale, console ou module hydraulique).
    HeatPumpIndoor,
    /// Unité extérieure de pompe à chaleur.
    HeatPumpOutdoor,
    /// Chaudière.
    Boiler,
    /// Ballon d'eau chaude (chauffe-eau, ballon thermodynamique).
    WaterTank,
    /// Caisson de ventilation mécanique contrôlée.
    VentilationUnit,
    /// Bouche d'extraction d'air.
    ExtractVent,
    /// Entrée d'air (en menuiserie ou en mur).
    AirInlet,
}

/// Support d'un équipement (S19.1/REQ-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum HvacMount {
    /// Accroché à une face de mur (`wall`).
    Wall,
    /// Posé au sol.
    Floor,
    /// Fixé au plafond.
    Ceiling,
}

/// Équipement de chauffage ou de ventilation (S19.1) : position, taille, support et
/// caractéristiques. La pièce se déduit de la position à chaque lecture.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HvacEquipment {
    /// Identifiant stable (UUID v7).
    pub id: ProjectId,
    pub kind: HvacKind,
    pub mount: HvacMount,
    /// Centre de l'emprise en plan, en mm dans le repère du niveau (au mur : sur la face, au
    /// milieu du dos de l'équipement).
    pub point: [f64; 2],
    /// Orientation en degrés, sens trigonométrique : à 0°, le devant regarde vers +y ; un
    /// équipement accroché suit la face de son mur.
    #[serde(default, skip_serializing_if = "is_default")]
    pub rotation_deg: f64,
    /// Hauteur du dessous de l'équipement au-dessus du sol fini, en mm (au plafond : calculée
    /// depuis la hauteur sous plafond).
    #[serde(default, skip_serializing_if = "is_default")]
    #[schemars(range(min = 0.0))]
    pub elevation: f64,
    /// Largeur, profondeur et hauteur, en mm.
    pub size: [f64; 3],
    /// Accroche à une face de mur (support `wall`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall: Option<ElecAnchor>,
    /// Contour d'une zone de plancher chauffant, en mm.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub zone: Vec<[f64; 2]>,
    /// Puissance en W (émetteurs, générateurs).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub power_w: Option<f64>,
    /// Débit d'air en m³/h (ventilation).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub airflow_m3h: Option<f64>,
    /// Volume en litres (ballon).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub volume_l: Option<f64>,
}

/// Type d'un meuble de cuisine (S10.1).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum CabinetKind {
    /// Meuble bas à portes.
    Base,
    /// Meuble haut, fixé au mur.
    Wall,
    /// Colonne, du sol jusqu'en haut des meubles hauts.
    Tall,
    /// Meuble bas d'angle.
    Corner,
    /// Meuble bas sous évier.
    Sink,
    /// Meuble bas à tiroirs.
    Drawers,
    /// Fileur : bande de façade qui comble le reste d'un linéaire.
    Filler,
}

/// Type d'une façade de meuble (S10.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FrontKind {
    Door,
    Drawer,
}

/// Sens d'ouverture d'une façade, vu de face (S10.1) : porte à charnières à gauche ou à droite,
/// porte relevable, tiroir tiré.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FrontOpening {
    Left,
    Right,
    Up,
    Pull,
}

/// Façade d'un meuble (S10.1), de bas en haut puis de gauche à droite.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CabinetFront {
    pub kind: FrontKind,
    pub opening: FrontOpening,
}

/// Meuble de cuisine (S10.1) : caisson paramétrique. Repère local : origine au centre de
/// l'emprise, au sol ; +y = devant (façades).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Cabinet {
    /// Identifiant stable (UUID v7).
    pub id: ProjectId,
    pub kind: CabinetKind,
    /// Centre de l'emprise en plan, en mm dans le repère du niveau.
    pub point: [f64; 2],
    /// Orientation en degrés, sens trigonométrique : à 0°, le devant regarde vers +y.
    #[serde(default, skip_serializing_if = "is_default")]
    pub rotation_deg: f64,
    /// Largeur en mm.
    #[schemars(range(min = 1.0))]
    pub width: f64,
    /// Profondeur en mm.
    #[schemars(range(min = 1.0))]
    pub depth: f64,
    /// Hauteur en mm (socle compris pour un meuble posé au sol).
    #[schemars(range(min = 1.0))]
    pub height: f64,
    /// Hauteur du dessous du meuble au-dessus du sol fini, en mm (meuble haut).
    #[serde(default, skip_serializing_if = "is_default")]
    #[schemars(range(min = 0.0))]
    pub elevation: f64,
    /// Accroche du dos à une face de mur ; `offset` = milieu du meuble le long du tracé.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall: Option<ElecAnchor>,
    /// Façades.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fronts: Vec<CabinetFront>,
    /// Linéaire qui a posé le meuble (`kitchen.run.create`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_id: Option<ProjectId>,
    /// Style de cuisine (hauteurs et profondeurs par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
}

/// Type d'appareil électroménager (S10.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ApplianceKind {
    /// Plaque de cuisson.
    Hob,
    Oven,
    Microwave,
    /// Hotte.
    Hood,
    /// Réfrigérateur.
    Fridge,
    /// Congélateur.
    Freezer,
    /// Lave-vaisselle.
    Dishwasher,
    /// Évier.
    Sink,
}

/// Appareil électroménager (S10.3) : boîte paramétrique. Repère local : origine au centre de
/// l'emprise ; +y = devant. Encastré dans un meuble, il en suit la position ; posé sur un plan
/// de travail (plaque, évier), il est lié à sa découpe.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Appliance {
    /// Identifiant stable (UUID v7).
    pub id: ProjectId,
    pub kind: ApplianceKind,
    /// Centre de l'emprise en plan, en mm dans le repère du niveau.
    pub point: [f64; 2],
    /// Orientation en degrés : à 0°, le devant regarde vers +y.
    #[serde(default, skip_serializing_if = "is_default")]
    pub rotation_deg: f64,
    #[schemars(range(min = 1.0))]
    pub width: f64,
    #[schemars(range(min = 1.0))]
    pub depth: f64,
    #[schemars(range(min = 1.0))]
    pub height: f64,
    /// Hauteur du dessous au-dessus du sol fini, en mm.
    #[serde(default, skip_serializing_if = "is_default")]
    pub elevation: f64,
    /// Meuble hôte (encastrement).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host_cabinet_id: Option<ProjectId>,
    /// Plan de travail qui le porte.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktop_id: Option<ProjectId>,
    /// Découpe liée du plan de travail.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cutout_id: Option<ProjectId>,
    /// Puissance électrique en W (nomenclature de l'électroménager, S17.9).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub power_w: Option<f64>,
}

/// Plan de travail de cuisine (S10.2) : il couvre des meubles bas du niveau. Seuls ses réglages
/// sont enregistrés ; son contour (union des emprises des meubles couverts, débords compris, murs
/// déduits) et ses joints se calculent à la lecture, et suivent donc les meubles.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Worktop {
    /// Identifiant stable (UUID v7).
    pub id: ProjectId,
    /// Meubles bas couverts.
    pub cabinet_ids: Vec<ProjectId>,
    /// Épaisseur en mm.
    #[schemars(range(min = 1.0))]
    pub thickness: f64,
    /// Débord avant, au-delà des façades, en mm.
    #[serde(default, skip_serializing_if = "is_default")]
    #[schemars(range(min = 0.0))]
    pub front_overhang: f64,
    /// Débords latéraux aux extrémités libres (gauche, droite vues de face), en mm.
    #[serde(default, skip_serializing_if = "is_default")]
    pub side_overhangs: [f64; 2],
    /// Matériau (catalogue des plans de travail ou des matériaux).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material_id: Option<String>,
    /// Longueur maximale d'un morceau, en mm ; à défaut celle du matériau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1.0))]
    pub max_length: Option<f64>,
    /// Distance minimale entre une découpe et le bord, en mm ; à défaut celle du catalogue.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub min_cutout_edge: Option<f64>,
    /// Découpes (évier, plaque…).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cutouts: Vec<Cutout>,
    /// Crédence posée le long des bords du plan contre les murs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backsplash: Option<Backsplash>,
}

/// Type d'une découpe de plan de travail (S10.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CutoutKind {
    Sink,
    Hob,
    Other,
}

/// Découpe rectangulaire d'un plan de travail (S10.2) : `width` le long du plan, `depth` en
/// travers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Cutout {
    /// Identifiant stable (UUID v7).
    pub id: ProjectId,
    pub kind: CutoutKind,
    /// Centre en plan, en mm dans le repère du niveau.
    pub center: [f64; 2],
    #[schemars(range(min = 1.0))]
    pub width: f64,
    #[schemars(range(min = 1.0))]
    pub depth: f64,
    /// Orientation en degrés (celle du meuble sous la découpe à défaut).
    #[serde(default, skip_serializing_if = "is_default")]
    pub rotation_deg: f64,
}

/// Crédence d'un plan de travail (S10.2) : panneau contre les murs, du dessus du plan jusqu'à
/// `height` (à défaut jusqu'aux meubles hauts).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Backsplash {
    /// Identifiant stable (UUID v7).
    pub id: ProjectId,
    /// Hauteur en mm ; absente : jusqu'au dessous des meubles hauts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1.0))]
    pub height: Option<f64>,
    /// Épaisseur en mm.
    #[schemars(range(min = 1.0))]
    pub thickness: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material_id: Option<String>,
}

/// Objet de bibliothèque posé (S14.4) : un article du catalogue (`item_id`), à sa position, son
/// orientation et sa taille. Repère local de l'article : origine au centre de son emprise, au
/// sol ; +y = devant de l'objet (le côté pièce d'un objet mural).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlacedObject {
    /// Identifiant stable (UUID v7).
    pub id: ProjectId,
    /// Article du catalogue de la bibliothèque (ex. `sofa-3`).
    #[schemars(length(min = 1))]
    pub item_id: String,
    /// Centre de l'emprise en plan, en mm dans le repère du niveau.
    pub point: [f64; 2],
    /// Hauteur du dessous de l'objet au-dessus du sol fini, en mm (meuble haut, applique,
    /// suspension).
    #[serde(default, skip_serializing_if = "is_default")]
    #[schemars(range(min = 0.0))]
    pub elevation: f64,
    /// Orientation en degrés, sens trigonométrique : à 0°, le devant regarde vers +y. Un objet
    /// accroché suit la face de son mur.
    #[serde(default, skip_serializing_if = "is_default")]
    pub rotation_deg: f64,
    /// Taille de l'objet posé : largeur (x local), profondeur (y local), hauteur, en mm.
    pub size: [f64; 3],
    /// Accroche du dos de l'objet à une face de mur (objet mural, REQ-08) : l'objet suit le mur
    /// quand il bouge.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall: Option<ElecAnchor>,
}

/// Objet 3D importé dans la bibliothèque du projet (S12.5) : modèle glTF ou OBJ normalisé
/// (origine au centre de son emprise, au sol ; mètres, axe vertical +y dans la ressource), sa
/// taille naturelle, son contour vu de dessus et sa licence (INV-4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImportedItem {
    /// Identifiant d'article (`imported-<uuid>`), désigné par `PlacedObject::item_id`.
    #[schemars(regex(pattern = r"^imported-[0-9a-f-]{36}$"))]
    pub id: String,
    /// Nom affiché.
    #[schemars(length(min = 1))]
    pub name: String,
    /// Catégorie de la bibliothèque (`living`, `kitchen`…).
    #[schemars(length(min = 1))]
    pub category: String,
    /// Taille naturelle du modèle : largeur (x), profondeur (y), hauteur, en mm.
    pub size: [f64; 3],
    /// Maillage normalisé : ressource `.glb` du projet (`assets`), par son identifiant.
    #[schemars(length(min = 1))]
    pub asset_id: String,
    /// Nombre de triangles du maillage.
    pub triangles: u64,
    /// Contour vu de dessus (REQ-08) : enveloppe convexe des sommets, en mm dans le repère de
    /// l'objet à sa taille naturelle, sens trigonométrique.
    pub outline: Vec<[f64; 2]>,
    /// Licence déclarée à l'import (obligatoire).
    pub license: MaterialLicense,
}

/// Type de plancher : couches du haut vers le bas (S04.1), revêtement en premier.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FloorType {
    /// Identifiant stable ; ceux de la bibliothèque sont fixes d'un projet à l'autre.
    pub id: ProjectId,
    /// Nom affiché.
    #[schemars(length(min = 1))]
    pub name: String,
    /// Clé de traduction du nom (types de la bibliothèque).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_key: Option<String>,
    /// Couches, du dessus vers le dessous.
    #[schemars(length(min = 1))]
    pub layers: Vec<Layer>,
}

impl FloorType {
    /// Épaisseur totale : somme des couches (REQ-04).
    pub fn thickness(&self) -> f64 {
        self.layers.iter().map(|l| l.thickness).sum()
    }
}

/// Ce que suit le contour d'un plancher.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum SlabBasis {
    /// Emprise extérieure des murs du niveau (REQ-01), recalculée quand les murs changent.
    Level,
    /// Contour d'une pièce (REQ-02), recalculé avec elle ; libre si la pièce disparaît.
    Room { room_id: ProjectId },
    /// Contour saisi (REQ-03).
    Free,
}

/// Plancher d'un niveau (S04.1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Slab {
    /// Identifiant stable.
    pub id: ProjectId,
    pub basis: SlabBasis,
    /// Type de plancher ; absent : une dalle de l'épaisseur de plancher du niveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub floortype_id: Option<ProjectId>,
    /// Décalage du dessus par rapport à l'altitude du niveau, en mm (négatif : décaissé).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub offset: f64,
    /// Contour en mm dans le repère du niveau : anneaux remplis pair-impair (anneau extérieur
    /// puis trous ; plusieurs anneaux extérieurs possibles). Vide tant que le niveau n'a pas de
    /// murs.
    pub polygon: Vec<Vec<[f64; 2]>>,
}

impl Slab {
    /// Plancher du niveau `level`, d'identifiant dérivé du niveau (REQ-01).
    pub fn for_level(level: ProjectId) -> Self {
        Self {
            id: derived_id(level, 0, b"slab"),
            basis: SlabBasis::Level,
            floortype_id: None,
            offset: 0.0,
            polygon: Vec::new(),
        }
    }

    /// Épaisseur : celle du type, sinon l'épaisseur de plancher du niveau.
    pub fn thickness(&self, level: &Level, types: &[FloorType]) -> f64 {
        self.floortype_id
            .and_then(|id| types.iter().find(|t| t.id == id))
            .map_or(level.floor_thickness, FloorType::thickness)
    }

    /// Altitude du dessus (sol fini) : altitude du niveau plus le décalage (REQ-06).
    pub fn top(&self, level: &Level) -> f64 {
        level.elevation + self.offset
    }
}

/// Identifiant déterministe (UUID version 8) tiré d'un identifiant, d'un rang et d'une étiquette :
/// rétablir et rejouer redonnent le même.
pub fn derived_id(base: ProjectId, n: u32, tag: &[u8]) -> ProjectId {
    let fnv = |seed: u64| {
        let mut h = seed;
        for b in base.as_bytes().iter().chain(&n.to_le_bytes()).chain(tag) {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        h
    };
    let mut bytes = [0u8; 16];
    bytes[..8].copy_from_slice(&fnv(0xcbf2_9ce4_8422_2325).to_be_bytes());
    bytes[8..].copy_from_slice(&fnv(0x8422_2325_cbf2_9ce4).to_be_bytes());
    bytes[6] = (bytes[6] & 0x0f) | 0x80;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    ProjectId::from_bytes(bytes)
}

/// Usage d'une pièce (S05.1/REQ-07) ; libellés traduits par `room-usage-<usage>`.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum RoomUsage {
    Living,
    Dining,
    Kitchen,
    Bedroom,
    Office,
    Bathroom,
    ShowerRoom,
    Wc,
    Hallway,
    Entrance,
    Laundry,
    Storage,
    Dressing,
    Garage,
    Cellar,
    Attic,
    TechnicalRoom,
    Veranda,
    Other,
}

/// Bloc de pièce d'une esquisse (S13.6) : contour intérieur orthogonal d'une future pièce.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SketchBlock {
    pub id: ProjectId,
    /// Nom donné à la pièce (« Séjour »).
    pub name: String,
    /// Contour intérieur `[x, y]` en mm, côtés horizontaux ou verticaux.
    pub polygon: Vec<[f64; 2]>,
    /// Usage donné à la pièce.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<RoomUsage>,
}

/// État d'une pièce.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RoomState {
    /// Espace fermé par des murs, cloisons ou doublages.
    #[default]
    Closed,
    /// Ses limites ne ferment plus l'espace : la pièce garde son dernier contour (REQ-05).
    NotClosed,
}

/// Pièce d'un niveau (S05.1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Room {
    /// Identifiant stable, gardé quand les murs bougent.
    pub id: ProjectId,
    #[schemars(length(min = 1))]
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<RoomUsage>,
    /// Couleur de remplissage `#rrggbb`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(regex(pattern = r"^#[0-9a-fA-F]{6}$"))]
    pub color: Option<String>,
    /// Contour calculé, faces intérieures des limites : anneau extérieur puis trous (poteaux,
    /// murs isolés), en mm dans le repère du niveau.
    pub polygon: Vec<Vec<[f64; 2]>>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub state: RoomState,
    /// Plafond incliné ou à hauteur variable (S04.4) ; absent : plafond plat à la hauteur sous
    /// plafond du niveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ceiling: Option<Ceiling>,
    /// Position de l'étiquette déplacée à la main (S05.3), en mm dans le repère du niveau ;
    /// absente : point intérieur le plus éloigné des bords, recalculé avec la pièce.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_point: Option<[f64; 2]>,
    /// Lot auquel la pièce est rattachée (S05.5) ; absent : pièce sans lot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lot_id: Option<ProjectId>,
}

/// Pondération des surfaces d'un projet (S05.8).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Weighting {
    /// Coefficient par usage de pièce (cave 0,5…), qui remplace la valeur fournie.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub room_types: BTreeMap<RoomUsage, f64>,
    /// Coefficient de situation par lot (étage, orientation, vue), 1 par défaut.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub lots: BTreeMap<ProjectId, f64>,
}

impl Weighting {
    /// Aucun coefficient propre au projet.
    pub fn is_empty(&self) -> bool {
        self.room_types.is_empty() && self.lots.is_empty()
    }
}

/// Nature d'un lot (S05.5/REQ-02) : logement, local professionnel, cave, garage, stationnement,
/// annexe, partie commune ; libellés traduits par `lot-kind-<nature>` (tirets).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LotKind {
    Dwelling,
    Professional,
    Cellar,
    Garage,
    Parking,
    Annex,
    CommonPart,
}

impl LotKind {
    pub const ALL: [LotKind; 7] = [
        Self::Dwelling,
        Self::Professional,
        Self::Cellar,
        Self::Garage,
        Self::Parking,
        Self::Annex,
        Self::CommonPart,
    ];

    /// Nom en `snake_case`, tel qu'écrit dans le fichier.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Dwelling => "dwelling",
            Self::Professional => "professional",
            Self::Cellar => "cellar",
            Self::Garage => "garage",
            Self::Parking => "parking",
            Self::Annex => "annex",
            Self::CommonPart => "common_part",
        }
    }
}

/// Lot (S05.5) : groupe de pièces d'un ou de plusieurs niveaux, vendu ou décrit ensemble.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Lot {
    /// Identifiant stable.
    pub id: ProjectId,
    /// Numéro du lot, unique dans le projet (« 3 », « A12 »).
    #[schemars(length(min = 1))]
    pub number: String,
    /// Nom affiché (« Appartement du 1er »).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub kind: LotKind,
    /// Couleur de la vue Lots `#rrggbb` ; absente : couleur de la palette selon son rang.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(regex(pattern = r"^#[0-9a-fA-F]{6}$"))]
    pub color: Option<String>,
}

/// Pan de plafond incliné (S04.4) : plan qui part d'une ligne basse et monte, avec sa pente, du
/// côté gauche de la ligne (de son premier vers son second point).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CeilingPlane {
    /// Ligne basse `[[x, y], [x, y]]` en mm dans le repère du niveau.
    pub low_line: [[f64; 2]; 2],
    /// Hauteur sous plafond le long de la ligne basse, en mm depuis le dessus du plancher.
    #[schemars(range(min = 0.0))]
    pub low_height: f64,
    /// Pente en degrés, de 0 (plat) à 89.
    #[schemars(range(min = 0.0, max = 89.0))]
    pub slope_deg: f64,
}

impl CeilingPlane {
    /// Hauteur du pan au point `p` : hauteur basse plus la distance signée à la ligne basse
    /// (positive à gauche) fois la pente.
    pub fn height_at(&self, p: [f64; 2]) -> f64 {
        let [a, b] = self.low_line;
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = dx.hypot(dy);
        let d = (dx * (p[1] - a[1]) - dy * (p[0] - a[0])) / len;
        self.low_height + d * self.slope_deg.to_radians().tan()
    }
}

/// Plafond d'une pièce (S04.4) : un ou plusieurs pans ; en chaque point la hauteur est celle du
/// pan le plus bas, plafonnée à `max_height` (faux plafond plat).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Ceiling {
    #[schemars(length(min = 1))]
    pub planes: Vec<CeilingPlane>,
    /// Hauteur maximale en mm (partie plate).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub max_height: Option<f64>,
}

impl Ceiling {
    /// Hauteur sous plafond au point `p` (REQ-04, REQ-05).
    pub fn height_at(&self, p: [f64; 2]) -> f64 {
        let h = self
            .planes
            .iter()
            .map(|pl| pl.height_at(p))
            .fold(f64::INFINITY, f64::min);
        self.max_height.map_or(h, |m| h.min(m))
    }
}

impl Level {
    /// Altitude du haut du niveau (dessus du plancher suivant).
    pub fn top(&self) -> f64 {
        self.elevation + self.storey_height
    }

    /// Niveau enterré : altitude de plancher négative (S01.4/REQ-04).
    pub fn underground(&self) -> bool {
        self.elevation < 0.0
    }

    /// Les deux niveaux occupent une même tranche d'altitude (S01.4/REQ-08).
    pub fn overlaps(&self, other: &Level) -> bool {
        self.elevation < other.top() && other.elevation < self.top()
    }
}

/// Hauteur sous plafond d'un niveau : hauteur d'étage moins l'épaisseur du plancher du niveau
/// immédiatement au-dessus ; sans niveau au-dessus, la hauteur d'étage (S01.4/REQ-02).
pub fn clear_height(level: &Level, levels: &[Level]) -> f64 {
    let above = levels
        .iter()
        .filter(|l| l.id != level.id && l.elevation >= level.top() - 1e-6)
        .min_by(|a, b| a.elevation.total_cmp(&b.elevation));
    level.storey_height - above.map_or(0.0, |l| l.floor_thickness)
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
            locale: crate::LocaleProfile::for_project(
                country,
                language.unwrap_or(default_language),
            ),
            preferences: Preferences::default(),
            wall_types: Vec::new(),
            floor_types: Vec::new(),
            created_at: now.clone(),
            modified_at: now,
            levels: vec![Level {
                id: rdc_id,
                name: "RDC".to_owned(),
                kind: LevelKind::GroundFloor,
                elevation: 0.0,
                storey_height: 2700.0,
                floor_thickness: DEFAULT_FLOOR_THICKNESS,
                walls: Vec::new(),
                rooms: Vec::new(),
                room_counter: 0,
                slabs: vec![Slab::for_level(rdc_id)],
                slab_openings: Vec::new(),
                stairs: Vec::new(),
                electrical_devices: Vec::new(),
                objects: Vec::new(),
                underlays: Vec::new(),
                guides: Vec::new(),
                takeoff_shapes: Vec::new(),
                pipes: Vec::new(),
                cabinets: Vec::new(),
                roofs: Vec::new(),
                railings: Vec::new(),
                roof_attachments: Vec::new(),
                sketch_blocks: Vec::new(),
                worktops: Vec::new(),
                appliances: Vec::new(),
                floor_layouts: Vec::new(),
                wall_finish_zones: Vec::new(),
                drop_ceilings: Vec::new(),
                boxings: Vec::new(),
                hvac: Vec::new(),
            }],
            info: ProjectInfo::default(),
            site: Site::default(),
            layers: default_layers(id, language.unwrap_or(default_language)),
            object_layers: BTreeMap::new(),
            elevations: Vec::new(),
            sections: Vec::new(),
            dimensions: BTreeMap::new(),
            room_labels: BTreeMap::new(),
            views: Vec::new(),
            sheets: Vec::new(),
            phases: BTreeMap::new(),
            phase_styles: BTreeMap::new(),
            lots: Vec::new(),
            weighting: Weighting::default(),
            diagnostics: Vec::new(),
            electrical_links: Vec::new(),
            electrical_panels: Vec::new(),
            annotations: BTreeMap::new(),
            materials: Vec::new(),
            finishes: Finishes::default(),
            schedules: Vec::new(),
            marks: BTreeMap::new(),
            prices: Vec::new(),
            imported_items: Vec::new(),
            issues: Vec::new(),
            variants: crate::variant::Variants::default(),
            defects: Vec::new(),
            surveys: Vec::new(),
            description: None,
            snap: Default::default(),
            thermal: Thermal::default(),
            ventilation: Ventilation::default(),
            assets: BTreeMap::new(),
            extensions: Extensions::new(),
        }
        .with_builtin_views()
    }

    /// Date de référence réglementaire `AAAA-MM-JJ` (S18.9/REQ-02, REQ-03) : celle du projet,
    /// sinon le jour de sa création. Toute règle lue pour le projet l'est à cette date.
    pub fn reference_date(&self) -> &str {
        match &self.info.regulatory.reference_date {
            Some(d) => d,
            None => &self.created_at.0[..10.min(self.created_at.0.len())],
        }
    }

    /// Le projet avec les vues fournies (S06.6/REQ-03) à la place de ses vues enregistrées.
    fn with_builtin_views(mut self) -> Self {
        self.views = builtin_views(self.id, &self.layers, &self.language);
        self
    }

    /// Calque par défaut d'une catégorie.
    pub fn default_layer(&self, category: LayerCategory) -> Option<&DrawingLayer> {
        self.layers.iter().find(|l| l.default_for == Some(category))
    }

    /// Calque d'un objet de la catégorie donnée (S01.5/REQ-02, REQ-03) : celui où il a été
    /// rangé, sinon le calque par défaut de sa catégorie.
    pub fn layer_of(&self, object: ProjectId, category: LayerCategory) -> Option<&DrawingLayer> {
        self.object_layers
            .get(&object)
            .and_then(|id| self.layers.iter().find(|l| l.id == *id))
            .or_else(|| self.default_layer(category))
    }
}

/// Adresse postale (S01.6).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Address {
    /// Lignes de voie (numéro, rue, complément).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub postal_code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub city: Option<String>,
    /// Pays, code ISO 3166-1 alpha-2.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(regex(pattern = r"^[A-Z]{2}$"))]
    pub country: Option<String>,
}

/// Client du projet (S01.6/REQ-05) : données personnelles, retirées des gabarits.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Client {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-plancraft-personal" = "client_name"))]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-plancraft-personal" = "client_address"))]
    pub address: Option<Address>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-plancraft-personal" = "phone"))]
    pub phone: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-plancraft-personal" = "email"))]
    pub email: Option<String>,
}

/// Données personnelles du projet (S11.9/REQ-02), marquées `x-plancraft-personal` dans le
/// schéma : clé et chemin JSON dans `project.json`.
pub const PERSONAL_FIELDS: [(&str, &str); 6] = [
    ("client_name", "/info/client/name"),
    ("client_address", "/info/client/address"),
    ("phone", "/info/client/phone"),
    ("email", "/info/client/email"),
    ("site_address", "/info/site_address"),
    ("cadastral_refs", "/info/cadastral_refs"),
];

/// Concepteur du projet (S01.6/REQ-06).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Designer {
    /// Raison sociale.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub company_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<Address>,
    /// Identifiant d'entreprise (SIRET en France…), contrôlé selon le pays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub company_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phone: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    /// Logo : identifiant d'une ressource du projet (image).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logo_asset_id: Option<String>,
}

/// Fiche du projet (S01.6).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProjectInfo {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client: Option<Client>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub designer: Option<Designer>,
    /// Adresse du chantier, distincte de celle du client (REQ-07). Donnée personnelle
    /// (S11.9).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-plancraft-personal" = "site_address"))]
    pub site_address: Option<Address>,
    /// Références cadastrales du bien (« AB 123 »…). Donnée personnelle (S11.9).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(extend("x-plancraft-personal" = "cadastral_refs"))]
    pub cadastral_refs: Vec<String>,
    /// Phase de création donnée aux objets créés (S16.2/REQ-02) ; absente : neuf.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_phase: Option<CreatedPhase>,
    /// Profil réglementaire et date de référence (S18.9) ; absent : sans profil, date de
    /// référence égale au jour de création.
    #[serde(default, skip_serializing_if = "Regulatory::is_empty")]
    pub regulatory: Regulatory,
}

/// Profil réglementaire d'un projet (S18.9/REQ-01) : choisit les règles qui s'appliquent.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum RegulatoryProfile {
    /// Neuf destiné à la vente.
    NewSale,
    /// Neuf pour soi.
    NewOwn,
    /// Rénovation.
    Renovation,
    /// Location.
    Rental,
}

impl RegulatoryProfile {
    /// Tous les profils, dans l'ordre de la liste affichée.
    pub const ALL: [RegulatoryProfile; 4] = [
        RegulatoryProfile::NewSale,
        RegulatoryProfile::NewOwn,
        RegulatoryProfile::Renovation,
        RegulatoryProfile::Rental,
    ];

    /// Code stable (`new_sale`…).
    pub fn as_str(&self) -> &'static str {
        match self {
            RegulatoryProfile::NewSale => "new_sale",
            RegulatoryProfile::NewOwn => "new_own",
            RegulatoryProfile::Renovation => "renovation",
            RegulatoryProfile::Rental => "rental",
        }
    }

    /// Profil d'un code ; `None` s'il n'est pas dans la liste.
    pub fn parse(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.as_str() == code)
    }
}

/// Réglages réglementaires du projet (S18.9).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Regulatory {
    /// Profil réglementaire ; absent : toutes les règles s'appliquent (`profile_missing`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<RegulatoryProfile>,
    /// Date de référence `AAAA-MM-JJ` (date de dépôt du dossier) : les règles sont lues dans leur
    /// version valide ce jour-là. Absente : jour de création du projet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(regex(pattern = r"^\d{4}-\d{2}-\d{2}$"))]
    pub reference_date: Option<String>,
}

impl Regulatory {
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }
}

impl ProjectInfo {
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }
}

/// Parcelle du projet (S20.1) : contour fermé, simple, dans le repère du plan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Parcel {
    /// Identifiant stable (UUID v7), nouveau à chaque remplacement de la parcelle.
    pub id: ProjectId,
    /// Contour `[[x, y]…]` en mm, sans répéter le premier point ; au moins trois sommets, sans
    /// côté qui en recoupe un autre.
    #[schemars(length(min = 3))]
    pub polygon: Vec<[f64; 2]>,
    /// Provenance d'une parcelle importée d'un cadastre (S20.2) ; absente si dessinée.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<ParcelSource>,
}

/// Provenance d'une parcelle importée (S20.2/REQ-05).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ParcelSource {
    /// Fournisseur de données : `fr-cadastre` (plan cadastral français, IGN).
    pub provider: String,
    /// Référence de la parcelle chez le fournisseur (identifiant cadastral à 14 caractères).
    pub reference: String,
    /// Jeu de données lu.
    pub dataset: String,
    /// Millésime (édition) des données, `AAAA-MM-JJ`, s'il est publié.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vintage: Option<String>,
    /// Date de l'import, `AAAA-MM-JJ` (UTC).
    pub imported_on: String,
    /// Licence des données.
    pub licence: String,
    /// Contenance cadastrale (surface fiscale) en m², distincte de la surface du contour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contenance_m2: Option<f64>,
}

/// Position géographique du repère du plan (S20.2/REQ-03).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GeoReference {
    /// Système de coordonnées projetées, `EPSG:nnnn` (Lambert-93 : `EPSG:2154`).
    pub crs: String,
    /// Coordonnées de l'origine du plan dans ce système, en mm (arrondies au mètre) : un point
    /// `(x, y)` du plan est à `origin + (x, y)` ; +Y vers le nord du quadrillage.
    pub origin: [f64; 2],
}

/// Emprise d'un bâtiment existant, contour de référence importé (S20.2/REQ-04).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReferenceBuilding {
    /// Contour `[[x, y]…]` en mm dans le repère du plan, sans répéter le premier point.
    #[schemars(length(min = 3))]
    pub polygon: Vec<[f64; 2]>,
    /// Nature selon la source : `hard` (bâti en dur) ou `light` (construction légère).
    pub kind: String,
}

/// Terrain du projet (S20.1). Altitudes en mm dans le système de nivellement NGF (INV-8),
/// arrondies au millimètre.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Site {
    /// Parcelle ; une seule par projet (REQ-07).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parcel: Option<Parcel>,
    /// Direction du nord en plan, en degrés dans `[0, 360)`, comptés dans le sens horaire depuis
    /// l'axe +Y du plan (haut de la feuille) : 0 = nord en haut, 90 = nord à droite.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0, max = 360.0))]
    pub north_deg: Option<f64>,
    /// Altitude du terrain naturel, en mm NGF.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ground_ngf: Option<f64>,
    /// Altitude NGF du niveau 0 de la maison (altitude 0 du modèle), en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level0_ngf: Option<f64>,
    /// Position géographique du plan (S20.2), posée par un import depuis un cadastre.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub geo: Option<GeoReference>,
    /// Emprises des bâtiments existants importées comme contours de référence (S20.2).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reference_buildings: Vec<ReferenceBuilding>,
    /// Éléments du terrain : accès, stationnement, clôtures, arbres, raccordements (S20.3).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub features: Vec<SiteFeature>,
    /// Vues de plan de masse (S20.3).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub plans: Vec<SitePlan>,
    /// Position géographique du projet pour le calcul du soleil (S06.8).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<Location>,
    /// Instant d'ensoleillement montré en 3D (S06.8) ; absent : lumière par défaut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sun: Option<SunSetting>,
}

/// Position géographique du projet (S06.8/REQ-01).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Location {
    /// Latitude en degrés (nord positif).
    #[schemars(range(min = -90.0, max = 90.0))]
    pub lat: f64,
    /// Longitude en degrés (est positif).
    #[schemars(range(min = -180.0, max = 180.0))]
    pub lon: f64,
    /// Fuseau horaire IANA, par exemple `Europe/Paris`.
    #[schemars(length(min = 1))]
    pub timezone: String,
}

/// Instant d'ensoleillement (S06.8/REQ-03).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SunSetting {
    /// Date et heure locales au fuseau du projet, `AAAA-MM-JJTHH:MM[:SS]`.
    #[schemars(length(min = 1))]
    pub datetime: String,
}

/// Nature d'un élément du terrain (S20.3/REQ-04).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SiteFeatureKind {
    /// Accès au terrain depuis la voie : flèche au point donné, orientée par `rotation_deg`.
    Access,
    /// Place de stationnement : rectangle de 2,5 × 5 m au point donné, ou contour dessiné.
    Parking,
    /// Clôture : ligne brisée.
    Fence,
    /// Arbre : cercle de `size_mm` de diamètre (4 m par défaut).
    Tree,
    /// Raccordement à l'eau potable : point de branchement, ou tracé depuis le réseau.
    Water,
    /// Raccordement à l'électricité.
    Electricity,
    /// Raccordement à l'assainissement.
    Sewer,
    /// Raccordement aux télécommunications.
    Telecom,
    /// Raccordement au gaz.
    Gas,
}

impl SiteFeatureKind {
    /// Raccordement à un réseau.
    pub fn is_connection(self) -> bool {
        matches!(
            self,
            Self::Water | Self::Electricity | Self::Sewer | Self::Telecom | Self::Gas
        )
    }
}

/// Élément du terrain (S20.3/REQ-04), dans le repère du plan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SiteFeature {
    pub id: ProjectId,
    pub kind: SiteFeatureKind,
    /// Un point (position) ou plusieurs (tracé, contour), en mm.
    #[schemars(length(min = 1))]
    pub points: Vec<[f64; 2]>,
    /// Orientation en degrés, sens trigonométrique depuis +X (accès, stationnement posé).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation_deg: Option<f64>,
    /// Taille en mm (diamètre d'un arbre).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_mm: Option<f64>,
    /// Texte affiché à côté du symbole.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// Vue de plan de masse (S20.3) : parcelle, bâti projeté et existant, éléments du terrain,
/// altitudes, nord ; retraits cotés sur demande.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SitePlan {
    /// Identifiant stable (sert d'identifiant de vue).
    pub id: ProjectId,
    /// Nom affiché.
    #[schemars(length(min = 1))]
    pub name: String,
    /// Dénominateur de l'échelle (200 pour 1:200).
    #[schemars(range(min = 1, max = 100_000))]
    pub scale: u32,
    /// Retraits aux limites cotés (`siteplan.setback_dims`), calculés à la lecture.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub setbacks: bool,
}

impl Site {
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }
}

/// Catégorie fixe d'un objet, dérivée de son type (S01.5/REQ-01).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum LayerCategory {
    /// Murs, cloisons et doublages.
    Wall,
    /// Portes et fenêtres.
    Opening,
    /// Pièces.
    Room,
    /// Planchers et trémies.
    Slab,
    /// Escaliers.
    Stair,
    Electrical,
    Plumbing,
    Furniture,
    /// Cotes.
    Dimension,
    Text,
}

impl LayerCategory {
    /// Toutes les catégories, dans l'ordre des calques par défaut.
    pub const ALL: [LayerCategory; 10] = [
        Self::Wall,
        Self::Opening,
        Self::Room,
        Self::Slab,
        Self::Stair,
        Self::Electrical,
        Self::Plumbing,
        Self::Furniture,
        Self::Dimension,
        Self::Text,
    ];

    /// Nom du calque par défaut, dans la langue du projet (français ou anglais).
    pub fn default_name(self, language: &str) -> &'static str {
        let fr = language.starts_with("fr");
        match (self, fr) {
            (Self::Wall, true) => "Murs",
            (Self::Wall, false) => "Walls",
            (Self::Opening, true) => "Ouvertures",
            (Self::Opening, false) => "Openings",
            (Self::Room, true) => "Pièces",
            (Self::Room, false) => "Rooms",
            (Self::Slab, true) => "Planchers",
            (Self::Slab, false) => "Floors",
            (Self::Stair, true) => "Escaliers",
            (Self::Stair, false) => "Stairs",
            (Self::Electrical, true) => "Électricité",
            (Self::Electrical, false) => "Electrical",
            (Self::Plumbing, true) => "Plomberie",
            (Self::Plumbing, false) => "Plumbing",
            (Self::Furniture, true) => "Mobilier",
            (Self::Furniture, false) => "Furniture",
            (Self::Dimension, true) => "Cotes",
            (Self::Dimension, false) => "Dimensions",
            (Self::Text, true) => "Textes",
            (Self::Text, false) => "Text",
        }
    }
}

/// Sorte d'élévation (S06.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ElevationKind {
    /// Façade : tout le bâtiment vu de l'extérieur, dans une direction.
    Facade,
    /// Élévation intérieure : un mur vu depuis la pièce d'un de ses côtés.
    Interior,
}

/// Élévation du projet (S06.3) : seulement sa définition ; le dessin est calculé depuis le
/// modèle à chaque lecture, il suit donc toutes les modifications (REQ-08).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Elevation {
    /// Identifiant stable (UUID v7), qui sert aussi d'identifiant de vue.
    pub id: ProjectId,
    /// Nom affiché, unique dans le projet (ex. `Façade sud`).
    #[schemars(length(min = 1))]
    pub name: String,
    pub kind: ElevationKind,
    /// Façade : direction vers laquelle elle est tournée, en degrés depuis le nord (axe `+y`)
    /// dans le sens horaire (0 nord, 90 est, 180 sud, 270 ouest). Intérieure : calculée depuis
    /// le mur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0, max = 360.0))]
    pub azimuth: Option<f64>,
    /// Élévation intérieure : mur regardé.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall_id: Option<ProjectId>,
    /// Élévation intérieure : côté du mur d'où il est regardé, dans le sens du tracé.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<WallSide>,
    /// Élévation intérieure : pièce d'où le mur est regardé, quand il en borde plusieurs du même
    /// côté. Absente, ou si elle ne borde plus ce mur : la pièce au milieu du mur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room_id: Option<ProjectId>,
    /// Profondeur de vue en mm depuis le plan de vue ; absente : sans limite (REQ-09).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub depth: Option<f64>,
    /// Dénominateur de l'échelle (50 pour 1:50).
    #[schemars(range(min = 1, max = 100000))]
    pub scale: u32,
}

/// Coupe verticale du projet (S06.4) : seulement sa définition ; le dessin (parties coupées
/// hachurées, objets vus au-delà, traits de niveau) est calculé depuis le modèle à chaque
/// lecture, il suit donc toutes les modifications (REQ-08).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Section {
    /// Identifiant stable (UUID v7), qui sert aussi d'identifiant de vue.
    pub id: ProjectId,
    /// Nom affiché, unique parmi les coupes du projet (ex. `A`).
    #[schemars(length(min = 1))]
    pub name: String,
    /// Niveau sur lequel la ligne a été tracée ; la coupe traverse tous les niveaux.
    pub level_id: ProjectId,
    /// Ligne de coupe `[[x, y]…]` en mm, au moins deux points distincts. Plus de deux points :
    /// coupe brisée ; les segments parallèles au premier sont des plans de coupe, les autres
    /// des décrochements (REQ-02).
    #[schemars(length(min = 2))]
    pub line: Vec<[f64; 2]>,
    /// Sens de vue : côté de la ligne regardé (`left`, `right`, dans le sens du premier
    /// segment).
    pub look: WallSide,
    /// Profondeur de vue en mm au-delà du plan de coupe ; absente : sans limite (REQ-05).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub depth: Option<f64>,
    /// Dénominateur de l'échelle (50 pour 1:50).
    #[schemars(range(min = 1, max = 100000))]
    pub scale: u32,
}

/// Cotation d'une vue (S07.1) : niveau en plan ou élévation.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ViewDimensions {
    /// Cotation automatique de la vue ; absente : aucune cote automatique.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto: Option<AutoDimensions>,
    /// Style des cotes de la vue ; absent : style par défaut ([`DimensionStyle::default_for`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<DimensionStyle>,
    /// Cotes posées à la main (S07.2), accrochées aux objets ou à des points libres ; valeur et
    /// position recalculées à chaque lecture.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub manual: Vec<ManualDimension>,
    /// Repères d'altitude (S07.2/REQ-07).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub level_marks: Vec<LevelMark>,
}

impl ViewDimensions {
    /// Rien d'enregistré : ni options, ni style, ni cote, ni repère.
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }
}

/// Sorte de cote manuelle (S07.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ManualDimensionKind {
    /// Distance entre deux accroches.
    Linear,
    /// Angle entre deux murs.
    Angular,
    /// Rayon du cercle qui passe par trois accroches.
    Radius,
}

/// Orientation d'une cote linéaire (S07.2/REQ-02).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DimensionOrientation {
    /// Parallèle aux deux accroches : distance vraie.
    #[default]
    Aligned,
    /// Composante horizontale (`x` en plan, `u` en élévation).
    Horizontal,
    /// Composante verticale (`y` en plan, altitude en élévation).
    Vertical,
}

/// Point d'un objet visé par une accroche.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AnchorRef {
    /// Mur : départ de la ligne tracée ; ouverture : bord du tableau côté départ du mur.
    Start,
    /// Mur : fin de la ligne tracée ; ouverture : bord du tableau côté fin du mur.
    End,
    /// Mur : coin de la face gauche au départ (raccord compris).
    StartLeft,
    /// Mur : coin de la face droite au départ.
    StartRight,
    /// Mur : coin de la face gauche à la fin.
    EndLeft,
    /// Mur : coin de la face droite à la fin.
    EndRight,
    /// Milieu du mur ou de l'ouverture.
    Center,
    /// Repère d'altitude : haut du mur.
    Top,
    /// Repère d'altitude : allège de l'ouverture.
    Sill,
    /// Repère d'altitude : linteau de l'ouverture.
    Head,
}

/// Accroche d'une cote ou d'un repère : un point d'un objet (`object_id` et `ref`) ou un point
/// libre (`point`), qui ne bouge pas avec les objets (REQ-06).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Anchor {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub object_id: Option<ProjectId>,
    /// Point de l'objet ; absent : l'objet entier (mur d'une cote angulaire) ou son milieu.
    #[serde(default, rename = "ref", skip_serializing_if = "Option::is_none")]
    pub reference: Option<AnchorRef>,
    /// Point libre `[x, y]` en mm (`[u, z]` dans une élévation).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub point: Option<[f64; 2]>,
}

/// Cote manuelle (S07.2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ManualDimension {
    pub id: ProjectId,
    pub kind: ManualDimensionKind,
    /// Deux accroches (linéaire), deux murs (angulaire) ou trois points d'un arc (rayon).
    pub anchors: Vec<Anchor>,
    /// Cote linéaire seulement.
    #[serde(default, skip_serializing_if = "is_default")]
    pub orientation: DimensionOrientation,
    /// Décalage de la ligne de cote depuis les points cotés, en mm papier (signé : à gauche de
    /// la direction de cote quand il est positif ; rayon de l'arc d'une cote angulaire).
    pub offset_mm: f64,
    /// Texte affiché à la place de la valeur, dans un style distinct (REQ-09).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub override_text: Option<String>,
}

/// Repère d'altitude (S07.2/REQ-07) : altitude du point visé par rapport au zéro du projet,
/// recalculée à chaque lecture.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LevelMark {
    pub id: ProjectId,
    pub anchor: Anchor,
}

/// Options de la cotation automatique d'une vue (S07.1). Seules les options sont enregistrées :
/// les chaînes de cotes sont calculées à la lecture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AutoDimensions {
    /// Chaînes extérieures de chaque côté du bâtiment (REQ-01, REQ-02).
    pub exterior: bool,
    /// Deux dimensions intérieures de chaque pièce (REQ-03).
    pub interior: bool,
    /// Largeur et position des ouvertures (REQ-04).
    pub openings: bool,
    /// Largeur, hauteur et allège écrites près des fenêtres (REQ-05).
    pub opening_heights: bool,
}

impl Default for AutoDimensions {
    fn default() -> Self {
        Self {
            exterior: true,
            interior: true,
            openings: true,
            opening_heights: true,
        }
    }
}

/// Extrémité d'une ligne de cote.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DimensionArrow {
    /// Trait oblique (usage français).
    #[default]
    Tick,
    /// Flèche.
    Arrow,
    /// Point.
    Dot,
}

/// Unité des valeurs de cote.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DimensionUnit {
    Mm,
    #[default]
    Cm,
    M,
}

impl DimensionUnit {
    /// Millimètres dans une unité.
    pub fn mm(self) -> f64 {
        match self {
            Self::Mm => 1.0,
            Self::Cm => 10.0,
            Self::M => 1000.0,
        }
    }
}

/// Style des cotes d'une vue (S07.1/REQ-08, REQ-09).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DimensionStyle {
    pub arrow: DimensionArrow,
    /// Hauteur des textes, en mm sur le papier.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub text_mm: f64,
    pub unit: DimensionUnit,
    /// Pas d'arrondi des valeurs, dans l'unité de la cote (1 : au centimètre près en `cm`) ;
    /// une demi-unité s'arrondit au-dessus.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub precision: f64,
    /// Distance entre le bâtiment et la première chaîne, puis entre deux chaînes, en mm sur le
    /// papier.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub offset_mm: f64,
}

impl DimensionStyle {
    /// Style par défaut d'un projet : traits obliques, textes de 2,5 mm, chaînes tous les 8 mm,
    /// valeurs dans l'unité d'affichage du projet (centimètres en France ; pieds et pouces non
    /// pris en charge par les cotes : centimètres).
    pub fn default_for(p: &Project) -> Self {
        let (unit, precision) = match p.display_units.length {
            LengthUnit::Millimeter => (DimensionUnit::Mm, 1.0),
            LengthUnit::Meter => (DimensionUnit::M, 0.01),
            LengthUnit::Centimeter | LengthUnit::FootInch => (DimensionUnit::Cm, 1.0),
        };
        Self {
            arrow: DimensionArrow::Tick,
            text_mm: 2.5,
            unit,
            precision,
            offset_mm: 8.0,
        }
    }
}

/// Calque du projet (S01.5). La visibilité dépend de la vue (rangée dans la vue) ; le verrou
/// vaut pour tout le projet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DrawingLayer {
    /// Identifiant stable (UUID ; dérivé du projet pour les calques par défaut).
    pub id: ProjectId,
    /// Nom affiché, unique dans le projet.
    #[schemars(length(min = 1))]
    pub name: String,
    /// Couleur `#rrggbb`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(regex(pattern = r"^#[0-9a-fA-F]{6}$"))]
    pub color: Option<String>,
    /// Verrouillé : ses objets ne peuvent pas être modifiés.
    #[serde(default, skip_serializing_if = "is_default")]
    pub locked: bool,
    /// Catégorie dont c'est le calque par défaut (calque protégé).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_for: Option<LayerCategory>,
}

/// Phase de création d'un objet (S16.2).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CreatedPhase {
    /// Présent avant les travaux.
    Existing,
    /// Construit par les travaux.
    #[default]
    New,
}

/// Phase d'un objet (S16.2) : création, démolition, caractère provisoire (étaiement,
/// protection).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ObjectPhase {
    pub created: CreatedPhase,
    /// Démoli par les travaux (objets existants seulement).
    #[serde(default, skip_serializing_if = "is_default")]
    pub demolished: bool,
    /// Provisoire : absent de la vue projet (REQ-07).
    #[serde(default, skip_serializing_if = "is_default")]
    pub temporary: bool,
}

impl ObjectPhase {
    /// Phase par défaut (neuf, ni démoli ni provisoire) : elle n'est pas rangée.
    pub fn is_default(&self) -> bool {
        self == &Self::default()
    }

    /// Montré dans une vue de phase : état des lieux sans le neuf ; démolition et projet
    /// sans le neuf ou sans les démolis ; projet sans les provisoires.
    pub fn shown_in(&self, phase: ViewPhase) -> bool {
        let existing = self.created == CreatedPhase::Existing;
        match phase {
            ViewPhase::Existing | ViewPhase::Demolition => existing,
            ViewPhase::Project => !self.demolished && !self.temporary,
            ViewPhase::Overlay => true,
        }
    }
}

impl Project {
    /// Phase de l'objet `id` (par défaut : neuf).
    pub fn phase_of(&self, id: ProjectId) -> ObjectPhase {
        self.phases.get(&id).copied().unwrap_or_default()
    }
}

/// État d'un objet dans une vue de phase (S16.1) : existant conservé, démoli, neuf.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum PhaseState {
    Kept,
    Demolished,
    New,
}

impl PhaseState {
    pub const ALL: [PhaseState; 3] = [Self::Kept, Self::Demolished, Self::New];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Kept => "kept",
            Self::Demolished => "demolished",
            Self::New => "new",
        }
    }
}

impl ObjectPhase {
    /// État dans une vue de phase : démoli d'abord, puis neuf, sinon existant conservé.
    pub fn state(&self) -> PhaseState {
        if self.demolished {
            PhaseState::Demolished
        } else if self.created == CreatedPhase::New {
            PhaseState::New
        } else {
            PhaseState::Kept
        }
    }
}

/// Trait des contours d'un état de phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PhaseLine {
    Solid,
    Dashed,
    Dotted,
}

/// Remplissage des parties coupées d'un état de phase : aucun (hachures des matériaux), aplat
/// clair, hachures obliques ou croisées de la couleur de l'état.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PhaseHatch {
    None,
    Solid,
    Diagonal,
    Cross,
}

/// Style d'un état de phase (S16.1/REQ-07) ; un champ absent vient du code graphique du pays.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PhaseStyle {
    /// Couleur `#RRGGBB`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(regex(pattern = r"^#[0-9a-fA-F]{6}$"))]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<PhaseLine>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hatch: Option<PhaseHatch>,
}

impl PhaseStyle {
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }
}

/// Phase montrée par une vue (E16) : état des lieux, démolition, projet, superposé.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ViewPhase {
    Existing,
    Demolition,
    Project,
    Overlay,
}

/// Vue fournie à la création d'un projet (S06.6/REQ-03) ; `lots` : pièces colorées selon leur
/// lot (S05.5/REQ-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BuiltinView {
    General,
    Electrical,
    Plumbing,
    Demolition,
    Project,
    Lots,
    /// Métrés (S17.2) : formes de métré et leurs quantités sur le plan.
    Takeoff,
}

impl BuiltinView {
    pub const ALL: [BuiltinView; 7] = [
        Self::General,
        Self::Electrical,
        Self::Plumbing,
        Self::Demolition,
        Self::Project,
        Self::Lots,
        Self::Takeoff,
    ];

    /// Nom de la vue dans la langue du projet (français, sinon anglais).
    pub fn default_name(self, language: &str) -> &'static str {
        let fr = language.starts_with("fr");
        match (self, fr) {
            (Self::General, true) => "Plan général",
            (Self::General, false) => "General plan",
            (Self::Electrical, true) => "Électricité",
            (Self::Electrical, false) => "Electrical",
            (Self::Plumbing, true) => "Plomberie",
            (Self::Plumbing, false) => "Plumbing",
            (Self::Demolition, true) => "Démolition",
            (Self::Demolition, false) => "Demolition",
            (Self::Project, true) => "Projet",
            (Self::Project, false) => "Project",
            (Self::Lots, _) => "Lots",
            (Self::Takeoff, true) => "Métrés",
            (Self::Takeoff, false) => "Takeoff",
        }
    }

    /// Style d'affichage de la vue (S06.6/REQ-04).
    pub fn style_id(self) -> &'static str {
        match self {
            Self::Electrical => "electricite",
            Self::Plumbing => "plomberie",
            Self::Lots => "lots",
            Self::Takeoff => "takeoff",
            _ => "standard",
        }
    }

    /// Catégories dont les calques par défaut sont visibles ; `None` : tous les calques.
    pub fn categories(self) -> Option<&'static [LayerCategory]> {
        use LayerCategory as C;
        match self {
            Self::Electrical => Some(&[
                C::Wall,
                C::Opening,
                C::Room,
                C::Electrical,
                C::Dimension,
                C::Text,
            ]),
            Self::Plumbing => Some(&[
                C::Wall,
                C::Opening,
                C::Room,
                C::Plumbing,
                C::Dimension,
                C::Text,
            ]),
            _ => None,
        }
    }

    pub fn phase(self) -> Option<ViewPhase> {
        match self {
            Self::Demolition => Some(ViewPhase::Demolition),
            Self::Project => Some(ViewPhase::Project),
            _ => None,
        }
    }
}

/// Échelle des vues fournies (1:50).
pub const DEFAULT_VIEW_SCALE: u32 = 50;

/// Vue enregistrée (S06.6) : réglages d'affichage nommés, sans copie du modèle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SavedView {
    /// Identifiant stable (UUID ; dérivé du projet pour les vues fournies).
    pub id: ProjectId,
    /// Nom affiché, unique dans le projet.
    #[schemars(length(min = 1))]
    pub name: String,
    /// Vue fournie dont elle est issue.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub builtin: Option<BuiltinView>,
    /// Niveau affiché ; absent : celui de la vue où elle est appliquée.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
    /// Calques visibles ; absent : tous les calques, ceux créés plus tard compris.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layers: Option<Vec<ProjectId>>,
    /// Phase montrée (E16) ; absente : tous les objets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<ViewPhase>,
    /// Dénominateur de l'échelle (50 pour 1:50).
    #[schemars(range(min = 1, max = 100_000))]
    pub scale: u32,
    /// Style d'affichage (`standard`, `electricite`, `plomberie`, `lots`, `takeoff`).
    #[schemars(length(min = 1))]
    pub style_id: String,
    /// Cadrage `[xmin, ymin, xmax, ymax]` en mm ; absent : celui de la vue où elle est
    /// appliquée.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bbox: Option<[f64; 4]>,
}

/// Vues fournies d'un projet (S06.6/REQ-03), d'identifiants dérivés du projet ; les calques
/// visibles sont les calques par défaut des catégories de chaque vue.
pub fn builtin_views(
    project: ProjectId,
    layers: &[DrawingLayer],
    language: &str,
) -> Vec<SavedView> {
    BuiltinView::ALL
        .iter()
        .enumerate()
        .map(|(i, b)| SavedView {
            id: derived_id(project, i as u32, b"view"),
            name: b.default_name(language).to_owned(),
            builtin: Some(*b),
            level_id: None,
            layers: b.categories().map(|cats| {
                layers
                    .iter()
                    .filter(|l| l.default_for.is_some_and(|c| cats.contains(&c)))
                    .map(|l| l.id)
                    .collect()
            }),
            phase: b.phase(),
            scale: DEFAULT_VIEW_SCALE,
            style_id: b.style_id().to_owned(),
            bbox: None,
        })
        .collect()
}

/// Calques par défaut d'un projet, un par catégorie, d'identifiants dérivés du projet.
pub fn default_layers(project: ProjectId, language: &str) -> Vec<DrawingLayer> {
    LayerCategory::ALL
        .iter()
        .enumerate()
        .map(|(i, c)| DrawingLayer {
            id: derived_id(project, i as u32, b"layer"),
            name: c.default_name(language).to_owned(),
            color: None,
            locked: false,
            default_for: Some(*c),
        })
        .collect()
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

/// Annotations d'une vue (S07.3).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ViewAnnotations {
    /// Textes posés (REQ-01).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub texts: Vec<TextAnnotation>,
    /// Repères fléchés (REQ-03).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub leaders: Vec<LeaderAnnotation>,
    /// Légendes des symboles (REQ-05).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub legends: Vec<Legend>,
}

impl ViewAnnotations {
    /// Aucune annotation.
    pub fn is_empty(&self) -> bool {
        self.texts.is_empty() && self.leaders.is_empty() && self.legends.is_empty()
    }
}

/// Alignement d'un texte sur son point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
}

/// Texte posé (S07.3/REQ-01) : une ou plusieurs lignes (`\n`), la première ligne de base au
/// point. Les champs `{project.name}`, `{level.name}` et `{date}` sont remplacés à la lecture
/// (REQ-09).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TextAnnotation {
    pub id: ProjectId,
    /// Point d'accroche, en mm de la vue (plan : repère du niveau ; élévation, coupe : repère
    /// du dessin).
    pub point: [f64; 2],
    #[schemars(length(min = 1))]
    pub text: String,
    /// Hauteur des capitales en mm papier, constante à toute échelle (REQ-02).
    #[schemars(range(min = 0.5, max = 100.0))]
    pub size_mm: f64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub align: TextAlign,
    /// Rotation en degrés, sens trigonométrique.
    #[serde(default, skip_serializing_if = "is_default")]
    pub rotation_deg: f64,
}

/// Point visé par un repère fléché (S07.3/REQ-03, REQ-04).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LeaderTarget {
    /// Point visé ; avec `object_id`, dernière position connue (gardée si l'objet disparaît).
    pub point: [f64; 2],
    /// Objet visé : la pointe suit l'objet quand il bouge (REQ-04).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub object_id: Option<ProjectId>,
    /// Décalage de la pointe depuis le centre de l'emprise de l'objet, en mm.
    #[serde(default, skip_serializing_if = "is_default")]
    pub offset: [f64; 2],
}

/// Repère fléché (S07.3/REQ-03) : flèche du point visé vers un texte.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LeaderAnnotation {
    pub id: ProjectId,
    pub target: LeaderTarget,
    /// Point du texte, en mm de la vue.
    pub text_point: [f64; 2],
    #[schemars(length(min = 1))]
    pub text: String,
    /// Hauteur des capitales en mm papier.
    #[schemars(range(min = 0.5, max = 100.0))]
    pub size_mm: f64,
}

/// Légende des symboles d'une vue (S07.3/REQ-05) : ses entrées sont recalculées à chaque
/// lecture depuis les symboles visibles (REQ-06).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Legend {
    pub id: ProjectId,
    /// Coin haut gauche, en mm de la vue.
    pub point: [f64; 2],
    /// Nombre d'occurrences de chaque symbole (REQ-07).
    #[serde(default, skip_serializing_if = "is_default")]
    pub count: bool,
    /// Catégories de symboles retenues (`electrical`) ; absentes : toutes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub categories: Option<Vec<String>>,
    /// Hauteur des capitales en mm papier.
    #[schemars(range(min = 0.5, max = 100.0))]
    pub size_mm: f64,
}

/// Licence d'une texture ou d'un matériau (S06.7/REQ-08) : identifiant SPDX, auteur, source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MaterialLicense {
    /// Identifiant SPDX (`CC0-1.0`, `CC-BY-4.0`…).
    #[schemars(length(min = 1))]
    pub spdx: String,
    pub author: String,
    /// Adresse d'origine de la texture.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source_url: String,
}

/// Caractéristiques thermiques d'un matériau de couche (S19.3/REQ-01) : conductivité, ou
/// résistance fournie, qui prime. Sans épaisseur donnée, la résistance vaut pour toute épaisseur de
/// la couche (bloc, lame d'air) ; avec, pour cette épaisseur seulement (isolant).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MaterialThermal {
    /// Conductivité thermique λ, en W/(m·K).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub lambda_w_mk: Option<f64>,
    /// Résistance thermique de la couche, en m²·K/W.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub r_m2k_w: Option<f64>,
    /// Épaisseur de la couche pour laquelle la résistance est donnée, en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub r_thickness_mm: Option<f64>,
}

/// Caractéristiques thermiques d'une menuiserie (S19.3/REQ-04).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OpeningThermal {
    /// Coefficient de transmission thermique Uw, en W/(m²·K).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub uw: Option<f64>,
    /// Facteur solaire Sw, de 0 à 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0, max = 1.0))]
    pub sw: Option<f64>,
}

/// Données thermiques du projet (S19.3).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Thermal {
    /// Par identifiant de matériau (bibliothèque ou projet).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub materials: BTreeMap<String, MaterialThermal>,
    /// Par identifiant d'ouverture ou de fenêtre de toit.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub openings: BTreeMap<ProjectId, OpeningThermal>,
    /// Pièces dont l'état chauffé est donné, par identifiant ; les autres suivent leur usage
    /// (garage, cave, combles, véranda : non chauffés) ou, sans usage, leur niveau (cave,
    /// sous-sol, combles : non chauffés).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub heated_rooms: BTreeMap<ProjectId, bool>,
}

impl Thermal {
    pub fn is_empty(&self) -> bool {
        self.materials.is_empty() && self.openings.is_empty() && self.heated_rooms.is_empty()
    }
}

/// Passage de transit d'air d'une porte intérieure (S19.2/REQ-05) : détalonnage ou grille.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AirTransfer {
    /// Hauteur du détalonnage sous le vantail, en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub undercut_mm: Option<f64>,
    /// Grille de transfert dans le vantail ou au-dessus de la porte.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub grille: bool,
}

impl AirTransfer {
    /// La porte laisse passer l'air.
    pub fn passes_air(&self) -> bool {
        self.grille || self.undercut_mm.is_some_and(|u| u > 0.0)
    }
}

/// Données de ventilation du projet (S19.2).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Ventilation {
    /// Par identifiant de porte.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub doors: BTreeMap<ProjectId, AirTransfer>,
}

impl Ventilation {
    pub fn is_empty(&self) -> bool {
        self.doors.is_empty()
    }
}

/// Matériau propre au projet (S06.7/REQ-07).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProjectMaterial {
    /// Identifiant, distinct de ceux de la bibliothèque fournie.
    #[schemars(length(min = 1))]
    pub id: String,
    #[schemars(length(min = 1))]
    pub name: String,
    /// Famille (`paint`, `tile`, `wood`…).
    #[schemars(length(min = 1))]
    pub family: String,
    /// Couleur de base, `#rrggbb`.
    #[schemars(regex(pattern = r"^#[0-9a-fA-F]{6}$"))]
    pub color: String,
    /// Texture : ressource du projet (`assets`), par son identifiant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texture_asset: Option<String>,
    /// Côté d'un motif de la texture, en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub texture_scale_mm: Option<f64>,
    /// Rugosité, de 0 (brillant) à 1 (mat).
    #[schemars(range(min = 0.0, max = 1.0))]
    pub roughness: f64,
    /// Famille de hachure en coupe (`masonry`, `concrete`, `insulation`, `wood`) ou aucune.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hatch: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license: Option<MaterialLicense>,
}

/// Affectations de finitions (S06.7/REQ-03, REQ-04), du moins au plus précis. Les matériaux
/// sont désignés par leur identifiant (bibliothèque ou projet).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Finishes {
    /// Matériau de tout le projet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    /// Par niveau.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub levels: BTreeMap<ProjectId, String>,
    /// Par pièce : son sol, son plafond et les faces des murs qui la bordent.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub rooms: BTreeMap<ProjectId, String>,
    /// Par objet : toutes ses faces.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub objects: BTreeMap<ProjectId, String>,
    /// Par face d'objet, nommée de façon stable (`left`/`right` d'un mur, `floor`/`ceiling`
    /// d'une pièce, `top`/`bottom` d'un plancher).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub faces: BTreeMap<ProjectId, BTreeMap<String, String>>,
    /// Réglage du motif de texture par face d'objet (S06.9) : échelle, rotation, décalage.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub textures: BTreeMap<ProjectId, BTreeMap<String, TextureTransform>>,
}

impl Finishes {
    pub fn is_empty(&self) -> bool {
        self.project.is_none()
            && self.levels.is_empty()
            && self.rooms.is_empty()
            && self.objects.is_empty()
            && self.faces.is_empty()
            && self.textures.is_empty()
    }
}

/// Placement du motif de texture sur une face (S06.9/REQ-04, REQ-05). Les coordonnées de
/// texture sont en mm monde sur le plan de la face ; le motif est tourné de `rotation_deg`,
/// décalé de `offset_mm`, puis répété tous les `scale_mm` (absent : côté du motif du matériau).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TextureTransform {
    /// Côté du motif, en mm ; absent : celui du matériau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub scale_mm: Option<f64>,
    /// Rotation du motif, en degrés (sens trigonométrique sur la face).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub rotation_deg: f64,
    /// Décalage du motif `[u, v]`, en mm.
    #[serde(default, skip_serializing_if = "is_origin")]
    pub offset_mm: [f64; 2],
}

fn is_origin(v: &[f64; 2]) -> bool {
    v[0] == 0.0 && v[1] == 0.0
}
