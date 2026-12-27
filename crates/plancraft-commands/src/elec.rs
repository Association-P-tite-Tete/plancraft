//! Symboles électriques (S08.1) : `elec.place`, `elec.update`, `elec.delete`, `elec.restore`,
//! `elec.list`.
//!
//! Un appareil (prise, commande, point lumineux, point spécialisé) appartient à un niveau. Le
//! catalogue (`data/elec/devices.json`) donne sa pose, murale ou au plafond, et sa hauteur par
//! défaut, valeur usuelle sans portée réglementaire (les contrôles de hauteur relèvent du
//! référentiel de règles, S08.4). Un appareil mural s'accroche à la face de mur la plus proche
//! (accrochage ferme à moins de [`SNAP_ATTACH_DISTANCE`], simple proposition jusqu'à
//! [`SNAP_SUGGEST_DISTANCE`]), regarde vers la pièce et suit le mur quand il bouge
//! ([`follow_walls`]). Un appareil au plafond suit la pente du plafond de sa pièce, moins sa
//! suspension ([`ceiling_device_height`]). Sa pièce se déduit de sa position à chaque lecture. Les symboles de plan viennent du jeu de la convention
//! graphique du projet (`data/symbols/<jeu>/elec.json`, S23.5), le jeu français à défaut
//! ([`symbol_set`]). Les liaisons
//! de commande (S08.2) sont dans [`crate::elec_link`] : supprimer un appareil retire ses
//! liaisons dans la même opération.

use std::collections::BTreeMap;

use plancraft_geom::WallFrame;
use plancraft_model::{
    ElecAnchor, ElecDevice, ElecKind, ElecLink, Level, Project, ProjectId, Wall, WallSide, WallType,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::file::{Nothing, Warning};
use crate::project::Workspace;
use crate::wall::{invalid, level_not_found};
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

/// Accrochage ferme (décision du 2026-12-12) : à moins de cette distance d'une face de mur, en
/// mm, un appareil mural sans mur imposé se colle au parement, orienté perpendiculairement au
/// mur vers la pièce (tolérance de saisie, pas une règle).
pub const SNAP_ATTACH_DISTANCE: f64 = 200.0;

/// Attraction douce (décision du 2026-12-12) : au-delà de [`SNAP_ATTACH_DISTANCE`] et jusqu'à
/// cette distance, en mm, l'appareil reste libre (prise de sol, îlot) ; la commande propose
/// seulement la face la plus proche (ligne d'attache, [`SnapState::Suggested`]). Au-delà :
/// appareil libre, sans proposition.
pub const SNAP_SUGGEST_DISTANCE: f64 = 500.0;

/// Accrochage d'un appareil, rendu par `elec.place` et `elec.update`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SnapState {
    /// Accroché à une face de mur (mur imposé, ou face à moins de [`SNAP_ATTACH_DISTANCE`]).
    Attached,
    /// Libre, mais une face de mur est proposée (entre [`SNAP_ATTACH_DISTANCE`] et
    /// [`SNAP_SUGGEST_DISTANCE`]) : `suggested_wall_id`, `suggested_point` ; `elec.update` avec
    /// ce `wall_id` l'y accroche.
    Suggested,
    /// Libre : appareil au plafond, ou mural loin de tout mur.
    Free,
}

/// Recul depuis la face du mur pour chercher la pièce d'un appareil accroché, en mm : la face
/// est le bord même de la pièce.
const ROOM_PROBE: f64 = 10.0;

// --- Catalogue -------------------------------------------------------------------------------

/// Pose d'un type d'appareil.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Mounting {
    /// Accroché à la face de mur la plus proche.
    Wall,
    /// Au plafond : hauteur du plafond de la pièce au point de l'appareil, moins la suspension.
    Ceiling,
}

/// Fiche d'un type d'appareil du catalogue.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CatalogEntry {
    pub kind: ElecKind,
    pub mounting: Mounting,
    /// Hauteur de pose par défaut en mm ; absente au plafond.
    #[serde(default)]
    pub height: Option<f64>,
}

#[derive(Deserialize)]
struct Catalog {
    devices: Vec<CatalogEntry>,
}

/// Catalogue fourni des types d'appareils.
pub fn catalog() -> &'static [CatalogEntry] {
    static CATALOG: std::sync::OnceLock<Vec<CatalogEntry>> = std::sync::OnceLock::new();
    CATALOG.get_or_init(|| {
        serde_json::from_str::<Catalog>(include_str!("../../../data/elec/devices.json"))
            .expect("catalogue électrique fourni valide")
            .devices
    })
}

/// Fiche du type `kind` (chaque type est au catalogue, test REQ-12).
pub fn entry(kind: ElecKind) -> &'static CatalogEntry {
    catalog()
        .iter()
        .find(|e| e.kind == kind)
        .expect("type électrique au catalogue")
}

// --- Jeux de symboles ------------------------------------------------------------------------

/// Primitive d'un symbole, dans le repère local de l'appareil (mm ; origine au point de pose,
/// +y vers la pièce).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Primitive {
    /// Ligne brisée.
    Line(Vec<[f64; 2]>),
    Circle {
        center: [f64; 2],
        r: f64,
    },
    /// Arc de `from` à `to` degrés, sens trigonométrique.
    Arc {
        center: [f64; 2],
        r: f64,
        from: f64,
        to: f64,
    },
    /// Texte centré sur `at` (ligne de base), toujours à l'endroit.
    Text {
        at: [f64; 2],
        h: f64,
        s: String,
    },
}

/// Jeu de symboles électriques d'un pays.
#[derive(Debug, Clone, Deserialize)]
pub struct SymbolSet {
    /// Nom du jeu : code pays en minuscules (`fr`).
    pub set: String,
    pub symbols: BTreeMap<ElecKind, Vec<Primitive>>,
}

/// Jeux fournis, le français en premier (repli de tous les pays).
pub fn symbol_sets() -> &'static [SymbolSet] {
    static SETS: std::sync::OnceLock<Vec<SymbolSet>> = std::sync::OnceLock::new();
    SETS.get_or_init(|| {
        [include_str!("../../../data/symbols/fr/elec.json")]
            .iter()
            .map(|s| serde_json::from_str(s).expect("jeu de symboles fourni valide"))
            .collect()
    })
}

/// Jeu de symboles de la convention graphique `convention` (S23.5 : `locale.graphic_conventions`
/// du projet, déclarée par le pack de la juridiction ou de son parent), le français s'il n'en a
/// pas (S08.1/REQ-12, S23.5/REQ-02).
pub fn symbol_set(convention: &str) -> &'static SymbolSet {
    symbol_set_in(symbol_sets(), convention)
}

/// [`symbol_set`] parmi `sets` (le premier est le jeu français, repli de tous).
pub fn symbol_set_in<'a>(sets: &'a [SymbolSet], convention: &str) -> &'a SymbolSet {
    sets.iter()
        .find(|s| s.set.eq_ignore_ascii_case(convention))
        .unwrap_or(&sets[0])
}

/// Symbole d'un type dans le jeu de la convention, repris du jeu français s'il y manque.
pub fn symbol(convention: &str, kind: ElecKind) -> &'static [Primitive] {
    symbol_in(symbol_sets(), convention, kind).0
}

/// Symbole d'un type parmi `sets` ; `true` quand il manque au jeu actif et vient du jeu français
/// (S23.5/REQ-06).
pub fn symbol_in<'a>(
    sets: &'a [SymbolSet],
    convention: &str,
    kind: ElecKind,
) -> (&'a [Primitive], bool) {
    match symbol_set_in(sets, convention).symbols.get(&kind) {
        Some(prims) => (prims.as_slice(), false),
        None => (sets[0].symbols.get(&kind).map_or(&[], Vec::as_slice), true),
    }
}

/// Convention graphique du projet (S23.5), en minuscules.
pub fn convention(p: &Project) -> String {
    p.locale.graphic_conventions.to_ascii_lowercase()
}

/// Avertissement d'un symbole repris du jeu français (S23.5/REQ-06).
pub fn symbol_fallback(set: &str, kind: ElecKind) -> Warning {
    let mut params = serde_json::Map::new();
    params.insert("set".into(), Value::String(set.to_owned()));
    params.insert(
        "kind".into(),
        serde_json::to_value(kind).unwrap_or(Value::Null),
    );
    Warning {
        code: "symbol_fallback".into(),
        message_key: "warning-symbol-fallback".into(),
        params,
    }
}

// --- Géométrie -------------------------------------------------------------------------------

/// Point de pose et direction du regard (vecteur unitaire, +y local) d'un appareil.
pub fn placement(level: &Level, types: &[WallType], d: &ElecDevice) -> ([f64; 2], [f64; 2]) {
    if let Some(a) = &d.wall {
        if let Some(w) = level.walls.iter().find(|w| w.id == a.wall_id) {
            let f = WallFrame::of(w, types);
            return (d.point, facing(&f, a.side));
        }
    }
    let t = d.rotation_deg.to_radians();
    (d.point, [-t.sin(), t.cos()])
}

fn facing(f: &WallFrame, side: WallSide) -> [f64; 2] {
    match side {
        WallSide::Left => f.n,
        WallSide::Right => [-f.n[0], -f.n[1]],
    }
}

/// Direction du regard en degrés, dans `[0, 360)`.
pub fn facing_deg(dir: [f64; 2]) -> f64 {
    let a = dir[1].atan2(dir[0]).to_degrees();
    let a = if a.abs() < 1e-9 { 0.0 } else { a };
    (a + 360.0) % 360.0
}

/// Point de la face finie `side` du mur `w` à la position `t` : devant le doublage s'il y en a un.
/// C'est là que se posent les appareils, les objets et les meubles.
pub(crate) fn finished_point(w: &Wall, f: &WallFrame, side: WallSide, t: f64) -> [f64; 2] {
    finished_under(w, f, side, t, 0.0)
}

/// [`finished_point`] d'un élément large de `width` centré en `t` : devant le plus épais des
/// doublages qu'il couvre, même en partie.
pub(crate) fn finished_under(
    w: &Wall,
    f: &WallFrame,
    side: WallSide,
    t: f64,
    width: f64,
) -> [f64; 2] {
    let (q, dir) = (f.at(t, f.face(side)), facing(f, side));
    let (lo, hi) = (t - width / 2.0 + COVERED, t + width / 2.0 - COVERED);
    let depth = w
        .linings
        .iter()
        .filter(|l| {
            l.side == side && l.from.unwrap_or(0.0) < hi && lo < l.to.unwrap_or(f64::INFINITY)
        })
        .map(|l| l.thickness())
        .fold(lining_depth(w, side, t), f64::max);
    [q[0] + dir[0] * depth, q[1] + dir[1] * depth]
}

/// Face de mur la plus proche du point `p` (celles du mur `wall_id` s'il est donné), doublage
/// compris : distance, accroche et pied de la perpendiculaire sur la face finie.
pub fn nearest_face(
    level: &Level,
    types: &[WallType],
    p: [f64; 2],
    wall_id: Option<ProjectId>,
) -> Option<(f64, ElecAnchor, [f64; 2])> {
    let mut best: Option<(f64, ElecAnchor, [f64; 2])> = None;
    for w in level
        .walls
        .iter()
        .filter(|w| wall_id.is_none_or(|id| id == w.id))
    {
        let f = WallFrame::of(w, types);
        let (dx, dy) = (p[0] - f.origin[0], p[1] - f.origin[1]);
        let t_raw = dx * f.d[0] + dy * f.d[1];
        let s = dx * f.n[0] + dy * f.n[1];
        let t = t_raw.clamp(0.0, w.length());
        for (side, o) in [
            (WallSide::Right, f.lo - lining_depth(w, WallSide::Right, t)),
            (WallSide::Left, f.hi + lining_depth(w, WallSide::Left, t)),
        ] {
            let dist = (t_raw - t).hypot(s - o);
            if best.as_ref().is_none_or(|b| dist < b.0) {
                let anchor = ElecAnchor {
                    wall_id: w.id,
                    offset: t,
                    side,
                };
                best = Some((dist, anchor, f.at(t, o)));
            }
        }
    }
    best
}

/// Accroche du point `p` : au mur `wall_id` s'il est donné, quelle que soit la distance ; sinon
/// à la face la plus proche si elle est à moins de [`SNAP_ATTACH_DISTANCE`]. Rend l'accroche et
/// le point posé.
pub fn snap(
    level: &Level,
    types: &[WallType],
    p: [f64; 2],
    wall_id: Option<ProjectId>,
) -> Option<(ElecAnchor, [f64; 2])> {
    nearest_face(level, types, p, wall_id)
        .filter(|b| wall_id.is_some() || b.0 <= SNAP_ATTACH_DISTANCE)
        .map(|(_, a, q)| (a, q))
}

/// Accrochage d'un appareil posé : accroché, proposé (mur et pied de la ligne d'attache) ou
/// libre.
pub fn snap_state(
    level: &Level,
    types: &[WallType],
    d: &ElecDevice,
) -> (SnapState, Option<(ProjectId, [f64; 2])>) {
    if d.wall.is_some() {
        return (SnapState::Attached, None);
    }
    if entry(d.kind).mounting == Mounting::Wall {
        if let Some((_, a, q)) =
            nearest_face(level, types, d.point, None).filter(|b| b.0 <= SNAP_SUGGEST_DISTANCE)
        {
            return (SnapState::Suggested, Some((a.wall_id, q)));
        }
    }
    (SnapState::Free, None)
}

/// Hauteur du plafond au point `p` du niveau : plafond (rampant ou non) de la pièce qui contient
/// le point, sinon `flat`, la hauteur sous plafond du niveau (S04.4).
pub fn ceiling_at(level: &Level, flat: f64, p: [f64; 2]) -> f64 {
    let h = level
        .rooms
        .iter()
        .find(|r| plancraft_geom::ceiling::contains(&r.polygon, p))
        .map_or(flat, |r| {
            plancraft_geom::ceiling::height_at(r.ceiling.as_ref(), flat, p)
        });
    // Au centième de millimètre : le dernier bit du calcul de pente varie d'une plateforme à
    // l'autre (arm64), la hauteur publiée doit être la même partout.
    (h * 100.0).round() / 100.0
}

/// Hauteur d'un appareil au plafond (décision du 2026-12-12) : plafond au point de l'appareil,
/// pente d'un rampant comprise, moins la suspension ; jamais sous le sol.
pub fn ceiling_device_height(level: &Level, flat: f64, p: [f64; 2], suspension: f64) -> f64 {
    (ceiling_at(level, flat, p) - suspension).max(0.0)
}

/// Recouvrement, en mm, à partir duquel un élément est devant un doublage : bord à bord, il ne
/// l'est pas.
const COVERED: f64 = 1.0;

/// Épaisseur du doublage posé sur la face `side` à la position `t` du mur, en mm ; 0 sans
/// doublage. La pièce commence devant lui, pas à la face du mur.
pub(crate) fn lining_depth(w: &Wall, side: WallSide, t: f64) -> f64 {
    w.linings
        .iter()
        .filter(|l| {
            l.side == side && l.from.unwrap_or(0.0) <= t && t <= l.to.unwrap_or(f64::INFINITY)
        })
        .map(|l| l.thickness())
        .fold(0.0, f64::max)
}

/// Pièce qui contient l'appareil (REQ-08) ; un appareil accroché se cherche juste devant sa
/// face.
pub fn room_of(level: &Level, types: &[WallType], d: &ElecDevice) -> Option<ProjectId> {
    let (p, dir) = placement(level, types, d);
    let probe = match &d.wall {
        Some(a) => {
            // Depuis la face actuelle : un appareil resté dans l'isolant garde sa pièce.
            let q = anchored_point(level, types, a).unwrap_or(p);
            [q[0] + dir[0] * ROOM_PROBE, q[1] + dir[1] * ROOM_PROBE]
        }
        None => p,
    };
    level
        .rooms
        .iter()
        .find(|r| plancraft_geom::ceiling::contains(&r.polygon, probe))
        .map(|r| r.id)
}

/// Point de pose d'un appareil accroché, d'après la position actuelle de son mur ; `None` si le
/// mur a disparu.
pub(crate) fn anchored_point(
    level: &Level,
    types: &[WallType],
    a: &ElecAnchor,
) -> Option<[f64; 2]> {
    let w = level.walls.iter().find(|w| w.id == a.wall_id)?;
    let f = WallFrame::of(w, types);
    Some(finished_point(
        w,
        &f,
        a.side,
        a.offset.clamp(0.0, w.length()),
    ))
}

/// Le mur de l'accroche a-t-il changé ou disparu depuis `prev` ? Un élément dont le mur n'a pas
/// bougé garde sa place, même si un autre mur du niveau change.
pub(crate) fn wall_changed(
    prev: Option<&Level>,
    level: &Level,
    types_changed: bool,
    a: &ElecAnchor,
) -> bool {
    let of = |l: &'_ Level| l.walls.iter().find(|w| w.id == a.wall_id).cloned();
    let now = of(level);
    types_changed || now.is_none() || prev.is_none_or(|pl| of(pl) != now)
}

/// Suite de toute commande modifiante (REQ-09) : les appareils accrochés aux murs qui ont bougé
/// suivent leur face ; ceux dont le mur a disparu restent en place, sans accroche. Les appareils
/// au plafond reprennent la hauteur du plafond à leur point (plafond rampant, hauteur du niveau
/// ou pièce changés). Rend, par document, l'étape d'annulation qui remet les appareils d'avant.
pub fn follow_walls(before: &Workspace, after: &mut Workspace) -> Vec<(String, Inverse)> {
    let mut steps = Vec::new();
    for (name, doc) in after.docs.iter_mut() {
        let p = &mut doc.project;
        let old = before.docs.get(name).map(|d| &d.project);
        let types = p.wall_types.clone();
        let types_changed = old.is_none_or(|o| o.wall_types != p.wall_types);
        let flats: Vec<f64> = p
            .levels
            .iter()
            .map(|l| plancraft_model::clear_height(l, &p.levels))
            .collect();
        for (level, flat) in p.levels.iter_mut().zip(flats) {
            if level.electrical_devices.is_empty() {
                continue;
            }
            let prev = old.and_then(|o| o.levels.iter().find(|l| l.id == level.id));
            let mut devices = level.electrical_devices.clone();
            for d in devices.iter_mut() {
                if entry(d.kind).mounting == Mounting::Ceiling {
                    let h = ceiling_device_height(level, flat, d.point, d.suspension);
                    if (h - d.height).abs() > 1e-9 {
                        d.height = h;
                    }
                    continue;
                }
                let Some(a) = &d.wall else { continue };
                if !wall_changed(prev, level, types_changed, a) {
                    continue;
                }
                match anchored_point(level, &types, a) {
                    Some(q) => d.point = q,
                    None => d.wall = None,
                }
            }
            if devices == level.electrical_devices {
                continue;
            }
            level.electrical_devices = devices;
            if let Some(prev) = prev {
                steps.push((
                    name.clone(),
                    restore_inverse(name.clone(), prev.id, prev.electrical_devices.clone()),
                ));
            }
        }
    }
    steps
}

// --- Erreurs, avertissements -----------------------------------------------------------------

fn device_not_found(id: ProjectId) -> CommandError {
    CommandError::new("device_not_found")
        .param("device_id", id.to_string())
        .at("/device_id")
}

fn wall_not_found(id: ProjectId) -> CommandError {
    CommandError::new("wall_not_found")
        .param("wall_id", id.to_string())
        .at("/wall_id")
}

fn outside_room(id: ProjectId) -> Warning {
    let mut params = serde_json::Map::new();
    params.insert("device_id".into(), Value::String(id.to_string()));
    Warning {
        code: "elec_outside_room".into(),
        message_key: "warning-elec-outside-room".into(),
        params,
    }
}

pub(crate) fn restore_inverse(
    doc: String,
    level_id: ProjectId,
    devices: Vec<ElecDevice>,
) -> Inverse {
    Inverse::new(
        ElecRestore::NAME,
        RestoreInput {
            doc,
            level_id,
            devices,
            links: None,
        },
    )
}

fn find(p: &Project, id: ProjectId) -> Option<(usize, usize)> {
    p.levels.iter().enumerate().find_map(|(li, l)| {
        l.electrical_devices
            .iter()
            .position(|d| d.id == id)
            .map(|di| (li, di))
    })
}

/// Pose (ou repose) d'un appareil sur son niveau : accroche au mur pour un appareil mural.
fn locate(
    command: &str,
    level: &Level,
    types: &[WallType],
    d: &mut ElecDevice,
    point: [f64; 2],
    wall_id: Option<ProjectId>,
) -> Result<(), CommandError> {
    d.point = point;
    d.wall = None;
    match entry(d.kind).mounting {
        Mounting::Ceiling if wall_id.is_some() => Err(invalid(command, "/wall_id")),
        Mounting::Ceiling => Ok(()),
        Mounting::Wall => {
            if let Some(id) = wall_id {
                if !level.walls.iter().any(|w| w.id == id) {
                    return Err(wall_not_found(id));
                }
            }
            if let Some((a, q)) = snap(level, types, point, wall_id) {
                d.point = q;
                d.wall = Some(a);
            }
            Ok(())
        }
    }
}

/// Hauteur d'un appareil mural sans hauteur donnée : celle du type (REQ-05).
fn default_height(kind: ElecKind) -> f64 {
    entry(kind).height.unwrap_or(0.0)
}

/// Hauteur d'un appareil au plafond posé au point `point` du niveau, avec sa suspension ; une
/// suspension qui descendrait sous le sol est refusée.
fn hanging_height(
    command: &str,
    p: &Project,
    level: &Level,
    point: [f64; 2],
    suspension: f64,
) -> Result<f64, CommandError> {
    let flat = plancraft_model::clear_height(level, &p.levels);
    let ceiling = ceiling_at(level, flat, point);
    if !(suspension.is_finite() && suspension >= 0.0 && suspension <= ceiling) {
        return Err(invalid(command, "/suspension"));
    }
    Ok(ceiling - suspension)
}

/// Hauteur et suspension d'un appareil (REQ-05) : au plafond, la hauteur se calcule (une
/// hauteur donnée est refusée) ; au mur, la hauteur donnée ou celle du type, sans suspension.
pub(crate) fn heights(
    command: &str,
    p: &Project,
    level: &Level,
    d: &ElecDevice,
    height: Option<f64>,
    suspension: Option<f64>,
) -> Result<(f64, f64), CommandError> {
    match entry(d.kind).mounting {
        Mounting::Ceiling => {
            if height.is_some() {
                return Err(invalid(command, "/height"));
            }
            let s = suspension.unwrap_or(0.0);
            Ok((hanging_height(command, p, level, d.point, s)?, s))
        }
        Mounting::Wall => {
            if suspension.is_some_and(|s| s != 0.0) {
                return Err(invalid(command, "/suspension"));
            }
            Ok((height.unwrap_or_else(|| default_height(d.kind)), 0.0))
        }
    }
}

// --- elec.place ------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlaceInput {
    /// Document visé.
    pub doc: String,
    pub level_id: ProjectId,
    pub kind: ElecKind,
    /// Point visé `[x, y]` en mm ; un appareil mural s'accroche à la face de mur la plus proche.
    pub point: [f64; 2],
    /// Hauteur de pose en mm (appareil mural) ; par défaut celle du type. Refusée au plafond :
    /// la hauteur y suit le plafond au point de l'appareil (voir `suspension`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub height: Option<f64>,
    /// Suspension d'un appareil au plafond (luminaire suspendu, tige), en mm sous le plafond ;
    /// 0 par défaut. Refusée pour un appareil mural.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub suspension: Option<f64>,
    /// Nombre de postes du bloc (prises multiples sous un seul symbole).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1))]
    pub quantity: Option<u32>,
    /// Mur imposé pour l'accroche (appareil mural seulement).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall_id: Option<ProjectId>,
    /// Orientation d'un appareil libre, en degrés.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation_deg: Option<f64>,
    /// Identifiant imposé (rejeu) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct PlaceOutput {
    pub device_id: ProjectId,
    /// Pièce qui contient l'appareil.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub room_id: Option<ProjectId>,
    /// Mur d'accroche.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wall_id: Option<ProjectId>,
    /// Accrochage : `attached` (collé à la face, mur dans `wall_id`), `suggested` (libre, face
    /// proposée entre 200 et 500 mm) ou `free`.
    pub snap: SnapState,
    /// Mur proposé (`snap: suggested`) : `elec.update` avec ce `wall_id` y accroche l'appareil.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggested_wall_id: Option<ProjectId>,
    /// Pied de la ligne d'attache sur la face proposée (`snap: suggested`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggested_point: Option<[f64; 2]>,
    /// Point posé (sur la face finie du mur, doublage compris, pour un appareil accroché).
    pub point: [f64; 2],
    /// Hauteur de pose en mm (au plafond : plafond au point, moins la suspension).
    pub height: f64,
    /// `elec_outside_room` si l'appareil n'est dans aucune pièce.
    pub warnings: Vec<Warning>,
}

pub struct ElecPlace;
impl CommandInfo for ElecPlace {
    type Input = PlaceInput;
    type Output = PlaceOutput;
    const NAME: &'static str = "elec.place";
    const SUMMARY_KEY: &'static str = "elec-place-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "level_not_found",
        "wall_not_found",
        "invalid_input",
    ];
}

fn placed(level: &Level, types: &[WallType], d: &ElecDevice) -> PlaceOutput {
    let room_id = room_of(level, types, d);
    let (snap, suggested) = snap_state(level, types, d);
    PlaceOutput {
        device_id: d.id,
        room_id,
        wall_id: d.wall.as_ref().map(|a| a.wall_id),
        snap,
        suggested_wall_id: suggested.map(|s| s.0),
        suggested_point: suggested.map(|s| s.1),
        point: d.point,
        height: d.height,
        warnings: if room_id.is_none() {
            vec![outside_room(d.id)]
        } else {
            Vec::new()
        },
    }
}

impl Mutation<Workspace> for ElecPlace {
    fn run(
        &self,
        input: PlaceInput,
        ws: &mut Workspace,
    ) -> Result<Done<PlaceOutput>, CommandError> {
        let fresh = ws.new_id();
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let li = p
            .levels
            .iter()
            .position(|l| l.id == input.level_id)
            .ok_or_else(|| level_not_found(input.level_id))?;
        let id = input.device_id.unwrap_or(fresh);
        if find(p, id).is_some() {
            return Err(invalid(Self::NAME, "/device_id"));
        }
        let level = &p.levels[li];
        let mut d = ElecDevice {
            id,
            kind: input.kind,
            point: input.point,
            height: 0.0,
            suspension: 0.0,
            quantity: input.quantity.unwrap_or(1).max(1),
            rotation_deg: input.rotation_deg.unwrap_or(0.0),
            wall: None,
        };
        locate(
            Self::NAME,
            level,
            &p.wall_types,
            &mut d,
            input.point,
            input.wall_id,
        )?;
        (d.height, d.suspension) =
            heights(Self::NAME, p, level, &d, input.height, input.suspension)?;
        let output = placed(level, &p.wall_types, &d);
        let inverse = restore_inverse(input.doc, level.id, level.electrical_devices.clone());
        p.levels[li].electrical_devices.push(d);
        Ok(Done { output, inverse })
    }

    fn recorded_input(&self, input: &Value, output: &PlaceOutput) -> Value {
        let mut v = input.clone();
        v["device_id"] = Value::String(output.device_id.to_string());
        v
    }
}

// --- elec.update -----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateInput {
    /// Document visé.
    pub doc: String,
    pub device_id: ProjectId,
    /// Nouveau type ; sans `height`, la hauteur devient celle du nouveau type (au plafond : celle
    /// du plafond au point).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<ElecKind>,
    /// Nouveau point visé ; l'appareil est réaccroché (au plafond : sa hauteur suit le plafond
    /// au nouveau point).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub point: Option<[f64; 2]>,
    /// Hauteur de pose en mm (appareil mural seulement).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub height: Option<f64>,
    /// Suspension sous le plafond en mm (appareil au plafond seulement).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub suspension: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1))]
    pub quantity: Option<u32>,
    /// Mur imposé pour l'accroche.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall_id: Option<ProjectId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation_deg: Option<f64>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct UpdateOutput {
    pub device_id: ProjectId,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub room_id: Option<ProjectId>,
    /// Mur d'accroche.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wall_id: Option<ProjectId>,
    /// Accrochage, comme pour `elec.place`.
    pub snap: SnapState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggested_wall_id: Option<ProjectId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggested_point: Option<[f64; 2]>,
    pub point: [f64; 2],
    pub height: f64,
    pub warnings: Vec<Warning>,
}

pub struct ElecUpdate;
impl CommandInfo for ElecUpdate {
    type Input = UpdateInput;
    type Output = UpdateOutput;
    const NAME: &'static str = "elec.update";
    const SUMMARY_KEY: &'static str = "elec-update-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "device_not_found",
        "wall_not_found",
        "invalid_input",
        "elec_link_incompatible",
    ];
}

impl Mutation<Workspace> for ElecUpdate {
    fn run(
        &self,
        input: UpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<UpdateOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, di) = find(p, input.device_id).ok_or_else(|| device_not_found(input.device_id))?;
        let level = &p.levels[li];
        let current = level.electrical_devices[di].clone();
        let mut d = current.clone();
        let kind_changed = input.kind.is_some_and(|k| k != current.kind);
        d.kind = input.kind.unwrap_or(current.kind);
        if kind_changed {
            // S08.2 : le nouveau type doit pouvoir tenir les liaisons de l'appareil.
            for k in p.electrical_links.iter() {
                let kind = |id| crate::elec_link::device(p, id).map(|x| x.kind);
                let ok = if k.control_id == d.id {
                    kind(k.target_id).is_none_or(|t| crate::elec_link::drives(d.kind, t))
                } else if k.target_id == d.id {
                    kind(k.control_id).is_none_or(|c| crate::elec_link::drives(c, d.kind))
                } else {
                    true
                };
                if !ok {
                    return Err(CommandError::new("elec_link_incompatible")
                        .param("link_id", k.id.to_string())
                        .at("/kind"));
                }
            }
        }
        d.quantity = input.quantity.unwrap_or(current.quantity).max(1);
        d.rotation_deg = input.rotation_deg.unwrap_or(current.rotation_deg);
        let remount = entry(d.kind).mounting != entry(current.kind).mounting;
        if input.point.is_some() || input.wall_id.is_some() || remount {
            locate(
                Self::NAME,
                level,
                &p.wall_types,
                &mut d,
                input.point.unwrap_or(current.point),
                input.wall_id,
            )?;
        }
        // Hauteur : celle donnée, sinon (au mur) la même ou celle du nouveau type ; au plafond,
        // toujours recalculée au point avec la suspension donnée ou gardée.
        let (height, suspension) = match entry(d.kind).mounting {
            Mounting::Wall if input.height.is_none() && !kind_changed => {
                (Some(current.height), input.suspension)
            }
            Mounting::Wall => (input.height, input.suspension),
            Mounting::Ceiling if remount => (input.height, input.suspension),
            Mounting::Ceiling => (
                input.height,
                Some(input.suspension.unwrap_or(current.suspension)),
            ),
        };
        (d.height, d.suspension) = heights(Self::NAME, p, level, &d, height, suspension)?;
        let out = placed(level, &p.wall_types, &d);
        let inverse = restore_inverse(input.doc, level.id, level.electrical_devices.clone());
        p.levels[li].electrical_devices[di] = d;
        Ok(Done {
            output: UpdateOutput {
                device_id: input.device_id,
                room_id: out.room_id,
                wall_id: out.wall_id,
                snap: out.snap,
                suggested_wall_id: out.suggested_wall_id,
                suggested_point: out.suggested_point,
                point: out.point,
                height: out.height,
                warnings: out.warnings,
            },
            inverse,
        })
    }
}

// --- elec.delete -----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    /// Document visé.
    pub doc: String,
    pub device_id: ProjectId,
}

pub struct ElecDelete;
impl CommandInfo for ElecDelete {
    type Input = DeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "elec.delete";
    const SUMMARY_KEY: &'static str = "elec-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "device_not_found"];
}

impl Mutation<Workspace> for ElecDelete {
    fn run(&self, input: DeleteInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, di) = find(p, input.device_id).ok_or_else(|| device_not_found(input.device_id))?;
        let links_before = p.electrical_links.clone();
        // REQ-06 (S08.2) : les liaisons de l'appareil partent avec lui.
        let dropped = crate::elec_link::drop_links_of(&mut p.electrical_links, input.device_id);
        let level = &mut p.levels[li];
        let mut inverse = RestoreInput {
            doc: input.doc,
            level_id: level.id,
            devices: level.electrical_devices.clone(),
            links: None,
        };
        if dropped {
            inverse.links = Some(links_before);
        }
        let inverse = Inverse::new(ElecRestore::NAME, inverse);
        level.electrical_devices.remove(di);
        Ok(Done {
            output: Nothing {},
            inverse,
        })
    }
}

// --- elec.restore ----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé.
    pub doc: String,
    pub level_id: ProjectId,
    /// Appareils du niveau, tels quels.
    pub devices: Vec<ElecDevice>,
    /// Liaisons de commande du projet, telles quelles (S08.2) ; absent : inchangées.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub links: Option<Vec<ElecLink>>,
}

pub struct ElecRestore;
impl CommandInfo for ElecRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "elec.restore";
    const SUMMARY_KEY: &'static str = "elec-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

impl Mutation<Workspace> for ElecRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let level = p
            .levels
            .iter_mut()
            .find(|l| l.id == input.level_id)
            .ok_or_else(|| level_not_found(input.level_id))?;
        let before = std::mem::replace(&mut level.electrical_devices, input.devices);
        let links = input
            .links
            .map(|links| std::mem::replace(&mut p.electrical_links, links));
        Ok(Done {
            output: Nothing {},
            inverse: Inverse::new(
                ElecRestore::NAME,
                RestoreInput {
                    doc: input.doc,
                    level_id: input.level_id,
                    devices: before,
                    links,
                },
            ),
        })
    }
}

// --- elec.list -------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Document visé.
    pub doc: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedDevice {
    pub device_id: ProjectId,
    pub level_id: ProjectId,
    pub kind: ElecKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub room_id: Option<ProjectId>,
    pub point: [f64; 2],
    /// Direction du regard du symbole, en degrés (0 = +x, sens trigonométrique).
    pub facing_deg: f64,
    pub height: f64,
    /// Suspension sous le plafond en mm (appareil au plafond suspendu).
    #[serde(skip_serializing_if = "is_zero")]
    pub suspension: f64,
    pub quantity: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wall_id: Option<ProjectId>,
    /// Circuit d'alimentation (S08.3) ; absent si l'appareil n'est rattaché à aucun circuit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub circuit_id: Option<ProjectId>,
}

/// Liaison de commande listée (S08.2).
#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedLink {
    pub link_id: ProjectId,
    pub control_id: ProjectId,
    pub target_id: ProjectId,
    /// Montage du point commandé.
    pub assembly: crate::elec_link::Assembly,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    /// Jeu de symboles de la convention graphique du projet (`fr` à défaut, S23.5).
    pub symbol_set: String,
    /// Appareils par niveau puis par pièce (dans l'ordre des pièces, hors pièce à la fin).
    pub devices: Vec<ListedDevice>,
    /// Liaisons de commande dont au moins un appareil est listé (S08.2).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<ListedLink>,
    /// Avertissements : point lumineux listé sans commande (`elec_light_without_control`,
    /// S08.2/REQ-07).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<Warning>,
}

fn light_without_control(id: ProjectId) -> Warning {
    let mut params = serde_json::Map::new();
    params.insert("device_id".into(), Value::String(id.to_string()));
    Warning {
        code: "elec_light_without_control".into(),
        message_key: "warning-elec-light-without-control".into(),
        params,
    }
}

pub struct ElecList;
impl CommandInfo for ElecList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "elec.list";
    const SUMMARY_KEY: &'static str = "elec-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}

impl Query<Workspace> for ElecList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let mut devices = Vec::new();
        for l in p
            .levels
            .iter()
            .filter(|l| input.level_id.is_none_or(|id| id == l.id))
        {
            let mut listed: Vec<(usize, ListedDevice)> = l
                .electrical_devices
                .iter()
                .map(|d| {
                    let room_id = room_of(l, &p.wall_types, d);
                    let rank = room_id
                        .and_then(|r| l.rooms.iter().position(|x| x.id == r))
                        .unwrap_or(usize::MAX);
                    let (_, dir) = placement(l, &p.wall_types, d);
                    (
                        rank,
                        ListedDevice {
                            device_id: d.id,
                            level_id: l.id,
                            kind: d.kind,
                            room_id,
                            point: d.point,
                            facing_deg: facing_deg(dir),
                            height: d.height,
                            suspension: d.suspension,
                            quantity: d.quantity,
                            wall_id: d.wall.as_ref().map(|a| a.wall_id),
                            circuit_id: crate::elec_circuit::circuit_of(p, d.id).map(|(_, c)| c.id),
                        },
                    )
                })
                .filter(|(_, d)| input.room_id.is_none_or(|r| d.room_id == Some(r)))
                .collect();
            listed.sort_by_key(|(rank, _)| *rank);
            devices.extend(listed.into_iter().map(|(_, d)| d));
        }
        let listed = |id: ProjectId| devices.iter().any(|d| d.device_id == id);
        let links: Vec<ListedLink> = crate::elec_link::live_links(p)
            .filter(|k| listed(k.control_id) || listed(k.target_id))
            .map(|k| ListedLink {
                link_id: k.id,
                control_id: k.control_id,
                target_id: k.target_id,
                assembly: crate::elec_link::assembly(p, k.target_id)
                    .unwrap_or(crate::elec_link::Assembly::Simple),
            })
            .collect();
        let mut warnings: Vec<Warning> = devices
            .iter()
            .filter(|d| {
                crate::elec_link::is_light(d.kind)
                    && crate::elec_link::assembly(p, d.device_id).is_none()
            })
            .map(|d| light_without_control(d.device_id))
            .collect();
        let set = symbol_set(&convention(p));
        let missing: std::collections::BTreeSet<ElecKind> = devices
            .iter()
            .map(|d| d.kind)
            .filter(|k| symbol_in(symbol_sets(), &set.set, *k).1)
            .collect();
        warnings.extend(missing.into_iter().map(|k| symbol_fallback(&set.set, k)));
        Ok(ListOutput {
            symbol_set: set.set.clone(),
            devices,
            links,
            warnings,
        })
    }
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(ElecPlace)?;
    reg.register_mutation(ElecUpdate)?;
    reg.register_mutation(ElecDelete)?;
    reg.register_mutation(ElecRestore)?;
    reg.register_query(ElecList)
}
