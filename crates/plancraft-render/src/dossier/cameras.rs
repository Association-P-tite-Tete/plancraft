//! Cadrages automatiques de la brochure (S11.10/REQ-05) : une vue par pièce principale et par
//! façade principale, un éclaté et un plan par niveau, sans caméra à régler. Coordonnées en mm
//! dans le repère du projet.

use plancraft_commands::Workspace;
use plancraft_geom::label::signed_distance;
use plancraft_geom::{Point, WallFrame};
use plancraft_model::{
    Level, LevelKind, Opening, OpeningKind, Project, Room, Wall, WallCategory, WallSide,
};

use crate::dress::{centre, inside, outside};
use crate::realistic::{RealisticCamera, SunInput, TopInput};

/// Hauteur de l'œil dans une pièce et dehors, en mm.
const EYE: f64 = 1450.0;
const EYE_OUT: f64 = 1700.0;
/// Écart de l'œil aux murs et aux meubles hauts.
const CLEAR: f64 = 280.0;
/// Hauteur de coupe d'un plan meublé, et d'un niveau ouvert.
pub const CUT_PLAN: f64 = 1450.0;
pub const CUT_OPEN: f64 = 1800.0;
/// Marge autour de la maison sur un plan, en mm.
const PLAN_MARGIN: f64 = 180.0;
/// Le soleil reste du côté où il passe dans l'année, sous nos latitudes.
const SUN_AZIMUTH: [f64; 2] = [65.0, 295.0];

/// Cadrage : caméra et soleil.
#[derive(Debug, Clone)]
pub struct Shot {
    pub camera: RealisticCamera,
    pub sun: SunInput,
}

/// Meuble, équipement ou escalier posé au sol d'un niveau : contour, dessous et dessus
/// au-dessus du sol fini.
#[derive(Debug, Clone)]
pub struct Obstacle {
    pub ring: Vec<Point>,
    pub low: f64,
    pub high: f64,
}

/// Tout ce qui est posé dans un niveau.
pub fn obstacles(p: &Project, level: &Level) -> Vec<Obstacle> {
    let mut out = Vec::new();
    for o in &level.objects {
        out.push(Obstacle {
            ring: plancraft_commands::object::footprint(o).to_vec(),
            low: o.elevation,
            high: o.elevation + o.size[2],
        });
    }
    for c in &level.cabinets {
        out.push(Obstacle {
            ring: plancraft_commands::kitchen::footprint(c).to_vec(),
            low: c.elevation,
            high: c.elevation + c.height,
        });
    }
    for a in &level.appliances {
        out.push(Obstacle {
            ring: plancraft_commands::appliance::footprint(a).to_vec(),
            low: a.elevation,
            high: a.elevation + a.height,
        });
    }
    // Escaliers qui partent du niveau, et ceux du dessous qui y arrivent (trémie).
    for from in &p.levels {
        for s in &from.stairs {
            let here = from.id == level.id;
            if !here && s.to_level_id != level.id {
                continue;
            }
            if let Ok(c) = plancraft_commands::stair::compute(p, from, s) {
                out.push(Obstacle {
                    ring: c.layout.footprint,
                    low: 0.0,
                    high: if here { c.rise } else { 1000.0 },
                });
            }
        }
    }
    out
}

/// Coupe d'un segment par le contour `ring`.
fn crosses(a: Point, b: Point, ring: &[Point]) -> bool {
    let side = |p: Point, q: Point, r: Point| {
        (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
    };
    (0..ring.len()).any(|i| {
        let (c, d) = (ring[i], ring[(i + 1) % ring.len()]);
        side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0
    })
}

/// Angle de relèvement d'une direction du plan, en degrés, sens horaire depuis +Y.
fn bearing(d: Point) -> f64 {
    d[0].atan2(d[1]).to_degrees()
}

/// Soleil qui entre de biais par une ouverture tournée vers `n`, sans quitter sa course.
fn sun_on(p: &Project, n: Point, off: f64, altitude_deg: f64) -> SunInput {
    let az = bearing(n) - p.site.north_deg.unwrap_or(0.0);
    let gap = |a: f64| {
        let d = (a - az).rem_euclid(360.0);
        d.min(360.0 - d)
    };
    let azimuth_deg = [az - off, az + off]
        .into_iter()
        .map(|a| a.rem_euclid(360.0).clamp(SUN_AZIMUTH[0], SUN_AZIMUTH[1]))
        .min_by(|a, b| gap(*a).total_cmp(&gap(*b)))
        .unwrap_or(180.0);
    SunInput {
        azimuth_deg,
        altitude_deg,
    }
}

/// Ouverture qui donne sur une pièce.
pub struct Light<'a> {
    pub opening: &'a Opening,
    pub wall: &'a Wall,
    /// Milieu de l'ouverture, au nu du mur côté pièce.
    pub at: Point,
    /// Normale vers l'autre côté du mur.
    pub out: Point,
    /// Pièce de l'autre côté ; aucune : dehors.
    pub beyond: Option<&'a Room>,
}

/// Portes et fenêtres d'une pièce.
pub fn openings<'a>(p: &Project, level: &'a Level, room: &Room) -> Vec<Light<'a>> {
    let mut out = Vec::new();
    for w in &level.walls {
        let f = WallFrame::of(w, &p.wall_types);
        for o in &w.openings {
            let [s, e] = o.span();
            let t = (s + e) / 2.0;
            for side in [WallSide::Left, WallSide::Right] {
                let k = if side == WallSide::Left { 1.0 } else { -1.0 };
                let probe = f.at(t, f.face(side) + k * 150.0);
                if signed_distance(&room.polygon, probe) <= 0.0 {
                    continue;
                }
                let other = if side == WallSide::Left {
                    WallSide::Right
                } else {
                    WallSide::Left
                };
                let far = f.at(t, f.face(other) - k * 150.0);
                out.push(Light {
                    opening: o,
                    wall: w,
                    at: f.at(t, f.face(side)),
                    out: [-k * f.n[0], -k * f.n[1]],
                    beyond: level
                        .rooms
                        .iter()
                        .find(|r| signed_distance(&r.polygon, far) > 0.0),
                });
            }
        }
    }
    out
}

/// Vrai pour une ouverture vitrée qui donne dehors.
pub fn glazed(l: &Light<'_>) -> bool {
    l.beyond.is_none() && l.opening.kind.is_window()
}

/// Rectangle d'une pièce dans le sens de son plus long côté : largeur et longueur, si la pièce
/// est à peu près rectangulaire.
pub fn dimensions(room: &Room) -> Option<[f64; 2]> {
    let ring = room.polygon.first()?;
    let n = ring.len();
    let (a, b) = (0..n)
        .map(|i| (ring[i], ring[(i + 1) % n]))
        .max_by(|x, y| {
            let l = |s: &(Point, Point)| (s.1[0] - s.0[0]).hypot(s.1[1] - s.0[1]);
            l(x).total_cmp(&l(y))
        })?;
    let l = (b[0] - a[0]).hypot(b[1] - a[1]);
    let u = [(b[0] - a[0]) / l, (b[1] - a[1]) / l];
    let span = |d: Point| {
        let (lo, hi) = ring.iter().fold((f64::MAX, f64::MIN), |(lo, hi), q| {
            let v = q[0] * d[0] + q[1] * d[1];
            (lo.min(v), hi.max(v))
        });
        hi - lo
    };
    let (w, h) = (span(u), span([-u[1], u[0]]));
    let full = plancraft_geom::slabs::area(&room.polygon) / (w * h) > 0.93;
    full.then_some([w.min(h), w.max(h)])
}

/// Vue d'une pièce pour une image de proportion `aspect` (largeur sur hauteur).
pub fn room_shot(p: &Project, level: &Level, room: &Room, aspect: f64) -> Option<Shot> {
    let ring = room.polygon.first()?;
    let all: Vec<Obstacle> = obstacles(p, level)
        .into_iter()
        .filter(|o| {
            let c = middle(&o.ring);
            signed_distance(&room.polygon, c) > -100.0
        })
        .collect();
    let tall: Vec<&Obstacle> = all
        .iter()
        .filter(|o| o.low < EYE && o.high > EYE - 250.0)
        .collect();
    let lights = openings(p, level, room);
    let [x0, y0, x1, y1] = plancraft_geom::bbox(ring)?;
    let small = plancraft_geom::slabs::area(&room.polygon) < 9.0e6;
    let view: f64 = if small { 88.0 } else { 76.0 };
    // Grand angle dans le plus grand sens de l'image.
    let wide = (view.to_radians() / 2.0).tan();
    let (half_h, half_v) = if aspect >= 1.0 {
        (wide, wide / aspect)
    } else {
        (wide * aspect, wide)
    };

    // Points de la pièce à montrer, et positions possibles de l'œil.
    let step = ((x1 - x0).max(y1 - y0) / 16.0).max(120.0);
    let mut floor = Vec::new();
    let mut eyes = Vec::new();
    let mut y = y0 + step / 2.0;
    while y < y1 {
        let mut x = x0 + step / 2.0;
        while x < x1 {
            let q = [x, y];
            let d = signed_distance(&room.polygon, q);
            if d > 0.0 {
                floor.push(q);
                if d >= CLEAR && d <= CLEAR + 2.0 * step {
                    eyes.push(q);
                }
            }
            x += step;
        }
        y += step;
    }
    if eyes.is_empty() {
        eyes.extend(plancraft_commands::room_label::auto_point(&room.polygon));
    }
    eyes.retain(|e| {
        tall.iter().all(|o| {
            !inside(*e, &o.ring)
                && !(0..8).any(|k| {
                    let a = f64::from(k) * std::f64::consts::FRAC_PI_4;
                    inside([e[0] + 220.0 * a.cos(), e[1] + 220.0 * a.sin()], &o.ring)
                })
        })
    });
    let diagonal = (x1 - x0).hypot(y1 - y0).max(1.0);
    let mut best: Option<(f64, Point, Point)> = None;
    for e in &eyes {
        let sees =
            |q: Point| !crosses(*e, q, ring) && !tall.iter().any(|o| crosses(*e, q, &o.ring));
        let seen: Vec<Point> = floor.iter().copied().filter(|q| sees(*q)).collect();
        // Un meuble compte par sa taille au sol ; ce qui est au plafond ou très bas compte peu.
        let things: Vec<(Point, f64)> = all
            .iter()
            .filter(|o| o.low < 1200.0 && o.high > 60.0)
            .map(|o| {
                let c = middle(&o.ring);
                (c, plancraft_geom::signed_area(&o.ring).abs().sqrt())
            })
            .filter(|(c, _)| {
                // Le centre d'un meuble haut est derrière sa propre face.
                !crosses(*e, *c, ring)
            })
            .collect();
        let total: f64 = all
            .iter()
            .map(|o| plancraft_geom::signed_area(&o.ring).abs().sqrt())
            .sum::<f64>()
            .max(1.0);
        let windows: Vec<(Point, f64)> = lights
            .iter()
            .filter(|l| glazed(l))
            .map(|l| (l.at, l.opening.width * l.opening.height / 1.0e6))
            .collect();
        for k in 0..36 {
            let a = f64::from(k) * std::f64::consts::PI / 18.0;
            let d = [a.cos(), a.sin()];
            // Part du champ : plein au centre, nul hors de l'image.
            let frame = |q: Point, near: f64| {
                let v = [q[0] - e[0], q[1] - e[1]];
                let depth = v[0] * d[0] + v[1] * d[1];
                let side = (v[0] * d[1] - v[1] * d[0]).abs();
                if depth < near || side > depth * half_h {
                    0.0
                } else {
                    1.0 - 0.35 * side / (depth * half_h)
                }
            };
            let area = seen.iter().map(|q| frame(*q, 300.0)).sum::<f64>() / floor.len() as f64;
            let furniture = things
                .iter()
                .map(|(c, w)| w * frame(*c, 700.0))
                .sum::<f64>()
                / total;
            let window = windows
                .iter()
                .map(|(c, w)| w.min(2.5) * frame(*c, 900.0))
                .sum::<f64>()
                .min(3.0);
            // Un meuble haut collé à l'objectif cache la pièce.
            let blocked = tall
                .iter()
                .filter(|o| {
                    let v = [e[0] + d[0] * 900.0, e[1] + d[1] * 900.0];
                    inside(v, &o.ring) || crosses(*e, v, &o.ring)
                })
                .count() as f64;
            let depth = seen
                .iter()
                .filter(|q| frame(**q, 300.0) > 0.8)
                .map(|q| (q[0] - e[0]).hypot(q[1] - e[1]))
                .fold(0.0, f64::max)
                / diagonal;
            // De biais plutôt que face à un mur : deux murs donnent la profondeur.
            let slant = (2.0 * (a - wall_angle(ring))).sin().abs();
            let score = 1.1 * area + 1.5 * furniture + 0.22 * window + 0.5 * depth + 0.12 * slant
                - 0.8 * blocked;
            if best.is_none_or(|b| score > b.0) {
                best = Some((score, *e, d));
            }
        }
    }
    let (_, e, d) = best?;
    let floor_z = level.elevation;
    let drop = if small { 260.0 } else { 230.0 };
    let reach = 3000.0;
    // Lumière : la plus grande ouverture de la pièce.
    let light = lights
        .iter()
        .filter(|l| glazed(l))
        .max_by(|a, b| {
            let s = |l: &Light<'_>| l.opening.width * l.opening.height;
            s(a).total_cmp(&s(b))
        })
        .map_or([0.0, -1.0], |l| l.out);
    Some(Shot {
        camera: RealisticCamera::Eye {
            eye: [e[0], e[1], floor_z + EYE],
            target: [
                e[0] + d[0] * reach,
                e[1] + d[1] * reach,
                floor_z + EYE - drop,
            ],
            fov_deg: Some(2.0 * half_v.atan().to_degrees()),
        },
        sun: sun_on(p, light, 35.0, 33.0),
    })
}

/// Direction du plus long côté d'un contour.
fn wall_angle(ring: &[Point]) -> f64 {
    (0..ring.len())
        .map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            [b[0] - a[0], b[1] - a[1]]
        })
        .max_by(|a, b| a[0].hypot(a[1]).total_cmp(&b[0].hypot(b[1])))
        .map_or(0.0, |v| v[1].atan2(v[0]))
}

/// Centre d'un contour.
pub fn middle(ring: &[Point]) -> Point {
    let n = ring.len().max(1) as f64;
    let s = ring
        .iter()
        .fold([0.0, 0.0], |s, q| [s[0] + q[0], s[1] + q[1]]);
    [s[0] / n, s[1] / n]
}

/// Façade : direction vers laquelle elle est tournée, surface vitrée, porte d'entrée.
#[derive(Debug, Clone)]
pub struct Facade {
    pub normal: Point,
    pub glazing_mm2: f64,
    pub entrance: bool,
    /// Plus grande baie : largeur et hauteur.
    pub largest: Option<[f64; 2]>,
    /// Pièce derrière la plus grande baie.
    pub room: Option<String>,
}

/// Niveaux au-dessus du sol.
pub fn above_ground(l: &Level) -> bool {
    !matches!(l.kind, LevelKind::Cellar | LevelKind::Basement)
}

/// Façades de la maison, de la principale (porte d'entrée, puis surface vitrée) à la dernière.
pub fn facades(p: &Project) -> Vec<Facade> {
    let ground = p
        .levels
        .iter()
        .filter(|l| above_ground(l))
        .map(|l| l.elevation)
        .fold(f64::MAX, f64::min);
    let mut out: Vec<Facade> = Vec::new();
    for level in p.levels.iter().filter(|l| above_ground(l)) {
        let c = centre(level);
        for w in level
            .walls
            .iter()
            .filter(|w| w.category == WallCategory::Wall)
        {
            let f = WallFrame::of(w, &p.wall_types);
            let Some(side) = outside(level, &f, w, c) else {
                continue;
            };
            let k = if side == WallSide::Left { 1.0 } else { -1.0 };
            let n = [k * f.n[0], k * f.n[1]];
            // Murs tournés du même côté, à 40° près : même façade.
            let i = out
                .iter()
                .position(|x| x.normal[0] * n[0] + x.normal[1] * n[1] > 0.76)
                .unwrap_or_else(|| {
                    out.push(Facade {
                        normal: n,
                        glazing_mm2: 0.0,
                        entrance: false,
                        largest: None,
                        room: None,
                    });
                    out.len() - 1
                });
            let x = &mut out[i];
            for o in &w.openings {
                if o.kind.is_window() {
                    x.glazing_mm2 += o.width * o.height;
                    if x.largest.is_none_or(|b| o.width * o.height > b[0] * b[1]) {
                        x.largest = Some([o.width, o.height]);
                        let [s, e] = o.span();
                        let q = f.at((s + e) / 2.0, f.face(side) - k * (f.hi - f.lo + 150.0));
                        x.room = level
                            .rooms
                            .iter()
                            .find(|r| signed_distance(&r.polygon, q) > 0.0)
                            .map(|r| r.name.clone());
                    }
                } else if (level.elevation - ground).abs() < 10.0
                    && matches!(o.kind, OpeningKind::Swing | OpeningKind::DoubleSwing)
                {
                    x.entrance = true;
                }
            }
        }
    }
    out.sort_by(|a, b| {
        (b.entrance, b.glazing_mm2)
            .partial_cmp(&(a.entrance, a.glazing_mm2))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    out
}

/// Boîte de la maison au-dessus du sol : `[x0, y0, z0]`, `[x1, y1, z1]`.
fn house(p: &Project) -> Option<[[f64; 3]; 2]> {
    let mut lo = [f64::MAX; 3];
    let mut hi = [f64::MIN; 3];
    for l in p.levels.iter().filter(|l| above_ground(l)) {
        for w in &l.walls {
            for q in [w.start, w.end] {
                for i in 0..2 {
                    lo[i] = lo[i].min(q[i] - w.thickness / 2.0);
                    hi[i] = hi[i].max(q[i] + w.thickness / 2.0);
                }
            }
            lo[2] = lo[2].min(l.elevation);
            hi[2] = hi[2].max(l.elevation + w.height);
        }
    }
    if lo[0] > hi[0] {
        return None;
    }
    let roof = p.levels.iter().flat_map(|l| &l.roofs).map(|r| {
        let half = (hi[0] - lo[0]).min(hi[1] - lo[1]) / 2.0;
        half * r.pitch_deg.to_radians().tan() + r.thickness
    });
    let roof = roof.fold(0.0, f64::max);
    hi[2] += roof;
    Some([lo, hi])
}

/// Vue de trois quarts d'une façade depuis le jardin ou la rue.
pub fn facade_shot(p: &Project, facade: &Facade, aspect: f64) -> Option<Shot> {
    let [lo, hi] = house(p)?;
    let n = facade.normal;
    let turn = 30f64.to_radians();
    // De biais, du côté du soleil : la façade secondaire n'est pas à contre-jour.
    let north = p.site.north_deg.unwrap_or(0.0);
    let south = plancraft_geom::site::north_direction(north + 180.0);
    let rotated = |a: f64| {
        [
            n[0] * a.cos() - n[1] * a.sin(),
            n[0] * a.sin() + n[1] * a.cos(),
        ]
    };
    let d = [rotated(turn), rotated(-turn)].into_iter().max_by(|a, b| {
        let k = |v: &Point| v[0] * south[0] + v[1] * south[1];
        k(a).total_cmp(&k(b))
    })?;
    let c = [
        (lo[0] + hi[0]) / 2.0,
        (lo[1] + hi[1]) / 2.0,
        lo[2] + (hi[2] - lo[2]) * 0.46,
    ];
    let fov: f64 = if aspect < 1.0 { 46.0 } else { 40.0 };
    let half_v = (fov.to_radians() / 2.0).tan();
    let half_h = half_v * aspect;
    let mut distance = 5000.0;
    for _ in 0..200 {
        let e = [c[0] + d[0] * distance, c[1] + d[1] * distance];
        let fits = [lo[0], hi[0]].iter().all(|x| {
            [lo[1], hi[1]].iter().all(|y| {
                let v = [x - e[0], y - e[1]];
                let depth = -(v[0] * d[0] + v[1] * d[1]);
                let side = (v[0] * d[1] - v[1] * d[0]).abs();
                depth > 1000.0
                    && side / depth <= 0.84 * half_h
                    && (hi[2] - c[2]) / depth <= 0.86 * half_v
            })
        });
        if fits {
            break;
        }
        distance *= 1.03;
    }
    Some(Shot {
        camera: RealisticCamera::Eye {
            eye: [
                c[0] + d[0] * distance,
                c[1] + d[1] * distance,
                lo[2] + EYE_OUT,
            ],
            target: c,
            fov_deg: Some(fov),
        },
        sun: sun_on(p, d, 28.0, 38.0),
    })
}

/// Emprise d'un niveau, murs compris.
pub fn extent(level: &Level) -> Option<[f64; 4]> {
    let pts: Vec<Point> = level
        .walls
        .iter()
        .flat_map(|w| {
            let t = w.thickness / 2.0;
            [w.start, w.end]
                .into_iter()
                .flat_map(move |q| [[q[0] - t, q[1] - t], [q[0] + t, q[1] + t]])
        })
        .collect();
    plancraft_geom::bbox(&pts)
}

/// Plan meublé : vue de dessus, et rectangle du projet que l'image couvre `[x0, y0, x1, y1]`.
pub fn plan_shot(p: &Project, level: &Level) -> Option<(Shot, [f64; 4])> {
    let b = extent(level)?;
    let r = [
        b[0] - PLAN_MARGIN,
        b[1] - PLAN_MARGIN,
        b[2] + PLAN_MARGIN,
        b[3] + PLAN_MARGIN,
    ];
    let shot = Shot {
        camera: RealisticCamera::Top {
            top: TopInput {
                center: [(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0],
                width_mm: r[2] - r[0],
            },
        },
        // Lumière du haut à gauche de la feuille, comme sur un dessin.
        sun: SunInput {
            azimuth_deg: (315.0 - p.site.north_deg.unwrap_or(0.0)).rem_euclid(360.0),
            altitude_deg: 52.0,
        },
    };
    Some((shot, r))
}

/// Niveau ouvert, vu de trois quarts depuis la façade principale.
pub fn open_shot(p: &Project, level: &Level, aspect: f64) -> Option<Shot> {
    let b = extent(level)?;
    let n = facades(p).first().map_or([0.0, -1.0], |f| f.normal);
    let a = 24f64.to_radians();
    let d = [
        n[0] * a.cos() - n[1] * a.sin(),
        n[0] * a.sin() + n[1] * a.cos(),
    ];
    let c = [
        (b[0] + b[2]) / 2.0,
        (b[1] + b[3]) / 2.0,
        level.elevation + 500.0,
    ];
    let half = (b[2] - b[0]).hypot(b[3] - b[1]) / 2.0;
    let fov: f64 = 26.0;
    let half_v = (fov.to_radians() / 2.0).tan();
    let distance = half * 1.12 / (half_v * aspect).min(half_v * 1.25);
    let up = 46f64.to_radians();
    Some(Shot {
        camera: RealisticCamera::Eye {
            eye: [
                c[0] + d[0] * distance * up.cos(),
                c[1] + d[1] * distance * up.cos(),
                c[2] + distance * up.sin(),
            ],
            target: c,
            fov_deg: Some(fov),
        },
        sun: sun_on(p, d, 60.0, 50.0),
    })
}

/// Vue 3D enregistrée ou ouverte `view_id`.
pub fn known_view(ws: &Workspace, doc: &str, view_id: &str) -> bool {
    plancraft_commands::view3d::view3d(ws, doc, view_id).is_ok()
}
