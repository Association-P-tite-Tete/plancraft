//! Toitures simples (S15.4) : `roof.generate`, `roof.update`, `roof.delete`, `roof.restore`,
//! `roof.list` ; toitures par pans (S15.1) : `roof.edge.set`, `roof.plane.update`,
//! `dormer.create`, `dormer.update`, `dormer.delete`, `roof_window.place`, `roof_window.delete` ;
//! toiture en vue plan (S15.5) : `roof.pick`, `roof.handles`.
//!
//! Une toiture à deux ou quatre pans couvre le contour extérieur des murs d'un niveau. Seuls ses
//! paramètres sont enregistrés (forme, pente, direction du faîtage, débords, épaisseur, hauteur
//! de base) ; pans, faîtage et pignons sont recalculés depuis les murs à chaque lecture
//! ([`plancraft_geom::roof`]) : quand un mur extérieur bouge, la toiture suit en gardant ses
//! paramètres (REQ-11), et la hauteur des murs pignons n'est jamais écrite dans les murs
//! (REQ-07) : supprimer la toiture les rend à leur hauteur.
//!
//! `roof.list` donne aussi les plans de plafond rampant dérivés de la sous-face, à passer tels
//! quels à `ceiling.set` (REQ-10, S04.4).
//!
//! Côtés et pans (S15.1) : les côtés du contour se numérotent depuis le sommet le plus bas puis
//! le plus à gauche, dans le sens trigonométrique ; le pan `plane_id` est celui que porte le côté
//! de même numéro. Le premier réglage par côté (`roof.edge.set`, `roof.plane.update`) fait suivre
//! à la toiture le vrai contour des murs (plan en L ou en T), chaque côté gardant son type par
//! défaut.
//!
//! Ces numéros changent quand la maison tourne : si tous les murs sous une toiture bougent d'un bloc,
//! réglages par côté, faîtage, lucarnes et fenêtres de toit sont remis au même endroit de la maison
//! ([`follow_walls`]).

use plancraft_geom::building;
use plancraft_geom::roof::{compute, default_edges, HiddenOpening, RoofError, RoofGeometry};
use plancraft_geom::roof_skeleton::ArcKind;
use plancraft_geom::transform::Transform;
use plancraft_geom::Point;
use plancraft_model::{
    CeilingPlane, Dormer, DormerKind, DormerPlacement, Level, Opening, OpeningKind, PedimentShape,
    Project, ProjectId, Recess, RecessBay, Roof, RoofEdge, RoofEdgeKind, RoofFall, RoofShape,
    RoofWindow, RoofWindowGrid, RoofWindowOperation, RoomState, Wall, WallCategory, WallSide,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::command::Example;
use crate::file::Nothing;
use crate::project::Workspace;
use crate::wall::{invalid, level_not_found};
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

/// Pente par défaut, en degrés.
pub const DEFAULT_PITCH_DEG: f64 = 35.0;
/// Pente par défaut d'un toit à une pente, en degrés (choix du projet) : à 35, il monterait trop.
pub const DEFAULT_SHED_PITCH_DEG: f64 = 15.0;
/// Débord d'égout par défaut, en mm.
pub const DEFAULT_EAVE: f64 = 400.0;
/// Débord de rive par défaut, en mm.
pub const DEFAULT_VERGE: f64 = 200.0;
/// Épaisseur de complexe par défaut, en mm.
pub const DEFAULT_THICKNESS: f64 = 250.0;
/// Écart de départ entre les fenêtres de toit d'un groupe, en mm.
const WINDOW_GAP: f64 = 100.0;
/// Plus grand écart admis, en mm.
const MAX_GAP: f64 = 10_000.0;
/// Fenêtres de toit d'un groupe, au plus, par rang et par colonne.
const MAX_WINDOWS: u32 = 10;
/// Plus grand angle d'ouverture dessiné d'une fenêtre de toit, en degrés.
const MAX_OPEN_DEG: f64 = 45.0;
/// Pente admise, en degrés.
const PITCH_RANGE: std::ops::RangeInclusive<f64> = 1.0..=80.0;

pub(crate) fn roof_not_found(id: ProjectId) -> CommandError {
    CommandError::new("roof_not_found")
        .param("roof_id", id.to_string())
        .at("/roof_id")
}

/// Aucun toit dans le projet (S24.23).
pub(crate) fn no_roof(path: &str) -> CommandError {
    CommandError::new("roof_not_found")
        .param("roof_id", "none")
        .at(path)
}

fn no_exterior_walls(level: ProjectId) -> CommandError {
    CommandError::new("no_exterior_walls").param("level_id", level.to_string())
}

pub(crate) fn find(p: &Project, id: ProjectId) -> Option<(usize, usize)> {
    p.levels
        .iter()
        .enumerate()
        .find_map(|(li, l)| l.roofs.iter().position(|r| r.id == id).map(|ri| (li, ri)))
}

/// Pente en degrés depuis l'une ou l'autre forme ; les deux à la fois sont refusées.
fn pitch_of(
    command: &str,
    deg: Option<f64>,
    pct: Option<f64>,
) -> Result<Option<f64>, CommandError> {
    match (deg, pct) {
        (Some(_), Some(_)) => Err(invalid(command, "/pitch_pct")),
        (Some(d), None) => Ok(Some(d)),
        (None, Some(p)) => Ok(Some((p / 100.0).atan().to_degrees())),
        (None, None) => Ok(None),
    }
}

fn check(command: &str, r: &Roof) -> Result<(), CommandError> {
    let bad = |path: &str| Err(invalid(command, path));
    if !PITCH_RANGE.contains(&r.pitch_deg) {
        return bad("/pitch_deg");
    }
    if !(r.eave_overhang >= 0.0 && r.eave_overhang.is_finite()) {
        return bad("/eave_overhang");
    }
    if !(r.verge_overhang >= 0.0 && r.verge_overhang.is_finite()) {
        return bad("/verge_overhang");
    }
    if !(r.thickness >= 1.0 && r.thickness.is_finite()) {
        return bad("/thickness");
    }
    if r.base_height.is_some_and(|h| !(h > 0.0 && h.is_finite())) {
        return bad("/base_height");
    }
    if r.ridge_direction_deg.is_some_and(|d| !d.is_finite()) {
        return bad("/ridge_direction_deg");
    }
    Ok(())
}

pub(crate) fn geometry(p: &Project, level: &Level, r: &Roof) -> Result<RoofGeometry, CommandError> {
    compute(p, level, r).map_err(|e| match e {
        RoofError::NoExteriorWalls => no_exterior_walls(level.id),
    })
}

/// Avertissements d'une toiture calculée : `roof_simplified` si elle est posée sur le rectangle
/// englobant (S15.4/REQ-08), avec `roof_sides_ignored` si elle avait des réglages par côté ;
/// lucarnes et fenêtres écartées (hors de leur pan après un changement des murs ou des pans) ;
/// `dormer_wall_missing` : lucarne pendante dessinée sans mur de façade sous elle ;
/// `roof_overlap` si une toiture plus ancienne du niveau couvre le même bâtiment (#654),
/// `roof_building_open` si ses murs ne se referment pas, `roof_small_part` si les murs accolés
/// entourent, une fois refermés, bien plus que le bâtiment couvert, `roof_walls_uncovered` si un bâtiment
/// fermé du niveau n'est sous aucune toiture (#726) ;
/// `terrace_below_level` si une terrasse descend derrière un mur plus haut qu'une personne.
///
/// Toit d'annexe (S15.15) : `roof_hides_opening` s'il passe devant une ouverture de la maison,
/// `roof_drains_to_house` si son eau arrive contre elle.
fn warnings(p: &Project, level: &Level, g: &RoofGeometry, r: &Roof) -> Vec<String> {
    let mut w: Vec<String> = Vec::new();
    let covered = building::covered(p, level, r);
    let own = &covered.walls;
    let mut older = level.roofs.iter().take_while(|o| o.id != r.id);
    if older.any(|o| {
        // Un toit d'annexe et celui de la maison partagent des murs, pas leur surface.
        if !r.rooms.is_empty() || !o.rooms.is_empty() {
            return compute(p, level, o).is_ok_and(|x| shares_plan(&x, g));
        }
        let walls = building::covered(p, level, o).walls;
        walls.iter().any(|x| own.contains(x))
    }) {
        w.push("roof_overlap".into());
    }
    if g.open {
        w.push("roof_building_open".into());
    }
    if !r.walls.is_empty() && building::small_part(p, level, &covered) {
        w.push("roof_small_part".into());
    }
    // Un seul avis par niveau, sur sa toiture la plus récente.
    let rest: Vec<&Roof> = level.roofs.iter().filter(|o| o.id != r.id).collect();
    if level.roofs.last().is_none_or(|o| o.id == r.id) || rest.len() == level.roofs.len() {
        let ring = |g: &RoofGeometry| g.outline.iter().map(|e| e.a).collect::<Vec<Point>>();
        let mut outlines = vec![ring(g)];
        let others = rest.iter().filter_map(|o| compute(p, level, o).ok());
        outlines.extend(others.map(|g| ring(&g)));
        let all: Vec<&Roof> = rest.into_iter().chain([r]).collect();
        if building::uncovered(p, level, &all, &outlines) {
            w.push("roof_walls_uncovered".into());
        }
    }
    if g.simplified {
        if !g.open {
            w.push("roof_simplified".into());
        }
        if !r.edges.is_empty() {
            w.push("roof_sides_ignored".into());
        }
    }
    if g.dormers.len() < r.dormers.len() {
        w.push("dormer_out_of_plane".into());
    }
    if g.dormers.iter().any(|d| d.cramped) {
        w.push("dormer_panels_too_thick".into());
    }
    if g.dormers.iter().any(|d| d.dimmed && !d.cramped) {
        w.push("dormer_window_reduced".into());
    }
    let shown = |id| g.windows.iter().any(|x| x.id == id);
    if !r.windows.iter().all(|x| shown(x.id)) {
        w.push("opening_out_of_plane".into());
    }
    if !crate::roof_check::without_wall(p, level, g, r).is_empty() {
        w.push("dormer_wall_missing".into());
    }
    if !g.hidden_openings(p, level).is_empty() {
        w.push("roof_hides_opening".into());
    }
    if g.drains_to_house() {
        w.push("roof_drains_to_house".into());
    }
    let drawn = |d: &&Dormer| g.dormers.iter().any(|x| x.id == d.id);
    let mut terraces = r.dormers.iter().filter(drawn);
    if terraces.any(|d| {
        d.recess.as_ref().is_some_and(|t| {
            let sunk = level.elevation + t.floor + DEEP_TERRACE;
            let walls = plancraft_geom::roof::outer_walls(p, level, &g.outline);
            let mut front = walls.iter().filter(|x| x.edge == d.plane as usize);
            front.any(|x| x.top >= sunk)
        })
    }) {
        w.push("terrace_below_level".into());
    }
    w
}

/// Surface commune, en mm², à partir de laquelle deux toits se recouvrent.
const SHARED_PLAN: f64 = 1e5;

/// Vrai si les murs que couvrent deux toits entourent une surface commune.
fn shares_plan(a: &RoofGeometry, b: &RoofGeometry) -> bool {
    let region = |g: &RoofGeometry| {
        let ring: Vec<Point> = g.outline.iter().map(|e| e.a).collect();
        plancraft_geom::slabs::ring_region(&ring)
    };
    let both = plancraft_geom::slabs::intersection(&region(a), &region(b));
    plancraft_geom::slabs::area(&both) > SHARED_PLAN
}

/// Mur de façade au-dessus du sol d'une terrasse à partir duquel elle est au plancher d'un étage
/// plein, et non sous les combles, en mm (choix du projet, sans valeur réglementaire).
const DEEP_TERRACE: f64 = 1800.0;

/// Ouverture cachée, avec de quoi la reconnaître : son niveau et sa taille.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HiddenBay {
    #[serde(flatten)]
    pub opening: HiddenOpening,
    pub level_name: String,
    pub width_mm: f64,
    pub height_mm: f64,
}

/// Toiture dont le dessin s'écarte des réglages, à signaler dans l'interface.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RoofNotice {
    pub roof_id: ProjectId,
    pub level_name: String,
    /// Mêmes codes que `computed.warnings` de `roof.list`, ou `roof_walls_missing` si les murs du
    /// bâtiment couvert sont supprimés ; jamais vide.
    pub warnings: Vec<String>,
    /// Ouvertures de la maison que cache ce toit d'annexe.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hidden_openings: Vec<HiddenBay>,
    /// Vrai si le toit est juste et que l'avis n'est qu'un conseil (chéneau à prévoir) : rien à
    /// corriger.
    pub advice: bool,
}

/// Toitures du projet qui ont un avertissement, du premier niveau au dernier.
pub fn notices(p: &Project) -> Vec<RoofNotice> {
    let named = |x: HiddenOpening| {
        let l = p.levels.iter().find(|l| l.id == x.level_id)?;
        let w = l.walls.iter().find(|w| w.id == x.wall_id)?;
        let o = w.openings.iter().find(|o| o.id == x.opening_id)?;
        Some(HiddenBay {
            opening: x,
            level_name: l.name.clone(),
            width_mm: o.width,
            height_mm: o.height,
        })
    };
    let roofs = p
        .levels
        .iter()
        .flat_map(|l| l.roofs.iter().map(move |r| (l, r)));
    roofs
        .filter_map(|(l, r)| {
            let (warnings, hidden_openings) = match compute(p, l, r) {
                Ok(g) => (warnings(p, l, &g, r), g.hidden_openings(p, l)),
                Err(_) if building::lost(l, r) => (vec!["roof_walls_missing".into()], Vec::new()),
                // Les pièces de l'annexe ne se touchent plus.
                Err(_) if !r.rooms.is_empty() => (vec!["roof_rooms_apart".into()], Vec::new()),
                Err(_) => return None,
            };
            (!warnings.is_empty()).then(|| RoofNotice {
                advice: warnings.iter().all(|w| w == "roof_drains_to_house"),
                roof_id: r.id,
                level_name: l.name.clone(),
                warnings,
                hidden_openings: hidden_openings.into_iter().filter_map(named).collect(),
            })
        })
        .collect()
}

pub(crate) fn restore_inverse(doc: String, level: &Level) -> Inverse {
    Inverse::new(
        RoofRestore::NAME,
        RestoreInput {
            doc,
            level_id: level.id,
            roofs: level.roofs.clone(),
            walls: Vec::new(),
        },
    )
}

/// Comme [`restore_inverse`], avec les ouvertures des murs `walls` (baies des lucarnes pendantes).
fn restore_with_walls(doc: String, level: &Level, walls: &[ProjectId]) -> Inverse {
    Inverse::new(
        RoofRestore::NAME,
        RestoreInput {
            doc,
            level_id: level.id,
            roofs: level.roofs.clone(),
            walls: openings_of(level, walls),
        },
    )
}

/// Ouvertures des murs `walls` du niveau.
fn openings_of(level: &Level, walls: &[ProjectId]) -> Vec<WallOpenings> {
    level
        .walls
        .iter()
        .filter(|w| walls.contains(&w.id))
        .map(|w| WallOpenings {
            wall_id: w.id,
            openings: w.openings.clone(),
        })
        .collect()
}

/// Murs du niveau qui portent la baie d'une des lucarnes `dormers`.
fn bay_walls<'a>(level: &Level, dormers: impl Iterator<Item = &'a Dormer>) -> Vec<ProjectId> {
    let bays: Vec<ProjectId> = dormers.filter_map(|d| d.opening_id).collect();
    level
        .walls
        .iter()
        .filter(|w| w.openings.iter().any(|o| bays.contains(&o.id)))
        .map(|w| w.id)
        .collect()
}

/// Retire du niveau les baies créées avec les lucarnes `dormers` (S15.6/REQ-08).
fn remove_bays(level: &mut Level, dormers: &[Dormer]) {
    for w in &mut level.walls {
        w.openings
            .retain(|o| !dormers.iter().any(|d| d.opening_id == Some(o.id)));
    }
}

/// Mur qui porte l'ouverture `id`, et abscisse du milieu de celle-ci.
fn bay_wall(level: &Level, id: ProjectId) -> Option<(&plancraft_model::Wall, f64)> {
    level.walls.iter().find_map(|w| {
        let o = w.openings.iter().find(|o| o.id == id)?;
        Some((w, o.offset + o.width / 2.0))
    })
}

/// Écart, en mm, admis entre deux murs pour dire que la maison a bougé d'un bloc : les murs tournés
/// sont arrondis au centième.
const RIGID_TOLERANCE: f64 = 0.1;
/// Écart, en mm, entre un côté de toiture transporté et le côté du nouveau contour.
const SIDE_TOLERANCE: f64 = 5.0;

/// Côté du contour `after` où arrive chaque côté du contour `before` ; `None` si les deux contours
/// ne se correspondent pas.
fn sides_after(before: &[Point], after: &[Point], t: &Transform) -> Option<Vec<usize>> {
    let n = before.len();
    let middle = |ring: &[Point], k: usize| {
        let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
        [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]
    };
    if after.len() != n {
        return None;
    }
    let to: Vec<usize> = (0..n)
        .filter_map(|k| {
            let q = t.point(middle(before, k));
            let gap = |j: usize| {
                let m = middle(after, j);
                (m[0] - q[0]).hypot(m[1] - q[1])
            };
            (0..n)
                .min_by(|&i, &j| gap(i).total_cmp(&gap(j)))
                .filter(|&j| gap(j) <= SIDE_TOLERANCE)
        })
        .collect();
    let distinct: std::collections::BTreeSet<usize> = to.iter().copied().collect();
    (distinct.len() == n).then_some(to)
}

/// Direction de `v`, en degrés dans `[0, 180)`, au millième.
fn line_deg(v: [f64; 2]) -> f64 {
    let a = v[1].atan2(v[0]).to_degrees().rem_euclid(180.0);
    let a = (a * 1e3).round() / 1e3;
    if a >= 180.0 || a == 0.0 {
        0.0
    } else {
        a
    }
}

/// Écart, en mm, entre la face d'un mur et le contour de la toiture qu'il porte.
const ON_OUTLINE: f64 = 2.0;

/// Murs qui dessinent le contour `ring` : une de leurs faces est dessus. Un refend, une cloison ou
/// un muret détaché n'en sont pas.
fn walls_on<'a>(p: &Project, level: &'a Level, ring: &[Point]) -> Vec<&'a Wall> {
    let n = ring.len();
    let on = |q: Point, d: Point| {
        (0..n).any(|k| {
            let (a, b) = (ring[k], ring[(k + 1) % n]);
            let l = (b[0] - a[0]).hypot(b[1] - a[1]);
            if l < 1.0 {
                return false;
            }
            let e = [(b[0] - a[0]) / l, (b[1] - a[1]) / l];
            let v = [q[0] - a[0], q[1] - a[1]];
            let s = v[0] * e[0] + v[1] * e[1];
            (e[0] * d[1] - e[1] * d[0]).abs() < 0.01
                && (0.0..=l).contains(&s)
                && (v[1] * e[0] - v[0] * e[1]).abs() <= ON_OUTLINE
        })
    };
    let walls = level.walls.iter();
    walls
        .filter(|w| w.category == WallCategory::Wall && w.length() > 0.0)
        .filter(|w| {
            let f = plancraft_geom::WallFrame::of(w, &p.wall_types);
            [f.lo, f.hi]
                .iter()
                .any(|o| on(f.at(w.length() / 2.0, *o), f.d))
        })
        .collect()
}

/// Mouvement d'un bloc des murs qui portent la toiture `r0`, calculée en `g0`, du niveau `prev` ;
/// `None` si l'un d'eux a bougé autrement, si aucun n'a bougé, ou si rien ne dit lequel de
/// plusieurs mouvements a été fait (deux pignons égaux sans baie).
fn rigid_motion(
    p0: &Project,
    prev: &Level,
    r0: &Roof,
    level: &Level,
    g0: &RoofGeometry,
) -> Option<Transform> {
    let house: Vec<Point> = default_edges(p0, prev, r0)
        .map(|sides| sides.into_iter().map(|(a, _)| a).collect())
        .unwrap_or_default();
    let mut walls = walls_on(p0, prev, &house);
    // Murs séparés : le contour de la toiture est leur rectangle englobant.
    if walls.len() < 3 {
        let ring: Vec<Point> = g0.outline.iter().map(|e| e.a).collect();
        walls = walls_on(p0, prev, &ring);
    }
    let pairs: Vec<(&Wall, &Wall)> = walls
        .into_iter()
        .map(|w| Some((w, level.walls.iter().find(|x| x.id == w.id)?)))
        .collect::<Option<_>>()?;
    let segments: Vec<_> = pairs
        .iter()
        .map(|(a, b)| ([a.start, a.end], [b.start, b.end]))
        .collect();
    let still = |(a, b): &([Point; 2], [Point; 2])| a == b || *a == [b[1], b[0]];
    if segments.iter().all(still) {
        return None;
    }
    let mut fits = Transform::between(&segments, RIGID_TOLERANCE);
    if fits.len() > 1 {
        // Les baies départagent les mouvements qui portent les murs au même endroit.
        let center = |w: &Wall, o: &Opening| {
            let t = (o.offset + o.width / 2.0) / w.length();
            [0, 1].map(|k| w.start[k] + (w.end[k] - w.start[k]) * t)
        };
        let bays: Vec<(Point, Point)> = pairs
            .iter()
            .flat_map(|(a, b)| {
                a.openings.iter().filter_map(|o| {
                    let to = b.openings.iter().find(|x| x.id == o.id)?;
                    Some((center(a, o), center(b, to)))
                })
            })
            .collect();
        fits.retain(|t| {
            bays.iter().all(|(a, b)| {
                let q = t.point(*a);
                (q[0] - b[0]).hypot(q[1] - b[1]) <= RIGID_TOLERANCE
            })
        });
    }
    match fits.as_slice() {
        [one] => Some(*one),
        // Le cas courant : un simple déplacement.
        several => several.iter().find(|t| t.is_translation()).copied(),
    }
}

/// Toiture `r` (`old` avant la commande) après le mouvement `t` de toute la maison : côtés réglés,
/// faîtage, lucarnes et fenêtres de toit restent au même endroit de la maison. Ce que la commande a
/// changé elle-même est déjà à sa place.
fn carry(
    (p0, prev, old): (&Project, &Level, &Roof),
    (p1, level, r): (&Project, &Level, &mut Roof),
    g0: &RoofGeometry,
    t: &Transform,
) {
    r.place = r.place.map(|q| t.point(q));
    if r.edges == old.edges && !r.edges.is_empty() {
        let ring = |p: &Project, l: &Level| -> Option<Vec<Point>> {
            let sides = default_edges(p, l, old).ok()?;
            Some(sides.into_iter().map(|(a, _)| a).collect())
        };
        let to = ring(p0, prev)
            .zip(ring(p1, level))
            .and_then(|(a, b)| sides_after(&a, &b, t))
            .filter(|to| to.len() == r.edges.len());
        for (k, j) in to.into_iter().flatten().enumerate() {
            r.edges[j] = old.edges[k].clone();
        }
    }
    if r.ridge_direction_deg == old.ridge_direction_deg {
        if let Some(d) = r.ridge_direction_deg {
            let (sin, cos) = d.to_radians().sin_cos();
            let turned = line_deg(t.vector([cos, sin]));
            // Une translation ne réécrit pas la valeur saisie.
            let gap = (turned - d).rem_euclid(180.0);
            if gap.min(180.0 - gap) > 1e-3 {
                r.ridge_direction_deg = Some(turned);
            }
        }
    }
    let Ok(mut g1) = compute(p1, level, r) else {
        return;
    };
    // Faîtage automatique d'une maison carrée : il garde sa direction dans la maison.
    if r.shape == RoofShape::Gable
        && old.shape == r.shape
        && r.edges.is_empty()
        && r.ridge_direction_deg.is_none()
    {
        let (u, now) = (t.vector(g0.rect.u), g1.rect.u);
        if (u[0] * now[0] + u[1] * now[1]).abs() < 0.5 {
            r.ridge_direction_deg = Some(line_deg(g1.rect.v));
            if let Ok(g) = compute(p1, level, r) {
                g1 = g;
            }
        }
    }
    let ring = |g: &RoofGeometry| g.outline.iter().map(|e| e.a).collect::<Vec<Point>>();
    let to = sides_after(&ring(g0), &ring(&g1), t);
    // Contours différents (murs séparés dont l'un reste en place) : le côté qui
    // regarde du même côté de la maison.
    let facing = |plane: u32| {
        let (_, n) = g0.outline.get(plane as usize)?.frame();
        let n = t.vector(n);
        let mut same = g1.outline.iter().enumerate().filter(|(_, e)| {
            let (_, m) = e.frame();
            n[0] * m[0] + n[1] * m[1] > 0.99
        });
        same.next()
            .filter(|_| same.next().is_none())
            .map(|(j, _)| j)
    };
    let side = |plane: u32| {
        let j = match &to {
            Some(to) => to.get(plane as usize).copied(),
            None => facing(plane),
        };
        j.map_or(plane, |j| j as u32)
    };
    for d in &mut r.dormers {
        if old.dormers.contains(d) {
            d.position = t.point(d.position);
            d.plane = side(d.plane);
        }
    }
    for w in &mut r.windows {
        if old.windows.contains(w) {
            w.position = t.point(w.position);
            w.plane = side(w.plane);
        }
    }
}

/// Toiture `r` (`old` avant la commande) dont le bâtiment a changé de contour sans bouger d'un bloc : un
/// porche ajouté, une autre emprise. Chaque côté reprend les réglages de l'ancien côté le plus proche qui
/// regarde du même côté, à défaut ceux de sa forme ; lucarnes et fenêtres restent sur leur pan.
fn resettle(
    (p0, prev, old): (&Project, &Level, &Roof),
    (p1, level, r): (&Project, &Level, &mut Roof),
) {
    /// Côté d'un contour : bouts, direction, normale vers l'extérieur.
    struct Side(Point, Point, [f64; 2], [f64; 2]);
    let sides = |ring: &[Point]| -> Vec<Side> {
        (0..ring.len())
            .map(|k| (ring[k], ring[(k + 1) % ring.len()]))
            .map(|(a, b)| {
                let d = plancraft_geom::wall_edit::direction(a, b);
                Side(a, b, d, [d[1], -d[0]])
            })
            .collect()
    };
    let dot = |a: [f64; 2], b: [f64; 2]| a[0] * b[0] + a[1] * b[1];
    let same = |a: &Side, b: &Side| dot(a.3, b.3) > 0.99;
    // Trajet du point `q` au côté : au travers, puis le long.
    let apart = |s: &Side, q: Point| {
        let v = [q[0] - s.0[0], q[1] - s.0[1]];
        let (t, l) = (dot(v, s.2), (s.1[0] - s.0[0]).hypot(s.1[1] - s.0[1]));
        dot(v, s.3).abs() + (-t).max(t - l).max(0.0)
    };
    let kinds = |p: &Project, l: &Level, r: &Roof| {
        let bare = Roof {
            edges: Vec::new(),
            ..r.clone()
        };
        default_edges(p, l, &bare).unwrap_or_default()
    };
    if r.edges == old.edges && !r.edges.is_empty() {
        let (was, now) = (kinds(p0, prev, old), kinds(p1, level, r));
        let ring = |all: &[(Point, RoofEdgeKind)]| all.iter().map(|x| x.0).collect::<Vec<_>>();
        let (from, to) = (sides(&ring(&was)), sides(&ring(&now)));
        if from.is_empty() || to.is_empty() {
            return;
        }
        let edges = to.iter().zip(&now).map(|(s, (_, kind))| {
            let middle = [0, 1].map(|k| (s.0[k] + s.1[k]) / 2.0);
            let facing = from.iter().enumerate().filter(|(_, o)| same(o, s));
            let near = facing.min_by(|(_, a), (_, b)| {
                // Le long d'un même mur, un côté allongé reste celui qu'il contient.
                let gap = |o: &Side| {
                    apart(o, middle).min(apart(s, [0, 1].map(|k| (o.0[k] + o.1[k]) / 2.0)))
                };
                // À égalité, une façade coupée par un porche : le plus long morceau commun.
                let shared = |o: &Side| {
                    let at = |q: Point| dot([q[0] - s.0[0], q[1] - s.0[1]], s.2);
                    at(s.1).min(at(o.1)) - at(o.0).max(0.0)
                };
                (gap(a).round().total_cmp(&gap(b).round()))
                    .then_with(|| shared(b).total_cmp(&shared(a)))
            });
            let kept = near.and_then(|(k, _)| old.edges.get(k).cloned());
            kept.unwrap_or(RoofEdge {
                kind: *kind,
                slope_deg: None,
                eave_overhang: None,
                verge_overhang: None,
            })
        });
        r.edges = edges.collect();
    }
    let ring = |g: &RoofGeometry| g.outline.iter().map(|e| e.a).collect::<Vec<Point>>();
    let (Ok(g0), Ok(g1)) = (compute(p0, prev, old), compute(p1, level, r)) else {
        return;
    };
    let (from, to) = (sides(&ring(&g0)), sides(&ring(&g1)));
    let side = |plane: u32, q: Point| {
        // Le pan sous l'ouvrage, à défaut le plus proche qui regarde du même côté.
        let was = from.get(plane as usize);
        let under = g1
            .pan_at(q)
            .filter(|j| was.is_some_and(|s| same(&to[*j], s)));
        if let Some(j) = under {
            return j as u32;
        }
        let facing = was.into_iter().flat_map(|s| {
            let to = to.iter().enumerate();
            to.filter(move |(_, o)| same(o, s))
        });
        let near = facing.min_by(|(_, a), (_, b)| apart(a, q).total_cmp(&apart(b, q)));
        near.map_or(plane, |(j, _)| j as u32)
    };
    for d in r.dormers.iter_mut().filter(|d| old.dormers.contains(d)) {
        d.plane = side(d.plane, d.position);
    }
    for w in r.windows.iter_mut().filter(|w| old.windows.contains(w)) {
        w.plane = side(w.plane, w.position);
    }
}

/// Distance d'un point au contour de la toiture.
fn outline_gap(g: &RoofGeometry, q: Point) -> f64 {
    let gap = |e: &plancraft_geom::roof::OutlineEdge| {
        let (d, _) = e.frame();
        let l = (e.b[0] - e.a[0]).hypot(e.b[1] - e.a[1]);
        let s = ((q[0] - e.a[0]) * d[0] + (q[1] - e.a[1]) * d[1]).clamp(0.0, l);
        (q[0] - e.a[0] - d[0] * s).hypot(q[1] - e.a[1] - d[1] * s)
    };
    g.outline.iter().map(gap).fold(f64::INFINITY, f64::min)
}

/// Une lucarne pendante suit sa baie quand le mur qui la porte bouge seul ou change d'épaisseur.
fn follow_bays(
    (p0, prev, old): (&Project, &Level, &Roof),
    (p1, level, r): (&Project, &Level, &mut Roof),
) {
    let mut shape = None;
    for i in 0..r.dormers.len() {
        let d = &r.dormers[i];
        // Lucarne modifiée par la commande elle-même : déjà à sa place.
        let Some(id) = d.opening_id.filter(|_| old.dormers.contains(d)) else {
            continue;
        };
        let (Some((w0, t0)), Some((w1, t1))) = (bay_wall(prev, id), bay_wall(level, id)) else {
            continue;
        };
        let f0 = plancraft_geom::WallFrame::of(w0, &p0.wall_types);
        let f1 = plancraft_geom::WallFrame::of(w1, &p1.wall_types);
        // Milieu de la baie, sur la face où la lucarne est posée.
        let q = [d.position[0] - f0.origin[0], d.position[1] - f0.origin[1]];
        let off = q[0] * f0.n[0] + q[1] * f0.n[1];
        let high = (off - f0.hi).abs() < (off - f0.lo).abs();
        let face = |f: &plancraft_geom::WallFrame, high: bool| if high { f.hi } else { f.lo };
        let same_line = (w0.start, w0.end) == (w1.start, w1.end);
        // Mur retourné ou tourné : l'autre face peut être dehors. Le contour de la toiture le dit ;
        // à défaut, la face garde son côté de la maison.
        let high1 = if same_line {
            high
        } else {
            let g = shape.get_or_insert_with(|| compute(p1, level, r).ok());
            let on = |high: bool| {
                g.as_ref()
                    .is_some_and(|g| outline_gap(g, f1.at(t1, face(&f1, high))) < 1.0)
            };
            match (on(true), on(false)) {
                (true, false) => true,
                (false, true) => false,
                _ => high == (f0.n[0] * f1.n[0] + f0.n[1] * f1.n[1] >= 0.0),
            }
        };
        let (o0, o1) = (face(&f0, high), face(&f1, high1));
        let (a, b) = (f0.at(t0, o0), f1.at(t1, o1));
        let still = w0.id == w1.id && same_line && o0 == o1;
        let v = [b[0] - a[0], b[1] - a[1]];
        if still || v[0].hypot(v[1]) < 1e-3 {
            continue;
        }
        let d = &mut r.dormers[i];
        d.position = [0, 1].map(|k| ((d.position[k] + v[k]) * 1000.0).round() / 1000.0);
    }
}

/// Vrai si une toiture qui retient ses murs n'a plus les mêmes murs ou le même nombre de côtés.
fn reshaped(
    (p0, prev, old): (&Project, &Level, &Roof),
    (p1, level, r): (&Project, &Level, &Roof),
) -> bool {
    if (r.walls.is_empty() && r.rooms.is_empty()) || building::lost(level, r) {
        return false;
    }
    let count = |p: &Project, l: &Level, r: &Roof| default_edges(p, l, r).map_or(0, |s| s.len());
    building::covered(p0, prev, old).walls != building::covered(p1, level, r).walls
        || count(p0, prev, old) != count(p1, level, r)
}

/// Suite de toute commande modifiante : une maison déplacée, tournée ou retournée d'un bloc emporte
/// les côtés réglés, le faîtage, les lucarnes et les fenêtres de sa toiture ; sinon une lucarne
/// pendante suit le mur de sa baie (S15.6). Une baie réglée dans un mur en place ne la déplace pas.
/// Rend, par document, l'étape d'annulation qui remet les toitures d'avant.
pub fn follow_walls(before: &Workspace, after: &mut Workspace) -> Vec<(String, Inverse)> {
    let mut steps = Vec::new();
    for (name, doc) in after.docs.iter_mut() {
        let Some(old) = before.docs.get(name).map(|d| &d.project) else {
            continue;
        };
        // Changer de variante remet un état complet, lucarnes comprises (S13.3).
        if old.variants != doc.project.variants {
            continue;
        }
        for li in 0..doc.project.levels.len() {
            let p = &doc.project;
            let level = &p.levels[li];
            let Some(prev) = old.levels.iter().find(|l| l.id == level.id) else {
                continue;
            };
            if prev.walls == level.walls && old.wall_types == p.wall_types {
                continue;
            }
            // Sans mur déplacé, l'ancienne toiture n'a pas à être recalculée.
            let displaced = prev.walls.iter().any(|w| {
                let now = level.walls.iter().find(|x| x.id == w.id);
                now.is_some_and(|x| (x.start, x.end) != (w.start, w.end))
            });
            let mut roofs = level.roofs.clone();
            for r in &mut roofs {
                let Some(r0) = prev.roofs.iter().find(|x| x.id == r.id) else {
                    continue;
                };
                if !r.rooms.is_empty() {
                    (_, _, r.rooms) = building::keep((old, prev), (p, level), r0, r);
                }
                let moved = displaced
                    .then(|| compute(old, prev, r0).ok())
                    .flatten()
                    .and_then(|g0| Some((rigid_motion(old, prev, r0, level, &g0)?, g0)));
                match moved {
                    Some((t, g0)) => carry((old, prev, r0), (p, level, r), &g0, &t),
                    None => {
                        // Porche couvert puis supprimé, maison agrandie : d'autres côtés.
                        if !r.edges.is_empty() && reshaped((old, prev, r0), (p, level, r)) {
                            resettle((old, prev, r0), (p, level, r));
                        }
                        follow_bays((old, prev, r0), (p, level, r));
                    }
                }
                if r.rooms.is_empty() {
                    (r.walls, r.place, _) = building::keep((old, prev), (p, level), r0, r);
                }
            }
            if roofs != level.roofs {
                doc.project.levels[li].roofs = roofs;
                steps.push((name.clone(), restore_inverse(name.clone(), prev)));
            }
        }
    }
    steps
}

/// Hauteur d'une lucarne pendante d'après les fenêtres du mur qui montent dans elle.
fn own_height(p: &Project, level: &Level, g: &RoofGeometry, d: &Dormer) -> Option<f64> {
    let pan = g.pans.iter().find(|x| x.edge == d.plane as usize)?;
    plancraft_geom::roof::bay_height(p, level, d, pan, g.outline.get(pan.edge)?)
}

/// Lucarnes du niveau dont la hauteur suit la fenêtre, remises juste au-dessus d'elle ; celle qui ne
/// tiendrait plus dans son pan garde sa hauteur. Vrai si une a changé.
pub(crate) fn fit_dormers(p: &Project, level: &mut Level) -> bool {
    let mut changed = false;
    for ri in 0..level.roofs.len() {
        let follows = |d: &Dormer| d.height_follows_bay && d.placement == DormerPlacement::Hanging;
        if !level.roofs[ri].dormers.iter().any(follows) {
            continue;
        }
        let Ok(g) = compute(p, level, &level.roofs[ri]) else {
            continue;
        };
        for di in 0..level.roofs[ri].dormers.len() {
            let d = &level.roofs[ri].dormers[di];
            let height = own_height(p, level, &g, d).filter(|h| follows(d) && *h != d.height);
            let Some(height) = height else { continue };
            let (id, before) = (d.id, d.height);
            level.roofs[ri].dormers[di].height = height;
            let fits = compute(p, level, &level.roofs[ri]).is_ok_and(|x| {
                let drawn = x.dormers.iter().any(|x| x.id == id && !x.cramped);
                drawn && (x.overlapped(id).iter()).all(|o| g.overlapped(id).contains(o))
            });
            match fits {
                true => changed = true,
                false => level.roofs[ri].dormers[di].height = before,
            }
        }
    }
    changed
}

/// Suite de toute commande modifiante : une lucarne pendante dont la hauteur n'est pas saisie reste juste
/// au-dessus de sa fenêtre quand celle-ci, le mur ou le toit change.
pub fn follow_heights(before: &Workspace, after: &mut Workspace) -> Vec<(String, Inverse)> {
    let mut steps = Vec::new();
    for (name, doc) in after.docs.iter_mut() {
        let Some(old) = before.docs.get(name).map(|d| &d.project) else {
            continue;
        };
        for li in 0..doc.project.levels.len() {
            let p = &doc.project;
            let id = p.levels[li].id;
            let Some(prev) = old.levels.iter().find(|l| l.id == id) else {
                continue;
            };
            if *prev == p.levels[li] && old.wall_types == p.wall_types {
                continue;
            }
            let mut level = p.levels[li].clone();
            if fit_dormers(p, &mut level) {
                doc.project.levels[li] = level;
                steps.push((name.clone(), restore_inverse(name.clone(), prev)));
            }
        }
    }
    steps
}

/// Résultat de création et de modification.
#[derive(Debug, Serialize, JsonSchema)]
pub struct RoofOutput {
    pub roof_id: ProjectId,
    /// `roof_simplified` : contour non rectangulaire, toiture posée sur le rectangle englobant
    /// orienté ; `roof_sides_ignored` : ses réglages par côté ne s'appliquent pas ;
    /// `roof_overlap` : ce bâtiment a déjà une toiture ; `roof_building_open` : ses murs ne se
    /// referment pas ; `roof_small_part` : elle ne couvre qu'une petite pièce fermée d'un bâtiment
    /// resté ouvert ; `roof_walls_uncovered` : un bâtiment fermé du niveau n'a pas de toiture ;
    /// `dormer_out_of_plane`, `opening_out_of_plane` : lucarne ou fenêtre sortie de son pan, pas
    /// dessinée ; `dormer_panels_too_thick` : les parois d'une lucarne ne laissent plus la place à sa
    /// fenêtre ; `dormer_window_reduced` : elles lui prennent plus de la moitié de sa surface ;
    /// `dormer_wall_missing` : lucarne pendante sans mur de façade sous elle ;
    /// `terrace_below_level` : terrasse rentrante au plancher d'un étage plein ;
    /// `roof_hides_opening` : ce toit d'annexe passe devant une fenêtre de la maison ;
    /// `roof_drains_to_house` : son eau arrive contre la maison, il lui faut un chéneau.
    pub warnings: Vec<String>,
    /// À la pose ou au changement de bâtiment : murs du bâtiment couvert.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wall_ids: Vec<ProjectId>,
    /// Ouvertures de la maison que cache un toit d'annexe.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden_openings: Vec<HiddenOpening>,
}

/// Refuse des pièces inconnues, ouvertes, ou qui ne se touchent pas toutes (S15.15/REQ-11).
fn check_rooms(
    command: &str,
    p: &Project,
    level: &Level,
    rooms: &[ProjectId],
) -> Result<(), CommandError> {
    let closed = |id: &ProjectId| {
        let mut all = level.rooms.iter();
        all.any(|r| r.id == *id && r.state == RoomState::Closed)
    };
    match rooms.iter().all(closed) && building::annex(p, level, rooms).is_some() {
        true => Ok(()),
        false => Err(invalid(command, "/room_ids")),
    }
}

/// Règle le sens d'un toit à une pente (S15.15) : vers l'extérieur ou vers la maison, ou côté haut
/// choisi.
fn tilt(
    command: &str,
    p: &Project,
    level: &Level,
    r: &mut Roof,
    fall: Option<RoofFall>,
    high_side: Option<u32>,
) -> Result<(), CommandError> {
    if fall.is_none() && high_side.is_none() {
        return Ok(());
    }
    let path = if fall.is_some() {
        "/fall"
    } else {
        "/high_side"
    };
    if r.shape != RoofShape::Shed || (fall.is_some() && high_side.is_some()) {
        return Err(invalid(command, path));
    }
    let g = geometry(p, level, r)?;
    let set = |r: &mut Roof, low: Option<usize>| {
        for (k, e) in r.edges.iter_mut().enumerate() {
            e.kind = match Some(k) == low {
                true => RoofEdgeKind::Eave,
                false => RoofEdgeKind::Gable,
            };
        }
    };
    if let Some(fall) = fall {
        // Sans maison à côté, il n'y a pas de sens à choisir.
        if !g.outline.iter().any(|e| e.against || e.party) {
            return Err(invalid(command, path));
        }
        r.fall = fall;
        set(r, None);
    }
    if let Some(high) = high_side {
        let low = plancraft_geom::roof::side_facing(&g, high as usize)
            .ok_or_else(|| invalid(command, path))?;
        by_sides(p, level, r)?;
        r.fall = RoofFall::default();
        set(r, Some(low));
    }
    Ok(())
}

// --- roof.generate ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GenerateInput {
    /// Document visé.
    pub doc: String,
    /// Niveau dont les murs extérieurs portent la toiture.
    pub level_id: ProjectId,
    /// `gable` (deux pans), `hip` (quatre pans) ou `shed` (une pente).
    pub shape: RoofShape,
    /// Pente en degrés (35 par défaut, 15 pour `shed`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitch_deg: Option<f64>,
    /// Pente en pourcentage, à la place de `pitch_deg`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitch_pct: Option<f64>,
    /// Direction du faîtage en degrés (trigonométrique depuis +x) ; par défaut parallèle au
    /// plus grand côté.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ridge_direction_deg: Option<f64>,
    /// Débord d'égout en mm (400 par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eave_overhang: Option<f64>,
    /// Débord de rive en mm (200 par défaut ; deux pans seulement).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verge_overhang: Option<f64>,
    /// Épaisseur du complexe en mm, perpendiculaire au pan (250 par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thickness: Option<f64>,
    /// Hauteur de la sous-face au droit de la face extérieure des murs, en mm depuis le dessus
    /// du plancher ; par défaut le haut du plus haut mur extérieur du bâtiment couvert.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_height: Option<f64>,
    /// Murs du bâtiment à couvrir (un seul suffit) ; par défaut ceux du plus grand bâtiment fermé
    /// encore découvert. Des murs accolés qui ne ferment aucune pièce (porche, auvent) s'y ajoutent
    /// s'ils sont nommés avec un mur de la maison.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall_ids: Option<Vec<ProjectId>>,
    /// Pièces d'une annexe à couvrir (garage accolé, véranda, appentis), voisines entre elles : le toit
    /// s'arrête contre le reste du niveau. À la place de `wall_ids`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room_ids: Option<Vec<ProjectId>>,
    /// Toit d'annexe à une pente : `outward` (l'eau s'éloigne de la maison, par défaut) ou `inward`
    /// (elle coule vers la maison, dont la façade est alors plus basse que l'annexe).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fall: Option<RoofFall>,
    /// Toit à une pente : numéro du côté haut (`roof.list` : `edges`), à la place de `fall` ; par défaut
    /// contre la maison, sinon le plus long côté.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub high_side: Option<u32>,
    /// Identifiant imposé (rejeu) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roof_id: Option<ProjectId>,
}

pub struct RoofGenerate;
impl CommandInfo for RoofGenerate {
    type Input = GenerateInput;
    type Output = RoofOutput;
    const NAME: &'static str = "roof.generate";
    /// Toit à une pente dont le côté haut est le deuxième côté.
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "level_id": "01a24f84-4c00-7000-8000-000000000002", "shape": "shed", "pitch_deg": 12, "high_side": 1}"#,
        output: r#"{"roof_id": "01a24f84-4c00-7000-8000-000000000008", "warnings": [], "wall_ids": ["01a24f84-4c00-7000-8000-000000000003", "01a24f84-4c00-7000-8000-000000000004", "01a24f84-4c00-7000-8000-000000000005", "01a24f84-4c00-7000-8000-000000000006"]}"#,
    }];
    const SUMMARY_KEY: &'static str = "roof-generate-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "level_not_found",
        "no_exterior_walls",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for RoofGenerate {
    fn run(
        &self,
        input: GenerateInput,
        ws: &mut Workspace,
    ) -> Result<Done<RoofOutput>, CommandError> {
        let fresh = ws.new_id();
        let replaying = ws.replaying();
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let li = p
            .levels
            .iter()
            .position(|l| l.id == input.level_id)
            .ok_or_else(|| level_not_found(input.level_id))?;
        let id = input.roof_id.unwrap_or(fresh);
        if find(p, id).is_some() {
            return Err(invalid(Self::NAME, "/roof_id"));
        }
        let level = &p.levels[li];
        let rooms = input.room_ids.unwrap_or_default();
        if !rooms.is_empty() {
            check_rooms(Self::NAME, p, level, &rooms)?;
        }
        let walls = match input.wall_ids {
            Some(_) if !rooms.is_empty() => return Err(invalid(Self::NAME, "/wall_ids")),
            None if !rooms.is_empty() => Vec::new(),
            Some(ids) => {
                let outer = plancraft_geom::roof::exterior_walls(level);
                if ids.is_empty() || !ids.iter().all(|i| outer.iter().any(|w| w.id == *i)) {
                    return Err(invalid(Self::NAME, "/wall_ids"));
                }
                // Un rejeu reprend les murs notés à la pose.
                match building::designated(p, level, &ids) {
                    _ if replaying => ids,
                    Some(walls) => walls,
                    None => return Err(invalid(Self::NAME, "/wall_ids")),
                }
            }
            // Un historique d'avant ce choix ne nommait pas de bâtiment : son rejeu non plus.
            None if replaying => Vec::new(),
            None => building::to_cover(p, level),
        };
        let mut roof = Roof {
            id,
            shape: input.shape,
            pitch_deg: pitch_of(Self::NAME, input.pitch_deg, input.pitch_pct)?.unwrap_or(
                match input.shape {
                    RoofShape::Shed => DEFAULT_SHED_PITCH_DEG,
                    _ => DEFAULT_PITCH_DEG,
                },
            ),
            ridge_direction_deg: input.ridge_direction_deg,
            eave_overhang: input.eave_overhang.unwrap_or(DEFAULT_EAVE),
            verge_overhang: input.verge_overhang.unwrap_or(DEFAULT_VERGE),
            thickness: input.thickness.unwrap_or(DEFAULT_THICKNESS),
            base_height: input.base_height,
            edges: Vec::new(),
            dormers: Vec::new(),
            windows: Vec::new(),
            walls,
            place: None,
            rooms,
            fall: Default::default(),
            framing: None,
        };
        check(Self::NAME, &roof)?;
        tilt(
            Self::NAME,
            p,
            &p.levels[li],
            &mut roof,
            input.fall,
            input.high_side,
        )?;
        let g = geometry(p, &p.levels[li], &roof)?;
        let warnings = warnings(p, &p.levels[li], &g, &roof);
        let hidden_openings = g.hidden_openings(p, &p.levels[li]);
        let level = &mut p.levels[li];
        let inverse = restore_inverse(input.doc, level);
        let wall_ids = roof.walls.clone();
        level.roofs.push(roof);
        Ok(Done {
            output: RoofOutput {
                roof_id: id,
                warnings,
                wall_ids,
                hidden_openings,
            },
            inverse,
        })
    }

    fn recorded_input(&self, input: &Value, output: &RoofOutput) -> Value {
        let mut v = input.clone();
        v["roof_id"] = Value::String(output.roof_id.to_string());
        if !output.wall_ids.is_empty() {
            v["wall_ids"] = serde_json::json!(output.wall_ids);
        }
        v
    }
}

// --- roof.update -----------------------------------------------------------------------------

/// Paramètre à rendre automatique.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Reset {
    /// Faîtage de nouveau parallèle au plus grand côté.
    RidgeDirection,
    /// Hauteur de base de nouveau celle du plus haut mur extérieur.
    BaseHeight,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateInput {
    /// Document visé.
    pub doc: String,
    pub roof_id: ProjectId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<RoofShape>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitch_deg: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitch_pct: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ridge_direction_deg: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eave_overhang: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verge_overhang: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thickness: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_height: Option<f64>,
    /// Murs du bâtiment à couvrir désormais, comme pour `roof.generate`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall_ids: Option<Vec<ProjectId>>,
    /// Pièces d'une annexe à couvrir (garage accolé, véranda, appentis), voisines entre elles : le toit
    /// s'arrête contre le reste du niveau. Une liste vide
    /// rend à la toiture tout son bâtiment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room_ids: Option<Vec<ProjectId>>,
    /// Toit d'annexe à une pente : `outward` (l'eau s'éloigne de la maison) ou `inward`
    /// (elle coule vers la maison, dont la façade est alors plus basse que l'annexe).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fall: Option<RoofFall>,
    /// Toit à une pente : numéro du côté haut (`roof.list` : `edges`), à la place de `fall`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub high_side: Option<u32>,
    /// Paramètres à rendre automatiques : `ridge_direction`, `base_height`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reset: Vec<Reset>,
}

pub struct RoofUpdate;
impl CommandInfo for RoofUpdate {
    type Input = UpdateInput;
    type Output = RoofOutput;
    const NAME: &'static str = "roof.update";
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "roof_id": "01a24f84-4c00-7000-8000-000000000008", "shape": "shed", "pitch_deg": 12}"#,
        output: r#"{"roof_id": "01a24f84-4c00-7000-8000-000000000008", "warnings": []}"#,
    }];
    const SUMMARY_KEY: &'static str = "roof-update-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "roof_not_found",
        "no_exterior_walls",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for RoofUpdate {
    fn run(
        &self,
        input: UpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<RoofOutput>, CommandError> {
        let replaying = ws.replaying();
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, ri) = find(p, input.roof_id).ok_or_else(|| roof_not_found(input.roof_id))?;
        let mut r = p.levels[li].roofs[ri].clone();
        let mut wall_ids = Vec::new();
        // Une autre emprise : ses côtés reprennent les réglages des anciens.
        let mut settled = input.wall_ids.is_some();
        if let Some(ids) = input.wall_ids {
            wall_ids = match building::designated(p, &p.levels[li], &ids) {
                _ if replaying => ids,
                Some(walls) if !ids.is_empty() => walls,
                _ => return Err(invalid(Self::NAME, "/wall_ids")),
            };
            r.walls = wall_ids.clone();
            r.rooms = Vec::new();
            r.place = None;
        }
        if let Some(rooms) = input.room_ids {
            if !wall_ids.is_empty() {
                return Err(invalid(Self::NAME, "/wall_ids"));
            }
            let level = &p.levels[li];
            if !rooms.is_empty() {
                check_rooms(Self::NAME, p, level, &rooms)?;
                (r.walls, r.place) = (Vec::new(), None);
            } else if !r.rooms.is_empty() {
                r.walls = building::covered(p, level, &r).walls;
                r.walls = building::designated(p, level, &r.walls)
                    .unwrap_or_else(|| building::to_cover(p, level));
            }
            settled = r.rooms != rooms;
            r.rooms = rooms;
        }
        for x in &input.reset {
            match x {
                Reset::RidgeDirection => r.ridge_direction_deg = None,
                Reset::BaseHeight => r.base_height = None,
            }
        }
        if let Some(shape) = input.shape.filter(|s| *s != r.shape) {
            // Une pente et plusieurs pentes ne partagent pas leurs côtés réglés.
            if [shape, r.shape].contains(&RoofShape::Shed) {
                r.edges.clear();
                r.fall = RoofFall::default();
            }
            r.shape = shape;
        }
        if let Some(d) = pitch_of(Self::NAME, input.pitch_deg, input.pitch_pct)? {
            r.pitch_deg = d;
        }
        r.ridge_direction_deg = input.ridge_direction_deg.or(r.ridge_direction_deg);
        r.eave_overhang = input.eave_overhang.unwrap_or(r.eave_overhang);
        r.verge_overhang = input.verge_overhang.unwrap_or(r.verge_overhang);
        r.thickness = input.thickness.unwrap_or(r.thickness);
        r.base_height = input.base_height.or(r.base_height);
        check(Self::NAME, &r)?;
        if settled {
            let level = &p.levels[li];
            resettle((p, level, &level.roofs[ri]), (p, level, &mut r));
        }
        tilt(
            Self::NAME,
            p,
            &p.levels[li],
            &mut r,
            input.fall,
            input.high_side,
        )?;
        let g = geometry(p, &p.levels[li], &r)?;
        let warnings = warnings(p, &p.levels[li], &g, &r);
        let hidden_openings = g.hidden_openings(p, &p.levels[li]);
        let level = &mut p.levels[li];
        let inverse = restore_inverse(input.doc, level);
        level.roofs[ri] = r;
        Ok(Done {
            output: RoofOutput {
                roof_id: input.roof_id,
                warnings,
                wall_ids,
                hidden_openings,
            },
            inverse,
        })
    }

    fn recorded_input(&self, input: &Value, output: &RoofOutput) -> Value {
        let mut v = input.clone();
        if !output.wall_ids.is_empty() {
            v["wall_ids"] = serde_json::json!(output.wall_ids);
        }
        v
    }
}

/// Emprise à proposer pour une toiture (« Suivre ce bâtiment », « Couvrir aussi les murs accolés ») :
/// les `wall_ids` à passer à `roof.update`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RoofChoice {
    pub roof_id: ProjectId,
    /// `follow` ou `attached`.
    pub key: &'static str,
    pub wall_ids: Vec<ProjectId>,
}

/// Emprises proposées pour la toiture `id` ; vide si `id` n'en est pas une.
pub fn choices(p: &Project, id: ProjectId) -> Vec<RoofChoice> {
    let Some((li, ri)) = find(p, id) else {
        return Vec::new();
    };
    let level = &p.levels[li];
    building::choices(p, level, &level.roofs[ri])
        .into_iter()
        .map(|(key, wall_ids)| RoofChoice {
            roof_id: id,
            key,
            wall_ids,
        })
        .collect()
}

// --- roof.delete -----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    /// Document visé.
    pub doc: String,
    pub roof_id: ProjectId,
}

pub struct RoofDelete;
impl CommandInfo for RoofDelete {
    type Input = DeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "roof.delete";
    const SUMMARY_KEY: &'static str = "roof-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "roof_not_found"];
}

impl Mutation<Workspace> for RoofDelete {
    fn run(&self, input: DeleteInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, ri) = find(p, input.roof_id).ok_or_else(|| roof_not_found(input.roof_id))?;
        let level = &mut p.levels[li];
        let bays = bay_walls(level, level.roofs[ri].dormers.iter());
        let inverse = restore_with_walls(input.doc, level, &bays);
        let gone = level.roofs.remove(ri);
        remove_bays(level, &gone.dormers);
        Ok(Done {
            output: Nothing {},
            inverse,
        })
    }
}

// --- roof.restore ----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé.
    pub doc: String,
    pub level_id: ProjectId,
    /// Toitures du niveau, telles quelles.
    pub roofs: Vec<Roof>,
    /// Ouvertures des murs changées avec la toiture (baies des lucarnes pendantes, S15.6).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub walls: Vec<WallOpenings>,
}

/// Ouvertures d'un mur, telles quelles.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WallOpenings {
    pub wall_id: ProjectId,
    pub openings: Vec<Opening>,
}

pub struct RoofRestore;
impl CommandInfo for RoofRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "roof.restore";
    const SUMMARY_KEY: &'static str = "roof-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

impl Mutation<Workspace> for RoofRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let level = p
            .levels
            .iter_mut()
            .find(|l| l.id == input.level_id)
            .ok_or_else(|| level_not_found(input.level_id))?;
        let ids: Vec<ProjectId> = input.walls.iter().map(|w| w.wall_id).collect();
        let walls = openings_of(level, &ids);
        for x in input.walls {
            if let Some(w) = level.walls.iter_mut().find(|w| w.id == x.wall_id) {
                w.openings = x.openings;
            }
        }
        let before = std::mem::replace(&mut level.roofs, input.roofs);
        Ok(Done {
            output: Nothing {},
            inverse: Inverse::new(
                Self::NAME,
                RestoreInput {
                    doc: input.doc,
                    level_id: input.level_id,
                    roofs: before,
                    walls,
                },
            ),
        })
    }
}

// --- roof.list -------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Document visé.
    pub doc: String,
    /// Niveau ; par défaut tous.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
}

/// Morceau plan du dessus d'un pan.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedPiece {
    /// Contour en plan `[[x, y]…]`, sens trigonométrique.
    pub outline: Vec<[f64; 2]>,
    /// Altitudes du dessus aux sommets du contour, en mm.
    pub heights: Vec<f64>,
}

/// Pan calculé.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedPan {
    /// Numéro du côté qui porte le pan (`plane_id`).
    pub plane_id: u32,
    pub slope_deg: f64,
    /// Morceaux du dessus, avant percement.
    pub pieces: Vec<ListedPiece>,
    /// Bandes qui continuent sous le débord de rive d'un corps plus haut, jusqu'à son mur.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tucked: Vec<ListedPiece>,
}

/// Côté du contour.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedEdge {
    /// Segment sur la face extérieure des murs `[[x, y], [x, y]]`.
    pub segment: [[f64; 2]; 2],
    pub kind: RoofEdgeKind,
    /// Pente du pan porté (sans objet pour un pignon), en degrés.
    pub slope_deg: f64,
    pub eave_overhang: f64,
    pub verge_overhang: f64,
    /// Contre la maison (toit d'annexe) : sans débord, rive ni gouttière.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub against_house: bool,
    /// Contre une annexe voisine, sous un autre toit : à l'axe du mur commun, sans débord.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub against_annex: bool,
}

/// Ligne de toiture sur le dessus.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedLine {
    /// `ridge`, `hip`, `valley`, `rake`, `eave`, `abutment` (raccord contre la maison) ou
    /// `abutment_eave` (le même, où l'eau du pan arrive).
    pub kind: ArcKind,
    pub a: [f64; 3],
    pub b: [f64; 3],
}

/// Lucarne ou fenêtre de toit calculée.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedOpening {
    pub id: ProjectId,
    /// Emprise percée dans le pan, en plan.
    pub footprint: Vec<[f64; 2]>,
}

/// Fenêtre de toit calculée.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedWindow {
    pub id: ProjectId,
    /// Emprise percée dans le pan, en plan.
    pub footprint: Vec<[f64; 2]>,
    pub operation: RoofWindowOperation,
    /// Angle d'ouverture dessiné, en degrés ; absent : fermée.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub open_deg: Option<f64>,
    /// Groupe dont elle fait partie ; absent : fenêtre seule.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grid: Option<RoofWindowGrid>,
}

/// Mur pignon prolongé.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedGable {
    pub wall_id: ProjectId,
    /// Altitude du haut du mur (bas du pignon), en mm.
    pub base: f64,
    /// Altitude du sommet du pignon, en mm.
    pub top: f64,
}

/// Toiture calculée.
#[derive(Debug, Serialize, JsonSchema)]
pub struct RoofComputed {
    /// Rectangle couvert (faces extérieures des murs) : quatre coins, sens trigonométrique.
    pub rectangle: Vec<[f64; 2]>,
    /// Côtés du contour porteur, numérotés comme `edge_index` et `plane_id`.
    pub edges: Vec<ListedEdge>,
    pub pans: Vec<ListedPan>,
    /// Faîtages, arêtiers, noues, rives et égouts.
    pub lines: Vec<ListedLine>,
    /// Lucarnes calculées (une lucarne hors de son pan est absente et signalée).
    pub dormers: Vec<ListedOpening>,
    /// Fenêtres de toit calculées ; celles d'un groupe portent le même identifiant.
    pub windows: Vec<ListedWindow>,
    /// Faîtage `[[x, y, z], [x, y, z]]` sur le dessus des pans.
    pub ridge: [[f64; 3]; 2],
    /// Altitude de la sous-face au droit de la face extérieure des murs, en mm.
    pub eave_z: f64,
    /// Épaisseur du complexe à la verticale, en mm.
    pub vertical_thickness: f64,
    pub gables: Vec<ListedGable>,
    /// Plans de plafond rampant dérivés de la sous-face (entrée `planes` de `ceiling.set`).
    pub ceiling_planes: Vec<CeilingPlane>,
    /// Charpente calculée (S15.2), si la toiture en a une.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub framing: Option<ListedFraming>,
    /// Codes de `roof.generate`.
    pub warnings: Vec<String>,
    /// Ouvertures de la maison que cache un toit d'annexe.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hidden_openings: Vec<HiddenOpening>,
}

/// Pièce de charpente calculée.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedMember {
    #[serde(rename = "type")]
    pub kind: plancraft_geom::framing::MemberKind,
    /// Axe `[x, y, z]`, en mm.
    pub a: [f64; 3],
    pub b: [f64; 3],
    pub w_mm: f64,
    pub h_mm: f64,
    pub length_mm: f64,
}

/// Charpente calculée.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedFraming {
    pub framing_id: ProjectId,
    pub members: Vec<ListedMember>,
    /// `framing_not_sized` (toujours), `framing_partial`.
    pub warnings: Vec<String>,
}

impl RoofComputed {
    fn of(p: &Project, g: &RoofGeometry, level: &Level, r: &Roof) -> Self {
        let opening = |id: ProjectId, footprint: &Vec<[f64; 2]>| ListedOpening {
            id,
            footprint: footprint.clone(),
        };
        Self {
            rectangle: g.rect.corners().to_vec(),
            edges: g
                .outline
                .iter()
                .map(|e| ListedEdge {
                    segment: [e.a, e.b],
                    kind: e.kind,
                    slope_deg: e.slope_deg,
                    eave_overhang: e.eave_overhang,
                    verge_overhang: e.verge_overhang,
                    against_house: e.against,
                    against_annex: e.party,
                })
                .collect(),
            pans: g
                .pans
                .iter()
                .map(|p| ListedPan {
                    plane_id: p.edge as u32,
                    slope_deg: p.slope_deg,
                    pieces: p
                        .pieces
                        .iter()
                        .map(|o| ListedPiece {
                            outline: o.clone(),
                            heights: o.iter().map(|q| p.top(*q)).collect(),
                        })
                        .collect(),
                    tucked: (g.tucked.iter().filter(|f| f.edge == p.edge))
                        .map(|f| ListedPiece {
                            outline: f.plan(),
                            heights: f.pts.iter().map(|q| q[2]).collect(),
                        })
                        .collect(),
                })
                .collect(),
            lines: g
                .lines
                .iter()
                .map(|l| ListedLine {
                    kind: l.kind,
                    a: l.a,
                    b: l.b,
                })
                .collect(),
            dormers: g
                .dormers
                .iter()
                .map(|d| opening(d.id, &d.footprint))
                .collect(),
            windows: g
                .windows
                .iter()
                .map(|w| ListedWindow {
                    id: w.id,
                    footprint: w.footprint.clone(),
                    operation: w.operation,
                    open_deg: w.open_deg,
                    grid: r.windows.iter().find(|x| x.id == w.id).and_then(|x| x.grid),
                })
                .collect(),
            ridge: g.ridge,
            eave_z: g.eave_z,
            vertical_thickness: g.vertical_thickness,
            gables: g
                .gables
                .iter()
                .map(|x| ListedGable {
                    wall_id: x.wall_id,
                    base: x.base,
                    top: x.outline.iter().map(|q| q[1]).fold(x.base, f64::max),
                })
                .collect(),
            ceiling_planes: g.ceiling_planes(level),
            framing: r.framing.as_ref().map(|f| {
                let fg = plancraft_geom::framing::compute(g, f);
                let mut warnings = vec![crate::framing::NOT_SIZED.to_owned()];
                if fg.partial {
                    warnings.push("framing_partial".into());
                }
                ListedFraming {
                    framing_id: f.id,
                    members: fg
                        .members
                        .iter()
                        .map(|m| ListedMember {
                            kind: m.kind,
                            a: m.a,
                            b: m.b,
                            w_mm: m.section.width,
                            h_mm: m.section.height,
                            length_mm: m.length(),
                        })
                        .collect(),
                    warnings,
                }
            }),
            warnings: warnings(p, level, g, r),
            hidden_openings: g.hidden_openings(p, level),
        }
    }
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedRoof {
    pub roof_id: ProjectId,
    pub level_id: ProjectId,
    /// Paramètres enregistrés.
    pub roof: Roof,
    /// Calcul : absent si la toiture ne peut plus être calculée (murs extérieurs supprimés).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub computed: Option<RoofComputed>,
    /// Code d'erreur du calcul impossible (`no_exterior_walls`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    pub roofs: Vec<ListedRoof>,
}

pub struct RoofList;
impl CommandInfo for RoofList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "roof.list";
    const SUMMARY_KEY: &'static str = "roof-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

impl Query<Workspace> for RoofList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        if let Some(id) = input.level_id {
            if !p.levels.iter().any(|l| l.id == id) {
                return Err(level_not_found(id));
            }
        }
        let mut roofs = Vec::new();
        for l in p
            .levels
            .iter()
            .filter(|l| input.level_id.is_none_or(|id| id == l.id))
        {
            for r in &l.roofs {
                let g = geometry(p, l, r);
                roofs.push(ListedRoof {
                    roof_id: r.id,
                    level_id: l.id,
                    roof: r.clone(),
                    error: g.as_ref().err().map(|e| e.code.to_string()),
                    computed: g.ok().map(|g| RoofComputed::of(p, &g, l, r)),
                });
            }
        }
        Ok(ListOutput { roofs })
    }
}

// --- Toitures par pans (S15.1) ---------------------------------------------------------------

/// Pente admise par pan, en degrés (0 exclu : pan plat hors périmètre).
const SLOPE_MAX: f64 = 75.0;

fn invalid_slope(path: &str) -> CommandError {
    CommandError::new("invalid_slope").at(path)
}

fn edge_not_found(index: u32, path: &str) -> CommandError {
    CommandError::new("edge_not_found")
        .param("edge_index", index.to_string())
        .at(path)
}

fn dormer_not_found(id: ProjectId) -> CommandError {
    CommandError::new("dormer_not_found")
        .param("dormer_id", id.to_string())
        .at("/dormer_id")
}

fn opening_not_found(id: ProjectId) -> CommandError {
    CommandError::new("opening_not_found")
        .param("opening_id", id.to_string())
        .at("/window_id")
}

fn check_slope(s: Option<f64>, path: &str) -> Result<(), CommandError> {
    match s {
        Some(d) if !(d > 0.0 && d <= SLOPE_MAX) => Err(invalid_slope(path)),
        _ => Ok(()),
    }
}

fn check_size(command: &str, w: f64, h: f64) -> Result<(), CommandError> {
    if !(w > 0.0 && w.is_finite()) {
        return Err(invalid(command, "/width_mm"));
    }
    if !(h > 0.0 && h.is_finite()) {
        return Err(invalid(command, "/height_mm"));
    }
    Ok(())
}

/// Passe une toiture simple aux réglages par côté : un réglage par côté du vrai contour, au type
/// par défaut.
fn by_sides(p: &Project, level: &Level, r: &mut Roof) -> Result<(), CommandError> {
    if r.edges.is_empty() {
        r.edges = default_edges(p, level, r)
            .map_err(|e| match e {
                RoofError::NoExteriorWalls => no_exterior_walls(level.id),
            })?
            .into_iter()
            .map(|(_, kind)| RoofEdge {
                kind,
                slope_deg: None,
                eave_overhang: None,
                verge_overhang: None,
            })
            .collect();
    }
    Ok(())
}

/// Remplace la toiture `(li, ri)` par `r` après calcul ; inverse : toitures du niveau d'avant.
fn replace(
    p: &mut Project,
    doc: String,
    li: usize,
    ri: usize,
    r: Roof,
) -> Result<(RoofGeometry, Inverse), CommandError> {
    let g = geometry(p, &p.levels[li], &r)?;
    let level = &mut p.levels[li];
    let inverse = restore_inverse(doc, level);
    level.roofs[ri] = r;
    Ok((g, inverse))
}

fn find_dormer(p: &Project, id: ProjectId) -> Option<(usize, usize, usize)> {
    p.levels.iter().enumerate().find_map(|(li, l)| {
        l.roofs.iter().enumerate().find_map(|(ri, r)| {
            r.dormers
                .iter()
                .position(|d| d.id == id)
                .map(|di| (li, ri, di))
        })
    })
}

fn find_window(p: &Project, id: ProjectId) -> Option<(usize, usize, usize)> {
    p.levels.iter().enumerate().find_map(|(li, l)| {
        l.roofs.iter().enumerate().find_map(|(ri, r)| {
            r.windows
                .iter()
                .position(|w| w.id == id)
                .map(|wi| (li, ri, wi))
        })
    })
}

pub(crate) fn id_taken(p: &Project, id: ProjectId) -> bool {
    find(p, id).is_some()
        || find_dormer(p, id).is_some()
        || find_window(p, id).is_some()
        || crate::framing::find_framing(p, id).is_some()
}

// --- roof.edge.set ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EdgeSetInput {
    /// Document visé.
    pub doc: String,
    pub roof_id: ProjectId,
    /// Numéro du côté (`roof.list` : `edges`).
    pub edge_index: u32,
    /// `eave` (égout), `gable` (pignon) ou `hip` (croupe).
    pub kind: RoofEdgeKind,
}

pub struct RoofEdgeSet;
impl CommandInfo for RoofEdgeSet {
    type Input = EdgeSetInput;
    type Output = RoofOutput;
    const NAME: &'static str = "roof.edge.set";
    const SUMMARY_KEY: &'static str = "roof-edge-set-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "roof_not_found",
        "edge_not_found",
        "no_exterior_walls",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for RoofEdgeSet {
    fn run(
        &self,
        input: EdgeSetInput,
        ws: &mut Workspace,
    ) -> Result<Done<RoofOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, ri) = find(p, input.roof_id).ok_or_else(|| roof_not_found(input.roof_id))?;
        let mut r = p.levels[li].roofs[ri].clone();
        by_sides(p, &p.levels[li], &mut r)?;
        let index = input.edge_index as usize;
        let e = (r.edges.get_mut(index))
            .ok_or_else(|| edge_not_found(input.edge_index, "/edge_index"))?;
        if r.shape == RoofShape::Shed {
            // Un seul égout, le côté bas : le donner à un autre côté tourne la pente.
            match (input.kind, e.kind) {
                (RoofEdgeKind::Hip, _) => return Err(invalid(Self::NAME, "/kind")),
                (RoofEdgeKind::Eave, _) => {
                    r.edges
                        .iter_mut()
                        .for_each(|e| e.kind = RoofEdgeKind::Gable);
                    r.edges[index].kind = RoofEdgeKind::Eave;
                }
                (RoofEdgeKind::Gable, RoofEdgeKind::Eave) => {
                    let level = &p.levels[li];
                    tilt(Self::NAME, p, level, &mut r, None, Some(input.edge_index))?;
                }
                (RoofEdgeKind::Gable, _) => {}
            }
        } else {
            e.kind = input.kind;
        }
        let (g, inverse) = replace(p, input.doc, li, ri, r)?;
        let r = &p.levels[li].roofs[ri];
        Ok(Done {
            output: RoofOutput {
                roof_id: input.roof_id,
                warnings: warnings(p, &p.levels[li], &g, r),
                wall_ids: Vec::new(),
                hidden_openings: g.hidden_openings(p, &p.levels[li]),
            },
            inverse,
        })
    }
}

// --- roof.plane.update -----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlaneUpdateInput {
    /// Document visé.
    pub doc: String,
    pub roof_id: ProjectId,
    /// Numéro du côté qui porte le pan.
    pub plane_id: u32,
    /// Pente du pan, en degrés (plus de 0, au plus 75).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slope_deg: Option<f64>,
    /// Débord d'égout du pan, en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eave_overhang_mm: Option<f64>,
    /// Débord de rive aux pignons voisins du pan, en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verge_overhang_mm: Option<f64>,
}

pub struct RoofPlaneUpdate;
impl CommandInfo for RoofPlaneUpdate {
    type Input = PlaneUpdateInput;
    type Output = RoofOutput;
    const NAME: &'static str = "roof.plane.update";
    const SUMMARY_KEY: &'static str = "roof-plane-update-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "roof_not_found",
        "edge_not_found",
        "invalid_slope",
        "no_exterior_walls",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for RoofPlaneUpdate {
    fn run(
        &self,
        input: PlaneUpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<RoofOutput>, CommandError> {
        check_slope(input.slope_deg, "/slope_deg")?;
        for (v, path) in [
            (input.eave_overhang_mm, "/eave_overhang_mm"),
            (input.verge_overhang_mm, "/verge_overhang_mm"),
        ] {
            if v.is_some_and(|x| !(x >= 0.0 && x.is_finite())) {
                return Err(invalid(Self::NAME, path));
            }
        }
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, ri) = find(p, input.roof_id).ok_or_else(|| roof_not_found(input.roof_id))?;
        let mut r = p.levels[li].roofs[ri].clone();
        by_sides(p, &p.levels[li], &mut r)?;
        let e = r
            .edges
            .get_mut(input.plane_id as usize)
            .ok_or_else(|| edge_not_found(input.plane_id, "/plane_id"))?;
        e.slope_deg = input.slope_deg.or(e.slope_deg);
        e.eave_overhang = input.eave_overhang_mm.or(e.eave_overhang);
        e.verge_overhang = input.verge_overhang_mm.or(e.verge_overhang);
        let (g, inverse) = replace(p, input.doc, li, ri, r)?;
        let r = &p.levels[li].roofs[ri];
        Ok(Done {
            output: RoofOutput {
                roof_id: input.roof_id,
                warnings: warnings(p, &p.levels[li], &g, r),
                wall_ids: Vec::new(),
                hidden_openings: g.hidden_openings(p, &p.levels[li]),
            },
            inverse,
        })
    }
}

// --- dormer.* --------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DormerCreateInput {
    /// Document visé.
    pub doc: String,
    pub roof_id: ProjectId,
    /// Numéro du côté qui porte le pan percé.
    pub plane_id: u32,
    /// `gable` (jacobine), `shed` (rampante), `reverse` (chien-assis), `hip` (capucine),
    /// `half_hip` (normande), `trapezoid` (trapèze), `pediment` (à fronton), `arched` (bombée),
    /// `oculus` (œil-de-bœuf : la baie a la largeur et la hauteur données) ou `vent` (outeau).
    pub kind: DormerKind,
    /// Milieu du pied de la façade, en plan `[x, y]`.
    pub position: [f64; 2],
    /// Largeur de la façade, en mm.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub width_mm: f64,
    /// Hauteur de la façade au-dessus du pan, en mm. Absente : une lucarne pendante monte 200 mm
    /// au moins au-dessus de sa fenêtre et la suit ; les autres, et une pendante sans fenêtre, prennent la hauteur de
    /// départ de leur forme (`roof_opening.types`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub height_mm: Option<f64>,
    /// Pente du toit de la lucarne, en degrés ; par défaut 45 (jacobine, capucine, normande), 30
    /// (à fronton), un tiers du pan (rampante et trapèze, 5 au moins) ou 15 (chien-assis). Refusée pour
    /// `arched`, `oculus` et `vent`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0, "maximum" = 75))]
    pub slope_deg: Option<f64>,
    /// `roof` (défaut) : façade posée sur le pan, à `position`. `wall` : façade ramenée à
    /// l'aplomb de la face extérieure du mur, en face de `position`. `hanging` : lucarne pendante, sa
    /// façade se met au nu extérieur du mur de façade, qui monte jusqu'à elle. `recessed` :
    /// terrasse creusée dans le pan depuis `position`, façade au fond ; `kind` et `height_mm`
    /// sont alors sans effet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placement: Option<PlacementChoice>,
    /// Débord du toit d'une normande devant sa façade, en mm (300 par défaut, 2000 au
    /// plus).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0, max = 2000.0))]
    pub front_overhang_mm: Option<f64>,
    /// Fronton d'une lucarne `pediment` : `triangular` (défaut) ou `segmental` (cintré).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pediment: Option<PedimentShape>,
    /// Flèche du toit d'une lucarne `arched`, en mm : un quart de la largeur par défaut, la moitié
    /// au plus.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub rise_mm: Option<f64>,
    /// Profondeur en plan de la terrasse d'une lucarne `recessed`, en mm (1500 par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub depth_mm: Option<f64>,
    /// Sol de la terrasse au-dessus du plancher du niveau, en mm (0 par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub floor_mm: Option<f64>,
    /// Hauteur du garde-corps au-dessus du sol de la terrasse, en mm ; 0 ou absente : aucun.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub guard_height_mm: Option<f64>,
    /// Baie d'une lucarne pendante, créée dans le mur, ou de la façade du fond d'une rentrante ; au
    /// milieu de la lucarne.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bay: Option<BayInput>,
    /// Épaisseur des joues, en mm, prise vers l'intérieur ; moins de la moitié de la largeur. Refusée
    /// pour un trapèze et un outeau, qui n'ont pas de joue.
    /// Absente : une surface sans épaisseur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1.0, max = 1000.0))]
    pub cheek_thickness_mm: Option<f64>,
    /// Épaisseur de la façade, en mm, prise vers l'intérieur. Refusée pour un outeau.
    /// Absente : une surface sans épaisseur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1.0, max = 1000.0))]
    pub front_thickness_mm: Option<f64>,
    /// Épaisseur du petit toit, en mm, perpendiculaire à ses versants, sous sa face extérieure ; moins que
    /// la hauteur de la lucarne. Refusée pour une lucarne `recessed`.
    /// Absente : une surface sans épaisseur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1.0, max = 1000.0))]
    pub roof_thickness_mm: Option<f64>,
    /// Identifiant imposé (rejeu) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dormer_id: Option<ProjectId>,
}

/// Débord le plus grand d'une normande devant sa façade, en mm.
const MAX_FRONT_OVERHANG: f64 = 2000.0;

/// Refuse un réglage qui ne concerne pas la forme `kind`, ou hors bornes (S15.11).
fn check_shape(
    command: &str,
    kind: DormerKind,
    front_overhang: Option<f64>,
    pediment: Option<PedimentShape>,
    rise: Option<f64>,
    slope: Option<f64>,
) -> Result<(), CommandError> {
    if front_overhang
        .is_some_and(|v| kind != DormerKind::HalfHip || !(0.0..=MAX_FRONT_OVERHANG).contains(&v))
    {
        return Err(invalid(command, "/front_overhang_mm"));
    }
    if pediment.is_some() && kind != DormerKind::Pediment {
        return Err(invalid(command, "/pediment"));
    }
    if rise.is_some() && kind != DormerKind::Arched {
        return Err(invalid(command, "/rise_mm"));
    }
    if slope.is_some() && !sloped(kind) {
        return Err(invalid(command, "/slope_deg"));
    }
    Ok(())
}

/// Terrasse d'une lucarne rentrante : `before` avec les réglages donnés (S15.13).
fn terrace(
    command: &str,
    before: Option<Recess>,
    [depth, floor, guard]: [Option<f64>; 3],
) -> Result<Recess, CommandError> {
    let mut r = before.unwrap_or(Recess {
        depth: DEFAULT_TERRACE_DEPTH,
        floor: 0.0,
        guard_height: None,
        bay: None,
    });
    r.depth = depth.unwrap_or(r.depth);
    r.floor = floor.unwrap_or(r.floor);
    if let Some(h) = guard {
        r.guard_height = Some(h).filter(|h| *h != 0.0);
    }
    for (ok, path) in [
        (r.depth > 0.0 && r.depth.is_finite(), "/depth_mm"),
        (r.floor >= 0.0 && r.floor.is_finite(), "/floor_mm"),
        (
            r.guard_height.is_none_or(|h| h > 0.0 && h.is_finite()),
            "/guard_height_mm",
        ),
    ] {
        if !ok {
            return Err(invalid(command, path));
        }
    }
    Ok(r)
}

/// Profondeur par défaut d'une terrasse creusée dans le toit, en mm.
pub(crate) const DEFAULT_TERRACE_DEPTH: f64 = 1500.0;

/// Refuse les réglages d'une terrasse pour une lucarne qui n'est pas rentrante.
fn no_terrace(command: &str, given: [Option<f64>; 3]) -> Result<(), CommandError> {
    let paths = ["/depth_mm", "/floor_mm", "/guard_height_mm"];
    match given.iter().zip(paths).find(|(v, _)| v.is_some()) {
        Some((_, path)) => Err(invalid(command, path)),
        None => Ok(()),
    }
}

/// Baie de la façade du fond d'une rentrante : au plus aussi large qu'elle.
fn recess_bay(command: &str, d: &Dormer, b: &BayInput) -> Result<RecessBay, CommandError> {
    let sill = match b.kind {
        BayKind::Door => 0.0,
        BayKind::Window => b.sill_mm.unwrap_or(crate::opening::DEFAULT_SILL),
    };
    for (ok, path) in [
        (b.width_mm > 0.0 && b.width_mm.is_finite(), "/bay/width_mm"),
        (
            b.height_mm > 0.0 && b.height_mm.is_finite(),
            "/bay/height_mm",
        ),
        (sill >= 0.0 && sill.is_finite(), "/bay/sill_mm"),
        // Pas une ouverture du mur : aucun identifiant à elle.
        (b.opening_id.is_none(), "/bay/opening_id"),
    ] {
        if !ok {
            return Err(invalid(command, path));
        }
    }
    if b.width_mm > d.width {
        return Err(CommandError::new("bay_out_of_dormer")
            .param("dormer_id", d.id.to_string())
            .at("/bay"));
    }
    Ok(RecessBay {
        width: b.width_mm,
        height: b.height_mm,
        sill,
    })
}

/// Vrai si la forme a une pente à régler ; les toits courbes et l'outeau n'en ont pas (S15.12).
fn sloped(kind: DormerKind) -> bool {
    !matches!(
        kind,
        DormerKind::Arched | DormerKind::Oculus | DormerKind::Vent
    )
}

/// Refuse une flèche nulle ou plus haute que le demi-cercle (S15.12/REQ-08).
fn check_rise(command: &str, d: &Dormer) -> Result<(), CommandError> {
    match d.rise {
        Some(r) if !(r > 0.0 && r <= d.width / 2.0) => Err(invalid(command, "/rise_mm")),
        _ => Ok(()),
    }
}

/// Épaisseur la plus grande d'une paroi de lucarne, en mm.
const MAX_PANEL: f64 = 1000.0;

/// Contrôle les épaisseurs de la lucarne `d` (#761) : chacune concerne une paroi qu'elle a, et
/// laisse un vide à l'intérieur.
fn check_panels(command: &str, d: &Dormer) -> Result<(), CommandError> {
    let [roof, front, cheek] = plancraft_geom::roof::thicknesses(d);
    for (given, used, most, path) in [
        (
            d.cheek_thickness,
            cheek,
            d.width / 2.0,
            "/cheek_thickness_mm",
        ),
        (
            d.front_thickness,
            front,
            f64::INFINITY,
            "/front_thickness_mm",
        ),
        (d.roof_thickness, roof, d.height, "/roof_thickness_mm"),
    ] {
        if given.is_some_and(|t| used.is_none() || !(1.0..=MAX_PANEL).contains(&t) || t >= most) {
            return Err(invalid(command, path));
        }
    }
    Ok(())
}

/// Position demandée pour une lucarne (S15.10/REQ-04).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PlacementChoice {
    /// Sur le toit, à la position donnée.
    #[default]
    Roof,
    /// À l'aplomb du mur : façade au nu extérieur du mur qui porte le pan, au-dessus de l'égout.
    Wall,
    /// Pendante : la façade prolonge le mur, l'égout est interrompu.
    Hanging,
    /// Rentrante : terrasse creusée dans le toit, façade au fond (S15.13).
    Recessed,
}

impl PlacementChoice {
    /// Pose enregistrée : l'aplomb du mur est une position sur le toit comme une autre.
    fn stored(self) -> DormerPlacement {
        match self {
            Self::Roof | Self::Wall => DormerPlacement::Roof,
            Self::Hanging => DormerPlacement::Hanging,
            Self::Recessed => DormerPlacement::Recessed,
        }
    }
}

/// Nature de la baie d'une lucarne pendante.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BayKind {
    /// Fenêtre : un vantail, deux à partir de 1 m de large.
    Window,
    /// Porte-fenêtre, sans allège.
    Door,
}

/// Baie d'une lucarne pendante (S15.6/REQ-02) ; ses autres réglages se changent ensuite par
/// `opening.update`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BayInput {
    /// `window` ou `door` (porte-fenêtre).
    pub kind: BayKind,
    /// Largeur de tableau, en mm.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub width_mm: f64,
    /// Hauteur de baie, en mm.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub height_mm: f64,
    /// Allège d'une fenêtre depuis le plancher fini, en mm (950 par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub sill_mm: Option<f64>,
    /// Identifiant imposé (rejeu) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opening_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct DormerOutput {
    pub dormer_id: ProjectId,
    /// Baie créée dans le mur avec une lucarne pendante.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opening_id: Option<ProjectId>,
    /// Vrai si la pente réglée à la main a été remise d'office, le type ayant changé.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub slope_reset: bool,
}

pub struct DormerCreate;
impl CommandInfo for DormerCreate {
    type Input = DormerCreateInput;
    type Output = DormerOutput;
    const NAME: &'static str = "dormer.create";
    const SUMMARY_KEY: &'static str = "dormer-create-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "roof_not_found",
        "dormer_out_of_plane",
        "dormer_panels_too_thick",
        "roof_opening_overlap",
        "facade_wall_not_found",
        "bay_out_of_dormer",
        "opening_out_of_wall",
        "opening_overlap",
        "invalid_slope",
        "no_exterior_walls",
        "invalid_input",
    ];
    /// Lucarne pendante et sa fenêtre, à l'aplomb du mur.
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "roof_id": "01a24f84-4c00-7000-8000-000000000008", "plane_id": 0, "kind": "gable", "position": [4000, 0], "width_mm": 1400, "height_mm": 1200, "placement": "hanging", "bay": {"kind": "window", "width_mm": 1000, "height_mm": 1300}}"#,
        output: r#"{"dormer_id": "01a24f84-4c00-7000-8000-00000000000a", "opening_id": "01a24f84-4c00-7000-8000-00000000000b"}"#,
    }];
}

/// Pose la lucarne `d` (nouvelle ou modifiée) sur la toiture `(li, ri)` ; refusée si elle sort de
/// son pan.
fn put_dormer(
    p: &mut Project,
    doc: String,
    li: usize,
    ri: usize,
    d: Dormer,
    strict: bool,
) -> Result<Inverse, CommandError> {
    let inverse = restore_inverse(doc, &p.levels[li]);
    p.levels[li] = with_dormer(p, li, ri, d, strict)?;
    Ok(inverse)
}

/// Refuse l'objet `id` de la toiture calculée `g` s'il recouvre une lucarne ou une fenêtre de toit
/// qu'il ne recouvrait pas déjà avant la commande. `strict` est faux pendant un rejeu : l'historique
/// d'un projet d'avant ce contrôle doit se rejouer.
fn check_overlap(
    p: &Project,
    (li, ri): (usize, usize),
    g: &RoofGeometry,
    id: ProjectId,
    strict: bool,
) -> Result<(), CommandError> {
    let now = g.overlapped(id);
    if !strict || now.is_empty() {
        return Ok(());
    }
    let level = &p.levels[li];
    let before = geometry(p, level, &level.roofs[ri])?.overlapped(id);
    match now.iter().find(|x| !before.contains(x)) {
        Some(other) => {
            let e = CommandError::new("roof_opening_overlap").at("/position");
            Err(e.param("other_id", other.to_string()))
        }
        None => Ok(()),
    }
}

/// Niveau `li` avec la lucarne `d` sur sa toiture `ri`.
fn with_dormer(
    p: &Project,
    li: usize,
    ri: usize,
    d: Dormer,
    strict: bool,
) -> Result<Level, CommandError> {
    let mut level = p.levels[li].clone();
    let r = &mut level.roofs[ri];
    let (id, bay) = (d.id, d.opening_id);
    match r.dormers.iter().position(|x| x.id == id) {
        Some(k) => r.dormers[k] = d,
        None => r.dormers.push(d),
    }
    let g = geometry(p, &level, &level.roofs[ri])?;
    let Some(x) = g.dormers.iter().find(|x| x.id == id) else {
        return Err(CommandError::new("dormer_out_of_plane").param("dormer_id", id.to_string()));
    };
    if x.cramped {
        let e = CommandError::new("dormer_panels_too_thick");
        return Err(e.param("dormer_id", id.to_string()));
    }
    check_overlap(p, (li, ri), &g, id, strict)?;
    // Les autres baies du mur ne passent pas derrière une joue ; la sienne est contrôlée à part.
    if !strict {
        return Ok(level);
    }
    let [old, new] = [&p.levels[li], &level].map(|l| crate::wall_roof::cheeks(p, l));
    for w in &level.walls {
        for o in w.openings.iter().filter(|o| Some(o.id) != bay) {
            let before = Some((&old[..], o));
            if crate::wall_roof::cut_by_cheek(&p.wall_types, &new, w, o, before)
                .is_some_and(|x| x == id)
            {
                let e = CommandError::new("bay_out_of_dormer");
                return Err(e.param("dormer_id", id.to_string()));
            }
        }
    }
    Ok(level)
}

/// Mur de façade sous une lucarne pendante : rang dans le niveau, et abscisse de l'axe de la
/// lucarne le long de son tracé.
struct Facade {
    wall: usize,
    at: f64,
}

/// Ramène la lucarne `d`, pendante ou à l'aplomb du mur, au nu de son mur de façade (S15.6/REQ-01,
/// REQ-09 ; S15.10/REQ-04).
fn hang(p: &Project, li: usize, ri: usize, d: &mut Dormer) -> Result<Facade, CommandError> {
    let level = &p.levels[li];
    let g = geometry(p, level, &level.roofs[ri])?;
    let pan = g
        .pans
        .iter()
        .find(|x| x.edge == d.plane as usize)
        .ok_or_else(|| {
            CommandError::new("dormer_out_of_plane").param("dormer_id", d.id.to_string())
        })?;
    let (hung, w) = plancraft_geom::roof::hanging(p, level, d, pan, &g.outline[pan.edge])
        .ok_or_else(|| {
            CommandError::new("facade_wall_not_found")
                .param("roof_id", level.roofs[ri].id.to_string())
                .at("/position")
        })?;
    d.position = hung.position.map(|v| (v * 1000.0).round() / 1000.0);
    let len = w.length();
    let at = ((hung.position[0] - w.start[0]) * (w.end[0] - w.start[0])
        + (hung.position[1] - w.start[1]) * (w.end[1] - w.start[1]))
        / len;
    let wall = level.walls.iter().position(|x| x.id == w.id).unwrap_or(0);
    Ok(Facade { wall, at })
}

/// Pose la lucarne pendante `d` avec sa baie `o`, dans son mur `facade` (S15.6/REQ-02,
/// REQ-07) ; la baie doit tenir dans la lucarne (REQ-10).
fn put_hanging(
    (command, strict): (&str, bool),
    p: &mut Project,
    doc: String,
    (li, ri): (usize, usize),
    mut d: Dormer,
    facade: &Facade,
    o: Opening,
) -> Result<Inverse, CommandError> {
    if d.height_follows_bay {
        let mut level = p.levels[li].clone();
        for w in &mut level.walls {
            w.openings.retain(|x| x.id != o.id);
        }
        level.walls[facade.wall].openings.push(o.clone());
        let g = geometry(p, &level, &level.roofs[ri])?;
        d.height = own_height(p, &level, &g, &d).unwrap_or(d.height);
    }
    let (wall, half) = (facade.wall, d.width / 2.0);
    let clear = plancraft_geom::roof::clear_half(&d);
    // Une modification ne donne pas la baie : le refus porte sur ce qu'elle change.
    let bay_path = |e: CommandError| match command {
        DormerCreate::NAME => e.at("/bay"),
        _ => e,
    };
    let mut touched = bay_walls(&p.levels[li], std::iter::once(&d));
    touched.push(p.levels[li].walls[wall].id);
    let inverse = restore_with_walls(doc, &p.levels[li], &touched);
    let id = d.id;
    let mut level = with_dormer(p, li, ri, d, strict)?;
    for w in &mut level.walls {
        w.openings.retain(|x| x.id != o.id);
    }
    // Contrôle hors du projet : rien ne change si la baie ne convient pas.
    let g = geometry(p, &level, &level.roofs[ri])?;
    let w = &mut level.walls[wall];
    crate::opening::out_of_wall(&o, w.length()).map_err(bay_path)?;
    let [a, b] = o.span();
    let within = |half: f64| a >= facade.at - half - 1e-6 && b <= facade.at + half + 1e-6;
    // Un mur aussi haut que la lucarne n'est pas prolongé : la baie tient alors en lui.
    let fits = (within(half) && o.top() <= w.height + 1e-6)
        || g.rises
            .iter()
            .filter(|_| within(clear))
            .find(|r| r.dormer_id == id && r.wall_id == w.id)
            .and_then(|r| r.top_over(o.span()))
            .is_some_and(|z| o.top() <= z - level.elevation + 1e-6);
    if !fits {
        let e = CommandError::new("bay_out_of_dormer").param("dormer_id", id.to_string());
        return Err(bay_path(e));
    }
    crate::opening::check(command, w, &o, None, f64::INFINITY).map_err(bay_path)?;
    w.openings.push(o);
    p.levels[li] = level;
    Ok(inverse)
}

/// Baie d'une lucarne pendante, centrée sur elle : une vraie ouverture du mur, ouverte vers
/// l'intérieur.
fn bay(p: &Project, li: usize, f: &Facade, d: &Dormer, b: &BayInput, id: ProjectId) -> Opening {
    let w = &p.levels[li].walls[f.wall];
    let outside = plancraft_geom::WallFrame::of(w, &p.wall_types);
    // Côté extérieur : celui où tombe la façade de la lucarne.
    let o = (d.position[0] - outside.origin[0]) * outside.n[0]
        + (d.position[1] - outside.origin[1]) * outside.n[1];
    let left = (o - outside.hi).abs() < (o - outside.lo).abs();
    Opening {
        id,
        kind: match b.kind {
            BayKind::Door => OpeningKind::FrenchDoor,
            BayKind::Window if b.width_mm >= 1000.0 => OpeningKind::Double,
            BayKind::Window => OpeningKind::Single,
        },
        offset: f.at - b.width_mm / 2.0,
        width: b.width_mm,
        height: b.height_mm,
        hinge_side: Default::default(),
        opens_to: if left {
            WallSide::Right
        } else {
            WallSide::Left
        },
        frame: 0.0,
        sill: match b.kind {
            BayKind::Door => 0.0,
            BayKind::Window => b.sill_mm.unwrap_or(crate::opening::DEFAULT_SILL),
        },
        shutter: None,
        setting: Some(Default::default()),
        arch: None,
        lintel: None,
    }
}

impl DormerCreateInput {
    /// Lucarne demandée, contrôlée sans sa toiture : `position` est encore le point visé.
    pub(crate) fn draft(&self, id: ProjectId) -> Result<Dormer, CommandError> {
        let input = self;
        let start = || crate::roof_opening::start_size(input.kind)[1];
        let height = input.height_mm.unwrap_or_else(start);
        check_size(DormerCreate::NAME, input.width_mm, height)?;
        check_slope(input.slope_deg, "/slope_deg")?;
        check_shape(
            DormerCreate::NAME,
            input.kind,
            input.front_overhang_mm,
            input.pediment,
            input.rise_mm,
            input.slope_deg,
        )?;
        let placement = input.placement.unwrap_or_default().stored();
        if input.bay.is_some() && placement == DormerPlacement::Roof {
            return Err(invalid(DormerCreate::NAME, "/bay"));
        }
        // Une porte-fenêtre part du plancher : une allège serait ignorée sans le dire.
        let door = input.bay.as_ref().filter(|b| b.kind == BayKind::Door);
        if door.and_then(|b| b.sill_mm).is_some_and(|z| z != 0.0) {
            return Err(invalid(DormerCreate::NAME, "/bay/sill_mm"));
        }
        let mut d = Dormer {
            id,
            plane: input.plane_id,
            kind: input.kind,
            position: input.position,
            width: input.width_mm,
            height,
            height_follows_bay: input.height_mm.is_none(),
            slope_deg: input.slope_deg,
            placement,
            opening_id: None,
            front_overhang: input.front_overhang_mm,
            pediment: input.pediment,
            rise: input.rise_mm,
            recess: None,
            cheek_thickness: input.cheek_thickness_mm,
            front_thickness: input.front_thickness_mm,
            roof_thickness: input.roof_thickness_mm,
        };
        let given = [input.depth_mm, input.floor_mm, input.guard_height_mm];
        if placement == DormerPlacement::Recessed {
            let mut r = terrace(DormerCreate::NAME, None, given)?;
            let bay = input.bay.as_ref();
            r.bay = bay
                .map(|b| recess_bay(DormerCreate::NAME, &d, b))
                .transpose()?;
            d.recess = Some(r);
        } else {
            no_terrace(DormerCreate::NAME, given)?;
        }
        if d.recess.is_some() && d.rise.is_some() {
            return Err(invalid(DormerCreate::NAME, "/rise_mm"));
        }
        check_rise(DormerCreate::NAME, &d)?;
        check_panels(DormerCreate::NAME, &d)?;
        Ok(d)
    }
}

impl Mutation<Workspace> for DormerCreate {
    fn run(
        &self,
        input: DormerCreateInput,
        ws: &mut Workspace,
    ) -> Result<Done<DormerOutput>, CommandError> {
        let choice = input.placement.unwrap_or_default();
        let placement = choice.stored();
        let strict = !ws.replaying();
        let fresh = ws.new_id();
        let fresh_bay = input
            .bay
            .as_ref()
            .filter(|_| placement == DormerPlacement::Hanging)
            .map(|b| b.opening_id.unwrap_or_else(|| ws.new_id()));
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, ri) = find(p, input.roof_id).ok_or_else(|| roof_not_found(input.roof_id))?;
        let id = input.dormer_id.unwrap_or(fresh);
        if id_taken(p, id) {
            return Err(invalid(Self::NAME, "/dormer_id"));
        }
        if fresh_bay.is_some_and(|b| b == id || crate::opening::find(p, b).is_some()) {
            return Err(invalid(Self::NAME, "/bay/opening_id"));
        }
        let mut d = input.draft(id)?;
        d.opening_id = fresh_bay;
        if choice == PlacementChoice::Wall {
            hang(p, li, ri, &mut d)?;
        }
        let facade = match placement {
            DormerPlacement::Hanging => Some(hang(p, li, ri, &mut d)?),
            DormerPlacement::Roof | DormerPlacement::Recessed => None,
        };
        let inverse = match (facade, input.bay, fresh_bay) {
            (Some(f), Some(b), Some(bay_id)) => {
                let o = bay(p, li, &f, &d, &b, bay_id);
                put_hanging((Self::NAME, strict), p, input.doc, (li, ri), d, &f, o)?
            }
            _ => put_dormer(p, input.doc, li, ri, d, strict)?,
        };
        Ok(Done {
            output: DormerOutput {
                dormer_id: id,
                opening_id: fresh_bay,
                slope_reset: false,
            },
            inverse,
        })
    }

    fn recorded_input(&self, input: &Value, output: &DormerOutput) -> Value {
        let mut v = input.clone();
        v["dormer_id"] = Value::String(output.dormer_id.to_string());
        if let Some(id) = output.opening_id {
            v["bay"]["opening_id"] = Value::String(id.to_string());
        }
        v
    }
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DormerUpdateInput {
    /// Document visé.
    pub doc: String,
    pub dormer_id: ProjectId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plane_id: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<DormerKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub width_mm: Option<f64>,
    /// Hauteur de la façade au-dessus du pan, en mm ; `null` ou vide : une lucarne pendante suit sa fenêtre.
    /// Absente : gardée.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::template::present"
    )]
    #[schemars(with = "Option<f64>", extend("exclusiveMinimum" = 0))]
    pub height_mm: Option<Option<f64>>,
    /// Pente du toit de la lucarne, en degrés ; `null` ou vide : pente d'office de son type. Absente :
    /// gardée, ou d'office si `kind` change.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::template::present"
    )]
    #[schemars(with = "Option<f64>", extend("exclusiveMinimum" = 0, "maximum" = 75))]
    pub slope_deg: Option<Option<f64>>,
    /// `hanging` : la rend pendante. `recessed` : la creuse en terrasse. `roof` : la pose sur le
    /// pan. Une lucarne qui n'est plus pendante perd la baie créée avec elle dans le mur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placement: Option<PlacementChoice>,
    /// Débord du toit d'une normande devant sa façade, en mm (300 par défaut, 2000 au
    /// plus).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0, max = 2000.0))]
    pub front_overhang_mm: Option<f64>,
    /// Fronton d'une lucarne `pediment` : `triangular` (défaut) ou `segmental` (cintré).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pediment: Option<PedimentShape>,
    /// Flèche du toit d'une lucarne `arched`, en mm : un quart de la largeur par défaut, la moitié
    /// au plus.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub rise_mm: Option<f64>,
    /// Profondeur en plan de la terrasse d'une lucarne `recessed`, en mm (1500 par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub depth_mm: Option<f64>,
    /// Sol de la terrasse au-dessus du plancher du niveau, en mm (0 par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub floor_mm: Option<f64>,
    /// Hauteur du garde-corps au-dessus du sol de la terrasse, en mm ; 0 ou absente : aucun.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub guard_height_mm: Option<f64>,
    /// Épaisseur des joues, en mm, prise vers l'intérieur ; moins de la moitié de la largeur. Refusée
    /// pour un trapèze et un outeau, qui n'ont pas de joue.
    /// Absente : gardée ; `null` ou vide : retirée, la paroi redevient une surface.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::template::present"
    )]
    #[schemars(with = "Option<f64>", range(min = 1.0, max = 1000.0))]
    pub cheek_thickness_mm: Option<Option<f64>>,
    /// Épaisseur de la façade, en mm, prise vers l'intérieur. Refusée pour un outeau.
    /// Absente : gardée ; `null` ou vide : retirée, la paroi redevient une surface.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::template::present"
    )]
    #[schemars(with = "Option<f64>", range(min = 1.0, max = 1000.0))]
    pub front_thickness_mm: Option<Option<f64>>,
    /// Épaisseur du petit toit, en mm, perpendiculaire à ses versants, sous sa face extérieure ; moins que
    /// la hauteur de la lucarne. Refusée pour une lucarne `recessed`.
    /// Absente : gardée ; `null` ou vide : retirée, la paroi redevient une surface.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::template::present"
    )]
    #[schemars(with = "Option<f64>", range(min = 1.0, max = 1000.0))]
    pub roof_thickness_mm: Option<Option<f64>>,
}

pub struct DormerUpdate;
impl CommandInfo for DormerUpdate {
    type Input = DormerUpdateInput;
    type Output = DormerOutput;
    const NAME: &'static str = "dormer.update";
    const SUMMARY_KEY: &'static str = "dormer-update-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "dormer_not_found",
        "dormer_out_of_plane",
        "dormer_panels_too_thick",
        "roof_opening_overlap",
        "facade_wall_not_found",
        "bay_out_of_dormer",
        "opening_out_of_wall",
        "opening_overlap",
        "invalid_slope",
        "no_exterior_walls",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for DormerUpdate {
    fn run(
        &self,
        input: DormerUpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<DormerOutput>, CommandError> {
        check_slope(input.slope_deg.flatten(), "/slope_deg")?;
        // Un historique d'avant cette règle gardait la pente : son rejeu aussi.
        let replaying = ws.replaying();
        let strict = !replaying;
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, ri, di) =
            find_dormer(p, input.dormer_id).ok_or_else(|| dormer_not_found(input.dormer_id))?;
        let mut d = p.levels[li].roofs[ri].dormers[di].clone();
        d.plane = input.plane_id.unwrap_or(d.plane);
        let turned = input.kind.is_some_and(|k| k != d.kind);
        d.kind = input.kind.unwrap_or(d.kind);
        check_shape(
            Self::NAME,
            d.kind,
            input.front_overhang_mm,
            input.pediment,
            input.rise_mm,
            input.slope_deg.flatten(),
        )?;
        // Un réglage propre à l'ancienne forme disparaît avec elle.
        d.front_overhang = (input.front_overhang_mm.or(d.front_overhang))
            .filter(|_| d.kind == DormerKind::HalfHip);
        d.pediment = (input.pediment.or(d.pediment)).filter(|_| d.kind == DormerKind::Pediment);
        d.position = input.position.unwrap_or(d.position);
        d.width = input.width_mm.unwrap_or(d.width);
        if let Some(h) = input.height_mm {
            d.height = h.unwrap_or(d.height);
            d.height_follows_bay = h.is_none();
        }
        // La pente réglée valait pour l'ancien type : un autre repart de la sienne.
        let slope_reset =
            turned && !replaying && input.slope_deg.is_none() && d.slope_deg.is_some();
        d.slope_deg = match input.slope_deg {
            Some(slope) => slope,
            None if slope_reset => None,
            None => d.slope_deg,
        }
        .filter(|_| sloped(d.kind));
        d.placement = input.placement.map_or(d.placement, PlacementChoice::stored);
        // La flèche ne sert pas à une terrasse : elle s'efface avec le toit bombé.
        let recessed = d.placement == DormerPlacement::Recessed;
        if recessed && input.rise_mm.is_some() {
            return Err(invalid(Self::NAME, "/rise_mm"));
        }
        d.rise = (input.rise_mm.or(d.rise)).filter(|_| d.kind == DormerKind::Arched && !recessed);
        check_rise(Self::NAME, &d)?;
        check_size(Self::NAME, d.width, d.height)?;
        // Une épaisseur disparaît avec la paroi que la nouvelle forme n'a plus.
        let [roof, front, cheek] = plancraft_geom::roof::thicknesses(&d);
        d.cheek_thickness = input.cheek_thickness_mm.unwrap_or(cheek);
        d.front_thickness = input.front_thickness_mm.unwrap_or(front);
        d.roof_thickness = input.roof_thickness_mm.unwrap_or(roof);
        check_panels(Self::NAME, &d)?;
        if input.placement == Some(PlacementChoice::Wall) {
            hang(p, li, ri, &mut d)?;
        }
        let given = [input.depth_mm, input.floor_mm, input.guard_height_mm];
        d.recess = if d.placement == DormerPlacement::Recessed {
            Some(terrace(Self::NAME, d.recess.take(), given)?)
        } else {
            no_terrace(Self::NAME, given)?;
            None
        };
        if d.recess
            .as_ref()
            .and_then(|r| r.bay.as_ref())
            .is_some_and(|b| b.width > d.width)
        {
            return Err(CommandError::new("bay_out_of_dormer").param("dormer_id", d.id.to_string()));
        }
        let bay = d.opening_id.and_then(|id| crate::opening::find(p, id));
        let bay = bay.filter(|(bl, _, _)| *bl == li);
        let inverse = if d.placement != DormerPlacement::Hanging {
            let bays = bay_walls(&p.levels[li], std::iter::once(&d));
            let inverse = restore_with_walls(input.doc, &p.levels[li], &bays);
            let gone = d.clone();
            d.opening_id = None;
            let mut level = with_dormer(p, li, ri, d, strict)?;
            remove_bays(&mut level, std::slice::from_ref(&gone));
            p.levels[li] = level;
            inverse
        } else {
            let mut before = p.levels[li].roofs[ri].dormers[di].clone();
            let to = hang(p, li, ri, &mut d)?;
            match bay {
                // La baie garde sa place par rapport à l'axe de la lucarne.
                Some((_, wi, k)) => {
                    let mut o = p.levels[li].walls[wi].openings[k].clone();
                    let from = hang(p, li, ri, &mut before).ok().filter(|f| f.wall == wi);
                    o.offset = match from {
                        Some(f) => o.offset + to.at - f.at,
                        None => to.at - o.width / 2.0,
                    };
                    put_hanging((Self::NAME, strict), p, input.doc, (li, ri), d, &to, o)?
                }
                None => {
                    d.opening_id = None;
                    put_dormer(p, input.doc, li, ri, d, strict)?
                }
            }
        };
        Ok(Done {
            output: DormerOutput {
                dormer_id: input.dormer_id,
                opening_id: None,
                slope_reset,
            },
            inverse,
        })
    }

    fn recorded_input(&self, input: &Value, output: &DormerOutput) -> Value {
        let mut v = input.clone();
        if output.slope_reset {
            v["slope_deg"] = Value::Null;
        }
        v
    }
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DormerDeleteInput {
    /// Document visé.
    pub doc: String,
    pub dormer_id: ProjectId,
}

pub struct DormerDelete;
impl CommandInfo for DormerDelete {
    type Input = DormerDeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "dormer.delete";
    const SUMMARY_KEY: &'static str = "dormer-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "dormer_not_found"];
}

impl Mutation<Workspace> for DormerDelete {
    fn run(
        &self,
        input: DormerDeleteInput,
        ws: &mut Workspace,
    ) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, ri, di) =
            find_dormer(p, input.dormer_id).ok_or_else(|| dormer_not_found(input.dormer_id))?;
        let level = &mut p.levels[li];
        let bays = bay_walls(level, level.roofs[ri].dormers[di..=di].iter());
        let inverse = restore_with_walls(input.doc, level, &bays);
        let gone = level.roofs[ri].dormers.remove(di);
        remove_bays(level, std::slice::from_ref(&gone));
        Ok(Done {
            output: Nothing {},
            inverse,
        })
    }
}

// --- roof_window.* ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WindowPlaceInput {
    /// Document visé.
    pub doc: String,
    pub roof_id: ProjectId,
    /// Numéro du côté qui porte le pan percé.
    pub plane_id: u32,
    /// Centre de la fenêtre, en plan `[x, y]`.
    pub position: [f64; 2],
    /// Largeur le long de l'égout, en mm.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub width_mm: f64,
    /// Hauteur dans la pente, en mm.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub height_mm: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    /// `fixed` (défaut), `pivot` (à rotation), `top_hung` (à projection), `glazed_roof` (verrière
    /// fixe d'un seul tenant) ou `balcony` (fenêtre balcon : partie haute à projection, partie
    /// basse relevable).
    pub operation: Option<RoofWindowOperation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    /// Angle de l'ouvrant dessiné ouvert, de 0 à 45° ; refusé sur une fenêtre fixe ou une verrière.
    /// La partie basse d'une fenêtre balcon ouverte est verticale.
    #[schemars(range(min = 0.0, max = 45.0))]
    pub open_deg: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    /// Fenêtres identiques côte à côte le long de l'égout, de 1 (défaut) à 10. Pour une verrière,
    /// ses travées : par défaut, d'environ 750 mm.
    #[schemars(range(min = 1, max = 10))]
    pub columns: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    /// Fenêtres identiques superposées dans la pente, de 1 (défaut) à 10 ; 1 seul rang pour une
    /// verrière ou une fenêtre balcon.
    #[schemars(range(min = 1, max = 10))]
    pub rows: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    /// Écart entre deux cadres du groupe, dans le plan du pan, de 0 à 10 000 mm ; 100 par défaut.
    /// Refusé sur une fenêtre seule.
    #[schemars(range(min = 0.0, max = 10000.0))]
    pub gap_mm: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    /// Largeur des montants d'une verrière, en mm ; 50 par défaut.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub mullion_mm: Option<f64>,
    /// Identifiant imposé (rejeu) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct WindowOutput {
    pub window_id: ProjectId,
}

pub struct RoofWindowPlace;
impl CommandInfo for RoofWindowPlace {
    type Input = WindowPlaceInput;
    type Output = WindowOutput;
    const NAME: &'static str = "roof_window.place";
    const SUMMARY_KEY: &'static str = "roof-window-place-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "roof_not_found",
        "opening_out_of_plane",
        "roof_opening_overlap",
        "no_exterior_walls",
        "invalid_input",
    ];
}

/// Groupe `old` (une seule fenêtre s'il est absent) avec les réglages donnés.
fn grid(
    old: Option<RoofWindowGrid>,
    columns: Option<u32>,
    rows: Option<u32>,
    gap_mm: Option<f64>,
) -> RoofWindowGrid {
    let old = old.unwrap_or(RoofWindowGrid {
        columns: 1,
        rows: 1,
        gap: WINDOW_GAP,
    });
    RoofWindowGrid {
        columns: columns.unwrap_or(old.columns),
        rows: rows.unwrap_or(old.rows),
        gap: gap_mm.unwrap_or(old.gap),
    }
}

/// Vrai si la fenêtre a un ouvrant.
fn opens(operation: RoofWindowOperation) -> bool {
    !matches!(
        operation,
        RoofWindowOperation::Fixed | RoofWindowOperation::GlazedRoof
    )
}

/// Réglages propres à une verrière ou à une fenêtre balcon (S15.14) : montants qui tiennent dans
/// la largeur, un seul rang.
fn check_glazing(command: &str, w: &RoofWindow) -> Result<(), CommandError> {
    let glazed = w.operation == RoofWindowOperation::GlazedRoof;
    if glazed || w.mullion.is_some() {
        let columns = w.grid.map_or(1, |g| g.columns);
        let m = w.mullion.unwrap_or(plancraft_geom::roof::WINDOW_MULLION);
        let fits = m * f64::from(columns) < w.width / 2.0;
        if !(glazed && m > 0.0 && (fits || columns == 1 && w.mullion.is_none())) {
            let path = w.mullion.map_or("/columns", |_| "/mullion_mm");
            return Err(invalid(command, path));
        }
    }
    let one_row = glazed || w.operation == RoofWindowOperation::Balcony;
    if one_row && w.grid.is_some_and(|g| g.rows > 1) {
        return Err(invalid(command, "/rows"));
    }
    Ok(())
}

/// Un écart donné à une fenêtre seule ou à une verrière, d'un seul tenant, est refusé plutôt que
/// perdu.
fn check_gap(command: &str, w: &RoofWindow, gap_mm: Option<f64>) -> Result<(), CommandError> {
    let group = w.grid.is_some_and(|g| (g.columns, g.rows) != (1, 1))
        && w.operation != RoofWindowOperation::GlazedRoof;
    if gap_mm.is_some() && !group {
        return Err(invalid(command, "/gap_mm"));
    }
    Ok(())
}

/// Travées par défaut d'une verrière, d'environ 750 mm ; `None` pour une autre fenêtre.
fn default_bays(operation: RoofWindowOperation, width: f64) -> Option<u32> {
    (operation == RoofWindowOperation::GlazedRoof)
        .then(|| (width / 750.0).round().clamp(1.0, f64::from(MAX_WINDOWS)) as u32)
}

/// Pose la fenêtre `w` (nouvelle ou modifiée) sur la toiture `(li, ri)` ; refusée si elle sort de
/// son pan ou si son angle d'ouverture n'a pas de sens.
fn put_window(
    (command, strict): (&str, bool),
    p: &mut Project,
    doc: String,
    li: usize,
    ri: usize,
    mut w: RoofWindow,
) -> Result<Inverse, CommandError> {
    check_size(command, w.width, w.height)?;
    if let Some(a) = w.open_deg {
        let fixed = !opens(w.operation);
        if !(0.0..=MAX_OPEN_DEG).contains(&a) || (fixed && a > 0.0) {
            return Err(invalid(command, "/open_deg"));
        }
    }
    if let Some(g) = w.grid {
        for (n, field) in [(g.columns, "/columns"), (g.rows, "/rows")] {
            if !(1..=MAX_WINDOWS).contains(&n) {
                return Err(invalid(command, field));
            }
        }
        if !(0.0..=MAX_GAP).contains(&g.gap) {
            return Err(invalid(command, "/gap_mm"));
        }
    }
    check_glazing(command, &w)?;
    // Seule : rien à noter.
    w.grid = w.grid.filter(|g| (g.columns, g.rows) != (1, 1));
    // Fermée : rien à noter.
    w.open_deg = w.open_deg.filter(|a| *a > 0.0);
    let mut r = p.levels[li].roofs[ri].clone();
    let id = w.id;
    match r.windows.iter().position(|x| x.id == id) {
        Some(k) => r.windows[k] = w,
        None => r.windows.push(w),
    }
    let g = geometry(p, &p.levels[li], &r)?;
    if !g.windows.iter().any(|w| w.id == id) {
        return Err(CommandError::new("opening_out_of_plane").param("opening_id", id.to_string()));
    }
    check_overlap(p, (li, ri), &g, id, strict)?;
    let (_, inverse) = replace(p, doc, li, ri, r)?;
    Ok(inverse)
}

impl WindowPlaceInput {
    /// Fenêtre demandée, avant tout contrôle.
    pub(crate) fn draft(&self, id: ProjectId) -> RoofWindow {
        let input = self;
        let operation = input.operation.unwrap_or_default();
        RoofWindow {
            id,
            plane: input.plane_id,
            position: input.position,
            width: input.width_mm,
            height: input.height_mm,
            operation,
            open_deg: input.open_deg,
            grid: Some(grid(
                None,
                input.columns.or(default_bays(operation, input.width_mm)),
                input.rows,
                input.gap_mm,
            )),
            mullion: input.mullion_mm,
        }
    }
}

impl Mutation<Workspace> for RoofWindowPlace {
    fn run(
        &self,
        input: WindowPlaceInput,
        ws: &mut Workspace,
    ) -> Result<Done<WindowOutput>, CommandError> {
        let strict = !ws.replaying();
        let fresh = ws.new_id();
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, ri) = find(p, input.roof_id).ok_or_else(|| roof_not_found(input.roof_id))?;
        let id = input.window_id.unwrap_or(fresh);
        if id_taken(p, id) {
            return Err(invalid(Self::NAME, "/window_id"));
        }
        let w = input.draft(id);
        check_gap(Self::NAME, &w, input.gap_mm)?;
        let inverse = put_window((Self::NAME, strict), p, input.doc, li, ri, w)?;
        Ok(Done {
            output: WindowOutput { window_id: id },
            inverse,
        })
    }

    fn recorded_input(&self, input: &Value, output: &WindowOutput) -> Value {
        let mut v = input.clone();
        v["window_id"] = Value::String(output.window_id.to_string());
        v
    }
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WindowUpdateInput {
    /// Document visé.
    pub doc: String,
    pub window_id: ProjectId,
    /// Numéro du côté qui porte le pan percé.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plane_id: Option<u32>,
    /// Centre de la fenêtre, en plan `[x, y]`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<[f64; 2]>,
    /// Largeur le long de l'égout, en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub width_mm: Option<f64>,
    /// Hauteur dans la pente, en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub height_mm: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    /// `fixed` (défaut), `pivot` (à rotation), `top_hung` (à projection), `glazed_roof` (verrière
    /// fixe d'un seul tenant) ou `balcony` (fenêtre balcon : partie haute à projection, partie
    /// basse relevable).
    pub operation: Option<RoofWindowOperation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    /// Angle de l'ouvrant dessiné ouvert, de 0 à 45° ; refusé sur une fenêtre fixe ou une verrière.
    /// La partie basse d'une fenêtre balcon ouverte est verticale.
    #[schemars(range(min = 0.0, max = 45.0))]
    pub open_deg: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    /// Fenêtres identiques côte à côte le long de l'égout, de 1 (défaut) à 10. Pour une verrière,
    /// ses travées : par défaut, d'environ 750 mm.
    #[schemars(range(min = 1, max = 10))]
    pub columns: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    /// Fenêtres identiques superposées dans la pente, de 1 (défaut) à 10 ; 1 seul rang pour une
    /// verrière ou une fenêtre balcon.
    #[schemars(range(min = 1, max = 10))]
    pub rows: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    /// Écart entre deux cadres du groupe, dans le plan du pan, de 0 à 10 000 mm ; 100 par défaut.
    /// Refusé sur une fenêtre seule.
    #[schemars(range(min = 0.0, max = 10000.0))]
    pub gap_mm: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    /// Largeur des montants d'une verrière, en mm ; 50 par défaut.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub mullion_mm: Option<f64>,
}

pub struct RoofWindowUpdate;
impl CommandInfo for RoofWindowUpdate {
    type Input = WindowUpdateInput;
    type Output = WindowOutput;
    const NAME: &'static str = "roof_window.update";
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "window_id": "01a24f84-4c00-7000-8000-0000000000f1", "operation": "pivot", "open_deg": 30}"#,
        output: r#"{"window_id": "01a24f84-4c00-7000-8000-0000000000f1"}"#,
    }];
    const SUMMARY_KEY: &'static str = "roof-window-update-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "window_not_found",
        "opening_out_of_plane",
        "roof_opening_overlap",
        "no_exterior_walls",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for RoofWindowUpdate {
    fn run(
        &self,
        input: WindowUpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<WindowOutput>, CommandError> {
        let strict = !ws.replaying();
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, ri, wi) = find_window(p, input.window_id).ok_or_else(|| {
            CommandError::new("window_not_found")
                .param("window_id", input.window_id.to_string())
                .at("/window_id")
        })?;
        let mut w = p.levels[li].roofs[ri].windows[wi].clone();
        w.plane = input.plane_id.unwrap_or(w.plane);
        w.position = input.position.unwrap_or(w.position);
        w.width = input.width_mm.unwrap_or(w.width);
        w.height = input.height_mm.unwrap_or(w.height);
        let was_glazed = w.operation == RoofWindowOperation::GlazedRoof;
        w.operation = input.operation.unwrap_or(w.operation);
        // Une fenêtre qui devient fixe se referme.
        w.open_deg = input.open_deg.or(w.open_deg.filter(|_| opens(w.operation)));
        let glazed = w.operation == RoofWindowOperation::GlazedRoof;
        let mut columns = input.columns;
        if glazed != was_glazed {
            // Des travées ne deviennent pas des fenêtres, ni l'inverse.
            w.grid = None;
            w.mullion = None;
            columns = columns.or(default_bays(w.operation, w.width));
        }
        w.mullion = input.mullion_mm.or(w.mullion);
        w.grid = Some(grid(w.grid, columns, input.rows, input.gap_mm));
        check_gap(Self::NAME, &w, input.gap_mm)?;
        let inverse = put_window((Self::NAME, strict), p, input.doc, li, ri, w)?;
        Ok(Done {
            output: WindowOutput {
                window_id: input.window_id,
            },
            inverse,
        })
    }
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WindowDeleteInput {
    /// Document visé.
    pub doc: String,
    pub window_id: ProjectId,
}

pub struct RoofWindowDelete;
impl CommandInfo for RoofWindowDelete {
    type Input = WindowDeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "roof_window.delete";
    const SUMMARY_KEY: &'static str = "roof-window-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "opening_not_found"];
}

impl Mutation<Workspace> for RoofWindowDelete {
    fn run(
        &self,
        input: WindowDeleteInput,
        ws: &mut Workspace,
    ) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, ri, wi) =
            find_window(p, input.window_id).ok_or_else(|| opening_not_found(input.window_id))?;
        let level = &mut p.levels[li];
        let inverse = restore_inverse(input.doc, level);
        level.roofs[ri].windows.remove(wi);
        Ok(Done {
            output: Nothing {},
            inverse,
        })
    }
}

// --- Toiture en vue plan (S15.5) -------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PickInput {
    /// Document visé.
    pub doc: String,
    /// Niveau dont on cherche la toiture ; absent : la plus haute de tout le projet.
    #[serde(default)]
    pub level_id: Option<ProjectId>,
    /// Point du plan `[x, y]`, en mm.
    pub point: [f64; 2],
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct PickOutput {
    /// Toiture sous le point, absente s'il n'y en a pas.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub roof_id: Option<ProjectId>,
    /// Numéro du côté qui porte le pan sous le point.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plane_index: Option<u32>,
    /// Lucarne ou fenêtre de toit sous le point.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opening_id: Option<ProjectId>,
}

pub struct RoofPick;
impl CommandInfo for RoofPick {
    type Input = PickInput;
    type Output = PickOutput;
    const NAME: &'static str = "roof.pick";
    const SUMMARY_KEY: &'static str = "roof-pick-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "level_id": "01a24f84-4c00-7000-8000-000000000002", "point": [5000, 4000]}"#,
        output: r#"{}"#,
    }];
}

impl Query<Workspace> for RoofPick {
    fn run(&self, input: PickInput, ws: &Workspace) -> Result<PickOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let hit = match input.level_id {
            Some(id) => {
                let level = p
                    .levels
                    .iter()
                    .find(|l| l.id == id)
                    .ok_or_else(|| level_not_found(id))?;
                let roofs = plancraft_geom::roof::level_roofs(p, level);
                plancraft_geom::roof::pick(&roofs, input.point)
            }
            None => p
                .levels
                .iter()
                .flat_map(|l| plancraft_geom::roof::level_roofs(p, l))
                .filter_map(|g| Some((g.top_at(input.point)?, g.roof_id, g.pan_at(input.point)?)))
                .max_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, roof, pan)| (roof, pan)),
        };
        let opening = hit.and_then(|(roof, _)| {
            let level = (p.levels.iter()).find(|l| l.roofs.iter().any(|r| r.id == roof))?;
            let roofs = plancraft_geom::roof::level_roofs(p, level);
            let g = roofs.iter().find(|g| g.roof_id == roof)?;
            crate::roof_opening::at(g, input.point)
        });
        Ok(PickOutput {
            opening_id: opening,
            roof_id: hit.map(|h| h.0),
            plane_index: hit.map(|h| h.1 as u32),
        })
    }
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HandlesInput {
    /// Document visé.
    pub doc: String,
    pub roof_id: ProjectId,
}

/// Mouvement d'une poignée, compris par le moteur de poignées de l'application.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum HandleMotion {
    /// Glissement le long de `axis`.
    Slide,
    /// Rotation autour de `center`.
    Rotate,
}

/// Rôle d'une poignée de toiture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum HandleRole {
    /// Pente d'un pan (losange).
    Slope,
    /// Débord d'égout d'un côté (carré).
    Eave,
    /// Débord de rive d'un pignon (carré).
    Verge,
    /// Direction du faîtage (cercle de rotation).
    Ridge,
}

/// Unité de la valeur d'une poignée.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum HandleUnit {
    /// Longueur en mm (saisie avec unité possible).
    Length,
    /// Angle en degrés.
    Angle,
}

/// Poignée : contrat du moteur de poignées (S24.1) `{kind, point, axis?, command, field, step?,
/// input}`, complété de la valeur de départ (`base`), du facteur entre déplacement et valeur
/// (`scale`), des bornes (`range`) et, pour la toiture, du rôle et du pan ou côté visé.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct RoofHandleOut {
    pub kind: HandleMotion,
    /// Position de la poignée, en mm.
    pub point: [f64; 2],
    /// Direction où la valeur augmente (`slide`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub axis: Option<[f64; 2]>,
    /// Centre de rotation (`rotate`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub center: Option<[f64; 2]>,
    /// Commande appelée au relâchement.
    pub command: String,
    /// Champ d'entrée qui reçoit la valeur.
    pub field: String,
    /// Pas d'arrondi de la valeur.
    pub step: f64,
    /// Valeur au début du glissement : la valeur envoyée est absolue.
    pub base: f64,
    /// Valeur par mm de déplacement (`slide`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scale: Option<f64>,
    /// Bornes de la valeur ; au-delà, la borne est gardée et `range_error` signalé.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub range: Option<[f64; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub range_error: Option<String>,
    pub unit: HandleUnit,
    /// Autres valeurs de l'entrée de la commande.
    pub input: serde_json::Map<String, Value>,
    pub role: HandleRole,
    /// Numéro du côté qui porte le pan (`slope`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plane_index: Option<u32>,
    /// Numéro du côté du contour (`eave`, `verge`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub side: Option<u32>,
    /// Valeur courante (degrés ou mm).
    pub value: f64,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct HandlesOutput {
    pub handles: Vec<RoofHandleOut>,
}

/// Pente, en degrés, par mm de glissement d'une poignée de pente.
pub const SLOPE_PER_MM: f64 = 0.01;
/// Pas d'une poignée de pente, en degrés (REQ-06).
pub const SLOPE_STEP: f64 = 1.0;
/// Pas d'une poignée de débord, en mm (REQ-07).
pub const OVERHANG_STEP: f64 = 10.0;
/// Plus grand débord réglé à la poignée, en mm.
pub const OVERHANG_MAX: f64 = 5000.0;
/// Pas de la poignée de faîtage, en degrés (REQ-08).
pub const RIDGE_STEP: f64 = 15.0;

pub struct RoofHandles;
impl CommandInfo for RoofHandles {
    type Input = HandlesInput;
    type Output = HandlesOutput;
    const NAME: &'static str = "roof.handles";
    const SUMMARY_KEY: &'static str = "roof-handles-summary";
    const ERRORS: &'static [&'static str] =
        &["doc_not_found", "roof_not_found", "no_exterior_walls"];
}

impl Query<Workspace> for RoofHandles {
    fn run(&self, input: HandlesInput, ws: &Workspace) -> Result<HandlesOutput, CommandError> {
        use plancraft_geom::roof::HandleRole as R;
        let p = &ws.doc(&input.doc)?.project;
        let (li, ri) = find(p, input.roof_id).ok_or_else(|| roof_not_found(input.roof_id))?;
        let (level, r) = (&p.levels[li], &p.levels[li].roofs[ri]);
        let g = geometry(p, level, r)?;
        // Toiture simple : réglages d'ensemble (`roof.update`) ; par pans : réglages du côté
        // (`roof.plane.update`, numéros des côtés du vrai contour).
        let by_sides = !r.edges.is_empty();
        let mut base = serde_json::Map::new();
        base.insert("doc".into(), Value::String(input.doc.clone()));
        base.insert("roof_id".into(), Value::String(r.id.to_string()));
        let handles = g
            .handles(r.shape)
            .into_iter()
            .map(|h| {
                let mut inp = base.clone();
                let index = h.plane.or(h.side).map(|i| i as u32);
                let (command, field) = match (h.role, by_sides) {
                    (R::Slope, true) => ("roof.plane.update", "slope_deg"),
                    (R::Slope, false) => ("roof.update", "pitch_deg"),
                    (R::Eave, true) => ("roof.plane.update", "eave_overhang_mm"),
                    (R::Eave, false) => ("roof.update", "eave_overhang"),
                    (R::Verge, true) => ("roof.plane.update", "verge_overhang_mm"),
                    (R::Verge, false) => ("roof.update", "verge_overhang"),
                    (R::Ridge, _) => ("roof.update", "ridge_direction_deg"),
                };
                if command == "roof.plane.update" {
                    if let Some(i) = index {
                        inp.insert("plane_id".into(), Value::from(i));
                    }
                }
                let (kind, step, scale, range, unit) = match h.role {
                    R::Slope => (
                        HandleMotion::Slide,
                        SLOPE_STEP,
                        Some(SLOPE_PER_MM),
                        Some([if by_sides { 0.0 } else { 1.0 }, SLOPE_MAX]),
                        HandleUnit::Angle,
                    ),
                    R::Eave | R::Verge => (
                        HandleMotion::Slide,
                        OVERHANG_STEP,
                        None,
                        Some([0.0, OVERHANG_MAX]),
                        HandleUnit::Length,
                    ),
                    R::Ridge => (
                        HandleMotion::Rotate,
                        RIDGE_STEP,
                        None,
                        None,
                        HandleUnit::Angle,
                    ),
                };
                RoofHandleOut {
                    kind,
                    point: h.point,
                    axis: h.axis,
                    center: h.center,
                    command: command.into(),
                    field: field.into(),
                    step,
                    base: h.value,
                    scale,
                    range,
                    range_error: (h.role == R::Slope).then(|| "invalid_slope".into()),
                    unit,
                    input: inp,
                    role: match h.role {
                        R::Slope => HandleRole::Slope,
                        R::Eave => HandleRole::Eave,
                        R::Verge => HandleRole::Verge,
                        R::Ridge => HandleRole::Ridge,
                    },
                    plane_index: h.plane.map(|i| i as u32),
                    side: h.side.map(|i| i as u32),
                    value: h.value,
                }
            })
            .collect();
        Ok(HandlesOutput { handles })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(RoofGenerate)?;
    reg.register_mutation(RoofUpdate)?;
    reg.register_mutation(RoofDelete)?;
    reg.register_mutation(RoofRestore)?;
    reg.register_mutation(RoofEdgeSet)?;
    reg.register_mutation(RoofPlaneUpdate)?;
    reg.register_mutation(DormerCreate)?;
    reg.register_mutation(DormerUpdate)?;
    reg.register_mutation(DormerDelete)?;
    reg.register_mutation(RoofWindowPlace)?;
    reg.register_mutation(RoofWindowUpdate)?;
    reg.register_mutation(RoofWindowDelete)?;
    reg.register_query(RoofList)?;
    reg.register_query(RoofPick)?;
    reg.register_query(RoofHandles)?;
    crate::roof_check::register(reg)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// Une opération enregistrée avant la remise d'office de la pente la gardait : rejouée, elle la
    /// garde toujours.
    #[test]
    fn rejeu_d_un_ancien_changement_de_type() {
        let reg = crate::registry();
        let env = std::sync::Arc::new(crate::SystemEnv::with_data_dir(std::env::temp_dir()));
        let mut ws = Workspace::new(env);
        let run = |ws: &mut Workspace, name: &str, input: Value| {
            let out = reg.execute(name, input, ws);
            out.unwrap_or_else(|e| panic!("{name} : {e:?}")).output
        };
        let doc = run(&mut ws, "project.new", json!({ "name": "Toit" }))["doc"].clone();
        let level = ws.doc(doc.as_str().unwrap()).unwrap().project.levels[0].id;
        run(
            &mut ws,
            "wall.create",
            json!({ "doc": doc, "level_id": level, "points": [[0, 0], [9000, 0], [9000, 9000], [0, 9000]], "closed": true, "thickness": 200, "height": 2500 }),
        );
        let roof = run(
            &mut ws,
            "roof.generate",
            json!({ "doc": doc, "level_id": level, "shape": "gable", "pitch_deg": 45, "ridge_direction_deg": 0 }),
        )["roof_id"]
            .clone();
        let pick = json!({ "doc": doc, "point": [4500, 1200] });
        let plane = run(&mut ws, "roof.pick", pick)["plane_index"].clone();
        let dormer = run(
            &mut ws,
            "dormer.create",
            json!({ "doc": doc, "roof_id": roof, "plane_id": plane, "kind": "hip", "position": [4500, 1200], "width_mm": 1200, "height_mm": 900, "slope_deg": 40 }),
        )["dormer_id"]
            .clone();
        let input = json!({ "doc": doc, "dormer_id": dormer, "kind": "gable" });
        let old: DormerUpdateInput = serde_json::from_value(input).unwrap();
        let done = ws.as_replay(|ws| DormerUpdate.run(old, ws)).unwrap();
        assert!(!done.output.slope_reset);
        let p = &ws.doc(doc.as_str().unwrap()).unwrap().project;
        assert_eq!(p.levels[0].roofs[0].dormers[0].slope_deg, Some(40.0));
    }
}
