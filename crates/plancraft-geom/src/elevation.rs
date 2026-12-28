//! Élévations (S06.3) : projection orthogonale du modèle sur un plan vertical, arêtes cachées
//! retirées, sortie vectorielle.
//!
//! Repère du dessin : `u` horizontal en mm (vers la droite de l'observateur, 0 au bord gauche
//! du dessin), `z` altitude absolue en mm. Profondeur : distance au plan de vue, le long de la
//! direction du regard.
//!
//! Méthode : chaque objet donne des **faces** planes convexes (qui cachent) et des **arêtes**
//! (qui se dessinent). Une arête est coupée par chaque face tournée vers l'observateur et plus
//! proche qu'elle là où leurs projections se recouvrent ; il reste les morceaux visibles
//! (REQ-06). Calcul exact, sans trame : le résultat s'imprime à toute échelle.

use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;
use plancraft_model::{
    Elevation, ElevationKind, Level, OpeningKind, Project, ProjectId, Wall, WallSide,
};

use crate::roof::DormerPart;
use crate::{level_walls_typed, Point};

/// Écart de profondeur sous lequel deux éléments sont au même plan (pas de masquage), en mm.
const DEPTH_EPS: f64 = 0.5;
/// Marge des faces pour le masquage, en mm : négative, la face déborde un peu, et une arête
/// posée sur son bord est cachée par elle si elle est derrière (la face dessine ce bord) ; les
/// faces découpées autour d'un trou ne laissent pas passer d'arête le long de leurs joints.
const EDGE_EPS: f64 = -0.01;
/// Morceau d'arête visible le plus court gardé, en mm.
const MIN_PIECE: f64 = 0.5;
/// Débord des traits de niveau de part et d'autre du bâtiment, en mm.
pub const LEVEL_OVERHANG: f64 = 1000.0;
/// Hauteur des textes, en mm papier.
pub const TEXT_MM: f64 = 2.5;
/// Élévation intérieure sans pièce trouvée : distance du plan de vue au mur, en mm.
pub const INTERIOR_FALLBACK_DEPTH: f64 = 3000.0;
/// Retrait du cadre des fenêtres dans le tableau, en mm.
const WINDOW_FRAME: f64 = 50.0;

/// Nature d'un trait d'élévation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LineKind {
    /// Arête vue.
    Visible,
    /// Partie coupée par le plan de vue (sol, plafond et murs latéraux d'une élévation
    /// intérieure, ligne de sol d'une façade), trait fort.
    Cut,
    /// Trait de niveau (REQ-10), en tirets.
    Level,
    /// Contour caché dans l'épaisseur d'un mur (linteau, S03.6/REQ-04), en tirets.
    Hidden,
}

/// Trait du dessin.
#[derive(Debug, Clone, PartialEq, serde::Serialize, schemars::JsonSchema)]
pub struct Line {
    /// Extrémités `[u, z]` en mm.
    pub a: Point,
    pub b: Point,
    pub kind: LineKind,
    /// Objet dessiné (mur, ouverture) ; absent pour un trait d'ensemble.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub object_id: Option<ProjectId>,
}

/// Texte du dessin (altitudes des niveaux).
#[derive(Debug, Clone, PartialEq, serde::Serialize, schemars::JsonSchema)]
pub struct Text {
    /// Point d'ancrage `[u, z]` en mm : coin bas droit du texte.
    pub at: Point,
    pub text: String,
    /// Hauteur en mm papier.
    pub height_mm: f64,
}

/// Nature d'une surface vue en façade.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceKind {
    /// Parement d'un mur (ou d'un pignon), du côté donné.
    Wall(WallSide),
    /// Pan, rive ou lucarne d'une toiture.
    Roof,
    /// Vitrage : fenêtre ou fenêtre de toit.
    Glass,
    /// Porte.
    Door,
}

/// Surface d'un objet, telle que la porte une face.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Surface {
    pub kind: SurfaceKind,
    pub object_id: ProjectId,
}

/// Morceaux visibles d'une surface d'une façade.
#[derive(Debug, Clone, PartialEq)]
pub struct Fill {
    pub surface: Surface,
    /// Contours `[u, z]` en mm, dans le sens trigonométrique.
    pub polygons: Vec<Vec<Point>>,
}

/// Dessin d'une élévation.
#[derive(Debug, Clone, PartialEq, Default, serde::Serialize, schemars::JsonSchema)]
pub struct Drawing {
    pub lines: Vec<Line>,
    pub texts: Vec<Text>,
    /// Emprise des traits `[umin, zmin, umax, zmax]` en mm.
    pub bbox: [f64; 4],
    /// Surfaces vues d'une façade, pour les remplir de leur matériau ; vide ailleurs.
    #[serde(skip)]
    pub fills: Vec<Fill>,
}

/// Élévation impossible à dessiner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ElevationError {
    /// Le mur d'une élévation intérieure n'existe plus.
    WallNotFound(ProjectId),
    /// Définition incomplète (façade sans direction, intérieure sans mur ou sans côté).
    Incomplete,
}

/// Point dans le repère de l'élévation : `[u, z, profondeur]`.
pub(crate) type P3 = [f64; 3];

/// Face plane convexe tournée vers l'observateur.
#[derive(Clone)]
pub(crate) struct Face {
    pub(crate) pts: Vec<P3>,
    /// Surface à remplir ; absente : la face ne fait que cacher.
    pub(crate) surface: Option<Surface>,
}

pub(crate) struct Edge {
    pub(crate) a: P3,
    pub(crate) b: P3,
    pub(crate) kind: LineKind,
    pub(crate) object: Option<ProjectId>,
}

/// Repère de projection.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Frame {
    /// Direction du regard (horizontale, unitaire).
    pub(crate) d: Point,
    /// Droite de l'observateur.
    pub(crate) r: Point,
    /// Profondeur du plan de vue (`d · p` du plan).
    pub(crate) front: f64,
}

impl Frame {
    pub(crate) fn of(look: Point) -> Self {
        Self {
            d: look,
            r: [look[1], -look[0]],
            front: 0.0,
        }
    }

    pub(crate) fn p3(&self, p: Point, z: f64) -> P3 {
        [dot(p, self.r), z, dot(p, self.d) - self.front]
    }
}

pub(crate) fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

/// Direction vers laquelle une façade d'azimut `az` (degrés, depuis `+y`, sens horaire) est
/// tournée.
pub fn azimuth_normal(az: f64) -> Point {
    let r = az.to_radians();
    [r.sin(), r.cos()]
}

/// Azimut (degrés dans `[0, 360)`) d'une direction.
pub fn normal_azimuth(n: Point) -> f64 {
    n[0].atan2(n[1]).to_degrees().rem_euclid(360.0)
}

/// Azimuts des quatre façades selon les axes principaux du bâtiment (REQ-02) : orientation
/// moyenne des murs, pondérée par leur longueur, modulo 90°. Sans mur : axes du projet.
pub fn main_axes(p: &Project) -> [f64; 4] {
    let (mut c, mut s) = (0.0, 0.0);
    for w in p.levels.iter().flat_map(|l| &l.walls) {
        let len = w.length();
        let a = (w.end[1] - w.start[1]).atan2(w.end[0] - w.start[0]);
        c += len * (4.0 * a).cos();
        s += len * (4.0 * a).sin();
    }
    // Direction moyenne des murs (angle trigonométrique depuis +x, modulo 90°) ; les normales
    // des façades ont pour azimut 90° moins leur angle, d'où le signe.
    let theta = if c == 0.0 && s == 0.0 {
        0.0
    } else {
        s.atan2(c).to_degrees() / 4.0
    };
    // Arrondi au milliardième de degré : des murs d'équerre donnent des axes ronds.
    let base = ((-theta).rem_euclid(90.0) * 1e9).round() / 1e9 % 90.0;
    let mut out = [0.0; 4];
    for (k, o) in out.iter_mut().enumerate() {
        *o = (base + 90.0 * k as f64) % 360.0;
    }
    // Au plus près du nord d'abord : nord, est, sud, ouest.
    out.sort_by(|a, b| cardinal_gap(*a).total_cmp(&cardinal_gap(*b)));
    let north = out[0];
    [
        north,
        (north + 90.0) % 360.0,
        (north + 180.0) % 360.0,
        (north + 270.0) % 360.0,
    ]
}

fn cardinal_gap(az: f64) -> f64 {
    az.min(360.0 - az)
}

/// Point cardinal le plus proche d'un azimut : 0 nord, 1 est, 2 sud, 3 ouest.
pub fn cardinal(az: f64) -> usize {
    ((az.rem_euclid(360.0) + 45.0) / 90.0) as usize % 4
}

/// Dessin d'une élévation du projet (`lang` : format des altitudes).
pub fn drawing(p: &Project, e: &Elevation, lang: &str) -> Result<Drawing, ElevationError> {
    drawing_with(p, e, lang, &[])
}

/// Volume vertical posé dans le projet, fourni par l'appelant (meubles, appareils, points de
/// service) : prisme d'un contour en plan entre deux altitudes absolues. Il cache ce qui est
/// derrière lui et se dessine comme les murs.
#[derive(Debug, Clone, PartialEq)]
pub struct Solid {
    /// Objet dessiné (porté par ses traits).
    pub object_id: Option<ProjectId>,
    /// Contour en plan, en mm du niveau (au moins 3 sommets, sens indifférent).
    pub ring: Vec<Point>,
    /// Altitudes absolues du dessous et du dessus, en mm.
    pub z0: f64,
    pub z1: f64,
}

/// Dessin d'une élévation avec des volumes en plus des murs.
pub fn drawing_with(
    p: &Project,
    e: &Elevation,
    lang: &str,
    solids: &[Solid],
) -> Result<Drawing, ElevationError> {
    match e.kind {
        ElevationKind::Facade => {
            let az = e.azimuth.ok_or(ElevationError::Incomplete)?;
            Ok(facade(p, az, e.depth, lang, solids))
        }
        ElevationKind::Interior => {
            let view = interior_view(p, e)?;
            Ok(interior(p, &view, e.depth, solids))
        }
    }
}

/// Repère d'une élévation intérieure : `u` du dessin et profondeur devant la face regardée.
#[derive(Debug, Clone, PartialEq)]
pub struct InteriorView {
    /// Niveau du mur regardé.
    pub level_id: ProjectId,
    pub wall_id: ProjectId,
    /// Pièce d'où le mur est regardé.
    pub room_id: Option<ProjectId>,
    /// Droite de l'observateur (unitaire, horizontale).
    pub right: Point,
    /// Direction du regard, vers le mur (unitaire, horizontale).
    pub look: Point,
    /// `u` du bord gauche du dessin le long de `right` (avant le recalage à 0).
    pub u0: f64,
    /// Largeur dessinée `[u0, u1]` le long de `right`.
    pub u_range: [f64; 2],
    /// `look · p` de la face regardée.
    pub face: f64,
    /// `look · p` du plan de vue.
    pub front: f64,
    /// Sol et plafond dessinés, altitudes absolues en mm.
    pub z: [f64; 2],
    /// Épaisseur du mur regardé.
    pub thickness: f64,
}

impl InteriorView {
    /// Abscisse dans le dessin d'un point du niveau.
    pub fn u(&self, q: Point) -> f64 {
        dot(q, self.right) - self.u0
    }

    /// Distance d'un point du niveau devant la face regardée (positive côté observateur).
    pub fn depth(&self, q: Point) -> f64 {
        self.face - dot(q, self.look)
    }
}

/// Distance devant la face d'un mur où l'on cherche la pièce qu'il borde, en mm.
const ROOM_PROBE: f64 = 100.0;

/// Pièce que borde la face `side` du mur `w` à `offset` mm de son départ ; en face d'une cloison,
/// la plus proche à [`BESIDE_PARTITION`] près.
pub fn room_at_offset(
    p: &Project,
    level: &Level,
    w: &Wall,
    side: WallSide,
    offset: f64,
) -> Option<ProjectId> {
    let len = w.length();
    if len <= 0.0 {
        return None;
    }
    let dir = [(w.end[0] - w.start[0]) / len, (w.end[1] - w.start[1]) / len];
    let left = [-dir[1], dir[0]];
    let bands = w.bands(&p.wall_types);
    let probe = match side {
        WallSide::Left => bands[bands.len() - 1].hi + ROOM_PROBE,
        WallSide::Right => bands[0].lo - ROOM_PROBE,
    };
    let steps = (BESIDE_PARTITION / PARTITION_STEP) as i32;
    (0..=steps)
        .flat_map(|k| [k, -k])
        .map(|k| offset + f64::from(k) * PARTITION_STEP)
        .find_map(|s| {
            let q = [
                w.start[0] + dir[0] * s + left[0] * probe,
                w.start[1] + dir[1] * s + left[1] * probe,
            ];
            let inside = |r: &&plancraft_model::Room| {
                r.polygon.first().is_some_and(|ring| contains(ring, q))
            };
            level.rooms.iter().find(inside).map(|r| r.id)
        })
}

/// Écart de part et d'autre d'un point du mur où l'on cherche une pièce, et son pas, en mm.
const BESIDE_PARTITION: f64 = 300.0;
const PARTITION_STEP: f64 = 25.0;

/// Milieu, sur la face `side` du mur `w`, de la plus longue partie de cette face que borde la
/// pièce `room_id` ; `None` si elle ne la borde pas.
pub fn room_on_wall(
    p: &Project,
    level: &Level,
    w: &Wall,
    side: WallSide,
    room_id: ProjectId,
) -> Option<Point> {
    let ring = level
        .rooms
        .iter()
        .find(|r| r.id == room_id)?
        .polygon
        .first()?;
    let len = w.length();
    if len <= 0.0 {
        return None;
    }
    let dir = [(w.end[0] - w.start[0]) / len, (w.end[1] - w.start[1]) / len];
    let left = [-dir[1], dir[0]];
    let bands = w.bands(&p.wall_types);
    let (face, probe) = match side {
        WallSide::Left => {
            let hi = bands[bands.len() - 1].hi;
            (hi, hi + ROOM_PROBE)
        }
        WallSide::Right => (bands[0].lo, bands[0].lo - ROOM_PROBE),
    };
    let at = |s: f64, off: f64| {
        [
            w.start[0] + dir[0] * s + left[0] * off,
            w.start[1] + dir[1] * s + left[1] * off,
        ]
    };
    // Abscisses où la ligne, juste devant la face, passe le contour de la pièce.
    let mut cuts = vec![0.0, len];
    for i in 0..ring.len() {
        let local = |q: Point| {
            let d = [q[0] - w.start[0], q[1] - w.start[1]];
            [dot(d, dir), dot(d, left) - probe]
        };
        let (a, b) = (local(ring[i]), local(ring[(i + 1) % ring.len()]));
        if (a[1] > 0.0) != (b[1] > 0.0) {
            let s = a[0] + (b[0] - a[0]) * a[1] / (a[1] - b[1]);
            if s > 0.0 && s < len {
                cuts.push(s);
            }
        }
    }
    cuts.sort_by(f64::total_cmp);
    cuts.windows(2)
        .filter(|c| c[1] - c[0] > 1.0 && contains(ring, at((c[0] + c[1]) / 2.0, probe)))
        .max_by(|a, b| (a[1] - a[0]).total_cmp(&(b[1] - b[0])))
        .map(|c| at((c[0] + c[1]) / 2.0, face))
}

/// Repère de l'élévation intérieure `e` (erreur pour une façade).
pub fn interior_view(p: &Project, e: &Elevation) -> Result<InteriorView, ElevationError> {
    let (wall_id, side) = match (e.kind, e.wall_id, e.side) {
        (ElevationKind::Interior, Some(w), Some(s)) => (w, s),
        _ => return Err(ElevationError::Incomplete),
    };
    let (level, w) = p
        .levels
        .iter()
        .find_map(|l| l.walls.iter().find(|w| w.id == wall_id).map(|w| (l, w)))
        .ok_or(ElevationError::WallNotFound(wall_id))?;
    let len = w.length().max(f64::MIN_POSITIVE);
    let dir = [(w.end[0] - w.start[0]) / len, (w.end[1] - w.start[1]) / len];
    let left = [-dir[1], dir[0]];
    let bands = w.bands(&p.wall_types);
    let (lo, hi) = (bands[0].lo, bands[bands.len() - 1].hi);
    // Côté regardé : normale vers l'observateur, face du mur de ce côté.
    let (n, face_off) = match side {
        WallSide::Left => (left, hi),
        WallSide::Right => ([-left[0], -left[1]], lo),
    };
    let frame = Frame::of([-n[0], -n[1]]);
    let mid = [(w.start[0] + w.end[0]) / 2.0, (w.start[1] + w.end[1]) / 2.0];
    let face_mid = [mid[0] + left[0] * face_off, mid[1] + left[1] * face_off];
    let face_depth = dot(face_mid, frame.d);
    // Pièce du côté regardé, celle de l'élévation ou à défaut celle du milieu du mur : elle borne
    // le dessin en largeur et place le plan de vue.
    let probe = [
        face_mid[0] + n[0] * ROOM_PROBE,
        face_mid[1] + n[1] * ROOM_PROBE,
    ];
    let chosen = e
        .room_id
        .filter(|id| room_on_wall(p, level, w, side, *id).is_some());
    let room = level.rooms.iter().find(|r| match chosen {
        Some(id) => r.id == id,
        None => r.polygon.first().is_some_and(|ring| contains(ring, probe)),
    });
    let (u_range, front) = match room.and_then(|r| r.polygon.first()) {
        Some(ring) => {
            let us = ring.iter().map(|q| dot(*q, frame.r));
            let (u0, u1) = us.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), u| {
                (a.min(u), b.max(u))
            });
            let near = ring
                .iter()
                .map(|q| dot(*q, frame.d))
                .fold(f64::INFINITY, f64::min);
            ([u0, u1], near)
        }
        None => {
            let a = dot(w.start, frame.r);
            let b = dot(w.end, frame.r);
            ([a.min(b), a.max(b)], face_depth - INTERIOR_FALLBACK_DEPTH)
        }
    };
    let z0 = level.elevation;
    let above = p
        .levels
        .iter()
        .filter(|l| l.elevation > level.elevation)
        .min_by(|a, b| a.elevation.total_cmp(&b.elevation));
    let ceiling = match above {
        Some(a) => (a.elevation - a.floor_thickness - z0).min(w.height),
        None => w.height,
    };
    Ok(InteriorView {
        level_id: level.id,
        wall_id,
        room_id: room.map(|r| r.id),
        right: frame.r,
        look: frame.d,
        u0: u_range[0],
        u_range,
        face: face_depth,
        front,
        z: [z0, z0 + ceiling.max(1.0)],
        thickness: w.thickness,
    })
}

/// Faces et arêtes des volumes fournis.
pub(crate) fn solids_into(
    solids: &[Solid],
    frame: &Frame,
    faces: &mut Vec<Face>,
    edges: &mut Vec<Edge>,
) {
    for s in solids {
        let n = s.ring.len();
        if n < 3 || s.z1 <= s.z0 {
            continue;
        }
        let mut ring = s.ring.clone();
        if signed_area(&ring) < 0.0 {
            ring.reverse();
        }
        let (z0, z1) = (s.z0, s.z1);
        for k in 0..n {
            let (a, b) = (ring[k], ring[(k + 1) % n]);
            edges.push(edge(frame, a, z0, a, z1, LineKind::Visible, s.object_id));
            edges.push(edge(frame, a, z0, b, z0, LineKind::Visible, s.object_id));
            edges.push(edge(frame, a, z1, b, z1, LineKind::Visible, s.object_id));
            let e = [b[0] - a[0], b[1] - a[1]];
            if e[0].hypot(e[1]) < 1e-9 {
                continue;
            }
            // Sens trigonométrique : normale extérieure à droite du côté.
            if dot([e[1], -e[0]], frame.d) >= -1e-9 {
                continue;
            }
            faces.push(Face {
                surface: None,
                pts: vec![
                    frame.p3(a, z0),
                    frame.p3(b, z0),
                    frame.p3(b, z1),
                    frame.p3(a, z1),
                ],
            });
        }
    }
}

/// Façade tournée vers l'azimut `az` (REQ-01).
fn facade(p: &Project, az: f64, depth: Option<f64>, lang: &str, solids: &[Solid]) -> Drawing {
    let n = azimuth_normal(az);
    let mut frame = Frame::of([-n[0], -n[1]]);
    // Plan de vue contre le point le plus proche du bâtiment.
    let near = p
        .levels
        .iter()
        .flat_map(|l| &l.walls)
        .flat_map(|w| [w.start, w.end])
        .map(|q| dot(q, frame.d))
        .fold(f64::INFINITY, f64::min);
    // Les murs ont une épaisseur : marge pour que leur face avant reste devant le plan.
    let thick = p
        .levels
        .iter()
        .flat_map(|l| &l.walls)
        .map(|w| w.thickness)
        .fold(0.0, f64::max);
    // Les débords de toiture passent devant les murs.
    let eaves = p
        .levels
        .iter()
        .flat_map(|l| crate::roof::level_roofs(p, l))
        .flat_map(|g| g.top_segments())
        .map(|s| dot([s.a[0], s.a[1]], frame.d))
        .fold(f64::INFINITY, f64::min);
    frame.front = if near.is_finite() {
        (near - thick).min(eaves - 1.0)
    } else {
        0.0
    };
    let mut faces = Vec::new();
    let mut edges = Vec::new();
    for level in &p.levels {
        walls(p, level, &frame, &mut faces, &mut edges);
        roofs(p, level, &frame, &mut faces, &mut edges);
    }
    solids_into(solids, &frame, &mut faces, &mut edges);
    let ground = ground_elevation(p);
    let mut clip = Clip {
        u: None,
        z: None,
        depth: depth.map(|d| d + nearest_depth(&faces)),
        fills: true,
    };
    // Ce qui est sous le sol est enterré et ne se dessine pas ; si une porte s'y voit (accès en
    // contrebas), il se dessine en tirets.
    let below = p.levels.iter().any(|l| l.elevation < ground - 1.0);
    let buried = below && !door_below(&clip, &faces, ground);
    if buried {
        clip.z = Some([ground, f64::INFINITY]);
    }
    let mut d = finish(&clip, faces, edges);
    if below && !buried {
        dash_below(&mut d, ground);
    }
    // Ligne de sol et traits de niveau, de part et d'autre du bâtiment (REQ-10).
    if !d.lines.is_empty() {
        let [u0, _, u1, _] = d.bbox;
        d.lines.push(Line {
            a: [u0 - LEVEL_OVERHANG / 2.0, ground],
            b: [u1 + LEVEL_OVERHANG / 2.0, ground],
            kind: LineKind::Cut,
            object_id: None,
        });
        for l in &p.levels {
            if buried && l.elevation < ground - 1.0 {
                continue;
            }
            let a = [u0 - LEVEL_OVERHANG, l.elevation];
            d.lines.push(Line {
                a,
                b: [u1 + LEVEL_OVERHANG, l.elevation],
                kind: LineKind::Level,
                object_id: None,
            });
            d.texts.push(Text {
                at: [a[0], l.elevation],
                text: altitude(l.elevation, lang),
                height_mm: TEXT_MM,
            });
        }
        d.bbox = bbox(&d.lines);
    }
    d
}

/// Hauteurs remarquables des toitures : `(égout, faîtage)` de chacune, altitudes absolues du
/// dessus des pans, en mm. Égales pour un toit plat.
pub fn roof_heights(p: &Project) -> Vec<(f64, f64)> {
    let mut out: Vec<(f64, f64)> = Vec::new();
    for g in p.levels.iter().flat_map(|l| crate::roof::level_roofs(p, l)) {
        let (lo, hi) = g
            .top_segments()
            .iter()
            .flat_map(|s| [s.a[2], s.b[2]])
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), z| {
                (a.min(z), b.max(z))
            });
        let same = |q: &(f64, f64)| (q.0 - lo).abs() < 10.0 && (q.1 - hi).abs() < 10.0;
        if lo.is_finite() && !out.iter().any(same) {
            out.push((lo, hi));
        }
    }
    out
}

/// Altitude du sol fini extérieur : le plus haut niveau à 0 ou au-dessous, à défaut le plus bas.
pub fn ground_elevation(p: &Project) -> f64 {
    let ground = p
        .levels
        .iter()
        .filter(|l| l.elevation <= 0.0)
        .map(|l| l.elevation)
        .fold(f64::NEG_INFINITY, f64::max);
    if ground.is_finite() {
        ground
    } else {
        p.levels.iter().map(|l| l.elevation).fold(0.0, f64::min)
    }
}

/// Passe en tirets, sans remplissage, ce qui est sous l'altitude `ground`.
fn dash_below(d: &mut Drawing, ground: f64) {
    let lines = std::mem::take(&mut d.lines);
    for l in lines {
        let (low, high) = if l.a[1] <= l.b[1] {
            (l.a, l.b)
        } else {
            (l.b, l.a)
        };
        if low[1] >= ground - 1.0 {
            d.lines.push(l);
            continue;
        }
        let hidden = |a, b| Line {
            a,
            b,
            kind: LineKind::Hidden,
            object_id: l.object_id,
        };
        if high[1] <= ground + 1.0 {
            d.lines.push(hidden(low, high));
            continue;
        }
        let t = (ground - low[1]) / (high[1] - low[1]);
        let cut = [low[0] + t * (high[0] - low[0]), ground];
        d.lines.push(hidden(low, cut));
        d.lines.push(Line {
            a: cut,
            b: high,
            ..l
        });
    }
    for f in &mut d.fills {
        for ring in &mut f.polygons {
            let flat: Vec<P3> = ring.iter().map(|q| [q[0], q[1], 0.0]).collect();
            *ring = clip_polygon(&flat, 1, 1.0, ground)
                .into_iter()
                .map(|q| [q[0], q[1]])
                .collect();
        }
        f.polygons.retain(|r| r.len() >= 3 && signed_area(r) > 1.0);
    }
    d.fills.retain(|f| !f.polygons.is_empty());
}

/// Porte vue dont le haut est sous l'altitude `ground`.
fn door_below(clip: &Clip, faces: &[Face], ground: f64) -> bool {
    let is_door = |f: &Face| f.surface.is_some_and(|s| s.kind == SurfaceKind::Door);
    if !faces
        .iter()
        .any(|f| is_door(f) && f.pts.iter().all(|q| q[1] <= ground))
    {
        return false;
    }
    fills(&clipped(clip, faces.to_vec()))
        .iter()
        .filter(|f| f.surface.kind == SurfaceKind::Door)
        .any(|f| f.polygons.iter().flatten().all(|q| q[1] <= ground))
}

/// Profondeur du mur le plus proche du plan de vue.
fn nearest_depth(faces: &[Face]) -> f64 {
    let m = faces
        .iter()
        .filter(|f| !matches!(f.surface, Some(s) if s.kind == SurfaceKind::Roof))
        .flat_map(|f| f.pts.iter().map(|q| q[2]))
        .fold(f64::INFINITY, f64::min);
    if m.is_finite() {
        m
    } else {
        0.0
    }
}

/// Élévation intérieure dans le repère `v` (REQ-03).
fn interior(p: &Project, v: &InteriorView, depth: Option<f64>, solids: &[Solid]) -> Drawing {
    let level = p
        .levels
        .iter()
        .find(|l| l.id == v.level_id)
        .expect("niveau du repère");
    let mut frame = Frame::of(v.look);
    frame.front = v.front;
    let u_range = v.u_range;
    let [z0, z1] = v.z;
    let face_depth = v.face;
    let front = v.front;
    let mut faces = Vec::new();
    let mut edges = Vec::new();
    walls(p, level, &frame, &mut faces, &mut edges);
    solids_into(solids, &frame, &mut faces, &mut edges);
    // Sans profondeur donnée : jusqu'au dos du mur regardé (ce qui est derrière est caché).
    let limit = depth.unwrap_or(face_depth - front + v.thickness + 1.0);
    let clip = Clip {
        u: Some(u_range),
        z: Some([z0, z1]),
        depth: Some(limit),
        fills: false,
    };
    let mut d = finish(&clip, faces, edges);
    // Sol, plafond et murs latéraux coupés (REQ-04).
    let [u0, u1] = u_range;
    for (a, b) in [
        ([u0, z0], [u1, z0]),
        ([u0, z1], [u1, z1]),
        ([u0, z0], [u0, z1]),
        ([u1, z0], [u1, z1]),
    ] {
        d.lines.push(Line {
            a,
            b,
            kind: LineKind::Cut,
            object_id: None,
        });
    }
    // Repère du dessin : u depuis le bord gauche de la pièce.
    shift_u(&mut d, -u0);
    d.bbox = bbox(&d.lines);
    d
}

/// Faces et arêtes des murs d'un niveau, ouvertures comprises.
/// Toitures d'un niveau et murs pignons prolongés (S15.4/REQ-09) : arêtes de chaque face, faces
/// tournées vers l'observateur.
pub(crate) fn roofs(
    p: &Project,
    level: &Level,
    frame: &Frame,
    faces: &mut Vec<Face>,
    edges: &mut Vec<Edge>,
) {
    for g in crate::roof::level_roofs(p, level) {
        let id = Some(g.roof_id);
        let of = |kind| {
            Some(Surface {
                kind,
                object_id: g.roof_id,
            })
        };
        let (roof, glazed) = (of(SurfaceKind::Roof), of(SurfaceKind::Glass));
        // Morceaux pleins : faces cachantes ; traits : bords libres (dessus et sous-face), joints
        // entre pans et arêtes verticales des coins des bords.
        for (_, f) in g.faces() {
            solid_face(&f, frame, id, roof, faces, &mut Vec::new());
        }
        let segs = g.top_segments();
        let line = |a: [f64; 3], b: [f64; 3]| {
            edge(
                frame,
                [a[0], a[1]],
                a[2],
                [b[0], b[1]],
                b[2],
                LineKind::Visible,
                id,
            )
        };
        let close = |a: [f64; 3], b: [f64; 3]| {
            (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3 && (a[2] - b[2]).abs() < 1e-3
        };
        let unit = |a: [f64; 3], b: [f64; 3]| {
            let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-12);
            [d[0] / l, d[1] / l, d[2] / l]
        };
        let bnd: Vec<&crate::roof::TopSegment> = segs.iter().filter(|s| s.boundary).collect();
        for s in &segs {
            edges.push(line(s.a, s.b));
            if !s.boundary {
                continue;
            }
            let down = |q: [f64; 3]| [q[0], q[1], q[2] - s.vt];
            edges.push(line(down(s.a), down(s.b)));
            let corner = match bnd.iter().find(|o| close(o.a, s.b)) {
                Some(nx) => {
                    let (u, v) = (unit(s.a, s.b), unit(nx.a, nx.b));
                    u[0] * v[0] + u[1] * v[1] + u[2] * v[2] < 1.0 - 1e-9
                }
                None => true,
            };
            if corner {
                edges.push(line(s.b, down(s.b)));
            }
        }
        for d in &g.dormers {
            // Façade et jouées : parement du mur prolongé, sauf finition propre à la lucarne.
            let wall = if p.finishes.objects.contains_key(&d.id) {
                Some(Surface {
                    kind: SurfaceKind::Roof,
                    object_id: d.id,
                })
            } else {
                crate::roof::facade_wall(level, &d.footprint, &g.outline[d.plane])
                    .map(|(w, side)| Surface {
                        kind: SurfaceKind::Wall(side),
                        object_id: w.id,
                    })
                    .or(roof)
            };
            for (kind, f) in &d.faces {
                let surface = match kind {
                    DormerPart::Wall => wall,
                    DormerPart::Roof => roof,
                    DormerPart::Glass => glazed,
                    DormerPart::Floor | DormerPart::Rail | DormerPart::Frame => None,
                };
                solid_face(f, frame, id, surface, faces, &mut Vec::new());
            }
            edges.extend(d.edges.iter().map(|[a, b]| line(*a, *b)));
        }
        for w in &g.windows {
            for (part, f) in &w.faces {
                let surface = match part {
                    crate::roof::WindowPart::Glass => glazed,
                    _ => None,
                };
                solid_face(f, frame, id, surface, faces, &mut Vec::new());
            }
            edges.extend(w.edges.iter().map(|[a, b]| line(*a, *b)));
        }
        // Murs prolongés jusqu'à leur lucarne : faces du mur, sans trait aux joints.
        for r in &g.rises {
            for piece in &r.pieces {
                for (k, f) in piece.faces().iter().take(2).enumerate() {
                    let surface = Some(Surface {
                        kind: SurfaceKind::Wall(if k == 0 {
                            WallSide::Left
                        } else {
                            WallSide::Right
                        }),
                        object_id: r.wall_id,
                    });
                    solid_face(f, frame, Some(r.wall_id), surface, faces, &mut Vec::new());
                }
            }
            if let Some(f) = r.pieces.first().map(|x| x.frame) {
                for t in r.span() {
                    let q = f.at(t, f.face(r.side));
                    // Façade en plusieurs murs : pas de trait entre leurs prolongements.
                    let joined = g.rises.iter().any(|x| {
                        x.dormer_id == r.dormer_id
                            && x.wall_id != r.wall_id
                            && x.pieces.first().is_some_and(|y| {
                                x.span().iter().any(|t| {
                                    let o = y.frame.at(*t, y.frame.face(x.side));
                                    (o[0] - q[0]).hypot(o[1] - q[1]) < 1.0
                                })
                            })
                    });
                    if joined {
                        continue;
                    }
                    edges.push(edge(
                        frame,
                        q,
                        r.base,
                        q,
                        r.foot,
                        LineKind::Visible,
                        Some(r.wall_id),
                    ));
                }
            }
        }
        // Fermetures des marches : leurs faces, et la rencontre avec le pan bas.
        for x in &g.flanks {
            for (k, f) in x.piece.faces().iter().take(2).enumerate() {
                let (id, surface) = if x.wall {
                    let side = [WallSide::Left, WallSide::Right][k];
                    let kind = SurfaceKind::Wall(side);
                    let object_id = x.piece.wall_id;
                    (Some(object_id), Some(Surface { kind, object_id }))
                } else {
                    (id, roof)
                };
                solid_face(f, frame, id, surface, faces, &mut Vec::new());
            }
            edges.push(line(x.foot[0], x.foot[1]));
        }
        for gb in &g.gables {
            // Côté du mur vu : celui dont la normale fait face à l'observateur.
            let side = level.walls.iter().find(|w| w.id == gb.wall_id).map(|w| {
                let n = [w.start[1] - w.end[1], w.end[0] - w.start[0]];
                if dot(n, frame.d) < 0.0 {
                    WallSide::Left
                } else {
                    WallSide::Right
                }
            });
            let surface = side.map(|side| Surface {
                kind: SurfaceKind::Wall(side),
                object_id: gb.wall_id,
            });
            // Pas de trait où le pignon continue au-dessus d'un pan bas.
            let joint = |a: [f64; 3], b: [f64; 3]| {
                let t = |q: [f64; 3]| dot(crate::sub([q[0], q[1]], gb.frame.origin), gb.frame.d);
                (t(a) - t(b)).abs() < 1e-3
                    && (g.flanks.iter().filter(|x| x.piece.wall_id == gb.wall_id))
                        .any(|x| x.piece.outline.iter().any(|q| (q[0] - t(a)).abs() < 1e-3))
            };
            for f in gb.faces() {
                solid_face(&f, frame, Some(gb.wall_id), surface, faces, &mut Vec::new());
                for k in 0..f.len() {
                    let (a, b) = (f[k], f[(k + 1) % f.len()]);
                    if !joint(a, b) {
                        let (qa, qb) = ([a[0], a[1]], [b[0], b[1]]);
                        let kind = LineKind::Visible;
                        edges.push(edge(frame, qa, a[2], qb, b[2], kind, Some(gb.wall_id)));
                    }
                }
            }
        }
    }
}

/// Face plane d'un solide (sommets trigonométriques vus de l'extérieur) : ses arêtes, et la face
/// si elle regarde l'observateur.
fn solid_face(
    pts: &[[f64; 3]],
    frame: &Frame,
    id: Option<ProjectId>,
    surface: Option<Surface>,
    faces: &mut Vec<Face>,
    edges: &mut Vec<Edge>,
) {
    let n = pts.len();
    if n < 3 {
        return;
    }
    // Normale de Newell.
    let mut nv = [0.0; 3];
    for k in 0..n {
        let (a, b) = (pts[k], pts[(k + 1) % n]);
        nv[0] += (a[1] - b[1]) * (a[2] + b[2]);
        nv[1] += (a[2] - b[2]) * (a[0] + b[0]);
        nv[2] += (a[0] - b[0]) * (a[1] + b[1]);
        edges.push(edge(
            frame,
            [a[0], a[1]],
            a[2],
            [b[0], b[1]],
            b[2],
            LineKind::Visible,
            id,
        ));
    }
    let len = (nv[0] * nv[0] + nv[1] * nv[1] + nv[2] * nv[2]).sqrt();
    if len < 1e-9 || (nv[0] * frame.d[0] + nv[1] * frame.d[1]) / len >= -1e-9 {
        return; // de dos ou de chant
    }
    faces.push(Face {
        surface,
        pts: pts.iter().map(|q| frame.p3([q[0], q[1]], q[2])).collect(),
    });
}

pub(crate) fn walls(
    p: &Project,
    level: &Level,
    frame: &Frame,
    faces: &mut Vec<Face>,
    edges: &mut Vec<Edge>,
) {
    // Contours raccordés sans les percements du plan : les ouvertures sont percées dans les
    // faces, à leur hauteur.
    let solid: Vec<Wall> = level
        .walls
        .iter()
        .map(|w| Wall {
            openings: Vec::new(),
            niches: Vec::new(),
            contact: Default::default(),
            photos: Vec::new(),
            ..w.clone()
        })
        .collect();
    let lw = level_walls_typed(&solid, &p.wall_types);
    let z0 = level.elevation;
    let joints = joints(p, level, &lw.pieces, frame);
    let rises: Vec<crate::roof::WallRise> = crate::roof::level_rises(p, level);
    for (i, w) in level.walls.iter().enumerate() {
        let z1 = z0 + w.height;
        let first = edges.len();
        let raised: Vec<&crate::roof::WallRise> =
            rises.iter().filter(|r| r.wall_id == w.id).collect();
        for poly in &lw.pieces[i] {
            prism(w, poly, z0, z1, &raised, frame, faces, edges);
        }
        // Deux faces d'un même plan et d'un même matériau : pas d'arête à leur jonction (#534).
        for j in joints.iter().filter(|j| j.walls.contains(&i)) {
            let foot = frame.p3(j.at, z0);
            for e in &mut edges[first..] {
                if e.object == Some(w.id) && stands_on(e, foot) {
                    e.a[1] = e.a[1].max(j.top);
                }
            }
        }
        let mut k = 0;
        edges.retain(|e| {
            k += 1;
            k <= first || e.object != Some(w.id) || !stands_on(e, e.a) || e.b[1] - e.a[1] > 1e-6
        });
        for o in &w.openings {
            if o.kind.is_free() {
                lintel(p, w, o, z0, frame, edges);
            } else {
                opening(p, w, o, z0, frame, faces, edges);
            }
        }
    }
}

/// Jonction de deux faces vues d'un même plan et d'un même matériau.
struct Joint {
    at: Point,
    /// Rangs des deux murs dans le niveau.
    walls: [usize; 2],
    /// Altitude du haut de la partie commune.
    top: f64,
}

/// Arête verticale à l'aplomb de `foot`.
fn stands_on(e: &Edge, foot: P3) -> bool {
    let near = |q: &P3| {
        (q[0] - foot[0]).abs() <= crate::TOLERANCE && (q[2] - foot[2]).abs() <= crate::TOLERANCE
    };
    near(&e.a) && near(&e.b) && e.a[0] == e.b[0] && e.a[2] == e.b[2]
}

/// Jonctions sans trait entre les faces vues des murs du niveau.
fn joints(p: &Project, level: &Level, pieces: &[Vec<Vec<Point>>], frame: &Frame) -> Vec<Joint> {
    struct Side<'a> {
        wall: usize,
        a: Point,
        b: Point,
        /// Normale extérieure.
        out: Point,
        material: Option<&'a str>,
    }
    let bands: Vec<_> = level.walls.iter().map(|w| w.bands(&p.wall_types)).collect();
    let mut sides: Vec<Side> = Vec::new();
    for (i, w) in level.walls.iter().enumerate() {
        let left = [w.start[1] - w.end[1], w.end[0] - w.start[0]];
        let length = w.length().max(f64::MIN_POSITIVE);
        for poly in &pieces[i] {
            for (k, &a) in poly.iter().enumerate() {
                let b = poly[(k + 1) % poly.len()];
                let el = (b[0] - a[0]).hypot(b[1] - a[1]);
                if el < 1e-9 {
                    continue;
                }
                let out = [(b[1] - a[1]) / el, (a[0] - b[0]) / el];
                let facing = dot(out, left) / length;
                // Bout de mur : il montre ses couches, pas un parement.
                if dot(out, frame.d) >= -1e-9 || facing.abs() < 0.5 {
                    continue;
                }
                let side = if facing > 0.0 {
                    WallSide::Left
                } else {
                    WallSide::Right
                };
                sides.push(Side {
                    wall: i,
                    a,
                    b,
                    out,
                    material: face_material(p, level, w, &bands[i], side),
                });
            }
        }
    }
    let mut out = Vec::new();
    for s in &sides {
        for t in &sides {
            let gap = [t.a[0] - s.b[0], t.a[1] - s.b[1]];
            if gap[0].hypot(gap[1]) <= crate::TOLERANCE
                && dot(gap, s.out).abs() <= PLANE_EPS
                && dot(s.out, t.out) > 1.0 - 1e-9
                && s.material == t.material
            {
                let height = level.walls[s.wall].height.min(level.walls[t.wall].height);
                out.push(Joint {
                    at: s.b,
                    walls: [s.wall, t.wall],
                    top: level.elevation + height,
                });
            }
        }
    }
    out
}

/// Matériau vu sur la face d'un mur : finition posée sur la face, le mur, le niveau ou le projet ;
/// à défaut, doublage ou couche de ce côté. `None` : mur simple sans finition.
fn face_material<'a>(
    p: &'a Project,
    level: &Level,
    w: &Wall,
    bands: &'a [plancraft_model::Band],
    side: WallSide,
) -> Option<&'a str> {
    let f = &p.finishes;
    let (name, band) = match side {
        WallSide::Left => ("left", bands.last()),
        WallSide::Right => ("right", bands.first()),
    };
    f.faces
        .get(&w.id)
        .and_then(|faces| faces.get(name))
        .or_else(|| f.objects.get(&w.id))
        .or_else(|| f.levels.get(&level.id))
        .or(f.project.as_ref())
        .map(String::as_str)
        .or_else(|| {
            let lined = w.linings.iter().any(|l| l.side == side);
            lined.then_some("plasterboard")
        })
        .or_else(|| band.and_then(|b| b.material_id.as_deref()))
}

/// Écart sous lequel deux faces parallèles sont dans le même plan, en mm.
const PLANE_EPS: f64 = 0.1;

/// Corps d'un mur : prisme de son contour, percé de ses ouvertures. Là où une lucarne pendante le
/// prolonge (`raised`), son haut n'est pas une arête et ses baies montent plus haut (S15.6).
#[allow(clippy::too_many_arguments)]
fn prism(
    w: &Wall,
    poly: &[Point],
    z0: f64,
    z1: f64,
    raised: &[&crate::roof::WallRise],
    frame: &Frame,
    faces: &mut Vec<Face>,
    edges: &mut Vec<Edge>,
) {
    let len = w.length().max(f64::MIN_POSITIVE);
    let dir = [(w.end[0] - w.start[0]) / len, (w.end[1] - w.start[1]) / len];
    let s_of = |q: Point| dot([q[0] - w.start[0], q[1] - w.start[1]], dir);
    // Trous : baies sur toute l'épaisseur, niches sur leur face (S03.6).
    let holes: Vec<Hole> = w
        .openings
        .iter()
        .map(|o| Hole {
            rect: [
                o.offset,
                z0 + o.sill,
                o.offset + o.width,
                z0 + o.head_height(),
            ],
            id: o.id,
            profile: o
                .profile(ARCH_SEGMENTS)
                .into_iter()
                .map(|[s, z]| [s, z0 + z])
                .collect(),
            side: None,
            depth: 0.0,
        })
        .chain(w.niches.iter().map(|n| Hole {
            rect: [
                n.offset,
                z0 + n.sill,
                n.offset + n.width,
                z0 + n.sill + n.height,
            ],
            id: n.id,
            profile: Vec::new(),
            side: Some(n.side),
            depth: n.depth,
        }))
        .collect();
    let left = [-dir[1], dir[0]];
    let id = Some(w.id);
    let n = poly.len();
    for k in 0..n {
        let (a, b) = (poly[k], poly[(k + 1) % n]);
        // Arête verticale au sommet, arêtes basse et haute du côté.
        edges.push(edge(frame, a, z0, a, z1, LineKind::Visible, id));
        edges.push(edge(frame, a, z0, b, z0, LineKind::Visible, id));
        let e = [b[0] - a[0], b[1] - a[1]];
        let el = (e[0] * e[0] + e[1] * e[1]).sqrt();
        let mut tops = vec![[0.0, 1.0]];
        for r in raised {
            let (sa, sb) = (s_of(a), s_of(b));
            if (sb - sa).abs() > 1e-9 {
                let [t0, t1] = r.span().map(|s| (s - sa) / (sb - sa));
                tops = crate::framing::cut(&tops, t0.min(t1), t0.max(t1));
            }
        }
        let on = |t: f64| [a[0] + t * e[0], a[1] + t * e[1]];
        for [t0, t1] in tops {
            edges.push(edge(frame, on(t0), z1, on(t1), z1, LineKind::Visible, id));
        }
        if el < 1e-9 {
            continue;
        }
        // Contour dans le sens trigonométrique : normale extérieure à droite du côté.
        let out = [e[1] / el, -e[0] / el];
        if dot(out, frame.d) >= -1e-9 {
            continue; // face de dos ou de chant : ne cache rien
        }
        let along = (e[0] * dir[1] - e[1] * dir[0]).abs() / el < 1e-6;
        let (sa, sb) = (s_of(a), s_of(b));
        let side = if dot(out, left) > 0.0 {
            WallSide::Left
        } else {
            WallSide::Right
        };
        let surface = Some(Surface {
            kind: SurfaceKind::Wall(side),
            object_id: w.id,
        });
        let face_holes: Vec<&Hole> = if along {
            holes
                .iter()
                .filter(|h| h.rect[2] > sa.min(sb) && h.rect[0] < sa.max(sb))
                .filter(|h| h.side.is_none_or(|s| s == side))
                .collect()
        } else {
            Vec::new()
        };
        let at = |s: f64| {
            if along && (sb - sa).abs() > 1e-9 {
                let t = (s - sa) / (sb - sa);
                [a[0] + t * e[0], a[1] + t * e[1]]
            } else if s == 0.0 {
                a
            } else {
                b
            }
        };
        if face_holes.is_empty() {
            faces.push(Face {
                surface,
                pts: vec![
                    frame.p3(a, z0),
                    frame.p3(b, z0),
                    frame.p3(b, z1),
                    frame.p3(a, z1),
                ],
            });
            continue;
        }
        // Face percée : rectangles autour des trous (faces) et contours des trous (arêtes).
        let (lo, hi) = (sa.min(sb), sa.max(sb));
        let rects: Vec<[f64; 4]> = face_holes.iter().map(|h| h.rect).collect();
        for r in rects_around([lo, z0, hi, z1], &rects) {
            faces.push(Face {
                surface,
                pts: vec![
                    frame.p3(at(r[0]), r[1]),
                    frame.p3(at(r[2]), r[1]),
                    frame.p3(at(r[2]), r[3]),
                    frame.p3(at(r[0]), r[3]),
                ],
            });
        }
        for h in &face_holes {
            let oid = Some(h.id);
            let r = h.rect;
            let (s0, s1) = (r[0].max(lo), r[2].min(hi));
            let above = raised
                .iter()
                .filter_map(|x| x.top_over([r[0], r[2]]))
                .fold(z1, f64::max);
            let (h0, h1) = (r[1].max(z0), r[3].min(above));
            // Haut cintré : écoinçons au-dessus de l'arc, en bandes verticales convexes.
            if h.profile.len() > 4 {
                let arc = &h.profile[2..];
                for k in 0..arc.len() - 1 {
                    let (p, q) = (arc[k], arc[k + 1]);
                    faces.push(Face {
                        surface,
                        pts: vec![
                            frame.p3(at(q[0]), q[1]),
                            frame.p3(at(p[0]), p[1]),
                            frame.p3(at(p[0]), r[3]),
                            frame.p3(at(q[0]), r[3]),
                        ],
                    });
                }
                let n = h.profile.len();
                for k in 0..n {
                    let (p, q) = (h.profile[k], h.profile[(k + 1) % n]);
                    edges.push(edge(
                        frame,
                        at(p[0]),
                        p[1],
                        at(q[0]),
                        q[1],
                        LineKind::Visible,
                        oid,
                    ));
                }
                continue;
            }
            // Niche : fond de niche à sa profondeur, qui cache ce qui est derrière.
            if h.side.is_some() {
                let back = |s: f64| {
                    let q = at(s);
                    [q[0] - out[0] * h.depth, q[1] - out[1] * h.depth]
                };
                faces.push(Face {
                    surface,
                    pts: vec![
                        frame.p3(back(s0), h0),
                        frame.p3(back(s1), h0),
                        frame.p3(back(s1), h1),
                        frame.p3(back(s0), h1),
                    ],
                });
            }
            for (pa, za, pb, zb) in [
                (s0, h0, s1, h0),
                (s1, h0, s1, h1),
                (s1, h1, s0, h1),
                (s0, h1, s0, h0),
            ] {
                edges.push(edge(frame, at(pa), za, at(pb), zb, LineKind::Visible, oid));
            }
        }
    }
}

/// Segments d'un haut cintré dessiné.
const ARCH_SEGMENTS: usize = 24;

/// Trou dans une face de mur : baie (`side` absent, toute l'épaisseur) ou niche.
struct Hole {
    /// `[s0, z0, s1, z1]` : emprise le long du tracé et en altitude.
    rect: [f64; 4],
    id: ProjectId,
    /// Profil `[s, z]` d'une baie (haut cintré : plus de 4 points) ; vide pour une niche.
    profile: Vec<[f64; 2]>,
    side: Option<WallSide>,
    depth: f64,
}

/// Linteau d'une ouverture libre (S03.6/REQ-04) : contour en tirets sur la face vue du mur, sur
/// la largeur de la baie plus ses appuis.
fn lintel(
    p: &Project,
    w: &Wall,
    o: &plancraft_model::Opening,
    z0: f64,
    frame: &Frame,
    edges: &mut Vec<Edge>,
) {
    let (Some(l), Some([s0, s1])) = (o.lintel, o.lintel_span()) else {
        return;
    };
    let f = crate::WallFrame::of(w, &p.wall_types);
    // Face tournée vers l'observateur : gauche (`hi`) si la normale du mur lui fait face.
    let off = if dot(f.n, frame.d) < 0.0 { f.hi } else { f.lo };
    let (h0, h1) = (z0 + o.head_height(), z0 + o.head_height() + l.height);
    let id = Some(o.id);
    for (pa, za, pb, zb) in [
        (s0, h0, s1, h0),
        (s1, h0, s1, h1),
        (s1, h1, s0, h1),
        (s0, h1, s0, h0),
    ] {
        edges.push(edge(
            frame,
            f.at(pa, off),
            za,
            f.at(pb, off),
            zb,
            LineKind::Hidden,
            id,
        ));
    }
}

/// Rectangles `[s0, z0, s1, z1]` qui couvrent `outer` moins les trous (bandes verticales).
fn rects_around(outer: [f64; 4], holes: &[[f64; 4]]) -> Vec<[f64; 4]> {
    let mut xs: Vec<f64> = vec![outer[0], outer[2]];
    for h in holes {
        xs.push(h[0].clamp(outer[0], outer[2]));
        xs.push(h[2].clamp(outer[0], outer[2]));
    }
    xs.sort_by(f64::total_cmp);
    xs.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    let mut out = Vec::new();
    for pair in xs.windows(2) {
        let (x0, x1) = (pair[0], pair[1]);
        if x1 - x0 < 1e-9 {
            continue;
        }
        let xm = (x0 + x1) / 2.0;
        let mut cuts: Vec<[f64; 2]> = holes
            .iter()
            .filter(|h| h[0] < xm && xm < h[2])
            .map(|h| [h[1].max(outer[1]), h[3].min(outer[3])])
            .filter(|c| c[1] > c[0])
            .collect();
        cuts.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let mut z = outer[1];
        for c in cuts {
            if c[0] > z {
                out.push([x0, z, x1, c[0]]);
            }
            z = z.max(c[1]);
        }
        if outer[3] > z {
            out.push([x0, z, x1, outer[3]]);
        }
    }
    out
}

/// Menuiserie d'une ouverture : plan au milieu du mur, qui cache ce qui est derrière, et ses
/// traits (contour, cadre et meneau des fenêtres).
fn opening(
    p: &Project,
    w: &Wall,
    o: &plancraft_model::Opening,
    z0: f64,
    frame: &Frame,
    faces: &mut Vec<Face>,
    edges: &mut Vec<Edge>,
) {
    let len = w.length().max(f64::MIN_POSITIVE);
    let dir = [(w.end[0] - w.start[0]) / len, (w.end[1] - w.start[1]) / len];
    let left = [-dir[1], dir[0]];
    let bands = w.bands(&p.wall_types);
    let mid = (bands[0].lo + bands[bands.len() - 1].hi) / 2.0;
    let at = |s: f64| {
        [
            w.start[0] + dir[0] * s + left[0] * mid,
            w.start[1] + dir[1] * s + left[1] * mid,
        ]
    };
    let (s0, s1) = (o.offset, o.offset + o.width);
    let (h0, h1) = (z0 + o.sill, z0 + o.sill + o.height);
    faces.push(Face {
        surface: Some(Surface {
            kind: if o.kind.is_window() {
                SurfaceKind::Glass
            } else {
                SurfaceKind::Door
            },
            object_id: o.id,
        }),
        pts: vec![
            frame.p3(at(s0), h0),
            frame.p3(at(s1), h0),
            frame.p3(at(s1), h1),
            frame.p3(at(s0), h1),
        ],
    });
    let id = Some(o.id);
    let mut rect = |a: f64, b: f64, c: f64, d: f64| {
        for (pa, za, pb, zb) in [(a, b, c, b), (c, b, c, d), (c, d, a, d), (a, d, a, b)] {
            edges.push(edge(frame, at(pa), za, at(pb), zb, LineKind::Visible, id));
        }
    };
    rect(s0, h0, s1, h1);
    if o.kind.is_window() {
        let f = WINDOW_FRAME.min(o.width / 4.0).min(o.height / 4.0);
        rect(s0 + f, h0 + f, s1 - f, h1 - f);
        if o.leaf_width() < o.clear_width() - 1e-6 {
            let sm = (s0 + s1) / 2.0;
            edges.push(edge(
                frame,
                at(sm),
                h0 + f,
                at(sm),
                h1 - f,
                LineKind::Visible,
                id,
            ));
        }
    } else if matches!(o.kind, OpeningKind::DoubleSwing) {
        let sm = (s0 + s1) / 2.0;
        edges.push(edge(frame, at(sm), h0, at(sm), h1, LineKind::Visible, id));
    }
}

pub(crate) fn edge(
    frame: &Frame,
    a: Point,
    za: f64,
    b: Point,
    zb: f64,
    kind: LineKind,
    object: Option<ProjectId>,
) -> Edge {
    Edge {
        a: frame.p3(a, za),
        b: frame.p3(b, zb),
        kind,
        object,
    }
}

/// Limites du dessin : largeur, hauteur, profondeur.
pub(crate) struct Clip {
    pub(crate) u: Option<[f64; 2]>,
    pub(crate) z: Option<[f64; 2]>,
    pub(crate) depth: Option<f64>,
    /// Relever les surfaces vues (façades).
    pub(crate) fills: bool,
}

impl Clip {
    /// Demi-espaces `(axe, signe, borne)` : garde `signe * (p[axe] - borne) >= 0`.
    fn planes(&self) -> Vec<(usize, f64, f64)> {
        let mut v = vec![(2, 1.0, 0.0)];
        if let Some([a, b]) = self.u {
            v.push((0, 1.0, a));
            v.push((0, -1.0, b));
        }
        if let Some([a, b]) = self.z {
            v.push((1, 1.0, a));
            v.push((1, -1.0, b));
        }
        if let Some(d) = self.depth {
            v.push((2, -1.0, d));
        }
        v
    }
}

/// Faces rognées aux limites du dessin.
fn clipped(clip: &Clip, faces: Vec<Face>) -> Vec<Face> {
    let planes = clip.planes();
    faces
        .into_iter()
        .filter_map(|f| {
            let (mut pts, surface) = (f.pts, f.surface);
            for &(axis, sign, bound) in &planes {
                pts = clip_polygon(&pts, axis, sign, bound);
                if pts.len() < 3 {
                    return None;
                }
            }
            Some(Face { pts, surface })
        })
        .collect()
}

/// Surfaces vues : chaque face moins ce qui passe devant elle, réunies par surface.
fn fills(faces: &[Face]) -> Vec<Fill> {
    let shapes: Vec<(Option<Surface>, Occluder)> = faces
        .iter()
        .filter_map(|f| Some((f.surface, Occluder::of(f)?)))
        .collect();
    let mut out: Vec<Fill> = Vec::new();
    for (i, (surface, f)) in shapes.iter().enumerate() {
        let Some(surface) = *surface else {
            continue;
        };
        let clips: Vec<Vec<Point>> = shapes
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .filter_map(|(_, (_, o))| o.front_of(f))
            .collect();
        let pieces = subtract(&f.ring, clips);
        if pieces.is_empty() {
            continue;
        }
        match out.iter_mut().find(|x| x.surface == surface) {
            Some(x) => x.polygons.extend(pieces),
            None => out.push(Fill {
                surface,
                polygons: pieces,
            }),
        }
    }
    out
}

/// Contour `ring` moins les contours `clips`, retirés un par un, les plus grands d'abord. Tous à la
/// fois, des dizaines de côtés confondus à un cheveu près (lucarnes en enfilade, joues et toits de
/// même pente) font exploser le calcul de leurs croisements (#562).
fn subtract(ring: &[Point], mut clips: Vec<Vec<Point>>) -> Vec<Vec<Point>> {
    clips.sort_by(|a, b| signed_area(b).abs().total_cmp(&signed_area(a).abs()));
    let mut shapes = vec![vec![ring.to_vec()]];
    for c in clips {
        let Some([x0, y0, x1, y1]) = crate::bbox(&c) else {
            continue;
        };
        let mut next = Vec::with_capacity(shapes.len());
        for s in shapes {
            let apart = crate::bbox(&s[0])
                .is_none_or(|b| b[0] >= x1 || b[2] <= x0 || b[1] >= y1 || b[3] <= y0);
            if apart {
                next.push(s);
            } else {
                let left = s.overlay(&vec![c.clone()], OverlayRule::Difference, FillRule::NonZero);
                next.extend(
                    left.into_iter()
                        .filter(|s| crate::rooms::region_area(s) > 1.0),
                );
            }
        }
        shapes = next;
        if shapes.is_empty() {
            break;
        }
    }
    let rings = shapes.into_iter().map(keyhole);
    rings
        .filter(|r| r.len() >= 3 && signed_area(r) > 1.0)
        .collect()
}

/// Réunion de contours : un contour par morceau, ses trous reliés au bord par une fente nulle
/// (un remplissage sans trait n'en montre rien).
pub fn union(polygons: &[Vec<Point>]) -> Vec<Vec<Point>> {
    overlay(polygons, &[], OverlayRule::Union)
}

fn overlay(a: &[Vec<Point>], b: &[Vec<Point>], rule: OverlayRule) -> Vec<Vec<Point>> {
    a.to_vec()
        .overlay(&b.to_vec(), rule, FillRule::NonZero)
        .into_iter()
        .map(keyhole)
        .filter(|r| r.len() >= 3 && signed_area(r) > 1.0)
        .collect()
}

/// Contour simple d'un morceau percé : chaque trou est relié au bord à sa droite.
fn keyhole(mut contours: Vec<Vec<Point>>) -> Vec<Point> {
    if contours.is_empty() {
        return Vec::new();
    }
    let mut outer = contours.remove(0);
    if signed_area(&outer) < 0.0 {
        outer.reverse();
    }
    let right = |r: &[Point]| {
        (0..r.len())
            .max_by(|&i, &j| r[i][0].total_cmp(&r[j][0]))
            .unwrap_or(0)
    };
    contours.retain(|h| h.len() >= 3);
    // Le trou le plus à droite d'abord : le rayon d'un trou touche le bord ou un trou déjà relié.
    contours.sort_by(|a, b| b[right(b)][0].total_cmp(&a[right(a)][0]));
    for mut hole in contours {
        if signed_area(&hole) > 0.0 {
            hole.reverse();
        }
        let k = right(&hole);
        let m = hole[k];
        let n = outer.len();
        // Côté du bord touché par le rayon horizontal parti de `m`.
        let hit = (0..n)
            .filter_map(|i| {
                let (p, q) = (outer[i], outer[(i + 1) % n]);
                if (p[1] > m[1]) == (q[1] > m[1]) {
                    return None;
                }
                let x = p[0] + (m[1] - p[1]) * (q[0] - p[0]) / (q[1] - p[1]);
                (x >= m[0]).then_some((i, x))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((i, x)) = hit else {
            continue;
        };
        let at = [x, m[1]];
        let mut link = vec![at];
        link.extend(hole[k..].iter().chain(&hole[..=k]).copied());
        link.push(at);
        outer.splice(i + 1..i + 1, link);
    }
    outer
}

/// Coupe, masquage et fusion : du modèle projeté au dessin.
pub(crate) fn finish(clip: &Clip, faces: Vec<Face>, edges: Vec<Edge>) -> Drawing {
    let planes = clip.planes();
    let faces = clipped(clip, faces);
    let occluders: Vec<Occluder> = faces.iter().filter_map(Occluder::of).collect();
    let mut lines = Vec::new();
    for e in edges {
        let Some((a, b)) = clip_segment(e.a, e.b, &planes) else {
            continue;
        };
        for (pa, pb) in visible(a, b, &occluders) {
            lines.push(Line {
                a: [pa[0], pa[1]],
                b: [pb[0], pb[1]],
                kind: e.kind,
                object_id: e.object,
            });
        }
    }
    let lines = merge(lines);
    let mut d = Drawing {
        bbox: bbox(&lines),
        lines,
        texts: Vec::new(),
        fills: Vec::new(),
    };
    if clip.fills {
        d.fills = fills(&faces);
    }
    // Repère : u depuis le bord gauche du dessin.
    if clip.u.is_none() && !d.lines.is_empty() {
        let u0 = d.bbox[0];
        shift_u(&mut d, -u0);
        d.bbox = bbox(&d.lines);
    }
    d
}

pub(crate) fn shift_u(d: &mut Drawing, du: f64) {
    for l in &mut d.lines {
        l.a[0] += du;
        l.b[0] += du;
    }
    for t in &mut d.texts {
        t.at[0] += du;
    }
    for q in d.fills.iter_mut().flat_map(|f| &mut f.polygons).flatten() {
        q[0] += du;
    }
}

pub(crate) fn bbox(lines: &[Line]) -> [f64; 4] {
    let mut b = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for l in lines {
        for q in [l.a, l.b] {
            b[0] = b[0].min(q[0]);
            b[1] = b[1].min(q[1]);
            b[2] = b[2].max(q[0]);
            b[3] = b[3].max(q[1]);
        }
    }
    if b[0].is_finite() {
        b
    } else {
        [0.0; 4]
    }
}

/// Polygone coupé par un demi-espace (Sutherland-Hodgman).
fn clip_polygon(pts: &[P3], axis: usize, sign: f64, bound: f64) -> Vec<P3> {
    let inside = |q: &P3| sign * (q[axis] - bound) >= -1e-9;
    let mut out = Vec::with_capacity(pts.len() + 1);
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        let (ia, ib) = (inside(&a), inside(&b));
        if ia {
            out.push(a);
        }
        if ia != ib {
            let t = (bound - a[axis]) / (b[axis] - a[axis]);
            out.push(lerp(a, b, t));
        }
    }
    out
}

fn clip_segment(mut a: P3, mut b: P3, planes: &[(usize, f64, f64)]) -> Option<(P3, P3)> {
    for &(axis, sign, bound) in planes {
        let (fa, fb) = (sign * (a[axis] - bound), sign * (b[axis] - bound));
        if fa < -1e-9 && fb < -1e-9 {
            return None;
        }
        if fa < -1e-9 {
            a = lerp(a, b, fa / (fa - fb));
        } else if fb < -1e-9 {
            b = lerp(a, b, fa / (fa - fb));
        }
    }
    Some((a, b))
}

fn lerp(a: P3, b: P3, t: f64) -> P3 {
    [
        a[0] + t * (b[0] - a[0]),
        a[1] + t * (b[1] - a[1]),
        a[2] + t * (b[2] - a[2]),
    ]
}

/// Face prête pour le masquage : contour projeté (sens trigonométrique), plan de profondeur.
struct Occluder {
    ring: Vec<Point>,
    bbox: [f64; 4],
    /// Profondeur `= k[0] u + k[1] z + k[2]`.
    k: [f64; 3],
    min_depth: f64,
}

impl Occluder {
    fn of(f: &Face) -> Option<Self> {
        let mut ring: Vec<Point> = f.pts.iter().map(|q| [q[0], q[1]]).collect();
        let area = signed_area(&ring);
        if area.abs() < 1.0 {
            return None; // face vue de chant
        }
        if area < 0.0 {
            ring.reverse();
        }
        // Plan par les trois sommets qui donnent le plus grand triangle.
        let n = f.pts.len();
        let (mut best, mut tri) = (0.0, (0, 1, 2));
        for i in 0..n {
            for j in i + 1..n {
                for k in j + 1..n {
                    let a = tri_area(f.pts[i], f.pts[j], f.pts[k]).abs();
                    if a > best {
                        best = a;
                        tri = (i, j, k);
                    }
                }
            }
        }
        let (p0, p1, p2) = (f.pts[tri.0], f.pts[tri.1], f.pts[tri.2]);
        let det = (p1[0] - p0[0]) * (p2[1] - p0[1]) - (p2[0] - p0[0]) * (p1[1] - p0[1]);
        if det.abs() < 1e-9 {
            return None;
        }
        let (du1, dz1, dd1) = (p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]);
        let (du2, dz2, dd2) = (p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]);
        let ku = (dd1 * dz2 - dd2 * dz1) / det;
        let kz = (du1 * dd2 - du2 * dd1) / det;
        let k = [ku, kz, p0[2] - ku * p0[0] - kz * p0[1]];
        let mut bbox = [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ];
        for q in &ring {
            bbox[0] = bbox[0].min(q[0]);
            bbox[1] = bbox[1].min(q[1]);
            bbox[2] = bbox[2].max(q[0]);
            bbox[3] = bbox[3].max(q[1]);
        }
        let min_depth = f.pts.iter().map(|q| q[2]).fold(f64::INFINITY, f64::min);
        Some(Self {
            ring,
            bbox,
            k,
            min_depth,
        })
    }

    fn depth(&self, q: Point) -> f64 {
        self.k[0] * q[0] + self.k[1] * q[1] + self.k[2]
    }

    /// Partie de cette face qui passe devant `f`.
    fn front_of(&self, f: &Self) -> Option<Vec<Point>> {
        if self.bbox[0] >= f.bbox[2]
            || self.bbox[2] <= f.bbox[0]
            || self.bbox[1] >= f.bbox[3]
            || self.bbox[3] <= f.bbox[1]
        {
            return None;
        }
        let g = |q: Point| f.depth(q) - self.depth(q) - DEPTH_EPS;
        // Demi-plan où cette face est devant : Sutherland-Hodgman sur `g > 0`.
        let mut out = Vec::with_capacity(self.ring.len() + 1);
        let n = self.ring.len();
        for i in 0..n {
            let (a, b) = (self.ring[i], self.ring[(i + 1) % n]);
            let (ga, gb) = (g(a), g(b));
            if ga > 0.0 {
                out.push(a);
            }
            if (ga > 0.0) != (gb > 0.0) {
                let t = ga / (ga - gb);
                out.push([a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]);
            }
        }
        (out.len() >= 3 && signed_area(&out) > 1.0).then_some(out)
    }

    /// Intervalle de `t` où le segment `a → b` (projeté) est caché par cette face.
    fn hides(&self, a: P3, b: P3) -> Option<[f64; 2]> {
        let max_depth = a[2].max(b[2]);
        if self.min_depth >= max_depth - DEPTH_EPS {
            return None;
        }
        let (umin, umax) = (a[0].min(b[0]), a[0].max(b[0]));
        let (zmin, zmax) = (a[1].min(b[1]), a[1].max(b[1]));
        let m = -EDGE_EPS + 1e-6;
        if umax < self.bbox[0] - m
            || umin > self.bbox[2] + m
            || zmax < self.bbox[1] - m
            || zmin > self.bbox[3] + m
        {
            return None;
        }
        // Cyrus-Beck : intérieur strict de la face (marge EDGE_EPS).
        let (mut t0, mut t1) = (0.0f64, 1.0f64);
        let d = [b[0] - a[0], b[1] - a[1]];
        let n = self.ring.len();
        for i in 0..n {
            let (p, q) = (self.ring[i], self.ring[(i + 1) % n]);
            let e = [q[0] - p[0], q[1] - p[1]];
            let el = (e[0] * e[0] + e[1] * e[1]).sqrt();
            if el < 1e-12 {
                continue;
            }
            // Intérieur à gauche du côté : f(t) = cross(e, x(t) - p) / el - EDGE_EPS > 0.
            let f0 = (e[0] * (a[1] - p[1]) - e[1] * (a[0] - p[0])) / el - EDGE_EPS;
            let df = (e[0] * d[1] - e[1] * d[0]) / el;
            if df.abs() < 1e-12 {
                if f0 <= 0.0 {
                    return None;
                }
            } else {
                let t = -f0 / df;
                if df > 0.0 {
                    t0 = t0.max(t);
                } else {
                    t1 = t1.min(t);
                }
            }
            if t0 >= t1 {
                return None;
            }
        }
        // Caché où la face est devant l'arête : g(t) = prof_arête - prof_face - EPS > 0.
        let g = |t: f64| {
            let x = lerp(a, b, t);
            x[2] - self.depth([x[0], x[1]]) - DEPTH_EPS
        };
        let (g0, g1) = (g(t0), g(t1));
        match (g0 > 0.0, g1 > 0.0) {
            (true, true) => Some([t0, t1]),
            (false, false) => None,
            (true, false) => Some([t0, t0 + (t1 - t0) * g0 / (g0 - g1)]),
            (false, true) => Some([t0 + (t1 - t0) * g0 / (g0 - g1), t1]),
        }
    }
}

/// Morceaux visibles d'une arête.
fn visible(a: P3, b: P3, occluders: &[Occluder]) -> Vec<(P3, P3)> {
    let len = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
    if len < MIN_PIECE {
        return Vec::new(); // arête vue en bout
    }
    let mut hidden: Vec<[f64; 2]> = occluders.iter().filter_map(|o| o.hides(a, b)).collect();
    hidden.sort_by(|x, y| x[0].total_cmp(&y[0]));
    let mut out = Vec::new();
    let mut t = 0.0;
    for h in hidden {
        if h[0] > t {
            out.push([t, h[0]]);
        }
        t = t.max(h[1]);
    }
    if t < 1.0 {
        out.push([t, 1.0]);
    }
    out.into_iter()
        .filter(|[t0, t1]| (t1 - t0) * len >= MIN_PIECE)
        .map(|[t0, t1]| (lerp(a, b, t0), lerp(a, b, t1)))
        .collect()
}

/// Fusion des traits superposés (même droite, même nature) : un seul trait par portion.
pub(crate) fn merge(lines: Vec<Line>) -> Vec<Line> {
    struct Group {
        dir: Point,
        off: f64,
        kind: LineKind,
        spans: Vec<(f64, f64, Option<ProjectId>)>,
    }
    let mut groups: Vec<Group> = Vec::new();
    for l in lines {
        let d = [l.b[0] - l.a[0], l.b[1] - l.a[1]];
        let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
        if len < MIN_PIECE {
            continue;
        }
        let mut dir = [d[0] / len, d[1] / len];
        // Sens canonique : vers u croissant, ou vers le haut si vertical.
        if dir[0] < -1e-9 || (dir[0].abs() <= 1e-9 && dir[1] < 0.0) {
            dir = [-dir[0], -dir[1]];
        }
        let off = l.a[0] * dir[1] - l.a[1] * dir[0];
        let (s0, s1) = (dot(l.a, dir), dot(l.b, dir));
        let span = (s0.min(s1), s0.max(s1), l.object_id);
        match groups.iter_mut().find(|g| {
            g.kind == l.kind
                && (g.dir[0] - dir[0]).abs() < 1e-6
                && (g.dir[1] - dir[1]).abs() < 1e-6
                && (g.off - off).abs() < 0.05
        }) {
            Some(g) => g.spans.push(span),
            None => groups.push(Group {
                dir,
                off,
                kind: l.kind,
                spans: vec![span],
            }),
        }
    }
    let mut out = Vec::new();
    for mut g in groups {
        g.spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut cur: Option<(f64, f64, Option<ProjectId>)> = None;
        let point = |s: f64| {
            [
                g.dir[0] * s + g.dir[1] * g.off,
                g.dir[1] * s - g.dir[0] * g.off,
            ]
        };
        let flush = |c: (f64, f64, Option<ProjectId>), out: &mut Vec<Line>| {
            out.push(Line {
                a: point(c.0),
                b: point(c.1),
                kind: g.kind,
                object_id: c.2,
            });
        };
        for s in g.spans {
            cur = match cur {
                // Même objet et portions qui se touchent : une seule ligne.
                Some(c) if s.0 <= c.1 + 0.05 && s.2 == c.2 => Some((c.0, c.1.max(s.1), c.2)),
                // Objets différents : la portion déjà couverte n'est pas redessinée.
                Some(c) if s.1 <= c.1 + 0.05 => Some(c),
                Some(c) if s.0 <= c.1 + 0.05 => {
                    flush(c, &mut out);
                    Some((c.1, s.1, s.2))
                }
                Some(c) => {
                    flush(c, &mut out);
                    Some(s)
                }
                None => Some(s),
            };
        }
        if let Some(c) = cur {
            flush(c, &mut out);
        }
    }
    out
}

pub(crate) fn signed_area(ring: &[Point]) -> f64 {
    let n = ring.len();
    (0..n)
        .map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        / 2.0
}

fn tri_area(a: P3, b: P3, c: P3) -> f64 {
    ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])) / 2.0
}

pub(crate) fn contains(polygon: &[Point], p: Point) -> bool {
    let mut inside = false;
    let n = polygon.len();
    for i in 0..n {
        let (a, b) = (polygon[i], polygon[(i + n - 1) % n]);
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            inside = !inside;
        }
    }
    inside
}

/// Altitude d'un niveau en mètres, deux décimales, signée (`±0,00`, `+2,70`, `-2,50`).
pub fn altitude(mm: f64, lang: &str) -> String {
    let m = (mm / 10.0).round() / 100.0;
    let sign = if m.abs() < 0.005 {
        "±"
    } else if m > 0.0 {
        "+"
    } else {
        "-"
    };
    let s = format!("{sign}{:.2}", m.abs());
    if lang.starts_with("fr") {
        s.replace('.', ",")
    } else {
        s
    }
}

/// Longueur sur le papier, en mm, d'une longueur du dessin à l'échelle `1:scale` (REQ-05).
pub fn paper_mm(mm: f64, scale: u32) -> f64 {
    mm / f64::from(scale.max(1))
}
