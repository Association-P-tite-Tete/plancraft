//! Commande `proposal.preview` (S13.2/REQ-02, REQ-03) : image d'une proposition, seule ou avant
//! et après côte à côte, et différences avec le projet. Elle vit avec le rendu, comme
//! `view.render` qu'elle appelle.

use base64::Engine;
use plancraft_commands::proposal::{diff, proposal, proposed_workspace, Diff};
use plancraft_commands::{CommandError, CommandInfo, Query, Workspace};
use plancraft_model::ProjectId;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::command::{RenderInput, RenderOutput, ViewRender, DEFAULT_SIZE, MAX_SIDE};
use crate::{Adapter, Image};

/// Largeur du trait qui sépare l'avant de l'après, en pixels.
const SEPARATOR_PX: u32 = 4;
/// Couleur du trait de séparation.
const SEPARATOR_RGBA: [u8; 4] = [96, 96, 96, 255];

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PreviewInput {
    /// Document visé.
    pub doc: String,
    /// Proposition à montrer.
    pub proposal_id: String,
    /// Vue, comme pour `view.render` (`plan` par défaut).
    #[serde(default = "plan")]
    pub view: String,
    /// Niveau ; par défaut celui de la vue.
    #[serde(default)]
    pub level_id: Option<ProjectId>,
    /// Avant/après : l'état actuel à gauche, l'état proposé à droite, au même cadrage.
    #[serde(default)]
    pub compare: bool,
    /// Largeur d'une image en pixels (1024 par défaut) ; avant/après : largeur de chaque moitié.
    #[serde(default)]
    #[schemars(range(min = 1))]
    pub width: Option<u32>,
    /// Hauteur en pixels (768 par défaut).
    #[serde(default)]
    #[schemars(range(min = 1))]
    pub height: Option<u32>,
}

fn plan() -> String {
    "plan".into()
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct PreviewOutput {
    /// Image PNG encodée en base64 (contenu image en MCP).
    pub png_base64: String,
    pub width: u32,
    pub height: u32,
    /// Image avant/après.
    pub compare: bool,
    /// Objets ajoutés, supprimés et modifiés par la proposition.
    pub diff: Diff,
}

/// `proposal.preview` ; le rendu est créé au premier appel.
pub struct ProposalPreview {
    render: ViewRender,
}

impl ProposalPreview {
    pub fn new(adapter: Adapter) -> Self {
        Self {
            render: ViewRender::new(adapter),
        }
    }
}

impl CommandInfo for ProposalPreview {
    type Input = PreviewInput;
    type Output = PreviewOutput;
    const NAME: &'static str = "proposal.preview";
    const SUMMARY_KEY: &'static str = "proposal-preview-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "proposal_not_found",
        "view_not_found",
        "level_not_found",
        "image_too_large",
        "render_unavailable",
    ];
}

fn decode(o: &RenderOutput) -> Result<Image, CommandError> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(&o.png_base64)
        .map_err(|e| CommandError::new("render_unavailable").param("detail", e.to_string()))?;
    Image::from_png(&bytes).map_err(|e| CommandError::new("render_unavailable").param("detail", e))
}

/// Deux images de même hauteur côte à côte, séparées par un trait.
pub fn side_by_side(left: &Image, right: &Image) -> Image {
    let height = left.height.max(right.height);
    let width = left.width + SEPARATOR_PX + right.width;
    let mut rgba = vec![255u8; (width * height * 4) as usize];
    let mut put = |x: u32, y: u32, px: [u8; 4]| {
        let i = ((y * width + x) * 4) as usize;
        rgba[i..i + 4].copy_from_slice(&px);
    };
    for y in 0..height {
        for x in 0..left.width {
            if y < left.height {
                put(x, y, left.pixel(x, y));
            }
        }
        for x in 0..SEPARATOR_PX {
            put(left.width + x, y, SEPARATOR_RGBA);
        }
        for x in 0..right.width {
            if y < right.height {
                put(left.width + SEPARATOR_PX + x, y, right.pixel(x, y));
            }
        }
    }
    Image {
        width,
        height,
        rgba,
    }
}

impl Query<Workspace> for ProposalPreview {
    fn run(&self, input: PreviewInput, ws: &Workspace) -> Result<PreviewOutput, CommandError> {
        let p = proposal(ws, &input.doc, &input.proposal_id)?;
        let d = diff(&ws.doc(&input.doc)?.project, &p.project);
        let proposed = proposed_workspace(ws, &input.doc, p)?;
        let (w, h) = (
            input.width.unwrap_or(DEFAULT_SIZE[0]),
            input.height.unwrap_or(DEFAULT_SIZE[1]),
        );
        let request = |bbox: Option<[f64; 4]>, level_id: Option<ProjectId>| RenderInput {
            doc: input.doc.clone(),
            view: input.view.clone(),
            level_id,
            bbox,
            object_ids: None,
            width: Some(w),
            height: Some(h),
            labels: false,
            screen_filters: false,
        };
        let after = self.render.run(request(None, input.level_id), &proposed)?;
        if !input.compare {
            return Ok(PreviewOutput {
                png_base64: after.png_base64,
                width: after.width,
                height: after.height,
                compare: false,
                diff: d,
            });
        }
        if 2 * w + SEPARATOR_PX > MAX_SIDE {
            return Err(CommandError::new("image_too_large")
                .param("max", MAX_SIDE)
                .at("/width"));
        }
        // Même niveau et même cadrage des deux côtés : l'emprise commune des deux états.
        let level = input.level_id.or(after.level_id);
        let before = self.render.run(request(None, level), ws)?;
        let (before, after) = if input.view == "3d" {
            (before, after)
        } else {
            let (a, b) = (before.bbox, after.bbox);
            let frame = [
                a[0].min(b[0]),
                a[1].min(b[1]),
                a[2].max(b[2]),
                a[3].max(b[3]),
            ];
            (
                self.render.run(request(Some(frame), level), ws)?,
                self.render.run(request(Some(frame), level), &proposed)?,
            )
        };
        let img = side_by_side(&decode(&before)?, &decode(&after)?);
        Ok(PreviewOutput {
            png_base64: base64::engine::general_purpose::STANDARD.encode(img.to_png()),
            width: img.width,
            height: img.height,
            compare: true,
            diff: d,
        })
    }
}
