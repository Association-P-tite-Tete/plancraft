//! Déplacer, tourner et supprimer un ensemble d'éléments (S24.17) : `edit.move`, `edit.rotate`,
//! `edit.delete`, une seule opération dans l'historique quel que soit le nombre d'éléments.
//!
//! Un mur emporte ses baies, ses niches et ses doublages ; les objets, appareils et meubles qui y
//! sont accrochés le suivent, choisis ou non ([`crate::room::after_mutation`]). Un élément
//! accroché à un mur qui ne bouge pas garde son accroche s'il glisse le long de ce mur, sinon il
//! est posé libre et signalé `detached`. Une baie ou une niche choisie sans son mur glisse dans
//! le mur : le vecteur est projeté sur son axe, et la commande refuse de l'en faire sortir.
//!
//! Les éléments calculés (pièces, planchers liés, plans de travail, toitures) ne se déplacent
//! pas eux-mêmes : ils suivent ce qui les définit.

use std::collections::{BTreeMap, BTreeSet};

use plancraft_geom::transform::{round, Transform};
use plancraft_model::{ElecAnchor, Level, Project, ProjectId, RoomState, SlabBasis, Wall};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::command::Inverse;
use crate::confirm::ConfirmPoint;
use crate::edit::{extract, name_rooms, snapshot, transform_in_place, EditRestore, RestoreInput};
use crate::project::Workspace;
use crate::room::{CommandSequence, SequenceInput};
use crate::wall::{invalid, level_not_found};
use crate::{CommandError, CommandInfo, Done, Mutation, Registry};

/// Écart en mm sous lequel un glissement reste « le long du mur ».
const ALONG_TOLERANCE: f64 = 1.0;

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(EditMove)?;
    reg.register_mutation(EditRotate)?;
    reg.register_mutation(EditDelete)
}

/// Sorte d'un élément désigné par son identifiant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Opening,
    Niche,
    Lining,
    Object,
    Device,
    Appliance,
    /// Équipement de chauffage ou de ventilation (S19.1).
    Hvac,
    Worktop,
    Cabinet,
    Stair,
    Slab {
        free: bool,
    },
    SlabOpening,
    Pipe,
    /// Avant la toiture qui les porte.
    Dormer,
    RoofWindow,
    Roof,
    Room,
    /// En dernier : `edit.delete` retire les murs après ce qu'ils portent.
    Wall,
}

/// Élément trouvé : rang du niveau, sorte, mur hôte d'une baie, d'une niche ou d'un doublage.
#[derive(Debug, Clone, Copy)]
struct Found {
    level: usize,
    kind: Kind,
    host: Option<ProjectId>,
}

fn find(p: &Project, id: ProjectId) -> Option<Found> {
    p.levels.iter().enumerate().find_map(|(level, l)| {
        let plain = |kind| Found {
            level,
            kind,
            host: None,
        };
        for w in &l.walls {
            let part = |kind| Found {
                level,
                kind,
                host: Some(w.id),
            };
            if w.id == id {
                return Some(plain(Kind::Wall));
            }
            if w.openings.iter().any(|o| o.id == id) {
                return Some(part(Kind::Opening));
            }
            if w.niches.iter().any(|n| n.id == id) {
                return Some(part(Kind::Niche));
            }
            if w.linings.iter().any(|n| n.id == id) {
                return Some(part(Kind::Lining));
            }
        }
        if let Some(s) = l.slabs.iter().find(|s| s.id == id) {
            return Some(plain(Kind::Slab {
                free: s.basis == SlabBasis::Free,
            }));
        }
        [
            (l.objects.iter().any(|x| x.id == id), Kind::Object),
            (
                l.electrical_devices.iter().any(|x| x.id == id),
                Kind::Device,
            ),
            (l.appliances.iter().any(|x| x.id == id), Kind::Appliance),
            (l.hvac.iter().any(|x| x.id == id), Kind::Hvac),
            (l.worktops.iter().any(|x| x.id == id), Kind::Worktop),
            (l.cabinets.iter().any(|x| x.id == id), Kind::Cabinet),
            (l.stairs.iter().any(|x| x.id == id), Kind::Stair),
            (
                l.slab_openings.iter().any(|x| x.id == id),
                Kind::SlabOpening,
            ),
            (l.pipes.iter().any(|x| x.id == id), Kind::Pipe),
            (
                l.roofs.iter().any(|r| r.dormers.iter().any(|x| x.id == id)),
                Kind::Dormer,
            ),
            (
                l.roofs.iter().any(|r| r.windows.iter().any(|x| x.id == id)),
                Kind::RoofWindow,
            ),
            (l.roofs.iter().any(|x| x.id == id), Kind::Roof),
            (l.rooms.iter().any(|x| x.id == id), Kind::Room),
        ]
        .into_iter()
        .find_map(|(hit, kind)| hit.then(|| plain(kind)))
    })
}

/// Vrai si l'élément `f` peut se déplacer avec l'ensemble `set`.
fn moves_with(p: &Project, id: ProjectId, f: Found, set: &BTreeSet<ProjectId>) -> bool {
    match f.kind {
        Kind::Wall
        | Kind::Opening
        | Kind::Niche
        | Kind::Object
        | Kind::Device
        | Kind::Hvac
        | Kind::Cabinet
        | Kind::Stair
        | Kind::SlabOpening
        | Kind::Pipe => true,
        Kind::Slab { free } => free,
        Kind::Lining => f.host.is_some_and(|w| set.contains(&w)),
        // Encastré ou posé sur un plan de travail : il suit son meuble.
        Kind::Appliance => {
            let l = &p.levels[f.level];
            l.appliances.iter().find(|a| a.id == id).is_some_and(|a| {
                a.host_cabinet_id.is_none_or(|c| set.contains(&c))
                    && a.worktop_id.is_none_or(|w| {
                        l.worktops
                            .iter()
                            .find(|x| x.id == w)
                            .is_none_or(|w| w.cabinet_ids.iter().all(|c| set.contains(c)))
                    })
            })
        }
        Kind::Worktop | Kind::Dormer | Kind::RoofWindow | Kind::Roof | Kind::Room => false,
    }
}

/// Éléments de `ids` que `edit.move` accepte ensemble : l'interface écarte d'avance les pièces et
/// autres éléments calculés, et ceux d'un autre niveau que le premier.
pub fn movable(p: &Project, ids: &[ProjectId]) -> Vec<ProjectId> {
    let set: BTreeSet<ProjectId> = ids.iter().copied().collect();
    let mut level = None;
    ids.iter()
        .copied()
        .filter(|id| {
            find(p, *id).is_some_and(|f| {
                moves_with(p, *id, f, &set) && *level.get_or_insert(f.level) == f.level
            })
        })
        .collect()
}

/// Éléments de `ids` que `edit.rotate` accepte : comme [`movable`], sans les baies et niches
/// choisies sans leur mur.
pub fn rotatable(p: &Project, ids: &[ProjectId]) -> Vec<ProjectId> {
    let set: BTreeSet<ProjectId> = ids.iter().copied().collect();
    movable(p, ids)
        .into_iter()
        .filter(|id| {
            find(p, *id)
                .and_then(|f| f.host)
                .is_none_or(|w| set.contains(&w))
        })
        .collect()
}

/// Éléments de `ids` que `edit.copy`, `edit.duplicate`, `edit.mirror` et `edit.array` acceptent
/// ensemble : murs et leurs parties, objets, appareils, équipements de chauffage.
pub fn copyable(p: &Project, ids: &[ProjectId]) -> Vec<ProjectId> {
    let set: BTreeSet<ProjectId> = ids.iter().copied().collect();
    movable(p, ids)
        .into_iter()
        .filter(|id| {
            find(p, *id).is_some_and(|f| {
                matches!(
                    f.kind,
                    Kind::Wall | Kind::Object | Kind::Device | Kind::Hvac
                ) || f.host.is_some_and(|w| set.contains(&w))
            })
        })
        .collect()
}

/// Éléments de `ids` qu'un rectangle de sélection retient (S24.17/REQ-01 à REQ-04) : ceux qui se
/// déplacent, sans les doublages (portés par leur mur) ni les calques verrouillés.
pub fn selectable(p: &Project, ids: &[ProjectId]) -> Vec<ProjectId> {
    let Some(level) = ids.iter().find_map(|id| find(p, *id)).map(|f| f.level) else {
        return Vec::new();
    };
    let kinds: BTreeMap<ProjectId, &'static str> =
        crate::describe::level_objects(p, &p.levels[level])
            .into_iter()
            .map(|o| (o.id, o.category))
            .collect();
    let open: Vec<ProjectId> = ids
        .iter()
        .copied()
        .filter(|id| {
            kinds
                .get(id)
                .is_some_and(|k| *k != "lining" && !crate::layer::is_locked(p, *id, k))
        })
        .collect();
    movable(p, &open)
}

/// Vrai pour une pièce encore fermée par ses murs : elle se redétecterait aussitôt supprimée.
fn is_closed_room(p: &Project, id: ProjectId) -> bool {
    p.levels
        .iter()
        .flat_map(|l| &l.rooms)
        .any(|r| r.id == id && r.state == RoomState::Closed)
}

/// Éléments de `ids` que `edit.delete` accepte : tous sauf les pièces fermées.
pub fn deletable(p: &Project, ids: &[ProjectId]) -> Vec<ProjectId> {
    ids.iter()
        .copied()
        .filter(|id| find(p, *id).is_some() && !is_closed_room(p, *id))
        .collect()
}

fn object_not_found(id: ProjectId, i: usize) -> CommandError {
    CommandError::new("object_not_found")
        .param("object_id", id.to_string())
        .at(format!("/ids/{i}"))
}

/// Éléments demandés, sans doublon, dans l'ordre.
fn resolve(
    p: &Project,
    ids: &[ProjectId],
    cmd: &str,
) -> Result<Vec<(ProjectId, Found)>, CommandError> {
    if ids.is_empty() {
        return Err(invalid(cmd, "/ids"));
    }
    let mut out: Vec<(ProjectId, Found)> = Vec::new();
    for (i, id) in ids.iter().enumerate() {
        let f = find(p, *id).ok_or_else(|| object_not_found(*id, i))?;
        if !out.iter().any(|(x, _)| x == id) {
            out.push((*id, f));
        }
    }
    Ok(out)
}

/// Transformation demandée : le vecteur d'un déplacement sert aussi à glisser les baies.
enum Motion {
    Move([f64; 2]),
    Rotate { center: [f64; 2], angle_deg: f64 },
}

/// Accroche gardée quand `point` glisse de `v` le long du mur `w` sans en sortir.
fn slide(w: &Wall, a: &ElecAnchor, v: [f64; 2]) -> Option<ElecAnchor> {
    let len = w.length();
    if len < 1e-6 {
        return None;
    }
    let u = [(w.end[0] - w.start[0]) / len, (w.end[1] - w.start[1]) / len];
    let along = v[0] * u[0] + v[1] * u[1];
    let across = v[0] * u[1] - v[1] * u[0];
    let offset = round(a.offset + along);
    (across.abs() <= ALONG_TOLERANCE && (0.0..=len).contains(&offset)).then_some(ElecAnchor {
        wall_id: a.wall_id,
        offset,
        side: a.side,
    })
}

/// Éléments d'un niveau, parties modifiées par la transformation comprises.
fn full_snapshot(doc: &str, p: &Project, li: usize) -> RestoreInput {
    let l = &p.levels[li];
    RestoreInput {
        appliances: Some(l.appliances.clone()),
        worktops: Some(l.worktops.clone()),
        stairs: Some(l.stairs.clone()),
        slabs: Some(l.slabs.clone()),
        slab_openings: Some(l.slab_openings.clone()),
        pipes: Some(l.pipes.clone()),
        hvac: Some(l.hvac.clone()),
        ..snapshot(doc, p, li)
    }
}

/// Glisse les baies et niches choisies sans leur mur (projection sur l'axe), puis contrôle
/// chacune dans son mur.
fn slide_openings(
    p: &mut Project,
    li: usize,
    alone: &BTreeSet<ProjectId>,
    v: [f64; 2],
    cmd: &str,
) -> Result<(), CommandError> {
    let types = p.wall_types.clone();
    let rises = plancraft_geom::roof::level_rises(p, &p.levels[li]);
    let elevation = p.levels[li].elevation;
    let cheeks = crate::wall_roof::cheeks(p, &p.levels[li]);
    for w in p.levels[li].walls.iter_mut() {
        let len = w.length();
        if len < 1e-6 {
            continue;
        }
        let along = (v[0] * (w.end[0] - w.start[0]) + v[1] * (w.end[1] - w.start[1])) / len;
        let mut touched = false;
        let before = w.openings.clone();
        let offsets = w
            .openings
            .iter_mut()
            .map(|o| (o.id, &mut o.offset))
            .chain(w.niches.iter_mut().map(|n| (n.id, &mut n.offset)));
        for (id, offset) in offsets {
            if alone.contains(&id) {
                *offset = round(*offset + along);
                touched = true;
                if *offset < 0.0 {
                    return Err(CommandError::new("opening_out_of_wall")
                        .param("length", len)
                        .at("/vector"));
                }
            }
        }
        if !touched {
            continue;
        }
        for (k, o) in w.openings.iter().enumerate() {
            if alone.contains(&o.id) {
                let height = crate::wall_roof::height_over(elevation, w, &rises, o.span());
                crate::opening::check(cmd, w, o, Some(k), height).map_err(|e| e.at("/vector"))?;
                crate::opening::between_cheeks(&types, &cheeks, w, o, before.get(k))
                    .map_err(|e| e.at("/vector"))?;
            }
        }
        for n in &w.niches {
            if alone.contains(&n.id) {
                crate::niche::check(cmd, w, &types, n).map_err(|e| e.at("/vector"))?;
            }
        }
    }
    Ok(())
}

/// Transforme sur place les éléments `items` du niveau `li` ; rend les éléments décrochés.
fn apply(
    p: &mut Project,
    li: usize,
    items: &[(ProjectId, Found)],
    motion: &Motion,
    cmd: &str,
) -> Result<Vec<ProjectId>, CommandError> {
    let set: BTreeSet<ProjectId> = items.iter().map(|(id, _)| *id).collect();
    let t = match motion {
        Motion::Move(v) => Transform::translation(*v),
        Motion::Rotate { center, angle_deg } => Transform::rotation(*center, *angle_deg),
    };
    let alone: BTreeSet<ProjectId> = items
        .iter()
        .filter(|(_, f)| f.host.is_some_and(|w| !set.contains(&w)))
        .map(|(id, _)| *id)
        .collect();
    if !alone.is_empty() {
        match motion {
            Motion::Move(v) => slide_openings(p, li, &alone, *v, cmd)?,
            // Une baie ne tourne pas sans son mur.
            Motion::Rotate { .. } => return Err(invalid(cmd, "/ids")),
        }
    }
    // Accroches qui restent sur leur mur (glissement le long d'un mur qui ne bouge pas).
    let mut kept: BTreeMap<ProjectId, (ElecAnchor, f64)> = BTreeMap::new();
    if let Motion::Move(v) = motion {
        let l = &p.levels[li];
        let anchored = l
            .objects
            .iter()
            .map(|o| (o.id, &o.wall, o.rotation_deg))
            .chain(
                l.electrical_devices
                    .iter()
                    .map(|d| (d.id, &d.wall, d.rotation_deg)),
            )
            .chain(l.cabinets.iter().map(|c| (c.id, &c.wall, c.rotation_deg)))
            .chain(l.hvac.iter().map(|e| (e.id, &e.wall, e.rotation_deg)));
        for (id, wall, rotation) in anchored.filter(|(id, ..)| set.contains(id)) {
            let Some(a) = wall.as_ref().filter(|a| !set.contains(&a.wall_id)) else {
                continue;
            };
            if let Some(a) = l
                .walls
                .iter()
                .find(|w| w.id == a.wall_id)
                .and_then(|w| slide(w, a, *v))
            {
                kept.insert(id, (a, rotation));
            }
        }
    }
    let (_, mut detached) = transform_in_place(p, li, &set, &t);
    let turn = |deg: f64| match motion {
        Motion::Move(_) => deg,
        Motion::Rotate { angle_deg, .. } => {
            ((deg + angle_deg) * 1000.0).round().rem_euclid(360_000.0) / 1000.0
        }
    };
    let types = p.wall_types.clone();
    let l = &mut p.levels[li];
    let cabinets = l.cabinets.clone();
    // Un appareil porté par un meuble qui bouge le suit, comme sa découpe, avec ce meuble : ici
    // (`carry`) ou après la commande si le meuble suit son mur. Les autres bougent seuls.
    let own: BTreeSet<ProjectId> = l
        .appliances
        .iter()
        .filter(|a| set.contains(&a.id))
        .filter(|a| {
            crate::lining_pose::host(a, &cabinets, &l.worktops).is_none_or(|c| {
                !set.contains(&c.id) && c.wall.as_ref().is_none_or(|w| !set.contains(&w.wall_id))
            })
        })
        .map(|a| a.id)
        .collect();
    for c in l.cabinets.iter_mut().filter(|c| set.contains(&c.id)) {
        if c.wall.as_ref().is_some_and(|a| set.contains(&a.wall_id)) {
            continue; // suit son mur
        }
        if c.wall.take().is_some() {
            detached.push(c.id);
        }
        c.point = t.point(c.point);
        c.rotation_deg = turn(c.rotation_deg);
    }
    for a in l.appliances.iter_mut().filter(|a| own.contains(&a.id)) {
        a.point = t.point(a.point);
        a.rotation_deg = turn(a.rotation_deg);
    }
    for s in l.stairs.iter_mut().filter(|s| set.contains(&s.id)) {
        s.origin = t.point(s.origin);
        s.direction_deg = turn(s.direction_deg);
    }
    for s in l.slabs.iter_mut().filter(|s| set.contains(&s.id)) {
        for q in s.polygon.iter_mut().flatten() {
            *q = t.point(*q);
        }
    }
    for o in l.slab_openings.iter_mut().filter(|o| set.contains(&o.id)) {
        for q in o.polygon.iter_mut() {
            *q = t.point(*q);
        }
    }
    for x in l.pipes.iter_mut().filter(|x| set.contains(&x.id)) {
        for q in x.points.iter_mut() {
            let [a, b] = t.point([q[0], q[1]]);
            *q = [a, b, q[2]];
        }
    }
    // Accroches gardées, avec l'orientation qu'elles avaient.
    for o in l.objects.iter_mut() {
        if let Some((a, r)) = kept.get(&o.id) {
            (o.wall, o.rotation_deg) = (Some(a.clone()), *r);
        }
    }
    for d in l.electrical_devices.iter_mut() {
        if let Some((a, r)) = kept.get(&d.id) {
            (d.wall, d.rotation_deg) = (Some(a.clone()), *r);
        }
    }
    for c in l.cabinets.iter_mut() {
        if let Some((a, r)) = kept.get(&c.id) {
            (c.wall, c.rotation_deg) = (Some(a.clone()), *r);
        }
    }
    crate::lining_pose::carry(l, &cabinets);
    for e in l.hvac.iter_mut() {
        if let Some((a, r)) = kept.get(&e.id) {
            (e.wall, e.rotation_deg) = (Some(a.clone()), *r);
        }
    }
    // Ce qui est accroché à un mur déplacé le suit après la commande (`follow_walls`).
    let slid: BTreeSet<ProjectId> = kept.keys().copied().collect();
    crate::hvac::settle(l, &types, Some(&slid));
    detached.retain(|id| !kept.contains_key(id));
    Ok(detached)
}

/// Contrôle commun à `edit.move` et `edit.rotate` : un seul niveau, éléments déplaçables.
fn targets(
    p: &Project,
    ids: &[ProjectId],
    cmd: &str,
) -> Result<(usize, Vec<(ProjectId, Found)>), CommandError> {
    let items = resolve(p, ids, cmd)?;
    let set: BTreeSet<ProjectId> = ids.iter().copied().collect();
    let li = items[0].1.level;
    for (i, id) in ids.iter().enumerate() {
        let f = find(p, *id).ok_or_else(|| object_not_found(*id, i))?;
        if f.level != li || !moves_with(p, *id, f, &set) {
            return Err(invalid(cmd, &format!("/ids/{i}")));
        }
    }
    Ok((li, items))
}

// --- edit.move -------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MoveInput {
    pub doc: String,
    /// Éléments d'un même niveau : murs, baies et niches, objets, appareils, meubles, escaliers,
    /// planchers libres, trémies, tronçons.
    pub ids: Vec<ProjectId>,
    /// Déplacement en plan, en mm. Une baie choisie sans son mur glisse le long du mur.
    pub vector: [f64; 2],
    /// Niveau d'arrivée, si les éléments changent de niveau : murs, objets, appareils et
    /// équipements de chauffage et de ventilation seulement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct MoveOutput {
    /// Éléments déplacés, dans l'ordre demandé.
    pub moved: Vec<ProjectId>,
    /// Éléments décrochés d'un mur qui n'a pas bougé, posés libres.
    pub detached: Vec<ProjectId>,
}

pub struct EditMove;
impl CommandInfo for EditMove {
    type Input = MoveInput;
    type Output = MoveOutput;
    const NAME: &'static str = "edit.move";
    const SUMMARY_KEY: &'static str = "edit-move-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "object_not_found",
        "level_not_found",
        "layer_locked",
        "bay_out_of_dormer",
        "opening_out_of_wall",
        "opening_overlap",
        "invalid_input",
    ];
}

/// Passe les éléments `set` du niveau `from` au niveau `to`, avec ce qui est accroché aux murs.
fn change_level(p: &mut Project, from: usize, to: usize, set: &BTreeSet<ProjectId>) {
    let follows = |id: &ProjectId, wall: &Option<ElecAnchor>| {
        set.contains(id) || wall.as_ref().is_some_and(|a| set.contains(&a.wall_id))
    };
    fn take<T>(v: &mut Vec<T>, go: impl Fn(&T) -> bool) -> Vec<T> {
        let (out, stay) = std::mem::take(v).into_iter().partition(|x| go(x));
        *v = stay;
        out
    }
    let l: &mut Level = &mut p.levels[from];
    let walls = take(&mut l.walls, |w| set.contains(&w.id));
    let objects = take(&mut l.objects, |o| follows(&o.id, &o.wall));
    let devices = take(&mut l.electrical_devices, |d| follows(&d.id, &d.wall));
    let hvac = take(&mut l.hvac, |e| follows(&e.id, &e.wall));
    let l = &mut p.levels[to];
    l.walls.extend(walls);
    l.objects.extend(objects);
    l.electrical_devices.extend(devices);
    l.hvac.extend(hvac);
    let id = l.id;
    for d in p.defects.iter_mut() {
        if d.wall.as_ref().is_some_and(|a| set.contains(&a.wall_id)) {
            d.level_id = id;
        }
    }
}

impl Mutation<Workspace> for EditMove {
    fn run(&self, input: MoveInput, ws: &mut Workspace) -> Result<Done<MoveOutput>, CommandError> {
        if input.vector.iter().any(|v| !v.is_finite()) {
            return Err(invalid(Self::NAME, "/vector"));
        }
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, items) = targets(p, &input.ids, Self::NAME)?;
        let to = match input.level_id {
            Some(id) => p
                .levels
                .iter()
                .position(|l| l.id == id)
                .ok_or_else(|| level_not_found(id))?,
            None => li,
        };
        let mut steps = vec![Inverse::new(
            EditRestore::NAME,
            full_snapshot(&input.doc, p, li),
        )];
        let set: BTreeSet<ProjectId> = items.iter().map(|(id, _)| *id).collect();
        let motion = Motion::Move(input.vector);
        let detached;
        if to == li {
            detached = apply(p, li, &items, &motion, Self::NAME)?;
        } else {
            let portable = |f: &Found| {
                matches!(
                    f.kind,
                    Kind::Wall | Kind::Object | Kind::Device | Kind::Hvac
                ) || f.host.is_some_and(|w| set.contains(&w))
            };
            if !items.iter().all(|(_, f)| portable(f)) {
                return Err(invalid(Self::NAME, "/level_id"));
            }
            steps.push(Inverse::new(
                EditRestore::NAME,
                full_snapshot(&input.doc, p, to),
            ));
            let plain: Vec<ProjectId> = items
                .iter()
                .filter(|(_, f)| f.host.is_none())
                .map(|(id, _)| *id)
                .collect();
            let ex = extract(p, &input.doc, &plain, "ids", Self::NAME)?;
            let mut out = apply(p, li, &items, &motion, Self::NAME)?;
            // Le mur d'accroche reste à l'ancien niveau : l'élément devient libre.
            let l = &mut p.levels[li];
            let anchors = l
                .objects
                .iter_mut()
                .map(|o| (o.id, &mut o.wall))
                .chain(l.electrical_devices.iter_mut().map(|d| (d.id, &mut d.wall)))
                .chain(l.hvac.iter_mut().map(|e| (e.id, &mut e.wall)));
            for (id, wall) in anchors.filter(|(id, _)| set.contains(id)) {
                if wall.as_ref().is_some_and(|a| !set.contains(&a.wall_id)) {
                    *wall = None;
                    out.push(id);
                }
            }
            change_level(p, li, to, &set);
            name_rooms(p, to, &ex, &[Transform::translation(input.vector)]);
            detached = out;
        }
        Ok(Done {
            output: MoveOutput {
                moved: items.iter().map(|(id, _)| *id).collect(),
                detached,
            },
            inverse: in_sequence(input.doc, steps),
        })
    }
}

/// Une étape seule, ou plusieurs exécutées dans l'ordre inverse de `steps`.
fn in_sequence(doc: String, mut steps: Vec<Inverse>) -> Inverse {
    if steps.len() == 1 {
        return steps.remove(0);
    }
    steps.reverse();
    Inverse::new(CommandSequence::NAME, SequenceInput { doc, steps })
}

// --- edit.rotate -----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RotateInput {
    pub doc: String,
    /// Éléments d'un même niveau, comme `edit.move` ; une baie ne tourne qu'avec son mur.
    pub ids: Vec<ProjectId>,
    /// Centre de la rotation, en mm.
    pub center: [f64; 2],
    /// Angle en degrés, sens trigonométrique.
    pub angle_deg: f64,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct RotateOutput {
    /// Éléments tournés, dans l'ordre demandé.
    pub rotated: Vec<ProjectId>,
    /// Éléments décrochés d'un mur qui n'a pas tourné, posés libres.
    pub detached: Vec<ProjectId>,
}

pub struct EditRotate;
impl CommandInfo for EditRotate {
    type Input = RotateInput;
    type Output = RotateOutput;
    const NAME: &'static str = "edit.rotate";
    const SUMMARY_KEY: &'static str = "edit-rotate-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "object_not_found",
        "layer_locked",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for EditRotate {
    fn run(
        &self,
        input: RotateInput,
        ws: &mut Workspace,
    ) -> Result<Done<RotateOutput>, CommandError> {
        if input.center.iter().any(|v| !v.is_finite()) {
            return Err(invalid(Self::NAME, "/center"));
        }
        if !input.angle_deg.is_finite() {
            return Err(invalid(Self::NAME, "/angle_deg"));
        }
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, items) = targets(p, &input.ids, Self::NAME)?;
        let inverse = Inverse::new(EditRestore::NAME, full_snapshot(&input.doc, p, li));
        let motion = Motion::Rotate {
            center: input.center,
            angle_deg: input.angle_deg,
        };
        let detached = apply(p, li, &items, &motion, Self::NAME)?;
        Ok(Done {
            output: RotateOutput {
                rotated: items.iter().map(|(id, _)| *id).collect(),
                detached,
            },
            inverse,
        })
    }
}

// --- edit.delete -----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    pub doc: String,
    /// Éléments à supprimer, de tous les niveaux ; tous sauf les pièces encore fermées, qui se
    /// redétectent.
    pub ids: Vec<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct DeleteOutput {
    /// Éléments supprimés, dans l'ordre demandé.
    pub deleted: Vec<ProjectId>,
}

/// Supprime chaque élément comme la commande de sa sorte (`wall.delete`, `opening.delete`…), en
/// une seule opération : mêmes suites, mêmes contrôles, même validation d'un mur porteur.
pub struct EditDelete;
impl CommandInfo for EditDelete {
    type Input = DeleteInput;
    type Output = DeleteOutput;
    const NAME: &'static str = "edit.delete";
    const SUMMARY_KEY: &'static str = "edit-delete-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "object_not_found",
        "layer_locked",
        "invalid_input",
    ];
    const CONFIRMS: &'static [ConfirmPoint] = &[crate::wall::DELETE_LOAD_BEARING];
}

impl Mutation<Workspace> for EditDelete {
    fn run(
        &self,
        input: DeleteInput,
        ws: &mut Workspace,
    ) -> Result<Done<DeleteOutput>, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let items = resolve(p, &input.ids, Self::NAME)?;
        if let Some(i) = input.ids.iter().position(|id| is_closed_room(p, *id)) {
            return Err(invalid(Self::NAME, &format!("/ids/{i}")));
        }
        let set: BTreeSet<ProjectId> = items.iter().map(|(id, _)| *id).collect();
        // Une baie, une niche ou un doublage part avec son mur.
        let mut todo: Vec<(Kind, ProjectId)> = items
            .iter()
            .filter(|(_, f)| f.host.is_none_or(|w| !set.contains(&w)))
            .map(|(id, f)| (f.kind, *id))
            .collect();
        todo.sort_by_key(|(k, _)| *k);
        let mut steps = Vec::new();
        let walls: Vec<ProjectId> = todo
            .iter()
            .filter(|(k, _)| *k == Kind::Wall)
            .map(|(_, id)| *id)
            .collect();
        for (kind, id) in todo.iter().filter(|(k, _)| *k != Kind::Wall) {
            steps.push(delete_one(&input.doc, *kind, *id, ws)?);
        }
        if !walls.is_empty() {
            let walls = crate::wall::DeleteInput {
                doc: input.doc.clone(),
                wall_id: None,
                wall_ids: Some(walls),
            };
            steps.push(crate::wall::WallDelete.run(walls, ws)?.inverse);
        }
        Ok(Done {
            output: DeleteOutput {
                deleted: items.into_iter().map(|(id, _)| id).collect(),
            },
            inverse: in_sequence(input.doc, steps),
        })
    }
}

/// Retire une pièce ouverte, dont les murs ont disparu : son calepinage, son état chauffé, ses
/// matériaux et son calque partent avec elle ; son plancher et ses faux plafonds gardent leur
/// contour et deviennent libres.
fn delete_room(doc: String, id: ProjectId, ws: &mut Workspace) -> Result<Inverse, CommandError> {
    let mut steps = Vec::new();
    let laid = |l: &Level| l.floor_layouts.iter().any(|f| f.room_id == id);
    if ws.doc(&doc)?.project.levels.iter().any(laid) {
        let i = crate::floor_layout::ClearInput {
            doc: doc.clone(),
            room_id: id,
        };
        steps.push(crate::floor_layout::LayoutClear.run(i, ws)?.inverse);
    }
    let p = &ws.doc(&doc)?.project;
    if p.thermal.heated_rooms.contains_key(&id) {
        steps.push(crate::thermal::restore(doc.clone(), p.thermal.clone()));
    }
    let f = &p.finishes;
    if f.rooms.contains_key(&id) || f.faces.contains_key(&id) || f.textures.contains_key(&id) {
        steps.push(crate::material::restore(ws, &doc)?);
    }
    if p.object_layers.contains_key(&id) {
        steps.push(crate::layer::restore(ws, &doc)?);
    }
    let p = &mut ws.doc_mut(&doc)?.project;
    p.thermal.heated_rooms.remove(&id);
    p.finishes.rooms.remove(&id);
    p.finishes.faces.remove(&id);
    p.finishes.textures.remove(&id);
    p.object_layers.remove(&id);
    for l in &mut p.levels {
        let Some(contour) = l.rooms.iter().find(|r| r.id == id).map(|r| &r.polygon) else {
            continue;
        };
        for (k, c) in l.drop_ceilings.iter_mut().enumerate() {
            if c.room_id != Some(id) {
                continue;
            }
            steps.push(crate::dropceiling::restore_inverse(
                &doc,
                l.id,
                k,
                c.clone(),
            ));
            c.polygon = contour.clone();
            c.room_id = None;
        }
        let own = SlabBasis::Room { room_id: id };
        if l.slabs.iter().any(|s| s.basis == own) {
            steps.push(Inverse::new(
                crate::slab::SlabRestore::NAME,
                crate::slab::RestoreInput {
                    doc: doc.clone(),
                    level_id: l.id,
                    slabs: l.slabs.clone(),
                },
            ));
            for s in l.slabs.iter_mut().filter(|s| s.basis == own) {
                s.basis = SlabBasis::Free;
            }
        }
        steps.push(Inverse::new(
            crate::room::RoomRestore::NAME,
            crate::room::RestoreInput {
                doc: doc.clone(),
                level_id: l.id,
                rooms: l.rooms.clone(),
                room_counter: l.room_counter,
            },
        ));
        l.rooms.retain(|r| r.id != id);
    }
    Ok(in_sequence(doc, steps))
}

/// Supprime l'élément `id` par la commande de sa sorte ; rend son inverse.
fn delete_one(
    doc: &str,
    kind: Kind,
    id: ProjectId,
    ws: &mut Workspace,
) -> Result<Inverse, CommandError> {
    let doc = doc.to_owned();
    Ok(match kind {
        Kind::Opening => {
            let i = crate::opening::DeleteInput {
                doc,
                opening_id: id,
            };
            crate::opening::OpeningDelete.run(i, ws)?.inverse
        }
        Kind::Niche => {
            let i = crate::niche::DeleteInput { doc, niche_id: id };
            crate::niche::NicheDelete.run(i, ws)?.inverse
        }
        Kind::Lining => {
            let i = crate::lining::DeleteInput { doc, lining_id: id };
            crate::lining::LiningDelete.run(i, ws)?.inverse
        }
        Kind::Object => {
            let i = crate::object::DeleteInput {
                doc,
                object_ids: vec![id],
            };
            crate::object::ObjectDelete.run(i, ws)?.inverse
        }
        Kind::Device => {
            let i = crate::elec::DeleteInput { doc, device_id: id };
            crate::elec::ElecDelete.run(i, ws)?.inverse
        }
        Kind::Appliance => {
            let i = crate::appliance::DeleteInput {
                doc,
                appliance_id: id,
            };
            crate::appliance::ApplianceDelete.run(i, ws)?.inverse
        }
        Kind::Hvac => {
            let i = crate::hvac::DeleteInput {
                doc,
                equipment_id: id,
            };
            crate::hvac::HvacDelete.run(i, ws)?.inverse
        }
        Kind::Worktop => {
            let i = crate::worktop::DeleteInput {
                doc,
                worktop_id: id,
            };
            crate::worktop::WorktopDelete.run(i, ws)?.inverse
        }
        Kind::Cabinet => {
            let i = crate::kitchen::DeleteInput {
                doc,
                cabinet_id: id,
            };
            crate::kitchen::KitchenCabinetDelete.run(i, ws)?.inverse
        }
        Kind::Stair => {
            let i = crate::stair::DeleteInput { doc, stair_id: id };
            crate::stair::StairDelete.run(i, ws)?.inverse
        }
        Kind::Slab { .. } => {
            let i = crate::slab::DeleteInput { doc, slab_id: id };
            crate::slab::SlabDelete.run(i, ws)?.inverse
        }
        Kind::SlabOpening => {
            let i = crate::slab_opening::DeleteInput {
                doc,
                opening_id: id,
            };
            crate::slab_opening::SlabOpeningDelete.run(i, ws)?.inverse
        }
        Kind::Pipe => {
            let i = crate::pipe::DeleteInput { doc, pipe_id: id };
            crate::pipe::PlumbPipeDelete.run(i, ws)?.inverse
        }
        Kind::Dormer => {
            let i = crate::roof::DormerDeleteInput { doc, dormer_id: id };
            crate::roof::DormerDelete.run(i, ws)?.inverse
        }
        Kind::RoofWindow => {
            let i = crate::roof::WindowDeleteInput { doc, window_id: id };
            crate::roof::RoofWindowDelete.run(i, ws)?.inverse
        }
        Kind::Roof => {
            let i = crate::roof::DeleteInput { doc, roof_id: id };
            crate::roof::RoofDelete.run(i, ws)?.inverse
        }
        Kind::Room => delete_room(doc, id, ws)?,
        Kind::Wall => unreachable!("traité par edit.delete"),
    })
}
