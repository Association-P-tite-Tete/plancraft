//! Zones de revêtement mural (S03.9) : `wall.finish_zone.create`, `.update`, `.delete`,
//! `.restore`, `.list`.
//!
//! Une zone pose un matériau (faïence, crédence, soubassement) sur une face de mur entre une
//! hauteur basse et une hauteur haute, du début à la fin d'un intervalle le long du tracé ; elle
//! peut continuer sur des murs contigus (REQ-03). Sa surface nette retire les ouvertures comprises
//! dans la zone plus grandes que le seuil de la règle de métré `finish_zone` (REQ-05).

use std::collections::BTreeMap;

use plancraft_model::{
    Level, Opening, Project, ProjectId, TextureTransform, Wall, WallFinishZone, ZoneSegment,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::file::Nothing;
use crate::project::Workspace;
use crate::wall::{invalid, level_not_found};
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

/// Catégorie de métré des zones.
pub const CATEGORY: &str = "finish_zone";
/// Distance sous laquelle deux extrémités de murs se touchent, en mm.
const JOIN_TOLERANCE: f64 = 1.0;

/// Origine du motif du morceau `k` de la zone (S06.9), en mm le long du mur qui le porte : le motif
/// part du bord de la zone et continue d'un morceau au suivant.
pub fn motif_origin(level: &Level, z: &WallFinishZone, k: usize) -> f64 {
    let s = &z.segments[k];
    let before: f64 = z.segments[..k].iter().map(|s| s.end - s.start).sum();
    let forward = level
        .walls
        .iter()
        .find(|w| w.id == s.wall_id)
        .is_none_or(|w| crate::wall_edit::runs_forward(level, z, w));
    if forward {
        s.start - before
    } else {
        s.end + before
    }
}

fn zone_not_found(id: ProjectId) -> CommandError {
    CommandError::new("zone_not_found")
        .param("zone_id", id.to_string())
        .at("/zone_id")
}

fn find_zone(p: &Project, id: ProjectId) -> Option<(usize, usize)> {
    p.levels.iter().enumerate().find_map(|(li, l)| {
        l.wall_finish_zones
            .iter()
            .position(|z| z.id == id)
            .map(|k| (li, k))
    })
}

fn wall_of(level: &Level, id: ProjectId) -> Option<&Wall> {
    level.walls.iter().find(|w| w.id == id)
}

/// Seuil de déduction des ouvertures (m²) de la règle de métré des zones.
pub fn threshold(ws: &Workspace) -> Option<f64> {
    crate::takeoff::rules(ws, &[])
        .into_iter()
        .find(|r| r.category == CATEGORY)
        .and_then(|r| r.deduct_openings_over_m2)
}

fn overlap(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[1].min(b[1]) - a[0].max(b[0])).max(0.0)
}

/// Surface d'une ouverture (mm²) dans le rectangle `span` × `z` du mur.
fn opening_in(o: &Opening, span: [f64; 2], z: [f64; 2]) -> f64 {
    overlap(o.span(), span) * overlap([o.sill, o.head_height()], z)
}

/// Surfaces brute et nette (mm²) d'une zone ; `threshold` : seuil de déduction en m² (absent :
/// aucune déduction). Les morceaux dont le mur n'existe plus ne comptent pas.
pub fn area(level: &Level, z: &WallFinishZone, threshold: Option<f64>) -> (f64, f64) {
    let (mut gross, mut net) = (0.0, 0.0);
    let h = [z.bottom, z.top];
    for s in &z.segments {
        let Some(w) = wall_of(level, s.wall_id) else {
            continue;
        };
        let a = (s.end - s.start).max(0.0) * (z.top - z.bottom).max(0.0);
        gross += a;
        let holes: f64 = match threshold {
            None => 0.0,
            Some(t) => w
                .openings
                .iter()
                .filter(|o| o.width * o.height / 1e6 > t + 1e-9)
                .map(|o| opening_in(o, [s.start, s.end], h))
                .sum(),
        };
        net += a - holes;
    }
    (gross, net.max(0.0))
}

/// Contrôle d'une zone : matériau, hauteurs, morceaux dans leur face (REQ-07), murs contigus
/// (REQ-03).
fn check(
    command: &str,
    p: &Project,
    level: &Level,
    z: &WallFinishZone,
) -> Result<(), CommandError> {
    if !crate::material::exists(p, &z.material_id) {
        return Err(CommandError::new("material_not_found")
            .param("material_id", z.material_id.clone())
            .at("/material_id"));
    }
    if z.segments.is_empty() {
        return Err(invalid(command, "/segments"));
    }
    if !(z.bottom.is_finite() && z.top.is_finite()) {
        return Err(invalid(command, "/top"));
    }
    for (i, s) in z.segments.iter().enumerate() {
        let w = wall_of(level, s.wall_id).ok_or_else(|| {
            CommandError::new("wall_not_found")
                .param("wall_id", s.wall_id.to_string())
                .at(format!("/segments/{i}/wall_id"))
        })?;
        let out = |field: &str| {
            CommandError::new("zone_out_of_wall")
                .param("wall_id", w.id.to_string())
                .param("length", w.length())
                .param("height", w.height)
                .at(format!("/segments/{i}/{field}"))
        };
        if !(s.start.is_finite() && s.end.is_finite()) || s.start < -1e-9 {
            return Err(out("start"));
        }
        if s.end > w.length() + 1e-9 || s.end <= s.start + 1e-9 {
            return Err(out("end"));
        }
        if z.bottom < -1e-9 || z.top > w.height + 1e-9 || z.top <= z.bottom + 1e-9 {
            return Err(
                out(if z.bottom < 0.0 { "bottom" } else { "top" }).at(if z.bottom < 0.0 {
                    "/bottom"
                } else {
                    "/top"
                }),
            );
        }
    }
    for (i, pair) in z.segments.windows(2).enumerate() {
        let (a, b) = (
            wall_of(level, pair[0].wall_id).expect("contrôlé"),
            wall_of(level, pair[1].wall_id).expect("contrôlé"),
        );
        let touch = [a.start, a.end].iter().any(|q| {
            [b.start, b.end]
                .iter()
                .any(|r| (q[0] - r[0]).hypot(q[1] - r[1]) <= JOIN_TOLERANCE)
        });
        // Deux morceaux d'un même mur (murs réunis par `wall.join`) : seulement disjoints.
        let overlap = a.id == b.id
            && pair[0].start < pair[1].end + 1e-9
            && pair[1].start < pair[0].end + 1e-9;
        if overlap || !touch {
            return Err(CommandError::new("walls_not_contiguous")
                .param("wall_id", b.id.to_string())
                .at(format!("/segments/{}/wall_id", i + 1)));
        }
    }
    Ok(())
}

// --- wall.finish_zone.create -----------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateInput {
    /// Document visé.
    pub doc: String,
    /// Morceaux `{wall_id, side, start, end}` sur des murs contigus d'un même niveau, dans l'ordre.
    pub segments: Vec<ZoneSegment>,
    /// Hauteur basse en mm depuis le plancher fini.
    pub bottom: f64,
    /// Hauteur haute en mm.
    pub top: f64,
    /// Matériau posé.
    pub material_id: String,
    /// Identifiant imposé (rejeu) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ZoneOutput {
    pub zone_id: ProjectId,
    /// Surface nette en mm² (ouvertures déduites selon la règle de métré).
    pub area_mm2: f64,
}

pub struct ZoneCreate;
impl CommandInfo for ZoneCreate {
    type Input = CreateInput;
    type Output = ZoneOutput;
    const NAME: &'static str = "wall.finish_zone.create";
    const SUMMARY_KEY: &'static str = "wall-finish-zone-create-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "wall_not_found",
        "material_not_found",
        "zone_out_of_wall",
        "walls_not_contiguous",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for ZoneCreate {
    fn run(
        &self,
        input: CreateInput,
        ws: &mut Workspace,
    ) -> Result<Done<ZoneOutput>, CommandError> {
        let id = match input.zone_id {
            Some(id) => id,
            None => ws.new_id(),
        };
        let t = threshold(ws);
        let p = &mut ws.doc_mut(&input.doc)?.project;
        if find_zone(p, id).is_some() {
            return Err(invalid(Self::NAME, "/zone_id"));
        }
        let first = input
            .segments
            .first()
            .ok_or_else(|| invalid(Self::NAME, "/segments"))?;
        let li = p
            .levels
            .iter()
            .position(|l| l.walls.iter().any(|w| w.id == first.wall_id))
            .ok_or_else(|| {
                CommandError::new("wall_not_found")
                    .param("wall_id", first.wall_id.to_string())
                    .at("/segments/0/wall_id")
            })?;
        let z = WallFinishZone {
            id,
            segments: input.segments,
            bottom: input.bottom,
            top: input.top,
            material_id: input.material_id,
        };
        check(Self::NAME, p, &p.levels[li], &z)?;
        let area_mm2 = area(&p.levels[li], &z, t).1;
        p.levels[li].wall_finish_zones.push(z);
        Ok(Done {
            output: ZoneOutput {
                zone_id: id,
                area_mm2,
            },
            inverse: Inverse::new(
                ZoneDelete::NAME,
                DeleteInput {
                    doc: input.doc,
                    zone_id: id,
                },
            ),
        })
    }

    fn recorded_input(&self, input: &Value, output: &ZoneOutput) -> Value {
        let mut v = input.clone();
        v["zone_id"] = serde_json::to_value(output.zone_id).expect("identifiant");
        v
    }
}

// --- wall.finish_zone.update -----------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateInput {
    /// Document visé.
    pub doc: String,
    pub zone_id: ProjectId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub segments: Option<Vec<ZoneSegment>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bottom: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material_id: Option<String>,
}

pub struct ZoneUpdate;
impl CommandInfo for ZoneUpdate {
    type Input = UpdateInput;
    type Output = ZoneOutput;
    const NAME: &'static str = "wall.finish_zone.update";
    const SUMMARY_KEY: &'static str = "wall-finish-zone-update-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "zone_not_found",
        "wall_not_found",
        "material_not_found",
        "zone_out_of_wall",
        "walls_not_contiguous",
        "invalid_input",
    ];
}

impl Mutation<Workspace> for ZoneUpdate {
    fn run(
        &self,
        input: UpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<ZoneOutput>, CommandError> {
        let t = threshold(ws);
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, k) = find_zone(p, input.zone_id).ok_or_else(|| zone_not_found(input.zone_id))?;
        let before = p.levels[li].wall_finish_zones[k].clone();
        let mut z = before.clone();
        if let Some(s) = input.segments {
            z.segments = s;
        }
        z.bottom = input.bottom.unwrap_or(z.bottom);
        z.top = input.top.unwrap_or(z.top);
        if let Some(m) = input.material_id {
            z.material_id = m;
        }
        check(Self::NAME, p, &p.levels[li], &z)?;
        let area_mm2 = area(&p.levels[li], &z, t).1;
        p.levels[li].wall_finish_zones[k] = z;
        Ok(Done {
            output: ZoneOutput {
                zone_id: before.id,
                area_mm2,
            },
            inverse: Inverse::new(
                ZoneRestore::NAME,
                RestoreInput {
                    doc: input.doc,
                    level_id: p.levels[li].id,
                    index: Some(k),
                    zone: before,
                    textures: None,
                },
            ),
        })
    }
}

// --- wall.finish_zone.delete -----------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    /// Document visé.
    pub doc: String,
    pub zone_id: ProjectId,
}

pub struct ZoneDelete;
impl CommandInfo for ZoneDelete {
    type Input = DeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "wall.finish_zone.delete";
    const SUMMARY_KEY: &'static str = "wall-finish-zone-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "zone_not_found"];
}

impl Mutation<Workspace> for ZoneDelete {
    fn run(&self, input: DeleteInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, k) = find_zone(p, input.zone_id).ok_or_else(|| zone_not_found(input.zone_id))?;
        let z = p.levels[li].wall_finish_zones.remove(k);
        let textures = p.finishes.textures.remove(&input.zone_id);
        Ok(Done {
            output: Nothing {},
            inverse: Inverse::new(
                ZoneRestore::NAME,
                RestoreInput {
                    doc: input.doc,
                    level_id: p.levels[li].id,
                    index: Some(k),
                    zone: z,
                    textures,
                },
            ),
        })
    }
}

// --- wall.finish_zone.restore ----------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé.
    pub doc: String,
    pub level_id: ProjectId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<usize>,
    /// Zone complète : remplace celle de même identifiant, ou est remise au rang donné.
    pub zone: WallFinishZone,
    /// Placement du motif de la zone (S06.9) ; absent : inchangé.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub textures: Option<BTreeMap<String, TextureTransform>>,
}

pub struct ZoneRestore;
impl CommandInfo for ZoneRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "wall.finish_zone.restore";
    const SUMMARY_KEY: &'static str = "wall-finish-zone-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found", "invalid_input"];
}

impl Mutation<Workspace> for ZoneRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let li = p
            .levels
            .iter()
            .position(|l| l.id == input.level_id)
            .ok_or_else(|| level_not_found(input.level_id))?;
        let id = input.zone.id;
        let existing = find_zone(p, id);
        if existing.is_some_and(|(l, _)| l != li) {
            return Err(invalid(Self::NAME, "/zone/id"));
        }
        if let Some(t) = input.textures {
            p.finishes.textures.insert(id, t);
        }
        let list = &mut p.levels[li].wall_finish_zones;
        let inverse = match existing.map(|e| e.1) {
            Some(k) => {
                let before = std::mem::replace(&mut list[k], input.zone);
                Inverse::new(
                    Self::NAME,
                    RestoreInput {
                        doc: input.doc,
                        level_id: input.level_id,
                        index: Some(k),
                        zone: before,
                        textures: None,
                    },
                )
            }
            None => {
                let at = input.index.unwrap_or(usize::MAX).min(list.len());
                list.insert(at, input.zone);
                Inverse::new(
                    ZoneDelete::NAME,
                    DeleteInput {
                        doc: input.doc,
                        zone_id: id,
                    },
                )
            }
        };
        Ok(Done {
            output: Nothing {},
            inverse,
        })
    }
}

// --- wall.finish_zone.list -------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Document visé.
    pub doc: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedZone {
    pub zone_id: ProjectId,
    pub level_id: ProjectId,
    pub segments: Vec<ZoneSegment>,
    pub bottom: f64,
    pub top: f64,
    pub material_id: String,
    /// Surface brute en mm².
    pub gross_area_mm2: f64,
    /// Surface nette en mm² (ouvertures déduites selon la règle de métré).
    pub area_mm2: f64,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    pub zones: Vec<ListedZone>,
}

pub struct ZoneList;
impl CommandInfo for ZoneList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "wall.finish_zone.list";
    const SUMMARY_KEY: &'static str = "wall-finish-zone-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

impl Query<Workspace> for ZoneList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let t = threshold(ws);
        let p = &ws.doc(&input.doc)?.project;
        if let Some(id) = input.level_id {
            if !p.levels.iter().any(|l| l.id == id) {
                return Err(level_not_found(id));
            }
        }
        let mut zones = Vec::new();
        for l in p
            .levels
            .iter()
            .filter(|l| input.level_id.is_none_or(|id| id == l.id))
        {
            for z in &l.wall_finish_zones {
                let (gross, net) = area(l, z, t);
                zones.push(ListedZone {
                    zone_id: z.id,
                    level_id: l.id,
                    segments: z.segments.clone(),
                    bottom: z.bottom,
                    top: z.top,
                    material_id: z.material_id.clone(),
                    gross_area_mm2: gross,
                    area_mm2: net,
                });
            }
        }
        Ok(ListOutput { zones })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(ZoneCreate)?;
    reg.register_mutation(ZoneUpdate)?;
    reg.register_mutation(ZoneDelete)?;
    reg.register_mutation(ZoneRestore)?;
    reg.register_query(ZoneList)
}
