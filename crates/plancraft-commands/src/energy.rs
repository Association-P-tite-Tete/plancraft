//! Export des données utiles au DPE et à l'audit énergétique (S19.5).
//!
//! `energy.export` écrit, en JSON (schéma publié `docs/schemas/energy-export.json`) ou en XLSX,
//! les parois déperditives, menuiseries, pièces et volumes, systèmes de chauffage, ventilation et
//! eau chaude du modèle, et la liste des données que la méthode DPE attend et que le modèle ne
//! fournit pas. Aucun coefficient n'est écrit ici : la liste des données attendues vient de la
//! règle `fr.dpe.input_data` du référentiel, les résistances superficielles de
//! `data/thermal/surface_resistances.json` (S19.3). L'export n'est pas un diagnostic (REQ-06).

use plancraft_model::{clear_height, HvacKind, OpeningKind, Project, ProjectId};
use plancraft_rules::{Referential, RuleWarning};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::project::Workspace;
use crate::spreadsheet::{xlsx, Cell, Fmt, Sheet, Workbook};
use crate::surface::ReportPhase;
use crate::thermal::{report, Boundary};
use crate::{CommandError, CommandInfo, Query, Registry};

/// Version du format d'export (champ `version`).
pub const FORMAT_VERSION: u32 = 1;

/// Format du fichier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EnergyFormat {
    Json,
    Xlsx,
}

/// Ce qui borde une paroi du côté froid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Adjacent {
    /// Extérieur.
    Exterior,
    /// Pièce non chauffée du modèle.
    Unheated,
    /// Non décrit par le modèle (terre-plein, vide sanitaire, combles…).
    Unknown,
}

impl From<Boundary> for Adjacent {
    fn from(b: Boundary) -> Self {
        match b {
            Boundary::Exterior => Self::Exterior,
            Boundary::Unheated => Self::Unheated,
        }
    }
}

/// Type de paroi.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ElementType {
    /// Mur.
    Wall,
    /// Plancher bas d'une pièce chauffée du niveau le plus bas.
    LowerFloor,
    /// Plafond d'une pièce chauffée du niveau le plus haut.
    UpperFloor,
}

/// Paroi déperditive (REQ-02 : type, surface, orientation, R ou U, local adjacent).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct EnergyElement {
    #[serde(rename = "type")]
    pub element_type: ElementType,
    /// Mur (murs) ou pièce (planchers).
    pub object_id: ProjectId,
    pub level_id: ProjectId,
    /// Pièce chauffée.
    pub room_id: ProjectId,
    /// Surface nette, en m².
    pub area_m2: f64,
    /// Azimut de la face froide, degrés depuis le nord, sens horaire ; absent pour un plancher.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orientation_deg: Option<f64>,
    /// Point cardinal de l'azimut (N, NE, E, SE, S, SO, O, NO) ; absent pour un plancher.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orientation: Option<String>,
    /// Résistance totale, m²·K/W ; absente si une couche n'a pas de donnée.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub r_m2k_w: Option<f64>,
    /// U = 1 / R, W/(m²·K).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub u_w_m2k: Option<f64>,
    pub adjacent: Adjacent,
    /// Pièce non chauffée de l'autre côté.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adjacent_room_id: Option<ProjectId>,
}

/// Menuiserie d'une paroi déperditive.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct EnergyOpening {
    pub opening_id: ProjectId,
    pub wall_id: ProjectId,
    pub kind: OpeningKind,
    pub area_m2: f64,
    pub orientation_deg: f64,
    pub orientation: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uw: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sw: Option<f64>,
    pub adjacent: Adjacent,
}

/// Pièce et son volume.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct EnergyRoom {
    pub room_id: ProjectId,
    pub name: String,
    pub level_id: ProjectId,
    pub heated: bool,
    pub area_m2: f64,
    /// Hauteur sous plafond plat du niveau, en m.
    pub height_m: f64,
    pub volume_m3: f64,
}

/// Équipement de chauffage, de ventilation ou d'eau chaude.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct EnergySystem {
    pub equipment_id: ProjectId,
    pub level_id: ProjectId,
    pub kind: HvacKind,
    /// Usage : `heating`, `ventilation` ou `domestic_hot_water`.
    pub usage: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power_w: Option<f64>,
}

/// Généralités du bien.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct EnergyGeneral {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub department: Option<String>,
    /// Altitude du terrain, en m NGF.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub altitude_m: Option<f64>,
    /// Surface habitable de l'état projeté, en m².
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference_area_m2: Option<f64>,
    /// Niveaux qui ont au moins une pièce.
    pub dwelling_levels: usize,
    pub building_levels: usize,
    /// Hauteur sous plafond moyenne pondérée par les surfaces, en m.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mean_ceiling_height_m: Option<f64>,
    /// Volume des pièces chauffées, en m³.
    pub heated_volume_m3: f64,
}

/// Contenu du fichier exporté (JSON) ; son schéma est publié dans
/// `docs/schemas/energy-export.json` (REQ-03).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EnergyData {
    /// Toujours `plancraft-energy-export`.
    pub format: String,
    pub version: u32,
    /// Mention : l'export n'est pas un diagnostic de performance énergétique (REQ-06).
    pub notice: String,
    /// Langue des libellés.
    pub language: String,
    /// Date de référence du projet (`AAAA-MM-JJ`).
    pub reference_date: String,
    pub project_name: String,
    pub general: EnergyGeneral,
    pub elements: Vec<EnergyElement>,
    pub openings: Vec<EnergyOpening>,
    pub rooms: Vec<EnergyRoom>,
    pub systems: Vec<EnergySystem>,
    /// Données attendues par la méthode DPE que le modèle ne fournit pas (REQ-05).
    pub missing: Vec<String>,
    /// Règle qui liste les données attendues ; absente sans règle pour le pays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExportInput {
    /// Document visé.
    pub doc: String,
    /// Fichier à écrire.
    pub path: String,
    pub format: EnergyFormat,
    /// Langue des libellés (`fr`, `en`) ; absente : celle des documents du projet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ExportOutput {
    pub path: String,
    /// Données attendues par la méthode DPE absentes du modèle (REQ-05).
    pub missing: Vec<String>,
    /// Avertissements des règles lues (`rule_unverified`).
    pub warnings: Vec<RuleWarning>,
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn m2(mm2: f64) -> f64 {
    round2(mm2 / 1e6)
}

/// Point cardinal (huit secteurs de 45°) d'un azimut.
pub fn cardinal(azimuth: f64) -> &'static str {
    const NAMES: [&str; 8] = ["N", "NE", "E", "SE", "S", "SO", "O", "NO"];
    let i = ((azimuth.rem_euclid(360.0) + 22.5) / 45.0).floor() as usize % 8;
    NAMES[i]
}

fn usage(kind: HvacKind) -> Option<&'static str> {
    match kind {
        HvacKind::Radiator
        | HvacKind::UnderfloorHeating
        | HvacKind::HeatPumpIndoor
        | HvacKind::HeatPumpOutdoor
        | HvacKind::Boiler => Some("heating"),
        HvacKind::VentilationUnit | HvacKind::ExtractVent => Some("ventilation"),
        HvacKind::WaterTank => Some("domestic_hot_water"),
        #[allow(unreachable_patterns)]
        _ => None,
    }
}

fn language(p: &Project, locale: Option<&str>) -> String {
    locale
        .unwrap_or(&p.language)
        .split(['-', '_'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

fn t(lang: &str, key: &str) -> String {
    crate::i18n::translate(lang, key, &Map::new())
}

/// Données exportées d'un projet, et avertissements des règles lues.
pub fn collect(p: &Project, lang: &str) -> (EnergyData, Vec<RuleWarning>) {
    let thermal = report(p, None);
    let mut elements: Vec<EnergyElement> = thermal
        .walls
        .iter()
        .map(|w| EnergyElement {
            element_type: ElementType::Wall,
            object_id: w.wall_id,
            level_id: w.level_id,
            room_id: w.room_id,
            area_m2: m2(w.area_mm2),
            orientation_deg: Some(w.orientation_deg),
            orientation: Some(cardinal(w.orientation_deg).into()),
            r_m2k_w: w.r_m2k_w,
            u_w_m2k: w.u_w_m2k,
            adjacent: w.boundary.into(),
            adjacent_room_id: w.other_room_id,
        })
        .collect();
    let openings: Vec<EnergyOpening> = thermal
        .windows
        .iter()
        .map(|o| EnergyOpening {
            opening_id: o.opening_id,
            wall_id: o.wall_id,
            kind: o.kind,
            area_m2: m2(o.area_mm2),
            orientation_deg: o.orientation_deg,
            orientation: cardinal(o.orientation_deg).into(),
            uw: o.uw,
            sw: o.sw,
            adjacent: o.boundary.into(),
        })
        .collect();

    // Pièces, volumes et planchers extrêmes.
    let with_rooms: Vec<_> = p.levels.iter().filter(|l| !l.rooms.is_empty()).collect();
    let lowest = with_rooms
        .iter()
        .map(|l| l.elevation)
        .fold(f64::INFINITY, f64::min);
    let highest = with_rooms
        .iter()
        .map(|l| l.elevation)
        .fold(f64::NEG_INFINITY, f64::max);
    let mut rooms = Vec::new();
    let mut heated_volume = 0.0;
    let (mut h_sum, mut a_sum) = (0.0, 0.0);
    for level in &with_rooms {
        let flat = clear_height(level, &p.levels);
        for room in &level.rooms {
            let area = plancraft_geom::slabs::area(&room.polygon);
            let heated = crate::thermal::is_heated(p, room);
            let volume = area * flat / 1e9;
            if heated {
                heated_volume += volume;
                for (is_extreme, ty) in [
                    (level.elevation == lowest, ElementType::LowerFloor),
                    (level.elevation == highest, ElementType::UpperFloor),
                ] {
                    if is_extreme {
                        elements.push(EnergyElement {
                            element_type: ty,
                            object_id: room.id,
                            level_id: level.id,
                            room_id: room.id,
                            area_m2: m2(area),
                            orientation_deg: None,
                            orientation: None,
                            r_m2k_w: None,
                            u_w_m2k: None,
                            adjacent: Adjacent::Unknown,
                            adjacent_room_id: None,
                        });
                    }
                }
            }
            h_sum += flat * area;
            a_sum += area;
            rooms.push(EnergyRoom {
                room_id: room.id,
                name: room.name.clone(),
                level_id: level.id,
                heated,
                area_m2: m2(area),
                height_m: round2(flat / 1000.0),
                volume_m3: round2(volume),
            });
        }
    }

    let systems: Vec<EnergySystem> = p
        .levels
        .iter()
        .flat_map(|l| l.hvac.iter().map(move |e| (l.id, e)))
        .filter_map(|(level_id, e)| {
            Some(EnergySystem {
                equipment_id: e.id,
                level_id,
                kind: e.kind,
                usage: usage(e.kind)?.into(),
                power_w: e.power_w,
            })
        })
        .collect();

    let surface = crate::surface::report(p, None, ReportPhase::Projected);
    let general = EnergyGeneral {
        department: p
            .info
            .site_address
            .as_ref()
            .and_then(|a| a.postal_code.as_deref())
            .and_then(crate::thermal_check::department),
        altitude_m: p.site.ground_ngf.map(|z| round2(z / 1000.0)),
        reference_area_m2: surface.totals.habitable_mm2.map(m2),
        dwelling_levels: with_rooms.len(),
        building_levels: p.levels.len(),
        mean_ceiling_height_m: (a_sum > 0.0).then(|| round2(h_sum / a_sum / 1000.0)),
        heated_volume_m3: round2(heated_volume),
    };

    // Données attendues (REQ-05) : liste lue dans le référentiel, jamais dans le code.
    let mut warnings = Vec::new();
    let rule = Referential::builtin()
        .find(
            &p.locale.jurisdiction,
            "dpe",
            "input_data",
            p.reference_date(),
        )
        .ok();
    let mut missing = Vec::new();
    if let Some(r) = &rule {
        if let Some(w) = r.warning() {
            warnings.push(w);
        }
        for group in ["general", "envelope", "systems"] {
            let keys = r
                .version
                .parameters
                .get(group)
                .and_then(|v| v.value.as_array())
                .cloned()
                .unwrap_or_default();
            for k in keys.iter().filter_map(Value::as_str) {
                if !provided(k, &general, &elements, &openings, &systems) {
                    missing.push(k.to_owned());
                }
            }
        }
    }
    let data = EnergyData {
        format: "plancraft-energy-export".into(),
        version: FORMAT_VERSION,
        notice: t(lang, "export-energy-notice"),
        language: lang.to_owned(),
        reference_date: p.reference_date().to_owned(),
        project_name: p.name.clone(),
        general,
        elements,
        openings,
        rooms,
        systems,
        missing,
        rule_id: rule.map(|r| r.rule.id.clone()),
    };
    (data, warnings)
}

/// Le modèle fournit-il la donnée `key` de la méthode ? Une clé inconnue du modèle est
/// toujours manquante.
fn provided(
    key: &str,
    g: &EnergyGeneral,
    elements: &[EnergyElement],
    openings: &[EnergyOpening],
    systems: &[EnergySystem],
) -> bool {
    let all_r = |ty: ElementType| {
        let mut it = elements.iter().filter(|e| e.element_type == ty).peekable();
        it.peek().is_some() && it.all(|e| e.r_m2k_w.is_some())
    };
    let all_u = |doors: bool| {
        let mut it = openings
            .iter()
            .filter(|o| (!o.kind.is_window() && o.kind != OpeningKind::FrenchDoor) == doors)
            .peekable();
        it.peek().is_some() && it.all(|o| o.uw.is_some())
    };
    let has = |u: &str| systems.iter().any(|s| s.usage == u);
    match key {
        "department" => g.department.is_some(),
        "altitude" => g.altitude_m.is_some(),
        "reference_area" => g.reference_area_m2.is_some(),
        "dwelling_levels" => g.dwelling_levels > 0,
        "building_levels" => g.building_levels > 0,
        "mean_ceiling_height" => g.mean_ceiling_height_m.is_some(),
        "walls" => all_r(ElementType::Wall),
        "lower_floors" => all_r(ElementType::LowerFloor),
        "upper_floors" => all_r(ElementType::UpperFloor),
        "windows" => all_u(false),
        "doors" => all_u(true),
        "ventilation" => has("ventilation"),
        "heating" => has("heating"),
        "domestic_hot_water" => has("domestic_hot_water"),
        _ => false,
    }
}

fn num(v: Option<f64>) -> Cell {
    v.map_or(Cell::Empty, |x| Cell::Num(x, Fmt::General))
}

fn header(lang: &str, keys: &[&str]) -> Vec<Cell> {
    keys.iter()
        .map(|k| Cell::bold(t(lang, &format!("export-energy-col-{k}"))))
        .collect()
}

fn adjacent(lang: &str, a: Adjacent) -> String {
    let k = match a {
        Adjacent::Exterior => "exterior",
        Adjacent::Unheated => "unheated",
        Adjacent::Unknown => "unknown",
    };
    t(lang, &format!("export-energy-adjacent-{k}"))
}

/// Classeur lisible (REQ-03) : mention et généralités, parois, menuiseries, pièces, systèmes.
pub fn workbook(d: &EnergyData) -> Workbook {
    let l = d.language.as_str();
    let g = &d.general;
    let mut general = vec![
        vec![Cell::bold(d.notice.clone())],
        vec![],
        vec![
            Cell::text(t(l, "export-energy-col-project")),
            Cell::text(d.project_name.clone()),
        ],
        vec![
            Cell::text(t(l, "export-energy-col-department")),
            g.department.clone().map_or(Cell::Empty, Cell::text),
        ],
        vec![
            Cell::text(t(l, "export-energy-col-altitude")),
            num(g.altitude_m),
        ],
        vec![
            Cell::text(t(l, "export-energy-col-reference-area")),
            num(g.reference_area_m2),
        ],
        vec![
            Cell::text(t(l, "export-energy-col-levels")),
            Cell::Num(g.building_levels as f64, Fmt::General),
        ],
        vec![
            Cell::text(t(l, "export-energy-col-mean-height")),
            num(g.mean_ceiling_height_m),
        ],
        vec![
            Cell::text(t(l, "export-energy-col-heated-volume")),
            Cell::Num(g.heated_volume_m3, Fmt::General),
        ],
        vec![],
        vec![Cell::bold(t(l, "export-energy-missing"))],
    ];
    general.extend(d.missing.iter().map(|k| vec![Cell::text(k.clone())]));
    let mut elements = vec![header(
        l,
        &[
            "type",
            "id",
            "area",
            "orientation",
            "azimuth",
            "r",
            "u",
            "adjacent",
        ],
    )];
    elements.extend(d.elements.iter().map(|e| {
        let ty = match e.element_type {
            ElementType::Wall => "wall",
            ElementType::LowerFloor => "lower-floor",
            ElementType::UpperFloor => "upper-floor",
        };
        vec![
            Cell::text(t(l, &format!("export-energy-type-{ty}"))),
            Cell::text(e.object_id.to_string()),
            Cell::Num(e.area_m2, Fmt::General),
            e.orientation.clone().map_or(Cell::Empty, Cell::text),
            num(e.orientation_deg),
            num(e.r_m2k_w),
            num(e.u_w_m2k),
            Cell::text(adjacent(l, e.adjacent)),
        ]
    }));
    let mut openings = vec![header(
        l,
        &[
            "id",
            "kind",
            "area",
            "orientation",
            "azimuth",
            "uw",
            "sw",
            "adjacent",
        ],
    )];
    openings.extend(d.openings.iter().map(|o| {
        vec![
            Cell::text(o.opening_id.to_string()),
            Cell::text(
                serde_json::to_value(o.kind)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_owned))
                    .unwrap_or_default(),
            ),
            Cell::Num(o.area_m2, Fmt::General),
            Cell::text(o.orientation.clone()),
            Cell::Num(o.orientation_deg, Fmt::General),
            num(o.uw),
            num(o.sw),
            Cell::text(adjacent(l, o.adjacent)),
        ]
    }));
    let mut rooms = vec![header(l, &["room", "heated", "area", "height", "volume"])];
    rooms.extend(d.rooms.iter().map(|r| {
        vec![
            Cell::text(r.name.clone()),
            Cell::text(t(
                l,
                if r.heated {
                    "export-energy-yes"
                } else {
                    "export-energy-no"
                },
            )),
            Cell::Num(r.area_m2, Fmt::General),
            Cell::Num(r.height_m, Fmt::General),
            Cell::Num(r.volume_m3, Fmt::General),
        ]
    }));
    let mut systems = vec![header(l, &["id", "kind", "usage", "power"])];
    systems.extend(d.systems.iter().map(|s| {
        vec![
            Cell::text(s.equipment_id.to_string()),
            Cell::text(
                serde_json::to_value(s.kind)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_owned))
                    .unwrap_or_default(),
            ),
            Cell::text(s.usage.clone()),
            num(s.power_w),
        ]
    }));
    let sheet = |key: &str, rows: Vec<Vec<Cell>>| Sheet {
        name: t(l, &format!("export-energy-sheet-{key}")),
        rows,
        widths: vec![28.0, 14.0, 12.0, 12.0, 12.0, 10.0, 10.0, 16.0],
    };
    Workbook {
        sheets: vec![
            sheet("general", general),
            sheet("elements", elements),
            sheet("openings", openings),
            sheet("rooms", rooms),
            sheet("systems", systems),
        ],
    }
}

/// Schéma JSON publié du fichier exporté.
pub fn schema() -> Value {
    serde_json::to_value(schemars::schema_for!(EnergyData)).unwrap_or_default()
}

pub struct EnergyExport;
impl CommandInfo for EnergyExport {
    type Input = ExportInput;
    type Output = ExportOutput;
    const NAME: &'static str = "energy.export";
    const SUMMARY_KEY: &'static str = "energy-export-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "write_failed"];
}

impl Query<Workspace> for EnergyExport {
    fn run(&self, input: ExportInput, ws: &Workspace) -> Result<ExportOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let lang = language(p, input.locale.as_deref());
        let (data, warnings) = collect(p, &lang);
        let bytes = match input.format {
            EnergyFormat::Json => {
                let mut v = serde_json::to_vec_pretty(&data).unwrap_or_default();
                v.push(b'\n');
                v
            }
            EnergyFormat::Xlsx => xlsx(&workbook(&data)),
        };
        ws.env()
            .write_file_atomic(&input.path, &bytes)
            .map_err(|e| {
                CommandError::new("write_failed")
                    .param("path", input.path.clone())
                    .param("detail", e.detail)
                    .at("/path")
            })?;
        Ok(ExportOutput {
            path: input.path,
            missing: data.missing,
            warnings,
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(EnergyExport)
}
