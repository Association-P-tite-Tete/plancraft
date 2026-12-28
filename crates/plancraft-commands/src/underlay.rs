//! Calques de fond calés à l'échelle (S12.1) : `underlay.import`, `underlay.calibrate`,
//! `underlay.scale`, `underlay.update`, `underlay.delete`.
//!
//! Un calque de fond est une image (PNG, JPEG, TIFF, WebP) ou une page de PDF posée sous les
//! objets d'un niveau pour les redessiner. Son contenu est une ressource du projet (S01.2,
//! `assets/` de l'archive) ; le niveau garde sa similitude de calage (échelle, rotation,
//! position), son opacité, son verrou et sa visibilité. Un TIFF est stocké converti en PNG ; un
//! PDF est stocké tel quel et rasterisé au rendu à la finesse du zoom (REQ-09).

use std::sync::Arc;

use plancraft_io::underlay::{self as io, Kind, UnderlayError};
use plancraft_model::{sha256_hex, Asset, Project, ProjectId, Underlay};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::file::{AddInput, AssetAdd, Nothing};
use crate::project::Workspace;
use crate::room::{CommandSequence, SequenceInput};
use crate::{CommandError, CommandInfo, Done, Example, Inverse, Mutation, Registry};

/// Échelle d'un calque importé, avant calage : 10 mm du projet par pixel.
pub const DEFAULT_MM_PER_PX: f64 = 10.0;
/// Opacité d'un calque importé.
pub const DEFAULT_OPACITY: f64 = 0.5;

fn underlay_not_found(id: ProjectId) -> CommandError {
    CommandError::new("underlay_not_found")
        .param("underlay_id", id.to_string())
        .at("/underlay_id")
}

fn underlay_locked(id: ProjectId) -> CommandError {
    CommandError::new("underlay_locked")
        .param("underlay_id", id.to_string())
        .at("/underlay_id")
}

fn invalid(command: &str, path: &str, detail: &str) -> CommandError {
    CommandError::new(crate::codes::INVALID_INPUT)
        .param("command", command.to_owned())
        .param("field", path.to_owned())
        .param("detail", detail.to_owned())
        .at(path.to_owned())
}

/// Position `(niveau, rang)` du calque `id`.
pub fn locate(p: &Project, id: ProjectId) -> Result<(usize, usize), CommandError> {
    p.levels
        .iter()
        .enumerate()
        .find_map(|(li, l)| l.underlays.iter().position(|u| u.id == id).map(|i| (li, i)))
        .ok_or_else(|| underlay_not_found(id))
}

/// Calque `id` du projet.
pub fn find(p: &Project, id: ProjectId) -> Result<&Underlay, CommandError> {
    let (l, i) = locate(p, id)?;
    Ok(&p.levels[l].underlays[i])
}

/// `source` : nom de la source et champ d'entrée qui la donne.
fn convert(e: UnderlayError, page: u32, source: (&str, &str)) -> CommandError {
    match e {
        UnderlayError::Unsupported => CommandError::new("unsupported_media_type")
            .param("media_type", "")
            .at(source.1),
        UnderlayError::PageNotFound { pages, .. } => CommandError::new("page_not_found")
            .param("page", page)
            .param("pages", pages)
            .at("/page"),
        UnderlayError::Invalid(detail) => CommandError::new("invalid_underlay_file")
            .param("detail", detail)
            .at(source.1),
        e @ UnderlayError::TooLarge { .. } => crate::file::image_refused(e, source.0).at(source.1),
    }
}

/// Décalage qui place le pixel `px` de `u` au point `at` du projet, échelle et rotation de `u`
/// gardées.
fn offset_for(u: &Underlay, px: [f64; 2], at: [f64; 2]) -> [f64; 2] {
    let rel = Underlay {
        offset: [0.0, 0.0],
        ..u.clone()
    }
    .to_project(px);
    [at[0] - rel[0], at[1] - rel[1]]
}

/// Angle ramené dans ]−180, 180].
fn normalize(deg: f64) -> f64 {
    let a = deg.rem_euclid(360.0);
    if a > 180.0 {
        a - 360.0
    } else {
        a
    }
}

// --- underlay.import -------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImportInput {
    /// Document visé.
    pub doc: String,
    /// Niveau sous lequel poser le calque.
    pub level_id: ProjectId,
    /// Fichier de l'hôte : PNG, JPEG, TIFF, WebP ou PDF (exactement une source parmi `path`
    /// et `asset_id`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Ressource déjà chargée dans le document (empreinte SHA-256, `asset.add`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset_id: Option<String>,
    /// Page du PDF, à partir de 1 (1 par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1))]
    pub page: Option<u32>,
    /// Opacité de 0 à 1 (0,5 par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0, max = 1.0))]
    pub opacity: Option<f64>,
    /// Page de PDF vectorielle : importer aussi ses traits comme segments accrochables
    /// (REQ-12).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lines: Option<bool>,
    /// Nom affiché ; par défaut le nom du fichier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Identifiant imposé (rejeu, annulation d'une suppression) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub underlay_id: Option<ProjectId>,
    /// Échelle initiale, mm par pixel (10 par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub mm_per_px: Option<f64>,
    /// Rotation initiale en degrés (0 par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation_deg: Option<f64>,
    /// Position initiale du coin haut gauche, en mm ; par défaut l'image occupe le quart
    /// `x ≥ 0, y ≥ 0` à partir de l'origine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<[f64; 2]>,
    /// Verrouillé dès l'import.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locked: Option<bool>,
    /// Affiché (vrai par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible: Option<bool>,
    /// Calé à l'échelle (S13.1) ; par défaut : vrai si `mm_per_px` est donné.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calibrated: Option<bool>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ImportOutput {
    pub underlay_id: ProjectId,
    /// Ressource du projet qui porte l'image (empreinte SHA-256).
    pub asset_id: String,
    /// Largeur de l'image en pixels (page de PDF : à 150 points par pouce).
    pub width_px: u32,
    /// Hauteur de l'image en pixels.
    pub height_px: u32,
}

pub struct UnderlayImport;
impl CommandInfo for UnderlayImport {
    type Input = ImportInput;
    type Output = ImportOutput;
    const NAME: &'static str = "underlay.import";
    const SUMMARY_KEY: &'static str = "underlay-import-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "level_not_found",
        "unsupported_media_type",
        "page_not_found",
        "invalid_underlay_file",
        "image_too_many_pixels",
        "file_not_found",
        "io_error",
        "asset_not_found",
        "asset_too_large",
        "invalid_input",
    ];
    // Rasterisation de contrôle et extraction des traits d'un grand PDF : servie en tâche.
    const LONG_RUNNING: bool = true;
}

impl Mutation<Workspace> for UnderlayImport {
    fn run(
        &self,
        input: ImportInput,
        ws: &mut Workspace,
    ) -> Result<Done<ImportOutput>, CommandError> {
        ws.progress(0, "underlay-import-progress")?;
        let max = ws.max_asset_bytes;
        let d = ws.doc(&input.doc)?;
        if !d.project.levels.iter().any(|l| l.id == input.level_id) {
            return Err(crate::wall::level_not_found(input.level_id));
        }
        let source = match (&input.path, &input.asset_id) {
            (Some(path), _) => (path.as_str(), "/path"),
            (None, id) => {
                let id = id.as_deref().unwrap_or_default();
                (crate::file::asset_name(&d.project, id), "/asset_id")
            }
        };
        let convert = |e, page| convert(e, page, source);
        let (bytes, file_name): (Arc<Vec<u8>>, Option<String>) =
            match (&input.path, &input.asset_id) {
                // Photo d'un plan : sans la position ni l'appareil.
                (Some(path), None) => (
                    Arc::new(
                        plancraft_io::metadata::strip(
                            &ws.env()
                                .read_file(path)
                                .map_err(|e| e.into_command_error())?,
                            false,
                        )
                        .map_err(|e| convert(e, 1))?,
                    ),
                    file_name(path),
                ),
                (None, Some(id)) => (
                    d.assets.get(id).cloned().ok_or_else(|| {
                        CommandError::new("asset_not_found")
                            .param("asset_id", id.clone())
                            .at("/asset_id")
                    })?,
                    d.project.assets.get(id).and_then(|a| a.name.clone()),
                ),
                _ => {
                    return Err(invalid(
                        Self::NAME,
                        "/path",
                        "une source : path ou asset_id",
                    ))
                }
            };
        let kind = io::sniff(&bytes).ok_or_else(|| {
            CommandError::new("unsupported_media_type")
                .param("media_type", sniff_label(&bytes))
                .at(if input.path.is_some() {
                    "/path"
                } else {
                    "/asset_id"
                })
        })?;
        let page = input.page.unwrap_or(1);
        ws.progress(20, "underlay-import-progress")?;
        let (width_px, height_px, stored, lines) = if kind == Kind::Pdf {
            let (w, h) = io::pdf_page_size(&bytes, page).map_err(|e| convert(e, page))?;
            let lines = if input.lines.unwrap_or(false) {
                io::pdf_lines(&bytes, page).map_err(|e| convert(e, page))?
            } else {
                Vec::new()
            };
            (w, h, bytes, lines)
        } else {
            if page != 1 {
                return Err(convert(
                    UnderlayError::PageNotFound { page, pages: 1 },
                    page,
                ));
            }
            if input.lines.unwrap_or(false) {
                return Err(invalid(
                    Self::NAME,
                    "/lines",
                    "traits : seulement pour une page de PDF",
                ));
            }
            // TIFF : stocké converti en PNG (format de ressource du projet).
            let bytes = if kind == Kind::Tiff {
                Arc::new(io::encode_again(&bytes).map_err(|e| convert(e, page))?)
            } else {
                // Photo prise debout : enregistrée à l'endroit, une fois pour toutes (#626).
                // Impossible à redresser, elle est refusée plutôt que posée couchée ; au rejeu,
                // elle reste comme l'historique l'a posée.
                match io::upright(&bytes) {
                    Ok(std::borrow::Cow::Owned(b)) => Arc::new(b),
                    Ok(std::borrow::Cow::Borrowed(_)) => bytes.clone(),
                    Err(_) if ws.replaying() => bytes.clone(),
                    Err(e) => return Err(convert(e, page)),
                }
            };
            let (w, h) = io::image_size(&bytes).map_err(|e| convert(e, page))?;
            (w, h, bytes, Vec::new())
        };
        ws.progress(80, "underlay-import-progress")?;
        if stored.len() as u64 > max {
            return Err(CommandError::new("asset_too_large")
                .param("size", stored.len() as u64)
                .param("max", max)
                .at("/path"));
        }
        let media_type = if kind == Kind::Tiff {
            Kind::Png.media_type()
        } else {
            kind.media_type()
        };
        let asset_id = sha256_hex(&stored);
        let id = match input.underlay_id {
            Some(id) => id,
            None => ws.new_id(),
        };
        let name = input.name.clone().or(file_name);
        let d = ws.doc_mut(&input.doc)?;
        if locate(&d.project, id).is_ok() {
            return Err(invalid(Self::NAME, "/underlay_id", "identifiant déjà pris"));
        }
        d.assets.entry(asset_id.clone()).or_insert(stored.clone());
        let keep_asset = d.project.assets.contains_key(&asset_id);
        d.project
            .assets
            .entry(asset_id.clone())
            .or_insert_with(|| Asset {
                media_type: media_type.to_owned(),
                size: stored.len() as u64,
                name: name.clone(),
            });
        let mm_per_px = input.mm_per_px.unwrap_or(DEFAULT_MM_PER_PX);
        let underlay = Underlay {
            id,
            name,
            asset_id,
            page: (kind == Kind::Pdf).then_some(page),
            width_px,
            height_px,
            mm_per_px,
            rotation_deg: input.rotation_deg.unwrap_or(0.0),
            offset: input
                .offset
                .unwrap_or([0.0, f64::from(height_px) * mm_per_px]),
            opacity: input.opacity.unwrap_or(DEFAULT_OPACITY),
            locked: input.locked.unwrap_or(false),
            visible: input.visible.unwrap_or(true),
            lines,
            vector: None,
            calibrated: input.calibrated.unwrap_or(input.mm_per_px.is_some()),
        };
        let level = d
            .project
            .levels
            .iter_mut()
            .find(|l| l.id == input.level_id)
            .expect("niveau vérifié");
        let underlay_asset = underlay.asset_id.clone();
        level.underlays.push(underlay);
        ws.progress(100, "underlay-import-progress")?;
        Ok(Done {
            output: ImportOutput {
                underlay_id: id,
                asset_id: underlay_asset,
                width_px,
                height_px,
            },
            inverse: Inverse::new(
                UnderlayDelete::NAME,
                DeleteInput {
                    doc: input.doc,
                    underlay_id: id,
                    keep_asset,
                },
            ),
        })
    }

    /// Rejeu : la ressource stockée (`asset_id`) au lieu du fichier, et l'identifiant attribué ;
    /// `history.jsonl` ne relit pas le fichier d'origine (S01.3).
    fn recorded_input(&self, input: &Value, output: &ImportOutput) -> Value {
        let mut v = input.clone();
        if let Some(obj) = v.as_object_mut() {
            if let Some(path) = obj.remove("path") {
                // Le nom tiré du fichier est gardé.
                if !obj.contains_key("name") {
                    if let Some(name) = path.as_str().and_then(file_name) {
                        obj.insert("name".into(), name.into());
                    }
                }
            }
            obj.insert("asset_id".into(), output.asset_id.clone().into());
            obj.insert("underlay_id".into(), output.underlay_id.to_string().into());
        }
        v
    }
}

/// Nom du fichier d'un chemin de l'hôte.
fn file_name(path: &str) -> Option<String> {
    path.rsplit(['/', '\\'])
        .next()
        .filter(|n| !n.is_empty())
        .map(str::to_owned)
}

/// Nom lisible d'un format refusé, d'après sa signature.
fn sniff_label(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(b"GIF8") {
        "image/gif"
    } else if bytes.starts_with(b"BM") {
        "image/bmp"
    } else {
        "application/octet-stream"
    }
}

// --- underlay.calibrate ----------------------------------------------------------------------

/// Point de l'image et sa position voulue dans le projet.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UnderlayAnchor {
    /// Point de l'image `[u, v]` en pixels (u vers la droite, v vers le bas).
    pub px: [f64; 2],
    /// Position voulue `[x, y]` dans le projet, en mm.
    pub at: [f64; 2],
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CalibrateInput {
    /// Document visé.
    pub doc: String,
    pub underlay_id: ProjectId,
    /// Premier point de l'image `[u, v]`, en pixels.
    pub p1_px: [f64; 2],
    /// Second point de l'image, en pixels.
    pub p2_px: [f64; 2],
    /// Distance réelle entre les deux points, en mm.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub distance_mm: f64,
    /// Angle voulu du segment p1 → p2 dans le projet, en degrés (sens trigonométrique, 0 :
    /// vers +x) ; absent : rotation inchangée.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub angle_deg: Option<f64>,
    /// Point de l'image à poser à une position du projet ; absent : p1 reste où il était.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor: Option<UnderlayAnchor>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct CalibrateOutput {
    pub underlay_id: ProjectId,
    /// Échelle obtenue : mm du projet par pixel de l'image.
    pub mm_per_px: f64,
}

pub struct UnderlayCalibrate;
impl CommandInfo for UnderlayCalibrate {
    type Input = CalibrateInput;
    type Output = CalibrateOutput;
    const NAME: &'static str = "underlay.calibrate";
    const SUMMARY_KEY: &'static str = "underlay-calibrate-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "underlay_not_found",
        "calibration_points_identical",
        "underlay_locked",
    ];
}

impl Mutation<Workspace> for UnderlayCalibrate {
    fn run(
        &self,
        input: CalibrateInput,
        ws: &mut Workspace,
    ) -> Result<Done<CalibrateOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (l, i) = locate(p, input.underlay_id)?;
        let u = &mut p.levels[l].underlays[i];
        if u.locked {
            return Err(underlay_locked(u.id));
        }
        let (du, dv) = (
            input.p2_px[0] - input.p1_px[0],
            input.p2_px[1] - input.p1_px[1],
        );
        let d_px = du.hypot(dv);
        if d_px < 1e-9 {
            return Err(CommandError::new("calibration_points_identical").at("/p2_px"));
        }
        let before = u.clone();
        // Ancre par défaut : p1 garde sa position dans le projet.
        let anchor = input.anchor.unwrap_or(UnderlayAnchor {
            px: input.p1_px,
            at: u.to_project(input.p1_px),
        });
        u.mm_per_px = input.distance_mm / d_px;
        if let Some(angle) = input.angle_deg {
            // Direction du segment dans le projet sans rotation : (du, −dv).
            let current = (-dv).atan2(du).to_degrees();
            u.rotation_deg = normalize(angle - current);
        }
        u.offset = offset_for(u, anchor.px, anchor.at);
        u.calibrated = true;
        Ok(Done {
            output: CalibrateOutput {
                underlay_id: u.id,
                mm_per_px: u.mm_per_px,
            },
            inverse: Inverse::new(
                UnderlayUpdate::NAME,
                UpdateInput {
                    doc: input.doc,
                    underlay_id: before.id,
                    opacity: None,
                    locked: None,
                    visible: None,
                    offset: Some(before.offset),
                    mm_per_px: Some(before.mm_per_px),
                    rotation_deg: Some(before.rotation_deg),
                    calibrated: Some(before.calibrated),
                    layers: None,
                },
            ),
        })
    }
}

// --- underlay.scale --------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ScaleInput {
    /// Document visé.
    pub doc: String,
    /// Niveau du calque.
    pub level_id: ProjectId,
    /// Premier bout de la longueur connue, dans le projet (mm).
    pub start: [f64; 2],
    /// Second bout, dans le projet (mm).
    pub end: [f64; 2],
    /// Longueur réelle entre les deux points, en mm.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub distance_mm: f64,
    /// Calque visé ; absent : le calque affiché du dessus, sous le premier point.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub underlay_id: Option<ProjectId>,
}

/// `underlay.scale` : met un calque à l'échelle d'après deux points de la vue et leur distance
/// réelle. Le premier point ne bouge pas, la rotation non plus.
pub struct UnderlayScale;
impl CommandInfo for UnderlayScale {
    type Input = ScaleInput;
    type Output = CalibrateOutput;
    const NAME: &'static str = "underlay.scale";
    const SUMMARY_KEY: &'static str = "underlay-scale-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "level_not_found",
        "no_underlay_here",
        "underlay_not_found",
        "calibration_points_identical",
        "underlay_locked",
    ];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "level_id": "01a24f84-4c00-7000-8000-000000000002", "start": [0, 0], "end": [2000, 0], "distance_mm": 5000}"#,
        output: r#"{"underlay_id": "01a24f84-4c00-7000-8000-000000000004", "mm_per_px": 5000.0}"#,
    }];
}

impl Mutation<Workspace> for UnderlayScale {
    fn run(
        &self,
        input: ScaleInput,
        ws: &mut Workspace,
    ) -> Result<Done<CalibrateOutput>, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let level = p
            .levels
            .iter()
            .find(|l| l.id == input.level_id)
            .ok_or_else(|| crate::wall::level_not_found(input.level_id))?;
        let u = match input.underlay_id {
            Some(id) => find(p, id)?,
            None => {
                let mut under = level
                    .underlays
                    .iter()
                    .rev()
                    .filter(|u| u.visible && u.covers(input.start));
                let top = under.next();
                // Un calque verrouillé laisse passer celui du dessous.
                top.filter(|u| !u.locked)
                    .or_else(|| under.find(|u| !u.locked))
                    .or(top)
                    .ok_or_else(|| CommandError::new("no_underlay_here").at("/start"))?
            }
        };
        let calibrate = CalibrateInput {
            doc: input.doc,
            underlay_id: u.id,
            p1_px: u.to_px(input.start),
            p2_px: u.to_px(input.end),
            distance_mm: input.distance_mm,
            angle_deg: None,
            anchor: None,
        };
        UnderlayCalibrate.run(calibrate, ws).map_err(|e| {
            if e.code == "calibration_points_identical" {
                e.at("/end")
            } else {
                e
            }
        })
    }

    /// Rejeu : le calque trouvé sous le point.
    fn recorded_input(&self, input: &Value, output: &CalibrateOutput) -> Value {
        let mut v = input.clone();
        v["underlay_id"] = output.underlay_id.to_string().into();
        v
    }
}

// --- underlay.update -------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateInput {
    /// Document visé.
    pub doc: String,
    pub underlay_id: ProjectId,
    /// Opacité de 0 à 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0, max = 1.0))]
    pub opacity: Option<f64>,
    /// Verrou : un calque verrouillé ne se cale ni ne se déplace.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locked: Option<bool>,
    /// Affiché dans les vues.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible: Option<bool>,
    /// Nouvelle position du coin haut gauche de l'image, en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<[f64; 2]>,
    /// Échelle, mm par pixel (rétablir un calage).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub mm_per_px: Option<f64>,
    /// Rotation en degrés (rétablir un calage).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation_deg: Option<f64>,
    /// Calé à l'échelle (S13.1) ; par défaut, donner `mm_per_px` cale le calque.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calibrated: Option<bool>,
    /// Fond vectoriel (DXF, S12.4/REQ-08) : calques affichés (`true`) ou masqués (`false`),
    /// par nom.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layers: Option<std::collections::BTreeMap<String, bool>>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct UpdateOutput {
    pub underlay_id: ProjectId,
}

pub struct UnderlayUpdate;
impl CommandInfo for UnderlayUpdate {
    type Input = UpdateInput;
    type Output = UpdateOutput;
    const NAME: &'static str = "underlay.update";
    const SUMMARY_KEY: &'static str = "underlay-update-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "underlay_not_found",
        "underlay_locked",
        "underlay_layer_not_found",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for UnderlayUpdate {
    fn run(
        &self,
        input: UpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<UpdateOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (l, i) = locate(p, input.underlay_id)?;
        let u = &mut p.levels[l].underlays[i];
        let moves =
            input.offset.is_some() || input.mm_per_px.is_some() || input.rotation_deg.is_some();
        // REQ-07 : verrouillé, il ne bouge pas (sauf s'il est déverrouillé dans le même appel).
        if moves && u.locked && input.locked != Some(false) {
            return Err(underlay_locked(u.id).at("/offset"));
        }
        let before = u.clone();
        let mut inverse = UpdateInput {
            doc: input.doc.clone(),
            underlay_id: u.id,
            opacity: None,
            locked: None,
            visible: None,
            offset: None,
            mm_per_px: None,
            rotation_deg: None,
            calibrated: None,
            layers: None,
        };
        if let Some(v) = input.opacity {
            u.opacity = v;
            inverse.opacity = Some(before.opacity);
        }
        if let Some(v) = input.locked {
            u.locked = v;
            inverse.locked = Some(before.locked);
        }
        if let Some(v) = input.visible {
            u.visible = v;
            inverse.visible = Some(before.visible);
        }
        if let Some(v) = input.offset {
            u.offset = v;
            inverse.offset = Some(before.offset);
        }
        if let Some(v) = input.mm_per_px {
            u.mm_per_px = v;
            inverse.mm_per_px = Some(before.mm_per_px);
        }
        if let Some(v) = input.rotation_deg {
            u.rotation_deg = v;
            inverse.rotation_deg = Some(before.rotation_deg);
        }
        let calibrated = input
            .calibrated
            .or(input.mm_per_px.is_some().then_some(true));
        if let Some(v) = calibrated {
            u.calibrated = v;
            inverse.calibrated = Some(before.calibrated);
        }
        let id = u.id;
        if let Some(wanted) = input.layers {
            let vector = crate::dxf::vector_mut(p, id)?;
            // Tous les noms vérifiés avant tout changement.
            if let Some(name) = wanted
                .keys()
                .find(|n| !vector.layers.iter().any(|l| &l.name == *n))
            {
                return Err(CommandError::new("underlay_layer_not_found")
                    .param("underlay_id", id.to_string())
                    .param("layer", name.clone())
                    .at(format!("/layers/{name}")));
            }
            let mut back = std::collections::BTreeMap::new();
            for l in &mut vector.layers {
                if let Some(v) = wanted.get(&l.name) {
                    back.insert(l.name.clone(), l.visible);
                    l.visible = *v;
                }
            }
            inverse.layers = Some(back);
        }
        Ok(Done {
            output: UpdateOutput { underlay_id: id },
            inverse: Inverse::new(Self::NAME, inverse),
        })
    }
}

// --- underlay.delete -------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    /// Document visé.
    pub doc: String,
    pub underlay_id: ProjectId,
    /// Garde la ressource dans le projet même si plus rien ne s'en sert (annulation d'un import
    /// fait depuis une ressource déjà là).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub keep_asset: bool,
}

pub struct UnderlayDelete;
impl CommandInfo for UnderlayDelete {
    type Input = DeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "underlay.delete";
    const SUMMARY_KEY: &'static str = "underlay-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "underlay_not_found"];
}

impl Mutation<Workspace> for UnderlayDelete {
    fn run(&self, input: DeleteInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (l, i) = locate(p, input.underlay_id)?;
        let level_id = p.levels[l].id;
        let u = p.levels[l].underlays.remove(i);
        // Ressource retirée du projet si plus aucun calque ne s'en sert : ses octets restent
        // chargés pour l'annulation, mais ne sont plus enregistrés (S01.2).
        // Texture, photo ou autre fond : la ressource reste.
        let asset = if input.keep_asset || crate::file::asset_used(p, &u.asset_id) {
            None
        } else {
            p.assets.remove(&u.asset_id)
        };
        // Annuler remet la ressource telle qu'elle était (son nom peut différer de celui du fond).
        let doc = input.doc.clone();
        let asset_id = u.asset_id.clone();
        let with_asset = |inverse: Inverse| match asset {
            None => inverse,
            Some(a) => {
                let add = AddInput {
                    doc: doc.clone(),
                    path: None,
                    base64: None,
                    blob: Some(asset_id),
                    media_type: a.media_type,
                    name: a.name,
                    keep_gps: false,
                };
                let steps = vec![Inverse::new(AssetAdd::NAME, add), inverse];
                Inverse::new(CommandSequence::NAME, SequenceInput { doc, steps })
            }
        };
        // Fond vectoriel (S12.4) : recréé par `import.dxf`.
        if u.vector.is_some() {
            return Ok(Done {
                output: Nothing {},
                inverse: with_asset(Inverse::new(
                    crate::dxf::ImportDxf::NAME,
                    crate::dxf::restore_input(input.doc, level_id, u),
                )),
            });
        }
        Ok(Done {
            output: Nothing {},
            inverse: with_asset(Inverse::new(
                UnderlayImport::NAME,
                ImportInput {
                    doc: input.doc,
                    level_id,
                    path: None,
                    asset_id: Some(u.asset_id),
                    page: u.page,
                    opacity: Some(u.opacity),
                    lines: (!u.lines.is_empty()).then_some(true),
                    name: u.name,
                    underlay_id: Some(u.id),
                    mm_per_px: Some(u.mm_per_px),
                    rotation_deg: Some(u.rotation_deg),
                    offset: Some(u.offset),
                    locked: Some(u.locked),
                    visible: Some(u.visible),
                    calibrated: Some(u.calibrated),
                },
            )),
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(UnderlayImport)?;
    reg.register_mutation(UnderlayCalibrate)?;
    reg.register_mutation(UnderlayScale)?;
    reg.register_mutation(UnderlayUpdate)?;
    reg.register_mutation(UnderlayDelete)
}
