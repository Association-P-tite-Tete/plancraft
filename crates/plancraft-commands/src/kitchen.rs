//! Meubles de cuisine modulaires (S10.1) : `kitchen.cabinet.place`, `kitchen.cabinet.update`,
//! `kitchen.cabinet.delete`, `kitchen.run.create`, `kitchen.restore`, `kitchen.list`.
//!
//! Un meuble est un caisson paramétrique ([`Cabinet`]) d'un niveau : type, largeur, hauteur,
//! profondeur, hauteur de pose et façades. Hauteurs et profondeurs par défaut viennent du style de
//! cuisine (`data/kitchen/styles.json`) ; les largeurs standard aussi, mais toute largeur est
//! acceptée. Un meuble posé près d'un mur s'y adosse (REQ-08) et suit le mur quand il bouge ; il
//! se colle au meuble voisin du même mur s'il en est assez près.
//!
//! Un linéaire (`kitchen.run.create`) remplit une face de mur entre deux bornes avec le moins de
//! modules possible ; le reste, s'il y en a, devient un fileur dont la largeur reste entre le
//! minimum et le maximum du catalogue (REQ-06, REQ-07) : un reste trop petit fait choisir un
//! module plus étroit.
//!
//! Un meuble qui chevauche une ouverture, un autre meuble ou un mur est posé quand même ; le
//! conflit est signalé dans la sortie et dans `kitchen.list` (REQ-09).

use std::sync::OnceLock;

use plancraft_geom::WallFrame;
use plancraft_model::{
    Cabinet, CabinetFront, CabinetKind, ElecAnchor, FrontKind, FrontOpening, Level, Project,
    ProjectId, WallSide, WallType,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::file::Nothing;
use crate::project::Workspace;
use crate::room::{CommandSequence, SequenceInput};
use crate::wall::{invalid, level_not_found};
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

/// Jeu d'un chevauchement tenu pour un contact, en mm.
const TOUCH: f64 = 1.0;

// --- Catalogue -------------------------------------------------------------------------------

/// Rangée de meubles d'un style : hauteur, profondeur, hauteur de pose, socle.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Row {
    /// Hauteur du dessous au-dessus du sol fini, en mm.
    #[serde(default)]
    pub elevation: f64,
    pub height: f64,
    pub depth: f64,
    /// Hauteur du socle (plinthe), comprise dans la hauteur.
    #[serde(default)]
    pub plinth: f64,
}

/// Style de cuisine : dimensions par défaut des meubles bas, hauts et colonnes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Style {
    pub id: String,
    pub base: Row,
    pub wall: Row,
    pub tall: Row,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FillerLimits {
    pub min: f64,
    pub max: f64,
}

/// Catalogue des meubles (`data/kitchen/styles.json`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Catalog {
    #[serde(default)]
    pub comment: String,
    /// Largeurs standard proposées (REQ-03).
    pub widths: Vec<f64>,
    /// Largeurs de module d'un linéaire, à défaut de largeurs préférées.
    pub run_widths: Vec<f64>,
    pub filler: FillerLimits,
    /// Distance sous laquelle un meuble se colle à son voisin (REQ-08), en mm.
    pub snap: f64,
    pub styles: Vec<Style>,
}

/// Catalogue fourni.
pub fn catalog() -> &'static Catalog {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| {
        serde_json::from_str(include_str!("../../../data/kitchen/styles.json"))
            .expect("data/kitchen/styles.json valide")
    })
}

/// Style `id` (le premier du catalogue à défaut) ; `invalid_input` à `/style` s'il est inconnu.
fn style(command: &str, id: Option<&str>) -> Result<&'static Style, CommandError> {
    let styles = &catalog().styles;
    match id {
        None => Ok(&styles[0]),
        Some(id) => styles
            .iter()
            .find(|s| s.id == id)
            .ok_or_else(|| invalid(command, "/style")),
    }
}

/// Rangée de meubles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RowKind {
    Base,
    Wall,
    Tall,
}

/// Rangée d'un type de meuble (un fileur suit la rangée basse à défaut).
pub fn row_of(kind: CabinetKind) -> RowKind {
    match kind {
        CabinetKind::Wall => RowKind::Wall,
        CabinetKind::Tall => RowKind::Tall,
        _ => RowKind::Base,
    }
}

fn row(style: &Style, r: RowKind) -> Row {
    match r {
        RowKind::Base => style.base,
        RowKind::Wall => style.wall,
        RowKind::Tall => style.tall,
    }
}

fn kind_of_row(r: RowKind) -> CabinetKind {
    match r {
        RowKind::Base => CabinetKind::Base,
        RowKind::Wall => CabinetKind::Wall,
        RowKind::Tall => CabinetKind::Tall,
    }
}

/// Hauteur du socle d'un meuble posé au sol (celle de son style ; nulle pour un meuble haut ou
/// surélevé).
pub fn plinth(c: &Cabinet) -> f64 {
    if c.elevation > 0.0 {
        return 0.0;
    }
    let st = c
        .style
        .as_deref()
        .and_then(|id| catalog().styles.iter().find(|s| s.id == id))
        .unwrap_or(&catalog().styles[0]);
    let r = row(st, row_of(c.kind));
    r.plinth.min(c.height / 2.0)
}

/// Façades par défaut d'un meuble (REQ-10) : une porte jusqu'à 60 cm, deux au-delà (charnières
/// à gauche puis à droite) ; une colonne a deux étages de portes ; trois tiroirs pour un meuble à
/// tiroirs ; un fileur n'en a pas.
pub fn default_fronts(kind: CabinetKind, width: f64) -> Vec<CabinetFront> {
    let door = |opening| CabinetFront {
        kind: FrontKind::Door,
        opening,
    };
    let pair = if width > 600.0 {
        vec![door(FrontOpening::Left), door(FrontOpening::Right)]
    } else {
        vec![door(FrontOpening::Left)]
    };
    match kind {
        CabinetKind::Filler => Vec::new(),
        CabinetKind::Drawers => vec![
            CabinetFront {
                kind: FrontKind::Drawer,
                opening: FrontOpening::Pull,
            };
            3
        ],
        CabinetKind::Corner => vec![door(FrontOpening::Left)],
        CabinetKind::Tall => pair.iter().chain(&pair).cloned().collect(),
        _ => pair,
    }
}

fn check_fronts(
    command: &str,
    kind: CabinetKind,
    fronts: &[CabinetFront],
) -> Result<(), CommandError> {
    if kind == CabinetKind::Filler && !fronts.is_empty() {
        return Err(invalid(command, "/fronts"));
    }
    for (i, f) in fronts.iter().enumerate() {
        let ok = match f.kind {
            FrontKind::Drawer => f.opening == FrontOpening::Pull,
            FrontKind::Door => f.opening != FrontOpening::Pull,
        };
        if !ok {
            return Err(invalid(command, &format!("/fronts/{i}/opening")));
        }
    }
    Ok(())
}

fn positive(command: &str, v: Option<f64>, at: &str) -> Result<(), CommandError> {
    match v {
        Some(v) if !(v.is_finite() && v > 0.0) => Err(invalid(command, at)),
        _ => Ok(()),
    }
}

/// Nom du type de meuble dans la langue `lang`.
pub fn kind_name(lang: &str, kind: CabinetKind) -> String {
    let id = serde_json::to_value(kind)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default();
    crate::i18n::translate(
        lang,
        &format!("kitchen-cabinet-kind-{id}"),
        &serde_json::Map::new(),
    )
}

// --- Géométrie -------------------------------------------------------------------------------

/// Direction du devant d'un meuble tourné de `rotation_deg`.
fn front(rotation_deg: f64) -> [f64; 2] {
    crate::object::front(rotation_deg)
}

/// Point local `q` (+y = devant) d'un meuble dans le repère du niveau.
pub fn to_level(c: &Cabinet, q: [f64; 2]) -> [f64; 2] {
    let up = front(c.rotation_deg);
    let right = [up[1], -up[0]];
    [
        c.point[0] + right[0] * q[0] + up[0] * q[1],
        c.point[1] + right[1] * q[0] + up[1] * q[1],
    ]
}

/// Emprise du meuble en plan : ses quatre coins.
pub fn footprint(c: &Cabinet) -> [[f64; 2]; 4] {
    let (w, d) = (c.width / 2.0, c.depth / 2.0);
    [[-w, -d], [w, -d], [w, d], [-w, d]].map(|q| to_level(c, q))
}

/// Recouvrement de deux polygones convexes au-delà de `tol` (axes séparateurs).
pub(crate) fn overlap(a: &[[f64; 2]], b: &[[f64; 2]], tol: f64) -> bool {
    for poly in [a, b] {
        for i in 0..poly.len() {
            let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
            let n = [q[1] - p[1], p[0] - q[0]];
            let len = n[0].hypot(n[1]);
            if len == 0.0 {
                continue;
            }
            let proj = |pts: &[[f64; 2]]| {
                pts.iter().fold((f64::MAX, f64::MIN), |(lo, hi), r| {
                    let v = (r[0] * n[0] + r[1] * n[1]) / len;
                    (lo.min(v), hi.max(v))
                })
            };
            let (alo, ahi) = proj(a);
            let (blo, bhi) = proj(b);
            if ahi.min(bhi) - alo.max(blo) <= tol {
                return false;
            }
        }
    }
    true
}

fn spans_overlap(a: (f64, f64), b: (f64, f64)) -> bool {
    a.1.min(b.1) - a.0.max(b.0) > TOUCH
}

fn vertical(c: &Cabinet) -> (f64, f64) {
    (c.elevation, c.elevation + c.height)
}

/// Centre et orientation d'un meuble adossé à `a` (milieu du meuble à `a.offset`).
fn on_face(
    level: &Level,
    types: &[WallType],
    a: &ElecAnchor,
    size: [f64; 2],
) -> Option<([f64; 2], f64)> {
    crate::object::on_face(level, types, a, size)
}

/// Intervalle du meuble le long du tracé de son mur.
fn along(c: &Cabinet) -> Option<(f64, f64)> {
    c.wall
        .as_ref()
        .map(|a| (a.offset - c.width / 2.0, a.offset + c.width / 2.0))
}

/// Pose du meuble `c` (rangé à l'indice `skip` s'il est déjà dans le niveau) : sur la face `a`
/// si elle est donnée, sinon au point `point`, adossé à la face la plus proche s'il en est assez
/// près (REQ-08), puis collé au meuble voisin du même mur.
fn locate(
    level: &Level,
    types: &[WallType],
    c: &mut Cabinet,
    anchor: Option<ElecAnchor>,
    point: Option<[f64; 2]>,
    skip: Option<usize>,
) {
    let anchor = anchor.or_else(|| {
        let point = point?;
        crate::object::attach(level, types, point, [c.width, c.depth], None).map(|(a, _, _)| a)
    });
    match anchor {
        Some(mut a) => {
            // Collé au voisin (REQ-08) : même face, rangées qui se recouvrent.
            let snap = catalog().snap;
            let (lo, hi) = (a.offset - c.width / 2.0, a.offset + c.width / 2.0);
            let mut best: Option<f64> = None;
            for (i, n) in level.cabinets.iter().enumerate() {
                if Some(i) == skip || !spans_overlap(vertical(n), vertical(c)) {
                    continue;
                }
                let Some(na) = &n.wall else { continue };
                if na.wall_id != a.wall_id || na.side != a.side {
                    continue;
                }
                let (nlo, nhi) = (na.offset - n.width / 2.0, na.offset + n.width / 2.0);
                for shift in [nhi - lo, nlo - hi] {
                    if shift.abs() < snap && best.is_none_or(|b| shift.abs() < b.abs()) {
                        best = Some(shift);
                    }
                }
            }
            a.offset += best.unwrap_or(0.0);
            match on_face(level, types, &a, [c.width, c.depth]) {
                Some((center, rotation)) => {
                    c.point = center;
                    c.rotation_deg = rotation;
                    c.wall = Some(a);
                }
                None => c.wall = None,
            }
        }
        None => {
            if let Some(q) = point {
                c.point = q;
            }
            c.wall = None;
        }
    }
}

/// Ce que chevauche un meuble (REQ-09).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ConflictKind {
    Opening,
    Cabinet,
    Wall,
}

/// Conflit d'un meuble : ce qu'il chevauche.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Conflict {
    /// `cabinet_conflict`.
    pub code: &'static str,
    pub cabinet_id: ProjectId,
    pub kind: ConflictKind,
    /// Ouverture, meuble ou mur chevauché.
    pub object_id: ProjectId,
}

/// Conflits du meuble `ci` du niveau (REQ-09) : ouverture de son mur à la même hauteur, autre
/// meuble, autre mur.
pub fn conflicts(level: &Level, types: &[WallType], ci: usize) -> Vec<Conflict> {
    let c = &level.cabinets[ci];
    let mut out = Vec::new();
    let mut push = |kind, object_id| {
        out.push(Conflict {
            code: "cabinet_conflict",
            cabinet_id: c.id,
            kind,
            object_id,
        })
    };
    let fp = footprint(c);
    if let (Some(a), Some(span)) = (&c.wall, along(c)) {
        if let Some(w) = level.walls.iter().find(|w| w.id == a.wall_id) {
            for o in &w.openings {
                if spans_overlap(span, (o.offset, o.offset + o.width))
                    && spans_overlap(vertical(c), (o.sill, o.sill + o.height))
                {
                    push(ConflictKind::Opening, o.id);
                }
            }
        }
    }
    for (i, n) in level.cabinets.iter().enumerate() {
        if i != ci && spans_overlap(vertical(n), vertical(c)) && overlap(&fp, &footprint(n), TOUCH)
        {
            push(ConflictKind::Cabinet, n.id);
        }
    }
    for w in &level.walls {
        let f = WallFrame::of(w, types);
        let len = w.length();
        let rect = [
            f.at(0.0, f.lo),
            f.at(len, f.lo),
            f.at(len, f.hi),
            f.at(0.0, f.hi),
        ];
        if overlap(&fp, &rect, TOUCH) {
            push(ConflictKind::Wall, w.id);
        }
    }
    out
}

/// Conflits des meubles `ids` du niveau `li`.
fn conflicts_of(p: &Project, li: usize, ids: &[ProjectId]) -> Vec<Conflict> {
    let level = &p.levels[li];
    level
        .cabinets
        .iter()
        .enumerate()
        .filter(|(_, c)| ids.contains(&c.id))
        .flat_map(|(i, _)| conflicts(level, &p.wall_types, i))
        .collect()
}

// --- Linéaire --------------------------------------------------------------------------------

/// Modules d'un linéaire de `length` mm (REQ-05 à REQ-07) : le moins de modules possible parmi
/// `widths` (des plus larges aux plus étroits), puis le plus petit reste ; le reste est nul ou
/// devient un fileur entre `limits.min` et `limits.max`. Si rien ne tombe juste, le module voisin
/// du fileur (le dernier) prend une largeur de `standard` (REQ-07). `None` si rien ne va.
pub fn fill(
    length: f64,
    widths: &[f64],
    standard: &[f64],
    limits: FillerLimits,
) -> Option<(Vec<f64>, Option<f64>)> {
    if let Some(found) = fill_with(length, widths, limits) {
        return Some(found);
    }
    let mut best: Option<(Vec<f64>, Option<f64>)> = None;
    let mut extra: Vec<f64> = standard.to_vec();
    extra.sort_by(|a, b| b.total_cmp(a));
    for s in extra {
        if s >= length {
            continue;
        }
        let Some((mut modules, rest)) = fill_with(length - s, widths, limits) else {
            continue;
        };
        modules.push(s);
        let key = |m: &Vec<f64>, r: Option<f64>| (m.len(), r.unwrap_or(0.0));
        if best
            .as_ref()
            .is_none_or(|(m, r)| key(&modules, rest) < key(m, *r))
        {
            best = Some((modules, rest));
        }
    }
    best
}

fn fill_with(length: f64, widths: &[f64], limits: FillerLimits) -> Option<(Vec<f64>, Option<f64>)> {
    let mut ws: Vec<usize> = widths
        .iter()
        .filter(|w| w.is_finite() && **w >= 1.0)
        .map(|w| w.round() as usize)
        .collect();
    ws.sort_unstable_by(|a, b| b.cmp(a));
    ws.dedup();
    if ws.is_empty() || !length.is_finite() || length <= 0.0 {
        return None;
    }
    let n = length.floor() as usize;
    // Nombre minimal de modules pour chaque total.
    let mut count = vec![usize::MAX; n + 1];
    count[0] = 0;
    for t in 1..=n {
        for &w in &ws {
            if w <= t && count[t - w] != usize::MAX {
                count[t] = count[t].min(count[t - w] + 1);
            }
        }
    }
    let mut best: Option<(usize, f64, usize)> = None;
    for (t, &k) in count.iter().enumerate().skip(1) {
        if k == usize::MAX {
            continue;
        }
        let rest = length - t as f64;
        let ok = rest < 0.5 || (rest >= limits.min - 1e-9 && rest <= limits.max + 1e-9);
        if ok && best.is_none_or(|(bk, br, _)| (k, rest) < (bk, br)) {
            best = Some((k, rest, t));
        }
    }
    let (_, rest, mut t) = best?;
    let mut modules = Vec::new();
    while t > 0 {
        let w = ws
            .iter()
            .copied()
            .find(|&w| w <= t && count[t - w] != usize::MAX && count[t - w] + 1 == count[t])?;
        modules.push(w as f64);
        t -= w;
    }
    Some((modules, (rest >= 0.5).then_some(rest)))
}

// --- Recherche, annulation -------------------------------------------------------------------

fn cabinet_not_found(id: ProjectId) -> CommandError {
    CommandError::new("cabinet_not_found")
        .param("cabinet_id", id.to_string())
        .at("/cabinet_id")
}

fn find(p: &Project, id: ProjectId) -> Result<(usize, usize), CommandError> {
    p.levels
        .iter()
        .enumerate()
        .find_map(|(li, l)| {
            l.cabinets
                .iter()
                .position(|c| c.id == id)
                .map(|ci| (li, ci))
        })
        .ok_or_else(|| cabinet_not_found(id))
}

fn exists(p: &Project, id: ProjectId) -> bool {
    p.levels
        .iter()
        .any(|l| l.cabinets.iter().any(|c| c.id == id))
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    pub doc: String,
    pub level_id: ProjectId,
    /// Meubles du niveau, tels quels.
    pub cabinets: Vec<Cabinet>,
}

pub(crate) fn restore(doc: String, level_id: ProjectId, cabinets: Vec<Cabinet>) -> Inverse {
    Inverse::new(
        KitchenRestore::NAME,
        RestoreInput {
            doc,
            level_id,
            cabinets,
        },
    )
}

/// Suite de toute commande modifiante (REQ-08) : les meubles adossés aux murs qui ont bougé
/// suivent leur face ; ceux dont le mur a disparu restent en place, sans accroche.
pub fn follow_walls(before: &Workspace, after: &mut Workspace) -> Vec<(String, Inverse)> {
    let mut steps = Vec::new();
    for (name, doc) in after.docs.iter_mut() {
        let p = &mut doc.project;
        let old = before.docs.get(name).map(|d| &d.project);
        let types = p.wall_types.clone();
        let types_changed = old.is_none_or(|o| o.wall_types != p.wall_types);
        for level in p.levels.iter_mut() {
            if !level.cabinets.iter().any(|c| c.wall.is_some()) {
                continue;
            }
            let prev = old.and_then(|o| o.levels.iter().find(|l| l.id == level.id));
            if prev.is_some_and(|pl| !types_changed && pl.walls == level.walls) {
                continue;
            }
            let moved: Vec<ProjectId> = level
                .cabinets
                .iter()
                .filter(|c| {
                    c.wall
                        .as_ref()
                        .is_some_and(|a| crate::elec::wall_changed(prev, level, types_changed, a))
                })
                .map(|c| c.id)
                .collect();
            let old = (
                level.cabinets.clone(),
                level.worktops.clone(),
                level.appliances.clone(),
            );
            crate::lining_pose::settle_cabinets(level, &types, |id| moved.contains(&id));
            let Some(prev) = prev else { continue };
            let mut push = |step| steps.push((name.clone(), step));
            if level.cabinets != old.0 {
                push(restore(name.clone(), prev.id, prev.cabinets.clone()));
            }
            // Découpes et appareils posés qui ont suivi leur meuble.
            if level.worktops != old.1 {
                push(crate::worktop::restore(
                    name.clone(),
                    prev.id,
                    prev.worktops.clone(),
                ));
            }
            if level.appliances != old.2 {
                push(crate::appliance::restore(
                    name.clone(),
                    prev.id,
                    prev.appliances.clone(),
                    None,
                ));
            }
        }
    }
    steps
}

// --- kitchen.cabinet.place -------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlaceInput {
    pub doc: String,
    pub level_id: ProjectId,
    pub kind: CabinetKind,
    /// Largeur en mm : standard (`kitchen.list` en donne la liste) ou libre (REQ-03).
    pub width_mm: f64,
    /// Mur auquel adosser le meuble. Avec `offset`, le meuble se pose sur la face `side` ; sinon
    /// sur la face de ce mur la plus proche de `point`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall_id: Option<ProjectId>,
    /// Face du mur (avec `wall_id` et `offset`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<WallSide>,
    /// Distance en mm entre le départ du tracé du mur et le bord du meuble le plus proche du
    /// départ (avec `wall_id`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<f64>,
    /// Centre voulu de l'emprise en mm ; près d'un mur, le meuble s'y adosse.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub point: Option<[f64; 2]>,
    /// Orientation d'un meuble libre (0 : le devant regarde vers +y).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation_deg: Option<f64>,
    /// Façades ; par défaut celles du type (REQ-10).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fronts: Option<Vec<CabinetFront>>,
    /// Hauteur en mm ; par défaut celle de la rangée dans le style (REQ-04).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<f64>,
    /// Profondeur en mm ; par défaut celle du style.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth: Option<f64>,
    /// Hauteur du dessous au-dessus du sol en mm ; par défaut celle du style (meubles hauts).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elevation: Option<f64>,
    /// Rangée d'un fileur (`base` par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row: Option<RowKind>,
    /// Style de cuisine (`standard` par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    /// Identifiant imposé (rejeu de l'historique).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cabinet_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CabinetOutput {
    pub cabinet_id: ProjectId,
    /// Centre posé.
    pub point: [f64; 2],
    pub rotation_deg: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wall_id: Option<ProjectId>,
    /// Conflits du meuble (REQ-09) ; le meuble est posé quand même.
    pub warnings: Vec<Conflict>,
}

fn output(p: &Project, li: usize, ci: usize) -> CabinetOutput {
    let c = &p.levels[li].cabinets[ci];
    CabinetOutput {
        cabinet_id: c.id,
        point: c.point,
        rotation_deg: c.rotation_deg,
        wall_id: c.wall.as_ref().map(|a| a.wall_id),
        warnings: conflicts(&p.levels[li], &p.wall_types, ci),
    }
}

pub struct KitchenCabinetPlace;
impl CommandInfo for KitchenCabinetPlace {
    type Input = PlaceInput;
    type Output = CabinetOutput;
    const NAME: &'static str = "kitchen.cabinet.place";
    const SUMMARY_KEY: &'static str = "kitchen-cabinet-place-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "level_not_found",
        "wall_not_found",
        "invalid_input",
    ];
}

/// Position demandée d'un meuble.
struct Wanted {
    wall_id: Option<ProjectId>,
    side: Option<WallSide>,
    offset: Option<f64>,
    point: Option<[f64; 2]>,
}

/// Accroche demandée : `wall_id` + `offset` + `side` ; `wall_id` + `point` : face la plus proche
/// de ce mur. Contrôle le mur.
fn requested_anchor(
    command: &str,
    level: &Level,
    types: &[WallType],
    want: Wanted,
    width: f64,
) -> Result<Option<ElecAnchor>, CommandError> {
    let Wanted {
        wall_id,
        side,
        offset,
        point,
    } = want;
    let Some(id) = wall_id else {
        if offset.is_some() {
            return Err(invalid(command, "/wall_id"));
        }
        return Ok(None);
    };
    let w = level.walls.iter().find(|w| w.id == id).ok_or_else(|| {
        CommandError::new("wall_not_found")
            .param("wall_id", id.to_string())
            .at("/wall_id")
    })?;
    match (offset, point) {
        (Some(o), _) => {
            let side = side.ok_or_else(|| invalid(command, "/side"))?;
            if !o.is_finite() || o < -0.5 || o + width > w.length() + 0.5 {
                return Err(invalid(command, "/offset"));
            }
            Ok(Some(ElecAnchor {
                wall_id: id,
                offset: o + width / 2.0,
                side,
            }))
        }
        (None, Some(q)) => {
            Ok(crate::elec::nearest_face(level, types, q, Some(id)).map(|(_, a, _)| a))
        }
        (None, None) => Err(invalid(command, "/offset")),
    }
}

impl Mutation<Workspace> for KitchenCabinetPlace {
    fn run(
        &self,
        input: PlaceInput,
        ws: &mut Workspace,
    ) -> Result<Done<CabinetOutput>, CommandError> {
        positive(Self::NAME, Some(input.width_mm), "/width_mm")?;
        positive(Self::NAME, input.height, "/height")?;
        positive(Self::NAME, input.depth, "/depth")?;
        if input.elevation.is_some_and(|e| !e.is_finite() || e < 0.0) {
            return Err(invalid(Self::NAME, "/elevation"));
        }
        if input.row.is_some() && input.kind != CabinetKind::Filler {
            return Err(invalid(Self::NAME, "/row"));
        }
        if input.wall_id.is_none() && input.point.is_none() {
            return Err(invalid(Self::NAME, "/point"));
        }
        let fronts = input
            .fronts
            .clone()
            .unwrap_or_else(|| default_fronts(input.kind, input.width_mm));
        check_fronts(Self::NAME, input.kind, &fronts)?;
        let st = style(Self::NAME, input.style.as_deref())?;
        let fresh = ws.new_id();
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let li = p
            .levels
            .iter()
            .position(|l| l.id == input.level_id)
            .ok_or_else(|| level_not_found(input.level_id))?;
        let id = input.cabinet_id.unwrap_or(fresh);
        if exists(p, id) {
            return Err(invalid(Self::NAME, "/cabinet_id"));
        }
        let r = row(st, input.row.unwrap_or(row_of(input.kind)));
        let mut c = Cabinet {
            id,
            kind: input.kind,
            point: input.point.unwrap_or_default(),
            rotation_deg: input.rotation_deg.unwrap_or(0.0),
            width: input.width_mm,
            depth: input.depth.unwrap_or(r.depth),
            height: input.height.unwrap_or(r.height),
            elevation: input.elevation.unwrap_or(r.elevation),
            wall: None,
            fronts,
            run_id: None,
            style: input.style.clone(),
        };
        let level = &p.levels[li];
        let anchor = requested_anchor(
            Self::NAME,
            level,
            &p.wall_types,
            Wanted {
                wall_id: input.wall_id,
                side: input.side,
                offset: input.offset,
                point: input.point,
            },
            c.width,
        )?;
        locate(level, &p.wall_types, &mut c, anchor, input.point, None);
        let before = p.levels[li].cabinets.clone();
        p.levels[li].cabinets.push(c);
        let ci = p.levels[li].cabinets.len() - 1;
        Ok(Done {
            output: output(p, li, ci),
            inverse: restore(input.doc, input.level_id, before),
        })
    }

    fn recorded_input(&self, input: &Value, output: &CabinetOutput) -> Value {
        let mut v = input.clone();
        v["cabinet_id"] = Value::String(output.cabinet_id.to_string());
        v
    }
}

// --- kitchen.cabinet.update ------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateInput {
    pub doc: String,
    pub cabinet_id: ProjectId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<CabinetKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width_mm: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elevation: Option<f64>,
    /// Nouvelles façades ; un nouveau type sans façades prend celles du type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fronts: Option<Vec<CabinetFront>>,
    /// Nouvelle accroche (comme `kitchen.cabinet.place`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall_id: Option<ProjectId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<WallSide>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<f64>,
    /// Nouveau centre voulu.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub point: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation_deg: Option<f64>,
}

pub struct KitchenCabinetUpdate;
impl CommandInfo for KitchenCabinetUpdate {
    type Input = UpdateInput;
    type Output = CabinetOutput;
    const NAME: &'static str = "kitchen.cabinet.update";
    const SUMMARY_KEY: &'static str = "kitchen-cabinet-update-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "cabinet_not_found",
        "wall_not_found",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for KitchenCabinetUpdate {
    fn run(
        &self,
        input: UpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<CabinetOutput>, CommandError> {
        positive(Self::NAME, input.width_mm, "/width_mm")?;
        positive(Self::NAME, input.height, "/height")?;
        positive(Self::NAME, input.depth, "/depth")?;
        if input.elevation.is_some_and(|e| !e.is_finite() || e < 0.0) {
            return Err(invalid(Self::NAME, "/elevation"));
        }
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, ci) = find(p, input.cabinet_id)?;
        let level_id = p.levels[li].id;
        let before = p.levels[li].cabinets.clone();
        let mut c = before[ci].clone();
        if let Some(k) = input.kind {
            c.kind = k;
        }
        if let Some(w) = input.width_mm {
            c.width = w;
        }
        if let Some(h) = input.height {
            c.height = h;
        }
        if let Some(d) = input.depth {
            c.depth = d;
        }
        if let Some(e) = input.elevation {
            c.elevation = e;
        }
        if let Some(r) = input.rotation_deg {
            c.rotation_deg = r;
        }
        match input.fronts {
            Some(f) => c.fronts = f,
            None if input.kind.is_some() => c.fronts = default_fronts(c.kind, c.width),
            None => {}
        }
        check_fronts(Self::NAME, c.kind, &c.fronts)?;
        let level = &p.levels[li];
        let moved = input.wall_id.is_some() || input.offset.is_some() || input.point.is_some();
        let anchor = if moved {
            requested_anchor(
                Self::NAME,
                level,
                &p.wall_types,
                Wanted {
                    wall_id: input.wall_id,
                    side: input.side,
                    offset: input.offset,
                    point: input.point,
                },
                c.width,
            )?
        } else {
            c.wall.clone()
        };
        locate(level, &p.wall_types, &mut c, anchor, input.point, Some(ci));
        let level = &mut p.levels[li];
        let old = (level.worktops.clone(), level.appliances.clone());
        level.cabinets[ci] = c;
        // L'évier, sa découpe et l'électroménager suivent leur meuble.
        crate::lining_pose::carry(level, &before);
        let inverse = if (&level.worktops, &level.appliances) == (&old.0, &old.1) {
            restore(input.doc, level_id, before)
        } else {
            let steps = vec![
                restore(input.doc.clone(), level_id, before),
                crate::appliance::restore(input.doc.clone(), level_id, old.1, Some(old.0)),
            ];
            let doc = input.doc;
            Inverse::new(CommandSequence::NAME, SequenceInput { doc, steps })
        };
        Ok(Done {
            output: output(p, li, ci),
            inverse,
        })
    }
}

// --- kitchen.cabinet.delete ------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    pub doc: String,
    pub cabinet_id: ProjectId,
}

pub struct KitchenCabinetDelete;
impl CommandInfo for KitchenCabinetDelete {
    type Input = DeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "kitchen.cabinet.delete";
    const SUMMARY_KEY: &'static str = "kitchen-cabinet-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "cabinet_not_found"];
}

impl Mutation<Workspace> for KitchenCabinetDelete {
    fn run(&self, input: DeleteInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, ci) = find(p, input.cabinet_id)?;
        let level_id = p.levels[li].id;
        let before = p.levels[li].cabinets.clone();
        p.levels[li].cabinets.remove(ci);
        Ok(Done {
            output: Nothing {},
            inverse: restore(input.doc, level_id, before),
        })
    }
}

// --- kitchen.restore -------------------------------------------------------------------------

pub struct KitchenRestore;
impl CommandInfo for KitchenRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "kitchen.restore";
    const SUMMARY_KEY: &'static str = "kitchen-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

impl Mutation<Workspace> for KitchenRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let level = p
            .levels
            .iter_mut()
            .find(|l| l.id == input.level_id)
            .ok_or_else(|| level_not_found(input.level_id))?;
        let before = std::mem::replace(&mut level.cabinets, input.cabinets);
        Ok(Done {
            output: Nothing {},
            inverse: restore(input.doc, input.level_id, before),
        })
    }
}

// --- kitchen.run.create ----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RunInput {
    pub doc: String,
    pub wall_id: ProjectId,
    /// Face du mur garnie.
    pub side: WallSide,
    /// Bornes du linéaire, en mm le long du tracé du mur depuis son départ.
    pub from: f64,
    pub to: f64,
    /// Rangée : `base`, `wall` ou `tall`.
    pub kind: RowKind,
    /// Largeurs de module à utiliser ; par défaut 30, 40, 45, 50, 60, 80 et 90 cm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preferred_widths: Option<Vec<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    /// Identifiants imposés (rejeu) : linéaire, puis meubles dans l'ordre de pose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_id: Option<ProjectId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cabinet_ids: Option<Vec<ProjectId>>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Filler {
    pub cabinet_id: ProjectId,
    pub width: f64,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct RunOutput {
    pub run_id: ProjectId,
    /// Modules posés, du départ vers la fin, fileur compris (en dernier).
    pub cabinet_ids: Vec<ProjectId>,
    /// Largeur de chaque module (hors fileur).
    pub widths: Vec<f64>,
    pub fillers: Vec<Filler>,
    pub warnings: Vec<Conflict>,
}

pub struct KitchenRunCreate;
impl CommandInfo for KitchenRunCreate {
    type Input = RunInput;
    type Output = RunOutput;
    const NAME: &'static str = "kitchen.run.create";
    const SUMMARY_KEY: &'static str = "kitchen-run-create-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "wall_not_found",
        "run_too_short",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for KitchenRunCreate {
    fn run(&self, input: RunInput, ws: &mut Workspace) -> Result<Done<RunOutput>, CommandError> {
        let st = style(Self::NAME, input.style.as_deref())?;
        let widths = match &input.preferred_widths {
            Some(w) if w.is_empty() || w.iter().any(|x| !x.is_finite() || *x < 1.0) => {
                return Err(invalid(Self::NAME, "/preferred_widths"))
            }
            Some(w) => w.clone(),
            None => catalog().run_widths.clone(),
        };
        let p = &ws.doc(&input.doc)?.project;
        let (li, w) = p
            .levels
            .iter()
            .enumerate()
            .find_map(|(li, l)| {
                l.walls
                    .iter()
                    .find(|w| w.id == input.wall_id)
                    .map(|w| (li, w))
            })
            .ok_or_else(|| {
                CommandError::new("wall_not_found")
                    .param("wall_id", input.wall_id.to_string())
                    .at("/wall_id")
            })?;
        let len = w.length();
        if !(input.from.is_finite() && input.from >= -0.5) {
            return Err(invalid(Self::NAME, "/from"));
        }
        if !(input.to.is_finite() && input.to <= len + 0.5 && input.to > input.from) {
            return Err(invalid(Self::NAME, "/to"));
        }
        let length = input.to - input.from;
        let limits = catalog().filler;
        let (modules, filler) =
            fill(length, &widths, &catalog().widths, limits).ok_or_else(|| {
                CommandError::new("run_too_short")
                    .param("length", (length * 10.0).round() / 10.0)
                    .param("min", widths.iter().copied().fold(f64::MAX, f64::min))
                    .at("/to")
            })?;
        let count = modules.len() + usize::from(filler.is_some());
        let ids: Vec<ProjectId> = match &input.cabinet_ids {
            Some(ids) if ids.len() != count => return Err(invalid(Self::NAME, "/cabinet_ids")),
            Some(ids) => ids.clone(),
            None => (0..count).map(|_| ws.new_id()).collect(),
        };
        let run_id = input.run_id.unwrap_or_else(|| ws.new_id());
        let p = &mut ws.doc_mut(&input.doc)?.project;
        if ids.iter().any(|id| exists(p, *id)) {
            return Err(invalid(Self::NAME, "/cabinet_ids"));
        }
        let r = row(st, input.kind);
        let level_id = p.levels[li].id;
        let before = p.levels[li].cabinets.clone();
        let mut at = input.from;
        let mut pieces: Vec<(CabinetKind, f64)> = modules
            .iter()
            .map(|w| (kind_of_row(input.kind), *w))
            .collect();
        if let Some(f) = filler {
            pieces.push((CabinetKind::Filler, f));
        }
        for ((kind, width), id) in pieces.iter().zip(&ids) {
            let a = ElecAnchor {
                wall_id: input.wall_id,
                offset: at + width / 2.0,
                side: input.side,
            };
            at += width;
            let (point, rotation_deg) =
                on_face(&p.levels[li], &p.wall_types, &a, [*width, r.depth])
                    .ok_or_else(|| invalid(Self::NAME, "/wall_id"))?;
            p.levels[li].cabinets.push(Cabinet {
                id: *id,
                kind: *kind,
                point,
                rotation_deg,
                width: *width,
                depth: r.depth,
                height: r.height,
                elevation: r.elevation,
                wall: Some(a),
                fronts: default_fronts(*kind, *width),
                run_id: Some(run_id),
                style: input.style.clone(),
            });
        }
        let warnings = conflicts_of(p, li, &ids);
        Ok(Done {
            output: RunOutput {
                run_id,
                widths: modules,
                fillers: filler
                    .map(|f| Filler {
                        cabinet_id: ids[count - 1],
                        width: f,
                    })
                    .into_iter()
                    .collect(),
                cabinet_ids: ids,
                warnings,
            },
            inverse: restore(input.doc, level_id, before),
        })
    }

    fn recorded_input(&self, input: &Value, output: &RunOutput) -> Value {
        let mut v = input.clone();
        v["run_id"] = Value::String(output.run_id.to_string());
        v["cabinet_ids"] = serde_json::to_value(&output.cabinet_ids).unwrap_or_default();
        v
    }
}

// --- kitchen.list ----------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    pub doc: String,
    #[serde(default)]
    pub level_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedCabinet {
    pub cabinet_id: ProjectId,
    pub level_id: ProjectId,
    pub kind: CabinetKind,
    /// Nom du type dans la langue du projet.
    pub name: String,
    pub width: f64,
    pub height: f64,
    pub depth: f64,
    pub elevation: f64,
    pub point: [f64; 2],
    pub rotation_deg: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wall_id: Option<ProjectId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub side: Option<WallSide>,
    /// Bord du meuble le plus proche du départ du mur, en mm le long du tracé.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offset: Option<f64>,
    pub fronts: Vec<CabinetFront>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run_id: Option<ProjectId>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub conflicts: Vec<Conflict>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    pub cabinets: Vec<ListedCabinet>,
    /// Plans de travail (S10.2), avec contour, joints, découpes et crédence calculés.
    pub worktops: Vec<crate::worktop::ListedWorktop>,
    /// Matériaux du catalogue des plans de travail (S10.2).
    pub worktop_materials: Vec<crate::worktop::ListedMaterial>,
    /// Électroménager (S10.3), avec ses besoins électriques et en eau.
    pub appliances: Vec<crate::appliance::ListedAppliance>,
    /// Largeurs standard (REQ-03).
    pub standard_widths: Vec<f64>,
    /// Styles de cuisine.
    pub styles: Vec<Style>,
}

pub struct KitchenList;
impl CommandInfo for KitchenList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "kitchen.list";
    const SUMMARY_KEY: &'static str = "kitchen-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

impl Query<Workspace> for KitchenList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        if let Some(id) = input.level_id {
            if !p.levels.iter().any(|l| l.id == id) {
                return Err(level_not_found(id));
            }
        }
        let lang = crate::notes::language(p);
        let mut cabinets = Vec::new();
        let mut worktops = Vec::new();
        let mut appliances = Vec::new();
        for level in &p.levels {
            if input.level_id.is_some_and(|id| id != level.id) {
                continue;
            }
            worktops.extend(crate::worktop::listed(p, level));
            appliances.extend(crate::appliance::listed(&lang, level));
            for (i, c) in level.cabinets.iter().enumerate() {
                cabinets.push(ListedCabinet {
                    cabinet_id: c.id,
                    level_id: level.id,
                    kind: c.kind,
                    name: kind_name(&lang, c.kind),
                    width: c.width,
                    height: c.height,
                    depth: c.depth,
                    elevation: c.elevation,
                    point: c.point,
                    rotation_deg: c.rotation_deg,
                    wall_id: c.wall.as_ref().map(|a| a.wall_id),
                    side: c.wall.as_ref().map(|a| a.side),
                    offset: along(c).map(|(lo, _)| (lo * 100.0).round() / 100.0),
                    fronts: c.fronts.clone(),
                    run_id: c.run_id,
                    conflicts: conflicts(level, &p.wall_types, i),
                });
            }
        }
        Ok(ListOutput {
            cabinets,
            worktops,
            worktop_materials: crate::worktop::materials(&lang),
            appliances,
            standard_widths: catalog().widths.clone(),
            styles: catalog().styles.clone(),
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(KitchenCabinetPlace)?;
    reg.register_mutation(KitchenCabinetUpdate)?;
    reg.register_mutation(KitchenCabinetDelete)?;
    reg.register_mutation(KitchenRestore)?;
    reg.register_mutation(KitchenRunCreate)?;
    reg.register_query(KitchenList)?;
    crate::worktop::register(reg)?;
    crate::appliance::register(reg)?;
    crate::kitchen_services::register(reg)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMITS: FillerLimits = FillerLimits {
        min: 30.0,
        max: 100.0,
    };

    #[test]
    fn remplissage() {
        let w = &catalog().run_widths;
        let s = &catalog().widths;
        let (m, f) = fill(3000.0, w, s, LIMITS).unwrap();
        assert_eq!(m.iter().sum::<f64>(), 3000.0);
        assert_eq!(f, None);
        assert!(m.len() <= 4, "{m:?}");
        let (m, f) = fill(2470.0, w, s, LIMITS).unwrap();
        assert_eq!(m.iter().sum::<f64>() + f.unwrap(), 2470.0);
        // Reste de 20 avec trois grands modules : un module plus étroit, fileur d'au moins 30.
        let (m, f) = fill(2420.0, w, s, LIMITS).unwrap();
        let f = f.unwrap();
        assert!((30.0..=100.0).contains(&f), "{m:?} {f}");
        assert_eq!(m.iter().sum::<f64>() + f, 2420.0);
        assert!(fill(120.0, w, s, LIMITS).is_none());
    }

    #[test]
    fn recouvrement() {
        let a = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        let b = [[10.0, 0.0], [20.0, 0.0], [20.0, 10.0], [10.0, 10.0]];
        let c = [[5.0, 5.0], [15.0, 5.0], [15.0, 15.0], [5.0, 15.0]];
        assert!(!overlap(&a, &b, TOUCH));
        assert!(overlap(&a, &c, TOUCH));
    }
}
