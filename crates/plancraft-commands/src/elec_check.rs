//! Contrôle de l'installation électrique dessinée (S08.4) : `elec.check`.
//!
//! Lecture seule (INV-2). Les exigences viennent du référentiel de règles du pays du projet, dans
//! la version en vigueur à sa date de référence (S18.9, REQ-05) : jamais de valeur écrite dans le
//! code (INV-7). Quatre règles sont lues :
//! - `<pays>.electrical.rooms` : prises, prises du plan de travail, points lumineux et commandes
//!   de chaque pièce selon son usage et sa surface, décompte des blocs de prises (REQ-02, REQ-09) ;
//! - `<pays>.electrical.dedicated` : circuit propre à chaque appareil spécialisé posé, nombre
//!   minimal de circuits spécialisés (REQ-03) ;
//! - `<pays>.electrical.circuits` : points par circuit, section et calibre selon l'usage (REQ-04) ;
//! - `<pays>.electrical.installation` : différentiels et circuits d'éclairage.
//!
//! Chaque écart cite la règle, une clé, la valeur trouvée et la valeur exigée (REQ-06) ; son
//! message (`elec-check-finding-<clé>`) est une reformulation (REQ-07). Une règle non vérifiée
//! ajoute `rule_unverified` aux avertissements (REQ-08).

use std::collections::BTreeSet;

use plancraft_model::{
    CircuitUsage, ElecDevice, ElecKind, Level, PanelEquipmentKind, Project, ProjectId, RcdType,
    RoomUsage,
};
use plancraft_rules::{Referential, Resolved, RuleWarning};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::elec_circuit::{circuit_of, listed, small_sockets};
use crate::project::Workspace;
use crate::wall::level_not_found;
use crate::{CommandError, CommandInfo, Query, Registry};

/// Hauteur d'axe à partir de laquelle une prise de cuisine est comptée au-dessus du plan de
/// travail, en mm (plan de travail courant à 900 mm).
pub const WORKTOP_SOCKET_MIN_HEIGHT: f64 = 1000.0;

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CheckInput {
    pub doc: String,
    /// Niveau contrôlé ; absent : tout le projet. Avec un niveau, seuls ses pièces et ses
    /// tableaux sont contrôlés.
    #[serde(default)]
    pub level_id: Option<ProjectId>,
}

/// Écart (REQ-06).
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Finding {
    pub rule_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub room_id: Option<ProjectId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub circuit_id: Option<ProjectId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device_id: Option<ProjectId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub panel_id: Option<ProjectId>,
    /// `sockets`, `worktop_sockets`, `lights`, `controls`, `dedicated_circuit`,
    /// `dedicated_circuits`, `worktop_circuit`, `points_per_circuit`, `section`, `breaker`,
    /// `rcd_count`, `circuits_per_rcd`, `rcd_type`, `lighting_circuits`.
    pub key: String,
    pub found: f64,
    pub required: f64,
    /// Clé du message reformulé (`elec-check-finding-<clé>`).
    pub message_key: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CheckOutput {
    /// Version des règles par pièce appliquée (texte de la source), ou vide sans règle.
    pub edition: String,
    /// Date de référence du projet.
    pub date: String,
    /// Règles lues.
    pub rule_ids: Vec<String>,
    pub findings: Vec<Finding>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<RuleWarning>,
}

pub struct ElecCheck;
impl CommandInfo for ElecCheck {
    type Input = CheckInput;
    type Output = CheckOutput;
    const NAME: &'static str = "elec.check";
    const SUMMARY_KEY: &'static str = "elec-check-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

/// Rapport en construction.
struct Report {
    rule_ids: Vec<String>,
    findings: Vec<Finding>,
    warnings: Vec<RuleWarning>,
}

impl Report {
    fn use_rule(&mut self, r: &Resolved<'_>) {
        if !self.rule_ids.contains(&r.rule.id) {
            self.rule_ids.push(r.rule.id.clone());
            self.warnings.extend(r.warning());
        }
    }

    fn push(&mut self, r: &Resolved<'_>, key: &str, found: f64, required: f64) -> &mut Finding {
        self.findings.push(Finding {
            rule_id: r.rule.id.clone(),
            room_id: None,
            circuit_id: None,
            device_id: None,
            panel_id: None,
            key: key.to_owned(),
            found,
            required,
            message_key: format!("elec-check-finding-{}", key.replace('_', "-")),
        });
        self.findings.last_mut().expect("écart ajouté")
    }
}

fn find<'a>(p: &Project, name: &str, rep: &mut Report) -> Option<Resolved<'a>> {
    match Referential::builtin().find(
        &p.locale.jurisdiction,
        "electrical",
        name,
        p.reference_date(),
    ) {
        Ok(r) => {
            rep.use_rule(&r);
            Some(r)
        }
        Err(_) => {
            rep.warnings.push(RuleWarning {
                code: "rule_missing_for_country".into(),
                rule_id: format!("{}.electrical.{name}", p.locale.jurisdiction.to_lowercase()),
            });
            None
        }
    }
}

fn flag(r: &Resolved<'_>, name: &str) -> bool {
    r.version
        .parameters
        .get(name)
        .and_then(|v| v.value.as_bool())
        .unwrap_or(false)
}

fn text<'a>(r: &'a Resolved<'_>, name: &str) -> Option<&'a str> {
    r.version.parameters.get(name)?.value.as_str()
}

pub(crate) fn is_socket(k: ElecKind) -> bool {
    use ElecKind::*;
    matches!(k, Socket | SwitchedSocket | WaterproofSocket | UsbSocket)
}

pub(crate) fn is_light(k: ElecKind) -> bool {
    use ElecKind::*;
    matches!(
        k,
        CeilingLight | WallLight | Spotlight | BattenLight | WaterproofLight
    )
}

pub(crate) fn is_control(k: ElecKind) -> bool {
    use ElecKind::*;
    matches!(
        k,
        Switch
            | TwoWaySwitch
            | PushButton
            | DoubleSwitch
            | IntermediateSwitch
            | PilotLightSwitch
            | Dimmer
    )
}

/// Prises comptées pour un bloc de `quantity` socles selon l'édition (REQ-09) : un socle par
/// prise par défaut, sinon le paramètre du bloc double, triple ou quadruple.
pub fn socket_count(r: &Resolved<'_>, quantity: u32) -> f64 {
    let q = quantity.max(1);
    let key = match q {
        1 => return 1.0,
        2 => "socket_double_counts",
        3 => "socket_triple_counts",
        _ => "socket_quad_counts",
    };
    r.number(key).unwrap_or(f64::from(q))
}

/// Prises exigées dans un séjour de `area` m².
pub fn living_required(r: &Resolved<'_>, area: f64) -> Option<f64> {
    let min = r.number("living_sockets_min")?;
    let mut req = match (
        r.number("living_sockets_step_m2"),
        text(r, "living_sockets_rounding"),
    ) {
        (Some(step), Some("floor_plus_one")) => (area / step + 1e-9).floor() + 1.0,
        (Some(step), _) => (area / step - 1e-9).ceil(),
        (None, _) => min,
    }
    .max(min);
    if let Some(max) = r.number("living_sockets_max_required") {
        req = req.min(max.max(min));
    }
    if let (Some(a), Some(m)) = (
        r.number("living_sockets_large_area_m2"),
        r.number("living_sockets_large_min"),
    ) {
        if area > a {
            req = req.max(m);
        }
    }
    Some(req)
}

/// Exigences d'une pièce : (prises, prises du plan de travail, points lumineux, commandes).
pub(crate) fn room_requirements(
    r: &Resolved<'_>,
    usage: Option<RoomUsage>,
    area: f64,
) -> (Option<f64>, Option<f64>, Option<f64>, Option<f64>) {
    use RoomUsage::*;
    let over = |k: &str| r.number(k).is_none_or(|a| area > a);
    let other = || {
        if over("other_room_area_m2") {
            r.number("other_room_sockets_min")
        } else {
            None
        }
    };
    let (sockets, worktop) = match usage {
        Some(Living | Dining) => (living_required(r, area), None),
        Some(Bedroom) => (r.number("bedroom_sockets_min"), None),
        Some(Kitchen) => {
            if over("kitchen_area_m2") {
                (
                    r.number("kitchen_sockets_min"),
                    r.number("kitchen_worktop_sockets_min"),
                )
            } else {
                (r.number("kitchen_small_sockets_min"), None)
            }
        }
        Some(Bathroom | ShowerRoom) => (r.number("bathroom_sockets_min"), None),
        Some(Laundry | Storage) => (
            if r.number("laundry_sockets_min").is_some() && over("other_room_area_m2") {
                r.number("laundry_sockets_min")
            } else {
                other()
            },
            None,
        ),
        Some(Wc | Hallway | Entrance | Garage | Cellar | Attic | TechnicalRoom | Veranda) => {
            (None, None)
        }
        Some(Office | Dressing | Other) | None => (other(), None),
    };
    let lit = !matches!(usage, Some(Attic));
    let lights = if lit { r.number("lights_min") } else { None };
    let controls = if lit { r.number("controls_min") } else { None };
    (sockets, worktop, lights, controls)
}

/// Appareils d'une pièce.
pub(crate) fn room_devices<'a>(
    p: &Project,
    level: &'a Level,
    room: ProjectId,
) -> Vec<&'a ElecDevice> {
    level
        .electrical_devices
        .iter()
        .filter(|d| crate::elec::room_of(level, &p.wall_types, d) == Some(room))
        .collect()
}

fn check_rooms(p: &Project, levels: &[&Level], r: &Resolved<'_>, rep: &mut Report) {
    for level in levels {
        for room in &level.rooms {
            let area = plancraft_geom::slabs::area(&room.polygon) / 1e6;
            let devices = room_devices(p, level, room.id);
            let (sockets, worktop, lights, controls) = room_requirements(r, room.usage, area);
            let count = |f: &dyn Fn(&ElecDevice) -> bool, sockets: bool| -> f64 {
                devices
                    .iter()
                    .filter(|d| f(d))
                    .map(|d| {
                        if sockets {
                            socket_count(r, d.quantity)
                        } else {
                            f64::from(d.quantity.max(1))
                        }
                    })
                    .sum()
            };
            let checks: [(&str, Option<f64>, f64); 4] = [
                ("sockets", sockets, count(&|d| is_socket(d.kind), true)),
                (
                    "worktop_sockets",
                    worktop,
                    count(
                        &|d| is_socket(d.kind) && d.height >= WORKTOP_SOCKET_MIN_HEIGHT,
                        true,
                    ),
                ),
                ("lights", lights, count(&|d| is_light(d.kind), false)),
                ("controls", controls, count(&|d| is_control(d.kind), false)),
            ];
            for (key, required, found) in checks {
                if let Some(req) = required {
                    if found + 1e-9 < req {
                        rep.push(r, key, found, req).room_id = Some(room.id);
                    }
                }
            }
        }
    }
}

/// Usage de circuit exigé par un appareil spécialisé, et son paramètre.
fn dedicated_usage(k: ElecKind) -> Option<(CircuitUsage, &'static str)> {
    use ElecKind::*;
    Some(match k {
        Hob => (CircuitUsage::Cooking, "cooking_dedicated"),
        Oven => (CircuitUsage::Oven, "oven_dedicated"),
        WashingMachine => (CircuitUsage::WashingMachine, "washing_machine_dedicated"),
        Dishwasher => (CircuitUsage::Dishwasher, "dishwasher_dedicated"),
        Dryer => (CircuitUsage::Dryer, "dryer_dedicated"),
        WaterHeater => (CircuitUsage::WaterHeater, "water_heater_dedicated"),
        EvCharger => (CircuitUsage::EvCharging, "ev_charging_dedicated"),
        _ => return None,
    })
}

/// Usages comptés comme circuits spécialisés.
const DEDICATED: [CircuitUsage; 7] = [
    CircuitUsage::Cooking,
    CircuitUsage::Oven,
    CircuitUsage::WashingMachine,
    CircuitUsage::Dishwasher,
    CircuitUsage::Dryer,
    CircuitUsage::Freezer,
    CircuitUsage::WaterHeater,
];

fn check_dedicated(
    p: &Project,
    levels: &[&Level],
    panels: bool,
    r: &Resolved<'_>,
    rep: &mut Report,
) {
    for level in levels {
        for d in &level.electrical_devices {
            let Some((usage, param)) = dedicated_usage(d.kind) else {
                continue;
            };
            if !flag(r, param) {
                continue;
            }
            // Circuit propre : de l'usage voulu, sans autre point d'utilisation.
            let ok = circuit_of(p, d.id).is_some_and(|(_, c)| {
                c.usage == usage && crate::elec_circuit::points(p, c) <= d.quantity.max(1)
            });
            if !ok {
                let f = rep.push(r, "dedicated_circuit", 0.0, 1.0);
                f.device_id = Some(d.id);
                f.room_id = crate::elec::room_of(level, &p.wall_types, d);
                f.circuit_id = circuit_of(p, d.id).map(|(_, c)| c.id);
            }
        }
        // Prises du plan de travail sur leur circuit (série 2024).
        if flag(r, "worktop_sockets_dedicated") {
            for room in level
                .rooms
                .iter()
                .filter(|x| x.usage == Some(RoomUsage::Kitchen))
            {
                for d in room_devices(p, level, room.id) {
                    if !(is_socket(d.kind) && d.height >= WORKTOP_SOCKET_MIN_HEIGHT) {
                        continue;
                    }
                    let on = circuit_of(p, d.id);
                    if on.is_some_and(|(_, c)| c.usage != CircuitUsage::WorktopSockets) {
                        let f = rep.push(r, "worktop_circuit", 0.0, 1.0);
                        f.device_id = Some(d.id);
                        f.room_id = Some(room.id);
                        f.circuit_id = on.map(|(_, c)| c.id);
                    }
                }
            }
        }
    }
    if panels {
        if let Some(min) = r.number("dedicated_min") {
            let n = p
                .electrical_panels
                .iter()
                .flat_map(|x| x.circuits.iter())
                .filter(|c| DEDICATED.contains(&c.usage))
                .count() as f64;
            if n < min {
                rep.push(r, "dedicated_circuits", n, min);
            }
        }
    }
}

fn check_circuits(
    p: &Project,
    panel_ids: &BTreeSet<ProjectId>,
    r: &Resolved<'_>,
    rep: &mut Report,
) {
    for panel in p
        .electrical_panels
        .iter()
        .filter(|x| panel_ids.contains(&x.id))
    {
        for (lc, c) in listed(p, panel, Some(r)).iter().zip(&panel.circuits) {
            if lc.overloaded {
                let f = rep.push(
                    r,
                    "points_per_circuit",
                    f64::from(lc.points),
                    f64::from(lc.max_points.unwrap_or_default()),
                );
                f.circuit_id = Some(c.id);
                f.panel_id = Some(panel.id);
            }
            let u = serde_json::to_value(c.usage)
                .ok()
                .and_then(|v| v.as_str().map(str::to_owned))
                .unwrap_or_default();
            let small = small_sockets(r, c.usage, c.section_mm2);
            if !small {
                if let Some(s) = r.number(&format!("{u}_section")) {
                    if c.section_mm2 + 1e-9 < s {
                        let f = rep.push(r, "section", c.section_mm2, s);
                        f.circuit_id = Some(c.id);
                        f.panel_id = Some(panel.id);
                    }
                }
            }
            let (_, breaker) = crate::elec_circuit::proposed(r, c.usage, Some(c.section_mm2));
            if let Some(b) = breaker {
                if c.breaker_a > b + 1e-9 {
                    let f = rep.push(r, "breaker", c.breaker_a, b);
                    f.circuit_id = Some(c.id);
                    f.panel_id = Some(panel.id);
                }
            }
        }
    }
}

/// Surface du logement : somme des pièces de tous les niveaux, en m².
fn dwelling_area(p: &Project) -> f64 {
    p.levels
        .iter()
        .flat_map(|l| l.rooms.iter())
        .map(|r| plancraft_geom::slabs::area(&r.polygon) / 1e6)
        .sum()
}

fn check_installation(
    p: &Project,
    panel_ids: &BTreeSet<ProjectId>,
    r: &Resolved<'_>,
    rep: &mut Report,
) {
    let panels: Vec<_> = p
        .electrical_panels
        .iter()
        .filter(|x| panel_ids.contains(&x.id))
        .collect();
    if panels.is_empty() {
        return;
    }
    let area = dwelling_area(p);
    // Différentiels 30 mA : minimum, éventuellement par palier de surface.
    let mut rcd_min = r.number("rcd_min");
    if let (Some(a), Some(m)) = (r.number("rcd_area_medium_m2"), r.number("rcd_min_medium")) {
        if area > a {
            rcd_min = Some(m);
        }
    }
    if let (Some(a), Some(m)) = (r.number("rcd_area_large_m2"), r.number("rcd_min_large")) {
        if area > a {
            rcd_min = Some(m);
        }
    }
    let rcds: Vec<_> = panels
        .iter()
        .flat_map(|x| x.equipment.iter())
        .filter(|e| e.kind == PanelEquipmentKind::Rcd)
        .collect();
    if let Some(min) = rcd_min {
        let n = rcds.len() as f64;
        if n < min {
            rep.push(r, "rcd_count", n, min);
        }
    }
    for panel in &panels {
        for e in panel
            .equipment
            .iter()
            .filter(|e| e.kind == PanelEquipmentKind::Rcd)
        {
            let n = panel
                .circuits
                .iter()
                .filter(|c| c.rcd_id == Some(e.id))
                .count() as f64;
            if let Some(max) = r.number("rcd_max_circuits") {
                if n > max {
                    rep.push(r, "circuits_per_rcd", n, max).panel_id = Some(panel.id);
                }
            }
        }
        if flag(r, "rcd_type_a_or_f_required") {
            for c in &panel.circuits {
                let needs = matches!(
                    c.usage,
                    CircuitUsage::Cooking
                        | CircuitUsage::WashingMachine
                        | CircuitUsage::Dryer
                        | CircuitUsage::EvCharging
                );
                if !needs {
                    continue;
                }
                let t = c
                    .rcd_id
                    .and_then(|id| panel.equipment.iter().find(|e| e.id == id))
                    .map(|e| e.rcd_type.unwrap_or(RcdType::Ac));
                if !matches!(t, Some(RcdType::A | RcdType::F)) {
                    let f = rep.push(r, "rcd_type", 0.0, 1.0);
                    f.circuit_id = Some(c.id);
                    f.panel_id = Some(panel.id);
                }
            }
        }
    }
    // Circuits d'éclairage : moins pour un petit logement (surface en 2002, pièces principales
    // en 2024).
    if let Some(mut min) = r.number("lighting_circuits_min") {
        if let (Some(a), Some(s)) = (
            r.number("lighting_circuits_area_m2"),
            r.number("lighting_circuits_min_small"),
        ) {
            if area <= a {
                min = s;
            }
        }
        if let (Some(k), Some(s)) = (
            r.number("lighting_circuits_rooms_main"),
            r.number("lighting_circuits_min_small"),
        ) {
            let main = p
                .levels
                .iter()
                .flat_map(|l| l.rooms.iter())
                .filter(|x| {
                    matches!(
                        x.usage,
                        Some(RoomUsage::Living | RoomUsage::Bedroom | RoomUsage::Office)
                    )
                })
                .count() as f64;
            if main < k {
                min = s;
            }
        }
        let n = p
            .electrical_panels
            .iter()
            .flat_map(|x| x.circuits.iter())
            .filter(|c| c.usage == CircuitUsage::Lighting)
            .count() as f64;
        if n < min {
            rep.push(r, "lighting_circuits", n, min);
        }
    }
}

/// Contrôle complet du projet (ou d'un niveau).
pub fn check(p: &Project, level_id: Option<ProjectId>) -> CheckOutput {
    let mut rep = Report {
        rule_ids: Vec::new(),
        findings: Vec::new(),
        warnings: Vec::new(),
    };
    let levels: Vec<&Level> = p
        .levels
        .iter()
        .filter(|l| level_id.is_none_or(|id| id == l.id))
        .collect();
    let panel_ids: BTreeSet<ProjectId> = p
        .electrical_panels
        .iter()
        .filter(|x| level_id.is_none_or(|id| id == x.level_id))
        .map(|x| x.id)
        .collect();
    let mut edition = String::new();
    if let Some(r) = find(p, "rooms", &mut rep) {
        edition = r.version.source.version.clone();
        check_rooms(p, &levels, &r, &mut rep);
    }
    if let Some(r) = find(p, "dedicated", &mut rep) {
        check_dedicated(p, &levels, !panel_ids.is_empty(), &r, &mut rep);
    }
    if let Some(r) = find(p, "circuits", &mut rep) {
        check_circuits(p, &panel_ids, &r, &mut rep);
    }
    if let Some(r) = find(p, "installation", &mut rep) {
        check_installation(p, &panel_ids, &r, &mut rep);
    }
    CheckOutput {
        edition,
        date: p.reference_date().to_owned(),
        rule_ids: rep.rule_ids,
        findings: rep.findings,
        warnings: rep.warnings,
    }
}

impl Query<Workspace> for ElecCheck {
    fn run(&self, input: CheckInput, ws: &Workspace) -> Result<CheckOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        if let Some(id) = input.level_id {
            if !p.levels.iter().any(|l| l.id == id) {
                return Err(level_not_found(id).at("/level_id"));
            }
        }
        Ok(check(p, input.level_id))
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(ElecCheck)?;
    Ok(())
}
