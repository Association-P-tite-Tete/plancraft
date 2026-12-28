//! Caractéristiques thermiques des parois et menuiseries (S19.3) : `material.set_thermal`,
//! `opening.set_thermal`, `room.set_heated`, `thermal.restore`, `thermal.report`.
//!
//! Les données sont rangées à part dans `Project.thermal` (les types de murs et les ouvertures
//! ne changent pas) : conductivité λ ou résistance fournie R par matériau, Uw et Sw par
//! ouverture, état chauffé donné par pièce. Une pièce sans état donné suit son usage (garage,
//! cave, combles, véranda : non chauffés) ou, sans usage, son niveau (cave, sous-sol, combles).
//!
//! `thermal.report` parcourt chaque mur par pas de [`SAMPLE_STEP`] mm et regarde la pièce de
//! part et d'autre : une portion est déperditive quand un côté est chauffé et l'autre est
//! l'extérieur (aucune pièce) ou une pièce non chauffée. Là où un autre mur touche celui-ci, on
//! prend ce qui borde le mur juste à côté. Un mur accolé (contre-cloison, garage avec son propre
//! mur) est traversé, et la paroi découpée de face selon les murs qui y sont pleins. Le R de la portion est la somme des
//! couches du mur et des doublages qui la couvrent (épaisseur / λ, ou R fourni), plus les
//! résistances superficielles de `data/thermal/surface_resistances.json` (flux horizontal ; vers
//! un local non chauffé, la face opposée prend la résistance intérieure). Les planchers et les
//! toitures sont dans `thermal_floor.rs`.

use std::collections::BTreeMap;

use plancraft_geom::roof::WallRise;
use plancraft_geom::rooms::{overlap_area, region_area, Region};
use plancraft_geom::slabs::{area, difference, union};
use plancraft_geom::WallFrame;
use plancraft_model::{
    Level, LevelKind, MaterialThermal, OpeningKind, OpeningThermal, Project, ProjectId, Room,
    RoomState, RoomUsage, Thermal, ViewPhase, Wall, WallContact, WallSide, WallType,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::file::{Nothing, Warning};
use crate::project::Workspace;
use crate::room::{bordered, solids, BORDERED};
use crate::thermal_floor::{FloorKind, ReportFloor, RoofLight};
use crate::wall::invalid;
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

/// Pas d'échantillonnage le long d'un mur, en mm.
pub const SAMPLE_STEP: f64 = 100.0;
/// Recul au-delà de la face (et du doublage) pour chercher la pièce voisine, en mm.
const PROBE: f64 = 50.0;
/// Vide le plus large entre deux murs accolés, en mm : au-delà, c'est une pièce ou l'extérieur. En
/// deçà, c'est une lame d'air, même si le tracé en a fait une pièce de quelques centimètres.
const CAVITY: f64 = 300.0;
/// Jeu en dessous duquel deux murs se touchent, en mm.
const CONTACT: f64 = 1.0;
/// Cosinus de l'angle au-delà duquel un mur est en travers, pas accolé (30°).
const PARALLEL: f64 = 0.866;
/// Part d'une fenêtre de toit, en plan, au-dessus d'une pièce chauffée pour qu'elle l'éclaire.
const LIT_SHARE: f64 = 1.0 / 3.0;
/// Bornes d'une conductivité (W/(m·K)), d'une résistance (m²·K/W) et d'un Uw (W/(m²·K)) : au-delà,
/// c'est une faute de frappe ou d'unité.
const LAMBDA: (f64, f64) = (0.001, 500.0);
const RESISTANCE: (f64, f64) = (0.001, 100.0);
const UW: (f64, f64) = (0.05, 20.0);
/// Conductivité la plus forte d'un matériau de la famille des isolants (35 pour 0,035).
const INSULATION_LAMBDA_MAX: f64 = 1.0;

// --- Résistances superficielles --------------------------------------------------------------

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct SurfacePair {
    pub rsi: f64,
    pub rse: f64,
}

#[derive(Deserialize)]
struct SurfaceSource {
    status: String,
}

#[derive(Deserialize)]
struct SurfaceFile {
    source: SurfaceSource,
    directions: BTreeMap<String, SurfacePair>,
}

fn surface_file() -> &'static SurfaceFile {
    static FILE: std::sync::OnceLock<SurfaceFile> = std::sync::OnceLock::new();
    FILE.get_or_init(|| {
        serde_json::from_str(include_str!(
            "../../../data/thermal/surface_resistances.json"
        ))
        .expect("résistances superficielles fournies valides")
    })
}

/// Résistances superficielles d'une direction de flux (`horizontal`, `upward`, `downward`).
pub fn surface(direction: &str) -> SurfacePair {
    *surface_file()
        .directions
        .get(direction)
        .expect("direction de flux fournie")
}

// --- Pièces chauffées ------------------------------------------------------------------------

/// Usage non chauffé par défaut.
fn unheated_usage(u: Option<RoomUsage>) -> bool {
    matches!(
        u,
        Some(RoomUsage::Garage | RoomUsage::Cellar | RoomUsage::Attic | RoomUsage::Veranda)
    )
}

/// État chauffé d'une pièce du niveau `level` : celui donné par `room.set_heated`, sinon celui de
/// son usage, sinon celui de son niveau (cave, sous-sol et combles sans usage : non chauffés).
pub fn is_heated(p: &Project, level: &Level, room: &Room) -> bool {
    p.thermal
        .heated_rooms
        .get(&room.id)
        .copied()
        .unwrap_or_else(|| match room.usage {
            Some(_) => !unheated_usage(room.usage),
            None => !matches!(
                level.kind,
                LevelKind::Cellar | LevelKind::Basement | LevelKind::Attic
            ),
        })
}

/// Pièces `created` par une commande dans une ancienne pièce coupée en deux : elles gardent l'état
/// donné par `room.set_heated` ; un état venu de l'usage passe par l'usage, pour qu'un autre usage
/// choisi ensuite le change (garage aménagé). Renvoie l'étape d'annulation des états donnés ;
/// l'usage revient avec les pièces du niveau.
pub(crate) fn inherit(
    doc: &str,
    old: &Project,
    p: &mut Project,
    created: &[ProjectId],
) -> Option<Inverse> {
    let mut given = Vec::new();
    let mut usages = Vec::new();
    for level in &p.levels {
        let Some(prev) = old.levels.iter().find(|l| l.id == level.id) else {
            continue;
        };
        for room in level.rooms.iter().filter(|r| created.contains(&r.id)) {
            let parent = prev
                .rooms
                .iter()
                .map(|r| (overlap_area(&room.polygon, &r.polygon), r))
                .max_by(|a, b| a.0.total_cmp(&b.0))
                .filter(|(a, _)| *a > region_area(&room.polygon) / 2.0);
            let Some((_, parent)) = parent else {
                continue;
            };
            if is_heated(old, prev, parent) == is_heated(p, level, room) {
                continue;
            }
            match old.thermal.heated_rooms.get(&parent.id) {
                Some(heated) => given.push((room.id, *heated)),
                None => usages.push((room.id, parent.usage)),
            }
        }
    }
    for room in p.levels.iter_mut().flat_map(|l| &mut l.rooms) {
        if let Some((_, u)) = usages.iter().find(|(id, _)| *id == room.id) {
            room.usage = *u;
        }
    }
    if given.is_empty() {
        return None;
    }
    let before = p.thermal.clone();
    p.thermal.heated_rooms.extend(given);
    Some(restore(doc.to_owned(), before))
}

// --- Calcul des parois -----------------------------------------------------------------------

/// Écart au-delà duquel deux épaisseurs de couche diffèrent, en mm.
const SAME_THICKNESS: f64 = 0.5;

/// Couche d'une paroi : matériau et épaisseur en mm (matériau absent pour un mur sans type).
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Layer {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub material_id: Option<String>,
    pub thickness_mm: f64,
    /// Résistance de la couche en m²·K/W ; absente sans λ ni R.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r_m2k_w: Option<f64>,
}

pub(crate) fn layer(p: &Project, material: Option<&str>, thickness: f64) -> Layer {
    let r = material
        .and_then(|m| p.thermal.materials.get(m))
        .and_then(|t| {
            // Une résistance donnée pour une épaisseur ne vaut que pour elle.
            let fits = |e: f64| (e - thickness).abs() < SAME_THICKNESS;
            t.r_m2k_w
                .filter(|_| t.r_thickness_mm.is_none_or(fits))
                .or_else(|| t.lambda_w_mk.map(|l| thickness / 1000.0 / l))
        });
    Layer {
        material_id: material.map(str::to_owned),
        thickness_mm: thickness,
        r_m2k_w: r,
    }
}

/// Couches du mur au point `t` de son tracé, de l'extérieur (face droite) vers l'intérieur
/// (face gauche), doublages compris.
pub fn layers_at(p: &Project, w: &Wall, t: f64) -> Vec<Layer> {
    let covers = |l: &plancraft_model::Lining| {
        l.from.unwrap_or(0.0) <= t + 1e-9 && t <= l.to.unwrap_or(w.length()) + 1e-9
    };
    let mut out = Vec::new();
    // Doublages de la face droite, de l'extérieur vers le mur : plaque, isolant, lame d'air.
    for l in w
        .linings
        .iter()
        .filter(|l| l.side == WallSide::Right && covers(l))
    {
        for (m, e) in l.layers().into_iter().rev() {
            out.push(layer(p, Some(m), e));
        }
    }
    for b in w.bands(&p.wall_types) {
        out.push(layer(p, b.material_id.as_deref(), b.hi - b.lo));
    }
    for l in w
        .linings
        .iter()
        .filter(|l| l.side == WallSide::Left && covers(l))
    {
        for (m, e) in l.layers() {
            out.push(layer(p, Some(m), e));
        }
    }
    out
}

/// Somme des résistances des couches ; `None` si une couche n'a ni λ ni R (REQ-07).
pub fn layers_r(layers: &[Layer]) -> Option<f64> {
    layers.iter().map(|l| l.r_m2k_w).sum()
}

/// Résistance de la paroi d'un type de mur (REQ-02), sans résistances superficielles.
pub fn walltype_r(p: &Project, ty: &WallType) -> Option<f64> {
    ty.layers
        .iter()
        .map(|l| layer(p, Some(&l.material_id), l.thickness).r_m2k_w)
        .sum()
}

pub(crate) fn lining_depth(w: &Wall, side: WallSide, t: f64) -> f64 {
    w.linings
        .iter()
        .filter(|l| {
            l.side == side
                && l.from.unwrap_or(0.0) <= t + 1e-9
                && t <= l.to.unwrap_or(w.length()) + 1e-9
        })
        .map(|l| l.thickness())
        .sum()
}

pub(crate) fn room_at(level: &Level, q: [f64; 2]) -> Option<&Room> {
    level
        .rooms
        .iter()
        .find(|r| plancraft_geom::ceiling::contains(&r.polygon, q))
}

/// Ce qui borde une paroi déperditive du côté froid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Boundary {
    /// Aucune pièce : extérieur.
    Exterior,
    /// Pièce non chauffée, ou bâtiment voisin que `wall.update` dit non chauffé.
    Unheated,
    /// Bâtiment voisin que `wall.update` dit chauffé (mur mitoyen) : aucune perte, U absent.
    HeatedBuilding,
    /// Terre, dite par `wall.update` (mur enterré) : R des couches seul, U absent.
    Ground,
}

impl Boundary {
    /// La résistance superficielle du côté froid et U ont un sens.
    fn has_u(self) -> bool {
        matches!(self, Self::Exterior | Self::Unheated)
    }
}

/// Ce que l'utilisateur dit d'une face sans pièce : le mur le plus froid qui en dit quelque chose.
fn told(w: &Wall, crossed: &[Crossed<'_>]) -> Option<Boundary> {
    let behind = crossed.iter().rev().map(|c| c.wall.contact);
    behind
        .chain(std::iter::once(w.contact))
        .find_map(|c| match c {
            WallContact::OpenAir => None,
            WallContact::HeatedBuilding => Some(Boundary::HeatedBuilding),
            WallContact::UnheatedBuilding => Some(Boundary::Unheated),
            WallContact::Ground => Some(Boundary::Ground),
        })
}

#[derive(Debug, Clone, PartialEq)]
struct Key {
    /// Face du côté chauffé.
    side: WallSide,
    room: ProjectId,
    boundary: Boundary,
    other: Option<ProjectId>,
    /// Couches : un doublage partiel coupe la portion.
    layers: Vec<Layer>,
    /// Murs accolés traversés avant le côté froid.
    behind: Vec<ProjectId>,
    /// Rien ne dit ce qui borde la face froide : elle est comptée, sans résistance.
    unknown: bool,
}

/// Ce qu'on trouve au-delà d'une face du mur.
#[derive(Clone, Copy)]
enum Beyond<'a> {
    Room(&'a Room),
    /// Aucune pièce.
    Outside,
    /// Un mur en travers, qui touche celui-ci : il cache ce qui borde la face.
    Hidden,
}

/// Mur accolé, traversé en `t` de son tracé après une lame d'air de `gap` mm.
#[derive(Clone, Copy)]
struct Crossed<'a> {
    wall: &'a Wall,
    t: f64,
    gap: f64,
    /// Même sens de tracé que le mur de départ.
    same: bool,
}

/// Vue depuis une face : les murs accolés traversés, du plus proche au plus loin, puis ce qui
/// borde le dernier.
#[derive(Clone)]
struct Look<'a> {
    crossed: Vec<Crossed<'a>>,
    end: Beyond<'a>,
}

/// Murs d'un niveau et leurs repères.
struct Around<'a> {
    p: &'a Project,
    level: &'a Level,
    walls: Vec<(&'a Wall, WallFrame)>,
    /// Emprise de tous les murs.
    solids: Vec<Region>,
    /// Murs prolongés jusqu'à une lucarne pendante (S15.6).
    rises: Vec<WallRise>,
}

impl Around<'_> {
    /// Position d'un point le long du mur `w`, en mm.
    fn along(&self, w: &Wall, q: [f64; 2]) -> Option<f64> {
        let (_, g) = self.walls.iter().find(|(v, _)| v.id == w.id)?;
        Some((q[0] - g.origin[0]) * g.d[0] + (q[1] - g.origin[1]) * g.d[1])
    }

    /// Surface d'une baie dans la hauteur du mur à son droit, en mm².
    fn hole_mm2(&self, w: &Wall, o: &plancraft_model::Opening) -> f64 {
        let top = crate::wall_roof::height_over(self.level.elevation, w, &self.rises, o.span());
        crate::takeoff::opening_area(o, top) * 1e6
    }

    /// Face du mur en `[t, z]`, pour les murs qui ne sont pas de simples rectangles : contour de la
    /// toiture qu'il suit (S03.10), prolongement jusqu'à une lucarne pendante.
    fn outline(&self, w: &Wall) -> Option<Region> {
        let ring = crate::wall_roof::outline(self.p, self.level, w);
        let up: Vec<Region> = self
            .rises
            .iter()
            .filter(|r| r.wall_id == w.id)
            .map(|r| {
                let z = self.level.elevation;
                vec![r.outline.iter().map(|q| [q[0], q[1] - z]).collect()]
            })
            .collect();
        if ring.is_none() && up.is_empty() {
            return None;
        }
        let (l, h) = (w.length(), w.height);
        let own = ring.unwrap_or_else(|| vec![[0.0, 0.0], [l, 0.0], [l, h], [0.0, h]]);
        Some(union(&[vec![vec![own]], up].concat()))
    }
}

fn look<'a>(x: &Around<'a>, w: &Wall, f: &WallFrame, t: f64, side: WallSide) -> Look<'a> {
    let (face, sign) = match side {
        WallSide::Left => (f.hi + lining_depth(w, side, t), 1.0),
        WallSide::Right => (f.lo - lining_depth(w, side, t), -1.0),
    };
    let dir = [f.n[0] * sign, f.n[1] * sign];
    let start = f.at(t, face);
    let ahead = |s: f64| [start[0] + dir[0] * s, start[1] + dir[1] * s];
    // Murs à peu près parallèles coupés par la visée : entrée et sortie, en mm depuis la face.
    let mut walls: Vec<(f64, f64, Crossed<'a>)> = Vec::new();
    for (v, g) in x.walls.iter().filter(|(v, _)| v.id != w.id) {
        let along = dir[0] * g.n[0] + dir[1] * g.n[1];
        if along.abs() < PARALLEL {
            continue;
        }
        let q = [start[0] - g.origin[0], start[1] - g.origin[1]];
        let off = q[0] * g.n[0] + q[1] * g.n[1];
        let at = |o: f64| (o - off) / along;
        let t_at = |s: f64| (q[0] + dir[0] * s) * g.d[0] + (q[1] + dir[1] * s) * g.d[1];
        let tv = t_at(at((g.lo + g.hi) / 2.0));
        if tv < 0.0 || tv > v.length() {
            continue;
        }
        let a = at(g.lo - lining_depth(v, WallSide::Right, tv));
        let b = at(g.hi + lining_depth(v, WallSide::Left, tv));
        let c = Crossed {
            wall: v,
            t: tv,
            gap: 0.0,
            same: along * sign > 0.0,
        };
        walls.push((a.min(b), a.max(b), c));
    }
    walls.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut crossed = Vec::new();
    let mut from = 0.0;
    for (enter, leave, mut c) in walls {
        if leave <= from + CONTACT {
            continue;
        }
        let gap = enter - from;
        if gap > CAVITY {
            break;
        }
        c.gap = gap.max(0.0);
        crossed.push(c);
        from = leave;
    }
    let q = ahead(from + PROBE);
    let solid = |s: &Region| plancraft_geom::ceiling::contains(s, q);
    let end = match room_at(x.level, q) {
        Some(r) => Beyond::Room(r),
        None if x.solids.iter().any(solid) => Beyond::Hidden,
        None => Beyond::Outside,
    };
    Look { crossed, end }
}

/// Ce qui borde une face cachée au pas `i` : ce qu'on voit au pas le plus proche.
fn nearest<'b, 'a>(seen: &'b [Look<'a>], i: usize) -> &'b Look<'a> {
    (0..seen.len())
        .flat_map(|d| [i.checked_sub(d), Some(i + d)])
        .flatten()
        .filter_map(|j| seen.get(j))
        .find(|x| !matches!(x.end, Beyond::Hidden))
        .unwrap_or(&seen[i])
}

/// Couches de la portion en `t`, murs accolés et lames d'air compris, de la face droite vers la
/// face gauche ; `side` : face chauffée.
fn stack(p: &Project, w: &Wall, t: f64, side: WallSide, crossed: &[Crossed<'_>]) -> Vec<Layer> {
    // Du chaud vers le froid.
    let mut out = layers_at(p, w, t);
    if side == WallSide::Left {
        out.reverse();
    }
    for c in crossed {
        if c.gap > CONTACT {
            out.push(layer(p, Some("air"), round2(c.gap)));
        }
        let mut more = layers_at(p, c.wall, c.t);
        if (side == WallSide::Left) == c.same {
            more.reverse();
        }
        out.extend(more);
    }
    if side == WallSide::Left {
        out.reverse();
    }
    out
}

/// Classement du mur à chaque pas ; `None` là où il n'est pas déperditif. La face chauffée doit
/// être visible : derrière une cloison ou un mur accolé, il n'y a pas de surface intérieure, et
/// c'est le mur de devant qui porte la paroi entière.
fn classify<'a>(
    x: &Around<'a>,
    w: &Wall,
    f: &WallFrame,
    at: &[f64],
) -> Vec<Option<(Key, Vec<Crossed<'a>>)>> {
    let see =
        |side: WallSide| -> Vec<Look<'_>> { at.iter().map(|t| look(x, w, f, *t, side)).collect() };
    let (left, right) = (see(WallSide::Left), see(WallSide::Right));
    let warm = |l: &Look<'_>| match l.end {
        Beyond::Room(r) if l.crossed.is_empty() && is_heated(x.p, x.level, r) => Some(r.id),
        _ => None,
    };
    (0..at.len())
        .map(|i| {
            let (side, room, cold) = match (warm(&left[i]), warm(&right[i])) {
                (Some(r), None) => (WallSide::Left, r, nearest(&right, i)),
                (None, Some(r)) => (WallSide::Right, r, nearest(&left, i)),
                _ => return None,
            };
            let given = told(w, &cold.crossed);
            let (boundary, other) = match cold.end {
                Beyond::Room(r) if is_heated(x.p, x.level, r) => return None,
                Beyond::Room(r) => (Boundary::Unheated, Some(r.id)),
                Beyond::Outside | Beyond::Hidden => (given.unwrap_or(Boundary::Exterior), None),
            };
            let key = Key {
                side,
                room,
                boundary,
                other,
                layers: stack(x.p, w, at[i], side, &cold.crossed),
                behind: cold.crossed.iter().map(|c| c.wall.id).collect(),
                unknown: matches!(cold.end, Beyond::Hidden) && given.is_none(),
            };
            Some((key, cold.crossed.clone()))
        })
        .collect()
}

/// Partie d'une paroi à plusieurs murs où les mêmes murs sont pleins.
struct Part<'a> {
    /// Murs pleins, du chaud vers le froid.
    walls: Vec<Crossed<'a>>,
    /// Étendue le long du mur de devant, en mm.
    from: f64,
    to: f64,
    area_mm2: f64,
}

/// Menuiserie d'une paroi à plusieurs murs, avec sa surface visible du côté froid et celle qu'un
/// mur plus froid cache.
struct Pane<'a> {
    wall: &'a Wall,
    opening: &'a plancraft_model::Opening,
    seen_mm2: f64,
    hidden_mm2: f64,
}

/// En dessous, une chute entre contours n'est pas une partie de paroi, en mm².
const SCRAP: f64 = 1_000.0;
/// Plus haut que tout mur, en mm.
const HIGH: f64 = 1e6;

/// Paroi du mur `w` et des murs accolés `crossed` entre `t0` et `t1`, découpée de face : chaque
/// partie garde les murs qui y sont pleins (un mur plus bas ou percé laisse les autres), et la
/// surface totale est celle du plus haut. Une menuiserie compte si aucun mur plus froid ne la
/// cache ; une ouverture libre, là où aucun mur n'est plein.
fn compose<'a>(
    x: &Around<'a>,
    w: &'a Wall,
    f: &WallFrame,
    crossed: &[Crossed<'a>],
    (t0, t1): (f64, f64),
) -> (Vec<Part<'a>>, Vec<Pane<'a>>) {
    let rect = |a: f64, b: f64, z0: f64, z1: f64| -> Region {
        let (a, b) = (a.max(t0), b.min(t1));
        if b - a <= 0.0 || z1 - z0 <= 0.0 {
            return Vec::new();
        }
        vec![vec![[a, z0], [b, z0], [b, z1], [a, z1]]]
    };
    let own = Crossed {
        wall: w,
        t: (t0 + t1) / 2.0,
        gap: 0.0,
        same: true,
    };
    let all: Vec<Crossed<'a>> = std::iter::once(own)
        .chain(crossed.iter().copied())
        .collect();
    let mut taken: Region = Vec::new();
    let mut parts: Vec<(Vec<Crossed<'a>>, Region)> = Vec::new();
    let mut panes = Vec::new();
    // Du plus froid au plus chaud.
    for c in all.iter().rev() {
        let v = c.wall;
        let Some((_, g)) = x.walls.iter().find(|(y, _)| y.id == v.id) else {
            continue;
        };
        let on = |t: f64| {
            let q = g.at(t, (g.lo + g.hi) / 2.0);
            (q[0] - f.origin[0]) * f.d[0] + (q[1] - f.origin[1]) * f.d[1]
        };
        let body = match x.outline(v) {
            Some(rings) => {
                let on_w = |r: &Vec<[f64; 2]>| r.iter().map(|q| [on(q[0]), q[1]]).collect();
                let rings: Region = rings.iter().map(on_w).collect();
                let whole = rect(t0, t1, -HIGH, HIGH);
                difference(&rings, &difference(&rings, &whole))
            }
            None => rect(t0, t1, 0.0, v.height),
        };
        let mut holes: Vec<Region> = Vec::new();
        let mut glazed: Vec<Region> = Vec::new();
        for o in &v.openings {
            let (a, b) = (on(o.offset), on(o.offset + o.width));
            let sill = o.sill.max(0.0);
            // Rectangle de même surface qu'une baie cintrée.
            let top = sill + x.hole_mm2(v, o) / (b - a).abs().max(1.0);
            let hole = rect(a.min(b), a.max(b), sill, top);
            if hole.is_empty() {
                continue;
            }
            if !o.kind.is_free() {
                let seen = area(&difference(&hole, &taken));
                panes.push(Pane {
                    wall: v,
                    opening: o,
                    seen_mm2: seen,
                    hidden_mm2: area(&hole) - seen,
                });
                glazed.push(hole.clone());
            }
            holes.push(hole);
        }
        let solid = difference(&body, &union(&holes));
        let mut next: Vec<(Vec<Crossed<'a>>, Region)> = Vec::new();
        for (set, r) in parts {
            let bare = difference(&r, &solid);
            let both = difference(&r, &bare);
            if area(&bare) > SCRAP {
                next.push((set.clone(), bare));
            }
            if area(&both) > SCRAP {
                let mut set = set;
                set.insert(0, *c);
                next.push((set, both));
            }
        }
        let new = difference(&solid, &taken);
        if area(&new) > SCRAP {
            next.push((vec![*c], new));
        }
        parts = next;
        glazed.push(solid);
        glazed.push(taken);
        taken = union(&glazed);
    }
    let parts = parts
        .into_iter()
        .map(|(walls, r)| {
            let ts = || r.iter().flatten().map(|q| q[0]);
            Part {
                walls,
                from: ts().fold(f64::MAX, f64::min),
                to: ts().fold(f64::MIN, f64::max),
                area_mm2: area(&r),
            }
        })
        .collect();
    (parts, panes)
}

/// Orientation d'une direction en plan : azimut en degrés depuis le nord, sens horaire (nord en
/// haut du plan sans direction du nord donnée).
pub fn azimuth(p: &Project, dir: [f64; 2]) -> f64 {
    let a = dir[0].atan2(dir[1]).to_degrees();
    let north = p.site.north_deg.unwrap_or(0.0);
    let v = (a - north).rem_euclid(360.0);
    let v = (v * 10.0).round() / 10.0;
    if v >= 360.0 {
        0.0
    } else {
        v
    }
}

pub(crate) fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

// --- thermal.report --------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReportInput {
    /// Document visé.
    pub doc: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
}

/// Portion de mur déperditive (REQ-06).
#[derive(Debug, Serialize, JsonSchema)]
pub struct ReportWall {
    pub wall_id: ProjectId,
    pub level_id: ProjectId,
    /// Face du mur côté chauffé.
    pub side: WallSide,
    /// Pièce chauffée.
    pub room_id: ProjectId,
    /// Pièce non chauffée de l'autre côté.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub other_room_id: Option<ProjectId>,
    pub boundary: Boundary,
    /// Murs accolés derrière celui-ci, jusqu'au côté froid (contre-cloison ou garage dessiné avec
    /// son propre mur) : leurs couches et leurs baies comptent dans cette portion.
    pub behind_wall_ids: Vec<ProjectId>,
    /// Portion le long du tracé, en mm depuis le départ du mur.
    pub from: f64,
    pub to: f64,
    /// Surface nette (baies déduites), en mm².
    pub area_mm2: f64,
    /// Couches, de l'extérieur vers l'intérieur du mur (face droite vers face gauche), murs accolés
    /// et lame d'air entre eux compris.
    pub layers: Vec<Layer>,
    /// Somme des résistances des couches, m²·K/W (absente si une donnée manque).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r_layers_m2k_w: Option<f64>,
    /// Résistance totale, résistances superficielles comprises ; absente, comme U, contre un
    /// bâtiment chauffé ou la terre.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r_m2k_w: Option<f64>,
    /// Coefficient de transmission U = 1 / R, W/(m²·K).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub u_w_m2k: Option<f64>,
    /// Azimut de la face froide (du chauffé vers le froid), degrés depuis le nord, sens horaire.
    pub orientation_deg: f64,
    /// Une couche n'a ni λ ni R (REQ-07), ou un mur en travers cache tout le côté froid.
    pub thermal_data_missing: bool,
}

/// Menuiserie d'une paroi déperditive (REQ-04).
#[derive(Debug, Serialize, JsonSchema)]
pub struct ReportWindow {
    /// Ouverture d'un mur ou fenêtre de toit.
    pub opening_id: ProjectId,
    /// Mur percé ; absent pour une fenêtre de toit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wall_id: Option<ProjectId>,
    /// Toiture percée, pour une fenêtre de toit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub roof_id: Option<ProjectId>,
    /// Type d'ouverture ; absent pour une fenêtre de toit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<OpeningKind>,
    pub level_id: ProjectId,
    /// Pièce chauffée.
    pub room_id: ProjectId,
    pub area_mm2: f64,
    pub boundary: Boundary,
    pub orientation_deg: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uw: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sw: Option<f64>,
    /// Uw absent.
    pub thermal_data_missing: bool,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ReportOutput {
    pub walls: Vec<ReportWall>,
    pub windows: Vec<ReportWindow>,
    /// Planchers et toitures, par pièce chauffée.
    pub floors: Vec<ReportFloor>,
    /// Pièces et leur état chauffé.
    pub rooms: Vec<ReportRoom>,
    /// Toujours `thermal_indicative` (hors ponts thermiques), `thermal_surface_unverified` tant que
    /// les résistances superficielles fournies ne sont pas vérifiées ; `thermal_data_missing` (paroi
    /// ou menuiserie sans donnée), `thermal_resistance_thickness` (une résistance donnée sans
    /// épaisseur sert à plusieurs épaisseurs du même matériau), `thermal_room_open` (pièce que des
    /// démolitions ouvrent, ou dont presque tous les murs ont disparu : comptée comme l'extérieur), `thermal_room_unclosed` (pièce
    /// déjà ouverte dans le dessin : comptée avec son dernier contour), `thermal_ceilings_overlap` (deux faux plafonds isolés d'un
    /// niveau se recouvrent : un seul isolant y est compté).
    pub warnings: Vec<Warning>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ReportRoom {
    pub room_id: ProjectId,
    pub level_id: ProjectId,
    pub heated: bool,
}

pub(crate) fn warning(code: &str, params: &[(&str, String)]) -> Warning {
    Warning {
        code: code.into(),
        message_key: format!("warning-{}", code.replace('_', "-")),
        params: params
            .iter()
            .map(|(k, v)| ((*k).to_owned(), Value::String(v.clone())))
            .collect(),
    }
}

fn missing(key: &str, id: ProjectId) -> Warning {
    warning("thermal_data_missing", &[(key, id.to_string())])
}

/// Matériaux dont la résistance, donnée sans épaisseur, sert à des couches d'épaisseurs
/// différentes.
fn shared_resistances<'a>(p: &Project, layers: impl Iterator<Item = &'a Layer>) -> Vec<Warning> {
    let mut seen: BTreeMap<&str, (f64, f64)> = BTreeMap::new();
    for l in layers {
        let Some(m) = l.material_id.as_deref() else {
            continue;
        };
        let given = p.thermal.materials.get(m);
        if given.is_some_and(|t| t.r_m2k_w.is_some() && t.r_thickness_mm.is_none()) {
            let e = seen.entry(m).or_insert((l.thickness_mm, l.thickness_mm));
            *e = (e.0.min(l.thickness_mm), e.1.max(l.thickness_mm));
        }
    }
    seen.into_iter()
        .filter(|(_, (a, b))| b - a >= SAME_THICKNESS)
        .map(|(m, _)| {
            let name = crate::description::material_name(p, m);
            let params = [("material_id", m.to_owned()), ("name", name)];
            warning("thermal_resistance_thickness", &params)
        })
        .collect()
}

pub struct ThermalReport;
impl CommandInfo for ThermalReport {
    type Input = ReportInput;
    type Output = ReportOutput;
    const NAME: &'static str = "thermal.report";
    const SUMMARY_KEY: &'static str = "thermal-report-summary";
    const EXAMPLES: &'static [crate::Example] = &[crate::Example {
        input: r#"{"doc": "doc-1"}"#,
        output: r#"{"walls": [], "windows": [], "floors": [], "rooms": [], "warnings": [{"code": "thermal_indicative", "message_key": "warning-thermal-indicative", "params": {}}, {"code": "thermal_surface_unverified", "message_key": "warning-thermal-surface-unverified", "params": {}}]}"#,
    }];
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}

/// Surface de la face entre `t0` et `t1` le long du mur, en mm² : son contour quand il n'est pas un
/// rectangle, sinon la hauteur du mur.
fn strip_area(outline: Option<&Region>, w: &Wall, t0: f64, t1: f64) -> f64 {
    let Some(rings) = outline else {
        return (t1 - t0) * w.height;
    };
    let strip = vec![vec![[t0, -HIGH], [t1, -HIGH], [t1, HIGH], [t0, HIGH]]];
    area(rings) - area(&difference(rings, &strip))
}

/// Projet dans son état projeté, sans les pièces qui n'y existent plus, et les avertissements sur
/// les pièces ouvertes, avec leur niveau.
pub(crate) fn projected(p: &Project) -> (Project, Vec<(ProjectId, Warning)>) {
    let mut project = crate::phase::visible_project(p, Some(ViewPhase::Project)).into_owned();
    // Une pièce que les démolitions ouvrent, ou dont le tour a presque disparu (extension démolie ou
    // effacée), est dehors. Celle qui était déjà ouverte dans le dessin (mur manquant, jeu dans le
    // tracé, niveau importé sans murs) compte encore.
    let mut open: Vec<(ProjectId, Warning)> = Vec::new();
    for (level, before) in project.levels.iter_mut().zip(&p.levels) {
        if level.rooms.iter().all(|r| r.state == RoomState::Closed) {
            continue;
        }
        let solids = solids(level, &p.wall_types);
        let kept = |r: &Room| {
            let mut old = before.rooms.iter();
            old.any(|x| x.id == r.id && x.state == RoomState::NotClosed)
                && (before.walls.is_empty() || bordered(r, &solids) >= BORDERED)
        };
        level.rooms.retain(|r| {
            if r.state == RoomState::Closed {
                return true;
            }
            let kept = kept(r);
            let code = match kept {
                false => "thermal_room_open",
                true => "thermal_room_unclosed",
            };
            let params = [("room_id", r.id.to_string()), ("name", r.name.clone())];
            open.push((level.id, warning(code, &params)));
            kept
        });
    }
    (project, open)
}

/// Rapport thermique d'un projet (REQ-06, REQ-07), dans son état projeté : un mur, une baie ou un
/// doublage démoli ne compte pas (E16).
pub fn report(p: &Project, level_id: Option<ProjectId>) -> ReportOutput {
    let (project, open) = projected(p);
    let p = &project;
    let sp = surface("horizontal");
    let mut walls = Vec::new();
    let mut windows = Vec::new();
    let mut floors = Vec::new();
    let mut rooms = Vec::new();
    let mut warnings = vec![warning("thermal_indicative", &[])];
    if surface_file().source.status != "verified" {
        warnings.push(warning("thermal_surface_unverified", &[]));
    }
    let shown = |l: ProjectId| level_id.is_none_or(|id| id == l);
    warnings.extend(open.into_iter().filter(|(l, _)| shown(*l)).map(|x| x.1));
    let lights = crate::thermal_floor::roof_lights(p);
    // Fenêtre de toit → pièce chauffée qu'elle éclaire le plus, avec la surface en plan.
    let mut lit: BTreeMap<usize, (f64, &RoofLight, ProjectId, ProjectId)> = BTreeMap::new();
    // Fenêtre de toit, pièce chauffée et surface en plan déduite de sa toiture.
    let mut pierced: Vec<(usize, ProjectId, f64)> = Vec::new();
    for level in p
        .levels
        .iter()
        .filter(|l| level_id.is_none_or(|id| id == l.id))
    {
        rooms.extend(level.rooms.iter().map(|r| ReportRoom {
            room_id: r.id,
            level_id: level.id,
            heated: is_heated(p, level, r),
        }));
        if crate::thermal_floor::ceilings_overlap(level) {
            let params = [("level", level.name.clone())];
            warnings.push(warning("thermal_ceilings_overlap", &params));
        }
        let found = crate::thermal_floor::floors(p, level, &lights);
        for (light, room, a) in found.lights {
            pierced.push((light.rank, room, a));
            let e = lit.entry(light.rank).or_insert((a, light, level.id, room));
            if a > e.0 {
                *e = (a, light, level.id, room);
            }
        }
        for f in found.floors {
            if f.thermal_data_missing {
                let w = match (f.slab_id, f.roof_id, f.ceiling_id) {
                    (Some(id), ..) => missing("slab_id", id),
                    (None, Some(id), _) => missing("roof_id", id),
                    (None, None, Some(id)) => missing("ceiling_id", id),
                    (None, None, None) => missing("room_id", f.room_id),
                };
                if !warnings.iter().any(|x: &Warning| x.params == w.params) {
                    warnings.push(w);
                }
            }
            floors.push(f);
        }
        let solids = solids(level, &p.wall_types);
        let around = Around {
            p,
            level,
            walls: level
                .walls
                .iter()
                .filter(|w| w.length() > 0.0)
                .map(|w| (w, WallFrame::of(w, &p.wall_types)))
                .collect(),
            solids,
            rises: plancraft_geom::roof::level_rises(p, level),
        };
        // Menuiserie → part vue dans la portion qui en porte le plus : une seule ligne, même
        // derrière plusieurs murs accolés.
        let mut joinery: Vec<(f64, ReportWindow)> = Vec::new();
        for w in &level.walls {
            let len = w.length();
            if len <= 0.0 {
                continue;
            }
            let f = WallFrame::of(w, &p.wall_types);
            let ring = around.outline(w);
            let n = (len / SAMPLE_STEP - 1e-6).ceil().max(1.0) as usize;
            let step = len / n as f64;
            // Portions consécutives de même classement.
            let mut runs: Vec<(usize, usize, Key, Vec<Crossed<'_>>)> = Vec::new();
            let at: Vec<f64> = (0..n).map(|i| (i as f64 + 0.5) * step).collect();
            for (i, k) in classify(&around, w, &f, &at).into_iter().enumerate() {
                let Some((k, crossed)) = k else {
                    continue;
                };
                match runs.last_mut() {
                    Some((_, end, last, _)) if *end == i && *last == k => *end = i + 1,
                    _ => runs.push((i, i + 1, k, crossed)),
                }
            }
            for (a, b, k, crossed) in runs {
                let (t0, t1) = (a as f64 * step, b as f64 * step);
                // Normale vers le côté froid.
                let out = match k.side {
                    WallSide::Left => [-f.n[0], -f.n[1]],
                    WallSide::Right => f.n,
                };
                let orientation = azimuth(p, out);
                let rse = match k.boundary {
                    Boundary::Unheated => sp.rsi,
                    _ => sp.rse,
                };
                // Sans pièce derrière, une menuiserie donne sur l'air, même dans un mur dit
                // mitoyen ou enterré.
                let beside = match k.other {
                    Some(_) => k.boundary,
                    None => Boundary::Exterior,
                };
                let line = |id: ProjectId,
                            side,
                            behind,
                            (from, to): (f64, f64),
                            layers: Vec<Layer>,
                            area| {
                    let r_layers = layers_r(&layers).filter(|_| !k.unknown);
                    let r_total = r_layers
                        .filter(|_| k.boundary.has_u())
                        .map(|r| r + sp.rsi + rse);
                    ReportWall {
                        wall_id: id,
                        level_id: level.id,
                        side,
                        room_id: k.room,
                        other_room_id: k.other,
                        boundary: k.boundary,
                        behind_wall_ids: behind,
                        from: round2(from),
                        to: round2(to),
                        area_mm2: f64::max(area, 0.0).round(),
                        layers,
                        r_layers_m2k_w: r_layers.map(round2),
                        r_m2k_w: r_total.map(round2),
                        u_w_m2k: r_total.map(|r| round2(1.0 / r)),
                        orientation_deg: orientation,
                        thermal_data_missing: r_layers.is_none()
                            && k.boundary != Boundary::HeatedBuilding,
                    }
                };
                let mut panes = Vec::new();
                if crossed.is_empty() {
                    let mut holes = 0.0;
                    for o in &w.openings {
                        let width = (o.offset + o.width).min(t1) - o.offset.max(t0);
                        let seen = around.hole_mm2(w, o) * width.max(0.0) / o.width;
                        holes += seen;
                        if !o.kind.is_free() {
                            panes.push(Pane {
                                wall: w,
                                opening: o,
                                seen_mm2: seen,
                                hidden_mm2: 0.0,
                            });
                        }
                    }
                    let net = strip_area(ring.as_ref(), w, t0, t1) - holes;
                    walls.push(line(
                        w.id,
                        k.side,
                        Vec::new(),
                        (t0, t1),
                        k.layers.clone(),
                        net,
                    ));
                } else {
                    let (parts, seen) = compose(&around, w, &f, &crossed, (t0, t1));
                    panes = seen;
                    for part in parts {
                        // Le mur plein le plus proche de la pièce porte la ligne.
                        let (front, rest) = (part.walls[0], &part.walls[1..]);
                        let side = match (k.side, front.same) {
                            (side, true) => side,
                            (WallSide::Left, false) => WallSide::Right,
                            (WallSide::Right, false) => WallSide::Left,
                        };
                        let rest: Vec<Crossed<'_>> = rest
                            .iter()
                            .map(|c| Crossed {
                                same: c.same == front.same,
                                ..*c
                            })
                            .collect();
                        let on = |t: f64| around.along(front.wall, f.at(t, 0.0)).unwrap_or(t);
                        let (from, to) = (on(part.from), on(part.to));
                        let at = if front.wall.id == w.id {
                            (a as f64 + 0.5) * step
                        } else {
                            front.t
                        };
                        walls.push(line(
                            front.wall.id,
                            side,
                            rest.iter().map(|c| c.wall.id).collect(),
                            (from.min(to), from.max(to)),
                            stack(p, front.wall, at, side, &rest),
                            part.area_mm2,
                        ));
                    }
                }
                // Une ouverture libre (S03.6) n'a pas de menuiserie : un simple trou.
                for pane in panes {
                    let o = pane.opening;
                    if pane.seen_mm2 <= SCRAP {
                        if let Some(x) = joinery.iter_mut().find(|x| x.1.opening_id == o.id) {
                            x.1.area_mm2 -= pane.hidden_mm2;
                        }
                        continue;
                    }
                    let t = p.thermal.openings.get(&o.id).cloned().unwrap_or_default();
                    let mut line = ReportWindow {
                        opening_id: o.id,
                        wall_id: Some(pane.wall.id),
                        roof_id: None,
                        kind: Some(o.kind),
                        level_id: level.id,
                        room_id: k.room,
                        area_mm2: around.hole_mm2(pane.wall, o) - pane.hidden_mm2,
                        boundary: beside,
                        orientation_deg: orientation,
                        uw: t.uw,
                        sw: t.sw,
                        thermal_data_missing: t.uw.is_none(),
                    };
                    match joinery.iter_mut().find(|(_, l)| l.opening_id == o.id) {
                        Some(best) => {
                            let area = best.1.area_mm2 - pane.hidden_mm2;
                            if pane.seen_mm2 > best.0 {
                                *best = (pane.seen_mm2, line);
                            }
                            best.1.area_mm2 = area;
                        }
                        None => {
                            line.area_mm2 = line.area_mm2.max(0.0);
                            joinery.push((pane.seen_mm2, line));
                        }
                    }
                }
            }
        }
        for w in walls
            .iter()
            .filter(|w| w.level_id == level.id && w.thermal_data_missing)
        {
            warnings.push(missing("wall_id", w.wall_id));
        }
        for (_, mut line) in joinery {
            line.area_mm2 = line.area_mm2.max(0.0).round();
            if line.thermal_data_missing {
                warnings.push(missing("opening_id", line.opening_id));
            }
            windows.push(line);
        }
    }
    // Une ligne par pièce : les fenêtres d'un groupe qui l'éclairent s'y additionnent (S15.9).
    let mut roof_lines: Vec<ReportWindow> = Vec::new();
    for (_, (a, light, level_id, room_id)) in lit {
        // Le reste donne sur des combles ou une pièce non chauffée : sans ligne de menuiserie, sa
        // surface revient à la toiture.
        if a < light.plan_area() * LIT_SHARE {
            for (_, room, a) in pierced.iter().filter(|x| x.0 == light.rank) {
                let roof = floors
                    .iter_mut()
                    .find(|f| f.room_id == *room && f.kind == FloorKind::Roof);
                if let Some(f) = roof {
                    f.area_mm2 += a.round();
                }
            }
            continue;
        }
        let same = |l: &ReportWindow| l.opening_id == light.id;
        if let Some(l) = roof_lines
            .iter_mut()
            .find(|l| same(l) && l.room_id == room_id)
        {
            l.area_mm2 += light.area_mm2;
            continue;
        }
        let t = p
            .thermal
            .openings
            .get(&light.id)
            .cloned()
            .unwrap_or_default();
        if t.uw.is_none() && !roof_lines.iter().any(same) {
            warnings.push(missing("opening_id", light.id));
        }
        roof_lines.push(ReportWindow {
            opening_id: light.id,
            wall_id: None,
            roof_id: Some(light.roof_id),
            kind: None,
            level_id,
            room_id,
            area_mm2: light.area_mm2,
            boundary: Boundary::Exterior,
            orientation_deg: azimuth(p, light.down),
            uw: t.uw,
            sw: t.sw,
            thermal_data_missing: t.uw.is_none(),
        });
    }
    windows.extend(roof_lines.into_iter().map(|mut l| {
        l.area_mm2 = l.area_mm2.round();
        l
    }));
    let layers = walls
        .iter()
        .flat_map(|w: &ReportWall| &w.layers)
        .chain(floors.iter().flat_map(|f: &ReportFloor| &f.layers));
    warnings.extend(shared_resistances(p, layers));
    ReportOutput {
        walls,
        windows,
        floors,
        rooms,
        warnings,
    }
}

impl Query<Workspace> for ThermalReport {
    fn run(&self, input: ReportInput, ws: &Workspace) -> Result<ReportOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        Ok(report(p, input.level_id))
    }
}

// --- Annulation commune ----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé.
    pub doc: String,
    /// Données thermiques du projet, telles quelles.
    pub thermal: Thermal,
}

pub struct ThermalRestore;
impl CommandInfo for ThermalRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "thermal.restore";
    const SUMMARY_KEY: &'static str = "thermal-restore-summary";
    const EXAMPLES: &'static [crate::Example] = &[crate::Example {
        input: r#"{"doc": "doc-1", "thermal": {}}"#,
        output: r#"{}"#,
    }];
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}

pub(crate) fn restore(doc: String, before: Thermal) -> Inverse {
    Inverse::new(
        ThermalRestore::NAME,
        RestoreInput {
            doc,
            thermal: before,
        },
    )
}

impl Mutation<Workspace> for ThermalRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let before = std::mem::replace(&mut p.thermal, input.thermal);
        Ok(Done {
            output: Nothing {},
            inverse: restore(input.doc, before),
        })
    }
}

fn within(
    command: &str,
    v: Option<f64>,
    (min, max): (f64, f64),
    path: &str,
) -> Result<(), CommandError> {
    if v.is_some_and(|v| !(min..=max).contains(&v)) {
        return Err(invalid(command, path));
    }
    Ok(())
}

// --- material.set_thermal --------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetMaterialInput {
    /// Document visé.
    pub doc: String,
    /// Matériau de la bibliothèque ou du projet.
    pub material_id: String,
    /// Conductivité λ en W/(m·K), de 0,001 à 500 (1 au plus pour un isolant) ; absente : gardée ; `null` : effacée.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::template::present"
    )]
    #[schemars(with = "Option<f64>", range(min = 0.001, max = 500.0))]
    pub lambda_w_mk: Option<Option<f64>>,
    /// Résistance fournie en m²·K/W ; prime sur λ. Absente : gardée ; `null` : effacée.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::template::present"
    )]
    #[schemars(with = "Option<f64>", range(min = 0.001, max = 100.0))]
    pub r_m2k_w: Option<Option<f64>>,
    /// Épaisseur, en mm, pour laquelle la résistance est donnée : une couche d'une autre épaisseur
    /// prend λ, sinon la donnée manque. Absente : gardée ; `null` : la résistance vaut pour toute
    /// épaisseur (bloc, lame d'air).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::template::present"
    )]
    #[schemars(with = "Option<f64>", extend("exclusiveMinimum" = 0))]
    pub r_thickness_mm: Option<Option<f64>>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SetMaterialOutput {
    pub material_id: String,
}

/// λ le plus grand qu'accepte `material.set_thermal` : plus petit pour un isolant.
pub fn lambda_max(p: &Project, material_id: &str) -> f64 {
    let own = p.materials.iter().find(|m| m.id == material_id);
    let family = own
        .map(|m| &m.family)
        .or(crate::walltype::material(material_id).map(|m| &m.family));
    match family {
        Some(f) if f == "insulation" => INSULATION_LAMBDA_MAX,
        _ => LAMBDA.1,
    }
}

pub struct MaterialSetThermal;
impl CommandInfo for MaterialSetThermal {
    type Input = SetMaterialInput;
    type Output = SetMaterialOutput;
    const NAME: &'static str = "material.set_thermal";
    const SUMMARY_KEY: &'static str = "material-set-thermal-summary";
    const EXAMPLES: &'static [crate::Example] = &[crate::Example {
        input: r#"{"doc": "doc-1", "material_id": "mineral_wool", "lambda_w_mk": 0.035}"#,
        output: r#"{"material_id": "mineral_wool"}"#,
    }];
    const ERRORS: &'static [&'static str] = &["doc_not_found", "invalid_input"];
}

impl Mutation<Workspace> for MaterialSetThermal {
    fn run(
        &self,
        input: SetMaterialInput,
        ws: &mut Workspace,
    ) -> Result<Done<SetMaterialOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let own = p.materials.iter().find(|m| m.id == input.material_id);
        let library = crate::walltype::material(&input.material_id);
        if own.is_none() && library.is_none() {
            return Err(invalid(Self::NAME, "/material_id"));
        }
        let max = lambda_max(p, &input.material_id);
        within(
            Self::NAME,
            input.lambda_w_mk.flatten(),
            (LAMBDA.0, max),
            "/lambda_w_mk",
        )?;
        within(Self::NAME, input.r_m2k_w.flatten(), RESISTANCE, "/r_m2k_w")?;
        if input
            .r_thickness_mm
            .flatten()
            .is_some_and(|e| !(e > 0.0 && e.is_finite()))
        {
            return Err(invalid(Self::NAME, "/r_thickness_mm"));
        }
        let before = p.thermal.clone();
        let old = p
            .thermal
            .materials
            .get(&input.material_id)
            .cloned()
            .unwrap_or_default();
        let entry = MaterialThermal {
            lambda_w_mk: input.lambda_w_mk.unwrap_or(old.lambda_w_mk),
            r_m2k_w: input.r_m2k_w.unwrap_or(old.r_m2k_w),
            r_thickness_mm: input.r_thickness_mm.unwrap_or(old.r_thickness_mm),
        };
        if entry == MaterialThermal::default() {
            p.thermal.materials.remove(&input.material_id);
        } else {
            p.thermal.materials.insert(input.material_id.clone(), entry);
        }
        Ok(Done {
            output: SetMaterialOutput {
                material_id: input.material_id,
            },
            inverse: restore(input.doc, before),
        })
    }
}

// --- opening.set_thermal ---------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetOpeningInput {
    /// Document visé.
    pub doc: String,
    /// Fenêtres, portes-fenêtres, portes et fenêtres de toit ; une ouverture libre n'a pas de menuiserie.
    #[schemars(length(min = 1))]
    pub opening_ids: Vec<ProjectId>,
    /// Uw en W/(m²·K), de 0,05 à 20 ; absent : gardé ; `null` : effacé.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::template::present"
    )]
    #[schemars(with = "Option<f64>", range(min = 0.05, max = 20.0))]
    pub uw: Option<Option<f64>>,
    /// Sw, de 0 à 1 ; absent : gardé ; `null` : effacé.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::template::present"
    )]
    #[schemars(with = "Option<f64>", range(min = 0.0, max = 1.0))]
    pub sw: Option<Option<f64>>,
}

pub struct OpeningSetThermal;
impl CommandInfo for OpeningSetThermal {
    type Input = SetOpeningInput;
    type Output = Nothing;
    const NAME: &'static str = "opening.set_thermal";
    const SUMMARY_KEY: &'static str = "opening-set-thermal-summary";
    const EXAMPLES: &'static [crate::Example] = &[crate::Example {
        input: r#"{"doc": "doc-1", "opening_ids": ["01a24f84-4c00-7000-8000-000000000008"], "uw": 1.3, "sw": 0.4}"#,
        output: r#"{}"#,
    }];
    const ERRORS: &'static [&'static str] =
        &["doc_not_found", "opening_not_found", "invalid_input"];
}

impl Mutation<Workspace> for OpeningSetThermal {
    fn run(
        &self,
        input: SetOpeningInput,
        ws: &mut Workspace,
    ) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        if input.opening_ids.is_empty() {
            return Err(invalid(Self::NAME, "/opening_ids"));
        }
        within(Self::NAME, input.uw.flatten(), UW, "/uw")?;
        if input
            .sw
            .flatten()
            .is_some_and(|s| !(0.0..=1.0).contains(&s))
        {
            return Err(invalid(Self::NAME, "/sw"));
        }
        for (i, id) in input.opening_ids.iter().enumerate() {
            let roof = p.levels.iter().flat_map(|l| &l.roofs);
            if roof.flat_map(|r| &r.windows).any(|w| w.id == *id) {
                continue;
            }
            let found = p
                .levels
                .iter()
                .flat_map(|l| &l.walls)
                .flat_map(|w| &w.openings)
                .find(|o| o.id == *id);
            match found {
                None => {
                    return Err(CommandError::new("opening_not_found")
                        .param("opening_id", id.to_string())
                        .at(format!("/opening_ids/{i}")))
                }
                Some(o) if o.kind.is_free() => {
                    return Err(invalid(Self::NAME, &format!("/opening_ids/{i}")))
                }
                Some(_) => {}
            }
        }
        let before = p.thermal.clone();
        for id in &input.opening_ids {
            let e = p.thermal.openings.entry(*id).or_default();
            e.uw = input.uw.unwrap_or(e.uw);
            e.sw = input.sw.unwrap_or(e.sw);
            if *e == OpeningThermal::default() {
                p.thermal.openings.remove(id);
            }
        }
        Ok(Done {
            output: Nothing {},
            inverse: restore(input.doc, before),
        })
    }
}

// --- room.set_heated -------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetHeatedInput {
    /// Document visé.
    pub doc: String,
    #[schemars(length(min = 1))]
    pub room_ids: Vec<ProjectId>,
    pub heated: bool,
}

pub struct RoomSetHeated;
impl CommandInfo for RoomSetHeated {
    type Input = SetHeatedInput;
    type Output = Nothing;
    const NAME: &'static str = "room.set_heated";
    const SUMMARY_KEY: &'static str = "room-set-heated-summary";
    const EXAMPLES: &'static [crate::Example] = &[crate::Example {
        input: r#"{"doc": "doc-1", "room_ids": ["eb8855fc-0dac-88ed-b9a8-6c27f9cbecb8"], "heated": false}"#,
        output: r#"{}"#,
    }];
    const ERRORS: &'static [&'static str] = &["doc_not_found", "room_not_found", "invalid_input"];
}

impl Mutation<Workspace> for RoomSetHeated {
    fn run(
        &self,
        input: SetHeatedInput,
        ws: &mut Workspace,
    ) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        if input.room_ids.is_empty() {
            return Err(invalid(Self::NAME, "/room_ids"));
        }
        for (i, id) in input.room_ids.iter().enumerate() {
            if !p.levels.iter().flat_map(|l| &l.rooms).any(|r| r.id == *id) {
                return Err(CommandError::new("room_not_found")
                    .param("room_id", id.to_string())
                    .at(format!("/room_ids/{i}")));
            }
        }
        let before = p.thermal.clone();
        for id in &input.room_ids {
            p.thermal.heated_rooms.insert(*id, input.heated);
        }
        Ok(Done {
            output: Nothing {},
            inverse: restore(input.doc, before),
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(MaterialSetThermal)?;
    reg.register_mutation(OpeningSetThermal)?;
    reg.register_mutation(RoomSetHeated)?;
    reg.register_mutation(ThermalRestore)?;
    reg.register_query(ThermalReport)
}
