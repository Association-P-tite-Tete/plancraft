//! Rendus haute définition (S06.5) : `render.image` (PNG jusqu'à 7680 × 4320 depuis une caméra)
//! et `render.panorama` (image équirectangulaire 2:1 depuis un point).
//!
//! Les images sortent du moteur 3D seul (REQ-06) : ombres portées, lumière ambiante et lissage
//! des bords par multiéchantillonnage (REQ-02), sans fenêtre (REQ-08). Les grandes images se
//! rendent par tuiles. Le panorama assemble les six faces d'un cube vues du point (90° chacune),
//! rééchantillonnées en équirectangulaire avec interpolation bilinéaire : chaque face prend un
//! pixel de marge pour éviter les coutures.
//!
//! Marquage des contenus générés (règlement (UE) 2024/1689, art. 50) : une image produite ou
//! retouchée par un modèle génératif porte dans ses métadonnées XMP le type de source numérique
//! IPTC (`Iptc4xmpExt:DigitalSourceType`, vocabulaire
//! <http://cv.iptc.org/newscodes/digitalsourcetype/>) ; les rendus du moteur n'en portent aucune.

use plancraft_commands::view3d::{view3d, DEFAULT_VIEW_3D};
use plancraft_commands::{CommandError, CommandInfo, Query, Workspace};
use plancraft_geom::view3d::{self as v3, Camera3, P3};
use plancraft_model::ProjectId;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::command::ViewRender;
use crate::text::{self, Align};
use crate::{Adapter, Image};

/// Plus grande image : 7680 × 4320 (8K UHD), dans un sens ou dans l'autre (REQ-07).
pub const MAX_IMAGE: [u32; 2] = [7680, 4320];
/// Plus grande largeur d'un panorama (hauteur moitié).
pub const MAX_PANORAMA_WIDTH: u32 = 8192;
/// Côté maximal d'une tuile.
const TILE: u32 = 4096;
/// Hauteur de la mention, en part de la hauteur de l'image.
const WATERMARK_H: f64 = 0.022;
/// Vocabulaire IPTC des types de source numérique.
pub const IPTC_SOURCE_TYPES: &str = "http://cv.iptc.org/newscodes/digitalsourcetype/";

/// Intervention d'un modèle génératif sur une image (REQ-04).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AiInvolvement {
    /// Image entièrement produite par le modèle.
    Generated,
    /// Image du moteur retouchée par le modèle.
    Retouched,
}

impl AiInvolvement {
    /// Code IPTC du type de source numérique.
    pub fn iptc_code(self) -> &'static str {
        match self {
            Self::Generated => "trainedAlgorithmicMedia",
            Self::Retouched => "compositeWithTrainedAlgorithmicMedia",
        }
    }
}

/// Paquet XMP portant le type de source IPTC d'une image touchée par un modèle génératif.
pub fn ai_xmp(ai: AiInvolvement, tool: &str) -> String {
    format!(
        concat!(
            "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>",
            "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">",
            "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">",
            "<rdf:Description rdf:about=\"\" ",
            "xmlns:Iptc4xmpExt=\"http://iptc.org/std/Iptc4xmpExt/2008-02-29/\" ",
            "xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\" ",
            "Iptc4xmpExt:DigitalSourceType=\"{base}{code}\" ",
            "xmp:CreatorTool=\"{tool}\"/>",
            "</rdf:RDF></x:xmpmeta><?xpacket end=\"r\"?>"
        ),
        base = IPTC_SOURCE_TYPES,
        code = ai.iptc_code(),
        tool = tool
            .replace('&', "&amp;")
            .replace('"', "&quot;")
            .replace('<', "&lt;"),
    )
}

/// PNG de l'image ; avec `ai`, le paquet XMP du type de source (chunk iTXt
/// `XML:com.adobe.xmp`).
pub fn png_with_metadata(img: &Image, ai: Option<(AiInvolvement, &str)>) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, img.width, img.height);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.add_text_chunk("Software".into(), "PlanCraft".into())
            .expect("métadonnée PNG");
        if let Some((ai, tool)) = ai {
            enc.add_itxt_chunk("XML:com.adobe.xmp".into(), ai_xmp(ai, tool))
                .expect("métadonnée PNG");
        }
        let mut w = enc.write_header().expect("en-tête PNG");
        w.write_image_data(&img.rgba).expect("image PNG");
    }
    out
}

/// Type de source IPTC écrit dans un PNG, s'il y en a un.
pub fn ai_source_type(png_bytes: &[u8]) -> Option<String> {
    let decoder = png::Decoder::new(std::io::Cursor::new(png_bytes));
    let reader = decoder.read_info().ok()?;
    let info = reader.info();
    info.utf8_text.iter().find_map(|t| {
        let text = t.get_text().ok()?;
        let at = text.find("DigitalSourceType=\"")? + "DigitalSourceType=\"".len();
        let end = text[at..].find('"')?;
        Some(text[at..at + end].to_owned())
    })
}

// --- Mention « image non contractuelle » ------------------------------------------------------

/// Couvre `alpha` d'un pixel par la couleur `c`.
fn blend(img: &mut Image, x: i64, y: i64, c: [u8; 3], alpha: f64) {
    if x < 0 || y < 0 || x >= i64::from(img.width) || y >= i64::from(img.height) {
        return;
    }
    let i = ((y as usize) * img.width as usize + x as usize) * 4;
    for (k, ck) in c.iter().enumerate() {
        let v = f64::from(img.rgba[i + k]) * (1.0 - alpha) + f64::from(*ck) * alpha;
        img.rgba[i + k] = v.round() as u8;
    }
    img.rgba[i + 3] = 255;
}

/// Trait épais `a`–`b` (pixels, origine en haut à gauche), bords adoucis.
fn line(img: &mut Image, a: [f64; 2], b: [f64; 2], width: f64, c: [u8; 3]) {
    let r = width / 2.0;
    let (x0, x1) = (a[0].min(b[0]) - r - 1.0, a[0].max(b[0]) + r + 1.0);
    let (y0, y1) = (a[1].min(b[1]) - r - 1.0, a[1].max(b[1]) + r + 1.0);
    let d = [b[0] - a[0], b[1] - a[1]];
    let len2 = d[0] * d[0] + d[1] * d[1];
    for y in y0.floor() as i64..=y1.ceil() as i64 {
        for x in x0.floor() as i64..=x1.ceil() as i64 {
            let p = [x as f64 + 0.5 - a[0], y as f64 + 0.5 - a[1]];
            let t = if len2 > 0.0 {
                ((p[0] * d[0] + p[1] * d[1]) / len2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let dist = (p[0] - t * d[0]).hypot(p[1] - t * d[1]);
            let cover = (r + 0.5 - dist).clamp(0.0, 1.0);
            if cover > 0.0 {
                blend(img, x, y, c, cover);
            }
        }
    }
}

/// Mention dessinée dans le coin bas droit (REQ-05) : texte sombre sur un bandeau clair.
pub fn watermark(img: &mut Image, label: &str) {
    let h = (f64::from(img.height) * WATERMARK_H).max(8.0);
    let w = text::width(label, h);
    let pad = h * 0.6;
    let right = f64::from(img.width) - pad;
    let base = f64::from(img.height) - pad;
    // Bandeau semi-opaque derrière le texte.
    let (bx0, by0) = (right - w - pad / 2.0, base - h - pad / 2.0);
    for y in by0.floor() as i64..(base + pad / 2.0).ceil() as i64 {
        for x in bx0.floor() as i64..(right + pad / 2.0).ceil() as i64 {
            blend(img, x, y, [255, 255, 255], 0.75);
        }
    }
    // Traits de la police (y vers le haut) ramenés en pixels (y vers le bas).
    let stroke = (h * 0.1).max(1.0);
    for s in text::strokes(label, [0.0, 0.0], h, Align::Right) {
        for pair in s.windows(2) {
            let a = [right + pair[0][0], base - pair[0][1]];
            let b = [right + pair[1][0], base - pair[1][1]];
            line(img, a, b, stroke, [30, 30, 30]);
        }
    }
}

// --- Panorama --------------------------------------------------------------------------------

/// Les six faces du cube : direction visée depuis le point.
const FACES: [P3; 6] = [
    [1.0, 0.0, 0.0],
    [-1.0, 0.0, 0.0],
    [0.0, 1.0, 0.0],
    [0.0, -1.0, 0.0],
    [0.0, 0.0, 1.0],
    [0.0, 0.0, -1.0],
];

/// Caméra d'une face du cube : 90° plus une marge d'un pixel de chaque côté.
fn face_camera(eye: P3, dir: P3, side: u32) -> Camera3 {
    let half = (1.0 + 2.0 / f64::from(side.max(2))).atan();
    Camera3 {
        position: eye,
        target: v3::add(eye, v3::scale(dir, 1000.0)),
        fov_deg: 2.0 * half.to_degrees(),
    }
}

/// Échantillon bilinéaire d'une face au point `(u, v)` en pixels.
fn sample(img: &Image, u: f64, v: f64) -> [f64; 4] {
    let (w, h) = (img.width as i64, img.height as i64);
    let (x, y) = (u - 0.5, v - 0.5);
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let px = |xx: i64, yy: i64| {
        let i = ((yy.clamp(0, h - 1) * w + xx.clamp(0, w - 1)) * 4) as usize;
        [0, 1, 2, 3].map(|k| f64::from(img.rgba[i + k]))
    };
    let (x0, y0) = (x0 as i64, y0 as i64);
    let (a, b, c, d) = (
        px(x0, y0),
        px(x0 + 1, y0),
        px(x0, y0 + 1),
        px(x0 + 1, y0 + 1),
    );
    [0, 1, 2, 3].map(|k| {
        (a[k] * (1.0 - fx) + b[k] * fx) * (1.0 - fy) + (c[k] * (1.0 - fx) + d[k] * fx) * fy
    })
}

/// Image équirectangulaire `width × width/2` assemblée des faces rendues : la colonne du milieu
/// regarde vers `+Y` du plan, longitude croissante vers la droite (sens horaire vu du dessus).
pub fn equirectangular(width: u32, faces: &[(Camera3, Image)]) -> Image {
    let height = width / 2;
    let mut rgba = vec![0u8; width as usize * height as usize * 4];
    let bases: Vec<_> = faces.iter().map(|(c, _)| c.basis()).collect();
    let tans: Vec<f64> = faces
        .iter()
        .map(|(c, _)| (c.fov_deg.to_radians() / 2.0).tan())
        .collect();
    for y in 0..height {
        let lat = std::f64::consts::FRAC_PI_2
            - (f64::from(y) + 0.5) / f64::from(height) * std::f64::consts::PI;
        for x in 0..width {
            let lon = (f64::from(x) + 0.5) / f64::from(width) * std::f64::consts::TAU
                - std::f64::consts::PI;
            let d = [lat.cos() * lon.sin(), lat.cos() * lon.cos(), lat.sin()];
            // Face la plus en face de la direction.
            let (k, f) = bases
                .iter()
                .enumerate()
                .map(|(k, b)| (k, v3::dot(d, b.forward)))
                .fold((0, f64::MIN), |m, x| if x.1 > m.1 { x } else { m });
            let (b, img, t) = (&bases[k], &faces[k].1, tans[k]);
            let sx = v3::dot(d, b.right) / f / t;
            let sy = v3::dot(d, b.up) / f / t;
            let u = (sx + 1.0) / 2.0 * f64::from(img.width);
            let v = (1.0 - sy) / 2.0 * f64::from(img.height);
            let c = sample(img, u, v);
            let i = (y as usize * width as usize + x as usize) * 4;
            for (j, value) in c.iter().enumerate() {
                rgba[i + j] = value.round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    Image {
        width,
        height,
        rgba,
    }
}

// --- Commandes -------------------------------------------------------------------------------

/// Caméra donnée par l'appelant.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CameraInput {
    /// Position de l'œil `[x, y, z]`, en mm.
    pub position: [f64; 3],
    /// Point visé `[x, y, z]`, en mm.
    pub target: [f64; 3],
    /// Angle de vue vertical, en degrés ; celui de la vue 3D par défaut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 10.0, max = 120.0))]
    pub fov_deg: Option<f64>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RenderImageInput {
    /// Document visé.
    pub doc: String,
    /// Vue 3D d'où viennent la caméra (si `camera` est absent) et les niveaux montrés ; `3d`
    /// par défaut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera: Option<CameraInput>,
    #[schemars(range(min = 1))]
    pub width_px: u32,
    #[schemars(range(min = 1))]
    pub height_px: u32,
    /// Fichier `.png` écrit.
    pub path: String,
    /// Mention « image non contractuelle » dans le coin bas droit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub watermark: Option<bool>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct RenderImageOutput {
    pub path: String,
    pub width_px: u32,
    pub height_px: u32,
    /// Toujours faux : l'image vient du moteur 3D seul, sans modèle génératif.
    pub ai_generated: bool,
}

fn too_large(path: &str, size: [u32; 2], max: [u32; 2]) -> CommandError {
    CommandError::new("render_too_large")
        .param("width", size[0])
        .param("height", size[1])
        .param("max_width", max[0])
        .param("max_height", max[1])
        .at(path.to_owned())
}

fn write_failed(path: &str, detail: String) -> CommandError {
    CommandError::new("write_failed")
        .param("path", path.to_owned())
        .param("detail", detail)
        .at("/path")
}

/// Mention dans la langue du projet.
fn watermark_label(p: &plancraft_model::Project) -> String {
    plancraft_commands::i18n::translate(
        &plancraft_commands::notes::language(p),
        "render-watermark",
        &serde_json::Map::new(),
    )
}

/// `render.image` : PNG haute définition de la vue 3D depuis une caméra (REQ-01, REQ-02,
/// REQ-05 à REQ-08).
pub struct RenderImage {
    render: ViewRender,
}

impl RenderImage {
    pub fn new(adapter: Adapter) -> Self {
        Self {
            render: ViewRender::new(adapter),
        }
    }
}

impl CommandInfo for RenderImage {
    type Input = RenderImageInput;
    type Output = RenderImageOutput;
    const NAME: &'static str = "render.image";
    const SUMMARY_KEY: &'static str = "render-image-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "view_not_found",
        "render_too_large",
        "render_unavailable",
        "write_failed",
    ];
    const LONG_RUNNING: bool = true;
}

impl Query<Workspace> for RenderImage {
    fn run(
        &self,
        input: RenderImageInput,
        ws: &Workspace,
    ) -> Result<RenderImageOutput, CommandError> {
        let size = [input.width_px, input.height_px];
        let (long, short) = (size[0].max(size[1]), size[0].min(size[1]));
        if long > MAX_IMAGE[0] || short > MAX_IMAGE[1] || short == 0 {
            return Err(too_large("/width_px", size, MAX_IMAGE));
        }
        let p = &ws.doc(&input.doc)?.project;
        let id = input.view_id.as_deref().unwrap_or(DEFAULT_VIEW_3D);
        let v = view3d(ws, &input.doc, id)?.clone();
        let cam = match &input.camera {
            Some(c) => Camera3 {
                position: c.position,
                target: c.target,
                fov_deg: c.fov_deg.unwrap_or(v.fov_deg),
            },
            None => v.camera(p),
        };
        ws.progress(0, Self::SUMMARY_KEY)?;
        let mut guard = self.render.renderer()?;
        let r = guard.as_mut().expect("rendu créé");
        let tile = r.gpu().max_texture_side().min(TILE);
        let mut img = crate::export::tiled(size, tile, |t, done, total| {
            ws.progress((done * 90 / total) as u8, Self::SUMMARY_KEY)?;
            Ok(r.render_3d_tile(p, &v, &cam, size, t, true))
        })?;
        drop(guard);
        if input.watermark.unwrap_or(false) {
            watermark(&mut img, &watermark_label(p));
        }
        let bytes = png_with_metadata(&img, None);
        ws.env()
            .write_file_atomic(&input.path, &bytes)
            .map_err(|e| write_failed(&input.path, e.detail))?;
        ws.progress(100, Self::SUMMARY_KEY)?;
        Ok(RenderImageOutput {
            path: input.path,
            width_px: img.width,
            height_px: img.height,
            ai_generated: false,
        })
    }
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RenderPanoramaInput {
    /// Document visé.
    pub doc: String,
    /// Point de vue en plan `[x, y]`, en mm.
    pub position: [f64; 2],
    /// Niveau du point ; le premier niveau par défaut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
    /// Hauteur de l'œil au-dessus du plancher, en mm ; celle de la vue 3D (1 600) par défaut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height_mm: Option<f64>,
    /// Largeur de l'image ; hauteur moitié (2:1).
    #[schemars(range(min = 64))]
    pub width_px: u32,
    /// Fichier `.png` écrit.
    pub path: String,
    /// Vue 3D d'où viennent les niveaux montrés ; `3d` par défaut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view_id: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct RenderPanoramaOutput {
    pub path: String,
    pub width_px: u32,
    pub height_px: u32,
    /// Toujours faux : l'image vient du moteur 3D seul.
    pub ai_generated: bool,
}

/// `render.panorama` : image équirectangulaire 2:1 depuis un point (REQ-03).
pub struct RenderPanorama {
    render: ViewRender,
}

impl RenderPanorama {
    pub fn new(adapter: Adapter) -> Self {
        Self {
            render: ViewRender::new(adapter),
        }
    }
}

impl CommandInfo for RenderPanorama {
    type Input = RenderPanoramaInput;
    type Output = RenderPanoramaOutput;
    const NAME: &'static str = "render.panorama";
    const SUMMARY_KEY: &'static str = "render-panorama-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "view_not_found",
        "level_not_found",
        "invalid_input",
        "render_too_large",
        "render_unavailable",
        "write_failed",
    ];
    const LONG_RUNNING: bool = true;
}

impl Query<Workspace> for RenderPanorama {
    fn run(
        &self,
        input: RenderPanoramaInput,
        ws: &Workspace,
    ) -> Result<RenderPanoramaOutput, CommandError> {
        let w = input.width_px;
        if w > MAX_PANORAMA_WIDTH {
            return Err(too_large(
                "/width_px",
                [w, w / 2],
                [MAX_PANORAMA_WIDTH, MAX_PANORAMA_WIDTH / 2],
            ));
        }
        if w < 64 {
            return Err(CommandError::new(plancraft_commands::codes::INVALID_INPUT)
                .param("command", Self::NAME)
                .param("field", "/width_px")
                .at("/width_px"));
        }
        let p = &ws.doc(&input.doc)?.project;
        let level = match input.level_id {
            Some(id) => p.levels.iter().find(|l| l.id == id).ok_or_else(|| {
                CommandError::new("level_not_found")
                    .param("level_id", id.to_string())
                    .at("/level_id")
            })?,
            None => p.levels.first().ok_or_else(|| {
                CommandError::new("level_not_found")
                    .param("level_id", "")
                    .at("/level_id")
            })?,
        };
        let id = input.view_id.as_deref().unwrap_or(DEFAULT_VIEW_3D);
        let v = view3d(ws, &input.doc, id)?.clone();
        let eye = [
            input.position[0],
            input.position[1],
            level.elevation + input.height_mm.unwrap_or(v.eye_height),
        ];
        // Faces d'un quart de la largeur : un pixel de face par pixel de l'équateur.
        let side = (w / 4).max(16);
        ws.progress(0, Self::SUMMARY_KEY)?;
        let mut guard = self.render.renderer()?;
        let r = guard.as_mut().expect("rendu créé");
        let tile = r.gpu().max_texture_side().min(TILE);
        let mut faces = Vec::new();
        for (k, dir) in FACES.iter().enumerate() {
            let cam = face_camera(eye, *dir, side);
            let img = crate::export::tiled([side, side], tile, |t, _, _| {
                Ok(r.render_3d_tile(p, &v, &cam, [side, side], t, true))
            })?;
            faces.push((cam, img));
            ws.progress(((k + 1) * 80 / FACES.len()) as u8, Self::SUMMARY_KEY)?;
        }
        drop(guard);
        let img = equirectangular(w, &faces);
        let bytes = png_with_metadata(&img, None);
        ws.env()
            .write_file_atomic(&input.path, &bytes)
            .map_err(|e| write_failed(&input.path, e.detail))?;
        ws.progress(100, Self::SUMMARY_KEY)?;
        Ok(RenderPanoramaOutput {
            path: input.path,
            width_px: img.width,
            height_px: img.height,
            ai_generated: false,
        })
    }
}
