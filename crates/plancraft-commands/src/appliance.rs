//! Électroménager et contrôles d'ergonomie de la cuisine (S10.3) : `kitchen.appliance.place`,
//! `kitchen.appliance.delete`, `kitchen.appliance.restore`, `kitchen.check`.
//!
//! Un appareil ([`Appliance`]) est une boîte paramétrique d'un niveau : encastré dans un meuble
//! (il en suit la position, REQ-03 contrôle la largeur), posé sur un plan de travail (une plaque
//! ou un évier y perce sa découpe, REQ-04) ou posé librement. Ses besoins électriques et en eau
//! viennent du catalogue `data/kitchen/appliances.json` (REQ-05) et servent à S10.4.
//!
//! `kitchen.check` rend des recommandations d'ergonomie, distinctes des contrôles réglementaires
//! (REQ-09) : passage devant les meubles (REQ-06), triangle évier–plaque–réfrigérateur (REQ-07)
//! et portes qui se heurtent en s'ouvrant (REQ-08).

use std::sync::OnceLock;

use plancraft_geom::{Point, WallFrame};
use plancraft_model::{
    Appliance, ApplianceKind, Cabinet, CabinetKind, CircuitUsage, Cutout, CutoutKind, ElecKind,
    FrontKind, FrontOpening, Level, Project, ProjectId, Worktop,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::file::Nothing;
use crate::kitchen::{overlap, plinth, to_level};
use crate::project::Workspace;
use crate::wall::{invalid, level_not_found};
use crate::worktop::{covered, is_base, WorktopWarning};
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

/// Jeu de contact, en mm.
const TOUCH: f64 = 1.0;
/// Matière gardée de chaque côté d'une découpe dans la largeur de son meuble, en mm.
const SIDE: f64 = 10.0;

// --- Catalogue -------------------------------------------------------------------------------

/// Pose d'un type d'appareil.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Mount {
    /// Sur le plan de travail, avec découpe.
    Worktop,
    /// Encastré dans un meuble.
    Cabinet,
    /// Pose libre.
    Free,
}

/// Ouverture de la porte d'un appareil.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Swing {
    /// Porte battante.
    Side,
    /// Porte abattante.
    Drop,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Door {
    pub swing: Swing,
    /// Débattement devant l'appareil, en mm.
    pub depth: f64,
}

/// Besoin électrique : type d'appareil électrique, usage du circuit, hauteur de pose du point.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ElectricalNeed {
    pub device: ElecKind,
    pub circuit: CircuitUsage,
    pub height: f64,
}

/// Besoin en eau : type d'appareil sanitaire (raccordements de S09.1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WaterNeed {
    pub fixture: String,
}

/// Besoins d'un appareil (REQ-05).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Needs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub electrical: Option<ElectricalNeed>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub water: Option<WaterNeed>,
}

/// Type d'appareil du catalogue.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub kind: ApplianceKind,
    pub mount: Mount,
    pub width: f64,
    pub depth: f64,
    pub height: f64,
    /// Hauteur de pose en pose libre.
    #[serde(default)]
    pub elevation: f64,
    /// Hauteur de pose dans une colonne.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tall_elevation: Option<f64>,
    /// Découpe du plan de travail (largeur, profondeur).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cutout: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub door: Option<Door>,
    #[serde(default)]
    pub needs: Needs,
}

/// Recommandations d'ergonomie par défaut.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ergonomics {
    pub clearance: f64,
    pub triangle: [f64; 2],
}

/// Réglages des points de service (S10.4).
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Services {
    /// Distance en plan entre un appareil et le point qui couvre son besoin, au plus.
    pub match_distance: f64,
    /// Hauteur de pose des prises de plan de travail au-dessus du sol fini.
    pub worktop_outlet_height: f64,
    /// Marge en hauteur autour du plan de travail où un point dans une découpe est signalé.
    pub cutout_band: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Catalog {
    #[serde(default)]
    pub comment: String,
    pub ergonomics: Ergonomics,
    pub services: Services,
    pub appliances: Vec<Entry>,
}

/// Catalogue fourni (`data/kitchen/appliances.json`).
pub fn catalog() -> &'static Catalog {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| {
        serde_json::from_str(include_str!("../../../data/kitchen/appliances.json"))
            .expect("data/kitchen/appliances.json valide")
    })
}

/// Fiche du type `kind`.
pub fn entry(kind: ApplianceKind) -> &'static Entry {
    catalog()
        .appliances
        .iter()
        .find(|e| e.kind == kind)
        .expect("chaque type d'appareil a sa fiche")
}

/// Nom du type d'appareil dans la langue `lang`.
pub fn kind_name(lang: &str, kind: ApplianceKind) -> String {
    let id = serde_json::to_value(kind)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default();
    crate::i18n::translate(
        lang,
        &format!("kitchen-appliance-kind-{id}"),
        &serde_json::Map::new(),
    )
}

// --- Géométrie -------------------------------------------------------------------------------

fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}
fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
fn dist(a: Point, b: Point) -> f64 {
    let d = sub(a, b);
    d[0].hypot(d[1])
}
fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

/// Point local `q` (+y = devant) d'un appareil dans le repère du niveau.
pub fn to_level_a(a: &Appliance, q: Point) -> Point {
    let up = crate::object::front(a.rotation_deg);
    let right = [up[1], -up[0]];
    [
        a.point[0] + right[0] * q[0] + up[0] * q[1],
        a.point[1] + right[1] * q[0] + up[1] * q[1],
    ]
}

/// Emprise d'un appareil : ses quatre coins.
pub fn footprint(a: &Appliance) -> [[f64; 2]; 4] {
    let (w, d) = (a.width / 2.0, a.depth / 2.0);
    [[-w, -d], [w, -d], [w, d], [-w, d]].map(|q| to_level_a(a, q))
}

/// Appareil posé au sol, hors meuble et hors plan de travail (réfrigérateur, congélateur…).
fn standing(a: &Appliance) -> bool {
    a.host_cabinet_id.is_none()
        && a.worktop_id.is_none()
        && a.elevation <= 0.0
        && a.kind != ApplianceKind::Hood
}

/// Pose d'un appareil dans le meuble `c` : centre et orientation du meuble, hauteur selon le
/// type de meuble.
fn in_cabinet(a: &mut Appliance, c: &Cabinet) {
    a.point = c.point;
    a.rotation_deg = c.rotation_deg;
    // Façade de l'appareil au nu des façades du meuble.
    let shift = (c.depth - a.depth) / 2.0;
    if shift.abs() > 1e-9 {
        a.point = to_level(c, [0.0, shift]);
    }
    a.elevation = if c.kind == CabinetKind::Tall {
        entry(a.kind).tall_elevation.unwrap_or(plinth(c))
    } else if c.elevation > 0.0 || a.kind == ApplianceKind::Dishwasher {
        // Lave-vaisselle intégré : posé au sol, socle découpé.
        c.elevation
    } else {
        plinth(c)
    };
    a.height = a.height.min(c.elevation + c.height - a.elevation);
}

// --- Suivi des meubles -----------------------------------------------------------------------

/// Suite de toute commande modifiante : un appareil encastré suit son meuble ; un meuble, un
/// plan ou une découpe disparus libèrent l'appareil (il reste en place).
pub fn sync(before: &Workspace, after: &mut Workspace) -> Vec<(String, Inverse)> {
    let mut steps = Vec::new();
    for (name, doc) in after.docs.iter_mut() {
        let p = &mut doc.project;
        let old = before.docs.get(name).map(|d| &d.project);
        for level in p.levels.iter_mut() {
            if level.appliances.is_empty() {
                continue;
            }
            let Some(prev) = old.and_then(|o| o.levels.iter().find(|l| l.id == level.id)) else {
                continue;
            };
            if prev.cabinets == level.cabinets && prev.worktops == level.worktops {
                continue;
            }
            let mut appliances = level.appliances.clone();
            for a in appliances.iter_mut() {
                if let Some(h) = a.host_cabinet_id {
                    match level.cabinets.iter().find(|c| c.id == h) {
                        Some(c) => in_cabinet(a, c),
                        None => a.host_cabinet_id = None,
                    }
                }
                if let Some(w) = a.worktop_id {
                    match level.worktops.iter().find(|x| x.id == w) {
                        Some(w) => {
                            if a.cutout_id
                                .is_some_and(|c| !w.cutouts.iter().any(|x| x.id == c))
                            {
                                a.cutout_id = None;
                            }
                        }
                        None => {
                            a.worktop_id = None;
                            a.cutout_id = None;
                        }
                    }
                }
            }
            if appliances == level.appliances {
                continue;
            }
            level.appliances = appliances;
            steps.push((
                name.clone(),
                restore(name.clone(), prev.id, prev.appliances.clone(), None),
            ));
        }
    }
    steps
}

// --- Annulation ------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    pub doc: String,
    pub level_id: ProjectId,
    /// Appareils du niveau, tels quels.
    pub appliances: Vec<Appliance>,
    /// Plans de travail du niveau (découpes liées), s'il faut les remettre aussi.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktops: Option<Vec<Worktop>>,
}

pub(crate) fn restore(
    doc: String,
    level_id: ProjectId,
    appliances: Vec<Appliance>,
    worktops: Option<Vec<Worktop>>,
) -> Inverse {
    Inverse::new(
        ApplianceRestore::NAME,
        RestoreInput {
            doc,
            level_id,
            appliances,
            worktops,
        },
    )
}

pub struct ApplianceRestore;
impl CommandInfo for ApplianceRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "kitchen.appliance.restore";
    const SUMMARY_KEY: &'static str = "kitchen-appliance-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

impl Mutation<Workspace> for ApplianceRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let level = p
            .levels
            .iter_mut()
            .find(|l| l.id == input.level_id)
            .ok_or_else(|| level_not_found(input.level_id))?;
        let before = std::mem::replace(&mut level.appliances, input.appliances);
        let worktops = input
            .worktops
            .map(|w| std::mem::replace(&mut level.worktops, w));
        Ok(Done {
            output: Nothing {},
            inverse: restore(input.doc, input.level_id, before, worktops),
        })
    }
}

// --- kitchen.appliance.place -----------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlaceInput {
    pub doc: String,
    /// `hob`, `oven`, `microwave`, `hood`, `fridge`, `freezer`, `dishwasher` ou `sink`.
    pub kind: ApplianceKind,
    /// Meuble hôte (encastrement).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host_cabinet_id: Option<ProjectId>,
    /// Plan de travail qui porte l'appareil (plaque, évier) ; `point` en donne le centre, sinon
    /// au-dessus d'un meuble couvert libre (le meuble sous évier pour un évier).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktop_id: Option<ProjectId>,
    /// Niveau d'un appareil posé librement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
    /// Centre de l'emprise en mm du niveau (pose libre, ou sur le plan de travail).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub point: Option<[f64; 2]>,
    /// Avec `level_id` et `point` : l'appareil prend sa place à cet endroit. Une plaque ou un évier
    /// se pose sur le plan de travail et le perce, un four ou un lave-vaisselle entre dans le
    /// meuble, un réfrigérateur s'adosse au mur proche.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub attach: bool,
    /// Orientation en pose libre (0 : le devant regarde vers +y).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation_deg: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<f64>,
    /// Hauteur du dessous en pose libre ; par défaut celle du type (hotte : 1650).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elevation: Option<f64>,
    /// Puissance électrique en W, reprise par la nomenclature de l'électroménager (S17.9).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0, max = 100_000.0))]
    pub power_w: Option<f64>,
    /// Identifiants imposés (rejeu de l'historique).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appliance_id: Option<ProjectId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cutout_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct PlaceOutput {
    pub appliance_id: ProjectId,
    /// Découpe créée dans le plan de travail (plaque, évier).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cutout_id: Option<ProjectId>,
    pub point: [f64; 2],
    pub rotation_deg: f64,
    pub elevation: f64,
    /// Avertissements de la découpe (`cutout_too_close_to_edge`, `cutout_reduced`).
    pub warnings: Vec<WorktopWarning>,
}

pub struct AppliancePlace;
impl CommandInfo for AppliancePlace {
    type Input = PlaceInput;
    type Output = PlaceOutput;
    const NAME: &'static str = "kitchen.appliance.place";
    const SUMMARY_KEY: &'static str = "kitchen-appliance-place-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "level_not_found",
        "cabinet_not_found",
        "worktop_not_found",
        "host_too_small",
        "host_unsuitable",
        "host_occupied",
        "worktop_required",
        "cutout_outside_worktop",
        "cutout_overlap",
        "invalid_input",
    ];
}

fn appliance_not_found(id: ProjectId) -> CommandError {
    CommandError::new("appliance_not_found")
        .param("appliance_id", id.to_string())
        .at("/appliance_id")
}

/// Puissance électrique au plus d'un appareil, en W.
const MAX_POWER: f64 = 100_000.0;

fn check_power(command: &str, w: Option<f64>) -> Result<(), CommandError> {
    match w {
        Some(w) if !(0.0..=MAX_POWER).contains(&w) => Err(invalid(command, "/power_w")),
        _ => Ok(()),
    }
}

fn positive(command: &str, v: Option<f64>, at: &str) -> Result<(), CommandError> {
    match v {
        Some(v) if !(v.is_finite() && v > 0.0) => Err(invalid(command, at)),
        _ => Ok(()),
    }
}

/// Centre par défaut d'un appareil posé sur le plan `w` avec une découpe `cut` : au-dessus du
/// meuble sous évier d'abord (évier), sinon du premier meuble couvert où la découpe tient dans le
/// plan sans toucher une autre découpe ; au milieu de la profondeur du plan.
fn default_center(
    level: &Level,
    types: &[plancraft_model::WallType],
    w: &Worktop,
    kind: ApplianceKind,
    cut: [f64; 2],
) -> Option<[f64; 2]> {
    use plancraft_geom::slabs::{area, difference, ring_region};
    let outline = crate::worktop::geometry(level, types, w).outline;
    let others: Vec<Vec<Point>> = w.cutouts.iter().map(crate::worktop::cutout_rect).collect();
    let mut cabs = covered(level, w);
    cabs.retain(|c| c.kind != CabinetKind::Filler);
    cabs.sort_by_key(|c| !(kind == ApplianceKind::Sink && c.kind == CabinetKind::Sink));
    cabs.into_iter().find_map(|c| {
        let center = to_level(c, [0.0, w.front_overhang / 2.0]);
        let rect = crate::worktop::cutout_rect(&Cutout {
            id: ProjectId::nil(),
            kind: CutoutKind::Other,
            center,
            width: cut[0],
            depth: cut[1],
            rotation_deg: c.rotation_deg,
        });
        let inside = area(&difference(&ring_region(&rect), &outline)) <= 1.0;
        let clear = !others.iter().any(|o| overlap(&rect, o, TOUCH));
        (inside && clear).then_some(center)
    })
}

/// Le plan de travail `w` couvre le point `q`.
fn over(level: &Level, types: &[plancraft_model::WallType], w: &Worktop, q: Point) -> bool {
    use plancraft_geom::slabs::{area, difference, ring_region};
    let dot =
        [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]].map(|d| [q[0] + d[0], q[1] + d[1]]);
    let outline = crate::worktop::geometry(level, types, w).outline;
    area(&difference(&ring_region(&dot), &outline)) <= 0.5
}

/// Le meuble `c` reçoit un appareil `kind` : une colonne ou un meuble bas pour un four, un meuble
/// bas pour un lave-vaisselle, une colonne pour un réfrigérateur, tout meuble pour un micro-ondes.
fn suits(kind: ApplianceKind, c: &Cabinet) -> bool {
    match kind {
        ApplianceKind::Oven => c.kind != CabinetKind::Wall,
        ApplianceKind::Dishwasher => !matches!(c.kind, CabinetKind::Wall | CabinetKind::Tall),
        ApplianceKind::Fridge | ApplianceKind::Freezer => c.kind == CabinetKind::Tall,
        _ => true,
    }
}

/// Meuble qui reçoit l'appareil `kind` au point `q`, le plus bas d'abord. Une colonne empile des
/// appareils différents, les autres meubles n'en ont qu'un.
fn host_at(
    level: &Level,
    kind: ApplianceKind,
    q: Point,
) -> Result<Option<ProjectId>, CommandError> {
    let mut under: Vec<&Cabinet> = level
        .cabinets
        .iter()
        .filter(|c| c.kind != CabinetKind::Filler && crate::worktop::inside(c, q, TOUCH))
        .collect();
    under.sort_by(|a, b| a.elevation.total_cmp(&b.elevation));
    // Un réfrigérateur passe sous un meuble haut.
    if matches!(kind, ApplianceKind::Fridge | ApplianceKind::Freezer) {
        under.retain(|c| c.kind != CabinetKind::Wall);
    }
    if under.is_empty() {
        return Ok(None);
    }
    under.retain(|c| suits(kind, c));
    if under.is_empty() {
        return Err(CommandError::new("host_unsuitable").at("/point"));
    }
    let free = under.into_iter().find(|c| {
        !level.appliances.iter().any(|a| {
            a.host_cabinet_id == Some(c.id) && (a.kind == kind || c.kind != CabinetKind::Tall)
        })
    });
    match free {
        Some(c) => Ok(Some(c.id)),
        None => Err(CommandError::new("host_occupied").at("/point")),
    }
}

/// `attach` : place d'un appareil visé au point `point` du niveau `level_id`. Rend l'entrée avec
/// son hôte, ou l'orientation contre le mur proche en pose libre.
fn attached(p: &Project, mut input: PlaceInput) -> Result<PlaceInput, CommandError> {
    let (Some(lid), Some(q)) = (input.level_id, input.point) else {
        return Err(invalid(AppliancePlace::NAME, "/attach"));
    };
    let level = p
        .levels
        .iter()
        .find(|l| l.id == lid)
        .ok_or_else(|| level_not_found(lid))?;
    let e = entry(input.kind);
    match e.mount {
        Mount::Worktop => {
            let (wi, w) = level
                .worktops
                .iter()
                .enumerate()
                .find(|(_, w)| over(level, &p.wall_types, w, q))
                .ok_or_else(|| CommandError::new("worktop_required").at("/point"))?;
            input.level_id = None;
            input.worktop_id = Some(w.id);
            let Some(cut) = e.cutout else {
                return Ok(input);
            };
            // Centré sur le meuble visé et pas plus large que lui, sauf si une autre découpe est
            // déjà là.
            let host = covered(level, w).into_iter().find(|c| {
                c.kind != CabinetKind::Filler && crate::worktop::inside(c, q, w.front_overhang)
            });
            let center = host
                .map(|c| to_level(c, [0.0, w.front_overhang / 2.0]))
                .filter(|c| !w.cutouts.iter().any(|o| dist(o.center, *c) < o.width / 2.0))
                .unwrap_or(q);
            input.point = Some(center);
            if input.width.is_none() {
                let room = host.map_or(f64::MAX, |c| c.width - 2.0 * SIDE);
                let size = crate::worktop::fit_cutout(
                    level,
                    &p.wall_types,
                    wi,
                    (center, input.rotation_deg),
                    [None, input.depth.map(|d| cut[1] * d / e.depth)],
                    [cut[0].min(room), cut[1]],
                );
                input.width = Some(size[0] * e.width / cut[0]);
                input.depth.get_or_insert(size[1] * e.depth / cut[1]);
            }
        }
        Mount::Free if input.kind == ApplianceKind::Hood => {}
        Mount::Cabinet | Mount::Free => {
            if let Some(id) = host_at(level, input.kind, q)? {
                input.level_id = None;
                input.point = None;
                input.host_cabinet_id = Some(id);
            }
        }
    }
    if input.level_id.is_some() && input.rotation_deg.is_none() {
        let size = [
            input.width.unwrap_or(e.width),
            input.depth.unwrap_or(e.depth),
        ];
        if let Some((_, center, r)) = crate::object::attach(level, &p.wall_types, q, size, None) {
            input.point = Some(center);
            input.rotation_deg = Some(r);
        }
    }
    Ok(input)
}

impl Mutation<Workspace> for AppliancePlace {
    fn run(
        &self,
        input: PlaceInput,
        ws: &mut Workspace,
    ) -> Result<Done<PlaceOutput>, CommandError> {
        positive(Self::NAME, input.width, "/width")?;
        positive(Self::NAME, input.depth, "/depth")?;
        positive(Self::NAME, input.height, "/height")?;
        if input.elevation.is_some_and(|e| !e.is_finite() || e < 0.0) {
            return Err(invalid(Self::NAME, "/elevation"));
        }
        if input
            .point
            .is_some_and(|q| !q.iter().all(|v| v.is_finite()))
        {
            return Err(invalid(Self::NAME, "/point"));
        }
        // Taille laissée au logiciel : une réduction faute de place se dit.
        let fitted = input.attach && input.width.is_none();
        let input = match input.attach {
            true => attached(&ws.doc(&input.doc)?.project, input)?,
            false => input,
        };
        let hosts = [
            input.host_cabinet_id.is_some(),
            input.worktop_id.is_some(),
            input.level_id.is_some(),
        ];
        if hosts.iter().filter(|h| **h).count() != 1 {
            return Err(invalid(Self::NAME, "/host_cabinet_id"));
        }
        check_power(Self::NAME, input.power_w)?;
        let e = entry(input.kind);
        let fresh = ws.new_id();
        let fresh_cut = ws.new_id();
        let replaying = ws.replaying();
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let id = input.appliance_id.unwrap_or(fresh);
        if p.levels
            .iter()
            .any(|l| l.appliances.iter().any(|a| a.id == id))
        {
            return Err(invalid(Self::NAME, "/appliance_id"));
        }
        let mut a = Appliance {
            id,
            kind: input.kind,
            point: input.point.unwrap_or_default(),
            rotation_deg: input.rotation_deg.unwrap_or(0.0),
            width: input.width.unwrap_or(e.width),
            depth: input.depth.unwrap_or(e.depth),
            height: input.height.unwrap_or(e.height),
            elevation: input.elevation.unwrap_or(e.elevation),
            host_cabinet_id: None,
            worktop_id: None,
            cutout_id: None,
            power_w: input.power_w,
        };
        let mut warnings = Vec::new();
        let li;
        let mut worktops_before = None;
        if let Some(h) = input.host_cabinet_id {
            let (l, c) = p
                .levels
                .iter()
                .enumerate()
                .find_map(|(l, lv)| lv.cabinets.iter().find(|c| c.id == h).map(|c| (l, c)))
                .ok_or_else(|| {
                    CommandError::new("cabinet_not_found")
                        .param("cabinet_id", h.to_string())
                        .at("/host_cabinet_id")
                })?;
            // REQ-03 : le meuble hôte doit avoir la largeur de l'appareil.
            if a.width > c.width + 0.5 || c.kind == CabinetKind::Filler {
                return Err(CommandError::new("host_too_small")
                    .param("width", a.width)
                    .param("host_width", c.width)
                    .at("/host_cabinet_id"));
            }
            a.depth = a.depth.min(c.depth);
            in_cabinet(&mut a, c);
            if let Some(el) = input.elevation {
                a.elevation = el;
            }
            a.host_cabinet_id = Some(h);
            li = l;
        } else if let Some(wid) = input.worktop_id {
            let (l, wi) = crate::worktop::find(p, wid)?;
            let level = &p.levels[l];
            let w = &level.worktops[wi];
            let center = match input.point {
                Some(q) => q,
                None => {
                    let cut = e.cutout.unwrap_or([a.width, a.depth]);
                    let cut = [cut[0] * a.width / e.width, cut[1] * a.depth / e.depth];
                    default_center(level, &p.wall_types, w, a.kind, cut)
                        .ok_or_else(|| invalid(Self::NAME, "/point"))?
                }
            };
            let top = crate::worktop::geometry(level, &p.wall_types, w).top;
            a.point = center;
            a.worktop_id = Some(wid);
            worktops_before = Some(level.worktops.clone());
            // REQ-04 : plaque ou évier : découpe liée.
            if let Some([cw, cd]) = e.cutout {
                let scale = (a.width / e.width, a.depth / e.depth);
                let cut_id = input.cutout_id.unwrap_or(fresh_cut);
                if crate::worktop::taken(p, cut_id) {
                    return Err(invalid(Self::NAME, "/cutout_id"));
                }
                let kind = match a.kind {
                    ApplianceKind::Sink => CutoutKind::Sink,
                    ApplianceKind::Hob => CutoutKind::Hob,
                    _ => CutoutKind::Other,
                };
                let (_, w) = crate::worktop::add_cutout(
                    p,
                    (l, wi),
                    Cutout {
                        id: cut_id,
                        kind,
                        center,
                        width: cw * scale.0,
                        depth: cd * scale.1,
                        rotation_deg: 0.0,
                    },
                    input.rotation_deg,
                    replaying,
                )?;
                warnings = w;
                if fitted {
                    let size = [cw * scale.0, cd * scale.1];
                    warnings.extend(WorktopWarning::reduced(wid, cut_id, size, [cw, cd]));
                }
                let c = p.levels[l].worktops[wi]
                    .cutouts
                    .last()
                    .expect("découpe posée");
                a.rotation_deg = c.rotation_deg;
                a.cutout_id = Some(cut_id);
            } else if let Some(r) = input.rotation_deg {
                a.rotation_deg = r;
            }
            a.elevation = match a.kind {
                ApplianceKind::Sink => top - a.height,
                _ => top,
            };
            li = l;
        } else {
            let lid = input.level_id.expect("un hôte");
            li = p
                .levels
                .iter()
                .position(|l| l.id == lid)
                .ok_or_else(|| level_not_found(lid))?;
            a.point = input.point.ok_or_else(|| invalid(Self::NAME, "/point"))?;
        }
        let level_id = p.levels[li].id;
        let before = p.levels[li].appliances.clone();
        let output = PlaceOutput {
            appliance_id: id,
            cutout_id: a.cutout_id,
            point: a.point.map(|v| (v * 100.0).round() / 100.0),
            rotation_deg: a.rotation_deg,
            elevation: round1(a.elevation),
            warnings,
        };
        p.levels[li].appliances.push(a);
        Ok(Done {
            output,
            inverse: restore(input.doc, level_id, before, worktops_before),
        })
    }

    fn recorded_input(&self, input: &Value, output: &PlaceOutput) -> Value {
        let mut v = input.clone();
        v["appliance_id"] = Value::String(output.appliance_id.to_string());
        if let Some(c) = output.cutout_id {
            v["cutout_id"] = Value::String(c.to_string());
        }
        v
    }
}

// --- kitchen.appliance.update ----------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateInput {
    pub doc: String,
    pub appliance_id: ProjectId,
    /// Puissance électrique en W, reprise par la nomenclature de l'électroménager ; `null`
    /// l'efface.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::template::present"
    )]
    #[schemars(range(min = 0.0, max = 100_000.0))]
    pub power_w: Option<Option<f64>>,
}

pub struct ApplianceUpdate;
impl CommandInfo for ApplianceUpdate {
    type Input = UpdateInput;
    type Output = Nothing;
    const NAME: &'static str = "kitchen.appliance.update";
    const SUMMARY_KEY: &'static str = "kitchen-appliance-update-summary";
    const EXAMPLES: &'static [crate::Example] = &[crate::Example {
        input: r#"{"doc": "doc-1", "appliance_id": "01a24f84-4c00-7000-8000-000000000010", "power_w": 3000}"#,
        output: "{}",
    }];
    const ERRORS: &'static [&'static str] =
        &["doc_not_found", "appliance_not_found", "invalid_input"];
}

impl Mutation<Workspace> for ApplianceUpdate {
    fn run(&self, input: UpdateInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        check_power(Self::NAME, input.power_w.flatten())?;
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (level, i) = p
            .levels
            .iter_mut()
            .find_map(|l| {
                let i = l
                    .appliances
                    .iter()
                    .position(|a| a.id == input.appliance_id)?;
                Some((l, i))
            })
            .ok_or_else(|| appliance_not_found(input.appliance_id))?;
        let before = level.appliances.clone();
        if let Some(w) = input.power_w {
            level.appliances[i].power_w = w;
        }
        Ok(Done {
            output: Nothing {},
            inverse: restore(input.doc, level.id, before, None),
        })
    }
}

// --- kitchen.appliance.delete ----------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    pub doc: String,
    pub appliance_id: ProjectId,
}

pub struct ApplianceDelete;
impl CommandInfo for ApplianceDelete {
    type Input = DeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "kitchen.appliance.delete";
    const SUMMARY_KEY: &'static str = "kitchen-appliance-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "appliance_not_found"];
}

impl Mutation<Workspace> for ApplianceDelete {
    fn run(&self, input: DeleteInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, ai) = p
            .levels
            .iter()
            .enumerate()
            .find_map(|(li, l)| {
                l.appliances
                    .iter()
                    .position(|a| a.id == input.appliance_id)
                    .map(|ai| (li, ai))
            })
            .ok_or_else(|| appliance_not_found(input.appliance_id))?;
        let level = &mut p.levels[li];
        let before = level.appliances.clone();
        let worktops_before = level.worktops.clone();
        let a = level.appliances.remove(ai);
        // La découpe liée part avec l'appareil.
        if let Some(c) = a.cutout_id {
            for w in level.worktops.iter_mut() {
                w.cutouts.retain(|x| x.id != c);
            }
        }
        let worktops = (level.worktops != worktops_before).then_some(worktops_before);
        Ok(Done {
            output: Nothing {},
            inverse: restore(input.doc, level.id, before, worktops),
        })
    }
}

// --- kitchen.check ---------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(extend("x-plancraft-check" = {"output": "issues", "severity": "advice"}))]
pub struct CheckInput {
    pub doc: String,
    #[serde(default)]
    pub level_id: Option<ProjectId>,
    /// Passage minimal devant les meubles, en mm (900 par défaut).
    #[serde(default)]
    pub clearance_mm: Option<f64>,
    /// Plage du périmètre évier–plaque–réfrigérateur, en mm (3600 à 6600 par défaut).
    #[serde(default)]
    pub triangle_range_mm: Option<[f64; 2]>,
}

/// Type de recommandation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum IssueKind {
    /// Passage trop étroit devant un meuble ou un appareil.
    Clearance,
    /// Périmètre du triangle d'activité hors de la plage.
    Triangle,
    /// Deux portes qui se heurtent en s'ouvrant.
    DoorClash,
}

/// Valeur attendue : un minimum ou une plage.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum Expected {
    Min(f64),
    Range([f64; 2]),
}

#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Issue {
    pub kind: IssueKind,
    /// Passage ou périmètre mesuré, en mm ; recouvrement des débattements pour des portes.
    pub value: f64,
    pub expected: Expected,
    /// Meubles, appareils ou murs en cause.
    pub objects: Vec<ProjectId>,
    pub level_id: ProjectId,
    /// Toujours `recommendation` : conseil d'ergonomie, pas une règle (REQ-09).
    pub severity: &'static str,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CheckOutput {
    pub issues: Vec<Issue>,
    /// Toujours `ergonomics` : distinct des contrôles réglementaires (`rules.check`).
    pub category: &'static str,
}

pub struct KitchenCheck;
impl CommandInfo for KitchenCheck {
    type Input = CheckInput;
    type Output = CheckOutput;
    const NAME: &'static str = "kitchen.check";
    const SUMMARY_KEY: &'static str = "kitchen-check-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found", "invalid_input"];
}

/// Objet qui a un devant : meuble posé au sol ou appareil debout.
struct Fronted {
    id: ProjectId,
    point: Point,
    rotation_deg: f64,
    width: f64,
    depth: f64,
}

/// Emprise et identifiant d'un obstacle.
fn obstacles(p: &Project, level: &Level) -> Vec<(ProjectId, Vec<Point>)> {
    let mut out: Vec<(ProjectId, Vec<Point>)> = level
        .cabinets
        .iter()
        .filter(|c| is_base(c) || c.kind == CabinetKind::Tall)
        .map(|c| (c.id, crate::kitchen::footprint(c).to_vec()))
        .collect();
    out.extend(
        level
            .appliances
            .iter()
            .filter(|a| standing(a))
            .map(|a| (a.id, footprint(a).to_vec())),
    );
    for w in &level.walls {
        let f = WallFrame::of(w, &p.wall_types);
        out.push((w.id, f.rect(0.0, w.length(), f.lo, f.hi)));
    }
    out
}

/// REQ-06 : pour chaque meuble ou appareil debout, l'obstacle le plus proche devant lui (qui
/// recouvre sa largeur d'au moins 100 mm) ; passage signalé s'il est plus étroit que `min`.
fn clearance(p: &Project, level: &Level, min: f64, out: &mut Vec<Issue>) {
    let fronted: Vec<Fronted> = level
        .cabinets
        .iter()
        .filter(|c| is_base(c) || c.kind == CabinetKind::Tall)
        .map(|c| Fronted {
            id: c.id,
            point: c.point,
            rotation_deg: c.rotation_deg,
            width: c.width,
            depth: c.depth,
        })
        .chain(
            level
                .appliances
                .iter()
                .filter(|a| standing(a))
                .map(|a| Fronted {
                    id: a.id,
                    point: a.point,
                    rotation_deg: a.rotation_deg,
                    width: a.width,
                    depth: a.depth,
                }),
        )
        .collect();
    let obs = obstacles(p, level);
    let mut seen: Vec<(ProjectId, ProjectId)> = Vec::new();
    for f in &fronted {
        let v = crate::object::front(f.rotation_deg);
        let u = [v[1], -v[0]];
        let face = dot(f.point, v) + f.depth / 2.0;
        let (lo, hi) = (
            dot(f.point, u) - f.width / 2.0,
            dot(f.point, u) + f.width / 2.0,
        );
        let mut best: Option<(f64, ProjectId)> = None;
        for (id, poly) in &obs {
            if *id == f.id {
                continue;
            }
            let vmin = poly.iter().map(|q| dot(*q, v)).fold(f64::MAX, f64::min);
            let (ulo, uhi) = poly
                .iter()
                .map(|q| dot(*q, u))
                .fold((f64::MAX, f64::MIN), |(a, b), x| (a.min(x), b.max(x)));
            if vmin < face - TOUCH || hi.min(uhi) - lo.max(ulo) < 100.0 {
                continue;
            }
            let d = vmin - face;
            if d > TOUCH && best.is_none_or(|(b, _)| d < b) {
                best = Some((d, *id));
            }
        }
        if let Some((d, other)) = best {
            let key = if f.id < other {
                (f.id, other)
            } else {
                (other, f.id)
            };
            if d < min - 1e-6 && !seen.contains(&key) {
                seen.push(key);
                out.push(Issue {
                    kind: IssueKind::Clearance,
                    value: round1(d),
                    expected: Expected::Min(min),
                    objects: vec![f.id, other],
                    level_id: level.id,
                    severity: "recommendation",
                });
            }
        }
    }
}

/// REQ-07 : périmètre évier–plaque–réfrigérateur (appareils, à défaut découpes ou meuble sous
/// évier).
fn triangle(level: &Level, range: [f64; 2], out: &mut Vec<Issue>) {
    let find_app = |k: ApplianceKind| level.appliances.iter().find(|a| a.kind == k);
    let find_cut = |k: CutoutKind| {
        level
            .worktops
            .iter()
            .flat_map(|w| w.cutouts.iter().map(move |c| (w.id, c)))
            .find(|(_, c)| c.kind == k)
    };
    let sink = find_app(ApplianceKind::Sink)
        .map(|a| (a.id, a.point))
        .or_else(|| find_cut(CutoutKind::Sink).map(|(w, c)| (w, c.center)))
        .or_else(|| {
            level
                .cabinets
                .iter()
                .find(|c| c.kind == CabinetKind::Sink)
                .map(|c| (c.id, c.point))
        });
    let hob = find_app(ApplianceKind::Hob)
        .map(|a| (a.id, a.point))
        .or_else(|| find_cut(CutoutKind::Hob).map(|(w, c)| (w, c.center)));
    let fridge = find_app(ApplianceKind::Fridge).map(|a| (a.id, a.point));
    let (Some(s), Some(h), Some(f)) = (sink, hob, fridge) else {
        return;
    };
    let perimeter = dist(s.1, h.1) + dist(h.1, f.1) + dist(f.1, s.1);
    if perimeter < range[0] - 1e-6 || perimeter > range[1] + 1e-6 {
        let mut objects = vec![s.0, h.0, f.0];
        objects.dedup();
        out.push(Issue {
            kind: IssueKind::Triangle,
            value: round1(perimeter),
            expected: Expected::Range(range),
            objects,
            level_id: level.id,
            severity: "recommendation",
        });
    }
}

/// Débattement d'une porte : rectangle devant l'objet, tranche de hauteur.
struct Sweep {
    id: ProjectId,
    rect: Vec<Point>,
    z: (f64, f64),
}

fn sweeps(level: &Level) -> Vec<Sweep> {
    let mut out = Vec::new();
    let hosts: Vec<ProjectId> = level
        .appliances
        .iter()
        .filter_map(|a| a.host_cabinet_id)
        .collect();
    for c in &level.cabinets {
        if hosts.contains(&c.id) || c.fronts.is_empty() {
            continue;
        }
        let doors: Vec<_> = c
            .fronts
            .iter()
            .filter(|f| f.kind == FrontKind::Door && f.opening != FrontOpening::Up)
            .collect();
        let drawers = c.fronts.iter().any(|f| f.kind == FrontKind::Drawer);
        let leaf = if !doors.is_empty() {
            let cols = if c.kind == CabinetKind::Tall {
                doors.len().div_ceil(2)
            } else {
                doors.len()
            };
            c.width / cols.max(1) as f64
        } else if drawers {
            c.depth * 0.8
        } else {
            continue;
        };
        let (w, d) = (c.width / 2.0, c.depth / 2.0);
        let rect = [[-w, d], [w, d], [w, d + leaf], [-w, d + leaf]]
            .iter()
            .map(|q| to_level(c, *q))
            .collect();
        let z0 = c.elevation + plinth(c);
        out.push(Sweep {
            id: c.id,
            rect,
            z: (z0, c.elevation + c.height),
        });
    }
    for a in &level.appliances {
        let Some(door) = entry(a.kind).door else {
            continue;
        };
        if a.worktop_id.is_some() {
            continue;
        }
        let (w, d) = (a.width / 2.0, a.depth / 2.0);
        // Façade d'un appareil encastré au nu de son meuble.
        let rect = [[-w, d], [w, d], [w, d + door.depth], [-w, d + door.depth]]
            .iter()
            .map(|q| to_level_a(a, *q))
            .collect();
        out.push(Sweep {
            id: a.id,
            rect,
            z: (a.elevation, a.elevation + a.height),
        });
    }
    out
}

/// REQ-08 : deux débattements qui se recouvrent en plan et en hauteur.
fn door_clash(level: &Level, out: &mut Vec<Issue>) {
    let s = sweeps(level);
    for i in 0..s.len() {
        for j in i + 1..s.len() {
            let (a, b) = (&s[i], &s[j]);
            if a.z.1.min(b.z.1) - a.z.0.max(b.z.0) <= TOUCH {
                continue;
            }
            if overlap(&a.rect, &b.rect, TOUCH) {
                out.push(Issue {
                    kind: IssueKind::DoorClash,
                    value: 0.0,
                    expected: Expected::Min(0.0),
                    objects: vec![a.id, b.id],
                    level_id: level.id,
                    severity: "recommendation",
                });
            }
        }
    }
}

impl Query<Workspace> for KitchenCheck {
    fn run(&self, input: CheckInput, ws: &Workspace) -> Result<CheckOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        if let Some(id) = input.level_id {
            if !p.levels.iter().any(|l| l.id == id) {
                return Err(level_not_found(id));
            }
        }
        let erg = catalog().ergonomics;
        let min = input.clearance_mm.unwrap_or(erg.clearance);
        if !(min.is_finite() && min >= 0.0) {
            return Err(invalid(Self::NAME, "/clearance_mm"));
        }
        let range = input.triangle_range_mm.unwrap_or(erg.triangle);
        if !(range.iter().all(|v| v.is_finite()) && range[0] >= 0.0 && range[0] <= range[1]) {
            return Err(invalid(Self::NAME, "/triangle_range_mm"));
        }
        let mut issues = Vec::new();
        for level in &p.levels {
            if input.level_id.is_some_and(|id| id != level.id) {
                continue;
            }
            clearance(p, level, min, &mut issues);
            triangle(level, range, &mut issues);
            door_clash(level, &mut issues);
        }
        // Une porte d'appareil encastré dans un meuble à portes : le meuble ne compte pas.
        Ok(CheckOutput {
            issues,
            category: "ergonomics",
        })
    }
}

// --- Liste -----------------------------------------------------------------------------------

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedAppliance {
    pub appliance_id: ProjectId,
    pub level_id: ProjectId,
    pub kind: ApplianceKind,
    /// Nom du type dans la langue du projet.
    pub name: String,
    pub point: [f64; 2],
    pub rotation_deg: f64,
    pub width: f64,
    pub depth: f64,
    pub height: f64,
    pub elevation: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host_cabinet_id: Option<ProjectId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub worktop_id: Option<ProjectId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cutout_id: Option<ProjectId>,
    /// Besoins électriques et en eau (REQ-05).
    pub needs: Needs,
}

/// Appareils du niveau (pour `kitchen.list`).
pub fn listed(lang: &str, level: &Level) -> Vec<ListedAppliance> {
    level
        .appliances
        .iter()
        .map(|a| ListedAppliance {
            appliance_id: a.id,
            level_id: level.id,
            kind: a.kind,
            name: kind_name(lang, a.kind),
            point: a.point,
            rotation_deg: a.rotation_deg,
            width: a.width,
            depth: a.depth,
            height: a.height,
            elevation: round1(a.elevation),
            host_cabinet_id: a.host_cabinet_id,
            worktop_id: a.worktop_id,
            cutout_id: a.cutout_id,
            needs: entry(a.kind).needs.clone(),
        })
        .collect()
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(AppliancePlace)?;
    reg.register_mutation(ApplianceUpdate)?;
    reg.register_mutation(ApplianceDelete)?;
    reg.register_mutation(ApplianceRestore)?;
    reg.register_query(KitchenCheck)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogue_complet() {
        for k in [
            ApplianceKind::Hob,
            ApplianceKind::Oven,
            ApplianceKind::Microwave,
            ApplianceKind::Hood,
            ApplianceKind::Fridge,
            ApplianceKind::Freezer,
            ApplianceKind::Dishwasher,
            ApplianceKind::Sink,
        ] {
            let e = entry(k);
            assert!(e.width > 0.0 && e.depth > 0.0 && e.height > 0.0);
            assert_eq!(e.cutout.is_some(), e.mount == Mount::Worktop, "{k:?}");
        }
    }
}
