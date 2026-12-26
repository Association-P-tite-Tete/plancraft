//! Contrôle de ventilation par pièce (S19.2) : `ventilation.check`, `opening.set_air_transfer`,
//! `ventilation.restore`.
//!
//! Le contrôle lit les équipements de S19.1 (bouches d'extraction et entrées d'air, rattachées à
//! la pièce où elles sont posées), les usages des pièces et les règles du domaine `ventilation`
//! du référentiel (S18.10) :
//!
//! - pièce humide (cuisine, salle de bains ou d'eau, WC) sans bouche d'extraction
//!   (`extract_missing`) et pièce principale (séjour, salle à manger, chambre, bureau) sans
//!   entrée d'air (`air_inlet_missing`), d'après `fr.ventilation.principles` ;
//! - débit des bouches de la pièce comparé au débit extrait exigé selon le nombre de pièces
//!   principales du logement (`extract_rate` ; `extract_rate_unknown` quand une bouche n'a pas
//!   de débit), d'après `fr.ventilation.extract_rates` : la première salle de bains ou d'eau prend
//!   la valeur `bathroom_*`, les suivantes `other_wet_room_*` ; les WC sont « multiples » à partir
//!   du nombre de WC de la règle ;
//! - porte intérieure entre une pièce principale ou humide et une autre pièce sans passage de
//!   transit (détalonnage ou grille, `air_transfer_missing`) ; une ouverture libre laisse passer
//!   l'air, une porte vers un garage, une cave, des combles ou une véranda doit rester étanche.
//!
//! Le logement est le lot donné (`lot_id`), sinon tout le projet. Les débits ne sont contrôlés
//! que pour une juridiction dont le pack donne la règle.

use std::collections::BTreeMap;

use plancraft_geom::WallFrame;
use plancraft_model::{
    AirTransfer, HvacKind, OpeningKind, Project, ProjectId, Room, RoomUsage, Ventilation, WallSide,
};
use plancraft_rules::{Referential, Resolved, RuleWarning};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::file::Nothing;
use crate::project::Workspace;
use crate::thermal::{lining_depth, room_at};
use crate::wall::invalid;
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

/// Recul au-delà de la face (et du doublage) pour trouver la pièce voisine d'une porte, en mm.
const PROBE: f64 = 50.0;

/// Pièce principale au sens de l'aération (entrée d'air).
pub fn is_main(u: Option<RoomUsage>) -> bool {
    matches!(
        u,
        Some(RoomUsage::Living | RoomUsage::Dining | RoomUsage::Bedroom | RoomUsage::Office)
    )
}

/// Pièce de service qui doit avoir une sortie d'air.
pub fn is_wet(u: Option<RoomUsage>) -> bool {
    matches!(
        u,
        Some(RoomUsage::Kitchen | RoomUsage::Bathroom | RoomUsage::ShowerRoom | RoomUsage::Wc)
    )
}

/// Une porte à vantail : ni fenêtre, ni ouverture libre (S03.6), que l'air traverse toujours.
fn is_door(kind: OpeningKind) -> bool {
    !kind.is_window() && !kind.is_free()
}

/// Local hors du volume habité : sa porte doit rester étanche, elle n'a pas de transit à offrir.
fn is_outside(u: Option<RoomUsage>) -> bool {
    matches!(
        u,
        Some(RoomUsage::Garage | RoomUsage::Cellar | RoomUsage::Attic | RoomUsage::Veranda)
    )
}

fn rule<'a>(p: &Project, refs: &'a Referential, name: &str) -> Option<Resolved<'a>> {
    refs.find(
        &p.locale.jurisdiction,
        "ventilation",
        name,
        p.reference_date(),
    )
    .ok()
}

// --- ventilation.check -----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CheckInput {
    /// Document visé.
    pub doc: String,
    /// Logement contrôlé ; absent : tout le projet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lot_id: Option<ProjectId>,
}

/// Écart d'une pièce.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Finding {
    pub rule_id: String,
    pub room_id: ProjectId,
    /// `extract_missing`, `air_inlet_missing`, `extract_rate`, `extract_rate_unknown`,
    /// `air_transfer_missing`.
    pub key: String,
    /// Valeur trouvée : nombre de bouches ou d'entrées d'air, débit en m³/h ; absente quand une
    /// bouche n'a pas de débit.
    pub found: Option<f64>,
    /// Valeur exigée (nombre minimal, débit en m³/h).
    pub required: f64,
    /// Porte sans passage de transit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opening_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CheckOutput {
    /// Règles appliquées.
    pub rule_ids: Vec<String>,
    pub findings: Vec<Finding>,
    /// `rule_unverified` pour chaque règle non vérifiée appliquée.
    pub warnings: Vec<RuleWarning>,
    /// Nombre de pièces principales du logement.
    pub main_rooms: usize,
}

pub struct VentilationCheck;
impl CommandInfo for VentilationCheck {
    type Input = CheckInput;
    type Output = CheckOutput;
    const NAME: &'static str = "ventilation.check";
    const SUMMARY_KEY: &'static str = "ventilation-check-summary";
    const EXAMPLES: &'static [crate::Example] = &[crate::Example {
        input: r#"{"doc": "doc-1"}"#,
        output: r#"{"rule_ids": ["fr.ventilation.principles", "fr.ventilation.extract_rates"], "findings": [], "warnings": [], "main_rooms": 0}"#,
    }];
    const ERRORS: &'static [&'static str] = &["doc_not_found", "lot_not_found"];
}

struct RoomVents {
    inlets: usize,
    extracts: usize,
    /// Somme des débits des bouches ; `None` si une bouche n'a pas de débit.
    rate: Option<f64>,
}

/// Bouches et entrées d'air de chaque pièce.
fn vents(p: &Project) -> BTreeMap<ProjectId, RoomVents> {
    let mut out: BTreeMap<ProjectId, RoomVents> = BTreeMap::new();
    for level in &p.levels {
        for e in &level.hvac {
            if !matches!(e.kind, HvacKind::ExtractVent | HvacKind::AirInlet) {
                continue;
            }
            let Some(room) = crate::hvac::room_of(level, &p.wall_types, e) else {
                continue;
            };
            let v = out.entry(room).or_insert(RoomVents {
                inlets: 0,
                extracts: 0,
                rate: Some(0.0),
            });
            if e.kind == HvacKind::AirInlet {
                v.inlets += 1;
            } else {
                v.extracts += 1;
                v.rate = match (v.rate, e.airflow_m3h) {
                    (Some(a), Some(b)) => Some(a + b),
                    _ => None,
                };
            }
        }
    }
    out
}

/// Suffixe d'un paramètre de débit pour `n` pièces principales (1 à 5 et plus).
fn suffix(n: usize) -> String {
    match n.clamp(1, 5) {
        5 => "5_plus".into(),
        k => k.to_string(),
    }
}

fn push_warning(w: &mut Vec<RuleWarning>, r: &Resolved<'_>) {
    if let Some(x) = r.warning() {
        if !w.contains(&x) {
            w.push(x);
        }
    }
}

/// Contrôle de ventilation du logement `lot` (tout le projet sans lot), dans son état projeté : une
/// porte démolie ne compte pas (E16), ni la pièce d'une extension démolie ou effacée.
pub fn check(p: &Project, refs: &Referential, lot: Option<ProjectId>) -> CheckOutput {
    let p = &crate::thermal::projected(p).0;
    let in_lot = |r: &Room| lot.is_none_or(|l| r.lot_id == Some(l));
    let rooms: Vec<&Room> = p
        .levels
        .iter()
        .flat_map(|l| &l.rooms)
        .filter(|r| in_lot(r))
        .collect();
    let main_rooms = rooms.iter().filter(|r| is_main(r.usage)).count();
    let vents = vents(p);
    let none = RoomVents {
        inlets: 0,
        extracts: 0,
        rate: Some(0.0),
    };
    let mut rule_ids = Vec::new();
    let mut findings = Vec::new();
    let mut warnings = Vec::new();
    let finding = |r: &Resolved<'_>, room: ProjectId, key: &str, found, required| Finding {
        rule_id: r.rule.id.clone(),
        room_id: room,
        key: key.into(),
        found,
        required,
        opening_id: None,
    };

    if let Some(r) = rule(p, refs, "principles") {
        rule_ids.push(r.rule.id.clone());
        push_warning(&mut warnings, &r);
        for room in &rooms {
            let v = vents.get(&room.id).unwrap_or(&none);
            if is_wet(room.usage) && v.extracts == 0 {
                findings.push(finding(&r, room.id, "extract_missing", Some(0.0), 1.0));
            }
            if is_main(room.usage) && v.inlets == 0 {
                findings.push(finding(&r, room.id, "air_inlet_missing", Some(0.0), 1.0));
            }
        }
        transfers(p, &r, lot, &mut findings);
    }

    if let Some(r) = rule(p, refs, "extract_rates") {
        rule_ids.push(r.rule.id.clone());
        push_warning(&mut warnings, &r);
        let s = suffix(main_rooms);
        let wcs = rooms
            .iter()
            .filter(|x| x.usage == Some(RoomUsage::Wc))
            .count();
        let multiple_from = rule(p, refs, "principles")
            .and_then(|x| x.number("multiple_wc_from"))
            .unwrap_or(2.0);
        let wc = if wcs as f64 >= multiple_from {
            "wc_multiple"
        } else {
            "wc_single"
        };
        let mut first_bath = true;
        for room in &rooms {
            let name = match room.usage {
                Some(RoomUsage::Kitchen) => "kitchen",
                Some(RoomUsage::Bathroom | RoomUsage::ShowerRoom) => {
                    let n = if first_bath {
                        "bathroom"
                    } else {
                        "other_wet_room"
                    };
                    first_bath = false;
                    n
                }
                Some(RoomUsage::Wc) => wc,
                _ => continue,
            };
            let Some(required) = r.number(&format!("{name}_{s}")) else {
                continue;
            };
            let v = vents.get(&room.id).unwrap_or(&none);
            if v.extracts == 0 {
                continue;
            }
            match v.rate {
                None => findings.push(finding(&r, room.id, "extract_rate_unknown", None, required)),
                Some(found) if found + 1e-9 < required => {
                    findings.push(finding(&r, room.id, "extract_rate", Some(found), required))
                }
                _ => {}
            }
        }
    }

    CheckOutput {
        rule_ids,
        findings,
        warnings,
        main_rooms,
    }
}

/// Portes intérieures sans passage de transit d'air (REQ-05).
fn transfers(p: &Project, r: &Resolved<'_>, lot: Option<ProjectId>, out: &mut Vec<Finding>) {
    for level in &p.levels {
        for w in &level.walls {
            let doors: Vec<_> = w.openings.iter().filter(|o| is_door(o.kind)).collect();
            if doors.is_empty() {
                continue;
            }
            let f = WallFrame::of(w, &p.wall_types);
            for o in doors {
                let t = o.offset + o.width / 2.0;
                let probe = |side: WallSide| {
                    let off = match side {
                        WallSide::Left => f.hi + lining_depth(w, side, t) + PROBE,
                        WallSide::Right => f.lo - lining_depth(w, side, t) - PROBE,
                    };
                    room_at(level, f.at(t, off))
                };
                let (Some(a), Some(b)) = (probe(WallSide::Left), probe(WallSide::Right)) else {
                    continue;
                };
                if lot.is_some_and(|l| a.lot_id != Some(l) && b.lot_id != Some(l)) {
                    continue;
                }
                if is_outside(a.usage) || is_outside(b.usage) {
                    continue;
                }
                let served = |x: &Room| is_wet(x.usage) || is_main(x.usage);
                let room = if is_wet(a.usage) {
                    a
                } else if is_wet(b.usage) {
                    b
                } else if served(a) {
                    a
                } else if served(b) {
                    b
                } else {
                    continue;
                };
                let ok = p
                    .ventilation
                    .doors
                    .get(&o.id)
                    .is_some_and(|x| x.passes_air());
                if !ok {
                    out.push(Finding {
                        rule_id: r.rule.id.clone(),
                        room_id: room.id,
                        key: "air_transfer_missing".into(),
                        found: Some(0.0),
                        required: 1.0,
                        opening_id: Some(o.id),
                    });
                }
            }
        }
    }
}

impl Query<Workspace> for VentilationCheck {
    fn run(&self, input: CheckInput, ws: &Workspace) -> Result<CheckOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        if let Some(l) = input.lot_id {
            if !p.lots.iter().any(|x| x.id == l) {
                return Err(CommandError::new("lot_not_found")
                    .param("lot_id", l.to_string())
                    .at("/lot_id"));
            }
        }
        Ok(check(p, ws.referential(), input.lot_id))
    }
}

// --- ventilation.restore ---------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé.
    pub doc: String,
    /// Données de ventilation du projet, telles quelles.
    pub ventilation: Ventilation,
}

pub struct VentilationRestore;
impl CommandInfo for VentilationRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "ventilation.restore";
    const SUMMARY_KEY: &'static str = "ventilation-restore-summary";
    const EXAMPLES: &'static [crate::Example] = &[crate::Example {
        input: r#"{"doc": "doc-1", "ventilation": {}}"#,
        output: r#"{}"#,
    }];
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}

fn restore(doc: String, before: Ventilation) -> Inverse {
    Inverse::new(
        VentilationRestore::NAME,
        RestoreInput {
            doc,
            ventilation: before,
        },
    )
}

impl Mutation<Workspace> for VentilationRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let before = std::mem::replace(&mut p.ventilation, input.ventilation);
        Ok(Done {
            output: Nothing {},
            inverse: restore(input.doc, before),
        })
    }
}

// --- opening.set_air_transfer ----------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetTransferInput {
    /// Document visé.
    pub doc: String,
    /// Portes visées.
    #[schemars(length(min = 1))]
    pub opening_ids: Vec<ProjectId>,
    /// Détalonnage sous le vantail, en mm ; 0 le retire.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub undercut_mm: Option<f64>,
    /// Grille de transfert.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grille: Option<bool>,
}

pub struct OpeningSetAirTransfer;
impl CommandInfo for OpeningSetAirTransfer {
    type Input = SetTransferInput;
    type Output = Nothing;
    const NAME: &'static str = "opening.set_air_transfer";
    const SUMMARY_KEY: &'static str = "opening-set-air-transfer-summary";
    const EXAMPLES: &'static [crate::Example] = &[crate::Example {
        input: r#"{"doc": "doc-1", "opening_ids": ["01a24f84-4c00-7000-8000-000000000005"], "undercut_mm": 15}"#,
        output: r#"{}"#,
    }];
    const ERRORS: &'static [&'static str] =
        &["doc_not_found", "opening_not_found", "invalid_input"];
}

impl Mutation<Workspace> for OpeningSetAirTransfer {
    fn run(
        &self,
        input: SetTransferInput,
        ws: &mut Workspace,
    ) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        if input.opening_ids.is_empty() {
            return Err(invalid(Self::NAME, "/opening_ids"));
        }
        if input.undercut_mm.is_some_and(|u| !u.is_finite() || u < 0.0) {
            return Err(invalid(Self::NAME, "/undercut_mm"));
        }
        for (i, id) in input.opening_ids.iter().enumerate() {
            let door = p
                .levels
                .iter()
                .flat_map(|l| &l.walls)
                .flat_map(|w| &w.openings)
                .find(|o| o.id == *id);
            match door {
                None => {
                    return Err(CommandError::new("opening_not_found")
                        .param("opening_id", id.to_string())
                        .at(format!("/opening_ids/{i}")))
                }
                Some(o) if !is_door(o.kind) => {
                    return Err(invalid(Self::NAME, &format!("/opening_ids/{i}")))
                }
                Some(_) => {}
            }
        }
        let before = p.ventilation.clone();
        for id in &input.opening_ids {
            let e = p.ventilation.doors.entry(*id).or_default();
            if let Some(u) = input.undercut_mm {
                e.undercut_mm = (u > 0.0).then_some(u);
            }
            if let Some(g) = input.grille {
                e.grille = g;
            }
            if *e == AirTransfer::default() {
                p.ventilation.doors.remove(id);
            }
        }
        Ok(Done {
            output: Nothing {},
            inverse: restore(input.doc, before),
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(OpeningSetAirTransfer)?;
    reg.register_mutation(VentilationRestore)?;
    reg.register_query(VentilationCheck)
}
