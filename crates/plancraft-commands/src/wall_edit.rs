//! Édition des murs (S03.11) : `wall.split`, `wall.join`, `wall.extend`, `wall.offset`, et leur
//! annulation commune `wall.edit_restore`.
//!
//! Baies, niches, doublages, accroches (appareils, objets muraux, meubles, désordres) et élévations
//! intérieures et zones de revêtement suivent les murs modifiés (REQ-02, REQ-12). Quand le départ d'un mur bouge, les
//! éléments repérés depuis ce départ gardent leur place dans le plan : leur distance est
//! recalculée. Les pièces et planchers liés se recalculent après la commande
//! ([`crate::room::after_mutation`], REQ-13), qui ajoute aussi leur remise à l'annulation.

use std::collections::BTreeMap;

use plancraft_geom::wall_edit::{
    along, at, collinear, direction, line_intersection, offset_chain, round, round_point,
    segment_distance,
};
use plancraft_geom::{Point, TOLERANCE};
use plancraft_model::{
    Cabinet, Defect, ElecAnchor, ElecDevice, Elevation, Finishes, HingeSide, Level, Lining,
    ObjectPhase, PlacedObject, Project, ProjectId, Wall, WallAlignment, WallFinishZone, WallShape,
    WallSide, ZoneSegment,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::material::shift_motif;
use crate::project::Workspace;
use crate::wall::{invalid, level_not_found, locate, wall_not_found};
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Registry};

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(WallSplit)?;
    reg.register_mutation(WallJoin)?;
    reg.register_mutation(WallExtend)?;
    reg.register_mutation(WallOffset)?;
    reg.register_mutation(WallEditRestore)
}

// --- Outils communs --------------------------------------------------------------------------

fn swap_side(s: WallSide) -> WallSide {
    match s {
        WallSide::Left => WallSide::Right,
        WallSide::Right => WallSide::Left,
    }
}

fn swap_hinge(h: HingeSide) -> HingeSide {
    match h {
        HingeSide::Start => HingeSide::End,
        HingeSide::End => HingeSide::Start,
    }
}

/// Écart d'épaisseur admis au raccord de deux murs d'épaisseur variable, en mm.
const THICKNESS_TOLERANCE: f64 = 0.02;

fn dist(a: Point, b: Point) -> f64 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

/// Accroches au mur de tous les éléments d'un niveau.
fn anchors(level: &mut Level) -> Vec<&mut ElecAnchor> {
    let mut v: Vec<&mut ElecAnchor> = Vec::new();
    v.extend(level.objects.iter_mut().filter_map(|o| o.wall.as_mut()));
    v.extend(
        level
            .electrical_devices
            .iter_mut()
            .filter_map(|d| d.wall.as_mut()),
    );
    v.extend(level.cabinets.iter_mut().filter_map(|c| c.wall.as_mut()));
    v.extend(level.hvac.iter_mut().filter_map(|e| e.wall.as_mut()));
    v
}

/// Désordres rattachés au mur `wall_id` (S24.19).
fn defect_anchors(
    defects: &mut [Defect],
    wall_id: ProjectId,
) -> impl Iterator<Item = &mut ElecAnchor> {
    defects
        .iter_mut()
        .filter_map(|d| d.wall.as_mut())
        .filter(move |a| a.wall_id == wall_id)
}

fn swap_alignment(a: WallAlignment) -> WallAlignment {
    match a {
        WallAlignment::Center => WallAlignment::Center,
        WallAlignment::Left => WallAlignment::Right,
        WallAlignment::Right => WallAlignment::Left,
    }
}

/// Épaisseurs au départ et à la fin d'un mur (S03.7 : épaisseur variable).
fn end_thicknesses(w: &Wall) -> [f64; 2] {
    let end = w.shape.as_ref().and_then(|s| s.thickness_end);
    [w.thickness, end.unwrap_or(w.thickness)]
}

/// Pose les épaisseurs aux deux extrémités ; la forme disparaît quand elle ne dit plus rien.
fn set_end_thicknesses(w: &mut Wall, [start, end]: [f64; 2]) {
    w.thickness = start;
    let mut shape = w.shape.take().unwrap_or_default();
    shape.thickness_end = ((start - end).abs() > 1e-6).then_some(end);
    w.shape = (shape != WallShape::default()).then_some(shape);
}

/// Épaisseurs aux distances `from` et `to` d'un mur de longueur `len`, tenues entre ses
/// extrémités : un mur raccourci garde sa pente, un mur prolongé garde l'épaisseur de son bout.
fn thicknesses_between(w: &Wall, len: f64, from: f64, to: f64) -> [f64; 2] {
    let [a, b] = end_thicknesses(w);
    [from, to].map(|s| {
        let t = (s / len).clamp(0.0, 1.0);
        if t == 0.0 {
            a
        } else if t == 1.0 {
            b
        } else {
            round(a + (b - a) * t)
        }
    })
}

/// Zones de revêtement d'un niveau : chaque morceau posé sur le mur `wall_id` est remplacé par
/// ceux que rend `f` ; les morceaux qui se touchent sur une même face n'en font plus qu'un.
fn map_segments(
    level: &mut Level,
    wall_id: ProjectId,
    mut f: impl FnMut(&ZoneSegment) -> Vec<ZoneSegment>,
) {
    for z in &mut level.wall_finish_zones {
        if !z.segments.iter().any(|s| s.wall_id == wall_id) {
            continue;
        }
        let mut out: Vec<ZoneSegment> = Vec::new();
        for s in &z.segments {
            let parts = if s.wall_id == wall_id {
                f(s)
            } else {
                vec![s.clone()]
            };
            for part in parts {
                match out.last_mut() {
                    Some(o)
                        if o.wall_id == part.wall_id
                            && o.side == part.side
                            && part.start <= o.end + TOLERANCE
                            && o.start <= part.end + TOLERANCE =>
                    {
                        o.start = o.start.min(part.start);
                        o.end = o.end.max(part.end);
                    }
                    _ => out.push(part),
                }
            }
        }
        z.segments = out;
    }
}

/// Intervalle d'un doublage le long de son mur.
fn lining_range(l: &Lining, len: f64) -> [f64; 2] {
    [l.from.unwrap_or(0.0), l.to.unwrap_or(len)]
}

/// Pose l'intervalle d'un doublage ; les bouts qui touchent les extrémités du mur sont omis.
fn set_lining_range(l: &mut Lining, [f, t]: [f64; 2], len: f64) {
    l.from = (f > 1e-6).then(|| round(f));
    l.to = (t < len - 1e-6).then(|| round(t));
}

/// Contrôle des baies et niches d'un mur après modification de son tracé.
fn check_fits(p: &Project, w: &Wall) -> Result<(), CommandError> {
    let len = w.length();
    for o in &w.openings {
        crate::opening::out_of_wall(o, len).map_err(|e| {
            e.param("wall_id", w.id.to_string())
                .param("opening_id", o.id.to_string())
        })?;
    }
    for n in &w.niches {
        crate::niche::fits(w, &p.wall_types, n)
            .map_err(|e| e.param("wall_id", w.id.to_string()))?;
    }
    Ok(())
}

/// Donne au mur `wall_id` du niveau `li` un nouveau tracé ; baies, niches, doublages partiels et
/// accroches gardent leur place dans le plan (projection sur le nouveau tracé). Refuse avec
/// `opening_out_of_wall` si une baie ou une niche sort du mur (REQ-15).
fn reshape(
    p: &mut Project,
    li: usize,
    wall_id: ProjectId,
    start: Point,
    end: Point,
) -> Result<(), CommandError> {
    let (start, end) = (round_point(start), round_point(end));
    let len = dist(start, end);
    if len < TOLERANCE {
        return Err(CommandError::new("wall_too_short").param("length", len));
    }
    let level = &mut p.levels[li];
    let w = level
        .walls
        .iter_mut()
        .find(|w| w.id == wall_id)
        .expect("mur trouvé");
    let old_len = w.length();
    let old = [w.start, w.end];
    let delta = along(w.start, start, end);
    for o in &mut w.openings {
        o.offset = round(o.offset + delta);
    }
    for n in &mut w.niches {
        n.offset = round(n.offset + delta);
    }
    for l in &mut w.linings {
        if l.from.is_none() && l.to.is_none() {
            continue;
        }
        let [f, t] = lining_range(l, old_len);
        let r = [(f + delta).clamp(0.0, len), (t + delta).clamp(0.0, len)];
        if r[1] - r[0] < TOLERANCE {
            return Err(CommandError::new("opening_out_of_wall")
                .param("length", len)
                .param("lining_id", l.id.to_string()));
        }
        set_lining_range(l, r, len);
    }
    let t = thicknesses_between(w, old_len, -delta, len - delta);
    set_end_thicknesses(w, t);
    w.start = start;
    w.end = end;
    // Zones de revêtement : un bord posé sur une extrémité du mur la suit.
    for z in &mut level.wall_finish_zones {
        for s in z.segments.iter_mut().filter(|s| s.wall_id == wall_id) {
            let (from, to) = (s.start <= 1e-6, s.end >= old_len - 1e-6);
            s.start = if from {
                0.0
            } else {
                round((s.start + delta).clamp(0.0, len))
            };
            s.end = if to {
                len
            } else {
                round((s.end + delta).clamp(0.0, len))
            };
            if s.end - s.start < TOLERANCE {
                return Err(CommandError::new("opening_out_of_wall")
                    .param("length", len)
                    .param("zone_id", z.id.to_string()));
            }
        }
    }
    for a in anchors(level).into_iter().filter(|a| a.wall_id == wall_id) {
        a.offset = round((a.offset + delta).clamp(0.0, len));
    }
    for a in defect_anchors(&mut p.defects, wall_id) {
        a.offset = round(a.offset + delta);
    }
    // Un voisin entraîné par `wall.offset` pivote : la direction de prise de vue tourne avec lui.
    crate::defect::turn_views(&mut p.defects, wall_id, old, [start, end]);
    let w = p.levels[li]
        .walls
        .iter()
        .find(|w| w.id == wall_id)
        .expect("mur trouvé")
        .clone();
    check_fits(p, &w)
}

/// Fusionne les doublages identiques dont les intervalles se touchent.
fn merge_linings(linings: Vec<(Lining, [f64; 2])>, len: f64) -> Vec<Lining> {
    let mut out: Vec<(Lining, [f64; 2])> = Vec::new();
    for (l, r) in linings {
        let same = |o: &Lining| {
            o.side == l.side
                && o.mode == l.mode
                && o.insulation == l.insulation
                && o.air_gap == l.air_gap
                && o.board == l.board
        };
        if let Some((_, or)) = out.iter_mut().find(|(o, or)| {
            same(o) && (or[1] - r[0]).abs() <= TOLERANCE
                || same(o) && (r[1] - or[0]).abs() <= TOLERANCE
        }) {
            *or = [or[0].min(r[0]), or[1].max(r[1])];
        } else {
            out.push((l, r));
        }
    }
    out.into_iter()
        .map(|(mut l, r)| {
            set_lining_range(&mut l, r, len);
            l
        })
        .collect()
}

/// Identifiants imposés au rejeu, sinon tirés.
fn take_ids(
    ws: &Workspace,
    recorded: Option<Vec<ProjectId>>,
    needed: usize,
    cmd: &str,
) -> Result<Vec<ProjectId>, CommandError> {
    match recorded {
        Some(ids) if ids.len() == needed => Ok(ids),
        Some(_) => Err(invalid(cmd, "/new_ids")),
        None => Ok((0..needed).map(|_| ws.new_id()).collect()),
    }
}

// --- Annulation ------------------------------------------------------------------------------

/// État remis par `wall.edit_restore` : murs et éléments accrochés d'un niveau, et les tables du
/// projet qui nomment des murs.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    pub doc: String,
    pub level_id: ProjectId,
    pub walls: Vec<Wall>,
    pub objects: Vec<PlacedObject>,
    pub electrical_devices: Vec<ElecDevice>,
    pub cabinets: Vec<Cabinet>,
    pub elevations: Vec<Elevation>,
    pub object_layers: BTreeMap<ProjectId, ProjectId>,
    pub phases: BTreeMap<ProjectId, ObjectPhase>,
    pub finishes: Finishes,
    /// Zones de revêtement mural du niveau (S03.9).
    #[serde(default)]
    pub wall_finish_zones: Vec<WallFinishZone>,
    /// Équipements de chauffage et de ventilation du niveau (S19.1) ; absents d'un historique
    /// plus ancien, ils restent alors tels quels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hvac: Option<Vec<plancraft_model::HvacEquipment>>,
}

fn snapshot(doc: &str, p: &Project, li: usize) -> RestoreInput {
    let l = &p.levels[li];
    RestoreInput {
        doc: doc.to_owned(),
        level_id: l.id,
        walls: l.walls.clone(),
        objects: l.objects.clone(),
        electrical_devices: l.electrical_devices.clone(),
        cabinets: l.cabinets.clone(),
        elevations: p.elevations.clone(),
        object_layers: p.object_layers.clone(),
        phases: p.phases.clone(),
        finishes: p.finishes.clone(),
        wall_finish_zones: l.wall_finish_zones.clone(),
        hvac: Some(l.hvac.clone()),
    }
}

fn restore_inverse(doc: &str, p: &Project, li: usize) -> Inverse {
    Inverse::new(WallEditRestore::NAME, snapshot(doc, p, li))
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct RestoreOutput {}

/// Annulation des commandes d'édition des murs.
pub struct WallEditRestore;
impl CommandInfo for WallEditRestore {
    type Input = RestoreInput;
    type Output = RestoreOutput;
    const NAME: &'static str = "wall.edit_restore";
    const SUMMARY_KEY: &'static str = "wall-edit-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

impl Mutation<Workspace> for WallEditRestore {
    fn run(
        &self,
        input: RestoreInput,
        ws: &mut Workspace,
    ) -> Result<Done<RestoreOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let li = p
            .levels
            .iter()
            .position(|l| l.id == input.level_id)
            .ok_or_else(|| level_not_found(input.level_id))?;
        let inverse = restore_inverse(&input.doc, p, li);
        let l = &mut p.levels[li];
        l.walls = input.walls;
        l.objects = input.objects;
        l.electrical_devices = input.electrical_devices;
        l.cabinets = input.cabinets;
        l.wall_finish_zones = input.wall_finish_zones;
        if let Some(hvac) = input.hvac {
            l.hvac = hvac;
        }
        p.elevations = input.elevations;
        p.object_layers = input.object_layers;
        p.phases = input.phases;
        p.finishes = input.finishes;
        Ok(Done {
            output: RestoreOutput {},
            inverse,
        })
    }
}

/// La zone `z` parcourt-elle le mur `w` de son départ vers sa fin ? D'après le mur voisin dans la
/// zone (avant ou après) ; vrai s'il n'y en a pas.
pub(crate) fn runs_forward(level: &Level, z: &WallFinishZone, w: &Wall) -> bool {
    let Some(i) = z.segments.iter().position(|s| s.wall_id == w.id) else {
        return true;
    };
    // Écarts du mur du morceau `k` au départ et à la fin de `w`.
    let gaps = |k: usize| {
        let id = z.segments.get(k)?.wall_id;
        let v = level.walls.iter().find(|v| v.id == id)?;
        let gap = |q: Point| dist(v.start, q).min(dist(v.end, q));
        Some((gap(w.start), gap(w.end)))
    };
    if let Some((start, end)) = gaps(i + 1) {
        return end <= start;
    }
    i.checked_sub(1)
        .and_then(gaps)
        .is_none_or(|(start, end)| start <= end)
}

// --- wall.split ------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SplitInput {
    /// Document visé.
    pub doc: String,
    /// Mur à scinder.
    pub wall_id: ProjectId,
    /// Distance du point de coupe depuis le départ du mur, en mm.
    pub at: f64,
    /// Identifiants imposés (rejeu) : second morceau puis doublages coupés.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_ids: Option<Vec<ProjectId>>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SplitOutput {
    /// Les deux morceaux : le premier garde l'identifiant d'origine.
    pub wall_ids: [ProjectId; 2],
    #[serde(skip)]
    #[schemars(skip)]
    pub new_ids: Vec<ProjectId>,
}

pub struct WallSplit;
impl CommandInfo for WallSplit {
    type Input = SplitInput;
    type Output = SplitOutput;
    const NAME: &'static str = "wall.split";
    const SUMMARY_KEY: &'static str = "wall-split-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "wall_not_found",
        "split_out_of_range",
        "split_through_opening",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for WallSplit {
    fn run(
        &self,
        input: SplitInput,
        ws: &mut Workspace,
    ) -> Result<Done<SplitOutput>, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let (li, wi) =
            locate(p, input.wall_id).ok_or_else(|| wall_not_found(input.wall_id, "/wall_id"))?;
        let w = p.levels[li].walls[wi].clone();
        let len = w.length();
        let cut = input.at;
        if !(cut >= TOLERANCE && cut <= len - TOLERANCE) {
            return Err(CommandError::new("split_out_of_range")
                .param("length", round(len))
                .at("/at"));
        }
        // REQ-03 : la coupe ne traverse ni baie (logement de galandage compris) ni niche.
        let through = w
            .openings
            .iter()
            .map(|o| (o.id, crate::opening::footprint(o)))
            .chain(w.niches.iter().map(|n| (n.id, n.span())))
            .find(|(_, [a, b])| *a + 1e-6 < cut && cut < *b - 1e-6);
        if let Some((id, _)) = through {
            return Err(CommandError::new("split_through_opening")
                .param("opening_id", id.to_string())
                .at("/at"));
        }
        let cut_linings: Vec<&Lining> = w
            .linings
            .iter()
            .filter(|l| {
                let [f, t] = lining_range(l, len);
                f < cut - 1e-6 && t > cut + 1e-6
            })
            .collect();
        let ids = take_ids(ws, input.new_ids, 1 + cut_linings.len(), Self::NAME)?;
        let (b_id, lining_ids) = (ids[0], &ids[1..]);
        let new_lining: BTreeMap<ProjectId, ProjectId> = cut_linings
            .iter()
            .map(|l| l.id)
            .zip(lining_ids.iter().copied())
            .collect();
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let inverse = restore_inverse(&input.doc, p, li);
        let point = round_point(at(w.start, w.end, cut));
        let (len_a, len_b) = (dist(w.start, point), dist(point, w.end));
        let mut a = w.clone();
        a.end = point;
        let mut b = w.clone();
        b.id = b_id;
        b.start = point;
        set_end_thicknesses(&mut a, thicknesses_between(&w, len, 0.0, cut));
        set_end_thicknesses(&mut b, thicknesses_between(&w, len, cut, len));
        a.openings.retain(|o| o.offset < cut);
        b.openings.retain(|o| o.offset >= cut);
        for o in &mut b.openings {
            o.offset = round(o.offset - cut);
        }
        a.niches.retain(|n| n.offset < cut);
        b.niches.retain(|n| n.offset >= cut);
        for n in &mut b.niches {
            n.offset = round(n.offset - cut);
        }
        // Doublages : chaque morceau garde la part qui le longe ; un doublage coupé garde son
        // identifiant sur le premier morceau.
        a.linings.clear();
        b.linings.clear();
        for l in &w.linings {
            let [f, t] = lining_range(l, len);
            if f < cut - 1e-6 {
                let mut la = l.clone();
                set_lining_range(&mut la, [f, t.min(cut)], len_a);
                a.linings.push(la);
            }
            if t > cut + 1e-6 {
                let mut lb = l.clone();
                if let Some(id) = new_lining.get(&l.id) {
                    lb.id = *id;
                }
                set_lining_range(&mut lb, [(f - cut).max(0.0), t - cut], len_b);
                b.linings.push(lb);
            }
        }
        let level = &mut p.levels[li];
        level.walls[wi] = a;
        level.walls.insert(wi + 1, b);
        // Élévation d'une pièce que seul le second morceau borde encore.
        let moved: Vec<ProjectId> = p
            .elevations
            .iter()
            .filter(|e| e.wall_id == Some(w.id))
            .filter(|e| {
                let level = &p.levels[li];
                let sees = |wall: &plancraft_model::Wall| {
                    let (Some(side), Some(room)) = (e.side, e.room_id) else {
                        return false;
                    };
                    plancraft_geom::elevation::room_on_wall(p, level, wall, side, room).is_some()
                };
                !sees(&level.walls[wi]) && sees(&level.walls[wi + 1])
            })
            .map(|e| e.id)
            .collect();
        for e in p.elevations.iter_mut().filter(|e| moved.contains(&e.id)) {
            e.wall_id = Some(b_id);
        }
        let level = &mut p.levels[li];
        for an in anchors(level)
            .into_iter()
            .filter(|an| an.wall_id == w.id && an.offset > cut)
        {
            an.wall_id = b_id;
            an.offset = round(an.offset - cut);
        }
        for an in defect_anchors(&mut p.defects, w.id).filter(|an| an.offset > cut) {
            an.wall_id = b_id;
            an.offset = round(an.offset - cut);
        }
        // Zone de revêtement à cheval : un morceau sur chaque mur, dans l'ordre de la zone (le
        // sens de parcours se lit sur ses voisins).
        let forward: BTreeMap<ProjectId, bool> = level
            .wall_finish_zones
            .iter()
            .map(|z| (z.id, runs_forward(level, z, &w)))
            .collect();
        for z in &mut level.wall_finish_zones {
            let ahead = forward[&z.id];
            z.segments = z
                .segments
                .iter()
                .flat_map(|s| {
                    if s.wall_id != w.id {
                        return vec![s.clone()];
                    }
                    let mut parts = Vec::new();
                    if s.start < cut - 1e-6 {
                        parts.push(ZoneSegment {
                            end: s.end.min(len_a),
                            ..s.clone()
                        });
                    }
                    if s.end > cut + 1e-6 {
                        parts.push(ZoneSegment {
                            wall_id: b_id,
                            start: round((s.start - cut).max(0.0)),
                            end: round(s.end - cut).min(len_b),
                            ..s.clone()
                        });
                    }
                    if !ahead {
                        parts.reverse();
                    }
                    parts
                })
                .collect();
        }
        // Le second morceau et les doublages coupés héritent du calque, de la phase et des
        // finitions de l'original (la phase active n'est donnée qu'aux objets vraiment neufs).
        let heirs = std::iter::once((w.id, b_id)).chain(new_lining.iter().map(|(a, b)| (*a, *b)));
        for (from, to) in heirs {
            if let Some(layer) = p.object_layers.get(&from).copied() {
                p.object_layers.insert(to, layer);
            }
            if let Some(phase) = p.phases.get(&from).cloned() {
                p.phases.insert(to, phase);
            }
            if let Some(faces) = p.finishes.faces.get(&from).cloned() {
                p.finishes.faces.insert(to, faces);
            }
            if let Some(m) = p.finishes.objects.get(&from).cloned() {
                p.finishes.objects.insert(to, m);
            }
            if let Some(t) = p.finishes.textures.get(&from).cloned() {
                p.finishes.textures.insert(to, t);
            }
        }
        // Le motif reste en place, réglé ou non : il se repère depuis le départ de chaque mur.
        shift_motif(p, b_id, -cut);
        Ok(Done {
            output: SplitOutput {
                wall_ids: [w.id, b_id],
                new_ids: ids,
            },
            inverse,
        })
    }

    fn recorded_input(&self, input: &Value, output: &SplitOutput) -> Value {
        let mut v = input.clone();
        v["new_ids"] = serde_json::to_value(&output.new_ids).expect("identifiants sérialisables");
        v
    }
}

// --- wall.join -------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct JoinInput {
    /// Document visé.
    pub doc: String,
    /// Les deux murs à réunir ; le premier est gardé.
    pub wall_ids: [ProjectId; 2],
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct JoinOutput {
    /// Mur réuni (identifiant du premier).
    pub wall_id: ProjectId,
}

pub struct WallJoin;
impl CommandInfo for WallJoin {
    type Input = JoinInput;
    type Output = JoinOutput;
    const NAME: &'static str = "wall.join";
    const SUMMARY_KEY: &'static str = "wall-join-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "wall_not_found",
        "walls_not_aligned",
        "walls_differ",
        "walls_not_touching",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for WallJoin {
    fn run(&self, input: JoinInput, ws: &mut Workspace) -> Result<Done<JoinOutput>, CommandError> {
        let [ida, idb] = input.wall_ids;
        if ida == idb {
            return Err(invalid(Self::NAME, "/wall_ids/1"));
        }
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, wa) = locate(p, ida).ok_or_else(|| wall_not_found(ida, "/wall_ids/0"))?;
        let (lb, wb) = locate(p, idb).ok_or_else(|| wall_not_found(idb, "/wall_ids/1"))?;
        if li != lb {
            return Err(CommandError::new("walls_not_touching").at("/wall_ids"));
        }
        let (a, b) = (
            p.levels[li].walls[wa].clone(),
            p.levels[li].walls[wb].clone(),
        );
        if a.walltype_id != b.walltype_id
            || (a.height - b.height).abs() > 1e-6
            || a.category != b.category
            || a.reference != b.reference
            || a.contact != b.contact
            // Même épaisseur ; murs d'épaisseur variable (S03.7) : contrôlés au raccord plus bas.
            || (a.shape.is_none() && b.shape.is_none() && (a.thickness - b.thickness).abs() > 1e-6)
        {
            return Err(CommandError::new("walls_differ").at("/wall_ids"));
        }
        if !collinear(a.start, a.end, b.start, b.end) {
            return Err(CommandError::new("walls_not_aligned").at("/wall_ids"));
        }
        // Extrémités communes : l'autre bout de B prolonge A.
        let far_b = |q: Point| {
            if dist(q, b.start) <= TOLERANCE {
                Some(b.end)
            } else if dist(q, b.end) <= TOLERANCE {
                Some(b.start)
            } else {
                None
            }
        };
        let (start, end) = match (far_b(a.end), far_b(a.start)) {
            (Some(f), _) => (a.start, f),
            (None, Some(f)) => (f, a.end),
            (None, None) => {
                return Err(CommandError::new("walls_not_touching").at("/wall_ids"));
            }
        };
        let len = dist(start, end);
        let (len_a, len_b) = (a.length(), b.length());
        let shift_a = along(a.start, start, end);
        let base_b = along(b.start, start, end);
        let reversed = {
            let (u, v) = (direction(start, end), direction(b.start, b.end));
            u[0] * v[0] + u[1] * v[1] < 0.0
        };
        // Tracés opposés : les faces s'échangent. Un mur typé a ses couches d'un côté précis, il ne
        // se retourne pas.
        let shape_b = b.shape.clone().unwrap_or_default();
        let (alignment_b, batters_b) = if reversed {
            (
                swap_alignment(b.alignment),
                [shape_b.batter_right, shape_b.batter_left],
            )
        } else {
            (b.alignment, [shape_b.batter_left, shape_b.batter_right])
        };
        let shape_a = a.shape.clone().unwrap_or_default();
        let ends_b = {
            let [s, e] = end_thicknesses(&b);
            if reversed {
                [e, s]
            } else {
                [s, e]
            }
        };
        let ends_a = end_thicknesses(&a);
        // Épaisseurs du premier et du second morceau dans le sens du mur réuni.
        let (first, second, len_first) = if shift_a <= TOLERANCE {
            (ends_a, ends_b, len_a)
        } else {
            (ends_b, ends_a, len_b)
        };
        let ends = [first[0], second[1]];
        let at_joint = ends[0] + (ends[1] - ends[0]) * len_first / len;
        let same_shape = [shape_a.batter_left, shape_a.batter_right] == batters_b
            && (first[1] - at_joint).abs() <= THICKNESS_TOLERANCE
            && (second[0] - at_joint).abs() <= THICKNESS_TOLERANCE;
        if a.alignment != alignment_b || !same_shape || (reversed && a.walltype_id.is_some()) {
            return Err(CommandError::new("walls_differ").at("/wall_ids"));
        }
        let inverse = restore_inverse(&input.doc, p, li);
        // Position sur le mur réuni d'un intervalle [s, s + w] repéré sur B.
        let map_b = |s: f64, w: f64| {
            if reversed {
                base_b - s - w
            } else {
                base_b + s
            }
        };
        let mut joined = a.clone();
        joined.start = round_point(start);
        joined.end = round_point(end);
        set_end_thicknesses(&mut joined, ends);
        for o in &mut joined.openings {
            o.offset = round(o.offset + shift_a);
        }
        for n in &mut joined.niches {
            n.offset = round(n.offset + shift_a);
        }
        for o in &b.openings {
            let mut o = o.clone();
            o.offset = round(map_b(o.offset, o.width));
            if reversed {
                o.hinge_side = swap_hinge(o.hinge_side);
                o.opens_to = swap_side(o.opens_to);
            }
            joined.openings.push(o);
        }
        for n in &b.niches {
            let mut n = n.clone();
            n.offset = round(map_b(n.offset, n.width));
            if reversed {
                n.side = swap_side(n.side);
            }
            joined.niches.push(n);
        }
        joined
            .openings
            .sort_by(|x, y| x.offset.total_cmp(&y.offset));
        for id in &b.photos {
            if !joined.photos.contains(id) {
                joined.photos.push(id.clone());
            }
        }
        joined.niches.sort_by(|x, y| x.offset.total_cmp(&y.offset));
        let mut linings: Vec<(Lining, [f64; 2])> = a
            .linings
            .iter()
            .map(|l| {
                let [f, t] = lining_range(l, len_a);
                (l.clone(), [f + shift_a, t + shift_a])
            })
            .collect();
        for l in &b.linings {
            let [f, t] = lining_range(l, len_b);
            let mut l = l.clone();
            if reversed {
                l.side = swap_side(l.side);
            }
            let s = map_b(f, t - f);
            linings.push((l, [s, s + t - f]));
        }
        linings.sort_by(|x, y| x.1[0].total_cmp(&y.1[0]));
        joined.linings = merge_linings(linings, len);
        let level = &mut p.levels[li];
        level.walls[wa] = joined;
        level.walls.retain(|w| w.id != idb);
        let defects = p.defects.iter_mut().filter_map(|d| d.wall.as_mut());
        for an in anchors(level).into_iter().chain(defects) {
            if an.wall_id == ida {
                an.offset = round(an.offset + shift_a);
            } else if an.wall_id == idb {
                an.wall_id = ida;
                an.offset = round(map_b(an.offset, 0.0));
                if reversed {
                    an.side = swap_side(an.side);
                }
            }
        }
        map_segments(level, idb, |s| {
            let start = map_b(s.start, s.end - s.start);
            vec![ZoneSegment {
                wall_id: ida,
                side: if reversed { swap_side(s.side) } else { s.side },
                start: round(start.max(0.0)) - shift_a,
                end: round((start + s.end - s.start).min(len)) - shift_a,
            }]
        });
        map_segments(level, ida, |s| {
            vec![ZoneSegment {
                start: round((s.start + shift_a).max(0.0)),
                end: round(s.end + shift_a).min(len),
                ..s.clone()
            }]
        });
        for e in p.elevations.iter_mut().filter(|e| e.wall_id == Some(idb)) {
            e.wall_id = Some(ida);
            if reversed {
                e.side = e.side.map(swap_side);
            }
        }
        p.object_layers.remove(&idb);
        p.phases.remove(&idb);
        p.finishes.faces.remove(&idb);
        p.finishes.objects.remove(&idb);
        p.finishes.textures.remove(&idb);
        shift_motif(p, ida, shift_a);
        let w = p.levels[li]
            .walls
            .iter()
            .find(|w| w.id == ida)
            .expect("mur réuni")
            .clone();
        check_fits(p, &w)?;
        Ok(Done {
            output: JoinOutput { wall_id: ida },
            inverse,
        })
    }
}

// --- wall.extend -----------------------------------------------------------------------------

/// Extrémité d'un mur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WallEnd {
    Start,
    End,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExtendInput {
    /// Document visé.
    pub doc: String,
    /// Mur à prolonger ou raccourcir.
    pub wall_id: ProjectId,
    /// Mur cible : l'extrémité va jusqu'à son tracé.
    pub to_wall_id: ProjectId,
    /// Extrémité déplacée ; par défaut la plus proche du tracé de la cible.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<WallEnd>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ExtendOutput {
    pub start: Point,
    pub end: Point,
}

pub struct WallExtend;
impl CommandInfo for WallExtend {
    type Input = ExtendInput;
    type Output = ExtendOutput;
    const NAME: &'static str = "wall.extend";
    const SUMMARY_KEY: &'static str = "wall-extend-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "wall_not_found",
        "no_intersection",
        "opening_out_of_wall",
        "wall_too_short",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for WallExtend {
    fn run(
        &self,
        input: ExtendInput,
        ws: &mut Workspace,
    ) -> Result<Done<ExtendOutput>, CommandError> {
        if input.wall_id == input.to_wall_id {
            return Err(invalid(Self::NAME, "/to_wall_id"));
        }
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, wi) =
            locate(p, input.wall_id).ok_or_else(|| wall_not_found(input.wall_id, "/wall_id"))?;
        let (lt, ti) = locate(p, input.to_wall_id)
            .ok_or_else(|| wall_not_found(input.to_wall_id, "/to_wall_id"))?;
        let no_intersection = || CommandError::new("no_intersection").at("/to_wall_id");
        if li != lt {
            return Err(no_intersection());
        }
        let (w, t) = (
            p.levels[li].walls[wi].clone(),
            p.levels[li].walls[ti].clone(),
        );
        let x = line_intersection(w.start, w.end, t.start, t.end).ok_or_else(no_intersection)?;
        if segment_distance(x, t.start, t.end) > TOLERANCE {
            return Err(no_intersection());
        }
        let end = input.end.unwrap_or(if dist(x, w.start) < dist(x, w.end) {
            WallEnd::Start
        } else {
            WallEnd::End
        });
        // Le mur ne se retourne pas : le point doit rester du bon côté de l'extrémité fixe.
        let (start, stop) = match end {
            WallEnd::Start => (x, w.end),
            WallEnd::End => (w.start, x),
        };
        let fixed = if end == WallEnd::Start {
            w.end
        } else {
            w.start
        };
        let moving = if end == WallEnd::Start {
            w.start
        } else {
            w.end
        };
        if along(x, fixed, moving) < TOLERANCE {
            return Err(no_intersection());
        }
        let inverse = restore_inverse(&input.doc, p, li);
        reshape(p, li, w.id, start, stop).map_err(|e| e.at("/to_wall_id"))?;
        let w = &p.levels[li].walls[wi];
        Ok(Done {
            output: ExtendOutput {
                start: w.start,
                end: w.end,
            },
            inverse,
        })
    }
}

// --- wall.offset -----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OffsetInput {
    /// Document visé.
    pub doc: String,
    /// Murs de la chaîne, raccordés bout à bout ; le sens du premier donne celui de la chaîne.
    #[schemars(length(min = 1))]
    pub wall_ids: Vec<ProjectId>,
    /// Décalage en mm, perpendiculaire aux tracés : positif vers la droite du premier mur (son
    /// extérieur), négatif vers sa gauche.
    pub distance: f64,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct OffsetOutput {
    /// Murs modifiés : ceux de la chaîne, puis les voisins raccordés qui ont suivi.
    pub changed: Vec<ProjectId>,
}

pub struct WallOffset;
impl CommandInfo for WallOffset {
    type Input = OffsetInput;
    type Output = OffsetOutput;
    const NAME: &'static str = "wall.offset";
    const SUMMARY_KEY: &'static str = "wall-offset-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "wall_not_found",
        "walls_not_chained",
        "opening_out_of_wall",
        "wall_too_short",
        "invalid_input",
    ];
}

/// Chaîne ordonnée : (rang du mur, parcouru à l'envers), sommets, chaîne fermée.
type Chain = (Vec<(usize, bool)>, Vec<Point>, bool);

fn build_chain(walls: &[Wall], picked: &[usize]) -> Option<Chain> {
    let first = picked[0];
    let mut order = vec![(first, false)];
    let mut pts = vec![walls[first].start, walls[first].end];
    let mut left: Vec<usize> = picked[1..].to_vec();
    loop {
        let tail = *pts.last().expect("sommets");
        let head = pts[0];
        let found = left.iter().position(|&i| {
            let w = &walls[i];
            dist(w.start, tail) <= TOLERANCE
                || dist(w.end, tail) <= TOLERANCE
                || dist(w.start, head) <= TOLERANCE
                || dist(w.end, head) <= TOLERANCE
        });
        let Some(k) = found else { break };
        let i = left.remove(k);
        let w = &walls[i];
        if dist(w.start, tail) <= TOLERANCE {
            order.push((i, false));
            pts.push(w.end);
        } else if dist(w.end, tail) <= TOLERANCE {
            order.push((i, true));
            pts.push(w.start);
        } else if dist(w.end, head) <= TOLERANCE {
            order.insert(0, (i, false));
            pts.insert(0, w.start);
        } else {
            order.insert(0, (i, true));
            pts.insert(0, w.end);
        }
    }
    if !left.is_empty() {
        return None;
    }
    let closed = order.len() >= 3 && dist(pts[0], *pts.last().expect("sommets")) <= TOLERANCE;
    if closed {
        pts.pop();
    }
    Some((order, pts, closed))
}

impl Mutation<Workspace> for WallOffset {
    fn run(
        &self,
        input: OffsetInput,
        ws: &mut Workspace,
    ) -> Result<Done<OffsetOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        if input.wall_ids.is_empty() {
            return Err(invalid(Self::NAME, "/wall_ids"));
        }
        let mut li = None;
        let mut picked = Vec::new();
        for (k, id) in input.wall_ids.iter().enumerate() {
            let (l, wi) =
                locate(p, *id).ok_or_else(|| wall_not_found(*id, &format!("/wall_ids/{k}")))?;
            if li.is_some_and(|x| x != l) || picked.contains(&wi) {
                return Err(CommandError::new("walls_not_chained").at(format!("/wall_ids/{k}")));
            }
            li = Some(l);
            picked.push(wi);
        }
        let li = li.expect("au moins un mur");
        let walls = p.levels[li].walls.clone();
        let (order, pts, closed) = build_chain(&walls, &picked)
            .ok_or_else(|| CommandError::new("walls_not_chained").at("/wall_ids"))?;
        // Le sens de la chaîne est celui du premier mur donné.
        let flip = order.iter().any(|&(i, r)| i == picked[0] && r);
        let distance = if flip {
            -input.distance
        } else {
            input.distance
        };
        let moved = offset_chain(&pts, closed, distance);
        let n = pts.len();
        let seg_old = |k: usize| (pts[k], pts[(k + 1) % n]);
        let seg_new = |k: usize| (moved[k], moved[(k + 1) % n]);
        let segments = order.len();
        let inverse = restore_inverse(&input.doc, p, li);
        let mut changed = Vec::new();
        // Voisins raccordés : une extrémité sur un sommet ou contre un mur de la chaîne suit le
        // tracé décalé le long de sa propre droite (REQ-11).
        let chain_ids: Vec<ProjectId> = order.iter().map(|&(i, _)| walls[i].id).collect();
        let mut neighbours: Vec<(ProjectId, Point, Point)> = Vec::new();
        for w in walls.iter().filter(|w| !chain_ids.contains(&w.id)) {
            let follow = |q: Point| -> Option<Point> {
                // Extrémité sur un sommet de la chaîne : elle suit le sommet décalé.
                if let Some(v) = (0..n).find(|&v| dist(pts[v], q) <= TOLERANCE) {
                    return Some(moved[v]);
                }
                // Segments de la chaîne que touche l'extrémité (raccord en T).
                let touching: Vec<usize> = (0..segments)
                    .filter(|&k| {
                        let (a, b) = seg_old(k);
                        let [ts, te] = end_thicknesses(&walls[order[k].0]);
                        let th = ts.max(te);
                        segment_distance(q, a, b) <= th / 2.0 + TOLERANCE
                    })
                    .collect();
                if touching.is_empty() {
                    return None;
                }
                for &k in &touching {
                    let ((a, b), (c, d)) = (seg_old(k), seg_new(k));
                    if let (Some(x0), Some(x1)) = (
                        line_intersection(w.start, w.end, a, b),
                        line_intersection(w.start, w.end, c, d),
                    ) {
                        return Some([q[0] + x1[0] - x0[0], q[1] + x1[1] - x0[1]]);
                    }
                }
                None
            };
            let (s, e) = (follow(w.start), follow(w.end));
            if s.is_some() || e.is_some() {
                neighbours.push((w.id, s.unwrap_or(w.start), e.unwrap_or(w.end)));
            }
        }
        for (k, &(i, reversed)) in order.iter().enumerate() {
            let (a, b) = seg_new(k);
            let (s, e) = if reversed { (b, a) } else { (a, b) };
            let id = walls[i].id;
            let at = input.wall_ids.iter().position(|x| *x == id).unwrap_or(0);
            reshape(p, li, id, s, e).map_err(|err| err.at(format!("/wall_ids/{at}")))?;
            changed.push(id);
        }
        for (id, s, e) in neighbours {
            reshape(p, li, id, s, e).map_err(|err| err.at("/distance"))?;
            changed.push(id);
        }
        Ok(Done {
            output: OffsetOutput { changed },
            inverse,
        })
    }
}
