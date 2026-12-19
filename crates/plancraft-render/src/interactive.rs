//! Vue plan interactive de l'application de bureau (S14.1) : image de la vue telle qu'elle est
//! réglée (centre, zoom, niveau), sélection par clic et surimpressions (objets sélectionnés,
//! aperçu de l'outil en cours) tracées sur l'image sans refaire le pavage.

use plancraft_commands::{CommandError, Workspace};
use plancraft_model::ProjectId;

use crate::command::{plan_drawing_as_set, RenderInput};
use crate::scene::{Point, Scene};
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
        self.scene
            .items
            .iter()
            .filter(|it| ids.contains(&it.object_id) && Some(it.level_id) == self.level)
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

    /// Trace les objets sélectionnés par-dessus l'image.
    pub fn draw_selection(&mut self, ids: &[ProjectId]) {
        for line in self.outlines(ids) {
            let px: Vec<[f64; 2]> = line.iter().map(|p| self.view.to_screen(*p)).collect();
            draw_polyline(&mut self.image, &px, 3.0, selection_rgba());
        }
    }

    /// Trace une ligne brisée (mm) par-dessus l'image, de couleur `rgba` (liaisons électriques,
    /// S24.8/REQ-07).
    pub fn draw_line(&mut self, points: &[Point], width: f64, rgba: [u8; 4]) {
        let px: Vec<[f64; 2]> = points.iter().map(|p| self.view.to_screen(*p)).collect();
        draw_polyline(&mut self.image, &px, width, rgba);
    }

    /// Trace en tireté (traits de 8 px, vides de 6 px) une ligne brisée en mm : accroche
    /// proposée d'un appareil (S24.8/REQ-03).
    pub fn draw_dashed(&mut self, points: &[Point], rgba: [u8; 4]) {
        let px: Vec<[f64; 2]> = points.iter().map(|p| self.view.to_screen(*p)).collect();
        for dash in dashes(&px, DASH_PX, GAP_PX) {
            draw_polyline(&mut self.image, &dash, 2.0, rgba);
        }
    }

    /// Trace l'aperçu d'un outil (points en mm) par-dessus l'image.
    pub fn draw_preview(&mut self, points: &[Point]) {
        self.draw_preview_rgba(points, preview_rgba());
    }

    /// Comme [`Self::draw_preview`], de couleur `rgba` (réseau de plomberie, S24.9/REQ-05).
    pub fn draw_preview_rgba(&mut self, points: &[Point], rgba: [u8; 4]) {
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
    let input = RenderInput {
        doc: doc.to_owned(),
        view: view_id.to_owned(),
        level_id: None,
        bbox: None,
        object_ids: None,
        width: Some(viewport[0]),
        height: Some(viewport[1]),
        labels: false,
    };
    let viewport = [viewport[0].max(1), viewport[1].max(1)];
    let d = plan_drawing_as_set(ws, &input, viewport)?;
    let image = renderer.render_full(&d.scene, &d.view, d.level, d.ghost, &d.underlays);
    Ok(PlanFrame {
        image,
        view: d.view,
        level: d.level,
        scene: d.scene,
    })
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
    let input = RenderInput {
        doc: doc.to_owned(),
        view: view_id.to_owned(),
        level_id: None,
        bbox: None,
        object_ids: None,
        width: Some(viewport[0]),
        height: Some(viewport[1]),
        labels: false,
    };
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

/// Objet sous le pixel `px` de l'image, à 4 pixels près.
pub fn pick(renderer: &mut PlanRenderer, frame: &PlanFrame, px: [f64; 2]) -> Option<ProjectId> {
    renderer
        .pick(&frame.scene, &frame.view, frame.level, px)
        .map(|i| frame.scene.items[i].object_id)
        .filter(|id| !id.is_nil())
}

/// Trait d'un tireté, en pixels.
pub const DASH_PX: f64 = 8.0;
/// Vide d'un tireté, en pixels.
pub const GAP_PX: f64 = 6.0;

/// Découpe une ligne brisée en traits de `dash` séparés de vides de `gap` (pixels).
pub fn dashes(points: &[[f64; 2]], dash: f64, gap: f64) -> Vec<Vec<[f64; 2]>> {
    let mut out = Vec::new();
    let mut cur: Vec<[f64; 2]> = Vec::new();
    // Position dans le motif trait + vide.
    let mut phase = 0.0;
    for w in points.windows(2) {
        let (a, b) = (w[0], w[1]);
        let len = (b[0] - a[0]).hypot(b[1] - a[1]);
        let mut t = 0.0;
        while t < len {
            let on = phase < dash;
            let left = if on { dash - phase } else { dash + gap - phase };
            let step = left.min(len - t);
            let p = |s: f64| {
                [
                    a[0] + (b[0] - a[0]) * s / len,
                    a[1] + (b[1] - a[1]) * s / len,
                ]
            };
            if on {
                if cur.is_empty() {
                    cur.push(p(t));
                }
                cur.push(p(t + step));
            }
            t += step;
            phase += step;
            if phase >= dash && on && !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            if phase >= dash + gap {
                phase = 0.0;
            }
        }
    }
    if cur.len() >= 2 {
        out.push(cur);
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
