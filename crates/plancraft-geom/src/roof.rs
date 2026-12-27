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
//! toiture est posée sur ce rectangle et signalée simplifiée (S15.4/REQ-08). Toiture par pans
//! (S15.1, réglages par côté) : le vrai contour, côtés colinéaires fusionnés.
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
    RoofEdgeKind, RoofShape, RoofWindowOperation, Wall, WallCategory, WallSide,
};

use crate::roof_skeleton::{self as sk, ArcKind, SkelEdge};
use crate::{signed_area, Point, WallFrame};

/// Écart relatif d'aire sous lequel le contour est tenu pour le rectangle qui l'englobe.
pub const RECT_TOLERANCE: f64 = 0.005;
/// Angle sous lequel un mur est tenu pour perpendiculaire au faîtage (mur pignon), en degrés.
const GABLE_ANGLE_DEG: f64 = 2.0;
/// Marge, en plus de l'épaisseur du mur, pour reconnaître un mur au bout du rectangle, en mm.
const GABLE_MARGIN: f64 = 50.0;
/// Pignon le plus bas gardé (hauteur au-dessus du mur), en mm.
const MIN_GABLE: f64 = 1.0;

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
}

impl OutlineEdge {
    pub fn inclined(&self) -> bool {
        self.kind != RoofEdgeKind::Gable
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
}

impl Gable {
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
        let n = self.outline.len();
        let mut out: Option<[f64; 2]> = None;
        let mut add = |z: f64| {
            out = Some(out.map_or([z, z], |[a, b]| [a.min(z), b.max(z)]));
        };
        for k in 0..n {
            let (p, q) = (self.outline[k], self.outline[(k + 1) % n]);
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
        let pt = |t: f64, o: f64, z: f64| {
            let q = f.at(t, o);
            [q[0], q[1], z]
        };
        // Le contour (t, z) est trigonométrique vu depuis la face `lo` (normale −n) : la face
        // `hi` (normale n) le prend à rebours.
        let lo: Vec<P3> = self.outline.iter().map(|q| pt(q[0], f.lo, q[1])).collect();
        let mut hi: Vec<P3> = self.outline.iter().map(|q| pt(q[0], f.hi, q[1])).collect();
        hi.reverse();
        let mut out = vec![hi, lo];
        let n = self.outline.len();
        for k in 0..n {
            let (a, b) = (self.outline[k], self.outline[(k + 1) % n]);
            out.push(vec![
                pt(a[0], f.hi, a[1]),
                pt(b[0], f.hi, b[1]),
                pt(b[0], f.lo, b[1]),
                pt(a[0], f.lo, a[1]),
            ]);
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
    pub gables: Vec<Gable>,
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
        for f in &self.facets {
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
                    let other = (0..plans.len())
                        .find(|&j| j != i && sk::inside_convex(&plans[j], probe))
                        .map(|j| self.facets[j].edge);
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
    let c = contour_of(p, level, &r)?;
    let (outline, rect) = (c.pts, c.rect);
    let n = outline.len();
    Ok((0..n)
        .map(|i| {
            let (a, b) = (outline[i], outline[(i + 1) % n]);
            let kind = roof
                .edges
                .get(i)
                .map_or_else(|| default_kind(roof.shape, &rect, a, b), |e| e.kind);
            (a, kind)
        })
        .collect())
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

/// Côtés du contour d'une toiture, réglages résolus.
fn resolve_edges(roof: &Roof, pts: &[Point], rect: &OrientedRect) -> Vec<OutlineEdge> {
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
            }
        })
        .collect();
    for i in 0..n {
        out[i].offset = if out[i].inclined() {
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
    /// Hauteur de base, en mm depuis le dessus du plancher.
    base: f64,
}

fn contour_of(p: &Project, level: &Level, roof: &Roof) -> Result<Contour, RoofError> {
    let walls = exterior_walls(level);
    if walls.is_empty() {
        return Err(RoofError::NoExteriorWalls);
    }
    let rings = crate::slabs::footprint(&walls, &p.wall_types);
    // Anneaux extérieurs seulement (les cours intérieures restent sous la toiture).
    let outer: Vec<&Vec<Point>> = rings
        .iter()
        .enumerate()
        .filter(|(k, r)| {
            !r.is_empty()
                && !rings
                    .iter()
                    .enumerate()
                    .any(|(j, o)| j != *k && crate::elevation::contains(o, r[0]))
        })
        .map(|(_, r)| r)
        .collect();
    let points: Vec<Point> = outer.iter().flat_map(|r| r.iter().copied()).collect();
    let mut rect =
        oriented_rect(&points, roof.ridge_direction_deg).ok_or(RoofError::NoExteriorWalls)?;
    if roof.shape == RoofShape::Hip && rect.half_u + 1e-9 < rect.half_v {
        rect = rect.turned();
    }
    let area: f64 = outer.iter().map(|r| signed_area(r).abs()).sum();
    let follows_outline = !roof.edges.is_empty();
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
    let base = roof
        .base_height
        .unwrap_or_else(|| walls.iter().map(|w| w.height).fold(0.0, f64::max));
    Ok(Contour {
        pts,
        rect,
        simplified,
        base,
    })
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
    match compute_exact(p, level, roof)? {
        Some(g) => Ok(g),
        None => {
            let mut plain = roof.clone();
            plain.edges.clear();
            let mut g = compute_exact(p, level, &plain)?.ok_or(RoofError::NoExteriorWalls)?;
            g.simplified = true;
            Ok(g)
        }
    }
}

/// Toiture posée sur son contour ; `None` si ses lignes s'en échappent.
fn compute_exact(
    p: &Project,
    level: &Level,
    roof: &Roof,
) -> Result<Option<RoofGeometry>, RoofError> {
    let Contour {
        pts,
        rect,
        simplified,
        base,
    } = contour_of(p, level, roof)?;
    let follows_outline = !roof.edges.is_empty();
    let eave_z = level.elevation + base;
    let outline = resolve_edges(roof, &pts, &rect);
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
    let mut skel = sk::skeleton(&skel_edges).ok_or(RoofError::NoExteriorWalls)?;
    if !bounded(&outline, &grown, &skel) {
        return Ok(None);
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
    let ridge = main_ridge(&skel.lines_or_apex(&surface));
    let gables = gables(p, level, &outline, &surface);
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
                    return recess(d, level.elevation, pan, e, &walls);
                }
                // Une lucarne pendante suit son mur, où qu'il soit.
                let hung = (d.placement == DormerPlacement::Hanging)
                    .then(|| hanging(p, level, d, pan, e))
                    .flatten();
                let d = hung.as_ref().map_or(d, |(x, _)| x);
                let mut g = dormer(d, pan, e)?;
                let bays = crowned_bays(p, level, d, pan, e);
                if !bays.is_empty() {
                    pierce(&mut g, d, pan, e, &bays);
                }
                if let Some((_, w)) = hung {
                    for w in aligned_walls(p, level, d, e, w) {
                        cross_eave(p, d, pan, e, w, &mut g);
                        rises.extend(rise(p, level, d, pan, e, w));
                    }
                    // Le mur est d'un seul tenant : pas de trait au pied de la façade.
                    let foot = pan.top(d.position);
                    g.edges
                        .retain(|[a, b]| (a[2] - foot).abs() > 1e-6 || (b[2] - foot).abs() > 1e-6);
                }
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
        gables,
        dormers,
        rises,
        windows,
    }))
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

/// Murs pignons prolongés (S15.4/REQ-07) : murs extérieurs le long d'un côté en pignon,
/// prolongés jusqu'à la sous-face de la toiture.
fn gables(
    p: &Project,
    level: &Level,
    outline: &[OutlineEdge],
    surface: &[RoofFacet],
) -> Vec<Gable> {
    let sin_max = GABLE_ANGLE_DEG.to_radians().sin();
    let mut out = Vec::new();
    for w0 in level
        .walls
        .iter()
        .filter(|x| x.category == WallCategory::Wall)
    {
        let len = w0.length();
        if len < 1e-6 {
            continue;
        }
        let d = [
            (w0.end[0] - w0.start[0]) / len,
            (w0.end[1] - w0.start[1]) / len,
        ];
        let on_gable = outline.iter().filter(|e| !e.inclined()).any(|e| {
            let (ed, en) = e.frame();
            if (d[0] * ed[1] - d[1] * ed[0]).abs() > sin_max {
                return false;
            }
            let mid = [
                (w0.start[0] + w0.end[0]) / 2.0,
                (w0.start[1] + w0.end[1]) / 2.0,
            ];
            let dist = en[0] * (mid[0] - e.a[0]) + en[1] * (mid[1] - e.a[1]);
            if dist < -GABLE_MARGIN || dist > w0.thickness + GABLE_MARGIN {
                return false;
            }
            // Recouvrement le long du côté.
            let el = (e.b[0] - e.a[0]) * ed[0] + (e.b[1] - e.a[1]) * ed[1];
            let s0 = (w0.start[0] - e.a[0]) * ed[0] + (w0.start[1] - e.a[1]) * ed[1];
            let s1 = (w0.end[0] - e.a[0]) * ed[0] + (w0.end[1] - e.a[1]) * ed[1];
            s0.max(s1).min(el) - s0.min(s1).max(0.0) > 1.0
        });
        if !on_gable {
            continue;
        }
        let wall_top = level.elevation + w0.height;
        // Sous-face le long du tracé : morceaux du dessus traversés.
        let a = w0.start;
        let b = w0.end;
        let mut prof: Vec<Point> = Vec::new();
        for f in surface {
            let plan = f.plan();
            if let Some([t0, t1]) = clip_segment_convex(a, b, &plan) {
                let pl = sk::plane_of(&f.pts);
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
        out.push(Gable {
            wall_id: w0.id,
            frame: WallFrame::of(w0, &p.wall_types),
            outline: poly,
            base: wall_top,
        });
    }
    out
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

/// Polygone plan convexe moins un trou convexe trigonométrique (en plan) : morceaux convexes.
pub(crate) fn subtract_convex(pts: &[P3], hole: &[Point]) -> Vec<Vec<P3>> {
    let n = hole.len();
    let mut out = Vec::new();
    let mut rest = pts.to_vec();
    for k in 0..n {
        let (p, q) = (hole[k], hole[(k + 1) % n]);
        let outside = clip_half(&rest, p, q, false);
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
            let back = PEDIMENT_DEPTH.min(de / 2.0);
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
        let q = at(s, -2.0);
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
        plane: d.plane as usize,
        faces,
        edges,
        joints: Vec::new(),
        lines: Vec::new(),
        symbol,
        footprint,
        notches: Vec::new(),
        crossings: Vec::new(),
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
