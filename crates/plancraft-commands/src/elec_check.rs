//! Contrôle de l'installation électrique dessinée (S08.4) : `elec.check`.
//!
//! Lecture seule (INV-2). Les exigences viennent du référentiel de règles du pays du projet, dans
//! la version en vigueur à sa date de référence (S18.9, REQ-05) : jamais de valeur écrite dans le
//! code (INV-7). Quatre règles sont lues :
//! - `<pays>.electrical.rooms` : prises, prises du plan de travail, points lumineux et commandes
//!   de chaque pièce selon son usage et sa surface, décompte des blocs de prises (REQ-02, REQ-09) ;
//! - `<pays>.electrical.dedicated` : circuit propre à chaque appareil spécialisé posé, circuit
//!   réservé aux prises de la cuisine, circuits spécialisés du logement (REQ-03) ;
//! - `<pays>.electrical.circuits` : points par circuit, section et calibre selon l'usage (REQ-04) ;
//! - `<pays>.electrical.installation` : différentiels et circuits d'éclairage.
//!
//! Le projet est lu dans son état projeté. Les minimums du logement se comptent par logement : un
//! lot d'habitation, ou le projet entier sans lots.
//!
//! Chaque écart cite la règle, une clé, la valeur trouvée et la valeur exigée (REQ-06) ; son
//! message (`elec-check-finding-<clé>`) est une reformulation (REQ-07). Sa gravité est `warning`
//! quand la règle demande une vérification sur place ou de la clause (paramètres `*_check`,
//! `*_condition`, `*_review`…), `error` sinon. Une règle non vérifiée ajoute `rule_unverified` aux
//! avertissements (REQ-08).
//!
//! Sans aucun appareil ni tableau dessiné, il n'y a rien à contrôler : un seul conseil le dit
//! (`not_drawn`), au lieu d'un écart par pièce. De même, un conseil nomme ce qui n'a pas pu être
//! contrôlé : pièce sans usage (`usage_undefined`), logement équipé sans tableau
//! (`panel_not_drawn`), points d'utilisation sans circuit (`unassigned_points`),
//! volets au compte incertain (`shutter_points`, `shutter_points_max`).

use std::collections::BTreeMap;

use plancraft_model::{
    CircuitUsage, ElecCircuit, ElecDevice, ElecKind, ElecPanel, Level, LotKind, PanelEquipment,
    PanelEquipmentKind, Project, ProjectId, RcdType, Room, RoomUsage, ViewPhase,
};
use plancraft_rules::{Referential, Resolved, RuleWarning};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::checks::Severity;
use crate::elec_circuit::{circuit_of, listed, points, proposed, small_sockets};
use crate::project::Workspace;
use crate::wall::level_not_found;
use crate::{CommandError, CommandInfo, Example, Query, Registry};

/// Hauteurs d'axe d'une prise de cuisine comptée au-dessus du plan de travail, en mm : au-dessus
/// d'un plan courant (900 mm), sous la prise d'une hotte. Repère de dessin, pas une exigence.
pub const WORKTOP_SOCKET_HEIGHTS: std::ops::Range<f64> = 1000.0..1800.0;

/// Sensibilité d'un différentiel compté pour la protection des personnes, en mA : au-delà, c'est
/// une protection de tête.
const RCD_SENSITIVITY_MA: u32 = 30;

/// Hauteur sous plafond, en mm, sous laquelle un espace n'est pas une pièce à équiper (toit dessiné
/// comme un niveau, vide technique). Repère de dessin, pas une exigence.
const ROOM_MIN_HEIGHT: f64 = 1000.0;

/// Recherche de la pièce d'un tableau posé sur la face d'un mur, en mm.
const PANEL_PROBE: f64 = 150.0;

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(extend("x-plancraft-check" = {"output": "findings", "warnings_if": "checked"}))]
pub struct CheckInput {
    /// Document visé.
    pub doc: String,
    /// Niveau contrôlé ; absent : tout le projet. Avec un niveau, seules ses pièces, ses appareils
    /// et ses tableaux sont contrôlés.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
}

/// Écart (REQ-06).
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Finding {
    pub rule_id: String,
    /// `sockets`, `worktop_sockets`, `lights`, `controls`, `dedicated_circuit`,
    /// `cooking_circuits`, `appliance_circuits`, `kitchen_circuit`, `points_per_circuit`,
    /// `section`, `breaker`, `rcd_count`, `circuits_per_rcd`, `rcd_type`, `lighting_circuits`,
    /// `not_drawn`, `usage_undefined`, `panel_not_drawn`, `unassigned_points`,
    /// `shutter_points`, `shutter_points_max`.
    pub key: String,
    /// `error`, `warning` (à vérifier sur place ou sur la clause) ou `advice`.
    pub severity: Severity,
    pub found: f64,
    pub required: f64,
    /// Pièce, circuit, tableau ou logement visé, tel qu'affiché ; vide pour le projet entier.
    pub name: String,
    /// Clé du message reformulé (`elec-check-finding-<clé>`).
    pub message_key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub room_id: Option<ProjectId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub circuit_id: Option<ProjectId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device_id: Option<ProjectId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub panel_id: Option<ProjectId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lot_id: Option<ProjectId>,
    /// Objets du plan à montrer : la pièce, l'appareil, ou les appareils du circuit.
    pub object_ids: Vec<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CheckOutput {
    /// Vrai si un appareil ou un tableau est dessiné : il y a une installation à contrôler.
    pub checked: bool,
    /// Version des règles par pièce appliquée (texte de la source), ou vide sans règle.
    pub edition: String,
    /// Date de référence du projet.
    pub date: String,
    /// Règles lues.
    pub rule_ids: Vec<String>,
    pub findings: Vec<Finding>,
    /// `rule_unverified` par règle non vérifiée, `rule_missing_for_country` par règle absente,
    /// `edition_to_determine` quand le projet n'a pas de date de référence (l'édition suit alors sa
    /// date de création).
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
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1"}"#,
        output: r#"{"checked": false, "edition": "série 2024 (à confirmer)", "date": "2026-12-07", "rule_ids": ["fr.electrical.rooms", "fr.electrical.dedicated", "fr.electrical.circuits", "fr.electrical.installation"], "findings": [], "warnings": [{"code": "rule_unverified", "rule_id": "fr.electrical.rooms"}, {"code": "edition_to_determine", "rule_id": "fr.electrical.rooms"}, {"code": "rule_unverified", "rule_id": "fr.electrical.dedicated"}, {"code": "rule_unverified", "rule_id": "fr.electrical.circuits"}, {"code": "rule_unverified", "rule_id": "fr.electrical.installation"}]}"#,
    }];
}

/// Rapport en construction.
#[derive(Default)]
struct Report {
    rule_ids: Vec<String>,
    findings: Vec<Finding>,
    warnings: Vec<RuleWarning>,
}

impl Report {
    /// Règle `<pays>.electrical.<name>` à la date du projet, notée dans le rapport.
    fn rule<'r>(&mut self, p: &Project, refs: &'r Referential, name: &str) -> Option<Resolved<'r>> {
        let found = refs.find(
            &p.locale.jurisdiction,
            "electrical",
            name,
            p.reference_date(),
        );
        match found {
            Ok(r) => {
                self.rule_ids.push(r.rule.id.clone());
                self.warnings.extend(r.warning());
                if p.info.regulatory.reference_date.is_none()
                    && text(&r, "reference_date_unknown") == Some("edition_to_determine")
                    && !self
                        .warnings
                        .iter()
                        .any(|w| w.code == "edition_to_determine")
                {
                    self.warnings.push(RuleWarning {
                        code: "edition_to_determine".into(),
                        rule_id: r.rule.id.clone(),
                    });
                }
                Some(r)
            }
            Err(_) => {
                self.warnings.push(RuleWarning {
                    code: "rule_missing_for_country".into(),
                    rule_id: format!("{}.electrical.{name}", p.locale.jurisdiction.to_lowercase()),
                });
                None
            }
        }
    }

    fn push(
        &mut self,
        r: &Resolved<'_>,
        key: &str,
        severity: Severity,
        name: &str,
        found: f64,
        required: f64,
    ) -> &mut Finding {
        self.findings.push(Finding {
            rule_id: r.rule.id.clone(),
            key: key.to_owned(),
            severity,
            found,
            required,
            name: name.to_owned(),
            message_key: format!("elec-check-finding-{}", key.replace('_', "-")),
            level_id: None,
            room_id: None,
            circuit_id: None,
            device_id: None,
            panel_id: None,
            lot_id: None,
            object_ids: Vec::new(),
        });
        self.findings.last_mut().expect("écart ajouté")
    }
}

impl Finding {
    fn at_room(&mut self, level: &Level, room: &Room) {
        self.level_id = Some(level.id);
        self.room_id = Some(room.id);
        self.object_ids = vec![room.id];
    }

    fn at_device(&mut self, p: &Project, level: &Level, d: &ElecDevice) {
        self.level_id = Some(level.id);
        self.room_id = crate::elec::room_of(level, &p.wall_types, d);
        self.device_id = Some(d.id);
        self.object_ids = vec![d.id];
    }

    fn at_circuit(&mut self, panel: &ElecPanel, c: &ElecCircuit) {
        self.level_id = Some(panel.level_id);
        self.panel_id = Some(panel.id);
        self.circuit_id = Some(c.id);
        self.object_ids = c.devices.clone();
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

/// `warning` si la règle porte la marque de vérification `mark` (texte, ou booléen vrai).
fn severity(r: &Resolved<'_>, mark: &str) -> Severity {
    if text(r, mark).is_some() || flag(r, mark) {
        Severity::Warning
    } else {
        Severity::Error
    }
}

pub(crate) fn is_socket(k: ElecKind) -> bool {
    use ElecKind::*;
    matches!(k, Socket | SwitchedSocket | WaterproofSocket | UsbSocket)
}

pub(crate) fn is_worktop_socket(d: &ElecDevice) -> bool {
    is_socket(d.kind) && WORKTOP_SOCKET_HEIGHTS.contains(&d.height)
}

pub(crate) fn is_light(k: ElecKind) -> bool {
    use ElecKind::*;
    matches!(
        k,
        CeilingLight | WallLight | Spotlight | BattenLight | WaterproofLight
    )
}

pub(crate) fn is_control(k: ElecKind) -> bool {
    // Une commande de volet n'allume rien.
    crate::elec_link::role(k).is_some_and(|r| r != crate::elec_link::Role::Shutter)
}

/// Prises comptées pour un bloc de `quantity` socles selon l'édition (REQ-09) : un socle par
/// prise par défaut, sinon le paramètre du bloc double, triple ou quadruple.
pub fn socket_count(r: &Resolved<'_>, quantity: u32) -> f64 {
    let q = quantity.max(1);
    let key = match q {
        1 => return 1.0,
        2 => "socket_double_counts",
        3 => "socket_triple_counts",
        4 => "socket_quad_counts",
        _ => {
            return r
                .number("socket_quad_counts")
                .map_or(f64::from(q), |quad| quad + socket_count(r, q - 4))
        }
    };
    r.number(key).unwrap_or(f64::from(q))
}

/// Prises exigées dans un séjour de `area` m².
pub fn living_required(r: &Resolved<'_>, area: f64) -> Option<f64> {
    let min = r.number("living_sockets_min")?;
    // Au-delà de la surface où la formule s'applique : un nombre plancher, fixé avec le client.
    if let (Some(max), Some(large)) = (
        r.number("living_sockets_formula_max_m2"),
        r.number("living_sockets_large_min"),
    ) {
        if area > max + 1e-6 {
            return Some(large.max(min));
        }
    }
    let steps = r
        .number("living_sockets_step_m2")
        .map_or(0.0, |step| (area / step - 1e-6).ceil());
    Some(steps.max(min))
}

/// Exigence de nombre d'une pièce.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Need {
    pub required: f64,
    pub severity: Severity,
}

/// Exigences d'une pièce ; `None` : aucune.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct RoomNeeds {
    pub sockets: Option<Need>,
    pub worktop: Option<Need>,
    pub lights: Option<Need>,
    pub controls: Option<Need>,
    /// Pièce sans usage : seul le minimum commun à toutes les pièces est exigé.
    pub undefined: bool,
}

/// Le séjour est-il ouvert sur une cuisine : des meubles de cuisine y sont posés ?
fn open_kitchen(level: &Level, room: &Room) -> bool {
    room.usage == Some(RoomUsage::Living)
        && level
            .cabinets
            .iter()
            .any(|c| plancraft_geom::ceiling::contains(&room.polygon, c.point))
}

pub(crate) fn room_needs(r: &Resolved<'_>, p: &Project, level: &Level, room: &Room) -> RoomNeeds {
    use RoomUsage::*;
    let flat = plancraft_model::clear_height(level, &p.levels);
    let (_, top) =
        plancraft_geom::ceiling::height_range(&room.polygon, room.ceiling.as_ref(), flat);
    if top < ROOM_MIN_HEIGHT {
        return RoomNeeds::default();
    }
    let area = plancraft_geom::slabs::area(&room.polygon) / 1e6;
    let need =
        |key: &str, severity: Severity| r.number(key).map(|required| Need { required, severity });
    let excluded = |usage: RoomUsage| {
        let name = serde_json::to_value(usage).unwrap_or_default();
        r.version
            .parameters
            .get("other_room_excludes")
            .and_then(|v| v.value.as_array())
            .is_some_and(|a| a.contains(&name))
    };
    let mut out = RoomNeeds {
        undefined: room.usage.is_none(),
        ..RoomNeeds::default()
    };
    match room.usage {
        Some(Living | Dining) => {
            let history = severity(r, "living_sockets_historical_review");
            let deduct = r.number("living_open_kitchen_deduct_m2").unwrap_or(0.0);
            let kitchen = r.number("kitchen_sockets_min");
            out.sockets = match kitchen.filter(|_| open_kitchen(level, room)) {
                // Séjour diminué de la surface de la cuisine, plus les prises de la cuisine ; la
                // limite entre les deux n'est pas dessinée : à vérifier.
                Some(k) => {
                    out.worktop = need("kitchen_worktop_sockets_min", Severity::Warning);
                    living_required(r, (area - deduct).max(0.0)).map(|n| Need {
                        required: n + k,
                        severity: Severity::Warning,
                    })
                }
                None => living_required(r, area).map(|required| Need {
                    required,
                    // Les sources publiques donnent la formule pour le séjour, pas pour une salle
                    // à manger séparée : à vérifier.
                    severity: match room.usage {
                        Some(Dining) => Severity::Warning,
                        _ => history,
                    },
                }),
            };
        }
        Some(Bedroom) => out.sockets = need("bedroom_sockets_min", Severity::Error),
        Some(Kitchen) => {
            if r.number("kitchen_small_max_m2")
                .is_some_and(|a| area <= a + 1e-6)
            {
                out.sockets = need("kitchen_small_sockets_min", Severity::Error);
            } else {
                out.sockets = need("kitchen_sockets_min", Severity::Error);
                out.worktop = need("kitchen_worktop_sockets_min", Severity::Error);
            }
        }
        Some(Bathroom | ShowerRoom) => {
            out.sockets = need(
                "bathroom_sockets_min",
                severity(r, "bathroom_sockets_condition"),
            );
        }
        usage => {
            if !usage.is_some_and(excluded)
                && r.number("other_room_area_m2")
                    .is_none_or(|a| area > a + 1e-6)
            {
                out.sockets = need(
                    "other_room_sockets_min",
                    severity(r, "other_room_subject_to_local_rules"),
                );
            }
        }
    }
    let lit = severity(r, "lights_check");
    out.lights = need("lights_min", lit);
    out.controls = need("controls_min", lit);
    out
}

/// Équipement compté dans une pièce.
#[derive(Debug, Clone, Default)]
pub(crate) struct RoomCount<'a> {
    pub devices: Vec<&'a ElecDevice>,
    pub sockets: f64,
    pub worktop: f64,
    pub lights: f64,
    pub controls: f64,
}

/// Appareils de la pièce et leur décompte. Une commande posée hors de la pièce compte si elle est
/// liée à un point lumineux de la pièce (interrupteur de WC ou de salle d'eau dans le couloir).
pub(crate) fn room_count<'a>(
    p: &Project,
    level: &'a Level,
    room: &Room,
    r: &Resolved<'_>,
) -> RoomCount<'a> {
    let devices: Vec<&ElecDevice> = level
        .electrical_devices
        .iter()
        .filter(|d| crate::elec::room_of(level, &p.wall_types, d) == Some(room.id))
        .collect();
    let mut out = RoomCount::default();
    for d in &devices {
        if is_socket(d.kind) {
            out.sockets += socket_count(r, d.quantity);
        }
        if is_worktop_socket(d) {
            out.worktop += socket_count(r, d.quantity);
        }
        if is_light(d.kind) {
            out.lights += f64::from(d.quantity.max(1));
        }
        if is_control(d.kind) {
            out.controls += 1.0;
        }
    }
    let inside = |id: ProjectId| devices.iter().find(|d| d.id == id);
    let mut outside: Vec<ProjectId> = p
        .electrical_links
        .iter()
        .filter(|l| {
            inside(l.target_id).is_some_and(|d| is_light(d.kind)) && inside(l.control_id).is_none()
        })
        .map(|l| l.control_id)
        .collect();
    outside.sort_unstable();
    outside.dedup();
    out.controls += outside.len() as f64;
    out.devices = devices;
    out
}

fn check_rooms(p: &Project, levels: &[&Level], r: &Resolved<'_>, rep: &mut Report) {
    for level in levels {
        for room in &level.rooms {
            let needs = room_needs(r, p, level, room);
            let count = room_count(p, level, room, r);
            for (key, need, found) in [
                ("sockets", needs.sockets, count.sockets),
                ("worktop_sockets", needs.worktop, count.worktop),
                ("lights", needs.lights, count.lights),
                ("controls", needs.controls, count.controls),
            ] {
                if let Some(n) = need.filter(|n| found + 1e-9 < n.required) {
                    rep.push(r, key, n.severity, &room.name, found, n.required)
                        .at_room(level, room);
                }
            }
            if needs.undefined {
                rep.push(r, "usage_undefined", Severity::Advice, &room.name, 0.0, 1.0)
                    .at_room(level, room);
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

/// Pièce où l'on cuisine : cuisine, ou séjour ouvert sur une cuisine.
pub(crate) fn cooks(level: &Level, room: &Room) -> bool {
    room.usage == Some(RoomUsage::Kitchen) || open_kitchen(level, room)
}

/// Gros appareils comptés dans les circuits spécialisés, hors cuisson.
const APPLIANCES: [CircuitUsage; 5] = [
    CircuitUsage::Oven,
    CircuitUsage::WashingMachine,
    CircuitUsage::Dishwasher,
    CircuitUsage::Dryer,
    CircuitUsage::Freezer,
];

fn check_dedicated(
    p: &Project,
    levels: &[&Level],
    r: &Resolved<'_>,
    rooms: Option<&Resolved<'_>>,
    rep: &mut Report,
) {
    for level in levels {
        for d in &level.electrical_devices {
            let room = crate::elec::room_of(level, &p.wall_types, d)
                .and_then(|id| level.rooms.iter().find(|x| x.id == id));
            let expected = match d.kind {
                // Prise 32 A d'une cuisine : celle de la plaque ou de la cuisinière.
                ElecKind::Socket32a if room.is_some_and(|x| cooks(level, x)) => {
                    dedicated_usage(ElecKind::Hob)
                }
                k => dedicated_usage(k),
            };
            let Some((usage, param)) = expected else {
                continue;
            };
            // Vrai, ou condition remplie par l'appareil dessiné (`if_charging_point_planned`).
            if !flag(r, param) && text(r, param).is_none() {
                continue;
            }
            // Circuit propre : de l'usage voulu, sans autre point d'utilisation.
            let on = circuit_of(p, d.id);
            if on.is_some_and(|(_, c)| c.usage == usage && points(p, c) <= d.quantity.max(1)) {
                continue;
            }
            let name = room.map_or(level.name.as_str(), |x| x.name.as_str());
            let f = rep.push(r, "dedicated_circuit", Severity::Error, name, 0.0, 1.0);
            f.at_device(p, level, d);
            f.circuit_id = on.map(|(_, c)| c.id);
        }
    }
    // Prises de la cuisine sur un circuit qui leur est réservé, au plus à hauteur du minimum de la
    // pièce : les prises en plus peuvent aller sur un autre circuit.
    let Some(rooms) = rooms.filter(|_| flag(r, "kitchen_sockets_dedicated")) else {
        return;
    };
    let kitchens: BTreeMap<ProjectId, ProjectId> = p
        .levels
        .iter()
        .flat_map(|l| {
            l.rooms.iter().filter(|x| cooks(l, x)).flat_map(|x| {
                let sockets = room_count(p, l, x, rooms).devices;
                sockets
                    .into_iter()
                    .filter(|d| is_socket(d.kind))
                    .map(|d| (d.id, x.id))
            })
        })
        .collect();
    // Circuit réservé : d'usage « prises plan de travail », sans point ailleurs que dans les
    // cuisines.
    let reserved = |c: &ElecCircuit| {
        c.usage == CircuitUsage::WorktopSockets
            && p.levels
                .iter()
                .flat_map(|l| &l.electrical_devices)
                .filter(|d| c.devices.contains(&d.id) && crate::elec_circuit::is_point(d.kind))
                .all(|d| kitchens.contains_key(&d.id))
    };
    for level in levels {
        for room in &level.rooms {
            let sockets: Vec<&ElecDevice> = level
                .electrical_devices
                .iter()
                .filter(|d| kitchens.get(&d.id) == Some(&room.id))
                .collect();
            let on: Vec<(&ElecDevice, &ElecCircuit)> = sockets
                .iter()
                .filter_map(|d| circuit_of(p, d.id).map(|(_, c)| (*d, c)))
                .collect();
            // Aucune prise encore rattachée : circuits pas encore faits.
            if on.is_empty() {
                continue;
            }
            let sum = |v: &mut dyn Iterator<Item = &ElecDevice>| -> f64 {
                // Pas `sum()` : une somme vide y vaut -0.
                v.fold(0.0, |n, d| n + socket_count(rooms, d.quantity))
            };
            let all = sum(&mut sockets.iter().copied());
            let required = room_needs(rooms, p, level, room)
                .sockets
                .map_or(0.0, |n| n.required);
            let (need, severity) = if open_kitchen(level, room) {
                // La limite de la cuisine n'est pas dessinée : ses prises sont celles posées
                // au-dessus du plan de travail, et celles au-delà du minimum du séjour.
                let kitchen = rooms.number("kitchen_sockets_min").unwrap_or(0.0);
                let above = sum(&mut sockets.iter().copied().filter(|d| is_worktop_socket(d)));
                let beyond = all - (required - kitchen);
                (above.max(beyond).clamp(0.0, kitchen), Severity::Warning)
            } else {
                (required.min(all), Severity::Error)
            };
            let found = sum(&mut on.iter().filter(|(_, c)| reserved(c)).map(|(d, _)| *d));
            if found + 1e-9 < need {
                rep.push(r, "kitchen_circuit", severity, &room.name, found, need)
                    .at_room(level, room);
            }
        }
    }
}

/// Repère d'un circuit, comme sur le plan : `C3`, avec le nom du tableau s'il y en a plusieurs.
fn circuit_name(p: &Project, panel: &ElecPanel, c: &ElecCircuit) -> String {
    match p.electrical_panels.len() {
        1 => format!("C{}", c.number),
        _ => format!("{}, C{}", panel.name, c.number),
    }
}

fn check_circuits(p: &Project, panels: &[&ElecPanel], r: &Resolved<'_>, rep: &mut Report) {
    for panel in panels {
        for (lc, c) in listed(p, panel, Some(r)).iter().zip(&panel.circuits) {
            let name = circuit_name(p, panel, c);
            let mut push = |key: &str, found: f64, required: f64| {
                rep.push(r, key, Severity::Error, &name, found, required)
                    .at_circuit(panel, c);
            };
            if let Some(max) = lc.max_points.filter(|_| lc.overloaded) {
                push("points_per_circuit", f64::from(lc.points), f64::from(max));
            }
            // Des prises en petite section sont admises, mais pas en dessous de cette section.
            let section = if small_sockets(r, c.usage, c.section_mm2) {
                r.number("sockets_small_section")
            } else {
                proposed(r, c.usage, None).0
            };
            if let Some(s) = section.filter(|s| c.section_mm2 + 1e-9 < *s) {
                push("section", c.section_mm2, s);
            }
            if let Some(b) = proposed(r, c.usage, Some(c.section_mm2)).1 {
                if c.breaker_a > b + 1e-9 {
                    push("breaker", c.breaker_a, b);
                }
            }
            // Volets au compte incertain : au-delà du maximum, un avertissement et non une erreur.
            if lc.points_uncertain && !lc.overloaded {
                let counted = f64::from(lc.points);
                let (key, severity, limit) = match lc.max_points {
                    Some(m) if lc.points > m => {
                        ("shutter_points_max", Severity::Warning, f64::from(m))
                    }
                    _ => ("shutter_points", Severity::Advice, counted),
                };
                rep.push(r, key, severity, &name, counted, limit)
                    .at_circuit(panel, c);
            }
        }
    }
}

/// Logement contrôlé : un lot d'habitation, ou le projet entier sans lots.
struct Dwelling<'a> {
    lot_id: Option<ProjectId>,
    name: String,
    panels: Vec<&'a ElecPanel>,
    /// Appareils de ses pièces (tous ceux du projet sans lots), avec leur niveau.
    devices: Vec<(&'a Level, &'a ElecDevice)>,
    /// Surface des pièces, en m².
    area: f64,
    main_rooms: usize,
}

/// Lot de la pièce où se trouve un tableau, posé dans la pièce ou sur la face d'un de ses murs.
fn panel_lot(p: &Project, panel: &ElecPanel) -> Option<ProjectId> {
    let level = p.levels.iter().find(|l| l.id == panel.level_id)?;
    let d = PANEL_PROBE;
    [[0.0, 0.0], [d, 0.0], [-d, 0.0], [0.0, d], [0.0, -d]]
        .iter()
        .find_map(|o| {
            let q = [panel.point[0] + o[0], panel.point[1] + o[1]];
            level
                .rooms
                .iter()
                .find(|x| plancraft_geom::ceiling::contains(&x.polygon, q))
        })?
        .lot_id
}

/// Logements où un tableau ou un appareil est dessiné.
fn dwellings(p: &Project) -> Vec<Dwelling<'_>> {
    let build = |lot_id: Option<ProjectId>, label: Option<String>, panels: Vec<_>| {
        let rooms: Vec<&Room> = p
            .levels
            .iter()
            .flat_map(|l| &l.rooms)
            .filter(|x| lot_id.is_none() || x.lot_id == lot_id)
            .collect();
        let first: Option<&&ElecPanel> = panels.first();
        let mine = |l: &Level, d: &ElecDevice| {
            lot_id.is_none()
                || crate::elec::room_of(l, &p.wall_types, d)
                    .is_some_and(|id| rooms.iter().any(|x| x.id == id))
        };
        let devices = p
            .levels
            .iter()
            .flat_map(|l| l.electrical_devices.iter().map(move |d| (l, d)))
            .filter(|(l, d)| mine(l, d))
            .collect();
        Dwelling {
            lot_id,
            name: label
                .or_else(|| first.map(|x| x.name.clone()))
                .unwrap_or_else(|| p.name.clone()),
            devices,
            area: rooms
                .iter()
                .map(|x| plancraft_geom::slabs::area(&x.polygon) / 1e6)
                .sum(),
            main_rooms: rooms
                .iter()
                .filter(|x| x.usage.is_some() && crate::decency::main_room_candidate(x.usage))
                .count(),
            panels,
        }
    };
    let all = if p.lots.is_empty() {
        vec![build(None, None, p.electrical_panels.iter().collect())]
    } else {
        p.lots
            .iter()
            .filter(|l| l.kind == LotKind::Dwelling)
            .map(|l| {
                let panels = p
                    .electrical_panels
                    .iter()
                    .filter(|x| panel_lot(p, x) == Some(l.id))
                    .collect();
                let label = l.name.clone().unwrap_or_else(|| l.number.clone());
                build(Some(l.id), Some(label), panels)
            })
            .collect()
    };
    all.into_iter()
        .filter(|d| !d.panels.is_empty() || !d.devices.is_empty())
        .collect()
}

impl Dwelling<'_> {
    /// Circuits du logement qui servent l'un des usages donnés.
    fn circuits(&self, usages: &[CircuitUsage]) -> f64 {
        self.panels
            .iter()
            .flat_map(|x| &x.circuits)
            .filter(|c| usages.contains(&c.usage))
            .count() as f64
    }

    /// Ajoute l'écart `key` si `found` est sous `required`.
    fn at_least(
        &self,
        rep: &mut Report,
        r: &Resolved<'_>,
        key: &str,
        severity: Severity,
        found: f64,
        required: Option<f64>,
    ) {
        // Sans tableau, rien à compter : `panel_not_drawn` le dit.
        let Some(panel) = self.panels.first() else {
            return;
        };
        if let Some(min) = required.filter(|min| found + 1e-9 < *min) {
            let f = rep.push(r, key, severity, &self.name, found, min);
            f.lot_id = self.lot_id;
            f.level_id = Some(panel.level_id);
            f.panel_id = Some(panel.id);
        }
    }

    /// Conseil sur ce qui échappe au contrôle : aucun tableau, ou des points d'utilisation sur
    /// aucun circuit.
    fn not_covered(&self, p: &Project, r: &Resolved<'_>, rep: &mut Report) {
        let points: Vec<_> = self
            .devices
            .iter()
            .filter(|(_, d)| crate::elec_circuit::is_point(d.kind))
            .collect();
        let free: Vec<_> = points
            .iter()
            .filter(|(_, d)| circuit_of(p, d.id).is_none())
            .collect();
        let advice = Severity::Advice;
        if self.panels.is_empty() {
            let f = rep.push(r, "panel_not_drawn", advice, &self.name, 0.0, 1.0);
            f.lot_id = self.lot_id;
        } else if let Some((level, _)) = free.first() {
            let (on, all) = ((points.len() - free.len()) as f64, points.len() as f64);
            let f = rep.push(r, "unassigned_points", advice, &self.name, on, all);
            f.lot_id = self.lot_id;
            // Le niveau n'est donné que s'il est le même pour tous.
            f.level_id = Some(level.id).filter(|id| free.iter().all(|(l, _)| l.id == *id));
            f.object_ids = free.iter().map(|(_, d)| d.id).collect();
        }
    }
}

/// Circuits spécialisés du logement : cuisson et gros appareils.
fn check_dedicated_min(d: &Dwelling<'_>, r: &Resolved<'_>, rep: &mut Report) {
    let clause = severity(r, "mandatory_character");
    let cooking = d.circuits(&[CircuitUsage::Cooking]);
    let appliances = d.circuits(&APPLIANCES);
    d.at_least(
        rep,
        r,
        "cooking_circuits",
        clause,
        cooking,
        r.number("dedicated_cooking"),
    );
    d.at_least(
        rep,
        r,
        "appliance_circuits",
        clause,
        appliances,
        r.number("dedicated_large_appliances"),
    );
}

fn rcds(panel: &ElecPanel) -> impl Iterator<Item = &PanelEquipment> {
    panel.equipment.iter().filter(|e| {
        e.kind == PanelEquipmentKind::Rcd
            && e.sensitivity_ma.is_none_or(|s| s <= RCD_SENSITIVITY_MA)
    })
}

fn check_dwelling(d: &Dwelling<'_>, r: &Resolved<'_>, rep: &mut Report) {
    // Différentiels 30 mA, éventuellement par palier de surface.
    let mut min = r.number("rcd_min");
    for (area, step) in [
        ("rcd_area_medium_m2", "rcd_min_medium"),
        ("rcd_area_large_m2", "rcd_min_large"),
    ] {
        if let (Some(a), Some(m)) = (r.number(area), r.number(step)) {
            if d.area > a {
                min = Some(m);
            }
        }
    }
    let found = d.panels.iter().flat_map(|x| rcds(x)).count() as f64;
    d.at_least(
        rep,
        r,
        "rcd_count",
        severity(r, "rcd_scale_review"),
        found,
        min,
    );
    // Circuits d'éclairage : moins pour un petit logement (surface avant A5, pièces principales
    // dans la série 2024).
    let small = r
        .number("lighting_circuits_area_m2")
        .is_some_and(|a| d.area <= a)
        || r.number("lighting_single_circuit_max_main_rooms")
            .is_some_and(|n| d.main_rooms as f64 <= n);
    let min = r
        .number("lighting_circuits_min_small")
        .filter(|_| small)
        .or_else(|| r.number("lighting_circuits_min"));
    d.at_least(
        rep,
        r,
        "lighting_circuits",
        severity(r, "lighting_circuits_criterion"),
        d.circuits(&[CircuitUsage::Lighting]),
        min,
    );
}

fn check_rcds(p: &Project, panels: &[&ElecPanel], r: &Resolved<'_>, rep: &mut Report) {
    for panel in panels {
        for (rank, e) in rcds(panel).enumerate() {
            let served: Vec<_> = panel
                .circuits
                .iter()
                .filter(|c| c.rcd_id == Some(e.id))
                .collect();
            let n = served.len() as f64;
            if let Some(max) = r.number("rcd_max_circuits").filter(|max| n > *max) {
                let label = e.label.clone().unwrap_or_else(|| (rank + 1).to_string());
                let name = format!("{}, {label}", panel.name);
                let f = rep.push(r, "circuits_per_rcd", Severity::Error, &name, n, max);
                f.level_id = Some(panel.level_id);
                f.panel_id = Some(panel.id);
                f.object_ids = served.iter().flat_map(|c| c.devices.clone()).collect();
            }
        }
        for c in &panel.circuits {
            let param = match c.usage {
                CircuitUsage::Cooking => "rcd_type_cooking",
                CircuitUsage::WashingMachine => "rcd_type_washing_machine",
                _ => continue,
            };
            if text(r, param).is_none() {
                continue;
            }
            let kind = c
                .rcd_id
                .and_then(|id| panel.equipment.iter().find(|e| e.id == id))
                .and_then(|e| e.rcd_type);
            if !matches!(kind, Some(RcdType::A | RcdType::F)) {
                let name = circuit_name(p, panel, c);
                // Une autre solution peut être admise pour l'équipement : à vérifier.
                rep.push(r, "rcd_type", Severity::Warning, &name, 0.0, 1.0)
                    .at_circuit(panel, c);
            }
        }
    }
}

/// Contrôle complet du projet (ou d'un niveau) avec un référentiel donné.
pub fn check_with(p: &Project, refs: &Referential, level_id: Option<ProjectId>) -> CheckOutput {
    let shown = crate::phase::visible_project(p, Some(ViewPhase::Project));
    let original = p;
    let p: &Project = &shown;
    let mut rep = Report::default();
    let levels: Vec<&Level> = p
        .levels
        .iter()
        .filter(|l| level_id.is_none_or(|id| id == l.id))
        .collect();
    let panels: Vec<&ElecPanel> = p
        .electrical_panels
        .iter()
        .filter(|x| level_id.is_none_or(|id| id == x.level_id))
        .collect();
    let drawn = !p.electrical_panels.is_empty()
        || p.levels.iter().any(|l| !l.electrical_devices.is_empty());
    let rooms = rep.rule(p, refs, "rooms");
    let dedicated = rep.rule(p, refs, "dedicated");
    let circuits = rep.rule(p, refs, "circuits");
    let installation = rep.rule(p, refs, "installation");
    if !drawn {
        if let Some(r) = rooms
            .as_ref()
            .filter(|_| levels.iter().any(|l| !l.rooms.is_empty()))
        {
            rep.push(r, "not_drawn", Severity::Advice, "", 0.0, 1.0);
        }
    } else {
        let dwellings: Vec<Dwelling<'_>> = dwellings(p)
            .into_iter()
            .filter(|d| {
                d.panels
                    .iter()
                    .any(|x| level_id.is_none_or(|id| id == x.level_id))
                    || (d.panels.is_empty()
                        && d.devices
                            .iter()
                            .any(|(l, _)| level_id.is_none_or(|id| id == l.id)))
            })
            .collect();
        if let Some(r) = &rooms {
            check_rooms(p, &levels, r, &mut rep);
        }
        if let Some(r) = &dedicated {
            check_dedicated(p, &levels, r, rooms.as_ref(), &mut rep);
            for d in &dwellings {
                check_dedicated_min(d, r, &mut rep);
            }
        }
        if let Some(r) = &circuits {
            check_circuits(p, &panels, r, &mut rep);
            for d in &dwellings {
                d.not_covered(p, r, &mut rep);
            }
        }
        if let Some(r) = &installation {
            for d in &dwellings {
                check_dwelling(d, r, &mut rep);
            }
            check_rcds(p, &panels, r, &mut rep);
        }
    }
    // Une pièce réunie par une démolition n'existe que dans l'état projeté : rien à sélectionner.
    for f in &mut rep.findings {
        f.object_ids
            .retain(|id| crate::describe::find_object(original, *id).is_some());
    }
    CheckOutput {
        checked: drawn,
        edition: rooms.map_or_else(String::new, |r| r.version.source.version.clone()),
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
        Ok(check_with(p, ws.referential(), input.level_id))
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(ElecCheck)
}
