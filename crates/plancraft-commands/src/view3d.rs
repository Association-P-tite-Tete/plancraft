//! Vue 3D : état d'affichage et caméra (S06.2).
//!
//! État de session, comme la vue plan : il n'entre ni dans le fichier ni dans l'historique. Chaque
//! document ouvert reçoit une vue 3D `3d`. Commandes : `view.3d.set_camera` (position et point
//! visé), `view.3d.mode` (orbite ou visite, hauteur d'œil, niveaux visibles), `view.3d.orbit`
//! (rotation autour du point visé, recul), `view.3d.walk` (marche à hauteur d'œil sans traverser
//! les murs) et `view.3d.get`. Le rendu et la sélection sont dans `plancraft-render`.
//!
//! Repère : millimètres du projet, z altitude absolue (INV-8).

use std::collections::BTreeMap;

use plancraft_geom::view3d::{Camera3, WALK_RADIUS};
use plancraft_geom::Point;
use plancraft_model::{Project, ProjectId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::project::Workspace;
use crate::view::{view_not_found, ViewOutput};
use crate::{codes, CommandError, CommandInfo, Example, Query, Registry, Session};

/// Identifiant de la vue 3D créée avec chaque document.
pub const DEFAULT_VIEW_3D: &str = "3d";
/// Angle de champ vertical par défaut, en degrés.
pub const DEFAULT_FOV_DEG: f64 = 50.0;
/// Hauteur d'œil par défaut de la visite, en mm au-dessus du plancher.
pub const DEFAULT_EYE_HEIGHT: f64 = 1600.0;
/// Entrée en visite : le regard est gardé si son dégagement atteint cette part du meilleur.
const WALK_KEEP: f64 = 0.6;
/// Écart au centre de l'image des deux autres directions regardées, en degrés.
const WALK_GLANCE_DEG: f64 = 20.0;
/// Direction de la caméra automatique : azimut depuis le point visé (degrés, sens trigonométrique
/// depuis l'est : sud-ouest) et élévation.
const AUTO_AZIMUTH_DEG: f64 = 235.0;
const AUTO_ELEVATION_DEG: f64 = 30.0;

/// Mode de navigation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Mode3d {
    /// Rotation autour du point visé (REQ-03).
    #[default]
    Orbit,
    /// Visite à hauteur d'œil (REQ-04, REQ-05).
    Walk,
}

/// Caméra posée : position et point visé, en mm.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CameraPose {
    pub position: [f64; 3],
    pub target: [f64; 3],
}

/// État d'une vue 3D.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct View3d {
    pub mode: Mode3d,
    /// Caméra posée ; absente : cadrage automatique de tout le projet visible, vu du sud-ouest.
    pub camera: Option<CameraPose>,
    /// Angle de champ vertical, en degrés.
    pub fov_deg: f64,
    /// Hauteur d'œil de la visite, en mm au-dessus du plancher.
    pub eye_height: f64,
    /// Niveaux affichés ; absent : tous (REQ-08).
    pub visible_levels: Option<Vec<ProjectId>>,
    /// Toitures, lucarnes et fenêtres de toit dessinées (S24.24/REQ-02).
    #[serde(default = "yes")]
    pub show_roof: bool,
    /// Altitude au-dessus de laquelle rien n'est dessiné, en mm ; absente : pas de coupe
    /// (S24.24/REQ-04).
    #[serde(default)]
    pub cut_height_mm: Option<f64>,
    /// Ombres portées dessinées.
    #[serde(default = "yes")]
    pub shadows: bool,
    /// Instant du soleil montré à la place de celui du projet, pendant que le curseur glisse
    /// (S24.24/REQ-06) : rien n'est écrit dans le projet.
    #[serde(default)]
    pub sun_preview: Option<String>,
    /// Caméra d'avant la visite, reprise en la quittant ; `None` hors visite.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before_walk: Option<Option<CameraPose>>,
}

fn yes() -> bool {
    true
}

impl Default for View3d {
    fn default() -> Self {
        Self {
            mode: Mode3d::Orbit,
            camera: None,
            fov_deg: DEFAULT_FOV_DEG,
            eye_height: DEFAULT_EYE_HEIGHT,
            visible_levels: None,
            show_roof: true,
            cut_height_mm: None,
            shadows: true,
            sun_preview: None,
            before_walk: None,
        }
    }
}

impl View3d {
    /// Le niveau est affiché.
    pub fn shows(&self, level: ProjectId) -> bool {
        self.visible_levels
            .as_ref()
            .is_none_or(|v| v.contains(&level))
    }

    /// Caméra effective : la caméra posée, sinon le cadrage automatique de tout le projet. Elle
    /// ne bouge pas quand on masque des niveaux (S24.24).
    pub fn camera(&self, p: &Project) -> Camera3 {
        match self.camera {
            Some(c) => Camera3 {
                position: c.position,
                target: c.target,
                fov_deg: self.fov_deg,
            },
            None => auto_camera(p, self, extent(p, &Self::default())),
        }
    }
}

/// Altitudes du projet entier, faîtages compris (S24.24/REQ-04).
fn height_range(p: &Project) -> [f64; 2] {
    let [lo, hi] = extent(p, &View3d::default()).map_or([0.0, 2700.0], |[lo, hi]| [lo[2], hi[2]]);
    let ridge = plancraft_geom::elevation::roof_heights(p)
        .iter()
        .fold(hi, |z, (_, ridge)| z.max(*ridge));
    // Au pas du curseur : le haut de la course laisse voir le faîtage.
    [lo, (ridge / 50.0).ceil() * 50.0]
}

/// Vues créées avec chaque document : une vue 3D `3d`.
pub fn default_views() -> BTreeMap<String, View3d> {
    BTreeMap::from([(DEFAULT_VIEW_3D.to_owned(), View3d::default())])
}

/// Emprise 3D `[[xmin, ymin, zmin], [xmax, ymax, zmax]]` des niveaux affichés : murs et
/// planchers ; `None` sans objet.
pub fn extent(p: &Project, view: &View3d) -> Option<[[f64; 3]; 2]> {
    let mut pts: Vec<[f64; 2]> = Vec::new();
    let (mut z0, mut z1) = (f64::INFINITY, f64::NEG_INFINITY);
    for l in p.levels.iter().filter(|l| view.shows(l.id)) {
        let before = pts.len();
        for w in &l.walls {
            pts.extend(plancraft_geom::wall_rectangle_typed(w, &p.wall_types));
            z1 = z1.max(l.elevation + w.height);
        }
        for s in &l.slabs {
            pts.extend(s.polygon.iter().flatten());
        }
        if pts.len() > before {
            z0 = z0.min(l.elevation - l.floor_thickness);
            z1 = z1.max(l.elevation);
        }
    }
    let b = plancraft_geom::bbox(pts.iter())?;
    Some([[b[0], b[1], z0], [b[2], b[3], z1]])
}

/// Caméra qui cadre `bbox` (par défaut tout le projet visible) vue du sud-ouest, en surplomb.
pub fn auto_camera(p: &Project, view: &View3d, bbox: Option<[[f64; 3]; 2]>) -> Camera3 {
    let [lo, hi] = bbox.or_else(|| extent(p, view)).unwrap_or([
        [
            crate::view::EMPTY_EXTENT[0],
            crate::view::EMPTY_EXTENT[1],
            0.0,
        ],
        [
            crate::view::EMPTY_EXTENT[2],
            crate::view::EMPTY_EXTENT[3],
            2700.0,
        ],
    ]);
    let c = [
        (lo[0] + hi[0]) / 2.0,
        (lo[1] + hi[1]) / 2.0,
        (lo[2] + hi[2]) / 2.0,
    ];
    let r = plancraft_geom::view3d::length(plancraft_geom::view3d::sub(hi, lo)).max(1000.0) / 2.0;
    // La sphère englobante tient dans le champ vertical, avec une petite marge.
    let d = 1.05 * r / (view.fov_deg.to_radians() / 2.0).sin();
    let (az, el) = (
        AUTO_AZIMUTH_DEG.to_radians(),
        AUTO_ELEVATION_DEG.to_radians(),
    );
    Camera3 {
        position: [
            c[0] + d * el.cos() * az.cos(),
            c[1] + d * el.cos() * az.sin(),
            c[2] + d * el.sin(),
        ],
        target: c,
        fov_deg: view.fov_deg,
    }
}

/// Niveau sous la caméra de visite : le plus haut dont le plancher est sous l'œil.
fn floor_level(p: &Project, view: &View3d, eye_z: f64) -> Option<ProjectId> {
    let feet = eye_z - view.eye_height;
    p.levels
        .iter()
        .filter(|l| l.elevation <= feet + 1.0)
        .max_by(|a, b| a.elevation.total_cmp(&b.elevation))
        .or_else(|| {
            p.levels
                .iter()
                .min_by(|a, b| a.elevation.total_cmp(&b.elevation))
        })
        .map(|l| l.id)
}

/// Niveau de départ de la visite : le niveau affiché le plus proche de l'altitude 0.
fn walk_start_level<'a>(p: &'a Project, view: &View3d) -> Option<&'a plancraft_model::Level> {
    p.levels
        .iter()
        .filter(|l| view.shows(l.id))
        .min_by(|a, b| a.elevation.abs().total_cmp(&b.elevation.abs()))
        .or_else(|| p.levels.first())
}

/// Caméra mise à hauteur d'œil au-dessus du plancher `floor`, regard horizontal gardé.
fn at_eye(cam: Camera3, floor: f64, eye_height: f64, xy: [f64; 2]) -> CameraPose {
    let h = cam.heading();
    let z = floor + eye_height;
    let dz = cam.target[2] - cam.position[2];
    let flat = (cam.target[0] - cam.position[0]).hypot(cam.target[1] - cam.position[1]);
    // Regard gardé à pente modérée, à 1 m devant l'œil.
    let slope = if flat > 1e-9 {
        (dz / flat).clamp(-0.5, 0.5)
    } else {
        0.0
    };
    CameraPose {
        position: [xy[0], xy[1], z],
        target: [
            xy[0] + 1000.0 * h[0],
            xy[1] + 1000.0 * h[1],
            z + 1000.0 * slope,
        ],
    }
}

/// Départ de la visite sur le niveau `l` (S24.24/REQ-05) : la plus grande pièce. Le point visé
/// est gardé s'il y est déjà, le regard aussi s'il est assez dégagé ([`WALK_KEEP`]) ; sinon le
/// milieu de la pièce, tourné du côté le plus ouvert. `None` : aucune pièce où se tenir.
fn walk_start(p: &Project, l: &plancraft_model::Level, cam: &Camera3) -> Option<([f64; 2], Point)> {
    let largest = l.rooms.iter().max_by(|a, b| {
        let area = |r: &plancraft_model::Room| plancraft_geom::slabs::area(&r.polygon);
        area(a).total_cmp(&area(b))
    })?;
    let obstacles = plancraft_geom::view3d::walk_obstacles(l, &p.wall_types);
    let stands = |q: &[f64; 2]| {
        plancraft_geom::label::signed_distance(&largest.polygon, *q) > 0.0
            && !plancraft_geom::view3d::collides(&obstacles, *q, WALK_RADIUS)
    };
    let at = Some([cam.target[0], cam.target[1]])
        .filter(stands)
        .or_else(|| crate::room_label::auto_point(&largest.polygon).filter(stands))?;
    // Le regard s'arrête aux limites de la pièce : une porte ouverte n'attire pas l'œil.
    let bounds = [largest.polygon.clone()];
    let turned = |degrees: f64| {
        let a = cam.heading()[1].atan2(cam.heading()[0]) + degrees.to_radians();
        [a.cos(), a.sin()]
    };
    // Dégagement moyen au centre et de chaque côté de l'image.
    let open = |degrees: f64| -> f64 {
        [-WALK_GLANCE_DEG, 0.0, WALK_GLANCE_DEG]
            .iter()
            .map(|g| plancraft_geom::view3d::free_ahead(&bounds, at, turned(degrees + g)))
            .sum()
    };
    let best =
        (0..24)
            .map(|i| f64::from(i) * 15.0)
            .reduce(|a, b| if open(b) > open(a) + 1.0 { b } else { a })?;
    let kept = open(0.0) >= WALK_KEEP * open(best);
    Some((at, turned(if kept { 0.0 } else { best })))
}

pub(crate) fn view3d_mut<'a>(
    ws: &'a mut Workspace,
    doc: &str,
    view: &str,
) -> Result<&'a mut View3d, CommandError> {
    ws.doc_mut(doc)?
        .views_3d
        .get_mut(view)
        .ok_or_else(|| view_not_found(view))
}

/// Vue 3D `view` du document `doc`.
pub fn view3d<'a>(ws: &'a Workspace, doc: &str, view: &str) -> Result<&'a View3d, CommandError> {
    ws.doc(doc)?
        .views_3d
        .get(view)
        .ok_or_else(|| view_not_found(view))
}

fn default_view() -> String {
    DEFAULT_VIEW_3D.into()
}

// --- view.3d.set_camera -----------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetCameraInput {
    /// Document visé.
    pub doc: String,
    /// Vue 3D visée (`3d` : vue créée avec le document).
    #[serde(default = "default_view")]
    pub view_id: String,
    /// Position de la caméra `[x, y, z]` en mm (z : altitude absolue).
    pub position: [f64; 3],
    /// Point visé `[x, y, z]` en mm.
    pub target: [f64; 3],
    /// Angle de champ vertical en degrés.
    #[serde(default)]
    #[schemars(range(min = 10.0, max = 120.0))]
    pub fov_deg: Option<f64>,
}

pub struct View3dSetCamera;
impl CommandInfo for View3dSetCamera {
    type Input = SetCameraInput;
    type Output = ViewOutput;
    const NAME: &'static str = "view.3d.set_camera";
    const SUMMARY_KEY: &'static str = "view-3d-set-camera-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "view_not_found", "invalid_input"];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "view_id": "3d", "position": [-6000, -8000, 5000], "target": [4000, 3000, 1200]}"#,
        output: r#"{"view_id": "3d"}"#,
    }];
}
impl Session<Workspace> for View3dSetCamera {
    fn run(&self, input: SetCameraInput, ws: &mut Workspace) -> Result<ViewOutput, CommandError> {
        let d = plancraft_geom::view3d::sub(input.target, input.position);
        if plancraft_geom::view3d::length(d) < 1.0 {
            return Err(CommandError::new(codes::INVALID_INPUT)
                .param("command", Self::NAME)
                .param("field", "/target")
                .at("/target"));
        }
        let v = view3d_mut(ws, &input.doc, &input.view_id)?;
        v.camera = Some(CameraPose {
            position: input.position,
            target: input.target,
        });
        if let Some(f) = input.fov_deg {
            v.fov_deg = f.clamp(10.0, 120.0);
        }
        Ok(ViewOutput {
            view_id: input.view_id,
        })
    }
}

// --- view.3d.mode -----------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ModeInput {
    /// Document visé.
    pub doc: String,
    /// Vue 3D visée.
    #[serde(default = "default_view")]
    pub view_id: String,
    /// `orbit` (rotation autour du point visé) ou `walk` (visite à hauteur d'œil).
    #[serde(default)]
    pub mode: Option<Mode3d>,
    /// Hauteur d'œil de la visite, en mm au-dessus du plancher.
    #[serde(default)]
    #[schemars(range(min = 300.0, max = 3000.0))]
    pub eye_height: Option<f64>,
    /// Niveaux affichés ; `null` : tous.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::template::present"
    )]
    #[schemars(with = "Option<Vec<ProjectId>>")]
    pub visible_levels: Option<Option<Vec<ProjectId>>>,
    /// Dessiner les toitures, lucarnes et fenêtres de toit.
    #[serde(default)]
    pub show_roof: Option<bool>,
    /// Altitude de coupe, en mm : ce qui la dépasse n'est pas dessiné ; `null` : pas de coupe.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::template::present"
    )]
    #[schemars(with = "Option<f64>")]
    pub cut_height_mm: Option<Option<f64>>,
    /// Dessiner les ombres portées.
    #[serde(default)]
    pub shadows: Option<bool>,
    /// Aperçu du soleil à cet instant (heure locale `AAAA-MM-JJTHH:MM`), sans l'enregistrer ;
    /// `null` : soleil du projet (`sun.set`).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::template::present"
    )]
    #[schemars(with = "Option<String>")]
    pub sun_preview: Option<Option<String>>,
}

pub struct View3dMode;
impl CommandInfo for View3dMode {
    type Input = ModeInput;
    type Output = ViewOutput;
    const NAME: &'static str = "view.3d.mode";
    const SUMMARY_KEY: &'static str = "view-3d-mode-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "view_not_found",
        "level_not_found",
        "invalid_input",
        "location_missing",
    ];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "show_roof": false, "cut_height_mm": 4000}"#,
        output: r#"{"view_id": "3d"}"#,
    }];
}
impl Session<Workspace> for View3dMode {
    fn run(&self, input: ModeInput, ws: &mut Workspace) -> Result<ViewOutput, CommandError> {
        let p = ws.doc(&input.doc)?.project.clone();
        if let Some(Some(ids)) = &input.visible_levels {
            for (i, id) in ids.iter().enumerate() {
                if !p.levels.iter().any(|l| l.id == *id) {
                    return Err(CommandError::new("level_not_found")
                        .param("level_id", id.to_string())
                        .at(format!("/visible_levels/{i}")));
                }
            }
        }
        // Instant refusé avant tout changement, comme par `sun.set`.
        let sun_preview = match input.sun_preview {
            Some(Some(t)) => Some(Some(crate::sun::local_instant(
                &p.site,
                &t,
                Self::NAME,
                "/sun_preview",
            )?)),
            other => other,
        };
        let v = view3d_mut(ws, &input.doc, &input.view_id)?;
        if let Some(levels) = input.visible_levels {
            v.visible_levels = levels;
        }
        if let Some(show) = input.show_roof {
            v.show_roof = show;
        }
        if let Some(cut) = input.cut_height_mm {
            v.cut_height_mm = cut;
        }
        if let Some(shadows) = input.shadows {
            v.shadows = shadows;
        }
        if let Some(t) = sun_preview {
            v.sun_preview = t;
        }
        if let Some(h) = input.eye_height {
            v.eye_height = h.clamp(300.0, 3000.0);
        }
        let was = v.mode;
        if let Some(m) = input.mode {
            v.mode = m;
            if m == Mode3d::Walk && was != m {
                v.before_walk = Some(v.camera);
            } else if m == Mode3d::Orbit {
                if let Some(camera) = v.before_walk.take() {
                    v.camera = camera;
                }
            }
        }
        if v.mode == Mode3d::Walk {
            let cam = v.camera(&p);
            let pose = if was == Mode3d::Walk {
                // Déjà en visite : même plancher, nouvelle hauteur d'œil.
                let old_eye = v.camera.map_or(cam.position[2], |c| c.position[2]);
                let floor = floor_level(&p, v, old_eye)
                    .and_then(|id| p.levels.iter().find(|l| l.id == id))
                    .map_or(0.0, |l| l.elevation);
                at_eye(cam, floor, v.eye_height, [cam.position[0], cam.position[1]])
            } else {
                // Entrée en visite, sur le niveau affiché le plus proche du sol : dans sa plus
                // grande pièce, à défaut au point visé.
                let level = walk_start_level(&p, v);
                let floor = level.map_or(0.0, |l| l.elevation);
                let target = [cam.target[0], cam.target[1]];
                let (at, look) = level
                    .and_then(|l| walk_start(&p, l, &cam))
                    .unwrap_or((target, cam.heading()));
                let z = floor + v.eye_height;
                CameraPose {
                    position: [at[0], at[1], z],
                    target: [at[0] + 1000.0 * look[0], at[1] + 1000.0 * look[1], z],
                }
            };
            v.camera = Some(pose);
        }
        Ok(ViewOutput {
            view_id: input.view_id,
        })
    }
}

// --- view.3d.orbit ----------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OrbitInput {
    /// Document visé.
    pub doc: String,
    /// Vue 3D visée.
    #[serde(default = "default_view")]
    pub view_id: String,
    /// Rotation autour de la verticale du point visé, en degrés (positif : sens trigonométrique
    /// vu de dessus).
    #[serde(default)]
    pub yaw_deg: f64,
    /// Rotation en élévation, en degrés (positif : la caméra monte), bornée à ±85°.
    #[serde(default)]
    pub pitch_deg: f64,
    /// Facteur de distance au point visé (0,5 : deux fois plus près).
    #[serde(default)]
    #[schemars(range(min = 0.01, max = 100.0))]
    pub zoom: Option<f64>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CameraOutput {
    pub view_id: String,
    pub position: [f64; 3],
    pub target: [f64; 3],
}

pub struct View3dOrbit;
impl CommandInfo for View3dOrbit {
    type Input = OrbitInput;
    type Output = CameraOutput;
    const NAME: &'static str = "view.3d.orbit";
    const SUMMARY_KEY: &'static str = "view-3d-orbit-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "view_not_found"];
}
impl Session<Workspace> for View3dOrbit {
    fn run(&self, input: OrbitInput, ws: &mut Workspace) -> Result<CameraOutput, CommandError> {
        let p = ws.doc(&input.doc)?.project.clone();
        let v = view3d_mut(ws, &input.doc, &input.view_id)?;
        let mut cam = v.camera(&p).orbit(input.yaw_deg, input.pitch_deg);
        if let Some(z) = input.zoom {
            cam = cam.dolly(z.clamp(0.01, 100.0));
        }
        v.camera = Some(CameraPose {
            position: cam.position,
            target: cam.target,
        });
        Ok(CameraOutput {
            view_id: input.view_id,
            position: cam.position,
            target: cam.target,
        })
    }
}

// --- view.3d.walk -----------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WalkInput {
    /// Document visé.
    pub doc: String,
    /// Vue 3D visée.
    #[serde(default = "default_view")]
    pub view_id: String,
    /// Pas en avant (négatif : en arrière), en mm, dans la direction du regard.
    #[serde(default)]
    pub forward: f64,
    /// Pas de côté vers la droite (négatif : vers la gauche), en mm.
    #[serde(default)]
    pub right: f64,
    /// Rotation du regard en degrés (positif : vers la gauche), appliquée avant le pas.
    #[serde(default)]
    pub turn_deg: f64,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct WalkOutput {
    pub view_id: String,
    pub position: [f64; 3],
    pub target: [f64; 3],
    /// Un mur a arrêté ou dévié la marche (REQ-05).
    pub blocked: bool,
}

pub struct View3dWalk;
impl CommandInfo for View3dWalk {
    type Input = WalkInput;
    type Output = WalkOutput;
    const NAME: &'static str = "view.3d.walk";
    const SUMMARY_KEY: &'static str = "view-3d-walk-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "view_not_found"];
}
impl Session<Workspace> for View3dWalk {
    fn run(&self, input: WalkInput, ws: &mut Workspace) -> Result<WalkOutput, CommandError> {
        let p = ws.doc(&input.doc)?.project.clone();
        let v = view3d_mut(ws, &input.doc, &input.view_id)?;
        let mut cam = v.camera(&p);
        // Rotation du regard autour de l'œil.
        if input.turn_deg != 0.0 {
            let a = input.turn_deg.to_radians();
            let d = plancraft_geom::view3d::sub(cam.target, cam.position);
            let r = [
                d[0] * a.cos() - d[1] * a.sin(),
                d[0] * a.sin() + d[1] * a.cos(),
                d[2],
            ];
            cam.target = plancraft_geom::view3d::add(cam.position, r);
        }
        let h = cam.heading();
        let delta = [
            h[0] * input.forward + h[1] * input.right,
            h[1] * input.forward - h[0] * input.right,
        ];
        let from = [cam.position[0], cam.position[1]];
        let (to, blocked) = if v.mode == Mode3d::Walk {
            // Visite : collisions avec les murs du niveau sous l'œil, hauteur constante.
            let level = floor_level(&p, v, cam.position[2])
                .and_then(|id| p.levels.iter().find(|l| l.id == id));
            match level {
                Some(l) => {
                    let obstacles = plancraft_geom::view3d::walk_obstacles(l, &p.wall_types);
                    plancraft_geom::view3d::walk_step(&obstacles, from, delta, WALK_RADIUS)
                }
                None => ([from[0] + delta[0], from[1] + delta[1]], false),
            }
        } else {
            // Orbite : la caméra et le point visé glissent ensemble (déplacement de la vue).
            ([from[0] + delta[0], from[1] + delta[1]], false)
        };
        let shift = [to[0] - from[0], to[1] - from[1], 0.0];
        cam.position = plancraft_geom::view3d::add(cam.position, shift);
        cam.target = plancraft_geom::view3d::add(cam.target, shift);
        v.camera = Some(CameraPose {
            position: cam.position,
            target: cam.target,
        });
        Ok(WalkOutput {
            view_id: input.view_id,
            position: cam.position,
            target: cam.target,
            blocked,
        })
    }
}

// --- view.3d.get ------------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetInput {
    /// Document visé.
    pub doc: String,
    /// Vue 3D visée.
    #[serde(default = "default_view")]
    pub view_id: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct GetOutput {
    pub view_id: String,
    pub mode: Mode3d,
    /// Caméra effective (posée ou automatique).
    pub position: [f64; 3],
    pub target: [f64; 3],
    pub fov_deg: f64,
    /// La caméra est le cadrage automatique (aucune caméra posée).
    pub auto: bool,
    pub eye_height: f64,
    /// Niveaux affichés ; absent : tous.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visible_levels: Option<Vec<ProjectId>>,
    /// Toitures dessinées.
    pub show_roof: bool,
    /// Altitude de coupe, en mm ; absente : pas de coupe.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cut_height_mm: Option<f64>,
    /// Altitudes du projet entier, en mm : bornes utiles de la coupe.
    pub height_range: [f64; 2],
    pub shadows: bool,
    /// Instant du soleil en aperçu ; absent : soleil du projet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sun_preview: Option<String>,
}

pub struct View3dGet;
impl CommandInfo for View3dGet {
    type Input = GetInput;
    type Output = GetOutput;
    const NAME: &'static str = "view.3d.get";
    const SUMMARY_KEY: &'static str = "view-3d-get-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "view_not_found"];
}
impl Query<Workspace> for View3dGet {
    fn run(&self, input: GetInput, ws: &Workspace) -> Result<GetOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let v = view3d(ws, &input.doc, &input.view_id)?;
        let cam = v.camera(p);
        Ok(GetOutput {
            view_id: input.view_id,
            mode: v.mode,
            position: cam.position,
            target: cam.target,
            fov_deg: cam.fov_deg,
            auto: v.camera.is_none(),
            eye_height: v.eye_height,
            visible_levels: v.visible_levels.clone(),
            show_roof: v.show_roof,
            cut_height_mm: v.cut_height_mm,
            height_range: height_range(p),
            shadows: v.shadows,
            sun_preview: v.sun_preview.clone(),
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_session(View3dSetCamera)?;
    reg.register_session(View3dMode)?;
    reg.register_session(View3dOrbit)?;
    reg.register_session(View3dWalk)?;
    reg.register_query(View3dGet)
}
