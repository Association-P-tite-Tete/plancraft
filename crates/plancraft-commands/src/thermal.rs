//! Caractéristiques thermiques des parois et menuiseries (S19.3) : `material.set_thermal`,
//! `opening.set_thermal`, `room.set_heated`, `thermal.restore`, `thermal.report`.
//!
//! Les données sont rangées à part dans `Project.thermal` (les types de murs et les ouvertures
//! ne changent pas) : conductivité λ ou résistance fournie R par matériau, Uw et Sw par
//! ouverture, état chauffé donné par pièce. Une pièce sans état donné suit son usage (garage,
//! cave, combles, véranda : non chauffés).
//!
//! `thermal.report` parcourt chaque mur par pas de [`SAMPLE_STEP`] mm et regarde la pièce de
//! part et d'autre : une portion est déperditive quand un côté est chauffé et l'autre est
//! l'extérieur (aucune pièce) ou une pièce non chauffée. Le R de la portion est la somme des
//! couches du mur et des doublages qui la couvrent (épaisseur / λ, ou R fourni), plus les
//! résistances superficielles de `data/thermal/surface_resistances.json` (flux horizontal ; vers
//! un local non chauffé, la face opposée prend la résistance intérieure).

use std::collections::BTreeMap;

use plancraft_geom::WallFrame;
use plancraft_model::{
    Level, MaterialThermal, OpeningKind, OpeningThermal, Project, ProjectId, RoomUsage, Thermal,
    Wall, WallSide, WallType,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::file::{Nothing, Warning};
use crate::project::Workspace;
use crate::wall::invalid;
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

/// Pas d'échantillonnage le long d'un mur, en mm.
pub const SAMPLE_STEP: f64 = 100.0;
/// Recul au-delà de la face (et du doublage) pour chercher la pièce voisine, en mm.
const PROBE: f64 = 50.0;

// --- Résistances superficielles --------------------------------------------------------------

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct SurfacePair {
    pub rsi: f64,
    pub rse: f64,
}

#[derive(Deserialize)]
struct SurfaceFile {
    directions: BTreeMap<String, SurfacePair>,
}

/// Résistances superficielles d'une direction de flux (`horizontal`, `upward`, `downward`).
pub fn surface(direction: &str) -> SurfacePair {
    static FILE: std::sync::OnceLock<BTreeMap<String, SurfacePair>> = std::sync::OnceLock::new();
    *FILE
        .get_or_init(|| {
            serde_json::from_str::<SurfaceFile>(include_str!(
                "../../../data/thermal/surface_resistances.json"
            ))
            .expect("résistances superficielles fournies valides")
            .directions
        })
        .get(direction)
        .expect("direction de flux fournie")
}

// --- Pièces chauffées ------------------------------------------------------------------------

/// Usage non chauffé par défaut.
fn unheated_usage(u: Option<RoomUsage>) -> bool {
    matches!(
        u,
        Some(RoomUsage::Garage | RoomUsage::Cellar | RoomUsage::Attic | RoomUsage::Veranda)
    )
}

/// État chauffé d'une pièce : celui donné par `room.set_heated`, sinon celui de son usage.
pub fn is_heated(p: &Project, room: &plancraft_model::Room) -> bool {
    p.thermal
        .heated_rooms
        .get(&room.id)
        .copied()
        .unwrap_or(!unheated_usage(room.usage))
}

// --- Calcul des parois -----------------------------------------------------------------------

/// Couche d'une paroi : matériau et épaisseur en mm (matériau absent pour un mur sans type).
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Layer {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub material_id: Option<String>,
    pub thickness_mm: f64,
    /// Résistance de la couche en m²·K/W ; absente sans λ ni R.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r_m2k_w: Option<f64>,
}

fn layer(p: &Project, material: Option<&str>, thickness: f64) -> Layer {
    let r = material
        .and_then(|m| p.thermal.materials.get(m))
        .and_then(|t| {
            t.r_m2k_w
                .or_else(|| t.lambda_w_mk.map(|l| thickness / 1000.0 / l))
        });
    Layer {
        material_id: material.map(str::to_owned),
        thickness_mm: thickness,
        r_m2k_w: r,
    }
}

/// Couches du mur au point `t` de son tracé, de l'extérieur (face droite) vers l'intérieur
/// (face gauche), doublages compris.
pub fn layers_at(p: &Project, w: &Wall, t: f64) -> Vec<Layer> {
    let covers = |l: &plancraft_model::Lining| {
        l.from.unwrap_or(0.0) <= t + 1e-9 && t <= l.to.unwrap_or(w.length()) + 1e-9
    };
    let mut out = Vec::new();
    // Doublages de la face droite, de l'extérieur vers le mur : plaque, isolant, lame d'air.
    for l in w
        .linings
        .iter()
        .filter(|l| l.side == WallSide::Right && covers(l))
    {
        for (m, e) in l.layers().into_iter().rev() {
            out.push(layer(p, Some(m), e));
        }
    }
    for b in w.bands(&p.wall_types) {
        out.push(layer(p, b.material_id.as_deref(), b.hi - b.lo));
    }
    for l in w
        .linings
        .iter()
        .filter(|l| l.side == WallSide::Left && covers(l))
    {
        for (m, e) in l.layers() {
            out.push(layer(p, Some(m), e));
        }
    }
    out
}

/// Somme des résistances des couches ; `None` si une couche n'a ni λ ni R (REQ-07).
pub fn layers_r(layers: &[Layer]) -> Option<f64> {
    layers.iter().map(|l| l.r_m2k_w).sum()
}

/// Résistance de la paroi d'un type de mur (REQ-02), sans résistances superficielles.
pub fn walltype_r(p: &Project, ty: &WallType) -> Option<f64> {
    ty.layers
        .iter()
        .map(|l| layer(p, Some(&l.material_id), l.thickness).r_m2k_w)
        .sum()
}

pub(crate) fn lining_depth(w: &Wall, side: WallSide, t: f64) -> f64 {
    w.linings
        .iter()
        .filter(|l| {
            l.side == side
                && l.from.unwrap_or(0.0) <= t + 1e-9
                && t <= l.to.unwrap_or(w.length()) + 1e-9
        })
        .map(|l| l.thickness())
        .sum()
}

pub(crate) fn room_at(level: &Level, q: [f64; 2]) -> Option<&plancraft_model::Room> {
    level
        .rooms
        .iter()
        .find(|r| plancraft_geom::ceiling::contains(&r.polygon, q))
}

/// Ce qui borde une paroi déperditive du côté froid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Boundary {
    /// Aucune pièce : extérieur.
    Exterior,
    /// Pièce non chauffée.
    Unheated,
}

#[derive(Debug, Clone, PartialEq)]
struct Key {
    /// Face du côté chauffé.
    side: WallSide,
    room: ProjectId,
    boundary: Boundary,
    other: Option<ProjectId>,
}

fn classify(p: &Project, level: &Level, w: &Wall, f: &WallFrame, t: f64) -> Option<Key> {
    let probe = |side: WallSide| {
        let o = match side {
            WallSide::Left => f.hi + lining_depth(w, side, t) + PROBE,
            WallSide::Right => f.lo - lining_depth(w, side, t) - PROBE,
        };
        room_at(level, f.at(t, o))
    };
    let (l, r) = (probe(WallSide::Left), probe(WallSide::Right));
    let heated = |x: Option<&plancraft_model::Room>| x.is_some_and(|x| is_heated(p, x));
    let (side, warm, cold) = match (heated(l), heated(r)) {
        (true, false) => (WallSide::Left, l?, r),
        (false, true) => (WallSide::Right, r?, l),
        _ => return None,
    };
    Some(Key {
        side,
        room: warm.id,
        boundary: if cold.is_some() {
            Boundary::Unheated
        } else {
            Boundary::Exterior
        },
        other: cold.map(|c| c.id),
    })
}

/// Orientation d'une direction en plan : azimut en degrés depuis le nord, sens horaire (nord en
/// haut du plan sans direction du nord donnée).
pub fn azimuth(p: &Project, dir: [f64; 2]) -> f64 {
    let a = dir[0].atan2(dir[1]).to_degrees();
    let north = p.site.north_deg.unwrap_or(0.0);
    let v = (a - north).rem_euclid(360.0);
    let v = (v * 10.0).round() / 10.0;
    if v >= 360.0 {
        0.0
    } else {
        v
    }
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

// --- thermal.report --------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReportInput {
    /// Document visé.
    pub doc: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
}

/// Portion de mur déperditive (REQ-06).
#[derive(Debug, Serialize, JsonSchema)]
pub struct ReportWall {
    pub wall_id: ProjectId,
    pub level_id: ProjectId,
    /// Face du mur côté chauffé.
    pub side: WallSide,
    /// Pièce chauffée.
    pub room_id: ProjectId,
    /// Pièce non chauffée de l'autre côté.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub other_room_id: Option<ProjectId>,
    pub boundary: Boundary,
    /// Portion le long du tracé, en mm depuis le départ du mur.
    pub from: f64,
    pub to: f64,
    /// Surface nette (baies déduites), en mm².
    pub area_mm2: f64,
    /// Couches, de l'extérieur vers l'intérieur du mur (face droite vers face gauche).
    pub layers: Vec<Layer>,
    /// Somme des résistances des couches, m²·K/W (absente si une donnée manque).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r_layers_m2k_w: Option<f64>,
    /// Résistance totale, résistances superficielles comprises.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r_m2k_w: Option<f64>,
    /// Coefficient de transmission U = 1 / R, W/(m²·K).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub u_w_m2k: Option<f64>,
    /// Azimut de la face froide (du chauffé vers le froid), degrés depuis le nord, sens horaire.
    pub orientation_deg: f64,
    /// Une couche n'a ni λ ni R (REQ-07).
    pub thermal_data_missing: bool,
}

/// Menuiserie d'une paroi déperditive (REQ-04).
#[derive(Debug, Serialize, JsonSchema)]
pub struct ReportWindow {
    pub opening_id: ProjectId,
    pub wall_id: ProjectId,
    pub kind: OpeningKind,
    pub area_mm2: f64,
    pub boundary: Boundary,
    pub orientation_deg: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uw: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sw: Option<f64>,
    /// Uw absent.
    pub thermal_data_missing: bool,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ReportOutput {
    pub walls: Vec<ReportWall>,
    pub windows: Vec<ReportWindow>,
    /// Pièces et leur état chauffé.
    pub rooms: Vec<ReportRoom>,
    /// `thermal_data_missing` (paroi ou menuiserie sans donnée).
    pub warnings: Vec<Warning>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ReportRoom {
    pub room_id: ProjectId,
    pub level_id: ProjectId,
    pub heated: bool,
}

fn missing(key: &str, id: ProjectId) -> Warning {
    let mut params = serde_json::Map::new();
    params.insert(key.into(), Value::String(id.to_string()));
    Warning {
        code: "thermal_data_missing".into(),
        message_key: "warning-thermal-data-missing".into(),
        params,
    }
}

pub struct ThermalReport;
impl CommandInfo for ThermalReport {
    type Input = ReportInput;
    type Output = ReportOutput;
    const NAME: &'static str = "thermal.report";
    const SUMMARY_KEY: &'static str = "thermal-report-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}

/// Rapport thermique d'un projet (REQ-06, REQ-07).
pub fn report(p: &Project, level_id: Option<ProjectId>) -> ReportOutput {
    let sp = surface("horizontal");
    let mut walls = Vec::new();
    let mut windows = Vec::new();
    let mut rooms = Vec::new();
    let mut warnings = Vec::new();
    for level in p
        .levels
        .iter()
        .filter(|l| level_id.is_none_or(|id| id == l.id))
    {
        rooms.extend(level.rooms.iter().map(|r| ReportRoom {
            room_id: r.id,
            level_id: level.id,
            heated: is_heated(p, r),
        }));
        for w in &level.walls {
            let len = w.length();
            if len <= 0.0 {
                continue;
            }
            let f = WallFrame::of(w, &p.wall_types);
            let n = (len / SAMPLE_STEP).ceil().max(1.0) as usize;
            let step = len / n as f64;
            // Portions consécutives de même classement.
            let mut runs: Vec<(usize, usize, Key)> = Vec::new();
            for i in 0..n {
                let t = (i as f64 + 0.5) * step;
                let Some(k) = classify(p, level, w, &f, t) else {
                    continue;
                };
                match runs.last_mut() {
                    Some((_, end, last)) if *end == i && *last == k => *end = i + 1,
                    _ => runs.push((i, i + 1, k)),
                }
            }
            for (a, b, k) in runs {
                let (t0, t1) = (a as f64 * step, b as f64 * step);
                let mid = (t0 + t1) / 2.0;
                let in_run = |o: &plancraft_model::Opening| {
                    let c = o.offset + o.width / 2.0;
                    c >= t0 - 1e-9 && c < t1 + 1e-9
                };
                let holes: f64 = w
                    .openings
                    .iter()
                    .filter(|o| in_run(o))
                    .map(|o| o.width * o.height)
                    .sum();
                let layers = layers_at(p, w, mid);
                let r_layers = layers_r(&layers);
                let rse = match k.boundary {
                    Boundary::Exterior => sp.rse,
                    Boundary::Unheated => sp.rsi,
                };
                let r_total = r_layers.map(|r| r + sp.rsi + rse);
                // Normale vers le côté froid.
                let out = match k.side {
                    WallSide::Left => [-f.n[0], -f.n[1]],
                    WallSide::Right => f.n,
                };
                let orientation = azimuth(p, out);
                if r_layers.is_none() {
                    warnings.push(missing("wall_id", w.id));
                }
                walls.push(ReportWall {
                    wall_id: w.id,
                    level_id: level.id,
                    side: k.side,
                    room_id: k.room,
                    other_room_id: k.other,
                    boundary: k.boundary,
                    from: round2(t0),
                    to: round2(t1),
                    area_mm2: ((t1 - t0) * w.height - holes).max(0.0).round(),
                    layers,
                    r_layers_m2k_w: r_layers.map(round2),
                    r_m2k_w: r_total.map(round2),
                    u_w_m2k: r_total.map(|r| round2(1.0 / r)),
                    orientation_deg: orientation,
                    thermal_data_missing: r_layers.is_none(),
                });
                for o in w.openings.iter().filter(|o| in_run(o)) {
                    let t = p.thermal.openings.get(&o.id).cloned().unwrap_or_default();
                    if t.uw.is_none() {
                        warnings.push(missing("opening_id", o.id));
                    }
                    windows.push(ReportWindow {
                        opening_id: o.id,
                        wall_id: w.id,
                        kind: o.kind,
                        area_mm2: (o.width * o.height).round(),
                        boundary: k.boundary,
                        orientation_deg: orientation,
                        uw: t.uw,
                        sw: t.sw,
                        thermal_data_missing: t.uw.is_none(),
                    });
                }
            }
        }
    }
    ReportOutput {
        walls,
        windows,
        rooms,
        warnings,
    }
}

impl Query<Workspace> for ThermalReport {
    fn run(&self, input: ReportInput, ws: &Workspace) -> Result<ReportOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        Ok(report(p, input.level_id))
    }
}

// --- Annulation commune ----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé.
    pub doc: String,
    /// Données thermiques du projet, telles quelles.
    pub thermal: Thermal,
}

pub struct ThermalRestore;
impl CommandInfo for ThermalRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "thermal.restore";
    const SUMMARY_KEY: &'static str = "thermal-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}

fn restore(doc: String, before: Thermal) -> Inverse {
    Inverse::new(
        ThermalRestore::NAME,
        RestoreInput {
            doc,
            thermal: before,
        },
    )
}

impl Mutation<Workspace> for ThermalRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let before = std::mem::replace(&mut p.thermal, input.thermal);
        Ok(Done {
            output: Nothing {},
            inverse: restore(input.doc, before),
        })
    }
}

fn positive(command: &str, v: Option<f64>, path: &str) -> Result<(), CommandError> {
    if v.is_some_and(|v| !v.is_finite() || v <= 0.0) {
        return Err(invalid(command, path));
    }
    Ok(())
}

// --- material.set_thermal --------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetMaterialInput {
    /// Document visé.
    pub doc: String,
    /// Matériau de la bibliothèque ou du projet.
    pub material_id: String,
    /// Conductivité λ en W/(m·K) ; absente avec `r_m2k_w` absent : retire les données.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub lambda_w_mk: Option<f64>,
    /// Résistance fournie en m²·K/W ; prime sur λ.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub r_m2k_w: Option<f64>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SetMaterialOutput {
    pub material_id: String,
}

pub struct MaterialSetThermal;
impl CommandInfo for MaterialSetThermal {
    type Input = SetMaterialInput;
    type Output = SetMaterialOutput;
    const NAME: &'static str = "material.set_thermal";
    const SUMMARY_KEY: &'static str = "material-set-thermal-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "invalid_input"];
}

impl Mutation<Workspace> for MaterialSetThermal {
    fn run(
        &self,
        input: SetMaterialInput,
        ws: &mut Workspace,
    ) -> Result<Done<SetMaterialOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let known = crate::walltype::material(&input.material_id).is_some()
            || p.materials.iter().any(|m| m.id == input.material_id);
        if !known {
            return Err(invalid(Self::NAME, "/material_id"));
        }
        positive(Self::NAME, input.lambda_w_mk, "/lambda_w_mk")?;
        positive(Self::NAME, input.r_m2k_w, "/r_m2k_w")?;
        let before = p.thermal.clone();
        let entry = MaterialThermal {
            lambda_w_mk: input.lambda_w_mk,
            r_m2k_w: input.r_m2k_w,
        };
        if entry == MaterialThermal::default() {
            p.thermal.materials.remove(&input.material_id);
        } else {
            p.thermal.materials.insert(input.material_id.clone(), entry);
        }
        Ok(Done {
            output: SetMaterialOutput {
                material_id: input.material_id,
            },
            inverse: restore(input.doc, before),
        })
    }
}

// --- opening.set_thermal ---------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetOpeningInput {
    /// Document visé.
    pub doc: String,
    /// Fenêtres et portes-fenêtres (toute ouverture est admise).
    #[schemars(length(min = 1))]
    pub opening_ids: Vec<ProjectId>,
    /// Uw en W/(m²·K).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub uw: Option<f64>,
    /// Sw, de 0 à 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0, max = 1.0))]
    pub sw: Option<f64>,
}

pub struct OpeningSetThermal;
impl CommandInfo for OpeningSetThermal {
    type Input = SetOpeningInput;
    type Output = Nothing;
    const NAME: &'static str = "opening.set_thermal";
    const SUMMARY_KEY: &'static str = "opening-set-thermal-summary";
    const ERRORS: &'static [&'static str] =
        &["doc_not_found", "opening_not_found", "invalid_input"];
}

impl Mutation<Workspace> for OpeningSetThermal {
    fn run(
        &self,
        input: SetOpeningInput,
        ws: &mut Workspace,
    ) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        if input.opening_ids.is_empty() {
            return Err(invalid(Self::NAME, "/opening_ids"));
        }
        positive(Self::NAME, input.uw, "/uw")?;
        if input.sw.is_some_and(|s| !(0.0..=1.0).contains(&s)) {
            return Err(invalid(Self::NAME, "/sw"));
        }
        for (i, id) in input.opening_ids.iter().enumerate() {
            let found = p
                .levels
                .iter()
                .flat_map(|l| &l.walls)
                .flat_map(|w| &w.openings)
                .any(|o| o.id == *id);
            if !found {
                return Err(CommandError::new("opening_not_found")
                    .param("opening_id", id.to_string())
                    .at(format!("/opening_ids/{i}")));
            }
        }
        let before = p.thermal.clone();
        for id in &input.opening_ids {
            let e = p.thermal.openings.entry(*id).or_default();
            if input.uw.is_some() {
                e.uw = input.uw;
            }
            if input.sw.is_some() {
                e.sw = input.sw;
            }
            if *e == OpeningThermal::default() {
                p.thermal.openings.remove(id);
            }
        }
        Ok(Done {
            output: Nothing {},
            inverse: restore(input.doc, before),
        })
    }
}

// --- room.set_heated -------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetHeatedInput {
    /// Document visé.
    pub doc: String,
    #[schemars(length(min = 1))]
    pub room_ids: Vec<ProjectId>,
    pub heated: bool,
}

pub struct RoomSetHeated;
impl CommandInfo for RoomSetHeated {
    type Input = SetHeatedInput;
    type Output = Nothing;
    const NAME: &'static str = "room.set_heated";
    const SUMMARY_KEY: &'static str = "room-set-heated-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "room_not_found", "invalid_input"];
}

impl Mutation<Workspace> for RoomSetHeated {
    fn run(
        &self,
        input: SetHeatedInput,
        ws: &mut Workspace,
    ) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        if input.room_ids.is_empty() {
            return Err(invalid(Self::NAME, "/room_ids"));
        }
        for (i, id) in input.room_ids.iter().enumerate() {
            if !p.levels.iter().flat_map(|l| &l.rooms).any(|r| r.id == *id) {
                return Err(CommandError::new("room_not_found")
                    .param("room_id", id.to_string())
                    .at(format!("/room_ids/{i}")));
            }
        }
        let before = p.thermal.clone();
        for id in &input.room_ids {
            p.thermal.heated_rooms.insert(*id, input.heated);
        }
        Ok(Done {
            output: Nothing {},
            inverse: restore(input.doc, before),
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(MaterialSetThermal)?;
    reg.register_mutation(OpeningSetThermal)?;
    reg.register_mutation(RoomSetHeated)?;
    reg.register_mutation(ThermalRestore)?;
    reg.register_query(ThermalReport)
}
