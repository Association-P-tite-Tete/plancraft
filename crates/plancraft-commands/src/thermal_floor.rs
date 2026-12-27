//! Planchers et toitures du rapport thermique (S19.3/REQ-06) : ce qui sépare une pièce chauffée du
//! froid par le bas ou par le haut.
//!
//! Vers le bas, la part d'un plancher sous une pièce chauffée est comparée aux pièces des niveaux
//! inférieurs : pièce chauffée (rien à compter), pièce non chauffée ou vide sous un étage
//! (plancher bas), sol sous le niveau le plus bas. Vers le haut, la part d'une pièce chauffée sous
//! un plancher est comparée aux pièces des niveaux supérieurs : combles ou autre pièce non chauffée,
//! toiture-terrasse ; ce qu'aucun plancher ne couvre est sous la toiture, dont le modèle ne donne
//! pas les couches (donnée manquante), et percé par ses fenêtres de toit. L'isolant posé sur un faux
//! plafond (#696) s'ajoute là où il est, sous le plancher haut de la pièce chauffée ou sous le
//! plancher bas, dans la pièce non chauffée du dessous ; la plaque et l'air ne sont pas comptés. Une pièce sans plancher
//! saisi garde sa ligne, sans couches : donnée manquante aussi.

use plancraft_geom::rooms::{overlap_area, room_boundaries, Region};
use plancraft_geom::slabs::{area, difference, footprint, union};
use plancraft_model::{DropCeiling, Level, LevelKind, Project, ProjectId, Room, Slab};
use schemars::JsonSchema;
use serde::Serialize;

use crate::thermal::{is_heated, layer, layers_r, round2, surface, Boundary, Layer};

/// En dessous, une bordure entre contours n'est pas une paroi, en mm².
const MIN_AREA: f64 = 50_000.0;

/// Paroi horizontale ou inclinée du rapport thermique.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FloorKind {
    /// Plancher bas sur local non chauffé ou sur vide.
    LowFloor,
    /// Plancher bas du niveau le plus bas : sol ou vide sanitaire, que le modèle ne distingue pas.
    GroundFloor,
    /// Plancher sous des combles ou un autre local non chauffé.
    UpperFloor,
    /// Plancher haut sous l'extérieur.
    FlatRoof,
    /// Toiture au-dessus d'une pièce sans plancher haut.
    Roof,
}

/// Part d'un plancher ou d'une toiture entre une pièce chauffée et le froid (REQ-06).
#[derive(Debug, Serialize, JsonSchema)]
pub struct ReportFloor {
    pub kind: FloorKind,
    /// Plancher ; absent sous une toiture ou sans plancher saisi.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slab_id: Option<ProjectId>,
    /// Toiture du niveau, quand il y en a une.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub roof_id: Option<ProjectId>,
    /// Faux plafond isolé compté dans cette part (#696).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ceiling_id: Option<ProjectId>,
    /// Niveau de la pièce chauffée.
    pub level_id: ProjectId,
    pub room_id: ProjectId,
    /// Pièce non chauffée de l'autre côté.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub other_room_id: Option<ProjectId>,
    /// Ce qui borde la paroi du côté froid ; absent sur le sol.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub boundary: Option<Boundary>,
    /// Surface en plan, trémies et fenêtres de toit déduites, en mm².
    pub area_mm2: f64,
    /// Couches, du dessus vers le dessous.
    pub layers: Vec<Layer>,
    /// Somme des résistances des couches, m²·K/W (absente si une donnée manque).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r_layers_m2k_w: Option<f64>,
    /// Résistance totale, résistances superficielles comprises ; absente sur le sol.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r_m2k_w: Option<f64>,
    /// U = 1 / R, W/(m²·K).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub u_w_m2k: Option<f64>,
    /// Une couche n'a ni λ ni R, ou les couches ne sont pas connues (REQ-07).
    pub thermal_data_missing: bool,
}

fn intersection(a: &Region, b: &Region) -> Region {
    if a.is_empty() || b.is_empty() {
        return Vec::new();
    }
    difference(a, &difference(a, b))
}

fn slab_layers(p: &Project, level: &Level, s: &Slab) -> Vec<Layer> {
    match s
        .floortype_id
        .and_then(|id| p.floor_types.iter().find(|t| t.id == id))
    {
        Some(t) => t
            .layers
            .iter()
            .map(|l| layer(p, Some(&l.material_id), l.thickness))
            .collect(),
        None => vec![layer(p, None, level.floor_thickness)],
    }
}

/// Emprise des murs et doublages d'un niveau : leur épaisseur n'est pas un vide.
fn walls_of(p: &Project, level: &Level) -> Region {
    let rings: Vec<Region> = room_boundaries(&level.walls, &p.wall_types)
        .into_iter()
        .map(|r| vec![r])
        .collect();
    union(&rings)
}

/// Fenêtre de toit du projet, avec ce qu'il faut pour la rattacher à une pièce.
#[derive(Debug)]
pub(crate) struct RoofLight {
    /// Commun aux fenêtres d'un même groupe.
    pub id: ProjectId,
    /// Rang dans `roof_lights`, propre à chaque fenêtre.
    pub rank: usize,
    pub roof_id: ProjectId,
    /// Altitude du niveau de sa toiture.
    elevation: f64,
    footprint: Region,
    /// Surface dans le plan du pan, en mm².
    pub area_mm2: f64,
    /// Direction de la pente descendante, en plan.
    pub down: [f64; 2],
}

impl RoofLight {
    pub fn plan_area(&self) -> f64 {
        area(&self.footprint)
    }
}

/// Fenêtres de toit posées sur leur pan ; une fenêtre qui n'y tient plus n'existe pas dans le toit
/// (`opening_out_of_plane` de `roof.list`).
pub(crate) fn roof_lights(p: &Project) -> Vec<RoofLight> {
    let mut out = Vec::new();
    for level in p.levels.iter().filter(|l| !l.roofs.is_empty()) {
        for g in plancraft_geom::roof::level_roofs(p, level) {
            let sizes = level.roofs.iter().filter(|r| r.id == g.roof_id);
            for w in sizes.flat_map(|r| &r.windows) {
                // Les fenêtres d'un groupe (S15.9) éclairent chacune leur pièce.
                for x in g.windows.iter().filter(|x| x.id == w.id) {
                    let (low, high) = (x.footprint[0], x.footprint[3]);
                    out.push(RoofLight {
                        id: w.id,
                        rank: out.len(),
                        roof_id: g.roof_id,
                        elevation: level.elevation,
                        footprint: vec![x.footprint.clone()],
                        area_mm2: w.width * w.height,
                        down: [low[0] - high[0], low[1] - high[1]],
                    });
                }
            }
        }
    }
    out
}

/// Planchers et toitures d'un niveau, et surface en plan de chaque fenêtre de toit au-dessus de
/// ses pièces chauffées.
pub(crate) struct Found<'a> {
    pub floors: Vec<ReportFloor>,
    pub lights: Vec<(&'a RoofLight, ProjectId, f64)>,
}

struct Side<'a> {
    level: &'a Level,
    room: ProjectId,
    slab: Option<(&'a Level, &'a Slab)>,
}

/// Matériau de l'isolant d'un faux plafond.
pub const CEILING_WOOL: &str = "mineral_wool";

fn overlap(a: &Region, b: &Region) -> bool {
    area(&intersection(a, b)) >= MIN_AREA
}

/// Faux plafonds d'une pièce, isolés ou non.
pub fn ceilings_over<'a>(
    level: &'a Level,
    room: &'a Room,
) -> impl Iterator<Item = &'a DropCeiling> {
    level.drop_ceilings.iter().filter(|d| {
        d.room_id == Some(room.id)
            || overlap(
                &room.polygon,
                plancraft_geom::dropceiling::polygon_of(level, d),
            )
    })
}

/// Faux plafonds isolés comptés sous le plancher `slab` dans le rapport.
pub fn ceilings_under(p: &Project, slab: ProjectId) -> Vec<&DropCeiling> {
    let all = || p.levels.iter().flat_map(|l| &l.drop_ceilings);
    if all().all(|d| d.insulation <= 0.0) {
        return Vec::new();
    }
    let lights = roof_lights(p);
    let ids: Vec<ProjectId> = p
        .levels
        .iter()
        .flat_map(|l| floors(p, l, &lights).floors)
        .filter(|f| f.slab_id == Some(slab))
        .filter_map(|f| f.ceiling_id)
        .collect();
    all().filter(|d| ids.contains(&d.id)).collect()
}

/// Deux faux plafonds isolés du niveau se recouvrent-ils ? Un seul isolant y est compté.
pub(crate) fn ceilings_overlap(level: &Level) -> bool {
    let of = |d| plancraft_geom::dropceiling::polygon_of(level, d);
    let wool: Vec<&DropCeiling> = level
        .drop_ceilings
        .iter()
        .filter(|d| d.insulation > 0.0)
        .collect();
    wool.iter()
        .enumerate()
        .any(|(i, a)| wool[..i].iter().any(|b| overlap(of(a), of(b))))
}

/// Part de `region` sous chaque faux plafond isolé du niveau, puis le reste.
fn under_ceilings<'a>(level: &'a Level, region: &Region) -> Vec<(Option<&'a DropCeiling>, Region)> {
    let mut rest = region.clone();
    let mut out = Vec::new();
    for d in level.drop_ceilings.iter().filter(|d| d.insulation > 0.0) {
        let covered = plancraft_geom::dropceiling::polygon_of(level, d);
        let part = intersection(&rest, covered);
        if area(&part) >= MIN_AREA {
            rest = difference(&rest, covered);
            out.push((Some(d), part));
        }
    }
    out.push((None, rest));
    out
}

fn entry(
    p: &Project,
    kind: FloorKind,
    side: &Side<'_>,
    boundary: Option<Boundary>,
    other: Option<ProjectId>,
    ceiling: Option<&DropCeiling>,
    area_mm2: f64,
) -> ReportFloor {
    let mut layers = side.slab.map_or(Vec::new(), |(l, s)| slab_layers(p, l, s));
    layers.extend(ceiling.map(|d| layer(p, Some(CEILING_WOOL), d.insulation)));
    // Sans plancher dessiné sous des combles, le faux plafond isolé est toute la paroi ; ailleurs,
    // il reste un plancher ou une toiture que rien ne décrit.
    let known = side.slab.is_some() || ceiling.is_some() && kind == FloorKind::UpperFloor;
    let r_layers = layers_r(&layers).filter(|_| known);
    let sp = surface(match kind {
        FloorKind::LowFloor | FloorKind::GroundFloor => "downward",
        _ => "upward",
    });
    let r = r_layers.zip(boundary).map(|(r, b)| {
        r + sp.rsi
            + match b {
                Boundary::Unheated => sp.rsi,
                _ => sp.rse,
            }
    });
    ReportFloor {
        kind,
        slab_id: side.slab.map(|(_, s)| s.id),
        roof_id: (kind == FloorKind::Roof)
            .then(|| side.level.roofs.first().map(|r| r.id))
            .flatten(),
        ceiling_id: ceiling.map(|d| d.id),
        level_id: side.level.id,
        room_id: side.room,
        other_room_id: other,
        boundary,
        area_mm2: area_mm2.round(),
        thermal_data_missing: r_layers.is_none(),
        layers,
        r_layers_m2k_w: r_layers.map(round2),
        r_m2k_w: r.map(round2),
        u_w_m2k: r.map(|r| round2(1.0 / r)),
    }
}

/// Planchers et toitures déperditifs du niveau `level` de `p`.
pub(crate) fn floors<'a>(p: &Project, level: &Level, lights: &'a [RoofLight]) -> Found<'a> {
    let mut out = Vec::new();
    let mut lit = Vec::new();
    let built = |l: &Level| footprint(&l.walls, &p.wall_types);
    let mut below: Vec<&Level> = p
        .levels
        .iter()
        .filter(|l| l.elevation < level.elevation && !l.walls.is_empty())
        .collect();
    below.sort_by(|a, b| b.elevation.total_cmp(&a.elevation));
    let mut above: Vec<&Level> = p
        .levels
        .iter()
        .filter(|l| l.elevation > level.elevation)
        .collect();
    above.sort_by(|a, b| a.elevation.total_cmp(&b.elevation));
    let grounded = below.is_empty()
        || matches!(
            level.kind,
            LevelKind::Cellar | LevelKind::Basement | LevelKind::GroundFloor
        );

    for room in level.rooms.iter().filter(|r| is_heated(p, level, r)) {
        // Vers le bas.
        // Part de la pièce sur chaque plancher, puis part sans plancher saisi.
        let mut bare: Region = room.polygon.clone();
        let mut parts: Vec<(Option<&Slab>, Region)> = Vec::new();
        for s in &level.slabs {
            let net = crate::slab_opening::net_polygon(level, s);
            parts.push((Some(s), intersection(&room.polygon, &net)));
            bare = difference(&bare, &s.polygon);
        }
        parts.push((None, bare));
        for (s, mut rest) in parts {
            let side = Side {
                level,
                room: room.id,
                slab: s.map(|s| (level, s)),
            };
            for l in &below {
                for r in l.rooms.iter().filter(|r| !is_heated(p, l, r)) {
                    let over = intersection(&rest, &r.polygon);
                    let b = Some(Boundary::Unheated);
                    for (d, part) in under_ceilings(l, &over) {
                        let a = area(&part);
                        if a >= MIN_AREA {
                            out.push(entry(p, FloorKind::LowFloor, &side, b, Some(r.id), d, a));
                        }
                    }
                }
                // Sans mur qui ferme le niveau inférieur, ses pièces comptent quand même.
                for r in &l.rooms {
                    rest = difference(&rest, &r.polygon);
                }
                rest = difference(&rest, &built(l));
            }
            let a = area(&rest);
            if a >= MIN_AREA {
                let (kind, b) = if grounded {
                    (FloorKind::GroundFloor, None)
                } else {
                    (FloorKind::LowFloor, Some(Boundary::Exterior))
                };
                out.push(entry(p, kind, &side, b, None, None, a));
            }
        }
        // Vers le haut.
        let mut rest: Region = room.polygon.clone();
        let mut up = |kind, side: &Side<'_>, b, other, region: &Region| {
            for (d, part) in under_ceilings(level, region) {
                let a = area(&part);
                if a >= MIN_AREA {
                    out.push(entry(p, kind, side, Some(b), other, d, a));
                }
            }
        };
        for l in &above {
            for s in &l.slabs {
                let side = Side {
                    level,
                    room: room.id,
                    slab: Some((l, s)),
                };
                let net = crate::slab_opening::net_polygon(l, s);
                let mut under = intersection(&rest, &net);
                for r in &l.rooms {
                    if !is_heated(p, l, r) {
                        let part = intersection(&under, &r.polygon);
                        let b = Boundary::Unheated;
                        up(FloorKind::UpperFloor, &side, b, Some(r.id), &part);
                    }
                }
                for r in &l.rooms {
                    under = difference(&under, &r.polygon);
                }
                let (kind, b) = if l.kind == LevelKind::Attic || !l.roofs.is_empty() {
                    (FloorKind::UpperFloor, Boundary::Unheated)
                } else {
                    (FloorKind::FlatRoof, Boundary::Exterior)
                };
                let bare = difference(&under, &walls_of(p, l));
                if area(&bare) >= MIN_AREA {
                    up(kind, &side, b, None, &bare);
                }
                rest = difference(&rest, &s.polygon);
            }
            // Pièces du dessus sans plancher saisi.
            for r in &l.rooms {
                if !is_heated(p, l, r) {
                    let side = Side {
                        level,
                        room: room.id,
                        slab: None,
                    };
                    let part = intersection(&rest, &r.polygon);
                    let b = Boundary::Unheated;
                    up(FloorKind::UpperFloor, &side, b, Some(r.id), &part);
                }
                rest = difference(&rest, &r.polygon);
            }
            if !l.rooms.is_empty() {
                rest = difference(&rest, &built(l));
            }
        }
        for x in lights.iter().filter(|x| x.elevation >= level.elevation) {
            let a = overlap_area(&rest, &x.footprint);
            if a > 0.0 {
                lit.push((x, room.id, a));
                rest = difference(&rest, &x.footprint);
            }
        }
        let side = Side {
            level,
            room: room.id,
            slab: None,
        };
        up(FloorKind::Roof, &side, Boundary::Exterior, None, &rest);
    }
    Found {
        floors: out,
        lights: lit,
    }
}
