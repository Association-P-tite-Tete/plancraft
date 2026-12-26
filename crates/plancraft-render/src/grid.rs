//! Surimpressions d'aide au dessin de la vue interactive (S24.18) : grille, repères de
//! construction et symbole du mode d'accroche. Tracées sur l'image de la vue, elles ne sont
//! jamais dans la scène : ni les exports PDF, SVG, DXF ni les feuilles ne les voient (REQ-09).

use crate::interactive::{draw_disc, draw_polyline, preview_rgba, PlanFrame};
use crate::scene::Point;
use crate::snap::{visible_grid_step, GuideLine, SnapKind};
use crate::Image;

/// Écart minimal entre deux traits de grille, en pixels (REQ-06).
pub const GRID_MIN_PX: f64 = 6.0;

fn token(name: &str) -> [u8; 4] {
    plancraft_commands::theme::rgba(name, plancraft_commands::theme::Resolved::Light)
        .unwrap_or([128, 128, 128, 255])
}

/// Mélange `rgba` (opacité `alpha`) dans le pixel `(x, y)`.
fn blend(img: &mut Image, x: i64, y: i64, rgba: [u8; 4], alpha: f64) {
    if x < 0 || y < 0 || x >= img.width as i64 || y >= img.height as i64 {
        return;
    }
    let i = ((y * img.width as i64 + x) * 4) as usize;
    for (dst, src) in img.rgba[i..i + 3].iter_mut().zip(rgba) {
        *dst = (*dst as f64 * (1.0 - alpha) + src as f64 * alpha).round() as u8;
    }
}

/// Accroche visée par un outil de cote (S24.10/REQ-02).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnchorMark {
    /// Extrémité ou coin : carré.
    End,
    /// Milieu : triangle.
    Middle,
    /// Centre d'un objet : cercle.
    Center,
    /// Point libre : croix.
    Free,
}

impl AnchorMark {
    /// Tracé du symbole autour du pixel `c`.
    pub fn lines(self, c: [f64; 2]) -> Vec<Vec<[f64; 2]>> {
        let r = 6.0;
        let at = |dx: f64, dy: f64| [c[0] + dx, c[1] + dy];
        match self {
            AnchorMark::End => vec![vec![at(-r, -r), at(r, -r), at(r, r), at(-r, r), at(-r, -r)]],
            AnchorMark::Middle => vec![vec![at(0.0, -r), at(r, r), at(-r, r), at(0.0, -r)]],
            AnchorMark::Center => vec![(0..=24)
                .map(|i| {
                    let a = f64::from(i) * std::f64::consts::TAU / 24.0;
                    at(r * a.cos(), r * a.sin())
                })
                .collect()],
            AnchorMark::Free => vec![vec![at(-r, 0.0), at(r, 0.0)], vec![at(0.0, -r), at(0.0, r)]],
        }
    }
}

/// Couleur des marques d'accroche : celle du métier Cotation.
pub fn anchor_rgba() -> [u8; 4] {
    token("trade.dimensions")
}

impl PlanFrame {
    /// Marque de l'accroche visée au point `p` (S24.10/REQ-02).
    pub fn draw_anchor_mark(&mut self, mark: AnchorMark, p: Point) {
        let c = self.to_screen(p);
        for l in mark.lines(c) {
            draw_polyline(&mut self.image, &l, 1.5, anchor_rgba());
        }
    }

    /// Grille au pas `step_mm`, traits trop serrés masqués : le pas affiché est multiplié par
    /// 10 jusqu'à `GRID_MIN_PX` pixels d'écart (REQ-06). Rend le pas dessiné.
    pub fn draw_grid(&mut self, step_mm: f64) -> Option<f64> {
        let k = self.view.px_per_mm();
        let step = visible_grid_step(step_mm, k, GRID_MIN_PX)?;
        let rgba = token("line");
        let (w, h) = (self.image.width as f64, self.image.height as f64);
        let a = self.to_world([0.0, 0.0]);
        let b = self.to_world([w, h]);
        let (x0, x1) = (a[0].min(b[0]), a[0].max(b[0]));
        let (y0, y1) = (a[1].min(b[1]), a[1].max(b[1]));
        let mut x = (x0 / step).ceil() * step;
        while x <= x1 {
            let px = self.to_screen([x, y0])[0].round() as i64;
            for y in 0..self.image.height as i64 {
                blend(&mut self.image, px, y, rgba, 0.5);
            }
            x += step;
        }
        let mut y = (y0 / step).ceil() * step;
        while y <= y1 {
            let py = self.to_screen([x0, y])[1].round() as i64;
            for x in 0..self.image.width as i64 {
                blend(&mut self.image, x, py, rgba, 0.5);
            }
            y += step;
        }
        Some(step)
    }

    /// Repères de construction : trait mixte fin traversant la vue.
    pub fn draw_guides(&mut self, guides: &[GuideLine]) {
        let rgba = token("muted");
        let (w, h) = (self.image.width as f64, self.image.height as f64);
        let reach = (w + h) * 2.0;
        for g in guides {
            let c = self.to_screen(g.from);
            let d = self.to_screen([g.from[0] + g.direction[0], g.from[1] + g.direction[1]]);
            let (dx, dy) = (d[0] - c[0], d[1] - c[1]);
            let l = dx.hypot(dy);
            if l < 1e-9 {
                continue;
            }
            let u = [dx / l, dy / l];
            // Trait mixte : 12 px tracés, 4 de vide, 2 tracés, 4 de vide.
            let pattern = [(12.0, true), (4.0, false), (2.0, true), (4.0, false)];
            let mut s = -reach;
            let mut i = 0;
            while s < reach {
                let (len, on) = pattern[i % pattern.len()];
                if on {
                    let a = [c[0] + u[0] * s, c[1] + u[1] * s];
                    let b = [c[0] + u[0] * (s + len), c[1] + u[1] * (s + len)];
                    let inside = |p: [f64; 2]| {
                        p[0] >= -20.0 && p[1] >= -20.0 && p[0] <= w + 20.0 && p[1] <= h + 20.0
                    };
                    if inside(a) || inside(b) {
                        draw_polyline(&mut self.image, &[a, b], 1.0, rgba);
                    }
                }
                s += len;
                i += 1;
            }
        }
    }

    /// Symbole du mode d'accroche au point `p` (REQ-04) : carré (extrémité), triangle
    /// (milieu), équerre (perpendiculaire), croix (intersection), point (grille), losange
    /// (repère).
    pub fn draw_snap_marker(&mut self, kind: SnapKind, p: Point) {
        let c = self.to_screen(p);
        let r = 6.0;
        let rgba = preview_rgba();
        let line = |img: &mut Image, pts: &[[f64; 2]]| draw_polyline(img, pts, 1.5, rgba);
        let at = |dx: f64, dy: f64| [c[0] + dx, c[1] + dy];
        match kind {
            SnapKind::Endpoint => line(
                &mut self.image,
                &[at(-r, -r), at(r, -r), at(r, r), at(-r, r), at(-r, -r)],
            ),
            SnapKind::Midpoint => line(
                &mut self.image,
                &[at(0.0, -r), at(r, r), at(-r, r), at(0.0, -r)],
            ),
            SnapKind::Perpendicular => {
                line(&mut self.image, &[at(-r, -r), at(-r, r), at(r, r)]);
                line(&mut self.image, &[at(-r, 0.0), at(0.0, 0.0), at(0.0, r)]);
            }
            SnapKind::Intersection => {
                line(&mut self.image, &[at(-r, -r), at(r, r)]);
                line(&mut self.image, &[at(-r, r), at(r, -r)]);
            }
            SnapKind::Grid => draw_disc(&mut self.image, c, 3.0, rgba),
            SnapKind::Guide => line(
                &mut self.image,
                &[
                    at(0.0, -r),
                    at(r, 0.0),
                    at(0.0, r),
                    at(-r, 0.0),
                    at(0.0, -r),
                ],
            ),
            SnapKind::Angle | SnapKind::Nearest => {}
        }
    }
}
