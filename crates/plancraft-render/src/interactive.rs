//! Vue plan interactive de l'application de bureau (S14.1) : image de la vue telle qu'elle est
//! réglée (centre, zoom, niveau), sélection par clic et surimpressions (objets sélectionnés,
//! aperçu de l'outil en cours) tracées sur l'image sans refaire le pavage.

use std::collections::{BTreeMap, BTreeSet};

use plancraft_commands::proposal::{diff, proposed_workspace, ChangedObject, Proposal};
use plancraft_commands::{CommandError, Workspace};
use plancraft_model::ProjectId;

use crate::command::{plan_drawing_as_set, RenderInput};
use crate::dimension::{DIMENSION_END, DIMENSION_START};
use crate::index::SpatialIndex;
use crate::scene::{Item, Point, Scene};
use crate::{Image, PlanRenderer};
use plancraft_commands::view::PlanView;

/// Couleur des objets sélectionnés, RGBA : jeton `selection` (S14.7). Le plan garde son fond
/// clair dans les deux thèmes, d'où la valeur claire.
pub fn selection_rgba() -> [u8; 4] {
    plancraft_commands::theme::rgba("selection", plancraft_commands::theme::Resolved::Light)
        .expect("jeton selection")
}

/// Couleur de l'aperçu d'outil, RGBA : jeton `accent` (S14.7).
pub fn preview_rgba() -> [u8; 4] {
    plancraft_commands::theme::rgba("accent", plancraft_commands::theme::Resolved::Light)
        .expect("jeton accent")
}

/// Couleur de l'aperçu d'une proposition, RGBA : magenta du jeton `selection`, distinct par son
/// tireté (S14.13).
pub fn proposal_rgba() -> [u8; 4] {
    selection_rgba()
}

/// Couleur des objets en conflit avec une proposition, RGBA : jeton `warn` (S14.13/REQ-09).
pub fn conflict_rgba() -> [u8; 4] {
    plancraft_commands::theme::rgba("warn", plancraft_commands::theme::Resolved::Light)
        .expect("jeton warn")
}

/// Tireté de l'aperçu d'une proposition, en pixels : trait, vide.
pub const PROPOSAL_DASH: [f64; 2] = [10.0, 6.0];

/// Hauteur des longueurs écrites sur l'aperçu d'une proposition, en pixels.
const PROPOSAL_TEXT_PX: f64 = 11.0;

/// Écart entre l'objet et sa longueur, en pixels.
pub const LABEL_GAP_PX: f64 = 14.0;

/// Catégorie des pièces, recalculées après chaque commande.
const ROOM: &str = "room";

/// Image d'une vue plan et ce qu'il faut pour y retrouver les objets.
pub struct PlanFrame {
    pub image: Image,
    /// Vue rendue (centre, zoom, taille).
    pub view: PlanView,
    /// Niveau montré.
    pub level: Option<ProjectId>,
    scene: Scene,
}

impl PlanFrame {
    /// Point du projet (mm) sous un pixel de l'image.
    pub fn to_world(&self, px: [f64; 2]) -> Point {
        self.view.to_world(px)
    }

    /// Pixel de l'image d'un point du projet (mm).
    pub fn to_screen(&self, p: Point) -> [f64; 2] {
        self.view.to_screen(p)
    }

    /// Contours dessinés des objets `ids`, en mm.
    pub fn outlines(&self, ids: &[ProjectId]) -> Vec<Vec<Point>> {
        scene_outlines(&self.scene, self.level, ids)
    }

    /// Objets choisis par un rectangle de sélection, au niveau montré (S24.17).
    pub fn pick_box(&self, area: &crate::selection_box::SelectionBox) -> Vec<ProjectId> {
        area.pick(&self.scene, self.level)
    }

    /// Trace les objets sélectionnés par-dessus l'image.
    pub fn draw_selection(&mut self, ids: &[ProjectId]) {
        for line in self.outlines(ids) {
            let px: Vec<[f64; 2]> = line.iter().map(|p| self.view.to_screen(*p)).collect();
            draw_polyline(&mut self.image, &px, 3.0, selection_rgba());
        }
    }

    /// Trace des traits (mm) par-dessus l'image, d'une couleur et d'une épaisseur en pixels.
    pub fn draw_strokes(&mut self, strokes: &[Vec<Point>], width: f64, rgba: [u8; 4]) {
        for line in strokes {
            let px: Vec<[f64; 2]> = line.iter().map(|p| self.view.to_screen(*p)).collect();
            draw_polyline(&mut self.image, &px, width, rgba);
        }
    }

    /// Trace l'aperçu d'un outil (points en mm) par-dessus l'image.
    pub fn draw_preview(&mut self, points: &[Point]) {
        self.draw_preview_with(points, preview_rgba());
    }

    /// Comme [`PlanFrame::draw_preview`], dans la couleur `rgba` (avertissement, S24.5).
    pub fn draw_preview_with(&mut self, points: &[Point], rgba: [u8; 4]) {
        let px: Vec<[f64; 2]> = points.iter().map(|p| self.view.to_screen(*p)).collect();
        draw_polyline(&mut self.image, &px, 2.0, rgba);
        for p in &px {
            draw_disc(&mut self.image, *p, 3.0, rgba);
        }
    }

    /// Pastille de rayon `r` pixels au point `p` (mm) : raccordement d'un sanitaire (S24.9).
    pub fn draw_dot(&mut self, p: Point, r: f64, rgba: [u8; 4]) {
        let c = self.view.to_screen(p);
        draw_disc(&mut self.image, c, r, rgba);
    }

    /// Trace une ligne (points en mm) en tireté par-dessus l'image (S14.13/REQ-01).
    pub fn draw_dashed(&mut self, points: &[Point], rgba: [u8; 4]) {
        let px: Vec<[f64; 2]> = points.iter().map(|p| self.view.to_screen(*p)).collect();
        for dash in dashes(&px, PROPOSAL_DASH) {
            draw_polyline(&mut self.image, &dash, 2.0, rgba);
        }
    }

    /// Écrit `text` centré au-dessus du point `at` (mm), avec un liseré clair (S14.13).
    pub fn draw_label(&mut self, text: &str, at: Point, rgba: [u8; 4]) {
        let c = self.view.to_screen(at);
        // Traits en pixels, axe y vers le haut autour de l'origine.
        let strokes: Vec<Vec<[f64; 2]>> = crate::text::strokes(
            text,
            [0.0, 0.0],
            PROPOSAL_TEXT_PX,
            crate::text::Align::Center,
        )
        .into_iter()
        .map(|l| {
            l.into_iter()
                .map(|p| [c[0] + p[0], c[1] - LABEL_GAP_PX - p[1]])
                .collect()
        })
        .collect();
        for (width, color) in [(5.0, [255; 4]), (1.6, rgba)] {
            for s in &strokes {
                draw_polyline(&mut self.image, s, width, color);
            }
        }
    }
}

/// Contours dessinés des objets `ids` du niveau `level`, en mm.
fn scene_outlines(scene: &Scene, level: Option<ProjectId>, ids: &[ProjectId]) -> Vec<Vec<Point>> {
    let shown = |it: &&Item| ids.contains(&it.object_id) && Some(it.level_id) == level;
    // Une cote automatique porte l'identifiant du premier objet qu'elle mesure : elle ne se
    // surligne pas avec lui (#648). Cotes posées, repères d'altitude et notes ont le leur et se
    // surlignent. Bornes de cote et textes posés n'ont pas de trait.
    let label = |it: &Item| {
        it.category.starts_with("dimension") || it.category == "text" || it.text.is_some()
    };
    let own: BTreeSet<ProjectId> = scene
        .items
        .iter()
        .filter(shown)
        .filter(|it| !label(it))
        .map(|it| it.object_id)
        .collect();
    // Surligné, le texte d'une cote serait illisible : ses traits suffisent à la montrer.
    let lines: BTreeSet<ProjectId> = scene
        .items
        .iter()
        .filter(shown)
        .filter(|it| it.category == "dimension")
        .map(|it| it.object_id)
        .collect();
    scene
        .items
        .iter()
        .filter(shown)
        .filter(|it| !(label(it) && own.contains(&it.object_id)))
        .filter(|it| !(it.category == "text" && lines.contains(&it.object_id)))
        .filter(|it| {
            it.text.is_none() && ![DIMENSION_START, DIMENSION_END].contains(&it.category.as_str())
        })
        .map(|it| {
            let mut pts = it.shape.points().to_vec();
            if matches!(it.shape, crate::scene::Shape::Polygon(_)) {
                if let Some(first) = pts.first().copied() {
                    pts.push(first);
                }
            }
            pts
        })
        .collect()
}

/// Entrée de rendu de la vue plan interactive.
fn plan_input(doc: &str, view_id: &str, viewport: [u32; 2]) -> RenderInput {
    RenderInput {
        doc: doc.to_owned(),
        view: view_id.to_owned(),
        level_id: None,
        bbox: None,
        object_ids: None,
        width: Some(viewport[0]),
        height: Some(viewport[1]),
        labels: false,
        screen_filters: true,
    }
}

/// Image de la vue plan `view_id` du document, à la taille `viewport` (pixels physiques), sans
/// recadrage : la vue garde son centre et son zoom.
#[cfg(not(target_arch = "wasm32"))]
pub fn plan_frame(
    renderer: &mut PlanRenderer,
    ws: &Workspace,
    doc: &str,
    view_id: &str,
    viewport: [u32; 2],
) -> Result<PlanFrame, CommandError> {
    let input = plan_input(doc, view_id, viewport);
    let viewport = [viewport[0].max(1), viewport[1].max(1)];
    let d = plan_drawing_as_set(ws, &input, viewport)?;
    let image = renderer.render_still(&d.scene, &d.view, d.level, d.ghost, &d.underlays);
    Ok(PlanFrame {
        image,
        view: d.view,
        level: d.level,
        scene: d.scene,
    })
}

/// Image de la vue 3D `view_id` du document, la même que `view.render`, sans passer par un PNG :
/// l'écran la redessine à chaque pas du curseur du soleil (#674).
#[cfg(not(target_arch = "wasm32"))]
pub fn view3d_image(
    renderer: &mut PlanRenderer,
    ws: &Workspace,
    doc: &str,
    view_id: &str,
    viewport: [u32; 2],
) -> Result<Image, CommandError> {
    let d = ws.doc(doc)?;
    let view = plancraft_commands::view3d::view3d(ws, doc, view_id)?;
    Ok(renderer.render_3d_assets(&d.project, view, &d.assets, viewport))
}

/// Dessine la vue plan `view_id` du document dans le canevas du navigateur (S14.2/REQ-05) ;
/// rend la vue et la scène pour retrouver les objets (l'image reste vide : rien n'est relu).
#[cfg(target_arch = "wasm32")]
pub fn present_plan(
    renderer: &mut PlanRenderer,
    canvas: &mut crate::gpu::Canvas,
    ws: &Workspace,
    doc: &str,
    view_id: &str,
    viewport: [u32; 2],
) -> Result<PlanFrame, CommandError> {
    let input = plan_input(doc, view_id, viewport);
    let viewport = [viewport[0].max(1), viewport[1].max(1)];
    let d = plan_drawing_as_set(ws, &input, viewport)?;
    renderer
        .present(canvas, &d.scene, &d.view, d.level, d.ghost, &d.underlays)
        .map_err(|e| CommandError::new("render_unavailable").param("detail", e.to_string()))?;
    Ok(PlanFrame {
        image: Image {
            width: 0,
            height: 0,
            rgba: Vec::new(),
        },
        view: d.view,
        level: d.level,
        scene: d.scene,
    })
}

/// Aperçu d'une proposition sur la vue plan (S14.13/REQ-01), en mm : tracé en tireté par-dessus
/// les objets réels, qui ne changent pas.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProposalOutline {
    /// Contours des objets ajoutés ou modifiés, tels qu'ils seraient.
    pub lines: Vec<Vec<Point>>,
    /// Longueur (mm) des murs et cloisons ajoutés ou allongés, au milieu de l'objet.
    pub lengths: Vec<(Point, f64)>,
    /// Objets que la proposition supprime : leur contour vient du plan actuel.
    pub removed: Vec<ProjectId>,
    /// Contours proposés des objets en conflit : seuls à montrer celui que le projet a perdu.
    pub conflicts: BTreeMap<ProjectId, Vec<Vec<Point>>>,
}

/// Aperçu de `proposal` au niveau `level` de la vue `view_id`, avec les objets `conflicts`. Les
/// pièces recalculées ne sont tracées que si rien d'autre ne change.
pub fn proposal_outline(
    ws: &Workspace,
    doc: &str,
    view_id: &str,
    viewport: [u32; 2],
    level: Option<ProjectId>,
    proposal: &Proposal,
    conflicts: &BTreeSet<ProjectId>,
) -> Result<ProposalOutline, CommandError> {
    let d = diff(&proposal.base, &proposal.project);
    let on_level = |o: &&ChangedObject| Some(o.level_id) == level;
    let changed: Vec<&ChangedObject> = d.added.iter().chain(&d.modified).filter(on_level).collect();
    let removed: Vec<&ChangedObject> = d.removed.iter().filter(on_level).collect();
    let only_rooms = changed.iter().chain(&removed).all(|o| o.category == ROOM);
    let ids = |v: Vec<&ChangedObject>| -> Vec<ProjectId> {
        v.into_iter()
            .filter(|o| only_rooms || o.category != ROOM)
            .map(|o| o.id)
            .collect()
    };
    let (changed, removed) = (ids(changed), ids(removed));
    let proposed = proposed_workspace(ws, doc, proposal)?;
    // Un objet proposé se voit même si son métier est masqué (S24.21).
    let input = RenderInput {
        screen_filters: false,
        ..plan_input(doc, view_id, viewport)
    };
    let viewport = [viewport[0].max(1), viewport[1].max(1)];
    let drawing = plan_drawing_as_set(&proposed, &input, viewport)?;
    let lines = scene_outlines(&drawing.scene, drawing.level, &changed);
    let conflicts = conflicts
        .iter()
        .map(|id| (*id, scene_outlines(&drawing.scene, drawing.level, &[*id])))
        .collect();
    let wall = |p: &plancraft_model::Project, id: ProjectId| {
        p.levels
            .iter()
            .flat_map(|l| &l.walls)
            .find(|w| w.id == id)
            .map(|w| (w.start, w.end))
    };
    let length = |(a, b): (Point, Point)| (b[0] - a[0]).hypot(b[1] - a[1]);
    let lengths = changed
        .iter()
        .filter_map(|id| {
            let (a, b) = wall(&proposal.project, *id)?;
            let mm = length((a, b));
            let same = wall(&proposal.base, *id).is_some_and(|w| (length(w) - mm).abs() < 0.5);
            (!same).then_some(([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0], mm))
        })
        .collect();
    Ok(ProposalOutline {
        lines,
        lengths,
        removed,
        conflicts,
    })
}

/// Vue plan sans image, quand la machine n'a aucun adaptateur graphique : la scène et la vue
/// suffisent à retrouver l'objet sous un clic ([`pick_scene`]).
#[cfg(not(target_arch = "wasm32"))]
pub fn plan_scene(
    ws: &Workspace,
    doc: &str,
    view_id: &str,
    viewport: [u32; 2],
) -> Result<PlanFrame, CommandError> {
    let input = plan_input(doc, view_id, viewport);
    let viewport = [viewport[0].max(1), viewport[1].max(1)];
    let d = plan_drawing_as_set(ws, &input, viewport)?;
    Ok(PlanFrame {
        image: Image {
            width: 0,
            height: 0,
            rgba: Vec::new(),
        },
        view: d.view,
        level: d.level,
        scene: d.scene,
    })
}

/// Comme [`pick`], sans moteur de rendu : l'index des objets est refait à chaque appel.
pub fn pick_scene(frame: &PlanFrame, px: [f64; 2]) -> Option<ProjectId> {
    pick_at(None, frame, px, PICK_PX)
}

/// Écart admis autour du pointeur, en pixels.
pub(crate) const PICK_PX: f64 = 4.0;
/// Anneaux essayés autour d'un doigt, du plus proche au plus lointain.
const REACH_STEPS: u32 = 4;

fn pick_at(
    renderer: Option<&mut PlanRenderer>,
    frame: &PlanFrame,
    px: [f64; 2],
    reach_px: f64,
) -> Option<ProjectId> {
    let found = match renderer {
        Some(r) => r.pick_within(&frame.scene, &frame.view, frame.level, px, reach_px),
        None => pick_indexed(frame, px, reach_px),
    };
    found
        .map(|i| frame.scene.items[i].object_id)
        .filter(|id| !id.is_nil())
}

fn pick_indexed(frame: &PlanFrame, px: [f64; 2], reach_px: f64) -> Option<usize> {
    let ids = frame.scene.on_level(frame.level?).map(|(i, _)| i);
    SpatialIndex::new(&frame.scene, ids).pick(
        &frame.scene,
        frame.view.to_world(px),
        reach_px / frame.view.px_per_mm(),
    )
}

/// Objet sous le pixel `px` de l'image, à 4 pixels près.
pub fn pick(renderer: &mut PlanRenderer, frame: &PlanFrame, px: [f64; 2]) -> Option<ProjectId> {
    pick_at(Some(renderer), frame, px, PICK_PX)
}

/// Comme [`pick`], pour un doigt : sans objet juste sous `px`, le plus proche à moins de
/// `reach_px` pixels ; le fond d'une pièce ou d'un plancher ne compte que s'il n'y a rien d'autre.
pub fn pick_near(
    mut renderer: Option<&mut PlanRenderer>,
    frame: &PlanFrame,
    px: [f64; 2],
    reach_px: f64,
) -> Option<ProjectId> {
    let item = |id: &ProjectId| frame.scene.items.iter().find(|i| i.object_id == *id);
    let mut ground = None;
    let steps = [PICK_PX]
        .into_iter()
        .chain((1..=REACH_STEPS).map(|i| reach_px * f64::from(i) / f64::from(REACH_STEPS)))
        .filter(|r| (PICK_PX..=reach_px.max(PICK_PX)).contains(r));
    for reach in steps {
        let found = pick_at(renderer.as_deref_mut(), frame, px, reach);
        match found {
            Some(id) if item(&id).is_some_and(crate::index::ground) => {
                ground = ground.or(Some(id));
            }
            Some(id) => return Some(id),
            None => {}
        }
    }
    ground
}

/// Traits d'une ligne brisée en tireté `[trait, vide]` ; le motif continue d'un segment à
/// l'autre.
pub fn dashes(points: &[[f64; 2]], [on, off]: [f64; 2]) -> Vec<Vec<[f64; 2]>> {
    let mut out: Vec<Vec<[f64; 2]>> = Vec::new();
    let (mut drawing, mut left) = (true, on);
    let mut current: Vec<[f64; 2]> = points.first().copied().into_iter().collect();
    // Vue très zoomée : nombre de traits borné.
    let mut budget = 20_000;
    for w in points.windows(2) {
        let (a, b) = (w[0], w[1]);
        let len = (b[0] - a[0]).hypot(b[1] - a[1]);
        let mut done = 0.0;
        while len - done > left && budget > 0 {
            budget -= 1;
            done += left;
            let t = done / len;
            let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            if drawing {
                current.push(p);
                out.push(std::mem::take(&mut current));
            } else {
                current = vec![p];
            }
            drawing = !drawing;
            left = if drawing { on } else { off };
        }
        left -= len - done;
        if drawing {
            current.push(b);
        }
    }
    if drawing && current.len() >= 2 {
        out.push(current);
    }
    out
}

/// Ligne brisée d'épaisseur `width` pixels.
pub fn draw_polyline(img: &mut Image, points: &[[f64; 2]], width: f64, rgba: [u8; 4]) {
    for w in points.windows(2) {
        let (a, b) = (w[0], w[1]);
        let len = (b[0] - a[0]).hypot(b[1] - a[1]);
        // Pas d'un demi-pixel ; segment borné pour une vue très zoomée.
        let steps = ((len * 2.0).ceil() as usize).clamp(1, 20_000);
        for i in 0..=steps {
            let t = i as f64 / steps as f64;
            let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            draw_disc(img, p, width / 2.0, rgba);
        }
    }
}

/// Disque plein de rayon `r` pixels.
pub fn draw_disc(img: &mut Image, c: [f64; 2], r: f64, rgba: [u8; 4]) {
    let (w, h) = (img.width as i64, img.height as i64);
    let (x0, x1) = ((c[0] - r).floor() as i64, (c[0] + r).ceil() as i64);
    let (y0, y1) = ((c[1] - r).floor() as i64, (c[1] + r).ceil() as i64);
    if x1 < 0 || y1 < 0 || x0 >= w || y0 >= h {
        return;
    }
    for y in y0.max(0)..=y1.min(h - 1) {
        for x in x0.max(0)..=x1.min(w - 1) {
            let (dx, dy) = (x as f64 + 0.5 - c[0], y as f64 + 0.5 - c[1]);
            if dx * dx + dy * dy <= r * r {
                let i = ((y * w + x) * 4) as usize;
                img.rgba[i..i + 4].copy_from_slice(&rgba);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #674 : seules les étiquettes montrées sont placées, celles du niveau fantôme comprises.
    #[test]
    fn etiquettes_du_niveau_et_de_son_fantome() {
        let reg = crate::command::registry();
        let env = std::sync::Arc::new(plancraft_commands::SystemEnv::default());
        let mut ws = plancraft_commands::Workspace::new(env);
        let mut run = |name: &str, input: serde_json::Value| {
            reg.execute(name, input, &mut ws)
                .unwrap_or_else(|e| panic!("{name} : {e:?}"))
                .output
        };
        let doc = run("sample.open", serde_json::json!({"sample": "townhouse"}))["doc"].clone();
        run(
            "view.set_ghost_level",
            serde_json::json!({"doc": doc, "view_id": "plan", "ghost_level_id": "below"}),
        );
        let doc = doc.as_str().unwrap().to_owned();
        let p = ws.docs[&doc].project.clone();
        let named = |name: &str| p.levels.iter().find(|l| l.name == name).unwrap();
        let (etage, rdc) = (named("Étage"), named("Rez-de-chaussée"));
        let input = serde_json::json!({"doc": doc, "view_id": "plan", "level_id": etage.id});
        reg.execute("view.show_level", input, &mut ws).unwrap();
        let f =
            plan_drawing_as_set(&ws, &plan_input(&doc, "plan", [900, 700]), [900, 700]).unwrap();
        assert_eq!(f.level, Some(etage.id));
        // Les cotes d'une pièce portent aussi son identifiant : sa surface est dans l'étiquette.
        let labelled = |level: ProjectId, room: &plancraft_model::Room| {
            f.scene.items.iter().any(|i| {
                let area = i.text.as_deref().is_some_and(|t| t.ends_with(" m²"));
                area && i.level_id == level && i.object_id == room.id
            })
        };
        for l in [etage, rdc] {
            assert!(!l.rooms.is_empty());
            for room in &l.rooms {
                assert!(labelled(l.id, room), "{} : {}", l.name, room.name);
            }
        }
        for l in p
            .levels
            .iter()
            .filter(|l| ![etage.id, rdc.id].contains(&l.id))
        {
            assert!(
                l.rooms.iter().all(|room| !labelled(l.id, room)),
                "{}",
                l.name
            );
        }
    }

    #[test]
    fn tirete_continu_d_un_segment_a_l_autre() {
        let d = dashes(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]], [6.0, 2.0]);
        assert_eq!(
            d,
            vec![
                vec![[0.0, 0.0], [6.0, 0.0]],
                vec![[8.0, 0.0], [10.0, 0.0], [10.0, 4.0]],
                vec![[10.0, 6.0], [10.0, 10.0]],
            ]
        );
    }
}
