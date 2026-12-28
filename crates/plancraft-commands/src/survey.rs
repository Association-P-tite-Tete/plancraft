//! Relevé de chantier guidé (S14.19) : `survey.start`, `survey.measure`, `survey.retake`,
//! `survey.cancel`, `survey.list`, `survey.interpret`, `survey.finish`, `survey.restore`.
//!
//! On fait le tour d'une pièce en mesurant chaque mur d'angle à angle, sur sa face intérieure. Le
//! relevé en cours est un brouillon gardé dans le projet (`Project.surveys`), hors de l'historique :
//! le plan ne change qu'à `survey.finish`, qui crée les murs, leurs ouvertures et la pièce en une
//! seule opération.

use std::collections::BTreeMap;
use std::sync::Arc;

use base64::Engine as _;
use plancraft_geom::rooms::overlap_area;
use plancraft_geom::slabs::is_simple;
use plancraft_model::{
    sha256_hex, Asset, LengthUnit, Level, OpeningKind, Project, ProjectId, Survey, SurveyDirection,
    SurveyOpening, SurveyOpeningKind, SurveyWall, WallAlignment, WallSide,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::defect::{add_photos, photo_names, photo_type};
use crate::file::{asset_used, Nothing};
use crate::opening::{DoorPlace, PlaceInput, WindowInput, WindowPlace, DEFAULT_SILL};
use crate::project::Workspace;
use crate::room::{CommandSequence, RoomRestore, SequenceInput};
use crate::wall::{level_not_found, CreateInput, DeleteInput, WallCreate, WallDelete};
use crate::{
    CommandError, CommandInfo, Done, Example, Inverse, Mutation, Query, Registry, Session,
};

/// Écart de fermeture admis, réparti sur les murs (REQ-07, REQ-08), en mm.
pub const CLOSURE_MM: f64 = 20.0;
/// Correction la plus forte d'un seul mur, en mm : au-delà, les angles sont faux.
const MAX_CORRECTION_MM: f64 = 50.0;
/// Longueurs admises pour un mur, en mm.
const LENGTHS: std::ops::RangeInclusive<f64> = 10.0..=100_000.0;
/// Distance entre le plan déjà dessiné et la pièce relevée, en mm.
const BESIDE_MM: f64 = 1000.0;
/// Hauteurs données d'office à une porte et à une fenêtre relevées, en mm.
const DOOR_HEIGHT: f64 = 2040.0;
const WINDOW_HEIGHT: f64 = 1150.0;

type Point = [f64; 2];

fn survey_not_found(id: ProjectId) -> CommandError {
    CommandError::new("survey_not_found")
        .param("survey_id", id.to_string())
        .at("/survey_id")
}

fn invalid(path: impl Into<String>, reason: &str) -> CommandError {
    CommandError::new(crate::codes::INVALID_INPUT)
        .param("reason", reason.to_owned())
        .at(path)
}

fn not_closed(gap: f64) -> CommandError {
    CommandError::new("survey_not_closed")
        .param("gap_mm", gap)
        .at("/survey_id")
}

fn find(p: &Project, id: ProjectId) -> Result<usize, CommandError> {
    let mut all = p.surveys.iter();
    all.position(|s| s.id == id)
        .ok_or_else(|| survey_not_found(id))
}

/// Au dixième de millimètre : un relevé n'est pas plus précis.
fn tenth(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

/// Direction de chaque mur : le premier part vers la droite du plan, chacun tourne ensuite de son
/// angle intérieur.
fn directions(s: &Survey) -> Vec<Point> {
    let mut heading: f64 = 0.0;
    s.walls
        .iter()
        .enumerate()
        .map(|(i, w)| {
            if i > 0 {
                let turn = 180.0 - w.angle_deg;
                heading += match s.direction {
                    SurveyDirection::Cw => -turn,
                    SurveyDirection::Ccw => turn,
                };
            }
            // Exact sur les axes : une pièce d'équerre garde des coordonnées justes.
            match heading.rem_euclid(360.0) {
                0.0 => [1.0, 0.0],
                90.0 => [0.0, 1.0],
                180.0 => [-1.0, 0.0],
                270.0 => [0.0, -1.0],
                a => [a.to_radians().cos(), a.to_radians().sin()],
            }
        })
        .collect()
}

/// Angles de la pièce, du départ au bout du dernier mur mesuré.
fn path(us: &[Point], lengths: impl Iterator<Item = f64>) -> Vec<Point> {
    let mut at = [0.0, 0.0];
    let mut pts = vec![at];
    for (u, l) in us.iter().zip(lengths) {
        at = [at[0] + u[0] * l, at[1] + u[1] * l];
        pts.push(at);
    }
    pts
}

fn measured(s: &Survey) -> Vec<Point> {
    path(&directions(s), s.walls.iter().map(|w| w.length_mm))
}

/// Distance entre le bout du dernier mur et le point de départ.
fn gap(pts: &[Point]) -> f64 {
    let end = pts[pts.len() - 1];
    tenth(end[0].hypot(end[1]))
}

/// Le tour est revenu à son départ : un mur de plus n'aurait pas de sens.
fn back_to_start(s: &Survey) -> bool {
    s.walls.len() > 2 && gap(&measured(s)) <= CLOSURE_MM
}

/// Contour fermé de la pièce : l'écart de fermeture est réparti sur les murs au prorata de leur
/// longueur, sans toucher aux angles (REQ-08).
fn closed(s: &Survey) -> Result<(Vec<Point>, f64), CommandError> {
    let us = directions(s);
    let pts = measured(s);
    let g = pts[pts.len() - 1];
    let miss = gap(&pts);
    if us.len() < 3 || miss > CLOSURE_MM {
        return Err(not_closed(miss));
    }
    // Correction δᵢ = Lᵢ (uᵢ · λ), avec λ solution de Σ δᵢ uᵢ = −écart.
    let mut m = [0.0; 3];
    for (u, w) in us.iter().zip(&s.walls) {
        m[0] += w.length_mm * u[0] * u[0];
        m[1] += w.length_mm * u[0] * u[1];
        m[2] += w.length_mm * u[1] * u[1];
    }
    let det = m[0] * m[2] - m[1] * m[1];
    if det.abs() < 1e-6 {
        return Err(not_closed(miss));
    }
    let l = [
        (-g[0] * m[2] + g[1] * m[1]) / det,
        (-g[1] * m[0] + g[0] * m[1]) / det,
    ];
    let mut lengths = Vec::new();
    for (u, w) in us.iter().zip(&s.walls) {
        let d = w.length_mm * (u[0] * l[0] + u[1] * l[1]);
        if d.abs() > MAX_CORRECTION_MM {
            return Err(not_closed(miss));
        }
        lengths.push(w.length_mm + d);
    }
    let mut ring = path(&us, lengths.into_iter());
    ring.pop();
    let area: f64 = (0..ring.len())
        .map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    let turns_right = area < 0.0;
    if !is_simple(&ring) || turns_right != (s.direction == SurveyDirection::Cw) {
        return Err(CommandError::new("survey_crosses").at("/survey_id"));
    }
    Ok((ring, miss))
}

/// Pose le contour à côté des murs déjà dessinés sur le niveau, à l'origine d'un plan vide.
fn beside(ring: Vec<Point>, level: &Level, thickness: f64) -> Vec<Point> {
    let low = |k: usize| ring.iter().map(|p| p[k]).fold(f64::INFINITY, f64::min);
    let from = [low(0), low(1)];
    let ends = || {
        let walls = level.walls.iter();
        walls.flat_map(|w| [(w.start, w.thickness), (w.end, w.thickness)])
    };
    let to = match level.walls.is_empty() {
        true => [0.0, 0.0],
        false => [
            ends().map(|(p, t)| p[0] + t).fold(f64::MIN, f64::max) + BESIDE_MM + thickness,
            ends().map(|(p, _)| p[1]).fold(f64::INFINITY, f64::min),
        ],
    };
    let clean = |v: f64| (v * 1000.0).round() / 1000.0;
    ring.iter()
        .map(|p| [0, 1].map(|k| clean(p[k] - from[k] + to[k])))
        .collect()
}

/// Contrôle les ouvertures d'un mur de longueur `length`, dès leur mesure.
fn check_openings(openings: &[SurveyOpening], length: f64) -> Result<(), CommandError> {
    for (i, o) in openings.iter().enumerate() {
        let at = |f: &str| format!("/openings/{i}/{f}");
        if !(o.offset_mm.is_finite() && o.offset_mm >= 0.0) {
            return Err(invalid(at("offset_mm"), "out_of_range"));
        }
        if !(o.width_mm.is_finite() && o.width_mm > 0.0) {
            return Err(invalid(at("width_mm"), "out_of_range"));
        }
        if o.offset_mm + o.width_mm > length + 1e-9 {
            return Err(CommandError::new("opening_out_of_wall")
                .param("length", length)
                .at(at("width_mm")));
        }
        let crossed = openings[..i].iter().position(|b| {
            o.offset_mm < b.offset_mm + b.width_mm - 1e-9
                && b.offset_mm < o.offset_mm + o.width_mm - 1e-9
        });
        if let Some(k) = crossed {
            return Err(CommandError::new("opening_overlap")
                .param("opening_id", (k + 1).to_string())
                .at(at("offset_mm")));
        }
    }
    Ok(())
}

// --- survey.start ----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StartInput {
    /// Document visé.
    pub doc: String,
    /// Niveau qui recevra la pièce.
    pub level_id: ProjectId,
    /// Nom de la pièce ; par défaut celui que la détection lui donne.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room_name: Option<String>,
    /// Sens du tour de la pièce, vu de dessus : `cw` (défaut, un angle d'équerre se prend à droite)
    /// ou `ccw`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction: Option<SurveyDirection>,
    /// Épaisseur des murs à créer, en mm ; par défaut celle des préférences du projet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub wall_thickness_mm: Option<f64>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct StartOutput {
    pub survey_id: ProjectId,
}

/// `survey.start` : ouvre un relevé pour un niveau et un sens de parcours (REQ-01).
pub struct SurveyStart;
impl CommandInfo for SurveyStart {
    type Input = StartInput;
    type Output = StartOutput;
    const NAME: &'static str = "survey.start";
    const SUMMARY_KEY: &'static str = "survey-start-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found", "invalid_input"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "level_id": "01a24f84-4c00-7000-8000-000000000002", "room_name": "Chambre", "direction": "cw"}"#,
        output: r#"{"survey_id": "01a24f84-4c00-7000-8000-000000000003"}"#,
    }];
}
impl Session<Workspace> for SurveyStart {
    fn run(&self, input: StartInput, ws: &mut Workspace) -> Result<StartOutput, CommandError> {
        let id = ws.new_id();
        let p = &mut ws.doc_mut(&input.doc)?.project;
        if !p.levels.iter().any(|l| l.id == input.level_id) {
            return Err(level_not_found(input.level_id));
        }
        let wall_thickness_mm = input
            .wall_thickness_mm
            .unwrap_or(p.preferences.wall_thickness);
        if !(wall_thickness_mm.is_finite() && wall_thickness_mm > 0.0) {
            return Err(invalid("/wall_thickness_mm", "out_of_range"));
        }
        let name = input.room_name.map(|n| n.trim().to_owned());
        p.surveys.push(Survey {
            id,
            level_id: input.level_id,
            room_name: name.filter(|n| !n.is_empty()),
            direction: input.direction.unwrap_or_default(),
            wall_thickness_mm,
            walls: Vec::new(),
        });
        ws.touch(&input.doc);
        Ok(StartOutput { survey_id: id })
    }
}

// --- survey.measure --------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MeasureInput {
    /// Document visé.
    pub doc: String,
    pub survey_id: ProjectId,
    /// Longueur du mur en mm, d'angle à angle, sur sa face intérieure.
    #[schemars(range(min = 10.0, max = 100000.0))]
    pub length_mm: f64,
    /// Angle intérieur de la pièce, en degrés, entre le mur précédent et celui-ci (90 par défaut ;
    /// 270 dans un angle rentrant, 180 dans l'alignement). Le premier mur n'en a pas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0, "exclusiveMaximum" = 360))]
    pub angle_deg: Option<f64>,
    /// Portes et fenêtres du mur, repérées depuis son angle de départ (REQ-04).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub openings: Vec<SurveyOpening>,
    /// Photo du mur : fichier de l'hôte (PNG, JPEG, WebP, TIFF) (REQ-05). Seule l'image est gardée :
    /// ni son nom de fichier, ni la position et la date notées par l'appareil.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub photo: Option<String>,
    /// Photo du mur, encodée en base64, à la place de `photo`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub photo_base64: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct MeasureOutput {
    /// Rang du mur, à partir de 0.
    pub wall_index: usize,
    /// Distance en mm entre le bout de ce mur et le point de départ.
    pub closure_gap_mm: f64,
}

/// Photo lue, contrôlée et débarrassée de ses métadonnées : octets et type de média.
fn read_photo(
    input: &MeasureInput,
    ws: &Workspace,
    name: &str,
) -> Result<Option<(Vec<u8>, &'static str)>, CommandError> {
    let (at, bytes) = match (&input.photo, &input.photo_base64) {
        (None, None) => return Ok(None),
        (Some(_), Some(_)) => return Err(invalid("/photo_base64", "one_photo")),
        (Some(path), None) => {
            let read = ws.env().read_file(path);
            let bytes = read.map_err(|e| e.into_command_error().at("/photo"))?;
            ("/photo", bytes)
        }
        (None, Some(text)) => {
            let bytes = base64::engine::general_purpose::STANDARD.decode(text);
            let bytes = bytes.map_err(|_| invalid("/photo_base64", "not_base64"))?;
            ("/photo_base64", bytes)
        }
    };
    let label = input.photo.as_deref().unwrap_or(name);
    let checked = |b: &[u8]| photo_type(b, ws.max_asset_bytes, label).map_err(|e| e.at(at));
    // Trop lourde ou illisible : refusée avant d'être décodée pour rien.
    let clean = match bytes.len() as u64 <= ws.max_asset_bytes {
        true => plancraft_io::underlay::clean_photo(&bytes),
        false => None,
    };
    let clean = match clean {
        Some(clean) => clean,
        None => {
            checked(&bytes)?;
            return Err(CommandError::new("unsupported_image")
                .param("path", label.to_owned())
                .at(at));
        }
    };
    let kind = checked(&clean)?;
    Ok(Some((clean, kind)))
}

/// `survey.measure` : ajoute un mur au relevé, avec ses ouvertures et sa photo (REQ-02, REQ-04,
/// REQ-05).
pub struct SurveyMeasure;
impl CommandInfo for SurveyMeasure {
    type Input = MeasureInput;
    type Output = MeasureOutput;
    const NAME: &'static str = "survey.measure";
    const SUMMARY_KEY: &'static str = "survey-measure-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "survey_not_found",
        "survey_closed",
        "opening_out_of_wall",
        "opening_overlap",
        "unsupported_image",
        "asset_too_large",
        "file_not_found",
        "io_error",
        "invalid_input",
    ];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "survey_id": "01a24f84-4c00-7000-8000-000000000003", "length_mm": 2570, "openings": [{"kind": "door", "offset_mm": 400, "width_mm": 830}]}"#,
        output: r#"{"wall_index": 1, "closure_gap_mm": 4104.3}"#,
    }];
}
impl Session<Workspace> for SurveyMeasure {
    fn run(&self, input: MeasureInput, ws: &mut Workspace) -> Result<MeasureOutput, CommandError> {
        let i = find(&ws.doc(&input.doc)?.project, input.survey_id)?;
        if !LENGTHS.contains(&input.length_mm) {
            return Err(invalid("/length_mm", "out_of_range"));
        }
        let p = &ws.doc(&input.doc)?.project;
        let s = &p.surveys[i];
        if s.walls.is_empty() && input.angle_deg.is_some() {
            return Err(invalid("/angle_deg", "first_wall"));
        }
        if back_to_start(s) {
            return Err(CommandError::new("survey_closed").at("/survey_id"));
        }
        // Nom neutre : celui du fichier dit parfois l'adresse ou le client.
        let mut params = serde_json::Map::new();
        params.insert("n".into(), (s.walls.len() + 1).into());
        let photo_name = crate::i18n::translate(&p.language, "survey-photo-name", &params);
        let angle_deg = input.angle_deg.unwrap_or(90.0);
        if !(angle_deg > 0.0 && angle_deg < 360.0) {
            return Err(invalid("/angle_deg", "out_of_range"));
        }
        check_openings(&input.openings, input.length_mm)?;
        let photo = read_photo(&input, ws, &photo_name)?;
        let d = ws.doc_mut(&input.doc)?;
        let mut photos = Vec::new();
        if let Some((bytes, media_type)) = photo {
            let extension = media_type
                .trim_start_matches("image/")
                .replace("jpeg", "jpg");
            let id = sha256_hex(&bytes);
            let size = bytes.len() as u64;
            d.assets
                .entry(id.clone())
                .or_insert_with(|| Arc::new(bytes));
            let asset = d.project.assets.entry(id.clone());
            asset.or_insert(Asset {
                media_type: media_type.to_owned(),
                size,
                name: Some(format!("{photo_name}.{extension}")),
            });
            photos.push(id);
        }
        let s = &mut d.project.surveys[i];
        s.walls.push(SurveyWall {
            length_mm: input.length_mm,
            angle_deg,
            openings: input.openings,
            photos,
        });
        let output = MeasureOutput {
            wall_index: s.walls.len() - 1,
            closure_gap_mm: gap(&measured(s)),
        };
        ws.touch(&input.doc);
        Ok(output)
    }
}

// --- survey.retake, survey.cancel --------------------------------------------------------------

/// Retire du projet les photos `ids` dont plus rien ne se sert.
fn drop_photos(p: &mut Project, ids: Vec<String>) {
    for id in ids {
        if !asset_used(p, &id) {
            p.assets.remove(&id);
        }
    }
}

/// Remet les photos des relevés en cours que l'annulation d'une autre commande a retirées des
/// ressources : le relevé n'est pas dans l'historique, qui ne sait pas qu'elles servent.
pub(crate) fn keep_photos(before: &Project, after: &mut Project) {
    let walls = after.surveys.iter().flat_map(|s| &s.walls);
    for id in walls.flat_map(|w| &w.photos) {
        if let Some(asset) = before.assets.get(id) {
            let entry = after.assets.entry(id.clone());
            entry.or_insert_with(|| asset.clone());
        }
    }
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SurveyInput {
    /// Document visé.
    pub doc: String,
    pub survey_id: ProjectId,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct RetakeOutput {
    /// Mesure retirée, à reprendre.
    pub removed: SurveyWall,
    /// Murs encore dans le relevé.
    pub walls: usize,
    pub closure_gap_mm: f64,
}

/// `survey.retake` : retire la dernière mesure du relevé (REQ-09).
pub struct SurveyRetake;
impl CommandInfo for SurveyRetake {
    type Input = SurveyInput;
    type Output = RetakeOutput;
    const NAME: &'static str = "survey.retake";
    const SUMMARY_KEY: &'static str = "survey-retake-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "survey_not_found", "survey_empty"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "survey_id": "01a24f84-4c00-7000-8000-000000000003"}"#,
        output: r#"{"removed": {"length_mm": 2570.0, "angle_deg": 90.0}, "walls": 3, "closure_gap_mm": 2570.0}"#,
    }];
}
impl Session<Workspace> for SurveyRetake {
    fn run(&self, input: SurveyInput, ws: &mut Workspace) -> Result<RetakeOutput, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let i = find(p, input.survey_id)?;
        let removed = p.surveys[i].walls.pop();
        let removed = removed.ok_or_else(|| CommandError::new("survey_empty").at("/survey_id"))?;
        drop_photos(p, removed.photos.clone());
        let s = &p.surveys[i];
        let output = RetakeOutput {
            removed,
            walls: s.walls.len(),
            closure_gap_mm: gap(&measured(s)),
        };
        ws.touch(&input.doc);
        Ok(output)
    }
}

/// `survey.cancel` : abandonne le relevé sans toucher au plan (REQ-10).
pub struct SurveyCancel;
impl CommandInfo for SurveyCancel {
    type Input = SurveyInput;
    type Output = Nothing;
    const NAME: &'static str = "survey.cancel";
    const SUMMARY_KEY: &'static str = "survey-cancel-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "survey_not_found"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "survey_id": "01a24f84-4c00-7000-8000-000000000003"}"#,
        output: r#"{}"#,
    }];
}
impl Session<Workspace> for SurveyCancel {
    fn run(&self, input: SurveyInput, ws: &mut Workspace) -> Result<Nothing, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let s = p.surveys.remove(find(p, input.survey_id)?);
        drop_photos(p, s.walls.into_iter().flat_map(|w| w.photos).collect());
        ws.touch(&input.doc);
        Ok(Nothing {})
    }
}

// --- survey.list -----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Document visé.
    pub doc: String,
}

/// Mur d'un relevé, avec sa place sur le croquis.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedWall {
    #[serde(flatten)]
    pub wall: SurveyWall,
    /// Angles de départ et d'arrivée `[x, y]` en mm, depuis le point de départ du relevé.
    pub start: Point,
    pub end: Point,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedSurvey {
    pub survey_id: ProjectId,
    pub level_id: ProjectId,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub room_name: Option<String>,
    pub direction: SurveyDirection,
    pub wall_thickness_mm: f64,
    pub walls: Vec<ListedWall>,
    /// Distance en mm entre le bout du dernier mur et le point de départ.
    pub closure_gap_mm: f64,
    /// `survey.finish` peut créer la pièce.
    pub can_finish: bool,
}

/// Unité d'une longueur de relevé tapée sans unité.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
pub enum SurveyUnit {
    #[serde(rename = "m")]
    Meter,
    #[serde(rename = "ft")]
    Foot,
}

impl SurveyUnit {
    /// Le mètre, qu'on lit sur un ruban ou un télémètre, sauf dans un projet en pieds et pouces.
    fn of(p: &Project) -> Self {
        match p.display_units.length {
            LengthUnit::FootInch => Self::Foot,
            _ => Self::Meter,
        }
    }
    fn mm(self) -> f64 {
        match self {
            Self::Meter => 1000.0,
            Self::Foot => 304.8,
        }
    }
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    pub surveys: Vec<ListedSurvey>,
    /// Écart de fermeture admis par `survey.finish`, en mm.
    pub closure_limit_mm: f64,
    /// Unité d'une longueur tapée sans unité dans `survey.interpret`.
    pub unit: SurveyUnit,
}

/// `survey.list` : relevés en cours et leur croquis (REQ-03).
pub struct SurveyList;
impl CommandInfo for SurveyList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "survey.list";
    const SUMMARY_KEY: &'static str = "survey-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1"}"#,
        output: r#"{"surveys": [], "closure_limit_mm": 20.0, "unit": "m"}"#,
    }];
}
impl Query<Workspace> for SurveyList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let listed = |s: &Survey| {
            let pts = measured(s);
            let walls = s.walls.iter().zip(pts.windows(2));
            ListedSurvey {
                survey_id: s.id,
                level_id: s.level_id,
                room_name: s.room_name.clone(),
                direction: s.direction,
                wall_thickness_mm: s.wall_thickness_mm,
                walls: walls
                    .map(|(w, e)| ListedWall {
                        wall: w.clone(),
                        start: e[0].map(tenth),
                        end: e[1].map(tenth),
                    })
                    .collect(),
                closure_gap_mm: gap(&pts),
                can_finish: closed(s).is_ok(),
            }
        };
        Ok(ListOutput {
            surveys: p.surveys.iter().map(listed).collect(),
            closure_limit_mm: CLOSURE_MM,
            unit: SurveyUnit::of(p),
        })
    }
}

// --- survey.interpret ------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct InterpretInput {
    /// Document visé.
    pub doc: String,
    /// Texte tapé ou dicté : « 3,20 m », « 3 m 20 valider », « reprendre »…
    #[schemars(length(max = 200))]
    pub text: String,
    /// Langue des mots de commande ; par défaut celle du projet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
}

/// Ce que demande un mot dicté.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Spoken {
    /// Valider la longueur et passer au mur suivant.
    Accept,
    /// Reprendre la dernière mesure.
    Retake,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct InterpretOutput {
    /// Longueur lue, en mm ; absente : le texte n'en porte pas.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub length_mm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action: Option<Spoken>,
}

/// Mots dictés de la clé `key`, dans la langue `language`.
fn words(language: &str, key: &str) -> Vec<String> {
    let text = crate::i18n::translate(language, key, &serde_json::Map::new());
    let words = text.split(',').map(|w| w.trim().to_owned());
    words.filter(|w| !w.is_empty()).collect()
}

/// Longueur « 3,20 », « 3,20 m », « 3 m 20 » ou « 320 cm », en mm. Sans unité, `unit` ; un second
/// nombre après des mètres compte des centimètres.
fn spoken_length(text: &str, unit: SurveyUnit, language: &str) -> Option<f64> {
    let mut parts: Vec<String> = Vec::new();
    let digit = |c: char| c.is_ascii_digit() || c == '.';
    for c in text.replace(',', ".").chars() {
        let last = parts.last_mut();
        match last.filter(|p| p.chars().all(digit) == digit(c) && !c.is_whitespace()) {
            Some(p) => p.push(c),
            None if c.is_whitespace() => {}
            None => parts.push(c.to_string()),
        }
    }
    let named = |key: &str, u: &str| words(language, key).iter().any(|w| w == u);
    let factor = |u: &str| match u {
        _ if u == "mm" || named("survey-voice-mm", u) => Some(1.0),
        _ if u == "cm" || named("survey-voice-cm", u) => Some(10.0),
        _ if u == "m" || named("survey-voice-m", u) => Some(1000.0),
        _ if u == "ft" || named("survey-voice-ft", u) => Some(304.8),
        _ => None,
    };
    let number = |p: &str| p.parse::<f64>().ok().filter(|v| *v > 0.0);
    let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
    let length = match parts[..] {
        [n] => number(n)? * unit.mm(),
        [n, u] => number(n)? * factor(u)?,
        // « 3 m 5 » se lit de deux façons (3,05 ou 3,50) : il faut deux chiffres, ou l'unité.
        [n, u, rest] if factor(u) == Some(1000.0) && rest.len() == 2 => {
            number(n)?.trunc() * 1000.0 + rest.parse::<f64>().ok()? * 10.0
        }
        [n, u, rest, v] if factor(u) == Some(1000.0) => {
            number(n)?.trunc() * 1000.0 + number(rest)? * factor(v).filter(|f| *f < 1000.0)?
        }
        _ => return None,
    };
    Some(tenth(length))
}

/// `survey.interpret` : lit une longueur et un mot dictés (REQ-09), sans rien changer.
pub struct SurveyInterpret;
impl CommandInfo for SurveyInterpret {
    type Input = InterpretInput;
    type Output = InterpretOutput;
    const NAME: &'static str = "survey.interpret";
    const SUMMARY_KEY: &'static str = "survey-interpret-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "text": "3 m 20 valider"}"#,
        output: r#"{"length_mm": 3200.0, "action": "accept"}"#,
    }];
}
impl Query<Workspace> for SurveyInterpret {
    fn run(&self, input: InterpretInput, ws: &Workspace) -> Result<InterpretOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let language = input.language.as_deref().unwrap_or(&p.language);
        let text = input.text.to_lowercase();
        let text = text.trim_matches(|c: char| c.is_whitespace() || ".,!".contains(c));
        let mut found = (text, None);
        for (key, action) in [
            ("survey-voice-accept", Spoken::Accept),
            ("survey-voice-retake", Spoken::Retake),
        ] {
            for word in words(language, key) {
                // Le mot entier, seul ou à la fin.
                let before = text.strip_suffix(word.as_str());
                let whole = |b: &&str| b.chars().last().is_none_or(|c| !c.is_alphabetic());
                if let Some(rest) = before.filter(whole) {
                    found = (rest, Some(action));
                }
            }
        }
        let rest = found
            .0
            .trim_matches(|c: char| c.is_whitespace() || ".,!".contains(c));
        Ok(InterpretOutput {
            length_mm: spoken_length(rest, SurveyUnit::of(p), language),
            action: found.1,
        })
    }
}

// --- survey.finish ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FinishInput {
    /// Document visé.
    pub doc: String,
    pub survey_id: ProjectId,
    /// Relevé tel qu'il était à la fin (rejeu) ; par défaut celui du projet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub survey: Option<Survey>,
    /// Nom des photos du relevé, par ressource (rejeu).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub asset_names: BTreeMap<String, String>,
    /// Identifiants imposés, un par mur (rejeu).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall_ids: Option<Vec<ProjectId>>,
    /// Identifiants imposés, un par ouverture, mur après mur (rejeu).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opening_ids: Option<Vec<ProjectId>>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct FinishOutput {
    pub room_id: ProjectId,
    /// Murs créés, dans l'ordre du relevé.
    pub wall_ids: Vec<ProjectId>,
    /// Écart de fermeture du relevé, réparti sur les murs.
    pub closure_gap_mm: f64,
    #[serde(skip)]
    #[schemars(skip)]
    replay: Option<(Survey, BTreeMap<String, String>, Vec<ProjectId>)>,
}

/// Ouvertures d'un mur ramenées dans sa longueur corrigée.
fn fitted(openings: &[SurveyOpening], length: f64) -> Vec<SurveyOpening> {
    let mut out = openings.to_vec();
    out.sort_by(|a, b| a.offset_mm.total_cmp(&b.offset_mm));
    let mut limit = length;
    for o in out.iter_mut().rev() {
        o.offset_mm = o.offset_mm.min(limit - o.width_mm).max(0.0);
        o.width_mm = o.width_mm.min(limit - o.offset_mm);
        limit = o.offset_mm;
    }
    out
}

fn place(
    ws: &mut Workspace,
    doc: &str,
    wall_id: ProjectId,
    o: &SurveyOpening,
    height: f64,
    side: WallSide,
    id: ProjectId,
) -> Result<(), CommandError> {
    let doc = doc.to_owned();
    match o.kind {
        SurveyOpeningKind::Door => DoorPlace
            .run(
                PlaceInput {
                    doc,
                    wall_id,
                    offset: o.offset_mm,
                    width: o.width_mm,
                    height: DOOR_HEIGHT.min(height),
                    kind: OpeningKind::Swing,
                    hinge_side: None,
                    opens_to: Some(side),
                    frame: None,
                    opening_id: Some(id),
                    index: None,
                },
                ws,
            )
            .map(|_| ()),
        SurveyOpeningKind::Window => {
            let sill = DEFAULT_SILL.min(height / 2.0);
            let window = WindowInput {
                doc,
                wall_id,
                offset: o.offset_mm,
                width: o.width_mm,
                height: WINDOW_HEIGHT.min(height - sill),
                sill: Some(sill),
                kind: OpeningKind::Double,
                shutter: None,
                setting: None,
                hinge_side: None,
                opens_to: Some(side),
                frame: None,
                opening_id: Some(id),
            };
            WindowPlace.run(window, ws).map(|_| ())
        }
    }
    .map_err(|e| e.at("/survey_id"))
}

/// `survey.finish` : crée les murs, leurs ouvertures et la pièce en une seule opération (REQ-06 à
/// REQ-08).
pub struct SurveyFinish;
impl CommandInfo for SurveyFinish {
    type Input = FinishInput;
    type Output = FinishOutput;
    const NAME: &'static str = "survey.finish";
    const SUMMARY_KEY: &'static str = "survey-finish-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "level_not_found",
        "survey_not_found",
        "survey_not_closed",
        "survey_crosses",
        "opening_out_of_wall",
        "opening_overlap",
        "asset_not_found",
        "invalid_input",
    ];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "survey_id": "01a24f84-4c00-7000-8000-000000000003"}"#,
        output: r#"{"room_id": "eb8855fc-0dac-88ed-b9a8-6c27f9cbecb8", "wall_ids": ["01a24f84-4c00-7000-8000-000000000004", "01a24f84-4c00-7000-8000-000000000005", "01a24f84-4c00-7000-8000-000000000006", "01a24f84-4c00-7000-8000-000000000007"], "closure_gap_mm": 0.0}"#,
    }];
}
impl Mutation<Workspace> for SurveyFinish {
    fn run(
        &self,
        input: FinishInput,
        ws: &mut Workspace,
    ) -> Result<Done<FinishOutput>, CommandError> {
        let doc = input.doc.clone();
        let p = &ws.doc(&doc)?.project;
        let s = match input.survey {
            Some(s) if s.id == input.survey_id => s,
            Some(_) => return Err(invalid("/survey", "other_survey")),
            None => p.surveys[find(p, input.survey_id)?].clone(),
        };
        let li = p.levels.iter().position(|l| l.id == s.level_id);
        let li = li.ok_or_else(|| level_not_found(s.level_id))?;
        let (ring, closure_gap_mm) = closed(&s)?;
        let level = &p.levels[li];
        let ring = beside(ring, level, s.wall_thickness_mm);
        let height = level.storey_height;
        let rooms = crate::room::RestoreInput {
            doc: doc.clone(),
            level_id: level.id,
            rooms: level.rooms.clone(),
            room_counter: level.room_counter,
        };
        let photos: Vec<String> = s.walls.iter().flat_map(|w| w.photos.clone()).collect();
        add_photos(ws, &doc, &[], &photos, &input.asset_names)?;
        let names = photo_names(ws, &doc, &photos)?;

        // L'intérieur est à droite du tracé dans le sens horaire : le corps du mur est de l'autre
        // côté, et la ligne tracée est sa face intérieure.
        let (alignment, inside) = match s.direction {
            SurveyDirection::Cw => (WallAlignment::Right, WallSide::Right),
            SurveyDirection::Ccw => (WallAlignment::Left, WallSide::Left),
        };
        let walls = WallCreate.run(
            CreateInput {
                doc: doc.clone(),
                level_id: s.level_id,
                points: ring.clone(),
                closed: Some(true),
                thickness: Some(s.wall_thickness_mm),
                height: None,
                alignment: Some(alignment),
                wall_ids: input.wall_ids,
            },
            ws,
        )?;
        let wall_ids = walls.output.wall_ids;
        let count = s.walls.iter().map(|w| w.openings.len()).sum();
        let opening_ids = match input.opening_ids {
            Some(ids) if ids.len() != count => return Err(invalid("/opening_ids", "count")),
            Some(ids) => ids,
            None => (0..count).map(|_| ws.new_id()).collect(),
        };
        let mut next = opening_ids.iter();
        for (i, (w, id)) in s.walls.iter().zip(&wall_ids).enumerate() {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            let length = (b[0] - a[0]).hypot(b[1] - a[1]);
            for (o, opening_id) in fitted(&w.openings, length).iter().zip(&mut next) {
                place(ws, &doc, *id, o, height, inside, *opening_id)?;
            }
        }
        let p = &mut ws.doc_mut(&doc)?.project;
        let types = p.wall_types.clone();
        let language = p.language.clone();
        let level = &mut p.levels[li];
        for (w, id) in s.walls.iter().zip(&wall_ids) {
            if let Some(wall) = level.walls.iter_mut().find(|x| x.id == *id) {
                wall.photos = w.photos.clone();
            }
        }
        let found = crate::room::detect_level(level, &types, &language);
        let shape = vec![ring];
        let room = level
            .rooms
            .iter_mut()
            .filter(|r| found.created.contains(&r.id))
            .map(|r| (overlap_area(&r.polygon, &shape), r))
            .max_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, room)) = room else {
            return Err(CommandError::new("survey_crosses").at("/survey_id"));
        };
        let room_id = room.id;
        if let Some(name) = &s.room_name {
            room.name = name.clone();
        }
        p.surveys.retain(|x| x.id != s.id);

        let delete = DeleteInput {
            doc: doc.clone(),
            wall_id: None,
            wall_ids: Some(wall_ids.clone()),
        };
        let back = RestoreInput {
            doc: doc.clone(),
            survey_id: s.id,
            survey: Some(s.clone()),
        };
        let steps = vec![
            Inverse::new(WallDelete::NAME, delete),
            Inverse::new(RoomRestore::NAME, rooms),
            Inverse::new(SurveyRestore::NAME, back),
        ];
        let inverse = Inverse::new(CommandSequence::NAME, SequenceInput { doc, steps });
        Ok(Done {
            output: FinishOutput {
                room_id,
                wall_ids,
                closure_gap_mm,
                replay: Some((s, names, opening_ids)),
            },
            inverse,
        })
    }

    /// Le relevé n'est pas dans l'historique : l'opération le garde en entier pour son rejeu.
    fn recorded_input(&self, input: &Value, output: &FinishOutput) -> Value {
        let mut v = input.clone();
        if let Some((survey, names, opening_ids)) = &output.replay {
            v["survey"] = serde_json::json!(survey);
            if !names.is_empty() {
                v["asset_names"] = serde_json::json!(names);
            }
            v["opening_ids"] = serde_json::json!(opening_ids);
        }
        v["wall_ids"] = serde_json::json!(output.wall_ids);
        v
    }
}

// --- survey.restore --------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé.
    pub doc: String,
    pub survey_id: ProjectId,
    /// Relevé à remettre en cours ; absent : à retirer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub survey: Option<Survey>,
}

/// `survey.restore` : remet en cours le relevé d'une pièce annulée.
pub struct SurveyRestore;
impl CommandInfo for SurveyRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "survey.restore";
    const SUMMARY_KEY: &'static str = "survey-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "invalid_input"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "survey_id": "01a24f84-4c00-7000-8000-000000000003"}"#,
        output: r#"{}"#,
    }];
}
impl Mutation<Workspace> for SurveyRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let id = input.survey_id;
        if input.survey.as_ref().is_some_and(|s| s.id != id) {
            return Err(invalid("/survey", "other_survey"));
        }
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let before = p.surveys.iter().find(|s| s.id == id).cloned();
        p.surveys.retain(|s| s.id != id);
        p.surveys.extend(input.survey);
        let back = RestoreInput {
            doc: input.doc,
            survey_id: id,
            survey: before,
        };
        Ok(Done {
            output: Nothing {},
            inverse: Inverse::new(Self::NAME, back),
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_session(SurveyStart)?;
    reg.register_session(SurveyMeasure)?;
    reg.register_session(SurveyRetake)?;
    reg.register_session(SurveyCancel)?;
    reg.register_query(SurveyList)?;
    reg.register_query(SurveyInterpret)?;
    reg.register_mutation(SurveyFinish)?;
    reg.register_mutation(SurveyRestore)
}
