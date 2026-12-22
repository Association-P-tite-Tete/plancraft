//! Trajet de la lumière : chaque rayon rebondit de surface en surface ; à chaque surface, le
//! soleil, le ciel par les fenêtres et les lampes sont visés directement.

use std::f32::consts::PI;

use crate::math::{Rng, V3};
use crate::scene::{fresnel, Scene, Surface, DIELECTRIC};

/// Décollement d'un rayon de la surface d'où il part, en mètres.
const EPS: f32 = 1e-4;

/// Décollement au point `p` : plus grand loin de l'origine, où les nombres sont moins précis.
fn lift(p: V3) -> f32 {
    EPS + 3e-6 * p.x.abs().max(p.y.abs())
}
/// Plafond d'une contribution indirecte : évite les points brillants isolés.
const CLAMP: f32 = 12.0;

/// Plafond du facteur géométrique vers une tache de soleil, par m² : au-delà, la lumière est
/// comptée par le rebond ordinaire (compensation de Kollig et Keller, 2004).
const NEAR: f32 = 0.8;

/// Ce que voit un rayon de caméra : couleur et guides du débruitage.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Sample {
    pub color: V3,
    pub albedo: V3,
    pub normal: V3,
    pub depth: f32,
    /// Vrai si le rayon a traversé un vitrage avant la première surface.
    pub pane: bool,
    /// 1 si le rayon touche la scène, 0 s'il part dans le ciel.
    pub alpha: f32,
}

/// Matière évaluée en un point.
struct Bsdf {
    n: V3,
    /// Direction d'où vient le rayon (vers l'œil).
    o: V3,
    diffuse: V3,
    f0: V3,
    /// Rugosité au carré.
    a: f32,
    /// Probabilité de tirer un reflet.
    ps: f32,
}

impl Bsdf {
    fn new(scene: &Scene, s: &Surface, d: V3) -> (Self, V3) {
        let m = &scene.materials[s.material];
        let base = scene.base(s);
        let o = -d;
        let f0 = V3::splat(DIELECTRIC).lerp(base, m.metallic);
        let diffuse = base * (1.0 - m.metallic);
        let cos = s.n.dot(o).max(0.0);
        let spec = fresnel(f0.lum(), cos);
        let diff = diffuse.lum() * (1.0 - spec);
        let ps = (spec / (spec + diff).max(1e-4)).clamp(0.08, 1.0);
        let guide = diffuse + f0 * m.metallic;
        (
            Bsdf {
                n: s.n,
                o,
                diffuse,
                f0,
                a: (m.roughness * m.roughness).clamp(0.002, 1.0),
                ps: if diffuse.lum() < 1e-4 { 1.0 } else { ps },
            },
            guide,
        )
    }

    /// Lumière renvoyée vers l'œil pour une lumière venue de `l` (cosinus compris) et densité de
    /// tirage de `l`.
    fn eval(&self, l: V3) -> (V3, f32) {
        let (nl, no) = (self.n.dot(l), self.n.dot(self.o).max(1e-4));
        if nl <= 0.0 {
            return (V3::ZERO, 0.0);
        }
        let h = (l + self.o).unit();
        let (nh, oh) = (self.n.dot(h).max(0.0), self.o.dot(h).max(0.0));
        let a2 = self.a * self.a;
        let q = nh * nh * (a2 - 1.0) + 1.0;
        let d = a2 / (PI * q * q);
        let g1 = |c: f32| 2.0 * c / (c + (a2 + (1.0 - a2) * c * c).sqrt());
        let (go, gl) = (g1(no), g1(nl));
        let k = (1.0 - oh).max(0.0).powi(5);
        let f = self.f0 * (1.0 - k) + V3::splat(k);
        let spec = f * (d * go * gl / (4.0 * no));
        let diff = self.diffuse * ((1.0 - f.lum()) * nl / PI);
        // Tirage selon les facettes visibles de l'œil.
        let ps = d * go / (4.0 * no);
        (spec + diff, self.ps * ps + (1.0 - self.ps) * nl / PI)
    }

    /// Reflet net : miroir ou métal poli.
    fn sharp(&self) -> bool {
        self.a < 0.01 && self.ps > 0.99
    }

    fn sample(&self, rng: &mut Rng) -> V3 {
        let (u1, u2) = (rng.next(), rng.next());
        let (x, y) = self.n.frame();
        if rng.next() >= self.ps {
            let r = u1.sqrt();
            let t = 2.0 * PI * u2;
            return (x * (r * t.cos()) + y * (r * t.sin()) + self.n * (1.0 - u1).max(0.0).sqrt())
                .unit();
        }
        // Facette visible (Heitz, 2018).
        let o = self.o;
        let v = crate::math::v3(
            self.a * o.dot(x),
            self.a * o.dot(y),
            o.dot(self.n).max(1e-4),
        )
        .unit();
        let len = v.x * v.x + v.y * v.y;
        let t1 = if len > 1e-9 {
            crate::math::v3(-v.y, v.x, 0.0) / len.sqrt()
        } else {
            crate::math::v3(1.0, 0.0, 0.0)
        };
        let t2 = v.cross(t1);
        let r = u1.sqrt();
        let phi = 2.0 * PI * u2;
        let p1 = r * phi.cos();
        let s = 0.5 * (1.0 + v.z);
        let p2 = (1.0 - s) * (1.0 - p1 * p1).max(0.0).sqrt() + s * r * phi.sin();
        let m = t1 * p1 + t2 * p2 + v * (1.0 - p1 * p1 - p2 * p2).max(0.0).sqrt();
        let m = crate::math::v3(self.a * m.x, self.a * m.y, m.z.max(1e-5)).unit();
        let h = x * m.x + y * m.y + self.n * m.z;
        (h * (2.0 * o.dot(h)) - o).unit()
    }
}

impl Scene {
    /// Poids de chaque fenêtre vue du point `p`, et leur somme.
    fn portal_weights(&self, p: V3, out: &mut Vec<f32>) -> f32 {
        out.clear();
        let mut sum = 0.0;
        for w in &self.portals {
            let d = w.at - p;
            let r2 = d.dot(d);
            // Seul le dedans reçoit la lumière d'une fenêtre.
            let k = if d.dot(w.n) > 0.0 {
                w.area / (r2 + w.area)
            } else {
                0.0
            };
            sum += k;
            out.push(k);
        }
        sum
    }

    /// Direction tirée vers une fenêtre.
    fn portal_sample(&self, p: V3, rng: &mut Rng, weights: &[f32], sum: f32) -> V3 {
        let mut x = rng.next() * sum;
        let mut at = 0;
        for (i, w) in weights.iter().enumerate() {
            if *w > 0.0 {
                at = i;
                if x < *w {
                    break;
                }
                x -= w;
            }
        }
        let w = &self.portals[at];
        let q = w.at + w.u * (2.0 * rng.next() - 1.0) + w.v * (2.0 * rng.next() - 1.0);
        (q - p).unit()
    }

    /// Densité de tirage de la direction `d` par les fenêtres, depuis `p`.
    fn portal_pdf(&self, p: V3, d: V3, weights: &[f32], sum: f32) -> f32 {
        if sum <= 0.0 {
            return 0.0;
        }
        let mut pdf = 0.0;
        for (w, k) in self.portals.iter().zip(weights) {
            let c = d.dot(w.n);
            if *k <= 0.0 || c <= 1e-4 {
                continue;
            }
            let t = (w.at - p).dot(w.n) / c;
            let q = p + d * t - w.at;
            if q.dot(w.u).abs() <= w.u.dot(w.u) && q.dot(w.v).abs() <= w.v.dot(w.v) {
                pdf += k / sum * t * t / (c * w.area);
            }
        }
        pdf
    }

    /// Couleur vue le long du rayon.
    pub(crate) fn radiance(
        &self,
        mut o: V3,
        mut d: V3,
        rng: &mut Rng,
        bounces: u32,
        sky_seen: bool,
        weights: &mut Vec<f32>,
    ) -> Sample {
        let mut out = Sample::default();
        let mut gain = V3::ONE;
        // Reflet net ou rayon de caméra : il voit les lampes et le ciel avec ses nuages.
        let mut mirror = true;
        let mut first = true;
        let mut depth = 0;
        let mut panes = 0;
        // Part de la lumière d'une tache de soleil déjà comptée au point précédent : cosinus au
        // départ du rebond, nul s'il n'a visé aucune tache.
        let mut aimed = 0.0;
        let mut from = o;
        loop {
            let add = |c: V3, out: &mut Sample| {
                let c = c * gain;
                let m = c.max_part();
                if m.is_finite() {
                    out.color += if depth > 0 && m > CLAMP {
                        c * (CLAMP / m)
                    } else {
                        c
                    };
                }
            };
            let Some(mut s) = self.closest(o, d) else {
                if mirror {
                    if depth > 0 || sky_seen {
                        add(self.sky.seen(d), &mut out);
                    }
                } else {
                    add(self.sky.radiance(d), &mut out);
                }
                if first {
                    out.pane = panes > 0;
                    out.albedo = V3::ONE;
                    out.depth = 1e4;
                    out.alpha = f32::from(u8::from(sky_seen));
                }
                return out;
            };
            let m = &self.materials[s.material];
            if m.glass {
                panes += 1;
                if panes > 24 {
                    return out;
                }
                if first && mirror {
                    // Vitre vue de l'œil : le reflet se calcule à part de la vue au travers, sinon
                    // un pixel sur vingt prendrait la couleur de la pièce. Les deux faces d'une
                    // même vitre comptent ensemble.
                    if panes % 2 == 1 {
                        let f = (2.0 * fresnel(DIELECTRIC, s.ng.dot(d).abs())).min(1.0);
                        let r = (d - s.ng * (2.0 * d.dot(s.ng))).unit();
                        let q = s.at + s.ng * lift(s.at);
                        if panes == 1 {
                            let left = bounces.saturating_sub(1);
                            let back = self.radiance(q, r, rng, left, true, weights);
                            add(back.color * f, &mut out);
                        }
                        gain = gain * (1.0 - f);
                    }
                    o = s.at - s.ng * lift(s.at);
                    continue;
                }
                if rng.next() < fresnel(DIELECTRIC, s.ng.dot(d).abs()) {
                    d = (d - s.ng * (2.0 * d.dot(s.ng))).unit();
                    o = s.at + s.ng * lift(s.at);
                } else {
                    o = s.at - s.ng * lift(s.at);
                }
                continue;
            }
            if mirror {
                add(m.emission, &mut out);
            }
            let flat = s.n;
            s.n = self.relief(&s, d);
            let (b, guide) = Bsdf::new(self, &s, d);
            if first {
                out.pane = panes > 0;
                out.albedo = guide.max(V3::splat(0.02));
                out.normal = flat;
                out.depth = (s.at - o).length() + if panes > 0 { 0.5 } else { 0.0 };
                out.alpha = 1.0;
                first = false;
            }
            let p = s.at + s.ng * lift(s.at);

            // Soleil.
            let k = self.sky.sun_power;
            if k.max_part() > 0.0 {
                let (x, y) = self.sky.sun.frame();
                let r = self.sky.sun_radius * rng.next().sqrt();
                let t = 2.0 * PI * rng.next();
                let l = (self.sky.sun + x * (r * t.cos()) + y * (r * t.sin())).unit();
                if s.ng.dot(l) > 0.0 {
                    let (f, _) = b.eval(l);
                    let v = if f.max_part() > 0.0 {
                        self.through(p, l, f32::INFINITY)
                    } else {
                        0.0
                    };
                    if v > 0.0 {
                        let mut f = f;
                        if aimed > 0.0 && self.sun_by_window(p, l) {
                            let r = p - from;
                            let g = aimed * s.ng.dot(d).abs() / r.dot(r).max(1e-6);
                            let seen = (NEAR / g.max(1e-9)).min(1.0);
                            f = (f - b.diffuse * (seen * s.ng.dot(l) / PI)).max(V3::ZERO);
                        }
                        add(f * k * v, &mut out);
                    }
                }
            }
            // Taches de soleil dans la pièce.
            aimed = 0.0;
            if !self.spots.is_empty() && !b.sharp() && depth < bounces {
                let n = self.spots.len();
                let y = &self.spots[((rng.next() * n as f32) as usize).min(n - 1)];
                let l = y.at - p;
                let r2 = l.dot(l).max(1e-6);
                let l = l.unit();
                let (cx, cy) = (s.ng.dot(l), -y.n.dot(l));
                if cx > 0.0 && cy > 0.0 {
                    let g = cx * cy / r2;
                    let (f, _) = b.eval(l);
                    if f.max_part() > 0.0 {
                        let v = self.through(p, l, r2.sqrt() - 2e-3);
                        let w = v * n as f32 * cy / r2 * (NEAR / g).min(1.0);
                        add(f * y.power * w, &mut out);
                    }
                }
            }
            // Lampes.
            if !self.lamps.is_empty() {
                let n = self.lamps.len();
                let i = ((rng.next() * n as f32) as usize).min(n - 1);
                let lamp = &self.lamps[i];
                let (z, t) = (2.0 * rng.next() - 1.0, 2.0 * PI * rng.next());
                let r = (1.0 - z * z).max(0.0).sqrt() * lamp.radius;
                let q = lamp.at + crate::math::v3(r * t.cos(), r * t.sin(), z * lamp.radius);
                let l = q - p;
                let dist = l.length();
                let l = l.unit();
                if s.ng.dot(l) > 0.0 && dist > lamp.radius {
                    let (f, _) = b.eval(l);
                    if f.max_part() > 0.0 {
                        let v = self.through(p, l, dist - EPS);
                        add(
                            f * lamp.intensity * (v * n as f32 / (dist * dist)),
                            &mut out,
                        );
                    }
                }
            }

            depth += 1;
            if depth > bounces {
                return out;
            }
            // Un rayon sur deux part vers une fenêtre : le jour, direct ou renvoyé par le
            // jardin, entre par là.
            let sum = self.portal_weights(p, weights);
            let aim = if sum > 0.0 && !b.sharp() { 0.5 } else { 0.0 };
            let l = if rng.next() < aim {
                self.portal_sample(p, rng, weights, sum)
            } else {
                b.sample(rng)
            };
            if s.ng.dot(l) <= 0.0 {
                return out;
            }
            let (f, q) = b.eval(l);
            let q = if aim > 0.0 {
                (1.0 - aim) * q + aim * self.portal_pdf(p, l, weights, sum)
            } else {
                q
            };
            if q <= 0.0 {
                return out;
            }
            gain = gain * f / q;
            if depth > 3 {
                let keep = gain.max_part().clamp(0.05, 0.95);
                if rng.next() > keep {
                    return out;
                }
                gain = gain / keep;
            }
            mirror = b.sharp();
            if !self.spots.is_empty() && !mirror {
                aimed = s.ng.dot(l);
            }
            from = p;
            o = p;
            d = l;
        }
    }
}
