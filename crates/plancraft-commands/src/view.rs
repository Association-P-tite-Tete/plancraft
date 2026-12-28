//! Vue plan : état d'affichage, caméra 2D et styles (S06.1).
//!
//! `view.plan.set` (modifiante, annulable), `view.show_level`, `view.zoom`, `view.pan`, `view.fit` (session : état
//! d'affichage, hors historique) et `view.get` (lecture). Le rendu lui-même est dans
//! `plancraft-render`, qui lit cet état sans le modifier.
//!
//! Repère : millimètres du projet, x vers la droite, y vers le haut (INV-8). Écran : pixels, y vers
//! le bas. Zoom 1 = « 100 % papier » : un millimètre du dessin à l'échelle de la vue mesure un
//! millimètre à l'écran (96 px par pouce).

use std::collections::BTreeMap;

use plancraft_model::{LengthUnit, Project, ProjectId, ViewPhase};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::project::Workspace;
use crate::{
    CommandError, CommandInfo, Done, Example, Inverse, Mutation, Query, Registry, Session,
};

/// Pixels par millimètre d'écran (96 px par pouce).
pub const PX_PER_MM: f64 = 96.0 / 25.4;
/// Zoom minimal et maximal.
pub const ZOOM_MIN: f64 = 0.01;
pub const ZOOM_MAX: f64 = 1000.0;
/// Identifiant de la vue plan créée avec chaque document.
pub const DEFAULT_VIEW: &str = "plan";
/// Hauteur de coupe par défaut au-dessus du plancher, en mm.
pub const DEFAULT_CUT_HEIGHT: f64 = 1000.0;
/// Étendue cadrée quand le niveau ne contient aucun objet : 10 m × 10 m autour de l'origine.
pub const EMPTY_EXTENT: BBox = [-1000.0, -1000.0, 9000.0, 9000.0];
/// Abords cadrés autour d'un repère de désordre par `view.fit`, en mm de chaque côté.
const DEFECT_SURROUND: f64 = 2000.0;
/// Abords cadrés autour d'un point par `view.fit`, en mm de chaque côté.
const POINT_SURROUND: f64 = 3000.0;
/// Marge laissée autour des objets par `view.fit`, en fraction de la fenêtre.
const FIT_MARGIN: f64 = 0.05;

/// Rectangle `[xmin, ymin, xmax, ymax]` en mm.
pub type BBox = [f64; 4];

/// État d'une vue plan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PlanView {
    /// Niveau affiché ; par défaut le rez-de-chaussée (ou le niveau le plus proche de 0).
    pub level_id: Option<ProjectId>,
    /// Hauteur de coupe au-dessus du plancher du niveau, en mm.
    pub cut_height: f64,
    /// Style d'affichage (`standard`, `electricite`, `plomberie`).
    pub style_id: String,
    /// Dénominateur de l'échelle (50 pour 1:50).
    pub scale: u32,
    /// Grille affichée.
    pub grid: bool,
    /// Point du projet au centre de la fenêtre, en mm.
    pub center: [f64; 2],
    /// Zoom : 1 = 100 % papier à l'échelle de la vue.
    pub zoom: f64,
    /// Taille de la fenêtre en pixels.
    pub viewport: [u32; 2],
    /// Niveau fantôme (S01.8) : niveau dessiné en grisé sous le niveau actif ; absent : aucun.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ghost: Option<Ghost>,
    /// Calques masqués dans cette vue (S01.5/REQ-05).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden_layers: Vec<ProjectId>,
    /// Phase montrée (E16), reprise d'une vue enregistrée (S06.6) ; absente : tous les objets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<ViewPhase>,
    /// Plan de toiture (S24.23) : tous les toits vus de dessus, à la place d'un niveau.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub roof_plan: bool,
    /// Centre et zoom du niveau quitté pour le plan de toiture (S24.23/REQ-07).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_frame: Option<([f64; 2], f64)>,
}

/// Choix du niveau fantôme (S01.8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Ghost {
    /// Niveau voisin du niveau actif : `below` (par défaut) ou `above`.
    Neighbour(Neighbour),
    /// Niveau désigné.
    Level(ProjectId),
}

/// Niveau voisin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Neighbour {
    Below,
    Above,
}

impl Default for PlanView {
    fn default() -> Self {
        Self {
            level_id: None,
            cut_height: DEFAULT_CUT_HEIGHT,
            style_id: "standard".into(),
            scale: 50,
            grid: true,
            center: [4000.0, 4000.0],
            zoom: 1.0,
            viewport: [1280, 800],
            ghost: None,
            hidden_layers: Vec::new(),
            phase: None,
            roof_plan: false,
            level_frame: None,
        }
    }
}

/// Niveau qui porte le toit le plus haut (S24.23) : celui dont dépend un plan de toiture.
pub fn covered_level(p: &Project) -> Option<ProjectId> {
    p.levels
        .iter()
        .filter(|l| !l.roofs.is_empty())
        .max_by(|a, b| a.top().total_cmp(&b.top()))
        .map(|l| l.id)
}

/// Emprise de tous les toits vus de dessus, débords compris (S24.23).
fn roofs_extent(p: &Project) -> Option<BBox> {
    let outlines: Vec<Vec<[f64; 2]>> = p
        .levels
        .iter()
        .flat_map(|l| plancraft_geom::roof::level_roofs(p, l))
        .map(|g| g.eave_outline())
        .collect();
    plancraft_geom::bbox(outlines.iter().flatten())
}

impl PlanView {
    /// Le plan de toiture est affiché : choisi, et le projet a encore un toit.
    pub fn shows_roofs(&self, p: &Project) -> bool {
        self.roof_plan && covered_level(p).is_some()
    }

    /// Passe au plan de toiture, cadré sur les toits, ou revient au niveau et à son cadrage
    /// (S24.23/REQ-07).
    pub(crate) fn set_roof_plan(&mut self, on: bool, p: &Project) {
        if on == self.roof_plan {
            return;
        }
        self.roof_plan = on;
        if on {
            self.level_frame = Some((self.center, self.zoom));
            if let Some(b) = roofs_extent(p) {
                self.fit(b);
            }
        } else if let Some((center, zoom)) = self.level_frame.take() {
            self.center = center;
            self.zoom = zoom;
        }
    }

    /// Pixels d'écran par millimètre du projet.
    pub fn px_per_mm(&self) -> f64 {
        self.zoom * PX_PER_MM / f64::from(self.scale)
    }

    /// Point du projet → pixel de la fenêtre (origine en haut à gauche).
    pub fn to_screen(&self, p: [f64; 2]) -> [f64; 2] {
        let k = self.px_per_mm();
        [
            (p[0] - self.center[0]) * k + f64::from(self.viewport[0]) / 2.0,
            f64::from(self.viewport[1]) / 2.0 - (p[1] - self.center[1]) * k,
        ]
    }

    /// Pixel de la fenêtre → point du projet.
    pub fn to_world(&self, s: [f64; 2]) -> [f64; 2] {
        let k = self.px_per_mm();
        [
            (s[0] - f64::from(self.viewport[0]) / 2.0) / k + self.center[0],
            (f64::from(self.viewport[1]) / 2.0 - s[1]) / k + self.center[1],
        ]
    }

    /// Zoome d'un facteur en gardant `anchor` (point du projet) au même endroit de l'écran
    /// (REQ-06). Le zoom reste dans `[ZOOM_MIN, ZOOM_MAX]`.
    pub fn zoom_at(&mut self, factor: f64, anchor: [f64; 2]) {
        let zoom = (self.zoom * factor).clamp(ZOOM_MIN, ZOOM_MAX);
        let f = zoom / self.zoom;
        self.center = [
            anchor[0] + (self.center[0] - anchor[0]) / f,
            anchor[1] + (self.center[1] - anchor[1]) / f,
        ];
        self.zoom = zoom;
    }

    /// Cadre `bbox` dans la fenêtre, avec une marge (REQ-09).
    pub fn fit(&mut self, bbox: BBox) {
        let w = (bbox[2] - bbox[0]).max(1.0);
        let h = (bbox[3] - bbox[1]).max(1.0);
        let usable = 1.0 - 2.0 * FIT_MARGIN;
        let kx = f64::from(self.viewport[0]) * usable / w;
        let ky = f64::from(self.viewport[1]) * usable / h;
        let k = kx.min(ky);
        self.zoom = (k * f64::from(self.scale) / PX_PER_MM).clamp(ZOOM_MIN, ZOOM_MAX);
        self.center = [(bbox[0] + bbox[2]) / 2.0, (bbox[1] + bbox[3]) / 2.0];
    }

    /// Partie du projet visible dans la fenêtre.
    pub fn visible(&self) -> BBox {
        let a = self.to_world([0.0, f64::from(self.viewport[1])]);
        let b = self.to_world([f64::from(self.viewport[0]), 0.0]);
        [a[0], a[1], b[0], b[1]]
    }

    /// Niveau affiché : celui choisi s'il existe encore, sinon celui dont l'altitude est la plus
    /// proche de 0 (rez-de-chaussée).
    /// Niveau fantôme effectif (REQ-01, REQ-02) : le niveau choisi s'il existe et diffère du
    /// niveau actif, sinon le voisin demandé (immédiatement inférieur ou supérieur).
    pub fn ghost_level(&self, p: &Project) -> Option<ProjectId> {
        if self.shows_roofs(p) {
            return None;
        }
        let active = self.active_level(p)?;
        let elevation = p.levels.iter().find(|l| l.id == active)?.elevation;
        match self.ghost? {
            Ghost::Level(id) => (id != active && p.levels.iter().any(|l| l.id == id)).then_some(id),
            Ghost::Neighbour(Neighbour::Below) => p
                .levels
                .iter()
                .filter(|l| l.elevation < elevation)
                .max_by(|a, b| a.elevation.total_cmp(&b.elevation))
                .map(|l| l.id),
            Ghost::Neighbour(Neighbour::Above) => p
                .levels
                .iter()
                .filter(|l| l.elevation > elevation)
                .min_by(|a, b| a.elevation.total_cmp(&b.elevation))
                .map(|l| l.id),
        }
    }

    pub fn active_level(&self, p: &Project) -> Option<ProjectId> {
        if self.roof_plan {
            if let Some(id) = covered_level(p) {
                return Some(id);
            }
        }
        if let Some(id) = self
            .level_id
            .filter(|id| p.levels.iter().any(|l| l.id == *id))
        {
            return Some(id);
        }
        p.levels
            .iter()
            .min_by(|a, b| a.elevation.abs().total_cmp(&b.elevation.abs()))
            .map(|l| l.id)
    }
}

/// Pas de la grille en mm pour un nombre de pixels par mm : le plus petit pas de la suite
/// 1, 2, 5 × 10ⁿ qui laisse au moins `min_px` pixels entre deux lignes (REQ-10).
pub fn grid_step(px_per_mm: f64, min_px: f64) -> f64 {
    let wanted = min_px / px_per_mm;
    let mut decade = 10f64.powf(wanted.log10().floor());
    loop {
        for m in [1.0, 2.0, 5.0] {
            let step = m * decade;
            if step >= wanted * (1.0 - 1e-9) {
                return step;
            }
        }
        decade *= 10.0;
    }
}

/// Coordonnées du curseur dans l'unité du projet (REQ-13) : `x 2,50 m y 1,00 m` en français.
pub fn format_coords(p: [f64; 2], unit: LengthUnit, lang: &str) -> String {
    format!(
        "x {} y {}",
        format_length(p[0], unit, lang),
        format_length(p[1], unit, lang)
    )
}

/// Longueur en mm affichée dans l'unité donnée, séparateur décimal de la langue.
pub fn format_length(mm: f64, unit: LengthUnit, lang: &str) -> String {
    let comma = !lang.starts_with("en");
    let fix = |v: f64, digits: usize| {
        let s = format!("{v:.digits$}");
        // Pas de « -0,00 » pour une valeur qui s'arrondit à zéro.
        let s = match s.strip_prefix('-') {
            Some(rest) if rest.chars().all(|c| c == '0' || c == '.') => rest.to_owned(),
            _ => s,
        };
        if comma {
            s.replace('.', ",")
        } else {
            s
        }
    };
    match unit {
        LengthUnit::Millimeter => format!("{} mm", fix(mm, 0)),
        LengthUnit::Centimeter => format!("{} cm", fix(mm / 10.0, 1)),
        LengthUnit::Meter => format!("{} m", fix(mm / 1000.0, 2)),
        LengthUnit::FootInch => {
            let inches = mm / 25.4;
            let sign = if inches < 0.0 { "-" } else { "" };
            let total = inches.abs();
            let feet = (total / 12.0).floor();
            let rest = total - feet * 12.0;
            format!("{sign}{feet}′ {}″", fix(rest, 1))
        }
    }
}

/// Étendue des objets d'un niveau, en mm ; `None` pour un niveau vide.
pub fn level_extent(p: &Project, level: ProjectId) -> Option<BBox> {
    let l = p.levels.iter().find(|l| l.id == level)?;
    let rects: Vec<Vec<[f64; 2]>> = l
        .walls
        .iter()
        .map(|w| plancraft_geom::wall_rectangle_typed(w, &p.wall_types))
        .collect();
    plancraft_geom::bbox(rects.iter().flatten())
}

/// Emprise de la parcelle, en mm (S24.15).
fn parcel_extent(p: &Project) -> Option<BBox> {
    plancraft_geom::bbox(p.site.parcel.iter().flat_map(|s| &s.polygon))
}

/// Place en plan d'un objet du rapport thermique qui n'est ni un mur ni une pièce.
fn energy_extent(p: &Project, id: ProjectId) -> Option<Vec<[f64; 2]>> {
    let around = |[x, y]: [f64; 2]| {
        let r = DEFECT_SURROUND;
        vec![[x - r, y - r], [x + r, y + r]]
    };
    for l in &p.levels {
        for w in &l.walls {
            if let Some(o) = w.openings.iter().find(|o| o.id == id) {
                let [a, b] = o.span();
                let t = (a + b) / 2.0 / w.length().max(1.0);
                let at = |i: usize| w.start[i] + (w.end[i] - w.start[i]) * t;
                return Some(around([at(0), at(1)]));
            }
        }
        if let Some(s) = l.slabs.iter().find(|s| s.id == id) {
            return s.polygon.first().cloned();
        }
        if let Some(d) = l.drop_ceilings.iter().find(|d| d.id == id) {
            return plancraft_geom::dropceiling::polygon_of(l, d)
                .first()
                .cloned();
        }
        if let Some(w) = l.roofs.iter().flat_map(|r| &r.windows).find(|w| w.id == id) {
            return Some(around(w.position));
        }
        if l.roofs.iter().any(|r| r.id == id) {
            let all = plancraft_geom::roof::level_roofs(p, l);
            return all
                .iter()
                .find(|g| g.roof_id == id)
                .map(|g| g.eave_outline());
        }
    }
    None
}

/// Emprise des objets désignés (murs, ouvertures, dalles, toitures, fenêtres de toit, pièces,
/// parcelle), ou l'identifiant du premier objet introuvable.
pub fn objects_extent(p: &Project, ids: &[ProjectId]) -> Result<Option<BBox>, ProjectId> {
    let mut rects = Vec::new();
    for id in ids {
        if let Some(w) = p.levels.iter().flat_map(|l| &l.walls).find(|w| w.id == *id) {
            rects.push(plancraft_geom::wall_rectangle_typed(w, &p.wall_types));
            continue;
        }
        // Repère de désordre (S24.19/REQ-10) : ses abords.
        if let Some(d) = p.defects.iter().find(|d| d.id == *id) {
            let [x, y] = d.position;
            let r = DEFECT_SURROUND;
            rects.push(vec![[x - r, y - r], [x + r, y + r]]);
            continue;
        }
        if let Some(s) = p.site.parcel.iter().find(|s| s.id == *id) {
            rects.push(s.polygon.clone());
            continue;
        }
        // Lignes du panneau Énergie (S24.20/REQ-11) : abords d'une ouverture ou d'une fenêtre de
        // toit, contour d'une dalle ou d'une toiture.
        if let Some(ring) = energy_extent(p, *id) {
            rects.push(ring);
            continue;
        }
        // Pièce (S24.7/REQ-03) : son contour extérieur.
        let r = p
            .levels
            .iter()
            .flat_map(|l| &l.rooms)
            .find(|r| r.id == *id)
            .ok_or(*id)?;
        rects.push(r.polygon.first().cloned().unwrap_or_default());
    }
    Ok(plancraft_geom::bbox(rects.iter().flatten()))
}

// --- Styles ----------------------------------------------------------------------------------

/// Type de trait.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum Dash {
    Solid,
    /// Tirets : longueurs en mm papier.
    Dashed {
        on_mm: f64,
        off_mm: f64,
    },
}

/// Apparence d'une catégorie d'objets dans un style (REQ-04).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, JsonSchema)]
pub struct CategoryStyle {
    /// Épaisseur du contour en mm papier (REQ-05).
    pub stroke_mm: f64,
    /// Couleur du contour, RGBA.
    pub color: [u8; 4],
    pub dash: Dash,
    /// Remplissage des parties coupées, RGBA ; `None` : pas de remplissage.
    pub fill: Option<[u8; 4]>,
}

/// Style d'affichage d'une vue : apparence par catégorie, hachures (REQ-03, REQ-04). Styles
/// créés par le projet (INV-4).
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Style {
    pub id: &'static str,
    /// Nom affiché (français, langue de référence).
    pub name: &'static str,
    /// Hachures des parties coupées selon le matériau de chaque couche.
    pub hatching: bool,
    /// Apparence par catégorie (`wall`, `opening`, `electrical`, `furniture`…).
    pub categories: BTreeMap<&'static str, CategoryStyle>,
    /// Apparence d'une catégorie absente de la table.
    pub fallback: CategoryStyle,
}

impl Style {
    /// Apparence d'une catégorie. Une famille d'appareils électriques absente de la table
    /// (`electrical_socket`…) prend l'apparence de `electrical`. `style/catégorie` désigne la
    /// catégorie d'un autre style fourni : sur une feuille, chaque vue garde le sien.
    pub fn category(&self, category: &str) -> CategoryStyle {
        let (style, category) = self.resolve(category);
        style
            .categories
            .get(category)
            .or_else(|| {
                category
                    .starts_with(ELEC_FAMILY_PREFIX)
                    .then(|| style.categories.get("electrical"))
                    .flatten()
            })
            .copied()
            .unwrap_or(style.fallback)
    }

    /// Style et catégorie simple d'une catégorie qui peut nommer son style (`style/catégorie`).
    pub fn resolve<'a, 'c>(&'a self, category: &'c str) -> (&'a Style, &'c str) {
        static STYLES: std::sync::OnceLock<Vec<Style>> = std::sync::OnceLock::new();
        let Some((id, rest)) = category.split_once('/') else {
            return (self, category);
        };
        let found = STYLES.get_or_init(styles).iter().find(|s| s.id == id);
        (found.unwrap_or(self), rest)
    }
}

const BLACK: [u8; 4] = [0, 0, 0, 255];
const LIGHT_GREY: [u8; 4] = [190, 190, 190, 255];
/// Noms des pièces et altitudes sur les plans de métier.
const ROOM_GREY: [u8; 4] = [95, 95, 95, 255];
const WHITE: [u8; 4] = [255, 255, 255, 255];
/// Couleur du niveau fantôme (S01.8).
pub const GHOST: [u8; 4] = [140, 165, 205, 255];
/// Repères d'identifiants superposés aux rendus pour l'IA (S02.4).
const LABEL_BLUE: [u8; 4] = [20, 90, 200, 255];
/// Trait de niveau des élévations (S06.3/REQ-10) : fin, en tirets mixtes.
const LEVEL_MARK: CategoryStyle = CategoryStyle {
    stroke_mm: 0.18,
    color: BLACK,
    dash: Dash::Dashed {
        on_mm: 6.0,
        off_mm: 1.5,
    },
    fill: None,
};

/// Début des catégories de famille d'appareils électriques.
pub const ELEC_FAMILY_PREFIX: &str = "electrical_";
/// Familles d'appareils électriques du plan d'électricité, une couleur chacune : éclairage et
/// commandes, prises, circuits spécialisés, communication, tableau et sécurité.
const ELEC_FAMILIES: [(&str, [u8; 4]); 5] = [
    ("electrical_light", [205, 95, 0, 255]),
    ("electrical_socket", [0, 90, 200, 255]),
    ("electrical_special", [195, 25, 40, 255]),
    ("electrical_network", [0, 125, 65, 255]),
    ("electrical_board", [115, 45, 150, 255]),
];
/// Numéros de circuit près des appareils (S08.3/REQ-08).
const CIRCUIT_BLUE: [u8; 4] = [20, 70, 170, 255];
/// Couleur des cotes temporaires (S07.4), distincte des cotes du dessin.
const TEMPORARY_BLUE: [u8; 4] = [0, 122, 204, 255];
/// Réseaux de plomberie (S09.2/REQ-09) : eau froide en bleu continu, eau chaude en rouge
/// tireté, évacuation en brun épais.
pub const PIPE_COLD: [u8; 4] = [0, 90, 200, 255];
pub const PIPE_HOT: [u8; 4] = [200, 30, 30, 255];
pub const PIPE_WASTE: [u8; 4] = [120, 80, 40, 255];

/// Meubles de cuisine (S10.1) : meubles posés au sol en trait continu, meubles hauts en tireté.
const CABINET_GREY: [u8; 4] = [60, 60, 60, 255];

fn cabinet_wall(color: [u8; 4]) -> CategoryStyle {
    CategoryStyle {
        stroke_mm: 0.18,
        color,
        dash: Dash::Dashed {
            on_mm: 3.0,
            off_mm: 1.5,
        },
        fill: None,
    }
}

/// Surépaisseur des réseaux dans le style plomberie, en mm papier.
const PIPE_EMPHASIS_MM: f64 = 0.25;

/// Styles des trois réseaux de plomberie, dans une couleur donnée ou dans les leurs.
fn pipe_styles(grey: Option<[u8; 4]>) -> [(&'static str, CategoryStyle); 3] {
    [
        ("pipe_cold", solid(0.35, grey.unwrap_or(PIPE_COLD), None)),
        (
            "pipe_hot",
            CategoryStyle {
                stroke_mm: 0.35,
                color: grey.unwrap_or(PIPE_HOT),
                dash: Dash::Dashed {
                    on_mm: 3.0,
                    off_mm: 1.0,
                },
                fill: None,
            },
        ),
        ("pipe_waste", solid(0.6, grey.unwrap_or(PIPE_WASTE), None)),
    ]
}

/// Repères de désordres (S21.3).
const DEFECT_RED: [u8; 4] = [200, 30, 30, 255];
/// Équipements de chauffage et de ventilation (S19.1) : rouge brique.
const HVAC_RED: [u8; 4] = [178, 52, 40, 255];

/// Formes de métré (S17.2) : trait orange, aplat orange clair.
const TAKEOFF: [u8; 4] = [214, 104, 0, 255];
const TAKEOFF_FILL: [u8; 4] = [255, 222, 186, 255];

fn solid(stroke_mm: f64, color: [u8; 4], fill: Option<[u8; 4]>) -> CategoryStyle {
    CategoryStyle {
        stroke_mm,
        color,
        dash: Dash::Solid,
        fill,
    }
}

/// Trait au-dessus du plan de coupe (toiture vue en plan).
const OVERHEAD: CategoryStyle = CategoryStyle {
    stroke_mm: 0.18,
    color: BLACK,
    dash: Dash::Dashed {
        on_mm: 6.0,
        off_mm: 1.5,
    },
    fill: None,
};

/// Styles fournis : `standard` (plan d'architecte, hachures), `electricite` (fond gris clair,
/// appareils électriques colorés par famille), `plomberie`, `lots`, `takeoff` et `toiture` (plan de toiture).
pub fn styles() -> Vec<Style> {
    let standard = Style {
        id: "standard",
        name: "Standard",
        hatching: true,
        categories: BTreeMap::from([
            ("wall", solid(0.5, BLACK, Some(WHITE))),
            ("room", solid(0.0, BLACK, Some([246, 243, 236, 255]))),
            (
                "room_not_closed",
                solid(0.0, BLACK, Some([252, 226, 222, 255])),
            ),
            ("opening", solid(0.25, BLACK, None)),
            ("electrical", solid(0.25, BLACK, None)),
            ("hvac", solid(0.25, HVAC_RED, None)),
            ("circuit_mark", solid(0.18, CIRCUIT_BLUE, None)),
            ("diagram", solid(0.25, BLACK, None)),
            ("furniture", solid(0.18, [90, 90, 90, 255], None)),
            ("cabinet", solid(0.25, CABINET_GREY, None)),
            ("cabinet_wall", cabinet_wall(CABINET_GREY)),
            ("worktop", solid(0.25, BLACK, None)),
            ("worktop_joint", cabinet_wall(BLACK)),
            ("appliance", solid(0.18, CABINET_GREY, None)),
            ("appliance_wall", cabinet_wall(CABINET_GREY)),
            ("slab_opening", solid(0.25, BLACK, None)),
            ("floor_layout", solid(0.1, [150, 150, 150, 255], None)),
            ("guardrail", solid(0.8, BLACK, None)),
            ("stair", solid(0.25, BLACK, None)),
            // Toitures (S15.1) : au-dessus du plan de coupe, en tirets fins.
            ("roof", OVERHEAD),
            ("label", solid(0.35, LABEL_BLUE, None)),
            ("label_background", solid(0.0, WHITE, Some(WHITE))),
            // Élévations (S06.3) : arêtes vues, parties coupées, traits de niveau, repères.
            ("elevation", solid(0.25, BLACK, None)),
            ("elevation_cut", solid(0.7, BLACK, None)),
            // Parement d'une façade : la couleur du matériau suit le nom de la catégorie.
            ("cladding", solid(0.0, WHITE, Some(WHITE))),
            ("level_mark", LEVEL_MARK),
            ("elevation_marker", solid(0.35, BLACK, None)),
            // Coupes (S06.4) : parties coupées (fond blanc sous les hachures, aplat sombre pour
            // les couches minces), ligne de coupe en plan en tirets, extrémités et flèches.
            ("section_cut", solid(0.0, BLACK, Some(WHITE))),
            ("section_thin", solid(0.0, BLACK, Some([60, 60, 60, 255]))),
            (
                "section_line",
                CategoryStyle {
                    stroke_mm: 0.25,
                    color: BLACK,
                    dash: Dash::Dashed {
                        on_mm: 8.0,
                        off_mm: 1.5,
                    },
                    fill: None,
                },
            ),
            ("section_marker", solid(0.6, BLACK, None)),
            // Cadre des feuilles de mise en page (S11.1).
            ("sheet_frame", solid(0.5, BLACK, None)),
            // Plan de masse (S20.3) : bâti projeté en aplat gris, bâti existant et tracés de
            // raccordement en tirets, symboles du terrain en trait fin.
            (
                "siteplan_building",
                solid(0.5, BLACK, Some([150, 150, 150, 255])),
            ),
            (
                "site_building",
                CategoryStyle {
                    stroke_mm: 0.25,
                    color: BLACK,
                    dash: Dash::Dashed {
                        on_mm: 2.0,
                        off_mm: 1.0,
                    },
                    fill: None,
                },
            ),
            (
                "site_network",
                CategoryStyle {
                    stroke_mm: 0.25,
                    color: BLACK,
                    dash: Dash::Dashed {
                        on_mm: 4.0,
                        off_mm: 1.5,
                    },
                    fill: None,
                },
            ),
            ("site_feature", solid(0.25, BLACK, None)),
            ("text", solid(0.18, BLACK, None)),
            // Cotes (S07.1) : lignes fines, extrémités plus marquées.
            ("dimension", solid(0.18, BLACK, None)),
            ("dimension_mark", solid(0.35, BLACK, Some(BLACK))),
            // Textes, repères et légendes (S07.3) : noirs dans tous les styles.
            ("annotation", solid(0.18, BLACK, None)),
            ("annotation_mark", solid(0.18, BLACK, Some(BLACK))),
            // Désordres de visite (S21.3) : repères rouges dans tous les styles.
            ("defect", solid(0.3, DEFECT_RED, Some(WHITE))),
            ("defect_mark", solid(0.3, DEFECT_RED, Some(DEFECT_RED))),
            // Cotes temporaires (S07.4) : couleur d'interface, jamais imprimées comme cotes.
            ("temporary", solid(0.25, TEMPORARY_BLUE, None)),
            (
                "temporary_mark",
                solid(0.35, TEMPORARY_BLUE, Some(TEMPORARY_BLUE)),
            ),
            (
                "height_threshold",
                CategoryStyle {
                    stroke_mm: 0.25,
                    color: [170, 40, 40, 255],
                    dash: Dash::Dashed {
                        on_mm: 3.0,
                        off_mm: 1.5,
                    },
                    fill: None,
                },
            ),
            (
                "hidden",
                CategoryStyle {
                    stroke_mm: 0.18,
                    color: BLACK,
                    dash: Dash::Dashed {
                        on_mm: 2.0,
                        off_mm: 1.0,
                    },
                    fill: None,
                },
            ),
        ]),
        fallback: solid(0.25, BLACK, None),
    };
    let mut standard = standard;
    standard.categories.extend(pipe_styles(None));
    let electricite = Style {
        id: "electricite",
        name: "Électricité",
        hatching: false,
        categories: BTreeMap::from([
            ("wall", solid(0.25, LIGHT_GREY, Some(WHITE))),
            ("room", solid(0.0, BLACK, None)),
            (
                "room_not_closed",
                solid(0.0, BLACK, Some([252, 226, 222, 255])),
            ),
            ("opening", solid(0.18, LIGHT_GREY, None)),
            ("electrical", solid(0.35, BLACK, None)),
            ("hvac", solid(0.18, LIGHT_GREY, None)),
            ("circuit_mark", solid(0.25, CIRCUIT_BLUE, None)),
            ("diagram", solid(0.25, BLACK, None)),
            ("furniture", solid(0.18, LIGHT_GREY, None)),
            ("cabinet", solid(0.18, LIGHT_GREY, None)),
            ("cabinet_wall", cabinet_wall(LIGHT_GREY)),
            ("worktop", solid(0.18, LIGHT_GREY, None)),
            ("worktop_joint", cabinet_wall(LIGHT_GREY)),
            ("appliance", solid(0.18, LIGHT_GREY, None)),
            ("appliance_wall", cabinet_wall(LIGHT_GREY)),
            ("slab_opening", solid(0.18, LIGHT_GREY, None)),
            ("guardrail", solid(0.25, LIGHT_GREY, None)),
            ("stair", solid(0.18, LIGHT_GREY, None)),
            ("roof", solid(0.18, LIGHT_GREY, None)),
            ("label", solid(0.35, LABEL_BLUE, None)),
            ("label_background", solid(0.0, WHITE, Some(WHITE))),
            ("dimension", solid(0.18, BLACK, None)),
            ("dimension_mark", solid(0.25, BLACK, Some(BLACK))),
            // Noms des pièces lisibles sur le fond grisé.
            ("text", solid(0.18, ROOM_GREY, None)),
            // Textes, repères et légendes (S07.3) : noirs dans tous les styles.
            ("annotation", solid(0.18, BLACK, None)),
            ("annotation_mark", solid(0.18, BLACK, Some(BLACK))),
            // Désordres de visite (S21.3) : repères rouges dans tous les styles.
            ("defect", solid(0.3, DEFECT_RED, Some(WHITE))),
            ("defect_mark", solid(0.3, DEFECT_RED, Some(DEFECT_RED))),
            ("temporary", solid(0.25, TEMPORARY_BLUE, None)),
            (
                "temporary_mark",
                solid(0.35, TEMPORARY_BLUE, Some(TEMPORARY_BLUE)),
            ),
            (
                "hidden",
                CategoryStyle {
                    stroke_mm: 0.18,
                    color: LIGHT_GREY,
                    dash: Dash::Dashed {
                        on_mm: 2.0,
                        off_mm: 1.0,
                    },
                    fill: None,
                },
            ),
            (
                "height_threshold",
                CategoryStyle {
                    stroke_mm: 0.25,
                    color: [170, 40, 40, 255],
                    dash: Dash::Dashed {
                        on_mm: 3.0,
                        off_mm: 1.5,
                    },
                    fill: None,
                },
            ),
        ]),
        fallback: solid(0.18, LIGHT_GREY, None),
    };
    let mut electricite = electricite;
    electricite.categories.extend(pipe_styles(Some(LIGHT_GREY)));
    let mut electricite_seule = electricite.clone();
    // Plomberie (S06.6/REQ-04) : comme le style électricité, appareils sanitaires et réseaux en
    // noir, symboles électriques grisés.
    let mut plomberie = electricite.clone();
    plomberie.id = "plomberie";
    plomberie.name = "Plomberie";
    plomberie
        .categories
        .insert("plumbing", solid(0.35, BLACK, None));
    plomberie
        .categories
        .insert("electrical", solid(0.18, LIGHT_GREY, None));
    plomberie
        .categories
        .insert("circuit_mark", solid(0.18, LIGHT_GREY, None));
    // Réseaux au premier plan : traits plus forts que sur le plan d'architecte.
    plomberie
        .categories
        .extend(pipe_styles(None).map(|(id, style)| {
            let stroke_mm = style.stroke_mm + PIPE_EMPHASIS_MM;
            (id, CategoryStyle { stroke_mm, ..style })
        }));
    // Lots (S05.5/REQ-10) : le style standard ; le rendu teinte chaque pièce de la couleur de son
    // lot, les pièces sans lot gardent le fond standard.
    let mut lots = standard.clone();
    lots.id = "lots";
    lots.name = "Lots";
    // Métrés (S17.2/REQ-08) : le style standard, plus les formes de métré en orange (surfaces
    // en aplat clair, longueurs en trait épais tireté) et leurs quantités.
    let mut takeoff = standard.clone();
    takeoff.id = "takeoff";
    takeoff.name = "Métrés";
    takeoff
        .categories
        .insert("takeoff_area", solid(0.35, TAKEOFF, Some(TAKEOFF_FILL)));
    takeoff.categories.insert(
        "takeoff_length",
        CategoryStyle {
            stroke_mm: 0.7,
            color: TAKEOFF,
            dash: Dash::Dashed {
                on_mm: 4.0,
                off_mm: 1.5,
            },
            fill: None,
        },
    );
    takeoff
        .categories
        .insert("takeoff_label", solid(0.25, TAKEOFF, None));
    // Plan de toiture (S15.1/REQ-07) : le style électricité (fond grisé), toiture en trait plein
    // noir.
    let mut toiture = electricite.clone();
    toiture.id = "toiture";
    toiture.name = "Toiture";
    toiture.categories.insert("roof", solid(0.35, BLACK, None));
    toiture
        .categories
        .insert("roof_slope", solid(0.25, BLACK, None));
    // Appareils électriques en couleur dans le seul style électricité : les styles repris
    // au-dessus les gardent grisés.
    electricite_seule
        .categories
        .extend(ELEC_FAMILIES.map(|(family, color)| (family, solid(0.35, color, None))));
    // Cheminement de principe (S08.7) : tirets de la couleur des appareils desservis.
    electricite_seule.categories.extend(
        [
            ("route_supply", "electrical_board", 0.7),
            ("route_light", "electrical_light", 0.3),
            ("route_socket", "electrical_socket", 0.3),
            ("route_special", "electrical_special", 0.3),
            ("route_control", "electrical_light", 0.15),
            ("route_network", "electrical_network", 0.3),
        ]
        .map(|(route, family, stroke_mm)| {
            let color = ELEC_FAMILIES
                .iter()
                .find(|(f, _)| *f == family)
                .map_or(BLACK, |(_, c)| *c);
            let dash = Dash::Dashed {
                on_mm: 2.5,
                off_mm: 1.0,
            };
            (
                route,
                CategoryStyle {
                    stroke_mm,
                    color,
                    dash,
                    fill: None,
                },
            )
        }),
    );
    let electricite = electricite_seule;
    vec![standard, electricite, plomberie, lots, takeoff, toiture]
}

/// Style d'identifiant `id`.
pub fn style(id: &str) -> Option<Style> {
    styles().into_iter().find(|s| s.id == id)
}

// --- Accès aux vues --------------------------------------------------------------------------

pub fn view_not_found(view: &str) -> CommandError {
    CommandError::new("view_not_found")
        .param("view_id", view.to_owned())
        .at("/view_id")
}

pub(crate) fn view_mut<'a>(
    ws: &'a mut Workspace,
    doc: &str,
    view: &str,
) -> Result<&'a mut PlanView, CommandError> {
    ws.doc_mut(doc)?
        .views
        .get_mut(view)
        .ok_or_else(|| view_not_found(view))
}

/// Vue `view` du document `doc`.
pub fn view<'a>(ws: &'a Workspace, doc: &str, view: &str) -> Result<&'a PlanView, CommandError> {
    ws.doc(doc)?
        .views
        .get(view)
        .ok_or_else(|| view_not_found(view))
}

/// Lit `1:50` (ou `50`) : dénominateur d'échelle entre 1 et 100 000.
pub fn parse_scale(s: &str) -> Result<u32, CommandError> {
    let bad = || {
        CommandError::new("invalid_scale")
            .param("scale", s.to_owned())
            .at("/scale")
    };
    let den = s.trim().strip_prefix("1:").unwrap_or(s.trim());
    let v: u32 = den.trim().parse().map_err(|_| bad())?;
    if (1..=100_000).contains(&v) {
        Ok(v)
    } else {
        Err(bad())
    }
}

// --- view.plan.set ---------------------------------------------------------------------------

#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlanSetInput {
    /// Document visé.
    pub doc: String,
    /// Vue visée (`plan` : vue créée avec le document).
    pub view_id: String,
    /// Niveau affiché.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
    /// Hauteur de coupe au-dessus du plancher, en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub cut_height: Option<f64>,
    /// Style d'affichage : `standard`, `electricite` ou `plomberie`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style_id: Option<String>,
    /// Échelle `1:50`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<String>,
    /// Grille affichée.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grid: Option<bool>,
    /// Taille de la fenêtre en pixels `[largeur, hauteur]`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 2, max = 2))]
    pub viewport: Option<Vec<u32>>,
    /// Plan de toiture : tous les toits vus de dessus, quel que soit leur niveau. Choisir un
    /// niveau en sort.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roof_plan: Option<bool>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ViewOutput {
    pub view_id: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct PlanSetOutput {
    pub view_id: String,
    /// Le plan de toiture est affiché.
    pub roof_plan: bool,
}

pub struct ViewPlanSet;
impl CommandInfo for ViewPlanSet {
    type Input = PlanSetInput;
    type Output = PlanSetOutput;
    const NAME: &'static str = "view.plan.set";
    const SUMMARY_KEY: &'static str = "view-plan-set-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "view_not_found",
        "level_not_found",
        "roof_not_found",
        "style_not_found",
        "invalid_scale",
    ];
}
impl Mutation<Workspace> for ViewPlanSet {
    fn run(
        &self,
        input: PlanSetInput,
        ws: &mut Workspace,
    ) -> Result<Done<PlanSetOutput>, CommandError> {
        if let Some(id) = input.level_id {
            check_level(&ws.doc(&input.doc)?.project, id)?;
        }
        if let Some(s) = &input.style_id {
            if style(s).is_none() {
                return Err(CommandError::new("style_not_found")
                    .param("style_id", s.clone())
                    .at("/style_id"));
            }
        }
        let scale = input.scale.as_deref().map(parse_scale).transpose()?;
        let project = ws.doc(&input.doc)?.project.clone();
        if input.roof_plan == Some(true) && covered_level(&project).is_none() {
            return Err(crate::roof::no_roof("/roof_plan"));
        }
        let v = view_mut(ws, &input.doc, &input.view_id)?;
        let before = v.clone();
        // L'inverse remet le niveau effectivement affiché (le repli par défaut compris).
        let before_level = before.level_id.or_else(|| before.active_level(&project));
        if let Some(on) = input.roof_plan.or(input.level_id.map(|_| false)) {
            v.set_roof_plan(on, &project);
        }
        if input.level_id.is_some() {
            v.level_id = input.level_id;
        }
        if let Some(c) = input.cut_height {
            v.cut_height = c;
        }
        if let Some(s) = &input.style_id {
            v.style_id = s.clone();
        }
        if let Some(s) = scale {
            v.scale = s;
        }
        if let Some(g) = input.grid {
            v.grid = g;
        }
        if let Some(vp) = &input.viewport {
            v.viewport = [vp[0].max(1), vp[1].max(1)];
        }
        Ok(Done {
            output: PlanSetOutput {
                view_id: input.view_id.clone(),
                roof_plan: v.roof_plan,
            },
            inverse: Inverse::new(
                Self::NAME,
                PlanSetInput {
                    doc: input.doc,
                    view_id: input.view_id,
                    level_id: before_level,
                    cut_height: Some(before.cut_height),
                    style_id: Some(before.style_id),
                    scale: Some(format!("1:{}", before.scale)),
                    grid: Some(before.grid),
                    viewport: Some(before.viewport.to_vec()),
                    roof_plan: Some(before.roof_plan),
                },
            ),
        })
    }
}

// --- view.show_level -------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ShowLevelInput {
    /// Document visé.
    pub doc: String,
    /// Vue visée.
    pub view_id: String,
    /// Niveau à montrer ; absent : le plan de toiture.
    #[serde(default)]
    pub level_id: Option<ProjectId>,
}

/// Change ce que montre la vue plan sans toucher au projet : ni opération d'historique, ni
/// projet modifié, ni opérations à rétablir perdues.
pub struct ViewShowLevel;
impl CommandInfo for ViewShowLevel {
    type Input = ShowLevelInput;
    type Output = PlanSetOutput;
    const NAME: &'static str = "view.show_level";
    const SUMMARY_KEY: &'static str = "view-show-level-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "view_not_found",
        "level_not_found",
        "roof_not_found",
    ];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "view_id": "plan", "level_id": "01a24f84-4c00-7000-8000-000000000002"}"#,
        output: r#"{"view_id": "plan", "roof_plan": false}"#,
    }];
}
impl Session<Workspace> for ViewShowLevel {
    fn run(
        &self,
        input: ShowLevelInput,
        ws: &mut Workspace,
    ) -> Result<PlanSetOutput, CommandError> {
        let p = ws.doc(&input.doc)?.project.clone();
        match input.level_id {
            Some(id) => check_level(&p, id)?,
            None if covered_level(&p).is_none() => return Err(crate::roof::no_roof("")),
            None => {}
        }
        let v = view_mut(ws, &input.doc, &input.view_id)?;
        v.set_roof_plan(input.level_id.is_none(), &p);
        if input.level_id.is_some() {
            v.level_id = input.level_id;
        }
        Ok(PlanSetOutput {
            view_id: input.view_id,
            roof_plan: v.roof_plan,
        })
    }
}

/// Le niveau `id` existe dans le projet.
fn check_level(p: &Project, id: ProjectId) -> Result<(), CommandError> {
    if p.levels.iter().any(|l| l.id == id) {
        return Ok(());
    }
    Err(CommandError::new("level_not_found")
        .param("level_id", id.to_string())
        .at("/level_id"))
}

// --- view.get --------------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ViewRef {
    /// Document visé.
    pub doc: String,
    /// Vue visée.
    pub view_id: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct GetOutput {
    pub view_id: String,
    /// Niveau affiché (après repli sur le rez-de-chaussée).
    pub level_id: Option<ProjectId>,
    pub cut_height: f64,
    pub style_id: String,
    /// Échelle `1:50`.
    pub scale: String,
    pub grid: bool,
    pub center: [f64; 2],
    pub zoom: f64,
    pub viewport: [u32; 2],
    /// Partie visible `[xmin, ymin, xmax, ymax]` en mm.
    pub visible: BBox,
    /// Pas de la grille en mm.
    pub grid_step: f64,
    /// Choix du niveau fantôme (`below`, `above` ou un identifiant) ; absent : aucun.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ghost: Option<Ghost>,
    /// Niveau fantôme effectivement dessiné.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ghost_level_id: Option<ProjectId>,
    /// Calques masqués dans la vue (S01.5).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hidden_layers: Vec<ProjectId>,
    /// Phase montrée (S06.6, E16).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phase: Option<ViewPhase>,
    /// Le plan de toiture est affiché ; `level_id` est alors le niveau que couvre le toit le plus
    /// haut.
    pub roof_plan: bool,
}

/// Écart minimal entre deux lignes de grille, en pixels.
pub const GRID_MIN_PX: f64 = 12.0;

pub struct ViewGet;
impl CommandInfo for ViewGet {
    type Input = ViewRef;
    type Output = GetOutput;
    const NAME: &'static str = "view.get";
    const SUMMARY_KEY: &'static str = "view-get-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "view_not_found"];
}
impl Query<Workspace> for ViewGet {
    fn run(&self, input: ViewRef, ws: &Workspace) -> Result<GetOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let v = view(ws, &input.doc, &input.view_id)?;
        Ok(GetOutput {
            level_id: v.active_level(p),
            cut_height: v.cut_height,
            style_id: v.style_id.clone(),
            scale: format!("1:{}", v.scale),
            grid: v.grid,
            center: v.center,
            zoom: v.zoom,
            viewport: v.viewport,
            visible: v.visible(),
            grid_step: grid_step(v.px_per_mm(), GRID_MIN_PX),
            ghost: v.ghost,
            ghost_level_id: v.ghost_level(p),
            hidden_layers: v.hidden_layers.clone(),
            phase: v.phase,
            roof_plan: v.shows_roofs(p),
            view_id: input.view_id,
        })
    }
}

// --- view.zoom -------------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ZoomInput {
    /// Document visé.
    pub doc: String,
    /// Vue visée.
    pub view_id: String,
    /// Facteur multiplicatif (2 : deux fois plus grand).
    #[schemars(range(min = 0.0001, max = 10000.0))]
    pub factor: f64,
    /// Point du projet qui reste fixe à l'écran, en mm ; par défaut le centre de la vue.
    #[serde(default)]
    pub center: Option<[f64; 2]>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ZoomOutput {
    pub view_id: String,
    /// Zoom obtenu (1 = 100 % papier), borné entre 0,01 et 1 000.
    pub zoom: f64,
}

pub struct ViewZoom;
impl CommandInfo for ViewZoom {
    type Input = ZoomInput;
    type Output = ZoomOutput;
    const NAME: &'static str = "view.zoom";
    const SUMMARY_KEY: &'static str = "view-zoom-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "view_not_found"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "view_id": "plan", "factor": 2}"#,
        output: r#"{"view_id": "plan", "zoom": 2.0}"#,
    }];
}
impl Session<Workspace> for ViewZoom {
    fn run(&self, input: ZoomInput, ws: &mut Workspace) -> Result<ZoomOutput, CommandError> {
        let v = view_mut(ws, &input.doc, &input.view_id)?;
        let anchor = input.center.unwrap_or(v.center);
        v.zoom_at(input.factor, anchor);
        Ok(ZoomOutput {
            zoom: v.zoom,
            view_id: input.view_id,
        })
    }
}

// --- view.pan --------------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PanInput {
    /// Document visé.
    pub doc: String,
    /// Vue visée.
    pub view_id: String,
    /// Déplacement du centre de la vue vers la droite, en mm du projet.
    pub dx: f64,
    /// Déplacement du centre de la vue vers le haut, en mm du projet.
    pub dy: f64,
}

pub struct ViewPan;
impl CommandInfo for ViewPan {
    type Input = PanInput;
    type Output = ViewOutput;
    const NAME: &'static str = "view.pan";
    const SUMMARY_KEY: &'static str = "view-pan-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "view_not_found"];
}
impl Session<Workspace> for ViewPan {
    fn run(&self, input: PanInput, ws: &mut Workspace) -> Result<ViewOutput, CommandError> {
        let v = view_mut(ws, &input.doc, &input.view_id)?;
        v.center = [v.center[0] + input.dx, v.center[1] + input.dy];
        Ok(ViewOutput {
            view_id: input.view_id,
        })
    }
}

// --- view.fit --------------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FitInput {
    /// Document visé.
    pub doc: String,
    /// Vue visée.
    pub view_id: String,
    /// Objets à cadrer ; par défaut tous les objets du niveau affiché.
    #[serde(default)]
    pub object_ids: Option<Vec<ProjectId>>,
    /// Point du niveau affiché à cadrer avec ses abords, en mm, à la place d'objets.
    #[serde(default)]
    pub point: Option<[f64; 2]>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct FitOutput {
    pub view_id: String,
    /// Rectangle cadré `[xmin, ymin, xmax, ymax]` en mm ; niveau vide : la parcelle, à
    /// défaut 10 m × 10 m depuis l'origine.
    pub bbox: BBox,
}

pub struct ViewFit;
impl CommandInfo for ViewFit {
    type Input = FitInput;
    type Output = FitOutput;
    const NAME: &'static str = "view.fit";
    const SUMMARY_KEY: &'static str = "view-fit-summary";
    const ERRORS: &'static [&'static str] =
        &["doc_not_found", "view_not_found", "object_not_found"];
}
impl Session<Workspace> for ViewFit {
    fn run(&self, input: FitInput, ws: &mut Workspace) -> Result<FitOutput, CommandError> {
        let p = ws.doc(&input.doc)?.project.clone();
        let v = view_mut(ws, &input.doc, &input.view_id)?;
        let chosen = match input.object_ids.as_deref() {
            Some(ids) => objects_extent(&p, ids).map_err(|id| {
                let i = ids.iter().position(|x| *x == id).unwrap_or(0);
                CommandError::new("object_not_found")
                    .param("object_id", id.to_string())
                    .at(format!("/object_ids/{i}"))
            })?,
            None if input.point.is_some() => input.point.map(|[x, y]| {
                let r = POINT_SURROUND;
                [x - r, y - r, x + r, y + r]
            }),
            None if v.shows_roofs(&p) => roofs_extent(&p),
            None => v.active_level(&p).and_then(|l| level_extent(&p, l)),
        };
        let bbox = chosen.or_else(|| parcel_extent(&p)).unwrap_or(EMPTY_EXTENT);
        v.fit(bbox);
        Ok(FitOutput {
            view_id: input.view_id,
            bbox,
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(ViewPlanSet)?;
    reg.register_session(ViewShowLevel)?;
    reg.register_query(ViewGet)?;
    reg.register_session(ViewZoom)?;
    reg.register_session(ViewPan)?;
    reg.register_session(ViewFit)?;
    reg.register_mutation(ViewSetGhostLevel)
}

// --- view.set_ghost_level --------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GhostInput {
    /// Document visé.
    pub doc: String,
    /// Vue visée.
    pub view_id: String,
    /// Niveau fantôme : identifiant d'un niveau, `below` (niveau immédiatement inférieur),
    /// `above` (immédiatement supérieur), ou `null` pour ne plus afficher de fantôme.
    pub ghost_level_id: Option<Ghost>,
}

pub struct ViewSetGhostLevel;
impl CommandInfo for ViewSetGhostLevel {
    type Input = GhostInput;
    type Output = ViewOutput;
    const NAME: &'static str = "view.set_ghost_level";
    const SUMMARY_KEY: &'static str = "view-set-ghost-level-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "view_not_found", "level_not_found"];
}
impl Mutation<Workspace> for ViewSetGhostLevel {
    fn run(&self, input: GhostInput, ws: &mut Workspace) -> Result<Done<ViewOutput>, CommandError> {
        if let Some(Ghost::Level(id)) = input.ghost_level_id {
            if !ws
                .doc(&input.doc)?
                .project
                .levels
                .iter()
                .any(|l| l.id == id)
            {
                return Err(CommandError::new("level_not_found")
                    .param("level_id", id.to_string())
                    .at("/ghost_level_id"));
            }
        }
        let v = view_mut(ws, &input.doc, &input.view_id)?;
        let before = std::mem::replace(&mut v.ghost, input.ghost_level_id);
        Ok(Done {
            output: ViewOutput {
                view_id: input.view_id.clone(),
            },
            inverse: Inverse::new(
                Self::NAME,
                GhostInput {
                    doc: input.doc,
                    view_id: input.view_id,
                    ghost_level_id: before,
                },
            ),
        })
    }
}

/// Style du niveau fantôme (S01.8/REQ-03) : traits fins gris-bleu, sans remplissage ni hachure,
/// dessinés par-dessus le niveau actif pour rester visibles dans les pièces.
pub fn ghost_style() -> Style {
    Style {
        id: "ghost",
        name: "Fantôme",
        hatching: false,
        categories: BTreeMap::new(),
        fallback: solid(0.18, GHOST, None),
    }
}

/// Vues créées avec chaque document : une vue plan `plan`.
pub fn default_views() -> BTreeMap<String, PlanView> {
    BTreeMap::from([(DEFAULT_VIEW.to_owned(), PlanView::default())])
}
