//! Import IFC (S12.3) : lecture d'un fichier IFC4 ou IFC 4.3 (STEP) et reconstruction neutre
//! des objets, sans identifiants PlanCraft (la commande `import.ifc` les attribue).
//!
//! - Niveaux : un par `IfcBuildingStorey`, altitude tirée de son placement (REQ-02).
//! - Murs : contour en plan de la géométrie, axe, épaisseur et hauteur ; un mur dont le contour
//!   n'est pas une bande droite (mur courbe, en L) part en maillage (REQ-03, REQ-07).
//! - Dalles : contour, épaisseur et dessus (REQ-04) ; les dalles de toiture ou inclinées partent
//!   en maillage.
//! - Portes et fenêtres : placées dans le mur hôte par `IfcRelFillsElement` et
//!   `IfcRelVoidsElement` (REQ-05).
//! - Espaces : contour et nom (REQ-06).
//! - Tout autre objet doté d'une géométrie lisible part en maillage (REQ-07).
//! - Coordonnées converties en millimètres (REQ-08), rapportées au repère du bâtiment.

use std::collections::{BTreeMap, HashMap};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::parse::{self, Entity, File, P};

type P2 = [f64; 2];
type P3 = [f64; 3];

/// Schémas lus (REQ-01).
pub const SCHEMAS: [&str; 6] = [
    "IFC4",
    "IFC4X1",
    "IFC4X2",
    "IFC4X3",
    "IFC4X3_TC1",
    "IFC4X3_ADD2",
];

/// Épaisseur maximale d'une dalle reconstruite, en mm (au-delà : maillage).
const MAX_SLAB_THICKNESS: f64 = 600.0;
/// Écart relatif admis entre l'aire du contour d'un mur et la bande droite déduite.
const WALL_AREA_TOLERANCE: f64 = 0.1;
/// Épaisseur maximale d'un mur reconstruit, en mm.
const MAX_WALL_THICKNESS: f64 = 1500.0;

/// Comptes d'une classe IFC (REQ-09).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ClassCount {
    /// Objets lus.
    pub read: usize,
    /// Reconstruits en objets éditables.
    pub rebuilt: usize,
    /// Importés en objets maillés non éditables.
    pub meshed: usize,
    /// Ignorés : sans géométrie lisible.
    pub skipped: usize,
}

/// Porte ou fenêtre posée dans un mur, mesurée le long de son axe.
#[derive(Debug, Clone, PartialEq)]
pub struct OpeningIn {
    pub global_id: String,
    pub window: bool,
    /// `OperationType` (porte) ou `PartitioningType` (fenêtre).
    pub operation: Option<String>,
    /// Distance du début du mur au bord de la baie, en mm.
    pub offset: f64,
    pub width: f64,
    pub height: f64,
    /// Allège : bas de la baie au-dessus du niveau, en mm.
    pub sill: f64,
}

/// Mur droit reconstruit (axe au milieu de l'épaisseur).
#[derive(Debug, Clone, PartialEq)]
pub struct WallIn {
    pub global_id: String,
    pub name: Option<String>,
    pub partition: bool,
    pub start: P2,
    pub end: P2,
    pub thickness: f64,
    pub height: f64,
    pub openings: Vec<OpeningIn>,
}

/// Dalle : contour (extérieur puis trous), épaisseur, dessus au-dessus du niveau.
#[derive(Debug, Clone, PartialEq)]
pub struct SlabIn {
    pub global_id: String,
    pub rings: Vec<Vec<P2>>,
    pub thickness: f64,
    pub top: f64,
    /// Trémies : contours des ouvertures qui percent la dalle.
    pub holes: Vec<Vec<P2>>,
}

/// Espace : contour et noms.
#[derive(Debug, Clone, PartialEq)]
pub struct SpaceIn {
    pub global_id: String,
    pub name: Option<String>,
    pub long_name: Option<String>,
    pub object_type: Option<String>,
    pub rings: Vec<Vec<P2>>,
}

/// Objet maillé : triangles en mm dans le repère du bâtiment (z absolu).
#[derive(Debug, Clone, PartialEq)]
pub struct MeshIn {
    pub global_id: String,
    pub class: String,
    pub name: Option<String>,
    pub triangles: Vec<[P3; 3]>,
}

/// Étage et ses objets.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Storey {
    pub global_id: String,
    pub name: Option<String>,
    /// Altitude en mm dans le repère du bâtiment.
    pub elevation: f64,
    pub walls: Vec<WallIn>,
    pub slabs: Vec<SlabIn>,
    pub spaces: Vec<SpaceIn>,
    pub meshes: Vec<MeshIn>,
}

/// Résultat de la lecture.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Import {
    pub schema: String,
    /// Millimètres par unité de longueur du fichier (REQ-08).
    pub mm_per_unit: f64,
    pub project_name: Option<String>,
    /// Étages par altitude croissante.
    pub storeys: Vec<Storey>,
    /// Comptes par classe IFC (REQ-09).
    pub report: BTreeMap<String, ClassCount>,
}

/// Erreur de lecture.
#[derive(Debug, Clone, PartialEq)]
pub enum ReadError {
    /// Fichier illisible : ligne fautive et cause (REQ-10).
    Invalid { line: usize, detail: String },
    /// Schéma autre que IFC4 et IFC 4.3.
    UnsupportedSchema(String),
}

impl From<parse::ParseError> for ReadError {
    fn from(e: parse::ParseError) -> Self {
        ReadError::Invalid {
            line: e.line,
            detail: e.detail,
        }
    }
}

// --- Algèbre --------------------------------------------------------------------------------

fn add(a: P3, b: P3) -> P3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn mul(a: P3, k: f64) -> P3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: P3, b: P3) -> P3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn norm(a: P3) -> P3 {
    let l = dot(a, a).sqrt();
    if l < 1e-12 {
        a
    } else {
        mul(a, 1.0 / l)
    }
}

/// Transformation affine : colonnes x, y, z puis translation.
#[derive(Debug, Clone, Copy, PartialEq)]
struct M {
    c: [P3; 3],
    t: P3,
}

impl M {
    const ID: M = M {
        c: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        t: [0.0; 3],
    };

    fn vec(&self, v: P3) -> P3 {
        add(
            add(mul(self.c[0], v[0]), mul(self.c[1], v[1])),
            mul(self.c[2], v[2]),
        )
    }

    fn apply(&self, p: P3) -> P3 {
        add(self.vec(p), self.t)
    }

    /// `self ∘ o`.
    fn then(&self, o: &M) -> M {
        M {
            c: [self.vec(o.c[0]), self.vec(o.c[1]), self.vec(o.c[2])],
            t: self.apply(o.t),
        }
    }

    /// Inverse d'une transformation à axes orthonormés.
    fn inverse_rigid(&self) -> M {
        let r = [
            [self.c[0][0], self.c[1][0], self.c[2][0]],
            [self.c[0][1], self.c[1][1], self.c[2][1]],
            [self.c[0][2], self.c[1][2], self.c[2][2]],
        ];
        let inv = M { c: r, t: [0.0; 3] };
        M {
            c: r,
            t: mul(inv.vec(self.t), -1.0),
        }
    }

    /// Repère d'origine `o`, d'axe vertical `z` et de direction de référence `x`.
    fn frame(o: P3, z: P3, x: P3) -> M {
        let z = norm(z);
        let mut x = norm(sub(x, mul(z, dot(x, z))));
        if dot(x, x) < 0.5 {
            x = if z[0].abs() < 0.9 {
                norm(cross([0.0, 1.0, 0.0], z))
            } else {
                norm(cross(z, [0.0, 0.0, 1.0]))
            };
        }
        let y = cross(z, x);
        M { c: [x, y, z], t: o }
    }
}

// --- Polygones -------------------------------------------------------------------------------

fn area2(r: &[P2]) -> f64 {
    let n = r.len();
    (0..n)
        .map(|i| {
            let (a, b) = (r[i], r[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        / 2.0
}

/// Aire d'un contour et de ses trous.
fn rings_area(rings: &[Vec<P2>]) -> f64 {
    let mut it = rings.iter();
    let outer = it.next().map_or(0.0, |r| area2(r).abs());
    outer - it.map(|r| area2(r).abs()).sum::<f64>()
}

/// Enveloppe convexe, sens trigonométrique.
fn hull(pts: &[P2]) -> Vec<P2> {
    let mut p: Vec<P2> = pts.to_vec();
    p.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    p.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9);
    if p.len() < 3 {
        return p;
    }
    let turn = |o: P2, a: P2, b: P2| (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
    let mut lower: Vec<P2> = Vec::new();
    for q in &p {
        while lower.len() >= 2 && turn(lower[lower.len() - 2], lower[lower.len() - 1], *q) <= 0.0 {
            lower.pop();
        }
        lower.push(*q);
    }
    let mut upper: Vec<P2> = Vec::new();
    for q in p.iter().rev() {
        while upper.len() >= 2 && turn(upper[upper.len() - 2], upper[upper.len() - 1], *q) <= 0.0 {
            upper.pop();
        }
        upper.push(*q);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

/// Contour fermé sans point répété en fin, sens donné (`ccw` vrai : trigonométrique).
fn clean(mut r: Vec<P2>, ccw: bool) -> Vec<P2> {
    r.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9);
    while r.len() > 1 && {
        let (a, b) = (r[0], r[r.len() - 1]);
        (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9
    } {
        r.pop();
    }
    if (area2(&r) > 0.0) != ccw {
        r.reverse();
    }
    r
}

/// Triangulation d'un contour avec trous (oreilles, trous reliés au contour). Rend des indices
/// dans la liste des points rendue.
pub(crate) fn triangulate(rings: &[Vec<P2>]) -> (Vec<P2>, Vec<[usize; 3]>) {
    let Some(outer) = rings.first() else {
        return (Vec::new(), Vec::new());
    };
    let mut poly: Vec<P2> = clean(outer.clone(), true);
    let mut holes: Vec<Vec<P2>> = rings[1..]
        .iter()
        .map(|h| clean(h.clone(), false))
        .filter(|h| h.len() >= 3)
        .collect();
    // Trou le plus à droite d'abord.
    holes.sort_by(|a, b| {
        let mx = |h: &Vec<P2>| h.iter().map(|p| p[0]).fold(f64::MIN, f64::max);
        mx(b).total_cmp(&mx(a))
    });
    for h in holes {
        let (mi, m) = h
            .iter()
            .enumerate()
            .max_by(|a, b| a.1[0].total_cmp(&b.1[0]))
            .map(|(i, p)| (i, *p))
            .expect("trou non vide");
        // Rayon vers +x : arête du contour la plus proche, extrémité la plus à droite.
        let n = poly.len();
        let mut best: Option<(f64, usize)> = None;
        for i in 0..n {
            let (a, b) = (poly[i], poly[(i + 1) % n]);
            if (a[1] - m[1]) * (b[1] - m[1]) > 0.0 || (a[1] - b[1]).abs() < 1e-12 {
                continue;
            }
            let x = a[0] + (m[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1]);
            if x >= m[0] && best.is_none_or(|(bx, _)| x < bx) {
                let j = if a[0] > b[0] { i } else { (i + 1) % n };
                best = Some((x, j));
            }
        }
        let j = best.map_or_else(
            || {
                (0..n)
                    .min_by(|&a, &b| {
                        let d = |p: P2| (p[0] - m[0]).powi(2) + (p[1] - m[1]).powi(2);
                        d(poly[a]).total_cmp(&d(poly[b]))
                    })
                    .unwrap_or(0)
            },
            |(_, j)| j,
        );
        let mut merged: Vec<P2> = poly[..=j].to_vec();
        for k in 0..=h.len() {
            merged.push(h[(mi + k) % h.len()]);
        }
        merged.push(poly[j]);
        merged.extend_from_slice(&poly[j + 1..]);
        poly = merged;
    }
    let pts = poly.clone();
    let mut idx: Vec<usize> = (0..pts.len()).collect();
    let mut tris = Vec::new();
    let cross2 =
        |a: P2, b: P2, c: P2| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    let inside = |p: P2, a: P2, b: P2, c: P2| {
        cross2(a, b, p) >= -1e-12 && cross2(b, c, p) >= -1e-12 && cross2(c, a, p) >= -1e-12
    };
    let mut guard = 0;
    while idx.len() > 3 && guard < 10 * pts.len() * pts.len() + 10 {
        guard += 1;
        let n = idx.len();
        let mut found = false;
        for k in 0..n {
            let (ia, ib, ic) = (idx[(k + n - 1) % n], idx[k], idx[(k + 1) % n]);
            let (a, b, c) = (pts[ia], pts[ib], pts[ic]);
            if cross2(a, b, c) <= 1e-12 {
                continue;
            }
            let blocked = idx.iter().any(|&o| {
                o != ia
                    && o != ib
                    && o != ic
                    && pts[o] != a
                    && pts[o] != b
                    && pts[o] != c
                    && inside(pts[o], a, b, c)
            });
            if !blocked {
                tris.push([ia, ib, ic]);
                idx.remove(k);
                found = true;
                break;
            }
        }
        if !found {
            // Contour dégénéré : éventail sur le reste.
            for k in 1..idx.len() - 1 {
                tris.push([idx[0], idx[k], idx[k + 1]]);
            }
            idx.clear();
        }
    }
    if idx.len() == 3 {
        tris.push([idx[0], idx[1], idx[2]]);
    }
    (pts, tris)
}

// --- Géométrie des représentations ------------------------------------------------------------

/// Solide lu : extrusion d'un profil plan, ou triangles.
#[derive(Debug, Clone)]
enum Solid {
    /// Profil (contour puis trous) dans le plan `m` (z = 0), extrudé du vecteur `dir` (monde).
    Ext {
        rings: Vec<Vec<P2>>,
        m: M,
        dir: P3,
    },
    Tri(Vec<[P3; 3]>),
}

impl Solid {
    fn transform(&self, t: &M) -> Solid {
        match self {
            Solid::Ext { rings, m, dir } => Solid::Ext {
                rings: rings.clone(),
                m: t.then(m),
                dir: t.vec(*dir),
            },
            Solid::Tri(tris) => Solid::Tri(tris.iter().map(|tr| tr.map(|p| t.apply(p))).collect()),
        }
    }

    fn scale(&self, k: f64) -> Solid {
        let s = M {
            c: [[k, 0.0, 0.0], [0.0, k, 0.0], [0.0, 0.0, k]],
            t: [0.0; 3],
        };
        self.transform(&s)
    }

    fn points(&self) -> Vec<P3> {
        match self {
            Solid::Ext { rings, m, dir } => {
                let mut out = Vec::new();
                for r in rings.iter().take(1) {
                    for q in r {
                        let p = m.apply([q[0], q[1], 0.0]);
                        out.push(p);
                        out.push(add(p, *dir));
                    }
                }
                out
            }
            Solid::Tri(t) => t.iter().flatten().copied().collect(),
        }
    }

    /// Contour en plan exact d'une extrusion verticale d'un profil horizontal.
    fn plan(&self) -> Option<Vec<Vec<P2>>> {
        let Solid::Ext { rings, m, dir } = self else {
            return None;
        };
        let len = dot(*dir, *dir).sqrt();
        let flat = m.c[2][0].abs() < 1e-6 && m.c[2][1].abs() < 1e-6;
        if len < 1e-9 || dir[0].hypot(dir[1]) > 1e-6 * len || !flat {
            return None;
        }
        Some(
            rings
                .iter()
                .map(|r| {
                    r.iter()
                        .map(|q| {
                            let p = m.apply([q[0], q[1], 0.0]);
                            [p[0], p[1]]
                        })
                        .collect()
                })
                .collect(),
        )
    }

    fn triangles(&self) -> Vec<[P3; 3]> {
        match self {
            Solid::Tri(t) => t.clone(),
            Solid::Ext { rings, m, dir } => {
                let (pts, tris) = triangulate(rings);
                let bottom: Vec<P3> = pts.iter().map(|q| m.apply([q[0], q[1], 0.0])).collect();
                let mut out = Vec::new();
                for t in &tris {
                    out.push([bottom[t[0]], bottom[t[2]], bottom[t[1]]]);
                    out.push([
                        add(bottom[t[0]], *dir),
                        add(bottom[t[1]], *dir),
                        add(bottom[t[2]], *dir),
                    ]);
                }
                for r in rings {
                    let n = r.len();
                    for i in 0..n {
                        let a = m.apply([r[i][0], r[i][1], 0.0]);
                        let b = m.apply([r[(i + 1) % n][0], r[(i + 1) % n][1], 0.0]);
                        out.push([a, b, add(b, *dir)]);
                        out.push([a, add(b, *dir), add(a, *dir)]);
                    }
                }
                out
            }
        }
    }
}

/// Emprise d'un objet : contours en plan, altitude basse et haute.
#[derive(Debug, Clone)]
struct Footprint {
    /// Polygones (contour puis trous), un par solide ; enveloppe convexe pour un solide qui
    /// n'est pas une extrusion verticale.
    polys: Vec<Vec<Vec<P2>>>,
    zmin: f64,
    zmax: f64,
}

fn footprint(solids: &[Solid]) -> Option<Footprint> {
    let mut polys = Vec::new();
    let (mut zmin, mut zmax) = (f64::INFINITY, f64::NEG_INFINITY);
    for s in solids {
        let pts = s.points();
        for p in &pts {
            zmin = zmin.min(p[2]);
            zmax = zmax.max(p[2]);
        }
        match s.plan() {
            Some(rings) => polys.push(rings),
            None => {
                let flat: Vec<P2> = pts.iter().map(|p| [p[0], p[1]]).collect();
                let h = hull(&flat);
                if h.len() >= 3 {
                    polys.push(vec![h]);
                }
            }
        }
    }
    (!polys.is_empty() && zmin.is_finite()).then_some(Footprint { polys, zmin, zmax })
}

/// Bande droite d'un mur : origine de l'axe, direction, longueur, épaisseur.
fn wall_band(fp: &Footprint) -> Option<(P2, P2, f64, f64)> {
    let outers: Vec<&Vec<P2>> = fp.polys.iter().filter_map(|p| p.first()).collect();
    // Direction : l'arête la plus longue.
    let mut best = (0.0, [1.0, 0.0]);
    for r in &outers {
        let n = r.len();
        for i in 0..n {
            let (a, b) = (r[i], r[(i + 1) % n]);
            let d = [b[0] - a[0], b[1] - a[1]];
            let l = d[0].hypot(d[1]);
            if l > best.0 + 1e-9 {
                best = (l, [d[0] / l, d[1] / l]);
            }
        }
    }
    let u = best.1;
    let v = [-u[1], u[0]];
    let pts = outers.iter().flat_map(|r| r.iter());
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for q in pts {
        let s = q[0] * v[0] + q[1] * v[1];
        lo = lo.min(s);
        hi = hi.max(s);
    }
    let t = hi - lo;
    if !(t > 1.0 && t <= MAX_WALL_THICKNESS) {
        return None;
    }
    let c = (lo + hi) / 2.0;
    // Portion de la ligne médiane à l'intérieur des contours.
    let o = [v[0] * c, v[1] * c];
    let (mut a0, mut a1) = (f64::INFINITY, f64::NEG_INFINITY);
    for r in &outers {
        let n = r.len();
        for i in 0..n {
            let (p, q) = (r[i], r[(i + 1) % n]);
            // Un mur coupé le long de son axe (faîtage) y a ses sommets, aux arrondis près.
            let side = |x: P2| {
                let s = x[0] * v[0] + x[1] * v[1] - c;
                if s.abs() < 0.01 {
                    0.0
                } else {
                    s
                }
            };
            let (sp, sq) = (side(p), side(q));
            if (sp > 0.0 && sq > 0.0) || (sp < 0.0 && sq < 0.0) {
                continue;
            }
            let k = if (sp - sq).abs() < 1e-12 {
                vec![0.0, 1.0]
            } else {
                vec![sp / (sp - sq)]
            };
            for k in k {
                let x = [p[0] + (q[0] - p[0]) * k, p[1] + (q[1] - p[1]) * k];
                let s = (x[0] - o[0]) * u[0] + (x[1] - o[1]) * u[1];
                a0 = a0.min(s);
                a1 = a1.max(s);
            }
        }
    }
    let length = a1 - a0;
    // Aussi vrai pour NaN (contour dégénéré).
    if length.is_nan() || length <= 1.0 {
        return None;
    }
    // Bande droite seulement : l'aire doit être celle de l'axe × l'épaisseur.
    let area: f64 = fp.polys.iter().map(|p| rings_area(p)).sum();
    if (area - length * t).abs() > WALL_AREA_TOLERANCE * length * t {
        return None;
    }
    let start = [o[0] + u[0] * a0, o[1] + u[1] * a0];
    Some((start, u, length, t))
}

struct G<'a> {
    f: &'a File,
    /// Radians par unité d'angle plan du fichier.
    angle: f64,
    places: HashMap<u32, M>,
}

impl<'a> G<'a> {
    fn ent(&self, id: Option<u32>) -> Option<&'a Entity> {
        self.f.get(id?)
    }

    fn point(&self, id: Option<u32>) -> Option<P3> {
        let e = self.ent(id)?;
        let c = e.arg(0).reals();
        match c.len() {
            2 => Some([c[0], c[1], 0.0]),
            3 => Some([c[0], c[1], c[2]]),
            _ => None,
        }
    }

    fn direction(&self, id: Option<u32>, default: P3) -> P3 {
        match self.ent(id).map(|e| e.arg(0).reals()) {
            Some(c) if c.len() == 3 => [c[0], c[1], c[2]],
            Some(c) if c.len() == 2 => [c[0], c[1], 0.0],
            _ => default,
        }
    }

    /// `IfcAxis2Placement3D` ou `IfcAxis2Placement2D`.
    fn axis(&self, id: Option<u32>) -> M {
        let Some(e) = self.ent(id) else {
            return M::ID;
        };
        let o = self.point(e.arg(0).as_ref()).unwrap_or([0.0; 3]);
        match e.name.as_str() {
            "IFCAXIS2PLACEMENT3D" => M::frame(
                o,
                self.direction(e.arg(1).as_ref(), [0.0, 0.0, 1.0]),
                self.direction(e.arg(2).as_ref(), [1.0, 0.0, 0.0]),
            ),
            "IFCAXIS2PLACEMENT2D" => M::frame(
                o,
                [0.0, 0.0, 1.0],
                self.direction(e.arg(1).as_ref(), [1.0, 0.0, 0.0]),
            ),
            _ => M::ID,
        }
    }

    /// Placement absolu d'un `IfcLocalPlacement` (chaîne des placements relatifs).
    fn placement(&mut self, id: Option<u32>) -> M {
        let Some(id) = id else {
            return M::ID;
        };
        if let Some(m) = self.places.get(&id) {
            return *m;
        }
        // Garde contre les boucles : placement provisoire.
        self.places.insert(id, M::ID);
        let m = match self.f.get(id) {
            Some(e) if e.name == "IFCLOCALPLACEMENT" => {
                let parent = self.placement(e.arg(0).as_ref());
                parent.then(&self.axis(e.arg(1).as_ref()))
            }
            _ => M::ID,
        };
        self.places.insert(id, m);
        m
    }

    /// `IfcCartesianTransformationOperator3D` (et sa variante non uniforme).
    fn operator(&self, id: Option<u32>) -> M {
        let Some(e) = self.ent(id) else {
            return M::ID;
        };
        let three = e.name.contains("3D");
        let x = self.direction(e.arg(0).as_ref(), [1.0, 0.0, 0.0]);
        let o = self.point(e.arg(2).as_ref()).unwrap_or([0.0; 3]);
        let s = e.arg(3).as_f64().unwrap_or(1.0);
        let z = if three {
            self.direction(e.arg(4).as_ref(), [0.0, 0.0, 1.0])
        } else {
            [0.0, 0.0, 1.0]
        };
        let mut m = M::frame(o, z, x);
        let (s2, s3) = if e.name.contains("NONUNIFORM") {
            (
                e.arg(if three { 5 } else { 4 }).as_f64().unwrap_or(s),
                e.arg(6).as_f64().unwrap_or(s),
            )
        } else {
            (s, s)
        };
        m.c = [mul(m.c[0], s), mul(m.c[1], s2), mul(m.c[2], s3)];
        m
    }

    fn arc(&self, center: P2, r: f64, a0: f64, sweep: f64, out: &mut Vec<P2>) {
        let n = ((sweep.abs() / (std::f64::consts::PI / 16.0)).ceil() as usize).max(2);
        for k in 0..=n {
            let a = a0 + sweep * k as f64 / n as f64;
            out.push([center[0] + r * a.cos(), center[1] + r * a.sin()]);
        }
    }

    /// Arc par trois points.
    fn arc3(&self, p: P2, q: P2, s: P2, out: &mut Vec<P2>) {
        let d = 2.0 * (p[0] * (q[1] - s[1]) + q[0] * (s[1] - p[1]) + s[0] * (p[1] - q[1]));
        if d.abs() < 1e-12 {
            out.extend([p, q, s]);
            return;
        }
        let sq = |a: P2| a[0] * a[0] + a[1] * a[1];
        let cx = (sq(p) * (q[1] - s[1]) + sq(q) * (s[1] - p[1]) + sq(s) * (p[1] - q[1])) / d;
        let cy = (sq(p) * (s[0] - q[0]) + sq(q) * (p[0] - s[0]) + sq(s) * (q[0] - p[0])) / d;
        let c = [cx, cy];
        let r = (p[0] - cx).hypot(p[1] - cy);
        let ang = |a: P2| (a[1] - cy).atan2(a[0] - cx);
        let tau = std::f64::consts::TAU;
        let (a0, a1, a2) = (ang(p), ang(q), ang(s));
        let ccw = |from: f64, to: f64| (to - from).rem_euclid(tau);
        // Sens qui passe par le point du milieu.
        let sweep = if ccw(a0, a1) <= ccw(a0, a2) {
            ccw(a0, a2)
        } else {
            -ccw(a2, a0)
        };
        self.arc(c, r, a0, sweep, out);
    }

    /// Courbe plane en polyligne.
    fn curve(&self, id: Option<u32>) -> Option<Vec<P2>> {
        let e = self.ent(id)?;
        let p2 = |p: P3| [p[0], p[1]];
        match e.name.as_str() {
            "IFCPOLYLINE" => Some(
                e.arg(0)
                    .refs()
                    .into_iter()
                    .filter_map(|r| self.point(Some(r)).map(p2))
                    .collect(),
            ),
            "IFCINDEXEDPOLYCURVE" => {
                let list = self.ent(e.arg(0).as_ref())?;
                let pts: Vec<P2> = list
                    .arg(0)
                    .as_list()
                    .iter()
                    .map(|c| {
                        let c = c.reals();
                        [
                            c.first().copied().unwrap_or(0.0),
                            c.get(1).copied().unwrap_or(0.0),
                        ]
                    })
                    .collect();
                let at = |i: f64| pts.get((i as usize).wrapping_sub(1)).copied();
                let segs = e.arg(1).as_list();
                if segs.is_empty() {
                    return Some(pts);
                }
                let mut out: Vec<P2> = Vec::new();
                for s in segs {
                    let P::Typed(kind, inner) = s else {
                        continue;
                    };
                    let ix: Vec<P2> = inner.reals().into_iter().filter_map(at).collect();
                    if kind == "IFCARCINDEX" && ix.len() == 3 {
                        self.arc3(ix[0], ix[1], ix[2], &mut out);
                    } else {
                        out.extend(ix);
                    }
                }
                Some(out)
            }
            "IFCCOMPOSITECURVE" => {
                let mut out: Vec<P2> = Vec::new();
                for s in e.arg(0).refs() {
                    let seg = self.f.get(s)?;
                    let mut c = self.curve(seg.arg(2).as_ref())?;
                    if seg.arg(1).as_enum() == Some("F") {
                        c.reverse();
                    }
                    out.extend(c);
                }
                Some(out)
            }
            "IFCTRIMMEDCURVE" => {
                let basis = self.ent(e.arg(0).as_ref())?;
                let sense = e.arg(3).as_enum() != Some("F");
                let trim = |v: &P| -> (Option<P2>, Option<f64>) {
                    let mut pt = None;
                    let mut par = None;
                    for t in v.as_list() {
                        match t {
                            P::Ref(r) => pt = self.point(Some(*r)).map(p2),
                            P::Typed(_, x) => par = x.as_f64(),
                            P::Real(x) => par = Some(*x),
                            _ => {}
                        }
                    }
                    (pt, par)
                };
                let (t1, t2) = (trim(e.arg(1)), trim(e.arg(2)));
                match basis.name.as_str() {
                    "IFCCIRCLE" => {
                        let m = self.axis(basis.arg(0).as_ref());
                        let r = basis.arg(1).as_f64()?;
                        let local = |q: P2| {
                            let d = sub([q[0], q[1], 0.0], m.t);
                            dot(d, m.c[1]).atan2(dot(d, m.c[0]))
                        };
                        let angle = |t: (Option<P2>, Option<f64>)| {
                            t.0.map(local).or(t.1.map(|x| x * self.angle))
                        };
                        let (a1, a2) = (angle(t1)?, angle(t2)?);
                        let tau = std::f64::consts::TAU;
                        let sweep = if sense {
                            (a2 - a1).rem_euclid(tau)
                        } else {
                            -(a1 - a2).rem_euclid(tau)
                        };
                        let mut loc = Vec::new();
                        self.arc([0.0, 0.0], r, a1, sweep, &mut loc);
                        Some(
                            loc.into_iter()
                                .map(|q| p2(m.apply([q[0], q[1], 0.0])))
                                .collect(),
                        )
                    }
                    _ => {
                        let mut c = vec![t1.0?, t2.0?];
                        if !sense {
                            c.reverse();
                        }
                        Some(c)
                    }
                }
            }
            "IFCCIRCLE" => {
                let m = self.axis(e.arg(0).as_ref());
                let r = e.arg(1).as_f64()?;
                let mut loc = Vec::new();
                self.arc([0.0, 0.0], r, 0.0, std::f64::consts::TAU, &mut loc);
                loc.pop();
                Some(
                    loc.into_iter()
                        .map(|q| p2(m.apply([q[0], q[1], 0.0])))
                        .collect(),
                )
            }
            _ => None,
        }
    }

    /// Profil plan : contour puis trous.
    fn profile(&self, id: Option<u32>) -> Option<Vec<Vec<P2>>> {
        let e = self.ent(id)?;
        let place = |at: &P| self.axis(at.as_ref());
        let map = |m: M, r: Vec<P2>| -> Vec<P2> {
            r.into_iter()
                .map(|q| {
                    let p = m.apply([q[0], q[1], 0.0]);
                    [p[0], p[1]]
                })
                .collect()
        };
        let rings = match e.name.as_str() {
            "IFCRECTANGLEPROFILEDEF" => {
                let (x, y) = (e.arg(3).as_f64()? / 2.0, e.arg(4).as_f64()? / 2.0);
                vec![map(
                    place(e.arg(2)),
                    vec![[-x, -y], [x, -y], [x, y], [-x, y]],
                )]
            }
            "IFCCIRCLEPROFILEDEF" | "IFCCIRCLEHOLLOWPROFILEDEF" => {
                let r = e.arg(3).as_f64()?;
                let mut c = Vec::new();
                self.arc([0.0, 0.0], r, 0.0, std::f64::consts::TAU, &mut c);
                c.pop();
                let mut rings = vec![map(place(e.arg(2)), c)];
                if let Some(t) = e.arg(4).as_f64().filter(|t| *t < r) {
                    let mut h = Vec::new();
                    self.arc([0.0, 0.0], r - t, 0.0, std::f64::consts::TAU, &mut h);
                    h.pop();
                    rings.push(map(place(e.arg(2)), h));
                }
                rings
            }
            "IFCARBITRARYCLOSEDPROFILEDEF" => vec![self.curve(e.arg(2).as_ref())?],
            "IFCARBITRARYPROFILEDEFWITHVOIDS" => {
                let mut rings = vec![self.curve(e.arg(2).as_ref())?];
                for h in e.arg(3).refs() {
                    if let Some(c) = self.curve(Some(h)) {
                        rings.push(c);
                    }
                }
                rings
            }
            "IFCDERIVEDPROFILEDEF" => {
                let m = self.operator(e.arg(3).as_ref());
                self.profile(e.arg(2).as_ref())?
                    .into_iter()
                    .map(|r| map(m, r))
                    .collect()
            }
            _ => return None,
        };
        let rings: Vec<Vec<P2>> = rings
            .into_iter()
            .enumerate()
            .map(|(i, r)| clean(r, i == 0))
            .filter(|r| r.len() >= 3)
            .collect();
        (!rings.is_empty()).then_some(rings)
    }

    /// Faces indexées (`IfcTriangulatedFaceSet`, `IfcPolygonalFaceSet`) : coordonnées.
    fn coords(&self, id: Option<u32>) -> Vec<P3> {
        self.ent(id)
            .map(|l| {
                l.arg(0)
                    .as_list()
                    .iter()
                    .map(|c| {
                        let c = c.reals();
                        [
                            c.first().copied().unwrap_or(0.0),
                            c.get(1).copied().unwrap_or(0.0),
                            c.get(2).copied().unwrap_or(0.0),
                        ]
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Triangles d'une face plane (contour et trous) en 3D.
    fn face(loops: &[Vec<P3>], out: &mut Vec<[P3; 3]>) {
        let Some(outer) = loops.first().filter(|l| l.len() >= 3) else {
            return;
        };
        // Normale de Newell, repère du plan.
        let mut nrm = [0.0; 3];
        for i in 0..outer.len() {
            let (a, b) = (outer[i], outer[(i + 1) % outer.len()]);
            nrm[0] += (a[1] - b[1]) * (a[2] + b[2]);
            nrm[1] += (a[2] - b[2]) * (a[0] + b[0]);
            nrm[2] += (a[0] - b[0]) * (a[1] + b[1]);
        }
        if dot(nrm, nrm) < 1e-18 {
            return;
        }
        let m = M::frame(outer[0], nrm, sub(outer[1], outer[0]));
        let inv = m.inverse_rigid();
        let mut pts3: Vec<P3> = Vec::new();
        let rings: Vec<Vec<P2>> = loops
            .iter()
            .map(|l| {
                l.iter()
                    .map(|p| {
                        pts3.push(*p);
                        let q = inv.apply(*p);
                        [q[0], q[1]]
                    })
                    .collect()
            })
            .collect();
        if outer.len() == 3 && loops.len() == 1 {
            out.push([outer[0], outer[1], outer[2]]);
            return;
        }
        let (pts, tris) = triangulate(&rings);
        let lift = |q: P2| m.apply([q[0], q[1], 0.0]);
        for t in tris {
            out.push([lift(pts[t[0]]), lift(pts[t[1]]), lift(pts[t[2]])]);
        }
    }

    fn loop_points(&self, bound: u32) -> Option<Vec<P3>> {
        let b = self.f.get(bound)?;
        let l = self.f.get(b.arg(0).as_ref()?)?;
        if l.name != "IFCPOLYLOOP" {
            return None;
        }
        let mut pts: Vec<P3> = l
            .arg(0)
            .refs()
            .into_iter()
            .filter_map(|r| self.point(Some(r)))
            .collect();
        if b.arg(1).as_enum() == Some("F") {
            pts.reverse();
        }
        Some(pts)
    }

    fn faces(&self, faces: &[u32], out: &mut Vec<[P3; 3]>) {
        for f in faces {
            let Some(face) = self.f.get(*f) else {
                continue;
            };
            let bounds = face.arg(0).refs();
            let mut loops: Vec<Vec<P3>> = Vec::new();
            // Contour extérieur d'abord.
            for b in &bounds {
                if self
                    .f
                    .get(*b)
                    .is_some_and(|e| e.name == "IFCFACEOUTERBOUND")
                {
                    loops.extend(self.loop_points(*b));
                }
            }
            for b in &bounds {
                if self
                    .f
                    .get(*b)
                    .is_some_and(|e| e.name != "IFCFACEOUTERBOUND")
                {
                    loops.extend(self.loop_points(*b));
                }
            }
            Self::face(&loops, out);
        }
    }

    /// Solides d'un élément de représentation, dans le repère `m`.
    fn item(&self, id: u32, m: &M, out: &mut Vec<Solid>, depth: usize) {
        let Some(e) = self.f.get(id) else {
            return;
        };
        if depth > 16 {
            return;
        }
        match e.name.as_str() {
            "IFCEXTRUDEDAREASOLID" | "IFCEXTRUDEDAREASOLIDTAPERED" => {
                let (Some(rings), Some(d)) = (self.profile(e.arg(0).as_ref()), e.arg(3).as_f64())
                else {
                    return;
                };
                let pos = m.then(&self.axis(e.arg(1).as_ref()));
                let dir = norm(self.direction(e.arg(2).as_ref(), [0.0, 0.0, 1.0]));
                out.push(Solid::Ext {
                    rings,
                    m: pos,
                    dir: pos.vec(mul(dir, d)),
                });
            }
            "IFCBOOLEANCLIPPINGRESULT" | "IFCBOOLEANRESULT" => {
                // Approché : l'opérande principal (les découpes ne changent pas l'emprise).
                if let Some(a) = e.arg(1).as_ref() {
                    self.item(a, m, out, depth + 1);
                }
                if e.arg(0).as_enum() == Some("UNION") {
                    if let Some(b) = e.arg(2).as_ref() {
                        self.item(b, m, out, depth + 1);
                    }
                }
            }
            "IFCMAPPEDITEM" => {
                let Some(map) = self.ent(e.arg(0).as_ref()) else {
                    return;
                };
                let target = self.operator(e.arg(1).as_ref());
                let origin = self.axis(map.arg(0).as_ref());
                let m2 = m.then(&target).then(&origin);
                if let Some(rep) = self.ent(map.arg(1).as_ref()) {
                    for it in rep.arg(3).refs() {
                        self.item(it, &m2, out, depth + 1);
                    }
                }
            }
            "IFCTRIANGULATEDFACESET" | "IFCTRIANGULATEDIRREGULARNETWORK" => {
                let c = self.coords(e.arg(0).as_ref());
                let pn: Vec<usize> = e.arg(4).reals().into_iter().map(|x| x as usize).collect();
                let at = |i: f64| -> Option<P3> {
                    let i = i as usize;
                    let i = if pn.is_empty() {
                        i
                    } else {
                        *pn.get(i.wrapping_sub(1))?
                    };
                    c.get(i.wrapping_sub(1)).map(|p| m.apply(*p))
                };
                let tris: Vec<[P3; 3]> = e
                    .arg(3)
                    .as_list()
                    .iter()
                    .filter_map(|t| {
                        let t = t.reals();
                        Some([at(*t.first()?)?, at(*t.get(1)?)?, at(*t.get(2)?)?])
                    })
                    .collect();
                if !tris.is_empty() {
                    out.push(Solid::Tri(tris));
                }
            }
            "IFCPOLYGONALFACESET" => {
                let c = self.coords(e.arg(0).as_ref());
                let pn: Vec<usize> = e.arg(3).reals().into_iter().map(|x| x as usize).collect();
                let at = |i: f64| -> Option<P3> {
                    let i = i as usize;
                    let i = if pn.is_empty() {
                        i
                    } else {
                        *pn.get(i.wrapping_sub(1))?
                    };
                    c.get(i.wrapping_sub(1)).map(|p| m.apply(*p))
                };
                let mut tris = Vec::new();
                for f in e.arg(2).refs() {
                    let Some(face) = self.f.get(f) else {
                        continue;
                    };
                    let mut loops: Vec<Vec<P3>> =
                        vec![face.arg(0).reals().into_iter().filter_map(at).collect()];
                    for h in face.arg(1).as_list() {
                        loops.push(h.reals().into_iter().filter_map(at).collect());
                    }
                    Self::face(&loops, &mut tris);
                }
                if !tris.is_empty() {
                    out.push(Solid::Tri(tris));
                }
            }
            "IFCFACETEDBREP" | "IFCFACETEDBREPWITHVOIDS" | "IFCADVANCEDBREP" => {
                let mut tris = Vec::new();
                if let Some(shell) = self.ent(e.arg(0).as_ref()) {
                    self.faces(&shell.arg(0).refs(), &mut tris);
                }
                if !tris.is_empty() {
                    out.push(Solid::Tri(tris).transform(m));
                }
            }
            "IFCSHELLBASEDSURFACEMODEL" | "IFCFACEBASEDSURFACEMODEL" => {
                let mut tris = Vec::new();
                for s in e.arg(0).refs() {
                    if let Some(shell) = self.f.get(s) {
                        self.faces(&shell.arg(0).refs(), &mut tris);
                    }
                }
                if !tris.is_empty() {
                    out.push(Solid::Tri(tris).transform(m));
                }
            }
            _ => {}
        }
    }

    /// Solides du corps d'un produit, dans le repère absolu.
    fn body(&mut self, product: &Entity) -> Vec<Solid> {
        let place = self.placement(product.arg(5).as_ref());
        let Some(shape) = self.ent(product.arg(6).as_ref()) else {
            return Vec::new();
        };
        let reps: Vec<&Entity> = shape
            .arg(2)
            .refs()
            .into_iter()
            .filter_map(|r| self.f.get(r))
            .collect();
        let ident = |r: &Entity| r.arg(1).as_str().unwrap_or("").to_ascii_lowercase();
        // Corps d'abord, puis toute autre représentation qui donne un solide.
        let mut order: Vec<&Entity> = reps
            .iter()
            .copied()
            .filter(|r| ident(r) == "body")
            .collect();
        order.extend(reps.iter().copied().filter(|r| {
            let i = ident(r);
            i != "body" && i != "axis" && i != "footprint" && i != "box" && i != "annotation"
        }));
        for rep in order {
            let mut out = Vec::new();
            for it in rep.arg(3).refs() {
                self.item(it, &place, &mut out, 0);
            }
            if !out.is_empty() {
                return out;
            }
        }
        Vec::new()
    }
}

// --- Lecture ---------------------------------------------------------------------------------

/// Classes de structure spatiale ou sans objet physique : ni comptées ni maillées.
fn not_an_element(name: &str) -> bool {
    matches!(
        name,
        "IFCPROJECT"
            | "IFCSITE"
            | "IFCBUILDING"
            | "IFCBUILDINGSTOREY"
            | "IFCOPENINGELEMENT"
            | "IFCOPENINGSTANDARDCASE"
            | "IFCVOIDINGFEATURE"
            | "IFCANNOTATION"
            | "IFCGRID"
            | "IFCVIRTUALELEMENT"
            | "IFCSPATIALZONE"
            | "IFCEXTERNALSPATIALELEMENT"
            | "IFCFACILITY"
            | "IFCFACILITYPART"
            | "IFCFACILITYPARTCOMMON"
            | "IFCBRIDGE"
            | "IFCBRIDGEPART"
            | "IFCROAD"
            | "IFCROADPART"
            | "IFCRAILWAY"
            | "IFCRAILWAYPART"
            | "IFCMARINEFACILITY"
            | "IFCMARINEPART"
            | "IFCALIGNMENT"
            | "IFCREFERENT"
            | "IFCLINEARPOSITIONINGELEMENT"
    )
}

fn is_product(e: &Entity, f: &File) -> bool {
    e.arg(0).as_str().is_some_and(|g| g.len() == 22)
        && e.arg(5)
            .as_ref()
            .and_then(|r| f.get(r))
            .is_some_and(|p| p.name == "IFCLOCALPLACEMENT" || p.name == "IFCGRIDPLACEMENT")
}

fn label(e: &Entity, i: usize) -> Option<String> {
    e.arg(i)
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

/// Millimètres par unité de longueur et radians par unité d'angle.
fn units(f: &File) -> (f64, f64) {
    let mut length = 1000.0;
    let mut angle = 1.0;
    let prefix = |p: Option<&str>| match p {
        Some("EXA") => 1e18,
        Some("PETA") => 1e15,
        Some("TERA") => 1e12,
        Some("GIGA") => 1e9,
        Some("MEGA") => 1e6,
        Some("KILO") => 1e3,
        Some("HECTO") => 1e2,
        Some("DECA") => 1e1,
        Some("DECI") => 1e-1,
        Some("CENTI") => 1e-2,
        Some("MILLI") => 1e-3,
        Some("MICRO") => 1e-6,
        Some("NANO") => 1e-9,
        _ => 1.0,
    };
    // Valeur d'une unité en unité SI de base (mètre, radian).
    fn si(f: &File, id: u32, prefix: &dyn Fn(Option<&str>) -> f64, depth: usize) -> Option<f64> {
        let u = f.get(id)?;
        match u.name.as_str() {
            "IFCSIUNIT" => Some(prefix(u.arg(2).as_enum())),
            "IFCCONVERSIONBASEDUNIT" | "IFCCONVERSIONBASEDUNITWITHOFFSET" if depth < 8 => {
                let m = f.get(u.arg(3).as_ref()?)?;
                let v = m.arg(0).as_f64()?;
                Some(v * si(f, m.arg(1).as_ref()?, prefix, depth + 1)?)
            }
            _ => None,
        }
    }
    let assignment = f
        .all("IFCPROJECT")
        .first()
        .and_then(|(_, p)| p.arg(8).as_ref())
        .and_then(|r| f.get(r));
    if let Some(a) = assignment {
        for u in a.arg(0).refs() {
            let Some(e) = f.get(u) else {
                continue;
            };
            match e.arg(1).as_enum() {
                Some("LENGTHUNIT") => {
                    if let Some(k) = si(f, u, &prefix, 0) {
                        length = k * 1000.0;
                    }
                }
                Some("PLANEANGLEUNIT") => {
                    if let Some(k) = si(f, u, &prefix, 0) {
                        angle = k;
                    }
                }
                _ => {}
            }
        }
    }
    (length, angle)
}

/// Relations utiles, par entité.
#[derive(Default)]
struct Rels {
    /// Élément → structure qui le contient.
    contained: HashMap<u32, u32>,
    /// Partie → tout.
    parent: HashMap<u32, u32>,
    /// Ouverture → élément percé.
    host: HashMap<u32, u32>,
    /// Élément percé → ouvertures.
    voids: HashMap<u32, Vec<u32>>,
    /// Remplissage (porte, fenêtre) → ouverture.
    filled: HashMap<u32, u32>,
    /// Mur prolongé jusqu'au toit → sa hauteur propre, dans l'unité du fichier.
    own_height: HashMap<u32, f64>,
}

fn rels(f: &File) -> Rels {
    let mut r = Rels::default();
    let mut ids: Vec<&u32> = f.entities.keys().collect();
    ids.sort();
    for id in ids {
        let e = &f.entities[id];
        match e.name.as_str() {
            "IFCRELCONTAINEDINSPATIALSTRUCTURE" => {
                if let Some(s) = e.arg(5).as_ref() {
                    for el in e.arg(4).refs() {
                        r.contained.entry(el).or_insert(s);
                    }
                }
            }
            "IFCRELAGGREGATES" | "IFCRELNESTS" => {
                if let Some(w) = e.arg(4).as_ref() {
                    for p in e.arg(5).refs() {
                        r.parent.entry(p).or_insert(w);
                    }
                }
            }
            "IFCRELVOIDSELEMENT" => {
                if let (Some(h), Some(o)) = (e.arg(4).as_ref(), e.arg(5).as_ref()) {
                    r.host.insert(o, h);
                    r.voids.entry(h).or_default().push(o);
                }
            }
            "IFCRELFILLSELEMENT" => {
                if let (Some(o), Some(fl)) = (e.arg(4).as_ref(), e.arg(5).as_ref()) {
                    r.filled.insert(fl, o);
                }
            }
            "IFCRELDEFINESBYPROPERTIES" => {
                let set = e.arg(5).as_ref().and_then(|s| f.get(s));
                let set = set.filter(|s| s.arg(2).as_str() == Some(super::OWN_HEIGHT[0]));
                let height = set.and_then(|s| {
                    let props = s.arg(4).refs();
                    let mut props = props.iter().filter_map(|p| f.get(*p));
                    let own = props.find(|p| p.arg(0).as_str() == Some(super::OWN_HEIGHT[1]))?;
                    own.arg(2).as_f64()
                });
                if let Some(h) = height.filter(|h| h.is_finite() && *h > 0.0) {
                    r.own_height.extend(e.arg(4).refs().iter().map(|w| (*w, h)));
                }
            }
            _ => {}
        }
    }
    r
}

/// Ce que devient un produit.
enum Fate {
    Wall(WallIn),
    Slab(SlabIn),
    Space(SpaceIn),
    /// Porte ou fenêtre : posée plus tard dans son hôte, sinon maillée.
    Filling,
    Mesh,
    Skip,
}

/// Lit un fichier IFC. `progress` reçoit l'avancement (objets traités, total).
pub fn read(bytes: &[u8], progress: &mut dyn FnMut(usize, usize)) -> Result<Import, ReadError> {
    let f = parse::parse(bytes)?;
    let schema = f.schemas.first().cloned().unwrap_or_default();
    if !SCHEMAS.contains(&schema.as_str()) {
        return Err(ReadError::UnsupportedSchema(schema));
    }
    let (k, angle) = units(&f);
    let r = rels(&f);
    let mut g = G {
        f: &f,
        angle,
        places: HashMap::new(),
    };
    // Repère du bâtiment (à défaut du terrain) : coordonnées locales, sans les grands décalages
    // de géoréférencement.
    let frame = ["IFCBUILDING", "IFCSITE"]
        .iter()
        .find_map(|c| f.all(c).first().map(|(_, e)| e.arg(5).as_ref()))
        .map(|p| g.placement(p))
        .unwrap_or(M::ID)
        .inverse_rigid();
    let to_mm = |s: &Solid| s.transform(&frame).scale(k);

    // Étages.
    let mut storeys: Vec<(u32, Storey)> = f
        .all("IFCBUILDINGSTOREY")
        .into_iter()
        .map(|(id, e)| {
            let m = frame.then(&g.placement(e.arg(5).as_ref()));
            (
                id,
                Storey {
                    global_id: label(e, 0).unwrap_or_default(),
                    name: label(e, 2),
                    elevation: m.t[2] * k,
                    ..Storey::default()
                },
            )
        })
        .collect();
    storeys.sort_by(|a, b| a.1.elevation.total_cmp(&b.1.elevation).then(a.0.cmp(&b.0)));
    if storeys.is_empty() {
        storeys.push((0, Storey::default()));
    }
    let storey_of = |mut id: u32, z: f64| -> usize {
        for _ in 0..32 {
            if let Some(i) = storeys.iter().position(|(s, _)| *s == id) {
                return i;
            }
            match r
                .contained
                .get(&id)
                .or_else(|| r.parent.get(&id))
                .or_else(|| r.filled.get(&id))
                .or_else(|| r.host.get(&id))
            {
                Some(n) => id = *n,
                None => break,
            }
        }
        // Sans lien : l'étage le plus haut sous l'objet.
        storeys
            .iter()
            .rposition(|(_, s)| s.elevation <= z + 1.0)
            .unwrap_or(0)
    };

    let mut ids: Vec<u32> = f
        .entities
        .iter()
        .filter(|(_, e)| !not_an_element(&e.name) && is_product(e, &f))
        .map(|(id, _)| *id)
        .collect();
    ids.sort();
    let total = ids.len();
    let mut report: BTreeMap<String, ClassCount> = BTreeMap::new();
    let mut fates: Vec<(u32, usize, Fate, Vec<Solid>)> = Vec::new();
    let mut wall_of: HashMap<u32, (usize, usize)> = HashMap::new();
    for (n, id) in ids.iter().enumerate() {
        let e = &f.entities[id];
        report.entry(e.name.clone()).or_default().read += 1;
        let solids: Vec<Solid> = g.body(e).iter().map(to_mm).collect();
        let fp = footprint(&solids);
        let z = fp.as_ref().map_or(0.0, |p| p.zmin);
        let si = storey_of(*id, z);
        let elev = storeys[si].1.elevation;
        let gid = label(e, 0).unwrap_or_default();
        // Joues et façade d'une lucarne : rangées sous une toiture, elles ne sont pas des murs du
        // niveau.
        let in_roof = std::iter::successors(r.parent.get(id), |p| r.parent.get(p))
            .take(8)
            .any(|p| f.get(*p).is_some_and(|x| x.name == "IFCROOF"));
        let fate = match (e.name.as_str(), &fp) {
            (_, Some(_)) if in_roof => Fate::Mesh,
            (_, None) if !e.name.starts_with("IFCSPACE") => Fate::Skip,
            ("IFCWALL" | "IFCWALLSTANDARDCASE" | "IFCWALLELEMENTEDCASE", Some(fp)) => {
                // Un pignon ajouté au-dessus des extrusions n'en change ni l'axe ni la hauteur.
                let body: Vec<Solid> = solids
                    .iter()
                    .filter(|s| matches!(s, Solid::Ext { .. }))
                    .cloned()
                    .collect();
                let body = footprint(&body);
                let fp = body.as_ref().unwrap_or(fp);
                match wall_band(fp) {
                    Some((start, u, length, t)) => Fate::Wall(WallIn {
                        global_id: gid,
                        name: label(e, 2),
                        partition: e.arg(8).as_enum() == Some("PARTITIONING"),
                        start,
                        end: [start[0] + u[0] * length, start[1] + u[1] * length],
                        thickness: t,
                        height: r.own_height.get(id).map_or(fp.zmax - fp.zmin, |h| h * k),
                        openings: Vec::new(),
                    }),
                    None => Fate::Mesh,
                }
            }
            ("IFCSLAB" | "IFCSLABSTANDARDCASE" | "IFCSLABELEMENTEDCASE", Some(fp)) => {
                let t = fp.zmax - fp.zmin;
                let roof = e.arg(8).as_enum() == Some("ROOF");
                if roof || fp.polys.len() != 1 || t <= 0.5 || t > MAX_SLAB_THICKNESS {
                    Fate::Mesh
                } else {
                    Fate::Slab(SlabIn {
                        global_id: gid,
                        rings: fp.polys[0].clone(),
                        thickness: t,
                        top: fp.zmax - elev,
                        holes: Vec::new(),
                    })
                }
            }
            ("IFCSPACE", fp) => match fp {
                Some(fp) => Fate::Space(SpaceIn {
                    global_id: gid,
                    name: label(e, 2),
                    long_name: label(e, 7),
                    object_type: label(e, 4),
                    rings: fp.polys[0].clone(),
                }),
                None => Fate::Skip,
            },
            ("IFCDOOR" | "IFCDOORSTANDARDCASE" | "IFCWINDOW" | "IFCWINDOWSTANDARDCASE", _) => {
                Fate::Filling
            }
            _ => Fate::Mesh,
        };
        fates.push((*id, si, fate, solids));
        progress(n + 1, total);
    }

    // Murs, dalles, espaces posés ; raccords des murs aux angles et aux T.
    let mut slab_of: HashMap<u32, (usize, usize)> = HashMap::new();
    let mut pending: Vec<(u32, usize, Vec<Solid>)> = Vec::new();
    let mut fillings: Vec<(u32, usize, Vec<Solid>)> = Vec::new();
    for (id, si, fate, solids) in fates {
        let class = f.entities[&id].name.clone();
        let c = report.entry(class).or_default();
        let st = &mut storeys[si].1;
        match fate {
            Fate::Wall(w) => {
                c.rebuilt += 1;
                wall_of.insert(id, (si, st.walls.len()));
                st.walls.push(w);
            }
            Fate::Slab(s) => {
                c.rebuilt += 1;
                slab_of.insert(id, (si, st.slabs.len()));
                st.slabs.push(s);
            }
            Fate::Space(s) => {
                c.rebuilt += 1;
                st.spaces.push(s);
            }
            Fate::Skip => c.skipped += 1,
            Fate::Filling => fillings.push((id, si, solids)),
            Fate::Mesh => pending.push((id, si, solids)),
        }
    }
    for (_, st) in storeys.iter_mut() {
        join_walls(&mut st.walls);
    }
    // Portes et fenêtres dans leurs murs (REQ-05).
    for (id, si, solids) in fillings {
        let e = &f.entities[&id];
        let opening = r.filled.get(&id).copied();
        let host = opening
            .and_then(|o| r.host.get(&o))
            .and_then(|h| wall_of.get(h));
        let placed = host.and_then(|&(hs, hi)| {
            // Géométrie de l'ouverture, sinon celle de la porte ou fenêtre.
            let hole: Vec<Solid> = opening
                .and_then(|o| f.get(o))
                .map(|o| g.body(o).iter().map(to_mm).collect())
                .unwrap_or_default();
            let elev = storeys[hs].1.elevation;
            let w = &storeys[hs].1.walls[hi];
            let o = place_opening(w, &hole, &solids, e, elev)?;
            Some((hs, hi, o))
        });
        let c = report.entry(e.name.clone()).or_default();
        match placed {
            Some((hs, hi, o)) => {
                c.rebuilt += 1;
                storeys[hs].1.walls[hi].openings.push(o);
            }
            None if solids.is_empty() => c.skipped += 1,
            None => pending.push((id, si, solids)),
        }
    }
    // Trémies : ouvertures qui percent une dalle reconstruite.
    for (slab, &(si, i)) in &slab_of {
        for o in r.voids.get(slab).into_iter().flatten() {
            let Some(oe) = f.get(*o) else {
                continue;
            };
            let solids: Vec<Solid> = g.body(oe).iter().map(to_mm).collect();
            if let Some(fp) = footprint(&solids) {
                if let Some(outer) = fp.polys[0].first() {
                    storeys[si].1.slabs[i].holes.push(outer.clone());
                }
            }
        }
    }
    // Maillages (REQ-07).
    for (id, si, solids) in pending {
        let e = &f.entities[&id];
        let triangles: Vec<[P3; 3]> = solids.iter().flat_map(Solid::triangles).collect();
        let c = report.entry(e.name.clone()).or_default();
        if triangles.is_empty() {
            c.skipped += 1;
            continue;
        }
        c.meshed += 1;
        storeys[si].1.meshes.push(MeshIn {
            global_id: label(e, 0).unwrap_or_default(),
            class: e.name.clone(),
            name: label(e, 2),
            triangles,
        });
    }
    for st in storeys.iter_mut() {
        st.1.walls.iter_mut().for_each(|w| {
            w.openings.sort_by(|a, b| {
                a.offset
                    .total_cmp(&b.offset)
                    .then(a.global_id.cmp(&b.global_id))
            })
        });
    }
    let project_name = f.all("IFCPROJECT").first().and_then(|(_, p)| label(p, 2));
    Ok(Import {
        schema,
        mm_per_unit: k,
        project_name,
        storeys: storeys.into_iter().map(|(_, s)| s).collect(),
        report,
    })
}

/// Pose une porte ou une fenêtre dans son mur : étendue le long de l'axe, hauteur, allège.
fn place_opening(
    w: &WallIn,
    hole: &[Solid],
    body: &[Solid],
    e: &Entity,
    elevation: f64,
) -> Option<OpeningIn> {
    let window = e.name.starts_with("IFCWINDOW");
    let u = {
        let d = [w.end[0] - w.start[0], w.end[1] - w.start[1]];
        let l = d[0].hypot(d[1]);
        [d[0] / l, d[1] / l]
    };
    let length = (w.end[0] - w.start[0]).hypot(w.end[1] - w.start[1]);
    let extent = |solids: &[Solid]| -> Option<(f64, f64, f64, f64)> {
        let pts: Vec<P3> = solids.iter().flat_map(Solid::points).collect();
        if pts.is_empty() {
            return None;
        }
        let along = |p: &P3| (p[0] - w.start[0]) * u[0] + (p[1] - w.start[1]) * u[1];
        let a0 = pts.iter().map(along).fold(f64::INFINITY, f64::min);
        let a1 = pts.iter().map(along).fold(f64::NEG_INFINITY, f64::max);
        let z0 = pts.iter().map(|p| p[2]).fold(f64::INFINITY, f64::min);
        let z1 = pts.iter().map(|p| p[2]).fold(f64::NEG_INFINITY, f64::max);
        Some((a0, a1, z0, z1))
    };
    let (a0, a1, z0, z1) = extent(hole).or_else(|| extent(body))?;
    let a0 = a0.max(0.0);
    let a1 = a1.min(length);
    let width = a1 - a0;
    let height = z1 - z0;
    if width < 1.0 || height < 1.0 {
        return None;
    }
    Some(OpeningIn {
        global_id: label(e, 0).unwrap_or_default(),
        window,
        // `OperationType` (porte) ou `PartitioningType` (fenêtre).
        operation: e.arg(11).as_enum().map(str::to_owned),
        offset: a0,
        width,
        height,
        sill: (z0 - elevation).max(0.0),
    })
}

/// Raccorde aux angles les extrémités libres des murs : une extrémité à moins d'une
/// demi-épaisseur de l'axe d'un voisin dont le bout est là aussi va à la rencontre des deux axes
/// (murs aboutés d'un autre logiciel). Un mur qui s'arrête contre la face d'un autre (T) garde
/// sa longueur.
fn join_walls(walls: &mut [WallIn]) {
    let near = |a: P2, b: P2| (a[0] - b[0]).hypot(a[1] - b[1]) < 1.0;
    for i in 0..walls.len() {
        for end in [false, true] {
            let p = if end { walls[i].end } else { walls[i].start };
            let q = if end { walls[i].start } else { walls[i].end };
            let shared = walls
                .iter()
                .enumerate()
                .any(|(j, w)| j != i && (near(w.start, p) || near(w.end, p)));
            if shared {
                continue;
            }
            let d = [p[0] - q[0], p[1] - q[1]];
            let l = d[0].hypot(d[1]);
            let u = [d[0] / l, d[1] / l];
            let mut best: Option<(f64, P2)> = None;
            for (j, o) in walls.iter().enumerate() {
                if j == i {
                    continue;
                }
                let od = [o.end[0] - o.start[0], o.end[1] - o.start[1]];
                let ol = od[0].hypot(od[1]);
                let ou = [od[0] / ol, od[1] / ol];
                let den = u[0] * ou[1] - u[1] * ou[0];
                if den.abs() < 0.1 {
                    continue;
                }
                // p + s u = o.start + r ou
                let w0 = [o.start[0] - p[0], o.start[1] - p[1]];
                let s = (w0[0] * ou[1] - w0[1] * ou[0]) / den;
                let rr = (w0[0] * u[1] - w0[1] * u[0]) / den;
                let reach = o.thickness / 2.0 / den.abs() + 1.0;
                let slack = walls[i].thickness / 2.0 + 1.0;
                // Angle seulement : la rencontre tombe au bout du voisin (un T reste tel quel).
                let at_end = rr.abs() <= slack || (rr - ol).abs() <= slack;
                if s.abs() <= reach && at_end && s > -l / 2.0 {
                    let x = [p[0] + u[0] * s, p[1] + u[1] * s];
                    if best.is_none_or(|(bs, _)| s.abs() < bs) {
                        best = Some((s.abs(), x));
                    }
                }
            }
            if let Some((_, x)) = best {
                // Les ouvertures restent à leur place : décalage si le début bouge.
                if !end {
                    let shift =
                        (x[0] - walls[i].start[0]) * u[0] + (x[1] - walls[i].start[1]) * u[1];
                    for o in &mut walls[i].openings {
                        o.offset += shift;
                    }
                    walls[i].start = x;
                } else {
                    walls[i].end = x;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triangulation_avec_trou() {
        let outer = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        let hole = vec![[4.0, 4.0], [6.0, 4.0], [6.0, 6.0], [4.0, 6.0]];
        let (pts, tris) = triangulate(&[outer, hole]);
        let a: f64 = tris
            .iter()
            .map(|t| area2(&[pts[t[0]], pts[t[1]], pts[t[2]]]).abs())
            .sum();
        assert!((a - 96.0).abs() < 1e-6, "{a}");
    }

    fn wall(start: P2, end: P2) -> WallIn {
        WallIn {
            global_id: String::new(),
            name: None,
            partition: false,
            start,
            end,
            thickness: 200.0,
            height: 2500.0,
            openings: Vec::new(),
        }
    }

    #[test]
    fn angles_aboutes_raccordes_t_inchange() {
        let mut w = vec![
            // Mur prolongé jusqu'à l'angle extérieur, mur arrêté contre sa face, cloison en T.
            wall([-100.0, 0.0], [4000.0, 0.0]),
            wall([0.0, 100.0], [0.0, 3000.0]),
            wall([2000.0, 100.0], [2000.0, 3000.0]),
        ];
        join_walls(&mut w);
        assert_eq!(w[0].start, [0.0, 0.0]);
        assert_eq!(w[1].start, [0.0, 0.0]);
        assert_eq!(w[2].start, [2000.0, 100.0]);
    }

    #[test]
    fn bande_de_mur_en_onglet() {
        // Mur de 4 m d'axe, 200 mm, onglets aux deux bouts.
        let fp = Footprint {
            polys: vec![vec![vec![
                [-100.0, -100.0],
                [4100.0, -100.0],
                [3900.0, 100.0],
                [100.0, 100.0],
            ]]],
            zmin: 0.0,
            zmax: 2500.0,
        };
        let (s, u, l, t) = wall_band(&fp).unwrap();
        assert!((l - 4000.0).abs() < 1e-6 && (t - 200.0).abs() < 1e-6);
        assert!(s[0].abs() < 1e-6 && s[1].abs() < 1e-6, "{s:?}");
        assert!((u[0] - 1.0).abs() < 1e-9);
        // Arc : pas une bande droite.
        let mut arc = Vec::new();
        let g = G {
            f: &File::default(),
            angle: 1.0,
            places: HashMap::new(),
        };
        g.arc([0.0, 0.0], 5000.0, 0.0, 1.5, &mut arc);
        let mut inner = Vec::new();
        g.arc([0.0, 0.0], 4800.0, 1.5, -1.5, &mut inner);
        arc.extend(inner);
        let fp = Footprint {
            polys: vec![vec![arc]],
            zmin: 0.0,
            zmax: 2500.0,
        };
        assert!(wall_band(&fp).is_none());
    }
}
