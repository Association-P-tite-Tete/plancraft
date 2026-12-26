//! Édition générique des éléments d'un niveau (S01.9) : `edit.copy`, `edit.clipboard`,
//! `edit.paste`, `edit.duplicate`, `edit.mirror`, `edit.array`, et leur annulation
//! `edit.restore`.
//!
//! Les éléments copiables sont les murs (avec leurs baies, niches et doublages), les objets de
//! bibliothèque et les appareils électriques d'un même niveau. Une copie reçoit de nouveaux
//! identifiants ; une table ancien → nouveau rattache les baies, les accroches au mur, les
//! liaisons de commande, les calques et les finitions aux copies (REQ-10, REQ-12). Un élément
//! accroché à un mur qui n'est pas copié est posé libre et signalé `detached` (REQ-11). Les
//! pièces, cotes automatiques et planchers liés se recalculent après la commande
//! ([`crate::room::after_mutation`], REQ-13).
//!
//! Le presse-papiers est une donnée de session ([`Workspace::clipboard`]) ; `edit.paste` note
//! dans l'historique l'extrait collé et les identifiants tirés, pour un rejeu à l'identique
//! (REQ-14).

use std::collections::{BTreeMap, BTreeSet};

use plancraft_geom::rooms::{overlap_area, region_area};
use plancraft_geom::transform::{round, Transform};
use plancraft_model::{
    Appliance, Cabinet, DrawingLayer, ElecDevice, ElecLink, Finishes, HvacEquipment, Pipe,
    PlacedObject, Project, ProjectId, ProjectMaterial, Room, RoomState, Slab, SlabOpening, Stair,
    Wall, WallType,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::project::Workspace;
use crate::wall::{invalid, level_not_found};
use crate::{
    CommandError, CommandInfo, Done, Example, Inverse, Mutation, Query, Registry, Session,
};

/// Nombre d'éléments au plus produits par `edit.array` (REQ-17) : `count` ne dépasse pas cette
/// valeur, pour borner le temps de détection des pièces.
pub const MAX_ARRAY: u32 = 500;

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_session(EditCopy)?;
    reg.register_query(EditClipboard)?;
    reg.register_mutation(EditPaste)?;
    reg.register_mutation(EditDuplicate)?;
    reg.register_mutation(EditMirror)?;
    reg.register_mutation(EditArray)?;
    reg.register_mutation(EditRestore)
}

// --- Extrait ---------------------------------------------------------------------------------

/// Types, matériaux et calques cités par les éléments copiés : recopiés dans un autre document
/// qui ne les a pas (REQ-04).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Refs {
    #[serde(default)]
    pub wall_types: Vec<WallType>,
    #[serde(default)]
    pub materials: Vec<ProjectMaterial>,
    #[serde(default)]
    pub layers: Vec<DrawingLayer>,
}

/// Éléments copiés d'un niveau, sous la forme du format courant (REQ-01).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Extract {
    /// Document d'origine.
    pub source_doc: String,
    /// Niveau d'origine.
    pub level_id: ProjectId,
    #[serde(default)]
    pub walls: Vec<Wall>,
    #[serde(default)]
    pub objects: Vec<PlacedObject>,
    #[serde(default)]
    pub devices: Vec<ElecDevice>,
    /// Équipements de chauffage et de ventilation (S19.1).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hvac: Vec<HvacEquipment>,
    /// Liaisons de commande entre deux appareils copiés (REQ-12).
    #[serde(default)]
    pub links: Vec<ElecLink>,
    /// Calque des éléments rangés hors de leur calque par défaut.
    #[serde(default)]
    pub object_layers: BTreeMap<ProjectId, ProjectId>,
    /// Finitions des éléments copiés (matériau de l'objet, matériaux des faces).
    #[serde(default)]
    pub finishes: Finishes,
    /// Pièces fermées entourées par les murs copiés : elles ne sont pas copiées (les pièces se
    /// redétectent), mais leur nom, leur usage et leur couleur passent aux pièces des copies.
    #[serde(default)]
    pub rooms: Vec<Room>,
    #[serde(default)]
    pub refs: Refs,
}

impl Extract {
    /// Éléments copiés : murs, baies, niches, objets et appareils.
    fn count(&self) -> usize {
        self.walls
            .iter()
            .map(|w| 1 + w.openings.len() + w.niches.len())
            .sum::<usize>()
            + self.objects.len()
            + self.devices.len()
            + self.hvac.len()
    }

    /// Identifiants à tirer pour une pose : éléments, baies, niches, doublages et liaisons.
    fn ids_needed(&self) -> usize {
        self.walls
            .iter()
            .map(|w| 1 + w.openings.len() + w.niches.len() + w.linings.len())
            .sum::<usize>()
            + self.objects.len()
            + self.devices.len()
            + self.links.len()
            + self.hvac.len()
    }

    fn points(&self) -> Vec<[f64; 2]> {
        self.walls
            .iter()
            .flat_map(|w| [w.start, w.end])
            .chain(self.objects.iter().map(|o| o.point))
            .chain(self.devices.iter().map(|d| d.point))
            .chain(self.hvac.iter().map(|e| e.point))
            .collect()
    }

    fn kinds(&self) -> BTreeMap<String, u64> {
        [
            ("wall", self.walls.len()),
            ("opening", self.walls.iter().map(|w| w.openings.len()).sum()),
            ("niche", self.walls.iter().map(|w| w.niches.len()).sum()),
            ("object", self.objects.len()),
            ("device", self.devices.len()),
            ("hvac", self.hvac.len()),
        ]
        .into_iter()
        .filter(|(_, n)| *n > 0)
        .map(|(k, n)| (k.to_owned(), n as u64))
        .collect()
    }
}

/// Emprise `[xmin, ymin, xmax, ymax]` des points, en mm.
fn bbox(points: &[[f64; 2]]) -> Option<[f64; 4]> {
    let first = points.first()?;
    let mut b = [first[0], first[1], first[0], first[1]];
    for p in points {
        b[0] = b[0].min(p[0]);
        b[1] = b[1].min(p[1]);
        b[2] = b[2].max(p[0]);
        b[3] = b[3].max(p[1]);
    }
    Some(b)
}

pub fn element_not_found(id: ProjectId, at: String) -> CommandError {
    CommandError::new("element_not_found")
        .param("id", id.to_string())
        .at(at)
}

/// Orientation `r` (devant `(-sin r, cos r)`) d'un devant `dir`.
fn rotation_of(dir: [f64; 2]) -> f64 {
    Transform::IDENTITY.rotation_deg((-dir[0]).atan2(dir[1]).to_degrees())
}

/// Rang du niveau qui porte tous les éléments `ids` (murs, objets, appareils). Une baie, une
/// niche ou un doublage suit son mur : son identifiant n'est admis qu'avec celui du mur.
fn level_of(p: &Project, ids: &[ProjectId], field: &str, cmd: &str) -> Result<usize, CommandError> {
    if ids.is_empty() {
        return Err(invalid(cmd, &format!("/{field}")));
    }
    let set: BTreeSet<ProjectId> = ids.iter().copied().collect();
    let mut level = None;
    for (i, id) in ids.iter().enumerate() {
        let at = format!("/{field}/{i}");
        let found = p.levels.iter().position(|l| {
            l.walls.iter().any(|w| w.id == *id)
                || l.objects.iter().any(|o| o.id == *id)
                || l.electrical_devices.iter().any(|d| d.id == *id)
                || l.hvac.iter().any(|e| e.id == *id)
        });
        let li = match found {
            Some(li) => li,
            None => {
                let host = p.levels.iter().enumerate().find_map(|(li, l)| {
                    l.walls
                        .iter()
                        .find(|w| {
                            w.openings.iter().any(|o| o.id == *id)
                                || w.niches.iter().any(|n| n.id == *id)
                                || w.linings.iter().any(|n| n.id == *id)
                        })
                        .map(|w| (li, w.id))
                });
                match host {
                    Some((li, wall)) if set.contains(&wall) => li,
                    Some(_) => return Err(invalid(cmd, &at)),
                    None => return Err(element_not_found(*id, at)),
                }
            }
        };
        match level {
            None => level = Some(li),
            Some(l) if l != li => return Err(invalid(cmd, &at)),
            _ => {}
        }
    }
    Ok(level.expect("au moins un élément"))
}

/// Extrait des éléments `ids` du document `doc` (REQ-01).
pub fn extract(
    p: &Project,
    doc: &str,
    ids: &[ProjectId],
    field: &str,
    cmd: &str,
) -> Result<Extract, CommandError> {
    let li = level_of(p, ids, field, cmd)?;
    let level = &p.levels[li];
    let set: BTreeSet<ProjectId> = ids.iter().copied().collect();
    let walls: Vec<Wall> = level
        .walls
        .iter()
        .filter(|w| set.contains(&w.id))
        .cloned()
        .collect();
    let wall_ids: BTreeSet<ProjectId> = walls.iter().map(|w| w.id).collect();
    let objects: Vec<PlacedObject> = level
        .objects
        .iter()
        .filter(|o| set.contains(&o.id))
        .cloned()
        .collect();
    let devices: Vec<ElecDevice> = level
        .electrical_devices
        .iter()
        .filter(|d| set.contains(&d.id))
        .map(|d| {
            let mut d = d.clone();
            // Appareil accroché à un mur non copié : il sera posé libre, avec l'orientation
            // qu'il a contre son mur.
            if d.wall
                .as_ref()
                .is_some_and(|a| !wall_ids.contains(&a.wall_id))
            {
                let (_, dir) = crate::elec::placement(level, &p.wall_types, &d);
                d.rotation_deg = rotation_of(dir);
            }
            d
        })
        .collect();
    let device_ids: BTreeSet<ProjectId> = devices.iter().map(|d| d.id).collect();
    let links: Vec<ElecLink> = p
        .electrical_links
        .iter()
        .filter(|l| device_ids.contains(&l.control_id) && device_ids.contains(&l.target_id))
        .cloned()
        .collect();
    // Tous les identifiants copiés, parties des murs comprises.
    let mut all: BTreeSet<ProjectId> = set.clone();
    for w in &walls {
        all.extend(w.openings.iter().map(|o| o.id));
        all.extend(w.niches.iter().map(|n| n.id));
        all.extend(w.linings.iter().map(|l| l.id));
    }
    let object_layers: BTreeMap<ProjectId, ProjectId> = p
        .object_layers
        .iter()
        .filter(|(id, _)| all.contains(id))
        .map(|(a, b)| (*a, *b))
        .collect();
    let finishes = Finishes {
        objects: p
            .finishes
            .objects
            .iter()
            .filter(|(id, _)| all.contains(id))
            .map(|(a, b)| (*a, b.clone()))
            .collect(),
        faces: p
            .finishes
            .faces
            .iter()
            .filter(|(id, _)| all.contains(id))
            .map(|(a, b)| (*a, b.clone()))
            .collect(),
        textures: p
            .finishes
            .textures
            .iter()
            .filter(|(id, _)| all.contains(id))
            .map(|(a, b)| (*a, b.clone()))
            .collect(),
        ..Finishes::default()
    };
    // Références.
    let type_ids: BTreeSet<ProjectId> = walls.iter().filter_map(|w| w.walltype_id).collect();
    let wall_types: Vec<WallType> = p
        .wall_types
        .iter()
        .filter(|t| type_ids.contains(&t.id))
        .cloned()
        .collect();
    let material_ids: BTreeSet<String> = wall_types
        .iter()
        .flat_map(|t| t.layers.iter().map(|l| l.material_id.clone()))
        .chain(finishes.objects.values().cloned())
        .chain(finishes.faces.values().flat_map(|m| m.values().cloned()))
        .collect();
    let materials: Vec<ProjectMaterial> = p
        .materials
        .iter()
        .filter(|m| material_ids.contains(&m.id))
        .cloned()
        .collect();
    let layer_ids: BTreeSet<ProjectId> = object_layers.values().copied().collect();
    let layers: Vec<DrawingLayer> = p
        .layers
        .iter()
        .filter(|l| layer_ids.contains(&l.id))
        .cloned()
        .collect();
    let rooms = enclosed_rooms(&level.rooms, &walls);
    Ok(Extract {
        rooms,
        source_doc: doc.to_owned(),
        level_id: level.id,
        walls,
        objects,
        devices,
        hvac: level
            .hvac
            .iter()
            .filter(|e| set.contains(&e.id))
            .cloned()
            .collect(),
        links,
        object_layers,
        finishes,
        refs: Refs {
            wall_types,
            materials,
            layers,
        },
    })
}

/// Distance du point `p` au segment `[a, b]`.
fn segment_distance(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
}

/// Pièces fermées dont tout le contour extérieur longe les murs `walls`.
fn enclosed_rooms(rooms: &[Room], walls: &[Wall]) -> Vec<Room> {
    rooms
        .iter()
        .filter(|r| r.state == RoomState::Closed)
        .filter(|r| {
            r.polygon.first().is_some_and(|ring| {
                !ring.is_empty()
                    && ring.iter().all(|q| {
                        walls
                            .iter()
                            .any(|w| segment_distance(*q, w.start, w.end) <= w.thickness + 1.0)
                    })
            })
        })
        .cloned()
        .collect()
}

/// Contour d'une pièce transformé.
fn room_polygon(r: &Room, t: &Transform) -> Vec<Vec<[f64; 2]>> {
    r.polygon
        .iter()
        .map(|ring| ring.iter().map(|q| t.point(*q)).collect())
        .collect()
}

/// Redétecte les pièces du niveau `li` et donne aux nouvelles pièces qui recouvrent l'image
/// d'une pièce copiée son nom, son usage et sa couleur (REQ-13).
pub(crate) fn name_rooms(p: &mut Project, li: usize, ex: &Extract, transforms: &[Transform]) {
    if ex.walls.is_empty() {
        return;
    }
    let types = p.wall_types.clone();
    let language = p.language.clone();
    let level = &mut p.levels[li];
    let known: BTreeSet<ProjectId> = level.rooms.iter().map(|r| r.id).collect();
    crate::room::detect_level(level, &types, &language);
    for t in transforms {
        for src in &ex.rooms {
            let image = room_polygon(src, t);
            let area = region_area(&image);
            if area <= 0.0 {
                continue;
            }
            if let Some(r) = level.rooms.iter_mut().find(|r| {
                !known.contains(&r.id)
                    && r.state == RoomState::Closed
                    && overlap_area(&r.polygon, &image) > 0.9 * area
                    && (region_area(&r.polygon) - area).abs() < 0.1 * area
            }) {
                r.name = src.name.clone();
                r.usage = src.usage;
                r.color = src.color.clone();
            }
        }
    }
}

/// Éléments créés par une pose.
#[derive(Debug, Default)]
struct Placed {
    created: Vec<ProjectId>,
    detached: Vec<ProjectId>,
}

/// Pose une copie de `ex` transformée par `t` sur le niveau `li` de `p`, avec les identifiants
/// `ids` (consommés dans l'ordre : murs et leurs parties, objets, appareils, liaisons).
fn place(
    p: &mut Project,
    li: usize,
    ex: &Extract,
    t: &Transform,
    ids: &mut std::vec::IntoIter<ProjectId>,
    out: &mut Placed,
) {
    let mut next = || ids.next().expect("identifiants comptés d'avance");
    let mut map: BTreeMap<ProjectId, ProjectId> = BTreeMap::new();
    let lengths: BTreeMap<ProjectId, f64> = ex.walls.iter().map(|w| (w.id, w.length())).collect();
    // Références absentes d'un autre document (REQ-04).
    for wt in &ex.refs.wall_types {
        if !p.wall_types.iter().any(|x| x.id == wt.id) {
            p.wall_types.push(wt.clone());
        }
    }
    for m in &ex.refs.materials {
        if !p.materials.iter().any(|x| x.id == m.id) {
            p.materials.push(m.clone());
        }
    }
    for l in &ex.refs.layers {
        if !p.layers.iter().any(|x| x.id == l.id) {
            p.layers.push(l.clone());
        }
    }
    let mut walls = Vec::new();
    for w in &ex.walls {
        let mut c = t.wall(w);
        c.id = next();
        map.insert(w.id, c.id);
        for o in c.openings.iter_mut() {
            let id = next();
            map.insert(o.id, id);
            o.id = id;
        }
        for n in c.niches.iter_mut() {
            let id = next();
            map.insert(n.id, id);
            n.id = id;
        }
        for l in c.linings.iter_mut() {
            let id = next();
            map.insert(l.id, id);
            l.id = id;
        }
        out.created.push(c.id);
        walls.push(c);
    }
    // Accroche au mur d'un élément copié : au mur copié, ou libre (REQ-10, REQ-11).
    let anchor = |map: &BTreeMap<ProjectId, ProjectId>, a: &plancraft_model::ElecAnchor| {
        map.get(&a.wall_id).map(|id| plancraft_model::ElecAnchor {
            wall_id: *id,
            offset: t.along(lengths[&a.wall_id], a.offset),
            side: a.side,
        })
    };
    let mut objects = Vec::new();
    for o in &ex.objects {
        let mut c = o.clone();
        c.id = next();
        c.point = t.point(o.point);
        c.rotation_deg = t.rotation_deg(o.rotation_deg);
        c.wall = o.wall.as_ref().and_then(|a| anchor(&map, a));
        if o.wall.is_some() && c.wall.is_none() {
            out.detached.push(c.id);
        }
        out.created.push(c.id);
        objects.push((o.id, c));
    }
    let mut devices = Vec::new();
    for d in &ex.devices {
        let mut c = d.clone();
        c.id = next();
        c.point = t.point(d.point);
        c.rotation_deg = t.rotation_deg(d.rotation_deg);
        c.wall = d.wall.as_ref().and_then(|a| anchor(&map, a));
        if d.wall.is_some() && c.wall.is_none() {
            out.detached.push(c.id);
        }
        out.created.push(c.id);
        devices.push((d.id, c));
    }
    for (old, c) in objects.iter().map(|(o, c)| (*o, c.id)) {
        map.insert(old, c);
    }
    for (old, c) in devices.iter().map(|(o, c)| (*o, c.id)) {
        map.insert(old, c);
    }
    let links: Vec<ElecLink> = ex
        .links
        .iter()
        .map(|l| ElecLink {
            id: next(),
            control_id: map[&l.control_id],
            target_id: map[&l.target_id],
        })
        .collect();
    // Identifiants tirés après ceux des liaisons.
    let mut hvac = Vec::new();
    for e in &ex.hvac {
        let mut c = e.clone();
        c.id = next();
        crate::hvac::transform(&mut c, t);
        c.wall = e.wall.as_ref().and_then(|a| anchor(&map, a));
        if e.wall.is_some() && c.wall.is_none() {
            out.detached.push(c.id);
        }
        out.created.push(c.id);
        map.insert(e.id, c.id);
        hvac.push(c);
    }
    for (old, layer) in &ex.object_layers {
        if let Some(new) = map.get(old) {
            p.object_layers.insert(*new, *layer);
        }
    }
    for (old, m) in &ex.finishes.objects {
        if let Some(new) = map.get(old) {
            p.finishes.objects.insert(*new, m.clone());
        }
    }
    for (old, m) in &ex.finishes.faces {
        if let Some(new) = map.get(old) {
            p.finishes.faces.insert(*new, m.clone());
        }
    }
    for (old, t) in &ex.finishes.textures {
        if let Some(new) = map.get(old) {
            p.finishes.textures.insert(*new, t.clone());
        }
    }
    p.electrical_links.extend(links);
    let level = &mut p.levels[li];
    level.walls.extend(walls);
    level.objects.extend(objects.into_iter().map(|(_, c)| c));
    level
        .electrical_devices
        .extend(devices.into_iter().map(|(_, c)| c));
    level.hvac.extend(hvac);
}

/// Identifiants d'une pose : ceux notés dans l'historique au rejeu, sinon de nouveaux.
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

/// État remis par `edit.restore` : les éléments d'un niveau et les tables du projet que les
/// commandes `edit.*` modifient.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    pub doc: String,
    pub level_id: ProjectId,
    pub walls: Vec<Wall>,
    pub rooms: Vec<Room>,
    pub room_counter: u32,
    pub objects: Vec<PlacedObject>,
    pub electrical_devices: Vec<ElecDevice>,
    pub cabinets: Vec<Cabinet>,
    pub electrical_links: Vec<ElecLink>,
    pub object_layers: BTreeMap<ProjectId, ProjectId>,
    pub finishes: Finishes,
    pub wall_types: Vec<WallType>,
    pub materials: Vec<ProjectMaterial>,
    pub layers: Vec<DrawingLayer>,
    /// Présents seulement pour l'annulation de `edit.move` et `edit.rotate` (S24.17).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appliances: Option<Vec<Appliance>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stairs: Option<Vec<Stair>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slabs: Option<Vec<Slab>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slab_openings: Option<Vec<SlabOpening>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pipes: Option<Vec<Pipe>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hvac: Option<Vec<HvacEquipment>>,
}

pub(crate) fn snapshot(doc: &str, p: &Project, li: usize) -> RestoreInput {
    let l = &p.levels[li];
    RestoreInput {
        doc: doc.to_owned(),
        level_id: l.id,
        walls: l.walls.clone(),
        rooms: l.rooms.clone(),
        room_counter: l.room_counter,
        objects: l.objects.clone(),
        electrical_devices: l.electrical_devices.clone(),
        cabinets: l.cabinets.clone(),
        electrical_links: p.electrical_links.clone(),
        object_layers: p.object_layers.clone(),
        finishes: p.finishes.clone(),
        wall_types: p.wall_types.clone(),
        materials: p.materials.clone(),
        layers: p.layers.clone(),
        appliances: None,
        stairs: None,
        slabs: None,
        slab_openings: None,
        pipes: None,
        hvac: (!l.hvac.is_empty()).then(|| l.hvac.clone()),
    }
}

/// Annulation d'une pose de `ex` : des équipements posés sur un niveau qui n'en avait pas doivent
/// en repartir.
fn before_place(doc: &str, p: &Project, li: usize, ex: &Extract) -> Inverse {
    let mut back = snapshot(doc, p, li);
    if !ex.hvac.is_empty() {
        back.hvac = Some(p.levels[li].hvac.clone());
    }
    Inverse::new(EditRestore::NAME, back)
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct RestoreOutput {}

/// Éléments d'un calque verrouillé accrochés à un mur du niveau.
fn locked_followers(p: &Project, li: usize) -> BTreeSet<ProjectId> {
    let l = &p.levels[li];
    let kind_of =
        |o: &PlacedObject| crate::object::item_of(o).map_or("furniture", |i| i.layer.kind());
    let objects = l.objects.iter().map(|o| (o.id, &o.wall, kind_of(o)));
    let cabinets = l.cabinets.iter().map(|c| (c.id, &c.wall, "cabinet"));
    let devices = l.electrical_devices.iter();
    let devices = devices.map(|d| (d.id, &d.wall, "electrical"));
    let hvac = l.hvac.iter().map(|e| (e.id, &e.wall, "hvac"));
    objects
        .chain(cabinets)
        .chain(devices)
        .chain(hvac)
        .filter(|(id, wall, kind)| wall.is_some() && crate::layer::is_locked(p, *id, kind))
        .map(|(id, ..)| id)
        .collect()
}

/// Laisse tels quels, dans la liste à remettre, les éléments verrouillés restés sur le même mur :
/// ils le suivent après la commande, comme quand il a bougé. Sans cela, déplacer un mur passerait
/// sous un calque verrouillé et l'annuler serait refusé.
fn leave<T: Clone>(
    locked: &BTreeSet<ProjectId>,
    now: &[T],
    back: &mut [T],
    key: impl Fn(&T) -> (ProjectId, &Option<plancraft_model::ElecAnchor>),
) {
    for b in back.iter_mut() {
        let (id, wall) = key(b);
        if !locked.contains(&id) {
            continue;
        }
        if let Some(n) = now.iter().find(|n| key(n) == (id, wall)) {
            *b = n.clone();
        }
    }
}

/// Annulation des commandes `edit.*` : remet les éléments du niveau et les tables du projet.
pub struct EditRestore;
impl CommandInfo for EditRestore {
    type Input = RestoreInput;
    type Output = RestoreOutput;
    const NAME: &'static str = "edit.restore";
    const SUMMARY_KEY: &'static str = "edit-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

impl Mutation<Workspace> for EditRestore {
    fn run(
        &self,
        mut input: RestoreInput,
        ws: &mut Workspace,
    ) -> Result<Done<RestoreOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let li = p
            .levels
            .iter()
            .position(|l| l.id == input.level_id)
            .ok_or_else(|| level_not_found(input.level_id))?;
        let mut back = snapshot(&input.doc, p, li);
        let locked = locked_followers(p, li);
        let l = &mut p.levels[li];
        leave(&locked, &l.objects, &mut input.objects, |o| (o.id, &o.wall));
        leave(&locked, &l.cabinets, &mut input.cabinets, |c| {
            (c.id, &c.wall)
        });
        leave(
            &locked,
            &l.electrical_devices,
            &mut input.electrical_devices,
            |d| (d.id, &d.wall),
        );
        if let Some(hvac) = input.hvac.as_mut() {
            leave(&locked, &l.hvac, hvac, |e| (e.id, &e.wall));
        }
        fn swap<T>(now: &mut Vec<T>, back: Option<Vec<T>>) -> Option<Vec<T>> {
            back.map(|b| std::mem::replace(now, b))
        }
        back.appliances = swap(&mut l.appliances, input.appliances);
        back.stairs = swap(&mut l.stairs, input.stairs);
        back.slabs = swap(&mut l.slabs, input.slabs);
        back.slab_openings = swap(&mut l.slab_openings, input.slab_openings);
        back.pipes = swap(&mut l.pipes, input.pipes);
        back.hvac = swap(&mut l.hvac, input.hvac);
        l.walls = input.walls;
        l.rooms = input.rooms;
        l.room_counter = input.room_counter;
        l.objects = input.objects;
        l.electrical_devices = input.electrical_devices;
        l.cabinets = input.cabinets;
        p.electrical_links = input.electrical_links;
        p.object_layers = input.object_layers;
        p.finishes = input.finishes;
        p.wall_types = input.wall_types;
        p.materials = input.materials;
        p.layers = input.layers;
        Ok(Done {
            output: RestoreOutput {},
            inverse: Inverse::new(EditRestore::NAME, back),
        })
    }
}

// --- edit.copy -------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CopyInput {
    pub doc: String,
    /// Murs, objets et appareils d'un même niveau.
    pub ids: Vec<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CopyOutput {
    /// Nombre d'éléments copiés (murs, baies, niches, objets, appareils).
    pub count: u64,
    /// Nombre par type : `wall`, `opening`, `niche`, `object`, `device`.
    pub kinds: BTreeMap<String, u64>,
    /// Emprise `[xmin, ymin, xmax, ymax]` en mm.
    pub bbox: [f64; 4],
}

pub struct EditCopy;
impl CommandInfo for EditCopy {
    type Input = CopyInput;
    type Output = CopyOutput;
    const NAME: &'static str = "edit.copy";
    const SUMMARY_KEY: &'static str = "edit-copy-summary";
    const ERRORS: &'static [&'static str] =
        &["doc_not_found", "element_not_found", "invalid_input"];
}

impl Session<Workspace> for EditCopy {
    fn run(&self, input: CopyInput, ws: &mut Workspace) -> Result<CopyOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let ex = extract(p, &input.doc, &input.ids, "ids", Self::NAME)?;
        let out = CopyOutput {
            count: ex.count() as u64,
            kinds: ex.kinds(),
            bbox: bbox(&ex.points()).unwrap_or_default(),
        };
        ws.clipboard = Some(ex);
        Ok(out)
    }
}

// --- edit.clipboard --------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ClipboardInput {}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ClipboardOutput {
    /// Nombre d'éléments dans le presse-papiers (0 s'il est vide).
    pub count: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_doc: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bbox: Option<[f64; 4]>,
}

pub struct EditClipboard;
impl CommandInfo for EditClipboard {
    type Input = ClipboardInput;
    type Output = ClipboardOutput;
    const NAME: &'static str = "edit.clipboard";
    const SUMMARY_KEY: &'static str = "edit-clipboard-summary";
    const EXAMPLES: &'static [Example] = &[Example {
        input: "{}",
        output: r#"{"count": 0}"#,
    }];
}

impl Query<Workspace> for EditClipboard {
    fn run(&self, _: ClipboardInput, ws: &Workspace) -> Result<ClipboardOutput, CommandError> {
        Ok(match &ws.clipboard {
            Some(ex) => ClipboardOutput {
                count: ex.count() as u64,
                source_doc: Some(ex.source_doc.clone()),
                bbox: bbox(&ex.points()),
            },
            None => ClipboardOutput {
                count: 0,
                source_doc: None,
                bbox: None,
            },
        })
    }
}

// --- edit.paste et edit.duplicate ------------------------------------------------------------

#[derive(Debug, Serialize, JsonSchema)]
pub struct PasteOutput {
    /// Éléments créés (murs, objets, appareils), dans l'ordre de l'extrait.
    pub created: Vec<ProjectId>,
    /// Copies accrochées à un mur qui n'a pas été copié, posées libres (REQ-11).
    pub detached: Vec<ProjectId>,
    /// Identifiants tirés, notés dans l'historique.
    #[serde(skip)]
    #[schemars(skip)]
    pub new_ids: Vec<ProjectId>,
    /// Extrait collé, noté dans l'historique.
    #[serde(skip)]
    #[schemars(skip)]
    pub extract: Option<Extract>,
}

fn record(input: &Value, ids: &[ProjectId], extract: Option<&Extract>) -> Value {
    let mut v = input.clone();
    v["new_ids"] = serde_json::to_value(ids).expect("identifiants sérialisables");
    if let Some(ex) = extract {
        v["extract"] = serde_json::to_value(ex).expect("extrait sérialisable");
    }
    v
}

/// Niveau cible : celui donné, sinon le niveau d'origine s'il existe dans le document, sinon
/// le premier niveau.
fn target_level(
    p: &Project,
    level_id: Option<ProjectId>,
    origin: ProjectId,
) -> Result<usize, CommandError> {
    match level_id {
        Some(id) => p
            .levels
            .iter()
            .position(|l| l.id == id)
            .ok_or_else(|| level_not_found(id)),
        None => Ok(p.levels.iter().position(|l| l.id == origin).unwrap_or(0)),
    }
}

/// Pose de `ex` décalé de `offset` : commun à `edit.paste` et `edit.duplicate`.
fn paste_into(
    ws: &mut Workspace,
    doc: &str,
    ex: &Extract,
    level_id: Option<ProjectId>,
    offset: [f64; 2],
    recorded: Option<Vec<ProjectId>>,
    cmd: &str,
) -> Result<(PasteOutput, Inverse), CommandError> {
    let ids = take_ids(ws, recorded, ex.ids_needed(), cmd)?;
    let p = &mut ws.doc_mut(doc)?.project;
    if p.levels.is_empty() {
        return Err(invalid(cmd, "/level_id"));
    }
    let li = target_level(p, level_id, ex.level_id)?;
    let inverse = before_place(doc, p, li, ex);
    let mut out = Placed::default();
    let mut it = ids.clone().into_iter();
    let t = Transform::translation(offset);
    place(p, li, ex, &t, &mut it, &mut out);
    name_rooms(p, li, ex, &[t]);
    Ok((
        PasteOutput {
            created: out.created,
            detached: out.detached,
            new_ids: ids,
            extract: None,
        },
        inverse,
    ))
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PasteInput {
    /// Document où coller (le presse-papiers peut venir d'un autre document ouvert).
    pub doc: String,
    /// Niveau cible ; par défaut le niveau d'origine s'il existe dans ce document, sinon le
    /// premier niveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
    /// Décalage en plan, en mm.
    #[serde(default)]
    pub offset: [f64; 2],
    /// Rempli par l'historique : identifiants des copies, pour un rejeu à l'identique.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_ids: Option<Vec<ProjectId>>,
    /// Rempli par l'historique : extrait collé (le presse-papiers n'est pas conservé).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extract: Option<Extract>,
}

pub struct EditPaste;
impl CommandInfo for EditPaste {
    type Input = PasteInput;
    type Output = PasteOutput;
    const NAME: &'static str = "edit.paste";
    const SUMMARY_KEY: &'static str = "edit-paste-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "clipboard_empty",
        "level_not_found",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for EditPaste {
    fn run(
        &self,
        input: PasteInput,
        ws: &mut Workspace,
    ) -> Result<Done<PasteOutput>, CommandError> {
        ws.doc(&input.doc)?;
        let ex = match input.extract {
            Some(ex) => ex,
            None => ws
                .clipboard
                .clone()
                .ok_or_else(|| CommandError::new("clipboard_empty"))?,
        };
        let (mut output, inverse) = paste_into(
            ws,
            &input.doc,
            &ex,
            input.level_id,
            input.offset,
            input.new_ids,
            Self::NAME,
        )?;
        output.extract = Some(ex);
        Ok(Done { output, inverse })
    }

    fn recorded_input(&self, input: &Value, output: &PasteOutput) -> Value {
        record(input, &output.new_ids, output.extract.as_ref())
    }
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DuplicateInput {
    pub doc: String,
    /// Murs, objets et appareils d'un même niveau.
    pub ids: Vec<ProjectId>,
    /// Décalage en plan, en mm.
    #[serde(default)]
    pub offset: [f64; 2],
    /// Niveau cible ; par défaut celui des éléments.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
    /// Rempli par l'historique : identifiants des copies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_ids: Option<Vec<ProjectId>>,
}

pub struct EditDuplicate;
impl CommandInfo for EditDuplicate {
    type Input = DuplicateInput;
    type Output = PasteOutput;
    const NAME: &'static str = "edit.duplicate";
    const SUMMARY_KEY: &'static str = "edit-duplicate-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "element_not_found",
        "level_not_found",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for EditDuplicate {
    fn run(
        &self,
        input: DuplicateInput,
        ws: &mut Workspace,
    ) -> Result<Done<PasteOutput>, CommandError> {
        let ex = extract(
            &ws.doc(&input.doc)?.project,
            &input.doc,
            &input.ids,
            "ids",
            Self::NAME,
        )?;
        let (output, inverse) = paste_into(
            ws,
            &input.doc,
            &ex,
            input.level_id,
            input.offset,
            input.new_ids,
            Self::NAME,
        )?;
        Ok(Done { output, inverse })
    }

    fn recorded_input(&self, input: &Value, output: &PasteOutput) -> Value {
        record(input, &output.new_ids, None)
    }
}

// --- edit.mirror -----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MirrorInput {
    pub doc: String,
    /// Murs, objets et appareils d'un même niveau.
    pub ids: Vec<ProjectId>,
    /// Axe de symétrie : deux points distincts, en mm.
    pub axis: [[f64; 2]; 2],
    /// Vrai : garder les originaux et créer des copies retournées (REQ-07).
    #[serde(default)]
    pub copy: bool,
    /// Rempli par l'historique : identifiants des copies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_ids: Option<Vec<ProjectId>>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct MirrorOutput {
    /// Copies créées (avec `copy`).
    pub created: Vec<ProjectId>,
    /// Éléments retournés sur place (sans `copy`).
    pub changed: Vec<ProjectId>,
    /// Éléments décrochés d'un mur qui n'est pas retourné, posés libres.
    pub detached: Vec<ProjectId>,
    #[serde(skip)]
    #[schemars(skip)]
    pub new_ids: Vec<ProjectId>,
}

pub struct EditMirror;
impl CommandInfo for EditMirror {
    type Input = MirrorInput;
    type Output = MirrorOutput;
    const NAME: &'static str = "edit.mirror";
    const SUMMARY_KEY: &'static str = "edit-mirror-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "element_not_found",
        "degenerate_axis",
        "layer_locked",
        "invalid_input",
    ];
}

/// Transforme sur place les éléments `ids` du niveau `li` (S01.9/REQ-06, S24.17) : les accroches aux murs
/// retournés se mesurent depuis leur nouveau départ ; un élément retourné accroché à un mur
/// qui ne l'est pas est décroché.
pub(crate) fn transform_in_place(
    p: &mut Project,
    li: usize,
    ids: &BTreeSet<ProjectId>,
    t: &Transform,
) -> (Vec<ProjectId>, Vec<ProjectId>) {
    let types = p.wall_types.clone();
    let level = &mut p.levels[li];
    let lengths: BTreeMap<ProjectId, f64> = level
        .walls
        .iter()
        .filter(|w| ids.contains(&w.id))
        .map(|w| (w.id, w.length()))
        .collect();
    let mut changed = Vec::new();
    let mut detached = Vec::new();
    // Pièces entourées par les murs retournés : leur contour suit, pour que la détection les
    // reconnaisse (nom, usage et identifiant gardés).
    let selected: Vec<Wall> = level
        .walls
        .iter()
        .filter(|w| ids.contains(&w.id))
        .cloned()
        .collect();
    let enclosed: BTreeSet<ProjectId> = enclosed_rooms(&level.rooms, &selected)
        .iter()
        .map(|r| r.id)
        .collect();
    for r in level.rooms.iter_mut().filter(|r| enclosed.contains(&r.id)) {
        r.polygon = room_polygon(r, t);
        r.label_point = r.label_point.map(|q| t.point(q));
    }
    for w in level.walls.iter_mut().filter(|w| ids.contains(&w.id)) {
        *w = t.wall(w);
        changed.push(w.id);
    }
    let fix = |a: &mut plancraft_model::ElecAnchor| {
        if let Some(len) = lengths.get(&a.wall_id) {
            a.offset = t.along(*len, a.offset);
        }
    };
    // Accroches de tous les éléments posés sur un mur retourné.
    for o in level.objects.iter_mut() {
        if let Some(a) = o.wall.as_mut() {
            fix(a);
        }
    }
    for c in level.cabinets.iter_mut() {
        if let Some(a) = c.wall.as_mut() {
            fix(a);
        }
    }
    // Désordres rattachés (S24.19) : la direction de prise de vue tourne avec le mur.
    for d in p.defects.iter_mut() {
        let Some(a) = d.wall.as_mut().filter(|a| lengths.contains_key(&a.wall_id)) else {
            continue;
        };
        fix(a);
        d.view_dir_deg = d.view_dir_deg.map(|v| {
            // `rotation_deg` prend le devant (-sin r, cos r), à 90° de la direction.
            (t.rotation_deg(v - 90.0) + 90.0).rem_euclid(360.0)
        });
    }
    let facings: BTreeMap<ProjectId, f64> = level
        .electrical_devices
        .iter()
        .filter(|d| ids.contains(&d.id))
        .map(|d| {
            (
                d.id,
                rotation_of(crate::elec::placement(level, &types, d).1),
            )
        })
        .collect();
    for d in level.electrical_devices.iter_mut() {
        if let Some(a) = d.wall.as_mut() {
            fix(a);
        }
    }
    for e in level.hvac.iter_mut() {
        if let Some(a) = e.wall.as_mut() {
            fix(a);
        }
    }
    for e in level.hvac.iter_mut().filter(|e| ids.contains(&e.id)) {
        changed.push(e.id);
        if e.wall
            .as_ref()
            .is_some_and(|a| lengths.contains_key(&a.wall_id))
        {
            continue; // suit son mur
        }
        if e.wall.take().is_some() {
            detached.push(e.id);
        }
        crate::hvac::transform(e, t);
    }
    for o in level.objects.iter_mut().filter(|o| ids.contains(&o.id)) {
        changed.push(o.id);
        if o.wall
            .as_ref()
            .is_some_and(|a| lengths.contains_key(&a.wall_id))
        {
            continue; // suit son mur
        }
        if o.wall.take().is_some() {
            detached.push(o.id);
        }
        o.point = t.point(o.point);
        o.rotation_deg = t.rotation_deg(o.rotation_deg);
    }
    for d in level
        .electrical_devices
        .iter_mut()
        .filter(|d| ids.contains(&d.id))
    {
        changed.push(d.id);
        if d.wall
            .as_ref()
            .is_some_and(|a| lengths.contains_key(&a.wall_id))
        {
            continue;
        }
        if d.wall.take().is_some() {
            detached.push(d.id);
        }
        d.point = t.point(d.point);
        d.rotation_deg = t.rotation_deg(facings[&d.id]);
    }
    (changed, detached)
}

impl Mutation<Workspace> for EditMirror {
    fn run(
        &self,
        input: MirrorInput,
        ws: &mut Workspace,
    ) -> Result<Done<MirrorOutput>, CommandError> {
        let t = Transform::mirror(input.axis[0], input.axis[1])
            .ok_or_else(|| CommandError::new("degenerate_axis").at("/axis"))?;
        let ex = extract(
            &ws.doc(&input.doc)?.project,
            &input.doc,
            &input.ids,
            "ids",
            Self::NAME,
        )?;
        let ids = if input.copy {
            take_ids(ws, input.new_ids, ex.ids_needed(), Self::NAME)?
        } else {
            Vec::new()
        };
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let li = p
            .levels
            .iter()
            .position(|l| l.id == ex.level_id)
            .expect("niveau de l'extrait");
        let inverse = before_place(&input.doc, p, li, &ex);
        let output = if input.copy {
            let mut out = Placed::default();
            let mut it = ids.clone().into_iter();
            place(p, li, &ex, &t, &mut it, &mut out);
            name_rooms(p, li, &ex, &[t]);
            MirrorOutput {
                created: out.created,
                changed: Vec::new(),
                detached: out.detached,
                new_ids: ids,
            }
        } else {
            let set: BTreeSet<ProjectId> = input.ids.iter().copied().collect();
            let (changed, detached) = transform_in_place(p, li, &set, &t);
            MirrorOutput {
                created: Vec::new(),
                changed,
                detached,
                new_ids: Vec::new(),
            }
        };
        Ok(Done { output, inverse })
    }

    fn recorded_input(&self, input: &Value, output: &MirrorOutput) -> Value {
        if output.new_ids.is_empty() {
            return input.clone();
        }
        record(input, &output.new_ids, None)
    }
}

// --- edit.array ------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ArrayKind {
    /// Copies alignées, espacées de `step`.
    Linear,
    /// Copies tournées de `angle` autour de `center`.
    Polar,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ArrayInput {
    pub doc: String,
    /// Murs, objets et appareils d'un même niveau.
    pub ids: Vec<ProjectId>,
    pub kind: ArrayKind,
    /// Nombre d'exemplaires, original compris (2 à 500).
    pub count: u32,
    /// Réseau linéaire : vecteur entre deux exemplaires, en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<[f64; 2]>,
    /// Réseau polaire : centre de rotation, en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub center: Option<[f64; 2]>,
    /// Réseau polaire : angle entre deux exemplaires, en degrés (sens trigonométrique).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub angle: Option<f64>,
    /// Rempli par l'historique : identifiants des copies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_ids: Option<Vec<ProjectId>>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ArrayOutput {
    /// Éléments créés, exemplaire par exemplaire.
    pub created: Vec<ProjectId>,
    /// Copies décrochées d'un mur qui n'est pas répété.
    pub detached: Vec<ProjectId>,
    #[serde(skip)]
    #[schemars(skip)]
    pub new_ids: Vec<ProjectId>,
}

pub struct EditArray;
impl CommandInfo for EditArray {
    type Input = ArrayInput;
    type Output = ArrayOutput;
    const NAME: &'static str = "edit.array";
    const SUMMARY_KEY: &'static str = "edit-array-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "element_not_found",
        "array_too_large",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for EditArray {
    fn run(
        &self,
        input: ArrayInput,
        ws: &mut Workspace,
    ) -> Result<Done<ArrayOutput>, CommandError> {
        if input.count > MAX_ARRAY {
            return Err(CommandError::new("array_too_large")
                .param("count", input.count.to_string())
                .param("max", MAX_ARRAY.to_string())
                .at("/count"));
        }
        if input.count < 2 {
            return Err(invalid(Self::NAME, "/count"));
        }
        let at = |k: u32| -> Result<Transform, CommandError> {
            let k = f64::from(k);
            match input.kind {
                ArrayKind::Linear => {
                    let s = input.step.ok_or_else(|| invalid(Self::NAME, "/step"))?;
                    Ok(Transform::translation([round(s[0] * k), round(s[1] * k)]))
                }
                ArrayKind::Polar => {
                    let c = input.center.ok_or_else(|| invalid(Self::NAME, "/center"))?;
                    let a = input.angle.ok_or_else(|| invalid(Self::NAME, "/angle"))?;
                    Ok(Transform::rotation(c, a * k))
                }
            }
        };
        at(1)?;
        let ex = extract(
            &ws.doc(&input.doc)?.project,
            &input.doc,
            &input.ids,
            "ids",
            Self::NAME,
        )?;
        let copies = (input.count - 1) as usize;
        let ids = take_ids(ws, input.new_ids, ex.ids_needed() * copies, Self::NAME)?;
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let li = p
            .levels
            .iter()
            .position(|l| l.id == ex.level_id)
            .expect("niveau de l'extrait");
        let inverse = before_place(&input.doc, p, li, &ex);
        let mut out = Placed::default();
        let mut it = ids.clone().into_iter();
        let mut transforms = Vec::new();
        for k in 1..input.count {
            let t = at(k)?;
            place(p, li, &ex, &t, &mut it, &mut out);
            transforms.push(t);
        }
        name_rooms(p, li, &ex, &transforms);
        Ok(Done {
            output: ArrayOutput {
                created: out.created,
                detached: out.detached,
                new_ids: ids,
            },
            inverse,
        })
    }

    fn recorded_input(&self, input: &Value, output: &ArrayOutput) -> Value {
        record(input, &output.new_ids, None)
    }
}
