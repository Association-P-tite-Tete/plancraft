//! Surfaces au sol et habitable des pièces (S05.2) : `surface.report`.
//!
//! La surface au sol d'une pièce est l'aire de son contour, déjà mesuré au nu intérieur des murs et
//! cloisons (S05.1). La surface habitable suit la règle de surface habitable du pays du projet,
//! prise dans le référentiel (INV-7) : usages et niveaux exclus, ouvrages déduits (escaliers,
//! trémies, gaines), parties sous le seuil de hauteur. Rien n'est arrondi ici : les surfaces sont
//! en mm², l'arrondi au centième de m² se fait à l'affichage (REQ-08). Lecture seule.

use plancraft_geom::rooms::Region;
use plancraft_geom::slabs::{difference, union};
use plancraft_model::{
    clear_height, Level, LevelKind, Project, ProjectId, RoomState, RoomUsage, SlabOpeningUsage,
    ViewPhase,
};
use plancraft_rules::{Referential, Resolved};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Query, Registry};

/// Phase du rapport (REQ-13).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReportPhase {
    /// État des lieux : existant, démolis compris, sans le neuf.
    Existing,
    /// État projeté : existant conservé et neuf, sans les démolis ni les provisoires.
    #[default]
    Projected,
}

impl ReportPhase {
    fn view(self) -> ViewPhase {
        match self {
            Self::Existing => ViewPhase::Existing,
            Self::Projected => ViewPhase::Project,
        }
    }
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReportInput {
    /// Document visé.
    pub doc: String,
    /// Seulement ce niveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
    /// `existing` ou `projected` (par défaut).
    #[serde(default)]
    pub phase: ReportPhase,
}

/// Règle de surface habitable retenue.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct ReportRule {
    pub id: String,
    pub country: String,
    pub verified: bool,
}

/// Partie retirée de la surface habitable, avec son motif.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Exclusion {
    /// `reason.excluded_use`, `reason.excluded_level`, `reason.stairs`, `reason.ducts`,
    /// `reason.slab_opening`, `reason.height_below_min`.
    pub reason_key: String,
    /// Catégorie de la règle qui la motive (`garages`, `steps_and_stairwells`…), si elle en a une.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    pub area_mm2: f64,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct RoomSurface {
    pub room_id: ProjectId,
    pub name: String,
    pub floor_mm2: f64,
    /// Absente sans règle pour le pays (REQ-10).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub habitable_mm2: Option<f64>,
    pub exclusions: Vec<Exclusion>,
    /// Hauteur sous plafond supposée : celle du niveau, la pièce n'a pas de plafond (REQ-11).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub height_assumed: bool,
    /// Pièce non fermée : hors des totaux (REQ-12).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub not_closed: bool,
}

/// Totaux des pièces fermées.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, JsonSchema)]
pub struct Totals {
    pub floor_mm2: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub habitable_mm2: Option<f64>,
}

impl Totals {
    fn add(&mut self, r: &RoomSurface) {
        self.floor_mm2 += r.floor_mm2;
        if let Some(h) = r.habitable_mm2 {
            *self.habitable_mm2.get_or_insert(0.0) += h;
        }
    }
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct LevelSurface {
    pub level_id: ProjectId,
    pub name: String,
    pub rooms: Vec<RoomSurface>,
    pub totals: Totals,
}

/// Avertissement du rapport.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ReportWarning {
    /// `rule_unverified`, `rule_missing_for_country`, `height_assumed`, `room_not_closed`.
    pub code: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub room_id: Option<ProjectId>,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct ReportOutput {
    /// Règle appliquée ; absente sans règle pour le pays.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule: Option<ReportRule>,
    pub phase: ReportPhase,
    pub levels: Vec<LevelSurface>,
    pub totals: Totals,
    pub warnings: Vec<ReportWarning>,
}

/// Catégorie d'exclusion de la règle qui correspond à l'usage d'une pièce.
fn use_category(usage: RoomUsage) -> Option<&'static str> {
    match usage {
        RoomUsage::Garage => Some("garages"),
        RoomUsage::Cellar => Some("cellars"),
        RoomUsage::Attic => Some("unfinished_attics"),
        RoomUsage::Veranda => Some("verandas"),
        _ => None,
    }
}

/// Catégorie d'exclusion de la règle qui correspond au type d'un niveau.
fn level_category(kind: LevelKind) -> Option<&'static str> {
    match kind {
        LevelKind::Cellar => Some("cellars"),
        LevelKind::Basement => Some("basements"),
        _ => None,
    }
}

/// Liste de chaînes d'un paramètre de la règle.
fn list(r: &Resolved<'_>, name: &str) -> Vec<String> {
    r.version
        .parameters
        .get(name)
        .and_then(|p| p.value.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

/// Aire d'une région de plusieurs morceaux (une pièce coupée en deux par une trémie).
fn area(r: &Region) -> f64 {
    plancraft_geom::slabs::area(r)
}

/// Région d'un seul polygone.
fn region(poly: &[[f64; 2]]) -> Region {
    if poly.len() < 3 {
        Vec::new()
    } else {
        vec![poly.to_vec()]
    }
}

/// Ouvrages du niveau à déduire, par motif : emprise des escaliers et trémies d'escalier, gaines
/// et conduits, autres trémies (vides : pas de plancher).
fn works(p: &Project, level: &Level) -> Vec<(&'static str, Option<&'static str>, Region)> {
    let mut stairs: Vec<Region> = level
        .slab_openings
        .iter()
        .filter(|o| o.usage == SlabOpeningUsage::Stairs)
        .map(|o| region(&o.polygon))
        .collect();
    for s in &level.stairs {
        if let Ok(c) = crate::stair::compute(p, level, s) {
            stairs.push(region(&c.layout.footprint));
        }
    }
    let ducts: Vec<Region> = level
        .slab_openings
        .iter()
        .filter(|o| matches!(o.usage, SlabOpeningUsage::Shaft | SlabOpeningUsage::Flue))
        .map(|o| region(&o.polygon))
        .collect();
    let voids: Vec<Region> = level
        .slab_openings
        .iter()
        .filter(|o| o.usage == SlabOpeningUsage::Void)
        .map(|o| region(&o.polygon))
        .collect();
    vec![
        (
            "reason.stairs",
            Some("steps_and_stairwells"),
            union(&stairs),
        ),
        ("reason.ducts", Some("ducts"), union(&ducts)),
        ("reason.slab_opening", None, union(&voids)),
    ]
}

/// Rapport des surfaces du projet `p` (déjà réduit à la phase) avec le référentiel `refs`.
pub fn report_with(
    p: &Project,
    refs: &Referential,
    level_id: Option<ProjectId>,
    phase: ReportPhase,
) -> ReportOutput {
    let date = p.reference_date();
    let mut warnings = Vec::new();
    let rule = match refs.find(&p.locale.jurisdiction, "surface", "habitable", date) {
        Ok(r) => Some(r),
        Err(_) => {
            warnings.push(ReportWarning {
                code: "rule_missing_for_country".into(),
                rule_id: None,
                room_id: None,
            });
            None
        }
    };
    if let Some(w) = rule.as_ref().and_then(|r| r.warning()) {
        warnings.push(ReportWarning {
            code: w.code,
            rule_id: Some(w.rule_id),
            room_id: None,
        });
    }
    let threshold = rule.as_ref().and_then(|r| r.number("min_height"));
    let excluded = rule
        .as_ref()
        .map(|r| list(r, "excluded"))
        .unwrap_or_default();
    let deductions = rule
        .as_ref()
        .map(|r| list(r, "deductions"))
        .unwrap_or_default();
    let mut totals = Totals::default();
    let mut levels = Vec::new();
    for level in p
        .levels
        .iter()
        .filter(|l| level_id.is_none_or(|id| id == l.id))
    {
        let flat = clear_height(level, &p.levels);
        let works = works(p, level);
        let mut lt = Totals::default();
        let mut rooms = Vec::new();
        for room in &level.rooms {
            let floor = area(&room.polygon);
            let not_closed = room.state == RoomState::NotClosed;
            let height_assumed = rule.is_some() && room.ceiling.is_none();
            let mut exclusions = Vec::new();
            let habitable = rule.as_ref().map(|_| {
                // Usage ou niveau exclus en entier (REQ-05).
                let whole = room
                    .usage
                    .and_then(use_category)
                    .filter(|c| excluded.iter().any(|e| e == c))
                    .map(|c| ("reason.excluded_use", c))
                    .or_else(|| {
                        level_category(level.kind)
                            .filter(|c| excluded.iter().any(|e| e == c))
                            .map(|c| ("reason.excluded_level", c))
                    });
                if let Some((key, c)) = whole {
                    exclusions.push(Exclusion {
                        reason_key: key.into(),
                        category: Some(c.into()),
                        area_mm2: floor,
                    });
                    return 0.0;
                }
                // Ouvrages déduits (REQ-04), puis parties sous le seuil (REQ-03).
                let mut rest = room.polygon.clone();
                for (key, cat, zone) in &works {
                    if cat.is_some_and(|c| !deductions.iter().any(|d| d == c)) {
                        continue;
                    }
                    let kept = difference(&rest, zone);
                    let a = area(&rest) - area(&kept);
                    if a > 1.0 {
                        exclusions.push(Exclusion {
                            reason_key: (*key).into(),
                            category: cat.map(str::to_owned),
                            area_mm2: a,
                        });
                        rest = kept;
                    }
                }
                if let Some(t) = threshold {
                    let low = crate::ceiling::below_with_drops(
                        level,
                        &rest,
                        room.ceiling.as_ref(),
                        flat,
                        t,
                    );
                    let a = area(&low);
                    if a > 1.0 {
                        exclusions.push(Exclusion {
                            reason_key: "reason.height_below_min".into(),
                            category: None,
                            area_mm2: a,
                        });
                        rest = difference(&rest, &low);
                    }
                }
                area(&rest)
            });
            if height_assumed {
                warnings.push(ReportWarning {
                    code: "height_assumed".into(),
                    rule_id: None,
                    room_id: Some(room.id),
                });
            }
            if not_closed {
                warnings.push(ReportWarning {
                    code: "room_not_closed".into(),
                    rule_id: None,
                    room_id: Some(room.id),
                });
            }
            let r = RoomSurface {
                room_id: room.id,
                name: room.name.clone(),
                floor_mm2: floor,
                habitable_mm2: habitable,
                exclusions,
                height_assumed,
                not_closed,
            };
            if !not_closed {
                lt.add(&r);
            }
            rooms.push(r);
        }
        totals.floor_mm2 += lt.floor_mm2;
        if let Some(h) = lt.habitable_mm2 {
            *totals.habitable_mm2.get_or_insert(0.0) += h;
        }
        if rule.is_some() && lt.habitable_mm2.is_none() {
            lt.habitable_mm2 = Some(0.0);
        }
        levels.push(LevelSurface {
            level_id: level.id,
            name: level.name.clone(),
            rooms,
            totals: lt,
        });
    }
    if rule.is_some() && totals.habitable_mm2.is_none() {
        totals.habitable_mm2 = Some(0.0);
    }
    ReportOutput {
        rule: rule.map(|r| ReportRule {
            id: r.rule.id.clone(),
            country: r.rule.country.clone(),
            verified: r.warning().is_none(),
        }),
        phase,
        levels,
        totals,
        warnings,
    }
}

/// Rapport des surfaces du projet pour une phase, avec le référentiel embarqué.
pub fn report(p: &Project, level_id: Option<ProjectId>, phase: ReportPhase) -> ReportOutput {
    let shown = crate::phase::visible_project(p, Some(phase.view()));
    report_with(&shown, Referential::builtin(), level_id, phase)
}

pub struct SurfaceReport;
impl CommandInfo for SurfaceReport {
    type Input = ReportInput;
    type Output = ReportOutput;
    const NAME: &'static str = "surface.report";
    const SUMMARY_KEY: &'static str = "surface-report-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

impl Query<Workspace> for SurfaceReport {
    fn run(&self, input: ReportInput, ws: &Workspace) -> Result<ReportOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        if let Some(id) = input.level_id {
            if !p.levels.iter().any(|l| l.id == id) {
                return Err(CommandError::new("level_not_found")
                    .param("level_id", id.to_string())
                    .at("/level_id"));
            }
        }
        Ok(report(p, input.level_id, input.phase))
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(SurfaceReport)
}
