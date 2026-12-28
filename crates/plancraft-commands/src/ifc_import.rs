//! Import IFC (S12.3) : `import.ifc` lit un fichier IFC4 ou IFC 4.3 et reconstruit niveaux,
//! murs, dalles, portes, fenêtres et pièces éditables, dans un nouveau projet ou dans le projet
//! ouvert (fusion). Les objets non reconstructibles deviennent des objets maillés posés,
//! listés dans le rapport par classe IFC (REQ-07, REQ-09).
//!
//! Les identifiants des objets créés sont tirés d'un identifiant d'import (`import_id`), noté
//! dans l'historique : le rejeu recrée les mêmes objets. `import.ifc.restore` remet le projet
//! tel qu'avant une fusion (annulation).

use std::collections::BTreeMap;
use std::sync::Arc;

use plancraft_geom::rooms::{overlap_area, region_area};
use plancraft_io::ifc::read::{self as ifc_read, ClassCount, MeshIn, ReadError, SpaceIn, Storey};
use plancraft_io::mesh::{self, Material, Model3, Node, Primitive};
use plancraft_model::{
    derived_id, sha256_hex, Asset, FloorType, ImportedItem, Layer, LayerFunction, Level, LevelKind,
    MaterialLicense, Opening, OpeningKind, PlacedObject, Project, ProjectId, Room, RoomState,
    RoomUsage, Slab, SlabBasis, SlabOpening, SlabOpeningUsage, Wall, WallAlignment, WallCategory,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::file::Nothing;
use crate::project::{NewInput, ProjectNew, Workspace};
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Registry, Session};

/// Hauteur d'étage d'un niveau sans étage au-dessus ni mur, en mm.
const DEFAULT_STOREY_HEIGHT: f64 = 2500.0;
/// Épaisseur de plancher d'un niveau sans dalle, en mm.
const DEFAULT_FLOOR_THICKNESS: f64 = 200.0;
/// Part du recouvrement au-delà de laquelle deux contours désignent la même chose.
const SAME_SHAPE: f64 = 0.95;
/// Catégorie de bibliothèque des objets maillés importés.
pub const MESH_CATEGORY: &str = "ifc";

/// Nouveau projet ou fusion dans le projet ouvert.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ImportMode {
    New,
    Merge,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImportInput {
    /// Document où fusionner (mode `merge`) ; absent en mode `new`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc: Option<String>,
    /// Fichier `.ifc` (STEP) lu.
    pub path: String,
    pub mode: ImportMode,
    /// Étage IFC (GlobalId ou nom) → niveau existant où le fusionner. Sans correspondance, un
    /// étage rejoint le niveau existant de même altitude, sinon un nouveau niveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_map: Option<BTreeMap<String, ProjectId>>,
    /// Nom du nouveau projet (mode `new`) ; défaut : nom du projet IFC, sinon du fichier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub name: Option<String>,
    /// Graine des identifiants créés ; notée par l'historique pour le rejeu.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub import_id: Option<ProjectId>,
}

/// Rapport d'import (REQ-09).
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct ImportReport {
    /// Schéma du fichier (`IFC4`, `IFC4X3_ADD2`…).
    pub schema: String,
    /// Millimètres par unité de longueur du fichier (REQ-08).
    pub mm_per_unit: f64,
    /// Objets lus, reconstruits, maillés et ignorés, par classe IFC.
    pub by_class: BTreeMap<String, ClassCount>,
    /// Niveaux qui ont reçu l'import (créés ou complétés), par altitude.
    pub levels: Vec<ProjectId>,
    pub walls: usize,
    pub slabs: usize,
    pub openings: usize,
    pub rooms: usize,
    /// Objets maillés posés.
    pub meshed_objects: usize,
    /// Objets maillés dont le bas était sous le sol de leur niveau, reposés au sol : le modèle n'a
    /// pas de hauteur négative pour un objet de bibliothèque.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub raised_objects: Vec<ProjectId>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ImportOutput {
    /// Document qui a reçu l'import (nouveau en mode `new`).
    pub doc: String,
    pub import_id: ProjectId,
    pub report: ImportReport,
}

/// `import.ifc` : reconstruit une maquette IFC en objets éditables (REQ-01 à REQ-11).
pub struct ImportIfc;
impl CommandInfo for ImportIfc {
    type Input = ImportInput;
    type Output = ImportOutput;
    const NAME: &'static str = "import.ifc";
    const SUMMARY_KEY: &'static str = "import-ifc-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "level_not_found",
        "invalid_ifc",
        "unsupported_schema",
        "file_not_found",
        "io_error",
        "invalid_input",
    ];
    // Lecture et reconstruction d'une grande maquette : servies en tâche.
    const LONG_RUNNING: bool = true;
}

fn invalid(path: &str, detail: &str) -> CommandError {
    CommandError::new(crate::codes::INVALID_INPUT)
        .param("command", ImportIfc::NAME)
        .param("field", path.to_owned())
        .param("detail", detail.to_owned())
        .at(path.to_owned())
}

/// Erreur de lecture en erreur de commande (REQ-10 : ligne fautive).
pub fn read_error(e: ReadError) -> CommandError {
    match e {
        ReadError::Invalid { line, detail } => CommandError::new("invalid_ifc")
            .param("line", line as u64)
            .param("detail", detail)
            .at("/path"),
        ReadError::UnsupportedSchema(schema) => CommandError::new("unsupported_schema")
            .param("schema", schema)
            .at("/path"),
    }
}

/// Identifiants tirés de la graine de l'import.
struct Ids {
    seed: ProjectId,
    n: u32,
}

impl Ids {
    fn next(&mut self) -> ProjectId {
        self.n += 1;
        derived_id(self.seed, self.n, b"ifc-import")
    }
}

fn file_stem(path: &str) -> Option<String> {
    let name = path.rsplit(['/', '\\']).next()?;
    let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
    (!stem.trim().is_empty()).then(|| stem.trim().to_owned())
}

/// Nature d'un niveau d'après son altitude et son rang.
fn level_kind(elevation: f64, first_above_ground: bool) -> LevelKind {
    if elevation < -500.0 {
        LevelKind::Cellar
    } else if first_above_ground {
        LevelKind::GroundFloor
    } else {
        LevelKind::Storey
    }
}

fn unique_name(p: &Project, name: &str) -> String {
    let taken = |n: &str| p.levels.iter().any(|l| l.name.eq_ignore_ascii_case(n));
    if !taken(name) {
        return name.to_owned();
    }
    (2..)
        .map(|i| format!("{name} ({i})"))
        .find(|n| !taken(n))
        .expect("nom libre")
}

fn door_kind(op: Option<&str>) -> OpeningKind {
    match op.unwrap_or("") {
        s if s.starts_with("DOUBLE_DOOR") => OpeningKind::DoubleSwing,
        s if s.starts_with("SLIDING") => OpeningKind::SlidingSurface,
        _ => OpeningKind::Swing,
    }
}

fn window_kind(op: Option<&str>) -> OpeningKind {
    match op.unwrap_or("") {
        s if s.starts_with("DOUBLE_PANEL") || s.starts_with("TRIPLE_PANEL") => OpeningKind::Double,
        _ => OpeningKind::Single,
    }
}

/// Usage d'une pièce reconnu dans un libellé (`bedroom`, `kitchen`…), s'il y en a un.
fn usage_of(s: &SpaceIn) -> Option<RoomUsage> {
    [&s.object_type, &s.long_name, &s.name]
        .into_iter()
        .flatten()
        .find_map(|t| {
            let key = t.trim().to_ascii_lowercase().replace([' ', '-'], "_");
            serde_json::from_value(Value::String(key)).ok()
        })
}

/// Nom d'une pièce : le nom de l'espace, sauf s'il n'est qu'un numéro (`101`) et qu'un nom long
/// existe.
fn space_name(s: &SpaceIn) -> Option<String> {
    let code = |n: &str| !n.chars().any(char::is_alphabetic);
    match (&s.name, &s.long_name) {
        (Some(n), Some(l)) if code(n) => Some(l.clone()),
        (Some(n), _) => Some(n.clone()),
        (None, l) => l.clone(),
    }
}

/// Recouvrement relatif de deux contours : aire commune sur la plus grande des deux aires.
fn same_shape(a: &[Vec<[f64; 2]>], b: &[Vec<[f64; 2]>]) -> f64 {
    let (a, b) = (a.to_vec(), b.to_vec());
    let big = region_area(&a).max(region_area(&b));
    if big <= 0.0 {
        return 0.0;
    }
    overlap_area(&a, &b) / big
}

/// Maillage d'un objet non reconstruit en ressource `.glb` et article de bibliothèque.
/// Maillage normalisé d'un objet, sa taille, son contour, le centre de son emprise au sol (mm,
/// repère du bâtiment) et son nombre de triangles.
type MeshItem = (Model3, [f64; 3], Vec<[f64; 2]>, [f64; 3], u64);

fn mesh_item(m: &MeshIn) -> Option<MeshItem> {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    let mut positions = Vec::with_capacity(m.triangles.len() * 3);
    for p in m.triangles.iter().flatten() {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
        positions.push(crate::imported::from_project(*p));
    }
    if !lo[0].is_finite() {
        return None;
    }
    let indices = (0..positions.len() as u32).collect();
    let model = Model3 {
        nodes: vec![Node {
            name: m.name.clone().unwrap_or_else(|| m.class.clone()),
            primitives: vec![Primitive {
                material: 0,
                positions,
                uvs: Vec::new(),
                indices,
            }],
            children: Vec::new(),
        }],
        materials: vec![Material::default()],
        textures: Vec::new(),
    };
    let triangles = m.triangles.len() as u64;
    let (model, size, outline) = crate::imported::normalize(model);
    let center = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, lo[2]];
    Some((model, size, outline, center, triangles))
}

/// Pose les objets d'un étage IFC dans un niveau.
#[allow(clippy::too_many_arguments)]
fn fill_level(
    p: &mut Project,
    li: usize,
    st: &Storey,
    ids: &mut Ids,
    report: &mut ImportReport,
    assets: &mut Vec<(String, Arc<Vec<u8>>, Asset)>,
    max_triangles: u64,
    source: &str,
    new_level: bool,
) {
    let types = p.wall_types.clone();
    let language = p.language.clone();
    // Murs et baies (REQ-03, REQ-05).
    for w in &st.walls {
        let length = (w.end[0] - w.start[0]).hypot(w.end[1] - w.start[1]);
        let mut openings = Vec::new();
        for o in &w.openings {
            let width = o.width.min(length - o.offset.min(length));
            if width <= 0.0 {
                continue;
            }
            openings.push(Opening {
                id: ids.next(),
                kind: if o.window {
                    window_kind(o.operation.as_deref())
                } else {
                    door_kind(o.operation.as_deref())
                },
                offset: o.offset.max(0.0),
                width,
                height: o.height,
                hinge_side: Default::default(),
                opens_to: Default::default(),
                frame: 0.0,
                sill: o.sill,
                shutter: None,
                setting: None,
                arch: None,
                lintel: None,
            });
            report.openings += 1;
        }
        p.levels[li].walls.push(Wall {
            id: ids.next(),
            start: w.start,
            end: w.end,
            thickness: w.thickness,
            height: w.height.max(1.0),
            alignment: WallAlignment::Center,
            walltype_id: None,
            reference: None,
            category: if w.partition {
                WallCategory::Partition
            } else {
                WallCategory::Wall
            },
            linings: Vec::new(),
            openings,
            niches: Vec::new(),
            contact: Default::default(),
            photos: Vec::new(),
            shape: None,
        });
        report.walls += 1;
    }
    let Project {
        levels,
        floor_types,
        ..
    } = p;
    let level = &mut levels[li];
    // Pièces détectées depuis les murs, nommées d'après les espaces (REQ-06).
    crate::room::detect_level(level, &types, &language);
    let mut named: Vec<ProjectId> = Vec::new();
    for s in &st.spaces {
        let best = level
            .rooms
            .iter()
            .filter(|r| !named.contains(&r.id))
            .map(|r| (same_shape(&s.rings, &r.polygon), r.id))
            .max_by(|a, b| a.0.total_cmp(&b.0));
        let name = space_name(s);
        let usage = usage_of(s);
        match best.filter(|(share, _)| *share >= 0.5) {
            Some((_, id)) => {
                let room = level.rooms.iter_mut().find(|r| r.id == id).expect("pièce");
                if let Some(n) = name {
                    room.name = n;
                }
                if usage.is_some() {
                    room.usage = usage;
                }
                named.push(id);
            }
            None => {
                // Espace sans murs autour : pièce non fermée, à son contour.
                level.room_counter += 1;
                let id = crate::room::room_id(level.id, level.room_counter);
                level.rooms.push(Room {
                    id,
                    name: name.unwrap_or_else(|| {
                        let mut params = serde_json::Map::new();
                        params.insert("n".into(), level.room_counter.into());
                        crate::i18n::translate(&language, "room-default-name", &params)
                    }),
                    usage,
                    color: None,
                    polygon: s.rings.clone(),
                    state: RoomState::NotClosed,
                    ceiling: None,
                    label_point: None,
                    lot_id: None,
                });
                named.push(id);
            }
        }
        report.rooms += 1;
    }
    // Dalles (REQ-04) : plancher du niveau si le contour est l'emprise des murs, plancher de
    // pièce s'il est celui d'une pièce, libre sinon.
    let fp = plancraft_geom::slabs::footprint(&level.walls, &types);
    // Niveau créé : épaisseur de plancher de la dalle d'emprise (sinon de la première dalle).
    if new_level {
        let main = st
            .slabs
            .iter()
            .find(|s| same_shape(&s.rings, &fp) >= SAME_SHAPE)
            .or(st.slabs.first());
        if let Some(s) = main {
            level.floor_thickness = s.thickness;
        }
    }
    // Plancher du niveau déjà présent (vide ou non) : repris une seule fois par l'import.
    let mut level_claimed = false;
    for s in &st.slabs {
        let floortype_id = if (s.thickness - level.floor_thickness).abs() > 0.5 {
            Some(floor_type(floor_types, s.thickness, ids, &language))
        } else {
            None
        };
        let existing = level.slabs.iter().position(|x| x.basis == SlabBasis::Level);
        if !level_claimed && same_shape(&s.rings, &fp) >= SAME_SHAPE {
            level_claimed = true;
            match existing {
                Some(i) => {
                    let x = &mut level.slabs[i];
                    x.offset = s.top;
                    x.floortype_id = floortype_id;
                }
                None => level.slabs.push(Slab {
                    id: Slab::for_level(level.id).id,
                    basis: SlabBasis::Level,
                    floortype_id,
                    offset: s.top,
                    polygon: fp.clone(),
                }),
            }
        } else {
            let (basis, polygon) = match level.rooms.iter().find(|r| {
                same_shape(&s.rings, &r.polygon) >= SAME_SHAPE
                    && !level
                        .slabs
                        .iter()
                        .any(|x| x.basis == SlabBasis::Room { room_id: r.id })
            }) {
                Some(r) => (SlabBasis::Room { room_id: r.id }, r.polygon.clone()),
                None => (SlabBasis::Free, s.rings.clone()),
            };
            level.slabs.push(Slab {
                id: ids.next(),
                basis,
                floortype_id,
                offset: s.top,
                polygon,
            });
        }
        for h in &s.holes {
            if h.len() >= 3 {
                level.slab_openings.push(SlabOpening {
                    id: ids.next(),
                    polygon: h.clone(),
                    usage: SlabOpeningUsage::Void,
                    guard: None,
                });
            }
        }
        report.slabs += 1;
    }
    crate::slab::sync_level(level, &types);
    // Objets maillés (REQ-07).
    let elevation = level.elevation;
    for m in &st.meshes {
        let Some((model, size, outline, center, triangles)) = mesh_item(m) else {
            continue;
        };
        if triangles > max_triangles {
            continue;
        }
        let glb = Arc::new(mesh::write_glb(&model));
        let asset_id = sha256_hex(&glb);
        let item_id = format!("{}{}", crate::imported::PREFIX, ids.next());
        let name = m.name.clone().unwrap_or_else(|| m.class.clone());
        assets.push((
            asset_id.clone(),
            glb.clone(),
            Asset {
                media_type: crate::imported::GLB_MEDIA_TYPE.into(),
                size: glb.len() as u64,
                name: Some(format!("{name}.glb")),
            },
        ));
        p.imported_items.push(ImportedItem {
            id: item_id.clone(),
            name,
            category: MESH_CATEGORY.into(),
            size,
            asset_id,
            triangles,
            outline,
            license: MaterialLicense {
                spdx: "NOASSERTION".into(),
                author: source.to_owned(),
                source_url: String::new(),
            },
        });
        let level = &mut p.levels[li];
        let id = ids.next();
        let bottom = center[2] - elevation;
        if bottom < -0.5 {
            report.raised_objects.push(id);
        }
        level.objects.push(PlacedObject {
            id,
            item_id,
            point: [center[0], center[1]],
            elevation: bottom.max(0.0),
            rotation_deg: 0.0,
            size,
            wall: None,
        });
        report.meshed_objects += 1;
    }
}

/// Type de plancher d'une épaisseur donnée (une couche de béton), créé au besoin.
fn floor_type(
    types: &mut Vec<FloorType>,
    thickness: f64,
    ids: &mut Ids,
    language: &str,
) -> ProjectId {
    let t = (thickness * 10.0).round() / 10.0;
    if let Some(f) = types
        .iter()
        .find(|f| f.layers.len() == 1 && (f.thickness() - t).abs() < 0.05)
    {
        return f.id;
    }
    let id = ids.next();
    types.push(FloorType {
        id,
        name: {
            let mut params = serde_json::Map::new();
            params.insert("t".into(), t.into());
            crate::i18n::translate(language, "import-ifc-floortype-name", &params)
        },
        name_key: None,
        layers: vec![Layer {
            material_id: "concrete".into(),
            thickness: t,
            function: LayerFunction::Structure,
            load_bearing: true,
        }],
    });
    id
}

/// Niveau existant qui reçoit un étage IFC en fusion : correspondance donnée, sinon niveau dont
/// la tranche d'altitude contient celle de l'étage.
fn target_level(
    p: &Project,
    st: &Storey,
    map: Option<&BTreeMap<String, ProjectId>>,
) -> Result<Option<usize>, CommandError> {
    let keys = [Some(&st.global_id), st.name.as_ref()];
    if let Some(id) = map.and_then(|m| keys.into_iter().flatten().find_map(|k| m.get(k))) {
        return p
            .levels
            .iter()
            .position(|l| l.id == *id)
            .map(Some)
            .ok_or_else(|| crate::wall::level_not_found(*id).at("/level_map"));
    }
    Ok(p.levels.iter().position(|l| {
        (l.elevation - st.elevation).abs() < 1.0
            || (st.elevation > l.elevation && st.elevation < l.top() - 1.0)
    }))
}

impl Mutation<Workspace> for ImportIfc {
    fn run(
        &self,
        input: ImportInput,
        ws: &mut Workspace,
    ) -> Result<Done<ImportOutput>, CommandError> {
        match (input.mode, &input.doc) {
            (ImportMode::Merge, None) => return Err(invalid("/doc", "doc_required")),
            (ImportMode::New, Some(_)) => return Err(invalid("/doc", "doc_not_allowed")),
            _ => {}
        }
        if let Some(doc) = &input.doc {
            ws.doc(doc)?;
        }
        ws.progress(0, "import-ifc-progress")?;
        let bytes = ws
            .env()
            .read_file(&input.path)
            .map_err(|e| e.into_command_error())?;
        let mut cancelled = None;
        let import = {
            let ws: &Workspace = ws;
            ifc_read::read(&bytes, &mut |done, total| {
                if cancelled.is_none() {
                    let pct = (done * 60 / total.max(1)) as u8;
                    if let Err(e) = ws.progress(pct, "import-ifc-progress") {
                        cancelled = Some(e);
                    }
                }
            })
        };
        if let Some(e) = cancelled {
            return Err(e);
        }
        let import = import.map_err(read_error)?;
        ws.progress(60, "import-ifc-progress")?;
        let seed = input.import_id.unwrap_or_else(|| ws.new_id());
        let mut ids = Ids { seed, n: 0 };
        let source = input
            .path
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(&input.path)
            .to_owned();
        // Document visé.
        let doc = match input.mode {
            ImportMode::Merge => input.doc.clone().expect("doc vérifié"),
            ImportMode::New => {
                let name = input
                    .name
                    .clone()
                    .or_else(|| import.project_name.clone())
                    .or_else(|| file_stem(&input.path))
                    .unwrap_or_else(|| "IFC".to_owned());
                let out = ProjectNew.run(
                    NewInput {
                        name,
                        country: None,
                        language: None,
                        template_id: None,
                        levels: None,
                        units: None,
                    },
                    ws,
                )?;
                // Niveaux de la maquette seulement.
                ws.doc_mut(&out.doc)?.project.levels.clear();
                out.doc
            }
        };
        let max_triangles = ws.max_model_triangles;
        let d = ws.doc_mut(&doc)?;
        let before = Restore {
            doc: doc.clone(),
            levels: d.project.levels.clone(),
            floor_types: d.project.floor_types.clone(),
            imported_items: d.project.imported_items.clone(),
        };
        let p = &mut d.project;
        let mut report = ImportReport {
            schema: import.schema.clone(),
            mm_per_unit: import.mm_per_unit,
            by_class: import.report.clone(),
            ..ImportReport::default()
        };
        let mut assets = Vec::new();
        // Niveaux (REQ-02) : repris ou créés, par altitude croissante.
        let mut targets: Vec<(usize, bool)> = Vec::new();
        let mut above_ground = p.levels.iter().any(|l| l.elevation >= -500.0);
        for (k, st) in import.storeys.iter().enumerate() {
            let found = match input.mode {
                ImportMode::Merge => target_level(p, st, input.level_map.as_ref())?,
                ImportMode::New => None,
            };
            if let Some(i) = found {
                targets.push((i, false));
                continue;
            }
            let next = import.storeys[k + 1..]
                .iter()
                .map(|s| s.elevation)
                .chain(p.levels.iter().map(|l| l.elevation))
                .filter(|e| *e > st.elevation + 1.0)
                .fold(f64::INFINITY, f64::min);
            let walls = st.walls.iter().map(|w| w.height).fold(0.0, f64::max);
            let storey_height = if next.is_finite() {
                next - st.elevation
            } else if walls > 0.0 {
                walls
            } else {
                DEFAULT_STOREY_HEIGHT
            };
            let first = !above_ground && st.elevation >= -500.0;
            above_ground |= first;
            let id = ids.next();
            let name = st.name.clone().unwrap_or_else(|| {
                let mut params = serde_json::Map::new();
                params.insert("n".into(), (p.levels.len() + 1).into());
                crate::i18n::translate(&p.language, "import-ifc-level-name", &params)
            });
            p.levels.push(Level {
                id,
                name: unique_name(p, &name),
                kind: level_kind(st.elevation, first),
                elevation: st.elevation,
                storey_height,
                floor_thickness: DEFAULT_FLOOR_THICKNESS,
                walls: Vec::new(),
                rooms: Vec::new(),
                room_counter: 0,
                slabs: Vec::new(),
                slab_openings: Vec::new(),
                stairs: Vec::new(),
                electrical_devices: Vec::new(),
                objects: Vec::new(),
                underlays: Vec::new(),
                takeoff_shapes: Vec::new(),
                pipes: Vec::new(),
                cabinets: Vec::new(),
                roofs: Vec::new(),
                worktops: Vec::new(),
                appliances: Vec::new(),
                sketch_blocks: Vec::new(),
                guides: Vec::new(),
                boxings: Vec::new(),
                roof_attachments: Vec::new(),
                drop_ceilings: Vec::new(),
                hvac: Vec::new(),
                railings: Vec::new(),
                floor_layouts: Vec::new(),
                wall_finish_zones: Vec::new(),
            });
            targets.push((p.levels.len() - 1, true));
        }
        for (st, (li, new_level)) in import.storeys.iter().zip(&targets) {
            fill_level(
                p,
                *li,
                st,
                &mut ids,
                &mut report,
                &mut assets,
                max_triangles,
                &source,
                *new_level,
            );
            let id = p.levels[*li].id;
            if !report.levels.contains(&id) {
                report.levels.push(id);
            }
        }
        p.levels.sort_by(|a, b| a.elevation.total_cmp(&b.elevation));
        for (asset_id, bytes, asset) in assets {
            d.assets.entry(asset_id.clone()).or_insert(bytes);
            d.project.assets.entry(asset_id).or_insert(asset);
        }
        crate::imported::cache(d);
        ws.progress(100, "import-ifc-progress")?;
        let inverse = match input.mode {
            ImportMode::New => Inverse::new(
                crate::file::ProjectClose::NAME,
                serde_json::json!({ "doc": doc }),
            ),
            ImportMode::Merge => Inverse::new(ImportIfcRestore::NAME, before),
        };
        Ok(Done {
            output: ImportOutput {
                doc,
                import_id: seed,
                report,
            },
            inverse,
        })
    }

    /// Rejeu : même graine d'identifiants, donc mêmes objets.
    fn recorded_input(&self, input: &Value, output: &ImportOutput) -> Value {
        let mut v = input.clone();
        v["import_id"] = Value::String(output.import_id.to_string());
        v
    }
}

/// Entrée de `import.ifc.restore` : état du projet à remettre.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Restore {
    pub doc: String,
    pub levels: Vec<Level>,
    pub floor_types: Vec<FloorType>,
    pub imported_items: Vec<ImportedItem>,
}

/// `import.ifc.restore` : remet niveaux, types de planchers et objets importés tels qu'avant
/// une fusion (annulation de `import.ifc`). Les ressources ajoutées restent dans le projet.
pub struct ImportIfcRestore;
impl CommandInfo for ImportIfcRestore {
    type Input = Restore;
    type Output = Nothing;
    const NAME: &'static str = "import.ifc.restore";
    const SUMMARY_KEY: &'static str = "import-ifc-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found"];
}

impl Mutation<Workspace> for ImportIfcRestore {
    fn run(&self, input: Restore, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let levels = std::mem::replace(&mut p.levels, input.levels);
        let floor_types = std::mem::replace(&mut p.floor_types, input.floor_types);
        let imported_items = std::mem::replace(&mut p.imported_items, input.imported_items);
        Ok(Done {
            output: Nothing {},
            inverse: Inverse::new(
                Self::NAME,
                Restore {
                    doc: input.doc,
                    levels,
                    floor_types,
                    imported_items,
                },
            ),
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(ImportIfc)?;
    reg.register_mutation(ImportIfcRestore)
}
