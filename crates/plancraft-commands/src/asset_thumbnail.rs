//! Vignette d'une image du projet (S24.19) : `asset.thumbnail`, lecture. Les panneaux montrent
//! une photo sans en charger les octets d'origine.

use base64::Engine;
use plancraft_io::underlay::{encode_image, reduced_image, Kind};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Query, Registry};

/// Grands côtés possibles, en pixels.
const SIZES: [u32; 3] = [64, 128, 256];

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ThumbnailInput {
    /// Document visé.
    pub doc: String,
    /// Image du projet : empreinte de la ressource.
    pub asset_id: String,
    /// Grand côté de la vignette en pixels : 64, 128 (défaut) ou 256.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_px: Option<u32>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ThumbnailOutput {
    pub asset_id: String,
    /// Image PNG en base64, aux proportions de l'original et redressée (orientation EXIF).
    pub png_base64: String,
    /// Largeur de la vignette, en pixels.
    pub width: u32,
    /// Hauteur de la vignette, en pixels.
    pub height: u32,
}

/// `asset.thumbnail` : vignette d'une image du projet.
pub struct AssetThumbnail;
impl CommandInfo for AssetThumbnail {
    type Input = ThumbnailInput;
    type Output = ThumbnailOutput;
    const NAME: &'static str = "asset.thumbnail";
    const EXAMPLES: &'static [crate::Example] = &[crate::Example {
        input: r#"{"doc": "doc-1", "asset_id": "61792fd055799a0df9e7ad0d7464c28f15a152fcd02aaa337d62bbd61ae2110d"}"#,
        output: r#"{"asset_id": "61792fd055799a0df9e7ad0d7464c28f15a152fcd02aaa337d62bbd61ae2110d", "png_base64": "iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAYAAABytg0kAAAAHUlEQVR4AQESAO3/AICAgP+AgID/AICAgP+AgID/VvQJ/d2Kfl8AAAAASUVORK5CYII=", "width": 2, "height": 2}"#,
    }];
    const SUMMARY_KEY: &'static str = "asset-thumbnail-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "asset_not_found",
        "unsupported_image",
        "image_too_many_pixels",
        "invalid_input",
    ];
}

impl Query<Workspace> for AssetThumbnail {
    fn run(&self, input: ThumbnailInput, ws: &Workspace) -> Result<ThumbnailOutput, CommandError> {
        let size = input.size_px.unwrap_or(128);
        if !SIZES.contains(&size) {
            return Err(CommandError::new(crate::codes::INVALID_INPUT)
                .param("field", "size_px")
                .param("detail", size.to_string())
                .at("/size_px"));
        }
        let d = ws.doc(&input.doc)?;
        let bytes = d.assets.get(&input.asset_id);
        let bytes = bytes.ok_or_else(|| {
            CommandError::new("asset_not_found")
                .param("asset_id", input.asset_id.clone())
                .at("/asset_id")
        })?;
        let name = crate::file::asset_name(&d.project, &input.asset_id);
        let raster = reduced_image(bytes, size)
            .map_err(|e| crate::file::image_refused(e, name).at("/asset_id"))?;
        Ok(ThumbnailOutput {
            asset_id: input.asset_id,
            png_base64: base64::engine::general_purpose::STANDARD
                .encode(encode_image(&raster, Kind::Png)),
            width: raster.width,
            height: raster.height,
        })
    }
}

pub(crate) fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(AssetThumbnail)
}
