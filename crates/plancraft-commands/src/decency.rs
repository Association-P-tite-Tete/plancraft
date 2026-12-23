//! Contrôles de décence et d'habitabilité (S05.4) : `decency.check`.
//!
//! Pour chaque logement (lot d'habitation, ou le projet entier sans lots), le contrôle cherche une
//! pièce principale (séjour, salle à manger, chambre, bureau, ou pièce sans usage) qui atteint les
//! seuils de la règle de décence du pays (`<pays>.decence.main_room`) : surface habitable et
//! hauteur sous plafond, ou volume habitable. Une règle locale (pack d'une région, S23.1) peut
//! durcir les seuils : pour chaque seuil, la valeur la plus stricte de la chaîne de packs est
//! retenue (REQ-03).
//!
//! Mesures, sur la partie habitable de la pièce (contour moins les parties sous le seuil de
//! hauteur de la surface habitable) :
//! - surface : surface habitable de `surface.report` (S05.2) ;
//! - hauteur : la plus basse hauteur sous plafond de cette partie (un rampant ne passe donc que
//!   par le volume) ;
//! - volume : intégrale de la hauteur sous plafond sur cette partie (rampants compris), ramenée à
//!   la surface habitable quand des ouvrages (escalier, trémie) en sont déduits.
//!
//! Critère national seulement : sans règle locale dans les packs, le rapport demande de la vérifier,
//! et il dit toujours que les colocations à baux individuels ne sont pas couvertes.
//!
//! Lecture seule.

use std::collections::BTreeMap;

use plancraft_model::{clear_height, LotKind, Project, ProjectId, RoomUsage, ViewPhase};
use plancraft_rules::{country_of, Referential, Status};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::project::Workspace;
use crate::surface::{report_with, ReportPhase};
use crate::{CommandError, CommandInfo, Example, Query, Registry};

/// Nom de la règle de décence dans le domaine `decence`.
const RULE: &str = "main_room";

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CheckInput {
    /// Document visé.
    pub doc: String,
    /// Un seul lot ; absent : tous les logements.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lot_id: Option<ProjectId>,
    /// État contrôlé : projeté (par défaut) ou existant.
    #[serde(default)]
    pub phase: ReportPhase,
}

/// Critère mesuré sur une pièce (REQ-04).
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct Criterion {
    /// `area` (m²), `ceiling_height` (mm) ou `volume` (m³).
    pub key: String,
    pub unit: String,
    pub measured: f64,
    pub threshold: f64,
    pub ok: bool,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct DecencyRoom {
    pub room_id: ProjectId,
    pub name: String,
    pub criteria: Vec<Criterion>,
    /// Surface et hauteur atteintes, ou volume atteint.
    pub ok: bool,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct Dwelling {
    /// Lot du logement ; absent quand le projet n'est pas divisé.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lot_id: Option<ProjectId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub number: Option<String>,
    /// Une pièce principale au moins atteint les seuils.
    pub ok: bool,
    /// Pièce principale retenue : la plus grande qui atteint les seuils.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub main_room_id: Option<ProjectId>,
    /// Pièces principales candidates, la plus grande d'abord.
    pub rooms: Vec<DecencyRoom>,
}

/// Seuils retenus (les plus stricts de la chaîne de packs).
#[derive(Debug, Clone, Default, Serialize, JsonSchema)]
pub struct Thresholds {
    /// m².
    pub min_area: f64,
    /// mm.
    pub min_ceiling_height: f64,
    /// m³.
    pub min_volume: f64,
}

/// Pack qui a fourni une version de la règle.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct RuleSource {
    pub rule_id: String,
    pub jurisdiction: String,
    pub verified: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Warning {
    /// `rule_unverified`, `rule_missing_for_country`, `profile_not_rental`, `local_rules_to_check`
    /// (aucune règle locale dans les packs), `individual_leases_not_covered` ; par pièce :
    /// `height_assumed` (pas de plafond défini : hauteur du niveau) et `room_not_closed` (pièce
    /// principale possible, ignorée).
    pub code: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub room_id: Option<ProjectId>,
    /// Nom de la pièce.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct CheckOutput {
    pub rule_ids: Vec<String>,
    pub sources: Vec<RuleSource>,
    /// Absents sans règle de décence pour le pays.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thresholds: Option<Thresholds>,
    pub dwellings: Vec<Dwelling>,
    pub warnings: Vec<Warning>,
}

pub struct DecencyCheck;
impl CommandInfo for DecencyCheck {
    type Input = CheckInput;
    type Output = CheckOutput;
    const NAME: &'static str = "decency.check";
    const SUMMARY_KEY: &'static str = "decency-check-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "lot_not_found"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1"}"#,
        output: r#"{"rule_ids": ["fr.decence.main_room", "fr.surface.habitable"], "sources": [{"rule_id": "fr.decence.main_room", "jurisdiction": "FR", "verified": true}], "thresholds": {"min_area": 9.0, "min_ceiling_height": 2200.0, "min_volume": 20.0}, "dwellings": [{"ok": false, "rooms": []}], "warnings": [{"code": "profile_not_rental"}, {"code": "local_rules_to_check"}, {"code": "individual_leases_not_covered"}]}"#,
    }];
}

/// Pièce principale possible : pièce de séjour ou de sommeil, ou pièce sans usage.
pub fn main_room_candidate(usage: Option<RoomUsage>) -> bool {
    matches!(
        usage,
        None | Some(RoomUsage::Living)
            | Some(RoomUsage::Dining)
            | Some(RoomUsage::Bedroom)
            | Some(RoomUsage::Office)
    )
}

/// Seuils inclusifs : marge qui absorbe l'arrondi des contours de pièces (une pièce de 9 m² tournée
/// mesure 8,99998 m²), sous la précision affichée (0,01 m², 0,01 m³, 1 mm).
fn tolerance(unit: &str) -> f64 {
    match unit {
        "mm" => 0.01,
        _ => 0.001,
    }
}

fn warn(out: &mut Vec<Warning>, code: &str, rule_id: Option<String>) {
    let w = Warning {
        code: code.to_owned(),
        rule_id,
        room_id: None,
        name: None,
    };
    if !out.contains(&w) {
        out.push(w);
    }
}

/// Seuils de la règle de décence : pour chaque paramètre, le plus strict (le plus grand) des packs
/// de la chaîne de la juridiction qui ont une version en vigueur à la date (REQ-02, REQ-03).
fn thresholds(
    refs: &Referential,
    jurisdiction: &str,
    date: &str,
) -> (Option<Thresholds>, Vec<RuleSource>) {
    let id = format!("{}.decence.{RULE}", country_of(jurisdiction).to_lowercase());
    let mut sources = Vec::new();
    let mut t: Option<Thresholds> = None;
    for pack in refs.chain(jurisdiction) {
        let Some(rule) = pack.rule(&id) else {
            continue;
        };
        let Some(v) = rule.versions.iter().find(|v| v.valid_on(date)) else {
            continue;
        };
        let num = |k: &str| v.parameters.get(k).and_then(|p| p.value.as_f64());
        let cur = t.get_or_insert_with(Thresholds::default);
        if let Some(a) = num("min_area") {
            cur.min_area = cur.min_area.max(a);
        }
        if let Some(h) = num("min_ceiling_height") {
            cur.min_ceiling_height = cur.min_ceiling_height.max(h);
        }
        if let Some(vol) = num("min_volume") {
            cur.min_volume = cur.min_volume.max(vol);
        }
        sources.push(RuleSource {
            rule_id: rule.id.clone(),
            jurisdiction: pack.jurisdiction().to_owned(),
            verified: v.status != Status::Unverified,
        });
    }
    (t, sources)
}

/// Rapport de décence avec un référentiel donné (tests d'une règle changée, REQ-02).
pub fn check_with(
    p: &Project,
    refs: &Referential,
    lot_id: Option<ProjectId>,
    phase: ReportPhase,
) -> Result<CheckOutput, CommandError> {
    if let Some(id) = lot_id {
        if !p.lots.iter().any(|l| l.id == id) {
            return Err(crate::lot::lot_not_found(id));
        }
    }
    let view = match phase {
        ReportPhase::Existing => ViewPhase::Existing,
        ReportPhase::Projected => ViewPhase::Project,
    };
    let shown = crate::phase::visible_project(p, Some(view));
    let p: &Project = &shown;
    let date = p.reference_date();
    let jurisdiction = p.locale.jurisdiction.as_str();
    let mut warnings = Vec::new();
    let (limits, sources) = thresholds(refs, jurisdiction, date);
    for s in sources.iter().filter(|s| !s.verified) {
        warn(&mut warnings, "rule_unverified", Some(s.rule_id.clone()));
    }
    if p.info.regulatory.profile != Some(plancraft_model::RegulatoryProfile::Rental) {
        warn(&mut warnings, "profile_not_rental", None);
    }
    let mut rule_ids: Vec<String> = Vec::new();
    for s in &sources {
        if !rule_ids.contains(&s.rule_id) {
            rule_ids.push(s.rule_id.clone());
        }
    }
    let Some(limits) = limits else {
        warn(&mut warnings, "rule_missing_for_country", None);
        return Ok(CheckOutput {
            rule_ids,
            sources,
            thresholds: None,
            dwellings: Vec::new(),
            warnings,
        });
    };
    if !sources
        .iter()
        .any(|s| s.jurisdiction != country_of(jurisdiction))
    {
        warn(&mut warnings, "local_rules_to_check", None);
    }
    warn(&mut warnings, "individual_leases_not_covered", None);
    // Surfaces habitables (S05.2) : leurs avertissements de règle passent dans le rapport.
    let surfaces = report_with(p, refs, None, phase);
    for w in surfaces
        .warnings
        .iter()
        .filter(|w| w.code == "rule_unverified" || w.code == "rule_missing_for_country")
    {
        warn(&mut warnings, &w.code, w.rule_id.clone());
    }
    if let Some(r) = &surfaces.rule {
        if !rule_ids.contains(&r.id) {
            rule_ids.push(r.id.clone());
        }
    }
    let habitable: BTreeMap<ProjectId, (f64, bool)> = surfaces
        .levels
        .iter()
        .flat_map(|l| &l.rooms)
        .map(|r| {
            (
                r.room_id,
                (r.habitable_mm2.unwrap_or(r.floor_mm2), r.not_closed),
            )
        })
        .collect();
    let low = refs
        .find(jurisdiction, "surface", "habitable", date)
        .ok()
        .and_then(|r| r.number("min_height"));

    // Mesures de chaque pièce principale possible, par lot.
    let mut by_lot: BTreeMap<Option<ProjectId>, Vec<DecencyRoom>> = BTreeMap::new();
    // Un logement contrôlé : le lot demandé, sinon chaque lot d'habitation, sinon le projet.
    let checked = |lot: Option<ProjectId>| match lot {
        None => p.lots.is_empty(),
        Some(id) => p.lots.iter().any(|l| {
            l.id == id
                && match lot_id {
                    Some(asked) => asked == id,
                    None => l.kind == LotKind::Dwelling,
                }
        }),
    };
    for level in &p.levels {
        let flat = clear_height(level, &p.levels);
        for room in level.rooms.iter().filter(|r| main_room_candidate(r.usage)) {
            let Some(&(area_mm2, not_closed)) = habitable.get(&room.id) else {
                continue;
            };
            if checked(room.lot_id) && (not_closed || room.ceiling.is_none()) {
                let code = if not_closed {
                    "room_not_closed"
                } else {
                    "height_assumed"
                };
                warnings.push(Warning {
                    code: code.to_owned(),
                    rule_id: None,
                    room_id: Some(room.id),
                    name: Some(room.name.clone()),
                });
            }
            if not_closed {
                continue;
            }
            let ceiling = room.ceiling.as_ref();
            let part = match low {
                Some(t) => plancraft_geom::slabs::difference(
                    &room.polygon,
                    &plancraft_geom::ceiling::below(&room.polygon, ceiling, flat, t),
                ),
                None => room.polygon.clone(),
            };
            let part_area = plancraft_geom::slabs::area(&part);
            let (height, volume) = if part_area > 1.0 {
                let h = plancraft_geom::ceiling::height_range(&part, ceiling, flat).0;
                let v = plancraft_geom::ceiling::volume(&part, ceiling, flat);
                (h, v * (area_mm2 / part_area).min(1.0))
            } else {
                (0.0, 0.0)
            };
            let area_m2 = area_mm2 / 1e6;
            let volume_m3 = volume / 1e9;
            let c = |key: &str, unit: &str, measured: f64, threshold: f64| Criterion {
                key: key.to_owned(),
                unit: unit.to_owned(),
                measured,
                threshold,
                ok: measured + tolerance(unit) >= threshold,
            };
            let criteria = vec![
                c("area", "m2", area_m2, limits.min_area),
                c("ceiling_height", "mm", height, limits.min_ceiling_height),
                c("volume", "m3", volume_m3, limits.min_volume),
            ];
            let ok = (criteria[0].ok && criteria[1].ok) || criteria[2].ok;
            by_lot.entry(room.lot_id).or_default().push(DecencyRoom {
                room_id: room.id,
                name: room.name.clone(),
                criteria,
                ok,
            });
        }
    }
    let mut take = |lot: Option<ProjectId>| -> (Vec<DecencyRoom>, bool, Option<ProjectId>) {
        let mut rooms = by_lot.remove(&lot).unwrap_or_default();
        rooms.sort_by(|a, b| b.criteria[0].measured.total_cmp(&a.criteria[0].measured));
        let main = rooms.iter().find(|r| r.ok).map(|r| r.room_id);
        (rooms, main.is_some(), main)
    };
    let mut dwellings = Vec::new();
    if p.lots.is_empty() {
        let (rooms, ok, main_room_id) = take(None);
        dwellings.push(Dwelling {
            lot_id: None,
            number: None,
            ok,
            main_room_id,
            rooms,
        });
    } else {
        for lot in p.lots.iter().filter(|l| match lot_id {
            Some(id) => l.id == id,
            None => l.kind == LotKind::Dwelling,
        }) {
            let (rooms, ok, main_room_id) = take(Some(lot.id));
            dwellings.push(Dwelling {
                lot_id: Some(lot.id),
                number: Some(lot.number.clone()),
                ok,
                main_room_id,
                rooms,
            });
        }
    }
    Ok(CheckOutput {
        rule_ids,
        sources,
        thresholds: Some(limits),
        dwellings,
        warnings,
    })
}

impl Query<Workspace> for DecencyCheck {
    fn run(&self, input: CheckInput, ws: &Workspace) -> Result<CheckOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        check_with(p, ws.referential(), input.lot_id, input.phase)
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(DecencyCheck)
}
