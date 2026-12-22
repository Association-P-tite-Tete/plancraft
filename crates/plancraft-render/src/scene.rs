//! Scène de la vue plan : ce qu'il faut dessiner, indépendamment du GPU.
//!
//! Chaque objet du modèle se traduit en éléments de scène (contour, couches coupées avec leur
//! matériau, catégorie) : [`crate::model::plan_scene`] pour les murs (S03.1) ; chaque nouvel objet
//! y ajoute sa traduction. La vue ne fait que lire.

use plancraft_model::ProjectId;

/// Point en mm du projet.
pub type Point = [f64; 2];

/// Forme d'un élément.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// Polygone fermé (contour d'une partie coupée : mur, poteau).
    Polygon(Vec<Point>),
    /// Ligne brisée ouverte (symbole, débattement, trait de mobilier).
    Polyline(Vec<Point>),
}

impl Shape {
    pub fn points(&self) -> &[Point] {
        match self {
            Shape::Polygon(p) | Shape::Polyline(p) => p,
        }
    }
}

/// Couche coupée d'un élément (maçonnerie, isolant…), remplie par la hachure de son matériau.
#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub polygon: Vec<Point>,
    /// Matériau (`masonry`, `concrete`, `insulation`, `wood`, `plaster`).
    pub material: String,
}

/// Élément de scène. Un élément d'identifiant nul ([`ProjectId::nil`]) est un tracé
/// d'ensemble qui ne se sélectionne pas.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    /// Objet du modèle dessiné par cet élément (sélection, survol).
    pub object_id: ProjectId,
    /// Niveau de l'objet (REQ-01).
    pub level_id: ProjectId,
    /// Catégorie, qui choisit l'apparence dans le style (`wall`, `opening`, `electrical`…).
    pub category: String,
    pub shape: Shape,
    /// Couches coupées, dessinées dans l'ordre ; vide pour un élément sans épaisseur.
    pub layers: Vec<Layer>,
    /// Tracer le contour de la forme. Les morceaux de murs n'en ont pas : le contour d'ensemble
    /// des murs raccordés est un élément à part, sans traits intérieurs aux raccords.
    pub stroke: bool,
    /// Version de l'objet : le pavage mis en cache est refait quand elle change.
    pub version: u64,
    /// Texte posé (S11.3) : l'élément ne se dessine pas, il situe le texte dont les traits sont
    /// des éléments voisins. Forme : ligne brisée `[début de la ligne de base, fin de la ligne de
    /// base, haut du début]`. L'export PDF y écrit le texte, sélectionnable.
    pub text: Option<String>,
}

impl Item {
    /// Rectangle englobant `[xmin, ymin, xmax, ymax]`.
    pub fn bbox(&self) -> [f64; 4] {
        bbox(
            self.shape
                .points()
                .iter()
                .chain(self.layers.iter().flat_map(|l| l.polygon.iter())),
        )
    }
}

/// Rectangle englobant d'une suite de points (`[0; 4]` si vide).
pub fn bbox<'a>(points: impl Iterator<Item = &'a Point>) -> [f64; 4] {
    let mut b = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for p in points {
        b[0] = b[0].min(p[0]);
        b[1] = b[1].min(p[1]);
        b[2] = b[2].max(p[0]);
        b[3] = b[3].max(p[1]);
    }
    if b[0].is_finite() {
        b
    } else {
        [0.0; 4]
    }
}

/// Apparence d'un état de phase (S16.1) : elle remplace couleur, trait et remplissage de la
/// catégorie des éléments dont la catégorie porte le suffixe `@<état>` (`wall@demolished`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaseLook {
    pub color: [u8; 4],
    pub dash: plancraft_commands::view::Dash,
    pub hatch: plancraft_model::PhaseHatch,
}

/// Catégorie sans le suffixe d'état de phase.
pub fn base_category(category: &str) -> &str {
    category.split_once('@').map_or(category, |(c, _)| c)
}

/// Catégorie seule : sans le style nommé en tête (`plomberie/pipe_cold`) ni l'état de phase.
pub fn plain_category(category: &str) -> &str {
    let c = base_category(category);
    c.split_once('/').map_or(c, |(_, c)| c)
}

/// Scène d'un projet : tous ses éléments, tous niveaux confondus.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Scene {
    pub items: Vec<Item>,
    /// Apparence de chaque état de phase (`kept`, `demolished`, `new`) d'une vue de phase.
    pub phase_looks: std::collections::BTreeMap<String, PhaseLook>,
}

impl Scene {
    /// Éléments du niveau `level` (REQ-01).
    pub fn on_level(&self, level: ProjectId) -> impl Iterator<Item = (usize, &Item)> {
        self.items
            .iter()
            .enumerate()
            .filter(move |(_, i)| i.level_id == level)
    }
}

/// Distance d'un point à un segment.
pub fn segment_distance(p: Point, a: Point, b: Point) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len2 = dx * dx + dy * dy;
    let t = if len2 == 0.0 {
        0.0
    } else {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0)
    };
    let (x, y) = (a[0] + t * dx, a[1] + t * dy);
    ((p[0] - x).powi(2) + (p[1] - y).powi(2)).sqrt()
}

/// Point dans un polygone (règle pair-impair).
pub fn contains(polygon: &[Point], p: Point) -> bool {
    let mut inside = false;
    let n = polygon.len();
    for i in 0..n {
        let (a, b) = (polygon[i], polygon[(i + n - 1) % n]);
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            inside = !inside;
        }
    }
    inside
}
