//! Commande `variant.compare` (S13.3/REQ-04) : indicateurs et image du plan de chaque variante,
//! au même cadrage pour les voir côte à côte. Elle vit avec le rendu, comme `view.render`.

use plancraft_commands::estimate::{BuildInput, EstimateBuild};
use plancraft_commands::surface::{report, ReportPhase};
use plancraft_commands::variant::{name, variant_not_found, variant_workspace};
use plancraft_commands::{CommandError, CommandInfo, Query, Workspace};
use plancraft_model::ProjectId;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::command::{RenderInput, ViewRender};
use crate::Adapter;

/// Taille par défaut de l'image de chaque variante, en pixels.
pub const COMPARE_SIZE: [u32; 2] = [640, 480];

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CompareInput {
    /// Document visé.
    pub doc: String,
    /// Variantes à comparer (2 à 10 ; l'identifiant du projet désigne la principale).
    #[schemars(length(min = 1, max = 10))]
    pub variant_ids: Vec<ProjectId>,
    /// Niveau montré ; par défaut le premier.
    #[serde(default)]
    pub level_id: Option<ProjectId>,
    /// Largeur de chaque image (640 par défaut).
    #[serde(default)]
    #[schemars(range(min = 1, max = 2048))]
    pub width: Option<u32>,
    /// Hauteur de chaque image (480 par défaut).
    #[serde(default)]
    #[schemars(range(min = 1, max = 2048))]
    pub height: Option<u32>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct VariantFigures {
    pub variant_id: ProjectId,
    pub name: String,
    /// Surface habitable selon la règle du pays (S05.2), état projeté ; absente sans règle.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub habitable_mm2: Option<f64>,
    /// Surface de plancher des pièces, état projeté.
    pub floor_mm2: f64,
    /// Nombre de pièces, tous niveaux.
    pub rooms: u64,
    /// Coût estimé hors taxes (S17.4), sans marge ; absent si aucun prix ne s'applique.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub estimate_ht_cents: Option<i64>,
    /// Plan du niveau en PNG base64, au même cadrage pour toutes les variantes ; absent si
    /// aucun moteur de rendu n'est disponible (voir `warnings`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan_png: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CompareOutput {
    pub variants: Vec<VariantFigures>,
    /// `render_unavailable` : pas d'images sur cette machine.
    pub warnings: Vec<String>,
}

/// `variant.compare` ; le rendu est créé au premier appel.
pub struct VariantCompare {
    render: ViewRender,
}

impl VariantCompare {
    pub fn new(adapter: Adapter) -> Self {
        Self {
            render: ViewRender::new(adapter),
        }
    }
}

impl CommandInfo for VariantCompare {
    type Input = CompareInput;
    type Output = CompareOutput;
    const NAME: &'static str = "variant.compare";
    const SUMMARY_KEY: &'static str = "variant-compare-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "variant_not_found",
        "level_not_found",
        "invalid_project",
    ];
}

impl Query<Workspace> for VariantCompare {
    fn run(&self, input: CompareInput, ws: &Workspace) -> Result<CompareOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        for (i, id) in input.variant_ids.iter().enumerate() {
            if plancraft_model::variant::variant_flat(p, *id).is_none() {
                return Err(variant_not_found(*id).at(format!("/variant_ids/{i}")));
            }
        }
        if let Some(l) = input.level_id {
            if !p.levels.iter().any(|x| x.id == l) {
                return Err(CommandError::new("level_not_found")
                    .param("level_id", l.to_string())
                    .at("/level_id"));
            }
        }
        let level = input.level_id.or_else(|| p.levels.first().map(|l| l.id));
        let spaces: Vec<Workspace> = input
            .variant_ids
            .iter()
            .map(|id| variant_workspace(ws, &input.doc, *id))
            .collect::<Result<_, _>>()?;
        let (w, h) = (
            input.width.unwrap_or(COMPARE_SIZE[0]),
            input.height.unwrap_or(COMPARE_SIZE[1]),
        );
        let request = |bbox: Option<[f64; 4]>| RenderInput {
            doc: input.doc.clone(),
            view: "plan".into(),
            level_id: level,
            bbox,
            object_ids: None,
            width: Some(w),
            height: Some(h),
            labels: false,
            screen_filters: false,
        };
        // Cadrage commun : emprise de toutes les variantes (REQ-05, côte à côte).
        let mut warnings = Vec::new();
        let mut frame: Option<[f64; 4]> = None;
        for s in &spaces {
            match self.render.run(request(None), s) {
                Ok(o) => {
                    let b = o.bbox;
                    frame = Some(match frame {
                        None => b,
                        Some(f) => [
                            f[0].min(b[0]),
                            f[1].min(b[1]),
                            f[2].max(b[2]),
                            f[3].max(b[3]),
                        ],
                    });
                }
                Err(e) if e.code == "render_unavailable" => {
                    warnings.push("render_unavailable".to_owned());
                    frame = None;
                    break;
                }
                Err(e) => return Err(e),
            }
        }
        let mut variants = Vec::with_capacity(spaces.len());
        for (id, s) in input.variant_ids.iter().zip(&spaces) {
            let shown = &s.doc(&input.doc)?.project;
            let surfaces = report(shown, None, ReportPhase::Projected);
            let estimate = EstimateBuild.run(
                BuildInput {
                    doc: input.doc.clone(),
                    margin_pct: None,
                    overrides: Vec::new(),
                    group_by: Vec::new(),
                    locale: None,
                },
                s,
            )?;
            let priced = estimate.totals.ht_cents != 0;
            let plan_png = match frame {
                Some(f) => Some(self.render.run(request(Some(f)), s)?.png_base64),
                None => None,
            };
            variants.push(VariantFigures {
                variant_id: *id,
                name: name(p, *id).unwrap_or_default(),
                habitable_mm2: surfaces.totals.habitable_mm2,
                floor_mm2: surfaces.totals.floor_mm2,
                rooms: shown.levels.iter().map(|l| l.rooms.len() as u64).sum(),
                estimate_ht_cents: priced.then_some(estimate.totals.ht_cents),
                plan_png,
            });
        }
        Ok(CompareOutput { variants, warnings })
    }
}
