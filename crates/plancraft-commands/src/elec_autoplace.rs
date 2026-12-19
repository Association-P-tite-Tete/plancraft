//! Placement automatique des prises, points lumineux et commandes (S08.6) : `elec.autoplace`.
//!
//! Pour chaque pièce visée, les minimums viennent de la règle `<pays>.electrical.rooms` en
//! vigueur à la date de référence du projet (INV-7), comme pour `elec.check` (S08.4). Les
//! appareils déjà posés sont comptés et jamais déplacés (REQ-02) ; seule la différence est posée.
//!
//! Heuristique déterministe (même entrée, même sortie) :
//! - prises : emplacements candidats tous les [`STEP`] mm le long des faces de mur qui bordent la
//!   pièce, à plus de [`CORNER_CLEARANCE`] mm des bouts de mur, hors baies (fenêtres et portes à
//!   [`OPENING_CLEARANCE`] mm près) et hors débattement des portes (une largeur de porte de part et
//!   d'autre sur la face où elle s'ouvre) ; les prises sont réparties à intervalles réguliers le
//!   long de la suite des candidats, à [`MIN_SPACING`] mm au moins de tout autre appareil
//!   (REQ-03). En cuisine, les prises du plan de travail passent d'abord, à
//!   [`WORKTOP_SOCKET_HEIGHT`] mm ;
//! - points lumineux : au plafond, au point d'étiquette de la pièce ou à son centre ;
//! - commandes : une près de chaque porte de la pièce, côté poignée (à l'opposé des paumelles), à
//!   [`SWITCH_FROM_DOOR`] mm du bord du tableau, sur la face tournée vers la pièce (REQ-04).
//!
//! Une pièce trop petite reçoit ce qui tient et l'avertissement `insufficient_wall_space`
//! (REQ-07). Toute la pose s'annule en une étape (REQ-06).

use plancraft_geom::WallFrame;
use plancraft_model::{
    ElecAnchor, ElecDevice, ElecKind, HingeSide, Level, Project, ProjectId, Room, WallSide,
};
use plancraft_rules::Referential;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::elec_check::{is_control, is_light, is_socket, room_devices, room_requirements};
use crate::file::Warning;
use crate::project::Workspace;
use crate::room::{CommandSequence, SequenceInput};
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Registry};

/// Pas des emplacements candidats le long des faces de mur, en mm.
pub const STEP: f64 = 100.0;
/// Distance minimale aux bouts d'un mur, en mm.
pub const CORNER_CLEARANCE: f64 = 300.0;
/// Marge autour d'une baie, en mm.
pub const OPENING_CLEARANCE: f64 = 100.0;
/// Écart minimal entre deux appareils muraux posés, en mm.
pub const MIN_SPACING: f64 = 500.0;
/// Hauteur d'axe des prises du plan de travail, en mm.
pub const WORKTOP_SOCKET_HEIGHT: f64 = 1100.0;
/// Distance entre le bord du tableau de la porte et la commande, en mm.
pub const SWITCH_FROM_DOOR: f64 = 150.0;
/// Recul pour savoir de quel côté d'une face est la pièce, en mm.
const PROBE: f64 = 10.0;

/// Sorte d'appareil posable.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum AutoKind {
    Socket,
    Light,
    Switch,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AutoplaceInput {
    pub doc: String,
    /// Pièces visées ; absentes : toutes les pièces du projet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room_ids: Option<Vec<ProjectId>>,
    /// Sortes posées ; absentes : prises, points lumineux et commandes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kinds: Option<Vec<AutoKind>>,
    /// Identifiants imposés, dans l'ordre de pose (rejeu) ; par défaut des nouveaux.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_ids: Option<Vec<ProjectId>>,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct Placed {
    pub device_id: ProjectId,
    pub room_id: ProjectId,
    #[serde(rename = "type")]
    pub kind: AutoKind,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct AutoplaceOutput {
    pub placed: Vec<Placed>,
    /// `insufficient_wall_space` par pièce trop petite ; `rule_unverified` si la règle n'est pas
    /// vérifiée ; `rule_missing_for_country` sans règle.
    pub warnings: Vec<Warning>,
}

pub struct ElecAutoplace;
impl CommandInfo for ElecAutoplace {
    type Input = AutoplaceInput;
    type Output = AutoplaceOutput;
    const NAME: &'static str = "elec.autoplace";
    const SUMMARY_KEY: &'static str = "elec-autoplace-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "room_not_found"];
}

fn warning(code: &str, key: &str, params: &[(&str, String)]) -> Warning {
    let mut m = serde_json::Map::new();
    for (k, v) in params {
        m.insert((*k).to_owned(), Value::String(v.clone()));
    }
    Warning {
        code: code.to_owned(),
        message_key: key.to_owned(),
        params: m,
    }
}

/// Emplacement mural candidat.
#[derive(Debug, Clone, Copy)]
struct Spot {
    wall_id: ProjectId,
    side: WallSide,
    t: f64,
    point: [f64; 2],
}

fn contains(room: &Room, q: [f64; 2]) -> bool {
    plancraft_geom::ceiling::contains(&room.polygon, q)
}

/// Décalage de la face `side` vers l'extérieur du mur (vers la pièce de ce côté).
fn outward(f: &WallFrame, side: WallSide) -> [f64; 2] {
    match side {
        WallSide::Left => [f.n[0], f.n[1]],
        WallSide::Right => [-f.n[0], -f.n[1]],
    }
}

fn probe(f: &WallFrame, side: WallSide, q: [f64; 2]) -> [f64; 2] {
    let o = outward(f, side);
    [q[0] + o[0] * PROBE, q[1] + o[1] * PROBE]
}

/// Faces de mur qui bordent la pièce : (rang du mur, côté).
fn faces(p: &Project, level: &Level, room: &Room) -> Vec<(usize, WallSide)> {
    let mut out = Vec::new();
    for (i, w) in level.walls.iter().enumerate() {
        let f = WallFrame::of(w, &p.wall_types);
        let mid = w.length() / 2.0;
        for side in [WallSide::Left, WallSide::Right] {
            let q = f.at(mid, f.face(side));
            if contains(room, probe(&f, side, q)) {
                out.push((i, side));
            }
        }
    }
    out
}

/// Intervalles interdits le long d'une face (baies, débattements).
fn blocked(level: &Level, wi: usize, side: WallSide) -> Vec<(f64, f64)> {
    let w = &level.walls[wi];
    w.openings
        .iter()
        .flat_map(|o| {
            let (a, b) = (o.offset, o.offset + o.width);
            let mut v = vec![(a - OPENING_CLEARANCE, b + OPENING_CLEARANCE)];
            if !o.kind.is_window() && o.opens_to == side {
                v.push((
                    a - o.width - OPENING_CLEARANCE,
                    b + o.width + OPENING_CLEARANCE,
                ));
            }
            v
        })
        .collect()
}

/// Emplacements candidats de la pièce, dans l'ordre des murs puis le long de chaque face.
fn spots(p: &Project, level: &Level, room: &Room) -> Vec<Spot> {
    let mut out = Vec::new();
    for (wi, side) in faces(p, level, room) {
        let w = &level.walls[wi];
        let f = WallFrame::of(w, &p.wall_types);
        let len = w.length();
        let bad = blocked(level, wi, side);
        let mut t = CORNER_CLEARANCE;
        while t <= len - CORNER_CLEARANCE + 1e-9 {
            let q = f.at(t, f.face(side));
            if !bad.iter().any(|(a, b)| t >= *a && t <= *b) && contains(room, probe(&f, side, q)) {
                out.push(Spot {
                    wall_id: w.id,
                    side,
                    t,
                    point: q,
                });
            }
            t += STEP;
        }
    }
    out
}

fn dist(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Choisit `n` emplacements répartis, loin des points `taken` ; rend ceux qui tiennent.
fn spread(spots: &[Spot], n: usize, taken: &mut Vec<[f64; 2]>) -> Vec<Spot> {
    let mut chosen = Vec::new();
    if n == 0 || spots.is_empty() {
        return chosen;
    }
    let free =
        |s: &Spot, taken: &[[f64; 2]]| taken.iter().all(|q| dist(*q, s.point) >= MIN_SPACING);
    for k in 0..n {
        let target = ((k as f64 + 0.5) * spots.len() as f64 / n as f64) as usize;
        // Le plus proche de la cible (dans l'ordre des candidats) qui reste libre.
        let pick = (0..spots.len())
            .flat_map(|d| [target.checked_add(d), target.checked_sub(d)])
            .flatten()
            .filter(|&i| i < spots.len())
            .find(|&i| free(&spots[i], taken));
        if let Some(i) = pick {
            taken.push(spots[i].point);
            chosen.push(spots[i]);
        }
    }
    chosen
}

/// Point intérieur de la pièce pour un point lumineux.
fn light_point(room: &Room) -> Option<[f64; 2]> {
    if let Some(q) = room.label_point.filter(|q| contains(room, *q)) {
        return Some(q);
    }
    let ring = room.polygon.first()?;
    let n = ring.len() as f64;
    let c = [
        ring.iter().map(|q| q[0]).sum::<f64>() / n,
        ring.iter().map(|q| q[1]).sum::<f64>() / n,
    ];
    contains(room, c).then_some(c)
}

/// Emplacements de commande près des portes de la pièce, côté poignée.
fn door_switches(p: &Project, level: &Level, room: &Room) -> Vec<Spot> {
    let mut out = Vec::new();
    for w in &level.walls {
        let f = WallFrame::of(w, &p.wall_types);
        for o in w.openings.iter().filter(|o| !o.kind.is_window()) {
            let t = match o.hinge_side {
                HingeSide::Start => o.offset + o.width + SWITCH_FROM_DOOR,
                HingeSide::End => o.offset - SWITCH_FROM_DOOR,
            }
            .clamp(0.0, w.length());
            for side in [WallSide::Left, WallSide::Right] {
                let q = f.at(t, f.face(side));
                if contains(room, probe(&f, side, q)) {
                    out.push(Spot {
                        wall_id: w.id,
                        side,
                        t,
                        point: q,
                    });
                }
            }
        }
    }
    out
}

/// Appareil mural accroché à l'emplacement `s`.
fn wall_device(id: ProjectId, kind: ElecKind, s: &Spot, height: Option<f64>) -> ElecDevice {
    ElecDevice {
        id,
        kind,
        point: s.point,
        height: height.unwrap_or_else(|| crate::elec::entry(kind).height.unwrap_or(0.0)),
        suspension: 0.0,
        quantity: 1,
        rotation_deg: 0.0,
        wall: Some(ElecAnchor {
            wall_id: s.wall_id,
            offset: s.t,
            side: s.side,
        }),
    }
}

impl Mutation<Workspace> for ElecAutoplace {
    fn run(
        &self,
        input: AutoplaceInput,
        ws: &mut Workspace,
    ) -> Result<Done<AutoplaceOutput>, CommandError> {
        let p0 = &ws.doc(&input.doc)?.project;
        if let Some(ids) = &input.room_ids {
            for (i, id) in ids.iter().enumerate() {
                if !p0
                    .levels
                    .iter()
                    .any(|l| l.rooms.iter().any(|r| r.id == *id))
                {
                    return Err(CommandError::new("room_not_found")
                        .param("room_id", id.to_string())
                        .at(format!("/room_ids/{i}")));
                }
            }
        }
        let mut imposed = input.device_ids.clone().unwrap_or_default().into_iter();
        let mut next_id = || imposed.next().unwrap_or_else(|| ws.new_id());
        let wanted = |k: AutoKind| input.kinds.as_ref().is_none_or(|v| v.contains(&k));
        let mut warnings = Vec::new();
        let rule = match Referential::builtin().find(
            &p0.locale.jurisdiction,
            "electrical",
            "rooms",
            p0.reference_date(),
        ) {
            Ok(r) => {
                if let Some(w) = r.warning() {
                    warnings.push(warning(
                        &w.code,
                        "warning-rule-unverified",
                        &[("rule_id", w.rule_id)],
                    ));
                }
                Some(r)
            }
            Err(_) => {
                let id = format!("{}.electrical.rooms", p0.locale.jurisdiction.to_lowercase());
                warnings.push(warning(
                    "rule_missing_for_country",
                    "warning-rule-missing-for-country",
                    &[("rule_id", id)],
                ));
                None
            }
        };

        // Calcul de la pose, niveau par niveau, sans rien changer.
        let mut plan: Vec<(usize, Vec<ElecDevice>)> = Vec::new();
        let mut placed = Vec::new();
        if let Some(r) = &rule {
            for (li, level) in p0.levels.iter().enumerate() {
                let mut new_devices = Vec::new();
                let mut taken: Vec<[f64; 2]> = level
                    .electrical_devices
                    .iter()
                    .filter(|d| {
                        d.wall.is_some()
                            || crate::elec::entry(d.kind).mounting == crate::elec::Mounting::Wall
                    })
                    .map(|d| d.point)
                    .collect();
                for room in level.rooms.iter().filter(|x| {
                    input
                        .room_ids
                        .as_ref()
                        .is_none_or(|ids| ids.contains(&x.id))
                }) {
                    let area = plancraft_geom::slabs::area(&room.polygon) / 1e6;
                    let (sockets, worktop, lights, controls) =
                        room_requirements(r, room.usage, area);
                    let existing = room_devices(p0, level, room.id);
                    let count = |f: &dyn Fn(&ElecDevice) -> bool, sockets: bool| -> f64 {
                        existing
                            .iter()
                            .filter(|d| f(d))
                            .map(|d| {
                                if sockets {
                                    crate::elec_check::socket_count(r, d.quantity)
                                } else {
                                    f64::from(d.quantity.max(1))
                                }
                            })
                            .sum()
                    };
                    let missing = |req: Option<f64>, have: f64| -> usize {
                        req.map_or(0, |q| (q - have).max(0.0).ceil() as usize)
                    };
                    let mut short = false;
                    let mut push = |d: ElecDevice, kind: AutoKind, out: &mut Vec<ElecDevice>| {
                        placed.push(Placed {
                            device_id: d.id,
                            room_id: room.id,
                            kind,
                        });
                        out.push(d);
                    };
                    if wanted(AutoKind::Socket) {
                        let candidates = spots(p0, level, room);
                        let have_worktop = count(
                            &|d| {
                                is_socket(d.kind)
                                    && d.height >= crate::elec_check::WORKTOP_SOCKET_MIN_HEIGHT
                            },
                            true,
                        );
                        let n_worktop = missing(worktop, have_worktop);
                        let n_all = missing(sockets, count(&|d| is_socket(d.kind), true));
                        let first = spread(&candidates, n_worktop, &mut taken);
                        short |= first.len() < n_worktop;
                        for s in &first {
                            let d = wall_device(
                                next_id(),
                                ElecKind::Socket,
                                s,
                                Some(WORKTOP_SOCKET_HEIGHT),
                            );
                            push(d, AutoKind::Socket, &mut new_devices);
                        }
                        let rest = n_all.saturating_sub(first.len());
                        let more = spread(&candidates, rest, &mut taken);
                        short |= more.len() < rest;
                        for s in &more {
                            let d = wall_device(next_id(), ElecKind::Socket, s, None);
                            push(d, AutoKind::Socket, &mut new_devices);
                        }
                    }
                    if wanted(AutoKind::Light) {
                        let n = missing(lights, count(&|d| is_light(d.kind), false));
                        if let Some(c) = light_point(room) {
                            for k in 0..n {
                                let q = [c[0] + 300.0 * k as f64, c[1]];
                                let mut d = ElecDevice {
                                    id: next_id(),
                                    kind: ElecKind::CeilingLight,
                                    point: q,
                                    height: 0.0,
                                    suspension: 0.0,
                                    quantity: 1,
                                    rotation_deg: 0.0,
                                    wall: None,
                                };
                                (d.height, d.suspension) =
                                    crate::elec::heights(Self::NAME, p0, level, &d, None, None)?;
                                push(d, AutoKind::Light, &mut new_devices);
                            }
                        } else {
                            short |= n > 0;
                        }
                    }
                    if wanted(AutoKind::Switch) {
                        let doors = door_switches(p0, level, room);
                        let have = count(&|d| is_control(d.kind), false);
                        let required = controls.map(|c| c.max(doors.len() as f64));
                        let mut n = missing(required, have);
                        // D'abord près des portes qui n'ont pas déjà une commande.
                        for s in &doors {
                            if n == 0 {
                                break;
                            }
                            let near = existing.iter().any(|d| {
                                is_control(d.kind) && dist(d.point, s.point) < MIN_SPACING
                            });
                            if near {
                                continue;
                            }
                            taken.push(s.point);
                            let d = wall_device(next_id(), ElecKind::Switch, s, None);
                            push(d, AutoKind::Switch, &mut new_devices);
                            n -= 1;
                        }
                        if n > 0 {
                            let candidates = spots(p0, level, room);
                            let more = spread(&candidates, n, &mut taken);
                            short |= more.len() < n;
                            for s in &more {
                                let d = wall_device(next_id(), ElecKind::Switch, s, None);
                                push(d, AutoKind::Switch, &mut new_devices);
                            }
                        }
                    }
                    if short {
                        warnings.push(warning(
                            "insufficient_wall_space",
                            "warning-insufficient-wall-space",
                            &[("room_id", room.id.to_string())],
                        ));
                    }
                }
                if !new_devices.is_empty() {
                    plan.push((li, new_devices));
                }
            }
        }

        // Pose et annulation groupée (REQ-06).
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let mut steps = Vec::new();
        for (li, devices) in plan {
            let level = &mut p.levels[li];
            steps.push(crate::elec::restore_inverse(
                input.doc.clone(),
                level.id,
                level.electrical_devices.clone(),
            ));
            level.electrical_devices.extend(devices);
        }
        let inverse = if steps.is_empty() {
            // Rien posé : l'annulation remet le premier niveau tel quel.
            let level = &p.levels[0];
            crate::elec::restore_inverse(
                input.doc.clone(),
                level.id,
                level.electrical_devices.clone(),
            )
        } else if steps.len() == 1 {
            steps.pop().expect("une étape")
        } else {
            Inverse::new(
                CommandSequence::NAME,
                SequenceInput {
                    doc: input.doc.clone(),
                    steps,
                },
            )
        };
        Ok(Done {
            output: AutoplaceOutput { placed, warnings },
            inverse,
        })
    }

    fn recorded_input(&self, input: &Value, output: &AutoplaceOutput) -> Value {
        let mut v = input.clone();
        v["device_ids"] = Self::ids(output).into();
        v
    }
}

impl ElecAutoplace {
    fn ids(output: &AutoplaceOutput) -> Vec<String> {
        output
            .placed
            .iter()
            .map(|x| x.device_id.to_string())
            .collect()
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(ElecAutoplace)?;
    Ok(())
}
