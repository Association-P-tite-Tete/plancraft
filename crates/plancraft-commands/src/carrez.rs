//! Surface privative (loi Carrez) par lot (S05.6) : `carrez.report`.
//!
//! Règle `<pays>.surface.carrez` du référentiel (INV-7) : planchers des locaux clos et couverts du
//! lot (contours des pièces au nu intérieur des murs et cloisons, S05.1 : murs, cloisons et
//! embrasures de portes et fenêtres sont donc déjà hors du contour), moins les ouvrages listés par
//! la règle (escaliers et trémies d'escalier, gaines) et les parties de hauteur sous le seuil ;
//! pièces d'usage exclu (caves, garages) comptées pour zéro ; lot sous la surface minimale exclu
//! en entier. Seuls les lots de nature logement ou local professionnel sont concernés. Lecture
//! seule ; l'attestation PDF (`carrez.certificate`) est dans `plancraft-render`.

use plancraft_geom::slabs::difference;
use plancraft_model::{clear_height, LotKind, Project, ProjectId, RoomState, ViewPhase};
use plancraft_rules::{Referential, Resolved};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::project::Workspace;
use crate::surface::{area, list, use_category, works, ReportPhase};
use crate::{CommandError, CommandInfo, Example, Query, Registry};

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReportInput {
    /// Document visé.
    pub doc: String,
    /// Lots à mesurer ; absent : tous.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lot_ids: Option<Vec<ProjectId>>,
    /// État mesuré : projeté (par défaut) ou existant.
    #[serde(default)]
    pub phase: ReportPhase,
}

/// Règle appliquée.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct RuleRef {
    pub id: String,
    pub verified: bool,
}

/// Surface ôtée d'une pièce, avec son motif.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct Deduction {
    pub reason_key: String,
    pub area_mm2: f64,
}

/// Pièce du lot et sa justification (REQ-07).
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct CarrezRoom {
    pub room_id: ProjectId,
    pub name: String,
    pub level_id: ProjectId,
    pub level_name: String,
    /// Surface au sol du contour.
    pub floor_mm2: f64,
    /// Surface comptée (0 si exclue).
    pub area_mm2: f64,
    /// Surface comptée en m², arrondie au centième.
    pub area_m2: f64,
    pub included: bool,
    /// Motif d'exclusion (`reason.carrez.*`) ; absent pour une pièce comptée.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason_key: Option<String>,
    /// Parties ôtées d'une pièce comptée (hauteur, escalier, gaine).
    pub deductions: Vec<Deduction>,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct CarrezLot {
    pub lot_id: ProjectId,
    pub number: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub kind: LotKind,
    /// Lot de nature logement ou local professionnel (REQ-12).
    pub concerned: bool,
    /// Motif d'un lot non compté : `reason.carrez.not_concerned`, `reason.carrez.small_lot`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason_key: Option<String>,
    /// Somme des pièces comptées, avant le seuil des petits lots.
    pub measured_mm2: f64,
    /// Surface Carrez du lot (0 pour un lot exclu).
    pub total_mm2: f64,
    /// Surface Carrez en m², deux décimales (REQ-08).
    pub total_m2: f64,
    pub rooms: Vec<CarrezRoom>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Warning {
    /// `rule_unverified`, `height_assumed`, `room_not_closed`.
    pub code: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub room_id: Option<ProjectId>,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct ReportOutput {
    pub rule: RuleRef,
    pub phase: ReportPhase,
    pub lots: Vec<CarrezLot>,
    pub warnings: Vec<Warning>,
}

pub struct CarrezReport;
impl CommandInfo for CarrezReport {
    type Input = ReportInput;
    type Output = ReportOutput;
    const NAME: &'static str = "carrez.report";
    const SUMMARY_KEY: &'static str = "carrez-report-summary";
    const ERRORS: &'static [&'static str] =
        &["doc_not_found", "lot_not_found", "rule_missing_for_country"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1"}"#,
        output: r#"{"rule": {"id": "fr.surface.carrez", "verified": true}, "phase": "projected", "lots": [], "warnings": []}"#,
    }];
}

/// Arrondi au centième de m² d'une surface en mm².
pub fn m2(mm2: f64) -> f64 {
    (mm2 / 1e4).round() / 100.0
}

/// Lot concerné par la surface privative.
pub fn concerned(kind: LotKind) -> bool {
    matches!(kind, LotKind::Dwelling | LotKind::Professional)
}

/// Règle de surface privative de la juridiction du projet.
pub fn rule<'a>(p: &Project, refs: &'a Referential) -> Result<Resolved<'a>, CommandError> {
    refs.find(
        &p.locale.jurisdiction,
        "surface",
        "carrez",
        p.reference_date(),
    )
    .map_err(|e| {
        let mut err = CommandError::new(e.code);
        for (k, v) in e.params {
            err = err.param(&k, v);
        }
        err
    })
}

/// Rapport Carrez du projet avec un référentiel donné.
pub fn report_with(
    p: &Project,
    refs: &Referential,
    lot_ids: Option<&[ProjectId]>,
    phase: ReportPhase,
) -> Result<ReportOutput, CommandError> {
    for id in lot_ids.unwrap_or_default() {
        if !p.lots.iter().any(|l| l.id == *id) {
            return Err(crate::lot::lot_not_found(*id).at("/lot_ids"));
        }
    }
    let view = match phase {
        ReportPhase::Existing => ViewPhase::Existing,
        ReportPhase::Projected => ViewPhase::Project,
    };
    let shown = crate::phase::visible_project(p, Some(view));
    let p: &Project = &shown;
    let r = rule(p, refs)?;
    let mut warnings = Vec::new();
    if let Some(w) = r.warning() {
        warnings.push(Warning {
            code: w.code,
            rule_id: Some(w.rule_id),
            room_id: None,
        });
    }
    let threshold = r.number("min_height");
    let min_lot = r.number("min_lot_area").map(|a| a * 1e6);
    let excluded = list(&r, "excluded");
    let deductions = list(&r, "deductions");
    let mut lots = Vec::new();
    for lot in p
        .lots
        .iter()
        .filter(|l| lot_ids.is_none_or(|ids| ids.contains(&l.id)))
    {
        let mut out = CarrezLot {
            lot_id: lot.id,
            number: lot.number.clone(),
            name: lot.name.clone(),
            kind: lot.kind,
            concerned: concerned(lot.kind),
            reason_key: None,
            measured_mm2: 0.0,
            total_mm2: 0.0,
            total_m2: 0.0,
            rooms: Vec::new(),
        };
        if !out.concerned {
            out.reason_key = Some("reason.carrez.not_concerned".into());
            lots.push(out);
            continue;
        }
        for level in &p.levels {
            let flat = clear_height(level, &p.levels);
            let level_works = works(p, level);
            for room in level.rooms.iter().filter(|r| r.lot_id == Some(lot.id)) {
                let floor = area(&room.polygon);
                let mut cr = CarrezRoom {
                    room_id: room.id,
                    name: room.name.clone(),
                    level_id: level.id,
                    level_name: level.name.clone(),
                    floor_mm2: floor,
                    area_mm2: 0.0,
                    area_m2: 0.0,
                    included: false,
                    reason_key: None,
                    deductions: Vec::new(),
                };
                if room.state == RoomState::NotClosed {
                    cr.reason_key = Some("reason.carrez.not_closed".into());
                    warnings.push(Warning {
                        code: "room_not_closed".into(),
                        rule_id: None,
                        room_id: Some(room.id),
                    });
                    out.rooms.push(cr);
                    continue;
                }
                // Nature exclue par la règle (REQ-05).
                if room
                    .usage
                    .and_then(use_category)
                    .is_some_and(|c| excluded.iter().any(|e| e == c))
                {
                    cr.reason_key = Some("reason.carrez.excluded_use".into());
                    out.rooms.push(cr);
                    continue;
                }
                // Ouvrages déduits (REQ-03), puis parties sous le seuil de hauteur (REQ-04).
                let mut rest = room.polygon.clone();
                for (key, cat, zone) in &level_works {
                    if cat.is_some_and(|c| !deductions.iter().any(|d| d == c)) {
                        continue;
                    }
                    let kept = difference(&rest, zone);
                    let a = area(&rest) - area(&kept);
                    if a > 1.0 {
                        cr.deductions.push(Deduction {
                            reason_key: (*key).into(),
                            area_mm2: a,
                        });
                        rest = kept;
                    }
                }
                if let Some(t) = threshold {
                    if room.ceiling.is_none() {
                        warnings.push(Warning {
                            code: "height_assumed".into(),
                            rule_id: None,
                            room_id: Some(room.id),
                        });
                    }
                    let low = plancraft_geom::ceiling::below(&rest, room.ceiling.as_ref(), flat, t);
                    let a = area(&low);
                    if a > 1.0 {
                        cr.deductions.push(Deduction {
                            reason_key: "reason.height_below_min".into(),
                            area_mm2: a,
                        });
                        rest = difference(&rest, &low);
                    }
                }
                cr.area_mm2 = area(&rest);
                cr.area_m2 = m2(cr.area_mm2);
                cr.included = cr.area_mm2 > 0.0;
                if !cr.included {
                    cr.reason_key = Some("reason.height_below_min".into());
                }
                out.measured_mm2 += cr.area_mm2;
                out.rooms.push(cr);
            }
        }
        // Lot sous la surface minimale : exclu en entier (REQ-06).
        if min_lot.is_some_and(|m| out.measured_mm2 < m) {
            out.reason_key = Some("reason.carrez.small_lot".into());
        } else {
            out.total_mm2 = out.measured_mm2;
            out.total_m2 = m2(out.total_mm2);
        }
        lots.push(out);
    }
    Ok(ReportOutput {
        rule: RuleRef {
            id: r.rule.id.clone(),
            verified: r.warning().is_none(),
        },
        phase,
        lots,
        warnings,
    })
}

impl Query<Workspace> for CarrezReport {
    fn run(&self, input: ReportInput, ws: &Workspace) -> Result<ReportOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        report_with(p, ws.referential(), input.lot_ids.as_deref(), input.phase)
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(CarrezReport)
}
