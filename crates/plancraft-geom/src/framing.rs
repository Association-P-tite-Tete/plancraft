//! Charpente d'une toiture (S15.2) : pièces linéaires calculées à la lecture depuis la toiture
//! ([`crate::roof`]) et les paramètres de la charpente ([`Framing`]).
//!
//! Traditionnelle : une sablière sur chaque mur d'égout, une faîtière sous chaque faîtage, un
//! arêtier ou une noue sous chaque ligne de même nom, des pannes intermédiaires parallèles à
//! l'égout pour que la portée horizontale des chevrons ne dépasse pas `purlin_span`, et des
//! chevrons à l'entraxe donné, interrompus au droit des lucarnes et fenêtres de toit, avec un
//! chevêtre en haut et en bas de chaque trémie.
//!
//! Fermettes : des fermettes en W perpendiculaires au faîtage principal, à l'entraxe donné ;
//! arbalétriers sous la sous-face (débords compris), entrait entre les faces extérieures des
//! murs, quatre diagonales. Une travée dont le profil n'est pas un toit à deux versants (aile en
//! retour, pignon) n'en reçoit pas : la charpente est alors signalée partielle.
//!
//! Aucune section n'est dimensionnée : les sections par défaut sont des valeurs courantes de
//! départ, à faire valider par un professionnel (S15.2/REQ-07). Axes des pièces en mm, `z`
//! altitude absolue ; les chevrons et pannes sont posés sous la sous-face de la couverture.

use plancraft_model::{Framing, FramingSystem, TimberSection};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::roof::{clip_segment_convex, RoofGeometry, P3};
use crate::roof_skeleton::ArcKind;
use crate::Point;

/// Portée horizontale des chevrons par défaut entre deux appuis, en mm.
pub const DEFAULT_PURLIN_SPAN: f64 = 3000.0;
/// Pièce plus courte ignorée, en mm.
const MIN_MEMBER: f64 = 50.0;

/// Type de pièce de charpente.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum MemberKind {
    /// Sablière.
    WallPlate,
    /// Faîtière.
    Ridge,
    /// Panne intermédiaire.
    Purlin,
    /// Chevron.
    Rafter,
    /// Arêtier.
    Hip,
    /// Noue.
    Valley,
    /// Chevêtre.
    Trimmer,
    /// Arbalétrier de fermette.
    TopChord,
    /// Entrait de fermette.
    BottomChord,
    /// Diagonale de fermette.
    Web,
}

impl MemberKind {
    pub const ALL: [MemberKind; 10] = [
        MemberKind::WallPlate,
        MemberKind::Ridge,
        MemberKind::Purlin,
        MemberKind::Rafter,
        MemberKind::Hip,
        MemberKind::Valley,
        MemberKind::Trimmer,
        MemberKind::TopChord,
        MemberKind::BottomChord,
        MemberKind::Web,
    ];
}

/// Section par défaut d'un type de pièce (valeur courante de départ, non dimensionnée).
pub fn default_section(kind: MemberKind) -> TimberSection {
    let (width, height) = match kind {
        MemberKind::WallPlate => (100.0, 75.0),
        MemberKind::Ridge | MemberKind::Purlin => (75.0, 225.0),
        MemberKind::Hip | MemberKind::Valley => (75.0, 225.0),
        MemberKind::Rafter | MemberKind::Trimmer => (63.0, 175.0),
        MemberKind::TopChord | MemberKind::BottomChord => (36.0, 147.0),
        MemberKind::Web => (36.0, 97.0),
    };
    TimberSection { width, height }
}

/// Section d'un type de pièce : saisie, sinon par défaut.
pub fn section(f: &Framing, kind: MemberKind) -> TimberSection {
    let s = &f.sections;
    let set = match kind {
        MemberKind::WallPlate => s.wall_plate,
        MemberKind::Ridge => s.ridge,
        MemberKind::Purlin => s.purlin,
        MemberKind::Rafter => s.rafter,
        MemberKind::Hip => s.hip,
        MemberKind::Valley => s.valley,
        MemberKind::Trimmer => s.trimmer,
        MemberKind::TopChord => s.top_chord,
        MemberKind::BottomChord => s.bottom_chord,
        MemberKind::Web => s.web,
    };
    set.unwrap_or_else(|| default_section(kind))
}

/// Pièce de charpente : axe et section.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Member {
    pub kind: MemberKind,
    pub a: P3,
    pub b: P3,
    pub section: TimberSection,
}

impl Member {
    /// Longueur de l'axe, en mm.
    pub fn length(&self) -> f64 {
        let d = [
            self.b[0] - self.a[0],
            self.b[1] - self.a[1],
            self.b[2] - self.a[2],
        ];
        (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
    }

    /// Volume de bois, en mm³.
    pub fn volume(&self) -> f64 {
        self.length() * self.section.width * self.section.height
    }
}

/// Charpente calculée.
#[derive(Debug, Clone, PartialEq)]
pub struct FramingGeometry {
    pub members: Vec<Member>,
    /// Des travées n'ont pas reçu de fermette (profil autre qu'un toit à deux versants).
    pub partial: bool,
}

/// Calcule la charpente `f` de la toiture calculée `g`.
pub fn compute(g: &RoofGeometry, f: &Framing) -> FramingGeometry {
    let mut out = FramingGeometry {
        members: Vec::new(),
        partial: false,
    };
    match f.system {
        FramingSystem::Traditional => traditional(g, f, &mut out),
        FramingSystem::Trusses => trusses(g, f, &mut out),
    }
    out.members.retain(|m| m.length() >= MIN_MEMBER);
    out
}

fn add(a: Point, b: Point) -> Point {
    [a[0] + b[0], a[1] + b[1]]
}

fn scale(a: Point, k: f64) -> Point {
    [a[0] * k, a[1] * k]
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

/// Intervalles `[t0, t1]` de la droite `p + dir·t`, `t ∈ [lo, hi]`, couverts par les polygones
/// convexes `pieces`, fusionnés.
fn covered(p: Point, dir: Point, lo: f64, hi: f64, pieces: &[Vec<Point>]) -> Vec<[f64; 2]> {
    let a = add(p, scale(dir, lo));
    let b = add(p, scale(dir, hi));
    let mut iv: Vec<[f64; 2]> = pieces
        .iter()
        .filter_map(|poly| clip_segment_convex(a, b, poly))
        .map(|[t0, t1]| [lo + t0 * (hi - lo), lo + t1 * (hi - lo)])
        .collect();
    iv.sort_by(|x, y| x[0].total_cmp(&y[0]));
    let mut merged: Vec<[f64; 2]> = Vec::new();
    for x in iv {
        match merged.last_mut() {
            Some(m) if x[0] <= m[1] + 1e-6 => m[1] = m[1].max(x[1]),
            _ => merged.push(x),
        }
    }
    merged
}

/// Intervalles moins `[c0, c1]`.
pub(crate) fn cut(ivs: &[[f64; 2]], c0: f64, c1: f64) -> Vec<[f64; 2]> {
    let mut out = Vec::new();
    for &[a, b] in ivs {
        if c1 <= a || c0 >= b {
            out.push([a, b]);
            continue;
        }
        if c0 > a {
            out.push([a, c0]);
        }
        if c1 < b {
            out.push([c1, b]);
        }
    }
    out
}

/// Positions à l'entraxe `spacing` de `lo` à `hi`, la dernière posée à `hi`.
fn positions(lo: f64, hi: f64, spacing: f64) -> Vec<f64> {
    let mut v = Vec::new();
    if hi < lo {
        return v;
    }
    let mut s = lo;
    while s < hi - 1.0 {
        v.push(s);
        s += spacing;
    }
    v.push(hi);
    v
}

fn traditional(g: &RoofGeometry, f: &Framing, out: &mut FramingGeometry) {
    let rafter = section(f, MemberKind::Rafter);
    let span = f.purlin_span.unwrap_or(DEFAULT_PURLIN_SPAN);
    for pan in &g.pans {
        let e = &g.outline[pan.edge];
        let (d, n) = e.frame();
        let cos = pan.slope_deg.to_radians().cos();
        // Épaisseur verticale du chevron.
        let dz = rafter.height / cos;
        let under = |q: Point| pan.top(q) - pan.vt;
        let pts: Vec<Point> = pan.pieces.iter().flatten().copied().collect();
        let s_of = |q: &Point| dot([q[0] - e.a[0], q[1] - e.a[1]], d);
        let u_of = |q: &Point| dot([q[0] - e.a[0], q[1] - e.a[1]], n);
        let fold = |f: &dyn Fn(&Point) -> f64, lo: bool| {
            pts.iter().map(f).fold(
                if lo { f64::INFINITY } else { f64::NEG_INFINITY },
                if lo { f64::min } else { f64::max },
            )
        };
        let (smin, smax) = (fold(&s_of, true), fold(&s_of, false));
        let (umin, umax) = (fold(&u_of, true), fold(&u_of, false));
        let at = |s: f64, u: f64| add(e.a, add(scale(d, s), scale(n, u)));
        let p3 = |q: Point, z: f64| [q[0], q[1], z];
        // Sablière sur le mur, sous les chevrons.
        let wp = section(f, MemberKind::WallPlate);
        let zw = g.eave_z - dz - wp.height / 2.0;
        let off = scale(n, wp.width / 2.0);
        // Interrompue au droit d'une lucarne à cheval sur l'égout, où le mur monte plus haut.
        let mut plates = vec![[0.0, s_of(&e.b)]];
        for x in &g.dormers {
            for ends in x.crossings.iter().filter(|_| x.plane == pan.edge) {
                let [a, b] = [s_of(&ends[0]), s_of(&ends[1])];
                plates = cut(&plates, a.min(b), a.max(b));
            }
        }
        for [s0, s1] in plates {
            out.members.push(Member {
                kind: MemberKind::WallPlate,
                a: p3(add(at(s0, 0.0), off), zw),
                b: p3(add(at(s1, 0.0), off), zw),
                section: wp,
            });
        }
        // Pannes intermédiaires : portées horizontales des chevrons au plus `span`.
        let pu = section(f, MemberKind::Purlin);
        let run = umax.max(0.0);
        let k = ((run / span).ceil() as usize).saturating_sub(1);
        for j in 1..=k {
            let u = j as f64 * run / (k + 1) as f64;
            for [t0, t1] in covered(at(0.0, u), d, smin - 1.0, smax + 1.0, &pan.pieces) {
                let (qa, qb) = (at(t0, u), at(t1, u));
                let z = under(qa) - dz - pu.height / 2.0;
                out.members.push(Member {
                    kind: MemberKind::Purlin,
                    a: p3(qa, z),
                    b: p3(qb, z),
                    section: pu,
                });
            }
        }
        // Trémies du pan dans son repère (s, u).
        let bounds = |fp: &Vec<Point>| {
            let s: Vec<f64> = fp.iter().map(s_of).collect();
            let u: Vec<f64> = fp.iter().map(u_of).collect();
            let lo = |v: &[f64]| v.iter().copied().fold(f64::INFINITY, f64::min);
            let hi = |v: &[f64]| v.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            [lo(&s), hi(&s), lo(&u), hi(&u)]
        };
        let mut holes: Vec<[f64; 4]> = Vec::new();
        for x in g.dormers.iter().filter(|x| x.plane == pan.edge) {
            // Un passage jusqu'à l'égout qui touche la lucarne ne fait qu'une trémie avec elle.
            let mut whole = bounds(&x.footprint);
            for n in x.notches.iter().map(bounds) {
                if n[3] > whole[2] - 1.0 {
                    whole[2] = whole[2].min(n[2]);
                } else {
                    holes.push(n);
                }
            }
            holes.push(whole);
        }
        let windows: Vec<_> = g.windows.iter().filter(|x| x.plane == pan.edge).collect();
        // Chevrons à l'entraxe, interrompus au droit des trémies.
        let half = rafter.width / 2.0;
        let rafters = positions(smin + half, smax - half, f.spacing);
        let z_axis = |q: Point| under(q) - dz / 2.0;
        for &s in &rafters {
            let mut ivs = covered(at(s, 0.0), n, umin - 1.0, umax + 1.0, &pan.pieces);
            for h in holes
                .iter()
                .copied()
                .chain(windows.iter().map(|x| bounds(&x.footprint)))
            {
                if s + half > h[0] && s - half < h[1] {
                    ivs = cut(&ivs, h[2], h[3]);
                }
            }
            for [u0, u1] in ivs {
                let (qa, qb) = (at(s, u0), at(s, u1));
                out.members.push(Member {
                    kind: MemberKind::Rafter,
                    a: p3(qa, z_axis(qa)),
                    b: p3(qb, z_axis(qb)),
                    section: rafter,
                });
            }
        }
        // Chevêtres : en bas et en haut de chaque trémie, entre les chevrons entiers voisins. Pas
        // en bas d'une trémie qui atteint l'égout : aucun chevron n'y repose.
        let tr = section(f, MemberKind::Trimmer);
        // Fenêtres groupées (S15.9) : celles d'un même rang partagent leurs chevêtres quand aucun
        // chevron entier ne passe entre elles.
        let mut trimmed = holes;
        for w in windows.chunk_by(|a, b| a.id == b.id) {
            let mut last: Option<[f64; 4]> = None;
            for h in w.iter().map(|x| bounds(&x.footprint)) {
                let joined = last.filter(|l| {
                    (l[2] - h[2]).abs() < 1.0
                        && !rafters
                            .iter()
                            .any(|&s| s - half >= l[1].min(h[1]) && s + half <= l[0].max(h[0]))
                });
                if let Some(l) = joined {
                    trimmed.pop();
                    trimmed.push([l[0].min(h[0]), l[1].max(h[1]), h[2], h[3]]);
                } else {
                    trimmed.push(h);
                }
                last = trimmed.last().copied();
            }
        }
        for h in &trimmed {
            let left = rafters
                .iter()
                .copied()
                .filter(|&s| s + half <= h[0])
                .fold(f64::NEG_INFINITY, f64::max);
            let right = rafters
                .iter()
                .copied()
                .filter(|&s| s - half >= h[1])
                .fold(f64::INFINITY, f64::min);
            let (s0, s1) = (
                if left.is_finite() { left } else { h[0] },
                if right.is_finite() { right } else { h[1] },
            );
            for u in [h[2], h[3]].into_iter().filter(|&u| u > umin + 1.0) {
                let (qa, qb) = (at(s0, u), at(s1, u));
                out.members.push(Member {
                    kind: MemberKind::Trimmer,
                    a: p3(qa, z_axis(qa)),
                    b: p3(qb, z_axis(qb)),
                    section: tr,
                });
            }
        }
    }
    // Faîtières, arêtiers, noues sous les lignes de la toiture.
    let cos = g.pitch_deg.to_radians().cos();
    let dz = rafter.height / cos;
    for l in &g.lines {
        let kind = match l.kind {
            ArcKind::Ridge => MemberKind::Ridge,
            ArcKind::Hip => MemberKind::Hip,
            ArcKind::Valley => MemberKind::Valley,
            _ => continue,
        };
        let sec = section(f, kind);
        let drop = |p: P3| {
            let vt = g
                .underside_at([p[0], p[1]])
                .map_or(g.vertical_thickness, |u| p[2] - u);
            let below = match kind {
                MemberKind::Ridge => dz + sec.height / 2.0,
                _ => sec.height / 2.0,
            };
            [p[0], p[1], p[2] - vt - below]
        };
        out.members.push(Member {
            kind,
            a: drop(l.a),
            b: drop(l.b),
            section: sec,
        });
    }
}

fn trusses(g: &RoofGeometry, f: &Framing, out: &mut FramingGeometry) {
    let [ra, rb] = g.ridge;
    let rl = (rb[0] - ra[0]).hypot(rb[1] - ra[1]);
    let r = if rl > 1e-6 {
        [(rb[0] - ra[0]) / rl, (rb[1] - ra[1]) / rl]
    } else {
        g.rect.u
    };
    let t = [-r[1], r[0]];
    let walls: Vec<Point> = g.outline.iter().map(|e| e.a).collect();
    let roof_pts: Vec<Point> = g.surface.iter().flat_map(|x| x.plan()).collect();
    let span = |v: &[Point], dir: Point| {
        v.iter()
            .map(|q| dot(*q, dir))
            .fold([f64::INFINITY, f64::NEG_INFINITY], |[lo, hi], x| {
                [lo.min(x), hi.max(x)]
            })
    };
    let [r0, r1] = span(&walls, r);
    let [v_lo, v_hi] = span(&roof_pts, t);
    let tc = section(f, MemberKind::TopChord);
    let bc = section(f, MemberKind::BottomChord);
    let web = section(f, MemberKind::Web);
    let cos = g.pitch_deg.to_radians().cos();
    let z_b = g.eave_z - tc.height / cos;
    let pieces: Vec<Vec<Point>> = g.surface.iter().map(|x| x.plan()).collect();
    let n = walls.len();
    for s in positions(r0 + tc.width / 2.0, r1 - tc.width / 2.0, f.spacing) {
        let base = scale(r, s);
        let q = |v: f64| add(base, scale(t, v));
        // Traversées des murs : intervalles intérieurs du contour.
        let mut xs: Vec<f64> = Vec::new();
        for k in 0..n {
            let (a, b) = (walls[k], walls[(k + 1) % n]);
            let (fa, fb) = (dot(a, r) - s, dot(b, r) - s);
            if (fa > 0.0) != (fb > 0.0) {
                let w = fa / (fa - fb);
                xs.push(dot(add(a, scale([b[0] - a[0], b[1] - a[1]], w)), t));
            }
        }
        xs.sort_by(f64::total_cmp);
        let roofed = covered(base, t, v_lo - 1.0, v_hi + 1.0, &pieces);
        for pair in xs.chunks(2) {
            let [v0, v1] = [pair[0], *pair.get(1).unwrap_or(&pair[0])];
            if v1 - v0 < 1.0 {
                continue;
            }
            // Profil de la sous-face sur la partie couverte qui contient la travée.
            let Some(&[w0, w1]) = roofed
                .iter()
                .find(|iv| iv[0] <= v0 + 1e-6 && iv[1] >= v1 - 1e-6)
            else {
                out.partial = true;
                continue;
            };
            let mut vs: Vec<f64> = vec![w0, w1];
            for piece in &pieces {
                if let Some([a, b]) = clip_segment_convex(q(w0), q(w1), piece) {
                    vs.push(w0 + a * (w1 - w0));
                    vs.push(w0 + b * (w1 - w0));
                }
            }
            vs.sort_by(f64::total_cmp);
            vs.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
            let eps = 1e-3;
            let z_at = |v: f64| {
                let v = v.clamp(w0 + eps, w1 - eps);
                g.underside_at(q(v))
            };
            let Some(mut prof) = vs
                .iter()
                .map(|&v| z_at(v).map(|z| [v, z]))
                .collect::<Option<Vec<Point>>>()
            else {
                out.partial = true;
                continue;
            };
            // Points alignés retirés.
            let mut k = 1;
            while k + 1 < prof.len() {
                let (a, b, c) = (prof[k - 1], prof[k], prof[k + 1]);
                let cr = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
                if cr.abs() < 1e-6 * (c[0] - a[0]).abs().max(1.0) * 1000.0 {
                    prof.remove(k);
                } else {
                    k += 1;
                }
            }
            let m = prof.len();
            let peak = (0..m)
                .max_by(|&i, &j| prof[i][1].total_cmp(&prof[j][1]))
                .unwrap_or(0);
            let rising = m >= 3 && prof[1][1] > prof[0][1] + 1.0;
            let falling = m >= 3 && prof[m - 2][1] > prof[m - 1][1] + 1.0;
            let vp = prof[peak][0];
            if !(rising && falling && vp > v0 + 1.0 && vp < v1 - 1.0) {
                out.partial = true;
                continue;
            }
            // Arbalétriers : axe sous la sous-face.
            let shift = |a: Point, b: Point| {
                let c = ((b[1] - a[1]).atan2(b[0] - a[0])).cos().abs().max(1e-6);
                tc.height / 2.0 / c
            };
            let p3 = |v: f64, z: f64| {
                let x = q(v);
                [x[0], x[1], z]
            };
            for w in prof.windows(2) {
                let dz = shift(w[0], w[1]);
                out.members.push(Member {
                    kind: MemberKind::TopChord,
                    a: p3(w[0][0], w[0][1] - dz),
                    b: p3(w[1][0], w[1][1] - dz),
                    section: tc,
                });
            }
            out.members.push(Member {
                kind: MemberKind::BottomChord,
                a: p3(v0, z_b),
                b: p3(v1, z_b),
                section: bc,
            });
            // Diagonales en W.
            let chord = |v: f64| {
                let k = prof
                    .windows(2)
                    .position(|w| v >= w[0][0] - 1e-9 && v <= w[1][0] + 1e-9)
                    .unwrap_or(0);
                let (a, b) = (prof[k], prof[k + 1]);
                let z = a[1] + (b[1] - a[1]) * (v - a[0]) / (b[0] - a[0]);
                z - shift(a, b)
            };
            let b1 = v0 + (v1 - v0) / 3.0;
            let b2 = v0 + 2.0 * (v1 - v0) / 3.0;
            let t1 = (v0 + vp) / 2.0;
            let t2 = (vp + v1) / 2.0;
            let top = p3(vp, chord(vp));
            for (bv, tv) in [(b1, Some(t1)), (b1, None), (b2, None), (b2, Some(t2))] {
                out.members.push(Member {
                    kind: MemberKind::Web,
                    a: p3(bv, z_b),
                    b: tv.map_or(top, |v| p3(v, chord(v))),
                    section: web,
                });
            }
        }
    }
}
