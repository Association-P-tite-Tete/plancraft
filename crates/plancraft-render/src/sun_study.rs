//! Commande `sun.study` (S06.8/REQ-04) : série d'images de la vue 3D au fil d'une journée.
//!
//! Une image par pas, de l'heure de début à l'heure de fin comprises, avec le soleil de chaque
//! instant ; le projet n'est pas modifié (l'instant réglé par `sun.set` reste). Les images sont
//! écrites en PNG dans un dossier existant, nommées `sun-AAAA-MM-JJ-HHMM.png`, une fois toutes
//! calculées : une étude annulée n'en laisse aucune (S24.15/REQ-11).

use jiff::civil::Time;
use plancraft_commands::sun::{parse_date, position_at};
use plancraft_commands::view3d::{view3d, DEFAULT_VIEW_3D};
use plancraft_commands::{CommandError, CommandInfo, Query, Workspace};
use plancraft_model::SunSetting;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::command::ViewRender;
use crate::Adapter;

/// Nombre maximal d'images d'une étude.
pub const MAX_IMAGES: usize = 200;
/// Taille des images par défaut, en pixels.
pub const DEFAULT_SIZE: [u32; 2] = [1280, 720];

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SunStudyInput {
    /// Document visé.
    pub doc: String,
    /// Jour étudié, `AAAA-MM-JJ`.
    pub date: String,
    /// Heure locale de la première image, `HH:MM`.
    pub from: String,
    /// Heure locale de la dernière image au plus, `HH:MM`.
    pub to: String,
    /// Pas entre deux images, en minutes.
    #[schemars(range(min = 1, max = 1440))]
    pub step_min: u32,
    /// Vue 3D dont la caméra est prise (`3d` par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera: Option<String>,
    /// Dossier existant où écrire les images.
    pub dir: String,
    /// Largeur des images en pixels (1280 par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 16, max = 4096))]
    pub width_px: Option<u32>,
    /// Hauteur des images en pixels (720 par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 16, max = 4096))]
    pub height_px: Option<u32>,
}

/// Image d'une étude.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct StudyImage {
    /// Heure locale, `HH:MM`.
    pub time: String,
    /// Fichier écrit.
    pub path: String,
    /// Azimut du soleil, degrés depuis le nord.
    pub azimuth_deg: f64,
    /// Hauteur du soleil, degrés ; négative : image de nuit.
    pub elevation_deg: f64,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct SunStudyOutput {
    pub images: Vec<StudyImage>,
}

/// `sun.study` ; le rendu est créé à la première image.
pub struct SunStudy {
    render: ViewRender,
}

impl SunStudy {
    pub fn new(adapter: Adapter) -> Self {
        Self {
            render: ViewRender::new(adapter),
        }
    }
}

impl CommandInfo for SunStudy {
    type Input = SunStudyInput;
    type Output = SunStudyOutput;
    const NAME: &'static str = "sun.study";
    const SUMMARY_KEY: &'static str = "sun-study-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "view_not_found",
        "invalid_input",
        "location_missing",
        "render_unavailable",
        "write_failed",
    ];
    const LONG_RUNNING: bool = true;
}

fn invalid(path: &str, detail: &str) -> CommandError {
    CommandError::new(plancraft_commands::codes::INVALID_INPUT)
        .param("command", SunStudy::NAME)
        .param("field", path.to_owned())
        .param("detail", detail.to_owned())
        .at(path.to_owned())
}

fn time(text: &str, path: &str) -> Result<Time, CommandError> {
    let t = text.trim();
    let ok = t.len() == 5 && t.as_bytes()[2] == b':';
    t.parse::<Time>()
        .ok()
        .filter(|_| ok)
        .ok_or_else(|| invalid(path, "expected_hh_mm"))
}

/// Heures locales des images : de `from` à `to` compris, au pas `step` minutes.
pub fn times(from: Time, to: Time, step: u32) -> Vec<Time> {
    let minutes = |t: Time| i32::from(t.hour()) * 60 + i32::from(t.minute());
    (minutes(from)..=minutes(to))
        .step_by(step.max(1) as usize)
        .filter_map(|m| Time::new((m / 60) as i8, (m % 60) as i8, 0, 0).ok())
        .collect()
}

fn write_failed(path: &str, detail: String) -> CommandError {
    CommandError::new("write_failed")
        .param("path", path.to_owned())
        .param("detail", detail)
        .at("/dir")
}

impl Query<Workspace> for SunStudy {
    fn run(&self, input: SunStudyInput, ws: &Workspace) -> Result<SunStudyOutput, CommandError> {
        let doc = ws.doc(&input.doc)?;
        let location = doc
            .project
            .site
            .location
            .clone()
            .ok_or_else(|| CommandError::new("location_missing").at("/doc"))?;
        let date =
            parse_date(input.date.trim()).ok_or_else(|| invalid("/date", "expected_date"))?;
        let (from, to) = (time(&input.from, "/from")?, time(&input.to, "/to")?);
        if to < from {
            return Err(invalid("/to", "before_from"));
        }
        if input.step_min == 0 {
            return Err(invalid("/step_min", "expected_positive"));
        }
        let hours = times(from, to, input.step_min);
        if hours.len() > MAX_IMAGES {
            return Err(invalid("/step_min", "too_many_images"));
        }
        let id = input.camera.as_deref().unwrap_or(DEFAULT_VIEW_3D);
        let mut view = view3d(ws, &input.doc, id)
            .map_err(|e| e.at("/camera"))?
            .clone();
        // L'étude règle elle-même l'instant et montre les ombres.
        view.sun_preview = None;
        view.shadows = true;
        let size = [
            input.width_px.unwrap_or(DEFAULT_SIZE[0]).clamp(16, 4096),
            input.height_px.unwrap_or(DEFAULT_SIZE[1]).clamp(16, 4096),
        ];
        // Copie du projet dont seul l'instant change : la scène 3D en cache reste valable.
        let mut p = doc.project.clone();
        let cam = view.camera(&p);
        let dir = input.dir.trim_end_matches(['/', '\\']);
        // Dossier absent : dit avant le calcul, pas après.
        if !std::path::Path::new(&input.dir).is_dir() {
            return Err(write_failed(&input.dir, "not_a_directory".into()));
        }
        ws.progress(0, Self::SUMMARY_KEY)?;
        let mut guard = self.render.renderer()?;
        let r = guard.as_mut().expect("rendu créé");
        let mut images = Vec::with_capacity(hours.len());
        let mut files = Vec::with_capacity(hours.len());
        for (k, t) in hours.iter().enumerate() {
            let datetime = format!("{}T{}", date.strftime("%Y-%m-%d"), t.strftime("%H:%M:%S"));
            let pos = position_at(&location, &datetime).expect("heure valide");
            p.site.sun = Some(SunSetting {
                datetime: datetime.clone(),
            });
            r.scene_3d_with(&p, &view, &ws.doc(&input.doc)?.assets);
            let img = r.render_3d_with(&p, &view, &cam, size, true);
            let path = format!(
                "{dir}/sun-{}-{}.png",
                date.strftime("%Y-%m-%d"),
                t.strftime("%H%M")
            );
            files.push((path.clone(), img.to_png()));
            images.push(StudyImage {
                time: t.strftime("%H:%M").to_string(),
                path,
                azimuth_deg: (pos.azimuth_deg * 1000.0).round() / 1000.0,
                elevation_deg: (pos.elevation_deg * 1000.0).round() / 1000.0,
            });
            ws.progress(((k + 1) * 100 / hours.len()) as u8, Self::SUMMARY_KEY)?;
        }
        for (path, png) in files {
            ws.env()
                .write_file_atomic(&path, &png)
                .map_err(|e| write_failed(&path, e.detail))?;
        }
        Ok(SunStudyOutput { images })
    }
}
