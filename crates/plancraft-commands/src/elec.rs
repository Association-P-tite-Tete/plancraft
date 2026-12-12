//! Symboles électriques (S08.1) : `elec.place`, `elec.update`, `elec.delete`, `elec.restore`,
//! `elec.list`.
//!
//! Un appareil (prise, commande, point lumineux, point spécialisé) appartient à un niveau. Le
//! catalogue (`data/elec/devices.json`) donne sa pose, murale ou au plafond, et sa hauteur par
//! défaut, valeur usuelle sans portée réglementaire (les contrôles de hauteur relèvent du
//! référentiel de règles, S08.4). Un appareil mural s'accroche à la face de mur la plus proche,
//! regarde vers la pièce et suit le mur quand il bouge ([`follow_walls`]). Sa pièce se déduit de
//! sa position à chaque lecture. Les symboles de plan viennent du jeu du pays du projet
//! (`data/symbols/<jeu>/elec.json`), le jeu français à défaut ([`symbol_set`]).

use std::collections::BTreeMap;

use plancraft_geom::WallFrame;
use plancraft_model::{
    ElecAnchor, ElecDevice, ElecKind, Level, Project, ProjectId, WallSide, WallType,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::file::{Nothing, Warning};
use crate::project::Workspace;
use crate::wall::{invalid, level_not_found};
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

/// Distance maximale entre le point donné et une face de mur pour qu'un appareil mural s'y
/// accroche sans mur imposé, en mm (tolérance de saisie, pas une règle).
pub const SNAP_DISTANCE: f64 = 500.0;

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
    /// Au plafond, à la hauteur sous plafond du niveau.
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

/// Jeu de symboles du pays `country`, le français s'il n'en a pas (REQ-12).
pub fn symbol_set(country: &str) -> &'static SymbolSet {
    let sets = symbol_sets();
    sets.iter()
        .find(|s| s.set.eq_ignore_ascii_case(country))
        .unwrap_or(&sets[0])
}

/// Symbole d'un type dans le jeu du pays, repris du jeu français s'il y manque.
pub fn symbol(country: &str, kind: ElecKind) -> &'static [Primitive] {
    symbol_set(country)
        .symbols
        .get(&kind)
        .or_else(|| symbol_sets()[0].symbols.get(&kind))
        .map_or(&[], Vec::as_slice)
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

/// Accroche du point `p` à la face de mur la plus proche : le mur `wall_id` s'il est donné,
/// sinon la face la plus proche à moins de [`SNAP_DISTANCE`]. Rend l'accroche et le point posé.
pub fn snap(
    level: &Level,
    types: &[WallType],
    p: [f64; 2],
    wall_id: Option<ProjectId>,
) -> Option<(ElecAnchor, [f64; 2])> {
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
        for (side, o) in [(WallSide::Right, f.lo), (WallSide::Left, f.hi)] {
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
    best.filter(|b| wall_id.is_some() || b.0 <= SNAP_DISTANCE)
        .map(|(_, a, q)| (a, q))
}

/// Pièce qui contient l'appareil (REQ-08) ; un appareil accroché se cherche juste devant sa
/// face.
pub fn room_of(level: &Level, types: &[WallType], d: &ElecDevice) -> Option<ProjectId> {
    let (p, dir) = placement(level, types, d);
    let probe = if d.wall.is_some() {
        [p[0] + dir[0] * ROOM_PROBE, p[1] + dir[1] * ROOM_PROBE]
    } else {
        p
    };
    level
        .rooms
        .iter()
        .find(|r| plancraft_geom::ceiling::contains(&r.polygon, probe))
        .map(|r| r.id)
}

/// Point de pose d'un appareil accroché, d'après la position actuelle de son mur ; `None` si le
/// mur a disparu.
fn anchored_point(level: &Level, types: &[WallType], a: &ElecAnchor) -> Option<[f64; 2]> {
    let w = level.walls.iter().find(|w| w.id == a.wall_id)?;
    let f = WallFrame::of(w, types);
    Some(f.at(a.offset.clamp(0.0, w.length()), f.face(a.side)))
}

/// Suite de toute commande modifiante (REQ-09) : les appareils accrochés aux murs qui ont bougé
/// suivent leur face ; ceux dont le mur a disparu restent en place, sans accroche. Rend, par
/// document, l'étape d'annulation qui remet les appareils d'avant.
pub fn follow_walls(before: &Workspace, after: &mut Workspace) -> Vec<(String, Inverse)> {
    let mut steps = Vec::new();
    for (name, doc) in after.docs.iter_mut() {
        let p = &mut doc.project;
        let old = before.docs.get(name).map(|d| &d.project);
        let types = p.wall_types.clone();
        let types_changed = old.is_none_or(|o| o.wall_types != p.wall_types);
        for level in p.levels.iter_mut() {
            if !level.electrical_devices.iter().any(|d| d.wall.is_some()) {
                continue;
            }
            let prev = old.and_then(|o| o.levels.iter().find(|l| l.id == level.id));
            if prev.is_some_and(|pl| !types_changed && pl.walls == level.walls) {
                continue;
            }
            let devices_before = level.electrical_devices.clone();
            let mut devices = level.electrical_devices.clone();
            for d in devices.iter_mut() {
                let Some(a) = &d.wall else { continue };
                match anchored_point(level, &types, a) {
                    Some(q) => d.point = q,
                    None => d.wall = None,
                }
            }
            if devices == devices_before {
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

fn restore_inverse(doc: String, level_id: ProjectId, devices: Vec<ElecDevice>) -> Inverse {
    Inverse::new(
        ElecRestore::NAME,
        RestoreInput {
            doc,
            level_id,
            devices,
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

/// Hauteur par défaut d'un type sur un niveau (REQ-05).
fn default_height(p: &Project, level: &Level, kind: ElecKind) -> f64 {
    match entry(kind).height {
        Some(h) if entry(kind).mounting == Mounting::Wall => h,
        _ => plancraft_model::clear_height(level, &p.levels),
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
    /// Hauteur de pose en mm ; par défaut celle du type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub height: Option<f64>,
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
    /// Point posé (sur la face du mur pour un appareil accroché).
    pub point: [f64; 2],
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
    PlaceOutput {
        device_id: d.id,
        room_id,
        wall_id: d.wall.as_ref().map(|a| a.wall_id),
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
            height: input
                .height
                .unwrap_or_else(|| default_height(p, level, input.kind)),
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
    /// Nouveau type ; sans `height`, la hauteur devient celle du nouveau type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<ElecKind>,
    /// Nouveau point visé ; l'appareil est réaccroché.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub point: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub height: Option<f64>,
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
        d.quantity = input.quantity.unwrap_or(current.quantity).max(1);
        d.rotation_deg = input.rotation_deg.unwrap_or(current.rotation_deg);
        d.height = match input.height {
            Some(h) => h,
            None if kind_changed => default_height(p, level, d.kind),
            None => current.height,
        };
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
        let out = placed(level, &p.wall_types, &d);
        let inverse = restore_inverse(input.doc, level.id, level.electrical_devices.clone());
        p.levels[li].electrical_devices[di] = d;
        Ok(Done {
            output: UpdateOutput {
                device_id: input.device_id,
                room_id: out.room_id,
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
        let level = &mut p.levels[li];
        let inverse = restore_inverse(input.doc, level.id, level.electrical_devices.clone());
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
        Ok(Done {
            output: Nothing {},
            inverse: restore_inverse(input.doc, input.level_id, before),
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
    pub quantity: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wall_id: Option<ProjectId>,
    /// Circuit d'alimentation (S08.3) ; absent tant qu'aucun circuit n'existe.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub circuit_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    /// Jeu de symboles utilisé pour le pays du projet (`fr` à défaut).
    pub symbol_set: String,
    /// Appareils par niveau puis par pièce (dans l'ordre des pièces, hors pièce à la fin).
    pub devices: Vec<ListedDevice>,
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
                            quantity: d.quantity,
                            wall_id: d.wall.as_ref().map(|a| a.wall_id),
                            circuit_id: None,
                        },
                    )
                })
                .filter(|(_, d)| input.room_id.is_none_or(|r| d.room_id == Some(r)))
                .collect();
            listed.sort_by_key(|(rank, _)| *rank);
            devices.extend(listed.into_iter().map(|(_, d)| d));
        }
        Ok(ListOutput {
            symbol_set: symbol_set(&p.country).set.clone(),
            devices,
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(ElecPlace)?;
    reg.register_mutation(ElecUpdate)?;
    reg.register_mutation(ElecDelete)?;
    reg.register_mutation(ElecRestore)?;
    reg.register_query(ElecList)
}
