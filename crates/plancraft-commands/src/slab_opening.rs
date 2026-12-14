//! Trémies (S04.2) : `slab_opening.create`, `slab_opening.update`, `slab_opening.delete`,
//! `slab_opening.restore`, `slab_opening.list`.
//!
//! Une trémie appartient à un niveau et perce **toutes les couches de tous les planchers** du
//! niveau qu'elle recouvre (un plancher de niveau et un plancher de pièce superposés, ou deux
//! planchers voisins). Son contour doit rester dans les planchers (`opening_outside_slab`). Un
//! garde-corps simple peut border certains côtés ; sa hauteur vient du référentiel de règles
//! (`<pays>.safety.guardrail_height`, paramètre `min_height`, INV-7).

use plancraft_geom::slabs::{area, difference, is_simple, ring_region, union};
use plancraft_model::{Guard, Level, Project, ProjectId, SlabOpening, SlabOpeningUsage};
use plancraft_rules::{Referential, RuleWarning};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::file::Nothing;
use crate::project::Workspace;
use crate::wall::{invalid, level_not_found};
use crate::{CommandError, CommandInfo, Done, Inverse, Mutation, Query, Registry};

/// Débord toléré hors des planchers, en mm².
const OUTSIDE_TOLERANCE: f64 = 1.0;

fn opening_not_found(id: ProjectId) -> CommandError {
    CommandError::new("opening_not_found")
        .param("opening_id", id.to_string())
        .at("/opening_id")
}

/// Contour net d'un plancher : son contour moins les trémies du niveau (REQ-02).
pub fn net_polygon(level: &Level, slab: &plancraft_model::Slab) -> Vec<Vec<[f64; 2]>> {
    let holes = union(
        &level
            .slab_openings
            .iter()
            .map(|o| ring_region(&o.polygon))
            .collect::<Vec<_>>(),
    );
    difference(&slab.polygon, &holes)
}

/// Hauteur de garde-corps du pays du projet (REQ-07), avec l'avertissement d'une règle non
/// vérifiée.
fn guard_height(p: &Project) -> Result<(f64, Option<RuleWarning>), CommandError> {
    let date = p.reference_date();
    let to_err = |e: plancraft_rules::RuleError| {
        let mut c = CommandError::new(e.code);
        for (k, v) in e.params {
            c = c.param(&k, v);
        }
        c.at("/guard")
    };
    let r = Referential::builtin()
        .find(&p.locale.jurisdiction, "safety", "guardrail_height", date)
        .map_err(to_err)?;
    let h = r.number("min_height").ok_or_else(|| {
        CommandError::new("rule_missing_for_country")
            .param("country", p.country.clone())
            .at("/guard")
    })?;
    Ok((h, r.warning()))
}

/// Contrôle du contour : simple, dans les planchers visés (REQ-08).
fn check_polygon(
    level: &Level,
    slab_id: Option<ProjectId>,
    ring: &[[f64; 2]],
) -> Result<(), CommandError> {
    if !is_simple(ring) {
        return Err(CommandError::new("invalid_polygon").at("/polygon"));
    }
    let slabs: Vec<_> = level
        .slabs
        .iter()
        .filter(|s| slab_id.is_none_or(|id| id == s.id))
        .map(|s| s.polygon.clone())
        .collect();
    let outside = area(&difference(&ring_region(ring), &union(&slabs)));
    if outside > OUTSIDE_TOLERANCE {
        return Err(CommandError::new("opening_outside_slab")
            .param("area_mm2", outside)
            .at("/polygon"));
    }
    Ok(())
}

fn check_sides(sides: &[usize], n: usize) -> Result<(), CommandError> {
    if sides.is_empty() {
        return Ok(());
    }
    for (i, s) in sides.iter().enumerate() {
        if *s >= n {
            return Err(invalid(
                SlabOpeningCreate::NAME,
                &format!("/guard/sides/{i}"),
            ));
        }
    }
    Ok(())
}

fn restore_inverse(doc: String, level: &Level) -> Inverse {
    Inverse::new(
        SlabOpeningRestore::NAME,
        RestoreInput {
            doc,
            level_id: level.id,
            openings: level.slab_openings.clone(),
        },
    )
}

/// Garde-corps demandé : côtés protégés ; aucun côté : pas de garde-corps.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GuardInput {
    /// Côtés protégés : le côté `i` va du sommet `i` au sommet `i + 1`.
    pub sides: Vec<usize>,
}

// --- slab_opening.create ---------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateInput {
    /// Document visé.
    pub doc: String,
    /// Plancher à percer ; exclusif de `level_id` (tous les planchers du niveau).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slab_id: Option<ProjectId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
    /// Contour `[[x, y]…]` en mm.
    #[schemars(length(min = 3))]
    pub polygon: Vec<[f64; 2]>,
    /// `stairs`, `shaft`, `flue` ou `void`.
    pub usage: SlabOpeningUsage,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guard: Option<GuardInput>,
    /// Identifiant imposé (rejeu) ; par défaut un nouveau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opening_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CreateOutput {
    pub opening_id: ProjectId,
    /// Surface de la trémie en mm².
    pub area_mm2: f64,
    /// Hauteur du garde-corps posé, en mm.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guard_height: Option<f64>,
    /// `rule_unverified` si la hauteur vient d'une règle non vérifiée.
    pub warnings: Vec<RuleWarning>,
}

pub struct SlabOpeningCreate;
impl CommandInfo for SlabOpeningCreate {
    type Input = CreateInput;
    type Output = CreateOutput;
    const NAME: &'static str = "slab_opening.create";
    const SUMMARY_KEY: &'static str = "slab-opening-create-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "level_not_found",
        "slab_not_found",
        "opening_outside_slab",
        "invalid_polygon",
        "invalid_input",
        "rule_missing_for_country",
    ];
}

/// Niveau visé par `slab_id` ou `level_id`.
fn target(
    p: &Project,
    slab_id: Option<ProjectId>,
    level_id: Option<ProjectId>,
) -> Result<usize, CommandError> {
    match (slab_id, level_id) {
        (Some(s), None) => p
            .levels
            .iter()
            .position(|l| l.slabs.iter().any(|x| x.id == s))
            .ok_or_else(|| {
                CommandError::new("slab_not_found")
                    .param("slab_id", s.to_string())
                    .at("/slab_id")
            }),
        (None, Some(l)) => p
            .levels
            .iter()
            .position(|x| x.id == l)
            .ok_or_else(|| level_not_found(l)),
        _ => Err(invalid(SlabOpeningCreate::NAME, "/level_id")),
    }
}

impl Mutation<Workspace> for SlabOpeningCreate {
    fn run(
        &self,
        input: CreateInput,
        ws: &mut Workspace,
    ) -> Result<Done<CreateOutput>, CommandError> {
        let fresh = ws.new_id();
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let li = target(p, input.slab_id, input.level_id)?;
        let id = input.opening_id.unwrap_or(fresh);
        if p.levels
            .iter()
            .any(|l| l.slab_openings.iter().any(|o| o.id == id))
        {
            return Err(invalid(Self::NAME, "/opening_id"));
        }
        check_polygon(&p.levels[li], input.slab_id, &input.polygon)?;
        let (guard, warnings) = match &input.guard {
            Some(g) if !g.sides.is_empty() => {
                check_sides(&g.sides, input.polygon.len())?;
                let (height, w) = guard_height(p)?;
                (
                    Some(Guard {
                        sides: g.sides.clone(),
                        height,
                    }),
                    w.into_iter().collect(),
                )
            }
            _ => (None, Vec::new()),
        };
        let level = &mut p.levels[li];
        let inverse = restore_inverse(input.doc, level);
        let area_mm2 = area(&ring_region(&input.polygon));
        let guard_height = guard.as_ref().map(|g| g.height);
        level.slab_openings.push(SlabOpening {
            id,
            polygon: input.polygon,
            usage: input.usage,
            guard,
        });
        Ok(Done {
            output: CreateOutput {
                opening_id: id,
                area_mm2,
                guard_height,
                warnings,
            },
            inverse,
        })
    }

    fn recorded_input(&self, input: &Value, output: &CreateOutput) -> Value {
        let mut v = input.clone();
        v["opening_id"] = Value::String(output.opening_id.to_string());
        v
    }
}

// --- slab_opening.update ---------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateInput {
    /// Document visé.
    pub doc: String,
    pub opening_id: ProjectId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 3))]
    pub polygon: Option<Vec<[f64; 2]>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<SlabOpeningUsage>,
    /// Garde-corps ; `{sides: []}` le retire.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guard: Option<GuardInput>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct UpdateOutput {
    pub opening_id: ProjectId,
    pub warnings: Vec<RuleWarning>,
}

pub struct SlabOpeningUpdate;
impl CommandInfo for SlabOpeningUpdate {
    type Input = UpdateInput;
    type Output = UpdateOutput;
    const NAME: &'static str = "slab_opening.update";
    const SUMMARY_KEY: &'static str = "slab-opening-update-summary";
    const ERRORS: &'static [&'static str] = &[
        "doc_not_found",
        "opening_not_found",
        "opening_outside_slab",
        "invalid_polygon",
        "invalid_input",
        "rule_missing_for_country",
    ];
}

fn find(p: &Project, id: ProjectId) -> Option<(usize, usize)> {
    p.levels.iter().enumerate().find_map(|(li, l)| {
        l.slab_openings
            .iter()
            .position(|o| o.id == id)
            .map(|oi| (li, oi))
    })
}

impl Mutation<Workspace> for SlabOpeningUpdate {
    fn run(
        &self,
        input: UpdateInput,
        ws: &mut Workspace,
    ) -> Result<Done<UpdateOutput>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, oi) =
            find(p, input.opening_id).ok_or_else(|| opening_not_found(input.opening_id))?;
        let current = p.levels[li].slab_openings[oi].clone();
        let polygon = input.polygon.clone().unwrap_or(current.polygon.clone());
        if input.polygon.is_some() {
            check_polygon(&p.levels[li], None, &polygon)?;
        }
        let mut warnings = Vec::new();
        let guard = match &input.guard {
            None => current
                .guard
                .clone()
                .filter(|g| g.sides.iter().all(|s| *s < polygon.len())),
            Some(g) if g.sides.is_empty() => None,
            Some(g) => {
                check_sides(&g.sides, polygon.len())?;
                let (height, w) = guard_height(p)?;
                warnings.extend(w);
                Some(Guard {
                    sides: g.sides.clone(),
                    height,
                })
            }
        };
        let level = &mut p.levels[li];
        let inverse = restore_inverse(input.doc, level);
        let o = &mut level.slab_openings[oi];
        o.polygon = polygon;
        o.usage = input.usage.unwrap_or(o.usage);
        o.guard = guard;
        Ok(Done {
            output: UpdateOutput {
                opening_id: input.opening_id,
                warnings,
            },
            inverse,
        })
    }
}

// --- slab_opening.delete ---------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteInput {
    /// Document visé.
    pub doc: String,
    pub opening_id: ProjectId,
}

pub struct SlabOpeningDelete;
impl CommandInfo for SlabOpeningDelete {
    type Input = DeleteInput;
    type Output = Nothing;
    const NAME: &'static str = "slab_opening.delete";
    const SUMMARY_KEY: &'static str = "slab-opening-delete-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "opening_not_found"];
}

impl Mutation<Workspace> for SlabOpeningDelete {
    fn run(&self, input: DeleteInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let (li, oi) =
            find(p, input.opening_id).ok_or_else(|| opening_not_found(input.opening_id))?;
        let level = &mut p.levels[li];
        let inverse = restore_inverse(input.doc, level);
        level.slab_openings.remove(oi);
        Ok(Done {
            output: Nothing {},
            inverse,
        })
    }
}

// --- slab_opening.restore --------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreInput {
    /// Document visé.
    pub doc: String,
    pub level_id: ProjectId,
    /// Trémies du niveau, telles quelles.
    pub openings: Vec<SlabOpening>,
}

pub struct SlabOpeningRestore;
impl CommandInfo for SlabOpeningRestore {
    type Input = RestoreInput;
    type Output = Nothing;
    const NAME: &'static str = "slab_opening.restore";
    const SUMMARY_KEY: &'static str = "slab-opening-restore-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

impl Mutation<Workspace> for SlabOpeningRestore {
    fn run(&self, input: RestoreInput, ws: &mut Workspace) -> Result<Done<Nothing>, CommandError> {
        let p = &mut ws.doc_mut(&input.doc)?.project;
        let level = p
            .levels
            .iter_mut()
            .find(|l| l.id == input.level_id)
            .ok_or_else(|| level_not_found(input.level_id))?;
        let before = std::mem::replace(&mut level.slab_openings, input.openings);
        Ok(Done {
            output: Nothing {},
            inverse: Inverse::new(
                Self::NAME,
                RestoreInput {
                    doc: input.doc,
                    level_id: input.level_id,
                    openings: before,
                },
            ),
        })
    }
}

// --- slab_opening.list -----------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    /// Document visé.
    pub doc: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListedOpening {
    pub opening_id: ProjectId,
    pub level_id: ProjectId,
    pub polygon: Vec<[f64; 2]>,
    pub usage: SlabOpeningUsage,
    /// Surface en mm² (déduction des surfaces selon l'usage, REQ-09).
    pub area_mm2: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guard: Option<Guard>,
    /// Planchers percés.
    pub slab_ids: Vec<ProjectId>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ListOutput {
    pub openings: Vec<ListedOpening>,
}

pub struct SlabOpeningList;
impl CommandInfo for SlabOpeningList {
    type Input = ListInput;
    type Output = ListOutput;
    const NAME: &'static str = "slab_opening.list";
    const SUMMARY_KEY: &'static str = "slab-opening-list-summary";
    const ERRORS: &'static [&'static str] = &["doc_not_found", "level_not_found"];
}

impl Query<Workspace> for SlabOpeningList {
    fn run(&self, input: ListInput, ws: &Workspace) -> Result<ListOutput, CommandError> {
        let p = &ws.doc(&input.doc)?.project;
        if let Some(id) = input.level_id {
            if !p.levels.iter().any(|l| l.id == id) {
                return Err(level_not_found(id));
            }
        }
        let mut openings = Vec::new();
        for l in p
            .levels
            .iter()
            .filter(|l| input.level_id.is_none_or(|id| id == l.id))
        {
            for o in &l.slab_openings {
                let ring = ring_region(&o.polygon);
                openings.push(ListedOpening {
                    opening_id: o.id,
                    level_id: l.id,
                    polygon: o.polygon.clone(),
                    usage: o.usage,
                    area_mm2: area(&ring),
                    guard: o.guard.clone(),
                    slab_ids: l
                        .slabs
                        .iter()
                        .filter(|s| plancraft_geom::rooms::overlap_area(&s.polygon, &ring) > 1.0)
                        .map(|s| s.id)
                        .collect(),
                });
            }
        }
        Ok(ListOutput { openings })
    }
}

pub fn register(reg: &mut Registry<Workspace>) -> Result<(), CommandError> {
    reg.register_mutation(SlabOpeningCreate)?;
    reg.register_mutation(SlabOpeningUpdate)?;
    reg.register_mutation(SlabOpeningDelete)?;
    reg.register_mutation(SlabOpeningRestore)?;
    reg.register_query(SlabOpeningList)
}
