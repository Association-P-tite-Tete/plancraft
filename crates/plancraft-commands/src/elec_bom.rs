//! Nomenclature électrique (S08.5) : `elec.bom`.
//!
//! Lecture seule (INV-2) : appareils par type, regroupés par pièce, par circuit ou pour le
//! projet ; protections du tableau (disjoncteurs par calibre, équipements par sorte, calibre et
//! type) ; longueurs de câble par section. Le câble d'un circuit suit le chaînage de ses appareils
//! dans l'ordre du circuit (S08.3) : tableau, premier appareil, deuxième… Chaque tronçon compte
//! la distance de Manhattan en plan, plus l'écart d'altitude des niveaux quand le circuit change
//! d'étage, puis le total est majoré du coefficient (1,3 par défaut) pour les remontées, les
//! descentes et les chutes. Le tracé réel des gaines est hors périmètre (v2).
//!
//! Les mêmes quantités alimentent le moteur de métrés (S17.1, REQ-05) par [`circuit_lines`] :
//! catégories `electrical_cable` (ml) et `electrical_protection` (u) du lot électricité.

use std::collections::BTreeMap;

use plancraft_model::{ElecCircuit, ElecPanel, PanelEquipmentKind, Project, ProjectId, RcdType};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Example, Query, Registry};

/// Coefficient de majoration des longueurs de câble sans précision.
pub const DEFAULT_CABLE_FACTOR: f64 = 1.3;

fn snake<T: Serialize>(v: &T) -> String {
    serde_json::to_value(v)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// Regroupement des appareils (REQ-02).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BomGroupBy {
    Room,
    Circuit,
    #[default]
    Project,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BomInput {
    pub doc: String,
    /// `room`, `circuit` ou `project` (défaut).
    #[serde(default)]
    pub group_by: BomGroupBy,
    /// Majoration des longueurs de câble (défaut 1,3) : 1 = distance de Manhattan seule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1.0))]
    pub cable_factor: Option<f64>,
}

/// Groupe d'une ligne d'appareils ; absent pour le projet entier.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, JsonSchema)]
pub struct BomGroup {
    /// Pièce de l'appareil ; absente : hors pièce.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub room_id: Option<ProjectId>,
    /// Circuit de l'appareil ; absent : rattaché à aucun circuit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub circuit_id: Option<ProjectId>,
    /// Numéro du circuit dans son tableau.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub circuit_number: Option<u32>,
}

/// Quantité d'appareils d'un type (REQ-01).
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct BomDevice {
    /// Type d'appareil (`socket`, `switch`…).
    #[serde(rename = "type")]
    pub kind: String,
    /// Gamme : le modèle électrique n'en porte pas encore, toujours absente.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub range: Option<String>,
    /// Postes : un bloc de N prises compte N.
    pub qty: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<BomGroup>,
    /// Appareils comptés.
    pub device_ids: Vec<ProjectId>,
}

/// Protection du tableau (REQ-03) : disjoncteur par calibre, ou équipement.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct BomProtection {
    /// `breaker` (disjoncteur de circuit), `rcd` (interrupteur différentiel), `surge`, `ev`,
    /// `contactor` ou `comm`.
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rating_a: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rcd_type: Option<RcdType>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sensitivity_ma: Option<u32>,
    pub qty: u32,
}

/// Longueur de câble d'une section, majorée (REQ-04).
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct BomCable {
    pub section_mm2: f64,
    pub length_mm: f64,
}

/// Longueur de câble d'un circuit, majorée.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct BomCircuitCable {
    pub circuit_id: ProjectId,
    pub panel_id: ProjectId,
    pub number: u32,
    pub section_mm2: f64,
    pub length_mm: f64,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct BomOutput {
    pub devices: Vec<BomDevice>,
    pub protections: Vec<BomProtection>,
    /// Par section, de la plus petite à la plus grande.
    pub cables: Vec<BomCable>,
    /// Détail par circuit, dans l'ordre des tableaux puis des numéros.
    pub circuit_cables: Vec<BomCircuitCable>,
    pub cable_factor: f64,
}

pub struct ElecBom;
impl CommandInfo for ElecBom {
    type Input = BomInput;
    type Output = BomOutput;
    const NAME: &'static str = "elec.bom";
    const SUMMARY_KEY: &'static str = "elec-bom-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "invalid_input"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1"}"#,
        output: r#"{"devices": [], "protections": [], "cables": [], "circuit_cables": [], "cable_factor": 1.3}"#,
    }];
}

/// Point d'un appareil (plan + altitude du niveau), s'il existe encore.
fn device_point(p: &Project, id: ProjectId) -> Option<[f64; 3]> {
    p.levels.iter().find_map(|l| {
        l.electrical_devices
            .iter()
            .find(|d| d.id == id)
            .map(|d| [d.point[0], d.point[1], l.elevation])
    })
}

fn panel_point(p: &Project, panel: &ElecPanel) -> [f64; 3] {
    let z = p
        .levels
        .iter()
        .find(|l| l.id == panel.level_id)
        .map_or(0.0, |l| l.elevation);
    [panel.point[0], panel.point[1], z]
}

/// Longueur de câble d'un circuit, en mm, avant majoration : chaînage tableau puis appareils dans
/// l'ordre du circuit, distance de Manhattan entre deux points.
pub fn raw_length(p: &Project, panel: &ElecPanel, c: &ElecCircuit) -> f64 {
    let mut at = panel_point(p, panel);
    let mut total = 0.0;
    for q in c.devices.iter().filter_map(|id| device_point(p, *id)) {
        total += (q[0] - at[0]).abs() + (q[1] - at[1]).abs() + (q[2] - at[2]).abs();
        at = q;
    }
    total
}

/// Longueur majorée, arrondie au mm.
pub fn length(p: &Project, panel: &ElecPanel, c: &ElecCircuit, factor: f64) -> f64 {
    (raw_length(p, panel, c) * factor).round()
}

/// Clé d'un calibre (centièmes d'ampère) pour trier et regrouper.
fn key(v: Option<f64>) -> Option<i64> {
    v.map(|x| (x * 100.0).round() as i64)
}

/// Protections de tous les tableaux, regroupées (REQ-03).
pub fn protections(p: &Project) -> Vec<BomProtection> {
    type K = (u8, String, Option<i64>, Option<String>, Option<u32>);
    let mut acc: BTreeMap<K, BomProtection> = BTreeMap::new();
    let mut add = |order: u8, prot: BomProtection| {
        let k = (
            order,
            prot.kind.clone(),
            key(prot.rating_a),
            prot.rcd_type.map(|t| snake(&t)),
            prot.sensitivity_ma,
        );
        acc.entry(k)
            .and_modify(|e| e.qty += 1)
            .or_insert(BomProtection { qty: 1, ..prot });
    };
    for panel in &p.electrical_panels {
        for e in &panel.equipment {
            let order = if e.kind == PanelEquipmentKind::Rcd {
                0
            } else {
                2
            };
            add(
                order,
                BomProtection {
                    kind: snake(&e.kind),
                    rating_a: e.rating_a,
                    rcd_type: e.rcd_type,
                    sensitivity_ma: e.sensitivity_ma,
                    qty: 1,
                },
            );
        }
        for c in &panel.circuits {
            add(
                1,
                BomProtection {
                    kind: "breaker".into(),
                    rating_a: Some(c.breaker_a),
                    rcd_type: None,
                    sensitivity_ma: None,
                    qty: 1,
                },
            );
        }
    }
    acc.into_values().collect()
}

/// Sorte de ligne de métré d'une protection : `breaker_20a`, `rcd_a_30ma_40a`…
pub fn protection_kind(prot: &BomProtection) -> String {
    let mut s = prot.kind.clone();
    if let Some(t) = prot.rcd_type {
        s.push('_');
        s.push_str(&snake(&t).to_lowercase());
    }
    if let Some(m) = prot.sensitivity_ma {
        s.push_str(&format!("_{m}ma"));
    }
    if let Some(a) = prot.rating_a {
        s.push_str(&format!("_{}a", fmt_num(a)));
    }
    s
}

/// Nombre sans zéros inutiles, point décimal remplacé par `p` (`2.5` → `2p5`).
pub fn fmt_num(v: f64) -> String {
    let s = format!("{}", (v * 100.0).round() / 100.0);
    s.replace('.', "p")
}

/// Ligne de câble ou de protection pour le moteur de métrés (REQ-05).
pub struct CircuitLine {
    pub category: &'static str,
    /// Identifiant de l'objet d'origine (circuit ou équipement).
    pub object: ProjectId,
    pub kind: String,
    /// Quantité : mètres de câble ou 1 protection.
    pub quantity: f64,
    pub level_id: ProjectId,
}

/// Lignes de métré électriques des tableaux : câble par circuit (majoré du coefficient par
/// défaut), disjoncteur par circuit, équipements du tableau.
pub fn circuit_lines(p: &Project) -> Vec<CircuitLine> {
    let mut out = Vec::new();
    for panel in &p.electrical_panels {
        for e in &panel.equipment {
            let prot = BomProtection {
                kind: snake(&e.kind),
                rating_a: e.rating_a,
                rcd_type: e.rcd_type,
                sensitivity_ma: e.sensitivity_ma,
                qty: 1,
            };
            out.push(CircuitLine {
                category: "electrical_protection",
                object: e.id,
                kind: protection_kind(&prot),
                quantity: 1.0,
                level_id: panel.level_id,
            });
        }
        for c in &panel.circuits {
            let prot = BomProtection {
                kind: "breaker".into(),
                rating_a: Some(c.breaker_a),
                rcd_type: None,
                sensitivity_ma: None,
                qty: 1,
            };
            out.push(CircuitLine {
                category: "electrical_protection",
                object: c.id,
                kind: protection_kind(&prot),
                quantity: 1.0,
                level_id: panel.level_id,
            });
            let len = length(p, panel, c, DEFAULT_CABLE_FACTOR);
            if len > 0.0 {
                out.push(CircuitLine {
                    category: "electrical_cable",
                    object: c.id,
                    kind: format!("cable_{}mm2", fmt_num(c.section_mm2)),
                    quantity: len / 1000.0,
                    level_id: panel.level_id,
                });
            }
        }
    }
    out
}

impl Query<Workspace> for ElecBom {
    fn run(&self, input: BomInput, ws: &Workspace) -> Result<BomOutput, CommandError> {
        let factor = input.cable_factor.unwrap_or(DEFAULT_CABLE_FACTOR);
        if !factor.is_finite() || factor < 1.0 {
            return Err(CommandError::new(crate::codes::INVALID_INPUT)
                .param("command", Self::NAME.to_owned())
                .param("field", "/cable_factor".to_owned())
                .at("/cable_factor"));
        }
        let p = &ws.doc(&input.doc)?.project;

        // Appareils (REQ-01, REQ-02).
        let mut acc: BTreeMap<(Option<BomGroup>, String), (u32, Vec<ProjectId>)> = BTreeMap::new();
        for level in &p.levels {
            for d in &level.electrical_devices {
                let group = match input.group_by {
                    BomGroupBy::Project => None,
                    BomGroupBy::Room => Some(BomGroup {
                        room_id: crate::elec::room_of(level, &p.wall_types, d),
                        ..BomGroup::default()
                    }),
                    BomGroupBy::Circuit => {
                        let c = crate::elec_circuit::circuit_of(p, d.id).map(|(_, c)| c);
                        Some(BomGroup {
                            circuit_id: c.map(|c| c.id),
                            circuit_number: c.map(|c| c.number),
                            ..BomGroup::default()
                        })
                    }
                };
                let e = acc.entry((group, snake(&d.kind))).or_default();
                e.0 += d.quantity.max(1);
                e.1.push(d.id);
            }
        }
        let devices = acc
            .into_iter()
            .map(|((group, kind), (qty, device_ids))| BomDevice {
                kind,
                range: None,
                qty,
                group,
                device_ids,
            })
            .collect();

        // Câbles (REQ-04).
        let mut circuit_cables = Vec::new();
        let mut by_section: BTreeMap<i64, BomCable> = BTreeMap::new();
        for panel in &p.electrical_panels {
            let mut circuits: Vec<&ElecCircuit> = panel.circuits.iter().collect();
            circuits.sort_by_key(|c| c.number);
            for c in circuits {
                let len = length(p, panel, c, factor);
                circuit_cables.push(BomCircuitCable {
                    circuit_id: c.id,
                    panel_id: panel.id,
                    number: c.number,
                    section_mm2: c.section_mm2,
                    length_mm: len,
                });
                if len > 0.0 {
                    by_section
                        .entry(key(Some(c.section_mm2)).unwrap_or_default())
                        .or_insert(BomCable {
                            section_mm2: c.section_mm2,
                            length_mm: 0.0,
                        })
                        .length_mm += len;
                }
            }
        }
        Ok(BomOutput {
            devices,
            protections: protections(p),
            cables: by_section.into_values().collect(),
            circuit_cables,
            cable_factor: factor,
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_query(ElecBom)?;
    Ok(())
}
