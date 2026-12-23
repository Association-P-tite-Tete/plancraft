//! Feuilles de mise en page et fenêtres de vue à l'échelle (S11.1).
//!
//! Une feuille (A4 à A0 ou format personnalisé, portrait ou paysage) a des marges et un cadre ;
//! ses fenêtres de vue posent une vue enregistrée (S06.6), une élévation (S06.3) ou une coupe
//! (S06.4) dans un rectangle de la feuille, à l'échelle de la vue ou à une échelle choisie. Le
//! projet ne garde que ces réglages : le dessin est recalculé depuis le modèle à chaque lecture
//! (REQ-10), par `plancraft_render::sheet` (même scène vectorielle pour l'écran et l'export).
//!
//! Repère d'une feuille : millimètres papier, origine au coin bas gauche, `y` vers le haut. Un
//! point `m` du modèle va en `centre du cadre + (m − centre de la vue) / échelle` (REQ-06).

use plancraft_model::{
    Elevation, Orientation, PaperFormat, Project, ProjectId, SavedView, Section, Sheet,
    ViewNetwork, Viewport, DEFAULT_SHEET_MARGIN,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::file::{Nothing, Warning};
use crate::project::Workspace;
use crate::view::{parse_scale, PlanView};
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

/// Échelles proposées (REQ-05), en dénominateurs ; toute autre échelle entière est acceptée
/// (échelle libre).
pub const SCALES: [u32; 7] = [5, 10, 20, 50, 100, 200, 500];
/// Plus grand côté d'un format personnalisé, en mm.
pub const MAX_PAPER_SIDE: f64 = 5000.0;
/// Tolérance du débordement, en mm papier.
const CLIP_TOLERANCE: f64 = 0.01;

fn invalid(command: &str, path: &str, detail: &str) -> CommandError {
    CommandError::new(crate::codes::INVALID_INPUT)
        .param("command", command.to_owned())
        .param("field", path.to_owned())
        .param("detail", detail.to_owned())
        .at(path.to_owned())
}

pub fn sheet_not_found(id: ProjectId) -> CommandError {
    CommandError::new("sheet_not_found")
        .param("sheet_id", id.to_string())
        .at("/sheet_id")
}

pub fn viewport_not_found(id: ProjectId) -> CommandError {
    CommandError::new("viewport_not_found")
        .param("viewport_id", id.to_string())
        .at("/viewport_id")
}

/// Feuille `id`.
pub fn find(p: &Project, id: ProjectId) -> Result<&Sheet, CommandError> {
    p.sheets
        .iter()
        .find(|s| s.id == id)
        .ok_or_else(|| sheet_not_found(id))
}

/// Feuille désignée par un identifiant de vue (texte), s'il en est une (`view.render`).
pub fn by_view<'a>(p: &'a Project, view: &str) -> Option<&'a Sheet> {
    let id: ProjectId = view.parse().ok()?;
    p.sheets.iter().find(|s| s.id == id)
}

/// Place `(feuille, fenêtre)` de la fenêtre de vue `id`.
fn locate(p: &Project, id: ProjectId) -> Result<(usize, usize), CommandError> {
    p.sheets
        .iter()
        .enumerate()
        .find_map(|(i, s)| s.viewports.iter().position(|v| v.id == id).map(|j| (i, j)))
        .ok_or_else(|| viewport_not_found(id))
}

/// Vue posée sur au moins une feuille (S06.6/REQ-09).
pub fn uses_view(p: &Project, view: ProjectId) -> bool {
    p.sheets
        .iter()
        .any(|s| s.viewports.iter().any(|v| v.view_id == view))
}

/// Vue qu'une fenêtre peut poser.
#[derive(Debug, Clone, Copy)]
pub enum PlacedView<'a> {
    /// Vue enregistrée (S06.6), en plan.
    Plan(&'a SavedView),
    Elevation(&'a Elevation),
    Section(&'a Section),
    /// Schéma unifilaire d'un tableau électrique (S08.3), dessiné à l'échelle 1:1.
    Diagram(&'a plancraft_model::ElecPanel),
    /// Plan de masse (S20.3).
    SitePlan(&'a plancraft_model::SitePlan),
}

impl PlacedView<'_> {
    /// Échelle propre de la vue.
    pub fn scale(&self) -> u32 {
        match self {
            Self::Plan(v) => v.scale,
            Self::Elevation(e) => e.scale,
            Self::Section(s) => s.scale,
            Self::Diagram(_) => 1,
            Self::SitePlan(s) => s.scale,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Self::Plan(v) => &v.name,
            Self::Elevation(e) => &e.name,
            Self::Section(s) => &s.name,
            Self::Diagram(d) => &d.name,
            Self::SitePlan(s) => &s.name,
        }
    }

    pub fn kind(&self) -> PlacedKind {
        match self {
            Self::Plan(_) => PlacedKind::Plan,
            Self::Elevation(_) => PlacedKind::Elevation,
            Self::Section(_) => PlacedKind::Section,
            Self::Diagram(_) => PlacedKind::Diagram,
            Self::SitePlan(_) => PlacedKind::SitePlan,
        }
    }
}

/// Sorte de vue posée.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PlacedKind {
    Plan,
    Elevation,
    Section,
    /// Schéma unifilaire d'un tableau électrique (S08.3).
    Diagram,
    /// Plan de masse (S20.3).
    SitePlan,
    /// La vue posée n'existe plus (élévation ou coupe supprimée) : cadre vide.
    Missing,
}

/// Vue enregistrée, élévation, coupe ou schéma unifilaire d'identifiant `id`.
pub fn placed_view(p: &Project, id: ProjectId) -> Option<PlacedView<'_>> {
    if let Some(v) = p.views.iter().find(|v| v.id == id) {
        return Some(PlacedView::Plan(v));
    }
    if let Some(e) = p.elevations.iter().find(|e| e.id == id) {
        return Some(PlacedView::Elevation(e));
    }
    if let Some(s) = p.sections.iter().find(|s| s.id == id) {
        return Some(PlacedView::Section(s));
    }
    if let Some(s) = p.site.plans.iter().find(|s| s.id == id) {
        return Some(PlacedView::SitePlan(s));
    }
    p.electrical_panels
        .iter()
        .find(|x| x.id == id)
        .map(PlacedView::Diagram)
}

/// Niveau dessiné par une vue enregistrée posée sur une feuille : le sien, sinon le niveau le
/// plus proche de l'altitude 0.
pub fn plan_level(p: &Project, v: &SavedView) -> Option<ProjectId> {
    PlanView {
        level_id: v.level_id,
        ..PlanView::default()
    }
    .active_level(p)
}

fn union(a: Option<[f64; 4]>, b: [f64; 4]) -> Option<[f64; 4]> {
    if !b.iter().all(|x| x.is_finite()) {
        return a;
    }
    Some(a.map_or(b, |a| {
        [
            a[0].min(b[0]),
            a[1].min(b[1]),
            a[2].max(b[2]),
            a[3].max(b[3]),
        ]
    }))
}

/// Étendue du dessin d'une vue, en mm du modèle (ou du repère du dessin pour une élévation ou une
/// coupe) : objets du niveau, limités au cadrage de la vue s'il y en a un, ou dessin entier.
/// Aucune si la vue est vide. `width` : largeur de la fenêtre où elle est posée, en mm du dessin.
pub fn view_extent(p: &Project, v: PlacedView<'_>, width: f64) -> Option<[f64; 4]> {
    match v {
        PlacedView::Plan(s) => {
            let level = plan_level(p, s)?;
            let level = p.levels.iter().find(|l| l.id == level)?;
            let objects = crate::describe::level_objects(p, level)
                .iter()
                .fold(None, |acc, o| union(acc, o.bbox))?;
            match s.bbox {
                None => Some(objects),
                Some(b) => {
                    let i = [
                        objects[0].max(b[0]),
                        objects[1].max(b[1]),
                        objects[2].min(b[2]),
                        objects[3].min(b[3]),
                    ];
                    (i[2] > i[0] && i[3] > i[1]).then_some(i)
                }
            }
        }
        PlacedView::Elevation(e) => crate::elevation::drawing(p, e)
            .ok()
            .and_then(|d| union(None, d.bbox)),
        PlacedView::Section(s) => crate::section::drawing(p, s)
            .ok()
            .and_then(|d| union(None, d.bbox)),
        PlacedView::Diagram(x) => {
            union(None, crate::elec_circuit::diagram_within(p, x, width).bbox)
        }
        // Parcelle, et à sa droite la place de la flèche nord (environ 25 mm sur le papier).
        PlacedView::SitePlan(sp) => {
            let parcel = p.site.parcel.as_ref()?;
            let b = parcel
                .polygon
                .iter()
                .fold(None, |acc, q| union(acc, [q[0], q[1], q[0], q[1]]))?;
            Some([b[0], b[1], b[2] + 25.0 * f64::from(sp.scale), b[3]])
        }
    }
}

/// Mise en place d'une fenêtre de vue : échelle et centre effectifs, cadre sur la feuille.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    /// Dénominateur de l'échelle.
    pub scale: u32,
    /// Point du dessin au centre du cadre.
    pub center: [f64; 2],
    /// Cadre `[x, y, largeur, hauteur]` sur la feuille, en mm.
    pub rect: [f64; 4],
}

impl Placement {
    /// Point du dessin → point de la feuille (REQ-06 : longueur divisée par l'échelle).
    pub fn to_paper(&self, m: [f64; 2]) -> [f64; 2] {
        let k = f64::from(self.scale);
        [
            self.rect[0] + self.rect[2] / 2.0 + (m[0] - self.center[0]) / k,
            self.rect[1] + self.rect[3] / 2.0 + (m[1] - self.center[1]) / k,
        ]
    }

    /// Cadre sur la feuille `[xmin, ymin, xmax, ymax]`.
    pub fn clip(&self) -> [f64; 4] {
        let r = self.rect;
        [r[0], r[1], r[0] + r[2], r[1] + r[3]]
    }

    /// Partie du dessin visible dans le cadre `[xmin, ymin, xmax, ymax]`.
    pub fn window(&self) -> [f64; 4] {
        let k = f64::from(self.scale);
        let (hw, hh) = (self.rect[2] / 2.0 * k, self.rect[3] / 2.0 * k);
        [
            self.center[0] - hw,
            self.center[1] - hh,
            self.center[0] + hw,
            self.center[1] + hh,
        ]
    }

    /// Le dessin d'étendue `extent` déborde du cadre (REQ-09).
    pub fn overflows(&self, extent: [f64; 4]) -> bool {
        let a = self.to_paper([extent[0], extent[1]]);
        let b = self.to_paper([extent[2], extent[3]]);
        let c = self.clip();
        a[0] < c[0] - CLIP_TOLERANCE
            || a[1] < c[1] - CLIP_TOLERANCE
            || b[0] > c[2] + CLIP_TOLERANCE
            || b[1] > c[3] + CLIP_TOLERANCE
    }
}

/// Mise en place d'une fenêtre : échelle de la fenêtre ou de la vue, centre réglé ou centre du
/// dessin. Aucune si la vue posée n'existe plus.
pub fn placement<'a>(
    p: &'a Project,
    vp: &Viewport,
) -> Option<(Placement, PlacedView<'a>, Option<[f64; 4]>)> {
    let v = placed_view(p, vp.view_id)?;
    let scale = vp.scale.unwrap_or_else(|| v.scale());
    let extent = view_extent(p, v, vp.rect_mm[2] * f64::from(scale));
    let center = vp.center.unwrap_or_else(|| {
        let Some(e) = extent else {
            return [0.0, 0.0];
        };
        // Schéma plus haut que la fenêtre : l'arrivée et les premières rangées restent visibles.
        let half = vp.rect_mm[3] / 2.0 * f64::from(scale);
        let y = match v {
            PlacedView::Diagram(_) if e[3] - e[1] > 2.0 * half => e[3] - half,
            _ => (e[1] + e[3]) / 2.0,
        };
        [(e[0] + e[2]) / 2.0, y]
    });
    Some((
        Placement {
            scale,
            center,
            rect: vp.rect_mm,
        },
        v,
        extent,
    ))
}

/// La fenêtre rogne le dessin de sa vue (REQ-09).
pub fn clipped(p: &Project, vp: &Viewport) -> bool {
    placement(p, vp).is_some_and(|(pl, _, extent)| extent.is_some_and(|e| pl.overflows(e)))
}

fn clipped_warning(vp: &Viewport) -> Warning {
    let mut params = serde_json::Map::new();
    params.insert("viewport_id".into(), vp.id.to_string().into());
    params.insert("view_id".into(), vp.view_id.to_string().into());
    Warning {
        code: "viewport_clipped".into(),
        message_key: "warning-viewport-clipped".into(),
        params,
    }
}

/// Styles des plans de métier : posés sur une feuille, ils laissent de côté les repères de coupe
/// et d'élévation.
pub const TRADE_STYLES: [&str; 3] = ["electricite", "plomberie", "toiture"];

/// Noms des repères de coupe et d'élévation trop grands pour la fenêtre `vp` : ils n'y sont pas
/// dessinés.
pub fn hidden_names(p: &Project, vp: &Viewport) -> Vec<(ProjectId, String)> {
    let Some((pl, PlacedView::Plan(v), _)) = placement(p, vp) else {
        return Vec::new();
    };
    if TRADE_STYLES.contains(&v.style_id.as_str()) {
        return Vec::new();
    }
    let hidden: Vec<ProjectId> = match &v.layers {
        None => Vec::new(),
        Some(visible) => p
            .layers
            .iter()
            .map(|l| l.id)
            .filter(|id| !visible.contains(id))
            .collect(),
    };
    let phased = crate::phase::visible_project(p, v.phase);
    let shown = crate::layer::visible_project(&phased, &hidden);
    let level = plan_level(p, v).and_then(|id| shown.levels.iter().find(|l| l.id == id));
    level.map_or_else(Vec::new, |l| {
        plancraft_geom::marker::names_without_room(&shown, l, f64::from(pl.scale), pl.window())
    })
}

fn warnings(p: &Project, vp: &Viewport) -> Vec<Warning> {
    let mut out = Vec::new();
    if clipped(p, vp) {
        out.push(clipped_warning(vp));
    }
    for (id, name) in hidden_names(p, vp) {
        let mut params = serde_json::Map::new();
        params.insert("viewport_id".into(), vp.id.to_string().into());
        params.insert("object_id".into(), id.to_string().into());
        params.insert("name".into(), name.into());
        out.push(Warning {
            code: "marker_name_hidden".into(),
            message_key: "warning-marker-name-hidden".into(),
            params,
        });
    }
    out
}

// --- Entrées communes ------------------------------------------------------------------------

/// Échelle : `"1:50"` ou dénominateur `50`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum ScaleInput {
    /// `"1:50"`.
    Ratio(String),
    /// Dénominateur.
    Denominator(u32),
}

impl ScaleInput {
    fn parse(&self) -> Result<u32, CommandError> {
        match self {
            Self::Ratio(s) => parse_scale(s),
            Self::Denominator(n) => parse_scale(&n.to_string()),
        }
    }
}

/// Marges : une valeur pour les quatre côtés, ou `[haut, droite, bas, gauche]`, en mm.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum MarginsInput {
    All(f64),
    Sides([f64; 4]),
}

impl MarginsInput {
    fn sides(self) -> [f64; 4] {
        match self {
            Self::All(m) => [m; 4],
            Self::Sides(s) => s,
        }
    }
}

/// Contrôle d'une feuille : format personnalisé avec dimensions, format ISO sans, marges
/// positives laissant un cadre.
fn check_sheet(command: &str, s: &Sheet) -> Result<(), CommandError> {
    match (s.format, s.size_mm) {
        (PaperFormat::Custom, None) => {
            return Err(invalid(
                command,
                "/width_mm",
                "largeur et hauteur requises pour un format personnalisé",
            ))
        }
        (PaperFormat::Custom, Some(sz)) => {
            if !sz
                .iter()
                .all(|x| x.is_finite() && *x > 0.0 && *x <= MAX_PAPER_SIDE)
            {
                return Err(invalid(
                    command,
                    "/width_mm",
                    "dimensions hors de ]0, 5000] mm",
                ));
            }
        }
        (_, Some(_)) => {
            return Err(invalid(
                command,
                "/width_mm",
                "dimensions réservées au format personnalisé",
            ))
        }
        (_, None) => {}
    }
    if !s.margins_mm.iter().all(|m| m.is_finite() && *m >= 0.0) {
        return Err(invalid(command, "/margins_mm", "marge négative"));
    }
    let f = s.frame();
    if f[2] - f[0] <= 0.0 || f[3] - f[1] <= 0.0 {
        return Err(invalid(
            command,
            "/margins_mm",
            "marges plus grandes que la feuille",
        ));
    }
    if s.name.trim().is_empty() {
        return Err(invalid(command, "/name", "nom vide"));
    }
    Ok(())
}

/// Contrôle d'une fenêtre sur sa feuille : cadre non vide, dans la feuille.
fn check_viewport(command: &str, sheet: &Sheet, vp: &Viewport) -> Result<(), CommandError> {
    let r = vp.rect_mm;
    let [w, h] = sheet.size();
    if !r.iter().all(|x| x.is_finite()) || r[2] <= 0.0 || r[3] <= 0.0 {
        return Err(invalid(command, "/rect_mm", "cadre vide"));
    }
    if r[0] < -CLIP_TOLERANCE
        || r[1] < -CLIP_TOLERANCE
        || r[0] + r[2] > w + CLIP_TOLERANCE
        || r[1] + r[3] > h + CLIP_TOLERANCE
    {
        return Err(invalid(command, "/rect_mm", "cadre hors de la feuille"));
    }
    if let Some(c) = vp.center {
        if !c.iter().all(|x| x.is_finite()) {
            return Err(invalid(command, "/center", "centre invalide"));
        }
    }
    Ok(())
}

// --- sheet.restore (inverse commun) ------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé.
    pub doc: String,
    /// Feuilles du projet à remettre, fenêtres comprises.
    pub sheets: Vec<Sheet>,
}

/// `sheet.restore` : remet les feuilles (annulation des commandes `sheet.*` et `viewport.*`).
pub struct SheetRestore;
impl CommandInfo for SheetRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "sheet.restore";
    const SUMMARY_KEY: &'static str = "sheet-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}
impl Mutation<Workspace> for SheetRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let before = std::mem::replace(&mut p.sheets, input.sheets);
        Ok(Done {
            output: Nothing {},
            inverse: restore(&input.doc, before),
        })
    }
}

pub(crate) fn restore(doc: &str, sheets: Vec<Sheet>) -> Inverse {
    Inverse::new(
        SheetRestore::NAME,
        RestoreInput {
            doc: doc.to_owned(),
            sheets,
        },
    )
}

// --- sheet.create ----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateInput {
    /// Document visé.
    pub doc: String,
    /// Nom de la feuille.
    #[schemars(length(min = 1))]
    pub name: String,
    /// Format : `A4` à `A0` (ISO 216) ou `custom` (avec `width_mm` et `height_mm`).
    pub format: PaperFormat,
    /// Largeur d'un format personnalisé, en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width_mm: Option<f64>,
    /// Hauteur d'un format personnalisé, en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height_mm: Option<f64>,
    /// Orientation : `portrait` (grand côté vertical) ou `landscape`.
    pub orientation: Orientation,
    /// Marges en mm : une valeur ou `[haut, droite, bas, gauche]` ; 10 mm par défaut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub margins_mm: Option<MarginsInput>,
    /// Identifiant imposé (rejeu) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheet_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CreateOutput {
    pub sheet_id: ProjectId,
    /// Numéro de la feuille (place dans le projet, à partir de 1).
    pub number: usize,
}

fn custom_size(w: Option<f64>, h: Option<f64>) -> Option<[f64; 2]> {
    match (w, h) {
        (None, None) => None,
        (w, h) => Some([w.unwrap_or(0.0), h.unwrap_or(0.0)]),
    }
}

pub struct SheetCreate;
impl CommandInfo for SheetCreate {
    type Input = CreateInput;
    type Output = CreateOutput;
    const NAME: &'static str = "sheet.create";
    const SUMMARY_KEY: &'static str = "sheet-create-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "invalid_input"];
    const EXAMPLES: &'static [crate::Example] = &[crate::Example {
        input: r#"{"doc": "doc-1", "name": "Plans", "format": "A3", "orientation": "landscape", "sheet_id": "01900000-0000-7000-8000-000000000011"}"#,
        output: r#"{"sheet_id": "01900000-0000-7000-8000-000000000011", "number": 1}"#,
    }];
}
impl Mutation<Workspace> for SheetCreate {
    fn run(
        &self,
        input: CreateInput,
        ws: &mut Workspace,
    ) -> Result<Done<CreateOutput>, CommandError> {
        ws.doc(&input.doc)?;
        let id = input.sheet_id.unwrap_or_else(|| ws.new_id());
        let sheet = Sheet {
            id,
            name: input.name.trim().to_owned(),
            format: input.format,
            size_mm: custom_size(input.width_mm, input.height_mm),
            orientation: input.orientation,
            margins_mm: input
                .margins_mm
                .map_or([DEFAULT_SHEET_MARGIN; 4], MarginsInput::sides),
            viewports: Vec::new(),
            titleblock: None,
            revisions: Vec::new(),
            revision_scheme: Default::default(),
            revision_tables: Vec::new(),
            tables: Vec::new(),
        };
        check_sheet(Self::NAME, &sheet)?;
        let p = &mut ws.doc_mut(&input.doc)?.project;
        if p.sheets.iter().any(|s| s.id == id) {
            return Err(invalid(Self::NAME, "/sheet_id", "identifiant déjà pris"));
        }
        let before = p.sheets.clone();
        p.sheets.push(sheet);
        Ok(Done {
            output: CreateOutput {
                sheet_id: id,
                number: p.sheets.len(),
            },
            inverse: restore(&input.doc, before),
        })
    }

    fn recorded_input(&self, input: &Value, output: &CreateOutput) -> Value {
        let mut v = input.clone();
        v["sheet_id"] = output.sheet_id.to_string().into();
        v
    }
}

// --- sheet.update ----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateInput {
    /// Document visé.
    pub doc: String,
    /// Feuille visée.
    pub sheet_id: ProjectId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<PaperFormat>,
    /// Largeur d'un format personnalisé, en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width_mm: Option<f64>,
    /// Hauteur d'un format personnalisé, en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height_mm: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orientation: Option<Orientation>,
    /// Marges en mm : une valeur ou `[haut, droite, bas, gauche]`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub margins_mm: Option<MarginsInput>,
    /// Nouveau numéro (place dans le projet, à partir de 1) ; les autres feuilles suivent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1))]
    pub order: Option<usize>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SheetOutput {
    pub sheet_id: ProjectId,
}

pub struct SheetUpdate;
impl CommandInfo for SheetUpdate {
    type Input = UpdateInput;
    type Output = SheetOutput;
    const NAME: &'static str = "sheet.update";
    const SUMMARY_KEY: &'static str = "sheet-update-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "sheet_not_found", "invalid_input"];
}
impl Mutation<Workspace> for SheetUpdate {
    fn run(
        &self,
        input: UpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<SheetOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let mut s = find(p, input.sheet_id)?.clone();
        if let Some(n) = &input.name {
            s.name = n.trim().to_owned();
        }
        if let Some(f) = input.format {
            s.format = f;
            if f != PaperFormat::Custom {
                s.size_mm = None;
            }
        }
        if input.width_mm.is_some() || input.height_mm.is_some() {
            let old = s.size_mm.unwrap_or([0.0, 0.0]);
            s.size_mm = Some([
                input.width_mm.unwrap_or(old[0]),
                input.height_mm.unwrap_or(old[1]),
            ]);
        }
        if let Some(o) = input.orientation {
            s.orientation = o;
        }
        if let Some(m) = input.margins_mm {
            s.margins_mm = m.sides();
        }
        check_sheet(Self::NAME, &s)?;
        let before = p.sheets.clone();
        let from = p
            .sheets
            .iter()
            .position(|x| x.id == s.id)
            .expect("feuille trouvée");
        let to = match input.order {
            Some(n) if n == 0 || n > p.sheets.len() => {
                return Err(invalid(Self::NAME, "/order", "numéro hors des feuilles"))
            }
            Some(n) => n - 1,
            None => from,
        };
        p.sheets.remove(from);
        p.sheets.insert(to, s);
        Ok(Done {
            output: SheetOutput {
                sheet_id: input.sheet_id,
            },
            inverse: restore(&input.doc, before),
        })
    }
}

// --- sheet.delete ----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    /// Document visé.
    pub doc: String,
    /// Feuille visée.
    pub sheet_id: ProjectId,
}

pub struct SheetDelete;
impl CommandInfo for SheetDelete {
    type Input = DeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "sheet.delete";
    const SUMMARY_KEY: &'static str = "sheet-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "sheet_not_found"];
}
impl Mutation<Workspace> for SheetDelete {
    fn run(&self, input: DeleteInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        find(p, input.sheet_id)?;
        let before = p.sheets.clone();
        p.sheets.retain(|s| s.id != input.sheet_id);
        Ok(Done {
            output: Nothing {},
            inverse: restore(&input.doc, before),
        })
    }
}

// --- sheet.list ------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Document visé.
    pub doc: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedViewport {
    pub viewport_id: ProjectId,
    pub view_id: ProjectId,
    /// Sorte de vue posée.
    pub kind: PlacedKind,
    /// Nom de la vue posée.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub view_name: Option<String>,
    /// Cadre `[x, y, largeur, hauteur]` en mm sur la feuille.
    pub rect_mm: [f64; 4],
    /// Échelle effective `1:50` (celle de la fenêtre ou de la vue).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scale: Option<String>,
    /// Échelle propre à la fenêtre ; absente : celle de la vue.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scale_override: Option<String>,
    /// Point du dessin au centre du cadre (réglé ou calculé).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub center: Option<[f64; 2]>,
    /// Centre réglé à la main ; faux : centre du dessin, recalculé.
    pub center_fixed: bool,
    /// Partie du dessin visible dans le cadre `[xmin, ymin, xmax, ymax]`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window: Option<[f64; 4]>,
    /// Le dessin déborde du cadre et y est rogné (REQ-09).
    pub clipped: bool,
    /// Noms de repères de coupe et d'élévation trop grands pour le cadre : ils n'y sont pas
    /// dessinés.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden_names: Vec<String>,
    /// Réseaux dessinés par-dessus la vue (S08.7).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub networks: Vec<ViewNetwork>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedSheet {
    pub sheet_id: ProjectId,
    /// Numéro (REQ-11).
    pub number: usize,
    pub name: String,
    pub format: PaperFormat,
    pub orientation: Orientation,
    /// Dimensions `[largeur, hauteur]` en mm, orientation appliquée.
    pub size_mm: [f64; 2],
    /// Marges `[haut, droite, bas, gauche]` en mm.
    pub margins_mm: [f64; 4],
    /// Cadre `[xmin, ymin, xmax, ymax]` en mm.
    pub frame_mm: [f64; 4],
    pub viewports: Vec<ListedViewport>,
    /// Cartouche tel qu'il est dessiné, champs lus dans le projet (S11.2).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub titleblock: Option<crate::titleblock::ResolvedTitleblock>,
    /// Tableau des indices (S11.2/REQ-06).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub revisions: Vec<plancraft_model::Revision>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    pub sheets: Vec<ListedSheet>,
}

/// Description d'une fenêtre de vue, telle que la feuille la dessine.
pub fn describe_viewport(p: &Project, vp: &Viewport) -> ListedViewport {
    let placed = placement(p, vp);
    let (kind, name, pl, clipped) = match &placed {
        Some((pl, v, extent)) => (
            v.kind(),
            Some(v.name().to_owned()),
            Some(*pl),
            extent.is_some_and(|e| pl.overflows(e)),
        ),
        None => (PlacedKind::Missing, None, None, false),
    };
    ListedViewport {
        viewport_id: vp.id,
        view_id: vp.view_id,
        kind,
        view_name: name,
        rect_mm: vp.rect_mm,
        scale: pl.map(|pl| format!("1:{}", pl.scale)),
        scale_override: vp.scale.map(|s| format!("1:{s}")),
        center: pl.map(|pl| pl.center),
        center_fixed: vp.center.is_some(),
        window: pl.map(|pl| pl.window()),
        clipped,
        hidden_names: hidden_names(p, vp).into_iter().map(|(_, n)| n).collect(),
        networks: vp.networks.clone(),
    }
}

pub struct SheetList;
impl CommandInfo for SheetList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "sheet.list";
    const SUMMARY_KEY: &'static str = "sheet-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}
impl Query<Workspace> for SheetList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        Ok(ListOutput {
            sheets: p
                .sheets
                .iter()
                .enumerate()
                .map(|(i, s)| ListedSheet {
                    sheet_id: s.id,
                    number: i + 1,
                    name: s.name.clone(),
                    format: s.format,
                    orientation: s.orientation,
                    size_mm: s.size(),
                    margins_mm: s.margins_mm,
                    frame_mm: s.frame(),
                    viewports: s
                        .viewports
                        .iter()
                        .map(|v| describe_viewport(p, v))
                        .collect(),
                    titleblock: crate::titleblock::resolve(p, i).map(|(_, r)| r),
                    revisions: s.revisions.clone(),
                })
                .collect(),
        })
    }
}

// --- viewport.add ----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddInput {
    /// Document visé.
    pub doc: String,
    /// Feuille visée.
    pub sheet_id: ProjectId,
    /// Vue posée : vue enregistrée (S06.6), élévation (S06.3) ou coupe (S06.4).
    pub view_id: ProjectId,
    /// Cadre `[x, y, largeur, hauteur]` en mm sur la feuille, coin bas gauche en `x, y`.
    pub rect_mm: [f64; 4],
    /// Échelle `"1:50"` ou dénominateur ; par défaut celle de la vue. Proposées : 1:5, 1:10,
    /// 1:20, 1:50, 1:100, 1:200, 1:500 ; toute autre échelle entière est acceptée.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<ScaleInput>,
    /// Point du dessin au centre du cadre, en mm ; par défaut le centre du dessin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub center: Option<[f64; 2]>,
    /// Réseaux dessinés par-dessus la vue, le reste en gris : `electrical` (cheminement de
    /// principe depuis l'arrivée et le tableau), `plumbing` (conduites) ; par défaut aucun.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub networks: Vec<ViewNetwork>,
    /// Identifiant imposé (rejeu) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub viewport_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ViewportOutput {
    pub viewport_id: ProjectId,
    /// `viewport_clipped` si le dessin déborde du cadre (il y est rogné) ; `marker_name_hidden`
    /// si le nom d'un repère de coupe ou d'élévation est trop grand pour le cadre (il n'est pas
    /// dessiné).
    pub warnings: Vec<Warning>,
}

pub struct ViewportAdd;
impl CommandInfo for ViewportAdd {
    type Input = AddInput;
    type Output = ViewportOutput;
    const NAME: &'static str = "viewport.add";
    const SUMMARY_KEY: &'static str = "viewport-add-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "sheet_not_found",
        "view_not_found",
        "invalid_scale",
        "invalid_input",
    ];
}
impl Mutation<Workspace> for ViewportAdd {
    fn run(
        &self,
        input: AddInput,
        ws: &mut Workspace,
    ) -> Result<Done<ViewportOutput>, CommandError> {
        let scale = input.scale.as_ref().map(ScaleInput::parse).transpose()?;
        let id = input.viewport_id.unwrap_or_else(|| ws.new_id());
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let sheet = find(p, input.sheet_id)?;
        if placed_view(p, input.view_id).is_none() {
            return Err(crate::view::view_not_found(&input.view_id.to_string()));
        }
        if p.sheets
            .iter()
            .any(|s| s.viewports.iter().any(|v| v.id == id))
        {
            return Err(invalid(Self::NAME, "/viewport_id", "identifiant déjà pris"));
        }
        let vp = Viewport {
            id,
            view_id: input.view_id,
            rect_mm: input.rect_mm,
            scale,
            center: input.center,
            networks: normalized(input.networks),
        };
        check_viewport(Self::NAME, sheet, &vp)?;
        let warnings = warnings(p, &vp);
        let before = p.sheets.clone();
        p.sheets
            .iter_mut()
            .find(|s| s.id == input.sheet_id)
            .expect("feuille trouvée")
            .viewports
            .push(vp);
        Ok(Done {
            output: ViewportOutput {
                viewport_id: id,
                warnings,
            },
            inverse: restore(&input.doc, before),
        })
    }

    fn recorded_input(&self, input: &Value, output: &ViewportOutput) -> Value {
        let mut v = input.clone();
        v["viewport_id"] = output.viewport_id.to_string().into();
        v
    }
}

// --- viewport.update -------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ViewportUpdateInput {
    /// Document visé.
    pub doc: String,
    /// Fenêtre visée.
    pub viewport_id: ProjectId,
    /// Cadre `[x, y, largeur, hauteur]` en mm sur la feuille.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rect_mm: Option<[f64; 4]>,
    /// Échelle `"1:50"` ou dénominateur ; `null` : celle de la vue.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::template::present"
    )]
    #[schemars(with = "Option<ScaleInput>")]
    pub scale: Option<Option<ScaleInput>>,
    /// Point du dessin au centre du cadre ; `null` : centre du dessin, recalculé.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::template::present"
    )]
    #[schemars(with = "Option<[f64; 2]>")]
    pub center: Option<Option<[f64; 2]>>,
    /// Réseaux dessinés par-dessus la vue ; liste vide : aucun.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub networks: Option<Vec<ViewNetwork>>,
}

/// Réseaux sans doublon, dans un ordre fixe.
fn normalized(mut networks: Vec<ViewNetwork>) -> Vec<ViewNetwork> {
    networks.sort();
    networks.dedup();
    networks
}

pub struct ViewportUpdate;
impl CommandInfo for ViewportUpdate {
    type Input = ViewportUpdateInput;
    type Output = ViewportOutput;
    const NAME: &'static str = "viewport.update";
    const SUMMARY_KEY: &'static str = "viewport-update-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "viewport_not_found",
        "invalid_scale",
        "invalid_input",
    ];
}
impl Mutation<Workspace> for ViewportUpdate {
    fn run(
        &self,
        input: ViewportUpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<ViewportOutput>, CommandError> {
        let scale = match &input.scale {
            None => None,
            Some(None) => Some(None),
            Some(Some(s)) => Some(Some(s.parse()?)),
        };
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (i, j) = locate(p, input.viewport_id)?;
        let mut vp = p.sheets[i].viewports[j].clone();
        if let Some(r) = input.rect_mm {
            vp.rect_mm = r;
        }
        if let Some(s) = scale {
            vp.scale = s;
        }
        if let Some(c) = input.center {
            vp.center = c;
        }
        if let Some(n) = input.networks {
            vp.networks = normalized(n);
        }
        check_viewport(Self::NAME, &p.sheets[i], &vp)?;
        let warnings = warnings(p, &vp);
        let before = p.sheets.clone();
        p.sheets[i].viewports[j] = vp;
        Ok(Done {
            output: ViewportOutput {
                viewport_id: input.viewport_id,
                warnings,
            },
            inverse: restore(&input.doc, before),
        })
    }
}

// --- viewport.delete -------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ViewportDeleteInput {
    /// Document visé.
    pub doc: String,
    /// Fenêtre visée.
    pub viewport_id: ProjectId,
}

pub struct ViewportDelete;
impl CommandInfo for ViewportDelete {
    type Input = ViewportDeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "viewport.delete";
    const SUMMARY_KEY: &'static str = "viewport-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "viewport_not_found"];
}
impl Mutation<Workspace> for ViewportDelete {
    fn run(
        &self,
        input: ViewportDeleteInput,
        ws: &mut Workspace,
    ) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (i, j) = locate(p, input.viewport_id)?;
        let before = p.sheets.clone();
        p.sheets[i].viewports.remove(j);
        Ok(Done {
            output: Nothing {},
            inverse: restore(&input.doc, before),
        })
    }
}

// --- sheet.table.move --------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TableMoveInput {
    /// Document visé.
    pub doc: String,
    /// Tableau posé sur une feuille (`schedule.place`).
    pub table_id: ProjectId,
    /// Nouveau coin haut gauche du tableau, en mm sur la feuille ; arrondi au 0,1 mm.
    pub position: [f64; 2],
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct TableMoveOutput {
    pub table_id: ProjectId,
    pub position: [f64; 2],
}

/// `sheet.table.move` (S24.11/REQ-10, REQ-16) : déplace un tableau posé sur sa feuille.
pub struct SheetTableMove;
impl CommandInfo for SheetTableMove {
    type Input = TableMoveInput;
    type Output = TableMoveOutput;
    const NAME: &'static str = "sheet.table.move";
    const SUMMARY_KEY: &'static str = "sheet-table-move-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "table_not_found", "invalid_input"];
}
impl Mutation<Workspace> for SheetTableMove {
    fn run(
        &self,
        input: TableMoveInput,
        ws: &mut Workspace,
    ) -> Result<Done<TableMoveOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let found = p.sheets.iter().enumerate().find_map(|(i, s)| {
            s.tables
                .iter()
                .position(|t| t.id == input.table_id)
                .map(|j| (i, j))
        });
        let Some((i, j)) = found else {
            return Err(CommandError::new("table_not_found")
                .param("table_id", input.table_id.to_string())
                .at("/table_id"));
        };
        let round = |v: f64| (v * 10.0).round() / 10.0;
        let position = [round(input.position[0]), round(input.position[1])];
        let [w, h] = p.sheets[i].size();
        let inside = position.iter().all(|v| v.is_finite())
            && (0.0..=w).contains(&position[0])
            && (0.0..=h).contains(&position[1]);
        if !inside {
            return Err(invalid(Self::NAME, "/position", "outside_sheet"));
        }
        let before = p.sheets.clone();
        p.sheets[i].tables[j].position_mm = position;
        Ok(Done {
            output: TableMoveOutput {
                table_id: input.table_id,
                position,
            },
            inverse: restore(&input.doc, before),
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(SheetTableMove)?;
    reg.register_mutation(SheetCreate)?;
    reg.register_mutation(SheetUpdate)?;
    reg.register_mutation(SheetDelete)?;
    reg.register_mutation(SheetRestore)?;
    reg.register_query(SheetList)?;
    reg.register_mutation(ViewportAdd)?;
    reg.register_mutation(ViewportUpdate)?;
    reg.register_mutation(ViewportDelete)
}
