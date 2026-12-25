//! Vue du projet dans le client IA (S02.8, extension MCP Apps).
//!
//! - `view.app` : point d'entrée de la vue. Il désigne la ressource d'interface que le client
//!   affiche (`ui://plancraft/view`), résume le projet en une phrase et, pour un client sans
//!   MCP Apps (ou la ligne de commande), rend l'image PNG de la vue (REQ-07).
//! - `view.plan.pick` : objet sous un pixel d'une image de `view.render` en vue plan, pour que
//!   la vue transmette à l'agent ce que la personne a cliqué (REQ-05). La vue 3D a déjà
//!   `view.3d.pick` (S06.2).
//!
//! La vue elle-même (HTML embarqué dans `plancraft-mcp`) ne lit et ne modifie le projet que par
//! ces outils et ceux du registre (`view.render`, `view.3d.orbit`, `selection.set`), REQ-06.

use plancraft_commands::i18n;
use plancraft_commands::{CommandError, CommandInfo, Example, Query, Workspace};
use plancraft_model::ProjectId;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::command::{plan_drawing, RenderInput, ViewRender, DEFAULT_SIZE, MAX_SIDE};
use crate::index::SpatialIndex;
use crate::Adapter;

/// Ressource d'interface de la vue du projet (MCP Apps).
pub const APP_RESOURCE_URI: &str = "ui://plancraft/view";

/// Tolérance de sélection, en pixels (comme l'application de bureau).
const PICK_TOLERANCE_PX: f64 = 4.0;

/// Mode d'affichage de la vue.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum AppMode {
    /// Vue plan du niveau.
    #[default]
    Plan,
    /// Vue 3D en orbite (REQ-04).
    #[serde(rename = "3d")]
    ThreeD,
}

impl AppMode {
    /// Vue de `view.render` correspondante.
    pub fn view(self) -> &'static str {
        match self {
            AppMode::Plan => plancraft_commands::view::DEFAULT_VIEW,
            AppMode::ThreeD => plancraft_commands::view3d::DEFAULT_VIEW_3D,
        }
    }
}

fn yes() -> bool {
    true
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AppInput {
    /// Document visé.
    pub doc: String,
    /// `plan` (par défaut) ou `3d`.
    #[serde(default)]
    pub mode: AppMode,
    /// Niveau montré ; par défaut celui de la vue.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
    /// Rendre l'image PNG de la vue (par défaut). Le serveur MCP passe `false` quand le client
    /// affiche la ressource d'interface, qui demande elle-même ses images.
    #[serde(default = "yes")]
    pub image: bool,
    /// Largeur de l'image en pixels (1024 par défaut, 4096 au plus).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1))]
    pub width: Option<u32>,
    /// Hauteur de l'image en pixels (768 par défaut, 4096 au plus).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1))]
    pub height: Option<u32>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct AppOutput {
    /// Ressource d'interface à afficher (`ui://plancraft/view`).
    pub resource_uri: String,
    /// Document visé, repris pour la vue.
    pub doc: String,
    /// Mode affiché.
    pub mode: AppMode,
    /// Niveau demandé.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
    /// Image PNG de la vue, encodée en base64 (absente si `image` vaut `false`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_png: Option<String>,
    /// Résumé du projet dans sa langue.
    pub summary: String,
}

/// `view.app` ; le rendu de l'image est créé au premier appel qui en demande une.
pub struct ViewApp {
    render: ViewRender,
}

impl ViewApp {
    pub fn new(adapter: Adapter) -> Self {
        Self {
            render: ViewRender::new(adapter),
        }
    }
}

impl CommandInfo for ViewApp {
    type Input = AppInput;
    type Output = AppOutput;
    const NAME: &'static str = "view.app";
    const SUMMARY_KEY: &'static str = "view-app-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "level_not_found",
        "image_too_large",
        "render_unavailable",
    ];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "image": false}"#,
        output: r#"{"resource_uri": "ui://plancraft/view", "doc": "doc-1", "mode": "plan", "summary": "Projet « Maison » : 1 niveau(x), 0 mur(s), 0 ouverture(s), 0 pièce(s). Vue plan."}"#,
    }];
}

impl Query<Workspace> for ViewApp {
    fn run(&self, input: AppInput, ws: &Workspace) -> Result<AppOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        if let Some(id) = input.level_id {
            if !p.levels.iter().any(|l| l.id == id) {
                return Err(CommandError::new("level_not_found")
                    .param("level_id", id.to_string())
                    .at("/level_id"));
            }
        }
        let summary = summary(p, input.mode);
        let image_png = if input.image {
            let out = self.render.run(
                RenderInput {
                    doc: input.doc.clone(),
                    view: input.mode.view().into(),
                    level_id: input.level_id,
                    bbox: None,
                    object_ids: None,
                    width: input.width,
                    height: input.height,
                    labels: false,
                    screen_filters: false,
                },
                ws,
            )?;
            Some(out.png_base64)
        } else {
            None
        };
        Ok(AppOutput {
            resource_uri: APP_RESOURCE_URI.into(),
            doc: input.doc,
            mode: input.mode,
            level_id: input.level_id,
            image_png,
            summary,
        })
    }
}

/// Résumé du projet dans sa langue : nom, niveaux, murs, ouvertures, pièces, mode montré.
pub fn summary(p: &plancraft_model::Project, mode: AppMode) -> String {
    let walls: usize = p.levels.iter().map(|l| l.walls.len()).sum();
    let openings: usize = p
        .levels
        .iter()
        .flat_map(|l| &l.walls)
        .map(|w| w.openings.len())
        .sum();
    let rooms: usize = p.levels.iter().map(|l| l.rooms.len()).sum();
    let mut params = Map::new();
    params.insert("name".into(), Value::from(p.name.clone()));
    params.insert("levels".into(), json!(p.levels.len()));
    params.insert("walls".into(), json!(walls));
    params.insert("openings".into(), json!(openings));
    params.insert("rooms".into(), json!(rooms));
    params.insert(
        "mode".into(),
        Value::from(match mode {
            AppMode::Plan => "plan",
            AppMode::ThreeD => "3d",
        }),
    );
    i18n::translate(
        &plancraft_commands::notes::language(p),
        "mcp-app-summary",
        &params,
    )
}

// --- view.plan.pick ---------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlanPickInput {
    /// Document visé.
    pub doc: String,
    /// Vue plan visée (`plan` par défaut), comme `view.render`.
    #[serde(default = "plan")]
    pub view: String,
    /// Niveau, comme `view.render`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
    /// Pixel cliqué `[x, y]`, origine en haut à gauche.
    pub pixel: [f64; 2],
    /// Taille de l'image en pixels `[largeur, hauteur]` (1 024 × 768 par défaut, comme
    /// `view.render`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub viewport: Option<[u32; 2]>,
    /// Image rendue avec les métiers montrés à l'écran seulement, comme `view.render`.
    #[serde(default)]
    pub screen_filters: bool,
}

fn plan() -> String {
    plancraft_commands::view::DEFAULT_VIEW.into()
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct PlanPickOutput {
    /// Objet sous le pixel ; absent : rien.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub object_id: Option<ProjectId>,
    /// Catégorie dessinée de l'objet (`wall`, `opening`, `room`…).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    /// Point cliqué `[x, y]` en mm.
    pub point: [f64; 2],
}

/// `view.plan.pick` : sélection dans une image de la vue plan (S02.8/REQ-05), sans GPU.
pub struct ViewPlanPick;

impl CommandInfo for ViewPlanPick {
    type Input = PlanPickInput;
    type Output = PlanPickOutput;
    const NAME: &'static str = "view.plan.pick";
    const SUMMARY_KEY: &'static str = "view-plan-pick-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "view_not_found",
        "level_not_found",
        "image_too_large",
    ];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "pixel": [512, 384]}"#,
        output: r#"{"point": [4000.0, 4000.0]}"#,
    }];
}

impl Query<Workspace> for ViewPlanPick {
    fn run(&self, input: PlanPickInput, ws: &Workspace) -> Result<PlanPickOutput, CommandError> {
        let [w, h] = input.viewport.unwrap_or(DEFAULT_SIZE);
        if w > MAX_SIDE || h > MAX_SIDE {
            return Err(CommandError::new("image_too_large")
                .param("max", MAX_SIDE)
                .at("/viewport"));
        }
        let render = RenderInput {
            doc: input.doc,
            view: input.view,
            level_id: input.level_id,
            bbox: None,
            object_ids: None,
            width: Some(w),
            height: Some(h),
            labels: false,
            screen_filters: input.screen_filters,
        };
        // Même cadrage que `view.render` pour la même entrée : le pixel désigne le même point.
        let d = plan_drawing(ws, &render, [w.max(1), h.max(1)])?;
        let point = d.view.to_world(input.pixel);
        let hit = d.level.and_then(|level| {
            let index = SpatialIndex::new(&d.scene, d.scene.on_level(level).map(|(i, _)| i));
            index.pick(&d.scene, point, PICK_TOLERANCE_PX / d.view.px_per_mm())
        });
        let item = hit.map(|i| &d.scene.items[i]);
        Ok(PlanPickOutput {
            object_id: item.map(|i| i.object_id),
            category: item.map(|i| i.category.clone()),
            point,
        })
    }
}
