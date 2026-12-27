//! Commande `view.render` (S02.4) : image PNG d'une vue, pour l'IA.
//!
//! Elle vit avec le rendu (le registre des commandes ne dépend pas du GPU) ; [`registry`] donne
//! le registre complet utilisé par la ligne de commande et le serveur MCP. Le rendu est créé au
//! premier appel (GPU s'il y en a un, sinon adaptateur logiciel) et gardé pour les suivants.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use base64::Engine;
use plancraft_commands::describe::short_id;
use plancraft_commands::view::{view, PlanView};
use plancraft_commands::visibility::Trade;
use plancraft_commands::{CommandError, CommandInfo, Query, Registry, Workspace};
use plancraft_model::{Project, ProjectId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::scene::{bbox, Item, Scene, Shape};
use crate::{plan_scene, Adapter, Renderer2d, UnderlayLayer};

/// Côté maximal d'une image, en pixels (REQ-09).
pub const MAX_SIDE: u32 = 4096;
/// Taille par défaut d'une image.
pub const DEFAULT_SIZE: [u32; 2] = [1024, 768];
/// Grand côté par défaut de l'image d'une feuille (S11.1), en pixels.
pub const SHEET_LONG_SIDE: u32 = 2048;
/// Hauteur des repères, en pixels.
const LABEL_PX: f64 = 12.0;

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RenderInput {
    /// Document visé.
    pub doc: String,
    /// Vue : `plan` (vue plan du document), `3d` (vue 3D du document, S06.2), identifiant d'une
    /// élévation (S06.3), d'une vue enregistrée (S06.6), d'une feuille de mise en page (S11.1),
    /// d'un plan de masse (S20.3) ou d'une autre vue ouverte.
    #[serde(default = "plan")]
    pub view: String,
    /// Niveau ; par défaut celui de la vue (ou celui des objets cadrés). En 3D : seul ce niveau
    /// est montré.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
    /// Zone à cadrer `[xmin, ymin, xmax, ymax]` en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bbox: Option<[f64; 4]>,
    /// Objets à cadrer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub object_ids: Option<Vec<ProjectId>>,
    /// Largeur en pixels (1024 par défaut, 4096 au plus ; feuille : proportions du papier,
    /// grand côté de 2048 par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1))]
    pub width: Option<u32>,
    /// Hauteur en pixels (768 par défaut, 4096 au plus).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1))]
    pub height: Option<u32>,
    /// Superpose l'identifiant court de chaque objet visible (vue plan).
    #[serde(default)]
    pub labels: bool,
    /// Vue plan : ne dessine que les métiers et les objets montrés à l'écran
    /// (`view.visibility.set`) ; sans ce choix, tout est dessiné.
    #[serde(default)]
    pub screen_filters: bool,
}

fn plan() -> String {
    "plan".into()
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct RenderOutput {
    /// Image PNG encodée en base64 (contenu image en MCP).
    pub png_base64: String,
    pub width: u32,
    pub height: u32,
    /// Échelle de la vue `1:50` ; `perspective` pour la vue 3D.
    pub scale: String,
    pub level_id: Option<ProjectId>,
    /// Partie du projet montrée `[xmin, ymin, xmax, ymax]` en mm (en 3D : emprise en plan des
    /// niveaux montrés).
    pub bbox: [f64; 4],
}

/// `view.render` ; le rendu est créé au premier appel : GPU au bureau, rendu logiciel dans le
/// navigateur (S14.22).
pub struct ViewRender {
    renderer: Mutex<Option<Renderer2d>>,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    adapter: Adapter,
}

impl ViewRender {
    pub fn new(adapter: Adapter) -> Self {
        Self {
            renderer: Mutex::new(None),
            adapter,
        }
    }
}

impl ViewRender {
    pub(crate) fn renderer(
        &self,
    ) -> Result<std::sync::MutexGuard<'_, Option<Renderer2d>>, CommandError> {
        let mut guard = self.renderer.lock().unwrap_or_else(|e| e.into_inner());
        if guard.is_none() {
            #[cfg(not(target_arch = "wasm32"))]
            {
                *guard = Some(crate::PlanRenderer::new(self.adapter).map_err(|e| {
                    CommandError::new("render_unavailable").param("detail", e.to_string())
                })?);
            }
            #[cfg(target_arch = "wasm32")]
            {
                *guard = Some(crate::soft::SoftRenderer::new());
            }
        }
        Ok(guard)
    }

    /// Image d'une élévation (S06.3), cadrée sur tout le dessin, sans grille.
    fn render_elevation(
        &self,
        p: &plancraft_model::Project,
        e: &plancraft_model::Elevation,
        viewport: [u32; 2],
    ) -> Result<RenderOutput, CommandError> {
        let (scene, bbox) = crate::elevation::elevation_scene(p, e)?;
        self.render_drawing(scene, bbox, e.id, e.scale, viewport)
    }

    /// Image d'un dessin de vue (élévation, coupe) rangé au « niveau » `id`, cadrée sur tout le
    /// dessin, sans grille.
    fn render_drawing(
        &self,
        scene: Scene,
        bbox: [f64; 4],
        id: plancraft_model::ProjectId,
        scale: u32,
        viewport: [u32; 2],
    ) -> Result<RenderOutput, CommandError> {
        let v = framed(bbox, id, scale, viewport);
        let mut guard = self.renderer()?;
        let img = guard
            .as_mut()
            .expect("rendu créé")
            .render_full(&scene, &v, Some(id), None, &[]);
        Ok(RenderOutput {
            png_base64: base64::engine::general_purpose::STANDARD.encode(img.to_png()),
            width: img.width,
            height: img.height,
            scale: format!("1:{}", v.scale),
            level_id: None,
            bbox: v.visible(),
        })
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl ViewRender {
    /// Image d'une vue 3D (S06.2) : caméra de la vue, ou cadrage automatique sur les objets ou la
    /// zone demandés ; ombres comprises.
    fn render_3d(
        &self,
        ws: &Workspace,
        input: &RenderInput,
        view_id: &str,
        viewport: [u32; 2],
    ) -> Result<RenderOutput, CommandError> {
        let d = ws.doc(&input.doc)?;
        let p = &d.project;
        let mut v = plancraft_commands::view3d::view3d(ws, &input.doc, view_id)?.clone();
        if let Some(id) = input.level_id {
            if !p.levels.iter().any(|l| l.id == id) {
                return Err(CommandError::new("level_not_found")
                    .param("level_id", id.to_string())
                    .at("/level_id"));
            }
            v.visible_levels = Some(vec![id]);
        }
        let mut guard = self.renderer()?;
        let r = guard.as_mut().expect("rendu créé");
        let scene = r.scene_3d_with(p, &v, &d.assets);
        // Cadrage demandé : emprise 3D des objets, ou zone en plan sur la hauteur du projet.
        let mut target: Option<[[f64; 3]; 2]> = None;
        if let Some(ids) = &input.object_ids {
            for (i, id) in ids.iter().enumerate() {
                let b = scene.object_bbox(*id).or_else(|| {
                    plancraft_commands::describe::find_object(p, *id)
                        .map(|o| [[o.bbox[0], o.bbox[1], 0.0], [o.bbox[2], o.bbox[3], 0.0]])
                });
                let b = b.ok_or_else(|| {
                    CommandError::new("object_not_found")
                        .param("object_id", id.to_string())
                        .at(format!("/object_ids/{i}"))
                })?;
                target = Some(target.map_or(b, |[lo, hi]| {
                    [
                        [lo[0].min(b[0][0]), lo[1].min(b[0][1]), lo[2].min(b[0][2])],
                        [hi[0].max(b[1][0]), hi[1].max(b[1][1]), hi[2].max(b[1][2])],
                    ]
                }));
            }
        }
        if let (None, Some(b)) = (target, input.bbox) {
            let [lo, hi] = plancraft_commands::view3d::extent(p, &v)
                .unwrap_or([[0.0, 0.0, 0.0], [0.0, 0.0, 2700.0]]);
            target = Some([[b[0], b[1], lo[2]], [b[2], b[3], hi[2]]]);
        }
        let cam = match target {
            Some(b) => plancraft_commands::view3d::auto_camera(p, &v, Some(b)),
            // Un seul niveau demandé : cadré sur lui.
            None if input.level_id.is_some() && v.camera.is_none() => {
                plancraft_commands::view3d::auto_camera(p, &v, None)
            }
            None => v.camera(p),
        };
        let bbox = plancraft_commands::view3d::extent(p, &v)
            .map_or(plancraft_commands::view::EMPTY_EXTENT, |[lo, hi]| {
                [lo[0], lo[1], hi[0], hi[1]]
            });
        let img = r.render_3d_with(p, &v, &cam, viewport, true);
        Ok(RenderOutput {
            png_base64: base64::engine::general_purpose::STANDARD.encode(img.to_png()),
            width: img.width,
            height: img.height,
            scale: "perspective".into(),
            level_id: input.level_id,
            bbox,
        })
    }
}

/// Vue 3D dans le navigateur : l'image se lit sur le canevas déjà affiché, pas par commande.
#[cfg(target_arch = "wasm32")]
impl ViewRender {
    fn render_3d(
        &self,
        _ws: &Workspace,
        _input: &RenderInput,
        _view_id: &str,
        _viewport: [u32; 2],
    ) -> Result<RenderOutput, CommandError> {
        Err(CommandError::new("render_unavailable").param("detail", "3d"))
    }
}

impl CommandInfo for ViewRender {
    type Input = RenderInput;
    type Output = RenderOutput;
    const NAME: &'static str = "view.render";
    const SUMMARY_KEY: &'static str = "view-render-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "view_not_found",
        "level_not_found",
        "object_not_found",
        "image_too_large",
        "render_too_large",
        "render_unavailable",
    ];
}

/// Segments d'un chiffre hexadécimal en sept segments, dans une case de 0,6 × 1.
fn glyph(c: char) -> Vec<[[f64; 2]; 2]> {
    const A: [[f64; 2]; 2] = [[0.0, 1.0], [0.6, 1.0]];
    const B: [[f64; 2]; 2] = [[0.6, 1.0], [0.6, 0.5]];
    const C: [[f64; 2]; 2] = [[0.6, 0.5], [0.6, 0.0]];
    const D: [[f64; 2]; 2] = [[0.0, 0.0], [0.6, 0.0]];
    const E: [[f64; 2]; 2] = [[0.0, 0.0], [0.0, 0.5]];
    const F: [[f64; 2]; 2] = [[0.0, 0.5], [0.0, 1.0]];
    const G: [[f64; 2]; 2] = [[0.0, 0.5], [0.6, 0.5]];
    match c {
        '0' => vec![A, B, C, D, E, F],
        '1' => vec![B, C],
        '2' => vec![A, B, G, E, D],
        '3' => vec![A, B, G, C, D],
        '4' => vec![F, G, B, C],
        '5' => vec![A, F, G, C, D],
        '6' => vec![A, F, G, E, D, C],
        '7' => vec![A, B, C],
        '8' => vec![A, B, C, D, E, F, G],
        '9' => vec![A, B, C, D, F, G],
        'a' => vec![A, B, C, E, F, G],
        'b' => vec![C, D, E, F, G],
        'c' => vec![A, D, E, F],
        'd' => vec![B, C, D, E, G],
        'e' => vec![A, D, E, F, G],
        'f' => vec![A, E, F, G],
        _ => Vec::new(),
    }
}

/// Repère `text` centré sur `at`, de hauteur `h` mm.
fn label(text: &str, at: [f64; 2], h: f64) -> Vec<Vec<[f64; 2]>> {
    let advance = 0.9 * h;
    let x0 = at[0] - advance * text.chars().count() as f64 / 2.0 + 0.15 * h;
    let y0 = at[1] - h / 2.0;
    text.chars()
        .enumerate()
        .flat_map(|(i, c)| {
            glyph(c).into_iter().map(move |[p, q]| {
                let f = |r: [f64; 2]| [x0 + i as f64 * advance + r[0] * h, y0 + r[1] * h];
                vec![f(p), f(q)]
            })
        })
        .collect()
}

/// Vue d'un dessin (élévation, coupe) d'emprise `bbox`, cadrée avec sa marge.
fn framed(bbox: [f64; 4], id: ProjectId, scale: u32, viewport: [u32; 2]) -> PlanView {
    let mut v = PlanView {
        level_id: Some(id),
        scale,
        grid: false,
        viewport,
        ..PlanView::default()
    };
    let margin = 0.05 * (bbox[2] - bbox[0]).max(bbox[3] - bbox[1]).max(1000.0);
    v.fit([
        bbox[0] - margin,
        bbox[1] - margin,
        bbox[2] + margin,
        bbox[3] + margin,
    ]);
    v
}

/// Cadrage que `view.render` donne à l'élévation ou à la coupe `view` dans une image de
/// `viewport` pixels : pixel → point `[u, z]` du dessin (S24.10/REQ-13) ; `None` pour une autre
/// vue.
pub fn drawing_view(
    p: &plancraft_model::Project,
    view: &str,
    viewport: [u32; 2],
) -> Result<Option<PlanView>, CommandError> {
    let viewport = [viewport[0].max(1), viewport[1].max(1)];
    if let Some(e) = plancraft_commands::elevation::by_view(p, view) {
        let (_, bbox) = crate::elevation::elevation_scene(p, e)?;
        return Ok(Some(framed(bbox, e.id, e.scale, viewport)));
    }
    if let Some(s) = plancraft_commands::section::by_view(p, view) {
        let (_, bbox) = crate::section::section_scene(p, s)?;
        return Ok(Some(framed(bbox, s.id, s.scale, viewport)));
    }
    Ok(None)
}

fn union(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ]
}

impl Query<Workspace> for ViewRender {
    fn run(&self, input: RenderInput, ws: &Workspace) -> Result<RenderOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        // Feuille (S11.1) : toute la feuille, en mm papier, aux proportions du papier.
        let sheet = plancraft_commands::sheet::by_view(p, &input.view);
        let [w, h] = match sheet {
            Some(s) => crate::sheet::image_size(s, input.width, input.height, SHEET_LONG_SIDE),
            None => [
                input.width.unwrap_or(DEFAULT_SIZE[0]),
                input.height.unwrap_or(DEFAULT_SIZE[1]),
            ],
        };
        for (side, path) in [(w, "/width"), (h, "/height")] {
            if side > MAX_SIDE {
                return Err(CommandError::new("image_too_large")
                    .param("max", MAX_SIDE)
                    .at(path));
            }
        }
        if let Some(s) = sheet {
            let size = [w.max(1), h.max(1)];
            let mut guard = self.renderer()?;
            // Logo du cartouche (S11.2), lu dans les ressources du document.
            let logo = p
                .info
                .designer
                .as_ref()
                .and_then(|d| d.logo_asset_id.as_ref())
                .and_then(|id| ws.doc(&input.doc).ok()?.assets.get(id))
                .map(|b| b.as_slice());
            let img = crate::sheet::render_sheet_with_logo(
                guard.as_mut().expect("rendu créé"),
                p,
                s,
                size,
                logo,
            )?;
            let [sw, sh] = s.size();
            return Ok(RenderOutput {
                png_base64: base64::engine::general_purpose::STANDARD.encode(img.to_png()),
                width: img.width,
                height: img.height,
                scale: "1:1".into(),
                level_id: None,
                bbox: [0.0, 0.0, sw, sh],
            });
        }
        // Vue 3D (S06.2).
        if ws.doc(&input.doc)?.views_3d.contains_key(&input.view) {
            let view_id = input.view.clone();
            return self.render_3d(ws, &input, &view_id, [w.max(1), h.max(1)]);
        }
        // Élévation (S06.3) : son identifiant sert de vue.
        if let Some(e) = plancraft_commands::elevation::by_view(p, &input.view) {
            return self.render_elevation(p, e, [w.max(1), h.max(1)]);
        }
        // Coupe (S06.4) : son identifiant sert de vue.
        if let Some(s) = plancraft_commands::section::by_view(p, &input.view) {
            let (scene, bbox) = crate::section::section_scene(p, s)?;
            return self.render_drawing(scene, bbox, s.id, s.scale, [w.max(1), h.max(1)]);
        }
        // Plan de masse (S20.3) : son identifiant sert de vue.
        if let Some(sp) = plancraft_commands::siteplan::by_view(p, &input.view) {
            let (scene, bbox) = crate::siteplan::siteplan_scene(p, sp)?;
            return self.render_drawing(scene, bbox, sp.id, sp.scale, [w.max(1), h.max(1)]);
        }
        // Schéma unifilaire d'un tableau (S08.3/REQ-07) : l'identifiant du tableau sert de vue.
        if let Some(x) = plancraft_commands::elec_circuit::by_view(p, &input.view) {
            let (scene, bbox) = crate::elec::diagram_scene(p, x, None);
            return self.render_drawing(scene, bbox, x.id, 1, [w.max(1), h.max(1)]);
        }
        let d = plan_drawing(ws, &input, [w.max(1), h.max(1)])?;
        let mut guard = self.renderer()?;
        let img = guard.as_mut().expect("rendu créé").render_full(
            &d.scene,
            &d.view,
            d.level,
            d.ghost,
            &d.underlays,
        );
        Ok(RenderOutput {
            png_base64: base64::engine::general_purpose::STANDARD.encode(img.to_png()),
            width: img.width,
            height: img.height,
            scale: format!("1:{}", d.view.scale),
            level_id: d.level,
            bbox: d.view.visible(),
        })
    }
}

/// Dessin d'une vue plan (vue ouverte ou enregistrée) prêt à rendre : scène, vue cadrée,
/// niveau, niveau fantôme et calques de fond (S02.4, partagé avec `view.export`, S12.10).
pub(crate) struct PlanDrawing<'w> {
    pub scene: Scene,
    pub view: PlanView,
    pub level: Option<ProjectId>,
    pub ghost: Option<ProjectId>,
    pub underlays: Vec<UnderlayLayer<'w>>,
    /// Zone cadrée (demandée, objets, ou tout le niveau), avant les marges.
    pub target: Option<[f64; 4]>,
}

/// Dessin de la vue plan `input.view` du document, cadré dans une fenêtre de `viewport` pixels.
pub(crate) fn plan_drawing<'w>(
    ws: &'w Workspace,
    input: &RenderInput,
    viewport: [u32; 2],
) -> Result<PlanDrawing<'w>, CommandError> {
    plan_drawing_scaled(ws, input, viewport, None)
}

/// Dessin de la vue plan du document tel qu'elle est réglée (centre, zoom), sans recadrage :
/// vue interactive de l'application de bureau (S14.1).
pub(crate) fn plan_drawing_as_set<'w>(
    ws: &'w Workspace,
    input: &RenderInput,
    viewport: [u32; 2],
) -> Result<PlanDrawing<'w>, CommandError> {
    plan_drawing_framed(ws, input, viewport, None, false)
}

/// Comme [`plan_drawing`], à l'échelle `scale` si elle est donnée (taille des annotations).
pub(crate) fn plan_drawing_scaled<'w>(
    ws: &'w Workspace,
    input: &RenderInput,
    viewport: [u32; 2],
    scale: Option<u32>,
) -> Result<PlanDrawing<'w>, CommandError> {
    plan_drawing_framed(ws, input, viewport, scale, true)
}

/// Retire de la scène les objets des métiers masqués (S24.21/REQ-02). Le contour d'ensemble des
/// murs n'a pas d'identifiant : sa catégorie le range.
fn hide_trades(scene: &mut Scene, p: &Project, masked: &BTreeSet<Trade>) {
    let ids = plancraft_commands::visibility::masked(p, masked);
    scene.items.retain(|it| {
        if it.object_id.is_nil() {
            Trade::of_kind(crate::scene::base_category(&it.category))
                .is_none_or(|t| !masked.contains(&t))
        } else {
            !ids.contains(&it.object_id)
        }
    });
}

/// Niveau fantôme de la vue `v` quand elle montre `level` (S01.8/REQ-08).
fn ghost_of(v: &PlanView, p: &Project, level: Option<ProjectId>) -> Option<ProjectId> {
    let shown = PlanView {
        level_id: level,
        ..v.clone()
    };
    shown.ghost_level(p)
}

/// Comme [`plan_drawing_scaled`] ; `fit` : cadrer la zone demandée (sinon la vue garde son
/// centre et son zoom).
fn plan_drawing_framed<'w>(
    ws: &'w Workspace,
    input: &RenderInput,
    viewport: [u32; 2],
    scale: Option<u32>,
    fit: bool,
) -> Result<PlanDrawing<'w>, CommandError> {
    let p = &ws.doc(&input.doc)?.project;
    // Vue enregistrée (S06.6/REQ-06) : ses réglages appliqués à la vue plan du document.
    let saved = plancraft_commands::saved_view::by_view(p, &input.view);
    let mut v: PlanView = match saved {
        Some(s) => {
            let mut v = view(ws, &input.doc, plancraft_commands::view::DEFAULT_VIEW)?.clone();
            plancraft_commands::saved_view::apply(p, s, &mut v);
            v
        }
        None => view(ws, &input.doc, &input.view)?.clone(),
    };
    v.viewport = viewport;
    if let Some(s) = scale {
        v.scale = s;
    }
    // Objets des calques masqués dans la vue retirés (S01.5/REQ-05).
    // Objets hors de la phase de la vue retirés (S16.2/REQ-07 : provisoires absents de la
    // vue projet).
    // Métiers et objets masqués à l'écran (S24.21, S24.22) : ignorés par une vue enregistrée, un
    // export, un aperçu de validation et une image qui ne les demande pas.
    let masked = if input.screen_filters && saved.is_none() {
        plancraft_commands::visibility::hidden(ws, &input.doc, &input.view)
    } else {
        Default::default()
    };
    let kept = masked.visible_project(p);
    let phased = plancraft_commands::phase::visible_project(&kept, v.phase);
    let shown = plancraft_commands::layer::visible_project(&phased, &v.hidden_layers);
    // Plan de toiture (S24.23) : les toits seuls, sauf niveau ou objets demandés. Il ne suit pas
    // les métiers masqués du plan des niveaux.
    let roofs = v.shows_roofs(p) && input.level_id.is_none() && input.object_ids.is_none();
    if roofs {
        v.style_id = crate::model::ROOF_STYLE.into();
    }
    let mut scene: Scene = if roofs {
        crate::roof_plan::scene(&shown, v.active_level(p))
    } else {
        plan_scene(&shown)
    };
    // Code graphique des phases (S16.1/REQ-03 à REQ-06).
    if let Some(phase) = v.phase {
        crate::phase::apply(&mut scene, &shown, phase);
    }
    // Vue Lots (S05.5/REQ-10) : pièces teintées selon leur lot.
    if v.style_id == crate::lot::STYLE {
        crate::lot::apply(&mut scene, &shown);
    }
    // Vue Métrés (S17.2/REQ-08) : formes de métré et leurs quantités.
    if v.style_id == crate::takeoff::STYLE {
        crate::takeoff::apply(&mut scene, &shown, v.scale);
    }
    // Plan de toiture : pente et sens d'écoulement de chaque pan.
    if v.style_id == crate::model::ROOF_STYLE && !roofs {
        scene.items.extend(crate::model::roof_slopes(&shown));
    }
    if !roofs {
        // Cotes masquées sauf quelques-unes : seuls ces objets, pas les cotes automatiques.
        let only: Option<std::collections::BTreeSet<ProjectId>> =
            masked.partial.contains(&Trade::Dimensions).then(|| {
                plancraft_commands::visibility::objects(p)
                    .into_iter()
                    .filter(|(_, _, t)| *t == Trade::Dimensions)
                    .map(|(id, ..)| id)
                    .collect()
            });
        let (masked, alone) = (masked.trades, masked.objects);
        let drawn = |t: Trade| !masked.contains(&t);
        if !masked.is_empty() {
            hide_trades(&mut scene, p, &masked);
        }
        // Repères de coupe et d'élévation masqués un à un : le projet les garde.
        scene.items.retain(|it| !alone.contains(&it.object_id));
        if drawn(Trade::Dimensions) {
            // Cotes automatiques (S07.1), à l'échelle de la vue.
            let mut notes = crate::dimension::plan_items(p, v.scale, &v.hidden_layers)?;
            // Textes, repères et légendes (S07.3), taille en mm papier à l'échelle de la vue.
            notes.extend(crate::annotation::plan_items(p, v.scale, &v.hidden_layers));
            notes.retain(|it| !alone.contains(&it.object_id));
            if let Some(ids) = &only {
                notes.retain(|it| ids.contains(&it.object_id));
            }
            scene.items.extend(notes);
        }
        // Désordres de visite (S21.3).
        scene.items.extend(crate::defect::plan_items(p, v.scale));
        // Repères des objets numérotés par les nomenclatures (S17.3/REQ-06).
        let mut marks = Scene {
            items: crate::schedule::plan_items(&shown, v.scale, &v.hidden_layers, &scene.items),
            ..Default::default()
        };
        if !masked.is_empty() {
            hide_trades(&mut marks, p, &masked);
        }
        scene.items.append(&mut marks.items);
        // Étiquettes des pièces visibles (S05.3), taille en mm papier à l'échelle de la vue, là où
        // elles ne croisent rien de ce qui précède.
        if drawn(Trade::Rooms) {
            // Objets demandés : leur niveau n'est pas encore connu, tous sont étiquetés.
            let only: Option<Vec<ProjectId>> = input.object_ids.is_none().then(|| {
                let level = input.level_id.or_else(|| v.active_level(p));
                level.into_iter().chain(ghost_of(&v, p, level)).collect()
            });
            let only = only.as_deref();
            let labels = crate::room_label::plan_items_on(&shown, v.scale, &scene.items, only);
            scene.items.extend(labels);
        }
    }
    // Objets à cadrer : ils doivent exister ; leur niveau sert de niveau par défaut.
    let mut target: Option<[f64; 4]> = input.bbox.or(saved.and_then(|s| s.bbox));
    let mut level = input.level_id;
    if let Some(ids) = &input.object_ids {
        for (i, id) in ids.iter().enumerate() {
            let o = plancraft_commands::describe::find_object(p, *id).ok_or_else(|| {
                CommandError::new("object_not_found")
                    .param("object_id", id.to_string())
                    .at(format!("/object_ids/{i}"))
            })?;
            level = level.or(Some(o.level_id));
            let items: Vec<&Item> = scene
                .items
                .iter()
                .filter(|it| it.object_id == *id)
                .collect();
            let b = if items.is_empty() {
                o.bbox
            } else {
                bbox(items.iter().flat_map(|it| it.shape.points().iter()))
            };
            target = Some(target.map_or(b, |t| union(t, b)));
        }
    }
    if let Some(id) = level {
        if !p.levels.iter().any(|l| l.id == id) {
            return Err(CommandError::new("level_not_found")
                .param("level_id", id.to_string())
                .at("/level_id"));
        }
    }
    let level = level.or_else(|| v.active_level(p));
    // Calques de fond affichés du niveau (S12.1/REQ-11), sous ses objets.
    let doc = ws.doc(&input.doc)?;
    let underlays: Vec<UnderlayLayer<'_>> = p
        .levels
        .iter()
        .filter(|l| Some(l.id) == level && !roofs)
        .flat_map(|l| &l.underlays)
        .filter(|u| u.visible && u.opacity > 0.0)
        .filter_map(|u| {
            doc.assets.get(&u.asset_id).map(|b| UnderlayLayer {
                underlay: u,
                bytes: b.as_slice(),
            })
        })
        .collect();
    // Sans zone ni objets : tout le niveau, calques de fond compris.
    let target = target.or_else(|| {
        let pts: Vec<[f64; 2]> = scene
            .items
            .iter()
            .filter(|it| Some(it.level_id) == level)
            .flat_map(|it| it.shape.points().iter().copied())
            .chain(underlays.iter().flat_map(|l| l.underlay.corners()))
            .collect();
        (!pts.is_empty()).then(|| bbox(pts.iter()))
    });
    if let (Some(t), true) = (target, fit) {
        v.fit(t);
    }
    if input.labels {
        let k = v.px_per_mm();
        let visible = v.visible();
        let mut seen: Vec<(ProjectId, [f64; 4])> = Vec::new();
        for it in scene
            .items
            .iter()
            .filter(|it| Some(it.level_id) == level && !it.object_id.is_nil())
        {
            let b = it.bbox();
            match seen.iter_mut().find(|(id, _)| *id == it.object_id) {
                Some((_, sb)) => *sb = union(*sb, b),
                None => seen.push((it.object_id, b)),
            }
        }
        for (id, b) in seen {
            let c = [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0];
            if c[0] < visible[0] || c[0] > visible[2] || c[1] < visible[1] || c[1] > visible[3] {
                continue;
            }
            // Repère gardé entier dans l'image.
            let text = short_id(id);
            let h = LABEL_PX / k;
            let half = [0.45 * h * text.len() as f64 + h, h];
            let c = [
                c[0].clamp(
                    visible[0] + half[0],
                    (visible[2] - half[0]).max(visible[0] + half[0]),
                ),
                c[1].clamp(
                    visible[1] + half[1],
                    (visible[3] - half[1]).max(visible[1] + half[1]),
                ),
            ];
            // Fond blanc sous le repère, pour le lire par-dessus les traits.
            let (hw, hh) = (half[0] - 0.5 * h, 0.75 * h);
            scene.items.push(Item {
                text: None,
                object_id: ProjectId::nil(),
                level_id: level.unwrap_or_default(),
                category: "label_background".into(),
                version: 0,
                shape: Shape::Polygon(vec![
                    [c[0] - hw, c[1] - hh],
                    [c[0] + hw, c[1] - hh],
                    [c[0] + hw, c[1] + hh],
                    [c[0] - hw, c[1] + hh],
                ]),
                layers: Vec::new(),
                stroke: false,
            });
            for seg in label(&text, c, h) {
                scene.items.push(Item {
                    text: None,
                    object_id: ProjectId::nil(),
                    level_id: level.unwrap_or_default(),
                    category: "label".into(),
                    version: 0,
                    shape: Shape::Polyline(seg),
                    layers: Vec::new(),
                    stroke: true,
                });
            }
        }
    }
    // Niveau fantôme de la vue, relatif au niveau rendu (S01.8/REQ-08).
    let ghost = ghost_of(&v, p, level);
    Ok(PlanDrawing {
        scene,
        view: v,
        level,
        ghost,
        underlays,
        target,
    })
}

// --- view.3d.pick ------------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PickInput {
    /// Document visé.
    pub doc: String,
    /// Vue 3D visée (`3d` par défaut).
    #[serde(default = "view_3d")]
    pub view_id: String,
    /// Pixel cliqué `[x, y]`, origine en haut à gauche.
    pub pixel: [f64; 2],
    /// Taille de l'image en pixels `[largeur, hauteur]` (1024 × 768 par défaut, comme
    /// `view.render`).
    #[serde(default)]
    pub viewport: Option<[u32; 2]>,
}

fn view_3d() -> String {
    plancraft_commands::view3d::DEFAULT_VIEW_3D.into()
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct PickOutput {
    /// Objet touché, le même identifiant que dans la vue plan ; absent : rien (ciel, sol).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub object_id: Option<ProjectId>,
    /// Partie touchée : `wall`, `lining`, `frame`, `glass`, `door`, `slab`, `guardrail`,
    /// `stair`, `ceiling`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
    /// Point touché `[x, y, z]` en mm.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub point: Option<[f64; 3]>,
    /// Face touchée, pour `material.pick` et `material.apply` (S24.14).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub face: Option<PickFace>,
}

/// Face d'un objet sous le pixel : une pièce pour le dessus d'un plancher qu'elle couvre, le mur
/// porteur pour un doublage.
#[derive(Debug, Serialize, JsonSchema)]
pub struct PickFace {
    pub object_id: ProjectId,
    /// Face nommée : `left`, `right`, `floor`, `ceiling`, `top`, `bottom` ; absente : l'objet
    /// entier.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub face: Option<&'static str>,
}

/// `view.3d.pick` : sélection dans la vue 3D par lancer de rayon (S06.2/REQ-10), sans GPU.
pub struct View3dPick;
impl CommandInfo for View3dPick {
    type Input = PickInput;
    type Output = PickOutput;
    const NAME: &'static str = "view.3d.pick";
    const SUMMARY_KEY: &'static str = "view-3d-pick-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "view_not_found"];
}
impl Query<Workspace> for View3dPick {
    fn run(&self, input: PickInput, ws: &Workspace) -> Result<PickOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let v = plancraft_commands::view3d::view3d(ws, &input.doc, &input.view_id)?;
        let viewport = input.viewport.unwrap_or(DEFAULT_SIZE);
        let scene = crate::model3d::scene_3d(p, v);
        let camera = v.camera(p);
        let hit = crate::view3d::pick(&scene, v, &camera, viewport, input.pixel);
        let (o, d) = camera.ray(viewport, input.pixel);
        let o = crate::view3d::below_cut(v, o, d).unwrap_or(o);
        Ok(match hit {
            Some((id, part, point)) => PickOutput {
                object_id: Some(id),
                part: Some(part.to_owned()),
                point: Some(point),
                face: crate::material::face_at(p, &scene, o, d).map(|f| PickFace {
                    object_id: f.object_id,
                    face: f.face,
                }),
            },
            None => PickOutput {
                object_id: None,
                part: None,
                point: None,
                face: None,
            },
        })
    }
}

/// Registre complet : commandes du projet et `view.render`. Le navigateur a le même registre
/// que le bureau (S14.22/REQ-08), sauf [`DESKTOP_ONLY`] : ses images passent par le rendu
/// logiciel.
pub fn registry() -> Registry<Workspace> {
    let mut reg = plancraft_commands::registry();
    reg.register_query(ViewRender::new(Adapter::Auto))
        .expect("view.render valide");
    reg.register_query(View3dPick).expect("view.3d.pick valide");
    reg.register_query(crate::visit::VisitReport)
        .expect("visit.report valide");
    reg.register_query(crate::dossier::DossierGenerate)
        .expect("dossier.generate valide");
    reg.register_query(crate::app::ViewApp::new(Adapter::Auto))
        .expect("view.app valide");
    reg.register_query(crate::app::ViewPlanPick)
        .expect("view.plan.pick valide");
    reg.register_query(crate::pdf::ExportPdf)
        .expect("export.pdf valide");
    reg.register_query(plancraft_commands::anonymize::ExportAnonymizePreview)
        .expect("export.anonymize_preview valide");
    reg.register_query(crate::carrez::CarrezCertificate)
        .expect("carrez.certificate valide");
    crate::keymap_pdf::register(&mut reg).expect("keymap.cheatsheet valide");
    reg.register_query(crate::export::ViewExport::new(Adapter::Auto))
        .expect("view.export valide");
    #[cfg(not(target_arch = "wasm32"))]
    {
        reg.register_query(crate::sun_study::SunStudy::new(Adapter::Auto))
            .expect("sun.study valide");
        reg.register_query(crate::hd::RenderImage::new(Adapter::Auto))
            .expect("render.image valide");
        reg.register_query(crate::hd::RenderPanorama::new(Adapter::Auto))
            .expect("render.panorama valide");
        reg.register_query(crate::realistic::RenderRealistic)
            .expect("render.realistic valide");
        reg.register_query(crate::print3d::Print3d)
            .expect("export.print3d valide");
    }
    reg.register_query(crate::dxf::ExportDxf)
        .expect("export.dxf valide");
    reg.register_query(crate::export3d::ExportGltf)
        .expect("export.gltf valide");
    reg.register_query(crate::export3d::ExportObj)
        .expect("export.obj valide");
    reg.register_query(crate::export3d::ExportUsdz)
        .expect("export.usdz valide");
    reg.register_query(crate::proposal::ProposalPreview::new(Adapter::Auto))
        .expect("proposal.preview valide");
    reg.register_query(crate::variant::VariantCompare::new(Adapter::Auto))
        .expect("variant.compare valide");
    // Commandes de test (S02.6) : seulement si la variable d'environnement les demande.
    if plancraft_commands::testing::enabled() {
        plancraft_commands::testing::register(&mut reg).expect("commandes de test valides");
    }
    reg
}

/// Requêtes du bureau absentes du navigateur (S14.22/REQ-08) : images du moteur 3D avec ombres
/// (rendus haute définition de S06.5, étude d'ensoleillement de S06.8), sans rendu logiciel, et
/// maquette imprimable (S12.17), dont le calcul de volumes est natif. `render.realistic` (S06.11)
/// occupe tous les cœurs plusieurs minutes : il figerait l'onglet.
pub const DESKTOP_ONLY: &[&str] = &[
    "export.print3d",
    "render.image",
    "render.panorama",
    "render.realistic",
    "sun.study",
];

/// Taille des aperçus de validation (S02.7/REQ-02), en pixels.
pub const PREVIEW_SIZE: [u32; 2] = [640, 480];

/// Rendu des aperçus de validation (S02.7/REQ-02) : vue plan du document telle que la commande
/// la propose, au niveau donné. Le rendu est créé au premier aperçu ; sans carte graphique,
/// l'aperçu manque et la demande part sans image.
pub fn previewer() -> plancraft_commands::confirm::Previewer {
    let render = Arc::new(ViewRender::new(Adapter::Auto));
    Arc::new(move |ws: &Workspace, doc: &str, level_id| {
        let input = RenderInput {
            doc: doc.to_owned(),
            view: plan(),
            level_id,
            bbox: None,
            object_ids: None,
            width: Some(PREVIEW_SIZE[0]),
            height: Some(PREVIEW_SIZE[1]),
            labels: false,
            screen_filters: false,
        };
        render.run(input, ws).ok().map(|o| o.png_base64)
    })
}
