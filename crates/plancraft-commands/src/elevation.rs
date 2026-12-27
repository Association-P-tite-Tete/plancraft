//! Élévations (S06.3) : façades et élévations intérieures.
//!
//! Le projet ne garde que la définition de chaque élévation (direction ou mur et côté,
//! profondeur, échelle) ; le dessin est calculé à la lecture par `plancraft_geom::elevation`,
//! toujours à jour du modèle (REQ-08). L'identifiant d'une élévation sert d'identifiant de vue
//! (`view.render`).

use plancraft_geom::elevation::{self, Drawing, ElevationError, Line, LineKind, SurfaceKind};
use plancraft_model::{Elevation, ElevationKind, Project, ProjectId, WallSide};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::file::Nothing;
use crate::project::Workspace;
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

/// Échelle par défaut des élévations (1:50).
pub const DEFAULT_SCALE: u32 = 50;

/// Point cardinal d'une façade.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Cardinal {
    North,
    East,
    South,
    West,
}

impl Cardinal {
    fn azimuth(self) -> f64 {
        match self {
            Self::North => 0.0,
            Self::East => 90.0,
            Self::South => 180.0,
            Self::West => 270.0,
        }
    }
}

/// Direction d'une façade : point cardinal, ou azimut en degrés depuis le nord (sens horaire).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Direction {
    Cardinal(Cardinal),
    Degrees(f64),
}

impl Direction {
    fn azimuth(self) -> f64 {
        match self {
            Self::Cardinal(c) => c.azimuth(),
            Self::Degrees(d) => d.rem_euclid(360.0),
        }
    }
}

fn invalid(command: &str, path: &str, detail: &str) -> CommandError {
    CommandError::new(crate::codes::INVALID_INPUT)
        .param("command", command.to_owned())
        .param("field", path.to_owned())
        .param("detail", detail.to_owned())
        .at(path.to_owned())
}

fn wall_not_found(id: ProjectId) -> CommandError {
    CommandError::new("wall_not_found")
        .param("wall_id", id.to_string())
        .at("/wall_id")
}

fn view_not_found(id: ProjectId) -> CommandError {
    crate::view::view_not_found(&id.to_string())
}

/// Élévation `id` du projet.
pub fn find(p: &Project, id: ProjectId) -> Result<&Elevation, CommandError> {
    p.elevations
        .iter()
        .find(|e| e.id == id)
        .ok_or_else(|| view_not_found(id))
}

/// Élévation désignée par un identifiant de vue (texte), s'il en est une.
pub fn by_view<'a>(p: &'a Project, view: &str) -> Option<&'a Elevation> {
    let id: ProjectId = view.parse().ok()?;
    p.elevations.iter().find(|e| e.id == id)
}

fn is_fr(p: &Project) -> bool {
    p.language.starts_with("fr")
}

/// Nom par défaut d'une façade, dans la langue du projet.
fn facade_name(p: &Project, az: f64) -> String {
    let k = elevation::cardinal(az);
    if is_fr(p) {
        ["Façade nord", "Façade est", "Façade sud", "Façade ouest"][k].to_owned()
    } else {
        [
            "North elevation",
            "East elevation",
            "South elevation",
            "West elevation",
        ][k]
            .to_owned()
    }
}

/// `base`, ou `base 2`, `base 3`… : premier nom libre.
fn free_name(p: &Project, base: &str, taken: &[String]) -> String {
    let used = |n: &str| p.elevations.iter().any(|e| e.name == n) || taken.iter().any(|t| t == n);
    if !used(base) {
        return base.to_owned();
    }
    (2..)
        .map(|k| format!("{base} {k}"))
        .find(|n| !used(n))
        .expect("nom libre")
}

/// Dessin d'une élévation, erreurs du registre ; une élévation intérieure montre aussi la
/// cuisine posée contre le mur (S10.4).
pub fn drawing(p: &Project, e: &Elevation) -> Result<Drawing, CommandError> {
    let solids = crate::kitchen_services::solids(p, e);
    let mut d = elevation::drawing_with(p, e, &p.language, &solids).map_err(|err| match err {
        ElevationError::WallNotFound(id) => wall_not_found(id),
        ElevationError::Incomplete => CommandError::new("invalid_project")
            .param("field", "/elevations")
            .param("elevation_id", e.id.to_string()),
    })?;
    crate::kitchen_services::overlay(p, e, &mut d);
    if room_lost(p, e) && rooms_facing(p, e) > 1 {
        room_note(p, e, &mut d);
    }
    if e.kind == ElevationKind::Facade && !d.lines.is_empty() {
        roof_marks(p, e, &mut d);
    }
    Ok(d)
}

/// La pièce `room` borde le mur et le côté de l'élévation intérieure `e`.
fn faces(p: &Project, e: &Elevation, room: ProjectId) -> bool {
    let (Some(wall), Some(side)) = (e.wall_id, e.side) else {
        return false;
    };
    p.levels
        .iter()
        .find_map(|l| l.walls.iter().find(|w| w.id == wall).map(|w| (l, w)))
        .is_some_and(|(l, w)| elevation::room_on_wall(p, l, w, side, room).is_some())
}

/// Nombre de pièces que borde le mur de l'élévation intérieure `e` du côté regardé.
fn rooms_facing(p: &Project, e: &Elevation) -> usize {
    p.levels
        .iter()
        .flat_map(|l| &l.rooms)
        .filter(|r| faces(p, e, r.id))
        .count()
}

/// L'élévation a une pièce qui n'est plus devant son mur : elle montre celle du milieu du mur.
pub(crate) fn room_lost(p: &Project, e: &Elevation) -> bool {
    e.room_id.is_some_and(|r| !faces(p, e, r))
}

/// Dit sous le dessin que la pièce montrée n'est pas celle choisie ; inutile quand le mur n'en
/// borde plus qu'une.
fn room_note(p: &Project, e: &Elevation, d: &mut Drawing) {
    let text = crate::i18n::translate(
        &crate::notes::language(p),
        "elevation-room-lost",
        &serde_json::Map::new(),
    );
    let k = f64::from(e.scale);
    let row = 1.5 * elevation::TEXT_MM * k;
    let [u0, z0, u1, _] = d.bbox;
    let rows = plancraft_geom::dimension::wrap_text(&text, elevation::TEXT_MM, (u1 - u0) / k);
    for (i, text) in rows.into_iter().enumerate() {
        let z = z0 - row * (i as f64 + 1.0);
        d.texts.push(elevation::Text {
            at: [u0, z],
            text,
            height_mm: elevation::TEXT_MM,
        });
        d.bbox[1] = z;
    }
}

/// Hauteurs d'égout et de faîtage d'une façade, à gauche du dessin avec celles des niveaux.
fn roof_marks(p: &Project, e: &Elevation, d: &mut Drawing) {
    let language = crate::notes::language(p);
    let mut marks: Vec<(&str, f64)> = Vec::new();
    for (eave, ridge) in elevation::roof_heights(p) {
        if ridge - eave < 1.0 {
            marks.push(("elevation-roof-flat", ridge));
        } else {
            marks.push(("elevation-roof-eave", eave));
            marks.push(("elevation-roof-ridge", ridge));
        }
    }
    marks.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(b.0)));
    marks.dedup_by(|a, b| a.0 == b.0 && (a.1 - b.1).abs() < 10.0);
    let u0 = d.bbox[0];
    let gap = 1.5 * elevation::TEXT_MM * f64::from(e.scale);
    for (key, z) in marks {
        d.lines.push(Line {
            a: [u0, z],
            b: [u0 + elevation::LEVEL_OVERHANG, z],
            kind: LineKind::Level,
            object_id: None,
        });
        // Un texte trop proche d'un autre monte au-dessus de lui.
        let mut at = z;
        let mut taken: Vec<f64> = d.texts.iter().map(|t| t.at[1]).collect();
        taken.sort_by(f64::total_cmp);
        for t in taken {
            if (at - t).abs() < gap {
                at = t + gap;
            }
        }
        let altitude = elevation::altitude(z, &p.language);
        let params = serde_json::Map::from_iter([("altitude".to_owned(), altitude.into())]);
        d.texts.push(elevation::Text {
            at: [u0, at],
            text: crate::i18n::translate(&language, key, &params),
            height_mm: elevation::TEXT_MM,
        });
    }
}

/// Parement d'une façade : morceaux vus d'un même matériau, avec sa couleur et son nom.
#[derive(Debug, Clone, PartialEq)]
pub struct Cladding {
    /// Matériau, ou `wall`, `roof`, `glass`, `door` quand l'objet n'en a pas.
    pub key: String,
    pub label: String,
    /// `#rrggbb`.
    pub color: String,
    /// Contours `[u, z]` en mm du dessin.
    pub polygons: Vec<Vec<[f64; 2]>>,
}

/// Couleurs des surfaces sans matériau choisi.
const CLADDING_DEFAULTS: [(&str, &str); 4] = [
    ("wall", "#f3efe6"),
    ("roof", "#c4c4c4"),
    ("glass", "#b9d6e6"),
    ("door", "#d8cbb8"),
];

/// Parements d'une façade, un par matériau : murs, toitures, vitrages, portes. Vide pour une
/// élévation intérieure.
pub fn claddings(p: &Project, d: &Drawing) -> Vec<Cladding> {
    let materials = crate::material::all(p);
    let mut out: Vec<Cladding> = Vec::new();
    for f in &d.fills {
        let id = f.surface.object_id;
        let holder = crate::material::holder(p, id);
        let (fallback, material) = match f.surface.kind {
            SurfaceKind::Wall(side) => {
                let face = match side {
                    WallSide::Left => "left",
                    WallSide::Right => "right",
                };
                let m = holder.and_then(|h| crate::material::effective(p, h, Some(face)).0);
                ("wall", m)
            }
            SurfaceKind::Roof => ("roof", p.finishes.objects.get(&id).cloned()),
            SurfaceKind::Door => ("door", p.finishes.objects.get(&id).cloned()),
            SurfaceKind::Glass => ("glass", None),
        };
        let found = material.and_then(|m| materials.iter().find(|x| x.material_id == m));
        let key = found.map_or(fallback, |m| m.material_id.as_str());
        if let Some(c) = out.iter_mut().find(|c| c.key == key) {
            c.polygons.extend(f.polygons.iter().cloned());
            continue;
        }
        let default = CLADDING_DEFAULTS.iter().find(|(k, _)| *k == fallback);
        out.push(Cladding {
            key: key.to_owned(),
            label: found.map_or_else(
                || {
                    crate::i18n::translate(
                        &crate::notes::language(p),
                        &format!("elevation-cladding-{fallback}"),
                        &serde_json::Map::new(),
                    )
                },
                |m| m.name.clone(),
            ),
            color: found.map_or_else(
                || default.map_or("#ffffff", |(_, c)| c).to_owned(),
                |m| m.color.clone(),
            ),
            polygons: f.polygons.clone(),
        });
    }
    for c in &mut out {
        c.polygons = elevation::union(&c.polygons);
    }
    out
}

// --- elevation.restore (inverse commun) --------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé.
    pub doc: String,
    /// Élévations du projet à remettre.
    pub elevations: Vec<Elevation>,
}

/// `elevation.restore` : remet la liste des élévations (annulation des commandes `elevation.*`).
pub struct ElevationRestore;
impl CommandInfo for ElevationRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "elevation.restore";
    const SUMMARY_KEY: &'static str = "elevation-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}
impl Mutation<Workspace> for ElevationRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let before = std::mem::replace(&mut p.elevations, input.elevations);
        Ok(Done {
            output: Nothing {},
            inverse: restore(&input.doc, before),
        })
    }
}

fn restore(doc: &str, elevations: Vec<Elevation>) -> Inverse {
    Inverse::new(
        ElevationRestore::NAME,
        RestoreInput {
            doc: doc.to_owned(),
            elevations,
        },
    )
}

// --- elevation.create ----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateInput {
    /// Document visé.
    pub doc: String,
    pub kind: ElevationKind,
    /// Façade : point cardinal (`north`, `east`, `south`, `west`) ou azimut en degrés depuis le
    /// nord, sens horaire.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction: Option<Direction>,
    /// Façade : les quatre façades, selon les axes principaux du bâtiment (REQ-02).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub all_facades: bool,
    /// Élévation intérieure : mur regardé. Façade : mur dont la façade montre le dehors, à la
    /// place de `direction`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall_id: Option<ProjectId>,
    /// Élévation intérieure : côté du mur d'où il est regardé (`left`, `right`, dans le sens
    /// du tracé). Façade : départage un mur dont ni les pièces ni les autres murs ne disent le
    /// dehors.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<WallSide>,
    /// Élévation intérieure : pièce d'où le mur est regardé, quand il en borde plusieurs de ce
    /// côté ; par défaut, celle du milieu du mur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room_id: Option<ProjectId>,
    /// Élévation intérieure sans `room_id` : endroit du mur, en mm depuis son départ, devant la
    /// pièce voulue (point cliqué par l'outil Élévation).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall_offset: Option<f64>,
    /// Profondeur de vue en mm ; absente : sans limite (façade) ou jusqu'au mur (intérieure).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub depth: Option<f64>,
    /// Nom ; par défaut « Façade sud », « Élévation 1 »…
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub name: Option<String>,
    /// Dénominateur de l'échelle (50 par défaut).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1, max = 100000))]
    pub scale: Option<u32>,
    /// Identifiants imposés (rejeu) ; par défaut de nouveaux.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ids: Option<Vec<ProjectId>>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct CreateOutput {
    /// Vues créées : identifiants des élévations.
    pub view_ids: Vec<ProjectId>,
}

/// Azimut de la façade portée par le mur `id`, vers le dehors : le côté sans pièce quand l'autre
/// en a une ; sinon celui d'où l'on croise un nombre pair de murs du niveau en s'éloignant de son
/// milieu, comme hors d'un contour fermé ; sinon le côté `side`, le gauche par défaut.
fn outward(p: &Project, id: ProjectId, side: Option<WallSide>) -> Result<f64, CommandError> {
    let (level, wall) = p
        .levels
        .iter()
        .find_map(|l| l.walls.iter().find(|w| w.id == id).map(|w| (l, w)))
        .ok_or_else(|| wall_not_found(id))?;
    let n = plancraft_geom::WallFrame::of(wall, &p.wall_types).n;
    let mid = [0, 1].map(|k| (wall.start[k] + wall.end[k]) / 2.0);
    let met = |sign: f64| {
        let (dx, dy) = (n[0] * sign, n[1] * sign);
        level
            .walls
            .iter()
            .filter(|w| w.id != id)
            .filter(|w| {
                // Le mur coupe la demi-droite : ses bouts de part et d'autre, devant le milieu.
                let place = |q: [f64; 2]| {
                    let (x, y) = (q[0] - mid[0], q[1] - mid[1]);
                    (dx * x + dy * y, dx * y - dy * x)
                };
                let ((ta, ca), (tb, cb)) = (place(w.start), place(w.end));
                (ca > 0.0) != (cb > 0.0) && ta + (tb - ta) * ca / (ca - cb) > 0.0
            })
            .count()
    };
    // Une cloison peut buter au milieu du mur : on regarde aussi de part et d'autre.
    let room = |side| {
        [0.5, 0.25, 0.75]
            .iter()
            .any(|at| crate::material::room_facing_at(p, level, wall, side, *at).is_some())
    };
    let inside = match (room(WallSide::Left), room(WallSide::Right)) {
        (left, right) if left != right => [left, right],
        _ => [met(1.0) % 2 == 1, met(-1.0) % 2 == 1],
    };
    let sign = match inside {
        [false, true] => 1.0,
        [true, false] => -1.0,
        _ if side == Some(WallSide::Right) => -1.0,
        _ => 1.0,
    };
    let azimuth = (n[0] * sign).atan2(n[1] * sign).to_degrees();
    // Au centième de degré : une façade plein nord reste à 0.
    Ok(((azimuth * 100.0).round() / 100.0).rem_euclid(360.0))
}

/// Élévation à créer : azimut, mur, côté, nom par défaut.
type Def = (Option<f64>, Option<ProjectId>, Option<WallSide>, String);

pub struct ElevationCreate;
impl CommandInfo for ElevationCreate {
    type Input = CreateInput;
    type Output = CreateOutput;
    const NAME: &'static str = "elevation.create";
    const SUMMARY_KEY: &'static str = "elevation-create-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "wall_not_found", "invalid_input"];
}

/// Façade désignée par un mur et une direction, ou par aucun des deux.
fn facade_target(at: &str) -> CommandError {
    let mut e = CommandError::new("invalid_input")
        .param("command", ElevationCreate::NAME)
        .param("field", at)
        .at(at);
    e.message_key = "error-facade-target".into();
    e
}

impl Mutation<Workspace> for ElevationCreate {
    fn run(
        &self,
        input: CreateInput,
        ws: &mut Workspace,
    ) -> Result<Done<CreateOutput>, CommandError> {
        let name = Self::NAME;
        let p = &ws.doc(&input.doc)?.project;
        let scale = input.scale.unwrap_or(DEFAULT_SCALE);
        // Définitions : (azimut, mur, côté, nom par défaut).
        let mut defs: Vec<Def> = Vec::new();
        let mut room_id = None;
        match input.kind {
            ElevationKind::Facade => {
                if input.wall_id.is_some() && input.direction.is_some() {
                    return Err(facade_target("/wall_id"));
                }
                if input.room_id.is_some() {
                    return Err(facade_target("/room_id"));
                }
                if input.wall_offset.is_some() {
                    return Err(facade_target("/wall_offset"));
                }
                let azimuths: Vec<f64> = if input.all_facades {
                    elevation::main_axes(p).to_vec()
                } else if let Some(wall) = input.wall_id {
                    vec![outward(p, wall, input.side)?]
                } else {
                    let d = input.direction.ok_or_else(|| facade_target("/direction"))?;
                    vec![d.azimuth()]
                };
                for az in azimuths {
                    defs.push((Some(az), None, None, facade_name(p, az)));
                }
            }
            ElevationKind::Interior => {
                if input.all_facades || input.direction.is_some() {
                    return Err(invalid(
                        name,
                        "/direction",
                        "élévation intérieure : mur et côté, pas de direction",
                    ));
                }
                let wall = input
                    .wall_id
                    .ok_or_else(|| invalid(name, "/wall_id", "mur attendu"))?;
                let side = input
                    .side
                    .ok_or_else(|| invalid(name, "/side", "côté attendu"))?;
                let (level, w) = p
                    .levels
                    .iter()
                    .find_map(|l| l.walls.iter().find(|w| w.id == wall).map(|w| (l, w)))
                    .ok_or_else(|| wall_not_found(wall))?;
                room_id = input
                    .room_id
                    .or_else(|| elevation::room_at_offset(p, level, w, side, input.wall_offset?));
                if let Some(room) = input.room_id {
                    if elevation::room_on_wall(p, level, w, side, room).is_none() {
                        return Err(crate::wall::invalid(name, "/room_id"));
                    }
                }
                let base = if is_fr(p) { "Élévation" } else { "Elevation" };
                let n = p
                    .elevations
                    .iter()
                    .filter(|e| e.kind == ElevationKind::Interior)
                    .count()
                    + 1;
                defs.push((None, Some(wall), Some(side), format!("{base} {n}")));
            }
        }
        if input.name.is_some() && defs.len() > 1 {
            return Err(invalid(name, "/name", "un nom pour une seule élévation"));
        }
        if let Some(n) = &input.name {
            if p.elevations.iter().any(|e| &e.name == n) {
                return Err(invalid(name, "/name", "nom déjà pris"));
            }
        }
        if let Some(ids) = &input.ids {
            if ids.len() != defs.len() {
                return Err(invalid(name, "/ids", "un identifiant par élévation"));
            }
        }
        let ids: Vec<ProjectId> = match &input.ids {
            Some(ids) => ids.clone(),
            None => defs.iter().map(|_| ws.new_id()).collect(),
        };
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let before = p.elevations.clone();
        let mut taken: Vec<String> = Vec::new();
        for (id, (azimuth, wall_id, side, default_name)) in ids.iter().zip(defs) {
            let n = match &input.name {
                Some(n) => n.clone(),
                None => free_name(p, &default_name, &taken),
            };
            taken.push(n.clone());
            p.elevations.push(Elevation {
                id: *id,
                name: n,
                kind: input.kind,
                azimuth,
                wall_id,
                side,
                room_id,
                depth: input.depth,
                scale,
            });
        }
        Ok(Done {
            output: CreateOutput { view_ids: ids },
            inverse: restore(&input.doc, before),
        })
    }

    fn recorded_input(&self, input: &Value, output: &CreateOutput) -> Value {
        let mut v = input.clone();
        v["ids"] = serde_json::to_value(&output.view_ids).expect("identifiants");
        v
    }
}

// --- elevation.update ----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateInput {
    /// Document visé.
    pub doc: String,
    /// Élévation visée.
    pub view_id: ProjectId,
    /// Profondeur de vue en mm ; `null` : sans limite.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::template::present"
    )]
    #[schemars(with = "Option<f64>")]
    pub depth: Option<Option<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub name: Option<String>,
    /// Dénominateur de l'échelle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1, max = 100000))]
    pub scale: Option<u32>,
    /// Élévation intérieure : pièce d'où le mur est regardé ; `null` : celle du milieu du mur.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::template::present"
    )]
    #[schemars(with = "Option<ProjectId>")]
    pub room_id: Option<Option<ProjectId>>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ViewOutput {
    pub view_id: ProjectId,
}

pub struct ElevationUpdate;
impl CommandInfo for ElevationUpdate {
    type Input = UpdateInput;
    type Output = ViewOutput;
    const NAME: &'static str = "elevation.update";
    const SUMMARY_KEY: &'static str = "elevation-update-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "view_not_found", "invalid_input"];
}

impl Mutation<Workspace> for ElevationUpdate {
    fn run(
        &self,
        input: UpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<ViewOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        find(p, input.view_id)?;
        if let Some(n) = &input.name {
            if p.elevations
                .iter()
                .any(|e| &e.name == n && e.id != input.view_id)
            {
                return Err(invalid(Self::NAME, "/name", "nom déjà pris"));
            }
        }
        if let Some(Some(d)) = input.depth {
            if d <= 0.0 {
                return Err(invalid(
                    Self::NAME,
                    "/depth",
                    "profondeur positive attendue",
                ));
            }
        }
        if let Some(Some(room)) = input.room_id {
            let e = find(p, input.view_id)?;
            if !faces(p, e, room) {
                return Err(crate::wall::invalid(Self::NAME, "/room_id"));
            }
        }
        let before = p.elevations.clone();
        let e = p
            .elevations
            .iter_mut()
            .find(|e| e.id == input.view_id)
            .expect("élévation trouvée");
        if let Some(d) = input.depth {
            e.depth = d;
        }
        if let Some(n) = input.name {
            e.name = n;
        }
        if let Some(s) = input.scale {
            e.scale = s;
        }
        if let Some(r) = input.room_id {
            e.room_id = r;
        }
        Ok(Done {
            output: ViewOutput {
                view_id: input.view_id,
            },
            inverse: restore(&input.doc, before),
        })
    }
}

// --- elevation.delete ----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    /// Document visé.
    pub doc: String,
    /// Élévation visée.
    pub view_id: ProjectId,
}

pub struct ElevationDelete;
impl CommandInfo for ElevationDelete {
    type Input = DeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "elevation.delete";
    const SUMMARY_KEY: &'static str = "elevation-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "view_not_found"];
}

impl Mutation<Workspace> for ElevationDelete {
    fn run(&self, input: DeleteInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        find(p, input.view_id)?;
        let before = p.elevations.clone();
        p.elevations.retain(|e| e.id != input.view_id);
        Ok(Done {
            output: Nothing {},
            inverse: restore(&input.doc, before),
        })
    }
}

// --- elevation.list ------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Document visé.
    pub doc: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    pub elevations: Vec<Elevation>,
}

pub struct ElevationList;
impl CommandInfo for ElevationList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "elevation.list";
    const SUMMARY_KEY: &'static str = "elevation-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}

impl Query<Workspace> for ElevationList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        Ok(ListOutput {
            elevations: ws.doc(&input.doc)?.project.elevations.clone(),
        })
    }
}

// --- elevation.drawing ---------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DrawingInput {
    /// Document visé.
    pub doc: String,
    /// Élévation visée.
    pub view_id: ProjectId,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct DrawingOutput {
    pub view_id: ProjectId,
    pub name: String,
    /// Échelle `1:50`.
    pub scale: String,
    /// Taille du dessin sur le papier `[largeur, hauteur]` en mm, à l'échelle (REQ-05).
    pub paper_mm: [f64; 2],
    /// Dessin vectoriel : traits `[u, z]` en mm (u depuis le bord gauche, z altitude), textes.
    pub drawing: Drawing,
}

pub struct ElevationDrawing;
impl CommandInfo for ElevationDrawing {
    type Input = DrawingInput;
    type Output = DrawingOutput;
    const NAME: &'static str = "elevation.drawing";
    const SUMMARY_KEY: &'static str = "elevation-drawing-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "view_not_found", "wall_not_found"];
}

impl Query<Workspace> for ElevationDrawing {
    fn run(&self, input: DrawingInput, ws: &Workspace) -> Result<DrawingOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let e = find(p, input.view_id)?;
        let d = drawing(p, e)?;
        let [u0, z0, u1, z1] = d.bbox;
        Ok(DrawingOutput {
            view_id: e.id,
            name: e.name.clone(),
            scale: format!("1:{}", e.scale),
            paper_mm: [
                elevation::paper_mm(u1 - u0, e.scale),
                elevation::paper_mm(z1 - z0, e.scale),
            ],
            drawing: d,
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(ElevationCreate)?;
    reg.register_mutation(ElevationUpdate)?;
    reg.register_mutation(ElevationDelete)?;
    reg.register_mutation(ElevationRestore)?;
    reg.register_query(ElevationList)?;
    reg.register_query(ElevationDrawing)
}
