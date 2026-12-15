//! Appareils sanitaires et points d'eau (S09.1).
//!
//! Un appareil sanitaire est un objet de la bibliothèque (S14.4) dont l'article appartient à un
//! type d'appareil du catalogue `data/plumbing/fixtures.json` : lavabo, vasque, douche,
//! receveur, baignoire, WC posé ou suspendu, bidet, évier, lave-linge, lave-vaisselle, ballon
//! d'eau chaude, robinet extérieur. Le type donne l'article posé par défaut (dimensions par
//! défaut, REQ-05), l'adossement au mur (REQ-04) et les points de raccordement (REQ-03),
//! calculés à la lecture d'après la position, l'orientation et la taille de l'appareil. Pas de
//! donnée en plus dans le projet : un article du type posé depuis la bibliothèque est aussi un
//! appareil sanitaire.

use std::sync::OnceLock;

use plancraft_model::{Level, PlacedObject, ProjectId, WallType};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::file::{Nothing, Warning};
use crate::library::{self, Item};
use crate::object::{
    self, find, locate, snapshot, LibraryPlace, Located, ObjectRestore,
    PlaceInput as LibraryPlaceInput, RestoreInput, Scale,
};
use crate::project::Workspace;
use crate::wall::{invalid, level_not_found};
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

// --- Catalogue -------------------------------------------------------------------------------

/// Type d'appareil sanitaire (REQ-02).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum FixtureKind {
    /// Lavabo.
    Washbasin,
    /// Vasque à poser.
    Basin,
    /// Douche (receveur et paroi).
    Shower,
    /// Receveur de douche seul.
    ShowerTray,
    /// Baignoire.
    Bathtub,
    /// WC posé.
    Wc,
    /// WC suspendu.
    WallHungWc,
    Bidet,
    /// Évier.
    Sink,
    /// Lave-linge.
    WashingMachine,
    /// Lave-vaisselle.
    Dishwasher,
    /// Ballon d'eau chaude.
    WaterHeater,
    /// Robinet extérieur.
    OutdoorTap,
}

impl FixtureKind {
    /// Tous les types, dans l'ordre du catalogue.
    pub const ALL: [FixtureKind; 13] = [
        FixtureKind::Washbasin,
        FixtureKind::Basin,
        FixtureKind::Shower,
        FixtureKind::ShowerTray,
        FixtureKind::Bathtub,
        FixtureKind::Wc,
        FixtureKind::WallHungWc,
        FixtureKind::Bidet,
        FixtureKind::Sink,
        FixtureKind::WashingMachine,
        FixtureKind::Dishwasher,
        FixtureKind::WaterHeater,
        FixtureKind::OutdoorTap,
    ];

    /// Nom du type en `snake_case` (clés de traduction `plumb-fixture-kind-<nom>`).
    pub fn name(self) -> String {
        serde_json::to_value(self)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default()
    }
}

/// Réseau d'un raccordement (REQ-03).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionKind {
    /// Eau froide.
    Cold,
    /// Eau chaude.
    Hot,
    /// Évacuation.
    Waste,
}

/// Origine de la position d'un raccordement dans l'appareil.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionOrigin {
    /// Depuis le dos de l'appareil (côté mur).
    #[default]
    Back,
    /// Depuis le centre de l'emprise (bonde d'une douche).
    Center,
}

/// Raccordement d'un type d'appareil, dans le repère de l'appareil.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConnectionSpec {
    pub kind: ConnectionKind,
    /// Décalage depuis l'axe de l'appareil, vers la droite du devant, en mm.
    pub x: f64,
    /// Distance depuis le dos (ou le centre) vers le devant, en mm.
    pub y: f64,
    #[serde(default)]
    pub from: ConnectionOrigin,
    /// Hauteur au-dessus du sol fini, en mm.
    pub height: f64,
}

/// Fiche d'un type d'appareil.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FixtureSpec {
    pub kind: FixtureKind,
    /// Article de la bibliothèque posé par défaut.
    pub item: String,
    /// Autres articles du même type.
    #[serde(default)]
    pub items: Vec<String>,
    /// Se pose dos au mur le plus proche (REQ-04).
    pub against_wall: bool,
    pub connections: Vec<ConnectionSpec>,
}

#[derive(Deserialize)]
struct Catalog {
    fixtures: Vec<FixtureSpec>,
}

/// Catalogue fourni des types d'appareils sanitaires.
pub fn catalog() -> &'static [FixtureSpec] {
    static CATALOG: OnceLock<Vec<FixtureSpec>> = OnceLock::new();
    CATALOG.get_or_init(|| {
        serde_json::from_str::<Catalog>(include_str!("../../../data/plumbing/fixtures.json"))
            .expect("catalogue des appareils sanitaires fourni valide")
            .fixtures
    })
}

/// Fiche du type `kind` (chaque type est au catalogue, test REQ-02).
pub fn spec(kind: FixtureKind) -> &'static FixtureSpec {
    catalog()
        .iter()
        .find(|f| f.kind == kind)
        .expect("type d'appareil sanitaire au catalogue")
}

/// Type d'appareil d'un article de la bibliothèque, s'il en est un.
pub fn fixture_of_item(item_id: &str) -> Option<&'static FixtureSpec> {
    catalog()
        .iter()
        .find(|f| f.item == item_id || f.items.iter().any(|i| i == item_id))
}

/// Type d'appareil d'un objet posé.
pub fn fixture_of(o: &PlacedObject) -> Option<&'static FixtureSpec> {
    fixture_of_item(&o.item_id)
}

// --- Lecture ---------------------------------------------------------------------------------

/// Point de raccordement d'un appareil posé (REQ-03).
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Connection {
    pub kind: ConnectionKind,
    /// Position en plan, en mm du niveau.
    pub point: [f64; 2],
    /// Hauteur au-dessus du sol fini, en mm.
    pub height: f64,
}

/// Raccordements d'un appareil dans son repère (mm, +y = devant) : position du catalogue,
/// gardée dans l'emprise quand l'appareil est plus petit.
pub fn local_connections(o: &PlacedObject) -> Vec<(ConnectionKind, [f64; 2], f64)> {
    let Some(f) = fixture_of(o) else {
        return Vec::new();
    };
    let (w, d) = (o.size[0] / 2.0, o.size[1] / 2.0);
    f.connections
        .iter()
        .map(|c| {
            let y = match c.from {
                ConnectionOrigin::Back => -d + c.y,
                ConnectionOrigin::Center => c.y,
            };
            (c.kind, [c.x.clamp(-w, w), y.clamp(-d, d)], c.height)
        })
        .collect()
}

/// Raccordements d'un appareil posé, dans le repère du niveau (REQ-03).
pub fn connections(o: &PlacedObject) -> Vec<Connection> {
    local_connections(o)
        .into_iter()
        .map(|(kind, q, height)| {
            let p = object::to_level(o, q);
            Connection {
                kind,
                point: [round(p[0]), round(p[1])],
                height,
            }
        })
        .collect()
}

/// Au centième de millimètre (sinus et cosinus d'angles droits).
fn round(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// Pièce qui contient le centre de l'appareil (REQ-07).
pub fn room_of(level: &Level, o: &PlacedObject) -> Option<ProjectId> {
    level
        .rooms
        .iter()
        .find(|r| plancraft_geom::ceiling::contains(&r.polygon, o.point))
        .map(|r| r.id)
}

/// Profondeur de recouvrement au-delà de laquelle un appareil chevauche un mur, en mm (un
/// appareil adossé touche la face sans la chevaucher).
pub const OVERLAP_TOLERANCE: f64 = 1.0;

/// Murs que l'emprise de l'appareil chevauche (REQ-09).
pub fn overlapped_walls(level: &Level, types: &[WallType], o: &PlacedObject) -> Vec<ProjectId> {
    let fp = object::footprint(o);
    level
        .walls
        .iter()
        .filter(|w| {
            let rect = plancraft_geom::wall_rectangle_typed(w, types);
            convex_overlap(&fp, &rect) > OVERLAP_TOLERANCE
        })
        .map(|w| w.id)
        .collect()
}

/// Recouvrement de deux polygones convexes (axes séparateurs) : la plus petite profondeur de
/// pénétration sur les axes de leurs arêtes, négative ou nulle s'ils sont disjoints.
fn convex_overlap(a: &[[f64; 2]], b: &[[f64; 2]]) -> f64 {
    let mut depth = f64::INFINITY;
    for poly in [a, b] {
        for i in 0..poly.len() {
            let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
            let (ex, ey) = (q[0] - p[0], q[1] - p[1]);
            let len = ex.hypot(ey);
            if len < 1e-9 {
                continue;
            }
            let n = [-ey / len, ex / len];
            let span = |s: &[[f64; 2]]| {
                s.iter()
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
                        let d = v[0] * n[0] + v[1] * n[1];
                        (lo.min(d), hi.max(d))
                    })
            };
            let (a0, a1) = span(a);
            let (b0, b1) = span(b);
            depth = depth.min(a1.min(b1) - a0.max(b0));
        }
    }
    depth
}

fn overlaps_wall(fixture: ProjectId, wall: ProjectId) -> Warning {
    let mut params = serde_json::Map::new();
    params.insert("fixture_id".into(), Value::String(fixture.to_string()));
    params.insert("wall_id".into(), Value::String(wall.to_string()));
    Warning {
        code: "fixture_overlaps_wall".into(),
        message_key: "warning-fixture-overlaps-wall".into(),
        params,
    }
}

/// Avertissements d'un appareil posé : un par mur chevauché (REQ-09).
fn warnings(level: &Level, types: &[WallType], o: &PlacedObject) -> Vec<Warning> {
    overlapped_walls(level, types, o)
        .into_iter()
        .map(|w| overlaps_wall(o.id, w))
        .collect()
}

fn fixture_not_found(id: ProjectId) -> CommandError {
    CommandError::new("fixture_not_found")
        .param("fixture_id", id.to_string())
        .at("/fixture_id")
}

/// Niveau et rang de l'appareil `id` ; `fixture_not_found` si ce n'est pas un appareil.
fn find_fixture(
    p: &plancraft_model::Project,
    id: ProjectId,
) -> Result<(usize, usize), CommandError> {
    find(p, id)
        .filter(|&(li, oi)| fixture_of(&p.levels[li].objects[oi]).is_some())
        .ok_or_else(|| fixture_not_found(id))
}

// --- plumb.fixture.place ---------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlaceInput {
    pub doc: String,
    pub level_id: ProjectId,
    pub kind: FixtureKind,
    /// Centre de l'emprise en mm ; un appareil près d'un mur s'y adosse (REQ-04).
    pub point: [f64; 2],
    /// Orientation en degrés (0 : le devant regarde vers +y) ; un appareil adossé regarde vers la
    /// pièce.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation_deg: Option<f64>,
    /// Largeur en mm ; par défaut celle du type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub width: Option<f64>,
    /// Profondeur en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub depth: Option<f64>,
    /// Hauteur en mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub height: Option<f64>,
    /// Mur auquel adosser l'appareil, quelle que soit la distance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall_id: Option<ProjectId>,
    /// Identifiant imposé (rejeu, annulation).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fixture_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct PlaceOutput {
    pub fixture_id: ProjectId,
    /// Article de la bibliothèque posé.
    pub item_id: String,
    pub point: [f64; 2],
    pub rotation_deg: f64,
    pub size: [f64; 3],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub room_id: Option<ProjectId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wall_id: Option<ProjectId>,
    pub connections: Vec<Connection>,
    /// `fixture_overlaps_wall` pour chaque mur chevauché : l'appareil est posé quand même.
    pub warnings: Vec<Warning>,
}

fn place_output(level: &Level, types: &[WallType], o: &PlacedObject) -> PlaceOutput {
    PlaceOutput {
        fixture_id: o.id,
        item_id: o.item_id.clone(),
        point: o.point,
        rotation_deg: o.rotation_deg,
        size: o.size,
        room_id: room_of(level, o),
        wall_id: o.wall.as_ref().map(|a| a.wall_id),
        connections: connections(o),
        warnings: warnings(level, types, o),
    }
}

/// Facteurs de taille demandés par rapport à l'article.
fn scale_of(item: &Item, size: [Option<f64>; 3]) -> Option<Scale> {
    if size.iter().all(Option::is_none) {
        return None;
    }
    let k = |i: usize| size[i].map_or(1.0, |v| v / item.size[i]);
    Some(Scale::Axes([k(0), k(1), k(2)]))
}

/// Chemin d'erreur de `library.place` traduit dans l'entrée de `plumb.fixture.place`.
fn place_error(e: CommandError) -> CommandError {
    let path = match e.path.as_str() {
        "/scale" => "/width",
        "/object_id" => "/fixture_id",
        p => p,
    }
    .to_owned();
    e.at(path)
}

pub struct PlumbFixturePlace;
impl CommandInfo for PlumbFixturePlace {
    type Input = PlaceInput;
    type Output = PlaceOutput;
    const NAME: &'static str = "plumb.fixture.place";
    const SUMMARY_KEY: &'static str = "plumb-fixture-place-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "level_not_found",
        "wall_not_found",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for PlumbFixturePlace {
    fn run(
        &self,
        input: PlaceInput,
        ws: &mut Workspace,
    ) -> Result<Done<PlaceOutput>, CommandError> {
        let spec = spec(input.kind);
        let item = library::item(&spec.item).expect("article du type au catalogue");
        let size = [input.width, input.depth, input.height];
        if size.iter().flatten().any(|v| !(v.is_finite() && *v > 0.0)) {
            return Err(invalid(Self::NAME, "/width"));
        }
        let done = LibraryPlace
            .run(
                LibraryPlaceInput {
                    doc: input.doc.clone(),
                    item_id: item.id.clone(),
                    level_id: input.level_id,
                    point: input.point,
                    rotation_deg: input.rotation_deg,
                    scale: scale_of(item, size),
                    elevation: None,
                    wall_id: input.wall_id,
                    object_id: input.fixture_id,
                },
                ws,
            )
            .map_err(place_error)?;
        let p = &ws.doc(&input.doc)?.project;
        let (li, oi) = find(p, done.output.object_id).expect("appareil posé");
        let level = &p.levels[li];
        Ok(Done {
            output: place_output(level, &p.wall_types, &level.objects[oi]),
            inverse: done.inverse,
        })
    }

    fn recorded_input(&self, input: &Value, output: &PlaceOutput) -> Value {
        let mut v = input.clone();
        v["fixture_id"] = Value::String(output.fixture_id.to_string());
        v
    }
}

// --- plumb.fixture.update --------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateInput {
    pub doc: String,
    pub fixture_id: ProjectId,
    /// Nouveau type : l'appareil prend l'article et la taille par défaut du type, sauf tailles
    /// données.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<FixtureKind>,
    /// Centre de l'emprise en mm ; l'appareil se ré-adosse au mur le plus proche.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub point: Option<[f64; 2]>,
    /// Orientation en degrés ; un appareil adossé qui tourne se détache du mur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation_deg: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub width: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub depth: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub height: Option<f64>,
    /// Mur auquel adosser l'appareil.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct UpdateOutput {
    pub fixture_id: ProjectId,
    pub connections: Vec<Connection>,
    pub warnings: Vec<Warning>,
}

pub struct PlumbFixtureUpdate;
impl CommandInfo for PlumbFixtureUpdate {
    type Input = UpdateInput;
    type Output = UpdateOutput;
    const NAME: &'static str = "plumb.fixture.update";
    const SUMMARY_KEY: &'static str = "plumb-fixture-update-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "fixture_not_found",
        "wall_not_found",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for PlumbFixtureUpdate {
    fn run(
        &self,
        input: UpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<UpdateOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, oi) = find_fixture(p, input.fixture_id)?;
        let inverse = snapshot(&input.doc, p, &[(li, oi)]);
        let types = p.wall_types.clone();
        let level = &p.levels[li];
        let mut o = level.objects[oi].clone();
        if let Some(kind) = input.kind {
            let s = spec(kind);
            if fixture_of(&o).is_none_or(|f| f.kind != kind) {
                let item = library::item(&s.item).expect("article du type au catalogue");
                o.item_id = item.id.clone();
                o.size = item.size;
                o.elevation = item.elevation;
            }
        }
        if let Some(r) = input.rotation_deg {
            if (r - o.rotation_deg).rem_euclid(360.0) != 0.0 {
                o.rotation_deg = r.rem_euclid(360.0);
                o.wall = None;
            }
        }
        let size = [
            input.width.unwrap_or(o.size[0]),
            input.depth.unwrap_or(o.size[1]),
            input.height.unwrap_or(o.size[2]),
        ];
        object::resize(level, &types, &mut o, size, "/width", Self::NAME)?;
        if input.point.is_some() || input.wall_id.is_some() || input.kind.is_some() {
            let item = object::item_of(&o).expect("article de l'appareil au catalogue");
            let point = input.point.unwrap_or(o.point);
            let wall = input.wall_id.or(o.wall.as_ref().map(|a| a.wall_id));
            let keep_rotation = o.rotation_deg;
            locate(level, &types, item, &mut o, point, wall).map_err(|e| {
                e.at(if input.wall_id.is_some() {
                    "/wall_id"
                } else {
                    "/point"
                })
            })?;
            if o.wall.is_none() {
                o.rotation_deg = keep_rotation;
            }
        }
        let output = UpdateOutput {
            fixture_id: o.id,
            connections: connections(&o),
            warnings: warnings(level, &types, &o),
        };
        p.levels[li].objects[oi] = o;
        Ok(Done { output, inverse })
    }
}

// --- plumb.fixture.delete --------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    pub doc: String,
    pub fixture_id: ProjectId,
}

pub struct PlumbFixtureDelete;
impl CommandInfo for PlumbFixtureDelete {
    type Input = DeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "plumb.fixture.delete";
    const SUMMARY_KEY: &'static str = "plumb-fixture-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "fixture_not_found"];
}

impl Mutation<Workspace> for PlumbFixtureDelete {
    fn run(&self, input: DeleteInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, oi) = find_fixture(p, input.fixture_id)?;
        let level_id = p.levels[li].id;
        let o = p.levels[li].objects.remove(oi);
        Ok(Done {
            output: Nothing {},
            inverse: Inverse::new(
                ObjectRestore::NAME,
                RestoreInput {
                    doc: input.doc,
                    objects: vec![Located {
                        level_id,
                        index: oi as u64,
                        object: o,
                    }],
                    remove: Vec::new(),
                },
            ),
        })
    }
}

// --- plumb.fixture.list ----------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    pub doc: String,
    #[serde(default)]
    pub level_id: Option<ProjectId>,
    #[serde(default)]
    pub room_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedFixture {
    pub fixture_id: ProjectId,
    pub level_id: ProjectId,
    pub kind: FixtureKind,
    pub item_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub room_id: Option<ProjectId>,
    pub point: [f64; 2],
    pub rotation_deg: f64,
    pub size: [f64; 3],
    pub elevation: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wall_id: Option<ProjectId>,
    pub connections: Vec<Connection>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<Warning>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    pub fixtures: Vec<ListedFixture>,
}

pub struct PlumbFixtureList;
impl CommandInfo for PlumbFixtureList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "plumb.fixture.list";
    const SUMMARY_KEY: &'static str = "plumb-fixture-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

impl Query<Workspace> for PlumbFixtureList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        if let Some(id) = input.level_id {
            if !p.levels.iter().any(|l| l.id == id) {
                return Err(level_not_found(id).at("/level_id"));
            }
        }
        let mut fixtures = Vec::new();
        for level in p
            .levels
            .iter()
            .filter(|l| input.level_id.is_none_or(|id| id == l.id))
        {
            for o in &level.objects {
                let Some(f) = fixture_of(o) else { continue };
                let room_id = room_of(level, o);
                if input.room_id.is_some() && room_id != input.room_id {
                    continue;
                }
                fixtures.push(ListedFixture {
                    fixture_id: o.id,
                    level_id: level.id,
                    kind: f.kind,
                    item_id: o.item_id.clone(),
                    room_id,
                    point: o.point,
                    rotation_deg: o.rotation_deg,
                    size: o.size,
                    elevation: o.elevation,
                    wall_id: o.wall.as_ref().map(|a| a.wall_id),
                    connections: connections(o),
                    warnings: warnings(level, &p.wall_types, o),
                });
            }
        }
        Ok(ListOutput { fixtures })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(PlumbFixturePlace)?;
    reg.register_mutation(PlumbFixtureUpdate)?;
    reg.register_mutation(PlumbFixtureDelete)?;
    reg.register_query(PlumbFixtureList)?;
    Ok(())
}
