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
//!   de débit), d'après `fr.ventilation.extract_rates` : chaque salle de bains ou de douche prend la
//!   valeur `bathroom_*` ; `other_wet_room_*` ne vaut que pour une salle d'eau dont les appareils
//!   posés ne comptent ni baignoire ni douche ; les WC sont « multiples » à partir du nombre de WC
//!   de la règle, cuvette posée ou suspendue dans une salle d'eau comprise ;
//! - logement d'une pièce principale : une salle de bains sans bouche passe si un WC contigu porte
//!   la sortie commune ;
//! - porte intérieure entre une pièce principale ou humide et une autre pièce sans passage de
//!   transit (détalonnage ou grille, `air_transfer_missing`) ; une ouverture libre laisse passer
//!   l'air, une porte vers un garage, une cave, des combles ou une véranda doit rester étanche.
//!
//! Un logement est le lot donné (`lot_id`), sinon chaque lot de type logement, sinon les pièces hors
//! lot. Ce que le contrôle n'a pas pu lire (usage absent, cuisine introuvable, pièce ouverte, règle
//! absente pour le pays) sort en avertissement : « aucun écart » ne vaut que sans eux.

use std::collections::{BTreeMap, BTreeSet};

use plancraft_geom::WallFrame;
use plancraft_model::{
    AirTransfer, HvacKind, Level, Lot, LotKind, OpeningKind, Project, ProjectId, Room, RoomUsage,
    Ventilation, Wall, WallSide,
};
use plancraft_rules::{Referential, Resolved};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::file::{Nothing, Warning};
use crate::plumbing::FixtureKind;
use crate::project::Workspace;
use crate::thermal::{lining_depth, room_at, warning, SAMPLE_STEP};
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

/// Salle de bains ou d'eau.
fn is_bath(u: Option<RoomUsage>) -> bool {
    matches!(u, Some(RoomUsage::Bathroom | RoomUsage::ShowerRoom))
}

/// Une porte à vantail : ni fenêtre, ni ouverture libre (S03.6), que l'air traverse toujours.
pub fn is_door(kind: OpeningKind) -> bool {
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
    /// Lot contrôlé ; absent : chaque lot de type logement, ou les pièces hors lot s'il n'y en a pas.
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

/// Bilan d'une pièce principale ou de service (S24.20/REQ-10).
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct RoomAirflow {
    pub room_id: ProjectId,
    /// Débit à extraire en m³/h ; absent quand aucune règle n'en exige, ou quand la sortie est
    /// commune avec un WC contigu (comptée au WC).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub required_m3h: Option<f64>,
    /// Somme des débits des bouches posées, en m³/h ; absente quand une bouche n'a pas de débit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provided_m3h: Option<f64>,
    /// Aucun écart relevé dans la pièce.
    pub ok: bool,
    /// Règle du premier écart, sinon celle du débit, sinon celle du principe.
    pub rule_id: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CheckOutput {
    /// Règles appliquées.
    pub rule_ids: Vec<String>,
    pub findings: Vec<Finding>,
    /// Pièces principales et de service, avec leur débit exigé et posé.
    pub rooms: Vec<RoomAirflow>,
    /// `rule_unverified` (règle appliquée non vérifiée), `rule_missing_for_country` ; ce que le
    /// contrôle n'a pas pu lire : `ventilation_usage_undefined` (pièces sans usage),
    /// `ventilation_no_main_room`, `ventilation_no_kitchen`, `ventilation_open_bedroom` (séjour sans
    /// chambre : ouvert sur une chambre, il compterait pour deux pièces),
    /// `ventilation_no_shower` (salle d'eau avec un lavabo, sans baignoire ni douche : débit plus bas),
    /// `ventilation_rooms_without_lot`, `ventilation_no_dwelling` (toutes les pièces sont dans des
    /// lots d'un autre type), `ventilation_room_open` (pièce ouverte, non contrôlée) et
    /// `thermal_room_unclosed` (contrôlée avec son dernier contour).
    pub warnings: Vec<Warning>,
    /// Logements contrôlés.
    pub dwellings: Vec<DwellingOutput>,
}

#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct DwellingOutput {
    /// Lot du logement ; absent pour un projet sans lot de logement.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lot_id: Option<ProjectId>,
    /// Nombre de pièces principales.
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
        output: r#"{"rule_ids": [], "findings": [], "rooms": [], "warnings": [], "dwellings": []}"#,
    }];
    const ERRORS: &'static [&'static str] = &["doc_not_found", "lot_not_found"];
}

struct RoomVents {
    inlets: usize,
    extracts: usize,
    /// Somme des débits des bouches ; `None` si une bouche n'a pas de débit.
    rate: Option<f64>,
}

/// Pièce sans bouche ni entrée d'air.
const NO_VENTS: RoomVents = RoomVents {
    inlets: 0,
    extracts: 0,
    rate: Some(0.0),
};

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
            let v = out.entry(room).or_insert(NO_VENTS);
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

/// Règle appliquée : la note une fois, avec sa mention si elle n'est pas
/// vérifiée.
pub(crate) fn apply(r: &Resolved<'_>, ids: &mut Vec<String>, warnings: &mut Vec<Warning>) {
    if ids.contains(&r.rule.id) {
        return;
    }
    ids.push(r.rule.id.clone());
    if r.warning().is_some_and(|w| w.code == "rule_unverified") {
        warnings.push(warning(
            "rule_unverified",
            &[("rule_id", r.rule.id.clone())],
        ));
    }
}

/// Règle absente du pays du projet : ce qu'elle contrôlerait ne l'est pas.
pub(crate) fn rule_missing(p: &Project, domain: &str, name: &str) -> Warning {
    let id = format!("{}.{domain}.{name}", p.locale.jurisdiction.to_lowercase());
    let mut w = warning("rule_missing_for_country", &[("rule_id", id)]);
    w.message_key = "warning-elec-rule-missing".into();
    w
}

/// Logement contrôlé : un lot, ou les pièces du projet qui ne sont dans aucun lot.
struct Dwelling<'a> {
    lot: Option<&'a Lot>,
    rooms: Vec<&'a Room>,
}

/// Logements à contrôler : le lot demandé ; sinon chaque lot de type logement ; sans lot de ce type,
/// les pièces hors lot en forment un seul.
fn dwellings(p: &Project, lot: Option<ProjectId>) -> Vec<Dwelling<'_>> {
    let of = |id: Option<ProjectId>| -> Vec<&Room> {
        let rooms = p.levels.iter().flat_map(|l| &l.rooms);
        rooms.filter(|r| r.lot_id == id).collect()
    };
    let wanted = |l: &&Lot| match lot {
        Some(id) => l.id == id,
        None => l.kind == LotKind::Dwelling,
    };
    // Un lot créé mais encore vide ne remplace pas les pièces hors lot.
    let mut out: Vec<Dwelling> = p
        .lots
        .iter()
        .filter(wanted)
        .map(|l| Dwelling {
            lot: Some(l),
            rooms: of(Some(l.id)),
        })
        .filter(|d| !d.rooms.is_empty() || lot.is_some())
        .collect();
    let rest = of(None);
    if out.is_empty() && !rest.is_empty() {
        out.push(Dwelling {
            lot: None,
            rooms: rest,
        });
    }
    out
}

/// Nom d'une pièce, avec son niveau quand une autre porte le même.
fn label(p: &Project, room: &Room) -> String {
    let same = |l: &&Level| l.rooms.iter().any(|r| r.id == room.id);
    let all = p.levels.iter().flat_map(|l| &l.rooms);
    match p.levels.iter().find(same) {
        Some(l) if all.filter(|r| r.name == room.name).count() > 1 => {
            format!("{} ({})", room.name, l.name)
        }
        _ => room.name.clone(),
    }
}

fn names<'a>(p: &Project, rooms: impl Iterator<Item = &'a &'a Room>) -> String {
    rooms.map(|r| label(p, r)).collect::<Vec<_>>().join(", ")
}

/// Pièces ouvertes du lot demandé (de tout le projet sans lot) : celle qui n'existe plus dans l'état
/// projeté n'est pas contrôlée, celle qui était déjà ouverte l'est avec son dernier contour.
fn open_rooms(p: &Project, lot: Option<ProjectId>, open: Vec<Warning>) -> Vec<Warning> {
    let mut out = Vec::new();
    for w in open {
        let id = w.params.get("room_id").and_then(|v| v.as_str());
        let mut rooms = p.levels.iter().flat_map(|l| &l.rooms);
        let Some(room) = rooms.find(|r| Some(r.id.to_string().as_str()) == id) else {
            continue;
        };
        if lot.is_some() && room.lot_id != lot {
            continue;
        }
        let code = match w.code.as_str() {
            "thermal_room_open" => "ventilation_room_open",
            other => other,
        };
        let params = [("room_id", room.id.to_string()), ("name", label(p, room))];
        out.push(warning(code, &params));
    }
    out
}

/// Avertissement qui porte sur un logement et ses pièces ; il nomme le lot quand il y en a un.
fn dwelling_warning(d: &Dwelling<'_>, code: &str, rooms: String) -> Warning {
    let lot = d.lot.map_or("none".to_owned(), |l| l.number.clone());
    let mut w = warning(code, &[("lot", lot), ("rooms", rooms)]);
    // Un texte par cas plutôt qu'une variante Fluent : l'interface reçoit les textes sans leurs
    // valeurs et ne saurait pas choisir.
    if d.lot.is_some() {
        w.message_key.push_str("-lot");
    }
    w
}

/// Ce que le contrôle ne peut pas savoir du logement : usages absents, cuisine introuvable, aucune
/// pièce principale, séjour qui sert peut-être aussi de chambre.
fn doubts(p: &Project, d: &Dwelling<'_>, main_rooms: usize, warnings: &mut Vec<Warning>) {
    let mut warn = |code: &str, rooms: String| warnings.push(dwelling_warning(d, code, rooms));
    let has = |u: RoomUsage| d.rooms.iter().any(|r| r.usage == Some(u));
    let unset = names(p, d.rooms.iter().filter(|r| r.usage.is_none()));
    if !unset.is_empty() {
        warn("ventilation_usage_undefined", unset);
    }
    if main_rooms == 0 {
        warn("ventilation_no_main_room", String::new());
    }
    if !has(RoomUsage::Kitchen) {
        warn("ventilation_no_kitchen", String::new());
    }
    if has(RoomUsage::Living) && !has(RoomUsage::Bedroom) {
        let living = d
            .rooms
            .iter()
            .filter(|r| r.usage == Some(RoomUsage::Living));
        warn("ventilation_open_bedroom", names(p, living));
    }
}

/// Appareils sanitaires posés dans chaque pièce.
fn fixtures(p: &Project) -> BTreeMap<ProjectId, Vec<FixtureKind>> {
    let mut out: BTreeMap<ProjectId, Vec<FixtureKind>> = BTreeMap::new();
    for level in &p.levels {
        for o in &level.objects {
            let kind = crate::plumbing::fixture_of(o).map(|f| f.kind);
            if let (Some(kind), Some(room)) = (kind, crate::plumbing::room_of(level, o)) {
                out.entry(room).or_default().push(kind);
            }
        }
    }
    out
}

/// Pièces qui ont un WC : usage WC, ou cuvette posée ou suspendue dans une autre pièce, salle de
/// bains, buanderie ou pièce sans usage (art. 3).
fn toilets(fixtures: &BTreeMap<ProjectId, Vec<FixtureKind>>, rooms: &[&Room]) -> usize {
    let bowl = |k: &FixtureKind| matches!(k, FixtureKind::Wc | FixtureKind::WallHungWc);
    let wc = |r: &&&Room| {
        let placed = || fixtures.get(&r.id).is_some_and(|f| f.iter().any(bowl));
        r.usage == Some(RoomUsage::Wc) || placed()
    };
    rooms.iter().filter(wc).count()
}

/// Salles d'eau avec un lavabo ou une vasque, sans baignoire ni douche : la colonne « autre salle
/// d'eau » du tableau. Sans lavabo, la pièce n'est pas encore meublée et reste une salle de douche :
/// un lave-linge ou un ballon posé en premier ne dit rien de la douche.
fn without_shower(
    fixtures: &BTreeMap<ProjectId, Vec<FixtureKind>>,
    rooms: &[&Room],
) -> BTreeSet<ProjectId> {
    let washes = |k: &FixtureKind| {
        matches!(
            k,
            FixtureKind::Shower | FixtureKind::ShowerTray | FixtureKind::Bathtub
        )
    };
    let basin = |k: &FixtureKind| matches!(k, FixtureKind::Washbasin | FixtureKind::Basin);
    let plain = |f: &Vec<FixtureKind>| f.iter().any(basin) && !f.iter().any(washes);
    rooms
        .iter()
        .filter(|r| r.usage == Some(RoomUsage::ShowerRoom))
        .filter(|r| fixtures.get(&r.id).is_some_and(plain))
        .map(|r| r.id)
        .collect()
}

/// Pièces séparées par un même mur, porte comprise.
fn contiguous(p: &Project, a: ProjectId, b: ProjectId) -> bool {
    p.levels.iter().any(|level| {
        level.walls.iter().any(|w| {
            let f = WallFrame::of(w, &p.wall_types);
            let steps = (w.length() / SAMPLE_STEP).floor() as usize;
            (0..steps).any(|i| {
                let t = (i as f64 + 0.5) * SAMPLE_STEP;
                let sides = beside(level, w, &f, t).map(|r| r.map(|r| r.id));
                sides == [Some(a), Some(b)] || sides == [Some(b), Some(a)]
            })
        })
    })
}

/// Pièces de part et d'autre d'un mur à la position `t`, au-delà des doublages.
fn beside<'a>(level: &'a Level, w: &Wall, f: &WallFrame, t: f64) -> [Option<&'a Room>; 2] {
    [WallSide::Left, WallSide::Right].map(|side| {
        let depth = lining_depth(w, side, t) + PROBE;
        let off = match side {
            WallSide::Left => f.hi + depth,
            WallSide::Right => f.lo - depth,
        };
        room_at(level, f.at(t, off))
    })
}

/// Contrôle de ventilation du lot demandé, sinon de chaque logement du projet, dans son état
/// projeté : une porte démolie ne compte pas (E16), ni la pièce d'une extension démolie ou effacée.
pub fn check(p: &Project, refs: &Referential, lot: Option<ProjectId>) -> CheckOutput {
    let (project, open) = crate::thermal::projected(p);
    let open = open_rooms(p, lot, open.into_iter().map(|x| x.1).collect());
    let p = &project;
    let mut out = CheckOutput {
        rule_ids: Vec::new(),
        findings: Vec::new(),
        rooms: Vec::new(),
        warnings: Vec::new(),
        dwellings: Vec::new(),
    };
    let principles = rule(p, refs, "principles");
    let rates = rule(p, refs, "extract_rates");
    let all = dwellings(p, lot);
    if all.is_empty() {
        out.warnings.extend(open);
        if p.levels.iter().any(|l| !l.rooms.is_empty()) {
            out.warnings.push(warning("ventilation_no_dwelling", &[]));
        }
        return out;
    }
    for (r, name) in [(&principles, "principles"), (&rates, "extract_rates")] {
        match r {
            Some(r) => apply(r, &mut out.rule_ids, &mut out.warnings),
            None => out.warnings.push(rule_missing(p, "ventilation", name)),
        }
    }
    if principles.is_none() && rates.is_none() {
        return out;
    }
    out.warnings.extend(open);
    let vents = vents(p);
    let fixtures = fixtures(p);
    for d in &all {
        let main_rooms = d.rooms.iter().filter(|r| is_main(r.usage)).count();
        out.dwellings.push(DwellingOutput {
            lot_id: d.lot.map(|l| l.id),
            main_rooms,
        });
        doubts(p, d, main_rooms, &mut out.warnings);
        let shared = match (&principles, main_rooms) {
            (Some(r), 1) => shared_outlets(p, r, &d.rooms, &vents),
            _ => BTreeSet::new(),
        };
        if let Some(r) = &principles {
            outlets(r, &d.rooms, &vents, &shared, &mut out.findings);
            transfers(p, r, &d.rooms, &mut out.findings);
        }
        let mut required = BTreeMap::new();
        if let Some(r) = &rates {
            let from = principles
                .as_ref()
                .and_then(|x| x.number("multiple_wc_from"));
            let kinds = WetKinds {
                multiple_wc: toilets(&fixtures, &d.rooms) as f64 >= from.unwrap_or(2.0),
                no_shower: without_shower(&fixtures, &d.rooms),
            };
            required = airflows(r, &d.rooms, &vents, main_rooms, &kinds, &mut out);
            // Sortie commune : le débit compte une fois, au WC qui porte la bouche.
            required.retain(|id, _| !shared.contains(id));
            let named = |x: &&&Room| kinds.no_shower.contains(&x.id);
            let rooms = names(p, d.rooms.iter().filter(named));
            let lower = |n| r.number(&format!("{n}_{}", suffix(main_rooms)));
            if !rooms.is_empty() && lower("other_wet_room") != lower("bathroom") {
                let w = dwelling_warning(d, "ventilation_no_shower", rooms);
                out.warnings.push(w);
            }
        }
        for room in &d.rooms {
            if !is_wet(room.usage) && !is_main(room.usage) {
                continue;
            }
            let gap = out.findings.iter().find(|f| f.room_id == room.id);
            let rate = required.get(&room.id).copied();
            let of_rate = rates.as_ref().filter(|_| rate.is_some());
            let rule = of_rate.or(principles.as_ref()).or(rates.as_ref());
            let rule_id = gap
                .map(|f| f.rule_id.clone())
                .or(rule.map(|r| r.rule.id.clone()));
            out.rooms.push(RoomAirflow {
                room_id: room.id,
                required_m3h: rate,
                provided_m3h: vents.get(&room.id).unwrap_or(&NO_VENTS).rate,
                ok: gap.is_none(),
                rule_id: rule_id.unwrap_or_default(),
            });
        }
    }
    // Des lots de logement existent : une pièce à vivre ou humide restée hors lot n'est pas lue.
    if lot.is_none() && all.iter().any(|d| d.lot.is_some()) {
        let rooms: Vec<&Room> = p.levels.iter().flat_map(|l| &l.rooms).collect();
        let left = names(
            p,
            rooms.iter().filter(|r| {
                r.lot_id.is_none() && (r.usage.is_none() || is_main(r.usage) || is_wet(r.usage))
            }),
        );
        if !left.is_empty() {
            let params = [("rooms", left)];
            out.warnings
                .push(warning("ventilation_rooms_without_lot", &params));
        }
    }
    out
}

fn finding(r: &Resolved<'_>, room: ProjectId, key: &str, found: Option<f64>, q: f64) -> Finding {
    Finding {
        rule_id: r.rule.id.clone(),
        room_id: room,
        key: key.into(),
        found,
        required: q,
        opening_id: None,
    }
}

/// Logement d'une pièce principale : salles de bains ou d'eau sans bouche, contiguës à un WC dont la
/// bouche extrait au moins le débit de la sortie commune admise (art. 3).
fn shared_outlets(
    p: &Project,
    r: &Resolved<'_>,
    rooms: &[&Room],
    vents: &BTreeMap<ProjectId, RoomVents>,
) -> BTreeSet<ProjectId> {
    let Some(rate) = r.number("single_room_shared_outlet_rate") else {
        return BTreeSet::new();
    };
    let enough = |w: &&&Room| {
        let v = vents.get(&w.id);
        w.usage == Some(RoomUsage::Wc)
            && v.is_some_and(|v| v.extracts > 0 && v.rate.is_some_and(|q| q + 1e-9 >= rate))
    };
    let wcs: Vec<ProjectId> = rooms.iter().filter(enough).map(|w| w.id).collect();
    rooms
        .iter()
        .filter(|b| is_bath(b.usage) && vents.get(&b.id).is_none_or(|v| v.extracts == 0))
        .filter(|b| wcs.iter().any(|w| contiguous(p, b.id, *w)))
        .map(|b| b.id)
        .collect()
}

/// Pièces humides sans sortie et pièces principales sans entrée d'air (REQ-02, REQ-03).
fn outlets(
    r: &Resolved<'_>,
    rooms: &[&Room],
    vents: &BTreeMap<ProjectId, RoomVents>,
    shared: &BTreeSet<ProjectId>,
    out: &mut Vec<Finding>,
) {
    for room in rooms {
        let v = vents.get(&room.id).unwrap_or(&NO_VENTS);
        if is_wet(room.usage) && v.extracts == 0 && !shared.contains(&room.id) {
            out.push(finding(r, room.id, "extract_missing", Some(0.0), 1.0));
        }
        if is_main(room.usage) && v.inlets == 0 {
            out.push(finding(r, room.id, "air_inlet_missing", Some(0.0), 1.0));
        }
    }
}

/// Colonnes du tableau des débits que l'usage d'une pièce ne suffit pas à choisir.
struct WetKinds {
    /// WC multiples dans le logement.
    multiple_wc: bool,
    /// Salles d'eau sans baignoire ni douche.
    no_shower: BTreeSet<ProjectId>,
}

/// Débits extraits comparés à ceux du logement (REQ-04) ; rend le débit exigé de chaque pièce.
fn airflows(
    r: &Resolved<'_>,
    rooms: &[&Room],
    vents: &BTreeMap<ProjectId, RoomVents>,
    main_rooms: usize,
    kinds: &WetKinds,
    out: &mut CheckOutput,
) -> BTreeMap<ProjectId, f64> {
    let mut all = BTreeMap::new();
    let s = suffix(main_rooms);
    for room in rooms {
        let name = match room.usage {
            Some(RoomUsage::Kitchen) => "kitchen",
            _ if kinds.no_shower.contains(&room.id) => "other_wet_room",
            u if is_bath(u) => "bathroom",
            Some(RoomUsage::Wc) if kinds.multiple_wc => "wc_multiple",
            Some(RoomUsage::Wc) => "wc_single",
            _ => continue,
        };
        let Some(required) = r.number(&format!("{name}_{s}")) else {
            continue;
        };
        all.insert(room.id, required);
        let v = vents.get(&room.id).unwrap_or(&NO_VENTS);
        if v.extracts == 0 {
            continue;
        }
        match v.rate {
            None => out
                .findings
                .push(finding(r, room.id, "extract_rate_unknown", None, required)),
            Some(found) if found + 1e-9 < required => {
                out.findings
                    .push(finding(r, room.id, "extract_rate", Some(found), required))
            }
            _ => {}
        }
    }
    all
}

/// Portes intérieures sans passage de transit d'air (REQ-05).
fn transfers(p: &Project, r: &Resolved<'_>, rooms: &[&Room], out: &mut Vec<Finding>) {
    let here = |x: &Room| rooms.iter().any(|r| r.id == x.id);
    for level in &p.levels {
        for w in &level.walls {
            let doors: Vec<_> = w.openings.iter().filter(|o| is_door(o.kind)).collect();
            if doors.is_empty() {
                continue;
            }
            let f = WallFrame::of(w, &p.wall_types);
            for o in doors {
                let t = o.offset + o.width / 2.0;
                let [Some(a), Some(b)] = beside(level, w, &f, t) else {
                    continue;
                };
                // Porte palière, ou vers un autre lot : pas de transit à offrir.
                if !here(a) || !here(b) {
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

/// Détalonnage au-delà duquel la saisie est une erreur d'unité, en mm.
const UNDERCUT_MAX: f64 = 200.0;

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetTransferInput {
    /// Document visé.
    pub doc: String,
    /// Portes visées.
    #[schemars(length(min = 1))]
    pub opening_ids: Vec<ProjectId>,
    /// Détalonnage sous le vantail, en mm, 200 au plus ; 0 ou `null` le retire.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::template::present"
    )]
    #[schemars(with = "Option<f64>", range(min = 0.0, max = 200.0))]
    pub undercut_mm: Option<Option<f64>>,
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
        let undercut = input.undercut_mm.flatten();
        if undercut.is_some_and(|u| !(0.0..=UNDERCUT_MAX).contains(&u)) {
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
            if input.undercut_mm.is_some() {
                e.undercut_mm = undercut.filter(|u| *u > 0.0);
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
