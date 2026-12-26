//! Commande `view.export` (S12.10) : une vue en SVG à l'échelle ou en PNG haute définition.
//!
//! Les vues 2D (plan, élévation, coupe) sont prises comme `view.render` les dessine : même
//! scène, même style. Le SVG les écrit en vecteurs ([`crate::svg`]) ; le PNG les rend par le
//! GPU, par tuiles au-delà de la taille de texture permise, jusqu'à 16 384 pixels de côté
//! (REQ-07). La vue 3D ne s'exporte qu'en PNG (REQ-06).

use plancraft_commands::view::{style, PlanView};
use plancraft_commands::{CommandError, CommandInfo, Query, Workspace};
use plancraft_model::ProjectId;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::command::{plan_drawing_scaled, RenderInput, ViewRender};
use crate::scene::Scene;
use crate::{Adapter, Image, Raster2d, UnderlayLayer};

/// Côté maximal d'une image exportée, en pixels (REQ-07).
pub const MAX_EXPORT_SIDE: u32 = 16_384;
/// Grand côté par défaut d'une image exportée, en pixels.
pub const DEFAULT_LONG_SIDE: u32 = 2048;
/// Côté maximal d'une tuile de rendu, en pixels.
const TILE: u32 = 4096;
/// Marge autour du dessin, en part du grand côté.
const MARGIN: f64 = 0.05;

/// Sorte de vue exportée.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ExportView {
    Plan,
    Elevation,
    Section,
    #[serde(rename = "3d")]
    ThreeD,
}

/// Format du fichier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ExportFormat {
    Svg,
    Png,
}

/// Fond de l'image.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Background {
    Transparent,
    White,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ViewExportInput {
    /// Document visé.
    pub doc: String,
    /// Sorte de vue : `plan`, `elevation`, `section` ou `3d`.
    pub view: ExportView,
    /// Vue : plan → vue ouverte ou enregistrée (`plan` par défaut) ; élévation, coupe → son
    /// identifiant (obligatoire) ; 3D → vue 3D ouverte (`3d` par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view_id: Option<String>,
    /// Niveau montré (plan, 3D) ; par défaut celui de la vue.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
    /// Format du fichier : `svg` (vues 2D) ou `png`.
    pub format: ExportFormat,
    /// Fichier écrit.
    pub path: String,
    /// Échelle `1:50` ; par défaut celle de la vue. Fixe la taille physique du SVG et la taille
    /// des annotations.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<String>,
    /// Largeur du PNG en pixels (16 384 au plus) ; seule : hauteur aux proportions du dessin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1))]
    pub width_px: Option<u32>,
    /// Hauteur du PNG en pixels (16 384 au plus) ; seule : largeur aux proportions du dessin.
    /// Sans taille : grand côté de 2048 pixels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1))]
    pub height_px: Option<u32>,
    /// Fond : `white` ou `transparent` ; par défaut blanc (ciel en 3D).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<Background>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ViewExportOutput {
    pub path: String,
    /// Largeur : mm pour le SVG, pixels pour le PNG.
    pub width: f64,
    /// Hauteur : mm pour le SVG, pixels pour le PNG.
    pub height: f64,
    /// `mm` (SVG) ou `px` (PNG).
    pub unit: String,
    /// Échelle `1:50` ; `perspective` pour la vue 3D.
    pub scale: String,
}

/// `view.export` ; le rendu est créé au premier PNG.
pub struct ViewExport {
    render: ViewRender,
}

impl ViewExport {
    pub fn new(adapter: Adapter) -> Self {
        Self {
            render: ViewRender::new(adapter),
        }
    }
}

impl CommandInfo for ViewExport {
    type Input = ViewExportInput;
    type Output = ViewExportOutput;
    const NAME: &'static str = "view.export";
    const SUMMARY_KEY: &'static str = "view-export-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "view_not_found",
        "level_not_found",
        "invalid_input",
        "invalid_scale",
        "unsupported_view",
        "image_too_large",
        "render_too_large",
        "render_unavailable",
        "io_error",
    ];
    const LONG_RUNNING: bool = true;
}

fn invalid(path: &str, detail: &str) -> CommandError {
    CommandError::new(plancraft_commands::codes::INVALID_INPUT)
        .param("command", ViewExport::NAME)
        .param("field", path.to_owned())
        .param("detail", detail.to_owned())
        .at(path.to_owned())
}

/// Dessin 2D à exporter.
struct Drawing<'w> {
    scene: Scene,
    view: PlanView,
    level: Option<ProjectId>,
    underlays: Vec<UnderlayLayer<'w>>,
    /// Partie du projet montrée, marges comprises, en mm.
    extent: [f64; 4],
}

/// Étendue montrée : le dessin et une marge.
fn with_margin(t: [f64; 4]) -> [f64; 4] {
    let m = MARGIN * (t[2] - t[0]).max(t[3] - t[1]).max(1000.0);
    [t[0] - m, t[1] - m, t[2] + m, t[3] + m]
}

/// Taille de l'image : celle demandée, l'autre côté aux proportions de `aspect` (largeur sur
/// hauteur), sinon un grand côté de [`DEFAULT_LONG_SIDE`].
fn image_size(w: Option<u32>, h: Option<u32>, aspect: f64) -> [u32; 2] {
    let aspect = if aspect.is_finite() && aspect > 0.0 {
        aspect
    } else {
        1.0
    };
    let side = |v: f64| (v.round() as u32).clamp(1, MAX_EXPORT_SIDE);
    match (w, h) {
        (Some(w), Some(h)) => [w, h],
        (Some(w), None) => [w, side(f64::from(w) / aspect)],
        (None, Some(h)) => [side(f64::from(h) * aspect), h],
        (None, None) if aspect >= 1.0 => [
            DEFAULT_LONG_SIDE,
            side(f64::from(DEFAULT_LONG_SIDE) / aspect),
        ],
        (None, None) => [
            side(f64::from(DEFAULT_LONG_SIDE) * aspect),
            DEFAULT_LONG_SIDE,
        ],
    }
}

/// Image de `size` pixels assemblée de tuiles d'au plus `tile` pixels de côté ; `render`
/// dessine la tuile `[x, y, largeur, hauteur]`.
pub(crate) fn tiled(
    size: [u32; 2],
    tile: u32,
    mut render: impl FnMut([u32; 4], usize, usize) -> Result<Image, CommandError>,
) -> Result<Image, CommandError> {
    let [w, h] = size;
    let tile = tile.max(256);
    let (nx, ny) = (w.div_ceil(tile), h.div_ceil(tile));
    let total = (nx * ny) as usize;
    if total == 1 {
        return render([0, 0, w, h], 0, 1);
    }
    let mut rgba = vec![0u8; w as usize * h as usize * 4];
    let mut done = 0;
    for ty in 0..ny {
        for tx in 0..nx {
            let (x, y) = (tx * tile, ty * tile);
            let (tw, th) = (tile.min(w - x), tile.min(h - y));
            let img = render([x, y, tw, th], done, total)?;
            for row in 0..th as usize {
                let src = row * tw as usize * 4;
                let dst = ((y as usize + row) * w as usize + x as usize) * 4;
                rgba[dst..dst + tw as usize * 4]
                    .copy_from_slice(&img.rgba[src..src + tw as usize * 4]);
            }
            done += 1;
        }
    }
    Ok(Image {
        width: w,
        height: h,
        rgba,
    })
}

impl ViewExport {
    /// Dessin 2D de la vue demandée, à l'échelle `scale` si elle est donnée.
    fn drawing<'w>(
        &self,
        ws: &'w Workspace,
        input: &ViewExportInput,
        scale: Option<u32>,
    ) -> Result<Drawing<'w>, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let drawing = |scene: Scene, bbox: [f64; 4], id: ProjectId, view_scale: u32| Drawing {
            scene,
            view: PlanView {
                level_id: Some(id),
                scale: scale.unwrap_or(view_scale),
                grid: false,
                ..PlanView::default()
            },
            level: Some(id),
            underlays: Vec::new(),
            extent: with_margin(bbox),
        };
        let required = || {
            input
                .view_id
                .as_deref()
                .ok_or_else(|| invalid("/view_id", "identifiant de la vue attendu"))
        };
        match input.view {
            ExportView::Elevation => {
                let id = required()?;
                let e = plancraft_commands::elevation::by_view(p, id)
                    .ok_or_else(|| plancraft_commands::view::view_not_found(id))?;
                let (scene, bbox) = crate::elevation::elevation_scene(p, e)?;
                Ok(drawing(scene, bbox, e.id, e.scale))
            }
            ExportView::Section => {
                let id = required()?;
                let s = plancraft_commands::section::by_view(p, id)
                    .ok_or_else(|| plancraft_commands::view::view_not_found(id))?;
                let (scene, bbox) = crate::section::section_scene(p, s)?;
                Ok(drawing(scene, bbox, s.id, s.scale))
            }
            ExportView::Plan | ExportView::ThreeD => {
                let view = input
                    .view_id
                    .clone()
                    .unwrap_or_else(|| plancraft_commands::view::DEFAULT_VIEW.into());
                let ri = RenderInput {
                    doc: input.doc.clone(),
                    view,
                    level_id: input.level_id,
                    bbox: None,
                    object_ids: None,
                    width: None,
                    height: None,
                    labels: false,
                    screen_filters: false,
                };
                // Échelle imposée : annotations (cotes, étiquettes) refaites à cette échelle.
                let d = plan_drawing_scaled(ws, &ri, [1000, 1000], scale)?;
                let mut view = d.view;
                view.grid = false;
                let extent = d.target.map_or_else(|| view.visible(), with_margin);
                Ok(Drawing {
                    scene: d.scene,
                    view,
                    level: d.level,
                    underlays: d.underlays,
                    extent,
                })
            }
        }
    }
}

impl Query<Workspace> for ViewExport {
    fn run(
        &self,
        input: ViewExportInput,
        ws: &Workspace,
    ) -> Result<ViewExportOutput, CommandError> {
        let doc = ws.doc(&input.doc)?;
        let p = &doc.project;
        for (side, path) in [
            (input.width_px, "/width_px"),
            (input.height_px, "/height_px"),
        ] {
            if side.is_some_and(|s| s > MAX_EXPORT_SIDE) {
                return Err(CommandError::new("image_too_large")
                    .param("max", MAX_EXPORT_SIDE)
                    .at(path));
            }
        }
        if input.view == ExportView::ThreeD && input.format == ExportFormat::Svg {
            return Err(CommandError::new("unsupported_view")
                .param("view", "3d")
                .param("format", "svg")
                .at("/format"));
        }
        let scale = input
            .scale
            .as_deref()
            .map(plancraft_commands::view::parse_scale)
            .transpose()?;
        ws.progress(0, Self::SUMMARY_KEY)?;
        let white = input.background != Some(Background::Transparent);
        let (bytes, out) = match input.view {
            ExportView::ThreeD => self.png_3d(ws, &input)?,
            _ => {
                let d = self.drawing(ws, &input, scale)?;
                let e = d.extent;
                let aspect = (e[2] - e[0]) / (e[3] - e[1]).max(1.0);
                match input.format {
                    ExportFormat::Svg => {
                        let st = style(&d.view.style_id)
                            .or_else(|| style("standard"))
                            .expect("style standard");
                        let k = f64::from(d.view.scale);
                        let svg = crate::svg::write(
                            &d.scene,
                            &crate::svg::SvgOptions {
                                style: &st,
                                scale: k,
                                extent: e,
                                level: d.level,
                                white,
                                title: &p.name,
                                language: &p.language,
                            },
                        );
                        let out = ViewExportOutput {
                            path: input.path.clone(),
                            width: (e[2] - e[0]) / k,
                            height: (e[3] - e[1]) / k,
                            unit: "mm".into(),
                            scale: format!("1:{}", d.view.scale),
                        };
                        (svg.into_bytes(), out)
                    }
                    ExportFormat::Png => {
                        let size = image_size(input.width_px, input.height_px, aspect);
                        browser_limit(size)?;
                        let mut v = d.view.clone();
                        v.viewport = size;
                        v.fit(e);
                        let mut guard = self.render.renderer()?;
                        let r = guard.as_mut().expect("rendu créé");
                        let img = with_background(r, input.background, |r| {
                            let tile = r.tile_side().min(TILE);
                            tiled(size, tile, |[x, y, tw, th], done, total| {
                                ws.progress((done * 90 / total) as u8, Self::SUMMARY_KEY)?;
                                let mut t = v.clone();
                                t.viewport = [tw, th];
                                t.center = v.to_world([
                                    f64::from(x) + f64::from(tw) / 2.0,
                                    f64::from(y) + f64::from(th) / 2.0,
                                ]);
                                Ok(r.render_full(&d.scene, &t, d.level, None, &d.underlays))
                            })
                        })?;
                        let out = ViewExportOutput {
                            path: input.path.clone(),
                            width: f64::from(img.width),
                            height: f64::from(img.height),
                            unit: "px".into(),
                            scale: format!("1:{}", v.scale),
                        };
                        (img.to_png(), out)
                    }
                }
            }
        };
        ws.env()
            .write_file_atomic(&input.path, &bytes)
            .map_err(|e| e.into_command_error())?;
        ws.progress(100, Self::SUMMARY_KEY)?;
        Ok(out)
    }
}

/// Rendu avec le fond demandé, puis fond habituel rétabli ; fond transparent : couleurs
/// ramenées en couleurs droites.
fn with_background<R: Raster2d>(
    r: &mut R,
    background: Option<Background>,
    render: impl FnOnce(&mut R) -> Result<Image, CommandError>,
) -> Result<Image, CommandError> {
    r.set_background(match background {
        Some(Background::Transparent) => Some([0.0, 0.0, 0.0, 0.0]),
        Some(Background::White) => Some([1.0, 1.0, 1.0, 1.0]),
        None => None,
    });
    let img = render(r);
    r.set_background(None);
    let mut img = img?;
    if background == Some(Background::Transparent) {
        img.unpremultiply();
    }
    Ok(img)
}

impl ViewExport {
    /// PNG de la vue 3D : caméra de la vue, ombres comprises.
    fn png_3d(
        &self,
        ws: &Workspace,
        input: &ViewExportInput,
    ) -> Result<(Vec<u8>, ViewExportOutput), CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let id = input
            .view_id
            .clone()
            .unwrap_or_else(|| plancraft_commands::view3d::DEFAULT_VIEW_3D.into());
        let mut v = plancraft_commands::view3d::view3d(ws, &input.doc, &id)?.clone();
        if let Some(level) = input.level_id {
            if !p.levels.iter().any(|l| l.id == level) {
                return Err(CommandError::new("level_not_found")
                    .param("level_id", level.to_string())
                    .at("/level_id"));
            }
            v.visible_levels = Some(vec![level]);
        }
        let size = image_size(input.width_px, input.height_px, 16.0 / 9.0);
        browser_limit(size)?;
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (p, v, size);
            Err(CommandError::new("render_unavailable").param("detail", "3d"))
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            // Un seul niveau demandé : cadré sur lui.
            let cam = if input.level_id.is_some() && v.camera.is_none() {
                plancraft_commands::view3d::auto_camera(p, &v, None)
            } else {
                v.camera(p)
            };
            let mut guard = self.render.renderer()?;
            let r = guard.as_mut().expect("rendu créé");
            r.scene_3d_with(p, &v, &ws.doc(&input.doc)?.assets);
            let img = with_background(r, input.background, |r| {
                let tile = r.tile_side().min(TILE);
                tiled(size, tile, |t, done, total| {
                    ws.progress((done * 90 / total) as u8, Self::SUMMARY_KEY)?;
                    Ok(r.render_3d_tile(p, &v, &cam, size, t, true))
                })
            })?;
            let out = ViewExportOutput {
                path: input.path.clone(),
                width: f64::from(img.width),
                height: f64::from(img.height),
                unit: "px".into(),
                scale: "perspective".into(),
            };
            Ok((img.to_png(), out))
        }
    }
}

/// Côté maximal d'une image exportée dans le navigateur, en pixels (S14.22/REQ-10) : la mémoire
/// d'un onglet est comptée.
pub const BROWSER_MAX_SIDE: u32 = 8192;

/// Refus d'une image trop grande pour le navigateur ; sans effet au bureau.
fn browser_limit(size: [u32; 2]) -> Result<(), CommandError> {
    check_side(size, cfg!(target_arch = "wasm32"))
}

/// `render_too_large` si `browser` et qu'un côté dépasse [`BROWSER_MAX_SIDE`].
pub fn check_side(size: [u32; 2], browser: bool) -> Result<(), CommandError> {
    if browser && size.iter().any(|s| *s > BROWSER_MAX_SIDE) {
        return Err(CommandError::new("render_too_large")
            .param("max", BROWSER_MAX_SIDE)
            .at("/width_px"));
    }
    Ok(())
}
