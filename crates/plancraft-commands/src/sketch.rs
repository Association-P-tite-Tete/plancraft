//! Esquisse par blocs de pièces (S13.6) : `sketch.create`, `sketch.update`, `sketch.delete`,
//! `sketch.restore`, `sketch.list` et `sketch.convert` ; trait à main levée reconnu en mur ou en
//! cloison (S14.16) : `sketch.recognize`.
//!
//! Un bloc est le contour intérieur d'une future pièce, avec un nom et un usage. Les blocs se
//! posent et se déplacent en s'accrochant aux côtés des blocs voisins (REQ-03), puis
//! `sketch.convert` les remplace par des murs extérieurs, des cloisons et des pièces nommées
//! ([`plancraft_geom::sketch`] : les blocs gardent leurs dimensions intérieures, REQ-05).
//!
//! Le domaine s'appelle `sketch` : `block.*` désigne déjà la bibliothèque de blocs de
//! l'utilisateur (S14.5).

use plancraft_geom::sketch::{self as geom, Block, SketchError};
use plancraft_model::{Level, Project, ProjectId, RoomUsage, SketchBlock, WallAlignment};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::file::Nothing;
use crate::project::Workspace;
use crate::room::{CommandSequence, SequenceInput};
use crate::view::DEFAULT_VIEW;
use crate::visibility::Trade;
use crate::wall::{level_not_found, CreateInput, WallCreate};
use crate::{CommandError, CommandInfo, Done, Example, Inverse, Mutation, Query, Registry};

/// Tolérance d'accrochage par défaut des côtés des blocs, en mm (REQ-03).
pub const DEFAULT_SNAP: f64 = 100.0;

fn block_not_found(id: ProjectId) -> CommandError {
    CommandError::new("block_not_found")
        .param("block_id", id.to_string())
        .at("/block_id")
}

/// Nom sans les espaces autour ; vide, il est refusé.
fn block_name(name: &str) -> Result<String, CommandError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(CommandError::new("invalid_input")
            .param("reason", "empty_name")
            .at("/name"));
    }
    Ok(name.to_owned())
}

fn invalid_polygon(path: &str) -> CommandError {
    CommandError::new("invalid_polygon").at(path)
}

fn level_mut(p: &mut Project, id: ProjectId) -> Result<&mut Level, CommandError> {
    p.levels
        .iter_mut()
        .find(|l| l.id == id)
        .ok_or_else(|| level_not_found(id))
}

/// Niveau et rang d'un bloc.
fn find(p: &Project, id: ProjectId) -> Result<(usize, usize), CommandError> {
    p.levels
        .iter()
        .enumerate()
        .find_map(|(li, l)| {
            l.sketch_blocks
                .iter()
                .position(|b| b.id == id)
                .map(|bi| (li, bi))
        })
        .ok_or_else(|| block_not_found(id))
}

/// Contour contrôlé puis accroché aux autres blocs du niveau.
fn place(
    level: &Level,
    except: Option<ProjectId>,
    points: &[[f64; 2]],
    snap: Option<f64>,
) -> Result<Vec<[f64; 2]>, CommandError> {
    if !geom::is_orthogonal(points) || points.iter().flatten().any(|x| !x.is_finite()) {
        return Err(invalid_polygon("/points"));
    }
    let tolerance = snap.unwrap_or(DEFAULT_SNAP);
    if tolerance.is_nan() || tolerance < 0.0 {
        return Err(CommandError::new("invalid_input").at("/snap"));
    }
    let others: Vec<Vec<[f64; 2]>> = level
        .sketch_blocks
        .iter()
        .filter(|b| Some(b.id) != except)
        .map(|b| b.polygon.clone())
        .collect();
    let d = if tolerance > 0.0 {
        geom::snap(points, &others, tolerance)
    } else {
        [0.0, 0.0]
    };
    Ok(points.iter().map(|p| [p[0] + d[0], p[1] + d[1]]).collect())
}

fn restore(doc: &str, level_id: ProjectId, blocks: Vec<SketchBlock>) -> Inverse {
    Inverse::new(
        SketchRestore::NAME,
        RestoreInput {
            doc: doc.to_owned(),
            level_id,
            blocks,
        },
    )
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct BlockOutput {
    pub block_id: ProjectId,
    /// Contour posé, après accrochage.
    pub points: Vec<[f64; 2]>,
    /// Surface intérieure du bloc, en mm² (REQ-02).
    pub area_mm2: f64,
}

// --- sketch.create ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateBlockInput {
    /// Document visé.
    pub doc: String,
    /// Niveau de l'esquisse.
    pub level_id: ProjectId,
    /// Contour intérieur de la pièce `[x, y]` en mm, côtés horizontaux ou verticaux (au moins
    /// 4 sommets).
    #[schemars(length(min = 4))]
    pub points: Vec<[f64; 2]>,
    /// Nom de la pièce (« Séjour »).
    #[schemars(length(min = 1))]
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<RoomUsage>,
    /// Distance en mm sous laquelle les côtés se posent sur ceux des blocs voisins (défaut 100 ;
    /// 0 : pas d'accrochage).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub snap: Option<f64>,
    /// Identifiant imposé (rejeu) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_id: Option<ProjectId>,
}

pub struct SketchCreate;
impl CommandInfo for SketchCreate {
    type Input = CreateBlockInput;
    type Output = BlockOutput;
    const NAME: &'static str = "sketch.create";
    const SUMMARY_KEY: &'static str = "sketch-create-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "level_not_found",
        "invalid_polygon",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for SketchCreate {
    fn run(
        &self,
        input: CreateBlockInput,
        ws: &mut Workspace,
    ) -> Result<Done<BlockOutput>, CommandError> {
        let name = block_name(&input.name)?;
        let id = input.block_id.unwrap_or_else(|| ws.new_id());
        let p = &mut ws.doc_mut(&input.doc)?.project;
        if find(p, id).is_ok() {
            return Err(CommandError::new("invalid_input")
                .param("reason", "id_taken")
                .at("/block_id"));
        }
        let level = level_mut(p, input.level_id)?;
        let points = place(level, None, &input.points, input.snap)?;
        let before = level.sketch_blocks.clone();
        let area_mm2 = geom::area(&points);
        level.sketch_blocks.push(SketchBlock {
            id,
            name,
            polygon: points.clone(),
            usage: input.usage,
        });
        Ok(Done {
            output: BlockOutput {
                block_id: id,
                points,
                area_mm2,
            },
            inverse: restore(&input.doc, input.level_id, before),
        })
    }

    fn recorded_input(&self, input: &Value, output: &BlockOutput) -> Value {
        let mut v = input.clone();
        v["block_id"] = output.block_id.to_string().into();
        v
    }
}

// --- sketch.update ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateBlockInput {
    /// Document visé.
    pub doc: String,
    pub block_id: ProjectId,
    /// Nouveau contour (déplacement, redimensionnement), accroché comme à la création.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 4))]
    pub points: Option<Vec<[f64; 2]>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub name: Option<String>,
    /// Usage ; `null` l'efface.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::template::present"
    )]
    #[schemars(with = "Option<RoomUsage>")]
    pub usage: Option<Option<RoomUsage>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    pub snap: Option<f64>,
}

pub struct SketchUpdate;
impl CommandInfo for SketchUpdate {
    type Input = UpdateBlockInput;
    type Output = BlockOutput;
    const NAME: &'static str = "sketch.update";
    const SUMMARY_KEY: &'static str = "sketch-update-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "block_not_found",
        "invalid_polygon",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for SketchUpdate {
    fn run(
        &self,
        input: UpdateBlockInput,
        ws: &mut Workspace,
    ) -> Result<Done<BlockOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, bi) = find(p, input.block_id)?;
        let name = input.name.as_deref().map(block_name).transpose()?;
        let level = &mut p.levels[li];
        let points = match &input.points {
            Some(pts) => Some(place(level, Some(input.block_id), pts, input.snap)?),
            None => None,
        };
        let before = level.sketch_blocks.clone();
        let b = &mut level.sketch_blocks[bi];
        if let Some(pts) = points {
            b.polygon = pts;
        }
        if let Some(n) = name {
            b.name = n;
        }
        if let Some(u) = input.usage {
            b.usage = u;
        }
        Ok(Done {
            output: BlockOutput {
                block_id: b.id,
                points: b.polygon.clone(),
                area_mm2: geom::area(&b.polygon),
            },
            inverse: restore(&input.doc, level.id, before),
        })
    }
}

// --- sketch.delete ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteBlockInput {
    /// Document visé.
    pub doc: String,
    pub block_id: ProjectId,
}

pub struct SketchDelete;
impl CommandInfo for SketchDelete {
    type Input = DeleteBlockInput;
    type Output = Nothing;
    const NAME: &'static str = "sketch.delete";
    const SUMMARY_KEY: &'static str = "sketch-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "block_not_found"];
}

impl Mutation<Workspace> for SketchDelete {
    fn run(
        &self,
        input: DeleteBlockInput,
        ws: &mut Workspace,
    ) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, bi) = find(p, input.block_id)?;
        let level = &mut p.levels[li];
        let before = level.sketch_blocks.clone();
        level.sketch_blocks.remove(bi);
        Ok(Done {
            output: Nothing {},
            inverse: restore(&input.doc, level.id, before),
        })
    }
}

// --- sketch.restore --------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé.
    pub doc: String,
    pub level_id: ProjectId,
    /// Blocs du niveau à remettre, tels quels.
    pub blocks: Vec<SketchBlock>,
}

pub struct SketchRestore;
impl CommandInfo for SketchRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "sketch.restore";
    const SUMMARY_KEY: &'static str = "sketch-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

impl Mutation<Workspace> for SketchRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let level = level_mut(p, input.level_id)?;
        let before = std::mem::replace(&mut level.sketch_blocks, input.blocks);
        Ok(Done {
            output: Nothing {},
            inverse: restore(&input.doc, input.level_id, before),
        })
    }
}

// --- sketch.list -----------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Document visé.
    pub doc: String,
    /// Niveau ; par défaut tous.
    #[serde(default)]
    pub level_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct BlockInfo {
    pub block_id: ProjectId,
    pub level_id: ProjectId,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usage: Option<RoomUsage>,
    pub points: Vec<[f64; 2]>,
    pub area_mm2: f64,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    pub blocks: Vec<BlockInfo>,
    /// Surface totale des blocs listés, en mm².
    pub total_mm2: f64,
}

pub struct SketchList;
impl CommandInfo for SketchList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "sketch.list";
    const SUMMARY_KEY: &'static str = "sketch-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

impl Query<Workspace> for SketchList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        if let Some(id) = input.level_id {
            if !p.levels.iter().any(|l| l.id == id) {
                return Err(level_not_found(id));
            }
        }
        let blocks: Vec<BlockInfo> = p
            .levels
            .iter()
            .filter(|l| input.level_id.is_none_or(|id| id == l.id))
            .flat_map(|l| {
                l.sketch_blocks.iter().map(|b| BlockInfo {
                    block_id: b.id,
                    level_id: l.id,
                    name: b.name.clone(),
                    usage: b.usage,
                    points: b.polygon.clone(),
                    area_mm2: geom::area(&b.polygon),
                })
            })
            .collect();
        let total_mm2 = blocks.iter().map(|b| b.area_mm2).sum();
        Ok(ListOutput { blocks, total_mm2 })
    }
}

// --- sketch.convert --------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConvertInput {
    /// Document visé.
    pub doc: String,
    /// Niveau des blocs.
    pub level_id: ProjectId,
    /// Blocs à convertir ; par défaut tous ceux du niveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_ids: Option<Vec<ProjectId>>,
    /// Type des murs extérieurs ; par défaut des murs de l'épaisseur des préférences du projet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exterior_type_id: Option<ProjectId>,
    /// Type des cloisons ; par défaut la cloison 72/48.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub partition_type_id: Option<ProjectId>,
    /// Identifiants imposés des murs créés, dans l'ordre de la sortie (rejeu).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall_ids: Option<Vec<ProjectId>>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ConvertOutput {
    /// Murs créés : murs extérieurs puis cloisons.
    pub walls: Vec<ProjectId>,
    /// Pièces des blocs, dans l'ordre des blocs convertis.
    pub rooms: Vec<ProjectId>,
}

pub struct SketchConvert;
impl CommandInfo for SketchConvert {
    type Input = ConvertInput;
    type Output = ConvertOutput;
    const NAME: &'static str = "sketch.convert";
    const SUMMARY_KEY: &'static str = "sketch-convert-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "level_not_found",
        "block_not_found",
        "blocks_overlap",
        "invalid_polygon",
        "walltype_not_found",
        "wall_too_short",
    ];
}

fn wall_type(p: &Project, id: ProjectId, path: &str) -> Result<f64, CommandError> {
    p.wall_types
        .iter()
        .find(|t| t.id == id)
        .map(|t| t.thickness())
        .ok_or_else(|| {
            CommandError::new("walltype_not_found")
                .param("walltype_id", id.to_string())
                .at(path)
        })
}

fn centroid(poly: &[[f64; 2]]) -> [f64; 2] {
    // Centre d'une case intérieure : milieu du premier côté décalé vers l'intérieur.
    let mut q = poly.to_vec();
    if plancraft_geom::signed_area(&q) < 0.0 {
        q.reverse();
    }
    let (a, b) = (q[0], q[1]);
    let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    let len = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
    let left = [-(b[1] - a[1]) / len, (b[0] - a[0]) / len];
    [mid[0] + left[0] * 10.0, mid[1] + left[1] * 10.0]
}

fn inside(poly: &[[f64; 2]], q: [f64; 2]) -> bool {
    let mut c = false;
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + n - 1) % n]);
        if (a[1] > q[1]) != (b[1] > q[1]) {
            let x = a[0] + (q[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1]);
            if q[0] < x {
                c = !c;
            }
        }
    }
    c
}

impl Mutation<Workspace> for SketchConvert {
    fn run(
        &self,
        input: ConvertInput,
        ws: &mut Workspace,
    ) -> Result<Done<ConvertOutput>, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        let level = p
            .levels
            .iter()
            .find(|l| l.id == input.level_id)
            .ok_or_else(|| level_not_found(input.level_id))?;
        let chosen: Vec<SketchBlock> = match &input.block_ids {
            None => level.sketch_blocks.clone(),
            Some(ids) => ids
                .iter()
                .enumerate()
                .map(|(i, id)| {
                    level
                        .sketch_blocks
                        .iter()
                        .find(|b| b.id == *id)
                        .cloned()
                        .ok_or_else(|| block_not_found(*id).at(format!("/block_ids/{i}")))
                })
                .collect::<Result<_, _>>()?,
        };
        if chosen.is_empty() {
            return Err(block_not_found(ProjectId::nil()).at("/block_ids"));
        }
        let partition_type = input.partition_type_id.unwrap_or_else(|| {
            crate::partition::DEFAULT_PARTITION_TYPE
                .parse()
                .expect("identifiant fixe valide")
        });
        let partition = wall_type(p, partition_type, "/partition_type_id")?;
        let exterior = match input.exterior_type_id {
            Some(id) => Some((id, wall_type(p, id, "/exterior_type_id")?)),
            None => None,
        };
        let blocks: Vec<Block<ProjectId>> = chosen
            .iter()
            .map(|b| Block {
                key: b.id,
                polygon: b.polygon.clone(),
            })
            .collect();
        let layout = geom::convert(&blocks, partition).map_err(|e| match e {
            SketchError::InvalidPolygon(id) => {
                invalid_polygon("/block_ids").param("block_id", id.to_string())
            }
            SketchError::Overlap(pairs) => CommandError::new("blocks_overlap")
                .param(
                    "block_ids",
                    pairs
                        .iter()
                        .flat_map(|(a, b)| [a.to_string(), b.to_string()])
                        .collect::<Vec<_>>()
                        .join(", "),
                )
                .at("/block_ids"),
        })?;
        let before_blocks = level.sketch_blocks.clone();
        let before_rooms = (level.rooms.clone(), level.room_counter);
        let mut ids = input.wall_ids.clone().unwrap_or_default().into_iter();
        let mut take = |n: usize| -> Option<Vec<ProjectId>> {
            let v: Vec<ProjectId> = ids.by_ref().take(n).collect();
            (v.len() == n).then_some(v)
        };
        let mut walls = Vec::new();
        let mut inverses = Vec::new();
        // Murs extérieurs : le contour est leur face intérieure, le corps à l'extérieur.
        for ring in &layout.exterior {
            let done = WallCreate.run(
                CreateInput {
                    doc: input.doc.clone(),
                    level_id: input.level_id,
                    points: ring.clone(),
                    closed: Some(true),
                    thickness: exterior.map(|e| e.1),
                    height: None,
                    alignment: Some(WallAlignment::Left),
                    wall_ids: take(ring.len()),
                },
                ws,
            )?;
            if let Some((type_id, _)) = exterior {
                let p = &mut ws.doc_mut(&input.doc)?.project;
                for w in level_mut(p, input.level_id)?
                    .walls
                    .iter_mut()
                    .filter(|w| done.output.wall_ids.contains(&w.id))
                {
                    w.walltype_id = Some(type_id);
                }
            }
            walls.extend(done.output.wall_ids);
            inverses.push(done.inverse);
        }
        // Cloisons sur les axes calculés, sans accrochage (déjà posées sur les faces).
        for [a, b] in &layout.partitions {
            let done = crate::partition::PartitionCreate.run(
                crate::partition::PartitionInput {
                    doc: input.doc.clone(),
                    level_id: input.level_id,
                    points: vec![*a, *b],
                    partitiontype_id: Some(partition_type),
                    snap: Some(0.0),
                    wall_ids: take(1),
                    ..Default::default()
                },
                ws,
            )?;
            walls.extend(done.output.wall_ids);
            inverses.push(done.inverse);
        }
        // Pièces détectées tout de suite, nommées d'après leur bloc ; les blocs convertis
        // quittent l'esquisse.
        let d = ws.doc_mut(&input.doc)?;
        let types = d.project.wall_types.clone();
        let language = d.project.language.clone();
        let level = level_mut(&mut d.project, input.level_id)?;
        crate::room::detect_level(level, &types, &language);
        let mut rooms = Vec::new();
        for (key, poly) in &layout.blocks {
            let b = chosen.iter().find(|b| b.id == *key).expect("bloc converti");
            let c = centroid(poly);
            if let Some(r) = level
                .rooms
                .iter_mut()
                .find(|r| r.polygon.first().is_some_and(|outer| inside(outer, c)))
            {
                r.name = b.name.clone();
                r.usage = b.usage;
                rooms.push(r.id);
            }
        }
        level
            .sketch_blocks
            .retain(|b| !chosen.iter().any(|c| c.id == b.id));
        inverses.reverse();
        inverses.push(restore(&input.doc, input.level_id, before_blocks));
        // Pièces d'avant la commande : détectées ici, elles échappent au suivi automatique.
        inverses.push(Inverse::new(
            crate::room::RoomRestore::NAME,
            crate::room::RestoreInput {
                doc: input.doc.clone(),
                level_id: input.level_id,
                rooms: before_rooms.0,
                room_counter: before_rooms.1,
            },
        ));
        Ok(Done {
            output: ConvertOutput { walls, rooms },
            inverse: Inverse::new(
                CommandSequence::NAME,
                SequenceInput {
                    doc: input.doc,
                    steps: inverses,
                },
            ),
        })
    }

    fn recorded_input(&self, input: &Value, output: &ConvertOutput) -> Value {
        let mut v = input.clone();
        v["wall_ids"] = serde_json::to_value(&output.walls).expect("identifiants");
        v
    }
}

// --- sketch.recognize (S14.16) ---------------------------------------------------------------

/// Accroche d'une extrémité du trait à celle d'un mur, en mm (S14.16/REQ-03).
pub const RECOGNIZE_SNAP: f64 = 150.0;
/// Pas de la longueur proposée, en mm (S14.16/REQ-04).
const LENGTH_STEP: f64 = 10.0;
/// Un segment proposé qui longe d'au moins autant un mur, à moins de la moitié de son axe, le double.
const OVERLAP: f64 = 100.0;

/// Élément que le trait représente.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum StrokeKind {
    /// Mur
    #[default]
    Wall,
    /// Cloison
    Partition,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RecognizeInput {
    /// Document visé.
    pub doc: String,
    /// Niveau sur lequel le trait est tracé.
    pub level_id: ProjectId,
    /// Points du trait `[x, y]` en mm, du départ à l'arrivée.
    #[schemars(length(max = 100000))]
    pub points: Vec<[f64; 2]>,
    /// Élément représenté : `wall` (défaut) ou `partition`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<StrokeKind>,
    /// Distance en mm sous laquelle une extrémité rejoint celle d'un mur (150 par défaut, et au
    /// plus) ; 0 : ni accroche ni angle redressé.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0, max = 150.0))]
    pub snap: Option<f64>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Snapped {
    pub start: bool,
    pub end: bool,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct RecognizeOutput {
    /// Commande qui crée l'élément : `wall.create` ou `partition.create`.
    pub command: String,
    /// Entrée à lui passer, telle quelle.
    pub input: Value,
    /// Longueur du segment en mm, au centimètre ; entre deux murs accrochés, leur distance exacte.
    pub length_mm: f64,
    /// Extrémités posées sur celle d'un mur.
    pub snapped: Snapped,
}

pub struct SketchRecognize;
impl CommandInfo for SketchRecognize {
    type Input = RecognizeInput;
    type Output = RecognizeOutput;
    const NAME: &'static str = "sketch.recognize";
    const SUMMARY_KEY: &'static str = "sketch-recognize-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "level_not_found",
        "not_recognized",
        "invalid_input",
    ];
    const EXAMPLES: &'static [Example] = &[Example {
        input: r#"{"doc": "doc-1", "level_id": "01a24f84-4c00-7000-8000-000000000002", "points": [[0, 0], [1200, 15], [2504, 60]]}"#,
        output: r#"{"command": "wall.create", "input": {"doc": "doc-1", "level_id": "01a24f84-4c00-7000-8000-000000000002", "points": [[-0.196, 23.234], [2499.804, 23.234]]}, "length_mm": 2500.0, "snapped": {"end": false, "start": false}}"#,
    }];
}

/// Extrémités des murs que la vue plan montre au niveau `level_id` : un trait ne s'accroche pas à
/// ce que l'utilisateur ne voit pas (calque, métier, objet ou phase masqués).
pub fn wall_ends(ws: &Workspace, doc: &str, level_id: ProjectId) -> Vec<[f64; 2]> {
    let Ok(d) = ws.doc(doc) else {
        return Vec::new();
    };
    let hidden = crate::visibility::hidden(ws, doc, DEFAULT_VIEW);
    if hidden.trades.contains(&Trade::Structure) {
        return Vec::new();
    }
    let view = crate::view::view(ws, doc, DEFAULT_VIEW).ok();
    let phase = view.as_ref().and_then(|v| v.phase);
    let layers = view.map(|v| v.hidden_layers.clone()).unwrap_or_default();
    let shown = crate::phase::visible_project(&d.project, phase);
    let shown = crate::layer::visible_project(&shown, &layers);
    let shown = hidden.visible_project(&shown);
    let level = shown.levels.iter().find(|l| l.id == level_id);
    let walls = level.into_iter().flat_map(|l| &l.walls);
    walls.flat_map(|w| [w.start, w.end]).collect()
}

/// Un mur du niveau `level_id`, montré ou non, occupe déjà la place du segment `points`.
pub fn already_built(p: &Project, level_id: ProjectId, points: [[f64; 2]; 2]) -> bool {
    let level = p.levels.iter().find(|l| l.id == level_id);
    level.into_iter().flat_map(|l| &l.walls).any(|w| {
        let length = gap(w.start, w.end);
        if length < OVERLAP {
            return false;
        }
        let u = [0, 1].map(|i| (w.end[i] - w.start[i]) / length);
        let place = points.map(|q| {
            let v = [q[0] - w.start[0], q[1] - w.start[1]];
            (v[0] * u[0] + v[1] * u[1], (v[0] * u[1] - v[1] * u[0]).abs())
        });
        let (from, to) = (place[0].0.min(place[1].0), place[0].0.max(place[1].0));
        place.iter().all(|(_, off)| *off < OVERLAP / 2.0)
            && to.min(length) - from.max(0.0) > OVERLAP
    })
}

fn gap(p: [f64; 2], q: [f64; 2]) -> f64 {
    (q[0] - p[0]).hypot(q[1] - p[1])
}

/// Segment aligné sur le multiple de `step` degrés le plus proche (REQ-02 ; sans `step`, il garde
/// l'angle tracé), accroché aux extrémités de mur `ends` (REQ-03),
/// puis de longueur arrondie au centimètre (REQ-04). L'accroche se cherche d'abord aux bouts du
/// trait tel qu'il est tracé, puis l'alignement tourne autour du bout accroché : tourner un long
/// trait autour de son milieu éloignerait son départ du coin visé.
fn settle(
    [a, b]: [[f64; 2]; 2],
    step: Option<f64>,
    ends: &[[f64; 2]],
    snap: f64,
) -> ([[f64; 2]; 2], f64, Snapped) {
    let length = gap(a, b);
    let angle = (b[1] - a[1]).atan2(b[0] - a[0]).to_degrees();
    let angle = step.map_or(angle, |step| (angle / step).round() * step);
    // Sinus et cosinus exacts sur les axes : un mur droit garde des coordonnées justes.
    let u = match angle {
        0.0 => [1.0, 0.0],
        90.0 => [0.0, 1.0],
        -90.0 => [0.0, -1.0],
        180.0 | -180.0 => [-1.0, 0.0],
        _ => [angle.to_radians().cos(), angle.to_radians().sin()],
    };
    let from = |p: [f64; 2], d: f64| [p[0] + d * u[0], p[1] + d * u[1]];
    let nearest = |p: [f64; 2]| {
        ends.iter()
            .map(|q| (gap(p, *q), *q))
            .filter(|(d, _)| *d < snap)
            .min_by(|x, y| x.0.total_cmp(&y.0))
    };
    // Une même extrémité de mur ne reçoit qu'un bout du segment, le plus proche.
    let both = |a: [f64; 2], b: [f64; 2]| match (nearest(a), nearest(b)) {
        (Some(s), Some(e)) if gap(s.1, e.1) < LENGTH_STEP && s.0 <= e.0 => (Some(s.1), None),
        (Some(s), Some(e)) if gap(s.1, e.1) < LENGTH_STEP => (None, Some(e.1)),
        (s, e) => (s.map(|s| s.1), e.map(|e| e.1)),
    };
    let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    let turned = |start: Option<[f64; 2]>, end: Option<[f64; 2]>| match (start, end) {
        (Some(s), _) => (s, from(s, length)),
        (None, Some(e)) => (from(e, -length), e),
        (None, None) => (from(mid, -length / 2.0), from(mid, length / 2.0)),
    };
    let (start, end) = both(a, b);
    let (a, b) = match (start, end) {
        (Some(s), Some(e)) => (s, e),
        _ => turned(start, end),
    };
    // Le segment aligné peut amener l'autre bout contre un mur.
    let (start, end) = both(a, b);
    let rounded = ((length / LENGTH_STEP).round() * LENGTH_STEP).max(LENGTH_STEP);
    let clean = |p: [f64; 2]| p.map(|v| (v * 1000.0).round() / 1000.0);
    let (points, length) = match (start, end) {
        (Some(s), Some(e)) => ([s, e], gap(s, e)),
        (Some(s), None) => ([s, clean(from(s, rounded))], rounded),
        (None, Some(e)) => ([clean(from(e, -rounded)), e], rounded),
        (None, None) => {
            let a = clean(a);
            ([a, clean(from(a, rounded))], rounded)
        }
    };
    let snapped = Snapped {
        start: start.is_some(),
        end: end.is_some(),
    };
    (points, length, snapped)
}

impl Query<Workspace> for SketchRecognize {
    fn run(&self, input: RecognizeInput, ws: &Workspace) -> Result<RecognizeOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        if !p.levels.iter().any(|l| l.id == input.level_id) {
            return Err(level_not_found(input.level_id));
        }
        let segment = plancraft_geom::stroke::straighten(&input.points)
            .ok_or_else(|| CommandError::new("not_recognized").at("/points"))?;
        let snap = input.snap.unwrap_or(RECOGNIZE_SNAP).min(RECOGNIZE_SNAP);
        // Réglages d'accrochage du projet (S24.18), les mêmes que pour l'outil Mur.
        let modes = p.snap.modes;
        // Aimant coupé (`angle`) : le trait garde son angle et ses bouts, rien ne l'attire.
        let ends = if modes.angle && modes.endpoint {
            wall_ends(ws, &input.doc, input.level_id)
        } else {
            Vec::new()
        };
        let step = (modes.angle && snap > 0.0).then_some(p.snap.angle_deg);
        let (points, length_mm, snapped) = settle(segment, step, &ends, snap);
        let mut create = serde_json::json!({
            "doc": input.doc,
            "level_id": input.level_id,
            "points": points,
        });
        let command = match input.kind.unwrap_or_default() {
            StrokeKind::Wall => WallCreate::NAME,
            StrokeKind::Partition => {
                // Le segment proposé est déjà accroché : la cloison le suit tel quel.
                create["snap"] = 0.0.into();
                crate::partition::PartitionCreate::NAME
            }
        };
        Ok(RecognizeOutput {
            command: command.to_owned(),
            input: create,
            length_mm,
            snapped,
        })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(SketchCreate)?;
    reg.register_mutation(SketchUpdate)?;
    reg.register_mutation(SketchDelete)?;
    reg.register_mutation(SketchRestore)?;
    reg.register_query(SketchList)?;
    reg.register_query(SketchRecognize)?;
    reg.register_mutation(SketchConvert)
}
