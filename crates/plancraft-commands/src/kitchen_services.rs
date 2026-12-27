//! Élévations de cuisine cotées et liaison élec/plomberie (S10.4).
//!
//! Orchestration des briques existantes, sans donnée nouvelle dans le projet :
//! - `kitchen.elevations` crée une élévation intérieure (S06.3) par mur portant des meubles de
//!   cuisine, avec la cotation automatique (S07.1) ;
//! - le dessin d'une élévation intérieure reçoit les meubles, plans de travail, crédences,
//!   appareils et points de service posés contre le mur regardé ([`solids`]), et sa cotation
//!   les largeurs de modules et les hauteurs ([`chains`]) : calculés à la lecture, ils suivent
//!   chaque déplacement (REQ-07) ;
//! - `kitchen.services.sync` compare les besoins des appareils (`data/kitchen/appliances.json`)
//!   aux appareils électriques (S08.1) et sanitaires (S09.1) proches, crée en option les points
//!   manquants avec `elec.place` et `plumb.fixture.place`, et signale les points cachés derrière
//!   un meuble haut ou dans une découpe (REQ-08).

use std::collections::{BTreeMap, BTreeSet};

use plancraft_geom::dimension::{ChainStop, DimensionKind, ElevationChain};
use plancraft_geom::elevation::{
    interior_view, room_on_wall, Drawing, InteriorView, Line, LineKind, Solid,
};
use plancraft_geom::Point;
use plancraft_model::{
    Appliance, ApplianceKind, ElecKind, Elevation, ElevationKind, Level, Project, ProjectId,
    ViewDimensions, WallSide, WallType,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::appliance::{entry, footprint as appliance_footprint};
use crate::kitchen::{footprint as cabinet_footprint, row_of, RowKind};
use crate::project::Workspace;
use crate::wall::{invalid, level_not_found};
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Registry};

/// Distance en plan au-delà de laquelle un objet n'est plus « contre » la face regardée, en mm.
const AGAINST_FACE: f64 = 150.0;
/// Taille d'un point électrique dessiné en élévation (carré), en mm.
const DEVICE_SIZE: f64 = 80.0;
/// Taille d'un raccordement d'eau dessiné en élévation (carré), en mm.
const CONNECTION_SIZE: f64 = 50.0;
/// Écart entre un point de service et sa cote de hauteur, en mm.
const SERVICE_DIM_GAP: f64 = 60.0;
/// Points de service cotés sur une même chaîne quand ils sont à moins de cet écart en largeur,
/// en mm.
const SERVICE_GROUP: f64 = 300.0;
/// Tolérance d'appartenance d'un point à une emprise, en mm (point posé sur la face du mur).
const TOUCH: f64 = 5.0;

fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

/// Distance d'un point à un polygone convexe (nulle dedans).
fn distance_to(poly: &[Point], q: Point) -> f64 {
    if inside(poly, q, 0.0) {
        return 0.0;
    }
    let n = poly.len();
    (0..n)
        .map(|i| {
            let (a, b) = (poly[i], poly[(i + 1) % n]);
            let ab = sub(b, a);
            let l2 = dot(ab, ab);
            let t = if l2 < 1e-12 {
                0.0
            } else {
                (dot(sub(q, a), ab) / l2).clamp(0.0, 1.0)
            };
            let p = [a[0] + ab[0] * t, a[1] + ab[1] * t];
            (q[0] - p[0]).hypot(q[1] - p[1])
        })
        .fold(f64::INFINITY, f64::min)
}

/// Point dans un polygone convexe, à `tol` près vers l'extérieur.
fn inside(poly: &[Point], q: Point, tol: f64) -> bool {
    let n = poly.len();
    if n < 3 {
        return false;
    }
    let area: f64 = (0..n)
        .map(|i| {
            let (a, b) = (poly[i], poly[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    let s = area.signum();
    (0..n).all(|i| {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        let e = sub(b, a);
        let l = e[0].hypot(e[1]);
        l < 1e-12 || s * (e[0] * (q[1] - a[1]) - e[1] * (q[0] - a[0])) / l >= -tol
    })
}

// --- Contenu de cuisine d'une élévation ------------------------------------------------------

/// Point de service vu en élévation.
struct Service {
    id: ProjectId,
    point: Point,
    /// Hauteur au-dessus du sol fini.
    height: f64,
    size: f64,
}

/// Cuisine posée contre la face regardée d'une élévation intérieure.
struct Content<'a> {
    view: InteriorView,
    level: &'a Level,
    /// Meubles : (meuble, rangée).
    cabinets: Vec<(&'a plancraft_model::Cabinet, RowKind)>,
    /// Plans de travail : (identifiant, géométrie).
    worktops: Vec<(&'a plancraft_model::Worktop, crate::worktop::Geometry)>,
    appliances: Vec<&'a Appliance>,
    services: Vec<Service>,
}

/// Contour contre la face : son point le plus proche à moins de [`AGAINST_FACE`] devant elle.
fn against(v: &InteriorView, ring: &[Point]) -> bool {
    let near = ring
        .iter()
        .map(|q| v.depth(*q))
        .fold(f64::INFINITY, f64::min);
    // Le même mur peut porter les meubles d'une autre pièce, hors du dessin.
    (-TOUCH..=AGAINST_FACE).contains(&near) && in_width(v, ring)
}

/// Contour au moins en partie dans la largeur dessinée.
fn in_width(v: &InteriorView, ring: &[Point]) -> bool {
    let (u0, u1) = ring
        .iter()
        .map(|q| v.u(*q))
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), u| {
            (a.min(u), b.max(u))
        });
    u1 > TOUCH && u0 < v.u_range[1] - v.u_range[0] - TOUCH
}

fn content<'a>(p: &'a Project, e: &Elevation) -> Option<Content<'a>> {
    let view = interior_view(p, e).ok()?;
    let level = p.levels.iter().find(|l| l.id == view.level_id)?;
    let cabinets: Vec<_> = level
        .cabinets
        .iter()
        .filter(|c| against(&view, &cabinet_footprint(c)))
        .map(|c| (c, row_of(c.kind)))
        .collect();
    let worktops: Vec<_> = level
        .worktops
        .iter()
        .map(|w| (w, crate::worktop::geometry(level, &p.wall_types, w)))
        .filter(|(_, g)| g.outline.iter().any(|r| against(&view, r)))
        .collect();
    let appliances: Vec<_> = level
        .appliances
        .iter()
        .filter(|a| against(&view, &appliance_footprint(a)))
        .collect();
    let mut services = Vec::new();
    for d in &level.electrical_devices {
        let near = (-TOUCH..=AGAINST_FACE).contains(&view.depth(d.point));
        if near && in_width(&view, &[d.point]) && d.height < 1e6 {
            services.push(Service {
                id: d.id,
                point: d.point,
                height: d.height,
                size: DEVICE_SIZE,
            });
        }
    }
    for o in &level.objects {
        if crate::plumbing::fixture_of(o).is_none() {
            continue;
        }
        for c in crate::plumbing::connections(o) {
            let near = (-TOUCH..=AGAINST_FACE + 100.0).contains(&view.depth(c.point));
            if near && in_width(&view, &[c.point]) {
                services.push(Service {
                    id: o.id,
                    point: c.point,
                    height: c.height,
                    size: CONNECTION_SIZE,
                });
            }
        }
    }
    let any = !cabinets.is_empty() || !worktops.is_empty() || !appliances.is_empty();
    any.then_some(Content {
        view,
        level,
        cabinets,
        worktops,
        appliances,
        services,
    })
}

/// Volumes de cuisine d'une élévation intérieure (vide pour une façade ou sans cuisine).
pub fn solids(p: &Project, e: &Elevation) -> Vec<Solid> {
    if e.kind != ElevationKind::Interior {
        return Vec::new();
    }
    let Some(k) = content(p, e) else {
        return Vec::new();
    };
    let z = k.level.elevation;
    let mut out = Vec::new();
    for (c, _) in &k.cabinets {
        out.push(Solid {
            object_id: Some(c.id),
            ring: cabinet_footprint(c).to_vec(),
            z0: z + c.elevation,
            z1: z + c.elevation + c.height,
        });
    }
    for (w, g) in &k.worktops {
        for ring in &g.outline {
            out.push(Solid {
                object_id: Some(w.id),
                ring: ring.clone(),
                z0: z + g.bottom,
                z1: z + g.top,
            });
        }
        if let (Some(b), Some(h)) = (&w.backsplash, g.backsplash_height) {
            for ring in &g.backsplash {
                out.push(Solid {
                    object_id: Some(b.id),
                    ring: ring.clone(),
                    z0: z + g.top,
                    z1: z + g.top + h,
                });
            }
        }
    }
    for a in &k.appliances {
        out.push(Solid {
            object_id: Some(a.id),
            ring: appliance_footprint(a).to_vec(),
            z0: z + a.elevation,
            z1: z + a.elevation + a.height,
        });
    }
    out
}

/// Points de service d'une élévation intérieure : carrés centrés sur leur hauteur de pose,
/// dessinés par-dessus les meubles (un point caché derrière un meuble bas reste visible pour
/// l'électricien et le plombier).
pub fn overlay(p: &Project, e: &Elevation, d: &mut Drawing) {
    if e.kind != ElevationKind::Interior {
        return;
    }
    let Some(k) = content(p, e) else {
        return;
    };
    let z = k.level.elevation;
    for s in &k.services {
        let u = k.view.u(s.point);
        let h = s.size / 2.0;
        let (u0, u1, z0, z1) = (u - h, u + h, z + s.height - h, z + s.height + h);
        for (a, b) in [
            ([u0, z0], [u1, z0]),
            ([u1, z0], [u1, z1]),
            ([u1, z1], [u0, z1]),
            ([u0, z1], [u0, z0]),
        ] {
            d.lines.push(Line {
                a,
                b,
                kind: LineKind::Visible,
                object_id: Some(s.id),
            });
        }
    }
}

/// Chaînes de cotes de cuisine d'une élévation intérieure (REQ-02, REQ-03).
pub fn chains(p: &Project, e: &Elevation, d: &Drawing) -> Vec<ElevationChain> {
    if e.kind != ElevationKind::Interior {
        return Vec::new();
    }
    let Some(k) = content(p, e) else {
        return Vec::new();
    };
    let v = &k.view;
    let z = k.level.elevation;
    let span = |ring: &[Point]| {
        ring.iter()
            .map(|q| v.u(*q))
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), u| {
                (a.min(u), b.max(u))
            })
    };
    let mut out = Vec::new();
    // Largeurs de modules : rangée basse et colonnes sous le dessin, meubles hauts au-dessus.
    let modules = |rows: &[RowKind], z_at: &dyn Fn(&plancraft_model::Cabinet) -> f64| {
        let mut stops = Vec::new();
        let mut objects = Vec::new();
        for (c, r) in &k.cabinets {
            if !rows.contains(r) {
                continue;
            }
            let (u0, u1) = span(&cabinet_footprint(c));
            for u in [u0, u1] {
                stops.push(ChainStop {
                    s: u,
                    at: [u, z_at(c)],
                    object: Some(c.id),
                });
            }
            objects.push(c.id);
        }
        (stops, objects)
    };
    let (stops, objects) = modules(&[RowKind::Base, RowKind::Tall], &|c| z + c.elevation);
    if !stops.is_empty() {
        out.push(ElevationChain {
            kind: DimensionKind::ModuleWidths,
            vertical: false,
            line: v.z[0],
            shift: -1.0,
            stops,
            objects,
        });
    }
    let (stops, objects) = modules(&[RowKind::Wall], &|c| z + c.elevation + c.height);
    if !stops.is_empty() {
        let top = k
            .cabinets
            .iter()
            .filter(|(_, r)| *r == RowKind::Wall)
            .map(|(c, _)| z + c.elevation + c.height)
            .fold(f64::NEG_INFINITY, f64::max);
        out.push(ElevationChain {
            kind: DimensionKind::ModuleWidths,
            vertical: false,
            line: top,
            shift: 1.0,
            stops,
            objects,
        });
    }
    // Hauteurs : sol, plan de travail, crédence, meubles hauts (dessous et dessus).
    let right = d.bbox[2];
    let mut stops = vec![ChainStop {
        s: z,
        at: [right, z],
        object: Some(k.level.id),
    }];
    let mut objects = Vec::new();
    for (w, g) in &k.worktops {
        let (_, u1) = g
            .outline
            .iter()
            .map(|r| span(r))
            .fold((f64::INFINITY, f64::NEG_INFINITY), |a, b| {
                (a.0.min(b.0), a.1.max(b.1))
            });
        stops.push(ChainStop {
            s: z + g.top,
            at: [u1, z + g.top],
            object: Some(w.id),
        });
        objects.push(w.id);
        if let (Some(b), Some(h)) = (&w.backsplash, g.backsplash_height) {
            stops.push(ChainStop {
                s: z + g.top + h,
                at: [u1, z + g.top + h],
                object: Some(b.id),
            });
            objects.push(b.id);
        }
    }
    for (c, r) in &k.cabinets {
        if *r != RowKind::Wall {
            continue;
        }
        let (_, u1) = span(&cabinet_footprint(c));
        for s in [z + c.elevation, z + c.elevation + c.height] {
            stops.push(ChainStop {
                s,
                at: [u1, s],
                object: Some(c.id),
            });
        }
        objects.push(c.id);
    }
    if stops.len() > 1 {
        out.push(ElevationChain {
            kind: DimensionKind::FittingHeights,
            vertical: true,
            line: right,
            shift: 2.0,
            stops,
            objects,
        });
    }
    // Points de service : hauteurs depuis le sol fini, une chaîne par groupe de points voisins,
    // à droite du groupe (REQ-03).
    let mut services: Vec<(f64, &Service)> = k.services.iter().map(|s| (v.u(s.point), s)).collect();
    services.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut groups: Vec<Vec<(f64, &Service)>> = Vec::new();
    for s in services {
        match groups.last_mut() {
            Some(g) if s.0 - g[g.len() - 1].0 <= SERVICE_GROUP => g.push(s),
            _ => groups.push(vec![s]),
        }
    }
    for g in groups {
        let right = g
            .iter()
            .map(|(u, s)| u + s.size / 2.0)
            .fold(f64::NEG_INFINITY, f64::max);
        // Une cote par point, depuis le sol, décalées les unes des autres dans le groupe.
        let mut heights: Vec<(f64, f64, ProjectId)> = Vec::new();
        for (u, s) in &g {
            if !heights
                .iter()
                .any(|h| (h.1 - s.height).abs() < 1.0 && h.2 == s.id)
            {
                heights.push((*u + s.size / 2.0, s.height, s.id));
            }
        }
        heights.sort_by(|a, b| a.1.total_cmp(&b.1));
        for (i, (at_u, h, id)) in heights.into_iter().enumerate() {
            out.push(ElevationChain {
                kind: DimensionKind::ServiceHeight,
                vertical: true,
                line: right + SERVICE_DIM_GAP,
                shift: i as f64 * 0.5,
                stops: vec![
                    ChainStop {
                        s: z,
                        at: [right, z],
                        object: Some(k.level.id),
                    },
                    ChainStop {
                        s: z + h,
                        at: [at_u, z + h],
                        object: Some(id),
                    },
                ],
                objects: vec![id],
            });
        }
    }
    out
}

// --- kitchen.elevations ----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ElevationsInput {
    /// Document visé.
    pub doc: String,
    pub level_id: ProjectId,
    /// Identifiants imposés des élévations créées (rejeu) ; ceux qui manquent sont nouveaux.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ids: Option<Vec<ProjectId>>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ElevationsOutput {
    /// Élévations des murs de cuisine, une par pièce qui y a des meubles, dans l'ordre des murs du
    /// niveau : créées, ou déjà présentes pour ce mur, ce côté et cette pièce.
    pub view_ids: Vec<ProjectId>,
    /// Élévations créées par la commande.
    pub created: Vec<ProjectId>,
}

pub struct KitchenElevations;
impl CommandInfo for KitchenElevations {
    type Input = ElevationsInput;
    type Output = ElevationsOutput;
    const NAME: &'static str = "kitchen.elevations";
    const SUMMARY_KEY: &'static str = "kitchen-elevations-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found", "invalid_input"];
}

/// Mur portant des meubles de cuisine, vu de la pièce où ils sont.
struct KitchenWall {
    wall_id: ProjectId,
    side: WallSide,
    /// Pièce des meubles, si elle borde ce mur.
    room_id: Option<ProjectId>,
    /// Pièce montrée par l'élévation.
    shown: Option<ProjectId>,
}

/// Élévation intérieure à créer pour un mur de cuisine.
fn wall_elevation(id: ProjectId, name: String, w: &KitchenWall) -> Elevation {
    Elevation {
        id,
        name,
        kind: ElevationKind::Interior,
        azimuth: None,
        wall_id: Some(w.wall_id),
        side: Some(w.side),
        room_id: w.room_id,
        depth: None,
        scale: crate::elevation::DEFAULT_SCALE,
    }
}

/// Murs, côtés et pièces portant des meubles de cuisine, dans l'ordre des murs du niveau puis de
/// ses pièces.
fn kitchen_walls(p: &Project, level: &Level) -> Vec<KitchenWall> {
    let mut out: Vec<KitchenWall> = Vec::new();
    for w in &level.walls {
        for side in [WallSide::Left, WallSide::Right] {
            // Rang de la pièce de chaque meuble du mur ; hors pièce en dernier.
            let mut rooms: Vec<usize> = level
                .cabinets
                .iter()
                .filter(|c| {
                    c.wall
                        .as_ref()
                        .is_some_and(|a| a.wall_id == w.id && a.side == side)
                })
                .map(|c| {
                    let f = cabinet_footprint(c);
                    let mid = [(f[0][0] + f[2][0]) / 2.0, (f[0][1] + f[2][1]) / 2.0];
                    level
                        .rooms
                        .iter()
                        .position(|r| plancraft_geom::ceiling::contains(&r.polygon, mid))
                        .unwrap_or(usize::MAX)
                })
                .collect();
            rooms.sort_unstable();
            rooms.dedup();
            for i in rooms {
                let room_id = level
                    .rooms
                    .get(i)
                    .map(|r| r.id)
                    .filter(|id| room_on_wall(p, level, w, side, *id).is_some());
                let mut k = KitchenWall {
                    wall_id: w.id,
                    side,
                    room_id,
                    shown: None,
                };
                k.shown = shown_room(p, &wall_elevation(w.id, String::new(), &k));
                let known = |x: &KitchenWall| {
                    x.wall_id == k.wall_id && x.side == k.side && x.shown == k.shown
                };
                if !out.iter().any(known) {
                    out.push(k);
                }
            }
        }
    }
    out
}

/// Pièce montrée par l'élévation intérieure `e`.
fn shown_room(p: &Project, e: &Elevation) -> Option<ProjectId> {
    interior_view(p, e).ok()?.room_id
}

impl Mutation<Workspace> for KitchenElevations {
    fn run(
        &self,
        input: ElevationsInput,
        ws: &mut Workspace,
    ) -> Result<Done<ElevationsOutput>, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let level = p
            .levels
            .iter()
            .find(|l| l.id == input.level_id)
            .ok_or_else(|| level_not_found(input.level_id))?;
        let walls = kitchen_walls(p, level);
        // Élévation déjà présente pour le mur, le côté et la pièce, ou à créer.
        let on = |e: &Elevation, k: &KitchenWall| {
            e.kind == ElevationKind::Interior
                && e.wall_id == Some(k.wall_id)
                && e.side == Some(k.side)
        };
        let lost = |e: &Elevation| crate::elevation::room_lost(p, e);
        let mut existing: Vec<Option<ProjectId>> = walls
            .iter()
            .map(|k| {
                p.elevations
                    .iter()
                    .find(|e| on(e, k) && !lost(e) && shown_room(p, e) == k.shown)
                    .map(|e| e.id)
            })
            .collect();
        // Élévation dont la pièce a disparu (pièces réunies puis recoupées) : elle prend celle d'un
        // mur resté sans élévation, au lieu d'un doublon.
        let mut moved: Vec<(ProjectId, Option<ProjectId>)> = Vec::new();
        for (k, found) in walls.iter().zip(&mut existing) {
            if found.is_none() {
                let free = |e: &&Elevation| {
                    on(e, k) && lost(e) && !moved.iter().any(|(id, _)| *id == e.id)
                };
                if let Some(e) = p.elevations.iter().find(free) {
                    *found = Some(e.id);
                    moved.push((e.id, k.room_id));
                }
            }
        }
        let missing = existing.iter().filter(|e| e.is_none()).count();
        // Un ancien historique n'a qu'un identifiant par mur : les autres élévations en reçoivent
        // un nouveau.
        let mut fresh = input.ids.clone().unwrap_or_default();
        if fresh.len() > missing {
            return Err(invalid(Self::NAME, "/ids"));
        }
        while fresh.len() < missing {
            fresh.push(ws.new_id());
        }
        let mut fresh = fresh.into_iter();
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let before_elevations = p.elevations.clone();
        let before_dimensions = p.dimensions.clone();
        let lang = p.language.clone();
        for e in &mut p.elevations {
            if let Some((_, room)) = moved.iter().find(|(id, _)| *id == e.id) {
                e.room_id = *room;
            }
        }
        let mut view_ids = Vec::new();
        let mut created = Vec::new();
        for (wall, found) in walls.into_iter().zip(existing) {
            if let Some(id) = found {
                view_ids.push(id);
                continue;
            }
            let id = fresh.next().expect("un identifiant par élévation créée");
            let name = free_name(p, &lang);
            p.elevations.push(wall_elevation(id, name, &wall));
            p.dimensions.entry(id).or_insert_with(|| ViewDimensions {
                auto: Some(Default::default()),
                ..Default::default()
            });
            view_ids.push(id);
            created.push(id);
        }
        let inverse = sequence(
            &input.doc,
            vec![
                Inverse::new(
                    crate::dimension::DimensionRestore::NAME,
                    crate::dimension::RestoreInput {
                        doc: input.doc.clone(),
                        dimensions: before_dimensions,
                    },
                ),
                Inverse::new(
                    crate::elevation::ElevationRestore::NAME,
                    crate::elevation::RestoreInput {
                        doc: input.doc.clone(),
                        elevations: before_elevations,
                    },
                ),
            ],
        );
        Ok(Done {
            output: ElevationsOutput { view_ids, created },
            inverse,
        })
    }

    fn recorded_input(&self, input: &Value, output: &ElevationsOutput) -> Value {
        let mut v = input.clone();
        v["ids"] = serde_json::to_value(&output.created).expect("identifiants");
        v
    }
}

/// Premier nom libre « Élévation cuisine n ».
fn free_name(p: &Project, lang: &str) -> String {
    (1..)
        .map(|n| {
            let mut params = serde_json::Map::new();
            params.insert("n".into(), Value::from(n));
            crate::i18n::translate(lang, "kitchen-elevation-name", &params)
        })
        .find(|name| !p.elevations.iter().any(|e| &e.name == name))
        .expect("nom libre")
}

/// Inverse composé : étapes exécutées dans l'ordre par `command.sequence`.
fn sequence(doc: &str, steps: Vec<Inverse>) -> Inverse {
    Inverse::new(
        crate::room::CommandSequence::NAME,
        crate::room::SequenceInput {
            doc: doc.to_owned(),
            steps,
        },
    )
}

// --- kitchen.services.sync -------------------------------------------------------------------

/// Besoin d'un appareil (S10.3, `data/kitchen/appliances.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Need {
    /// Point électrique : type d'appareil électrique, hauteur de pose par défaut.
    Electrical { device: ElecKind, height: f64 },
    /// Arrivée d'eau : type d'appareil sanitaire (raccordements S09.1).
    Water {
        fixture: crate::plumbing::FixtureKind,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MissingNeed {
    pub appliance_id: ProjectId,
    pub appliance_kind: ApplianceKind,
    pub need: Need,
}

/// Nature d'un conflit de point de service (REQ-08).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ConflictKind {
    /// Derrière un meuble haut.
    BehindWallCabinet,
    /// Dans la découpe d'un plan de travail.
    InCutout,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ServiceConflict {
    pub kind: ConflictKind,
    /// Point de service : appareil électrique ou appareil sanitaire (raccordement).
    pub object_id: ProjectId,
    /// Meuble haut ou plan de travail en cause.
    pub obstacle_id: ProjectId,
    /// Découpe en cause (`in_cutout`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cutout_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SyncInput {
    /// Document visé.
    pub doc: String,
    pub level_id: ProjectId,
    /// Crée les points manquants (REQ-05) ; par défaut, liste seulement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub create: Option<bool>,
    /// Nombre de prises voulues au-dessus des plans de travail (REQ-06, avec `create`) : les
    /// prises déjà présentes comptent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0, max = 50))]
    pub worktop_outlets: Option<u32>,
    /// Identifiants imposés des points créés, dans l'ordre de `created` (rejeu).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ids: Option<Vec<ProjectId>>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct SyncOutput {
    /// Besoins sans point correspondant après la commande.
    pub missing: Vec<MissingNeed>,
    /// Points créés : appareils électriques et appareils sanitaires.
    pub created: Vec<ProjectId>,
    pub conflicts: Vec<ServiceConflict>,
}

pub struct KitchenServicesSync;
impl CommandInfo for KitchenServicesSync {
    type Input = SyncInput;
    type Output = SyncOutput;
    const NAME: &'static str = "kitchen.services.sync";
    const SUMMARY_KEY: &'static str = "kitchen-services-sync-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found", "invalid_input"];
}

/// Réglages des points de service (`services` de `data/kitchen/appliances.json`).
fn settings() -> &'static crate::appliance::Services {
    &crate::appliance::catalog().services
}

/// Types d'appareils électriques qui couvrent un besoin `device`.
fn covers(need: ElecKind, have: ElecKind) -> bool {
    need == have
        || matches!(
            (need, have),
            (ElecKind::Socket, ElecKind::SwitchedSocket) | (ElecKind::Hob, ElecKind::Socket32a)
        )
}

/// Besoins de l'appareil `a`.
fn needs_of(a: &Appliance) -> Vec<Need> {
    let n = &entry(a.kind).needs;
    let mut out = Vec::new();
    if let Some(e) = &n.electrical {
        out.push(Need::Electrical {
            device: e.device,
            height: e.height,
        });
    }
    if let Some(w) = &n.water {
        if let Some(f) = crate::plumbing::FixtureKind::ALL
            .into_iter()
            .find(|k| k.name() == w.fixture)
        {
            out.push(Need::Water { fixture: f });
        }
    }
    out
}

/// Besoins non couverts du niveau.
fn missing(level: &Level) -> Vec<MissingNeed> {
    matched(level).0
}

/// Sanitaires qui ne sont que le point d'eau d'un appareil de cuisine : le même objet, à ne pas
/// compter deux fois (S17.9).
pub fn water_points(level: &Level) -> BTreeSet<ProjectId> {
    matched(level).1
}

/// Besoins non couverts, et sanitaires qui couvrent un besoin d'eau : chaque point couvre un
/// besoin (un bloc de `n` prises en couvre `n`), le plus proche d'abord, dans l'ordre des appareils.
fn matched(level: &Level) -> (Vec<MissingNeed>, BTreeSet<ProjectId>) {
    let mut water = BTreeSet::new();
    let reach = settings().match_distance;
    let mut used: BTreeMap<ProjectId, u32> = BTreeMap::new();
    let mut out = Vec::new();
    for a in &level.appliances {
        let fp = appliance_footprint(a);
        for need in needs_of(a) {
            let found = match &need {
                Need::Electrical { device, .. } => level
                    .electrical_devices
                    .iter()
                    .filter(|d| covers(*device, d.kind))
                    .filter(|d| used.get(&d.id).copied().unwrap_or(0) < d.quantity)
                    .map(|d| (distance_to(&fp, d.point), d.id))
                    .filter(|(dist, _)| *dist <= reach)
                    .min_by(|x, y| x.0.total_cmp(&y.0)),
                Need::Water { fixture } => level
                    .objects
                    .iter()
                    .filter(|o| crate::plumbing::fixture_of(o).is_some_and(|f| f.kind == *fixture))
                    .filter(|o| !used.contains_key(&o.id))
                    .map(|o| (distance_to(&fp, o.point), o.id))
                    .filter(|(dist, _)| *dist <= reach)
                    .min_by(|x, y| x.0.total_cmp(&y.0)),
            };
            match found {
                Some((_, id)) => {
                    *used.entry(id).or_insert(0) += 1;
                    if matches!(need, Need::Water { .. }) {
                        water.insert(id);
                    }
                }
                None => out.push(MissingNeed {
                    appliance_id: a.id,
                    appliance_kind: a.kind,
                    need,
                }),
            }
        }
    }
    (out, water)
}

/// Points de service derrière un meuble haut ou dans une découpe (REQ-08).
pub fn conflicts(p: &Project, level: &Level) -> Vec<ServiceConflict> {
    let mut points: Vec<(ProjectId, Point, f64)> = level
        .electrical_devices
        .iter()
        .map(|d| (d.id, d.point, d.height))
        .collect();
    for o in &level.objects {
        if crate::plumbing::fixture_of(o).is_some() {
            for c in crate::plumbing::connections(o) {
                points.push((o.id, c.point, c.height));
            }
        }
    }
    let geoms: Vec<_> = level
        .worktops
        .iter()
        .map(|w| (w, crate::worktop::geometry(level, &p.wall_types, w)))
        .collect();
    let mut out: Vec<ServiceConflict> = Vec::new();
    let mut push = |c: ServiceConflict| {
        if !out.contains(&c) {
            out.push(c);
        }
    };
    for (id, q, h) in points {
        for c in &level.cabinets {
            let hidden = row_of(c.kind) == RowKind::Wall
                && h >= c.elevation
                && h <= c.elevation + c.height
                && inside(&cabinet_footprint(c), q, TOUCH);
            if hidden {
                push(ServiceConflict {
                    kind: ConflictKind::BehindWallCabinet,
                    object_id: id,
                    obstacle_id: c.id,
                    cutout_id: None,
                });
            }
        }
        for (w, g) in &geoms {
            if h < g.bottom - settings().cutout_band || h > g.top + settings().cutout_band {
                continue;
            }
            for (cut, rect) in w.cutouts.iter().zip(&g.cutouts) {
                if inside(rect, q, 0.0) {
                    push(ServiceConflict {
                        kind: ConflictKind::InCutout,
                        object_id: id,
                        obstacle_id: w.id,
                        cutout_id: Some(cut.id),
                    });
                }
            }
        }
    }
    out
}

/// Point électrique à créer pour un besoin : au dos de l'appareil (accroché au mur proche).
fn back_of(a: &Appliance) -> Point {
    crate::appliance::to_level_a(a, [0.0, -a.depth / 2.0])
}

/// Mur au dos de l'appareil, à la distance d'accroche : près d'un angle, ce n'est pas toujours le
/// plus proche de son centre. `None` pour un appareil en îlot.
fn wall_behind(level: &Level, types: &[WallType], a: &Appliance) -> Option<ProjectId> {
    let near = |id| crate::elec::nearest_face(level, types, a.point, Some(id));
    let walls = level.walls.iter().filter_map(|w| {
        let (dist, _, foot) = near(w.id)?;
        // Pied de la perpendiculaire dans le repère de l'appareil : derrière lui, à son aplomb.
        let front = crate::object::front(a.rotation_deg);
        let v = [a.point[0] - foot[0], a.point[1] - foot[1]];
        let behind = v[0] * front[0] + v[1] * front[1];
        let gap = (behind - a.depth / 2.0).abs();
        (gap <= crate::object::SNAP_ATTACH_DISTANCE && behind > 0.99 * dist).then_some((gap, w.id))
    });
    walls.min_by(|x, y| x.0.total_cmp(&y.0)).map(|x| x.1)
}

/// Positions des prises de plan de travail à ajouter : réparties le long des bords contre les
/// murs, à la hauteur réglée (REQ-06).
fn outlet_points(p: &Project, level: &Level, wanted: u32) -> Vec<Point> {
    let mut edges: Vec<[Point; 2]> = Vec::new();
    let mut have = 0u32;
    for w in &level.worktops {
        let g = crate::worktop::geometry(level, &p.wall_types, w);
        for e in &g.wall_edges {
            have += level
                .electrical_devices
                .iter()
                .filter(|d| covers(ElecKind::Socket, d.kind) && d.height > g.top)
                .filter(|d| distance_to(&[e[0], e[1], e[1], e[0]], d.point) <= TOUCH * 10.0)
                .map(|d| d.quantity)
                .sum::<u32>();
            edges.push(*e);
        }
    }
    let n = wanted.saturating_sub(have) as usize;
    let total: f64 = edges
        .iter()
        .map(|[a, b]| (b[0] - a[0]).hypot(b[1] - a[1]))
        .sum();
    if n == 0 || total < 1.0 {
        return Vec::new();
    }
    (0..n)
        .map(|i| {
            let mut at = (i as f64 + 0.5) * total / n as f64;
            let mut q = edges[edges.len() - 1][1];
            for [a, b] in &edges {
                let l = (b[0] - a[0]).hypot(b[1] - a[1]);
                if at <= l {
                    let t = if l > 0.0 { at / l } else { 0.0 };
                    q = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                    break;
                }
                at -= l;
            }
            [round1(q[0]), round1(q[1])]
        })
        .collect()
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

impl Mutation<Workspace> for KitchenServicesSync {
    fn run(&self, input: SyncInput, ws: &mut Workspace) -> Result<Done<SyncOutput>, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let level = p
            .levels
            .iter()
            .find(|l| l.id == input.level_id)
            .ok_or_else(|| level_not_found(input.level_id))?;
        if input.worktop_outlets.is_some() && input.create != Some(true) {
            return Err(invalid(Self::NAME, "/worktop_outlets"));
        }
        // Points à créer : (besoin, point en plan, rotation).
        enum Create {
            Device {
                kind: ElecKind,
                point: Point,
                height: f64,
            },
            Fixture {
                appliance: Appliance,
                fixture: crate::plumbing::FixtureKind,
                wall_id: Option<ProjectId>,
            },
        }
        let mut todo = Vec::new();
        if input.create == Some(true) {
            for m in missing(level) {
                let a = level
                    .appliances
                    .iter()
                    .find(|a| a.id == m.appliance_id)
                    .expect("appareil du besoin");
                todo.push(match m.need {
                    Need::Electrical { device, height } => Create::Device {
                        kind: device,
                        point: back_of(a),
                        height,
                    },
                    Need::Water { fixture } => Create::Fixture {
                        appliance: a.clone(),
                        fixture,
                        wall_id: wall_behind(level, &p.wall_types, a),
                    },
                });
            }
            for q in outlet_points(p, level, input.worktop_outlets.unwrap_or(0)) {
                todo.push(Create::Device {
                    kind: ElecKind::Socket,
                    point: q,
                    height: settings().worktop_outlet_height,
                });
            }
        }
        if let Some(ids) = &input.ids {
            if ids.len() != todo.len() {
                return Err(invalid(Self::NAME, "/ids"));
            }
        }
        let mut ids = input.ids.clone().map(Vec::into_iter);
        let mut created = Vec::new();
        let mut inverses = Vec::new();
        for c in todo {
            let forced = ids.as_mut().and_then(Iterator::next);
            match c {
                Create::Device {
                    kind,
                    point,
                    height,
                } => {
                    let done = crate::elec::ElecPlace.run(
                        crate::elec::PlaceInput {
                            doc: input.doc.clone(),
                            level_id: input.level_id,
                            kind,
                            point,
                            height: Some(height),
                            suspension: None,
                            quantity: None,
                            wall_id: None,
                            rotation_deg: None,
                            device_id: forced,
                        },
                        ws,
                    )?;
                    created.push(done.output.device_id);
                    inverses.push(done.inverse);
                }
                Create::Fixture {
                    appliance,
                    fixture,
                    wall_id,
                } => {
                    let done = crate::plumbing::PlumbFixturePlace.run(
                        crate::plumbing::PlaceInput {
                            doc: input.doc.clone(),
                            level_id: input.level_id,
                            kind: fixture,
                            point: appliance.point,
                            rotation_deg: Some(appliance.rotation_deg),
                            width: Some(appliance.width),
                            depth: Some(appliance.depth),
                            height: Some(appliance.height),
                            wall_id,
                            fixture_id: forced,
                        },
                        ws,
                    )?;
                    // Sans mur au dos, la pose a pu s'accrocher à un mur voisin.
                    if wall_id.is_none() {
                        let p = &mut ws.doc_mut(&input.doc)?.project;
                        let mut objects = p.levels.iter_mut().flat_map(|l| &mut l.objects);
                        if let Some(o) = objects.find(|o| o.id == done.output.fixture_id) {
                            o.point = appliance.point;
                            o.rotation_deg = appliance.rotation_deg.rem_euclid(360.0);
                            o.wall = None;
                        }
                    }
                    created.push(done.output.fixture_id);
                    inverses.push(done.inverse);
                }
            }
        }
        let p = &ws.doc(&input.doc)?.project;
        let level = p
            .levels
            .iter()
            .find(|l| l.id == input.level_id)
            .expect("niveau vérifié");
        inverses.reverse();
        let inverse = if inverses.is_empty() {
            // Rien de créé : remettre les appareils électriques tels quels.
            Inverse::new(
                crate::elec::ElecRestore::NAME,
                crate::elec::RestoreInput {
                    doc: input.doc.clone(),
                    level_id: input.level_id,
                    devices: level.electrical_devices.clone(),
                    links: None,
                },
            )
        } else {
            sequence(&input.doc, inverses)
        };
        Ok(Done {
            output: SyncOutput {
                missing: missing(level),
                created,
                conflicts: conflicts(p, level),
            },
            inverse,
        })
    }

    fn recorded_input(&self, input: &Value, output: &SyncOutput) -> Value {
        let mut v = input.clone();
        if !output.created.is_empty() {
            v["ids"] = serde_json::to_value(&output.created).expect("identifiants");
        }
        v
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(KitchenElevations)?;
    reg.register_mutation(KitchenServicesSync)?;
    Ok(())
}
