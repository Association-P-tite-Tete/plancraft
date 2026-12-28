//! Décalque assisté d'un plan existant (S13.1) : `underlay.detect_lines`,
//! `underlay.read_dimensions`, `model.compare`.
//!
//! PlanCraft ne contient pas de modèle d'IA : ces requêtes en lecture seule donnent à l'agent
//! des mesures sur le fond de plan (traits, candidats murs, cotes) et un moyen de juger son
//! décalque (comparaison à un projet de référence). L'agent trace ensuite avec les commandes de
//! dessin habituelles (`wall.create`, `opening.create`…). Les calculs vivent dans le crate
//! `plancraft-trace`.

use plancraft_io::underlay as io;
use plancraft_model::{read_archive, read_project, ArchiveError, Project, ProjectId, Underlay};
use plancraft_trace::compare::{compare, ObjectKind};
use plancraft_trace::dimensions::parse_dimension;
use plancraft_trace::lines::{self, Line, LineKind, LineParams};
use plancraft_trace::lsd::{self, GrayImage};
use plancraft_trace::walls::{candidates, WallParams};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::project::{format_error, Workspace};
use crate::underlay::find;
use crate::{CommandError, CommandInfo, Query, Registry};

/// Longueur minimale d'un segment rendu par défaut, en mm.
pub const DEFAULT_MIN_LENGTH_MM: f64 = 100.0;

fn round(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn round_point(p: [f64; 2]) -> [f64; 2] {
    [round(p[0]), round(p[1])]
}

fn asset_bytes<'a>(ws: &'a Workspace, doc: &str, u: &Underlay) -> Result<&'a [u8], CommandError> {
    ws.doc(doc)?
        .assets
        .get(&u.asset_id)
        .map(|b| b.as_slice())
        .ok_or_else(|| {
            CommandError::new("asset_not_found")
                .param("asset_id", u.asset_id.clone())
                .at("/underlay_id")
        })
}

/// Nom d'un fond de plan dans une erreur.
fn label(u: &Underlay) -> &str {
    u.name.as_deref().unwrap_or(&u.asset_id)
}

/// Fond de plan `name` illisible ou trop grand.
fn unreadable(e: io::UnderlayError, name: &str) -> CommandError {
    let detail = match e {
        io::UnderlayError::Invalid(d) => d,
        e @ io::UnderlayError::TooLarge { .. } => {
            return crate::file::image_refused(e, name).at("/underlay_id")
        }
        other => format!("{other:?}"),
    };
    CommandError::new("invalid_underlay_file")
        .param("detail", detail)
        .at("/underlay_id")
}

// --- underlay.detect_lines -------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DetectInput {
    /// Document visé.
    pub doc: String,
    /// Calque de fond calé (`underlay.calibrate`).
    pub underlay_id: ProjectId,
    /// Longueur minimale des segments rendus, en mm (100 par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub min_length_mm: Option<f64>,
    /// Pas d'angle, en degrés (ex. 90 ou 45) : les segments presque orientés sur un multiple
    /// sont redressés (à moins de la moitié du pas, 5° au plus).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0, max = 180.0))]
    pub angle_snap_deg: Option<f64>,
}

/// Nature d'un segment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SegmentKind {
    /// Axe d'un trait dessiné.
    Stroke,
    /// Bord d'une zone pleine (mur poché, remplissage).
    Edge,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct DetectedSegment {
    /// Extrémités en mm du projet.
    pub a: [f64; 2],
    pub b: [f64; 2],
    /// Confiance de 0 à 1 (1 pour un trait vectoriel).
    pub confidence: f64,
    pub kind: SegmentKind,
    /// Largeur du trait en mm (0 pour un trait vectoriel ou un bord).
    pub width_mm: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct WallCandidateOut {
    /// Axe probable du mur, en mm du projet.
    pub axis: [[f64; 2]; 2],
    /// Épaisseur estimée, en mm.
    pub thickness_mm: f64,
    /// Confiance de 0 à 1.
    pub confidence: f64,
}

/// Source des segments.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LineSource {
    /// Traits vectoriels (PDF vectoriel, DXF) : exacts.
    Vector,
    /// Détection dans l'image (scan, photo, PDF d'image).
    Raster,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct DetectOutput {
    pub source: LineSource,
    /// Segments rectilignes, du plus long au plus court.
    pub segments: Vec<DetectedSegment>,
    /// Paires de traits parallèles proches : murs probables, du plus sûr au moins sûr.
    pub wall_candidates: Vec<WallCandidateOut>,
}

pub struct UnderlayDetectLines;
impl CommandInfo for UnderlayDetectLines {
    type Input = DetectInput;
    type Output = DetectOutput;
    const NAME: &'static str = "underlay.detect_lines";
    const SUMMARY_KEY: &'static str = "underlay-detect-lines-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "underlay_not_found",
        "underlay_not_calibrated",
        "asset_not_found",
        "invalid_underlay_file",
        "image_too_many_pixels",
    ];
}

/// Traits vectoriels du calque, en pixels de l'image ; vide pour une image matricielle ou un
/// PDF sans traits.
fn vector_segments(u: &Underlay, bytes: &[u8]) -> Result<Vec<[[f64; 2]; 2]>, CommandError> {
    if let Some(v) = &u.vector {
        let mut out = Vec::new();
        for layer in v.layers.iter().filter(|l| l.visible) {
            for path in &layer.paths {
                for w in path.points.windows(2) {
                    out.push([w[0], w[1]]);
                }
                if path.closed && path.points.len() > 2 {
                    out.push([path.points[path.points.len() - 1], path.points[0]]);
                }
            }
        }
        return Ok(out);
    }
    if !u.lines.is_empty() {
        return Ok(u.lines.clone());
    }
    match u.page {
        Some(page) => io::pdf_lines(bytes, page).map_err(|e| unreadable(e, label(u))),
        None => Ok(Vec::new()),
    }
}

fn raster_of(u: &Underlay, bytes: &[u8]) -> Result<io::Raster, CommandError> {
    match u.page {
        Some(page) => io::rasterize_pdf(bytes, page, 1.0),
        None => io::decode_image(bytes),
    }
    .map_err(|e| unreadable(e, label(u)))
}

/// Traits et candidats murs du calque `u` (S13.1/REQ-01, REQ-02).
pub fn detect(
    u: &Underlay,
    bytes: &[u8],
    min_length_mm: f64,
    angle_snap_deg: Option<f64>,
) -> Result<DetectOutput, CommandError> {
    let params = LineParams::default();
    let vector = vector_segments(u, bytes)?;
    let (source, px_lines) = if vector.is_empty() {
        let raster = raster_of(u, bytes)?;
        let img = GrayImage::from_rgba(raster.width as usize, raster.height as usize, &raster.rgba);
        // Rasterisation éventuellement réduite (côté maximal) : repasser en pixels du calque.
        let k = f64::from(u.width_px) / f64::from(raster.width.max(1));
        let edges = lsd::detect(&img, &lsd::Params::default());
        let found = lines::from_edges(&edges, &params);
        let scaled = lines::to_project(&found, |p| [p[0] * k, p[1] * k], k);
        (LineSource::Raster, scaled)
    } else {
        (LineSource::Vector, lines::from_vector(&vector, &params))
    };
    let mut mm: Vec<Line> = lines::to_project(&px_lines, |p| u.to_project(p), u.mm_per_px)
        .into_iter()
        .filter(|l| l.length() >= min_length_mm)
        .collect();
    if let Some(step) = angle_snap_deg {
        lines::snap_angles(&mut mm, step);
    }
    mm.sort_by(|x, y| y.length().total_cmp(&x.length()));
    let walls = candidates(&mm, &WallParams::default());
    Ok(DetectOutput {
        source,
        segments: mm
            .iter()
            .map(|l| DetectedSegment {
                a: round_point(l.a),
                b: round_point(l.b),
                confidence: (l.confidence * 100.0).round() / 100.0,
                kind: match l.kind {
                    LineKind::Stroke => SegmentKind::Stroke,
                    LineKind::Edge => SegmentKind::Edge,
                },
                width_mm: round(l.width),
            })
            .collect(),
        wall_candidates: walls
            .iter()
            .map(|w| WallCandidateOut {
                axis: [round_point(w.axis[0]), round_point(w.axis[1])],
                thickness_mm: round(w.thickness),
                confidence: (w.confidence * 100.0).round() / 100.0,
            })
            .collect(),
    })
}

impl Query<Workspace> for UnderlayDetectLines {
    fn run(&self, input: DetectInput, ws: &Workspace) -> Result<DetectOutput, CommandError> {
        let u = find(&ws.doc(&input.doc)?.project, input.underlay_id)?;
        if !u.is_calibrated() {
            return Err(CommandError::new("underlay_not_calibrated")
                .param("underlay_id", u.id.to_string())
                .at("/underlay_id"));
        }
        let bytes = asset_bytes(ws, &input.doc, u)?;
        detect(
            u,
            bytes,
            input.min_length_mm.unwrap_or(DEFAULT_MIN_LENGTH_MM),
            input.angle_snap_deg,
        )
    }
}

// --- underlay.read_dimensions ----------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DimensionsInput {
    /// Document visé.
    pub doc: String,
    /// Calque de fond issu d'une page de PDF vectoriel.
    pub underlay_id: ProjectId,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ReadDimension {
    /// Texte tel qu'écrit sur le plan.
    pub text: String,
    /// Valeur en mm si elle se lit sans ambiguïté (« 4,25 » = 4250 ; un entier sans unité
    /// comme « 425 » reste sans valeur : centimètres ou millimètres selon le plan).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value_mm: Option<f64>,
    /// Milieu du texte en mm du projet (selon le calage actuel du calque).
    pub position: [f64; 2],
    /// Milieu du texte en pixels de l'image, pour `underlay.calibrate`.
    pub position_px: [f64; 2],
    /// Direction d'écriture dans le projet, en degrés (sens trigonométrique, 0 : vers +x).
    pub angle_deg: f64,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct DimensionsOutput {
    pub dimensions: Vec<ReadDimension>,
}

pub struct UnderlayReadDimensions;
impl CommandInfo for UnderlayReadDimensions {
    type Input = DimensionsInput;
    type Output = DimensionsOutput;
    const NAME: &'static str = "underlay.read_dimensions";
    const SUMMARY_KEY: &'static str = "underlay-read-dimensions-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "underlay_not_found",
        "underlay_not_vector",
        "asset_not_found",
        "invalid_underlay_file",
    ];
}

/// Le texte ressemble-t-il à une cote : chiffres avec au plus un séparateur décimal, une unité
/// ou un exposant ?
fn looks_like_dimension(text: &str) -> bool {
    parse_dimension(text).is_some()
        || (!text.is_empty() && text.chars().all(|c| c.is_ascii_digit()))
}

fn normalize_deg(a: f64) -> f64 {
    let a = a.rem_euclid(360.0);
    let a = if a > 180.0 { a - 360.0 } else { a };
    (a * 1000.0).round() / 1000.0
}

impl Query<Workspace> for UnderlayReadDimensions {
    fn run(
        &self,
        input: DimensionsInput,
        ws: &Workspace,
    ) -> Result<DimensionsOutput, CommandError> {
        let u = find(&ws.doc(&input.doc)?.project, input.underlay_id)?;
        let Some(page) = u.page else {
            return Err(CommandError::new("underlay_not_vector")
                .param("underlay_id", u.id.to_string())
                .at("/underlay_id"));
        };
        let bytes = asset_bytes(ws, &input.doc, u)?;
        let texts = io::pdf_texts(bytes, page).map_err(|e| unreadable(e, label(u)))?;
        Ok(DimensionsOutput {
            dimensions: texts
                .into_iter()
                .filter(|t| looks_like_dimension(&t.text))
                .map(|t| ReadDimension {
                    value_mm: parse_dimension(&t.text),
                    position: round_point(u.to_project(t.position)),
                    position_px: round_point(t.position),
                    angle_deg: normalize_deg(t.angle_deg + u.rotation_deg),
                    text: t.text,
                })
                .collect(),
        })
    }
}

// --- model.compare ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CompareInput {
    /// Document visé.
    pub doc: String,
    /// Projet de référence : archive `.plancraft` ou `project.json` de l'hôte.
    pub reference_path: String,
    /// Niveau du document à comparer ; par défaut tous (le niveau de référence est celui de même
    /// altitude, sinon de même rang).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
}

/// Nature d'un objet comparé.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ComparedKind {
    Wall,
    Opening,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ComparedPair {
    pub object_id: ProjectId,
    pub reference_id: ProjectId,
    pub kind: ComparedKind,
    /// Écart de position et de cote, en mm : murs, plus grand écart des extrémités de l'axe
    /// (ou d'épaisseur) ; ouvertures, écart des centres (ou de largeur).
    pub max_deviation_mm: f64,
    /// Ouvertures : écart de hauteur, en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height_deviation_mm: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Unmatched {
    /// Murs et ouvertures du document sans homologue.
    pub ours: Vec<ProjectId>,
    /// Murs et ouvertures de la référence sans homologue.
    pub reference: Vec<ProjectId>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct CompareOutput {
    pub pairs: Vec<ComparedPair>,
    pub unmatched: Unmatched,
    /// Plus grand écart des paires, en mm (0 sans paire).
    pub max_deviation_mm: f64,
}

pub struct ModelCompare;
impl CommandInfo for ModelCompare {
    type Input = CompareInput;
    type Output = CompareOutput;
    const NAME: &'static str = "model.compare";
    const SUMMARY_KEY: &'static str = "model-compare-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "level_not_found",
        "file_not_found",
        "file_corrupted",
        "schema_too_new",
        "invalid_project",
        "io_error",
    ];
}

/// Projet lu dans `bytes` : archive `.plancraft` ou `project.json`.
pub fn read_reference(bytes: &[u8], label: &str) -> Result<Project, CommandError> {
    if bytes.first() == Some(&b'{') {
        return read_project(bytes).map_err(format_error);
    }
    read_archive(bytes)
        .map(|opened| opened.project)
        .map_err(|e| match e {
            ArchiveError::Corrupted(detail) => CommandError::new("file_corrupted")
                .param("path", label.to_owned())
                .param("detail", detail),
            ArchiveError::Format(f) => format_error(f),
        })
}

impl Query<Workspace> for ModelCompare {
    fn run(&self, input: CompareInput, ws: &Workspace) -> Result<CompareOutput, CommandError> {
        let ours = &ws.doc(&input.doc)?.project;
        if let Some(id) = input.level_id {
            if !ours.levels.iter().any(|l| l.id == id) {
                return Err(crate::wall::level_not_found(id));
            }
        }
        let bytes = ws
            .env()
            .read_file(&input.reference_path)
            .map_err(|e| e.into_command_error().at("/reference_path"))?;
        let reference = read_reference(&bytes, &input.reference_path)?;
        let c = compare(ours, &reference, input.level_id);
        Ok(CompareOutput {
            pairs: c
                .pairs
                .into_iter()
                .map(|p| ComparedPair {
                    object_id: p.object_id,
                    reference_id: p.reference_id,
                    kind: match p.kind {
                        ObjectKind::Wall => ComparedKind::Wall,
                        ObjectKind::Opening => ComparedKind::Opening,
                    },
                    max_deviation_mm: p.max_deviation_mm,
                    height_deviation_mm: p.height_deviation_mm,
                })
                .collect(),
            unmatched: Unmatched {
                ours: c.unmatched_ours,
                reference: c.unmatched_reference,
            },
            max_deviation_mm: c.max_deviation_mm,
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(UnderlayDetectLines)?;
    reg.register_query(UnderlayReadDimensions)?;
    reg.register_query(ModelCompare)
}
