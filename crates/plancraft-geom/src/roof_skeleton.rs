//! Squelette droit pondéré (S15.1) : toiture à pans plans posée sur un contour quelconque (plan en
//! L, en T…), une pente et un départ par côté, des pignons (côtés verticaux).
//!
//! Méthode classique du front d'onde (Aichholzer et Aurenhammer, 1995 ; Felkel et Obdržálek,
//! 1998), pondérée (Eppstein et Erickson, 1999) : chaque côté du contour avance vers l'intérieur à
//! sa vitesse (`1 / tan(pente)` mm par mm de hauteur) quand la hauteur monte ; un pignon ne bouge
//! pas. Un côté commence à avancer à sa hauteur de départ : elle porte les débords (le côté part
//! du bord du débord, plus bas que l'égout). Entre deux événements tout est linéaire ; les
//! événements sont :
//!
//! - **côté** : un côté du front se réduit à un point et disparaît ;
//! - **division** : un sommet rentrant touche un autre côté, le front se coupe en deux ;
//! - **départ** : un côté se met à avancer.
//!
//! Chaque côté du front balaie entre deux événements un quadrilatère convexe de son pan (dessus de
//! la toiture, à l'altitude de la hauteur courante) ; les sommets du front tracent les arêtiers,
//! les noues et les rives ; un front qui s'aplatit donne les faîtages.
//!
//! Cas dégénérés (piège de la story) : événements simultanés traités un par un avec une
//! tolérance, côtés voisins alignés fusionnés, côtés opposés qui se rejoignent repliés en faîtage (le
//! plus long continue), nombre d'étapes borné.

/// Point `[x, y]` en mm.
pub type Point = [f64; 2];
/// Point `[x, y, z]` en mm.
pub type P3 = [f64; 3];

/// Tolérance de hauteur entre deux événements, en mm.
const EPS_T: f64 = 1e-7;
/// Aire sous laquelle un front est aplati, en mm².
const EPS_AREA: f64 = 1e-3;
/// Longueur sous laquelle un segment est nul, en mm.
const EPS_LEN: f64 = 1e-6;
/// Sinus de l'angle sous lequel deux côtés sont parallèles : les contours issus des murs portent
/// un arrondi de l'ordre du millionième de millimètre.
const EPS_PARALLEL: f64 = 1e-6;
/// Écart sous lequel deux côtés parallèles sont confondus, en mm.
const EPS_GAP: f64 = 1e-2;
/// Pente sous laquelle une ligne de toit est horizontale.
const LEVEL: f64 = 1e-3;

/// Côté du contour : segment `a → b` (contour dans le sens trigonométrique, intérieur à gauche).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SkelEdge {
    pub a: Point,
    pub b: Point,
    /// Avancée horizontale par mm de hauteur (`1 / tan(pente)`) ; 0 : côté vertical (pignon).
    pub speed: f64,
    /// Hauteur à partir de laquelle le côté avance (dessus du pan au bord du contour).
    pub start: f64,
}

/// Morceau de pan : polygone plan convexe du dessus de la toiture, sens trigonométrique vu de
/// dessus, porté par le côté `edge`.
#[derive(Debug, Clone, PartialEq)]
pub struct Facet {
    pub edge: usize,
    pub pts: Vec<P3>,
}

/// Nature d'une ligne de toiture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ArcKind {
    /// Faîtage (horizontal, rencontre de deux pans opposés).
    Ridge,
    /// Arêtier (angle saillant).
    Hip,
    /// Noue (angle rentrant).
    Valley,
    /// Rive : bord du toit le long d'un côté vertical (pignon).
    Rake,
    /// Égout : bord bas d'un pan.
    Eave,
    /// Raccord contre un mur plus haut (toit d'annexe, S15.15), sans gouttière ni rive.
    Abutment,
    /// Raccord contre un mur où l'eau du pan arrive : il lui faut un chéneau.
    AbutmentEave,
    /// Bord commun avec le toit d'une annexe voisine, à la même hauteur : ni rive, ni solin.
    Party,
    /// Chéneau le long du toit d'une annexe voisine.
    PartyEave,
}

/// Ligne de toiture.
#[derive(Debug, Clone, PartialEq)]
pub struct Arc {
    pub a: P3,
    pub b: P3,
    pub kind: ArcKind,
}

/// Toiture calculée.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Skeleton {
    pub facets: Vec<Facet>,
    pub arcs: Vec<Arc>,
}

struct Lines<'a> {
    e: &'a [SkelEdge],
    n: Vec<Point>,
    d: Vec<Point>,
    c0: Vec<f64>,
}

impl Lines<'_> {
    fn c(&self, i: usize, t: f64) -> f64 {
        self.c0[i] + self.e[i].speed * (t - self.e[i].start).max(0.0)
    }

    /// Vitesse de la ligne `i` à la hauteur `t` (pour l'intervalle qui commence à `t`).
    fn rate(&self, i: usize, t: f64) -> f64 {
        if t >= self.e[i].start - EPS_T {
            self.e[i].speed
        } else {
            0.0
        }
    }

    /// Intersection des lignes `i` et `j` à la hauteur `t` ; `None` si parallèles.
    fn meet(&self, i: usize, j: usize, t: f64) -> Option<Point> {
        solve(self.n[i], self.c(i, t), self.n[j], self.c(j, t))
    }

    /// Vitesse du sommet entre `i` et `j` à partir de `t`.
    fn velocity(&self, i: usize, j: usize, t: f64) -> Option<Point> {
        solve(self.n[i], self.rate(i, t), self.n[j], self.rate(j, t))
    }
}

fn solve(ni: Point, ci: f64, nj: Point, cj: f64) -> Option<Point> {
    let det = ni[0] * nj[1] - ni[1] * nj[0];
    if det.abs() < 1e-12 {
        return None;
    }
    Some([
        (ci * nj[1] - cj * ni[1]) / det,
        (ni[0] * cj - nj[0] * ci) / det,
    ])
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn cross(a: Point, b: Point) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}

fn add_scaled(a: Point, v: Point, k: f64) -> Point {
    [a[0] + v[0] * k, a[1] + v[1] * k]
}

fn len(a: Point) -> f64 {
    a[0].hypot(a[1])
}

fn area(pts: &[Point]) -> f64 {
    let n = pts.len();
    (0..n).map(|k| cross(pts[k], pts[(k + 1) % n])).sum::<f64>() / 2.0
}

#[derive(Debug, Clone, Copy)]
enum Event {
    /// Départ d'un côté.
    Start,
    /// Côté en position `k` du front `p` réduit à un point.
    Edge { p: usize, k: usize },
    /// Sommet en position `k` (début du côté `k`) du front `p` qui touche le côté en position
    /// `m`.
    Split { p: usize, k: usize, m: usize },
}

/// Squelette droit pondéré du contour formé par `edges` (dans l'ordre, sens trigonométrique).
/// `None` si le contour est dégénéré (moins de trois côtés, côté nul).
pub fn skeleton(edges: &[SkelEdge]) -> Option<Skeleton> {
    let n = edges.len();
    if n < 3 {
        return None;
    }
    let mut lines = Lines {
        e: edges,
        n: Vec::with_capacity(n),
        d: Vec::with_capacity(n),
        c0: Vec::with_capacity(n),
    };
    for e in edges {
        let v = sub(e.b, e.a);
        let l = len(v);
        if l < EPS_LEN || !e.speed.is_finite() || e.speed < 0.0 {
            return None;
        }
        let d = [v[0] / l, v[1] / l];
        let nn = [-d[1], d[0]];
        lines.d.push(d);
        lines.n.push(nn);
        lines.c0.push(dot(nn, e.a));
    }
    let lines = lines;
    let mut out = Skeleton::default();
    let mut t = edges.iter().map(|e| e.start).fold(f64::INFINITY, f64::min);
    let mut fronts: Vec<Vec<usize>> = vec![(0..n).collect()];
    // Points où deux côtés deviennent voisins : bout de la pointe s'ils sont opposés.
    let mut tips: Vec<Tip> = Vec::new();
    let max_steps = 20 * n * n + 100;
    for _ in 0..max_steps {
        // Fronts nettoyés : côtés parallèles voisins, fronts aplatis.
        let mut kept = Vec::new();
        for f in fronts.drain(..) {
            if let Some(f) = clean(&lines, f, t, &mut tips, &mut out) {
                kept.push(f);
            }
        }
        fronts = kept;
        if fronts.is_empty() {
            break;
        }
        let Some((te, ev)) = next_event(&lines, &fronts, t) else {
            break; // plus rien ne bouge (côtés tous verticaux)
        };
        let te = te.max(t);
        // Balayage de t à te.
        for f in &fronts {
            sweep(&lines, f, t, te, &mut out);
        }
        t = te;
        // Fronts aplatis à cette hauteur : finis, leurs côtés sont des faîtages.
        let mut next = Vec::new();
        for (pi, f) in fronts.drain(..).enumerate() {
            let v = vertices(&lines, &f, t);
            if let Some(v) = &v {
                if area(v).abs() < EPS_AREA {
                    ridges(v, t, &mut out);
                    continue;
                }
            }
            match ev {
                Event::Edge { p, k } if p == pi => {
                    let mut f = f;
                    let len_f = f.len();
                    if let Some(v) = &v {
                        tips.push((f[(k + len_f - 1) % len_f], f[(k + 1) % len_f], v[k]));
                    }
                    f.remove(k);
                    next.push(f);
                }
                Event::Split { p, k, m } if p == pi => {
                    let len_f = f.len();
                    // Sommet k entre f[k-1] (a) et f[k] (b) ; côté touché f[m].
                    let ia = (k + len_f - 1) % len_f;
                    if let Some(v) = &v {
                        tips.push((f[m], f[k], v[k]));
                        tips.push((f[ia], f[m], v[k]));
                    }
                    let mut p1 = Vec::new();
                    let mut i = k;
                    loop {
                        p1.push(f[i]);
                        if i == m {
                            break;
                        }
                        i = (i + 1) % len_f;
                    }
                    let mut p2 = Vec::new();
                    let mut i = m;
                    loop {
                        p2.push(f[i]);
                        if i == ia {
                            break;
                        }
                        i = (i + 1) % len_f;
                    }
                    next.extend([p1, p2].into_iter().filter(|q| q.len() >= 3));
                }
                _ => next.push(f),
            }
        }
        fronts = next;
    }
    Some(out)
}

/// Sommets d'un front à la hauteur `t` (sommet `k` = début du côté `k`) ; `None` si deux côtés
/// voisins sont parallèles.
fn vertices(lines: &Lines, f: &[usize], t: f64) -> Option<Vec<Point>> {
    let m = f.len();
    (0..m)
        .map(|k| lines.meet(f[(k + m - 1) % m], f[k], t))
        .collect()
}

/// Point où les côtés `i` puis `j` du front sont devenus voisins.
type Tip = (usize, usize, Point);

/// Front nettoyé : côtés voisins alignés de même sens fusionnés, pointes (côtés voisins opposés et
/// confondus) repliées en faîtage ; front aplati ou trop petit : fini (faîtages émis), `None`.
fn clean(
    lines: &Lines,
    mut f: Vec<usize>,
    t: f64,
    tips: &mut Vec<Tip>,
    out: &mut Skeleton,
) -> Option<Vec<usize>> {
    loop {
        if f.len() < 3 {
            return None;
        }
        let m = f.len();
        let mut changed = false;
        for k in 0..m {
            let k1 = (k + 1) % m;
            let (i, j) = (f[k], f[k1]);
            // Reste infime entre deux côtés alignés : un arrondi l'empêcherait de disparaître.
            let far = f[(k + 2) % m];
            if m > 3
                && cross(lines.d[i], lines.d[far]).abs() < EPS_PARALLEL
                && dot(lines.d[i], lines.d[far]) > 0.0
            {
                if let (Some(a), Some(b)) = (lines.meet(i, j, t), lines.meet(j, far, t)) {
                    if len(sub(a, b)) < EPS_GAP {
                        f.remove(k1);
                        tips.push((i, far, a));
                        changed = true;
                        break;
                    }
                }
            }
            let cr = cross(lines.d[i], lines.d[j]).abs();
            if cr > EPS_PARALLEL {
                continue;
            }
            let same = dot(lines.d[i], lines.d[j]) > 0.0;
            // Écart mesuré sur place, aux bouts des deux côtés : loin de l'origine, un angle
            // infime en crée un.
            let (prev, next) = (f[(k + m - 1) % m], f[(k + 2) % m]);
            let (a, b) = (lines.meet(prev, i, t), lines.meet(j, next, t));
            let off = |p: Option<Point>, l: usize| {
                p.map_or(f64::INFINITY, |p| {
                    (dot(lines.n[l], p) - lines.c(l, t)).abs()
                })
            };
            let gap = off(a, j).min(off(b, i));
            if gap >= EPS_GAP {
                if cr > 1e-9 {
                    // Presque parallèles mais écartés : ils se coupent, le front continue.
                    continue;
                }
                return None;
            }
            if same {
                // Alignés : un seul pan continue, sans marche ni trou. De pentes différentes, c'est
                // le plus plat des deux, celui qui avance le plus vite.
                let (gone, kept) = if lines.rate(i, t) < lines.rate(j, t) {
                    (k, j)
                } else {
                    (k1, i)
                };
                let gone = f.remove(gone);
                for tip in tips.iter_mut() {
                    if tip.0 == gone {
                        tip.0 = kept;
                    }
                    if tip.1 == gone {
                        tip.1 = kept;
                    }
                }
            } else {
                // Pointe : faîtage du bout jusqu'à la fin du plus court des deux côtés ; le plus
                // long continue au-delà.
                let (a, b) = (a?, b?);
                let ahead = dot(sub(a, b), lines.d[i]);
                let base = if ahead > 0.0 { a } else { b };
                let tip = tips.iter().rev().find(|x| (x.0, x.1) == (i, j));
                if let Some(&(_, _, tip)) = tip {
                    if len(sub(base, tip)) > EPS_LEN {
                        out.arcs.push(Arc {
                            a: [base[0], base[1], t],
                            b: [tip[0], tip[1], t],
                            kind: ArcKind::Ridge,
                        });
                    }
                }
                if ahead > EPS_GAP {
                    f.remove(k);
                    tips.push((prev, j, base));
                } else if ahead < -EPS_GAP {
                    f.remove(k1);
                    tips.push((i, next, base));
                } else {
                    f.retain(|x| *x != i && *x != j);
                    tips.push((prev, next, base));
                }
            }
            changed = true;
            break;
        }
        if !changed {
            break;
        }
    }
    let v = vertices(lines, &f, t)?;
    if area(&v).abs() < EPS_AREA {
        ridges(&v, t, out);
        return None;
    }
    Some(f)
}

/// Côtés d'un front aplati : faîtages (chacun vu des deux côtés, gardé une fois).
fn ridges(v: &[Point], t: f64, out: &mut Skeleton) {
    let m = v.len();
    for k in 0..m {
        let (a, b) = (v[k], v[(k + 1) % m]);
        if len(sub(a, b)) <= EPS_LEN {
            continue;
        }
        let dup = out.arcs.iter().any(|x| {
            x.kind == ArcKind::Ridge
                && (x.a[2] - t).abs() < 1e-6
                && ((close2(x.a, a) && close2(x.b, b)) || (close2(x.a, b) && close2(x.b, a)))
        });
        if !dup {
            out.arcs.push(Arc {
                a: [a[0], a[1], t],
                b: [b[0], b[1], t],
                kind: ArcKind::Ridge,
            });
        }
    }
}

fn close2(p: P3, q: Point) -> bool {
    (p[0] - q[0]).abs() < 1e-6 && (p[1] - q[1]).abs() < 1e-6
}

/// Prochain événement de tous les fronts, à partir de `t`.
fn next_event(lines: &Lines, fronts: &[Vec<usize>], t: f64) -> Option<(f64, Event)> {
    let mut best: Option<(f64, u8, Event)> = None;
    let mut offer = |te: f64, rank: u8, ev: Event| {
        if !te.is_finite() || te < t - EPS_T {
            return;
        }
        let better = match best {
            None => true,
            Some((bt, br, _)) => te < bt - EPS_T || (te < bt + EPS_T && rank < br),
        };
        if better {
            best = Some((te, rank, ev));
        }
    };
    for (pi, f) in fronts.iter().enumerate() {
        let m = f.len();
        for &i in f {
            let s = lines.e[i].start;
            if lines.e[i].speed > 0.0 && s > t + EPS_T {
                offer(s, 3, Event::Start);
            }
        }
        let Some(v) = vertices(lines, f, t) else {
            continue;
        };
        let vel: Option<Vec<Point>> = (0..m)
            .map(|k| lines.velocity(f[(k + m - 1) % m], f[k], t))
            .collect();
        let Some(vel) = vel else {
            continue;
        };
        // Événements de côté.
        for k in 0..m {
            let d = lines.d[f[k]];
            let k1 = (k + 1) % m;
            let l0 = dot(sub(v[k1], v[k]), d);
            let dl = dot(sub(vel[k1], vel[k]), d);
            if l0 <= EPS_LEN && dl <= 1e-12 {
                offer(t, 0, Event::Edge { p: pi, k });
            } else if dl < -1e-12 {
                offer(t + l0 / -dl, 0, Event::Edge { p: pi, k });
            }
        }
        // Événements de division : sommets rentrants.
        for k in 0..m {
            let (a, b) = (f[(k + m - 1) % m], f[k]);
            if cross(lines.d[a], lines.d[b]) > -1e-9 {
                continue;
            }
            for mm in 0..m {
                if mm == k || mm == (k + m - 1) % m {
                    continue;
                }
                let e = f[mm];
                let f0 = dot(lines.n[e], v[k]) - lines.c(e, t);
                let df = dot(lines.n[e], vel[k]) - lines.rate(e, t);
                if f0 <= EPS_LEN || df >= -1e-12 {
                    continue;
                }
                let ts = t + f0 / -df;
                // Le point touché doit être sur le segment du côté à cet instant.
                let (pa, pb) = (
                    lines.meet(f[(mm + m - 1) % m], e, ts),
                    lines.meet(e, f[(mm + 1) % m], ts),
                );
                let (Some(pa), Some(pb)) = (pa, pb) else {
                    continue;
                };
                let h = add_scaled(v[k], vel[k], ts - t);
                let d = lines.d[e];
                let (sa, sb, sh) = (dot(pa, d), dot(pb, d), dot(h, d));
                let tol = 1e-6 * (1.0 + (sb - sa).abs());
                let (lo, hi) = (sa.min(sb), sa.max(sb));
                if sh > lo + tol && sh < hi - tol {
                    offer(ts, 1, Event::Split { p: pi, k, m: mm });
                } else if sh > lo - tol && sh < hi + tol {
                    // Sommet contre sommet : même coupure, le bout de côté nul part ensuite.
                    offer(ts, 2, Event::Split { p: pi, k, m: mm });
                }
            }
        }
    }
    best.map(|(te, _, ev)| (te, ev))
}

/// Quadrilatères balayés par les côtés d'un front de `t0` à `t1`, et traces des sommets.
fn sweep(lines: &Lines, f: &[usize], t0: f64, t1: f64, out: &mut Skeleton) {
    if t1 - t0 < EPS_T {
        return;
    }
    let (Some(v0), Some(v1)) = (vertices(lines, f, t0), vertices(lines, f, t1)) else {
        return;
    };
    let m = f.len();
    for k in 0..m {
        let k1 = (k + 1) % m;
        let i = f[k];
        let quad = [v0[k], v0[k1], v1[k1], v1[k]];
        if area(&quad).abs() > EPS_AREA {
            let mut pts: Vec<P3> = vec![
                [v0[k][0], v0[k][1], t0],
                [v0[k1][0], v0[k1][1], t0],
                [v1[k1][0], v1[k1][1], t1],
                [v1[k][0], v1[k][1], t1],
            ];
            pts.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9);
            if pts.len() > 1 {
                let (p, q) = (pts[0], pts[pts.len() - 1]);
                if (p[0] - q[0]).abs() < 1e-9 && (p[1] - q[1]).abs() < 1e-9 {
                    pts.pop();
                }
            }
            if pts.len() >= 3 {
                out.facets.push(Facet { edge: i, pts });
            }
            // Égout : bas du premier morceau d'un pan, au départ du côté.
            if (t0 - lines.e[i].start).abs() < 1e-6 && len(sub(v0[k1], v0[k])) > EPS_LEN {
                out.arcs.push(Arc {
                    a: [v0[k][0], v0[k][1], t0],
                    b: [v0[k1][0], v0[k1][1], t0],
                    kind: ArcKind::Eave,
                });
            }
        }
        // Trace du sommet k (entre f[k-1] et f[k]).
        let j = f[(k + m - 1) % m];
        if len(sub(v1[k], v0[k])) > EPS_LEN {
            let kind = if lines.rate(i, t0) == 0.0 || lines.rate(j, t0) == 0.0 {
                ArcKind::Rake
            } else if t1 - t0 < LEVEL * len(sub(v1[k], v0[k])) {
                // Deux égouts parallèles à un arrondi près : leur rencontre reste un faîtage.
                ArcKind::Ridge
            } else if cross(lines.d[j], lines.d[i]) > 0.0 {
                ArcKind::Hip
            } else {
                ArcKind::Valley
            };
            out.arcs.push(Arc {
                a: [v0[k][0], v0[k][1], t0],
                b: [v1[k][0], v1[k][1], t1],
                kind,
            });
        }
    }
}

/// Altitude du dessus de la toiture au point `q` (plus haut morceau qui le contient) ; `None`
/// hors de la toiture.
pub fn height_at(facets: &[Facet], q: Point) -> Option<f64> {
    let mut best: Option<f64> = None;
    for f in facets {
        let plan: Vec<Point> = f.pts.iter().map(|p| [p[0], p[1]]).collect();
        if !inside_convex(&plan, q) {
            continue;
        }
        let z = plane_z(&f.pts, q);
        best = Some(best.map_or(z, |b: f64| b.max(z)));
    }
    best
}

/// Point dans un polygone convexe trigonométrique (bord compris).
pub fn inside_convex(poly: &[Point], q: Point) -> bool {
    within_convex(poly, q, 1e-6)
}

/// Point dans un polygone convexe trigonométrique, ou à moins de `tol` mm de son bord.
pub fn within_convex(poly: &[Point], q: Point, tol: f64) -> bool {
    let n = poly.len();
    n >= 3
        && (0..n).all(|k| {
            let (a, b) = (poly[k], poly[(k + 1) % n]);
            let e = sub(b, a);
            let l = len(e);
            l < 1e-12 || cross(e, sub(q, a)) / l >= -tol
        })
}

/// Plan `[a, b, c]` (`z = a·x + b·y + c`) d'un polygone plan non vertical.
pub fn plane_of(pts: &[P3]) -> [f64; 3] {
    // Normale de Newell.
    let n = pts.len();
    let mut nv = [0.0; 3];
    let mut c = [0.0; 3];
    for k in 0..n {
        let (p, q) = (pts[k], pts[(k + 1) % n]);
        nv[0] += (p[1] - q[1]) * (p[2] + q[2]);
        nv[1] += (p[2] - q[2]) * (p[0] + q[0]);
        nv[2] += (p[0] - q[0]) * (p[1] + q[1]);
        for i in 0..3 {
            c[i] += p[i] / n as f64;
        }
    }
    if nv[2].abs() < 1e-12 {
        return [0.0, 0.0, c[2]];
    }
    let a = -nv[0] / nv[2];
    let b = -nv[1] / nv[2];
    [a, b, c[2] - a * c[0] - b * c[1]]
}

fn plane_z(pts: &[P3], q: Point) -> f64 {
    let p = plane_of(pts);
    p[0] * q[0] + p[1] * q[1] + p[2]
}
