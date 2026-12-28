//! Surface de plancher et emprise au sol des formulaires de déclaration préalable et de permis
//! (S05.7) : `planning_area.report`.
//!
//! Surface de plancher : par niveau, la surface close et couverte au nu intérieur des façades
//! (les cloisons et murs intérieurs ne sont pas déduits), moins les déductions listées par la règle
//! `<pays>.surface.floor_area` : trémies d'escalier, parties de hauteur sous le seuil,
//! stationnement. Emprise au sol : projection verticale de la construction, murs compris, union
//! des niveaux (règle `<pays>.surface.footprint`). Existant, créé, supprimé et total viennent des
//! phases (S16.2) : état des lieux et état projeté. Rien n'est arrondi : mm². Lecture seule.

use std::collections::BTreeMap;

use plancraft_geom::rooms::Region;
use plancraft_geom::slabs::area as region_area;
use plancraft_geom::slabs::{difference, union};
use plancraft_model::{
    clear_height, Level, Project, ProjectId, RoomState, RoomUsage, SlabOpeningUsage, ViewPhase,
    Wall,
};
use plancraft_rules::{Referential, Resolved};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::project::Workspace;
use crate::surface::ReportWarning;
use crate::{CommandError, CommandInfo, Query, Registry};

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReportInput {
    /// Document visé.
    pub doc: String,
}

/// Surfaces du tableau du formulaire, en mm² : existant avant travaux, créé, supprimé, total
/// après travaux (existant + créé − supprimé).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, JsonSchema)]
pub struct Breakdown {
    pub existing: f64,
    pub created: f64,
    pub removed: f64,
    pub total: f64,
}

/// Phase d'une déduction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// Avant travaux.
    Existing,
    /// Après travaux.
    Projected,
}

/// Partie retirée de la surface de plancher, avec son motif (REQ-02, REQ-06).
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Deduction {
    /// `reason.stair_voids`, `reason.slab_opening`, `reason.height_below_min`, `reason.parking`.
    pub reason_key: String,
    /// Catégorie de la règle qui la motive (`stair_and_lift_voids`, `low_height`, `parking`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    pub area_mm2: f64,
    pub level_id: ProjectId,
    pub state: State,
}

/// Surface de plancher après travaux par usage des pièces (REQ-05).
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct ByUse {
    /// Usage de la pièce ; absent : pièces sans usage et murs intérieurs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usage: Option<RoomUsage>,
    pub floor_area_mm2: f64,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct ReportOutput {
    /// Règles appliquées (surface de plancher, emprise au sol).
    pub rule_ids: Vec<String>,
    /// Absente sans règle de surface de plancher pour le pays.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub floor_area: Option<Breakdown>,
    /// Absente sans règle d'emprise au sol pour le pays.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub footprint: Option<Breakdown>,
    pub deductions: Vec<Deduction>,
    /// Ventilation de la surface de plancher après travaux, quand des usages sont renseignés.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub by_use: Vec<ByUse>,
    /// `rule_unverified` (avec `rule_id`), `rule_missing_for_country`.
    pub warnings: Vec<ReportWarning>,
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

fn on_boundary(p: [f64; 2], region: &Region) -> bool {
    region.iter().any(|ring| {
        let n = ring.len();
        (0..n).any(|i| segment_distance(p, ring[i], ring[(i + 1) % n]) < 1.0)
    })
}

fn polygon(poly: &[[f64; 2]]) -> Region {
    if poly.len() < 3 {
        Vec::new()
    } else {
        vec![poly.to_vec()]
    }
}

/// Emprise au sol du projet : union, sur les niveaux, des murs et des pièces fermées
/// (projection verticale) ; partagée avec le plan de masse (S20.3).
pub fn footprint(p: &Project) -> Region {
    let all: Vec<Region> = p.levels.iter().map(|l| level_regions(p, l).0).collect();
    union(&all)
}

/// Contours d'un niveau : emprise (murs et pièces fermées) et surface au nu intérieur des
/// façades (emprise moins les murs qui touchent son bord).
fn level_regions(p: &Project, level: &Level) -> (Region, Region) {
    // Murs pleins : les baies ne coupent pas la façade.
    let walls: Vec<Wall> = level
        .walls
        .iter()
        .map(|w| Wall {
            openings: Vec::new(),
            niches: Vec::new(),
            contact: Default::default(),
            photos: Vec::new(),
            ..w.clone()
        })
        .collect();
    let geom = plancraft_geom::level_walls_typed(&walls, &p.wall_types);
    let mut parts: Vec<Region> = geom.pieces.iter().flatten().map(|pc| polygon(pc)).collect();
    parts.extend(
        level
            .rooms
            .iter()
            .filter(|r| r.state == RoomState::Closed)
            .map(|r| r.polygon.clone()),
    );
    let fill = union(&parts);
    let facades: Vec<Region> = geom
        .pieces
        .iter()
        .filter(|pieces| pieces.iter().flatten().any(|pt| on_boundary(*pt, &fill)))
        .flatten()
        .map(|pc| polygon(pc))
        .collect();
    let inside = difference(&fill, &union(&facades));
    (fill, inside)
}

/// Surface de plancher nette d'un niveau, après déductions ; déductions relevées.
fn level_floor(
    p: &Project,
    level: &Level,
    rule: &Resolved<'_>,
    state: State,
    out: &mut Vec<Deduction>,
) -> Region {
    let deductions = list(rule, "deductions");
    let has = |c: &str| deductions.iter().any(|d| d == c);
    let (_, mut rest) = level_regions(p, level);
    let mut cut = |rest: &mut Region, zone: &Region, key: &str, cat: Option<&str>| {
        if zone.is_empty() {
            return;
        }
        let kept = difference(rest, zone);
        let a = region_area(rest) - region_area(&kept);
        if a > 1.0 {
            out.push(Deduction {
                reason_key: key.into(),
                category: cat.map(str::to_owned),
                area_mm2: a,
                level_id: level.id,
                state,
            });
            *rest = kept;
        }
    };
    // Trémies : d'escalier si la règle les déduit ; un vide n'a pas de plancher.
    if has("stair_and_lift_voids") {
        let z: Vec<Region> = level
            .slab_openings
            .iter()
            .filter(|o| o.usage == SlabOpeningUsage::Stairs)
            .map(|o| polygon(&o.polygon))
            .collect();
        cut(
            &mut rest,
            &union(&z),
            "reason.stair_voids",
            Some("stair_and_lift_voids"),
        );
    }
    let z: Vec<Region> = level
        .slab_openings
        .iter()
        .filter(|o| o.usage == SlabOpeningUsage::Void)
        .map(|o| polygon(&o.polygon))
        .collect();
    cut(&mut rest, &union(&z), "reason.slab_opening", None);
    // Hauteur sous le seuil, seuil compris si la règle le dit (REQ-02).
    if has("low_height") {
        if let Some(t) = rule.number("min_height") {
            let inclusive = rule
                .version
                .parameters
                .get("threshold_inclusive")
                .and_then(|p| p.value.as_bool())
                .unwrap_or(false);
            let t = if inclusive { t + 1e-6 } else { t };
            let flat = clear_height(level, &p.levels);
            let mut zones: Vec<Region> = level
                .rooms
                .iter()
                .filter(|r| r.state == RoomState::Closed)
                .map(|r| {
                    crate::ceiling::below_with_drops(level, &r.polygon, r.ceiling.as_ref(), flat, t)
                })
                .collect();
            // Niveau entier trop bas : murs intérieurs compris.
            if flat < t {
                zones.push(rest.clone());
            }
            cut(
                &mut rest,
                &union(&zones),
                "reason.height_below_min",
                Some("low_height"),
            );
        }
    }
    // Stationnement : garages (REQ-02).
    if has("parking") {
        let z: Vec<Region> = level
            .rooms
            .iter()
            .filter(|r| r.state == RoomState::Closed && r.usage == Some(RoomUsage::Garage))
            .map(|r| r.polygon.clone())
            .collect();
        cut(&mut rest, &union(&z), "reason.parking", Some("parking"));
    }
    rest
}

fn breakdown(before: &[(ProjectId, Region)], after: &[(ProjectId, Region)]) -> Breakdown {
    let get = |v: &[(ProjectId, Region)], id: ProjectId| {
        v.iter()
            .find(|(l, _)| *l == id)
            .map(|(_, r)| r.clone())
            .unwrap_or_default()
    };
    let mut b = Breakdown::default();
    let ids: Vec<ProjectId> =
        before
            .iter()
            .chain(after)
            .map(|(id, _)| *id)
            .fold(Vec::new(), |mut acc, id| {
                if !acc.contains(&id) {
                    acc.push(id);
                }
                acc
            });
    for id in ids {
        let (x, y) = (get(before, id), get(after, id));
        b.existing += region_area(&x);
        b.total += region_area(&y);
        b.created += region_area(&difference(&y, &x));
        b.removed += region_area(&difference(&x, &y));
    }
    b
}

/// Rapport du projet `p` avec le référentiel `refs`.
pub fn report_with(p: &Project, refs: &Referential) -> ReportOutput {
    let date = p.reference_date();
    let mut warnings = Vec::new();
    let mut rule_ids = Vec::new();
    let mut find = |name: &str| match refs.find(&p.locale.jurisdiction, "surface", name, date) {
        Ok(r) => {
            rule_ids.push(r.rule.id.clone());
            if let Some(w) = r.warning() {
                warnings.push(ReportWarning {
                    code: w.code,
                    rule_id: Some(w.rule_id),
                    room_id: None,
                });
            }
            Some(r)
        }
        Err(_) => {
            warnings.push(ReportWarning {
                code: "rule_missing_for_country".into(),
                rule_id: Some(format!("{}.surface.{name}", p.country.to_lowercase())),
                room_id: None,
            });
            None
        }
    };
    let floor_rule = find("floor_area");
    let footprint_rule = find("footprint");
    let existing = crate::phase::visible_project(p, Some(ViewPhase::Existing));
    let projected = crate::phase::visible_project(p, Some(ViewPhase::Project));
    let mut deductions = Vec::new();
    let mut by_use = Vec::new();
    let floor_area = floor_rule.as_ref().map(|rule| {
        let net = |q: &Project, state: State, out: &mut Vec<Deduction>| {
            q.levels
                .iter()
                .map(|l| (l.id, level_floor(q, l, rule, state, out)))
                .collect::<Vec<_>>()
        };
        let before = net(&existing, State::Existing, &mut deductions);
        let after = net(&projected, State::Projected, &mut deductions);
        // Ventilation par usage des pièces, après travaux (REQ-05).
        if projected
            .levels
            .iter()
            .flat_map(|l| &l.rooms)
            .any(|r| r.usage.is_some())
        {
            let mut acc: BTreeMap<Option<String>, (Option<RoomUsage>, f64)> = BTreeMap::new();
            for (level, (_, rest)) in projected.levels.iter().zip(&after) {
                let mut left = rest.clone();
                for room in level.rooms.iter().filter(|r| r.state == RoomState::Closed) {
                    let kept = difference(&left, &room.polygon);
                    let a = region_area(&left) - region_area(&kept);
                    left = kept;
                    let key = room.usage.map(|u| format!("{u:?}"));
                    acc.entry(key).or_insert((room.usage, 0.0)).1 += a;
                }
                acc.entry(None).or_insert((None, 0.0)).1 += region_area(&left);
            }
            by_use = acc
                .into_values()
                .filter(|(_, a)| *a > 1.0)
                .map(|(usage, a)| ByUse {
                    usage,
                    floor_area_mm2: a,
                })
                .collect();
        }
        breakdown(&before, &after)
    });
    let footprint = footprint_rule.as_ref().map(|_| {
        let fill = |q: &Project| {
            let all: Vec<Region> = q.levels.iter().map(|l| level_regions(q, l).0).collect();
            vec![(ProjectId::nil(), union(&all))]
        };
        breakdown(&fill(&existing), &fill(&projected))
    });
    ReportOutput {
        rule_ids,
        floor_area,
        footprint,
        deductions,
        by_use,
        warnings,
    }
}

pub struct PlanningAreaReport;
impl CommandInfo for PlanningAreaReport {
    type Input = ReportInput;
    type Output = ReportOutput;
    const NAME: &'static str = "planning_area.report";
    const SUMMARY_KEY: &'static str = "planning-area-report-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}

impl Query<Workspace> for PlanningAreaReport {
    fn run(&self, input: ReportInput, ws: &Workspace) -> Result<ReportOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        Ok(report_with(p, Referential::builtin()))
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(PlanningAreaReport)
}
