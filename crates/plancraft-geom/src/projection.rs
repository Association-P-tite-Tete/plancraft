//! Projection de tracés 3D (conduites, chemins de câbles) dans le repère d'une vue verticale
//! (S08.7) : le même que celui du dessin d'une élévation ou d'une coupe.

use plancraft_model::{Elevation, ElevationKind, Project, Section};

use crate::elevation::{azimuth_normal, dot, interior_view, ElevationError, Frame};
use crate::section::{clean_line, cut_segments, look_direction};
use crate::Point;

/// Point du projet : `x`, `y` en plan, altitude absolue `z`, en mm.
pub type P3 = [f64; 3];

/// Repère d'une vue verticale et part de l'espace qu'elle montre.
#[derive(Debug, Clone, Copy)]
pub struct Projection {
    frame: Frame,
    /// Abscisse de l'origine du dessin.
    u0: f64,
    /// Bornes du dessin en abscisse, altitude et profondeur.
    bounds: [[f64; 2]; 3],
}

const ALL: [f64; 2] = [f64::NEG_INFINITY, f64::INFINITY];

impl Projection {
    /// Abscisse, altitude et profondeur d'un point dans le dessin.
    pub fn point(&self, q: P3) -> P3 {
        let [u, z, d] = self.frame.p3([q[0], q[1]], q[2]);
        [u - self.u0, z, d]
    }

    /// Le point est dans la part montrée.
    pub fn shows(&self, q: P3) -> bool {
        let q = self.point(q);
        (0..3).all(|k| q[k] >= self.bounds[k][0] - 1e-6 && q[k] <= self.bounds[k][1] + 1e-6)
    }

    /// Morceaux d'une ligne brisée montrés par la vue, en `[abscisse, altitude]`.
    pub fn polyline(&self, line: &[P3]) -> Vec<Vec<Point>> {
        let mut out: Vec<Vec<Point>> = Vec::new();
        let mut last: Option<P3> = None;
        for w in line.windows(2) {
            let (a, b) = (self.point(w[0]), self.point(w[1]));
            let Some((t0, t1)) = self.inside(a, b) else {
                last = None;
                continue;
            };
            let at = |t: f64| [0, 1, 2].map(|k| a[k] + t * (b[k] - a[k]));
            let (from, to) = (at(t0), at(t1));
            let flat = |q: P3| [q[0], q[1]];
            if t0 > 0.0 || last != Some(from) {
                out.push(vec![flat(from)]);
            }
            let run = out.last_mut().expect("morceau commencé");
            if run.last() != Some(&flat(to)) {
                run.push(flat(to));
            }
            last = (t1 >= 1.0).then_some(b);
        }
        // Un tracé vu de bout n'a pas de longueur dans le dessin.
        out.retain(|r| r.len() >= 2);
        out
    }

    /// Part `[t0, t1]` d'un segment du dessin dans les bornes.
    fn inside(&self, a: P3, b: P3) -> Option<(f64, f64)> {
        let (mut t0, mut t1) = (0.0f64, 1.0f64);
        for k in 0..3 {
            let [lo, hi] = self.bounds[k];
            let d = b[k] - a[k];
            if d.abs() < 1e-9 {
                if a[k] < lo - 1e-6 || a[k] > hi + 1e-6 {
                    return None;
                }
                continue;
            }
            let (p, q) = ((lo - a[k]) / d, (hi - a[k]) / d);
            t0 = t0.max(p.min(q));
            t1 = t1.min(p.max(q));
        }
        (t0 <= t1).then_some((t0, t1))
    }
}

/// Repère d'une élévation : tout le bâtiment pour une façade (par transparence), la pièce et le
/// mur regardé pour une élévation intérieure.
pub fn of_elevation(p: &Project, e: &Elevation) -> Result<Projection, ElevationError> {
    match e.kind {
        ElevationKind::Facade => {
            let n = azimuth_normal(e.azimuth.ok_or(ElevationError::Incomplete)?);
            Ok(Projection {
                frame: Frame::of([-n[0], -n[1]]),
                u0: 0.0,
                bounds: [ALL; 3],
            })
        }
        ElevationKind::Interior => {
            let v = interior_view(p, e)?;
            let mut frame = Frame::of(v.look);
            frame.front = v.front;
            let limit = e.depth.unwrap_or(v.face - v.front + v.thickness);
            Ok(Projection {
                frame,
                u0: v.u0,
                bounds: [
                    [v.u_range[0] - v.u0, v.u_range[1] - v.u0],
                    v.z,
                    [0.0, limit],
                ],
            })
        }
    }
}

/// Repères d'une coupe, un par plan de coupe : ce qui est au-delà du plan, entre ses bouts.
pub fn of_section(s: &Section) -> Vec<Projection> {
    let (Some(line), Some(look)) = (clean_line(&s.line), look_direction(&s.line, s.look)) else {
        return Vec::new();
    };
    let base = Frame::of(look);
    let u0 = line
        .iter()
        .map(|q| dot(*q, base.r))
        .fold(f64::INFINITY, f64::min);
    cut_segments(&line)
        .into_iter()
        .map(|[a, b]| {
            let mut frame = base;
            frame.front = dot(a, frame.d);
            let (ua, ub) = (dot(a, frame.r) - u0, dot(b, frame.r) - u0);
            Projection {
                frame,
                u0,
                bounds: [
                    [ua.min(ub), ua.max(ub)],
                    ALL,
                    [0.0, s.depth.unwrap_or(f64::INFINITY)],
                ],
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use plancraft_model::{ProjectId, WallSide};

    fn section(line: Vec<[f64; 2]>, depth: Option<f64>) -> Section {
        Section {
            id: ProjectId::nil(),
            name: "A".into(),
            level_id: ProjectId::nil(),
            line,
            look: WallSide::Left,
            depth,
            scale: 50,
        }
    }

    #[test]
    fn coupe_montre_au_dela_du_plan_et_entre_ses_bouts() {
        // Ligne vers l'est, regard à gauche : vers le nord, la droite du dessin est à l'est.
        let v = of_section(&section(vec![[1000.0, 0.0], [5000.0, 0.0]], None));
        assert_eq!(v.len(), 1);
        let line = [
            [0.0, 500.0, 100.0],
            [3000.0, 500.0, 100.0],
            [3000.0, 500.0, 900.0],
        ];
        let out = v[0].polyline(&line);
        assert_eq!(
            out,
            vec![vec![[0.0, 100.0], [2000.0, 100.0], [2000.0, 900.0]]]
        );
        // Derrière l'observateur : rien.
        assert!(v[0]
            .polyline(&[[2000.0, -10.0, 0.0], [2000.0, -10.0, 500.0]])
            .is_empty());
        // Vu de bout : rien à tracer.
        assert!(v[0]
            .polyline(&[[2000.0, 10.0, 0.0], [2000.0, 900.0, 0.0]])
            .is_empty());
    }

    #[test]
    fn coupe_limitee_en_profondeur() {
        let v = of_section(&section(vec![[0.0, 0.0], [5000.0, 0.0]], Some(1000.0)));
        assert!(v[0].shows([100.0, 900.0, 0.0]));
        assert!(!v[0].shows([100.0, 1100.0, 0.0]));
    }
}
