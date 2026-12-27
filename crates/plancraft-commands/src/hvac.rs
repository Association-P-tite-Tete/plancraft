//! Équipements de chauffage et de ventilation (S19.1) : `hvac.place`, `hvac.update`,
//! `hvac.delete`, `hvac.restore`, `hvac.list`.
//!
//! Un équipement appartient à un niveau. Son hôte est une face de mur, le sol ou le plafond ; le
//! catalogue (`data/hvac/types.json`) dit quels supports chaque type admet (une entrée d'air ne
//! se pose qu'au mur : `invalid_host`), sa taille et sa hauteur de pose par défaut au mur, et les
//! caractéristiques qu'il porte (puissance, débit, volume). Un équipement mural s'accroche à la
//! face de mur la plus proche, regarde vers la pièce et suit le mur quand il bouge
//! ([`follow_walls`]). Un plancher chauffant est une zone au sol. La pièce se déduit de la
//! position à chaque lecture ([`room_of`]).

use std::collections::BTreeSet;

use plancraft_geom::WallFrame;
use plancraft_model::{
    HvacEquipment, HvacKind, HvacMount, Level, Project, ProjectId, WallSide, WallType,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::file::Nothing;
use crate::project::Workspace;
use crate::wall::{invalid, level_not_found};
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

/// Recul depuis la face du mur pour chercher la pièce d'un équipement accroché, en mm.
const ROOM_PROBE: f64 = 10.0;
/// Plus grande dimension admise d'un équipement, en mm.
pub const MAX_SIZE: f64 = 20_000.0;
/// Plus grande coordonnée saisie, en mm : 20 000 km, au-delà des projections nationales, pour les
/// plans importés en coordonnées brutes.
pub const MAX_COORDINATE: f64 = 2e10;
/// Plus grande hauteur de pose, en mm.
pub const MAX_ELEVATION: f64 = 1e6;

// --- Catalogue -------------------------------------------------------------------------------

/// Caractéristique d'un équipement (REQ-03).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Prop {
    /// Puissance en W.
    PowerW,
    /// Débit d'air en m³/h.
    AirflowM3h,
    /// Volume en litres.
    VolumeL,
}

/// Fiche d'un type d'équipement.
#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TypeEntry {
    #[serde(rename = "type")]
    #[serde(alias = "kind")]
    pub kind: HvacKind,
    /// Supports admis ; le premier qui n'est pas `wall` sert quand l'hôte est un niveau.
    pub mounts: Vec<HvacMount>,
    /// Largeur, profondeur et hauteur par défaut, en mm (nulles pour une zone).
    pub size: [f64; 3],
    /// Hauteur de pose par défaut au mur, en mm.
    pub wall_elevation: f64,
    /// Caractéristiques admises.
    pub props: Vec<Prop>,
    /// Repère du symbole en plan (jeu français).
    pub label: String,
}

#[derive(Deserialize)]
struct Catalog {
    types: Vec<TypeEntry>,
}

/// Catalogue fourni des types d'équipements (REQ-02).
pub fn catalog() -> &'static [TypeEntry] {
    static CATALOG: std::sync::OnceLock<Vec<TypeEntry>> = std::sync::OnceLock::new();
    CATALOG.get_or_init(|| {
        serde_json::from_str::<Catalog>(include_str!("../../../data/hvac/types.json"))
            .expect("catalogue CVC fourni valide")
            .types
    })
}

/// Fiche du type `kind` (chaque type est au catalogue, test REQ-02).
pub fn entry(kind: HvacKind) -> &'static TypeEntry {
    catalog()
        .iter()
        .find(|e| e.kind == kind)
        .expect("type CVC au catalogue")
}

/// Nom du type, tel que l'écrit le format (`air_inlet`).
pub fn kind_name(kind: HvacKind) -> String {
    serde_json::to_value(kind)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

fn mount_name(m: HvacMount) -> &'static str {
    match m {
        HvacMount::Wall => "wall",
        HvacMount::Floor => "floor",
        HvacMount::Ceiling => "ceiling",
    }
}

// --- Géométrie -------------------------------------------------------------------------------

/// Point de pose et direction du regard (vecteur unitaire, +y local) d'un équipement.
pub fn frame(level: &Level, types: &[WallType], e: &HvacEquipment) -> ([f64; 2], [f64; 2]) {
    if let Some(a) = &e.wall {
        if let Some(w) = level.walls.iter().find(|w| w.id == a.wall_id) {
            let f = WallFrame::of(w, types);
            return (e.point, facing(&f, a.side));
        }
    }
    let t = e.rotation_deg.to_radians();
    (e.point, [-t.sin(), t.cos()])
}

fn facing(f: &WallFrame, side: WallSide) -> [f64; 2] {
    match side {
        WallSide::Left => f.n,
        WallSide::Right => [-f.n[0], -f.n[1]],
    }
}

/// Orientation en degrés d'un regard `up` (0° : +y).
fn rotation_of(up: [f64; 2]) -> f64 {
    let a = (-up[0]).atan2(up[1]).to_degrees();
    let a = if a.abs() < 1e-9 { 0.0 } else { a };
    let a = (a + 360.0) % 360.0;
    (a * 1e6).round() / 1e6
}

/// Emprise en plan d'un équipement, en mm du niveau : la zone d'un plancher chauffant, sinon le
/// rectangle de sa largeur et de sa profondeur (au mur : adossé à la face, vers la pièce ;
/// ailleurs : centré sur le point).
pub fn footprint(level: &Level, types: &[WallType], e: &HvacEquipment) -> Vec<[f64; 2]> {
    if !e.zone.is_empty() {
        return e.zone.clone();
    }
    let (o, up) = frame(level, types, e);
    let right = [up[1], -up[0]];
    let [w, d, _] = e.size;
    let (y0, y1) = if e.mount == HvacMount::Wall {
        (0.0, d)
    } else {
        (-d / 2.0, d / 2.0)
    };
    [[-w / 2.0, y0], [w / 2.0, y0], [w / 2.0, y1], [-w / 2.0, y1]]
        .iter()
        .map(|q| {
            [
                o[0] + right[0] * q[0] + up[0] * q[1],
                o[1] + right[1] * q[0] + up[1] * q[1],
            ]
        })
        .collect()
}

/// Centre de gravité d'un contour (moyenne des sommets si son aire est nulle).
pub fn centroid(poly: &[[f64; 2]]) -> [f64; 2] {
    let n = poly.len();
    if n == 0 {
        return [0.0, 0.0];
    }
    let (mut a, mut cx, mut cy) = (0.0, 0.0, 0.0);
    for i in 0..n {
        let (p, q) = (poly[i], poly[(i + 1) % n]);
        let c = p[0] * q[1] - q[0] * p[1];
        a += c;
        cx += (p[0] + q[0]) * c;
        cy += (p[1] + q[1]) * c;
    }
    if a.abs() < 1e-9 {
        let k = n as f64;
        return [
            poly.iter().map(|p| p[0]).sum::<f64>() / k,
            poly.iter().map(|p| p[1]).sum::<f64>() / k,
        ];
    }
    [cx / (3.0 * a), cy / (3.0 * a)]
}

/// Aire d'un contour en mm².
pub fn area(poly: &[[f64; 2]]) -> f64 {
    let n = poly.len();
    (0..n)
        .map(|i| {
            let (p, q) = (poly[i], poly[(i + 1) % n]);
            p[0] * q[1] - q[0] * p[1]
        })
        .sum::<f64>()
        .abs()
        / 2.0
}

/// Pièce qui contient l'équipement (REQ-05) : juste devant sa face pour un équipement mural, celle
/// que sa zone recouvre le plus pour un plancher chauffant, à son point sinon.
pub fn room_of(level: &Level, types: &[WallType], e: &HvacEquipment) -> Option<ProjectId> {
    if !e.zone.is_empty() {
        let zone = plancraft_geom::slabs::ring_region(&e.zone);
        let mut best: Option<(f64, ProjectId)> = None;
        for r in &level.rooms {
            let shared = plancraft_geom::rooms::overlap_area(&r.polygon, &zone);
            if shared > best.map_or(1.0, |b| b.0) {
                best = Some((shared, r.id));
            }
        }
        return best.map(|b| b.1);
    }
    let probe = if e.wall.is_some() {
        let (p, up) = frame(level, types, e);
        [p[0] + up[0] * ROOM_PROBE, p[1] + up[1] * ROOM_PROBE]
    } else {
        e.point
    };
    level
        .rooms
        .iter()
        .find(|r| plancraft_geom::ceiling::contains(&r.polygon, probe))
        .map(|r| r.id)
}

/// Remet chaque équipement accroché de `only` (tous sans elle) sur la face finie de son mur ; un équipement dont le mur a disparu
/// reste en place, sans accroche. Rend vrai si l'un d'eux a changé.
pub(crate) fn settle(
    level: &mut Level,
    types: &[WallType],
    only: Option<&BTreeSet<ProjectId>>,
) -> bool {
    let mut items = std::mem::take(&mut level.hvac);
    let mut changed = false;
    for e in items.iter_mut() {
        let Some(a) = e
            .wall
            .clone()
            .filter(|_| only.is_none_or(|s| s.contains(&e.id)))
        else {
            continue;
        };
        let before = e.clone();
        match level.walls.iter().find(|w| w.id == a.wall_id) {
            Some(w) => {
                let f = WallFrame::of(w, types);
                let t = a.offset.clamp(0.0, w.length());
                e.point = crate::elec::finished_under(w, &f, a.side, t, e.size[0]);
                e.rotation_deg = rotation_of(facing(&f, a.side));
            }
            None => e.wall = None,
        }
        changed |= *e != before;
    }
    level.hvac = items;
    changed
}

/// Déplace un équipement non accroché ; la zone d'un plancher chauffant suit.
pub(crate) fn transform(e: &mut HvacEquipment, t: &plancraft_geom::transform::Transform) {
    e.point = t.point(e.point);
    e.rotation_deg = t.rotation_deg(e.rotation_deg);
    if !e.zone.is_empty() {
        for q in e.zone.iter_mut() {
            *q = t.point(*q);
        }
        e.size = zone_size(&e.zone);
    }
}

/// Encombrement d'une zone : largeur et profondeur, sans hauteur.
fn zone_size(zone: &[[f64; 2]]) -> [f64; 3] {
    let span = |k: usize| {
        let v = zone.iter().map(|q| q[k]);
        v.clone().fold(f64::MIN, f64::max) - v.fold(f64::MAX, f64::min)
    };
    [span(0), span(1), 0.0]
}

/// Hauteur du dessous d'un équipement fixé au plafond, en mm au-dessus du sol fini.
fn ceiling_elevation(level: &Level, flat: f64, point: [f64; 2], height: f64) -> f64 {
    (crate::elec::ceiling_at(level, flat, point) - height).max(0.0)
}

/// Suite de toute commande modifiante : les équipements accrochés aux murs qui ont bougé suivent
/// leur face ; ceux dont le mur a disparu restent en place, sans accroche ; ceux du plafond
/// suivent sa hauteur. Rend, par document,
/// l'étape d'annulation qui remet les équipements d'avant.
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
            if level.hvac.is_empty() {
                continue;
            }
            let prev = old.and_then(|o| o.levels.iter().find(|l| l.id == level.id));
            let mut changed = false;
            for i in 0..level.hvac.len() {
                let e = &level.hvac[i];
                if e.mount == HvacMount::Ceiling {
                    let z = ceiling_elevation(level, flat, e.point, e.size[2]);
                    changed |= z != e.elevation;
                    level.hvac[i].elevation = z;
                }
            }
            if !prev.is_some_and(|pl| !types_changed && pl.walls == level.walls) {
                let moved: BTreeSet<ProjectId> = level
                    .hvac
                    .iter()
                    .filter(|e| {
                        e.wall.as_ref().is_some_and(|a| {
                            crate::elec::wall_changed(prev, level, types_changed, a)
                        })
                    })
                    .map(|e| e.id)
                    .collect();
                changed |= settle(level, &types, Some(&moved));
            }
            if !changed {
                continue;
            }
            if let Some(prev) = prev {
                steps.push((
                    name.clone(),
                    Inverse::new(
                        HvacRestore::NAME,
                        RestoreInput {
                            doc: name.clone(),
                            levels: vec![LevelHvac {
                                level_id: prev.id,
                                equipment: prev.hvac.clone(),
                            }],
                        },
                    ),
                ));
            }
        }
    }
    steps
}

// --- Erreurs ---------------------------------------------------------------------------------

fn equipment_not_found(id: ProjectId) -> CommandError {
    CommandError::new("equipment_not_found")
        .param("equipment_id", id.to_string())
        .at("/equipment_id")
}

fn invalid_host(kind: HvacKind, mount: HvacMount) -> CommandError {
    CommandError::new("invalid_host")
        .param("type", kind_name(kind))
        .param("host", mount_name(mount).to_owned())
        .at("/host")
}

fn wall_not_found(id: ProjectId) -> CommandError {
    CommandError::new("wall_not_found")
        .param("wall_id", id.to_string())
        .at("/host/wall_id")
}

fn find(p: &Project, id: ProjectId) -> Option<(usize, usize)> {
    p.levels
        .iter()
        .enumerate()
        .find_map(|(li, l)| l.hvac.iter().position(|e| e.id == id).map(|ei| (li, ei)))
}

// --- Pose ------------------------------------------------------------------------------------

/// Hôte d'un équipement (REQ-01) : une face de mur (`wall_id`), ou le sol ou le plafond d'un
/// niveau (`level_id`, `surface`).
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Host {
    /// Mur porteur : l'équipement s'accroche à sa face la plus proche du point.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall_id: Option<ProjectId>,
    /// Niveau, pour une pose au sol ou au plafond (ou au mur le plus proche avec
    /// `surface: wall`) ; facultatif avec `wall_id`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
    /// Support visé sur le niveau ; par défaut, le premier support du type qui n'est pas un mur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface: Option<HvacMount>,
}

/// Débit d'air au-delà duquel la saisie est une erreur d'unité, en m³/h.
const AIRFLOW_MAX: f64 = 10_000.0;

/// Caractéristiques d'un équipement (REQ-03), selon son type.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Props {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub power_w: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0, max = 10000.0))]
    pub airflow_m3h: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub volume_l: Option<f64>,
}

/// Caractéristiques à changer (`hvac.update`) : une valeur absente reste, `null` l'efface.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PropsPatch {
    /// Puissance en W ; `null` l'efface.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::template::present"
    )]
    #[schemars(with = "Option<f64>", range(min = 0.0))]
    pub power_w: Option<Option<f64>>,
    /// Débit d'air en m³/h ; `null` l'efface.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::template::present"
    )]
    #[schemars(with = "Option<f64>", range(min = 0.0, max = 10000.0))]
    pub airflow_m3h: Option<Option<f64>>,
    /// Volume en litres ; `null` l'efface.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::template::present"
    )]
    #[schemars(with = "Option<f64>", range(min = 0.0))]
    pub volume_l: Option<Option<f64>>,
}

/// Place gardée d'un équipement mural.
struct At {
    point: [f64; 2],
    rotation_deg: f64,
    wall: Option<plancraft_model::ElecAnchor>,
}

/// Coordonnées finies.
fn finite(q: &[f64; 2]) -> bool {
    q.iter().all(|v| v.is_finite())
}

/// Coordonnées données par l'appelant, à portée de dessin. Celles déjà au projet ne se contrôlent
/// pas : un équipement déplacé au loin doit rester modifiable.
fn check_given(
    command: &str,
    position: Option<[f64; 2]>,
    zone: Option<&[[f64; 2]]>,
) -> Result<(), CommandError> {
    let near = |q: &[f64; 2]| q.iter().all(|v| v.abs() <= MAX_COORDINATE);
    if !position.iter().all(near) {
        return Err(invalid(command, "/position"));
    }
    if !zone.unwrap_or_default().iter().all(near) {
        return Err(invalid(command, "/zone"));
    }
    Ok(())
}

impl Props {
    fn of(e: &HvacEquipment) -> Self {
        Self {
            power_w: e.power_w,
            airflow_m3h: e.airflow_m3h,
            volume_l: e.volume_l,
        }
    }

    fn fields(&self) -> [(Prop, Option<f64>, &'static str); 3] {
        [
            (Prop::PowerW, self.power_w, "/props/power_w"),
            (Prop::AirflowM3h, self.airflow_m3h, "/props/airflow_m3h"),
            (Prop::VolumeL, self.volume_l, "/props/volume_l"),
        ]
    }

    /// Valeurs saisies par l'appelant. Un débit déjà enregistré au-delà du maximum reste : le
    /// reste de l'équipement doit pouvoir changer.
    fn check_typed(&self, command: &str, kind: HvacKind) -> Result<(), CommandError> {
        if self.airflow_m3h.is_some_and(|v| v > AIRFLOW_MAX) {
            return Err(invalid(command, "/props/airflow_m3h"));
        }
        self.check(command, kind)
    }

    /// Garde seulement les caractéristiques que le type admet.
    fn kept_for(&self, kind: HvacKind) -> Self {
        let ok = |p| entry(kind).props.contains(&p);
        Self {
            power_w: self.power_w.filter(|_| ok(Prop::PowerW)),
            airflow_m3h: self.airflow_m3h.filter(|_| ok(Prop::AirflowM3h)),
            volume_l: self.volume_l.filter(|_| ok(Prop::VolumeL)),
        }
    }

    fn check(&self, command: &str, kind: HvacKind) -> Result<(), CommandError> {
        for (prop, v, path) in self.fields() {
            if let Some(v) = v {
                if !entry(kind).props.contains(&prop) || !v.is_finite() || v < 0.0 {
                    return Err(invalid(command, path));
                }
            }
        }
        Ok(())
    }
}

/// Ce que décrit l'appelant d'un équipement, avant pose.
struct Spec {
    /// Équipement mural laissé où il est : point, orientation et accroche, sans chercher de mur.
    at: Option<At>,
    kind: HvacKind,
    host: Host,
    position: Option<[f64; 2]>,
    elevation: Option<f64>,
    rotation_deg: Option<f64>,
    size: Option<[f64; 3]>,
    zone: Option<Vec<[f64; 2]>>,
    props: Props,
}

/// Pose un équipement d'après `spec` : rend l'indice de son niveau et l'équipement.
fn build(
    command: &str,
    p: &Project,
    id: ProjectId,
    spec: Spec,
) -> Result<(usize, HvacEquipment), CommandError> {
    let e_type = entry(spec.kind);
    // Niveau et support.
    let (li, mount) = match spec.host.wall_id {
        Some(wid) => {
            let li = p
                .levels
                .iter()
                .position(|l| l.walls.iter().any(|w| w.id == wid))
                .ok_or_else(|| wall_not_found(wid))?;
            if spec.host.level_id.is_some_and(|l| l != p.levels[li].id) {
                return Err(invalid(command, "/host/level_id"));
            }
            if spec.host.surface.is_some_and(|s| s != HvacMount::Wall) {
                return Err(invalid(command, "/host/surface"));
            }
            (li, HvacMount::Wall)
        }
        None => {
            let lid = spec
                .host
                .level_id
                .ok_or_else(|| invalid(command, "/host"))?;
            let li = p
                .levels
                .iter()
                .position(|l| l.id == lid)
                .ok_or_else(|| level_not_found(lid).at("/host/level_id"))?;
            let mount = spec.host.surface.unwrap_or_else(|| {
                e_type
                    .mounts
                    .iter()
                    .copied()
                    .find(|m| *m != HvacMount::Wall)
                    .unwrap_or(HvacMount::Wall)
            });
            (li, mount)
        }
    };
    if !e_type.mounts.contains(&mount) {
        return Err(invalid_host(spec.kind, mount));
    }
    let level = &p.levels[li];
    spec.props.check(command, spec.kind)?;
    // Zone d'un plancher chauffant.
    let zone = if spec.kind == HvacKind::UnderfloorHeating {
        let zone = spec.zone.unwrap_or_default();
        if zone.len() < 3
            || !zone.iter().all(finite)
            || area(&zone) < 1.0
            || !plancraft_geom::slabs::is_simple(&zone)
        {
            return Err(invalid(command, "/zone"));
        }
        // La zone dit tout : une position ou une taille à côté serait ignorée.
        if spec.position.is_some() {
            return Err(invalid(command, "/position"));
        }
        if spec.size.is_some() {
            return Err(invalid(command, "/size"));
        }
        zone
    } else {
        if spec.zone.as_ref().is_some_and(|z| !z.is_empty()) {
            return Err(invalid(command, "/zone"));
        }
        Vec::new()
    };
    let point = if zone.is_empty() {
        let p = spec.position.ok_or_else(|| invalid(command, "/position"))?;
        if !finite(&p) {
            return Err(invalid(command, "/position"));
        }
        p
    } else {
        centroid(&zone)
    };
    let size = if zone.is_empty() {
        let s = spec.size.unwrap_or(e_type.size);
        if s.iter()
            .any(|v| !v.is_finite() || *v <= 0.0 || *v > MAX_SIZE)
        {
            return Err(invalid(command, "/size"));
        }
        s
    } else {
        zone_size(&zone)
    };
    if spec
        .elevation
        .is_some_and(|z| !(0.0..=MAX_ELEVATION).contains(&z) || mount == HvacMount::Ceiling)
    {
        return Err(invalid(command, "/elevation"));
    }
    let mut e = HvacEquipment {
        id,
        kind: spec.kind,
        mount,
        point,
        rotation_deg: spec.rotation_deg.unwrap_or(0.0),
        elevation: 0.0,
        size,
        wall: None,
        zone,
        power_w: spec.props.power_w,
        airflow_m3h: spec.props.airflow_m3h,
        volume_l: spec.props.volume_l,
    };
    if !e.rotation_deg.is_finite() {
        return Err(invalid(command, "/rotation_deg"));
    }
    match mount {
        HvacMount::Wall => {
            if let Some(at) = spec.at {
                (e.point, e.rotation_deg, e.wall) = (at.point, at.rotation_deg, at.wall);
            } else {
                let (_, a, _) =
                    crate::elec::nearest_face(level, &p.wall_types, point, spec.host.wall_id)
                        .ok_or_else(|| invalid_host(spec.kind, mount))?;
                let w = level
                    .walls
                    .iter()
                    .find(|w| w.id == a.wall_id)
                    .expect("mur de la face");
                let f = WallFrame::of(w, &p.wall_types);
                e.point = crate::elec::finished_under(w, &f, a.side, a.offset, e.size[0]);
                e.rotation_deg = rotation_of(facing(&f, a.side));
                e.wall = Some(a);
            }
            e.elevation = spec.elevation.unwrap_or(e_type.wall_elevation);
        }
        HvacMount::Floor => e.elevation = spec.elevation.unwrap_or(0.0),
        HvacMount::Ceiling => {
            let flat = plancraft_model::clear_height(level, &p.levels);
            e.elevation = ceiling_elevation(level, flat, point, size[2]);
        }
    }
    Ok((li, e))
}

pub(crate) fn restore_inverse(doc: String, p: &Project, levels: &[usize]) -> Inverse {
    let mut seen = Vec::new();
    for &li in levels {
        if !seen.contains(&li) {
            seen.push(li);
        }
    }
    Inverse::new(
        HvacRestore::NAME,
        RestoreInput {
            doc,
            levels: seen
                .into_iter()
                .map(|li| LevelHvac {
                    level_id: p.levels[li].id,
                    equipment: p.levels[li].hvac.clone(),
                })
                .collect(),
        },
    )
}

// --- hvac.place ------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlaceInput {
    /// Document visé.
    pub doc: String,
    /// Type d'équipement.
    #[serde(rename = "type")]
    pub kind: HvacKind,
    /// Mur, sol ou plafond (REQ-01).
    pub host: Host,
    /// Point visé `[x, y]` en mm : centre au sol ou au plafond ; au mur, l'équipement s'accroche
    /// à la face la plus proche. Inutile pour un plancher chauffant (`zone`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<[f64; 2]>,
    /// Hauteur du dessous au-dessus du sol fini, en mm ; par défaut celle du type au mur, 0 au
    /// sol ; refusée au plafond (l'équipement se colle sous le plafond).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub elevation: Option<f64>,
    /// Orientation d'un équipement au sol ou au plafond, en degrés (au mur : celle de la face).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation_deg: Option<f64>,
    /// Largeur, profondeur et hauteur en mm ; par défaut celles du type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<[f64; 3]>,
    /// Contour de la zone d'un plancher chauffant, en mm (au moins 3 points, sans répéter le
    /// premier à la fin).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone: Option<Vec<[f64; 2]>>,
    /// Puissance, débit ou volume selon le type (REQ-03).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub props: Option<Props>,
    /// Identifiant imposé (rejeu) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equipment_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct PlaceOutput {
    pub equipment_id: ProjectId,
    /// Pièce qui contient l'équipement (REQ-05).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub room_id: Option<ProjectId>,
    pub level_id: ProjectId,
    pub mount: HvacMount,
    /// Mur d'accroche.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wall_id: Option<ProjectId>,
    /// Point posé (sur la face du mur pour un équipement accroché).
    pub point: [f64; 2],
    pub elevation: f64,
}

fn output(level: &Level, types: &[WallType], e: &HvacEquipment) -> PlaceOutput {
    PlaceOutput {
        equipment_id: e.id,
        room_id: room_of(level, types, e),
        level_id: level.id,
        mount: e.mount,
        wall_id: e.wall.as_ref().map(|a| a.wall_id),
        point: e.point,
        elevation: e.elevation,
    }
}

pub struct HvacPlace;
impl CommandInfo for HvacPlace {
    type Input = PlaceInput;
    type Output = PlaceOutput;
    const NAME: &'static str = "hvac.place";
    const SUMMARY_KEY: &'static str = "hvac-place-summary";
    const EXAMPLES: &'static [crate::Example] = &[crate::Example {
        input: r#"{"doc": "doc-1", "type": "radiator", "host": {"level_id": "01a24f84-4c00-7000-8000-000000000002"}, "position": [2000, 1000], "props": {"power_w": 1500}}"#,
        output: r#"{"elevation": 0.0, "equipment_id": "01a24f84-4c00-7000-8000-000000000003", "level_id": "01a24f84-4c00-7000-8000-000000000002", "mount": "floor", "point": [2000.0, 1000.0]}"#,
    }];
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "level_not_found",
        "wall_not_found",
        "invalid_host",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for HvacPlace {
    fn run(
        &self,
        input: PlaceInput,
        ws: &mut Workspace,
    ) -> Result<Done<PlaceOutput>, CommandError> {
        check_given(Self::NAME, input.position, input.zone.as_deref())?;
        if let Some(given) = &input.props {
            given.check_typed(Self::NAME, input.kind)?;
        }
        let fresh = ws.new_id();
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let id = input.equipment_id.unwrap_or(fresh);
        if find(p, id).is_some() {
            return Err(invalid(Self::NAME, "/equipment_id"));
        }
        let (li, e) = build(
            Self::NAME,
            p,
            id,
            Spec {
                at: None,
                kind: input.kind,
                host: input.host,
                position: input.position,
                elevation: input.elevation,
                rotation_deg: input.rotation_deg,
                size: input.size,
                zone: input.zone,
                props: input.props.unwrap_or_default(),
            },
        )?;
        let inverse = restore_inverse(input.doc, p, &[li]);
        let out = output(&p.levels[li], &p.wall_types, &e);
        p.levels[li].hvac.push(e);
        Ok(Done {
            output: out,
            inverse,
        })
    }

    fn recorded_input(&self, input: &Value, output: &PlaceOutput) -> Value {
        let mut v = input.clone();
        v["equipment_id"] = Value::String(output.equipment_id.to_string());
        v
    }
}

// --- hvac.update -----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateInput {
    /// Document visé.
    pub doc: String,
    pub equipment_id: ProjectId,
    /// Nouveau type ; sa taille par défaut remplace l'ancienne sans `size`, et les
    /// caractéristiques qu'il n'admet pas tombent.
    #[serde(rename = "type")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<HvacKind>,
    /// Nouvel hôte ; par défaut le même (même mur, ou même support du même niveau).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<Host>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub elevation: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation_deg: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<[f64; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone: Option<Vec<[f64; 2]>>,
    /// Caractéristiques à changer ; les autres restent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub props: Option<PropsPatch>,
}

pub struct HvacUpdate;
impl CommandInfo for HvacUpdate {
    type Input = UpdateInput;
    type Output = PlaceOutput;
    const NAME: &'static str = "hvac.update";
    const SUMMARY_KEY: &'static str = "hvac-update-summary";
    const EXAMPLES: &'static [crate::Example] = &[crate::Example {
        input: r#"{"doc": "doc-1", "equipment_id": "01a24f84-4c00-7000-8000-000000000010", "props": {"power_w": 2000}}"#,
        output: r#"{"elevation": 0.0, "equipment_id": "01a24f84-4c00-7000-8000-000000000010", "level_id": "01a24f84-4c00-7000-8000-000000000002", "mount": "floor", "point": [2000.0, 1000.0]}"#,
    }];
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "equipment_not_found",
        "level_not_found",
        "wall_not_found",
        "invalid_host",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for HvacUpdate {
    fn run(
        &self,
        input: UpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<PlaceOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        check_given(Self::NAME, input.position, input.zone.as_deref())?;
        let (li0, ei) =
            find(p, input.equipment_id).ok_or_else(|| equipment_not_found(input.equipment_id))?;
        let cur = p.levels[li0].hvac[ei].clone();
        let kind = input.kind.unwrap_or(cur.kind);
        let same_kind = kind == cur.kind;
        let host = input.host.clone().unwrap_or_else(|| match &cur.wall {
            Some(a) => Host {
                wall_id: Some(a.wall_id),
                ..Host::default()
            },
            // Décroché de son mur (`edit.move`) : libre, il ne se raccroche qu'à un hôte donné.
            None => Host {
                wall_id: None,
                level_id: Some(p.levels[li0].id),
                surface: Some(cur.mount),
            },
        });
        let mut props = Props::of(&cur).kept_for(kind);
        if let Some(new) = &input.props {
            let given = Props {
                power_w: new.power_w.flatten(),
                airflow_m3h: new.airflow_m3h.flatten(),
                volume_l: new.volume_l.flatten(),
            };
            given.check_typed(Self::NAME, kind)?;
            props.power_w = new.power_w.unwrap_or(props.power_w);
            props.airflow_m3h = new.airflow_m3h.unwrap_or(props.airflow_m3h);
            props.volume_l = new.volume_l.unwrap_or(props.volume_l);
        }
        let zoned = kind == HvacKind::UnderfloorHeating;
        // Sans hôte donné, un équipement mural garde sa place ; accroché, il ne glisse que vers la
        // position donnée ; décroché, il y va librement.
        let at = (input.host.is_none()
            && cur.mount == HvacMount::Wall
            && (cur.wall.is_none() || input.position.is_none()))
        .then(|| At {
            point: input.position.unwrap_or(cur.point),
            rotation_deg: match cur.wall {
                Some(_) => cur.rotation_deg,
                None => input.rotation_deg.unwrap_or(cur.rotation_deg),
            },
            wall: cur.wall.clone(),
        });
        let keep_height = same_kind && input.host.is_none() && cur.mount != HvacMount::Ceiling;
        let (li, mut e) = build(
            Self::NAME,
            p,
            cur.id,
            Spec {
                at,
                kind,
                host,
                position: input.position.or((!zoned).then_some(cur.point)),
                elevation: input.elevation.or(keep_height.then_some(cur.elevation)),
                rotation_deg: input.rotation_deg.or(Some(cur.rotation_deg)),
                size: input.size.or((same_kind && !zoned).then_some(cur.size)),
                zone: input.zone.or(zoned.then(|| cur.zone.clone())),
                props,
            },
        )?;
        e.id = cur.id;
        // Plus large ou plus étroit, il peut couvrir la fin d'un doublage ou s'en dégager.
        if let Some(a) = e.wall.as_ref().filter(|_| e.size[0] != cur.size[0]) {
            if let Some(w) = p.levels[li].walls.iter().find(|w| w.id == a.wall_id) {
                let f = WallFrame::of(w, &p.wall_types);
                let t = a.offset.clamp(0.0, w.length());
                e.point = crate::elec::finished_under(w, &f, a.side, t, e.size[0]);
            }
        }
        let inverse = restore_inverse(input.doc, p, &[li0, li]);
        let out = output(&p.levels[li], &p.wall_types, &e);
        if li == li0 {
            p.levels[li].hvac[ei] = e;
        } else {
            p.levels[li0].hvac.remove(ei);
            p.levels[li].hvac.push(e);
        }
        Ok(Done {
            output: out,
            inverse,
        })
    }
}

// --- hvac.delete -----------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    /// Document visé.
    pub doc: String,
    pub equipment_id: ProjectId,
}

pub struct HvacDelete;
impl CommandInfo for HvacDelete {
    type Input = DeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "hvac.delete";
    const SUMMARY_KEY: &'static str = "hvac-delete-summary";
    const EXAMPLES: &'static [crate::Example] = &[crate::Example {
        input: r#"{"doc": "doc-1", "equipment_id": "01a24f84-4c00-7000-8000-000000000010"}"#,
        output: r#"{}"#,
    }];
    const ERRORS: &'static [&'static str] = &["doc_not_found", "equipment_not_found"];
}

impl Mutation<Workspace> for HvacDelete {
    fn run(&self, input: DeleteInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, ei) =
            find(p, input.equipment_id).ok_or_else(|| equipment_not_found(input.equipment_id))?;
        let inverse = restore_inverse(input.doc, p, &[li]);
        p.levels[li].hvac.remove(ei);
        Ok(Done {
            output: Nothing {},
            inverse,
        })
    }
}

// --- hvac.restore ----------------------------------------------------------------------------

/// Équipements d'un niveau, tels quels.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LevelHvac {
    pub level_id: ProjectId,
    pub equipment: Vec<HvacEquipment>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé.
    pub doc: String,
    /// Niveaux à remettre.
    pub levels: Vec<LevelHvac>,
}

pub struct HvacRestore;
impl CommandInfo for HvacRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "hvac.restore";
    const SUMMARY_KEY: &'static str = "hvac-restore-summary";
    const EXAMPLES: &'static [crate::Example] = &[crate::Example {
        input: r#"{"doc": "doc-1", "levels": [{"level_id": "01a24f84-4c00-7000-8000-000000000002", "equipment": []}]}"#,
        output: r#"{}"#,
    }];
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

impl Mutation<Workspace> for HvacRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let mut idx = Vec::new();
        for l in &input.levels {
            idx.push(
                p.levels
                    .iter()
                    .position(|x| x.id == l.level_id)
                    .ok_or_else(|| level_not_found(l.level_id))?,
            );
        }
        let mut before = Vec::new();
        for (l, li) in input.levels.into_iter().zip(idx) {
            let old = std::mem::replace(&mut p.levels[li].hvac, l.equipment);
            before.push(LevelHvac {
                level_id: l.level_id,
                equipment: old,
            });
        }
        before.reverse();
        Ok(Done {
            output: Nothing {},
            inverse: Inverse::new(
                HvacRestore::NAME,
                RestoreInput {
                    doc: input.doc,
                    levels: before,
                },
            ),
        })
    }
}

// --- hvac.list -------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Document visé.
    pub doc: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room_id: Option<ProjectId>,
    #[serde(rename = "type")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<HvacKind>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedEquipment {
    pub equipment_id: ProjectId,
    pub level_id: ProjectId,
    #[serde(rename = "type")]
    pub kind: HvacKind,
    pub mount: HvacMount,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub room_id: Option<ProjectId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wall_id: Option<ProjectId>,
    pub point: [f64; 2],
    pub rotation_deg: f64,
    pub elevation: f64,
    pub size: [f64; 3],
    /// Contour d'un plancher chauffant.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub zone: Vec<[f64; 2]>,
    /// Surface d'un plancher chauffant, en m².
    #[serde(skip_serializing_if = "Option::is_none")]
    pub area_m2: Option<f64>,
    #[serde(flatten)]
    pub props: Props,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    /// Équipements par niveau, puis par pièce (dans l'ordre des pièces, hors pièce à la fin).
    pub equipment: Vec<ListedEquipment>,
    /// Types proposés (REQ-02), avec leurs supports et caractéristiques.
    pub types: Vec<TypeEntry>,
}

pub struct HvacList;
impl CommandInfo for HvacList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "hvac.list";
    const SUMMARY_KEY: &'static str = "hvac-list-summary";
    const EXAMPLES: &'static [crate::Example] = &[crate::Example {
        input: r#"{"doc": "doc-1", "type": "air_inlet"}"#,
        output: r#"{"equipment": [], "types": [{"label": "R", "mounts": ["wall", "floor"], "props": ["power_w"], "size": [800.0, 100.0, 600.0], "type": "radiator", "wall_elevation": 150.0}, {"label": "PC", "mounts": ["floor"], "props": ["power_w"], "size": [0.0, 0.0, 0.0], "type": "underfloor_heating", "wall_elevation": 0.0}, {"label": "PAC", "mounts": ["wall", "floor"], "props": ["power_w", "airflow_m3h"], "size": [900.0, 250.0, 300.0], "type": "heat_pump_indoor", "wall_elevation": 2000.0}, {"label": "PAC", "mounts": ["floor", "wall"], "props": ["power_w"], "size": [900.0, 350.0, 700.0], "type": "heat_pump_outdoor", "wall_elevation": 300.0}, {"label": "CH", "mounts": ["wall", "floor"], "props": ["power_w"], "size": [450.0, 350.0, 750.0], "type": "boiler", "wall_elevation": 1200.0}, {"label": "ECS", "mounts": ["floor", "wall"], "props": ["volume_l", "power_w"], "size": [560.0, 560.0, 1600.0], "type": "water_tank", "wall_elevation": 800.0}, {"label": "VMC", "mounts": ["ceiling", "wall", "floor"], "props": ["airflow_m3h", "power_w"], "size": [500.0, 400.0, 200.0], "type": "ventilation_unit", "wall_elevation": 2000.0}, {"label": "B", "mounts": ["ceiling", "wall"], "props": ["airflow_m3h"], "size": [125.0, 125.0, 50.0], "type": "extract_vent", "wall_elevation": 2100.0}, {"label": "EA", "mounts": ["wall"], "props": ["airflow_m3h"], "size": [350.0, 40.0, 60.0], "type": "air_inlet", "wall_elevation": 2050.0}]}"#,
    }];
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}

impl Query<Workspace> for HvacList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let mut equipment = Vec::new();
        for l in p
            .levels
            .iter()
            .filter(|l| input.level_id.is_none_or(|id| id == l.id))
        {
            let mut listed: Vec<(usize, ListedEquipment)> = l
                .hvac
                .iter()
                .filter(|e| input.kind.is_none_or(|k| k == e.kind))
                .map(|e| {
                    let room_id = room_of(l, &p.wall_types, e);
                    let rank = room_id
                        .and_then(|r| l.rooms.iter().position(|x| x.id == r))
                        .unwrap_or(usize::MAX);
                    (
                        rank,
                        ListedEquipment {
                            equipment_id: e.id,
                            level_id: l.id,
                            kind: e.kind,
                            mount: e.mount,
                            room_id,
                            wall_id: e.wall.as_ref().map(|a| a.wall_id),
                            point: e.point,
                            rotation_deg: e.rotation_deg,
                            elevation: e.elevation,
                            size: e.size,
                            zone: e.zone.clone(),
                            area_m2: (!e.zone.is_empty())
                                .then(|| (area(&e.zone) / 1e4).round() / 100.0),
                            props: Props::of(e),
                        },
                    )
                })
                .filter(|(_, e)| input.room_id.is_none_or(|r| e.room_id == Some(r)))
                .collect();
            listed.sort_by_key(|(rank, _)| *rank);
            equipment.extend(listed.into_iter().map(|(_, e)| e));
        }
        Ok(ListOutput {
            equipment,
            types: catalog().to_vec(),
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(HvacPlace)?;
    reg.register_mutation(HvacUpdate)?;
    reg.register_mutation(HvacDelete)?;
    reg.register_mutation(HvacRestore)?;
    reg.register_query(HvacList)
}
