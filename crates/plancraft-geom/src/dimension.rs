//! Cotation automatique (S07.1) : chaînes extérieures, cotes intérieures des pièces, ouvertures,
//! hauteurs en élévation ; placement des textes sans chevauchement.
//!
//! Le projet n'enregistre que les options et le style de chaque vue ; les cotes sont calculées
//! ici à chaque lecture, depuis les murs et les ouvertures : elles suivent toujours le modèle
//! (REQ-06). Une cote mesure entre deux **points mesurés** posés sur les objets (faces, coins,
//! tableaux) ; sa ligne est parallèle au segment qu'elle cote.
//!
//! Côtés du bâtiment : les quatre directions des axes principaux (comme les façades). Une face
//! qui n'est d'équerre avec aucun d'eux est cotée parallèlement à elle-même.

use plancraft_model::{
    AutoDimensions, DimensionStyle, Elevation, Level, Opening, Project, ProjectId, Wall, WallSide,
};

use crate::ceiling::contains;
use crate::elevation::{azimuth_normal, main_axes, Drawing, LineKind};
use crate::rooms::Region;
use crate::slabs::footprint;
use crate::{dot, Point, WallFrame};

/// Avance d'un caractère de la police à traits, en hauteurs de capitale.
pub const TEXT_ADVANCE: f64 = 0.85;
/// Largeur d'un glyphe, en hauteurs de capitale (4 sur une grille de 6).
const GLYPH_WIDTH: f64 = 4.0 / 6.0;
/// Écart entre la ligne de cote et son texte, en hauteurs de texte.
const TEXT_GAP: f64 = 0.4;
/// Cosinus au-delà duquel une face est d'équerre avec un côté (environ 8°).
const SQUARE_COS: f64 = 0.99;
/// Écart sous lequel deux points d'une chaîne sont confondus, en mm.
const MERGE_MM: f64 = 1.0;
/// Écart (mm) sous lequel deux angles de façade ne font qu'une borne : défaut d'équerre de murs
/// tracés à la souris, pas un décrochement.
const CORNER_MM: f64 = 20.0;
/// Pas de déplacement d'un texte qui en chevauche un autre, en hauteurs de texte.
const STEP: f64 = 1.5;
/// Nombre maximal de déplacements essayés pour un texte.
const MAX_STEPS: usize = 400;

/// Texte de hauteur de capitale `h` coupé entre ses mots, et dans un mot trop long, en lignes de
/// largeur `width` au plus.
pub fn wrap_text(text: &str, h: f64, width: f64) -> Vec<String> {
    let fits = |s: &str| text_width(s, h) <= width;
    let mut out: Vec<String> = Vec::new();
    for w in text.split_whitespace() {
        if let Some(l) = out.last_mut() {
            let joined = format!("{l} {w}");
            if fits(&joined) {
                *l = joined;
                continue;
            }
        }
        let mut row = String::new();
        for c in w.chars() {
            row.push(c);
            if !fits(&row) && row.chars().count() > 1 {
                // Coupe au trait d'union s'il y en a un, sinon à la lettre qui dépasse.
                let cut = row[..row.len() - c.len_utf8()]
                    .rfind('-')
                    .map_or(row.len() - c.len_utf8(), |i| i + 1);
                let rest = row.split_off(cut);
                out.push(std::mem::replace(&mut row, rest));
            }
        }
        out.push(row);
    }
    out
}

/// Largeur d'un texte de hauteur de capitale `h` dans la police à traits.
pub fn text_width(text: &str, h: f64) -> f64 {
    let n = text.chars().count() as f64;
    if n == 0.0 {
        0.0
    } else {
        (n - 1.0) * TEXT_ADVANCE * h + GLYPH_WIDTH * h
    }
}

/// Valeur d'une longueur dans l'unité et la précision du style (REQ-08) : une demi-unité
/// s'arrondit au-dessus (3425 mm au centimètre : `343`) ; virgule décimale en français.
pub fn format_value(mm: f64, style: &DimensionStyle, lang: &str) -> String {
    let v = mm / style.unit.mm();
    let step = style.precision;
    let q = ((v / step) + 0.5 + 1e-9).floor() * step;
    let mut decimals = 0usize;
    while decimals < 6 {
        let k = step * 10f64.powi(decimals as i32);
        if (k - k.round()).abs() < 1e-9 {
            break;
        }
        decimals += 1;
    }
    let s = format!("{q:.decimals$}");
    if lang.starts_with("fr") {
        s.replace('.', ",")
    } else {
        s
    }
}

/// Nature d'une cote automatique.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DimensionKind {
    /// Chaîne extérieure des ouvertures (la plus proche du bâtiment, REQ-02).
    ExteriorOpenings,
    /// Chaîne extérieure des décrochements de façade.
    ExteriorSteps,
    /// Longueur hors tout d'un côté.
    ExteriorOverall,
    /// Dimension intérieure d'une pièce (REQ-03).
    Interior,
    /// Largeur et position d'une ouverture entre les murs voisins (REQ-04).
    Opening,
    /// Hauteurs des niveaux en élévation (REQ-11).
    LevelHeights,
    /// Allège et hauteur d'une baie en élévation (REQ-11).
    OpeningHeights,
    /// Largeurs des modules de cuisine en élévation (S10.4).
    ModuleWidths,
    /// Hauteurs de cuisine en élévation : plan de travail, crédence, meubles hauts (S10.4).
    FittingHeights,
    /// Hauteur d'un point de service (prise, sortie de câble, arrivée d'eau) en élévation
    /// (S10.4).
    ServiceHeight,
    /// Cote manuelle linéaire (S07.2).
    Linear,
    /// Cote manuelle angulaire, en degrés (S07.2).
    Angular,
    /// Cote manuelle de rayon (S07.2).
    Radius,
}

/// Texte posé : centre de sa boîte, direction de lecture, hauteur et largeur en mm du dessin.
#[derive(Debug, Clone, PartialEq, serde::Serialize, schemars::JsonSchema)]
pub struct Label {
    pub text: String,
    /// Centre de la boîte du texte.
    pub at: Point,
    /// Direction de lecture, en radians depuis `+x` (dans `(-π/2, π/2]` : lisible du bas ou
    /// de la droite).
    pub angle: f64,
    /// Hauteur des capitales.
    pub height: f64,
    pub width: f64,
    /// Ligne de rappel du texte déplacé hors de sa place jusqu'à sa cote.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub leader: Option<[Point; 2]>,
    /// Texte forcé à la place de la valeur (S07.2/REQ-09), dessiné dans un style distinct.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub forced: bool,
}

impl Label {
    fn dir(&self) -> Point {
        [self.angle.cos(), self.angle.sin()]
    }

    /// Coins de la boîte du texte, marge d'un quart de hauteur comprise.
    pub fn corners(&self) -> [Point; 4] {
        let d = self.dir();
        let up = [-d[1], d[0]];
        let m = self.height / 4.0;
        let (hw, hh) = (self.width / 2.0 + m, self.height / 2.0 + m);
        let c = self.at;
        let at = |sx: f64, sy: f64| {
            [
                c[0] + d[0] * hw * sx + up[0] * hh * sy,
                c[1] + d[1] * hw * sx + up[1] * hh * sy,
            ]
        };
        [at(-1.0, -1.0), at(1.0, -1.0), at(1.0, 1.0), at(-1.0, 1.0)]
    }

    /// Vrai si les boîtes de deux textes se recouvrent (axes séparateurs).
    pub fn overlaps(&self, other: &Label) -> bool {
        let (a, b) = (self.corners(), other.corners());
        for poly in [&a, &b] {
            for i in 0..4 {
                let e = [
                    poly[(i + 1) % 4][0] - poly[i][0],
                    poly[(i + 1) % 4][1] - poly[i][1],
                ];
                let axis = [-e[1], e[0]];
                let proj = |q: &[Point; 4]| {
                    q.iter()
                        .map(|p| dot(*p, axis))
                        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
                            (lo.min(v), hi.max(v))
                        })
                };
                let (a0, a1) = proj(&a);
                let (b0, b1) = proj(&b);
                if a1 <= b0 || b1 <= a0 {
                    return false;
                }
            }
        }
        true
    }
}

/// Cote automatique : entre deux points mesurés, ligne de cote et texte.
#[derive(Debug, Clone, PartialEq, serde::Serialize, schemars::JsonSchema)]
pub struct Dimension {
    pub kind: DimensionKind,
    /// Points mesurés, sur les objets.
    pub a: Point,
    pub b: Point,
    /// Extrémités de la ligne de cote (en face de `a` puis de `b`).
    pub line: [Point; 2],
    /// Longueur mesurée en mm.
    pub value: f64,
    pub label: Label,
    /// Objets cotés (murs, ouvertures, pièces, niveaux).
    pub objects: Vec<ProjectId>,
    /// Cote manuelle : son identifiant (S07.2).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<ProjectId>,
    /// Cote angulaire : arc de cote à la place de la ligne.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arc: Option<DimensionArc>,
}

/// Arc d'une cote angulaire : centre, rayon, angle de départ et balayage (radians, sens
/// trigonométrique si positif).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, schemars::JsonSchema)]
pub struct DimensionArc {
    pub center: Point,
    pub radius: f64,
    pub start: f64,
    pub sweep: f64,
}

/// Repère d'altitude posé (S07.2/REQ-07).
#[derive(Debug, Clone, PartialEq, serde::Serialize, schemars::JsonSchema)]
pub struct Mark {
    pub id: ProjectId,
    /// Point visé.
    pub at: Point,
    /// Altitude par rapport au zéro du projet, en mm.
    pub elevation: f64,
    /// Texte signé en mètres (`+2,70`).
    pub label: Label,
}

/// Note posée près d'un objet : largeur sur hauteur et allège d'une fenêtre (REQ-05).
#[derive(Debug, Clone, PartialEq, serde::Serialize, schemars::JsonSchema)]
pub struct Note {
    pub object_id: ProjectId,
    pub label: Label,
}

/// Cotes automatiques d'une vue.
#[derive(Debug, Clone, PartialEq, Default, serde::Serialize, schemars::JsonSchema)]
pub struct Dimensions {
    pub dimensions: Vec<Dimension>,
    pub notes: Vec<Note>,
    /// Repères d'altitude (S07.2).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<Mark>,
}

impl Dimensions {
    /// Nombre de cotes et de notes.
    pub fn count(&self) -> usize {
        self.dimensions.len() + self.notes.len()
    }

    /// Tous les textes.
    pub fn labels(&self) -> impl Iterator<Item = &Label> {
        self.dimensions
            .iter()
            .map(|d| &d.label)
            .chain(self.notes.iter().map(|n| &n.label))
            .chain(self.marks.iter().map(|m| &m.label))
    }
}

// --- Chaînes ---------------------------------------------------------------------------------

/// Point d'une chaîne : abscisse le long de la ligne, point mesuré, objet.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Stop {
    pub(crate) s: f64,
    pub(crate) at: Point,
    pub(crate) object: Option<ProjectId>,
}

/// Chaîne de cotes le long de `t`, ligne à l'ordonnée `h` le long de `n` (`p = s t + h n`).
pub(crate) struct Chain {
    pub(crate) kind: DimensionKind,
    pub(crate) t: Point,
    pub(crate) n: Point,
    pub(crate) h: f64,
    pub(crate) stops: Vec<Stop>,
    pub(crate) objects: Vec<ProjectId>,
}

/// Paramètres de dessin : hauteur des textes et distance entre chaînes, en mm du dessin.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Sizes {
    pub(crate) text: f64,
    pub(crate) offset: f64,
}

pub(crate) fn sizes(style: &DimensionStyle, scale: u32) -> Sizes {
    let k = f64::from(scale.max(1));
    Sizes {
        text: style.text_mm * k,
        offset: style.offset_mm * k,
    }
}

pub(crate) fn add(a: Point, b: Point, k: f64) -> Point {
    [a[0] + b[0] * k, a[1] + b[1] * k]
}

pub(crate) fn len(a: Point, b: Point) -> f64 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

/// Direction de lecture d'un texte posé le long de `t` : vers la droite, ou vers le haut pour
/// un texte vertical.
pub(crate) fn readable(t: Point) -> Point {
    if t[0] < -1e-9 || (t[0].abs() <= 1e-9 && t[1] < 0.0) {
        [-t[0], -t[1]]
    } else {
        t
    }
}

pub(crate) fn label(text: String, at: Point, dir: Point, h: f64) -> Label {
    let d = readable(dir);
    Label {
        width: text_width(&text, h),
        text,
        at,
        angle: d[1].atan2(d[0]),
        height: h,
        leader: None,
        forced: false,
    }
}

/// Cotes d'une chaîne : une par intervalle entre deux points consécutifs, texte au-dessus de la
/// ligne (côté `n`).
pub(crate) fn chain_dimensions(
    c: Chain,
    sz: Sizes,
    style: &DimensionStyle,
    lang: &str,
    out: &mut Vec<Dimension>,
) {
    let mut stops = c.stops;
    stops.sort_by(|a, b| a.s.total_cmp(&b.s));
    stops.dedup_by(|b, a| (b.s - a.s).abs() < MERGE_MM);
    for w in stops.windows(2) {
        let (p, q) = (w[0], w[1]);
        let value = q.s - p.s;
        if value < MERGE_MM {
            continue;
        }
        let la = add([c.t[0] * p.s, c.t[1] * p.s], c.n, c.h);
        let lb = add([c.t[0] * q.s, c.t[1] * q.s], c.n, c.h);
        let mid = [(la[0] + lb[0]) / 2.0, (la[1] + lb[1]) / 2.0];
        let text = format_value(value, style, lang);
        let d = readable(c.t);
        let up = [-d[1], d[0]];
        let at = add(mid, up, sz.text * (0.5 + TEXT_GAP));
        let mut objects = c.objects.clone();
        for o in [p.object, q.object].into_iter().flatten() {
            if !objects.contains(&o) {
                objects.push(o);
            }
        }
        out.push(Dimension {
            kind: c.kind,
            a: p.at,
            b: q.at,
            line: [la, lb],
            value,
            label: label(text, at, c.t, sz.text),
            objects,
            id: None,
            arc: None,
        });
    }
}

// --- Plan ------------------------------------------------------------------------------------

/// Face extérieure d'un anneau de l'emprise : extrémités et normale sortante.
#[derive(Debug, Clone, Copy)]
struct Edge {
    a: Point,
    b: Point,
    out: Point,
}

/// Anneaux extérieurs de l'emprise : ceux dont aucun sommet n'est strictement dans un autre
/// anneau (les autres bordent des cours intérieures).
fn outer_rings(rings: &[Vec<Point>]) -> Vec<&Vec<Point>> {
    rings
        .iter()
        .enumerate()
        .filter(|(i, r)| {
            !rings.iter().enumerate().any(|(j, o)| {
                let ring: Region = vec![o.clone()];
                j != *i
                    && r.iter()
                        .any(|p| contains(&ring, *p) && !on_boundary(&ring, *p))
            })
        })
        .map(|(_, r)| r)
        .collect()
}

fn edges(rings: &[&Vec<Point>]) -> Vec<Edge> {
    let mut out = Vec::new();
    for r in rings {
        let ccw = crate::signed_area(r) > 0.0;
        let n = r.len();
        for i in 0..n {
            let (a, b) = (r[i], r[(i + 1) % n]);
            let l = len(a, b);
            if l < MERGE_MM {
                continue;
            }
            let right = [(b[1] - a[1]) / l, -(b[0] - a[0]) / l];
            let out_n = if ccw { right } else { [-right[0], -right[1]] };
            out.push(Edge { a, b, out: out_n });
        }
    }
    out
}

/// Ouverture d'un mur vue d'une de ses faces : points du tableau sur cette face.
struct FaceOpening<'a> {
    wall: &'a Wall,
    opening: &'a Opening,
    /// Normale sortante de la face.
    out: Point,
    /// Bords du tableau sur la face.
    a: Point,
    b: Point,
    /// Décalage de la face le long de la normale du mur.
    face: f64,
    frame: WallFrame,
}

/// Face d'une ouverture tournée vers l'extérieur, s'il en est une : un point juste devant la
/// face (au-delà d'un éventuel doublage) est hors de l'emprise.
fn exterior_face<'a>(
    w: &'a Wall,
    o: &'a Opening,
    f: WallFrame,
    region: &Region,
) -> Option<FaceOpening<'a>> {
    let mid = o.offset + o.width / 2.0;
    for side in [WallSide::Right, WallSide::Left] {
        let face = f.face(side);
        let out = match side {
            WallSide::Left => f.n,
            WallSide::Right => [-f.n[0], -f.n[1]],
        };
        let c = f.at(mid, face);
        let outside = [5.0, 100.0, 250.0, 400.0]
            .iter()
            .any(|d| !contains(region, add(c, out, *d)));
        if outside {
            return Some(FaceOpening {
                wall: w,
                opening: o,
                out,
                a: f.at(o.offset, face),
                b: f.at(o.offset + o.width, face),
                face,
                frame: f,
            });
        }
    }
    None
}

/// Face d'une ouverture tournée vers une pièce : l'autre face qu'une face extérieure, sinon le
/// côté où la porte s'ouvre.
fn interior_face<'a>(
    w: &'a Wall,
    o: &'a Opening,
    f: WallFrame,
    exterior: Option<WallSide>,
) -> FaceOpening<'a> {
    let side = match exterior {
        Some(WallSide::Left) => WallSide::Right,
        Some(WallSide::Right) => WallSide::Left,
        None => o.opens_to,
    };
    let face = f.face(side);
    let out = match side {
        WallSide::Left => f.n,
        WallSide::Right => [-f.n[0], -f.n[1]],
    };
    FaceOpening {
        wall: w,
        opening: o,
        out,
        a: f.at(o.offset, face),
        b: f.at(o.offset + o.width, face),
        face,
        frame: f,
    }
}

fn side_of(f: &WallFrame, out: Point) -> WallSide {
    if dot(out, f.n) > 0.0 {
        WallSide::Left
    } else {
        WallSide::Right
    }
}

/// Intervalle `[s0, s1]` (`s0 ≤ 0 ≤ s1`) de la droite `p + s d` à l'intérieur de `region`.
fn chord(region: &Region, p: Point, d: Point) -> Option<(f64, f64)> {
    let mut hits = Vec::new();
    for ring in region {
        let n = ring.len();
        for i in 0..n {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            let e = [b[0] - a[0], b[1] - a[1]];
            let den = d[0] * e[1] - d[1] * e[0];
            if den.abs() < 1e-12 {
                continue;
            }
            let ap = [a[0] - p[0], a[1] - p[1]];
            let s = (ap[0] * e[1] - ap[1] * e[0]) / den;
            let u = (ap[0] * d[1] - ap[1] * d[0]) / den;
            if (-1e-9..=1.0 + 1e-9).contains(&u) {
                hits.push(s);
            }
        }
    }
    let lo = hits
        .iter()
        .copied()
        .filter(|s| *s <= 1e-9)
        .fold(f64::NEG_INFINITY, f64::max);
    let hi = hits
        .iter()
        .copied()
        .filter(|s| *s >= -1e-9)
        .fold(f64::INFINITY, f64::min);
    (lo.is_finite() && hi.is_finite() && hi - lo > MERGE_MM).then_some((lo, hi))
}

/// Cotes automatiques du niveau `level` en plan, textes à l'échelle `1:scale` (`lang` : virgule
/// décimale).
pub fn plan(
    p: &Project,
    level: &Level,
    auto: &AutoDimensions,
    style: &DimensionStyle,
    scale: u32,
    lang: &str,
) -> Dimensions {
    let sz = sizes(style, scale);
    let mut dims = Vec::new();
    let mut notes = Vec::new();
    let types = &p.wall_types;
    let rings = footprint(&level.walls, types);
    let region: Region = rings.clone();
    let outer = outer_rings(&rings);
    let all_edges = edges(&outer);

    // Ouvertures : face extérieure éventuelle, face intérieure.
    let mut exterior: Vec<FaceOpening> = Vec::new();
    let mut interior: Vec<FaceOpening> = Vec::new();
    for w in &level.walls {
        let f = WallFrame::of(w, types);
        for o in &w.openings {
            let ext = exterior_face(w, o, f, &region);
            let ext_side = ext.as_ref().map(|e| side_of(&e.frame, e.out));
            interior.push(interior_face(w, o, f, ext_side));
            if let Some(e) = ext {
                exterior.push(e);
            }
        }
    }

    if auto.exterior && !all_edges.is_empty() {
        exterior_chains(
            &all_edges,
            &outer,
            &exterior,
            auto.openings,
            sz,
            style,
            lang,
            &mut dims,
        );
    }
    if auto.interior {
        interior_dimensions(p, level, sz, style, lang, &mut dims);
    }
    if auto.openings {
        let on_chain: Vec<ProjectId> = if auto.exterior {
            exterior.iter().map(|e| e.opening.id).collect()
        } else {
            Vec::new()
        };
        for fo in interior
            .iter()
            .filter(|fo| !on_chain.contains(&fo.opening.id))
        {
            opening_dimensions(level, fo, sz, style, lang, &mut dims);
        }
    }
    if auto.opening_heights {
        for fo in interior.iter().filter(|fo| fo.opening.kind.is_window()) {
            let o = fo.opening;
            let sill = if lang.starts_with("fr") {
                "all."
            } else {
                "sill"
            };
            let text = format!(
                "{} × {} / {sill} {}",
                format_value(o.width, style, lang),
                format_value(o.height, style, lang),
                format_value(o.sill, style, lang),
            );
            let mid = [(fo.a[0] + fo.b[0]) / 2.0, (fo.a[1] + fo.b[1]) / 2.0];
            let at = add(mid, fo.out, sz.text * 1.5);
            notes.push(Note {
                object_id: o.id,
                label: label(text, at, fo.frame.d, sz.text),
            });
        }
    }
    let mut d = Dimensions {
        dimensions: dims,
        notes,
        marks: Vec::new(),
    };
    place_labels(&mut d, Vec::new());
    d
}

/// Chaînes extérieures : pour chaque côté, ouvertures, décrochements, hors tout (REQ-01,
/// REQ-02) ; faces de biais cotées parallèlement à elles-mêmes.
#[allow(clippy::too_many_arguments)]
fn exterior_chains(
    all_edges: &[Edge],
    outer: &[&Vec<Point>],
    exterior: &[FaceOpening],
    with_openings: bool,
    sz: Sizes,
    style: &DimensionStyle,
    lang: &str,
    out: &mut Vec<Dimension>,
) {
    let vertices: Vec<Point> = outer.iter().flat_map(|r| r.iter().copied()).collect();
    let axes = main_axes_of_edges(all_edges);
    for n in axes {
        // Ligne de cote tournée vers la droite de l'observateur qui regarde le bâtiment.
        let t = [n[1], -n[0]];
        let facing: Vec<&Edge> = all_edges
            .iter()
            .filter(|e| dot(e.out, n) > SQUARE_COS)
            .collect();
        if facing.is_empty() {
            continue;
        }
        let reach = vertices
            .iter()
            .map(|v| dot(*v, n))
            .fold(f64::NEG_INFINITY, f64::max);
        let stop = |p: Point, object: Option<ProjectId>| Stop {
            s: dot(p, t),
            at: p,
            object,
        };
        let corners = merge_corners(
            facing
                .iter()
                .flat_map(|e| [stop(e.a, None), stop(e.b, None)])
                .collect(),
        );
        let (smin, smax) = vertices
            .iter()
            .fold((None::<Point>, None::<Point>), |(lo, hi), v| {
                let s = dot(*v, t);
                (
                    Some(lo.map_or(*v, |l| if s < dot(l, t) { *v } else { l })),
                    Some(hi.map_or(*v, |h| if s > dot(h, t) { *v } else { h })),
                )
            });
        let (Some(vmin), Some(vmax)) = (smin, smax) else {
            continue;
        };
        // Bout du bâtiment à un défaut d'équerre près de l'angle de la façade : c'est cet angle.
        let end = |v: Point, corner: Option<&Stop>| {
            let e = stop(v, None);
            match corner {
                Some(c) if (c.s - e.s).abs() < CORNER_MM => *c,
                _ => e,
            }
        };
        let ends = [end(vmin, corners.first()), end(vmax, corners.last())];
        let mut chains: Vec<(DimensionKind, Vec<Stop>, Vec<ProjectId>)> = Vec::new();
        // Chaîne des ouvertures.
        let side_openings: Vec<&FaceOpening> = exterior
            .iter()
            .filter(|fo| dot(fo.out, n) > SQUARE_COS)
            .collect();
        if with_openings && !side_openings.is_empty() {
            let mut stops = corners.clone();
            stops.extend(ends);
            let mut objects = Vec::new();
            for fo in &side_openings {
                stops.push(stop(fo.a, Some(fo.opening.id)));
                stops.push(stop(fo.b, Some(fo.opening.id)));
                if !objects.contains(&fo.wall.id) {
                    objects.push(fo.wall.id);
                }
            }
            chains.push((DimensionKind::ExteriorOpenings, stops, objects));
        }
        // Décrochements : seulement s'il y en a (sinon, c'est le hors tout).
        let mut steps = corners.clone();
        steps.extend(ends);
        if distinct(&steps) > 2 {
            chains.push((DimensionKind::ExteriorSteps, steps, Vec::new()));
        }
        chains.push((DimensionKind::ExteriorOverall, ends.to_vec(), Vec::new()));
        for (k, (kind, stops, objects)) in chains.into_iter().enumerate() {
            chain_dimensions(
                Chain {
                    kind,
                    t,
                    n,
                    h: reach + sz.offset * (k as f64 + 1.0),
                    stops,
                    objects,
                },
                sz,
                style,
                lang,
                out,
            );
        }
    }
    // Faces de biais : longueur et ouvertures, parallèlement à la face.
    for e in all_edges {
        if axes.iter().any(|n| dot(e.out, *n) > SQUARE_COS) {
            continue;
        }
        let t = {
            let l = len(e.a, e.b);
            [(e.b[0] - e.a[0]) / l, (e.b[1] - e.a[1]) / l]
        };
        let n = e.out;
        let stop = |p: Point, object: Option<ProjectId>| Stop {
            s: dot(p, t),
            at: p,
            object,
        };
        let base = dot(e.a, n);
        let mut stops = vec![stop(e.a, None), stop(e.b, None)];
        let mut objects = Vec::new();
        if with_openings {
            for fo in exterior.iter().filter(|fo| {
                dot(fo.out, n) > SQUARE_COS
                    && crate::segment_distance(fo.a, e.a, e.b) < fo.frame.hi - fo.frame.lo + 500.0
            }) {
                stops.push(stop(fo.a, Some(fo.opening.id)));
                stops.push(stop(fo.b, Some(fo.opening.id)));
                objects.push(fo.wall.id);
            }
        }
        let k = if stops.len() > 2 { 2.0 } else { 1.0 };
        if stops.len() > 2 {
            chain_dimensions(
                Chain {
                    kind: DimensionKind::ExteriorOpenings,
                    t,
                    n,
                    h: base + sz.offset,
                    stops: stops.clone(),
                    objects,
                },
                sz,
                style,
                lang,
                out,
            );
        }
        chain_dimensions(
            Chain {
                kind: DimensionKind::ExteriorOverall,
                t,
                n,
                h: base + sz.offset * k,
                stops: stops[..2].to_vec(),
                objects: Vec::new(),
            },
            sz,
            style,
            lang,
            out,
        );
    }
}

/// Angles d'une façade, triés, ceux à moins de [`CORNER_MM`] réunis ; le premier et le dernier
/// restent.
fn merge_corners(mut corners: Vec<Stop>) -> Vec<Stop> {
    corners.sort_by(|a, b| a.s.total_cmp(&b.s));
    let last = corners.last().copied();
    let mut out: Vec<Stop> = Vec::new();
    for c in corners {
        if out.last().is_none_or(|p| c.s - p.s >= CORNER_MM) {
            out.push(c);
        }
    }
    if let Some(l) = last {
        if out.len() > 1 {
            out.pop_if(|p| l.s - p.s < CORNER_MM);
            out.push(l);
        }
    }
    out
}

/// Nombre de points distincts d'une chaîne.
fn distinct(stops: &[Stop]) -> usize {
    let mut s: Vec<f64> = stops.iter().map(|p| p.s).collect();
    s.sort_by(f64::total_cmp);
    s.dedup_by(|b, a| (*b - *a).abs() < MERGE_MM);
    s.len()
}

/// Normales des quatre côtés : axes principaux des faces de l'emprise (orientation moyenne
/// pondérée par la longueur, modulo 90°).
fn main_axes_of_edges(edges: &[Edge]) -> [Point; 4] {
    let (mut c, mut s) = (0.0, 0.0);
    for e in edges {
        let l = len(e.a, e.b);
        let a = e.out[1].atan2(e.out[0]);
        c += l * (4.0 * a).cos();
        s += l * (4.0 * a).sin();
    }
    let theta = if c == 0.0 && s == 0.0 {
        0.0
    } else {
        s.atan2(c) / 4.0
    };
    let mut out = [[0.0; 2]; 4];
    for (k, o) in out.iter_mut().enumerate() {
        let a = theta + std::f64::consts::FRAC_PI_2 * k as f64;
        // Arrondi : des murs d'équerre donnent des axes exacts.
        *o = [round9(a.cos()), round9(a.sin())];
    }
    out
}

fn round9(v: f64) -> f64 {
    (v * 1e9).round() / 1e9
}

/// Dimensions intérieures principales de chaque pièce (REQ-03) : de face à face, le long des
/// deux axes principaux, par un point de la pièce.
fn interior_dimensions(
    p: &Project,
    level: &Level,
    sz: Sizes,
    style: &DimensionStyle,
    lang: &str,
    out: &mut Vec<Dimension>,
) {
    let az = main_axes(p)[0];
    let v = azimuth_normal(az);
    let u = [v[1], -v[0]];
    for room in &level.rooms {
        let region: &Region = &room.polygon;
        let Some(c) = inner_point(region, u) else {
            continue;
        };
        let (Some(cu), Some(cv)) = (chord(region, c, u), chord(region, c, v)) else {
            continue;
        };
        // Les deux cotes se croisent hors de leurs textes : chacune décalée d'un quart de
        // l'autre.
        let pu = {
            let q = add(c, v, (cv.1 - cv.0) / 4.0);
            if contains(region, q) {
                q
            } else {
                c
            }
        };
        let pv = {
            let q = add(c, u, (cu.1 - cu.0) / 4.0);
            if contains(region, q) {
                q
            } else {
                c
            }
        };
        for (p0, d) in [(pu, u), (pv, v)] {
            let Some((s0, s1)) = chord(region, p0, d) else {
                continue;
            };
            let (a, b) = (add(p0, d, s0), add(p0, d, s1));
            let base = dot(p0, [-d[1], d[0]]);
            let t = d;
            chain_dimensions(
                Chain {
                    kind: DimensionKind::Interior,
                    t,
                    n: [-d[1], d[0]],
                    h: base,
                    stops: vec![
                        Stop {
                            s: dot(a, t),
                            at: a,
                            object: None,
                        },
                        Stop {
                            s: dot(b, t),
                            at: b,
                            object: None,
                        },
                    ],
                    objects: vec![room.id],
                },
                sz,
                style,
                lang,
                out,
            );
        }
    }
}

/// Point intérieur d'une région : son barycentre s'il y est, sinon le milieu de la plus longue
/// corde le long de `u` passant par le centre de son emprise.
fn inner_point(region: &Region, u: Point) -> Option<Point> {
    let outer = region.first()?;
    let n = outer.len() as f64;
    if n == 0.0 {
        return None;
    }
    let c = [
        outer.iter().map(|p| p[0]).sum::<f64>() / n,
        outer.iter().map(|p| p[1]).sum::<f64>() / n,
    ];
    if contains(region, c) && !on_boundary(region, c) {
        return Some(c);
    }
    let [x0, y0, x1, y1] = crate::bbox(outer.iter())?;
    let v = [-u[1], u[0]];
    let mut best: Option<(f64, Point)> = None;
    for k in 1..20 {
        let f = k as f64 / 20.0;
        let q = [x0 + (x1 - x0) * f, y0 + (y1 - y0) * f];
        for base in [q, add(c, v, dot([q[0] - c[0], q[1] - c[1]], v))] {
            if !contains(region, base) || on_boundary(region, base) {
                continue;
            }
            if let Some((s0, s1)) = chord(region, base, u) {
                let m = add(base, u, (s0 + s1) / 2.0);
                if best.is_none_or(|(l, _)| s1 - s0 > l) {
                    best = Some((s1 - s0, m));
                }
            }
        }
    }
    best.map(|(_, m)| m)
}

fn on_boundary(region: &Region, p: Point) -> bool {
    region.iter().any(|ring| {
        (0..ring.len())
            .any(|i| crate::segment_distance(p, ring[i], ring[(i + 1) % ring.len()]) < 1e-6)
    })
}

/// Largeur d'une ouverture et sa position entre les murs voisins (REQ-04) : chaîne le long de
/// sa face côté pièce, de face de mur voisin à face de mur voisin.
fn opening_dimensions(
    level: &Level,
    fo: &FaceOpening,
    sz: Sizes,
    style: &DimensionStyle,
    lang: &str,
    out: &mut Vec<Dimension>,
) {
    let f = fo.frame;
    let t = f.d;
    let o = fo.opening;
    // Droite juste devant la face, dans la pièce : bornée par les faces des murs voisins.
    let probe = add(f.at(o.offset + o.width / 2.0, fo.face), fo.out, 1.0);
    let span = level
        .rooms
        .iter()
        .find(|r| contains(&r.polygon, probe))
        .and_then(|r| chord(&r.polygon, probe, t));
    let base_s = dot(probe, t);
    let (s0, s1) = match span {
        Some((a, b)) => (base_s + a, base_s + b),
        None => (
            dot(f.at(0.0, fo.face), t),
            dot(f.at(fo.wall.length(), fo.face), t),
        ),
    };
    let on_face = |s: f64| f.at(s - dot(f.origin, t), fo.face);
    let stops = vec![
        Stop {
            s: s0,
            at: on_face(s0),
            object: None,
        },
        Stop {
            s: dot(fo.a, t),
            at: fo.a,
            object: Some(o.id),
        },
        Stop {
            s: dot(fo.b, t),
            at: fo.b,
            object: Some(o.id),
        },
        Stop {
            s: s1,
            at: on_face(s1),
            object: None,
        },
    ];
    let n = fo.out;
    let h = dot(fo.a, n) + sz.offset / 2.0;
    // Repère de la chaîne : `p = s t + h n` suppose `t ⟂ n` (vrai : face du mur).
    chain_dimensions(
        Chain {
            kind: DimensionKind::Opening,
            t,
            n,
            h,
            stops,
            objects: vec![fo.wall.id],
        },
        sz,
        style,
        lang,
        out,
    );
}

// --- Élévations ------------------------------------------------------------------------------

/// Cotes automatiques d'une élévation (REQ-11), dans le repère du dessin `[u, z]` : hauteurs
/// des niveaux à droite du bâtiment, allège et hauteur de chaque baie vue, à droite d'elle.
pub fn elevation(
    p: &Project,
    e: &Elevation,
    d: &Drawing,
    style: &DimensionStyle,
    lang: &str,
) -> Dimensions {
    elevation_with(p, e, d, style, lang, Vec::new())
}

/// Point d'une chaîne de cotes d'élévation fournie par l'appelant.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChainStop {
    /// Abscisse (`u`, chaîne horizontale) ou altitude (`z`, chaîne verticale), en mm.
    pub s: f64,
    /// Point coté `[u, z]` sur l'objet (pied de la ligne d'attache).
    pub at: Point,
    pub object: Option<ProjectId>,
}

/// Chaîne de cotes d'élévation fournie par l'appelant (S10.4).
#[derive(Debug, Clone, PartialEq)]
pub struct ElevationChain {
    pub kind: DimensionKind,
    /// Chaîne verticale (hauteurs) ; sinon horizontale (largeurs).
    pub vertical: bool,
    /// Position de la ligne de cote : `z` (horizontale) ou `u` (verticale), en mm…
    pub line: f64,
    /// … plus ce nombre d'écarts entre chaînes (négatif : vers le bas ou la gauche).
    pub shift: f64,
    pub stops: Vec<ChainStop>,
    pub objects: Vec<ProjectId>,
}

/// Cotes automatiques d'une élévation, avec des chaînes en plus (S10.4).
pub fn elevation_with(
    p: &Project,
    e: &Elevation,
    d: &Drawing,
    style: &DimensionStyle,
    lang: &str,
    extra: Vec<ElevationChain>,
) -> Dimensions {
    let sz = sizes(style, e.scale);
    let mut dims = Vec::new();
    for c in extra {
        let line = c.line + c.shift * sz.offset;
        let (t, n, h) = if c.vertical {
            ([0.0, 1.0], [-1.0, 0.0], -line)
        } else {
            ([1.0, 0.0], [0.0, 1.0], line)
        };
        let stops = c
            .stops
            .iter()
            .map(|s| Stop {
                s: s.s,
                at: s.at,
                object: s.object,
            })
            .collect();
        chain_dimensions(
            Chain {
                kind: c.kind,
                t,
                n,
                h,
                stops,
                objects: c.objects,
            },
            sz,
            style,
            lang,
            &mut dims,
        );
    }
    let objects: Vec<_> = d
        .lines
        .iter()
        .filter(|l| !matches!(l.kind, LineKind::Level | LineKind::Hidden) && l.object_id.is_some())
        .collect();
    if objects.is_empty() {
        let mut d = Dimensions {
            dimensions: dims,
            ..Dimensions::default()
        };
        place_labels(&mut d, Vec::new());
        return d;
    }
    let pts = objects.iter().flat_map(|l| [l.a, l.b]);
    let [_, z0, u1, z1] = bbox_of(pts);
    let up = [0.0, 1.0];
    let right = [1.0, 0.0];
    // Hauteurs des niveaux qui ont des murs, jusqu'au haut du bâtiment.
    let mut stops: Vec<Stop> = p
        .levels
        .iter()
        .filter(|l| !l.walls.is_empty() && l.elevation >= z0 - 1.0 && l.elevation <= z1 + 1.0)
        .map(|l| Stop {
            s: l.elevation,
            at: [u1, l.elevation],
            object: Some(l.id),
        })
        .collect();
    stops.push(Stop {
        s: z0,
        at: [u1, z0],
        object: None,
    });
    stops.push(Stop {
        s: z1,
        at: [u1, z1],
        object: None,
    });
    // Ligne verticale : `p = s up + h right`, `h` le long de `+u`… mais le texte se lit vers le
    // haut, au-dessus de la ligne = à gauche : la normale de la chaîne est `-u`.
    chain_dimensions(
        Chain {
            kind: DimensionKind::LevelHeights,
            t: up,
            n: [-right[0], -right[1]],
            h: -(u1 + sz.offset),
            stops,
            objects: Vec::new(),
        },
        sz,
        style,
        lang,
        &mut dims,
    );
    // Baies vues.
    for level in &p.levels {
        for w in &level.walls {
            for o in &w.openings {
                let lines: Vec<_> = objects
                    .iter()
                    .filter(|l| l.object_id == Some(o.id))
                    .collect();
                if lines.is_empty() {
                    continue;
                }
                let [_, _, ou1, _] = bbox_of(lines.iter().flat_map(|l| [l.a, l.b]));
                let zf = level.elevation;
                let mut stops = vec![
                    Stop {
                        s: zf,
                        at: [ou1, zf],
                        object: Some(level.id),
                    },
                    Stop {
                        s: zf + o.head_height(),
                        at: [ou1, zf + o.head_height()],
                        object: Some(o.id),
                    },
                ];
                if o.sill > 0.0 {
                    stops.push(Stop {
                        s: zf + o.sill,
                        at: [ou1, zf + o.sill],
                        object: Some(o.id),
                    });
                }
                chain_dimensions(
                    Chain {
                        kind: DimensionKind::OpeningHeights,
                        t: up,
                        n: [-1.0, 0.0],
                        h: -(ou1 + sz.offset / 2.0),
                        stops,
                        objects: vec![o.id],
                    },
                    sz,
                    style,
                    lang,
                    &mut dims,
                );
            }
        }
    }
    let mut d = Dimensions {
        dimensions: dims,
        notes: Vec::new(),
        marks: Vec::new(),
    };
    place_labels(&mut d, Vec::new());
    d
}

fn bbox_of(points: impl Iterator<Item = Point>) -> [f64; 4] {
    points.fold(
        [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ],
        |b, p| {
            [
                b[0].min(p[0]),
                b[1].min(p[1]),
                b[2].max(p[0]),
                b[3].max(p[1]),
            ]
        },
    )
}

// --- Placement des textes (REQ-07) -----------------------------------------------------------

/// Écarte les textes qui se recouvrent : glissement le long de la cote, passage de l'autre côté
/// de la ligne, sortie au-delà d'une extrémité, puis éloignement avec une ligne de rappel.
/// `placed` : textes déjà posés, qui ne bougent pas ; renvoie tous les textes posés.
pub(crate) fn place_labels(d: &mut Dimensions, mut placed: Vec<Label>) -> Vec<Label> {
    for dim in &mut d.dimensions {
        let l = &dim.label;
        let dir = l.dir();
        let up = [-dir[1], dir[0]];
        let length = len(dim.line[0], dim.line[1]);
        let mid = [
            (dim.line[0][0] + dim.line[1][0]) / 2.0,
            (dim.line[0][1] + dim.line[1][1]) / 2.0,
        ];
        let off = l.height * (0.5 + TEXT_GAP);
        // Bouts de la ligne dans le sens de lecture.
        let (lo, hi) = if dot(dim.line[0], dir) <= dot(dim.line[1], dir) {
            (dim.line[0], dim.line[1])
        } else {
            (dim.line[1], dim.line[0])
        };
        let beyond_hi = add(add(hi, dir, l.width / 2.0 + l.height), up, off);
        let beyond_lo = add(add(lo, dir, -(l.width / 2.0 + l.height)), up, off);
        let mut candidates: Vec<(Point, Option<[Point; 2]>)> = Vec::new();
        let fits = l.width + l.height <= length;
        if fits {
            candidates.push((l.at, None));
            for k in [0.6, -0.6, 1.2, -1.2] {
                let s = k * l.width;
                if s.abs() + l.width / 2.0 <= length / 2.0 {
                    candidates.push((add(l.at, dir, s), None));
                }
            }
            candidates.push((add(mid, up, -off), None));
        }
        candidates.push((beyond_hi, None));
        candidates.push((beyond_lo, None));
        let mut chosen = None;
        for (at, leader) in candidates {
            let cand = Label {
                at,
                leader,
                ..l.clone()
            };
            if !placed.iter().any(|p| p.overlaps(&cand)) {
                chosen = Some(cand);
                break;
            }
        }
        let chosen = chosen.unwrap_or_else(|| escape(l, &placed, mid, up));
        placed.push(chosen.clone());
        dim.label = chosen;
    }
    for note in &mut d.notes {
        let l = &note.label;
        let up = {
            let dir = l.dir();
            [-dir[1], dir[0]]
        };
        let chosen = if placed.iter().any(|p| p.overlaps(l)) {
            escape(l, &placed, l.at, up)
        } else {
            l.clone()
        };
        placed.push(chosen.clone());
        note.label = chosen;
    }
    for mark in &mut d.marks {
        let l = &mark.label;
        let chosen = if placed.iter().any(|p| p.overlaps(l)) {
            escape(l, &placed, mark.at, [0.0, 1.0])
        } else {
            l.clone()
        };
        placed.push(chosen.clone());
        mark.label = chosen;
    }
    placed
}

/// Éloigne un texte de sa place, alternativement de part et d'autre, jusqu'à une place libre ;
/// ligne de rappel jusqu'à `anchor`.
fn escape(l: &Label, placed: &[Label], anchor: Point, up: Point) -> Label {
    let step = l.height * STEP;
    for k in 1..=MAX_STEPS {
        for sign in [1.0, -1.0] {
            let at = add(l.at, up, sign * step * k as f64);
            let cand = Label {
                at,
                leader: Some([anchor, at]),
                ..l.clone()
            };
            if !placed.iter().any(|p| p.overlaps(&cand)) {
                return cand;
            }
        }
    }
    l.clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    use plancraft_model::{DimensionArrow, DimensionUnit};

    fn style(unit: DimensionUnit, precision: f64) -> DimensionStyle {
        DimensionStyle {
            arrow: DimensionArrow::Tick,
            text_mm: 2.5,
            unit,
            precision,
            offset_mm: 8.0,
        }
    }

    #[test]
    fn arrondi_au_demi_superieur() {
        let s = style(DimensionUnit::Cm, 1.0);
        assert_eq!(format_value(3425.0, &s, "fr-FR"), "343");
        assert_eq!(format_value(3424.9, &s, "fr-FR"), "342");
        assert_eq!(
            format_value(3425.0, &style(DimensionUnit::Cm, 0.5), "fr"),
            "342,5"
        );
        assert_eq!(
            format_value(3425.0, &style(DimensionUnit::M, 0.01), "fr"),
            "3,43"
        );
        assert_eq!(
            format_value(3425.0, &style(DimensionUnit::M, 0.01), "en"),
            "3.43"
        );
        assert_eq!(
            format_value(3425.0, &style(DimensionUnit::Mm, 5.0), "fr"),
            "3425"
        );
    }

    #[test]
    fn chevauchement_des_boites() {
        let a = label("343".into(), [0.0, 0.0], [1.0, 0.0], 100.0);
        let mut b = a.clone();
        b.at = [50.0, 0.0];
        assert!(a.overlaps(&b));
        b.at = [0.0, 300.0];
        assert!(!a.overlaps(&b));
        // Texte vertical à côté.
        let c = label("343".into(), [400.0, 0.0], [0.0, 1.0], 100.0);
        assert!(!a.overlaps(&c));
    }

    #[test]
    fn lecture_du_bas_ou_de_la_droite() {
        assert_eq!(readable([-1.0, 0.0]), [1.0, 0.0]);
        assert_eq!(readable([0.0, -1.0]), [0.0, 1.0]);
        assert_eq!(readable([0.0, 1.0]), [0.0, 1.0]);
    }
}
