//! Épaisseur des parois d'une lucarne : joues, façade et petit toit (ticket #761).
//!
//! Les dimensions d'une lucarne sont celles de son enveloppe extérieure : chaque paroi dont
//! l'épaisseur est réglée est prise vers l'intérieur, jusqu'à la sous-face du pan qu'elle ferme.
//! L'enveloppe est un solide convexe ; on en détache dans l'ordre le petit toit, la façade puis les
//! joues, par des plans parallèles à leurs faces : les parois se touchent sans se recouvrir, et
//! leurs volumes s'ajoutent. Un fronton dépasse le toit : il passe donc en premier. Une paroi sans
//! épaisseur reste la surface de toujours, arrêtée à celles qui en ont une.

use super::*;

/// Paroi d'une lucarne qui peut avoir une épaisseur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DormerPanel {
    Roof,
    Front,
    Cheek,
}

/// Morceau convexe d'une paroi : faces planes, sommets dans le sens trigonométrique vus de
/// l'extérieur du solide.
#[derive(Debug, Clone, PartialEq)]
pub struct DormerSolid {
    pub panel: DormerPanel,
    /// Épaisseur de la paroi, en mm.
    pub thickness: f64,
    pub faces: Vec<Vec<P3>>,
}

/// Dessous d'un petit toit épais, percé dans le pan : le plus bas de ses versants, jamais plus bas que la
/// sous-face du pan ni que ses jambages. Plans `z = a·x + b·y + c`.
#[derive(Debug, Clone, PartialEq)]
pub struct DormerSoffit {
    pub planes: Vec<[f64; 3]>,
    /// Sous-face du pan, et haut des jambages d'un toit courbe.
    pub floors: Vec<[f64; 3]>,
}

impl DormerSoffit {
    /// Altitude au point `q`.
    pub fn at(&self, q: Point) -> f64 {
        let z = |[a, b, c]: &[f64; 3]| a * q[0] + b * q[1] + c;
        let low = self.planes.iter().map(z).fold(f64::INFINITY, f64::min);
        self.floors.iter().map(z).fold(low, f64::max)
    }
}

impl DormerSolid {
    /// Volume, en mm³.
    pub fn volume(&self) -> f64 {
        volume(&self.faces)
    }

    /// Coupe par le plan vertical qui passe par `a → b`, entre ces deux points : contour convexe
    /// de points `[abscisse depuis a, altitude]`.
    pub fn slice(&self, a: Point, b: Point) -> Option<Vec<Point>> {
        let l = (b[0] - a[0]).hypot(b[1] - a[1]);
        if l < 1e-9 {
            return None;
        }
        let u = [(b[0] - a[0]) / l, (b[1] - a[1]) / l];
        let along = |q: &P3| (q[0] - a[0]) * u[0] + (q[1] - a[1]) * u[1];
        let side = |q: &P3| (q[1] - a[1]) * u[0] - (q[0] - a[0]) * u[1];
        let mut hits = Vec::new();
        for f in &self.faces {
            for [p, q] in ring_edges(f) {
                let (sp, sq) = (side(&p), side(&q));
                if (sp > 0.0) != (sq > 0.0) {
                    let t = sp / (sp - sq);
                    let at: P3 = std::array::from_fn(|k| p[k] + (q[k] - p[k]) * t);
                    hits.push([along(&at), at[2]]);
                }
            }
        }
        // Entre les deux bouts du plan de coupe.
        let mut ring: Vec<P3> = convex_hull(&hits)
            .iter()
            .map(|q| [q[0], q[1], 0.0])
            .collect();
        ring = clip_half(&ring, [0.0, 0.0], [0.0, 1.0], false);
        ring = clip_half(&ring, [l, 0.0], [l, 1.0], true);
        let ring = convex_hull(&ring.iter().map(|q| [q[0], q[1]]).collect::<Vec<_>>());
        (ring.len() >= 3 && signed_area(&ring).abs() > 1.0).then_some(ring)
    }
}

/// Demi-espace `n · x ≤ c`, `n` unitaire.
#[derive(Debug, Clone, Copy)]
pub(super) struct Half {
    n: P3,
    c: f64,
}

impl Half {
    fn new(n: P3, through: P3) -> Self {
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-12);
        let n = n.map(|v| v / l);
        Self {
            n,
            c: dot3(n, through),
        }
    }

    /// Même plan, reculé de `t` vers l'intérieur.
    fn inner(self, t: f64) -> Self {
        Self {
            c: self.c - t,
            ..self
        }
    }

    fn other(self) -> Self {
        Self {
            n: self.n.map(|v| -v),
            c: -self.c,
        }
    }

    fn over(&self, q: &P3) -> f64 {
        dot3(self.n, *q) - self.c
    }
}

/// Solide convexe : ses faces.
type Body = Vec<Vec<P3>>;

/// Écart, en mm, sous lequel un sommet est sur un plan.
const ON: f64 = 1e-4;
/// Volume, en mm³, sous lequel un morceau n'est qu'un reste de calcul.
const CRUMB: f64 = 1e3;

/// Sous l'altitude `z`.
fn level_at(z: f64) -> Half {
    Half {
        n: [0.0, 0.0, 1.0],
        c: z,
    }
}

fn dot3(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn middle(points: &[P3]) -> P3 {
    let n = points.len().max(1) as f64;
    std::array::from_fn(|k| points.iter().map(|q| q[k]).sum::<f64>() / n)
}

fn volume(body: &[Vec<P3>]) -> f64 {
    let all: Vec<P3> = body.iter().flatten().copied().collect();
    let o = middle(&all);
    let cone = |f: &Vec<P3>| {
        let d: P3 = std::array::from_fn(|k| f[0][k] - o[k]);
        dot3(newell(f), d) / 6.0
    };
    body.iter().map(cone).sum::<f64>().abs()
}

/// Polygone plan convexe coupé au demi-espace `h`.
fn clip(f: &[P3], h: &Half) -> Vec<P3> {
    let n = f.len();
    let mut out: Vec<P3> = Vec::with_capacity(n + 1);
    for k in 0..n {
        let (a, b) = (f[k], f[(k + 1) % n]);
        let (da, db) = (h.over(&a), h.over(&b));
        if da <= ON {
            out.push(a);
        }
        if (da < -ON && db > ON) || (da > ON && db < -ON) {
            let t = da / (da - db);
            out.push(std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t));
        }
    }
    out
}

fn apart(a: &P3, b: &P3) -> bool {
    (0..3).any(|k| (a[k] - b[k]).abs() > ON)
}

/// Partie de `body` dans le demi-espace `h`, refermée.
fn keep(body: &Body, h: &Half) -> Option<Body> {
    let over = || body.iter().flatten().map(|q| h.over(q));
    if over().all(|d| d <= ON) {
        return Some(body.clone());
    }
    if over().all(|d| d >= -ON) {
        return None;
    }
    let mut out: Body = body
        .iter()
        .map(|f| clip(f, h))
        .filter(|f| f.len() >= 3 && !f.iter().all(|q| h.over(q).abs() <= ON))
        .collect();
    let mut cap: Vec<P3> = Vec::new();
    for q in out.iter().flatten().filter(|q| h.over(q).abs() <= ON) {
        if cap.iter().all(|x| apart(x, q)) {
            cap.push(*q);
        }
    }
    if cap.len() >= 3 {
        // Sommets en tour du milieu, dans un repère direct du plan.
        let o = middle(&cap);
        let far = if h.n[2].abs() < 0.9 {
            [0.0, 0.0, 1.0]
        } else {
            [1.0, 0.0, 0.0]
        };
        let u = cross3(far, h.n);
        let v = cross3(h.n, u);
        let turn = |q: &P3| {
            let d: P3 = std::array::from_fn(|k| q[k] - o[k]);
            dot3(d, v).atan2(dot3(d, u))
        };
        cap.sort_by(|a, b| turn(a).total_cmp(&turn(b)));
        out.push(cap);
    }
    (volume(&out) > CRUMB).then_some(out)
}

fn cross3(a: P3, b: P3) -> P3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// `body` privé du solide convexe bordé par `solid` : morceaux convexes.
fn minus(body: Body, solid: &[Half]) -> Vec<Body> {
    let mut out = Vec::new();
    let mut rest = body.clone();
    for h in solid {
        out.extend(keep(&rest, &h.other()));
        match keep(&rest, h) {
            Some(x) => rest = x,
            // Rien de commun : le solide reste entier.
            None => return vec![body],
        }
    }
    out
}

/// Plans d'un prisme vertical d'emprise convexe `ring`, entre deux altitudes.
fn prism(ring: &[Point], [z0, z1]: [f64; 2]) -> Vec<Half> {
    let mut ring = ring.to_vec();
    if signed_area(&ring) < 0.0 {
        ring.reverse();
    }
    let mut out = vec![
        Half::new([0.0, 0.0, 1.0], [0.0, 0.0, z1]),
        Half::new([0.0, 0.0, -1.0], [0.0, 0.0, z0]),
    ];
    for k in 0..ring.len() {
        let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
        if (b[0] - a[0]).hypot(b[1] - a[1]) > 1e-6 {
            out.push(Half::new(
                [b[1] - a[1], a[0] - b[0], 0.0],
                [a[0], a[1], 0.0],
            ));
        }
    }
    out
}

/// Plans qui portent les côtés d'un trou convexe, percé à travers un plan vertical de normale
/// extérieure `out`.
fn through(hole: &[P3], out: P3) -> Vec<Half> {
    let c = middle(hole);
    ring_edges(hole)
        .into_iter()
        .filter(|[a, b]| apart(a, b))
        .map(|[a, b]| {
            let d: P3 = std::array::from_fn(|k| b[k] - a[k]);
            let h = Half::new(cross3(d, out), a);
            if h.over(&c) > 0.0 {
                h.other()
            } else {
                h
            }
        })
        .collect()
}

/// Plans qui portent les côtés d'un solide convexe tendu entre deux contours de mêmes sommets.
fn between(lo: &[P3], hi: &[P3]) -> Vec<Half> {
    let c = middle(&[lo, hi].concat());
    let sides = ring_edges(lo).into_iter().zip(ring_edges(hi));
    sides
        .map(|([a, b], [d, e])| [a, b, e, d])
        .filter(|f| newell(f).iter().any(|v| v.abs() > 1.0))
        .map(|f| {
            let h = Half::new(newell(&f), middle(&f));
            if h.over(&c) > 0.0 {
                h.other()
            } else {
                h
            }
        })
        .collect()
}

/// Repère d'une lucarne : abscisse le long de l'égout, profondeur vers le haut du pan, altitude.
struct Axes {
    o: Point,
    dir: Point,
    inward: Point,
}

impl Axes {
    fn new(d: &plancraft_model::Dormer, e: &OutlineEdge) -> Self {
        let (dir, inward) = e.frame();
        Self {
            o: d.position,
            dir,
            inward,
        }
    }

    fn at(&self, s: f64, u: f64, z: f64) -> P3 {
        [
            self.o[0] + self.dir[0] * s + self.inward[0] * u,
            self.o[1] + self.dir[1] * s + self.inward[1] * u,
            z,
        ]
    }

    fn s(&self, q: &P3) -> f64 {
        (q[0] - self.o[0]) * self.dir[0] + (q[1] - self.o[1]) * self.dir[1]
    }

    fn u(&self, q: &P3) -> f64 {
        (q[0] - self.o[0]) * self.inward[0] + (q[1] - self.o[1]) * self.inward[1]
    }

    /// `s ≤ x`.
    fn left_of(&self, x: f64) -> Half {
        Half::new([self.dir[0], self.dir[1], 0.0], self.at(x, 0.0, 0.0))
    }

    /// `u ≤ x`.
    fn before(&self, x: f64) -> Half {
        Half::new([self.inward[0], self.inward[1], 0.0], self.at(0.0, x, 0.0))
    }

    fn block(&self, [s, u, z]: [[f64; 2]; 3]) -> Body {
        box_faces([s, u, z])
            .iter()
            .map(|f| f.iter().map(|q| self.at(q[0], q[1], q[2])).collect())
            .collect()
    }
}

/// Au-dessus de la sous-face du pan.
fn over_soffit(pan: &Pan) -> Half {
    let [a, b, c] = pan.plane;
    Half::new([a, b, -1.0], [0.0, 0.0, c - pan.vt])
}

/// Enveloppe d'une lucarne dont au moins une paroi est épaisse, avant que les baies du mur ne la
/// percent.
pub(super) struct Shell {
    axes: Axes,
    /// Sous-face du pan.
    soffit: [f64; 3],
    /// Face extérieure et épaisseur du petit toit, un plan par versant.
    roofs: Vec<Half>,
    half: f64,
    top: f64,
    /// Altitude où commence un toit courbe épais, au-dessus de ses jambages : le prolongement de
    /// ses facettes, presque verticales, prendrait la place des joues. Moins l'infini pour un toit à
    /// versants, qui descend jusqu'au côté.
    bed: f64,
    /// Profondeur du fronton qui dépasse le toit, ou 0.
    plate: f64,
    roof: Option<f64>,
    front: Option<f64>,
    cheek: Option<f64>,
    solids: Vec<DormerSolid>,
}

/// Épaisseurs réglées qui ont un sens pour la lucarne : petit toit, façade, joues.
pub fn thicknesses(d: &plancraft_model::Dormer) -> [Option<f64>; 3] {
    let recessed = d.placement == DormerPlacement::Recessed;
    let vent = d.kind == DormerKind::Vent && !recessed;
    let sloped = d.kind == DormerKind::Trapezoid && !recessed;
    [
        d.roof_thickness.filter(|_| !recessed),
        d.front_thickness.filter(|_| !vent),
        d.cheek_thickness.filter(|_| !vent && !sloped),
    ]
}

/// Demi-largeur libre pour une baie de la lucarne `d`, entre ses joues.
pub fn clear_half(d: &plancraft_model::Dormer) -> f64 {
    let [_, _, cheek] = thicknesses(d);
    (foot_half(d) - cheek.unwrap_or(0.0)).min(d.width / 2.0)
}

impl Shell {
    /// `None` si aucune épaisseur n'est réglée : la lucarne garde ses surfaces.
    pub(super) fn new(
        d: &plancraft_model::Dormer,
        g: &DormerGeometry,
        pan: &Pan,
        e: &OutlineEdge,
    ) -> Option<Self> {
        let [roof, front, cheek] = thicknesses(d);
        if roof.is_none() && front.is_none() && cheek.is_none() {
            return None;
        }
        let axes = Axes::new(d, e);
        let mut roofs: Vec<Half> = Vec::new();
        for (_, f) in g.faces.iter().filter(|(k, _)| *k == DormerPart::Roof) {
            let h = Half::new(newell(f), middle(f));
            if roofs.iter().all(|x| dot3(x.n, h.n) < 1.0 - 1e-9) {
                roofs.push(h);
            }
        }
        let faces = g.faces.iter().filter(|(k, _)| *k == DormerPart::Wall);
        let at_front = |f: &&Vec<P3>| f.iter().all(|q| axes.u(q).abs() < 1e-6);
        let facade = faces.clone().map(|(_, f)| f).find(at_front).cloned();
        let plate = if d.kind == DormerKind::Pediment {
            // Profondeur à laquelle commence le toit, derrière le fronton.
            let roofs = g.faces.iter().filter(|(k, _)| *k == DormerPart::Roof);
            let u = roofs.flat_map(|(_, f)| f).map(|q| axes.u(q));
            u.fold(f64::INFINITY, f64::min)
        } else {
            0.0
        };
        let half = foot_half(d);
        let foot = pan.top(d.position);
        let bed = match (d.kind, roof) {
            (DormerKind::Arched | DormerKind::Oculus, Some(t)) => {
                let flat = roofs.iter().map(|h| h.n[2]).fold(1.0, f64::min);
                foot + vault(d).0 - t * flat
            }
            _ => f64::NEG_INFINITY,
        };
        let out = if d.kind == DormerKind::HalfHip {
            d.front_overhang.unwrap_or(FRONT_OVERHANG)
        } else {
            0.0
        };
        let deep = |k: fn(&Axes, &P3) -> f64| {
            let v = g.footprint.iter().map(|q| k(&axes, &[q[0], q[1], 0.0]));
            v.fold(0.0, f64::max)
        };
        let highest = g.faces.iter().flat_map(|(_, f)| f).map(|q| q[2]);
        let highest = highest.fold(foot, f64::max);
        let low = foot - pan.vt - out * pan.slope_deg.to_radians().tan() - 1.0;
        let mut block = axes.block([
            [-half, half],
            [-out, deep(Axes::u) + 1.0],
            [low, highest + 1.0],
        ]);
        // Dans l'emprise percée ; devant la façade, seul le débord du toit continue.
        let ring: Vec<P3> = g.footprint.iter().map(|q| [q[0], q[1], 0.0]).collect();
        let sides = ring_edges(&ring)
            .into_iter()
            .filter(|[a, b]| axes.u(a).abs() > 1e-6 || axes.u(b).abs() > 1e-6)
            .map(|[a, b]| Half::new([b[1] - a[1], a[0] - b[0], 0.0], a));
        for h in std::iter::once(over_soffit(pan)).chain(sides) {
            block = keep(&block, &h)?;
        }
        let mut solids = Vec::new();
        let mut push = |panel: DormerPanel, x: Option<Body>| {
            let [r, f, c] = [roof, front, cheek].map(Option::unwrap_or_default);
            let thickness = match panel {
                DormerPanel::Roof => r,
                DormerPanel::Front => f,
                DormerPanel::Cheek => c,
            };
            solids.extend(x.map(|faces| DormerSolid {
                panel,
                thickness,
                faces,
            }));
        };
        // Fronton : le profil de la façade, plus haut que le toit.
        if let (Some(_), Some(f), true) = (front, &facade, plate > 0.0) {
            let profile = through(f, [-axes.inward[0], -axes.inward[1], 0.0]);
            // Le pied descend jusqu'à la sous-face du pan.
            let sides = profile.into_iter().filter(|h| h.n[2] > -0.5);
            let mut x = keep(&block, &axes.before(plate));
            for h in sides {
                x = x.and_then(|x| keep(&x, &h));
            }
            push(DormerPanel::Front, x);
        }
        for h in &roofs {
            block = keep(&block, h)?;
        }
        // Devant un fronton sans épaisseur, les joues seules continuent sous le toit.
        let mut rests: Vec<Option<Body>> = Vec::new();
        if plate > 0.0 {
            if front.is_none() {
                rests.push(keep(&block, &axes.before(plate)));
            }
            block = keep(&block, &axes.before(plate).other())?;
        }
        let bed_plane = level_at(bed);
        rests.extend(bed.is_finite().then(|| keep(&block, &bed_plane)));
        let mut rest = if bed.is_finite() {
            keep(&block, &bed_plane.other())
        } else {
            Some(block)
        };
        if let Some(t) = roof {
            for h in &roofs {
                let h = h.inner(t);
                push(
                    DormerPanel::Roof,
                    rest.as_ref().and_then(|x| keep(x, &h.other())),
                );
                rest = rest.and_then(|x| keep(&x, &h));
            }
        }
        rests.push(rest.and_then(|x| keep(&x, &axes.before(0.0).other())));
        if let (Some(t), true) = (front, plate == 0.0) {
            let h = axes.before(t);
            for rest in &mut rests {
                push(DormerPanel::Front, rest.as_ref().and_then(|x| keep(x, &h)));
                *rest = rest.take().and_then(|x| keep(&x, &h.other()));
            }
        }
        if let Some(t) = cheek {
            for rest in rests.into_iter().flatten() {
                push(DormerPanel::Cheek, keep(&rest, &axes.left_of(t - half)));
                let h = axes.left_of(half - t).other();
                push(DormerPanel::Cheek, keep(&rest, &h));
            }
        }
        Some(Self {
            roofs,
            half,
            top: foot + d.height,
            bed,
            plate,
            roof,
            front,
            cheek,
            solids,
            axes,
            soffit: [pan.plane[0], pan.plane[1], pan.plane[2] - pan.vt],
        })
    }

    /// Dessous du petit toit épais : plans à ne pas dépasser.
    fn under_roof(&self) -> Vec<Half> {
        let t = self.roof;
        let planes = self.roofs.iter();
        planes.filter_map(|h| t.map(|t| h.inner(t))).collect()
    }

    /// Partie de la face `f` sous le petit toit épais, en morceaux convexes.
    fn below(&self, f: &[P3]) -> Vec<Vec<P3>> {
        let under = self.under_roof();
        let high = |f: Vec<P3>| under.iter().fold(f, |x, h| clip(&x, h));
        if self.bed.is_finite() {
            let bed = level_at(self.bed);
            vec![clip(f, &bed), high(clip(f, &bed.other()))]
        } else {
            vec![high(f.to_vec())]
        }
    }

    /// Arrête le mur prolongé `r` sous le petit toit épais ; rend son contour entier, baies
    /// comprises, en morceaux convexes. Le dessus du mur suit la pente du petit toit dans son
    /// épaisseur.
    pub(super) fn lower(&self, r: &mut WallRise) -> Vec<Gable> {
        let half = |ring: &[P3], [a, b]: Point, c: f64| {
            // `a · t + b · z ≤ c`, comme un demi-plan à gauche d'une droite.
            let l = a.hypot(b).max(1e-12);
            let p = [a * c / (l * l), b * c / (l * l)];
            clip_half(ring, p, [p[0] - b, p[1] + a], true)
        };
        let lower = |f: &WallFrame, ring: &[Point], gap: f64| -> Vec<Vec<Point>> {
            let ring: Vec<P3> = ring.iter().map(|q| [q[0], q[1], 0.0]).collect();
            let mut parts = Vec::new();
            let mut high = ring.clone();
            if self.bed.is_finite() {
                parts.push(half(&ring, [0.0, 1.0], self.bed));
                high = half(&ring, [0.0, -1.0], -self.bed);
            }
            for h in self.under_roof() {
                // Le long du mur, au plus bas de ses deux faces.
                for o in [f.lo, f.hi] {
                    let q = f.at(0.0, o);
                    let along = h.n[0] * f.d[0] + h.n[1] * f.d[1];
                    let c = h.c - gap - h.n[0] * q[0] - h.n[1] * q[1];
                    high = half(&high, [along, h.n[2]], c);
                }
            }
            parts.push(high);
            parts.retain(|x| x.len() >= 3 && plan_area3(x).abs() > 1.0);
            let flat = |x: &Vec<P3>| x.iter().map(|q| [q[0], q[1]]).collect();
            parts.iter().map(flat).collect()
        };
        let Some(first) = r.pieces.first().cloned() else {
            return Vec::new();
        };
        let entire = Gable {
            outline: r.outline.clone(),
            ..first
        };
        if self.roof.is_none() {
            return vec![entire];
        }
        let shaped = |x: &Gable, gap: f64| -> Vec<Gable> {
            self.leaning(x, gap).map_or_else(
                || {
                    let with = |outline| Gable {
                        outline,
                        ..x.clone()
                    };
                    let rings = lower(&x.frame, &x.outline, gap);
                    rings.into_iter().map(with).collect()
                },
                |x| vec![x],
            )
        };
        let whole = shaped(&entire, 0.0);
        r.outline = convex_hull(&lower(&entire.frame, &entire.outline, 0.0).concat());
        let pieces = std::mem::take(&mut r.pieces);
        r.pieces = pieces
            .into_iter()
            .flat_map(|x| shaped(&x, RISE_GAP))
            .collect();
        whole
    }

    /// Morceau de mur `x` arrêté sous le petit toit, dessus coupé suivant la pente dans l'épaisseur du
    /// mur ; `None` sans cette pente, ou si le contour n'a pas les mêmes côtés sur les deux faces.
    fn leaning(&self, x: &Gable, gap: f64) -> Option<Gable> {
        let f = &x.frame;
        // Plans `a · t + b · z + e · o = c`, `o` le long de la normale du mur.
        let planes: Vec<[f64; 4]> = self
            .under_roof()
            .iter()
            .map(|h| {
                let q = f.at(0.0, 0.0);
                [
                    h.n[0] * f.d[0] + h.n[1] * f.d[1],
                    h.n[2],
                    h.n[0] * f.n[0] + h.n[1] * f.n[1],
                    h.c - gap - h.n[0] * q[0] - h.n[1] * q[1],
                ]
            })
            .collect();
        if self.bed.is_finite() || planes.iter().all(|p| p[2].abs() < 1e-9) {
            return None;
        }
        let mid = (f.lo + f.hi) / 2.0;
        let mut ring: Vec<P3> = x.outline.iter().map(|q| [q[0], q[1], 0.0]).collect();
        for [a, b, e, c] in &planes {
            let (c, l) = (c - e * mid, a.hypot(*b).max(1e-12));
            let p = [a * c / (l * l), b * c / (l * l)];
            ring = clip_half(&ring, p, [p[0] - b, p[1] + a], true);
        }
        let mut ring: Vec<Point> = ring.iter().map(|q| [q[0], q[1]]).collect();
        ring.dedup_by(|a, b| (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-6);
        while ring.len() > 1
            && (ring[0][0] - ring[ring.len() - 1][0]).hypot(ring[0][1] - ring[ring.len() - 1][1])
                < 1e-6
        {
            ring.pop();
        }
        let n = ring.len();
        if n < 3 {
            return None;
        }
        // Droite qui porte chaque côté : `[a, b, e]`.
        let line = |k: usize| -> [f64; 3] {
            let (p, q) = (ring[k], ring[(k + 1) % n]);
            let on = |h: &&[f64; 4]| {
                let off = |x: Point| h[0] * x[0] + h[1] * x[1] + h[2] * mid - h[3];
                off(p).abs() < 1e-6 && off(q).abs() < 1e-6
            };
            planes
                .iter()
                .find(on)
                .map_or([q[1] - p[1], p[0] - q[0], 0.0], |h| [h[0], h[1], h[2]])
        };
        let lines: Vec<[f64; 3]> = (0..n).map(line).collect();
        let mut lean = Vec::with_capacity(n);
        for k in 0..n {
            let ([a, b, e], [c, d, g]) = (lines[(k + n - 1) % n], lines[k]);
            let det = a * d - b * c;
            if e == 0.0 && g == 0.0 {
                lean.push([0.0; 2]);
            } else if det.abs() < 1e-6 * a.hypot(b) * c.hypot(d) {
                return None;
            } else {
                lean.push([(b * g - d * e) / det, (c * e - a * g) / det]);
            }
        }
        let at =
            |k: usize, o: f64| -> Point { std::array::from_fn(|i| ring[k][i] + lean[k][i] * o) };
        // Un côté peut naître sur une face, pas s'y retourner de plus que le jeu du mur.
        let turned = |k: usize, o: f64| {
            let (a, b) = (at(k, o), at((k + 1) % n, o));
            let (p, q) = (ring[k], ring[(k + 1) % n]);
            let v = [q[0] - p[0], q[1] - p[1]];
            (b[0] - a[0]) * v[0] + (b[1] - a[1]) * v[1] < -2.0 * RISE_GAP * v[0].hypot(v[1])
        };
        if (0..n).any(|k| turned(k, f.lo - mid) || turned(k, f.hi - mid)) {
            return None;
        }
        Some(Gable {
            outline: (0..n).map(|k| at(k, -mid)).collect(),
            lean,
            ..x.clone()
        })
    }

    /// Donne leur épaisseur aux parois de `g` : solides percés des baies, hors des murs `walls`, et
    /// surfaces qui restent.
    pub(super) fn apply(self, g: &mut DormerGeometry, bays: &[Bay], walls: &[Vec<Half>]) {
        let axes = &self.axes;
        let out = [-axes.inward[0], -axes.inward[1], 0.0];
        self.fit_panes(g);
        let mut holes: Vec<Vec<Half>> = bays
            .iter()
            .map(|b| {
                let q = |s: usize, z: usize| axes.at(b.s[s], 0.0, b.z[z]);
                through(&[q(0, 0), q(1, 0), q(1, 1), q(0, 1)], out)
            })
            .collect();
        if !g.blind {
            let panes = g.faces.iter().filter(|(k, _)| *k == DormerPart::Glass);
            holes.extend(panes.map(|(_, f)| through(f, out)));
        }
        g.skin = Some(self.skin(&g.faces));
        g.under = self.roof.is_some().then(|| {
            // Plan `n · x = c` en altitude ; un versant de toit n'est jamais d'aplomb.
            let planes = self.under_roof().into_iter();
            let up = planes.filter(|h| h.n[2] > 1e-6);
            let mut floors = vec![self.soffit];
            floors.extend(self.bed.is_finite().then_some([0.0, 0.0, self.bed]));
            DormerSoffit {
                planes: up
                    .map(|h| [-h.n[0] / h.n[2], -h.n[1] / h.n[2], h.c / h.n[2]])
                    .collect(),
                floors,
            }
        });
        g.pierced = self.front.is_some();
        g.solids = carve(self.solids, &holes, walls);
    }

    /// Un toit qui descend vers l'intérieur (chien-assis) cacherait le haut du passage percé dans une
    /// façade épaisse : ses plans, tels que la baie `f` doit les respecter pour rester dessous au nu
    /// intérieur aussi.
    fn under_at_back(&self, f: &[P3]) -> Vec<Half> {
        let Some(front) = self.front else {
            return Vec::new();
        };
        let depth = front - f.first().map_or(0.0, |q| self.axes.u(q));
        let inward = self.axes.inward;
        let planes = self.roofs.iter().filter_map(|h| {
            let down = h.n[0] * inward[0] + h.n[1] * inward[1];
            (down > 1e-9).then(|| h.inner(self.roof.unwrap_or(0.0) + down * depth))
        });
        planes.collect()
    }

    /// Baie d'office de la façade, ramenée entière et sans changer de forme entre les joues et sous le
    /// petit toit, quand ils sont épais : aussi grande que possible, jamais plus bas que son appui.
    fn fit_panes(&self, g: &mut DormerGeometry) {
        let mut bounds = self.under_roof();
        if let Some(t) = self.cheek {
            let [a, b] = [self.half - t, t - self.half];
            bounds.push(self.axes.left_of(a));
            bounds.push(self.axes.left_of(b).other());
        }
        for k in 0..g.faces.len() {
            if g.faces[k].0 != DormerPart::Glass {
                continue;
            }
            let f = g.faces[k].1.clone();
            let mut bounds = bounds.clone();
            bounds.extend(self.under_at_back(&f));
            let ([sill, head], n) = (heights(&f), f.len() as f64);
            let axis = f.iter().map(|q| self.axes.s(q)).sum::<f64>() / n;
            let mid = (sill + head) / 2.0;
            let scaled = |r: f64, z: f64| -> Vec<P3> {
                let put = |q: &P3| {
                    let s = axis + (self.axes.s(q) - axis) * r;
                    self.axes.at(s, self.axes.u(q), z + (q[2] - mid) * r)
                };
                f.iter().map(put).collect()
            };
            // Hauteurs du milieu où la baie réduite à `r` tient, de son appui au petit toit.
            let room = |r: f64| -> Option<[f64; 2]> {
                let ring = scaled(r, 0.0);
                let mut z = [sill + (mid - sill) * r, f64::INFINITY];
                for h in &bounds {
                    let over = ring.iter().map(|q| h.over(q)).fold(f64::MIN, f64::max);
                    if h.n[2] > 1e-9 {
                        z[1] = z[1].min(-over / h.n[2]);
                    } else if h.n[2] < -1e-9 {
                        z[0] = z[0].max(over / -h.n[2]);
                    } else if over > 1e-6 {
                        return None;
                    }
                }
                (z[0] <= z[1] + 1e-6).then_some(z)
            };
            if room(1.0).is_some_and(|z| (z[0] - 1e-6..=z[1] + 1e-6).contains(&mid)) {
                continue;
            }
            let (mut a, mut b) = (0.0, 1.0);
            for _ in 0..50 {
                let r = (a + b) / 2.0;
                if room(r).is_some() {
                    a = r;
                } else {
                    b = r;
                }
            }
            g.cramped |= a < LEAST_PANE;
            g.dimmed |= a * a < LEAST_LIGHT;
            let Some([low, high]) = room(a).filter(|_| a > 1e-3) else {
                g.cramped = true;
                continue;
            };
            let pane = scaled(a, mid.min(high).max(low));
            let old = ring_edges(&f);
            g.edges.retain(|x| !old.contains(x));
            g.edges.extend(ring_edges(&pane));
            g.faces[k].1 = pane;
        }
    }

    /// Faces de `faces` dont la paroi reste une surface, arrêtées aux parois épaisses.
    fn skin(&self, faces: &[(DormerPart, Vec<P3>)]) -> Vec<(DormerPart, Vec<P3>)> {
        let axes = &self.axes;
        let mut out = Vec::new();
        for (kind, f) in faces {
            if *kind == DormerPart::Roof {
                if self.roof.is_none() {
                    out.push((*kind, f.clone()));
                }
                continue;
            }
            if *kind != DormerPart::Wall {
                out.push((*kind, f.clone()));
                continue;
            }
            let on_front = f.iter().all(|q| axes.u(q).abs() < 1e-6);
            // Dessus, dos et bouts d'un fronton, au-dessus du toit.
            let on_plate =
                self.plate > 0.0 && !on_front && f.iter().all(|q| q[2] > self.top - 1e-6);
            let on_cheek = !on_plate
                && [-self.half, self.half]
                    .iter()
                    .any(|x| f.iter().all(|q| (axes.s(q) - x).abs() < 1e-6));
            if on_front || on_plate {
                if self.front.is_none() {
                    if self.plate > 0.0 {
                        out.push((*kind, f.clone()));
                    } else {
                        out.extend(self.below(f).into_iter().map(|x| (*kind, x)));
                    }
                }
            } else if on_cheek {
                if self.cheek.is_some() {
                    continue;
                }
                let start = if self.plate > 0.0 {
                    self.plate
                } else {
                    self.front.unwrap_or(0.0)
                };
                let behind = clip(f, &axes.before(start).other());
                out.extend(self.below(&behind).into_iter().map(|x| (*kind, x)));
                if self.plate > 0.0 && self.front.is_none() {
                    out.push((*kind, clip(f, &axes.before(start))));
                }
            } else {
                out.push((*kind, f.clone()));
            }
        }
        out.retain(|(_, f)| f.len() >= 3 && newell(f).iter().any(|v| v.abs() > 1.0));
        out
    }
}

/// Part de sa taille sous laquelle la baie d'office n'a plus la place d'une fenêtre (choix du
/// projet).
const LEAST_PANE: f64 = 0.5;

/// Part de sa surface sous laquelle la baie d'office est signalée (choix du projet).
const LEAST_LIGHT: f64 = 0.5;

/// Bas et haut d'une face.
fn heights(f: &[P3]) -> [f64; 2] {
    f.iter()
        .fold([f64::INFINITY, f64::NEG_INFINITY], |[a, b], q| {
            [a.min(q[2]), b.max(q[2])]
        })
}

/// Solides sans les murs `walls`, et façade percée des trous `holes`.
fn carve(solids: Vec<DormerSolid>, holes: &[Vec<Half>], walls: &[Vec<Half>]) -> Vec<DormerSolid> {
    let mut out = Vec::new();
    for DormerSolid {
        panel,
        thickness,
        faces,
    } in solids
    {
        let mut parts = vec![faces];
        let bored = holes.iter().filter(|_| panel == DormerPanel::Front);
        for x in walls.iter().chain(bored) {
            parts = parts.into_iter().flat_map(|p| minus(p, x)).collect();
        }
        out.extend(parts.into_iter().map(|faces| DormerSolid {
            panel,
            thickness,
            faces,
        }));
    }
    out
}

/// Murs qui tiennent déjà la place d'une paroi : ceux du niveau, sauf s'ils s'arrêtent sous le
/// toit, et ceux prolongés jusqu'à la lucarne.
pub(super) fn occupied(
    p: &Project,
    level: &Level,
    rises: &[(WallRise, Vec<Gable>)],
) -> Vec<Vec<Half>> {
    let free = |w: &&Wall| !level.roof_attachments.iter().any(|x| x.wall_id == w.id);
    let mut out: Vec<Vec<Half>> = level
        .walls
        .iter()
        .filter(free)
        .map(|w| {
            let f = WallFrame::of(w, &p.wall_types);
            let z = [level.elevation, level.elevation + w.height];
            prism(&f.rect(0.0, w.length(), f.lo, f.hi), z)
        })
        .collect();
    for (r, rings) in rises {
        // Une bande par épaisseur, baies comprises.
        let mut bands: Vec<(WallFrame, f64)> = Vec::new();
        for x in &r.pieces {
            let tops = [x.frame.lo, x.frame.hi].map(|o| x.outline_at(o));
            let top = tops.iter().flatten().map(|q| q[1]).fold(r.base, f64::max);
            match bands.iter_mut().find(|(f, _)| f.lo == x.frame.lo) {
                Some((_, z)) => *z = z.max(top),
                None => bands.push((x.frame, top)),
            }
        }
        for (f, top) in bands {
            // Au-delà du jeu qui sépare le mur prolongé des parois.
            let gap = 1.5 * RISE_GAP;
            let faces = [
                level_at(top + gap),
                Half::new([f.n[0], f.n[1], 0.0], flat(&f, 0.0, f.hi)).inner(-gap),
                Half::new([-f.n[0], -f.n[1], 0.0], flat(&f, 0.0, f.lo)).inner(-gap),
            ];
            for x in rings {
                let at = |o: f64| -> Vec<P3> {
                    let ring = x.outline_at(o);
                    let on = |q: &Point| {
                        let x = f.at(q[0], o);
                        [x[0], x[1], q[1]]
                    };
                    ring.iter().map(on).collect()
                };
                let sides = if x.lean.is_empty() {
                    through(&at(f.lo), [f.n[0], f.n[1], 0.0])
                } else {
                    between(&at(f.lo), &at(f.hi))
                };
                let sides = sides.into_iter().map(|h| h.inner(-gap));
                out.push(faces.into_iter().chain(sides).collect());
            }
        }
    }
    out
}

fn flat(f: &WallFrame, t: f64, o: f64) -> P3 {
    let q = f.at(t, o);
    [q[0], q[1], 0.0]
}

/// Donne leur épaisseur aux joues et à la façade d'une terrasse creusée dans le toit (S15.13), hors
/// du creux.
pub(super) fn thicken_recess(
    g: &mut DormerGeometry,
    d: &plancraft_model::Dormer,
    pan: &Pan,
    e: &OutlineEdge,
    walls: &[Vec<Half>],
) {
    let [_, front, cheek] = thicknesses(d);
    let Some(depth) = d.recess.as_ref().map(|r| r.depth) else {
        return;
    };
    if front.is_none() && cheek.is_none() {
        return;
    }
    let axes = Axes::new(d, e);
    let w = d.width / 2.0;
    let floor = g.faces.iter().find(|(k, _)| *k == DormerPart::Floor);
    let Some(floor) = floor.map(|(_, f)| f[0][2]) else {
        return;
    };
    let far = depth + front.unwrap_or(0.0);
    let high = pan.top(d.position) + (far + 1.0) * pan.slope_deg.to_radians().tan();
    let block = |s: [f64; 2], u: [f64; 2]| {
        keep(
            &axes.block([s, u, [floor, high]]),
            &over_soffit(pan).other(),
        )
    };
    let mut solids = Vec::new();
    if let Some(thickness) = front {
        let x = block([-w, w], [depth, far]);
        solids.extend(x.map(|faces| DormerSolid {
            panel: DormerPanel::Front,
            thickness,
            faces,
        }));
    }
    if let Some(t) = cheek {
        for s in [[-w - t, -w], [w, w + t]] {
            solids.extend(block(s, [0.0, far]).map(|faces| DormerSolid {
                panel: DormerPanel::Cheek,
                thickness: t,
                faces,
            }));
        }
    }
    let out = [-axes.inward[0], -axes.inward[1], 0.0];
    let panes = g.faces.iter().filter(|(k, _)| *k == DormerPart::Glass);
    let holes: Vec<Vec<Half>> = panes.map(|(_, f)| through(f, out)).collect();
    let on_front = |f: &[P3]| f.iter().all(|q| (axes.u(q) - depth).abs() < 1e-6);
    let on_cheek = |f: &[P3]| {
        [-w, w].iter().any(|x| {
            f.iter()
                .all(|q| (axes.s(q) - x).abs() < 1e-6 && axes.u(q) < depth + 1e-6)
        })
    };
    let mut skin = Vec::new();
    for (kind, f) in &g.faces {
        let covered = *kind == DormerPart::Wall
            && ((front.is_some() && on_front(f)) || (cheek.is_some() && on_cheek(f)));
        if covered {
            continue;
        }
        // Les tableaux ne servent qu'au-delà de la façade.
        let reveal = *kind == DormerPart::Wall && f.iter().any(|q| axes.u(q) > depth + 1e-6);
        let f = if reveal && front.is_some() {
            clip(f, &axes.before(far).other())
        } else {
            f.clone()
        };
        if f.len() >= 3 && newell(&f).iter().any(|v| v.abs() > 1.0) {
            skin.push((*kind, f));
        }
    }
    g.skin = Some(skin);
    g.solids = carve(solids, &holes, walls);
}
