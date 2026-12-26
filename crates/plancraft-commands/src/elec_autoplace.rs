//! Placement automatique des prises, points lumineux et commandes (S08.6) : `elec.autoplace`.
//!
//! Pour chaque pièce visée, les minimums sont ceux que contrôle `elec.check` (S08.4) : même règle
//! `<pays>.electrical.rooms`, même date de référence (INV-7), même décompte. Les appareils déjà
//! posés sont comptés et jamais déplacés (REQ-02) ; seule la différence est posée. Le projet est
//! lu dans son état projeté : rien n'est accroché à un mur démoli.
//!
//! Heuristique déterministe (même entrée, même sortie) :
//! - prises : emplacements candidats tous les [`STEP`] mm le long des faces de mur qui bordent la
//!   pièce, à plus de [`CORNER_CLEARANCE`] mm d'un angle, hors baies (à [`OPENING_CLEARANCE`] mm
//!   près), hors logement d'une porte à galandage, hors débattement des portes et hors des meubles,
//!   objets et appareils posés contre le mur à cette hauteur ; elles sont réparties à intervalles réguliers le long des candidats, à
//!   [`MIN_SPACING`] mm de tout autre appareil mural, puis à [`TIGHT_SPACING`] mm si la place
//!   manque (REQ-03). En cuisine, les prises du plan de travail passent d'abord, au-dessus des
//!   meubles bas s'il y en a ; les autres les y rejoignent quand les meubles prennent le bas des
//!   murs. Dans une salle d'eau, les plus éloignées des objets posés d'abord :
//!   les volumes restent à contrôler (hors périmètre) ;
//! - points lumineux : au plafond, au milieu de la pièce ;
//! - commandes : une près de chaque porte de la pièce, côté poignée, à [`SWITCH_FROM_DOOR`] mm du
//!   bord du tableau (REQ-04). Dans une circulation (couloir, entrée, véranda, rangement), une commande
//!   sert les portes à moins de [`HALL_REACH`] mm. Une pièce à plusieurs commandes reçoit des va-et-vient.
//!
//! Une pièce trop petite reçoit ce qui tient et l'avertissement `insufficient_wall_space`
//! (REQ-07). Une pièce sans usage ne reçoit que le minimum commun (`room_usage_undefined`) ; une pose
//! dans une salle d'eau rappelle que ses volumes ne sont pas contrôlés
//! (`bathroom_zones_unchecked`). Toute la pose s'annule en une étape (REQ-06).

use plancraft_geom::WallFrame;
use plancraft_model::{
    CabinetKind, ElecAnchor, ElecDevice, ElecKind, HingeSide, Level, Opening, OpeningKind, Project,
    ProjectId, Room, RoomUsage, ViewPhase, Wall, WallSide,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::elec::{entry, Mounting};
use crate::elec_check::{cooks, is_control, room_count, room_needs, Need};
use crate::file::Warning;
use crate::project::Workspace;
use crate::room::{CommandSequence, SequenceInput};
use crate::{CommandError, CommandInfo, Done, Example, Inverse, Mutation, Registry};

/// Pas des emplacements candidats le long des faces de mur, en mm.
pub const STEP: f64 = 100.0;
/// Distance minimale à un angle de la pièce, en mm.
pub const CORNER_CLEARANCE: f64 = 200.0;
/// Marge autour d'une baie, en mm.
pub const OPENING_CLEARANCE: f64 = 100.0;
/// Écart voulu entre deux appareils muraux, en mm.
pub const MIN_SPACING: f64 = 500.0;
/// Écart accepté quand la place manque, en mm.
pub const TIGHT_SPACING: f64 = 200.0;
/// Hauteur d'axe des prises du plan de travail, en mm.
pub const WORKTOP_SOCKET_HEIGHT: f64 = 1100.0;
/// Distance entre le bord du tableau de la porte et la commande, en mm.
pub const SWITCH_FROM_DOOR: f64 = 150.0;
/// Portée d'une commande dans une circulation, en mm : les portes voisines s'en servent.
pub const HALL_REACH: f64 = 2000.0;
/// Hauteur libre à garder au-dessus d'un appareil mural (dessous de rampant), en mm.
const HEADROOM: f64 = 100.0;
/// Recul pour savoir de quel côté d'une face est la pièce, en mm.
const PROBE: f64 = 10.0;
/// Marge autour d'un meuble : un emplacement plus près est derrière lui, en mm.
const FURNITURE_CLEARANCE: f64 = 100.0;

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
    /// Document visé.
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
    /// `insufficient_wall_space` par pièce trop petite (`room_id`, `room`) ; `rule_unverified` si
    /// la règle n'est pas vérifiée ; `rule_missing_for_country` sans règle ; `room_usage_undefined`
    /// (`rooms`) : pièces sans usage, limitées au minimum commun ; `bathroom_zones_unchecked`
    /// (`rooms`) : salles d'eau qui reçoivent un appareil, distances non contrôlées.
    pub warnings: Vec<Warning>,
}

pub struct ElecAutoplace;
impl CommandInfo for ElecAutoplace {
    type Input = AutoplaceInput;
    type Output = AutoplaceOutput;
    const NAME: &'static str = "elec.autoplace";
    const SUMMARY_KEY: &'static str = "elec-autoplace-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "room_not_found", "invalid_input"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "kinds": ["socket", "light"]}"#,
        output: r#"{"placed": [], "warnings": [{"code": "rule_unverified", "message_key": "warning-rule-unverified", "params": {"rule_id": "fr.electrical.rooms"}}]}"#,
    }];
}

fn warning(code: &str, key: &str, params: &[(&str, String)]) -> Warning {
    Warning {
        code: code.to_owned(),
        message_key: key.to_owned(),
        params: params
            .iter()
            .map(|(k, v)| ((*k).to_owned(), Value::String(v.clone())))
            .collect(),
    }
}

/// Emplacement mural candidat.
#[derive(Debug, Clone, Copy)]
struct Spot {
    wall_id: ProjectId,
    side: WallSide,
    t: f64,
    point: [f64; 2],
    /// Direction de la pièce, depuis la face.
    out: [f64; 2],
}

/// Point mural pris par un appareil, et la direction où il regarde.
#[derive(Debug, Clone, Copy)]
struct Taken {
    point: [f64; 2],
    out: [f64; 2],
}

impl Taken {
    /// L'emplacement est-il à `gap` mm au moins ? Un appareil posé dos à dos, sur l'autre face du
    /// mur, ne gêne pas.
    fn leaves(&self, s: &Spot, gap: f64) -> bool {
        let v = [s.point[0] - self.point[0], s.point[1] - self.point[1]];
        let dot = |a: [f64; 2]| a[0] * self.out[0] + a[1] * self.out[1];
        (dot(s.out) < -0.5 && dot(v) < -1.0) || dist(s.point, self.point) >= gap
    }
}

impl From<&Spot> for Taken {
    fn from(s: &Spot) -> Self {
        Self {
            point: s.point,
            out: s.out,
        }
    }
}

/// Secteur balayé par un vantail : paumelles, longueur, sens d'ouverture.
struct Swing {
    hinge: [f64; 2],
    leaf: f64,
    toward: [f64; 2],
}

impl Swing {
    fn covers(&self, q: [f64; 2]) -> bool {
        let v = [q[0] - self.hinge[0], q[1] - self.hinge[1]];
        v[0] * self.toward[0] + v[1] * self.toward[1] > -1.0 && v[0].hypot(v[1]) <= self.leaf
    }
}

/// Meuble, objet ou appareil posé : emprise en plan, du dessous au dessus.
struct Obstacle {
    corners: [[f64; 2]; 4],
    low: f64,
    high: f64,
}

impl Obstacle {
    /// Cache-t-il un appareil mural posé en `q` à `height` mm du sol, sur une face tournée vers
    /// `out` ? Un meuble tout entier de l'autre côté de la face est dans la pièce voisine.
    fn hides(&self, q: [f64; 2], out: [f64; 2], height: f64) -> bool {
        let ahead = |c: &[f64; 2]| (c[0] - q[0]) * out[0] + (c[1] - q[1]) * out[1] > 0.0;
        if !self.corners.iter().any(ahead) {
            return false;
        }
        let [a, b, _, d] = self.corners;
        // Position de `q` le long d'un côté, marge comprise.
        let within = |e: [f64; 2]| {
            let (u, v) = ([e[0] - a[0], e[1] - a[1]], [q[0] - a[0], q[1] - a[1]]);
            let len = u[0].hypot(u[1]).max(1e-9);
            let t = (u[0] * v[0] + u[1] * v[1]) / len;
            (-FURNITURE_CLEARANCE..=len + FURNITURE_CLEARANCE).contains(&t)
        };
        (self.low..=self.high).contains(&height) && within(b) && within(d)
    }
}

/// Pièce à équiper, dans son niveau.
struct Site<'a> {
    p: &'a Project,
    level: &'a Level,
    room: &'a Room,
    /// Hauteur sous plafond du niveau.
    flat: f64,
    swings: Vec<Swing>,
    obstacles: Vec<Obstacle>,
}

/// Porte vue d'une pièce : son mur, elle-même, la face tournée vers la pièce.
type Door<'a> = (&'a Wall, &'a Opening, WallSide);

const SIDES: [WallSide; 2] = [WallSide::Left, WallSide::Right];

/// Normale de la face `side`, vers l'extérieur du mur.
fn outward(f: &WallFrame, side: WallSide) -> [f64; 2] {
    match side {
        WallSide::Left => [f.n[0], f.n[1]],
        WallSide::Right => [-f.n[0], -f.n[1]],
    }
}

/// Point juste devant la position `t` de la face `side`, doublage compris.
fn in_front(w: &Wall, f: &WallFrame, side: WallSide, t: f64) -> [f64; 2] {
    let (q, o) = (crate::elec::finished_point(w, f, side, t), outward(f, side));
    [q[0] + o[0] * PROBE, q[1] + o[1] * PROBE]
}

fn dist(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn default_height(kind: ElecKind) -> f64 {
    entry(kind).height.unwrap_or(0.0)
}

impl<'a> Site<'a> {
    fn new(p: &'a Project, level: &'a Level, room: &'a Room) -> Self {
        let mut site = Self {
            p,
            level,
            room,
            flat: plancraft_model::clear_height(level, &p.levels),
            swings: Vec::new(),
            obstacles: obstacles(level),
        };
        site.swings = site.swings();
        site
    }

    fn frame(&self, w: &Wall) -> WallFrame {
        WallFrame::of(w, &self.p.wall_types)
    }

    /// La position `t` de la face `side` donne-t-elle sur la pièce ?
    fn faces(&self, w: &Wall, f: &WallFrame, side: WallSide, t: f64) -> bool {
        plancraft_geom::ceiling::contains(&self.room.polygon, in_front(w, f, side, t))
    }

    /// Vantaux qui s'ouvrent dans la pièce ou coulissent contre une de ses faces.
    fn swings(&self) -> Vec<Swing> {
        let mut out = Vec::new();
        for w in &self.level.walls {
            let f = self.frame(w);
            for o in &w.openings {
                let hinges: &[HingeSide] = match o.kind {
                    OpeningKind::Swing | OpeningKind::SlidingSurface => &[o.hinge_side],
                    OpeningKind::DoubleSwing => &[HingeSide::Start, HingeSide::End],
                    _ => continue,
                };
                if !self.faces(w, &f, o.opens_to, o.offset + o.width / 2.0) {
                    continue;
                }
                out.extend(hinges.iter().map(|h| {
                    let t = match h {
                        HingeSide::Start => o.offset,
                        HingeSide::End => o.offset + o.width,
                    };
                    Swing {
                        hinge: f.at(t, f.face(o.opens_to)),
                        leaf: o.leaf_width(),
                        toward: outward(&f, o.opens_to),
                    }
                }));
            }
        }
        out
    }

    /// Emplacement `t` de la face `side` du mur `w`, s'il est libre : dans la pièce, à `corner` mm
    /// au moins d'un angle, hors baies, hors débattements, ni derrière un meuble à la hauteur `height`.
    fn spot(
        &self,
        (w, f, side): (&Wall, &WallFrame, WallSide),
        t: f64,
        corner: f64,
        height: f64,
    ) -> Option<Spot> {
        let inside = |x: &f64| self.faces(w, f, side, *x);
        if t < 0.0 || t > w.length() || ![t - corner, t, t + corner].iter().all(inside) {
            return None;
        }
        let blocked = |o: &Opening| {
            let [a, b] = plancraft_geom::pocket_span(o).unwrap_or([o.offset, o.offset]);
            t > a.min(o.offset) - OPENING_CLEARANCE
                && t < b.max(o.offset + o.width) + OPENING_CLEARANCE
        };
        let q = crate::elec::finished_point(w, f, side, t);
        if w.openings.iter().any(blocked) || self.swings.iter().any(|s| s.covers(q)) {
            return None;
        }
        let front = in_front(w, f, side, t);
        let ceiling = crate::elec::ceiling_at(self.level, self.flat, front);
        let hidden = self
            .obstacles
            .iter()
            .any(|o| o.hides(front, outward(f, side), height));
        (height <= ceiling.min(w.height) - HEADROOM && !hidden).then_some(Spot {
            wall_id: w.id,
            side,
            t,
            point: q,
            out: outward(f, side),
        })
    }

    /// Emplacements candidats de la pièce, dans l'ordre des murs puis le long de chaque face, pour
    /// un appareil à `height` mm du sol.
    fn spots(&self, height: f64) -> Vec<Spot> {
        let mut out = Vec::new();
        for w in &self.level.walls {
            let f = self.frame(w);
            let steps = (w.length() / STEP).floor() as usize;
            for side in SIDES {
                out.extend((1..=steps).filter_map(|k| {
                    self.spot((w, &f, side), k as f64 * STEP, CORNER_CLEARANCE, height)
                }));
            }
        }
        out
    }

    /// Un meuble d'une des sortes `kinds` est-il adossé à l'emplacement ?
    fn on_cabinet(&self, s: &Spot, kinds: &[CabinetKind]) -> bool {
        self.level.cabinets.iter().any(|c| {
            kinds.contains(&c.kind)
                && c.wall.as_ref().is_some_and(|a| {
                    a.wall_id == s.wall_id
                        && a.side == s.side
                        && (a.offset - s.t).abs() <= c.width / 2.0
                })
        })
    }

    /// Portes de la pièce ; sans porte, ses passages libres.
    fn doors(&self) -> Vec<Door<'a>> {
        let mut all: Vec<Door<'a>> = Vec::new();
        for w in &self.level.walls {
            let f = self.frame(w);
            for o in w.openings.iter().filter(|o| !o.kind.is_window()) {
                let middle = o.offset + o.width / 2.0;
                all.extend(
                    SIDES
                        .iter()
                        .filter(|s| self.faces(w, &f, **s, middle))
                        .map(|s| (w, o, *s)),
                );
            }
        }
        if all.iter().any(|d| !d.1.kind.is_free()) {
            all.retain(|d| !d.1.kind.is_free());
        }
        all
    }

    /// Emplacement de la commande d'une porte : côté poignée, sinon de l'autre côté, sinon le
    /// plus proche de la poignée parmi `candidates`.
    fn switch_spot(
        &self,
        (w, o, side): Door<'_>,
        candidates: &[Spot],
        taken: &[Taken],
    ) -> Option<Spot> {
        let f = self.frame(w);
        let after = o.offset + o.width + SWITCH_FROM_DOOR;
        let before = o.offset - SWITCH_FROM_DOOR;
        let positions = match o.hinge_side {
            HingeSide::Start => [after, before],
            HingeSide::End => [before, after],
        };
        let height = default_height(ElecKind::Switch);
        let free = |s: &Spot| taken.iter().all(|q| q.leaves(s, TIGHT_SPACING));
        let handle = crate::elec::finished_point(w, &f, side, positions[0]);
        positions
            .iter()
            .filter_map(|t| self.spot((w, &f, side), *t, 0.0, height))
            .find(free)
            .or_else(|| {
                candidates
                    .iter()
                    .filter(|s| free(s))
                    .min_by(|a, b| dist(a.point, handle).total_cmp(&dist(b.point, handle)))
                    .copied()
            })
    }
}

/// Ce qui peut cacher un mur du niveau : meubles, objets et appareils posés.
fn obstacles(level: &Level) -> Vec<Obstacle> {
    let build = |corners: [[f64; 2]; 4], low: f64, height: f64| Obstacle {
        corners,
        low,
        high: low + height,
    };
    let cabinets = level
        .cabinets
        .iter()
        .map(|c| build(crate::kitchen::footprint(c), c.elevation, c.height));
    let appliances = level
        .appliances
        .iter()
        .map(|a| build(crate::appliance::footprint(a), a.elevation, a.height));
    let objects = level
        .objects
        .iter()
        .map(|o| build(crate::object::footprint(o), o.elevation, o.size[2]));
    cabinets.chain(appliances).chain(objects).collect()
}

/// Premier des emplacements `order` à [`MIN_SPACING`] des points `taken`, sinon à
/// [`TIGHT_SPACING`].
fn pick<'s>(order: impl Iterator<Item = &'s Spot> + Clone, taken: &mut Vec<Taken>) -> Option<Spot> {
    let s = [MIN_SPACING, TIGHT_SPACING].iter().find_map(|gap| {
        order
            .clone()
            .find(|s| taken.iter().all(|q| q.leaves(s, *gap)))
    })?;
    taken.push(s.into());
    Some(*s)
}

/// Choisit `n` emplacements répartis le long de `spots`, loin des points `taken` ; rend ceux qui
/// tiennent.
fn spread(spots: &[Spot], n: usize, taken: &mut Vec<Taken>) -> Vec<Spot> {
    (0..n)
        .map_while(|k| {
            // Le plus proche de la cible dans l'ordre des candidats.
            let target = ((k as f64 + 0.5) * spots.len() as f64 / n as f64) as usize;
            let mut order: Vec<usize> = (0..spots.len()).collect();
            order.sort_by_key(|i| i.abs_diff(target));
            pick(order.iter().map(|i| &spots[*i]), taken)
        })
        .collect()
}

/// Choisit `n` emplacements en commençant par les plus éloignés des points `away`.
fn farthest(spots: &[Spot], n: usize, away: &[[f64; 2]], taken: &mut Vec<Taken>) -> Vec<Spot> {
    let clearance = |s: &Spot| {
        away.iter()
            .map(|q| dist(*q, s.point))
            .fold(f64::INFINITY, f64::min)
    };
    let mut order: Vec<&Spot> = spots.iter().collect();
    order.sort_by(|a, b| clearance(b).total_cmp(&clearance(a)));
    (0..n)
        .map_while(|_| pick(order.iter().copied(), taken))
        .collect()
}

/// Appareil mural accroché à l'emplacement `s`.
fn wall_device(id: ProjectId, kind: ElecKind, s: &Spot, height: f64) -> ElecDevice {
    ElecDevice {
        id,
        kind,
        point: s.point,
        height,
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

/// Pose en cours : points muraux pris, identifiants à donner.
struct Planner<'i> {
    taken: Vec<Taken>,
    next_id: &'i mut dyn FnMut() -> ProjectId,
}

/// Appareils à poser dans une pièce ; `short` : la place manque.
#[derive(Default)]
struct RoomPlan {
    devices: Vec<(AutoKind, ElecDevice)>,
    short: bool,
}

fn bathroom(room: &Room) -> bool {
    matches!(
        room.usage,
        Some(RoomUsage::Bathroom | RoomUsage::ShowerRoom)
    )
}

fn missing(need: Option<Need>, found: f64) -> usize {
    need.map_or(0, |n| (n.required - found - 1e-9).max(0.0).ceil() as usize)
}

impl Planner<'_> {
    /// Prises : celles du plan de travail d'abord, puis les autres.
    fn sockets(&mut self, site: &Site<'_>, total: usize, worktop: usize, out: &mut RoomPlan) {
        use CabinetKind::*;
        let high = site.spots(WORKTOP_SOCKET_HEIGHT);
        // Au-dessus des meubles bas, sauf l'évier ; sans meubles, n'importe où.
        let above: Vec<Spot> = high
            .iter()
            .filter(|s| {
                site.on_cabinet(s, &[Base, Drawers, Corner]) && !site.on_cabinet(s, &[Sink])
            })
            .copied()
            .collect();
        let mut first = spread(&above, worktop, &mut self.taken);
        first.extend(spread(&high, worktop - first.len(), &mut self.taken));
        let rest = total.saturating_sub(first.len());
        let height = default_height(ElecKind::Socket);
        let low = site.spots(height);
        let more = match bathroom(site.room) {
            true => {
                let away: Vec<[f64; 2]> = site.level.objects.iter().map(|o| o.point).collect();
                farthest(&low, rest, &away, &mut self.taken)
            }
            false => spread(&low, rest, &mut self.taken),
        };
        // Cuisine dont les meubles prennent le bas des murs : le reste au-dessus du plan de travail.
        if cooks(site.level, site.room) {
            let left = rest - more.len();
            first.extend(spread(&high, left, &mut self.taken));
        }
        out.short |= first.len() + more.len() < total.max(worktop);
        let first = first.iter().map(|s| (s, WORKTOP_SOCKET_HEIGHT));
        for (s, h) in first.chain(more.iter().map(|s| (s, height))) {
            let d = wall_device((self.next_id)(), ElecKind::Socket, s, h);
            out.devices.push((AutoKind::Socket, d));
        }
    }

    /// Points lumineux au plafond, au milieu de la pièce.
    fn lights(
        &mut self,
        site: &Site<'_>,
        n: usize,
        out: &mut RoomPlan,
    ) -> Result<(), CommandError> {
        for k in 0..n {
            let Some(c) = plancraft_geom::label::pole(&site.room.polygon, 10.0) else {
                out.short = true;
                break;
            };
            let q = [(c[0] + 300.0 * k as f64).round(), c[1].round()];
            let inside = plancraft_geom::ceiling::contains(&site.room.polygon, q);
            let mut d = ElecDevice {
                id: (self.next_id)(),
                kind: ElecKind::CeilingLight,
                point: if inside { q } else { c },
                height: 0.0,
                suspension: 0.0,
                quantity: 1,
                rotation_deg: 0.0,
                wall: None,
            };
            (d.height, d.suspension) =
                crate::elec::heights(ElecAutoplace::NAME, site.p, site.level, &d, None, None)?;
            out.devices.push((AutoKind::Light, d));
        }
        Ok(())
    }

    /// Commandes : une près de chaque porte qui n'en a pas, et au moins le minimum de la pièce.
    /// `found` : commandes déjà comptées ; `existing` : appareils de la pièce.
    fn switches(
        &mut self,
        site: &Site<'_>,
        need: Need,
        found: f64,
        existing: &[&ElecDevice],
        out: &mut RoomPlan,
    ) {
        let height = default_height(ElecKind::Switch);
        let candidates = site.spots(height);
        let reach = match site.room.usage {
            Some(
                RoomUsage::Hallway | RoomUsage::Entrance | RoomUsage::Veranda | RoomUsage::Storage,
            ) => HALL_REACH,
            _ => MIN_SPACING,
        };
        let mut controls: Vec<[f64; 2]> = existing
            .iter()
            .filter(|d| is_control(d.kind))
            .map(|d| d.point)
            .collect();
        let doors = site.doors();
        let mut wanted = doors.len().saturating_sub(found as usize);
        let mut spots = Vec::new();
        for d in doors {
            let f = site.frame(d.0);
            let middle = d.1.offset + d.1.width / 2.0;
            let middle = crate::elec::finished_point(d.0, &f, d.2, middle);
            let served = |q: &[f64; 2]| dist(*q, middle) < reach + d.1.width / 2.0;
            if wanted == 0 || controls.iter().any(served) {
                continue;
            }
            // Rien de libre près de cette porte : une autre commande de la pièce suffit.
            let fallback: &[Spot] = if controls.is_empty() {
                &candidates
            } else {
                &[]
            };
            if let Some(s) = site.switch_spot(d, fallback, &self.taken) {
                self.taken.push((&s).into());
                controls.push(s.point);
                spots.push(s);
                wanted -= 1;
            }
        }
        let left = missing(Some(need), found + spots.len() as f64);
        let more = spread(&candidates, left, &mut self.taken);
        out.short |= more.len() < left;
        spots.extend(more);
        let before = found as usize;
        for (k, s) in spots.iter().enumerate() {
            // Deux commandes : va-et-vient ; au-delà, les suivantes sont des permutateurs.
            let kind = match (before + spots.len(), before + k) {
                (0 | 1, _) => ElecKind::Switch,
                (_, 0 | 1) => ElecKind::TwoWaySwitch,
                _ => ElecKind::IntermediateSwitch,
            };
            let d = wall_device((self.next_id)(), kind, s, height);
            out.devices.push((AutoKind::Switch, d));
        }
    }
}

impl Mutation<Workspace> for ElecAutoplace {
    fn run(
        &self,
        input: AutoplaceInput,
        ws: &mut Workspace,
    ) -> Result<Done<AutoplaceOutput>, CommandError> {
        let current = &ws.doc(&input.doc)?.project;
        let shown = crate::phase::visible_project(current, Some(ViewPhase::Project));
        let p: &Project = &shown;
        for (i, id) in input.room_ids.iter().flatten().enumerate() {
            let known = |p: &Project| p.levels.iter().any(|l| l.rooms.iter().any(|r| r.id == *id));
            if !known(p) && !known(current) {
                return Err(CommandError::new("room_not_found")
                    .param("room_id", id.to_string())
                    .at(format!("/room_ids/{i}")));
            }
        }
        // Identifiants imposés : ni répétés, ni déjà pris (comme `elec.place`).
        let imposed = input.device_ids.clone().unwrap_or_default();
        for (i, id) in imposed.iter().enumerate() {
            if imposed[..i].contains(id) || crate::describe::find_object(current, *id).is_some() {
                return Err(crate::wall::invalid(
                    Self::NAME,
                    &format!("/device_ids/{i}"),
                ));
            }
        }
        let mut imposed = imposed.into_iter();
        let mut next_id = || imposed.next().unwrap_or_else(|| ws.new_id());
        let wanted = |k: AutoKind| input.kinds.as_ref().is_none_or(|v| v.contains(&k));
        let mut warnings = Vec::new();
        let mut placed = Vec::new();
        let (mut undefined, mut bathrooms) = (Vec::new(), Vec::new());
        let mut plan: Vec<(ProjectId, Vec<ElecDevice>)> = Vec::new();
        let country = &p.locale.jurisdiction;
        let rule = ws
            .referential()
            .find(country, "electrical", "rooms", p.reference_date());
        let rule = match rule {
            Ok(r) => {
                warnings.extend(r.warning().map(|w| {
                    warning(
                        &w.code,
                        "warning-rule-unverified",
                        &[("rule_id", w.rule_id)],
                    )
                }));
                Some(r)
            }
            Err(_) => {
                let id = format!("{}.electrical.rooms", country.to_lowercase());
                warnings.push(warning(
                    "rule_missing_for_country",
                    "warning-elec-rule-missing",
                    &[("rule_id", id)],
                ));
                None
            }
        };
        for (r, level) in rule
            .iter()
            .flat_map(|r| p.levels.iter().map(move |l| (r, l)))
        {
            let mut devices = Vec::new();
            let mut planner = Planner {
                taken: level
                    .electrical_devices
                    .iter()
                    .filter(|d| entry(d.kind).mounting == Mounting::Wall)
                    .map(|d| {
                        let (point, out) = crate::elec::placement(level, &p.wall_types, d);
                        Taken { point, out }
                    })
                    .collect(),
                next_id: &mut next_id,
            };
            let aimed = |x: &&Room| input.room_ids.as_ref().is_none_or(|v| v.contains(&x.id));
            for room in level.rooms.iter().filter(aimed) {
                let needs = room_needs(r, p, level, room);
                let count = room_count(p, level, room, r);
                let site = Site::new(p, level, room);
                let mut out = RoomPlan::default();
                // Les commandes d'abord : la porte impose leur place.
                if let Some(need) = needs.controls.filter(|_| wanted(AutoKind::Switch)) {
                    planner.switches(&site, need, count.controls, &count.devices, &mut out);
                }
                if wanted(AutoKind::Light) {
                    planner.lights(&site, missing(needs.lights, count.lights), &mut out)?;
                }
                if wanted(AutoKind::Socket) {
                    let worktop = missing(needs.worktop, count.worktop);
                    let total = missing(needs.sockets, count.sockets);
                    planner.sockets(&site, total, worktop, &mut out);
                }
                if out.short {
                    warnings.push(warning(
                        "insufficient_wall_space",
                        "warning-insufficient-wall-space",
                        &[
                            ("room_id", room.id.to_string()),
                            ("room", room.name.clone()),
                        ],
                    ));
                }
                if needs.undefined {
                    undefined.push(room.name.as_str());
                }
                if !out.devices.is_empty() && bathroom(room) {
                    bathrooms.push(room.name.as_str());
                }
                for (kind, d) in out.devices {
                    placed.push(Placed {
                        device_id: d.id,
                        room_id: room.id,
                        kind,
                    });
                    devices.push(d);
                }
            }
            if !devices.is_empty() {
                plan.push((level.id, devices));
            }
        }

        for (code, key, rooms) in [
            (
                "room_usage_undefined",
                "warning-room-usage-undefined",
                undefined,
            ),
            (
                "bathroom_zones_unchecked",
                "warning-bathroom-zones-unchecked",
                bathrooms,
            ),
        ] {
            if !rooms.is_empty() {
                warnings.push(warning(code, key, &[("rooms", rooms.join(", "))]));
            }
        }

        // Pose et annulation groupée (REQ-06).
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let mut steps = Vec::new();
        for (level_id, devices) in plan {
            for level in p.levels.iter_mut().filter(|l| l.id == level_id) {
                steps.push(crate::elec::restore_inverse(
                    input.doc.clone(),
                    level.id,
                    level.electrical_devices.clone(),
                ));
                level.electrical_devices.extend(devices.iter().cloned());
            }
        }
        if steps.is_empty() {
            // Rien posé : l'annulation remet un niveau tel quel.
            steps.extend(p.levels.first().map(|l| {
                crate::elec::restore_inverse(input.doc.clone(), l.id, l.electrical_devices.clone())
            }));
        }
        Ok(Done {
            output: AutoplaceOutput { placed, warnings },
            inverse: Inverse::new(
                CommandSequence::NAME,
                SequenceInput {
                    doc: input.doc,
                    steps,
                },
            ),
        })
    }

    fn recorded_input(&self, input: &Value, output: &AutoplaceOutput) -> Value {
        let mut v = input.clone();
        v["device_ids"] = output
            .placed
            .iter()
            .map(|x| x.device_id.to_string())
            .collect::<Vec<_>>()
            .into();
        v
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(ElecAutoplace)?;
    Ok(())
}
