//! Pièces : `room.detect`, `room.update`, `room.restore`, `room.list` et détection automatique
//! (S05.1).
//!
//! Une pièce est un espace fermé par des murs, cloisons ou doublages (`plancraft-geom::rooms`).
//! Après chaque commande modifiante qui change les limites d'un niveau, la détection tourne dans
//! la même opération d'historique ([`after_mutation`]) : l'inverse de la commande devient une
//! suite `command.sequence` qui remet aussi les pièces d'avant, pour une annulation exacte.
//!
//! Identifiants : une pièce garde le sien tant qu'elle recouvre le plus sa version précédente
//! (REQ-02 à REQ-04) ; une nouvelle pièce prend un identifiant **déterministe** tiré du niveau et
//! de son compteur de pièces, pour que rétablir et rejouer redonnent les mêmes.

use plancraft_geom::rooms::{overlap_area, region_area, room_boundaries, room_regions, Region};
use plancraft_geom::slabs::difference;
use plancraft_model::{
    Level, Project, ProjectId, Room, RoomState, RoomUsage, SlabBasis, Wall, WallType,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::confined::{rerun, Reach};
use crate::file::Nothing;
use crate::history::retarget;
use crate::project::Workspace;
use crate::wall::level_not_found;
use crate::{CommandError, CommandInfo, Done, Inverse, Kind, Mutation, Query, Registry};

/// Part de la surface d'une ancienne pièce reprise par une autre pièce au-delà de laquelle elle
/// est fusionnée (REQ-04) plutôt que marquée non fermée (REQ-05).
const MERGE_SHARE: f64 = 0.5;

/// Recouvrement minimal pour apparier deux pièces, en mm².
const MIN_OVERLAP: f64 = 1.0;

/// Part du tour d'une pièce ouverte dans le dessin que des murs doivent encore border pour qu'elle
/// existe : un mur manquant sur quatre en laisse les trois quarts ; d'une extension effacée, il ne
/// reste que le mur commun, ou deux dans un angle.
pub(crate) const BORDERED: f64 = 0.6;

/// Part de la pièce d'origine qu'un local fermé doit avoir pour reprendre son identité quand le reste
/// n'existe plus : en dessous, c'est un placard ou un WC, pas la pièce redessinée.
const HEIR_SHARE: f64 = 0.25;

/// Pas de parcours du tour d'une pièce, et distance à laquelle un mur le borde encore, en mm.
const BORDER_STEP: f64 = 100.0;
const NEAR: f64 = 300.0;

fn room_not_found(id: ProjectId) -> CommandError {
    CommandError::new("room_not_found")
        .param("room_id", id.to_string())
        .at("/room_id")
}

/// Identifiant de la `n`-ième pièce créée sur le niveau `level` (UUID version 8).
pub fn room_id(level: ProjectId, n: u32) -> ProjectId {
    plancraft_model::derived_id(level, n, b"room")
}

/// Emprise des murs d'un niveau.
pub(crate) fn solids(level: &Level, types: &[WallType]) -> Vec<Region> {
    let rings = room_boundaries(&level.walls, types);
    rings.into_iter().map(|r| vec![r]).collect()
}

/// Part du tour d'une pièce que des murs bordent encore, de 0 à 1.
pub(crate) fn bordered(r: &Room, solids: &[Region]) -> f64 {
    let Some(ring) = r.polygon.first() else {
        return 0.0;
    };
    let near = |q: [f64; 2]| {
        let mut all = solids.iter();
        all.any(|s| plancraft_geom::label::signed_distance(s, q) >= -NEAR)
    };
    let (mut on, mut all) = (0.0, 0.0);
    for (i, a) in ring.iter().enumerate() {
        let b = ring[(i + 1) % ring.len()];
        let d = [b[0] - a[0], b[1] - a[1]];
        let len = d[0].hypot(d[1]);
        let n = (len / BORDER_STEP).ceil().max(1.0) as usize;
        let at = |k: usize| (k as f64 + 0.5) / n as f64;
        let hits = (0..n).filter(|&k| near([a[0] + d[0] * at(k), a[1] + d[1] * at(k)]));
        on += len * hits.count() as f64 / n as f64;
        all += len;
    }
    on / all.max(1.0)
}

/// Bilan d'une détection.
#[derive(Debug, Default, Clone, Serialize, JsonSchema)]
pub struct DetectOutput {
    /// Pièces nouvelles.
    pub created: Vec<ProjectId>,
    /// Pièces gardées, contour recalculé.
    pub updated: Vec<ProjectId>,
    /// Pièces dont l'espace n'est plus fermé (REQ-05).
    pub unclosed: Vec<ProjectId>,
}

/// Retire du contour d'une pièce ouverte les locaux fermés dessinés dedans, pour que rien ne compte
/// deux fois. Un local qui couperait la pièce en morceaux la laisse telle quelle.
fn carve(polygon: &mut Region, regions: &[Region]) {
    for r in regions {
        let ov = overlap_area(r, polygon);
        if ov <= MIN_OVERLAP || ov < region_area(r) * MERGE_SHARE {
            continue;
        }
        let rest = difference(polygon, r);
        let outer = |i: usize| {
            (0..rest.len()).filter(|&k| k != i).all(|k| {
                let other = vec![rest[k].clone()];
                plancraft_geom::label::signed_distance(&other, rest[i][0]) <= 0.0
            })
        };
        if (0..rest.len()).filter(|&i| outer(i)).count() == 1 {
            *polygon = rest;
        }
    }
}

/// Nom donné d'office à la pièce numéro `n` d'un niveau.
fn default_name(language: &str, n: u32) -> String {
    let mut params = Map::new();
    params.insert("n".into(), json!(n));
    crate::i18n::translate(language, "room-default-name", &params)
}

/// Une donnée du projet cite la pièce `id` : revêtement, faux plafond, calepinage, équipement… Son
/// état chauffé ne compte pas s'il est celui de `room`, d'où il vient (S19.3/REQ-05).
fn cited(p: &Project, id: ProjectId, room: ProjectId) -> bool {
    let mut rest = p.clone();
    for level in &mut rest.levels {
        level.rooms.retain(|r| r.id != id);
    }
    let heated = &mut rest.thermal.heated_rooms;
    if heated.get(&id) == heated.get(&room) {
        heated.remove(&id);
    }
    // Un projet illisible compte comme cité : rien ne se perd.
    serde_json::to_string(&rest).map_or(true, |text| text.contains(&id.to_string()))
}

/// Pièce redessinée plus petite par étapes : le local fermé, encore sans rien de saisi, a été
/// découpé dans la pièce ouverte (ils se touchent sans l'épaisseur d'un mur), puis les murs du reste
/// sont partis. Il reprend l'identité de la pièce et le reste disparaît.
fn inherit(p: &mut Project, i: usize, out: &mut DetectOutput) {
    let level = &p.levels[i];
    if level.rooms.iter().all(|r| r.state == RoomState::Closed) {
        return;
    }
    let (types, language) = (&p.wall_types, p.language.as_str());
    let walls = solids(level, types);
    let unnamed = |r: &Room| {
        r.state == RoomState::Closed
            && r.color.is_none()
            && r.ceiling.is_none()
            && r.label_point.is_none()
            && r.lot_id.is_none()
            && (1..=level.room_counter)
                .find(|n| room_id(level.id, *n) == r.id)
                .is_some_and(|n| r.name == default_name(language, n))
    };
    let mut free: Vec<ProjectId> = level
        .rooms
        .iter()
        .filter(|r| unnamed(r))
        .map(|r| r.id)
        .collect();
    let gone: Vec<Room> = level
        .rooms
        .iter()
        .filter(|r| r.state == RoomState::NotClosed && bordered(r, &walls) < BORDERED)
        .cloned()
        .collect();
    for mut room in gone {
        let rest = region_area(&room.polygon);
        let heir = p.levels[i]
            .rooms
            .iter()
            .filter(|r| free.contains(&r.id) && touches(&room.polygon, &r.polygon))
            // Coupé dans un garage ou une cave, il en a déjà l'usage.
            .filter(|r| r.usage.is_none() || r.usage == room.usage)
            .map(|r| (region_area(&r.polygon), r))
            .filter(|(a, _)| *a >= (a + rest) * HEIR_SHARE)
            .filter(|(_, r)| !cited(p, r.id, room.id))
            .max_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, heir)) = heir else { continue };
        let heir_id = heir.id;
        room.polygon = heir.polygon.clone();
        room.state = RoomState::Closed;
        crate::room_label::keep_inside(&mut room);
        free.retain(|x| *x != heir_id);
        p.thermal.heated_rooms.remove(&heir_id);
        let level = &mut p.levels[i];
        level.rooms.retain(|r| r.id != heir_id);
        out.created.retain(|x| *x != heir_id);
        out.updated.retain(|x| *x != heir_id);
        out.unclosed.retain(|x| *x != room.id);
        out.updated.push(room.id);
        if let Some(old) = level.rooms.iter_mut().find(|r| r.id == room.id) {
            *old = room;
        }
    }
}

/// Deux contours qui partagent un bout de bord, sans mur entre eux.
fn touches(a: &Region, b: &Region) -> bool {
    a.iter().any(|ring| {
        (0..ring.len()).any(|i| {
            let (p, q) = (ring[i], ring[(i + 1) % ring.len()]);
            let n = ((q[0] - p[0]).hypot(q[1] - p[1]) / BORDER_STEP).ceil() as usize;
            (0..n).any(|k| {
                let t = (k as f64 + 0.5) / n as f64;
                let at = [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t];
                plancraft_geom::label::signed_distance(b, at).abs() < 1.0
            })
        })
    })
}

/// Recalcule les pièces d'un niveau en gardant les identifiants (REQ-01 à REQ-05, REQ-11).
pub fn detect_level(level: &mut Level, types: &[WallType], language: &str) -> DetectOutput {
    let regions = room_regions(&level.walls, types);
    let old = std::mem::take(&mut level.rooms);
    // Pièce déjà ouverte que ses murs bordent encore : un local fermé dessiné dedans, qui n'en
    // reprend qu'une petite part, est une autre pièce.
    let walls = match old.iter().any(|o| o.state == RoomState::NotClosed) {
        true => solids(level, types),
        false => Vec::new(),
    };
    let still_open: Vec<bool> = old
        .iter()
        .map(|o| o.state == RoomState::NotClosed && bordered(o, &walls) >= BORDERED)
        .collect();
    // Appariement glouton : le plus grand recouvrement d'abord.
    let mut pairs: Vec<(f64, usize, usize)> = Vec::new();
    for (ri, r) in regions.iter().enumerate() {
        for (oi, o) in old.iter().enumerate() {
            let ov = overlap_area(r, &o.polygon);
            let inner = still_open[oi] && ov < region_area(&o.polygon) * MERGE_SHARE;
            if ov > MIN_OVERLAP && !inner {
                pairs.push((ov, ri, oi));
            }
        }
    }
    pairs.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    let mut region_of = vec![None; old.len()];
    let mut taken = vec![false; regions.len()];
    for &(_, ri, oi) in &pairs {
        if region_of[oi].is_none() && !taken[ri] {
            region_of[oi] = Some(ri);
            taken[ri] = true;
        }
    }
    let mut out = DetectOutput::default();
    for (oi, mut room) in old.into_iter().enumerate() {
        match region_of[oi] {
            Some(ri) => {
                room.polygon = regions[ri].clone();
                room.state = RoomState::Closed;
                // Étiquette déplacée restée hors de la pièce : de nouveau automatique (S05.3/REQ-07).
                crate::room_label::keep_inside(&mut room);
                out.updated.push(room.id);
                level.rooms.push(room);
            }
            None => {
                // Reprise par une pièce voisine (fusion) : elle disparaît ; sinon non fermée.
                let area = region_area(&room.polygon).max(MIN_OVERLAP);
                let absorbed = pairs
                    .iter()
                    .filter(|p| p.2 == oi && taken[p.1])
                    .map(|p| p.0)
                    .fold(0.0, f64::max);
                if absorbed / area < MERGE_SHARE {
                    room.state = RoomState::NotClosed;
                    if still_open[oi] {
                        carve(&mut room.polygon, &regions);
                    }
                    out.unclosed.push(room.id);
                    level.rooms.push(room);
                }
            }
        }
    }
    for (ri, region) in regions.into_iter().enumerate() {
        if taken[ri] {
            continue;
        }
        level.room_counter += 1;
        let n = level.room_counter;
        let id = room_id(level.id, n);
        level.rooms.push(Room {
            id,
            name: default_name(language, n),
            usage: None,
            color: None,
            polygon: region,
            state: RoomState::Closed,
            ceiling: None,
            label_point: None,
            lot_id: None,
        });
        out.created.push(id);
    }
    out
}

/// Limites d'un niveau qui comptent pour les pièces : murs sans leurs ouvertures.
fn boundaries(walls: &[Wall]) -> Vec<Wall> {
    walls
        .iter()
        .map(|w| Wall {
            openings: Vec::new(),
            niches: Vec::new(),
            contact: Default::default(),
            photos: Vec::new(),
            ..w.clone()
        })
        .collect()
}

/// Suite de toute commande modifiante : détecte les pièces des niveaux dont les limites ont
/// changé et complète l'inverse pour remettre les pièces d'avant.
pub fn after_mutation(before: &Workspace, after: &mut Workspace, inverse: Inverse) -> Inverse {
    // Variantes (S13.3) : état de référence du suivi, pris avant les suites ci-dessous.
    let variant_base = crate::variant::track_base(before, after);
    // Objets importés (S12.5) : fiches et maillages à jour après annulation ou rejeu.
    for doc in after.docs.values() {
        crate::imported::cache(doc);
    }
    let mut steps = Vec::new();
    let mut target_doc = None;
    for (name, doc) in after.docs.iter_mut() {
        let p = &mut doc.project;
        let old = before.docs.get(name).map(|d| &d.project);
        if let Some(old) = old {
            crate::survey::keep_photos(old, p);
        }
        let types = p.wall_types.clone();
        let language = p.language.clone();
        let types_changed = old.is_none_or(|o| o.wall_types != p.wall_types);
        let heated_before = p.thermal.heated_rooms.clone();
        let mut created = Vec::new();
        for i in 0..p.levels.len() {
            let level = &mut p.levels[i];
            let prev = old.and_then(|o| o.levels.iter().find(|l| l.id == level.id));
            let level_slab_empty = level
                .slabs
                .iter()
                .any(|s| s.basis == SlabBasis::Level && s.polygon.is_empty());
            let changed = match prev {
                Some(prev) => types_changed || boundaries(&prev.walls) != boundaries(&level.walls),
                None => !level.walls.is_empty() && level.rooms.is_empty(),
            } || (level_slab_empty && !level.walls.is_empty());
            if !changed {
                continue;
            }
            let rooms_before = (level.rooms.clone(), level.room_counter);
            let slabs_before = level.slabs.clone();
            let mut found = detect_level(level, &types, &language);
            inherit(p, i, &mut found);
            created.extend(found.created);
            let level = &mut p.levels[i];
            // Planchers liés au niveau ou aux pièces (S04.1/REQ-01, REQ-10).
            crate::slab::sync_level(level, &types);
            let Some(prev) = prev else {
                continue;
            };
            // État à remettre à l'annulation : celui d'avant la commande.
            if (level.rooms.clone(), level.room_counter) != rooms_before {
                steps.push(Inverse::new(
                    RoomRestore::NAME,
                    RestoreInput {
                        doc: name.clone(),
                        level_id: prev.id,
                        rooms: prev.rooms.clone(),
                        room_counter: prev.room_counter,
                    },
                ));
                target_doc = Some(name.clone());
            }
            if level.slabs != slabs_before {
                steps.push(Inverse::new(
                    crate::slab::SlabRestore::NAME,
                    crate::slab::RestoreInput {
                        doc: name.clone(),
                        level_id: prev.id,
                        slabs: prev.slabs.clone(),
                    },
                ));
                target_doc = Some(name.clone());
            }
        }
        let freed = p.thermal.heated_rooms != heated_before;
        // Pièce coupée en deux : la nouvelle part garde l'état chauffé ou non (S19.3/REQ-05).
        if let Some(step) = old.and_then(|o| crate::thermal::inherit(name, o, p, &created)) {
            steps.push(step);
            target_doc = Some(name.clone());
        }
        // État chauffé d'un local qui a repris l'identité de sa pièce.
        if let Some(old) = old.filter(|_| freed) {
            let before = old.thermal.clone();
            steps.push(crate::thermal::restore(name.clone(), before));
            target_doc = Some(name.clone());
        }
    }
    // Annuler remet chaque élément tel qu'il était : rien ne suit un mur ou un meuble en plus.
    if !after.undoing() {
        // Lucarnes pendantes dont la baie a bougé avec son mur (S15.6).
        for (doc, step) in crate::roof::follow_walls(before, after) {
            steps.push(step);
            target_doc = Some(doc);
        }
        // Lucarnes pendantes dont la hauteur suit la fenêtre.
        for (doc, step) in crate::roof::follow_heights(before, after) {
            steps.push(step);
            target_doc = Some(doc);
        }
        // Appareils électriques accrochés aux murs qui ont bougé (S08.1/REQ-09).
        for (doc, step) in crate::elec::follow_walls(before, after) {
            steps.push(step);
            target_doc = Some(doc);
        }
        // Équipements de chauffage et de ventilation accrochés aux murs (S19.1).
        for (doc, step) in crate::hvac::follow_walls(before, after) {
            steps.push(step);
            target_doc = Some(doc);
        }
        // Objets de bibliothèque adossés aux murs qui ont bougé (S14.4/REQ-08).
        for (doc, step) in crate::object::follow_walls(before, after) {
            steps.push(step);
            target_doc = Some(doc);
        }
        // Meubles de cuisine adossés aux murs qui ont bougé (S10.1/REQ-08).
        for (doc, step) in crate::kitchen::follow_walls(before, after) {
            steps.push(step);
            target_doc = Some(doc);
        }
        // Désordres rattachés aux murs qui ont bougé (S24.19).
        for (doc, step) in crate::defect::follow_walls(before, after) {
            steps.push(step);
            target_doc = Some(doc);
        }
        // Plans de travail qui suivent leurs meubles (S10.2/REQ-04).
        for (doc, step) in crate::worktop::sync(before, after) {
            steps.push(step);
            target_doc = Some(doc);
        }
        // Électroménager encastré qui suit son meuble (S10.3).
        for (doc, step) in crate::appliance::sync(before, after) {
            steps.push(step);
            target_doc = Some(doc);
        }
    }
    // Phase active donnée aux objets créés (S16.2/REQ-02).
    for (doc, step) in crate::phase::assign(before, after) {
        steps.push(step);
        target_doc = Some(doc);
    }
    // Cotes et repères accrochés à un objet disparu (S07.2/REQ-05).
    for (doc, step) in crate::annotation::prune(before, after) {
        steps.push(step);
        target_doc = Some(doc);
    }
    // Variantes (S13.3) : entrées changées notées dans la variante courante.
    crate::variant::track(&variant_base, after);
    match target_doc {
        None => inverse,
        Some(doc) => {
            let mut all = vec![inverse];
            all.extend(steps);
            Inverse::new(CommandSequence::NAME, SequenceInput { doc, steps: all })
        }
    }
}

// --- command.sequence ------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SequenceInput {
    /// Document visé ; remplace le document de chaque étape.
    pub doc: String,
    /// Commandes à exécuter dans l'ordre, chacune `{command, input}`.
    #[schemars(length(min = 1))]
    pub steps: Vec<Inverse>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SequenceOutput {
    /// Nombre d'étapes exécutées.
    pub steps: u64,
}

pub struct CommandSequence;
impl CommandInfo for CommandSequence {
    type Input = SequenceInput;
    type Output = SequenceOutput;
    const NAME: &'static str = "command.sequence";
    const SUMMARY_KEY: &'static str = "command-sequence-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "command_not_found",
        "outside_project",
        "step_not_allowed",
    ];
}

fn sequence(
    reg: &Registry<Workspace>,
    input: Value,
    ws: &mut Workspace,
) -> Result<Value, CommandError> {
    let SequenceInput { doc, steps } = serde_json::from_value(input).map_err(|e| {
        CommandError::new(crate::codes::INVALID_INPUT)
            .param("command", CommandSequence::NAME)
            .param("field", "/")
            .param("detail", e.to_string())
    })?;
    ws.doc(&doc)?;
    for s in &steps {
        rerun(
            reg,
            &s.command,
            retarget(&s.input, &doc),
            ws,
            Reach::Session,
        )?;
    }
    Ok(json!({ "steps": steps.len() }))
}

// --- room.detect -----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LevelInput {
    /// Document visé.
    pub doc: String,
    /// Niveau dont les pièces sont recalculées.
    pub level_id: ProjectId,
}

pub struct RoomDetect;
impl CommandInfo for RoomDetect {
    type Input = LevelInput;
    type Output = DetectOutput;
    const NAME: &'static str = "room.detect";
    const SUMMARY_KEY: &'static str = "room-detect-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

fn level_mut(p: &mut Project, id: ProjectId) -> Result<&mut Level, CommandError> {
    p.levels
        .iter_mut()
        .find(|l| l.id == id)
        .ok_or_else(|| level_not_found(id))
}

impl Mutation<Workspace> for RoomDetect {
    fn run(
        &self,
        input: LevelInput,
        ws: &mut Workspace,
    ) -> Result<Done<DetectOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let types = p.wall_types.clone();
        let language = p.language.clone();
        let level = level_mut(p, input.level_id)?;
        let inverse = Inverse::new(
            RoomRestore::NAME,
            RestoreInput {
                doc: input.doc,
                level_id: level.id,
                rooms: level.rooms.clone(),
                room_counter: level.room_counter,
            },
        );
        let output = detect_level(level, &types, &language);
        Ok(Done { output, inverse })
    }
}

// --- room.restore ----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé.
    pub doc: String,
    pub level_id: ProjectId,
    /// Pièces du niveau, telles quelles.
    pub rooms: Vec<Room>,
    /// Compteur de pièces du niveau.
    pub room_counter: u32,
}

pub struct RoomRestore;
impl CommandInfo for RoomRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "room.restore";
    const SUMMARY_KEY: &'static str = "room-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

impl Mutation<Workspace> for RoomRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let level = level_mut(p, input.level_id)?;
        let rooms = std::mem::replace(&mut level.rooms, input.rooms);
        let counter = std::mem::replace(&mut level.room_counter, input.room_counter);
        Ok(Done {
            output: Nothing {},
            inverse: Inverse::new(
                Self::NAME,
                RestoreInput {
                    doc: input.doc,
                    level_id: input.level_id,
                    rooms,
                    room_counter: counter,
                },
            ),
        })
    }
}

// --- room.update -----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateInput {
    /// Document visé.
    pub doc: String,
    pub room_id: ProjectId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub name: Option<String>,
    /// Usage de la pièce (liste fermée, libellés traduits).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<RoomUsage>,
    /// Couleur `#rrggbb`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(regex(pattern = r"^#[0-9a-fA-F]{6}$"))]
    pub color: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct UpdateOutput {
    pub room_id: ProjectId,
}

pub struct RoomUpdate;
impl CommandInfo for RoomUpdate {
    type Input = UpdateInput;
    type Output = UpdateOutput;
    const NAME: &'static str = "room.update";
    const SUMMARY_KEY: &'static str = "room-update-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "room_not_found", "invalid_input"];
}

impl Mutation<Workspace> for RoomUpdate {
    fn run(
        &self,
        input: UpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<UpdateOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let level = p
            .levels
            .iter_mut()
            .find(|l| l.rooms.iter().any(|r| r.id == input.room_id))
            .ok_or_else(|| room_not_found(input.room_id))?;
        if input.name.as_deref().is_some_and(|n| n.trim().is_empty()) {
            return Err(crate::wall::invalid(Self::NAME, "/name"));
        }
        let inverse = Inverse::new(
            RoomRestore::NAME,
            RestoreInput {
                doc: input.doc,
                level_id: level.id,
                rooms: level.rooms.clone(),
                room_counter: level.room_counter,
            },
        );
        let room = level
            .rooms
            .iter_mut()
            .find(|r| r.id == input.room_id)
            .expect("pièce trouvée");
        if let Some(name) = input.name {
            room.name = name;
        }
        if input.usage.is_some() {
            room.usage = input.usage;
        }
        if input.color.is_some() {
            room.color = input.color;
        }
        Ok(Done {
            output: UpdateOutput {
                room_id: input.room_id,
            },
            inverse,
        })
    }
}

// --- room.list -------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Document visé.
    pub doc: String,
    /// Seulement les pièces de ce niveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
    /// Pièces selon l'état d'une phase (S16.1/REQ-09) : `existing`, `demolition`, `project` ou
    /// `overlay` ; absente : pièces du modèle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<plancraft_model::ViewPhase>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedRoom {
    pub room_id: ProjectId,
    pub level_id: ProjectId,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usage: Option<RoomUsage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// Contour : anneau extérieur puis trous, en mm.
    pub polygon: Region,
    /// `closed` ou `not_closed`.
    pub state: RoomState,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    pub rooms: Vec<ListedRoom>,
}

pub struct RoomList;
impl CommandInfo for RoomList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "room.list";
    const SUMMARY_KEY: &'static str = "room-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

impl Query<Workspace> for RoomList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        if let Some(id) = input.level_id {
            if !p.levels.iter().any(|l| l.id == id) {
                return Err(level_not_found(id));
            }
        }
        let p = crate::phase::visible_project(p, input.phase);
        let rooms = p
            .levels
            .iter()
            .filter(|l| input.level_id.is_none_or(|id| id == l.id))
            .flat_map(|l| {
                l.rooms.iter().map(|r| ListedRoom {
                    room_id: r.id,
                    level_id: l.id,
                    name: r.name.clone(),
                    usage: r.usage,
                    color: r.color.clone(),
                    polygon: r.polygon.clone(),
                    state: r.state,
                })
            })
            .collect();
        Ok(ListOutput { rooms })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_meta::<CommandSequence>(Kind::Write, sequence)?;
    reg.register_mutation(RoomDetect)?;
    reg.register_mutation(RoomUpdate)?;
    reg.register_mutation(RoomRestore)?;
    reg.register_query(RoomList)?;
    crate::room_label::register(reg)?;
    reg.set_after_mutation(after_mutation);
    Ok(())
}
