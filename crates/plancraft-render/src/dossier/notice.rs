//! Notice descriptive de la brochure (S11.10/REQ-09, REQ-10) : ce que le projet sait de chaque
//! élément, avec ses dimensions, ses matériaux et son état. Une donnée absente est annoncée « à
//! préciser », jamais devinée.

use std::collections::{BTreeMap, BTreeSet};

use plancraft_commands::material::{effective, Holder, Source};
use plancraft_geom::WallFrame;
use plancraft_model::{
    ApplianceKind, CabinetKind, CreatedPhase, ElecKind, LayerFunction, Level, OpeningKind,
    PipeNetwork, Project, ProjectId, RoofShape, Room, RoomUsage, StairShape, Wall, WallCategory,
};
use serde_json::json;

use super::cameras::{above_ground, openings};
use super::options::Equipment;
use super::text::Words;
use crate::dress::{centre, outside};

/// État d'une ligne de la notice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum State {
    Kept,
    New,
    /// Une partie en place, une partie créée.
    Both,
    /// À préciser.
    Unknown,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub label: String,
    pub text: String,
    pub state: State,
}

/// Famille d'éléments.
#[derive(Debug, Clone, PartialEq)]
pub struct Lot {
    pub title: String,
    pub rows: Vec<Row>,
}

struct Notice<'a> {
    p: &'a Project,
    w: &'a Words,
    equipment: Option<Equipment>,
}

/// Quantités par taille, de la plus grande à la plus petite.
type Sizes = BTreeMap<(i64, i64), usize>;

pub fn notice(p: &Project, w: &Words, equipment: Option<Equipment>) -> Vec<Lot> {
    let n = Notice { p, w, equipment };
    [
        ("structure", n.structure()),
        ("openings", n.openings()),
        ("interior", n.interior()),
        ("kitchen", n.kitchen()),
        ("bathroom", n.bathrooms()),
        ("services", n.services()),
        ("heating", n.heating()),
    ]
    .into_iter()
    .filter(|(_, rows)| !rows.is_empty())
    .map(|(k, rows)| Lot {
        title: w.t(&format!("lot-{k}")),
        rows,
    })
    .collect()
}

impl Notice<'_> {
    fn row(&self, key: &str, text: String, state: State) -> Row {
        Row {
            label: self.w.t(&format!("item-{key}")),
            text,
            state,
        }
    }

    fn unknown(&self, key: &str) -> Row {
        self.row(key, self.w.t(&format!("missing-{key}")), State::Unknown)
    }

    fn built(&self, ids: impl IntoIterator<Item = ProjectId>) -> State {
        let (mut old, mut new) = (false, false);
        for id in ids {
            match self.p.phase_of(id).created {
                CreatedPhase::Existing => old = true,
                CreatedPhase::New => new = true,
            }
        }
        match (old, new) {
            (true, true) => State::Both,
            (true, false) => State::Kept,
            _ => State::New,
        }
    }

    /// État des équipements d'une pièce : celui donné, sinon « créé » dans une construction neuve
    /// ou une pièce fermée par un mur créé, sinon à préciser.
    fn fitted(&self, room: Option<(&Level, &Room)>) -> State {
        match self.equipment {
            Some(Equipment::Kept) => return State::Kept,
            Some(Equipment::New) => return State::New,
            None => {}
        }
        let new = self.p.phases.is_empty()
            || room.is_some_and(|(l, r)| bounded_by_new_wall(self.p, l, r));
        if new {
            State::New
        } else {
            State::Unknown
        }
    }

    /// Composition d'un mur : matériau porteur et son épaisseur, puis le reste.
    fn composition(&self, w: &Wall) -> String {
        let f = WallFrame::of(w, &self.p.wall_types);
        let linings: f64 = w
            .linings
            .iter()
            .map(plancraft_model::Lining::thickness)
            .sum();
        let total = self.w.cm(f.hi - f.lo + linings);
        let mut main = None;
        let mut rest: Vec<String> = Vec::new();
        for (id, t, function) in layers(self.p, w) {
            if function == LayerFunction::Air {
                continue;
            }
            if function == LayerFunction::Structure && main.is_none() {
                main = Some((id, t));
            } else {
                let name = self.w.low(&self.w.material(self.p, &id));
                if !rest.contains(&name) {
                    rest.push(name);
                }
            }
        }
        match main {
            Some((id, t)) if rest.is_empty() => self.w.f(
                "wall-plain",
                json!({ "material": self.w.material(self.p, &id), "thickness": self.w.cm(t) }),
            ),
            Some((id, t)) => self.w.f(
                "wall-layers",
                json!({
                    "material": self.w.material(self.p, &id),
                    "thickness": self.w.cm(t),
                    "others": self.w.list(&rest),
                    "total": total,
                }),
            ),
            None => self.w.f("wall-thickness", json!({ "total": total })),
        }
    }

    /// Une phrase par composition différente.
    fn walls<'w>(&self, walls: impl Iterator<Item = &'w Wall>) -> Option<(String, State)> {
        let mut texts: Vec<String> = Vec::new();
        let mut ids = Vec::new();
        for w in walls {
            ids.push(w.id);
            let t = self.composition(w);
            if !texts.contains(&t) {
                texts.push(t);
            }
        }
        (!ids.is_empty()).then(|| (texts.join(" "), self.built(ids)))
    }

    fn structure(&self) -> Vec<Row> {
        let p = self.p;
        let mut out = Vec::new();
        let outer = |up: bool| {
            p.levels
                .iter()
                .filter(move |l| above_ground(l) == up)
                .flat_map(move |l| {
                    let c = centre(l);
                    l.walls.iter().filter(move |w| {
                        w.category == WallCategory::Wall
                            && outside(l, &WallFrame::of(w, &p.wall_types), w, c).is_some()
                    })
                })
        };
        if let Some((t, s)) = self.walls(outer(true)) {
            out.push(self.row("walls", t, s));
        }
        if let Some((t, s)) = self.walls(outer(false)) {
            out.push(self.row("cellar-walls", t, s));
        }
        // Un plancher ou une toiture sans phase suit les murs de façade ; rien n'est affirmé si
        // ces murs sont en partie créés.
        let shell = self
            .walls(outer(true))
            .map_or(State::Unknown, |x| match x.1 {
                State::Both => State::Unknown,
                s => s,
            });
        let slabs: Vec<ProjectId> = p
            .levels
            .iter()
            .flat_map(|l| &l.slabs)
            .map(|s| s.id)
            .collect();
        if !slabs.is_empty() {
            let t: BTreeSet<i64> = p
                .levels
                .iter()
                .filter(|l| !l.slabs.is_empty())
                .map(|l| l.floor_thickness.round() as i64)
                .collect();
            let t: Vec<String> = t.iter().map(|x| self.w.cm(*x as f64)).collect();
            out.push(self.row(
                "floors",
                self.w.f(
                    "floors",
                    json!({ "count": p.levels.len(), "thickness": self.w.list(&t) }),
                ),
                if slabs.iter().any(|s| p.phases.contains_key(s)) {
                    self.built(slabs)
                } else {
                    shell
                },
            ));
        }
        let roofs: Vec<_> = p.levels.iter().flat_map(|l| &l.roofs).collect();
        if let Some(r) = roofs.first() {
            let key = match r.shape {
                RoofShape::Gable => "roof-gable",
                RoofShape::Hip => "roof-hip",
            };
            let mut t = self.w.f(
                key,
                json!({ "pitch": self.w.number(r.pitch_deg, 1), "overhang": self.w.cm(r.eave_overhang) }),
            );
            let windows: usize = roofs.iter().map(|r| r.windows.len()).sum();
            let dormers: usize = roofs.iter().map(|r| r.dormers.len()).sum();
            if windows > 0 {
                t = format!(
                    "{t} {}",
                    self.w.f("roof-windows", json!({ "count": windows }))
                );
            }
            if dormers > 0 {
                t = format!(
                    "{t} {}",
                    self.w.f("roof-dormers", json!({ "count": dormers }))
                );
            }
            out.push(self.row("roof", t, shell));
            let covering: BTreeSet<String> = roofs
                .iter()
                .filter_map(|r| p.finishes.objects.get(&r.id))
                .map(|m| self.w.material(p, m))
                .collect();
            out.push(if covering.is_empty() {
                self.unknown("covering")
            } else {
                let names: Vec<String> = covering.into_iter().collect();
                self.row("covering", self.w.sentence(&self.w.list(&names)), shell)
            });
        }
        // Isolation des façades, lue dans la composition des murs et leurs doublages.
        let mut found: Vec<String> = Vec::new();
        let mut bare = false;
        for w in outer(true) {
            let own: Vec<String> = layers(p, w)
                .into_iter()
                .filter(|l| l.2 == LayerFunction::Insulation)
                .map(|(id, t, _)| {
                    self.w.f(
                        "layer",
                        json!({
                            "material": self.w.low(&self.w.material(p, &id)),
                            "thickness": self.w.cm(t),
                        }),
                    )
                })
                .collect();
            bare |= own.is_empty();
            for t in own {
                if !found.contains(&t) {
                    found.push(t);
                }
            }
        }
        out.push(if found.is_empty() {
            self.unknown("insulation")
        } else {
            let key = if bare {
                "insulation-part"
            } else {
                "insulation-walls"
            };
            let s = self.walls(outer(true)).map_or(State::Unknown, |x| x.1);
            self.row(
                "insulation",
                self.w.f(key, json!({ "layers": self.w.list(&found) })),
                s,
            )
        });
        out
    }

    /// « 4 de 1,00 × 1,25 m, 1 de 0,80 × 1,00 m ».
    fn sizes(&self, sizes: &Sizes) -> String {
        let parts: Vec<String> = sizes
            .iter()
            .rev()
            .map(|((w, h), n)| {
                self.w.f(
                    "size-count",
                    json!({ "count": n, "size": self.w.size(*w as f64, *h as f64) }),
                )
            })
            .collect();
        self.w.list(&parts)
    }

    fn openings(&self) -> Vec<Row> {
        let p = self.p;
        let mut entrance = Vec::new();
        let mut bays = Vec::new();
        let (mut windows, mut inner) = (Sizes::new(), Sizes::new());
        let (mut win_ids, mut in_ids, mut bay_ids, mut door_ids) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let (mut shutters, mut outer_glazed) = (0usize, 0usize);
        for l in &p.levels {
            let c = centre(l);
            for w in &l.walls {
                let f = WallFrame::of(w, &p.wall_types);
                let side = (w.category == WallCategory::Wall)
                    .then(|| outside(l, &f, w, c))
                    .flatten();
                for o in &w.openings {
                    let key = (o.width.round() as i64, o.height.round() as i64);
                    let facing = side.map(|s| {
                        let k = if s == plancraft_model::WallSide::Left {
                            1.0
                        } else {
                            -1.0
                        };
                        self.w.compass(p, [k * f.n[0], k * f.n[1]])
                    });
                    shutters += usize::from(o.shutter.is_some());
                    let size = self.w.size(o.width, o.height);
                    match (o.kind.is_window(), facing) {
                        (true, Some(facing)) => {
                            outer_glazed += 1;
                            if o.sill < 100.0 {
                                bays.push(
                                    self.w.f("bay", json!({ "size": size, "facing": facing })),
                                );
                                bay_ids.push(o.id);
                            } else {
                                *windows.entry(key).or_default() += 1;
                                win_ids.push(o.id);
                            }
                        }
                        (false, Some(facing)) if o.kind != OpeningKind::Free => {
                            entrance.push(self.w.f(
                                "outer-door",
                                json!({ "size": size, "facing": facing, "level": self.w.low(&self.w.level(p, l)) }),
                            ));
                            door_ids.push(o.id);
                        }
                        (false, None) if o.kind != OpeningKind::Free => {
                            *inner.entry(key).or_default() += 1;
                            in_ids.push(o.id);
                        }
                        _ => {}
                    }
                }
            }
        }
        let mut out = Vec::new();
        if !entrance.is_empty() {
            out.push(self.row("outer-doors", entrance.join(" "), self.built(door_ids)));
        }
        if !bays.is_empty() {
            out.push(self.row("bays", bays.join(" "), self.built(bay_ids)));
        }
        if !win_ids.is_empty() {
            let t = self.w.f(
                "windows",
                json!({ "count": win_ids.len(), "sizes": self.sizes(&windows) }),
            );
            out.push(self.row("windows", t, self.built(win_ids)));
        }
        if !in_ids.is_empty() {
            let t = self.w.f(
                "inner-doors",
                json!({ "count": in_ids.len(), "sizes": self.sizes(&inner) }),
            );
            out.push(self.row("inner-doors", t, self.built(in_ids)));
        }
        if shutters > 0 {
            out.push(self.row(
                "shutters",
                self.w.f("shutters", json!({ "count": shutters })),
                self.fitted(None),
            ));
        }
        if outer_glazed > 0 {
            out.push(self.unknown("glazing"));
        }
        out
    }

    fn interior(&self) -> Vec<Row> {
        let p = self.p;
        let mut out = Vec::new();
        let inner = p.levels.iter().flat_map(|l| {
            let c = centre(l);
            l.walls.iter().filter(move |w| {
                w.category != WallCategory::Wall
                    || outside(l, &WallFrame::of(w, &p.wall_types), w, c).is_none()
            })
        });
        if let Some((t, s)) = self.walls(inner) {
            out.push(self.row("partitions", t, s));
        }
        let mut stairs = Vec::new();
        let mut ids = Vec::new();
        for l in &p.levels {
            for s in &l.stairs {
                let Ok(c) = plancraft_commands::stair::compute(p, l, s) else {
                    continue;
                };
                let to = p.levels.iter().find(|x| x.id == s.to_level_id);
                let key = match s.shape {
                    StairShape::Straight => "stair-straight",
                    _ => "stair-turning",
                };
                stairs.push(self.w.f(
                    key,
                    json!({
                        "from": self.w.low(&self.w.level(p, l)),
                        "to": to.map_or(String::new(), |x| self.w.low(&self.w.level(p, x))),
                        "width": self.w.cm(s.width),
                        "risers": c.risers,
                    }),
                ));
                ids.push(s.id);
            }
        }
        if !stairs.is_empty() {
            out.push(self.row("stairs", stairs.join(" "), self.built(ids)));
        }
        // Sols choisis, regroupés par matériau.
        let mut floors: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut open = 0usize;
        for l in p.levels.iter().filter(|l| above_ground(l)) {
            for r in &l.rooms {
                match effective(p, Holder::Room(l, r.id), Some("floor")) {
                    (Some(m), s) if s != Source::Construction => floors
                        .entry(self.w.material(p, &m))
                        .or_default()
                        .push(self.w.low(&r.name)),
                    _ => open += 1,
                }
            }
        }
        if floors.is_empty() {
            if open > 0 {
                out.push(self.unknown("finishes"));
            }
        } else {
            let t: Vec<String> = floors
                .iter()
                .map(|(m, rooms)| {
                    self.w.f(
                        "floor-finish",
                        json!({ "material": m, "rooms": self.w.list(rooms) }),
                    )
                })
                .collect();
            out.push(self.row("finishes", t.join(" "), self.fitted(None)));
        }
        out
    }

    fn kitchen(&self) -> Vec<Row> {
        let p = self.p;
        let mut out = Vec::new();
        let room = p.levels.iter().find_map(|l| {
            let at = l
                .cabinets
                .first()
                .map(|c| c.point)
                .or_else(|| l.appliances.first().map(|a| a.point))?;
            let r = l
                .rooms
                .iter()
                .find(|r| plancraft_geom::ceiling::contains(&r.polygon, at))?;
            Some((l, r))
        });
        let state = self.fitted(room);
        let cabinets: Vec<_> = p.levels.iter().flat_map(|l| &l.cabinets).collect();
        let run = |wall: bool| {
            cabinets
                .iter()
                .filter(|c| (c.kind == CabinetKind::Wall) == wall)
                .map(|c| c.width)
                .sum::<f64>()
        };
        if !cabinets.is_empty() {
            let mut t = self
                .w
                .f("cabinets-low", json!({ "length": self.w.m(run(false)) }));
            if run(true) > 0.0 {
                t = format!(
                    "{t} {}",
                    self.w
                        .f("cabinets-high", json!({ "length": self.w.m(run(true)) }))
                );
            }
            out.push(self.row("cabinets", t, state));
        }
        let tops: Vec<_> = p
            .levels
            .iter()
            .flat_map(|l| l.worktops.iter().map(move |w| (l, w)))
            .collect();
        if let Some((_, first)) = tops.first() {
            let length = worktop_length(p);
            let key = if first.material_id.is_some() {
                "worktop-material"
            } else {
                "worktop"
            };
            let material = first
                .material_id
                .as_ref()
                .map_or(String::new(), |m| self.w.worktop(p, m));
            out.push(self.row(
                "worktop",
                self.w.f(
                    key,
                    json!({
                        "material": material,
                        "length": self.w.m(length),
                        "thickness": self.w.mm(first.thickness),
                    }),
                ),
                state,
            ));
        }
        let names = appliances(p, self.w);
        if !names.is_empty() {
            out.push(self.row("appliances", self.w.sentence(&self.w.list(&names)), state));
        }
        out
    }

    fn bathrooms(&self) -> Vec<Row> {
        let mut out = Vec::new();
        for l in &self.p.levels {
            for r in &l.rooms {
                let items = sanitary(l, r, self.w);
                if !items.is_empty() {
                    out.push(Row {
                        label: r.name.clone(),
                        text: self.w.sentence(&self.w.list(&items)),
                        state: self.fitted(Some((l, r))),
                    });
                }
            }
        }
        out
    }

    fn services(&self) -> Vec<Row> {
        let p = self.p;
        let mut out = Vec::new();
        let state = self.fitted(None);
        let place = |pred: &dyn Fn(ElecKind) -> bool| {
            p.levels
                .iter()
                .flat_map(|l| l.electrical_devices.iter().map(move |d| (l, d)))
                .filter(|(_, d)| pred(d.kind))
                .map(|(l, d)| {
                    let room = plancraft_commands::elec::room_of(l, &p.wall_types, d)
                        .and_then(|id| l.rooms.iter().find(|r| r.id == id));
                    (
                        room.map_or_else(|| self.w.level(p, l), |r| r.name.clone()),
                        d.quantity.max(1) as usize,
                    )
                })
                .collect::<Vec<_>>()
        };
        let count = |v: &[(String, usize)]| v.iter().map(|x| x.1).sum::<usize>();
        // « Séjour : 5, cuisine : 7 », dans l'ordre des pièces.
        let by_room = |v: &[(String, usize)]| {
            let mut names: Vec<(String, usize)> = Vec::new();
            for (n, q) in v {
                match names.iter_mut().find(|x| x.0 == *n) {
                    Some(x) => x.1 += q,
                    None => names.push((n.clone(), *q)),
                }
            }
            names
                .iter()
                .map(|(n, q)| self.w.f("room-count", json!({ "room": n, "count": q })))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let water = place(&|k| k == ElecKind::WaterHeater);
        if let Some((room, _)) = water.first() {
            let volume = self
                .w
                .f("water-heater", json!({ "room": self.w.low(room) }));
            out.push(self.row("hot-water", volume, state));
        }
        let pipes: BTreeSet<&str> = p
            .levels
            .iter()
            .flat_map(|l| &l.pipes)
            .map(|x| match x.network {
                PipeNetwork::Cold => "pipe-cold",
                PipeNetwork::Hot => "pipe-hot",
                PipeNetwork::Waste => "pipe-waste",
            })
            .collect();
        if !pipes.is_empty() {
            let names: Vec<String> = pipes.iter().map(|k| self.w.t(k)).collect();
            out.push(
                self.row(
                    "plumbing",
                    self.w
                        .f("plumbing", json!({ "networks": self.w.list(&names) })),
                    state,
                ),
            );
        }
        if let Some(b) = p.electrical_panels.first() {
            let room = p
                .levels
                .iter()
                .find(|l| l.id == b.level_id)
                .and_then(|l| {
                    l.rooms
                        .iter()
                        .find(|r| plancraft_geom::ceiling::contains(&r.polygon, b.point))
                })
                .map(|r| self.w.low(&r.name));
            let n = b.circuits.len();
            let t = match room {
                Some(r) => self.w.f("board-room", json!({ "room": r, "count": n })),
                None => self.w.f("board", json!({ "count": n })),
            };
            out.push(self.row("board", t, state));
        }
        let sockets = place(&|k| {
            matches!(
                k,
                ElecKind::Socket
                    | ElecKind::SwitchedSocket
                    | ElecKind::WaterproofSocket
                    | ElecKind::UsbSocket
            )
        });
        if !sockets.is_empty() {
            let mut t = self.w.sentence(&by_room(&sockets));
            let data = count(&place(&|k| {
                matches!(k, ElecKind::Rj45 | ElecKind::TvSocket)
            }));
            if data > 0 {
                t = format!("{t} {}", self.w.f("data-sockets", json!({ "count": data })));
            }
            out.push(self.row("sockets", t, state));
        }
        let smoke = place(&|k| k == ElecKind::SmokeDetector);
        if !smoke.is_empty() {
            let rooms: Vec<String> = smoke.iter().map(|x| self.w.low(&x.0)).collect();
            out.push(self.row(
                "safety",
                self.w.f(
                    "smoke",
                    json!({ "count": count(&smoke), "rooms": self.w.list(&rooms) }),
                ),
                state,
            ));
        }
        let air = place(&|k| k == ElecKind::Ventilation);
        if !air.is_empty() {
            let mut rooms: Vec<String> = air.iter().map(|x| self.w.low(&x.0)).collect();
            rooms.dedup();
            out.push(
                self.row(
                    "ventilation",
                    self.w
                        .f("ventilation", json!({ "rooms": self.w.list(&rooms) })),
                    state,
                ),
            );
        }
        let car = place(&|k| k == ElecKind::EvCharger);
        if !car.is_empty() {
            out.push(self.row("ev", self.w.t("ev-charger"), state));
        }
        out
    }

    fn heating(&self) -> Vec<Row> {
        let mut items: BTreeMap<String, usize> = BTreeMap::new();
        for l in &self.p.levels {
            for o in &l.objects {
                let heats = plancraft_commands::object::item_of(o)
                    .is_some_and(|i| i.subcategory == "heating" && i.id != "water-heater");
                if heats {
                    *items
                        .entry(
                            self.w
                                .low(&plancraft_commands::library::name(&self.w.lang, &o.item_id)),
                        )
                        .or_default() += 1;
                }
            }
            for d in &l.electrical_devices {
                if d.kind == ElecKind::HeatingOutlet {
                    *items.entry(self.w.t("heating-outlet")).or_default() +=
                        d.quantity.max(1) as usize;
                }
            }
        }
        if items.is_empty() {
            return vec![self.unknown("heating")];
        }
        let parts: Vec<String> = items
            .iter()
            .map(|(n, c)| self.w.f("thing-count", json!({ "count": c, "thing": n })))
            .collect();
        vec![self.row(
            "heating",
            self.w.sentence(&self.w.list(&parts)),
            self.fitted(None),
        )]
    }
}

/// Couches d'un mur, doublages compris : matériau, épaisseur, rôle.
fn layers(p: &Project, w: &Wall) -> Vec<(String, f64, LayerFunction)> {
    let own = p
        .wall_types
        .iter()
        .find(|t| Some(t.id) == w.walltype_id)
        .into_iter()
        .flat_map(|t| &t.layers)
        .map(|l| (l.material_id.clone(), l.thickness, l.function));
    let linings = w.linings.iter().flat_map(|l| l.layers()).map(|(id, t)| {
        let function = match id {
            "air" => LayerFunction::Air,
            "mineral_wool" => LayerFunction::Insulation,
            _ => LayerFunction::Finish,
        };
        (id.to_owned(), t, function)
    });
    own.chain(linings).collect()
}

/// Longueur totale des plans de travail, en mm : meubles qu'ils couvrent et débords.
pub fn worktop_length(p: &Project) -> f64 {
    p.levels
        .iter()
        .flat_map(|l| l.worktops.iter().map(move |w| (l, w)))
        .map(|(l, w)| {
            let own: f64 = l
                .cabinets
                .iter()
                .filter(|c| w.cabinet_ids.contains(&c.id))
                .map(|c| c.width)
                .sum();
            own + w.side_overhangs[0] + w.side_overhangs[1]
        })
        .sum()
}

/// Appareils de cuisine, une fois chacun, minuscules.
pub fn appliances(p: &Project, w: &Words) -> Vec<String> {
    const ORDER: [ApplianceKind; 8] = [
        ApplianceKind::Sink,
        ApplianceKind::Dishwasher,
        ApplianceKind::Hob,
        ApplianceKind::Oven,
        ApplianceKind::Hood,
        ApplianceKind::Microwave,
        ApplianceKind::Fridge,
        ApplianceKind::Freezer,
    ];
    ORDER
        .iter()
        .filter(|k| {
            p.levels
                .iter()
                .flat_map(|l| &l.appliances)
                .any(|a| a.kind == **k)
        })
        .map(|k| w.low(&plancraft_commands::appliance::kind_name(&w.lang, *k)))
        .collect()
}

/// Appareils sanitaires posés dans une pièce, avec leur largeur.
pub fn sanitary(l: &Level, r: &Room, w: &Words) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for o in &l.objects {
        let Some(item) = plancraft_commands::object::item_of(o) else {
            continue;
        };
        if item.subcategory != "sanitary" || !plancraft_geom::ceiling::contains(&r.polygon, o.point)
        {
            continue;
        }
        let name = w.low(&plancraft_commands::library::name(&w.lang, &o.item_id));
        // Le nom d'un receveur ou d'une baignoire porte déjà sa taille.
        let t = if name.chars().any(|c| c.is_ascii_digit()) || item.id.starts_with("wc") {
            name
        } else {
            w.f(
                "thing-width",
                json!({ "thing": name, "width": w.cm(o.size[0]) }),
            )
        };
        if !out.contains(&t) {
            out.push(t);
        }
    }
    out
}

/// Vrai si un mur créé par le projet borde la pièce, dans un projet qui garde des murs.
pub fn bounded_by_new_wall(p: &Project, l: &Level, r: &Room) -> bool {
    if p.phases.is_empty() {
        return false;
    }
    l.walls
        .iter()
        .filter(|w| p.phase_of(w.id).created == CreatedPhase::New)
        .any(|w| {
            [
                plancraft_model::WallSide::Left,
                plancraft_model::WallSide::Right,
            ]
            .into_iter()
            .any(|s| plancraft_commands::material::room_facing(p, l, w, s) == Some(r.id))
        })
}

/// Pièces d'eau.
pub fn wet(r: &Room) -> bool {
    matches!(
        r.usage,
        Some(RoomUsage::Bathroom | RoomUsage::ShowerRoom | RoomUsage::Wc)
    )
}

/// Portes d'une pièce vers les autres pièces : leurs noms.
pub fn neighbours(p: &Project, l: &Level, r: &Room) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for o in openings(p, l, r) {
        if let Some(b) = o.beyond {
            if b.id != r.id && !o.opening.kind.is_window() && !out.contains(&b.name) {
                out.push(b.name.clone());
            }
        }
    }
    out
}
