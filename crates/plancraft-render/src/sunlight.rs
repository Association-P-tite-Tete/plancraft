//! Lumière du soleil dans la vue 3D (S06.8/REQ-03, REQ-06).
//!
//! Sans position ni instant réglés (`site.location`, `site.sun`), la vue 3D garde sa lumière
//! fixe ([`crate::view3d::sun`]). Sinon la lumière directionnelle vient du soleil à cet instant,
//! nord du projet compris, et la carte d'ombre s'élargit quand le soleil est bas pour garder
//! les ombres longues. Soleil sous l'horizon : éclairage de nuit, ambiant seul et sans ombres.

use plancraft_commands::sun::{position_at, site_sun};
use plancraft_commands::view3d::View3d;
use plancraft_geom::sun::{direction, SunPosition};
use plancraft_geom::view3d::{self as v3, Camera3, P3};
use plancraft_model::Project;

use crate::gpu3d::{Frame3d, SHADOW_SIZE};
use crate::model3d::Scene3d;
use crate::view3d::{sun, AMBIENT, DIFFUSE};

/// Lumière ambiante de nuit (REQ-06).
pub const NIGHT_AMBIENT: f32 = 0.22;
/// Éclairage d'appoint d'une vue prise dans une pièce, où le soleil n'entre que par les baies :
/// part de ce qui manque à une face pour être en pleine lumière.
pub const INTERIOR: f32 = 0.75;
/// Distance sur laquelle cet éclairage baisse au-delà des murs, en mm.
pub const FADE: f64 = 1000.0;
/// Élargissement maximal de la carte d'ombre pour un soleil bas.
const MAX_REACH: f64 = 4.0;

/// Lumière d'une image 3D.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Light {
    /// Direction vers la lumière (unitaire).
    pub dir: P3,
    /// Part de la lumière ambiante.
    pub ambient: f32,
    /// Part de la lumière directionnelle (0 la nuit).
    pub diffuse: f32,
    /// Demi-côté de la carte d'ombre, en rayons de la scène.
    pub reach: f64,
}

impl Default for Light {
    fn default() -> Self {
        Self {
            dir: sun(),
            ambient: AMBIENT,
            diffuse: DIFFUSE,
            reach: 1.2,
        }
    }
}

impl Light {
    /// Lumière du projet : soleil réglé par `sun.set`, sinon lumière fixe.
    pub fn of(p: &Project) -> Self {
        Self::at(p, site_sun(&p.site))
    }

    /// Lumière de la vue : instant en aperçu (S24.24/REQ-06), sinon soleil du projet.
    pub fn shown(p: &Project, view: &View3d) -> Self {
        let preview = view.sun_preview.as_deref().zip(p.site.location.as_ref());
        match preview.and_then(|(t, l)| position_at(l, t)) {
            Some(pos) => Self::at(p, Some(pos)),
            None => Self::of(p),
        }
    }

    fn at(p: &Project, pos: Option<SunPosition>) -> Self {
        let Some(pos) = pos else {
            return Self::default();
        };
        let d = direction(pos, p.site.north_deg.unwrap_or(0.0));
        if pos.elevation_deg <= 0.0 {
            return Self {
                dir: [d[0], d[1], d[2].max(0.05)],
                ambient: NIGHT_AMBIENT,
                diffuse: 0.0,
                reach: 1.2,
            };
        }
        // Ombre d'une hauteur h longue de h / tan(hauteur du soleil) : carte d'ombre élargie.
        let tan = pos.elevation_deg.to_radians().tan().max(1e-3);
        Self {
            dir: v3::normalize(d),
            ambient: AMBIENT,
            diffuse: DIFFUSE,
            reach: (1.2 + 0.5 / tan).min(MAX_REACH),
        }
    }

    /// Nuit : pas de lumière directionnelle.
    pub fn is_night(&self) -> bool {
        self.diffuse == 0.0
    }
}

/// Part de l'éclairage d'appoint pour cette caméra : 1 dans une pièce d'un niveau montré, entre
/// son sol et le niveau du dessus, et dans l'épaisseur de ses murs (seuil d'une porte) ; puis il
/// baisse jusqu'à 0 sur [`FADE`], sans saut d'image quand on sort en marchant.
pub fn indoors(p: &Project, view: &View3d, cam: &Camera3) -> f64 {
    let [x, y, z] = cam.position;
    let at = [x, y];
    p.levels
        .iter()
        .filter(|l| view.shows(l.id) && z > l.elevation && z < l.elevation + l.storey_height)
        .map(|l| {
            let away = |room: &plancraft_model::Room| {
                if plancraft_geom::ceiling::contains(&room.polygon, at) {
                    return 0.0;
                }
                let sides = |ring: &Vec<[f64; 2]>| {
                    let next = ring.iter().cycle().skip(1).copied();
                    ring.iter().copied().zip(next).collect::<Vec<_>>()
                };
                let sides = room.polygon.iter().flat_map(sides);
                sides
                    .map(|(a, b)| plancraft_geom::wall_edit::segment_distance(at, a, b))
                    .fold(f64::INFINITY, f64::min)
            };
            let away = l.rooms.iter().map(away);
            let away = away.fold(f64::INFINITY, f64::min);
            let wall = l.walls.iter().map(|w| w.thickness).fold(0.0, f64::max);
            (1.0 - (away - wall) / FADE).clamp(0.0, 1.0)
        })
        .fold(0.0, f64::max)
}

/// Uniformes d'une image : caméra, lumière `light` et carte d'ombre cadrée sur le bâtiment.
pub fn frame_lit(
    scene: &Scene3d,
    cam: &Camera3,
    viewport: [u32; 2],
    shadows: bool,
    light: &Light,
) -> Frame3d {
    let (c, r) = (scene.center, scene.radius);
    let d = v3::length(v3::sub(cam.position, c));
    let near = (0.1 * (d - 1.5 * r)).max(30.0);
    let far = d + 2.0 * r + 4.0 * r.max(20_000.0);
    let aspect = f64::from(viewport[0].max(1)) / f64::from(viewport[1].max(1));
    let l = light.dir;
    let box_r = light.reach * r;
    // Carte élargie : la lumière recule d'autant pour couvrir les ombres longues.
    let extra = 2.0 * (box_r - 1.2 * r).max(0.0);
    let eye = v3::add(c, v3::scale(l, 2.0 * r + extra));
    let light_m = v3::mul(
        &v3::orthographic(-box_r, box_r, -box_r, box_r, 0.5 * r, 3.5 * r + extra),
        &v3::look_at(eye, c),
    );
    let rel = v3::sub(cam.position, c);
    let shadows = shadows && !light.is_night();
    Frame3d {
        view_proj: v3::to_gpu(&cam.view_proj(aspect, near, far), c),
        light_view_proj: v3::to_gpu(&light_m, c),
        camera_pos: [rel[0] as f32, rel[1] as f32, rel[2] as f32, 1.0],
        light_dir: [l[0] as f32, l[1] as f32, l[2] as f32, light.ambient],
        params: [
            if shadows { 1.0 } else { 0.0 },
            1.0 / SHADOW_SIZE as f32,
            light.diffuse,
            0.0005,
        ],
        cut: [0.0; 4],
    }
}
