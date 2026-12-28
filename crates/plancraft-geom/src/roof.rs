//! Toitures (S15.4, S15.1) : pans plans posés sur le contour extérieur des murs d'un niveau, avec
//! débords d'égout et de rive, épaisseur de complexe, pignons, croupes, noues, lucarnes et
//! fenêtres de toit.
//!
//! Seuls les paramètres de la toiture sont enregistrés ([`Roof`]) ; tout est recalculé ici depuis
//! les murs à chaque lecture : la toiture suit les murs extérieurs qui bougent (REQ-11) et la
//! hauteur des pignons reste liée à la toiture, jamais figée dans le mur (REQ-07).
//!
//! Contour : toiture simple (S15.4, sans réglage par côté), le contour extérieur des murs
//! (emprise, [`crate::slabs::footprint`]) est couvert par son **rectangle englobant orienté**
//! d'aire minimale (calipers sur l'enveloppe convexe) ; s'il n'est pas lui-même un rectangle, la
//! toiture est posée sur ce rectangle et signalée simplifiée (S15.4/REQ-08). Seul compte le
//! bâtiment que la toiture couvre ([`crate::building`]) : un muret de jardin ou une annexe détachée
//! n'agrandit pas le toit. Toiture par pans
//! (S15.1, réglages par côté) : le vrai contour, côtés colinéaires fusionnés.
//!
//! Toit d'annexe (S15.15) : il suit le vrai contour des pièces choisies et s'arrête, sans débord, à la
//! face extérieure du mur commun avec le reste du niveau. Toit à une pente : un seul pan, dont le
//! côté bas est le seul égout ; tous les autres côtés sont des pignons.
//!
//! Pans : chaque côté d'égout ou de croupe porte un pan de sa pente, chaque pignon est vertical ;
//! le dessus de la toiture est le **squelette droit pondéré** du contour élargi des débords
//! ([`crate::roof_skeleton`]) : faîtages, arêtiers et noues en découlent, aussi pour un plan en L
//! ou en T. Toiture simple : grands côtés en égout, petits côtés en pignon (deux pans) ou en
//! croupe (quatre pans).
//!
//! Hauteurs : la sous-face des pans passe par la face extérieure des murs à la hauteur de base
//! (par défaut le haut du plus haut mur extérieur) ; le dessus est plus haut de l'épaisseur du
//! complexe mesurée à la verticale, `épaisseur / cos(pente)` (REQ-06). Longueurs en mm (INV-8).

use plancraft_model::{
    CeilingPlane, DormerKind, DormerPlacement, Level, PedimentShape, Project, ProjectId, Roof,
    RoofEdgeKind, RoofFall, RoofShape, RoofWindowOperation, Wall, WallCategory, WallSide,
};

use crate::roof_skeleton::{self as sk, ArcKind, SkelEdge};
use crate::rooms::Region;
use crate::{signed_area, Point, WallFrame};

mod shell;
pub use shell::{clear_half, thicknesses, DormerPanel, DormerSoffit, DormerSolid};

/// Écart relatif d'aire sous lequel le contour est tenu pour le rectangle qui l'englobe.
pub const RECT_TOLERANCE: f64 = 0.005;
/// Angle sous lequel un mur est tenu pour perpendiculaire au faîtage (mur pignon), en degrés.
const GABLE_ANGLE_DEG: f64 = 2.0;
/// Marge, en plus de l'épaisseur du mur, pour reconnaître un mur au bout du rectangle, en mm.
const GABLE_MARGIN: f64 = 50.0;
/// Pignon le plus bas gardé (hauteur au-dessus du mur), en mm.
const MIN_GABLE: f64 = 1.0;

/// Sinus de l'angle entre deux murs prolongés sous lequel ils ne se raccordent pas en onglet.
const MITER_TURN: f64 = 0.3;

/// Point ou vecteur `[x, y, z]` en millimètres.
pub type P3 = [f64; 3];

/// Rectangle orienté : centre, axes unitaires `u` (longueur) et `v` (`u` tourné de 90° à gauche)
/// et demi-côtés.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OrientedRect {
    pub center: Point,
    pub u: Point,
    pub v: Point,
    pub half_u: f64,
    pub half_v: f64,
}

impl OrientedRect {
    /// Point de coordonnées locales `(a, b)`.
    pub fn at(&self, a: f64, b: f64) -> Point {
        [
            self.center[0] + self.u[0] * a + self.v[0] * b,
            self.center[1] + self.u[1] * a + self.v[1] * b,
        ]
    }

    /// Coordonnées locales `(a, b)` d'un point.
    pub fn local(&self, q: Point) -> (f64, f64) {
        let d = [q[0] - self.center[0], q[1] - self.center[1]];
        (
            d[0] * self.u[0] + d[1] * self.u[1],
            d[0] * self.v[0] + d[1] * self.v[1],
        )
    }

    /// Les quatre coins, sens trigonométrique.
    pub fn corners(&self) -> [Point; 4] {
        let (l, w) = (self.half_u, self.half_v);
        [
            self.at(-l, -w),
            self.at(l, -w),
            self.at(l, w),
            self.at(-l, w),
        ]
    }

    pub fn area(&self) -> f64 {
        4.0 * self.half_u * self.half_v
    }

    /// Même rectangle, axes échangés (`u` devient l'ancien `v`).
    fn turned(&self) -> Self {
        Self {
            center: self.center,
            u: self.v,
            v: [-self.u[0], -self.u[1]],
            half_u: self.half_v,
            half_v: self.half_u,
        }
    }
}

/// Enveloppe convexe, sens trigonométrique (chaîne monotone d'Andrew, 1979).
pub fn convex_hull(points: &[Point]) -> Vec<Point> {
    let mut pts: Vec<Point> = points
        .iter()
        .copied()
        .filter(|p| p[0].is_finite() && p[1].is_finite())
        .collect();
    pts.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    pts.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9);
    if pts.len() < 3 {
        return pts;
    }
    let cross = |o: Point, a: Point, b: Point| {
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    };
    let mut hull: Vec<Point> = Vec::with_capacity(2 * pts.len());
    for pass in 0..2 {
        let start = hull.len();
        let iter: Box<dyn Iterator<Item = &Point>> = if pass == 0 {
            Box::new(pts.iter())
        } else {
            Box::new(pts.iter().rev())
        };
        for &p in iter {
            while hull.len() >= start + 2
                && cross(hull[hull.len() - 2], hull[hull.len() - 1], p) <= 1e-9
            {
                hull.pop();
            }
            hull.push(p);
        }
        hull.pop();
    }
    hull
}

/// Rectangle aligné sur la direction `u` (unitaire) qui englobe les points.
fn rect_along(points: &[Point], u: Point) -> OrientedRect {
    let v = [-u[1], u[0]];
    let (mut a0, mut a1, mut b0, mut b1) = (
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
    );
    for q in points {
        let a = q[0] * u[0] + q[1] * u[1];
        let b = q[0] * v[0] + q[1] * v[1];
        a0 = a0.min(a);
        a1 = a1.max(a);
        b0 = b0.min(b);
        b1 = b1.max(b);
    }
    let (am, bm) = ((a0 + a1) / 2.0, (b0 + b1) / 2.0);
    OrientedRect {
        center: [u[0] * am + v[0] * bm, u[1] * am + v[1] * bm],
        u,
        v,
        half_u: (a1 - a0) / 2.0,
        half_v: (b1 - b0) / 2.0,
    }
}

/// Rectangle englobant orienté des points (REQ-08) : `u` suit `direction_deg` s'il est donné,
/// sinon c'est le rectangle d'aire minimale (un de ses côtés porte un côté de l'enveloppe
/// convexe) et `u` suit son plus grand côté (REQ-03). `None` sans trois points non alignés.
pub fn oriented_rect(points: &[Point], direction_deg: Option<f64>) -> Option<OrientedRect> {
    let hull = convex_hull(points);
    if hull.len() < 3 {
        return None;
    }
    if let Some(deg) = direction_deg {
        let r = deg.to_radians();
        return Some(rect_along(&hull, [r.cos(), r.sin()]));
    }
    let mut best: Option<OrientedRect> = None;
    let n = hull.len();
    for k in 0..n {
        let (a, b) = (hull[k], hull[(k + 1) % n]);
        let e = [b[0] - a[0], b[1] - a[1]];
        let l = e[0].hypot(e[1]);
        if l < 1e-9 {
            continue;
        }
        let r = rect_along(&hull, [e[0] / l, e[1] / l]);
        // Aire arrondie au mm² : des côtés d'équerre donnent le même rectangle, le premier gagne.
        if best.is_none_or(|b| r.area() < b.area() - 1.0) {
            best = Some(r);
        }
    }
    let r = best?;
    Some(if r.half_u + 1e-9 < r.half_v {
        r.turned()
    } else {
        r
    })
}

/// Côté du contour de la toiture, réglages résolus (valeurs de la toiture à défaut de réglage).
#[derive(Debug, Clone, PartialEq)]
pub struct OutlineEdge {
    /// Segment sur la face extérieure des murs (contour trigonométrique, intérieur à gauche).
    pub a: Point,
    pub b: Point,
    pub kind: RoofEdgeKind,
    /// Pente du pan, en degrés (sans objet pour un pignon).
    pub slope_deg: f64,
    pub eave_overhang: f64,
    pub verge_overhang: f64,
    /// Avancée réelle du contour de la toiture au-delà de ce côté, en mm.
    pub offset: f64,
    /// Contre la maison (toit d'annexe) : sans débord, rive ni gouttière.
    pub against: bool,
    /// Contre une annexe voisine, sous un autre toit : à l'axe du mur commun, sans débord.
    pub party: bool,
}

impl OutlineEdge {
    pub fn inclined(&self) -> bool {
        self.kind != RoofEdgeKind::Gable
    }

    pub fn length(&self) -> f64 {
        (self.b[0] - self.a[0]).hypot(self.b[1] - self.a[1])
    }

    /// Direction unitaire et normale intérieure.
    pub fn frame(&self) -> (Point, Point) {
        let v = [self.b[0] - self.a[0], self.b[1] - self.a[1]];
        let l = v[0].hypot(v[1]).max(f64::MIN_POSITIVE);
        let d = [v[0] / l, v[1] / l];
        (d, [-d[1], d[0]])
    }
}

/// Morceau du dessus de la toiture : polygone plan convexe trigonométrique vu de dessus, porté par
/// le pan du côté `edge`, et épaisseur du complexe à la verticale.
#[derive(Debug, Clone, PartialEq)]
pub struct RoofFacet {
    pub edge: usize,
    pub pts: Vec<P3>,
    pub vt: f64,
}

impl RoofFacet {
    pub fn plan(&self) -> Vec<Point> {
        self.pts.iter().map(|p| [p[0], p[1]]).collect()
    }
}

/// Pan de toiture : plan du dessus `z = a·x + b·y + c` et ses morceaux (avant percements).
#[derive(Debug, Clone, PartialEq)]
pub struct Pan {
    /// Côté du contour qui porte le pan (identifiant du pan).
    pub edge: usize,
    pub plane: [f64; 3],
    pub slope_deg: f64,
    /// Épaisseur du complexe à la verticale, en mm.
    pub vt: f64,
    pub pieces: Vec<Vec<Point>>,
}

impl Pan {
    /// Altitude du dessus au point `q`.
    pub fn top(&self, q: Point) -> f64 {
        self.plane[0] * q[0] + self.plane[1] * q[1] + self.plane[2]
    }

    /// Direction horizontale unitaire de la plus grande pente, vers le bas.
    pub fn downhill(&self) -> Point {
        let l = self.plane[0].hypot(self.plane[1]);
        if l < 1e-12 {
            [0.0, 0.0]
        } else {
            [-self.plane[0] / l, -self.plane[1] / l]
        }
    }

    /// Aire en plan de la partie du pan couverte par `ring` (convexe, trigonométrique), en mm².
    pub fn covered_area(&self, ring: &[Point]) -> f64 {
        self.pieces
            .iter()
            .map(|x| {
                let mut pts: Vec<P3> = x.iter().map(|q| [q[0], q[1], 0.0]).collect();
                for k in 0..ring.len() {
                    pts = clip_half(&pts, ring[k], ring[(k + 1) % ring.len()], true);
                }
                plan_area3(&pts).abs()
            })
            .sum()
    }

    /// Emprise convexe entièrement sur le pan. Ses sommets ne suffisent pas : large, elle peut
    /// passer par-dessus le creux d'un pan en L ou en U.
    pub fn holds(&self, ring: &[Point]) -> bool {
        let mut r = ring.to_vec();
        if signed_area(&r) < 0.0 {
            r.reverse();
        }
        let n = r.len();
        let around: f64 = (0..n)
            .map(|k| (r[(k + 1) % n][0] - r[k][0]).hypot(r[(k + 1) % n][1] - r[k][1]))
            .sum();
        r.iter().all(|q| self.contains(*q))
            && signed_area(&r) - self.covered_area(&r) <= 2.0 * EDGE_TOLERANCE * around
    }

    /// Point dans un morceau du pan (bord compris, à [`EDGE_TOLERANCE`] près).
    pub fn contains(&self, q: Point) -> bool {
        self.pieces
            .iter()
            .any(|p| sk::within_convex(p, q, EDGE_TOLERANCE))
    }
}

/// Écart, en mm, sous lequel un point est au bord d'un pan : une position est enregistrée au
/// millième, et une maison tournée ajoute son arrondi.
const EDGE_TOLERANCE: f64 = 0.01;

/// Mur pignon prolongé jusqu'au rampant (S15.4/REQ-07) : partie au-dessus du haut du mur.
#[derive(Debug, Clone, PartialEq)]
pub struct Gable {
    pub wall_id: ProjectId,
    /// Repère du mur (faces `lo` et `hi`).
    pub frame: WallFrame,
    /// Contour dans le plan du mur, `[t, z]` : `t` le long du tracé depuis son départ, `z`
    /// altitude absolue ; sens trigonométrique.
    pub outline: Vec<Point>,
    /// Altitude du haut du mur (bas du pignon).
    pub base: f64,
    /// Pente du dessus dans l'épaisseur du mur, le long de sa normale : nulle pour un mur dans le
    /// sens de la pente du toit.
    pub across: f64,
    /// Onglets avec le mur voisin, lui aussi prolongé : au départ puis à l'arrivée, décalages
    /// `[t, z]` du bout sur les faces `lo` et `hi`.
    pub miters: [[[f64; 2]; 2]; 2],
    /// Décalage `[t, z]` de chaque sommet du contour par mm le long de la normale du mur : son
    /// dessus suit alors un petit toit en pente dans l'épaisseur du mur. Vide sans cette pente.
    pub lean: Vec<Point>,
}

impl Gable {
    /// Contour à la distance `o` du tracé, le long de la normale du mur.
    pub fn outline_at(&self, o: f64) -> Vec<Point> {
        let lean = self.lean.iter().copied().chain(std::iter::repeat([0.0; 2]));
        let ring = self.outline.iter().zip(lean);
        ring.map(|(q, v)| [q[0] + v[0] * o, q[1] + v[1] * o])
            .collect()
    }

    /// Étendue du contour le long du tracé.
    fn span(&self) -> [f64; 2] {
        let ts = self.outline.iter().map(|q| q[0]);
        ts.fold([f64::MAX, f64::MIN], |[a, b], t| [a.min(t), b.max(t)])
    }

    /// Emprise en plan, onglets compris.
    pub fn body(&self) -> Vec<Point> {
        let ([t0, t1], f) = (self.span(), &self.frame);
        let at = |t: f64, end: usize, hi: bool| {
            let o = if hi { f.hi } else { f.lo };
            f.at(t + self.miters[end][usize::from(hi)][0], o)
        };
        crate::ccw(vec![
            at(t0, 0, false),
            at(t1, 1, false),
            at(t1, 1, true),
            at(t0, 0, true),
        ])
    }

    /// Point du contour ramené sur la face `hi` (ou `lo`), `[t, z]`.
    fn on_face(&self, q: Point, hi: bool) -> Point {
        let o = if hi { self.frame.hi } else { self.frame.lo };
        if !self.lean.is_empty() {
            let k = self.outline.iter().position(|x| *x == q);
            let [dt, dz] = k.map_or([0.0; 2], |k| self.lean[k]);
            return [q[0] + dt * o, q[1] + dz * o];
        }
        let end = self.span().iter().position(|t| (t - q[0]).abs() < 1e-6);
        let [dt, dz] = end.map_or([0.0; 2], |k| self.miters[k][usize::from(hi)]);
        if q[1] <= self.base + 1e-6 {
            return [q[0] + dt, q[1]];
        }
        [q[0] + dt, (q[1] + dz + self.across * o).max(self.base)]
    }

    /// Altitude du haut du pignon à l'abscisse `t` le long du tracé (bas du pignon hors de son
    /// étendue).
    pub fn top_at(&self, t: f64) -> f64 {
        let n = self.outline.len();
        let mut best = self.base;
        for k in 0..n {
            let (p, q) = (self.outline[k], self.outline[(k + 1) % n]);
            let (lo, hi) = (p[0].min(q[0]), p[0].max(q[0]));
            if t < lo - 1e-9 || t > hi + 1e-9 {
                continue;
            }
            let z = if (q[0] - p[0]).abs() < 1e-9 {
                p[1].max(q[1])
            } else {
                p[1] + (q[1] - p[1]) * (t - p[0]) / (q[0] - p[0])
            };
            best = best.max(z);
        }
        best
    }

    /// Bas et haut du contour à l'abscisse `t` ; `None` hors de son étendue.
    pub fn heights_at(&self, t: f64) -> Option<[f64; 2]> {
        Self::heights(&self.outline, t)
    }

    /// Bas et haut du contour à l'abscisse `t`, à la distance `o` du tracé.
    pub fn heights_on(&self, t: f64, o: f64) -> Option<[f64; 2]> {
        if self.lean.is_empty() {
            return self.heights_at(t);
        }
        let ring = self.outline_at(o);
        let ts = || ring.iter().map(|q| q[0]);
        let (t0, t1) = (ts().fold(f64::MAX, f64::min), ts().fold(f64::MIN, f64::max));
        Self::heights(&ring, t.clamp(t0, t1))
    }

    fn heights(outline: &[Point], t: f64) -> Option<[f64; 2]> {
        let n = outline.len();
        let mut out: Option<[f64; 2]> = None;
        let mut add = |z: f64| {
            out = Some(out.map_or([z, z], |[a, b]| [a.min(z), b.max(z)]));
        };
        for k in 0..n {
            let (p, q) = (outline[k], outline[(k + 1) % n]);
            if t < p[0].min(q[0]) - 1e-9 || t > p[0].max(q[0]) + 1e-9 {
                continue;
            }
            if (q[0] - p[0]).abs() < 1e-9 {
                add(p[1]);
                add(q[1]);
            } else {
                add(p[1] + (q[1] - p[1]) * (t - p[0]) / (q[0] - p[0]));
            }
        }
        out
    }

    /// Faces planes du pignon en 3D (deux faces du mur et chants), sommets dans le sens
    /// trigonométrique vus de l'extérieur du solide.
    pub fn faces(&self) -> Vec<Vec<P3>> {
        let f = &self.frame;
        let pt = |q: Point, hi: bool| {
            let [t, z] = self.on_face(q, hi);
            let q = f.at(t, if hi { f.hi } else { f.lo });
            [q[0], q[1], z]
        };
        // Le contour (t, z) est trigonométrique vu depuis la face `lo` (normale −n) : la face
        // `hi` (normale n) le prend à rebours.
        let lo: Vec<P3> = self.outline.iter().map(|q| pt(*q, false)).collect();
        let mut hi: Vec<P3> = self.outline.iter().map(|q| pt(*q, true)).collect();
        hi.reverse();
        let mut out = vec![hi, lo];
        let n = self.outline.len();
        for k in 0..n {
            let (a, b) = (self.outline[k], self.outline[(k + 1) % n]);
            out.push(vec![pt(a, true), pt(b, true), pt(b, false), pt(a, false)]);
        }
        out
    }
}

/// Jeu, en mm, entre un mur prolongé et le toit ou les jouées de sa lucarne : leurs faces ne se
/// confondent pas.
const RISE_GAP: f64 = 1.0;

/// Mur de façade prolongé jusqu'à une lucarne pendante (S15.6/REQ-03), sur la largeur de
/// celle-ci : partie au-dessus du haut du mur, calculée comme un pignon.
#[derive(Debug, Clone, PartialEq)]
pub struct WallRise {
    pub wall_id: ProjectId,
    pub dormer_id: ProjectId,
    /// Face extérieure du mur.
    pub side: WallSide,
    /// Altitude du haut du mur (bas du prolongement).
    pub base: f64,
    /// Altitude du pan au nu du mur : pied de la lucarne.
    pub foot: f64,
    /// Contour `[t, z]` dans le plan du mur, baies comprises (voir [`Gable::outline`]).
    pub outline: Vec<Point>,
    /// Morceaux convexes autour des baies.
    pub pieces: Vec<Gable>,
}

impl WallRise {
    /// Étendue le long du tracé du mur.
    pub fn span(&self) -> [f64; 2] {
        self.outline
            .iter()
            .fold([f64::INFINITY, f64::NEG_INFINITY], |s, q| {
                [s[0].min(q[0]), s[1].max(q[0])]
            })
    }

    /// Face extérieure de chaque morceau, vue de dehors.
    fn outside(&self) -> impl Iterator<Item = Vec<P3>> + '_ {
        self.pieces.iter().map(|x| {
            let o = x.frame.face(self.side);
            let on = |[t, z]: &Point| {
                let q = x.frame.at(*t, o);
                [q[0], q[1], *z]
            };
            let mut ring: Vec<P3> = x.outline_at(o).iter().map(on).collect();
            let (n, w) = (newell(&ring), x.frame.n);
            let out = if self.side == WallSide::Left {
                1.0
            } else {
                -1.0
            };
            if (n[0] * w[0] + n[1] * w[1]) * out < 0.0 {
                ring.reverse();
            }
            ring
        })
    }

    /// Altitude jusqu'où une baie d'étendue `span` peut monter ; `None` si elle déborde du
    /// prolongement.
    pub fn top_over(&self, span: [f64; 2]) -> Option<f64> {
        let [a, b] = self.span();
        if span[0] < a - 1e-6 || span[1] > b + 1e-6 {
            return None;
        }
        // Contour convexe : le plus bas de son haut est à un bout de l'étendue.
        let top = |t: f64| {
            let n = self.outline.len();
            (0..n)
                .filter_map(|k| {
                    let (p, q) = (self.outline[k], self.outline[(k + 1) % n]);
                    let (lo, hi) = (p[0].min(q[0]), p[0].max(q[0]));
                    (hi - lo > 1e-9 && t >= lo - 1e-9 && t <= hi + 1e-9)
                        .then(|| p[1] + (q[1] - p[1]) * (t - p[0]) / (q[0] - p[0]))
                })
                .fold(f64::NEG_INFINITY, f64::max)
        };
        Some(top(span[0].max(a)).min(top(span[1].min(b))))
    }
}

/// Nature d'une face de lucarne.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DormerPart {
    /// Façade et jouées.
    Wall,
    /// Toit de la lucarne.
    Roof,
    /// Vitrage de la façade.
    Glass,
    /// Cadre du vitrage, dans les volumes seulement ([`DormerGeometry::volumes`]).
    Frame,
    /// Sol d'une terrasse rentrante (S15.13).
    Floor,
    /// Garde-corps d'une terrasse rentrante.
    Rail,
}

/// Lucarne calculée : faces planes convexes (sens trigonométrique vu de l'extérieur) et emprise
/// percée dans le pan.
#[derive(Debug, Clone, PartialEq)]
pub struct DormerGeometry {
    pub id: ProjectId,
    /// Un mur monte derrière le vitrage : en volume, la menuiserie est posée devant la façade.
    pub blind: bool,
    /// Côté qui porte le pan percé.
    pub plane: usize,
    pub faces: Vec<(DormerPart, Vec<P3>)>,
    /// Arêtes vraies des faces, sans les joints entre morceaux d'une façade percée.
    pub edges: Vec<[P3; 2]>,
    /// Joints entre facettes d'une même surface, absents de `edges`.
    pub joints: Vec<[P3; 2]>,
    /// Faîtage et arêtiers du toit de la lucarne.
    pub lines: Vec<(sk::ArcKind, [P3; 2])>,
    /// Traits en plan de plus que l'emprise et les arêtes du toit : débord devant la façade,
    /// garde-corps et baie d'une terrasse.
    pub symbol: Vec<Vec<Point>>,
    /// Emprise en plan (convexe, trigonométrique).
    pub footprint: Vec<Point>,
    /// Percements du pan en plus de l'emprise, de l'égout au mur : une baie du mur traverse le pan
    /// et l'interrompt (contours convexes, trigonométriques, disjoints).
    pub notches: Vec<Vec<Point>>,
    /// Tronçons de l'égout interrompus par une baie du mur, au nu de la lucarne : aussi sans
    /// percement de plus, quand la lucarne est posée au bord de l'égout.
    pub crossings: Vec<[Point; 2]>,
    /// Faces extérieures des murs prolongés jusqu'à la lucarne (convexes) : en volume, sa façade ne
    /// les double pas.
    pub masonry: Vec<Vec<P3>>,
    /// Parois dont l'épaisseur est réglée (#761), baies percées, en morceaux convexes qui se
    /// touchent sans se recouvrir ; vide si aucune ne l'est.
    pub solids: Vec<DormerSolid>,
    /// Avec des parois épaisses, ce qui reste de `faces` : les parois sans épaisseur et le vitrage.
    skin: Option<Vec<(DormerPart, Vec<P3>)>>,
    /// Dessous d'un petit toit épais ; `None` s'il est une surface.
    pub under: Option<DormerSoffit>,
    /// Les parois épaisses remplissent la lucarne : façade aussi épaisse que la lucarne est profonde,
    /// ou baie d'office réduite à moins de la moitié de sa taille.
    pub cramped: bool,
    /// La baie d'office a perdu plus de la moitié de sa surface entre les parois épaisses.
    pub dimmed: bool,
    /// La façade est un solide : la menuiserie est posée dans son percement.
    pierced: bool,
}

impl DormerGeometry {
    /// Profondeur de la lucarne `d` le long de ses joues, depuis sa façade, sur le pan du côté `e`.
    fn side_depth(&self, d: &plancraft_model::Dormer, e: &OutlineEdge) -> f64 {
        let (dir, inward) = e.frame();
        let along =
            |q: &Point, v: Point| (q[0] - d.position[0]) * v[0] + (q[1] - d.position[1]) * v[1];
        let ring: Vec<Point> = self
            .footprint
            .iter()
            .map(|q| [along(q, dir), along(q, inward)])
            .collect();
        // Fond de l'emprise au droit de chaque joue.
        let deep = |s: f64| {
            (0..ring.len())
                .filter_map(|k| {
                    let (p, q) = (ring[k], ring[(k + 1) % ring.len()]);
                    let t = (s - p[0]) / (q[0] - p[0]);
                    (0.0..=1.0).contains(&t).then(|| p[1] + (q[1] - p[1]) * t)
                })
                .fold(0.0, f64::max)
        };
        let half = d.width / 2.0 - 0.01;
        deep(half).min(deep(-half))
    }

    /// Faces de la lucarne en volume : le vitrage, posé à plat devant la façade dans `faces`,
    /// devient une baie percée avec ses tableaux, un cadre et une vitre épaisse. Aucune face n'en
    /// recouvre une autre.
    pub fn volumes(&self) -> Vec<(DormerPart, Vec<P3>)> {
        let mut faces = self.surfaces();
        for x in &self.solids {
            let part = match x.panel {
                DormerPanel::Roof => DormerPart::Roof,
                DormerPanel::Front | DormerPanel::Cheek => DormerPart::Wall,
            };
            faces.extend(x.faces.iter().map(|f| (part, f.clone())));
        }
        faces
    }

    /// Faces de [`Self::volumes`] sans celles des parois épaisses.
    pub fn surfaces(&self) -> Vec<(DormerPart, Vec<P3>)> {
        let (panes, mut faces): (Vec<_>, Vec<_>) = self
            .skin
            .as_ref()
            .unwrap_or(&self.faces)
            .iter()
            .cloned()
            .partition(|(k, _)| *k == DormerPart::Glass);
        for (_, pane) in panes {
            glaze(&mut faces, &pane, self.blind, self.pierced);
        }
        for face in &self.masonry {
            uncover(&mut faces, face);
        }
        faces
    }
}

/// Écart, en mm, entre la façade d'une lucarne et son vitrage dessiné devant elle.
const PANE_GAP: f64 = 2.0;

/// Vrai si un mur du niveau passe derrière le vitrage de la lucarne : assez haut par lui-même, ou
/// prolongé jusqu'à elle (`hung`). Un mur attaché à la toiture s'arrête sous le pan.
fn wall_behind(p: &Project, level: &Level, g: &DormerGeometry, hung: bool) -> bool {
    let panes = g.faces.iter().filter(|(k, _)| *k == DormerPart::Glass);
    panes.into_iter().any(|(_, pane)| {
        let n = newell(pane);
        let l = n[0].hypot(n[1]).max(1e-9);
        let low = pane.iter().map(|q| q[2]).fold(f64::INFINITY, f64::min);
        let by_t = |a: &&P3, b: &&P3| {
            let t = |q: &P3| q[1] * n[0] - q[0] * n[1];
            t(a).total_cmp(&t(b))
        };
        let (Some(a), Some(b)) = (pane.iter().min_by(by_t), pane.iter().max_by(by_t)) else {
            return false;
        };
        let deep = DORMER_REVEAL + DORMER_FRAME_DEPTH;
        let back = |q: &P3| [q[0] - n[0] / l * deep, q[1] - n[1] / l * deep];
        let zone = [[a[0], a[1]], [b[0], b[1]], back(b), back(a)];
        level.walls.iter().any(|w| {
            let own = level.elevation + w.height > low
                && !level.roof_attachments.iter().any(|x| x.wall_id == w.id);
            if w.category != WallCategory::Wall || !(own || hung) {
                return false;
            }
            let (f, len) = (WallFrame::of(w, &p.wall_types), w.length());
            let band = [
                f.at(0.0, f.lo),
                f.at(len, f.lo),
                f.at(len, f.hi),
                f.at(0.0, f.hi),
            ];
            footprints_overlap(&zone, &band)
        })
    })
}

/// Retire des façades de `faces` ce que cache la face verticale `wall`, dans le même plan à un
/// millimètre près.
fn uncover(faces: &mut Vec<(DormerPart, Vec<P3>)>, wall: &[P3]) {
    let n = newell(wall);
    let l = n[0].hypot(n[1]);
    if l < 1.0 {
        return;
    }
    let (n, o) = ([n[0] / l, n[1] / l], wall[0]);
    // Abscisse vers la droite, vue de l'extérieur, altitude et profondeur.
    let flat = |q: &P3| {
        let v = [q[0] - o[0], q[1] - o[1]];
        [v[1] * n[0] - v[0] * n[1], q[2], v[0] * n[0] + v[1] * n[1]]
    };
    let hole: Vec<Point> = wall.iter().map(flat).map(|q| [q[0], q[1]]).collect();
    let mut out = Vec::with_capacity(faces.len());
    for (kind, f) in faces.drain(..) {
        let local: Vec<P3> = f.iter().map(flat).collect();
        if kind != DormerPart::Wall || local.iter().any(|q| q[2].abs() > 1.0) {
            out.push((kind, f));
            continue;
        }
        let u = local[0][2];
        let flat: Vec<P3> = local.iter().map(|q| [q[0], q[1], 0.0]).collect();
        out.extend(subtract_convex(&flat, &hole).into_iter().map(|x| {
            let back = |q: &P3| {
                [
                    o[0] - n[1] * q[0] + n[0] * u,
                    o[1] + n[0] * q[0] + n[1] * u,
                    q[1],
                ]
            };
            (kind, x.iter().map(back).collect())
        }));
    }
    *faces = out;
}

/// Ajoute à `faces` la menuiserie du vitrage vertical `pane`, vu de l'extérieur, et perce la façade
/// qu'il touche. Devant un mur plein (`blind`), rien n'est percé et la menuiserie est en saillie.
/// Une façade épaisse est déjà percée (`pierced`), tableaux compris.
fn glaze(faces: &mut Vec<(DormerPart, Vec<P3>)>, pane: &[P3], blind: bool, pierced: bool) {
    let n = newell(pane);
    let l = n[0].hypot(n[1]);
    if l < 1.0 {
        return;
    }
    let n = [n[0] / l, n[1] / l];
    // Repère de la façade vue de l'extérieur : abscisse vers la droite, altitude et profondeur.
    let o = pane[0];
    let flat = |q: &P3| {
        let v = [q[0] - o[0], q[1] - o[1]];
        [v[1] * n[0] - v[0] * n[1], q[2], -v[0] * n[0] - v[1] * n[1]]
    };
    let at = |q: Point, u: f64| {
        [
            o[0] - n[1] * q[0] - n[0] * u,
            o[1] + n[0] * q[0] - n[1] * u,
            q[1],
        ]
    };
    let hole: Vec<Point> = pane.iter().map(flat).map(|q| [q[0], q[1]]).collect();
    let span = |k: usize| {
        let v = hole.iter().map(|q| q[k]);
        v.clone().fold(f64::NEG_INFINITY, f64::max) - v.fold(f64::INFINITY, f64::min)
    };
    let member = WINDOW_FRAME.min(span(0) / 8.0).min(span(1) / 8.0);
    // Façade au droit du vitrage : percée, le cadre est en retrait.
    let mut front = None;
    let mut out = Vec::with_capacity(faces.len());
    for (kind, f) in faces.drain(..) {
        let local: Vec<P3> = f.iter().map(flat).collect();
        if blind || kind != DormerPart::Wall || local.iter().any(|q| q[2].abs() > 3.0) {
            out.push((kind, f));
            continue;
        }
        let u = local[0][2];
        let flat: Vec<P3> = local.iter().map(|q| [q[0], q[1], 0.0]).collect();
        let kept = subtract_convex(&flat, &hole);
        let area: f64 = kept.iter().map(|x| plan_area3(x)).sum();
        if (area - plan_area3(&flat)).abs() < 1.0 {
            out.push((kind, f));
            continue;
        }
        front = Some(u);
        for x in kept {
            out.push((kind, x.iter().map(|q| at([q[0], q[1]], u)).collect()));
        }
    }
    *faces = out;
    // Bandes le long d'un contour, tournées vers son intérieur.
    let band = |ring: &[Point], u: [f64; 2]| -> Vec<Vec<P3>> {
        (0..ring.len())
            .map(|k| {
                let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
                vec![at(a, u[0]), at(b, u[0]), at(b, u[1]), at(a, u[1])]
            })
            .collect()
    };
    let reversed = |f: Vec<P3>| -> Vec<P3> { f.into_iter().rev().collect() };
    // En saillie, le dos du cadre reste juste devant la façade.
    let u0 = match front {
        Some(u) => u + DORMER_REVEAL,
        None if blind => -DORMER_FRAME_DEPTH,
        None if pierced => PANE_GAP + DORMER_REVEAL,
        None => 0.0,
    };
    let u1 = u0 + DORMER_FRAME_DEPTH;
    if let Some(u) = front {
        faces.extend(
            band(&hole, [u, u0])
                .into_iter()
                .map(|f| (DormerPart::Wall, f)),
        );
    }
    let inner = inset(&hole, member);
    let mut frame = band(&inner, [u0, u1]);
    frame.extend(band(&hole, [u0, u1]).into_iter().map(reversed));
    for k in 0..hole.len() {
        let j = (k + 1) % hole.len();
        let ring = [hole[k], hole[j], inner[j], inner[k]];
        frame.push(ring.map(|q| at(q, u0)).to_vec());
        frame.push(reversed(ring.map(|q| at(q, u1)).to_vec()));
    }
    faces.extend(frame.into_iter().map(|f| (DormerPart::Frame, f)));
    let mid = (u0 + u1) / 2.0;
    let glass = |u: f64| inner.iter().map(|q| at(*q, u)).collect::<Vec<P3>>();
    faces.push((DormerPart::Glass, glass(mid - WINDOW_GLASS / 2.0)));
    faces.push((DormerPart::Glass, reversed(glass(mid + WINDOW_GLASS / 2.0))));
}

/// Contour convexe trigonométrique, chaque côté reculé de `m` vers l'intérieur.
fn inset(ring: &[Point], m: f64) -> Vec<Point> {
    let n = ring.len();
    let unit = |k: usize| {
        let (a, b) = (ring[k], ring[(k + 1) % n]);
        let l = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-9);
        [(b[0] - a[0]) / l, (b[1] - a[1]) / l]
    };
    (0..n)
        .map(|k| {
            let (u, v) = (unit((k + n - 1) % n), unit(k));
            // Sommet sur la bissectrice, à la distance `m` des deux côtés.
            let t = m / (1.0 + u[0] * v[0] + u[1] * v[1]).max(1e-9);
            [
                ring[k][0] - (u[1] + v[1]) * t,
                ring[k][1] + (u[0] + v[0]) * t,
            ]
        })
        .collect()
}

impl DormerGeometry {
    /// À cheval sur l'égout, qu'elle interrompt.
    pub fn breaks_eave(&self) -> bool {
        !self.crossings.is_empty()
    }

    /// Percements du pan : l'emprise, puis les passages jusqu'à l'égout.
    pub fn openings(&self) -> impl Iterator<Item = &Vec<Point>> {
        std::iter::once(&self.footprint).chain(&self.notches)
    }
}

/// Fenêtre de toit calculée : contour sur le dessus du pan et emprise percée.
#[derive(Debug, Clone, PartialEq)]
pub struct WindowGeometry {
    pub id: ProjectId,
    /// Côté qui porte le pan percé.
    pub plane: usize,
    /// Contour extérieur du châssis fermé, sur le dessus du pan (trigonométrique vu de dessus).
    pub outline: Vec<P3>,
    pub footprint: Vec<Point>,
    pub operation: RoofWindowOperation,
    /// Travées d'une verrière ; 1 pour une autre fenêtre.
    pub bays: u32,
    /// Angle d'ouverture dessiné, en degrés ; absent : fermée.
    pub open_deg: Option<f64>,
    /// Faces du cadre, de l'ouvrant (absent d'une fenêtre fixe) et du vitrage, sommets dans le
    /// sens trigonométrique vus de l'extérieur du solide ; l'ouvrant et son vitrage sont tournés
    /// de l'angle d'ouverture (S15.8/REQ-04, REQ-05).
    pub faces: Vec<(WindowPart, Vec<P3>)>,
    /// Traits du dessin : tour du cadre et tour du vitrage.
    pub edges: Vec<[P3; 2]>,
}

/// Pièce d'une fenêtre de toit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowPart {
    /// Cadre fixé au toit.
    Frame,
    /// Cadre mobile qui porte le vitrage.
    Sash,
    Glass,
}

impl WindowGeometry {
    /// Symbole en plan, en plus du contour (S15.8/REQ-07) : l'axe à mi-hauteur pour une rotation ;
    /// deux traits des coins hauts, où est l'axe, au milieu du bas pour une projection ; les
    /// montants d'une verrière ; la traverse d'une fenêtre balcon et sa partie haute à projection.
    pub fn symbol(&self) -> Vec<[Point; 2]> {
        let along =
            |a: Point, b: Point, t: f64| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        let mid = |a: Point, b: Point| along(a, b, 0.5);
        // Bas gauche, bas droit, haut droit, haut gauche.
        let q = |k: usize| [self.outline[k][0], self.outline[k][1]];
        match self.operation {
            RoofWindowOperation::Fixed => Vec::new(),
            RoofWindowOperation::Pivot => vec![[mid(q(0), q(3)), mid(q(1), q(2))]],
            RoofWindowOperation::TopHung => {
                let low = mid(q(0), q(1));
                vec![[q(3), low], [q(2), low]]
            }
            RoofWindowOperation::GlazedRoof => (1..self.bays)
                .map(|k| {
                    let t = f64::from(k) / f64::from(self.bays);
                    [along(q(0), q(1), t), along(q(3), q(2), t)]
                })
                .collect(),
            RoofWindowOperation::Balcony => {
                let t = BALCONY_LOWER;
                let bar = [along(q(0), q(3), t), along(q(1), q(2), t)];
                let low = mid(bar[0], bar[1]);
                vec![bar, [q(3), low], [q(2), low]]
            }
        }
    }
}

/// Toiture calculée.
#[derive(Debug, Clone, PartialEq)]
pub struct RoofGeometry {
    pub roof_id: ProjectId,
    pub level_id: ProjectId,
    /// Rectangle englobant orienté du contour des murs (faces extérieures, sans les débords).
    pub rect: OrientedRect,
    /// Contour porteur : rectangle (toiture simple) ou vrai contour (toiture par pans).
    pub outline: Vec<OutlineEdge>,
    /// La toiture suit le vrai contour (réglages par côté).
    pub follows_outline: bool,
    /// Pans, un par côté incliné qui porte du toit, dans l'ordre des côtés.
    pub pans: Vec<Pan>,
    /// Dessus de la toiture, sans les percements.
    pub surface: Vec<RoofFacet>,
    /// Dessus de la toiture percé des lucarnes et fenêtres de toit.
    pub facets: Vec<RoofFacet>,
    /// Faîtages, arêtiers, noues, rives et égouts, sur le dessus.
    pub lines: Vec<sk::Arc>,
    /// Épaisseur du complexe à la verticale à la pente de la toiture, en mm.
    pub vertical_thickness: f64,
    /// Altitude de la sous-face au droit de la face extérieure des murs.
    pub eave_z: f64,
    /// Faîtage principal (le plus haut, puis le plus long ; un point pour une pyramide).
    pub ridge: [P3; 2],
    /// Pente de la toiture, en degrés.
    pub pitch_deg: f64,
    /// Contour non rectangulaire couvert par son rectangle englobant (S15.4/REQ-08).
    pub simplified: bool,
    /// Maison ouverte : ses murs ne se referment pas (#726) ; la toiture reste en place.
    pub open: bool,
    pub gables: Vec<Gable>,
    /// Pan bas prolongé sous le débord de rive d'un corps plus haut, jusqu'à son mur (#662) ; hors
    /// des morceaux du dessus.
    pub tucked: Vec<RoofFacet>,
    /// Fermetures des marches entre pans voisins (#661, #662).
    pub flanks: Vec<Flank>,
    pub dormers: Vec<DormerGeometry>,
    /// Murs prolongés jusqu'à leur lucarne pendante (S15.6).
    pub rises: Vec<WallRise>,
    pub windows: Vec<WindowGeometry>,
}

/// Toiture impossible à calculer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoofError {
    /// Aucun mur extérieur (hors cloisons) sur le niveau, ou contour dégénéré.
    NoExteriorWalls,
}

impl RoofGeometry {
    /// Face extérieure d'un mur pignon : du côté opposé à la maison, d'après le côté de rive le plus
    /// proche. `None` si aucune rive ne longe le mur.
    pub fn outer_side(&self, gable: &Gable) -> Option<WallSide> {
        let f = &gable.frame;
        let t = gable.outline.iter().map(|q| q[0]);
        let (lo, hi) = t.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), t| {
            (a.min(t), b.max(t))
        });
        let mid = f.at((lo + hi) / 2.0, (f.lo + f.hi) / 2.0);
        let edges = self.outline.iter().filter(|e| !e.inclined());
        let near = edges.filter_map(|e| {
            let (ed, en) = e.frame();
            let along = crate::dot(ed, f.n).abs() <= GABLE_ANGLE_DEG.to_radians().sin();
            let len = crate::dot(crate::sub(e.b, e.a), ed);
            let v = crate::sub(mid, e.a);
            let t = crate::dot(v, ed);
            let off = crate::dot(v, en).abs().max(-t).max(t - len);
            along.then_some((off, crate::dot(f.n, en) > 0.0))
        });
        // La normale du mur va vers sa gauche, celle du côté vers la maison.
        let (_, inward) = near.min_by(|x, y| x.0.total_cmp(&y.0))?;
        Some(match inward {
            true => WallSide::Right,
            false => WallSide::Left,
        })
    }

    /// Altitude du dessus de la toiture au point `q` ; `None` hors de la toiture.
    pub fn top_at(&self, q: Point) -> Option<f64> {
        top_of(&self.surface, q).map(|(z, _)| z)
    }

    /// Altitude de la sous-face au point `q`.
    pub fn underside_at(&self, q: Point) -> Option<f64> {
        top_of(&self.surface, q).map(|(z, vt)| z - vt)
    }

    /// Longueurs continues de chaque égout, en mm, dans l'ordre : une lucarne qui atteint l'égout
    /// l'interrompt.
    pub fn eave_runs(&self) -> Vec<Vec<f64>> {
        let mut out = Vec::new();
        for l in self.lines.iter().filter(|l| l.kind == sk::ArcKind::Eave) {
            let len = (l.b[0] - l.a[0]).hypot(l.b[1] - l.a[1]);
            let mut kept = vec![[0.0, 1.0]];
            for d in &self.dormers {
                // Sondage à 1 mm du bord, côté pan.
                let (_, n) = self.outline[d.plane].frame();
                let on = |q: P3| [q[0] + n[0], q[1] + n[1]];
                for ring in d.openings() {
                    if let Some([t0, t1]) = clip_segment_convex(on(l.a), on(l.b), ring) {
                        kept = crate::framing::cut(&kept, t0, t1);
                    }
                }
            }
            let runs = kept.iter().map(|[a, b]| (b - a) * len);
            out.push(runs.filter(|x| *x > 1.0).collect());
        }
        out
    }

    /// Ouvertures des murs de la maison que cache, même en partie, le haut d'un toit d'annexe (S15.15) :
    /// une fenêtre du même niveau ou d'un niveau plus haut dont la baie passe derrière la couverture.
    pub fn hidden_openings(&self, p: &Project, level: &Level) -> Vec<HiddenOpening> {
        let joints = self
            .lines
            .iter()
            .filter(|l| matches!(l.kind, ArcKind::Abutment | ArcKind::AbutmentEave) && l.a != l.b);
        let joints: Vec<&sk::Arc> = joints.collect();
        let mut out: Vec<HiddenOpening> = Vec::new();
        for l in p.levels.iter().filter(|l| l.elevation >= level.elevation) {
            for (w, o) in l
                .walls
                .iter()
                .flat_map(|w| w.openings.iter().map(move |o| (w, o)))
            {
                let f = WallFrame::of(w, &p.wall_types);
                let bay = o.span().map(|t| f.at(t, 0.0));
                let bottom = l.elevation + o.sill;
                let top = bottom + o.height;
                let behind = joints.iter().any(|j| {
                    let (a, b) = ([j.a[0], j.a[1]], [j.b[0], j.b[1]]);
                    let d = crate::wall_edit::direction(a, b);
                    let len = crate::dist(a, b);
                    let away =
                        |o: f64| crate::dot(crate::sub(f.at(0.0, o), a), [-d[1], d[0]]).abs();
                    if (d[0] * f.d[1] - d[1] * f.d[0]).abs() > GABLE_ANGLE_DEG.to_radians().sin()
                        || away(f.lo).min(away(f.hi)) > SETBACK
                    {
                        return false;
                    }
                    let t = bay.map(|q| crate::dot(crate::sub(q, a), d));
                    let (t0, t1) = (t[0].min(t[1]).max(0.0), t[0].max(t[1]).min(len));
                    if t1 - t0 <= 1.0 {
                        return false;
                    }
                    let at = |t: f64| j.a[2] + (j.b[2] - j.a[2]) * t / len;
                    let (low, high) = (at(t0).min(at(t1)), at(t0).max(at(t1)));
                    // Une porte vers l'annexe passe sous le toit.
                    let inside = l.id == level.id && top <= low - self.vertical_thickness + 1.0;
                    bottom < high - 1.0 && !inside
                });
                if behind && !out.iter().any(|x| x.opening_id == o.id) {
                    out.push(HiddenOpening {
                        opening_id: o.id,
                        wall_id: w.id,
                        level_id: l.id,
                    });
                }
            }
        }
        out
    }

    /// Vrai si l'eau du toit arrive contre le mur de la maison (S15.15).
    pub fn drains_to_house(&self) -> bool {
        (self.lines.iter()).any(|l| l.kind == ArcKind::AbutmentEave)
    }

    /// Bords du toit d'une lucarne (#728) : noues le long du pan qui la porte, égouts au bas de ses
    /// pans, rives ailleurs (pignon, bord haut d'un chien-assis). Le faîtage et les arêtiers sont
    /// dans [`DormerGeometry::lines`].
    pub fn dormer_borders(&self, d: &DormerGeometry) -> Vec<(sk::ArcKind, [P3; 2])> {
        const EPS: f64 = 0.5;
        let faces: Vec<&Vec<P3>> = (d.faces.iter())
            .filter(|(k, _)| *k == DormerPart::Roof)
            .map(|(_, f)| f)
            .collect();
        let sides = |f: &'_ Vec<P3>| -> Vec<[P3; 2]> {
            let n = f.len();
            (0..n).map(|k| [f[k], f[(k + 1) % n]]).collect()
        };
        let sub = |a: P3, b: P3| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
        let dot = |a: P3, b: P3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let pan = self.pan(d.plane);
        let on_pan = |q: &P3| pan.is_some_and(|p| (p.top([q[0], q[1]]) - q[2]).abs() < EPS);
        let mut out = Vec::new();
        for (i, f) in faces.iter().enumerate() {
            // Normale unitaire du pan, vers l'extérieur.
            let mut n = [0.0; 3];
            for [a, b] in sides(f) {
                n[0] += a[1] * b[2] - a[2] * b[1];
                n[1] += a[2] * b[0] - a[0] * b[2];
                n[2] += a[0] * b[1] - a[1] * b[0];
            }
            let n = n.map(|x| x / dot(n, n).sqrt().max(f64::MIN_POSITIVE));
            for [a, b] in sides(f) {
                let v = sub(b, a);
                let len = dot(v, v).sqrt();
                if len < EPS {
                    continue;
                }
                // Parts du côté qu'aucun autre pan de la lucarne ne prolonge.
                let mut free = vec![[0.0, 1.0]];
                for other in (faces.iter().enumerate()).filter(|(j, _)| *j != i) {
                    for ends in sides(other.1) {
                        let t = ends.map(|q| dot(sub(q, a), v) / (len * len));
                        let off = |k: usize| {
                            let w = sub(ends[k], a);
                            (dot(w, w) - (t[k] * len).powi(2)).max(0.0).sqrt()
                        };
                        if off(0) < EPS && off(1) < EPS {
                            free = crate::framing::cut(&free, t[0].min(t[1]), t[0].max(t[1]));
                        }
                    }
                }
                let at = |t: f64| [0, 1, 2].map(|k| a[k] + v[k] * t);
                // Vers l'intérieur du pan, dans son plan : il monte depuis un égout.
                let inward_z = n[0] * v[1] - n[1] * v[0];
                for [t0, t1] in free.into_iter().filter(|[x, y]| (y - x) * len > EPS) {
                    let ends = [at(t0), at(t1)];
                    let kind = if ends.iter().all(on_pan) {
                        sk::ArcKind::Valley
                    } else if (ends[0][2] - ends[1][2]).abs() < EPS && inward_z > 1e-3 * len {
                        sk::ArcKind::Eave
                    } else {
                        sk::ArcKind::Rake
                    };
                    out.push((kind, ends));
                }
            }
        }
        out
    }

    /// Pan du côté `edge`.
    pub fn pan(&self, edge: usize) -> Option<&Pan> {
        self.pans.iter().find(|p| p.edge == edge)
    }

    /// Faces planes des morceaux percés en 3D (dessus, dessous, chants), sommets dans le sens
    /// trigonométrique vus de l'extérieur : `(côté du pan, sommets)`.
    pub fn faces(&self) -> Vec<(usize, Vec<P3>)> {
        let mut out = Vec::new();
        for f in self.facets.iter().chain(&self.tucked) {
            let t = f.vt;
            let top = f.pts.clone();
            let mut bottom: Vec<P3> = top.iter().map(|p| [p[0], p[1], p[2] - t]).collect();
            bottom.reverse();
            let n = top.len();
            for k in 0..n {
                let (a, b) = (top[k], top[(k + 1) % n]);
                out.push((
                    f.edge,
                    vec![[a[0], a[1], a[2] - t], [b[0], b[1], b[2] - t], b, a],
                ));
            }
            out.push((f.edge, top));
            out.push((f.edge, bottom));
        }
        out
    }

    /// Plans de plafond rampant dérivés de la sous-face des pans (S15.4/REQ-10, S04.4) : un par
    /// pan, ligne basse sur la face extérieure des murs ; hauteurs depuis le dessus du plancher
    /// du niveau `level`. Exacts pour un contour convexe ; dans une noue, le plafond le plus bas
    /// l'emporte.
    pub fn ceiling_planes(&self, level: &Level) -> Vec<CeilingPlane> {
        self.pans
            .iter()
            .map(|p| {
                let e = &self.outline[p.edge];
                CeilingPlane {
                    low_line: [e.a, e.b],
                    low_height: self.eave_z - level.elevation,
                    slope_deg: p.slope_deg,
                }
            })
            .collect()
    }
}

/// Retrait, en mm, d'un mur d'étage derrière celui du dessous qui reste le même mur de façade.
const SETBACK: f64 = 300.0;

/// Ouverture de la maison cachée par un toit d'annexe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
pub struct HiddenOpening {
    pub opening_id: ProjectId,
    pub wall_id: ProjectId,
    pub level_id: ProjectId,
}

/// Segment visible du dessus d'un morceau : bord libre (égout, rive, percement) ou joint entre
/// deux pans (faîtage, arêtier, noue) ; les joints internes à un pan sont omis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TopSegment {
    pub a: P3,
    pub b: P3,
    /// Épaisseur à la verticale du morceau.
    pub vt: f64,
    /// Bord libre (sinon joint entre deux pans, donné une seule fois).
    pub boundary: bool,
}

impl RoofGeometry {
    /// Segments visibles du dessus percé.
    pub fn top_segments(&self) -> Vec<TopSegment> {
        let plans: Vec<Vec<Point>> = self.facets.iter().map(RoofFacet::plan).collect();
        let vertices: Vec<Point> = plans.iter().flatten().copied().collect();
        let mut out = Vec::new();
        for (i, f) in self.facets.iter().enumerate() {
            let n = f.pts.len();
            for k in 0..n {
                let (a, b) = (f.pts[k], f.pts[(k + 1) % n]);
                let d = [b[0] - a[0], b[1] - a[1]];
                let l = d[0].hypot(d[1]);
                if l < 1e-6 {
                    continue;
                }
                // Le côté est coupé aux sommets des autres morceaux qu'il porte (un bord de
                // percement peut prolonger un joint interne).
                let mut ts: Vec<f64> = vertices
                    .iter()
                    .filter_map(|q| {
                        let w = [q[0] - a[0], q[1] - a[1]];
                        let t = (w[0] * d[0] + w[1] * d[1]) / (l * l);
                        let off = (d[0] * w[1] - d[1] * w[0]) / l;
                        (off.abs() < 1e-6 && t > 1e-9 && t < 1.0 - 1e-9).then_some(t)
                    })
                    .collect();
                ts.push(0.0);
                ts.push(1.0);
                ts.sort_by(f64::total_cmp);
                ts.dedup_by(|x, y| (*x - *y).abs() * l < 1e-6);
                let at = |t: f64| {
                    [
                        a[0] + (b[0] - a[0]) * t,
                        a[1] + (b[1] - a[1]) * t,
                        a[2] + (b[2] - a[2]) * t,
                    ]
                };
                for w in ts.windows(2) {
                    let (p0, p1) = (at(w[0]), at(w[1]));
                    // Sondage à 1 mm du milieu, côté extérieur du morceau (à droite).
                    let probe = [
                        (p0[0] + p1[0]) / 2.0 + d[1] / l,
                        (p0[1] + p1[1]) / 2.0 - d[0] / l,
                    ];
                    let other =
                        (0..plans.len()).find(|&j| j != i && sk::inside_convex(&plans[j], probe));
                    // Écart avec le voisin : une marche est un bord libre du pan haut.
                    let gap = other.map_or(0.0, |j| {
                        let pl = sk::plane_of(&self.facets[j].pts);
                        let mid = [(p0[0] + p1[0]) / 2.0, (p0[1] + p1[1]) / 2.0];
                        (p0[2] + p1[2]) / 2.0 - (pl[0] * mid[0] + pl[1] * mid[1] + pl[2])
                    });
                    if gap < -STEP_MIN {
                        continue;
                    }
                    let other = (other.filter(|_| gap <= STEP_MIN)).map(|j| self.facets[j].edge);
                    let seg = |boundary| TopSegment {
                        a: p0,
                        b: p1,
                        vt: f.vt,
                        boundary,
                    };
                    match other {
                        None => out.push(seg(true)),
                        Some(e) if f.edge < e => out.push(seg(false)),
                        _ => {}
                    }
                }
            }
        }
        merge_segments(out)
    }

    /// Point en plan sur le dessus percé (bord compris).
    pub fn covers(&self, q: Point) -> bool {
        self.facets.iter().any(|f| sk::inside_convex(&f.plan(), q))
    }

    /// Vrai si la couverture percée continue au point `q` à la hauteur `z`, à 5 mm près : ni bord
    /// libre, ni marche.
    pub fn continues(&self, q: Point, z: f64) -> bool {
        self.facets.iter().any(|f| {
            let pl = sk::plane_of(&f.pts);
            sk::inside_convex(&f.plan(), q) && (pl[0] * q[0] + pl[1] * q[1] + pl[2] - z).abs() < 5.0
        })
    }
}

/// Marche entre deux pans voisins (#661, #662) : le long de `a → b`, en plan, le morceau `high`
/// passe au-dessus du morceau `low`. `a` et `b` sont dans le sens du contour de `high`.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Step {
    a: Point,
    b: Point,
    high: usize,
    low: usize,
}

/// Écart de hauteur, en mm, sous lequel deux pans voisins se rejoignent.
const STEP_MIN: f64 = 1.0;

/// Marches entre les morceaux de `surface`.
fn steps(surface: &[RoofFacet]) -> Vec<Step> {
    let plans: Vec<Vec<Point>> = surface.iter().map(RoofFacet::plan).collect();
    let planes: Vec<[f64; 3]> = surface.iter().map(|f| sk::plane_of(&f.pts)).collect();
    let z = |i: usize, q: Point| planes[i][0] * q[0] + planes[i][1] * q[1] + planes[i][2];
    let mut out = Vec::new();
    for (i, plan) in plans.iter().enumerate() {
        for k in 0..plan.len() {
            let (a, b) = (plan[k], plan[(k + 1) % plan.len()]);
            let d = [b[0] - a[0], b[1] - a[1]];
            let l = d[0].hypot(d[1]);
            if l < STEP_MIN {
                continue;
            }
            // Le même côté, 1 mm au-delà : ce que chaque voisin en longe.
            let off = |q: Point| [q[0] + d[1] / l, q[1] - d[0] / l];
            let at = |t: f64| [a[0] + d[0] * t, a[1] + d[1] * t];
            for (j, other) in plans.iter().enumerate().filter(|(j, _)| *j != i) {
                let Some([t0, t1]) = clip_segment_convex(off(a), off(b), other) else {
                    continue;
                };
                let (p, q) = (at(t0), at(t1));
                let gap = (z(i, p) - z(j, p)).max(z(i, q) - z(j, q));
                if (t1 - t0) * l > STEP_MIN && gap > STEP_MIN {
                    out.push(Step {
                        a: p,
                        b: q,
                        high: i,
                        low: j,
                    });
                }
            }
        }
    }
    out
}

/// Fermeture d'une marche entre deux pans voisins, du dessous du pan bas au dessous du pan haut.
#[derive(Debug, Clone, PartialEq)]
pub struct Flank {
    /// Mur pignon prolongé au-delà de son bout ; sinon panneau du bord du pan haut, posé sous lui
    /// (`wall_id` : la toiture).
    pub wall: bool,
    pub piece: Gable,
    /// Pied visible : rencontre avec le dessus du pan bas.
    pub foot: [P3; 2],
    /// Un mur attaché à la toiture occupe déjà la place : son volume monte jusqu'au toit.
    pub taken: bool,
}

impl Flank {
    /// Surface vue de l'extérieur, au-dessus du pan bas, en mm².
    pub fn seen_area(&self) -> f64 {
        let f = &self.piece.frame;
        let [a, b] = self.foot.map(|q| {
            let t = crate::dot(crate::sub([q[0], q[1]], f.origin), f.d);
            let top = self.piece.heights_at(t).map_or(q[2], |h| h[1]);
            (t, top - q[2])
        });
        let len = (b.0 - a.0).abs();
        let (low, high) = (a.1.min(b.1), a.1.max(b.1));
        match low >= 0.0 {
            true => len * (low + high) / 2.0,
            // Le pan bas passe au-dessus à un bout : il reste un triangle.
            false if high > 0.0 => len * high * high / (high - low) / 2.0,
            false => 0.0,
        }
    }
}

/// Épaisseur, en mm, du panneau qui ferme une marche sans mur dessous.
const PANEL_THICKNESS: f64 = 50.0;

/// Ferme les marches de la couverture : le chant du pan haut n'en cache que l'épaisseur du
/// complexe. Sous le débord de rive d'un pignon, le pan bas continue jusqu'au mur, et le mur monte
/// au-dessus de lui, au-delà de son bout ; ailleurs, un panneau descend du bord du pan haut.
fn closures(
    p: &Project,
    level: &Level,
    roof_id: ProjectId,
    outline: &[OutlineEdge],
    surface: &[RoofFacet],
) -> (Vec<RoofFacet>, Vec<Flank>) {
    let (mut tucked, mut flanks) = (Vec::new(), Vec::new());
    for s in steps(surface) {
        let (high, low) = (&surface[s.high], &surface[s.low]);
        let (h, l) = (sk::plane_of(&high.pts), sk::plane_of(&low.pts));
        let z = |pl: [f64; 3], q: Point| pl[0] * q[0] + pl[1] * q[1] + pl[2];
        // Jour entre le dessous du pan haut et le dessus du pan bas, là où il est ouvert.
        let gap = |q: Point| z(h, q) - high.vt - z(l, q);
        let (ga, gb) = (gap(s.a), gap(s.b));
        if ga.max(gb) <= STEP_MIN {
            continue;
        }
        let at = |t: f64| {
            [
                s.a[0] + (s.b[0] - s.a[0]) * t,
                s.a[1] + (s.b[1] - s.a[1]) * t,
            ]
        };
        let zero = ga / (ga - gb);
        let a = if ga < 0.0 { at(zero) } else { s.a };
        let b = if gb < 0.0 { at(zero) } else { s.b };
        let len = (b[0] - a[0]).hypot(b[1] - a[1]);
        if len < STEP_MIN {
            continue;
        }
        let d = [(b[0] - a[0]) / len, (b[1] - a[1]) / len];
        // Morceau vertical dans le repère `f`, entre `t0` et `t1`.
        let mut close = |wall: bool, wall_id, f: WallFrame, [t0, t1]: [f64; 2], out: f64, taken| {
            let top = |t: f64| z(h, f.at(t, 0.0)) - high.vt;
            let low_at = |t: f64| z(l, f.at(t, f.lo)).min(z(l, f.at(t, f.hi))) - low.vt;
            let bottom = |t: f64| low_at(t).min(top(t));
            let foot = |t: f64| {
                let q = f.at(t, out);
                [q[0], q[1], z(l, q)]
            };
            let piece = Gable {
                wall_id,
                frame: f,
                outline: dedup_ring(vec![
                    [t0, bottom(t0)],
                    [t1, bottom(t1)],
                    [t1, top(t1)],
                    [t0, top(t0)],
                ]),
                base: bottom(t0).min(bottom(t1)),
                across: 0.0,
                miters: Default::default(),
                lean: Vec::new(),
            };
            if piece.outline.len() > 2 {
                flanks.push(Flank {
                    wall,
                    piece,
                    foot: [foot(t0), foot(t1)],
                    taken,
                });
            }
        };
        // Bord de rive d'un pignon, et le mur qui le porte, le plus près de la marche.
        let carried = outline.iter().filter(|e| !e.inclined()).find_map(|e| {
            let (ed, en) = e.frame();
            let off = |q: Point| (q[0] - e.a[0]) * en[0] + (q[1] - e.a[1]) * en[1] + e.offset;
            if ed[0] * d[0] + ed[1] * d[1] <= 0.0 || off(a).abs().max(off(b).abs()) > STEP_MIN {
                return None;
            }
            let shift = |q: Point| [q[0] + en[0] * e.offset, q[1] + en[1] * e.offset];
            let away = |w: &Wall| {
                let f = WallFrame::of(w, &p.wall_types);
                let t = [shift(a), shift(b)]
                    .map(|q| (q[0] - f.origin[0]) * f.d[0] + (q[1] - f.origin[1]) * f.d[1]);
                let (t0, t1) = (t[0].min(t[1]), t[0].max(t[1]));
                (t0 - w.length()).max(-t1).max(0.0)
            };
            let walls = level.walls.iter().filter(|w| gable_wall(w, e));
            let w = walls.min_by(|x, y| away(x).total_cmp(&away(y)))?;
            Some((e, en, shift(a), shift(b), w))
        });
        let Some((e, en, a1, b1, w)) = carried else {
            let f = WallFrame {
                origin: a,
                d,
                n: [-d[1], d[0]],
                lo: 0.0,
                hi: PANEL_THICKNESS,
            };
            close(false, roof_id, f, [0.0, len], 0.0, false);
            continue;
        };
        if e.offset > STEP_MIN {
            let strip = [a, b, b1, a1].map(|q| [q[0], q[1], z(l, q)]);
            // Jusqu'où le pan bas passe sous le pan haut.
            let mut pts: Vec<P3> = Vec::new();
            for k in 0..4 {
                let (x, y) = (strip[k], strip[(k + 1) % 4]);
                let (gx, gy) = (gap([x[0], x[1]]), gap([y[0], y[1]]));
                if gx >= -1e-6 {
                    pts.push(x);
                }
                if (gx >= -1e-6) != (gy >= -1e-6) {
                    let t = gx / (gx - gy);
                    pts.push([0, 1, 2].map(|i| x[i] + (y[i] - x[i]) * t));
                }
            }
            if plan_area3(&pts) > STEP_MIN {
                tucked.push(RoofFacet {
                    edge: low.edge,
                    pts,
                    vt: low.vt,
                });
            }
        }
        let f = WallFrame::of(w, &p.wall_types);
        let t = |q: Point| (q[0] - f.origin[0]) * f.d[0] + (q[1] - f.origin[1]) * f.d[1];
        let (t0, t1) = (t(a1).min(t(b1)), t(a1).max(t(b1)));
        let end = w.length();
        // Face extérieure du mur : du côté opposé à l'intérieur du pignon.
        let out = if f.n[0] * en[0] + f.n[1] * en[1] > 0.0 {
            f.lo
        } else {
            f.hi
        };
        for [x, y] in [[t0, t1.min(0.0)], [t0.max(end), t1]] {
            if y - x <= STEP_MIN {
                continue;
            }
            let mut from = x;
            for [i, j] in attached_along(p, level, roof_id, w, &f) {
                let (i, j) = (i.max(from), j.min(y));
                if j - i <= STEP_MIN {
                    continue;
                }
                if i - from > STEP_MIN {
                    close(true, w.id, f, [from, i], out, false);
                }
                close(true, w.id, f, [i, j], out, true);
                from = j;
            }
            if y - from > STEP_MIN {
                close(true, w.id, f, [from, y], out, false);
            }
        }
    }
    (tucked, flanks)
}

/// Étendues, dans le repère `f` du mur `w` et dans l'ordre, des autres murs attachés à la toiture
/// `roof_id` qui prolongent son tracé dans son épaisseur.
fn attached_along(
    p: &Project,
    level: &Level,
    roof_id: ProjectId,
    w: &Wall,
    f: &WallFrame,
) -> Vec<[f64; 2]> {
    let attached = |o: &&Wall| {
        (level.roof_attachments.iter()).any(|a| a.wall_id == o.id && a.roof_id == roof_id)
    };
    let mut out: Vec<[f64; 2]> = (level.walls.iter())
        .filter(|o| o.id != w.id && o.category == WallCategory::Wall && o.length() > STEP_MIN)
        .filter(attached)
        .filter_map(|o| {
            let g = WallFrame::of(o, &p.wall_types);
            if (g.d[0] * f.d[1] - g.d[1] * f.d[0]).abs() > GABLE_ANGLE_DEG.to_radians().sin() {
                return None;
            }
            let ends = [0.0, o.length()].map(|t| [g.at(t, g.lo), g.at(t, g.hi)]);
            let range = |axis: Point| {
                let v = ends.iter().flatten();
                v.map(|q| (q[0] - f.origin[0]) * axis[0] + (q[1] - f.origin[1]) * axis[1])
                    .fold([f64::MAX, f64::MIN], |[a, b], x| [a.min(x), b.max(x)])
            };
            let across = range(f.n);
            (across[1].min(f.hi) - across[0].max(f.lo) > STEP_MIN).then(|| range(f.d))
        })
        .collect();
    out.sort_by(|a, b| a[0].total_cmp(&b[0]));
    out
}

/// Segments bout à bout et alignés de même nature fusionnés (traits continus).
fn merge_segments(mut segs: Vec<TopSegment>) -> Vec<TopSegment> {
    let close = |a: P3, b: P3| (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6;
    let aligned = |s: &TopSegment, o: &TopSegment| {
        let u = [s.b[0] - s.a[0], s.b[1] - s.a[1], s.b[2] - s.a[2]];
        let v = [o.b[0] - o.a[0], o.b[1] - o.a[1], o.b[2] - o.a[2]];
        let c = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let n = |x: [f64; 3]| (x[0] * x[0] + x[1] * x[1] + x[2] * x[2]).sqrt();
        n(c) <= 1e-9 * n(u) * n(v) && u[0] * v[0] + u[1] * v[1] + u[2] * v[2] > 0.0
    };
    let mut k = 0;
    while k < segs.len() {
        let s = segs[k];
        if let Some(j) = (0..segs.len()).find(|&j| {
            j != k
                && segs[j].boundary == s.boundary
                && (segs[j].vt - s.vt).abs() < 1e-9
                && close(segs[j].a, s.b)
                && aligned(&s, &segs[j])
        }) {
            segs[k].b = segs[j].b;
            segs.remove(j);
            k = 0;
        } else {
            k += 1;
        }
    }
    segs
}

/// Altitude du dessus et épaisseur à la verticale au point `q`.
fn top_of(facets: &[RoofFacet], q: Point) -> Option<(f64, f64)> {
    let mut best: Option<(f64, f64)> = None;
    for f in facets {
        if !sk::inside_convex(&f.plan(), q) {
            continue;
        }
        let pl = sk::plane_of(&f.pts);
        let z = pl[0] * q[0] + pl[1] * q[1] + pl[2];
        if best.is_none_or(|(b, _)| z > b) {
            best = Some((z, f.vt));
        }
    }
    best
}

/// Murs extérieurs d'un niveau : tous les murs hors cloisons.
pub fn exterior_walls(level: &Level) -> Vec<Wall> {
    level
        .walls
        .iter()
        .filter(|w| w.category == WallCategory::Wall)
        .map(|w| Wall {
            openings: Vec::new(),
            niches: Vec::new(),
            contact: Default::default(),
            photos: Vec::new(),
            ..w.clone()
        })
        .collect()
}

fn dedup_ring(mut ring: Vec<Point>) -> Vec<Point> {
    ring.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6);
    if ring.len() > 1 {
        let (f, l) = (ring[0], ring[ring.len() - 1]);
        if (f[0] - l[0]).abs() < 1e-6 && (f[1] - l[1]).abs() < 1e-6 {
            ring.pop();
        }
    }
    ring
}

/// Distance sous laquelle un sommet est sur la droite de ses voisins, en mm.
const COLLINEAR: f64 = 1.0;

/// Contour des murs pour une toiture par pans : anneau extérieur le plus grand, trigonométrique,
/// sommets alignés retirés, départ au sommet le plus bas puis le plus à gauche.
pub fn roof_outline(rings: &[&Vec<Point>]) -> Vec<Point> {
    let Some(ring) = rings
        .iter()
        .max_by(|a, b| signed_area(a).abs().total_cmp(&signed_area(b).abs()))
    else {
        return Vec::new();
    };
    let mut r: Vec<Point> = dedup_ring(ring.to_vec());
    if signed_area(&r) < 0.0 {
        r.reverse();
    }
    loop {
        let n = r.len();
        if n < 3 {
            return Vec::new();
        }
        let drop = (0..n).find(|&k| {
            let (p, q, s) = (r[(k + n - 1) % n], r[k], r[(k + 1) % n]);
            let e = [s[0] - p[0], s[1] - p[1]];
            let l = e[0].hypot(e[1]);
            l < 1e-9 || ((e[0] * (q[1] - p[1]) - e[1] * (q[0] - p[0])) / l).abs() < COLLINEAR
        });
        match drop {
            Some(k) => {
                r.remove(k);
            }
            None => break,
        }
    }
    canonical_start(&mut r);
    r
}

/// Fait partir un contour de son sommet le plus bas, puis le plus à gauche : les côtés gardent le
/// même numéro en toiture simple et par pans.
fn canonical_start(r: &mut [Point]) {
    let start = (0..r.len())
        .min_by(|&i, &j| {
            let (a, b) = (r[i], r[j]);
            let ya = (a[1] * 1000.0).round();
            let yb = (b[1] * 1000.0).round();
            ya.total_cmp(&yb).then(a[0].total_cmp(&b[0]))
        })
        .unwrap_or(0);
    r.rotate_left(start);
}

/// Contour d'une toiture et type par défaut de chaque côté, tel que [`compute`] le prendrait en
/// passant aux réglages par côté (S15.1) : sommets de départ des côtés et types.
pub fn default_edges(
    p: &Project,
    level: &Level,
    roof: &Roof,
) -> Result<Vec<(Point, RoofEdgeKind)>, RoofError> {
    let mut r = roof.clone();
    if r.edges.is_empty() {
        r.edges.push(plancraft_model::RoofEdge {
            kind: RoofEdgeKind::Eave,
            slope_deg: None,
            eave_overhang: None,
            verge_overhang: None,
        });
    }
    let c = contour_of(p, level, &r, false)?;
    let edges = resolve_edges(roof, &c);
    Ok(edges.into_iter().map(|e| (e.a, e.kind)).collect())
}

/// Type par défaut d'un côté : parallèle au grand côté du rectangle englobant, égout ; parallèle
/// au petit côté, pignon (deux pans) ou croupe (quatre pans) ; en biais, égout.
fn default_kind(shape: RoofShape, rect: &OrientedRect, a: Point, b: Point) -> RoofEdgeKind {
    let v = [b[0] - a[0], b[1] - a[1]];
    let l = v[0].hypot(v[1]).max(f64::MIN_POSITIVE);
    let sin_max = GABLE_ANGLE_DEG.to_radians().sin();
    let along_v = (v[0] * rect.u[0] + v[1] * rect.u[1]).abs() / l < sin_max;
    match (along_v, shape) {
        (true, RoofShape::Gable) => RoofEdgeKind::Gable,
        (true, RoofShape::Hip) => RoofEdgeKind::Hip,
        _ => RoofEdgeKind::Eave,
    }
}

/// Côté bas d'un toit à une pente (S15.15) : le bord du contour, sans mur au-delà, qui regarde le plus
/// vers le bas de la pente. Celle-ci descend de la maison (`Outward`) ou vers elle (`Inward`) ; sans
/// maison, elle descend du plus long côté.
fn low_side(edges: &[OutlineEdge], fall: RoofFall) -> usize {
    // Une annexe derrière une autre ne touche pas la maison : elle s'appuie sur sa voisine.
    let by_house = edges.iter().any(|e| e.against);
    let on = |e: &OutlineEdge| if by_house { e.against } else { e.party };
    let house = edges.iter().any(on);
    let main =
        (edges.iter())
            .filter(|e| on(e) == house)
            .fold(None, |best: Option<&OutlineEdge>, e| {
                let longer = best.is_none_or(|b| e.length() > b.length() + 1.0);
                if longer {
                    Some(e)
                } else {
                    best
                }
            });
    let Some((_, inner)) = main.map(OutlineEdge::frame) else {
        return 0;
    };
    // Direction du bas de la pente.
    let down = match fall == RoofFall::Inward && house {
        true => [-inner[0], -inner[1]],
        false => inner,
    };
    opposite(edges, down)
}

/// Longueur, en mm, sous laquelle un côté n'est que le bout d'un mur.
const STUB: f64 = 300.0;

/// Côté du contour, sans mur au-delà de lui, dont l'extérieur regarde le plus vers `down`. Un bout plus
/// court qu'un mur n'est épais ne porte pas le toit.
fn opposite(edges: &[OutlineEdge], down: Point) -> usize {
    let score = |e: &OutlineEdge| {
        let (_, inner) = e.frame();
        let behind = |q: Point| crate::dot(crate::sub(q, e.a), inner) < -COLLINEAR;
        let last = e.length() >= STUB && !edges.iter().any(|o| behind(o.a));
        let facing = -crate::dot(inner, down);
        // À un demi-degré près, le plus long l'emporte.
        (last, (facing * 1e4).round(), e.length().round())
    };
    let best = (0..edges.len()).max_by(|&i, &j| {
        let (a, b) = (score(&edges[i]), score(&edges[j]));
        (a.0.cmp(&b.0))
            .then(a.1.total_cmp(&b.1))
            .then(a.2.total_cmp(&b.2))
            .then(j.cmp(&i))
    });
    best.unwrap_or(0)
}

/// Côté bas à donner à un toit à une pente pour que le côté `high` soit en haut.
pub fn side_facing(g: &RoofGeometry, high: usize) -> Option<usize> {
    let (_, inner) = g.outline.get(high)?.frame();
    Some(opposite(&g.outline, inner)).filter(|low| *low != high)
}

/// Vrai si le côté `a → b` longe `rest`, sur la moitié de sa longueur au moins.
fn runs_along(rest: &Region, a: Point, b: Point) -> bool {
    const PROBES: usize = 9;
    if rest.is_empty() {
        return false;
    }
    let d = crate::wall_edit::direction(a, b);
    let hit = |k: &usize| {
        let t = (*k as f64 + 0.5) / PROBES as f64;
        let q = [0, 1].map(|i| a[i] + (b[i] - a[i]) * t);
        let q = [q[0] + 2.0 * d[1], q[1] - 2.0 * d[0]];
        // Régions à trous : un point est dedans s'il est dans un nombre impair d'anneaux.
        rest.iter()
            .filter(|r| crate::elevation::contains(r, q))
            .count()
            % 2
            == 1
    };
    (0..PROBES).filter(hit).count() * 2 > PROBES
}

/// Côtés du contour d'une toiture, réglages résolus.
fn resolve_edges(roof: &Roof, contour: &Contour) -> Vec<OutlineEdge> {
    let (pts, rect) = (&contour.pts, &contour.rect);
    let n = pts.len();
    let spec = |i: usize| roof.edges.get(i);
    let mut out: Vec<OutlineEdge> = (0..n)
        .map(|i| {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            let s = spec(i);
            OutlineEdge {
                a,
                b,
                kind: s.map_or_else(|| default_kind(roof.shape, rect, a, b), |s| s.kind),
                slope_deg: s.and_then(|s| s.slope_deg).unwrap_or(roof.pitch_deg),
                eave_overhang: s
                    .and_then(|s| s.eave_overhang)
                    .unwrap_or(roof.eave_overhang),
                verge_overhang: s
                    .and_then(|s| s.verge_overhang)
                    .unwrap_or(roof.verge_overhang),
                offset: 0.0,
                against: runs_along(&contour.house, a, b),
                party: !runs_along(&contour.house, a, b) && runs_along(&contour.annexes, a, b),
            }
        })
        .collect();
    if roof.shape == RoofShape::Shed {
        let set = roof.edges.iter().position(|e| e.kind == RoofEdgeKind::Eave);
        let low = (set.filter(|k| *k < n)).unwrap_or_else(|| low_side(&out, roof.fall));
        for (i, e) in out.iter_mut().enumerate() {
            e.kind = match i == low {
                true => RoofEdgeKind::Eave,
                false => RoofEdgeKind::Gable,
            };
            e.slope_deg = roof
                .edges
                .get(low)
                .and_then(|s| s.slope_deg)
                .unwrap_or(roof.pitch_deg);
        }
    }
    // Pas de croupe contre la maison, ni contre une annexe voisine.
    for (i, e) in out.iter_mut().enumerate() {
        if (e.against || e.party) && e.kind == RoofEdgeKind::Hip && spec(i).is_none() {
            e.kind = RoofEdgeKind::Gable;
        }
    }
    for i in 0..n {
        out[i].offset = if out[i].against || out[i].party {
            0.0
        } else if out[i].inclined() {
            out[i].eave_overhang
        } else {
            // Pignon : la rive avance du plus grand débord de rive réglé sur lui ou ses pans
            // voisins, sinon de celui de la toiture.
            let set: Vec<f64> = [i, (i + n - 1) % n, (i + 1) % n]
                .into_iter()
                .filter(|&j| j == i || out[j].inclined())
                .filter_map(|j| spec(j).and_then(|s| s.verge_overhang))
                .collect();
            if set.is_empty() {
                roof.verge_overhang
            } else {
                set.into_iter().fold(0.0, f64::max)
            }
        };
    }
    out
}

/// Sinus de l'angle sous lequel deux côtés du contour élargi sont parallèles.
const PARALLEL: f64 = 1e-6;

/// Contour élargi des débords : intersection des côtés décalés vers l'extérieur. Chaque sommet
/// commence le côté dont l'indice l'accompagne ; un côté que les débords de ses voisins recouvrent
/// (fond d'un renfoncement plus étroit qu'eux) n'y est pas.
fn offset_outline(edges: &[OutlineEdge]) -> Option<(Vec<usize>, Vec<Point>)> {
    let line = |i: usize| {
        let e = &edges[i];
        let (_, nn) = e.frame();
        (nn, nn[0] * e.a[0] + nn[1] * e.a[1] - e.offset)
    };
    let length = |i: usize| {
        let e = &edges[i];
        (e.b[0] - e.a[0]).hypot(e.b[1] - e.a[1])
    };
    let mut kept: Vec<usize> = (0..edges.len()).collect();
    'again: while kept.len() >= 3 {
        let n = kept.len();
        let mut pts = Vec::with_capacity(n);
        for k in 0..n {
            let (i, j) = (kept[(k + n - 1) % n], kept[k]);
            let ((n1, c1), (n2, c2)) = (line(i), line(j));
            let det = n1[0] * n2[1] - n1[1] * n2[0];
            if det.abs() < PARALLEL {
                // Alignés : reste celui qui déborde le plus. Opposés (renfoncement refermé) : le
                // plus long.
                let same = n1[0] * n2[0] + n1[1] * n2[1] > 0.0;
                let first = if same {
                    edges[i].offset < edges[j].offset
                } else {
                    length(i) < length(j)
                };
                kept.remove(if first { (k + n - 1) % n } else { k });
                continue 'again;
            }
            pts.push([
                (c1 * n2[1] - c2 * n1[1]) / det,
                (n1[0] * c2 - n2[0] * c1) / det,
            ]);
        }
        // Côté retourné : recouvert. Le premier à disparaître quand les débords grandissent.
        let gone = (0..n)
            .filter_map(|k| {
                let (d, _) = edges[kept[k]].frame();
                let (a, b): (Point, Point) = (pts[k], pts[(k + 1) % n]);
                let left = (b[0] - a[0]) * d[0] + (b[1] - a[1]) * d[1];
                let whole = length(kept[k]);
                (left <= 1e-6).then(|| (k, whole / (whole - left)))
            })
            .min_by(|x, y| x.1.total_cmp(&y.1));
        match gone {
            Some((k, _)) => kept.remove(k),
            None => return Some((kept, pts)),
        };
    }
    None
}

/// Contour porteur d'une toiture.
struct Contour {
    pts: Vec<Point>,
    rect: OrientedRect,
    simplified: bool,
    /// Maison ouverte : ses murs laissent un passage.
    open: bool,
    /// Hauteur de base, en mm depuis le dessus du plancher.
    base: f64,
    /// Maison, contre laquelle s'arrête un toit d'annexe.
    house: Region,
    /// Annexes voisines, sous un autre toit.
    annexes: Region,
}

/// Vrai si la toiture suit le vrai contour des murs, et non son rectangle englobant.
fn on_outline(roof: &Roof) -> bool {
    !roof.edges.is_empty() || roof.shape == RoofShape::Shed || !roof.rooms.is_empty()
}

/// Contour porteur ; `boxed` : son rectangle englobant, quels que soient les réglages.
fn contour_of(p: &Project, level: &Level, roof: &Roof, boxed: bool) -> Result<Contour, RoofError> {
    let walls = exterior_walls(level);
    if walls.is_empty() {
        return Err(RoofError::NoExteriorWalls);
    }
    let (building, house, annexes) = match roof.rooms.is_empty() {
        true => {
            let own = crate::building::covered(p, level, roof);
            (own, Vec::new(), Vec::new())
        }
        false => {
            let annex = crate::building::annex(p, level, &roof.rooms);
            annex.map_or(Err(RoofError::NoExteriorWalls), |a| {
                Ok((a.building, a.house, a.annexes))
            })?
        }
    };
    let outer: Vec<&Vec<Point>> = building.rings.iter().collect();
    let points: Vec<Point> = outer.iter().flat_map(|r| r.iter().copied()).collect();
    let ridge = roof
        .ridge_direction_deg
        .or_else(|| away_from(&house, &outer))
        .or_else(|| away_from(&annexes, &outer));
    let mut rect = oriented_rect(&points, ridge).ok_or(RoofError::NoExteriorWalls)?;
    if roof.shape == RoofShape::Hip
        && house.is_empty()
        && annexes.is_empty()
        && rect.half_u + 1e-9 < rect.half_v
    {
        rect = rect.turned();
    }
    let area: f64 = outer.iter().map(|r| signed_area(r).abs()).sum();
    let follows_outline = on_outline(roof) && !boxed;
    let pts: Vec<Point> = if follows_outline {
        roof_outline(&outer)
    } else {
        let mut c = rect.corners().to_vec();
        canonical_start(&mut c);
        c
    };
    if pts.len() < 3 {
        return Err(RoofError::NoExteriorWalls);
    }
    let simplified = !follows_outline
        && (outer.len() != 1 || (rect.area() - area).abs() > RECT_TOLERANCE * rect.area());
    let base = roof.base_height.unwrap_or_else(|| {
        // Un mur détaché du bâtiment ne porte pas le toit.
        let carrying = walls.iter().filter(|w| building.walls.contains(&w.id));
        carrying.map(|w| w.height).fold(0.0, f64::max)
    });
    Ok(Contour {
        open: crate::building::is_open(level, roof, &building),
        pts,
        rect,
        simplified,
        base,
        house,
        annexes,
    })
}

/// Faîtage d'office d'un toit d'annexe : perpendiculaire à la maison, en degrés, pour que l'eau ne
/// coule pas contre elle.
fn away_from(rest: &Region, rings: &[&Vec<Point>]) -> Option<f64> {
    let ring = roof_outline(rings);
    let sides = (0..ring.len()).map(|k| (ring[k], ring[(k + 1) % ring.len()]));
    let against = sides.filter(|(a, b)| runs_along(rest, *a, *b));
    let longest = against.max_by(|x, y| crate::dist(x.0, x.1).total_cmp(&crate::dist(y.0, y.1)))?;
    let d = crate::wall_edit::direction(longest.0, longest.1);
    Some(d[0].atan2(-d[1]).to_degrees().rem_euclid(180.0))
}

/// Allongement maximal d'une pointe du contour élargi, en nombre de débords.
const MITER_MAX: f64 = 10.0;
/// Part de la surface du contour élargi que les pans peuvent manquer (arrondis).
const COVER_TOLERANCE: f64 = 1e-4;

/// Débords et lignes de toiture restent près du contour des murs, et les pans le couvrent en
/// entier. Deux côtés voisins presque parallèles de débords ou de pentes différents se croisent
/// sinon à des kilomètres.
fn bounded(outline: &[OutlineEdge], grown: &[Point], skel: &sk::Skeleton) -> bool {
    let reach = outline.iter().map(|e| e.offset).fold(0.0, f64::max) * MITER_MAX + 1.0;
    let near = |q: &Point| {
        outline
            .iter()
            .any(|e| (q[0] - e.a[0]).hypot(q[1] - e.a[1]) <= reach)
    };
    if !grown.iter().all(near) {
        return false;
    }
    let span = |k: usize| {
        let v = || grown.iter().map(|q| q[k]);
        (
            v().fold(f64::INFINITY, f64::min) - 1.0,
            v().fold(f64::NEG_INFINITY, f64::max) + 1.0,
        )
    };
    let (x, y) = (span(0), span(1));
    let inside = |q: &P3| q[0] >= x.0 && q[0] <= x.1 && q[1] >= y.0 && q[1] <= y.1;
    let arcs = skel.arcs.iter().all(|l| inside(&l.a) && inside(&l.b));
    // Ni trou ni recouvrement : les pans couvrent exactement le contour élargi.
    let covered: f64 = skel.facets.iter().map(|f| plan_area3(&f.pts)).sum();
    let whole = signed_area(grown).abs();
    arcs && skel.facets.iter().all(|f| f.pts.iter().all(inside))
        && (covered - whole).abs() <= whole * COVER_TOLERANCE
}

/// Calcule la toiture `roof` du niveau `level`. Un contour que les pans ne savent pas suivre reçoit
/// la toiture de son rectangle englobant, signalée simplifiée.
pub fn compute(p: &Project, level: &Level, roof: &Roof) -> Result<RoofGeometry, RoofError> {
    match compute_exact(p, level, roof, false)? {
        Some(g) => Ok(g),
        None => {
            let mut plain = roof.clone();
            plain.edges.clear();
            let mut g = compute_exact(p, level, &plain, true)?.ok_or(RoofError::NoExteriorWalls)?;
            g.simplified = true;
            Ok(g)
        }
    }
}

/// Dessus d'une toiture sur son contour, avant ses murs, ses raccords et ses ouvertures.
struct Cover {
    outline: Vec<OutlineEdge>,
    surface: Vec<RoofFacet>,
    skel: sk::Skeleton,
    rect: OrientedRect,
    simplified: bool,
    open: bool,
    eave_z: f64,
}

/// Dessus de la toiture ; `None` si ses lignes s'échappent du contour.
fn cover(p: &Project, level: &Level, roof: &Roof, boxed: bool) -> Result<Option<Cover>, RoofError> {
    let contour = contour_of(p, level, roof, boxed)?;
    let outline = resolve_edges(roof, &contour);
    let Contour {
        rect,
        simplified,
        open,
        base,
        ..
    } = contour;
    let eave_z = level.elevation + base;
    let Some((kept, grown)) = offset_outline(&outline) else {
        return Ok(None);
    };
    let n = kept.len();
    let vt_of = |deg: f64| roof.thickness / deg.to_radians().cos();
    let skel_edges: Vec<SkelEdge> = (0..n)
        .map(|i| {
            let e = &outline[kept[i]];
            let (speed, start) = if e.inclined() {
                let tan = e.slope_deg.to_radians().tan();
                (1.0 / tan, eave_z + vt_of(e.slope_deg) - e.offset * tan)
            } else {
                (0.0, f64::INFINITY)
            };
            SkelEdge {
                a: grown[i],
                b: grown[(i + 1) % n],
                speed,
                start,
            }
        })
        .collect();
    let mut skel = match roof.shape {
        RoofShape::Shed => single(&skel_edges, &grown),
        _ => sk::skeleton(&skel_edges),
    }
    .ok_or(RoofError::NoExteriorWalls)?;
    if !bounded(&outline, &grown, &skel) {
        // Toit d'annexe d'une maison tournée : des côtés parallèles à un arrondi près se croisent au
        // loin. Une toiture de maison garde son résultat.
        let again = (roof.shape != RoofShape::Shed && !roof.rooms.is_empty())
            .then(|| squared(&skel_edges))
            .flatten();
        match again.filter(|x| bounded(&outline, &grown, x)) {
            Some(x) => skel = x,
            None => return Ok(None),
        }
    }
    for f in &mut skel.facets {
        f.edge = kept[f.edge];
    }
    let surface: Vec<RoofFacet> = skel
        .facets
        .iter()
        .map(|f| RoofFacet {
            edge: f.edge,
            pts: f.pts.clone(),
            vt: vt_of(outline[f.edge].slope_deg),
        })
        .collect();
    Ok(Some(Cover {
        outline,
        surface,
        skel,
        rect,
        simplified,
        open,
        eave_z,
    }))
}

/// Toit d'une annexe voisine.
struct Neighbour {
    /// Il passe avant la toiture calculée : à hauteur égale, le mur et le chéneau communs sont à lui.
    first: bool,
    outline: Vec<OutlineEdge>,
    surface: Vec<RoofFacet>,
}

/// Toits des annexes voisines du toit d'annexe `roof`, dont `outline` est le contour.
fn neighbours(p: &Project, level: &Level, roof: &Roof, outline: &[OutlineEdge]) -> Vec<Neighbour> {
    if !outline.iter().any(|e| e.party) {
        return Vec::new();
    }
    let place = level.roofs.iter().position(|r| r.id == roof.id);
    let others = level.roofs.iter().enumerate();
    others
        .filter(|(_, r)| r.id != roof.id && !r.rooms.is_empty())
        .filter_map(|(k, r)| {
            let c = cover(p, level, r, false).ok()??;
            Some(Neighbour {
                first: place.is_none_or(|own| k < own),
                outline: c.outline,
                surface: c.surface,
            })
        })
        .collect()
}

/// Altitude du dessus au point `q`, ou à moins de 5 mm du bord.
fn top_near(surface: &[RoofFacet], q: Point) -> Option<f64> {
    top_beside(surface, q, q)
}

/// Altitude en `at` du pan qui passe au point `q`, ou à moins de 5 mm : prolongé jusqu'au bord commun,
/// il se compare au toit d'en face au même point.
fn top_beside(surface: &[RoofFacet], q: Point, at: Point) -> Option<f64> {
    let inside = |f: &RoofFacet| {
        let plan = f.plan();
        let n = plan.len();
        let side = |k: usize| {
            let (a, b) = (plan[k], plan[(k + 1) % n]);
            crate::cross(crate::wall_edit::direction(a, b), crate::sub(q, a))
        };
        (0..n)
            .filter(|k| crate::dist(plan[*k], plan[(*k + 1) % n]) > 1e-6)
            .map(side)
            .fold(f64::INFINITY, f64::min)
    };
    let best = surface.iter().map(|f| (inside(f), f));
    let (depth, f) = best.max_by(|a, b| a.0.total_cmp(&b.0))?;
    let pl = sk::plane_of(&f.pts);
    (depth > -5.0).then(|| pl[0] * at[0] + pl[1] * at[1] + pl[2])
}

/// Écart, en mm, sous lequel deux toits voisins sont à la même hauteur.
const LEVEL_WITH: f64 = 1.0;

/// Place d'un toit d'annexe à côté de son voisin.
#[derive(Clone, Copy, PartialEq)]
enum Beside {
    /// Plus haut que lui, ou sans voisin à cet endroit.
    Above,
    /// À la même hauteur ; `true` si le chéneau commun est à lui.
    Level(bool),
    /// Plus bas : il bute contre le mur commun.
    Below,
}

/// Bords communs avec les annexes voisines : seul le toit le plus bas y a un solin, et un chéneau si son
/// eau y arrive ; le plus haut garde sa rive ou son égout. À la même hauteur, un seul chéneau, et rien
/// d'autre.
fn join_annexes(lines: &mut Vec<sk::Arc>, outline: &[OutlineEdge], near: &[Neighbour]) {
    const PARTS: usize = 64;
    const SLIVER: f64 = 10.0;
    if near.is_empty() {
        return;
    }
    let mut out = Vec::with_capacity(lines.len());
    for l in lines.drain(..) {
        let (a, b) = ([l.a[0], l.a[1]], [l.b[0], l.b[1]]);
        let edge = outline.iter().find(|e| {
            let (_, n) = e.frame();
            let off = |q: Point| crate::dot(crate::sub(q, e.a), n).abs();
            e.party && off(a) < COLLINEAR && off(b) < COLLINEAR
        });
        let kinds = [ArcKind::Eave, ArcKind::Rake, ArcKind::Ridge];
        let Some(e) = edge.filter(|_| kinds.contains(&l.kind) && crate::dist(a, b) > 1.0) else {
            out.push(l);
            continue;
        };
        let drains = l.kind == ArcKind::Eave;
        let (_, n) = e.frame();
        let at = |t: f64| [0, 1, 2].map(|i| l.a[i] + (l.b[i] - l.a[i]) * t);
        let state = |t: f64| {
            let q = at(t);
            let beyond = [q[0] - 2.0 * n[0], q[1] - 2.0 * n[1]];
            let tops = near
                .iter()
                .filter_map(|x| Some((top_beside(&x.surface, beyond, [q[0], q[1]])?, x)));
            let Some((z, x)) = tops.max_by(|x, y| x.0.total_cmp(&y.0)) else {
                return Beside::Above;
            };
            if (z - q[2]).abs() > LEVEL_WITH {
                return if z > q[2] {
                    Beside::Below
                } else {
                    Beside::Above
                };
            }
            let its = x.outline.iter().any(|o| {
                let (_, m) = o.frame();
                o.inclined() && o.party && crate::dot(m, n) < -0.999
            });
            Beside::Level(!(its && x.first))
        };
        // Bouts de même nature ; chaque changement est cherché au dixième de millimètre.
        let length = crate::dist(a, b);
        let mut cuts = vec![(0.0, state(0.5 / PARTS as f64))];
        let mut from = 0.5 / PARTS as f64;
        for k in 1..PARTS {
            let to = (k as f64 + 0.5) / PARTS as f64;
            let (old, new) = (cuts[cuts.len() - 1].1, state(to));
            if new != old {
                let (mut lo, mut hi) = (from, to);
                while (hi - lo) * length > 0.1 {
                    let mid = (lo + hi) / 2.0;
                    if state(mid) == old {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                cuts.push((hi, new));
            }
            from = to;
        }
        // Un bout de moins d'un centimètre vient des arrondis d'une maison tournée : il suit son voisin.
        let mut k = 0;
        while cuts.len() > 1 && k < cuts.len() {
            let end = cuts.get(k + 1).map_or(1.0, |c| c.0);
            if (end - cuts[k].0) * length >= SLIVER {
                k += 1;
                continue;
            }
            cuts.remove(k);
            if k == 0 {
                cuts[0].0 = 0.0;
            }
        }
        for k in 0..cuts.len() {
            let end = cuts.get(k + 1).map_or(1.0, |c| c.0);
            let kinds: &[ArcKind] = match (cuts[k].1, drains) {
                (Beside::Above, _) if drains => &[ArcKind::Eave],
                (Beside::Above, _) => &[ArcKind::Rake],
                (Beside::Level(true), true) => &[ArcKind::PartyEave],
                (Beside::Level(_), _) => &[ArcKind::Party],
                (Beside::Below, true) => &[ArcKind::Abutment, ArcKind::PartyEave],
                (Beside::Below, false) => &[ArcKind::Abutment],
            };
            out.extend(kinds.iter().map(|kind| sk::Arc {
                a: at(cuts[k].0),
                b: at(end),
                kind: *kind,
            }));
        }
    }
    *lines = out;
}

/// Toiture posée sur son contour ; `None` si ses lignes s'en échappent.
fn compute_exact(
    p: &Project,
    level: &Level,
    roof: &Roof,
    boxed: bool,
) -> Result<Option<RoofGeometry>, RoofError> {
    let Some(Cover {
        outline,
        surface,
        mut skel,
        rect,
        simplified,
        open,
        eave_z,
    }) = cover(p, level, roof, boxed)?
    else {
        return Ok(None);
    };
    let follows_outline = on_outline(roof) && !boxed;
    let vt_of = |deg: f64| roof.thickness / deg.to_radians().cos();
    let mut pans: Vec<Pan> = Vec::new();
    for (i, e) in outline.iter().enumerate() {
        let pieces: Vec<&RoofFacet> = surface.iter().filter(|f| f.edge == i).collect();
        if pieces.is_empty() || !e.inclined() {
            continue;
        }
        pans.push(Pan {
            edge: i,
            plane: sk::plane_of(&pieces[0].pts),
            slope_deg: e.slope_deg,
            vt: vt_of(e.slope_deg),
            pieces: pieces.iter().map(|f| f.plan()).collect(),
        });
    }
    let ridge = match roof.shape {
        RoofShape::Shed => highest(&skel.arcs),
        _ => main_ridge(&skel.lines_or_apex(&surface)),
    };
    join_house(&mut skel.arcs, &outline);
    let near = neighbours(p, level, roof, &outline);
    join_annexes(&mut skel.arcs, &outline, &near);
    let gables = gables(p, level, &outline, &surface, &near);
    let (tucked, flanks) = if follows_outline {
        closures(p, level, roof.id, &outline, &surface)
    } else {
        Default::default()
    };
    // Lucarnes et fenêtres de toit valides, puis percements.
    let mut dormers = Vec::new();
    let mut rises = Vec::new();
    for d in &roof.dormers {
        if let Some(g) = pans
            .iter()
            .find(|x| x.edge == d.plane as usize)
            .and_then(|pan| {
                let e = &outline[pan.edge];
                if d.placement == DormerPlacement::Recessed {
                    let walls = outer_walls(p, level, &outline);
                    let mut g = recess(d, level.elevation, pan, e, &walls)?;
                    shell::thicken_recess(&mut g, d, pan, e, &shell::occupied(p, level, &[]));
                    return Some(g);
                }
                // Une lucarne pendante suit son mur, où qu'il soit.
                let hung = (d.placement == DormerPlacement::Hanging)
                    .then(|| hanging(p, level, d, pan, e))
                    .flatten();
                let d = hung.as_ref().map_or(d, |(x, _)| x);
                let mut g = dormer(d, pan, e)?;
                let shell = shell::Shell::new(d, &g, pan, e);
                let bays = crowned_bays(p, level, d, pan, e);
                if !bays.is_empty() {
                    pierce(&mut g, d, pan, e, &bays);
                }
                g.blind = wall_behind(p, level, &g, hung.is_some());
                let mut own = Vec::new();
                if let Some((_, w)) = hung {
                    for w in aligned_walls(p, level, d, e, w) {
                        cross_eave(p, d, pan, e, w, &mut g);
                        let Some(mut up) = rise(p, level, d, pan, e, w) else {
                            continue;
                        };
                        let rings = shell.as_ref().map(|s| s.lower(&mut up));
                        g.masonry.extend(up.outside());
                        own.push((up, rings.unwrap_or_default()));
                    }
                    // Le mur est d'un seul tenant : pas de trait au pied de la façade.
                    let foot = pan.top(d.position);
                    g.edges
                        .retain(|[a, b]| (a[2] - foot).abs() > 1e-6 || (b[2] - foot).abs() > 1e-6);
                }
                if let Some(s) = shell {
                    let front = shell::thicknesses(d)[1];
                    g.cramped = front.is_some_and(|t| t >= g.side_depth(d, e) - 0.1);
                    s.apply(&mut g, &bays, &shell::occupied(p, level, &own));
                }
                rises.extend(own.into_iter().map(|(r, _)| r));
                Some(g)
            })
        {
            dormers.push(g);
        }
    }
    let mut windows = Vec::new();
    for w in &roof.windows {
        if let Some(g) = pans
            .iter()
            .find(|x| x.edge == w.plane as usize)
            .and_then(|pan| window_group(w, pan, &outline[pan.edge]))
        {
            windows.extend(g);
        }
    }
    let mut facets = surface.clone();
    let mut hole_list: Vec<(usize, Vec<Point>)> = Vec::new();
    for g in &dormers {
        if let Some(d) = roof.dormers.iter().find(|d| d.id == g.id) {
            let plane = d.plane as usize;
            hole_list.extend(g.openings().map(|x| (plane, x.clone())));
        }
    }
    for g in &windows {
        if let Some(w) = roof.windows.iter().find(|w| w.id == g.id) {
            hole_list.push((w.plane as usize, g.footprint.clone()));
        }
    }
    for (edge, hole) in &hole_list {
        let mut next = Vec::new();
        for f in facets {
            if f.edge != *edge {
                next.push(f);
                continue;
            }
            for pts in subtract_convex(&f.pts, hole) {
                next.push(RoofFacet {
                    edge: f.edge,
                    pts,
                    vt: f.vt,
                });
            }
        }
        facets = next;
    }
    Ok(Some(RoofGeometry {
        roof_id: roof.id,
        level_id: level.id,
        rect,
        outline,
        follows_outline,
        pans,
        surface,
        facets,
        lines: skel.arcs,
        vertical_thickness: vt_of(roof.pitch_deg),
        eave_z,
        ridge,
        pitch_deg: roof.pitch_deg,
        simplified,
        open,
        gables,
        tucked,
        flanks,
        dormers,
        rises,
        windows,
    }))
}

/// Squelette calculé dans l'axe du plus long côté, sommets au dixième de millimètre : des côtés
/// parallèles le sont alors exactement.
fn squared(edges: &[SkelEdge]) -> Option<sk::Skeleton> {
    let longest = (edges.iter()).max_by(|x, y| {
        let len = |e: &SkelEdge| crate::dist(e.a, e.b).round();
        len(x).total_cmp(&len(y))
    })?;
    let ([c, s], o) = (crate::wall_edit::direction(longest.a, longest.b), longest.a);
    let enter = |q: Point| {
        let v = crate::sub(q, o);
        [v[0] * c + v[1] * s, v[1] * c - v[0] * s].map(|x| (x * 10.0).round() / 10.0)
    };
    let leave = |q: P3| [o[0] + q[0] * c - q[1] * s, o[1] + q[0] * s + q[1] * c, q[2]];
    let straight: Vec<SkelEdge> = (edges.iter())
        .map(|e| SkelEdge {
            a: enter(e.a),
            b: enter(e.b),
            speed: e.speed,
            start: e.start,
        })
        .collect();
    let mut skel = sk::skeleton(&straight)?;
    for q in skel.facets.iter_mut().flat_map(|f| &mut f.pts) {
        *q = leave(*q);
    }
    for l in &mut skel.arcs {
        (l.a, l.b) = (leave(l.a), leave(l.b));
    }
    Some(skel)
}

/// Dessus d'un toit à une pente (S15.15) : un seul plan sur tout le contour élargi `grown`, posé sur le
/// côté bas, seul côté incliné de `edges`. Ses lignes sont les bords du contour.
fn single(edges: &[SkelEdge], grown: &[Point]) -> Option<sk::Skeleton> {
    let low = edges.iter().position(|e| e.speed > 0.0)?;
    let e = &edges[low];
    let d = crate::wall_edit::direction(e.a, e.b);
    let z = |q: Point| e.start + crate::dot(crate::sub(q, e.a), [-d[1], d[0]]) / e.speed;
    let up = |q: Point| [q[0], q[1], z(q)];
    let facets = convex_parts(grown).into_iter().map(|pts| sk::Facet {
        edge: low,
        pts: pts.into_iter().map(up).collect(),
    });
    let arcs = edges.iter().map(|x| {
        let along = crate::wall_edit::direction(x.a, x.b);
        // Un autre bord bas, dans un décrochement, porte aussi sa gouttière.
        let eave = crate::dot(along, d) > 1.0 - 1e-4;
        sk::Arc {
            a: up(x.a),
            b: up(x.b),
            kind: if eave { ArcKind::Eave } else { ArcKind::Rake },
        }
    });
    Some(sk::Skeleton {
        arcs: arcs.collect(),
        facets: facets.collect(),
    })
}

/// Morceaux convexes d'un contour trigonométrique, coupé dans le prolongement de ses angles rentrants.
fn convex_parts(ring: &[Point]) -> Vec<Vec<Point>> {
    let mut out = Vec::new();
    let mut left = vec![dedup_ring(ring.to_vec())];
    // Chaque coupe retire un angle rentrant : au-delà, le découpage n'avance plus.
    let mut cuts = 8 * ring.len();
    while let Some(r) = left.pop() {
        let n = r.len();
        if n < 3 {
            continue;
        }
        if cuts == 0 {
            out.push(r);
            continue;
        }
        // Creux de l'angle rentrant après chaque côté, en mm : sous un dixième, c'est un arrondi du
        // découpage, qu'une nouvelle coupe ne retirerait pas. Le plus profond d'abord.
        let depth = |k: usize| {
            let (a, b, c) = (r[k], r[(k + 1) % n], r[(k + 2) % n]);
            let (d, e) = (
                crate::wall_edit::direction(a, b),
                crate::wall_edit::direction(b, c),
            );
            (d[1] * e[0] - d[0] * e[1]) * crate::dist(a, b).min(crate::dist(b, c))
        };
        let reflex = (0..n)
            .max_by(|&i, &j| depth(i).total_cmp(&depth(j)))
            .filter(|&k| depth(k) > 0.1);
        let Some(k) = reflex else {
            out.push(r);
            continue;
        };
        // Dans le prolongement de l'un ou l'autre côté de l'angle : celui qui partage le mieux. L'autre
        // peut longer une coupe déjà faite, et ne retirer qu'un éclat, sans fin.
        let (a, b, c) = (r[k], r[(k + 1) % n], r[(k + 2) % n]);
        let far = r.iter().map(|q| crate::dist(*q, b)).fold(1.0, f64::max) * 2.0;
        let whole = vec![r];
        let split = |d: Point| {
            let at = |t: f64, o: f64| [b[0] + d[0] * t - d[1] * o, b[1] + d[1] * t + d[0] * o];
            let half = vec![vec![
                at(-far, 0.0),
                at(far, 0.0),
                at(far, far),
                at(-far, far),
            ]];
            let cut = [
                crate::slabs::intersection(&whole, &half),
                crate::slabs::difference(&whole, &half),
            ];
            let least = cut.iter().map(crate::slabs::area).fold(f64::MAX, f64::min);
            (least, cut)
        };
        let (one, two) = (
            split(crate::wall_edit::direction(a, b)),
            split(crate::wall_edit::direction(b, c)),
        );
        let (least, cut) = if two.0 > one.0 { two } else { one };
        if least < 1.0 {
            out.extend(whole);
            continue;
        }
        cuts -= 1;
        for part in cut {
            left.extend(part.into_iter().map(|mut x| {
                // Le découpage arrondit : les sommets d'origine sont repris.
                for q in &mut x {
                    if let Some(o) = whole[0].iter().find(|o| crate::dist(**o, *q) < 1e-3) {
                        *q = *o;
                    }
                }
                straight(x)
            }));
        }
    }
    out
}

/// Contour sans ses sommets alignés ni ses pointes de moins d'un dixième de millimètre de large, que
/// laisse une coupe le long d'un côté : elles feraient passer pour concave un morceau qui ne l'est pas.
fn straight(mut r: Vec<Point>) -> Vec<Point> {
    let flat = |r: &[Point], k: usize| {
        let n = r.len();
        let (p, q, s) = (r[(k + n - 1) % n], r[k], r[(k + 1) % n]);
        let longest = crate::dist(p, q).max(crate::dist(q, s)).max(1e-6);
        crate::cross(crate::sub(q, p), crate::sub(s, q)).abs() < 0.1 * longest
    };
    while let Some(k) = (0..r.len()).find(|k| r.len() > 3 && flat(&r, *k)) {
        r.remove(k);
    }
    r
}

/// Rives et égouts posés contre la maison : ce sont des raccords au mur. Une ligne qui continue
/// au-dessus de l'annexe, au bout d'un angle rentrant, y reste une rive ou un égout.
fn join_house(lines: &mut Vec<sk::Arc>, outline: &[OutlineEdge]) {
    let own: Vec<Point> = outline.iter().map(|e| e.a).collect();
    let mut out = Vec::with_capacity(lines.len());
    for l in lines.drain(..) {
        let kind = match l.kind {
            ArcKind::Eave => ArcKind::AbutmentEave,
            // Un pan qui monte juste jusqu'au mur s'y arrête : ce n'est pas un faîtage.
            ArcKind::Rake | ArcKind::Ridge => ArcKind::Abutment,
            _ => {
                out.push(l);
                continue;
            }
        };
        let (a, b) = ([l.a[0], l.a[1]], [l.b[0], l.b[1]]);
        let on = |e: &&OutlineEdge| {
            let (_, n) = e.frame();
            let off = |q: Point| crate::dot(crate::sub(q, e.a), n).abs();
            e.against && off(a) < COLLINEAR && off(b) < COLLINEAR
        };
        let sides: Vec<&OutlineEdge> = outline.iter().filter(on).collect();
        let length = crate::dist(a, b);
        if sides.is_empty() || length < 1e-6 {
            out.push(l);
            continue;
        }
        let along = crate::wall_edit::direction(a, b);
        let mut cuts = vec![0.0, 1.0];
        let ends = sides.iter().flat_map(|e| [e.a, e.b]);
        cuts.extend(
            ends.map(|q| crate::dot(crate::sub(q, a), along) / length)
                .filter(|t| t * length > COLLINEAR && (1.0 - t) * length > COLLINEAR),
        );
        cuts.sort_by(f64::total_cmp);
        let at = |t: f64| [0, 1, 2].map(|i| l.a[i] + (l.b[i] - l.a[i]) * t);
        let first = out.len();
        for c in cuts.windows(2).filter(|c| c[1] > c[0]) {
            let mid = at((c[0] + c[1]) / 2.0);
            let over = sides.iter().all(|e| {
                let (_, n) = e.frame();
                crate::elevation::contains(&own, [mid[0] - n[0] * 2.0, mid[1] - n[1] * 2.0])
            });
            let kind = if over { l.kind } else { kind };
            match out[first..].last_mut() {
                Some(x) if x.kind == kind => x.b = at(c[1]),
                _ => out.push(sk::Arc {
                    a: at(c[0]),
                    b: at(c[1]),
                    kind,
                }),
            }
        }
    }
    *lines = out;
}

trait LinesOrApex {
    fn lines_or_apex(&self, surface: &[RoofFacet]) -> Vec<sk::Arc>;
}

impl LinesOrApex for sk::Skeleton {
    /// Faîtages, ou le sommet le plus haut (pyramide) en faîtage de longueur nulle.
    fn lines_or_apex(&self, surface: &[RoofFacet]) -> Vec<sk::Arc> {
        let ridges: Vec<sk::Arc> = self
            .arcs
            .iter()
            .filter(|a| a.kind == ArcKind::Ridge)
            .cloned()
            .collect();
        if !ridges.is_empty() {
            return ridges;
        }
        let top = surface
            .iter()
            .flat_map(|f| f.pts.iter().copied())
            .max_by(|a, b| a[2].total_cmp(&b[2]));
        top.map(|p| {
            vec![sk::Arc {
                a: p,
                b: p,
                kind: ArcKind::Ridge,
            }]
        })
        .unwrap_or_default()
    }
}

/// Bord haut d'un toit à une pente.
fn highest(lines: &[sk::Arc]) -> [P3; 2] {
    let by = |l: &sk::Arc| {
        (
            (l.a[2] + l.b[2]).round(),
            crate::dist([l.a[0], l.a[1]], [l.b[0], l.b[1]]),
        )
    };
    let top = lines.iter().max_by(|x, y| {
        let (x, y) = (by(x), by(y));
        x.0.total_cmp(&y.0).then(x.1.total_cmp(&y.1))
    });
    top.map_or([[0.0; 3]; 2], |l| [l.a, l.b])
}

/// Faîtage le plus haut, puis le plus long.
fn main_ridge(ridges: &[sk::Arc]) -> [P3; 2] {
    let len = |a: &sk::Arc| (a.b[0] - a.a[0]).hypot(a.b[1] - a.a[1]);
    ridges
        .iter()
        .max_by(|x, y| {
            (x.a[2].max(x.b[2]))
                .total_cmp(&y.a[2].max(y.b[2]))
                .then(len(x).total_cmp(&len(y)))
        })
        .map_or([[0.0; 3]; 2], |r| [r.a, r.b])
}

/// Vrai si le mur `w` porte le côté en pignon `e` : le long de lui, à son nu.
fn gable_wall(w: &Wall, e: &OutlineEdge) -> bool {
    let len = w.length();
    if len < 1e-6 || w.category != WallCategory::Wall {
        return false;
    }
    let d = [(w.end[0] - w.start[0]) / len, (w.end[1] - w.start[1]) / len];
    let (ed, en) = e.frame();
    if (d[0] * ed[1] - d[1] * ed[0]).abs() > GABLE_ANGLE_DEG.to_radians().sin() {
        return false;
    }
    let mid = [(w.start[0] + w.end[0]) / 2.0, (w.start[1] + w.end[1]) / 2.0];
    let dist = en[0] * (mid[0] - e.a[0]) + en[1] * (mid[1] - e.a[1]);
    if dist < -GABLE_MARGIN || dist > w.thickness + GABLE_MARGIN {
        return false;
    }
    // Recouvrement le long du côté.
    let el = (e.b[0] - e.a[0]) * ed[0] + (e.b[1] - e.a[1]) * ed[1];
    let s0 = (w.start[0] - e.a[0]) * ed[0] + (w.start[1] - e.a[1]) * ed[1];
    let s1 = (w.end[0] - e.a[0]) * ed[0] + (w.end[1] - e.a[1]) * ed[1];
    s0.max(s1).min(el) - s0.min(s1).max(0.0) > 1.0
}

/// Partie du mur `w` que longent les côtés `edges`, en distances depuis son début.
fn along_wall<'a>(w: &Wall, edges: impl Iterator<Item = &'a OutlineEdge>) -> Option<[f64; 2]> {
    let d = crate::wall_edit::direction(w.start, w.end);
    let at = |q: Point| crate::dot(crate::sub(q, w.start), d).clamp(0.0, w.length());
    edges
        .map(|e| [at(e.a).min(at(e.b)), at(e.a).max(at(e.b))])
        .reduce(|x, y| [x[0].min(y[0]), x[1].max(y[1])])
}

/// Murs pignons prolongés (S15.4/REQ-07) : murs extérieurs le long d'un côté en pignon,
/// prolongés jusqu'à la sous-face de la toiture.
fn gables(
    p: &Project,
    level: &Level,
    outline: &[OutlineEdge],
    surface: &[RoofFacet],
    near: &[Neighbour],
) -> Vec<Gable> {
    let mut out: Vec<Gable> = Vec::new();
    let mut along: Vec<[f64; 2]> = Vec::new();
    let mut lengths: Vec<f64> = Vec::new();
    for w0 in level
        .walls
        .iter()
        .filter(|x| x.category == WallCategory::Wall)
    {
        let len = w0.length();
        if len < 1e-6 {
            continue;
        }
        let gable = |o: &[OutlineEdge]| {
            let mut own = o.iter().filter(|e| !e.inclined() && !e.against);
            own.find(|e| gable_wall(w0, e)).cloned()
        };
        let Some(side) = gable(outline) else {
            continue;
        };
        let wall_top = level.elevation + w0.height;
        // Sous-face le long du tracé : morceaux du dessus traversés.
        let frame = WallFrame::of(w0, &p.wall_types);
        // Un mur commun à deux annexes porte leurs deux toits, chacun jusqu'à son axe. Un toit qui ne
        // passe sur le mur que par son débord, ou par l'épaisseur d'un angle, ne le fait pas monter.
        let run = |o: &[OutlineEdge], party: bool| {
            let on = o
                .iter()
                .filter(|e| (e.party || !party) && gable_wall(w0, e));
            along_wall(w0, on).filter(|r| r[1] - r[0] > w0.thickness + COLLINEAR)
        };
        if !near.is_empty() && run(outline, false).is_none() {
            continue;
        }
        let shared =
            run(outline, true).is_some() && near.iter().any(|x| run(&x.outline, true).is_some());
        let axis = [0.0, len].map(|t| frame.at(t, (frame.lo + frame.hi) / 2.0));
        let [a, b] = if shared { axis } else { [w0.start, w0.end] };
        let (_, inner) = side.frame();
        let step = |q: Point, by: f64| [q[0] + inner[0] * by, q[1] + inner[1] * by];
        let nudge = if shared { 2.0 } else { 0.0 };
        let mut prof: Vec<Point> = Vec::new();
        // Pentes `[le long du mur, dans son épaisseur]` des morceaux traversés, d'un bout à l'autre.
        let mut slopes: Vec<(f64, [f64; 2])> = Vec::new();
        for f in surface {
            let plan = f.plan();
            if let Some([t0, t1]) = clip_segment_convex(step(a, nudge), step(b, nudge), &plan) {
                let pl = sk::plane_of(&f.pts);
                let along = |d: Point| pl[0] * d[0] + pl[1] * d[1];
                slopes.push((t0, [along(frame.d), along(frame.n)]));
                for t in [t0, t1] {
                    let q = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                    prof.push([t * len, pl[0] * q[0] + pl[1] * q[1] + pl[2] - f.vt]);
                }
            }
        }
        if prof.is_empty() {
            continue;
        }
        prof.sort_by(|x, y| x[0].total_cmp(&y[0]).then(x[1].total_cmp(&y[1])));
        prof.dedup_by(|x, y| (x[0] - y[0]).abs() < 1e-6 && (x[1] - y[1]).abs() < 1e-6);
        if shared {
            let its = |x: &Neighbour| {
                let y = underside_along(&x.surface, step(a, -nudge), step(b, -nudge));
                run(&x.outline, false).map_or(Vec::new(), |r| within(&y, r))
            };
            prof = run(outline, false).map_or(Vec::new(), |r| within(&prof, r));
            let others = || {
                near.iter()
                    .map(|x| (x, its(x)))
                    .filter(|(_, y)| !y.is_empty())
            };
            let peak = |y: &[Point]| y.iter().map(|q| q[1]).fold(f64::MIN, f64::max);
            // Le mur est prolongé une seule fois, avec le plus haut des toits.
            let own = peak(&prof);
            let theirs = others().any(|(x, y)| {
                let gap = peak(&y) - own;
                gable(&x.outline).is_some() && (gap > 1e-3 || (gap > -1e-3 && x.first))
            });
            if theirs {
                continue;
            }
            for (_, y) in others() {
                prof = highest_of(&prof, &y);
            }
        }
        let (t_lo, t_hi) = (prof[0][0], prof[prof.len() - 1][0]);
        let mut poly: Vec<Point> = vec![[t_lo, wall_top], [t_hi, wall_top]];
        poly.extend(prof.iter().rev().copied());
        let poly = dedup_ring(clip_above(&poly, wall_top));
        if poly.len() < 3 || poly.iter().all(|q| q[1] < wall_top + MIN_GABLE) {
            continue;
        }
        let poly = if signed_area(&poly) < 0.0 {
            poly.into_iter().rev().collect()
        } else {
            poly
        };
        slopes.sort_by(|x, y| x.0.total_cmp(&y.0));
        let ends = [slopes[0].1, slopes[slopes.len() - 1].1];
        // Un seul pan au-dessus du mur, et sa pente traverse l'épaisseur.
        let across = ends[0][1];
        let same = slopes.iter().all(|(_, s)| (s[1] - across).abs() < 1e-6);
        out.push(Gable {
            wall_id: w0.id,
            frame,
            outline: poly,
            base: wall_top,
            across: if same && !shared && across.abs() > 1e-6 {
                across
            } else {
                0.0
            },
            miters: Default::default(),
            lean: Vec::new(),
        });
        along.push([ends[0][0], ends[1][0]]);
        lengths.push(len);
    }
    // Au bout d'un mur commun, la façade continue devant l'annexe voisine : pas d'onglet.
    let runs_on = |k: usize, end: usize| {
        let q = out[k].frame.at([0.0, lengths[k]][end], 0.0);
        let on = |x: &Neighbour| top_near(&x.surface, q).is_some();
        near.iter().any(on)
    };
    let miters: Vec<_> = (0..out.len())
        .map(|k| {
            [0, 1].map(|end| match runs_on(k, end) {
                true => Default::default(),
                false => miter(&out, &lengths, k, end).map(|dt| [dt, dt * along[k][end]]),
            })
        })
        .collect();
    for (g, m) in out.iter_mut().zip(miters) {
        g.miters = m;
    }
    out
}

/// Sous-face du toit le long de `a → b` : points `[distance depuis a, altitude]`, dans l'ordre.
fn underside_along(surface: &[RoofFacet], a: Point, b: Point) -> Vec<Point> {
    let len = crate::dist(a, b);
    let mut out: Vec<Point> = Vec::new();
    for f in surface {
        let Some(cut) = clip_segment_convex(a, b, &f.plan()) else {
            continue;
        };
        let pl = sk::plane_of(&f.pts);
        out.extend(cut.map(|t| {
            let q = [0, 1].map(|i| a[i] + (b[i] - a[i]) * t);
            [t * len, pl[0] * q[0] + pl[1] * q[1] + pl[2] - f.vt]
        }));
    }
    out.sort_by(|x, y| x[0].total_cmp(&y[0]).then(x[1].total_cmp(&y[1])));
    out
}

/// Partie `[t0, t1]` d'un profil rangé par abscisse.
fn within(r: &[Point], [t0, t1]: [f64; 2]) -> Vec<Point> {
    let ends = [(t0, 1.0), (t1, -1.0)].map(|(t, side)| Some([t, beside(r, t, side)?]));
    let kept = r.iter().filter(|q| t0 < q[0] && q[0] < t1).copied();
    let [first, last] = ends;
    first.into_iter().chain(kept).chain(last).collect()
}

/// Hauteur du profil `r` juste avant (`side` négatif) ou juste après l'abscisse `t`. Deux profils qui
/// s'arrêtent au même endroit à un arrondi près vont jusqu'au même point.
fn beside(r: &[Point], t: f64, side: f64) -> Option<f64> {
    let (first, last) = (r.first()?[0], r.last()?[0]);
    if t + side < first || t + side > last {
        return None;
    }
    let t = t.clamp(first, last);
    let mut runs = r.windows(2).filter(|w| w[0][0] <= t && t <= w[1][0]);
    let k = if side < 0.0 {
        runs.next()
    } else {
        runs.next_back()
    }?;
    let run = k[1][0] - k[0][0];
    Some(match run > 1e-6 {
        true => k[0][1] + (k[1][1] - k[0][1]) * (t - k[0][0]) / run,
        false => k[0][1].max(k[1][1]),
    })
}

/// Écart sous lequel deux abscisses d'un profil sont confondues, en mm.
const SAME_T: f64 = 0.01;

/// Plus haut de deux profils rangés par abscisse ; là où un seul existe, c'est lui, et le mur a une
/// marche là où l'autre s'arrête.
fn highest_of(a: &[Point], b: &[Point]) -> Vec<Point> {
    let mut ts: Vec<f64> = a.iter().chain(b).map(|q| q[0]).collect();
    ts.sort_by(f64::total_cmp);
    ts.dedup_by(|x, y| (*x - *y).abs() < 1e-6);
    let gap = |t: f64, side: f64| Some(beside(a, t, side)? - beside(b, t, side)?);
    let cross: Vec<f64> = (ts.windows(2))
        .filter_map(|w| {
            let (x, y) = (gap(w[0], 1.0)?, gap(w[1], -1.0)?);
            (x * y < 0.0).then(|| w[0] + (w[1] - w[0]) * x / (x - y))
        })
        .collect();
    ts.extend(cross);
    ts.sort_by(f64::total_cmp);
    let mut out: Vec<Point> = Vec::new();
    // Des abscisses confondues à un arrondi près ne font qu'une verticale.
    for same_t in ts.chunk_by(|x, y| y - x < SAME_T) {
        let ends = [(same_t[0], -1.0), (same_t[same_t.len() - 1], 1.0)];
        for (t, side) in ends {
            let tops = [beside(a, t, side), beside(b, t, side)];
            let Some(z) = tops.into_iter().flatten().reduce(f64::max) else {
                continue;
            };
            let q = [ends[0].0, z];
            let same = |x: &Point| (x[0] - q[0]).abs() < 1e-6 && (x[1] - z).abs() < 1e-6;
            if !out.last().is_some_and(same) {
                out.push(q);
            }
        }
    }
    out
}

/// Décalages, le long du mur prolongé `k`, de son bout `end` sur ses faces `lo` et `hi`, pour
/// rejoindre en onglet le seul autre mur prolongé qui s'y raccorde ; nuls s'il n'y en a pas.
fn miter(gables: &[Gable], lengths: &[f64], k: usize, end: usize) -> [f64; 2] {
    let at = |i: usize, e: usize| {
        gables[i]
            .frame
            .at(if e == 0 { 0.0 } else { lengths[i] }, 0.0)
    };
    let tall = |i: usize, e: usize| {
        let t = if e == 0 { 0.0 } else { lengths[i] };
        (gables[i].heights_at(t)).is_some_and(|[_, z]| z > gables[i].base + MIN_GABLE)
    };
    let (here, own) = (at(k, end), &gables[k].frame);
    let mut near = (0..gables.len())
        .filter(|i| *i != k)
        .flat_map(|i| [(i, 0), (i, 1)])
        .filter(|(i, e)| crate::dist(at(*i, *e), here) < 1.0);
    let (Some((i, e)), None) = (near.next(), near.next()) else {
        return [0.0; 2];
    };
    let other = &gables[i].frame;
    let turn = other.n[0] * own.d[0] + other.n[1] * own.d[1];
    if !tall(k, end) || !tall(i, e) || turn.abs() < MITER_TURN {
        return [0.0; 2];
    }
    // Les murs se suivent : même face ; ils se font face ou se tournent le dos : faces croisées.
    let (lo, hi) = if e == end {
        (other.hi, other.lo)
    } else {
        (other.lo, other.hi)
    };
    let cos = other.n[0] * own.n[0] + other.n[1] * own.n[1];
    [(own.lo, lo), (own.hi, hi)].map(|(mine, its)| (its - cos * mine) / turn)
}

/// Intervalle `[t0, t1]` de `t ∈ [0, 1]` où le segment `a → b` est dans le polygone convexe
/// trigonométrique.
pub(crate) fn clip_segment_convex(a: Point, b: Point, poly: &[Point]) -> Option<[f64; 2]> {
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    let n = poly.len();
    if n < 3 {
        return None;
    }
    let d = [b[0] - a[0], b[1] - a[1]];
    for k in 0..n {
        let (p, q) = (poly[k], poly[(k + 1) % n]);
        let e = [q[0] - p[0], q[1] - p[1]];
        // Intérieur : e × (x − p) ≥ 0.
        let f0 = e[0] * (a[1] - p[1]) - e[1] * (a[0] - p[0]);
        let df = e[0] * d[1] - e[1] * d[0];
        if df.abs() < 1e-12 {
            if f0 < -1e-6 {
                return None;
            }
            continue;
        }
        let t = -f0 / df;
        if df > 0.0 {
            t0 = t0.max(t);
        } else {
            t1 = t1.min(t);
        }
    }
    (t1 - t0 > 1e-9).then_some([t0, t1])
}

/// Polygone plan 3D coupé au demi-plan en plan à gauche de `p → q` (ou à droite si `!left`).
fn clip_half(pts: &[P3], p: Point, q: Point, left: bool) -> Vec<P3> {
    let e = [q[0] - p[0], q[1] - p[1]];
    let side = |x: &P3| {
        let s = e[0] * (x[1] - p[1]) - e[1] * (x[0] - p[0]);
        if left {
            s
        } else {
            -s
        }
    };
    let n = pts.len();
    let mut out = Vec::new();
    for k in 0..n {
        let (a, b) = (pts[k], pts[(k + 1) % n]);
        let (sa, sb) = (side(&a), side(&b));
        if sa >= -1e-9 {
            out.push(a);
        }
        if (sa >= -1e-9) != (sb >= -1e-9) {
            let t = sa / (sa - sb);
            out.push([
                a[0] + t * (b[0] - a[0]),
                a[1] + t * (b[1] - a[1]),
                a[2] + t * (b[2] - a[2]),
            ]);
        }
    }
    out
}

fn plan_area3(pts: &[P3]) -> f64 {
    let n = pts.len();
    (0..n)
        .map(|k| {
            let (a, b) = (pts[k], pts[(k + 1) % n]);
            a[0] * b[1] - a[1] * b[0]
        })
        .sum::<f64>()
        / 2.0
}

/// Contour sans sommets confondus ni pointes d'aire nulle, laissés par une coupe qui passe à un
/// cheveu d'un sommet : une pointe donnerait un chant au toit là où il est percé.
fn unspiked(mut pts: Vec<P3>) -> Vec<P3> {
    let mut k = 0;
    let mut kept = 0;
    while pts.len() >= 3 && kept < pts.len() {
        let n = pts.len();
        k %= n;
        let (a, b, c) = (pts[(k + n - 1) % n], pts[k], pts[(k + 1) % n]);
        let (u, v) = ([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]);
        let (lu, lv) = (u[0].hypot(u[1]), v[0].hypot(v[1]));
        let folded = (u[0] * v[1] - u[1] * v[0]).abs() < 1e-6 * lu.max(lv)
            && u[0] * v[0] + u[1] * v[1] < 0.0;
        if lu < 1e-6 || folded {
            pts.remove(k);
            k = k.max(1) - 1;
            kept = 0;
        } else {
            k += 1;
            kept += 1;
        }
    }
    pts
}

/// Polygone plan convexe moins un trou convexe trigonométrique (en plan) : morceaux convexes.
pub(crate) fn subtract_convex(pts: &[P3], hole: &[Point]) -> Vec<Vec<P3>> {
    let n = hole.len();
    let mut out = Vec::new();
    let mut rest = pts.to_vec();
    for k in 0..n {
        let (p, q) = (hole[k], hole[(k + 1) % n]);
        let outside = unspiked(clip_half(&rest, p, q, false));
        if outside.len() >= 3 && plan_area3(&outside).abs() > 1e-3 {
            out.push(outside);
        }
        rest = clip_half(&rest, p, q, true);
        if rest.len() < 3 {
            break;
        }
    }
    out
}

/// Polygone `[t, z]` coupé au demi-plan `z ≥ bound` (Sutherland et Hodgman).
fn clip_above(poly: &[Point], bound: f64) -> Vec<Point> {
    let n = poly.len();
    let mut out = Vec::new();
    for k in 0..n {
        let (a, b) = (poly[k], poly[(k + 1) % n]);
        let (ia, ib) = (a[1] >= bound - 1e-9, b[1] >= bound - 1e-9);
        if ia {
            out.push(a);
        }
        if ia != ib {
            let t = (bound - a[1]) / (b[1] - a[1]);
            out.push([a[0] + t * (b[0] - a[0]), bound]);
        }
    }
    out
}

/// Pente par défaut du toit d'une lucarne, en degrés.
pub fn dormer_slope(kind: DormerKind, pan_slope: f64) -> f64 {
    match kind {
        DormerKind::Gable | DormerKind::Hip | DormerKind::HalfHip => 45.0,
        DormerKind::Pediment => 30.0,
        DormerKind::Shed | DormerKind::Trapezoid => (pan_slope / 3.0).max(5.0),
        DormerKind::Reverse => 15.0,
        // Toit courbe, ou pente donnée par les dimensions.
        DormerKind::Arched | DormerKind::Oculus | DormerKind::Vent => 0.0,
    }
}

/// Pente des joues d'une lucarne trapèze, en degrés (choix du projet).
const CHEEK_SLOPE_DEG: f64 = 60.0;

/// Débord par défaut d'une normande devant sa façade, en mm (S15.11/REQ-02).
pub const FRONT_OVERHANG: f64 = 300.0;

/// Hauteur du fronton au-dessus du toit qu'il cache, et son épaisseur, en mm (choix du projet).
const PEDIMENT_RISE: f64 = 100.0;
const PEDIMENT_DEPTH: f64 = 200.0;

/// Ce que la joue inclinée d'une trapèze ajoute de chaque côté, au pied de la façade.
fn cheek_spread(height: f64) -> f64 {
    height / CHEEK_SLOPE_DEG.to_radians().tan()
}

/// Demi-largeur d'une lucarne au pied de sa façade.
fn foot_half(d: &plancraft_model::Dormer) -> f64 {
    d.width / 2.0
        + match d.kind {
            DormerKind::Trapezoid => cheek_spread(d.height),
            DormerKind::Oculus => OCULUS_BAND,
            _ => 0.0,
        }
}

/// Largeur de la façade autour de la baie d'un œil-de-bœuf, en mm (choix du projet).
const OCULUS_BAND: f64 = 100.0;

/// Toit courbe d'une lucarne bombée ou d'un œil-de-bœuf : hauteur de sa naissance au-dessus du
/// pied de la façade, et profil de droite à gauche au-dessus d'elle.
fn vault(d: &plancraft_model::Dormer) -> (f64, Vec<Point>) {
    let w = foot_half(d);
    if d.kind == DormerKind::Oculus {
        let h = d.height / 2.0 + OCULUS_BAND;
        let mut arc = half_ellipse(w, h);
        arc.push([-w, 0.0]);
        (h, arc)
    } else {
        (d.height, arc_profile(w, d.rise.unwrap_or(d.width / 4.0)))
    }
}

/// Demi-ellipse de demi-axes `a` et `b`, de droite à gauche, sans son dernier point : à moins de
/// [`ARC_TOLERANCE`] de la courbe.
fn half_ellipse(a: f64, b: f64) -> Vec<Point> {
    let step = 2.0 * (1.0 - ARC_TOLERANCE / a.max(b)).clamp(-1.0, 1.0).acos();
    let n = 2 * ((std::f64::consts::FRAC_PI_2 / step).ceil() as usize).clamp(3, 32);
    (0..n)
        .map(|k| {
            let t = std::f64::consts::PI * k as f64 / n as f64;
            [a * t.cos(), b * t.sin()]
        })
        .collect()
}

/// Demi-croupe d'une normande : hauteur de son bord bas au-dessus de l'égout de la lucarne, et
/// débord devant la façade. Elle part à mi-hauteur du faîtage, plus haut quand le pan rejoint le
/// faîtage avant elle.
fn half_hip(d: &plancraft_model::Dormer, ta: f64, tb: f64) -> (f64, f64) {
    let out = d.front_overhang.unwrap_or(FRONT_OVERHANG);
    let r = d.width / 2.0 * tb;
    let ridge = (d.height + r) / ta;
    ((r / 2.0).max(r - tb * (0.9 * ridge + out)), out)
}

/// Écart au plus entre un arc et ses facettes, en mm.
const ARC_TOLERANCE: f64 = 5.0;

/// Arc de cercle de corde `2 w` et de flèche `rise`, de droite à gauche : points
/// `[abscisse, hauteur au-dessus de la corde]`, à moins de [`ARC_TOLERANCE`] de l'arc.
fn arc_profile(w: f64, rise: f64) -> Vec<Point> {
    let radius = (w * w + rise * rise) / (2.0 * rise);
    let half = 2.0 * (rise / w).atan();
    let step = 2.0 * (1.0 - ARC_TOLERANCE / radius).clamp(-1.0, 1.0).acos();
    // Pair : un point au sommet.
    let n = 2 * ((half / step).ceil() as usize).clamp(3, 32);
    (0..=n)
        .map(|k| {
            if k == 0 || k == n {
                return [if k == 0 { w } else { -w }, 0.0];
            }
            let a = half * (1.0 - 2.0 * k as f64 / n as f64);
            [radius * a.sin(), radius * a.cos() - (radius - rise)]
        })
        .collect()
}

/// Emprise d'une lucarne dans le repère du pan : `(s le long de l'égout, u vers le haut du
/// pan)`, et profondeurs utiles ; `None` si le toit de la lucarne ne rejoint pas le pan.
fn dormer_shape(d: &plancraft_model::Dormer, alpha: f64, beta: f64) -> Option<Vec<Point>> {
    let (kind, width, height) = (d.kind, d.width, d.height);
    let (ta, tb) = (alpha.to_radians().tan(), beta.to_radians().tan());
    let w = width / 2.0;
    Some(match kind {
        DormerKind::Shed => {
            if ta - tb < 1e-6 {
                return None;
            }
            let d = height / (ta - tb);
            vec![[-w, 0.0], [w, 0.0], [w, d], [-w, d]]
        }
        DormerKind::Reverse => {
            let d = height / (ta + tb);
            vec![[-w, 0.0], [w, 0.0], [w, d], [-w, d]]
        }
        DormerKind::Arched | DormerKind::Oculus => {
            let (spring, crest) = vault(d);
            let w = foot_half(d);
            let mut ring = vec![[-w, 0.0], [w, 0.0]];
            ring.extend(crest.iter().map(|q| [q[0], (spring + q[1]) / ta]));
            ring
        }
        DormerKind::Vent => vec![[-w, 0.0], [w, 0.0], [0.0, height / ta]],
        DormerKind::Trapezoid => {
            if ta - tb < 1e-6 {
                return None;
            }
            let d = height / (ta - tb);
            let foot = w + cheek_spread(height);
            vec![[-foot, 0.0], [foot, 0.0], [w, d], [-w, d]]
        }
        DormerKind::Gable | DormerKind::HalfHip | DormerKind::Pediment => {
            let r = w * tb;
            let de = height / ta;
            let dr = (height + r) / ta;
            vec![[-w, 0.0], [w, 0.0], [w, de], [0.0, dr], [-w, de]]
        }
        DormerKind::Hip => {
            let de = height / ta;
            let dr = (height + w * tb) / ta;
            // Marge d'arrondi : deux sommets confondus fausseraient le percement du pan.
            if dr >= w - 1e-6 {
                vec![[-w, 0.0], [w, 0.0], [w, de], [0.0, dr], [-w, de]]
            } else {
                // Lucarne trop basse pour avoir un faîtage : la croupe rejoint le pan avant.
                let df = height / (ta - tb);
                let s = w - df;
                vec![[-w, 0.0], [w, 0.0], [w, de], [s, df], [-s, df], [-w, de]]
            }
        }
    })
}

/// Distance au plus, en mm, entre la façade d'une lucarne et le mur dont la baie monte dedans.
const DORMER_WALL_MARGIN: f64 = 300.0;

/// Hauteur, en mm, à partir de laquelle une baie du mur qui monte dans une lucarne en est la
/// baie : la lucarne n'a plus de vitrage propre. En dessous, elle l'affleure seulement.
const DORMER_BAY_RISE: f64 = 50.0;

/// Baie d'un mur de façade qui monte dans une lucarne, dans le repère de la lucarne : abscisses le
/// long de l'égout et altitudes.
struct Bay {
    s: [f64; 2],
    z: [f64; 2],
    /// Faces extérieure et intérieure du mur derrière la façade de la lucarne, en mm (négatif : le
    /// mur est devant).
    depths: [f64; 2],
    /// Étendue du mur.
    wall: [f64; 2],
    /// Part sous le pan, qu'elle traverse.
    below: bool,
    /// Monte assez dans la lucarne pour en être la baie.
    crowned: bool,
    /// Altitude du haut de l'ouverture, coffre extérieur compris.
    full: f64,
}

/// Façade d'une lucarne au-dessus de sa fenêtre, en mm : linteau et sablière. Choix du projet, d'après
/// les croquis cotés de la fiche conseil C11 (2020) de l'UDAP de Savoie et Haute-Savoie, indicative : la
/// fenêtre y monte jusque sous la pièce de bois du haut.
const ABOVE_BAY: f64 = 200.0;
/// Jeu, en mm, entre la fenêtre et le dessous d'un petit toit épais.
const UNDER_ROOF: f64 = 50.0;
/// Jeu, en mm, derrière la face intérieure du mur où la baie reste dégagée.
const INSIDE: f64 = 10.0;

/// Hauteur de la lucarne pendante `d` juste au-dessus des baies du mur qui montent dans elle ; `None` si
/// aucune n'y monte, ou si sa forme a ses propres proportions.
pub fn bay_height(
    p: &Project,
    level: &Level,
    d: &plancraft_model::Dormer,
    pan: &Pan,
    e: &OutlineEdge,
) -> Option<f64> {
    let shaped = matches!(d.kind, DormerKind::Oculus | DormerKind::Vent);
    if shaped || d.placement != DormerPlacement::Hanging {
        return None;
    }
    let mut bays = crowned_bays(p, level, d, pan, e);
    bays.retain(|b| b.crowned);
    let top = bays.iter().map(|b| b.full).max_by(f64::total_cmp)?;
    let beta = (d.slope_deg).unwrap_or_else(|| dormer_slope(d.kind, pan.slope_deg));
    let rise = beta.to_radians().tan();
    let roof = d.roof_thickness.unwrap_or(0.0) / beta.to_radians().cos();
    let above = top + ABOVE_BAY.max(roof + UNDER_ROOF);
    // Dans un mur épais, le pan rattrape la lucarne avant la face intérieure : elle monte assez pour que
    // la baie reste dégagée sur toute sa largeur.
    let (dir, inward) = e.frame();
    let through = bays
        .iter()
        .flat_map(|b| b.s.map(|s| (s, b.depths[1] + INSIDE)));
    let through = through.map(|(s, deep)| {
        let q = [0, 1].map(|k| d.position[k] + dir[k] * s + inward[k] * deep);
        let gain = match d.kind {
            DormerKind::Shed | DormerKind::Trapezoid => deep * rise,
            DormerKind::Reverse => -deep * rise,
            DormerKind::Arched => 0.0,
            _ => (d.width / 2.0 - s.abs()).max(0.0) * rise,
        };
        pan.top(q) - gain
    });
    let z = through.fold(above, f64::max);
    Some(((z - pan.top(d.position)) * 10.0).round() / 10.0)
}

/// Baies du mur de façade qui montent au-dessus du pan, au droit de la lucarne. Porte, fenêtre ou
/// ouverture libre, la baie reste visible dans la façade percée. Ne comptent ni les niches, ni les
/// cloisons, ni un mur intérieur parallèle derrière la façade.
fn crowned_bays(
    p: &Project,
    level: &Level,
    d: &plancraft_model::Dormer,
    pan: &Pan,
    e: &OutlineEdge,
) -> Vec<Bay> {
    let (dir, inward) = e.frame();
    let sin_max = GABLE_ANGLE_DEG.to_radians().sin();
    let local = |q: Point| {
        let v = [q[0] - d.position[0], q[1] - d.position[1]];
        [
            v[0] * dir[0] + v[1] * dir[1],
            v[0] * inward[0] + v[1] * inward[1],
        ]
    };
    // Murs parallèles à l'égout, à portée de la lucarne : tracé le long de l'égout et profondeurs
    // de la face extérieure et de la face intérieure.
    let walls: Vec<(&Wall, WallFrame, [f64; 2], [f64; 2])> = level
        .walls
        .iter()
        .filter(|w| w.category == WallCategory::Wall && w.length() > 1e-6)
        .filter_map(|w| {
            let len = w.length();
            let u = [(w.end[0] - w.start[0]) / len, (w.end[1] - w.start[1]) / len];
            if (u[0] * dir[1] - u[1] * dir[0]).abs() > sin_max {
                return None;
            }
            let frame = WallFrame::of(w, &p.wall_types);
            let (a, b) = (local(w.start)[0], local(w.end)[0]);
            let face = |off: f64| local(frame.at(len / 2.0, off))[1];
            let (lo, hi) = (face(frame.lo), face(frame.hi));
            (local(frame.at(len / 2.0, 0.0))[1].abs() <= w.thickness + DORMER_WALL_MARGIN)
                .then_some((w, frame, [a.min(b), a.max(b)], [lo.min(hi), lo.max(hi)]))
        })
        .collect();
    let foot = pan.top(d.position);
    let mut out = Vec::new();
    for (w, frame, wall, depths) in &walls {
        // Pied de la lucarne, ou dessus du pan au nu du mur quand le mur est devant elle.
        let back = depths[0].min(0.0);
        let base = pan.top([
            d.position[0] + inward[0] * back,
            d.position[1] + inward[1] * back,
        ]);
        for o in &w.openings {
            let [s, _] = local(frame.at(o.offset + o.width / 2.0, 0.0));
            let top = level.elevation + o.head_height();
            // Un autre mur passe devant : celui-ci n'est pas la façade.
            let hidden = walls.iter().any(|(other, _, span, dep)| {
                other.id != w.id && span[0] < s && s < span[1] && dep[1] <= depths[0] + 1.0
            });
            if s.abs() >= d.width / 2.0 || top < base + 1.0 || hidden {
                continue;
            }
            let (a, b) = (
                local(frame.at(o.offset, 0.0))[0],
                local(frame.at(o.offset + o.width, 0.0))[0],
            );
            out.push(Bay {
                s: [a.min(b), a.max(b)],
                z: [level.elevation + o.sill, top],
                depths: *depths,
                wall: *wall,
                below: level.elevation + o.sill < base,
                crowned: top >= foot + DORMER_BAY_RISE,
                full: top.max(level.elevation + o.top()),
            });
        }
    }
    out
}

/// Prolonge les baies du mur dans la lucarne : façade percée à leur droit, tableaux jusqu'à la
/// face du mur. La lucarne ne garde son vitrage, au-dessus, que si les baies ne font que
/// l'affleurer. Une baie qui part sous le pan interrompt aussi l'égout, au droit du mur qui la
/// porte ; derrière ce mur, le pan continue jusqu'à la lucarne.
fn pierce(
    g: &mut DormerGeometry,
    d: &plancraft_model::Dormer,
    pan: &Pan,
    e: &OutlineEdge,
    bays: &[Bay],
) {
    let (dir, inward) = e.frame();
    let foot = pan.top(d.position);
    let depth_of =
        |q: Point| (q[0] - d.position[0]) * inward[0] + (q[1] - d.position[1]) * inward[1];
    // Repère de la façade : abscisse vers la droite et altitude, vues de l'extérieur.
    let flat = |q: &P3| {
        let s = (q[0] - d.position[0]) * dir[0] + (q[1] - d.position[1]) * dir[1];
        [s, q[2], 0.0]
    };
    let at = |q: P3, u: f64| {
        [
            d.position[0] + dir[0] * q[0] + inward[0] * u,
            d.position[1] + dir[1] * q[0] + inward[1] * u,
            q[1],
        ]
    };
    let faces = std::mem::take(&mut g.faces);
    g.edges.clear();
    for (kind, f) in faces {
        if kind == DormerPart::Glass {
            if bays.iter().any(|b| b.crowned) {
                continue;
            }
            // Bas du vitrage au-dessus des baies.
            let low = bays
                .iter()
                .map(|b| b.z[1] + 0.1 * d.height)
                .fold(f64::NEG_INFINITY, f64::max);
            let glass: Vec<P3> = f.iter().map(|q| [q[0], q[1], q[2].max(low)]).collect();
            g.edges.extend(ring_edges(&glass));
            g.faces.push((kind, glass));
            continue;
        }
        let front =
            kind == DormerPart::Wall && f.iter().all(|q| depth_of([q[0], q[1]]).abs() < 1e-6);
        if !front {
            let ring = ring_edges(&f).into_iter();
            g.edges.extend(ring.filter(|x| !is_joint(&g.joints, x)));
            g.faces.push((kind, f));
            continue;
        }
        let whole: Vec<P3> = f.iter().map(flat).collect();
        // Baie et profondeur des tableaux : jusqu'à la face du mur, derrière ou devant.
        let holes: Vec<(Vec<Point>, f64)> = bays
            .iter()
            .map(|b| {
                let ring = vec![
                    [b.s[0], b.z[0]],
                    [b.s[1], b.z[0]],
                    [b.s[1], b.z[1]],
                    [b.s[0], b.z[1]],
                ];
                let depth = if b.depths[0] > 1.0 {
                    b.depths[0]
                } else {
                    b.depths[1].min(0.0)
                };
                (ring, depth)
            })
            .collect();
        let mut pieces = vec![whole.clone()];
        for (hole, _) in &holes {
            pieces = pieces
                .iter()
                .flat_map(|x| subtract_convex(x, hole))
                .collect();
        }
        for piece in pieces {
            let ring = piece.iter().map(|q| at(*q, 0.0)).collect();
            g.faces.push((DormerPart::Wall, ring));
        }
        // Contour de la façade, interrompu par les baies.
        for [a, b] in ring_edges(&whole) {
            let mut kept = vec![[0.0, 1.0]];
            for (hole, _) in &holes {
                if let Some([t0, t1]) = clip_segment_convex([a[0], a[1]], [b[0], b[1]], hole) {
                    kept = crate::framing::cut(&kept, t0, t1);
                }
            }
            let on = |t: f64| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, 0.0];
            for [t0, t1] in kept {
                g.edges.push([at(on(t0), 0.0), at(on(t1), 0.0)]);
            }
        }
        // Bords des baies et tableaux.
        for (hole, depth) in &holes {
            let mut void = whole.clone();
            for k in 0..hole.len() {
                void = clip_half(&void, hole[k], hole[(k + 1) % hole.len()], true);
            }
            if void.len() < 3 {
                continue;
            }
            for [a, b] in ring_edges(&void) {
                let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
                let outer = ring_edges(&whole).iter().any(|[p, q]| {
                    let v = [q[0] - p[0], q[1] - p[1]];
                    let off = v[0] * (mid[1] - p[1]) - v[1] * (mid[0] - p[0]);
                    off.abs() < 1e-6 * v[0].hypot(v[1])
                });
                let on_pan = |q: &P3| (q[1] - foot).abs() < 1e-6;
                if (outer && *depth > -1.0) || (on_pan(&a) && on_pan(&b)) {
                    continue;
                }
                if !outer {
                    g.edges.push([at(a, 0.0), at(b, 0.0)]);
                }
                if depth.abs() > 1.0 {
                    // Fond du tableau ; devant la lucarne, son pied descend avec le pan.
                    let far = |q: P3| {
                        let mut x = at(q, *depth);
                        if *depth < 0.0 && on_pan(&q) {
                            x[2] = pan.top([x[0], x[1]]);
                        }
                        x
                    };
                    // Tournée vers le vide de la baie, à gauche de `a → b`.
                    let mut quad = vec![at(a, 0.0), at(b, 0.0), far(b), far(a)];
                    if *depth < 0.0 {
                        quad.reverse();
                    }
                    g.edges.extend(ring_edges(&quad));
                    g.faces.push((DormerPart::Wall, quad));
                }
            }
        }
    }
    // Passages jusqu'à l'égout, au droit des murs percés, jusqu'à leur dos ou à la lucarne.
    let low = pan
        .pieces
        .iter()
        .flatten()
        .map(|q| depth_of(*q))
        .fold(0.0, f64::min);
    let w = foot_half(d);
    let mut free = vec![[-w, w]];
    for b in bays.iter().filter(|b| b.below) {
        let back = b.depths[1].min(0.0);
        for [s0, s1] in &free {
            let (s0, s1) = (s0.max(b.wall[0]), s1.min(b.wall[1]));
            if s1 - s0 <= 1.0 {
                continue;
            }
            let on = |s: f64, u: f64| {
                let q = at([s, 0.0, 0.0], u);
                [q[0], q[1]]
            };
            g.crossings.push([on(s0, 0.0), on(s1, 0.0)]);
            if back - low > 1.0 {
                g.notches
                    .push(vec![on(s0, low), on(s1, low), on(s1, back), on(s0, back)]);
            }
        }
        free = crate::framing::cut(&free, b.wall[0], b.wall[1]);
    }
}

/// Mur du niveau le long de l'égout `e` : ses deux bouts le long de l'égout, et le repère du mur.
fn along_eave(p: &Project, w: &Wall, e: &OutlineEdge) -> Option<([f64; 2], WallFrame)> {
    let len = w.length();
    if w.category != WallCategory::Wall || len <= 1e-6 {
        return None;
    }
    let (dir, _) = e.frame();
    let v = [(w.end[0] - w.start[0]) / len, (w.end[1] - w.start[1]) / len];
    if (v[0] * dir[1] - v[1] * dir[0]).abs() > GABLE_ANGLE_DEG.to_radians().sin() {
        return None;
    }
    let along = |q: Point| (q[0] - e.a[0]) * dir[0] + (q[1] - e.a[1]) * dir[1];
    Some((
        [along(w.start), along(w.end)],
        WallFrame::of(w, &p.wall_types),
    ))
}

/// Profondeur, depuis l'égout `e`, de la face extérieure du mur à l'abscisse `s`.
fn outer_depth(w: &Wall, [a, b]: [f64; 2], f: &WallFrame, e: &OutlineEdge, s: f64) -> f64 {
    let (_, inward) = e.frame();
    let depth = |q: Point| (q[0] - e.a[0]) * inward[0] + (q[1] - e.a[1]) * inward[1];
    let t = w.length() * (s - a) / (b - a);
    depth(f.at(t, f.lo)).min(depth(f.at(t, f.hi)))
}

/// Mur de façade qui porte une lucarne pendante, et la lucarne ramenée à son nu extérieur
/// (S15.6/REQ-01) ; `None` si aucun mur ne longe l'égout à cet endroit.
pub fn hanging<'a>(
    p: &Project,
    level: &'a Level,
    d: &plancraft_model::Dormer,
    pan: &Pan,
    e: &OutlineEdge,
) -> Option<(plancraft_model::Dormer, &'a Wall)> {
    let (dir, inward) = e.frame();
    let s = (d.position[0] - e.a[0]) * dir[0] + (d.position[1] - e.a[1]) * dir[1];
    let (w, u) = level
        .walls
        .iter()
        .filter_map(|w| {
            let (ends, f) = along_eave(p, w, e)?;
            if s < ends[0].min(ends[1]) || s > ends[0].max(ends[1]) {
                return None;
            }
            let outer = outer_depth(w, ends, &f, e, s);
            // Au bord du contour porteur, à une épaisseur près : pas un mur intérieur.
            (outer.abs() <= w.thickness).then_some((w, outer))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))?;
    let mut d = d.clone();
    d.position = [
        e.a[0] + dir[0] * s + inward[0] * u,
        e.a[1] + dir[1] * s + inward[1] * u,
    ];
    pan.contains(d.position).then_some((d, w))
}

/// Écart admis entre les faces extérieures de deux murs d'une même façade, en mm : celui d'un
/// relevé.
const ALIGNED: f64 = 10.0;

/// Murs dans l'alignement de `main` sous la largeur de la lucarne `d`, lui compris : une façade
/// en plusieurs murs monte tout entière jusqu'à elle.
fn aligned_walls<'a>(
    p: &Project,
    level: &'a Level,
    d: &plancraft_model::Dormer,
    e: &OutlineEdge,
    main: &'a Wall,
) -> Vec<&'a Wall> {
    let (dir, inward) = e.frame();
    let v = [d.position[0] - e.a[0], d.position[1] - e.a[1]];
    let s = v[0] * dir[0] + v[1] * dir[1];
    let u = v[0] * inward[0] + v[1] * inward[1];
    let half = foot_half(d);
    let others = level.walls.iter().filter(|w| {
        w.id != main.id
            && along_eave(p, w, e).is_some_and(|(ends, f)| {
                let (lo, hi) = (
                    ends[0].min(ends[1]).max(s - half),
                    ends[0].max(ends[1]).min(s + half),
                );
                hi - lo > 1.0 && (outer_depth(w, ends, &f, e, (lo + hi) / 2.0) - u).abs() <= ALIGNED
            })
    });
    std::iter::once(main).chain(others).collect()
}

/// Interrompt l'égout devant le mur `w`, sous la lucarne pendante `d`, là où une baie ne l'a pas
/// déjà fait.
fn cross_eave(
    p: &Project,
    d: &plancraft_model::Dormer,
    pan: &Pan,
    e: &OutlineEdge,
    w: &Wall,
    g: &mut DormerGeometry,
) {
    let Some((ends, _)) = along_eave(p, w, e) else {
        return;
    };
    let (dir, inward) = e.frame();
    let local = |q: Point| {
        let v = [q[0] - d.position[0], q[1] - d.position[1]];
        [
            v[0] * dir[0] + v[1] * dir[1],
            v[0] * inward[0] + v[1] * inward[1],
        ]
    };
    let at = |s: f64, u: f64| {
        [
            d.position[0] + dir[0] * s + inward[0] * u,
            d.position[1] + dir[1] * s + inward[1] * u,
        ]
    };
    let origin = local(e.a)[0];
    let half = foot_half(d);
    let (lo, hi) = (
        (origin + ends[0].min(ends[1])).max(-half),
        (origin + ends[0].max(ends[1])).min(half),
    );
    if hi - lo <= 1.0 {
        return;
    }
    let mut free = vec![[lo, hi]];
    for c in &g.crossings {
        let [a, b] = c.map(|q| local(q)[0]);
        free = crate::framing::cut(&free, a.min(b), a.max(b));
    }
    let low = pan
        .pieces
        .iter()
        .flatten()
        .map(|q| local(*q)[1])
        .fold(0.0, f64::min);
    for [s0, s1] in free {
        if s1 - s0 <= 1.0 {
            continue;
        }
        g.crossings.push([at(s0, 0.0), at(s1, 0.0)]);
        if low < -1.0 {
            g.notches
                .push(vec![at(s0, low), at(s1, low), at(s1, 0.0), at(s0, 0.0)]);
        }
    }
}

/// Prolonge le mur `w` jusqu'à la lucarne pendante `d`, sur sa largeur, baies percées ; `None`
/// s'il monte déjà aussi haut qu'elle. À un coin, il va jusqu'à la face extérieure du mur d'angle.
/// Un mur plus épais que la lucarne n'est profonde s'arrête derrière elle sous le pan.
fn rise(
    p: &Project,
    level: &Level,
    d: &plancraft_model::Dormer,
    pan: &Pan,
    e: &OutlineEdge,
    w: &Wall,
) -> Option<WallRise> {
    let (dir, inward) = e.frame();
    let frame = WallFrame::of(w, &p.wall_types);
    let base = level.elevation + w.height;
    let foot = pan.top(d.position);
    let half = d.width / 2.0;
    let spread = foot_half(d) - half;
    let at = |s: f64, u: f64| {
        [
            d.position[0] + dir[0] * s + inward[0] * u,
            d.position[1] + dir[1] * s + inward[1] * u,
        ]
    };
    let t_of = |s: f64| {
        let q = at(s, 0.0);
        (q[0] - frame.origin[0]) * frame.d[0] + (q[1] - frame.origin[1]) * frame.d[1]
    };
    let tb = d
        .slope_deg
        .unwrap_or_else(|| dormer_slope(d.kind, pan.slope_deg))
        .to_radians()
        .tan();
    // Profondeur où le toit de la lucarne rejoint le pan, au plus près de la façade.
    let thickness = frame.hi - frame.lo;
    let tp = pan.slope_deg.to_radians().tan();
    let (side, closing) = match d.kind {
        DormerKind::Shed | DormerKind::Trapezoid => (d.height, tp - tb),
        DormerKind::Reverse => (d.height, tp + tb),
        // La pente du toit court le long de l'égout : c'est le bas du versant qui rejoint le pan.
        DormerKind::Gable | DormerKind::Hip | DormerKind::HalfHip | DormerKind::Pediment => {
            (d.height, tp)
        }
        // La naissance de la courbe, en haut des jambages droits.
        DormerKind::Arched | DormerKind::Oculus => (vault(d).0, tp),
        // Le mur s'arrête au pied de l'outeau, jamais au-dessus du pan.
        DormerKind::Vent => (f64::INFINITY, tp),
    };
    let depth = if closing * thickness > side {
        side / closing
    } else {
        thickness
    };
    // Le toit d'un chien-assis descend vers l'arrière : le mur s'arrête sous lui.
    let top = foot + d.height
        - if d.kind == DormerKind::Reverse {
            depth * tb
        } else {
            0.0
        };
    // Bouts du mur, portés à la face extérieure du mur d'angle quand il finit au coin du toit.
    let corner = |end: f64| {
        let t = |q: Point| {
            (q[0] - frame.origin[0]) * frame.d[0] + (q[1] - frame.origin[1]) * frame.d[1]
        };
        let out = |x: &f64| if end > 0.0 { x - end } else { -x };
        // Façade continuée par un autre mur aligné : c'est lui qui va jusqu'au coin.
        let continued = |x: f64| {
            level.walls.iter().filter(|o| o.id != w.id).any(|o| {
                along_eave(p, o, e).is_some_and(|(_, f)| {
                    let depth = |q: Point| {
                        (q[0] - frame.origin[0]) * frame.n[0]
                            + (q[1] - frame.origin[1]) * frame.n[1]
                    };
                    let (lo, hi) = (depth(f.at(0.0, f.lo)), depth(f.at(0.0, f.hi)));
                    let (a, b) = (t(o.start), t(o.end));
                    a.max(b).min(end.max(x)) - a.min(b).max(end.min(x)) > 1.0
                        && lo.max(hi).min(frame.hi) - lo.min(hi).max(frame.lo) > 1.0
                })
            })
        };
        let near = [t(e.a), t(e.b)];
        let mut reached = near
            .iter()
            .filter(|x| (1.0..=2.0 * thickness).contains(&out(x)) && !continued(**x));
        // Un simple bout de mur n'est pas rentré : la façade peut continuer dans un autre mur.
        reached.next().map_or((end, 0.0), |x| (*x, 1.0))
    };
    let ((first, k0), (last, k1)) = (corner(0.0), corner(w.length()));
    // Contour rentré de `gap`, limité au mur, trigonométrique dans `(t, z)`.
    let contour = |gap: f64| {
        let (h, z) = (half - gap, top - gap * tb.hypot(1.0));
        let mut ring = vec![[-h, base], [h, base]];
        match d.kind {
            DormerKind::Gable | DormerKind::Pediment => {
                ring.extend([[h, z + gap * tb], [0.0, z + half * tb], [-h, z + gap * tb]]);
            }
            DormerKind::HalfHip => {
                ring.extend([[h, z + gap * tb], [0.0, z + half * tb], [-h, z + gap * tb]]);
                // Sous la demi-croupe, à l'aplomb de la façade.
                let (low, out) = half_hip(d, pan.slope_deg.to_radians().tan(), tb);
                let flip = |r: &[Point]| r.iter().map(|q| [q[0], -q[1]]).collect::<Vec<_>>();
                ring = flip(&clip_above(&flip(&ring), -(z + low + out * tb)));
            }
            DormerKind::Trapezoid => {
                let f = h + spread;
                ring = vec![
                    [-f, base],
                    [f, base],
                    [f, foot],
                    [h, z],
                    [-h, z],
                    [-f, foot],
                ];
            }
            DormerKind::Shed | DormerKind::Reverse | DormerKind::Hip => {
                ring.extend([[h, z], [-h, z]]);
            }
            DormerKind::Arched | DormerKind::Oculus => {
                let (spring, crest) = vault(d);
                let f = half + spread;
                let mut whole = vec![[-f, base, 0.0], [f, base, 0.0]];
                whole.extend(crest.iter().map(|q| [q[0], foot + spring + q[1], 0.0]));
                // Chaque côté rentré de `gap`, sauf le bas.
                let sides = ring_edges(&whole);
                for [a, b] in &sides[1..] {
                    let v = [b[0] - a[0], b[1] - a[1]];
                    let len = v[0].hypot(v[1]);
                    let inside = [-v[1] / len * gap, v[0] / len * gap];
                    let on = |q: &P3| [q[0] + inside[0], q[1] + inside[1]];
                    whole = clip_half(&whole, on(a), on(b), true);
                }
                ring = whole.iter().map(|q| [q[0], q[1]]).collect();
            }
            // L'ouverture reste libre : le mur s'arrête à son pied.
            DormerKind::Vent => {
                let z = (foot - gap).max(base + 1.0);
                ring.extend([[h, z], [-h, z]]);
            }
        }
        let mut ring: Vec<P3> = ring.iter().map(|q| [t_of(q[0]), q[1], 0.0]).collect();
        ring = clip_half(
            &ring,
            [first + k0 * gap, 0.0],
            [first + k0 * gap, 1.0],
            false,
        );
        ring = clip_half(&ring, [last - k1 * gap, 0.0], [last - k1 * gap, 1.0], true);
        // Un mur plus haut que l'égout de la lucarne ne la dépasse qu'au-dessus de lui.
        ring = clip_half(&ring, [0.0, base], [1.0, base], true);
        if plan_area3(&ring) < 0.0 {
            ring.reverse();
        }
        ring
    };
    let whole = contour(0.0);
    if whole.len() < 3 || plan_area3(&whole) < 1.0 {
        return None;
    }
    let mut pieces = vec![contour(RISE_GAP)];
    for o in &w.openings {
        let mut hole: Vec<Point> = o
            .profile(12)
            .into_iter()
            .map(|[t, z]| [t, level.elevation + z])
            .collect();
        if signed_area(&hole) < 0.0 {
            hole.reverse();
        }
        pieces = pieces
            .iter()
            .flat_map(|x| subtract_convex(x, &hole))
            .collect();
    }
    let flat = |r: &Vec<P3>| -> Vec<Point> { r.iter().map(|q| [q[0], q[1]]).collect() };
    let outside = frame.n[0] * inward[0] + frame.n[1] * inward[1] < 0.0;
    // Bande sous la lucarne, puis, dans un mur plus épais, bande qui s'arrête sous le pan.
    let band = |u0: f64, u1: f64| {
        let mut f = frame;
        if outside {
            (f.lo, f.hi) = (frame.hi - u1, frame.hi - u0);
        } else {
            (f.lo, f.hi) = (frame.lo + u0, frame.lo + u1);
        }
        f
    };
    let mut parts: Vec<(WallFrame, Vec<P3>)> = pieces
        .iter()
        .map(|x| (band(0.0, depth), x.clone()))
        .collect();
    if depth < thickness {
        let z = foot + depth * tp - pan.vt - RISE_GAP;
        let low = pieces
            .iter()
            .map(|x| clip_half(x, [0.0, z], [1.0, z], false))
            .filter(|x| x.iter().any(|q| q[1] > base + 1.0));
        parts.extend(low.map(|x| (band(depth, thickness), x)));
    }
    Some(WallRise {
        wall_id: w.id,
        dormer_id: d.id,
        side: if outside {
            WallSide::Left
        } else {
            WallSide::Right
        },
        base,
        foot,
        outline: flat(&whole),
        pieces: parts
            .iter()
            .filter(|(_, x)| x.len() >= 3)
            .map(|(f, x)| Gable {
                wall_id: w.id,
                frame: *f,
                outline: flat(x),
                base,
                across: 0.0,
                miters: Default::default(),
                lean: Vec::new(),
            })
            .collect(),
    })
}

/// Mur de façade que prolonge une lucarne d'emprise `footprint`, et son côté extérieur : le plus
/// proche parmi ceux qui longent le côté `e` de la toiture.
pub fn facade_wall<'a>(
    level: &'a Level,
    footprint: &[Point],
    e: &OutlineEdge,
) -> Option<(&'a Wall, WallSide)> {
    let (dir, inward) = e.frame();
    let n = footprint.len().max(1) as f64;
    let at = footprint
        .iter()
        .fold([0.0; 2], |s, q| [s[0] + q[0] / n, s[1] + q[1] / n]);
    let distance = |w: &Wall| {
        let len = w.length().max(1e-9);
        let u = [(w.end[0] - w.start[0]) / len, (w.end[1] - w.start[1]) / len];
        let t = ((at[0] - w.start[0]) * u[0] + (at[1] - w.start[1]) * u[1]).clamp(0.0, len);
        (at[0] - w.start[0] - u[0] * t).hypot(at[1] - w.start[1] - u[1] * t)
    };
    // Mur le long de ce côté : même direction, axe à moins d'une épaisseur et demie du contour.
    let along = |w: &&Wall| {
        let len = w.length().max(1e-9);
        let d = [w.end[0] - w.start[0], w.end[1] - w.start[1]];
        let gap = (w.start[0] - e.a[0]) * inward[0] + (w.start[1] - e.a[1]) * inward[1];
        (d[0] * dir[1] - d[1] * dir[0]).abs() < 0.1 * len && gap.abs() <= 1.5 * w.thickness
    };
    let w = level
        .walls
        .iter()
        .filter(along)
        .min_by(|a, b| distance(a).total_cmp(&distance(b)))?;
    // Normale de la face gauche : le tracé tourné d'un quart de tour à gauche.
    let left = [w.start[1] - w.end[1], w.end[0] - w.start[0]];
    let outside = left[0] * inward[0] + left[1] * inward[1] < 0.0;
    let side = if outside {
        WallSide::Left
    } else {
        WallSide::Right
    };
    Some((w, side))
}

/// Côtés d'un contour fermé.
fn ring_edges(ring: &[P3]) -> Vec<[P3; 2]> {
    let n = ring.len();
    (0..n).map(|k| [ring[k], ring[(k + 1) % n]]).collect()
}

/// Vrai si l'arête `x` est un joint entre deux facettes, dans un sens ou dans l'autre.
fn is_joint(joints: &[[P3; 2]], x: &[P3; 2]) -> bool {
    let same = |a: &P3, b: &P3| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-6);
    joints.iter().any(|j| {
        (same(&j[0], &x[0]) && same(&j[1], &x[1])) || (same(&j[0], &x[1]) && same(&j[1], &x[0]))
    })
}

/// Lucarne calculée sur son pan ; `None` si elle déborde du pan (`dormer_out_of_plane`).
pub fn dormer(d: &plancraft_model::Dormer, pan: &Pan, e: &OutlineEdge) -> Option<DormerGeometry> {
    let (dir, inward) = e.frame();
    let alpha = pan.slope_deg;
    let beta = d.slope_deg.unwrap_or_else(|| dormer_slope(d.kind, alpha));
    let local = dormer_shape(d, alpha, beta)?;
    let at = |s: f64, u: f64| {
        [
            d.position[0] + dir[0] * s + inward[0] * u,
            d.position[1] + dir[1] * s + inward[1] * u,
        ]
    };
    let footprint: Vec<Point> = local.iter().map(|q| at(q[0], q[1])).collect();
    if !pan.holds(&footprint) {
        return None;
    }
    let zf = pan.top(d.position);
    let (ta, tb) = (alpha.to_radians().tan(), beta.to_radians().tan());
    let (w, h) = (d.width / 2.0, d.height);
    let p3 = |s: f64, u: f64, z: f64| {
        let q = at(s, u);
        [q[0], q[1], z]
    };
    let mut faces: Vec<(DormerPart, Vec<P3>)> = Vec::new();
    let mut lines: Vec<(sk::ArcKind, [P3; 2])> = Vec::new();
    // Joints entre facettes d'une même surface courbe : pas des arêtes.
    let mut joints: Vec<[P3; 2]> = Vec::new();
    let top = zf + h;
    // Normales extérieures des faces qu'un corps convexe ne suffit pas à orienter.
    let mut hints: Vec<(usize, P3)> = Vec::new();
    let mut symbol: Vec<Vec<Point>> = Vec::new();
    match d.kind {
        DormerKind::Arched | DormerKind::Oculus => {
            let (spring, crest) = vault(d);
            let w = foot_half(d);
            let spring_z = zf + spring;
            let mut front = vec![p3(-w, 0.0, zf), p3(w, 0.0, zf)];
            front.extend(crest.iter().map(|q| p3(q[0], 0.0, spring_z + q[1])));
            hints.push((faces.len(), [-inward[0], -inward[1], 0.0]));
            faces.push((DormerPart::Wall, front));
            for s in [-w, w] {
                hints.push((faces.len(), [dir[0] * s, dir[1] * s, 0.0]));
                faces.push((
                    DormerPart::Wall,
                    vec![
                        p3(s, 0.0, zf),
                        p3(s, 0.0, spring_z),
                        p3(s, spring / ta, spring_z),
                    ],
                ));
            }
            // Une bande par facette, de la façade au pan.
            let back = |q: &Point| p3(q[0], (spring + q[1]) / ta, spring_z + q[1]);
            for (k, x) in crest.windows(2).enumerate() {
                let (a, b) = (&x[0], &x[1]);
                let (s, z) = ((a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0);
                hints.push((faces.len(), [dir[0] * s, dir[1] * s, z]));
                let front = p3(a[0], 0.0, spring_z + a[1]);
                faces.push((
                    DormerPart::Roof,
                    vec![front, p3(b[0], 0.0, spring_z + b[1]), back(b), back(a)],
                ));
                if k > 0 {
                    joints.push([front, back(a)]);
                }
            }
        }
        DormerKind::Vent => {
            let ridge = [p3(0.0, 0.0, top), p3(0.0, local[2][1], top)];
            for s in [-w, w] {
                hints.push((faces.len(), [0.0, 0.0, 1.0]));
                faces.push((DormerPart::Roof, vec![p3(s, 0.0, zf), ridge[0], ridge[1]]));
            }
            lines.push((sk::ArcKind::Ridge, ridge));
        }
        DormerKind::HalfHip => {
            let r = w * tb;
            let (de, dr) = (local[2][1], local[3][1]);
            let (low, out) = half_hip(d, ta, tb);
            if out > 0.0 {
                symbol.push(vec![at(-w, 0.0), at(-w, -out), at(w, -out), at(w, 0.0)]);
            }
            // Bord bas de la demi-croupe et sommet, sur le faîtage.
            let half = w - low / tb;
            let apex = (r - low) / tb - out;
            // La façade monte jusque sous la demi-croupe.
            let cut = (low + out * tb).min(r);
            let mut front = vec![p3(-w, 0.0, zf), p3(w, 0.0, zf), p3(w, 0.0, top)];
            if cut < r - 1e-6 {
                let s = w - cut / tb;
                let edge = [p3(s, 0.0, top + cut), p3(-s, 0.0, top + cut)];
                // Contre la sous-face de la demi-croupe, qui le cache.
                joints.push(edge);
                front.extend(edge);
            } else {
                front.push(p3(0.0, 0.0, top + r));
            }
            front.push(p3(-w, 0.0, top));
            hints.push((faces.len(), [-inward[0], -inward[1], 0.0]));
            faces.push((DormerPart::Wall, front));
            let ridge = [p3(0.0, apex, top + r), p3(0.0, dr, top + r)];
            for x in [-1.0, 1.0] {
                let s = x * w;
                faces.push((
                    DormerPart::Wall,
                    vec![p3(s, 0.0, zf), p3(s, 0.0, top), p3(s, de, top)],
                ));
                let corner = p3(x * half, -out, top + low);
                hints.push((faces.len(), [0.0, 0.0, 1.0]));
                faces.push((
                    DormerPart::Roof,
                    vec![p3(s, -out, top), corner, ridge[0], ridge[1], p3(s, de, top)],
                ));
                lines.push((sk::ArcKind::Hip, [corner, ridge[0]]));
            }
            hints.push((faces.len(), [0.0, 0.0, 1.0]));
            faces.push((
                DormerPart::Roof,
                vec![
                    p3(-half, -out, top + low),
                    p3(half, -out, top + low),
                    ridge[0],
                ],
            ));
            lines.push((sk::ArcKind::Ridge, ridge));
        }
        DormerKind::Trapezoid => {
            let (foot, dd) = (local[1][0], local[2][1]);
            let zb = zf + dd * ta;
            faces.push((
                DormerPart::Wall,
                vec![
                    p3(-foot, 0.0, zf),
                    p3(foot, 0.0, zf),
                    p3(w, 0.0, top),
                    p3(-w, 0.0, top),
                ],
            ));
            for x in [-1.0, 1.0] {
                faces.push((
                    DormerPart::Roof,
                    vec![
                        p3(x * foot, 0.0, zf),
                        p3(x * w, 0.0, top),
                        p3(x * w, dd, zb),
                    ],
                ));
                lines.push((sk::ArcKind::Hip, [p3(x * w, 0.0, top), p3(x * w, dd, zb)]));
            }
            faces.push((
                DormerPart::Roof,
                vec![
                    p3(-w, 0.0, top),
                    p3(w, 0.0, top),
                    p3(w, dd, zb),
                    p3(-w, dd, zb),
                ],
            ));
        }
        DormerKind::Pediment => {
            let r = w * tb;
            let (de, dr) = (local[2][1], local[3][1]);
            // Une façade d'épaisseur réglée la garde au-dessus du toit.
            let back = d.front_thickness.unwrap_or(PEDIMENT_DEPTH).min(de / 2.0);
            // Dessus du fronton, de droite à gauche, au-dessus de l'égout de la lucarne.
            let crest: Vec<Point> = match d.pediment.unwrap_or_default() {
                PedimentShape::Triangular => vec![[w, 0.0], [0.0, r], [-w, 0.0]],
                PedimentShape::Segmental if r <= w => arc_profile(w, r),
                // Versants à plus de 45° : un arc plus haut que le demi-cercle déborderait des
                // côtés ; le demi-cercle est porté par deux montants, jusqu'au faîtage.
                PedimentShape::Segmental => {
                    let half = arc_profile(w, w).into_iter().map(|[s, z]| [s, z + r - w]);
                    let mut crest = vec![[w, 0.0]];
                    crest.extend(half);
                    crest.push([-w, 0.0]);
                    crest
                }
            }
            .into_iter()
            .map(|[s, z]| [s, top + PEDIMENT_RISE + z])
            .collect();
            let mut front = vec![p3(-w, 0.0, zf), p3(w, 0.0, zf)];
            front.extend(crest.iter().map(|q| p3(q[0], 0.0, q[1])));
            hints.push((faces.len(), [-inward[0], -inward[1], 0.0]));
            faces.push((DormerPart::Wall, front));
            // Dessus et dos du fronton, au-dessus des versants.
            let under = |s: f64| top + r - s.abs() * tb;
            for (k, x) in crest.windows(2).enumerate() {
                let [a, b] = [x[0], x[1]];
                let (ds, dz) = (b[0] - a[0], b[1] - a[1]);
                hints.push((faces.len(), [dir[0] * dz, dir[1] * dz, -ds]));
                faces.push((
                    DormerPart::Wall,
                    vec![
                        p3(a[0], 0.0, a[1]),
                        p3(b[0], 0.0, b[1]),
                        p3(b[0], back, b[1]),
                        p3(a[0], back, a[1]),
                    ],
                ));
                if ds.abs() > 1e-9 {
                    hints.push((faces.len(), [inward[0], inward[1], 0.0]));
                    faces.push((
                        DormerPart::Wall,
                        vec![
                            p3(a[0], back, under(a[0])),
                            p3(a[0], back, a[1]),
                            p3(b[0], back, b[1]),
                            p3(b[0], back, under(b[0])),
                        ],
                    ));
                }
                if k > 0 {
                    if d.pediment == Some(PedimentShape::Segmental) {
                        joints.push([p3(a[0], 0.0, a[1]), p3(a[0], back, a[1])]);
                    }
                    joints.push([p3(a[0], back, under(a[0])), p3(a[0], back, a[1])]);
                }
            }
            for s in [-w, w] {
                let out = [dir[0] * s, dir[1] * s, 0.0];
                hints.push((faces.len(), out));
                faces.push((
                    DormerPart::Wall,
                    vec![p3(s, 0.0, zf), p3(s, 0.0, top), p3(s, de, top)],
                ));
                hints.push((faces.len(), out));
                faces.push((
                    DormerPart::Wall,
                    vec![
                        p3(s, 0.0, top),
                        p3(s, 0.0, top + PEDIMENT_RISE),
                        p3(s, back, top + PEDIMENT_RISE),
                        p3(s, back, top),
                    ],
                ));
                joints.push([p3(s, 0.0, top), p3(s, back, top)]);
                hints.push((faces.len(), [0.0, 0.0, 1.0]));
                faces.push((
                    DormerPart::Roof,
                    vec![
                        p3(s, back, top),
                        p3(0.0, back, top + r),
                        p3(0.0, dr, top + r),
                        p3(s, de, top),
                    ],
                ));
            }
            lines.push((
                sk::ArcKind::Ridge,
                [p3(0.0, back, top + r), p3(0.0, dr, top + r)],
            ));
        }
        DormerKind::Shed | DormerKind::Reverse => {
            let dd = local[2][1];
            let zb = zf + dd * ta;
            faces.push((
                DormerPart::Wall,
                vec![
                    p3(-w, 0.0, zf),
                    p3(w, 0.0, zf),
                    p3(w, 0.0, top),
                    p3(-w, 0.0, top),
                ],
            ));
            for s in [-w, w] {
                faces.push((
                    DormerPart::Wall,
                    vec![p3(s, 0.0, zf), p3(s, 0.0, top), p3(s, dd, zb)],
                ));
            }
            faces.push((
                DormerPart::Roof,
                vec![
                    p3(-w, 0.0, top),
                    p3(w, 0.0, top),
                    p3(w, dd, zb),
                    p3(-w, dd, zb),
                ],
            ));
        }
        DormerKind::Gable => {
            let r = w * tb;
            let (de, dr) = (local[2][1], local[3][1]);
            faces.push((
                DormerPart::Wall,
                vec![
                    p3(-w, 0.0, zf),
                    p3(w, 0.0, zf),
                    p3(w, 0.0, top),
                    p3(0.0, 0.0, top + r),
                    p3(-w, 0.0, top),
                ],
            ));
            for s in [-w, w] {
                faces.push((
                    DormerPart::Wall,
                    vec![p3(s, 0.0, zf), p3(s, 0.0, top), p3(s, de, top)],
                ));
                faces.push((
                    DormerPart::Roof,
                    vec![
                        p3(s, 0.0, top),
                        p3(0.0, 0.0, top + r),
                        p3(0.0, dr, top + r),
                        p3(s, de, top),
                    ],
                ));
            }
            lines.push((
                sk::ArcKind::Ridge,
                [p3(0.0, 0.0, top + r), p3(0.0, dr, top + r)],
            ));
        }
        DormerKind::Hip => {
            let de = local[2][1];
            faces.push((
                DormerPart::Wall,
                vec![
                    p3(-w, 0.0, zf),
                    p3(w, 0.0, zf),
                    p3(w, 0.0, top),
                    p3(-w, 0.0, top),
                ],
            ));
            // Haut des arêtiers : au faîtage, ou sur le pan si la lucarne n'en a pas.
            let far = local[3];
            let ridge = local.len() == 5;
            let run = if ridge { w } else { far[1] };
            let peak = |s: f64| p3(s.signum() * (w - run), run, top + run * tb);
            for s in [-w, w] {
                faces.push((
                    DormerPart::Wall,
                    vec![p3(s, 0.0, zf), p3(s, 0.0, top), p3(s, de, top)],
                ));
                let mut side = vec![p3(s, 0.0, top), peak(s)];
                if ridge && far[1] - w > 1e-6 {
                    side.push(p3(0.0, far[1], top + w * tb));
                }
                side.push(p3(s, de, top));
                faces.push((DormerPart::Roof, side));
                lines.push((sk::ArcKind::Hip, [p3(s, 0.0, top), peak(s)]));
            }
            let mut front = vec![p3(-w, 0.0, top), p3(w, 0.0, top), peak(w)];
            if !ridge {
                front.push(peak(-w));
            } else if far[1] - w > 1e-6 {
                lines.push((sk::ArcKind::Ridge, [peak(w), p3(0.0, far[1], top + w * tb)]));
            }
            faces.push((DormerPart::Roof, front));
        }
    }
    // Vitrage de la façade, 2 mm devant.
    let g = |s: f64, z: f64| {
        let q = at(s, -PANE_GAP);
        [q[0], q[1], z]
    };
    let glass = match d.kind {
        DormerKind::Vent => None,
        // Baie de l'œil-de-bœuf : l'ellipse entière.
        DormerKind::Oculus => {
            let mid = zf + OCULUS_BAND + h / 2.0;
            let upper = half_ellipse(w, h / 2.0);
            let half = |sign: f64| {
                upper
                    .iter()
                    .map(move |q| (sign * q[0], mid + sign * q[1]))
                    .collect::<Vec<_>>()
            };
            let ring = half(1.0).into_iter().chain(half(-1.0));
            Some(ring.map(|(s, z)| g(s, z)).collect())
        }
        _ => Some(vec![
            g(-0.7 * w, zf + 0.15 * h),
            g(0.7 * w, zf + 0.15 * h),
            g(0.7 * w, zf + 0.9 * h),
            g(-0.7 * w, zf + 0.9 * h),
        ]),
    };
    faces.extend(glass.map(|f| (DormerPart::Glass, f)));
    // Faces tournées vers l'extérieur (corps convexe) ; vitrage vers l'avant.
    let all: Vec<P3> = faces
        .iter()
        .filter(|(k, _)| *k != DormerPart::Glass)
        .flat_map(|(_, f)| f.iter().copied())
        .collect();
    let c = all
        .iter()
        .fold([0.0; 3], |s, p| [s[0] + p[0], s[1] + p[1], s[2] + p[2]]);
    let c = c.map(|x| x / all.len().max(1) as f64);
    for (k, (kind, f)) in faces.iter_mut().enumerate() {
        let nv = newell(f);
        let fc = f
            .iter()
            .fold([0.0; 3], |s, p| [s[0] + p[0], s[1] + p[1], s[2] + p[2]]);
        let fc = fc.map(|x| x / f.len() as f64);
        let out = if *kind == DormerPart::Glass {
            [-inward[0], -inward[1], 0.0]
        } else if let Some((_, out)) = hints.iter().find(|(i, _)| *i == k) {
            *out
        } else {
            [fc[0] - c[0], fc[1] - c[1], fc[2] - c[2]]
        };
        if nv[0] * out[0] + nv[1] * out[1] + nv[2] * out[2] < 0.0 {
            f.reverse();
        }
    }
    let footprint = if signed_area(&footprint) < 0.0 {
        footprint.into_iter().rev().collect()
    } else {
        footprint
    };
    Some(DormerGeometry {
        id: d.id,
        blind: false,
        plane: d.plane as usize,
        edges: faces
            .iter()
            .flat_map(|(_, f)| ring_edges(f))
            .filter(|x| !is_joint(&joints, x))
            .collect(),
        faces,
        joints,
        lines,
        symbol,
        footprint,
        notches: Vec::new(),
        crossings: Vec::new(),
        masonry: Vec::new(),
        solids: Vec::new(),
        skin: None,
        under: None,
        cramped: false,
        dimmed: false,
        pierced: false,
    })
}

/// Épaisseur des montants et de la lisse d'un garde-corps de terrasse, et écart au plus entre
/// deux montants, en mm (choix du projet, sans valeur réglementaire).
const GUARD_RAIL: f64 = 40.0;
const GUARD_BAR: f64 = 20.0;
const GUARD_SPACING: f64 = 120.0;

/// Retrait du vitrage dans la façade du fond d'une terrasse, en mm.
const RECESS_REVEAL: f64 = 60.0;

/// Mur extérieur d'un niveau, vu d'une terrasse creusée dans le toit (S15.13).
#[derive(Debug, Clone)]
pub struct OuterWall {
    /// Côté du contour porteur que longe le mur.
    pub edge: usize,
    /// Bande en plan, du bord du débord à la face intérieure du mur.
    band: Vec<Point>,
    /// Haut du mur, en mm ; un mur pignon monte jusqu'au toit.
    pub top: f64,
}

/// Murs du niveau le long du contour porteur `outline`.
pub fn outer_walls(p: &Project, level: &Level, outline: &[OutlineEdge]) -> Vec<OuterWall> {
    let mut out = Vec::new();
    for (edge, e) in outline.iter().enumerate() {
        let (dir, inward) = e.frame();
        for w in &level.walls {
            let Some((ends, f)) = along_eave(p, w, e) else {
                continue;
            };
            let depth = |q: Point| (q[0] - e.a[0]) * inward[0] + (q[1] - e.a[1]) * inward[1];
            let len = w.length();
            let sides = [
                f.at(0.0, f.lo),
                f.at(len, f.lo),
                f.at(0.0, f.hi),
                f.at(len, f.hi),
            ];
            let sides = sides.map(depth);
            let outer = sides.iter().copied().fold(f64::MAX, f64::min);
            let inner = sides.iter().copied().fold(f64::MIN, f64::max);
            // Loin du contour : un mur intérieur, ou d'une autre aile.
            let length = (e.b[0] - e.a[0]).hypot(e.b[1] - e.a[1]);
            let (mut a, mut b) = (
                ends[0].min(ends[1]).max(0.0),
                ends[0].max(ends[1]).min(length),
            );
            if outer.abs() > w.thickness || b - a <= 1e-6 {
                continue;
            }
            let at = |s: f64, u: f64| {
                [
                    e.a[0] + dir[0] * s + inward[0] * u,
                    e.a[1] + dir[1] * s + inward[1] * u,
                ]
            };
            // Jusqu'au bout du débord dans un angle sortant, où les deux murs se rejoignent.
            let n = outline.len();
            let (prev, next) = (&outline[(edge + n - 1) % n], &outline[(edge + 1) % n]);
            let turns = |f: Point, g: Point| f[0] * g[1] - f[1] * g[0] > 1e-6;
            if a <= w.thickness && turns(prev.frame().0, dir) {
                a = -prev.offset.max(0.0) - 1.0;
            }
            if b >= length - w.thickness && turns(dir, next.frame().0) {
                b = length + next.offset.max(0.0) + 1.0;
            }
            let out_edge = outer.min(-e.offset) - 1.0;
            out.push(OuterWall {
                edge,
                band: vec![at(a, out_edge), at(b, out_edge), at(b, inner), at(a, inner)],
                top: if e.inclined() {
                    level.elevation + w.height
                } else {
                    f64::INFINITY
                },
            });
        }
    }
    out
}

impl OuterWall {
    /// Point visé ramené à la face intérieure du mur, s'il tombe sur lui ou devant lui.
    pub fn inside(&self, q: Point) -> Point {
        if !crate::elevation::contains(&self.band, q) {
            return q;
        }
        let [a, b] = [self.band[3], self.band[2]];
        let v = [b[0] - a[0], b[1] - a[1]];
        let t = ((q[0] - a[0]) * v[0] + (q[1] - a[1]) * v[1]) / (v[0] * v[0] + v[1] * v[1]);
        [a[0] + v[0] * t, a[1] + v[1] * t]
    }
}

/// Terrasse creusée dans le pan (S15.13), le plancher du niveau étant à `ground` ; `None` si elle
/// sort du pan, si son sol passe au-dessus de la sous-face, si la façade du fond est plus basse que
/// sa baie (REQ-08), ou si elle entame un mur extérieur plus haut que son sol.
pub fn recess(
    d: &plancraft_model::Dormer,
    ground: f64,
    pan: &Pan,
    e: &OutlineEdge,
    walls: &[OuterWall],
) -> Option<DormerGeometry> {
    let r = d.recess.as_ref()?;
    let (dir, inward) = e.frame();
    let at = |s: f64, u: f64| {
        [
            d.position[0] + dir[0] * s + inward[0] * u,
            d.position[1] + dir[1] * s + inward[1] * u,
        ]
    };
    let p3 = |s: f64, u: f64, z: f64| {
        let q = at(s, u);
        [q[0], q[1], z]
    };
    let (w, depth) = (d.width / 2.0, r.depth);
    let footprint = vec![at(-w, 0.0), at(w, 0.0), at(w, depth), at(-w, depth)];
    let floor = ground + r.floor;
    // Façades et joues s'arrêtent sous le pan : l'épaisseur du toit ferme le haut du creux.
    let under = |u: f64| pan.top(at(0.0, u)) - pan.vt;
    let (z0, z1) = (under(0.0), under(depth));
    if !footprint.iter().all(|q| pan.contains(*q)) || floor > z0 {
        return None;
    }
    let mut tall = walls.iter().filter(|w| w.top > floor + 1e-6);
    if tall.any(|w| footprints_overlap(&footprint, &w.band)) {
        return None;
    }
    // Baie de la façade du fond : `[gauche, droite]`, `[bas, haut]`.
    let ([s0, s1], [b0, b1]) = match &r.bay {
        Some(b) => {
            let half = b.width / 2.0;
            let low = floor + b.sill;
            if low + b.height > z1 || half > w {
                return None;
            }
            ([-half, half], [low, low + b.height])
        }
        None => {
            let h = z1 - floor;
            ([-0.7 * w, 0.7 * w], [floor + 0.15 * h, floor + 0.9 * h])
        }
    };
    let mut faces: Vec<(DormerPart, Vec<P3>)> = Vec::new();
    let mut edges = Vec::new();
    // Façade du fond autour de la baie : deux trumeaux, allège et linteau.
    let whole = [[-w, w], [floor, z1]];
    for [[a, b], [lo, hi]] in [
        [[-w, s0], whole[1]],
        [[s1, w], whole[1]],
        [[s0, s1], [floor, b0]],
        [[s0, s1], [b1, z1]],
    ] {
        if b - a > 1e-6 && hi - lo > 1e-6 {
            faces.push((
                DormerPart::Wall,
                vec![
                    p3(a, depth, lo),
                    p3(b, depth, lo),
                    p3(b, depth, hi),
                    p3(a, depth, hi),
                ],
            ));
        }
    }
    let ring = |[a, b]: [f64; 2], [lo, hi]: [f64; 2], u: f64| {
        vec![p3(a, u, lo), p3(b, u, lo), p3(b, u, hi), p3(a, u, hi)]
    };
    edges.extend(ring_edges(&ring(whole[0], whole[1], depth)));
    edges.extend(ring_edges(&ring([s0, s1], [b0, b1], depth)));
    // Tableaux, tournés vers le vide de la baie, et vitrage au fond.
    let back = depth + RECESS_REVEAL;
    for [[a, za], [b, zb]] in [
        [[s0, b0], [s0, b1]],
        [[s0, b1], [s1, b1]],
        [[s1, b1], [s1, b0]],
        [[s1, b0], [s0, b0]],
    ] {
        faces.push((
            DormerPart::Wall,
            vec![
                p3(a, depth, za),
                p3(b, depth, zb),
                p3(b, back, zb),
                p3(a, back, za),
            ],
        ));
    }
    let pane = ring([s0, s1], [b0, b1], back);
    edges.extend(ring_edges(&pane));
    faces.push((DormerPart::Glass, pane));
    if s1 - s0 >= 1000.0 {
        edges.push([p3(0.0, back, b0), p3(0.0, back, b1)]);
    }
    // Joues, sol, et relevé sous l'égout du creux, tournés vers la terrasse.
    let left = vec![
        p3(-w, depth, floor),
        p3(-w, depth, z1),
        p3(-w, 0.0, z0),
        p3(-w, 0.0, floor),
    ];
    let right = vec![
        p3(w, 0.0, floor),
        p3(w, 0.0, z0),
        p3(w, depth, z1),
        p3(w, depth, floor),
    ];
    let ground_face = vec![
        p3(-w, 0.0, floor),
        p3(w, 0.0, floor),
        p3(w, depth, floor),
        p3(-w, depth, floor),
    ];
    for f in [&left, &right, &ground_face] {
        edges.extend(ring_edges(f));
    }
    faces.push((DormerPart::Wall, left));
    faces.push((DormerPart::Wall, right));
    faces.push((DormerPart::Floor, ground_face));
    edges.push([p3(-w, 0.0, z0), p3(w, 0.0, z0)]);
    // Bord du pan ouvert.
    let rim = |s: f64, u: f64| p3(s, u, pan.top(at(s, u)));
    edges.extend(ring_edges(&[
        rim(-w, 0.0),
        rim(w, 0.0),
        rim(w, depth),
        rim(-w, depth),
    ]));
    if z0 - floor > 1e-6 {
        faces.push((
            DormerPart::Wall,
            vec![
                p3(-w, 0.0, floor),
                p3(-w, 0.0, z0),
                p3(w, 0.0, z0),
                p3(w, 0.0, floor),
            ],
        ));
    }
    let mut symbol = vec![vec![
        at(s0, depth),
        at(s0, back),
        at(s1, back),
        at(s1, depth),
    ]];
    // Garde-corps à l'avant : lisse à la hauteur demandée, montants verticaux.
    if let Some(h) = r.guard_height {
        let top = floor + h;
        let rail = |x: [f64; 2], t: f64, z: [f64; 2]| {
            let y = [GUARD_RAIL - t / 2.0, GUARD_RAIL + t / 2.0];
            box_faces([x, y, z]).map(|f| f.map(|q| p3(q[0], q[1], q[2])).to_vec())
        };
        let under = (top - GUARD_RAIL).max(floor);
        let mut boxes = vec![rail([-w, w], GUARD_RAIL, [under, top])];
        let n = ((d.width - GUARD_BAR) / GUARD_SPACING).ceil().max(1.0) as usize;
        if under - floor > 1e-6 {
            for k in 0..=n {
                let s = -w + (d.width - GUARD_BAR) * k as f64 / n as f64;
                boxes.push(rail([s, s + GUARD_BAR], GUARD_BAR, [floor, under]));
            }
        }
        for f in boxes.into_iter().flatten() {
            edges.extend(ring_edges(&f));
            faces.push((DormerPart::Rail, f));
        }
        symbol.push(vec![at(-w, GUARD_RAIL), at(w, GUARD_RAIL)]);
    }
    let footprint = if signed_area(&footprint) < 0.0 {
        footprint.into_iter().rev().collect()
    } else {
        footprint
    };
    Some(DormerGeometry {
        id: d.id,
        blind: false,
        plane: d.plane as usize,
        faces,
        edges,
        joints: Vec::new(),
        lines: Vec::new(),
        symbol,
        footprint,
        notches: Vec::new(),
        crossings: Vec::new(),
        masonry: Vec::new(),
        solids: Vec::new(),
        skin: None,
        under: None,
        cramped: false,
        dimmed: false,
        pierced: false,
    })
}

/// Vrai si deux emprises convexes se recouvrent ; se toucher ne compte pas.
pub fn footprints_overlap(a: &[Point], b: &[Point]) -> bool {
    let mut rest: Vec<P3> = a.iter().map(|q| [q[0], q[1], 0.0]).collect();
    let ccw = signed_area(b) > 0.0;
    for k in 0..b.len() {
        rest = clip_half(&rest, b[k], b[(k + 1) % b.len()], ccw);
        if rest.len() < 3 {
            return false;
        }
    }
    // Un joint d'arrondi le long d'un bord commun reste sous 1 cm².
    plan_area3(&rest).abs() > 100.0
}

impl RoofGeometry {
    /// Percements des lucarnes et des fenêtres de toit : objet et emprise en plan.
    pub fn holes(&self) -> impl Iterator<Item = (ProjectId, &Vec<Point>)> {
        let dormers = self.dormers.iter();
        let dormers = dormers.flat_map(|d| d.openings().map(move |o| (d.id, o)));
        dormers.chain(self.windows.iter().map(|w| (w.id, &w.footprint)))
    }

    /// Lucarnes et fenêtres de toit que recouvre l'objet `id` de cette toiture.
    pub fn overlapped(&self, id: ProjectId) -> Vec<ProjectId> {
        let own: Vec<_> = self.holes().filter(|(x, _)| *x == id).collect();
        let mut out: Vec<ProjectId> = (self.holes())
            .filter(|(x, o)| *x != id && own.iter().any(|(_, a)| footprints_overlap(a, o)))
            .map(|(x, _)| x)
            .collect();
        out.dedup();
        out
    }
}

/// Milieux des fenêtres du groupe posé autour de `w.position` (S15.9), rang par rang depuis le bas.
/// Les colonnes d'une verrière sont les travées d'un seul vitrage (S15.14/REQ-03).
fn group_centers(w: &plancraft_model::RoofWindow, pan: &Pan, e: &OutlineEdge) -> Vec<Point> {
    let grid = w
        .grid
        .filter(|_| w.operation != RoofWindowOperation::GlazedRoof);
    let Some(grid) = grid else {
        return vec![w.position];
    };
    let (dir, inward) = e.frame();
    let cos = pan.slope_deg.to_radians().cos();
    // Rang de l'élément `k` sur `n`, compté depuis le milieu.
    let from_middle = |k: u32, n: u32| f64::from(k) - f64::from(n - 1) / 2.0;
    (0..grid.rows)
        .flat_map(|row| (0..grid.columns).map(move |column| (row, column)))
        .map(|(row, column)| {
            let u = from_middle(row, grid.rows) * (w.height + grid.gap) * cos;
            let s = from_middle(column, grid.columns) * (w.width + grid.gap);
            [0, 1].map(|k| w.position[k] + dir[k] * s + inward[k] * u)
        })
        .collect()
}

/// Emprise en plan d'une fenêtre seule, son milieu en `at`.
fn window_footprint(
    w: &plancraft_model::RoofWindow,
    at: Point,
    pan: &Pan,
    e: &OutlineEdge,
) -> Vec<Point> {
    let (dir, inward) = e.frame();
    let cos = pan.slope_deg.to_radians().cos();
    let (hw, hd) = (w.width / 2.0, w.height * cos / 2.0);
    let corner = |s: f64, u: f64| [0, 1].map(|k| at[k] + dir[k] * s + inward[k] * u);
    vec![
        corner(-hw, -hd),
        corner(hw, -hd),
        corner(hw, hd),
        corner(-hw, hd),
    ]
}

/// Emprises des fenêtres du groupe, sans leur géométrie ni vérifier qu'elles tiennent sur le pan.
pub fn window_footprints(
    w: &plancraft_model::RoofWindow,
    pan: &Pan,
    e: &OutlineEdge,
) -> Vec<Vec<Point>> {
    let centers = group_centers(w, pan, e).into_iter();
    centers.map(|q| window_footprint(w, q, pan, e)).collect()
}

/// Géométries des fenêtres du groupe posé autour de `w.position` (S15.9), rang par rang depuis le
/// bas ; `None` si l'une d'elles sort du pan. Une fenêtre seule est un groupe d'un élément.
pub(crate) fn window_group(
    w: &plancraft_model::RoofWindow,
    pan: &Pan,
    e: &OutlineEdge,
) -> Option<Vec<WindowGeometry>> {
    let one = |position: Point| {
        let mut one = w.clone();
        one.position = position;
        window(&one, pan, e)
    };
    group_centers(w, pan, e).into_iter().map(one).collect()
}

/// Fenêtre de toit calculée sur son pan ; `None` si elle déborde du pan
/// (`opening_out_of_plane`).
fn window(w: &plancraft_model::RoofWindow, pan: &Pan, e: &OutlineEdge) -> Option<WindowGeometry> {
    let (dir, inward) = e.frame();
    let cos = pan.slope_deg.to_radians().cos();
    let at = |s: f64, u: f64| {
        [
            w.position[0] + dir[0] * s + inward[0] * u,
            w.position[1] + dir[1] * s + inward[1] * u,
        ]
    };
    let footprint = window_footprint(w, w.position, pan, e);
    if !pan.holds(&footprint) {
        return None;
    }
    let outline = footprint
        .iter()
        .map(|q| [q[0], q[1], pan.top(*q)])
        .collect();
    // Repère du châssis : `s` le long de l'égout, `v` vers le haut de la pente et `n` vers le ciel,
    // depuis le centre, sur le dessus du pan.
    let sin = pan.slope_deg.to_radians().sin();
    let z0 = pan.top(w.position);
    let p3 = |[s, v, n]: P3| {
        let u = v * cos - n * sin;
        let q = at(s, u);
        [q[0], q[1], z0 + v * sin + n * cos]
    };
    let (a, h) = (w.width / 2.0, w.height / 2.0);
    let member = |full: f64| full.min(w.width / 8.0).min(w.height / 8.0);
    let (frame, sash) = (member(WINDOW_FRAME), member(WINDOW_SASH));
    // Le percement est vertical : sous le dessus du pan, les pièces descendent à la verticale elles
    // aussi, pour toucher ses bords sans mordre sur le toit ni laisser de vide (#732).
    let tan = pan.slope_deg.to_radians().tan();
    let plumb = |[s, v, n]: P3| [s, v + n.min(0.0) * tan, n];
    // Boîte pliée au droit du dessus du pan : une boîte droite au-dessus, une oblique au-dessous.
    let plumb_box = |[s, v, [n0, n1]]: [[f64; 2]; 3]| {
        let halves = [[n0, n1.min(0.0)], [n0.max(0.0), n1]];
        let halves = halves.into_iter().filter(|n| n[1] > n[0]);
        halves.flat_map(move |n| box_faces([s, v, n]).map(|f| f.map(plumb)))
    };
    let mut faces = Vec::new();
    let mut edges = Vec::new();
    // Quatre pièces d'un cadre de demi-dimensions `(a, h)`, de largeur `m`, entre `n0` et `n1`.
    let ring = |a: f64, h: f64, m: f64, n: [f64; 2]| {
        [
            [[-a, a], [-h, m - h], n],
            [[-a, a], [h - m, h], n],
            [[-a, m - a], [m - h, h - m], n],
            [[a - m, a], [m - h, h - m], n],
        ]
    };
    for b in ring(a, h, frame, [-60.0, 20.0]) {
        faces.extend(plumb_box(b).map(|f| (WindowPart::Frame, f.map(p3).to_vec())));
    }
    let (ia, ih) = (a - frame, h - frame);
    let rect = |[s0, s1]: [f64; 2], [v0, v1]: [f64; 2], n: f64| {
        [[s0, v0, n], [s1, v0, n], [s1, v1, n], [s0, v1, n]]
    };
    edges.extend(ring_edges(&rect([-a, a], [-h, h], 20.0).map(p3)));
    let angle = w.open_deg.unwrap_or(0.0).to_radians();
    // Bas de la partie haute d'une fenêtre balcon.
    let bar = -ih + 2.0 * ih * BALCONY_LOWER;
    // Ouvrants : étendue dans la pente, axe de rotation et angle, positif quand le bas s'écarte
    // vers l'extérieur.
    let leaves = match w.operation {
        RoofWindowOperation::Fixed | RoofWindowOperation::GlazedRoof => Vec::new(),
        RoofWindowOperation::Pivot => vec![([-ih, ih], 0.0, angle)],
        RoofWindowOperation::TopHung => vec![([-ih, ih], ih, angle)],
        RoofWindowOperation::Balcony => {
            // Ouverte, la partie basse se relève à la verticale autour de son bord bas.
            let upright = std::f64::consts::FRAC_PI_2 - pan.slope_deg.to_radians();
            let lower = if angle > 0.0 { -upright } else { 0.0 };
            vec![([-ih, bar], -ih, lower), ([bar, ih], ih, angle)]
        }
    };
    let glass = [-20.0 - WINDOW_GLASS, -20.0];
    // Vitrages : étendue le long de l'égout et dans la pente, dessus de la pièce qui les tient et
    // déplacement. Le trait suit le jour laissé par cette pièce, qui cache le bord de la vitre.
    let pane = |s: [f64; 2], v: [f64; 2], top: f64, turned: &dyn Fn(P3) -> P3| {
        let sides = plumb_box([s, v, glass]);
        let sides = sides.map(|f| (WindowPart::Glass, f.map(turned).to_vec()));
        let edges = ring_edges(&rect(s, v, top).map(turned));
        (sides.collect::<Vec<_>>(), edges)
    };
    let mut bays = 1;
    if leaves.is_empty() {
        // Vitrage fixe, en travées entre les montants d'une verrière.
        let mullion = w.mullion.unwrap_or(WINDOW_MULLION);
        if w.operation == RoofWindowOperation::GlazedRoof {
            bays = w.grid.map_or(1, |g| g.columns.max(1));
        }
        let n = f64::from(bays);
        let clear = (2.0 * ia - (n - 1.0) * mullion) / n;
        for k in 0..bays {
            let s = -ia + f64::from(k) * (clear + mullion);
            let (f, e) = pane([s, s + clear], [-ih, ih], 20.0, &p3);
            faces.extend(f);
            edges.extend(e);
        }
        for k in 1..bays {
            let s = -ia + f64::from(k) * (clear + mullion);
            let post = plumb_box([[s - mullion, s], [-ih, ih], [-60.0, 20.0]]);
            faces.extend(post.map(|f| (WindowPart::Frame, f.map(p3).to_vec())));
        }
    } else {
        for ([v0, v1], axis, angle) in leaves {
            let (so, co) = angle.sin_cos();
            let turned = |[s, v, n]: P3| {
                let r = v - axis;
                p3([s, axis + r * co + n * so, n * co - r * so])
            };
            let (mid, half) = ((v0 + v1) / 2.0, (v1 - v0) / 2.0);
            for [x, y, z] in ring(ia, half, sash, [-50.0, 15.0]) {
                let b = plumb_box([x, y.map(|v| v + mid), z]);
                faces.extend(b.map(|f| (WindowPart::Sash, f.map(turned).to_vec())));
            }
            let (f, e) = pane(
                [sash - ia, ia - sash],
                [v0 + sash, v1 - sash],
                15.0,
                &turned,
            );
            faces.extend(f);
            edges.extend(e);
            if so.abs() > 1e-9 {
                edges.extend(ring_edges(&rect([-ia, ia], [v0, v1], 15.0).map(turned)));
            }
        }
    }
    Some(WindowGeometry {
        id: w.id,
        plane: w.plane as usize,
        outline,
        footprint,
        operation: w.operation,
        bays,
        open_deg: w.open_deg,
        faces,
        edges,
    })
}

/// Largeur vue du cadre et de l'ouvrant d'une fenêtre de toit, et épaisseur de son vitrage, en mm.
const WINDOW_FRAME: f64 = 45.0;
const WINDOW_SASH: f64 = 50.0;
const WINDOW_GLASS: f64 = 12.0;

/// Retrait du cadre dans la façade d'une lucarne et épaisseur de ce cadre, en mm (choix du projet).
const DORMER_REVEAL: f64 = 60.0;
const DORMER_FRAME_DEPTH: f64 = 50.0;

/// Largeur par défaut des montants d'une verrière, en mm (S15.14/REQ-02).
pub const WINDOW_MULLION: f64 = 50.0;

/// Part de la partie basse d'une fenêtre balcon (choix du projet).
const BALCONY_LOWER: f64 = 0.4;

/// Faces d'une boîte `[x, y, z]` donnée par ses intervalles, vers l'extérieur.
fn box_faces([x, y, z]: [[f64; 2]; 3]) -> [[P3; 4]; 6] {
    let c = |i: usize, j: usize, k: usize| [x[i], y[j], z[k]];
    [
        [c(0, 0, 1), c(1, 0, 1), c(1, 1, 1), c(0, 1, 1)],
        [c(0, 0, 0), c(0, 1, 0), c(1, 1, 0), c(1, 0, 0)],
        [c(0, 0, 0), c(1, 0, 0), c(1, 0, 1), c(0, 0, 1)],
        [c(1, 1, 0), c(0, 1, 0), c(0, 1, 1), c(1, 1, 1)],
        [c(0, 1, 0), c(0, 0, 0), c(0, 0, 1), c(0, 1, 1)],
        [c(1, 0, 0), c(1, 1, 0), c(1, 1, 1), c(1, 0, 1)],
    ]
}

fn newell(pts: &[P3]) -> P3 {
    let n = pts.len();
    let mut nv = [0.0; 3];
    for k in 0..n {
        let (a, b) = (pts[k], pts[(k + 1) % n]);
        nv[0] += (a[1] - b[1]) * (a[2] + b[2]);
        nv[1] += (a[2] - b[2]) * (a[0] + b[0]);
        nv[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    nv
}

/// Toitures calculables du niveau `level`.
pub fn level_roofs(p: &Project, level: &Level) -> Vec<RoofGeometry> {
    level
        .roofs
        .iter()
        .filter_map(|r| compute(p, level, r).ok())
        .collect()
}

/// Murs du niveau prolongés jusqu'à une lucarne pendante (S15.6).
pub fn level_rises(p: &Project, level: &Level) -> Vec<WallRise> {
    level
        .roofs
        .iter()
        .filter(|r| {
            r.dormers
                .iter()
                .any(|d| d.placement == DormerPlacement::Hanging)
        })
        .filter_map(|r| compute(p, level, r).ok())
        .flat_map(|g| g.rises)
        .collect()
}

// --- Toiture en vue plan (S15.5) -------------------------------------------------------------

/// Rôle d'une poignée de toiture en vue plan (S15.5/REQ-05).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandleRole {
    /// Pente d'un pan (losange).
    Slope,
    /// Débord d'égout d'un côté incliné (carré).
    Eave,
    /// Débord de rive d'un côté pignon (carré).
    Verge,
    /// Direction du faîtage d'un toit à deux pans (cercle de rotation).
    Ridge,
}

/// Poignée de toiture, en plan : position, direction du glissement ou centre de rotation, valeur
/// courante (degrés pour la pente et le faîtage, mm pour les débords).
#[derive(Debug, Clone, PartialEq)]
pub struct RoofHandle {
    pub role: HandleRole,
    /// Côté qui porte le pan (`Slope`).
    pub plane: Option<usize>,
    /// Côté du contour (`Eave`, `Verge`).
    pub side: Option<usize>,
    pub point: Point,
    /// Direction unitaire où la valeur augmente (`Slope`, `Eave`, `Verge`).
    pub axis: Option<Point>,
    /// Centre de rotation (`Ridge`).
    pub center: Option<Point>,
    pub value: f64,
}

/// Centre de gravité d'un polygone (moyenne des sommets s'il est dégénéré).
fn centroid(poly: &[Point]) -> Point {
    let a = signed_area(poly);
    let n = poly.len();
    if a.abs() < 1e-9 || n < 3 {
        let k = n.max(1) as f64;
        let s = poly
            .iter()
            .fold([0.0, 0.0], |s, p| [s[0] + p[0], s[1] + p[1]]);
        return [s[0] / k, s[1] / k];
    }
    let mut c = [0.0, 0.0];
    for i in 0..n {
        let (p, q) = (poly[i], poly[(i + 1) % n]);
        let w = p[0] * q[1] - q[0] * p[1];
        c[0] += (p[0] + q[0]) * w;
        c[1] += (p[1] + q[1]) * w;
    }
    [c[0] / (6.0 * a), c[1] / (6.0 * a)]
}

impl RoofGeometry {
    /// Pan sous le point `q` vu de dessus, débords compris (S15.5/REQ-02) : côté qui le porte.
    pub fn pan_at(&self, q: Point) -> Option<usize> {
        self.surface
            .iter()
            .find(|f| sk::inside_convex(&f.plan(), q))
            .map(|f| f.edge)
    }

    /// Contour d'égout vu de dessus : le contour des murs élargi des débords (S15.5/REQ-03).
    pub fn eave_outline(&self) -> Vec<Point> {
        offset_outline(&self.outline).map_or_else(Vec::new, |(_, pts)| pts)
    }

    /// Point d'un pan où poser sa flèche et sa pente : centre de son plus grand morceau.
    pub fn pan_label_point(&self, pan: &Pan) -> Option<Point> {
        pan.pieces
            .iter()
            .max_by(|a, b| signed_area(a).abs().total_cmp(&signed_area(b).abs()))
            .map(|p| centroid(p))
    }

    /// Direction du faîtage, en degrés dans `[0, 180)`.
    pub fn ridge_direction_deg(&self) -> f64 {
        let d = self.rect.u[1].atan2(self.rect.u[0]).to_degrees();
        d.rem_euclid(180.0)
    }

    /// Poignées de la toiture (S15.5/REQ-05) : une de pente par pan, une de débord par côté du
    /// contour, une de direction du faîtage pour un toit simple à deux pans.
    pub fn handles(&self, shape: RoofShape) -> Vec<RoofHandle> {
        let mut out = Vec::new();
        for pan in &self.pans {
            let Some(point) = self.pan_label_point(pan) else {
                continue;
            };
            let d = pan.downhill();
            out.push(RoofHandle {
                role: HandleRole::Slope,
                plane: Some(pan.edge),
                side: None,
                point,
                axis: Some([-d[0], -d[1]]),
                center: None,
                value: pan.slope_deg,
            });
        }
        for (i, e) in self.outline.iter().enumerate() {
            let (_, inner) = e.frame();
            let out_n = [-inner[0], -inner[1]];
            let mid = [(e.a[0] + e.b[0]) / 2.0, (e.a[1] + e.b[1]) / 2.0];
            let (role, value) = if e.inclined() {
                (HandleRole::Eave, e.eave_overhang)
            } else {
                (HandleRole::Verge, e.offset)
            };
            out.push(RoofHandle {
                role,
                plane: None,
                side: Some(i),
                point: [mid[0] + out_n[0] * e.offset, mid[1] + out_n[1] * e.offset],
                axis: Some(out_n),
                center: None,
                value,
            });
        }
        let [a, b] = self.ridge;
        let long = (b[0] - a[0]).hypot(b[1] - a[1]) > 1e-6;
        if !self.follows_outline && shape == RoofShape::Gable && long {
            out.push(RoofHandle {
                role: HandleRole::Ridge,
                plane: None,
                side: None,
                point: [b[0], b[1]],
                axis: None,
                center: Some([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]),
                value: self.ridge_direction_deg(),
            });
        }
        out
    }
}

/// Toiture et pan sous le point `q` du niveau (S15.5/REQ-02) : la dernière posée l'emporte.
pub fn pick(roofs: &[RoofGeometry], q: Point) -> Option<(ProjectId, usize)> {
    roofs
        .iter()
        .rev()
        .find_map(|g| g.pan_at(q).map(|i| (g.roof_id, i)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Deux annexes accolées dont les verticales diffèrent d'un arrondi : le mur monté en garde une.
    #[test]
    fn profils_confondus_a_un_arrondi_pres() {
        let a = [
            [0.0, 100.0],
            [1000.0, 200.0],
            [1000.0, 300.0],
            [2000.0, 300.0],
        ];
        let b = [
            [0.0, 50.0],
            [1000.004, 50.0],
            [1000.004, 400.0],
            [2000.0, 200.0],
        ];
        let top = highest_of(&a, &b);
        let upright = top.iter().filter(|q| (q[0] - 1000.0).abs() < 0.01).count();
        assert_eq!(upright, 2, "{top:?}");
        assert!((top[1][1] - 200.0).abs() < 1e-3 && (top[2][1] - 400.0).abs() < 1e-3);
        assert!((top[3][0] - 1500.0).abs() < 1.0, "{top:?}");
    }
}
